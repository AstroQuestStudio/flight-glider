//! Écran « hangar » : le planeur 3D posé au sol (rotation à la souris), les vignettes des appareils en bas, le panneau de
//! configuration à droite. Le panneau n'affiche que les options que l'appareil possède (`options_appareil`).

use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    picking::hover::{HoverMap, Hovered},
    picking::pointer::PointerId,
    prelude::*,
    window::PrimaryWindow,
};

use crate::menu_data::{GliderKind, GliderLivery};

use super::icones::{Icone, Icones};
use super::options_appareil::{self, OptionsAppareil};
use super::scene_hangar::VueHangar;
use super::shell::*;
use super::theme::*;
use super::widgets::*;

pub const ECRAN: u32 = 2;
const A_APPAREIL: Act = act(ECRAN, 1);
const A_LIVREE: Act = act(ECRAN, 2);
const A_EAU: Act = act(ECRAN, 3);
const A_SUIVANT: Act = act(ECRAN, 4);
const A_ENVERGURE: Act = act(ECRAN, 5);
const A_WINGLETS: Act = act(ECRAN, 6);
const A_PILOTE: Act = act(ECRAN, 7);
const A_CENTRAGE: Act = act(ECRAN, 8);
const A_TABLEAU: Act = act(ECRAN, 9);

fn nom_livree(l: GliderLivery) -> &'static str {
    match l {
        GliderLivery::CompetitionRed => "Rouge",
        GliderLivery::AlpineBlue => "Bleu",
        GliderLivery::SchoolOrange => "Orange",
        GliderLivery::CarbonSilver => "Carbone",
    }
}

/// Portrait à charger : la construction des écrans n'a pas accès aux ressources.
#[derive(Component)]
pub struct Portrait(pub String);

/// Chemin du portrait d'une version (rendu par `tools/blender/affiches/vignettes.py`).
pub fn portrait(kind: GliderKind) -> String {
    format!("menu/vignettes/{}.webp", kind.fiche().code)
}

/// Charge les portraits demandés.
pub fn charger_portraits(
    mut commands: Commands,
    assets: Res<AssetServer>,
    nouveaux: Query<(Entity, &Portrait), Added<Portrait>>,
) {
    for (e, p) in &nouveaux {
        commands
            .entity(e)
            .insert(ImageNode::new(assets.load(p.0.clone())));
    }
}

