//! Préparation et installation d'un vol : tout ce qui se charge avant que le simulateur tourne (relief, bâti, forêts, eau,
//! photos, cœur de simulation) est fait par `prepare`, qui peut s'exécuter dans un fil à part pendant que l'écran de
//! chargement s'affiche ; `Prepared::install` pose ensuite le résultat dans le monde Bevy, sur le fil principal.

use super::*;

/// Contexte de streaming progressif en vol (tuiles IGN 5 m & ortho).
#[derive(Resource, Default)]
pub struct StreamContext {
    pub mnt_dir: Option<std::path::PathBuf>,
    pub origin_l93: Option<(f64, f64)>,
    pub last_tile: Option<(i32, i32)>,
    pub cache_lease: Option<ign_stream::SiteLease>,
}

/// Un vol prêt à être installé : le résultat de `prepare`.
pub struct Prepared {
    args: Args,
    clock: Clock,
    bati: bati_view::BatiData,
    trees: foret_view::TreesData,
    reperes: fg_sim::fg_zone::reperes::Reperes,
    routes: Vec<fg_sim::fg_zone::sols::Route>,
    champs: Option<crate::ground_detail::CartesChamps>,
    water: eau_view::WaterData,
    terrain: TerrainSeed,
    trainer: Option<fg_sim::training::TowTrainer>,
    training_events: Option<fg_sim::training::ScriptedEvents>,
    lan: lan_play::Lan,
    gfx_settings: gfx::GfxSettings,
    gfx_auto: bool,
    views: Vec<views::ViewCfg>,
    look_start: cockpit_view::HeadLook,
    show_thermals: bool,
    hud_visible: bool,
    sun: sky::SunState,
    grass: herbe_view::GrassData,
    track_input: Option<head_track::TrackInput>,
    data_out: Option<data_out::DataOut>,
    stream: StreamContext,
    load_timing: bench::LoadTiming,
    salon: salon::SalonMode,
    assists: salon::RuntimeAssists,
    academy: salon::AcademyState,
}

