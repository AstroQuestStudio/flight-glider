//! Hangar 3D interactif du menu (`Screen::Vol`) : présente le planeur sélectionné (DG-500 22m,
//! Discus-2c, ASH 31 Mi, ASK 21) avec sa livrée et ses proportions réelles sous éclairage de hangar.

use bevy::prelude::*;

use crate::menu_data::{GliderKind, GliderLivery};

#[derive(Component)]
pub struct HangarCamera;

#[derive(Component)]
pub struct HangarEntity;

#[derive(Component)]
pub struct HangarGliderRoot;

#[derive(Component)]
pub struct HangarWing;

#[derive(Component)]
pub struct HangarAcSlot(pub GliderKind);

#[derive(Component)]
pub struct HangarStageVis;

#[derive(Resource)]
pub struct HangarView {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub body_mat: Handle<StandardMaterial>,
    pub trim_mat: Handle<StandardMaterial>,
}

pub fn spawn_hangar_scene(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) {
    commands.spawn((
        HangarCamera,
        HangarEntity,
        Camera3d::default(),
        Camera {
            order: -1,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::srgb(0.032, 0.044, 0.068)),
            ..default()
        },
        crate::env_lighting::make_generated_env(
            images,
            Vec3::new(-0.3, 0.85, 0.4).normalize(),
            true,
            780.0,
        ),
        Transform::from_xyz(-8.5, 4.2, 13.5).looking_at(Vec3::new(-2.8, 0.4, 0.0), Vec3::Y),
    ));

    // Sol béton ciré du hangar + marquage de baie.
    let floor_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.14, 0.16, 0.19),
        perceptual_roughness: 0.48,
        reflectance: 0.35,
        ..default()
    });
    commands.spawn((
        HangarEntity,
        HangarStageVis,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(48.0, 48.0))),
        MeshMaterial3d(floor_mat),
        Visibility::Hidden,
        Transform::from_xyz(0.0, -0.55, 0.0),
    ));

    let strip_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.88, 0.68, 0.18),
        perceptual_roughness: 0.65,
        ..default()
    });
    commands.spawn((
        HangarEntity,
        HangarStageVis,
        Mesh3d(meshes.add(Cuboid::new(18.0, 0.01, 0.16))),
        MeshMaterial3d(strip_mat),
        Visibility::Hidden,
        Transform::from_xyz(0.0, -0.54, 4.6),
    ));

    let body_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.97, 0.97, 0.95),
        perceptual_roughness: 0.14,
        reflectance: 0.78,
        clearcoat: 0.9,
        clearcoat_perceptual_roughness: 0.06,
        ..default()
    });
    let trim_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.10, 0.42, 0.88),
        perceptual_roughness: 0.16,
        reflectance: 0.70,
        clearcoat: 0.85,
        clearcoat_perceptual_roughness: 0.08,
        ..default()
    });
    let glass_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.14, 0.22),
        perceptual_roughness: 0.06,
        reflectance: 0.94,
        metallic: 0.12,
        clearcoat: 1.0,
        clearcoat_perceptual_roughness: 0.04,
        ..default()
    });

    let dark_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.14, 0.15, 0.17),
        perceptual_roughness: 0.72,
        metallic: 0.25,
        ..default()
    });

    commands
        .spawn((
            HangarEntity,
            HangarStageVis,
            HangarGliderRoot,
            Transform::from_xyz(0.0, 0.0, 0.0),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            for &kind in GliderKind::ALL.iter() {
                let vis = if kind == GliderKind::Ask21 {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if let Some(ac) = crate::ac3d::load_glider_ac(kind) {
                    let [body_mat, trim_mat, dark_mat] = crate::glb_aircraft::habiller(
                        ac.atlas.as_deref(),
                        images,
                        materials,
                        [&body_mat, &trim_mat, &dark_mat],
                    );
                    p.spawn((HangarAcSlot(kind), Transform::default(), vis))
                        .with_children(|slot| {
                            slot.spawn((
                                Mesh3d(meshes.add(ac.body)),
                                MeshMaterial3d(body_mat.clone()),
                                Transform::default(),
                            ));
                            if let Some(trim_m) = ac.trim {
                                slot.spawn((
                                    Mesh3d(meshes.add(trim_m)),
                                    MeshMaterial3d(trim_mat.clone()),
                                    Transform::default(),
                                ));
                            }
                            if let Some(dark_m) = ac.dark {
                                slot.spawn((
                                    Mesh3d(meshes.add(dark_m)),
                                    MeshMaterial3d(dark_mat.clone()),
                                    Transform::default(),
                                ));
                            }
                            if let Some(canopy_m) = ac.canopy {
                                slot.spawn((
                                    Mesh3d(meshes.add(canopy_m)),
                                    MeshMaterial3d(glass_mat.clone()),
                                    Transform::default(),
                                ));
                            }
                            if let Some(m) = ac.habitacle {
                                slot.spawn((
                                    Mesh3d(meshes.add(m)),
                                    MeshMaterial3d(dark_mat.clone()),
                                    Transform::default(),
                                ));
                            }
                            let racine = slot.target_entity();
                            crate::mobiles::garnir(
                                &mut slot.commands(),
                                racine,
                                ac.mobiles,
                                meshes,
                                [&body_mat, &trim_mat, &dark_mat, &glass_mat],
                                false,
                                |_| {},
                            );
                            for part in ac.articulated {
                                let mat = match part.material {
                                    crate::ac3d::AcMaterialKind::Body => body_mat.clone(),
                                    crate::ac3d::AcMaterialKind::Trim => trim_mat.clone(),
                                    crate::ac3d::AcMaterialKind::Dark => dark_mat.clone(),
                                    crate::ac3d::AcMaterialKind::Canopy => glass_mat.clone(),
                                };
                                slot.spawn((
                                    Mesh3d(meshes.add(part.mesh)),
                                    MeshMaterial3d(mat),
                                    Transform::from_translation(part.pivot),
                                ));
                            }
                        });
                } else {
                    let fuselage = meshes.add(crate::models::glider_fuselage());
                    let wing_r = meshes.add(crate::models::glider_half_wing());
                    let wing_l = meshes.add(crate::models::glider_half_wing_mirrored());
                    let tailplane = meshes.add(crate::models::glider_tailplane());
                    let fin = meshes.add(crate::models::glider_fin());
                    let canopy = meshes.add(crate::models::glider_canopy());
                    p.spawn((HangarAcSlot(kind), Transform::default(), vis))
                        .with_children(|slot| {
                            slot.spawn((
                                Mesh3d(fuselage),
                                MeshMaterial3d(body_mat.clone()),
                                Transform::default(),
                            ));
                            slot.spawn((
                                HangarWing,
                                Mesh3d(wing_r),
                                MeshMaterial3d(body_mat.clone()),
                                Transform::default(),
                            ));
                            slot.spawn((
                                HangarWing,
                                Mesh3d(wing_l),
                                MeshMaterial3d(body_mat.clone()),
                                Transform::default(),
                            ));
                            slot.spawn((
                                Mesh3d(tailplane),
                                MeshMaterial3d(body_mat.clone()),
                                Transform::default(),
                            ));
                            slot.spawn((
                                Mesh3d(fin),
                                MeshMaterial3d(trim_mat.clone()),
                                Transform::default(),
                            ));
                            slot.spawn((
                                Mesh3d(canopy),
                                MeshMaterial3d(glass_mat.clone()),
                                Transform::default(),
                            ));
                        });
                }
            }
        });

    // Éclairage zénithal chaud du hangar + contre-jour bleuté.
    commands.spawn((
        HangarEntity,
        DirectionalLight {
            illuminance: 16_000.0,
            color: Color::srgb(1.0, 0.96, 0.90),
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 0.65, -0.78, 0.0)),
    ));
    commands.spawn((
        HangarEntity,
        PointLight {
            intensity: 280_000.0,
            range: 36.0,
            color: Color::srgb(0.75, 0.88, 1.0),
            ..default()
        },
        Transform::from_xyz(7.0, 6.5, -8.0),
    ));

    commands.insert_resource(HangarView {
        yaw: 0.45,
        pitch: 0.27,
        zoom: 15.8,
        body_mat,
        trim_mat,
    });
}

