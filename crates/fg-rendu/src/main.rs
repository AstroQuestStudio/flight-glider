//! Client Bevy : affiche le monde calculé par le cœur (`fg-sim`) et lui transmet les commandes du pilote.
//!
//! Règle d'architecture (ADR 0002, 0004) : le rendu lit des instantanés et interpole entre deux d'entre eux ; il ne
//! modifie jamais la physique. Le cœur avance à pas fixe, quel que soit le nombre d'images par seconde.

// Les systèmes Bevy prennent beaucoup de paramètres (requêtes, ressources) et ont des types de requêtes composés :
// ces deux lints, systématiques avec Bevy, sont écartés pour tout le client.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod atmo_view;
mod bati_view;
mod casters;
mod cloud_vol;
mod cockpit_view;
mod crew_view;
mod data_out;
mod eau_surface;
mod eau_view;
mod gfx;
mod ground_detail;
mod head_track;
mod herbe_view;
mod hud;
mod lan_play;
mod menu;
mod menu_map;
mod models;
mod ortho;
mod power_view;
mod prof;
mod scene;
mod sky;
mod terrain;
mod toits_tuiles;
mod tow_feel;
mod tow_view;
mod trees_view;
mod vario_audio;
mod views;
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
    /// `--sans-bati` : ne charge pas les bâtiments 3D.
    pub no_buildings: bool,
    /// `--rayon-bati m` : rayon d'affichage des bâtiments (3 000 m par défaut).
    pub bati_radius: Option<f64>,
    /// `--sans-bc` : textures de sol en RGBA8 non compressé (par défaut BC1).
    pub no_bc: bool,
    /// `--nuages-vol` : nuages volumétriques (lancer de rayons) au lieu des amas de sphères.
    pub vol_clouds: bool,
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
    /// `--sol-pbr` : éclairage PBR par pixel sur le terrain (par défaut : éclairage cuit dans les sommets, sans coût par pixel).
    pub pbr_ground: bool,
    /// `--prepass` : active la passe de profondeur préalable (mesurée : plus lente sur l'iGPU visé tant que le terrain a
    /// autant de triangles).
    pub prepass: bool,
    /// `--vario generique|xcsoar|aucun` : profil sonore du variomètre (`aucun` = variomètre pneumatique sans son).
    pub vario: Option<String>,
    /// `--remorqueur-pilote` : le joueur pilote le **remorqueur** (A/D virage, L largage), le planeur à IA le suit au bout
    /// du câble ; vue depuis le remorqueur. Implique le remorquage (Commodore 180 sauf autre `--remorque`).
    pub tug_pilot: bool,
}

