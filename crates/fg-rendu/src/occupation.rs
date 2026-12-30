//! Occupation du sol de l'IGN (CoSIA, Couverture du Sol par IA, Licence Ouverte 2.0) : à chaque mètre, bâtiment, enrobé,
//! terre, arbres ou herbe. La photo aérienne ne le dit pas de façon sûre : une ombre passe pour du bitume, un toit pour de
//! la terre. La carte choisit la matière du sol sous la caméra.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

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

/// Ce que la carte dit pousser en un point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vegetation {
    Feuillu,
    Conifere,
    Broussaille,
    Aucune,
}

fn vegetation(rgba: [u8; 4]) -> u8 {
    // Transparent : hors du territoire couvert.
    if rgba[3] <= 127 {
        return 0;
    }
    let ecart = |c: [u8; 3]| {
        (0..3)
            .map(|k| (i32::from(c[k]) - i32::from(rgba[k])).pow(2))
            .sum::<i32>()
    };
    match LEGENDE.iter().map(|(c, _)| c).min_by_key(|c| ecart(**c)) {
        Some(&[18, 100, 33]) => 2,
        Some(&[76, 145, 41]) => 3,
        Some(&[181, 195, 53]) => 4,
        _ => 1,
    }
}

/// Maille (m) à laquelle la végétation est gardée en mémoire : assez fine pour une couronne d'arbre.
const MAILLE_M: f64 = 2.0;

/// Au plus tant de cases d'un seul tenant : au-delà, ce n'est plus un arbre seul mais un bosquet ou une haie.
const CASES_ARBRE_SEUL: usize = 30;

/// Un arbre seul que la carte dessine : son centre, le diamètre de sa couronne (m), son feuillage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solitaire {
    pub x: f64,
    pub y: f64,
    pub diametre: f64,
    pub conifere: bool,
}

/// Une tuile réduite : côté en cases, classe de chaque case (0 : hors couverture) et arbres seuls.
struct Tuile {
    n: usize,
    cases: Vec<u8>,
    solitaires: Vec<Solitaire>,
}
type Reduite = Arc<Tuile>;

/// Sort des cases les petites taches d'arbres d'un seul tenant : chacune est un arbre, marqué à part (classe 5) pour
/// que la plantation en grille ne le double pas. `coin` : sud-ouest de la tuile ; `maille` : côté d'une case (m).
fn isoler(cases: &mut [u8], n: usize, coin: (f64, f64), maille: f64) -> Vec<Solitaire> {
    let arbre = |c: u8| c == 2 || c == 3;
    let mut vus = vec![false; cases.len()];
    let (mut pile, mut tache) = (Vec::new(), Vec::new());
    let mut seuls = Vec::new();
    for depart in 0..cases.len() {
        if vus[depart] || !arbre(cases[depart]) {
            continue;
        }
        tache.clear();
        pile.push(depart);
        vus[depart] = true;
        while let Some(k) = pile.pop() {
            tache.push(k);
            let (i, j) = (k % n, k / n);
            let voisins = [
                (i > 0).then(|| k - 1),
                (i + 1 < n).then(|| k + 1),
                (j > 0).then(|| k - n),
                (j + 1 < n).then(|| k + n),
            ];
            for v in voisins.into_iter().flatten() {
                if !vus[v] && arbre(cases[v]) {
                    vus[v] = true;
                    pile.push(v);
                }
            }
        }
        if tache.len() > CASES_ARBRE_SEUL {
            continue;
        }
        let total = tache.len() as f64;
        let (mut i, mut j, mut sombres) = (0.0, 0.0, 0);
        for &k in &tache {
            i += (k % n) as f64 + 0.5;
            j += (k / n) as f64 + 0.5;
            sombres += usize::from(cases[k] == 2);
        }
        seuls.push(Solitaire {
            x: coin.0 + i / total * maille,
            // Ligne 0 au nord.
            y: coin.1 + (n as f64 - j / total) * maille,
            diametre: 2.0 * (total / std::f64::consts::PI).sqrt() * maille,
            conifere: 2 * sombres > tache.len(),
        });
        for &k in &tache {
            cases[k] = 5;
        }
    }
    seuls
}

/// La végétation de la carte, point par point, pour planter. Les tuiles se chargent à la demande (depuis les tâches de
/// fond) et restent en mémoire, à environ 0,4 Mo pièce.
pub struct Couverts {
    dir: PathBuf,
    envergure: f64,
    tuiles: Mutex<HashMap<(i64, i64), Reduite>>,
}

impl Couverts {
    pub fn new(dir: PathBuf, envergure: f64) -> Self {
        Self {
            dir,
            envergure,
            tuiles: Mutex::default(),
        }
    }

