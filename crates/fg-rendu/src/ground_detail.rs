//! Détail fin du sol : matériau étendu qui ajoute, par shader (`ground_detail.wesl`), des détails plus fins que la photo
//! aérienne (herbe, sillons, mottes, gravillons), sans aucune texture en plus. La photo reste la source de couleur et de
//! classe de sol ; le détail est multiplicatif, s'efface avec la distance et s'éteint octave par octave quand il serait
//! plus fin qu'un pixel. `--sans-micro` le coupe. C'est aussi le point d'entrée des futurs packs de textures PBR.

use fg_sim::fg_zone::parcelles;
use std::sync::Arc;

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
};
use fg_sim::{
    fg_base::DVec3,
    fg_zone::sols::{CarteSols, Nature, Sol, Trace},
};

use crate::RenderOrigin;

/// Force par défaut du détail (1 = amplitude nominale du shader) et distances (m) où il s'efface.
pub const DEFAULT_STRENGTH: f32 = 2.0;
pub const FADE_START_M: f32 = 70.0;
pub const FADE_END_M: f32 = 320.0;
/// Force par défaut de l'ombrage de relief. NON VÉRIFIÉ : valeur d'essai, lisible sans caricature.
pub const DEFAULT_RELIEF: f32 = 0.6;
/// Borne de la force : le facteur de lumière vaut au pire 1 − 0,5 x force, jamais négatif (2,5 donnait des taches noires).
pub const MAX_RELIEF: f32 = 1.6;

/// Direction du soleil pour le shader : (est, nord) horizontal, de longueur 1 − sin(hauteur), d'après la direction de rendu
/// (x est, y haut, z sud). Nulle si le soleil est au zénith ou sous l'horizon.
pub fn sun_vec(dir: Vec3) -> Vec4 {
    let h = Vec2::new(dir.x, -dir.z);
    let len = h.length();
    if len < 1e-4 || dir.y <= 0.0 {
        return Vec4::ZERO;
    }
    let k = 1.0 - dir.y.clamp(0.0, 1.0);
    Vec4::new(h.x / len * k, h.y / len * k, 0.0, 0.0)
}

