//! Écran « réglages » : Graphismes (préréglages Bas, Moyen, Élevé, Ultra), Commandes (réaffectation), Audio, Aides, Interface
//! et Accessibilité. Chaque réglage lit et écrit la ressource réelle du jeu (`GfxSettings`, `Keybinds`, `AudioCfg`) : rien
//! n'est affiché sans effet.

use bevy::{
    input::keyboard::{KeyCode, KeyboardInput},
    picking::hover::Hovered,
    prelude::*,
};

use crate::audio_cfg::AudioCfg;
use crate::gfx::{AaMode, GfxSettings, Quality};
use crate::keybinds::{BindAction, Keybinds, Preset, key_label};

use super::icones::{Icone, Icones};
use super::shell::*;
use super::theme::*;
use super::widgets::*;

pub const ECRAN: u32 = 4;
const A_ONGLET: Act = act(ECRAN, 1);
const A_PRESET: Act = act(ECRAN, 2);
const A_AA: Act = act(ECRAN, 3);
const A_NETTETE: Act = act(ECRAN, 4);
const A_NUAGES: Act = act(ECRAN, 5);
const A_ARBRES: Act = act(ECRAN, 6);
const A_BATI: Act = act(ECRAN, 7);
const A_SOL: Act = act(ECRAN, 8);
const A_DISPOSITION: Act = act(ECRAN, 10);
const A_ZONE_MORTE: Act = act(ECRAN, 11);
const A_EXPO: Act = act(ECRAN, 12);
const A_INV_ROULIS: Act = act(ECRAN, 13);
const A_INV_TANGAGE: Act = act(ECRAN, 14);
const A_INV_LACET: Act = act(ECRAN, 15);
const A_VOL_GENERAL: Act = act(ECRAN, 20);
const A_VARIO: Act = act(ECRAN, 21);
const A_VENT: Act = act(ECRAN, 22);
const A_CABLE: Act = act(ECRAN, 23);
const A_AMBIANCE: Act = act(ECRAN, 24);
const A_ASSISTANCE: Act = act(ECRAN, 30);
const A_AIDE_REMORQUAGE: Act = act(ECRAN, 31);
const A_METEO_LIVE: Act = act(ECRAN, 32);
const A_ECHELLE: Act = act(ECRAN, 33);
const A_INFOBULLES: Act = act(ECRAN, 34);
const A_TEXTE_GRAND: Act = act(ECRAN, 35);
const A_ANIM_REDUITES: Act = act(ECRAN, 36);
const A_TETE: Act = act(ECRAN, 37);
/// Les actions de réaffectation d'une commande : 40 + indice dans `BindAction::ALL`.
const A_TOUCHE_BASE: u32 = 40;

const ONGLETS: [(Option<Icone>, &str); 6] = [
    (Some(Icone::Ecran), "Graphismes"),
    (Some(Icone::Manette), "Commandes"),
    (Some(Icone::Audio), "Audio"),
    (Some(Icone::Boussole), "Aides"),
    (Some(Icone::Fenetre), "Interface"),
    (Some(Icone::Accessibilite), "Accessibilité"),
];

/// Préférences de l'interface, enregistrées dans `config/interface.txt`.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct PrefInterface {
    /// Échelle de l'interface (1,0 = taille d'origine).
    pub echelle: f32,
    pub infobulles: bool,
    /// Texte et boutons agrandis (+ 15 %).
    pub texte_grand: bool,
    /// Plus d'animation automatique : le hangar ne tourne plus seul, les vols de caméra sont instantanés.
    pub animations_reduites: bool,
    /// Tête du pilote qui bouge dans l'habitacle (facteur de charge, roulage, décrochage) ; à couper si le mouvement gêne.
    pub mouvements_tete: bool,
}

impl Default for PrefInterface {
    fn default() -> Self {
        Self {
            echelle: 1.0,
            infobulles: true,
            texte_grand: false,
            animations_reduites: false,
            mouvements_tete: true,
        }
    }
}

pub const FICHIER_INTERFACE: &str = "config/interface.txt";

