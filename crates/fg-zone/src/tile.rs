//! Tuile de hauteurs versionnée (ADR 0003 §2.4, ADR 0005 §3) : classe A, « porte la physique ».
//!
//! Hauteurs sur 16 bits avec **erreur bornée garantie** (`max_err` écrit dans l'en-tête), somme de contrôle CRC-32,
//! décodage déterministe sur CPU. Le codeur est remplaçable : le format porte un champ `codec` (0 = brut aujourd'hui,
//! d'autres plus tard, par exemple ondelettes ou zstd, sans toucher au rendu ni à la simulation).
//!
//! En-tête (72 octets, petit-boutiste) : magie `FGT1`, schéma u16, genre u8 (1 = hauteurs u16), codec u8, nx u32,
//! ny u32 (nombre de nœuds), origine x et y f64, maille f64, décalage f64, échelle f64, erreur max f64,
//! longueur de charge u32, CRC-32 de la charge u32.

use std::{collections::HashMap, sync::Arc};

use fg_base::Ground;

pub const MAGIC: [u8; 4] = *b"FGT1";
pub const SCHEMA: u16 = 1;
const HEADER_LEN: usize = 72;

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

/// CRC-32 (IEEE 802.3), bit à bit. Valeur de contrôle : « 123456789 » → 0xCBF43926.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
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

    pub fn to_bytes(&self) -> Vec<u8> {
        let payload: Vec<u8> = self.data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&SCHEMA.to_le_bytes());
        out.push(1); // genre : hauteurs u16
        out.push(0); // codec : brut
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
        if b[7] != 0 {
            return Err(TileError::UnsupportedCodec(b[7]));
        }
        let (nx, ny) = (u32at(8) as usize, u32at(12) as usize);
        let origin = (f64at(16), f64at(24));
        let (cell, offset, scale, max_err) = (f64at(32), f64at(40), f64at(48), f64at(56));
        let len = u32at(64) as usize;
        let stored = u32at(68);
        if nx < 2
            || ny < 2
            || len
                != nx
                    .checked_mul(ny)
                    .and_then(|n| n.checked_mul(2))
                    .ok_or(TileError::BadSize)?
        {
            return Err(TileError::BadSize);
        }
        let payload = b
            .get(HEADER_LEN..HEADER_LEN + len)
            .ok_or(TileError::TooShort)?;
        let computed = crc32(payload);
        if computed != stored {
            return Err(TileError::BadCrc { stored, computed });
        }
        let data = payload
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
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
}
