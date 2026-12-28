//! Affiches animées : quelques images empilées (ciel, sol, nuages, planeur, lambeaux proches) qui glissent chacune à son
//! allure et suivent un peu la souris. Elles habillent le chargement et l'accueil.
//!
//! Une affiche est un dossier `assets/menu/affiches/<nom>/` : des images de même cadrage (16:9) et `affiche.json`, qui les
//! liste de l'arrière vers l'avant avec leur mouvement. Remplacer une image suffit à changer l'affiche, sans toucher au code.
//! Les images livrées sont rendues par `tools/blender/affiches/monter.py`.

use std::f32::consts::TAU;
use std::path::PathBuf;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

const DOSSIER: &str = "assets/menu/affiches";
/// Largeur de la toile à laquelle se rapportent les déplacements d'`affiche.json` (pixels).
const TOILE: f32 = 2048.0;
const RAPPORT: f32 = 16.0 / 9.0;
/// Les couches débordent la fenêtre : la marge que les mouvements ne doivent pas dépasser.
const DEBORD: f32 = 1.09;
const MARGE: f32 = TOILE * (DEBORD - 1.0) * 0.5;
/// Déplacement d'une couche au premier plan quand la souris va d'un bord à l'autre (pixels de toile).
const SOURIS: f32 = 56.0;

/// Une image de l'affiche et son mouvement.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct Couche {
    pub image: String,
    /// 0 : très loin ; 1 : sous le nez. Règle la réponse à la souris.
    pub profondeur: f32,
    /// Vitesse de glissement (pixels de toile par seconde), bornée par la marge.
    pub derive: Vec2,
    /// Amplitude du balancement (pixels de toile) et sa période (s).
    pub balancement: Vec2,
    pub periode: f32,
    /// Balancement en roulis (degrés).
    pub roulis: f32,
    /// Respiration du grossissement (part par seconde au plus fort).
    pub zoom: f32,
}

/// Couches décrites par le texte d'un `affiche.json` (vide s'il est illisible).
pub fn lire(texte: &str) -> Vec<Couche> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(texte) else {
        return Vec::new();
    };
    let nombre =
        |x: Option<&serde_json::Value>| x.and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
    let couple = |x: Option<&serde_json::Value>| {
        Vec2::new(
            nombre(x.and_then(|a| a.get(0))),
            nombre(x.and_then(|a| a.get(1))),
        )
    };
    v.get("couches")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let image = c.get("image")?.as_str()?.to_string();
            // Un nom de fichier du dossier, rien d'autre.
            if image.contains(['/', '\\']) || image.contains("..") {
                return None;
            }
            Some(Couche {
                image,
                profondeur: nombre(c.get("profondeur")),
                derive: couple(c.get("derive")),
                balancement: couple(c.get("balancement")),
                periode: nombre(c.get("periode")).max(1.0),
                roulis: nombre(c.get("roulis")),
                zoom: nombre(c.get("zoom")),
            })
        })
        .collect()
}

fn racine() -> Option<PathBuf> {
    [PathBuf::from(DOSSIER), PathBuf::from("../..").join(DOSSIER)]
        .into_iter()
        .find(|p| p.is_dir())
}

/// Noms des affiches présentes, triés.
pub fn disponibles() -> Vec<String> {
    let Some(racine) = racine() else {
        return Vec::new();
    };
    let mut noms: Vec<String> = std::fs::read_dir(racine)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.path().join("affiche.json").is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    noms.sort();
    noms
}

/// Graine tirée de l'heure au premier appel, la même tout le long du lancement.
pub fn graine_du_lancement() -> u64 {
    static GRAINE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *GRAINE.get_or_init(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    })
}

/// Une affiche au choix d'après `graine` : elle change d'un lancement à l'autre.
pub fn choisir(graine: u64) -> Option<String> {
    let noms = disponibles();
    let rang = graine.checked_rem(noms.len() as u64)?;
    noms.get(rang as usize).cloned()
}

/// Construit les couches de l'affiche `nom` sous une racine plein écran, renvoyée avec ses images (arrière d'abord).
pub fn dresser(
    commands: &mut Commands,
    assets: &AssetServer,
    nom: &str,
) -> Option<(Entity, Vec<Entity>)> {
    let texte = std::fs::read_to_string(racine()?.join(nom).join("affiche.json")).ok()?;
    let couches = lire(&texte);
    if couches.is_empty() {
        return None;
    }
    let images: Vec<Entity> = couches
        .into_iter()
        .map(|c| {
            let chemin = format!("menu/affiches/{nom}/{}", c.image);
            commands
                .spawn((
                    ImageNode::new(assets.load(chemin)).with_mode(NodeImageMode::Stretch),
                    Node {
                        position_type: PositionType::Absolute,
                        ..default()
                    },
                    UiTransform::IDENTITY,
                    c,
                ))
                .id()
        })
        .collect();
    let racine = commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            // Calée au coin : le parent a souvent des marges intérieures.
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            overflow: Overflow::clip(),
            ..default()
        })
        .add_children(&images)
        .id();
    Some((racine, images))
}

