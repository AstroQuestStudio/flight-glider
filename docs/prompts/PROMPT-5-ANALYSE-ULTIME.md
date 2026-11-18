# PROMPT 5 — Analyse ultime : moteur, architecture et plan (mission commune)

*Lu par les analystes qui ont accès au dépôt (Fable 5.2, gpt-6.2-astra). Les analystes ChatGPT web reçoivent le même fond via `_agents/analyse-ultime/PACK-CONTEXTE.md` + un rôle.*

## Contexte
Simulateur de vol à voile nouvelle génération, **Windows uniquement**, projet de l'association IPSA Flight (Lyon), vendable un jour. Lis dans l'ordre : `docs/00-BRIEF-PROJET.md`, `docs/recherche/00-SYNTHESE.md`, `docs/decisions/0001-PROPOSITION-premiere-tranche-zone-lyon.md`, puis `docs/recherche/01` à `07`.

## Décisions du porteur (18/11)
- **Moteur : tout est permis** (Bevy, moteur maison sur wgpu, Godot, Unreal, Unity, hybride). Analyser **le Bevy modifié déjà utilisé sur Veystralis** : `C:/Users/trufa/Documents/Veystralis` (`Cargo.toml` section `[patch.crates-io]`, dossier `vendor/` avec bevy_pbr, bevy_render, bevy_asset, bevy_light, bevy_solari ; `vendor/LISEZMOI.md`). Index Cortex : projet `Veystralis` et projets `Bevy_*`. Étudier **comment font Condor, DCS World, X-Plane, MSFS, Aerofly FS, Silent Wings** (terrain, streaming, découplage physique/rendu, multithread, niveaux de qualité).
- **Objectif performance** : tourner sur la plupart des PC Windows (niveaux de qualité) tout en offrant une **très bonne qualité sur de bons PC**. Machine de référence du porteur : RTX 3080 Laptop 8 Go, 31 Go RAM.
- **Emprise** : à terme **la moitié de la France** (zone de Lyon et ses reliefs d'abord) : volumes de données, résolutions par distance, streaming, stockage sur disque.
- **Délai voulu par le porteur** : une première version montrable en **~1 semaine** avec agents IA (terrain + vol + thermiques de la zone). Dis honnêtement ce qui est réaliste en une semaine, en trois mois, en un an, et définis la plus grande tranche verticale crédible.
- **Atmosphère** : adaptée aux **données locales de chaque zone** (climatologie 30 ans par mois et heure), pour se rapprocher de la réalité zone par zone.
- **Planeurs** : n°1 ASH 31 Mi (configs 18/21 m, moteur) ; n°2 Goat 4 (plans en domaine public) ; le Fauconnet attend sa fiche de vol. Cockpits et planeurs : toujours **d'après des réalités et des images de référence**.
- **Assets** : matériaux/textures à télécharger sur Fab (vérifier les licences pour un produit commercial hors Unreal) ; l'IA d'images seulement pour textures, identité, interface, ambiances, jamais pour inventer un planeur ou un cockpit.
- **Équipe** : le porteur + agents IA, 1 à 2 personnes avec Claude pour le logiciel, une dizaine de personnes pour la physique.

## Livrable (≤ 300 lignes, français avec accents, sources+liens+dates, balises [Fait]/[Estimation]/[Hypothèse])
1. **Décision moteur** : tableau pondéré des options (y compris « notre Bevy modifié » vs moteur maison), recommandation unique, conditions de remise en cause, et ce que la démarche de Veystralis apporte ou coûte ici.
2. **Architecture complète de la pile** (de A à Z) : modules, interfaces, formats (planeur, zone, tâche, trace), précision numérique, découplage physique/rendu, réseau, outils/éditeur, cockpit matériel.
3. **Terrain et données à grande échelle** (moitié de la France) : pipeline, résolutions, volumes, streaming, tuiles, textures, végétation, licences commerciales.
4. **Atmosphère par zone** : comment passer de 30 ans de réanalyses à des thermiques/pentes/ondes locaux crédibles et validables.
5. **Modèle de vol** par étapes + validation chiffrée.
6. **Plan** : tranche d'une semaine, puis 3 mois, 1 an ; ce que font les agents, l'équipe de physique, les 1–2 développeurs ; critères de réussite mesurables ; les 20 premières actions.
7. **Avocat du diable** : 7 raisons d'échec et prévention ; questions ouvertes pour le porteur.
Écris le résultat dans le fichier indiqué par ta mission. Sortie finale ≤ 15 lignes + état.
