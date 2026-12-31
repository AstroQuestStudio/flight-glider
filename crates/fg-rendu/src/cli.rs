//! Options de la ligne de commande et profil partagé par les parcours de lancement.

use bevy::prelude::Resource;
use fg_sim::fg_vol::tug::TugKind;

use crate::{gfx, lan_play, menu_data::GliderKind};

pub const SANS_CYCLE_COMPLET: &str = "--sans-cycle-complet";
pub const DOSSIER_LYON: &str = "data/mnt";

/// Choix de vol consommés par la préparation de session, quel que soit le point d'entrée.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfilLancement {
    pub agl: Option<f64>,
    /// Graine déterministe forcée (`--graine <n>`).
    pub seed: Option<u64>,
    /// `--ancien` : point-masse provisoire au lieu du corps rigide 6 ddl.
    pub legacy: bool,
    /// `--aide` : niveau Découverte (protection de décrochage, palonnier automatique…).
    pub assist: bool,
    /// `--moto` : moto-planeur avec groupe motopropulseur rétractable (mât, moteur).
    pub powered: bool,
    /// --remorque [commodore180|commodore150|dr400|pawnee|supercub|wilga|husky|do27] : départ en remorquage derrière ce remorqueur.
    pub tow: Option<TugKind>,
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
    /// Réglages du menu ou préréglage CLI. En leur absence, la session lit la configuration.
    pub graphismes: Option<gfx::GfxSettings>,
    /// `--formation <nom>` : scénario de formation au remorquage (implique `--remorqueur-pilote`).
    pub training: Option<String>,
    /// `--zone-ign <ident> <lat> <lon>` : télécharge/met en cache BD ALTI + BD ORTHO pour n'importe quel aérodrome.
    pub stream_site: Option<(String, f64, f64)>,
    /// `--circuit <libre|ar40|tri60|tri100>` : circuit FAI chronométré.
    pub circuit: Option<String>,
    /// `--planeur <code>` : planeur et version (`ask21`, `ask21mi`, `dg101g`, `asw20`, `asw20-w`, `asw20l`, `ash31`,
    /// `ash31-18`, `discus2c`, `discus2c-15`, `dg500`, `dg500-20`, `dg500t`).
    pub glider: Option<String>,
    /// `--livree <rouge|bleu|orange|carbone>` : livrée du planeur.
    pub livery: Option<String>,
    /// `--meteo-live` : charge la météo réelle en ligne (Open-Meteo) sur la zone.
    pub live_weather: bool,
    /// `--ciel orage|tornade` : impose un ciel d'orage (pour voir et voler autour des cumulonimbus).
    pub ciel: Option<String>,
    /// `--assistance-remorquage` / `--expert` / `--salon` / `--salon-duree <s>` / `--lecon <nom>` (NG-19/20/21).
    pub tug_pilot: bool,
    pub expert: bool,
    pub salon: bool,
    pub salon_duration_s: Option<f64>,
    pub tow_assist: bool,
    pub lesson: Option<String>,
}

impl ProfilLancement {
    pub fn glider_kind(&self) -> GliderKind {
        GliderKind::parse(self.glider.as_deref().unwrap_or("ask21"))
    }
}

