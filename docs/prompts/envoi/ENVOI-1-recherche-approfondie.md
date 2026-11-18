Tu es chargé d'une **recherche approfondie** (Deep Research) pour un projet de simulateur de vol à voile de nouvelle génération qui doit concurrencer Condor 2 et Condor 3. Le brief complet est joint plus bas. Ta mission : **cartographier l'état de l'art et les faits**, avec des sources.

Si une information te manque pour orienter la recherche (échelle du planeur à découper, public visé, budget, ouverture du code…), **pose-moi tes questions d'abord** ; je suis là pour en discuter et préciser. Sinon, pars du brief et signale tes hypothèses.

## À couvrir (chaque point : faits sourcés, liens, dates, niveau de confiance)
1. **Condor 2 et Condor 3** : fonctionnalités réelles, forces, limites connues, modèle économique, communauté, formats de fichiers (IGC, scènes, planeurs), points de frustration récurrents des pilotes (forums, avis). Ce qui manque et qu'on pourrait faire mieux.
2. **Autres simulateurs** pertinents (X-Plane et ses planeurs, MSFS, Aerofly FS, XCSoar comme outil de vol, simulateurs de compétition, projets open source de vol à voile) : ce qu'on peut apprendre.
3. **Physique du vol à voile** : modèles de thermiques et de convection utilisables en simulation, pente, onde ; méthodes de dynamique du vol (point masse, 6 ddl, éléments de pale, flexibilité) ; bibliothèques existantes (JSBSim, YASim, autres) ; aérodynamique de profils (XFLR5, AVL, XFOIL, bases de profils) ; calage d'un modèle sur la polaire et sur des traces IGC.
4. **Relever un vrai planeur** : méthodes de mesure de la géométrie (scan 3D, photogrammétrie), des profils d'aile, des masses et inerties, de la structure interne, des commandes ; précision atteignable ; matériel abordable ; ce qu'on perd ou gagne à découper.
5. **Terrain et scène** : sources de données ouvertes (modèles numériques de terrain, orthophotos, OSM, végétation) et **leurs licences** ; pipelines de streaming à grande échelle ; précision numérique (origine flottante, coordonnées).
6. **Moteurs et écosystème Rust** : Bevy (version actuelle, maturité du rendu, terrain, atmosphère, physique), crates utiles (physique, réseau, ciel, océan/eau, sérialisation), retours d'expérience de simulateurs ou grosses scènes en Bevy ; comparaison honnête avec wgpu maison, Godot, Unreal, Unity.
7. **Multijoueur et compétition** : architectures réseau adaptées au vol à voile, formats de tâches, interopérabilité (OGN, FLARM, SeeYou, XCSoar).
8. **Aspects juridiques** : marques, droits sur les données de terrain et d'imagerie, reproduction de planeurs réels (droits des constructeurs), usage des traces IGC.
9. **VR et périphériques** : casques, palonnier, manche ; ce que la communauté attend.

## Format de sortie
- Un **rapport structuré** avec résumé exécutif (15 lignes), puis une section par thème ci-dessus, un tableau comparatif quand c'est utile, **toutes les sources en liens**, et une section **« Ce que je n'ai pas pu établir »**.
- Termine par : **10 recommandations priorisées**, les **5 plus gros risques**, et les **questions qu'il faudrait trancher** avec moi.
- Distingue toujours *fait sourcé* / *estimation* / *hypothèse*.

---

# BRIEF DU PROJET

# Brief du projet « flight-glider » (document commun)

*Version 0 — 18/11/2026. Les points marqués **[À CLARIFIER]** sont à demander au porteur du projet : poser les questions fait partie du travail.*

## 1. Vision
Créer **notre propre simulateur de vol à voile de nouvelle génération**, assez bon pour concurrencer **Condor 2 et Condor 3** (la référence actuelle des pilotes de compétition virtuelle) et les dépasser là où ils sont limités : fidélité de l'atmosphère (thermiques, pente, onde, convection), fidélité aérodynamique de chaque planeur, rendu et terrain modernes, outils de création (planeurs, scènes), multijoueur et compétition, VR.

Le porteur du projet est un pilote-joueur de Condor, ingénieur-amateur, qui construit déjà des jeux en Rust avec des agents IA (Claude, Codex, Gemini) comme force de développement. Le projet est **privé et d'abord personnel** ; l'ouverture commerciale ou open source n'est pas décidée **[À CLARIFIER]**.

## 2. Le déclencheur : un vrai planeur à découper
Le porteur vient d'**acheter un planeur** qu'il va **découper** pour en relever la structure réelle (géométrie, profils, répartition des masses, structure interne, commandes) et nourrir un modèle fidèle. **[À CLARIFIER]** : échelle (modèle réduit ou grandeur nature ?), type et référence, état, matériaux (composite, bois-toile…), ce qu'il compte mesurer et avec quel matériel (scanner 3D, photogrammétrie, balance, gabarits), s'il peut le voler avant de le découper.