impl PrefInterface {
    pub fn depuis_texte(t: &str) -> Self {
        let mut p = Self::default();
        for l in t.lines() {
            let Some((k, v)) = l.split_once('=') else {
                continue;
            };
            let v = v.trim();
            let oui = matches!(v, "1" | "oui" | "true");
            match k.trim() {
                "echelle" => {
                    if let Ok(x) = v.replace(',', ".").parse::<f32>() {
                        p.echelle = x.clamp(0.7, 1.5);
                    }
                }
                "infobulles" => p.infobulles = oui,
                "texte_grand" => p.texte_grand = oui,
                "animations_reduites" => p.animations_reduites = oui,
                "mouvements_tete" => p.mouvements_tete = oui,
                _ => {}
            }
        }
        p
    }

    pub fn vers_texte(&self) -> String {
        format!(
            "echelle={:.2}\ninfobulles={}\ntexte_grand={}\nanimations_reduites={}\nmouvements_tete={}\n",
            self.echelle,
            self.infobulles as u8,
            self.texte_grand as u8,
            self.animations_reduites as u8,
            self.mouvements_tete as u8
        )
    }

    pub fn charger() -> Self {
        std::fs::read_to_string(FICHIER_INTERFACE)
            .map(|t| Self::depuis_texte(&t))
            .unwrap_or_default()
    }

    pub fn enregistrer(&self) {
        let _ = std::fs::create_dir_all("config");
        let _ = std::fs::write(FICHIER_INTERFACE, self.vers_texte());
    }

    /// Facteur appliqué à l'échelle de l'écran.
    pub fn facteur(&self) -> f32 {
        self.echelle * if self.texte_grand { 1.15 } else { 1.0 }
    }
}

/// Réglages graphiques édités dans l'interface (relus du fichier `config/graphismes.txt`, que le vol relit à son tour).
#[derive(Resource)]
pub struct GfxMenu(pub GfxSettings);

impl Default for GfxMenu {
    fn default() -> Self {
        Self(GfxSettings::load(GfxSettings::preset(Quality::Medium)))
    }
}

/// État de l'écran réglages.
#[derive(Resource, Default)]
pub struct EtatReglages {
    pub onglet: usize,
    /// Commande en attente d'une touche (réaffectation).
    pub capture: Option<BindAction>,
}

impl EtatReglages {
    /// Essais et captures : `--interface-onglet <0 à 5>`.
    pub fn depuis_args() -> Self {
        let a: Vec<String> = std::env::args().collect();
        let onglet = a
            .iter()
            .position(|x| x == "--interface-onglet")
            .and_then(|i| a.get(i + 1))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        Self {
            onglet,
            capture: None,
        }
    }
}

fn rangee(c: &mut Commands, nom: &str, controle: Entity) -> Entity {
    let r = boite(
        c,
        Node {
            width: percent(100),
            min_height: px(54),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(24),
            border: UiRect::bottom(px(1)),
            ..default()
        },
    );
    c.entity(r).insert(BorderColor::all(SEPARATEUR));
    let t = texte(c, nom, T_CORPS, Graisse::Normal, TEXTE);
    avec(c, r, &[t, controle])
}

fn large(c: &mut Commands, e: Entity, largeur: f32) -> Entity {
    let b = boite(
        c,
        Node {
            width: px(largeur),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexEnd,
            ..default()
        },
    );
    avec(c, b, &[e])
}

fn switch_rangee(c: &mut Commands, nom: &str, on: bool, a: Act) -> Entity {
    let s = interrupteur(c, on, a);
    rangee(c, nom, s)
}

fn curseur_rangee(
    c: &mut Commands,
    nom: &str,
    (min, max, pas): (f32, f32, f32),
    val: f32,
    unite: &'static str,
    dec: usize,
    a: Act,
) -> Entity {
    let s = curseur(c, min, max, pas, val, unite, dec, a);
    let l = large(c, s, 340.0);
    rangee(c, nom, l)
}

