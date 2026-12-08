//! Correctifs du moteur repris de Veystralis (`vendor/`, voir `vendor/PROVENANCE.md`) et leur branchement dans le rendu.
//!
//! Tout ce qui dépend d'une interface propre au `vendor/` est derrière la fonctionnalité Cargo `moteur-vey` (active par
//! défaut) : sans elle, et sans le bloc `[patch.crates-io]` du `Cargo.toml` racine, on retrouve Bevy 0.20.1 tel que publié
//! (binaire de référence du banc A/B).
//!
//! **État par défaut : tout est éteint** (aucun gain démontré par le banc A/B). Interrupteurs : `FG_OMBRES=1`, `FG_PIPELINE_CACHE=1`,
//! `FG_BRUME=froxel`.
//!
//! - **Ombres du soleil en clipmap** (Élevé : 6 niveaux, jusqu'à ≈ 1,6 km ; Ultra : 8 niveaux, 4,4 km, contre 1,1 km en
//!   quatre cascades Bevy). Les niveaux sont calés sur une grille de 64 texels : leur matrice ne change pas tant que l'œil
//!   reste dans sa maille, donc pas de scintillement et une cascade dont rien n'a bougé n'est pas redessinée. Repli sur les
//!   cascades de `scene.rs` quand le budget adaptatif coupe l'allègement (palier ≥ 1), quand la qualité est Léger ou Moyen
//!   (ombres coupées) et sans `FG_OMBRES=1`.
//! - **Cache de pipelines du pilote** (Vulkan) : `FG_PIPELINE_CACHE=1` (dossier local de
//!   l'application) ou `FG_PIPELINE_CACHE=<dossier>`. Les pipelines déjà compilés sont relus au lancement suivant.
//! - **Brouillard en froxels** (option `FG_BRUME=froxel`, éteint par défaut) : grille de froxels (injection, intégration en
//!   calcul, composition) au lieu du raymarch plein écran de Bevy, pour la brume d'été.
//! - `MainPassResolutionOverride` pour SSAO/SSR : correctif du moteur seul (aucun appelant tant que l'upscaleur n'existe
//!   pas ; sans le composant, aucun effet).
//! - Rechargement à chaud des shaders du moteur : fonctionnalité Cargo `dev-shaders` (outil de développement).

use bevy::prelude::*;

/// À appeler tout au début de `main`, avant la création de la fenêtre et du moteur de rendu : pose les variables lues par le
/// moteur modifié (cache de pipelines). Ne fait rien sans la fonctionnalité `moteur-vey`.
pub fn preparer() {
    #[cfg(feature = "moteur-vey")]
    vey::preparer();
}

pub fn plugin(app: &mut App) {
    #[cfg(feature = "moteur-vey")]
    vey::plugin(app);
    #[cfg(not(feature = "moteur-vey"))]
    let _ = app;
}

#[cfg(feature = "moteur-vey")]
mod vey {
    use std::sync::atomic::Ordering::Relaxed;

    use bevy::light::cascade::Cascade;
    use bevy::light::{
        CascadeShadowConfig, Cascades, DirectionalLight, FogVolume, SimulationLightSystems,
        VolumetricFog, VolumetricLight,
    };
    use bevy::prelude::*;

    use crate::gfx::{AdaptiveBudget, GfxSettings, Quality};
    use crate::scene::MainCamera;
    use crate::sky::SunLight;

    /// Pas de la grille de calage, en texels.
    const PAS_TEXELS: f32 = 64.0;
    /// Marge sur la distance couverte, en pas de grille : l'œil est au plus à `√2 / 2` pas du centre calé.
    const MARGE_PAS: f32 = 0.71;
    /// Recouvrement des niveaux pour le fondu (part de la borne lointaine).
    const RECOUVREMENT: f32 = 0.2;
    /// Définition d'un niveau : celle de `DirectionalLightShadowMap` posée par `gfx::apply_settings` pour Élevé et Ultra.
    const TAILLE: f32 = 2048.0;

    fn env(nom: &str) -> Option<String> {
        std::env::var(nom).ok().filter(|v| !v.trim().is_empty())
    }

