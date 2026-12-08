//! Client Bevy : affiche le monde calculé par le cœur (`fg-sim`) et lui transmet les commandes du pilote.
//!
//! Règle d'architecture (ADR 0002, 0004) : le rendu lit des instantanés et interpole entre deux d'entre eux ; il ne
//! modifie jamais la physique. Le cœur avance à pas fixe, quel que soit le nombre d'images par seconde.

// Les systèmes Bevy prennent beaucoup de paramètres (requêtes, ressources) et ont des types de requêtes composés :
// ces deux lints, systématiques avec Bevy, sont écartés pour tout le client.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod ac3d;
mod airfield_view;
mod arbres_modeles;
mod atmo_view;
mod audio_cfg;
mod bati_view;
mod bench;
mod bilan;
mod casters;
mod chargement;
mod cloud_vol;
mod cockpit_dials;
mod cockpit_view;
mod crew_view;
mod data_out;
mod eau_surface;
mod eau_view;
mod env_lighting;
mod fai_task;
mod gfx;
mod glb_aircraft;
mod globe_3d;
mod ground_detail;
mod hangar_3d;
mod head_track;
mod herbe_view;
mod hud;
mod ign_stream;
mod keybinds;
mod lan_play;
mod live_weather;
mod lx9000;
mod manette;
mod menu;
mod menu_data;
mod menu_map;
mod models;
mod ortho;
mod pause;
mod power_view;
mod prof;
mod radio_audio;
mod salon;
mod scene;
mod session;
mod sky;
mod sky_dome;
mod terrain;
mod toits_tuiles;
mod tow_feel;
mod tow_view;
mod trees_view;
mod ui;
mod ui_glass;
mod vario_audio;
mod views;
mod vortex_view;
mod window_cfg;

use std::sync::Arc;

use bevy::{prelude::*, window::PresentMode};
use fg_sim::{
    Controls, Scenario, Sim, Snapshot,
    fg_base::{DT, DVec3},
};

use terrain::Terrain;

/// Origine de rendu (m, plan x/y du cœur). Les coordonnées envoyées au GPU sont relatives à elle (`f32`).
#[derive(Resource, Default)]
pub struct RenderOrigin(pub DVec3);

/// Position de la caméra dans le repère du cœur (pour choisir les niveaux de détail du terrain).
#[derive(Resource, Default)]
pub struct CameraSim {
    pub pos: DVec3,
}

/// Repère du cœur (x est, y nord, z haut) vers le repère de rendu (x est, y haut, z sud), relatif à l'origine.
pub fn to_render(p: DVec3, origin: DVec3) -> Vec3 {
    Vec3::new(
        (p.x - origin.x) as f32,
        p.z as f32,
        -(p.y - origin.y) as f32,
    )
}

/// Horloge de simulation : accumulateur de temps réel, deux instantanés pour interpoler.
#[derive(Resource)]
pub struct Clock {
    pub sim: Sim,
    pub scenario: Scenario,
    acc: f64,
    pub prev: Snapshot,
    pub cur: Snapshot,
    pub speed: f64,
    pub paused: bool,
    /// Nombre de fois où le retard a dû être abandonné (jamais de grand pas de rattrapage, ADR 0004).
    pub dropped: u64,
}

impl Clock {
    pub fn new(sc: Scenario) -> Self {
        Self::from_sim(sc, Sim::new(sc))
    }

    pub fn from_sim(sc: Scenario, sim: Sim) -> Self {
        let s = sim.snapshot();
        Self {
            sim,
            scenario: sc,
            acc: 0.0,
            prev: s,
            cur: s,
            speed: 1.0,
            paused: false,
            dropped: 0,
        }
    }
    /// Part de pas déjà écoulée, entre 0 et 1, pour l'interpolation.
    pub fn alpha(&self) -> f64 {
        (self.acc / DT).clamp(0.0, 1.0)
    }
}

/// Manche et palonnier lissés (le lissage est du côté du client, pas du cœur).
#[derive(Resource, Default)]
pub struct Stick {
    pub roll: f64,
    pub pitch: f64,
    pub brake: f64,
    pub rudder: f64,
    /// Poignée de largage du câble de remorquage.
    pub release: f64,
    /// Cycle d'attelage au sol (NG-08) : confirmer l'attache / prêt départ et interrompre.
    pub tow_ready: f64,
    pub tow_abort: f64,
    /// Interrupteur du mât (0 rentré, 1 sorti), contact moteur (0 arrêt, 1 marche) et gaz (0 à 1) du moto-planeur.
    pub mast: f64,
    pub ignition: f64,
    pub throttle: f64,
    /// Volets (−1 vitesse … +1 atterrissage), train rentré (0 sorti, 1 rentré), vidange du ballast (0 fermé, 1 ouvert).
    pub flap: f64,
    pub gear_up: f64,
    pub dump: f64,
    /// Réduction des gaz du remorqueur quand le joueur le pilote (0 = pleine puissance, comme l'IA, 1 = ralenti).
    pub tug_throttle_cut: f64,
    /// Verrouillage temporaire d'aérofreins et minuteurs d'impulsion issus des clics cockpit (NG-12).
    pub click_brake_target: Option<f64>,
    pub click_release_timer: f32,
    pub click_tow_ready_timer: f32,
}

/// Pilote automatique d'inclinaison (captures et banc) : commande de roulis qui tient l'inclinaison visée (rad).
pub fn bank_hold(current_bank: f64, target_bank: f64) -> f64 {
    (2.5 * (target_bank - current_bank)).clamp(-1.0, 1.0)
}

