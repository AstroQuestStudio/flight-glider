//! Ciel et soleil.
//!
//! Le ciel, la perspective aérienne (le lointain qui bleuit) et la lumière d'ambiance viennent de l'atmosphère physique du
//! moteur (diffusion de Rayleigh et de Mie calculée par la carte graphique). Ce module place le soleil du jour et habille les
//! caméras du vol. Les nuages sont rendus à part, en volume (`ciel_vol.rs`).

use bevy::{
    camera::Exposure,
    core_pipeline::tonemapping::Tonemapping,
    light::{
        Atmosphere, AtmosphereEnvironmentMapLight, atmosphere::ScatteringMedium, light_consts::lux,
    },
    pbr::AtmosphereSettings,
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal},
};

use crate::Clock;

/// Direction du soleil par défaut (vers le soleil), repère de rendu : valeur de repli et des tests. En vol, le soleil vient de
/// [`SunState`].
pub fn sun_direction() -> Vec3 {
    Vec3::new(-0.35, 0.75, 0.55).normalize()
}

/// Latitude et longitude de l'origine locale (aérodrome de Lyon-Corbas).
const ORIGIN_LAT_DEG: f64 = 45.6542;
const ORIGIN_LON_DEG: f64 = 4.9136;
/// Hauteur minimale du soleil retenue (degrés) : pas de nuit pour l'instant, le soleil reste au moins à cette hauteur.
const MIN_SUN_ELEVATION_DEG: f64 = 4.0;
/// Pas de quantification (degrés) de la position du soleil pour les cuissons (ciel, ombres et éclairage du sol) : un
/// changement de pas fait recuire petit à petit, en tâche de fond, ce qui dépend du soleil.
const SUN_BUCKET_DEG: f64 = 2.0;

/// Le soleil du jour : position réelle d'après le mois et l'heure UTC (`--mois`, `--heure`), qui avance avec le temps de
/// simulation. `bucket` ne change que tous les [`SUN_BUCKET_DEG`] degrés : c'est lui qui déclenche les recuissons.
#[derive(Resource, Clone, Copy, Debug)]
pub struct SunState {
    /// Direction vers le soleil, repère de rendu (x est, y haut, z sud), continue.
    pub dir: Vec3,
    pub bucket: i32,
    pub elevation_deg: f32,
}

impl Default for SunState {
    fn default() -> Self {
        let dir = sun_direction();
        Self {
            dir,
            bucket: 0,
            elevation_deg: dir.y.asin().to_degrees(),
        }
    }
}

impl SunState {
    /// Soleil au point (`lat`, `lon`), le mois `month` (1 à 12, jour du milieu du mois). `heure` est l'heure légale de la
    /// partie (celle du menu) : celle de la France à Lyon, décalée ailleurs pour que « 14 h » reste le début d'après-midi
    /// sur place.
    pub fn at(month: u32, heure: f64, lat: f64, lon: f64) -> Self {
        // Heure d'été d'avril à octobre (la bascule de fin mars et fin octobre est arrondie au mois).
        let avance = if (4..=10).contains(&month) { 2.0 } else { 1.0 };
        let utc_hours = heure - avance - (lon - ORIGIN_LON_DEG) / 15.0;
        use fg_sim::fg_atmo::sun::{
            SolarPosition, mid_month_day_of_year, solar_position, sun_direction_enu,
        };
        let p = solar_position(lat, lon, mid_month_day_of_year(month), utc_hours);
        let p = SolarPosition {
            elevation_deg: p.elevation_deg.max(MIN_SUN_ELEVATION_DEG),
            azimuth_deg: p.azimuth_deg,
        };
        let [e, n, u] = sun_direction_enu(p);
        Self {
            // Local (x est, y nord, z haut) vers rendu (x, z, −y).
            dir: Vec3::new(e as f32, u as f32, -n as f32).normalize(),
            bucket: (p.azimuth_deg / SUN_BUCKET_DEG).round() as i32 * 1000
                + (p.elevation_deg / SUN_BUCKET_DEG).round() as i32,
            elevation_deg: p.elevation_deg as f32,
        }
    }
}

