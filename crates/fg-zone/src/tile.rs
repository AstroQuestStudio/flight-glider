//! Tuile de hauteurs versionnée (ADR 0003 §2.4, ADR 0005 §3) : classe A, « porte la physique ».
//!
//! Hauteurs sur 16 bits avec **erreur bornée garantie** (`max_err` écrit dans l'en-tête), somme de contrôle CRC-32,
//! décodage déterministe sur CPU. Le codeur est remplaçable : le format porte un champ `codec` (0 = brut, 1 = prédiction +
//! Golomb-Rice, 2 = prédiction + codeur par intervalles à contextes ; d'autres plus tard, par exemple ondelettes, sans
//! toucher au rendu ni à la simulation). Tous les codecs sont sans perte sur les hauteurs quantifiées et restent lisibles.
//!
//! En-tête (72 octets, petit-boutiste) : magie `FGT1`, schéma u16, genre u8 (1 = hauteurs u16), codec u8, nx u32,
//! ny u32 (nombre de nœuds), origine x et y f64, maille f64, décalage f64, échelle f64, erreur max f64,
//! longueur de charge u32, CRC-32 de la charge u32.

use std::{collections::HashMap, sync::Arc};

use fg_base::Ground;

pub const MAGIC: [u8; 4] = *b"FGT1";
pub const SCHEMA: u16 = 1;
const HEADER_LEN: usize = 72;
/// Codecs de la charge : brut (u16 petit-boutiste), prédiction + Golomb-Rice adaptatif, ou prédiction + codeur par
/// intervalles binaire adaptatif à contextes (voir `ctxcodec`) ; les deux derniers sont sans perte sur les u16.
pub const CODEC_RAW: u8 = 0;
pub const CODEC_PRED_RICE: u8 = 1;
pub const CODEC_CONTEXT: u8 = 2;
/// Plus grand nombre de nœuds accepté à la lecture (4096 × 4096) : borne la mémoire qu'un en-tête hostile peut exiger.
const MAX_NODES: usize = 1 << 24;
/// Chaque nœud coûte au moins 1 bit en codec 1 et au moins 0,00035 bit en codec 2 (probabilité plafonnée à 4095/4096) :
/// d'où ces plafonds de nœuds par octet de charge, au-delà desquels la charge ne peut pas être sincère.
const MAX_NODES_PER_BYTE_V1: usize = 8;
const MAX_NODES_PER_BYTE_V2: usize = 22_800;
/// Échantillons par bloc de codage Rice (un paramètre `k` de 5 bits par bloc).
const RICE_BLOCK: usize = 32;
/// Au-delà de ce quotient unaire, on écrit l'échappement (32 uns puis la valeur brute sur 17 bits).
const RICE_ESCAPE: u32 = 32;

struct BitWriter {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            acc: 0,
            n: 0,
        }
    }
    fn put(&mut self, value: u32, bits: u32) {
        debug_assert!(bits <= 32);
        self.acc |= u64::from(value) << self.n;
        self.n += bits;
        while self.n >= 8 {
            self.out.push((self.acc & 0xFF) as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push((self.acc & 0xFF) as u8);
        }
        self.out
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    acc: u64,
    n: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            acc: 0,
            n: 0,
        }
    }
    fn get(&mut self, bits: u32) -> Option<u32> {
        while self.n < bits {
            let b = *self.data.get(self.pos)?;
            self.pos += 1;
            self.acc |= u64::from(b) << self.n;
            self.n += 8;
        }
        let v = (self.acc & ((1u64 << bits) - 1)) as u32;
        self.acc >>= bits;
        self.n -= bits;
        Some(v)
    }
}

/// Prédicteur plan : gauche + haut - haut-gauche ; les bords n'utilisent que le voisin existant.
fn predict(v: &[u16], nx: usize, i: usize, j: usize) -> i32 {
    let at = |ii: usize, jj: usize| i32::from(v[jj * nx + ii]);
    match (i, j) {
        (0, 0) => 0,
        (_, 0) => at(i - 1, 0),
        (0, _) => at(0, j - 1),
        _ => {
            // Plan passant par les trois voisins, borné à la plage u16 : meilleur que MED sur un relief lisse.
            let (a, b, c) = (at(i - 1, j), at(i, j - 1), at(i - 1, j - 1));
            (a + b - c).clamp(0, 65_535)
        }
    }
}

fn zigzag(d: i32) -> u32 {
    ((d << 1) ^ (d >> 31)) as u32
}

fn unzigzag(z: u32) -> i32 {
    ((z >> 1) as i32) ^ -((z & 1) as i32)
}