/// Réglages passés en ligne de commande.
#[derive(Resource, Clone, Debug)]
pub struct Args {
    pub capture: Option<String>,
    /// `--capture-delai s` : secondes de temps réel à attendre APRÈS que le terrain est prêt avant de photographier (les nuages
    /// apparaissent en fondu au bout de quelques dizaines de secondes).
    pub capture_delay: f64,
    pub warp: f64,
    pub view: Option<String>,
    pub bank: f64,
    pub agl: Option<f64>,
    /// Durée du banc de performances en secondes (`--bench`).
    pub bench: Option<f64>,
    /// Fichier JSON de sortie du banc (`--bench-out`), nom de scénario (`--bench-nom`), marquage chaud (`--bench-chaud`).
    pub bench_out: Option<String>,
    pub bench_name: Option<String>,
    pub bench_warm: bool,
    /// Graine déterministe forcée (`--graine <n>`).
    pub seed: Option<u64>,
    /// Résolution de la fenêtre (`--res 1920x1080`).
    pub res: (u32, u32),
    /// `--ancien` : point-masse provisoire au lieu du corps rigide 6 ddl.
    pub legacy: bool,
    /// `--aide` : niveau Découverte (protection de décrochage, palonnier automatique…).
    pub assist: bool,
    /// `--moto` : moto-planeur avec groupe motopropulseur rétractable (mât, moteur).
    pub powered: bool,
    /// --remorque [commodore180|commodore150|dr400|pawnee|supercub|wilga|husky|do27] : départ en remorquage derrière ce remorqueur.
    pub tow: Option<fg_sim::fg_vol::tug::TugKind>,
    /// `--sol` : le remorquage commence au sol (roulage de décollage) au lieu d'en l'air.
    pub ground: bool,
    /// `--cycle-sol` : cycle d'attelage complet au sol (parking, mise en place, câble libre, vérification crochet, reprise du mou, départ).
    pub ground_cycle: bool,
    /// `--remorqueur-6ddl` : active la dynamique rigide 6 DDL complète du remorqueur (NG-14).
    pub tug_6dof: bool,
    /// `--lyon [dossier]` : relief réel de la région Lyon-Pilat (RGE ALTI de l'IGN) au lieu du terrain d'essai.
    pub lyon: Option<String>,
    /// --pos x y : départ à cette position (m, repère local : x est, y nord ; (0, 0) = l'aérodrome).
    pub pos: Option<(f64, f64)>,
    /// `--mois M`, `--heure H` (heure légale), `--journee mediocre|moyenne|bonne|excellente` : conditions tirées du climat
    /// ERA5 de Lyon (`--climat fichier`, par défaut `data/climat/era5-lyon.csv`). Une seule de ces options suffit.
    pub month: Option<u32>,
    pub hour: Option<f64>,
    pub day_class: Option<String>,
    pub climate: Option<String>,
    /// `--eau kg` : ballast d'eau au départ (0 à 140 kg pour l'ASH 31 Mi).
    pub water: Option<f64>,
    /// `--cap deg` : cap de départ et de la piste en degrés boussole (0 = nord, 90 = est). Corbas : pistes 18/36.
    pub heading_deg: Option<f64>,
    /// `--sans-arbres` : ne charge pas les arbres 3D ; `--rayon-arbres` : rayon d'affichage (m).
    pub no_trees: bool,
    /// `--rayon-detail-arbres m` : rayon du palier de détail proche des arbres (0 = jamais détaillés).
    pub tree_detail_radius: Option<f64>,
    /// `--sans-eau` : pas de surfaces d'eau ; `--rayon-eau m` : rayon d'affichage.
    pub no_water: bool,
    /// `--eau-simple` : ancien aspect de l'eau (éclairage standard, sans vagues ni reflet du ciel).
    pub water_simple: bool,
    /// `--cam-fixe x y agl az el` : caméra immobile au point (x, y) du repère local, `agl` m au-dessus du sol, regard `az`
    /// degrés (sens horaire depuis le nord) et `el` degrés au-dessus de l'horizon (captures rapprochées).
    pub fixed_cam: Option<[f64; 5]>,
    /// `--sans-tuiles` : toits en pente sans motif de tuiles.
    pub no_tiles: bool,
    /// `--sans-textures-libres` : pas de détail d'enduit sur les murs ni d'ardoise sur les toits (textures CC0 d'ambientCG).
    pub no_free_textures: bool,
    /// `--sans-relief-fin` : ne pas poser le relief RGE ALTI à 5 m (`data/mnt-5m`) sur la BD ALTI à 25 m.
    pub no_fine_relief: bool,
    /// `--sans-berges` : pas de bandes de berge le long des rivières.
    pub no_banks: bool,
    /// `--berges-etangs` : ajoute une berge brune autour des plans d'eau (désactivée par défaut : la photo montre déjà leur rive).
    pub pond_banks: bool,
    /// `--maille n` : mailles par côté des morceaux de terrain de 2 km au plus près (64 par défaut, 16 à 256).
    pub grid: Option<usize>,
    /// `--reflet-eau x` (force du ciel réfléchi) et `--vagues-eau x` (pente des vagues) ; 0 pour les couper.
    pub water_reflection: Option<f32>,
    pub water_waves: Option<f32>,
    /// `--relief x` : force de l'ombrage de relief du sol (0 = coupé).
    pub relief: Option<f32>,
    /// `--herbe m` : rayon de l'herbe proche (0 la coupe) ; `--densite-herbe n` : brins par m².
    pub grass_radius: Option<f64>,
    pub grass_density: Option<f64>,
    /// `--vent-herbe m` : amplitude du vent à la pointe des brins (0 = herbe immobile).
    pub grass_wind: Option<f32>,
    pub water_radius: Option<f64>,
    /// `--sans-hud` : texte du HUD masqué dès le départ (captures de scènes cinématiques).
    pub no_hud: bool,
    /// `--toits-plats` : pas de toits en pente (toits plats partout).
    pub flat_roofs: bool,
    /// `--rayon-detail-bati m` : rayon du palier de détail proche des maisons (0 = jamais détaillées).
    pub bati_detail_radius: Option<f64>,
    /// `--sans-facades` : murs unis, sans fenêtres.
    pub no_facades: bool,
    /// `--suivi-tete [port]` : écoute d'un suivi de tête OpenTrack (UDP, 4242 par défaut) ; `Some(None)` = port par défaut.
    pub head_track: Option<Option<u16>>,
    /// `--nmea [ip:port]` : phrases NMEA en UDP vers XCSoar (127.0.0.1:4353 par défaut) ; `--igc [dossier]` : trace IGC de simulation.
    pub nmea: Option<Option<String>>,
    pub igc: Option<Option<String>>,
    /// `--plein-ecran` / `--fenetre` : force le plein écran sans bordure ou la fenêtre (sinon `config/fenetre.txt`).
    pub fullscreen: Option<bool>,
    /// `--sans-bordure` : fenêtre sans barre de titre ; `--position X Y` : place la fenêtre (bureau étendu, projecteurs).
    pub borderless: bool,
    pub win_pos: Option<(i32, i32)>,
    /// `--regard <lacet> <tangage>` : regard de départ en vue cockpit (degrés ; clic droit + souris pour bouger).
    pub look: Option<(f32, f32)>,
    /// `--vues [fichier]` : plusieurs vues (vidéoprojecteurs), par défaut `config/vues.txt`.
    pub views: Option<String>,
    /// `--ascendances` : démarre avec l'affichage des ascendances (touche O).
    pub show_thermals: bool,
    /// `--aa <mode>` (aucun, fxaa, smaa-moyen, smaa-haut, msaa4, taa) et `--qualite <leger|moyen|eleve|ultra>` : réglages
    /// graphiques (ils priment sur `config/graphismes.txt`).
    pub aa: Option<String>,
    pub quality: Option<String>,
    /// `--sans-micro` : pas de détail fin du sol par shader.
    pub no_micro: bool,
    /// `--micro <force>` : force du détail fin du sol (1 par défaut ; plus pour l'exagérer et le voir).
    pub micro: Option<f32>,
    /// `--sans-ombres` : pas d'ombres cuites dans la texture du sol.
    pub no_shadows: bool,
    /// `--heberger [port]` : héberge une partie LAN (l'hôte pilote le planeur) ; `--rejoindre ip:port` : rejoint une
    /// partie (rôle de `--role remorqueur|planeur|observateur`, remorqueur par défaut).
    pub lan_host: Option<u16>,
    pub lan_join: Option<String>,
    /// `--parties` : liste les parties LAN trouvées (1,5 s) puis quitte ; `--rejoindre auto` rejoint la première.
    pub list_games: bool,
    pub lan_role: Option<String>,
    /// `--formation <nom>` : scénario de formation au remorquage (implique `--remorqueur-pilote`).
    pub training: Option<String>,
    /// `--sans-detail` : ignore la couche de photos détaillées (`data/ortho-detail`).
    pub no_detail: bool,
    pub tree_radius: Option<f64>,
    /// `--zone-ign <ident> <lat> <lon>` : télécharge/met en cache BD ALTI + BD ORTHO pour n'importe quel aérodrome.
    pub stream_site: Option<(String, f64, f64)>,
    /// `--circuit <libre|ar40|tri60|tri100>` : circuit FAI chronométré.
    pub circuit: Option<String>,
    /// `--planeur <ask21|dg101g|asw20|ash31>` : modèle de planeur.
    pub glider: Option<String>,
    /// `--livree <rouge|bleu|orange|carbone>` : livrée du planeur.
    pub livery: Option<String>,
    /// `--meteo-live` : charge la météo réelle en ligne (Open-Meteo) sur la zone.
    pub live_weather: bool,
    /// `--sans-bati` : ne charge pas les bâtiments 3D.
    pub no_buildings: bool,
    /// `--rayon-bati m` : rayon d'affichage des bâtiments (3 000 m par défaut).
    pub bati_radius: Option<f64>,
    /// `--sans-bc` : textures de sol en RGBA8 non compressé (par défaut BC1).
    pub no_bc: bool,
    /// `--nuages-vol` : nuages volumétriques (lancer de rayons) au lieu des amas de sphères.
    pub vol_clouds: bool,
    /// `--sans-canopee` : arbres de hauteur d'essai même si la canopée mesurée (`data/mnh-5m`) est présente.
    pub no_canopy: bool,
    /// `--nuages-boules` : nuages simples (boules) même si le réglage graphique demande les nuages volumétriques.
    pub no_vol_clouds: bool,
    /// `--nuages-simple` : nuages volumétriques en disques lisses (ancien rendu, pour comparer).
    pub vol_clouds_plain: bool,
    /// `--sans-bourgeons` : cumulus à ellipsoïde lisse (style 1) au lieu des bourgeons (style 2, par défaut).
    pub no_buds: bool,
    /// `--sans-diffusion` : éclairage des cumulus à diffusion simple (sans diffusion multiple approchée).
    pub no_multi_scatter: bool,
    /// `--sans-phase` : pas de renforcement vers l'avant (liseré argenté) des cumulus face au soleil.
    pub no_phase: bool,
    /// `--profil` : avec `--bench`, affiche en fin de mesure le temps CPU par système et le temps GPU par passe.
    pub profile: bool,
    /// `--attendre-terrain` : avec `--bench`, la mesure ne commence qu'une fois le terrain complètement fabriqué (sinon la scène
    /// mesurée dépend de la vitesse de fabrication : un profil plus rapide dessine plus de terrain et paraît plus lent).
    pub wait_terrain: bool,
    /// `--sol-pbr` : éclairage PBR par pixel sur le terrain (par défaut : éclairage cuit dans les sommets, sans coût par pixel).
    pub pbr_ground: bool,
    /// `--prepass` : active la passe de profondeur préalable (mesurée : plus lente sur l'iGPU visé tant que le terrain a
    /// autant de triangles).
    pub prepass: bool,
    /// `--vario generique|xcsoar|aucun` : profil sonore du variomètre (`aucun` = variomètre pneumatique sans son).
    pub vario: Option<String>,
    /// `--assistance-remorquage` / `--expert` / `--salon` / `--salon-duree <s>` / `--lecon <nom>` (NG-19/20/21).
    pub tug_pilot: bool,
    pub expert: bool,
    pub salon: bool,
    pub salon_duration_s: Option<f64>,
    pub tow_assist: bool,
    pub lesson: Option<String>,
    /// `--adaptatif [fps]` : ajustement dynamique des rayons arbres/bâti et ombres avec hystérésis (NG-28).
    pub adaptive_fps: Option<f32>,
}

