# Flight Glider Engine Next Gen — radar technologique
07/12/2026 · AstroQuestStudio · complément PR #230.
Objectif : France entière, ancien PC et rendu haut de gamme ; aucune dépendance au cloud ou à une IA payante pour jouer. Conserver Rust/Bevy et le cœur déterministe tant qu'une alternative ne prouve pas sa supériorité.

## Décisions prioritaires
1. P0 : correction câble-terrain, vent relatif fil de laine, vrai type d'appareil et pipeline source/rig. Ne pas sacrifier l'exactitude pour le visuel.
2. P0 : benchmark orthophotos, 228 lots historiques, 14 vs 4,6 ms avec/sans photos (mesures internes, non reproduites). Tester texture array par format/taille, atlas paginé et matériau partagé, avec marges mipmap, cache et uploads bornés. Ne pas prétendre avoir gagné 67 %.
3. P0 : exploiter les capacités de Bevy 0.20.1 avant fork ; le projet épingle Bevy, les extensions et versions des crates doivent être vérifiées.
4. P1 : qualité adaptative par budget frame et capacités matériel ; cockpit/instruments rendus nets ; fréquence physique indépendante du rendu.
5. P1 : France packagée, pas de RAM proportionnelle à la taille du monde. Rendu et collision peuvent avoir des LOD distincts mais partagent une référence géographique.
6. P1 : production offline gratuite après Tripo. Pas de dépendance à des outils IA en jeu.

## Radar : intégrer, expérimenter, ou écarter
Les liens sont des pistes à auditer et non des autorisations de copie. Les versions, fonctionnalités et licences des dépendances/poids doivent être vérifiées au commit retenu.
| Technologie / lien | Usage | Décision |
|---|---|---|
| https://bevy.org/news/bevy-0-20/ | CompressedImageSaver ctt BCn/ASTC et mipmaps automatiques | P0 : testé sur 0.20.1, pas de réimplémentation inutile |
| https://docs.rs/bevy/0.20.1/bevy/ | API épinglée, picking, animation, asset processing | P0 : vérifier features et support |
| https://github.com/cwfitzgerald/ctt | compression textures offline | via Bevy en premier |
| https://github.com/BinomialLLC/basis_universal | BasisU/KTX2 portable | comparer transcodage et BC natif |
| https://github.com/KhronosGroup/KTX-Software | fabrication/validation KTX2 | pipeline offline |
| https://github.com/zeux/meshoptimizer | vertex cache, overdraw, simplification | pipeline, préserver articulations |
| https://github.com/donmccurdy/glTF-Transform | optimisation glTF | vérifier prise en charge extensions Bevy |
| https://github.com/wolfpld/tracy | traces CPU et GPU | profilage, pas runtime obligatoire |
| https://github.com/baldurk/renderdoc | analyse passes/draw calls | développement |
| https://github.com/gfx-rs/wgpu | capacités GPU, timestamp queries | profilage et fallback |
| https://github.com/GPUOpen-Effects/FidelityFX-FSR | upscaling spatial | A/B CAS et résolution native, pas obligation GPU récente |
| https://github.com/avianphysics/avian | physique de contact Bevy | tester séparément props/câble ; pas de remplacement aérodynamique |
| https://github.com/JSBSim-Team/jsbsim | oracle de mécanique du vol | tests offline et données par modèle |
| https://web.mit.edu/drela/Public/web/xfoil/ | profils aérodynamiques | estimation offline, limites décrochage |
| https://web.mit.edu/drela/Public/web/avl/ | vortex lattice | dérivées et comparaison en régime adapté |
| https://openvsp.org/ | géométrie paramétrique | données et contrôle dimensions |
| https://gdal.org/ | COG, géodonnées, reprojection | preprocessing national |
| https://github.com/protomaps/PMTiles | cartes et index par plage | comparer .fgt existant, pas réécriture automatique |
| https://github.com/microsoft/TRELLIS.2 | génération 3D PBR MIT, matériel officiel NVIDIA 24 Go | offline/compute ponctuel, facultatif |
| https://github.com/VAST-AI-Research/TripoSR | génération image→3D MIT code + poids, ~6 Go VRAM défaut | priorité post-Tripo |
| https://github.com/VAST-AI-Research/TripoSG | génération shape | quarantaine juridique : NOTICE et sous-licences Tencent/BRIA à examiner |
| https://github.com/Tencent-Hunyuan/Hunyuan3D-2 | géométrie/textures | ne pas utiliser avant contrôle licence et territoire France/UE |
| https://github.com/ggml-org/whisper.cpp | STT local | option formation, hors boucle physique |
| https://github.com/OHF-Voice/piper1-gpl | synthèse vocale locale | audit GPL + voix distinctes ; WAV possible |
| https://github.com/alicevision/AliceVision | photogrammétrie | seulement vues multiples licites disponibles |
| https://github.com/graphdeco-inria/gaussian-splatting | référence recherche splats | étude uniquement ; licence et ressources avant usage |
| https://github.com/FlightGear/flightgear | modèles, XML animation et systèmes | ressources avec licences vérifiées, voir OPEN-ASSETS |
| https://github.com/XCSoar/XCSoar | avionique et protocoles | interopérabilité NMEA/IGC d'abord |
| https://www.blender.org/ | Python, Geometry Nodes, rig, baking, QA | source de vérité modélisation |
Sources publiques clés : Bevy 0.20 release et migration https://bevy.org/learn/migration-guides/0-19-to-0-20/ ; README TripoSR et TRELLIS.2 ci-dessus ; licences TripoSG https://github.com/VAST-AI-Research/TripoSG/blob/main/NOTICE et https://github.com/VAST-AI-Research/TripoSG/blob/main/triposg/LICENSE. Pas d'affirmation que toutes ces solutions fonctionnent déjà avec Flight Glider.

