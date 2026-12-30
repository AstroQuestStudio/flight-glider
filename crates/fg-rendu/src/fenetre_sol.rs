//! Fenêtre nette sous la caméra, tenue à jour **par pages** sur une texture torique.
//!
//! La photo d'un morceau de terrain proche n'a qu'un texel par mètre ; la fenêtre rend au sol la finesse des photos
//! téléchargées (photo à 50 cm, occupation du sol à 1 m, sur 1 024 m de côté). Au lieu de tout recomposer à chaque pas
//! de 128 m, elle est découpée en 8 × 8 pages de 128 m repérées **en coordonnées du monde**. Une page garde toujours la
//! même place dans la texture (le reste euclidien de son numéro par 8) : quand la caméra avance, seules les pages
//! entrantes sont composées et écrites, à la place de celles qui sortent. Le shader retrouve la fenêtre par un décalage
//! torique ([`decalage`]). Une page porte aussi la version de ses sources : une photo arrivée en vol ne recompose que
//! les pages qu'elle touche. `--sans-tore` recompose les 64 pages à chaque fois (témoin).

use std::{collections::HashMap, path::Path, sync::Arc};

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::{
    RenderOrigin,
    couches::{Ecriture, Ecritures},
    ground_detail::GroundMaterial,
    occupation,
    ortho::{Ortho, bc1_encode},
};

/// Côté (m) de la fenêtre nette.
pub const COTE_M: f64 = 1024.0;
/// Texels de sa photo (50 cm par texel, la finesse des photos de détail).
const PX: usize = 2048;
/// Texels de son occupation du sol : 1 m, la finesse de ses tuiles.
const SOL_PX: usize = 1024;
/// Côté (m) d'une page : c'est aussi le pas d'avance du centre.
const PAGE_M: f64 = 128.0;
/// Pages par côté.
const PAGES: i64 = 8;
const PAGE_PX: usize = PX / PAGES as usize;
const PAGE_SOL_PX: usize = SOL_PX / PAGES as usize;
/// Niveaux de la photo : de 2 048 à 8 texels de côté. Au niveau 8, un texel est une page ; au-delà il mêlerait des
/// pages que le tore éloigne, et aucun pixel ne les lit (il faudrait 256 m par pixel).
const NIVEAUX: usize = 9;
/// En BC1, niveaux écrits page par page (de 256 à 4 texels : des blocs entiers). Les deux suivants (2 et 1 texels par
/// page) partagent leurs blocs entre pages voisines : le niveau entier est recompressé.
const NIVEAUX_BC_PAR_PAGE: usize = 7;
/// Au-dessus de cette hauteur (m), un texel de la photo du morceau couvre moins d'un pixel : la fenêtre ne sert plus.
const AGL_MAX_M: f64 = 600.0;
/// Couleur hors couverture : un gris uni, qui n'ajoute aucun détail (la fenêtre ne sert qu'à en tirer).
const REPLI: [f32; 3] = [0.35, 0.37, 0.3];

/// Une page de 128 m : (`i`, `j`) comptés vers l'est et vers le nord depuis l'origine du repère local.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Page {
    i: i64,
    j: i64,
}

impl Page {
    /// Les 64 pages de la fenêtre centrée sur `centre` (multiple de 128 m).
    fn de_la_fenetre(centre: (f64, f64)) -> impl Iterator<Item = Page> {
        let premiere = |v: f64| ((v - COTE_M * 0.5) / PAGE_M).round() as i64;
        let (i0, j0) = (premiere(centre.0), premiere(centre.1));
        (j0..j0 + PAGES).flat_map(move |j| (i0..i0 + PAGES).map(move |i| Page { i, j }))
    }

    /// Place (colonne, ligne) dans la texture. La ligne 0 est au nord : les lignes croissent quand `j` décroît.
    fn place(self) -> (usize, usize) {
        (
            self.i.rem_euclid(PAGES) as usize,
            (-self.j - 1).rem_euclid(PAGES) as usize,
        )
    }

    fn rang(self) -> usize {
        let (c, l) = self.place();
        l * PAGES as usize + c
    }

    /// Coin sud-ouest (m).
    fn coin(self) -> (f64, f64) {
        (self.i as f64 * PAGE_M, self.j as f64 * PAGE_M)
    }
}

