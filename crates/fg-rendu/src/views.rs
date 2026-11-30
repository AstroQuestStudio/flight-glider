//! Plusieurs vues pour un poste de pilotage à plusieurs vidéoprojecteurs ou écrans : `--vues [fichier]`
//! (par défaut `config/vues.txt`). Chaque ligne décrit une vue : son orientation par rapport au regard du pilote (lacet,
//! tangage), son champ de vision **horizontal**, et la zone de la fenêtre qu'elle occupe (fractions de 0 à 1). La fenêtre est
//! typiquement étalée sur tous les projecteurs (bureau étendu). La première ligne est la vue de la caméra principale
//! (c'est elle qui porte l'interface), les suivantes sont des caméras supplémentaires qui suivent la même tête.
//!
//! Format : `nom = lacet=-40 tangage=0 champ=50 x=0 y=0 l=0.3333 h=1`, `#` commence un commentaire. Exemple à trois
//! écrans : voir `config/vues.exemple.txt`.
//!
//! **Fusion des bords** (projecteurs qui se recouvrent) : `fondu_g=0.1 fondu_d=0.1` (ou `fondu=0.1` pour les deux) assombrit
//! la bande de bord de la vue (fraction de sa largeur) avec une courbe qui tient compte du gamma 2,2 : la somme des deux
//! projecteurs donne une lumière uniforme dans le recouvrement. Il faut que les champs des vues voisines se recouvrent
//! réellement (champ plus large que l'écran, même contenu dans la bande). **Vérifié en capture seulement, pas avec de vrais
//! projecteurs.**
//!
//! Limite : projection symétrique par vue (chaque projecteur vise son écran en face de lui : lacet et champ réglés pour
//! cela) ; le décalage de lentille (projection hors axe) et la correction géométrique d'un écran courbe ne sont pas faits.
//! Chaque vue supplémentaire rend la scène une fois de plus : prévu pour une carte dédiée.

use bevy::{
    camera::{Exposure, Viewport},
    prelude::*,
    window::PrimaryWindow,
};

use crate::scene::MainCamera;

#[derive(Clone, Debug, PartialEq)]
pub struct ViewCfg {
    pub name: String,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    /// Champ de vision horizontal (degrés).
    pub fov_h_deg: f32,
    /// Zone de la fenêtre, en fractions (origine en haut à gauche).
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Largeur (fraction de la vue) de la bande de bord assombrie à gauche et à droite, pour la fusion des projecteurs.
    pub blend_l: f32,
    pub blend_r: f32,
}

/// Opacité du voile noir à la position `u` de la bande de fusion (0 = au bord extérieur de la vue, 1 = à l'intérieur de la
/// bande). Le mélange de l'interface se fait **en lumière linéaire** (tampon de fenêtre sRGB) : une opacité `1 − u` multiplie
/// donc la lumière par `u`, et les deux projecteurs voisins (`u` et `1 − u`) s'additionnent en lumière uniforme. La courbe de
/// gamma des projecteurs s'applique ensuite aux deux de la même façon.
pub fn blend_alpha(u: f32) -> f32 {
    1.0 - u.clamp(0.0, 1.0)
}

