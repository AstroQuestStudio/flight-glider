//! Accueil : une affiche animée plein écran (voir [`super::affiche`]), un grand titre et les entrées à gauche.

use bevy::prelude::*;

use super::icones::{Icone, Icones};
use super::shell::*;
use super::theme::*;
use super::widgets::*;

pub const ECRAN: u32 = 1;
const A_EXPRESS: Act = act(ECRAN, 1);
const A_VOL: Act = act(ECRAN, 2);
const A_HANGAR: Act = act(ECRAN, 3);
const A_ACADEMIE: Act = act(ECRAN, 4);
const A_REGLAGES: Act = act(ECRAN, 5);
const A_QUITTER: Act = act(ECRAN, 6);

/// Arguments d'un vol rapide : mêmes options que l'ancien menu.
pub fn arguments_rapides(academie: bool, donnees_lyon: bool) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if donnees_lyon {
        v.push("--lyon".into());
    }
    let extra: &[&str] = if academie {
        &["--formation", "standard", "--cap", "0"]
    } else {
        &["--remorque", "--cap", "0", "--adaptatif"]
    };
    v.extend(extra.iter().map(|s| s.to_string()));
    v
}

/// Entrée qui avance d'un pas quand la souris ou le clavier la désigne.
#[derive(Component)]
pub struct Glisse(f32);

/// Voile bleu nuit d'opacité `a` : ce qui rend le texte lisible sur l'affiche.
pub fn voile(a: f32) -> Color {
    Color::srgba(0.015, 0.028, 0.055, a)
}

fn entree(c: &mut Commands, ic: &Icones, i: Icone, libelle: &str, detail: &str, a: Act) -> Entity {
    let teinte = Teinte {
        repos: Color::NONE,
        survol: ACCENT_FOND,
        actif: ACCENT_FOND,
        bord_repos: Color::NONE,
        bord_actif: ACCENT,
    };
    let icone_e = icone(c, ic, i, 30.0, ACCENT);
    let nom = texte(c, libelle, 27.0, Graisse::Gras, TEXTE);
    let sous = texte(c, detail, 15.0, Graisse::Normal, TEXTE_2);
    let bloc = colonne(c, 0.0);
    avec(c, bloc, &[nom, sous]);
    let e = c
        .spawn((
            Node {
                width: percent(100),
                height: px(68),
                padding: UiRect::horizontal(px(20)),
                column_gap: px(22),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(R_CONTROLE + 2.0)),
                ..default()
            },
            BackgroundColor(teinte.repos),
            BorderColor::all(teinte.bord_repos),
            teinte,
            Etat::default(),
            a,
            Cliquable { val: 0.0 },
            Focusable,
            bevy::picking::hover::Hovered::default(),
            Outline::new(px(2), px(2), Color::NONE),
            (UiTransform::IDENTITY, Glisse(0.0)),
        ))
        .id();
    avec(c, e, &[icone_e, bloc])
}

/// Décale en douceur l'entrée désignée.
pub fn glisser(
    time: Res<Time<Real>>,
    mut entrees: Query<(
        &bevy::picking::hover::Hovered,
        &Outline,
        &mut Glisse,
        &mut UiTransform,
    )>,
) {
    let k = 1.0 - (-time.delta_secs() * 14.0).exp();
    for (survol, contour, mut g, mut tf) in &mut entrees {
        let vise = if survol.get() || contour.color.alpha() > 0.0 {
            14.0
        } else {
            0.0
        };
        if (g.0 - vise).abs() > 0.05 {
            g.0 += (vise - g.0) * k;
            tf.translation = Val2::px(g.0, 0.0);
        }
    }
}

fn bande(c: &mut Commands, node: Node, degrade: LinearGradient) -> Entity {
    c.spawn((node, BackgroundGradient::from(degrade), Pickable::IGNORE))
        .id()
}

