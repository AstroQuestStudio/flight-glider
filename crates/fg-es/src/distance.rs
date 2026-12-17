//! Distances de campagne **estimées** sur une trace : distance libre avec jusqu'à trois points tournants, et meilleur
//! triangle FAI. Ce n'est ni un calcul OLC ni un calcul homologué : la trace est réduite à 160 points (les distances sont donc
//! légèrement sous-estimées sur les longues traces), et les règles du triangle sont celles de l'usage courant, rappelées
//! ci-dessous et **non vérifiées sur le texte à jour du Code sportif FAI**.
//!
//! Règles de triangle utilisées : périmètre au moins 5 km ; en dessous de 750 km, chaque côté fait au moins 28 % du périmètre ;
//! au-delà, entre 25 % et 45 % ; l'arrivée revient à moins de 20 % du périmètre du point de départ du triangle.

use crate::{Fix, analyse::distance_m};

/// Nombre maximal de points conservés (la recherche des triangles est en O(n³)).
const POINTS_MAX: usize = 160;
/// Périmètre minimal d'un triangle (m).
const PERIMETRE_MIN_M: f64 = 5_000.0;
/// Seuil de bascule entre petits et grands triangles (m).
const GRAND_TRIANGLE_M: f64 = 750_000.0;

/// Réduit la trace à au plus `POINTS_MAX` points régulièrement espacés, premier et dernier compris.
fn echantillon(fixes: &[Fix]) -> Vec<&Fix> {
    let n = fixes.len();
    if n <= POINTS_MAX {
        return fixes.iter().collect();
    }
    (0..POINTS_MAX)
        .map(|k| &fixes[k * (n - 1) / (POINTS_MAX - 1)])
        .collect()
}

/// Matrice des distances entre les points (m).
fn matrice(pts: &[&Fix]) -> Vec<Vec<f64>> {
    let n = pts.len();
    let mut d = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in (i + 1)..n {
            let v = distance_m(pts[i], pts[j]);
            d[i][j] = v;
            d[j][i] = v;
        }
    }
    d
}

/// Distance libre (m) : somme maximale de quatre segments consécutifs au plus (départ, trois points tournants, arrivée), les
/// points étant pris dans l'ordre du vol. `None` si la trace a moins de deux points.
pub fn distance_libre_m(fixes: &[Fix]) -> Option<f64> {
    let pts = echantillon(fixes);
    let n = pts.len();
    if n < 2 {
        return None;
    }
    let d = matrice(&pts);
    // dp[i] : meilleure somme d'au plus `k` segments se terminant au point i.
    let mut dp = vec![0.0f64; n];
    let mut meilleur = 0.0f64;
    for _ in 0..4 {
        let mut suivant = dp.clone();
        for i in 0..n {
            for j in 0..i {
                suivant[i] = suivant[i].max(dp[j] + d[j][i]);
            }
        }
        dp = suivant;
    }
    for v in &dp {
        meilleur = meilleur.max(*v);
    }
    Some(meilleur)
}