## Architecture performance
- Trois files de streaming bornées : acquisition/lecture -> décodage CPU -> uploads GPU sous quota par image. Annuler les demandes obsolètes, prioriser trajectoire/vitesse et proximité. Ne jamais bloquer le thread rendu.
- Terrain CDLOD actuel : mesurer vs clipmaps ; erreur projetée écran, skirts/stitching, morph LOD, cache de collision, tuiles parents en repli.
- Atlas/arrays par famille de textures, regroupement matériaux, instancing, culling frustum/distance, occlusion selon capacités. Éviter la multiplication de bind groups ; pas de bindless obligatoire sur anciens GPU.
- Textures : BC1 opaque, BC3/BC7 couleur-alpha selon qualité, BC5 normales, BC4 masques si support. Mipmaps, anisotropie mesurée, compression offline ; KTX2/Basis fallback si utile. Normal maps linéaires, couleur sRGB.
- Rendu : profils 30/60/120, résolution dynamique du décor, cockpit/UI natifs, ombres et nuages à budget, LOD et densité avec hystérésis. Si GPU supporté, comparer temporal et spatial ; préférer SMAA/AA légère quand TAA coûte trop.
- Animation : rig par appareil, matrices/pivots validés, IK 2 os pour mains/pieds, animation NPC par état, tick distant plus lent ; physique et opérations de sécurité simulées au pas de référence.
- Audio : pool de voix, sons loopables selon régime, HRTF facultatif et radio locale ; pas d'allocations audio. Stocker modèles de voix facultatifs en packs séparés.
- Aérologie : champ déterministe spatial et temporel, interpolation vent local, vortex analytiques et sillage validés ; pas de CFD lourde temps réel. Couplage réel des forces des deux aéronefs, test de conservation et stabilité.
- R&D facultative : terrain virtuellement texturé, meshlets, occlusion GPU, atmosphère LUT, splats décoratifs, ray tracing uniquement si intérêt mesuré et fallback. Ne pas lancer ces chantiers avant le profilage.

## Mesure et seuils
Scènes : Corbas sol avec cockpit, remorquage, Alpes en virage, survol urbain, trajet de streaming à froid, longue session, salon et double écran. Release, même seed, météo, résolution, cache, version GPU/driver. Au moins 5 passages et publier p50/p95/p99, max, FPS 1% low, RAM/VRAM, CPU/GPU, uploads, draw calls et temps froid/chaud. Cibles indicatives : 33,33 ms / 16,67 ms / 8,33 ms selon profil, non mesurées ici. Vérifier qualité cockpit et replay déterministe avant comparaison. Ne pas baisser les ticks physiques pour masquer une régression graphique.
## Gates
A : actifs licites et source reproductible. B : exactitude par type et scénario. C : preuve de branchement. D : A/B de performance. E : fallback matériel. F : aucune régression d'input/formation. G : audit de publication. Les R00–R23 s'ajoutent aux NG01–38, sans dupliquer l'implémentation : lier les PR aux deux IDs si pertinent.