fn parse_args() -> Args {
    parse_args_from(std::env::args().skip(1).collect())
}

/// Lit les options (comme `parse_args`) dans une liste donnée : le menu s'en sert pour le vol qu'il prépare.
pub fn parse_args_from(argv: Vec<String>) -> Args {
    let mut a = Args {
        capture: None,
        capture_delay: 0.0,
        warp: 0.0,
        view: None,
        bank: 0.0,
        agl: None,
        bench: None,
        bench_out: None,
        bench_name: None,
        bench_warm: false,
        seed: None,
        res: (1280, 720),
        legacy: false,
        assist: false,
        powered: false,
        tow: None,
        ground: false,
        ground_cycle: false,
        tug_6dof: false,
        lyon: None,
        pos: None,
        month: None,
        hour: None,
        day_class: None,
        climate: None,
        water: None,
        heading_deg: None,
        no_buildings: false,
        bati_radius: None,
        no_bc: false,
        vol_clouds: false,
        vol_clouds_plain: false,
        no_vol_clouds: false,
        no_canopy: false,
        no_buds: false,
        no_multi_scatter: false,
        no_phase: false,
        profile: false,
        wait_terrain: false,
        pbr_ground: false,
        prepass: false,
        vario: None,
        tug_pilot: false,
        expert: false,
        salon: false,
        salon_duration_s: None,
        tow_assist: false,
        lesson: None,
        adaptive_fps: None,
        no_trees: false,
        tree_detail_radius: None,
        no_water: false,
        water_simple: false,
        fixed_cam: None,
        no_tiles: false,
        no_free_textures: false,
        no_fine_relief: false,
        no_banks: false,
        pond_banks: false,
        grid: None,
        water_reflection: None,
        water_waves: None,
        relief: None,
        grass_radius: None,
        grass_density: None,
        grass_wind: None,
        water_radius: None,
        no_hud: false,
        flat_roofs: false,
        bati_detail_radius: None,
        no_facades: false,
        head_track: None,
        nmea: None,
        igc: None,
        fullscreen: None,
        borderless: false,
        win_pos: None,
        look: None,
        views: None,
        show_thermals: false,
        aa: None,
        quality: None,
        no_micro: false,
        micro: None,
        no_shadows: false,
        lan_host: None,
        lan_join: None,
        list_games: false,
        lan_role: None,
        training: None,
        no_detail: false,
        tree_radius: None,
        stream_site: None,
        circuit: None,
        glider: None,
        livery: None,
        live_weather: false,
    };
    let mut it = argv.into_iter().peekable();
    while let Some(k) = it.next() {
        match k.as_str() {
            "--capture" => a.capture = it.next(),
            "--capture-delai" => {
                a.capture_delay = it
                    .next()
                    .and_then(|v| v.parse::<f64>().ok())
                    .filter(|v| v.is_finite())
                    .map_or(0.0, |v| v.clamp(0.0, 600.0));
            }
            "--warp" => a.warp = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--view" => a.view = it.next(),
            "--bank" => a.bank = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--agl" => a.agl = it.next().and_then(|v| v.parse().ok()),
            "--bench" => a.bench = it.next().and_then(|v| v.parse().ok()),
            "--bench-out" => a.bench_out = it.next(),
            "--bench-nom" => a.bench_name = it.next(),
            "--bench-chaud" => a.bench_warm = true,
            "--graine" => a.seed = it.next().and_then(|v| v.parse().ok()),
            "--ancien" => a.legacy = true,
            "--aide" => a.assist = true,
            "--moto" => a.powered = true,
            "--sol" => a.ground = true,
            "--mois" => a.month = it.next().and_then(|v| v.parse().ok()),
            "--heure" => a.hour = it.next().and_then(|v| v.parse().ok()),
            "--journee" => a.day_class = it.next(),
            "--climat" => a.climate = it.next(),
            "--eau" => a.water = it.next().and_then(|v| v.parse().ok()),
            "--cap" => a.heading_deg = it.next().and_then(|v| v.parse().ok()),
            "--sans-bati" => a.no_buildings = true,
            "--sans-arbres" => a.no_trees = true,
            "--rayon-detail-arbres" => {
                a.tree_detail_radius = it.next().and_then(|v| v.parse().ok())
            }
            "--sans-eau" => a.no_water = true,
            "--eau-simple" => a.water_simple = true,
            "--cam-fixe" => {
                let v: Vec<f64> = (0..5)
                    .map_while(|_| it.next().and_then(|s| s.parse().ok()))
                    .collect();
                if let Ok(five) = <[f64; 5]>::try_from(v)
                    && five.iter().all(|x| x.is_finite())
                {
                    a.fixed_cam = Some(five);
                } else {
                    eprintln!("--cam-fixe attend cinq nombres : x y agl az el");
                }
            }
            "--sans-tuiles" => a.no_tiles = true,
            "--sans-textures-libres" => a.no_free_textures = true,
            "--sans-relief-fin" => a.no_fine_relief = true,
            "--sans-berges" => a.no_banks = true,
            "--berges-etangs" => a.pond_banks = true,
            "--maille" => a.grid = it.next().and_then(|v| v.parse().ok()),
            "--reflet-eau" => a.water_reflection = it.next().and_then(|v| v.parse().ok()),
            "--vagues-eau" => a.water_waves = it.next().and_then(|v| v.parse().ok()),
            "--relief" => a.relief = it.next().and_then(|v| v.parse().ok()),
            "--herbe" => a.grass_radius = it.next().and_then(|v| v.parse().ok()),
            "--densite-herbe" => a.grass_density = it.next().and_then(|v| v.parse().ok()),
            "--vent-herbe" => a.grass_wind = it.next().and_then(|v| v.parse().ok()),
            "--rayon-eau" => a.water_radius = it.next().and_then(|v| v.parse().ok()),
            "--sans-hud" => a.no_hud = true,
            "--toits-plats" => a.flat_roofs = true,
            "--rayon-detail-bati" => a.bati_detail_radius = it.next().and_then(|v| v.parse().ok()),
            "--sans-facades" => a.no_facades = true,
            "--plein-ecran" => a.fullscreen = Some(true),
            "--fenetre" => a.fullscreen = Some(false),
            "--sans-bordure" => a.borderless = true,
            "--position" => {
                let x = it.next().and_then(|v| v.parse().ok());
                let y = it.next().and_then(|v| v.parse().ok());
                if let (Some(x), Some(y)) = (x, y) {
                    a.win_pos = Some((x, y));
                }
            }
            "--nmea" => a.nmea = Some(it.next_if(|v| !v.starts_with("--"))),
            "--igc" => a.igc = Some(it.next_if(|v| !v.starts_with("--"))),
            "--suivi-tete" => {
                a.head_track = Some(
                    it.next_if(|v| v.parse::<u16>().is_ok())
                        .and_then(|v| v.parse().ok()),
                );
            }
            "--regard" => {
                let y = it.next().and_then(|v| v.parse().ok());
                let p = it.next().and_then(|v| v.parse().ok());
                if let (Some(y), Some(p)) = (y, p) {
                    a.look = Some((y, p));
                }
            }
            "--vues" => {
                a.views = Some(
                    it.next_if(|v| !v.starts_with("--"))
                        .unwrap_or_else(|| "config/vues.txt".into()),
                )
            }
            "--ascendances" => a.show_thermals = true,
            "--aa" => a.aa = it.next(),
            "--qualite" => a.quality = it.next(),
            "--sans-micro" => a.no_micro = true,
            "--micro" => a.micro = it.next().and_then(|v| v.parse().ok()),
            "--sans-ombres" => a.no_shadows = true,
            "--zone-ign" => {
                if let (Some(id), Some(lat), Some(lon)) = (
                    it.next(),
                    it.next().and_then(|v| v.parse::<f64>().ok()),
                    it.next().and_then(|v| v.parse::<f64>().ok()),
                ) {
                    a.stream_site = Some((id, lat, lon));
                }
            }
            "--circuit" => a.circuit = it.next(),
            "--planeur" => a.glider = it.next(),
            "--livree" => a.livery = it.next(),
            "--meteo-live" => a.live_weather = true,
            "--heberger" => {
                a.lan_host = Some(
                    it.next_if(|v| v.parse::<u16>().is_ok())
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(lan_play::DEFAULT_PORT),
                )
            }
            "--rejoindre" => a.lan_join = it.next(),
            "--parties" => a.list_games = true,
            "--role" => a.lan_role = it.next(),
            "--formation" => {
                a.training = it.next();
                a.tug_pilot = true;
            }
            "--sans-detail" => a.no_detail = true,
            "--rayon-arbres" => a.tree_radius = it.next().and_then(|v| v.parse().ok()),
            "--sans-bc" => a.no_bc = true,
            "--nuages-vol" => a.vol_clouds = true,
            "--nuages-simple" => a.vol_clouds_plain = true,
            "--nuages-boules" => a.no_vol_clouds = true,
            "--sans-canopee" => a.no_canopy = true,
            "--sans-bourgeons" => a.no_buds = true,
            "--sans-diffusion" => a.no_multi_scatter = true,
            "--sans-phase" => a.no_phase = true,
            "--profil" => a.profile = true,
            "--attendre-terrain" => a.wait_terrain = true,
            "--sol-pbr" => a.pbr_ground = true,
            "--prepass" => a.prepass = true,
            "--vario" => a.vario = it.next(),
            "--remorqueur-pilote" => {
                a.tug_pilot = true;
                if a.tow.is_none() {
                    a.tow = Some(fg_sim::fg_vol::tug::TugKind::Commodore180);
                }
            }
            "--remorqueur-6ddl" => a.tug_6dof = true,
            "--expert" => a.expert = true,
            "--salon" => a.salon = true,
            "--salon-duree" => {
                a.salon = true;
                a.salon_duration_s = it.next().and_then(|v| v.parse().ok());
            }
            "--aide-remorquage" => a.tow_assist = true,
            "--lecon" => a.lesson = it.next(),
            "--adaptatif" => {
                let fps = it
                    .next_if(|v| v.parse::<f32>().is_ok())
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(60.0);
                a.adaptive_fps = Some(fps);
            }
            "--rayon-bati" => a.bati_radius = it.next().and_then(|v| v.parse().ok()),
            "--pos" => {
                let x = it.next().and_then(|v| v.parse().ok());
                let y = it.next().and_then(|v| v.parse().ok());
                if let (Some(x), Some(y)) = (x, y) {
                    a.pos = Some((x, y));
                }
            }
            "--lyon" => {
                a.lyon = Some(
                    it.next_if(|v| !v.starts_with("--"))
                        .unwrap_or_else(|| "data/mnt".into()),
                )
            }
            // Le nom du remorqueur est facultatif : sans lui, le Commodore 180.
            "--remorque" => {
                use fg_sim::fg_vol::tug::TugKind;
                let kind = match it.next_if(|v| !v.starts_with("--")).as_deref() {
                    Some("commodore150") => TugKind::Commodore150,
                    Some("dr400") => TugKind::Dr400_180R,
                    Some("pawnee") => TugKind::Pawnee235,
                    Some("supercub") => TugKind::SuperCub150,
                    Some("wilga") => TugKind::Wilga35A,
                    Some("husky") => TugKind::Husky180,
                    Some("do27") => TugKind::Do27A,
                    Some("wt9") | Some("wt9dynamic") => TugKind::Wt9Dynamic,
                    _ => TugKind::Commodore180,
                };
                a.tow = Some(kind);
            }
            "--cycle-sol" => {
                a.ground = true;
                a.ground_cycle = true;
                if a.tow.is_none() {
                    a.tow = Some(fg_sim::fg_vol::tug::TugKind::Commodore180);
                }
            }
            "--res" => {
                if let Some((w, h)) = it.next().as_deref().and_then(|v| v.split_once('x'))
                    && let (Ok(w), Ok(h)) = (w.parse(), h.parse())
                {
                    a.res = (w, h);
                }
            }
            _ => {}
        }
    }
    // Client LAN : par défaut la vue du rôle joué (poste du remorqueur pour le remorqueur).
    if a.lan_join.is_some() && a.view.is_none() {
        let tug = a
            .lan_role
            .as_deref()
            .and_then(lan_play::parse_role)
            .is_none_or(|r| r == fg_net::Role::Tug);
        a.view = Some(if tug { "tug" } else { "chase" }.into());
    }
    a
}

