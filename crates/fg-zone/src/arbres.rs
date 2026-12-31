//! Arbres fabriqués par le jeu lui-même : squelette ramifié, feuillage en cartes, écorce en relief, et les vues
//! photographiées d'avance (imposteurs) qui les remplacent au loin. Plusieurs **variantes** par essence, à partir de
//! graines fixes : aucun fichier, aucun serveur.
//!
//! Repère d'un arbre : pied à l'origine, `y` vers le haut, hauteur 1. Formes et couleurs d'après les silhouettes
//! courantes ; **NON VÉRIFIÉ** sur des relevés.

use crate::matieres::{Hasard, bruit, fbm, melange, mixer, srgb, vers_srgb};
use std::f32::consts::TAU;

/// Essences, dans l'ordre : chêne, hêtre, peuplier, érable, épicéa, pin sylvestre, sapin, buisson.
pub const ESSENCES: usize = 8;
/// Silhouettes différentes par essence.
pub const VARIANTES: usize = 3;
const EPICEA: usize = 4;
const PIN: usize = 5;
const SAPIN: usize = 6;
const PEUPLIER: usize = 2;
const BUISSON: usize = 7;

/// Écorces : sillonnée (chêne, érable), lisse (hêtre, buisson), peuplier, plaques (pin), écailles (épicéa, sapin).
pub const ECORCES: usize = 5;

/// Écorce d'une essence.
pub const fn ecorce_de(essence: usize) -> usize {
    match essence {
        0 | 3 => 0,
        1 | BUISSON => 1,
        PEUPLIER => 2,
        PIN => 3,
        _ => 4,
    }
}

/// Triangles d'une partie d'arbre.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geo {
    pub positions: Vec<[f32; 3]>,
    pub normales: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    /// Teinte linéaire (ombre propre) ; alpha 1 pour le feuillage, 0 pour le bois.
    pub couleurs: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

impl Geo {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// `feuille` distingue pour le shader le feuillage (teinté par arbre) de l'écorce, par l'alpha.
    fn sommet(&mut self, p: V, n: V, uv: [f32; 2], c: f32, feuille: bool) -> u32 {
        self.positions.push(p);
        self.normales.push(n);
        self.uv.push(uv);
        self.couleurs.push([c, c, c, f32::from(u8::from(feuille))]);
        self.positions.len() as u32 - 1
    }
}

/// Un arbre : le feuillage (texture : case de l'atlas) et le bois (texture : écorce répétée). Les buissons n'ont pas
/// de bois.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plante {
    pub feuillage: Geo,
    pub bois: Geo,
}

