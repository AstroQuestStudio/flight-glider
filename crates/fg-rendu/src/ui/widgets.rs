//! Composants d'interface réutilisables : panneau de verre, onglets, bouton, carte, liste, curseur, interrupteur,
//! menu déroulant et info-bulle. Chaque composant est une fonction qui crée des entités ; les écrans les assemblent.
//!
//! Interaction : un composant interactif porte une action (`Act`) ; un clic, une validation au clavier ou à la manette
//! envoie un message `UiEvt { act, val }` que l'écran lit. La souris, le clavier et la manette passent par le même
//! chemin (voir `shell` pour le focus). Les curseurs se règlent en glissant, ou aux flèches gauche et droite.

use bevy::{picking::hover::Hovered, prelude::*, ui::RelativeCursorPosition};

use super::icones::{Icone, Icones};
use super::theme::*;

/// Identifiant d'une action d'écran. L'écran choisit ses constantes.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Act(pub u32);

/// Action « retour » (Échap, bouton B, bouton Retour) : commune à tous les écrans.
pub const ACT_RETOUR: Act = Act(0);

/// Message envoyé par un composant : clic (`val` = indice ou 0), curseur (`val` = valeur), interrupteur (0 ou 1).
#[derive(Message, Clone, Copy, Debug)]
pub struct UiEvt {
    pub act: Act,
    pub val: f32,
}

/// Demande d'activation d'un composant (clic souris, ou validation au clavier ou à la manette).
#[derive(Message, Clone, Copy, Debug)]
pub struct Activer(pub Entity);

/// Un clic envoie `UiEvt { act, val }`.
#[derive(Component, Clone, Copy)]
pub struct Cliquable {
    pub val: f32,
}

/// Peut recevoir le focus (flèches, manette).
#[derive(Component)]
pub struct Focusable;

/// Couleurs d'un composant selon son état.
#[derive(Component, Clone, Copy)]
pub struct Teinte {
    pub repos: Color,
    pub survol: Color,
    pub actif: Color,
    pub bord_repos: Color,
    pub bord_actif: Color,
}

#[derive(Component, Default, Clone, Copy)]
pub struct Etat {
    pub actif: bool,
    pub inactif: bool,
}

/// Info-bulle : texte court affiché après un court survol.
#[derive(Component, Clone)]
pub struct Bulle(pub String);

/// Défilement vertical à la molette.
#[derive(Component)]
pub struct Defilable;

// ---------------------------------------------------------------------------------------------------------------------
// Briques simples
// ---------------------------------------------------------------------------------------------------------------------

/// Un texte (ne capte pas la souris).
pub fn texte(
    c: &mut Commands,
    s: impl Into<String>,
    taille: f32,
    graisse: Graisse,
    couleur: Color,
) -> Entity {
    c.spawn((
        Text::new(s.into()),
        police(taille, graisse),
        TextColor(couleur),
        Pickable::IGNORE,
    ))
    .id()
}