/// Pose le relief RGE ALTI à 5 m (`data/mnt-5m`, `tools/telecharger-mnt.ps1 -Couche …HIGHRES -Maille 5`) sur le relief de base,
/// avec un fondu de 600 m au bord de l'emprise. Sans le dossier, avec `--sans-relief-fin` ou si l'origine diffère : base seule.
fn fine_relief_over(
    args: &Args,
    coarse: Arc<dyn fg_sim::fg_base::Ground>,
    origin: (f64, f64),
) -> Arc<dyn fg_sim::fg_base::Ground> {
    const FADE_M: f64 = 600.0;
    if args.no_fine_relief {
        return coarse;
    }
    let dir = args
        .lyon
        .as_deref()
        .map(|d| std::path::Path::new(d).with_file_name("mnt-5m"))
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| std::path::PathBuf::from("data/mnt-5m"));
    if !dir.is_dir() {
        return coarse;
    }
    // À la demande : seules les tuiles survolées sont lues (132 Ko chacune), le cache en garde 512 au plus (≈ 68 Mo).
    match fg_sim::fg_zone::real::load_mosaic_lazy(&dir, coarse.clone(), 512) {
        Ok((fine, info)) if info.origin_l93 == origin => {
            eprintln!(
                "relief fin à la demande : {} tuiles de {} m (RGE ALTI), emprise {:.0} à {:.0} / {:.0} à {:.0} m, fondu de {FADE_M} m — source : IGN",
                info.tiles, info.cell, info.bounds.0, info.bounds.2, info.bounds.1, info.bounds.3
            );
            Arc::new(fg_sim::fg_zone::tile::Blend::new(
                Arc::new(fine),
                coarse,
                info.bounds,
                FADE_M,
            ))
        }
        Ok((_, info)) => {
            eprintln!(
                "relief fin ignoré : origine Lambert-93 {:?} différente de {origin:?}",
                info.origin_l93
            );
            coarse
        }
        Err(e) => {
            eprintln!("relief fin indisponible ({e}) : relief de base seul.");
            coarse
        }
    }
}