/// Compresse les hauteurs quantifiées : prédiction plane, résidus en zigzag, blocs de 32 codés en Golomb-Rice avec le
/// meilleur `k` de chaque bloc. Sans perte : `unpack_heights(pack_heights(v)) == v`.
fn pack_heights(v: &[u16], nx: usize) -> Vec<u8> {
    let ny = v.len() / nx;
    let mut res = Vec::with_capacity(v.len());
    for j in 0..ny {
        for i in 0..nx {
            res.push(zigzag(i32::from(v[j * nx + i]) - predict(v, nx, i, j)));
        }
    }
    let mut w = BitWriter::new();
    for block in res.chunks(RICE_BLOCK) {
        let cost = |k: u32| -> u64 {
            block
                .iter()
                .map(|&r| {
                    let q = r >> k;
                    if q >= RICE_ESCAPE {
                        u64::from(RICE_ESCAPE) + 17
                    } else {
                        u64::from(q) + 1 + u64::from(k)
                    }
                })
                .sum()
        };
        let k = (0..=17u32).min_by_key(|&k| cost(k)).unwrap_or(0);
        w.put(k, 5);
        for &r in block {
            let q = r >> k;
            if q >= RICE_ESCAPE {
                for _ in 0..RICE_ESCAPE {
                    w.put(1, 1);
                }
                w.put(r, 17);
            } else {
                for _ in 0..q {
                    w.put(1, 1);
                }
                w.put(0, 1);
                w.put(r & ((1u32 << k) - 1), k);
            }
        }
    }
    w.finish()
}

fn unpack_heights(data: &[u8], nx: usize, ny: usize) -> Option<Vec<u16>> {
    let total = nx.checked_mul(ny)?;
    let mut r = BitReader::new(data);
    let mut v = vec![0u16; total];
    let mut idx = 0;
    while idx < total {
        let k = r.get(5)?;
        if k > 17 {
            return None;
        }
        for _ in 0..RICE_BLOCK.min(total - idx) {
            let mut q = 0;
            while r.get(1)? == 1 {
                q += 1;
                if q == RICE_ESCAPE {
                    break;
                }
            }
            let z = if q == RICE_ESCAPE {
                r.get(17)?
            } else {
                (q << k) | r.get(k)?
            };
            let (i, j) = (idx % nx, idx / nx);
            let val = predict(&v, nx, i, j) + unzigzag(z);
            if !(0..=65_535).contains(&val) {
                return None;
            }
            v[idx] = val as u16;
            idx += 1;
        }
    }
    // Charge exactement consommée : un octet de trop trahit une tuile incohérente.
    if r.pos != data.len() {
        return None;
    }
    Some(v)
}

#[derive(Debug, PartialEq)]
pub enum TileError {
    TooShort,
    BadMagic,
    UnsupportedSchema(u16),
    UnsupportedCodec(u8),
    BadSize,
    BadCrc { stored: u32, computed: u32 },
}

impl std::fmt::Display for TileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort => write!(f, "tuile tronquée"),
            Self::BadMagic => write!(f, "ce n'est pas une tuile FGT1"),
            Self::UnsupportedSchema(s) => write!(f, "schéma {s} inconnu"),
            Self::UnsupportedCodec(c) => write!(f, "codec {c} inconnu"),
            Self::BadSize => write!(f, "dimensions incohérentes avec la charge"),
            Self::BadCrc { stored, computed } => write!(
                f,
                "somme de contrôle fausse ({stored:08x} ≠ {computed:08x})"
            ),
        }
    }
}

impl std::error::Error for TileError {}

/// Table du CRC-32 (IEEE 802.3, polynôme réfléchi 0xEDB88320), calculée à la compilation.
const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut crc = n as u32;
        let mut k = 0;
        while k < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            k += 1;
        }
        table[n] = crc;
        n += 1;
    }
    table
};

/// CRC-32 (IEEE 802.3), par table. Valeur de contrôle : « 123456789 » → 0xCBF43926.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = (crc >> 8) ^ CRC_TABLE[((crc ^ u32::from(b)) & 0xFF) as usize];
    }
    !crc
}

/// Grille régulière de hauteurs.
#[derive(Clone, Debug, PartialEq)]
pub struct HeightTile {
    /// Coin sud-ouest (x, y) du nœud (0, 0), en mètres.
    pub origin: (f64, f64),
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    /// Hauteur = `offset` + `scale` × valeur.
    pub offset: f64,
    pub scale: f64,
    /// Plus grande erreur de quantification possible aux nœuds (m).
    pub max_err: f64,
    data: Vec<u16>,
}