/// Une icône teintée (ne capte pas la souris).
pub fn icone(c: &mut Commands, ic: &Icones, i: Icone, taille: f32, couleur: Color) -> Entity {
    c.spawn((
        ImageNode {
            color: couleur,
            image: ic.get(i),
            ..default()
        },
        Node {
            width: px(taille),
            height: px(taille),
            flex_shrink: 0.0,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .id()
}

/// Boîte vide de mise en page.
pub fn boite(c: &mut Commands, node: Node) -> Entity {
    c.spawn((node, Pickable::IGNORE)).id()
}

/// Rattache des enfants à un parent et renvoie le parent.
pub fn avec(c: &mut Commands, parent: Entity, enfants: &[Entity]) -> Entity {
    c.entity(parent).add_children(enfants);
    parent
}

/// Filet horizontal fin.
pub fn separateur(c: &mut Commands) -> Entity {
    c.spawn((
        Node {
            width: percent(100),
            height: px(1),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(SEPARATEUR),
        Pickable::IGNORE,
    ))
    .id()
}

/// Panneau de verre sombre : coins arrondis, bordure fine, ombre douce. `node` règle la mise en page (taille, position,
/// remplissage) ; le style est imposé.
pub fn panneau(c: &mut Commands, mut node: Node) -> Entity {
    node.border = UiRect::all(px(1));
    node.border_radius = BorderRadius::all(px(R_PANNEAU));
    c.spawn((
        node,
        BackgroundColor(VERRE),
        BorderColor::all(BORDURE),
        BoxShadow(vec![ShadowStyle {
            color: Color::srgba(0.0, 0.0, 0.0, 0.35),
            x_offset: px(0),
            y_offset: px(12),
            spread_radius: px(0),
            blur_radius: px(32),
        }]),
        Pickable {
            should_block_lower: true,
            is_hoverable: true,
        },
    ))
    .id()
}

/// Colonne de mise en page avec espacement.
pub fn colonne(c: &mut Commands, gap: f32) -> Entity {
    boite(
        c,
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(gap),
            ..default()
        },
    )
}

/// Ligne de mise en page avec espacement.
pub fn ligne(c: &mut Commands, gap: f32) -> Entity {
    boite(
        c,
        Node {
            flex_direction: FlexDirection::Row,
            column_gap: px(gap),
            align_items: AlignItems::Center,
            ..default()
        },
    )
}

// ---------------------------------------------------------------------------------------------------------------------
// Boutons
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StyleBouton {
    /// Action principale : fond d'accent.
    Primaire,
    /// Action courante : surface claire bordée.
    Secondaire,
    /// Sans fond (retour, actions discrètes).
    #[allow(dead_code)]
    Discret,
}

pub(crate) fn interactif(c: &mut Commands, e: Entity, act: Act, val: f32) {
    c.entity(e).insert((
        act,
        Cliquable { val },
        Focusable,
        Hovered::default(),
        Outline::new(px(2), px(2), Color::NONE),
    ));
}

/// Bouton avec icône facultative et libellé.
#[allow(clippy::too_many_arguments)]
pub fn bouton(
    c: &mut Commands,
    ic: &Icones,
    style: StyleBouton,
    icone_g: Option<Icone>,
    libelle: &str,
    icone_d: Option<Icone>,
    act: Act,
    val: f32,
) -> Entity {
    let (teinte, couleur_texte) = match style {
        StyleBouton::Primaire => (
            Teinte {
                repos: ACCENT,
                survol: nuance(ACCENT, 1.12),
                actif: ACCENT,
                bord_repos: Color::NONE,
                bord_actif: Color::NONE,
            },
            TEXTE_SUR_ACCENT,
        ),
        StyleBouton::Secondaire => (
            Teinte {
                repos: SURFACE,
                survol: SURFACE_SURVOL,
                actif: ACCENT_FOND,
                bord_repos: BORDURE,
                bord_actif: ACCENT,
            },
            TEXTE,
        ),
        StyleBouton::Discret => (
            Teinte {
                repos: Color::NONE,
                survol: SURFACE,
                actif: ACCENT_FOND,
                bord_repos: Color::NONE,
                bord_actif: ACCENT,
            },
            TEXTE_2,
        ),
    };
    let mut kids = Vec::new();
    if let Some(i) = icone_g {
        kids.push(icone(c, ic, i, 20.0, couleur_texte));
    }
    if !libelle.is_empty() {
        kids.push(texte(c, libelle, T_CORPS, Graisse::Gras, couleur_texte));
    }
    if let Some(i) = icone_d {
        kids.push(icone(c, ic, i, 20.0, couleur_texte));
    }
    let b = c
        .spawn((
            Node {
                height: px(HAUTEUR_CONTROLE),
                min_width: px(HAUTEUR_CONTROLE),
                padding: UiRect::horizontal(px(18)),
                column_gap: px(10),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(R_CONTROLE)),
                ..default()
            },
            BackgroundColor(teinte.repos),
            BorderColor::all(teinte.bord_repos),
            teinte,
            Etat::default(),
        ))
        .id();
    interactif(c, b, act, val);
    avec(c, b, &kids)
}

/// Bouton carré avec une seule icône (zoom, flèches).
pub fn bouton_icone(c: &mut Commands, ic: &Icones, i: Icone, act: Act, val: f32) -> Entity {
    let b = bouton(c, ic, StyleBouton::Secondaire, Some(i), "", None, act, val);
    c.entity(b).insert(Node {
        width: px(HAUTEUR_CONTROLE),
        height: px(HAUTEUR_CONTROLE),
        padding: UiRect::ZERO,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border: UiRect::all(px(1)),
        border_radius: BorderRadius::all(px(R_CONTROLE)),
        ..default()
    });
    b
}

/// Rangée d'onglets : l'onglet `actif` est en accent ; chaque onglet envoie `val` = son indice.
pub fn onglets(
    c: &mut Commands,
    ic: &Icones,
    items: &[(Option<Icone>, &str)],
    actif: usize,
    act: Act,
) -> Entity {
    let rangee = boite(
        c,
        Node {
            column_gap: px(6),
            align_items: AlignItems::Center,
            ..default()
        },
    );
    for (n, (i, nom)) in items.iter().enumerate() {
        let est = n == actif;
        let col = if est { TEXTE } else { TEXTE_2 };
        let mut kids = Vec::new();
        if let Some(i) = i {
            kids.push(icone(c, ic, *i, 20.0, if est { ACCENT } else { col }));
        }
        kids.push(texte(
            c,
            *nom,
            T_CORPS,
            if est { Graisse::Gras } else { Graisse::Normal },
            col,
        ));
        let teinte = Teinte {
            repos: if est { ACCENT_FOND } else { Color::NONE },
            survol: if est { ACCENT_FORT } else { SURFACE },
            actif: ACCENT_FOND,
            bord_repos: if est { alpha(ACCENT, 0.5) } else { Color::NONE },
            bord_actif: ACCENT,
        };
        let t = c
            .spawn((
                Node {
                    height: px(HAUTEUR_CONTROLE),
                    padding: UiRect::horizontal(px(16)),
                    column_gap: px(9),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(R_CONTROLE)),
                    ..default()
                },
                BackgroundColor(teinte.repos),
                BorderColor::all(teinte.bord_repos),
                teinte,
                Etat::default(),
            ))
            .id();
        interactif(c, t, act, n as f32);
        avec(c, t, &kids);
        c.entity(rangee).add_child(t);
    }
    rangee
}

/// Choix exclusif en segments (Bas, Moyen, Élevé, Ultra) : chaque segment envoie `val` = son indice.
pub fn segments(c: &mut Commands, noms: &[&str], actif: Option<usize>, act: Act) -> Entity {
    let rangee = c
        .spawn((
            Node {
                padding: UiRect::all(px(3)),
                column_gap: px(3),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(R_CONTROLE + 3.0)),
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(BORDURE),
        ))
        .id();
    for (n, nom) in noms.iter().enumerate() {
        let est = actif == Some(n);
        let t = texte(
            c,
            *nom,
            T_CORPS,
            if est { Graisse::Gras } else { Graisse::Normal },
            if est { TEXTE_SUR_ACCENT } else { TEXTE_2 },
        );
        let teinte = Teinte {
            repos: if est { ACCENT } else { Color::NONE },
            survol: if est {
                nuance(ACCENT, 1.1)
            } else {
                SURFACE_SURVOL
            },
            actif: ACCENT,
            bord_repos: Color::NONE,
            bord_actif: ACCENT,
        };
        let s = c
            .spawn((
                Node {
                    height: px(HAUTEUR_CONTROLE - 8.0),
                    min_width: px(76),
                    padding: UiRect::horizontal(px(14)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(R_CONTROLE)),
                    ..default()
                },
                BackgroundColor(teinte.repos),
                BorderColor::all(Color::NONE),
                teinte,
                Etat::default(),
            ))
            .id();
        interactif(c, s, act, n as f32);
        avec(c, s, &[t]);
        c.entity(rangee).add_child(s);
    }
    rangee
}

/// Vignette d'appareil ou de choix : image facultative, titre, sous-titre ; verrouillée si `verrouillee`.
#[allow(clippy::too_many_arguments, dead_code)]
pub fn carte(
    c: &mut Commands,
    ic: &Icones,
    titre: &str,
    sous_titre: &str,
    image: Option<Handle<Image>>,
    selectionnee: bool,
    verrouillee: bool,
    act: Act,
    val: f32,
) -> Entity {
    let mut kids = Vec::new();
    if let Some(h) = image {
        kids.push(
            c.spawn((
                ImageNode::new(h),
                Node {
                    width: percent(100),
                    height: px(64),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .id(),
        );
    } else {
        kids.push(boite(
            c,
            Node {
                height: px(40),
                ..default()
            },
        ));
    }
    let couleur = if verrouillee { TEXTE_3 } else { TEXTE };
    let bas = ligne(c, 6.0);
    let mut bas_kids = vec![texte(c, titre, T_CORPS, Graisse::Gras, couleur)];
    if verrouillee {
        bas_kids.push(icone(c, ic, Icone::Cadenas, 16.0, TEXTE_3));
    }
    avec(c, bas, &bas_kids);
    kids.push(bas);
    if !sous_titre.is_empty() {
        kids.push(texte(c, sous_titre, T_PETIT, Graisse::Normal, TEXTE_3));
    }
    let teinte = Teinte {
        repos: if selectionnee { ACCENT_FOND } else { SURFACE },
        survol: if selectionnee {
            ACCENT_FORT
        } else {
            SURFACE_SURVOL
        },
        actif: ACCENT_FOND,
        bord_repos: if selectionnee { ACCENT } else { BORDURE },
        bord_actif: ACCENT,
    };
    let e = c
        .spawn((
            Node {
                width: px(168),
                padding: UiRect::all(px(12)),
                row_gap: px(4),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(R_CONTROLE + 2.0)),
                ..default()
            },
            BackgroundColor(teinte.repos),
            BorderColor::all(teinte.bord_repos),
            teinte,
            Etat::default(),
        ))
        .id();
    interactif(c, e, act, val);
    avec(c, e, &kids)
}

/// Ligne d'une liste (résultat de recherche, aérodrome) : icône, titre, détail à droite.
#[allow(clippy::too_many_arguments)]
pub fn ligne_liste(
    c: &mut Commands,
    ic: &Icones,
    i: Option<Icone>,
    titre: &str,
    detail: &str,
    selectionnee: bool,
    grisee: bool,
    act: Act,
    val: f32,
) -> Entity {
    let col = if grisee { TEXTE_3 } else { TEXTE };
    let mut kids = Vec::new();
    if let Some(i) = i {
        kids.push(icone(
            c,
            ic,
            i,
            18.0,
            if selectionnee { ACCENT } else { TEXTE_2 },
        ));
    }
    let t = texte(c, titre, T_CORPS, Graisse::Normal, col);
    c.entity(t).insert(Node {
        flex_grow: 1.0,
        ..default()
    });
    kids.push(t);
    if !detail.is_empty() {
        kids.push(texte(c, detail, T_PETIT, Graisse::Normal, TEXTE_3));
    }
    let teinte = Teinte {
        repos: if selectionnee {
            ACCENT_FOND
        } else {
            Color::NONE
        },
        survol: SURFACE,
        actif: ACCENT_FOND,
        bord_repos: Color::NONE,
        bord_actif: ACCENT,
    };
    let e = c
        .spawn((
            Node {
                width: percent(100),
                height: px(38),
                flex_shrink: 0.0,
                padding: UiRect::horizontal(px(12)),
                column_gap: px(10),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(R_CONTROLE)),
                ..default()
            },
            BackgroundColor(teinte.repos),
            BorderColor::all(Color::NONE),
            teinte,
            Etat::default(),
        ))
        .id();
    interactif(c, e, act, val);
    avec(c, e, &kids)
}

/// Une ligne « étiquette … valeur » (fiche technique), avec icône facultative. `inconnue` : valeur absente des données.
pub fn etiquette_valeur(
    c: &mut Commands,
    ic: &Icones,
    i: Option<Icone>,
    etiquette: &str,
    valeur: &str,
    inconnue: bool,
) -> Entity {
    let r = boite(
        c,
        Node {
            width: percent(100),
            min_height: px(30),
            column_gap: px(10),
            align_items: AlignItems::Center,
            ..default()
        },
    );
    let mut kids = Vec::new();
    if let Some(i) = i {
        kids.push(icone(c, ic, i, 18.0, TEXTE_3));
    }
    let e = texte(c, etiquette, T_CORPS, Graisse::Normal, TEXTE_2);
    c.entity(e).insert(Node {
        flex_grow: 1.0,
        ..default()
    });
    kids.push(e);
    kids.push(texte(
        c,
        valeur,
        T_CORPS,
        if inconnue {
            Graisse::Normal
        } else {
            Graisse::Gras
        },
        if inconnue { TEXTE_3 } else { TEXTE },
    ));
    avec(c, r, &kids)
}

// ---------------------------------------------------------------------------------------------------------------------
// Curseur
// ---------------------------------------------------------------------------------------------------------------------

/// Curseur à valeur continue ou pas à pas.
#[derive(Component, Clone)]
pub struct Curseur {
    pub min: f32,
    pub max: f32,
    pub pas: f32,
    pub val: f32,
    pub unite: &'static str,
    pub decimales: usize,
    remplissage: Entity,
    pouce: Entity,
    etiquette: Entity,
}

impl Curseur {
    pub fn fraction(&self) -> f32 {
        if self.max > self.min {
            ((self.val - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Valeur pour une fraction de la piste, arrondie au pas.
    pub fn depuis_fraction(&self, f: f32) -> f32 {
        let brut = self.min + f.clamp(0.0, 1.0) * (self.max - self.min);
        if self.pas > 0.0 {
            ((((brut - self.min) / self.pas).round() * self.pas) + self.min)
                .clamp(self.min, self.max)
        } else {
            brut
        }
    }

    pub fn texte(&self) -> String {
        let v = format!("{:.*}", self.decimales, self.val).replace('.', ",");
        if self.unite.is_empty() {
            v
        } else if self.unite.starts_with(['°', '×', '/']) {
            // « 62° », « 1,5× », « 30/m² » : ces signes se collent au nombre.
            format!("{v}{}", self.unite)
        } else {
            format!("{v} {}", self.unite)
        }
    }
}

/// Curseur horizontal avec sa valeur à droite.
#[allow(clippy::too_many_arguments)]
pub fn curseur(
    c: &mut Commands,
    min: f32,
    max: f32,
    pas: f32,
    val: f32,
    unite: &'static str,
    decimales: usize,
    act: Act,
) -> Entity {
    let rempli = c
        .spawn((
            Node {
                height: percent(100),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(ACCENT),
            Pickable::IGNORE,
        ))
        .id();
    let pouce = c
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: px(18),
                height: px(18),
                top: px(-6),
                margin: UiRect::left(px(-9)),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(9)),
                ..default()
            },
            BackgroundColor(TEXTE),
            BorderColor::all(ACCENT),
            Pickable::IGNORE,
        ))
        .id();
    let etiquette = texte(c, "", T_CORPS, Graisse::Gras, TEXTE);
    c.entity(etiquette).insert(Node {
        width: px(84),
        justify_content: JustifyContent::FlexEnd,
        ..default()
    });
    let cur = Curseur {
        min,
        max,
        pas,
        val: val.clamp(min, max),
        unite,
        decimales,
        remplissage: rempli,
        pouce,
        etiquette,
    };
    c.entity(etiquette).insert(Text::new(cur.texte()));
    let f = cur.fraction();
    c.entity(rempli).insert(Node {
        width: percent(f * 100.0),
        height: percent(100),
        border_radius: BorderRadius::all(px(3)),
        ..default()
    });
    c.entity(pouce).insert(Node {
        position_type: PositionType::Absolute,
        left: percent(f * 100.0),
        width: px(18),
        height: px(18),
        top: px(-6),
        margin: UiRect::left(px(-9)),
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::all(px(9)),
        ..default()
    });
    let piste = c
        .spawn((
            Node {
                width: percent(100),
                height: px(6),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)),
            RelativeCursorPosition::default(),
            cur,
        ))
        .id();
    c.entity(piste).add_children(&[rempli, pouce]);
    // Zone de prise plus haute que la piste, pour viser facilement.
    let prise = c
        .spawn((
            Node {
                flex_grow: 1.0,
                min_width: px(120),
                height: px(32),
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(px(9)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            Hovered::default(),
            Focusable,
            act,
            Outline::new(px(2), px(2), Color::NONE),
            GlissePrise(piste),
        ))
        .id();
    c.entity(prise).add_child(piste);
    let r = boite(
        c,
        Node {
            flex_grow: 1.0,
            column_gap: px(12),
            align_items: AlignItems::Center,
            ..default()
        },
    );
    avec(c, r, &[prise, etiquette])
}

/// Zone de prise d'un curseur : référence la piste.
#[derive(Component)]
pub struct GlissePrise(pub Entity);

/// Curseur en cours de glissement.
#[derive(Resource, Default)]
pub struct Glisse(pub Option<Entity>);

fn demarrer_glisse(ev: On<PointerPress>, prises: Query<&GlissePrise>, mut g: ResMut<Glisse>) {
    if let Ok(p) = prises.get(ev.entity) {
        g.0 = Some(p.0);
    }
}

fn glisser(
    souris: Res<ButtonInput<MouseButton>>,
    mut g: ResMut<Glisse>,
    mut pistes: Query<(&mut Curseur, &RelativeCursorPosition)>,
    prises: Query<(&GlissePrise, &Act)>,
    mut evts: MessageWriter<UiEvt>,
) {
    let Some(piste) = g.0 else {
        return;
    };
    if !souris.pressed(MouseButton::Left) {
        g.0 = None;
        return;
    }
    let Ok((mut cur, rcp)) = pistes.get_mut(piste) else {
        g.0 = None;
        return;
    };
    let Some(n) = rcp.normalized else {
        return;
    };
    let v = cur.depuis_fraction(n.x + 0.5);
    if (v - cur.val).abs() > f32::EPSILON {
        cur.val = v;
        if let Some((_, act)) = prises.iter().find(|(p, _)| p.0 == piste) {
            evts.write(UiEvt { act: *act, val: v });
        }
    }
}

/// Reflète la valeur des curseurs : remplissage, pouce, étiquette.
fn afficher_curseurs(
    curseurs: Query<&Curseur, Changed<Curseur>>,
    mut nodes: Query<&mut Node>,
    mut textes: Query<&mut Text>,
) {
    for cur in &curseurs {
        let f = cur.fraction();
        if let Ok(mut n) = nodes.get_mut(cur.remplissage) {
            n.width = percent(f * 100.0);
        }
        if let Ok(mut n) = nodes.get_mut(cur.pouce) {
            n.left = percent(f * 100.0);
        }
        if let Ok(mut t) = textes.get_mut(cur.etiquette) {
            t.0 = cur.texte();
        }
    }
}

/// Règle un curseur au clavier ou à la manette (`sens` = -1 ou 1, un pas) ; renvoie la nouvelle valeur si elle change.
pub fn ajuster(cur: &mut Curseur, sens: f32) -> Option<f32> {
    let pas = if cur.pas > 0.0 {
        cur.pas
    } else {
        (cur.max - cur.min) / 20.0
    };
    let v = (cur.val + sens * pas).clamp(cur.min, cur.max);
    if (v - cur.val).abs() > f32::EPSILON {
        cur.val = v;
        Some(v)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Interrupteur
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Component)]
pub struct Interrupteur {
    pub on: bool,
    bouton: Entity,
}

const FOND_OFF: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
const FOND_OFF_SURVOL: Color = Color::srgba(1.0, 1.0, 1.0, 0.28);

pub fn interrupteur(c: &mut Commands, on: bool, act: Act) -> Entity {
    let bouton = c
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: px(20),
                height: px(20),
                top: px(2),
                left: px(if on { 24 } else { 2 }),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(if on { TEXTE_SUR_ACCENT } else { TEXTE }),
            Pickable::IGNORE,
        ))
        .id();
    let teinte = Teinte {
        repos: if on { ACCENT } else { FOND_OFF },
        survol: if on {
            nuance(ACCENT, 1.1)
        } else {
            FOND_OFF_SURVOL
        },
        actif: ACCENT,
        bord_repos: if on { ACCENT } else { BORDURE },
        bord_actif: ACCENT,
    };
    let e = c
        .spawn((
            Node {
                width: px(48),
                height: px(26),
                flex_shrink: 0.0,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(13)),
                ..default()
            },
            BackgroundColor(teinte.repos),
            BorderColor::all(teinte.bord_repos),
            Interrupteur { on, bouton },
            teinte,
            Etat::default(),
        ))
        .id();
    interactif(c, e, act, if on { 1.0 } else { 0.0 });
    avec(c, e, &[bouton])
}

fn afficher_interrupteurs(
    q: Query<(Entity, &Interrupteur), Changed<Interrupteur>>,
    mut nodes: Query<&mut Node>,
    mut fonds: Query<&mut BackgroundColor>,
    mut teintes: Query<&mut Teinte>,
    mut cliq: Query<&mut Cliquable>,
) {
    for (e, s) in &q {
        if let Ok(mut n) = nodes.get_mut(s.bouton) {
            n.left = px(if s.on { 24 } else { 2 });
        }
        if let Ok(mut b) = fonds.get_mut(s.bouton) {
            b.0 = if s.on { TEXTE_SUR_ACCENT } else { TEXTE };
        }
        if let Ok(mut t) = teintes.get_mut(e) {
            t.repos = if s.on { ACCENT } else { FOND_OFF };
            t.survol = if s.on {
                nuance(ACCENT, 1.1)
            } else {
                FOND_OFF_SURVOL
            };
            t.bord_repos = if s.on { ACCENT } else { BORDURE };
        }
        if let Ok(mut c) = cliq.get_mut(e) {
            c.val = if s.on { 1.0 } else { 0.0 };
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Menu déroulant
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Component)]
pub struct Deroulant {
    liste: Entity,
    ouvert: bool,
}

/// Menu déroulant : l'en-tête montre le choix courant ; la liste s'ouvre en dessous, chaque option envoie `val` = son
/// indice.
pub fn deroulant(
    c: &mut Commands,
    ic: &Icones,
    options: &[String],
    choix: usize,
    act: Act,
) -> Entity {
    let liste = c
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(HAUTEUR_CONTROLE + 6.0),
                left: px(-1),
                min_width: percent(100),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(5)),
                row_gap: px(2),
                display: Display::None,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(R_CONTROLE + 2.0)),
                ..default()
            },
            BackgroundColor(VERRE_PROFOND),
            BorderColor::all(BORDURE_FORTE),
            GlobalZIndex(60),
            Pickable {
                should_block_lower: true,
                is_hoverable: true,
            },
        ))
        .id();
    for (n, o) in options.iter().enumerate() {
        let l = ligne_liste(c, ic, None, o, "", n == choix, false, act, n as f32);
        c.entity(liste).add_child(l);
    }
    let nom = texte(
        c,
        options.get(choix).cloned().unwrap_or_default(),
        T_CORPS,
        Graisse::Normal,
        TEXTE,
    );
    c.entity(nom).insert(Node {
        flex_grow: 1.0,
        ..default()
    });
    let fleche = icone(c, ic, Icone::Bas, 18.0, TEXTE_2);
    let teinte = Teinte {
        repos: SURFACE,
        survol: SURFACE_SURVOL,
        actif: ACCENT_FOND,
        bord_repos: BORDURE,
        bord_actif: ACCENT,
    };
    let e = c
        .spawn((
            Node {
                width: px(220),
                height: px(HAUTEUR_CONTROLE),
                padding: UiRect::horizontal(px(14)),
                column_gap: px(8),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(R_CONTROLE)),
                ..default()
            },
            BackgroundColor(teinte.repos),
            BorderColor::all(teinte.bord_repos),
            teinte,
            Etat::default(),
            Deroulant {
                liste,
                ouvert: false,
            },
            Hovered::default(),
            Focusable,
            Outline::new(px(2), px(2), Color::NONE),
            // Pas de `Cliquable` : l'en-tête ouvre la liste, il n'envoie rien.
            act,
        ))
        .id();
    avec(c, e, &[nom, fleche, liste])
}