/// Période (m) à laquelle l'origine de rendu est ramenée pour le bruit : assez grande pour ne rien répéter de visible,
/// assez petite pour que les nombres flottants du shader restent précis.
const ORIGIN_PERIOD: f64 = 8192.0;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct GroundDetail {
    /// x : force (0 = coupé), y : début du fondu (m), z : fin du fondu (m), w : réservé.
    #[uniform(100)]
    pub tune: Vec4,
    /// xy : origine de rendu en repère local (m, est puis nord) modulo [`ORIGIN_PERIOD`], zw : réservé.
    #[uniform(100)]
    pub origin: Vec4,
    /// xy : direction horizontale du soleil (est, nord) de longueur 1 − sin(hauteur) ; zw : réservé.
    #[uniform(100)]
    pub sun: Vec4,
    /// x : force du détail des textures libres (0 = coupé) ; y, z, w : 1 si la texture d'herbe, de terre ou de sol imperméable
    /// est présente (une texture absente est remplacée par du blanc par Bevy : le shader doit l'ignorer).
    #[uniform(100)]
    pub extra: Vec4,
    /// x : 1 si la photo du morceau est une couche du tableau `photos`, 0 sinon ; yzw : réservés.
    #[uniform(100)]
    pub photo: Vec4,
    /// x : 1 si la texture roche alpine est présente, y : 1 si la texture neige/glacier est présente.
    #[uniform(100)]
    pub alpine: Vec4,
    /// Carte des ombres de nuages : xy centre en repère de rendu (x, z), z : 1 / côté, w : force (0 = aucune).
    #[uniform(100)]
    pub cloud: Vec4,
    /// Bande en herbe : xy milieu en repère de rendu (x, z), zw : direction de son axe.
    #[uniform(100)]
    pub piste: Vec4,
    /// x : demi-longueur, y : demi-largeur, z : passage de tondeuse (m), w : marge de la plateforme (m), 0 sans bande.
    #[uniform(100)]
    pub piste_dim: Vec4,
    /// Appareils imprimés sur la photo aérienne, à effacer : xy position (x, z) de rendu, z rayon (0 : case libre).
    #[uniform(100)]
    pub gommes: [Vec4; GOMMES],
    #[texture(112)]
    #[sampler(113)]
    pub ombre: Handle<Image>,
    /// Herbe fabriquée par le jeu (`fg_zone::matieres`), pour les sols verts.
    #[texture(101)]
    #[sampler(102)]
    pub grass: Option<Handle<Image>>,
    /// Terre fabriquée, pour les sols nus et les chemins.
    #[texture(103)]
    pub soil: Option<Handle<Image>>,
    /// Enrobé fabriqué, pour les routes et surfaces grises.
    #[texture(104)]
    pub paved: Option<Handle<Image>>,
    /// Reliefs des matières (normale OpenGL en RVB, hauteur en alpha, linéaires) ; elles partagent le sampler de l'herbe.
    #[texture(105)]
    pub grass_normal: Option<Handle<Image>>,
    #[texture(106)]
    pub soil_normal: Option<Handle<Image>>,
    #[texture(107)]
    pub paved_normal: Option<Handle<Image>>,
    /// Gravier fabriqué et son relief, pour les routes empierrées et les chemins.
    #[texture(117)]
    pub gravel: Option<Handle<Image>>,
    #[texture(118)]
    pub gravel_normal: Option<Handle<Image>>,

    /// Photos aériennes des morceaux lointains : tableau de textures BC1 de même taille, une couche par morceau (indice porté par
    /// la seconde coordonnée de texture du sommet), son propre échantillonneur (bords tenus, pas de répétition).
    #[texture(108, dimension = "2d_array")]
    #[sampler(109)]
    pub photos: Option<Handle<Image>>,
    /// Roche alpine calcaire/granit générée (`assets/textures/gen/roche_falaise_alpes.jpg`), projetée en triplanaire sur pentes fortes.
    #[texture(110)]
    pub rock: Option<Handle<Image>>,
    /// Neige soufflée / névé alpin généré (`assets/textures/gen/neige_glacier_alpes.jpg`), au-dessus de 1950 m.
    #[texture(111)]
    pub snow: Option<Handle<Image>>,
    /// xy : centre de la photo fine en repère de rendu (x, z), z : 1 / côté, w : 1 si elle est présente.
    #[uniform(100)]
    pub fin: Vec4,
    /// Photo aérienne à 25 cm autour du terrain : seuls ses détails s'ajoutent à la photo du morceau.
    #[texture(114)]
    pub fine: Option<Handle<Image>>,
    /// x : 1 si les cartes des revêtements sont là (même emprise que la photo fine).
    #[uniform(100)]
    pub revet: Vec4,
    /// Carte des champs : xy décalage en repère de rendu (x, z), z : 1 / côté, w : 1 si elle est là.
    #[uniform(100)]
    pub parc: Vec4,
    /// Par famille de culture ([`parcelles::Culture`]) : couleur du mois (linéaire) et motif.
    #[uniform(100)]
    pub cultures: [Vec4; parcelles::CULTURES],
    #[texture(119)]
    pub parcelles: Option<Handle<Image>>,
    /// Distances signées aux bords des revêtements (voir `fg_zone::sols`).
    #[texture(115)]
    pub sols: Option<Handle<Image>>,
    /// Couleur propre des revêtements, tirée de la photo fine ; alpha 0 loin d'eux.
    #[texture(116)]
    pub teintes: Option<Handle<Image>>,
    /// Fenêtre nette sous la caméra ([`FenetreProche`]) : xy centre en repère de rendu (x, z), z : 1 / côté, w : présente.
    #[uniform(100)]
    pub proche: Vec4,
    #[texture(120)]
    pub proche_photo: Option<Handle<Image>>,
    /// Occupation du sol de la même fenêtre (voir [`crate::occupation`]).
    #[texture(121)]
    pub proche_sol: Option<Handle<Image>>,
}

/// Couleur (sRGB) et normale (linéaire) d'une matière de sol.
#[derive(Clone, Debug)]
pub struct GroundTexture {
    pub color: Handle<Image>,
    pub normal: Handle<Image>,
}

/// Côté (texels) des matières fabriquées : environ 1 mm par texel.
const MATIERE_PX: usize = 1024;

/// Fabrique les quatre matières et les met dans les textures du jeu (BC1 et mipmaps pour la couleur).
pub fn fabriquer_matieres(images: &mut Assets<Image>) -> [Option<GroundTexture>; 4] {
    fg_sim::fg_zone::matieres::toutes(MATIERE_PX).map(|m| {
        let image =
            |data: &[u8], srgb| crate::toits_tuiles::image_depuis_rgba(m.n, m.n, data, srgb);
        Some(GroundTexture {
            color: images.add(image(&m.couleur, true)),
            normal: images.add(image(&m.relief, false)),
        })
    })
}

impl Default for GroundDetail {
    fn default() -> Self {
        Self::new(DEFAULT_STRENGTH, DVec3::ZERO)
    }
}

