//! Menu de pause en vol (Échap ou bouton Start de la manette) : l'état du vol, reprendre, tous les réglages utiles en vol
//! (mêmes onglets que le menu principal), revenir au menu sans relancer le programme, quitter. Le cœur de simulation est
//! en pause tant que le menu est ouvert. Les réglages s'appliquent tout de suite : l'image reste visible à droite du
//! panneau pour en juger.
//!
//! Souris et molette, clavier (flèches, Tab, Entrée, Échap) ou manette (croix, A, B). Ce module porte aussi le compteur
//! d'images par seconde.

use bevy::audio::{AudioSink, GlobalVolume};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::audio_cfg::{self, AudioCfg};
use crate::chargement::FlightIntro;
use crate::gfx::GfxSettings;
use crate::hud::HudState;
use crate::keybinds::Keybinds;
use crate::ui::graphismes::{self, Effet};
use crate::ui::icones::{Icone, Icones};
use crate::ui::reglages::{self, EtatReglages, ONGLETS_VOL, PrefInterface};
use crate::ui::shell::{Focus, act, ecran_de};
use crate::ui::theme::*;
use crate::ui::widgets::*;
use crate::{AppState, Clock};

#[derive(Resource, Default)]
pub struct Pause {
    open: bool,
    /// Le panneau des réglages est déplié.
    reglages: bool,
    /// Le cœur était déjà en pause quand on a ouvert le menu (on ne le relance pas à la fermeture).
    was_paused: bool,
    dirty: bool,
    /// Durée écoulée depuis l'entrée en vol (pour l'essai automatique `--retour-menu-apres`).
    age: f32,
    auto_opened: bool,
    /// Échelle d'interface du vol, à rendre à la fermeture.
    echelle_vol: Option<f32>,
}

impl Pause {
    pub fn ouverte(&self) -> bool {
        self.open
    }
}

#[derive(Component)]
struct PauseUi;

/// Compteur d'images par seconde posé sur l'image en vol.
#[derive(Component)]
struct CompteurVol;

/// Tout texte à tenir à jour avec la mesure des images par seconde.
#[derive(Component)]
struct TexteIps;

const ECRAN_PAUSE: u32 = 7;
const A_REPRENDRE: Act = act(ECRAN_PAUSE, 1);
const A_REGLAGES: Act = act(ECRAN_PAUSE, 2);
const A_MENU: Act = act(ECRAN_PAUSE, 3);
const A_QUITTER: Act = act(ECRAN_PAUSE, 4);

/// Les boutons de la colonne, de haut en bas.
const BOUTONS: [(Act, &str, Icone); 4] = [
    (A_REPRENDRE, "Reprendre le vol", Icone::Droite),
    (A_REGLAGES, "Réglages", Icone::Reglages),
    (A_MENU, "Retour au menu", Icone::Accueil),
    (A_QUITTER, "Quitter le simulateur", Icone::Fermer),
];

pub fn plugin(app: &mut App) {
    app.init_resource::<Pause>()
        .add_systems(OnEnter(AppState::Flight), reset)
        .add_systems(OnExit(AppState::Flight), sortir)
        .add_systems(
            Update,
            (
                toggle,
                focus_lost,
                tenir,
                crate::ui::shell::suivre_survol.run_if(ouverte),
                crate::ui::shell::navigation.run_if(ouverte),
                reglages::capturer_touche,
                gerer,
                son.run_if(resource_changed::<AudioCfg>),
                habiller,
                rebuild,
                crate::ui::shell::restaurer_focus.run_if(ouverte),
                compteur,
                auto_return,
            )
                .chain()
                .run_if(in_state(AppState::Flight)),
        );
}

fn ouverte(pause: Res<Pause>) -> bool {
    pause.open
}

fn reset(mut commands: Commands, mut pause: ResMut<Pause>) {
    *pause = Pause::default();
    // Les composants de l'interface prennent leurs couleurs d'état tant que ce focus existe.
    commands.insert_resource(Focus::default());
}

fn sortir(
    mut commands: Commands,
    tout: Query<Entity, Or<(With<PauseUi>, With<CompteurVol>)>>,
    mut pause: ResMut<Pause>,
    mut scale: ResMut<UiScale>,
) {
    for e in &tout {
        commands.entity(e).despawn();
    }
    if let Some(e) = pause.echelle_vol.take() {
        scale.0 = e;
    }
    pause.open = false;
    commands.remove_resource::<Focus>();
}

fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    mut pause: ResMut<Pause>,
    mut clock: ResMut<Clock>,
    intro: Option<Res<FlightIntro>>,
) {
    if intro.is_some() {
        return;
    }
    let pad = |b: GamepadButton| pads.iter().any(|g| g.just_pressed(b));
    // Panneau des réglages ouvert : Échap et B le referment d'abord (voir `gerer`).
    let simple = pause.open && !pause.reglages;
    if pad(GamepadButton::Start)
        || (keys.just_pressed(KeyCode::Escape) && (!pause.open || simple))
        || (pad(GamepadButton::East) && simple)
    {
        close_or_open(&mut pause, &mut clock);
    }
}

/// La fenêtre perd le focus (Alt+Tab, clic ailleurs) : le vol se met en pause plutôt que de se poursuivre sans pilote. Pas pendant
/// le chargement, après la fin du vol, ni pour les captures et les bancs (leur fenêtre n'a pas forcément le focus).
fn focus_lost(
    mut events: MessageReader<bevy::window::WindowFocused>,
    mut pause: ResMut<Pause>,
    mut clock: ResMut<Clock>,
    intro: Option<Res<FlightIntro>>,
    stats: Res<crate::bilan::FlightStats>,
    args: Res<crate::Args>,
) {
    let lost = events.read().any(|e| !e.focused);
    if lost
        && should_auto_pause(
            pause.open,
            intro.is_some(),
            stats.ended(),
            args.capture.is_some() || args.bench.is_some(),
        )
    {
        close_or_open(&mut pause, &mut clock);
    }
}

/// Décision de la pause automatique à la perte de focus.
fn should_auto_pause(already_open: bool, loading: bool, ended: bool, automated: bool) -> bool {
    !already_open && !loading && !ended && !automated
}

fn close_or_open(pause: &mut Pause, clock: &mut Clock) {
    pause.open = !pause.open;
    pause.reglages = false;
    pause.dirty = true;
    if pause.open {
        pause.was_paused = clock.paused;
        clock.paused = true;
    } else {
        clock.paused = pause.was_paused;
    }
}

/// La touche de pause du vol ne doit pas relancer le temps derrière le menu.
fn tenir(pause: Res<Pause>, mut clock: ResMut<Clock>) {
    if pause.open && !clock.paused {
        clock.paused = true;
    }
}

/// Ce que les actions du menu de pause peuvent modifier.
#[derive(SystemParam)]
struct Ctx<'w, 's> {
    clock: ResMut<'w, Clock>,
    gfx: ResMut<'w, GfxSettings>,
    audio: ResMut<'w, AudioCfg>,
    touches: ResMut<'w, Keybinds>,
    etat: ResMut<'w, EtatReglages>,
    pref: ResMut<'w, PrefInterface>,
    windows: Query<'w, 's, &'static mut Window, With<PrimaryWindow>>,
    next: ResMut<'w, NextState<AppState>>,
    exit: MessageWriter<'w, AppExit>,
}

fn gerer(mut lus: MessageReader<UiEvt>, mut pause: ResMut<Pause>, mut c: Ctx) {
    for e in lus.read() {
        if !pause.open {
            continue;
        }
        match e.act {
            A_REPRENDRE => close_or_open(&mut pause, &mut c.clock),
            A_REGLAGES => {
                pause.reglages = !pause.reglages;
                pause.dirty = true;
                c.etat.capture = None;
            }
            ACT_RETOUR if pause.reglages => {
                pause.reglages = false;
                pause.dirty = true;
            }
            A_MENU => {
                c.clock.paused = false;
                c.next.set(AppState::Menu);
            }
            A_QUITTER => {
                c.exit.write(AppExit::Success);
            }
            a if ecran_de(a) == graphismes::ECRAN_GFX => {
                // Sur une copie : la caméra n'est reconfigurée que si un réglage change vraiment.
                let mut s = c.gfx.clone();
                let effet = graphismes::appliquer(a, e.val, &mut s);
                if s != *c.gfx {
                    s.save();
                    *c.gfx = s;
                }
                match effet {
                    Effet::Redessiner => pause.dirty = true,
                    Effet::Mode(avance) => {
                        c.pref.graphismes_avances = avance;
                        c.pref.enregistrer();
                        c.etat.defilement = 0.0;
                        pause.dirty = true;
                    }
                    Effet::PleinEcran(oui) => {
                        if let Ok(mut w) = c.windows.single_mut() {
                            graphismes::mettre_plein_ecran(&mut w, oui);
                        }
                    }
                    Effet::Rien | Effet::Change => {}
                }
            }
            a => {
                if reglages::appliquer_reglage(
                    a,
                    e.val,
                    &ONGLETS_VOL,
                    &mut c.etat,
                    &mut c.touches,
                    &mut c.audio,
                    &mut c.pref,
                    None,
                ) {
                    pause.dirty = true;
                }
            }
        }
    }
    if c.etat.sale {
        c.etat.sale = false;
        pause.dirty = true;
    }
}

