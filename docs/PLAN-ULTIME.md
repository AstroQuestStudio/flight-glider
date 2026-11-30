# Plan « l'ultime » : qualité maximale, coût minimal, grande carte

*22/11/2026. Demande de Mathis : sol et textures parfaits, codec de carte maison, nuages volumétriques, performances au sommet (éléments majeurs, LOD), textures virtuelles pour la grande carte. Ce document dit **où on en est, mesures à l'appui**, et ce qui reste. « Parfait » n'est pas promis : chaque ligne est mesurée ou marquée non faite.*

## 1. Sol et textures
| Brique | État | Mesure / limite |
|---|---|---|
| Relief IGN (RGE ALTI, 25 m) | ✅ | 132 tuiles, altitudes 125 à 1 428 m |
| Photos aériennes (BD ORTHO) | ✅ | 12,5 m par pixel, 3 m autour de l'aérodrome |
| Mipmaps + anisotrope ×8 | ✅ | pas de scintillement au loin |
| Compression GPU BC1 (encodeur maison) | ✅ | +12 % d'images/s, −270 Mo, à-coup max 30 ms contre 86 ms |
| Photos en streaming + pyramide + cache LRU | ✅ | mémoire indépendante de la taille de la carte (principe) ; Pilat 989 Mo |
| Bâti 3D (BD TOPO) | ✅ | 56 897 bâtiments, +275 Mo, −5 % d'images/s dans la zone la plus dense |
| **Coutures entre niveaux de détail** | 🟡 | atténuées le 22/11 (texels calés sur les bords : même couleur sur l'arête commune d'un même niveau) ; reste la différence de netteté entre deux niveaux : texture virtuelle unique |
| **Résolution de près** | 🟡 | 3 m par pixel autour de l'aérodrome seulement ; le reste à 12,5 m |
| **Forêts, eau, routes en 3D** | ❌ | seulement dans la photo |
| **Textures de façade, toits en pente** | ❌ | toits plats, couleur par hachage |

## 2. Codec de carte
- **Fait** : FGT1 **codec 2** (prédiction plane + codeur par intervalles à contextes) : relief **×9,7 à ×16,4** plus petit que le BIL selon l'erreur tolérée (5 à 25 cm), mesuré sur 40 tuiles réelles, soit 30 % de mieux que le codec 1 (×6,6 à ×11,5). BC1 pour les textures (GPU).
- **Fait** : FGT1 **codec 3** (même codeur à contextes, prédiction plane en boucle fermée, résidu quantifié, perte **bornée et mesurée**) : **×21,8** à ε = 0,5 m, ×16,4 à 0,25 m, ×29,9 à 1 m (40 tuiles réelles, contre le BIL f32). Le ×20 est donc atteint, **au prix d'une perte de 0,5 m**, donc pour les tuiles lointaines seulement (reste à brancher : choix du codec selon la distance). Ancien constat : ×16,4 sans perte (codec 2).
- ~~Objectif ×20 non atteint~~ *(atteint avec perte bornée, voir ci-dessus)*. Pistes restantes, par gain attendu : (1) ~~codeur arithmétique à contexte~~ *(fait : codec 2)* ; (2) transformée en ondelettes (CDF 5/3) avec quantification bornée, adaptée aux grands relieffs lisses (gain ×2 à ×4 attendu sur la plaine, non mesuré) ; (3) stocker la pyramide de réductions sur disque pour ne jamais décoder la pleine résolution au loin.
- **Photos** : le JPEG de l'IGN est déjà à ≈ 0,3 bit/pixel ; un recodage maison n'apporterait que peu. Le vrai gain disque est ailleurs : ne télécharger que la zone volée.

