//! Analyse d'une trace IGC : le débrief d'un vol à voile (ascendances, transitions, finesse).
//!
//! Marche sur nos traces de simulation comme sur de vraies traces (avec consentement écrit, `CONTRIBUTING.md` §5), ce qui permet
//! de comparer le simulateur au réel avec le même outil.
//!
//! Les seuils sont des **choix** documentés ici, pas des normes : spirale = taux de virage lissé sur 12 s supérieur à
//! 4 °/s, ascendance = spirale d'au moins 20 s qui gagne de la hauteur, vol à l'arrêt = vitesse sol sous 12 m/s. Les gains sont lus sur
//! l'altitude GNSS. Rien ici n'est un calcul de performance homologué.

use crate::{Fix, parse_b};

/// Taux de virage lissé (°/s) au-delà duquel on considère que le pilote spirale.
const SEUIL_VIRAGE_DEG_S: f64 = 4.0;
/// Demi-fenêtre (s) du lissage du taux de virage.
const DEMI_FENETRE_S: f64 = 6.0;
/// Écart maximal (s) entre deux fixations spiralées pour qu'elles forment une seule ascendance.
const TROU_MAX_S: f64 = 8.0;
/// Durée minimale (s) d'une spirale pour compter comme ascendance.
const DUREE_MIN_MONTEE_S: f64 = 20.0;
/// Vitesse sol (m/s) en dessous de laquelle le planeur est considéré à l'arrêt (avant le décollage, après l'atterrissage).
const VITESSE_ARRET_MS: f64 = 12.0;
/// Rayon moyen de la Terre (m), pour les distances.
const RAYON_TERRE_M: f64 = 6_371_000.0;

/// Une ascendance exploitée en spirale.
#[derive(Clone, Debug, PartialEq)]
pub struct Montee {
    pub debut_s: u32,
    pub duree_s: f64,
    /// Gain d'altitude GNSS entre le début et la fin de la spirale (m).
    pub gain_m: f64,
    /// Taux de montée moyen (m/s).
    pub taux_ms: f64,
    pub lat: f64,
    pub lon: f64,
}

/// Une transition entre deux ascendances (ou entre la dernière et l'atterrissage).
#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    pub debut_s: u32,
    pub duree_s: f64,
    pub distance_m: f64,
    /// Altitude perdue (m, positive si le planeur descend).
    pub perte_m: f64,
    /// Finesse sol (distance / perte), seulement si la perte dépasse 20 m et la durée 20 s.
    pub finesse: Option<f64>,
    pub vitesse_sol_kmh: f64,
}

/// Résultat de l'analyse.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Analyse {
    pub fixes: usize,
    /// Durée entre le décollage et l'atterrissage estimés (s).
    pub duree_s: f64,
    pub alt_min_m: f64,
    pub alt_max_m: f64,
    /// Distance parcourue sur la trace (m), spirales comprises.
    pub distance_m: f64,
    /// Fraction du temps passée en spirale (0 à 1).
    pub part_spirale: f64,
    pub montees: Vec<Montee>,
    pub transitions: Vec<Transition>,
    /// Distance libre estimée avec jusqu'à trois points tournants (m), voir `distance`.
    pub distance_libre_m: f64,
    /// Meilleur triangle FAI estimé (périmètre en m), s'il y en a un.
    pub triangle_fai_m: Option<f64>,
}

impl Analyse {
    /// Gain total des ascendances (m).
    pub fn gain_total_m(&self) -> f64 {
        self.montees.iter().map(|m| m.gain_m).sum()
    }
    /// Meilleur taux de montée moyen d'une ascendance (m/s).
    pub fn meilleur_taux_ms(&self) -> Option<f64> {
        self.montees.iter().map(|m| m.taux_ms).reduce(f64::max)
    }
    /// Taux de montée moyen pondéré par la durée, toutes ascendances confondues (m/s).
    pub fn taux_moyen_ms(&self) -> Option<f64> {
        let d: f64 = self.montees.iter().map(|m| m.duree_s).sum();
        (d > 0.0).then(|| self.gain_total_m() / d)
    }
    /// Finesse moyenne des transitions qui en ont une (distance totale / perte totale).
    pub fn finesse_transitions(&self) -> Option<f64> {
        let (dist, perte) = self
            .transitions
            .iter()
            .filter(|t| t.finesse.is_some())
            .fold((0.0, 0.0), |(d, p), t| (d + t.distance_m, p + t.perte_m));
        (perte > 0.0).then(|| dist / perte)
    }
}