type V = [f32; 3];
fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V, k: f32) -> V {
    a.map(|v| v * k)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn longueur(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> V {
    let l = longueur(a);
    if l > 1e-9 {
        mul(a, 1.0 / l)
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Direction au hasard, répartie sur la sphère.
fn direction(h: &mut Hasard) -> V {
    loop {
        let v = [h.entre(-1.0, 1.0), h.entre(-1.0, 1.0), h.entre(-1.0, 1.0)];
        let l = longueur(v);
        if l > 0.05 && l <= 1.0 {
            return mul(v, 1.0 / l);
        }
    }
}

/// Répétitions de la tuile d'écorce par unité de hauteur.
const ECORCE_PAR_UNITE: f32 = 9.0;

/// Branche courbe : suite de points avec leur rayon, en tronc de cône à `cotes` faces.
fn branche(g: &mut Geo, points: &[(V, f32)], cotes: usize, ombre: f32) {
    if points.len() < 2 {
        return;
    }
    let tours = (TAU * points[0].1 * ECORCE_PAR_UNITE).round().max(1.0);
    let mut parcouru = 0.0;
    let mut precedent: Vec<u32> = Vec::new();
    for (k, &(p, r)) in points.iter().enumerate() {
        let axe = unit(sub(
            points[(k + 1).min(points.len() - 1)].0,
            points[k.saturating_sub(1)].0,
        ));
        let aide = if axe[1].abs() > 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let u = unit(cross(axe, aide));
        let v = cross(axe, u);
        if k > 0 {
            parcouru += longueur(sub(p, points[k - 1].0));
        }
        let anneau: Vec<u32> = (0..=cotes)
            .map(|i| {
                let a = i as f32 / cotes as f32 * TAU;
                let n = add(mul(u, a.cos()), mul(v, a.sin()));
                g.sommet(
                    add(p, mul(n, r)),
                    n,
                    [i as f32 / cotes as f32 * tours, parcouru * ECORCE_PAR_UNITE],
                    ombre,
                    false,
                )
            })
            .collect();
        if k > 0 {
            for i in 0..cotes {
                let (a, b, c, d) = (precedent[i], precedent[i + 1], anneau[i + 1], anneau[i]);
                g.indices.extend([a, b, c, a, c, d]);
            }
        }
        precedent = anneau;
    }
}

/// Points d'une courbe de Bézier quadratique, le rayon allant de `r0` à `r1`.
fn courbe(a: V, c: V, b: V, r0: f32, r1: f32, pas: usize) -> Vec<(V, f32)> {
    (0..=pas)
        .map(|k| {
            let t = k as f32 / pas as f32;
            let p = add(
                add(mul(a, (1.0 - t) * (1.0 - t)), mul(c, 2.0 * t * (1.0 - t))),
                mul(b, t * t),
            );
            (p, r0 + (r1 - r0) * t)
        })
        .collect()
}

/// Rameau : carte de feuillage de l'essence, `base` à son pied, `axe` vers sa pointe.
#[allow(clippy::too_many_arguments)]
fn carte(
    g: &mut Geo,
    essence: usize,
    base: V,
    axe: V,
    cote: V,
    long: f32,
    large: f32,
    coeur: V,
    ombre: f32,
) {
    let (col, lig) = ((essence % 4) as f32, (essence / 4) as f32);
    let ids: Vec<u32> = [(-0.5f32, 0.0f32), (0.5, 0.0), (0.5, 1.0), (-0.5, 1.0)]
        .into_iter()
        .map(|(x, y)| {
            let mut p = add(add(base, mul(cote, x * large)), mul(axe, y * long));
            // Ni sous le sol, ni plus haut que la cime (les vues des imposteurs sont cadrées sur la hauteur).
            p[1] = p[1].clamp(-0.01, 1.08);
            // Normales bombées autour du houppier : l'arbre s'éclaire comme un volume, pas carte par carte.
            let n = unit(add(unit(sub(p, coeur)), [0.0, 0.35, 0.0]));
            let uv = [
                (col + 0.004 + 0.992 * (x + 0.5)) / 4.0,
                (lig + 0.996 - 0.992 * y) / 2.0,
            ];
            g.sommet(p, n, uv, ombre, true)
        })
        .collect();
    g.indices
        .extend([ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]]);
}

/// Silhouette d'un feuillu : bas du houppier, rayon horizontal, demi-hauteur, hauteur du centre, rayon du tronc.
const FEUILLUS: [(usize, [f32; 5]); 5] = [
    (0, [0.20, 0.38, 0.37, 0.61, 0.022]),
    (1, [0.16, 0.33, 0.41, 0.58, 0.018]),
    (PEUPLIER, [0.08, 0.14, 0.46, 0.53, 0.016]),
    (3, [0.22, 0.34, 0.35, 0.63, 0.018]),
    (BUISSON, [0.0, 0.41, 0.46, 0.46, 0.0]),
];

/// Un feuillu ; `nu` : sans feuillage, avec la ramure fine en géométrie (l'arbre d'hiver vu de près).
fn feuillu(essence: usize, variante: usize, fin: bool, nu: bool, h: &mut Hasard) -> Plante {
    let mut p = Plante::default();
    let [mut bas, mut rx, mut rz, mut cz, r] = FEUILLUS
        .iter()
        .find(|f| f.0 == essence)
        .map_or(FEUILLUS[0].1, |f| f.1);
    // Les trois variantes : type, élancé, étalé et bas branchu.
    match variante {
        1 => {
            rx *= 0.80;
            rz *= 1.05;
            cz += 0.02;
        }
        2 => {
            rx *= 1.16;
            rz *= 0.92;
            bas *= 0.75;
            cz -= 0.03;
        }
        _ => {}
    }
    rz = rz.min(1.0 - cz);
    let penche = [h.entre(-0.03, 0.03), 0.0, h.entre(-0.03, 0.03)];
    let coeur = add([0.0, cz, 0.0], penche);
    // Des grosses et des petites, certaines détachées : contour déchiqueté, trouées de ciel.
    let mut lobes: Vec<(V, f32)> = (0..17)
        .map(|k| {
            let d = direction(h);
            let loin = if k < 11 { 0.62 } else { 0.92 };
            let rayon = if k < 11 {
                h.entre(0.34, 0.54)
            } else {
                h.entre(0.16, 0.28)
            };
            let c = add(
                coeur,
                [
                    d[0] * rx * loin,
                    d[1] * rz * (loin + 0.04),
                    d[2] * rx * loin,
                ],
            );
            (c, rayon)
        })
        .collect();
    lobes.push((coeur, 0.56));

    if r > 0.0 {
        let tronc = |y: f32| -> V {
            let t = (y / cz).clamp(0.0, 1.0);
            [penche[0] * t * t, y, penche[2] * t * t]
        };
        // Empattement au pied, puis le fût et la flèche.
        let fut: Vec<(V, f32)> = [
            (0.0, 1.75),
            (0.03, 1.2),
            (cz * 0.4, 0.98),
            (cz * 0.78, 0.66),
            (cz + rz * 0.5, 0.14),
        ]
        .into_iter()
        .map(|(y, k)| (tronc(y), r * k))
        .collect();
        branche(&mut p.bois, &fut, if fin { 9 } else { 5 }, 0.9);
        // Aucune branche ne part au-dessus du fût : elle flotterait.
        let sommet = cz + rz * 0.5 - 0.03;
        for (k, &(c, _)) in lobes[..lobes.len() - 1].iter().enumerate() {
            if !fin && k % 2 == 1 {
                continue;
            }
            let depart = tronc((c[1] - h.entre(0.12, 0.24)).max(bas * 0.8).min(sommet));
            let milieu = add(mul(add(depart, c), 0.5), [0.0, 0.07, 0.0]);
            let membre = courbe(
                depart,
                milieu,
                c,
                r * 0.55,
                r * 0.09,
                if fin { 4 } else { 2 },
            );
            branche(&mut p.bois, &membre, if fin { 6 } else { 3 }, 0.75);
            if fin {
                for _ in 0..3 {
                    let de = membre[2].0;
                    let d = direction(h);
                    let vers = add(c, [d[0] * rx * 0.3, d[1] * rz * 0.3, d[2] * rx * 0.3]);
                    let milieu = add(mul(add(de, vers), 0.5), [0.0, 0.03, 0.0]);
                    branche(
                        &mut p.bois,
                        &courbe(de, milieu, vers, r * 0.12, r * 0.02, 2),
                        4,
                        0.6,
                    );
                }
            }
        }
    }

    if nu {
        ramure(&mut p.bois, &lobes, penche, [bas, rx, rz, cz, r], h);
        return p;
    }

    let (n, taille) = match (essence, fin) {
        (BUISSON, true) => (1900, 0.12),
        (BUISSON, false) => (160, 0.26),
        (PEUPLIER, true) => (2600, 0.068),
        (PEUPLIER, false) => (300, 0.15),
        (_, true) => (3600, 0.082),
        (_, false) => (320, 0.205),
    };
    let sol = bas.max(0.02);
    // Chaque touffe a sa clarté : l'arbre se lit en masses et non en une boule unie.
    let clartes: Vec<f32> = lobes.iter().map(|_| h.entre(0.82, 1.14)).collect();
    for i in 0..n {
        let (lc, lr) = lobes[i % lobes.len()];
        let d = direction(h);
        let k = lr * h.entre(0.62, 1.0);
        let mut q = add(lc, [d[0] * rx * k, d[1] * rz * k, d[2] * rx * k]);
        if q[1] < sol {
            q[1] = sol + h.entre(0.0, 0.08);
        }
        // La cime ne dépasse pas la hauteur de l'arbre (les vues des imposteurs sont cadrées dessus).
        let plafond = 1.0 - 0.3 * taille;
        if q[1] > plafond {
            q[1] = plafond - h.entre(0.0, 0.09);
        }
        let dehors = unit(sub(q, [0.0, cz, 0.0]));
        let axe = unit(add(
            add(mul(dehors, 0.7), mul(direction(h), 0.8)),
            [0.0, 0.25, 0.0],
        ));
        let cote = unit(cross(axe, direction(h)));
        // Ombre propre : sombre au cœur et en bas.
        let e = q[0].hypot(q[2]) / rx;
        let haut = (q[1] - cz) / rz;
        // Le dessous de chaque touffe est dans l'ombre de son dessus.
        let dans_la_touffe = ((q[1] - lc[1]) / (lr * rz)).clamp(-1.0, 1.0);
        let ombre = ((0.45 + 0.40 * e.hypot(haut) + 0.20 * haut)
            * (0.88 + 0.24 * dans_la_touffe)
            * clartes[i % lobes.len()])
        .clamp(0.30, 1.0);
        let long = taille * h.entre(0.8, 1.2);
        carte(
            &mut p.feuillage,
            essence,
            sub(q, mul(axe, long * 0.5)),
            axe,
            cote,
            long,
            long,
            // Normales bombées autour de la touffe (et un peu du houppier) : chacune a son côté éclairé.
            add(mul(coeur, 0.3), mul(lc, 0.7)),
            ombre,
        );
    }
    p
}

/// La ramure d'un feuillu nu : vers chaque touffe une branche, quatre rameaux, trois brindilles par rameau. Dessinée en
/// bois, elle reste entière à toute distance là où une texture de brindilles se défaisait en points.
fn ramure(
    bois: &mut Geo,
    lobes: &[(V, f32)],
    penche: V,
    [bas, rx, rz, cz, r]: [f32; 5],
    h: &mut Hasard,
) {
    // Les buissons n'ont pas de tronc : leurs branches partent du pied.
    let gros = if r > 0.0 { r } else { 0.012 };
    let autour = |c: V, k: f32, h: &mut Hasard| {
        let d = direction(h);
        let mut q = add(c, [d[0] * rx * k, d[1] * rz * k, d[2] * rx * k]);
        q[1] = q[1].clamp(0.03, 0.99);
        q
    };
    for &(c, lr) in lobes {
        let depart = if r > 0.0 {
            let y = (c[1] - h.entre(0.12, 0.24))
                .max(bas * 0.8)
                .min(cz + rz * 0.5 - 0.03);
            let t = (y / cz).clamp(0.0, 1.0);
            [penche[0] * t * t, y, penche[2] * t * t]
        } else {
            [0.0, 0.0, 0.0]
        };
        let milieu = add(mul(add(depart, c), 0.5), [0.0, 0.07, 0.0]);
        let membre = courbe(depart, milieu, c, gros * 0.45, gros * 0.10, 2);
        branche(bois, &membre, 3, 0.75);
        for k in 0..4 {
            let de = if k < 2 { membre[1].0 } else { c };
            let vers = autour(c, lr * h.entre(0.6, 1.0), h);
            let coude = add(mul(add(de, vers), 0.5), [0.0, 0.02, 0.0]);
            branche(bois, &[(de, gros * 0.14), (vers, gros * 0.05)], 3, 0.65);
            for j in 0..3 {
                let pied = if j == 0 {
                    vers
                } else {
                    add(de, mul(sub(vers, de), 0.3 + 0.3 * j as f32))
                };
                let d = direction(h);
                let long = h.entre(0.05, 0.11);
                let axe = unit(add(d, mul(unit(sub(vers, coude)), 0.8)));
                let mut bout = add(pied, mul(axe, long));
                bout[1] = bout[1].clamp(0.02, 1.04);
                branche(bois, &[(pied, gros * 0.06), (bout, gros * 0.015)], 3, 0.6);
            }
        }
    }
}

fn resineux(essence: usize, variante: usize, fin: bool, h: &mut Hasard) -> Plante {
    let mut p = Plante::default();
    // Élancement et dégagement du fût selon la variante.
    let (large, degage) = match variante {
        1 => (0.82, 0.04),
        2 => (1.14, -0.02),
        _ => (1.0, 0.0),
    };
    let pin = essence == PIN;
    let fut: Vec<(V, f32)> = [(0.0, 0.040), (0.04, 0.030), (0.55, 0.018), (0.95, 0.003)]
        .into_iter()
        .map(|(y, r)| ([0.0, y, 0.0], r))
        .collect();
    branche(&mut p.bois, &fut, if fin { 9 } else { 5 }, 0.9);
    if pin {
        let coeur = [0.0, 0.66, 0.0];
        let touffes: Vec<V> = (0..30)
            .map(|k| {
                let a = k as f32 * 2.4 + h.entre(-0.3, 0.3);
                let y = 0.34
                    + degage * 2.0
                    + (0.62 - degage * 2.0) * (k as f32 / 29.0)
                    + h.entre(-0.03, 0.03);
                let portee = large
                    * 0.24
                    * (1.0 - ((y - 0.60) / 0.40).powi(2)).max(0.06).sqrt()
                    * h.entre(0.65, 1.15);
                let bout = [a.cos() * portee, y + 0.03, a.sin() * portee];
                let de = [0.0, y - 0.07, 0.0];
                let milieu = add(mul(add(de, bout), 0.5), [0.0, -0.02, 0.0]);
                if fin || k % 2 == 0 {
                    let pas = if fin { 3 } else { 1 };
                    branche(
                        &mut p.bois,
                        &courbe(de, milieu, bout, 0.010, 0.002, pas),
                        if fin { 5 } else { 3 },
                        0.75,
                    );
                }
                bout
            })
            .collect();
        let (n, taille) = if fin { (2400, 0.12) } else { (240, 0.23) };
        for i in 0..n {
            let c = touffes[i % touffes.len()];
            let d = direction(h);
            let q = add(c, [d[0] * 0.09, d[1] * 0.045, d[2] * 0.09]);
            let axe = unit(add(direction(h), [0.0, 0.7, 0.0]));
            let cote = unit(cross(axe, direction(h)));
            let ombre = (0.45 + 0.45 * (q[1] - 0.3) + d[1] * 0.35).clamp(0.35, 1.0);
            carte(
                &mut p.feuillage,
                essence,
                sub(q, mul(axe, taille * 0.45)),
                axe,
                cote,
                taille,
                taille,
                coeur,
                ombre,
            );
        }
        return p;
    }
    let sapin = essence == SAPIN;
    let (pied, base): (f32, f32) = if sapin { (0.13, 0.27) } else { (0.07, 0.29) };
    let (pied, base) = ((pied + degage).max(0.04), base * large);
    let (etages, par) = if fin { (44, 8) } else { (17, 6) };
    for k in 0..etages {
        let u = k as f32 / (etages - 1) as f32;
        let y = pied + (0.97 - pied) * u;
        let rayon = base * (1.0 - u).powf(if sapin { 0.75 } else { 0.95 }) + 0.035;
        for j in 0..par {
            let a = j as f32 / par as f32 * TAU + k as f32 * 0.9 + h.entre(-0.25, 0.25);
            let dehors = [a.cos(), 0.0, a.sin()];
            let pente = if sapin {
                -0.12 + 0.45 * u
            } else {
                -0.42 + 0.75 * u
            };
            let axe = unit(add(dehors, [0.0, pente + h.entre(-0.1, 0.1), 0.0]));
            // Le rameau est un peu roulé : visible de côté comme de dessus.
            let cote = unit(cross(axe, [0.0, 1.0, 0.0]));
            let roule = h.entre(-0.7, 0.7);
            let cote = unit(add(
                mul(cote, roule.cos()),
                mul(cross(axe, cote), roule.sin()),
            ));
            let long = rayon * h.entre(0.85, 1.12);
            // Les branches basses retombent jusqu'au sol, pas dessous.
            let mut axe = axe;
            if axe[1] * long < -y {
                axe[1] = -y / long;
            }
            let largeur = long * if fin { 0.92 } else { 1.15 };
            let ombre = (0.55 + 0.45 * u + h.entre(-0.08, 0.08)).clamp(0.40, 1.0);
            carte(
                &mut p.feuillage,
                essence,
                [0.0, y, 0.0],
                axe,
                cote,
                long,
                largeur,
                [0.0, y - 0.18, 0.0],
                ombre,
            );
        }
    }
    for j in 0..4 {
        let a = j as f32 * std::f32::consts::FRAC_PI_4;
        carte(
            &mut p.feuillage,
            essence,
            [0.0, 0.86, 0.0],
            [0.0, 1.0, 0.0],
            [a.cos(), 0.0, a.sin()],
            0.14,
            0.09,
            [0.0, 0.8, 0.0],
            1.0,
        );
    }
    p
}

/// L'arbre d'une essence et d'une variante. `fin` : très détaillé (pour les vues des imposteurs) ; sinon le maillage
/// allégé du même squelette, dessiné de près dans le jeu.
pub fn plante(essence: usize, variante: usize, fin: bool) -> Plante {
    let essence = essence.min(ESSENCES - 1);
    let mut h = hasard_de_plante(essence, variante);
    if matches!(essence, EPICEA | PIN | SAPIN) {
        resineux(essence, variante, fin, &mut h)
    } else {
        feuillu(essence, variante, fin, false, &mut h)
    }
}

fn hasard_de_plante(essence: usize, variante: usize) -> Hasard {
    Hasard(melange(0x0A2B_0000 + (essence * 16 + variante) as u64))
}

/// Vrai quand l'essence a perdu ses feuilles ce mois-là (les résineux jamais).
pub fn est_nue(essence: usize, mois: u32) -> bool {
    let essence = essence.min(ESSENCES - 1);
    !matches!(essence, EPICEA | PIN | SAPIN) && saison(essence, mois).0 < 0.1
}

/// L'arbre vu de près au mois `mois` : un feuillu dépouillé montre sa ramure au lieu de cartes de feuillage.
pub fn plante_du_mois(essence: usize, variante: usize, mois: u32) -> Plante {
    let essence = essence.min(ESSENCES - 1);
    if !est_nue(essence, mois) {
        return plante(essence, variante, false);
    }
    let mut h = hasard_de_plante(essence, variante);
    feuillu(essence, variante, false, true, &mut h)
}

// --------------------------------------------------------------------------------------------------- feuillage peint

/// Côté (pixels) d'une case de l'atlas de feuillage, 4 × 2 cases.
pub const CASE: usize = 512;
const SUR: usize = 3;

struct Toile {
    n: usize,
    px: Vec<[u8; 4]>,
}

impl Toile {
    fn new(n: usize) -> Self {
        Self {
            n,
            px: vec![[0; 4]; n * n],
        }
    }

    /// Polygone plein (règle pair-impair), balayé ligne par ligne.
    fn polygone(&mut self, pts: &[(f32, f32)], couleur: [u8; 3]) {
        let (mut y0, mut y1) = (f32::MAX, f32::MIN);
        for p in pts {
            (y0, y1) = (y0.min(p.1), y1.max(p.1));
        }
        let n = self.n;
        let mut coupes: Vec<f32> = Vec::with_capacity(16);
        for j in (y0.max(0.0) as usize)..((y1.max(0.0) as usize + 1).min(n)) {
            let y = j as f32 + 0.5;
            coupes.clear();
            for k in 0..pts.len() {
                let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
                if (a.1 <= y) != (b.1 <= y) {
                    coupes.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            coupes.sort_by(f32::total_cmp);
            for c in coupes.chunks(2).filter(|c| c.len() == 2) {
                let i0 = c[0].max(0.0).round() as usize;
                let i1 = (c[1].max(0.0).round() as usize).min(n);
                for i in i0.min(n)..i1 {
                    self.px[j * n + i] = [couleur[0], couleur[1], couleur[2], 255];
                }
            }
        }
    }

    /// Trait épais à bouts ronds.
    fn trait_(&mut self, a: (f32, f32), b: (f32, f32), largeur: f32, couleur: [u8; 3]) {
        let n = self.n as f32;
        let r = largeur * 0.5;
        let x0 = (a.0.min(b.0) - r).clamp(0.0, n) as usize;
        let x1 = (a.0.max(b.0) + r + 1.0).clamp(0.0, n) as usize;
        let y0 = (a.1.min(b.1) - r).clamp(0.0, n) as usize;
        let y1 = (a.1.max(b.1) + r + 1.0).clamp(0.0, n) as usize;
        let d = (b.0 - a.0, b.1 - a.1);
        let l2 = (d.0 * d.0 + d.1 * d.1).max(1e-9);
        for j in y0..y1 {
            for i in x0..x1 {
                let p = (i as f32 + 0.5 - a.0, j as f32 + 0.5 - a.1);
                let t = ((p.0 * d.0 + p.1 * d.1) / l2).clamp(0.0, 1.0);
                if (p.0 - d.0 * t).hypot(p.1 - d.1 * t) <= r {
                    self.px[j * self.n + i] = [couleur[0], couleur[1], couleur[2], 255];
                }
            }
        }
    }

    /// Réduit d'un facteur `k` : couleur moyenne des pixels peints, alpha = part peinte.
    fn reduite(&self, k: usize) -> Vec<[u8; 4]> {
        let m = self.n / k;
        let mut out = vec![[0u8; 4]; m * m];
        for j in 0..m {
            for i in 0..m {
                let (mut s, mut a) = ([0u32; 3], 0u32);
                for y in 0..k {
                    for x in 0..k {
                        let p = self.px[(j * k + y) * self.n + i * k + x];
                        if p[3] > 0 {
                            for c in 0..3 {
                                s[c] += u32::from(p[c]);
                            }
                            a += 1;
                        }
                    }
                }
                if a > 0 {
                    let c = s.map(|v| (v / a) as u8);
                    out[j * m + i] = [c[0], c[1], c[2], (a * 255 / (k * k) as u32) as u8];
                }
            }
        }
        out
    }
}

/// Étale la couleur dans le vide : sans cela les niveaux de mipmaps noircissent les bords des feuilles.
fn etaler(px: &mut [[u8; 4]], n: usize, passes: usize) {
    let mut plein: Vec<bool> = px.iter().map(|p| p[3] > 8).collect();
    for _ in 0..passes {
        let avant = plein.clone();
        for j in 0..n {
            for i in 0..n {
                let k = j * n + i;
                if avant[k] {
                    continue;
                }
                let (mut s, mut m) = ([0u32; 3], 0u32);
                let voisins = [
                    (i > 0).then(|| k - 1),
                    (i + 1 < n).then(|| k + 1),
                    (j > 0).then(|| k - n),
                    (j + 1 < n).then(|| k + n),
                ];
                for v in voisins.into_iter().flatten() {
                    if avant[v] {
                        for c in 0..3 {
                            s[c] += u32::from(px[v][c]);
                        }
                        m += 1;
                    }
                }
                if m > 0 {
                    for c in 0..3 {
                        px[k][c] = s[c].checked_div(m).unwrap_or(0) as u8;
                    }
                    plein[k] = true;
                }
            }
        }
    }
    let (mut s, mut m) = ([0u64; 3], 0u64);
    for (p, &ok) in px.iter().zip(&plein) {
        if ok {
            for c in 0..3 {
                s[c] += u64::from(p[c]);
            }
            m += 1;
        }
    }
    let moyenne = s.map(|v| v.checked_div(m).unwrap_or(0) as u8);
    for (p, &ok) in px.iter_mut().zip(&plein) {
        if !ok {
            p[..3].copy_from_slice(&moyenne);
        }
    }
}

fn ton(base: [f32; 3], h: &mut Hasard, ampl: f32) -> [u8; 3] {
    let k = 1.0 + h.entre(-ampl, ampl);
    let j = h.entre(-8.0, 8.0);
    [base[0] * k + j, base[1] * k, base[2] * k - j].map(|v| v.clamp(0.0, 255.0) as u8)
}

/// Contour d'une feuille, pétiole en (0, 0), pointe en (1, 0).
fn contour(essence: usize) -> Vec<(f32, f32)> {
    if essence == 3 {
        // Érable : cinq lobes pointus en étoile autour du pétiole.
        let mut pts = vec![(0.0, 0.0)];
        for (ang, r) in [
            (-115.0f32, 0.42f32),
            (-58.0, 0.72),
            (0.0, 1.0),
            (58.0, 0.72),
            (115.0, 0.42),
        ] {
            for (da, k) in [
                (-22.0f32, 0.45f32),
                (-9.0, 0.8),
                (-6.0, 0.68),
                (0.0, 1.0),
                (6.0, 0.68),
                (9.0, 0.8),
                (22.0, 0.45),
            ] {
                let b = (ang + da).to_radians();
                pts.push((0.12 + r * k * b.cos() * 0.88, r * k * b.sin() * 0.88));
            }
        }
        return pts;
    }
    let pi = std::f32::consts::PI;
    let haut: Vec<(f32, f32)> = (0..=36)
        .map(|i| {
            let t = i as f32 / 36.0;
            let base = (pi * t).sin().max(0.0).powf(0.8);
            let w = match essence {
                0 => 0.30 * base * (1.0 + 0.34 * (t * pi * 7.0).sin()),
                1 => 0.31 * base * (1.0 + 0.03 * (t * pi * 16.0).sin()),
                PEUPLIER => {
                    0.46 * (pi * (t * 1.15).min(1.0).powf(0.6)).sin().max(0.0)
                        * (1.0 - t).powf(0.35)
                }
                _ => 0.34 * base,
            };
            (t, w)
        })
        .collect();
    let bas: Vec<(f32, f32)> = haut.iter().rev().map(|&(t, w)| (t, -w)).collect();
    haut.into_iter().chain(bas).collect()
}

/// Feuillage d'un feuillu au mois donné : part de feuilles restantes et couleurs (sRGB) entre lesquelles chaque feuille
/// tire la sienne ; vide : le vert d'été. Calendrier d'une année type du nord de la France, NON VÉRIFIÉ.
fn saison(essence: usize, mois: u32) -> (f32, &'static [[f32; 3]]) {
    const TENDRE: &[[f32; 3]] = &[[138.0, 168.0, 58.0], [156.0, 176.0, 70.0]];
    const FRAIS: &[[f32; 3]] = &[[108.0, 146.0, 50.0], [96.0, 134.0, 48.0]];
    const PALI: &[[f32; 3]] = &[
        [104.0, 122.0, 46.0],
        [142.0, 132.0, 48.0],
        [88.0, 112.0, 44.0],
    ];
    const MORTES: &[[f32; 3]] = &[[132.0, 92.0, 48.0], [116.0, 78.0, 42.0]];
    const CHENE: &[[f32; 3]] = &[
        [138.0, 112.0, 48.0],
        [118.0, 94.0, 42.0],
        [104.0, 114.0, 46.0],
    ];
    const HETRE: &[[f32; 3]] = &[
        [160.0, 110.0, 44.0],
        [142.0, 90.0, 40.0],
        [172.0, 138.0, 50.0],
    ];
    const PEUPLIER_OR: &[[f32; 3]] = &[
        [192.0, 168.0, 54.0],
        [176.0, 154.0, 48.0],
        [138.0, 146.0, 52.0],
    ];
    const ERABLE: &[[f32; 3]] = &[
        [168.0, 86.0, 38.0],
        [188.0, 130.0, 44.0],
        [144.0, 68.0, 34.0],
    ];
    let automne = match essence {
        0 => CHENE,
        1 => HETRE,
        PEUPLIER => PEUPLIER_OR,
        3 => ERABLE,
        _ => PALI,
    };
    match mois.clamp(1, 12) {
        12 | 1..=3 => match essence {
            // Le hêtre garde quelques feuilles mortes tout l'hiver (très peu par rameau : des dizaines se superposent).
            1 => (0.006, MORTES),
            _ => (0.0, &[]),
        },
        4 => (0.42, TENDRE),
        5 => (0.9, FRAIS),
        9 => (0.95, PALI),
        10 => (0.82, automne),
        11 => (0.25, automne),
        _ => (1.0, &[]),
    }
}

/// Grappe de feuilles sur quelques brindilles partant du bas de la case.
fn rameau_feuillu(d: &mut Toile, h: &mut Hasard, essence: usize, vert: [f32; 3], mois: u32) {
    let t = d.n as f32;
    let (cx, cy) = (t * 0.5, t * 0.54);
    let (densite, palette) = saison(essence, mois);
    // Nue, la ramure se voit : brindilles un peu plus grises et plus épaisses.
    let nu = densite < 0.5;
    let bois = if nu { [104, 98, 90] } else { [74, 58, 42] };
    // Des dizaines de rameaux se superposent : nus, leurs brindilles doivent être fines pour que le ciel passe.
    let ramille = if nu { 1.6 } else { 2.0 };
    let sur = SUR as f32;
    let branche_mere = if nu { sur * 1.6 } else { sur * 4.0 };
    // Une couronne superpose des milliers de grappes : entièrement nue avec neuf branches par grappe, elle restait
    // bouchée à plus de moitié et formait au loin une masse brune. Une branche sur trois l'hiver : le cœur d'un chêne
    // passe de 56 à 30 % de vide bouché (mesuré sur les photos des arbres ; la cible elle-même est réglée à l'œil, NON
    // VÉRIFIÉE).
    let depouille = densite < 0.1;
    let bouts: Vec<((f32, f32), f32)> = (0..9)
        .map(|k| {
            let a = -std::f32::consts::FRAC_PI_2 + (k as f32 - 4.0) * 0.52 + h.entre(-0.15, 0.15);
            let r = t * h.entre(0.22, 0.34);
            let fin = (cx + a.cos() * r, cy + a.sin() * r);
            // Les tirages se font même pour une branche non dessinée : les autres saisons ne changent pas.
            let dessine = !depouille || k % 3 == 0;
            if dessine {
                d.trait_((cx, t * 0.9), (cx, cy), branche_mere, bois);
                d.trait_((cx, cy), fin, branche_mere, bois);
            }
            // Ramilles latérales : la grappe reste ajourée, le bois se devine entre les feuilles.
            for u in [0.35, 0.6, 0.85] {
                let p = (cx + (fin.0 - cx) * u, cy + (fin.1 - cy) * u);
                let signe = if h.un() < 0.5 { -1.0 } else { 1.0 };
                let b = a + signe * h.entre(0.6, 1.2);
                let bout = (p.0 + b.cos() * t * 0.09, p.1 + b.sin() * t * 0.09);
                if !dessine {
                    continue;
                }
                d.trait_(p, bout, sur * ramille, bois);
                if nu {
                    let c = b + signe * 0.7;
                    let q = (bout.0 + c.cos() * t * 0.06, bout.1 + c.sin() * t * 0.06);
                    d.trait_(bout, q, sur * 0.8, bois);
                }
            }
            (fin, a)
        })
        .collect();
    let (taille, n) = match essence {
        0 => (0.078, 380),
        1 => (0.068, 470),
        PEUPLIER => (0.062, 480),
        3 => (0.074, 350),
        _ => (0.052, 750),
    };
    let forme = contour(essence);
    for i in 0..n {
        let ((fx, fy), a) = bouts[i % bouts.len()];
        // Vers le bout des brindilles surtout, en petits paquets : des trous restent entre eux.
        let u = h.un().powf(0.6);
        let (g1, g2) = (gauss(h), gauss(h));
        let x = cx + (fx - cx) * u + g1 * t * 0.045;
        let y = cy + (fy - cy) * u + g2 * t * 0.045;
        if (x - cx).hypot(y - cy) > t * 0.39 {
            continue;
        }
        let angle = a + h.entre(-1.3, 1.3);
        // Les dernières posées sont devant, plus claires.
        let lumiere = 0.78 + 0.36 * (i as f32 / n as f32);
        // Feuille tombée ou pas encore sortie ; l'été, aucun tirage (l'arbre reste exactement le même).
        if densite < 1.0 && h.un() >= densite {
            continue;
        }
        let teinte = if palette.is_empty() {
            vert
        } else {
            palette[((h.un() * palette.len() as f32) as usize).min(palette.len() - 1)]
        };
        let col = ton(teinte.map(|v| v * lumiere), h, 0.16);
        let long = t * taille * h.entre(0.75, 1.2);
        let (c, s) = (angle.cos(), angle.sin());
        let monde: Vec<(f32, f32)> = forme
            .iter()
            .map(|&(u, v)| (x + (u * c - v * s) * long, y + (u * s + v * c) * long))
            .collect();
        d.polygone(&monde, col);
        let nervure = [
            (f32::from(col[0]) * 1.22).min(255.0) as u8,
            (f32::from(col[1]) * 1.18).min(255.0) as u8,
            (f32::from(col[2]) * 1.05).min(255.0) as u8,
        ];
        d.trait_(
            (x, y),
            (x + c * long * 0.9, y + s * long * 0.9),
            sur,
            nervure,
        );
        for v in [0.3, 0.5, 0.68] {
            for sens in [-1.0, 1.0] {
                let p = (x + c * long * v, y + s * long * v);
                let b = angle + sens * 0.8;
                d.trait_(
                    p,
                    (p.0 + b.cos() * long * 0.2, p.1 + b.sin() * long * 0.2),
                    1.0,
                    nervure,
                );
            }
        }
    }
}

/// Écart centré réduit (Box-Muller).
fn gauss(h: &mut Hasard) -> f32 {
    (-2.0 * h.un().max(1e-6).ln()).sqrt() * (TAU * h.un()).cos()
}

/// Rameau de résineux : axe, ramilles, aiguilles. `plat` : aiguilles en deux rangs (sapin).
fn rameau_aiguilles(d: &mut Toile, h: &mut Hasard, vert: [f32; 3], pin: bool, plat: bool) {
    let t = d.n as f32;
    let sur = SUR as f32;
    let bois = [82, 60, 42];
    if pin {
        for _ in 0..26 {
            let x = t * 0.5 + gauss(h) * t * 0.16;
            let y = t * 0.52 + gauss(h) * t * 0.15;
            d.trait_((t * 0.5, t * 0.88), (x, y), sur * 4.0, bois);
            let axe = (y - t * 0.88).atan2(x - t * 0.5);
            for _ in 0..46 {
                let b = axe + h.entre(-1.7, 1.7);
                let l = t * h.entre(0.07, 0.125);
                let col = ton(vert, h, 0.22);
                d.trait_((x, y), (x + b.cos() * l, y + b.sin() * l), sur * 1.7, col);
            }
        }
        return;
    }
    let brin = |d: &mut Toile, h: &mut Hasard, de: (f32, f32), a: f32, lon: f32, epais: f32| {
        d.trait_(
            de,
            (de.0 + a.cos() * lon, de.1 + a.sin() * lon),
            epais,
            bois,
        );
        let pas = (3.0 * sur).max(lon / 70.0);
        let mut s = 0.0;
        while s < lon {
            let p = (de.0 + a.cos() * s, de.1 + a.sin() * s);
            for sens in [-1.0, 1.0] {
                let (b, l) = if plat {
                    (a + sens * h.entre(1.25, 1.55), t * 0.040)
                } else {
                    (a + sens * h.entre(0.45, 1.25), t * 0.034)
                };
                let lum = 0.75 + 0.45 * s / lon;
                let col = ton(vert.map(|v| v * lum), h, 0.14);
                d.trait_(p, (p.0 + b.cos() * l, p.1 + b.sin() * l), sur * 2.4, col);
            }
            s += pas;
        }
    };
    let haut = -std::f32::consts::FRAC_PI_2;
    brin(d, h, (t * 0.5, t * 0.96), haut, t * 0.86, sur * 9.0);
    for i in 0..9 {
        let u = 0.08 + 0.085 * i as f32;
        let y = t * (0.96 - 0.86 * u);
        for sens in [-1.0, 1.0] {
            let a = haut + sens * h.entre(0.85, 1.15);
            brin(
                d,
                h,
                (t * 0.5, y),
                a,
                t * 0.40 * (1.0 - u) + t * 0.05,
                sur * 4.0,
            );
        }
    }
}

fn case_feuillage(essence: usize, mois: u32) -> Vec<[u8; 4]> {
    let mut h = Hasard(melange(0xFE_u64 * 1000 + essence as u64));
    let mut d = Toile::new(CASE * SUR);
    match essence {
        0 => rameau_feuillu(&mut d, &mut h, 0, [78.0, 112.0, 46.0], mois),
        1 => rameau_feuillu(&mut d, &mut h, 1, [86.0, 124.0, 48.0], mois),
        PEUPLIER => rameau_feuillu(&mut d, &mut h, PEUPLIER, [108.0, 138.0, 52.0], mois),
        3 => rameau_feuillu(&mut d, &mut h, 3, [96.0, 128.0, 46.0], mois),
        EPICEA => rameau_aiguilles(&mut d, &mut h, [48.0, 86.0, 50.0], false, false),
        PIN => rameau_aiguilles(&mut d, &mut h, [60.0, 94.0, 58.0], true, false),
        SAPIN => rameau_aiguilles(&mut d, &mut h, [40.0, 78.0, 54.0], false, true),
        _ => rameau_feuillu(&mut d, &mut h, BUISSON, [80.0, 108.0, 44.0], mois),
    }
    let mut px = d.reduite(SUR);
    etaler(&mut px, CASE, 24);
    px
}

/// Image RGBA8 sRGB.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub largeur: usize,
    pub hauteur: usize,
    pub px: Vec<u8>,
}

/// Exécute `f(0..n)` sur plusieurs cœurs et rend les résultats dans l'ordre.
fn en_parallele<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let fils = std::thread::available_parallelism()
        .map_or(4, |c| c.get())
        .clamp(1, 8);
    let suivant = std::sync::atomic::AtomicUsize::new(0);
    let mut faits: Vec<(usize, T)> = std::thread::scope(|s| {
        let travaux: Vec<_> = (0..fils)
            .map(|_| {
                s.spawn(|| {
                    let mut v = Vec::new();
                    loop {
                        let k = suivant.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if k >= n {
                            return v;
                        }
                        v.push((k, f(k)));
                    }
                })
            })
            .collect();
        travaux
            .into_iter()
            .flat_map(|t| t.join().unwrap_or_default())
            .collect()
    });
    faits.sort_by_key(|f| f.0);
    faits.into_iter().map(|f| f.1).collect()
}

/// Atlas de feuillage : une grappe par essence, 4 × 2 cases de [`CASE`] pixels.
pub fn atlas_feuillage() -> Image {
    atlas_feuillage_du_mois(7)
}

/// Le même atlas au mois `mois` (1 à 12) : feuilles tendres au printemps, rousses à l'automne, ramure nue l'hiver ;
/// les résineux ne changent pas.
pub fn atlas_feuillage_du_mois(mois: u32) -> Image {
    let cases = en_parallele(ESSENCES, |e| case_feuillage(e, mois));
    let (l, h) = (CASE * 4, CASE * 2);
    let mut px = vec![0u8; l * h * 4];
    for (e, case) in cases.iter().enumerate() {
        let (x0, y0) = ((e % 4) * CASE, (e / 4) * CASE);
        for j in 0..CASE {
            let debut = ((y0 + j) * l + x0) * 4;
            px[debut..debut + CASE * 4]
                .copy_from_slice(case[j * CASE..(j + 1) * CASE].as_flattened());
        }
    }
    Image {
        largeur: l,
        hauteur: h,
        px,
    }
}

// ------------------------------------------------------------------------------------------------------------ écorce

/// Côté (pixels) d'une tuile d'écorce, qui se répète.
pub const ECORCE_PX: usize = 256;

/// Écorce `genre` (voir [`ecorce_de`]) : couleur sRGB et normale (OpenGL), qui se raccordent à elles-mêmes.
pub fn ecorce(genre: usize) -> (Image, Image) {
    let n = ECORCE_PX;
    // Hauteur (0 à 1) et couleur linéaire en tout point de la tuile.
    let point = |u: f32, v: f32| -> (f32, [f32; 3]) {
        // Déformation douce pour que les sillons serpentent.
        let tord = (fbm(u, v, 4, 3, 7) - 0.5) * 0.12;
        match genre {
            0 => {
                // Crêtes verticales séparées par de profonds sillons, coupées en travers.
                let x = ((u + tord) * 9.0).fract();
                let crete = (1.0 - (2.0 * x - 1.0).abs()).powf(0.45);
                let fente = (bruit(u, v + tord, 14, 3) - 0.62).max(0.0) * 3.0;
                let h = (crete - fente).clamp(0.0, 1.0) * 0.85 + 0.15 * bruit(u, v, 64, 4);
                let c = mixer(srgb(92, 76, 60), srgb(176, 156, 128), h);
                (h, c)
            }
            1 => {
                // Lisse, gris argent, petites rides horizontales et taches claires.
                let ride = (bruit(u * 0.25, v + tord * 0.3, 48, 11) - 0.6).max(0.0) * 2.0;
                let tache = (fbm(u, v, 5, 3, 12) - 0.55).max(0.0) * 2.5;
                let h = 0.6 + 0.15 * bruit(u, v, 32, 13) - ride * 0.4;
                let c = mixer(srgb(134, 130, 120), srgb(184, 182, 170), tache.min(1.0));
                (h.clamp(0.0, 1.0), mixer(c, srgb(96, 90, 80), ride.min(1.0)))
            }
            2 => {
                // Gris vert, crevasses en losanges.
                let a = ((u + tord) * 5.0 + v * 7.0).fract();
                let b = ((u + tord) * 5.0 - v * 7.0).rem_euclid(1.0);
                let losange = ((2.0 * a - 1.0).abs() * (2.0 * b - 1.0).abs()).sqrt();
                let h = (1.0 - losange * 0.8) * 0.8 + 0.2 * bruit(u, v, 40, 21);
                (h, mixer(srgb(108, 102, 82), srgb(184, 180, 156), h))
            }
            3 => {
                // Pin : grandes plaques orangées aux joints sombres.
                let (d1, d2, id) = voronoi(u + tord, v, 6, 3, 31);
                let joint = ((d2 - d1) * 6.0).min(1.0);
                let h = joint * 0.8 + 0.2 * bruit(u, v, 48, 32);
                let plaque = mixer(srgb(168, 104, 68), srgb(208, 146, 100), id);
                (h, mixer(srgb(88, 60, 46), plaque, joint))
            }
            _ => {
                // Épicéa et sapin : petites écailles brun gris.
                let (d1, d2, id) = voronoi(u + tord * 0.5, v, 14, 14, 41);
                let joint = ((d2 - d1) * 5.0).min(1.0);
                let h = joint * 0.7 + 0.3 * bruit(u, v, 64, 42);
                let ecaille = mixer(srgb(122, 98, 82), srgb(164, 140, 122), id);
                (h, mixer(srgb(74, 58, 48), ecaille, joint))
            }
        }
    };
    let relief: Vec<(f32, [f32; 3])> = (0..n * n)
        .map(|k| point((k % n) as f32 / n as f32, (k / n) as f32 / n as f32))
        .collect();
    let h = |i: usize, j: usize| relief[(j % n) * n + i % n].0;
    // Pente : la hauteur 1 vaut une dizaine de texels.
    let pente = [9.0, 3.0, 6.0, 8.0, 6.0][genre.min(ECORCES - 1)] * 0.5;
    let mut couleur = vec![255u8; n * n * 4];
    let mut normale = vec![255u8; n * n * 4];
    for j in 0..n {
        for i in 0..n {
            let k = j * n + i;
            let (hk, c) = relief[k];
            // Les creux restent dans l'ombre.
            let ao = 0.55 + 0.45 * hk;
            for a in 0..3 {
                couleur[k * 4 + a] = vers_srgb(c[a] * ao);
            }
            let dx = (h(i + 1, j) - h(i + n - 1, j)) * pente;
            // Image vers le bas, normale OpenGL vers le haut.
            let dy = (h(i, j + n - 1) - h(i, j + 1)) * pente;
            let v = unit([-dx, -dy, 1.0]);
            for a in 0..3 {
                normale[k * 4 + a] = ((v[a] * 0.5 + 0.5) * 255.0).round() as u8;
            }
        }
    }
    let image = |px| Image {
        largeur: n,
        hauteur: n,
        px,
    };
    (image(couleur), image(normale))
}

/// Distances aux deux germes les plus proches (en mailles) et nombre propre à la cellule la plus proche, sur une grille
/// périodique de `cx` × `cy` germes.
fn voronoi(u: f32, v: f32, cx: i64, cy: i64, graine: u64) -> (f32, f32, f32) {
    let (x, y) = (u * cx as f32, v * cy as f32);
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    let (mut d1, mut d2, mut id) = (f32::MAX, f32::MAX, 0.0);
    for b in j - 1..=j + 1 {
        for a in i - 1..=i + 1 {
            let k =
                melange((a.rem_euclid(cx) as u64) << 32 ^ b.rem_euclid(cy) as u64 ^ graine << 48);
            let px = a as f32 + (k >> 8 & 0xFFFF) as f32 / 65536.0;
            let py = b as f32 + (k >> 24 & 0xFFFF) as f32 / 65536.0;
            let d = (x - px).hypot(y - py);
            if d < d1 {
                (d2, d1, id) = (d1, d, (k >> 48) as f32 / 65536.0);
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    (d1, d2, id)
}

// ------------------------------------------------------------------------------------------------------------ vues

/// Vues par côté de la grille hémi-octaédrique (la même que `foret_imposteur.wesl`).
pub const VUES: usize = 8;
/// Côté (pixels) d'une vue.
pub const VUE_PX: usize = 128;
/// Rayon de la sphère englobante d'un arbre de hauteur 1, centrée à mi-hauteur.
pub const RAYON: f32 = 0.64;
/// Cases par rangée de l'atlas des vues ; une case (8 × 8 vues) par essence et par variante.
pub const COLONNES: usize = 4;
pub const RANGEES: usize = (ESSENCES * VARIANTES).div_ceil(COLONNES);

/// Direction vers la caméra de la vue `(i, j)`.
pub fn direction_vue(i: usize, j: usize) -> [f32; 3] {
    let e = |k: usize| k as f32 / (VUES - 1) as f32 * 2.0 - 1.0;
    let p = ((e(i) + e(j)) * 0.5, (e(i) - e(j)) * 0.5);
    unit([p.0, 1.0 - p.0.abs() - p.1.abs(), p.1])
}

/// Texture plaquée sur une partie : répétée (écorce) ou découpée par sa transparence (feuillage).
struct Texture<'a> {
    l: usize,
    h: usize,
    px: &'a [u8],
}

impl Texture<'_> {
    fn lire(&self, uv: [f32; 2]) -> [u8; 4] {
        let x = ((uv[0].rem_euclid(1.0) * self.l as f32) as usize).min(self.l - 1);
        let y = ((uv[1].rem_euclid(1.0) * self.h as f32) as usize).min(self.h - 1);
        let k = (y * self.l + x) * 4;
        [self.px[k], self.px[k + 1], self.px[k + 2], self.px[k + 3]]
    }
}

/// Réduction par 4 qui garde la couleur des pixels opaques : à 128 px par vue, la feuille pleine résolution scintille.
fn reduite_quart(im: &Image) -> Image {
    let (l, h) = (im.largeur / 4, im.hauteur / 4);
    let mut px = vec![0u8; l * h * 4];
    for y in 0..h {
        for x in 0..l {
            let (mut s, mut a, mut poids) = ([0u32; 3], 0u32, 0u32);
            for j in 0..4 {
                for i in 0..4 {
                    let k = ((4 * y + j) * im.largeur + 4 * x + i) * 4;
                    let al = u32::from(im.px[k + 3]);
                    for c in 0..3 {
                        s[c] += u32::from(im.px[k + c]) * al;
                    }
                    a += al;
                    poids += 1;
                }
            }
            let k = (y * l + x) * 4;
            for c in 0..3 {
                px[k + c] = s[c].checked_div(a).unwrap_or(0) as u8;
            }
            px[k + 3] = (a / poids) as u8;
        }
    }
    Image {
        largeur: l,
        hauteur: h,
        px,
    }
}

/// Image d'une vue en cours, suréchantillonnée deux fois : profondeur, couleur, normale.
struct Vue {
    z: Vec<f32>,
    c: Vec<[u8; 3]>,
    n: Vec<[f32; 2]>,
}

const RENDU: usize = VUE_PX * 2;

impl Vue {
    fn tracer(&mut self, g: &Geo, t: &Texture, d: V, droite: V, haut: V) {
        let projete: Vec<[f32; 3]> = g
            .positions
            .iter()
            .map(|&p| {
                let l = sub(p, [0.0, 0.5, 0.0]);
                [
                    (0.5 + dot(l, droite) / (2.0 * RAYON)) * RENDU as f32,
                    (0.5 - dot(l, haut) / (2.0 * RAYON)) * RENDU as f32,
                    dot(l, d),
                ]
            })
            .collect();
        for tri in g.indices.as_chunks::<3>().0 {
            let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            let (p, q, r) = (projete[a], projete[b], projete[c]);
            let aire = (q[0] - p[0]) * (r[1] - p[1]) - (r[0] - p[0]) * (q[1] - p[1]);
            if aire.abs() < 1e-6 {
                continue;
            }
            let x0 = p[0].min(q[0]).min(r[0]).max(0.0) as usize;
            let x1 = (p[0].max(q[0]).max(r[0]) + 1.0).clamp(0.0, RENDU as f32) as usize;
            let y0 = p[1].min(q[1]).min(r[1]).max(0.0) as usize;
            let y1 = (p[1].max(q[1]).max(r[1]) + 1.0).clamp(0.0, RENDU as f32) as usize;
            let inv = 1.0 / aire;
            for j in y0..y1 {
                let y = j as f32 + 0.5;
                for i in x0..x1 {
                    let x = i as f32 + 0.5;
                    let w1 = ((x - p[0]) * (r[1] - p[1]) - (r[0] - p[0]) * (y - p[1])) * inv;
                    let w2 = ((q[0] - p[0]) * (y - p[1]) - (x - p[0]) * (q[1] - p[1])) * inv;
                    let w0 = 1.0 - w1 - w2;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let z = w0 * p[2] + w1 * q[2] + w2 * r[2];
                    let k = j * RENDU + i;
                    if z <= self.z[k] {
                        continue;
                    }
                    let mix = |v: [f32; 3]| w0 * v[0] + w1 * v[1] + w2 * v[2];
                    let uv = [
                        mix([g.uv[a][0], g.uv[b][0], g.uv[c][0]]),
                        mix([g.uv[a][1], g.uv[b][1], g.uv[c][1]]),
                    ];
                    let texel = t.lire(uv);
                    if texel[3] < 100 {
                        continue;
                    }
                    let teinte = mix([g.couleurs[a][0], g.couleurs[b][0], g.couleurs[c][0]]);
                    self.z[k] = z;
                    let lin = srgb(texel[0], texel[1], texel[2]);
                    self.c[k] = lin.map(|v| vers_srgb(v * teinte));
                    let n = unit([
                        mix([g.normales[a][0], g.normales[b][0], g.normales[c][0]]),
                        mix([g.normales[a][1], g.normales[b][1], g.normales[c][1]]),
                        mix([g.normales[a][2], g.normales[b][2], g.normales[c][2]]),
                    ]);
                    self.n[k] = [n[0], n[2]];
                }
            }
        }
    }
}

/// Les 64 vues d'un arbre : couleur et normales d'une case de `VUES × VUE_PX` pixels de côté.
fn photographier(
    essence: usize,
    variante: usize,
    feuilles: &Image,
    ecorces: &[Image],
) -> (Vec<u8>, Vec<u8>) {
    let p = plante(essence, variante, true);
    let cote = VUES * VUE_PX;
    let mut couleur = vec![0u8; cote * cote * 4];
    let mut normale = vec![128u8; cote * cote * 4];
    let feuilles = Texture {
        l: feuilles.largeur,
        h: feuilles.hauteur,
        px: &feuilles.px,
    };
    let ecorce = &ecorces[ecorce_de(essence)];
    let ecorce = Texture {
        l: ecorce.largeur,
        h: ecorce.hauteur,
        px: &ecorce.px,
    };
    let mut vue = Vue {
        z: vec![f32::MIN; RENDU * RENDU],
        c: vec![[0; 3]; RENDU * RENDU],
        n: vec![[0.0; 2]; RENDU * RENDU],
    };
    for j in 0..VUES {
        for i in 0..VUES {
            let d = direction_vue(i, j);
            let droite = if d[0].hypot(d[2]) > 1e-4 {
                unit([d[2], 0.0, -d[0]])
            } else {
                [1.0, 0.0, 0.0]
            };
            let haut = cross(d, droite);
            vue.z.fill(f32::MIN);
            vue.tracer(&p.bois, &ecorce, d, droite, haut);
            vue.tracer(&p.feuillage, &feuilles, d, droite, haut);
            for y in 0..VUE_PX {
                for x in 0..VUE_PX {
                    let (mut c, mut n, mut m) = ([0u32; 3], [0.0f32; 2], 0u32);
                    for k in [0, 1, RENDU, RENDU + 1] {
                        let s = 2 * y * RENDU + 2 * x + k;
                        if vue.z[s] > f32::MIN {
                            for a in 0..3 {
                                c[a] += u32::from(vue.c[s][a]);
                            }
                            n[0] += vue.n[s][0];
                            n[1] += vue.n[s][1];
                            m += 1;
                        }
                    }
                    if m == 0 {
                        continue;
                    }
                    let o = ((j * VUE_PX + y) * cote + i * VUE_PX + x) * 4;
                    for a in 0..3 {
                        couleur[o + a] = (c[a] / m) as u8;
                    }
                    couleur[o + 3] = (m * 255 / 4) as u8;
                    let code = |v: f32| ((v / m as f32 * 0.5 + 0.5) * 255.0).round() as u8;
                    normale[o] = code(n[0]);
                    normale[o + 2] = code(n[1]);
                    normale[o + 3] = 255;
                }
            }
        }
    }
    (couleur, normale)
}

/// Atlas des vues de tous les arbres : couleur (RGBA, alpha = couverture) et normales (R = x, B = z).
/// La case de l'arbre `(essence, variante)` est la numéro `essence + ESSENCES × variante`.
pub fn atlas_vues(feuilles: &Image) -> (Image, Image) {
    let petites = reduite_quart(feuilles);
    let ecorces: Vec<Image> = (0..ECORCES).map(|k| ecorce(k).0).collect();
    let cases = en_parallele(ESSENCES * VARIANTES, |k| {
        photographier(k % ESSENCES, k / ESSENCES, &petites, &ecorces)
    });
    let cote = VUES * VUE_PX;
    let (l, h) = (cote * COLONNES, cote * RANGEES);
    let mut couleur = vec![0u8; l * h * 4];
    let mut normale = vec![128u8; l * h * 4];
    for (k, (c, n)) in cases.iter().enumerate() {
        let (x0, y0) = ((k % COLONNES) * cote, (k / COLONNES) * cote);
        for j in 0..cote {
            let d = ((y0 + j) * l + x0) * 4;
            let s = j * cote * 4;
            couleur[d..d + cote * 4].copy_from_slice(&c[s..s + cote * 4]);
            normale[d..d + cote * 4].copy_from_slice(&n[s..s + cote * 4]);
        }
    }
    let image = |px| Image {
        largeur: l,
        hauteur: h,
        px,
    };
    (image(couleur), image(normale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_hiver_denude_les_feuillus_et_laisse_les_resineux() {
        let part =
            |px: &[[u8; 4]]| px.iter().filter(|p| p[3] > 128).count() as f32 / px.len() as f32;
        let (ete, hiver) = (case_feuillage(2, 7), case_feuillage(2, 1));
        assert!(
            part(&hiver) < 0.5 * part(&ete),
            "{} {}",
            part(&hiver),
            part(&ete)
        );
        assert_eq!(case_feuillage(EPICEA, 1), case_feuillage(EPICEA, 7));
        // En octobre l'érable vire au roux : plus de rouge que de vert.
        let roux = case_feuillage(3, 10);
        let (r, v) = roux
            .iter()
            .filter(|p| p[3] > 128)
            .fold((0u64, 0u64), |(r, v), p| {
                (r + u64::from(p[0]), v + u64::from(p[1]))
            });
        assert!(r > v, "{r} {v}");
    }

    #[test]
    fn l_hiver_on_voit_a_travers_la_couronne_d_un_chene() {
        // Part bouchée du cœur de la couronne, vue de côté, sur les photos qui servent au loin.
        let (vues, _) = atlas_vues(&atlas_feuillage_du_mois(1));
        let (mut opaques, mut total) = (0u32, 0u32);
        for i in 0..VUES {
            for y in VUE_PX / 8..5 * VUE_PX / 8 {
                for x in VUE_PX / 4..3 * VUE_PX / 4 {
                    let k = (((VUES - 1) * VUE_PX + y) * vues.largeur + i * VUE_PX + x) * 4;
                    opaques += u32::from(vues.px[k + 3] > 107);
                    total += 1;
                }
            }
        }
        let part = f64::from(opaques) / f64::from(total);
        assert!((0.15..0.36).contains(&part), "{part}");
    }

    #[test]
    fn les_arbres_de_pres_restent_legers_et_dans_leur_boite() {
        for e in 0..ESSENCES {
            for v in 0..VARIANTES {
                let p = plante(e, v, false);
                let t = p.feuillage.triangles() + p.bois.triangles();
                assert!(
                    (200..=950).contains(&t),
                    "essence {e} variante {v} : {t} triangles"
                );
                assert_eq!(p.bois.triangles() == 0, e == BUISSON);
                for q in p.feuillage.positions.iter().chain(&p.bois.positions) {
                    // Cadre des vues : une largeur de `RAYON` de part et d'autre, du sol à la cime.
                    assert!(
                        q[0].hypot(q[2]) < RAYON + 0.04 && q[1] > -0.02 && q[1] < 1.1,
                        "essence {e} variante {v} : {q:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn les_resineux_gardent_leurs_aiguilles_et_le_chene_perd_ses_feuilles() {
        assert!(est_nue(0, 1) && !est_nue(0, 6));
        assert!([EPICEA, PIN, SAPIN].iter().all(|&e| !est_nue(e, 1)));
    }

    #[test]
    fn l_hiver_de_pres_les_feuillus_montrent_leur_ramure() {
        for e in 0..ESSENCES {
            for v in 0..VARIANTES {
                let (ete, hiver) = (plante_du_mois(e, v, 7), plante_du_mois(e, v, 1));
                assert_eq!(ete, plante(e, v, false));
                if matches!(e, EPICEA | PIN | SAPIN) {
                    assert_eq!(ete, hiver);
                    continue;
                }
                assert_eq!(hiver.feuillage.triangles(), 0);
                let t = hiver.bois.triangles();
                assert!(
                    (1_000..=2_500).contains(&t),
                    "essence {e} variante {v} : {t}"
                );
                for q in &hiver.bois.positions {
                    assert!(
                        q[0].hypot(q[2]) < RAYON + 0.05 && q[1] > -0.02 && q[1] < 1.1,
                        "essence {e} variante {v} : {q:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn les_variantes_different_et_sont_reproductibles() {
        assert_eq!(plante(0, 0, false), plante(0, 0, false));
        assert_ne!(plante(0, 0, false), plante(0, 1, false));
        assert_ne!(plante(4, 1, false), plante(4, 2, false));
    }

    #[test]
    fn les_ecorces_ont_un_relief_qui_pointe_vers_l_exterieur() {
        for k in 0..ECORCES {
            let (c, n) = ecorce(k);
            assert_eq!(c.px.len(), ECORCE_PX * ECORCE_PX * 4);
            assert!(n.px.chunks(4).all(|p| p[2] > 127), "écorce {k}");
            assert!(
                n.px.chunks(4).any(|p| p[0].abs_diff(128) > 20),
                "écorce {k} plate"
            );
        }
    }

    #[test]
    fn le_feuillage_laisse_des_trous() {
        for e in [0, 4, 5] {
            let c = case_feuillage(e, 7);
            let part = c.iter().filter(|p| p[3] > 127).count() as f32 / c.len() as f32;
            assert!((0.08..0.75).contains(&part), "essence {e} : {part}");
        }
    }

    #[test]
    fn une_vue_de_face_montre_l_arbre_debout() {
        let feuilles = atlas_feuillage();
        let petites = reduite_quart(&feuilles);
        let ecorces: Vec<Image> = (0..ECORCES).map(|k| ecorce(k).0).collect();
        let (c, n) = photographier(0, 0, &petites, &ecorces);
        let cote = VUES * VUE_PX;
        // La vue (7, 0) regarde de côté (direction horizontale) : du ciel en haut, du tronc au milieu en bas.
        let d = direction_vue(7, 0);
        assert!(d[1].abs() < 1e-5, "{d:?}");
        let alpha = |x: usize, y: usize| c[(y * cote + 7 * VUE_PX + x) * 4 + 3];
        assert_eq!(alpha(4, 4), 0, "coin du ciel");
        // Le pied de l'arbre : y = 0 se projette à 0,5 + 0,5 / (2 × RAYON) du haut.
        let pied = ((0.5 + 0.5 / (2.0 * RAYON)) * VUE_PX as f32) as usize;
        assert!(
            (pied - 6..pied).any(|y| alpha(VUE_PX / 2, y) > 0),
            "tronc absent"
        );
        assert!(n.iter().skip(2).step_by(4).any(|&v| v != 128));
    }
}
