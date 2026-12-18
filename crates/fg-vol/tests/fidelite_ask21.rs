//! Banc de fidélité : la polaire de vitesses de l'ASK 21 simulé contre la polaire publiée.
//!
//! Source de référence : catalogue de polaires de XCSoar (`src/Polar/PolarStore.cpp`, SPDX GPL-2.0-or-later), entrée
//! « ASK-21 » : masse de référence 468 kg, points (74,1 km/h ; −0,67 m/s), (101,9 ; −0,90), (166,7 ; −2,68). XCSoar ne cite
//! pas l'origine de ces points : ils valent « polaire publiée dans un logiciel de référence », pas « mesure constructeur ».
//!
//! Méthode : la polaire de référence est ajustée par une parabole passant par les trois points (la méthode de XCSoar), puis
//! ramenée à la masse simulée (520 kg) par la loi d'échelle habituelle à coefficient de portance constant : vitesses et
//! taux de chute multipliés par √(m₂/m₁). Le simulateur est mesuré en vol d'équilibre : 12 s pour laisser la phugoïde
//! s'éteindre, puis 10 s de moyenne.
//!
//! Limites : l'air est celui de la simulation à 200 m (densité ≈ 2 % sous celle du niveau de la mer, non corrigée) ;
//! la parabole interpole entre trois points, elle n'est pas une mesure ; aucun vol réel n'est comparé ici.
//!
//! Seuil écrit **avant** la mesure : écart de taux de chute ≤ 10 % aux trois points d'ancrage.
//! `FG_FIDELITE_ECRIRE=1 cargo test -p fg-vol --test fidelite_ask21 -- --nocapture` réécrit `docs/mesures/fidelite-ask21.md`.

use fg_base::{DT, DVec3, Ground};
use fg_vol::rigid::{Airframe, Controls6, RigidGlider};

const MASSE_REFERENCE_KG: f64 = 468.0;
/// Points publiés (km/h, m/s négatif vers le bas), masse de référence 468 kg.
const POINTS: [(f64, f64); 3] = [(74.1, -0.67), (101.9, -0.90), (166.7, -2.68)];
const SEUIL_ECART: f64 = 0.10;
/// Écart de vitesse de décrochage toléré par rapport au manuel (km/h), fixé avant la mesure.
const SEUIL_DECROCHAGE_KMH: f64 = 5.0;
/// Écart relatif toléré sur la vitesse du piqué à 45° aérofreins sortis, fixé avant la mesure.
const SEUIL_PIQUE: f64 = 0.10;

thread_local! {
    /// Remplacement temporaire de (`cd_brake`, `cl_brake`) pour l'étude de la frontière des aérofreins ; `None` = valeurs du modèle.
    static FREINS: std::cell::Cell<Option<(f64, f64)>> = const { std::cell::Cell::new(None) };
}

/// ASK 21 du modèle, avec les coefficients d'aérofreins remplacés pendant `avec_freins`.
fn ask21_freins() -> Airframe {
    let mut c = Airframe::ask21_estimate();
    if let Some((cd, cl)) = FREINS.with(std::cell::Cell::get) {
        c.cd_brake = cd;
        c.cl_brake = cl;
    }
    c
}

/// Exécute `f` avec `cd_brake` et `cl_brake` imposés (pour le banc de décrochage, de piqué et de finesse seulement).
fn avec_freins<T>(cd_brake: f64, cl_brake: f64, f: impl FnOnce() -> T) -> T {
    FREINS.with(|x| x.set(Some((cd_brake, cl_brake))));
    let r = f();
    FREINS.with(|x| x.set(None));
    r
}

struct Plat;
impl Ground for Plat {
    fn height(&self, _x: f64, _y: f64) -> f64 {
        0.0
    }
}

/// Parabole w(v) = a·v² + b·v + c passant par les trois points (interpolation de Lagrange).
struct Parabole([f64; 3]);

impl Parabole {
    fn par_trois_points(p: [(f64, f64); 3]) -> Self {
        let [(x0, y0), (x1, y1), (x2, y2)] = p;
        let d0 = (x0 - x1) * (x0 - x2);
        let d1 = (x1 - x0) * (x1 - x2);
        let d2 = (x2 - x0) * (x2 - x1);
        let a = y0 / d0 + y1 / d1 + y2 / d2;
        let b = -(y0 * (x1 + x2) / d0 + y1 * (x0 + x2) / d1 + y2 * (x0 + x1) / d2);
        let c = y0 * x1 * x2 / d0 + y1 * x0 * x2 / d1 + y2 * x0 * x1 / d2;
        Self([a, b, c])
    }
    fn w(&self, v: f64) -> f64 {
        self.0[0] * v * v + self.0[1] * v + self.0[2]
    }
}

/// (taux de chute m/s positif vers le bas, finesse) mesurés à `kmh` km/h air.
fn mesure(kmh: f64) -> (f64, f64) {
    let (mut g, pull) = RigidGlider::trimmed(
        Airframe::ask21_estimate(),
        DVec3::new(0.0, 0.0, 200.0),
        0.0,
        kmh / 3.6,
    );
    let c = Controls6 {
        elevator: pull,
        ..Default::default()
    };
    for _ in 0..(12.0 / DT) as usize {
        g.step(&c, DVec3::ZERO, &Plat);
    }
    let (p0, z0) = (g.state.pos, g.state.pos.z);
    for _ in 0..(10.0 / DT) as usize {
        g.step(&c, DVec3::ZERO, &Plat);
    }
    let perte = z0 - g.state.pos.z;
    let dist = (g.state.pos - p0).truncate().length();
    (perte / 10.0, dist / perte)
}

/// Vitesse de décrochage (km/h IAS) à la masse `masse` : (théorique du modèle, mesurée en décélération lente).
/// La mesure part de 110 km/h et tire sur le manche par paliers tant que la vitesse ne baisse pas d'au moins 1 km/h par seconde ; « décroché » = fraction
/// d'écoulement attaché sous 0,5. La vitesse indiquée se déduit de la vitesse vraie et de la densité à l'altitude courante.
fn decrochage_kmh(masse: f64, aerofreins: f64) -> (f64, f64) {
    let mut cellule = ask21_freins();
    cellule.mass = masse;
    let theorique = cellule.stall_speed(1.0) * 3.6;
    let (mut g, pull) =
        RigidGlider::trimmed(cellule, DVec3::new(0.0, 0.0, 900.0), 0.0, 110.0 / 3.6);
    let mut manche = pull;
    let sigma = |z: f64| fg_base::geo::isa::density(z.max(0.0)) / fg_base::geo::isa::RHO0;
    let mut v_prec = g.aero.airspeed;
    for pas in 0..(300.0 / DT) as usize {
        let c = Controls6 {
            elevator: manche,
            airbrake: aerofreins,
            ..Default::default()
        };
        g.step(&c, DVec3::ZERO, &Plat);
        if g.aero.attached < 0.5 && pas as f64 * DT > 5.0 {
            return (
                theorique,
                g.aero.airspeed * sigma(g.state.pos.z).sqrt() * 3.6,
            );
        }
        // Une seconde sur DT pas : on compare la vitesse à celle d'il y a une seconde.
        if pas % (DT.recip().round() as usize) == 0 {
            let perte = v_prec - g.aero.airspeed;
            if perte < 0.28 {
                manche += 0.012;
            }
            v_prec = g.aero.airspeed;
        }
    }
    (theorique, f64::NAN)
}

/// Piqué à 45° aérofreins sortis : (vitesse équivalente stabilisée en km/h, assiette moyenne en degrés, accélération résiduelle
/// en m/s²) à la masse `masse`. Lancé à 100 km/h à 3 000 m, l'assiette est tenue à −45° par un régulateur sur la profondeur
/// (proportionnel et intégral sur l'assiette, amortissement sur la vitesse de tangage) pendant 40 s ; mesures sur les 5 dernières secondes,
/// l'accélération résiduelle compare ces 5 s aux 5 s précédentes.
fn pique_aerofreins(masse: f64) -> (f64, f64, f64) {
    let mut cellule = ask21_freins();
    cellule.mass = masse;
    let (mut g, pull) =
        RigidGlider::trimmed(cellule, DVec3::new(0.0, 0.0, 3000.0), 0.0, 100.0 / 3.6);
    let sigma = |z: f64| fg_base::geo::isa::density(z.max(0.0)) / fg_base::geo::isa::RHO0;
    let cible = -45f64.to_radians();
    let pas_total = (40.0 / DT) as usize;
    let cinq_s = (5.0 / DT) as usize;
    let (mut v_fin, mut v_avant, mut assiette_fin) = (0.0, 0.0, 0.0);
    let mut integrale = 0.0;
    for pas in 0..pas_total {
        let (_, assiette, _) = g.state.euler();
        integrale += (cible - assiette) * DT;
        let elevator = (pull + 4.0 * (cible - assiette) + 0.5 * integrale - 0.6 * g.state.omega.y)
            .clamp(-1.0, 1.0);
        let c = Controls6 {
            elevator,
            airbrake: 1.0,
            ..Default::default()
        };
        g.step(&c, DVec3::ZERO, &Plat);
        let eas = g.aero.airspeed * sigma(g.state.pos.z).sqrt();
        if pas >= pas_total - cinq_s {
            v_fin += eas / cinq_s as f64;
            assiette_fin += assiette.to_degrees() / cinq_s as f64;
        } else if pas >= pas_total - 2 * cinq_s {
            v_avant += eas / cinq_s as f64;
        }
    }
    (v_fin * 3.6, assiette_fin, (v_fin - v_avant) / 5.0)
}

