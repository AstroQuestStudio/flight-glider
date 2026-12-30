//! Occupation du sol de l'IGN (CoSIA, Couverture du Sol par IA, Licence Ouverte 2.0) : à chaque mètre, bâtiment, enrobé,
//! terre, arbres ou herbe. La photo aérienne ne le dit pas de façon sûre : une ombre passe pour du bitume, un toit pour de
//! la terre. La carte choisit la matière du sol sous la caméra.

use std::{collections::HashMap, path::Path};

/// Dossier des tuiles, à côté de celui des photos de détail, sur la même grille.
pub const DOSSIER: &str = "cosia";

/// Couche WMS de la Géoplateforme.
pub const COUCHE: &str = "IGNF_COSIA_2021-2023";

/// Poids d'un point : enrobé, minéral (gravier, terre), arbres, herbe.
pub type Poids = [u8; 4];

const RIEN: Poids = [0, 0, 0, 0];
const ENROBE: Poids = [255, 0, 0, 0];
const MINERAL: Poids = [0, 255, 0, 0];
const ARBRES: Poids = [0, 0, 255, 0];
const HERBE: Poids = [0, 0, 0, 255];

/// Couleurs de la légende officielle
/// (<https://data.geopf.fr/annexes/ressources/legendes/CoSIA-legend.png>) et ce que le jeu en fait.
const LEGENDE: [([u8; 3], Poids); 17] = [
    ([206, 112, 121], MINERAL), // bâtiment : la maison en relief le couvre
    ([152, 119, 82], MINERAL),  // zone perméable
    ([166, 170, 183], ENROBE),  // zone imperméable
    ([98, 208, 255], RIEN),     // piscine
    ([187, 176, 150], MINERAL), // sol nu
    ([51, 117, 161], RIEN),     // eau
    ([233, 239, 254], RIEN),    // neige
    ([18, 100, 33], ARBRES),    // conifère
    ([76, 145, 41], ARBRES),    // feuillu
    ([181, 195, 53], ARBRES),   // broussaille
    ([176, 130, 144], [0, 128, 0, 128]), // vigne : herbe et terre entre les rangs
    ([140, 215, 106], HERBE),   // pelouse
    ([222, 207, 85], HERBE),    // culture
    ([208, 163, 73], MINERAL),  // terre labourée
    ([185, 226, 212], RIEN),    // serre
    ([223, 139, 82], MINERAL),  // coupe forestière
    ([34, 34, 34], RIEN),       // autre
];

/// Poids de la couleur de légende la plus proche (le service lisse les bords).
pub fn classer(rgb: [u8; 3]) -> Poids {
    LEGENDE
        .iter()
        .min_by_key(|(c, _)| {
            (0..3)
                .map(|k| (i32::from(c[k]) - i32::from(rgb[k])).pow(2))
                .sum::<i32>()
        })
        .map_or(RIEN, |(_, p)| *p)
}

/// Tuiles déjà décodées (`None` : absente), à garder le temps de composer plusieurs carrés.
pub type Tuiles = HashMap<(i64, i64), Option<image::RgbaImage>>;

/// Carte des poids d'un carré de côté `cote` (m) dont le coin sud-ouest est `(x0, y0)`, en `px` texels de côté, ligne 0 au
/// nord. `envergure` : côté (m) d'une tuile. Hors couverture, tout est nul et le jeu garde sa propre lecture de la photo.
pub fn composer(
    tuiles: &mut Tuiles,
    dir: &Path,
    envergure: f64,
    x0: f64,
    y0: f64,
    cote: f64,
    px: usize,
) -> Vec<u8> {
    let mut out = vec![0u8; px * px * 4];
    for r in 0..px {
        let y = y0 + cote * (1.0 - (r as f64 + 0.5) / px as f64);
        let iy = (y / envergure).floor() as i64;
        for c in 0..px {
            let x = x0 + cote * (c as f64 + 0.5) / px as f64;
            let ix = (x / envergure).floor() as i64;
            let tuile = tuiles.entry((ix, iy)).or_insert_with(|| {
                image::open(dir.join(format!("{ix}_{iy}.png")))
                    .ok()
                    .map(|i| i.into_rgba8())
            });
            let Some(tuile) = tuile else { continue };
            let n = tuile.width().min(tuile.height());
            let dans = |t: f64| ((t * f64::from(n)) as u32).min(n - 1);
            let p = tuile.get_pixel(
                dans(x / envergure - ix as f64),
                dans(1.0 - (y / envergure - iy as f64)),
            );
            // Transparent : hors du territoire couvert.
            if p[3] > 127 {
                out[(r * px + c) * 4..][..4].copy_from_slice(&classer([p[0], p[1], p[2]]));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_couleur_lissee_reste_dans_sa_classe() {
        assert_eq!(classer([140, 215, 106]), HERBE);
        assert_eq!(classer([74, 143, 39]), ARBRES);
        assert_eq!(classer([166, 170, 184]), ENROBE);
    }

    #[test]
    fn la_carte_est_posee_nord_en_haut_et_vide_hors_couverture() {
        let dir = std::env::temp_dir().join(format!("fg-cosia-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Moitié nord en enrobé, moitié sud en pelouse.
        image::RgbaImage::from_fn(10, 10, |_, y| {
            image::Rgba(if y < 5 {
                [166, 170, 183, 255]
            } else {
                [140, 215, 106, 255]
            })
        })
        .save(dir.join("0_0.png"))
        .unwrap();
        let carte = composer(&mut Tuiles::new(), &dir, 100.0, 50.0, 0.0, 100.0, 4);
        let poids = |r: usize, c: usize| &carte[(r * 4 + c) * 4..][..4];
        assert_eq!(poids(0, 0), ENROBE);
        assert_eq!(poids(3, 1), HERBE);
        assert_eq!(poids(0, 3), RIEN);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
