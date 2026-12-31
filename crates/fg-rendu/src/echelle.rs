//! Échelle de rendu : la 3D est dessinée dans une image plus petite que la fenêtre puis agrandie, l'interface reste à la
//! résolution de l'écran. C'est une option : par défaut la 3D est en pleine résolution. À 100 % rien ne change : la caméra principale dessine directement dans la fenêtre. Sur une
//! carte intégrée le coût suit surtout le nombre de pixels (mesuré le 31/12 sur Iris Xe, qualité moyenne à Corbas :
//! 26 i/s à 2400×1350, 41 à 1600×900, 66 à 800×450 pixels réels).

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::ui::IsDefaultUiCamera;
use bevy::window::PrimaryWindow;

use crate::gfx::{GfxSettings, Quality};
use crate::scene::MainCamera;

/// Plus petite échelle admise : en dessous, le terrain devient illisible.
pub const ECHELLE_MIN: f32 = 0.5;

/// Caméra qui affiche l'image agrandie et porte l'interface.
#[derive(Component)]
pub struct CameraAffichage;

/// L'image agrandie, en fond d'interface.
#[derive(Component)]
pub struct ImageAgrandie;

/// Nombre de pixels de la 3D visé par le mode automatique ; `None` : pleine résolution.
fn budget(qualite: Quality) -> Option<f32> {
    match qualite {
        Quality::Light => Some(1280.0 * 720.0),
        Quality::Medium => Some(1600.0 * 900.0),
        _ => None,
    }
}

/// Échelle à appliquer : `reglage` (0 = automatique) pour une fenêtre de `largeur` × `hauteur` pixels.
pub fn echelle(reglage: f32, qualite: Quality, largeur: u32, hauteur: u32) -> f32 {
    let voulue = if reglage > 0.0 {
        reglage
    } else {
        let pixels = (largeur.max(1) as f32) * (hauteur.max(1) as f32);
        budget(qualite).map_or(1.0, |b| (b / pixels).sqrt())
    };
    // Un agrandissement de quelques pour cent floute sans rien faire gagner.
    if voulue >= 0.95 {
        1.0
    } else {
        voulue.max(ECHELLE_MIN)
    }
}

/// Crée, redimensionne ou retire l'image intermédiaire selon le réglage et la taille de la fenêtre.
#[allow(clippy::type_complexity)]
pub fn appliquer(
    mut commands: Commands,
    args: Res<crate::Args>,
    reglages: Res<GfxSettings>,
    fenetres: Query<&Window, With<PrimaryWindow>>,
    principale: Query<Entity, With<MainCamera>>,
    autres_vues: Query<(), With<crate::views::ViewCamera>>,
    affichage: Query<Entity, Or<(With<CameraAffichage>, With<ImageAgrandie>)>>,
    mut images: ResMut<Assets<Image>>,
    mut courante: Local<Option<(Entity, UVec2)>>,
) {
    let (Ok(fenetre), Ok(camera)) = (fenetres.single(), principale.single()) else {
        return;
    };
    let (l, h) = (fenetre.physical_width(), fenetre.physical_height());
    if l == 0 || h == 0 {
        return;
    }
    let reglage = args.render_scale.unwrap_or(reglages.echelle_rendu);
    // Plusieurs vues (multi-projecteurs) : chacune découpe la fenêtre, on n'y touche pas.
    let k = if autres_vues.is_empty() {
        echelle(reglage, reglages.quality, l, h)
    } else {
        1.0
    };
    let voulue = (k < 1.0).then(|| {
        let reduit = |v: u32| ((v as f32 * k).round() as u32).max(1);
        (camera, UVec2::new(reduit(l), reduit(h)))
    });
    if *courante == voulue {
        return;
    }
    for e in &affichage {
        commands.entity(e).despawn();
    }
    let Some((_, taille)) = voulue else {
        commands
            .entity(camera)
            .insert((RenderTarget::default(), IsDefaultUiCamera));
        *courante = None;
        return;
    };
    let image = images.add(Image::new_target_texture(
        taille.x,
        taille.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    commands
        .entity(camera)
        .insert(RenderTarget::from(image.clone()))
        .remove::<IsDefaultUiCamera>();
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            ..default()
        },
        Msaa::Off,
        IsDefaultUiCamera,
        CameraAffichage,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        // Étirée : l'arrondi au pixel change un peu les proportions, et le mode automatique laisserait un liseré.
        ImageNode::new(image).with_mode(NodeImageMode::Stretch),
        GlobalZIndex(i32::MIN),
        Pickable::IGNORE,
        ImageAgrandie,
    ));
    *courante = voulue;
    println!(
        "échelle de rendu : 3D en {}×{} pour une fenêtre {l}×{h}",
        taille.x, taille.y
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_automatique_plafonne_les_pixels_sur_les_qualites_modestes() {
        let k = echelle(0.0, Quality::Medium, 1920, 1200);
        assert!((k - 0.79).abs() < 0.01, "{k}");
        assert_eq!(echelle(0.0, Quality::Medium, 1280, 720), 1.0);
        assert_eq!(echelle(0.0, Quality::High, 3840, 2160), 1.0);
        assert_eq!(echelle(0.0, Quality::Light, 3840, 2160), ECHELLE_MIN);
    }

    #[test]
    fn une_valeur_fixe_l_emporte_dans_ses_bornes() {
        assert_eq!(echelle(0.7, Quality::Ultra, 1920, 1080), 0.7);
        assert_eq!(echelle(0.1, Quality::Medium, 1920, 1080), ECHELLE_MIN);
        assert_eq!(echelle(0.97, Quality::Medium, 1920, 1080), 1.0);
    }
}
