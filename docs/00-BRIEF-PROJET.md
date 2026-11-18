# Brief du projet « flight-glider » (document commun)

*Version 0 — 18/11/2026. Les points marqués **[À CLARIFIER]** sont à demander au porteur du projet : poser les questions fait partie du travail.*

## 1. Vision
Créer **notre propre simulateur de vol à voile de nouvelle génération**, assez bon pour concurrencer **Condor 2 et Condor 3** (la référence actuelle des pilotes de compétition virtuelle) et les dépasser là où ils sont limités : fidélité de l'atmosphère (thermiques, pente, onde, convection), fidélité aérodynamique de chaque planeur, rendu et terrain modernes, outils de création (planeurs, scènes), multijoueur et compétition, VR.

Le porteur du projet est un pilote-joueur de Condor, ingénieur-amateur, qui construit déjà des jeux en Rust avec des agents IA (Claude, Codex, Gemini) comme force de développement. Le projet est **privé et d'abord personnel** ; l'ouverture commerciale ou open source n'est pas décidée **[À CLARIFIER]**.

## 2. Le planeur : un Avialsa A60 Fauconnet (hyper niche) — CORRECTION du 18/11
Le porteur a acheté un **Avialsa A60 Fauconnet** : monoplace français de 1960 (15 m d'envergure, 11,7 m², aile haute cantilever en bois et toile, fuselage en tubes d'acier soudés, aérofreins DFS, patin avant en frêne, roue centrale, 152 kg à vide, finesse ~29, chute mini ~0,58 m/s). Dérivé sous licence du Scheibe L-Spatz 55 ; ~170 exemplaires, dont ~47 encore immatriculés en 2019. Plans constructeur introuvables en ligne (liasse probablement au musée Espace Air Passion d'Angers) : voir `docs/sources/`.

**Il va le découper pour en faire le CŒUR D'UN POSTE DE PILOTAGE RÉEL (cockpit simulateur)** : timonerie d'origine conservée et instrumentée (capteurs à effet Hall + cartes Arduino/MobiFlight sur manche, palonnier, aérofreins, largage), retour d'efforts, vibrations (bass shakers), tableau de bord minimaliste, verrière démontable, écran ou casque VR. (Hypothèse à confirmer : on garde le fuselage/cockpit, pas les ailes.)

**Conséquence sur le projet — l'objectif n°1 :** un planeur aussi rare n'existe dans AUCUN simulateur et Condor ne permet pas de le créer facilement. Donc on **construit NOTRE propre logiciel de simulation**, avec l'ambition de faire un « Condor 50 fois mieux » : le Fauconnet en est le premier planeur phare (et le cockpit physique le banc d'essai), mais le logiciel doit être général (autres planeurs ajoutables par une méthode reproductible). Les pistes X-Plane/Plane Maker + sortie UDP (proposées dans `docs/sources/A60-plans-et-simulateur.md`) sont à considérer comme **prototype ou référence de validation**, pas comme le produit.

**[À CLARIFIER]** : on garde quoi du planeur (fuselage seul ?), le retour d'efforts voulu, le public (usage perso d'abord ? communauté vélivole ? clubs/écoles ?), l'état exact de la cellule, la possibilité de la voler/mesurer avant de la découper.

## 3. Ce que le porteur possède déjà
- **Habitude de Condor** : dossier d'installation avec traces de vol IGC, points de virage, pilotes. Sert de référence de ressenti et de format de données.
- **Un prototype Python de simulateur de vol à voile** (ASH 31 Mi, 21 m, trajet LFAS → LDRG) : polaire calée sur les chiffres du constructeur (finesse 56, chute mini 0,47 m/s), thermiques paraboliques, pente (composante du vent perpendiculaire à la crête), vents de vallée, transitions MacCready avec dauphin. Preuve que la physique de base est maîtrisée ; à remplacer par un vrai moteur.
- **Expérience Bevy / Rust** : un jeu complet en cours en cours avec ses propres versions modifiées de plusieurs crates Bevy (pbr, render, asset, light…), un index de code (Cortex) des crates Bevy, une file de tâches lourdes, des tests de performance.
- **Outils** : Rust 1.99 (cargo, rustc), Node 26, Python 3.13 (+ uv), **Blender 5.2**, ffmpeg, git/gh, **Cortex** (recherche de code), **Spectra** (pilotage d'un navigateur pour tester des interfaces), Java.
- **Machine** : PC portable Windows 11, **GPU NVIDIA RTX 3080 Laptop (8 Go de VRAM)**, 31 Go de RAM. La conception doit tourner correctement là-dessus.
- **Force de développement** : agents IA en hiérarchie (un orchestrateur, des orchestrateurs de lot, de nombreux exécutants) ; capacité de générer beaucoup de code, de tests, de scripts de données, d'assets via Blender.

## 4. Contraintes et préférences
- **Précisions du porteur (18/11, après les prompts 3 et 4) :** (1) viser une **conception de A à Z de toute la pile**, pensée pour pouvoir **un jour être vendue comme produit ou service** (donc licences de données, marques et code propres dès le départ) ; (2) la cible d'exécution est **Windows uniquement** (tous les PC seront sous Windows : Linux/Mac ne sont pas des objectifs) ; (3) **la VR n'est pas prioritaire** : d'abord un rendu écran **parfait** (fluidité, fidélité de vol, stabilité), la VR vient après ; (4) **Cadre : le projet « Gliderium » (nom provisoire proposé par ChatGPT, disponibilité de marque NON vérifiée) appartient à l'association étudiante IPSA Flight (Lyon)** : à clarifier par écrit avant tout code commun (propriété, licence, vente future) ; (5) premier jalon voulu : **carte de la région de Lyon avec les reliefs alentour** + **climatologie sur 30 ans** pour des thermiques/ascendances réalistes selon la saison ; le dépôt privé `AstroQuestStudio/SoaringEVO` (cœur Rust : polaire, atmosphère, IGC, FLARM/OGN) peut être réutilisé en option ; (6) deux chantiers parallèles : A = planeur(s) et cockpit parfaitement conçus, B = logiciel nettement supérieur à Condor 3.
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