/// Lit les enregistrements B d'un texte IGC (les autres lignes sont ignorées).
pub fn lire_igc(texte: &str) -> Vec<Fix> {
    texte.lines().filter_map(parse_b).collect()
}

/// Distance en grand cercle (m).
pub(crate) fn distance_m(a: &Fix, b: &Fix) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dl = (b.lon - a.lon).to_radians();
    let h = ((p2 - p1) / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * RAYON_TERRE_M * h.sqrt().asin()
}

/// Route initiale de `a` vers `b` (rad, 0 = nord, sens horaire).
fn route_rad(a: &Fix, b: &Fix) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dl = (b.lon - a.lon).to_radians();
    (dl.sin() * p2.cos()).atan2(p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos())
}

/// Écart d'angle ramené dans ]−π ; π].
fn ecart_angle(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    let r = (a + std::f64::consts::PI).rem_euclid(t) - std::f64::consts::PI;
    if r <= -std::f64::consts::PI { r + t } else { r }
}

/// Analyse une trace. Les fixations dont l'heure ne croît pas (ou saute de plus de 60 s) sont écartées ; un passage à minuit
/// est géré. Une trace de moins de 10 fixations donne une analyse vide.
pub fn analyser(fixes: &[Fix]) -> Analyse {
    // Temps continu en secondes (passage de minuit géré), fixations utilisables seulement.
    let mut pts: Vec<(f64, Fix)> = Vec::with_capacity(fixes.len());
    let mut jour = 0.0;
    for f in fixes {
        if let Some((t_prec, _)) = pts.last() {
            let mut t = f64::from(f.time_s) + jour;
            if t < *t_prec - 43_200.0 {
                jour += 86_400.0;
                t += 86_400.0;
            }
            let dt = t - t_prec;
            if dt <= 0.0 || dt > 60.0 {
                continue;
            }
            pts.push((t, *f));
        } else {
            pts.push((f64::from(f.time_s), *f));
        }
    }
    if pts.len() < 10 {
        return Analyse {
            fixes: pts.len(),
            ..Analyse::default()
        };
    }

    // Vitesse sol de chaque segment [i, i+1].
    let vit: Vec<f64> = pts
        .windows(2)
        .map(|w| distance_m(&w[0].1, &w[1].1) / (w[1].0 - w[0].0))
        .collect();
    // Décollage et atterrissage : premier et dernier segment au-dessus de la vitesse d'arrêt.
    let (Some(deb), Some(fin)) = (
        vit.iter().position(|v| *v > VITESSE_ARRET_MS),
        vit.iter().rposition(|v| *v > VITESSE_ARRET_MS),
    ) else {
        return Analyse {
            fixes: pts.len(),
            ..Analyse::default()
        };
    };
    if fin <= deb + 5 {
        return Analyse {
            fixes: pts.len(),
            ..Analyse::default()
        };
    }
    let vol = &pts[deb..=fin + 1];
    let n = vol.len();
    let t0 = vol[0].0;

    // Taux de virage lissé (rad/s) sur chaque point.
    let routes: Vec<f64> = vol
        .windows(2)
        .map(|w| route_rad(&w[0].1, &w[1].1))
        .collect();
    let mut virage = vec![0.0f64; n];
    for (i, v) in virage.iter_mut().enumerate() {
        let (mut somme, mut temps) = (0.0, 0.0);
        for j in 1..routes.len() {
            let t = vol[j].0;
            if (t - vol[i].0).abs() <= DEMI_FENETRE_S {
                somme += ecart_angle(routes[j] - routes[j - 1]);
                temps += vol[j].0 - vol[j - 1].0;
            }
        }
        *v = if temps > 0.0 { somme / temps } else { 0.0 };
    }
    let spirale: Vec<bool> = virage
        .iter()
        .map(|w| w.abs().to_degrees() > SEUIL_VIRAGE_DEG_S)
        .collect();

    // Spirales : suites de points spiralés, trous de moins de TROU_MAX_S recollés.
    let mut plages: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < n {
        if spirale[i] {
            let mut j = i;
            let mut k = i + 1;
            while k < n {
                if spirale[k] {
                    j = k;
                } else if vol[k].0 - vol[j].0 > TROU_MAX_S {
                    break;
                }
                k += 1;
            }
            plages.push((i, j));
            i = j + 1;
        } else {
            i += 1;
        }
    }
    let alt = |i: usize| f64::from(vol[i].1.gnss_alt);
    // Une ascendance est une spirale qui gagne de la hauteur : une spirale qui en perd (descente en virage, ou
    // planeur sans pilote qui s'enroule) n'en est pas une.
    plages.retain(|&(a, b)| vol[b].0 - vol[a].0 >= DUREE_MIN_MONTEE_S && alt(b) > alt(a));

    let montees: Vec<Montee> = plages
        .iter()
        .map(|&(a, b)| {
            let duree = vol[b].0 - vol[a].0;
            let gain = alt(b) - alt(a);
            Montee {
                debut_s: vol[a].1.time_s,
                duree_s: duree,
                gain_m: gain,
                taux_ms: gain / duree,
                lat: vol[a].1.lat,
                lon: vol[a].1.lon,
            }
        })
        .collect();

    // Transitions : entre la fin d'une spirale et le début de la suivante, puis jusqu'à l'atterrissage. Le début du vol
    // (remorquage ou treuil) n'est pas une transition, sauf s'il n'y a aucune spirale.
    let mut transitions = Vec::new();
    let mut bornes: Vec<(usize, usize)> = Vec::new();
    for w in plages.windows(2) {
        bornes.push((w[0].1, w[1].0));
    }
    if let Some(&(_, b)) = plages.last() {
        if b + 1 < n {
            bornes.push((b, n - 1));
        }
    } else {
        // Aucune spirale : tout le vol est une seule transition (vol plané ; un lancement éventuel y est compris).
        bornes.push((0, n - 1));
    }
    for (a, b) in bornes {
        let duree = vol[b].0 - vol[a].0;
        if duree <= 0.0 {
            continue;
        }
        let distance: f64 = (a..b).map(|k| distance_m(&vol[k].1, &vol[k + 1].1)).sum();
        let perte = alt(a) - alt(b);
        transitions.push(Transition {
            debut_s: vol[a].1.time_s,
            duree_s: duree,
            distance_m: distance,
            perte_m: perte,
            finesse: (perte > 20.0 && duree >= 20.0).then(|| distance / perte),
            vitesse_sol_kmh: distance / duree * 3.6,
        });
    }

    let temps_spirale: f64 = plages.iter().map(|&(a, b)| vol[b].0 - vol[a].0).sum();
    let duree = vol[n - 1].0 - t0;
    let trace_vol: Vec<Fix> = vol.iter().map(|p| p.1).collect();
    Analyse {
        fixes: pts.len(),
        duree_s: duree,
        alt_min_m: vol
            .iter()
            .map(|p| f64::from(p.1.gnss_alt))
            .fold(f64::MAX, f64::min),
        alt_max_m: vol
            .iter()
            .map(|p| f64::from(p.1.gnss_alt))
            .fold(f64::MIN, f64::max),
        distance_m: vol.windows(2).map(|w| distance_m(&w[0].1, &w[1].1)).sum(),
        part_spirale: if duree > 0.0 {
            temps_spirale / duree
        } else {
            0.0
        },
        montees,
        transitions,
        distance_libre_m: crate::distance::distance_libre_m(&trace_vol).unwrap_or(0.0),
        triangle_fai_m: crate::distance::triangle_fai_m(&trace_vol),
    }
}

