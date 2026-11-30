//! Codec 2 des tuiles FGT1 : prédiction plane + codeur par intervalles binaire adaptatif à contextes.
//!
//! Sans perte sur les hauteurs u16 quantifiées, **entiers uniquement** (aucune virgule flottante) : le décodage est
//! identique bit à bit sur toute machine.
//!
//! Principe : chaque hauteur est prédite par le plan des voisins (gauche + haut − haut-gauche, comme le codec 1) ;
//! le résidu est binarisé façon Elias-gamma (exposant en unaire, puis mantisse, puis signe) et chaque décision
//! binaire est codée avec une probabilité adaptative choisie par le **contexte** : tailles des résidus voisins
//! (gauche, haut, haut-gauche, haut-droite, deux crans plus loin) et motifs d'égalité exacte entre hauteurs voisines.
//! Ces égalités comptent : le relief réel (RGE ALTI) est en partie rééchantillonné d'une grille plus grossière, et
//! contient des lignes et colonnes répétées avec un motif périodique que les résidus seuls ne montrent pas.
//!
//! Le même code de modélisation sert au codage et au décodage (trait [`Coder`]) : impossible qu'ils divergent.

/// État d'un bit adaptatif : bits 0..16 = probabilité que le bit vaille 0 (en 16 bits, stockée xor 0x8000 pour que
/// l'état nul soit « 1/2 », ce qui permet des tables allouées à zéro sans les écrire), bits 16..24 = nombre
/// d'observations (confiance), saturé à 255.
type Bit = u32;

/// Pas d'adaptation limite : 1 / (LIMIT + 1,5).
const LIMIT: usize = 120;
/// Pas d'adaptation 2 / (2 n + 3) en virgule fixe 15 bits, pour n = 0..=LIMIT.
const RATE: [i32; LIMIT + 1] = {
    let mut t = [0; LIMIT + 1];
    let mut n = 0;
    while n <= LIMIT {
        t[n] = (2 * 32_768 / (2 * n + 3)) as i32;
        n += 1;
    }
    t
};

/// Probabilité (12 bits, bornée à [1, 4095]) que le bit vaille 0.
#[inline(always)]
fn p0(s: Bit) -> u32 {
    (((s & 0xFFFF) ^ 0x8000) >> 4).clamp(1, 4_095)
}

#[inline(always)]
fn update(s: &mut Bit, bit: u32) {
    let p = ((*s & 0xFFFF) ^ 0x8000) as i32;
    let n = (*s >> 16) as usize;
    let target = if bit == 0 { 65_535 } else { 0 };
    let p = p + (((target - p) * RATE[n.min(LIMIT)]) >> 15);
    let n = if n < 255 { n + 1 } else { n };
    *s = ((n as u32) << 16) | (p as u32 ^ 0x8000);
}

/// Interface commune au codeur et au décodeur : le même code de modélisation sert aux deux sens.
trait Coder {
    const ENC: bool;
    /// Code (ou décode) un bit dont la probabilité de valoir 0 (12 bits) est `p0`. Au décodage, `b` est ignoré.
    fn code(&mut self, p0: u32, b: u32) -> u32;
    /// Code (ou décode) `n` bits équiprobables (n ≤ 16).
    fn direct(&mut self, v: u32, n: u32) -> u32;
    /// Vrai si le décodeur a voulu lire au-delà de la charge (le codeur, jamais) : inutile de continuer.
    fn exhausted(&self) -> bool;
}

/// Bit codé avec un seul modèle.
#[inline(always)]
fn bit1<C: Coder>(c: &mut C, m: &mut Bit, b: u32) -> u32 {
    let b = c.code(p0(*m), b);
    update(m, b);
    b
}

/// Nombre d'observations « héritées » par un contexte fin à sa première utilisation.
const INHERIT_N: u32 = 3;
/// Nombre de premières décisions d'exposant qui profitent du contexte fin.
const FINE_DEPTH: usize = 4;
/// Au-delà de ce nombre d'observations, le contexte fin ne nourrit plus le modèle grossier.
const COARSE_UNTIL: u32 = 12;

/// Bit codé avec un modèle fin (beaucoup de contextes, lent à apprendre) soutenu par un modèle grossier :
/// à sa première utilisation, le contexte fin hérite de la probabilité du grossier ; ensuite il s'adapte seul.
#[inline(always)]
fn bit2<C: Coder>(c: &mut C, fine: &mut Bit, coarse: &mut Bit, b: u32) -> u32 {
    let mut nf = *fine >> 16;
    if nf == 0 {
        *fine = (INHERIT_N << 16) | (*coarse & 0xFFFF);
        nf = INHERIT_N;
    }
    let b = c.code(p0(*fine), b);
    update(fine, b);
    if nf < COARSE_UNTIL {
        update(coarse, b);
    }
    b
}