/// États de l'application : une seule fenêtre, trois temps (menu, chargement, vol).
#[derive(States, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    Menu,
    Loading,
    Flight,
    /// Nouvelle interface (`--interface`) : accueil, hangar, carte, réglages, briefing.
    Interface,
}

fn find_project_root(exe_path: &std::path::Path) -> Option<std::path::PathBuf> {
    exe_path
        .ancestors()
        .find(|dir| dir.join("assets").is_dir())
        .map(std::path::Path::to_path_buf)
}

fn ensure_project_root_cwd() {
    if std::path::Path::new("assets").is_dir() {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(root) = find_project_root(&exe) {
            let _ = std::env::set_current_dir(root);
        }
    }
}

/// Suite d'instruments réutilisables (NG-13) : IAS, QNH, vario TE filtré, batterie, radio VHF et FLARM.
#[derive(Resource, Default, Deref, DerefMut)]
pub struct Instruments(pub fg_avionique::instruments::InstrumentSuite);

fn update_instruments(
    time: Res<Time>,
    clock: Res<Clock>,
    mut inst: Option<ResMut<Instruments>>,
) {
    let Some(inst) = inst.as_deref_mut() else {
        return;
    };
    let s = &clock.cur;
    let gh = clock.sim.ground.height(s.pos.x, s.pos.y);
    let wind = clock.sim.atmo.mean_wind((s.pos.z - gh).max(0.0));
    let head = s.heading.sin_cos();
    let headwind = wind.0 * head.1 + wind.1 * head.0;
    let mut targets = Vec::new();
    if let Some(tow) = s.tow {
        targets.push(fg_avionique::instruments::FlarmTarget {
            pos: tow.tug_pos,
            vel: tow.tug_vel,
        });
    }
    inst.0.step(
        time.delta_secs_f64(),
        s.pos,
        s.vel,
        s.airspeed,
        s.te_vario,
        s.heading,
        headwind,
        &targets,
    );
}