fn vignette(c: &mut Commands, image: String, nom: &str, choisie: bool, a: Act, val: f32) -> Entity {
    let teinte = Teinte {
        // Opaques : derrière, le hangar est en plein jour.
        repos: if choisie { VERRE_CHOISI } else { VERRE },
        survol: if choisie { VERRE_CHOISI } else { VERRE_PROFOND },
        actif: VERRE_CHOISI,
        bord_repos: if choisie { ACCENT } else { BORDURE },
        bord_actif: ACCENT,
    };
    let i = c
        .spawn((
            Portrait(image),
            Node {
                width: px(140),
                height: px(70),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let t = texte(
        c,
        nom,
        T_CORPS,
        Graisse::Gras,
        if choisie { TEXTE } else { TEXTE_2 },
    );
    let e = c
        .spawn((
            Node {
                // Six vignettes tiennent à gauche du panneau dès 1280 px de large.
                width: px(156),
                height: px(112),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: px(4),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(R_CONTROLE + 4.0)),
                ..default()
            },
            BackgroundColor(teinte.repos),
            BorderColor::all(teinte.bord_repos),
            teinte,
            Etat {
                actif: choisie,
                inactif: false,
            },
            a,
            Cliquable { val },
            Focusable,
            Hovered::default(),
            Outline::new(px(2), px(2), Color::NONE),
            Pickable {
                should_block_lower: true,
                is_hoverable: true,
            },
        ))
        .id();
    avec(c, e, &[i, t])
}

fn titre_reglage(c: &mut Commands, ic: &Icones, i: Icone, nom: &str) -> Entity {
    let r = ligne(c, 10.0);
    let ico = icone(c, ic, i, 18.0, TEXTE_3);
    let t = texte(c, nom, T_CORPS, Graisse::Normal, TEXTE_2);
    avec(c, r, &[ico, t])
}

pub fn construire(c: &mut Commands, ic: &Icones, e: &mut super::Ecrans) -> Entity {
    let prep = &*e.prep;
    let kind = prep.loadout.glider_kind();
    let opt = options_appareil::pour(kind);
    construire_avec(c, ic, prep, &opt)
}

/// Construit l'écran pour des options données (testable avec des options complètes).
pub fn construire_avec(
    c: &mut Commands,
    ic: &Icones,
    prep: &Preparation,
    opt: &OptionsAppareil,
) -> Entity {
    let kind = prep.loadout.glider_kind();
    let racine = boite(
        c,
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
    );

    // Retour, en haut à gauche.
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
    let pos = boite(
        c,
        Node {
            position_type: PositionType::Absolute,
            top: px(24),
            left: px(28),
            border_radius: BorderRadius::all(px(R_CONTROLE)),
            ..default()
        },
    );
    c.entity(pos).insert(BackgroundColor(VERRE));
    avec(c, pos, &[retour]);

    // Vignettes des appareils, en bas.
    let rangee = boite(
        c,
        Node {
            position_type: PositionType::Absolute,
            bottom: px(28),
            left: px(28),
            column_gap: px(12),
            ..default()
        },
    );
    // Une vignette par planeur : la première version de chaque famille.
    let mut vs = Vec::new();
    for (n, k) in GliderKind::ALL.iter().enumerate() {
        if k.versions().next() != Some(*k) {
            continue;
        }
        let choisie = k.fiche().famille == kind.fiche().famille;
        let nom = &k.identite().nom_court;
        // La famille choisie montre la version en cours, les autres leur première.
        let image = portrait(if choisie { kind } else { *k });
        vs.push(vignette(c, image, nom, choisie, A_APPAREIL, n as f32));
    }
    avec(c, rangee, &vs);

    // Panneau de configuration, à droite.
    let p = panneau(
        c,
        Node {
            position_type: PositionType::Absolute,
            top: px(24),
            right: px(28),
            width: px(420),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(24)),
            row_gap: px(12),
            ..default()
        },
    );
    let mut kids = Vec::new();
    let nom = texte(c, &opt.nom, T_TITRE - 4.0, Graisse::Gras, TEXTE);
    kids.push(nom);
    if let Some(t) = &opt.type_appareil {
        kids.push(texte(c, t, T_CORPS, Graisse::Normal, TEXTE_2));
    }
    if opt.provisoire {
        kids.push(texte(
            c,
            "Modèle 3D et polaire provisoires",
            T_PETIT,
            Graisse::Normal,
            ALERTE,
        ));
    }
    kids.push(separateur(c));
    let m = |v: Option<f64>, f: &dyn Fn(f64) -> String| match v {
        Some(x) => (f(x), false),
        None => ("inconnu".to_string(), true),
    };
    let (t, inc) = m(opt.envergure_m, &|x| {
        format!("{} m", crate::menu_data::fr(x, 1))
    });
    kids.push(etiquette_valeur(
        c,
        ic,
        Some(Icone::Envergure),
        "Envergure",
        &t,
        inc,
    ));
    let (t, inc) = m(opt.masse_max_kg, &|x| {
        format!("{} kg", crate::menu_data::fr_int(x.round() as i64))
    });
    kids.push(etiquette_valeur(
        c,
        ic,
        Some(Icone::Masse),
        "Masse maximale",
        &t,
        inc,
    ));
    let (t, inc) = m(opt.finesse_max, &|x| {
        format!("≈ {}", crate::menu_data::fr(x, 0))
    });
    kids.push(etiquette_valeur(
        c,
        ic,
        Some(Icone::Planeur),
        "Finesse maximale",
        &t,
        inc,
    ));
    kids.push(separateur(c));

    // Options propres à l'appareil.
    if opt.envergures.len() > 1 {
        kids.push(titre_reglage(c, ic, Icone::Envergure, "Version"));
        let noms: Vec<&str> = opt.envergures.iter().map(|x| x.libelle.as_str()).collect();
        let choisie = opt.envergures.iter().position(|x| x.id == kind.code());
        kids.push(segments(c, &noms, choisie, A_ENVERGURE));
    }
    if opt.winglets {
        kids.push(titre_reglage(c, ic, Icone::Planeur, "Winglets"));
        kids.push(segments(
            c,
            &["Sans", "Avec"],
            Some(prep.config.winglets as usize),
            A_WINGLETS,
        ));
    }
    kids.push(titre_reglage(c, ic, Icone::Palette, "Livrée"));
    let noms: Vec<&str> = opt.liverees.iter().map(|l| nom_livree(*l)).collect();
    let actuelle = opt
        .liverees
        .iter()
        .position(|l| *l == prep.loadout.livery_kind());
    kids.push(segments(c, &noms, actuelle, A_LIVREE));
    let gradins = opt.gradins_ballast();
    if !gradins.is_empty() {
        kids.push(titre_reglage(c, ic, Icone::Masse, "Ballast d'eau"));
        let noms: Vec<String> = gradins.iter().map(|g| format!("{g} kg")).collect();
        let noms_ref: Vec<&str> = noms.iter().map(String::as_str).collect();
        let actif = gradins.iter().position(|g| *g == prep.eau_kg);
        kids.push(segments(c, &noms_ref, actif, A_EAU));
    }
    if let Some(pl) = &opt.masse_pilote {
        kids.push(titre_reglage(c, ic, Icone::Masse, "Masse du pilote"));
        kids.push(curseur(
            c,
            pl.min,
            pl.max,
            pl.pas,
            prep.config.masse_pilote_kg,
            "kg",
            0,
            A_PILOTE,
        ));
    }
    if let Some(pl) = &opt.centrage {
        kids.push(titre_reglage(c, ic, Icone::Visee, "Centrage"));
        kids.push(curseur(
            c,
            pl.min,
            pl.max,
            pl.pas,
            prep.config.centrage_m,
            "m",
            2,
            A_CENTRAGE,
        ));
    }
    if opt.tableaux_de_bord.len() > 1 {
        kids.push(titre_reglage(c, ic, Icone::Accueil, "Tableau de bord"));
        let noms: Vec<&str> = opt
            .tableaux_de_bord
            .iter()
            .map(|x| x.libelle.as_str())
            .collect();
        kids.push(segments(c, &noms, Some(prep.config.tableau), A_TABLEAU));
    }
    if opt.immatriculation {
        kids.push(etiquette_valeur(
            c,
            ic,
            Some(Icone::Etoile),
            "Immatriculation",
            &prep.config.immatriculation,
            false,
        ));
    }
    avec(c, p, &kids);

    // Suite : le briefing, en bas à droite.
    let suivant = bouton(
        c,
        ic,
        StyleBouton::Primaire,
        None,
        "Suivant",
        Some(Icone::Droite),
        A_SUIVANT,
        0.0,
    );
    let pos_suivant = boite(
        c,
        Node {
            position_type: PositionType::Absolute,
            bottom: px(28),
            right: px(28),
            ..default()
        },
    );
    avec(c, pos_suivant, &[suivant]);
    avec(c, racine, &[pos, rangee, p, pos_suivant])
}

/// Actions de l'écran.
pub fn gerer(mut lus: MessageReader<UiEvt>, mut nav: ResMut<Nav>, mut prep: ResMut<Preparation>) {
    if nav.ecran != Ecran::Hangar {
        return;
    }
    for e in lus.read() {
        if ecran_de(e.act) != ECRAN {
            continue;
        }
        let n = e.val.max(0.0) as usize;
        match e.act {
            A_APPAREIL => {
                if n < GliderKind::ALL.len() && prep.loadout.glider != n {
                    prep.loadout.glider = n;
                    prep.eau_kg = 0;
                    nav.actualiser();
                }
            }
            A_LIVREE => {
                if n < GliderLivery::ALL.len() {
                    prep.loadout.livery = n;
                    nav.actualiser();
                }
            }
            A_EAU => {
                let o = options_appareil::pour(prep.loadout.glider_kind());
                if let Some(g) = o.gradins_ballast().get(n) {
                    prep.eau_kg = *g;
                    nav.actualiser();
                }
            }
            A_ENVERGURE => {
                let choisie = prep.loadout.glider_kind().versions().nth(n);
                if let Some(k) = choisie {
                    prep.loadout.glider = k as usize;
                    prep.eau_kg = 0;
                    nav.actualiser();
                }
            }
            A_WINGLETS => {
                prep.config.winglets = n == 1;
                nav.actualiser();
            }
            A_PILOTE => prep.config.masse_pilote_kg = e.val,
            A_CENTRAGE => prep.config.centrage_m = e.val,
            A_TABLEAU => {
                prep.config.tableau = n;
                nav.actualiser();
            }
            A_SUIVANT => nav.aller(Ecran::Briefing),
            _ => {}
        }
    }
}

/// Rotation du planeur à la souris (glisser), zoom à la molette ; la vue garde de l'inertie.
#[allow(clippy::too_many_arguments)]
pub fn rotation_souris(
    nav: Option<Res<Nav>>,
    temps: Res<Time>,
    souris: Res<ButtonInput<MouseButton>>,
    mouvement: Res<AccumulatedMouseMotion>,
    molette: Res<AccumulatedMouseScroll>,
    hover: Res<HoverMap>,
    fenetre: Query<&Window, With<PrimaryWindow>>,
    vue: Option<ResMut<VueHangar>>,
    mut en_cours: Local<bool>,
) {
    let (Some(nav), Some(mut vue)) = (nav, vue) else {
        return;
    };
    if nav.ecran != Ecran::Hangar {
        *en_cours = false;
        return;
    }
    let libre = fenetre
        .single()
        .is_ok_and(|f| f.cursor_position().is_some())
        && hover.get(&PointerId::Mouse).is_none_or(|m| m.is_empty());
    if souris.just_pressed(MouseButton::Left) && libre {
        *en_cours = true;
    }
    if !souris.pressed(MouseButton::Left) {
        *en_cours = false;
    }
    let dt = temps.delta_secs().max(1e-3);
    if *en_cours {
        let d = mouvement.delta;
        vue.yaw += d.x * 0.008;
        vue.pitch = (vue.pitch + d.y * 0.004)
            .clamp(0.02, 0.85)
            .min(super::scene_hangar::tangage_max(vue.dist));
        vue.vitesse_yaw = (d.x * 0.008 / dt).clamp(-6.0, 6.0);
        vue.repos = 4.0;
    }
    if libre && molette.delta.y != 0.0 {
        let pas = match molette.unit {
            MouseScrollUnit::Line => molette.delta.y,
            MouseScrollUnit::Pixel => molette.delta.y / 40.0,
        };
        vue.dist = (vue.dist * (-pas * 0.08).exp()).clamp(7.0, 24.0);
    }
}

#[cfg(test)]
mod portraits {
    use super::*;

    #[test]
    fn chaque_version_a_son_portrait() {
        for k in GliderKind::ALL {
            let f = std::path::Path::new("../../assets").join(portrait(k));
            assert!(f.is_file(), "{}", f.display());
        }
    }
}
