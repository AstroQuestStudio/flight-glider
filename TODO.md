# TODO — flight-glider

Une ligne = une tâche = une branche = une demande de fusion. Format : `- [ ] (qui) tâche — critère de fin`.
Qui : `M` Mathis · `IA` agent IA (sur sa branche) · `Phys` groupe physique · `?` à attribuer. Mathis tient ce fichier à jour ; tout membre peut proposer une ligne par PR.
La liste détaillée des 25 actions fusionnées est dans `docs/recherche/10-confrontation-chatgpt.md` §5.

## NEXT GENERATION — open source, France, salons et passionnés (07/12/2026)

AstroQuestStudio dirige le simulateur indépendamment de ses utilisateurs associatifs. Voir [cahier des charges](docs/NEXT-GENERATION.md), [sources et droits](docs/OPEN-ASSETS.md) et [brief agents](docs/NEXT-GENERATION-AGENTS.md). Les tâches historiques sont conservées. Aucune case NG n'est terminée sans preuve de branchement et tests.

### P0 — socle et exactitude
- [x] (IA/M/Phys) **NG-01 — Clarifier gouvernance et publication** — Vérifié le 07/12/2026 (`docs/AUDIT-PUBLICATION.md`, `GOVERNANCE.md`, `LICENSE`, `README.md`, `CONTRIBUTING.md`) : historique Git 100 % `astroqueststudio@gmail.com`, 0 secret, gouvernance AstroQuestStudio clarifiée, `GPL-3.0-or-later` proposée après levée de quarantaine `NG-02` et décision finale de bascule publique (`NG-38`).
- [x] (IA/M/Phys) **NG-02 — Inventaire des dépôts et assets ouverts** — Vérifié le 07/12/2026 (`assets/manifest.json`, `THIRD_PARTY_NOTICES.md`, `tools/audit_assets.py`) : 100 assets suivis hachés en SHA-256, commits amont vérifiés (`ask21` `fa350ab5` GPL-2.0-or-later, `france-geojson` `5d34ee6d` Etalab, `DG-101G`/`asw20`/`textures/gen/` en quarantaine documentée).
- [x] (IA/M/Phys) **NG-03 — Supprimer les faux appareils** — Vérifié le 07/12/2026 (`ac3d.rs`, `menu_data.rs`, `tow_view.rs`, `tug.rs`, `hud.rs`, `session.rs`, `menu.rs`) : suppression des substitutions silencieuses (`DG500` != `dg101g.ac`, `ASH31`/`Discus2c` != `asw20.ac`, `WT9` réservé à `Wt9Dynamic`), `Ask21` par défaut, badge `[PROTOTYPE]` et interdiction en formation validée.
- [x] (IA/M/Phys) **NG-04 — Aircraft SDK et validateur** — Vérifié le 07/12/2026 (`fg-vol/src/sdk.rs`, `fg-rendu/src/ac3d.rs`, `tools/validate_aircraft.py`, `tools/blender/sdk_ac3d_tool.py`) : schéma SI `aircraft.toml`, validation géométrie/masses/pivots/licences, préservation de l'arborescence AC3D (`AcObjectNode`) et filtrage `-mi` ; testé via Cargo et Blender 5.3.0.
- [x] (IA/M/Phys) **NG-05 — ASK21 de référence** — Vérifié le 07/12/2026 (`assets/aircraft/ask21/aircraft.toml`, `fg-vol::Airframe::ask21_estimate`, `fg-sim::AirframeKind::Ask21`, `cockpit_view::CockpitSeat` avant/arrière `F8`) : finesse 34 ± 1,5 et chute mini 0,65 ± 0,05 m/s vérifiées par test rigide 6 DDL, manifeste validé SDK/Python et inconnues documentées.
- [x] (IA/M/Phys) **NG-06 — Câble au sol** — Vérifié le 07/12/2026 (`fg-vol/src/cable.rs`, `fg-sim/src/tow.rs`) : contacts nœuds/segments avec `Ground`, frottement de Coulomb sur pente, extrémités libres, tampon préalloué sans allocation par sous-pas et force `on_a` maintenue après largage ; tests déterministes verts.
- [x] (IA/M/Phys) **NG-07 — Fil de laine** — Vérifié le 07/12/2026 (`fg-sim/src/lib.rs`, `fg-avionique/src/yaw_string.rs`, `fg-rendu/src/cockpit_view.rs`) : `Snapshot` schéma 3 expose `wind` et `omega`, solveur `YawStringFilter` sur vitesse air relative `(vel - wind)_corps + ω × r_verrière` et butée verrière ; tests vent traversier sans dérapage et glissade sans vent verts.
- [x] (IA/M/Phys) **NG-08 — Cycle d'attelage complet** — Vérifié le 07/12/2026 (`fg-vol/src/tug.rs`, `fg-sim/src/{tow,replay,lib}.rs`, `fg-rendu/src/{crew_view,hud,keybinds,scene,session,main}.rs`) : automates `TowPhase` et `TugPhase` (`Parking`, `TugTaxi`, `CableFree` au sol, `HookCheck`, `SlackTakeup` sans choc, `ReadyForTakeoff`, `TakeoffRoll`, `Climb`, `Released`, `Separation`, `TugReturn`, `Aborted`), touches `B`/`N` + `--cycle-sol`, rejeu `FGR1` schéma 14 et tests déterministes verts.
- [x] (IA/M/Phys) **NG-09 — Banc de référence** — Vérifié le 07/12/2026 (`crates/fg-rendu/src/{bench,scene,session,main}.rs`, `tools/bench_ng09.py`, `docs/mesures/banc-ng-09.md`) : télémétrie release avec graine fixe (`--graine`), percentiles `p50`/`p95`/`p99` + `1 % min`, RAM processus (`K32GetProcessMemoryInfo`), actifs CPU/GPU, passes GPU `Vulkan` et chargement froid/chaud mesurés sur `Iris Xe` (`corbas-sol-froid` 98,7 i/s / 1 % min 38,0 ; `corbas-vol-eleve` 59,0 i/s / 1 % min 35,5).
- [x] (IA/M/Phys) **NG-10 — Registre de fidélité** — Vérifié le 07/12/2026 (`docs/REGISTRE-FIDELITE.md`, `fg-vol/src/sdk.rs`, `menu.rs`) : classification `Constructeur`/`Mesure`/`Estime`/`Inconnu` de toute la flotte, câble, météo, relief et mention explicite *outil non homologué* dans l'interface.