fn main() {
    ensure_project_root_cwd();
    let args = parse_args();
    if args.list_games {
        let games = lan_play::scan_games();
        if games.is_empty() {
            println!("aucune partie trouvée sur le réseau local");
        }
        for (addr, a) in &games {
            println!("{addr}  « {} »  {} joueur(s)", a.name, a.players);
        }
        return;
    }
    // Sans argument (ou avec `--menu`) : on démarre sur le menu, dans la même fenêtre que le vol ; sinon directement en vol.
    let nouvelle_interface = ui::shell::voulue();
    let in_menu = menu::wanted() || nouvelle_interface;
    // Capture et banc tournent sans synchronisation verticale : on veut mesurer la machine, pas l'écran.
    let capture_mode = args.capture.is_some() || args.bench.is_some();
    let res = args.res;
    let profile = args.profile;
    // Mode de fenêtre : fichier, puis options ; en capture on garde la fenêtre telle quelle (taille exacte demandée).
    let wcfg = {
        let mut c = window_cfg::WindowCfg::load();
        if let Some(f) = args.fullscreen {
            c.fullscreen = f;
        }
        c.borderless |= args.borderless;
        if args.win_pos.is_some() {
            c.position = args.win_pos;
        }
        if capture_mode {
            c.fullscreen = false;
        }
        c
    };
    let mut app = App::new();
    app.add_plugins({
        // Dossier des assets (modèles du cockpit et du pilote) : `assets/` du dossier de lancement, pas celui de l'exécutable.
        let assets_dir = std::env::current_dir()
            .map(|d| d.join("assets").to_string_lossy().into_owned())
            .unwrap_or_else(|_| "assets".into());
        let plugins = DefaultPlugins
            .set(AssetPlugin {
                file_path: assets_dir,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Flight Glider".into(),
                    resolution: res.into(),
                    mode: wcfg.mode(),
                    decorations: !wcfg.borderless,
                    position: wcfg.window_position(),
                    present_mode: PresentMode::AutoNoVsync,
                    ..default()
                }),
                ..default()
            });
        if profile {
            // Horodatages GPU par passe de rendu (si la carte les supporte).
            use bevy::render::{
                RenderPlugin,
                render_resource::WgpuFeatures,
                settings::{RenderCreation, WgpuSettings},
            };
            plugins.set(RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                    features: WgpuFeatures::TIMESTAMP_QUERY
                        | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_ENCODERS
                        | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_PASSES,
                    ..default()
                })),
                ..default()
            })
        } else {
            plugins
        }
    });
    if profile {
        app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
    }
    app.insert_state(if nouvelle_interface {
        AppState::Interface
    } else if in_menu {
        AppState::Menu
    } else {
        AppState::Flight
    })
    .add_plugins(vario_audio::plugin)
    .add_plugins(radio_audio::plugin)
    .add_plugins(cloud_vol::plugin)
    .add_plugins(sky_dome::plugin)
    .add_plugins(ground_detail::plugin)
    .add_plugins(eau_surface::plugin)
    .add_plugins(toits_tuiles::plugin)
    .add_plugins(herbe_view::plugin)
    .add_plugins(ui_glass::plugin)
    .add_plugins(trees_view::plugin)
    .add_plugins(menu::plugin)
    .add_plugins(chargement::plugin)
    .add_plugins(audio_cfg::plugin)
    .add_plugins(keybinds::plugin)
    .add_plugins(bilan::plugin)
    .add_plugins(pause::plugin)
    .add_plugins(flight_plugin);
    // Vol lancé en ligne de commande : tout est préparé avant l'ouverture de la fenêtre, comme avant.
    if !in_menu {
        session::prepare(args, &|_, _| {}).install(app.world_mut());
    }
    app.run();
}