## 3. Textures virtuelles et grande carte
Aujourd'hui une texture est fabriquée **par morceau de terrain** à partir des photos décodées à la demande. Pour une carte de la taille de la France :
1. **Pyramide de tuiles sur disque** (z/x/y, 256² en BC1 ou ASTC), générée hors ligne depuis les sources ;
2. **table de pages** (virtual texture) : une grande texture « atlas » en mémoire graphique, plus une table qui dit quelle tuile est résidente où ; le terrain échantillonne l'atlas, plus de texture par morceau (supprime les coutures) ;
3. **retour de visibilité** (quelles tuiles voit-on ?) puis chargement asynchrone prioritaire par distance, éviction LRU, budget mémoire fixe ;
4. **sources** : tuilage IGN complet (WMTS) à la demande, avec cache disque.
Prérequis déjà posés : cache LRU, niveaux de réduction, décodage hors fil de rendu, BC1.

## 4. Nuages volumétriques
- **État** : cumulus par défaut = amas de sphères lissées (256 au plus), placés d'après les thermiques ; lisibles, pas volumétriques. **Essai volumétrique disponible : `--nuages-vol`** (22/11/2026) : un proxy sphérique par nuage et un lancer de rayons WESL (`cloud_vol.wesl`) dans une ellipsoïde de densité (bruit fractal à 3 octaves, base plate, ombre vers le soleil en 3 échantillons, brume de distance). **Mesure** (même scène, Roblox en parallèle) : sphères 93 i/s, volumétrique 66 i/s à 20 pas puis 61 i/s à 12 pas (grain sur les bords) : **+40 % de coût et rendu moins défini** que les sphères : la technologie fonctionne, le réglage reste à faire (pas d'ombrage adaptatif, pas de reconstruction temporelle, pas de nuage proche traversé). Hors défaut tant que le rapport qualité/coût n'est pas meilleur.
- **Objectif** : lancer de rayons dans un volume de densité (bruit de Worley-Perlin), éclairage par diffusion simple vers le soleil, résolution réduite avec reconstruction temporelle pour tenir sur l'iGPU.
- **Pistes** : (a) volumes de brouillard intégrés à Bevy (`FogVolume` + texture 3D de densité), mais ils demandent des ombres de lumière directionnelle (coût) ; (b) passe de post-traitement WGSL maison sur un buffer à demi-résolution ; (c) imposteurs (sprites éclairés) pour les nuages lointains. **Non commencé** : exige des essais visuels et des mesures sur l'iGPU avant tout choix.

