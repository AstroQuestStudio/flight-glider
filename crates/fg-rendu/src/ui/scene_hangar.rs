//! Décor 3D du hangar : le planeur posé au sol (les roues touchent le sol) dans le hangar du club, portes ouvertes sur la
//! piste, éclairage à trois points, caméra orbitale. Sert d'arrière-plan au hangar, aux réglages et au briefing.
//!
//! Le bâtiment vient de `tools/blender/hangar/construire.py`, la vue par les portes de `tools/blender/affiches/monter.py`.

use bevy::{
    camera::visibility::RenderLayers,
    core_pipeline::tonemapping::Tonemapping,
    light::{CascadeShadowConfigBuilder, ShadowFilteringMethod},
    mesh::VertexAttributeValues,
    prelude::*,
};

use crate::menu_data::{GliderKind, GliderLivery};

use super::shell::{Ecran, EntiteShell, Nav, Preparation};
use crate::ui::approach as approche;

/// Couche de rendu du décor du hangar.
pub const COUCHE: usize = 1;

/// Couleur vue là où rien n'est construit (au-delà des murs).
const HORIZON: Color = Color::srgb(0.035, 0.045, 0.062);
/// Fichier du bâtiment et image vue par les portes.
const HANGAR: &str = "assets/models/hangar/hangar.glb";
const DEHORS: &str = "menu/hangar/dehors.webp";
/// Hauteur la plus haute de l'œil : sous la charpente.
const OEIL_MAX: f32 = 5.6;

#[derive(Component)]
pub struct CameraHangar;

/// Racine du planeur : tourne autour de l'axe vertical.
#[derive(Component)]
pub struct PlaneurRacine;

#[derive(Component)]
pub struct PlaneurAppareil(pub GliderKind);

/// Matériaux modifiables du planeur (livrée).
#[derive(Resource)]
pub struct MateriauxPlaneur {
    /// Coque, liseré, parties sombres, verre : les matériaux dont chaque appareil chargé dérive les siens.
    base: [Handle<StandardMaterial>; 4],
    racine: Entity,
    /// Une entrée par matériau teinté par la livrée (les appareils texturés ont leurs copies).
    pub coque: Vec<Handle<StandardMaterial>>,
    pub liseré: Vec<Handle<StandardMaterial>>,
}

/// Vue orbitale : angles, distance, décalage horizontal du sujet à l'écran, inertie de la rotation.
#[derive(Resource)]
pub struct VueHangar {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    /// Décalage du sujet à l'écran, en mètres le long de l'axe horizontal de la caméra (positif : le planeur passe à droite).
    pub decalage: f32,
    pub vitesse_yaw: f32,
    pub temps: f32,
    /// L'utilisateur a pris la main : l'auto-rotation attend avant de reprendre.
    pub repos: f32,
}

impl Default for VueHangar {
    fn default() -> Self {
        Self {
            yaw: 0.55,
            pitch: 0.20,
            dist: 19.0,
            decalage: 0.0,
            vitesse_yaw: 0.0,
            temps: 0.0,
            repos: 0.0,
        }
    }
}

/// Hauteur la plus basse d'un maillage (pour poser les roues au sol).
pub fn y_min(m: &Mesh) -> Option<f32> {
    match m.attribute(Mesh::ATTRIBUTE_POSITION)? {
        VertexAttributeValues::Float32x3(v) => v.iter().map(|p| p[1]).reduce(f32::min),
        _ => None,
    }
}

fn materiau_peinture(c: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: c,
        perceptual_roughness: 0.16,
        reflectance: 0.7,
        clearcoat: 0.9,
        clearcoat_perceptual_roughness: 0.07,
        ..default()
    }
}

