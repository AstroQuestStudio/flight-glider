//! Page « Graphismes », la même au menu principal et dans la pause en vol : un mode Simple (quelques choix parlants) et un
//! mode Avancé (chaque réglage, ce qu'il fait et son coût). Tout réglage affiché agit sur le rendu.
//!
//! Les coûts affichés (faible, moyen, fort) sont des estimations d'après la nature du calcul, pas des mesures sur la
//! machine du joueur ; le compteur d'images par seconde, lui, est mesuré.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    window::{MonitorSelection, WindowMode},
};

use crate::gfx::{AaMode, GfxSettings, Ombres, Quality};

use super::icones::Icones;
use super::shell::act;
use super::theme::*;
use super::widgets::*;

pub const ECRAN_GFX: u32 = 6;
const A_MODE: Act = act(ECRAN_GFX, 1);
const A_PRESET: Act = act(ECRAN_GFX, 2);
const A_AA: Act = act(ECRAN_GFX, 3);
const A_NETTETE: Act = act(ECRAN_GFX, 4);
const A_FORCE: Act = act(ECRAN_GFX, 5);
const A_ARBRES: Act = act(ECRAN_GFX, 6);
const A_BATI: Act = act(ECRAN_GFX, 7);
const A_SOL: Act = act(ECRAN_GFX, 8);
const A_OMBRES: Act = act(ECRAN_GFX, 9);
const A_PORTEE_OMBRES: Act = act(ECRAN_GFX, 10);
const A_CONTACT: Act = act(ECRAN_GFX, 11);
const A_HERBE: Act = act(ECRAN_GFX, 12);
const A_DENSITE: Act = act(ECRAN_GFX, 13);
const A_PORTEE_HERBE: Act = act(ECRAN_GFX, 14);
const A_NUAGES: Act = act(ECRAN_GFX, 15);
const A_HALO: Act = act(ECRAN_GFX, 16);
const A_ARBRES_DETAIL: Act = act(ECRAN_GFX, 17);
const A_BATI_DETAIL: Act = act(ECRAN_GFX, 18);
const A_CHAMP: Act = act(ECRAN_GFX, 19);
const A_VSYNC: Act = act(ECRAN_GFX, 20);
const A_COMPTEUR: Act = act(ECRAN_GFX, 21);
const A_DISTANCE: Act = act(ECRAN_GFX, 22);
const A_LISSAGE: Act = act(ECRAN_GFX, 23);
const A_PLEIN_ECRAN: Act = act(ECRAN_GFX, 24);