impl GroundDetail {
    pub fn new(strength: f32, origin: DVec3) -> Self {
        Self {
            tune: Vec4::new(strength, FADE_START_M, FADE_END_M, DEFAULT_RELIEF),
            origin: origin_vec(origin),
            sun: Vec4::ZERO,
            extra: Vec4::ZERO,
            photo: Vec4::ZERO,
            alpine: Vec4::ZERO,
            cloud: Vec4::ZERO,
            piste: Vec4::ZERO,
            piste_dim: Vec4::ZERO,
            gommes: [Vec4::ZERO; GOMMES],
            ombre: crate::ombres::CARTE,
            grass: None,
            soil: None,
            paved: None,
            grass_normal: None,
            soil_normal: None,
            paved_normal: None,
            gravel: None,
            gravel_normal: None,
            photos: None,
            rock: None,
            snow: None,
            fin: Vec4::ZERO,
            fine: None,
            revet: Vec4::ZERO,
            parc: Vec4::ZERO,
            cultures: [Vec4::ZERO; parcelles::CULTURES],
            parcelles: None,
            sols: None,
            teintes: None,
            proche: Vec4::ZERO,
            proche_photo: None,
            proche_sol: None,
        }
    }

    /// Ajoute les matières de sol (herbe, terre, enrobé, gravier) avec la force `strength` (0 à 2) ; une matière absente
    /// est ignorée par le shader.
    pub fn with_textures(mut self, matieres: [Option<GroundTexture>; 4], strength: f32) -> Self {
        let presence = |k: usize| f32::from(u8::from(matieres[k].is_some()));
        self.extra = Vec4::new(
            strength.clamp(0.0, 2.0),
            presence(0),
            presence(1),
            presence(2),
        );
        self.alpine.z = presence(3);
        let split = |t: Option<GroundTexture>| match t {
            Some(t) => (Some(t.color), Some(t.normal)),
            None => (None, None),
        };
        let [grass, soil, paved, gravel] = matieres;
        (self.grass, self.grass_normal) = split(grass);
        (self.soil, self.soil_normal) = split(soil);
        (self.paved, self.paved_normal) = split(paved);
        (self.gravel, self.gravel_normal) = split(gravel);
        self
    }

    /// Force de l'ombrage de relief (0 = coupé).
    pub fn with_relief(mut self, relief: f32) -> Self {
        self.tune.w = relief.clamp(0.0, MAX_RELIEF);
        self
    }

    /// Branche les textures PBR générées de roche alpine (triplanaire) et de neige/glacier d'altitude.
    pub fn with_alpine(mut self, rock: Option<Handle<Image>>, snow: Option<Handle<Image>>) -> Self {
        self.alpine.x = f32::from(u8::from(rock.is_some()));
        self.alpine.y = f32::from(u8::from(snow.is_some()));
        self.rock = rock;
        self.snow = snow;
        self
    }
}

impl MaterialExtension for GroundDetail {
    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/ground_detail.wesl".into()
    }
}

/// Matériau du sol : `StandardMaterial` (photo, éclairage cuit) plus le détail fin.
pub type GroundMaterial = ExtendedMaterial<StandardMaterial, GroundDetail>;

/// Origine de rendu ramenée modulo la période du bruit (le bruit est calculé en repère local : il ne saute pas quand
/// l'origine flottante du rendu est recentrée).
pub fn origin_vec(origin: DVec3) -> Vec4 {
    Vec4::new(
        origin.x.rem_euclid(ORIGIN_PERIOD) as f32,
        origin.y.rem_euclid(ORIGIN_PERIOD) as f32,
        0.0,
        0.0,
    )
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "ground_detail.wesl");
    app.add_plugins(MaterialPlugin::<GroundMaterial>::default());
}

/// Met à jour la direction du soleil dans tous les matériaux du sol quand le soleil change.
pub fn update_sun(
    sun: Res<crate::sky::SunState>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    mut last: Local<Option<Vec4>>,
) {
    if !sun.is_changed() {
        return;
    }
    let v = sun_vec(sun.dir);
    // Réécrire un matériau le fait ré-extraire et ré-uniformiser côté rendu, et chaque morceau photographié a le sien (228 en
    // tout) : `SunState` est réécrit à chaque image, mais le soleil ne bouge que de 0,25° par minute. On ne touche aux
    // matériaux que si la direction a vraiment changé (mesuré : 14 ms par image avec les photos, contre 5 ms sans).
    if !sun_moved(*last, v) {
        return;
    }
    *last = Some(v);
    let ids: Vec<_> = materials.ids().collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.sun = v;
        }
    }
}

/// Écart au-dessous duquel la direction du soleil du shader est jugée inchangée (≈ 0,1° de hauteur).
const SUN_EPSILON: f32 = 0.002;

/// Vrai si le soleil a assez bougé (ou n'a jamais été posé) pour réécrire les matériaux.
fn sun_moved(last: Option<Vec4>, new: Vec4) -> bool {
    last.is_none_or(|l| (l - new).abs().max_element() >= SUN_EPSILON)
}

/// La photo fine du terrain de départ, centrée sur l'origine du repère local.
#[derive(Resource)]
pub struct PhotoFine(Handle<Image>);

impl PhotoFine {
    pub fn handle(&self) -> &Handle<Image> {
        &self.0
    }
}

