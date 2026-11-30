//! Plusieurs vues pour un poste de pilotage à plusieurs vidéoprojecteurs ou écrans : `--vues [fichier]`
//! (par défaut `config/vues.txt`). Chaque ligne décrit une vue : son orientation par rapport au regard du pilote (lacet,
//! tangage), son champ de vision **horizontal**, et la zone de la fenêtre qu'elle occupe (fractions de 0 à 1). La fenêtre est
//! typiquement étalée sur tous les projecteurs (bureau étendu). La première ligne est la vue de la caméra principale
//! (c'est elle qui porte l'interface), les suivantes sont des caméras supplémentaires qui suivent la même tête.
//!
//! Format : `nom = lacet=-40 tangage=0 champ=50 x=0 y=0 l=0.3333 h=1`, `#` commence un commentaire. Exemple à trois
//! écrans : voir `config/vues.exemple.txt`.
//!
//! Limite : projection symétrique par vue (chaque projecteur vise son écran en face de lui : lacet et champ réglés pour
//! cela) ; le décalage de lentille (projection hors axe) et la fusion des bords ne sont pas encore faits. Chaque vue
//! supplémentaire rend la scène une fois de plus : prévu pour une carte dédiée.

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
    fn le_champ_vertical_deduit_du_champ_horizontal() {
        // 90° horizontal à 16/9 : tan(45°) / 1,778 = 0,5625 → ≈ 58,7° vertical.
        let v = fov_vertical(90.0, 16.0 / 9.0).to_degrees();
        assert!((v - 58.7).abs() < 0.2, "{v}");
        // Carré : champs égaux.
        assert!((fov_vertical(60.0, 1.0).to_degrees() - 60.0).abs() < 1e-3);
        assert!(fov_vertical(60.0, 0.0).is_finite());
    }
}
