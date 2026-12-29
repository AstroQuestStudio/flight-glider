//! Ombres cuites dans la texture du sol, pour un soleil fixe : bâtiments (prismes verticaux) et arbres (couronne
//! ellipsoïdale), projetés sur un sol **plat** le long de la direction du soleil.
//!
//! Le module ne dépend d'aucun moteur de rendu : il produit un masque d'octets (255 = plein soleil, [`SHADOW_LEVEL`] =
//! ombre franche) que le client multiplie ensuite dans la texture (voir [`apply_to_rgba`]). Voir
//! `docs/recherche/18-ombres-cuites.md` pour la méthode et les approximations.
//!
//! # Convention de texels
//! Identique à `fg-rendu::ortho::chunk_texture` : un carré de côté `size` de coin sud-ouest `(x0, y0)` est
//! échantillonné en `n × n` texels **calés sur les bords**, texel `(r, c)` ↔ `x = x0 + size·c/(n−1)`,
//! `y = y0 + size·(1 − r/(n−1))`, ligne 0 au nord. Deux carrés voisins de même côté et de même `n` lisent donc les mêmes
//! points le long de leur arête commune, et le masque y est **identique** (le flou lit, au-delà du bord, la géométrie
//! réelle et non un bord replié).
//!
//! # Approximations (NON VÉRIFIÉES)
//! - sol plat sous chaque objet : la pente du terrain est ignorée (une ombre sur un versant est en réalité déformée) ;
//! - toits plats, murs verticaux, hauteur constante (`Building::height`) ;
//! - arbre = ellipsoïde de révolution (couronne de rayon 0,36·h, hauteur 0,42·h, centre à 0,62·h) pour un feuillu, cône
//!   (rayon 0,22·h à 0,12·h du sol, sommet à h) pour un conifère, comme dans `fg-rendu/src/trees_view.rs`, plus un
//!   trait de tronc ; la forme réelle d'une couronne est plus irrégulière ;
//! - soleil ponctuel, ombre de forme fixe : la pénombre réelle croît avec la distance à l'objet (le soleil a un
//!   diamètre apparent d'environ 0,53°), ici elle est un flou constant de 3×3 texels.
//!
//! # Pénombre
//! La couverture est d'abord calculée en tout ou rien (centre de texel dans l'ombre), sur une grille élargie d'un texel
//! de chaque côté, puis lissée par le noyau binomial 3×3 `[1 2 1] ⊗ [1 2 1] / 16`. La valeur finale est
//! `255 − couverture·(255 − SHADOW_LEVEL)` (couverture en seizièmes). Le flou s'étale donc sur ± 1 texel autour du bord
//! de l'ombre. Tout est en arithmétique entière après le tramage : aucun hasard, résultat identique à chaque appel.

use crate::bati::Building;
use crate::vegetation::Tree;

/// Valeur du masque en ombre franche (255 = plein soleil). Choix visuel, sans source.
pub const SHADOW_LEVEL: u8 = 120;

/// Composante verticale minimale (sur un vecteur unitaire) acceptée pour le soleil : en dessous (environ 1,1° d'élévation),
/// le soleil est rasant ou sous l'horizon, les ombres sont infiniment longues et le masque reste entièrement éclairé.
pub const MIN_SUN_Z: f64 = 0.02;

/// Rayon horizontal de la couronne d'un feuillu, en fraction de la hauteur (`trees_view.rs`).
const CROWN_RADIUS: f64 = 0.36;
/// Demi-hauteur de la couronne d'un feuillu, en fraction de la hauteur (`trees_view.rs`).
const CROWN_HALF_HEIGHT: f64 = 0.42;
/// Altitude du centre de la couronne d'un feuillu, en fraction de la hauteur (`trees_view.rs`).
const CROWN_CENTER: f64 = 0.62;
/// Rayon de la base d'un conifère (`trees_view.rs`).
const CONE_RADIUS: f64 = 0.22;
/// Altitude de la base d'un conifère (`trees_view.rs`).
const CONE_BASE: f64 = 0.12;
/// Demi-largeur du tronc, en fraction de la hauteur (NON VÉRIFIÉ), avec un plancher de [`TRUNK_MIN_HALF`].
const TRUNK_HALF: f64 = 0.015;
/// Demi-largeur minimale du tronc (m). NON VÉRIFIÉ.
const TRUNK_MIN_HALF: f64 = 0.1;
/// Hauteur du tronc d'un feuillu, en fraction de la hauteur : le bas de la couronne (0,62 − 0,42).
const TRUNK_TOP_DECIDUOUS: f64 = CROWN_CENTER - CROWN_HALF_HEIGHT;

/// Direction du soleil : vecteur **unitaire vers le soleil**, repère local (x est, y nord, z haut).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    pub dir: [f64; 3],
}

impl Sun {
    /// Soleil de direction `dir` (normalisée). `None` si `dir` n'est pas fini, est nul, ou si le soleil est sous
    /// l'horizon ou rasant (composante verticale du vecteur unitaire ≤ [`MIN_SUN_Z`]).
    pub fn new(dir: [f64; 3]) -> Option<Sun> {
        let norm = dir.iter().map(|v| v * v).sum::<f64>().sqrt();
        if !(norm.is_finite() && norm > 0.0) {
            return None;
        }
        let u = [dir[0] / norm, dir[1] / norm, dir[2] / norm];
        (u[2] > MIN_SUN_Z).then_some(Sun { dir: u })
    }

    /// Soleil d'azimut `azimuth_deg` (depuis le nord, vers l'est : 0 = nord, 90 = est, 180 = sud) et d'élévation
    /// `elevation_deg` au-dessus de l'horizon. `None` si les angles ne sont pas finis ou si le soleil est rasant.
    pub fn from_azimuth_elevation(azimuth_deg: f64, elevation_deg: f64) -> Option<Sun> {
        let (az, el) = (azimuth_deg.to_radians(), elevation_deg.to_radians());
        Sun::new([el.cos() * az.sin(), el.cos() * az.cos(), el.sin()])
    }

    /// Pente `(sx/sz, sy/sz)` : un point à la hauteur `z` projette son ombre en `(x, y) − z·pente`. Ne dépend pas de la
    /// norme de `dir`. `None` si le soleil est invalide, rasant ou sous l'horizon.
    fn slope(&self) -> Option<[f64; 2]> {
        let [sx, sy, sz] = self.dir;
        let norm = (sx * sx + sy * sy + sz * sz).sqrt();
        if !(norm.is_finite() && norm > 0.0 && sz / norm > MIN_SUN_Z) {
            return None;
        }
        let p = [sx / sz, sy / sz];
        (p[0].is_finite() && p[1].is_finite()).then_some(p)
    }
}