struct Encoder {
    low: u64,
    range: u32,
    cache: u8,
    cache_size: u64,
    out: Vec<u8>,
}

impl Encoder {
    fn new() -> Self {
        Self {
            low: 0,
            range: 0xFFFF_FFFF,
            cache: 0,
            cache_size: 1,
            out: Vec::new(),
        }
    }
    fn shift_low(&mut self) {
        if self.low < 0xFF00_0000 || self.low >= 0x1_0000_0000 {
            let carry = (self.low >> 32) as u8;
            let mut c = self.cache;
            loop {
                self.out.push(c.wrapping_add(carry));
                c = 0xFF;
                self.cache_size -= 1;
                if self.cache_size == 0 {
                    break;
                }
            }
            self.cache = ((self.low >> 24) & 0xFF) as u8;
        }
        self.cache_size += 1;
        self.low = (self.low & 0x00FF_FFFF) << 8;
    }
    #[inline]
    fn normalize(&mut self) {
        while self.range < (1 << 24) {
            self.range <<= 8;
            self.shift_low();
        }
    }
    /// Termine le flux. L'octet de tête, toujours nul, est supprimé.
    fn finish(mut self) -> Vec<u8> {
        for _ in 0..5 {
            self.shift_low();
        }
        self.out.remove(0);
        self.out
    }
}

impl Coder for Encoder {
    const ENC: bool = true;
    #[inline]
    fn code(&mut self, p0: u32, b: u32) -> u32 {
        let bound = (self.range >> 12) * p0;
        if b == 0 {
            self.range = bound;
        } else {
            self.low += u64::from(bound);
            self.range -= bound;
        }
        self.normalize();
        b
    }
    fn exhausted(&self) -> bool {
        false
    }
    #[inline]
    fn direct(&mut self, v: u32, n: u32) -> u32 {
        for k in (0..n).rev() {
            self.range >>= 1;
            if (v >> k) & 1 == 1 {
                self.low += u64::from(self.range);
            }
            self.normalize();
        }
        v
    }
}

struct Decoder<'a> {
    data: &'a [u8],
    pos: usize,
    code: u32,
    range: u32,
    /// Vrai si le décodeur a voulu lire au-delà de la charge.
    overrun: bool,
}

impl<'a> Decoder<'a> {
    fn new(data: &'a [u8]) -> Self {
        let mut d = Self {
            data,
            pos: 0,
            code: 0,
            range: 0xFFFF_FFFF,
            overrun: false,
        };
        for _ in 0..4 {
            d.code = (d.code << 8) | d.next_byte();
        }
        d
    }
    #[inline]
    fn next_byte(&mut self) -> u32 {
        match self.data.get(self.pos) {
            Some(&b) => {
                self.pos += 1;
                u32::from(b)
            }
            None => {
                self.overrun = true;
                0
            }
        }
    }
    #[inline]
    fn normalize(&mut self) {
        while self.range < (1 << 24) {
            self.range <<= 8;
            self.code = (self.code << 8) | self.next_byte();
        }
    }
}

impl Coder for Decoder<'_> {
    const ENC: bool = false;
    #[inline]
    fn code(&mut self, p0: u32, _b: u32) -> u32 {
        let bound = (self.range >> 12) * p0;
        let b = if self.code < bound {
            self.range = bound;
            0
        } else {
            self.code -= bound;
            self.range -= bound;
            1
        };
        self.normalize();
        b
    }
    fn exhausted(&self) -> bool {
        self.overrun
    }
    #[inline]
    fn direct(&mut self, _v: u32, n: u32) -> u32 {
        let mut v = 0;
        for _ in 0..n {
            self.range >>= 1;
            let b = if self.code >= self.range {
                self.code -= self.range;
                1
            } else {
                0
            };
            v = (v << 1) | b;
            self.normalize();
        }
        v
    }
}

