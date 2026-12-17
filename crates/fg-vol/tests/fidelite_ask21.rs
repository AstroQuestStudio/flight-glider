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
        pire_ancrage <= SEUIL_ECART,
        "écart de chute {:.1} % > {:.0} % à un point publié",
        100.0 * pire_ancrage,
        100.0 * SEUIL_ECART
    );
}