/// Lieu du vol pour le calcul du soleil (Corbas par défaut).
pub fn site_solaire(args: &crate::Args) -> (f64, f64) {
    args.lancement
        .stream_site
        .as_ref()
        .map_or((ORIGIN_LAT_DEG, ORIGIN_LON_DEG), |(_, la, lo)| (*la, *lo))
}

/// Lumière directionnelle du soleil (pour mettre à jour sa direction, son intensité et sa couleur).
#[derive(Component)]
pub struct SunLight;

/// Exposition des caméras du vol (EV100) pour un soleil « hors atmosphère ».
const EXPOSITION: f32 = 13.9;

/// Adaptation de l'œil au soleil bas : diaphragmes rendus aux surfaces éclairées (arbres, bâti, planeur, nuages, ciel),
/// nuls au-dessus de 45°. Partielle, pour qu'un soir reste un soir. Le sol, cuit sans exposition, s'assombrit peu : sans
/// elle les bois et les nuages viraient au brun noir sur un sol encore clair. Valeurs d'habillage, réglées à l'image.
pub fn adaptation(elevation_deg: f32) -> f32 {
    let rapport = 45f32.to_radians().sin() / elevation_deg.to_radians().sin().max(0.08);
    (0.6 * rapport.log2()).clamp(0.0, 1.2)
}

/// Habille une caméra du vol : ciel et perspective aérienne, lumière d'ambiance tirée du ciel, exposition et étalonnage.
pub fn habiller(camera: &mut EntityCommands) {
    camera.insert((
        AtmosphereSettings {
            aerial_view_lut_max_distance: 96_000.0,
            ..default()
        },
        AtmosphereEnvironmentMapLight::default(),
        Exposure { ev100: EXPOSITION },
        // Même rendu des tons pour toutes les vues. Comparé à AgX sur la scène de Falaise (29/12/2026) : ciel plus bleu,
        // herbe moins grise, sans noirs bouchés ; un soupçon de saturation.
        Tonemapping::TonyMcMapface,
        etalonnage(),
    ));
}

/// Étalonnage : saturation seule. **Ne pas régler les sections (ombres, tons moyens, hautes lumières) différemment** :
/// Bevy 0.20.1 se trompe dans son fondu ombres → tons moyens (`sectional_color_grading` écrit `levels.z` au lieu de
/// `levels.x`), et tout écart y fait un saut net. Le contraste de 1,08 qui y était posé écrasait aussi au noir les canaux
/// sous 0,037 (pivot 0,5 en lumière linéaire) : plaques à bords durs dans les champs, bois d'hiver roux, ombres bouchées.
fn etalonnage() -> ColorGrading {
    ColorGrading {
        global: ColorGradingGlobal {
            post_saturation: 1.1,
            ..default()
        },
        ..default()
    }
}

/// Retire le ciel d'une caméra qu'on éteint. Indispensable : Bevy (0.20) réserve les tables du ciel à toute caméra 3D
/// qui le porte, même éteinte, sans jamais les calculer ; la lumière d'ambiance pouvait alors être tirée de ces tables
/// vides, et toutes les faces à l'ombre devenaient noires.
pub fn deshabiller(camera: &mut EntityCommands) {
    camera.remove::<(AtmosphereSettings, AtmosphereEnvironmentMapLight)>();
}

/// Éclairement du soleil tel que le voient les matières qui ne passent pas par l'atmosphère du moteur (les nuages) :
/// plus faible et plus chaud quand le soleil est bas.
pub fn teinte_soleil(elevation_deg: f32) -> Vec3 {
    let k = (elevation_deg.to_radians().sin() / 55f32.to_radians().sin()).clamp(0.3, 1.1);
    let chaud = ((25.0 - elevation_deg) / 25.0).clamp(0.0, 1.0);
    let c = Color::srgb(1.0, 0.98 - 0.18 * chaud, 0.95 - 0.35 * chaud).to_linear();
    Vec3::new(c.red, c.green, c.blue) * (lux::RAW_SUNLIGHT * 0.6 * k)
}