/// Classes d'énergie du contexte grossier : somme pondérée des résidus des quatre voisins (2 gauche + 2 haut +
/// haut-gauche + haut-droite), en échelle logarithmique.
const N_ENERGY: usize = 24;
/// Motifs d'égalité du contexte grossier : le pixel gauche égale son haut, le haut égale son propre haut, etc.
const N_DUP: usize = 16;
const N_COARSE: usize = N_ENERGY * N_DUP;
/// Motifs d'égalité du contexte fin : les quatre précédents plus « le haut égale son gauche » et « le gauche égale
/// son propre gauche ».
const N_PATTERN: usize = 64;
/// Contexte fin : classe du résidu gauche (7) × classe du résidu haut (7) × classe du reste du voisinage (2)
/// × motifs. Petit exprès : un contexte plus fin dilue les statistiques et compresse moins bien.
const N_FINE: usize = 7 * 7 * 2 * N_PATTERN;
/// Décisions d'exposant : « l'exposant dépasse-t-il k ? », k = 0..16.
const N_EXP: usize = 16;
/// Contextes du signe : signes des quatre résidus voisins (3⁴), puis, en plus, sens des trois pentes locales (3³).
const N_SIGN_C: usize = 81;
const N_SIGN_F: usize = 2_187;

struct Models {
    exp_f: Vec<Bit>,
    exp_c: Vec<Bit>,
    /// Premier bit de mantisse : [exposant][classe d'énergie / 6].
    man1: [[Bit; 4]; 18],
    /// Deuxième bit de mantisse : [exposant][premier bit].
    man2: [[Bit; 2]; 18],
    sign_f: Vec<Bit>,
    sign_c: [Bit; N_SIGN_C],
}

impl Models {
    fn new() -> Self {
        Self {
            exp_f: vec![0; N_FINE * FINE_DEPTH],
            exp_c: vec![0; N_COARSE * N_EXP],
            man1: [[0; 4]; 18],
            man2: [[0; 2]; 18],
            sign_f: vec![0; N_SIGN_F],
            sign_c: [0; N_SIGN_C],
        }
    }
}

#[inline(always)]
fn bitlen(x: u32) -> u32 {
    32 - x.leading_zeros()
}

/// Classe logarithmique à deux pas par octave : 0, 1, 2, 3, 4, 5 (6..7), 6 (8..11), 7 (12..15), 8 (16..23), …
const fn log_class_slow(a: u32) -> usize {
    if a < 2 {
        return a as usize;
    }
    let l = 32 - a.leading_zeros();
    (2 * l - 2 + ((a >> (l - 2)) & 1)) as usize
}

/// Table de [`log_class`] pour les petites valeurs (le cas courant).
const LOG_CLASS: [u8; 1024] = {
    let mut t = [0u8; 1024];
    let mut a = 0;
    while a < 1024 {
        t[a] = log_class_slow(a as u32) as u8;
        a += 1;
    }
    t
};

#[inline(always)]
fn log_class(a: u32) -> usize {
    match LOG_CLASS.get(a as usize) {
        Some(&c) => usize::from(c),
        None => log_class_slow(a),
    }
}

/// Contextes d'un pixel.
struct Ctx {
    /// Énergie voisine totale (0..24), pour la mantisse.
    energy: usize,
    /// Contexte grossier de l'exposant.
    coarse: usize,
    /// Contexte fin de l'exposant.
    fine: usize,
    /// Renseignements des voisins gauche, haut, haut-gauche, haut-droite (pour le contexte du signe, calculé à la demande).
    info: [u32; 4],
    /// Hauteurs des voisins gauche, haut, haut-gauche, haut-droite.
    near: [i32; 4],
}

/// Code un résidu `r` ; renvoie le résidu (décodé au décodage).
#[inline(always)]
fn code_residual<C: Coder>(c: &mut C, m: &mut Models, cx: &Ctx, r: i32) -> i32 {
    let mag = r.unsigned_abs();
    let e_true = bitlen(mag) as usize;
    let fine = &mut m.exp_f[cx.fine * FINE_DEPTH..(cx.fine + 1) * FINE_DEPTH];
    let coarse = &mut m.exp_c[cx.coarse * N_EXP..(cx.coarse + 1) * N_EXP];
    let mut k = 0usize;
    while k < N_EXP {
        let more = if k < FINE_DEPTH {
            bit2(c, &mut fine[k], &mut coarse[k], u32::from(e_true > k))
        } else {
            bit1(c, &mut coarse[k], u32::from(e_true > k))
        };
        if more == 0 {
            break;
        }
        k += 1;
    }
    let e = k as u32;
    let mag = if e <= 1 {
        e
    } else {
        let nb = e - 1;
        let top = bit1(
            c,
            &mut m.man1[e as usize][cx.energy / 6],
            (mag >> (nb - 1)) & 1,
        );
        let mut v = 2 | top;
        if nb >= 2 {
            let second = bit1(
                c,
                &mut m.man2[e as usize][top as usize],
                (mag >> (nb - 2)) & 1,
            );
            v = (v << 1) | second;
            if nb >= 3 {
                let rest = c.direct(mag & ((1 << (nb - 2)) - 1), nb - 2);
                v = (v << (nb - 2)) | rest;
            }
        }
        v
    };
    if mag == 0 {
        return 0;
    }
    let [iw, i_n, inw, ine] = cx.info;
    let [w, n, nw, ne] = cx.near;
    let sign_c = ((sign_of(iw) * 3 + sign_of(i_n)) * 3 + sign_of(inw)) * 3 + sign_of(ine);
    let sign_f = ((sign_c * 3 + sgn3(w - nw)) * 3 + sgn3(n - nw)) * 3 + sgn3(ne - n);
    let neg = bit2(
        c,
        &mut m.sign_f[sign_f],
        &mut m.sign_c[sign_c],
        u32::from(r < 0),
    );
    if neg == 1 { -(mag as i32) } else { mag as i32 }
}