fn hms(s: u32) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600 % 24, s / 60 % 60, s % 60)
}

/// Le débrief en texte, pour le terminal ou l'écran de bilan.
/// Tableau comparatif de deux vols : une ligne par indicateur, avec l'écart de B par rapport à A. Les indicateurs absents d'un
/// vol (pas d'ascendance, pas de transition chiffrée, pas de triangle) s'affichent « — » et n'ont pas d'écart. Une analyse vide
/// (trace trop courte) rend un message à la place du tableau.
pub fn comparer(a: &Analyse, b: &Analyse) -> String {
    use std::fmt::Write;
    if a.duree_s <= 0.0 || b.duree_s <= 0.0 {
        return "Comparaison impossible : une des deux traces est trop courte ou sans vol détecté.\n".to_string();
    }
    fn ligne(
        o: &mut String,
        nom: &str,
        a: Option<f64>,
        b: Option<f64>,
        decimales: usize,
        unite: &str,
    ) {
        let cellule = |v: Option<f64>| {
            v.map_or_else(|| "—".to_string(), |v| format!("{v:.decimales$} {unite}"))
        };
        let ecart = match (a, b) {
            (Some(a), Some(b)) => format!("{:+.decimales$} {unite}", b - a),
            _ => "—".to_string(),
        };
        let _ = writeln!(
            o,
            "{nom:<32} {:>14} {:>14} {ecart:>14}",
            cellule(a),
            cellule(b)
        );
    }
    let mut o = String::new();
    let _ = writeln!(
        o,
        "{:<32} {:>14} {:>14} {:>14}",
        "", "Vol A", "Vol B", "B − A"
    );
    ligne(
        &mut o,
        "Durée",
        Some(a.duree_s / 60.0),
        Some(b.duree_s / 60.0),
        0,
        "min",
    );
    ligne(
        &mut o,
        "Distance parcourue",
        Some(a.distance_m / 1000.0),
        Some(b.distance_m / 1000.0),
        1,
        "km",
    );
    ligne(
        &mut o,
        "Altitude maximale",
        Some(a.alt_max_m),
        Some(b.alt_max_m),
        0,
        "m",
    );
    ligne(
        &mut o,
        "Part de spirale",
        Some(100.0 * a.part_spirale),
        Some(100.0 * b.part_spirale),
        0,
        "%",
    );
    ligne(
        &mut o,
        "Ascendances exploitées",
        Some(a.montees.len() as f64),
        Some(b.montees.len() as f64),
        0,
        "",
    );
    ligne(
        &mut o,
        "Gain total des ascendances",
        Some(a.gain_total_m()),
        Some(b.gain_total_m()),
        0,
        "m",
    );
    ligne(
        &mut o,
        "Taux moyen de montée",
        a.taux_moyen_ms(),
        b.taux_moyen_ms(),
        1,
        "m/s",
    );
    ligne(
        &mut o,
        "Meilleure ascendance",
        a.meilleur_taux_ms(),
        b.meilleur_taux_ms(),
        1,
        "m/s",
    );
    ligne(
        &mut o,
        "Finesse des transitions",
        a.finesse_transitions(),
        b.finesse_transitions(),
        0,
        "",
    );
    ligne(
        &mut o,
        "Distance libre estimée",
        Some(a.distance_libre_m / 1000.0),
        Some(b.distance_libre_m / 1000.0),
        1,
        "km",
    );
    ligne(
        &mut o,
        "Triangle FAI estimé",
        a.triangle_fai_m.map(|m| m / 1000.0),
        b.triangle_fai_m.map(|m| m / 1000.0),
        1,
        "km",
    );
    o
}