pub fn construire(c: &mut Commands, ic: &Icones, e: &mut super::Ecrans) -> Entity {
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
    let onglet = e.etat_reglages.onglet.min(ONGLETS.len() - 1);
    let p = panneau(
        c,
        Node {
            width: px(920),
            height: percent(86),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(28)),
            row_gap: px(18),
            ..default()
        },
    );
    let barre = onglets(c, ic, &ONGLETS, onglet, A_ONGLET);
    let sep = separateur(c);
    // Zone défilante du contenu.
    let zone = c
        .spawn((
            Node {
                width: percent(100),
                flex_grow: 1.0,
                flex_basis: px(0),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                padding: UiRect::right(px(10)),
                ..default()
            },
            Defilable,
            Hovered::default(),
            ScrollPosition::default(),
            Pickable {
                should_block_lower: false,
                is_hoverable: true,
            },
        ))
        .id();
    let contenu = match onglet {
        0 => graphismes(c, ic, &e.gfx.0),
        1 => commandes(c, ic, &e.touches, &e.etat_reglages),
        2 => audio(c, &e.audio),
        3 => aides(c, &e.prep),
        4 => interface(c, &e.pref),
        _ => accessibilite(c, &e.pref),
    };
    avec(c, zone, &contenu);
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
    let pied = ligne(c, 12.0);
    avec(c, pied, &[retour]);
    avec(c, p, &[barre, sep, zone, pied]);
    avec(c, racine, &[p])
}

fn graphismes(c: &mut Commands, ic: &Icones, g: &GfxSettings) -> Vec<Entity> {
    let mut v = Vec::new();
    let noms = ["Bas", "Moyen", "Élevé", "Ultra"];
    let actif = Quality::ALL.iter().position(|q| *q == g.quality);
    let s = segments(c, &noms, actif, A_PRESET);
    v.push(rangee(c, "Préréglage", s));
    let aas: Vec<String> = AaMode::ALL
        .iter()
        .map(|a| a.display().to_string())
        .collect();
    let choix = AaMode::ALL.iter().position(|a| *a == g.aa).unwrap_or(0);
    let d = deroulant(c, ic, &aas, choix, A_AA);
    let l = large(c, d, 240.0);
    v.push(rangee(c, "Anticrénelage", l));
    v.push(switch_rangee(c, "Netteté adaptative", g.sharpen, A_NETTETE));
    v.push(switch_rangee(
        c,
        "Nuages volumétriques",
        g.volumetric_clouds,
        A_NUAGES,
    ));
    v.push(curseur_rangee(
        c,
        "Distance des arbres",
        (300.0, 4000.0, 100.0),
        g.tree_radius as f32,
        "m",
        0,
        A_ARBRES,
    ));
    v.push(curseur_rangee(
        c,
        "Distance des bâtiments",
        (1000.0, 8000.0, 250.0),
        g.building_radius as f32,
        "m",
        0,
        A_BATI,
    ));
    v.push(curseur_rangee(
        c,
        "Détail du sol",
        (0.0, 4.0, 0.25),
        g.micro,
        "",
        2,
        A_SOL,
    ));
    v
}

fn commandes(c: &mut Commands, _ic: &Icones, kb: &Keybinds, etat: &EtatReglages) -> Vec<Entity> {
    let mut v = Vec::new();
    let actif = match kb.preset {
        Preset::Azerty => Some(0),
        Preset::Qwerty => Some(1),
        Preset::Custom => None,
    };
    let s = segments(c, &["AZERTY", "QWERTY"], actif, A_DISPOSITION);
    v.push(rangee(c, "Disposition du clavier", s));
    for (i, a) in BindAction::ALL.iter().enumerate() {
        let attente = etat.capture == Some(*a);
        let libelle = if attente {
            "Appuyer sur une touche"
        } else {
            key_label(kb.key(*a))
        };
        let b = bouton(
            c,
            _ic,
            if attente {
                StyleBouton::Primaire
            } else {
                StyleBouton::Secondaire
            },
            None,
            libelle,
            None,
            act(ECRAN, A_TOUCHE_BASE + i as u32),
            0.0,
        );
        let l = large(c, b, 240.0);
        v.push(rangee(c, a.label(), l));
    }
    v.push(curseur_rangee(
        c,
        "Zone morte des axes",
        (0.0, 0.4, 0.01),
        kb.axis.deadzone,
        "",
        2,
        A_ZONE_MORTE,
    ));
    v.push(curseur_rangee(
        c,
        "Courbe des axes",
        (0.0, 0.9, 0.05),
        kb.axis.expo,
        "",
        2,
        A_EXPO,
    ));
    v.push(switch_rangee(
        c,
        "Inverser le roulis",
        kb.axis.invert_roll,
        A_INV_ROULIS,
    ));
    v.push(switch_rangee(
        c,
        "Inverser le tangage",
        kb.axis.invert_pitch,
        A_INV_TANGAGE,
    ));
    v.push(switch_rangee(
        c,
        "Inverser le lacet",
        kb.axis.invert_rudder,
        A_INV_LACET,
    ));
    v
}