#[inline(always)]
fn sgn3(d: i32) -> usize {
    (d.signum() + 1) as usize
}

/// Marges de la grille de travail : la bordure à zéro donne les mêmes prédictions qu'un traitement spécial des bords
/// (première ligne : gauche ; première colonne : haut) sans aucun test dans la boucle.
const PAD_L: usize = 3;
const PAD_R: usize = 3;
const PAD_T: usize = 4;

/// Renseignements gardés pour chaque pixel déjà traité, en un seul mot : bits 0..16 = |résidu|, bits 16..18 = signe
/// du résidu (0 négatif, 1 nul, 2 positif), bit 18 = égal au pixel du dessus, bit 19 = égal au pixel de gauche.
const INFO_ZERO: u32 = 1 << 16;
const SAME_N: u32 = 1 << 18;
const SAME_W: u32 = 1 << 19;

#[inline(always)]
fn mag_of(info: u32) -> u32 {
    info & 0xFFFF
}

#[inline(always)]
fn sign_of(info: u32) -> usize {
    ((info >> 16) & 3) as usize
}

/// Un pixel déjà traité : hauteur et renseignements (voir plus haut).
#[derive(Clone, Copy)]
struct Cell {
    val: i32,
    info: u32,
}

/// Contextes du pixel `pos` à partir de ses voisins déjà traités (gauche, haut, haut-gauche, haut-droite et les
/// deux plus lointains à gauche et en haut).
#[inline(always)]
fn context(cells: &[Cell], pos: usize, stride: usize) -> Ctx {
    let up = pos - stride;
    let (cw, cn, cnw, cne) = (cells[pos - 1], cells[up], cells[up - 1], cells[up + 1]);
    let (iww, inn, innn) = (
        cells[pos - 2].info,
        cells[up - stride].info,
        cells[up - 2 * stride].info,
    );
    let (iw, i_n, inw, ine) = (cw.info, cn.info, cnw.info, cne.info);
    let (aw, an) = (mag_of(iw), mag_of(i_n));
    let (anw, ane) = (mag_of(inw), mag_of(ine));
    let far = anw + ane + mag_of(iww) + mag_of(inn);
    let energy = log_class(2 * aw + 2 * an + anw + ane).min(N_ENERGY - 1);
    let dup = usize::from(iw & SAME_N != 0) << 3
        | usize::from(i_n & SAME_N != 0) << 2
        | usize::from(inn & SAME_N != 0) << 1
        | usize::from(innn & SAME_N != 0);
    let pattern = dup << 2 | usize::from(i_n & SAME_W != 0) << 1 | usize::from(iw & SAME_W != 0);
    Ctx {
        energy,
        coarse: energy * N_DUP + dup,
        fine: ((log_class(aw).min(6) * 7 + log_class(an).min(6)) * 2 + log_class(far).min(11) / 6)
            * N_PATTERN
            + pattern,
        info: [iw, i_n, inw, ine],
        near: [cw.val, cn.val, cnw.val, cne.val],
    }
}

