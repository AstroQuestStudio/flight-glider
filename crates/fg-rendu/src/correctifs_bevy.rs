//! Correctifs appliqués à Bevy sans le recopier : on remplace des lignes fautives dans ses programmes de carte graphique
//! dès qu'ils sont chargés. Chaque correctif vise une ligne exacte ; si une nouvelle version de Bevy l'a changée, rien
//! n'est touché et le journal le dit.

use std::borrow::Cow;

use bevy::{
    ecs::entity::EntityHashMap,
    pbr::generate::{GeneratorBindGroups, downsampling_system},
    prelude::*,
    render::{Render, RenderApp, RenderSystems},
    shader::{Shader, Source},
};

/// Étalonnage par zones (Bevy 0.20.1, `sectional_color_grading`) : dans le fondu ombres → tons moyens, le poids des
/// ombres est écrit dans `levels.z` (hautes lumières) au lieu de `levels.x`. Tout réglage qui diffère d'une zone à
/// l'autre fait alors un saut net dans l'image.
const FICHIER: &str = "tonemapping.wesl";
const FAUX: &str = "levels.z = 1.0 - levels.y;";
const JUSTE: &str = "levels.x = 1.0 - levels.y;";

/// Le texte corrigé, ou `None` si la ligne fautive n'y est pas exactement une fois.
fn corriger(source: &str) -> Option<String> {
    (source.matches(FAUX).count() == 1).then(|| source.replace(FAUX, JUSTE))
}

/// La sonde de lumière du ciel (`GeneratedEnvironmentMapLight`, dont celle de l'atmosphère) est refiltrée à chaque image
/// par Bevy. Le ciel change lentement : on la refiltre à chaque image au début, le temps que tout soit prêt, puis une fois
/// sur [`SONDE_PERIODE`]. Les cartes filtrées restent en place entre deux.
const SONDE_DEBUT: u32 = 120;
const SONDE_PERIODE: u32 = 30;

/// Faut-il refiltrer une sonde vue pour la `n`-ième image ?
fn refiltrer(n: u32) -> bool {
    n < SONDE_DEBUT || n.is_multiple_of(SONDE_PERIODE)
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, etalonnage);
    if let Some(rendu) = app.get_sub_app_mut(RenderApp) {
        rendu.add_systems(
            Render,
            espacer_la_sonde
                .after(RenderSystems::PrepareBindGroups)
                .before(downsampling_system),
        );
    }
}

/// Retire les liaisons du filtrage les images où il est inutile : Bevy les recrée à l'image suivante.
fn espacer_la_sonde(
    mut commands: Commands,
    sondes: Query<Entity, With<GeneratorBindGroups>>,
    mut ages: Local<EntityHashMap<u32>>,
) {
    for e in &sondes {
        let n = ages.entry(e).or_insert(0);
        if !refiltrer(*n) {
            commands.entity(e).remove::<GeneratorBindGroups>();
        }
        *n = n.wrapping_add(1);
    }
}

fn etalonnage(
    mut evenements: MessageReader<AssetEvent<Shader>>,
    mut shaders: ResMut<Assets<Shader>>,
) {
    for e in evenements.read() {
        let AssetEvent::Added { id } = e else {
            continue;
        };
        let Some(s) = shaders.get(*id) else { continue };
        if !s.path.ends_with(FICHIER) {
            continue;
        }
        let Source::Wesl(texte) = &s.source else {
            continue;
        };
        if !texte.contains("fn sectional_color_grading") {
            continue;
        }
        match corriger(texte) {
            Some(corrige) => {
                if let Some(mut s) = shaders.get_mut(*id) {
                    s.source = Source::Wesl(Cow::Owned(corrige));
                    info!("correctif Bevy : étalonnage par zones");
                }
            }
            None => warn!("correctif Bevy de l'étalonnage sans objet : à revoir ou à retirer"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_sonde_est_filtree_au_debut_puis_par_intervalles() {
        assert!((0..SONDE_DEBUT).all(refiltrer));
        let apres = (SONDE_DEBUT..SONDE_DEBUT + 10 * SONDE_PERIODE)
            .filter(|&n| refiltrer(n))
            .count();
        assert_eq!(apres, 10);
    }

    #[test]
    fn seule_la_ligne_fautive_change() {
        let source = "levels.y = a;\n levels.z = 1.0 - levels.y;\n levels.y = 1.0 - levels.z;";
        assert_eq!(
            corriger(source).unwrap(),
            "levels.y = a;\n levels.x = 1.0 - levels.y;\n levels.y = 1.0 - levels.z;"
        );
        assert!(corriger("levels.x = 1.0 - levels.y;").is_none());
    }
}
