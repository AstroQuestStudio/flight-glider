# Plan de données Jalon 1 : région de Lyon (terrain et climatologie 30 ans)

*Document rédigé le 18/11/2026 pour `flight-glider` ([règles projet](file:///C:/Users/trufa/Documents/flight-glider/CLAUDE.md), [synthèse](file:///C:/Users/trufa/Documents/flight-glider/docs/recherche/00-SYNTHESE.md)). Balises : **[Fait]** = donné/source vérifiée le 18/11/2026 ; **[Estimation]** = calcul ou ordre de grandeur ; **[Hypothèse]** = choix proposé. Chaque jeu retenu est évalué pour un **usage commercial futur**.*

---

## 1. Emprise recommandée et données de terrain

### Emprise cible (Jalon 1)
* **[Hypothèse]** Boîte englobante recommandée : **`44,70°N – 46,50°N` × `3,55°E – 6,35°E`** (centrée vers `45,60°N, 4,95°E`), soit **200,2 km (N–S) × 217,8 km (E–O) ≈ 43 600 km²**.
* **[Fait]** Distances géodésiques depuis Lyon (`45,764°N, 4,836°E`) aux massifs couverts par cette emprise : Monts du Lyonnais (**26 km**), Pilat (**47 km**), Beaujolais (**56 km**), Bugey (**73 km**), Forez / Massif central est (**81 km**), Chartreuse (**91 km**), Jura sud (**103 km**), Bauges (**109 km**), Belledonne (**112 km**), Vercors (**113 km**). Permet des triangles FAI de 200–300 km sans sortie de carte.

### Jeux de terrain, résolutions et licences commerciales

| Couche / Jeu | Résolution | Usage dans le simulateur | Licence (usage commercial) | Source (relevé 18/11/2026) |
| :--- | :--- | :--- | :--- | :--- |
| **IGN BD ALTI** | **25 m** | Maillage physique continu + LOD lointain | **Licence Ouverte 2.0** (attribution) | [cartes.gouv.fr](https://cartes.gouv.fr/rechercher-une-donnee/dataset/IGNF_RGE-ALTI) · [Etalab](https://www.data.gouv.fr/fr/pages/legal/licences/) |
| **IGN RGE ALTI** | **5 m** / **1 m** | Crêtes (pente), aérodromes (1 m local) | **Licence Ouverte 2.0** (attribution) | [cartes.gouv.fr](https://cartes.gouv.fr/rechercher-une-donnee/dataset/IGNF_RGE-ALTI) |
| **IGN LiDAR HD** | **≥ 10 pts/m²** (`Z ≤ 10 cm`) | Pistes, obstacles, canopée (MNT/MNS/MNH, COPC/LAZ) | **Licence Ouverte 2.0** (AURA 2021–2027) | [cartes.gouv.fr](https://cartes.gouv.fr/rechercher-une-donnee/dataset/IGNF_NUAGES-DE-POINTS-LIDAR-HD) |
| **Copernicus GLO-30** | **30 m** | Repli/extension hors frontière (Suisse/Jura) | **Licence Copernicus WorldDEM-30** (commercial OK, notice DLR/Airbus/ESA) | [Copernicus CDSE](https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM) |
| **IGN BD ORTHO** | **20 cm** | Textures sol (rééchantillonnée multi-LOD) | **Licence Ouverte 2.0** (attribution) | [cartes.gouv.fr](https://cartes.gouv.fr/rechercher-une-donnee/dataset/IGNF_BD-ORTHO) |
| **ESA WorldCover v200** | **10 m** (2021) | 11 classes : albédo, rugosité, arbres | **CC-BY 4.0** (commercial OK, attribution) | [esa-worldcover.org](https://esa-worldcover.org/en) |
| **CORINE Land Cover** | **100 m** (2018 / 2018–24) | 44 classes fines pour flux thermiques | **Copernicus ouvert** (commercial OK, attribution) | [Copernicus CLMS](https://land.copernicus.eu/en/products/corine-land-cover) |
| **OpenStreetMap** | Vecteur | Routes, rivières, pistes (**à isoler !**) | **ODbL v1.0** (*share-alike* sur base dérivée) | [OpenDataCommons](https://opendatacommons.org/licenses/odbl/) |

* **[Fait]** **Complément local** : la Métropole de Lyon dispose aussi d'un LiDAR ~30 pts/m² (2023, CRAIG / DataGrandLyon) en données ouvertes.
* **[Hypothèse]** **Résolution utile & piège ODbL** : viser un **MNT 25 m global + 5 m sur crêtes/vallées + 1 m autour des pistes**, et une **ortho 2 m en croisière haute + 50 cm / 20 cm streamée sous 500 m AGL**. **Ne jamais fusionner** OSM (ODbL) dans les rasters/tuiles propriétaires : conserver OSM en couche vectorielle autonome ou extraire des géométries minimalistes publiques (AIP SIA / IGN BD TOPO en Licence Ouverte 2.0).

### Volumétrie terrain calculée sur 43 600 km² (200,2 × 217,8 km)
* **[Estimation]** Grille **MNT 25 m** (`8 713 × 8 006` px) : **0,28 Go** brut `f32` (~0,1 Go COG). **MNT 5 m** (`43 565 × 40 030` px) : **6,98 Go** brut `f32` (~2–3 Go COG). **MNT 1 m** : **174,4 Go** brut `f32` (ne pas embarquer sur toute l'emprise).
* **[Estimation]** **WorldCover 10 m** (`21 782 × 20 015` px) : **0,44 Go** brut `u8`. **Ortho** brute RGB : **3 270 Go** à 20 cm, **523 Go** à 50 cm, **130,8 Go** à 1 m, **32,7 Go** à 2 m (**~4,1 Go** en DXT1/BC1 GPU à 2 m ; **~65 Go** à 50 cm en streaming disque).

---

## 2. Climatologie 30 ans (1995–2025) et modèle d'ascendances

### Sources météo et licences

| Jeu de données | Résolution / Période | Apport pour les thermiques | Licence (commercial) | Source (18/11/2026) |
| :--- | :--- | :--- | :--- | :--- |
| **ERA5** (single + pressure) | **~31 km** (0,25°), **horaire**, 1940–présent | Flux, couche limite, CAPE, profil 850/700/500 hPa | **CC-BY 4.0** (depuis 02/07/2025) | [Copernicus CDS](https://cds.climate.copernicus.eu/) · [ECMWF](https://www.ecmwf.int/) |
| **ERA5-Land** | **~9 km** (0,1°), **horaire**, 1950–présent | Humidité sols (4 couches), $T_{\text{peau}}$, flux sol | **CC-BY 4.0** | [Copernicus CDS](https://cds.climate.copernicus.eu/) |
| **CERRA / CERRA-Land** | **5,5 km**, **3 h** (Europe), 1984–présent | Vents de vallée, nébulosité, humidité régionale | **CC-BY 4.0** | [Copernicus CDS](https://cds.climate.copernicus.eu/) |
| **SAFRAN / SIM2** (M.-F.) | **~8 km** (0,072°), **quotidien**, 1958–08/2026 | Indice d'humidité des sols ISBA (contrôle $H/LE$) | **Licence Ouverte 2.0** | [data.gouv.fr](https://www.data.gouv.fr/datasets/donnees-changement-climatique-sim-quotidienne) |
| **COMEPHORE** (M.-F.) | **1 km**, **horaire**, 1997–10/2026 | Masque pluies/orages radar-pluviomètre | **Licence Ouverte 2.0** | [data.gouv.fr](https://www.data.gouv.fr/datasets/reanalyses-comephore) |
| **Stations Météo-France** | Ponctuel, **horaire**, > 1950–11/2026 | Calibration locale (vent, $T$, $T_d$, rayonnement) | **Licence Ouverte 2.0** | [data.gouv.fr](https://www.data.gouv.fr/datasets/donnees-climatologiques-de-base-horaires) |
| **AROME 0,01°** (M.-F.) | **~1,3 km**, horaire (flux glissant) | Cas tests récents / *downscaling* (pas 30 ans ouverts) | **Licence Ouverte 2.0** | [data.gouv.fr](https://www.data.gouv.fr/datasets/paquets-arome-resolution-0-01deg) |

* **[Fait]** **Stations Météo-France clés sur la zone** : Lyon-Bron (OMM `07480`, `LFLY`), Lyon-Saint-Exupéry (`07481`, `LFLL`), Ambérieu (`07482`, `LFXA`), Saint-Étienne-Bouthéon (`07475`, `LFMH`). Champs disponibles vérifiés dans `H_descriptif_champs.csv` : `T`, `TD`, `U`, `FF`, `DD`, `FXI`, `PSTAT`, `N` (octas), `GLO`/`DIR`/`DIF` (J/cm²), `INS` (min/h), `RR1`.
* **[Fait]** **Variables CDS clés (ERA5)** : `boundary_layer_height` (`blh`, m), `surface_sensible_heat_flux` (`sshf`, J/m² **accumulé** à dé-accumuler sur 1 h), `cape` (J/kg), `tcc`/`lcc`, `ssrd`, `t2m`, `d2m`, `u10`/`v10`, `u100`/`v100`, et niveaux **850 / 700 / 500 hPa** (`t`, `u`, `v`, `r`, `z`).

### Méthode de dérivation des distributions de thermiques (par mois / heure / sol)
* **[Fait]** **Échelle convective de Deardorff** : la vitesse verticale caractéristique des ascendances suit $w_* = \left(\frac{g}{\theta_v}\, z_i\, \overline{(w'\theta_v')_s}\right)^{1/3}$, avec $z_i = \text{blh}$ et flux cinématique tiré du flux sensible $H / (\rho c_p)$ ([AMS](https://glossary.ametsoc.org/) / ERA5).
* **[Hypothèse]** **Pipeline statistique 4 étapes** :
  1. **Jours convectifs valides** : filtrer 1995–2025 (11 323 j) par **`sshf < 0` après dé-accumulation** (convention ECMWF : le flux sensible `sshf` est positif vers le BAS ; un sol qui chauffe l'air donne une valeur négative — CORRECTION du 18/11, signalée par deux analyses), absence de pluie horaire (`RR1 = 0` / COMEPHORE), et calculer $w_*$, plafond convectif ($z_i$ vs LCL issu de $T_{2m}-T_{d2m}$), gradient $T_{850}-T_{500}$, cisaillement et vent 850 hPa.
  2. **Modulation locale par le terrain** : désagréger $H$ à 100 m (CORINE + WorldCover) selon albédo/Bowen corrigé par l'état hydrique **SIM2** et le facteur d'éclairement de pente $\cos\theta_s$ calculé sur le MNT 25 m (adrets Beaujolais/Chartreuse vs plaine de l'Ain/Saône).
  3. **Distributions empiriques conditionnelles** : ajuster par `(mois × heure UTC × classe de nébulosité × secteur vent 850 hPa)` des lois jointes pour `(w*, z_i, LCL, vent_850, cape)` permettant de tirer des journées synthétiques réalistes (ou rejouer une date historique).
  4. **Calibrage station** : corriger les biais d'ERA5 en vallée du Rhône (bise, vent du sud, brouillards de Saône) contre les séries horaires des 4 stations Météo-France.

---

## 3. Validation : traces IGC, bases de thermiques et aérodromes

* **[Fait]** **Plateformes de traces et statistiques** :
  * **WeGlide** (remplace **NetCoupe**, fermée fin 2024 pour la Coupe fédérale FFVP dès 2025 sur `ffvp.weglide.org`) : API publique documentée (`api.weglide.org/docs`, clé `X-API-Key`, 60 req/j ; téléchargement IGC API limité à ses propres vols). Un usage commercial ou moissonnage massif exige un accord avec WeGlide UG.
  * **Open Glider Network (OGN)** : **ODbL** ; obligation d'honorer les flags de confidentialité DDB et interdiction de redistribuer des flux bruts > 24 h. Sert de contrôle temps réel/statistique anonyme.
  * **`thermal.kk7.ch`** : **CC BY-NC-SA 4.0** (usage commercial **strictement interdit** sans licence séparée de M. von Känel). À n'utiliser que comme **repère visuel interne** de cohérence des points chauds, jamais dans les données du produit.
* **[Fait]** **Aérodromes de vol à voile vérifiés (FFVP, distance depuis Lyon)** :
  * **Lyon-Corbas (`LFHJ`)** — **13,5 km** : Centre de Vol à Voile Lyonnais (CVVL, terrain principal Jalon 1).
  * **Morestel (`LFHI`)** — **48,4 km** : Aéroclub de Morestel (section planeur).
  * **Bourg-Ceyzériat / Jasseron (`LFHS`)** — **60,0 km** : Centre de Vol à Voile Bressan (CVVB).
  * **Roanne (`LFLO`)** — **72,4 km** : Centre de Vol à Voile Roannais (CVVR, porte du Forez).
  * **Romans-Saint-Paul (`LFHE`)** — **80,6 km** : Vercors Vol à Voile (VVV, porte du Vercors).
  * **Challes-les-Eaux (`LFLE`)** — **91,4 km** : CSVVA (référence alpine).
  * **Grenoble-Le Versoud (`LFLG`)** — **99,5 km** : Grenoble Vol à Voile (GVV, Belledonne/Chartreuse).
  * *Vérifications négatives* : **Saint-Galmier (`LFKM`, 46,4 km)** accueille ULM/para/aéromodélisme (**pas de club planeur FFVP**) ; **Pérouges (`LFHC`, 33,3 km)** et **Ambérieu (`LFXA`, 45,5 km)** sont dédiés à l'aviation générale/militaire sans club planeur FFVP recensé.

---

## 4. Volumes, temps de calcul et pipeline reproductible (Python / Rust)

* **[Estimation]** **Volumes climatologie 30 ans sur l'emprise** :
  * **ERA5** (96 points `0,25°` × 271 752 h × ~25 var.) : **~2,6 Go** brut `f32` (**~0,6–1,0 Go** NetCDF/Zarr compressé).
  * **ERA5-Land** (551 points `0,1°` × 271 752 h × ~10 var.) : **~6,0 Go** brut `f32` (**~1,5–2,0 Go** compressé).
  * **CERRA** (~1 600 points `5,5 km` × ~87 660 pas 3 h × 10 var.) : **~5,6 Go** brut (~1,5 Go compressé).
  * **SIM2 quotidien + Stations Météo-France (6 dépts)** : **< 0,6 Go** au total. *Total climato prête à l'emploi : **~4–5 Go**.* (COMEPHORE France entière = ~210 Mo/mois soit ~75 Go sur 30 ans : extraire la fenêtre Lyon à la volée ou ne conserver que les masques journaliers/horaires découpés).
* **[Estimation]** **Temps de préparation (fibre + CPU 8–16 cœurs)** :
  * Téléchargement CDS (file d'attente serveur) : **2–6 h** en requêtes annuelles parallélisées ; IGN + stations : **1–3 h** ; encodage COG/BC1 (ortho 2 m + 50 cm partielle) : **2–5 h** ; calcul des distributions `w*` / pentes : **10–30 min**.
* **[Hypothèse]** **Chaîne reproductible Python → Rust** :
  * **Offline (Python + `uv`)** : `cdsapi` + `xarray`/`zarr` (climato), `rasterio`/`rioxarray`/`gdal` + `pdal` (MNT/LiDAR → COG, normale/pente), `polars`/`duckdb` (tables météo + validation IGC via `aerofiles`), compresson GPU `texconv`/`basis` (tuiles BC1/BC7). Manifeste SHA-256 versionné par jeu source.
  * **Runtime (Rust)** : ingestion des tuiles terrain (quadtree/clipmap `wgpu` + `f64` Floating Origin) et lecture directe des tables climatologiques **Parquet / binaire Zarr** dans le cœur météo déterministe (0 dépendance réseau en vol).

---

## 5. Prochaines actions concrètes (10)

1. **Figer l'emprise et la projection** (`EPSG:2154` Lambert-93 pour le pipeline IGN, `f64` géocentrique/local au runtime) dans `docs/decisions/`.
2. **Télécharger IGN BD ALTI 25 m + RGE ALTI 5 m** des départements `01, 26, 38, 42, 69, 73` (et bordures `07, 43, 63, 71`) via script Python reproductible.
3. **Télécharger ESA WorldCover v200 (2021) + CORINE 2018** sur `44,7–46,5°N / 3,55–6,35°E` et construire la table de paramètres thermiques (albédo, Bowen, rugosité $z_0$).
4. **Assembler un cube test 100×100 km autour de Corbas (`LFHJ`)** (MNT 25 m/5 m + ortho 2 m + 50 cm piste) pour le benchmark VRAM Bevy/`wgpu` (8 Go).
5. **Extraire 30 ans d'ERA5 + ERA5-Land (1995–2025)** via `cdsapi` (requêtes par année) sur la boîte Lyon avec dé-accumulation de `sshf`/`ssrd`.
6. **Récupérer les séries horaires 1995–2025** des stations `07480`, `07481`, `07482`, `07475` + **SIM2** quotidien sur `data.gouv.fr`.
7. **Calculer la climatologie `w*`, `blh`, LCL et vents** (distributions par mois × heure × régime) en Parquet/DuckDB sous `_agents/` puis crate Rust.
8. **Collecter un lot témoin de 30–50 traces IGC personnelles/club** (Corbas, Morestel, Challes, Le Versoud) avec accord pilote pour calibrer la loi $w_*(H, z_i)$.
9. **Auditer les contraintes légales commerciales** : rédiger les notices d'attribution (Licence Ouverte 2.0, CC-BY 4.0, Copernicus WorldDEM-30) et isoler/remplacer toute géométrie OSM.
10. **Comparer qualitativement** les foyers thermiques produits par le modèle MNT+WorldCover+ERA5 aux cartes `thermal.kk7.ch` (sans jamais embarquer KK7 dans le produit).

---

## 6. Ce que je n'ai pas pu établir

1. **Complétude exacte des dalles LiDAR HD classifiées** sur la totalité de l'emprise à la date du 18/11/2026 (le portail `cartes.gouv.fr` requiert l'interrogation cartographique WFS par dalle pour lister les blocs manquants ; achèvement national prévu fin 2026/2027).
2. **Disponibilité exacte de COMEPHORE sur 30 ans sans lacune** pour la fenêtre Lyon sans télécharger un échantillon annuel (`1997–2026` annoncé sur `data.gouv.fr`, début après 1995).
3. **Statut commercial et tarifs d'un éventuel partenariat WeGlide UG** pour l'accès massif à des statistiques anonymisées (non publics sur `docs.weglide.org`).
4. **Part exacte de vols planeurs vs ULM/remorqueurs** autour de Corbas/Morestel sur OGN sans collecte de traces dédiée.
