# flight-glider (nom provisoire : Gliderium)

Simulateur de vol à voile **nouvelle génération** développé et dirigé par **AstroQuestStudio**, en **Rust** et **Bevy**, à destination de la communauté vélivole ouverte (clubs, écoles, associations dont IPSA Flight, salons et passionnés). Voir [GOVERNANCE.md](GOVERNANCE.md) et [docs/NEXT-GENERATION.md](docs/NEXT-GENERATION.md).
Ambition : dépasser Condor sur le **réalisme** et les **graphismes**, tout en tournant sur un PC modeste. Cible : Windows.

## Installer et jouer

1. Sur Windows, récupérez l’installateur dans les [versions de Flight Glider](https://github.com/AstroQuestStudio/flight-glider/releases) dès qu’une version est disponible.
2. Ouvrez l’installateur, puis lancez **Flight Glider** depuis le menu Démarrer. Avec le ZIP portable, extrayez le dossier et ouvrez **FlightGlider.exe**.
3. Cliquez sur **Vol express**, puis sur **Télécharger et voler**. Gardez Internet pendant ce premier téléchargement de Corbas.

> **Honnêteté d'abord.** Tout ce qui est chiffré ici est **mesuré ou sourcé**. Ce qui est provisoire est dit « provisoire », ce qui n'est pas vérifié est dit « NON VÉRIFIÉ ». Aucune comparaison avec Condor n'a encore été mesurée : on ne prétend donc pas faire mieux, on le **démontrera**.

![Remorquage au-dessus de Lyon-Sud, 01/12/2026 : cumulus à bourgeons, bâti 3D texturé, plans d'eau, relief et photos de l'IGN](docs/images/81-accueil-01-12.jpg)

*Capture du simulateur du 01/12/2026 (`--nuages-vol --rayon-detail-bati 900`, remorquage à 170 m au-dessus de Lyon-Sud). Relief (BD ALTI à 25 m, voir la correction plus bas), photos et bâtiments : IGN (BD ORTHO, BD TOPO, Licence Ouverte) ; textures d'enduit et d'ardoise : ambientCG (CC0). Planeur et remorqueur : maillages procéduraux provisoires. Les nuages volumétriques sont une option, pas le défaut.*

*L'ancienne image d'accueil (30/11) reste dans [`docs/images/00-accueil-remorquage-lyon-sud.jpg`](docs/images/00-accueil-remorquage-lyon-sud.jpg).*

| | | |
|---|---|---|
| ![Menu principal](docs/images/89-menu-accueil.jpg) | ![Briefing avant le vol](docs/images/93-menu-briefing.jpg) | ![HUD en vol](docs/images/95-hud-v2-remorquage.jpg) |
| **Menu** | **Briefing, « Prêt à voler »** | **HUD en vol** |

### Flight Glider Next Generation — 08/12/2026 (dépôt public `GPL-3.0-or-later`, PRs #244 à #254)

| | |
|---|---|
| ![Menu principal verre dépoli UiMaterial & Hangar 3D interactif en direct](docs/images/121-menu-verre-hangar-3d.jpg) | ![Globe 3D France IGN satellite & filtres régionaux en verre dépoli](docs/images/125-globe-3d-france-verre.jpg) |
| **Accueil UI verre dépoli `UiMaterial` & Hangar 3D en direct** (NG-32, PR #249) | **Globe France 3D satellite IGN (`57` terrains, cache 80 Go LRU)** (NG-25, PR #253) |
| ![Cockpit ASK 21 avec IBL cubemap HDR, cadrans Winter et LX9000](docs/images/122-cockpit-pbr-ibl.jpg) | ![DG-101G Blender .glb PBR en remorqué derrière le Robin DR400-180R](docs/images/123-flotte-glb-dr400-remorque.jpg) |
| **Cockpit ASK 21 (`EnvironmentMapLight` HDR, ombres 0,12 m, LX9000)** (NG-31, PR #250) | **Flotte Blender 5.3 `.glb` PBR (`DG-101G` + `DR400-180R`) & IBL ciel alpin** (NG-22, PR #251) |

![Aérodrome vivant de Lyon-Corbas LFHJ : piste, hangar ouvert, planeurs parqués, remorques et trafic IA](docs/images/124-aerodrome-vivant-corbas.jpg)
*Aérodrome vivant de Lyon-Corbas (`LFHJ`) : hangar ouvert, planeurs parqués avec gouvernes, 4 remorques, véhicule de piste, manche à air au vent réel et trafic IA local en circuit séparé (NG-30, PR #253).*

- **UI Nouvelle Génération Bevy 0.20 (`NG-32`)** (`ui_glass.rs`, `ui_glass.wesl`, `menu.rs`, `hangar_3d.rs`) : panneaux verre dépoli GPU (`UiMaterial` SDF) et ombres portées `BoxShadow`, observers de picking Bevy 0.20 (`PointerOver`/`PointerOut`/`PointerClick`), Hangar 3D interactif dès l'écran d'accueil avec fiche polaire temps réel (`VOL EXPRESS`, `MODE SALON`, `ACADÉMIE`).
- **Rendu PBR & Sillage (`NG-31`)** (`env_lighting.rs`, `vortex_view.rs`, `scene.rs`, `herbe_view.rs`, `eau_surface.wesl`) : cubemap HDR `EnvironmentMapLight` statique pré-filtrée sur CPU (0 ms de passe compute récurrente sur GPU), cascade d'ombre cockpit serrée (`minimum_distance: 0,12 m`, `first_cascade_far_bound: 14 m`), rubans 3D alpha-fondus aux saumons et couchement radial de l'herbe au souffle d'hélice.
- **Flotte Blender 5.3 `.glb` CC0-1.0 & SDK (`NG-22` / `NG-33`)** (`tools/blender/build_fleet_glb.py`, `glb_aircraft.rs`, `assets/aircraft/*/aircraft.toml`) : 5 modèles PBR loftés (`dg101g.glb`, `asw20.glb`, `discus2c.glb`, `ash31mi.glb`, `dr400_180r.glb`) à gouvernes articulées + ASK 21 de référence (`ask21.ac`) ; 109 assets audités SHA-256 à **0 quarantaine** (`audit_assets.py --check`, `validate_aircraft.py` 6/6).
- **Radio VHF FR hors ligne & Aérologie/Sillage (`NG-18` / `NG-23`)** (`fg-avionique/src/radio_fr.rs`, `radio_audio.rs`, `vario_audio.rs`, `fg-atmo/src/wake.rs`, `fg-sim/src/lib.rs`) : phraséologie auto-info FR (`123.500`/`118.150`/`121.250` MHz), PTT `P`, squelch passe-bande sans allocation et bandeau HUD ; sillage tourbillonnaire Burnham-Hallock + souffle d'hélice du remorqueur, gradient de vent logarithmique et effet de sol Prandtl ; sons aérofreins/buffeting/roulage.
- **Aérodromes vivants & Streaming LRU (`NG-25` / `NG-30`)** (`airfield_view.rs`, `ign_stream.rs`) : raquettes de demi-tour, rangées de remorques, trafic IA local à séparation verticale sur Corbas et Saint-Auban (`LFMX`) et éviction LRU bornée sous quota (`80 Go`).
- **Mesures `--release` (`Intel(R) Iris(R) Xe Graphics`, `Vulkan`, `1280×720`, graine `20261207`)** (`docs/mesures/banc-ng-09.md`) :
  - `corbas-sol-froid` (moyen + SMAA haut) : **101,9 i/s** (`9,81 ms`, 1 % min `47,2 i/s`)
  - `corbas-sol-chaud` (moyen + SMAA haut) : **99,8 i/s** (`10,02 ms`, 1 % min `39,0 i/s`)
  - `corbas-vol-eleve` (élevé + TAA + PCSS) : **63,7 i/s** (`15,70 ms`)
  - `proc-vol-leger` (léger + SMAA moyen) : **129,7 i/s** (`7,71 ms`, 1 % min `45,7 i/s`)

### Ce qui a changé le 06/12/2026 (tout est dans `main`)

#### Phase 3 — Menu Zéro Latence, Hangar 3D DG-500 22m, Pilote Animé, Aérodromes Réels France & Streaming FS2024 (PRs #215 à #220)

| | |
|---|---|
#### Phase 4 — Vrais Cockpits 3D, Remorqueur WT9, Aérodromes 3D & 87 i/s sur Iris Xe (PRs #222 à #227)

| | |
|---|---|
| ![Cockpit 3D réel FlightGear ASK-21 avec cadrans Winter et fil de laine à 88 i/s](docs/images/118-cockpit-3d-winter.jpg) | ![ASK-21 réel en remorquage derrière le WT9 Dynamic à 89 i/s](docs/images/119-remorqueur-wt9-3d.jpg) |
| **Cockpit 3D réel (`interior.ac`, `panelF.ac`, cadrans Winter) à 88 i/s** (PR #223) | **Remorqueur WT9 Dynamic (`wt9_dynamic.ac`) & `ask21.ac` à 89 i/s** (PR #223) |

- **PR #222 — Vrais planeurs 3D open-source (parseur AC3D pur Rust)** (`ac3d.rs`, `assets/models/planeurs/`, `scene.rs`, `hangar_3d.rs`) : chargement de vrais maillages FlightGear GPLv2+ (`FGMEMBERS/DG-101G`, `FGMEMBERS/asw20`, `viktorradnai/flightgear-ask21`) avec séparation fuselage/livrée/cockpit/verrière en vol et dans le Hangar 3D.
- **PR #223 — Cockpits 3D réels, Cadrans Winter, Wing-Flex & Remorqueur WT9 Dynamic** (`ac3d.rs`, `cockpit_view.rs`, `tow_view.rs`, `scene.rs`) : intégration de `interior.ac`, `panelF.ac`, `winter-4110.ac`, `winter-vario-5stv5.ac`, `winter-asi-6221.ac`, `ball.ac`, `57mm_compass.ac`, `wool-thread.ac` et `wt9_dynamic.ac` avec flexion parabolique des ailes `.ac` (`apply_wing_flex`).
- **PR #224 — Aérodromes 3D vivants** (`airfield_view.rs`) : marquages peints sur piste revêtue (axe central discontinu, peignes de seuil), hangar principal ouvert côté piste, 3 vrais planeurs `.ac` parqués et véhicule de piste jaune.
- **PR #225 — Optimisation FPS GPU (87 i/s en `--release` sur Iris Xe)** (`terrain.rs`, `gfx.rs`) : `NotShadowCaster` sur les anneaux terrain lointains (`level >= 2`) et shadow map PCSS à `2048 px`, faisant passer `per_view_shadow_pass` de `6,15 ms` à `1,48 ms` (87 i/s mesurés sur 1 306 images).
- **PR #226 — Hangar 3D interactif (orbite & zoom souris)** (`hangar_3d.rs`, `menu.rs`) : rotation libre à la souris et zoom à la molette dans le Hangar 3D.

| ![DG-500 / 22m (modèle 3D réel FlightGear AC3D) en vol avec arbres corrigés](docs/images/117-vrais-planeurs-3d-github.jpg) | ![DG-500 / 22m en vol à Saint-Auban LFMX avec piste réelle 3D, guidage débutant et forêts texturées](docs/images/116-dg500-22m-saint-auban-piste-3d.jpg) |
| **Vrais planeurs 3D GitHub (`dg101g.ac`, `asw20.ac`, `ask21.ac`) & arbres corrigés** (PRs #221–#222) | **DG-500 / 22m, piste réelle 3D & guidage débutant à Saint-Auban `LFMX`** (PRs #216–#220) |

- **PR #221 — Arbres verts au premier plan** (`trees.wesl`, `trees_view.rs`) : normalisation de la teinte de sommet et UVs planaires de canopée pour supprimer l'assombrissement des houppiers proches.

- **PR #215 — Menu zéro latence souris & Carrousel 17 scènes HD** (`main.rs`, `menu.rs`) : passage en `PresentMode::AutoNoVsync` pour supprimer la latence du pointeur souris dans l'UI, survol instantané sans écritures redondantes et 17 scènes HD dans le carrousel d'accueil (`assets/menu/scene6..15.jpg`).
- **PR #216 — Hangar 3D interactif, DG-500 / 22m, livrées & ballast eau** (`hangar_3d.rs`, `menu_data.rs`, `menu.rs`, `scene.rs`) : ajout du `DG-500 / 22m` (biplace perf), du sélecteur de livrée (`Compétition Rouge`, `Alpin Bleu`, `École Orange`, `Carbone & Argent`) et de ballast eau (`0 / 80 / 160 L`), avec vue Hangar 3D interactive dans `Screen::Vol`.
- **PR #217 — Pilote 3D animé en cockpit & double à-coup de largage** (`cockpit_view.rs`) : avant-bras et mains articulés du pilote suivant le manche, les aérofreins et la poignée jaune de largage avec séquence réaliste à deux à-coups de confirmation (`release_tug_curve`).
- **PR #218 — Pistes réelles OurAirports & Aérodromes 3D France** (`assets/carte/pistes_fr.csv`, `airfield_view.rs`) : extraction de 47 pistes réelles françaises (orientations, dimensions, surface asphalte/herbe) avec piste segmentée suivant le relief, balises, hangar vélivole, tour de contrôle, manche à air et planeurs parqués.
- **PR #219 — Streaming asynchrone type FS2024** (`ign_stream.rs`, `main.rs`) : pool persistant de 4 workers (`StreamScheduler`) avec file priorisée sur la trajectoire avant du planeur (`prefetch_ahead`) pour `mnt-5m`, `ortho-detail` (0,5 m/px) et `ortho`.

#### Phase 2 — Zéro Pop-in Arbres, Ombres PCSS, Aide Débutant, Multi-Planeurs & Météo Live (PRs #208 à #214)

| | |
|---|---|
| ![Phase 2 : forêts texturées sans pop-in, ASH 31 Mi avec wing flex, relief 5 m, ortho 0,5 m/px et guidage débutant](docs/images/115-alpes-phase2-arbres-pcss.jpg) | ![Saint-Auban LFMX : vue précédente avant Phase 2 pour comparaison](docs/images/114-alpes-saint-auban-fai.jpg) |
| **Après Phase 2 — Forêts texturées sans pop-in, ASH 31 Mi, ombres PCSS & guidage débutant** (PRs #208–#214) | **Avant Phase 2 — État Phase 1 à Saint-Auban `LFMX`** (PR #206) |

- **PR #208 — Relief 5 m & Ortho 0,5 m/px partout en France + Globe 3D Satellite** (`main.rs`, `session.rs`, `ign_stream.rs`, `globe_3d.rs`, `menu.rs`) : correction de `fine_relief_over` et `load_canopy` sur `data/cache/<ident>/mnt-5m`, streaming et préchargement `ortho-detail` (0,5 m/px), et Globe 3D France (220×220) texturé par l'orthophoto IGN HD avec aperçu piste/météo.
- **PR #209 — Fin du pop-in des arbres & Canopée texturée** (`trees.wesl`, `trees_view.rs`, `main.rs`) : fondu progressif par tramage stochastique jusqu'à 3,4 km, imposteurs lointains, cartes 2D croisées et textures `foret_feuillus_canopee.jpg` / `foret_coniferes_canopee.jpg` selon l'altitude.
- **PR #210 — HUD clair, conjugaison irréprochable & Guidage débutant** (`hud.rs`, `atmo_view.rs`) : suppression des libellés contradictoires (`câble LARGUÉ · L larguer`), phrases complètes bien conjuguées et assistant contextuel (`beginner_guidance` : train, spirale, approche, cap vers thermique ou point de virage FAI) + cercles thermiques affinés.
- **PR #211 — Ombres douces PCSS & Toits industriels PBR** (`Cargo.toml`, `scene.rs`, `bati_view.rs`, `toits_tuiles.wesl`) : activation de `experimental_pbr_pcss` (`soft_shadow_size: Some(2.0)`), 4 cascades jusqu'à 1,1 km (recouvrement 35 %) et texturation gravillons/membrane 4×8 m des toits plats.
- **PR #212 — Terrain unifié & Ombres de nuages synchronisées** (`terrain.rs`, `ground_detail.rs`, `ground_detail.wesl`, `cloud_vol.wesl`) : `ARRAY_SIDES` étendu à `64..=2048` px (`MAX_ARRAYS = 64`), dérive des ombres de nuages synchronisée avec le vent réel et raymarching optimisé au-delà de 18 km.
- **PR #213 — Multi-Planeurs, Wing Flex, LX9000 interactif & Météo Live** (`live_weather.rs`, `menu_data.rs`, `menu.rs`, `scene.rs`, `lx9000.rs`) : choix `Discus-2c`, `ASH 31 Mi`, `ASK 21`, flexion des ailes sous facteur de charge, aérofreins et train animés, zoom LX9000 (`[` / `]`) et météo réelle Open-Meteo (`--meteo-live`).
- **PR #214 — Vitrine Phase 2 & correction finale shader arbres** (`trees.wesl`, `README.md`, `TODO.md`).

#### Journal d'évolution — France 3D, Streaming HD, Cockpit LX9000 & Circuits FAI (PRs #199 à #206)

| | |
|---|---|
| ![Globe 3D France interactif, 55 aérodromes et packs régions](docs/images/113-globe-3d-france.jpg) | ![Saint-Auban LFMX en direct : Alpes du Sud, BD TOPO, rues de cumulus et circuit FAI](docs/images/114-alpes-saint-auban-fai.jpg) |
| **Globe 3D France, 55 aérodromes & Packs Régions (80 Go)** (PR #200) | **Saint-Auban `LFMX` en streaming HD, BD TOPO, rues de cumulus & circuit FAI** (PRs #201–#205) |

- **PR #199 — Feuille de route « France 3D & Qualité 2026 »** (`TODO.md`) : suivi complet des piliers A à E.
- **PR #200 — Globe 3D France interactif, 55 aérodromes & Packs Régions** (`globe_3d.rs`, `menu_map.rs`, `menu.rs`, `ign_stream.rs`, `aerodromes.csv`) : relief 3D de la France seule orientable à la souris, filtrage par 8 régions françaises et téléchargement de packs régionaux en cache local (jusqu'à 80 Go).
- **PR #201 — Streaming IGN HD 5 m, BD TOPO WFS & préchargement en vol** (`ign_stream.rs`, `session.rs`, `main.rs`) : téléchargement parallèle de `RGE ALTI 5 m` + `BD TOPO` (bâtiments, végétation, plans d'eau, cours d'eau) sur toute la France et préchargement continu en vol cross-country.
- **PR #202 — Textures PBR roche triplanaire, neige alpine & translucidité forêts** (`ground_detail.rs`, `ground_detail.wesl`, `scene.rs`, `trees_view.rs`) : projection triplanaire de `roche_falaise_alpes.jpg` sur pentes fortes, `neige_glacier_alpes.jpg` en altitude et transmission diffuse solaire sur les cimes.
- **PR #203 — Rues de cumulus, altocumulus & raymarch adaptatif** (`fg-atmo/src/lib.rs`, `cloud_vol.wesl`, `sky_dome.wesl`) : thermiques et cumulus organisés en rues selon le vent, bancs d'altocumulus dans le ciel et pas adaptatifs par distance pour accélérer le GPU.
- **PR #204 — Écran 3D LX9000/Flarm actif & tableau de bord carbone** (`lx9000.rs`, `cockpit_view.rs`) : carte déroulante orientée cap dans le cockpit 3D avec échos thermiques en direct, vecteur vent, trafic Flarm, finesse et finition carbone `cockpit_carbone_tableau.jpg`.
- **PR #205 — Circuits FAI chronométrés & briefing pré-vol** (`fai_task.rs`, `menu.rs`, `menu_data.rs`, `hud.rs`) : tâches Aller-Retour 40 km, Triangle FAI 60 km, Triangle Alpin 100 km, validation automatique des cylindres et suivi HUD.
- **PR #206 — Pack final d'images & vitrine `README.md`** (`foret_feuillus_canopee.jpg`, `scene_corbas_pro.jpg`, `docs/images/113-*`, `114-*`).

#### Journal d'évolution — Graphismes, UI & Optimisations (PRs #175 à #196)

| | | |
|---|---|---|
| ![Menu principal avec emblème et carte d'état](docs/images/110-menu-logo-verre.jpg) | ![Corbas en remorqué avec ombres 3D et arbres lissés](docs/images/111-corbas-ombres-arbres.jpg) | ![Lyon-Est, calculateur NAV LX et cumulus volumétriques](docs/images/112-lyon-nav-lx-nuages.jpg) |
| **Menu verre & logo** (PR #185) | **Ombres 3D, arbres 650 m & AO bâti** (PRs #190–#191) | **NAV LX, clearcoat & nuages/haze** (PRs #188, #192, #195) |

- **PR #175 — Commandes AZERTY & remappage** (`keybinds.rs`, `menu.rs`, `hud.rs`) : profils AZERTY FR (`Z/S`, `Q/D`, `A/E`), QWERTY et personnalisé (`config/commandes.txt`), zone morte et courbe exponentielle des axes, aide `F1` dynamique.
- **PR #176 — Menu Réglages & textures** (`window_cfg.rs`, `audio_cfg.rs`, `menu.rs`) : résolution, mode fenêtre, volumes séparés (vario, vent, câble), génération des textures `assets/textures/gen/` (`cirrus_clouds.jpg`, `piste_asphalte_marquage.jpg`, `toit_canal_fr.jpg`, `manche_a_air.jpg`).
- **PR #177 — Orthos proches en tableaux de textures** (`terrain.rs`) : extension des couches à `[128, 256, 512, 1024, 2048]` pour réduire le nombre de matériaux actifs.
- **PR #178 — Dôme atmosphérique Rayleigh + Mie + Cirrus** (`sky_dome.rs`, `sky_dome.wesl`) : diffusion atmosphérique, disque solaire, teintes basses du soleil, couche cirrus animée et fondu d'horizon.
- **PR #179 — Nuages volumétriques v2 & ombres au sol** (`cloud_vol.wesl`, `ground_detail.wesl`, `scene.rs`) : bruit Worley/Billow, dither Bayer 4×4, effet Beer-Powder, ombres portées des nuages au sol, `Tonemapping::AgX` et `Bloom::NATURAL`.
- **PR #180 — Aérodrome de Corbas 3D & brume** (`airfield_view.rs`, `ground_detail.wesl`) : manche à air animée par le vent réel, balises de piste 18/36, aire de stationnement asphaltée.
- **PR #181 & #183 — Vitres PBR des bâtiments** (`toits_tuiles.wesl`) : reflets spéculaires sur les vitres des façades (`reflectance` `vec3<f32>`).
- **PR #182 — Verrière cockpit & vortex d'ailes** (`cockpit_view.rs`, `vortex_view.rs`) : réglages PBR de verrière et traînées de condensation en bout d'aile sous facteur de charge (`> 1,35 g` ou forte inclinaison).
- **PR #184 — Racine automatique & raccourci unique** (`main.rs`) : détection automatique du dossier racine (`assets/`, `config/`, `data/`) quel que soit le répertoire de lancement.
- **PR #185 — Emblème officiel & Menu verre** (`assets/menu/logo.png`, `menu.rs`) : logo vectoriel Flight Glider, boutons verre arrondis et carte d'état en haut à droite.
- **PR #186 — Strates rocheuses alpines & brume Rayleigh/Mie** (`ground_detail.wesl`) : détail rocheux sur pentes fortes, dérivée directionnelle 2 points (2× plus rapide) et perspective aérienne en vallée.
- **PR #187 — Façades & fenêtres PBR** (`toits_tuiles.wesl`) : lueur intérieure chaude sur certaines vitres et patine d'enduit.
- **PR #188 — Nuages volumétriques optimisés** (`cloud_vol.wesl`) : sortie rapide hors enveloppe (~40–60 % de coût en moins dans le vide), 2 échantillons d'ombre espacés (-33 %) et diffusion bi-lobe.
- **PR #189 — Eau alpine & rides capillaires** (`eau_surface.wesl`) : rides haute fréquence, absorption émeraude/alpin et scintillement solaire.
- **PR #190 — Ombres directionnelles 3D en cascades** (`scene.rs`, `gfx.rs`) : 3 cascades serrées (`18 m / 220 m`) activées en qualité Élevée et Ultra (**67 i/s** mesurés à Corbas en `Ultra` sur Intel Iris Xe).
- **PR #191 — Arbres 3D lissés (650 m) & AO du bâti** (`trees_view.rs`, `bati_view.rs`) : normales radiales lissées et occlusion ambiante de contact au pied des murs.
- **PR #192 — Gelcoat `clearcoat`, shadow map 4K & `MipBias(-0.5)`** (`scene.rs`, `gfx.rs`) : vernis composite sur le planeur et la verrière, ombres 4096 px en Ultra et netteté des orthos 0,5 m sous TAA.
- **PR #193 — Journal d'évolution dans `README.md`** : suivi complet des PRs #175 à #192.
- **PR #194 — Streaming IGN France entière** (`ign_stream.rs`, `menu_map.rs`, `menu.rs`, `session.rs`) : projection Lambert-93, téléchargement parallèle BD ALTI 25 m + BD ORTHO en cache `data/cache/<ident>/` (32×32 km par aérodrome), tous les aérodromes de France débloqués, plus `assets/menu/scene_alpes.jpg` et 4 textures PBR générées (`roche_falaise_alpes.jpg`, `neige_glacier_alpes.jpg`, `foret_coniferes_canopee.jpg`, `cockpit_carbone_tableau.jpg`).
- **PR #195 — Avionique LX & Bilan 2D / Export IGC** (`hud.rs`, `bilan.rs`) : calculateur `NAV LX · finesse` temps réel (finesse, distance/QDM/marge d'arrivée terrain, vent), carte 2D du vol colorée par variomètre et bouton `EXPORTER IGC` en 1 clic.
- **PR #196 — Biomes alpins & neige d'altitude** (`ground_detail.wesl`) : neige et névés alpins automatiques au-dessus de 1950 m (selon pente et bruit organique) et détail rocheux des falaises étendu à 22 km.

#### Socle technique antérieur (06/12/2026)

- **Une seule fenêtre** du menu au vol : menu, chargement à progression réelle, vol, pause, bilan, retour au menu, sans relancer le programme ([section](#une-seule-fenêtre-du-menu-au-vol-06122026)).
- **Menu en parcours** zone, vol, météo (valeurs du climat ERA5 de Lyon), briefing, avec accents (police Barlow), ouverture animée, manette ([section](#le-parcours--voler--zone-vol-météo-briefing--prêt-à-voler--06122026)).
- **HUD refait**, **bilan de vol** avec « Rejouer », **volume** et **liste des commandes** ([HUD](#le-hud-en-vol-refait-06122026), [bilan](#bilan-de-vol-et--rejouer--06122026), [réglages](#réglages--volume-et-liste-des-commandes-06122026)).
- **Performances** : le sol réécrivait ses 228 matériaux à chaque image ; corrigé, **× 2,0** sur la scène de Lyon (release 15,2 → 7,7 ms) ([mesures](#performances-mesurées)).
- **Forêts** avec sept espèces d'arbres générées par script, **nuages volumétriques par défaut** ([forêts](#forêts-en-3d), [nuages](#nuages-volumétriques-par-défaut-06122026)).
- **Reste à faire** (honnêtement) : réaffectation des touches et axes de joystick ([recherche](docs/recherche/25-axes-joystick-palonnier-bevy.md)), matériau commun du sol (≈ −1,8 ms), vrille et remorqueur 6 ddl (données manquantes), LAN sur deux machines, écoute des sons de vario ; voir [`TODO.md`](TODO.md).

## Version jouable (31/12/2026)

- Touche O : la colonne d'ascendance penche avec le vent.
- Fluidité sur carte intégrée (Iris Xe, 1920×1080, qualité moyenne) : herbe découpée en tuiles, éclairage allégé des arbres et des toits. 3D en pleine résolution par défaut.
- Herbe continue jusqu'à l'horizon.
- Remorqueur WT9 : le train rentre une fois en montée.
- Tests : `cargo test --workspace` en debug. En `--release`, les empreintes de remorquage (`fg-sim`) diffèrent, car elles sont comparées au bit près.

## Pause et graphismes refaits (30/12/2026)

- **Menu de pause** : la fiche du vol (durée, distance au terrain, altitude, hauteur sol, vitesse, vario), Reprendre, Réglages, Retour au menu, Quitter. Les réglages s'ouvrent à côté, l'image restant visible à droite pour juger leur effet.
- **Page Graphismes**, la même au menu principal et en vol : quatre préréglages, un mode **Simple** (distance de vue, herbe, ombres, lissage, champ de vision, écran) et un mode **Avancé** (chaque réglage, ce qu'il fait et son coût estimé), défilant à la molette, au clavier ou à la manette. Nouveaux réglages réels : ombres (finesse, portée, contact), densité et portée de l'herbe, rayon des arbres et bâtiments détaillés, finesse des nuages, halo, champ de vision, synchronisation verticale, compteur d'images par seconde.
- **Limites** : la taille de l'image des nuages ne change qu'au vol suivant ; les coûts affichés sont des estimations, pas des mesures ; non essayé avec une vraie manette.

## Arbres, façades et repères faits par le code (29/12/2026)

- **Arbres** : 8 essences, 3 variantes chacune, écorce par espèce, feuillage et vues lointaines calculés au lancement (`fg_zone::arbres`). Plus aucun modèle ni image d'arbre dans le dépôt.
- **Façades** : brique, pierre, enduit, béton, tuiles et ardoises fabriqués par le jeu avec leur relief ; fenêtres en creux, appuis et volets dessinés par le shader.
- **Repères de la BD TOPO** (IGN) : haies plantées arbre par arbre, murs, clochers, éoliennes qui tournent face au vent, antennes, pylônes et lignes électriques, croix, châteaux d'eau. Positions et hauteurs de l'IGN quand elles existent ; formes et teintes inventées.
- **Jardins (30/12)** : les limites de parcelles bâties viennent du cadastre (PARCELLAIRE EXPRESS, IGN, Licence Ouverte). La clôture (haie taillée, muret, grillage, rien), le portail et les arbustes sont tirés au sort : de l'habillage, pas un relevé ; une parcelle sur deux environ a une voiture garée derrière son portail (forme faite par le code, un maillage partagé par teinte). Murets et grillages ne sont construits qu'à moins de 1,5 km de la caméra (686 Mio alloués au lieu de 802 quand tout le secteur était construit d'un coup).
- **Cumulus en paquets (30/12)** : le déclenchement des thermiques suit un bruit de 7 km porté par le vent, d'où des groupes de nuages et des trouées bleues ; les ascendances suivent les mêmes (taille réglée à l'œil, NON VÉRIFIÉE).
- **Bâtiments moins « boîtes » (30/12)** : une maison au plan irrégulier reçoit un toit à pans, une porte et souvent une cheminée ; les grands bâtiments maçonnés ont de hauts jours ; les fenêtres restent visibles de loin.
- **Prés et vergers sans faux sillons (30/12)** : là où le registre des parcelles existe, plus de rangs tracés au hasard sur l'herbe ; un verger est un pré sous ses arbres, la vigne a ses rangs tous les 2 m (écartement non vérifié).
- **Les arbres de la photo sont debout (30/12)** : hors des bois de la BD TOPO, la forêt suit la carte d'occupation du sol de l'IGN (CoSIA, au mètre) : arbres de jardin, vergers, bocage, broussailles ; chaque arbre seul (verger, jardin, pré) est planté à sa place et à la taille de sa couronne ; et plus de faux bois plantés sur une culture sombre. Là où CoSIA manque, rien ne change.
- **Campagne de mémoire et d'à-coups (30/12)** : le sol sous la caméra ne recompose plus que les bandes qui entrent, les nuages lointains gardent leurs distances sur 2 octets et leur carte se prépare hors du fil principal, les arbres lointains ont des normales plus petites. Environ 30 Mo de mémoire vidéo en moins, calculés ; images inchangées à l'écran en rendu logiciel. Aucune mesure sur carte graphique physique : `python -B tools/mesure_gpu.py <binaire> <dossier>` les fera. Détail dans `docs/recherche/VOL-GPU-2-JOURNAL.md`.
- **Revenir en arrière (30/12)** : la touche Retour arrière reprend le vol environ 10 s plus tôt (jusqu'à 2 min, en appuyant plusieurs fois), pour refaire une approche ou une spirale. Le cœur étant déterministe, rejouer les mêmes commandes redonne le même vol (testé). Vol en solo seulement.
- **Routes en tracé (30/12)** : les chaussées, chemins empierrés et chemins de terre de la BD TOPO sont posés en volume autour de la caméra (2,5 km) ; enrobé, rapiéçages, fissures, gravier, ornières et marquage blanc sont calculés par le code, sans texture. La présence du marquage suit la largeur, l'importance et l'agglomération, et les longueurs des tirets sont des valeurs d'usage : **NON VÉRIFIÉES** sur l'instruction interministérielle. Ponts et sentiers restent ceux de la photo.
- **Tourbillons de poussière (30/12)** : par temps sec et chaud, certains thermiques soulèvent une colonne sinueuse sur les terrains découverts ; l'instructeur les signale. Tailles d'après Balme et Greeley 2006 (doi:10.1029/2005RG000188) ; fréquence et seuils réglés à l'œil (NON VÉRIFIÉ).
- **Sonde de lumière du ciel (30/12)** : Bevy la refiltre à chaque image ; elle l'est désormais une image sur trente (après les 120 premières), image identique. Le gain sur une vraie carte graphique n'est pas mesuré.
- **Ombres de contact** au pied des objets en qualité ultra, réglables ailleurs (Bevy `ContactShadows`) ; les arbres et les herbes n'en projettent pas.
- Limites : formes des arbres et des ouvrages NON VÉRIFIÉES contre des photos ; la hauteur IGN d'une éolienne est lue comme sa hauteur en bout de pale (hypothèse).

## Mémoire de la carte graphique (29/12/2026)

Mesuré sur la scène de Falaise (LFAS) en 640 × 360 avec le rendu logiciel, par l'inventaire `FG_MEMOIRE=1` : **724 Mio alloués → 643 Mio**, image inchangée à l'œil. Sur un vrai pilote les tailles de textures et de maillages sont les mêmes ; la définition d'écran change le reste. La mémoire *réservée* par blocs, elle, n'a pas baissé (1 216 Mio aux deux mesures).

- Carte des champs : deux octets par case au lieu de quatre (−32 Mio).
- Ombre des lampes ponctuelles : réduite, aucune lampe n'en projette (−24 Mio).
- Maillages : indices sur 16 bits quand c'est exact, couleurs de sommet en demi-précision (`memoire.rs`), −22 Mio (155 → 134 Mio).
- Ensuite (30/12) : normales, tangentes et, quand l'erreur est invisible, coordonnées de texture sur 16 bits (Bevy les décompresse) : sommets 146 → 116 Mio, total **711 → 672 Mio alloués, 1 088 → 960 Mio réservés**, même vue, 0,06 % de pixels différents de plus de 40 sur 255. Les maillages des planeurs restent en 32 bits : la flexion des ailes les relit.
- Herbe à gabarit partagé : 27 Mio de géométrie en moins (**calcul**, la mesure de départ l'incluait déjà).
- Essayé et écarté : BC7 en mode 6 pour les cartes de relief (écart de 18 sur 255, beaucoup trop visible).

Gros postes restants : cartes de relief (75 Mio), atlas des arbres lointains (64), ombres du soleil (64), maillages (environ 130), panoramas du ciel (40).

## Chargement, planeurs au parking et lumière du ciel (29/12/2026)

- **Aérodrome** : chaque appareil au parking se lit et décode ses textures sur son propre fil ; l'étape passe d'environ 7 s à 2,5 s (FG_CHRONO, scène de LFAS, conteneur à 4 cœurs), et la mémoire vive en fin de chargement de 1 349 à environ 1 090 Mo.
- **Cartes de normales des avions** en BC5 (deux canaux, quatre fois plus légères que le RGBA8 d'avant).
- **Planeurs garés et en vol** (`lod.rs`, meshoptimizer) : maillage d'origine à moins de 20 m, copies à 5 mm puis 5 cm d'écart au-delà, soit sous le demi-pixel à 1080 lignes (calcul). Sur les fichiers, à 5 mm, 112 000 à 146 000 triangles tombent à 11 000 à 23 000. Gain en images par seconde non mesuré (pas de carte graphique).
- **Faces à l'ombre noires, par intermittence** : Bevy 0.20 réserve les tables du ciel à la caméra du rétroviseur même éteinte, sans les calculer, et la lumière d'ambiance pouvait en être tirée. Le rétroviseur ne reçoit plus le ciel qu'à l'allumage (`sky.rs`).
- **Rendu des tons** : TonyMcMapface à la place d'AgX en vol, comparés sur la même vue : saturation de l'herbe mesurée 0,28 → 0,44, ciel plus bleu, sans les noirs bouchés des AgX renforcés. Teintes non comparées à des photos prises sur place.
- **Cartes compressées** : occlusion-rugosité-métal des avions en BC1, tôle des hangars en BC5 (normales) et R8 (profondeur, un octet exact), reliefs du bâti en BC5.
  Bevy 0.20 tire la troisième composante d'une normale BC5 par une racine carrée sans garde : l'erreur de compression d'une pente forte donnait des croix noires sur la tôle. L'encodeur redresse désormais les blocs concernés. Sa parallaxe divise de même par une différence de profondeurs, d'où la profondeur non compressée.
- **Arbres lointains** : grain de feuillage à l'échelle du paquet de feuilles (bords déchiquetés, taches claires et sombres), effacé quand il passerait sous le pixel.

## Saisons des arbres (29/12/2026)

- Le feuillage suit le mois du vol (`--mois`) : tendre au printemps, roux à l'automne, ramure presque nue l'hiver ; les résineux ne changent pas. Sans coût en jeu : les textures et les vues lointaines sont fabriquées au lancement pour le mois choisi.
- Limites : calendrier et teintes d'une année type du nord de la France, NON VÉRIFIÉS ; les prés et la photo aérienne hors des champs gardent leur vert d'été.

## Champs réels et cultures debout (29/12/2026)

- **Registre parcellaire graphique** (IGN et ASP, Licence Ouverte Etalab 2.0) : contour et culture de chaque parcelle sur 12,8 km, téléchargés avec le terrain (`data/parcelles`). France seulement.
- **Sol** : chaque champ prend la couleur et la texture de sa culture au mois du vol (`--mois`) : labours en sillons, blés, colza jaune en avril et mai, lin bleu en juin, maïs, chaumes et andains, traces du pulvérisateur, lisières en herbe.
- **Plantes en relief** près du terrain : épis, tiges en fleur, maïs et tournesols en rangs, à la hauteur de la saison ; l'herbe verte ne pousse plus au milieu des cultures.
- **Vol** : chaumes et labours nourrissent les ascendances, cultures vertes et prés les affaiblissent.
- Limites : calendrier, teintes, hauteurs et effet sur les thermiques écrits de mémoire pour le nord de la France, NON VÉRIFIÉS ; la culture est celle de la dernière déclaration publiée, pas forcément celle de l'année volée.

## Monde entier, avions et son (28/12/2026)

- **Voler hors de France** : globe, 34 848 pistes (OurAirports), relief « Terrain Tiles » et imagerie Sentinel-2 cloudless 2016 (EOX, CC BY 4.0), avec teintes de repli sans réseau. Le soleil suit la latitude et la longitude du terrain.
- **Départ au sol** aligné sur la piste la plus longue, face au vent.
- **Avions** régénérés sous Blender (`tools/blender/build_fleet_glb.py`) : environ 28 000 triangles par planeur (1 600 auparavant), verrière et pilote ; le DR400 utilise son propre modèle.
- **Son** : moteur, roulement, buffet, aérofreins et craquements synthétisés ; les volumes des réglages sont appliqués.
- **Rendu** : le dôme du ciel ne met plus la scène à l'ombre (qualités Élevée et Ultra), l'herbe ne perce plus au ciel et reste hors des pistes, une tuile de photo n'envoie plus que sa couche à la carte graphique.

Vérifié sous Linux avec un rendu logiciel (lavapipe) ; **non vérifié** sous Windows ni sur une vraie carte graphique. L'imagerie EOX a été vue à l'écran sur Samedan (LSZS). La neige d'altitude du sol ne recouvre plus les photos qui n'en montrent pas.

## À pied jusqu'au planeur (28/12/2026)

Un départ au sol commence debout à côté de l'appareil. On marche (ZQSD ou WASD, Maj pour courir, clic puis souris pour regarder, sticks à la manette), on se baisse sous l'aile, puis **E** (ou le bouton du bas de la manette) ouvre la verrière et installe le pilote ; le vol commence une fois assis. Posé et arrêté, **E** fait redescendre. `--a-pied` force ce départ, `--sans-marche` l'évite.

La verrière s'ouvre et un cockpit propre au type remplace le poste générique quand le modèle les fournit (`<type>_cockpit.glb`, propriétés `axe`, `course`, `mouvement` sur les pièces mobiles).

Les cinq planeurs ont un extérieur texturé et un cockpit détaillé construits par script (`tools/blender/aeronefs/`, `tools/blender/pieces/`) : planche aux aiguilles animées par la simulation, manche, palonnier, leviers, verrières articulées, pilotes. Au poste, les chiffres de l'écran se rangent à droite pour laisser voir la planche (`H` les masque). Ces cockpits ne sont pas encore comparés à des photos : voir `tools/blender/README.md`.


## Nouvelle interface (17/12/2026, par défaut depuis le 28/12/2026)

Une interface refaite (accueil, hangar, carte du monde, réglages, briefing de remorquage). Elle s'ouvre quand `fg-rendu` est lancé sans argument ou avec `--menu` ; `--interface-ecran accueil|hangar|carte|reglages|briefing` ouvre directement un écran et `--ancien-menu` rend l'ancien menu. Captures prises le 17/12/2026 sur un build de développement, Intel Iris Xe, 1920 × 1200 :

| | |
|---|---|
| ![Accueil de la nouvelle interface](docs/images/126-interface-accueil.jpg) | ![Hangar : ASK 21, fiche et livrées](docs/images/127-interface-hangar.jpg) |
| ![Carte : aérodromes regroupés sur fond Terre](docs/images/128-interface-carte.jpg) | ![Réglages : graphismes](docs/images/129-interface-reglages.jpg) |
| ![Briefing de remorquage : prévol et signaux](docs/images/130-interface-briefing.jpg) | |

- **Vérifié à l'écran** : les cinq écrans s'ouvrent et s'affichent. **NON VÉRIFIÉ** : la navigation à la souris et au clavier de bout en bout, et l'enchaînement jusqu'au vol depuis cette interface ; sur la capture du hangar, la livrée « Bleu » est sélectionnée alors que le planeur 3D paraît blanc.
- Les cases du prévol du briefing sont à cocher à la main : elles ne sont pas encore reliées à l'état réel du planeur (CA-07 ouverte).
- **Radio** : la touche d'émission (PTT) n'est plus la touche de pause. `X` par défaut, réaffectable dans les commandes (PR #273). Reste à faire : appui maintenu et occupation de fréquence (CA-03).
- **Radar de trafic** : le remorqueur encore attelé n'est plus compté comme une cible (PR #272, CA-24).
- **Qualité** : formatage et lints stricts vérifiés en CI, plus un test anti-mojibake qui avait manqué à un fichier de menu (PR #271, en cours de fusion le 17/12/2026).

## Fidélité du modèle de vol, mesurée contre des sources (17/12/2026)

Premier banc reproductible : `cargo test -p fg-vol --test fidelite_ask21` (rapport généré : [`docs/mesures/fidelite-ask21.md`](docs/mesures/fidelite-ask21.md)). Il compare l'ASK 21 simulé à des références **écrites**, avec un seuil fixé **avant** la mesure.

| Grandeur (ASK 21) | Référence | Simulateur | Écart |
|---|---|---|---|
| Taux de chute à 74 / 102 / 167 km/h (468 kg) | polaire du catalogue XCSoar (3 points), ramenée à 520 kg | 0,67 / 0,92 / 2,78 m/s | −4,8 % / −3,3 % / −1,7 % |
| Finesse maximale | 32,8 (XCSoar) ; 34 (constructeur) | 34,1 à 92 km/h | +4,1 % / +0,3 % |
| Chute minimale | 0,70 m/s (XCSoar, 520 kg) | 0,67 m/s | −3,9 % |
| Décrochage à 470 kg, sans aérofreins | 65 km/h (manuel de vol, TN 4b) | 60,3 km/h | −4,7 km/h |
| Décrochage à 600 kg, sans aérofreins | 74 km/h (manuel de vol, TN 4b) | 69,3 km/h | −4,7 km/h |
| Décrochage aérofreins sortis, 470 / 600 kg | 68 / 77 km/h (manuel) | 70,2 / 78,4 km/h (avec `cl_brake` −0,22 ; −0,07 donnait 65,6 / 73,7) | +2,2 / +1,4 km/h (bruit du banc : 1 à 3 km/h, ne départage pas) |
| Finesse aérofreins sortis, 1,3·VS0 (96,2 km/h), 600 kg | ≤ 7 (CS 22.75, texte relu dans le CS-22 amendement 3) | 6,96 (7,57 avec −0,07) | atteint de justesse (0,6 %) ; au VS0 mesuré du modèle (90,1 km/h) 7,29 : non atteint |
| Piqué à 45° aérofreins sortis, 600 kg | 232 km/h (manuel, § IV.7) | 232 km/h (**calé**, avant : 311 km/h) | 0,0 % par construction |
| Vrille : vitesse de rotation | 90 à 140 °/s (annexe 2 de la TN 4b) | 110 °/s | dans la plage |
| Vrille : assiette moyenne | 40 à 50° nez bas | −51,8° | dans la tolérance (±5°) |
| Vrille : perte d'altitude par tour | ≈ 60 m (46 à 79) | **89 m** | **hors plage** |
| Vrille : oscillation d'assiette | ±15° à ±30° | **0,4°** (vrille parfaitement régulière) | **absente** |
| Vrille : sortie par palonnier inverse | ≤ 1,5 tour, ≈ 5 s | 0,25 tour en 1,8 s | atteint |
| Décrochage en virage : V/√n à 0° / 30° / 45° | indépendant de l'inclinaison (aérodynamique classique, pas une donnée du manuel) | 73,6 / 73,7 / 74,0 km/h | +0,2 % et +0,5 % ; 60° non obtenu |

**Lecture honnête** : le modèle est **un peu optimiste partout** (il chute moins et décroche plus bas que les références) mais reste dans les seuils (10 % sur la chute, 5 km/h sur le décrochage). Limites : XCSoar ne cite pas l'origine de ses trois points ; le manuel donne des vitesses *indiquées* (erreur de position de l'anémomètre non modélisée) ; aucun vol réel n'est comparé ; ni la vrille ni le remorquage ne sont validés par ce banc. Le décrochage (PR #282).

**Ce que le banc a corrigé** (PR #287, #288) : le piqué à 45° aérofreins sortis donnait **311 km/h au lieu de 232** (+34 %, au-delà de VNE) : la traînée des aérofreins de l'ASK 21 était 2,6 fois trop faible. Elle est maintenant **calée sur ce seul point** du manuel (l'accord à 600 kg est donc obtenu par construction ; les contrôles indépendants sont le décrochage aérofreins sortis, à −2,4 et −3,3 km/h, et les masses plus légères, sous VNE). La perte de portance des aérofreins (`cl_brake`) est portée de −0,07 à **−0,22** : valeur **choisie, pas mesurée**, qui permet de tenir la borne de finesse du CS 22.75 (≤ 7 à 1,3·VS0, VS0 = 74 km/h du manuel : 7,57 avant, 6,96 après) sans changer le piqué. Le décrochage aérofreins sortis du manuel ne départage pas cette valeur (bruit du banc de 1 à 3 km/h). Le manuel limite aussi la charge à **+3,5 g aérofreins sortis** : le cœur casse maintenant les ailes à 5,25 g dans ce cas (mesuré : rupture à 5,3 g, alors que le même geste sans aérofreins donne 6,2 g et le vol continue).

**Écarts connus, non corrigés** : en vrille, la perte d'altitude par tour (89 m contre ≈ 60 m) et l'absence d'oscillation en tangage (le manuel décrit une oscillation à chaque tour ou tous les trois tours selon le centrage). Les recaler sur ces seules valeurs serait circulaire : le manuel montre que la vrille dépend du centrage et de l'inertie. Le centrage est désormais un paramètre du modèle (`Airframe::with_cg_shift`, étude dans `docs/mesures/fidelite-ask21.md`) : reculer le centre de gravité de 0 à 12 % de corde aplatit un peu la vrille (89 → 82 m par tour) et allonge la sortie (0,25 → 0,44 tour), avancer de 4 % ou plus empêche le décrochage ; **aucune valeur n'approche les ≈ 60 m**, l'écart reste inexpliqué. La plage de centrage réelle de l'ASK 21 n'est pas connue du modèle.

## Robustesse du cœur (17/12/2026)

`cargo test -p fg-sim --test robustesse` : 30 scénarios de 300 s (ASK 21 et ASH 31 Mi, air calme / belle journée / journée violente, vol libre à 800 m et à 50 m, remorquage depuis le sol) menés par un pilote aléatoire reproductible (« pilote fou ») ou par un régulateur simple (« pilote stabilisé »). Vérifié à chaque pas : aucune valeur non finie, quaternion normé, pas de pénétration du sol (> 2 m), gain d'énergie ≤ 3 000 W/kg par pas (seuil fixé avant ; maximum observé 1 487), `Crashed` absorbant, impact près du sol, collision près du remorqueur, **pas de largage fantôme** (les remorquages complets larguent à 723–740 m). Rapport : [`docs/mesures/robustesse-coeur.md`](docs/mesures/robustesse-coeur.md). **Ce que ça ne prouve pas** : le pilote fou finit presque toujours détruit (attendu) ; le pilote stabilisé crashe aussi parfois (c'est un régulateur proportionnel très simple, pas une mesure de la qualité de pilotage du simulateur) ; pas d'autre panne que celle du remorqueur, ni d'onde, de pente ou d'atterrissage en campagne.

## Livraison des images 2D de l'interface (17/12/2026)

Un brief complet pour la génération d'images (`_agents/interface/BRIEF-GEMINI.md`, non versionné) et un **validateur automatique** (`python tools/valider_livraison_ui.py`, PR #285, 15 tests en intégration continue) : nommage, format réel, dimensions, poids, transparence, contraste du blanc sur le tiers gauche des fonds sombres (≥ 4,5:1), raccord des textures tuilables et des panoramas, nuages non coupés, icônes SVG (viewBox 24, `currentColor`, trait 1,75, ni script ni lien) et `PROVENANCE.csv` complet. L'intégration (`--integrer`) est **refusée** tant que les droits d'usage des images générées ne sont pas confirmés (`--droits-confirmes`). Il ne contrôle **pas** l'absence de texte, de marque, de visage ou de pastiche : relecture humaine obligatoire. Aucune image réelle n'a encore été validée : les seuils sont des choix à recaler sur le premier lot.

## Débrief de vol (17/12/2026)

- **Outil** : `cargo run -p fg-es --bin fg-debrief -- vol.igc` lit une trace IGC (simulée ou réelle, avec consentement écrit des pilotes) et donne les ascendances (durée, gain, taux), les transitions (distance, perte, finesse) et la part du temps en spirale.
- **Rapport HTML** : `cargo run -p fg-es --bin fg-debrief -- vol.igc --html rapport.html` écrit en plus un fichier **autonome** (sans script ni lien externe, mode sombre automatique, imprimable) : chiffres clés, carte de la trace avec les ascendances, profil d'altitude, tableaux des ascendances et des transitions. La capture ci-dessous vient d'une **trace synthétique** (4 ascendances de gains connus, retrouvées par l'analyseur à moins de 1 % près sur le gain et moins de 10 s sur la durée), pas d'un vol réel ni d'un vol simulé.
- **Comparaison de deux vols** : `cargo run -p fg-es --bin fg-debrief -- vol_a.igc --comparer vol_b.igc` ajoute un tableau (durée, distance, ascendances, taux, finesse, distance libre, triangle) avec l'écart de B par rapport à A ; un indicateur absent d'un des deux vols (pas d'ascendance, pas de triangle) s'affiche « — » et n'a pas d'écart. Même fiabilité que l'analyse : seuils non calés sur de vraies traces, estimation non homologuée.

![Rapport de débrief HTML sur une trace synthétique](docs/images/131-debrief-html-trace-synthetique.jpg)
- **Dans le jeu** : l'écran de bilan affiche « Ascendances » et « Finesse en transition » pour les vols de plus de 60 s. L'export IGC porte maintenant la date réelle (il écrivait toujours le 6/12/2026).
- **Vérifié** : trace synthétique connue (taux 2,0 et 1,0 m/s, finesse 35,7), passage de minuit, trace vide ; sur un vol réellement simulé, la finesse lue dans l'IGC (54,40) égale celle du simulateur (54,42).
- **NON vérifié** : aucune trace de vol réel n'a été analysée (aucune dans le dépôt) ; les seuils (spirale > 4 °/s sur 12 s, ascendance ≥ 20 s) sont des choix, pas calés sur des vols ; pas de capture de l'écran de bilan avec les nouvelles lignes.

## Corrections de la journée (17/12/2026)

- **Vario TE en remorquage** : la dérivée de la vitesse était calculée pas à pas et amplifiait chaque à-coup du câble ; mesuré avant correctif, TE de −763 à +677 m/s sur 60 s de remorquage (|TE| > 5 m/s sur 49,7 % des pas). Désormais lissée (τ = 1 s) : montée tractée sous 12 m/s en valeur absolue. Les pics de +51 / −16 m/s du test de la PR #277 sont **expliqués** (reproduits le 18/12/2026 sur `Scenario::remorque()` avec le pilote automatique de remorquage) : le câble pompe entre 32 et 37 s (mou, secousse à 4,7 kN, mou, nouvelle secousse), le TE monte alors à +17 m/s (énergie réellement injectée par le câble), le faible maillon casse à 37,4 s, le pilote automatique, conçu pour le remorquage, plonge à −60 m/s et le planeur s'écrase à 43,3 s ; le +51 m/s était affiché **après** l'impact, la vitesse gelée alimentant le filtre. **Corrigé** : hors vol le TE vaut 0. Non étudié : l'amplitude du pompage du câble avec ce pilote automatique rudimentaire (aucune référence réelle).
- **Checklist de prévol** : plus de « faux vert » : les trois axes doivent bouger, « aérofreins fermés » (le verrou n'est pas modélisé), le QNH n'est plus validé par l'altitude ; les cases du briefing sont dites « à cocher vous-même » (PR #276, CA-07 partiel).
- **Radio** : la touche d'émission (PTT) n'est plus la touche de pause (PR #273). **Radar de trafic** : le remorqueur attelé n'est plus une cible (PR #272). **HUD** : plus de « DÉCROCHAGE ! » ni d'incidence de −177° à l'arrêt au sol (PR #274). **Marques tierces** : FLARM, LX9000 et NAV LX ne sont plus affichés (PR #278).
- **Intégration continue** : formatage et lints stricts, test anti-mojibake, job de rendu Windows (PR #271). Mesuré : le job Windows prend 35 à 45 min à froid et environ 3 min avec le cache.

## Le parcours « Voler » : zone, vol, météo, briefing, « Prêt à voler » (06/12/2026)

Le menu a été refait : **police Barlow avec tous les accents** (l'ancienne police intégrée n'en avait pas), ouverture animée (fondu depuis le noir, titre, boutons en cascade), et un **parcours en quatre étapes** avec des puces cliquables en haut. Rien n'est inventé : les cartes de droite affichent des valeurs réelles du simulateur.

| | |
|---|---|
| ![Accueil du menu](docs/images/89-menu-accueil.jpg) | ![Étape 1 : zone](docs/images/90-menu-zone.jpg) |
| **Accueil** : Voler, vol rapide, formation, poste de pilotage, réglages, quitter. | **1. Zone** : carte de France et ses aérodromes de vol à voile ; seul Corbas est jouable, les autres disent « données absentes » (jamais « bientôt »). |
| ![Étape 2 : vol](docs/images/91-menu-vol.jpg) | ![Étape 3 : météo](docs/images/92-menu-meteo.jpg) |
| **2. Vol** : mode (remorqué, formation remorqueur, vol libre, moto-planeur), remorqueur (8 types, puissance et niveau de confiance de la source), départ en l'air ou au sol, aide au pilotage. La fiche rappelle que le planeur est un **planeur d'essai provisoire**. | **3. Météo** : mois, heure légale, type de journée ; la fiche affiche les **valeurs du climat ERA5 de Lyon** (fréquence de ce type de journée, couche convective, ascendances estimées, cumulus ou ciel bleu, vent). |
| ![Étape 4 : briefing](docs/images/93-menu-briefing.jpg) | ![Réglages](docs/images/94-menu-reglages.jpg) |
| **4. Briefing** : récapitulatif, **état des données** (présent en vert, absent en orange), commandes ; gros bouton **PRÊT À VOLER** qui lance le chargement sans quitter la fenêtre. | **Réglages** graphiques (qualité, anticrénelage, netteté, détail du sol, arbres, plein écran), nombres à la française. |

**Souris, clavier, manette** : flèches haut/bas pour choisir, gauche/droite pour changer une valeur (mois et heure dans les deux sens), Entrée ou A pour valider, Échap ou B pour revenir. **Essais** : les quatre modes ont été lancés depuis le menu (`--vol-auto`) et ont tourné jusqu'à la capture ; les parcours d'écrans et les arguments produits sont couverts par **125 tests** (9 pour la logique pure de `menu_data.rs`). **Limites** : un seul aérodrome jouable ; un seul planeur (provisoire) ; pas encore de choix de résolution, de sons ni de commandes dans les réglages ; le HUD en vol garde l'ancienne police sans accents ; le clic sur les puces et la manette n'ont été vérifiés que par les tests de logique, pas à la main (écran verrouillé).

## Travelling de départ (06/12/2026)

Quand l'écran de chargement s'efface, la caméra de poursuite **part d'un point de vue large, de côté et plus haut (≈ 69°, +34 m, +6 m), et vient se placer derrière le planeur en 5 s** (lissage cubique, sans à-coup : le test vérifie qu'aucune image à 60 i/s ne saute de plus de 20 % de l'amplitude). Seulement pour un vol lancé depuis le menu, et seulement en caméra de poursuite ; le pilotage est actif dès le début, la caméra seule bouge.

![Travelling de départ : à 0,6 s (haut) et à 1,6 s (bas) de son début](docs/images/103-travelling-depart.jpg)

*Deux captures réelles (terrain d'essai, HUD masqué).* **Limite** : l'animation n'est jugée que sur deux images fixes et sur le test de continuité, pas à l'œil en mouvement.

## La météo fait les nuages (28/12/2026)

Aucun nuage n'a de forme dessinée à l'avance : elle sort d'un sondage (couche mélangée, inversion, décroissance de la température, humidité et vent d'altitude) dans lequel on fait monter une parcelle d'air qui entraîne l'air voisin (`fg-atmo/src/ciel.rs` : entraînement de Morton, Taylor et Turner, 1956 ; équation de la vitesse verticale de Simpson et Wiggert, 1969 ; saturation de Bolton, 1980). On en tire la base, le sommet, le rayon à chaque hauteur, l'ascendance, l'eau, la pluie, l'inclinaison dans le vent et le genre (humilis, mediocris, congestus, cumulonimbus). Quand la convection est profonde, des cellules d'orage naissent, vivent environ une heure, étalent une enclume, pleuvent, rabattent et poussent un front de rafales qui agissent sur le vol (`fg-atmo/src/orage.rs`). Une tornade n'apparaît que si l'indice STP (Thompson et al., 2003) atteint 1 : tourbillon de Rankine, tuba formé là où la chute de pression fait condenser l'air, débris au sol.

- `--ciel orage` ou `--ciel tornade` imposent ces journées ; `--meteo-live` lit aussi l'air d'altitude d'Open-Meteo.
- Les ombres au sol et sur la forêt viennent des nuages réels et de la position du soleil (`fg-rendu/src/ombres.rs`) ; le planeur s'assombrit dessous.
- **Limites** : modèle à une colonne par cellule, sans rétroaction entre nuages ni grêle ; les seuils et les fréquences d'orage sont des choix, **non calibrés** sur des observations ; ni tonnerre ni éclair en trait.

## La vie sur la piste (30/12/2026)

`crates/fg-rendu/src/vie_piste.rs` fabrique par le code les silhouettes humaines (équipage et membres du club), les remorques à planeur, les voitures, la pompe, et au départ au sol la caravane de piste, le parasol, les chaises, les cônes et les pneus. À Falaise (LFAS), les trois remorques, quatre voitures et la pompe sont aux positions relevées sur la BD ORTHO de l’IGN ; les planeurs au parking reposent sur un bout d’aile lesté d’un pneu. La scène du départ est un habillage de club ordinaire, pas un relevé. Pour la voir : `--zone-ign LFAS 48.9272 -0.1447 --remorque --sol`.

Le même jour, les ombres cuites dans la photo aérienne (bleutées, violettes au sol) sont ramenées vers un vert d’herbe à l’ombre (`ortho.rs`, `adoucir_ombres`), et le détail de la photo à 50 cm s’efface de tout près au profit des matières faites par le code. De près, le sol des villages reste flou.

## Soir et hiver (30/12/2026)

**Le plus gros défaut venait d'un bogue de Bevy 0.20.1** : dans l'étalonnage par sections, le fondu entre ombres et tons moyens mélange en réalité avec les hautes lumières. Le jeu réglant un contraste sur les ombres, tout ce qui passait sous une luminosité de 0,1 sautait d'un coup, et les canaux les plus faibles tombaient au noir : plaques à bords durs dans les champs, bois d'hiver roux, ombres bouchées. L'étalonnage ne règle plus que la saturation. Le bogue lui-même est désormais corrigé au lancement (`correctifs_bevy.rs`, qui remplace la ligne fautive dans le programme du moteur et prévient dans le journal si une version de Bevy la change).

De près (moins de 260 m), la photo à 50 cm n'est qu'une bouillie de taches : le sol est peint de la matière que donne la carte d'occupation (route, terre, herbe), la photo ne gardant que sa lumière. Au pied des maisons, un ruban d'ombre de contact les pose au sol.

Au poste, on voit désormais son propre corps : chemise, pantalon, jambes et mains. La main droite suit le manche ; la gauche repose sur la cuisse, prend la poignée d'aérofreins dès qu'ils sortent et va à la boule de largage quand on la tire. C'est un mannequin générique : sa posture n'est pas ajustée à chaque planeur.

**Des buses spiralent dans les ascendances.** Environ un thermique assez fort sur trois porte une à trois buses à leur vraie taille, qui montent avec lui, et l'instructeur les signale à leur heure. Part des thermiques, rayons et vitesses réglés à l'œil. Les cumulus ont désormais des bases plates et des tailles dispersées.

**En vol, l'horizon et le remorqueur passaient derrière le tableau de bord** : le dessin prenait l'axe du modèle de vol (la corde de l'aile) pour celui du fuselage. Un calage d'aile de 3,5° est appliqué en vol (ordre de grandeur, NON VÉRIFIÉ par planeur), et le pilote automatique de remorquage amortit le tangage, qui oscillait d'une douzaine de degrés. Le remorqueur ignorait aussi le vent : il tient désormais sa vitesse par rapport à l'air, corrige la dérive pour garder sa route, et roule moins longtemps face au vent.

L'exposition des caméras était fixe : à soleil bas, les arbres, le bâti et les nuages (éclairés) viraient au brun noir sur un sol (cuit) resté clair. L'exposition suit maintenant en partie la hauteur du soleil, le sol prend une teinte dorée au soleil rasant, et la ramure d'hiver est plus grise. Réglages à l'image, sans mesure de référence.

## L'instructeur à bord (30/12/2026)

Il parle peu : décrochage, lenteur près du sol, largage, centrage de l'ascendance (« ça monte mieux vers le nord-est »), entrée dans le circuit, vitesse de finale. La réplique s'affiche en bas de l'écran et se dit avec la voix du système (PowerShell sous Windows, `spd-say` sous Linux, `say` sous macOS) ; `--sans-voix` garde le texte, `--sans-instructeur` le fait taire.

Limites : les seuils (300 m pour le circuit, silences, écart de montée) sont des **valeurs d'essai NON VÉRIFIÉES**, à valider avec des instructeurs. La voix Windows n'a pas encore été entendue sur un PC. Le centrage lit la vitesse verticale de l'air, qu'un pilote ne mesure pas : c'est une aide de simulateur.

## Nuages en volume (29/12/2026)

**Depuis le 29/12/2026, les nuages sont calculés en volume** (`crates/fg-rendu/src/ciel_vol.rs`) : la météo est écrite dans une carte vue de dessus, un calcul sur la carte graphique lance des rayons dans cette carte et un bruit 3D, et remplit un panorama de tout le ciel, une bande par image ; chaque pixel est ensuite replacé à sa distance. **Le 30/12/2026**, une grille d’occupation tirée de la carte fait traverser les cases vides exactement jusqu’à leur bord : les petits cumulus lointains, que les grands pas enjambaient, remplissent maintenant le ciel jusqu’à l’horizon. Les cartes, les boules et l'essai `--nuages-vol` décrits plus bas sont retirés. Coût non mesuré sur une vraie carte graphique.

## Lumière, ombres au sol et photo à 25 cm (29/12/2026)

- **Ciel et lumière** : l'atmosphère physique du moteur remplace le dôme peint et la brume d'une seule couleur (ciel, lointain qui bleuit, lumière d'ambiance tirée du ciel). Les nuages se fondent dans le ciel au loin.
- **Ombres au sol** : le terrain lit la carte d'ombres du soleil ; hangars et planeurs y posent leur ombre (préréglages élevé et ultra). Les arbres n'en projettent pas encore.
- **Sol net sous la caméra** (France) : une fenêtre de 1 024 m à 50 cm par pixel suit la caméra sous 600 m de hauteur (moins de 3 Mo de mémoire graphique ; la photo d'un morceau proche n'a qu'un point par mètre). Les ombres les plus noires des photos aériennes sont relevées, et les photos chargées en vol apparaissent sans relancer.
- **Occupation du sol** (France) : la carte CoSIA de l'IGN ([Couverture du Sol par IA](https://www.data.gouv.fr/datasets/cosia), Licence Ouverte 2.0) choisit sous la caméra la matière de chaque mètre carré (enrobé, gravier et terre, sous-bois, herbe) au lieu de la deviner à la couleur de la photo (`cache/<terrain>/cosia/`).
- **Bâtiments au plus près du réel** : la BD TOPO donne, quand elle les connaît, les matériaux des murs et du toit, l'usage, l'année et la hauteur du faîtage. Le jeu en tire la pente mesurée de chaque toit et un style : pierre calcaire à chaînes d'angle et encadrements avant guerre, reconstruction, pavillon à volets roulants, hangar en bardage, garage, église à lancettes. Ce que la fiche tait est tiré au sort dans des proportions **non vérifiées** ; les formes de toit restent une hypothèse.
- **Photo nette partout où l’on vole (France)** : la photo à 50 cm et l’occupation du sol sont demandées autour de la caméra, plus seulement loin devant le planeur, et l’image se met à jour dès qu’une tuile arrive.
- **Villes au loin** : les bâtiments se voient jusqu’à 12 km, groupés par carrés de 1,6 km au-delà de 2 km (peu d’objets à dessiner, sans ombres).
- **Façades** : fenêtres en creux, pièce visible derrière la vitre (simulée dans le shader, sans géométrie), volets, coulures, soubassement, gouttières, mousses sur les vieux toits. Les maisons en L ou à décrochements ont un toit par aile, et chaque toit prend la couleur vue sur la photo aérienne.
- **Photo fine** : autour du terrain de départ (France seulement), un carré de 1 024 m en BD ORTHO à 25 cm par pixel ajoute son détail à la photo du morceau (`cache/<terrain>/ortho-fine/site.jpg`, environ 2,4 Mo à Falaise, 11 Mo de mémoire graphique en BC1). `--sans-detail` la coupe. Coût en images par seconde non mesuré : pas de carte graphique dans l'environnement de développement.

## Photos du sol en tableaux de textures : un matériau pour 32 morceaux (06/12/2026, chantiers 4 et 5)

Le plancher de coût mesuré plus haut (228 matériaux → 8,8 ms, une trentaine → 7,0 ms) est maintenant levé pour les morceaux **lointains** : leurs photos (128, 256 et 512 px, BC1) sont rangées dans des **tableaux de 32 couches** (`texture_2d_array`), **un matériau par tableau** (une douzaine au lieu de 228) ; la couche du morceau est portée par la seconde coordonnée de texture de ses sommets (`uv_b`), le shader (`ground_detail.wesl`) l'échantillonne. Les photos de 2 048 px des morceaux proches gardent leur matériau. `FG_SANS_TABLEAU=1` rétablit l'ancien rangement (comparaisons).

**Mesuré** (dev, scène complète de Lyon, 720p, `--attendre-terrain`, 2 tours) : **7,87 ms (127 i/s) contre 9,71 ms (103 i/s)** (autres tours : 7,56 / 7,37 contre 8,98 / 9,21) : **−1,8 ms, −19 %** ; en cours de chargement et de survol de nouveaux morceaux (`--pos` au Pilat, 15 s) : moyenne 5,7 à 6,0 contre 7,8 ms, p99 9,5 à 10,5 contre 10,9 ms, pire image 19 à 21 contre 18 ms. **Image identique** à celle sans tableau (même vue fixe : écart moyen 0,98 sur 255, p99 = 9, bruit de dérive du soleil).

![Même vue, sans tableau (haut) et avec tableaux de photos (bas)](docs/images/107-tableau-photos.jpg)

**Deux pièges trouvés en route (consignés pour la suite)** : (1) **Bevy ne met à jour une texture existante que pour son premier niveau de mipmap** (`GpuImage::prepare_asset` réécrit « le niveau 0 » avec la donnée brute) : modifier les octets d'une image à mipmaps donne des morceaux faux ou noirs ; il faut **recréer l'image** à chaque modification ; (2) recréer un tableau de 256 couches coûte une écriture par couche et par niveau (≈ 2 000) soit **40 à 50 ms** d'à-coup ; 32 couches suffisent à le ramener à quelques millisecondes, et **une seule** recréation par image au plus, au plus tous les 4 images par tableau. **Limites** : un morceau fini montre une couche noire jusqu'à quatre images (≈ 60 ms) le temps que son tableau soit renvoyé à la carte (visible seulement sur des morceaux lointains qui apparaissent) ; le plafond est de 48 tableaux (1 536 couches).

**Release (mesuré le 06/12, `--attendre-terrain`, sans anticrénelage)** : à **720p, 6,4 ms (155 à 157 i/s) contre 7,6 à 8,0 ms (125 à 132 i/s)**, soit −1,3 ms (−18 %) ; à **1080p, le gain est faible** (8,1 à 8,8 ms contre 8,7 à 9,6 ms, ≈ −0,3 ms, dans le bruit entre tours) : à cette résolution la carte graphique, pas le nombre de matériaux, limite l'image. **Anomalie non élucidée** : sur une première série de quatre tours en release à 1080p, trois avec tableaux ont montré des à-coups de 250 ms (le plafond du banc ; terrain « prêt » après 5 s seulement), qu'aucun des douze tours suivants (release et dev, avec et sans journal) n'a reproduits ; les tours sans tableau, entrelacés, n'en avaient pas. À surveiller ; `FG_SANS_TABLEAU=1` sert de contre-épreuve.

## Textures de couleur compressées en BC1 (06/12/2026, chantier 5)

Les cartes de **couleur** du catalogue (enduit et tuiles des bâtiments, herbe, terre et asphalte du sol : 2 048 px, sRGB) sont maintenant **compressées en BC1** au chargement (encodeur déjà utilisé pour les photos aériennes) : **4 bits par texel au lieu de 32, soit 8 fois moins de mémoire de carte graphique** (22,4 Mo → 2,8 Mo par carte avec ses mipmaps, **calcul**, non mesuré sur la carte). Les cartes de normales et de rugosité restent en RGBA8 (BC1 les abîmerait ; BC5 ou BC7 serait la bonne voie : **non fait**). **Mesuré** : +0,13 s à la construction de la scène en profil dev ; **écart visuel** entre la capture sans et avec compression : écart moyen 1,7 sur 255 par canal (p99 = 11), **comprenant** la dérive du soleil et des nuages entre deux lancements (ce n'est pas l'erreur de compression seule) ; à l'œil, indiscernable (`docs/images/106-textures-bc1-comparaison.jpg`, gauche RGBA8, droite BC1). `--sans-bc` coupe cette compression comme celle des photos.

![Bâtiments : textures RGBA8 (gauche) et BC1 (droite)](docs/images/106-textures-bc1-comparaison.jpg)

**Reste du chantier 5** : textures virtuelles, BC5/BC7 des normales, chargement par biome, 30 matériaux du catalogue encore inutilisés, KTX2 : **non faits**.

## Manette complète et cible de vrille chiffrée (06/12/2026)

**Manette** : en plus du stick gauche (inclinaison, tangage) et de la gâchette basse droite (aérofreins), les **gâchettes hautes font le palonnier**, **B largue le câble**, la **croix** règle les volets (haut, bas : un cran) et les gaz (gauche, droite), **Y** le train, **X** la vidange du ballast, **Select** la caméra, **Start** la pause (écran des commandes à jour). **Vérifié** : 4 tests de la traduction boutons → intentions (`manette.rs`). **Non essayé avec une vraie manette** (aucun matériel) ; joystick, palonnier à pédales et réaffectation : pas faits (`docs/recherche/25`).

**Vrille** : la cible stricte de 79 m par tour (manuels de planeurs de 16 m) comparait un 21 m à des 16 m et n'était pas justifiée (`docs/recherche/23`). Un **test actif** exige maintenant que la perte par tour du modèle (≈ 122 m) reste dans l'**enveloppe ramenée à 21 m, 74 à 154 m** (six points publiés, loi d'échelle **supposée**, r = 0,22 : indicatif). Le test strict (≤ 79 m) reste ignoré. **Cela ne prouve pas que la vrille est juste** : aucune mesure d'un planeur de 21 m n'a été lue (JS1 et DG-1000S : 403).

## Bilan de vol et « Rejouer » (06/12/2026)

Quand le planeur est posé ou détruit, un **écran de bilan** apparaît après 1,4 s : titre (POSÉ en vert, ACCIDENT en rouge avec la cause : impact, rupture des ailes, flottement), puis les statistiques du vol tirées des instantanés du cœur : **durée, altitude maximale, largage (altitude et instant), gain depuis le largage ou le départ, distance parcourue au sol, variomètre mini et maxi, facteur de charge mini et maxi, vitesse et vitesse verticale au contact**. Deux boutons : **REJOUER CE VOL** (ou Entrée) et **Retour au menu**.

![Écran de bilan après un accident en vol libre](docs/images/101-bilan-de-vol.jpg)

*Capture réelle (vol libre à 25 m sans pilotage : le planeur arrive au sol à 119 km/h, −3,0 m/s, et le simulateur le déclare détruit).* **Corrigé au passage** : la touche **R** relançait le cœur avec le **terrain d'essai** (`Sim::new`) au lieu du sol réel du vol (relief de Lyon), si bien que le planeur rejoué pouvait traverser le relief affiché ou s'arrêter sur un sol invisible ; « Rejouer » et R recréent maintenant le cœur sur le sol réel du vol et remettent la notation de formation à zéro. **Vérifié** : 5 tests (cumul de durée, distance et extrêmes ; saut de position ignoré ; contact gardant la dernière vitesse en vol ; largage noté une fois ; textes), capture réelle. **Limites** : la « distance » est le trajet au sol, pas un circuit FAI ; pas de carte du vol ni de trace IGC affichée (la sortie `--igc` existe à part) ; pas de comparaison à un meilleur vol ; **rejeu non essayé à la main** (écran verrouillé) : seul le calcul du bilan et l'écran sont constatés.

## Réglages : volume et liste des commandes (06/12/2026)

| | |
|---|---|
| ![Réglages avec le volume général](docs/images/98-menu-reglages.jpg) | ![Liste des commandes du clavier et de la manette](docs/images/97-menu-commandes.jpg) |
| **Réglages** : le **volume général** (coupé, 25, 50, 75, 100 %) s'ajoute aux réglages graphiques ; enregistré dans `config/audio.txt`, appliqué au menu et aux sons déjà lancés (le menu de pause a la même entrée, car Bevy ne change pas le volume des sons en cours). | **Commandes** : les touches que le code lit réellement (clavier : vol, vue, moteur de jeu ; manette). **Honnêteté** : la manette ne gère que le stick gauche (inclinaison, tangage) et la gâchette droite (aérofreins) ; palonnier, gaz et volets n'y sont **pas** pris en charge, et les touches ne sont pas réaffectables (écrit sur l'écran). |

**Essais** : 133 tests dont 4 pour la lecture et l'écriture du volume (plafond à 100, valeur illisible, boucle des crans) et 2 pour la liste des commandes (aucune touche en double). **Non vérifié** : l'effet audible du volume (écoute impossible ici) ; seul le réglage et la propagation à `GlobalVolume` et aux `AudioSink` sont testés.

## Le HUD en vol, refait (06/12/2026)

L'ancien affichage était cinq lignes de texte monospace sans accents (« arrete », « mat sort… »). Le nouveau : **quatre grands instruments** (vitesse indiquée, altitude avec hauteur sol, variomètre vert en montée et orange au-delà de −2 m/s avec énergie totale et air, cap avec inclinaison et facteur de charge), un **bandeau d'alerte** sur fond sombre (décrochage, rupture des ailes, flottement, accident, posé), une **fiche d'informations** à droite (remorquage et tension du câble, moteur, formation avec note et remarques, réseau) qui n'apparaît que si elle a quelque chose à dire, et une **ligne d'état** avec l'aide des touches en bas. Barlow, accents, virgule décimale, vrai signe moins ; `H` masque tout.

| | |
|---|---|
| ![HUD en remorquage au-dessus de Lyon-Sud](docs/images/95-hud-v2-remorquage.jpg) | ![HUD pendant une séance de formation : accident après la rupture du faible maillon](docs/images/96-hud-formation-accident.jpg) |
| **Remorquage** : les valeurs sont celles du cœur de simulation (aucun changement de physique). | **Formation** : note, remarque (rupture à 6 m, traction de 0 N pour 4 000 N) et alerte sur fond sombre, lisible sur le ciel. |

**Corrigé au passage** : un vol lancé en ligne de commande construisait son affichage avant le chargement des polices (texte de repli sans accents) ; les polices sont maintenant demandées dès la construction de l'application. **Limites** : mise en page fixe (pas de réglage de taille ni de position), pas de cadrans à aiguilles dans le HUD (ils sont dans le cockpit 3D), mise à l'échelle pour les écrans 4K non essayée.

## Une seule fenêtre, du menu au vol (06/12/2026)

Avant, le menu était un programme à part : il se fermait, puis le simulateur s'ouvrait dans une autre fenêtre. **Maintenant, tout se passe dans la même fenêtre et le même processus** : menu → écran de chargement → vol → pause → retour au menu, sans jamais quitter le programme. Le raccourci du Bureau et un lancement sans argument ouvrent directement le menu.

| | |
|---|---|
| ![Menu principal dans la fenêtre unique](docs/images/88-menu-fenetre-unique.jpg) | ![Écran de chargement : barre continue, étape réelle, conseil](docs/images/86-chargement-fenetre-unique.jpg) |
| **Menu** (état `Menu`) : rebranché sur la fenêtre du simulateur ; sa refonte est décrite juste au-dessus. | **Chargement** : barre continue de 0 à 100 %, étape réelle (préparation des données en fil à part, puis premier anneau de terrain), conseil, décor du menu. Fondu final vers le vol. |
| ![Menu de pause en vol](docs/images/87-pause-en-vol.jpg) | |
| **Pause** (Échap ou Start de la manette) : reprendre, qualité graphique, anticrénelage, plein écran, **retour au menu principal sans relancer**, quitter. Souris, flèches + Entrée, croix directionnelle + A. | |

**Pause automatique** : quand la fenêtre **perd le focus** (Alt+Tab, clic ailleurs), le vol se met en pause (menu de pause ouvert) au lieu de se poursuivre sans pilote ; pas pendant le chargement, ni après la fin du vol, ni pour les captures et les bancs. **Vérifié** : la décision (4 cas) par un test ; **non essayé à la main** (écran verrouillé : pas de focus à retirer).

**Comment c'est fait** : trois états Bevy (`AppState::Menu`, `Loading`, `Flight`). `session::prepare` charge relief, bâtiments, forêts, eau, photos et le cœur de simulation (dans un fil à part, avec sa progression) ; `Prepared::install` pose le résultat dans le monde sur le fil principal ; les systèmes du vol se construisent en entrant dans `Flight` et **tout ce qu'ils ont créé est détruit en le quittant** (essai : 5 allers-retours menu → vol → menu de suite, **2 482 entités retirées à chaque tour**, aucune fuite d'entités). Les vols lancés en ligne de commande (captures, bancs, `--sans-menu`) gardent leur chemin d'avant : leurs mesures ne changent pas.

**Mesures (dev, Lyon complet, portable bridé)** : la préparation des données prend **1,0 s** (le relief fin est lu à la demande, le bâti 0,6 s) ; la construction de la scène **2,1 s** ; le premier anneau de terrain (24 morceaux) **≈ 16 s** en profil dev, pendant lesquelles l'écran reste fluide (images de 16 à 18 ms). **Honnêteté** : ce n'est pas « 48 s → 18 s » à critère égal : avant, la capture attendait que *tous* les morceaux (y compris lointains) soient faits ; le chargement s'arrête maintenant dès que le premier anneau est prêt, le reste se charge en vol. Le temps du terrain en release n'est pas encore mesuré.

**Options d'essai** : `--vol-auto <options du simulateur>` (le menu lance ce vol seul après 1,5 s), `--retour-menu-apres <s>` (retour au menu après ce temps de vol), `--ouvrir-pause <s>`, `--ecran-capture <fichier> <s>` (photographie la fenêtre quel que soit l'état), variable `FG_CHRONO=1` (jalons de la construction et du chargement).

## Dernières captures (01/12/2026)

*Prises par le simulateur lui-même, la caméra fixe (`--cam-fixe`) permettant enfin des vues rapprochées. Chaque image est détaillée, avec ses limites, plus bas.*

| | |
|---|---|
| ![Maison à 18 m : sans textures (gauche), avec enduit et ardoise CC0 : couleur, normale, rugosité (droite)](docs/images/80-textures-libres-normales.jpg) | ![Cumulus : éclairage d'avant, éclairage corrigé, diffusion multiple (même nuage)](docs/images/77-cumulus-diffusion-multiple.jpg) |
| **Textures libres** (ambientCG, CC0) : relief éclairé des tuiles et crépi du mur, luminosité préservée. Taille réelle des répétitions : hypothèse. | **Cumulus** : défaut d'éclairage corrigé, diffusion multiple approchée (luminosité 180 → 190 → 202). Pas de vraie diffusion multiple. |
| ![Immeuble réel à 25 m : palier simple (haut), balcons (bas)](docs/images/67-immeuble-balcons-capture.jpg) | ![Ciel de cumulus à bourgeons vu du sol](docs/images/72-ciel-cumulus-bourgeons.jpg) |
| **Balcons** sur un immeuble réel (deux étages) ; la capture a révélé un étage enterré, corrigé. Façade « sud » du modèle = côté −v, pas le sud réel. | **Cumulus à bourgeons** : union de six boules, −18 % d'images. Option `--nuages-vol`. |
| ![Plan d'eau réel à 3 m : ancien aspect (haut), eau animée (bas)](docs/images/68-etang-eau-animee.jpg) | ![Rivière réelle à 3 m : sans berges (haut), avec berges (bas)](docs/images/69-riviere-berges-capture.jpg) |
| **Eau** : ciel réfléchi et ondulations. Mouvement et reflet du soleil non constatés (images fixes). | **Berges de rivière** : bandes brunes plates. Celles des étangs sont désactivées (elles recouvraient la rive de la photo). |
| ![Même maison : sans tuiles (gauche), avec tuiles (droite)](docs/images/66-tuiles-toit-avec-sans.jpg) | ![À 1 450 m : gros cumulus à bourgeons et base plate](docs/images/75-cumulus-a-la-base.jpg) |
| **Tuiles procédurales** : rangées, joints décalés, variation de ton ; fondu avec la distance. | **Cumulus à la base de la couche** : lobés, base plate. Couche non traversée. |

## Nouveautés des 30/11 et 01/12/2026 (tout est dans `main`)

![Le soleil réel de Lyon se déplace : 7 h, 11 h, 17 h UTC](docs/images/gif-soleil-mobile.gif)

**Soleil mobile** : position réelle à Lyon (mois et heure de la partie), qui avance avec la simulation ; ciel, lumière, nuages et **ombres cuites** (bâtiments, arbres) suivent, le sol étant recuit petit à petit en tâche de fond.

![Les trois vues cockpit : décor seul, décor + fil de laine, cockpit](docs/images/gif-vues-cockpit.gif)

![Cockpit intérieur : planche de bord, cadrans animés, verrière transparente, fil de laine](docs/images/43-vue-cockpit.jpg)

**Cockpit intérieur** : planche de bord avec **cadrans animés** (badin, variomètre, altimètre, compas), verrière transparente, manche, palonnier et leviers animés par les commandes, corps du pilote (modèles **génériques et provisoires** générés par script Blender, pas ceux d'un planeur réel ; valeurs des cadrans NON VÉRIFIÉES).

Le regard est libre : **clic droit + souris** pour regarder autour (clic du milieu pour revenir devant), ou `--regard <lacet> <tangage>` ; le suivi de tête (OpenTrack, TrackIR) écrira dans le même réglage. En baissant les yeux : jambes et harnais du pilote, main sur le manche (animé), poignées d'aérofreins (bleue) et de largage (jaune), consoles en carbone.

![Cockpit vu en baissant les yeux : pilote, manche, harnais, poignées](docs/images/44-cockpit-regard-bas.jpg)

**Trois vues cockpit** (touche `C`) : **décor seul** (pour ceux qui ont un cockpit réel et ne veulent que le paysage), **décor + fil de laine**, et **cockpit intérieur** ; tête du pilote réglable au pavé numérique, fil de laine animé par le dérapage réel. Le **multi-projecteurs** (`--vues`) est en place (zone de fenêtre, lacet et champ par vue) :

![Trois vues côte à côte pour trois projecteurs](docs/images/40-trois-ecrans.jpg)

| | |
|---|---|
| ![Ascendances affichées par la touche O](docs/images/36-ascendances-touche-o.jpg) | ![Détail fin du sol par shader](docs/images/35-detail-sol-shader.jpg) |
| **Touche O** : les ascendances réelles du modèle (colonnes colorées par la force de la montée) | **Détail fin du sol** par shader (herbe, sillons, mottes), sans texture en plus |
| ![Arbres 3D, photos à 0,5 m et nuages blancs](docs/images/31-nuages-blancs-arbres-detail.jpg) | ![Rétroviseur du remorqueur en vrai miroir](docs/images/26-retroviseur-remorqueur.jpg) |
| **Arbres 3D** (BD TOPO) et **photos à 0,5 m** sur 6,4 km autour de la piste | **Rétroviseur** du remorqueur en vrai miroir, note de formation dans le HUD |

![Le menu : les scènes du simulateur s'enchaînent derrière les boutons](docs/images/gif-menu-scenes.gif)

**Nouveau menu principal** : lancé **sans argument** (ou `--menu`), des **scènes réelles du simulateur** (remorquage à Corbas, cockpit, survol de Lyon-Est…) s'enchaînent en fondu avec un lent travelling, une colonne de **boutons animés** (entrée en cascade, survol) à gauche. **« JOUER »** ouvre la **carte de France** : on clique un aérodrome, on prépare le vol (remorqueur, mois, heure, journée, aide) puis **« DÉCOLLER »** lance le simulateur avec les bonnes options. Souris, ou flèches + Entrée + Échap (gauche/droite : aérodrome suivant). `--reglages` ouvre directement les réglages graphiques (qualité, anticrénelage, netteté, détail du sol, distance des arbres, enregistrés dans `config/graphismes.txt`), `--carte` la carte, `--sans-menu` force le simulateur seul ; toutes les options en ligne de commande existantes marchent comme avant.

| | |
|---|---|
| ![Carte de France des aérodromes](docs/images/47-menu-carte-france.jpg) | ![Réglages graphiques](docs/images/46-menu-reglages.jpg) |
| **Carte de France** (contour IGN simplifié, aérodromes OurAirports) : seul **Lyon-Corbas** a ses données, les autres sites sont affichés mais **non simulés** (le menu le dit : « DONNÉES ABSENTES ») | **Réglages graphiques** : un clic fait défiler les valeurs |

**Ce qui n'est pas fait** : pas de vidéo mp4 (Bevy ne la lit pas ; les scènes sont des images en travelling), pas de manette, pas de choix du planeur (un seul modèle provisoire), pas de résolution ni de plein écran, liste des sites choisie par l'équipe **NON VÉRIFIÉE** par la FFVP, libellés sans accents (police de l'interface).

**Caméra fixe (`--cam-fixe x y agl az el`)** : une caméra immobile au point (x, y) du repère local, `agl` mètres au-dessus du sol, regard `az` degrés (sens horaire depuis le nord) et `el` degrés au-dessus de l'horizon, quel que soit le vol ; le terrain se charge autour d'elle. Pour les captures rapprochées que le vol rasant ne permettait pas (jusque-là, `--pos` ne posait pas la caméra où je voulais). **Vérifié** : 2 tests (nord = −z, est = +x, sud = +z, ouest = −x et zénith = +y du repère de rendu, vecteur unitaire ; hauteur au-dessus du sol exacte et position qui suit l'origine de rendu) et des captures réelles (ci-dessous). La maison est celle que liste le test ignoré `lister_maisons_proches` (à (−293, 15), 21,8 m de long, 4,6 m de haut).

**Tuiles des toits en pente** (`toits_tuiles.rs` + `toits_tuiles.wesl`, matériau étendu des bâtiments) : les pans inclinés reçoivent par shader des **rangées de tuiles** (0,34 m le long du pan, ombre sous le bord de chaque rangée), des **joints verticaux décalés d'une demi-tuile** d'une rangée à l'autre (tuiles de 0,26 m) et une **variation de ton** par tuile, sans texture. Le pan est reconnu à sa pente (cosinus de l'inclinaison de 0,5 à 0,96) : murs et toits plats ne sont pas touchés. Le motif s'efface de 40 à 220 m et quand une tuile approche un pixel (retour à la teinte moyenne, pas de scintillement). `--sans-tuiles` le coupe. **Vérifié** : 3 tests (une rangée vaut bien 0,34 m mesurée le long du pan à 20°, 30° et 40° ; une tuile fait 0,26 m ; le joint est décalé d'exactement une demi-tuile à la rangée suivante ; réglages bornés), et **la capture rapprochée ci-dessous** (caméra fixe à 9 m de haut, 18 m de la maison, sans tuiles à gauche, avec à droite : rangées, joints décalés et variation de ton lisibles sur tous les pans, y compris la petite pente grise). **Trois ratés en route, tous corrigés** : `alias` est un mot réservé de WGSL ; un premier cadrage en vol rasant était trop loin ; surtout, **mon extinction anticrénelage annulait tout le motif** (la mesure à `fwidth` dans un bloc à branchement variable, puis un seuil trop sévère) : une capture sans cette extinction a montré le motif, qui a été retrouvé avec une empreinte de pixel exacte (`dpdx`/`dpdy`, mesurée avant tout branchement) et un fondu de 2,5 à 1 pixel par tuile. **Coût** : médiane de 5 tours alternés à 720p, 137 i/s avec les tuiles contre 136 sans : **non mesurable**. **Honnêtement** : tailles, contrastes et variation de ton sont des valeurs d'essai **NON VÉRIFIÉES** (aucune tuile réelle mesurée, aucune comparaison à des photos de toits) ; vu d'en haut et de loin le motif s'éteint (c'est voulu) ; les pans viennent de la géométrie générée (hypothèse de forme déjà signalée), pas de la BD TOPO ; pas de faîtière ni de rive ; murs et toits plats sans détail nouveau.

![Toit d'une maison de Corbas à 18 m : sans tuiles (gauche), avec tuiles, joints décalés et variation de ton (droite)](docs/images/66-tuiles-toit-avec-sans.jpg)

**Berges des rivières** : chaque ruban de rivière reçoit de part et d'autre une **bande de berge** de 2 m (sol humide brun sombre, translucide à 55 %, `river_bank_mesh`), à la même altitude que le ruban, rattachée à la cellule d'eau comme enfant. `--sans-berges` les coupe. **Vérifié** : 3 tests du cœur (aires exactes : ruban 1 000 m², berges 400 m² pour 100 m × 10 m et 2 m de berge ; chaque triangle regarde vers le haut ; berges strictement hors du ruban (|z| de 5 à 7 m) ; refus des largeurs nulles, négatives ou non finies et des rivières dégénérées ; un coude sans valeur non finie), le refactor de `river_mesh` en nœuds partagés n'a cassé aucun test existant (les 9 tests d'eau passent), et l'image ci-dessous : **rendu du maillage généré hors du moteur** (export OBJ par un test ignoré, tracé Python : ce n'est **pas** une capture du simulateur). **Constatées dans le simulateur (01/12, `--cam-fixe`)** : image `69-riviere-berges-capture.jpg` ci-dessous, une vraie rivière de la BD TOPO à 1,3 km de la piste vue de 3 m de haut, sans berges en haut (le ruban seul) et avec en bas : deux bandes brunes bordent le ruban de chaque côté. **Constat honnête** : les berges ressemblent à des bandes brunes plates et unies aux bords nets (« ruban adhésif »), sans transition ni végétation ; la largeur de cette rivière vient de la valeur de repli de 2,5 m (la BD TOPO ne la donnait pas), donc les berges de 2 m sont aussi larges que la rivière. **Non mesuré** : le coût. **Honnêtement** : largeur (2 m), couleur et opacité **supposées** (la BD TOPO ne donne pas les berges) ; la berge est plate à la hauteur du ruban (pas de talus, pas de pente) ; les plans d'eau n'ont pas de berge, seulement les rivières.

![Rivière sinueuse : ruban (bleu) et berges (brun), maillage généré](docs/images/65-riviere-berges-maillage.jpg)

![Rivière réelle à 3 m : sans berges (haut), avec berges brunes de chaque côté du ruban (bas)](docs/images/69-riviere-berges-capture.jpg)

**Berges des plans d'eau (`--berges-etangs`, désactivées par défaut)** : `pond_bank_mesh` pose une bande de 2 m le long de chaque anneau, du côté opposé à l'eau (vers l'extérieur pour la rive, vers l'intérieur d'une île). **Vérifié** : 3 tests (couronne de 2 m autour d'un disque de 50 m, aire à 3 % près, triangles vers le haut, dans les deux sens d'anneau, tout point entre 50 et 52 m du centre ; berge d'île dans l'île et pas dans l'eau ; refus des largeurs invalides, anneaux dégénérés, anneau explicitement fermé) et la capture ci-dessous (étang réel de la BD TOPO à 215 m de la piste, caméra fixe à 3 m). **Verdict honnête de la capture : elles dégradent le rendu de cet étang.** Sans berge (haut), la photo aérienne montre déjà une rive claire naturelle ; avec (bas), mon bandeau brun uni **recouvre cette rive** et laisse voir des angles polygonaux aux extrémités. Les berges de **rivière** (là où la photo ne montre rien) restent actives par défaut ; celles des plans d'eau sont donc **optionnelles** (`--berges-etangs`). **Pas fait** : une berge qui prolongerait la couleur de la photo au lieu d'une couleur unie, des berges arrondies.

![Étang réel à 3 m : sans berge, la rive claire de la photo (haut) ; avec berge brune, rive recouverte (bas)](docs/images/73-etang-berge-optionnelle.jpg)

**Cumulus à bourgeons (`--nuages-vol`, style 2 par défaut ; `--sans-bourgeons` pour l'ancien ellipsoïde)** : les gros cumulus étaient des ellipsoïdes lisses. La forme est maintenant l'**union lissée de six boules** (centres dans le tiers supérieur de l'ellipsoïde, rayons de 0,36 à 0,56, tirés de la graine **stable** du nuage donc fixes pendant sa vie), avec 55 % du cœur ellipsoïdal pour garder le nuage compact : un profil de chou-fleur. Images ci-dessous : sans bourgeons (haut) et avec (bas), même ciel et même instant ; puis le ciel entier. **Vérifié** : 1 test (choix du style : bourgeons par défaut, `--sans-bourgeons`, `--nuages-simple` l'emporte) et les captures. **Premier essai trop lent : −33 %** (médiane 108 contre 162 i/s, boucle sur un tableau à indexation dynamique) ; **boucle déroulée à indices constants : −18 %** (médiane 133 contre 162 i/s, 5 tours alternés à 720p, `--agl 1500`), avec des valeurs isolées à 89 et 111 : sous le plancher de 120 i/s par moments, d'où l'option de repli ; les nuages volumétriques restent **optionnels**. **Honnêtement** : mieux que des ellipsoïdes, **pas encore des cumulus de simulateur haut de gamme** (six boules seulement, pas de bourgeons secondaires, pas de volutes, pas de diffusion multiple, ventre gris uni) ; jugement à l'œil seulement, aucune comparaison mesurée à des photos de ciel ; le **mouvement** (naissance, mort) du nouveau profil n'est pas filmé.

![Cumulus : ellipsoïdes lisses (haut) et bourgeons (bas)](docs/images/71-cumulus-bourgeons.jpg)

![Ciel de cumulus à bourgeons vu du sol](docs/images/72-ciel-cumulus-bourgeons.jpg)

**Nuages : premiers cumulus observés et séquence (01/12, `--cam-fixe`)** : jusqu'ici aucune de mes captures n'avait de nuage (mauvaise heure, voir plus haut). **À l'heure par défaut** (sans `--mois/--heure`), caméra fixe au sol regardant le ciel (`--cam-fixe 0 0 5 45 28 --nuages-vol`), le modèle forme un **champ de cumulus** (une cinquantaine visibles). Image ci-dessous : à 12 s (haut gauche), 30 s (haut droite), 60 s (bas gauche) et 90 s (bas droite) après le début. **Artefacts de régénération** : **aucun saut ni apparition brusque** visible : sur 6 images à 1 s d'écart (de 12 à 17 s) le champ est strictement identique (2,8 % de pixels nuageux à chaque image), et de 12 à 90 s les mêmes nuages **dérivent doucement et évoluent** sans disparaître ni réapparaître (2,8 à 2,9 %). **En vol dans le champ (01/12)** : trois captures de la vue de poursuite à 6, 30 et 60 s, planeur à 1 000 m au-dessus du sol (`--agl 1000 --nuages-vol`, heure par défaut), image ci-dessous. Le planeur reste **sous la couche** (base des cumulus vers 1,4 km) : le champ s'étend devant et au-dessus, les cumulus (bourgeons) sont cohérents d'une prise à l'autre et **aucun nuage n'apparaît ni ne disparaît brusquement** dans ces trois instants (part de pixels nuageux de 1,9 à 5,2 % selon la direction du regard). **Limite** : trois images espacées de 24 à 30 s ne peuvent pas montrer un saut d'une image ; je n'ai pas **traversé** la couche (vol à son niveau) ni suivi le renouvellement du parc (à 22 km du planeur).

![Survol : vue de poursuite à 6, 30 et 60 s, cumulus au-dessus de Lyon-Sud](docs/images/74-survol-cumulus.jpg)

**Catalogue de 32 textures CC0 en 2K, utilisé par les bâtiments (`tools/telecharger-textures.ps1`)** : sur ta consigne du 01/12 (50 Go chez le joueur et streaming acceptés), un **agent Sonnet** a constitué le catalogue (PR #142) : 32 matériaux ambientCG en **2K** (7 murs, 8 toits, 13 sols, 4 routes), `assets/textures/manifeste-ambientcg.json` (identifiants, tailles, **SHA-256 des zips**, luminosité moyenne et écart relatif **mesurés**), un script de téléchargement qui **refuse tout zip dont l'empreinte diffère** (testé avec une empreinte volontairement fausse), 32 lignes de registre avec le texte de licence CC0, et **aucun fichier lourd dans git** (`assets/textures/catalogue/` est ignoré ; seuls ~15 Ko de manifeste sont versionnés). Le téléchargement complet prend **161 s pour 895 Mo de zips, 524 Mo extraits**. **Contrôles que j'ai faits sur son travail** : retéléchargement indépendant d'un zip (RoofingTiles013A) : SHA-256 **identique** ; relecture du diff (6 fichiers, aucun binaire) ; planche de contact des huit toits, qui a révélé **une erreur de nom** : « RoofingTiles013A » était étiqueté « Tuiles rouges » alors que c'est une **ardoise gris charbon**, corrigé dans le manifeste et le registre. **Dans le moteur** (cette PR) : les bâtiments **préfèrent le catalogue 2K** quand il est présent (enduit « PaintedPlaster017 », **toits en terre cuite « RoofingTiles014A »** au lieu de l'ardoise) et retombent sur les fichiers 1K versionnés sinon ; la **luminosité moyenne et l'écart relatif sont désormais mesurés au chargement** (plus de constante codée par texture) et le gain du détail s'en déduit (cible 12 % sur les murs, 20 % sur les toits, borné de 0,5 à 3). Image ci-dessous (même maison, **sans textures**, **repli 1K à ardoise**, **catalogue 2K à terre cuite**) : les pans du toit ont des **colonnes de tuiles à recouvrement** nettes, proches d'un vrai toit de tuiles. **Coût** : 136 i/s dans les deux cas (4 tours alternés à 720p) ; **mémoire du processus : 1 847 Mo contre 1 719 Mo, soit +128 Mo pour deux matériaux** (couleur, normale, rugosité, non compressés) : **à 32 matériaux il faudra de la compression BC et un chargement par biome** (voir TODO). **Honnêtement** : la taille physique d'une répétition est **inconnue** (l'API d'ambientCG renvoie 0 : hypothèses de 2 m et 2,5 m inchangées) ; la répétabilité des matériaux n'a été vue que sur des aperçus ; seuls deux matériaux du catalogue sont branchés (les 30 autres ne servent encore à rien) ; chaque bâtiment reçoit les mêmes matériaux (pas de variété par maison, pas de brique) ; la **première comparaison 1K contre 2K était fausse** (`Rename-Item` avait échoué : les deux prises utilisaient le catalogue), refaite avec un masquage vérifié.

![Même maison : sans textures (gauche), repli 1K à ardoise (milieu), catalogue 2K à terre cuite (droite)](docs/images/84-catalogue-2k-toits.jpg)

**Relief RGE ALTI à 5 m autour de Corbas (`--sans-relief-fin` pour le couper)** : le relief chargé jusqu'ici était de la BD ALTI à 25 m interpolée (voir « Relief » dans les limites). Un premier patch de **121 tuiles de 1,28 km à 5 m** (14 × 14 km autour de l'aérodrome, 30,5 Mo, téléchargé en **95 s** par `tools/telecharger-mnt.ps1 -Couche ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES -Maille 5 -Dossier data\mnt-5m -OuestKm 6.4 -EstKm 6.4 -SudKm 6.4 -NordKm 6.4`) est posé **par-dessus** le relief de base : s'il est présent dans `data/mnt-5m`, le moteur l'utilise sans option. **Fondu de 600 m** (`fg_zone::tile::Blend`, testé : nul dehors, plein dedans, monotone, sans marche) pour qu'il n'y ait pas de couture : mesuré sur le patch, le RGE ALTI est **0,8 m plus bas en moyenne** que la BD ALTI (|écart| moyen 1,4 m, écart-type 1,8 m, jusqu'à 25 m aux carrières et canaux), donc un raccord brutal créerait une marche. `load_mosaic_over` (terrain de repli au choix) rend la pose possible sans changer `load_mosaic`. Image ci-dessous (la carrière à 1,1 km à l'est de la piste, caméra à 60 m ; **en haut le relief à 25 m, en bas à 5 m**) : avec le 5 m, la carrière a ses **gradins et ses talus d'excavation**, aplatis dans la version 25 m. **Coût** (4 tours alternés, 720p) : **137 i/s dans les deux cas**, mémoire du processus **+19 Mo** (1 870 contre 1 851 Mo). **Vérifié** : fg-zone 131 tests verts (dont le fondu et le repli), capture. **Honnêtement** : l'aérodrome passe **0,8 m plus bas** en moyenne (conséquence du changement de source, pas une erreur) ; le patch seul laissait le reste à 25 m (voir la section suivante pour le corridor entier) ; le maillage de terrain (`--maille`) n'a pas été revu pour en tirer parti ; les textures de sol cuites et les bâtiments suivent le nouveau relief mais **les photos n'ont pas été recalées** ; le sens du relief a été **vérifié sur la carrière** mais pas contre un profil mesuré.

![Carrière à 1,1 km à l'est de Corbas : relief à 25 m (haut) et RGE ALTI à 5 m (bas)](docs/images/85-relief-5m-carriere.jpg)

**Relief à 5 m sur tout le corridor Lyon–Pilat, chargé à la demande (`fg_zone::real::LazyMosaic`)** : le patch de Corbas tenait en mémoire, pas le corridor (≈ 870 Mo). `load_mosaic_lazy` ne lit au démarrage que **l'index des fichiers** ; chaque tuile (132 Ko décodée) est lue au **premier accès**, puis gardée dans un **cache de 512 tuiles au plus** (≈ 68 Mo), les plus anciennes étant évincées ; une tuile illisible donne le terrain de repli **sans panique et sans relecture**. **Testé** : mêmes hauteurs que la version complète, cache borné, aucune relecture pour 50 accès, huit fils concurrents sans blocage ni valeur fausse, fichier corrompu, repli hors couverture (15 tests de `real`). **Données** : **2 912 tuiles** de 1,28 km (**65,5 × 71,7 km**, de −40,9 à +25,6 km est-ouest et de −46,1 à +25,6 km nord-sud autour de la piste), **740 Mo** sur disque, téléchargées en **≈ 45 min** sans un seul échec (hors du dépôt : `tools/telecharger-mnt.ps1 -Couche ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES -Maille 5 -Dossier data\mnt-5m`). **Coût** (4 tours alternés, 720p, debug) : **130 i/s avec contre 129 sans**, p99 **10,5 ms dans les deux cas**, pire image **19,1 contre 18,8 ms** ; mémoire du processus **1 914 contre 1 868 Mo (+46 Mo)** ; fabrication d'un morceau de terrain **275 contre 265 ms** par appel (tâche de fond, **+4 %**). **À froid**, le premier lancement (fichiers pas encore dans le cache du disque) tombe à **82 i/s** avec p99 18,6 ms et pire image 25,5 ms : les lectures de tuiles se font **dans le fil qui interroge le relief** (terrain, physique). **Écart mesuré au Pilat** (8 km autour de la Crête de la Perdrix, 40 000 points) : **|écart| moyen 3,1 m, écart-type 4,1 m, jusqu'à 33 m** sur les versants. **Visuellement, la différence y est faible** : en vue rasante à 120 m, l'écart moyen de pixel entre les captures avec et sans relief fin est de **2,1 à 3,0 niveaux sur 255**, même avec `--maille 256` (8 m) ; je **ne présente donc pas** ces captures comme une preuve : la carrière de Corbas (gradins) reste la démonstration nette. Le gain réel est dans le **relief physique** (altitudes de collision, pentes pour l'ascendance de pente), **non encore mesuré en vol**. **Honnêtement** : au-delà du corridor, le relief reste à 25 m ; le maillage par défaut (32 m) ne peut pas afficher le détail de 5 m ; les lectures sont synchrones (à-coup possible au premier survol d'une tuile, **non mesuré en vol**) ; `min_h` et `max_h` ne sont plus calculés (NaN) ; aucun préchargement par direction de vol ; les tuiles `.fgt` (codec 3) sont gérées mais **le corridor n'a pas été compressé** (740 Mo en BIL).

**Relief éclairé du sol par les normales (même option `--sans-textures-libres`)** : les normales (OpenGL, linéaires) d'herbe, de terre et d'asphalte, déjà dans les zips ambientCG, sont ajoutées (trois lignes de plus au registre). Le sol étant **cuit** (sans éclairage par pixel), on ne peut pas les passer au moteur de lumière : le shader calcule à la place l'**éclairement de la normale perturbée moins celui du sol plat**, avec la **direction réelle du soleil** (même vecteur que l'ombrage du micro-relief, nul au zénith et sous l'horizon), pondéré par la classe de sol, et l'applique à la luminosité. Image ci-dessous (l'herbe de l'aérodrome à 2 m, **à 18 h** pour un soleil bas ; sans en haut, avec en bas) : le grain d'herbe a maintenant un **relief éclairé** ; contraste de détail **×3** (écart-type 5,5 → 16,2), luminosité moyenne **conservée** (rapport 0,974). **Vérifié** : le test des textures du sol couvre les jeux couleur et normale, shader compilé, capture. **Coût non mesurable** (5 tours alternés à 720p, 25 m : médiane 128 i/s avec contre 129 sans). **Honnêtement** : c'est un **ombrage**, pas un éclairage complet : pas d'ombres portées, pas de spéculaire, **la rugosité n'est pas utilisée** (le sol cuit n'en a pas) ; le sens bosse/creux dépend de la convention OpenGL de la normale et du passage « haut de l'image = sud » **non contrôlés** (si l'un est inversé, le relief est creux au lieu d'être en saillie) ; le gain est fixé à 0,9 (valeur d'essai) ; tailles de répétition toujours hypothétiques ; la « terre » reste un sol forestier moussu ; les fichiers de normales pèsent 2 à 2,5 Mo chacun (≈ 6,8 Mo en plus dans le dépôt).

![L'herbe de l'aérodrome à 2 m, 18 h : sans (haut), avec textures et relief par les normales (bas)](docs/images/83-sol-relief-normales.jpg)

**Textures libres du sol (même option `--sans-textures-libres`)** : trois matières CC0 d'**ambientCG** (« Grass 004 », « Ground 037 » : terre et sous-bois, « Asphalt 031 », 1K, couleur seulement, trois lignes de plus au registre avec les empreintes SHA-256 des zips) modulent la **luminosité** de la photo aérienne près de la caméra. Chaque matière est projetée dans le monde (plan est-nord, mipmaps en lumière linéaire) et pondérée par la **classe de sol déjà estimée d'après la couleur de la photo** (vert → herbe, nu → terre, gris → asphalte), normalisée par sa luminosité linéaire moyenne mesurée (0,145 ; 0,302 ; 0,198) avec un gain de 0,8 ; elle s'efface avec la distance comme le reste du détail du sol. Image ci-dessous : l'herbe de l'aérodrome vue de 2 m, **sans** (haut, flou lisse) et **avec** (bas, grain d'herbe fin) ; luminosité moyenne **préservée** (rapport 0,991), contraste de détail **doublé** (écart-type 4,7 → 9,9). **Vérifié** : 1 test (drapeaux de présence, force bornée), compilation du shader, capture. **Coût non mesurable** (5 tours alternés à 720p, 25 m : médiane 114 i/s avec contre 111 sans). **Honnêtement** : **couleur seule** (pas de normale ni de rugosité pour le sol, donc pas de relief éclairé) ; la classe de sol vient toujours **de la couleur de la photo**, pas de la BD TOPO ; la **taille réelle** d'une répétition (1,5 m ; 2 m ; 2 m) est une **hypothèse NON VÉRIFIÉE** ; la « terre » de ces textures est un **sol forestier moussu** (feuilles, mousse), donc le sol nu agricole n'a pas son vrai grain ; un premier cadrage tombait dans une zone d'ombre cuite (presque noire, sans textures non plus), écarté ; le grain est **lisible mais subtil** sur cette image.

![Herbe de l'aérodrome à 2 m : sans textures libres (haut), avec grain d'herbe CC0 (bas)](docs/images/82-sol-textures-libres.jpg)

**Normales et rugosité des textures libres (même option `--sans-textures-libres`)** : l'enduit et l'ardoise sont maintenant des jeux complets **couleur + normale + rugosité** (quatre fichiers ajoutés au registre, mêmes zips ambientCG, CC0). La normale perturbe la normale du pixel avec un **repère tangent analytique** (mur : horizontale × altitude ; toit : en travers et le long du pan), la rugosité varie **autour de la rugosité de base** (0,9) sans la changer en moyenne. Les normales et rugosités sont chargées en **linéaire** (`Rgba8Unorm`) avec leurs mipmaps (moyenne sans gamma, testée). **Constaté** (image ci-dessous, même maison, sans à gauche, avec à droite) : les pans du toit ont un **vrai relief éclairé** (lignes de tuiles dans le sens de la pente, bien visibles sur le pan sombre et le pan gris) et le mur un **crépi granuleux** ; luminosité moyenne préservée (rapports 1,02 sur le mur, 1,04 et 1,01 sur les pans). **Coût négligeable** : médiane de 5 tours alternés, 136 i/s avec contre 138 sans. **Honnêtement** : **le sens du relief (bosse ou creux) n'est pas contrôlé** (convention OpenGL supposée ; si elle est inverse, les tuiles sont creuses au lieu d'être en saillie : à vérifier sur un cliché de toit réel) ; la brillance de la rugosité n'est pas lisible sur ces captures (soleil sans reflet net) ; le crépi du mur a un **aspect un peu bruité** (points clairs) ; la taille d'une répétition reste une hypothèse (2 m et 2,5 m) ; ardoise sombre appliquée à des toits de teinte tuile ; **déplacement (relief géométrique) et occlusion ambiante non utilisés**.

![Même maison à 18 m : sans textures libres (gauche), avec couleur, normale et rugosité CC0 (droite)](docs/images/80-textures-libres-normales.jpg)

**Vraies textures libres sur les bâtiments (`--sans-textures-libres` pour les couper)** : première texture de matière **réelle** du projet (jusqu'ici tout était procédural). Deux fichiers CC0 d'**ambientCG** (licence « Creative Commons CC0 1.0 Universal », texte lu sur leur page de licence, lignes ajoutées à `assets/REGISTRE.md` avec l'empreinte SHA-256 du zip d'origine) : **enduit** (« Painted Plaster 017 ») projeté sur les murs et **ardoise** (« Roofing Tiles 013 A ») sur les pans de toit, 1K, en JPG. Elles sont projetées dans le monde (mur : horizontale × altitude, toit : le long du pan et en travers), avec une chaîne de **mipmaps** en lumière linéaire et de l'anisotropie 8, et **ne modulent que la luminosité** de la teinte déjà choisie (la palette des bâtiments est conservée), normalisée par la luminosité linéaire moyenne de chaque texture (0,525 et 0,0269, mesurées). Image ci-dessous (même maison, même instant, sans à gauche, avec à droite) : le toit a une vraie variation de matière et le mur du pignon un grain fin ; **luminosité moyenne préservée** (rapports mesurés 0,98 sur le mur, 1,04 et 1,00 sur les pans). **Vérifié** : 2 tests (chaîne de mipmaps : tailles, conservation de la lumière moyenne, alpha ; fichier absent : pas de texture, drapeaux de présence), compilation du shader, captures. **Coût** : non mesurable (5 tours alternés à 720p : médiane 135 i/s avec contre 113 sans). **Défauts trouvés en route** : ma première comparaison était **fausse** : sans les textures, Bevy remplace une texture absente par du blanc, et le shader divisait 1,0 par la moyenne (0,525), éclaircissant murs et toits de 90 % à 150 % dans l'image « sans » ; corrigé par des drapeaux de présence par texture (testés), et `update_origin` écrasait ces drapeaux (corrigé). **Honnêtement** : **la taille réelle d'une répétition de chaque texture n'est pas connue** (2 m pour l'enduit, 2,5 m pour l'ardoise : hypothèses **NON VÉRIFIÉES**) ; **seule la couleur** est utilisée (ni normale, ni rugosité, ni occlusion : les fichiers sont dans les zips d'ambientCG, non importés) ; l'enduit ne varie que de 3,8 % en luminosité, d'où un gain de 3 ; l'ardoise sombre module aussi des toits de teinte tuile (la teinte reste celle de la palette) ; pas de brique (téléchargée et écartée faute d'usage) ; ce n'est **pas** la façade réelle d'un bâtiment précis.

![Même maison à 18 m : sans textures libres (gauche), avec enduit et ardoise CC0 (droite)](docs/images/79-textures-libres-mur-toit.jpg)

**Phase vers l'avant des cumulus (`--sans-phase` pour l'ancien)** : la lumière qui traverse un nuage vers l'observateur est renforcée quand on regarde près du soleil (liseré argenté des bords). Lobe de Henyey-Greenstein (g = 0,5) ramené à 1 de côté (11,2 face au soleil, 0,41 dos au soleil), dont j'applique **le quart** au soleil direct, gain borné à 3. **Vérifié** : le shader compile et la capture ci-dessous (même nuage, soleil à 15° au-dessus de lui : sans phase à gauche, avec à droite). **Effet : discret** : luminosité moyenne du nuage **208 → 213** (+2,5 %), bords un peu plus blancs ; **pas de vrai liseré visible** à cette distance et à cette taille. **Coût non concluant** (5 tours alternés : médiane 134 avec contre 162 sans, mais des valeurs isolées de 85 à 92 des deux côtés ; l'opération ajoutée est un `pow` par échantillon éclairé). **Honnêtement** : approximation à un lobe ; sur les nuages dos au soleil, la phase les assombrit d'environ 15 % (0,85) ; le seul nuage lisible près du soleil sur cette capture est petit, donc **je n'ai pas pu juger l'effet sur un gros cumulus proche** ; jugement à l'œil et une mesure de luminosité sur un seul nuage, sans comparaison à des photos.

![Même nuage près du soleil : sans phase (gauche), avec phase vers l'avant (droite)](docs/images/78-cumulus-phase-avant.jpg)

**Éclairage des cumulus : défaut corrigé et diffusion multiple (01/12, `--sans-diffusion` pour l'ancien)** : en ajoutant les bourgeons j'avais fait passer le style à 2, mais l'éclairage faisait `mix(a, b, style)` **sans borner** : il **extrapolait** (extinction de 4,4 au lieu de 3,4, ambiant plus sombre), ce qui explique en grande partie le « ventre gris uni » que je décrivais. Corrigé (le style est borné à 1 pour l'éclairage). **Diffusion multiple approchée** : trois octaves de lumière dont chacune a une extinction deux fois moindre et un poids deux fois moindre (somme normalisée), calculées à partir de l'occlusion déjà mesurée : la lumière qui a rebondi dans le nuage traverse mieux, ce qui éclaire le ventre et adoucit les ombres sans les effacer. Image ci-dessous, **même nuage, même instant** : ancien éclairage (haut), éclairage corrigé seul (milieu), corrigé avec diffusion multiple (bas) ; luminosité moyenne des pixels nuageux **180 → 190 → 202**, contraste (écart-type) 45 → 42 → 38 : nuage plus clair, dégradé intérieur plus doux, bosses plus lisibles. **Vérifié** : 1 test (la diffusion est active par défaut et se coupe) et les captures. **Coût** : non mesurable (5 tours alternés à 720p : médiane 151 i/s avec contre 128 sans, valeurs de 74 à 163 des deux côtés). **Honnêtement** : approximation à trois octaves, pas une vraie diffusion multiple ; pas de phase vers l'avant (pas de liseré argenté à contre-jour) ; jugement à l'œil seul, sans comparaison à des photos ; le bas du nuage reste gris-bleu clair, pas lumineux comme un vrai ventre éclairé par le sol.

![Même nuage : éclairage d'avant (haut), corrigé (milieu), corrigé avec diffusion multiple (bas)](docs/images/77-cumulus-diffusion-multiple.jpg)

**Essai écarté : bourgeons secondaires (01/12)** : j'ai déformé la distance de chacune des six boules par un bruit basse fréquence (`0,16 × (noise3(6p + graine) − 0,5)`, un seul échantillon partagé) pour bosseler leur contour. **Coût** : dans le bruit (4 tours, médiane ≈ 119 i/s contre 133 sans, valeurs qui se recouvrent). **Comparaison refaite sur le même nuage (`--cam-fixe`, même instant)**, image ci-dessous : bourgeons seuls en haut, avec bourgeons secondaires en bas (amplitude de la déformation 0,30, fréquence 7, un style 3 temporaire). L'effet est **bien visible** : le contour devient plus irrégulier et déchiqueté. **Mon jugement : ce n'est pas une amélioration** : l'aspect est plus « découpé » que « bourgeonnant », moins lobé qu'en haut ; une première version moins ample (0,16) n'avait pas d'effet net. Jugement à l'œil seul, sans comparaison à des photos de cumulus. **Écarté, shader inchangé**, code non conservé.

![Mêmes nuages : bourgeons (haut) et bourgeons secondaires par bruit (bas), contour plus déchiqueté](docs/images/76-bourgeons-secondaires-ab.jpg)

**Au niveau de la base (01/12)** : même scénario à **1 450 m** au-dessus du sol (`--agl 1450`), captures à 8, 25 et 45 s, image ci-dessous. Les **gros cumulus proches** (haut des images 2 et 3) sont nettement meilleurs que les ellipsoïdes d'avant : **plusieurs masses lobées, base plate, sommet bombé**, ombre propre ; ils se lisent comme de vrais cumulus. Toujours **aucun saut** d'une prise à l'autre. **Limite** : le planeur est encore **au-dessous** de la base (les nuages proches restent au-dessus de l'horizon) : je n'ai **pas traversé** un nuage ni vu l'intérieur d'une masse volumétrique depuis dedans.

![À 1 450 m : gros cumulus à bourgeons et base plate, planeur sous la couche](docs/images/75-cumulus-a-la-base.jpg)

**Naissance et mort des nuages** : je n'ai **pas pu les filmer**. Le délai de capture court depuis que le terrain est prêt, donc le fondu initial de 2,5 s est déjà fini (la part de pixels nuageux est constante, 2,2 à 2,3 %, dès 0,3 s) ; et le parc de nuages se renouvelle à 22 km du planeur (`CLOUD_RANGE`), où un nuage naît minuscule et à un rythme de 30 m/s d'avance, hors de portée d'un échantillonnage à la seconde. **Ce qui est prouvé à la place : le mécanisme** (fonctions pures `fade_step` et `shown`, 2 tests) : l'échelle d'un nuage monte sans jamais reculer, de 0 à 1 exactement, en 2,5 s à un pas près, **sans bouger de plus de 1,5 × dt / 2,5 par image** (pente maximale du lissage cubique) à 240, 60 et 10 images par seconde ; la disparition revient exactement à 0 ; un nuage qui s'efface à mi-course puis revient (hystérésis) reprend **sans saut** ; valeurs folles bornées dans [0, 1]. Ce n'est **pas une image** : un défaut de rendu propre aux bords du parc (par exemple un nuage qui change de graine) ne serait pas vu par ces tests ; la graine est tirée de l'identifiant du nuage (stable). **Définition** : les petits nuages sont plausibles, mais les **gros nuages proches ressemblent à des ellipsoïdes lisses** au bord légèrement érodé et au ventre gris uni ; la définition n'était **pas affinée** à ce moment (corrigée en partie par les bourgeons, voir juste au-dessus : six boules, pas de volutes ni de diffusion multiple).

![Champ de cumulus vu du sol à 12, 30, 60 et 90 s : nuages stables qui dérivent](docs/images/70-cumulus-sequence.jpg)

**Vrille : la perte par tour à échelle comparable (01/12)** : les manuels donnent d'autres chiffres lus (ASK 21 en vrille : 30 à 40 KIAS ; Blanik : 19,15 m² et 420 kg en solo soit 22 kg/m², décrochage à 32 KIAS) alors que l'ASH 31 pèse 35 à 53 kg/m² et mesure 21 m. Le modèle vole sa vrille à **1,2 fois sa vitesse de décrochage** (cohérent). Avec une **loi d'échelle que je suppose, NON VÉRIFIÉE** (perte par tour ∝ envergure), la référence pour l'ASH 31 serait ≈ 74 à 102 m au lieu de 46 à 79 m : le modèle (122 m) est alors **1,2 à 1,65 fois trop haut** au lieu de 1,5 à 2,6. Le diagnostic montre aussi que de petits changements de paramètres font tomber le modèle en **vrille plate** (incidence 67 à 88°) : le régime raide n'est qu'un des deux régimes, et l'oscillation en tangage des manuels (± 15 à 30°) n'est **pas reproduite**.

**Vrille : calage de la traînée de plaque (01/12)** : la traînée de plaque plane à 90° des demi-ailes décrochées (`plate_cd90`) passe de 2,0 (allongement infini) à **1,6** (l'ASH 31 a un allongement de 33 ; **valeur NON VÉRIFIÉE**, choisie dans la plage plausible 1,4–2,0 parce qu'elle place la rotation dans la plage des manuels). Effet mesuré : rotation **78 → 96 °/s** (manuels : 90 à 140), |r| 0,92 → 1,09 rad/s, assiette −49,9° (manuels : 40 à 50°) ; mais la **perte par tour ne baisse que de 133 à 122 m** (manuels : 46 à 79 m) et le taux de chute monte de 28,8 à 32,5 m/s. Il n'agit qu'au-delà du décrochage **et** en rotation établie : le vol normal et les remorquages par défaut restent identiques au bit près (garde de `fg-sim` ; deux versions plus larges l'avaient cassée). Test de rotation **actif**, test de perte par tour **ignoré** (écart connu). Détails et balayage dans `docs/recherche/14-vrille.md` § 8 quater.

**Vrille : références publiées trouvées (01/12)** : les manuels de vol de l'ASK 21 (rotation de 90 à 140 °/s, **≈ 60 m perdus par tour**, assiette moyenne 40 à 50° piqué) et du Blanik L-23 (un tour en 3,5 s, 79 m par tour en solo, 60 à 70° piqué) donnent enfin des valeurs chiffrées, **lues dans les PDF** (liens dans `docs/recherche/14-vrille.md` § 8 ter). Comparaison avec le modèle de l'ASH 31 Mi : **assiette conforme** (−47° mesuré, test actif ajouté), rotation **13 % sous** la borne basse de l'ASK 21 (78 °/s contre 90), et surtout **133 m perdus par tour contre 46 à 79 m** : la vrille du modèle perd trop de hauteur par tour. **Pas corrigé** : ni la cause de l'écart ni la physique ; ces planeurs sont des biplaces d'école de 16 à 17 m, pas l'ASH 31 Mi, donc la comparaison est un ordre de grandeur. Le test de rotation et de perte par tour recalé sur ces valeurs est **ignoré** (écart connu). Le rapport DTIC sur le DG-1000S reste illisible automatiquement.

**Maillage de terrain plus fin (`--maille n`)** : les morceaux de terrain de 2 km au plus près ont 64 mailles par côté (32 m) alors que le relief source est à **25 m** (BD ALTI : **correction du 01/12**, ce texte disait à tort 5 m, RGE ALTI) ; `--maille n` (16 à 256, défaut 64) règle ce niveau, le niveau suivant suit aux trois quarts sans jamais être plus fin. **Coût mesuré** (3 tours alternés, `--profil`, 720p, 60 m au-dessus du sol), temps GPU de la passe opaque : **≈ 5,35 ms à 64**, **≈ 6,0 ms à 128 (+0,7 ms)**, **≈ 8,9 ms à 256 (+3,5 ms)** ; le coût de fabrication en tâche de fond ne se distingue pas du bruit entre 64 et 128. Le **défaut reste 64** : 128 coûte ≈ 13 % de la passe opaque. **Effet visuel non démontré, et c'est expliqué** : mes captures comparées (64 contre 256, soleil bas) ne montrent aucune différence, car le sol autour de Corbas est presque plat **et** parce que le relief source est à 25 m : un maillage de 8 m n'a rien de plus à montrer qu'un maillage de 25 m interpolé (voir « Relief » ci-dessous) ; il faudrait un essai au Pilat ou au Crêt de la Perdrix, non fait. Le maillage fin ne s'applique pas encore **seulement** près des pistes (il vaut pour tout le niveau 0), et aucune aire d'aérodrome n'est traitée à part.

**Eau : vagues et ciel réfléchi** (`eau_surface.rs` + `eau_surface.wesl`, matériau étendu comme le sol et l'herbe) : la surface a des **vagues** (pente calculée par quatre ondes planes de 0,5 à 3,1 m de longueur d'onde qui avancent à 0,5–1,1 m/s, pente totale ≤ 0,10 ; éteintes quand un pixel approche le tiers de leur longueur d'onde, donc sans scintillement ; fondues entre 300 et 1 500 m), **réfléchit le ciel** (même dégradé que le dôme, pondéré par Fresnel) et le **soleil** (halo et reflet étroit, éteints sous l'horizon). Aucune texture ni carte d'environnement. `--eau-simple` rend l'ancien aspect, `--reflet-eau x` (0,6 par défaut) et `--vagues-eau x` (1) règlent la force. **Vérifié** : 5 tests (pente bornée par la somme des pentes, gradient égal au gradient de la hauteur par différences finies, le champ bouge dans le temps, pixels larges éteignent les vagues, direction du soleil unitaire et éteinte sous l'horizon, réglages bornés) ; le shader compile et s'affiche (image : ancien aspect à gauche, reflet fort `--reflet-eau 1.5 --vagues-eau 2` à droite, soleil bas, vue lointaine). **Premier essai trop opaque** : à 1,0 le ciel réfléchi masquait la photo, d'où 0,6 et une opacité ajoutée réduite. **Coût** : médiane de 5 tours alternés à 720p, 117 i/s contre 128 avec l'ancienne eau (−9 %), mais avec des valeurs aberrantes à 82–84 des deux côtés : **non concluant** sur cette machine bridée. **Constaté de près (01/12, `--cam-fixe`)** : image `68-etang-eau-animee.jpg` ci-dessous, un vrai plan d'eau de la BD TOPO à 215 m de la piste vu depuis sa rive à 3 m de haut, ancien aspect en haut (gris uniforme) et eau animée en bas (teinte du ciel, ondulations lisibles en bandes horizontales). **Toujours non constaté** : le **mouvement** des vagues (images fixes seulement) et le **reflet du soleil** (la caméra regardait à l'opposé du soleil). **Honnêtement** : pentes, longueurs d'onde, force du reflet et couleur sont des valeurs d'essai **NON VÉRIFIÉES**, non comparées à de l'eau réelle ; l'eau n'est pas éclairée par pixel ; pas de berges, pas d'écume, pas de transparence selon la profondeur.

![Eau : ancien aspect (gauche) et ciel réfléchi avec vagues, réglage fort (droite)](docs/images/64-eau-reflet-ciel.jpg)

![Plan d'eau réel à 3 m : ancien aspect (haut), eau animée aux ondulations visibles (bas)](docs/images/68-etang-eau-animee.jpg)

**Virage du remorqueur au clavier : ce qui est prouvé et ce qui ne l'est pas (01/12)** : le trajet est `A`/`D` → `scene::input` (`roll_t`) → `Stick.roll` (lissé, borné à ±1) → `tug_turn` du cœur → `TUG_MAX_TURN_RATE` (0,21 rad/s). Le cœur est vérifié en vol complet simulé avec `tug_turn = 1` (perte de montée 0,36 m/s, câble tenu, 538 tests). **Non prouvé** : la livraison d'une vraie pression de touche à la fenêtre. J'ai essayé de la tester (lancement du vol au poste du remorqueur, touche `D` injectée par `keybd_event`, captures de la fenêtre) : **l'écran de la machine était verrouillé** (écran de connexion Windows), donc ni les captures ni l'injection ne pouvaient atteindre le jeu ; aucune donnée recueillie. À refaire session déverrouillée : `fg-rendu --lyon --remorque --remorqueur-pilote`, maintenir `D` une dizaine de secondes et regarder le cap et la montée du train.

**Balcons sur les immeubles** : les immeubles rectangulaires à toit plat d'au moins trois étages (hauteur ≥ 8,5 m) et de façade d'au moins 8 m reçoivent, au palier de détail proche, des **balcons** sur la façade sud : à chaque étage sauf le rez-de-chaussée, une travée sur deux (parité tirée de la position), une dalle de 15 cm sur 1,2 m de profondeur et un garde-corps vitré de 1 m sur trois côtés. **Vérifié** : 2 tests (30 m × 12 m × 18 m : 20 balcons = 4 colonnes × 5 étages, début du maillage identique à l'immeuble simple, aucun balcon sous la dalle du 1er étage, indices valides, normales unitaires, déterminisme ; rien pour deux étages ni pour une façade de 6 m) et l'image ci-dessous, **rendu du maillage généré hors du moteur** (export OBJ par un test ignoré, tracé Python : ce n'est **pas** une capture du simulateur). **Constaté dans le simulateur (01/12, `--cam-fixe`)** : image `67-immeuble-balcons-capture.jpg` ci-dessous, immeuble réel de 61,6 m de long et 9 m de haut (BD TOPO, test ignoré `lister_immeubles_proches`) vu à 25 m, palier simple en haut, palier de détail en bas : dalles et garde-corps vitrés sous les rangées de fenêtres, une travée sur deux. **Non mesuré** : le coût (palier de détail seulement, bruit de la machine ±40 %). **Honnêtement** : position, taille et répartition **supposées** (la BD TOPO ne donne ni balcons ni façades) ; façade sud = côté −v de l'axe long (même convention que la lucarne), pas l'orientation réelle ; ni textures de balcon, ni loggias, ni immeubles en L (seuls les rectangles).

![Immeuble de 6 étages avec balcons : maillage généré, vue de trois quarts et façade sud](docs/images/63-immeuble-balcons-maillage.jpg)

![Immeuble réel de Corbas à 25 m : palier simple (haut), balcons du palier de détail aux étages 1 et 2 (bas)](docs/images/67-immeuble-balcons-capture.jpg)

**Défaut trouvé par cette capture, corrigé** : la première capture montrait **trois** rangées de dalles sur un immeuble de 9 m, dont une **au ras du sol**. Cause : la vue enterre les bâtiments de 3 m (`EMBED`) et les rallonge d'autant ; mes balcons comptaient les étages depuis le pied du mur enfoncé et posaient donc une dalle sur l'étage enterré. Ils comptent maintenant depuis le sol visible (`floor_alt`) : test `les_balcons_se_comptent_depuis_le_sol_visible_pas_depuis_le_pied_enfonce` (immeuble de 15 m enfoncé de 3 m : dalles à 3, 6 et 9 m, aucune sous 2,85 m, 12 balcons) ; la capture corrigée (ci-dessus) montre deux rangées, aux étages 1 et 2. **Autres constats honnêtes** : la façade à balcons de cet immeuble est tournée vers l'**est** (la « façade sud » du modèle est le côté −v de l'axe long de l'emprise, pas le sud géographique) ; les balcons sont d'un bleu nuit uni, sans reflet ni texture ; la **première version des tests n'avait pas vu ce défaut** (ils comptaient depuis le même pied que le code).

**Découverte des parties LAN** : au lieu de taper `ip:port`, `fg-rendu --parties` liste les parties du réseau local (1,5 s) et `--rejoindre auto` rejoint la première. L'hôte (`--heberger`) répond sur un port UDP de découverte (4778) distinct du port de jeu (4777) ; deux petits paquets à CRC-32 (`fg-net::discovery`), décodage sans panique. **Vérifié** : 6 tests (aller-retour, tronqués à toutes les longueurs et un octet corrompu partout refusés, autre version, nom borné et nettoyé, hôte et client en boucle locale, paquets étrangers ignorés) et **un essai réel** sur ce portable : l'hôte lancé, `--parties` le trouve par la diffusion sur la **vraie carte réseau** (192.168.1.12:4777, et aussi par la boucle locale, d'où deux lignes pour une même machine), le client `--rejoindre auto --role remorqueur` s'y connecte seul (471 états reçus en 8 s, RTT ≈ 22 ms). **Non vérifié** : **deux machines distinctes** (c'est la même carte réseau qui émet et reçoit), routeurs et points d'accès qui bloquent la diffusion entre clients, pare-feu Windows de la deuxième machine (le premier lancement peut demander l'autorisation). Un seul nom de partie (`flight-glider`), pas de choix quand plusieurs hôtes répondent (le premier est pris).

**Écouter les variomètres (export WAV)** : `cargo run -p fg-avionique --example exporter_vario [dossier]` écrit (par défaut dans `_agents/vario-wav/`, non versionné) un fichier de 25 s par profil (générique, XCSoar, LXNAV, Borgelt : air calme, entrée dans un thermique de 0 à +4 m/s, thermique fort, sortie, descente jusqu'à −5 m/s) et un de 12 s par style de **son de vitesse à adopter** (XCSoar, Borgelt : trop lent, correct, trop vite). Le profil par planeur se règle dans `config/vario-par-planeur.txt` (exemple fourni). **Vérifié** sans oreille : 3 tests de l'écrivain WAV (en-tête exact, quantification, valeurs folles bornées) et **analyse spectrale des fichiers produits** (image ci-dessous : fréquence dominante dans le temps) : XCSoar donne 200,5 Hz à −5 m/s (sourcé : 200 Hz), 496,6 Hz autour de 0 (sourcé : 500 Hz), 1 300 Hz à +4 m/s ; Borgelt alterne 900 Hz et 600 Hz (valeurs non vérifiées) vite pour « accélérer » et lentement pour « ralentir » ; le son de vitesse est muet dans la bande de ±2 m/s. **Jamais écouté par un humain** : les spectrogrammes montrent que les sons sont ceux qui sont programmés, **pas qu'ils sont agréables, fidèles aux vrais instruments ni bien équilibrés** ; les fréquences non sourcées restent **NON VÉRIFIÉES** et les vrais enregistrements d'instruments restent à faire (aucun trouvé libre de droits).

![Spectrogrammes des variomètres et du son de vitesse à adopter](docs/images/62-vario-spectrogrammes.jpg)

**Nuages volumétriques, 01/12** : coût mesuré ≈ **−14 %** d'images par seconde (142 contre 122 i/s, médianes de 5 tours alternés à 720p). Les artefacts de régénération en vol **n'ont pas pu être jugés** (aucun cumulus dans le scénario capturé) ; la revue du code n'en trouve pas par construction (fondus lissés, `dt` borné, fantômes, hystérésis), ce qui n'est **pas** une preuve visuelle ; la définition des nuages n'a pas été affinée.

**Où va le temps (mesure du 01/12, `--profil`)** : l'encodage CPU de la passe opaque pour les 228 morceaux de terrain coûte **0,16 ms par image** ; instancing et clipmaps ne pourraient gagner qu'une fraction de cela et **ne sont pas faits, faute d'écart à combler**. Côté GPU, la passe opaque dure ≈ 4,9 ms à 720p : les **bâtiments pèsent ≈ 1,3 ms** (≈ 0,3 ms par palier de rayon, de 4 500 m à 600 m), les façades et les toits ≈ 0,4 ms chacun, le palier de détail des maisons, les arbres, l'eau, les ombres et le micro-détail rien de mesurable. **Machine bridée** (horloge à 1 201 MHz sur 2 803), images par seconde à ±40 % : seule la mesure GPU par passe est exploitable ; détails et limites dans `docs/recherche/20-mesure-gpu-lot2-bevy.md`.

**Plein écran et fenêtre de poste de pilotage** : `--plein-ecran` (sans bordure, sur l'écran courant), `--fenetre` (force la fenêtre), `--sans-bordure`, `--position X Y` (placer la fenêtre sur un bureau étendu, par exemple à cheval sur trois projecteurs avec `--res` et `--vues`), touche **F11** pour basculer ; le menu a l'option « Plein écran » ; réglages dans `config/fenetre.txt`. **Vérifié** sur le portable : la fenêtre prend bien 1920×1200 en (0, 0) et F11 la ramène en fenêtre (capture ci-dessous : remorquage en plein écran, 66 i/s synchronisé sur l'écran). **Non vérifié** : bureau à plusieurs écrans, placement à cheval sur des projecteurs.

![Remorquage en plein écran 1920×1200](docs/images/50-plein-ecran-remorquage.jpg)

**Eau en surface** : avec `--lyon`, les plans d'eau et cours d'eau de la BD TOPO (`data/eau`, `data/cours_eau`) sont tracés comme des surfaces bleu-vert très lisses, à 45 % d'opacité, posées à 0,4 m au-dessus du relief, par cellules de 800 m dans un rayon de 8 km (`--rayon-eau m`, `--sans-eau` pour couper). Les rivières sont des rubans à la largeur de la BD TOPO (valeur de repli NON VÉRIFIÉE), les plans d'eau sont triangulés à altitude constante. **Vérifié** : 5 tests du cœur (aire exacte, sens des triangles, coudes, valeurs folles) + 2 tests de la vue ; **le contour de l'eau se superpose exactement à la photo aérienne** (image : sans eau à gauche, avec eau à droite, le bassin est un peu plus sombre et bleuté) ; **coût nul mesuré en alternance** (171 contre 164 i/s en moyenne sur 3 tours). **Honnêtement** : l'effet est **discret**, et **je n'ai pas observé de reflet du soleil** dans mes captures (aucune carte d'environnement, pas de vagues) ; les rubans n'ont pas de berges. **Îles** : chaque île d'un plan d'eau est reliée à la rive par un pont avant la triangulation (le plan d'eau est un seul polygone troué, l'aire est exacte, testé avec une ou deux îles, un plan d'eau en « C », des trous dégénérés) ; **mesuré sur les vraies données** : 370 plans d'eau, dont 13 avec îles, **tous construits**, pire écart d'aire 4·10⁻⁵ (test `mesure_sur_la_vraie_eau`). Image : le plus grand plan d'eau à île des données (10,4 km²), sans surface d'eau à gauche, avec à droite ; l'île n'est pas recouverte, mais **l'effet visuel reste discret**.

![Plus grand plan d'eau à île : sans surface (gauche), avec (droite)](docs/images/54-eau-avec-iles.jpg)

![Bassin et plan d'eau : sans surface d'eau (gauche) et avec (droite)](docs/images/53-eau-en-surface.jpg)

**Tension du câble ressentie** : pendant le remorquage, câble tendu, la caméra du pilote (cockpit, décor, poursuite) vibre avec la tension (jusqu'à 4 mm au faible maillon) et sursaute aux à-coups (jusqu'à 12 mm, retombe en 0,25 s) ; effet **visuel seulement**, il n'agit pas sur le vol. **Vérifié** par 4 tests (rien sans câble, vibration croissante et bornée, sursaut qui retombe, valeurs folles) et par un banc de 20 s en remorquage cockpit (145 i/s, aucun incident) ; **l'effet lui-même n'est pas visible sur une image fixe et n'a pas été jugé par un pilote**. Amplitudes **NON VÉRIFIÉES** (choisies pour être lisibles, pas mesurées). **Son du câble** (`fg-avionique::cable`, source audio branchée à côté du variomètre et du bruit de vent, coupé par `V`) : grondement grave qui croît avec la tension, chant du câble tendu (165 Hz et harmoniques, audible surtout au-delà de 20 % du faible maillon) et **claquement** à chaque à-coup. **Vérifié** par 5 tests (silence sans câble, niveau croissant et borné, claquement qui retombe, déterminisme et valeurs folles, spectre grave) et par un lancement réel de 40 s avec l'audio actif (aucune erreur). **Jamais écouté par un humain** : tous les niveaux, fréquences et durées sont des **choix de réglage NON VÉRIFIÉS**, sans enregistrement de remorquage de référence ; le son est coupé en capture et en banc. **Pas fait** : retour d'effort sur le manche (matériel), remorqueur à 6 degrés de liberté avec volets (aucune donnée aérodynamique sourcée par type de remorqueur : le modèle reste énergétique).

**Fusion des bords pour projecteurs qui se recouvrent** : `fondu=0.1` (ou `fondu_g`, `fondu_d`) dans `config/vues.txt` assombrit la bande de bord de chaque vue ; les champs voisins doivent se recouvrir (modèle : `config/vues.exemple.txt`, champ 56° au lieu de 50° et bandes de 10 %). Le mélange de l'interface se fait en lumière linéaire, donc l'opacité vaut `1 − u` (lumière `u`) : la somme de deux projecteurs voisins est uniforme (testé). **Mesuré** : la luminosité tombe de 0,99 à 0,09 sur la bande, 0,70 à mi-bande (= u^0,45 en signal, comme prévu).

![Trois vues avec fusion des bords : fondu noir aux jointures](docs/images/49-fusion-des-bords.jpg)

**Suivi de tête (OpenTrack)** : `--suivi-tete [port]` écoute un paquet UDP « UDP over network » d'OpenTrack (6 nombres : X, Y, Z en cm, lacet, tangage, roulis en degrés ; port 4242 par défaut) et applique la tête au regard et à la position de l'œil en vue cockpit, en plus de la souris (clic droit) et du pavé numérique ; le pavé 5 recentre ; signe de chaque axe, gain des angles et lissage dans `config/suivi-tete.txt` (exemple : `config/suivi-tete.exemple.txt`) ; sans paquet pendant 1 s, la tête revient au centre. **Vérifié avec un émetteur UDP simulé** (capture ci-dessous : tête tournée de 60° à droite et décalée de 10 cm), **pas avec un vrai capteur** : les sens des axes d'OpenTrack ne sont **pas vérifiés** (d'où les signes réglables).

![Suivi de tête : la vue cockpit tourne de 60° vers l'aile droite](docs/images/48-suivi-de-tete.jpg)

**Sorties de données** : `--nmea [ip:port]` envoie en UDP, à 5 Hz, les phrases NMEA **RMC, GGA et LXWP0** (position, altitude, vitesse sol, route, variomètre, vitesse indiquée, cap) vers XCSoar ou un autre ordinateur de bord (cible par défaut `127.0.0.1:4353`, à régler comme appareil UDP dans XCSoar) ; `--igc [dossier]` écrit une **trace IGC de simulation** (jamais homologuée FAI), un point par seconde, dans `traces/`. La position vient de l'origine Lambert-93 du relief réel (`--lyon`) : **vérifiée** contre une source indépendante (Corbas d'OurAirports : 45,654° N, 4,914° E ; le simulateur envoie 45°39,22' N 4°54,81' E, soit 45,654° N 4,914° E). Exemple reçu :

```
$GPRMC,110004.10,A,4539.2826,N,00454.8173,E,59.1,358.8,301126,,,A*6A
$GPGGA,110004.10,4539.2826,N,00454.8173,E,1,12,0.8,265.7,M,0.0,M,,*59
$LXWP0,N,104.8,265.7,-0.20,,,,,,356,0,0.0*79
```

**Non vérifié** : aucun essai avec XCSoar lui-même (phrases reçues par un récepteur UDP de test) ; le vent est envoyé à zéro ; sans `--lyon` la position est fictive ; pas de sortie série (cockpit physique à Arduino) ni de données moteur.

Aussi : **anticrénelage** (SMAA, FXAA, MSAA, TAA, netteté CAS) et préréglages de qualité (`F5`, `F6`, `F7`), **jeu en réseau local** (un joueur remorqueur, un joueur planeur), **scénarios de formation** notés, sons de variomètre LXNAV et Borgelt, relevé compressé à ×29,7. Chaque ligne est détaillée plus bas, **avec ce qui n'est pas fait** (DLSS non compilé, aucun son écouté par un pilote, LAN jamais essayé sur deux machines, cockpit modélisé encore provisoire). Le plan d'amélioration du moteur Bevy lui-même est dans [`TODO.md`](TODO.md) §5 bis.

## En un coup d'œil

| | |
|---|---|
| **Statut** | Le simulateur **vole** : modèle de vol à 6 degrés de liberté, ciel et cumulus, turbulence, remorquage complet, moto-planeur. **575 tests automatiques verts** (25 autres, des diagnostics, sont ignorés ; compte du 01/12/2026). |
| **Machine de test** | Un **portable** Intel i7-1165G7 avec carte graphique **intégrée** (Iris Xe), 16 Go de RAM. |
| **Fluidité mesurée** | **126 à 211 images/s en 720p** et **84 à 169 en 1080p** selon la qualité choisie et l'état de la machine (le portable se bride après de longues compilations : mesures dispersées, voir `docs/PLAN-ULTIME.md` §8). Scène complète : relief réel, photos à 0,5 m, bâtiments et arbres 3D. |
| **Provisoire** | Les planeur et remorqueur affichés sont des **maillages procéduraux** (profils d'ailes, fuselages effilés, winglets), plus crédibles que des boîtes mais **inventés** : Mathis les remplacera d'après des plans et photos réels, le ciel et les couleurs du sol sont **procéduraux** (pas encore d'imagerie) ; le **relief** de Lyon–Pilat est celui de l'IGN, à télécharger (voir plus bas). |
| **Suivre à distance** | Ce README, [`docs/ROADMAP.md`](docs/ROADMAP.md), [`TODO.md`](TODO.md) et les [pull requests](../../pulls?q=is%3Apr). |

## Galerie

*Captures prises par le simulateur lui-même (`fg-rendu --capture`), sur l'ordinateur portable ci-dessus.*

### Le sol à 0,5 m près de la piste
La couche de photos de détail rend lisibles la piste, les taxiways, les marquages et les parcelles (BD ORTHO, IGN). Ci-dessous, d’abord **avec**, puis **sans** (`--sans-detail`) :

![Corbas avec la couche de détail](docs/images/28-sol-detail-corbas.jpg)
![Corbas sans la couche de détail](docs/images/29-sol-sans-detail-corbas.jpg)

Et sur 6,4 km autour de la piste, dans la banlieue de Corbas (routes, jardins, piscines lisibles ; 222 i/s) :

![Banlieue de Corbas avec le détail à 0,5 m](docs/images/30-sol-detail-banlieue.jpg)

Au bord du carré de détail (à 2,7 km de la piste), la netteté décroît en douceur :

![Bord de la couche de détail avec fondu](docs/images/32-bord-detail-fondu.jpg)

### Soleil mobile
Le soleil suit sa **position réelle** à Lyon (mois et heure UTC de la partie, `--mois`, `--heure`) et **avance avec le temps de simulation** : lumière, halo du ciel et nuages volumétriques le suivent en continu, plus chauds et plus faibles quand il est bas. Ce qui est cuit dans le sol (éclairage des sommets) est **recuit petit à petit en tâche de fond**, les morceaux les plus proches d'abord, par pas de 2° (environ toutes les 8 minutes), sans geler l'image ni lancer plus de 2 recuissons à la fois. Pas de nuit pour l'instant (soleil à 4° au minimum). Formules à basse précision (de l'ordre du degré), **NON VÉRIFIÉES** contre un almanach ; les photos aériennes ont leurs propres ombres, prises à une heure inconnue.

![Soleil du matin (7 h UTC)](docs/images/33-soleil-7h.jpg)
![Soleil du soir (17 h UTC)](docs/images/34-soleil-17h.jpg)

### Détail fin du sol par shader
Un matériau étendu (`ground_detail.wesl`) ajoute au sol, **sans aucune texture en plus**, des détails plus fins que la photo : brins d'herbe et ondulations, **sillons de cultures orientés par parcelle**, mottes et grains sur sol nu, gravillons et taches sur bitume et toits. La photo reste la source de couleur ; le shader classe le sol d'après la couleur (verdeur, saturation, luminance), module la photo par multiplication, s'efface entre 120 et 600 m et éteint chaque octave quand elle deviendrait plus fine qu'un pixel (pas de scintillement). Le bruit est calculé en repère local : il ne saute pas quand le rendu est recentré. Options : `--sans-micro`, `--micro <force>` (6 pour l'exagérer). **Coût mesuré** (Iris Xe, 720p, somme des passes GPU, trois alternances avec et sans) : environ **+0,2 ms (3 à 4 %)** après optimisation (classes de sol calculées par branches, fondu raccourci à 70-320 m) ; la première version coûtait environ 1,2 ms. Ce n'est pas encore le sol « niveau Unreal » : pas de normales ni de rugosité (ce sera le système de packs PBR).

![Détail fin du sol (herbe, sillons, mottes) près de la piste](docs/images/35-detail-sol-shader.jpg)

### Réglages graphiques et anticrénelage
Les arêtes qui oscillent (bâtiments, ailes, câble) sont du **crénelage**. Le simulateur propose maintenant plusieurs techniques et des **préréglages de qualité** (léger, moyen, élevé, ultra), choisis d'après la carte graphique au premier lancement (intégrée : moyen ; dédiée : élevé), sauvegardés dans `config/graphismes.txt`.

| Mode (`--aa`) | Technique | Coût GPU mesuré (Iris Xe, 720p, par rapport à « aucun ») |
|---|---|---|
| `aucun` | rien | référence |
| `fxaa` | filtre en post-traitement, très léger | mesure non fiable (à refaire) |
| `smaa-moyen`, `smaa-haut` | SMAA (détection d'arêtes) | **environ +0,6 à +0,75 ms** (haut) |
| `msaa4` | 4 échantillons par pixel | environ +1,5 ms |
| `taa` | anticrénelage temporel (supprime aussi le scintillement en mouvement), avec prépasse de profondeur et de vecteurs de mouvement | **environ +2,2 ms** : réservé aux cartes dédiées |

Préréglages (`--qualite leger|moyen|eleve|ultra`) : léger = SMAA moyen, pas de détail fin du sol, arbres à 600 m ; moyen = SMAA haut, détail du sol 1,5, arbres à 1 km ; élevé = TAA + netteté adaptative (CAS), arbres à 2,5 km ; ultra = idem à 5 km. Touches : **F5** qualité, **F6** anticrénelage, **F7** netteté. L'historique de TAA est remis à zéro quand le rendu est recentré (pas de traînée). **DLSS** : prévu derrière une fonction Cargo (kit NVIDIA, carte RTX, Vulkan) ; **non compilé et jamais essayé** sur la machine de développement (Intel Iris Xe). **Les mesures ci-dessus sont dispersées** (la machine dérive d'une série à l'autre : à refaire machine reposée) ; seuls les ordres de grandeur sont fiables.

### Touche O : les ascendances
**O** affiche l'activité atmosphérique **réelle du modèle** (`fg_atmo`), pas un décor : chaque thermique est une colonne verticale colorée par la force de sa montée au centre (vert faible, jaune, rouge fort), avec trois cercles à son rayon, un anneau bleu clair à deux rayons (là où l'air descend) et le sommet de la couche. Aide à l'apprentissage et à la mise au point du modèle ; en vol réel on ne voit pas les thermiques. `--ascendances` démarre avec l'affichage allumé.

![Ascendances affichées par la touche O](docs/images/36-ascendances-touche-o.jpg)

### Forêts en 3D
**30/12/2026 : arbres lointains instanciés.** Le moteur ne savait dessiner qu'un maillage tel quel : quatre sommets par arbre, 152 octets. `foret_gpu.rs` ajoute à sa passe opaque un vrai dessin instancié, avec l'éclairage et la brume du moteur : **24 octets par arbre** (3,3 Mo au lieu de 21 pour 138 000 arbres à LFAS), même image au même point de vue. Le passage maillage → imposteur se fait désormais arbre par arbre, sur 6 m chacun, au lieu de tramer toute la bande de 30 m : le grain visible en mouvement sur les arbres proches disparaît. Coût en images par seconde non mesuré.

**28/12/2026 : forêt en imposteurs.** Des centaines de milliers d'arbres jusqu'à 8 km : quatre sommets par arbre au loin (64 vues cuites par essence, couleur et normales, éclairées par le soleil du jeu), maillage instancié à cartes de feuillage à moins de 130 m, passage par tramage. Partout dans le monde : zones de la BD TOPO® de l'IGN en France, sinon là où la photo aérienne est d'un vert sombre. Hauteurs réelles avec le MNH LiDAR HD quand il est présent. Textures compressées (BC3 pour la couleur, BC5 pour les normales). Portée réglée par « arbres » dans les réglages ; `--sans-arbres` coupe tout. **Limites** : formes inventées, seuils de couleur à l'œil, coût non mesuré sur une vraie carte graphique. Détail : `tools/blender/README.md`.

*Ombres cuites du sol :* inchangées (mêmes zones de végétation et canopée).

### Vol, ciel et nuages
Le ciel est un dégradé qui se fond dans la brume à l'horizon. Les **cumulus sont issus des vrais thermiques** de l'atmosphère : un nuage apparaît au-dessus d'une ascendance, dérive avec le vent et disparaît quand elle meurt. **Apparitions et disparitions en fondu** (2,5 s, sans recréer la forme) et **hystérésis de portée** : un nuage qui flirte avec le seuil ou la limite d'affichage n'est plus recréé d'une image à l'autre, ce qui donnait l'impression de nuages qui « se régénèrent pour rien ». Vérifié sur capture (ci-dessous) ; **pas encore éprouvé en vol prolongé par Mathis**.

![Cumulus après fondu d'apparition, Lyon, 220 i/s](docs/images/25-cumulus-fondus.jpg)

**Nuages plus blancs** (30/11) : émission du matériau relevée (blanc légèrement chaud, dessous éclairé par la diffusion du ciel), sans coût mesurable ; les sphères restent des formes simples, **pas des nuages volumétriques de qualité** (`--nuages-vol` reste hors défaut). Capture à 222 i/s avec arbres et photos de détail :

![Nuages plus blancs, arbres 3D et photos de détail, 222 i/s](docs/images/31-nuages-blancs-arbres-detail.jpg)

![Vol en poursuite avec des cumulus](docs/images/01-vol-et-nuages.jpg)

### Cockpit et virage
L'horizon penche avec l'avion (ici un virage à droite). L'affichage donne la vitesse indiquée, le variomètre à énergie totale, l'incidence, le facteur de charge et les alertes de décrochage.

![Cockpit en virage à droite](docs/images/02-cockpit-virage.jpg)

![Virage vu de derrière](docs/images/03-virage-poursuite.jpg)

### Remorquage
Un **remorqueur à intelligence artificielle**, un **câble élastique** entre les deux crochets (couleur selon la tension : ici vert, 26 % du faible maillon), un faible maillon qui peut casser, une poignée de largage (touche `L`). Remorqueurs disponibles : Rallye **Commodore 150** et **180**, Robin DR400/180R, Piper Pawnee 235.

![Remorquage en vue large](docs/images/04-remorquage-vue-large.jpg)

![Remorquage vu de derrière le planeur](docs/images/05-remorquage-poursuite.jpg)

### Le relief réel de Lyon et du Pilat
Le relief vient de la **BD ALTI® à 25 m de l'IGN** (Licence Ouverte, mention « Source : IGN »), téléchargée par un script et rangée hors du dépôt (`data/`). **Correction du 01/12/2026** : ce paragraphe et le doc 12 disaient « RGE ALTI », ce qui était faux (voir [`docs/recherche/21`](docs/recherche/21-tailles-couches-ign.md) §2.1) ; le **RGE ALTI à 5 m** (couche `ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES`) est mesuré **plus riche** (63 279 valeurs distinctes contre 751 sur la même tuile de 1,28 km à Corbas) et **est maintenant posé sur la 25 m sur tout le corridor Lyon–Pilat, chargé à la demande** (deux sections suivantes). Voici le Pilat vu du sud-ouest, et un décollage remorqué à Lyon-Corbas. Les couleurs restent des **teintes procédurales** : l'imagerie aérienne est l'étape suivante. Détails, limites et position de l'aérodrome à vérifier : [`docs/recherche/12`](docs/recherche/12-relief-ign.md).

![Le Pilat, relief réel de l'IGN](docs/images/10-relief-reel-pilat.jpg)

![Décollage remorqué à Lyon-Corbas, relief réel](docs/images/11-corbas-remorquage-relief-reel.jpg)

### Décollage dans l'axe de la piste de Corbas
`--cap 0` fait décoller vers le nord, dans l'axe des pistes 18/36 de Lyon-Corbas (cap boussole ; `--cap 90` = est). Le remorqueur, le câble et le pilote de test suivent ce cap. **Les QFU exacts, la position officielle de l'aérodrome et le sens de remorquage habituel du club ne sont pas confirmés** (voir [`docs/recherche/12`](docs/recherche/12-relief-ign.md)) : le cap est un réglage, pas une donnée vérifiée.

![Roulage sur la piste de Corbas, cap nord](docs/images/19-corbas-roulage-cap-nord.jpg)

![Envol au-dessus de Corbas, cap nord](docs/images/20-corbas-envol-cap-nord.jpg)

### Piloter le remorqueur (formation du pilote remorqueur : premier pas)
`--remorqueur-pilote` met le joueur **aux commandes du remorqueur** : `A`/`D` pour virer (jusqu'à 0,21 rad/s, environ 31° d'inclinaison : **trop serré**, la montée du train baisse d'au moins 0,3 m/s, mesuré en vol complet), `W`/`S` pour le tangage (piqué/cabré), `U`/`J` pour les gaz du remorqueur, `L` pour larguer. **Vue depuis le poste du pilote, regard vers l'avant, avec un rétroviseur en incrustation qui montre le planeur au bout du câble** (**vrai miroir** : la caméra arrière rend vers une texture de 720 × 300, affichée en interface avec l'inversion gauche-droite, éteinte hors de cette vue ; le maillage du remorqueur est masqué dans sa propre vue, faute de cockpit modélisé).

![Vue du pilote du remorqueur avec rétroviseur sur le planeur](docs/images/26-retroviseur-remorqueur.jpg)

 Le planeur est conduit par l'IA de test, qui suit le cap et l'inclinaison du remorqueur. Test : un virage de 72° à droite, planeur suivi au bout du câble (distance max 66 m pour 60 m de câble, tension max 2,06 kN, faible maillon intact). **Limites** : le remorqueur reste **cinématique** (pas de 6 ddl, vitesse et montée imposées par son modèle de performance), pas de volets, pas de cockpit modélisé, l'IA du planeur ne fait ni erreurs ni oscillations de débutant, pas d'équipage au sol ; plan complet dans [`docs/PLAN-ULTIME.md`](docs/PLAN-ULTIME.md) §7.2.

![Vue depuis le poste du remorqueur : le planeur à IA derrière, au-dessus de Corbas](docs/images/23-pilote-du-remorqueur.jpg)

### Équipage au sol (premier jet)
Au départ d'un remorquage au sol, **deux silhouettes à gilet orange** : un **coureur d'aile** qui tient le bout d'aile gauche puis court avec le planeur jusqu'à 9 m/s, s'arrête et salue ; un **signaleur** qui lève le bras tant que le remorqueur n'a pas démarré, puis le baisse. **Limites** : formes procédurales (capsules et sphère), gestes inventés, à valider avec les procédures de Corbas ; pas de mécanicien, pas de dialogue radio, aucune interaction (le joueur ne peut pas demander « tendez le câble »).

![Piste de Corbas : le coureur d'aile (au centre) et le signaleur (en bas) pendant le roulage](docs/images/24-equipage-au-sol.jpg)

### Volets, train et ballast
Les **volets** (F vers l'atterrissage, G vers la vitesse), le **train rentrant** (T) et le **ballast d'eau** (`--eau 140`, vidange avec Y) sont dans le modèle de vol. Avec 140 kg d'eau, la masse passe de 540 à 680 kg (affichée au HUD), la vitesse de décrochage suit la racine de la masse. **Les effets chiffrés des volets, le frottement du ventre et le débit de vidange sont des estimations NON VÉRIFIÉES** (seules la capacité de 140 L et la masse maximale de 700 kg viennent de la documentation). La V_FE du certificat (270 km/h) égale V_NE : elle est déjà couverte par la limite de flottement ; pas de durée de rentrée du train.

![Planeur lesté de 140 kg d'eau au-dessus de Lyon-Sud](docs/images/18-planeur-lest-eau.jpg)

### Le planeur
Le planeur est maintenant un **maillage procédural** : fuselage effilé à sections ovales, ailes de 21 m à profil mince et flèche légère, winglets, empennage en T, verrière. Le remorqueur reçoit aussi un fuselage, des ailes épaisses et une hélice vrillée. **Ce n'est pas le modèle réel de l'ASH 31** : les dimensions globales sont justes, pas les détails (règle du projet : les modèles viennent de plans et de photos).

![Le planeur en remorquage](docs/images/15-planeur-nouveau-modele.jpg)

![Le planeur vu du bout d'aile](docs/images/16-planeur-bout-d-aile.jpg)

### Les photos aériennes de l'IGN
Avec `--lyon`, le sol porte la **vraie photo aérienne** de l'IGN (BD ORTHO, Licence Ouverte) : ici Corbas et la zone industrielle vues d'un planeur. Chaque morceau de terrain reçoit sa texture (512 × 512 pour les morceaux proches, 256 puis 128 plus loin), avec **mipmaps** et **filtrage anisotrope** (pas de scintillement au loin, netteté en vue rasante). Les photos font 12,5 m par pixel partout, et **3 m par pixel autour de l'aérodrome** (capture ci-dessous : entrepôts, autoroute, champs). **Brume de distance** exponentielle (visibilité de 70 km, réglage) : l'horizon se fond dans le ciel. **Limites connues** : apparition progressive des bâtiments à 4,5 km (sans fondu), **coutures atténuées** (texels calés sur les bords : deux morceaux voisins du même niveau lisent la même couleur sur leur arête) mais une différence de netteté subsiste à la frontière entre deux niveaux de détail (la texture virtuelle unique la supprimerait), **textures compressées en BC1 sur le GPU** (encodeur maison, 4 bits par pixel ; `--sans-bc` pour le format brut), mesures d'images/s non fiables cette nuit (Roblox tournait en parallèle : 120 i/s à 720p dans cette scène, à ne pas comparer aux autres lignes).

![Corbas et sa zone industrielle, photo aérienne de l'IGN](docs/images/14-photos-aeriennes-corbas.jpg)

![Le sud-est lyonnais vu de 900 m au-dessus du sol : brume de distance, bâti 3D jusqu'à 3 km](docs/images/17-lyon-vue-haute.jpg)

### Le bâti en 3D

**Correction du 06/12/2026 : les toits plats proches étaient noirs.** Depuis les textures libres (PR #143), le shader de toits (`toits_tuiles.wesl`) calculait la direction de descente du pan par `normalize` d'un vecteur **nul** pour un toit plat : `NaN`, qui contaminait la normale (`NaN × 0 = NaN`) de tous les toits plats dans la portée du détail ; ils s'affichaient presque noirs (bleu nuit) alors que ceux du lointain restaient clairs. Un terme vertical de 10⁻⁴ règle le cas. **En passant** : les **murs** prennent maintenant un enduit par bâtiment (crème, blanc cassé, ocre, rose pâle, gris clair, jaune pâle, beige) au lieu d'un crème presque unique, et les **toits plats** un gris de gravillon, de membrane ou, rarement, de bitume (teintes d'essai, NON VÉRIFIÉES). Même vue, avant (haut) et après (bas) :

![Toits plats : noirs avant, gris après ; murs d'un seul crème avant, enduits variés après](docs/images/105-toits-plats-avant-apres.jpg)

*Captures réelles (`--cam-fixe -700 1500 70 20 -22`).* **Limite** : le défaut n'a pas de test automatique (c'est un calcul de shader) ; il a été constaté, localisé par une couleur de test (toits rouges : sombres près, clairs au loin) puis corrigé et recapturé.

Avec `--lyon`, les **bâtiments de la BD TOPO de l'IGN** sont extrudés en 3D autour du planeur (rayon de 4,5 km, une cellule de 400 m créée par image) : zones industrielles, lotissements, immeubles. La couleur du toit est tirée par hachage de la position (gris, ardoise, crème, tuile), **ce n'est pas la vraie couleur**. Hauteur lue dans les données, sinon 3 m par étage, sinon 6 m (les deux dernières valeurs sont **NON VÉRIFIÉES**). **Ombrage de relief du sol (micro-relief éclairé)** : le sol est cuit, donc sans éclairage par pixel ; le détail procédural ne faisait que varier la **couleur**. Le shader (`ground_detail.wesl`) estime désormais le **gradient** du bruit de mottes par différences finies (4 évaluations) et éclaircit les pentes tournées vers le soleil, assombrit les autres, ce qui fait sentir mottes et brins à la lumière rasante. L'effet est proportionnel à `1 − sin(hauteur du soleil)` : **nul au zénith, maximal soleil bas** (`sun_vec`, testée : direction est/nord correcte, nulle au zénith et sous l'horizon), et fondu avec la distance comme le reste du détail. `--relief x` règle la force (0,6 par défaut, **valeur d'essai NON VÉRIFIÉE**, 0 = coupé, bornée à 1,6). **Premier essai raté** : à 2,5 le facteur de lumière devenait négatif et laissait des **taches noires** ; la borne à 1,6 (facteur ≥ 0,2) est testée. Image : relief 0 (haut), 0,6 par défaut (milieu), 1,6 (bas), soleil à 19 h, poste fixe au sol. **Coût** : alternance sur 4 tours à 720p, 122 i/s avec relief contre 104 sans : **non mesurable** (la machine dérive, le « sans » est même plus lent). **Honnêtement** : c'est un ombrage de bruit, **pas** une vraie géométrie ni une normale tirée d'une texture mesurée ; il n'y a pas de textures PBR par type de sol, et l'effet est faible à 0,6 sur la photo aérienne (on le voit surtout en le montant).

![Ombrage de relief du sol : 0 (haut), 0,6 (milieu), 1,6 (bas), soleil bas](docs/images/61-micro-relief-ombrage.jpg)

**Arbres à deux paliers de détail (LOD)** : dans 300 m (distance au **bord** de la cellule de 400 m, hystérésis de 120 m), les arbres passent en **palier détaillé** : feuillu = tronc brun et quatre boules de feuillage irrégulières (icosphères subdivisées de 80 faces, normales radiales pour un rendu arrondi, dégradé plus clair au sommet), conifère = tronc et trois étages de cônes à huit faces ; au-delà, les polyèdres simples d'avant. Les proportions sont **supposées** (la BD TOPO ne donne que le type et la zone). **Premier essai raté** : le palier se décidait sur le centre de la cellule et ne se déclenchait pas pour des arbres pourtant tout proches ; corrigé (distance au bord), constaté sur capture (image : simple à gauche, détaillé à droite). **Vérifié** : 2 tests (plus de trois fois plus de triangles, normales unitaires, pied au sol, sommet à hauteur d'arbre, tronc brun, déterminisme ; icosphère de 42 sommets et 80 faces sur la sphère unité). `--rayon-detail-arbres m` règle le rayon (0 = simple partout). **Coût mesuré en alternance (3 tours, 720p)** : 169 i/s (détail à 300 m), 161 (arbres simples), 162 (détail à 1 000 m) : aucune différence mesurable. **Honnêtement** : encore **stylisé** (pas de feuilles ni de branches, ombres cuites seulement), **pas de fondu** entre paliers, et le palier des bâtiments, qui avait le même défaut (décision sur le centre de la cellule), **a été corrigé** : bâtiments et arbres décident sur la distance au bord de la cellule (`rect_distance`, testée : nulle dedans, exacte dehors, coin en racine de 3² + 4²) ; coût du palier bâtiments mesuré en alternance : 167 i/s avec détail contre 157 sans (bruit).

![Arbres : polyèdres simples (gauche) et palier détaillé avec troncs et couronnes arrondies (droite)](docs/images/60-arbres-simple-et-detail.jpg)

**Herbe proche** (`herbe_view.rs`, générateur `fg-zone::herbe`) : sous 70 m de hauteur (décollage, atterrissage, rase-mottes), des **brins d'herbe en 3D** (triangles effilés de 10 à 38 cm, pied sombre et pointe claire, couleur tirée de la photo) sont posés par cellules de 24 m dans 45 m autour de la caméra, **seulement là où la photo est verte** (critère de couleur : vert dominant, ni trop sombre ni trop clair). Les cellules sont **fabriquées en tâche de fond** (au plus 3 à la fois) : la première version, sur le fil principal, faisait passer le p99 de 10 à 16–20 ms ; en tâche de fond, **p99 identique à « sans herbe »** (9–11 ms). `--herbe m` règle le rayon (0 coupe), `--densite-herbe n` les brins par m², `--vent-herbe m` le vent (30 par défaut, **valeur d'essai** ; 80 en « ultra »). **Vérifié** : 6 tests du générateur (densité exacte, aucune herbe sur sol nu, route, eau ou hors photo, suivi de la couleur et de la hauteur du sol en pente, déterminisme et plafond de 24 000 brins par cellule, brins à l'endroit, pied sombre et pointe claire) + 2 tests de la vue ; **coût mesuré en alternance (2 tours, 720p, vol à 45 m)** : 146 / 168 i/s (30 par m²), 165 / 166 (80 par m²), 139 / 171 (sans herbe) : **aucune différence mesurable** (bruit ±10 %). **Honnêtement** : l'herbe **apparaît progressivement** (une à quelques secondes après l'arrivée, le temps de décoder les photos) et par plaques (la classification se fait sur la couleur de la photo : le milieu de la piste, brun, n'a pas d'herbe) ; **vent** : un shader de sommets (`herbe_vent.wesl`, extension du matériau Bevy) déplace la pointe des brins (poids = alpha de la couleur de sommet, 0 au pied, 1 à la pointe) avec des rafales qui traversent le pré (deux sinus de phases différentes selon la position) ; amplitude de 5 cm à la pointe par défaut (**valeur d'essai**), `--vent-herbe m` la règle (0 = herbe immobile). **Vérifié** : le shader compile et l'herbe s'affiche sans erreur (les premiers essais ont révélé un mauvais chemin d'import, corrigé), le poids du vent est testé dans le générateur (pied 0, pointe 1), coût non mesurable en alternance (179 / 209 i/s avec vent, 181 / 152 sans vent, 184 / 198 sans herbe). **Non constaté** : le mouvement lui-même, **impossible à voir sur une image fixe** (aucun GIF ni vidéo) ; pas de fondu au bord du rayon, un seul niveau de densité, **aucune comparaison à des prairies réelles** ; ce n'est qu'une première pierre du détail au sol voulu (textures PBR, micro-relief, cailloux, haies) : voir `TODO.md` §5 quater.

![Herbe proche vue du sol : brins pâles dans les zones vertes de la photo](docs/images/59-herbe-proche.jpg)

**Nuages volumétriques : style cumulus** (`--nuages-vol`, `--nuages-simple` pour l'ancien rendu) : l'ellipsoïde de densité est plus haut, le bruit plus fin et plus contrasté (bords érodés, sommet bombé), les ombres plus marquées et le dessous plus gris. Comparaison sur capture avec les nuages bien formés (haut : disques lisses, bas : style cumulus). **Coût mesuré en alternance (3 tours, 720p, nuages présents)** : 139 i/s contre 153 (≈ −9 %), plancher de 120 i/s tenu. **Pourquoi les captures précédentes n'avaient pas de nuages** : à 14 h en juillet le modèle donne une base de cumulus (1 463 m) **au-dessus** du sommet de la couche convective (1 350 m), donc des thermiques « bleus » sans nuages, ce qui est cohérent ; sans `--mois/--heure`, les nuages existent. **Honnêtement** : c'est mieux que des disques mais **ce ne sont pas des cumulus de simulateur haut de gamme** (pas de diffusion multiple, pas de forme tourmentée, pas de nuages d'orage) ; jugement à l'œil seulement, aucune mesure d'écart à des photos réelles.

![Nuages volumétriques : disques lisses (haut) et style cumulus (bas)](docs/images/58-nuages-cumulus-style.jpg)

**Maisons à deux paliers de détail (LOD)** : dans un rayon de 600 m (hystérésis de 120 m contre les bascules, cellule de 400 m), les maisons à toit en pente passent en **palier détaillé** : débord de toit de 40 cm (la pente est conservée), **cheminée en brique** sur le faîtage (70 % des maisons, tirage déterministe, **part NON VÉRIFIÉE**) et **porte** de 1 × 2,1 m sur la face sud ; au-delà, le palier simple précédent. Le cœur (`extrude_detailed_at`) est testé : 300 maisons (rôles alignés sur les sommets, porte toujours présente, cheminée 1 m au-dessus du faîtage, débord mesuré, triangles à l'endroit, part de cheminées à 70 ± 8 %), pas de détail pour les bâtiments sans toit en pente, fusion des rôles. `--rayon-detail-bati m` règle le rayon (0 = palier simple partout). **Coût mesuré en alternance (3 tours, 720p)** : 158 i/s (détail à 600 m), 163 (sans détail), 161 (détail à 1 500 m) : aucune différence mesurable. **Étape 2 (01/12)** : **lucarnes** sur le pan sud (40 % des maisons d'au moins 8 m de long, part **NON VÉRIFIÉE** ; façade avec fenêtre en verre, deux joues, petit toit à deux pans posé sur la pente du grand pan : testé sur 400 maisons, jamais au-dessus du faîtage, triangles à l'endroit, rôles alignés) et **volets** vert-gris de part et d'autre des fenêtres, peints dans la texture de façade donc visibles aux deux paliers (teinte d'essai) ; coût mesuré en alternance : 170 / 169 i/s avec détail, 169 / 157 sans (aucune différence mesurable). **Honnêtement** : c'est une **première étape, l'effet est discret** aux distances de vol (image : palier simple en haut, détaillé en bas) ; **pas de fondu** entre paliers (bascule avec hystérésis, jamais de trou) ; **pas encore** de balcons, de tuiles texturées, ni de façades réelles ; les arbres restent des polyèdres grossiers, autre sujet de qualité à traiter.

![Maisons : palier simple (haut) et palier détaillé avec débord et cheminée (bas)](docs/images/56-maisons-simple-et-detail.jpg)

![Lotissement vu de 35 m : débords de toit, cheminées en brique, fenêtres à volets](docs/images/57-maisons-lucarnes-volets.jpg)

**Toits à deux pans ou en croupe** : 35 % des maisons (tirage déterministe sur la position, **part choisie à l'estime, NON VÉRIFIÉE**) reçoivent un toit en croupe à quatre pans de même pente (pyramide si l'emprise est presque carrée), les autres un toit à deux pans ; aire des pans et pente testées (à deux pans comme en croupe), part de 35 % vérifiée sur 4 000 bâtiments (± 3 points), coût identique en alternance (168 contre 170 i/s). Les petites emprises rectangulaires (25 à 400 m², hauteur 3 à 12 m, remplissage du rectangle ≥ 93 %) reçoivent un toit à deux pans (faîtage selon l'axe long, pente ≈ 35°, murs crème, tuiles terre cuite, brun ou ardoise) ; les autres bâtiments gardent le toit plat. **La forme du toit est une hypothèse de modélisation, pas une donnée** (la BD TOPO ne donne que l'emprise et la hauteur) ; la pente de 0,35 est **NON VÉRIFIÉE**. `--toits-plats` revient aux toits plats. **Façades** : les murs portent une texture de fenêtres (une fenêtre par travée de 3,5 m et par étage de 3 m, travées entières sur chaque mur, mipmaps calculées en lumière linéaire pour que les fenêtres se fondent à distance au lieu de scintiller) ; les toits et pignons sont plaqués sur un point de mur uni ; `--sans-facades` donne des murs unis. La travée et l'étage sont des **valeurs courantes NON VÉRIFIÉES**, la texture est **générée par le code** (verre bleuté, cadre clair, ombre d'appui), sans portes ni balcons ni volets. **Coût mesuré en alternance (3 tours, 720p)** : 153 i/s avec façades contre 161 sans (−5 %, dans le bruit de ±10 % de la machine), plancher de 120 i/s tenu. Coût mesuré en alternance : 161–164 i/s dans les deux cas (aucune différence mesurable). `--sans-bati` coupe l'affichage.

![Lotissement avec toits à deux pans, immeubles à toit plat](docs/images/51-toits-en-pente.jpg)

![Maisons à toits à deux pans et en croupe](docs/images/55-toits-pignon-et-croupe.jpg)

![Bâtiments à fenêtres vus à basse altitude près de la piste](docs/images/52-facades-fenetres.jpg)
 **Coût mesuré** (zone la plus dense, 720p, Roblox en parallèle donc valeurs absolues non comparables, mais comparaison relative valable) : sans bâti 112 i/s (p99 16,2 ms), rayon 3 km 111 i/s, 4,5 km 106 i/s (p99 18,1 ms), 6 km 106 i/s ; mémoire résidente 1,07 Go sans bâti, 1,35 Go avec (+ 275 Mo).

![Zone industrielle de Corbas en 3D](docs/images/21-bati-3d-zone-industrielle.jpg)

![Lotissements et bande d'herbe de l'aérodrome (à gauche)](docs/images/22-bati-3d-banlieue-et-piste.jpg)

### Le climat de Lyon sur 30 ans
Les conditions du jour peuvent venir de **30 ans de réanalyse ERA5** (1995–2024) : `--mois 7 --heure 15 --journee excellente`. La hauteur de couche limite, le point de rosée (donc la base des cumulus), le rayonnement (donc `w*`) et le vent viennent de la table. Juillet, journée excellente : **ciel bleu**, thermiques secs (base des cumulus au-dessus de la couche convective). Janvier, journée médiocre : couche de 460 m, petits cumulus. **`w*` est une estimation** : méthode, mesures et limites dans [`docs/recherche/13`](docs/recherche/13-climat-era5.md).

![Juillet, journée excellente : ciel bleu](docs/images/13-climat-juillet-excellente.jpg)

![Janvier, journée médiocre : couche basse et cumulus](docs/images/12-climat-janvier-mediocre.jpg)

### Décollage au sol remorqué
Les deux appareils **partent arrêtés sur la piste**, câble tendu. Le remorqueur accélère (poussée statique puis limite de puissance), le planeur roule derrière lui sur sa roue principale et sa roulette de queue, décolle **le premier** et reste bas jusqu'à ce que le remorqueur décolle à son tour (`--remorque --sol`). Mesure du test : remorqueur en l'air à 22 s (290 m), planeur à 24 s (350 m), tension maximale 2 kN pour un faible maillon à 6 kN.

![Roulage : les deux appareils sont encore au sol](docs/images/08-decollage-roulage.jpg)

![Le planeur vient de décoller derrière le remorqueur](docs/images/09-decollage-envol.jpg)

### Moto-planeur (ASH 31 Mi)
Le moteur reste dans le fuselage ; seul le **mât avec l'hélice sort par un vérin électrique** (touche `M`). On voit le mât et le disque de l'hélice à 7 750 tr/min. Le cycle complet est simulé, **pannes comprises** : vérin coincé si on sort le mât au-dessus de 120 km/h, surchauffe, grippage, panne sèche.

![Moto-planeur, mât sorti, moteur en marche](docs/images/06-moto-planeur-mat-sorti.jpg)

### Accidents
La physique ne triche pas : un planeur lâché sans pilote finit par entrer en spirale et s'écraser. L'affichage signale l'**accident** et propose de recommencer (`R`). Au niveau *Découverte*, des aides empêchent le décrochage et l'impact n'est pas fatal.

![Accident après une spirale](docs/images/07-accident-spirale.jpg)

## Ce qui marche aujourd'hui

| Domaine | État | Vérifié par |
|---|---|---|
| **Modèle de vol 6 degrés de liberté** | ✅ stabilité, décrochage, **décrochage différentiel par demi-ailes et vrille entretenue** (approchée), aérofreins, contacts avec le sol, rupture sur impact, **rupture des ailes par surcharge, flottement au-delà de la vitesse limite** | finesse mesurée 56 ± 4, inversion de virage 45° → −45° en moins de 7 s, décrochage à ±15 % de la théorie ; vrille entretenue 15 s puis sortie en 2 s ; vol normal identique bit à bit avec et sans le modèle de vrille |
| **Atmosphère** | ✅ thermiques à cycle de vie sans état, portance de pente, **turbulence de von Kármán** (roulis sur chaque aile) | loi des deux tiers de Kolmogorov, divergence nulle, roulis efficace 0 °/s en air calme, 2,7 °/s en conditions convectives |
| **Remorquage** | ✅ remorqueur, câble, rupture, largage, câble qui pend après largage, **panne moteur du remorqueur**, câble mou, collision | tension médiane 0,95 kN, maximum 2,1 kN pour un faible maillon à 6 kN ; Commodore 150 à 446 m contre 632 m pour le 180 après 80 s |
| **Moto-planeur** | ✅ mât, démarrage, poussée, consommation, échauffement, pannes | montée publiée de 3,6 m/s retrouvée à ±15 %, chute de 1,0 m/s mât sorti retrouvée à 2 % |
| **Volets, train rentrant, ballast d'eau** | ✅ volets −1 à +1 (touches F/G), train rentrable (T) avec atterrissage sur le ventre, ballast jusqu'à 140 kg avec vidange en 5 min (Y) ; masse affichée au HUD | décrochage plus lent volets pleins (−8 à −11 %), finesse 56,3 au neutre, 37,6 volets pleins, 67,8 volets négatifs ; décrochage en √masse avec l'eau ; comportement par défaut identique bit à bit ; **effets des volets, frottement du ventre, débit de vidange NON VÉRIFIÉS** |
| **Niveaux de difficulté** | ✅ Découverte, Pilote, Compétition, Instructeur (la physique ne ment jamais : seules les aides changent) | tests des aides |
| **Instruments et échanges** | ✅ MacCready, plané final, export **IGC**, sorties **NMEA** vers XCSoar, **rejeu exact** d'un vol, **variomètre sonore** (bips en montée, son grave en descente forte) et **bruit du vent** (croît avec la vitesse, plus aigu en vitesse ; touche `V` pour couper les deux) | rejeu identique bit à bit ; tests des générateurs (cadence, hauteur, continuité, croissance du bruit avec la vitesse) ; **aucun des deux sons n'a été écouté** (essai de démarrage de 14 s sans erreur) ; **trois profils de variomètre** (`--vario generique|xcsoar|aucun`) : le profil **XCSoar** reprend les valeurs lues dans son code source (200 / 500 / 1 500 Hz à −5 / 0 / +5 m/s, bips de 600 à 150 ms audibles aux deux tiers, son continu en descente) ; `aucun` = variomètre pneumatique sans son ; **profils LXNAV (« Linear positive ») et Borgelt ajoutés** d'après la logique décrite dans leurs manuels (filtre de 1,5 s du 80xx/90xx, seuils de 15 kt et −5 kt du B50), **mais leurs fréquences et cadences par défaut sont NON VÉRIFIÉES** (aucune valeur publiée trouvée) ; **profil de variomètre par planeur** : fichier `config/vario-par-planeur.txt` (modèle : `config/vario-par-planeur.exemple.txt`), une ligne `nom = profil [volume=…] [filtre=…] [bande-morte=…]`, `aucun` pour un planeur pneumatique ; **aucune affectation n'est inventée** (le simulateur ignore quel instrument équipe quel planeur du club, à compléter), `--vario` reste prioritaire ; **son de vitesse à adopter, branché dans le client : touche `K` (variomètre → vitesse XCSoar → vitesse Borgelt), `--vario lxnav|borgelt` ; MacCready fixe à 1 m/s et polaire générique, pas celle du planeur ; aucun de ces sons n'a été écouté par un pilote** (style XCSoar : grave continu = accélérer, pulsé = ralentir ; style Borgelt : alternance rapide = accélérer, lente = ralentir) ; Cambridge, Winter, Zander, Flarm : accès aux manuels impossible, **à relever avec des enregistrements de pilotes** ([`docs/recherche/15`](docs/recherche/15-sons-vario.md)) ; lois du profil générique **à ajuster avec des pilotes** |
| **Terrain** | 🟡 **relief réel** Lyon–Pilat (IGN, 132 tuiles de 25 m, 65 × 70 km) et **photos aériennes de l'IGN** (BD ORTHO, 12,5 m par pixel, 3 m autour de l'aérodrome, 150 Mo en mémoire, mipmaps et anisotrope) ; terrain d'essai si les données ne sont pas téléchargées | altitudes 125 à 1 428 m (Crêt de la Perdrix : 1 432 m) ; photos vues à l'écran ; **coutures** entre morceaux de niveaux différents |
| **Modèles 3D** | 🟡 planeur et remorqueur en maillages procéduraux (profils, fuselage effilé, verrière, winglets, hélice vrillée) ; à remplacer d'après des plans et des photos réels | 14 tests de cohérence des maillages ; captures lues ; pas de textures, pas de cockpit |
| **Remorquage au sol (décollage)** | ✅ roulage des deux appareils, décollage du remorqueur puis du planeur, câble tendu dès l'arrêt | roulage ≈ 350 m, décollage du planeur à ≈ 95 km/h en 24 s (Commodore 180) ; poussée statique et géométrie du train **estimées** |
| **Climat sur 30 ans (ERA5)** | 🟡 table mois × classe de journée × heure tirée de 10 776 jours ; **w\* estimé** (flux de chaleur non fourni) | juillet : 76 % de journées bonnes ou excellentes, janvier : 5 % ; **non calé** sur des vols réels |
| **Bâti 3D (BD TOPO)** | ✅ 56 897 bâtiments extrudés (toits à deux pans pour les maisons, toits plats sinon) dans un rayon de 4,5 km autour de la caméra (réglable : `--rayon-bati`), créés à la volée | chargement 584 ms, 1,2 million de triangles au total, 0 toit à l'aire fausse ; **hauteurs par défaut (6 m) et par étage (3 m) NON VÉRIFIÉES**, forme des toits supposée, pas de façades texturées |
| **Forêts, herbe, eau (BD TOPO), maille de terrain** | 🟡 arbres 3D à deux paliers de détail, herbe 3D proche avec vent, eau animée (ciel réfléchi, ondulations) et berges de rivière, maille du terrain réglable (`--maille`) ; **maille fine seulement aux abords des pistes : non fait** (le réglage vaut pour tout le niveau 0), pas de forêt dense en 3D à longue distance | captures et tests de chaque section du 01/12 ; coûts mesurés séparément |
| **Textures libres, caméra fixe** | 🟡 enduit et ardoise CC0 d'ambientCG (couleur, normale, rugosité) sur les murs et les toits, tuiles procédurales, balcons ; `--cam-fixe` pour les vues rapprochées | captures réelles avec et sans ; 575 tests ; tailles réelles des répétitions NON VÉRIFIÉES |
| **Nuages volumétriques** | 🟡 `--nuages-vol` (lancer de rayons) : **cumulus à bourgeons, diffusion multiple approchée et phase vers l'avant** (sections du 01/12), nettement plus définis qu'avant mais **toujours optionnels** (−18 % d'images) ; volutes et vraie diffusion multiple non faites | **machine libre, 30/11/2026** : 211 i/s (sphères) contre 191 i/s (volumétrique), soit +0,5 ms (+11 %) ; l'ancien +40 % venait de mesures avec Roblox en parallèle |
| **Apprentissage du remorquage côté remorqueur, équipage au sol, jeu en réseau (LAN)** | 🟡 `--remorqueur-pilote` (virage, largage, planeur à IA) et équipage au sol (coureur d'aile, signaleur) : **premiers jets** ; réseau : [ADR 0006](docs/decisions/0006-reseau-lan.md) **proposé** ; la couche réseau seule existe (ligne suivante) | test de virage de 72° ; voir [`docs/PLAN-ULTIME.md`](docs/PLAN-ULTIME.md) §7 |
| **Couche réseau LAN (`fg-net`)** | 🟡 **couche réseau seule, non branchée** : protocole UDP binaire versionné avec CRC-32 (`Hello`/`Welcome`, `Input` redondant ×4, `State`, ping/pong), hôte et client sans fil d'exécution, rôles Remorqueur / Planeur / Observateur avec refus propre, détection de coupure, RTT, interpolation à 100 ms et extrapolation bornée, simulateur de réseau dégradé ; **ni `Sim` à plusieurs aéronefs, ni `fg-rendu`, ni découverte des parties** | 57 tests (moins de 1 s) : 600 États reçus dans l'ordre ; avec 18 % de perte et 50 ms de gigue **simulées**, saut maximal 0,54 m par image (mouvement normal 0,51 m) contre 3 m sans tampon ; coupure détectée à 2,001 s ; 599 commandes sur 600 reçues avec 25 % de perte ; décodage de 10 000 paquets aléatoires et de toutes les mutations d'un bit sans panique ; **jamais essayée sur deux machines** (voir l'[ADR 0006 §6](docs/decisions/0006-reseau-lan.md)) |
| **Lien réseau ↔ cœur (`fg-lan`)** | 🟡 **hôte et client hors fenêtre, non branchés sur `fg-rendu`** : `LanHost` (`Sim` + `Host` : fusion des commandes par rôle, pas de 1/240 s d'après l'horloge, `State` à la cadence configurée, commandes fusionnées enregistrées pour le rejeu exact) et `LanViewer` (interpolation, aucune simulation locale) ; **un planeur + un remorqueur** (l'IA tient le rôle sans joueur), ni biplace ni plusieurs aéronefs, ni client Bevy `--heberger`/`--rejoindre` | 20 tests : remorqueur client en virage à fond 20 s (cap −172°, câble tenu), pose du client à moins de 3 mm de l'hôte au même pas, retard d'image 102 ms ; un client remorqueur ne peut ni larguer ni piloter le planeur (état final identique bit à bit à une partie sans client) ; déconnexion → l'IA reprend, sans NaN ; avec 20 % de perte et 50 ms de gigue **simulées**, câble tenu, 3,0 m d'écart avec le vol sans réseau après 30 s ; rejeu exact (empreinte identique) ; **jamais essayé sur deux machines** (voir l'[ADR 0006](docs/decisions/0006-reseau-lan.md), « Lien avec le cœur ») |
| **Codec de tuile maison (FGT1 codec 2)** | ✅ prédiction plane + codeur par intervalles binaire à contextes (modèle fin soutenu par un modèle grossier), sans perte sur les hauteurs quantifiées, décodage entier déterministe | 40 tuiles réelles contre le BIL : **9,7 fois** plus petit à 5 cm d'erreur max, **12,8 fois** à 12 cm, **16,4 fois** à 25 cm (**30 à 32 % de mieux que le codec 1**, qui donnait ×6,6 / ×8,9 / ×11,5) ; décodage 4,4 à 6,0 ms par tuile (profil de test) ; **÷ 20 atteint seulement avec le codec 3** (voir ligne suivante) |
| **Codec 3 (perte bornée)** | ✅ même prédiction plane, mais en boucle fermée avec résidu quantifié et même codeur à contextes ; l'écart maximal **mesuré** est écrit dans l'en-tête et ne dépasse pas l'erreur demandée ε | 40 tuiles réelles contre le BIL f32 : **×16,4** à ε = 0,25 m, **×21,8** à ε = 0,5 m, **×29,9** à ε = 1 m (écart maximal mesuré égal à ε) ; décodage 4 à 6 ms par tuile. **Le ÷ 20 n'est tenu qu'avec ε = 0,5 m** : c'est une perte, réservée aux tuiles lointaines (à choisir selon l'altitude) ; près du sol on garde le codec 2 sans perte. 62 tests `fg-zone` |
| **`fgpack` + lecture `.fgt` dans `load_mosaic`** | ✅ outil `fgpack <bil> <sortie> --eps 1.0` : les tuiles du relief réel se rechargent depuis des `.fgt` (le BIL reste lisible, il l'emporte s'il coexiste) ; fichier tronqué ou corrompu refusé sans panique | **132 tuiles réelles, 34,9 Mo de BIL** → 3,59 Mo sans perte (×9,7), 1,60 Mo à ε = 0,5 m (×21,8), **1,17 Mo à ε = 1 m (×29,7)**, 0,85 Mo à ε = 2 m (×41,1) ; erreur maximale mesurée = ε. Mathis juge 1 à 3 m acceptable tant que le relief est reconnaissable. **Utilisable dans le client** : `fgpack data\mnt data\mnt-fgt --eps 1.0` puis `fg-rendu --lyon data\mnt-fgt` (1,4 Mo sur disque au lieu de 34 Mo ; capture comparée à l'œil : relief reconnaissable, 211 i/s contre 227 i/s sur 6 s de banc, écart dans le bruit) ; le BIL reste le défaut |
| **Photos de détail près de la piste (0,5 m par pixel)** | ✅ `tools	elecharger-ortho-detail.ps1` : 16 tuiles de 1,6 km (3200 px, **24 Mo** au total, un carré de **6,4 km** autour de l'aérodrome ; 4 tuiles = 3,2 km et 6 Mo suffisent déjà), lues **avant** la couche large ; les morceaux de terrain qui les touchent passent de 512 à **2048 px** (niveau 0 : 4 m → **1 m par texel**) ; `--sans-detail` pour comparer | machine libre, scène de Corbas à 720p : **197 i/s** (16 tuiles) contre 189 i/s sans détail (bruit de mesure) ; pic de mémoire **1 190 Mo** (contre 1 046 Mo sans détail ; 1 064 Mo avec 4 tuiles) ; fabrication d'un morceau 65 ms (contre 16 ms sans détail) en tâche de fond. **Fondu de 60 m** au bord de la couche de détail (la netteté ne saute plus d'un coup de 0,5 m à 3 m par pixel ; mesuré avec le fondu : 191 i/s, p99 8,7 ms) ; au-delà du carré, la couche large reprend, **sans table de pages** |
| **Forêts, eau et cours d'eau (BD TOPO) — données** | 🟡 `tools	elecharger-sols.ps1` + `fg-zone::vegetation` : chargeurs, index par cellules, **arbres éparpillés de façon déterministe** dans les polygones (trous exclus, cellules voisines sans doublon) ; **affichés dans le client** (arbres à facettes dans un rayon de 1,2 km, `--sans-arbres`, `--rayon-arbres`) : coût mesuré **208 i/s contre 209 i/s** sans arbres (+0,12 ms de CPU, +0,35 ms de GPU), eau **pas encore affichée** (la photo la montre déjà) | 4 tuiles autour de Corbas : 4 659 zones de végétation (dont 2 262 reçoivent des arbres : bois, forêts, peupleraies), 370 surfaces d'eau, 561 tronçons ; **~11 Mo** sur disque. Hauteurs d'arbres **NON VÉRIFIÉES** ; voir [`docs/recherche/16`](docs/recherche/16-vegetation-et-eau.md) |
| **Ombres cuites dans la texture du sol** | ✅ `fg_zone::shadow` (bâtiments en prismes, arbres en ellipsoïdes, pénombre de ±1 texel, soleil quelconque, bords communs identiques entre carrés voisins) **appliqué à la texture** des morceaux de niveau 0, avant les mipmaps, **recuit avec le soleil** (voir « Soleil mobile ») ; `--sans-ombres` pour comparer ; coût d'affichage nul, 75 % de l'ombre franche (la photo a déjà ses ombres) ; **effet discret** là où la photo en contient déjà, net près des arbres et des bâtiments récents | 21 tests ; **32 à 50 ms** pour 2048² texels avec 2 000 bâtiments et 20 000 arbres (profil dev, machine possiblement bridée : majorant) ; sol supposé plat sous chaque objet (NON VÉRIFIÉ), pas d'ombre du relief |
| **Formation au remorquage : notation et scénarios** | 🟡 `fg_sim::training` : `TowTrainer` mesure câble, montée, vitesse, virages, position du planeur vu du remorqueur et largage ; `TowReport` donne une **note de 0 à 100** et des remarques en français ; 6 scénarios (standard, vent de travers, turbulence, rupture du faible maillon, largage prématuré, câble mou) ; **affichée dans le client** avec `--remorqueur-pilote` : note en direct dans le HUD, puis les 3 remarques les plus graves après le largage ; **scénarios sélectionnables** : `--formation standard|vent|turbulence|rupture|largage|cable` (implique `--remorqueur-pilote`) ; **mode instructeur** pendant la séance : touche `1` fait larguer le planeur, touche `2` coupe les gaz du remorqueur 4 s (**touches non essayées au clavier réel**, même mécanisme que les scénarios scriptés, vérifié en vol) | 15 tests ; remorquage standard **88/100**, virage brutal **9/100** (rupture du faible maillon) ; **tous les seuils sont NON VÉRIFIÉS** (à valider avec les instructeurs de Corbas, voir [`docs/recherche/17`](docs/recherche/17-formation-remorquage.md)) ; la note mesure aussi l'IA du planeur ; outil d'entraînement, **pas une évaluation officielle** |
| **Cockpit : trois vues, tête réglable, fil de laine, multi-projecteurs** | 🟡 touche `C` : **cockpit**, **décor + fil de laine**, **décor seul** ; tête du pilote réglable (pavé numérique 4/6/8/2/9/3, 5 remet à zéro, sauvegardé dans `config/cockpit.txt`) ; **fil de laine** animé par le dérapage réel ; `--vues [fichier]` : plusieurs vues pour plusieurs projecteurs (lacet, champ horizontal, zone de fenêtre ; modèle `config/vues.exemple.txt`) ; l'intérieur (planche de bord, cadrans animés, manche, pilote, verrière) est chargé depuis `assets/models/` | 48 tests `fg-rendu` ; vues multiples **essayées en capture seulement** (pas sur de vrais projecteurs) ; **fusion des bords faite** (`fondu=0.1` : courbe en lumière linéaire, profil de luminosité mesuré sur capture : 0,99 → 0,09 sur la bande) mais **vérifiée en capture seulement, pas avec de vrais projecteurs** ; **pas de projection hors axe ni de correction d'écran courbe** ; modèles de cockpit et de pilote (26 538 et 5 190 triangles) : générés par script Blender, **génériques et provisoires, pas ceux d'un planeur réel** ; verre en transparence simple (la transmission glTF rendait un verre opaque) |
| **Jeu en réseau local (LAN) : un joueur remorqueur, un joueur planeur** | 🟡 `--heberger [port]` (l'hôte pilote le planeur, simulation autoritaire) et `--rejoindre ip:port [--role remorqueur|planeur|observateur]` (le client envoie les commandes de son rôle, reçoit l'état, l'interpole avec 100 ms de retard) ; un client ne peut piloter que son rôle, si le joueur part l'IA du remorqueur reprend ; la connexion attend que la fenêtre soit stable et se rétablit seule | **essai réel sur la même machine** (hôte et client en banc, 45 s) : 60 états/s reçus, **RTT ≈ 8,5 ms**, aucune coupure ; 77 tests (`fg-net` 57, `fg-lan` 20, dont 20 % de perte + 50 ms de gigue simulés : 3 m d'écart, rejeu exact) ; **jamais essayé sur deux machines ni sur un vrai réseau** ; le client n'a ni vitesse air ni nœuds du câble (protocole v1) et ses nuages sont figés ; un seul planeur, pas de biplace |

## Ce que le simulateur ne sait pas encore faire (à lire)
- **Restes qui dépendent de quelqu'un ou d'une donnée** (état du 01/12/2026) : (1) la **vérification en vol au clavier** du virage du remorqueur n'a pas pu être faite (l'écran de la machine était verrouillé) ; (2) le **LAN** n'a jamais été essayé sur **deux machines** (découverte des parties essayée sur la carte réseau de cette machine) ; (3) les **sons de variomètre** n'ont **jamais été écoutés** par un humain (fichiers à écouter : `cargo run -p fg-avionique --example exporter_vario`) ; (4) la **vrille** perd encore **122 m par tour** contre 46 à 79 m dans les manuels de l'ASK 21 et du Blanik (référence de planeurs plus légers : échelle supposée) ; (5) **textures virtuelles**, **remorqueur à 6 degrés de liberté avec volets** et **retour d'effort** : pas commencés, faute d'écart mesuré, de polaires sourcées ou de matériel.
- **Relief : RGE ALTI à 5 m sur tout le corridor Lyon–Pilat (65 × 72 km, chargé à la demande), BD ALTI à 25 m au-delà** (correction du 01/12/2026, mesurée : `GetCapabilities` de la couche utilisée dit « BDAlti V1 au pas de 25m » ; sur une même tuile de 1,28 km à Corbas, 751 valeurs distinctes contre 63 279 pour le RGE ALTI). Le simulateur affiche donc un relief **interpolé** ; le RGE ALTI à 5 m (≈ 1,1 Go compressé pour la France entière, **estimé**) n'est pas encore branché : le chargement met toutes les tuiles en mémoire d'un coup (≈ 870 Mo en f32 pour le corridor Lyon–Pilat), il faut d'abord un chargement à la demande (ADR 0007). Détail : [`docs/recherche/21`](docs/recherche/21-tailles-couches-ign.md).
- **Tailles des données IGN** (mesurées sur échantillons réels, extrapolées à la France : **estimé**, [`docs/recherche/21`](docs/recherche/21-tailles-couches-ign.md)) : photos JPEG 3 m ≈ 13 Go, 1 m ≈ 106 Go, 0,5 m ≈ 380 Go, 0,2 m ≈ 1,7 To ; LiDAR HD 209 Mo par dalle de 1 km² (**mesuré** : 191 186 710 octets pour la dalle de l'aérodrome, vérifié par moi), ≈ 95 à 118 To pour la France ; BD TOPO brute ≈ 64 Go (l'ADR 0007 annonçait 114 Go pour le bâti seul, mesuré à ≈ 31 Go). **Budget 50 Go** : une base France (relief 5 m, photos 3 m, BD TOPO compacte) ≈ 20 Go, il reste ≈ 29 Go, soit ≈ 40 000 km² de photos à 0,5 m ou ≈ 9 000 km² à 0,2 m. Limites : un seul site de montagne, WMS jamais testé en parallèle, format compact de la BD TOPO encore à écrire.
- **Vrille : la cible de 79 m par tour n'est pas justifiée à 21 m** ([`docs/recherche/23`](docs/recherche/23-vrille-references-monoplaces.md), six points chiffrés cités). Seul monoplace trouvé : Standard Astir III (15 m), 5 s et 220 ft = 67 m par tour (manuel constructeur ; **non recoupé par moi**, le serveur m'a répondu HTTP 999) ; Twin Astir 100 m par tour (**recoupé** : « a height loss of about 100 m (300 ft.) per turn », p. 25). Ramenées à 21 m par la loi d'échelle (extrapolation **indicative**, non démontrée : r = 0,22 sur 6 points, envergures de 15 à 17,5 m seulement), les valeurs vont de 74 à 154 m (médiane 111 m) ; les 122 m du modèle y tombent, mais restent 1,3 fois au-dessus de la valeur ramenée du seul monoplace (94 m), et le modèle chute 2,4 fois plus vite (32,5 contre 13,4 m/s). Le CD90 (1,6) est cohérent avec trois ajustements publiés de Hoerner (1,61 à 1,69, **calculés**) et ne change la perte que de ±5 %. **Pas de manuel d'un planeur de 21 m** (JS1, DG-1000S : 403, non contournés) : à récupérer à la main.
- **Remorqueur à 6 ddl avec volets : les données manquent encore** ([`docs/recherche/22`](docs/recherche/22-donnees-remorqueurs-volets.md), recherche par un agent Sonnet) : sur 128 cases (16 grandeurs × 8 remorqueurs), **96 renseignées dont 62 par une source primaire** (fiches EASA/FAA, manuels, constructeur), 32 absentes ; **aucune valeur lue sur un abaque**. Recoupé par moi : la fiche EASA.A.379, note 5, p. 48, limite la masse en remorquage du Commodore à **760 kg (MS 892) et 780 kg (MS 893)**, contre 980 et 1 050 kg de masse maximale, ce que le catalogue du simulateur **ignore**. **Bloquants réels** : aucun coefficient de moment, d'efficacité des gouvernes, d'inertie, de CLmax moteur en marche (le Husky passe de ≈ 1,67 à ≈ 2,5 avec le souffle d'hélice, **déduit**) ni de CD0 par cran de volets ; **Do 27A sans source primaire** (le décrochage de Wikipédia impliquerait un CLmax d'environ 5, inutilisable) ; manuels du Commodore, de la Wilga et du DR400/180R introuvables. Le manuel lu du DR400 est celui de la 180 **Régent**, pas de la 180R ; les valeurs du Pawnee viennent d'une brochure lue par un outil de résumé, **à relire**. Remèdes proposés : essais en vol instrumentés (décrochages par cran, trim, doublets, montées avec et sans planeur), puis calcul AVL/XFLR5 recalé dessus. **Le 6 ddl avec volets n'est donc pas commencé** : il aurait des coefficients inventés.
- **Nuages** : un seul lobe de phase, diffusion multiple à trois octaves, pas de volutes ; naissance et mort des cumulus **prouvées par test**, pas filmées ; couche jamais traversée.
- La **vrille** est **approchée**. Depuis le 22/11/2026, le décrochage est **différentiel par demi-ailes** (5 bandes par demi-aile, vitesse locale exacte) sur une courbe de portance **en plateau** après le décrochage (chute de 15 % jusqu'à ≈ 30°) : manche arrière et palonnier à fond depuis un décrochage à 1 g, le planeur entre en **vrille entretenue** (même sens pendant 15 s, rotation 1,36 rad/s autour de la verticale, soit un tour en 4,6 s, incidence 37°, assiette −47°) et **en sort par la manœuvre standard** (rotation arrêtée 2 s après le palonnier opposé, 4,2 g et 171 km/h au plus pendant la ressource). Mais elle reste **plus lente et plus rapide en chute** que les seuils fixés : |r| 0,92 rad/s pour ≥ 1,0, chute 28,8 m/s pour ≤ 28 (test `vrille_a` laissé ignoré, seuils non relâchés). L'ASH 31 Mi est interdit de vrille volontaire : aucune donnée réelle ne permet de caler ces valeurs. Tous les coefficients ajoutés sont **NON VÉRIFIÉS**, et la vrille dépend surtout de deux dérivées du vol normal elles aussi non vérifiées (efficacité de la direction, effet de dièdre). Détails, séries temporelles et essais : [`docs/recherche/14-vrille.md`](docs/recherche/14-vrille.md).
- Les **valeurs du modèle de vol** (inerties, dérivées de stabilité…) sont des **estimations d'avant-projet**, marquées *NON VÉRIFIÉ*. Seules deux sont calées sur des chiffres publiés : la **finesse 56** et la **chute minimale 0,47 m/s** de l'ASH 31 Mi 21 m. Aucun pilote d'ASH 31 n'a encore jugé le comportement : le planeur est dit **« approché »**.
- La **montée en remorquage** (4 à 5 m/s) est **probablement surestimée**, voir [`docs/recherche/11`](docs/recherche/11-remorqueurs-et-cable.md) §5. Ne pas la présenter comme une performance du Commodore.
- Les **paramètres du câble** sont des hypothèses : il n'existe encore aucun relevé d'un vrai remorquage (questions Q4 et Q5 de la [BIBLE](BIBLE.md)).

## Performances mesurées

### Correction du 06/12/2026 : le sol réécrivait ses 228 matériaux à chaque image (×2 sur la scène de Lyon)

**Trouvé en cherchant pourquoi le profil release paraissait plus lent que le dev.** Une première série (`--lyon --bench 8`) comparait en réalité deux scènes différentes : le release avait déjà fabriqué les 228 morceaux de terrain, le dev seulement 35. Option ajoutée : **`--attendre-terrain`** (la mesure ne commence qu'une fois tout le terrain fabriqué, ce qui rend les séries comparables). Avec elle, la scène complète de Lyon tournait à **≈ 50 i/s** (20 ms par image) au lieu des 211 i/s de la mesure du 30/11 ; la bisection a donné :

| Scène (720p, release, `--attendre-terrain`) | Image |
|---|---|
| Terrain d'essai, planeur seul | **4,9 ms** (205 i/s) |
| Relief réel de Lyon seul (sans photos, bâti, forêts ni eau) | **4,6 ms** (217 i/s) |
| + photos aériennes (le reste désactivé) | **14,1 ms** (71 i/s) |
| + bâti seul | 5,4 ms (187 i/s) |
| Scène complète, avant correction | **15,2 ms** (66 i/s) ; indépendant de la résolution (640 × 360 : 15,0 ms, 1 080p : 15,8 ms) et de chaque option (`--sans-bati`, `--sans-arbres`, `--sans-eau`, `--herbe 0`…) |

Les photos donnent **un matériau par morceau** (228) contre un seul sans photos. Le profil GPU ne montrait que **+1,7 ms** (passe opaque 3,2 → 4,8 ms) mais l'allocation d'uniformes passait de 0,03 à 0,53 ms : le reste était du travail côté rendu. **Cause** : `sky::update_sun` réécrit `SunState` à chaque image (`*state = new`), `ground_detail::update_sun` croyait donc à un changement et appelait `get_mut` sur **tous les matériaux du sol à chaque image**, ce qui les fait ré-extraire et ré-uniformiser. **Correctif** : on ne réécrit les matériaux que si la direction du soleil du shader a bougé d'au moins 0,002 (≈ 0,1° de hauteur : une écriture toutes les quelques dizaines de secondes au temps normal, NON VÉRIFIÉ).

| Série alternée, profil **dev**, scène complète de Lyon, 720p, `--heure 14 --attendre-terrain`, 3 tours | Image moyenne | i/s | p99 |
|---|---|---|---|
| Avant (`main` du 06/12) | **17,46 / 17,60 / 17,51 ms** | **57** | 20,2 à 20,9 ms |
| Après le correctif | **8,65 / 8,75 / 8,76 ms** | **114 à 116** | 10,0 à 10,1 ms |

**Gain mesuré : × 2,0 (−50 % de temps d'image)**, mêmes options, même machine, même profil. **Dev contre release** (série du 06/12, avant correctif, 3 tours alternés, sans `--heure`) : dev 20,3 / 22,4 / 20,6 ms, release 20,2 / 19,2 / 19,3 ms, soit **le release est de 0 à 14 % plus rapide**, loin de l'écart attendu : la scène est limitée par le travail de rendu, pas par le code du cœur. **Maille du terrain (`--maille n`, dev, mêmes options)** : 64 (32 m, défaut) **9,06 ms**, 128 (16 m) **9,68 ms (+0,6 ms, p99 13,3 ms)**, 256 (8 m) **22,5 ms (44 i/s, p99 250 ms)** : seule la maille de 16 m reste raisonnable pour mieux montrer le relief de 5 m ; pas adoptée par défaut (gain visuel faible au Pilat, voir plus haut).

**Essai d'endurance (06/12, release, scène complète de Lyon)** : 5 allers-retours menu → chargement → 10 s de vol → menu de suite, 140 s : **mémoire du processus stable autour de 2,6 Go** (2 297 à 2 709 Mo, aucune croissance d'un tour à l'autre), 28 à 37 fils, **1 880 à 1 940 entités retirées à chaque retour au menu**. **Constat honnête** : 2,6 Go est élevé pour une scène de ce type (textures du sol, cache d'images, relief) ; non décomposé. **Cosmétique connu** : un avertissement de Bevy (« Entity despawned ») apparaît dans la console à chaque retour au menu, sans effet visible, origine non localisée.

**Release avec toutes les nouveautés du 06/12 (arbres modélisés, nuages volumétriques, HUD, bilan ; 720p, 3 tours)** : **7,90 / 8,01 / 7,94 ms (127 / 125 / 126 i/s)**, p99 9,6 à 9,8 ms (recompilation finale avec la canopée mesurée et la pause automatique : 9,07 / 7,78 / 7,96 ms, le premier tour étant un démarrage à froid) ; **1080p : 8,76 ms (114 i/s)**, p99 10,7 ms ; **temps de chargement en release** : données 0,7 s + premier anneau de terrain 6,7 s (**≈ 7,4 s**, contre ≈ 17 s en dev).

**Release après correctif (même série d'options, 3 tours)** : **7,60 / 7,75 / 7,82 ms (131 / 129 / 128 i/s)**, p99 8,8 à 9,0 ms, contre 15,2 ms avant (**× 2,0 aussi en release**) et 8,65 à 8,76 ms en dev après correctif (le release est ≈ 10 % plus rapide que le dev). La compilation release prend **21 min 47 s** (LTO « thin », `-j 1`, ce portable). **Non expliqué** : l'écart avec les **211 i/s** du 30/11 (4,7 ms) : la scène a gagné depuis des ombres cuites, de l'herbe, des arbres détaillés, une eau animée, des textures et le relief fin, chacun mesuré seul à son entrée ; et l'écart avec la scène **sans photos** (4,6 ms) : les photos donnent **un matériau par morceau (228)**, ce qui reste le plus gros coût de rendu (+3 ms) : piste dans le TODO (matériau commun avec tableau de textures). Le tableau ci-dessous n'est **pas** refait : ses valeurs du 22 au 30/11 sont celles de scènes plus simples.

Un pas de simulation (1/240 s) coûte **de 2,8 à 21 µs** selon le modèle, pour une cible de moins de 200 µs : la physique ne pèse pas sur la fluidité.
**À retenir** : ces chiffres datent des 22 au 30/11 (scène plus simple). Depuis, la scène a reçu des ombres cuites, de l'herbe 3D, des arbres détaillés, des maisons à deux paliers, une eau animée, des tuiles et des textures libres, dont **le coût a été mesuré à chaque fois, séparément**, et jugé non mesurable ou de quelques pour cent (voir chaque section) ; la machine est de plus **bridée** (horloge du processeur à 1 201 MHz sur 2 803 MHz) : les images par seconde varient de ±40 % d'une série à l'autre, et seules les séries alternées en médiane sont fiables. Ce tableau n'a pas été refait en entier : à refaire sur une machine non bridée.

## Essayer le simulateur

Prérequis : Windows, [Rust](https://rustup.rs/) stable. Compiler Bevy demande **beaucoup de mémoire** : fermer les autres programmes et limiter à une tâche à la fois.

```powershell
# Raccourcis sur le Bureau (menu, et vol direct à Lyon) : visent target
elease s'il existe, sinon target\debug
powershell -ExecutionPolicy Bypass -File tools
accourcis.ps1
# Release : chargement ≈ 7 s et ≈ 10 % plus rapide, mais ≈ 22 min de compilation (-j 1) ; debug : ≈ 5 min, chargement ≈ 17 s
cargo build --release -j 1 -p fg-rendu
cargo build -j 1 -p fg-rendu
target\debug\fg-rendu.exe                       # menu principal, puis chargement et vol dans la même fenêtre (Échap : pause)
target\debug\fg-rendu.exe --sans-menu          # vol libre direct, corps rigide
target\debug\fg-rendu.exe --lyon --remorque --cap 0 --plein-ecran   # plein écran sans bordure (F11 : bascule)
target\debug\fg-rendu.exe --aide                # niveau Découverte (aides actives)
target\debug\fg-rendu.exe --remorque            # départ en remorquage (Commodore 180)
target\debug\fg-rendu.exe --remorque pawnee     # ou commodore150, dr400, pawnee, supercub, wilga, husky, do27
target\debug\fg-rendu.exe --remorque --sol        # décollage au sol remorqué
target\debug\fg-rendu.exe --lyon data\mnt-fgt   # relief compressé par fgpack (codec 3, 1 m d'erreur max)
target\debug\fg-rendu.exe --lyon --remorqueur-pilote --cap 0   # vous pilotez le remorqueur (A/D virage, W/S tangage, U/J gaz, L largage)
target\debug\fg-rendu.exe --lyon --formation rupture --cap 0   # scénario de formation noté (rupture du faible maillon)
target\debug\fg-rendu.exe --lyon --remorque --cap 0 --heberger        # hôte LAN (vous pilotez le planeur)
target\debug\fg-rendu.exe --lyon --remorque --cap 0 --rejoindre 192.168.1.20:4777   # client LAN (remorqueur par défaut)
target\debug\fg-rendu.exe --lyon --remorque --sol --cap 0   # dans l'axe nord de la piste de Corbas
target\debug\fg-rendu.exe --moto                # moto-planeur : mât, moteur
target\debug\fg-rendu.exe --eau 140             # planeur lesté de 140 kg d'eau (F/G volets, T train, Y vidange)
powershell -ExecutionPolicy Bypass -File tools\telecharger-mnt.ps1   # télécharge le relief IGN (≈ 35 Mo, une seule fois)
powershell -ExecutionPolicy Bypass -File tools\telecharger-climat.ps1   # télécharge 30 ans d'ERA5 (≈ 13 Mo)
powershell -ExecutionPolicy Bypass -File tools\telecharger-ortho.ps1   # télécharge les photos aériennes (≈ 12 Mo)
powershell -ExecutionPolicy Bypass -File tools\telecharger-bati.ps1   # télécharge les bâtiments 3D (≈ 33 Mo)
target\debug\fg-rendu.exe --lyon                # relief, photos et bâtiments, départ à Lyon-Corbas
target\debug\fg-rendu.exe --lyon --rayon-bati 6000   # bâtiments plus loin (ou --sans-bati)
target\debug\fg-rendu.exe --lyon --bench 25 --profil    # audit des millisecondes (CPU par système, GPU par passe)
target\debug\fg-rendu.exe --lyon --nuages-vol           # essai de nuages volumétriques
target\debug\fg-rendu.exe --lyon --mois 7 --heure 15 --journee excellente   # conditions tirées du climat
target\debug\fg-rendu.exe --lyon --pos -31000 -32500 --agl 1000   # vers le Pilat
target\debug\fg-rendu.exe --capture image.png --warp 25 --bank 0.5 --view chase   # prend une photo
target\debug\fg-rendu.exe --capture image.png --capture-delai 60            # attend 60 s de plus avant la photo (le planeur vole pendant ce temps)
target\debug\fg-rendu.exe --capture image.png --capture-film 8 --capture-glisse 30 --cam-fixe 0 0 50 90 -5 --sol  # 8 images de suite à 1/60 s, caméra avançant à 30 m/s
target\debug\fg-rendu.exe --bench 30 --res 1920x1080                              # mesure les performances
target\release\fg-rendu.exe --echelle-rendu 0.75                               # 3D à 75 %, interface nette (0,5 à 1 ; 0 = automatique)
```

| Touche | Action |
|---|---|
| `A` / `D` | inclinaison (ailerons) |
| `W` / `S` | piquer / cabrer |
| `Q` / `E` | palonnier |
| `Espace` | aérofreins |
| `L` | larguer le câble |
| `M` | sortir ou rentrer le mât (moto-planeur) |
| `I` | contact moteur |
| `U` / `J` | gaz plus / moins |
| `C` | changer de caméra (poursuite, cockpit, bout d'aile, lointaine) |
| `P` | pause |
| `+` / `-` | vitesse du temps |
| `R` | recommencer |
| `H` | masquer l'affichage |

## Remorqueurs et leurs chiffres

Le catalogue (`crates/fg-vol/src/tug.rs`) ne contient que des valeurs **lues sur une page identifiée** (sources et trous dans [`docs/recherche/11`](docs/recherche/11-remorqueurs-et-cable.md)). Une valeur introuvable reste **absente**, jamais inventée.

| Remorqueur | Moteur | Puissance | Montée en remorquage (simulation) |
|---|---|---|---|
| Rallye **Commodore 150** (MS.892) | Lycoming O-320 | 150 ch | la plus faible des quatre |
| Rallye **Commodore 180** (MS.893) | Lycoming O-360 | 180 ch | référence (recalée sur la montée publiée) |
| Robin DR400/180R | Lycoming O-360 | 180 ch | — |
| Piper Pawnee 235 | Lycoming O-540 | 235 ch | — |

| Piper **Super Cub** 150 | Lycoming O-320 | 150 ch | recalée sur la montée publiée (4,9 m/s) |
| PZL **Wilga** 35A | Ivchenko AI-14RA (étoile) | 260 ch | recalée sur la montée publiée (5,5 m/s) |
| Aviat **Husky** A-1C-180 | Lycoming O-360 | 180 ch | recalée sur la montée publiée (7,6 m/s) |
| **Dornier Do 27**A | Lycoming GO-480 | 275 ch | montée déduite du temps pour atteindre 1 000 m (estimation) |

D'autres existent au catalogue sans modèle (Rallye 235, Waco Minerva 220 ch, Remo 212, Pawnee 150 et 260) : leurs masses ne sont pas encore trouvées.

## Comment c'est construit

Un **cœur de simulation sans fenêtre** (testable sans carte graphique, déterministe) et **un seul programme qui dépend de Bevy**, le client d'affichage.

```mermaid
flowchart LR
  subgraph cœur["Cœur (Rust, f64, sans Bevy, déterministe)"]
    base["fg-base<br/>repère Lambert-93, atmosphère OACI"] --> zone["fg-zone<br/>terrain, tuiles"]
    base --> atmo["fg-atmo<br/>thermiques, turbulence, nuages"]
    base --> vol["fg-vol<br/>6 ddl, câble, remorqueurs, moteur"]
    zone --> sim["fg-sim<br/>pas fixe 240 Hz, aides, rejeu"]
    atmo --> sim
    vol --> sim
    avio["fg-avionique<br/>MacCready, plané final"]
    es["fg-es<br/>IGC, NMEA"]
  end
  sim -- "instantanés versionnés" --> rendu["fg-rendu (Bevy 0.20.1)<br/>terrain, ciel, nuages, planeur, affichage"]
```

Décisions d'architecture : [`docs/decisions/`](docs/decisions/) (ADR 0002 à 0005). Le moteur graphique ne modifie jamais la physique ; le cœur avance à pas fixe, quel que soit le nombre d'images par seconde.

## Journal d'avancement (pull requests)

| PR | Sujet |
|---|---|
| #1 | Décisions d'architecture (moteur, zone et altitudes, cœur et pas de temps) |
| #2 | Socle du simulateur : cœur testé, 6 ddl, remorqueurs, client Bevy, premier banc |
| #3 | Corps rigide branché dans le jeu : palonnier, aides, orientation exacte |
| #4 | Ciel dégradé et cumulus issus des thermiques |
| #5 | Turbulence de von Kármán avec gradients sur les ailes et la queue |
| #6 | Remorquage complet : remorqueur, câble, rupture, largage |
| #7 | Moto-planeur : mât à vérin, moteur, pannes |
| … | PR #8 à #102 : voir `gh pr list --state merged` (menu pro, cockpit, soleil mobile, ombres cuites, LAN, codec 3, nuages, eau, bâti à deux paliers, etc.) |
| #103 à #107 | Herbe 3D proche, vent dans l'herbe, arbres à deux paliers, palier décidé sur la distance au bord, ombrage de relief du sol |
| #108 à #113 | Taux de virage du remorqueur (0,21 rad/s), vrille : données publiées, mesure de performance, nuages mesurés, export WAV des variomètres, découverte des parties LAN |
| #114 à #120 | Balcons, vérification clavier (blocage documenté), eau animée, maille réglable, vrille calée sur les manuels (traînée de plaque, échelle) |
| #121 à #126 | Berges de rivière, tuiles des toits, caméra fixe, balcons corrigés (étage enterré), eau et berges constatées, premiers cumulus observés |
| #127 à #135 | Cumulus à bourgeons, fondu testé, berges d'étangs (optionnelles), survol et base de la couche, bourgeons secondaires écartés, diffusion multiple, phase vers l'avant |
| #136 à #138 | Textures libres CC0 (enduit, ardoise), normales et rugosité, mise à jour du README avec les dernières captures |
| #139 à #143 | Textures libres du sol, relief du sol par les normales, TODO mémoire GPU, catalogue de 32 textures CC0 2K (agent Sonnet), bâtiments sur le catalogue |
| #173 | **Photos du sol en tableaux de textures** : −1,8 ms (−19 %) à l'identique |
| #172 | **Textures de couleur du catalogue en BC1** (÷ 8 de mémoire de carte) |
| #170 | **Manette complète** (palonnier, largage, volets, gaz, train, vidange, caméra) ; test de vrille actif dans l'enveloppe ramenée à 21 m |
| #169 | **Raccourcis** (`tools/raccourcis.ps1`), essai d'endurance, mesures du release final |
| #168 | **Pause automatique** à la perte de focus de la fenêtre ; MNH complet (2 912 tuiles, 740 Mo) |
| #167 | **Toits plats noirs corrigés** (`NaN` du shader), enduits variés par bâtiment |
| #165 | **Hauteur des arbres mesurée** (MNH LiDAR HD à 5 m) et clairières ; étude BD Forêt, OCS GE, canopée |
| #164 | **Travelling de départ** de la caméra de poursuite après le chargement |
| #161 | **Nuages volumétriques par défaut** (qualité moyen et plus), réglage « Nuages » |
| #160 | **Bilan de vol** (statistiques, écran de fin, Rejouer) ; R relançait le terrain d'essai au lieu du sol réel : corrigé |
| #158 | **Arbres** : 7 espèces × 3 niveaux de détail (modèles Blender) dans les forêts ; README performances (release × 2,0 après correctif) |
| #157 | **Performances** : le sol réécrivait ses 228 matériaux à chaque image (× 2,0 sur la scène de Lyon, mesuré en dev) ; banc `--attendre-terrain` |
| #155 | **Réglages** : volume général (menu et pause), liste des commandes ; option `--attendre-terrain` du banc |
| #154 | **HUD v2** : quatre grands instruments, alerte, fiche d'informations, ligne d'état, Barlow avec accents |
| #153 | **Parcours de préparation** (zone, vol, météo ERA5 réelle, briefing, « Prêt à voler »), accents partout, ouverture animée, manette |
| #152 | **Fenêtre unique** : menu, chargement (progression réelle), vol, pause et retour au menu dans un seul processus ; police Barlow avec accents |
| #144 à #148 | Tailles réelles des couches IGN (agent Sonnet), **correction : le relief est de la BD ALTI 25 m**, références de vrille de monoplaces et données de remorqueurs avec volets (agents Sonnet), mise à jour du README |

## Sols nets, matières fabriquées et balisage (29/12/2026)

- **Matières faites par le jeu** (`fg-zone/src/matieres.rs`) : herbe, terre, enrobé, gravier et tôle ondulée sont dessinés au démarrage (brins, cailloux, granulats, avec leur relief). Aucun fichier ni serveur ; les textures ambientCG du sol sont retirées. La photo aérienne ne donne plus que la teinte de près.
- **Relief sans géométrie** : parallaxe et ombre propre sur le sol à moins de 14 m, carte de profondeur sur la tôle des hangars.
- **Bords nets** (`fg-zone/src/sols.rs`) : routes, chemins et pistes en dur viennent de la BD TOPO de l'IGN (tout terrain français), sous forme de carte de distances ; l'aire bitumée de Falaise, ses lignes et ses balises rondes sont relevées sur la photo à 25 cm.
- **Herbe dense** (`fg-rendu/src/herbe_gpu.*`) : environ 300 000 brins placés par la carte graphique autour du terrain (trois anneaux), sans calcul par image côté processeur ; au-delà, l'ancienne herbe par cellules prend le relais.
- Limites : vérifié en rendu logiciel seulement, **aucun chiffre d'images par seconde sur une vraie carte graphique** ; tailles et couleurs des matières sont des valeurs d'habillage.

## Par où commencer

| Tu es… | Lis |
|---|---|
| Nouveau dans le projet | `BIBLE.md` (ce qui est décidé), puis `TODO.md` (ce qu'il y a à faire) |
| Développeur ou agent IA | `CONTRIBUTING.md`, puis `CLAUDE.md` |
| Physicien | `docs/recherche/` (surtout 02, 04, 06, 11), `CONTRIBUTING.md` §Physique |
| Pressé | `docs/ROADMAP.md` (feuille de route et blocages) |

## Dossiers
- `crates/` : le code Rust (`fg-base`, `fg-zone`, `fg-atmo`, `fg-vol`, `fg-sim`, `fg-avionique`, `fg-es`, `fg-rendu`)
- `BIBLE.md` : référence unique des décisions, statuts et questions ouvertes
- `TODO.md` : tâches, une ligne = une branche
- `docs/ROADMAP.md` : état, axes de différenciation mesurables, paquets de travail
- `docs/decisions/` : décisions d'architecture (ADR), le code les suit
- `docs/recherche/` : recherches sourcées (marché, physique, données, remorqueurs et câble)
- `docs/mesures/` : mesures de performance, avec leur méthode
- **Profilage** : `fg-rendu --bench 25 --profil` affiche le temps CPU par système et le temps GPU par passe (horodatages GPU) ; premier audit dans `docs/PLAN-ULTIME.md` §8
- `docs/PLAN-ULTIME.md` : **plan « qualité maximale, coût minimal, grande carte »** (textures virtuelles, codec 2, nuages volumétriques, LOD), avec l'état mesuré
- `docs/mesures/lyon-vole.md` : **rapport d'état « Lyon vole »** (mesures, limites, prochaines étapes)
- `docs/images/` : captures de ce README
- `assets/` : modèles, textures, données **optimisés** et leur `REGISTRE.md` (source, licence)

## Règles essentielles
1. Branche + demande de fusion ; **Mathis fusionne** (il a délégué la gestion du dépôt à l'agent le 21/11/2026). Rien sur `main` directement.
2. Toute valeur physique chiffrée cite sa **source** ou sa **mesure**.
3. Aucun asset sans ligne dans `assets/REGISTRE.md` ; aucun fichier brut de Fab dans le dépôt.
4. Aucun identifiant, jeton ou donnée personnelle (traces de vol de tiers sans consentement).
5. Planeurs et cockpits : d'après la réalité et des références, jamais inventés ni générés par IA.

## Licence et gouvernance
Flight Glider est dirigé par **AstroQuestStudio** de manière indépendante (voir [GOVERNANCE.md](GOVERNANCE.md) et l'[audit de publication](docs/AUDIT-PUBLICATION.md)). Licence open source cible proposée : `GPL-3.0-or-later` après levée complète des contrôles `NG-02` et `NG-38` ; voir [`LICENSE`](LICENSE) et [`assets/REGISTRE.md`](assets/REGISTRE.md).