/// Parcourt la grille : prédit, code le résidu, reconstruit. Au codage, `v` contient les hauteurs ;
/// au décodage, il est rempli au fil de l'eau (renvoie `None` si un résidu sort de la plage u16).
fn run<C: Coder>(c: &mut C, v: &mut [u16], nx: usize, ny: usize) -> Option<()> {
    let mut m = Models::new();
    let stride = nx + PAD_L + PAD_R;
    let mut cells = vec![
        Cell {
            val: 0,
            info: INFO_ZERO
        };
        stride * (ny + PAD_T)
    ];
    for j in 0..ny {
        if c.exhausted() {
            return None;
        }
        let row = (j + PAD_T) * stride + PAD_L;
        for i in 0..nx {
            let pos = row + i;
            let cx = context(&cells, pos, stride);
            let [w, n, nw, _] = cx.near;
            let pred = (w + n - nw).clamp(0, 65_535);
            let r = if C::ENC {
                i32::from(v[j * nx + i]) - pred
            } else {
                0
            };
            let r = code_residual(c, &mut m, &cx, r);
            let h = pred + r;
            if !(0..=65_535).contains(&h) {
                return None;
            }
            v[j * nx + i] = h as u16;
            cells[pos] = Cell {
                val: h,
                info: r.unsigned_abs()
                    | ((r.signum() + 1) as u32) << 16
                    | if h == n { SAME_N } else { 0 }
                    | if h == w { SAME_W } else { 0 },
            };
        }
    }
    Some(())
}

/// Compresse les hauteurs quantifiées (rangées par lignes de `nx`). Sans perte : `unpack(pack(v)) == v`.
pub fn pack(v: &[u16], nx: usize) -> Vec<u8> {
    debug_assert!(nx > 0 && v.len().is_multiple_of(nx));
    let ny = v.len() / nx;
    let mut enc = Encoder::new();
    let mut work = v.to_vec();
    run(&mut enc, &mut work, nx, ny).expect("le codage ne peut pas échouer");
    enc.finish()
}

/// Décode `nx × ny` hauteurs ; `None` si la charge est tronquée, trop longue ou incohérente.
pub fn unpack(data: &[u8], nx: usize, ny: usize) -> Option<Vec<u16>> {
    let total = nx.checked_mul(ny)?;
    let mut dec = Decoder::new(data);
    let mut v = vec![0u16; total];
    run(&mut dec, &mut v, nx, ny)?;
    if dec.overrun || dec.pos != data.len() {
        return None;
    }
    Some(v)
}

// ---------------------------------------------------------------------------------------------------------------
// Codec 3 : avec perte bornée (« near-lossless », comme JPEG-LS ou SZ). Prédiction plane en boucle fermée sur les
// valeurs **reconstruites** ; le résidu est quantifié par un pas entier `q` : ĥ = clamp(prédiction + k × q), et `k`
// est codé par le même modèle à contextes que le codec 2. Le codeur choisit `k` pour que l'écart entre la cible et
// ĥ ne dépasse pas `q / 2` (unités de quantification) ; le décodeur ne fait que des additions et multiplications
// d'entiers : même résultat sur toute machine.
//
// Mesuré sur le relief réel (voir `real.rs`), les variantes suivantes ont été écartées : prédicteurs lissés ou
// moindres carrés (LMS adaptatif, plans ajustés sur 5 à 6 voisins) et interpolation hiérarchique à la SZ3 (ancrages
// puis niveaux à demi-pas, linéaire ou cubique) : de 25 à 45 % plus gros que le plan, parce que le relief
// d'IGN est rééchantillonné par plus proche voisin (cellules dupliquées de façon irrégulière) et que la
// prédiction plane conserve ces duplications exactes ; un pas de quantification plus fin que 2 × ε avec choix
// du multiple le plus petit dans la tolérance : plus gros aussi.
// ---------------------------------------------------------------------------------------------------------------

/// Choix du codeur : parmi les multiples du pas dont l'écart à la cible ne dépasse pas `tol`, le plus petit en valeur
/// absolue (le moins cher à coder) ; à défaut, le plus proche.
fn choose_k(t: f64, pred: i32, q: i64, tol: f64) -> i32 {
    let k0 = ((t - f64::from(pred)) / q as f64).round() as i64;
    let mut nearest = (f64::MAX, 0i64);
    let mut allowed = (i64::MAX, f64::MAX, 0i64);
    for k in k0 - 1..=k0 + 1 {
        let h = (i64::from(pred) + k * q).clamp(0, 65_535);
        let e = (h as f64 - t).abs();
        if (e, k.abs()) < (nearest.0, nearest.1.abs()) {
            nearest = (e, k);
        }
        if e <= tol && (k.abs(), e) < (allowed.0, allowed.1) {
            allowed = (k.abs(), e, k);
        }
    }
    (if allowed.0 == i64::MAX {
        nearest.1
    } else {
        allowed.2
    }) as i32
}

