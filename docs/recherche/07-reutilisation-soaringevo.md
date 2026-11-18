# Réutilisation de `AstroQuestStudio/SoaringEVO` dans `flight-glider`

*Audit en lecture seule du dépôt `AstroQuestStudio/SoaringEVO` (`core/`, Rust 2021) réalisé le 18/11/2026. Verdict global : **le cœur calcul pur (~3 900 lignes, 0 dépendance externe) fournit d'excellentes briques d'avionique, IGC, `.cup` et OpenAir**, mais ne couvre **ni la physique de vol 6 ddl ni le rendu/terrain**.*

---

## 1. Vérification technique et qualité apparente

* **Architecture du clone** : 7 crates dans `core/` (plus `app/` Flutter, `data-pipeline/`, `web-observer/`). Les 5 crates métier pures (`evo-geo`, `evo-engine`, `evo-igc`, `evo-traffic`, `evo-airspace`) n'ont **aucune dépendance crates.io** (seulement `std` et `evo-geo`).
* **Tests exécutés localement** : `cargo test` échoue sur toolchain `msvc` (SDK `ucrt.lib` absent) ; avec `+stable-x86_64-pc-windows-gnu`, les 5 crates pures compilent et passent **94/94 tests** (5 `evo-geo`, 44 `evo-engine`, 5 `evo-igc`, 27 `evo-traffic`, 10 unitaires + 3 intégration France FFVP `evo-airspace`). `evo-server` (0 test) et `evo-bridge` (4 tests) n'ont pas lié ici (`dlltool.exe` absent pour `windows-sys`).
* **Code** : Rust propre, `f64` partout, commentaires métier clairs, zéro I/O dans les 5 crates pures.

---

## 2. Évaluation par crate et par module

| Crate / Module | Rôle | Taille / Tests / Deps | Verdict | Justification pour le simulateur |
| :--- | :--- | :--- | :--- | :--- |
| **`evo-geo`** | `LatLon` WGS84, haversine, caps, plan local NE, `Vec2` | ~150 l. · 5 tests · 0 dep | **À adapter** | Utile pour I/O géo (IGC, OpenAir, `.cup`) ; insuffisant pour la physique/rendu (requiert repère cartésien ENU `f64` + *Floating Origin*). |
| **`evo-engine/polar`** | Polaire quadratique 3 pts, charge alaire, MacCready, 11 polaires | ~180 l. · 6 tests · `evo-geo` | **Tel quel** | Prêt pour l'avionique embarquée (STF) et comme **référence de calage** du modèle 6 ddl (ne remplace pas la physique). |
| **`evo-engine/netto`** | TAS estimée, vario netto, relatif EMA, écart STF | ~180 l. · 6 tests · `evo-geo` | **Tel quel** | Directement réutilisable pour les calculateurs/varios du cockpit et les aides élève. |
| **`evo-engine/final_glide`** | Calcul d'arrivée vent/dégradation, tri terrains, hystérésis local | ~300 l. · 6 tests · `evo-geo` | **Tel quel** | Calculateur de bord « local OUI/NON » prêt ; à compléter côté simu par un test de franchissement MNT. |
| **`evo-engine/waypoints`** | Parser SeeYou `.cup` et recherche préfixe/distance | ~290 l. · 3 tests · `evo-geo` | **Tel quel** | Interopérabilité directe avec les fichiers `.cup` réels et bases Condor. |
| **`evo-engine/task_sector`** | Validation cylindre, secteur FAI 90°/45°, ligne | ~130 l. · 5 tests · `evo-geo` | **Tel quel** | Base directe des circuits et épreuves de compétition. |
| **`evo-engine/atmosphere`** | Formule barométrique ISA (`pressure_altitude_m`, QNH) | ~30 l. · 2 tests · 0 dep | **À adapter** | Bon pour l'altimètre/calage QNH ; manque $\rho(h,T)$, température, viscosité, vitesse du son pour l'aéro. |
| **`evo-engine/wind`** | Estimateur vent en spirale (cercle de Kåsa) | ~210 l. · 3 tests · `evo-geo` | **Tel quel** | Utile pour émuler un calculateur réaliste (qui ignore le vent exact) ; inutile pour la physique météo. |
| **`evo-engine/kalman`** | Filtre Kalman 3 états `[h, v, a]` pour vario bruité | ~170 l. · 3 tests · 0 dep | **À adapter** | Optionnel : utile seulement pour simuler un vario électronique/baro bruité. |
| **`evo-engine/flight_detect`** | Machine à états décollage/atterrissage par vitesse sol | ~110 l. · 2 tests · 0 dep | **À écarter** | Le simulateur connaît directement le contact roues/patin, le treuil et le largage. |
| **`evo-engine/engine`** | Fusion GNSS + baro téléphone à ~10 Hz (`FlightEngine`) | ~435 l. · 7 tests · `evo-geo` | **À écarter** | Conçu pour capteurs mobiles bruités ; éventuellement utile pour analyser une trace rejouée. |
| **`evo-igc`** | Écriture/lecture `B` records FAI IGC (`IgcWriter`, `parse_track`) | ~210 l. · 5 tests · `evo-geo` | **Tel quel** | Export des vols simulés et rejeu de traces réelles de validation (ajouter signature `G` si compèt). |
| **`evo-airspace`** | Parser OpenAir (`AC/AN/AL/AH/DP/DC/DA/DB`), alertes, GeoJSON | ~870 l. · 13 tests · `evo-geo` | **Tel quel** | Validé sur le fichier France FFVP ; réutilisable tel quel pour espaces aériens et alertes cockpit. |
| **`evo-traffic`** | NMEA, FLARM `PFLAA/PFLAU`, OGN APRS, DDB, fusion, privacy | ~1 090 l. · 27 tests · `evo-geo` | **À adapter** | À garder pour émuler une sortie FLARM vers tablettes externes ; **à écarter** pour le multi temps réel (10–20 Hz). |
| **`evo-server`** | Relais TCP APRS-IS → WebSocket bbox (`tokio`, `tungstenite`, `serde`) | ~570 l. · 0 test · 5 deps | **À écarter** | Serveur OGN mobile (~1,5 s) inadapté à la synchro vol temps réel du simulateur (`lightyear`/UDP). |
| **`evo-bridge`** | Façade `flutter_rust_bridge` 2.12.0 + état global `CORE` Mutex | ~4 110 l. · 4 tests · FRB | **À écarter** | Couplage Flutter/Dart incompatible avec un ECS Bevy natif en Rust. |