/// Profil de vol et options du client (fenêtre, capture, périphériques, réseau et rendu).
#[derive(Resource, Clone, Debug)]
pub struct Args {
    pub lancement: ProfilLancement,
    pub capture: Option<String>,
    /// `--capture-delai s` : secondes de temps réel à attendre APRÈS que le terrain est prêt avant de photographier (les nuages
    /// apparaissent en fondu au bout de quelques dizaines de secondes).
    pub capture_delay: f64,
    /// `--capture-film n` : après la photo, `n` images de suite à pas fixe de 1/60 s (`_f00`, `_f01`…), pour juger ce qui
    /// bouge comme sur une machine à 60 images par seconde.
    pub capture_film: u32,
    /// `--capture-glisse v` : pendant le film, la caméra fixe avance à `v` m/s dans la direction qu'elle regarde.
    pub capture_glide: f64,
    pub warp: f64,
    pub view: Option<String>,
    pub bank: f64,
    /// Durée du banc de performances en secondes (`--bench`).
    pub bench: Option<f64>,
    /// Commencer à pied à côté de l'appareil, même en capture.
    pub a_pied: bool,
    /// Départ au sol directement assis dans le poste.
    pub sans_marche: bool,
    /// Fichier JSON de sortie du banc (`--bench-out`), nom de scénario (`--bench-nom`), marquage chaud (`--bench-chaud`).
    pub bench_out: Option<String>,
    pub bench_name: Option<String>,
    pub bench_warm: bool,
    /// Résolution de la fenêtre (`--res 1920x1080`).
    pub res: (u32, u32),
    /// `--sans-arbres` : ne charge pas les arbres 3D ; `--rayon-arbres` : rayon d'affichage (m).
    pub no_trees: bool,
    /// `--normales-arbres-pleines` : normales des imposteurs à la définition de la couleur (ancien atlas, 24 Mio de plus),
    /// pour comparer.
    pub full_tree_normals: bool,
    /// `--rayon-detail-arbres m` : rayon du palier de détail proche des arbres (0 = jamais détaillés).
    pub tree_detail_radius: Option<f64>,
    /// `--sans-eau` : pas de surfaces d'eau ; `--rayon-eau m` : rayon d'affichage.
    pub no_water: bool,
    /// `--eau-simple` : ancien aspect de l'eau (éclairage standard, sans vagues ni reflet du ciel).
    pub water_simple: bool,
    /// `--cam-fixe x y agl az el` : caméra immobile au point (x, y) du repère local, `agl` m au-dessus du sol, regard `az`
    /// degrés (sens horaire depuis le nord) et `el` degrés au-dessus de l'horizon (captures rapprochées).
    pub fixed_cam: Option<[f64; 5]>,
    /// `--capture-vues "x,y,agl,az,el;…"` : avec `--capture`, autres vues fixes photographiées dans le même lancement
    /// (`vue_1.png`, `vue_2.png`…), sans recharger le jeu.
    pub capture_views: Vec<[f64; 5]>,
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
    /// `--echelle-rendu k` : échelle de la 3D pour ce lancement (0,5 à 1 ; 0 = automatique).
    pub render_scale: Option<f32>,
    /// `--sans-hud` : texte du HUD masqué dès le départ (captures de scènes cinématiques).
    pub no_hud: bool,
    /// Instructeur à bord : muet (`--sans-instructeur`), ou texte seul (`--sans-voix`).
    pub no_instructor: bool,
    pub no_voice: bool,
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
    /// Libellé CLI d'origine, également utilisé par le banc.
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
    /// `--sans-detail` : ignore la couche de photos détaillées (`data/ortho-detail`).
    pub no_detail: bool,
    pub tree_radius: Option<f64>,
    /// `--sans-bati` : ne charge pas les bâtiments 3D.
    pub no_buildings: bool,
    /// `--rayon-bati m` : rayon d'affichage des bâtiments (3 000 m par défaut).
    pub bati_radius: Option<f64>,
    /// `--sans-bc` : textures de sol en RGBA8 non compressé (par défaut BC1).
    pub no_bc: bool,
    /// `--sans-canopee` : arbres de hauteur d'essai même si la canopée mesurée (`data/mnh-5m`) est présente.
    pub no_canopy: bool,
    /// `--sans-tore` : la fenêtre nette sous la caméra recompose toutes ses pages à chaque pas (témoin).
    pub sans_tore: bool,
    /// `--temps-fige` : le cœur n'avance pas ; nuages, soleil et planeur restent les mêmes d'une image à l'autre, pour
    /// comparer deux rendus.
    pub temps_fige: bool,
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
    /// `--adaptatif [fps]` : ajustement dynamique des rayons arbres/bâti et ombres avec hystérésis (NG-28).
    pub adaptive_fps: Option<f32>,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            lancement: ProfilLancement::default(),
            capture: None,
            capture_delay: 0.0,
            capture_film: 0,
            capture_glide: 0.0,
            warp: 0.0,
            view: None,
            bank: 0.0,
            bench: None,
            bench_out: None,
            bench_name: None,
            bench_warm: false,
            res: (1280, 720),
            no_buildings: false,
            bati_radius: None,
            no_bc: false,
            no_canopy: false,
            sans_tore: false,
            temps_fige: false,
            profile: false,
            wait_terrain: false,
            pbr_ground: false,
            prepass: false,
            a_pied: false,
            sans_marche: false,
            vario: None,
            adaptive_fps: None,
            no_trees: false,
            tree_detail_radius: None,
            full_tree_normals: false,
            no_water: false,
            water_simple: false,
            fixed_cam: None,
            capture_views: Vec::new(),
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
            render_scale: None,
            no_hud: false,
            no_instructor: false,
            no_voice: false,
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
            no_detail: false,
            tree_radius: None,
        }
    }
}