/// Décalage, en coordonnées de texture, entre la fenêtre centrée sur `centre` et la texture torique : à ajouter aux
/// coordonnées logiques (ligne 0 au nord), le reste étant pris modulo 1. Multiple exact de 1/8.
pub fn decalage(centre: (f64, f64)) -> Vec2 {
    Vec2::new(
        ((centre.0 - COTE_M * 0.5) / COTE_M).rem_euclid(1.0) as f32,
        ((-centre.1 - COTE_M * 0.5) / COTE_M).rem_euclid(1.0) as f32,
    )
}

/// Niveau 0 (RGBA8) de la photo d'une page. Les texels tombent sur une grille du monde (0,25 m + multiples de 50 cm),
/// la même que celle d'une composition de la fenêtre entière : une page ne dépend pas de la fenêtre qui la contient.
fn photo_de_la_page(photos: &Ortho, page: Page) -> Vec<u8> {
    let (x0, y0) = page.coin();
    let texel = COTE_M / PX as f64;
    let xs: Vec<f64> = (0..PAGE_PX)
        .map(|c| x0 + (c as f64 + 0.5) * texel)
        .collect();
    let ys: Vec<f64> = (0..PAGE_PX)
        .map(|r| y0 + PAGE_M - (r as f64 + 0.5) * texel)
        .collect();
    let carre = (
        x0 + 0.5 * texel,
        y0 + 0.5 * texel,
        PAGE_M - texel, // du premier au dernier centre de texel
    );
    // La réduction des photos lues se choisit comme pour la fenêtre entière calée sur les bords.
    let texel_lu = COTE_M * (PX - 1) as f64 / PX as f64 / PX as f64;
    photos.texels(&xs, &ys, carre, texel_lu, &|_, _| REPLI)
}

/// Une page prête à écrire.
pub struct PageComposee {
    page: Page,
    version: u64,
    /// Photo, un tampon par niveau écrit page par page (BC1 : 7 niveaux, RGBA8 : 9).
    photo: Vec<Vec<u8>>,
    /// BC1 seulement : les niveaux de 2 × 2 puis 1 texel de la page, en RGBA8.
    petits: Option<[Vec<u8>; 2]>,
    /// Occupation du sol (RGBA8).
    sol: Vec<u8>,
}

/// Découpe la chaîne RGBA8 d'une page (256 texels) en niveaux et compresse ceux qui doivent l'être.
fn coder(page: Page, version: u64, niveau0: &[u8], sol: Vec<u8>, bc: bool) -> PageComposee {
    let (chaine, _) = crate::toits_tuiles::mip_chain(PAGE_PX, PAGE_PX, niveau0, true);
    let mut debut = 0;
    let mut niveaux = (0..NIVEAUX).map(|k| {
        let n = PAGE_PX >> k;
        let t = &chaine[debut..debut + n * n * 4];
        debut += t.len();
        (n, t)
    });
    let photo = niveaux
        .by_ref()
        .take(if bc { NIVEAUX_BC_PAR_PAGE } else { NIVEAUX })
        .map(|(n, t)| if bc { bc1_encode(t, n, n) } else { t.to_vec() })
        .collect();
    let petits = bc.then(|| {
        let mut suivant = || niveaux.next().map_or_else(Vec::new, |(_, t)| t.to_vec());
        [suivant(), suivant()]
    });
    PageComposee {
        page,
        version,
        photo,
        petits,
        sol,
    }
}

/// Ce dont dépend le contenu d'une page et qui change en vol : quelles photos fines et quelles cartes d'occupation
/// existent autour d'elle.
fn version(detail: &Ortho, cosia: Option<&Path>, page: Page) -> u64 {
    let (x0, y0) = page.coin();
    let photo = detail.presence_autour(x0, y0, PAGE_M);
    let sol = cosia.map_or(0, |dir| {
        let env = detail.envergure();
        let indices =
            |v: f64| ((v + 0.5) / env).floor() as i64..=((v + PAGE_M - 0.5) / env).floor() as i64;
        indices(y0)
            .flat_map(|j| indices(x0).map(move |i| (i, j)))
            .enumerate()
            .filter(|(_, (i, j))| dir.join(format!("{i}_{j}.png")).exists())
            .fold(0u64, |m, (k, _)| m | 1 << (k % 32))
    });
    photo << 32 | sol
}

/// Les pages en place : pour chaque emplacement de la texture, la page qui s'y trouve et sa version.
type EnPlace = [Option<(Page, u64)>; (PAGES * PAGES) as usize];

