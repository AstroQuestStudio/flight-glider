//! Rapport HTML autonome d'un débrief : carte de la trace avec les ascendances, profil d'altitude, chiffres clés.
//!
//! Un seul fichier, sans script ni ressource externe (SVG en ligne, styles en ligne, mode sombre automatique) : on peut l'envoyer
//! par courriel, l'ouvrir hors ligne ou l'imprimer pour un débrief d'instructeur. Les ascendances et transitions viennent de
//! `analyse` ; leurs seuils sont des choix, rappelés au bas du rapport.

use crate::Fix;
use crate::analyse::Analyse;
use std::fmt::Write as _;

const LARGEUR_CARTE: f64 = 900.0;
const HAUTEUR_CARTE: f64 = 560.0;
const MARGE: f64 = 36.0;
const HAUTEUR_PROFIL: f64 = 260.0;
/// Nombre maximal de points tracés par courbe (la taille du fichier reste raisonnable sur les longues traces).
const POINTS_MAX: usize = 2_500;

/// Échappe le texte inséré dans le HTML.
fn echapper(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Temps continu (s) de chaque fixation, passage de minuit géré comme dans l'analyse.
fn temps_continu(fixes: &[Fix]) -> Vec<f64> {
    let mut jour = 0.0;
    let mut t_prec: Option<f64> = None;
    fixes
        .iter()
        .map(|f| {
            let mut t = f64::from(f.time_s) + jour;
            if let Some(p) = t_prec
                && t < p - 43_200.0
            {
                jour += 86_400.0;
                t += 86_400.0;
            }
            t_prec = Some(t);
            t
        })
        .collect()
}

fn hms(s: f64) -> String {
    let s = s.rem_euclid(86_400.0) as u32;
    format!("{:02}:{:02}", s / 3600, s / 60 % 60)
}

fn duree(s: f64) -> String {
    let s = s.max(0.0) as u32;
    if s >= 3600 {
        format!("{} h {:02} min", s / 3600, s / 60 % 60)
    } else {
        format!("{} min {:02} s", s / 60, s % 60)
    }
}

/// Projection locale (m, est puis nord) autour de `(lat0, lon0)`.
fn projeter(lat: f64, lon: f64, lat0: f64, lon0: f64) -> (f64, f64) {
    (
        (lon - lon0) * 111_320.0 * lat0.to_radians().cos(),
        (lat - lat0) * 110_574.0,
    )
}

/// Pas d'échelle « rond » (1, 2, 5 × 10ⁿ m) contenu dans `max_m`.
fn echelle_ronde(max_m: f64) -> f64 {
    if max_m <= 0.0 {
        return 0.0;
    }
    let p = 10f64.powf(max_m.log10().floor());
    [5.0, 2.0, 1.0]
        .iter()
        .map(|k| k * p)
        .find(|&v| v <= max_m)
        .unwrap_or(p)
}

/// Repères ronds entre `min` et `max` : multiples du plus petit pas de `pas` qui donne au plus `max_reperes` repères.
fn graduations(min: f64, max: f64, pas: &[f64], max_reperes: usize) -> Vec<f64> {
    let Some(&p) = pas
        .iter()
        .find(|&&p| (((max - min) / p).floor() as usize) < max_reperes)
        .or(pas.last())
    else {
        return Vec::new();
    };
    let mut v = Vec::new();
    let mut x = (min / p).ceil() * p;
    while x <= max + 1e-9 {
        v.push(x);
        x += p;
    }
    v
}

fn libelle_distance(m: f64) -> String {
    if m >= 1000.0 {
        format!("{} km", (m / 1000.0 * 10.0).round() / 10.0)
    } else {
        format!("{} m", m.round())
    }
}

fn virgule(v: f64, decimales: usize) -> String {
    format!("{v:.decimales$}").replace('.', ",")
}

/// Rapport HTML complet. `titre` est échappé ; `fixes` est la trace brute, `a` son analyse.
pub fn rapport_html(titre: &str, fixes: &[Fix], a: &Analyse) -> String {
    let mut o = String::new();
    let _ = write!(
        o,
        "<!doctype html>\n<html lang=\"fr\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Débrief de vol</title>\n<style>\n{CSS}</style>\n</head>\n<body>\n<main>\n<h1>Débrief de vol</h1>\n<p class=\"sous-titre\">{}</p>\n",
        echapper(titre)
    );
    if fixes.len() < 10 || a.fixes == 0 {
        o.push_str("<p class=\"vide\">Trace trop courte pour un débrief (moins de 10 enregistrements exploitables).</p>\n</main>\n</body>\n</html>\n");
        return o;
    }

    // Chiffres clés.
    o.push_str("<section class=\"chiffres\">\n");
    let mut carte = |valeur: String, nom: &str| {
        let _ = writeln!(
            o,
            "<div class=\"chiffre\"><span class=\"valeur\">{valeur}</span><span class=\"nom\">{nom}</span></div>"
        );
    };
    carte(duree(a.duree_s), "Durée du vol");
    carte(
        format!("{} km", virgule(a.distance_m / 1000.0, 1)),
        "Distance parcourue",
    );
    carte(
        format!("{} m", a.alt_max_m.round()),
        "Altitude GNSS maximale",
    );
    carte(
        format!("{} · {} m", a.montees.len(), a.gain_total_m().round()),
        "Ascendances · gain total",
    );
    if let Some(t) = a.meilleur_taux_ms() {
        carte(format!("{} m/s", virgule(t, 1)), "Meilleure ascendance");
    }
    if let Some(f) = a.finesse_transitions() {
        carte(virgule(f, 0), "Finesse moyenne en transition");
    }
    carte(
        format!("{} %", (a.part_spirale * 100.0).round()),
        "Temps en spirale",
    );
    if a.distance_libre_m >= 10_000.0 {
        let mut v = format!("{} km", virgule(a.distance_libre_m / 1000.0, 1));
        if let Some(t) = a.triangle_fai_m {
            let _ = write!(v, " · triangle {} km", virgule(t / 1000.0, 1));
        }
        carte(v, "Distance libre estimée");
    }
    o.push_str("</section>\n");

    // Pré-calculs communs aux deux graphiques.
    let temps = temps_continu(fixes);
    let t0 = temps[0];
    let plages: Vec<(f64, f64)> = a
        .montees
        .iter()
        .map(|m| {
            let mut d = f64::from(m.debut_s);
            if d < t0 - 1.0 {
                d += 86_400.0;
            }
            (d, d + m.duree_s)
        })
        .collect();
    let en_spirale = |t: f64| plages.iter().any(|&(d, f)| t >= d && t <= f);
    let pas = fixes.len().div_ceil(POINTS_MAX).max(1);

    // Carte de la trace.
    let (lat0, lon0) = (fixes[0].lat, fixes[0].lon);
    let pts: Vec<(f64, f64)> = fixes
        .iter()
        .map(|f| projeter(f.lat, f.lon, lat0, lon0))
        .collect();
    let (mut xmin, mut xmax, mut ymin, mut ymax) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for &(x, y) in &pts {
        xmin = xmin.min(x);
        xmax = xmax.max(x);
        ymin = ymin.min(y);
        ymax = ymax.max(y);
    }
    let etendue = (xmax - xmin).max(ymax - ymin).max(200.0);
    let echelle =
        ((LARGEUR_CARTE - 2.0 * MARGE) / etendue).min((HAUTEUR_CARTE - 2.0 * MARGE) / etendue);
    let cx = (xmin + xmax) / 2.0;
    let cy = (ymin + ymax) / 2.0;
    let ecran = |x: f64, y: f64| {
        (
            LARGEUR_CARTE / 2.0 + (x - cx) * echelle,
            HAUTEUR_CARTE / 2.0 - (y - cy) * echelle,
        )
    };

    let _ = write!(
        o,
        "<section>\n<h2>Trace</h2>\n<svg class=\"graphique\" viewBox=\"0 0 {LARGEUR_CARTE} {HAUTEUR_CARTE}\" role=\"img\" aria-label=\"Carte de la trace du vol, ascendances en orange\">\n<rect class=\"cadre\" x=\"0.5\" y=\"0.5\" width=\"{}\" height=\"{}\" rx=\"10\"/>\n",
        LARGEUR_CARTE - 1.0,
        HAUTEUR_CARTE - 1.0
    );
    // Segments : on regroupe les fixations consécutives de même phase.
    let mut i = 0;
    while i < fixes.len() {
        let phase = en_spirale(temps[i]);
        let mut j = i;
        let mut chemin = String::new();
        while j < fixes.len() && (j == i || en_spirale(temps[j]) == phase) {
            if (j - i) % pas == 0 || j + 1 == fixes.len() {
                let (x, y) = ecran(pts[j].0, pts[j].1);
                let _ = write!(chemin, "{x:.1},{y:.1} ");
            }
            j += 1;
        }
        // Raccord avec le segment suivant pour ne pas laisser de trou.
        if j < fixes.len() {
            let (x, y) = ecran(pts[j].0, pts[j].1);
            let _ = write!(chemin, "{x:.1},{y:.1} ");
        }
        let _ = writeln!(
            o,
            "<polyline class=\"{}\" points=\"{}\"/>",
            if phase { "spirale" } else { "transition" },
            chemin.trim_end()
        );
        i = j;
    }
    // Départ et arrivée.
    let (xd, yd) = ecran(pts[0].0, pts[0].1);
    let dernier = pts[pts.len() - 1];
    let (xa, ya) = ecran(dernier.0, dernier.1);
    let _ = writeln!(
        o,
        "<circle class=\"depart\" cx=\"{xd:.1}\" cy=\"{yd:.1}\" r=\"6\"><title>Décollage estimé, {}</title></circle>",
        hms(t0)
    );
    let _ = writeln!(
        o,
        "<rect class=\"arrivee\" x=\"{:.1}\" y=\"{:.1}\" width=\"11\" height=\"11\"><title>Fin de trace, {}</title></rect>",
        xa - 5.5,
        ya - 5.5,
        hms(temps[temps.len() - 1])
    );
    // Ascendances.
    for m in &a.montees {
        let (x, y) = {
            let (px, py) = projeter(m.lat, m.lon, lat0, lon0);
            ecran(px, py)
        };
        let r = (6.0 + m.gain_m / 40.0).min(22.0);
        let _ = writeln!(
            o,
            "<circle class=\"thermique\" cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r:.1}\"><title>Ascendance : +{} m en {}, {} m/s moyen</title></circle>\n<text class=\"etiquette\" x=\"{x:.1}\" y=\"{:.1}\" text-anchor=\"middle\">+{} m</text>",
            m.gain_m.round(),
            duree(m.duree_s),
            virgule(m.taux_ms, 1),
            y - r - 4.0,
            m.gain_m.round()
        );
    }
    // Échelle et nord.
    let reel = echelle_ronde((LARGEUR_CARTE / 4.0) / echelle);
    if reel > 0.0 {
        let l = reel * echelle;
        let (x0, y0) = (MARGE, HAUTEUR_CARTE - 18.0);
        let _ = writeln!(
            o,
            "<path class=\"echelle\" d=\"M{x0:.1},{y0:.1} h{l:.1} M{x0:.1},{:.1} v8 M{:.1},{:.1} v8\"/>\n<text class=\"etiquette\" x=\"{x0:.1}\" y=\"{:.1}\">{}</text>",
            y0 - 4.0,
            x0 + l,
            y0 - 4.0,
            y0 - 10.0,
            libelle_distance(reel)
        );
    }
    let _ = writeln!(
        o,
        "<text class=\"etiquette\" x=\"{:.1}\" y=\"26\" text-anchor=\"end\">N ↑</text>",
        LARGEUR_CARTE - MARGE
    );
    o.push_str("</svg>\n<p class=\"legende\"><span class=\"puce transition\"></span> transition <span class=\"puce spirale\"></span> spirale (ascendance) <span class=\"puce depart\"></span> décollage estimé <span class=\"puce arrivee\"></span> fin de trace</p>\n</section>\n");

    // Profil d'altitude.
    let alts: Vec<f64> = fixes.iter().map(|f| f64::from(f.gnss_alt)).collect();
    let (amin, amax) = alts
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let amin = (amin / 100.0).floor() * 100.0;
    let amax = ((amax / 100.0).ceil() * 100.0).max(amin + 100.0);
    let (gauche, droite, haut, bas) = (56.0, 20.0, 16.0, 30.0);
    let tfin = temps[temps.len() - 1].max(t0 + 1.0);
    let px = |t: f64| gauche + (t - t0) / (tfin - t0) * (LARGEUR_CARTE - gauche - droite);
    let py = |h: f64| haut + (1.0 - (h - amin) / (amax - amin)) * (HAUTEUR_PROFIL - haut - bas);
    let _ = write!(
        o,
        "<section>\n<h2>Altitude</h2>\n<svg class=\"graphique\" viewBox=\"0 0 {LARGEUR_CARTE} {HAUTEUR_PROFIL}\" role=\"img\" aria-label=\"Profil d'altitude GNSS, ascendances en orange\">\n<rect class=\"cadre\" x=\"0.5\" y=\"0.5\" width=\"{}\" height=\"{}\" rx=\"10\"/>\n",
        LARGEUR_CARTE - 1.0,
        HAUTEUR_PROFIL - 1.0
    );
    for &(d, f) in &plages {
        let _ = writeln!(
            o,
            "<rect class=\"bande\" x=\"{:.1}\" y=\"{haut}\" width=\"{:.1}\" height=\"{:.1}\"/>",
            px(d.max(t0)),
            (px(f.min(tfin)) - px(d.max(t0))).max(1.0),
            HAUTEUR_PROFIL - haut - bas
        );
    }
    // Graduations rondes : altitudes au pas de 100, 200, 250, 500 ou 1000 m ; heures aux 5, 10, 15, 30 min ou 1 h, 2 h.
    for h in graduations(amin, amax, &[100.0, 200.0, 250.0, 500.0, 1000.0], 6) {
        let _ = writeln!(
            o,
            "<line class=\"grille\" x1=\"{gauche}\" x2=\"{:.1}\" y1=\"{:.1}\" y2=\"{:.1}\"/>
<text class=\"etiquette\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">{} m</text>",
            LARGEUR_CARTE - droite,
            py(h),
            py(h),
            gauche - 6.0,
            py(h) + 4.0,
            h.round()
        );
    }
    for t in graduations(t0, tfin, &[300.0, 600.0, 900.0, 1800.0, 3600.0, 7200.0], 7) {
        let _ = writeln!(
            o,
            "<text class=\"etiquette\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>",
            px(t),
            HAUTEUR_PROFIL - 10.0,
            hms(t)
        );
    }
    let mut courbe = String::new();
    for (k, (&t, &h)) in temps.iter().zip(&alts).enumerate() {
        if k % pas == 0 || k + 1 == temps.len() {
            let _ = write!(courbe, "{:.1},{:.1} ", px(t), py(h));
        }
    }
    let _ = writeln!(
        o,
        "<polyline class=\"profil\" points=\"{}\"/>\n</svg>\n<p class=\"legende\"><span class=\"puce bande\"></span> ascendance (spirale) ; altitude GNSS, UTC.</p>\n</section>",
        courbe.trim_end()
    );

    // Tableaux.
    if !a.montees.is_empty() {
        o.push_str("<section>\n<h2>Ascendances</h2>\n<table>\n<thead><tr><th>Début (UTC)</th><th>Durée</th><th>Gain</th><th>Taux moyen</th></tr></thead>\n<tbody>\n");
        for m in &a.montees {
            let _ = writeln!(
                o,
                "<tr><td>{}</td><td>{}</td><td>+{} m</td><td>{} m/s</td></tr>",
                hms(f64::from(m.debut_s)),
                duree(m.duree_s),
                m.gain_m.round(),
                virgule(m.taux_ms, 1)
            );
        }
        o.push_str("</tbody>\n</table>\n</section>\n");
    }
    if !a.transitions.is_empty() {
        o.push_str("<section>\n<h2>Transitions</h2>\n<table>\n<thead><tr><th>Début (UTC)</th><th>Durée</th><th>Distance</th><th>Perte</th><th>Finesse</th><th>Vitesse sol</th></tr></thead>\n<tbody>\n");
        for t in &a.transitions {
            let _ = writeln!(
                o,
                "<tr><td>{}</td><td>{}</td><td>{} km</td><td>{} m</td><td>{}</td><td>{} km/h</td></tr>",
                hms(f64::from(t.debut_s)),
                duree(t.duree_s),
                virgule(t.distance_m / 1000.0, 1),
                t.perte_m.round(),
                t.finesse.map_or(String::from("—"), |f| virgule(f, 0)),
                t.vitesse_sol_kmh.round()
            );
        }
        o.push_str("</tbody>\n</table>\n</section>\n");
    }
    o.push_str("<footer>\n<p><strong>Limites.</strong> Les seuils sont des choix, pas des normes : spirale = taux de virage lissé sur 12 s supérieur à 4 °/s ; ascendance = spirale d'au moins 20 s qui gagne de la hauteur ; les gains sont lus sur l'altitude GNSS. Distance libre et triangle sont des <em>estimations</em> (trace réduite à 160 points, règles du triangle non vérifiées sur le Code sportif de la FAI) : ni OLC ni homologués. Ce rapport n'a pas été comparé à de vraies traces de vol.</p>\n</footer>\n</main>\n</body>\n</html>\n");
    o
}

const CSS: &str = r#":root{--fond:#f6f8fb;--carte:#ffffff;--texte:#14202e;--discret:#5a6b7d;--trait:#d5dde7;--accent:#0b6fb8;--spirale:#d9760f;--bande:rgba(217,118,15,.16);}
@media (prefers-color-scheme:dark){:root:not([data-theme="light"]){--fond:#0b0f16;--carte:#121923;--texte:#f2f5fa;--discret:#9fb0c3;--trait:#26313f;--accent:#5cc7ff;--spirale:#ffb85c;--bande:rgba(255,184,92,.16);}}
*{box-sizing:border-box}
body{margin:0;background:var(--fond);color:var(--texte);font:16px/1.5 system-ui,-apple-system,"Segoe UI",Roboto,sans-serif}
main{max-width:960px;margin:0 auto;padding:24px 16px 48px}
h1{font-size:1.6rem;margin:0 0 4px}h2{font-size:1.15rem;margin:28px 0 10px}
.sous-titre{margin:0 0 20px;color:var(--discret)}
.chiffres{display:grid;grid-template-columns:repeat(auto-fit,minmax(190px,1fr));gap:10px}
.chiffre{background:var(--carte);border:1px solid var(--trait);border-radius:12px;padding:12px 14px;display:flex;flex-direction:column}
.valeur{font-size:1.35rem;font-weight:650;font-variant-numeric:tabular-nums}.nom{color:var(--discret);font-size:.85rem}
.graphique{width:100%;height:auto;background:var(--carte);border-radius:12px;display:block}
.cadre{fill:none;stroke:var(--trait)}
.transition{fill:none;stroke:var(--accent);stroke-width:2.2;stroke-linejoin:round;stroke-linecap:round}
.spirale{fill:none;stroke:var(--spirale);stroke-width:2.6;stroke-linejoin:round;stroke-linecap:round}
.thermique{fill:var(--bande);stroke:var(--spirale);stroke-width:1.5}
.depart{fill:#2e9e5b}.arrivee{fill:var(--texte)}
.etiquette{fill:var(--discret);font-size:12px;font-variant-numeric:tabular-nums}
.echelle{fill:none;stroke:var(--discret);stroke-width:1.5}
.grille{stroke:var(--trait);stroke-width:1}
.profil{fill:none;stroke:var(--accent);stroke-width:1.8;stroke-linejoin:round}
.bande{fill:var(--bande)}
.legende{color:var(--discret);font-size:.85rem;margin:8px 2px 0}
.puce{display:inline-block;width:11px;height:11px;border-radius:3px;margin:0 4px 0 10px;vertical-align:-1px}
.puce.transition{background:var(--accent)}.puce.spirale{background:var(--spirale)}.puce.depart{background:#2e9e5b;border-radius:50%}.puce.arrivee{background:var(--texte)}.puce.bande{background:var(--bande);border:1px solid var(--spirale)}
table{width:100%;border-collapse:collapse;background:var(--carte);border:1px solid var(--trait);border-radius:12px;overflow:hidden;font-variant-numeric:tabular-nums}
th,td{padding:8px 12px;text-align:left;border-bottom:1px solid var(--trait)}th{color:var(--discret);font-weight:600;font-size:.85rem}
tr:last-child td{border-bottom:0}
footer{margin-top:32px;color:var(--discret);font-size:.85rem}
.vide{color:var(--discret)}
@media print{body{background:#fff;color:#000}}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyse::analyser;

    /// Trace synthétique à 1 Hz : 120 s en ligne droite vers l'est (30 m/s, −1 m/s), 90 s de spirale (rayon 150 m, +2 m/s), puis
    /// 120 s en ligne droite.
    fn trace() -> Vec<Fix> {
        let mut f = Vec::new();
        let (mut x, mut y, mut h) = (0.0f64, 0.0f64, 1500.0f64);
        let mut cap = 0.0f64;
        let mut t = 36_000u32;
        let pousser = |x: f64, y: f64, h: f64, t: u32, f: &mut Vec<Fix>| {
            f.push(Fix {
                time_s: t,
                lat: 45.0 + y / 111_195.0,
                lon: 5.0 + x / (111_195.0 * 45.0f64.to_radians().cos()),
                press_alt: h as i32,
                gnss_alt: h as i32,
            });
        };
        for _ in 0..120 {
            x += 30.0 * cap.cos();
            y += 30.0 * cap.sin();
            h -= 1.0;
            pousser(x, y, h, t, &mut f);
            t += 1;
        }
        for _ in 0..90 {
            cap += 30.0 / 150.0;
            x += 30.0 * cap.cos();
            y += 30.0 * cap.sin();
            h += 2.0;
            pousser(x, y, h, t, &mut f);
            t += 1;
        }
        for _ in 0..120 {
            x += 30.0 * cap.cos();
            y += 30.0 * cap.sin();
            h -= 1.0;
            pousser(x, y, h, t, &mut f);
            t += 1;
        }
        f
    }

    fn balises(html: &str, ouvrante: &str, fermante: &str) -> (usize, usize) {
        (
            html.matches(ouvrante).count(),
            html.matches(fermante).count(),
        )
    }

    #[test]
    fn le_rapport_contient_la_carte_le_profil_et_l_ascendance() {
        let fixes = trace();
        let a = analyser(&fixes);
        assert_eq!(a.montees.len(), 1, "{:?}", a.montees);
        let h = rapport_html("vol de test", &fixes, &a);
        assert!(h.starts_with("<!doctype html>"));
        assert_eq!(balises(&h, "<svg", "</svg>"), (2, 2));
        assert!(h.contains("class=\"spirale\""), "segment de spirale");
        assert!(h.contains("class=\"transition\""));
        assert!(h.contains("class=\"thermique\""));
        assert!(h.contains("vol de test"));
        assert!(h.contains("<h2>Ascendances</h2>") && h.contains("<h2>Transitions</h2>"));
        assert_eq!(balises(&h, "<table>", "</table>"), (2, 2));
        // Chiffres, carte, profil, ascendances, transitions : 5 sections bien fermées.
        assert_eq!(balises(&h, "<section", "</section>"), (5, 5));
    }

    #[test]
    fn le_rapport_est_autonome_sans_script_ni_lien_externe() {
        let fixes = trace();
        let h = rapport_html("x", &fixes, &analyser(&fixes));
        for interdit in ["<script", "http://", "https://", "<link", "<img", "src="] {
            assert!(!h.contains(interdit), "contient {interdit}");
        }
        assert!(h.contains("prefers-color-scheme:dark"));
    }

    #[test]
    fn le_titre_est_echappe() {
        let fixes = trace();
        let h = rapport_html("<b>\"X\" & Y</b>", &fixes, &analyser(&fixes));
        assert!(h.contains("&lt;b&gt;&quot;X&quot; &amp; Y&lt;/b&gt;"));
        assert!(!h.contains("<b>"));
    }

    #[test]
    fn une_trace_trop_courte_donne_un_message_et_pas_de_graphique() {
        let h = rapport_html("court", &trace()[..5], &analyser(&trace()[..5]));
        assert!(h.contains("Trace trop courte"));
        assert!(!h.contains("<svg"));
    }

    #[test]
    fn les_coordonnees_des_graphiques_sont_finies_et_dans_le_cadre() {
        let fixes = trace();
        let h = rapport_html("x", &fixes, &analyser(&fixes));
        assert!(!h.contains("NaN") && !h.contains("inf"));
        // Tous les points de la carte restent dans le viewBox 900 × 560.
        for ligne in h.lines().filter(|l| {
            l.starts_with("<polyline class=\"spirale\"")
                || l.starts_with("<polyline class=\"transition\"")
        }) {
            let pts = ligne
                .split("points=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap();
            for p in pts.split_whitespace() {
                let (x, y) = p.split_once(',').unwrap();
                let (x, y): (f64, f64) = (x.parse().unwrap(), y.parse().unwrap());
                assert!(
                    (0.0..=900.0).contains(&x) && (0.0..=560.0).contains(&y),
                    "{p}"
                );
            }
        }
    }

    #[test]
    fn les_graduations_sont_rondes_et_peu_nombreuses() {
        let g = graduations(900.0, 2400.0, &[100.0, 200.0, 250.0, 500.0, 1000.0], 6);
        assert_eq!(g, vec![1000.0, 1500.0, 2000.0]);
        let h = graduations(
            37_800.0,
            43_200.0,
            &[300.0, 600.0, 900.0, 1800.0, 3600.0],
            7,
        );
        assert!(h.len() <= 7 && h.iter().all(|t| t % 900.0 == 0.0), "{h:?}");
        assert!(graduations(0.0, 10.0, &[], 6).is_empty());
    }

    #[test]
    fn l_echelle_est_ronde() {
        assert_eq!(echelle_ronde(7_300.0), 5_000.0);
        assert_eq!(echelle_ronde(2_400.0), 2_000.0);
        assert_eq!(echelle_ronde(1_100.0), 1_000.0);
        assert_eq!(echelle_ronde(0.0), 0.0);
        assert_eq!(libelle_distance(5_000.0), "5 km");
        assert_eq!(libelle_distance(500.0), "500 m");
    }
}
