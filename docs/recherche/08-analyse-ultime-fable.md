# 08 — Analyse ultime (Fable 5.2) : moteur, architecture et plan

*18/11/2026. Analyste principal : Fable 5.2 ; lectures de code, recherches web et vérifications déléguées à des agents Sonnet/Haiku. Balises : **[Fait]** = lu dans une source (lien ou chemin) ; **[Estimation]** = calcul ou jugement ; **[Hypothèse]** = choix proposé. Notes de travail avec toutes les URL : `_agents/analyse-ultime/fable/` (`veystralis-bevy.md`, `concurrents-techniques.md`, `verifs-faits.md`). Statut : proposition, à transformer en décisions écrites `docs/decisions/0002` à `0005` avant tout code.*

## 0. Les dix arbitrages

1. **Moteur** : Bevy 0.20.1 épinglé, **non modifié au départ**, utilisé comme hôte (fenêtre, ECS, PBR, interface) ; terrain, ciel et nuages écrits par nous via ses points d'extension ; patchs « à la Veystralis » seulement quand une mesure les justifie. Ni moteur maison, ni Unreal aujourd'hui.
2. **Cœur de simulation hors moteur** : Rust pur en `f64`, pas fixe 240 Hz, déterministe, exécutable sans fenêtre. Le rendu, le cockpit matériel et le réseau sont des clients du cœur.
3. **Monde** : un *paquet de zone* en projection plane conforme (Lambert-93 pour la France), en mètres `f64` ; origine flottante maison ; courbure terrestre appliquée seulement à l'affichage.
4. **Terrain** : quadtree CDLOD, grille partagée + tuiles de hauteur 16 bits + tuiles d'imagerie compressées, pyramide au pas ×2, **100 % local** (aucun streaming réseau).
5. **Données** : IGN (Licence Ouverte 2.0), Copernicus, ERA5 ; pas d'OSM dans la v1 (BD TOPO à la place) ; aucune donnée « non commerciale ».
6. **Atmosphère** : une fonction `air(position, temps)` faite de couches ; thermiques tirés **sans état** depuis (graine, cellule, créneau horaire) et une table climatologique mois × heure × régime.
7. **Modèle de vol** en quatre marches, la première ancrée sur la polaire publiée ; chaque marche a des tests chiffrés qui bloquent la suivante.
8. **Calendrier honnête** : une semaine = tranche « Lyon vole » montrable (≈ 65 % de chances, périmètre gelé) ; 3 mois = alpha de club ; 1 an = bêta sur la moitié de la France.
9. **Reportés** : VR, multijoueur et éditeur après M3 ; Fauconnet après sa fiche de vol et l'accord de l'association.
10. **Avant tout code commun** : convention avec IPSA Flight, licence des crates reprises de SoaringEVO, nom.

## 1. Décision moteur

### 1.1 Comment font les six simulateurs étudiés

