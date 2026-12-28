//! Écran « briefing » : le dernier regard avant le décollage. Pour un remorquage : la liste de contrôle prévol (aide-mémoire,
//! elle ne bloque pas le départ), les signaux avec les vraies touches du pilote, le remorqueur et l'heure. Pour un départ en
//! vol : le résumé seul.

use bevy::{picking::hover::Hovered, prelude::*};

use crate::keybinds::{BindAction, key_label};
use crate::menu_data::{FIRST_HOUR, LAST_HOUR, Mode, TUGS};

use super::icones::{Icone, Icones};
use super::options_appareil;
use super::shell::*;
use super::theme::*;
use super::widgets::*;

pub const ECRAN: u32 = 5;
const A_DECOLLER: Act = act(ECRAN, 1);
const A_REMORQUEUR: Act = act(ECRAN, 2);
const A_HEURE: Act = act(ECRAN, 3);
/// Cases de la liste prévol : 10 + indice.
const A_CASE: u32 = 10;

pub const PREVOL: [&str; 6] = [
    "Harnais attaché",
    "Commandes libres",
    "Aérofreins verrouillés",
    "Compensateur au neutre",
    "Altimètre calé (QNH)",
    "Crochet testé",
];

/// Cases cochées de la liste prévol.
#[derive(Resource, Default)]
pub struct EtatBriefing {
    pub coches: [bool; 6],
}