impl Args {
    /// Le bouton Vol express et l'option du même nom partagent ce préréglage.
    pub fn appliquer_vol_express(&mut self, data: bool, cycle_complet: bool) {
        let profil = &mut self.lancement;
        if data && profil.lyon.is_none() {
            profil.lyon = Some(DOSSIER_LYON.into());
        }
        profil.tow.get_or_insert(TugKind::Commodore180);
        profil.heading_deg.get_or_insert(0.0);
        self.adaptive_fps.get_or_insert(60.0);
        if cycle_complet && profil.glider_kind() == GliderKind::Ask21 {
            profil.ground = true;
            profil.ground_cycle = true;
            profil.tug_6dof = true;
        }
    }
}

/// Vues « x,y,agl,az,el » séparées par des points-virgules ; les vues mal écrites sont écartées avec un message.
fn vues(texte: &str) -> Vec<[f64; 5]> {
    texte
        .split(';')
        .filter(|v| !v.trim().is_empty())
        .filter_map(|v| {
            let n: Option<Vec<f64>> = v.split(',').map(|x| x.trim().parse().ok()).collect();
            let vue = n
                .and_then(|n| <[f64; 5]>::try_from(n).ok())
                .filter(|v| v.iter().all(|x| x.is_finite()));
            if vue.is_none() {
                eprintln!("--capture-vues : « {v} » n'est pas « x,y,agl,az,el »");
            }
            vue
        })
        .collect()
}

pub fn parse_args() -> Args {
    parse_args_from(std::env::args().skip(1).collect())
}