pub fn construire(c: &mut Commands, ic: &Icones, assets: &AssetServer, graine: u64) -> Entity {
    let racine = c
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::left(percent(5.5)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    // L'affiche, puis les voiles : à gauche sous les entrées, en bas sous la version.
    if let Some((affiche, _)) =
        super::affiche::choisir(graine).and_then(|n| super::affiche::dresser(c, assets, &n))
    {
        c.entity(affiche).insert(Pickable::IGNORE);
        c.entity(racine).add_child(affiche);
    }
    let gauche = bande(
        c,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(58),
            height: percent(100),
            ..default()
        },
        LinearGradient::to_right(vec![
            ColorStop::new(voile(0.90), percent(0)),
            ColorStop::new(voile(0.66), percent(55)),
            ColorStop::new(voile(0.0), percent(100)),
        ]),
    );
    let bas = bande(
        c,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            bottom: px(0),
            width: percent(100),
            height: percent(20),
            ..default()
        },
        LinearGradient::to_top(vec![
            ColorStop::new(voile(0.70), percent(0)),
            ColorStop::new(voile(0.0), percent(100)),
        ]),
    );
    avec(c, racine, &[gauche, bas]);

    let bloc = c
        .spawn((
            Node {
                width: px(480),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let surtitre = texte(c, "SIMULATEUR DE VOL À VOILE", 17.0, Graisse::Gras, ACCENT);
    let titre = c
        .spawn((
            Text::new("FLIGHT GLIDER"),
            crate::ui::face(92.0),
            TextColor(TEXTE),
            TextShadow::default(),
            Pickable::IGNORE,
        ))
        .id();
    let trait_accent = c
        .spawn((
            Node {
                width: px(96),
                height: px(4),
                margin: UiRect::bottom(px(26)),
                border_radius: BorderRadius::all(px(2)),
                ..default()
            },
            BackgroundColor(ACCENT),
            Pickable::IGNORE,
        ))
        .id();
    let entrees = [
        entree(
            c,
            ic,
            Icone::Planeur,
            "Vol express",
            "Remorqué et lâché : vous pilotez tout de suite",
            A_EXPRESS,
        ),
        entree(
            c,
            ic,
            Icone::Globe,
            "Vol libre",
            "Choisissez un aérodrome, la météo et l'heure",
            A_VOL,
        ),
        entree(
            c,
            ic,
            Icone::Accueil,
            "Hangar",
            "Vos planeurs, leurs versions et leurs couleurs",
            A_HANGAR,
        ),
        entree(
            c,
            ic,
            Icone::Academie,
            "Académie",
            "Apprendre pas à pas avec un instructeur",
            A_ACADEMIE,
        ),
        entree(
            c,
            ic,
            Icone::Reglages,
            "Réglages",
            "Image, commandes, son et aides",
            A_REGLAGES,
        ),
        entree(
            c,
            ic,
            Icone::Fermer,
            "Quitter",
            "Ranger le planeur au hangar",
            A_QUITTER,
        ),
    ];
    avec(c, bloc, &[surtitre, titre, trait_accent]);
    avec(c, bloc, &entrees);
    c.entity(racine).add_child(bloc);
    // Version, discrète, en bas à droite.
    let v = texte(
        c,
        format!("v{}", env!("CARGO_PKG_VERSION")),
        T_PETIT,
        Graisse::Normal,
        TEXTE_2,
    );
    c.entity(v).insert(Node {
        position_type: PositionType::Absolute,
        right: px(24),
        bottom: px(18),
        ..default()
    });
    c.entity(racine).add_child(v);
    racine
}

/// Les actions de l'accueil.
pub fn gerer(
    mut lus: MessageReader<UiEvt>,
    mut nav: ResMut<Nav>,
    prep: Res<Preparation>,
    mut demande: ResMut<DemandeVol>,
    mut sortie: MessageWriter<AppExit>,
) {
    for e in lus.read() {
        if ecran_de(e.act) != ECRAN || nav.ecran != Ecran::Accueil {
            continue;
        }
        match e.act {
            A_EXPRESS => demande.0 = Some(arguments_rapides(false, prep.donnees_lyon)),
            A_ACADEMIE => demande.0 = Some(arguments_rapides(true, prep.donnees_lyon)),
            A_VOL => nav.aller(Ecran::Carte),
            A_HANGAR => nav.aller(Ecran::Hangar),
            A_REGLAGES => nav.aller(Ecran::Reglages),
            A_QUITTER => {
                sortie.write(AppExit::Success);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_vol_express_est_un_remorquage_et_l_academie_une_formation() {
        let v = arguments_rapides(false, false);
        assert!(v.contains(&"--remorque".to_string()));
        let a = arguments_rapides(true, true);
        assert_eq!(a[0], "--lyon");
        assert!(a.contains(&"--formation".to_string()));
    }

    #[test]
    fn les_actions_de_l_accueil_sont_distinctes_et_hors_retour() {
        let toutes = [
            A_EXPRESS, A_VOL, A_HANGAR, A_ACADEMIE, A_REGLAGES, A_QUITTER,
        ];
        for (i, a) in toutes.iter().enumerate() {
            assert_eq!(ecran_de(*a), ECRAN);
            assert!(!toutes[i + 1..].contains(a));
            assert_ne!(*a, ACT_RETOUR);
        }
    }
}
