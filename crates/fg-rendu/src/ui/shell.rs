//! Coque de la nouvelle interface : état d'application `AppState::Interface`, navigation entre écrans, focus clavier et
//! manette, échelle d'affichage, info-bulle, préparation du vol.
//!
//! Chaque écran est un module (`accueil`, `hangar`, `carte`, `reglages`, `briefing`) qui construit son arbre d'interface
//! (`construire`) et lit les messages `UiEvt` de ses composants. La coque reconstruit l'écran quand sa navigation ou son
//! état change (`Nav::sale`), puis rend le focus au même composant.
//!
//! Lancement : `--interface` ouvre la nouvelle interface ; `--interface-ecran accueil|hangar|carte|reglages|briefing`
//! ouvre directement un écran. L'ancien menu (`menu.rs`) reste la valeur par défaut tant que la bascule n'est pas
//! décidée.

use bevy::{
    input::mouse::AccumulatedMouseMotion, picking::hover::Hovered, prelude::*,
    window::PrimaryWindow,
};

use crate::AppState;
use crate::menu_data::Loadout;

use super::icones::Icones;
use super::theme::*;
use super::widgets::*;

/// Écrans de la nouvelle interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ecran {
    Accueil,
    Hangar,
    Carte,
    Reglages,
    Briefing,
}

impl Ecran {
    pub fn depuis_nom(s: &str) -> Option<Self> {
        match s {
            "accueil" => Some(Ecran::Accueil),
            "hangar" => Some(Ecran::Hangar),
            "carte" => Some(Ecran::Carte),
            "reglages" => Some(Ecran::Reglages),
            "briefing" => Some(Ecran::Briefing),
            _ => None,
        }
    }
}

/// Construit l'identifiant d'une action : le numéro d'écran dans l'octet haut, le numéro d'action dans l'octet bas.
pub const fn act(ecran: u32, n: u32) -> Act {
    Act((ecran << 8) | (n & 0xff))
}

/// Écran auquel appartient une action (1 = accueil, 2 = hangar, 3 = carte, 4 = réglages, 5 = briefing).
pub fn ecran_de(a: Act) -> u32 {
    a.0 >> 8
}

/// Navigation : écran courant et pile des écrans visités.
#[derive(Resource)]
pub struct Nav {
    pub ecran: Ecran,
    pub pile: Vec<Ecran>,
    /// L'écran doit être reconstruit.
    pub sale: bool,
}

impl Nav {
    pub fn aller(&mut self, e: Ecran) {
        if self.ecran != e {
            self.pile.push(self.ecran);
            self.ecran = e;
        }
        self.sale = true;
    }

    /// Revient à l'écran précédent (l'accueil à défaut).
    pub fn retour(&mut self) {
        self.ecran = self.pile.pop().unwrap_or(Ecran::Accueil);
        self.sale = true;
    }

    /// Reconstruit l'écran courant (une valeur a changé).
    pub fn actualiser(&mut self) {
        self.sale = true;
    }
}

/// Focus du clavier et de la manette.
#[derive(Resource, Default)]
pub struct Focus {
    pub courant: Option<Entity>,
    /// Dernier appareil utilisé : vrai au clavier ou à la manette (l'anneau de focus s'affiche), faux à la souris.
    pub clavier: bool,
    /// Composant à refocaliser après une reconstruction : (action, valeur).
    cle: Option<(Act, i32)>,
}

impl Focus {
    /// Retient le composant focalisé avant de redessiner, pour le retrouver ensuite (`restaurer_focus`).
    pub fn memoriser(&mut self, cles: &Query<(Entity, &Act, Option<&Cliquable>)>) {
        self.cle = self
            .courant
            .and_then(|e| cles.get(e).ok())
            .map(|(_, a, c)| (*a, c.map_or(0, |c| c.val as i32)));
    }
}

/// Terrain choisi pour le vol.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainChoisi {
    pub ident: String,
    pub nom: String,
    pub lat: f64,
    pub lon: f64,
}