/// Ce qu'une tâche a composé pour un centre : les seules pages à écrire.
pub struct Composition {
    centre: (f64, f64),
    pages: Vec<PageComposee>,
}

/// Compose les pages de la fenêtre centrée sur `centre` qui manquent ou dont les sources ont changé. `None` si aucune
/// photo de détail ne touche la fenêtre.
fn composer(
    photos: &Ortho,
    cosia: Option<&Path>,
    centre: (f64, f64),
    en_place: &EnPlace,
    bc: bool,
) -> Option<Composition> {
    let detail = photos.detail()?;
    let cote = COTE_M * (PX - 1) as f64 / PX as f64;
    if !photos.detail_covers(centre.0 - cote * 0.5, centre.1 - cote * 0.5, cote) {
        return None;
    }
    // Les cartes d'occupation décodées pendant cette composition : chacune couvre une centaine de pages.
    let mut tuiles = HashMap::new();
    let pages = Page::de_la_fenetre(centre)
        .filter_map(|page| {
            // La version se relève AVANT de composer : une source arrivée entre-temps fera recomposer la page.
            let v = version(detail, cosia, page);
            if en_place[page.rang()] == Some((page, v)) {
                return None;
            }
            let sol = match cosia {
                Some(dir) => {
                    let (x0, y0) = page.coin();
                    let env = detail.envergure();
                    occupation::composer(&mut tuiles, dir, env, x0, y0, PAGE_M, PAGE_SOL_PX)
                }
                None => vec![0; PAGE_SOL_PX * PAGE_SOL_PX * 4],
            };
            Some(coder(page, v, &photo_de_la_page(photos, page), sol, bc))
        })
        .collect();
    Some(Composition { centre, pages })
}

/// Le contenu de la texture torique, vu du processeur.
struct Tore {
    en_place: EnPlace,
    /// Niveaux 7 (16 texels) et 8 (8 texels) en RGBA8, disposition de la texture : de quoi les recompresser entiers.
    petits: [Vec<u8>; 2],
}

impl Default for Tore {
    fn default() -> Self {
        let niveau = |k: usize| vec![0; (PX >> k) * (PX >> k) * 4];
        Self {
            en_place: [None; (PAGES * PAGES) as usize],
            petits: [niveau(NIVEAUX_BC_PAR_PAGE), niveau(NIVEAUX_BC_PAR_PAGE + 1)],
        }
    }
}

impl Tore {
    /// Reporte des pages composées : rend les écritures à faire dans les textures `photo` et `sol`.
    fn appliquer(
        &mut self,
        pages: Vec<PageComposee>,
        photo: AssetId<Image>,
        sol: AssetId<Image>,
    ) -> Vec<Ecriture> {
        let mut ecritures = Vec::new();
        let mut petits_changes = false;
        for p in pages {
            let (colonne, ligne) = p.page.place();
            let bc = p.petits.is_some();
            for (k, data) in p.photo.into_iter().enumerate() {
                let n = PAGE_PX >> k;
                ecritures.push(rectangle(photo, k, (colonne * n, ligne * n), n, bc, data));
            }
            if let Some(petits) = p.petits {
                petits_changes = true;
                for (k, (cible, data)) in self.petits.iter_mut().zip(petits).enumerate() {
                    let niveau = NIVEAUX_BC_PAR_PAGE + k;
                    let (n, large) = (PAGE_PX >> niveau, PX >> niveau);
                    for (r, rangee) in data.chunks_exact(n * 4).enumerate() {
                        let o = ((ligne * n + r) * large + colonne * n) * 4;
                        cible[o..o + n * 4].copy_from_slice(rangee);
                    }
                }
            }
            let n = PAGE_SOL_PX;
            ecritures.push(rectangle(sol, 0, (colonne * n, ligne * n), n, false, p.sol));
            self.en_place[p.page.rang()] = Some((p.page, p.version));
        }
        if petits_changes {
            for (k, t) in self.petits.iter().enumerate() {
                let niveau = NIVEAUX_BC_PAR_PAGE + k;
                let n = PX >> niveau;
                let data = bc1_encode(t, n, n);
                ecritures.push(rectangle(photo, niveau, (0, 0), n, true, data));
            }
        }
        ecritures
    }
}