/// Les revêtements autour du terrain : la carte (pour l'herbe) et ses deux textures (pour le sol).
#[derive(Resource)]
pub struct SolsRevetus {
    pub carte: Arc<CarteSols>,
    distances: Handle<Image>,
    teintes: Handle<Image>,
}

impl SolsRevetus {
    /// Carte des distances aux revêtements (voir `CarteSols`).
    pub fn distances(&self) -> &Handle<Image> {
        &self.distances
    }
}

/// Texels de la carte des distances (0,5 m) et de celle des teintes (1 m).
const DISTANCES_PX: usize = 2048;
const TEINTES_PX: usize = 1024;

/// Aires revêtues des fiches, en repère local.
fn aires_de_la_fiche(ident: &str, site: (f64, f64)) -> Vec<Sol> {
    let Some(fiche) = crate::aerodrome::charger(ident) else {
        return Vec::new();
    };
    fiche
        .aires
        .iter()
        .filter(|a| a.0 == "asphalte")
        .map(|(_, contour)| Sol {
            nature: Nature::Asphalte,
            trace: Trace::Aire(
                contour
                    .iter()
                    .map(|p| {
                        let (x, y) = crate::monde_stream::local_site(site, p.0, p.1);
                        [x, y]
                    })
                    .collect(),
            ),
        })
        .collect()
}