/// Les choix parlants du mode Simple : ce que chaque segment règle d'un coup.
const DISTANCES: [(&str, f64, f64); 4] = [
    ("Courte", 600.0, 3_000.0),
    ("Moyenne", 1_000.0, 4_500.0),
    ("Grande", 2_500.0, 6_000.0),
    ("Immense", 5_000.0, 9_000.0),
];
const HERBES: [(&str, f64, f32); 4] = [
    ("Aucune", 0.0, 1.0),
    ("Légère", 18.0, 0.7),
    ("Dense", 30.0, 1.0),
    ("Très dense", 45.0, 1.4),
];
const LISSAGES: [(&str, AaMode); 3] = [
    ("Aucun", AaMode::Off),
    ("Net", AaMode::SmaaHigh),
    ("Doux", AaMode::Taa),
];
const PREREGLAGES: [(Quality, &str, &str); 4] = [
    (Quality::Light, "Léger", "Portable ou carte intégrée"),
    (Quality::Medium, "Moyen", "PC courant"),
    (Quality::High, "Élevé", "Carte graphique dédiée"),
    (Quality::Ultra, "Ultra", "Grosse carte graphique"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cout {
    Nul,
    Faible,
    Moyen,
    Fort,
}

/// Ce que la page doit déclencher après une action.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effet {
    Rien,
    /// Un réglage a changé sans que la page ait à être redessinée (curseur en cours de glissement).
    Change,
    /// Un réglage a changé et la page doit être redessinée.
    Redessiner,
    Mode(bool),
    PleinEcran(bool),
}

/// Applique une action de la page aux réglages.
pub fn appliquer(a: Act, val: f32, s: &mut GfxSettings) -> Effet {
    let n = val.max(0.0).round() as usize;
    let oui = val >= 0.5;
    let avant = s.clone();
    let mut redessiner = true;
    match a {
        A_MODE => return Effet::Mode(n == 1),
        A_PLEIN_ECRAN => return Effet::PleinEcran(oui),
        A_PRESET => {
            if let Some(q) = Quality::ALL.get(n) {
                *s = s.avec_prereglage(*q);
            }
        }
        A_AA => {
            if let Some(m) = AaMode::ALL.get(n) {
                s.aa = *m;
            }
        }
        A_LISSAGE => {
            if let Some((_, m)) = LISSAGES.get(n) {
                s.aa = *m;
            }
        }
        A_DISTANCE => {
            if let Some((_, arbres, bati)) = DISTANCES.get(n) {
                s.tree_radius = *arbres;
                s.building_radius = *bati;
            }
        }
        A_HERBE => {
            if let Some((_, densite, portee)) = HERBES.get(n) {
                s.herbe_densite = *densite;
                s.herbe_portee = *portee;
            }
        }
        A_OMBRES => {
            if let Some(o) = Ombres::ALL.get(n) {
                s.ombres = *o;
            }
        }
        A_NUAGES => {
            if let Some(q) = Quality::ALL.get(n) {
                s.nuages = *q;
            }
        }
        A_NETTETE => s.sharpen = oui,
        A_CONTACT => s.contact = oui,
        A_HALO => s.eclat = oui,
        A_VSYNC => s.vsync = oui,
        A_COMPTEUR => s.compteur = oui,
        _ => {
            redessiner = false;
            match a {
                A_FORCE => s.nettete_force = val.clamp(0.1, 1.0),
                A_ARBRES => s.tree_radius = f64::from(val),
                A_BATI => s.building_radius = f64::from(val),
                A_SOL => s.micro = val,
                A_PORTEE_OMBRES => s.ombres_portee = val,
                A_DENSITE => s.herbe_densite = f64::from(val),
                A_PORTEE_HERBE => s.herbe_portee = val,
                A_ARBRES_DETAIL => s.arbres_detail = f64::from(val),
                A_BATI_DETAIL => s.batiments_detail = f64::from(val),
                A_CHAMP => s.champ = val,
                _ => {}
            }
        }
    }
    if *s == avant {
        Effet::Rien
    } else if redessiner {
        Effet::Redessiner
    } else {
        Effet::Change
    }
}

/// « Préréglage élevé » ou « Personnalisé », selon que les réglages s'en écartent.
pub fn texte_etat(s: &GfxSettings) -> String {
    let nom = PREREGLAGES
        .iter()
        .find(|p| p.0 == s.quality)
        .map_or("", |p| p.1);
    if s.est_prereglage() {
        format!("Préréglage {nom}")
    } else {
        let de = if nom.starts_with(['É', 'U']) {
            "d'"
        } else {
            "de "
        };
        format!("Personnalisé, à partir {de}{nom}")
    }
}

/// Texte « préréglage / personnalisé », mis à jour sans redessiner la page.
#[derive(Component)]
pub struct EtatPrereglage;

fn titre(c: &mut Commands, nom: &str) -> Entity {
    let t = texte(c, nom, T_PETIT, Graisse::Gras, ACCENT);
    c.entity(t).insert(Node {
        margin: UiRect::new(px(2), px(0), px(14), px(2)),
        flex_shrink: 0.0,
        ..default()
    });
    t
}

/// Trois points : combien le réglage coûte à la carte graphique.
fn points_cout(c: &mut Commands, cout: Cout) -> Entity {
    let (allumes, nom, couleur) = match cout {
        Cout::Nul => (0, "coût nul", TEXTE_3),
        Cout::Faible => (1, "coût faible", Color::srgb(0.45, 0.85, 0.55)),
        Cout::Moyen => (2, "coût moyen", ALERTE),
        Cout::Fort => (3, "coût fort", Color::srgb(1.0, 0.45, 0.38)),
    };
    let r = ligne(c, 4.0);
    for n in 0..3 {
        let p = boite(
            c,
            Node {
                width: px(7),
                height: px(7),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
        );
        c.entity(p).insert(BackgroundColor(if n < allumes {
            couleur
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.14)
        }));
        c.entity(r).add_child(p);
    }
    let t = texte(c, nom, 12.0, Graisse::Normal, couleur);
    c.entity(t).insert(Node {
        margin: UiRect::left(px(4)),
        ..default()
    });
    avec(c, r, &[t])
}

/// Une ligne de réglage : nom, ce qu'il fait, son coût, et le contrôle à droite. Un contrôle large passe dessous.
fn rangee(c: &mut Commands, nom: &str, aide: &str, cout: Cout, controle: Entity) -> Entity {
    let r = boite(
        c,
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(20),
            row_gap: px(8),
            flex_wrap: FlexWrap::Wrap,
            padding: UiRect::vertical(px(10)),
            border: UiRect::bottom(px(1)),
            ..default()
        },
    );
    c.entity(r).insert(BorderColor::all(SEPARATEUR));
    let gauche = boite(
        c,
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(3),
            flex_grow: 1.0,
            flex_basis: px(260),
            max_width: percent(100),
            ..default()
        },
    );
    let t = texte(c, nom, T_CORPS, Graisse::Gras, TEXTE);
    let a = texte(c, aide, T_PETIT, Graisse::Normal, TEXTE_2);
    let p = points_cout(c, cout);
    avec(c, gauche, &[t, a, p]);
    avec(c, r, &[gauche, controle])
}