/// Parcourt la grille : prédit (plan sur les voisins reconstruits), quantifie, code `k`, reconstruit. Au codage,
/// `targets` contient les cibles ; au décodage, il est vide et `v` se remplit au fil de l'eau.
fn run_lossy<C: Coder>(
    c: &mut C,
    targets: &[f64],
    v: &mut [u16],
    nx: usize,
    ny: usize,
    (q, tol): (i64, f64),
) -> Option<()> {
    let mut m = Models::new();
    let stride = nx + PAD_L + PAD_R;
    let mut cells = vec![
        Cell {
            val: 0,
            info: INFO_ZERO
        };
        stride * (ny + PAD_T)
    ];
    for j in 0..ny {
        if c.exhausted() {
            return None;
        }
        let row = (j + PAD_T) * stride + PAD_L;
        for i in 0..nx {
            let pos = row + i;
            let cx = context(&cells, pos, stride);
            let [w, n, nw, _] = cx.near;
            let pred = (w + n - nw).clamp(0, 65_535);
            let k = if C::ENC {
                choose_k(targets[j * nx + i], pred, q, tol)
            } else {
                0
            };
            let k = code_residual(c, &mut m, &cx, k);
            let h = (i64::from(pred) + i64::from(k) * q).clamp(0, 65_535) as i32;
            v[j * nx + i] = h as u16;
            cells[pos] = Cell {
                val: h,
                info: k.unsigned_abs().min(0xFFFF)
                    | ((k.signum() + 1) as u32) << 16
                    | if h == n { SAME_N } else { 0 }
                    | if h == w { SAME_W } else { 0 },
            };
        }
    }
    Some(())
}

/// Compresse des cibles (hauteurs en unités de quantification, réelles, dans [0, 65535], rangées par lignes de `nx`)
/// avec le pas de résidu `q` (≥ 1). `tol` est l'écart maximal visé entre cible et reconstruction (unités) ; il est
/// respecté dès que `q ≤ 2 × tol`. Renvoie le flux et la reconstruction que le décodeur retrouvera exactement.
pub fn pack_lossy(targets: &[f64], nx: usize, q: u32, tol: f64) -> (Vec<u8>, Vec<u16>) {
    debug_assert!(nx > 0 && q >= 1 && targets.len().is_multiple_of(nx));
    let ny = targets.len() / nx;
    let mut enc = Encoder::new();
    let mut recon = vec![0u16; targets.len()];
    run_lossy(&mut enc, targets, &mut recon, nx, ny, (i64::from(q), tol))
        .expect("le codage ne peut pas échouer");
    (enc.finish(), recon)
}