/// Départ : sur le terrain, ou en vol (altitude au-dessus du sol en mètres, cap en degrés boussole).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Depart {
    Terrain,
    Vol { agl_m: f32, cap_deg: f32 },
}

/// Configuration de l'appareil choisie dans le hangar. Les options qui ne sont pas encore reliées au simulateur (winglets,
/// masse du pilote, centrage, tableau de bord, immatriculation) sont conservées ici : le hangar ne les propose que si
/// l'appareil les possède (voir `options_appareil`), et le lot L3 les branchera au modèle de vol.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigAppareil {
    pub envergure: usize,
    pub winglets: bool,
    pub masse_pilote_kg: f32,
    pub centrage_m: f32,
    pub tableau: usize,
    pub immatriculation: String,
}

impl Default for ConfigAppareil {
    fn default() -> Self {
        Self {
            envergure: 0,
            winglets: false,
            masse_pilote_kg: 80.0,
            centrage_m: 0.0,
            tableau: 0,
            immatriculation: String::new(),
        }
    }
}

/// Préparation du vol, partagée entre les écrans (terrain, appareil, météo, aides).
#[derive(Resource)]
pub struct Preparation {
    pub loadout: Loadout,
    pub terrain: TerrainChoisi,
    pub depart: Depart,
    /// Ballast d'eau choisi (kg).
    pub eau_kg: u32,
    /// Aide au remorquage (`--aide-remorquage`).
    pub aide_remorquage: bool,
    pub config: ConfigAppareil,
    /// Les données de relief locales de Lyon sont présentes (`data/mnt`) : vol sur Corbas sans réseau.
    pub donnees_lyon: bool,
}

impl Default for Preparation {
    fn default() -> Self {
        Self {
            loadout: Loadout::default(),
            depart: Depart::Terrain,
            eau_kg: 0,
            aide_remorquage: false,
            config: ConfigAppareil::default(),
            terrain: TerrainChoisi {
                ident: "LFMX".into(),
                nom: "Château-Arnoux Saint-Auban".into(),
                lat: 44.060001,
                lon: 5.99139,
            },
            donnees_lyon: std::path::Path::new("data/mnt").exists(),
        }
    }
}

impl Preparation {
    /// Essais et captures : `--planeur <code>`, `--livree <code>`, `--interface-vol` (départ en vol).
    pub fn depuis_args() -> Self {
        let a: Vec<String> = std::env::args().collect();
        let valeur = |nom: &str| {
            a.iter()
                .position(|x| x == nom)
                .and_then(|i| a.get(i + 1))
                .cloned()
        };
        let mut p = Self::default();
        if let Some(code) = valeur("--planeur") {
            let k = crate::menu_data::GliderKind::parse(&code);
            p.loadout.glider = crate::menu_data::GliderKind::ALL
                .iter()
                .position(|x| *x == k)
                .unwrap_or(0);
        }
        if let Some(code) = valeur("--livree") {
            let l = crate::menu_data::GliderLivery::parse(&code);
            p.loadout.livery = crate::menu_data::GliderLivery::ALL
                .iter()
                .position(|x| *x == l)
                .unwrap_or(p.loadout.livery);
        }
        if a.iter().any(|x| x == "--interface-vol") {
            p.depart = Depart::Vol {
                agl_m: 900.0,
                cap_deg: 0.0,
            };
        }
        p
    }

    /// Clé du cache du terrain. Un départ placé ailleurs que sur l'aérodrome a sa propre origine, donc son propre
    /// dossier (sinon l'installation refuse le cache pour « origine différente »).
    pub fn cle_terrain(&self) -> String {
        let t = &self.terrain;
        let base = super::monde::base();
        let ailleurs = base.trouver(&t.ident).is_some_and(|i| {
            let a = &base.liste[i];
            super::monde::distance_km(a.lat, a.lon, t.lat, t.lon) > 0.5
        });
        if ailleurs {
            format!("{}@{:.3}_{:.3}", t.ident, t.lat, t.lon)
        } else {
            t.ident.clone()
        }
    }