#[allow(clippy::too_many_arguments)]
fn glissiere(
    c: &mut Commands,
    nom: &str,
    aide: &str,
    cout: Cout,
    (min, max, pas): (f32, f32, f32),
    val: f32,
    unite: &'static str,
    decimales: usize,
    a: Act,
) -> Entity {
    let s = curseur(c, min, max, pas, val, unite, decimales, a);
    let b = boite(
        c,
        Node {
            width: px(380),
            align_items: AlignItems::Center,
            ..default()
        },
    );
    avec(c, b, &[s]);
    rangee(c, nom, aide, cout, b)
}

fn choix(
    c: &mut Commands,
    nom: &str,
    aide: &str,
    cout: Cout,
    noms: &[&str],
    actif: Option<usize>,
    a: Act,
) -> Entity {
    let s = segments(c, noms, actif, a);
    rangee(c, nom, aide, cout, s)
}

fn bascule(c: &mut Commands, nom: &str, aide: &str, cout: Cout, on: bool, a: Act) -> Entity {
    let s = interrupteur(c, on, a);
    rangee(c, nom, aide, cout, s)
}

/// Les quatre grandes cartes de préréglage.
fn cartes(c: &mut Commands, s: &GfxSettings) -> Entity {
    let r = boite(
        c,
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            column_gap: px(10),
            align_items: AlignItems::Stretch,
            ..default()
        },
    );
    for (n, (q, nom, pour)) in PREREGLAGES.iter().enumerate() {
        let est = *q == s.quality;
        let teinte = Teinte {
            repos: if est { ACCENT_FOND } else { SURFACE },
            survol: if est { ACCENT_FORT } else { SURFACE_SURVOL },
            actif: ACCENT_FOND,
            bord_repos: if est { ACCENT } else { BORDURE },
            bord_actif: ACCENT,
        };
        let carte = c
            .spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    padding: UiRect::all(px(14)),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(R_CONTROLE + 2.0)),
                    ..default()
                },
                BackgroundColor(teinte.repos),
                BorderColor::all(teinte.bord_repos),
                teinte,
                Etat::default(),
            ))
            .id();
        interactif(c, carte, A_PRESET, n as f32);
        let t = texte(
            c,
            *nom,
            T_SOUS_TITRE,
            Graisse::Gras,
            if est { TEXTE } else { TEXTE_2 },
        );
        let d = texte(c, *pour, 13.0, Graisse::Normal, TEXTE_2);
        // Jauge de finesse : autant de barres que le rang du préréglage.
        let jauge = ligne(c, 3.0);
        c.entity(jauge).insert(Node {
            column_gap: px(3),
            align_items: AlignItems::FlexEnd,
            margin: UiRect::top(px(4)),
            ..default()
        });
        for k in 0..4 {
            let barre = boite(
                c,
                Node {
                    width: px(16),
                    height: px(5.0 + 3.0 * k as f32),
                    border_radius: BorderRadius::all(px(2)),
                    ..default()
                },
            );
            c.entity(barre).insert(BackgroundColor(if k <= n {
                if est { ACCENT } else { TEXTE_3 }
            } else {
                Color::srgba(1.0, 1.0, 1.0, 0.12)
            }));
            c.entity(jauge).add_child(barre);
        }
        avec(c, carte, &[t, d, jauge]);
        c.entity(r).add_child(carte);
    }
    r
}