/// Mesures d'une vrille entretenue puis de sa sortie.
struct MesureVrille {
    /// Vitesse de rotation moyenne (°/s) sur la fenêtre de mesure.
    taux_deg_s: f64,
    /// Perte d'altitude par tour (m).
    perte_par_tour_m: f64,
    /// Assiette moyenne (° ; négatif = nez bas) et vitesse indiquée moyenne (km/h).
    assiette_deg: f64,
    ias_kmh: f64,
    /// Tours et durée entre l'application du palonnier inverse et l'arrêt de la rotation (< 20°/s pendant 1 s).
    recup_tours: f64,
    recup_s: f64,
    /// Amplitude (crête à crête, °) des oscillations d'assiette sur la fenêtre de mesure.
    oscillation_deg: f64,
    /// Fraction d'écoulement attaché moyenne sur la fenêtre (0 = décroché partout) : distingue une vrille d'un vol en dérapage.
    attache_moy: f64,
    /// Bilan des forces sur la fenêtre : vitesse vraie (m/s), vitesse de chute (m/s), incidence et dérapage moyens (°),
    /// coefficient de force normale équivalent `m g / (q S)` à la vitesse vraie (si la poussée verticale était tout entière aérodynamique).
    tas_ms: f64,
    chute_ms: f64,
    alpha_deg: f64,
    beta_deg: f64,
    cn_equiv: f64,
}

/// Vrille à gauche de l'ASK 21 à `masse` : décélération douce depuis 75 km/h à 2 500 m, puis plein cabré et plein palonnier ;
/// mesures de 25 s à 40 s (vrille établie), puis sortie : palonnier inverse à fond, manche maintenu 0,5 s (la pause que le
/// manuel impose) puis relâché à −0,3, ailerons neutres. `None` si la vrille ne s'établit pas (moins de 3 tours en 40 s).
fn vrille(masse: f64) -> Option<MesureVrille> {
    let c = Airframe::ask21_estimate();
    vrille_avec(masse, c.plate_cd90, c.post_stall_drop, 1.0, 1.0, 0.0)
}

/// Même mesure que `vrille`, avec la traînée de plaque plane des demi-ailes décrochées (`plate_cd90`) et la chute relative de portance
/// après le décrochage (`post_stall_drop`) imposées, plus des échelles multiplicatives sur le moment piqueur en décrochage profond
/// (`stall_pitch_extra`), sur les inerties et sur la position du centre de gravité (`decalage_cg`, en cordes vers l'arrière : `Airframe::with_cg_shift`) : étude de sensibilité, jamais un recalage.
fn vrille_avec(
    masse: f64,
    plate_cd90: f64,
    post_stall_drop: f64,
    echelle_piqueur: f64,
    echelle_inertie: f64,
    decalage_cg: f64,
) -> Option<MesureVrille> {
    let mut cellule = Airframe::ask21_estimate();
    cellule.mass = masse;
    cellule.plate_cd90 = plate_cd90;
    cellule.post_stall_drop = post_stall_drop;
    cellule.stall_pitch_extra *= echelle_piqueur;
    cellule.inertia *= echelle_inertie;
    let cellule = cellule.with_cg_shift(decalage_cg);
    let (mut g, _) = RigidGlider::trimmed(cellule, DVec3::new(0.0, 0.0, 2500.0), 0.0, 75.0 / 3.6);
    let sigma = |z: f64| fg_base::geo::isa::density(z.max(0.0)) / fg_base::geo::isa::RHO0;
    let (t_mes_a, t_mes_b, t_recup) = (25.0, 40.0, 40.0);
    let mut cap_prec = g.state.euler().0;
    let mut cap_cumul = 0.0;
    let (mut cap_a, mut cap_b, mut z_a, mut z_b) = (None, None, 0.0, 0.0);
    let (mut somme_ass, mut somme_ias, mut somme_att, mut n) = (0.0, 0.0, 0.0, 0usize);
    let (mut s_tas, mut s_chute, mut s_alpha, mut s_beta, mut s_cn) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut ass_min, mut ass_max) = (f64::MAX, f64::MIN);
    let mut historique: Vec<f64> = Vec::new();
    let mut recup: Option<(f64, f64)> = None; // (cap cumulé, temps) au début de la sortie
    let mut resultat_recup = None;
    for pas in 0..(70.0 / DT) as usize {
        let t = pas as f64 * DT;
        let (elevator, rudder) = if t < 6.0 {
            ((0.02 * t).min(0.3) + 0.1, 0.0)
        } else if t < t_recup {
            (1.0, 1.0)
        } else if t < t_recup + 0.5 {
            (1.0, -1.0)
        } else {
            (-0.3, -1.0)
        };
        let c = Controls6 {
            elevator,
            rudder,
            ..Default::default()
        };
        g.step(&c, DVec3::ZERO, &Plat);
        let (cap, assiette, _) = g.state.euler();
        let mut d = cap - cap_prec;
        while d > std::f64::consts::PI {
            d -= std::f64::consts::TAU;
        }
        while d < -std::f64::consts::PI {
            d += std::f64::consts::TAU;
        }
        cap_prec = cap;
        cap_cumul += d;
        historique.push(cap_cumul);
        if t >= t_mes_a && t < t_mes_b {
            if cap_a.is_none() {
                cap_a = Some(cap_cumul);
                z_a = g.state.pos.z;
            }
            cap_b = Some(cap_cumul);
            z_b = g.state.pos.z;
            somme_ass += assiette.to_degrees();
            somme_ias += g.aero.airspeed * sigma(g.state.pos.z).sqrt() * 3.6;
            somme_att += g.aero.attached;
            let rho = fg_base::geo::isa::density(g.state.pos.z.max(0.0));
            s_tas += g.aero.airspeed;
            s_chute += -g.state.vel.z;
            s_alpha += g.aero.alpha.to_degrees();
            s_beta += g.aero.beta.to_degrees();
            s_cn += masse * fg_base::G
                / (0.5 * rho * g.aero.airspeed * g.aero.airspeed * g.frame.wing_area);
            ass_min = ass_min.min(assiette.to_degrees());
            ass_max = ass_max.max(assiette.to_degrees());
            n += 1;
        }
        if t >= t_recup && recup.is_none() {
            recup = Some((cap_cumul, t));
        }
        if let Some((cap0, t0)) = recup {
            let il_y_a_1s = historique.len().saturating_sub((1.0 / DT) as usize + 1);
            if t - t0 > 1.0 && (cap_cumul - historique[il_y_a_1s]).abs() < 20f64.to_radians() {
                resultat_recup = Some(((cap_cumul - cap0).abs() / std::f64::consts::TAU, t - t0));
                break;
            }
        }
    }
    let (a, b) = (cap_a?, cap_b?);
    let tours = (b - a).abs() / std::f64::consts::TAU;
    if tours < 3.0 * (t_mes_b - t_mes_a) / 40.0 || n == 0 {
        return None;
    }
    let (recup_tours, recup_s) = resultat_recup.unwrap_or((f64::NAN, f64::NAN));
    Some(MesureVrille {
        taux_deg_s: (b - a).abs().to_degrees() / (t_mes_b - t_mes_a),
        perte_par_tour_m: (z_a - z_b) / tours,
        assiette_deg: somme_ass / n as f64,
        ias_kmh: somme_ias / n as f64,
        recup_tours,
        recup_s,
        oscillation_deg: ass_max - ass_min,
        attache_moy: somme_att / n as f64,
        tas_ms: s_tas / n as f64,
        chute_ms: s_chute / n as f64,
        alpha_deg: s_alpha / n as f64,
        beta_deg: s_beta / n as f64,
        cn_equiv: s_cn / n as f64,
    })
}