/// Cartes à plat (sans mipmaps : le shader les efface avant qu'un pixel couvre deux texels).
fn texture_plate(n: usize, data: Vec<u8>, format: TextureFormat) -> Image {
    Image::new(
        Extent3d {
            width: n as u32,
            height: n as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        format,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Moyenne par blocs de la photo, en linéaire, à `m` texels de côté.
fn reduire(photo: &image::RgbaImage, m: usize) -> Vec<[f32; 3]> {
    let (w, h) = (photo.width() as usize, photo.height() as usize);
    let lineaire: [f32; 256] = std::array::from_fn(|v| {
        let c = v as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    let mut somme = vec![[0.0f32; 4]; m * m];
    for (x, y, p) in photo.enumerate_pixels() {
        let s = &mut somme[(y as usize * m / h) * m + x as usize * m / w];
        for c in 0..3 {
            s[c] += lineaire[p[c] as usize];
        }
        s[3] += 1.0;
    }
    somme
        .iter()
        .map(|s| [s[0], s[1], s[2]].map(|v| v / s[3].max(1.0)))
        .collect()
}

fn srgb8(v: f32) -> u8 {
    let c = v.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// Charge la photo fine à côté des photos du terrain, si elle a été téléchargée, et les revêtements qui vont avec.
pub fn charger_fine(
    mut commands: Commands,
    args: Res<crate::Args>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.remove_resource::<PhotoFine>();
    commands.remove_resource::<SolsRevetus>();
    let Some(dir) = args.lancement.lyon.as_ref().filter(|_| !args.no_detail) else {
        return;
    };
    let dir = std::path::Path::new(dir);
    let chemin = dir.with_file_name("ortho-fine").join("site.jpg");
    let Ok(photo) = image::open(chemin) else {
        return;
    };
    let photo = photo.to_rgba8();
    let (w, h) = (photo.width() as usize, photo.height() as usize);
    commands.insert_resource(PhotoFine(images.add(
        crate::toits_tuiles::image_depuis_rgba(w, h, photo.as_raw(), true),
    )));

    // La base topographique (si elle couvre le terrain), plus ce que la fiche a relevé.
    let mut sols = fg_sim::fg_zone::sols::lire(&dir.with_file_name("sols")).unwrap_or_default();
    if let Some((ident, lat, lon)) = args.lancement.stream_site.as_ref() {
        sols.extend(aires_de_la_fiche(ident, (*lat, *lon)));
    }
    if sols.is_empty() {
        return;
    }
    let carte = CarteSols::cuire(&sols, crate::ign_stream::FINE_COTE_M, DISTANCES_PX);
    let teintes: Vec<u8> = carte
        .teintes(&reduire(&photo, TEINTES_PX), TEINTES_PX)
        .iter()
        .flat_map(|t| [srgb8(t[0]), srgb8(t[1]), srgb8(t[2]), (t[3] * 255.0) as u8])
        .collect();
    let distances = images.add(texture_plate(
        DISTANCES_PX,
        carte.distances.clone(),
        TextureFormat::Rgba8Unorm,
    ));
    let teintes = images.add(texture_plate(
        TEINTES_PX,
        teintes,
        TextureFormat::Rgba8UnormSrgb,
    ));
    commands.insert_resource(SolsRevetus {
        carte: Arc::new(carte),
        distances,
        teintes,
    });
}

/// Reporte la photo fine et les revêtements sur les matériaux du sol qui ne les ont pas encore (morceaux nouveaux,
/// rendu recentré).
pub fn update_fine(
    fine: Option<Res<PhotoFine>>,
    sols: Option<Res<SolsRevetus>>,
    origin: Res<RenderOrigin>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    let Some(fine) = fine else { return };
    let fin = Vec4::new(
        -origin.0.x as f32,
        origin.0.y as f32,
        (1.0 / crate::ign_stream::FINE_COTE_M) as f32,
        1.0,
    );
    let distances = sols.as_ref().map(|s| s.distances.clone());
    let teintes = sols.as_ref().map(|s| s.teintes.clone());
    let revet = Vec4::new(f32::from(u8::from(sols.is_some())), 0.0, 0.0, 0.0);
    let ids: Vec<_> = materials
        .iter()
        .filter(|(_, m)| {
            let e = &m.extension;
            e.fin != fin || e.fine.as_ref() != Some(&fine.0) || e.sols != distances
        })
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.fin = fin;
            m.extension.fine = Some(fine.0.clone());
            m.extension.revet = revet;
            m.extension.sols = distances.clone();
            m.extension.teintes = teintes.clone();
        }
    }
}

/// Côté (m) et texels de la fenêtre nette qui suit la caméra (50 cm par texel, la finesse des photos de détail).
const PROCHE_COTE_M: f64 = 1024.0;
const PROCHE_PX: usize = 2048;
/// Texels de l'occupation du sol sur la même fenêtre : 1 m, la finesse de ses tuiles.
const PROCHE_SOL_PX: usize = 1024;
/// Le centre de la fenêtre avance par pas de cette longueur (m).
const PROCHE_PAS_M: f64 = 128.0;
/// Au-dessus de cette hauteur (m), un texel de la photo du morceau couvre moins d'un pixel : la fenêtre ne sert plus.
const PROCHE_AGL_M: f64 = 600.0;

/// La photo à 50 cm autour de la caméra, recomposée quand elle avance. La photo d'un morceau de terrain proche n'a qu'un
/// texel par mètre ; la fenêtre rend au sol la finesse des photos téléchargées, pour moins de 3 Mo de mémoire graphique.
#[derive(Default)]
pub struct FenetreProche {
    /// Centre (repère local), photo et occupation du sol en service.
    posee: Option<((f64, f64), Handle<Image>, Handle<Image>)>,
    /// Centre demandé en dernier, couvert ou non.
    demande: Option<(f64, f64)>,
    /// Nombre de tuiles arrivées en vol quand la fenêtre a été demandée.
    arrivees: usize,
    tache: Option<bevy::tasks::Task<((f64, f64), Option<(Image, Image)>)>>,
    photos: Option<std::sync::Weak<crate::ortho::Ortho>>,
}

/// Photo et occupation du sol de la fenêtre centrée sur `centre`, `None` si aucune photo de détail ne la touche. La couleur ne sert qu'à en
/// tirer le détail : hors couverture, un gris uni n'ajoute rien.
fn composer_fenetre(photos: &crate::ortho::Ortho, centre: (f64, f64)) -> Option<(Image, Image)> {
    let detail = photos.detail()?;
    detail.relire();
    // Les texels de la texture sont calés sur les bords : un côté raccourci d'un texel met leurs centres à leur place.
    let cote = PROCHE_COTE_M * (PROCHE_PX - 1) as f64 / PROCHE_PX as f64;
    let (x0, y0) = (centre.0 - cote * 0.5, centre.1 - cote * 0.5);
    photos.detail_covers(x0, y0, cote).then(|| {
        let chaine = photos.chunk_texture(x0, y0, cote, PROCHE_PX, &|_, _| [0.35, 0.37, 0.3]);
        let photo = crate::toits_tuiles::image_depuis_rgba(
            PROCHE_PX,
            PROCHE_PX,
            &chaine[..PROCHE_PX * PROCHE_PX * 4],
            true,
        );
        let poids = match detail.dossier() {
            Some(d) => crate::occupation::composer(
                &d.with_file_name(crate::occupation::DOSSIER),
                detail.envergure(),
                centre.0 - PROCHE_COTE_M * 0.5,
                centre.1 - PROCHE_COTE_M * 0.5,
                PROCHE_COTE_M,
                PROCHE_SOL_PX,
            ),
            None => vec![0; PROCHE_SOL_PX * PROCHE_SOL_PX * 4],
        };
        let sol = texture_plate(PROCHE_SOL_PX, poids, TextureFormat::Rgba8Unorm);
        (photo, sol)
    })
}

/// Fait suivre la fenêtre nette à la caméra et la reporte sur les matériaux du sol.
pub fn update_proche(
    mut etat: Local<FenetreProche>,
    args: Res<crate::Args>,
    cam: Res<crate::CameraSim>,
    terrain: Option<Res<crate::terrain::Terrain>>,
    origin: Res<RenderOrigin>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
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
    if let Some(tache) = etat.tache.as_mut()
        && let Some((centre, image)) =
            bevy::tasks::block_on(bevy::tasks::futures_lite::future::poll_once(tache))
    {
        etat.tache = None;
        etat.posee = image.map(|(photo, sol)| (centre, images.add(photo), images.add(sol)));
    }
    let agl = cam.pos.z - terrain.ground.height(cam.pos.x, cam.pos.y);
    let pas = |v: f64| (v / PROCHE_PAS_M).round() * PROCHE_PAS_M;
    let voulu = (pas(cam.pos.x), pas(cam.pos.y));
    let arrivees = crate::ign_stream::TUILES_FINES.load(std::sync::atomic::Ordering::Relaxed);
    if agl < PROCHE_AGL_M
        && etat.tache.is_none()
        && (etat.demande != Some(voulu) || etat.arrivees != arrivees)
    {
        etat.demande = Some(voulu);
        etat.arrivees = arrivees;
        let photos = Arc::clone(photos);
        etat.tache = Some(
            bevy::tasks::AsyncComputeTaskPool::get()
                .spawn(async move { (voulu, composer_fenetre(&photos, voulu)) }),
        );
    }
    let (proche, image, sol) = match &etat.posee {
        Some((c, image, sol)) if agl < PROCHE_AGL_M => (
            Vec4::new(
                (c.0 - origin.0.x) as f32,
                (origin.0.y - c.1) as f32,
                (1.0 / PROCHE_COTE_M) as f32,
                1.0,
            ),
            Some(image.clone()),
            Some(sol.clone()),
        ),
        _ => (Vec4::ZERO, None, None),
    };
    let ids: Vec<_> = materials
        .iter()
        .filter(|(_, m)| m.extension.proche != proche || m.extension.proche_photo != image)
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.proche = proche;
            m.extension.proche_photo = image.clone();
            m.extension.proche_sol = sol.clone();
        }
    }
}

/// Côté (m) et cases de la carte des champs : 4 m par case sur 16 km autour du terrain (32 Mio, deux octets par case).
pub const PARCELLES_COTE_M: f64 = 16_384.0;
const PARCELLES_PX: usize = 4_096;

/// Les champs du terrain en service : la carte sur la carte graphique, les cultures du mois, et la carte en mémoire pour
/// ce qui pousse ou chauffe dessus.
#[derive(Resource, Clone)]
pub struct Champs {
    pub image: Handle<Image>,
    pub cultures: [Vec4; parcelles::CULTURES],
    /// Par famille : hauteur (m), largeur des brins, écart entre rangs (m) de la plante debout.
    pub plantes: [Vec4; parcelles::CULTURES],
    pub carte: Arc<parcelles::CarteParcelles>,
}

/// Les cartes des champs, calculées en tâche de fond : la fine pour la carte graphique, la grossière (16 m) gardée en
/// mémoire.
pub struct CartesChamps {
    fine: parcelles::CarteParcelles,
    pub grossiere: parcelles::CarteParcelles,
    pub nombre: usize,
}

/// `None` sans parcelle.
pub fn cuire_champs(liste: &[parcelles::Parcelle]) -> Option<CartesChamps> {
    if liste.is_empty() {
        return None;
    }
    Some(CartesChamps {
        fine: parcelles::CarteParcelles::new(liste, PARCELLES_COTE_M, PARCELLES_PX),
        grossiere: parcelles::CarteParcelles::new(liste, PARCELLES_COTE_M, PARCELLES_PX / 4),
        nombre: liste.len(),
    })
}

/// Envoie la carte à la carte graphique avec l'apparence des cultures au mois `mois`.
pub fn installer_champs(cartes: CartesChamps, mois: u32, images: &mut Assets<Image>) -> Champs {
    let cultures = std::array::from_fn(|k| {
        let (c, motif) = parcelles::apparence(parcelles::Culture::de_code(k as u8), mois);
        Vec4::new(c[0], c[1], c[2], f32::from(motif as u8))
    });
    let plantes = std::array::from_fn(|k| {
        let [h, largeur, rang] = parcelles::plante(parcelles::Culture::de_code(k as u8), mois);
        Vec4::new(h, largeur, rang, 0.0)
    });
    let image = images.add(texture_plate(
        cartes.fine.n,
        cartes.fine.donnees,
        TextureFormat::Rg8Unorm,
    ));
    Champs {
        image,
        cultures,
        plantes,
        carte: Arc::new(cartes.grossiere),
    }
}

/// Reporte la carte des champs sur les matériaux du sol qui ne l'ont pas encore.
pub fn update_champs(
    champs: Option<Res<Champs>>,
    origin: Res<RenderOrigin>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    let Some(champs) = champs else { return };
    let parc = Vec4::new(
        -origin.0.x as f32,
        origin.0.y as f32,
        (1.0 / PARCELLES_COTE_M) as f32,
        1.0,
    );
    let ids: Vec<_> = materials
        .iter()
        .filter(|(_, m)| {
            let e = &m.extension;
            e.parc != parc || e.parcelles.as_ref() != Some(&champs.image)
        })
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.parc = parc;
            m.extension.cultures = champs.cultures;
            m.extension.parcelles = Some(champs.image.clone());
        }
    }
}