// ---------------------------------------------------------------------------------------------------------------------
// Systèmes
// ---------------------------------------------------------------------------------------------------------------------

/// Clic de souris : demande l'activation du composant.
fn sur_clic(
    mut ev: On<PointerClick>,
    q: Query<(), With<Focusable>>,
    mut w: MessageWriter<Activer>,
) {
    if q.contains(ev.entity) {
        w.write(Activer(ev.entity));
        ev.propagate(false);
    }
}

/// Traite les activations : envoie le message d'action, bascule l'interrupteur, ouvre ou ferme le menu déroulant.
fn activer(
    mut lus: MessageReader<Activer>,
    mut evts: MessageWriter<UiEvt>,
    cliquables: Query<(&Act, &Cliquable)>,
    mut interrupteurs: Query<(&mut Interrupteur, &Act)>,
    mut deroulants: Query<&mut Deroulant>,
    mut nodes: Query<&mut Node>,
) {
    for Activer(e) in lus.read() {
        if let Ok(mut d) = deroulants.get_mut(*e) {
            d.ouvert = !d.ouvert;
            if let Ok(mut n) = nodes.get_mut(d.liste) {
                n.display = if d.ouvert {
                    Display::Flex
                } else {
                    Display::None
                };
            }
            continue;
        }
        if let Ok((mut s, act)) = interrupteurs.get_mut(*e) {
            s.on = !s.on;
            evts.write(UiEvt {
                act: *act,
                val: if s.on { 1.0 } else { 0.0 },
            });
            continue;
        }
        if let Ok((act, c)) = cliquables.get(*e) {
            evts.write(UiEvt {
                act: *act,
                val: c.val,
            });
        }
    }
}

