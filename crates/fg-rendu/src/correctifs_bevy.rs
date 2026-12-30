//! Correctifs appliqués à Bevy sans le recopier : on remplace des lignes fautives dans ses programmes de carte graphique
//! dès qu'ils sont chargés. Chaque correctif vise une ligne exacte ; si une nouvelle version de Bevy l'a changée, rien
//! n'est touché et le journal le dit.

use std::borrow::Cow;

use bevy::{
    prelude::*,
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

pub fn plugin(app: &mut App) {
    app.add_systems(Update, etalonnage);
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
    fn seule_la_ligne_fautive_change() {
        let source = "levels.y = a;\n levels.z = 1.0 - levels.y;\n levels.y = 1.0 - levels.z;";
        assert_eq!(
            corriger(source).unwrap(),
            "levels.y = a;\n levels.x = 1.0 - levels.y;\n levels.y = 1.0 - levels.z;"
        );
        assert!(corriger("levels.x = 1.0 - levels.y;").is_none());
    }
}