/// Un objet qui projette une ombre.
#[derive(Clone, Copy, Debug)]
pub enum Occluder<'a> {
    /// Prisme vertical : anneau d'emprise (repère local, dans un sens ou dans l'autre, concave admis) et hauteur du toit.
    Building {
        footprint: &'a [[f64; 2]],
        height_m: f64,
    },
    /// Arbre : pied `(x, y)`, hauteur, type (0 = feuillu, 1 = conifère ; toute autre valeur = feuillu).
    Tree {
        x: f64,
        y: f64,
        height_m: f64,
        kind: u8,
    },
}

impl<'a> Occluder<'a> {
    /// Occulteur d'un bâtiment du chargeur (`Building::height`, sol ignoré).
    pub fn from_building(b: &'a Building) -> Self {
        Occluder::Building {
            footprint: &b.footprint,
            height_m: b.height,
        }
    }

    /// Occulteur d'un arbre du semis.
    pub fn from_tree(t: &Tree) -> Self {
        Occluder::Tree {
            x: t.x,
            y: t.y,
            height_m: t.height_m,
            kind: t.kind,
        }
    }
}

/// Longueur maximale (m) de l'ombre d'un objet de hauteur `height_m` sur sol plat : `h·√(1 − sz²)/sz`, c'est la
/// distance horizontale entre le pied et l'ombre du sommet. Vaut 0 si la hauteur n'est pas strictement positive et
/// finie, ou si le soleil est invalide ou rasant.
///
/// Pour choisir les occulteurs d'un carré, l'appelant ajoute à cette longueur la demi-étendue de l'objet (bâtiment :
/// distance maximale de l'emprise à son point de rangement ; arbre : 0,36·h). [`occluder_shadow_bbox`] fait ce calcul.
pub fn shadow_reach(height_m: f64, sun: &Sun) -> f64 {
    match sun.slope() {
        Some(p) if height_m.is_finite() && height_m > 0.0 => height_m * p[0].hypot(p[1]),
        _ => 0.0,
    }
}

/// Boîte `[x_min, y_min, x_max, y_max]` (repère local) qui contient l'ombre projetée de l'occulteur (et son pied).
/// Conservatrice pour un arbre. `None` si l'occulteur est invalide (non fini, hauteur ≤ 0, anneau de moins de
/// 3 points) ou si le soleil est invalide : il ne projette alors aucune ombre. L'appelant peut s'en servir pour ne
/// passer à [`shadow_mask`] que les occulteurs dont la boîte touche le carré.
pub fn occluder_shadow_bbox(o: &Occluder, sun: &Sun) -> Option<[f64; 4]> {
    let p = sun.slope()?;
    match *o {
        Occluder::Building {
            footprint,
            height_m,
        } => {
            if !valid_ring(footprint) || !(height_m.is_finite() && height_m > 0.0) {
                return None;
            }
            let d = [-height_m * p[0], -height_m * p[1]];
            let mut b = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for q in footprint {
                for s in [[0.0, 0.0], d] {
                    b[0] = b[0].min(q[0] + s[0]);
                    b[1] = b[1].min(q[1] + s[1]);
                    b[2] = b[2].max(q[0] + s[0]);
                    b[3] = b[3].max(q[1] + s[1]);
                }
            }
            b.iter().all(|v| v.is_finite()).then_some(b)
        }
        Occluder::Tree {
            x, y, height_m: h, ..
        } => {
            if !(x.is_finite() && y.is_finite() && h.is_finite() && h > 0.0) {
                return None;
            }
            let (tx, ty) = (x - h * p[0], y - h * p[1]);
            let m = CROWN_RADIUS * h;
            let b = [x.min(tx) - m, y.min(ty) - m, x.max(tx) + m, y.max(ty) + m];
            b.iter().all(|v| v.is_finite()).then_some(b)
        }
    }
}

fn valid_ring(ring: &[[f64; 2]]) -> bool {
    ring.len() >= 3 && ring.iter().all(|q| q[0].is_finite() && q[1].is_finite())
}

/// Grille de couverture (0 ou 1) élargie d'un texel de chaque côté : indices de ligne et de colonne de −1 à `n`.
struct Grid {
    n: usize,
    w: usize,
    cov: Vec<u8>,
    xs: Vec<f64>,
    any: bool,
}

impl Grid {
    fn new(n: usize) -> Self {
        let w = n + 2;
        Grid {
            n,
            w,
            cov: vec![0; w * w],
            xs: Vec::new(),
            any: false,
        }
    }

    /// Marque les colonnes `c0..=c1` de la ligne `r` (bornées à la grille élargie).
    fn mark(&mut self, r: i64, c0: i64, c1: i64) {
        let n = self.n as i64;
        let (c0, c1) = (c0.max(-1), c1.min(n));
        if r < -1 || r > n || c0 > c1 {
            return;
        }
        let base = (r + 1) as usize * self.w + 1;
        let (a, b) = ((base as i64 + c0) as usize, (base as i64 + c1) as usize);
        self.cov[a..=b].fill(1);
        self.any = true;
    }