/// Charge tout ce qu'il faut au vol décrit par `args`. `progress(part, texte)` signale l'avancement (0 à 1).
pub fn prepare(mut args: Args, progress: &dyn Fn(f32, &str)) -> Prepared {
    let t_prepare = std::time::Instant::now();
    // Avec `FG_CHRONO=1`, la mémoire prise à chaque étape du chargement est écrite.
    let progress = |part: f32, texte: &str| {
        if std::env::var_os("FG_CHRONO").is_some() {
            eprintln!(
                "mémoire : {:>5} Mo avant « {texte} »",
                crate::memoire::residente_mo()
            );
        }
        progress(part, texte);
    };
    progress(0.01, "Préparation du vol");
    let mut cache_lease = None;
    if let Some((ident, lat, lon)) = args.lancement.stream_site.clone() {
        let mnt = ign_stream::ensure_site(&ident, lat, lon, &progress);
        cache_lease = mnt
            .parent()
            .and_then(|base| ign_stream::pin_site(base).ok());
        if cache_lease.is_some() && ign_stream::is_cached(&ident) {
            args.lancement.lyon = Some(mnt.to_string_lossy().into_owned());
        }
    }
    toits_tuiles::NO_BC.store(args.no_bc, std::sync::atomic::Ordering::Relaxed);
    if let Some(n) = args.grid {
        terrain::set_fine_grid(n);
    }
    // Le corps rigide 6 ddl est le modèle par défaut ; `--ancien` rend le point-masse provisoire.
    let mut sc = if args.lancement.legacy {
        Scenario::demo()
    } else {
        Scenario::rigid()
    };
    // Scénario de formation : remplace le scénario de base (remorquage, vent, turbulence, faible maillon) ; ses
    // événements scriptés (largage prématuré, baisse de gaz) sont appliqués dans `advance_sim`.
    let lesson = args
        .lancement
        .lesson
        .as_deref()
        .and_then(fg_sim::training::AcademyLesson::parse);
    if let Some(l) = lesson {
        sc = l.scenario();
        sc.model = fg_sim::FlightModel::Rigid;
        eprintln!(
            "académie : {} ({})",
            l.title(),
            fg_sim::training::PreFlightChecklist::DISCLAIMER
        );
    }
    let training = args
        .lancement
        .training
        .as_deref()
        .and_then(training_scenario);
    if let Some(name) = args.lancement.training.as_deref()
        && training.is_none()
    {
        eprintln!(
            "scénario de formation inconnu : {name} (standard, vent, turbulence, rupture, largage, cable)"
        );
    }
    if let Some(ts) = training {
        let g = args.lancement.glider_kind();
        if g.is_prototype() {
            eprintln!(
                "NG-03 : appareil '{}' [PROTOTYPE] interdit en formation validée ; bascule forcée sur ASK 21.",
                g.label()
            );
            args.lancement.glider = Some("ask21".into());
        }
        sc = ts.scenario();
        sc.model = fg_sim::FlightModel::Rigid;
        eprintln!("formation : {} — {}", ts.nom(), ts.description());
    } else if let Some(kind) = args.lancement.tow {
        let on_ground = args.lancement.ground || args.lancement.ground_cycle;
        sc = Scenario {
            tow: Some(fg_sim::TowSetup {
                tug: kind,
                ground_start: on_ground,
                ground_cycle: args.lancement.ground_cycle,
                tug_6dof: args.lancement.tug_6dof,
                separation: Some(fg_sim::fg_vol::tug::SeparationConfig::default()),
                ..fg_sim::TowSetup::commodore()
            }),
            start_agl: if on_ground { 0.0 } else { 60.0 },
            ..sc
        };
        sc.model = fg_sim::FlightModel::Rigid;
    }
    if args.lancement.powered {
        sc.powered = true;
        sc.model = fg_sim::FlightModel::Rigid;
    }
    if args.lancement.assist {
        sc.difficulty = fg_sim::Difficulty::decouverte();
    }
    if args.lancement.salon {
        sc.difficulty = fg_sim::Difficulty::salon();
    } else if args.lancement.expert {
        sc.difficulty = fg_sim::Difficulty::expert();
    }
    let assists = salon::RuntimeAssists(if args.lancement.salon {
        fg_sim::difficulty::ModularAssists::salon()
    } else if args.lancement.expert {
        fg_sim::difficulty::ModularAssists::expert()
    } else if args.lancement.assist {
        fg_sim::difficulty::ModularAssists {
            tow_follow_assist: args.lancement.tow_assist,
            ..fg_sim::difficulty::ModularAssists::decouverte()
        }
    } else {
        fg_sim::difficulty::ModularAssists {
            tow_follow_assist: args.lancement.tow_assist,
            ..fg_sim::difficulty::ModularAssists::expert()
        }
    });
    let salon = if args.lancement.salon {
        salon::SalonMode::enabled(args.lancement.salon_duration_s)
    } else {
        salon::SalonMode::default()
    };
    let academy = salon::AcademyState {
        checklist: fg_sim::training::PreFlightChecklist::default(),
        lesson,
    };
    if let Some(seed) = args.lancement.seed {
        sc.seed = seed;
    }
    if let Some(agl) = args.lancement.agl {
        sc.start_agl = agl;
    }
    if let Some(p) = args.lancement.pos {
        sc.start_xy = p;
    }
    if let Some(deg) = args.lancement.heading_deg {
        // Cap boussole (0 = nord, sens horaire) vers angle du cœur (0 = est, sens trigonométrique).
        sc.start_heading = (90.0 - deg).to_radians();
    }
    if let Some(w) = args.lancement.water {
        sc.water_kg = w;
        sc.model = fg_sim::FlightModel::Rigid;
    }
    let selected_glider = args.lancement.glider_kind();
    sc.airframe = selected_glider.fiche().cellule;
    if selected_glider.ballast_max_kg() == 0 {
        sc.water_kg = 0.0;
    }
    // Pas de groupe motopropulseur sur un planeur pur, quoi que demande la ligne de commande.
    sc.powered &= sc.airframe.capacites().a_moteur();
    // L'heure demandée vaut même sans fichier de climat : elle place le soleil.
    if let Some(heure) = args.lancement.hour {
        sc.start_time = heure.clamp(0.0, 23.9) * 3600.0;
    }
    if args.lancement.month.is_some()
        || args.lancement.hour.is_some()
        || args.lancement.day_class.is_some()
        || args.lancement.climate.is_some()
    {
        use fg_sim::fg_atmo::climate::{Climate, DayClass};
        let path = args.lancement.climate.clone().unwrap_or_else(|| {
            donnees_joueur::existing("climat/era5-lyon.csv")
                .to_string_lossy()
                .into_owned()
        });
        let (month, hour) = (
            args.lancement.month.unwrap_or(7).clamp(1, 12),
            args.lancement.hour.unwrap_or(14.0),
        );
        let class = args
            .lancement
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
    if args.lancement.live_weather {
        let (lat, lon) = args
            .lancement
            .stream_site
            .as_ref()
            .map(|(_, la, lo)| (*la, *lo))
            .unwrap_or((45.654, 4.909));
        if let Some(lw) = crate::live_weather::fetch_live_weather(lat, lon) {
            eprintln!(
                "météo réelle Open-Meteo ({lat:.2}, {lon:.2}) : {}",
                lw.summary()
            );
            sc.conditions = lw.to_conditions();
        } else {
            eprintln!(
                "météo réelle indisponible (hors ligne) : conditions climatiques conservées."
            );
        }
    }
    match args.lancement.ciel.as_deref() {
        Some("orage") => sc.conditions = fg_sim::fg_atmo::Conditions::orageuse(),
        Some("tornade") => sc.conditions = fg_sim::fg_atmo::Conditions::tornadique(),
        Some(autre) => eprintln!("ciel « {autre} » inconnu : orage ou tornade"),
        None => {}
    }
    // Départ au sol sans position imposée : dans l'axe de la piste, face au vent.
    if (args.lancement.ground || args.lancement.ground_cycle)
        && args.lancement.pos.is_none()
        && args.lancement.heading_deg.unwrap_or(0.0) == 0.0
        && let Some((ident, lat, lon)) = args.lancement.stream_site.as_ref()
        && let Some((xy, cap)) =
            crate::airfield_view::depart_sur_piste(ident, (*lat, *lon), sc.conditions.wind)
    {
        sc.start_xy = xy;
        sc.start_heading = cap;
    }
    progress(0.04, "Relief du terrain (IGN)");
    // Relief : terrain d'essai, ou tuiles IGN de la région de Lyon si `--lyon` (et que les données sont là).
    let mut origin_l93: Option<(f64, f64)> = None;
    let mut sim = match &args.lancement.lyon {
        Some(dir) => match fg_sim::fg_zone::real::load_mosaic(std::path::Path::new(dir), 200.0) {
            Ok((mosaic, info)) => {
                eprintln!(
                    "relief réel : {} tuiles de {} m, altitudes {:.0} à {:.0} m, origine Lambert-93 ({:.0}, {:.0} ; 0, 0 hors de France) — sources : IGN BD ALTI, ou Terrain Tiles hors de France",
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
    // Le banc vole comme le joueur : mêmes effets d'air, sinon il mesure un autre simulateur.
    sim.set_aerology_v2(true);
    progress(0.30, "Mise en route du simulateur");
    let training_events = training.map(|t| t.evenements());
    let trainer = if args.lancement.tug_pilot {
        sc.tow.as_ref().map(fg_sim::training::TowTrainer::pour)
    } else {
        None
    };
    let mut clock = Clock::from_sim(sc, sim);
    if args.lancement.tug_pilot {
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
        let c = if args.lancement.powered && snap.power.is_some() {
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

    // Site mondial : repère local d'origine (0, 0), sans BD TOPO ni BD ORTHO.
    let hors_france = origin_l93 == Some((0.0, 0.0));
    progress(0.42, "Bâtiments (BD TOPO)");
    let ground = clock.sim.ground.clone();
    // Photos aériennes : avec `--lyon`, si le dossier `data/ortho` est là (sinon couleurs procédurales).
    // Bâtiments (BD TOPO) : avec `--lyon`, si `data/bati` est là. `--sans-bati` les coupe.
    let bati = args
        .lancement
        .lyon
        .as_ref()
        .filter(|_| !args.no_buildings)
        .and_then(|dir| {
            let dir = std::path::Path::new(dir).with_file_name("bati");
            match fg_sim::fg_zone::bati::load_dir(&dir) {
                Ok((mut b, info)) => {
                    eprintln!(
                        "bâti : {} bâtiments ({} doublons écartés) — source : IGN, BD TOPO",
                        info.buildings, info.duplicates
                    );
                    // Les hangars relevés d'une fiche d'aérodrome remplacent les blocs de la BD TOPO.
                    if let Some((ident, lat, lon)) = args.lancement.stream_site.as_ref()
                        && let Some(fiche) = crate::aerodrome::charger(ident)
                    {
                        let couvert = fiche.couvert((*lat, *lon));
                        b.retain(|bat| {
                            let [x, y] = fg_sim::fg_zone::bati::centroid(&bat.footprint);
                            !couvert.contient((x, y))
                        });
                    }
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
                    // Hors de France il n'existe pas de BD TOPO : rien à signaler.
                    if !hors_france {
                        eprintln!("bâti indisponible ({e}). Lancer tools\\telecharger-bati.ps1.");
                    }
                    None
                }
            }
        });
    // Repères (haies, murs, éoliennes, antennes, clochers, lignes) : dossiers voisins de `data/mnt`, facultatifs.
    let mut reperes = args
        .lancement
        .lyon
        .as_ref()
        .and_then(|dir| std::path::Path::new(dir).parent())
        .map(fg_sim::fg_zone::reperes::charger)
        .unwrap_or_default();
    // Jardins autour des maisons : limites réelles du cadastre (`data/cadastre`), closes par des murets, des grillages ou des
    // haies, avec leurs arbustes.
    let jardins = args
        .lancement
        .lyon
        .as_ref()
        .and_then(|dir| std::path::Path::new(dir).parent())
        .zip(bati.as_ref())
        .map(|(base, b)| {
            use fg_sim::fg_zone::cadastre;
            let parcelles = cadastre::charger(&base.join(cadastre::DOSSIER));
            let emprises: Vec<&[[f64; 2]]> = b.buildings.iter().map(|x| &x.footprint[..]).collect();
            cadastre::jardins(&parcelles, &emprises)
        })
        .unwrap_or_default();
    ajouter_jardins(&mut reperes, jardins);
    // Routes du secteur (`data/routes-secteur`), dessinées autour de la caméra ; facultatives.
    let routes = args
        .lancement
        .lyon
        .as_ref()
        .and_then(|dir| std::path::Path::new(dir).parent())
        .and_then(|base| {
            use fg_sim::fg_zone::sols;
            sols::routes(&base.join(sols::DOSSIER_ROUTES)).ok()
        })
        .unwrap_or_default();
    // Champs du registre parcellaire : dossier `data/parcelles`, facultatif lui aussi.
    let parcelles = args
        .lancement
        .lyon
        .as_ref()
        .and_then(|dir| std::path::Path::new(dir).parent())
        .map(|base| fg_sim::fg_zone::parcelles::charger(&base.join("parcelles")))
        .unwrap_or_default();
    progress(0.58, "Forêts et végétation");
    // Canopée mesurée (hauteur des arbres) : `data/mnh-5m`, lue à la demande ; `--sans-canopee` la coupe.
    let canopy = load_canopy(&args, origin_l93);
    // Arbres (zones de végétation de la BD TOPO) : avec `--lyon`, si `data/vegetation` est là. `--sans-arbres` les coupe.
    let trees = args
        .lancement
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
                    let mut data = foret_view::TreesData::new(
                        f,
                        args.tree_radius.unwrap_or(foret_view::DEFAULT_RADIUS),
                    );
                    data.detail_radius =
                        args.tree_detail_radius.unwrap_or(foret_view::DETAIL_RADIUS);
                    data.canopy = canopy.clone();
                    Some(data)
                }
                Err(e) => {
                    if !hors_france {
                        eprintln!(
                            "végétation indisponible ({e}). Lancer tools\\telecharger-sols.ps1."
                        );
                    }
                    None
                }
            }
        });
    progress(0.68, "Plans d'eau et rivières");
    // Eau (plans d'eau et cours d'eau de la BD TOPO) : avec `--lyon`, si `data/eau` ou `data/cours_eau` sont là.
    let water = args
        .lancement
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
    progress(0.76, "Photographies aériennes");
    let ortho = args.lancement.lyon.as_ref().and_then(|dir| {
        let dir = std::path::Path::new(dir).with_file_name("ortho");
        match ortho::Ortho::load(&dir) {
            Ok(mut o) => {
                o.compress = !args.no_bc;
                eprintln!(
                    "photos aériennes : {} tuiles indexées, décodées à la demande (cache de 160 Mo au plus) — source : {}",
                    o.len(),
                    if hors_france {
                        "Sentinel-2 cloudless 2016 (EOX) ou teintes de repli"
                    } else {
                        "IGN, BD ORTHO"
                    }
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
    let champs = crate::ground_detail::cuire_champs(&parcelles);
    // Occupation du sol (forêts, eau, bâti de la BD TOPO) : les thermiques naissent mieux sur un village que sur un
    // étang. Sans ces données, rien ne change.
    if bati.is_some() || trees.is_some() || water.is_some() || champs.is_some() {
        let mut occupation = fg_sim::fg_zone::occupation::Occupation::new(
            6_400.0,
            trees.as_ref().map_or(&[], |t| &t.forests[..]),
            water.as_ref().map_or(&[], |w| &w.ponds[..]),
            water.as_ref().map_or(&[], |w| &w.rivers[..]),
            bati.as_ref().map_or(&[], |b| &b.buildings[..]),
        );
        if let Some(c) = champs.as_ref() {
            occupation = occupation
                .avec_cultures(&c.grossiere, args.lancement.month.unwrap_or(7).clamp(1, 12));
        }
        clock.sim.atmo.surface = Some(Arc::new(occupation));
    }
    progress(0.88, "Ombres du paysage");
    let seed = sc.seed;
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
    let track_input = args.head_track.and_then(head_track::TrackInput::open);
    let data_out = if args.nmea.is_some() || args.igc.is_some() {
        data_out::DataOut::open(
            args.nmea
                .as_ref()
                .map(|t| t.as_deref().unwrap_or(data_out::DEFAULT_NMEA)),
            args.igc.as_ref().map(|d| d.as_deref().unwrap_or("traces")),
            origin_l93,
            args.lancement
                .stream_site
                .as_ref()
                .filter(|(_, lat, lon)| !monde_stream::couvert_par_ign(*lat, *lon))
                .map(|(_, lat, lon)| (*lat, *lon)),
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
    let show_thermals = args.show_thermals || assists.0.show_trajectory_thermals;
    // Réglages graphiques : fichier, puis options de la ligne de commande ; sans les deux, choix d'après la carte graphique.
    let mut gfx_settings =
        args.lancement.graphismes.clone().unwrap_or_else(|| {
            gfx::GfxSettings::load(gfx::GfxSettings::preset(gfx::Quality::Medium))
        });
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
    // Les options de la ligne de commande priment sur le fichier de réglages.
    if let Some(d) = args.grass_density {
        gfx_settings.herbe_densite = d.clamp(0.0, 400.0);
    }
    if let Some(r) = args.bati_detail_radius {
        gfx_settings.batiments_detail = r;
    }
    let gfx_auto = !std::path::Path::new(gfx::CONFIG_FILE).exists()
        && args.lancement.graphismes.is_none()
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
            trees.as_ref().map_or_else(Default::default, |t| {
                fg_sim::fg_zone::vegetation::forest_grid(&t.forests, casters::CELL)
            }),
        )
        .map(|c| Arc::new(c.with_canopy(canopy.clone())))
    };
    progress(0.97, "Position du soleil");
    // Soleil initial : mois et heure de la partie (heure de départ du scénario).
    let (sun_lat, sun_lon) = sky::site_solaire(&args);
    let sun = sky::SunState::at(
        args.lancement.month.unwrap_or(7),
        clock.cur.time / 3600.0,
        sun_lat,
        sun_lon,
    );
    progress(1.0, "Prêt");
    let stream_mnt = args.lancement.lyon.as_ref().map(std::path::PathBuf::from);
    let bench_site = args
        .lancement
        .stream_site
        .as_ref()
        .map(|(id, _, _)| id.clone())
        .or_else(|| args.lancement.lyon.clone())
        .unwrap_or_else(|| "defaut".to_string());
    let haies = if args.no_trees {
        Vec::new()
    } else {
        reperes.haies.clone()
    };
    Prepared {
        args,
        clock,
        bati: bati
            .unwrap_or_else(|| bati_view::BatiData::new(Vec::new(), bati_view::DEFAULT_RADIUS)),
        trees: trees
            .unwrap_or_else(|| foret_view::TreesData::new(Vec::new(), foret_view::DEFAULT_RADIUS))
            .avec_haies(haies),
        reperes,
        routes,
        champs,
        water: water.unwrap_or_else(|| {
            eau_view::WaterData::new(Vec::new(), Vec::new(), eau_view::DEFAULT_RADIUS)
        }),
        terrain: TerrainSeed {
            ground,
            seed,
            casters,
            ortho,
        },
        trainer,
        training_events,
        lan,
        gfx_settings,
        gfx_auto,
        views,
        look_start,
        show_thermals,
        hud_visible,
        sun,
        grass: herbe_view::GrassData {
            radius: grass_radius,
            density: grass_density,
            portee: 1.0,
            wind: grass_wind,
        },
        track_input,
        data_out,
        stream: StreamContext {
            mnt_dir: stream_mnt,
            origin_l93,
            last_tile: None,
            cache_lease,
        },
        load_timing: bench::LoadTiming {
            prepare_ms: t_prepare.elapsed().as_secs_f64() * 1000.0,
            seed: sc.seed,
            glider: selected_glider.code().to_string(),
            site: bench_site,
            ..Default::default()
        },
        salon,
        assists,
        academy,
    }
}

impl Prepared {
    /// Pose les ressources du vol dans le monde ; les systèmes d'entrée dans l'état `Flight` y construisent ensuite la scène.
    pub fn install(self, world: &mut World) {
        if let Some(t) = self.track_input {
            world.insert_resource(t);
        }
        if let Some(d) = self.data_out {
            world.insert_resource(d);
        }
        world.insert_resource(ClearColor(scene::SKY));
        let adaptive_budget = self
            .args
            .adaptive_fps
            .map_or_else(gfx::AdaptiveBudget::default, gfx::AdaptiveBudget::enabled);
        // Un vol qui commence en l'air commence train rentré (sans effet sur un train fixe).
        let gear_up = f64::from(u8::from(self.clock.cur.agl > 30.0));
        world.insert_resource(self.clock);
        world.insert_resource(bilan::FlightStats::default());
        world.insert_resource(crate::retour_view::RetourVol::default());
        let mois = self.args.lancement.month.unwrap_or(7).clamp(1, 12);
        world.insert_resource(self.args);
        world.insert_resource(RenderOrigin::default());
        world.insert_resource(CameraSim::default());
        world.insert_resource(Stick {
            gear_up,
            ..Stick::default()
        });
        world.insert_resource(hud::HudState::new(self.hud_visible));
        world.insert_resource(scene::CamMode::default());
        world.insert_resource(self.bati);
        world.insert_resource(reperes_view::ReperesData(self.reperes));
        world.insert_resource(crate::routes_view::RoutesData(self.routes));
        if let Some(cartes) = self.champs {
            eprintln!("champs : {} parcelles, mois {mois}", cartes.nombre);
            let champs = crate::ground_detail::installer_champs(
                cartes,
                mois,
                &mut world.resource_mut::<Assets<Image>>(),
            );
            world.insert_resource(champs);
        }
        world.insert_resource(TowTraining(self.trainer));
        world.insert_resource(self.lan);
        world.insert_resource(self.gfx_settings);
        world.insert_resource(views::Views(self.views));
        world.insert_resource(cockpit_view::Head::load());
        world.insert_resource(cockpit_view::CockpitSeat::default());
        world.insert_resource(crate::Instruments::default());
        world.insert_resource(self.look_start);
        world.insert_resource(head_track::HeadTrack::default());
        world.insert_resource(tow_feel::TowFeel::default());
        world.insert_resource(ressenti::Ressenti::default());
        world.insert_resource(cockpit_view::Parts::default());
        world.insert_resource(gfx::GfxAuto(self.gfx_auto));
        world.insert_resource(adaptive_budget);
        world.insert_resource(atmo_view::AtmoOverlay {
            on: self.show_thermals,
        });
        world.insert_resource(self.sun);
        world.insert_resource(self.stream);
        world.insert_resource(TrainingEvents(self.training_events));
        world.insert_resource(self.grass);
        world.insert_resource(self.water);
        world.insert_resource(self.trees);
        world.insert_resource(self.terrain);
        world.insert_resource(self.salon);
        world.insert_resource(self.assists);
        world.insert_resource(self.academy);
        let mut timing = self.load_timing;
        timing.flight_enter = Some(std::time::Instant::now());
        world.insert_resource(timing);
    }
}

/// Entités du vol sans `Transform` (sons) : détruites avec les autres en quittant l'état `Flight`.
#[derive(Component)]
pub struct FlightEntity;

/// Entités qui existaient avant la construction de la scène (fenêtre, moniteurs, manettes…) : on n'y touche pas.
#[derive(Resource, Default)]
pub struct Baseline(std::collections::HashSet<Entity>);

/// Première étape de l'entrée en vol : note les entités déjà présentes.
pub fn mark_baseline(world: &mut World) {
    let set = world.iter_entities().map(|e| e.id()).collect();
    world.insert_resource(Baseline(set));
}

/// Sortie du vol (retour au menu) : détruit tout ce que la scène a créé et libère les gros jeux de données ; l'entrée en vol
/// suivante repart d'une scène neuve.
pub fn teardown(world: &mut World) {
    let base = world.remove_resource::<Baseline>().unwrap_or_default();
    let doomed: Vec<Entity> = world
        .iter_entities()
        .filter(|e| {
            !base.0.contains(&e.id())
                && (e.contains::<Transform>()
                    || e.contains::<Node>()
                    || e.contains::<FlightEntity>())
        })
        .map(|e| e.id())
        .collect();
    let n = doomed.len();
    for e in doomed {
        if let Ok(em) = world.get_entity_mut(e) {
            em.despawn();
        }
    }
    if let Some(mut fumees) = world.get_resource_mut::<crate::fumee::Fumees>() {
        fumees.oublier();
    }
    world.remove_resource::<Clock>();
    world.remove_resource::<crate::Instruments>();
    world.remove_resource::<fai_task::FaiTask>();
    world.remove_resource::<lx9000::Lx9000Screen>();
    world.remove_resource::<StreamContext>();
    world.remove_resource::<TerrainSeed>();
    world.remove_resource::<terrain::Terrain>();
    world.remove_resource::<bati_view::BatiData>();
    world.remove_resource::<reperes_view::ReperesData>();
    world.remove_resource::<reperes_view::Clotures>();
    world.remove_resource::<crate::routes_view::RoutesData>();
    world.remove_resource::<crate::routes_view::Chaussees>();
    world.remove_resource::<crate::retour_view::RetourVol>();
    world.remove_resource::<crate::ground_detail::Champs>();
    world.remove_resource::<foret_view::TreesData>();
    world.remove_resource::<eau_view::WaterData>();
    world.remove_resource::<chargement::FlightIntro>();
    world.remove_resource::<salon::SalonMode>();
    world.remove_resource::<salon::RuntimeAssists>();
    world.remove_resource::<salon::AcademyState>();
    world.remove_resource::<gfx::AdaptiveBudget>();
    eprintln!("vol : {n} entités retirées, retour au menu");
}

/// Canopée mesurée de l'IGN (MNH LiDAR HD à 5 m, `tools/telecharger-mnt.ps1 -Couche IGNF_LIDAR-HD_MNH_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93
/// -Maille 5 -Dossier data/mnh-5m`) lue à la demande ; hors des tuiles présentes, « pas de donnée » (NaN) : les arbres gardent
/// leur hauteur d'essai. `None` sans le dossier, avec `--sans-canopee` ou si l'origine ne correspond pas au relief.
fn load_canopy(
    args: &Args,
    origin: Option<(f64, f64)>,
) -> Option<Arc<dyn fg_sim::fg_base::Ground>> {
    if args.no_canopy {
        return None;
    }
    let dir = args
        .lancement
        .lyon
        .as_deref()
        .map(|d| std::path::Path::new(d).with_file_name("mnh-5m"))
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| std::path::PathBuf::from("data/mnh-5m"));
    if !dir.is_dir() {
        return None;
    }
    match fg_sim::fg_zone::real::load_mosaic_lazy(
        &dir,
        Arc::new(fg_sim::fg_zone::real::NoDataGround),
        256,
    ) {
        Ok((m, info)) if Some(info.origin_l93) == origin => {
            eprintln!(
                "canopée : {} tuiles de {} m (MNH LiDAR HD), hauteur des arbres mesurée — source : IGN",
                info.tiles, info.cell
            );
            Some(Arc::new(m))
        }
        Ok(_) => {
            eprintln!("canopée ignorée : origine Lambert-93 différente du relief.");
            None
        }
        Err(e) => {
            eprintln!("canopée indisponible ({e}) : hauteurs d'arbres d'essai.");
            None
        }
    }
}

/// Jalon chronométré de la construction de la scène : avec `FG_CHRONO=1`, écrit le temps écoulé depuis l'entrée en vol.
/// Sert à trouver ce qui bloque l'écran de chargement.
pub fn stamp(label: &'static str) -> impl FnMut() {
    use std::sync::OnceLock;
    static T0: OnceLock<std::time::Instant> = OnceLock::new();
    move || {
        if std::env::var_os("FG_CHRONO").is_some() {
            let t0 = T0.get_or_init(std::time::Instant::now);
            eprintln!(
                "chrono : {:>7.2} s  {:>5} Mo  {label}",
                t0.elapsed().as_secs_f32(),
                crate::memoire::residente_mo()
            );
        }
    }
}

/// Range les jardins avec les repères : murets et grillages avec les murs, haies et arbustes avec les haies plantées.
fn ajouter_jardins(
    reperes: &mut fg_sim::fg_zone::reperes::Reperes,
    jardins: fg_sim::fg_zone::cadastre::Jardins,
) {
    use fg_sim::fg_zone::cadastre::GenreCloture;
    use fg_sim::fg_zone::reperes::{GenreMur, Haie, Mur};
    let mut planter = |ligne: Vec<[f64; 2]>, hauteur: f64, largeur: f64| {
        reperes.haies.push(Haie {
            id: format!("jardin#{}", reperes.haies.len()),
            ligne,
            hauteur,
            largeur,
        });
    };
    for a in &jardins.arbustes {
        planter(
            vec![[a.x, a.y], [a.x + 0.9, a.y]],
            a.hauteur,
            0.8 * a.hauteur,
        );
    }
    reperes.voitures = jardins.voitures;
    for c in &jardins.clotures {
        let genre = match c.genre {
            GenreCloture::Haie => {
                planter(vec![c.a, c.b], 1.5, 1.6);
                continue;
            }
            GenreCloture::Muret => GenreMur::Muret,
            GenreCloture::Grillage => GenreMur::Grillage,
        };
        reperes.murs.push(Mur {
            genre,
            ligne: vec![c.a, c.b],
        });
    }
}