fn case(c: &mut Commands, ic: &Icones, libelle: &str, cochee: bool, a: Act) -> Entity {
    let teinte = Teinte {
        repos: if cochee { ACCENT_FOND } else { SURFACE },
        survol: if cochee { ACCENT_FORT } else { SURFACE_SURVOL },
        actif: ACCENT_FOND,
        bord_repos: if cochee { ACCENT } else { BORDURE_FORTE },
        bord_actif: ACCENT,
    };
    let boite_case = c
        .spawn((
            Node {
                width: px(26),
                height: px(26),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(7)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(teinte.repos),
            BorderColor::all(teinte.bord_repos),
            Pickable::IGNORE,
        ))
        .id();
    if cochee {
        let k = icone(c, ic, Icone::Coche, 18.0, ACCENT);
        c.entity(boite_case).add_child(k);
    }
    let t = texte(
        c,
        libelle,
        T_CORPS,
        Graisse::Normal,
        if cochee { TEXTE } else { TEXTE_2 },
    );
    let e = c
        .spawn((
            Node {
                width: percent(100),
                height: px(44),
                column_gap: px(14),
                padding: UiRect::horizontal(px(8)),
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(R_CONTROLE)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            Teinte {
                repos: Color::NONE,
                survol: SURFACE,
                actif: SURFACE,
                bord_repos: Color::NONE,
                bord_actif: Color::NONE,
            },
            Etat::default(),
            BorderColor::all(Color::NONE),
            a,
            Cliquable { val: 0.0 },
            Focusable,
            Hovered::default(),
            Outline::new(px(2), px(2), Color::NONE),
        ))
        .id();
    avec(c, e, &[boite_case, t])
}

fn signal(c: &mut Commands, ic: &Icones, i: Icone, touche: &str, libelle: &str) -> Entity {
    let r = ligne(c, 14.0);
    c.entity(r).insert(Node {
        width: percent(100),
        height: px(44),
        column_gap: px(14),
        align_items: AlignItems::Center,
        ..default()
    });
    let ico = icone(c, ic, i, 22.0, ACCENT);
    let t = texte(c, libelle, T_CORPS, Graisse::Normal, TEXTE);
    c.entity(t).insert(Node {
        flex_grow: 1.0,
        ..default()
    });
    let k = c
        .spawn((
            Node {
                min_width: px(34),
                height: px(30),
                padding: UiRect::horizontal(px(10)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(7)),
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(BORDURE_FORTE),
            Pickable::IGNORE,
        ))
        .id();
    let tk = texte(c, touche, T_PETIT, Graisse::Gras, TEXTE);
    avec(c, k, &[tk]);
    avec(c, r, &[ico, t, k])
}

fn resume(c: &mut Commands, ic: &Icones, prep: &Preparation) -> Entity {
    let o = options_appareil::pour(prep.loadout.glider_kind());
    let col = colonne(c, 2.0);
    let mut kids = vec![
        etiquette_valeur(
            c,
            ic,
            Some(Icone::Pin),
            "Terrain",
            &format!("{} · {}", prep.terrain.nom, prep.terrain.ident),
            false,
        ),
        etiquette_valeur(c, ic, Some(Icone::Planeur), "Appareil", &o.nom, false),
    ];
    // Attribution demandée par les licences des relevés d'aérodrome.
    if crate::aerodrome::charger(&prep.terrain.ident).is_some() {
        kids.push(etiquette_valeur(
            c,
            ic,
            None,
            "Relevé du terrain",
            "© OpenStreetMap, IGN",
            false,
        ));
    }
    match prep.depart {
        Depart::Terrain => {
            if prep.loadout.mode() == Mode::Tow {
                kids.push(etiquette_valeur(
                    c,
                    ic,
                    Some(Icone::Planeur),
                    "Remorqueur",
                    TUGS[prep.loadout.tug % TUGS.len()].1,
                    false,
                ));
            }
        }
        Depart::Vol { agl_m, cap_deg } => {
            kids.push(etiquette_valeur(
                c,
                ic,
                Some(Icone::Montagne),
                "Départ en vol",
                &format!("{agl_m:.0} m sol · cap {cap_deg:.0}°"),
                false,
            ));
        }
    }
    avec(c, col, &kids)
}

pub fn construire(c: &mut Commands, ic: &Icones, e: &mut super::Ecrans) -> Entity {
    let prep = &*e.prep;
    let coches = e.etat_briefing.coches;
    let kb = &*e.touches;
    let remorquage = prep.depart == Depart::Terrain && prep.loadout.mode() == Mode::Tow;

    let racine = boite(
        c,
        Node {
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
    );
    let p = panneau(
        c,
        Node {
            width: px(if remorquage { 940 } else { 560 }),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(32)),
            row_gap: px(18),
            ..default()
        },
    );
    let titre_ligne = ligne(c, 14.0);
    let ico = icone(c, ic, Icone::Planeur, 30.0, ACCENT);
    let titre = texte(
        c,
        if remorquage {
            "Briefing remorquage"
        } else {
            "Briefing"
        },
        T_TITRE - 4.0,
        Graisse::Gras,
        TEXTE,
    );
    avec(c, titre_ligne, &[ico, titre]);
    let mut kids = vec![titre_ligne, separateur(c)];

    if remorquage {
        let colonnes = boite(
            c,
            Node {
                width: percent(100),
                column_gap: px(36),
                ..default()
            },
        );
        // Colonne de gauche : prévol.
        let gauche = colonne(c, 2.0);
        c.entity(gauche).insert(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
            ..default()
        });
        let t = texte(c, "Prévol", T_SOUS_TITRE - 2.0, Graisse::Gras, TEXTE);
        // CA-07 : ces cases sont déclaratives, le simulateur ne les contrôle pas. On le dit, pour qu'aucune ne passe pour une preuve.
        let note = texte(
            c,
            "À cocher vous-même : le simulateur ne les vérifie pas.",
            T_PETIT,
            Graisse::Normal,
            TEXTE_2,
        );
        let mut cases = vec![t, note];
        for (i, nom) in PREVOL.iter().enumerate() {
            cases.push(case(c, ic, nom, coches[i], act(ECRAN, A_CASE + i as u32)));
        }
        avec(c, gauche, &cases);
        // Colonne de droite : signaux.
        let droite = colonne(c, 2.0);
        c.entity(droite).insert(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
            ..default()
        });
        let t = texte(c, "Signaux", T_SOUS_TITRE - 2.0, Graisse::Gras, TEXTE);
        let signaux = [
            signal(
                c,
                ic,
                Icone::Droite,
                key_label(kb.key(BindAction::TowReady)),
                "Prêt au décollage",
            ),
            signal(
                c,
                ic,
                Icone::Fermer,
                key_label(kb.key(BindAction::Release)),
                "Larguer le câble",
            ),
            signal(
                c,
                ic,
                Icone::Retour,
                key_label(kb.key(BindAction::TowAbort)),
                "Interrompre le remorquage",
            ),
        ];
        let mut sv = vec![t];
        sv.extend(signaux);
        avec(c, droite, &sv);
        avec(c, colonnes, &[gauche, droite]);
        kids.push(colonnes);
        kids.push(separateur(c));
        // Remorqueur et heure.
        let noms: Vec<String> = TUGS.iter().map(|t| t.1.to_string()).collect();
        let choix = prep.loadout.tug % TUGS.len();
        let d = deroulant(c, ic, &noms, choix, A_REMORQUEUR);
        let boite_d = boite(
            c,
            Node {
                width: px(340),
                flex_shrink: 0.0,
                ..default()
            },
        );
        avec(c, boite_d, &[d]);
        let lab = texte(c, "Remorqueur", T_CORPS, Graisse::Normal, TEXTE_2);
        let r1 = ligne(c, 16.0);
        c.entity(r1).insert(Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        });
        avec(c, r1, &[lab, boite_d]);
        kids.push(r1);
    } else {
        kids.push(resume(c, ic, prep));
    }
    // Heure de la journée.
    let lab = texte(c, "Heure", T_CORPS, Graisse::Normal, TEXTE_2);
    let h = curseur(
        c,
        FIRST_HOUR as f32,
        LAST_HOUR as f32,
        1.0,
        prep.loadout.hour as f32,
        "h",
        0,
        A_HEURE,
    );
    let boite_h = boite(
        c,
        Node {
            width: px(420),
            ..default()
        },
    );
    avec(c, boite_h, &[h]);
    let r2 = ligne(c, 16.0);
    c.entity(r2).insert(Node {
        width: percent(100),
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    });
    avec(c, r2, &[lab, boite_h]);
    kids.push(r2);

    // Boutons.
    let retour = bouton(
        c,
        ic,
        StyleBouton::Secondaire,
        Some(Icone::Retour),
        "Retour",
        None,
        ACT_RETOUR,
        0.0,
    );
    let pret = bouton(
        c,
        ic,
        StyleBouton::Primaire,
        Some(Icone::Coche),
        "Décoller",
        None,
        A_DECOLLER,
        0.0,
    );
    let pied = boite(
        c,
        Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
    );
    avec(c, pied, &[retour, pret]);
    kids.push(pied);
    avec(c, p, &kids);
    avec(c, racine, &[p])
}