    /// Arguments du simulateur pour le vol préparé (même chaîne que l'ancien menu : `--zone-ign` hors Corbas).
    pub fn arguments(&self) -> Vec<String> {
        let lyon = self.terrain.ident == "LFHJ" && self.donnees_lyon;
        let mut args = self.loadout.args(lyon);
        // Le ballast vient du hangar (gradins propres à l'appareil), pas des crans génériques du menu.
        retirer_option(&mut args, "--eau");
        if self.eau_kg > 0 {
            args.extend(["--eau".to_string(), self.eau_kg.to_string()]);
        }
        if self.aide_remorquage {
            args.push("--aide-remorquage".to_string());
        }
        if let Depart::Vol { agl_m, cap_deg } = self.depart {
            args = depart_en_vol(args, agl_m, cap_deg);
        }
        if !lyon {
            args.extend([
                "--zone-ign".into(),
                self.cle_terrain(),
                format!("{:.5}", self.terrain.lat),
                format!("{:.5}", self.terrain.lon),
            ]);
        }
        args
    }
}

/// Retire une option à valeur de la liste d'arguments.
pub fn retirer_option(args: &mut Vec<String>, nom: &str) {
    while let Some(i) = args.iter().position(|a| a == nom) {
        args.remove(i);
        if i < args.len() {
            args.remove(i);
        }
    }
}

/// Transforme les arguments d'un vol en départ en vol : plus de remorquage ni de roulage, altitude et cap demandés.
pub fn depart_en_vol(args: Vec<String>, agl_m: f32, cap_deg: f32) -> Vec<String> {
    let mut sortie: Vec<String> = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--remorque" | "--formation" | "--cap" | "--agl" => {
                it.next();
            }
            "--sol" | "--moto" => {}
            _ => sortie.push(a),
        }
    }
    sortie.extend([
        "--agl".to_string(),
        format!("{:.0}", agl_m),
        "--cap".to_string(),
        format!("{:.0}", cap_deg),
    ]);
    sortie
}

/// Demande de lancement : l'écran de chargement prend le relais.
#[derive(Resource, Default)]
pub struct DemandeVol(pub Option<Vec<String>>);

/// Écran à l'ouverture (`--interface-ecran`).
#[derive(Resource, Clone, Copy)]
pub struct EcranInitial(pub Ecran);

/// Racine de l'arbre d'interface de l'écran courant.
#[derive(Component)]
pub struct Racine;

/// Tout ce que la coque crée une fois (caméras, info-bulle) : détruit en quittant l'état.
#[derive(Component)]
pub struct EntiteShell;

/// Ordre d'exécution : les gestionnaires d'écran, puis la reconstruction.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Gestion;

/// L'interface est dessinée pour 1080 px de haut.
fn ajuster_echelle(
    window: Query<&Window, With<PrimaryWindow>>,
    mut scale: ResMut<UiScale>,
    pref: Res<super::reglages::PrefInterface>,
) {
    if let Ok(w) = window.single() {
        let s = echelle_ecran(w.height()) * pref.facteur();
        if (scale.0 - s).abs() > 1e-3 {
            scale.0 = s;
        }
    }
}

/// La nouvelle interface est celle par défaut ; `--ancien-menu` (ou une option propre à l'ancien menu) garde l'ancien.
pub fn voulue() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    choisie(&args)
}

fn choisie(args: &[String]) -> bool {
    let a_l_un = |noms: &[&str]| args.iter().any(|a| noms.contains(&a.as_str()));
    if a_l_un(&["--ancien-menu", "--sans-menu"]) {
        return false;
    }
    a_l_un(&["--interface", "--interface-ecran"])
        || args.is_empty()
        || (a_l_un(&["--menu"])
            && !a_l_un(&["--reglages", "--carte", "--menu-ecran", "--vol-auto"]))
}

fn ecran_demande() -> Ecran {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == "--interface-ecran")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| Ecran::depuis_nom(n))
        .unwrap_or(Ecran::Accueil)
}