/// Les volumes changés dans le menu s'entendent tout de suite.
fn son(audio: Res<AudioCfg>, mut global: ResMut<GlobalVolume>, mut sinks: Query<&mut AudioSink>) {
    global.volume = audio.volume();
    audio_cfg::apply_to_sinks(*audio, &mut sinks);
}

/// Menu ouvert : instruments à l'écran effacés et interface mise à l'échelle de la fenêtre.
fn habiller(
    mut pause: ResMut<Pause>,
    mut hud: ResMut<HudState>,
    mut scale: ResMut<UiScale>,
    pref: Res<PrefInterface>,
    window: Query<&Window, With<PrimaryWindow>>,
) {
    if hud.masque != pause.open {
        hud.masque = pause.open;
    }
    if pause.open {
        if pause.echelle_vol.is_none() {
            pause.echelle_vol = Some(scale.0);
        }
        if let Ok(w) = window.single() {
            let s = echelle_ecran(w.height()) * pref.facteur();
            if (scale.0 - s).abs() > 1e-3 {
                scale.0 = s;
            }
        }
    } else if let Some(s) = pause.echelle_vol.take() {
        scale.0 = s;
    }
}

/// « 1 h 04 » ou « 12 min ».
fn duree(s: f64) -> String {
    let m = (s / 60.0).max(0.0) as u64;
    if m >= 60 {
        format!("{} h {:02}", m / 60, m % 60)
    } else {
        format!("{m} min")
    }
}

/// Nombre à une décimale, signé, à la française.
fn signe(v: f64) -> String {
    format!("{v:+.1}").replace('.', ",")
}

/// La fiche du vol en cours : deux colonnes de valeurs.
fn fiche(c: &mut Commands, lignes: &[(&str, String)]) -> Entity {
    let f = boite(
        c,
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(12),
            padding: UiRect::all(px(14)),
            border_radius: BorderRadius::all(px(R_CONTROLE)),
            ..default()
        },
    );
    c.entity(f).insert(BackgroundColor(SURFACE));
    for (nom, valeur) in lignes {
        let case = boite(
            c,
            Node {
                width: percent(50),
                flex_direction: FlexDirection::Column,
                ..default()
            },
        );
        let n = texte(c, *nom, 12.0, Graisse::Normal, TEXTE_3);
        let v = texte(c, valeur.clone(), T_SOUS_TITRE, Graisse::Gras, TEXTE);
        avec(c, case, &[n, v]);
        c.entity(f).add_child(case);
    }
    f
}