fn audio(c: &mut Commands, a: &AudioCfg) -> Vec<Entity> {
    let r = (0.0, 100.0, 5.0);
    vec![
        curseur_rangee(
            c,
            "Volume général",
            r,
            a.percent as f32,
            "%",
            0,
            A_VOL_GENERAL,
        ),
        curseur_rangee(c, "Variomètre", r, a.vario as f32, "%", 0, A_VARIO),
        curseur_rangee(c, "Vent relatif", r, a.wind as f32, "%", 0, A_VENT),
        curseur_rangee(c, "Câble de remorquage", r, a.cable as f32, "%", 0, A_CABLE),
        curseur_rangee(
            c,
            "Moteur et ambiance",
            r,
            a.ambiance as f32,
            "%",
            0,
            A_AMBIANCE,
        ),
    ]
}

fn aides(c: &mut Commands, p: &Preparation) -> Vec<Entity> {
    vec![
        switch_rangee(c, "Assistance au pilotage", p.loadout.assist, A_ASSISTANCE),
        switch_rangee(
            c,
            "Aide au remorquage",
            p.aide_remorquage,
            A_AIDE_REMORQUAGE,
        ),
        switch_rangee(c, "Météo en direct", p.loadout.live_weather, A_METEO_LIVE),
    ]
}

fn interface(c: &mut Commands, p: &PrefInterface) -> Vec<Entity> {
    vec![
        curseur_rangee(
            c,
            "Taille de l'interface",
            (0.8, 1.4, 0.05),
            p.echelle,
            "",
            2,
            A_ECHELLE,
        ),
        switch_rangee(c, "Info-bulles", p.infobulles, A_INFOBULLES),
    ]
}

fn accessibilite(c: &mut Commands, p: &PrefInterface) -> Vec<Entity> {
    vec![
        switch_rangee(c, "Texte et boutons agrandis", p.texte_grand, A_TEXTE_GRAND),
        switch_rangee(
            c,
            "Réduire les animations",
            p.animations_reduites,
            A_ANIM_REDUITES,
        ),
        switch_rangee(c, "Mouvements de la tête", p.mouvements_tete, A_TETE),
    ]
}