/// Applique les couleurs d'état (repos, survol, actif) et l'anneau de focus au clavier ou à la manette.
#[allow(clippy::type_complexity)]
fn appliquer_teintes(
    focus: Res<super::shell::Focus>,
    mut q: Query<(
        Entity,
        &Teinte,
        &Etat,
        Option<&Hovered>,
        &mut BackgroundColor,
        &mut BorderColor,
        Option<&mut Outline>,
    )>,
) {
    for (e, t, etat, survol, mut fond, mut bord, outline) in &mut q {
        let sur = survol.is_some_and(|h| h.get()) || (focus.courant == Some(e) && focus.clavier);
        let fond_voulu = if etat.inactif {
            t.repos
        } else if etat.actif {
            t.actif
        } else if sur {
            t.survol
        } else {
            t.repos
        };
        if fond.0 != fond_voulu {
            fond.0 = fond_voulu;
        }
        let bord_voulu = if etat.actif {
            t.bord_actif
        } else {
            t.bord_repos
        };
        if bord.top != bord_voulu {
            *bord = BorderColor::all(bord_voulu);
        }
        if let Some(mut o) = outline {
            let voulu = if focus.clavier && focus.courant == Some(e) {
                ACCENT
            } else {
                Color::NONE
            };
            if o.color != voulu {
                o.color = voulu;
            }
        }
    }
}