/// Construit la page. `plein_ecran` est l'état réel de la fenêtre.
pub fn page(
    c: &mut Commands,
    ic: &Icones,
    s: &GfxSettings,
    avance: bool,
    plein_ecran: bool,
) -> Vec<Entity> {
    let _ = ic;
    let tete = boite(
        c,
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::bottom(px(10)),
            ..default()
        },
    );
    let etat = texte(c, texte_etat(s), T_CORPS, Graisse::Normal, TEXTE_2);
    c.entity(etat).insert(EtatPrereglage);
    let mode = segments(c, &["Simple", "Avancé"], Some(usize::from(avance)), A_MODE);
    avec(c, tete, &[etat, mode]);
    let mut v = vec![tete, cartes(c, s)];
    if avance {
        avancee(c, s, plein_ecran, &mut v);
    } else {
        simple(c, s, plein_ecran, &mut v);
    }
    v
}

fn simple(c: &mut Commands, s: &GfxSettings, plein_ecran: bool, v: &mut Vec<Entity>) {
    v.push(titre(c, "PAYSAGE"));
    let noms: Vec<&str> = DISTANCES.iter().map(|d| d.0).collect();
    let actif = DISTANCES
        .iter()
        .position(|d| d.1 == s.tree_radius && d.2 == s.building_radius);
    v.push(choix(
        c,
        "Distance de vue",
        "Jusqu'où les arbres et les bâtiments sont dessinés.",
        Cout::Fort,
        &noms,
        actif,
        A_DISTANCE,
    ));
    let noms: Vec<&str> = HERBES.iter().map(|d| d.0).collect();
    let actif = HERBES
        .iter()
        .position(|d| d.1 == s.herbe_densite && (d.1 == 0.0 || d.2 == s.herbe_portee));
    v.push(choix(
        c,
        "Herbe",
        "Les brins autour du terrain, qui plient sous le vent.",
        Cout::Moyen,
        &noms,
        actif,
        A_HERBE,
    ));
    let noms: Vec<&str> = Ombres::ALL.iter().map(|o| o.display()).collect();
    v.push(choix(
        c,
        "Ombres",
        "Ombres portées du soleil : arbres, bâtiments, ailes.",
        Cout::Fort,
        &noms,
        Ombres::ALL.iter().position(|o| *o == s.ombres),
        A_OMBRES,
    ));
    v.push(titre(c, "IMAGE"));
    let noms: Vec<&str> = LISSAGES.iter().map(|d| d.0).collect();
    v.push(choix(
        c,
        "Lissage des arêtes",
        "Doux supprime aussi le scintillement en mouvement.",
        Cout::Moyen,
        &noms,
        LISSAGES.iter().position(|d| d.1 == s.aa),
        A_LISSAGE,
    ));
    v.push(glissiere(
        c,
        "Champ de vision",
        "Plus large : on voit plus de paysage, les objets paraissent plus petits.",
        Cout::Faible,
        (45.0, 85.0, 1.0),
        s.champ,
        "°",
        0,
        A_CHAMP,
    ));
    ecran(c, s, plein_ecran, v);
}