### P1 — simulation et formation
- [x] (IA/M/Phys) **NG-11 — Rig Blender** — Vérifié le 07/12/2026 (`fg-rendu/src/ac3d.rs`, `scene.rs`, `tools/blender/sdk_ac3d_tool.py`) : extraction et articulation des gouvernes/aérofreins AC3D (`aileronL/R`, `elevator`, `rudder`, `speedbrakeL/R`) avec pivots de charnière exacts, limites ASK 21, suivi de flexion des ailes et générateur d'armature Blender 5.3.0 testé.
- [x] (IA/M/Phys) **NG-12 — Cockpit cliquable** — Vérifié le 07/12/2026 (`fg-rendu/src/{cockpit_view,lx9000,hud,scene,main}.rs`) : raycast 3D souris (`ray_sphere_hit`) sur largage, aérofreins (+ molette), volets, train, bouton manche, siège F8, LX9000 et bascule mode pur sans HUD, unifiés vers `Stick` et testés.
- [x] (IA/M/Phys) **NG-13 — Instruments réutilisables** — Vérifié le 07/12/2026 (`fg-avionique/src/instruments.rs`, `fg-rendu/src/{main,session,cockpit_view,lx9000,hud}.rs`) : `Altimeter` QNH, `indicated_airspeed_kmh`, `LowPass` TE, compas, `AvionicsBus` 12 V, `VhfRadio` 8.33 kHz, `FlarmRadar` CPA, calculateur MacCready et commandes cockpit 3D branchées ; 57/57 tests `fg-avionique` + 183/183 `fg-rendu` verts.
- [x] (IA/M/Phys) **NG-14 — Remorqueur 6 DDL** — Vérifié le 07/12/2026 (`fg-vol/src/tug.rs`, `fg-sim/src/{tow,replay}.rs`, `fg-rendu/src/{main,session}.rs`) : structure `Tug6Dof` avec couple au crochet de queue (`r × F`), vitesse air vraie (`vel - wind`), poussée hélice + RPM, volets et train rétractable (`Wt9Dynamic`) + profils `TugProfile` par appareil, option `--remorqueur-6ddl`, tests et schéma replay `15` verts.
- [x] (IA/M/Phys) **NG-15 — Câble V2** — Vérifié le 07/12/2026 (`fg-vol/src/cable.rs`, `fg-sim/src/tow.rs`, `fg-rendu/src/tow_view.rs`) : tampon nodal préalloué sans allocation par sous-pas, force côté remorqueur conservée après largage, rupture localisée (`break_segment`, `decouple_at`), maillage 3D tubulaire (`CableTube`) à rayon adaptatif anti-scintillement ; tests `fg-vol`/`fg-sim`/`fg-rendu` verts.
- [x] (IA/M/Phys) **NG-16 — Personnel au sol** — Vérifié le 07/12/2026 (`fg-rendu/src/crew_view.rs`) : 3 humanoïdes riggés à articulations 2 segments (`CrewJoint` hanche/genou + épaule/coude), solveur IK analytique 2D (`solve_arm_ik_2d`) sur crochet de nez et saumon réel calculé depuis l'envergure du planeur (`target_wingspan_m`), marche/course bornée (`step_towards_xy`) sans téléportation et gestes par `TowPhase` ; 186/186 tests `fg-rendu` verts.
- [x] (IA/M/Phys) **NG-17 — Séparation et retour** — Vérifié le 07/12/2026 (`fg-vol/src/tug.rs`, `fg-sim/src/{tow,replay}.rs`, `fg-rendu/src/session.rs`) : `SeparationConfig` configurable gauche/droite, `step_separation_safe` et `step_return_safe` vérifiant la marge relief anticipée devant l'avion et l'écartement latéral planeur/câble avant toute descente ; tests `fg-vol` (102/102) et `fg-sim` (64/64) verts.
- [x] (IA/M/Phys) **NG-18 — Radio FR hors ligne** — Vérifié le 08/12/2026 (`fg-avionique/src/radio_fr.rs`, `fg-rendu/src/{radio_audio,vario_audio,main}.rs`) : immatriculations & phraséologie vélivole FR (123.500 auto-info / 118.150 Saint-Auban / 121.250 Corbas), déclenchement PTT `P` + événements de remorquage + swap fréquence, synthèse squelch passe-bande 8.33 kHz sans allocation et bandeau sous-titre HUD + bruits d'aérofreins/roulage/buffeting.
- [x] (IA/M/Phys) **NG-19 — Aides modulaires** — Vérifié le 07/12/2026 (`fg-sim/src/difficulty.rs`, `fg-rendu/src/{main,session,salon}.rs`) : `ModularAssists` (`coordinated_rudder`, `pitch_stability_trim`, `tow_follow_assist`, `show_trajectory_thermals`), profil explicite `Difficulty::expert()` sans aucune aide, options `--expert`/`--aide-remorquage`/`--salon` ; physique de base inchangée.
- [x] (IA/M/Phys) **NG-20 — Mode salon** — Vérifié le 07/12/2026 (`fg-rendu/src/{salon,hud,scene,session,main}.rs`) : fonctionnement 100 % hors-ligne (`--salon`, `--salon-duree`), sessions bornées 3–8 min, micro-tutoriel 30 s évolutif sur le HUD et réinitialisation opérateur rapide sur `R`.
- [x] (IA/M/Phys) **NG-21 — Académie** — Vérifié le 07/12/2026 (`fg-sim/src/training.rs`, `fg-rendu/src/{salon,hud,session,main}.rs`) : `PreFlightChecklist` à machine d'états réelle (`Pending`/`Checked`/`Fault`), `AcademyLesson` dont rupture câble basse altitude reproductible (`--lecon`), avertissement explicite *outil non certifiant* et tests verts.
- [x] (IA/M/Phys) **NG-22 — Flotte première vague** — Vérifié le 08/12/2026 (`tools/blender/build_fleet_glb.py`, `fg-rendu/src/{glb_aircraft,ac3d,hangar_3d,menu_data}.rs`, `assets/aircraft/*/aircraft.toml`) : 5 modèles `.glb` PBR Blender 5.3 CC0-1.0 (`dg101g.glb`, `asw20.glb`, `discus2c.glb`, `ash31mi.glb`, `dr400_180r.glb`) à profils NACA cambrés et gouvernes articulées + ASK 21 de référence ; `validate_aircraft.py` (6/6) et `ng22_charge_flotte_glb_blender_et_gouvernes` verts.
- [x] (IA/M/Phys) **NG-23 — Sillage et aérologie** — Vérifié le 08/12/2026 (`fg-atmo/src/wake.rs`, `fg-sim/src/lib.rs`, `fg-rendu/src/session.rs`) : paire de tourbillons marginaux Burnham-Hallock & souffle d'hélice du remorqueur (`tug_wake_field`), gradient logarithmique de vent (`wind_gradient_factor`) et effet de sol Prandtl (`ground_effect_factor`), préservant le déterminisme des empreintes ; tests `fg-atmo` (30/30) et `fg-sim` verts.

### P2 — qualité et France entière
- [x] (IA/M/Phys) **NG-24 — Orthophotos** — Vérifié et mesuré le 07/12/2026 (`fg-rendu/src/{terrain,ortho}.rs`, `docs/mesures/banc-ng-09.md`) : 228 morceaux sur 64 tableaux paginés, échantillonnage bilinéaire sur grille `hs` pré-évaluée sans appels virtuels dans `chunk_texture_shaded`, mipmaps en place sans réallocations ; `terrain::build_chunk` `36,34 ms -> 31,45 ms` et `corbas-vol-eleve` `59,0 -> 63,5 i/s` sur Iris Xe.
- [ ] (IA/M/Phys) **NG-25 — Streaming France** — packs régionaux, relief grossier national, détail à la demande, préchargement directionnel, caches LRU et quotas, aucune I/O bloquante image.
- [x] (IA/M/Phys) **NG-26 — Instanciation/LOD** — Vérifié le 07/12/2026 (`fg-rendu/src/{trees_view,bati_view,terrain}.rs`, `docs/mesures/banc-ng-09.md`) : désactivation `NotShadowCaster` sur terrain niveau >= 1, forêts `lod >= 1` et bâtiments > 1 200 m hors cascades d'ombres ; `per_view_shadow_pass` `2,146 -> 1,948 ms`, `main_opaque_pass_3d` `3,259 -> 2,852 ms`.
- [ ] (IA/M/Phys) **NG-27 — Textures et mémoire** — KTX2/BC selon support, mipmaps, atlas, budgets RAM/VRAM, préchauffage shaders, téléchargement différentiel.
- [x] (IA/M/Phys) **NG-28 — Rendu adaptatif** — Vérifié le 07/12/2026 (`fg-rendu/src/{gfx,main,session}.rs`) : contrôleur `AdaptiveBudget` (`--adaptatif [fps]`) à hystérésis sans oscillation ajustant rayons arbres/bâti et ombres tout en gardant cadence physique 240 Hz fixe et HUD net ; palier ombres 1024/2048 px par qualité et test unitaire vert.
- [ ] (IA/M/Phys) **NG-29 — France fidèle** — IGN BD ORTHO/RGE ALTI/BD TOPO ; données aérodromes et droits par couche, repères/altitudes ; métropole puis DROM selon disponibilité.
- [ ] (IA/M/Phys) **NG-30 — Aérodromes vivants** — Corbas et Saint-Auban pilotes du pipeline ; hangars, remorques, manches à air, pistes, trafic ; approximation indiquée.
- [x] (IA/M/Phys) **NG-31 — Qualité visuelle** — Vérifié le 08/12/2026 (`fg-rendu/src/{env_lighting,hangar_3d,scene,vortex_view,herbe_view,herbe_vent.wesl,eau_surface.wesl}.rs`) : `GeneratedEnvironmentMapLight` HDR `Rgba16Float` cubemap ciel alpin/studio hangar sur caméras 3D, cascade d'ombre cockpit serrée (`minimum_distance: 0.12`, `first_cascade_far_bound: 14.0`, `near: 0.12`), rubans 3D alpha-fondus aux saumons (`build_ribbon_mesh`), herbe sensible au souffle d'hélice/passage bas et reflets émeraude alpins de l'eau ; 192/192 tests `fg-rendu` verts.
- [x] (IA/M/Phys) **NG-32 — Interface et accessibilité** — Vérifié le 08/12/2026 (`fg-rendu/src/{ui_glass,ui_glass.wesl,menu,hangar_3d,main}.rs`) : `UiMaterial` verre dépoli GPU (`GlassPanelMaterial`) + ombres `BoxShadow`, picking natif Bevy 0.20 (`PointerOver`/`PointerOut`/`PointerClick` sans `Interaction` déprécié), Hangar 3D interactif en direct dès l'accueil (`VOL EXPRESS`, `PRÉPARER UN VOL`, `MODE SALON`, `ACADÉMIE`), fiche polaire/appareil en temps réel et manette/clavier AZERTY/QWERTY.
- [x] (IA/M/Phys) **NG-33 — Pipeline assets IA** — Vérifié le 08/12/2026 (`tools/blender/build_fleet_glb.py`, `tools/gen_cc0_textures.py`, `tools/audit_assets.py`, `tools/validate_aircraft.py`) : génération paramétrique Blender 5.3 hors ligne sous licence CC0-1.0 vérifiée, sources éditables traçables, SHA-256 à 100 % et 0 actif en quarantaine (`audit_assets.py --check` vert).

