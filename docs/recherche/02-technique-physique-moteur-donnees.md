# Recherche technique : physique, atmosphère, données, moteur, réseau et VR

*Synthèse réalisée le 18/11/2026 pour `flight-glider` ([brief](file:///C:/Users/trufa/Documents/flight-glider/docs/00-BRIEF-PROJET.md)). Chaque donnée chiffrée est accompagnée de sa source et date de référence. Conventions : **[Fait]** = donnée sourcée ; **[Estimation]** = ordre de grandeur calculé ou fourchette marché ; **[Hypothèse]** = choix d'architecture proposé.*

---

## Synthèse exécutive et recommandation

**[Hypothèse]** L'architecture retenue sépare strictement un **cœur physique/météo en Rust pur** (déterministe, sans dépendance graphique, pas fixe 240–400 Hz, validé sur traces IGC) d'une couche **rendu/ECS sous Bevy `0.20.1`** dotée d'un **renderer de terrain quadtree/clipmap dédié sur `wgpu`**. Ce choix capitalise sur l'acquis Bevy/Rust/Cortex du porteur ([brief](file:///C:/Users/trufa/Documents/flight-glider/docs/00-BRIEF-PROJET.md)), respecte le plafond de **8 Go de VRAM** (RTX 3080 Laptop) et évite les licences propriétaires, tout en contournant l'absence de moteur de terrain natif dans Bevy.

---

## 1. Physique du planeur

### Méthodes de dynamique du vol et bibliothèques
* **[Fait]** **Point masse + polaire** (prototype actuel) : capture les performances moyennes en ligne droite mais échoue sur les transitoires (décrochage dissymétrique, vrille, lacet inverse, effet de sol, turbulence différentielle en envergure).
* **[Fait]** **6 DoF à tables de coefficients (JSBSim)** : [JSBSim v1.3.3 (16/10/2026)](https://github.com/JSBSim-Team/jsbsim/releases/tag/v1.3.3), écrit en C++ (licence LGPL-2.1), référence académique et simulateurs FAA ([JOSS, 2020](https://joss.theoj.org/)). Utilisable en Rust via FFI ([`jsbsim-ffi` 0.1.4, 12/04/2026](https://github.com/jonititan/jsbsim-ffi)), mais exige des tables complètes de dérivées de stabilité et reste rigide par défaut.
* **[Fait]** **Éléments de pale (Blade Element Theory — BET)** : découpe chaque surface portante en tronçons d'envergure évaluant le vent relatif local (translation, rotation, déflexion, rafales locales), comme dans [X-Plane](https://www.x-plane.com/) ou le solveur géométrique YASim ([FlightGear](https://www.flightgear.org/)). Idéal pour le vol en thermique étroit (aile intérieure vs extérieure).
* **[Fait]** **Flexibilité d'aile (aéroélasticité)** : les planeurs modernes composites à grand allongement subissent des flèches importantes en bout d'aile qui modifient le dièdre effectif, l'amortissement en roulis et la charge en rafale. **[Hypothèse]** Une poutre modale simplifiée (2–3 modes de flexion/torsion par demi-aile) couplée à des tronçons BET (8–16 segments par aile) suffit en temps réel, sans FEM/CFD couplé.

### Outils aéro et calage sur polaire / traces IGC
* **[Fait]** **Outils offline** : [XFOIL 6.99](https://web.mit.edu/drela/Public/web/xfoil/) (GPL, Fortran, profils 2D visqueux aux bas Reynolds), [AVL](https://web.mit.edu/drela/Public/web/avl/) (GPL, Vortex Lattice 3D) et [XFLR5/flow5](https://www.xflr5.tech/), alimentés par les [>1 650 profils `.dat` de la base UIUC (consultée 11/2026)](https://m-selig.ae.illinois.edu/ads/coord_database.html).
* **[Fait]** **Calage polaire & IGC** : modèle classique $V_s = a V^3 + b V + c/V$. Méthode de mesure en vol par paliers stabilisés de **30 à 60 s** ([OhMyGlider / essais en vol, consulté 11/2026](https://ohmyglider.com/)) en air calme et passages aller-retour pour annuler le vent vertical ([OSTIV](https://www.ostiv.org/) ; identification paramétrique [DLR sur Discus-2c](https://elib.dlr.de/)). Les traces [FAI IGC](https://en.wikipedia.org/wiki/IGC_file_format) fournissent les enregistrements `B` (horodatage, lat/lon, altitude barométrique et GNSS).
* **[Hypothèse] Recommandation** : **moteur BET + poutre flexible écrit en Rust pur** (0 FFI C++, pas fixe **240–400 Hz** déterministe), pré-rempli par XFOIL/AVL puis calé par optimisation sur polaire constructeur et traces IGC réelles.

---

## 2. Atmosphère et météo

* **[Fait]** **Thermiques temps réel** : le modèle analytique [Allen (NASA AIAA 2006-1510, 01/2006)](https://ntrs.nasa.gov/citations/20060047448) définit un profil de vitesse verticale de cœur, un anneau descendant périphérique et une inclinaison sous le vent. Pour le réalisme pilote (type Condor ou [CumulusX](https://www.hier-im-netz.de/)), il faut ajouter un **cycle de vie** (naissance, maturation, dissipation), un **déclenchement** par albédo/pente/ensoleillement du MNT et une dérive advectée par le vent.
* **[Fait]** **Pente, onde et turbulence** : la pente calcule la composante normale du vent sur le relief (avec effet Venturi/conservation de masse) ; l'onde modélise des ondes gravitaires stationnaires sous le vent des crêtes en air stable ; la turbulence stochastique suit les filtres spectraux **Dryden** ou **Von Kármán** ([MIL-F-8785C / MIL-HDBK-1797](https://en.wikipedia.org/wiki/Dryden_Wind_Turbulence_Model)).
* **[Fait]** **Modèles météo ouverts** (fichiers GRIB2) :
  * **Météo-France AROME** : maille **~1,3 km (0,01°)** sur la France, actualisation **3 h**, horizon **48–51 h**, [Licence Ouverte 2.0](https://www.data.gouv.fr/fr/pages/legal/licences/) via [data.gouv.fr (11/2026)](https://www.data.gouv.fr/).
  * **DWD ICON-D2** : maille **~2,2 km (0,02°)** Europe centrale/Alpes, actualisation **3 h** (RUC horaire), horizon **48 h**, Open Data ([DWD, 11/2026](https://www.dwd.de/EN/ourservices/nwp_forecast_data/nwp_forecast_data.html) / `dl-de/by-2-0`). **ICON-EU** : **~6,5 km**.
  * **NOAA GFS** : maille **~13 km** globale, **127 couches verticales**, **4×/jour** jusqu'à **16 j**, **Domaine Public** ([NOAA NCEI, 11/2026](https://www.ncei.noaa.gov/products/weather-climate-models/global-forecast)).
* **[Hypothèse] Recommandation** : MVP sur **scénarios paramétriques déterministes** (graine + temps serveur + MNT), puis ingestion GRIB2 AROME/ICON-D2 comme champ synoptique forçant les thermiques locaux.

---

## 3. Relever un vrai planeur (métrologie)

* **[Fait]** **Scan 3D vs photogrammétrie** : la photogrammétrie (DSLR + Meshroom/Blender) convient à la géométrie globale (envergure, dièdre, fuselage) mais manque de netteté sur les bords d'attaque et bords de fuite fins. Un scanner à lumière structurée ou laser portable atteint **0,02–0,05 mm** de précision locale : ex. **Creality CR-Scan Otter** (**0,02 mm** annoncés, [Creality, 2026](https://www.creality.com/), **[Estimation]** **~750–900 USD** revendeurs) ou gammes **[Revopoint](https://www.revopoint3d.com/) / [EinScan](https://www.einscan.com/)** (laser bleu pour composite/carbone noir sans matifiant, **0,01–0,05 mm**, **[Estimation]** **~500–7 000+ USD** selon modèle, relevé 11/2026).
* **[Fait]** **Masses et inerties ($I_{xx}, I_{yy}, I_{zz}$)** : pesée multi-points pour masse et centrage, puis **pendule bifilaire** ([bartslinger.com](https://www.bartslinger.com/) / [NASA NTRS](https://ntrs.nasa.gov/)) : $I = \frac{m \cdot g \cdot d^2 \cdot T^2}{4 \pi^2 L}$ (avec câbles rigides et oscillations $\le 5\text{–}10^\circ$ pour limiter l'erreur due à la flexion d'aile).
* **[Estimation]** **Protocole de découpe recommandé** : (1) scan global + pesée/pendule **avant** découpe si planeur complet ; (2) scan haute résolution du bord d'attaque tous les 50 cm d'envergure ; (3) relevé d'épaisseurs peaux/longerons et masses de sous-ensembles **pendant** la découpe ; (4) contrôle de cohérence CAO → XFLR5/AVL.

---

## 4. Terrain, données ouvertes et précision numérique

| Donnée | Résolution | Couverture | Licence exacte (usage commercial) | Source |
| :--- | :--- | :--- | :--- | :--- |
| **Copernicus DEM** | **30 m** (`GLO-30`), **10 m** (`EEA-10`) | Monde / EEE | Licence Copernicus (`GLO-30` ouvert ; `EEA-10` sur compte CDSE) | [Copernicus (2026)](https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM) |
| **NASA SRTM** | **30 m** (1") / **90 m** (3") | Quasi-monde | Domaine Public / CC-BY 4.0 | [NASA Earthdata](https://www.earthdata.nasa.gov/data/instruments/srtm) |
| **IGN BD ALTI / RGE** | **25 m** / **1–5 m** | France | **Licence Ouverte 2.0** (attribution requise) | [IGN](https://geoservices.ign.fr/) · [Etalab](https://www.data.gouv.fr/fr/pages/legal/licences/) |
| **IGN BD ORTHO HR** | **20 cm** | France | **Licence Ouverte 2.0** (attribution requise) | [IGN](https://geoservices.ign.fr/) |
| **OpenStreetMap** | Vecteur (sub-mètre urbain) | Monde | **ODbL v1.0** (*share-alike* sur base dérivée) | [OpenDataCommons](https://opendatacommons.org/licenses/odbl/) |
| **ESA WorldCover** | **10 m** (occupation sol) | Monde | **CC-BY 4.0** (commercial OK avec attribution) | [ESA WorldCover](https://esa-worldcover.org/en) |

* **[Fait]** **Précision numérique** : un `f32` IEEE-754 (24 bits de mantisse effective) passe de ~**0,06 mm** de pas à **1 km** à **~1 mm à 10 km** et **~7,8 mm à 100 km** ([CST Solution](https://www.cstsolution.com/)). À l'échelle d'un vol de 300–500 km, le rendu en `f32` global tremble et la physique casse.
* **[Fait]** **Architecture spatiale** : stocker l'état monde en **`f64`** (ou grille entière + offset local) et rendre en coordonnées relatives à la caméra (*Floating Origin*). En Bevy, [`big_space` 0.13.0 (08/10/2026)](https://github.com/aevyrie/big_space) fournit des grilles entières imbriquées jusqu'à `i128` compatibles `Transform`.
* **[Hypothèse]** **Streaming grande échelle** : tuilage hiérarchique **quadtree / CDLOD / clipmap** chargé en asynchrone (Tokio / tâches Bevy) depuis un cache local COG/tuiles compressées GPU (BC1/BC7), avec génération d'arbres/bâtiments instanciés depuis ESA WorldCover + OSM (en isolant les tuiles vectorielles ODbL dans une base séparée pour maîtriser la clause *share-alike*).

---

## 5. Moteurs : Bevy et comparaison

### État de l'écosystème Bevy au 18/11/2026
* **[Fait]** **Moteur** : [`bevy` v0.20.1 (28/10/2026)](https://github.com/bevyengine/bevy/releases/tag/v0.20.1), MIT/Apache-2.0, ~49,8k étoiles GitHub. Les versions 0.18–0.20 (01–10/2026) ont intégré l'`Atmosphere` procédurale au PBR, la notation de scène `bsn!`, le raytracing expérimental *Solari* et les shaders WESL ([bevy.org](https://bevy.org/)).
* **[Fait]** **Crates clés** :
  * **Physique** : [`avian3d` 0.8.0 (20/10/2026)](https://github.com/avianphysics/avian) (XPBD natif ECS) et [`bevy_rapier3d` 0.37.0 (10/10/2026)](https://github.com/dimforge/rapier) (support déterminisme). *Note : pour un planeur, la physique sol/collisions peut utiliser Avian/Rapier, mais l'aérodynamique doit rester en crate Rust pure.*
  * **Terrain** : **aucun système natif** dans Bevy 0.20 ; [`kurtkuehnert/bevy_terrain`](https://github.com/kurtkuehnert/bevy_terrain) n'est plus mis à jour depuis le **29/04/2025** (320 étoiles) et `bevy_mesh_terrain` (`0.15.11`) date du **04/01/2025**. Un pipeline quadtree/clipmap maison sur le graphe de rendu Bevy/`wgpu` est nécessaire.
  * **Nuages / Ciel** : `Atmosphere` natif mature ; nuages volumétriques limités à des plugins tiers en skybox ([`bevy-volumetric-clouds` 0.2.0, 19/01/2026](https://github.com/evroon/bevy-volumetric-clouds), sans traversée 3D native des nuages).
  * **Réseau & VR** : [`lightyear` 0.31.0 (21/10/2026)](https://github.com/cBournhonesque/lightyear) (UDP/WebTransport, prédiction/rollback, intégration `avian3d`) ; [`bevy_mod_openxr` 0.6.0 (20/06/2026)](https://github.com/awtterpip/bevy_oxr) est encore calé sur Bevy 0.19 (retard d'un cycle sur 0.20).

### Tableau comparatif des moteurs

| Critère | Bevy `0.20.1` (Rust) | `wgpu` `30.0.2` maison | Godot `4.7.2` (MIT) | Unreal `5.8` (C++, [06/2026](https://www.unrealengine.com/)) | Unity `6.3 LTS / 6.4` (C#, [2025–2026](https://unity.com/pricing)) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Grands terrains** | Pas de natif ; `big_space` 0.13 + renderer maison | Tout à écrire (clipmap/quadtree + streaming) | Plugins tiers (`M Terrain`), précision `double` recompilable | **World Partition** natif très mature ([Epic](https://dev.epicgames.com/)) | Terrain natif + streaming secteur tiers |
| **Déterminisme physique** | **Élevé** (crate Rust pure `f64` ou Rapier) | **Total** (boucle dédiée) | Moyen (Jolt/Godot jitter hors origine sans patch) | Faible (Chaos flottant multi-thread) | Faible en PhysX/Havok natif |
| **Productivité agents IA** | **Forte** (typage Rust, ECS, acquis Cortex) | Moyenne (beaucoup de boilerplate GPU) | Bonne (GDScript), mais rupture stack du porteur | Faible (C++ UE lourd, macros, éditeur binaire) | Bonne (C#), mais scènes YAML/éditeur |
| **Licence** | **MIT / Apache-2.0** | **MIT / Apache-2.0** | **MIT** ([GitHub, 08/2026](https://github.com/godotengine/godot/releases/tag/4.7.2-stable)) | 0 % < 1 M$, puis **5 %** ([EULA](https://www.unrealengine.com/en-US/eula/unreal)) | Gratuit < 200 k$, puis **~2 310 $/siège/an** ([Unity, 11/2026](https://unity.com/pricing)) ; *Runtime Fee* annulée |
| **VR (OpenXR)** | Tierce (`bevy_mod_openxr`, retard 0.19→0.20) | [`openxr` 0.22.0 (09/2026)](https://github.com/Ralith/openxrs) direct (coût dev élevé) | **Excellent** (OpenXR 1.1 natif) | Natif, mais Nanite/Lumen lourds à 90 FPS | **Référence** (XRI + OpenXR matures) |
| **GPU portable 8 Go VRAM** | **Très bon** (contrôle fin mémoire) | **Optimal** | **Bon** (Forward+ léger) | **Difficile** (Nanite/Lumen saturent 8 Go en VR) | **Bon** sous URP |

**[Hypothèse]** **Verdict** : **Bevy `0.20.1` + cœur physique Rust isolé** est le meilleur compromis ; si le rendu stéréo OpenXR ou le terrain clipmap souffrait des mises à jour Bevy, l'isolation du cœur physique permettrait de basculer vers `wgpu` pur sans réécrire la simulation.

---

## 6. Multijoueur et compétition

* **[Fait]** **Spécificité vol à voile** : la référence [Condor](https://www.cumulus-soaring.com/) repose sur un serveur dédié synchronisant les tâches IGC, les portes de départ, le modèle météo et les cibles **FLARM** (et cockpit biplace partagé). En réel, l'[OGN](https://www.glidernet.org/) / FLARM transmet à **1–2 Hz** (paquet **OGNTP** de **26 octets** sur **5 ms**, 50 kbps GFSK).
* **[Hypothèse] Architecture cible** :
  * **Météo déterministe partagée** : chaque thermique/onde est dérivé d'une graine + horloge serveur ; aucune grille 3D lourde à diffuser en continu.
  * **Taux d'envoi adaptatif** : **1–2 Hz** pour les planeurs distants (> 2 km, façon FLARM) ; **10–20 Hz** avec prédiction/interpolation à courte portée (spirale commune, remorquage, biplace). Tolérance latence élevée (~150–250 ms acceptables hors formation serrée).
  * **Pile technique** : [`lightyear` 0.31.0](https://github.com/cBournhonesque/lightyear) (UDP/WebTransport) + validation post-vol par export IGC signé.

---

## 7. VR et périphériques

* **[Fait]** **Casques PCVR courants** : **Meta Quest 3** (~**550–620 €**, [Meta, 11/2026](https://www.meta.com/quest/quest-3/)), **Pimax Crystal Light** (~**899–999 USD**, [Pimax, 11/2026](https://pimax.com/)), **Bigscreen Beyond 2** (~**959 USD** hors bases SteamVR, [Bigscreen, 11/2026](https://www.bigscreenvr.com/)). Sur RTX 3080 Laptop (8 Go VRAM), viser rendu forward léger + upscaling (DLSS/FSR) pour tenir 72–90 Hz.
* **[Fait]** **Périphériques et retour d'effort (FFB)** : palonniers à effet Hall type **MFG Crosswind V3** (~**330–360 USD**, [mfg-sim.com, 11/2026](https://mfg-sim.com/)) ; bases FFB **Moza AB9** (~**499–549 USD**, **12 Nm**, [Moza Racing, 11/2026](https://mozaracing.com/)) et **VPforce Rhino** (**[Estimation]** ~**890–1 000+ USD**, communauté IL-2/DCS 2025–2026).
* **[Fait]** **En Rust** : [`gilrs` 0.11.2 (30/05/2026)](https://gitlab.com/gilrs-project/gilrs) cible les manettes standard et gère mal les ensembles HOTAS multi-périphériques et le FFB continu par couple ; il faut s'appuyer sur [`hidapi` 2.6.7 (27/08/2026)](https://github.com/ruabmbua/hidapi-rs) (ou DirectInput/HID bas niveau) pour lire axes bruts et envoyer les efforts aérodynamiques calculés aux gouvernes.

---

## 8. Risques, prochaines actions et points à mesurer

* **Risques majeurs** : (1) dérive d'API Bevy (cassage de `bevy_mod_openxr` entre 0.19 et 0.20) ; (2) saturation des **8 Go de VRAM** avec orthophotos 20 cm + nuages 3D en VR ; (3) contamination **ODbL** si fusion directe de données OSM et propriétaires.
* **À mesurer / tester dès la phase 1** :
  1. Benchmark `wgpu` / Bevy 0.20.1 sur RTX 3080 Laptop : temps frame et VRAM d'un quadtree 100×100 km (DEM 25 m + ortho 50 cm) en 1440p puis double vue VR.
  2. Portabilité de `bevy_mod_openxr` 0.6.0 sur Bevy 0.20.1 (ou boucle `openxr` 0.22 + `wgpu` dédiée).
  3. Validation du prototype BET Rust sur 3 traces IGC réelles (paliers stabilisés + spirales).
  4. Audit du planeur acquis par le porteur (type, matériaux, état, faisabilité pesée + pendule bifilaire avant découpe).

---

## 9. Ce que je n'ai pas pu établir

1. **Algorithmes internes exacts de Condor 3** (code propriétaire fermé : formulation exacte de son modèle de thermiques/convergences et protocole réseau interne non documentés publiquement).
2. **Compatibilité effective de `bevy_mod_openxr` `0.6.0` avec Bevy `0.20.1`** sans test de compilation local (la crate publiée le 20/06/2026 ciblait Bevy 0.19).
3. **Coûts exacts TTC en Europe au 18/11/2026** pour certains matériels spécialisés (VPforce Rhino selon kit/douane, scanners EinScan professionnels sur devis) et disponibilité exacte de données LiDAR HD IGN sur la future zone cible du porteur.
4. **Paramètres physiques du planeur à découper** (grandeur nature vs modèle réduit, référence exacte, masse, profils d'aile) — en attente des réponses du porteur aux questions de [00-BRIEF-PROJET.md](file:///C:/Users/trufa/Documents/flight-glider/docs/00-BRIEF-PROJET.md).

---

## 10. Cadre corrigé : Fauconnet + cockpit réel

*Mise à jour du 18/11/2026 intégrant [00-BRIEF-PROJET.md §2](file:///C:/Users/trufa/Documents/flight-glider/docs/00-BRIEF-PROJET.md#L10-L17) et `docs/sources/` : l'appareil est un **Avialsa A60 Fauconnet** réel découpé pour devenir un poste de pilotage physique pilotant **notre propre simulateur Rust/Bevy** (X-Plane restant uniquement un outil de validation).*

### (a) Modèle de vol fiable à partir de peu de données
* **[Fait]** **Socle connu** : envergure **15 m**, surface **11,7 m²**, allongement **19**, masse **152 kg** à vide / **265 kg** max, finesse **~29 à 73 km/h**, chute mini **~0,58 m/s à 64 km/h**, décrochage **~55 km/h**, VNE **180 km/h**, **+4/−2 g** ([A60-plans-et-simulateur.md](file:///C:/Users/trufa/Documents/flight-glider/docs/sources/A60-plans-et-simulateur.md)). Profil **Mü 14 %** (corde **104 cm** relevée à l'emplanture) évoluant vers **MU** symétrique en saumon, référencé « Clark Y (Mu 14) » dans l'[UIUC](https://m-selig.ae.illinois.edu/ads/aircraft.html). Géométrie complétée par le 3-vues *Les Planeurs* (1962), le plan RC L-Spatz 55 ([Outerzone oz11421](https://outerzone.co.uk/plan_details.asp?ID=11421)), le TCDS [EASA.A.099](https://www.caa.co.uk/Documents/Download/9066/506d9764-ac69-46f9-8b5c-ee898596e214/2692) et l'éventuelle liasse d'Angers ([A60-recherche-plans-archives.md](file:///C:/Users/trufa/Documents/flight-glider/docs/sources/A60-recherche-plans-archives.md)).
* **[Hypothèse]** **Chaîne de reconstruction et calage** : (1) reconstruire la géométrie 3D depuis les mesures avant découpe + 3-vues ; (2) calculer les polaires 2D par segment (`Re` ~0,6–2,5 M) sous XFOIL et la répartition 3D sous AVL ; (3) calibrer $C_{D_0}$ fuselage, efficacité modérée des aérofreins DFS et courbe de décrochage pour coller aux points publiés (64 et 73 km/h) ; (4) **valider** contre des traces IGC réelles de Fauconnet/L-Spatz 55 (paliers, spirales à 60 km/h / 60°) et un modèle de contrôle dans X-Plane 12.

### (b) Physique d'un planeur léger bois-toile
* **[Fait]** Charge alaire très faible (**12,7–22,65 kg/m²**), aile bois-toile monolongeron réputée **très souple en flexion**, fuselage treillis acier à tendance centrage arrière, roue fixe non freinée et patin avant en frêne ([A60-plans-et-simulateur.md](file:///C:/Users/trufa/Documents/flight-glider/docs/sources/A60-plans-et-simulateur.md)).
* **[Hypothèse]** **Effets critiques à simuler** : (1) **sensibilité aux rafales et ascendances étroites** (faibles inerties + 15 m d'envergure → BET à 12–16 segments/aile) ; (2) **aéroélasticité** (2 modes flexion/torsion par aile modulant le dièdre effectif et le roulis) + **déformation de toile** entre nervures sous facteur de charge ; (3) **lacet inverse marqué** à 60 km/h imposant une vraie coordination manche-palonnier ; (4) modèle de **basculement sur patin en frêne** au roulage/posé.

### (c) Interface logiciel ↔ cockpit matériel
* **[Fait]** **Capteurs & bus** : capteurs à effet Hall **12 bits** sans contact (ex. AS5600, **4 096 pas**, [Seeed](https://www.seeedstudio.com/)) sur la timonerie d'origine. [MobiFlight](https://www.mobiflight.com/) sur Arduino Mega 2560 convient aux contacts (largage, voyants, trim), mais son pont série ajoute une couche logicielle : pour les axes primaires (manche, palonnier, aérofreins DFS), un microcontrôleur en **USB HID natif** (RP2040 / Pro Micro, polling **125–1 000 Hz**, soit **1–8 ms**) minimise la latence.
* **[Hypothèse]** **Calibration & retour d'efforts (FFB)** : table d'étalonnage multi-points par axe (linéarisation renvois + zone morte 1–2 pas). Pour le FFB actif, calculer à **500–1 000 Hz** le moment de charnière $HM = C_h(\alpha,\delta) \cdot \frac{1}{2}\rho V^2 S_c c_c$ ([HAW Hamburg](https://www.haw-hamburg.de/)) + frottement câbles/rotules + amortissement, transmis à une base FFB (Moza AB9 ou moteur asservi en couple) ; des ressorts progressifs peuvent servir de solution passive transitoire.
* **[Hypothèse]** **Bass shakers sur le treillis acier** : signal audio **20–60 Hz** généré depuis la télémétrie physique : buffeting pré-décrochage ($\alpha \to \alpha_{\text{crit}}$), entrée en thermique / turbulence ($dG_z/dt$), traînée des aérofreins DFS ($\propto \delta_{\text{AF}} \cdot q$) et roulement / frottement du patin en frêne au sol.

### (d) Quoi mesurer sur la cellule AVANT de la découper
* **[Fait]** **Sécurité** : poser d'abord un **berceau sous le patin avant** (la cellule bascule sur le nez dès que le pilote s'assied, [A60-plans-et-simulateur.md](file:///C:/Users/trufa/Documents/flight-glider/docs/sources/A60-plans-et-simulateur.md)).
* **[Estimation]** **Liste de relevés avant toute découpe** :
  1. **Masses & centrage** : pesée 3 points (roue, patin, queue) à vide et avec pilote ; pesée séparée ailes, empennages, verrière.
  2. **Inerties ($I_{xx}, I_{yy}, I_{zz}$)** : pendule bifilaire sur planeur complet puis ailes seules.
  3. **Géométrie & profils** : envergure, flèche, dièdre, calage aile/stab, cordes et scan 3D des bords d'attaque tous les 50 cm (emplanture, mi-envergure, saumon + cloisons marginales), cotes des gouvernes et aérofreins DFS.
  4. **Timonerie & raideur** : débattements gouvernes (°) vs courses manche/palonnier/AF (mm), efforts de frottement à vide au dynamomètre, et flèche d'aile sous charge connue en bout d'aile (constante de flexion $EI$).
  5. **Identification** : photos cockpit/plaque constructeur/n° de série (pour croiser les archives Marcé/DGAC).