/// Rampe d'opacité en texture (256 × 1, noir, alpha de 1 au bord extérieur à 0 à l'intérieur de la bande).
fn blend_ramp_image() -> Image {
    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    };
    let n = 256usize;
    let mut data = Vec::with_capacity(n * 4);
    for i in 0..n {
        let u = i as f32 / (n - 1) as f32;
        data.extend([0, 0, 0, (blend_alpha(u) * 255.0).round() as u8]);
    }
    let mut img = Image::new(
        Extent3d {
            width: n as u32,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

/// Lit le fichier des vues. Une ligne illisible est une erreur qui nomme sa ligne ; les valeurs sont bornées.
pub fn parse(text: &str) -> Result<Vec<ViewCfg>, String> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let at = |m: &str| format!("ligne {} : {m} ({raw:?})", i + 1);
        let (name, rest) = line
            .split_once('=')
            .ok_or_else(|| at("attendu « nom = lacet=… champ=… »"))?;
        let mut v = ViewCfg {
            name: name.trim().to_string(),
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            fov_h_deg: 60.0,
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
            blend_l: 0.0,
            blend_r: 0.0,
        };
        if v.name.is_empty() {
            return Err(at("nom de vue vide"));
        }
        for word in rest.split_whitespace() {
            let (k, val) = word
                .split_once('=')
                .ok_or_else(|| at(&format!("option illisible « {word} »")))?;
            let x: f32 = val
                .replace(',', ".")
                .parse()
                .map_err(|_| at(&format!("valeur non numérique « {val} »")))?;
            if !x.is_finite() {
                return Err(at("valeur non finie"));
            }
            match k {
                "lacet" => v.yaw_deg = x.clamp(-180.0, 180.0),
                "tangage" => v.pitch_deg = x.clamp(-89.0, 89.0),
                "champ" => v.fov_h_deg = x.clamp(10.0, 170.0),
                "x" => v.x = x.clamp(0.0, 0.99),
                "y" => v.y = x.clamp(0.0, 0.99),
                "l" => v.w = x.clamp(0.01, 1.0),
                "h" => v.h = x.clamp(0.01, 1.0),
                "fondu" => {
                    v.blend_l = x.clamp(0.0, 0.4);
                    v.blend_r = v.blend_l;
                }
                "fondu_g" => v.blend_l = x.clamp(0.0, 0.4),
                "fondu_d" => v.blend_r = x.clamp(0.0, 0.4),
                _ => return Err(at(&format!("option inconnue « {k} »"))),
            }
        }
        // La zone reste dans la fenêtre.
        v.w = v.w.min(1.0 - v.x).max(0.01);
        v.h = v.h.min(1.0 - v.y).max(0.01);
        out.push(v);
    }
    if out.is_empty() {
        return Err("aucune vue dans le fichier".into());
    }
    Ok(out)
}

/// Champ vertical (radians) qui donne le champ horizontal voulu pour un rapport largeur/hauteur donné.
pub fn fov_vertical(fov_h_deg: f32, aspect: f32) -> f32 {
    let half_h = (fov_h_deg.to_radians() * 0.5).tan();
    2.0 * (half_h / aspect.max(0.05)).atan()
}

#[derive(Resource, Default)]
pub struct Views(pub Vec<ViewCfg>);

/// Caméra supplémentaire (indice dans `Views`, ≥ 1).
#[derive(Component)]
pub struct ViewCamera(pub usize);

/// Crée une caméra par vue au-delà de la première, avec les mêmes réglages que la caméra principale.
pub fn spawn_views(mut commands: Commands, views: Res<Views>) {
    for (i, v) in views.0.iter().enumerate().skip(1) {
        eprintln!(
            "vue {} : « {} » lacet {}°, champ {}°, zone x {} l {}",
            i, v.name, v.yaw_deg, v.fov_h_deg, v.x, v.w
        );
        commands.spawn((
            Camera3d::default(),
            Camera {
                order: i as isize,
                ..default()
            },
            Projection::Perspective(PerspectiveProjection {
                near: 0.4,
                far: 420_000.0,
                ..default()
            }),
            Msaa::Off,
            Exposure { ev100: 11.0 },
            DistanceFog {
                color: crate::scene::HAZE,
                falloff: FogFalloff::from_visibility_squared(70_000.0),
                ..default()
            },
            Transform::default(),
            ViewCamera(i),
        ));
    }
}

