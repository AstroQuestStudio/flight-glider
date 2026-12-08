//! Écran « carte » : le globe terrestre en plein écran, une recherche en haut, la fiche de l'aérodrome à droite, les
//! commandes de zoom en bas. Seuls les terrains français sont jouables pour l'instant ; les autres sont grisés « bientôt ».
//!
//! Les données de la fiche viennent d'OurAirports (domaine public) et des pistes du dépôt (`pistes_fr.csv`) ; ce qui manque
//! s'affiche « inconnu », jamais une valeur inventée.

use bevy::{
    input::keyboard::{Key, KeyboardInput},
    picking::hover::Hovered,
    prelude::*,
};

use super::globe::Globe;
use super::icones::{Icone, Icones};
use super::monde::{ALT_AERODROME_KM, Aerodrome, Taille, base};
use super::shell::*;
use super::theme::*;
use super::widgets::*;

pub const ECRAN: u32 = 3;
const A_CHAMP: Act = act(ECRAN, 1);
const A_RESULTAT: Act = act(ECRAN, 2);
const A_ZOOM_PLUS: Act = act(ECRAN, 3);
const A_ZOOM_MOINS: Act = act(ECRAN, 4);
const A_NORD: Act = act(ECRAN, 5);
const A_DEPART: Act = act(ECRAN, 6);
const A_ALTITUDE: Act = act(ECRAN, 7);
const A_CAP: Act = act(ECRAN, 8);
const A_PREPARER: Act = act(ECRAN, 9);
const A_CENTRER: Act = act(ECRAN, 10);

/// État de l'écran carte, conservé quand on le quitte.
#[derive(Resource, Default)]
pub struct EtatCarte {
    /// Identifiant OACI de l'aérodrome sélectionné.
    pub selection: Option<String>,
    pub recherche: String,
    pub resultats: Vec<usize>,
    /// Le champ de recherche reçoit le clavier.
    pub saisie: bool,
}

impl EtatCarte {
    /// Essais et captures : `--interface-recherche <texte>` pré-remplit la recherche.
    pub fn depuis_args() -> Self {
        let a: Vec<String> = std::env::args().collect();
        let mut e = Self::default();
        if let Some(i) = a.iter().position(|x| x == "--interface-recherche")
            && let Some(q) = a.get(i + 1)
        {
            e.recherche = q.clone();
            e.resultats = base().chercher(q, 6);
        }
        e
    }
}

/// Aérodrome de la sélection courante (à défaut : le terrain choisi pour le vol).
pub fn selection_courante(etat: &EtatCarte, prep: &Preparation) -> Option<usize> {
    let id = etat
        .selection
        .clone()
        .unwrap_or_else(|| prep.terrain.ident.clone());
    base().trouver(&id)
}

fn pays_lisible(code: &str) -> String {
    match code {
        "FR" => "France".into(),
        "" => "inconnu".into(),
        c => c.to_string(),
    }
}

fn type_lisible(t: Taille) -> &'static str {
    match t {
        Taille::Grand => "Grand aérodrome",
        Taille::Moyen => "Aérodrome moyen",
        Taille::Petit => "Petit aérodrome",
    }
}

/// Pistes connues du dépôt pour un terrain français, au format « 04/22 · 1 000 m ».
pub fn pistes_texte(a: &Aerodrome) -> Option<String> {
    if !a.jouable() {
        return None;
    }
    let p = crate::airfield_view::parse_runways(&a.ident);
    if p.is_empty() {
        return None;
    }
    Some(
        p.iter()
            .take(2)
            .map(|r| {
                format!(
                    "{}/{} · {} m",
                    r.le_ident,
                    r.he_ident,
                    crate::menu_data::fr_int(r.length_m.round() as i64)
                )
            })
            .collect::<Vec<_>>()
            .join("   "),
    )
}

fn champ_recherche(c: &mut Commands, ic: &Icones, etat: &EtatCarte) -> Entity {
    let teinte = Teinte {
        repos: VERRE,
        survol: VERRE_PROFOND,
        actif: VERRE_PROFOND,
        bord_repos: BORDURE,
        bord_actif: ACCENT,
    };
    let loupe = icone(
        c,
        ic,
        Icone::Recherche,
        22.0,
        if etat.saisie { ACCENT } else { TEXTE_2 },
    );
    let contenu = if etat.recherche.is_empty() {
        if etat.saisie {
            "|".to_string()
        } else {
            "Rechercher un aérodrome, un code OACI".to_string()
        }
    } else if etat.saisie {
        format!("{}|", etat.recherche)
    } else {
        etat.recherche.clone()
    };
    let vide = etat.recherche.is_empty();
    let t = texte(
        c,
        contenu,
        T_CORPS + 1.0,
        Graisse::Normal,
        if vide && !etat.saisie { TEXTE_3 } else { TEXTE },
    );
    let e = c
        .spawn((
            Node {
                width: px(540),
                height: px(50),
                padding: UiRect::horizontal(px(18)),
                column_gap: px(12),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(25)),
                ..default()
            },
            BackgroundColor(if etat.saisie {
                teinte.actif
            } else {
                teinte.repos
            }),
            BorderColor::all(if etat.saisie {
                teinte.bord_actif
            } else {
                teinte.bord_repos
            }),
            teinte,
            Etat {
                actif: etat.saisie,
                inactif: false,
            },
            A_CHAMP,
            Cliquable { val: 0.0 },
            Focusable,
            Hovered::default(),
            Outline::new(px(2), px(2), Color::NONE),
            Pickable {
                should_block_lower: true,
                is_hoverable: true,
            },
        ))
        .id();
    avec(c, e, &[loupe, t])
}