/// Écriture d'un carré de `cote` texels, en blocs BC1 ou en RGBA8.
fn rectangle(
    image: AssetId<Image>,
    niveau: usize,
    (x, y): (usize, usize),
    cote: usize,
    bc: bool,
    data: Vec<u8>,
) -> Ecriture {
    let (octets_par_rangee, rangees) = if bc {
        (cote.div_ceil(4) * 8, cote.div_ceil(4))
    } else {
        (cote * 4, cote)
    };
    // Une texture compressée se copie par blocs entiers, même sous 4 texels.
    let etendue = if bc { cote.div_ceil(4) * 4 } else { cote };
    Ecriture::new(
        image,
        niveau as u32,
        (x as u32, y as u32),
        etendue as u32,
        (octets_par_rangee as u32, rangees as u32),
        data,
    )
}

/// Les deux textures, sans contenu : les pages les remplissent avant leur première lecture.
fn textures_vierges(bc: bool) -> (Image, Image) {
    let vierge = |n: usize, niveaux: usize, format| {
        let mut im = Image::new_uninit(
            Extent3d {
                width: n as u32,
                height: n as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            format,
            RenderAssetUsages::RENDER_WORLD,
        );
        im.texture_descriptor.mip_level_count = niveaux as u32;
        im
    };
    let format = if bc {
        TextureFormat::Bc1RgbaUnormSrgb
    } else {
        TextureFormat::Rgba8UnormSrgb
    };
    (
        vierge(PX, NIVEAUX, format),
        vierge(SOL_PX, 1, TextureFormat::Rgba8Unorm),
    )
}

/// La fenêtre en service.
#[derive(Default)]
pub struct FenetreProche {
    /// Photo et occupation du sol, avec le centre (repère local) de leurs pages.
    posee: Option<((f64, f64), Handle<Image>, Handle<Image>)>,
    tore: Tore,
    /// Centre demandé en dernier, couvert ou non.
    demande: Option<(f64, f64)>,
    /// Nombre de tuiles arrivées en vol quand la fenêtre a été demandée.
    arrivees: usize,
    tache: Option<bevy::tasks::Task<Option<Composition>>>,
    photos: Option<std::sync::Weak<Ortho>>,
}

/// Fait suivre la fenêtre nette à la caméra et la reporte sur les matériaux du sol.
#[allow(clippy::too_many_arguments)]
pub fn update(
    mut etat: Local<FenetreProche>,
    args: Res<crate::Args>,
    cam: Res<crate::CameraSim>,
    terrain: Option<Res<crate::terrain::Terrain>>,
    origin: Res<RenderOrigin>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    mut ecritures: ResMut<Ecritures>,
) {
    let Some((terrain, photos)) = terrain
        .as_ref()
        .and_then(|t| Some((t, t.photos().filter(|_| !args.no_detail)?)))
    else {
        return;
    };
    // Changement de terrain : on repart de zéro.
    if etat
        .photos
        .as_ref()
        .is_none_or(|w| !std::ptr::eq(w.as_ptr(), Arc::as_ptr(photos)))
    {
        *etat = FenetreProche {
            photos: Some(Arc::downgrade(photos)),
            ..default()
        };
    }
    let bc = !crate::toits_tuiles::NO_BC.load(std::sync::atomic::Ordering::Relaxed);
    if let Some(tache) = etat.tache.as_mut()
        && let Some(composee) =
            bevy::tasks::block_on(bevy::tasks::futures_lite::future::poll_once(tache))
    {
        etat.tache = None;
        match composee {
            Some(composee) => {
                let (image, sol) = match etat.posee.take() {
                    Some((_, image, sol)) => (image, sol),
                    None => {
                        let (image, sol) = textures_vierges(bc);
                        (images.add(image), images.add(sol))
                    }
                };
                // Pages et centre changent dans la même image : les écritures partent avec le matériau.
                ecritures
                    .0
                    .extend(etat.tore.appliquer(composee.pages, image.id(), sol.id()));
                etat.posee = Some((composee.centre, image, sol));
            }
            // Plus aucune photo de détail sous la fenêtre : ses textures sont rendues.
            None => {
                etat.posee = None;
                etat.tore = Tore::default();
            }
        }
    }
    let agl = cam.pos.z - terrain.ground.height(cam.pos.x, cam.pos.y);
    let pas = |v: f64| (v / PAGE_M).round() * PAGE_M;
    let voulu = (pas(cam.pos.x), pas(cam.pos.y));
    let arrivees = crate::ign_stream::TUILES_FINES.load(std::sync::atomic::Ordering::Relaxed);
    if agl < AGL_MAX_M
        && etat.tache.is_none()
        && (etat.demande != Some(voulu) || etat.arrivees != arrivees)
    {
        etat.demande = Some(voulu);
        etat.arrivees = arrivees;
        let photos = Arc::clone(photos);
        let en_place = if args.sans_tore {
            [None; (PAGES * PAGES) as usize]
        } else {
            etat.tore.en_place
        };
        etat.tache = Some(bevy::tasks::AsyncComputeTaskPool::get().spawn(async move {
            let cosia = photos.detail().and_then(|d| {
                d.relire();
                d.dossier().map(|d| d.with_file_name(occupation::DOSSIER))
            });
            composer(&photos, cosia.as_deref(), voulu, &en_place, bc)
        }));
    }
    let (proche, tore, image, sol) = match &etat.posee {
        Some((c, image, sol)) if agl < AGL_MAX_M => (
            Vec4::new(
                (c.0 - origin.0.x) as f32,
                (origin.0.y - c.1) as f32,
                (1.0 / COTE_M) as f32,
                1.0,
            ),
            decalage(*c).extend(0.0).extend(0.0),
            Some(image.clone()),
            Some(sol.clone()),
        ),
        _ => (Vec4::ZERO, Vec4::ZERO, None, None),
    };
    let ids: Vec<_> = materials
        .iter()
        .filter(|(_, m)| {
            let e = &m.extension;
            e.proche != proche || e.proche_tore != tore || e.proche_photo != image
        })
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.proche = proche;
            m.extension.proche_tore = tore;
            m.extension.proche_photo = image.clone();
            m.extension.proche_sol = sol.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Bruit reproductible : toute erreur de position ou d'ordre se voit dans les octets.
    fn bruit(graine: i64, n: u32) -> image::RgbImage {
        let mut x = (graine as u32).wrapping_mul(2_654_435_761) | 1;
        image::RgbImage::from_fn(n, n, |_, _| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            image::Rgb([(x >> 24) as u8, (x >> 16) as u8, (x >> 8) as u8])
        })
    }

    /// Données d'essai sur disque : couche large, couche fine (`ortho-detail`) et occupation (`cosia`), tuiles de 640 m.
    struct Donnees {
        racine: PathBuf,
    }

    impl Donnees {
        fn new(nom: &str) -> Self {
            let racine =
                std::env::temp_dir().join(format!("fg-fenetre-{nom}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&racine);
            for d in ["ortho", "ortho-detail", "cosia"] {
                std::fs::create_dir_all(racine.join(d)).unwrap();
            }
            let d = Self { racine };
            std::fs::write(
                d.racine.join("ortho/origine.txt"),
                "maille=10\ncellules=640\n",
            )
            .unwrap();
            std::fs::write(
                d.racine.join("ortho-detail/origine.txt"),
                "maille=2.5\ncellules=256\n",
            )
            .unwrap();
            // La couche large ne couvre qu'une partie : le repli gris est exercé aussi.
            bruit(1, 64).save(d.racine.join("ortho/0_0.jpg")).unwrap();
            d
        }

        /// Tuile fine et son occupation.
        fn tuile(&self, i: i64, j: i64) {
            let graine = 100 + 31 * i + j;
            bruit(graine, 160)
                .save(self.racine.join(format!("ortho-detail/{i}_{j}.jpg")))
                .unwrap();
            let legende = [[166u8, 170, 183], [140, 215, 106], [18, 100, 33]];
            let b = bruit(graine + 7, 80);
            image::RgbaImage::from_fn(80, 80, |x, y| {
                let [r, g, bl] = legende[usize::from(b.get_pixel(x, y)[0]) % 3];
                image::Rgba([r, g, bl, 255])
            })
            .save(self.racine.join(format!("cosia/{i}_{j}.png")))
            .unwrap();
        }

        fn photos(&self) -> Ortho {
            Ortho::load(&self.racine.join("ortho"))
                .unwrap()
                .with_detail(Ortho::load(&self.racine.join("ortho-detail")).unwrap())
        }

        fn cosia(&self) -> PathBuf {
            self.racine.join("cosia")
        }
    }

    impl Drop for Donnees {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.racine);
        }
    }

    /// Niveaux d'une texture en mémoire, remplis par les écritures comme le ferait la carte graphique.
    struct Miroir {
        bc: bool,
        /// Par niveau : rangées de blocs (BC1) ou de texels (RGBA8).
        photo: Vec<Vec<u8>>,
        sol: Vec<u8>,
    }

    impl Miroir {
        fn new(bc: bool) -> Self {
            let photo = (0..NIVEAUX)
                .map(|k| {
                    let n = PX >> k;
                    vec![
                        0;
                        if bc {
                            n.div_ceil(4) * n.div_ceil(4) * 8
                        } else {
                            n * n * 4
                        }
                    ]
                })
                .collect();
            Self {
                bc,
                photo,
                sol: vec![0; SOL_PX * SOL_PX * 4],
            }
        }

        /// Octets utiles transférés.
        fn ecrire(&mut self, e: &Ecriture, sol: bool) -> usize {
            let (cible, n, bc) = if sol {
                (&mut self.sol, SOL_PX, false)
            } else {
                (&mut self.photo[e.niveau as usize], PX >> e.niveau, self.bc)
            };
            let (taille, pas) = if bc {
                (8, n.div_ceil(4) * 8)
            } else {
                (4, n * 4)
            };
            let cote_bloc = if bc { 4 } else { 1 };
            let (x, y) = (e.x as usize / cote_bloc, e.y as usize / cote_bloc);
            let (large, rangees) = (e.octets_par_rangee as usize, e.rangees as usize);
            assert_eq!(e.data.len(), large * rangees);
            assert_eq!(e.cote as usize / cote_bloc * taille, large);
            for (r, rangee) in e.data.chunks_exact(large).enumerate() {
                let o = (y + r) * pas + x * taille;
                cible[o..o + large].copy_from_slice(rangee);
            }
            e.data.len()
        }
    }

    /// La composition d'une fenêtre entière telle qu'avant les pages : photo à la chaîne complète et occupation.
    fn entiere(photos: &Ortho, cosia: &Path, centre: (f64, f64), bc: bool) -> (Vec<u8>, Vec<u8>) {
        let cote = COTE_M * (PX - 1) as f64 / PX as f64;
        let (x0, y0) = (centre.0 - cote * 0.5, centre.1 - cote * 0.5);
        let niveau0 = photos.chunk_niveau0(x0, y0, cote, PX, &|_, _| REPLI);
        let photo = if bc {
            crate::toits_tuiles::image_depuis_rgba(PX, PX, &niveau0, true)
                .data
                .unwrap()
        } else {
            crate::toits_tuiles::mip_chain(PX, PX, &niveau0, true).0
        };
        let sol = occupation::composer(
            &mut occupation::Tuiles::new(),
            cosia,
            photos.detail().unwrap().envergure(),
            centre.0 - COTE_M * 0.5,
            centre.1 - COTE_M * 0.5,
            COTE_M,
            SOL_PX,
        );
        (photo, sol)
    }

    /// Compare le miroir torique à la composition entière, bloc (ou texel) par bloc.
    fn comparer(
        miroir: &Miroir,
        tore: &Tore,
        photos: &Ortho,
        cosia: &Path,
        centre: (f64, f64),
        etape: &str,
    ) {
        let (photo, sol) = entiere(photos, cosia, centre, miroir.bc);
        let d = decalage(centre);
        let (du, dv) = (f64::from(d.x), f64::from(d.y));
        let tournee = |logique: &[u8], physique: &[u8], n: usize, taille: usize, quoi: &str| {
            let (dx, dy) = ((du * n as f64) as usize, (dv * n as f64) as usize);
            for r in 0..n {
                for c in 0..n {
                    let a = (r * n + c) * taille;
                    let b = (((r + dy) % n) * n + (c + dx) % n) * taille;
                    assert!(
                        logique[a..a + taille] == physique[b..b + taille],
                        "{etape}, {quoi} : case ({c}, {r}) de {n}, centre {centre:?}"
                    );
                }
            }
        };
        let mut debut = 0;
        for k in 0..NIVEAUX {
            let n = PX >> k;
            let (cases, taille) = if miroir.bc {
                (n.div_ceil(4), 8)
            } else {
                (n, 4)
            };
            let octets = cases * cases * taille;
            let logique = &photo[debut..debut + octets];
            debut += octets;
            if !miroir.bc || k < NIVEAUX_BC_PAR_PAGE {
                tournee(logique, &miroir.photo[k], cases, taille, "photo");
            }
        }
        if miroir.bc {
            // Les deux plus petits niveaux se comparent avant compression (leurs blocs mêlent quatre ou seize pages).
            let niveau0 = photos.chunk_niveau0(
                centre.0 - COTE_M * 0.5 + 0.25,
                centre.1 - COTE_M * 0.5 + 0.25,
                COTE_M - 0.5,
                PX,
                &|_, _| REPLI,
            );
            let chaine = crate::toits_tuiles::mip_chain(PX, PX, &niveau0, true).0;
            let mut debut: usize = (0..NIVEAUX_BC_PAR_PAGE)
                .map(|k| (PX >> k) * (PX >> k) * 4)
                .sum();
            for (k, petit) in tore.petits.iter().enumerate() {
                let n = PX >> (NIVEAUX_BC_PAR_PAGE + k);
                tournee(
                    &chaine[debut..debut + n * n * 4],
                    petit,
                    n,
                    4,
                    "petit niveau",
                );
                debut += n * n * 4;
                // Et la texture porte bien leur compression.
                assert_eq!(
                    miroir.photo[NIVEAUX_BC_PAR_PAGE + k],
                    bc1_encode(petit, n, n)
                );
            }
        }
        tournee(&sol, &miroir.sol, SOL_PX, 4, "occupation");
    }

    struct Banc {
        tore: Tore,
        miroir: Miroir,
    }

    impl Banc {
        fn new(bc: bool) -> Self {
            Self {
                tore: Tore::default(),
                miroir: Miroir::new(bc),
            }
        }

        /// Avance la fenêtre ; rend le nombre de pages composées et les octets utiles écrits.
        fn aller(&mut self, photos: &Ortho, cosia: &Path, centre: (f64, f64)) -> (usize, usize) {
            photos.detail().unwrap().relire();
            let compo = composer(
                photos,
                Some(cosia),
                centre,
                &self.tore.en_place,
                self.miroir.bc,
            )
            .expect("fenêtre couverte");
            let pages = compo.pages.len();
            let id = |n: u128| AssetId::<Image>::Uuid {
                uuid: bevy::asset::uuid::Uuid::from_u128(n),
            };
            let mut octets = 0;
            for e in self.tore.appliquer(compo.pages, id(1), id(2)) {
                octets += self.miroir.ecrire(&e, e.image == id(2));
            }
            (pages, octets)
        }
    }

    #[test]
    fn la_fenetre_torique_egale_la_fenetre_recomposee_en_entier() {
        let donnees = Donnees::new("tore");
        // Tuiles de 640 m autour de l'origine, des deux côtés (coordonnées négatives), avec un trou en (1, 0).
        for (i, j) in [(-1, -1), (0, -1), (-1, 0), (0, 0), (1, 1), (-2, 0)] {
            donnees.tuile(i, j);
        }
        let photos = donnees.photos();
        let cosia = donnees.cosia();
        for bc in [true, false] {
            let mut banc = Banc::new(bc);
            assert_eq!(banc.aller(&photos, &cosia, (0.0, 0.0)).0, 64);
            comparer(
                &banc.miroir,
                &banc.tore,
                &photos,
                &cosia,
                (0.0, 0.0),
                "départ",
            );
            assert_eq!(banc.aller(&photos, &cosia, (0.0, 0.0)), (0, 0));
            // Un pas sur un axe, sur les deux, en coordonnées négatives, quatre pages d'un coup.
            for (centre, pages) in [
                ((128.0, 0.0), 8),
                ((0.0, -128.0), 15),
                ((-384.0, -256.0), 8 * 3 + 8 - 3),
                ((128.0, -256.0), 32),
            ] {
                assert_eq!(banc.aller(&photos, &cosia, centre).0, pages, "{centre:?}");
            }
            comparer(
                &banc.miroir,
                &banc.tore,
                &photos,
                &cosia,
                (128.0, -256.0),
                "après déplacements",
            );
            // Saut hors de la fenêtre : tout est neuf.
            assert_eq!(banc.aller(&photos, &cosia, (-1152.0, 256.0)).0, 64);
            comparer(
                &banc.miroir,
                &banc.tore,
                &photos,
                &cosia,
                (-1152.0, 256.0),
                "après un saut",
            );
        }
    }

    #[test]
    fn une_tuile_arrivee_ne_recompose_que_les_pages_qu_elle_touche() {
        let donnees = Donnees::new("arrivee");
        for (i, j) in [(-1, -1), (0, -1), (-1, 0)] {
            donnees.tuile(i, j);
        }
        let photos = donnees.photos();
        let cosia = donnees.cosia();
        let mut banc = Banc::new(true);
        banc.aller(&photos, &cosia, (0.0, 0.0));
        // Une tuile loin de la fenêtre : rien à refaire.
        donnees.tuile(5, 5);
        assert_eq!(banc.aller(&photos, &cosia, (0.0, 0.0)), (0, 0));
        // La tuile manquante au nord-est : ses 16 pages, plus celles à moins de 60 m d'elle (le fondu change).
        donnees.tuile(0, 0);
        let (pages, _) = banc.aller(&photos, &cosia, (0.0, 0.0));
        assert_eq!(pages, 16 + 4 + 4 + 1);
        comparer(
            &banc.miroir,
            &banc.tore,
            &photos,
            &cosia,
            (0.0, 0.0),
            "tuile tardive",
        );
    }

    #[test]
    fn les_places_des_pages_et_le_decalage_concordent() {
        for centre in [(0.0, 0.0), (128.0, -384.0), (-99_968.0, 70_016.0)] {
            let d = decalage(centre);
            let pages: Vec<Page> = Page::de_la_fenetre(centre).collect();
            assert_eq!(pages.len(), 64);
            let mut places: Vec<usize> = pages.iter().map(|p| p.rang()).collect();
            places.sort_unstable();
            assert!(places.iter().enumerate().all(|(k, &p)| k == p));
            // La page du coin nord-ouest de la fenêtre commence au décalage.
            let nord_ouest = pages[56];
            assert_eq!(
                nord_ouest.coin(),
                (centre.0 - 512.0, centre.1 + 384.0),
                "{centre:?}"
            );
            let (colonne, ligne) = nord_ouest.place();
            assert_eq!(d, Vec2::new(colonne as f32 / 8.0, ligne as f32 / 8.0));
        }
    }

    #[test]
    fn hors_de_toute_photo_fine_il_n_y_a_pas_de_fenetre() {
        let donnees = Donnees::new("vide");
        donnees.tuile(0, 0);
        let photos = donnees.photos();
        let vide = [None; 64];
        assert!(composer(&photos, None, (50_048.0, 0.0), &vide, true).is_none());
    }

    /// Mesure (processeur, profil de test) : un pas de 128 m contre la composition entière. Lancer avec `--nocapture`.
    #[test]
    fn mesure_d_un_pas_de_128_m() {
        use std::time::Instant;
        let donnees = Donnees::new("mesure");
        for j in -2..=1 {
            for i in -2..=2 {
                donnees.tuile(i, j);
            }
        }
        let photos = donnees.photos();
        let cosia = donnees.cosia();
        let mut banc = Banc::new(true);
        // Une première passe décode les photos : elle ne compte pas.
        let (_, octets_tout) = banc.aller(&photos, &cosia, (0.0, 0.0));
        let mut neuf = Banc::new(true);
        let debut = Instant::now();
        neuf.aller(&photos, &cosia, (0.0, 0.0));
        let toutes_les_pages = debut.elapsed();
        let debut = Instant::now();
        for _ in 0..3 {
            std::hint::black_box(entiere(&photos, &cosia, (128.0, 0.0), true));
        }
        let avant = debut.elapsed() / 3;
        let mut apres = std::time::Duration::ZERO;
        let mut un_axe = 0;
        for k in 1..=3 {
            let debut = Instant::now();
            let (pages, octets) = banc.aller(&photos, &cosia, (128.0 * f64::from(k), 0.0));
            apres += debut.elapsed();
            assert_eq!(pages, 8);
            un_axe = octets;
        }
        let apres = apres / 3;
        let debut = Instant::now();
        let (pages, deux_axes) = banc.aller(&photos, &cosia, (512.0, 128.0));
        let diagonale = debut.elapsed();
        assert_eq!(pages, 15);
        // 8 pages : photo BC1 (43 688 octets chacune) et occupation (65 536), plus les deux petits niveaux (160).
        assert_eq!(un_axe, 8 * (43_688 + 65_536) + 160);
        assert_eq!(deux_axes, 15 * (43_688 + 65_536) + 160);
        eprintln!(
            "fenêtre entière : {avant:?} ; 64 pages : {toutes_les_pages:?} ; pas sur un axe : {apres:?} ; \
             en diagonale : {diagonale:?} ; \
             octets : {octets_tout} au départ, {un_axe} par pas, {deux_axes} en diagonale"
        );
    }
}