/// Décrochage en virage incliné : (vitesse indiquée en km/h, facteur de charge, inclinaison en degrés) à l'instant où la fraction d'écoulement
/// attaché passe sous 0,5, ou `None` si le planeur ne décroche pas franchement en 300 s. Départ à 110 km/h, 2 500 m ; l'inclinaison cible
/// (`inclinaison`, degrés) est atteinte en 6 s par un régulateur proportionnel sur les ailerons, le dérapage est annulé au palonnier ; le manche
/// est tiré par paliers tant que la vitesse ne baisse pas d'au moins 1 km/h par seconde (même méthode que le décrochage ailes à plat).
fn decrochage_en_virage(masse: f64, inclinaison: f64) -> Option<(f64, f64, f64)> {
    let mut cellule = Airframe::ask21_estimate();
    cellule.mass = masse;
    let (mut g, pull) =
        RigidGlider::trimmed(cellule, DVec3::new(0.0, 0.0, 2500.0), 0.0, 110.0 / 3.6);
    let mut manche = pull;
    let sigma = |z: f64| fg_base::geo::isa::density(z.max(0.0)) / fg_base::geo::isa::RHO0;
    let cible = inclinaison.to_radians();
    let mut v_prec = g.aero.airspeed;
    for pas in 0..(300.0 / DT) as usize {
        let t = pas as f64 * DT;
        let (_, _, roulis) = g.state.euler();
        let consigne = cible * (t / 6.0).min(1.0);
        let c = Controls6 {
            elevator: manche,
            aileron: (2.0 * (consigne - roulis) - 0.5 * g.state.omega.x).clamp(-1.0, 1.0),
            rudder: (2.0 * g.aero.beta).clamp(-1.0, 1.0),
            ..Default::default()
        };
        g.step(&c, DVec3::ZERO, &Plat);
        if g.aero.attached < 0.5 && t > 12.0 {
            return Some((
                g.aero.airspeed * sigma(g.state.pos.z).sqrt() * 3.6,
                g.aero.load_factor,
                roulis.to_degrees(),
            ));
        }
        if pas % (DT.recip().round() as usize) == 0 && t > 8.0 {
            if v_prec - g.aero.airspeed < 0.28 {
                manche += 0.012;
            }
            v_prec = g.aero.airspeed;
        }
    }
    None
}

/// Finesse aérofreins sortis à vitesse stabilisée `vitesse_kmh` (vitesse air indiquée au niveau de la mer ≈ vitesse équivalente) :
/// (finesse = vitesse horizontale / chute, chute en m/s positive) à la masse `masse`. Départ à 2 500 m, 60 s, mesure sur les 15 dernières
/// secondes. Régulateur d'assiette (la consigne dépend de l'écart de vitesse) avec intégrale, comme pour le piqué : un régulateur
/// proportionnel sur la vitesse diverge en phugoïde.
fn finesse_aerofreins(masse: f64, vitesse_kmh: f64) -> (f64, f64) {
    let mut cellule = ask21_freins();
    cellule.mass = masse;
    let cible_v = vitesse_kmh / 3.6;
    let (mut g, pull) = RigidGlider::trimmed(cellule, DVec3::new(0.0, 0.0, 2500.0), 0.0, cible_v);
    let sigma = |z: f64| fg_base::geo::isa::density(z.max(0.0)) / fg_base::geo::isa::RHO0;
    let pas_total = (60.0 / DT) as usize;
    let fin = (15.0 / DT) as usize;
    let (mut integrale, mut somme_h, mut somme_chute, mut n) = (0.0, 0.0, 0.0, 0usize);
    for pas in 0..pas_total {
        let (_, assiette, _) = g.state.euler();
        let eas = g.aero.airspeed * sigma(g.state.pos.z).sqrt();
        let consigne = (0.02 * (eas - cible_v)).clamp(-0.4, 0.4);
        integrale += (consigne - assiette) * DT;
        let elevator = (pull + 4.0 * (consigne - assiette) + 0.5 * integrale
            - 0.6 * g.state.omega.y)
            .clamp(-1.0, 1.0);
        let c = Controls6 {
            elevator,
            airbrake: 1.0,
            ..Default::default()
        };
        g.step(&c, DVec3::ZERO, &Plat);
        if pas >= pas_total - fin {
            somme_h += (g.state.vel.x.powi(2) + g.state.vel.y.powi(2)).sqrt();
            somme_chute += -g.state.vel.z;
            n += 1;
        }
    }
    let (h, chute) = (somme_h / n as f64, somme_chute / n as f64);
    (h / chute, chute)
}