pub fn setup(mut commands: Commands, mut milieux: ResMut<Assets<ScatteringMedium>>) {
    let milieu = milieux.add(ScatteringMedium::earth(256, 256));
    // Sans `Transform` : détruite avec le vol par sa marque.
    commands.spawn((Atmosphere::earth(milieu), FlightEntity));
}

/// Fait avancer le soleil avec le temps de simulation. La quantification `bucket` sert aux recuissons du sol (voir
/// `terrain.rs`).
pub fn update_sun(
    ombres: Option<Res<crate::ombres::Ombres>>,
    clock: Res<Clock>,
    args: Res<crate::Args>,
    mut state: ResMut<SunState>,
    mut light: Query<(&mut Transform, &mut DirectionalLight), With<SunLight>>,
    mut cameras: Query<&mut Exposure, With<AtmosphereSettings>>,
) {
    let _prof = crate::prof::scope("sky::update_sun");
    let (lat, lon) = site_solaire(&args);
    let new = SunState::at(
        args.lancement.month.unwrap_or(7),
        clock.cur.time / 3600.0,
        lat,
        lon,
    );
    *state = new;
    let ev100 = EXPOSITION - adaptation(new.elevation_deg);
    for mut e in &mut cameras {
        if (e.ev100 - ev100).abs() > 0.02 {
            e.ev100 = ev100;
        }
    }
    // Sous un nuage, le planeur et le cockpit perdent une bonne part du soleil direct.
    let ombre = ombres.map_or(0.0, |o| o.a(clock.cur.pos.x, clock.cur.pos.y));
    for (mut t, mut l) in &mut light {
        *t = Transform::default().looking_to(-new.dir, Vec3::Y);
        // Soleil hors atmosphère : c'est elle qui le filtre et le colore.
        l.illuminance = lux::RAW_SUNLIGHT * (1.0 - 0.55 * ombre);
        l.color = Color::WHITE;
    }
}

/// Entités du vol sans `Transform` (sons, atmosphère) : détruites avec les autres en quittant l'état `Flight`.
#[derive(Component)]
pub struct FlightEntity;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_heure_du_menu_est_l_heure_legale() {
        // À Falaise en juillet, le soleil est au plus haut vers 14 h légales, à l'est le matin et à l'ouest le soir.
        let a = |h| SunState::at(7, h, 48.93, -0.14);
        assert!(a(14.0).elevation_deg > 60.0);
        assert!(a(14.0).elevation_deg > a(12.0).elevation_deg);
        assert!(a(8.0).dir.x > 0.5);
        assert!(a(20.0).dir.x < -0.5);
    }

    #[test]
    fn l_oeil_s_adapte_au_soleil_bas_sans_toucher_au_plein_jour() {
        assert_eq!(adaptation(60.0), 0.0);
        assert!((0.6..0.9).contains(&adaptation(17.0)));
        assert!(adaptation(7.0) > adaptation(17.0));
        assert!(adaptation(-3.0) <= 1.2);
    }

    #[test]
    fn les_trois_sections_de_l_etalonnage_restent_identiques() {
        let e = etalonnage();
        for s in [&e.midtones, &e.highlights] {
            assert_eq!(
                (s.contrast, s.saturation, s.gamma, s.gain, s.lift),
                (
                    e.shadows.contrast,
                    e.shadows.saturation,
                    e.shadows.gamma,
                    e.shadows.gain,
                    e.shadows.lift
                )
            );
        }
    }

    #[test]
    fn le_soleil_bas_est_plus_faible_et_plus_chaud() {
        let (haut, bas) = (teinte_soleil(55.0), teinte_soleil(5.0));
        assert!(bas.x < haut.x);
        assert!(bas.z / bas.x < 0.7 * haut.z / haut.x);
    }
}