pub fn construire(c: &mut Commands, ic: &Icones, e: &mut super::Ecrans) -> Entity {
    let racine = boite(
        c,
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
    );
    let prep = &*e.prep;
    let etat = &*e.etat_carte;
    let sel = selection_courante(etat, prep).map(|i| &base().liste[i]);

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
            ..default()
        },
    );
    avec(c, pos, &[retour]);

    // Recherche, en haut au centre, avec la liste des résultats dessous.
    let centre = boite(
        c,
        Node {
            position_type: PositionType::Absolute,
            top: px(24),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
    );
    let colonne_recherche = colonne(c, 8.0);
    let champ = champ_recherche(c, ic, etat);
    let mut kids = vec![champ];
    if !etat.resultats.is_empty() {
        let liste = panneau(
            c,
            Node {
                width: px(540),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(6)),
                ..default()
            },
        );
        // Liste opaque : les marqueurs du globe ne doivent pas transparaître derrière le texte.
        c.entity(liste)
            .insert(BackgroundColor(Color::srgba(0.03, 0.04, 0.06, 0.99)));
        let mut lignes = Vec::new();
        for (n, &i) in etat.resultats.iter().enumerate() {
            let a = &base().liste[i];
            let detail = format!("{} · {}", a.ident, pays_lisible(&a.pays));
            lignes.push(ligne_liste(
                c,
                ic,
                Some(Icone::Pin),
                &a.nom,
                &detail,
                false,
                !a.jouable(),
                A_RESULTAT,
                n as f32,
            ));
        }
        avec(c, liste, &lignes);
        kids.push(liste);
    }
    avec(c, colonne_recherche, &kids);
    avec(c, centre, &[colonne_recherche]);

    // Commandes du globe, en bas à droite (à gauche de la fiche si elle est ouverte).
    let commandes = colonne(c, 8.0);
    c.entity(commandes).insert(Node {
        position_type: PositionType::Absolute,
        bottom: px(28),
        right: px(if sel.is_some() {
            28.0 + 420.0 + 14.0
        } else {
            28.0
        }),
        flex_direction: FlexDirection::Column,
        row_gap: px(8),
        ..default()
    });
    let plus = bouton_icone(c, ic, Icone::Plus, A_ZOOM_PLUS, 0.0);
    let moins = bouton_icone(c, ic, Icone::Moins, A_ZOOM_MOINS, 0.0);
    let nord = bouton_icone(c, ic, Icone::Boussole, A_NORD, 0.0);
    c.entity(nord).insert(Bulle("Nord en haut".into()));
    c.entity(plus).insert(Bulle("Zoom avant".into()));
    c.entity(moins).insert(Bulle("Zoom arrière".into()));
    let mut cmd = vec![nord, plus, moins];
    if sel.is_some() {
        let cible = bouton_icone(c, ic, Icone::Visee, A_CENTRER, 0.0);
        c.entity(cible)
            .insert(Bulle("Centrer sur le terrain".into()));
        cmd.insert(0, cible);
    }
    avec(c, commandes, &cmd);

    let mut enfants = vec![pos, centre, commandes];
    if let Some(a) = sel {
        enfants.push(fiche(c, ic, a, prep));
    }

    // Sources, discrètes, en bas à gauche.
    let src = texte(
        c,
        "Aérodromes : OurAirports · Terre : Natural Earth",
        T_PETIT - 2.0,
        Graisse::Normal,
        TEXTE_3,
    );
    c.entity(src).insert(Node {
        position_type: PositionType::Absolute,
        left: px(28),
        bottom: px(18),
        ..default()
    });
    enfants.push(src);
    avec(c, racine, &enfants)
}