    pub fn preparer() {
        // Éteint par défaut : le banc A/B n'a montré aucun gain de chargement (voir la PR). `FG_PIPELINE_CACHE=1` : dossier local
        // de l'application ; `FG_PIPELINE_CACHE=<dossier>` : ce dossier.
        let dossier = match env("FG_PIPELINE_CACHE") {
            None => return,
            Some(v) if v == "0" => return,
            Some(v) if v == "1" => std::env::var_os("LOCALAPPDATA").map(|d| {
                std::path::PathBuf::from(d)
                    .join("FlightGlider")
                    .join("cache-pipelines")
            }),
            Some(v) => Some(std::path::PathBuf::from(v)),
        };
        // La variable propre au moteur modifié prime si elle est déjà posée à la main.
        if std::env::var_os("VEY_PIPELINE_CACHE").is_some() {
            return;
        }
        if let Some(d) = dossier {
            // SAFETY : appelé en tout début de `main`, avant la création de tout fil ; personne ne lit l'environnement en même temps.
            unsafe { std::env::set_var("VEY_PIPELINE_CACHE", d) };
        }
    }

    pub fn plugin(app: &mut App) {
        app.add_systems(
            PostUpdate,
            caler_cascades
                .after(SimulationLightSystems::UpdateDirectionalLightCascades)
                .before(SimulationLightSystems::UpdateLightFrusta),
        );
        if env("FG_BRUME").is_some_and(|v| v == "froxel") {
            app.add_systems(PostUpdate, (brume_froxel, suivre_brume).chain());
        }
    }