fn avancee(c: &mut Commands, s: &GfxSettings, plein_ecran: bool, v: &mut Vec<Entity>) {
    v.push(titre(c, "IMAGE"));
    v.push(choix(
        c,
        "Anticrénelage",
        "FXAA est le moins cher, SMAA garde l'image nette, TAA calme le scintillement.",
        Cout::Moyen,
        &["Aucun", "FXAA", "SMAA", "SMAA +", "MSAA ×4", "TAA"],
        AaMode::ALL.iter().position(|a| *a == s.aa),
        A_AA,
    ));
    v.push(bascule(
        c,
        "Netteté adaptative",
        "Redonne du piqué après le lissage.",
        Cout::Faible,
        s.sharpen,
        A_NETTETE,
    ));
    v.push(glissiere(
        c,
        "Force de la netteté",
        "Sans effet si la netteté est coupée.",
        Cout::Nul,
        (0.1, 1.0, 0.05),
        s.nettete_force,
        "",
        2,
        A_FORCE,
    ));
    v.push(bascule(
        c,
        "Halo lumineux",
        "Lueur autour du soleil et des reflets très vifs.",
        Cout::Faible,
        s.eclat,
        A_HALO,
    ));
    v.push(glissiere(
        c,
        "Champ de vision",
        "Plus large : on voit plus de paysage, les objets paraissent plus petits.",
        Cout::Faible,
        (45.0, 85.0, 1.0),
        s.champ,
        "°",
        0,
        A_CHAMP,
    ));

    v.push(titre(c, "LUMIÈRE ET OMBRES"));
    let noms: Vec<&str> = Ombres::ALL.iter().map(|o| o.display()).collect();
    v.push(choix(
        c,
        "Ombres du soleil",
        "La finesse de la carte d'ombres (1024, 2048 ou 4096 points).",
        Cout::Fort,
        &noms,
        Ombres::ALL.iter().position(|o| *o == s.ombres),
        A_OMBRES,
    ));
    v.push(glissiere(
        c,
        "Portée des ombres",
        "Au-delà, seules les ombres peintes du relief restent. Plus court : ombres plus fines.",
        Cout::Moyen,
        (300.0, 2_500.0, 100.0),
        s.ombres_portee,
        "m",
        0,
        A_PORTEE_OMBRES,
    ));
    v.push(bascule(
        c,
        "Ombres de contact",
        "Petites ombres au pied des objets. Différence très discrète.",
        Cout::Moyen,
        s.contact,
        A_CONTACT,
    ));

    v.push(titre(c, "HERBE"));
    v.push(glissiere(
        c,
        "Densité",
        "Brins par mètre carré près de vous. 0 : pas d'herbe.",
        Cout::Moyen,
        (0.0, 60.0, 1.0),
        s.herbe_densite as f32,
        "/m²",
        0,
        A_DENSITE,
    ));
    v.push(glissiere(
        c,
        "Portée",
        "Jusqu'où les brins sont dessinés (1 = environ 105 m).",
        Cout::Moyen,
        (0.5, 2.0, 0.1),
        s.herbe_portee,
        "×",
        1,
        A_PORTEE_HERBE,
    ));

    v.push(titre(c, "ARBRES ET BÂTIMENTS"));
    v.push(glissiere(
        c,
        "Distance des arbres",
        "Rayon autour de la caméra où les arbres sont dessinés un à un.",
        Cout::Fort,
        (300.0, 6_000.0, 100.0),
        s.tree_radius as f32,
        "m",
        0,
        A_ARBRES,
    ));
    v.push(glissiere(
        c,
        "Arbres détaillés",
        "Rayon des arbres avec branches et feuilles ; au-delà, silhouettes.",
        Cout::Fort,
        (40.0, 400.0, 10.0),
        s.arbres_detail as f32,
        "m",
        0,
        A_ARBRES_DETAIL,
    ));
    v.push(glissiere(
        c,
        "Distance des bâtiments",
        "Rayon autour de la caméra où les bâtiments sont dessinés.",
        Cout::Moyen,
        (1_000.0, 10_000.0, 250.0),
        s.building_radius as f32,
        "m",
        0,
        A_BATI,
    ));
    v.push(glissiere(
        c,
        "Bâtiments détaillés",
        "Rayon des fenêtres, portes, gouttières et cheminées.",
        Cout::Moyen,
        (100.0, 2_000.0, 50.0),
        s.batiments_detail as f32,
        "m",
        0,
        A_BATI_DETAIL,
    ));

    v.push(titre(c, "SOL ET CIEL"));
    v.push(glissiere(
        c,
        "Détail du sol",
        "Grain de l'herbe, de la terre et des cailloux vu de près. 0 : coupé.",
        Cout::Moyen,
        (0.0, 4.0, 0.5),
        s.micro,
        "",
        1,
        A_SOL,
    ));
    let noms: Vec<&str> = PREREGLAGES.iter().map(|p| p.1).collect();
    v.push(choix(
        c,
        "Nuages",
        "Finesse du calcul. La taille de leur image change au prochain vol.",
        Cout::Fort,
        &noms,
        Quality::ALL.iter().position(|q| *q == s.nuages),
        A_NUAGES,
    ));
    ecran(c, s, plein_ecran, v);
}

fn ecran(c: &mut Commands, s: &GfxSettings, plein_ecran: bool, v: &mut Vec<Entity>) {
    v.push(titre(c, "ÉCRAN"));
    v.push(bascule(
        c,
        "Plein écran",
        "Aussi avec la touche F11.",
        Cout::Nul,
        plein_ecran,
        A_PLEIN_ECRAN,
    ));
    v.push(bascule(
        c,
        "Synchronisation verticale",
        "Évite les déchirures d'image ; limite au rythme de l'écran.",
        Cout::Nul,
        s.vsync,
        A_VSYNC,
    ));
    v.push(bascule(
        c,
        "Compteur d'images par seconde",
        "Affiché en vol, pour juger l'effet des réglages.",
        Cout::Nul,
        s.compteur,
        A_COMPTEUR,
    ));
    let note = texte(
        c,
        "Les coûts indiqués sont des estimations, pas des mesures sur votre machine.",
        12.0,
        Graisse::Normal,
        TEXTE_3,
    );
    c.entity(note).insert(Node {
        margin: UiRect::vertical(px(12)),
        flex_shrink: 0.0,
        ..default()
    });
    v.push(note);
}