/// Largeur d'un passage de tondeuse (m). Valeur d'habillage.
const PASSAGE_M: f32 = 4.0;
/// Marge de la plateforme autour de la bande (m) : hangars, parkings et abords, jamais labourés.
const PLATEFORME_M: f32 = 150.0;

/// Nombre d'appareils de la photo aérienne que le sol sait effacer.
pub const GOMMES: usize = 8;
/// Rayon effacé autour d'un appareil (m) : demi-envergure d'un planeur, flou de la photo compris.
const GOMME_M: f32 = 11.0;

/// La bande en herbe du terrain de départ, en repère local : ses deux seuils (x est, y nord) et sa largeur (m).
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct BandeTondue {
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub largeur: f64,
    /// Places où la photo aérienne montre un appareil.
    pub appareils: Vec<(f64, f64)>,
}

impl BandeTondue {
    /// `(piste, piste_dim)` du shader pour une origine de rendu `origine`.
    pub fn uniformes(&self, origine: DVec3) -> (Vec4, Vec4) {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let long = dx.hypot(dy).max(1.0);
        let milieu = (
            (self.a.0 + self.b.0) * 0.5 - origine.x,
            (self.a.1 + self.b.1) * 0.5 - origine.y,
        );
        (
            Vec4::new(
                milieu.0 as f32,
                -milieu.1 as f32,
                (dx / long) as f32,
                (-dy / long) as f32,
            ),
            Vec4::new(
                (long * 0.5) as f32,
                (self.largeur * 0.5) as f32,
                PASSAGE_M,
                PLATEFORME_M,
            ),
        )
    }
}