/// Anneau de focus pour les composants sans `Teinte` (curseurs).
fn anneau_simple(
    focus: Res<super::shell::Focus>,
    mut q: Query<(Entity, &mut Outline), (With<Focusable>, Without<Teinte>)>,
) {
    for (e, mut o) in &mut q {
        let voulu = if focus.clavier && focus.courant == Some(e) {
            ACCENT
        } else {
            Color::NONE
        };
        if o.color != voulu {
            o.color = voulu;
        }
    }
}

/// Défilement à la molette sur les zones `Defilable` survolées.
fn defiler(
    mut molette: MessageReader<bevy::input::mouse::MouseWheel>,
    mut q: Query<(&Hovered, &mut ScrollPosition), With<Defilable>>,
) {
    let dy: f32 = molette.read().map(|m| m.y).sum();
    if dy == 0.0 {
        return;
    }
    for (h, mut s) in &mut q {
        if h.get() {
            s.y = (s.y - dy * 48.0).max(0.0);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Barre de défilement et suivi du focus
// ---------------------------------------------------------------------------------------------------------------------

/// Barre d'une zone défilante : sa poignée suit la position, et disparaît quand tout tient à l'écran.
#[derive(Component)]
pub struct Ascenseur {
    zone: Entity,
    poignee: Entity,
}

pub fn ascenseur(c: &mut Commands, zone: Entity) -> Entity {
    let poignee = c
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.28)),
            Pickable::IGNORE,
        ))
        .id();
    let piste = c
        .spawn((
            Node {
                width: px(6),
                height: percent(100),
                flex_shrink: 0.0,
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.06)),
            Ascenseur { zone, poignee },
        ))
        .id();
    c.entity(piste).add_child(poignee);
    piste
}