/// Voiles noirs en dégradé sur les bords des vues qui ont `fondu_*`. Chaque voile est une interface ciblée sur **la caméra 3D
/// de sa vue** (`UiTargetCamera`) : elle est tracée juste après la scène de cette vue, dans sa zone de fenêtre, sans
/// caméra supplémentaire (une caméra 2D de plus avec un autre MSAA faussait le mélange des vues voisines : essayé et mesuré).
/// Tourne une seule fois, quand toutes les caméras existent.
pub fn spawn_blend(
    mut commands: Commands,
    views: Res<Views>,
    mut images: ResMut<Assets<Image>>,
    main: Query<Entity, With<MainCamera>>,
    extra: Query<(Entity, &ViewCamera)>,
    mut done: Local<bool>,
) {
    if *done || views.0.len() < 2 {
        return;
    }
    let Ok(main) = main.single() else { return };
    if extra.iter().count() + 1 < views.0.len() {
        return;
    }
    *done = true;
    let ramp = images.add(blend_ramp_image());
    for (i, v) in views.0.iter().enumerate() {
        if v.blend_l <= 0.0 && v.blend_r <= 0.0 {
            continue;
        }
        let cam = if i == 0 {
            main
        } else {
            match extra.iter().find(|(_, vc)| vc.0 == i) {
                Some((e, _)) => e,
                None => continue,
            }
        };
        let root = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                UiTargetCamera(cam),
            ))
            .id();
        for (frac, left) in [(v.blend_l, true), (v.blend_r, false)] {
            if frac <= 0.0 {
                continue;
            }
            let band = commands
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: percent(frac * 100.0),
                        height: percent(100),
                        left: if left { px(0) } else { Val::Auto },
                        right: if left { Val::Auto } else { px(0) },
                        ..default()
                    },
                    ImageNode {
                        image: ramp.clone(),
                        flip_x: !left,
                        image_mode: NodeImageMode::Stretch,
                        ..default()
                    },
                ))
                .id();
            commands.entity(root).add_child(band);
        }
    }
}