pub fn est_plein_ecran(w: &Window) -> bool {
    !matches!(w.mode, WindowMode::Windowed)
}

/// Bascule la fenêtre et retient le choix.
pub fn mettre_plein_ecran(w: &mut Window, oui: bool) {
    w.mode = if oui {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };
    let mut cfg = crate::window_cfg::WindowCfg::load();
    cfg.fullscreen = oui;
    cfg.save();
}

/// Suit la position de défilement et le texte « préréglage / personnalisé » de la page affichée.
pub fn suivre(
    zones: Query<&ScrollPosition, (With<ZoneReglages>, Changed<ScrollPosition>)>,
    mut etat: ResMut<super::reglages::EtatReglages>,
    vol: Option<Res<GfxSettings>>,
    menu: Res<super::reglages::GfxMenu>,
    en_vol: Res<State<crate::AppState>>,
    mut textes: Query<&mut Text, With<EtatPrereglage>>,
) {
    for s in &zones {
        etat.defilement = s.y;
    }
    let s = match (en_vol.get(), &vol) {
        (crate::AppState::Flight, Some(g)) => &**g,
        _ => &menu.0,
    };
    for mut t in &mut textes {
        let voulu = texte_etat(s);
        if t.0 != voulu {
            t.0 = voulu;
        }
    }
}

/// Position de défilement de la page, gardée quand elle est redessinée.
#[derive(Component)]
pub struct ZoneReglages;

/// La zone de contenu défilante des réglages, avec sa barre : renvoie (cadre à placer, zone à remplir).
pub fn zone_defilante(c: &mut Commands, defilement: f32) -> (Entity, Entity) {
    let cadre = boite(
        c,
        Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            column_gap: px(8),
            ..default()
        },
    );
    let zone = c
        .spawn((
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                padding: UiRect::right(px(6)),
                ..default()
            },
            ZoneReglages,
            Defilable,
            Hovered::default(),
            ScrollPosition(Vec2::new(0.0, defilement)),
            Pickable {
                should_block_lower: false,
                is_hoverable: true,
            },
        ))
        .id();
    let barre = ascenseur(c, zone);
    avec(c, cadre, &[zone, barre]);
    (cadre, zone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_choix_simples_retombent_sur_les_prereglages() {
        for (q, ..) in PREREGLAGES {
            let p = GfxSettings::preset(q);
            assert!(
                DISTANCES
                    .iter()
                    .any(|d| d.1 == p.tree_radius && d.2 == p.building_radius),
                "{q:?} : distance de vue sans segment"
            );
            assert!(
                HERBES
                    .iter()
                    .any(|h| h.1 == p.herbe_densite && h.2 == p.herbe_portee),
                "{q:?} : herbe sans segment"
            );
        }
    }

    #[test]
    fn les_actions_de_la_page_changent_les_reglages() {
        let mut s = GfxSettings::preset(Quality::Medium);
        assert_eq!(appliquer(A_HERBE, 0.0, &mut s), Effet::Redessiner);
        assert_eq!(s.herbe_densite, 0.0);
        assert!(!s.est_prereglage());
        assert_eq!(texte_etat(&s), "Personnalisé, à partir de Moyen");
        let mut u = GfxSettings::preset(Quality::Ultra);
        u.champ = 70.0;
        assert_eq!(texte_etat(&u), "Préréglage Ultra");
        u.eclat = false;
        assert_eq!(texte_etat(&u), "Personnalisé, à partir d'Ultra");
        // Un curseur ne redessine pas la page : elle couperait le glissement en cours.
        assert_eq!(appliquer(A_CHAMP, 70.0, &mut s), Effet::Change);
        assert_eq!(appliquer(A_CHAMP, 70.0, &mut s), Effet::Rien);
        assert_eq!(appliquer(A_PRESET, 3.0, &mut s), Effet::Redessiner);
        assert_eq!(s.quality, Quality::Ultra);
        assert_eq!(s.champ, 70.0, "le champ de vision est une préférence");
        assert_eq!(appliquer(A_MODE, 1.0, &mut s), Effet::Mode(true));
        assert_eq!(
            appliquer(A_PLEIN_ECRAN, 1.0, &mut s),
            Effet::PleinEcran(true)
        );
    }
}