/// Reporte la bande tondue sur les matériaux du sol qui ne l'ont pas encore : morceaux nouveaux ou rendu recentré.
/// Comparer quelques centaines de matériaux ne coûte rien ; seuls ceux qui diffèrent sont réécrits.
pub fn update_bande(
    bande: Option<Res<BandeTondue>>,
    origin: Res<RenderOrigin>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    let Some(bande) = bande else { return };
    let (piste, dim) = bande.uniformes(origin.0);
    let gommes: [Vec4; GOMMES] = std::array::from_fn(|k| {
        bande.appareils.get(k).map_or(Vec4::ZERO, |p| {
            Vec4::new(
                (p.0 - origin.0.x) as f32,
                (origin.0.y - p.1) as f32,
                GOMME_M,
                0.0,
            )
        })
    });
    let ids: Vec<_> = materials
        .iter()
        .filter(|(_, m)| {
            let e = &m.extension;
            e.piste != piste || e.piste_dim != dim || e.gommes != gommes
        })
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.piste = piste;
            m.extension.piste_dim = dim;
            m.extension.gommes = gommes;
        }
    }
}

/// Met à jour l'origine de tous les matériaux du sol quand le rendu est recentré (rare : tous les 6 km).
pub fn update_origin(origin: Res<RenderOrigin>, mut materials: ResMut<Assets<GroundMaterial>>) {
    if !origin.is_changed() {
        return;
    }
    let v = origin_vec(origin.0);
    let ids: Vec<_> = materials.ids().collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.origin = v;
        }
    }
}