/// Actions de l'écran.
#[allow(clippy::too_many_arguments)]
pub fn gerer(
    mut lus: MessageReader<UiEvt>,
    mut nav: ResMut<Nav>,
    mut etat: ResMut<EtatReglages>,
    mut gfx: ResMut<GfxMenu>,
    mut touches: ResMut<Keybinds>,
    mut audio: ResMut<AudioCfg>,
    mut prep: ResMut<Preparation>,
    mut pref: ResMut<PrefInterface>,
) {
    if nav.ecran != Ecran::Reglages {
        return;
    }
    for e in lus.read() {
        if ecran_de(e.act) != ECRAN {
            continue;
        }
        let n = e.val.max(0.0) as usize;
        let oui = e.val >= 0.5;
        match e.act {
            A_ONGLET => {
                etat.onglet = n.min(ONGLETS.len() - 1);
                etat.capture = None;
                nav.actualiser();
            }
            A_PRESET => {
                if let Some(q) = Quality::ALL.get(n) {
                    gfx.0 = GfxSettings::preset(*q);
                    gfx.0.save();
                    nav.actualiser();
                }
            }
            A_AA => {
                if let Some(a) = AaMode::ALL.get(n) {
                    gfx.0.aa = *a;
                    gfx.0.save();
                }
            }
            A_NETTETE => {
                gfx.0.sharpen = oui;
                gfx.0.save();
            }
            A_NUAGES => {
                gfx.0.volumetric_clouds = oui;
                gfx.0.save();
            }
            A_ARBRES => {
                gfx.0.tree_radius = e.val as f64;
                gfx.0.save();
            }
            A_BATI => {
                gfx.0.building_radius = e.val as f64;
                gfx.0.save();
            }
            A_SOL => {
                gfx.0.micro = e.val;
                gfx.0.save();
            }
            A_DISPOSITION => {
                touches.set_preset(if n == 1 {
                    Preset::Qwerty
                } else {
                    Preset::Azerty
                });
                touches.save();
                nav.actualiser();
            }
            A_ZONE_MORTE => {
                touches.axis.deadzone = e.val;
                touches.save();
            }
            A_EXPO => {
                touches.axis.expo = e.val;
                touches.save();
            }
            A_INV_ROULIS => {
                touches.axis.invert_roll = oui;
                touches.save();
            }
            A_INV_TANGAGE => {
                touches.axis.invert_pitch = oui;
                touches.save();
            }
            A_INV_LACET => {
                touches.axis.invert_rudder = oui;
                touches.save();
            }
            A_VOL_GENERAL => {
                audio.percent = e.val as u32;
                audio.save();
            }
            A_VARIO => {
                audio.vario = e.val as u32;
                audio.save();
            }
            A_VENT => {
                audio.wind = e.val as u32;
                audio.save();
            }
            A_CABLE => {
                audio.cable = e.val as u32;
                audio.save();
            }
            A_AMBIANCE => {
                audio.ambiance = e.val as u32;
                audio.save();
            }
            A_ASSISTANCE => prep.loadout.assist = oui,
            A_AIDE_REMORQUAGE => prep.aide_remorquage = oui,
            A_METEO_LIVE => prep.loadout.live_weather = oui,
            A_ECHELLE => {
                pref.echelle = e.val;
                pref.enregistrer();
            }
            A_INFOBULLES => {
                pref.infobulles = oui;
                pref.enregistrer();
            }
            A_TEXTE_GRAND => {
                pref.texte_grand = oui;
                pref.enregistrer();
            }
            A_ANIM_REDUITES => {
                pref.animations_reduites = oui;
                pref.enregistrer();
            }
            A_TETE => {
                pref.mouvements_tete = oui;
                pref.enregistrer();
            }
            a if ecran_de(a) == ECRAN && (a.0 & 0xff) >= A_TOUCHE_BASE => {
                let i = ((a.0 & 0xff) - A_TOUCHE_BASE) as usize;
                if let Some(action) = BindAction::ALL.get(i) {
                    etat.capture = Some(*action);
                    nav.actualiser();
                }
            }
            _ => {}
        }
    }
}

/// Réaffectation : la prochaine touche pressée devient la touche de la commande en attente (Échap annule).
pub fn capturer_touche(
    mut touches_in: MessageReader<KeyboardInput>,
    mut nav: ResMut<Nav>,
    mut etat: ResMut<EtatReglages>,
    mut kb: ResMut<Keybinds>,
) {
    if nav.ecran != Ecran::Reglages {
        touches_in.clear();
        return;
    }
    let Some(action) = etat.capture else {
        touches_in.clear();
        return;
    };
    for t in touches_in.read() {
        if !t.state.is_pressed() {
            continue;
        }
        if t.key_code != KeyCode::Escape {
            kb.set_key(action, t.key_code);
            kb.save();
        }
        etat.capture = None;
        nav.actualiser();
        break;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_preferences_font_l_aller_retour() {
        let p = PrefInterface {
            echelle: 1.2,
            infobulles: false,
            texte_grand: true,
            animations_reduites: true,
            mouvements_tete: false,
        };
        let q = PrefInterface::depuis_texte(&p.vers_texte());
        assert!((q.echelle - 1.2).abs() < 1e-3);
        assert!(!q.infobulles && q.texte_grand && q.animations_reduites && !q.mouvements_tete);
        assert!((q.facteur() - 1.2 * 1.15).abs() < 1e-3);
    }

    #[test]
    fn les_actions_de_touches_ne_chevauchent_pas_les_autres() {
        let max = A_TOUCHE_BASE + BindAction::ALL.len() as u32;
        assert!(max <= 0xff);
        const _: () = assert!(A_TETE.0 & 0xff < A_TOUCHE_BASE);
    }

    #[test]
    fn les_quatre_prereglages_existent() {
        assert_eq!(Quality::ALL.len(), 4);
        assert_ne!(
            GfxSettings::preset(Quality::Light),
            GfxSettings::preset(Quality::Ultra)
        );
    }
}