### P3 — communauté
- [x] (IA/M/Phys) **NG-34 — Contributions ouvertes** — Vérifié le 07/12/2026 (`LICENSE`, `Cargo.toml` `GPL-3.0-or-later`, `.github/ISSUE_TEMPLATE/`, `.github/PULL_REQUEST_TEMPLATE.md`, `.github/workflows/ci.yml`, `CONTRIBUTING.md`, `tools/audit_assets.py` 0 quarantaine) : gouvernance ouverte AstroQuestStudio, audit licences/SDK automatisé et gabarits de PR/issues en place.
- [ ] (IA/M/Phys) **NG-35 — Interopérabilité** — XCSoar NMEA/IGC, matériel, suivi tête, VR, multiprojection, profils calibration.
- [ ] (IA/M/Phys) **NG-36 — Multijoueur** — LAN puis internet facultatif, rôles élève/instructeur/remorqueur/sol, état autoritaire, réseau dégradé et replay.
- [ ] (IA/M/Phys) **NG-37 — Expansion** — 15–25 types et 5–8 remorqueurs seulement après validation interne de fidélité, treuil, motoplaneur, compétition, vache.
- [ ] (IA/M/Phys) **NG-38 — Distribution** — installateur Windows, packs manifestés, checksums, sources correspondantes, crédits et mode offline ; publication après NG-01.


### R&D — technologie et sprint Tripo (voir [ENGINE-INNOVATION.md](docs/ENGINE-INNOVATION.md), [TRIPO-SPRINT.md](docs/TRIPO-SPRINT.md))
- [ ] (IA/M) **R00** — URGENT : confirmer date de fin Tripo (13/12 estimé), crédits et droits ; exporter modèles/textures/sources et preuves de provenance avant expiration. Pas de renouvellement imposé.
- [ ] (IA/M) **R01** — Constituer bibliothèque Tripo par lots : personnages, remorques, véhicules, matériel, bâtiments, accessoires ; priorité à la complexité et réutilisation, QA et provenance.
- [ ] (IA/M) **R02** — Tester TripoSR local MIT sur GPU 8 Go si disponible ; TRELLIS.2 MIT sur GPU 24 Go ou démo publique avec quota ; Blender reste obligatoire pour contrôle géométrique.
- [ ] (IA/M) **R03** — Bevy 0.20.1 : activer/tester CompressedImageSaver, ctt BCn/mipmaps et KTX2, comparer VRAM, qualité, chargement, compatibilité ; compression offline.
- [ ] (IA/M) **R04** — Profilage Tracy/wgpu timestamps/RenderDoc ; bench release GPU/CPU séparés, frame pacing, p50/p95/p99, mémoire et stutters, mêmes seed et scènes.
- [ ] (IA/M) **R05** — Orthophotos : texture array/atlas paginé, matériau partagé, bordures et mipmaps ; reproduire 228 lots et écart 14/4,6 ms avant modification.
- [ ] (IA/M) **R06** — Budget qualité adaptatif : 30/60/120 FPS, hystérésis, résolution dynamique décor, cockpit net ; comparer CAS/FSR1 et fallback sans upscale.
- [ ] (IA/M) **R07** — Instanciation/LOD : Bevy natif, culling hiérarchique, imposteurs, regroupement arbres/bâtiments ; fallback ancien GPU sans bindless/compute obligatoire.
- [ ] (IA/M) **R08** — Terrain : comparer CDLOD actuel, bevytiles et geometry clipmaps ; erreur écran, coutures et collision ; benchmark avant remplacement.
- [ ] (IA/M) **R09** — Packs France : COG/GDAL offline, PMTiles pour cartes, .fgt conservé si meilleur, lecture par plage, compression, checksums, quotas, préchargement directionnel.
- [ ] (IA/M) **R10** — Aircraft compiler : glTF Transform/meshoptimizer, noms/pivots/skins/morphs préservés, LOD, compression ; vérifier extensions Bevy avant usage.
- [ ] (IA/M) **R11** — Physique : JSBSim oracle externe, Avian/XPBD pour contacts si utile, XFOIL/AVL/OpenVSP offline pour estimation documentée ; ne pas remplacer le cœur sans tests.
- [ ] (IA/M) **R12** — AnimationGraph Bevy et IK simple, pied au sol, main au crochet, LOD d'animation des NPC, animations déterminées par états.
- [ ] (IA/M) **R13** — Radio offline : voix préenregistrées ou Piper avec licences modèles/voix ; whisper.cpp facultatif hors boucle temps réel ; validation phraséologie.
- [ ] (IA/M) **R14** — Aérologie : vent par champ spatial, ascendances/onde, sillage et turbulence multi-échelle ; comparaison IGC et références ouvertes, sans CFD temps réel.
- [ ] (IA/M) **R15** — Scène vivante : spatial hash, trafic et personnel simulés à fréquence adaptative hors interaction ; trajectoires déterministes, sécurité de séparation simulée.
- [ ] (IA/M) **R16** — Audio : spatialisation, échantillons par appareil, resampling, variations selon charge/vent/position ; budgets voix actives et absence d'allocations audio.
- [ ] (IA/M) **R17** — R&D Gaussian splatting/photogrammétrie : démonstrateur décor statique uniquement, licences et géométrie collision séparées, pas de dépendance VRAM imposée.
- [ ] (IA/M) **R18** — Pipeline génération procedural : Blender Python + Geometry Nodes, assets par seed, variantes/livrées, décimation, baking, validateur automatique.
- [ ] (IA/M) **R19** — Régression : tests déterministes, captures comparables, GPU low-end et dédiés, test sessions longues, téléchargement hors ligne ; CI sans GPU + runner réel dédié.
- [ ] (IA/M) **R20** — Veille Bevy : inventorier les fonctions de 0.20.1 déjà utilisables, PR et futures versions ; porter seulement après microbench et vérifier licences.
- [ ] (IA/M) **R21** — Architecture de chargement : files de tâches bornées, budgets upload par frame, décompression hors thread rendu, cache RAM/VRAM, backpressure et annulation.
- [ ] (IA/M) **R22** — Pilotage sans dépendance cloud : éditeur avion/scénarios et packs locaux ; build reproductible, assets générés offline, jamais d'IA requise en jeu.
- [ ] (IA/M) **R23** — Garde-fous publication : licence code/poids/assets séparée, notices et sources, audit historique, aucun modèle aux restrictions territoriales non satisfaites.