Idée directrice : **un planeur numérique issu de mesures réelles**, avec une méthode **reproductible** pour en ajouter d'autres (profils d'aile, polaire, inerties, flexibilité).

## 3. Ce que le porteur possède déjà
- **Habitude de Condor** : dossier d'installation avec traces de vol IGC, points de virage, pilotes. Sert de référence de ressenti et de format de données.
- **Un prototype Python de simulateur de vol à voile** (ASH 31 Mi, 21 m, trajet LFAS → LDRG) : polaire calée sur les chiffres du constructeur (finesse 56, chute mini 0,47 m/s), thermiques paraboliques, pente (composante du vent perpendiculaire à la crête), vents de vallée, transitions MacCready avec dauphin. Preuve que la physique de base est maîtrisée ; à remplacer par un vrai moteur.
- **Expérience Bevy / Rust** : un jeu complet en cours en cours avec ses propres versions modifiées de plusieurs crates Bevy (pbr, render, asset, light…), un index de code (Cortex) des crates Bevy, une file de tâches lourdes, des tests de performance.
- **Outils** : Rust 1.99 (cargo, rustc), Node 26, Python 3.13 (+ uv), **Blender 5.2**, ffmpeg, git/gh, **Cortex** (recherche de code), **Spectra** (pilotage d'un navigateur pour tester des interfaces), Java.
- **Machine** : PC portable Windows 11, **GPU NVIDIA RTX 3080 Laptop (8 Go de VRAM)**, 31 Go de RAM. La conception doit tourner correctement là-dessus.
- **Force de développement** : agents IA en hiérarchie (un orchestrateur, des orchestrateurs de lot, de nombreux exécutants) ; capacité de générer beaucoup de code, de tests, de scripts de données, d'assets via Blender.

## 4. Contraintes et préférences
- **Rust** de préférence ; **Bevy** envisagé mais **non imposé** : à comparer honnêtement avec d'autres voies (moteur maison minimal sur wgpu, Unreal, Godot, Unity…).
- La **physique** (aérodynamique, atmosphère) doit être **découplée du rendu**, déterministe, testable hors graphique, et **validée contre des vols réels** (traces IGC, polaires publiées).
- Qualité visuelle moderne mais **la sensation de vol et la météo passent avant l'esthétique**.
- Données de terrain et d'imagerie : **droits d'usage clairs** (open data, licences compatibles) ; on ne copie ni code, ni assets, ni contenu protégé de Condor.
- Budget : surtout du temps de calcul d'agents ; peu d'argent externe **[À CLARIFIER]**.
- Marque : ne pas utiliser le nom ou l'identité de Condor.

## 5. Questions ouvertes (à traiter pendant l'analyse)
1. **Positionnement** : qu'est-ce qui rendrait le simulateur *préférable* à Condor pour un pilote de compétition ? pour un débutant ? (physique, météo, terrain, multijoueur, VR, éditeur, modèle économique)
2. **Public cible** et modèle : usage perso, communauté, vente, abonnement, open source ?
3. **Physique du planeur** : quel niveau (point masse + polaire, 6 degrés de liberté, éléments de pale, flexibilité d'aile, CFD offline pour calibrer) ? comment calibrer à partir du planeur découpé et de vols réels ?
4. **Atmosphère** : modèle de thermiques et de convection crédible (cycle de vie, dérive, déclenchement par le sol et le soleil), pente, onde, cisaillement, turbulence ; météo réelle (prévisions) vs scénarios.
5. **Terrain et scène** : pipeline de données (MNT, orthophotos, OSM), échelle (pays/continent), streaming, détail au sol, végétation, aérodromes, **sans** violer de licence.
6. **Moteur et architecture** : Bevy vs alternatives ; modules ; réseau (multijoueur compétition, synchro) ; format de planeur ; scripts de moddabilité.
7. **Écosystème** : IGC, SeeYou, OGN/FLARM, XCSoar, formats de tâches de compétition ; interopérabilité.
8. **Plan** : un **MVP** convaincant (un planeur, une région, thermiques crédibles, vol agréable) en combien d'étapes ? Quel ordre pour réduire le risque (physique d'abord ?) ?
9. **Risques** : juridique (marques, données), techniques (précision numérique à grande échelle, streaming, réseau), humains.

## 6. Livrable attendu de chaque analyste
Un texte **structuré, sourcé, décisif** en français : constats, recommandation argumentée, alternatives écartées avec raison, risques, **prochaines actions concrètes** (les 10 premières), et la liste de ce qu'il faut **mesurer ou tester** pour trancher. Distinguer clairement **fait sourcé / estimation / hypothèse**.

Le porteur discutera ensuite avec l'analyste : **poser des questions est bienvenu, avant comme pendant la réponse.**