/// Décalage (pixels de toile), grossissement et roulis (radians) d'une couche à l'instant `t`, souris en [-1, 1].
pub fn pose(c: &Couche, t: f32, souris: Vec2) -> (Vec2, f32, f32) {
    // Glissement : part à la vitesse demandée puis revient, sans jamais découvrir le bord.
    let borne = |v: f32| {
        if v == 0.0 {
            0.0
        } else {
            MARGE * (t * v / MARGE).sin()
        }
    };
    let phase = TAU * t / c.periode.max(1.0);
    let balancement = Vec2::new(
        c.balancement.x * (phase * 0.73).sin(),
        c.balancement.y * phase.sin(),
    );
    let regard = -souris * SOURIS * c.profondeur;
    let decalage = (Vec2::new(borne(c.derive.x), borne(c.derive.y)) + balancement + regard)
        .clamp(Vec2::splat(-MARGE), Vec2::splat(MARGE));
    let grossi = 1.0 + c.zoom * 20.0 * (0.5 - 0.5 * (TAU * t / 40.0).cos());
    let roulis = c.roulis.to_radians() * (phase * 0.91 + 1.0).sin();
    (decalage, grossi, roulis)
}

/// Taille (unités d'interface) d'une couche qui couvre la fenêtre, débord compris.
pub fn taille(fenetre: Vec2) -> Vec2 {
    let couvre = if fenetre.x / fenetre.y.max(1.0) > RAPPORT {
        Vec2::new(fenetre.x, fenetre.x / RAPPORT)
    } else {
        Vec2::new(fenetre.y * RAPPORT, fenetre.y)
    };
    couvre * DEBORD
}

/// Images de la dernière affiche dressée, gardées en mémoire : d'un écran au suivant, elles s'affichent sans attendre.
/// Vidé quand le vol commence.
#[derive(Resource, Default)]
pub struct Gardees(Vec<Handle<Image>>);

fn garder(mut gardees: ResMut<Gardees>, nouvelles: Query<&ImageNode, Added<Couche>>) {
    if !nouvelles.is_empty() {
        gardees.0 = nouvelles.iter().map(|i| i.image.clone()).collect();
    }
}

fn animer(
    time: Res<Time<Real>>,
    echelle: Res<UiScale>,
    fenetres: Query<&Window, With<PrimaryWindow>>,
    mut souris: Local<Vec2>,
    mut couches: Query<(&Couche, &mut Node, &mut UiTransform)>,
) {
    if couches.is_empty() {
        return;
    }
    let Ok(f) = fenetres.single() else { return };
    let unite = echelle.0.max(0.01);
    let fenetre = Vec2::new(f.width(), f.height()) / unite;
    let vise = f.cursor_position().map_or(Vec2::ZERO, |p| {
        (p / Vec2::new(f.width().max(1.0), f.height().max(1.0)) * 2.0 - Vec2::ONE)
            .clamp(Vec2::NEG_ONE, Vec2::ONE)
    });
    // La souris est lissée : l'affiche suit avec un temps de retard.
    let k = 1.0 - (-time.delta_secs() * 3.0).exp();
    *souris = souris.lerp(vise, k);
    let t = time.elapsed_secs_wrapped();
    let taille = taille(fenetre);
    let coin = (fenetre - taille) * 0.5;
    for (c, mut node, mut tf) in &mut couches {
        let voulu = (px(coin.x), px(coin.y), px(taille.x), px(taille.y));
        if (node.left, node.top, node.width, node.height) != voulu {
            (node.left, node.top, node.width, node.height) = voulu;
        }
        let (decalage, grossi, roulis) = pose(c, t, *souris);
        let d = decalage * taille.x / TOILE;
        tf.translation = Val2::px(d.x, d.y);
        tf.scale = Vec2::splat(grossi);
        tf.rotation = Rot2::radians(roulis);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Gardees>()
        .add_systems(Update, (garder, animer));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_affiches_livrees_sont_completes() {
        let noms = disponibles();
        assert!(noms.len() >= 2, "{noms:?}");
        for nom in noms {
            let dossier = racine().unwrap().join(&nom);
            let couches = lire(&std::fs::read_to_string(dossier.join("affiche.json")).unwrap());
            assert!(couches.len() >= 3, "{nom}");
            for c in couches {
                assert!(dossier.join(&c.image).is_file(), "{nom} : {}", c.image);
            }
        }
    }

    #[test]
    fn une_affiche_illisible_ou_hors_dossier_est_ecartee() {
        assert!(lire("pas du json").is_empty());
        assert!(lire(r#"{"couches":[{"image":"../x.png"}]}"#).is_empty());
        let c = &lire(r#"{"couches":[{"image":"a.webp","profondeur":0.5,"derive":[3,0]}]}"#)[0];
        assert_eq!(
            (c.profondeur, c.derive, c.periode),
            (0.5, Vec2::new(3.0, 0.0), 1.0)
        );
    }

    #[test]
    fn aucun_mouvement_ne_decouvre_le_bord() {
        let c = Couche {
            profondeur: 1.0,
            derive: Vec2::new(-26.0, 3.0),
            balancement: Vec2::new(40.0, 40.0),
            periode: 7.0,
            ..default()
        };
        for i in 0..2000 {
            let (d, grossi, _) = pose(&c, i as f32 * 0.17, Vec2::new(1.0, -1.0));
            assert!(d.x.abs() <= MARGE + 1e-3 && d.y.abs() <= MARGE + 1e-3 && grossi >= 1.0);
        }
        let t = taille(Vec2::new(1280.0, 1024.0));
        assert!(t.x >= 1280.0 && t.y >= 1024.0);
    }

    #[test]
    fn le_choix_reste_dans_la_liste() {
        let noms = disponibles();
        for g in 0..7 {
            assert!(noms.contains(&choisir(g).unwrap()));
        }
    }
}