## Images & Textures à générer (`image-generator`, suivi des quotas)
- [x] `assets/menu/logo.png` — Emblème vectoriel Flight Glider (256×256 RGBA)
- [x] `assets/menu/scene_alpes.jpg` — Scène grand angle planeur dans les Alpes
- [x] `assets/textures/gen/cirrus_clouds.jpg` — Voile de cirrus seamless
- [x] `assets/textures/gen/piste_asphalte_marquage.jpg` — Asphalte de piste avec marquages
- [x] `assets/textures/gen/toit_canal_fr.jpg` — Tuiles canal françaises
- [x] `assets/textures/gen/manche_a_air.jpg` — Manche à air rouge/blanche
- [x] `assets/textures/gen/champ_ble_sillons.jpg` — Sillons agricoles
- [x] `assets/textures/gen/roche_falaise_alpes.jpg` — Roche calcaire/granit alpine seamless
- [x] `assets/textures/gen/neige_glacier_alpes.jpg` — Neige soufflée / névé alpin seamless
- [x] `assets/textures/gen/foret_coniferes_canopee.jpg` — Canopée de conifères vue du dessus
- [x] `assets/textures/gen/cockpit_carbone_tableau.jpg` — Fibre de carbone du tableau de bord
- [x] `assets/textures/gen/foret_feuillus_canopee.jpg` — Canopée de feuillus vue du dessus
- [x] `assets/menu/scene_corbas_pro.jpg` — Scène grand angle planeur au soleil couchant

