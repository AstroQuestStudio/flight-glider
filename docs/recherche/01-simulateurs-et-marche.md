# Marché des simulateurs de vol à voile et écosystème (2026)

*Synthèse réalisée le 18/11/2026 en appui à [00-BRIEF-PROJET.md](file:///C:/Users/trufa/Documents/flight-glider/docs/00-BRIEF-PROJET.md). Chaque affirmation distingue **[Fait]** (sourcé avec date), **[Estimation]** ou **[Hypothèse]**.*

---

## 1. Condor 2 et Condor 3 (la référence actuelle)

### Cycle de vie, versions et modèle économique
- **Condor 2** : lancé en février 2018 et exploité 6,5 ans (ex. v2.1.8 en compétition en 2022-2023) ; arrêté commercialement au profit de Condor 3, sauf clés résiduelles sur demande (**[Fait]**, [FAI Virtual Gliding, 29/10/2024](https://www.virtualgliding.fai.org/news/condor-3-a-new-horizon-for-virtual-gliding-enthusiasts) ; [Cumulus Soaring, consulté 18/11/2026](https://www.cumulus-soaring.com/store/Condor3)).
- **Condor 3** : sorti le **29/10/2024** ([FAI Virtual Gliding](https://www.virtualgliding.fai.org/news/condor-3-a-new-horizon-for-virtual-gliding-enthusiasts)) ; patch **3.1.0** daté du **26/01/2026** (correctifs multijoueur, sync MacCready biplace, rues de nuages, UV/CG) (**[Fait]**, [condorworld.eu](https://www.condorworld.eu/), janv. 2026).
- **Prix et licences** : achat unique Windows, sans abonnement, sans bundle « Pro » tout-en-un (contrairement à Condor 2) et sans upgrade gratuit général depuis Condor 2 (fenêtre close le 31/01/2025) (**[Fait]**, [Cumulus Soaring](https://www.cumulus-soaring.com/store/condor3-std-XC-upgrade)).
  - *Condor 3 Standard* : **69,99 €** / **85 $ USD** — inclut 8 planeurs et la scène *Slovenia 3* (**[Fait]**, [Thermiker, 13/11/2026](https://www.thermiker.com/thermiker-vs-condor/) ; [Cumulus Soaring](https://www.cumulus-soaring.com/store/Condor3)).
  - *Condor 3 XC* : **99,99 €** / **120 $ USD** (upgrade Std→XC : **40 $ USD**) — ajoute *LXNAV HAWK Vario*, *LX9070*, *Live Wind*, *cibles FLARM* et *vide-moucherons* (**[Fait]**, [Cumulus Soaring](https://www.cumulus-soaring.com/store/condor3-std-XC-upgrade)).
  - *Planeurs additionnels* : **42 modèles** vendus à l'unité (**12,99 € à 19,99 €** ou **16 à 24 $ USD**, -10 % dès 10 planeurs) ; licences Condor 2 réutilisables dans Condor 3, mais pas celles de Condor 1 (**[Fait]**, [Thermiker, 13/11/2026](https://www.thermiker.com/thermiker-vs-condor/) ; [Cumulus Soaring](https://www.cumulus-soaring.com/store/Condor3)).

### Fonctionnalités, formats et communauté
- **Fonctionnalités Condor 3** : scène *Slovenia 3* (> 80 000 km², 40 aérodromes, pistes en pente, herbe 3D, bâtiments OSM, pylônes/câbles) ; zones météo mobiles (3 décrites au lancement sur Cumulus Soaring ; jusqu'à 8 citées par Thermiker en nov. 2026), convergence, rues de nuages, Cb avec pluie/orage ; biplace en réseau avec audio cockpit ; AAT, FES/autonomes, moucherons ; serveurs jusqu'à 64 pilotes (**[Fait]**, [Cumulus Soaring](https://www.cumulus-soaring.com/store/Condor3) ; [Thermiker, 13/11/2026](https://www.thermiker.com/thermiker-vs-condor/)).
- **Exigences techniques** : Windows 7–11 uniquement, GPU dédié 2–3 Go VRAM min, ~60 Go libres à l'installation (35 Go installés), VR native Meta Rift/Quest (autres casques via Revive) (**[Fait]**, [Thermiker, 13/11/2026](https://www.thermiker.com/thermiker-vs-condor/)).
- **Formats** : terrains compilés `.trn` → `.tr3` via *Landscape Toolkit*, textures `.dds`/`.bmp`, points de virage `.cup`, espaces aériens `.air`, tâches `.fpl`, traces `.igc`, cockpits `.gau`/`.c3d` (modèle de vol fermé sans SDK tiers) (**[Fait]**, [Condor Scenery Tutorial r10, fév. 2021](https://www.soaringtools.org/wp-content/uploads/2021/02/Condor-Scenery-Tutorial-r10.pdf) ; [Cumulus Soaring](https://www.cumulus-soaring.com/store/Condor3)).
- **Communauté** : [Condor Club](https://www.condor.club/) (hub central de scènes, *Condor Updater*, tâches, classements), [FAI Virtual Gliding / VSGP](https://www.virtualgliding.fai.org/), serveurs Discord et forums actifs (ex. [Condor Café](http://condor-velivole.eu/mybb/) en français, `r/Gliding`).

### Limites et frustrations récurrentes des pilotes
1. **Rendu daté** : visuels loin des standards modernes (MSFS) malgré l'ajout de l'AO cockpit et de l'herbe 3D (**[Fait]**, [r/Gliding, 2025](https://www.reddit.com/r/Gliding/comments/1kph30g/state_of_gliding_in_flight_simulators_condor_3/)).
2. **VR et ergonomie** : support natif limité à Meta/Oculus (bidouilles OpenXR/Revive), menus 2D hors cockpit, configuration multi-écrans complexe (**[Fait]**, [Thermiker, 13/11/2026](https://www.thermiker.com/thermiker-vs-condor/)).
3. **Verrouillage OS et distribution** : Windows uniquement (pas de Mac/Linux natif, pas sur Steam) (**[Fait]**, [Thermiker, 13/11/2026](https://www.thermiker.com/thermiker-vs-condor/)).
4. **Physique C3 discutée** : certains pilotes de pente jugent la turbulence plus nerveuse et la portance de crête plus étroite/abrupte qu'en C2 (**[Fait]**, [r/Gliding, 2025-2026](https://www.reddit.com/r/Gliding/comments/1q6gssl/condor_3_vs_condor_2_physics/)).
5. **Monétisation et fragmentation** : instruments compétitifs (HAWK, vide-moucherons) réservés à l'édition XC ; 42 planeurs à l'unité ; incompatibilité réseau C2/C3 ; conversion manuelle d'anciennes scènes (**[Fait]**, [Cumulus Soaring](https://www.cumulus-soaring.com/store/Condor3)).
6. **Outillage fermé** : pipeline de scènes lourd (projections UTM, outils séparés), aucun SDK ouvert pour créer/tester des modèles de vol (**[Fait]**, [Condor Scenery Tutorial](https://www.soaringtools.org/wp-content/uploads/2021/02/Condor-Scenery-Tutorial-r10.pdf)).

---

## 2. Autres simulateurs et projets pertinents

| Plateforme / Projet | Prix / Licence (date) | Forces vol à voile | Limites majeures |
| :--- | :--- | :--- | :--- |
| **MSFS 2024** ([Steam](https://store.steampowered.com/app/2537590/)) | ~69,99 $ USD / ~69,99 € | Monde entier photoréaliste, planeurs natifs + tiers ([Got Friends AS 33 Me](https://www.got-friends.com/products/as-33-me)), *Kinetic Assistant* | Thermiques jugés édulcorés/« gamey », ondes/rotors faibles, pas de compétition/scoring natif ([r/Gliding](https://www.reddit.com/r/Gliding/comments/1kph30g/state_of_gliding_in_flight_simulators_condor_3/)) |
| **X-Plane 12** ([Steam](https://store.steampowered.com/app/2014780/XPlane_12/)) | ~59,99 $ USD / ~64,99 € | Win/Mac/Linux, éléments de pale, gestion d'énergie et décrochages réalistes | Thermiques trop liés aux gros cumulus et surdimensionnés, pas de mode course/tâches intégré ([r/Gliding](https://www.reddit.com/r/Gliding/comments/1kph30g/state_of_gliding_in_flight_simulators_condor_3/)) |
| **Aerofly FS 4** ([Steam](https://store.steampowered.com/app/1995890/Aerofly_FS_4_Flight_Simulator/)) | ~59,99 $ (Deluxe ~79,98 $) | Chargement instantané, VR très fluide (ASK 21, Swift S-1) | Météo/thermiques/ondes rudimentaires, multijoueur quasi absent ([Steam](https://store.steampowered.com/app/1995890/Aerofly_FS_4_Flight_Simulator/)) |
| **Thermiker** ([site](https://www.thermiker.com/thermiker-vs-condor/)) | Gratuit à l'essai (web, 13/11/2026) | Multiplateforme navigateur/offline, multi 16 pilotes, modèle scoré 84,1/100 sur 344 vols réels ([Realism](https://www.thermiker.com/realism/)) | 5 planeurs, 16 régions, pas de VR, pas d'orages/zones météo multiples |
| **Silent Wings** ([site](https://www.silentwings.no/)) | Commercial figé (legacy) | Physique d'écoulement alaire et vrilles réputée ([ArduPilot](https://ardupilot.org/)) | Développement grand public arrêté depuis des années |
| **FlightGear** ([site](https://fr.flightgear.org/website/)) | Open source (GNU GPL) | JSBSim/YASim, thermiques, treuil/remorquage | Ergonomie et rendu datés, communauté vol à voile réduite |
| **XCSoar** ([v7.46.1](https://github.com/XCSoar/XCSoar), 30/10/2026) & **OpenSoar** ([GitHub](https://github.com/August2111/OpenSoar), oct. 2026) | Open source (GPL-2.0) | Calculateurs tactiques de référence ; drivers `Condor`, `Condor3UDP`, `Condor3Spectate` | Calculateurs de vol uniquement (nécessitent un simulateur externe) |
| **glidersim** ([GitHub](https://github.com/pfheatwole/glidersim), oct. 2026) & **glide-rs** ([GitHub](https://github.com/glide-rs)) | Open source (MIT / Rust crates) | `glidersim` (Python/Numba, ligne portante non linéaire) ; `glide-rs` (crates Rust : CUP/CUPX, OpenAir, FlarmNet, `aeroscore-rs`) | Bibliothèques/outils backend, pas de simulateur graphique complet |

---

## 3. Écosystème de compétition

- **Format IGC** : standard texte FAI ([spécification AL8, fév. 2023](https://xp-soaring.github.io/igc_file_format/igc_fr_specification_with_al8_2023-2-1_0.pdf)) ; enregistrements `A/H/B/C` + **`G-record`** (signature cryptographique garantissant l'intégrité des traces).
- **SeeYou (Naviter)** : référence d'analyse post-vol et de préparation de tâches (`.cup`/`.cupx`), connecté OGN/SoaringSpot ; abonnement **49 €/an** (UE) / **59 $/an** (US) (**[Fait]**, [Naviter](https://www.naviter.com/), 2025-2026).
- **OGN / FLARM** : réseau décentralisé de suivi temps réel ([glidernet.org](https://www.glidernet.org/)) + base d'appareils [ddb.glidernet.org](https://ddb.glidernet.org/) ; FLARM sert en vol réel d'anti-collision et d'enregistreur IGC certifié.
- **SoaringSpot & WeGlide** : [SoaringSpot](https://www.soaringspot.com/) gère gratuitement les compétitions (tâches, validation IGC, classements) ; [WeGlide](https://docs.weglide.org/livetracking/faq.html) centralise les classements en ligne et le suivi temps réel OGN.
- **Compétitions virtuelles** : [Condor Club](https://www.condor.club/) et [FAI Virtual Gliding](https://www.virtualgliding.fai.org/) organisent le *Virtual Sailplane Grand Prix* (départs en régate temps réel) et les ligues quotidiennes.

---

## 4. Écarts exploitables (liste priorisée)

1. **Atmosphère micro-météo crédible et transparente** : lier thermiques, dérive, ombres portées, convergence et ondes/rotors aux cartes de sol et d'ensoleillement sans ressenti « arcade » (MSFS) ni cumulus géants (XP12) (**[Fait/Écart]**, [r/Gliding](https://www.reddit.com/r/Gliding/comments/1kph30g/state_of_gliding_in_flight_simulators_condor_3/) ; **[Hypothèse]** de différenciation).
2. **Modèle aérodynamique ouvert et validé par traces réelles** : dépasser le monopole fermé de Condor et exploiter l'approche scientifique vérifiée de [Thermiker](https://www.thermiker.com/realism/) (tests automatisés polaires/vrilles + comparaison à des centaines de traces IGC réelles) (**[Fait/Écart]** + **[Hypothèse]**).
3. **VR native OpenXR fluide + UI 3D cockpit** : combiner la fluidité VR d'Aerofly FS 4 avec un standard OpenXR universel sans surcouche Meta/Revive ni menus 2D (**[Fait/Écart]**, [Thermiker, 13/11/2026](https://www.thermiker.com/thermiker-vs-condor/)).
4. **Pipeline de scènes automatisé sur données libres** : remplacer la chaîne manuelle UTM/.tr3 de Condor ([Condor Scenery Tutorial](https://www.soaringtools.org/wp-content/uploads/2021/02/Condor-Scenery-Tutorial-r10.pdf)) par un streaming procédural reproductible ([Copernicus DEM](https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM) + [OSM](https://www.openstreetmap.org/copyright)) (**[Fait/Écart]** + **[Hypothèse]**).
5. **Interopérabilité native écosystème & Rust** : intégrer d'emblée IGC, `.cup`/`.cupx`, OpenAir, NMEA/UDP pour [XCSoar](https://github.com/XCSoar/XCSoar)/[OpenSoar](https://github.com/August2111/OpenSoar) en réutilisant/étendant les crates [glide-rs](https://github.com/glide-rs) (**[Hypothèse]** technique).
6. **Multiplateforme et accès sans friction** : Linux/Windows natifs (et ouverture éventuelle Steam) face au verrouillage Windows de Condor (**[Hypothèse]** stratégique issue des écarts observés).
7. **Compétition intégrée sans paywall d'instruments** : éviter la scission Standard/XC de Condor 3 qui pénalise les pilotes sans HAWK/vide-moucherons en régate (**[Fait/Écart]**, [Cumulus Soaring](https://www.cumulus-soaring.com/store/Condor3)).

---

## 5. Aspects juridiques à connaître

- **Marques et planeurs réels** : les noms de constructeurs et modèles (Schempp-Hirth, Alexander Schleicher, DG) sont des marques déposées ; leur reproduction commerciale nécessite une licence ou un partenariat officiel (ex. [Got Friends AS 33 Me](https://www.got-friends.com/products/as-33-me)) (**[Fait]**). *Recommandation* : en phase privée/prototype, modéliser sous désignation générique/paramétrique issue de nos mesures réelles (**[Hypothèse]**).
- **Usage des traces IGC et RGPD** : une trace IGC contient coordonnées GPS horodatées, n° de série et souvent le nom du pilote (donnée personnelle RGPD ; droits d'opposition art. 21 et d'effacement art. 17) ; OGN et WeGlide appliquent des flags *no-track* ([WeGlide FAQ](https://docs.weglide.org/livetracking/faq.html)) (**[Fait]**). Ne jamais publier/distribuer de traces réelles nominatives sans accord ou anonymisation ; marquer clairement les traces simulées (record `A` dédié, pas de faux `G-record`).
- **Licences des données de terrain** :
  - **Copernicus DEM** (30 m / 90 m) : gratuit et utilisable commercialement sans copyleft, sous réserve d'attribution (« © European Union, Copernicus Programme ») (**[Fait]**, [Copernicus Dataspace](https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM)).
  - **OpenStreetMap (OSM)** : licence [ODbL](https://www.openstreetmap.org/copyright) — attribution obligatoire ; toute base de données dérivée redistribuée publiquement déclenche le *Share-Alike* (**[Fait]**).
  - **Google Earth/Maps et Bing Maps** : les [CGU Google](https://www.google.com/help/terms_maps/) interdisent scraping, mise en cache en masse et redistribution de tuiles/3D ; de même, l'extraction hors partenariat officiel des tuiles Bing/Azure est proscrite pour notre pipeline (**[Fait]**).

---

## 6. Ce que je n'ai pas pu établir

- **Chiffres de ventes, base installée active et revenus** de Condor 2 / Condor 3 (aucun chiffre officiel public trouvé).
- **Statistiques exactes de Condor Club** (nombre total de pilotes inscrits, traces ou scènes hébergées : accès direct limité à la page de connexion).
- **Existence de correctifs Condor 3 après le 26/01/2026 (3.1.0)** : l'accès direct à `condorsoaring.com` retourne HTTP 403 aux requêtes automatisées et certains certificats/hôtes tiers ont échoué côté client.
- **Écarts précis de nombre de zones météo** dans Condor 3 (3 zones mobiles dans le descriptif Cumulus Soaring vs « up to 8 weather zones » sur Thermiker en nov. 2026) et **liste exacte des 8 planeurs de base** inclus dans Condor 3 Standard sans accès aux pages internes de `condorsoaring.com`.
- **Coût et conditions types des licences constructeurs** (Schempp-Hirth, Schleicher, DG) pour un simulateur commercial : aucun barème public disponible.