/// Actions de l'écran.
pub fn gerer(
    mut lus: MessageReader<UiEvt>,
    mut nav: ResMut<Nav>,
    mut etat: ResMut<EtatBriefing>,
    mut prep: ResMut<Preparation>,
    mut demande: ResMut<DemandeVol>,
) {
    if nav.ecran != Ecran::Briefing {
        return;
    }
    for e in lus.read() {
        if ecran_de(e.act) != ECRAN {
            continue;
        }
        match e.act {
            A_DECOLLER => demande.0 = Some(prep.arguments()),
            A_REMORQUEUR => prep.loadout.tug = e.val.max(0.0) as usize,
            A_HEURE => prep.loadout.hour = e.val.round() as u32,
            a => {
                let n = (a.0 & 0xff).saturating_sub(A_CASE) as usize;
                if (a.0 & 0xff) >= A_CASE && n < etat.coches.len() {
                    etat.coches[n] = !etat.coches[n];
                    nav.actualiser();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_actions_du_briefing_sont_distinctes() {
        for a in [A_DECOLLER, A_REMORQUEUR, A_HEURE] {
            assert_eq!(ecran_de(a), ECRAN);
            assert!(a.0 & 0xff < A_CASE);
        }
        assert!(A_CASE + PREVOL.len() as u32 <= 0xff);
    }

    #[test]
    fn la_prevol_a_six_points() {
        assert_eq!(PREVOL.len(), 6);
    }
}