## Feuille de route « France 3D & Qualité 2026 » (Piliers A–E validés le 06/12)
- [x] (IA) **Globe 3D France & Régions (80 Go OK)** (PR #200) : globe/relief 3D interactif de la France seule avec 55 aérodromes recensés, filtres par régions et gestionnaire de packs régionaux téléchargeables (`data/cache/`).
- [x] (IA) **A1 — Streaming RGE ALTI 5 m + BD ORTHO HD** (PR #201) : relief 5 m (`HIGHRES`) et orthos haute définition pour chaque site/région streamée (`ign_stream.rs`).
- [x] (IA) **A2 — Streaming BD TOPO France entière** (PR #201) : téléchargement WFS IGN des bâtiments 3D, forêts et plans d'eau/rivières mis en cache dans `data/cache/<ident>/`.
- [x] (IA) **A3 — Streaming progressif en vol** (PR #201) : préchargement des tuiles voisines en vol cross-country sans coupure.
- [x] (IA) **B1 — Branchement réel des textures PBR générées** (PR #202, #204) : `roche_falaise_alpes.jpg`, `neige_glacier_alpes.jpg`, `cockpit_carbone_tableau.jpg` avec mapping triplanaire sans couture.
- [x] (IA) **B2 — Nuages en rues, altocumulus & raymarch adaptatif** (PR #203) : rues de cumulus alignées au vent, couche altocumulus/cirrus, pas adaptatifs par distance.
- [x] (IA) **B3 — Forêts vivantes & Translucidité** (PR #202) : translucidité solaire sur les cimes (`trees_view.rs`).
- [x] (IA) **C1 — Écran LX9000 / Flarm actif dans le cockpit 3D** (PR #204) : carte déroulante, vecteur vent, finesse d'arrivée, échos thermiques/trafic.
- [x] (IA) **C2 — Cockpit carbone & instrumentation 3D** (PR #204) : tableau carbone.
- [x] (IA) **C3 — Audio spatialisé pro** (`vario_audio.rs`) : vario acoustique, souffle aérodynamique, bruit de câble/treuil.
- [x] (IA) **D1 — Circuits FAI & Tâches chronométrées** (PR #205) : points de virage, cylindres de validation, suivi HUD.
- [x] (IA) **D2 — Thermiques & Brise de pente couplés** (`fg-atmo`) : ascendances alignées sous les vrais cumulus 3D + pente selon relief et vent.
- [x] (IA) **E1/E2/E3 — Images finales, Briefing pré-vol & Galerie README** (PR #206) : visuels finaux générés, briefing avec circuit, captures multi-régions dans `README.md`.

## Phase 2 — Priorités Critiques & Innovation Ultime (retour visuel du 06/12)
- [x] (IA) **Pop-in des arbres & rendu végétation** (PR #209, #214) : fondu progressif anti pop-in par tramage stochastique jusqu'à 3,4 km, imposteurs lointains, cartes 2D croisées et cimes texturées (`foret_coniferes_canopee.jpg`, `foret_feuillus_canopee.jpg`) selon l'altitude.
- [x] (IA) **Ombres propres au rapprochement (PCSS + cascades 4 niveaux) & Toits PBR** (PR #211) : `experimental_pbr_pcss` (`soft_shadow_size: Some(2.0)`), 4 cascades jusqu'à 1,1 km avec fondu 35 % et texturation gravillons/joints 4×8 m des toits plats industriels (`toits_tuiles.wesl`, `bati_view.rs`).
- [x] (IA) **Aide à la navigation & Français irréprochable pour débutants** (PR #210) : correction des libellés HUD/remorquage, calculateur de navigation en français clair et assistant débutant contextuel (`beginner_guidance`) + affichage affiné des ascendances.
- [x] (IA) **Relief 5 m & Ortho 0,5 m/px partout en France + Globe 3D HD** (PR #208) : `fine_relief_over` et `load_canopy` sur `data/cache/<ident>/mnt-5m`, streaming/préchargement `ortho-detail` à 0,5 m/px et Globe 3D France (220×220) texturé par satellite IGN HD avec aperçu piste/météo.
- [x] (IA) **Unification terrain & Optimisation nuages** (PR #212) : `ARRAY_SIDES` `64..=2048` px (`MAX_ARRAYS = 64`), ombres portées des nuages synchronisées avec le vent réel et raymarching optimisé au-delà de 18 km.
- [x] (IA) **Multi-planeurs, Wing Flex, LX9000 interactif & Météo Live** (PR #213) : `Discus-2c`, `ASH 31 Mi`, `ASK 21` (envergures/livrées, flexion des ailes sous g, aérofreins et train animés), zoom LX9000 (`[` / `]`) et météo réelle en ligne Open-Meteo (`--meteo-live`).

## 0. Fondations du dépôt (cette semaine)
- [x] (IA) README, CONTRIBUTING, BIBLE, TODO, gabarits de demande de fusion, `.gitattributes` — relus par M
- [ ] (M) Relire BIBLE.md et corriger ce qui est faux
- [x] (IA) Dépôt privé créé et poussé : AstroQuestStudio/flight-glider (21/11)
- [ ] (M) Cloner le dépôt sur l'autre PC (`gh repo clone AstroQuestStudio/flight-glider`) et y travailler par branches
- [ ] (M) Protéger `main` (réglage GitHub, peut exiger une offre payante pour un dépôt privé personnel), inviter les membres actifs un par un (accès « écriture », `main` protégée, fusion par M seul)
- [ ] (M) Répondre aux questions Q1–Q14 de la BIBLE (§8)
- [x] (IA) Écrire les ADR 0002 (moteur et seuils de bascule), 0003 (zone, projection, altitudes, formats), 0004 (cœur, pas de temps, déterminisme) — propositions rédigées le 21/11, voir `docs/decisions/`
- [x] (IA) ADR 0002, 0003, 0004 acceptés le 21/11 par délégation de Mathis ; questions encore ouvertes pour lui : Q2, Q3, Q6, Q13

## 1. Décisions bloquantes
- [ ] (M) Accès au dépôt Veystralis et liste des travaux moteur à reprendre (Q6)
- [ ] (IA) Banc n°0 : Bevy Veystralis vs Bevy 0.20.1 amont sur le corridor Lyon–Pilat (images/s, temps d'image au 99e centile, mémoire) — tableau commité
- [ ] (M) Convention écrite avec IPSA Flight (Q8) avant tout code commun ; vérification de marque (Q7)
- [ ] (?) Licence de SoaringEVO clarifiée (Q9)

## 2. Semaine « Lyon vole » (démarre après ADR 0002–0004 validés)
- [ ] (IA) Espace de travail `fg-*` : `fg-core` (sans fenêtre), `fg-vol`, `fg-atmo`, `fg-terrain`, `fg-app`
- [ ] (IA) `zonegen` : corridor Lyon–Pilat depuis RGE ALTI + BD ORTHO + BD TOPO, en tuiles versionnées
- [ ] (IA) Visionneuse de terrain, banc n°1 : `bevytiles` contre terrain maison
- [ ] (IA) `fg-vol` M0 : corps rigide ancré sur la polaire ASH 31 Mi 21 m (tests bloquants : finesse 56 ± 1,5 ; chute mini 0,47 ± 0,03 m/s)
- [ ] (IA) Table climat mois × heure × régime (ERA5, 1991–2020) et thermiques d'Allen sans état
- [ ] (IA) Instruments, export IGC, sortie NMEA vers XCSoar
- [ ] (M) Démo J7 : go / no-go

## 3. Codec, remorquage, difficulté
- [ ] (IA) Format de tuile versionné + trait `TileDecoder` (référence simple : hauteurs 16 bits + zstd, imagerie BC7)
- [ ] (IA) Banc n°2 codec : 4 candidats, 3 altitudes, mesures de `decisions/0005` §2
- [ ] (IA) Veille technologique : DirectStorage, mesh shaders, work graphs, compression de textures neuronale, état dans wgpu/Bevy 0.20 — note dans `docs/recherche/`
- [ ] (IA) Cœur multi-corps : liaison câble (masse-ressort-amortisseur), remorqueur à IA
- [ ] (IA) Profils de difficulté par axes (aides hors du cœur)
- [ ] (M/Phys) Relevés d'un vrai remorquage avec le club (tension du câble, vitesses) (Q4, Q5)

## 4. Planeurs
- [ ] (IA) ASH 31 Mi : récupérer profil, polaire détaillée, débattements, inerties (manquants dans `docs/recherche/04`)
- [ ] (IA) Goat 4 : importer les DXF (domaine public), maillage de test du pipeline
- [ ] (M) Fauconnet : fiche de vol et plans (Angers, DGAC, Scheibe, papiers du vendeur) ; accord de l'association avant toute découpe
- [ ] (M) Message pour le musée d'Angers (rédigé par IA, envoyé par M)

## 5. Actifs et images
- [ ] (IA) `assets/REGISTRE.md` rempli pour chaque asset intégré (source, licence, acheteur, empreinte)
- [ ] (M) Choisir sur Fab ce qui sert ; l'IA liste les licences ; pas d'achat avant contrôle de la mention « UE-Only »
- [ ] (IA) Images (textures, identité visuelle, interface, ambiances) via le pipeline d'images ; jamais cockpit ni planeurs

## 5 bis. MOTEUR BEVY : ajouter un MAXIMUM d'améliorations (voulu par Mathis, ne jamais oublier)
*Décision de Mathis (30/11/2026) : Bevy est une base qu'on **adapte et améliore** pour notre usage ; on ne se limite pas aux frontières du moteur. Aujourd'hui **aucune ligne de Bevy n'est modifiée** : tout est dans nos modules par-dessus la 0.20.1 (dernière version publiée). Le tri des 659 PR ouvertes est dans `docs/recherche/19-bevy-prs.md` (+ rapports 19-bevy-prs-1 à 4).*

- [ ] (IA) **Créer `vendor/bevy`** : copie locale de Bevy 0.20.1 épinglée (`[patch.crates-io]`), avec une branche de correctifs portés ; une recompilation (≈ 1 h) par lot, donc on regroupe.
- [ ] (IA) **Lot 1, petits correctifs sûrs** (peu de gain mesurable attendu ; #26588 est une fuite de poignées de tampon, vérifiée présente dans la 0.20.1, `cluster/gpu.rs` ; à grouper avec la première vraie modification) : #26588 (fuite GPU par image), #19064 (panique de matériaux en `PostUpdate`), #22568 (MSAA supportés par la carte), #24427 (anticrénelage spéculaire : verrière, composite), #24954 (décalcomanies sur pentes raides), #16789 (far culling en perspective).
- [x] (IA) **Lot 2, coût CPU de rendu : ABANDONNÉ (mesuré le 30/11, `docs/recherche/20-mesure-gpu-lot2-bevy.md`)** : l'encodage CPU du rendu ne pèse que ≈ 0,25 ms sur 7 ms, l'image est limitée par le GPU ; la cible d'optimisation n'est pas le CPU, ni le détail fin du sol (série A/B corrigée : aucun effet mesurable) ; plancher 120 i/s tenu (≥ 178 i/s à 720p). Détail d'origine : #26418 + #26095 (cache des groupes de liaison GPU : notre plancher de ~1,5 ms à 720p) ; #25874 (propagation des transformations), #19063 ou #19096 (colonnes ECS) si la mesure le justifie.
- [ ] (IA) **Lot 3, ombres dynamiques du profil « ultra »** : #11647 (regroupement des ombres), #10188 (biais par plan récepteur), #22316 partie 1 (exclusion de passes), #22272 PCSS (vérifier la licence du code tiers).
- [ ] (IA) **Lot 4, mémoire et streaming** : #26030 (attributs quantifiés, mémoire de sommets ÷ 2,4), #22557 (priorités de transfert GPU, streaming sans à-coups).
- [ ] (IA) **Lot 5, plusieurs projecteurs et suréchantillonnage** : #21448 (`SubCameraView`, vues hors axe : vérifier d'abord ce que la 0.20.1 fait déjà), #24280 + #25226 (texture principale configurable : suréchantillonnage et résolution dynamique), #26239 (occlusion GPU avec résolution dynamique).
- [ ] (IA) **À adopter à la sortie de la 0.21 plutôt que porter** : #25978 (instanciation GPU `GpuBatchedMesh3d` : arbres et bâtiments), #26175 (matériau OpenPBR : verre, composite, vernis), #26208 (tables d'atmosphère du cycle jour-nuit).
- [ ] (IA) **DLSS** : derrière une fonction Cargo `dlss` (kit NVIDIA, carte RTX, Vulkan) ; jamais essayé sur l'Iris Xe ; à compiler avec `force_disable_dlss` pour vérifier au moins la compilation.
- [ ] (IA) **Règle** : chaque lot est mesuré avant/après (`--bench --profil`, machine reposée : lire la fréquence CPU) sur les deux types de machine, et fusionné seulement s'il est meilleur ; relire la liste des PR ouvertes **à chaque nouvelle version de Bevy** (0.21, 0.22…).
- [ ] (IA) **Aussi à faire dans nos modules** (pas des PR) : menu principal et réglages graphiques (fait : `menu.rs`, README), anticrénelage (SMAA/TAA) et netteté, suivi de tête (OpenTrack : fait, `head_track.rs`, essayé avec un émetteur simulé, pas avec un vrai capteur ; TrackIR natif, VR : à faire), sortie de données (NMEA UDP vers XCSoar et trace IGC : fait, `data_out.rs`, essai réel avec récepteur UDP, pas avec XCSoar ; sortie série pour instruments physiques à faire), vues multi-projecteurs configurables, vue cockpit (tête réglable, corps du pilote, fil de laine, verrière rayée), vue « décor seul », touche O (ascendances, fait).

## 5 ter. MENU PRO (voulu par Mathis le 30/11 : « digne d'une simulation pro à 5 M€, concurrent de Flight Simulator 24 »)
**Consigne du 06/12 : interface de A à Z, à la Flight Simulator, dans UNE SEULE fenêtre (lancement direct, écran de chargement soigné, animations de début, bouton « Prêt à voler »).**
- [x] (IA) **Fenêtre unique** (PR #152) : états `Menu`, `Loading`, `Flight` dans un seul processus ; chargement avec progression réelle (fil à part, puis premier anneau de terrain) ; menu de pause (Échap) avec retour au menu sans relancer ; police Barlow (OFL) avec accents ; essai de 5 allers-retours sans fuite d'entités.
- [x] (IA) **Refonte du menu** (PR #153) : accents (Barlow), parcours zone, vol, météo (valeurs ERA5 réelles), briefing, « PRÊT À VOLER », ouverture animée, modes remorqué, formation, vol libre, moto-planeur, manette (D-pad, A, B).
- [x] (IA) Volume général (menu et pause, `config/audio.txt`) et liste des commandes (PR #155).
- [x] (IA) Bilan de vol et « Rejouer » (PR #160) ; **reste** : carte du vol, trace IGC dans le bilan, records, comparaison avec un vol précédent.
- [x] (IA) Nuages volumétriques par défaut dès la qualité moyen (PR #161) ; **reste** : traverser la couche (dedans), cirrus et stratus, nuages d'orage, coût à 1080p.
- [x] (IA) Manette complète (palonnier, largage, volets, gaz, train, vidange, caméra : PR #170, non essayée avec du matériel) ; vrille : test actif dans l'enveloppe ramenée à 21 m (74 à 154 m), cible stricte de 79 m ignorée car non justifiée.
- [x] (IA) Chantier 5, première étape : cartes de couleur du catalogue compressées en BC1 (PR #172) ; **reste** : BC5/BC7 des normales, KTX2, textures virtuelles, biomes.
- [ ] (IA) **Reste du goal (état honnête du 06/12)** : chantier 4 : instanciation, clipmaps et fondu de LOD non faits ; préchargement des tuiles de relief non fait et à-coup du premier survol non mesuré (le relief est lu par les fils de fabrication du terrain avant le survol ; **mesuré le 06/12** (release, 720p, `--attendre-terrain`, cache disque tiède) : départ à Corbas 7,52 ms (max 9,2 ms), départ au Pilat à 1 200 m 6,62 ms (**max 12,1 ms**), sans relief fin 7,69 ms : **aucun à-coup au-delà de 12 ms** ; **non mesuré à froid** (impossible de vider le cache disque sans droits) ; chantier 5 : textures virtuelles, BC7/KTX2, chargement par biome et 30 matériaux du catalogue inutilisés non commencés (le matériau commun du sol est la première étape) ; chantier 8 : remorqueur 6 ddl avec volets bloqué par les données (doc 22) ; chantier 10 : eau et façades non touchées aujourd'hui.
- [ ] (IA) **Commandes** : réaffectation des touches et des axes, joystick et palonnier (axes de manette : seuls le stick gauche et la gâchette droite sont lus), gaz et volets à la manette, volumes séparés (variomètre, vent, câble), résolution ; vérifier à la main le clic des puces d'étapes et la manette (écran verrouillé : seulement testé en logique).
- [x] (IA) **HUD v2** (PR #154) : quatre grands instruments, bandeau d'alerte, fiche d'informations, ligne d'état, Barlow avec accents. **Reste** : échelle 4K, réglage de taille et de position, cadrans à aiguilles optionnels.
- [ ] (IA) Choix du planeur (dépend de plusieurs planeurs jouables), fiches de site (altitude, piste : sources SIA/BD TOPO), météo du jour réelle en ligne (ERA5 récent, METAR).
- [x] (IA) Chargement : décor « cover » sans bandes noires (fait, PR #157).
- [ ] (IA) Chargement : temps du terrain en release à mesurer, préchargement pendant le menu.
- [x] (IA) **Forêts** : modèles d'arbres (7 espèces, 3 LOD) dans les cellules de forêt (PR #158) ; **reste** : palier très proche avec le modèle de 1 300 triangles, imposteurs lointains, balancement dans le vent, saisons, conifères en forêts de montagne (Pilat), vérifier les proportions contre de vrais arbres.
- [x] (IA) Hauteur des arbres par la canopée mesurée (MNH LiDAR HD, PR #165) ; **reste** : essence par la BD Forêt V2 croisée avec la BD TOPO, sol par l'OCS GE à la place de l'heuristique de couleur (`docs/recherche/26`), coût mesuré de la canopée, compresser les tuiles MNH.
- [x] (IA) **Photos des morceaux lointains en tableaux de textures** (PR #173) : −1,8 ms ; reste : les photos de 2 048 px des morceaux proches (4 matériaux) ; release mesuré (−1,3 ms à 720p, ≈ 0 à 1080p) ; **élucider les à-coups de 250 ms vus une fois à 1080p** (voir README).
- [ ] (IA) *(fait, voir ci-dessus)* **Perf : le nombre de matériaux fixe le plancher** (essai jeté du 06/12 : les morceaux voisins regroupés sur un matériau commun, textures fausses, simple mesure) : 228 matériaux **8,82 ms** ; regroupés par 2 (≈ 115) **7,40** ; par 4 (≈ 30) **7,02** ; par 8 ou tous (≈ 6) **6,99 à 7,01 ms** (dev, 720p, `--attendre-terrain`). Gain possible **≈ 1,8 ms (20 %)** avec un matériau par niveau : tableau de textures par niveau (coût : réupload complet du tableau à chaque morceau fini ou recuit, ≈ 5 à 11 Mo copiés) ou matériau « bindless » (ExtendedMaterial : l'extension doit être bindless aussi ; shader à réécrire). Non fait.
- [ ] (IA) **Perf (chantier 4)** : **essais du 06/12 (dev, scène de Lyon, 720p)** : l'anisotropie des photos (1, 8 ou 16) ne change rien (8,68 / 8,78 / 8,80 ms) ; donner la **même texture** à tous les matériaux ne change rien non plus (8,62 contre 8,67 ms) : le coût est **par matériau** (228 groupes de liaison et lots), pas par texture ni par filtrage ; seul un matériau commun (bindless : tableau de textures, ou moins de morceaux) le supprimerait. Un matériau par morceau photographié (228) reste le gros coût de rendu (avec photos 14 ms contre 4,6 ms sans) : un matériau commun avec tableau de textures (ou atlas virtuel, chantier 5) ; refaire le tableau des performances en release après correctif ; garder `--attendre-terrain` pour tous les bancs.
- [ ] (IA) Le HUD en vol utilise encore la police sans accents (`hud.rs`) : le passer à Barlow.
Cible : à gauche des boutons animés, à droite des scènes cinématiques, « Jouer » ouvre une carte de France cliquable avec les aérodromes.
- [x] (IA) Menu v2 (fait, PR menu pro) : colonne de boutons à gauche (entrée en cascade, survol animé, barre d'accent), logo, version, touches affichées.
- [x] (IA) Scènes cinématiques (fait : 5 captures réelles, fondu et travelling) à droite : captures réelles du simulateur (Lyon, remorquage, cockpit, thermique) en fondu enchaîné avec lent travelling (Ken Burns), légende de chaque scène. Vidéo mp4 : Bevy ne la lit pas en natif ; piste = séquence d'images ou décodeur externe, à étudier après la v2.
- [x] (IA) Carte de France (fait : contour Etalab, 20 sites, seul Corbas jouable) : contour (source libre, simplifié), aérodromes de vol à voile cliquables, fiche du site (nom, altitude, piste, vols possibles) ; seul Corbas est jouable tant que les données manquent (les autres : grisés, honnêtement « données absentes »).
- [x] (IA) Après « Jouer » (fait sauf le choix du planeur : un seul modèle provisoire) : choix du planeur, du remorqueur, de la météo (mois, heure, type de journée), difficulté, puis « Décoller ».
- [ ] (IA) Réglages : plein écran (fait : `window_cfg.rs`, F11, menu), résolution, sons, commandes ; vérifier à la manette. **Reste : résolution, sons, manette.**
- [ ] (IA) Choix du planeur dans la préparation du vol (dépend de plusieurs planeurs jouables) ; fiche de site avec altitude et piste (données à sourcer : BD TOPO / SIA).
- [ ] (IA) Vidéo mp4 réelle dans le menu : décodeur externe à étudier ; en attendant, images en travelling.
- [ ] (IA) Honnêteté : les aérodromes autres que Corbas ne sont pas simulés ; écrire « données absentes » dans l'interface, pas « bientôt ».

- [x] (IA) Toits à deux pans pour les maisons rectangulaires (fait : `extrude_roofed_at`, hypothèse de forme NON VÉRIFIÉE) ; Toits en croupe et pyramides (fait, 35 % NON VÉRIFIÉ) ; **reste** : toits en L, lucarnes, forme réelle si une source la donne. Façades à fenêtres (fait : UV + texture générée, `--sans-facades`) ; **reste** : portes, balcons (**faits** pour les immeubles rectangulaires à toit plat, maillage vérifié hors moteur, pas encore constatés en vol), volets, textures de façade réelles (pack PBR) par type de bâtiment.

- [x] (IA) Tension du câble ressentie (fait : `tow_feel.rs`, vibration + sursauts de la caméra, amplitudes NON VÉRIFIÉES) ; **bloqué par des données** : remorqueur 6 ddl avec volets (polaires et coefficients sourcés par type de remorqueur) ; Son du câble (fait : `cable.rs`, réglages NON VÉRIFIÉS, jamais écouté) ; **reste** : retour d'effort sur le manche (demande du matériel), jugement d'un pilote sur le son.

- [x] (IA) Nuages volumétriques : coût mesuré en alternance ≈ −10 % d'images/s (166 contre 185 i/s), plus de « +40 % » (`docs/recherche/20-…`) ; **reste** : définition plus fine, jugement visuel des artefacts de régénération.

- [x] (IA) Eau en surface (fait : `eau.rs` + `eau_view.rs`, `--sans-eau`, `--rayon-eau`, coût nul mesuré) ; Îles (fait : ponts, 370 plans d'eau mesurés dont 13 avec îles, tous construits) ; **reste** : reflet du ciel et vagues (**faits** par shader, `eau_surface.rs`, valeurs NON VÉRIFIÉES, mouvement non constaté), berges (**faites** pour les rivières : `river_bank_mesh`, 2 m, maillage vérifié hors moteur, non constatées en vol ; plans d'eau : `pond_bank_mesh` fait mais **désactivé par défaut** (`--berges-etangs`, le bandeau uni recouvre la rive de la photo), courants.

- [x] (IA) LOD des bâtiments : **non justifié par la mesure** (supprimer tous les bâtiments ne gagne que ≈ 3 %, `docs/recherche/20-…`) ; à revoir si le volume de bâti augmente ou sur GPU faible.

## 5 quater. ZONES DE FRANCE ET QUALITÉ MASSIVE (voulu par Mathis le 01/12 : « un simu digne de la meilleure qualité »)
Après téléchargement du jeu, le client choisit : **cuire** (télécharger et préparer en local) n'importe quelle zone de France à un niveau de qualité, ou **streamer** (plusieurs niveaux de qualité aussi). Des textures boostent la qualité.
- [ ] (IA) **Bâtiments 3D de qualité majeure avec LOD** (priorité, les maisons actuelles sont jugées laides) — **étape 1 faite** (palier détaillé à 600 m : débord, cheminée, porte ; coût nul mesuré ; `extrude_detailed_at`) ; **étape 2 faite** (lucarnes sur le pan sud, volets dans la texture) ; **reste** : balcons, tuiles texturées, façades réelles (packs PBR), fondu entre paliers, palier lointain simplifié, immeubles détaillés, arbres mieux modélisés : paliers de détail (proche : encadrements, porte, cheminée, débord de toit, lucarnes, balcons, tuiles texturées ; moyen : forme actuelle ; loin : volumes simples) avec fondu et hystérésis ; mesurer le coût avant et après. Mon constat « LOD non justifié » (`docs/recherche/20-…`) ne vaut que pour le bâti simple actuel.
- [ ] (IA) **Gestionnaire de zones** : catalogue des zones et des paliers (relief, photos, BD TOPO, LiDAR HD), cuisson locale, streaming avec cache disque. **ADR 0007 écrit (PROPOSÉ, `docs/decisions/0007-…`) : à valider par Mathis avant le code** ; premier travail : mesurer les tailles réelles par palier et recoder le bâti (GeoJSON brut ≈ 40 fois plus lourd que le relief codé).
- [ ] (IA) **Paliers de qualité du sol** : photos plus fines, packs de textures PBR par type de sol (voir `flight-glider-qualite-decisions`).
- [x] (IA) Outil de capture : `--capture-delai s` fait (le délai court depuis la première fois que le terrain est prêt ; vérifié : le planeur vole pendant l'attente). **Constat** : même avec 45 à 75 s d'attente, **aucun nuage n'apparaît** dans les captures avec `--mois 7 --heure 14` (sphères comme volumétriques) : la cause reste à trouver (hypothèse : base des cumulus à 1 463 m d'après le journal, hors champ ; ou nuages absents en mode capture) ; le chantier 6 (définition des nuages) reste donc non vérifiable visuellement.

- [ ] (IA) **Détail massif au sol et à faible altitude** — **étape 1 faite : herbe proche** (brins 3D en tâche de fond, `herbe_view.rs`, coût non mesurable) ; **vent fait** (shader de sommets, 5 cm, mouvement non constaté sur image) ; **reste** : fondu et niveaux de densité par palier, herbe selon la classe réelle du sol (BD TOPO) et pas seulement la couleur, textures PBR par sol, micro-relief (**étape 1 faite** : ombrage de relief à la lumière rasante, `--relief` ; reste textures PBR mesurées par type de sol et vraie normale), cailloux, haies, arbres mieux modélisés (**étape 1 faite** : palier détaillé à 300 m, tronc et couronnes arrondies ; reste feuilles, branches, espèces, fondu), ombres de contact ; palier des bâtiments corrigé (distance au bord) : (demande de Mathis le 01/12, niveau Flight Simulator 24, streamé ou non) : **herbe instanciée ou calculée en shader ultra légère**, textures PBR par type de sol (herbe, terre, gravier, asphalte, cultures), sillons et mottes, micro-relief (normales), cailloux, arbres et haies mieux modélisés près du sol, ombres de contact ; **paliers « ultra » qui dépasseront les limites de ce portable** : on les construit quand même, le préréglage graphique et les paliers de zone choisissent ce que chaque machine supporte ; mesurer chaque ajout sur le portable (plancher 120 i/s en 720p au palier « moyen ») et noter le coût des paliers supérieurs.

**Perf, mesure du 01/12** : CPU de rendu 0,16 ms par image (instancing/clipmaps non justifiés) ; bâtiments ≈ 1,3 ms GPU sur 4,9 (rayon = réglage de palier de qualité, ADR 0007) ; reste de la passe (≈ 3,4 ms : terrain, ciel) à décomposer sur une machine non bridée ; textures virtuelles et fondu entre paliers sans écart mesuré à combler.

- [x] (IA) Découverte des parties LAN (`--parties`, `--rejoindre auto`, port 4778) : faite, essayée sur la carte réseau de cette machine ; **reste, dépend d'un second PC** : essai à deux machines, pare-feu, réglage du tampon de 100 ms.

- [ ] (IA ou M) **Vérification en vol au clavier du virage du remorqueur** : tentée le 01/12 par injection de touches, bloquée par l'écran verrouillé de la machine ; session déverrouillée requise (voir README).

- [ ] (IA) Maillage de terrain plus fin : `--maille n` fait et mesuré (+0,7 ms GPU à 128) ; **reste** : le juger visuellement en relief réel (Pilat), le limiter aux abords des pistes, choisir le défaut par palier de qualité (ADR 0007).

- [ ] (IA) **Vrille : ramener la perte par tour (122 m après calage du CD90 à 1,6, 133 m avant) à ≤ 79 m** (la rotation, 96 °/s, est maintenant dans la plage des manuels) (références publiées dans `docs/recherche/14-vrille.md` § 8 ter) ; demande de la physique post-décrochage (polaires), pas un réglage.

- [x] (IA) **Tuiles des toits** : fait et constaté sur capture rapprochée (`toits_tuiles.rs`, `--sans-tuiles`, `--cam-fixe`) ; **reste** : faîtières et rives, textures PBR réelles, valeurs mesurées.

- [ ] (IA) **Nuages** : cumulus observés et sans saut visible sur 12–90 s (`--cam-fixe 0 0 5 45 28 --nuages-vol`, heure par défaut) ; **reste** : naissance/mort : **mécanisme testé** (`fade_step`, pas d'image possible : parc à 22 km), vol à travers le champ non filmé ; affiner la définition (**bourgeons faits** : six boules, −18 % d'images ; reste bourgeons secondaires (**essayés et écartés** : comparés sur le même nuage, le contour devient déchiqueté et non plus bourgeonnant), volutes ; diffusion multiple **faite** (3 octaves, défaut d'extrapolation de l'éclairage corrigé) ; phase vers l'avant **faite** (effet discret : +2,5 %, pas de liseré net sur le nuage jugé) ; reste une vraie diffusion multiple, juger la phase sur un gros cumulus proche du soleil).

- [x] (IA) **Textures libres de matière** : enduit et ardoise CC0 d'ambientCG branchés sur les bâtiments (couleur seulement, luminosité normalisée, 2 fichiers au registre) ; normales et rugosité **faites** (relief éclairé constaté, sens bosse/creux non contrôlé) ; **reste** : tailles réelles des répétitions (NON VÉRIFIÉES), occlusion et déplacement, brique, d'autres matières par type de bâtiment ; **sol : textures libres de couleur faites** (herbe, terre, asphalte, CC0, luminosité), normales du sol **faites** (ombrage de relief par le soleil réel ; rugosité inutile sur sol cuit) ; **reste** : sens bosse/creux à contrôler, classe de sol par la BD TOPO, vraie terre agricole, tailles réelles.

- [ ] (IA) **Textures 2K/4K : la contrainte devient la mémoire GPU, pas le disque** (consigne de Mathis du 01/12 : 50 Go installés et streaming OK). Mesuré par calcul : une carte RGBA8 avec mipmaps pèse **5,6 Mo en 1K, 22,4 Mo en 2K, 89,5 Mo en 4K** ; compressée en BC7 : 1,4 / 5,6 / 22,4 Mo (BC1 : deux fois moins). Un matériau couleur + normale + rugosité en 2K non compressé = ≈ 67 Mo ; **24 matériaux = ≈ 1,6 Go** de RAM partagée sur l'iGPU de la machine de test. À faire : (1) compression BC7/BC5 hors ligne (KTX2) dans le script d'installation, (2) chargement **par biome et par zone** (ne garder en mémoire que les matériaux visibles), (3) catalogue 2K téléchargé à l'installation (**fait** : 32 matériaux, `tools/telecharger-textures.ps1` ; 2 branchés sur les bâtiments, +128 Mo mesurés, 30 matériaux inutilisés : variété par bâtiment, brique, chaume, tôle, sols agricoles à brancher), (4) mesurer l'effet sur la bande passante de l'iGPU. Lien avec le chantier 5 (textures virtuelles) : c'est la même question, charger seulement les pages vues.

## 6. Plus tard
Cockpit réel (après M3), retour d'efforts avec arrêt d'urgence matériel, treuil, onde, nuages volumétriques, multijoueur, VR, moitié de la France.

## Fait
- [x] Recherches 01–10, plan ultime, ADR 0005 (proposition)
- [x] (IA) Socle Rust du 21/11 : `fg-base` (Lambert-93, atmosphère OACI), `fg-zone` (terrain d'essai, tuile versionnée CRC-32, mosaïque), `fg-atmo` (thermiques sans état, pente, cumulus), `fg-vol` (point-masse provisoire, câble de remorquage), `fg-sim` (pas fixe, difficulté par axes, rejeu), `fg-avionique` (MacCready, plané final), `fg-es` (IGC, NMEA) — tests verts hors Bevy
- [x] (IA) `fg-rendu` (client Bevy) compilé et vérifié à l'écran le 21/11 sur le portable (Iris Xe) ; mesures dans `docs/mesures/banc-0-portable.md` : 184 i/s en 720p, 123 i/s en 1080p, scène minimale
- [x] (IA) Catalogue de remorqueurs sourcé (Commodore 150/180, DR400, Pawnee…) et modèle 6 ddl M0 (stabilité, décrochage, contacts sol, rupture) : tests verts, paramètres estimés NON VÉRIFIÉ\n- [ ] (IA) Brancher le modèle 6 ddl dans le simulateur à la place du point-masse, avec accidents visibles et aides (niveau Découverte)\n- [ ] (IA) Turbulence de Dryden, systèmes à actionneurs (mât moteur à vérins), remorqueur à IA\n- [ ] (IA) Brancher le câble de remorquage sur deux corps (remorqueur à IA + planeur) dès que le cœur 6 ddl existe
- [ ] (M) Modèle de CI : `docs/ci/ci.yml.modele` à copier dans `.github/workflows/` (le jeton de l'agent n'a pas la portée `workflow`)
- [x] (IA) Turbulence de von Kármán (déterministe, sans état, divergence nulle, loi de Kolmogorov vérifiée), intensité de Lenschow (NON VÉRIFIÉ, de mémoire), gradients sur les ailes et la queue : le planeur roule en bord de thermique (roulis efficace 2,7 °/s en conditions normales)
- [x] (IA) Ciel dégradé et cumulus issus des thermiques (PR #4), mesures dans docs/mesures
- [x] (IA) Remorquage dans la boucle de jeu : remorqueur à IA (Commodore 150/180, DR400/180R, Pawnee 235), câble branché sur les deux crochets, rupture du faible maillon, largage (touche L), câble qui pend après le largage, affichage et HUD ; montée en remorquage probablement surestimée (voir recherche 11 §5)
- [x] (IA) Groupe motopropulseur rétractable de l'ASH 31 Mi (Austro IAE 50R-AA, mât à vérin électrique) : sortie du mât, démarrage, poussée, consommation, échauffement, rétraction en deux temps, pannes (vérin coincé au-dessus de V_PO, surchauffe, grippage, panne sèche) ; chiffres sourcés (recherche 04 §7), constantes inconnues marquées NON VÉRIFIÉ ; touches M, I, U/J, option --moto
- [x] (IA) Remorqueurs ajoutés au catalogue jouable avec sources (Super Cub 150, Wilga 35A, Husky 180, Do 27A) ; accidents : rupture structurale par surcharge (limites du certificat +5,3/-2,65 g, V_NE 270 km/h) et par flottement, panne moteur du remorqueur, câble mou, collision remorqueur-planeur, autorotation à partir d'un décrochage (vrille approchée, décrochage différentiel des ailes prévu en M1)
- [x] (IA) Décollage au sol remorqué : phase de roulage du remorqueur (poussée statique estimée 11 N/ch, limite de puissance), planeur posé sur roue + roulette de queue avec frein de roue sur la manette d'aérofreins, câble tendu au départ, pilote de test au sol ; géométrie du train à relever (assiette de roulage 7°)
- [x] (IA) **Relief RGE ALTI 5 m sur tout le corridor Lyon–Pilat** : fait (2 912 tuiles, 740 Mo, `LazyMosaic` à la demande, cache de 512 tuiles, fondu de 600 m, `--sans-relief-fin`) ; **reste** : préchargement par direction de vol et mesure de l'à-coup au premier survol, compression en `.fgt`, mesure du gain en vol (altitudes de collision, ascendances de pente), mailles de terrain plus fines (`--maille`) pour l'afficher. Notes initiales (le relief de base est de la BD ALTI 25 m, corrigé le 01/12) : tester `tools/telecharger-mnt.ps1 -Couche ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES -Maille 5 -Dossier data\mnt-5m` (0,36 s par tuile de 1,28 km mesuré) ; condition : chargement des tuiles **à la demande** (aujourd'hui toutes en mémoire, ≈ 870 Mo en f32 pour le corridor) ; repli possible : mosaïque 5 m autour de l'aérodrome posée sur la 25 m.
- [ ] (IA) Remorqueur : **masse maximale en remorquage** du Commodore (760/780 kg, EASA.A.379 note 5, recoupé) absente du catalogue ; Super Cub : masse à vide 453 kg (manuel Piper, d'après l'agent, à recouper) contre 422 kg dans `catalog()` ; Do 27A à sortir du catalogue jouable ou à sourcer ; essais en vol à faire pour les coefficients de moment (`docs/recherche/22` §bloquants).
- [ ] (IA) Vrille : revoir la cible de perte par tour (79 m non justifiée à 21 m, `docs/recherche/23`) ; récupérer à la main les manuels JS1 et DG-1000S (403).
- [x] (IA) Relief réel Lyon-Pilat : script tools/telecharger-mnt.ps1 (**BD ALTI 25 m**, pas du RGE ALTI : corrigé le 01/12 ; Géoplateforme IGN, 132 tuiles de 25 m), fg-zone::real::load_mosaic, options --lyon et --pos, rejeu schéma 8 ; reste : imagerie BD ORTHO, bâti et forêts BD TOPO, maille fine autour des aérodromes, position exacte de Corbas (AIP), climat ERA5
- [x] (IA) Climat ERA5 de Lyon : tools/telecharger-climat.ps1 (30 ans), fg-atmo::climate (table mois x classe x heure), options --mois --heure --journee --climat ; reste : caler w* et les classes sur des traces IGC et des retours du club, flux de chaleur sensible réel (CDS), brises de vallée