| Simulateur | Terrain et imagerie | Disque | Physique, fils d'exécution | Leçon pour nous |
| :--- | :--- | :--- | :--- | :--- |
| **Condor 3** | **[Fait]** monde plan en UTM ; tuile de 23,04 km = 769² points à 30 m (SRTM) ; 2048 px par patch de 5,76 km, soit **2,81 m/px** ; grille 22,5 m réservée aux aérodromes | **[Fait]** 35 Go + 30 Go (Slovénie) à 120 Go (AA3) par scène, tout en local | fréquence non publiée ; **[Fait]** le manuel demande de ne pas dépasser le rafraîchissement de l'écran sous peine d'effets parasites ; thermiques paramétriques, 5 zones météo | La référence tient avec 30 m et ~3 m/px : la barre visuelle est basse, la barre de ressenti est haute |
| **X-Plane 12** | **[Fait]** tuiles DSF 1°×1° jugées « trop grosses et lentes » par Laminar, migration vers un maillage raster (03/2024) | 25 Go min, 80–100 conseillés, local | éléments de pale ; **[Fait]** XP11 : pas ≤ 50 ms verrouillé sur le rendu ; rendu encore mono-fil en 12.4 (jusqu'à 75 % de la trame) | Pyramide raster incrémentale, jamais de gros fichier par tuile ; découpler dès le premier jour |
| **MSFS 2024** | Bing + photogrammétrie, diffusé depuis Azure | ~50 Go + cache | **[Fait]** 640 surfaces (document officiel) ; fréquence non publiée | Le streaming planétaire suppose une infrastructure hors de portée |
| **Aerofly FS 4** | **[Fait]** pyramide d'imagerie jusqu'au niveau 15 (~0,5 m/px), élévation gérée à part, outil en ligne de commande | 100 Go min, local | multicorps, ailes souples | Pyramide + local = fluidité |
| **DCS World** | cartes jusqu'à 700 × 400 km, format fermé | 200 Go min | **[Fait]** DX11 ; Vulkan « en phase finale » sans date ; simulation pas encore multi-fil (01/2026) | Une dette mono-fil se paie dix ans |
| **Silent Wings** | Landsat 14 m/px, SRTM 90 m | 0,5–4 Go | écoulement par section d'aile ; dernière mise à jour 07/2020 | Un bon modèle de vol ne suffit pas à faire vivre un produit |

**[Fait]** Aucun des six ne publie la fréquence de sa boucle physique ; cinq sur six sont entièrement locaux. **[Estimation]** Aucun ne relie ses thermiques à une climatologie locale vérifiable : c'est l'espace libre, avec l'ouverture du modèle de vol. À surveiller : **Thermiker** (gratuit, navigateur, noté 84,1/100 sur 344 vols réels, `01` §2) occupe déjà le terrain « validé sur vols réels ».

### 1.2 Ce que contient vraiment le Bevy modifié de Veystralis

- **[Fait]** Bevy **0.20.1 gelé** ; six crates recopiées dans `vendor/` et branchées par `[patch.crates-io]` (`bevy_pbr`, `bevy_render`, `bevy_asset`, `bevy_light`, `bevy_solari`, `wesl`) ; le reste vient de crates.io (`Veystralis/Cargo.toml` l. 21–27, `vendor/LISEZMOI.md`).
- **[Fait]** Écart mesuré avec l'amont : **≈ +2 700 / −240 lignes sur ≈ 150 000 (1,5 à 2 %)**, dont `bevy_pbr` +1 714. Contenu : caches d'ombres et de reflets, brouillard volumétrique en froxels (0,50 ms contre 5,5 ms), atmosphère corrigée, échelle de rendu (27,9 → 12,2 ms à 67 %), cache de pipelines sur disque (démarrage à froid 22,8 → 10,6 s), outillage de mesure. **Aucun patch ne change l'architecture de rendu.**
- **[Fait]** Le noyau de jeu (`vey_sim`, `vey_net`) ne dépend pas de Bevy : même découplage que celui visé ici.
- **[Fait]** Origine flottante `f64` en ~20 lignes (`crates/vey_socle/src/origin.rs`), recentrage à 8 km, précision mesurée au sol 0,33 mm au pire ; `big_space` écarté en connaissance de cause.
- **[Fait]** Terrain : quadtree CDLOD sur cube-sphère, relief **procédural**, un `Mesh` et une entité par nœud (92 octets par sommet, 240 Mo au sol). Mesuré sur la même RTX 3080 Laptop : 1,3 ms de CPU et 1,7 ms de GPU pour le terrain nu, mais 16 ms de GPU une fois le matériau « nature » et l'herbe ajoutés, et **mémoire épuisée 5 fois sur 5 sur carte intégrée**. Les auteurs le tiennent pour leur point faible et prévoient de le réécrire en grille instanciée + atlas de hauteurs, **hors `vendor/`**.
- **[Fait]** Il n'y a ni tuile de MNT, ni orthophoto, ni texture virtuelle, ni streaming disque : la partie difficile de notre besoin n'existe pas dans Veystralis.
- **[Fait]** Coûts déclarés : montée de version = recopie + `cherry-pick` (d'où le gel en 0.20.1) ; toucher un `.rs` de `bevy_render` recompile presque tout Bevy (6 min 30 pour `bevy_pbr`).
- **[Estimation]** La vraie valeur est la **méthode et l'outillage** : compilation en 13–40 s, visionneuse pilotée par agents (captures, comparaison d'images), `perf.json` avec alerte de régression, règle « un patch = une mesure avant/après ».

### 1.3 Tableau pondéré (notes de 0 à 5, **[Estimation]** argumentée)

| Critère (poids) | A. Bevy épinglé + terrain maison | B. Bevy Veystralis tel quel | C. Moteur maison wgpu | D. Godot 4 + cœur Rust | E. Unreal 5 + cœur Rust | F. Unity 6 + cœur Rust |
| :--- | :-: | :-: | :-: | :-: | :-: | :-: |
| Grand terrain réel, 8 Go de VRAM (20) | 3 | 3 | 3 | 2 | 5 | 3 |
| Productivité des agents, acquis du porteur (20) | 5 | 4 | 3 | 2 | 1 | 2 |
| Tranche en une semaine (10) | 4 | 4 | 1 | 2 | 3 | 2 |
| Cœur déterministe testable sans graphique (10) | 5 | 5 | 5 | 4 | 3 | 3 |
| Qualité visuelle haute (10) | 3 | 4 | 2 | 3 | 5 | 4 |
| PC modestes (10) | 3 | 3 | 5 | 4 | 2 | 4 |
| Licence, vente, indépendance (10) | 5 | 5 | 5 | 5 | 3 | 2 |
| Pérennité et coût d'entretien (10) | 3 | 2 | 4 | 4 | 4 | 3 |
| **Total sur 100** | **78** | **74** | **68** | **60** | **64** | **56** |

Lecture : le terrain est à écrire dans les trois voies Rust, mais A et B héritent gratuitement du reste (glTF, PBR, ombres, atmosphère, interface, entrées). C repaie trois à six mois de travail sans lever aucun risque avant M3 **[Estimation]**. E gagne le terrain et l'image, perd sur tout ce qui fait notre force (agents sur du Rust textuel, cœur testable, portables modestes) ; et son raccourci « Unreal + Cesium + tuiles 3D de Google » est fermé : **[Fait]** les conditions de Google interdisent le cache et le stockage hors ligne, et Cesium ion exige une licence séparée pour un produit vendu. B perd contre A sur un seul point, décisif : il embarque six crates gelées dont la majorité des patchs sert des intérieurs et des vaisseaux.

État de Bevy au 18/11/2026 **[Fait]** : 0.18 le 13/01, 0.19 le 19/06, 0.20 le 08/10 (une version tous les 3,5 à 5 mois, pas de 0.21 annoncée, pas d'éditeur livré) ; atmosphère procédurale et Z inversé infini en natif ; DLSS seulement sur RTX sous Vulkan, pas de FSR ; meshlets encore expérimentaux ; **aucun crate de terrain mûr pour Bevy ≥ 0.19** (`bevy_terrain` arrêté en 04/2025, `bevy-clipmap` resté en 0.18) ; `big_space` n'a qu'une préversion pour la 0.20. Conséquence : le terrain et l'origine flottante sont à nous quelle que soit la voie, et dépendre de crates tierces de rendu est le premier risque à éviter.

### 1.4 Recommandation unique et conditions de remise en cause

**Voie A.** Bevy 0.20.1 épinglé (`=0.20.1`), `default-features = false`, zéro crate recopiée au jour 1. Le terrain vit dans notre crate de rendu (matériau et, plus tard, pipeline dédié), exactement ce que Veystralis prévoit pour lui-même. On reprend de Veystralis : l'origine flottante, l'outillage de mesure et de compilation, la règle « un patch = une mesure ». On ne recopie une crate que pour un gain mesuré chez nous ; candidats probables : cache de pipelines, échelle de rendu, cascades d'ombres en cache, froxels.

- **Ce que la démarche apporte** : la preuve, sur la machine cible, que « Bevy hôte + terrain maison + noyau hors moteur » tient (1,3 ms de CPU) ; et la possibilité de corriger Bevy quand il bloque, qui retire le principal argument pour un moteur maison.
- **Ce qu'elle coûte** : un gel de version qui éloigne des nouveautés amont (VR notamment), des recompilations longues, une branche « moteur » à propriétaire unique. Pour nous : pas plus de deux crates recopiées avant M3.
- **Propriété** : les patchs viennent d'un dépôt privé d'AstroQuestStudio. Les réutiliser exige un dépôt de patchs sous MIT/Apache-2.0 partagé par les deux projets, pas une copie de dossier.
- **Bascule vers C (rendu maison, en gardant cœur et format de zone)** si, après deux semaines d'optimisation : (a) p99 > 16,6 ms en 1440p ou VRAM > 5 Go sur la RTX 3080 Laptop pour la zone de Lyon (MNT 25 m + imagerie 2,5 m) ; ou (b) > 8 ms de CPU par image sur le portable minimal visé, scène vide ; ou (c) plus de trois crates recopiées ou plus de 5 000 lignes d'écart avec l'amont.
- **Bascule vers E** seulement si l'objectif devient une vitrine visuelle portée par une équipe C++ humaine : ce n'est pas le projet décrit.
- **Assurance** : le cœur parle au rendu par un instantané d'état versionné (§2) ; changer de moteur ne touche ni la physique, ni la météo, ni les données.

## 2. Architecture complète de la pile

### 2.1 Modules (un workspace Cargo ; préfixe `fg-` provisoire)

| Crate | Rôle | Dépend de Bevy |
| :--- | :--- | :-: |
| `fg-base` | repères (Lambert-93, ENU, WGS84), unités, temps, tirages déterministes par hachage | non |
| `fg-zone` | lecture du paquet de zone ; requêtes d'altitude et d'occupation du sol pour le cœur (cache CPU indépendant du rendu) | non |
| `fg-atmo` | `air(p, t) → {vent 3D, T, p, ρ, turbulence}` ; couches synoptique, couche limite, thermiques, pente, onde | non |
| `fg-vol` | corps rigide 6 degrés de liberté, aérodynamique, commandes, sol, treuil et remorquage, systèmes (volets, aérofreins, moteur, eau) | non |
| `fg-sim` | ordonnanceur à pas fixe, enregistrement des entrées, rejeu, instantanés, interface C et UDP | non |
| `fg-avionique` | varios, calculateur, arrivée, sortie NMEA ; s'appuie sur `soaring-core` (crates pures de SoaringEVO, `07`) | non |
| `fg-es` | IGC, CUP, OpenAir, format de planeur, format de tâche | non |
| `fg-materiel` | axes HID bruts, cockpit, retour d'efforts, haptique | non |
| `fg-rendu` | application Bevy : terrain, ciel, nuages, planeur, cockpit, interface, panneau de mise au point | oui |
| `outils/zonegen` (Python + `uv`) | fabrique un paquet de zone en une commande, avec manifeste de licences | — |
| `outils/valider` | campagnes sans fenêtre : polaires, stabilité, statistiques de thermiques, comparaison à des traces | — |

Règle : seul `fg-rendu` dépend de Bevy ; `cargo test` hors `fg-rendu` tourne sans carte graphique.

### 2.2 Temps, précision, découplage

- **[Hypothèse]** Pas fixe **240 Hz**, un seul fil pour l'intégration (RK4 pour le corps rigide), dans un fil dédié cadencé sur l'horloge. Le rendu interpole entre les deux derniers instantanés : la sensation ne dépend plus du nombre d'images par seconde, le défaut que le manuel de Condor avoue. Coût attendu < 0,2 ms par pas **[Estimation]**.
- **Déterminisme** : mêmes entrées + même graine = même trace au bit près sur une même version. Fonctions transcendantes via la crate `libm`, aucune option de calcul flottant rapide, aucun parallélisme dans le pas. Un test rejoue 10 minutes de vol et compare l'empreinte.
- **Précision** : positions du cœur en mètres `f64` dans le plan de la zone (résolution ~10⁻¹⁰ m à 500 km). Rendu en `f32` relatif à une origine recentrée tous les 8 km (méthode Veystralis, 0,33 mm mesuré). Profondeur en Z inversé infini, plan proche 0,1 m.
- **Projection** : Lambert-93 pour la France (natif des données IGN, donc sans reprojection). Distances et secteurs de tâche calculés en WGS84 par projection inverse. Courbure appliquée dans le nuanceur de sommets : 196 m d'abaissement à 50 km, 785 m à 100 km **[Estimation, d²/2R]**, indispensable pour voir les Alpes correctement depuis la plaine. Une autre région du monde = une autre projection conforme déclarée dans son manifeste.
- **Fils** : simulation (1), entrées HID 1 kHz (1), chargement et décompression des tuiles (réserve de tâches), rendu Bevy. Échanges par tampons sans verrou.

### 2.3 Formats (tous versionnés par un champ `schema`)

| Objet | Format | Points clés |
| :--- | :--- | :--- |
| **Planeur** | dossier : `planeur.toml` + polaires de profils en CSV (α, Re → Cl, Cd, Cm) + glTF + `validation.toml` | chaque valeur porte `source` et `statut` (fait, estimation, hypothèse) ; géométrie par sections en envergure ; masses, inerties, débattements, systèmes ; `validation.toml` liste les points attendus et leurs tolérances |
| **Zone** | dossier : `zone.toml` (projection, emprise, couches, SHA-256, licences et mentions) + pyramides de tuiles + `climat` (table binaire ou Parquet) + aérodromes (CUP) + espaces aériens (OpenAir) + vecteurs | hauteur en `u16` (pas de 0,1 m) compressée zstd ; imagerie en blocs BC1/BC7 compressés ; aucune couche sans licence déclarée : `zonegen` refuse de produire |
| **Tâche** | import et export `.cup` (tâches SeeYou) ; forme interne TOML | secteurs FAI, cylindres, lignes (déjà dans SoaringEVO) |
| **Trace** | IGC en sortie ; rejeu interne = entrées à 240 Hz + graine + versions | une épreuve se vérifie en **re-simulant** : base de l'anti-triche et des tests de non-régression |
| **Instantané** | structure binaire à plat (état planeur, air local, horloge) | consommé par le rendu, le cockpit, le réseau et les outils tiers (UDP) |

### 2.4 Réseau, outils, cockpit

- **Réseau (après M3)** : chaque client simule son planeur ; le serveur fait autorité sur l'horloge, la graine météo et la tâche. Diffusion 10–20 Hz de près, 1–2 Hz de loin, interpolation seule (pas de retour en arrière). Validation par re-simulation de la trace d'entrées. Protocole dans une crate sans Bevy ; le choix de bibliothèque attend M4.
- **Outils** : pas d'éditeur la première année. Un panneau de mise au point (mois, heure, régime, coupes du champ de vent vertical), une ligne de commande (`fg sim`, `fg valider`, `fg zone`), des rapports HTML de validation.
- **Cockpit matériel** : axes en USB HID natif lus à 1 kHz ; la simulation publie les moments de charnière à 240 Hz, la boucle d'effort tourne dans le contrôleur du moteur. **[Fait]** VPforce TelemFFB est libre (GPL-3.0) mais n'a pas d'entrée UDP générique : il faudrait y ajouter notre simulateur, ou piloter la base en HID. À trancher par un essai, pas avant M3. Arrêt d'urgence matériel, butées et limitation logicielle sont des exigences (`00-SYNTHESE`).
- **Instruments tiers** : sortie NMEA sur TCP (GGA, RMC et `LXWP0`) pour brancher XCSoar dès la première semaine. **[Fait]** La phrase `LXWP0` n'a pas de spécification officielle publiée ; elle est documentée de fait par le code du pilote de XCSoar (vitesse, altitude, vario, cap, vent), à écrire d'après ce code et à tester contre lui. XCSoar 7.45 (15/08/2026) lit aussi une télémétrie UDP plus riche (attitude, facteur de charge).

## 3. Terrain et données à grande échelle

### 3.1 Volumes calculés (**[Estimation]** ; moitié de la France ≈ 275 000 km² ; zone de Lyon 43 600 km², `06`)

| Couche | Pas | Demi-France | Zone de Lyon | Emploi |
| :--- | :-: | :-: | :-: | :--- |
| Hauteur `u16` brute | 25 m | 0,9 Go | 0,14 Go | partout : physique, pente, rendu lointain |
| Hauteur `u16` brute | 5 m | 22 Go (≈ 9 Go si limitée au relief) | 3,5 Go | crêtes et vallées, paquet haute définition |
| Hauteur | 1 m | 550 Go : exclu | — | pastilles de 4 × 4 km autour des aérodromes (≈ 30 Mo l'une) |
| Imagerie BC1, pyramide complète | 5 m | 7,3 Go | 1,2 Go | socle |
| Imagerie BC1, pyramide complète | 2,5 m | 29 Go | 4,7 Go | standard (≈ Condor 3 : 2,81 m/px) |
| Imagerie BC1, pyramide complète | 1,25 m | 117 Go | 18,6 Go | haute définition, par région |
| Imagerie | 0,3 m | 1 900 Go : exclu | — | pastilles d'aérodromes seulement |
| Occupation du sol `u8` | 10 m | 2,8 Go brut, < 0,5 Go compressé | 0,44 Go | déclenchement des thermiques, arbres, matériaux de détail |

**[Hypothèse]** Trois paliers installables : **socle** (25 m + 5 m/px : < 10 Go pour toute l'emprise), **standard** par région (2,5 m/px, ~5 Go par zone de la taille de Lyon), **haute définition** par région (1,25 m/px + hauteur 5 m, ~22 Go). Cela place la demi-France complète en standard vers 35–40 Go, dans la fourchette de Condor (30–120 Go par scène).

### 3.2 Résolution utile par distance

- **[Estimation]** En 1440p avec 60° de champ vertical, un pixel couvre 0,73 m à 1 km, 2,2 m à 3 km, 7,3 m à 10 km, 36 m à 50 km. Donc 2,5 m/px est net au-delà de 3,5 km ; 1,25 m/px au-delà de 1,7 km ; en dessous il faut un matériau de détail piloté par l'occupation du sol (herbe, cultures, roche, forêt) et de vrais arbres. C'est là que vont les matériaux de Fab.
- **[Estimation]** Horizon : 80 km à 500 m de hauteur, 138 km à 1 500 m, 196 km à 3 000 m. Il faut toujours afficher toute l'emprise à bas niveau (hauteur à 200 m et imagerie à 40 m sur la demi-France = 0,1 Go).
- **[Estimation]** Un planeur va au plus à 75 m/s (270 km/h) : une tuile de 640 m est traversée en 8,5 s. Le débit de chargement est faible ; le vol à voile est le cas facile du streaming.

### 3.3 Rendu et chargement

- **Géométrie** : quadtree CDLOD avec morphose (éprouvée chez Veystralis), mais **une seule grille partagée** (65² ou 129² sommets) déplacée par une texture de hauteur par nœud. On évite ainsi le `Mesh` par nœud qui coûte 240 Mo à Veystralis et épuise la mémoire des cartes intégrées. Semaine 1 : un matériau Bevy par nœud (200 à 400 appels de dessin). Mois 2 : pipeline dédié, grille instanciée, atlas de hauteurs.
- **Imagerie** : tuiles de 512² en blocs compressés, pyramide au pas ×2 (40 m … 0,3 m), cache de VRAM borné par palier : 0,4 Go (bas), 1 Go (moyen), 2 Go (haut). Une tuile avec ses mips pèse 0,17 Mo : 2 Go en contiennent ~11 000. Cible totale ≤ 5 Go de VRAM en « haut » sur 8 Go.
- **Chargement** : lecture et décompression hors du fil de rendu, téléversement plafonné par image (≤ 2 ms), préchargement dans l'axe de la vitesse, aucun blocage : une tuile absente affiche son parent.
- **Végétation et bâti** : arbres instanciés d'après l'occupation du sol et la hauteur de canopée (LiDAR HD), imposteurs au-delà de 3 km ; bâtiments, routes, cours d'eau, lignes électriques depuis **BD TOPO**.
- **Niveaux de qualité** : bas (carte intégrée ou 2–4 Go : imagerie 5 m, pas d'ombres lointaines, nuages en imposteurs, échelle de rendu 67 %), moyen, haut (RTX 3080 : 1,25 m, nuages volumétriques, ombres en cascade). La mise à l'échelle repose sur notre échelle de rendu et l'anticrénelage temporel, le DLSS de Bevy ne couvrant que les RTX sous Vulkan. Un banc automatique par palier écrit un `perf.json` à chaque fusion.

### 3.4 Chaîne de fabrication et licences

- **Chaîne** (`zonegen`, hors ligne, reproductible) : téléchargement → mosaïque et découpe en Lambert-93 → pyramides → compression → dérivés (pente, exposition, masque de déclenchement) → manifeste. Temps pour la zone de Lyon : quelques heures (`06` §4).
- **[Fait]** Tailles par département : BD ORTHO 20 cm 22 à 40 Go ; RGE ALTI 5 m 0,3 à 0,8 Go ; RGE ALTI 1 m 5 à 12 Go. L'IGN ne publie pas d'orthophoto à 1 m ou 5 m (le 50 cm date de 2012–2013). Le flux tuilé WMTS de la Géoplateforme est sans clé et « non soumis à limite d'usage » ; le téléchargement de fichiers est limité à 5 requêtes par 5 s (conditions du 15/10/2024).
- **[Hypothèse]** Semaine 1 : hauteur 25 m + imagerie 5 m tirée du WMTS (~60 000 tuiles au niveau 15 pour la zone, ~1,5 Go **[Estimation]**), à débit poli et après un mot à l'IGN, car un « usage abusif » peut être bloqué. Ensuite : BD ORTHO 20 cm par département (une dizaine, soit 250 à 400 Go transitoires), rééchantillonnée à 2,5 m puis 1,25 m.
- **Licences pour un produit vendu** : IGN (RGE ALTI, BD ORTHO, LiDAR HD, **BD TOPO, BD Forêt**) en Licence Ouverte 2.0 **[Fait]** ; ERA5, WorldCover et Copernicus GLO-30 en CC-BY 4.0 ou équivalent **[Fait, `06`]**. Le texte de chaque licence est à relire une fois par un juriste avant la vente ; la BD Forêt V2 date de 2007–2018, d'où l'intérêt du LiDAR HD. **Interdits** : `thermal.kk7.ch` (NC), imagerie Bing ou Google, aspiration de WeGlide. OSM (ODbL) reste hors du paquet tant que BD TOPO suffit.
- **Fab** : **[Fait]** la licence standard de Fab autorise l'usage commercial hors Unreal ; la restriction « UE-Only » est signalée fiche par fiche. Les Megascans seraient de nouveau gratuits depuis le 12/11/2026 sous cette licence (source secondaire, à confirmer). Chaque fiche est contrôlée et sa licence consignée dans un registre d'assets.
- **Marques** : « ASH 31 Mi » et le dessin du planeur appartiennent à Schleicher (`04` §10) : usage interne d'abord, accord écrit avant diffusion publique.

## 4. Atmosphère par zone

### 4.1 De trente ans de réanalyses à une journée jouable

1. **Extraction** (hors ligne) : ERA5 horaire 0,25° (hauteur de couche limite, flux de chaleur sensible, température et point de rosée à 2 m, vents à 10 et 100 m, niveaux 850/700/500 hPa), ERA5-Land 0,1° (sol), CERRA 5,5 km (vent régional). **[Fait]** Le miroir public ARCO-ERA5 (Zarr, accès anonyme, horaire 0,25°, données définitives jusqu'au 30/06/2026) contient ces variables : ni file d'attente ni compte pour la première semaine.
2. **Grandeurs convectives par heure** : vitesse convective w\* = (g/θ · zᵢ · flux)^(1/3) **[Fait, Deardorff]**, plafond = min(zᵢ, niveau de condensation), cisaillement, nébulosité.
3. **Régimes** : classes locales lisibles par un pilote, secteur du vent à 850 hPa (bise de nord, sud, ouest, calme) × nébulosité (3 classes). La table `climat` donne, par mois × heure × régime, la fréquence du régime et les lois de (w\*, zᵢ, plafond, vent). On rejoue une date réelle ou on tire une journée type.
4. **Descente d'échelle par le terrain** (carte à 100 m) : part du flux selon l'occupation du sol et l'humidité du sol, éclairement de la pente selon l'heure solaire, altitude. Le résultat est un **potentiel de déclenchement** par cellule et par heure.
5. **Thermiques** : objets à cycle de vie (naissance, maturité, dissipation) tirés sans état par (graine, cellule, créneau), avec une densité proportionnelle au potentiel et un espacement lié à zᵢ. Profil vertical **[Fait, Allen 2006]** : w(z) = w\*·(z/zᵢ)^(1/3)·(1 − 1,1·z/zᵢ) ; rayon r₂ = max(10 ; 0,102·(z/zᵢ)^(1/3)·(1 − 0,25·z/zᵢ)·zᵢ) ; nombre N = 0,6·X·Y/(zᵢ·r₂) ; descendance compensatrice ; inclinaison et dérive avec le vent. Un cumulus apparaît quand zᵢ dépasse le niveau de condensation.
6. **Pente** : semaine 1, composante du vent normale au relief avec décroissance verticale (prototype Python du porteur). Mois 2 : champs de vent précalculés par direction × force × stabilité avec un solveur à conservation de masse, interpolés en vol. **[Fait]** WindNinja est dans le domaine public (contributions externes sous BSD), a une ligne de commande et une maille typique de ~100 m ; **[Hypothèse]** son emploi en lot sur 43 600 km² reste à essayer.
7. **Onde, convergences, brises** : après M3. Modèle linéaire d'onde de relief précalculé par régime ; brise de vallée paramétrée par l'heure.
8. **Turbulence** : spectre de Dryden mis à l'échelle par w\* et le cisaillement, échantillonné en plusieurs points de l'envergure.

### 4.2 Validation (chaque palier a un chiffre)

- **Climat** : zᵢ et vent recalculés contre les stations Météo-France de Bron, Saint-Exupéry, Ambérieu et Saint-Étienne ; biais documenté par mois.
- **Thermiques** : sur 100 journées simulées par mois, la moyenne du taux de montée en spirale d'un pilote automatique suit w\* à ± 20 % ; la distribution des montées et des plafonds est comparée à des traces IGC consenties du club (objectif : écart de médiane < 0,3 m/s par mois, **[Hypothèse]** à confirmer avec l'équipe de physique).
- **Pente** : trois vols de pente réels rejoués (même vent) ; la vitesse verticale de l'air déduite de la trace et celle du modèle corrèlent à plus de 0,6 **[Hypothèse]**.
- **Jugement de pilotes** : essais à l'aveugle toutes les deux semaines (deux réglages, lequel « sent » le plus vrai), notes consignées.
- **Limite assumée** : ERA5 à 31 km ne voit ni les brises ni les effets de vallée ; la climatologie donne le cadre statistique, pas le thermique de tel champ tel jour.

## 5. Modèle de vol par étapes

| Marche | Contenu | Quand | Tests qui bloquent la suite |
| :--- | :--- | :--- | :--- |
| **M0 — ancré polaire** | corps rigide 6 degrés de liberté ; traînée tirée de la polaire publiée ; dérivées de stabilité par formules et AVL ; air échantillonné en 7 points (demi-ailes, fuselage, empennage) pour que l'ascendance soulève une aile | semaine 1 | ASH 31 Mi 21 m à 540 kg : finesse max 56 ± 1,5, chute mini 0,47 ± 0,03 m/s **[Fait, `04`]** ; période de phugoïde à 100 km/h = 12,6 s ± 15 % **[Estimation, π√2·V/g]** ; inversion de virage 45°–45° en ≤ b/3 = 7 s à 1,4 Vs **[Fait, CS 22.147]** ; vitesses qui varient comme la racine de la masse |
| **M1 — bandes** | 2 × 12 bandes d'aile + empennages, ligne portante non linéaire, décrochage par bande, volets, aérofreins, effet de sol, train, treuil et remorquage simplifiés | mois 1–2 | mêmes tests + décrochage dans 69–77 km/h selon la masse **[Estimation, `04`]** ; vrille qui s'arrête aux commandes ; taux de chute aérofreins sortis plausible ; chute de 1,0 m/s mât sorti à 97 km/h **[Fait, `04` §7]** |
| **M2 — souple** | 2 à 3 modes de flexion par demi-aile, charges de rafale, eau, moteur complet de l'ASH 31 Mi, efforts aux commandes (moments de charnière) | mois 3–6 | flèche d'aile et fréquences propres dans des plages sourcées ; montée moteur 3,6 m/s **[Fait, `04`]** ; efforts croissant comme V² |
| **M3 — identifié** | paramètres recalés sur vols réels (paliers de 30–60 s, virages, oscillations) ; Goat 4 depuis ses plans ; Fauconnet depuis ses relevés | mois 6–12 | polaire mesurée reproduite à ± 3 % sur 5 vitesses ; incertitudes publiées |

- **[Fait]** Les données publiques de l'ASH 31 Mi n'incluent ni le profil d'aile, ni la polaire point par point, ni les débattements, ni les inerties (`04` §9). **[Hypothèse]** M0 et M1 emploient donc un profil de substitution documenté et des inerties estimées par la méthode géométrique OSTIV (`05` §2), chaque valeur marquée « estimation » dans `planeur.toml`. Le planeur est honnête sur ses performances, **approché** sur ses qualités de vol tant qu'aucun pilote d'ASH 31 n'a jugé.
- **Goat 4** : sert à éprouver la chaîne « plans → géométrie → modèle » sans risque juridique, pas à convaincre des pilotes de campagne (`05` §3).
- **Référence croisée** : le même planeur décrit dans JSBSim ou X-Plane sert de garde-fou (ordre de grandeur des dérivées), jamais de source.

## 6. Plan

### 6.1 Une semaine : « Lyon vole » (périmètre gelé)

**Contenu** : zone de Lyon entière (200 × 218 km) en hauteur 25 m + imagerie 5 m ; ASH 31 Mi 21 m en marche M0, départ en vol au-dessus de Corbas ; thermiques tirés de la table climatologique (choix du mois, de l'heure, du régime) ; pente simple ; cumulus en marqueurs ; instruments à l'écran (badin, altimètre, vario à énergie totale) ; clavier ou manette ; export IGC ; sortie NMEA vers XCSoar. **Hors périmètre** : cockpit 3D, décollage et atterrissage, remorquage, arbres, nuages volumétriques, onde, multijoueur, VR, Fauconnet, matériel.

| Jour | Livré | Mesure de sortie |
| :-- | :--- | :--- |
| J0 | décisions 0002 (moteur), 0003 (zone, projection, formats), 0004 (cœur et pas de temps) ; note de gouvernance ; workspace vide avec tests | `cargo test` vert |
| J1 | `zonegen` : hauteur 25 m, occupation du sol, imagerie 5 m ; manifeste de licences | paquet de zone produit en une commande |
| J2 | visionneuse : quadtree, grille partagée, chargement asynchrone ; **banc n° 1** | p99 ≤ 16,6 ms en 1440p, VRAM ≤ 4 Go : sinon alerte moteur (§1.4) |
| J3 | `fg-vol` M0 + `fg-sim` 240 Hz + instruments ; tests de polaire sans fenêtre | finesse et chute mini dans les tolérances |
| J4 | table `climat` (ARCO-ERA5), thermiques, pente, marqueurs de cumulus | montée moyenne à ± 20 % de w\* sur 100 journées |
| J5 | assemblage, export IGC, NMEA, panneau de mise au point | rejeu identique au bit près |
| J6 | essais par deux ou trois pilotes du club, corrections, deux paliers de qualité | triangle de 100 km bouclé, trace lisible dans SeeYou |
| J7 | vidéo, rapport de mesures, liste des dettes | — |

**[Estimation]** Probabilité d'être montrable à J7 : ≈ 65 %. Les risques sont le téléchargement et la préparation des données, puis l'assemblage, pas l'écriture du code. Repli à J5 si retard : hauteur 25 m + imagerie 10 m, thermiques à table simplifiée. **Ce que la semaine ne prouvera pas** : la supériorité sur Condor. Elle prouve la chaîne de bout en bout et produit les premières mesures.

### 6.2 Trois mois : alpha de club

Marche M1 ; décollage au treuil et atterrissage ; terrain en pipeline dédié avec arbres et bâti, imagerie 2,5 m (1,25 m autour de Lyon) ; cumulus volumétriques liés aux thermiques ; régimes validés contre stations ; tâches CUP, secteurs, classement ; cockpit 3D de l'ASH 31 Mi d'après photos de référence ; trois paliers de qualité ; axes HID. **Critères** : 10 pilotes du club volent 1 h chacun ; note médiane de ressenti ≥ celle donnée à Condor sur au moins deux axes (thermique, pente) ; 60 images/s en « haut » sur la machine de référence et 30 en « bas » sur un portable à carte intégrée récente ; **une deuxième zone produite sans modifier le code** ; zéro donnée sans licence dans le manifeste.

### 6.3 Un an : bêta demi-France

Six régions en standard et en haute définition ; marches M2 puis M3 ; Goat 4 et, si la fiche et l'accord existent, Fauconnet avec son cockpit instrumenté et un retour d'efforts sécurisé ; onde et convergences ; rejeu de journées AROME récentes ; multijoueur à 16 puis 32 ; VR si le support amont est mûr. **Critères** : score de réalisme publié sur ≥ 300 vols réels consentis, méthode ouverte ; 100 pilotes en bêta ; une compétition en ligne de club menée de bout en bout ; accords écrits (constructeur, association).

### 6.4 Qui fait quoi

- **Agents IA** : code des crates, tests, scripts de données, bancs, rapports ; une branche par lot ; aucun chiffre sans la commande qui le produit ; aucune fusion sans tests verts ni `perf.json`.
- **Un à deux développeurs avec Claude** : l'un tient `fg-rendu` et les performances, l'autre `zonegen` et la validation ; ils relisent, fusionnent et arbitrent.
- **Équipe de physique (une dizaine)**, six pistes qui livrent des **données et des protocoles**, jamais de code sans revue : (a) fiche de l'ASH 31 Mi et calculs XFOIL/AVL ; (b) climatologie et statistiques de thermiques contre traces ; (c) champs de vent de pente et d'onde ; (d) Goat 4, des plans au format de planeur ; (e) protocole d'essais en vol au club (polaire, taux de roulis) et essais à l'aveugle ; (f) cockpit, capteurs, sécurité du retour d'efforts.
- **Porteur** : périmètre, arbitrages, gouvernance, relations (association, club, constructeur, IGN).

### 6.5 Les 20 premières actions

1. Écrire `docs/decisions/0002-moteur.md` à partir du §1 (voie A, seuils de bascule).
2. Écrire `0003-zone-projection-formats.md` (Lambert-93, pyramides, manifeste de licences).
3. Écrire `0004-coeur-pas-fixe-determinisme.md` (240 Hz, interface d'instantané).
4. Faire signer une note d'une page avec IPSA Flight : propriété, licence, vente, contributions.
5. Trancher la licence de `soaring-core` et l'extraire de SoaringEVO (MIT ou Apache-2.0, `07` §4).
6. Vérifier la disponibilité du nom et réserver un nom de code neutre en attendant.
7. Créer le workspace et les crates vides, avec la chaîne GNU qui passe déjà les 94 tests de SoaringEVO.
8. Reprendre de Veystralis, avec accord écrit, l'outillage de compilation rapide et le format `perf.json`.
9. Créer l'index Cortex `FlightGlider` et la règle « Cortex d'abord » pour les agents.
10. Libérer 150 Go de disque ; télécharger hauteur 25 m et occupation du sol de la zone de Lyon.
11. Télécharger l'imagerie 5 m de la zone en respectant les conditions de la Géoplateforme ; consigner les sources.
12. Écrire `zonegen` v0 et produire le premier paquet de zone avec son manifeste.
13. Écrire la visionneuse de terrain et publier le banc n° 1 (temps de trame, VRAM, saccades).
14. Rédiger `planeur.toml` de l'ASH 31 Mi 21 m : chaque valeur avec sa source et son statut.
15. Écrire `fg-vol` M0 et ses tests de polaire, de phugoïde et de roulis.
16. Extraire ERA5 (ARCO) sur l'emprise, 1995–2025, et produire la table `climat` v0.
17. Écrire `fg-atmo` v0 (thermiques sans état, pente simple) avec ses tests statistiques.
18. Brancher la sortie IGC et NMEA ; vérifier dans SeeYou et XCSoar.
19. Recueillir cinq traces IGC consenties par écrit de pilotes du club, au départ de Corbas.
20. Organiser à J6 une séance d'essai avec trois pilotes et consigner leurs notes.

## 7. Avocat du diable

### 7.1 Sept raisons d'échouer, et la parade

1. **Le périmètre dévore l'équipe** (« de A à Z », cockpit, demi-France, « 50 fois mieux »). Parade : une seule tranche à la fois, hors-périmètre écrit, revue de périmètre à chaque jalon.
2. **Une physique plausible mais fausse**, écrite vite par des agents. Parade : tests chiffrés qui bloquent, source obligatoire par valeur, relecture par l'équipe de physique, incertitudes publiées.
3. **Les thermiques ne « sentent » pas juste** ; Condor a vingt ans de réglage et les pilotes jugent en dix minutes. Parade : essais à l'aveugle dès J6 puis toutes les deux semaines, panneau de réglage, statistiques contre traces.
4. **L'entretien du moteur mange le temps** (gel de version, crates recopiées, recompilations). Parade : zéro crate recopiée au départ, deux au plus avant M3, seuils de bascule chiffrés, cœur indépendant.
5. **Un piège de licence ferme la vente** (ODbL fondu dans les tuiles, imagerie Bing, données NC, traces sans consentement, marque Schleicher, assets « UE-Only »). Parade : manifeste par couche, registre d'assets, `zonegen` qui refuse l'inconnu, consentements écrits.
6. **La gouvernance se grippe** : propriété floue entre le porteur, AstroQuestStudio et l'association ; renouvellement annuel des étudiants ; dix contributeurs sans cadre. Parade : convention avant tout code commun, pistes avec responsable, livrable type et test d'acceptation, documentation tenue dans le dépôt.
7. **Le marché ne suit pas** : effet de réseau de Condor (compétitions, Condor Club), Thermiker gratuit et déjà « validé sur vols réels », marché étroit. Parade : viser d'abord les clubs et écoles d'une région réelle avec sa météo locale et un vrai cockpit, rester interopérable (XCSoar, IGC, CUP), ne pas attaquer la compétition en ligne de front.

### 7.2 Questions ouvertes pour le porteur

1. « Montrable » dans une semaine : à qui ? Au bureau de l'association, à des pilotes, au public ? Cela fixe le soin à donner à l'image face au ressenti.
2. Quel PC minimal vise-t-on vraiment (carte intégrée récente, GTX 1650, autre) ? Sans cette cible, « la plupart des PC » ne se mesure pas.
3. Quelle moitié de la France : est et sud-est (Alpes, Jura, Massif central), ce que l'analyse suppose ?
4. Le club de Corbas peut-il fournir des traces consenties et trois pilotes d'essai dès cette semaine ?
5. Accepte-t-on que l'ASH 31 Mi reste un modèle interne, sous nom générique, tant que Schleicher n'a pas répondu ?
6. Les outils et patchs de Veystralis peuvent-ils être versés dans un dépôt sous licence permissive partagé avec l'association ?
7. Qui, parmi les dix physiciens, a déjà utilisé XFOIL, AVL ou des réanalyses ? Cela décide des pistes ouvertes d'abord.
8. Le produit vendu est-il le logiciel, les zones, le poste de pilotage pour clubs, ou un service ? La réponse change l'ordre des jalons de l'année.

## Sources principales (consultées le 18/11/2026)

- Dépôt : `docs/recherche/01` à `07`, `docs/decisions/0001`, `docs/00-BRIEF-PROJET.md`.
- Veystralis (lecture seule) : `Cargo.toml`, `vendor/LISEZMOI.md`, `.claude/skills/vey-moteur/SKILL.md`, `docs/etudes/2026-11-17-moteur-natif/PLAN.md`, `docs/reports/2026-11-15-terrain/README.md`, `docs/reports/2026-11-17-m78-profil/README.md`, `crates/vey_socle/src/origin.rs`.
- Condor 3 : [aérodromes et tuiles](https://downloads3.condorsoaring.com/CLT/AirportsInV3.pdf), [manuel](https://downloads3.condorsoaring.com/manuals/Condor%203%20manual_en.pdf), [tailles des scènes](https://virtualgliding.github.io/Scenery.html).
- X-Plane : [maillage raster, 03/03/2024](https://developer.x-plane.com/2024/03/we-are-all-raster-farians-now/), [multi-cœur, 19/12/2025](https://developer.x-plane.com/2025/12/the-glorious-multi-core-future-is-now-the-boring-present/), [pas physique XP11, 10/2017](https://developer.x-plane.com/2017/10/x-plane-11-10-beta-5-ding-dong-the-fps-nag-is-gone-mostly/).
- Aerofly : [GeoConvert](https://www.aerofly.com/dokuwiki/doku.php/sdk:geoconvert) ; DCS : [feuille de route, 02/01/2026](https://www.digitalcombatsimulator.com/en/news/2026-01-02/) ; Silent Wings : [sources de données](https://wiki.silentwings.no/index.php/Scenery:Data_Sources) ; MSFS 2024 : [SDK](https://docs.flightsimulator.com/msfs2024/retail/msfs-2024-sdk-introduction/).
- Thermiques : [Allen, NASA, AIAA 2006-1510, 01/2006](https://ntrs.nasa.gov/citations/20060004052) (éq. 11, 12, 20) ; certification : [EASA CS-22, amendement 3](https://www.easa.europa.eu/en/document-library/certification-specifications/cs-22-sailplanes-and-powered-sailplanes) (§ 22.147).
- Bevy : [annonces](https://bevy.org/news/), [0.20](https://bevy.org/news/bevy-0-20/), [`big_space`](https://github.com/aevyrie/big_space), [`bevy_terrain`](https://github.com/kurtkuehnert/bevy_terrain).
- Données : [ARCO-ERA5](https://github.com/google-research/arco-era5), [conditions de la Géoplateforme, 15/10/2024](https://cartes.gouv.fr/cgu/?lang=fr), [BD ORTHO](https://data.geopf.fr/telechargement/resource/BDORTHO), [RGE ALTI](https://data.geopf.fr/telechargement/resource/RGEALTI), [BD TOPO](https://www.data.gouv.fr/datasets/bd-topo-r), [WindNinja](https://research.fs.usda.gov/firelab/products/dataandtools/windninja).
- Licences et outils : [Fab](https://www.fab.com/eula), [Megascans, 13/11/2026](https://digitalproduction.com/2026/11/13/quixel-megascans-free-again), [tuiles Google](https://developers.google.com/maps/documentation/tile/policies), [Cesium](https://cesium.com/legal/terms-of-service/), [TelemFFB](https://github.com/walmis/VPforce-TelemFFB), [pilote Condor de XCSoar](https://raw.githubusercontent.com/XCSoar/XCSoar/master/src/Device/Driver/Condor.cpp), [XCSoar 7.45](https://xcsoar.org/news/2026/08/15/xcsoar-7-dot-45-released.html).