/// Décode `nx × ny` hauteurs du codec 3 ; `None` si la charge est tronquée, trop longue ou incohérente.
pub fn unpack_lossy(data: &[u8], nx: usize, ny: usize, q: u32) -> Option<Vec<u16>> {
    if q == 0 {
        return None;
    }
    let total = nx.checked_mul(ny)?;
    let mut dec = Decoder::new(data);
    let mut v = vec![0u16; total];
    run_lossy(&mut dec, &[], &mut v, nx, ny, (i64::from(q), 0.0))?;
    if dec.overrun || dec.pos != data.len() {
        return None;
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg(x: &mut u64) -> u64 {
        *x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *x >> 33
    }

    #[test]
    fn la_table_de_classes_logarithmiques_est_exacte() {
        for a in 0..5_000u32 {
            assert_eq!(log_class(a), log_class_slow(a), "a = {a}");
        }
        assert_eq!(log_class(u32::MAX), log_class_slow(u32::MAX));
        // Deux pas par octave, croissante.
        let mut prec = 0;
        for a in 0..70_000u32 {
            let c = log_class(a);
            assert!(c >= prec && c <= prec + 1, "a = {a}");
            prec = c;
        }
    }

    #[test]
    fn les_probabilites_adaptatives_restent_dans_leurs_bornes() {
        for bit in [0, 1] {
            let mut s: Bit = 0;
            assert_eq!(p0(s), 2_048, "état initial : un demi");
            for _ in 0..100_000 {
                update(&mut s, bit);
                assert!((1..=4_095).contains(&p0(s)));
            }
            // Après beaucoup d'observations identiques, la probabilité est extrême du bon côté.
            assert!(if bit == 0 { p0(s) > 4_000 } else { p0(s) < 100 });
            assert_eq!(s >> 16, 255, "confiance saturée");
        }
    }

    /// Script de décisions à probabilité imposée (extrêmes comprises) et de valeurs directes : codé, puis décodé.
    #[test]
    fn le_codeur_par_intervalles_est_exact_y_compris_aux_probabilites_extremes() {
        let mut x = 42u64;
        // (probabilité de 0, bit, largeur directe, valeur directe)
        let mut script: Vec<(u32, u32, u32, u32)> = Vec::new();
        for k in 0..60_000 {
            let p = match k % 7 {
                0 => 1,
                1 => 4_095,
                2 => 2_048,
                _ => 1 + (lcg(&mut x) % 4_095) as u32,
            };
            let bit = u32::from(lcg(&mut x) % 4_096 >= u64::from(p));
            // Un bit sur cinq est « improbable » : exerce la propagation de retenue et les suites d'octets FF.
            let bit = if k % 5 == 0 { 1 - bit } else { bit };
            let n = (lcg(&mut x) % 17) as u32;
            let v = (lcg(&mut x) as u32) & ((1u32 << n) - 1);
            script.push((p, bit, n, v));
        }
        let mut enc = Encoder::new();
        for &(p, bit, n, v) in &script {
            assert_eq!(enc.code(p, bit), bit);
            assert_eq!(enc.direct(v, n), v);
        }
        let octets = enc.finish();
        let mut dec = Decoder::new(&octets);
        for (k, &(p, bit, n, v)) in script.iter().enumerate() {
            assert_eq!(dec.code(p, 0), bit, "bit {k}");
            assert_eq!(dec.direct(0, n), v, "valeur directe {k}");
        }
        assert!(!dec.overrun);
        assert_eq!(
            dec.pos,
            octets.len(),
            "le décodeur consomme exactement le flux"
        );
    }

    #[test]
    fn un_flux_de_bits_modelises_et_directs_fait_l_aller_retour() {
        // Séquence mixte : décisions modélisées avec un état adaptatif, valeurs directes de largeur variable.
        let mut x = 7u64;
        let vals: Vec<(u32, u32, u32)> = (0..30_000)
            .map(|k| {
                let n = (lcg(&mut x) % 17) as u32;
                let v = (lcg(&mut x) as u32) & ((1u32 << n) - 1);
                let bit = u32::from(lcg(&mut x) % 100 < if k % 3 == 0 { 3 } else { 60 });
                (n, v, bit)
            })
            .collect();
        let mut enc = Encoder::new();
        let mut modeles = [0 as Bit; 3];
        for (k, &(n, v, bit)) in vals.iter().enumerate() {
            bit1(&mut enc, &mut modeles[k % 3], bit);
            enc.direct(v, n);
        }
        let octets = enc.finish();
        let mut dec = Decoder::new(&octets);
        let mut modeles = [0 as Bit; 3];
        for (k, &(n, v, bit)) in vals.iter().enumerate() {
            assert_eq!(bit1(&mut dec, &mut modeles[k % 3], 0), bit, "bit {k}");
            assert_eq!(dec.direct(0, n), v, "valeur directe {k}");
        }
        assert!(!dec.overrun);
        assert_eq!(
            dec.pos,
            octets.len(),
            "le décodeur consomme exactement le flux"
        );
    }

    #[test]
    fn unpack_refuse_les_charges_incoherentes() {
        let mut x = 5u64;
        let (nx, ny) = (24, 19);
        let v: Vec<u16> = (0..nx * ny).map(|_| (lcg(&mut x) % 3_000) as u16).collect();
        let octets = pack(&v, nx);
        assert_eq!(unpack(&octets, nx, ny).as_deref(), Some(&v[..]));
        // Trop court, de n'importe quelle longueur : refusé.
        for k in 0..octets.len() {
            assert!(unpack(&octets[..k], nx, ny).is_none(), "coupé à {k}");
        }
        // Trop long : refusé.
        let mut long = octets.clone();
        long.push(0);
        assert!(unpack(&long, nx, ny).is_none());
        // Dimensions fausses : refusées ou autre chose, sans paniquer ; débordement de produit : refusé.
        let _ = unpack(&octets, ny, nx);
        let _ = unpack(&octets, nx + 1, ny);
        assert!(unpack(&octets, usize::MAX, 2).is_none());
        assert!(unpack(&[], 4, 4).is_none());
    }

    /// Cibles pseudo-relief : rampes, bosses, bruit, valeurs extrêmes (réelles, dans [0, 65535]).
    fn cibles(nx: usize, ny: usize, graine: u64) -> Vec<f64> {
        let mut x = graine;
        (0..nx * ny)
            .map(|k| {
                let (i, j) = ((k % nx) as f64, (k / nx) as f64);
                let v = 20_000.0 + 40.0 * i + 25.0 * j + 800.0 * (i / 9.0).sin() * (j / 7.0).cos();
                let bruit = (lcg(&mut x) % 4_000) as f64 / 100.0;
                match k % 211 {
                    0 => 0.0,
                    1 => 65_535.0,
                    2 => (lcg(&mut x) % 65_536) as f64,
                    _ => (v + bruit).clamp(0.0, 65_535.0),
                }
            })
            .collect()
    }

    #[test]
    fn le_codec_avec_perte_borne_l_ecart_et_le_decodeur_retrouve_la_reconstruction() {
        let (nx, ny) = (41, 29);
        let t = cibles(nx, ny, 3);
        for q in [1u32, 2, 3, 10, 101, 4_000, 65_535] {
            let tol = f64::from(q) / 2.0;
            let (octets, rec) = pack_lossy(&t, nx, q, tol);
            assert_eq!(
                unpack_lossy(&octets, nx, ny, q).as_deref(),
                Some(&rec[..]),
                "q = {q}"
            );
            let pire = t
                .iter()
                .zip(&rec)
                .map(|(a, &r)| (a - f64::from(r)).abs())
                .fold(0.0, f64::max);
            assert!(pire <= tol + 1e-9, "q = {q} : écart {pire} > {tol}");
            // Un autre pas ne décode pas la même chose (le pas fait partie du format).
            if q > 1 {
                assert_ne!(
                    unpack_lossy(&octets, nx, ny, q - 1).as_deref(),
                    Some(&rec[..])
                );
            }
        }
        // Cibles entières, pas 1 : sans perte.
        let entieres: Vec<f64> = t.iter().map(|v| v.round()).collect();
        let (octets, rec) = pack_lossy(&entieres, nx, 1, 0.5);
        let attendu: Vec<u16> = entieres.iter().map(|&v| v as u16).collect();
        assert_eq!(rec, attendu);
        assert_eq!(unpack_lossy(&octets, nx, ny, 1), Some(attendu));
    }

    #[test]
    fn unpack_lossy_refuse_les_charges_incoherentes() {
        let (nx, ny) = (24, 19);
        let t = cibles(nx, ny, 5);
        let (octets, rec) = pack_lossy(&t, nx, 7, 3.5);
        assert_eq!(unpack_lossy(&octets, nx, ny, 7), Some(rec));
        for k in 0..octets.len() {
            assert!(
                unpack_lossy(&octets[..k], nx, ny, 7).is_none(),
                "coupé à {k}"
            );
        }
        let mut long = octets.clone();
        long.push(0);
        assert!(unpack_lossy(&long, nx, ny, 7).is_none());
        assert!(unpack_lossy(&octets, nx, ny, 0).is_none(), "pas nul");
        assert!(unpack_lossy(&octets, usize::MAX, 2, 7).is_none());
        assert!(unpack_lossy(&[], 4, 4, 7).is_none());
        let _ = unpack_lossy(&octets, ny, nx, 7);
    }

    #[test]
    fn le_codage_avec_perte_est_deterministe_et_son_format_est_fige() {
        let (nx, ny) = (300, 7);
        let t = cibles(nx, ny, 99);
        let (a, _) = pack_lossy(&t, nx, 10, 5.0);
        assert_eq!(a, pack_lossy(&t, nx, 10, 5.0).0);
        let empreinte = a.iter().fold(0xCBF2_9CE4_8422_2325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01B3)
        });
        assert_eq!(
            (empreinte, a.len()),
            (0x01f9_b287_fef2_21ab, 1098),
            "le flux du codec 3 a changé : c'est un nouveau format, pas une correction"
        );
    }

    #[test]
    fn le_codage_est_independant_de_la_machine_et_de_l_ordre_des_appels() {
        // Même entrée, mêmes octets : aucune dépendance à l'état global ni à la virgule flottante.
        let mut x = 99u64;
        let v: Vec<u16> = (0..300 * 7)
            .map(|k| ((k * 13) as u64 + lcg(&mut x) % 50) as u16)
            .collect();
        assert_eq!(pack(&v, 300), pack(&v, 300));
        // Empreinte de non-régression du format : si elle change, le format a changé (changer alors le codec).
        let octets = pack(&v, 300);
        let empreinte = octets.iter().fold(0xCBF2_9CE4_8422_2325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01B3)
        });
        assert_eq!(
            (empreinte, octets.len()),
            (0x82dc_4589_9c69_24b0, 1806),
            "le flux du codec 2 a changé : c'est un nouveau format, pas une correction"
        );
        assert_eq!(unpack(&octets, 300, 7).unwrap(), v);
    }
}