    /// Remplit un polygone en coordonnées de texel `(colonne, ligne)` : règle pair-impair, un texel est dedans si son
    /// centre (entier, entier) l'est. Arête haute exclue (`v0 ≤ r < v1`) et bord droit exclu : deux polygones
    /// jointifs ne se chevauchent pas, et le résultat ne dépend pas du sens de l'anneau.
    fn fill_polygon(&mut self, pts: &[[f64; 2]]) {
        if pts.len() < 3 || pts.iter().any(|q| !(q[0].is_finite() && q[1].is_finite())) {
            return;
        }
        let nf = self.n as f64;
        let vmin = pts.iter().map(|q| q[1]).fold(f64::INFINITY, f64::min);
        let vmax = pts.iter().map(|q| q[1]).fold(f64::NEG_INFINITY, f64::max);
        let (lo, hi) = (vmin.ceil().max(-1.0), vmax.floor().min(nf));
        if lo > hi {
            return;
        }
        let mut xs = std::mem::take(&mut self.xs);
        for r in lo as i64..=hi as i64 {
            let rf = r as f64;
            xs.clear();
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if (a[1] <= rf && rf < b[1]) || (b[1] <= rf && rf < a[1]) {
                    xs.push(a[0] + (rf - a[1]) * (b[0] - a[0]) / (b[1] - a[1]));
                }
            }
            xs.sort_unstable_by(f64::total_cmp);
            for pair in xs.as_chunks::<2>().0 {
                let c0 = pair[0].clamp(-2.0, nf + 2.0).ceil();
                let c1 = pair[1].clamp(-2.0, nf + 2.0).ceil() - 1.0;
                if c0 <= c1 {
                    self.mark(r, c0 as i64, c1 as i64);
                }
            }
        }
        self.xs = xs;
    }

    /// Remplit l'ellipse `Quu·du² + 2·Quv·du·dv + Qvv·dv² ≤ radius²` centrée en `centre` (coordonnées de texel),
    /// avec `q = [Quu, Quv, Qvv]` définie positive.
    fn fill_ellipse(&mut self, centre: [f64; 2], q: [f64; 3], radius: f64) {
        let [quu, quv, qvv] = q;
        let det = quu * qvv - quv * quv;
        let ok = centre.iter().all(|v| v.is_finite()) && radius.is_finite() && radius > 0.0;
        if !(ok && quu > 0.0 && det > 0.0) {
            return;
        }
        let nf = self.n as f64;
        let dv_max = radius * (quu / det).sqrt();
        let (lo, hi) = (
            (centre[1] - dv_max).ceil().max(-1.0),
            (centre[1] + dv_max).floor().min(nf),
        );
        if lo > hi || !(lo.is_finite() && hi.is_finite()) {
            return;
        }
        for r in lo as i64..=hi as i64 {
            let dv = r as f64 - centre[1];
            let disc = quu * radius * radius - det * dv * dv;
            if disc < 0.0 {
                continue;
            }
            let s = disc.sqrt();
            let a = centre[0] + (-quv * dv - s) / quu;
            let b = centre[0] + (-quv * dv + s) / quu;
            let c0 = a.clamp(-2.0, nf + 2.0).ceil();
            let c1 = b.clamp(-2.0, nf + 2.0).floor();
            if c0 <= c1 {
                self.mark(r, c0 as i64, c1 as i64);
            }
        }
    }

    /// Lisse par le noyau binomial 3×3 et convertit en niveaux de masque (`n × n`, sans la marge).
    fn into_mask(self) -> Vec<u8> {
        let (n, w) = (self.n, self.w);
        let span = 255 - SHADOW_LEVEL as u32;
        let lut: Vec<u8> = (0..=16u32)
            .map(|k| (255 - (k * span + 8) / 16) as u8)
            .collect();
        if !self.any {
            return vec![255; n * n];
        }
        // Passe horizontale sur toutes les lignes de la grille élargie, colonnes 0..n du masque.
        let mut hbuf = vec![0u8; w * n];
        for r in 0..w {
            let row = &self.cov[r * w..(r + 1) * w];
            for c in 0..n {
                hbuf[r * n + c] = row[c] + 2 * row[c + 1] + row[c + 2];
            }
        }
        let mut out = vec![0u8; n * n];
        for r in 0..n {
            for c in 0..n {
                let s = hbuf[r * n + c] as usize
                    + 2 * hbuf[(r + 1) * n + c] as usize
                    + hbuf[(r + 2) * n + c] as usize;
                out[r * n + c] = lut[s];
            }
        }
        out
    }
}

/// Repère du carré : passage du repère local aux coordonnées de texel `(colonne, ligne)`.
struct Frame {
    x0: f64,
    y_top: f64,
    k: f64,
}

impl Frame {
    fn to_texel(&self, x: f64, y: f64) -> [f64; 2] {
        [(x - self.x0) * self.k, (self.y_top - y) * self.k]
    }
}

/// Masque d'ombre `n × n` (octets, ligne 0 au nord) du carré de côté `size` et de coin sud-ouest `(x0, y0)`.
/// 255 = plein soleil, [`SHADOW_LEVEL`] = ombre franche, valeurs intermédiaires = pénombre (flou 3×3, voir le module).
///
/// `occluders` peut contenir des objets hors du carré : seuls ceux dont l'ombre y tombe comptent, les autres sont
/// écartés à bas coût. Les ombres se recouvrent en union (jamais plus sombre que [`SHADOW_LEVEL`]).
///
/// Sol plat supposé sous chaque objet (NON VÉRIFIÉ pour un relief réel). Aucune panique : soleil invalide ou rasant,
/// `n < 2`, `size ≤ 0`, `x0`/`y0`/`size` non finis → masque entièrement éclairé (vide si `n × n` déborde). Un occulteur
/// invalide (non fini, hauteur ≤ 0, anneau de moins de 3 points) est ignoré.
pub fn shadow_mask(
    x0: f64,
    y0: f64,
    size: f64,
    n: usize,
    sun: &Sun,
    occluders: &[Occluder],
) -> Vec<u8> {
    let Some(total) = n.checked_mul(n) else {
        return Vec::new();
    };
    let lit = || vec![255u8; total];
    let valid_square = x0.is_finite() && y0.is_finite() && size.is_finite() && size > 0.0 && n >= 2;
    let Some(p) = sun.slope() else {
        return lit();
    };
    if !valid_square || n.checked_add(2).and_then(|m| m.checked_mul(m)).is_none() {
        return lit();
    }
    let frame = Frame {
        x0,
        y_top: y0 + size,
        k: (n - 1) as f64 / size,
    };
    if !(frame.k.is_finite() && frame.y_top.is_finite()) {
        return lit();
    }
    // Zone couverte par la grille élargie (un texel de marge).
    let step = size / (n - 1) as f64;
    let zone = [x0 - step, y0 - step, x0 + size + step, y0 + size + step];
    let mut grid = Grid::new(n);
    let mut poly: Vec<[f64; 2]> = Vec::new();
    for o in occluders {
        let Some(b) = occluder_shadow_bbox(o, sun) else {
            continue;
        };
        if b[2] < zone[0] || b[0] > zone[2] || b[3] < zone[1] || b[1] > zone[3] {
            continue;
        }
        match *o {
            Occluder::Building {
                footprint,
                height_m,
            } => rasterize_building(&mut grid, &frame, p, footprint, height_m, &mut poly),
            Occluder::Tree {
                x,
                y,
                height_m,
                kind,
            } => rasterize_tree(&mut grid, &frame, p, [x, y], height_m, kind),
        }
    }
    grid.into_mask()
}

