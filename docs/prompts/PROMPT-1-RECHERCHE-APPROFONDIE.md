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

--- BRIEF DU PROJET (à coller ci-dessous : contenu de docs/00-BRIEF-PROJET.md) ---