/// Meilleur triangle FAI (périmètre en m) dont les trois sommets sont pris dans l'ordre du vol et dont le retour au point de
/// départ du triangle est effectif (une position après le troisième sommet à moins de 20 % du périmètre du premier).
pub fn triangle_fai_m(fixes: &[Fix]) -> Option<f64> {
    let pts = echantillon(fixes);
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let d = matrice(&pts);
    // retour[i][k] : plus petite distance au point i parmi les points d'indice ≥ k.
    let mut retour = vec![vec![f64::MAX; n + 1]; n];
    for i in 0..n {
        for k in (0..n).rev() {
            retour[i][k] = retour[i][k + 1].min(d[i][k]);
        }
    }
    let mut meilleur: Option<f64> = None;
    for i in 0..n {
        for j in (i + 1)..n {
            for k in (j + 1)..n {
                let (a, b, c) = (d[i][j], d[j][k], d[k][i]);
                let p = a + b + c;
                if p < PERIMETRE_MIN_M || meilleur.is_some_and(|m| p <= m) {
                    continue;
                }
                let (petit, grand) = (a.min(b).min(c) / p, a.max(b).max(c) / p);
                let regle = if p < GRAND_TRIANGLE_M {
                    petit >= 0.28
                } else {
                    petit >= 0.25 && grand <= 0.45
                };
                if regle && retour[i][k] <= 0.2 * p {
                    meilleur = Some(p);
                }
            }
        }
    }
    meilleur
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trace le long de segments entre des points donnés en mètres (est, nord) autour de 45° N, 5° E, un point toutes les 200 m.
    fn trace(sommets: &[(f64, f64)]) -> Vec<Fix> {
        let mut fixes = Vec::new();
        let mut t = 36_000u32;
        for w in sommets.windows(2) {
            let ((x0, y0), (x1, y1)) = (w[0], w[1]);
            let long = (x1 - x0).hypot(y1 - y0);
            let pas = (long / 200.0).ceil().max(1.0) as usize;
            for s in 0..pas {
                let f = s as f64 / pas as f64;
                let (x, y) = (x0 + f * (x1 - x0), y0 + f * (y1 - y0));
                fixes.push(Fix {
                    time_s: t % 86_400,
                    lat: 45.0 + y / 111_195.0,
                    lon: 5.0 + x / (111_195.0 * 45.0f64.to_radians().cos()),
                    press_alt: 1000,
                    gnss_alt: 1000,
                });
                t += 8;
            }
        }
        let (x, y) = sommets[sommets.len() - 1];
        fixes.push(Fix {
            time_s: t % 86_400,
            lat: 45.0 + y / 111_195.0,
            lon: 5.0 + x / (111_195.0 * 45.0f64.to_radians().cos()),
            press_alt: 1000,
            gnss_alt: 1000,
        });
        fixes
    }

    /// Triangle équilatéral de 30 km de côté (périmètre 90 km), fermé.
    fn equilateral() -> Vec<Fix> {
        let h = 30_000.0 * 3f64.sqrt() / 2.0;
        trace(&[(0.0, 0.0), (30_000.0, 0.0), (15_000.0, h), (0.0, 0.0)])
    }

    #[test]
    fn un_triangle_equilateral_ferme_donne_90_km_de_triangle_et_de_distance_libre() {
        let f = equilateral();
        let tri = triangle_fai_m(&f).expect("triangle");
        assert!((tri - 90_000.0).abs() < 2_500.0, "triangle {tri}");
        let libre = distance_libre_m(&f).expect("distance libre");
        assert!((libre - 90_000.0).abs() < 2_500.0, "distance libre {libre}");
    }

    #[test]
    fn un_aller_retour_n_a_pas_de_triangle_fai_mais_une_distance_libre_double() {
        let f = trace(&[(0.0, 0.0), (40_000.0, 0.0), (0.0, 0.0)]);
        assert_eq!(triangle_fai_m(&f), None);
        let libre = distance_libre_m(&f).unwrap();
        assert!((libre - 80_000.0).abs() < 2_000.0, "{libre}");
    }

    #[test]
    fn un_grand_triangle_trop_plat_n_est_pas_retenu() {
        // 30 km vers l'est avec un sommet à 3 km au nord, puis retour : le grand triangle (≈ 60 km) a un côté bien sous 28 %.
        // Un petit triangle valide existe pourtant dans la trace (en prenant d'autres sommets) : on exige seulement que le
        // résultat soit très inférieur au périmètre du grand triangle plat.
        let f = trace(&[(0.0, 0.0), (15_000.0, 3_000.0), (30_000.0, 0.0), (0.0, 0.0)]);
        let tri = triangle_fai_m(&f);
        assert!(tri.is_none_or(|t| t < 20_000.0), "triangle {tri:?}");
    }

    #[test]
    fn un_triangle_ouvert_n_est_pas_un_triangle_fai() {
        // Trois côtés mais l'arrivée reste à 15 km du départ (50 % du côté) : retour non effectif.
        let h = 30_000.0 * 3f64.sqrt() / 2.0;
        let f = trace(&[(0.0, 0.0), (30_000.0, 0.0), (15_000.0, h)]);
        assert_eq!(triangle_fai_m(&f), None);
    }

    #[test]
    fn la_distance_libre_en_ligne_droite_est_la_longueur_de_la_ligne() {
        let f = trace(&[(0.0, 0.0), (100_000.0, 0.0)]);
        let libre = distance_libre_m(&f).unwrap();
        assert!((libre - 100_000.0).abs() < 1_500.0, "{libre}");
    }

    #[test]
    fn les_traces_trop_courtes_n_ont_rien() {
        assert_eq!(distance_libre_m(&[]), None);
        assert_eq!(triangle_fai_m(&[]), None);
    }
}