/// Les systèmes du vol : construits en entrant dans l'état `Flight`, exécutés tant qu'on y reste, retirés en le quittant.
fn flight_plugin(app: &mut App) {
    app.init_resource::<vortex_view::VortexTrail>();
    app.add_systems(
        OnEnter(AppState::Flight),
        (
            (
                session::mark_baseline,
                session::stamp("entrée en vol"),
                scene::setup,
                lx9000::setup,
                fai_task::setup,
                session::stamp("après scene::setup"),
                hud::setup,
                session::stamp("après hud::setup"),
                sky::setup,
                session::stamp("après sky::setup"),
                tow_view::setup,
                session::stamp("après tow_view::setup"),
                vario_audio::setup,
                radio_audio::setup,
                session::stamp("après vario_audio::setup"),
                bati_view::setup,
                session::stamp("après bati_view::setup"),
            )
                .chain(),
            // Le mât et l'hélice s'accrochent au planeur : il doit déjà exister (d'où l'ordre).
            (
                trees_view::setup,
                session::stamp("après trees_view::setup"),
                eau_view::setup,
                session::stamp("après eau_view::setup"),
                herbe_view::setup,
                airfield_view::setup,
                session::stamp("après herbe_view::setup"),
                crew_view::setup,
                session::stamp("après crew_view::setup"),
                power_view::setup,
                session::stamp("après power_view::setup"),
                cockpit_view::setup,
                session::stamp("après cockpit_view::setup"),
                views::spawn_views,
                session::stamp("après views::spawn_views"),
            )
                .chain(),
        )
            .chain(),
    )
    .add_systems(OnExit(AppState::Flight), session::teardown)
    .add_systems(
        Update,
        (
            (cockpit_view::interact, scene::input).chain(),
            lan_play::host_poll,
            (advance_sim, update_instruments, lan_play::client_frame).chain(),
            (
                recenter_origin,
                ground_detail::update_origin,
                ground_detail::update_sun,
                ground_detail::update_cloud_shadows,
                eau_surface::update,
                toits_tuiles::update_origin,
            )
                .chain(),
            scene::update_glider,
            (scene::update_camera, tow_feel::apply).chain(),
            scene::update_mirror,
            (sky::update_sun, sky::update).chain(),
            tow_view::update,
            power_view::update,
            (vario_audio::update, radio_audio::update).chain(),
            terrain::stream_terrain,
            (
                gfx::auto_detect,
                terrain::place_chunks,
                gfx::hotkeys,
                gfx::apply_settings,
                gfx::adaptive_tick,
                gfx::taa_reset_on_recenter,
            )
                .chain(),
            (
                bati_view::update,
                trees_view::update,
                eau_view::update,
                airfield_view::update,
                herbe_view::update,
                herbe_view::wind_tick,
            )
                .chain(),
            (
                crew_view::update,
                atmo_view::toggle,
                atmo_view::draw,
                cockpit_view::head_keys,
                cockpit_view::look_mouse,
                head_track::poll,
                window_cfg::toggle_fullscreen,
                data_out::emit,
                cockpit_view::update_visibility,
                cockpit_view::link_parts,
                cockpit_view::fix_glass,
                cockpit_view::animate,
                lx9000::update,
                vortex_view::update,
                views::update_views,
                views::spawn_blend,
            )
                .chain(),
            (
                salon::update_academy_and_salon,
                hud::update,
                hud::update_hover_banner,
                hud::update_help,
                fai_task::update,
                inflight_stream_tick,
            )
                .chain(),
            scene::capture,
            scene::bench,
        )
            .chain()
            .run_if(in_state(AppState::Flight)),
    );
}

/// Précharge en tâche de fond les tuiles IGN 5 m & ortho autour du planeur en vol cross-country.
fn inflight_stream_tick(clock: Res<Clock>, mut ctx: ResMut<session::StreamContext>) {
    let (Some(dir), Some(orig)) = (ctx.mnt_dir.clone(), ctx.origin_l93) else {
        return;
    };
    let pos = clock.cur.pos;
    let vel = clock.cur.vel;
    let tile = ((pos.x / 1280.0).floor() as i32, (pos.y / 1280.0).floor() as i32);
    if ctx.last_tile == Some(tile) {
        return;
    }
    ctx.last_tile = Some(tile);
    ign_stream::prefetch_ahead(&dir, pos.x, pos.y, vel.x, vel.y, orig);
}

/// Événements scriptés du scénario de formation choisi (largage prématuré du planeur, baisse de gaz du remorqueur).
#[derive(Resource, Default)]
pub struct TrainingEvents(pub Option<fg_sim::training::ScriptedEvents>);

/// Nom court (`--formation`) vers scénario de formation.
fn training_scenario(name: &str) -> Option<fg_sim::training::TrainingScenario> {
    use fg_sim::training::TrainingScenario as T;
    match name {
        "standard" => Some(T::Standard),
        "vent" => Some(T::VentDeTravers),
        "turbulence" => Some(T::Turbulence),
        "rupture" => Some(T::RuptureDuFaibleMaillon),
        "largage" => Some(T::LargagePrematureDuPlaneur),
        "cable" => Some(T::CableMou),
        _ => None,
    }
}

/// Notation de la séance quand le joueur pilote le remorqueur (`--remorqueur-pilote`) : outil d'entraînement, seuils NON VÉRIFIÉS.
#[derive(Resource)]
pub struct TowTraining(pub Option<fg_sim::training::TowTrainer>);

#[derive(Resource)]
pub struct TerrainSeed {
    pub ground: Arc<dyn fg_sim::fg_base::Ground>,
    pub seed: u64,
    /// Occulteurs (bâtiments, forêts) des ombres cuites dans la texture du sol.
    pub casters: Option<Arc<casters::Casters>>,
    /// Photos aériennes de l'IGN si elles sont présentes (`--lyon`, dossier `data/ortho`).
    pub ortho: Option<Arc<ortho::Ortho>>,
}