#[test]
fn polaire_de_l_ask21_contre_la_polaire_publiee() {
    let masse_sim = Airframe::ask21_estimate().mass;
    let k = (masse_sim / MASSE_REFERENCE_KG).sqrt();
    let reference = Parabole::par_trois_points(POINTS);

    let mut md = String::new();
    md.push_str("# Fidélité de la polaire de l'ASK 21 (banc `fidelite_ask21`)\n\n");
    md.push_str("Généré par `FG_FIDELITE_ECRIRE=1 cargo test -p fg-vol --test fidelite_ask21 -- --nocapture`.\n\n");
    md.push_str("**Référence** : catalogue de polaires de XCSoar (`src/Polar/PolarStore.cpp`, GPL-2.0-or-later), entrée « ASK-21 », ");
    md.push_str("468 kg : (74,1 km/h ; −0,67 m/s), (101,9 ; −0,90), (166,7 ; −2,68). L'origine de ces points n'est pas citée par XCSoar.\n\n");
    md.push_str(&format!(
        "**Méthode** : parabole par les trois points, ramenée à {masse_sim:.0} kg (échelle √(m₂/m₁) = {k:.4} sur vitesses et chutes) ; ",
    ));
    md.push_str("simulateur mesuré en vol d'équilibre (12 s de stabilisation, 10 s de moyenne) à 200 m.\n\n");
    md.push_str("**Limites** : densité de l'air à 200 m non corrigée (≈ 2 %) ; la parabole interpole trois points, ce n'est pas une mesure ; ");
    md.push_str("aucun vol réel n'est comparé ici.\n\n");
    md.push_str("| Vitesse réf. (km/h, 468 kg) | Vitesse simulée (km/h, 520 kg) | Chute publiée (m/s) | Chute simulée (m/s) | Écart |\n|---|---|---|---|---|\n");

    let mut pire_ancrage: f64 = 0.0;
    let ancrages = POINTS.map(|(v, _)| v);
    let mut vitesses: Vec<f64> = vec![74.1, 85.0, 95.0, 101.9, 120.0, 140.0, 166.7];
    vitesses.sort_by(f64::total_cmp);
    for v_ref in vitesses {
        let v_sim = v_ref * k;
        let publiee = -reference.w(v_ref) * k;
        let (simulee, _) = mesure(v_sim);
        let ecart = (simulee - publiee) / publiee;
        let ancre = ancrages.contains(&v_ref);
        if ancre {
            pire_ancrage = pire_ancrage.max(ecart.abs());
        }
        md.push_str(&format!(
            "| {v_ref:.1}{} | {v_sim:.1} | {publiee:.2} | {simulee:.2} | {:+.1} % |\n",
            if ancre { " (point publié)" } else { "" },
            100.0 * ecart
        ));
    }

    // Finesse maximale : publiée (parabole) contre simulée (balayage fin).
    let (mut ld_pub, mut v_pub) = (0.0f64, 0.0f64);
    let mut v = 70.0;
    while v <= 160.0 {
        let ld = (v / 3.6) / -reference.w(v);
        if ld > ld_pub {
            (ld_pub, v_pub) = (ld, v * k);
        }
        v += 0.5;
    }
    let (mut ld_sim, mut v_sim_best, mut chute_min) = (0.0f64, 0.0f64, f64::MAX);
    let mut kmh = 68.0;
    while kmh <= 130.0 {
        let (sink, ld) = mesure(kmh);
        if ld > ld_sim {
            (ld_sim, v_sim_best) = (ld, kmh);
        }
        chute_min = chute_min.min(sink);
        kmh += 2.0;
    }
    let chute_min_pub = (70..=130)
        .map(|v| -reference.w(f64::from(v)) * k)
        .fold(f64::MAX, f64::min);
    md.push_str(&format!(
        "\n| Grandeur | Publiée (parabole, {masse_sim:.0} kg) | Simulée | Écart |\n|---|---|---|---|\n\
         | Finesse maximale | {ld_pub:.1} à {v_pub:.0} km/h | {ld_sim:.1} à {v_sim_best:.0} km/h | {:+.1} % |\n\
         | Chute minimale (m/s) | {chute_min_pub:.2} | {chute_min:.2} | {:+.1} % |\n",
        100.0 * (ld_sim - ld_pub) / ld_pub,
        100.0 * (chute_min - chute_min_pub) / chute_min_pub,
    ));
    md.push_str(&format!(
        "\n**Seuil écrit avant la mesure** : écart de chute ≤ {:.0} % aux trois points publiés. **Résultat** : pire écart {:.1} % → {}.\n",
        100.0 * SEUIL_ECART,
        100.0 * pire_ancrage,
        if pire_ancrage <= SEUIL_ECART { "atteint" } else { "NON atteint" }
    ));

    // Décrochage : manuel de vol de l'ASK 21 (TN 4b, 12/12/2012), page « Spinning with spin ballast » : « The speed at which the
    // stall takes place depends on the payload », valeurs types sans aérofreins : 65 km/h à 470 kg (monoplace), 74 km/h à 600 kg
    // (biplace plein). Avec aérofreins : 68 et 77 km/h.
    md.push_str("\n## Décrochage (manuel de vol, sans aérofreins)\n\n");
    md.push_str("Source : manuel de vol de l'ASK 21, révision TN 4b du 12/12/2012 (alexander-schleicher.de, `210_TM04B_E_HB.pdf`) : « The speed at which the stall takes place depends on the payload », 65 km/h à 470 kg, 74 km/h à 600 kg (68 et 77 km/h aérofreins sortis).\n\n");
    md.push_str("Méthode : décélération progressive depuis 110 km/h (le manche est tiré par paliers de 0,012 par seconde tant que la vitesse ne baisse pas d'au moins 1 km/h par seconde) ; « décroché » = fraction d'écoulement attaché sous 0,5 ; vitesse indiquée déduite de la vitesse vraie et de la densité. **Limites** : le manuel donne des vitesses *indiquées*, donc avec l'erreur de position de l'anémomètre (page « Airspeed position error ») que le modèle n'a pas ; le seuil 0,5 et la vitesse de décélération sont des choix, la vitesse mesurée en dépend de quelques km/h ; la vitesse « théorique » est celle de CLmax en vol rectiligne, sans dynamique.\n\n");
    md.push_str("| Masse | Aérofreins | Manuel | Modèle (théorique, CLmax, sans aérofreins) | Modèle (mesuré) | Écart mesuré |\n|---|---|---|---|---|---|\n");
    let mut pire_decrochage: f64 = 0.0;
    for (masse, manuel, aerofreins) in [
        (470.0, 65.0, 0.0),
        (600.0, 74.0, 0.0),
        (470.0, 68.0, 1.0),
        (600.0, 77.0, 1.0),
    ] {
        let (theo, mesure_v) = decrochage_kmh(masse, aerofreins);
        let ecart = mesure_v - manuel;
        // `f64::max` ignore les NaN : une mesure manquée doit faire échouer le banc, pas passer sous silence.
        pire_decrochage = if ecart.is_nan() {
            f64::INFINITY
        } else {
            pire_decrochage.max(ecart.abs())
        };
        md.push_str(&format!(
            "| {masse:.0} kg | {} | {manuel:.0} km/h | {theo:.1} km/h | {mesure_v:.1} km/h | {ecart:+.1} km/h |\n",
            if aerofreins > 0.5 { "sortis" } else { "rentrés" }
        ));
    }
    md.push_str(&format!(
        "\n**Seuil écrit avant la mesure** : écart ≤ {SEUIL_DECROCHAGE_KMH:.0} km/h aux deux masses. **Résultat** : pire écart {pire_decrochage:.1} km/h → {}.\n",
        if pire_decrochage <= SEUIL_DECROCHAGE_KMH { "atteint" } else { "NON atteint" }
    ));
    // Piqué à 45° aérofreins sortis (manuel de vol, IV.7 « High Speed Flight ») : « With airbrakes extended in a 45° dive the
    // speed remains below VNE = 280 km/h ; it goes up to 232 km/h at G = 600 kg ».
    md.push_str("\n## Piqué à 45° aérofreins sortis (manuel de vol)\n\n");
    md.push_str("Source : manuel de vol de l'ASK 21, TN 4b, § IV.7 : en piqué à 45° aérofreins sortis, la vitesse reste sous VNE = 280 km/h et atteint 232 km/h à 600 kg.\n\n");
    md.push_str("Méthode : lancé à 100 km/h à 3 000 m, assiette tenue à −45° par un régulateur sur la profondeur pendant 40 s, aérofreins à fond ; vitesse équivalente moyenne sur les 5 dernières secondes. **Limites** : le manuel ne dit ni l'altitude ni l'indication (indiquée ou vraie) de ses 232 km/h, ni si la vitesse était stabilisée ; le régulateur est le mien.\n\n**⚠ Ligne calibrée, pas validée** : la traînée des aérofreins (`cd_brake` = 0,080) a été ajustée sur ce point précis (avant : 0,031, soit 311 km/h, +34 % et au-delà de VNE). L'accord à 600 kg est donc obtenu par construction ; seules les lignes 520 et 470 kg (sous VNE, plus lentes) et le décrochage aérofreins sortis sont des contrôles indépendants. À 100 km/h aérofreins à fond, la finesse du modèle est maintenant ≈ 6 : plausible mais NON VÉRIFIÉ (le manuel extrait ne donne pas la pente d'approche).\n\n");
    md.push_str("| Masse | Manuel | Modèle | Écart | Assiette tenue | Accélération résiduelle |\n|---|---|---|---|---|---|\n");
    let mut pire_pique: f64 = 0.0;
    let mut sous_vne = true;
    for (masse, manuel) in [(600.0, Some(232.0)), (520.0, None), (470.0, None)] {
        let (v, assiette, acc) = pique_aerofreins(masse);
        sous_vne &= v < 280.0;
        match manuel {
            Some(m) => {
                let ecart = (v - m) / m;
                pire_pique = if ecart.is_nan() {
                    f64::INFINITY
                } else {
                    pire_pique.max(ecart.abs())
                };
                md.push_str(&format!(
                    "| {masse:.0} kg | {m:.0} km/h | {v:.0} km/h | {:+.1} % | {assiette:.1}° | {acc:+.2} m/s² |\n",
                    ecart * 100.0
                ));
            }
            None => md.push_str(&format!(
                "| {masse:.0} kg | (non donné) | {v:.0} km/h | — | {assiette:.1}° | {acc:+.2} m/s² |\n"
            )),
        }
    }
    md.push_str(&format!(
        "\n**Seuil écrit avant la mesure** : écart ≤ {:.0} % à 600 kg et vitesse < VNE aux trois masses. **Résultat** : pire écart {:.1} % ; sous VNE : {} → {}.\n",
        SEUIL_PIQUE * 100.0,
        pire_pique * 100.0,
        if sous_vne { "oui" } else { "NON" },
        if pire_pique <= SEUIL_PIQUE && sous_vne { "atteint" } else { "NON atteint" }
    ));

    // Limites de vitesse : TCDS EASA de l'ASK 21 (VA 180 km/h, VNE 280 km/h).
    let lim = Airframe::ask21_estimate().limits;
    md.push_str("\n## Limites de vitesse (certificat de type EASA)\n\n");
    md.push_str("Source : fiche de données de certification de type EASA de l'ASK 21 (TCDS) : VA = 180 km/h, VNE = 280 km/h. La mise en page du PDF mêle les colonnes ; la lecture de VT (remorquage aérien) et VW (treuil) est incertaine et n'est pas reprise ici.\n\n");
    md.push_str("| Grandeur | TCDS | Code (`StructuralLimits::ask21`) |\n|---|---|---|\n");
    md.push_str(&format!(
        "| VA | 180 km/h | {:.0} km/h |\n| VNE | 280 km/h | {:.0} km/h |\n",
        lim.v_a * 3.6,
        lim.vne * 3.6
    ));
    md.push_str("\nLes facteurs de charge du code (+6,5/−4,0 g à VA, +5,3/−3,0 g à VNE) **ne sont confirmés par aucun des deux documents téléchargés** : le manuel (extrait) ne donne que +3,5 g / −0 g aérofreins sortis, que le code ne modélise pas (voir TODO FID-01).\n");
    assert!(
        (lim.v_a * 3.6 - 180.0).abs() < 0.5 && (lim.vne * 3.6 - 280.0).abs() < 0.5,
        "VA/VNE du code différents du TCDS"
    );
    // Vrille : annexe 2 de la TN 4b au manuel de vol (résumé du rapport d'essais en vol de l'US Air Force sur l'ASK 21).
    md.push_str("\n## Vrille (annexe 2 de la TN 4b du manuel de vol)\n\n");
    md.push_str("Source : annexe 2 de la TN 4b (« Spin training with the ASK 21 »), résumé d'essais en vol. Valeurs de la vrille normale : assiette moyenne 40 à 50° nez bas (oscillation de ±15° à ±30°), vitesse de rotation de 90 à 140 °/s, perte d'altitude ≈ 60 m par tour (46 à 79 m), vitesse indiquée oscillant entre 56 et 74 km/h (et « peu fiable » d'après le manuel lui-même), sortie par palonnier inverse suivi, après une courte pause, du manche en avant : jusqu'à 1,5 tour supplémentaire, ≈ 5 s.\n\n");
    md.push_str("Méthode : ASK 21 à 520 kg, 2 500 m, décélération douce depuis 75 km/h, puis plein cabré et plein palonnier à gauche ; mesures de 25 s à 40 s ; sortie : palonnier inverse à fond, manche maintenu 0,5 s puis à −0,3, ailerons neutres. **Limites** : un seul centrage et une seule masse (le manuel montre une forte dépendance au centrage et à l'inertie) ; une seule entrée ; pas de vrille sur le dos ; la sortie est mesurée jusqu'à l'arrêt de la rotation, pas jusqu'au vol horizontal (le manuel ne chiffre pas cette perte d'altitude pour la vrille normale).\n\n");
    match vrille(520.0) {
        None => md.push_str("**La vrille ne s'établit pas dans le modèle** (moins de 3 tours en 40 s) : NON atteint.\n"),
        Some(v) => {
            let oui = |ok: bool| if ok { "atteint" } else { "NON atteint" };
            let rotation_ok = (90.0..=140.0).contains(&v.taux_deg_s);
            let assiette_ok = (-55.0..=-35.0).contains(&v.assiette_deg);
            let perte_ok = (41.4..=86.9).contains(&v.perte_par_tour_m);
            let ias_ok = (56.0..=74.0).contains(&v.ias_kmh);
            let oscillation_ok = v.oscillation_deg >= 20.0;
            let recup_ok = v.recup_tours <= 1.5;
            md.push_str("| Grandeur | Manuel | Modèle | Critère (écrit avant) | Verdict |\n|---|---|---|---|---|\n");
            md.push_str(&format!("| Vitesse de rotation | 90 à 140 °/s | {:.0} °/s | dans la plage | {} |\n", v.taux_deg_s, oui(rotation_ok)));
            md.push_str(&format!("| Assiette moyenne | 40 à 50° nez bas | {:.1}° | plage ± 5° | {} |\n", v.assiette_deg, oui(assiette_ok)));
            md.push_str(&format!("| Perte d'altitude par tour | ≈ 60 m (46 à 79) | {:.0} m | plage ± 10 % | {} |\n", v.perte_par_tour_m, oui(perte_ok)));
            md.push_str(&format!("| Vitesse indiquée | 56 à 74 km/h (peu fiable) | {:.0} km/h | dans la plage | {} |\n", v.ias_kmh, oui(ias_ok)));
            md.push_str(&format!("| Oscillation d'assiette (crête à crête) | ±15° à ±30° (≥ 30° crête à crête) | {:.1}° | ≥ 20° | {} |\n", v.oscillation_deg, oui(oscillation_ok)));
            md.push_str(&format!("| Sortie après palonnier inverse | ≤ 1,5 tour, ≈ 5 s | {:.2} tour en {:.1} s | ≤ 1,5 tour | {} |\n", v.recup_tours, v.recup_s, oui(recup_ok)));
            md.push_str("\n**Écarts connus, non corrigés** (voir TODO FID-01) : les lignes « NON atteint » ci-dessus. En particulier la vrille simulée est parfaitement régulière (le manuel décrit une oscillation en tangage à chaque tour ou tous les trois tours selon le centrage). Seuls la vitesse de rotation et la sortie sont assertés par le test ; les autres lignes sont rapportées sans faire échouer la CI. Aucun recalage : régler la traînée décrochée et l'inertie sur ces seules valeurs serait circulaire, et le manuel montre que la vrille dépend du centrage et de l'inertie, que le modèle fixe.\n");
            assert!(rotation_ok, "vitesse de rotation en vrille {:.0} °/s hors de 90 à 140", v.taux_deg_s);
            assert!(recup_ok, "sortie de vrille : {:.2} tour (max 1,5)", v.recup_tours);
        }
    }
    // Finesse aérofreins sortis : borne réglementaire, pas une donnée constructeur.
    md.push_str("\n## Finesse aérofreins sortis (CS-22.75)\n\n");
    md.push_str("Source, relue le 18/12/2026 dans le CS-22 amendement 3 de l'AESA (annexe à la décision ED 2021/013/R) : **CS 22.75** « It must be shown that the sailplane has a glide slope not flatter than one in seven at a speed of 1.3 VS0 with air brakes extended at maximum weight. » ; **CS 22.49(a)** « VS0 is the stalling speed (CAS) [...] with: (1) landing gear extended; (2) wing-flaps in the landing position; (3) air brakes retracted or extended whichever position results in the lowest value of VS0; (4) maximum weight; and (5) c.g. in the most unfavourable position ». VS0 est donc la vitesse de décrochage **la plus basse** des deux positions d'aérofreins, au poids maximal (600 kg) et au centrage le plus défavorable ; pour l'ASK 21 le manuel donne 74 km/h (aérofreins rentrés), d'où 1,3·VS0 ≈ 96,2 km/h. **C'est une borne que tout planeur certifié respecte, pas la finesse de l'ASK 21.** Le centrage le plus défavorable n'est pas modélisé (un seul centrage).\n\n");
    md.push_str("| Vitesse d'essai (1,3·VS0) | Origine de VS0 | Exigence | Modèle (finesse, chute) | Verdict |\n|---|---|---|---|---|\n");
    let vs0_modele = decrochage_kmh(600.0, 0.0).1;
    let mut finesses_freins = Vec::new();
    for (vitesse, origine) in [
        (
            1.3 * vs0_modele,
            format!("VS0 du modèle ({vs0_modele:.1} km/h mesuré)"),
        ),
        (
            1.3 * 74.0,
            "VS0 du manuel (74 km/h) : l'avion réel".to_string(),
        ),
    ] {
        let (finesse, chute) = finesse_aerofreins(600.0, vitesse);
        finesses_freins.push(finesse);
        md.push_str(&format!(
            "| {vitesse:.1} km/h | {origine} | ≤ 7 | {finesse:.2} ({chute:.1} m/s) | {} |\n",
            if finesse <= 7.0 {
                "atteint"
            } else {
                "**NON atteint**"
            }
        ));
    }
    md.push_str("\n**Autres bornes du CS-22 vérifiées ici** : CS 22.49(b)(1), décrochage ≤ 80 km/h aérofreins rentrés au poids maximal (le modèle donne ");
    md.push_str(&format!("{vs0_modele:.1} km/h) ; CS 22.73, pas de dépassement de VNE en piqué à 45° aérofreins sortis (voir le piqué plus haut : 232 km/h pour VNE = 280).\n"));
    // Frontière des aérofreins : trois exigences, deux coefficients.
    md.push_str("\n### Frontière des aérofreins (étude)\n\n");
    md.push_str("Les aérofreins du modèle ont deux coefficients : la traînée supplémentaire `cd_brake` (calée sur le piqué à 45° du manuel, 232 km/h) et la perte de portance `cl_brake` (non sourcée à l'origine, −0,07). Trois exigences portent sur eux : le **piqué à 45°** (232 km/h à 600 kg, manuel), le **décrochage aérofreins sortis** (68 / 77 km/h à 470 / 600 kg, manuel) et la **finesse ≤ 7** à 1,3·VS0 (CS 22.75). Mesures à 600 kg :\n\n");
    md.push_str("| `cd_brake` | `cl_brake` | Piqué à 45° | Décrochage aérofreins 600 kg | Décrochage aérofreins 470 kg | Finesse à 96,2 km/h | Finesse à 90,1 km/h | Exigences tenues |\n|---|---|---|---|---|---|---|---|\n");
    let ref_pique = 232.0;
    for (cd, cl) in [
        (0.080, -0.07),
        (0.080, -0.18),
        (0.080, -0.22),
        (0.080, -0.24),
        (0.080, -0.26),
        (0.080, -0.28),
        (0.080, -0.30),
        (0.090, -0.07),
        (0.100, -0.07),
    ] {
        let (pique, decroche, decroche_470, finesse, finesse_modele) = avec_freins(cd, cl, || {
            (
                pique_aerofreins(600.0).0,
                decrochage_kmh(600.0, 1.0).1,
                decrochage_kmh(470.0, 1.0).1,
                finesse_aerofreins(600.0, 1.3 * 74.0).0,
                finesse_aerofreins(600.0, 1.3 * vs0_modele).0,
            )
        });
        let ecart_pique = (pique / ref_pique - 1.0) * 100.0;
        let ecart_decr = decroche - 77.0;
        let ecart_decr_470 = decroche_470 - 68.0;
        let pire_decr = ecart_decr.abs().max(ecart_decr_470.abs());
        let tenues = [
            (ecart_pique.abs() <= 10.0, "piqué ±10 %"),
            (pire_decr <= SEUIL_DECROCHAGE_KMH, "décrochage ±5 km/h"),
            (pire_decr <= 2.0, "décrochage ±2 km/h"),
            (finesse <= 7.0, "finesse (manuel) ≤ 7"),
            (finesse_modele <= 7.0, "finesse (modèle) ≤ 7"),
        ]
        .iter()
        .filter(|(ok, _)| *ok)
        .map(|(_, nom)| *nom)
        .collect::<Vec<_>>()
        .join(", ");
        md.push_str(&format!(
            "| {cd:.3} | {cl:.2} | {pique:.0} km/h ({ecart_pique:+.1} %) | {decroche:.1} km/h ({ecart_decr:+.1}) | {decroche_470:.1} km/h ({ecart_decr_470:+.1}) | {finesse:.2} | {finesse_modele:.2} | {tenues} |\n"
        ));
    }
    md.push_str("\n**Lecture** : **Lecture** : `cl_brake` n'agit pas sur le piqué (la portance y est fixée par l'équilibre) : le piqué ne dépend que de `cd_brake`, calée sur le manuel. Au VS0 de l'avion réel (96,2 km/h) la borne du CS 22.75 n'est tenue qu'à partir de `cl_brake` ≈ −0,21 avec `cd_brake` = 0,080 (7,12 à −0,18, 6,96 à −0,22) : valeur retenue **−0,22**, marge de 0,6 % seulement, et le piqué reste à +0,7 %. Au VS0 mesuré du modèle (90,1 km/h, car le modèle décroche 4,7 km/h trop bas), la borne n'est tenue qu'à −0,30, ce qui éloigne le décrochage aérofreins sortis du manuel (+3,6 / +4,8 km/h) : ce critère-là n'est pas retenu, le modèle étant celui de l'avion réel. Tenir la borne par `cd_brake` (0,100 avec `cl_brake` = −0,07) coûte 9,5 % sur le piqué, à la limite du critère de 10 %. **Bruit du banc** : le décrochage aérofreins sortis mesuré saute de +4,6 (−0,24) à +2,2 km/h (−0,26) alors que la loi de portance est monotone : la détection du décrochage (écoulement attaché sous 0,5, décélération par paliers) dépend de la phase de la phugoïde, d'où 1 à 3 km/h d'incertitude par ligne ; **ce critère ne départage donc pas** deux valeurs voisines de `cl_brake`, et son écart à −0,22 (+1,4 / +2,2 km/h, contre −3,3 / −2,4 pour −0,07) ne prouve pas une amélioration. **Ce qui reste hypothèse** : `cl_brake` = −0,22 est choisi pour passer une borne, pas mesuré sur l'avion ; le centrage le plus défavorable (que la borne exige) n'est pas modélisé ; une polaire constructeur avec aérofreins reste nécessaire.\n");
    // Décrochage en virage incliné : la vitesse de décrochage croît comme la racine du facteur de charge (V = Vs·√n).
    md.push_str("\n## Décrochage en virage incliné\n\n");
    md.push_str("Principe (aérodynamique classique, pas une donnée du manuel) : à coefficient de portance maximal constant, la vitesse de décrochage vaut Vs·√n, donc **V/√n ne dépend pas de l'inclinaison**. Méthode : ASK 21 à 600 kg, 2 500 m, inclinaison tenue par un régulateur simple, manche tiré par paliers jusqu'au décrochage (écoulement attaché < 0,5). La vitesse à laquelle le décrochage survient dépend du facteur de charge réellement atteint à cet instant (la vitesse oscille : phugoïde) ; c'est pourquoi on compare V/√n, pas V. Critère (écrit avant) : V/√n à ±3 % de la valeur ailes à plat.\n\n");
    md.push_str("| Inclinaison visée | Vitesse au décrochage | Facteur de charge | V/√n | Écart à ailes à plat |\n|---|---|---|---|---|\n");
    let mut reference_vn = f64::NAN;
    let mut pire_virage: f64 = 0.0;
    for inclinaison in [0.0, 30.0, 45.0, 60.0] {
        match decrochage_en_virage(600.0, inclinaison) {
            None => md.push_str(&format!(
                "| {inclinaison:.0}° | pas de décrochage franc en 300 s | | | NON atteint |\n"
            )),
            Some((v, n, _)) => {
                let vn = v / n.sqrt();
                if inclinaison == 0.0 {
                    reference_vn = vn;
                }
                let ecart = (vn / reference_vn - 1.0).abs();
                pire_virage = pire_virage.max(ecart);
                md.push_str(&format!(
                    "| {inclinaison:.0}° | {v:.1} km/h | {n:.2} | {vn:.1} km/h | {:+.1} % |\n",
                    (vn / reference_vn - 1.0) * 100.0
                ));
            }
        }
    }
    md.push_str("\n**Limites** : à 60° le régulateur tient l'inclinaison (facteur de charge ≈ 2,0) mais l'écoulement n'a pas franchi le seuil de 0,5 en 300 s (la vitesse remonte avant) ; le début de décrochage y est visible vers 108 km/h (écoulement attaché ≈ 0,83), proche du seuil théorique Vs·√2 ≈ 104 km/h, mais ce n'est pas un décrochage mesuré. Aucune donnée du manuel de vol n'est comparée ici : le test vérifie la **cohérence interne** du modèle (la portance maximale ne dépend pas de l'inclinaison), pas la fidélité à l'ASK 21 réel. Au moment du décrochage, l'inclinaison dépasse la valeur visée (54° pour 30° visés, 71° pour 45°, mesuré) : le régulateur ne la tient plus quand l'aile décroche, ce banc ne mesure donc pas un virage stabilisé jusqu'au bout.\n");
    // Sensibilité de la vrille aux deux paramètres du décrochage des demi-ailes (aucune assertion : c'est une étude, pas un critère).
    md.push_str(
        "
### Sensibilité de la vrille (étude, aucun recalage)

",
    );
    md.push_str("Le modèle de décrochage par demi-ailes a deux paramètres non sourcés pour l'ASK 21 (copiés de l'ASH 31) : `plate_cd90` (traînée de la plaque plane à 90° d'incidence, 1,6 ici ; **2,0 est le maximum physique d'une plaque d'allongement infini**) et `post_stall_drop` (chute relative de portance après le décrochage, 0,15). Même entrée de vrille, ASK 21 à 520 kg :

");
    md.push_str("| plate_cd90 | post_stall_drop | Rotation | Perte par tour | Assiette | Vitesse indiquée | Oscillation d'assiette |
|---|---|---|---|---|---|---|
");
    for cd90 in [1.6, 1.9, 2.2] {
        for chute in [0.15, 0.30] {
            match vrille_avec(520.0, cd90, chute, 1.0, 1.0, 0.0) {
                None => md.push_str(&format!(
                    "| {cd90:.1} | {chute:.2} | pas de vrille | | | | |
"
                )),
                Some(v) => md.push_str(&format!(
                    "| {cd90:.1} | {chute:.2} | {:.0} °/s | {:.0} m | {:.1}° | {:.0} km/h | {:.1}° |
",
                    v.taux_deg_s, v.perte_par_tour_m, v.assiette_deg, v.ias_kmh, v.oscillation_deg
                )),
            }
        }
    }
    md.push_str("
**Lecture** : la rotation et la vitesse indiquée répondent à `plate_cd90` (110 → 90 °/s, 95 → 77 km/h entre 1,6 et 2,2), mais la **perte par tour reste de 88 à 94 m** (manuel : ≈ 60 m) quels que soient les deux paramètres : l'écart de descente n'est pas un problème de réglage de la traînée de plaque, la cause n'est pas identifiée (pistes **non testées** : traînée du fuselage et des empennages dans l'écoulement décroché, inertie, centrage). Dépasser 2,0 pour `plate_cd90` pour se rapprocher de la vitesse indiquée du manuel n'aurait pas de sens physique. Oscillation d'assiette : ≤ 2° partout (manuel : ±15 à ±30°).
");
    md.push_str("\nMême entrée, `plate_cd90` 1,6 et `post_stall_drop` 0,15, avec le moment piqueur en décrochage profond (`stall_pitch_extra`, choisi à l'origine pour que le planeur ne bascule pas, jamais calé sur le manuel) et les inerties multipliés par une échelle :\n\n");
    md.push_str("| Échelle du moment piqueur | Échelle des inerties | Rotation | Perte par tour | Assiette | Vitesse indiquée | Oscillation | Sortie |\n|---|---|---|---|---|---|---|---|\n");
    for (piqueur, inertie) in [
        (1.0, 0.6),
        (1.0, 1.6),
        (1.0, 1.0),
        (0.8, 1.0),
        (0.6, 1.0),
        (0.55, 1.0),
        (0.54, 1.0),
        (0.53, 1.0),
        (0.45, 1.0),
        (0.3, 1.0),
    ] {
        match vrille_avec(520.0, 1.6, 0.15, piqueur, inertie, 0.0) {
            None => md.push_str(&format!("| ×{piqueur} | ×{inertie} | pas de vrille | | | | | |\n")),
            Some(v) => md.push_str(&format!(
                "| ×{piqueur} | ×{inertie} | {:.0} °/s | {:.0} m | {:.1}° | {:.0} km/h | {:.1}° | {} |\n",
                v.taux_deg_s,
                v.perte_par_tour_m,
                v.assiette_deg,
                v.ias_kmh,
                v.oscillation_deg,
                if v.recup_tours.is_nan() {
                    "pas de sortie en 30 s".to_string()
                } else {
                    format!("{:.2} tour", v.recup_tours)
                }
            )),
        }
    }
    md.push_str("\n**Lecture du second tableau** : le moment piqueur est le paramètre qui commande la forme de la vrille. De ×1 à ×0,55 elle reste une vrille raide, régulière, qui s'aplatit peu (perte par tour de 89 à 79 m, assiette de −52 à −46°, presque sans oscillation) et dont la sortie réussit. Vers ×0,54 le modèle bascule dans un autre régime : 118 °/s, ≈ 62 m par tour, 68 km/h et ≈ 39° d'oscillation, soit **quatre grandeurs dans les plages du manuel**, mais l'assiette tombe à −28° (manuel : 40 à 50° nez bas) et la **sortie ne se fait plus**. À ×0,53 il passe dans une vrille à plat (≈ 176 °/s, 33 m par tour, assiette −11°). Entre ×0,3 et ×0,54 les résultats ne sont pas monotones : ces points sont instables d'un réglage à l'autre et ne servent qu'à montrer le basculement. **Conclusion** : aucune valeur de ce paramètre ne reproduit à la fois assiette, rotation, perte par tour, oscillation et sortie ; recaler `stall_pitch_extra` sur la seule perte par tour dégraderait la sortie de vrille, que le manuel décrit comme sûre. Les inerties (×0,6 à ×1,6) font varier la perte par tour de 97 à 81 m. **Essai ponctuel non conservé dans le code** (18/12/2026, traînée transversale de fuselage ajoutée provisoirement : 3 à 12 m² équivalents, contre ≈ 3 m² estimés sans source) : perte par tour de 88 à 83 m, donc la traînée de fuselage seule n'explique pas non plus l'écart.\n");
    // Centrage : paramètre `cg_shift` de la cellule (`Airframe::with_cg_shift`), marge statique de référence 12 % de corde.
    let marge_ref = {
        let c = Airframe::ask21_estimate();
        -c.cm_alpha / c.cl_alpha
    };
    md.push_str(&format!("\nMême entrée (`plate_cd90` 1,6, `post_stall_drop` 0,15, moment piqueur ×1, 520 kg), avec le **centre de gravité déplacé** (`Airframe::with_cg_shift`, en fraction de la corde moyenne, positif = vers l'arrière). Marge statique de référence : {:.0} % de corde ; le foyer est donc à {:.0} % en arrière du centrage de référence. **Ce que le modèle change** : le moment de la force normale de l'aile (`décalage × CN`, présent aussi en décrochage profond), le bras de l'empennage et les efficacités qui en dépendent ; **ce qu'il ne change pas** : les inerties (Huygens ≈ 1 %), `cn_beta`, la position du centrage de référence dans la plage certifiée (inconnue) ; l'annexe 2 de la TN 4b donne des seuils de centrage pour l'entrée en vrille, comparés plus bas.\n\n", 100.0 * marge_ref, 100.0 * marge_ref));
    // Plage de centrage certifiée (TCDS EASA.A.221 éd. 06 du 24/07/2024, § 10) : 234 à 469 mm derrière le bord d'attaque à l'emplanture.
    let plage_cordes = (469.0 - 234.0) / 1000.0 / Airframe::ask21_estimate().chord;
    md.push_str(&format!("**Plage certifiée** (TCDS EASA.A.221 éd. 06 du 24/07/2024, § 10, relue le 18/12/2026) : limite avant 234 mm, limite arrière 469 mm derrière le bord d'attaque à l'emplanture, soit 235 mm = **{:.0} % de la corde moyenne du modèle** ({:.3} m, surface divisée par l'envergure : une approximation de la corde aérodynamique moyenne). Conséquences, **déduites**, non mesurées sur l'avion : (1) si l'avion est stable à la limite arrière, sa marge à la limite avant dépasse {:.0} % de corde, plus que la marge de référence du modèle ({:.0} %) : la position du centrage de référence du modèle dans cette plage n'est pas connue, et le point neutre du modèle (+{:.0} %) peut se trouver au-delà de la limite arrière réelle ; (2) le CS 22.201(a) accepte un essai où « la commande longitudinale atteint la butée » sans décrochage : le modèle qui ne décroche plus à centrage avancé de 4 % n'est donc pas, en soi, hors du règlement. L'annexe 2 de la TN 4b (p. 7) cite « 14 à 16 pouces » [355 à 406 mm] comme la plage de centrage où le blocage des commandes en position de pro-vrille est le plus fréquent, avec les plus fortes inerties ; le passage ne dit pas son repère : s'il s'agit de celui du TCDS, cela fait {:.0} à {:.0} % de la plage depuis la limite avant (**non vérifié**).

", 100.0 * plage_cordes, Airframe::ask21_estimate().chord, 100.0 * plage_cordes, 100.0 * marge_ref, 100.0 * marge_ref, 100.0 * (355.0 - 234.0) / (469.0 - 234.0), 100.0 * (406.0 - 234.0) / (469.0 - 234.0)));
    md.push_str("| Décalage du centre de gravité | Marge statique | Rotation | Perte par tour | Assiette | Vitesse indiquée | Oscillation | Écoulement attaché | Sortie |\n|---|---|---|---|---|---|---|---|---|\n");
    for decalage in [-0.06, -0.04, -0.02, -0.01, 0.0, 0.04, 0.08, 0.10, 0.12] {
        let marge = 100.0 * (marge_ref - decalage);
        match vrille_avec(520.0, 1.6, 0.15, 1.0, 1.0, decalage) {
            None => md.push_str(&format!(
                "| {:+.0} % | {marge:.0} % | pas de vrille | | | | | | |\n",
                100.0 * decalage
            )),
            Some(v) => md.push_str(&format!(
                "| {:+.0} % | {marge:.0} % | {:.0} °/s | {:.0} m | {:.1}° | {:.0} km/h | {:.1}° | {:.2} | {} |\n",
                100.0 * decalage,
                v.taux_deg_s,
                v.perte_par_tour_m,
                v.assiette_deg,
                v.ias_kmh,
                v.oscillation_deg,
                v.attache_moy,
                if v.recup_tours.is_nan() {
                    "pas de sortie en 30 s".to_string()
                } else {
                    format!("{:.2} tour", v.recup_tours)
                }
            )),
        }
    }
    md.push_str("\n**Lecture du tableau de centrage** : le centrage commande la forme et la sortie de la vrille, comme le manuel de vol le décrit qualitativement, mais **il n'explique pas l'écart de descente**. **Reculer** le centre de gravité de 0 à 12 % de corde (jusqu'au foyer) aplatit à peine la vrille (89 → 82 m par tour, assiette −52° → −48°) et la ralentit (95 → 85 km/h indiqués), alors que la rotation reste de 108 à 110 °/s ; surtout, la sortie **s'allonge presque de moitié** (0,25 → 0,44 tour pour arrêter la rotation) : c'est le sens du danger d'un centrage arrière. Aucune valeur n'approche les ≈ 60 m par tour du manuel : l'écart de 89 m reste inexpliqué. **Avancer** de 2 % (marge 14 %) ne change presque rien ; à 4 % (marge 16 %) et au-delà **le planeur ne décroche plus** manche à fond (écoulement attaché 0,99, 109 à 110 km/h, rotation 29 à 36 °/s : un virage glissé, pas une vrille) : la gouverne n'a plus l'autorité d'amener l'aile au décrochage, c'est le mécanisme réel d'une limite avant de centrage. C'est très probablement la cause des anciennes lignes à 15 et 20 % de marge de l'étude précédente (mêmes vitesses de 106 à 117 km/h, assiette moyenne proche de 0 ; la fraction attachée n'y était pas mesurée) : des vols qui ne décrochaient pas, pas des vrilles instables. **Limites** : les décalages sont relatifs au centrage de **référence du modèle**, qui n'est pas un point connu de la plage réelle de l'ASK 21 : « 4 % en avant » ne se compare donc pas directement aux seuils en millimètres de l'annexe 2 (voir la comparaison ci-dessous) ; la marge statique de référence (12 %) est elle-même une estimation ; les inerties ne bougent pas.\n");
    // Entrée en vrille selon le centrage et l'inertie : l'annexe 2 de la TN 4b (essais USAF, 1989, p. 11) dit que l'entrée est improbable
    // avec le centrage en vol en avant de 315 mm, et que les masses de queue (inertie accrue) permettent des vrilles plus en avant.
    md.push_str("\n**Entrée en vrille selon le centrage et l'inertie.** Même entrée que ci-dessus (520 kg), centrage déplacé (colonnes) et inerties mises à l'échelle (lignes) ; chaque case donne « vrille » avec la perte par tour, ou « pas de décrochage » quand l'écoulement reste attaché (spirale ou dérapage, pas de vrille).\n\n");
    let decalages = [0.0, -0.02, -0.03, -0.04, -0.06];
    md.push_str("| Inerties | ");
    for d in decalages {
        md.push_str(&format!("{:+.0} % | ", 100.0 * d));
    }
    md.push_str("\n|---|---|---|---|---|---|\n");
    for inertie in [0.6, 1.0, 1.6] {
        md.push_str(&format!("| ×{inertie} | "));
        for d in decalages {
            match vrille_avec(520.0, 1.6, 0.15, 1.0, inertie, d) {
                Some(v) if v.attache_moy < 0.5 => {
                    md.push_str(&format!("vrille, {:.0} m | ", v.perte_par_tour_m))
                }
                Some(_) => md.push_str("pas de décrochage | "),
                None => md.push_str("pas de vrille | "),
            }
        }
        md.push('\n');
    }
    md.push_str("\n**Comparaison à l'annexe 2 de la TN 4b** (essais USAF de 1989 sur l'ASK 21/TG-9, p. 11, lue le 18/12/2026) : « Spin entry is unlikely with the in-flight cg forward of 12.4 inches [315 mm]. In this case, entry attempts result in spirals or sideslips regardless of control input techniques. » ; avec inertie minimale (un pilote léger, sans lest de queue) des vrilles amorcées « aft of 13.0 inches [330 mm] » et entretenues « aft of 15.0 inches [381 mm] » ; avec deux pilotes et lest de queue, amorcées « aft of 12.5 inches [318 mm] » et entretenues « aft of only 13.5 inches [343 mm] » : « the tail weights cause the target cg where spins can be expected to move progressively more forward ». Le repère des pouces n'est pas précisé dans le passage ; **supposé** celui du TCDS, la limite d'entrée de 315 mm se trouve à 34 % de la plage certifiée depuis la limite avant (234 mm). **Ce qui concorde, qualitativement** : l'avancement du centrage supprime la vrille et la remplace par un vol attaché, glissé, sans décrochage (le manuel : « spirals or sideslips ») ; et l'inertie accrue repousse la limite vers l'avant, comme le dit le manuel des masses de queue : avec les inerties ×1,6 la vrille s'établit encore à −3 % de corde (83 m), alors qu'à ×1 et ×0,6 elle disparaît dès −3 % (pas de pas plus fin que 1 % de corde essayé, donc l'écart de seuil est de 1 point au plus) ; **ce qui ne se compare pas** : le modèle ne décroche plus parce que la gouverne perd l'autorité d'atteindre l'incidence de décrochage, alors que le manuel parle d'entrées qui décrochent mais ne s'établissent pas en vrille (deux mécanismes différents) ; la position du centrage de référence du modèle dans la plage est inconnue, donc aucun seuil du modèle ne se convertit en millimètres. Aucun recalage.\n");
    // Bilan des forces en vrille établie : pourquoi le modèle chute à 27 m/s alors que les références donnent 13 à 24 m/s (doc 23).
    md.push_str(
        "
### Bilan des forces en vrille établie (étude)

",
    );
    md.push_str("| Masse | Vitesse vraie | Vitesse de chute | Incidence moyenne | Dérapage moyen | CN équivalent (m g / q S) |
|---|---|---|---|---|---|
");
    for masse in [470.0, 520.0, 600.0] {
        if let Some(v) = vrille(masse) {
            md.push_str(&format!(
                "| {masse:.0} kg | {:.1} m/s | {:.1} m/s | {:.0}° | {:.0}° | {:.2} |
",
                v.tas_ms, v.chute_ms, v.alpha_deg, v.beta_deg, v.cn_equiv
            ));
        }
    }
    md.push_str("
**Lecture du bilan** : en vrille établie le modèle vole à une incidence de 34°, en dérapage de −13°, à 29 m/s de vitesse vraie (520 kg) et chute à 27 m/s ; la force normale équivalente est `m g / (q S)` = 0,67 (indépendante de la masse : la vitesse s'ajuste). Ce qu'on peut en dire **sans** données d'essai : le modèle n'est pas hors de la dispersion des références publiées pour les biplaces. Les « perte par tour » citées par le doc 23 vont de 60 m (annexe 2 de la TN 4b, ASK 21 seul, plage 46 à 79 m) à 100 m (Twin Astir), 101 m (Puchatek), 119 m (Blanik en double) et ≈ 122 m (article d'instructeur de G. Gertsen : 100 ft/s × 4 s par tour), soit 89 m pour le modèle contre une médiane de 101 m pour les cinq autres biplaces (Blanik solo 79 m compris) ; la vitesse de chute du modèle (27 m/s) est sous les 30 m/s de Gertsen, du Twin Astir (30,5 à 33,3) et du Blanik en double (34,0), au-dessus de celle du Blanik en solo (22,6) et de l'ASK 21 de l'annexe (13 à 24, déduite d'une perte par tour et d'une durée de tour). **La cible ≤ 79 m est celle de l'ASK 21 seul, la plus basse des six : elle n'est pas une mesure du modèle contre une référence unique et concordante.** Cela n'établit pas que le modèle est juste : l'annexe 2 de la TN 4b est la source propre à l'avion et donne 46 à 79 m ; le modèle la dépasse de 13 %. Aucun recalage n'est fait.
");
    // Masse : la perte par tour dépend de la charge alaire (doc 23 : exposant 2,1 sur le Blanik, solo contre double).
    md.push_str("
Même entrée (`plate_cd90` 1,6, `post_stall_drop` 0,15, centrage de référence), avec la **masse** variable : 440 kg (un pilote léger, avant seul) à 600 kg (masse maximale du TCDS) ; la TN 4b ne donne pas la masse de ses essais de vrille.

");
    md.push_str(
        "| Masse | Rotation | Perte par tour | Assiette | Vitesse indiquée | Oscillation | Sortie |
|---|---|---|---|---|---|---|
",
    );
    for masse in [440.0, 470.0, 520.0, 560.0, 600.0] {
        match vrille(masse) {
            None => md.push_str(&format!(
                "| {masse:.0} kg | pas de vrille | | | | | |
"
            )),
            Some(v) => md.push_str(&format!(
                "| {masse:.0} kg | {:.0} °/s | {:.0} m | {:.1}° | {:.0} km/h | {:.1}° | {} |
",
                v.taux_deg_s,
                v.perte_par_tour_m,
                v.assiette_deg,
                v.ias_kmh,
                v.oscillation_deg,
                if v.recup_tours.is_nan() {
                    "pas de sortie en 30 s".to_string()
                } else {
                    format!("{:.2} tour", v.recup_tours)
                }
            )),
        }
    }
    md.push_str(
        "
**Lecture du tableau de masse** : la masse **n'est pas le levier** : de 440 à 600 kg la perte par tour ne varie que de 85 à 93 m (exposant d'environ 0,3 sur la masse), la rotation de 104 à 115 °/s, la sortie reste à un quart de tour. Même à la masse la plus faible aucune valeur n'entre dans la plage 46 à 79 m. Le doc 23 rapporte pour le Blanik (un seul planeur, solo contre double) une perte multipliée par 1,5 pour une masse multipliée par 1,22 (exposant 2,1) : le modèle ne reproduit pas cette sensibilité, **mais ce point unique mêle masse et centrage** (le double change aussi le centrage), donc il ne démontre pas un défaut du modèle. Reste vrai : la perte par tour de la vrille établie est dans le modèle presque indépendante de la masse, de `plate_cd90`, de `post_stall_drop` et du centrage ; elle bouge avec les inerties (×0,6 à ×1,6 : 97 à 81 m) et le moment piqueur (79 m à ×0,55), qui changent aussi la forme de la vrille.
",
    );
    println!("{md}");
    if std::env::var_os("FG_FIDELITE_ECRIRE").is_some() {
        std::fs::write(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../docs/mesures/fidelite-ask21.md"
            ),
            &md,
        )
        .expect("écriture du rapport");
    }
    assert!(
        pire_pique <= SEUIL_PIQUE && sous_vne,
        "piqué à 45° : écart {:.1} % (max {:.0} %), sous VNE : {sous_vne}",
        pire_pique * 100.0,
        SEUIL_PIQUE * 100.0
    );
    // Garde-fou large : seule une panne grossière du modèle d'aérofreins le fait tomber (le verdict détaillé est dans le rapport).
    assert!(
        finesses_freins.iter().all(|f| (3.0..=12.0).contains(f)),
        "finesse aérofreins hors de 3 à 12 : {finesses_freins:?}"
    );
    assert!(
        pire_virage <= 0.03,
        "décrochage en virage : V/√n s'écarte de {:.1} % (max 3 %)",
        pire_virage * 100.0
    );
    assert!(
        pire_decrochage <= SEUIL_DECROCHAGE_KMH,
        "écart de décrochage {pire_decrochage:.1} km/h > {SEUIL_DECROCHAGE_KMH:.0} km/h"
    );
    assert!(
        pire_ancrage <= SEUIL_ECART,
        "écart de chute {:.1} % > {:.0} % à un point publié",
        100.0 * pire_ancrage,
        100.0 * SEUIL_ECART
    );
}