/// Part visible et part parcourue, en pour cent de la piste : (haut de la poignée, hauteur). `None` si tout tient.
fn poignee(visible: f32, contenu: f32, defilement: f32) -> Option<(f32, f32)> {
    if visible <= 0.0 || contenu <= visible + 1.0 {
        return None;
    }
    let hauteur = (visible / contenu).clamp(0.08, 1.0);
    let part = (defilement / (contenu - visible)).clamp(0.0, 1.0);
    Some((part * (1.0 - hauteur) * 100.0, hauteur * 100.0))
}

fn suivre_ascenseurs(
    pistes: Query<&Ascenseur>,
    mut zones: Query<(&ComputedNode, &mut ScrollPosition), With<Defilable>>,
    mut nodes: Query<&mut Node>,
) {
    for a in &pistes {
        let Ok((c, mut s)) = zones.get_mut(a.zone) else {
            continue;
        };
        let k = c.inverse_scale_factor();
        let (visible, contenu) = (c.size().y * k, c.content_size().y * k);
        // La molette ne doit pas accumuler au-delà du bas.
        let max = (contenu - visible).max(0.0);
        if contenu > 0.0 && s.y > max {
            s.y = max;
        }
        let Ok(mut n) = nodes.get_mut(a.poignee) else {
            continue;
        };
        let voulu = poignee(visible, contenu, s.y);
        let (haut, hauteur, affiche) = match voulu {
            Some((h, l)) => (percent(h), percent(l), Display::Flex),
            None => (percent(0.0), percent(100.0), Display::None),
        };
        if n.top != haut || n.height != hauteur || n.display != affiche {
            n.top = haut;
            n.height = hauteur;
            n.display = affiche;
        }
    }
}