fn fiche(c: &mut Commands, ic: &Icones, a: &Aerodrome, prep: &Preparation) -> Entity {
    let p = panneau(
        c,
        Node {
            position_type: PositionType::Absolute,
            top: px(24),
            right: px(28),
            width: px(420),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(24)),
            row_gap: px(10),
            ..default()
        },
    );
    let nom = texte(c, &a.nom, T_SOUS_TITRE, Graisse::Gras, TEXTE);
    let sous = if a.commune.is_empty() {
        format!("{} · {}", a.ident, pays_lisible(&a.pays))
    } else {
        format!("{} · {}, {}", a.ident, a.commune, pays_lisible(&a.pays))
    };
    let sous = texte(c, sous, T_CORPS, Graisse::Normal, TEXTE_2);
    let entete = colonne(c, 4.0);
    avec(c, entete, &[nom, sous]);
    let mut kids = vec![entete];
    if !a.jouable() {
        let pastille = c
            .spawn((
                Node {
                    padding: UiRect::axes(px(12), px(5)),
                    align_self: AlignSelf::FlexStart,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(R_PASTILLE)),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 0.72, 0.36, 0.14)),
                BorderColor::all(Color::srgba(1.0, 0.72, 0.36, 0.55)),
                Pickable::IGNORE,
            ))
            .id();
        let t = texte(c, "Bientôt jouable", T_PETIT, Graisse::Gras, ALERTE);
        avec(c, pastille, &[t]);
        kids.push(pastille);
    }
    kids.push(separateur(c));
    let alt = a.alt_m();
    kids.push(etiquette_valeur(
        c,
        ic,
        Some(Icone::Montagne),
        "Altitude",
        &alt.map_or("inconnu".into(), |m| {
            format!("{} m", crate::menu_data::fr_int(m.round() as i64))
        }),
        alt.is_none(),
    ));
    let pistes = pistes_texte(a);
    kids.push(etiquette_valeur(
        c,
        ic,
        Some(Icone::Carte),
        "Pistes",
        pistes.as_deref().unwrap_or("inconnu"),
        pistes.is_none(),
    ));
    kids.push(etiquette_valeur(
        c,
        ic,
        Some(Icone::Audio),
        "Fréquence",
        "inconnu",
        true,
    ));
    kids.push(etiquette_valeur(
        c,
        ic,
        Some(Icone::Pin),
        "Position",
        &format!("{:.3}° · {:.3}°", a.lat, a.lon).replace('.', ","),
        false,
    ));
    kids.push(etiquette_valeur(
        c,
        ic,
        Some(Icone::Planeur),
        "Type",
        type_lisible(a.taille),
        false,
    ));
    kids.push(separateur(c));

    if a.jouable() {
        // Départ : sur le terrain, ou en vol (altitude au-dessus du sol et cap).
        let en_vol = matches!(prep.depart, Depart::Vol { .. });
        let titre = texte(c, "Départ", T_PETIT, Graisse::Normal, TEXTE_3);
        kids.push(titre);
        kids.push(segments(
            c,
            &["Sur le terrain", "En vol"],
            Some(en_vol as usize),
            A_DEPART,
        ));
        if let Depart::Vol { agl_m, cap_deg } = prep.depart {
            kids.push(reglage_curseur(
                c, ic, "Altitude", 300.0, 3000.0, 100.0, agl_m, "m", A_ALTITUDE,
            ));
            let aide = texte(
                c,
                "Cliquer sur le globe, en France, pour placer le départ.",
                T_PETIT,
                Graisse::Normal,
                TEXTE_3,
            );
            kids.push(aide);
            kids.push(reglage_curseur(
                c, ic, "Cap", 0.0, 355.0, 5.0, cap_deg, "°", A_CAP,
            ));
        }
        let bt = bouton(
            c,
            ic,
            StyleBouton::Primaire,
            None,
            "Préparer le vol",
            Some(Icone::Droite),
            A_PREPARER,
            0.0,
        );
        c.entity(bt).insert(Node {
            width: percent(100),
            height: px(48),
            margin: UiRect::top(px(6)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: px(10),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(R_CONTROLE)),
            ..default()
        });
        kids.push(bt);
    } else {
        let t = texte(
            c,
            "Les terrains hors de France seront jouables plus tard.",
            T_PETIT,
            Graisse::Normal,
            TEXTE_3,
        );
        kids.push(t);
    }
    avec(c, p, &kids)
}

#[allow(clippy::too_many_arguments)]
fn reglage_curseur(
    c: &mut Commands,
    _ic: &Icones,
    nom: &str,
    min: f32,
    max: f32,
    pas: f32,
    val: f32,
    unite: &'static str,
    a: Act,
) -> Entity {
    let r = colonne(c, 6.0);
    let t = texte(c, nom, T_PETIT, Graisse::Normal, TEXTE_2);
    let cu = curseur(c, min, max, pas, val, unite, 0, a);
    avec(c, r, &[t, cu])
}

