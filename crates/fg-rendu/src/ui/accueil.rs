//! Accueil : un panneau de verre à gauche avec les entrées principales, le hangar 3D vivant derrière. Rien d'autre.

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

fn entree(c: &mut Commands, ic: &Icones, i: Icone, libelle: &str, a: Act) -> Entity {
    let teinte = Teinte {
        repos: Color::NONE,
        survol: ACCENT_FOND,
        actif: ACCENT_FOND,
        bord_repos: Color::NONE,
        bord_actif: ACCENT,
    };
    let icone_e = icone(c, ic, i, 24.0, TEXTE_2);
    let nom = texte(c, libelle, 20.0, Graisse::Normal, TEXTE);
    let e = c
        .spawn((
            Node {
                width: percent(100),
                height: px(54),
                padding: UiRect::horizontal(px(18)),
                column_gap: px(18),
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
        ))
        .id();
    avec(c, e, &[icone_e, nom])
}

pub fn construire(c: &mut Commands, ic: &Icones) -> Entity {
    let racine = c
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                padding: UiRect::left(percent(5.5)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let p = panneau(
        c,
        Node {
            width: px(400),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(28)),
            row_gap: px(6),
            ..default()
        },
    );
    // Titre : l'accent souligne le second mot.
    let logo = c.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            padding: UiRect::bottom(px(10)),
            ..default()
        },
        Pickable::IGNORE,
    ));
    let logo = logo.id();
    let ligne_titre = ligne(c, 12.0);
    let planeur = icone(c, ic, Icone::Planeur, 34.0, ACCENT);
    let titre = texte(c, "Flight Glider", T_TITRE, Graisse::Gras, TEXTE);
    avec(c, ligne_titre, &[planeur, titre]);
    let trait_accent = c
        .spawn((
            Node {
                width: px(64),
                height: px(3),
                border_radius: BorderRadius::all(px(2)),
                ..default()
            },
            BackgroundColor(ACCENT),
            Pickable::IGNORE,
        ))
        .id();
    avec(c, logo, &[ligne_titre, trait_accent]);
    let sep = separateur(c);
    let entrees = [
        entree(c, ic, Icone::Planeur, "Vol express", A_EXPRESS),
        entree(c, ic, Icone::Globe, "Vol libre", A_VOL),
        entree(c, ic, Icone::Accueil, "Hangar", A_HANGAR),
        entree(c, ic, Icone::Academie, "Académie", A_ACADEMIE),
        entree(c, ic, Icone::Reglages, "Réglages", A_REGLAGES),
        entree(c, ic, Icone::Fermer, "Quitter", A_QUITTER),
    ];
    let liste = colonne(c, 4.0);
    c.entity(liste).insert(Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(4),
        margin: UiRect::top(px(10)),
        ..default()
    });
    avec(c, liste, &entrees);
    avec(c, p, &[logo, sep, liste]);
    c.entity(racine).add_child(p);
    // Version, discrète, en bas à gauche.
    let v = texte(
        c,
        format!("v{}", env!("CARGO_PKG_VERSION")),
        T_PETIT,
        Graisse::Normal,
        TEXTE_3,
    );
    c.entity(v).insert(Node {
        position_type: PositionType::Absolute,
        left: px(24),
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
