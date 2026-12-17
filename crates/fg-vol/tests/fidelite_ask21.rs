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
    let mut cellule = Airframe::ask21_estimate();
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
    let mut cellule = Airframe::ask21_estimate();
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