pub fn hangar_tick(
    time: Res<Time>,
    active: bool,
    showcase_main: bool,
    kind: GliderKind,
    livery: GliderLivery,
    drag_delta: Vec2,
    wheel_delta: f32,
    dragging: bool,
    view: &mut HangarView,
    materials: &mut Assets<StandardMaterial>,
    cam_q: &mut Query<(&mut Camera, &mut Transform), With<HangarCamera>>,
    stage_q: &mut Query<&mut Visibility, (With<HangarStageVis>, Without<HangarAcSlot>)>,
    root_q: &mut Query<&mut Transform, (With<HangarGliderRoot>, Without<HangarCamera>)>,
    wing_q: &mut Query<
        &mut Transform,
        (
            With<HangarWing>,
            Without<HangarGliderRoot>,
            Without<HangarCamera>,
        ),
    >,
    slot_q: &mut Query<(&HangarAcSlot, &mut Visibility), Without<HangarStageVis>>,
) {
    let Ok((mut cam, mut cam_tf)) = cam_q.single_mut() else {
        return;
    };
    cam.is_active = active;
    for mut v in stage_q.iter_mut() {
        *v = if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if !active {
        return;
    }
    if dragging {
        view.yaw += drag_delta.x * 0.008;
        view.pitch = (view.pitch + drag_delta.y * 0.006).clamp(0.08, 1.10);
    } else {
        view.yaw += time.delta_secs() * if showcase_main { 0.16 } else { 0.22 };
    }
    if wheel_delta.abs() > 0.0 {
        view.zoom = (view.zoom - wheel_delta * 1.1).clamp(7.5, 28.0);
    }
    let span = kind.span_scale();
    for mut wt in wing_q.iter_mut() {
        wt.scale = Vec3::new(span, 1.0, 1.0);
    }
    for (slot, mut vis) in slot_q.iter_mut() {
        *vis = if slot.0 == kind {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if let Some(mut bm) = materials.get_mut(&view.body_mat) {
        let b = livery.body_color();
        bm.base_color = Color::srgb(b[0], b[1], b[2]);
    }
    if let Some(mut tm) = materials.get_mut(&view.trim_mat) {
        let t = livery.trim_color();
        tm.base_color = Color::srgb(t[0], t[1], t[2]);
    }
    for mut rt in root_q.iter_mut() {
        rt.rotation = Quat::from_rotation_y(view.yaw);
    }
    let look_target = if showcase_main {
        Vec3::new(-2.4, 0.35, 0.0)
    } else {
        Vec3::new(-3.0, 0.2, 0.0)
    };
    let cam_dist = if showcase_main {
        (view.zoom * 1.05).clamp(13.0, 22.0)
    } else {
        view.zoom
    };
    let cam_pos = look_target
        + Vec3::new(
            1.7,
            cam_dist * view.pitch.sin(),
            cam_dist * view.pitch.cos(),
        );
    *cam_tf = Transform::from_translation(cam_pos).looking_at(look_target, Vec3::Y);
}