/// Ce que le menu affiche.
#[derive(SystemParam)]
struct Vue<'w, 's> {
    clock: Res<'w, Clock>,
    stats: Res<'w, crate::bilan::FlightStats>,
    gfx: Res<'w, GfxSettings>,
    touches: Res<'w, Keybinds>,
    etat: Res<'w, EtatReglages>,
    audio: Res<'w, AudioCfg>,
    pref: Res<'w, PrefInterface>,
    hud: Res<'w, HudState>,
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    mut commands: Commands,
    mut pause: ResMut<Pause>,
    old: Query<Entity, With<PauseUi>>,
    icones: Option<Res<Icones>>,
    mut focus: ResMut<Focus>,
    cles: Query<(Entity, &Act, Option<&Cliquable>)>,
    vue: Vue,
) {
    if !pause.dirty {
        return;
    }
    let Some(ic) = icones else {
        return;
    };
    pause.dirty = false;
    focus.memoriser(&cles);
    focus.courant = None;
    for e in &old {
        commands.entity(e).despawn();
    }
    if !pause.open {
        return;
    }
    let c = &mut commands;

    // Colonne de gauche : le vol et les grands choix.
    let colonne = boite(
        c,
        Node {
            width: px(360),
            height: percent(100),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
            padding: UiRect::all(px(32)),
            border: UiRect::right(px(1)),
            ..default()
        },
    );
    c.entity(colonne)
        .insert((BackgroundColor(VERRE), BorderColor::all(BORDURE)));
    let titre = texte(c, "Pause", T_TITRE, Graisse::Gras, TEXTE);
    let sous = texte(c, "Le vol est suspendu", T_PETIT, Graisse::Normal, TEXTE_2);
    let s = vue.clock.cur;
    let lignes = [
        ("Durée du vol", duree(vue.stats.duration_s)),
        (
            "Terrain",
            format!("{:.1} km", s.pos.truncate().length() / 1000.0).replace('.', ","),
        ),
        ("Altitude", format!("{:.0} m", s.pos.z)),
        ("Hauteur sol", format!("{:.0} m", s.agl.max(0.0))),
        ("Vitesse air", format!("{:.0} km/h", s.airspeed * 3.6)),
        ("Vario", format!("{} m/s", signe(s.te_vario))),
    ];
    let carte = fiche(c, &lignes);
    let mut kids = vec![titre, sous, carte];
    let mut reprendre = None;
    for (a, nom, i) in BOUTONS {
        let style = match a {
            A_REPRENDRE => StyleBouton::Primaire,
            A_QUITTER => StyleBouton::Discret,
            _ => StyleBouton::Secondaire,
        };
        let libelle = if a == A_REGLAGES && pause.reglages {
            "Fermer les réglages"
        } else {
            nom
        };
        let b = bouton(c, &ic, style, Some(i), libelle, None, a, 0.0);
        if a == A_REPRENDRE {
            reprendre = Some(b);
        }
        kids.push(b);
    }
    let vide = boite(
        c,
        Node {
            flex_grow: 1.0,
            ..default()
        },
    );
    let aide = texte(
        c,
        "Échap : reprendre ou revenir\nFlèches et Entrée, ou croix et A\nMolette : faire défiler",
        12.0,
        Graisse::Normal,
        TEXTE_3,
    );
    kids.push(vide);
    kids.push(aide);
    avec(c, colonne, &kids);

    let racine = c
        .spawn((
            PauseUi,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(24),
                ..default()
            },
            // Réglages ouverts : on n'assombrit plus l'image, pour voir leur effet tel qu'il sera en vol.
            BackgroundColor(Color::srgba(
                0.01,
                0.02,
                0.04,
                if pause.reglages { 0.0 } else { 0.45 },
            )),
            GlobalZIndex(500),
        ))
        .id();
    c.entity(racine).add_child(colonne);

    if pause.reglages {
        let p = panneau(
            c,
            Node {
                width: px(860),
                height: percent(92),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(24)),
                row_gap: px(14),
                ..default()
            },
        );
        let fenetre = vue.windows.single().ok();
        let sources = reglages::Sources {
            gfx: &vue.gfx,
            plein_ecran: fenetre.is_some_and(graphismes::est_plein_ecran),
            touches: &vue.touches,
            etat: &vue.etat,
            audio: &vue.audio,
            prep: None,
            pref: &vue.pref,
        };
        let [barre, sep, zone] = reglages::onglets_et_contenu(c, &ic, &ONGLETS_VOL, &sources);
        let ips = texte(c, texte_ips(vue.hud.ips()), T_PETIT, Graisse::Gras, TEXTE_2);
        c.entity(ips).insert(TexteIps);
        let effet = texte(
            c,
            "Chaque réglage s'applique tout de suite.",
            T_PETIT,
            Graisse::Normal,
            TEXTE_3,
        );
        let pied = boite(
            c,
            Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            },
        );
        avec(c, pied, &[effet, ips]);
        avec(c, p, &[barre, sep, zone, pied]);
        c.entity(racine).add_child(p);
    }
    // Clavier et manette : « Reprendre » est déjà choisi à l'ouverture.
    focus.courant = reprendre;
}

fn texte_ips(ips: f64) -> String {
    format!(
        "{:.0} images par seconde ({} ms)",
        ips,
        format!("{:.1}", 1000.0 / ips.max(1.0)).replace('.', ",")
    )
}

