//! Détail fin du sol : matériau étendu qui ajoute, par shader (`ground_detail.wesl`), des détails plus fins que la photo
//! aérienne (herbe, sillons, mottes, gravillons), sans aucune texture en plus. La photo reste la source de couleur et de
//! classe de sol ; le détail est multiplicatif, s'efface avec la distance et s'éteint octave par octave quand il serait
//! plus fin qu'un pixel. `--sans-micro` le coupe. C'est aussi le point d'entrée des futurs packs de textures PBR.

use bevy::{
    asset::embedded_asset,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use fg_sim::fg_base::DVec3;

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
    /// Herbe (CC0, ambientCG « Grass 004 »), pour les sols verts.
    #[texture(101)]
    #[sampler(102)]
    pub grass: Option<Handle<Image>>,
    /// Terre et sous-bois (CC0, ambientCG « Ground 037 »), pour les sols nus.
    #[texture(103)]
    pub soil: Option<Handle<Image>>,
    /// Asphalte (CC0, ambientCG « Asphalt 031 »), pour les routes et surfaces grises.
    #[texture(104)]
    pub paved: Option<Handle<Image>>,
    /// Normales (OpenGL, linéaires) des trois matières, pour l'ombrage de relief ; elles partagent le sampler de l'herbe.
    #[texture(105)]
    pub grass_normal: Option<Handle<Image>>,
    #[texture(106)]
    pub soil_normal: Option<Handle<Image>>,
    #[texture(107)]
    pub paved_normal: Option<Handle<Image>>,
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
}

/// Couleur (sRGB) et normale (linéaire) d'une matière de sol.
#[derive(Clone, Debug)]
pub struct GroundTexture {
    pub color: Handle<Image>,
    pub normal: Handle<Image>,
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
            photos: None,
            rock: None,
            snow: None,
            fin: Vec4::ZERO,
            fine: None,
        }
    }

    /// Ajoute les textures libres de sol avec la force `strength` (0 à 2) ; une texture absente est ignorée par le shader.
    pub fn with_textures(
        mut self,
        grass: Option<GroundTexture>,
        soil: Option<GroundTexture>,
        paved: Option<GroundTexture>,
        strength: f32,
    ) -> Self {
        self.extra = Vec4::new(
            strength.clamp(0.0, 2.0),
            f32::from(u8::from(grass.is_some())),
            f32::from(u8::from(soil.is_some())),
            f32::from(u8::from(paved.is_some())),
        );
        let split = |t: Option<GroundTexture>| match t {
            Some(t) => (Some(t.color), Some(t.normal)),
            None => (None, None),
        };
        (self.grass, self.grass_normal) = split(grass);
        (self.soil, self.soil_normal) = split(soil);
        (self.paved, self.paved_normal) = split(paved);
        self
    }

    /// Force de l'ombrage de relief (0 = coupé).
    pub fn with_relief(mut self, relief: f32) -> Self {
        self.tune.w = relief.clamp(0.0, MAX_RELIEF);
        self
    }

    /// Branche les textures PBR générées de roche alpine (triplanaire) et de neige/glacier d'altitude.
    pub fn with_alpine(mut self, rock: Option<Handle<Image>>, snow: Option<Handle<Image>>) -> Self {
        self.alpine = Vec4::new(
            f32::from(u8::from(rock.is_some())),
            f32::from(u8::from(snow.is_some())),
            0.0,
            0.0,
        );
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

/// Charge la photo fine à côté des photos du terrain, si elle a été téléchargée.
pub fn charger_fine(
    mut commands: Commands,
    args: Res<crate::Args>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.remove_resource::<PhotoFine>();
    let Some(dir) = args.lancement.lyon.as_ref().filter(|_| !args.no_detail) else {
        return;
    };
    let chemin = std::path::Path::new(dir)
        .with_file_name("ortho-fine")
        .join("site.jpg");
    if let Some(image) = chemin
        .to_str()
        .and_then(|c| crate::toits_tuiles::load_tiling_image(c, true))
    {
        commands.insert_resource(PhotoFine(images.add(image)));
    }
}

/// Reporte la photo fine sur les matériaux du sol qui ne l'ont pas encore (morceaux nouveaux, rendu recentré).
pub fn update_fine(
    fine: Option<Res<PhotoFine>>,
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
    let ids: Vec<_> = materials
        .iter()
        .filter(|(_, m)| m.extension.fin != fin || m.extension.fine.as_ref() != Some(&fine.0))
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.fin = fin;
            m.extension.fine = Some(fine.0.clone());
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
    fn uniformes(&self, origine: DVec3) -> (Vec4, Vec4) {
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
    fn les_textures_du_sol_se_branchent_avec_des_drapeaux_de_presence() {
        let nue = GroundDetail::new(1.0, DVec3::ZERO);
        assert_eq!(nue.extra, Vec4::ZERO);
        assert!(nue.grass.is_none() && nue.soil.is_none() && nue.paved.is_none());
        let jeu = || GroundTexture {
            color: Handle::default(),
            normal: Handle::default(),
        };
        let seule = GroundDetail::new(1.0, DVec3::ZERO).with_textures(Some(jeu()), None, None, 1.0);
        assert!(seule.grass_normal.is_some() && seule.soil_normal.is_none());
        assert_eq!(seule.extra, Vec4::new(1.0, 1.0, 0.0, 0.0));
        let toutes = GroundDetail::new(1.0, DVec3::ZERO).with_textures(
            Some(jeu()),
            Some(jeu()),
            Some(jeu()),
            9.0,
        );
        assert_eq!(toutes.extra, Vec4::new(2.0, 1.0, 1.0, 1.0)); // force bornée à 2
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
