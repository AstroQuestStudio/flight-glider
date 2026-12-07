# Sprint Tripo — fin présumée le 13 décembre 2026
Confirmer dans le compte Tripo la date d'expiration, les crédits et l'accès après expiration. Aucun accès au compte ni génération effective dans cette PR. Utiliser les crédits disponibles sans achat supplémentaire ; finir les exports avant expiration. Priorité aux éléments coûteux à fabriquer à la main. Aucun modèle généré ne prouve l'exactitude aérodynamique.
## Ordre de production
| Lot | Cible flexible | Exemples |
|---|---:|---|
| A P0 | 8–15 | instructeur, pilote, aide de piste, visiteurs, variantes vêtements |
| B P0 | 10–15 | tracteur, voiture, golfette, véhicule maintenance |
| C P0 | 20–30 | chariot d'aile, barre de traction, cônes, extincteur, bidons, enrouleur, roues, cales |
| D P0 | 5–10 | remorques fermées de planeur, ouvertes, chariots |
| E P0 | 20–30 | siège, parachute, harnais, poignées, boutons, boîtiers ; graduations vectorielles séparées |
| F P1 | 10–20 | hangars, ateliers, mobilier, bâtiment club |
| G P1 | 10–15 | ébauches avions seulement si références licites et modèle exact non disponible |
| H P1 | 20–40 | déco, caisses, bancs, poubelles, panneaux génériques |
Total théorique 103–175, dépend des crédits, du temps et du taux de rejet. Favoriser A–E, puis F/H. Pour G, préférer modèles exacts FlightGear autorisés et plans constructeur ; ne pas utiliser Tripo comme substitut au rig.
## Gabarit de génération (original, non issu de Google)
Objet isolé, fond uni, vue orthographique ou trois-quarts claire, proportions plausibles, matériau réaliste, sans marque/texte, sans ombre au sol intégrée, une seule pièce principale. Pour humain : T/A-pose si possible, pieds et mains visibles. Pour instrument : générer corps/boîtier sans texte ni cadran, ajouter détails exacts via Blender/SVG. Pour avion : vues cohérentes d'une même variante, documentation des écarts. Ne pas téléverser une photo trouvée sur Google sans autorisation suffisante.
## Export / QA
Exporter GLB/OBJ/FBX si disponibles, textures PBR et version originale ; fichier source éditable après import Blender. Sauvegarder prompt, entrée et licence, date, modèle/service, version, paramètres, preuve abonnement et conditions de redistribution, auteur/attribution, SHA256. Ne pas versionner factures ou données privées dans repo public. Registre par asset ; statut approved/quarantine/rejected. Échelle mètres, origine/pivots, normales, UV, matériaux, faces dégénérées, silhouette, collision, LOD, texture et rig ; test Bevy. Éliminer doublons et formes incohérentes.
## Après Tripo : chaîne sans abonnement
- TripoSR (https://github.com/VAST-AI-Research/TripoSR) : README MIT pour code + poids, ~6 Go VRAM aux réglages par défaut. Premier essai sur NVIDIA 8 Go si disponible ; CPU possible selon configuration, pas de promesse de vitesse. Comparer 10 objets avec Tripo service (qualité, temps, triangles, UV, textures).
- TRELLIS.2 (https://github.com/microsoft/TRELLIS.2) : MIT code et modèle, recommandation matérielle officielle ≥24 Go NVIDIA. Ne pas supposer qu'une carte 8 Go suffit. Démo https://huggingface.co/spaces/microsoft/TRELLIS.2 selon quota/disponibilité, pas de garantie gratuite illimitée.
- TripoSG : MIT apparent mais NOTICE et composants sous licences distinctes ; ne pas retenir avant audit complet. Hunyuan3D-2/2.1 : restrictions contractuelles/territoriales à vérifier ; exclu par défaut en France tant que non résolu.
- Blender Python/Geometry Nodes : source de vérité, automatique et sans abonnement pour instruments, pièces géométriques, bâtiments, terrain, variantes et LOD. Codex/Claude écrivent scripts, pas besoin de générateur 3D à chaque modification.
- FlightGear, Poly Haven, ambientCG et autres assets ouverts approuvés : priorité sur génération quand qualité et licence satisfaisantes.
- Photogrammétrie seulement si photos multivues autorisées existent ; pas de campagne réelle présumée possible.
Pipeline : source approuvée -> génération facultative -> retopo Blender -> UV/bake -> rig -> LOD -> GLB/KTX2 -> validation automatique -> pack -> crédits. Garder les modèles IA hors du runtime du jeu.