---

## 3. Risques : licence, propriété intellectuelle et gouvernance

1. **Contradiction de licence interne (bloquant)** : `core/Cargo.toml` déclare `license = "MIT"`, alors que `README.md` indique *« Licence open source à définir »* et qu'aucun fichier `LICENSE` n'est présent à la racine. Juridiquement, sans `LICENSE` ni cession, le code reste sous droit d'auteur exclusif de `AstroQuestStudio`/porteur.
2. **Séparation des patrimoines (IPSA Flight vs AstroQuestStudio)** : selon `docs/00-BRIEF-PROJET.md`, le simulateur appartiendra à l'association étudiante **IPSA Flight (Lyon)** avec potentiel produit/vente, tandis que `SoaringEVO` est un dépôt privé de `AstroQuestStudio`. **À régler par écrit avant tout import** :
   * Publication explicite d'une licence permissive (`MIT` ou `Apache-2.0`) sur les crates partagées, ou accord écrit de licence/cession vers IPSA Flight (précisant usage commercial, contributions retour, marque).
   * Réciproquement, toute amélioration faite par l'association sur ces crates doit avoir une règle claire (upstream open source vs fork interne).
3. **Licences des données tierces embarquées ou ciblées** :
   * Les polaires `builtin_polars` proviennent du PolarStore XCSoar (GPLv2+ pour XCSoar ; vérifier si les points numériques constructeurs sont libres de droits ou à re-saisir depuis manuels de vol).
   * Le test `france-ffvp.txt` et le flux OGN/DDB imposent leurs règles (ex. rétention 24 h ODbL OGN, respect `no-track`/`stealth` déjà codé dans `evo-traffic`).

---

## 4. Proposition d'intégration concrète

* **Ne pas dupliquer par copier-coller** et **ne pas dépendre de tout le dépôt privé `SoaringEVO`** (qui embarque Flutter, `evo-bridge`, `evo-server` et des données/réglages club spécifiques).
* **Architecture recommandée (dépôt/workspace partagé distinct)** :
  1. Extraire dans un dépôt dédié (ex. `soaring-core`, sous licence `MIT`/`Apache-2.0` tranchée et signée) uniquement les crates sans I/O et utiles aux deux projets : `evo-geo`, `evo-igc`, `evo-airspace`, et une version scindée d'`evo-engine` (soit en séparant `evo-avionics` : `polar`, `netto`, `final_glide`, `waypoints`, `task_sector`, `wind`, `atmosphere` ; en laissant `engine` mobile et `flight_detect` dans `SoaringEVO`).
  2. Consommer ces crates dans `flight-glider` via dépendance Git épinglée par tag (`tag = "v0.x.y"`) et dans `SoaringEVO` à l'identique — garantissant zéro divergence sur les formats FAI IGC, `.cup` et OpenAir.
  3. Garder le **calculateur de bord simulé** dans une crate `flight-avionics` de `flight-glider` qui wrappe ces briques pour les instruments cockpit et la sortie FLARM NMEA optionnelle (`evo-traffic`).

---

## 5. Ce qui manque pour un simulateur complet

* **Dynamique du vol 6 ddl** : moteur temps réel déterministe (`f64`, 240–400 Hz) en **éléments de pale (BET)** + **poutre modale flexible** (pas de roulis induit/lacet inverse/décrochage/vrille/effet de sol dans `evo-engine`), plus cinématique sol (patin, roue, frein, remorqué, treuil).
* **Modèle atmosphérique 3D** : thermiques (Allen + cycle de vie + dérive + déclenchement solaire/albédo), soulèvement de pente, ondes gravitaires, cisaillement et turbulence spectrale (Dryden / Von Kármán).
* **Rendu, terrain et précision grande échelle** : pipeline Bevy `0.20.1` + `wgpu` (quadtree/clipmap MNT + orthophotos), *Floating Origin* (`big_space` / `i128` + `f64`), nuages volumétriques/cumulus indicateurs de thermiques, cockpit 3D animé.
* **Matériel et multijoueur** : lecture HID brute haute fréquence + **retour d'efforts (FFB)** avec sécurités matérielles (cockpit Fauconnet), réseau temps réel basse latence (`lightyear` UDP/WebTransport à 10–20 Hz en spirale commune).