/// Actions de l'écran.
#[allow(clippy::too_many_arguments)]
pub fn gerer(
    mut lus: MessageReader<UiEvt>,
    mut nav: ResMut<Nav>,
    mut etat: ResMut<EtatCarte>,
    mut prep: ResMut<Preparation>,
    globe: Option<ResMut<Globe>>,
) {
    if nav.ecran != Ecran::Carte {
        return;
    }
    let mut globe = globe;
    for e in lus.read() {
        if ecran_de(e.act) != ECRAN {
            continue;
        }
        match e.act {
            A_CHAMP => {
                etat.saisie = true;
                nav.actualiser();
            }
            A_RESULTAT => {
                let n = e.val as usize;
                if let Some(&i) = etat.resultats.get(n) {
                    choisir(&mut etat, globe.as_deref_mut(), i);
                    nav.actualiser();
                }
            }
            A_ZOOM_PLUS => {
                if let Some(g) = globe.as_deref_mut() {
                    g.zoom(0.5);
                }
            }
            A_ZOOM_MOINS => {
                if let Some(g) = globe.as_deref_mut() {
                    g.zoom(2.0);
                }
            }
            A_NORD => {
                if let Some(g) = globe.as_deref_mut() {
                    g.vue.cap = 0.0;
                }
            }
            A_CENTRER => {
                if let Some(g) = globe.as_deref_mut()
                    && let Some(i) = selection_courante(&etat, &prep)
                {
                    let a = &base().liste[i];
                    g.voler_vers(a.lat, a.lon, ALT_AERODROME_KM * 4.0);
                }
            }
            A_DEPART => {
                prep.depart = if e.val >= 1.0 {
                    Depart::Vol {
                        agl_m: 900.0,
                        cap_deg: 0.0,
                    }
                } else {
                    Depart::Terrain
                };
                nav.actualiser();
            }
            A_ALTITUDE => {
                if let Depart::Vol { agl_m, .. } = &mut prep.depart {
                    *agl_m = e.val;
                }
            }
            A_CAP => {
                if let Depart::Vol { cap_deg, .. } = &mut prep.depart {
                    *cap_deg = e.val;
                }
            }
            A_PREPARER => {
                if let Some(i) = selection_courante(&etat, &prep) {
                    let a = &base().liste[i];
                    if a.jouable() {
                        // Départ en vol : la position cliquée sur le globe remplace celle du terrain.
                        let point = match prep.depart {
                            Depart::Vol { .. } => globe.as_deref().and_then(|g| g.point_vol),
                            Depart::Terrain => None,
                        };
                        let (lat, lon) = point.unwrap_or((a.lat, a.lon));
                        prep.terrain = TerrainChoisi {
                            ident: a.ident.clone(),
                            nom: a.nom.clone(),
                            lat,
                            lon,
                        };
                        nav.aller(Ecran::Hangar);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Sélectionne un aérodrome et envoie la caméra jusqu'à lui.
pub fn choisir(etat: &mut EtatCarte, globe: Option<&mut Globe>, i: usize) {
    let a = &base().liste[i];
    etat.selection = Some(a.ident.clone());
    etat.recherche.clear();
    etat.resultats.clear();
    etat.saisie = false;
    if let Some(g) = globe {
        g.selection = Some(i);
        g.voler_vers(a.lat, a.lon, ALT_AERODROME_KM * 4.0);
    }
}

/// Saisie au clavier dans le champ de recherche.
pub fn saisie_clavier(
    mut touches: MessageReader<KeyboardInput>,
    mut nav: ResMut<Nav>,
    mut etat: ResMut<EtatCarte>,
    globe: Option<ResMut<Globe>>,
) {
    if nav.ecran != Ecran::Carte {
        touches.clear();
        return;
    }
    let mut globe = globe;
    let mut change = false;
    for t in touches.read() {
        if !t.state.is_pressed() {
            continue;
        }
        if !etat.saisie {
            // `/` ouvre la recherche, comme dans beaucoup d'applications.
            if matches!(&t.logical_key, Key::Character(s) if s.as_str() == "/") {
                etat.saisie = true;
                change = true;
            }
            continue;
        }
        match &t.logical_key {
            Key::Character(s) => {
                if etat.recherche.chars().count() < 40 {
                    etat.recherche.push_str(s.as_str());
                    change = true;
                }
            }
            Key::Space => {
                if !etat.recherche.is_empty() {
                    etat.recherche.push(' ');
                    change = true;
                }
            }
            Key::Backspace => {
                etat.recherche.pop();
                change = true;
            }
            Key::Escape => {
                etat.saisie = false;
                etat.recherche.clear();
                etat.resultats.clear();
                change = true;
            }
            Key::Enter => {
                if let Some(&i) = etat.resultats.first() {
                    choisir(&mut etat, globe.as_deref_mut(), i);
                    change = true;
                }
            }
            _ => {}
        }
    }
    if change {
        etat.resultats = base().chercher(&etat.recherche, 6);
        nav.actualiser();
    }
}