pub fn rapport(a: &Analyse) -> String {
    use std::fmt::Write;
    let mut o = String::new();
    if a.duree_s <= 0.0 {
        return "Débrief impossible : trace trop courte ou sans vol détecté.\n".to_string();
    }
    let _ = writeln!(
        o,
        "Vol de {:.0} min, {:.1} km parcourus, altitude {:.0} à {:.0} m, {:.0} % du temps en spirale.",
        a.duree_s / 60.0,
        a.distance_m / 1000.0,
        a.alt_min_m,
        a.alt_max_m,
        100.0 * a.part_spirale
    );
    if a.montees.is_empty() {
        let _ = writeln!(o, "Aucune ascendance exploitée détectée.");
    } else {
        let _ = writeln!(
            o,
            "{} ascendance(s), gain total {:.0} m, taux moyen {:+.1} m/s, meilleur {:+.1} m/s :",
            a.montees.len(),
            a.gain_total_m(),
            a.taux_moyen_ms().unwrap_or(0.0),
            a.meilleur_taux_ms().unwrap_or(0.0)
        );
        for (i, m) in a.montees.iter().enumerate() {
            let _ = writeln!(
                o,
                "  {}. {} · {:.0} s · {:+.0} m · {:+.1} m/s",
                i + 1,
                hms(m.debut_s),
                m.duree_s,
                m.gain_m,
                m.taux_ms
            );
        }
    }
    if let Some(f) = a.finesse_transitions() {
        let _ = writeln!(o, "Finesse moyenne des transitions : {f:.0}.");
    }
    if a.distance_libre_m >= 10_000.0 {
        let _ = write!(
            o,
            "Distance libre estimée (3 points tournants) : {:.1} km",
            a.distance_libre_m / 1000.0
        );
        if let Some(t) = a.triangle_fai_m {
            let _ = write!(o, " ; meilleur triangle FAI estimé : {:.1} km", t / 1000.0);
        }
        let _ = writeln!(o, " (estimation, ni OLC ni homologuée).");
    }
    for (i, t) in a.transitions.iter().enumerate() {
        let _ = writeln!(
            o,
            "  transition {} · {} · {:.1} km en {:.0} s à {:.0} km/h sol · {:+.0} m · {}",
            i + 1,
            hms(t.debut_s),
            t.distance_m / 1000.0,
            t.duree_s,
            t.vitesse_sol_kmh,
            -t.perte_m,
            t.finesse
                .map_or("finesse non évaluée".to_string(), |f| format!(
                    "finesse {f:.0}"
                ))
        );
    }
    let _ = writeln!(
        o,
        "Seuils choisis : spirale > {SEUIL_VIRAGE_DEG_S:.0} °/s lissé sur {:.0} s, ascendance ≥ {DUREE_MIN_MONTEE_S:.0} s ; altitudes GNSS ; analyse non homologuée.",
        2.0 * DEMI_FENETRE_S
    );
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trace synthétique : une fixation par seconde, point de départ vers l'est puis spirale, puis transition.
    struct Trace {
        fixes: Vec<Fix>,
        t: u32,
        x: f64,
        y: f64,
        cap: f64,
        alt: f64,
    }

    impl Trace {
        fn new() -> Self {
            Self {
                fixes: Vec::new(),
                t: 36_000,
                x: 0.0,
                y: 0.0,
                cap: 0.0,
                alt: 800.0,
            }
        }
        fn pas(&mut self, v: f64, virage_deg_s: f64, vz: f64) {
            self.cap += virage_deg_s.to_radians();
            self.x += v * self.cap.sin();
            self.y += v * self.cap.cos();
            self.alt += vz;
            self.t += 1;
            let lat = 45.0 + self.y / 111_195.0;
            let lon = 5.0 + self.x / (111_195.0 * 45.0f64.to_radians().cos());
            self.fixes.push(Fix {
                time_s: self.t,
                lat,
                lon,
                press_alt: self.alt as i32,
                gnss_alt: self.alt as i32,
            });
        }
        fn rouler(&mut self, secondes: u32) {
            for _ in 0..secondes {
                self.pas(0.5, 0.0, 0.0);
            }
        }
        fn planer(&mut self, secondes: u32, v: f64, chute: f64) {
            for _ in 0..secondes {
                self.pas(v, 0.0, -chute);
            }
        }
        fn spiraler(&mut self, secondes: u32, v: f64, taux: f64) {
            for _ in 0..secondes {
                self.pas(v, 12.0, taux);
            }
        }
    }

    #[test]
    fn une_trace_connue_donne_les_ascendances_et_la_finesse_attendues() {
        let mut t = Trace::new();
        t.rouler(60); // au sol
        t.planer(120, 25.0, -2.0); // lancement simplifié : montée en ligne droite
        t.planer(300, 25.0, 0.7); // transition : finesse 25/0,7 = 35,7
        t.spiraler(300, 25.0, 2.0); // ascendance à +2,0 m/s pendant 300 s
        t.planer(300, 25.0, 0.7);
        t.spiraler(120, 25.0, 1.0); // ascendance plus faible
        t.planer(200, 25.0, 0.7);
        t.rouler(60); // posé
        let a = analyser(&t.fixes);

        assert_eq!(a.montees.len(), 2, "{a:#?}");
        let (m1, m2) = (&a.montees[0], &a.montees[1]);
        assert!((m1.taux_ms - 2.0).abs() < 0.15, "taux 1 {}", m1.taux_ms);
        assert!((m1.duree_s - 300.0).abs() < 25.0, "durée 1 {}", m1.duree_s);
        assert!((m2.taux_ms - 1.0).abs() < 0.15, "taux 2 {}", m2.taux_ms);
        assert!(
            (a.meilleur_taux_ms().unwrap() - 2.0).abs() < 0.15,
            "meilleur {:?}",
            a.meilleur_taux_ms()
        );
        let f = a.finesse_transitions().expect("finesse");
        assert!((f - 25.0 / 0.7).abs() < 3.0, "finesse {f}");
        // Le décollage est bien détecté : le roulage à 0,5 m/s n'entre pas dans la durée du vol.
        assert!(
            (a.duree_s - (120.0 + 300.0 + 300.0 + 300.0 + 120.0 + 200.0)).abs() < 40.0,
            "durée {}",
            a.duree_s
        );
    }

    #[test]
    fn un_vol_en_ligne_droite_n_a_aucune_ascendance() {
        let mut t = Trace::new();
        t.rouler(30);
        t.planer(600, 28.0, 0.8);
        let a = analyser(&t.fixes);
        assert!(a.montees.is_empty(), "{a:#?}");
        assert!(a.part_spirale < 0.01);
        assert!(rapport(&a).contains("Aucune ascendance"));
    }

    #[test]
    fn une_trace_trop_courte_ou_a_l_arret_donne_une_analyse_vide() {
        assert_eq!(analyser(&[]).duree_s, 0.0);
        let mut t = Trace::new();
        t.rouler(100);
        assert_eq!(analyser(&t.fixes).duree_s, 0.0);
        assert!(rapport(&analyser(&t.fixes)).contains("impossible"));
    }

    #[test]
    fn le_passage_de_minuit_n_invente_pas_de_trou() {
        let mut t = Trace::new();
        t.t = 86_400 - 300;
        t.rouler(20);
        t.planer(400, 25.0, 0.7); // franchit minuit
        for f in &mut t.fixes {
            f.time_s %= 86_400;
        }
        let a = analyser(&t.fixes);
        assert!(a.duree_s > 350.0, "durée {}", a.duree_s);
    }

    #[test]
    fn la_lecture_igc_relit_ce_que_le_format_ecrit() {
        let f = Fix {
            time_s: 43_200,
            lat: 45.656,
            lon: 4.910,
            press_alt: 500,
            gnss_alt: 505,
        };
        let texte = format!("HFDTE211126\n{}\nLXXX commentaire\n", crate::format_b(&f));
        let lus = lire_igc(&texte);
        assert_eq!(lus.len(), 1);
        assert_eq!(lus[0].gnss_alt, 505);
    }

    /// Générateur congruentiel déterministe : le test rejoue exactement la même suite de mutations.
    fn lcg(x: &mut u64) -> u64 {
        *x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *x >> 33
    }

    #[test]
    fn une_trace_mutee_au_hasard_ne_fait_jamais_paniquer_la_lecture_ni_l_analyse() {
        let mut tr = Trace::new();
        tr.rouler(30);
        tr.planer(80, 25.0, -2.0);
        tr.spiraler(120, 25.0, 2.0);
        tr.planer(80, 25.0, 0.7);
        let mut w = crate::IgcWriter::new((18, 12, 26), "Pilote d'essai", "ASK 21", "SIM");
        for f in &tr.fixes {
            w.push(*f);
        }
        let base = w.render();
        let morceaux = [
            "é",
            "日本",
            "\u{0}",
            "B",
            "9",
            "N",
            "-",
            " ",
            "\r",
            "\n",
            "\u{1F6E9}",
        ];
        let mut x = 0x5eed_u64;
        let (mut lues, mut analysees) = (0usize, 0usize);
        for _ in 0..3_000 {
            let mut s = base.clone();
            for _ in 0..1 + lcg(&mut x) % 5 {
                let octets: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
                if octets.is_empty() {
                    break;
                }
                let i = octets[(lcg(&mut x) as usize) % octets.len()];
                match lcg(&mut x) % 5 {
                    0 => s.insert_str(i, morceaux[(lcg(&mut x) as usize) % morceaux.len()]),
                    1 => {
                        let c = s[i..].chars().next().map_or(0, char::len_utf8);
                        s.replace_range(
                            i..i + c,
                            morceaux[(lcg(&mut x) as usize) % morceaux.len()],
                        );
                    }
                    2 => s.truncate(i),
                    3 => {
                        let fin = octets
                            .iter()
                            .copied()
                            .find(|&o| o > i + (lcg(&mut x) as usize) % 200)
                            .unwrap_or(s.len());
                        s.replace_range(i..fin, "");
                    }
                    _ => {
                        let ligne: String = s[i..].lines().next().unwrap_or("").to_string();
                        s.insert_str(i, &format!("{ligne}\n"));
                    }
                }
            }
            let fixes = lire_igc(&s);
            lues += fixes.len();
            let a = analyser(&fixes);
            analysees += a.montees.len();
        }
        // Le test ne vaut que si la lecture lit encore quelque chose.
        assert!(
            lues > 100_000,
            "mutations trop destructrices : {lues} fixations lues"
        );
        let _ = analysees;
    }

    #[test]
    fn des_fixations_aux_valeurs_extremes_ne_font_pas_paniquer_l_analyse() {
        let valeurs_i32 = [i32::MIN, -1, 0, 1, i32::MAX];
        let valeurs_f = [
            -90.0,
            -180.0,
            0.0,
            180.0,
            90.0,
            1e300,
            -1e300,
            f64::NAN,
            f64::INFINITY,
        ];
        let mut x = 7u64;
        for _ in 0..200 {
            let mut fixes = Vec::new();
            for k in 0..40u32 {
                fixes.push(Fix {
                    time_s: if lcg(&mut x).is_multiple_of(8) {
                        u32::MAX - k
                    } else {
                        40_000 + k
                    },
                    lat: valeurs_f[(lcg(&mut x) as usize) % valeurs_f.len()],
                    lon: valeurs_f[(lcg(&mut x) as usize) % valeurs_f.len()],
                    press_alt: valeurs_i32[(lcg(&mut x) as usize) % valeurs_i32.len()],
                    gnss_alt: valeurs_i32[(lcg(&mut x) as usize) % valeurs_i32.len()],
                });
            }
            let _ = analyser(&fixes);
        }
    }

    fn vol_avec_ascendance(taux: f64) -> Analyse {
        let mut t = Trace::new();
        t.rouler(30);
        t.planer(100, 25.0, -2.0);
        t.spiraler(200, 25.0, taux);
        t.planer(200, 25.0, 0.7);
        analyser(&t.fixes)
    }

    #[test]
    fn la_comparaison_donne_l_ecart_de_b_par_rapport_a() {
        let a = vol_avec_ascendance(1.0);
        let b = vol_avec_ascendance(2.5);
        let c = comparer(&a, &b);
        assert!(
            c.contains("Vol A") && c.contains("Vol B") && c.contains("B − A"),
            "{c}"
        );
        let l = c
            .lines()
            .find(|l| l.starts_with("Taux moyen de montée"))
            .expect("ligne du taux moyen");
        // B monte plus vite : l'écart est positif et de l'ordre de +1,5 m/s.
        let ecart: f64 = l
            .split_whitespace()
            .rev()
            .nth(1)
            .and_then(|v| v.parse().ok())
            .unwrap_or(f64::NAN);
        assert!((ecart - 1.5).abs() < 0.3, "écart {ecart} dans « {l} »");
        // Un vol comparé à lui-même : écarts nuls.
        let m = comparer(&a, &a);
        assert!(m.contains("+0 min") && m.contains("+0.0 km"), "{m}");
    }

    #[test]
    fn la_comparaison_signale_les_indicateurs_absents_et_les_traces_vides() {
        let sans_ascendance = {
            let mut t = Trace::new();
            t.rouler(30);
            t.planer(300, 25.0, 0.7);
            analyser(&t.fixes)
        };
        let avec = vol_avec_ascendance(2.0);
        let c = comparer(&sans_ascendance, &avec);
        let l = c
            .lines()
            .find(|l| l.starts_with("Meilleure ascendance"))
            .expect("ligne de la meilleure ascendance");
        assert!(l.contains('—'), "{l}");
        assert!(
            l.trim_end().ends_with('—'),
            "pas d'écart sans les deux valeurs : {l}"
        );
        let vide = analyser(&[]);
        assert!(comparer(&vide, &avec).starts_with("Comparaison impossible"));
        assert!(comparer(&avec, &vide).starts_with("Comparaison impossible"));
    }
}