impl HeightTile {
    /// Échantillonne un terrain. `min_scale` : plus fine quantification voulue (0,1 m dans l'ADR 0003) ;
    /// elle est agrandie si le relief ne tient pas sur 16 bits.
    pub fn from_ground(
        g: &dyn Ground,
        origin: (f64, f64),
        cell: f64,
        nx: usize,
        ny: usize,
        min_scale: f64,
    ) -> Self {
        let mut h = Vec::with_capacity(nx * ny);
        for j in 0..ny {
            for i in 0..nx {
                h.push(g.height(origin.0 + i as f64 * cell, origin.1 + j as f64 * cell));
            }
        }
        Self::from_heights(&h, origin, cell, nx, ny, min_scale)
    }

    pub fn from_heights(
        h: &[f64],
        origin: (f64, f64),
        cell: f64,
        nx: usize,
        ny: usize,
        min_scale: f64,
    ) -> Self {
        assert_eq!(h.len(), nx * ny, "nombre de hauteurs incohérent");
        let (lo, hi) = h
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        let scale = min_scale.max((hi - lo) / 65_535.0).max(1e-9);
        let data = h
            .iter()
            .map(|&v| ((v - lo) / scale).round().clamp(0.0, 65_535.0) as u16)
            .collect();
        Self {
            origin,
            cell,
            nx,
            ny,
            offset: lo,
            scale,
            max_err: scale / 2.0,
            data,
        }
    }

    /// Hauteur au nœud (i, j).
    pub fn node(&self, i: usize, j: usize) -> f64 {
        self.offset + self.scale * f64::from(self.data[j * self.nx + i])
    }

    /// Emprise (xmin, ymin, xmax, ymax).
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        (
            self.origin.0,
            self.origin.1,
            self.origin.0 + (self.nx - 1) as f64 * self.cell,
            self.origin.1 + (self.ny - 1) as f64 * self.cell,
        )
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        let (x0, y0, x1, y1) = self.bounds();
        x >= x0 && x <= x1 && y >= y0 && y <= y1
    }

    /// Hauteur par interpolation bilinéaire. Hors emprise : on prolonge le bord.
    pub fn sample(&self, x: f64, y: f64) -> f64 {
        let fx = ((x - self.origin.0) / self.cell).clamp(0.0, (self.nx - 1) as f64);
        let fy = ((y - self.origin.1) / self.cell).clamp(0.0, (self.ny - 1) as f64);
        let (i, j) = (
            (fx.floor() as usize).min(self.nx - 2),
            (fy.floor() as usize).min(self.ny - 2),
        );
        let (tx, ty) = (fx - i as f64, fy - j as f64);
        let a = self.node(i, j) * (1.0 - tx) + self.node(i + 1, j) * tx;
        let b = self.node(i, j + 1) * (1.0 - tx) + self.node(i + 1, j + 1) * tx;
        a * (1.0 - ty) + b * ty
    }

    /// Tuile compressée avec le codec 1 (prédiction plane + Golomb-Rice par blocs de 32, sans perte sur les hauteurs
    /// quantifiées). Gardé pour relire et comparer ; `to_bytes_packed` donne des tuiles plus petites.
    pub fn to_bytes_packed_v1(&self) -> Vec<u8> {
        self.encode(CODEC_PRED_RICE, pack_heights(&self.data, self.nx))
    }

    /// Tuile compressée avec le codec 2 (prédiction plane + codeur par intervalles à contextes, sans perte sur les
    /// hauteurs quantifiées) : environ 30 % plus petite que le codec 1 sur le relief réel.
    pub fn to_bytes_packed(&self) -> Vec<u8> {
        self.encode(CODEC_CONTEXT, crate::ctxcodec::pack(&self.data, self.nx))
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let payload: Vec<u8> = self.data.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.encode(CODEC_RAW, payload)
    }

    fn encode(&self, codec: u8, payload: Vec<u8>) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&SCHEMA.to_le_bytes());
        out.push(1); // genre : hauteurs u16
        out.push(codec);
        out.extend_from_slice(&(self.nx as u32).to_le_bytes());
        out.extend_from_slice(&(self.ny as u32).to_le_bytes());
        for v in [
            self.origin.0,
            self.origin.1,
            self.cell,
            self.offset,
            self.scale,
            self.max_err,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&crc32(&payload).to_le_bytes());
        out.extend_from_slice(&payload);
        out
    }

    pub fn from_bytes(b: &[u8]) -> Result<Self, TileError> {
        if b.len() < HEADER_LEN {
            return Err(TileError::TooShort);
        }
        if b[..4] != MAGIC {
            return Err(TileError::BadMagic);
        }
        let u16at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
        let u32at = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        let f64at = |o: usize| f64::from_le_bytes(b[o..o + 8].try_into().expect("8 octets"));
        let schema = u16at(4);
        if schema != SCHEMA {
            return Err(TileError::UnsupportedSchema(schema));
        }
        if b[6] != 1 {
            return Err(TileError::UnsupportedCodec(b[6]));
        }
        let codec = b[7];
        if codec != CODEC_RAW && codec != CODEC_PRED_RICE && codec != CODEC_CONTEXT {
            return Err(TileError::UnsupportedCodec(codec));
        }
        let (nx, ny) = (u32at(8) as usize, u32at(12) as usize);
        let origin = (f64at(16), f64at(24));
        let (cell, offset, scale, max_err) = (f64at(32), f64at(40), f64at(48), f64at(56));
        let len = u32at(64) as usize;
        let stored = u32at(68);
        if nx < 2 || ny < 2 {
            return Err(TileError::BadSize);
        }
        if codec == CODEC_RAW
            && len
                != nx
                    .checked_mul(ny)
                    .and_then(|n| n.checked_mul(2))
                    .ok_or(TileError::BadSize)?
        {
            return Err(TileError::BadSize);
        }
        let payload = b
            .get(HEADER_LEN..HEADER_LEN.saturating_add(len))
            .ok_or(TileError::TooShort)?;
        let computed = crc32(payload);
        if computed != stored {
            return Err(TileError::BadCrc { stored, computed });
        }
        // Avant d'allouer quoi que ce soit : un en-tête incohérent avec la charge est refusé, pas exécuté.
        let nodes = nx
            .checked_mul(ny)
            .filter(|&n| n <= MAX_NODES)
            .ok_or(TileError::BadSize)?;
        let per_byte = match codec {
            CODEC_PRED_RICE => MAX_NODES_PER_BYTE_V1,
            CODEC_CONTEXT => MAX_NODES_PER_BYTE_V2,
            _ => usize::MAX,
        };
        if nodes > per_byte.saturating_mul(len + 8) {
            return Err(TileError::BadSize);
        }
        let data = if codec == CODEC_RAW {
            payload
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect()
        } else if codec == CODEC_PRED_RICE {
            unpack_heights(payload, nx, ny).ok_or(TileError::BadSize)?
        } else {
            crate::ctxcodec::unpack(payload, nx, ny).ok_or(TileError::BadSize)?
        };
        Ok(Self {
            origin,
            cell,
            nx,
            ny,
            offset,
            scale,
            max_err,
            data,
        })
    }
}