/// Au clavier ou à la manette, la zone défilante suit le composant focalisé.
fn suivre_focus(
    focus: Res<super::shell::Focus>,
    mut vu: Local<Option<Entity>>,
    noeuds: Query<(&UiGlobalTransform, &ComputedNode)>,
    parents: Query<&ChildOf>,
    mut zones: Query<&mut ScrollPosition, With<Defilable>>,
) {
    if *vu == focus.courant {
        return;
    }
    *vu = focus.courant;
    let (Some(e), true) = (focus.courant, focus.clavier) else {
        return;
    };
    let mut a = e;
    let zone = loop {
        let Ok(p) = parents.get(a) else {
            return;
        };
        a = p.parent();
        if zones.contains(a) {
            break a;
        }
    };
    let (Ok((t, n)), Ok((tz, z))) = (noeuds.get(e), noeuds.get(zone)) else {
        return;
    };
    let k = z.inverse_scale_factor();
    // Une marge d'une ligne : on voit ce qui vient ensuite.
    let marge = 60.0 / k.max(0.01);
    let haut = t.translation.y - n.size().y * 0.5 - marge;
    let bas = t.translation.y + n.size().y * 0.5 + marge;
    let (zhaut, zbas) = (
        tz.translation.y - z.size().y * 0.5,
        tz.translation.y + z.size().y * 0.5,
    );
    let Ok(mut s) = zones.get_mut(zone) else {
        return;
    };
    if haut < zhaut {
        s.y = (s.y - (zhaut - haut) * k).max(0.0);
    } else if bas > zbas {
        s.y += (bas - zbas) * k;
    }
}