/// Ombre d'un prisme : emprise ∪ emprise décalée de `d` ∪ parallélogramme balayé par chaque arête (exact : le
/// balayage d'un polygone par un segment est l'union de ces pièces).
fn rasterize_building(
    grid: &mut Grid,
    frame: &Frame,
    p: [f64; 2],
    footprint: &[[f64; 2]],
    height_m: f64,
    poly: &mut Vec<[f64; 2]>,
) {
    // Décalage de l'ombre du toit en coordonnées de texel : monde (−h·px, −h·py), ligne vers le bas = sud.
    let d = [-height_m * p[0] * frame.k, height_m * p[1] * frame.k];
    if !(d[0].is_finite() && d[1].is_finite()) {
        return;
    }
    poly.clear();
    poly.extend(footprint.iter().map(|q| frame.to_texel(q[0], q[1])));
    grid.fill_polygon(poly);
    let shifted: Vec<[f64; 2]> = poly.iter().map(|q| [q[0] + d[0], q[1] + d[1]]).collect();
    grid.fill_polygon(&shifted);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let quad = [a, b, [b[0] + d[0], b[1] + d[1]], [a[0] + d[0], a[1] + d[1]]];
        grid.fill_polygon(&quad);
    }
}

/// Ombre d'un arbre : couronne (ellipse d'un ellipsoïde, ou cône) plus tronc.
fn rasterize_tree(grid: &mut Grid, frame: &Frame, p: [f64; 2], foot: [f64; 2], h: f64, kind: u8) {
    // Direction de la pente en coordonnées de texel (l'axe des lignes pointe vers le sud) : le point à la hauteur z a
    // son ombre en foot_texel − z·k·pt.
    let pt = [p[0], -p[1]];
    let f = frame.to_texel(foot[0], foot[1]);
    let at = |z: f64| [f[0] - z * frame.k * pt[0], f[1] - z * frame.k * pt[1]];
    let pn2 = pt[0] * pt[0] + pt[1] * pt[1];
    if kind == 1 {
        // Cône : disque de la base ∪ triangle (sommet, deux tangentes). La projection d'un cercle horizontal est un
        // cercle de même rayon.
        let r = CONE_RADIUS * h * frame.k;
        let cb = at(CONE_BASE * h);
        let apex = at(h);
        grid.fill_ellipse(cb, [1.0, 0.0, 1.0], r);
        let (ux, uy) = (apex[0] - cb[0], apex[1] - cb[1]);
        let dist = ux.hypot(uy);
        if dist.is_finite() && dist > r {
            let (ux, uy) = (ux / dist, uy / dist);
            let theta = (r / dist).acos();
            let (c, s) = (theta.cos(), theta.sin());
            let t1 = [cb[0] + r * (ux * c - uy * s), cb[1] + r * (ux * s + uy * c)];
            let t2 = [
                cb[0] + r * (ux * c + uy * s),
                cb[1] + r * (-ux * s + uy * c),
            ];
            grid.fill_polygon(&[apex, t1, t2]);
        }
        rasterize_trunk(grid, frame, f, at(CONE_BASE * h), h);
    } else {
        // Projection d'un ellipsoïde (demi-axes a horizontal, b vertical) le long de la direction du soleil : ellipse
        // dont la forme quadratique est Q = I − pt·ptᵀ/A avec A = |pt|² + a²/b², et de « rayon » a.
        let a = CROWN_RADIUS * h;
        let ratio = (CROWN_RADIUS / CROWN_HALF_HEIGHT).powi(2);
        let big_a = pn2 + ratio;
        let q = [
            1.0 - pt[0] * pt[0] / big_a,
            -pt[0] * pt[1] / big_a,
            1.0 - pt[1] * pt[1] / big_a,
        ];
        grid.fill_ellipse(at(CROWN_CENTER * h), q, a * frame.k);
        rasterize_trunk(grid, frame, f, at(TRUNK_TOP_DECIDUOUS * h), h);
    }
}

/// Trait de tronc : rectangle du pied à l'ombre du haut du tronc, prolongé de sa demi-largeur aux deux bouts.
fn rasterize_trunk(grid: &mut Grid, frame: &Frame, foot: [f64; 2], top: [f64; 2], h: f64) {
    let half = (TRUNK_HALF * h).max(TRUNK_MIN_HALF) * frame.k;
    let (dx, dy) = (top[0] - foot[0], top[1] - foot[1]);
    let len = dx.hypot(dy);
    let (ux, uy) = if len > 1e-9 {
        (dx / len, dy / len)
    } else {
        (1.0, 0.0)
    };
    let (nx, ny) = (-uy * half, ux * half);
    let a = [foot[0] - ux * half, foot[1] - uy * half];
    let b = [top[0] + ux * half, top[1] + uy * half];
    grid.fill_polygon(&[
        [a[0] + nx, a[1] + ny],
        [b[0] + nx, b[1] + ny],
        [b[0] - nx, b[1] - ny],
        [a[0] - nx, a[1] - ny],
    ]);
}