/// Mosaïque de tuiles carrées de même taille, avec un terrain de repli pour les tuiles absentes.
/// Les tuiles voisines partagent leurs nœuds de bord : pas de couture visible ni de saut de collision.
pub struct Mosaic {
    tile_cells: usize,
    cell: f64,
    tiles: HashMap<(i64, i64), HeightTile>,
    fallback: Arc<dyn Ground>,
}

impl Mosaic {
    pub fn new(tile_cells: usize, cell: f64, fallback: Arc<dyn Ground>) -> Self {
        Self {
            tile_cells,
            cell,
            tiles: HashMap::new(),
            fallback,
        }
    }
    fn span(&self) -> f64 {
        self.tile_cells as f64 * self.cell
    }
    /// Génère et range la tuile (ix, iy) depuis un terrain source.
    pub fn insert_from(&mut self, g: &dyn Ground, ix: i64, iy: i64, min_scale: f64) {
        let origin = (ix as f64 * self.span(), iy as f64 * self.span());
        let n = self.tile_cells + 1;
        self.tiles.insert(
            (ix, iy),
            HeightTile::from_ground(g, origin, self.cell, n, n, min_scale),
        );
    }
    pub fn insert(&mut self, ix: i64, iy: i64, tile: HeightTile) {
        self.tiles.insert((ix, iy), tile);
    }
    pub fn len(&self) -> usize {
        self.tiles.len()
    }
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }
}