    /// Géométrie de la clipmap.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Reglages {
        pub niveaux: usize,
        pub r0: f32,
        pub rapport: f32,
        pub min_texels: f32,
    }

    impl Reglages {
        /// Réglage de la qualité, ou `None` quand les cascades de `scene.rs` restent en place. Éteint par défaut : seul
        /// `FG_OMBRES=1` allume la clipmap (le banc A/B n'a pas pu la départager, voir la PR).
        pub fn pour(qualite: Quality, palier: u8) -> Option<Self> {
            if env("FG_OMBRES").is_none_or(|v| v != "1") {
                return None;
            }
            Self::plan(qualite, palier)
        }

        /// Géométrie de la clipmap pour une qualité et un palier du budget adaptatif, sans l'interrupteur.
        pub fn plan(qualite: Quality, palier: u8) -> Option<Self> {
            if palier > 0 {
                return None;
            }
            let (niveaux, r0, rapport) = match qualite {
                Quality::Ultra => (8, 2.0, 3.0),
                Quality::High => (6, 4.0, 3.3),
                Quality::Light | Quality::Medium => return None,
            };
            let niveaux = env("FG_OMBRES_NIVEAUX")
                .and_then(|v| v.parse::<usize>().ok())
                .map_or(niveaux, |n| n.clamp(1, 8));
            Some(Self {
                niveaux,
                r0,
                rapport,
                min_texels: 2.0,
            })
        }

        /// Demi-côté du niveau `k` (m).
        pub fn rayon(&self, k: usize) -> f32 {
            self.r0 * self.rapport.powi(k as i32)
        }

        /// Pas de calage du niveau `k` (m) : 64 texels.
        pub fn pas(&self, k: usize) -> f32 {
            PAS_TEXELS * 2.0 * self.rayon(k) / TAILLE
        }

        /// Borne lointaine (profondeur de vue) servie par le niveau `k`, pour une caméra de facteur `f`.
        pub fn borne(&self, k: usize, f: f32) -> f32 {
            (self.rayon(k) - MARGE_PAS * self.pas(k)) / f
        }
    }

    /// Rapport entre la distance de l'œil au point le plus éloigné d'une tranche du tronc et sa profondeur.
    pub fn facteur_tronc(fov: f32, aspect: f32) -> f32 {
        let t = (fov * 0.5).tan();
        (1.0 + t * t + (aspect * t) * (aspect * t)).sqrt()
    }

    /// Cascade du niveau de demi-côté `r`, calée sur la grille de pas `pas`, autour de l'œil `oeil` (monde).
    pub fn cascade_calee(
        world_from_light: Mat4,
        oeil: Vec3,
        r: f32,
        pas: f32,
        taille: f32,
    ) -> Cascade {
        let light_from_world = world_from_light.transpose();
        let p = light_from_world.transform_point3(oeil);
        let cale = |v: f32| (v / pas).round() * pas;
        // Plan proche (côté lumière : +z) à `r + pas` au-dessus de l'œil calé ; profondeur 2 (r + pas). Les occulteurs
        // au-delà du plan proche sont écrasés sur lui (profondeur non bornée des ombres directionnelles de Bevy).
        let centre = Vec3::new(cale(p.x), cale(p.y), cale(p.z) + r + pas);
        let profondeur = 2.0 * (r + pas);
        let diametre = 2.0 * r;
        let lt = world_from_light.transpose();
        let cascade_from_world =
            Mat4::from_cols(lt.x_axis, lt.y_axis, lt.z_axis, (-centre).extend(1.0));
        let world_from_cascade = Mat4::from_cols(
            world_from_light.x_axis,
            world_from_light.y_axis,
            world_from_light.z_axis,
            world_from_light * centre.extend(1.0),
        );
        let clip_from_cascade = Mat4::from_cols(
            Vec4::new(2.0 / diametre, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 2.0 / diametre, 0.0, 0.0),
            Vec4::new(0.0, 0.0, profondeur.recip(), 0.0),
            Vec4::new(0.0, 0.0, 1.0, 1.0),
        );
        Cascade {
            world_from_cascade,
            clip_from_cascade,
            clip_from_world: clip_from_cascade * cascade_from_world,
            texel_size: diametre / taille,
        }
    }

    /// Cascades de `scene.rs` mémorisées avant le premier remplacement, pour y revenir.
    #[derive(Default)]
    struct Origine {
        config: Option<(Vec<f32>, f32, f32)>,
        cascades_actives: bool,
    }

    /// Remplace les cascades calculées par Bevy par la clipmap calée, ou rend la main à Bevy.
    #[allow(clippy::type_complexity)]
    fn caler_cascades(
        reglages_gfx: Option<Res<GfxSettings>>,
        budget: Option<Res<AdaptiveBudget>>,
        vues: Query<(Entity, &GlobalTransform, &Projection, &Camera)>,
        mut lumieres: Query<
            (
                &GlobalTransform,
                &DirectionalLight,
                &mut CascadeShadowConfig,
                &mut Cascades,
            ),
            With<SunLight>,
        >,
        mut origine: Local<Origine>,
    ) {
        let Some(gfx) = reglages_gfx else { return };
        let palier = budget
            .as_ref()
            .map_or(0, |b| if b.active { b.tier } else { 0 });
        let plan = Reglages::pour(gfx.quality, palier);
        // Les drapeaux de cache du moteur n'ont de sens qu'avec la clipmap (matrices stables).
        let actif = plan.is_some();
        if actif != origine.cascades_actives {
            origine.cascades_actives = actif;
            bevy::pbr::DIRECTIONAL_SHADOW_CACHE_ENABLED.store(
                actif && env("FG_OMBRES_GARDE").is_none_or(|v| v != "0"),
                Relaxed,
            );
            let texels = plan.map_or(0.0, |p| p.min_texels);
            bevy::light::DIRECTIONAL_SHADOW_MIN_TEXELS.store(texels.to_bits(), Relaxed);
        }
        let Some(r) = plan else {
            // Retour aux cascades d'origine : Bevy les recalcule seul à chaque image à partir de `bounds`.
            if let Some((bounds, recouvrement, minimum)) = origine.config.take() {
                for (_, _, mut config, _) in &mut lumieres {
                    config.bounds.clone_from(&bounds);
                    config.overlap_proportion = recouvrement;
                    config.minimum_distance = minimum;
                }
            }
            return;
        };
        let vues: Vec<(Entity, Vec3, f32)> = vues
            .iter()
            .filter(|(_, _, _, c)| c.is_active)
            .filter_map(|(e, t, p, _)| match p {
                Projection::Perspective(p) => {
                    Some((e, t.translation(), facteur_tronc(p.fov, p.aspect_ratio)))
                }
                _ => None,
            })
            .collect();
        let f = vues.iter().map(|v| v.2).fold(1.0f32, f32::max);
        let bornes: Vec<f32> = (0..r.niveaux).map(|k| r.borne(k, f)).collect();
        for (t, l, mut config, mut cascades) in &mut lumieres {
            if !l.shadow_maps_enabled {
                continue;
            }
            if origine.config.is_none() {
                origine.config = Some((
                    config.bounds.clone(),
                    config.overlap_proportion,
                    config.minimum_distance,
                ));
            }
            if config.bounds != bornes || config.overlap_proportion != RECOUVREMENT {
                config.bounds.clone_from(&bornes);
                config.overlap_proportion = RECOUVREMENT;
                config.minimum_distance = 0.1;
            }
            let world_from_light = Mat4::from_quat(t.rotation());
            cascades.cascades.clear();
            for (vue, oeil, _) in &vues {
                let liste = (0..r.niveaux)
                    .map(|k| cascade_calee(world_from_light, *oeil, r.rayon(k), r.pas(k), TAILLE))
                    .collect();
                cascades.cascades.insert(*vue, liste);
            }
        }
    }

    /// Volume de brouillard qui suit la caméra principale.
    #[derive(Component)]
    struct VolumeSuivi;

    fn reglage(nom: &str, defaut: f32) -> f32 {
        env(nom).and_then(|v| v.parse().ok()).unwrap_or(defaut)
    }

    /// Pose le brouillard en froxels sur la caméra principale (Élevé et Ultra), le retire sinon.
    #[allow(clippy::type_complexity)]
    fn brume_froxel(
        mut commands: Commands,
        gfx: Option<Res<GfxSettings>>,
        cams: Query<(Entity, Has<VolumetricFog>), With<MainCamera>>,
        volumes: Query<Entity, With<VolumeSuivi>>,
        soleils: Query<(Entity, Has<VolumetricLight>), With<SunLight>>,
    ) {
        let Some(gfx) = gfx else { return };
        let actif = matches!(gfx.quality, Quality::High | Quality::Ultra);
        for (cam, a) in &cams {
            if actif && !a {
                // Grille : Ultra 160x90x64, Élevé 128x72x48 ; ni ombres des lumières locales ni poussière (aucune lampe, ciel clair).
                let grille = if gfx.quality == Quality::Ultra {
                    UVec3::new(160, 90, 64)
                } else {
                    UVec3::new(128, 72, 48)
                };
                commands.entity(cam).insert(VolumetricFog {
                    ambient_color: Color::srgb(0.55, 0.68, 0.9),
                    ambient_intensity: reglage("FG_BRUME_AMBIANT", 0.0),
                    jitter: 0.0,
                    froxel: true,
                    froxel_far: reglage("FG_BRUME_PORTEE", 8_000.0),
                    froxel_temporal: 0.9,
                    froxel_grid: grille,
                    froxel_local_shadows: false,
                    froxel_dust: false,
                    ..default()
                });
            } else if !actif && a {
                commands.entity(cam).remove::<VolumetricFog>();
            }
        }
        if !actif {
            for e in &volumes {
                commands.entity(e).despawn();
            }
        } else if volumes.is_empty() {
            commands.spawn((
                VolumeSuivi,
                FogVolume {
                    fog_color: Color::srgb(0.85, 0.9, 1.0),
                    density_factor: reglage("FG_BRUME_DENSITE", 0.00006),
                    absorption: 0.02,
                    scattering: 0.6,
                    scattering_asymmetry: 0.75,
                    light_intensity: reglage("FG_BRUME_LUMIERE", 0.2),
                    height_falloff: reglage("FG_BRUME_HAUTEUR", 0.0006),
                    up: Vec3::Y,
                    ..default()
                },
                Transform::default(),
                Visibility::default(),
            ));
        }
        for (e, a) in &soleils {
            if actif && !a {
                commands.entity(e).insert(VolumetricLight);
            } else if !actif && a {
                commands.entity(e).remove::<VolumetricLight>();
            }
        }
    }

    /// Le volume (cube unité mis à l'échelle) se centre sur la caméra principale.
    fn suivre_brume(
        cams: Query<&GlobalTransform, With<MainCamera>>,
        mut volumes: Query<&mut Transform, With<VolumeSuivi>>,
    ) {
        let Some(gt) = cams.iter().next() else { return };
        let taille = 2.0 * reglage("FG_BRUME_PORTEE", 8_000.0);
        for mut t in &mut volumes {
            *t = Transform::from_translation(gt.translation()).with_scale(Vec3::splat(taille));
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn soleil() -> Mat4 {
            Mat4::from_quat(Quat::from_euler(EulerRot::YXZ, 0.7, -0.9, 0.0))
        }

        fn ultra() -> Reglages {
            Reglages {
                niveaux: 8,
                r0: 2.0,
                rapport: 3.0,
                min_texels: 2.0,
            }
        }

        #[test]
        fn matrice_identique_dans_la_maille() {
            let r = ultra();
            let w = soleil();
            let a = cascade_calee(w, Vec3::new(10.0, 2.0, -3.0), r.rayon(0), r.pas(0), TAILLE);
            // Moins d'un quart de pas plus loin (0,125 m au niveau 0) : même matrice au bit près.
            let b = cascade_calee(
                w,
                Vec3::new(10.01, 2.005, -3.01),
                r.rayon(0),
                r.pas(0),
                TAILLE,
            );
            assert_eq!(
                a.clip_from_world.to_cols_array(),
                b.clip_from_world.to_cols_array()
            );
        }

        #[test]
        fn la_maille_suit_l_oeil() {
            let r = ultra();
            let w = soleil();
            let a = cascade_calee(w, Vec3::ZERO, r.rayon(0), r.pas(0), TAILLE);
            let b = cascade_calee(w, Vec3::new(1.0, 0.0, 0.0), r.rayon(0), r.pas(0), TAILLE);
            assert_ne!(
                a.clip_from_world.to_cols_array(),
                b.clip_from_world.to_cols_array()
            );
        }

        #[test]
        fn l_oeil_et_la_borne_restent_dans_la_cascade() {
            let r = ultra();
            let w = soleil();
            let f = facteur_tronc(1.0, 16.0 / 9.0);
            for k in 0..r.niveaux {
                let oeil = Vec3::new(123.4, -5.6, 78.9);
                let c = cascade_calee(w, oeil, r.rayon(k), r.pas(k), TAILLE);
                let d = r.borne(k, f) * f;
                for dir in [
                    Vec3::X,
                    Vec3::NEG_X,
                    Vec3::Y,
                    Vec3::NEG_Y,
                    Vec3::Z,
                    Vec3::NEG_Z,
                ] {
                    let p = c.clip_from_world.project_point3(oeil + dir * d * 0.999);
                    assert!(
                        p.x.abs() <= 1.0 && p.y.abs() <= 1.0 && (0.0..=1.0).contains(&p.z),
                        "niveau {k} {dir:?} {p:?}"
                    );
                }
            }
        }

        #[test]
        fn portees_annoncees() {
            // Ultra : 4 374 m de demi-côté au dernier niveau ; Élevé : 6 niveaux, environ 1,6 km.
            assert_eq!(ultra().rayon(7), 4374.0);
            let eleve = Reglages::plan(Quality::High, 0).expect("élevé : clipmap");
            assert_eq!(eleve.niveaux, 6);
            assert!((eleve.rayon(5) - 1_568.0).abs() < 5.0);
        }

        #[test]
        fn repli_sans_clipmap() {
            assert!(Reglages::plan(Quality::Medium, 0).is_none());
            assert!(Reglages::plan(Quality::Light, 0).is_none());
            assert!(Reglages::plan(Quality::Ultra, 1).is_none());
            assert!(Reglages::plan(Quality::Ultra, 0).is_some());
        }
    }
}