/// Affiche le compteur demandé et rafraîchit les mesures deux fois par seconde.
#[allow(clippy::too_many_arguments)]
fn compteur(
    mut commands: Commands,
    time: Res<Time>,
    gfx: Res<GfxSettings>,
    pause: Res<Pause>,
    hud: Res<HudState>,
    vol: Query<Entity, With<CompteurVol>>,
    mut textes: Query<&mut Text, With<TexteIps>>,
    mut attente: Local<f32>,
) {
    let voulu = gfx.compteur && !pause.open;
    match (voulu, vol.iter().next()) {
        (true, None) => {
            let t = texte(
                &mut commands,
                texte_ips(hud.ips()),
                13.0,
                Graisse::Gras,
                TEXTE,
            );
            commands.entity(t).insert((
                CompteurVol,
                TexteIps,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(10),
                    bottom: px(6),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        }
        (false, Some(e)) => commands.entity(e).despawn(),
        _ => {}
    }
    *attente -= time.delta_secs();
    if *attente > 0.0 {
        return;
    }
    *attente = 0.5;
    for mut t in &mut textes {
        t.0 = texte_ips(hud.ips());
    }
}

/// Essai automatique : `--retour-menu-apres <s>` revient au menu après ce nombre de secondes de vol.
fn auto_return(
    time: Res<Time>,
    mut clock: ResMut<Clock>,
    mut pause: ResMut<Pause>,
    intro: Option<Res<FlightIntro>>,
    mut next: ResMut<NextState<AppState>>,
) {
    if intro.is_some() {
        return;
    }
    pause.age += time.delta_secs();
    let args: Vec<String> = std::env::args().collect();
    // Essai : `--ouvrir-pause <s>` ouvre le menu de pause après ce nombre de secondes de vol ; `--ouvrir-reglages`
    // le déplie sur les réglages.
    if let Some(i) = args.iter().position(|a| a == "--ouvrir-pause")
        && let Some(s) = args.get(i + 1).and_then(|v| v.parse::<f32>().ok())
        && pause.age > s
        && !pause.auto_opened
    {
        pause.auto_opened = true;
        // La fenêtre sans focus a pu ouvrir le menu avant nous : on ne le referme pas.
        if !pause.open {
            close_or_open(&mut pause, &mut clock);
        }
        pause.reglages = args.iter().any(|a| a == "--ouvrir-reglages");
        pause.dirty = true;
    }
    if let Some(i) = args.iter().position(|a| a == "--retour-menu-apres")
        && let Some(s) = args.get(i + 1).and_then(|v| v.parse::<f32>().ok())
        && pause.age > s
    {
        pause.age = f32::NEG_INFINITY;
        next.set(AppState::Menu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_menu_de_pause_commence_par_reprendre_et_finit_par_quitter() {
        assert_eq!(BOUTONS[0].0, A_REPRENDRE);
        assert_eq!(BOUTONS[BOUTONS.len() - 1].0, A_QUITTER);
        assert!(BOUTONS.iter().any(|b| b.0 == A_MENU));
        assert!(BOUTONS.iter().any(|b| b.0 == A_REGLAGES));
    }

    #[test]
    fn la_pause_automatique_ne_s_ouvre_que_pour_un_vol_en_cours_et_interactif() {
        assert!(should_auto_pause(false, false, false, false));
        assert!(
            !should_auto_pause(true, false, false, false),
            "déjà ouverte"
        );
        assert!(
            !should_auto_pause(false, true, false, false),
            "pendant le chargement"
        );
        assert!(!should_auto_pause(false, false, true, false), "vol terminé");
        assert!(
            !should_auto_pause(false, false, false, true),
            "capture ou banc"
        );
    }

    #[test]
    fn les_textes_ont_leurs_accents_et_leurs_virgules() {
        assert!(BOUTONS.iter().any(|b| b.1 == "Réglages"));
        assert_eq!(duree(59.0), "0 min");
        assert_eq!(duree(3_840.0), "1 h 04");
        assert_eq!(signe(1.25), "+1,2");
        assert_eq!(signe(-0.5), "-0,5");
        assert_eq!(texte_ips(50.0), "50 images par seconde (20,0 ms)");
    }

    #[test]
    fn les_actions_du_menu_ne_croisent_pas_celles_des_reglages() {
        for (a, ..) in BOUTONS {
            assert_eq!(ecran_de(a), ECRAN_PAUSE);
            assert_ne!(ecran_de(a), reglages::ECRAN);
            assert_ne!(ecran_de(a), graphismes::ECRAN_GFX);
        }
    }
}