/// Lit les options de lancement, sans le nom de l'exécutable.
pub fn parse_args_from(argv: Vec<String>) -> Args {
    let mut a = Args::default();
    let mut express = false;
    let mut cycle_complet = true;
    let mut it = argv.into_iter().peekable();
    while let Some(k) = it.next() {
        match k.as_str() {
            "--vol-express" => express = true,
            SANS_CYCLE_COMPLET => cycle_complet = false,
            "--capture" => a.capture = it.next(),
            "--capture-film" => {
                a.capture_film = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            }
            "--capture-glisse" => {
                a.capture_glide = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
            }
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
            "--agl" => a.lancement.agl = it.next().and_then(|v| v.parse().ok()),
            "--bench" => a.bench = it.next().and_then(|v| v.parse().ok()),
            "--bench-out" => a.bench_out = it.next(),
            "--bench-nom" => a.bench_name = it.next(),
            "--bench-chaud" => a.bench_warm = true,
            "--graine" => a.lancement.seed = it.next().and_then(|v| v.parse().ok()),
            "--ancien" => a.lancement.legacy = true,
            "--aide" => a.lancement.assist = true,
            "--moto" => a.lancement.powered = true,
            "--sol" => a.lancement.ground = true,
            "--mois" => a.lancement.month = it.next().and_then(|v| v.parse().ok()),
            "--heure" => a.lancement.hour = it.next().and_then(|v| v.parse().ok()),
            "--journee" => a.lancement.day_class = it.next(),
            "--climat" => a.lancement.climate = it.next(),
            "--eau" => a.lancement.water = it.next().and_then(|v| v.parse().ok()),
            "--cap" => a.lancement.heading_deg = it.next().and_then(|v| v.parse().ok()),
            "--sans-bati" => a.no_buildings = true,
            "--sans-arbres" => a.no_trees = true,
            "--normales-arbres-pleines" => a.full_tree_normals = true,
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
            "--capture-vues" => {
                a.capture_views = it.next().map(|s| vues(&s)).unwrap_or_default();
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
            "--echelle-rendu" => {
                a.render_scale = it
                    .next()
                    .and_then(|v| v.parse::<f32>().ok())
                    .filter(|v| v.is_finite());
            }
            "--rayon-eau" => a.water_radius = it.next().and_then(|v| v.parse().ok()),
            "--sans-hud" => a.no_hud = true,
            "--sans-instructeur" => a.no_instructor = true,
            "--sans-voix" => a.no_voice = true,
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
                    a.lancement.stream_site = Some((id, lat, lon));
                }
            }
            "--circuit" => a.lancement.circuit = it.next(),
            "--planeur" => a.lancement.glider = it.next(),
            "--livree" => a.lancement.livery = it.next(),
            "--meteo-live" => a.lancement.live_weather = true,
            "--ciel" => a.lancement.ciel = it.next(),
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
                a.lancement.training = it.next();
                a.lancement.tug_pilot = true;
            }
            "--sans-detail" => a.no_detail = true,
            "--rayon-arbres" => a.tree_radius = it.next().and_then(|v| v.parse().ok()),
            "--sans-bc" => a.no_bc = true,
            "--sans-canopee" => a.no_canopy = true,
            "--sans-tore" => a.sans_tore = true,
            "--temps-fige" => a.temps_fige = true,
            "--profil" => a.profile = true,
            "--attendre-terrain" => a.wait_terrain = true,
            "--sol-pbr" => a.pbr_ground = true,
            "--prepass" => a.prepass = true,
            "--a-pied" => {
                a.a_pied = true;
                a.lancement.ground = true;
            }
            "--sans-marche" => a.sans_marche = true,
            "--vario" => a.vario = it.next(),
            "--remorqueur-pilote" => {
                a.lancement.tug_pilot = true;
                if a.lancement.tow.is_none() {
                    a.lancement.tow = Some(TugKind::Commodore180);
                }
            }
            "--remorqueur-6ddl" => a.lancement.tug_6dof = true,
            "--expert" => a.lancement.expert = true,
            "--salon" => a.lancement.salon = true,
            "--salon-duree" => {
                a.lancement.salon = true;
                a.lancement.salon_duration_s = it.next().and_then(|v| v.parse().ok());
            }
            "--aide-remorquage" => a.lancement.tow_assist = true,
            "--lecon" => a.lancement.lesson = it.next(),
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
                    a.lancement.pos = Some((x, y));
                }
            }
            "--lyon" => {
                a.lancement.lyon = Some(it.next_if(|v| !v.starts_with("--")).unwrap_or_else(|| {
                    crate::donnees_joueur::existing("mnt")
                        .to_string_lossy()
                        .into_owned()
                }))
            }
            // Le nom du remorqueur est facultatif : sans lui, le Commodore 180.
            "--remorque" => {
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
                a.lancement.tow = Some(kind);
            }
            "--cycle-sol" => {
                a.lancement.ground = true;
                a.lancement.ground_cycle = true;
                if a.lancement.tow.is_none() {
                    a.lancement.tow = Some(TugKind::Commodore180);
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
    a.lancement.graphismes = a
        .quality
        .as_deref()
        .and_then(gfx::Quality::parse)
        .map(gfx::GfxSettings::preset);
    if express {
        a.appliquer_vol_express(std::path::Path::new(DOSSIER_LYON).exists(), cycle_complet);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(options: &[&str]) -> Args {
        parse_args_from(options.iter().copied().map(String::from).collect())
    }

    #[test]
    fn les_vues_en_serie_sont_lues_et_les_fautives_ecartees() {
        let a = parse(&[
            "--capture-vues",
            "1,2,3,4,5; -1.5,0,300,90,-10;1,2,3;a,b,c,d,e",
        ]);
        assert_eq!(
            a.capture_views,
            vec![[1.0, 2.0, 3.0, 4.0, 5.0], [-1.5, 0.0, 300.0, 90.0, -10.0]]
        );
    }

    #[test]
    fn les_options_principales_alimentent_le_profil() {
        let args = parse(&[
            "--planeur",
            "ash31",
            "--remorque",
            "wt9dynamic",
            "--sol",
            "--remorqueur-6ddl",
            "--zone-ign",
            "LFMX",
            "44.06",
            "6.00",
            "--mois",
            "9",
            "--heure",
            "11.5",
            "--journee",
            "moyenne",
            "--meteo-live",
            "--expert",
            "--lecon",
            "standard",
            "--qualite",
            "eleve",
            "--graine",
            "42",
        ]);
        let profil = args.lancement;
        assert_eq!(profil.glider_kind(), GliderKind::Ash31Mi);
        assert_eq!(profil.tow, Some(TugKind::Wt9Dynamic));
        assert!(profil.ground && profil.tug_6dof && !profil.ground_cycle);
        assert_eq!(profil.stream_site, Some(("LFMX".into(), 44.06, 6.0)));
        assert_eq!((profil.month, profil.hour), (Some(9), Some(11.5)));
        assert_eq!(profil.day_class.as_deref(), Some("moyenne"));
        assert!(profil.live_weather && profil.expert);
        assert_eq!(profil.lesson.as_deref(), Some("standard"));
        assert_eq!(
            profil.graphismes,
            Some(gfx::GfxSettings::preset(gfx::Quality::High))
        );
        assert_eq!(profil.seed, Some(42));
    }

    #[test]
    fn la_position_de_fenetre_accepte_une_coordonnee_negative() {
        let args = parse(&[
            "--fenetre",
            "--sans-bordure",
            "--position",
            "-4000",
            "40",
            "--res",
            "1920x1080",
            "--pos",
            "-15",
            "30",
        ]);
        assert_eq!(args.fullscreen, Some(false));
        assert!(args.borderless);
        assert_eq!(args.win_pos, Some((-4000, 40)));
        assert_eq!(args.res, (1920, 1080));
        assert_eq!(args.lancement.pos, Some((-15.0, 30.0)));
        assert_eq!(parse(&["--position", "invalide", "40"]).win_pos, None);
    }

    #[test]
    fn lyon_accepte_un_chemin_sans_avaler_l_option_suivante() {
        let args = parse(&["--lyon", "--sol"]);
        let attendu = crate::donnees_joueur::existing("mnt");
        assert_eq!(args.lancement.lyon.as_deref(), attendu.to_str());
        assert!(args.lancement.ground);
        let args = parse(&["--lyon", "autres tuiles"]);
        assert_eq!(args.lancement.lyon.as_deref(), Some("autres tuiles"));
    }

    #[test]
    fn le_banc_conserve_ses_options_et_son_delai_de_capture() {
        let args = parse(&[
            "--bench",
            "8.5",
            "--bench-out",
            "banc.json",
            "--bench-nom",
            "corbas",
            "--bench-chaud",
            "--attendre-terrain",
            "--normales-arbres-pleines",
            "--profil",
            "--capture",
            "vue.png",
            "--capture-delai",
            "2.5",
        ]);
        assert_eq!(args.bench, Some(8.5));
        assert_eq!(args.bench_out.as_deref(), Some("banc.json"));
        assert_eq!(args.bench_name.as_deref(), Some("corbas"));
        assert!(args.bench_warm && args.wait_terrain && args.profile);
        assert!(args.full_tree_normals && !parse(&[]).full_tree_normals);
        assert_eq!(args.capture.as_deref(), Some("vue.png"));
        assert_eq!(args.capture_delay, 2.5);
        assert_eq!(parse(&["--bench", "invalide"]).bench, None);
    }

    #[test]
    fn le_cycle_complet_est_reserve_au_vol_express_ask21_par_defaut() {
        let normal = parse(&["--remorque"]);
        assert!(!normal.lancement.ground_cycle && !normal.lancement.tug_6dof);

        let express = parse(&["--vol-express"]);
        assert_eq!(express.lancement.glider_kind(), GliderKind::Ask21);
        assert_eq!(express.lancement.tow, Some(TugKind::Commodore180));
        assert!(express.lancement.ground && express.lancement.ground_cycle);
        assert!(express.lancement.tug_6dof);

        let opt_out = parse(&[SANS_CYCLE_COMPLET, "--vol-express"]);
        assert!(!opt_out.lancement.ground && !opt_out.lancement.ground_cycle);
        assert!(!opt_out.lancement.tug_6dof);

        let explicite = parse(&["--cycle-sol", "--remorqueur-6ddl"]);
        assert_eq!(explicite.lancement.tow, Some(TugKind::Commodore180));
        assert!(explicite.lancement.ground && explicite.lancement.ground_cycle);
        assert!(explicite.lancement.tug_6dof);
    }

    #[test]
    fn les_roles_lan_gardent_leur_vue_par_defaut() {
        let tug = parse(&["--rejoindre", "auto"]);
        assert_eq!(tug.view.as_deref(), Some("tug"));
        let planeur = parse(&["--rejoindre", "auto", "--role", "planeur"]);
        assert_eq!(planeur.view.as_deref(), Some("chase"));
    }
}