## 5. Performances : éléments majeurs
Mesuré (portable, Roblox en parallèle donc relatif) : la scène complète (relief, photos BC1, bâti 4,5 km, ciel, planeur) tourne à 105-115 i/s à 720p, p99 ≈ 16-18 ms. Leviers par ordre de gain probable, à confirmer par mesure :
1. **Bâti** : fusionner par cellule → déjà fait ; ajouter LOD (toits seuls au loin, fondu d'apparition), instancier les formes répétées ;
2. **Terrain** : maillages par morceau (65² sommets) → grille partagée déplacée par une texture de hauteurs sur GPU (clipmaps), géomorphing, culling par morceau ;
3. **Nuages** : une seule passe volumétrique à résolution réduite plutôt que 256 maillages ;
4. **Ombres** : désactivées aujourd'hui ; cascades à 2 niveaux à étudier ;
5. **Protocole** : refaire tous les bancs **machine libre** (Roblox fermé), mesurer la mémoire graphique, ajouter un profil `release`.

## 6. Ordre proposé
1. Mesures machine libre + profil release (1 h, débloque les décisions).
2. Texture virtuelle avec table de pages (supprime les coutures, ouvre la grande carte).
3. Codec 2 du relief (arithmétique à contexte) puis ondelettes.
4. Nuages volumétriques (après essais sur l'iGPU).
5. LOD du bâti, clipmaps du terrain.
6. Forêts, eau, textures de façade.

## 7. Vision de Mathis (22/11/2026) : au-delà du vol solo
*Demandes exprimées en cours de travail ; pas encore réalisées sauf mention.*

### 7.1 Sons de variomètre fidèles, par planeur
- **Constat** : certains planeurs ont un variomètre électrique **sonore**, d'autres seulement des instruments à aiguille. Le son doit donc être une **option du planeur** (instrument présent ou non, type d'instrument).
- **Fait** : un variomètre sonore générique (bips en montée, son grave en descente forte), non écouté, lois de réglage inventées (`fg-avionique::audio`).
- **Fait (22/11)** : profils `--vario generique|xcsoar|aucun`. **XCSoar** : valeurs lues dans son code source ([`VarioSettings.cpp`](https://raw.githubusercontent.com/XCSoar/XCSoar/master/src/Audio/VarioSettings.cpp), [`VarioSynthesiser.cpp`](https://raw.githubusercontent.com/XCSoar/XCSoar/master/src/Audio/VarioSynthesiser.cpp)) : 200 / 500 / 1 500 Hz à −5 / 0 / +5 m/s, période de bip 600 ms (0 m/s) à 150 ms (+5 m/s), audible aux 2/3, descente continue, sinusoïde. **Trous** (aucune valeur numérique publique lue) : LXNAV (modes Linear / Digital, dead band SC ±1 m/s, fréquences non données), Naviter Oudie, Cambridge, Winter, Borgelt, Zander, Air Avionics, ClearNav, Flarm ; aucune mesure spectrale publiée ; aucune liste de planeurs équipés. **À faire** : relever des enregistrements réels (pilotes du club) pour chaque instrument courant et analyser leur spectre ; profil par planeur dans sa configuration ; son de vitesse à voler.
- **À faire** : profils par instrument dans la configuration du planeur ; écoute et comparaison avec des enregistrements réels fournis par des pilotes (analyse spectrale) ; son de vitesse à voler ; sons d'alerte (décrochage, survitesse, train).

### 7.2 Apprendre le remorquage, **y compris depuis l'avion remorqueur**
- **But** : le simulateur sert aussi à former les **pilotes remorqueurs** (visibilité du planeur derrière, tension du câble, décollage, virages, largage, pannes) et les pilotes de planeur.
- **Déjà là** : remorqueurs à IA sourcés (8 types), câble, faible maillon, largage, panne moteur du remorqueur, décollage au sol, cap de piste.
- **Fait (22/11)** : `--remorqueur-pilote` : le joueur vire et largue depuis le remorqueur (cinématique), le planeur à IA le suit (rejeu schéma 11, test de virage de 72°). **À faire** : (1) **poste de pilotage du remorqueur** : *cœur dynamique fait (22/11)* : commandes `tug_throttle` et `tug_pitch` (rejeu schéma 12), vitesse qui réagit à la poussée, à la traînée au poids apparent, à la traction du câble et à la pente, décrochage de repli ; **branché au clavier du client** (W/S tangage, U/J gaz) ; taux de virage porté à 0,15 rad/s (≈ 24°) : perte de montée en virage serré mesurée **0,08 m/s** (0,03 m/s à 0,10 rad/s), le seuil visé de 0,3 m/s reste **non atteint** (il était une estimation non sourcée ; le remorqueur seul à 0,18 rad/s perd 0,42 m/s) ; reste : 6 ddl complet, volets, visibilité réelle du planeur, tension ressentie ; *rétroviseur fait (30/11)* : vue avant depuis le poste du pilote et incrustation arrière sur le planeur (vrai miroir depuis le 30/11 : rendu vers une texture, `flip_x` en interface ; remorqueur masqué dans sa vue) ; (2) **équipage au sol** animé : *premier jet fait (22/11)* : coureur d'aile et signaleur procéduraux (`crew_view.rs`) ; reste : mécano, gestes réglementaires (signaux de décollage, « tendre le câble », « tout droit »), interactions ; (3) **scénarios de formation** et exercices notés (position haute/basse, virages, largage manqué, câble mou, rupture) ; (4) **mode instructeur** : pannes déclenchées à distance (déjà prévu côté difficulté « Instructeur »).
- **Fait (30/11)** : **notation et scénarios de formation du pilote remorqueur**, dans `fg-sim::training` (testable sans fenêtre, le cœur n'est pas touché). `TowTrainer::observe(&Snapshot, dt)` mesure pas à pas la tension du câble (max, temps au-dessus de 60 % puis 90 % du faible maillon, passages en câble mou, à-coups), la régularité de la montée et de la vitesse, les virages (taux, inclinaison, brutalité), la position du planeur vu du remorqueur (haute, basse, dans l'axe, gauche, droite, durée dans chaque zone) et le largage (propre, automatique, rupture du faible maillon, hauteur). `TowReport` en tire une **note de 0 à 100** et des remarques en français triées par gravité, avec l'avertissement « outil d'entraînement, pas une évaluation officielle ». Six scénarios (`TrainingScenario` : standard, vent de travers, turbulence, rupture du faible maillon, largage prématuré du planeur, câble mou) composés avec `Scenario::remorque()`, `Conditions`, `TowSetup` et `Difficulty`, un test d'intégration par scénario (`crates/fg-sim/tests/training.rs`, rapport déterministe, note dans [0, 100], standard ≥ 80, virage brutal moins bien noté). **Tous les seuils sont des valeurs d'essai NON VÉRIFIÉES** : voir `docs/recherche/17-formation-remorquage.md`, qui liste aussi les questions à poser aux instructeurs de Corbas.
- **À faire (formation)** : valider les seuils avec les instructeurs ; brancher la notation au client `--remorqueur-pilote` (affichage du rapport en fin de séance, rejeu d'une séance) ; pannes du cœur qui manquent aux scénarios (rupture du faible maillon à un instant donné, vraie panne de câble mou, planeur à IA qui largue par erreur : aujourd'hui remplacées par un faible maillon réduit dans la turbulence, une baisse de gaz scriptée et une commande de largage scriptée) ; vitesse **air** du remorqueur (l'IA régule sa vitesse sol et ignore le vent) ; position du planeur mesurée au crochet et par rapport au sillage réel ; notation de la réaction du remorqueur après un largage ou une rupture (dégagement) ; mode instructeur qui déclenche les pannes à distance.
- **Besoin de Mathis et du club** : procédures réelles du club de Corbas (signaux, vitesses, longueur de câble, check-lists), photos de l'équipage et de la piste.

### 7.3 Jeu en réseau (LAN)
- **But** : deux pilotes dans la même simulation : **l'un dans le remorqueur, l'autre dans le planeur**, puis d'autres planeurs ; plus tard, deux sièges dans un **même planeur biplace**.
- **Atouts de l'architecture** : cœur déterministe à pas fixe de 240 Hz, entrées rejouables (le rejeu exact existe, schéma 10), instantanés versionnés.
- **Pistes** : modèle à serveur autoritaire sur le réseau local (le cœur tourne chez l'hôte, les clients envoient leurs commandes et reçoivent des instantanés interpolés), ou verrouillage des pas (*lockstep*) grâce au déterminisme ; câble de remorquage = ressource partagée entre deux simulations (la force du câble doit être calculée à un seul endroit).
- **Fait (22/11)** : [ADR 0006](decisions/0006-reseau-lan.md) **proposé** : hôte autoritaire en UDP, rôles planeur / remorqueur / spectateur, IA de remplissage, 6 étapes testables. **À faire** : tout le code (le prérequis cœur : plusieurs appareils dans `Sim`, remorqueur 6 ddl).

## 8. Audit des performances (22/11/2026) : où vont les millisecondes
*Outil : `fg-rendu --bench 25 --profil` (profil `dev`, scène dense de Corbas, 720p, relief + photos BC1 + bâti 4,5 km + ciel). **Roblox tournait en parallèle** : valeurs absolues pessimistes, comparaisons relatives valables.*

| Mesure | Valeur |
|---|---|
| CPU du fil principal (tous systèmes du client) | **< 1 ms par image** : nuages 0,30, bâti 0,25, terrain 0,14, simulation 0,09, HUD 0,03 |
| CPU des tâches de fond (fabrication des morceaux de terrain) | 3,1 ms par image cumulés (40 ms par morceau, sur d'autres cœurs) |
| CPU d'encodage des passes de rendu | < 0,2 ms |
| GPU, passe opaque 3D | **7,6 ms** avant optimisation (total GPU mesuré 8,1 ms) ; clustering 0,20 ; upscaling 0,14 ; UI 0,05 |
| Dépendance à la résolution (passe opaque) | 2,6 ms (360p), 7,6 ms (720p), 12,6 ms (1080p) : **limité par les pixels** |
| Fragments exécutés | **3,84 millions pour 0,92 million de pixels : surdessin ×4,2** |
| Triangles après culling | 632 000 avant, 485 000 après (scène dense), 347 000 (vers le Pilat) |

**Essais et décisions**
| Essai | Résultat | Décision |
|---|---|---|
| Terrain sans éclairage PBR (`unlit`) | passe opaque 7,0 → 4,4 ms (−37 %) | **adopté** avec l'éclairage **cuit dans les sommets** (le soleil est fixe) : rendu quasi identique à l'œil ; `--sol-pbr` revient à l'ancien |
| Culling des faces arrière | 7,0 → 6,2 ms (−12 %) | non retenu seul (terrain en double face) |
| Passe de profondeur préalable | passe opaque 4,8 → 3,4 ms mais +1,7 ms de prépasse : **net négatif** (107 contre 120 i/s) | désactivée (`--prepass`) ; à reconsidérer avec 3 fois moins de triangles |
| Nuages (sphères) | aucun coût mesurable (119 contre 120 i/s) | rien à faire |
| Bâti | ≈ 0,4 ms GPU, 0,25 ms CPU | rien à faire |
| Maillage du terrain par niveau (64, 48, 40, 32, 24 mailles) | −23 % de triangles (dense), −45 % (Pilat), gain d'images/s modeste | **adopté** |

**Résultat net (même scène, Roblox en parallèle)** : 105 → 119 i/s, p99 16,5 → 12,6 ms ; passe opaque GPU 7,6 → 4,6 ms.

**Suspect écarté** : le post-traitement (correction tonale et dither) ne coûte que 0,4 ms (122 → 128 i/s en le coupant) : ce n'est pas l'écart. Suspects restants : thread de rendu (extraction et préparation de ~500 objets), présentation de la fenêtre, concurrence avec Roblox.

**Mesure machine libre (30/11/2026, Roblox fermé, profil `dev` optimisé)** : scène complète 720p **211 i/s** (4,73 ms, p99 5,74 ms), 1080p **169 i/s** (p99 7,68 ms), nuages volumétriques **191 i/s** (+0,5 ms, +11 %). Somme des passes GPU 3,26 ms à 720p, donc un écart de **1,5 ms** (et non 3,5 ms : le reste était la concurrence avec Roblox) qui tombe à 0,33 ms à 1080p quand le GPU limite : c'est un plancher CPU de rendu (extraction et mise en file de 228 morceaux et des cellules de bâtiments), non localisé plus finement sans Tracy. Le budget de 16,6 ms (60 i/s) est tenu avec 3,5 fois de marge : instancier les morceaux ou piloter l'élimination par le GPU ne se justifie pas **à ce stade**, ils restent des pistes si la carte ou la résolution grandissent.

**Ancien constat (avec Roblox)** : un écart d'environ 3,5 ms par image entre le temps GPU des passes mesurées (≈ 5 ms) et l'image (8,4 ms) ; le plancher du moteur sur cette machine, scène d'essai minimale, est ≈ 5,4 ms (184 i/s). L'écart restant n'est **pas localisé** (thread de rendu, présentation, concurrence avec Roblox ?) : à mesurer machine libre avec un profil `release` et un traceur (Tracy). Pistes : instancier ou fusionner les 230 morceaux de terrain, GPU-driven culling, résolution dynamique.

**Nuages volumétriques en vol** : l'artefact « se régénèrent » venait d'une graine de bruit tirée de la **position** du nuage (qui dérive avec le vent) ; elle est maintenant tirée de l'**identifiant** du nuage (rotation stable lue dans la matrice). À revérifier visuellement en vol réel.

## 10. Cap qualité (décisions de Mathis, 30/11/2026)
Plancher : 120 i/s en 720p, 60 en 1080p. Ordre : ombres cuites → détail du sol (shader, puis packs PBR niveau Unreal pour les textures de l'artiste, sol sur mesure sinon) → imposteurs d'arbres jusqu'à 5 km → nuages hybrides (volumétrique de près, imposteurs au loin) → LOD des bâtiments (toits, façades) → clipmaps → mode streamé IGN en ligne avec cache. **Soleil mobile** (lent) : recuisson progressive en tâche de fond. Jeu livrable : 20 Go visés, 40 Go au plus. **Fait** : cœur des ombres cuites (`fg_zone::shadow`), leur application à la texture du sol (niveau 0, recuites avec le soleil), position solaire (`fg_atmo::sun`), soleil mobile avec recuisson progressive du sol. **Détail fin du sol par shader fait** (`ground_detail.wesl`, sans texture, +0,2 ms après optimisation). **Anticrénelage et préréglages de qualité faits** (SMAA, FXAA, MSAA, TAA, CAS, `config/graphismes.txt`) ; **touche O faite** ; DLSS non compilé. **À faire** : packs PBR (normales, rugosité), menu principal et réglages, imposteurs, nuages hybrides, packs PBR.

## 9. Bilan des dix chantiers au 30/11/2026 (main = PR #62)

*Fait = fusionné dans `main`, fmt, clippy `-D warnings` et tests verts (417 tests), README et docs à jour. « Non atteint » dit ce qui manque.*

| # | Chantier | État | Ce qui est fait, ce qui ne l'est pas, et pourquoi |
|---|---|---|---|
| 1 | Codec 3 du relief | **Fait** | ×21,8 à 0,5 m, **×29,7 à 1 m** (132 tuiles réelles), `fgpack` + lecture `.fgt` (`--lyon data\mnt-fgt`). Mathis accepte 1 à 3 m d'erreur. Le BIL reste le défaut ; l'effet visuel de 1 à 2 m sur la pente n'est vu qu'à l'œil. |
| 2 | Remorqueur dynamique au clavier | **Fait, seuil non atteint** | W/S tangage, U/J gaz, virage 0,15 rad/s. La perte de montée en virage serré vaut 0,08 m/s, pas 0,3 : ce seuil était une estimation non sourcée. |
| 3 | Vrille | **Partiel** | Garde de non-régression (a') active sur les valeurs mesurées. Les seuils d'origine (|r| ≥ 1,0 ; descente ≤ 28 m/s) ne sont **pas atteints** (0,92 ; 28,8) et restent un test ignoré ; l'ASH 31 Mi n'a aucune mesure de vrille (interdite par son manuel). |
| 4 | Performance | **Fait** | Machine libre : **211 i/s à 720p**, 169 i/s à 1080p (scène complète). L'écart de 3,5 ms était surtout Roblox (1,5 ms restants, plancher CPU non localisé sans Tracy). Instancing, clipmaps, LOD des bâtiments avec fondu : **non faits**, non justifiés avec 3,5 fois de marge sur 60 i/s. |
| 5 | Textures virtuelles | **Partiel** | Pas de table de pages. À la place : couche de **photos à 0,5 m sur 6,4 km** (24 Mo), textures de 2048 px près de la piste (1 m par texel), 197 i/s, pic 1 190 Mo. Fondu de 60 m au bord du carré de détail (plus de marche brutale) ; au-delà, la couche large reprend. |
| 6 | Nuages volumétriques | **Partiel** | Régénérations corrigées (fondus, hystérésis, fantômes), vérifié sur capture, **pas éprouvé en vol prolongé par Mathis**. Volumétrique : +11 % (0,5 ms) sur machine libre. La définition visuelle n'est pas affinée. |
| 7 | Vario | **Partiel** | Profils LXNAV et Borgelt, son de vitesse à adopter (touche `K`), recherche sourcée. **Aucun son n'a été écouté**, fréquences LXNAV/Borgelt NON VÉRIFIÉES, Cambridge/Winter inaccessibles, profil par planeur **configurable** par fichier (`config/vario-par-planeur.txt`, lignes à fournir par le club : aucune affectation inventée). |
| 8 | Formation au remorquage | **Partiel** | Note 0-100 et remarques, 6 scénarios sélectionnables (`--formation`), vrai miroir (inversé), vue du poste du pilote. **Non fait** : 6 ddl complet et volets du remorqueur, tension ressentie, cockpit (modèles de Mathis), gestes réglementaires de l'équipage. Mode instructeur limité à deux événements (largage du planeur, baisse de gaz ; pas de rupture de câble ni de panne moteur à la demande : absentes du cœur). Seuils NON VÉRIFIÉS. |
| 9 | LAN | **Partiel** | Protocole, hôte autoritaire, client interpolé, essai réel sur **une seule machine** (60 états/s, RTT 8,5 ms). **Jamais essayé sur deux machines**, ni biplace, ni plusieurs planeurs ; pas de découverte des parties ; protocole v1 sans vitesse air ni nœuds du câble. |
| 10 | Forêts, eau, toits, façades | **Partiel** | **Arbres 3D** (BD TOPO, 1,2 km, coût nul). Eau : données chargées, **pas affichée** (la photo la montre déjà). Toits en pente et façades : pas de donnée de forme de toit dans la BD TOPO, pas de textures de façade. Maillage plus fin près des pistes : **non fait** (cellules de 32 m au niveau 0 pour une donnée de 25 m ; gain faible, à reprendre avec un relief plus fin). |

**Ce qui dépend de Mathis (rien ne bloque, mais ça débloque la suite)** : écouter les sons de vario et fournir de vrais enregistrements ; les procédures de Corbas (signaux, vitesses, câble, faible maillon) pour valider les seuils de notation ; un essai LAN sur deux ordinateurs ; ses modèles 3D (planeur, remorqueur, cockpit) ; une confirmation que 1 à 3 m d'erreur de relief reste « reconnaissable » à son goût sur la pente ; son opinion sur l'ADR 0006.

### Mesure de fin de séance : machine bridée, chiffres non retenus (30/11/2026)
Une dernière série de bancs, Roblox fermé mais **après plusieurs heures de compilations**, a donné des valeurs très dispersées pour une version identique : 126 i/s (720p), 84 i/s (1080p), puis, dans la même minute, 130 i/s puis **60 i/s sans la couche de détail**. Le processeur tournait à **1,2 GHz** (fréquence lue pendant la mesure) : la machine est bridée (chaleur ou plan d'alimentation). **Ces chiffres ne sont pas utilisables** et ne remplacent pas les mesures propres plus haut (211 i/s à 720p, 169 i/s à 1080p, 191 à 198 i/s avec la couche de détail), faites machine reposée. Le coût relatif de la couche de détail et du fondu ne peut donc pas être rétabli à ce moment-là. À refaire sur secteur, en mode performances, machine refroidie.