/// Place chaque caméra : même position que la tête, orientation décalée de (lacet, tangage), zone de fenêtre et champ
/// vertical déduit du champ horizontal. La vue 0 est la caméra principale.
pub fn update_views(
    views: Res<Views>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut main: Query<
        (&mut Camera, &mut Projection, &Transform),
        (With<MainCamera>, Without<ViewCamera>),
    >,
    mut extra: Query<
        (&ViewCamera, &mut Camera, &mut Projection, &mut Transform),
        Without<MainCamera>,
    >,
) {
    if views.0.len() < 2 {
        return;
    }
    let Ok(win) = windows.single() else { return };
    let (ww, wh) = (win.physical_width() as f32, win.physical_height() as f32);
    let rect = |v: &ViewCfg| Viewport {
        physical_position: UVec2::new((v.x * ww) as u32, (v.y * wh) as u32),
        physical_size: UVec2::new(((v.w * ww) as u32).max(1), ((v.h * wh) as u32).max(1)),
        ..default()
    };
    let fov = |v: &ViewCfg| fov_vertical(v.fov_h_deg, (v.w * ww) / (v.h * wh).max(1.0));
    let Ok((mut cam, mut proj, main_t)) = main.single_mut() else {
        return;
    };
    let main_t = *main_t;
    let first = &views.0[0];
    cam.viewport = Some(rect(first));
    if let Projection::Perspective(p) = &mut *proj {
        p.fov = fov(first);
    }
    for (vc, mut cam, mut proj, mut t) in &mut extra {
        let Some(v) = views.0.get(vc.0) else { continue };
        cam.viewport = Some(rect(v));
        if let Projection::Perspective(p) = &mut *proj {
            p.fov = fov(v);
        }
        // Lacet autour de la verticale de la tête (axe Y du repère de la caméra), tangage autour de son axe X.
        let off = Quat::from_euler(
            EulerRot::YXZ,
            -v.yaw_deg.to_radians(),
            v.pitch_deg.to_radians(),
            0.0,
        );
        *t = Transform {
            translation: main_t.translation,
            rotation: main_t.rotation * off,
            scale: Vec3::ONE,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trois_ecrans_se_lisent() {
        let t = "# trois écrans\ngauche = lacet=-40 champ=50 x=0 l=0,3333\ncentre = champ=50 x=0.3333 l=0.3333\ndroite = lacet=40 champ=50 x=0.6666 l=0.3334\n";
        let v = parse(t).unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].name, "gauche");
        assert_eq!(v[0].yaw_deg, -40.0);
        assert!((v[0].w - 0.3333).abs() < 1e-6);
        assert_eq!(v[2].yaw_deg, 40.0);
        // La zone ne dépasse pas la fenêtre.
        assert!(
            v.iter()
                .all(|c| c.x + c.w <= 1.0 + 1e-6 && c.y + c.h <= 1.0 + 1e-6)
        );
    }

    #[test]
    fn les_erreurs_nomment_la_ligne_et_les_valeurs_sont_bornees() {
        for (t, mot) in [
            ("", "aucune vue"),
            ("sans egal", "attendu"),
            (" = lacet=1", "nom de vue vide"),
            ("a = lacet", "option illisible"),
            ("a = lacet=x", "non numérique"),
            ("a = lacet=NaN", "non finie"),
            ("a = couleur=1", "option inconnue"),
        ] {
            let e = parse(t).unwrap_err();
            assert!(e.contains(mot), "{t:?} → {e}");
        }
        let v = parse("a = lacet=999 champ=1 x=5 l=9 h=-3").unwrap();
        assert_eq!(v[0].yaw_deg, 180.0);
        assert_eq!(v[0].fov_h_deg, 10.0);
        assert!(v[0].x + v[0].w <= 1.0 + 1e-6 && v[0].h >= 0.01);
    }

    #[test]
    fn la_fusion_des_bords_donne_une_lumiere_uniforme() {
        // Deux projecteurs voisins : positions u et 1 − u dans la bande. Le mélange se fait en lumière linéaire : la lumière
        // transmise vaut 1 − alpha, et la somme des deux doit valoir 1 partout.
        for k in 0..=20 {
            let u = k as f32 / 20.0;
            let light = |u: f32| 1.0 - blend_alpha(u);
            assert!((light(u) + light(1.0 - u) - 1.0).abs() < 1e-6, "{u}");
        }
        assert!((blend_alpha(0.0) - 1.0).abs() < 1e-6 && blend_alpha(1.0).abs() < 1e-6);
        assert!(blend_alpha(0.3) > blend_alpha(0.6));
        // La texture de rampe : opaque au bord extérieur, transparente à l'intérieur.
        let img = blend_ramp_image();
        let d = img.data.as_ref().unwrap();
        assert_eq!((d[3], d[d.len() - 1]), (255, 0));
    }

    #[test]
    fn le_fondu_se_lit_et_reste_dans_les_bornes() {
        let v = parse(
            "a = fondu=0.1
b = fondu_g=0.2 fondu_d=9
c = champ=50",
        )
        .unwrap();
        assert_eq!((v[0].blend_l, v[0].blend_r), (0.1, 0.1));
        assert_eq!((v[1].blend_l, v[1].blend_r), (0.2, 0.4));
        assert_eq!((v[2].blend_l, v[2].blend_r), (0.0, 0.0));
    }

    #[test]
    fn le_champ_vertical_deduit_du_champ_horizontal() {
        // 90° horizontal à 16/9 : tan(45°) / 1,778 = 0,5625 → ≈ 58,7° vertical.
        let v = fov_vertical(90.0, 16.0 / 9.0).to_degrees();
        assert!((v - 58.7).abs() < 0.2, "{v}");
        // Carré : champs égaux.
        assert!((fov_vertical(60.0, 1.0).to_degrees() - 60.0).abs() < 1e-3);
        assert!(fov_vertical(60.0, 0.0).is_finite());
    }
}