pub fn entrer(mut commands: Commands, initial: Res<EcranInitial>) {
    commands.insert_resource(Nav {
        ecran: initial.0,
        pile: if initial.0 == Ecran::Accueil {
            Vec::new()
        } else {
            vec![Ecran::Accueil]
        },
        sale: true,
    });
    commands.insert_resource(Focus::default());
    // Un vol a pu changer les réglages graphiques (menu de pause) : le menu repart du fichier.
    commands.insert_resource(super::reglages::GfxMenu::default());
    commands.insert_resource(ClearColor(Color::srgb(0.02, 0.03, 0.05)));
    commands.spawn((
        Camera2d,
        Camera {
            order: 10,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        IsDefaultUiCamera,
        EntiteShell,
    ));
    // Info-bulle : un seul nœud, déplacé sous le composant survolé.
    let t = commands
        .spawn((
            Text::new(""),
            police(T_PETIT, Graisse::Normal),
            TextColor(TEXTE),
            Pickable::IGNORE,
        ))
        .id();
    commands
        .spawn((
            EntiteShell,
            BulleNoeud,
            Node {
                position_type: PositionType::Absolute,
                padding: UiRect::axes(px(10), px(6)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(VERRE_PROFOND),
            BorderColor::all(BORDURE_FORTE),
            GlobalZIndex(200),
            Pickable::IGNORE,
        ))
        .add_child(t);
}

fn sortir(
    mut commands: Commands,
    tout: Query<Entity, Or<(With<EntiteShell>, With<Racine>)>>,
    mut scale: ResMut<UiScale>,
) {
    for e in &tout {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<Nav>();
    commands.remove_resource::<Focus>();
    scale.0 = 1.0;
}

/// Retour au menu de la fin d'un vol : on repasse par la nouvelle interface si elle a été choisie.
fn rediriger(mut next: ResMut<NextState<AppState>>, voulu: Option<Res<ModeInterface>>) {
    if voulu.is_some() {
        next.set(AppState::Interface);
    }
}

/// Présent quand la nouvelle interface a été choisie au lancement : le retour de vol y revient.
#[derive(Resource)]
pub struct ModeInterface;

/// Lance le vol demandé.
fn lancer(
    mut commands: Commands,
    mut demande: ResMut<DemandeVol>,
    mut next: ResMut<NextState<AppState>>,
) {
    if let Some(args) = demande.0.take() {
        eprintln!("interface : chargement du vol avec {args:?}");
        commands.insert_resource(crate::menu::PendingFlight(crate::cli::parse_args_from(
            args,
        )));
        next.set(AppState::Loading);
    }
}

/// Reconstruit l'écran courant quand `Nav::sale`.
#[allow(clippy::too_many_arguments)]
fn reconstruire(
    mut commands: Commands,
    mut nav: ResMut<Nav>,
    anciennes: Query<Entity, With<Racine>>,
    icones: Option<Res<Icones>>,
    mut focus: ResMut<Focus>,
    cles: Query<(Entity, &Act, Option<&Cliquable>)>,
    mut ecrans: super::Ecrans,
    assets: Res<AssetServer>,
) {
    if !nav.sale {
        return;
    }
    let Some(ic) = icones else {
        return;
    };
    nav.sale = false;
    // Garde la clé du composant focalisé pour la retrouver après reconstruction.
    focus.memoriser(&cles);
    for e in &anciennes {
        commands.entity(e).despawn();
    }
    let racine = match nav.ecran {
        Ecran::Accueil => {
            // Une affiche par session : revenir à l'accueil ne la change pas.
            let g = super::affiche::graine_du_lancement();
            super::accueil::construire(&mut commands, &ic, &assets, g)
        }
        Ecran::Hangar => super::hangar::construire(&mut commands, &ic, &mut ecrans),
        Ecran::Carte => super::carte::construire(&mut commands, &ic, &mut ecrans),
        Ecran::Reglages => super::reglages::construire(&mut commands, &ic, &mut ecrans),
        Ecran::Briefing => super::briefing::construire(&mut commands, &ic, &mut ecrans),
    };
    commands.entity(racine).insert(Racine);
    focus.courant = None;
}

/// Rend le focus au composant qui l'avait avant la reconstruction.
pub(crate) fn restaurer_focus(
    mut focus: ResMut<Focus>,
    q: Query<(Entity, &Act, Option<&Cliquable>), Added<Focusable>>,
) {
    let Some((a, v)) = focus.cle else {
        return;
    };
    if let Some((e, _, _)) = q
        .iter()
        .find(|(_, x, c)| **x == a && c.map_or(0, |c| c.val as i32) == v)
    {
        focus.courant = Some(e);
        focus.cle = None;
    }
}

/// La souris active le focus du composant survolé.
pub(crate) fn suivre_survol(
    mut focus: ResMut<Focus>,
    q: Query<(Entity, &Hovered), (Changed<Hovered>, With<Focusable>)>,
    mouvement: Res<AccumulatedMouseMotion>,
) {
    for (e, h) in &q {
        if h.get() {
            focus.courant = Some(e);
            if mouvement.delta != Vec2::ZERO {
                focus.clavier = false;
            }
        }
    }
}

/// Navigation au clavier et à la manette : flèches ou croix directionnelle, Entrée ou A, Échap ou B.
#[allow(clippy::too_many_arguments)]
pub(crate) fn navigation(
    touches: Res<ButtonInput<KeyCode>>,
    manettes: Query<&Gamepad>,
    mut focus: ResMut<Focus>,
    candidats: Query<(Entity, &UiGlobalTransform, &ComputedNode), With<Focusable>>,
    mut activer: MessageWriter<Activer>,
    mut evts: MessageWriter<UiEvt>,
    mut pistes: Query<&mut Curseur>,
    prises: Query<(&GlissePrise, &Act)>,
    mut repetition: Local<f32>,
    temps: Res<Time>,
    carte: Res<super::carte::EtatCarte>,
    reglages: Res<super::reglages::EtatReglages>,
) {
    // Pendant la saisie d'une recherche ou la réaffectation d'une touche, le clavier appartient à cette saisie.
    if carte.saisie || reglages.capture.is_some() {
        return;
    }
    let appui = |k: KeyCode| touches.just_pressed(k);
    let pad = |b: GamepadButton| manettes.iter().any(|g| g.just_pressed(b));
    *repetition -= temps.delta_secs();
    // Le stick gauche agit comme la croix, avec répétition.
    let mut stick = Vec2::ZERO;
    for g in &manettes {
        let s = g.left_stick();
        if s.length() > 0.6 {
            stick = s;
        }
    }
    let stick_dir = if stick != Vec2::ZERO && *repetition <= 0.0 {
        *repetition = 0.22;
        Some(if stick.x.abs() > stick.y.abs() {
            Vec2::new(stick.x.signum(), 0.0)
        } else {
            Vec2::new(0.0, -stick.y.signum())
        })
    } else {
        None
    };
    let mut dir = None;
    if appui(KeyCode::ArrowLeft) || pad(GamepadButton::DPadLeft) {
        dir = Some(Vec2::NEG_X);
    }
    if appui(KeyCode::ArrowRight) || pad(GamepadButton::DPadRight) {
        dir = Some(Vec2::X);
    }
    if appui(KeyCode::ArrowUp) || pad(GamepadButton::DPadUp) {
        dir = Some(Vec2::NEG_Y);
    }
    if appui(KeyCode::ArrowDown) || pad(GamepadButton::DPadDown) {
        dir = Some(Vec2::Y);
    }
    let dir = dir.or(stick_dir);
    let tab = appui(KeyCode::Tab);
    let valider = appui(KeyCode::Enter) || appui(KeyCode::Space) || pad(GamepadButton::South);
    if appui(KeyCode::Escape) || pad(GamepadButton::East) {
        focus.clavier = true;
        evts.write(UiEvt {
            act: ACT_RETOUR,
            val: 0.0,
        });
        return;
    }
    if dir.is_none() && !tab && !valider {
        return;
    }
    focus.clavier = true;
    let liste: Vec<(Entity, Vec2, Vec2)> = candidats
        .iter()
        .filter(|(_, _, n)| n.size().x > 1.0 && n.size().y > 1.0)
        .map(|(e, t, n)| (e, t.translation, n.size()))
        .collect();
    if liste.is_empty() {
        return;
    }
    let Some(courant) = focus
        .courant
        .filter(|c| liste.iter().any(|(e, _, _)| e == c))
    else {
        // Rien de focalisé : premier composant en haut à gauche.
        let premier = liste
            .iter()
            .min_by(|a, b| {
                (a.1.y * 4.0 + a.1.x)
                    .partial_cmp(&(b.1.y * 4.0 + b.1.x))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|p| p.0);
        focus.courant = premier;
        return;
    };
    if valider {
        activer.write(Activer(courant));
        return;
    }
    // Un curseur focalisé : gauche et droite le règlent.
    if let Some(d) = dir
        && d.x != 0.0
        && let Ok((p, a)) = prises.get(courant)
        && let Ok(mut cur) = pistes.get_mut(p.0)
    {
        if let Some(v) = ajuster(&mut cur, d.x) {
            evts.write(UiEvt { act: *a, val: v });
        }
        return;
    }
    let centre = liste
        .iter()
        .find(|(e, _, _)| *e == courant)
        .map(|p| p.1)
        .unwrap_or_default();
    let d = if tab { Vec2::Y } else { dir.unwrap_or(Vec2::Y) };
    let meilleur = liste
        .iter()
        .filter(|(e, _, _)| *e != courant)
        .filter_map(|(e, c, _)| {
            let v = *c - centre;
            let le_long = v.dot(d);
            let travers = (v - d * le_long).length();
            // Tab : ordre de lecture (ligne puis colonne).
            if tab {
                let lecture = (v.y > 6.0) || (v.y.abs() <= 6.0 && v.x > 0.0);
                return lecture.then_some((*e, v.y.abs() * 8.0 + v.x.abs()));
            }
            (le_long > 4.0).then_some((*e, le_long + travers * 2.5))
        })
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|p| p.0);
    if let Some(e) = meilleur {
        focus.courant = Some(e);
    }
}

/// Retour demandé (Échap, B, bouton Retour) : écran précédent ; depuis l'accueil, rien.
fn retour(mut lus: MessageReader<UiEvt>, mut nav: ResMut<Nav>) {
    for e in lus.read() {
        if e.act == ACT_RETOUR && nav.ecran != Ecran::Accueil {
            nav.retour();
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Info-bulle
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Component)]
struct BulleNoeud;

#[allow(clippy::type_complexity)]
fn bulles(
    temps: Res<Time>,
    survoles: Query<(Entity, &Hovered, &Bulle, &UiGlobalTransform, &ComputedNode)>,
    mut noeud: Query<(&mut Node, &Children), With<BulleNoeud>>,
    mut textes: Query<&mut Text>,
    mut attente: Local<(Option<Entity>, f32)>,
    pref: Res<super::reglages::PrefInterface>,
) {
    let Ok((mut n, enfants)) = noeud.single_mut() else {
        return;
    };
    if !pref.infobulles {
        n.display = Display::None;
        return;
    }
    let actuel = survoles.iter().find(|(_, h, ..)| h.get());
    match actuel {
        Some((e, _, b, t, c)) => {
            if attente.0 != Some(e) {
                *attente = (Some(e), 0.0);
            }
            attente.1 += temps.delta_secs();
            if attente.1 > 0.55 {
                let k = c.inverse_scale_factor();
                n.left = px((t.translation.x - c.size().x * 0.5) * k);
                n.top = px((t.translation.y + c.size().y * 0.5) * k + 8.0);
                n.display = Display::Flex;
                if let Some(&child) = enfants.first()
                    && let Ok(mut tx) = textes.get_mut(child)
                    && tx.0 != b.0
                {
                    tx.0 = b.0.clone();
                }
            }
        }
        None => {
            *attente = (None, 0.0);
            n.display = Display::None;
        }
    }
}

pub fn plugin(app: &mut App) {
    let initial = ecran_demande();
    app.init_resource::<DemandeVol>()
        .insert_resource(Preparation::depuis_args())
        .insert_resource(super::carte::EtatCarte::depuis_args())
        .insert_resource(super::reglages::EtatReglages::depuis_args())
        .init_resource::<super::reglages::GfxMenu>()
        .init_resource::<super::briefing::EtatBriefing>()
        .insert_resource(super::reglages::PrefInterface::charger())
        .insert_resource(EcranInitial(initial))
        .add_systems(Startup, super::icones::creer)
        .add_systems(OnEnter(AppState::Interface), entrer)
        .add_systems(OnExit(AppState::Interface), sortir)
        .add_systems(OnEnter(AppState::Menu), rediriger)
        .add_systems(
            Update,
            (
                (suivre_survol, navigation, retour).chain().before(Gestion),
                lancer.after(Gestion),
                reconstruire.after(Gestion),
                restaurer_focus.after(reconstruire),
                ajuster_echelle,
                bulles,
            )
                .run_if(in_state(AppState::Interface)),
        );
    if voulue() {
        app.insert_resource(ModeInterface);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_nouvelle_interface_est_le_defaut() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(choisie(&args(&[])));
        assert!(choisie(&args(&["--menu"])));
        assert!(!choisie(&args(&["--ancien-menu"])));
        assert!(!choisie(&args(&["--carte"])));
        // Une option de vol lance directement le vol.
        assert!(!choisie(&args(&["--lyon", "data/mnt"])));
    }

    #[test]
    fn les_identifiants_d_action_portent_leur_ecran() {
        let a = act(3, 7);
        assert_eq!(ecran_de(a), 3);
        assert_eq!(a.0 & 0xff, 7);
        assert_ne!(a, ACT_RETOUR);
    }

    #[test]
    fn la_navigation_garde_la_pile_et_revient_a_l_accueil() {
        let mut n = Nav {
            ecran: Ecran::Accueil,
            pile: Vec::new(),
            sale: false,
        };
        n.aller(Ecran::Carte);
        n.aller(Ecran::Hangar);
        assert_eq!(n.ecran, Ecran::Hangar);
        n.retour();
        assert_eq!(n.ecran, Ecran::Carte);
        n.retour();
        assert_eq!(n.ecran, Ecran::Accueil);
        n.retour();
        assert_eq!(n.ecran, Ecran::Accueil);
        assert!(n.sale);
    }

    #[test]
    fn les_noms_d_ecran_de_la_ligne_de_commande_sont_reconnus() {
        assert_eq!(Ecran::depuis_nom("hangar"), Some(Ecran::Hangar));
        assert_eq!(Ecran::depuis_nom("inconnu"), None);
    }

    #[test]
    fn le_depart_en_vol_remplace_le_remorquage() {
        let a = depart_en_vol(
            ["--remorque", "dr400", "--sol", "--cap", "0", "--mois", "7"]
                .map(String::from)
                .to_vec(),
            1200.0,
            90.0,
        );
        assert!(!a.contains(&"--remorque".to_string()) && !a.contains(&"--sol".to_string()));
        let i = a.iter().position(|x| x == "--agl").unwrap();
        assert_eq!(a[i + 1], "1200");
        let c = a.iter().position(|x| x == "--cap").unwrap();
        assert_eq!(a[c + 1], "90");
        assert!(a.contains(&"--mois".to_string()));
    }

    #[test]
    fn un_vol_hors_corbas_demande_la_zone_ign() {
        let p = Preparation {
            donnees_lyon: false,
            ..Default::default()
        };
        let a = p.arguments();
        let i = a.iter().position(|x| x == "--zone-ign").expect("zone");
        assert_eq!(a[i + 1], "LFMX");
        assert!(!a.contains(&"--lyon".to_string()));
    }
}