impl Ground for Mosaic {
    fn height(&self, x: f64, y: f64) -> f64 {
        let key = (
            (x / self.span()).floor() as i64,
            (y / self.span()).floor() as i64,
        );
        match self.tiles.get(&key) {
            Some(t) => t.sample(x, y),
            None => self.fallback.height(x, y),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProcTerrain;

    #[test]
    fn crc32_valeur_de_reference() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn erreur_aux_noeuds_bornee_par_l_en_tete() {
        let t = ProcTerrain::new(4);
        let tile = HeightTile::from_ground(&t, (10_000.0, 5_000.0), 32.0, 65, 65, 0.1);
        for j in 0..65 {
            for i in 0..65 {
                let vrai = t.height(10_000.0 + i as f64 * 32.0, 5_000.0 + j as f64 * 32.0);
                assert!(
                    (tile.node(i, j) - vrai).abs() <= tile.max_err + 1e-9,
                    "({i},{j})"
                );
            }
        }
        assert!(
            (tile.max_err - 0.05).abs() < 1e-12,
            "quantification de 0,1 m ⇒ erreur ≤ 0,05 m"
        );
    }

    #[test]
    fn interpolation_proche_du_terrain_entre_les_noeuds() {
        let t = ProcTerrain::new(4);
        let tile = HeightTile::from_ground(&t, (10_000.0, 5_000.0), 32.0, 65, 65, 0.1);
        let mut pire: f64 = 0.0;
        for k in 0..2_000 {
            let (x, y) = (
                10_000.0 + (k * 37 % 2_000) as f64 + 0.3,
                5_000.0 + (k * 53 % 2_000) as f64 + 0.7,
            );
            pire = pire.max((tile.sample(x, y) - t.height(x, y)).abs());
        }
        assert!(pire < 1.0, "écart d'interpolation maximal {pire} m");
    }

    #[test]
    fn aller_retour_octets_exact() {
        let t = ProcTerrain::new(9);
        let tile = HeightTile::from_ground(&t, (0.0, 0.0), 32.0, 33, 17, 0.1);
        let b = tile.to_bytes();
        assert_eq!(b.len(), HEADER_LEN + 33 * 17 * 2);
        assert_eq!(HeightTile::from_bytes(&b).unwrap(), tile);
        // Déterminisme du codage : deux encodages donnent les mêmes octets.
        assert_eq!(b, tile.to_bytes());
    }

    #[test]
    fn corruption_detectee() {
        let tile = HeightTile::from_ground(&ProcTerrain::new(9), (0.0, 0.0), 32.0, 9, 9, 0.1);
        let mut b = tile.to_bytes();
        let dernier = b.len() - 1;
        b[dernier] ^= 0x01;
        assert!(matches!(
            HeightTile::from_bytes(&b),
            Err(TileError::BadCrc { .. })
        ));
        assert_eq!(HeightTile::from_bytes(&b[..20]), Err(TileError::TooShort));
        let mut m = tile.to_bytes();
        m[0] = b'X';
        assert_eq!(HeightTile::from_bytes(&m), Err(TileError::BadMagic));
        let mut s = tile.to_bytes();
        s[4] = 9;
        assert_eq!(
            HeightTile::from_bytes(&s),
            Err(TileError::UnsupportedSchema(9))
        );
        let mut c = tile.to_bytes();
        c[7] = 3;
        assert_eq!(
            HeightTile::from_bytes(&c),
            Err(TileError::UnsupportedCodec(3))
        );
    }

    #[test]
    fn grand_relief_elargit_la_quantification_sans_perdre_la_garantie() {
        // 10 000 m de dénivelé ne tiennent pas sur 16 bits à 0,1 m : l'échelle s'agrandit, et l'erreur annoncée aussi.
        let h = [0.0, 10_000.0, 5_000.0, 7_500.0];
        let tile = HeightTile::from_heights(&h, (0.0, 0.0), 10.0, 2, 2, 0.1);
        assert!(tile.scale > 0.15 && tile.max_err == tile.scale / 2.0);
        for (k, v) in h.iter().enumerate() {
            assert!((tile.node(k % 2, k / 2) - v).abs() <= tile.max_err + 1e-9);
        }
    }

    #[test]
    fn mosaique_sans_couture_et_repli() {
        let src = Arc::new(ProcTerrain::new(2));
        let mut m = Mosaic::new(64, 32.0, src.clone());
        for (ix, iy) in [(0, 0), (1, 0)] {
            m.insert_from(src.as_ref(), ix, iy, 0.1);
        }
        assert_eq!(m.len(), 2);
        // À la frontière entre deux tuiles (x = 2048 m) : pas de saut.
        for y in [10.0, 700.5, 1_999.0] {
            let (a, b) = (m.height(2_048.0 - 1e-6, y), m.height(2_048.0, y));
            assert!(
                (a - b).abs() < 0.2,
                "couture de {} m en y={y}",
                (a - b).abs()
            );
        }
        // Tuile absente : on retombe sur le terrain source, à l'identique.
        assert_eq!(m.height(-500.0, 100.0), src.height(-500.0, 100.0));
    }

    #[test]
    fn le_codec_predictif_est_sans_perte_et_plus_petit_sur_un_relief_lisse() {
        let g = ProcTerrain::new(11);
        let t = HeightTile::from_ground(&g, (0.0, 0.0), 25.0, 129, 129, 0.25);
        let (brut, packed) = (t.to_bytes(), t.to_bytes_packed());
        assert!(
            packed.len() * 2 < brut.len(),
            "{} contre {}",
            packed.len(),
            brut.len()
        );
        let back = HeightTile::from_bytes(&packed).unwrap();
        assert_eq!(
            back, t,
            "le décodage redonne exactement les mêmes hauteurs quantifiées"
        );
        assert_eq!(back.to_bytes(), brut);
    }

    #[test]
    fn le_codec_predictif_survit_au_bruit_et_aux_valeurs_extremes() {
        // Bruit pseudo-aléatoire sur toute la plage u16 (pire cas : l'échappement est utilisé) et bords extrêmes.
        let n = 70;
        let mut x = 0x1234_5678_u64;
        let h: Vec<f64> = (0..n * n)
            .map(|k| {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                match k % 97 {
                    0 => 0.0,
                    1 => 65_535.0,
                    _ => ((x >> 33) % 65_536) as f64,
                }
            })
            .collect();
        let t = HeightTile::from_heights(&h, (-5.0, 7.0), 3.0, n, n, 1.0);
        let back = HeightTile::from_bytes(&t.to_bytes_packed()).unwrap();
        assert_eq!(back, t);
        // Plat : quasi rien à stocker (un nibble de paramètre par bloc de 32).
        let plat = HeightTile::from_heights(&vec![123.0; n * n], (0.0, 0.0), 1.0, n, n, 0.1);
        assert!(plat.to_bytes_packed().len() < HEADER_LEN + n * n / 8 + n * n / 40 + 64);
        assert_eq!(
            HeightTile::from_bytes(&plat.to_bytes_packed()).unwrap(),
            plat
        );
    }

    #[test]
    fn une_tuile_compressee_corrompue_ou_tronquee_est_refusee() {
        let g = ProcTerrain::new(5);
        let t = HeightTile::from_ground(&g, (0.0, 0.0), 25.0, 65, 65, 0.25);
        let mut b = t.to_bytes_packed();
        let mid = HEADER_LEN + (b.len() - HEADER_LEN) / 2;
        b[mid] ^= 0x10;
        assert!(matches!(
            HeightTile::from_bytes(&b),
            Err(TileError::BadCrc { .. })
        ));
        let court = &t.to_bytes_packed()[..HEADER_LEN + 10];
        assert!(HeightTile::from_bytes(court).is_err());
    }

    // ---- Codecs 1 et 2 : lecture, aller-retour exact, refus propre des charges mauvaises ----

    /// Tuile dont les hauteurs quantifiées sont exactement `data` (en-tête arbitraire mais valide).
    fn tuile_u16(data: Vec<u16>, nx: usize, ny: usize) -> HeightTile {
        assert_eq!(data.len(), nx * ny);
        HeightTile {
            origin: (12.5, -7.0),
            cell: 25.0,
            nx,
            ny,
            offset: -4.5,
            scale: 0.25,
            max_err: 0.125,
            data,
        }
    }

    /// Générateur congruentiel (même suite sur toute machine).
    fn lcg(x: &mut u64) -> u64 {
        *x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *x >> 33
    }

    fn bruit_u16(n: usize, graine: u64) -> Vec<u16> {
        let mut x = graine;
        (0..n)
            .map(|k| match k % 61 {
                0 => 0,
                1 => 65_535,
                _ => (lcg(&mut x) % 65_536) as u16,
            })
            .collect()
    }

    /// Les deux codecs compressés : (nom, octets).
    fn compresses(t: &HeightTile) -> [(&'static str, Vec<u8>); 2] {
        [
            ("codec 1", t.to_bytes_packed_v1()),
            ("codec 2", t.to_bytes_packed()),
        ]
    }

    #[test]
    fn to_bytes_packed_ecrit_le_codec_2_et_v1_le_codec_1() {
        let t = tuile_u16(bruit_u16(9 * 9, 1), 9, 9);
        assert_eq!(t.to_bytes()[7], CODEC_RAW);
        assert_eq!(t.to_bytes_packed_v1()[7], CODEC_PRED_RICE);
        assert_eq!(t.to_bytes_packed()[7], CODEC_CONTEXT);
    }

    #[test]
    fn les_trois_codecs_relisent_la_meme_tuile_et_le_codage_est_deterministe() {
        let g = ProcTerrain::new(21);
        for step in [0.1, 0.25, 0.5] {
            let t = HeightTile::from_ground(&g, (100.0, 200.0), 25.0, 129, 97, step);
            let (brut, v1, v2) = (t.to_bytes(), t.to_bytes_packed_v1(), t.to_bytes_packed());
            for (nom, b) in [("brut", &brut), ("codec 1", &v1), ("codec 2", &v2)] {
                assert_eq!(&HeightTile::from_bytes(b).unwrap(), &t, "{nom}, pas {step}");
            }
            assert_eq!(v2, t.to_bytes_packed(), "deux codages, mêmes octets");
            assert!(
                v2.len() < v1.len(),
                "pas {step} : {} contre {}",
                v2.len(),
                v1.len()
            );
        }
    }

    #[test]
    fn aller_retour_exact_sur_bruit_pleine_plage_et_valeurs_extremes() {
        let (nx, ny) = (70, 53);
        let mut damier = vec![0u16; nx * ny];
        for (k, v) in damier.iter_mut().enumerate() {
            *v = if (k % nx + k / nx) % 2 == 0 {
                0
            } else {
                65_535
            };
        }
        let cas: Vec<(&str, Vec<u16>)> = vec![
            ("bruit", bruit_u16(nx * ny, 0x1234_5678)),
            ("autre bruit", bruit_u16(nx * ny, 99)),
            ("tout à 0", vec![0; nx * ny]),
            ("tout à 65535", vec![65_535; nx * ny]),
            ("damier 0 / 65535", damier),
            ("plat", vec![31_337; nx * ny]),
            (
                "rampe",
                (0..nx * ny)
                    .map(|k| (k * 65_535 / (nx * ny - 1)) as u16)
                    .collect(),
            ),
            (
                "0 puis 65535 par colonnes",
                (0..nx * ny)
                    .map(|k| if k % nx < nx / 2 { 0 } else { 65_535 })
                    .collect(),
            ),
        ];
        for (nom, data) in cas {
            let t = tuile_u16(data, nx, ny);
            for (codec, b) in compresses(&t) {
                assert_eq!(HeightTile::from_bytes(&b).unwrap(), t, "{nom}, {codec}");
            }
        }
    }

    #[test]
    fn une_tuile_plate_ou_lisse_coute_presque_rien_en_codec_2() {
        let (nx, ny) = (257, 257);
        let plat = tuile_u16(vec![4_242; nx * ny], nx, ny);
        let pk = plat.to_bytes_packed();
        assert!(
            pk.len() < HEADER_LEN + 200,
            "{} octets pour une tuile plate",
            pk.len()
        );
        assert_eq!(HeightTile::from_bytes(&pk).unwrap(), plat);
    }

    #[test]
    fn tailles_non_carrees_et_minimales() {
        let g = ProcTerrain::new(8);
        for (nx, ny) in [
            (2, 2),
            (2, 300),
            (300, 2),
            (3, 5),
            (33, 17),
            (17, 33),
            (5, 64),
            (200, 7),
        ] {
            let t = HeightTile::from_ground(&g, (0.0, 0.0), 25.0, nx, ny, 0.1);
            for (codec, b) in compresses(&t) {
                assert_eq!(HeightTile::from_bytes(&b).unwrap(), t, "{nx}×{ny}, {codec}");
            }
            let bruit = tuile_u16(bruit_u16(nx * ny, (nx * 1000 + ny) as u64), nx, ny);
            for (codec, b) in compresses(&bruit) {
                assert_eq!(
                    HeightTile::from_bytes(&b).unwrap(),
                    bruit,
                    "bruit {nx}×{ny}, {codec}"
                );
            }
        }
    }

    #[test]
    fn une_charge_tronquee_a_chaque_octet_est_refusee() {
        let g = ProcTerrain::new(3);
        let t = HeightTile::from_ground(&g, (0.0, 0.0), 25.0, 33, 21, 0.1);
        for (codec, b) in compresses(&t) {
            // Fichier coupé n'importe où, en-tête compris : jamais de tuile, jamais de panique.
            for k in 0..b.len() {
                assert!(
                    HeightTile::from_bytes(&b[..k]).is_err(),
                    "{codec} coupé à {k} octets"
                );
            }
            assert!(HeightTile::from_bytes(&b).is_ok());
            // Charge raccourcie mais en-tête et CRC recalculés : seule la cohérence interne peut la refuser.
            let payload = &b[HEADER_LEN..];
            let code = b[7];
            for k in 0..payload.len() {
                let court = t.encode(code, payload[..k].to_vec());
                assert!(
                    HeightTile::from_bytes(&court).is_err(),
                    "{codec} : charge réduite à {k} octets sur {}",
                    payload.len()
                );
            }
            // Octets en trop : refusés aussi (la charge doit être consommée exactement).
            let mut long = payload.to_vec();
            long.push(0);
            assert!(
                HeightTile::from_bytes(&t.encode(code, long)).is_err(),
                "{codec} : octet en trop"
            );
        }
    }

    #[test]
    fn un_octet_corrompu_est_detecte() {
        let g = ProcTerrain::new(4);
        let t = HeightTile::from_ground(&g, (0.0, 0.0), 25.0, 40, 30, 0.1);
        for (codec, b) in compresses(&t) {
            for k in HEADER_LEN..b.len() {
                for masque in [0x01, 0x80, 0xFF] {
                    let mut c = b.clone();
                    c[k] ^= masque;
                    assert!(
                        matches!(HeightTile::from_bytes(&c), Err(TileError::BadCrc { .. })),
                        "{codec}, octet {k}, masque {masque:#x}"
                    );
                }
            }
            // Un octet d'en-tête abîmé ne doit jamais faire paniquer (il peut changer une valeur sans être détecté).
            for k in 0..HEADER_LEN {
                let mut c = b.clone();
                c[k] ^= 0x5A;
                let _ = HeightTile::from_bytes(&c);
            }
        }
    }

    #[test]
    fn une_charge_corrompue_avec_un_crc_valide_ne_fait_ni_paniquer_ni_boucler() {
        let g = ProcTerrain::new(6);
        let t = HeightTile::from_ground(&g, (0.0, 0.0), 25.0, 33, 33, 0.1);
        for (_codec, b) in compresses(&t) {
            let code = b[7];
            let payload = &b[HEADER_LEN..];
            for k in 0..payload.len() {
                for masque in [0x01, 0x10, 0x80, 0xFF] {
                    let mut p = payload.to_vec();
                    p[k] ^= masque;
                    // Refusée ou décodée en autre chose : les deux sont acceptables, une panique non.
                    let _ = HeightTile::from_bytes(&t.encode(code, p));
                }
            }
        }
    }

    #[test]
    fn des_charges_aleatoires_au_crc_valide_ne_font_pas_paniquer() {
        let mut x = 0xDEAD_BEEF_u64;
        let modele = tuile_u16(vec![0; 4], 2, 2);
        for _ in 0..400 {
            let nx = 2 + (lcg(&mut x) % 40) as usize;
            let ny = 2 + (lcg(&mut x) % 40) as usize;
            let len = (lcg(&mut x) % 600) as usize;
            let payload: Vec<u8> = (0..len).map(|_| lcg(&mut x) as u8).collect();
            for code in [CODEC_PRED_RICE, CODEC_CONTEXT] {
                let mut t = modele.clone();
                t.nx = nx;
                t.ny = ny;
                let _ = HeightTile::from_bytes(&t.encode(code, payload.clone()));
                // Même charge, plus de zéros : le décodeur ne doit pas lire au-delà.
                let mut zeros = payload.clone();
                zeros.extend(std::iter::repeat_n(0, 64));
                let _ = HeightTile::from_bytes(&t.encode(code, zeros));
            }
        }
    }

    #[test]
    fn un_en_tete_hostile_est_refuse_avant_toute_allocation() {
        let t = tuile_u16(vec![7; 16], 4, 4);
        for (codec, b) in compresses(&t) {
            for (nx, ny) in [
                (60_000u32, 60_000u32),
                (u32::MAX, u32::MAX),
                (1 << 20, 1 << 20),
                (5_000, 5_000),
            ] {
                let mut c = b.clone();
                c[8..12].copy_from_slice(&nx.to_le_bytes());
                c[12..16].copy_from_slice(&ny.to_le_bytes());
                assert_eq!(
                    HeightTile::from_bytes(&c),
                    Err(TileError::BadSize),
                    "{codec}, {nx}×{ny}"
                );
            }
        }
    }

    #[test]
    fn le_decodage_du_codec_2_est_rapide() {
        // Relief procédural lisse de 257 × 257 : mesure indicative (meilleur de 5), garde-fou large. La cible est
        // < 5 ms en profil de test sur machine au repos ; la mesure sur le vrai relief est dans `real.rs`.
        let g = ProcTerrain::new(11);
        let t = HeightTile::from_ground(&g, (0.0, 0.0), 25.0, 257, 257, 0.25);
        let b = t.to_bytes_packed();
        let mut meilleur = f64::MAX;
        for _ in 0..5 {
            let t0 = std::time::Instant::now();
            let back = HeightTile::from_bytes(&b).unwrap();
            meilleur = meilleur.min(t0.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(back.nx, 257);
        }
        println!("décodage codec 2, 257×257 procédural : {meilleur:.2} ms");
        assert!(meilleur < 40.0, "décodage trop lent : {meilleur:.1} ms");
    }
}