pub fn creer(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    prep: Res<Preparation>,
    assets: Res<AssetServer>,
) {
    let couche = RenderLayers::layer(COUCHE);
    let liv = prep.loadout.livery_kind();
    let (b, t) = (liv.body_color(), liv.trim_color());

    // Caméra : en dessous de l'interface (ordre 0), active seulement sur les écrans qui montrent le hangar.
    commands.spawn((
        EntiteShell,
        CameraHangar,
        Camera3d::default(),
        Camera {
            order: 0,
            clear_color: ClearColorConfig::Custom(HORIZON),
            ..default()
        },
        Msaa::Sample4,
        Tonemapping::AgX,
        ShadowFilteringMethod::Gaussian,
        crate::env_lighting::make_generated_env(
            &mut images,
            Vec3::new(-0.3, 0.85, 0.4).normalize(),
            true,
            620.0,
        ),
        Transform::from_xyz(0.0, 3.0, 15.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
        couche.clone(),
    ));

    batir(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &assets,
    );

    // Éclairage à trois points : clé (ombres douces), remplissage froid, contre-jour.
    commands.spawn((
        EntiteShell,
        DirectionalLight {
            illuminance: 15_000.0,
            color: Color::srgb(1.0, 0.96, 0.90),
            shadow_maps_enabled: true,
            soft_shadow_size: Some(1.2),
            shadow_depth_bias: 0.02,
            shadow_normal_bias: 1.2,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            minimum_distance: 0.5,
            first_cascade_far_bound: 18.0,
            maximum_distance: 60.0,
            overlap_proportion: 0.3,
        }
        .build(),
        Transform::from_xyz(-8.0, 12.0, 9.0).looking_at(Vec3::new(0.0, 0.5, 0.0), Vec3::Y),
        couche.clone(),
    ));
    commands.spawn((
        EntiteShell,
        DirectionalLight {
            illuminance: 3_200.0,
            color: Color::srgb(0.70, 0.82, 1.0),
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(10.0, 5.0, 7.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
        couche.clone(),
    ));
    // Le soleil du matin qui entre par les portes : un liseré chaud sur le planeur.
    commands.spawn((
        EntiteShell,
        DirectionalLight {
            illuminance: 3_000.0,
            color: Color::srgb(1.0, 0.88, 0.70),
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(-5.0, 5.0, -16.0).looking_at(Vec3::new(0.0, 0.5, 0.0), Vec3::Y),
        couche.clone(),
    ));

    let coque = materials.add(materiau_peinture(Color::srgb(b[0], b[1], b[2])));
    let lisere = materials.add(materiau_peinture(Color::srgb(t[0], t[1], t[2])));
    let verre = materials.add(StandardMaterial {
        base_color: Color::srgba(0.08, 0.13, 0.20, 0.82),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.05,
        reflectance: 0.95,
        clearcoat: 1.0,
        clearcoat_perceptual_roughness: 0.04,
        ..default()
    });
    let sombre = materials.add(StandardMaterial {
        base_color: Color::srgb(0.10, 0.105, 0.12),
        perceptual_roughness: 0.7,
        metallic: 0.2,
        ..default()
    });

    let racine = commands
        .spawn((
            EntiteShell,
            PlaneurRacine,
            Transform::default(),
            Visibility::Inherited,
            couche.clone(),
        ))
        .id();
    let mut mats = MateriauxPlaneur {
        coque: vec![coque.clone()],
        liseré: vec![lisere.clone()],
        base: [coque, lisere, sombre, verre],
        racine,
    };
    // Seul le planeur affiché est chargé : les autres le sont quand on les choisit.
    garer(
        &mut commands,
        prep.loadout.glider_kind(),
        &mut mats,
        &mut meshes,
        &mut materials,
        &mut images,
    );
    commands.insert_resource(mats);
    commands.insert_resource(VueHangar::default());
}

/// Le bâtiment et ce qu'on voit par ses portes.
fn batir(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    assets: &AssetServer,
) {
    let couche = RenderLayers::layer(COUCHE);
    if let Some(modele) = crate::glb_aircraft::read_asset_bytes(HANGAR)
        .and_then(|octets| crate::glb_scene::lire(&octets, images))
    {
        let base = commands
            .spawn((
                EntiteShell,
                Transform::default(),
                Visibility::Inherited,
                couche.clone(),
            ))
            .id();
        // Le bâtiment ne porte pas d'ombre : son toit éteindrait la lumière principale.
        crate::glb_scene::faire_naitre(commands, base, modele, meshes, materials, |piece| {
            piece.insert((couche.clone(), bevy::light::NotShadowCaster));
        });
    } else {
        warn!("hangar introuvable : {HANGAR}");
    }
    // La campagne, au bout de l'herbe : l'horizon de l'image est à hauteur d'œil.
    let (largeur, hauteur) = (110.0, 110.0 * 9.0 / 16.0);
    commands.spawn((
        EntiteShell,
        Mesh3d(meshes.add(Rectangle::new(largeur, hauteur))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(assets.load(DEHORS)),
            unlit: true,
            ..default()
        })),
        Transform::from_xyz(0.0, 4.0 - hauteur * 0.04, -51.0),
        bevy::light::NotShadowCaster,
        couche,
    ));
}

/// Pose le planeur `kind` dans le hangar, avec ses matériaux de peinture.
fn garer(
    commands: &mut Commands,
    kind: GliderKind,
    mats: &mut MateriauxPlaneur,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) {
    let couche = RenderLayers::layer(COUCHE);
    let racine = mats.racine;
    let Some(ac) = crate::ac3d::load_glider_ac(kind) else {
        return;
    };
    let [coque_k, lisere_k, sombre_k] = crate::glb_aircraft::habiller(
        ac.atlas.as_deref(),
        images,
        materials,
        [&mats.base[0], &mats.base[1], &mats.base[2]],
    );
    mats.coque = vec![mats.base[0].clone(), coque_k.clone()];
    mats.liseré = vec![mats.base[1].clone(), lisere_k.clone()];
    // Les roues touchent le sol : le point le plus bas du modèle est posé à y = 0.
    let bas = [Some(&ac.body), ac.dark.as_ref(), ac.trim.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(y_min)
        .reduce(f32::min)
        .unwrap_or(0.0);
    let slot = commands
        .spawn((
            PlaneurAppareil(kind),
            Transform::from_xyz(0.0, -bas, 0.0),
            Visibility::Inherited,
            couche.clone(),
        ))
        .id();
    let mut kids = vec![
        commands
            .spawn((
                Mesh3d(meshes.add(ac.body)),
                MeshMaterial3d(coque_k.clone()),
                couche.clone(),
            ))
            .id(),
    ];
    if let Some(m) = ac.trim {
        kids.push(
            commands
                .spawn((
                    Mesh3d(meshes.add(m)),
                    MeshMaterial3d(lisere_k.clone()),
                    couche.clone(),
                ))
                .id(),
        );
    }
    if let Some(m) = ac.dark {
        kids.push(
            commands
                .spawn((
                    Mesh3d(meshes.add(m)),
                    MeshMaterial3d(sombre_k.clone()),
                    couche.clone(),
                ))
                .id(),
        );
    }
    if let Some(m) = ac.canopy {
        kids.push(
            commands
                .spawn((
                    Mesh3d(meshes.add(m)),
                    MeshMaterial3d(mats.base[3].clone()),
                    bevy::light::NotShadowCaster,
                    couche.clone(),
                ))
                .id(),
        );
    }
    if let Some(m) = ac.habitacle {
        kids.push(
            commands
                .spawn((
                    Mesh3d(meshes.add(m)),
                    MeshMaterial3d(sombre_k.clone()),
                    couche.clone(),
                ))
                .id(),
        );
    }
    crate::mobiles::garnir(
        commands,
        slot,
        ac.mobiles,
        meshes,
        [&coque_k, &lisere_k, &sombre_k, &mats.base[3]],
        false,
        |e| {
            e.insert(couche.clone());
        },
    );
    for part in ac.articulated {
        let mat = match part.material {
            crate::ac3d::AcMaterialKind::Body => coque_k.clone(),
            crate::ac3d::AcMaterialKind::Trim => lisere_k.clone(),
            crate::ac3d::AcMaterialKind::Dark => sombre_k.clone(),
            crate::ac3d::AcMaterialKind::Canopy => mats.base[3].clone(),
        };
        kids.push(
            commands
                .spawn((
                    Mesh3d(meshes.add(part.mesh)),
                    MeshMaterial3d(mat),
                    Transform::from_translation(part.pivot),
                    couche.clone(),
                ))
                .id(),
        );
    }
    commands.entity(slot).add_children(&kids);
    commands.entity(racine).add_child(slot);
}

/// Livrée et appareil choisis : couleurs des matériaux, appareil chargé à la place du précédent.
pub fn appliquer_preparation(
    mut commands: Commands,
    prep: Res<Preparation>,
    mats: Option<ResMut<MateriauxPlaneur>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materiaux: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    slots: Query<(Entity, &PlaneurAppareil)>,
) {
    let Some(mut mats) = mats else {
        return;
    };
    if !prep.is_changed() {
        return;
    }
    let kind = prep.loadout.glider_kind();
    let mut present = false;
    for (entite, a) in &slots {
        if a.0 == kind {
            present = true;
        } else {
            commands.entity(entite).despawn();
        }
    }
    // Au premier passage, `creer` vient de garer le bon planeur : ses entités n'existent pas encore pour la requête.
    if !present && !slots.is_empty() {
        garer(
            &mut commands,
            kind,
            &mut mats,
            &mut meshes,
            &mut materiaux,
            &mut images,
        );
    }
    let liv: GliderLivery = prep.loadout.livery_kind();
    for (poignees, c) in [
        (&mats.coque, liv.body_color()),
        (&mats.liseré, liv.trim_color()),
    ] {
        for h in poignees {
            if let Some(mut m) = materiaux.get_mut(h) {
                m.base_color = Color::srgb(c[0], c[1], c[2]);
            }
        }
    }
}

/// Tangage le plus fort à la distance `dist` sans que l'œil passe dans la charpente.
pub fn tangage_max(dist: f32) -> f32 {
    ((OEIL_MAX - 1.0) / dist.max(OEIL_MAX)).asin()
}

/// Pose de la caméra selon l'écran : l'accueil laisse tourner doucement le planeur à droite du panneau, le hangar donne
/// la main à l'utilisateur (le décor se cale à gauche du panneau de configuration).
#[allow(clippy::too_many_arguments)]
pub fn piloter_vue(
    temps: Res<Time>,
    nav: Option<Res<Nav>>,
    vue: Option<ResMut<VueHangar>>,
    mut cam: Query<(&mut Camera, &mut Transform), With<CameraHangar>>,
    mut racine: Query<&mut Transform, (With<PlaneurRacine>, Without<CameraHangar>)>,
    pref: Res<super::reglages::PrefInterface>,
) {
    let (Some(nav), Some(mut vue)) = (nav, vue) else {
        return;
    };
    let Ok((mut camera, mut tf)) = cam.single_mut() else {
        return;
    };
    let actif = nav.ecran != Ecran::Carte;
    if camera.is_active != actif {
        camera.is_active = actif;
    }
    if !actif {
        return;
    }
    let dt = temps.delta_secs().min(0.1);
    vue.temps += dt;
    vue.repos = (vue.repos - dt).max(0.0);
    // Inertie douce de la rotation lancée à la souris.
    let v = vue.vitesse_yaw;
    vue.yaw += v * dt;
    vue.vitesse_yaw = approche(v, 0.0, 3.0, dt);
    let (decalage, pitch, dist, auto) = match nav.ecran {
        Ecran::Accueil => (-4.4, 0.17, 15.5, true),
        Ecran::Hangar => (3.2, vue.pitch, vue.dist, false),
        _ => (0.0, 0.2, 17.0, true),
    };
    if auto && vue.repos <= 0.0 && !pref.animations_reduites {
        vue.yaw += dt * 0.12;
    }
    vue.decalage = approche(vue.decalage, decalage, 4.0, dt);
    if nav.ecran != Ecran::Hangar {
        vue.pitch = approche(vue.pitch, pitch, 3.0, dt);
        vue.dist = approche(vue.dist, dist, 3.0, dt);
    }
    for mut r in &mut racine {
        r.rotation = Quat::from_rotation_y(vue.yaw);
    }
    let cible = Vec3::new(0.0, 1.0, 0.0);
    let pitch = vue.pitch.min(tangage_max(vue.dist));
    let position = cible + Vec3::new(0.0, vue.dist * pitch.sin(), vue.dist * pitch.cos());
    let droite = Vec3::X;
    *tf = Transform::from_translation(position + droite * vue.decalage * 0.0)
        .looking_at(cible + droite * vue.decalage, Vec3::Y);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn y_min_trouve_le_point_le_plus_bas() {
        let mut m = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        m.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[0.0, 1.5, 0.0], [1.0, -0.4, 0.0], [0.0, 0.3, 1.0]],
        );
        assert_eq!(y_min(&m), Some(-0.4));
        let vide = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        assert_eq!(y_min(&vide), None);
    }

    #[test]
    fn l_oeil_reste_sous_la_charpente() {
        for dist in [7.0f32, 15.0, 24.0] {
            assert!(1.0 + dist * tangage_max(dist).sin() <= OEIL_MAX + 1e-3);
        }
        assert!(std::path::Path::new("../..").join(HANGAR).is_file());
        assert!(std::path::Path::new("../../assets").join(DEHORS).is_file());
    }

    #[test]
    fn la_vue_par_defaut_regarde_le_planeur_de_trois_quarts() {
        let v = VueHangar::default();
        assert!(v.pitch > 0.05 && v.pitch < 0.6);
        assert!(v.dist > 8.0);
    }
}