pub fn plugin(app: &mut App) {
    app.add_message::<UiEvt>()
        .add_message::<Activer>()
        .init_resource::<Glisse>()
        .add_observer(sur_clic)
        .add_observer(demarrer_glisse)
        .add_systems(
            Update,
            (
                glisser,
                afficher_curseurs,
                afficher_interrupteurs,
                // `Focus` n'existe que dans l'état Interface : un vol lancé en direct ne doit pas les exécuter.
                appliquer_teintes.run_if(resource_exists::<super::shell::Focus>),
                anneau_simple.run_if(resource_exists::<super::shell::Focus>),
                defiler,
                suivre_focus.run_if(resource_exists::<super::shell::Focus>),
                suivre_ascenseurs,
            )
                .chain(),
        )
        .add_systems(PostUpdate, activer);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cur(min: f32, max: f32, pas: f32, val: f32) -> Curseur {
        Curseur {
            min,
            max,
            pas,
            val,
            unite: "km",
            decimales: 0,
            remplissage: Entity::PLACEHOLDER,
            pouce: Entity::PLACEHOLDER,
            etiquette: Entity::PLACEHOLDER,
        }
    }

    #[test]
    fn le_curseur_arrondit_au_pas_et_reste_dans_la_plage() {
        let c = cur(10.0, 100.0, 5.0, 40.0);
        assert_eq!(c.depuis_fraction(0.0), 10.0);
        assert_eq!(c.depuis_fraction(1.0), 100.0);
        assert_eq!(c.depuis_fraction(2.0), 100.0);
        assert_eq!(c.depuis_fraction(-1.0), 10.0);
        assert_eq!(c.depuis_fraction(0.5), 55.0);
    }

    #[test]
    fn la_valeur_du_curseur_s_ecrit_a_la_francaise() {
        let mut c = cur(0.0, 2.0, 0.1, 1.5);
        c.decimales = 1;
        assert_eq!(c.texte(), "1,5 km");
        c.unite = "";
        assert_eq!(c.texte(), "1,5");
        c.unite = "°";
        assert_eq!(c.texte(), "1,5°");
    }

    #[test]
    fn la_poignee_de_defilement_dit_ou_l_on_est() {
        assert_eq!(poignee(500.0, 500.0, 0.0), None);
        assert_eq!(poignee(500.0, 1000.0, 0.0), Some((0.0, 50.0)));
        assert_eq!(poignee(500.0, 1000.0, 500.0), Some((50.0, 50.0)));
        assert_eq!(poignee(500.0, 1000.0, 9999.0), Some((50.0, 50.0)));
    }

    #[test]
    fn la_fraction_est_bornee() {
        let c = cur(0.0, 10.0, 1.0, 25.0);
        assert_eq!(c.fraction(), 1.0);
        let c = cur(5.0, 5.0, 1.0, 5.0);
        assert_eq!(c.fraction(), 0.0);
    }

    #[test]
    fn les_fleches_reglent_le_curseur_pas_a_pas_et_s_arretent_aux_bornes() {
        let mut c = cur(0.0, 10.0, 2.0, 8.0);
        assert_eq!(ajuster(&mut c, 1.0), Some(10.0));
        assert_eq!(ajuster(&mut c, 1.0), None);
        assert_eq!(ajuster(&mut c, -1.0), Some(8.0));
    }
}