    fn tuile(&self, cle: (i64, i64)) -> Option<Reduite> {
        if let Some(t) = self.tuiles.lock().ok()?.get(&cle) {
            return Some(t.clone());
        }
        // Décodée hors du verrou ; une tuile absente n'est pas retenue : elle peut arriver plus tard.
        let image = image::open(self.dir.join(format!("{}_{}.png", cle.0, cle.1)))
            .ok()?
            .into_rgba8();
        let n = ((self.envergure / MAILLE_M) as u32).clamp(1, image.width().min(image.height()));
        let mut cases: Vec<u8> = (0..n * n)
            .map(|k| {
                let au = |i: u32, cote: u32| ((2 * i + 1) * cote / (2 * n)).min(cote - 1);
                vegetation(
                    image
                        .get_pixel(au(k % n, image.width()), au(k / n, image.height()))
                        .0,
                )
            })
            .collect();
        let n = n as usize;
        let solitaires = isoler(
            &mut cases,
            n,
            (cle.0 as f64 * self.envergure, cle.1 as f64 * self.envergure),
            self.envergure / n as f64,
        );
        let reduite = Arc::new(Tuile {
            n,
            cases,
            solitaires,
        });
        self.tuiles.lock().ok()?.insert(cle, reduite.clone());
        Some(reduite)
    }

    /// Les arbres seuls du carré de côté `cote` de coin sud-ouest `(x0, y0)`.
    pub fn solitaires(&self, x0: f64, y0: f64, cote: f64) -> Vec<Solitaire> {
        let tuiles = |v: f64| (v / self.envergure).floor() as i64;
        let mut trouves = Vec::new();
        for i in tuiles(x0)..=tuiles(x0 + cote) {
            for j in tuiles(y0)..=tuiles(y0 + cote) {
                let Some(t) = self.tuile((i, j)) else {
                    continue;
                };
                trouves.extend(
                    t.solitaires
                        .iter()
                        .filter(|a| a.x >= x0 && a.x < x0 + cote && a.y >= y0 && a.y < y0 + cote),
                );
            }
        }
        trouves
    }

    /// La végétation en `(x, y)` ; `None` hors des tuiles présentes.
    pub fn lire(&self, x: f64, y: f64) -> Option<Vegetation> {
        let (u, v) = (x / self.envergure, y / self.envergure);
        let cle = (u.floor() as i64, v.floor() as i64);
        let t = self.tuile(cle)?;
        let Tuile { n, cases, .. } = &*t;
        let au = |t: f64| ((t * *n as f64) as usize).min(n - 1);
        // Ligne 0 au nord.
        match cases[au(1.0 - (v - v.floor())) * n + au(u - u.floor())] {
            0 => None,
            2 => Some(Vegetation::Conifere),
            3 => Some(Vegetation::Feuillu),
            4 => Some(Vegetation::Broussaille),
            _ => Some(Vegetation::Aucune),
        }
    }
}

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
    fn une_petite_tache_est_un_arbre_seul_une_grande_non() {
        let n = 20;
        let mut cases = vec![1u8; n * n];
        // Un arbre de 2 × 2 cases au nord-ouest, un bois de 8 × 8 au sud-est.
        for j in 0..n {
            for i in 0..n {
                if (2..4).contains(&i) && (2..4).contains(&j) || i >= 12 && j >= 12 {
                    cases[j * n + i] = 3;
                }
            }
        }
        let seuls = isoler(&mut cases, n, (100.0, 200.0), 2.0);
        assert_eq!(seuls.len(), 1);
        let a = seuls[0];
        assert_eq!((a.x, a.y, a.conifere), (106.0, 234.0, false));
        assert!((a.diametre - 4.51).abs() < 0.05);
        assert_eq!(cases[2 * n + 2], 5);
        assert_eq!(cases[15 * n + 15], 3);
    }

    #[test]
    fn la_vegetation_se_lit_au_point_nord_en_haut() {
        let dir = std::env::temp_dir().join(format!("fg-couverts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Quart nord-ouest en conifères, nord-est en feuillus, sud en pelouse, coin sud-est hors couverture.
        image::RgbaImage::from_fn(64, 64, |x, y| {
            image::Rgba(match (x < 32, y < 32) {
                (true, true) => [18, 100, 33, 255],
                (false, true) => [76, 145, 41, 255],
                (true, false) => [140, 215, 106, 255],
                (false, false) => [0, 0, 0, 0],
            })
        })
        .save(dir.join("0_0.png"))
        .unwrap();
        let c = Couverts::new(dir.clone(), 64.0);
        assert_eq!(c.lire(10.0, 50.0), Some(Vegetation::Conifere));
        assert_eq!(c.lire(50.0, 50.0), Some(Vegetation::Feuillu));
        assert_eq!(c.lire(10.0, 10.0), Some(Vegetation::Aucune));
        assert_eq!(c.lire(50.0, 10.0), None);
        assert_eq!(c.lire(-5.0, 10.0), None);
        std::fs::remove_dir_all(dir).unwrap();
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