/// Avance le cœur à pas fixe. Au plus `MAX_STEPS` pas par image : en cas de surcharge on ralentit, on ne rattrape jamais.
fn advance_sim(
    mut clock: ResMut<Clock>,
    time: Res<Time>,
    stick: Res<Stick>,
    args: Res<Args>,
    mut training: ResMut<TowTraining>,
    mut events: ResMut<TrainingEvents>,
    mut lan: ResMut<lan_play::Lan>,
    keys: Res<ButtonInput<KeyCode>>,
    assists: Option<Res<salon::RuntimeAssists>>,
) {
    let _prof = crate::prof::scope("main::advance_sim");
    const MAX_STEPS: u32 = 256;
    // Client LAN : pas de simulation locale, l'état vient de l'hôte (voir `lan_play::client_frame`).
    if clock.paused || lan.is_client() {
        return;
    }
    // Mode instructeur (séance au poste du remorqueur) : 1 fait larguer le planeur, 2 coupe les gaz du remorqueur 4 s.
    if args.tug_pilot {
        let t = clock.sim.time();
        if keys.just_pressed(KeyCode::Digit1) {
            events
                .0
                .get_or_insert_with(Default::default)
                .glider_release_at_s = Some(t);
            eprintln!("instructeur : largage du planeur à {t:.1} s");
        }
        if keys.just_pressed(KeyCode::Digit2) {
            events
                .0
                .get_or_insert_with(Default::default)
                .tug_throttle_dip = Some((t, 4.0, 0.7));
            eprintln!("instructeur : baisse de gaz du remorqueur à {t:.1} s");
        }
    }
    let dt = time.delta_secs_f64().min(0.1) * clock.speed;
    clock.acc += dt;
    let c = Controls {
        roll: stick.roll,
        pitch: stick.pitch,
        airbrake: stick.brake,
        rudder: stick.rudder,
        release: stick.release,
        mast: stick.mast,
        ignition: stick.ignition,
        throttle: stick.throttle,
        flap: stick.flap,
        gear: 1.0 - stick.gear_up,
        dump_water: stick.dump,
        tug_turn: 0.0,
        tug_throttle: 1.0,
        tug_pitch: 0.0,
        tow_ready: stick.tow_ready,
        tow_abort: stick.tow_abort,
    };
    // Joueur dans le remorqueur : le planeur est piloté par l'IA de test, le joueur commande le virage et le largage.
    let mut c = if args.tug_pilot && clock.cur.tow.is_some() {
        let mut ai = fg_sim::tow::autopilot(&clock.cur);
        ai.tug_turn = stick.roll;
        ai.tug_throttle = 1.0 - stick.tug_throttle_cut;
        ai.tug_pitch = stick.pitch;
        ai.release = ai.release.max(stick.release);
        ai
    } else {
        c
    };
    if let Some(ev) = &events.0 {
        ev.apply(clock.sim.time(), &mut c);
    }
    // Hôte LAN : les commandes du remorqueur viennent du client (s'il y en a un), celles du planeur du joueur local.
    if let lan_play::Lan::Host(h) = &*lan {
        c = h.merge(&c);
    }
    if !args.tug_pilot
        && let Some(a) = &assists
    {
        c = a.0.apply_runtime(c, clock.cur.pitch, clock.cur.tow, clock.cur.pos);
    }
    clock.sim.set_controls(c);
    let mut n = 0;
    while clock.acc >= DT && n < MAX_STEPS {
        clock.sim.step();
        clock.prev = clock.cur;
        clock.cur = clock.sim.snapshot();
        if let Some(t) = training.0.as_mut() {
            t.observe(&clock.cur, DT);
        }
        clock.acc -= DT;
        n += 1;
    }
    if clock.acc >= DT {
        clock.acc = 0.0;
        clock.dropped += 1;
    }
    let snap = clock.cur;
    lan_play::host_send(&mut lan, &snap);
}

/// Recentre l'origine de rendu quand le planeur s'en éloigne de plus de 6 km (ADR 0003 : ~8 km chez Veystralis).
fn recenter_origin(clock: Res<Clock>, mut origin: ResMut<RenderOrigin>) {
    let _prof = crate::prof::scope("main::recenter_origin");
    let p = clock.cur.pos;
    let d = ((p.x - origin.0.x).powi(2) + (p.y - origin.0.y).powi(2)).sqrt();
    if d > 6_000.0 {
        origin.0 = DVec3::new(p.x, p.y, 0.0);
    }
}

pub fn make_terrain(ts: &TerrainSeed, material: Handle<ground_detail::GroundMaterial>) -> Terrain {
    Terrain::new(ts.ground.clone(), ts.seed, material)
        .with_ortho(ts.ortho.clone())
        .with_casters(ts.casters.clone())
}

#[cfg(test)]
mod tests {
    use super::find_project_root;

    #[test]
    fn find_project_root_from_target_release_exe() {
        let base = std::env::temp_dir().join(format!("fg_root_test_{}", std::process::id()));
        let exe_dir = base.join("target").join("release");
        let assets_dir = base.join("assets");
        std::fs::create_dir_all(&exe_dir).unwrap();
        std::fs::create_dir_all(&assets_dir).unwrap();
        let fake_exe = exe_dir.join("fg-rendu.exe");
        let found = find_project_root(&fake_exe);
        assert_eq!(found.as_deref(), Some(base.as_path()));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn assets_manifest_and_notices_cover_core_files() {
        let root = [
            std::path::PathBuf::from("."),
            std::path::PathBuf::from("../.."),
        ]
        .into_iter()
        .find(|p| p.join("assets/manifest.json").exists())
        .expect("racine du projet introuvable pour vérifier assets/manifest.json");
        let manifest = std::fs::read_to_string(root.join("assets/manifest.json"))
            .expect("lecture assets/manifest.json");
        assert!(manifest.contains("\"schema_version\": 1"));
        for required in [
            "assets/models/planeurs/ask21.ac",
            "assets/models/cockpit/interior.ac",
            "assets/carte/aerodromes.csv",
            "assets/carte/pistes_fr.csv",
            "assets/carte/france_contour.txt",
        ] {
            assert!(
                manifest.contains(required),
                "asset manquant dans assets/manifest.json : {required}"
            );
        }
        let notices = std::fs::read_to_string(root.join("THIRD_PARTY_NOTICES.md"))
            .expect("lecture THIRD_PARTY_NOTICES.md");
        for lic in ["GPL-2.0-or-later", "CC0-1.0", "OFL-1.1", "Etalab-2.0"] {
            assert!(
                notices.contains(lic),
                "licence tierce manquante dans THIRD_PARTY_NOTICES.md : {lic}"
            );
        }
    }
}