/// Reporte la carte des ombres sur les matériaux du sol : quand elle est recalculée, ou que le vent l'a fait dériver
/// de quelques mètres.
pub fn update_cloud_shadows(
    clock: Res<crate::Clock>,
    origin: Res<crate::RenderOrigin>,
    ombres: Res<crate::ombres::Ombres>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    mut dernier: Local<(u32, Vec4)>,
) {
    let voulu = ombres.uniforme(origin.0, clock.sim.atmo.cond.wind, clock.cur.time);
    if dernier.0 == ombres.version && dernier.1.distance_squared(voulu) < 25.0 {
        return;
    }
    *dernier = (ombres.version, voulu);
    let ids: Vec<_> = materials.ids().collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.cloud = voulu;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_bande_suit_l_origine_de_rendu() {
        let b = BandeTondue {
            a: (-300.0, -400.0),
            b: (300.0, 400.0),
            largeur: 100.0,
            appareils: Vec::new(),
        };
        let (p, d) = b.uniformes(DVec3::new(100.0, 50.0, 0.0));
        // Milieu (0, 0) : à l'ouest et au sud de l'origine, donc x négatif et z positif en repère de rendu.
        assert_eq!(p, Vec4::new(-100.0, 50.0, 0.6, -0.8));
        assert_eq!(d.truncate(), Vec3::new(500.0, 50.0, PASSAGE_M));
    }

    #[test]
    fn la_direction_du_soleil_pour_le_shader_est_horizontale_et_nulle_au_zenith() {
        // Soleil bas à l'est (hauteur 10°) : x positif, y nul, longueur 1 − sin 10° = 0,826.
        let e = 10f32.to_radians();
        let v = sun_vec(Vec3::new(e.cos(), e.sin(), 0.0));
        assert!(
            (v.x - (1.0 - e.sin())).abs() < 1e-5 && v.y.abs() < 1e-5,
            "{v:?}"
        );
        // Soleil au sud (z positif en rendu) : le nord local est −z, donc y local négatif.
        let s = sun_vec(Vec3::new(0.0, 0.5, 0.866));
        assert!(s.y < -0.3 && s.x.abs() < 1e-5, "{s:?}");
        // Au zénith, sous l'horizon : rien.
        assert_eq!(sun_vec(Vec3::Y), Vec4::ZERO);
        assert_eq!(sun_vec(Vec3::new(0.6, -0.2, 0.7)), Vec4::ZERO);
    }

    #[test]
    fn les_materiaux_ne_sont_reecrits_que_si_le_soleil_a_bouge() {
        let a = sun_vec(Vec3::new(0.5, 0.6, -0.62).normalize());
        // Jamais posé : on écrit.
        assert!(sun_moved(None, a));
        // Même direction : on n'écrit pas.
        assert!(!sun_moved(Some(a), a));
        // Mouvement d'une image (0,25° par minute à la vitesse normale) : on n'écrit pas.
        let b = sun_vec(Vec3::new(0.5, 0.6 + 1e-6, -0.62).normalize());
        assert!(!sun_moved(Some(a), b));
        // Un demi-degré de hauteur : on écrit.
        let h = 0.6f32.asin() + 0.5f32.to_radians();
        let c = sun_vec(Vec3::new(h.cos() * 0.6, h.sin(), -h.cos() * 0.8));
        assert!(sun_moved(Some(a), c));
        // Le soleil passe sous l'horizon : le vecteur devient nul, on écrit.
        assert!(sun_moved(Some(a), Vec4::ZERO));
    }

    #[test]
    fn la_force_du_relief_est_bornee_pour_ne_jamais_noircir() {
        let d = GroundDetail::new(0.5, DVec3::ZERO);
        assert_eq!(d.tune.w, DEFAULT_RELIEF);
        assert_eq!(d.clone().with_relief(5.0).tune.w, MAX_RELIEF);
        assert_eq!(d.clone().with_relief(-1.0).tune.w, 0.0);
        // Pire facteur de lumière : 1 − 0,5 x borne, strictement positif.
        const { assert!(1.0 - 0.5 * MAX_RELIEF > 0.1) };
    }

    #[test]
    fn les_matieres_du_sol_se_branchent_avec_des_drapeaux_de_presence() {
        let nue = GroundDetail::new(1.0, DVec3::ZERO);
        assert_eq!(nue.extra, Vec4::ZERO);
        assert!(nue.grass.is_none() && nue.paved.is_none() && nue.gravel.is_none());
        let jeu = || {
            Some(GroundTexture {
                color: Handle::default(),
                normal: Handle::default(),
            })
        };
        let seule =
            GroundDetail::new(1.0, DVec3::ZERO).with_textures([jeu(), None, None, None], 1.0);
        assert!(seule.grass_normal.is_some() && seule.soil_normal.is_none());
        assert_eq!(seule.extra, Vec4::new(1.0, 1.0, 0.0, 0.0));
        let toutes =
            GroundDetail::new(1.0, DVec3::ZERO).with_textures([jeu(), jeu(), jeu(), jeu()], 9.0);
        assert_eq!(toutes.extra, Vec4::new(2.0, 1.0, 1.0, 1.0)); // force bornée à 2
        // La présence du gravier survit aux textures d'altitude, posées ensuite.
        assert_eq!(toutes.with_alpine(None, None).alpine.z, 1.0);
    }

    #[test]
    fn l_origine_est_ramenee_dans_la_periode_meme_negative() {
        for (x, y) in [(0.0, 0.0), (-100.0, 20_000.0), (123_456.0, -98_765.0)] {
            let v = origin_vec(DVec3::new(x, y, 0.0));
            assert!(
                (0.0..8192.0).contains(&v.x) && (0.0..8192.0).contains(&v.y),
                "{v:?}"
            );
        }
        // Deux origines distantes d'une période donnent le même bruit : pas de saut au recentrage entre elles.
        let a = origin_vec(DVec3::new(10.0, 20.0, 0.0));
        let b = origin_vec(DVec3::new(10.0 + 8192.0, 20.0 - 8192.0, 0.0));
        assert!((a - b).length() < 1e-3);
    }

    #[test]
    fn les_reglages_par_defaut_sont_coherents() {
        let d = GroundDetail::default();
        assert!(d.tune.x > 0.0 && d.tune.y < d.tune.z);
        assert_eq!(GroundDetail::new(0.0, DVec3::ZERO).tune.x, 0.0);
    }
}