/// Multiplie les canaux RGB de chaque texel de `rgba` (4 octets par texel, alpha inchangé) par `mask/255` (arrondi au
/// plus proche : 255 laisse la couleur inchangée). Ne traite que `min(rgba.len()/4, mask.len())` texels : appliquée à
/// une texture avec sa chaîne de mipmaps, seul le niveau 0 (les `n × n` premiers texels) est modifié, à l'appelant de
/// regénérer les niveaux suivants.
pub fn apply_to_rgba(rgba: &mut [u8], mask: &[u8]) {
    for (px, &m) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(mask) {
        if m == 255 {
            continue;
        }
        for c in &mut px[..3] {
            *c = ((*c as u32 * m as u32 + 127) / 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// Carré de test : 100 m de côté, 101 texels (pas de 1 m), coin sud-ouest à l'origine.
    const N: usize = 101;
    const SIZE: f64 = 100.0;

    fn at(mask: &[u8], x: f64, y: f64) -> u8 {
        let c = x.round() as usize;
        let r = (SIZE - y).round() as usize;
        mask[r * N + c]
    }

    fn sun_sud_45() -> Sun {
        Sun::from_azimuth_elevation(180.0, 45.0).unwrap()
    }

    fn square(x: f64, y: f64, s: f64) -> Vec<[f64; 2]> {
        vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
    }

    fn mask100(sun: &Sun, occ: &[Occluder]) -> Vec<u8> {
        shadow_mask(0.0, 0.0, SIZE, N, sun, occ)
    }

    #[test]
    fn soleil_constructeurs() {
        let s = Sun::new([0.0, 0.0, 5.0]).unwrap();
        assert_eq!(s.dir, [0.0, 0.0, 1.0]);
        assert!(Sun::new([1.0, 0.0, 0.0]).is_none(), "rasant");
        assert!(Sun::new([0.0, 0.0, -1.0]).is_none(), "sous l'horizon");
        assert!(Sun::new([f64::NAN, 0.0, 1.0]).is_none());
        assert!(Sun::new([0.0, 0.0, 0.0]).is_none());
        assert!(Sun::from_azimuth_elevation(0.0, 0.5).is_none());
        let sud = sun_sud_45();
        // Le soleil du sud est au sud : y négatif.
        assert!(sud.dir[1] < -0.7 && sud.dir[0].abs() < 1e-12 && sud.dir[2] > 0.7);
        let est = Sun::from_azimuth_elevation(90.0, 45.0).unwrap();
        assert!(est.dir[0] > 0.7);
    }

    #[test]
    fn portee_de_l_ombre() {
        let s = sun_sud_45();
        assert!((shadow_reach(10.0, &s) - 10.0).abs() < 1e-9);
        let haut = Sun::from_azimuth_elevation(10.0, 90.0).unwrap();
        assert!(shadow_reach(10.0, &haut) < 1e-9);
        let bas = Sun::from_azimuth_elevation(0.0, 30.0).unwrap();
        assert!((shadow_reach(10.0, &bas) - 10.0 / 30f64.to_radians().tan()).abs() < 1e-9);
        assert_eq!(shadow_reach(-1.0, &s), 0.0);
        assert_eq!(shadow_reach(f64::NAN, &s), 0.0);
        assert_eq!(
            shadow_reach(
                10.0,
                &Sun {
                    dir: [1.0, 0.0, 0.0]
                }
            ),
            0.0
        );
    }

    #[test]
    fn batiment_de_10_m_ombre_au_nord() {
        let ring = square(40.5, 40.5, 10.0);
        let occ = [Occluder::Building {
            footprint: &ring,
            height_m: 10.0,
        }];
        let m = mask100(&sun_sud_45(), &occ);
        assert_eq!(m.len(), N * N);
        assert_eq!(at(&m, 45.0, 45.0), SHADOW_LEVEL, "dans l'empreinte");
        assert_eq!(
            at(&m, 45.0, 56.0),
            SHADOW_LEVEL,
            "5,5 m au nord de l'empreinte"
        );
        assert_eq!(at(&m, 45.0, 71.0), 255, "20,5 m au nord : éclairé");
        assert_eq!(at(&m, 45.0, 35.0), 255, "au sud : éclairé");
        assert_eq!(at(&m, 30.0, 55.0), 255, "à l'ouest : éclairé");
        assert_eq!(at(&m, 65.0, 55.0), 255, "à l'est : éclairé");
    }

    #[test]
    fn ombre_selon_l_azimut() {
        // Soleil à l'est : l'ombre tombe à l'ouest ; soleil au nord : elle tombe au sud ; ligne 0 = nord.
        let ring = square(40.5, 40.5, 10.0);
        let occ = [Occluder::Building {
            footprint: &ring,
            height_m: 10.0,
        }];
        let est = Sun::from_azimuth_elevation(90.0, 45.0).unwrap();
        let m = mask100(&est, &occ);
        assert_eq!(at(&m, 35.0, 45.0), SHADOW_LEVEL, "ombre à l'ouest");
        assert_eq!(at(&m, 56.0, 45.0), 255);
        let nord = Sun::from_azimuth_elevation(0.0, 45.0).unwrap();
        let m = mask100(&nord, &occ);
        assert_eq!(at(&m, 45.0, 35.0), SHADOW_LEVEL, "ombre au sud");
        assert_eq!(at(&m, 45.0, 56.0), 255);
        // Le texel au nord (ligne basse de l'indice) est bien à l'indice de ligne le plus petit.
        let r_sud = (SIZE - 35.0) as usize;
        assert_eq!(m[r_sud * N + 45], SHADOW_LEVEL);
    }

    #[test]
    fn penombre_douce_et_monotone() {
        let ring = square(40.5, 40.5, 10.0);
        let occ = [Occluder::Building {
            footprint: &ring,
            height_m: 10.0,
        }];
        let m = mask100(&sun_sud_45(), &occ);
        // Le long de x au travers du bord ouest de l'empreinte (y = 45) : 255 puis descente progressive jusqu'à 120.
        let ligne: Vec<u8> = (36..=46).map(|x| at(&m, x as f64, 45.0)).collect();
        assert!(ligne.windows(2).all(|w| w[0] >= w[1]), "{ligne:?}");
        assert!(
            ligne.iter().any(|&v| v > SHADOW_LEVEL && v < 255),
            "il faut une pénombre : {ligne:?}"
        );
        assert_eq!(*ligne.first().unwrap(), 255);
        assert_eq!(*ligne.last().unwrap(), SHADOW_LEVEL);
        // Jamais plus sombre que SHADOW_LEVEL, même avec des ombres qui se recouvrent.
        let r2 = square(44.5, 44.5, 10.0);
        let occ2 = [
            occ[0],
            Occluder::Building {
                footprint: &r2,
                height_m: 14.0,
            },
        ];
        let m2 = mask100(&sun_sud_45(), &occ2);
        assert!(m2.iter().all(|&v| v >= SHADOW_LEVEL));
    }

    #[test]
    fn batiment_concave_en_l() {
        let l = [
            [20.5, 20.5],
            [60.5, 20.5],
            [60.5, 40.5],
            [40.5, 40.5],
            [40.5, 60.5],
            [20.5, 60.5],
        ];
        let sun = Sun::from_azimuth_elevation(180.0, 85.0).unwrap();
        let occ = [Occluder::Building {
            footprint: &l,
            height_m: 10.0,
        }];
        let m = mask100(&sun, &occ);
        assert_eq!(at(&m, 30.0, 30.0), SHADOW_LEVEL, "coin du L");
        assert_eq!(at(&m, 30.0, 52.0), SHADOW_LEVEL, "branche nord");
        assert_eq!(at(&m, 52.0, 30.0), SHADOW_LEVEL, "branche est");
        assert_eq!(at(&m, 52.0, 52.0), 255, "dans l'angle rentrant : éclairé");
        assert_eq!(at(&m, 70.0, 70.0), 255);
    }

    #[test]
    fn anneau_dans_l_autre_sens() {
        let l = vec![
            [20.5, 20.5],
            [60.5, 20.5],
            [60.5, 40.5],
            [40.5, 40.5],
            [40.5, 60.5],
            [20.5, 60.5],
        ];
        let mut inverse = l.clone();
        inverse.reverse();
        let sun = sun_sud_45();
        for h in [3.0, 10.0, 25.0] {
            let a = mask100(
                &sun,
                &[Occluder::Building {
                    footprint: &l,
                    height_m: h,
                }],
            );
            let b = mask100(
                &sun,
                &[Occluder::Building {
                    footprint: &inverse,
                    height_m: h,
                }],
            );
            assert_eq!(a, b, "sens de l'anneau sans effet (h = {h})");
            assert!(a.iter().any(|&v| v < 255));
        }
    }

    #[test]
    fn occulteur_hors_du_carre() {
        // Bâtiment de 40 m au sud du carré : emprise y ∈ [−30,5 ; −20,5], ombre jusqu'à y = 19,5.
        let ring = square(40.5, -30.5, 10.0);
        let sun = sun_sud_45();
        let haut = Occluder::Building {
            footprint: &ring,
            height_m: 40.0,
        };
        let m = mask100(&sun, &[haut]);
        assert_eq!(at(&m, 45.0, 10.0), SHADOW_LEVEL, "l'ombre atteint le carré");
        assert_eq!(at(&m, 45.0, 30.0), 255);
        assert_eq!(at(&m, 45.0, 0.0), SHADOW_LEVEL);
        // Règle de sélection de l'appelant : distance de l'objet au carré ≤ portée.
        let dist = 20.5;
        assert!(shadow_reach(40.0, &sun) >= dist);
        assert!(shadow_reach(5.0, &sun) < dist);
        // Un bâtiment trop bas ne projette rien dans le carré.
        let bas = Occluder::Building {
            footprint: &ring,
            height_m: 5.0,
        };
        assert!(mask100(&sun, &[bas]).iter().all(|&v| v == 255));
        // La boîte d'ombre le dit aussi.
        let b = occluder_shadow_bbox(&haut, &sun).unwrap();
        assert!(b[3] >= 19.5 - 1e-9 && b[1] <= -30.5 + 1e-9);
        let b = occluder_shadow_bbox(&bas, &sun).unwrap();
        assert!(b[3] < 0.0);
    }

    /// Occulteurs de test : quadrillage pseudo-aléatoire déterministe sur [−100, 500] × [−100, 400].
    fn semis() -> (Vec<Vec<[f64; 2]>>, Vec<[f64; 4]>) {
        let mut s = 12345u64;
        let mut rnd = move || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (s >> 33) as f64 / (1u64 << 31) as f64
        };
        let mut bats = Vec::new();
        for _ in 0..60 {
            let (x, y) = (-100.0 + 600.0 * rnd(), -100.0 + 500.0 * rnd());
            let (w, d) = (5.0 + 20.0 * rnd(), 5.0 + 20.0 * rnd());
            bats.push(vec![
                [x, y],
                [x + w, y + 0.3 * d],
                [x + w, y + d],
                [x, y + d],
            ]);
        }
        let mut arbres = Vec::new();
        for _ in 0..200 {
            arbres.push([
                -100.0 + 600.0 * rnd(),
                -100.0 + 500.0 * rnd(),
                6.0 + 20.0 * rnd(),
                (rnd() * 2.0).floor(),
            ]);
        }
        (bats, arbres)
    }

    fn tous<'a>(bats: &'a [Vec<[f64; 2]>], arbres: &[[f64; 4]]) -> Vec<Occluder<'a>> {
        let mut occ: Vec<Occluder> = bats
            .iter()
            .enumerate()
            .map(|(i, r)| Occluder::Building {
                footprint: r,
                height_m: 5.0 + (i % 17) as f64,
            })
            .collect();
        occ.extend(arbres.iter().map(|t| Occluder::Tree {
            x: t[0],
            y: t[1],
            height_m: t[2],
            kind: t[3] as u8,
        }));
        occ
    }

    #[test]
    fn carres_voisins_identiques_sur_l_arete_commune() {
        let (bats, arbres) = semis();
        let occ = tous(&bats, &arbres);
        let (size, n) = (200.0, 65);
        let sun = Sun::from_azimuth_elevation(200.0, 38.0).unwrap();
        let a = shadow_mask(0.0, 0.0, size, n, &sun, &occ);
        let est = shadow_mask(size, 0.0, size, n, &sun, &occ);
        let nord = shadow_mask(0.0, size, size, n, &sun, &occ);
        // Il y a de l'ombre à comparer, pas seulement du plein soleil.
        assert!(a.iter().filter(|&&v| v < 255).count() > 200);
        assert!(est.iter().filter(|&&v| v < 255).count() > 200);
        // Arête est de A = arête ouest de l'est.
        for r in 0..n {
            assert_eq!(a[r * n + n - 1], est[r * n], "ligne {r} (arête est/ouest)");
        }
        // Arête nord de A (ligne 0) = arête sud du carré nord (dernière ligne).
        for c in 0..n {
            assert_eq!(a[c], nord[(n - 1) * n + c], "colonne {c} (arête nord/sud)");
        }
        let arete: Vec<u8> = (0..n).map(|r| a[r * n + n - 1]).collect();
        assert!(
            arete.iter().any(|&v| v < 255),
            "l'arête commune est à l'ombre par endroits"
        );
    }

    #[test]
    fn feuillu_ombre_au_nord() {
        let occ = [Occluder::Tree {
            x: 50.0,
            y: 40.0,
            height_m: 20.0,
            kind: 0,
        }];
        let m = mask100(&sun_sud_45(), &occ);
        // Centre de couronne à 12,4 m au nord du pied ; demi-axes 7,2 m (travers) et ≈ 11 m (le long de l'ombre).
        assert_eq!(
            at(&m, 50.0, 52.0),
            SHADOW_LEVEL,
            "centre de l'ombre de la couronne"
        );
        assert_eq!(at(&m, 50.0, 45.0), SHADOW_LEVEL, "tronc / bas de couronne");
        assert!(
            at(&m, 50.0, 40.0) < 255,
            "pied du tronc (trait plus étroit qu'un texel : pénombre)"
        );
        assert_eq!(at(&m, 50.0, 70.0), 255, "au-delà de l'ombre");
        assert_eq!(at(&m, 50.0, 30.0), 255, "au sud");
        assert_eq!(at(&m, 62.0, 52.0), 255, "en travers, hors de l'ellipse");
        assert_eq!(at(&m, 50.0, 62.0), SHADOW_LEVEL);
    }

    #[test]
    fn feuillu_soleil_au_zenith_ombre_ronde() {
        let sun = Sun::from_azimuth_elevation(0.0, 90.0).unwrap();
        let occ = [Occluder::Tree {
            x: 50.0,
            y: 50.0,
            height_m: 20.0,
            kind: 0,
        }];
        let m = mask100(&sun, &occ);
        // Rayon 7,2 m centré sur le pied.
        assert_eq!(at(&m, 50.0, 50.0), SHADOW_LEVEL);
        assert_eq!(at(&m, 55.0, 50.0), SHADOW_LEVEL);
        assert_eq!(at(&m, 50.0, 55.0), SHADOW_LEVEL);
        assert_eq!(at(&m, 60.0, 50.0), 255);
        assert_eq!(at(&m, 50.0, 40.0), 255);
    }

    #[test]
    fn conifere_ombre_effilee() {
        let occ = [Occluder::Tree {
            x: 50.0,
            y: 40.0,
            height_m: 20.0,
            kind: 1,
        }];
        let m = mask100(&sun_sud_45(), &occ);
        // Base : disque de 4,4 m à 2,4 m au nord du pied ; sommet à 20 m au nord.
        assert_eq!(at(&m, 50.0, 43.0), SHADOW_LEVEL, "base");
        assert_eq!(at(&m, 50.0, 52.0), SHADOW_LEVEL, "milieu du cône");
        assert!(
            at(&m, 50.0, 57.0) < 255,
            "près du sommet, le cône est plus étroit qu'un texel"
        );
        assert_eq!(at(&m, 50.0, 64.0), 255, "au-delà du sommet");
        // Effilé : à 15 m au nord du pied la largeur est bien inférieure à celle de la base.
        assert_eq!(at(&m, 54.0, 55.0), 255);
        assert_eq!(at(&m, 52.0, 43.0), SHADOW_LEVEL);
    }

    #[test]
    fn soleil_rasant_ou_invalide_tout_eclaire() {
        let ring = square(40.5, 40.5, 10.0);
        let occ = [
            Occluder::Building {
                footprint: &ring,
                height_m: 10.0,
            },
            Occluder::Tree {
                x: 20.0,
                y: 20.0,
                height_m: 15.0,
                kind: 0,
            },
        ];
        for dir in [
            [0.0, -0.9999, 0.01],
            [0.0, -1.0, 0.0],
            [0.0, -0.5, -0.8],
            [f64::NAN, 0.0, 1.0],
            [0.0, 0.0, f64::INFINITY],
            [0.0, 0.0, 0.0],
        ] {
            let m = mask100(&Sun { dir }, &occ);
            assert_eq!(m.len(), N * N);
            assert!(m.iter().all(|&v| v == 255), "dir = {dir:?}");
        }
        // Sans occulteur : tout éclairé aussi.
        assert!(mask100(&sun_sud_45(), &[]).iter().all(|&v| v == 255));
    }

    #[test]
    fn entrees_invalides_sans_panique() {
        let sun = sun_sud_45();
        let bon = square(40.5, 40.5, 10.0);
        let deux = [[0.0, 0.0], [5.0, 5.0]];
        let nan = [[0.0, 0.0], [f64::NAN, 5.0], [5.0, 0.0]];
        let inf = [[0.0, 0.0], [f64::INFINITY, 5.0], [5.0, 0.0]];
        let geant = [[0.0, 0.0], [1e308, 5.0], [5.0, 1e308]];
        let mauvais = [
            Occluder::Building {
                footprint: &deux,
                height_m: 10.0,
            },
            Occluder::Building {
                footprint: &nan,
                height_m: 10.0,
            },
            Occluder::Building {
                footprint: &inf,
                height_m: 10.0,
            },
            Occluder::Building {
                footprint: &geant,
                height_m: 10.0,
            },
            Occluder::Building {
                footprint: &bon,
                height_m: -5.0,
            },
            Occluder::Building {
                footprint: &bon,
                height_m: 0.0,
            },
            Occluder::Building {
                footprint: &bon,
                height_m: f64::NAN,
            },
            Occluder::Building {
                footprint: &bon,
                height_m: f64::INFINITY,
            },
            Occluder::Building {
                footprint: &[],
                height_m: 10.0,
            },
            Occluder::Tree {
                x: f64::NAN,
                y: 0.0,
                height_m: 10.0,
                kind: 0,
            },
            Occluder::Tree {
                x: 10.0,
                y: f64::INFINITY,
                height_m: 10.0,
                kind: 1,
            },
            Occluder::Tree {
                x: 10.0,
                y: 10.0,
                height_m: -3.0,
                kind: 0,
            },
            Occluder::Tree {
                x: 10.0,
                y: 10.0,
                height_m: f64::NAN,
                kind: 1,
            },
            Occluder::Tree {
                x: 10.0,
                y: 10.0,
                height_m: 0.0,
                kind: 0,
            },
        ];
        for o in &mauvais {
            let m = mask100(&sun, &[*o]);
            if let Occluder::Building { footprint, .. } = o
                && footprint.len() == 3
                && footprint[1][0] > 1e300
            {
                // Anneau géant mais fini : accepté, tout est possible, mais pas de panique.
                assert_eq!(m.len(), N * N);
                continue;
            }
            assert!(m.iter().all(|&v| v == 255), "{o:?}");
        }
        // Carré invalide.
        let occ = [Occluder::Building {
            footprint: &bon,
            height_m: 10.0,
        }];
        assert_eq!(shadow_mask(0.0, 0.0, 100.0, 1, &sun, &occ), vec![255]);
        assert!(shadow_mask(0.0, 0.0, 100.0, 0, &sun, &occ).is_empty());
        assert!(
            shadow_mask(0.0, 0.0, 0.0, 10, &sun, &occ)
                .iter()
                .all(|&v| v == 255)
        );
        assert!(
            shadow_mask(0.0, 0.0, -5.0, 10, &sun, &occ)
                .iter()
                .all(|&v| v == 255)
        );
        assert_eq!(
            shadow_mask(f64::NAN, 0.0, 100.0, 10, &sun, &occ),
            vec![255; 100]
        );
        assert_eq!(
            shadow_mask(0.0, f64::INFINITY, 100.0, 10, &sun, &occ),
            vec![255; 100]
        );
        assert_eq!(
            shadow_mask(0.0, 0.0, f64::NAN, 10, &sun, &occ),
            vec![255; 100]
        );
        assert_eq!(
            shadow_mask(0.0, 0.0, f64::INFINITY, 10, &sun, &occ),
            vec![255; 100]
        );
        assert!(shadow_mask(0.0, 0.0, 100.0, usize::MAX, &sun, &occ).is_empty());
        // Un mauvais occulteur parmi les bons ne gêne pas les bons.
        let m = mask100(&sun, &[mauvais[1], occ[0]]);
        assert_eq!(at(&m, 45.0, 45.0), SHADOW_LEVEL);
    }

    #[test]
    fn determinisme() {
        let (bats, arbres) = semis();
        let occ = tous(&bats, &arbres);
        let sun = Sun::from_azimuth_elevation(150.0, 30.0).unwrap();
        let a = shadow_mask(-37.5, 12.25, 300.0, 129, &sun, &occ);
        let b = shadow_mask(-37.5, 12.25, 300.0, 129, &sun, &occ);
        assert_eq!(a, b);
        assert!(a.iter().any(|&v| v < 255));
        // L'ordre des occulteurs ne change rien (union).
        let mut inverse = occ.clone();
        inverse.reverse();
        assert_eq!(a, shadow_mask(-37.5, 12.25, 300.0, 129, &sun, &inverse));
    }

    #[test]
    fn direction_non_normalisee_tolerée() {
        let ring = square(40.5, 40.5, 10.0);
        let occ = [Occluder::Building {
            footprint: &ring,
            height_m: 10.0,
        }];
        let u = sun_sud_45();
        let g = Sun {
            dir: [u.dir[0] * 7.0, u.dir[1] * 7.0, u.dir[2] * 7.0],
        };
        assert_eq!(mask100(&u, &occ), mask100(&g, &occ));
    }

    #[test]
    fn depuis_les_types_du_chargeur() {
        let b = Building {
            footprint: square(40.5, 40.5, 10.0),
            height: 10.0,
            ground: 123.0,
            fiche: Default::default(),
        };
        let t = Tree {
            x: 20.0,
            y: 20.0,
            height_m: 12.0,
            kind: 0,
        };
        let m = mask100(
            &sun_sud_45(),
            &[Occluder::from_building(&b), Occluder::from_tree(&t)],
        );
        assert_eq!(at(&m, 45.0, 56.0), SHADOW_LEVEL);
        assert!(at(&m, 20.0, 20.0) < 255);
    }

    #[test]
    fn apply_to_rgba_alpha_et_neutralite() {
        let mut px = vec![200, 100, 50, 77, 10, 20, 30, 255, 255, 255, 255, 9];
        let ref_px = px.clone();
        apply_to_rgba(&mut px, &[255, 255, 255]);
        assert_eq!(px, ref_px, "255 = inchangé");
        apply_to_rgba(&mut px, &[0, 128, 255]);
        assert_eq!(&px[0..4], &[0, 0, 0, 77], "alpha intact");
        assert_eq!(&px[4..8], &[5, 10, 15, 255]);
        assert_eq!(&px[8..12], &[255, 255, 255, 9]);
        // 120/255 sur 255 → 120.
        let mut q = vec![255, 255, 255, 255];
        apply_to_rgba(&mut q, &[SHADOW_LEVEL]);
        assert_eq!(q, vec![120, 120, 120, 255]);
    }

    #[test]
    fn apply_to_rgba_longueurs_differentes() {
        // Texture avec chaîne de mipmaps : le masque ne couvre que le niveau 0.
        let mut px = vec![100u8; 4 * 6];
        apply_to_rgba(&mut px, &[0, 0]);
        assert_eq!(&px[..8], &[0, 0, 0, 100, 0, 0, 0, 100]);
        assert!(px[8..].iter().all(|&v| v == 100));
        // Masque plus long que la texture : pas de panique.
        let mut p2 = vec![100u8; 4];
        apply_to_rgba(&mut p2, &[0, 0, 0]);
        assert_eq!(p2, vec![0, 0, 0, 100]);
        // Octets de queue (longueur non multiple de 4) laissés tels quels.
        let mut p3 = vec![100u8; 6];
        apply_to_rgba(&mut p3, &[0, 0]);
        assert_eq!(p3, vec![0, 0, 0, 100, 100, 100]);
    }

    #[test]
    fn masque_applique_a_une_texture() {
        let ring = square(40.5, 40.5, 10.0);
        let occ = [Occluder::Building {
            footprint: &ring,
            height_m: 10.0,
        }];
        let m = mask100(&sun_sud_45(), &occ);
        let mut tex = vec![200u8; N * N * 4];
        apply_to_rgba(&mut tex, &m);
        let i = ((SIZE - 45.0) as usize * N + 45) * 4;
        assert_eq!(tex[i], ((200 * SHADOW_LEVEL as u32 + 127) / 255) as u8);
        assert_eq!(tex[i + 3], 200);
        assert_eq!(tex[0], 200);
    }

    /// Mesure de coût : `cargo test -j 1 -p fg-zone shadow::tests::cout -- --ignored --nocapture`.
    #[test]
    #[ignore = "mesure de temps"]
    fn cout_2048_m_en_2048_texels() {
        let mut s = 99u64;
        let mut rnd = move || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (s >> 33) as f64 / (1u64 << 31) as f64
        };
        let size = 2048.0;
        let bats: Vec<Vec<[f64; 2]>> = (0..2_000)
            .map(|_| {
                let (x, y) = (size * rnd(), size * rnd());
                let (w, d) = (8.0 + 17.0 * rnd(), 8.0 + 17.0 * rnd());
                vec![
                    [x, y],
                    [x + w, y],
                    [x + w, y + d],
                    [x + 0.5 * w, y + d],
                    [x, y + 0.6 * d],
                ]
            })
            .collect();
        let mut occ: Vec<Occluder> = bats
            .iter()
            .map(|r| Occluder::Building {
                footprint: r,
                height_m: 6.0 + 14.0 * rnd(),
            })
            .collect();
        for _ in 0..20_000 {
            occ.push(Occluder::Tree {
                x: size * rnd(),
                y: size * rnd(),
                height_m: 8.0 + 17.0 * rnd(),
                kind: (rnd() * 2.0) as u8,
            });
        }
        for (nom, az, el) in [("soleil 45°", 180.0, 45.0), ("soleil 20°", 220.0, 20.0)] {
            let sun = Sun::from_azimuth_elevation(az, el).unwrap();
            let mut ts = Vec::new();
            let mut dernier = Vec::new();
            for _ in 0..5 {
                let t = Instant::now();
                dernier = shadow_mask(0.0, 0.0, size, 2048, &sun, &occ);
                ts.push(t.elapsed().as_secs_f64() * 1e3);
            }
            let ombre = dernier.iter().filter(|&&v| v < 255).count() as f64 / dernier.len() as f64;
            println!(
                "{nom} : 2048 x 2048 texels, 2000 bâtiments + 20000 arbres : {ts:.1?} ms (5 essais), {:.1} % du carré à l'ombre",
                100.0 * ombre
            );
            let mut tex = vec![200u8; 2048 * 2048 * 4];
            let t = Instant::now();
            apply_to_rgba(&mut tex, &dernier);
            println!(
                "apply_to_rgba (niveau 0) : {:.1} ms",
                t.elapsed().as_secs_f64() * 1e3
            );
        }
        // Un carré de 256 m en 256 texels avec ses seuls voisins (cas du client, par morceau).
        let sun = Sun::from_azimuth_elevation(180.0, 45.0).unwrap();
        let t = Instant::now();
        let m = shadow_mask(512.0, 512.0, 256.0, 256, &sun, &occ);
        println!(
            "morceau de 256 m / 256 texels, tous les occulteurs passés : {:.2} ms ({} octets)",
            t.elapsed().as_secs_f64() * 1e3,
            m.len()
        );
    }
}