fn parse_args() -> Args {
    let mut a = Args {
        capture: None,
        capture_delay: 0.0,
        warp: 0.0,
        view: None,
        bank: 0.0,
        agl: None,
        bench: None,
        res: (1280, 720),
        legacy: false,
        assist: false,
        powered: false,
        tow: None,
        ground: false,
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
        no_buds: false,
        no_multi_scatter: false,
        no_phase: false,
        profile: false,
        pbr_ground: false,
        prepass: false,
        vario: None,
        tug_pilot: false,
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
    };
    let mut it = std::env::args().skip(1).peekable();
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
            "--sans-bourgeons" => a.no_buds = true,
            "--sans-diffusion" => a.no_multi_scatter = true,
            "--sans-phase" => a.no_phase = true,
            "--profil" => a.profile = true,
            "--sol-pbr" => a.pbr_ground = true,
            "--prepass" => a.prepass = true,
            "--vario" => a.vario = it.next(),
            "--remorqueur-pilote" => {
                a.tug_pilot = true;
                if a.tow.is_none() {
                    a.tow = Some(fg_sim::fg_vol::tug::TugKind::Commodore180);
                }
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
                    _ => TugKind::Commodore180,
                };
                a.tow = Some(kind);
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
    const DIR: &str = "data/mnt-5m";
    const FADE_M: f64 = 600.0;
    if args.no_fine_relief || !std::path::Path::new(DIR).is_dir() {
        return coarse;
    }
    // À la demande : seules les tuiles survolées sont lues (132 Ko chacune), le cache en garde 512 au plus (≈ 68 Mo).
    match fg_sim::fg_zone::real::load_mosaic_lazy(std::path::Path::new(DIR), coarse.clone(), 512) {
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

fn main() {
    // Sans argument (ou avec `--menu`) : menu principal ; il relance ce programme avec les options choisies.
    if menu::wanted() {
        menu::run();
        return;
    }
    let args = parse_args();
    if let Some(n) = args.grid {
        terrain::set_fine_grid(n);
    }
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
    // Le corps rigide 6 ddl est le modèle par défaut ; `--ancien` rend le point-masse provisoire.
    let mut sc = if args.legacy {
        Scenario::demo()
    } else {
        Scenario::rigid()
    };
    // Scénario de formation : remplace le scénario de base (remorquage, vent, turbulence, faible maillon) ; ses
    // événements scriptés (largage prématuré, baisse de gaz) sont appliqués dans `advance_sim`.
    let training = args.training.as_deref().and_then(training_scenario);
    if let Some(name) = args.training.as_deref()
        && training.is_none()
    {
        eprintln!(
            "scénario de formation inconnu : {name} (standard, vent, turbulence, rupture, largage, cable)"
        );
    }
    if let Some(ts) = training {
        sc = ts.scenario();
        sc.model = fg_sim::FlightModel::Rigid;
        eprintln!("formation : {} — {}", ts.nom(), ts.description());
    } else if let Some(kind) = args.tow {
        sc = Scenario {
            tow: Some(fg_sim::TowSetup {
                tug: kind,
                ground_start: args.ground,
                ..fg_sim::TowSetup::commodore()
            }),
            start_agl: if args.ground { 0.0 } else { 60.0 },
            ..sc
        };
        sc.model = fg_sim::FlightModel::Rigid;
    }
    if args.powered {
        sc.powered = true;
        sc.model = fg_sim::FlightModel::Rigid;
    }
    if args.assist {
        sc.difficulty = fg_sim::Difficulty::decouverte();
    }
    if let Some(agl) = args.agl {
        sc.start_agl = agl;
    }
    if let Some(p) = args.pos {
        sc.start_xy = p;
    }
    if let Some(deg) = args.heading_deg {
        // Cap boussole (0 = nord, sens horaire) vers angle du cœur (0 = est, sens trigonométrique).
        sc.start_heading = (90.0 - deg).to_radians();
    }
    if let Some(w) = args.water {
        sc.water_kg = w;
        sc.model = fg_sim::FlightModel::Rigid;
    }
    if args.month.is_some()
        || args.hour.is_some()
        || args.day_class.is_some()
        || args.climate.is_some()
    {
        use fg_sim::fg_atmo::climate::{Climate, DayClass};
        let path = args
            .climate
            .clone()
            .unwrap_or_else(|| "data/climat/era5-lyon.csv".into());
        let (month, hour) = (
            args.month.unwrap_or(7).clamp(1, 12),
            args.hour.unwrap_or(14.0),
        );
        let class = args
            .day_class
            .as_deref()
            .and_then(DayClass::parse)
            .unwrap_or(DayClass::Bonne);
        match Climate::load(std::path::Path::new(&path)) {
            Ok(c) => match c.conditions(month, hour, class) {
                Some(cond) => {
                    eprintln!(
                        "climat ERA5 {}–{} ({} jours) : mois {month}, {hour:.0} h, journée {} ({:.0} % des jours) : zi {:.0} m, w* {:.2} m/s, base des cumulus {:.0} m, vent {:.1} / {:.1} m/s",
                        c.years.0,
                        c.years.1,
                        c.days,
                        class.name(),
                        100.0 * c.probability(month, class),
                        cond.zi,
                        cond.wstar,
                        cond.lcl,
                        cond.wind.0,
                        cond.wind.1
                    );
                    sc.conditions = cond;
                    sc.start_time = hour * 3600.0;
                }
                None => eprintln!(
                    "climat : aucune journée {} en mois {month} dans l'échantillon : conditions par défaut",
                    class.name()
                ),
            },
            Err(e) => eprintln!(
                "climat indisponible ({e}) : conditions par défaut. Lancer tools\\telecharger-climat.ps1 d'abord."
            ),
        }
    }
    // Relief : terrain d'essai, ou tuiles IGN de la région de Lyon si `--lyon` (et que les données sont là).
    let mut origin_l93: Option<(f64, f64)> = None;
    let sim = match &args.lyon {
        Some(dir) => match fg_sim::fg_zone::real::load_mosaic(std::path::Path::new(dir), 200.0) {
            Ok((mosaic, info)) => {
                eprintln!(
                    "relief réel : {} tuiles de {} m, altitudes {:.0} à {:.0} m, origine Lambert-93 ({:.0}, {:.0}) — source : IGN, BD ALTI",
                    info.tiles,
                    info.cell,
                    info.min_h,
                    info.max_h,
                    info.origin_l93.0,
                    info.origin_l93.1
                );
                origin_l93 = Some(info.origin_l93);
                let coarse: Arc<dyn fg_sim::fg_base::Ground> = Arc::new(mosaic);
                Sim::with_ground(sc, fine_relief_over(&args, coarse, info.origin_l93))
            }
            Err(e) => {
                eprintln!(
                    "relief réel indisponible ({e}) : terrain d'essai. Lancer tools\\telecharger-mnt.ps1 d'abord."
                );
                Sim::new(sc)
            }
        },
        None => Sim::new(sc),
    };
    let training_events = training.map(|t| t.evenements());
    let trainer = if args.tug_pilot {
        sc.tow.as_ref().map(fg_sim::training::TowTrainer::pour)
    } else {
        None
    };
    let mut clock = Clock::from_sim(sc, sim);
    if args.tug_pilot {
        // Le cœur reçoit les commandes du joueur pour le remorqueur ; en attendant, vue depuis le remorqueur.
        clock.speed = 1.0;
    }

    // Avance rapide avant l'ouverture (utile pour les captures) : on fait voler le cœur, sans rendu.
    // `--bank` est une inclinaison visée en radians de commande (±1 = ±60°) tenue par un pilote automatique.
    let steps = (args.warp / DT) as u64;
    let target_bank = args.bank * 60f64.to_radians();
    for _ in 0..steps {
        let snap = clock.sim.snapshot();
        // En remorquage, le pilote automatique tient le planeur derrière le remorqueur.
        let c = if args.powered && snap.power.is_some() {
            fg_sim::moto_autopilot(&snap)
        } else if snap.tow.is_some() {
            fg_sim::tow::autopilot(&snap)
        } else {
            Controls {
                roll: bank_hold(snap.bank, target_bank),
                ..Default::default()
            }
        };
        clock.sim.set_controls(c);
        clock.sim.step();
    }
    clock.prev = clock.sim.snapshot();
    clock.cur = clock.prev;

    let ground = clock.sim.ground.clone();
    // Photos aériennes : avec `--lyon`, si le dossier `data/ortho` est là (sinon couleurs procédurales).
    // Bâtiments (BD TOPO) : avec `--lyon`, si `data/bati` est là. `--sans-bati` les coupe.
    let bati = args
        .lyon
        .as_ref()
        .filter(|_| !args.no_buildings)
        .and_then(|dir| {
            let dir = std::path::Path::new(dir).with_file_name("bati");
            match fg_sim::fg_zone::bati::load_dir(&dir) {
                Ok((b, info)) => {
                    eprintln!(
                        "bâti : {} bâtiments ({} doublons écartés) — source : IGN, BD TOPO",
                        info.buildings, info.duplicates
                    );
                    let mut data = bati_view::BatiData::new(
                        b,
                        args.bati_radius.unwrap_or(bati_view::DEFAULT_RADIUS),
                    );
                    data.flat_roofs = args.flat_roofs;
                    data.detail_radius =
                        args.bati_detail_radius.unwrap_or(bati_view::DETAIL_RADIUS);
                    Some(data)
                }
                Err(e) => {
                    eprintln!("bâti indisponible ({e}). Lancer tools\\telecharger-bati.ps1.");
                    None
                }
            }
        });
    // Arbres (zones de végétation de la BD TOPO) : avec `--lyon`, si `data/vegetation` est là. `--sans-arbres` les coupe.
    let trees = args
        .lyon
        .as_ref()
        .filter(|_| !args.no_trees)
        .and_then(|dir| {
            let dir = std::path::Path::new(dir).with_file_name("vegetation");
            match fg_sim::fg_zone::vegetation::load_forests(&dir) {
                Ok((f, info)) => {
                    eprintln!(
                        "végétation : {} zones ({} doublons écartés) — source : IGN, BD TOPO",
                        info.items, info.duplicates
                    );
                    let mut data = trees_view::TreesData::new(
                        f,
                        args.tree_radius.unwrap_or(trees_view::DEFAULT_RADIUS),
                    );
                    data.detail_radius =
                        args.tree_detail_radius.unwrap_or(trees_view::DETAIL_RADIUS);
                    Some(data)
                }
                Err(e) => {
                    eprintln!("végétation indisponible ({e}). Lancer tools\\telecharger-sols.ps1.");
                    None
                }
            }
        });
    // Eau (plans d'eau et cours d'eau de la BD TOPO) : avec `--lyon`, si `data/eau` ou `data/cours_eau` sont là.
    let water = args
        .lyon
        .as_ref()
        .filter(|_| !args.no_water)
        .and_then(|dir| {
            let base = std::path::Path::new(dir);
            let ponds = fg_sim::fg_zone::vegetation::load_water(&base.with_file_name("eau"))
                .map(|(w, i)| {
                    eprintln!("eau : {} plans d'eau — source : IGN, BD TOPO", i.items);
                    w
                })
                .unwrap_or_default();
            let rivers =
                fg_sim::fg_zone::vegetation::load_rivers(&base.with_file_name("cours_eau"))
                    .map(|(r, i)| {
                        eprintln!(
                            "eau : {} tronçons de cours d'eau — source : IGN, BD TOPO",
                            i.items
                        );
                        r
                    })
                    .unwrap_or_default();
            (!ponds.is_empty() || !rivers.is_empty()).then(|| {
                eau_view::WaterData::new(
                    ponds,
                    rivers,
                    args.water_radius.unwrap_or(eau_view::DEFAULT_RADIUS),
                )
            })
        });
    let ortho = args.lyon.as_ref().and_then(|dir| {
        let dir = std::path::Path::new(dir).with_file_name("ortho");
        match ortho::Ortho::load(&dir) {
            Ok(mut o) => {
                o.compress = !args.no_bc;
                eprintln!(
                    "photos aériennes : {} tuiles indexées, décodées à la demande (cache de 160 Mo au plus) — source : IGN, BD ORTHO",
                    o.len()
                );
                // Couche de détail (0,5 m par pixel autour de la piste) : facultative, `--sans-detail` la coupe.
                if !args.no_detail
                    && let Ok(mut d) = ortho::Ortho::load(
                        &dir.with_file_name("ortho-detail"),
                    )
                {
                    d.compress = !args.no_bc;
                    eprintln!(
                        "photos de détail : {} tuiles (0,5 m par pixel) — source : IGN, BD ORTHO",
                        d.len()
                    );
                    o = o.with_detail(d);
                }
                Some(Arc::new(o))
            }
            Err(e) => {
                eprintln!("photos aériennes indisponibles ({e}) : couleurs procédurales. Lancer tools\\telecharger-ortho.ps1.");
                None
            }
        }
    });
    let seed = sc.seed;
    // Capture et banc tournent sans synchronisation verticale : on veut mesurer la machine, pas l'écran.
    let capture_mode = args.capture.is_some() || args.bench.is_some();
    let res = args.res;

    let profile = args.profile;
    let hud_visible = !args.no_hud;
    let grass_radius = args
        .grass_radius
        .unwrap_or(herbe_view::DEFAULT_RADIUS)
        .max(0.0);
    let grass_wind = args
        .grass_wind
        .unwrap_or(herbe_view::DEFAULT_WIND)
        .clamp(0.0, 0.5);
    let grass_density = args
        .grass_density
        .unwrap_or(herbe_view::DEFAULT_DENSITY)
        .clamp(0.0, 400.0);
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
        if args.capture.is_some() || args.bench.is_some() {
            c.fullscreen = false;
        }
        c
    };
    let track_input = args.head_track.and_then(head_track::TrackInput::open);
    let data_out = if args.nmea.is_some() || args.igc.is_some() {
        data_out::DataOut::open(
            args.nmea
                .as_ref()
                .map(|t| t.as_deref().unwrap_or(data_out::DEFAULT_NMEA)),
            args.igc.as_ref().map(|d| d.as_deref().unwrap_or("traces")),
            origin_l93,
        )
    } else {
        None
    };
    let look_start = args
        .look
        .map_or_else(cockpit_view::HeadLook::default, |(y, p)| {
            cockpit_view::HeadLook {
                yaw_deg: y,
                pitch_deg: p,
            }
        });
    // Vues multiples (projecteurs) : lues dans le fichier demandé ; erreur signalée, une seule vue sinon.
    let views = match args.views.as_deref().map(|f| {
        std::fs::read_to_string(f)
            .map_err(|e| format!("{f} : {e}"))
            .and_then(|t| views::parse(&t))
    }) {
        Some(Ok(v)) => v,
        Some(Err(e)) => {
            eprintln!("vues ignorées : {e}");
            Vec::new()
        }
        None => Vec::new(),
    };
    let show_thermals = args.show_thermals;
    // Réglages graphiques : fichier, puis options de la ligne de commande ; sans les deux, choix d'après la carte graphique.
    let mut gfx_settings = gfx::GfxSettings::load(gfx::GfxSettings::preset(gfx::Quality::Medium));
    if let Some(q) = args.quality.as_deref().and_then(gfx::Quality::parse) {
        gfx_settings = gfx::GfxSettings::preset(q);
    }
    if let Some(a) = args.aa.as_deref().and_then(gfx::AaMode::parse) {
        gfx_settings.aa = a;
    }
    if let Some(r) = args.tree_radius {
        gfx_settings.tree_radius = r;
    }
    if let Some(r) = args.bati_radius {
        gfx_settings.building_radius = r;
    }
    if args.no_micro {
        gfx_settings.micro = 0.0;
    } else if let Some(m) = args.micro {
        gfx_settings.micro = m;
    }
    let gfx_auto = !std::path::Path::new(gfx::CONFIG_FILE).exists()
        && args.quality.is_none()
        && args.aa.is_none();
    let lan = lan_play::Lan::from_args(&args);
    // Occulteurs des ombres cuites : les bâtiments et les forêts déjà chargés pour l'affichage (`--sans-ombres` les coupe).
    let casters = if args.no_shadows {
        None
    } else {
        casters::Casters::new(
            bati.as_ref()
                .map_or_else(Default::default, |b| b.buildings.clone()),
            bati.as_ref()
                .map_or_else(Default::default, |b| b.cells.clone()),
            trees
                .as_ref()
                .map_or_else(Default::default, |t| t.forests.clone()),
            trees
                .as_ref()
                .map_or_else(Default::default, |t| t.cells.clone()),
        )
        .map(Arc::new)
    };
    // Soleil initial : mois et heure de la partie (heure de départ du scénario).
    let sun = sky::SunState::at(args.month.unwrap_or(7), clock.cur.time / 3600.0);
    let mut app = App::new();
    if let Some(t) = track_input {
        app.insert_resource(t);
    }
    if let Some(d) = data_out {
        app.insert_resource(d);
    }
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
                    title: "flight-glider (nom provisoire)".into(),
                    resolution: res.into(),
                    mode: wcfg.mode(),
                    decorations: !wcfg.borderless,
                    position: wcfg.window_position(),
                    present_mode: if capture_mode {
                        PresentMode::AutoNoVsync
                    } else {
                        PresentMode::AutoVsync
                    },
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
    app.insert_resource(ClearColor(scene::SKY))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.75, 0.85, 1.0),
            brightness: 350.0,
            ..default()
        })
        .insert_resource(clock)
        .insert_resource(args)
        .init_resource::<RenderOrigin>()
        .init_resource::<CameraSim>()
        .add_plugins(vario_audio::plugin)
        .add_plugins(cloud_vol::plugin)
        .add_plugins(ground_detail::plugin)
        .add_plugins(eau_surface::plugin)
        .add_plugins(toits_tuiles::plugin)
        .add_plugins(herbe_view::plugin)
        .init_resource::<Stick>()
        .insert_resource(hud::HudState::new(hud_visible))
        .init_resource::<scene::CamMode>()
        .insert_resource(
            bati.unwrap_or_else(|| bati_view::BatiData::new(Vec::new(), bati_view::DEFAULT_RADIUS)),
        )
        .insert_resource(TowTraining(trainer))
        .insert_resource(lan)
        .insert_resource(gfx_settings)
        .insert_resource(views::Views(views))
        .insert_resource(cockpit_view::Head::load())
        .insert_resource(look_start)
        .init_resource::<head_track::HeadTrack>()
        .init_resource::<tow_feel::TowFeel>()
        .init_resource::<cockpit_view::Parts>()
        .insert_resource(gfx::GfxAuto(gfx_auto))
        .insert_resource(atmo_view::AtmoOverlay { on: show_thermals })
        .insert_resource(sun)
        .insert_resource(TrainingEvents(training_events))
        .insert_resource(herbe_view::GrassData {
            radius: grass_radius,
            density: grass_density,
            wind: grass_wind,
        })
        .insert_resource(water.unwrap_or_else(|| {
            eau_view::WaterData::new(Vec::new(), Vec::new(), eau_view::DEFAULT_RADIUS)
        }))
        .insert_resource(
            trees.unwrap_or_else(|| {
                trees_view::TreesData::new(Vec::new(), trees_view::DEFAULT_RADIUS)
            }),
        )
        .insert_resource(TerrainSeed {
            ground,
            seed,
            casters,
            ortho,
        })
        .add_systems(
            Startup,
            (
                scene::setup,
                hud::setup,
                sky::setup,
                tow_view::setup,
                vario_audio::setup,
                bati_view::setup,
                trees_view::setup,
                eau_view::setup,
                herbe_view::setup,
                crew_view::setup,
            ),
        )
        // Le mât et l'hélice s'accrochent au planeur : il doit déjà exister.
        .add_systems(
            PostStartup,
            (power_view::setup, cockpit_view::setup, views::spawn_views),
        )
        .add_systems(
            Update,
            (
                scene::input,
                lan_play::host_poll,
                advance_sim,
                lan_play::client_frame,
                (
                    recenter_origin,
                    ground_detail::update_origin,
                    ground_detail::update_sun,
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
                vario_audio::update,
                terrain::stream_terrain,
                (
                    gfx::auto_detect,
                    terrain::place_chunks,
                    gfx::hotkeys,
                    gfx::apply_settings,
                    gfx::taa_reset_on_recenter,
                )
                    .chain(),
                (
                    bati_view::update,
                    trees_view::update,
                    eau_view::update,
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
                    views::update_views,
                    views::spawn_blend,
                )
                    .chain(),
                hud::update,
                scene::capture,
                scene::bench,
            )
                .chain(),
        )
        .run();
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
