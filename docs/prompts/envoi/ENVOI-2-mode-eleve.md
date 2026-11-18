Tu es mon **architecte principal et stratège produit** pour un projet de simulateur de vol à voile de nouvelle génération qui doit concurrencer Condor 2 et Condor 3. Le brief complet est joint plus bas. Ta mission : **raisonner à fond et trancher** — produire une architecture et une feuille de route défendables, en challengeant mes hypothèses.

Avant de conclure, **pose-moi les questions qui changent vraiment tes recommandations** (planeur à découper : échelle, type ; public ; budget ; ouverture du code ; ambitions de compétition…). Je suis là pour discuter : n'hésite pas à revenir vers moi pendant ton raisonnement. Sinon, pars du brief et affiche clairement tes hypothèses.

## Ce que j'attends
1. **Positionnement** : une proposition de valeur nette (pourquoi un pilote quitterait Condor pour nous), et ce qu'on **ne** fera **pas** pour rester focalisés.
2. **Architecture** : découpage en modules (physique du planeur, atmosphère, terrain, rendu, réseau, éditeur/outils, données), interfaces entre eux, ce qui doit être **déterministe et testable sans graphique**, formats de données (planeur, scène, tâche), stratégie de précision numérique à grande échelle.
3. **Choix du moteur** : Bevy vs wgpu maison vs Godot vs Unreal vs Unity, avec **critères pondérés**, recommandation et **conditions de remise en cause**. Tiens compte de mon profil : Rust, Bevy déjà maîtrisé, développement massivement assisté par agents IA, GPU portable à 8 Go de VRAM.
4. **Modèle physique** : niveau de fidélité recommandé par étape (de point masse + polaire à éléments de pale avec flexibilité), méthode de **calibration** à partir du planeur découpé et de traces de vol réelles, et **protocole de validation** chiffré (quelles métriques, quels seuils).
5. **Atmosphère** : approche pour des thermiques, une pente et une onde crédibles et pilotables ; compromis réalisme / coût de calcul / jouabilité ; météo réelle ou scénarisée.
6. **Plan de réalisation** : MVP défini avec un **critère de réussite mesurable** ; jalons ordonnés pour réduire le risque (qu'est-ce qui peut tuer le projet et doit être prouvé en premier ?) ; **les 10 premières actions concrètes** ; ce que des agents IA peuvent faire seuls et ce qui demande mes mains (mesures, essais en vol, décisions).
7. **Revue critique** : joue l'avocat du diable — les 5 raisons les plus probables d'échec, et comment les prévenir.

## Format
Réponse en français, structurée, décisive (une recommandation par sujet, alternatives écartées avec la raison). Distingue *fait*, *estimation*, *hypothèse*. Donne des chiffres quand tu en as et dis d'où ils viennent. Si tu t'appuies sur des sources, cite-les.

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
