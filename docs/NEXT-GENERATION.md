# Flight Glider Next Generation
07/12/2026 — orientations de Mathis, responsable AstroQuestStudio.

**Gouvernance :** AstroQuestStudio développe et dirige Flight Glider. IPSA Flight est un utilisateur potentiel, au même titre que les autres associations, clubs, écoles et particuliers. Le projet vise une distribution intégralement open source, gratuite à envisager, sans exclusivité associative. Le fichier LICENSE actuel désigne IPSA Flight : cette divergence doit être corrigée après vérification des droits effectifs (contributions antérieures, éventuels accords). Ne pas effacer d'attributions ni déclarer un transfert non établi. Aucun changement de visibilité automatique.

![Architecture cible](images/ng-architecture.svg)

## Vision
Un simulateur français, du parking à l'analyse de vol, avec deux parcours : découverte/salon rapide, expert/formation. Aucun accès à des photos/relevés dédiés d'avions réels ; utiliser manuels, plans, modèles libres, documentation et images licites. Objectif France entière (métropole + DROM selon données), détails variables, hors ligne possible. Pas de revendication d'homologation ou de fidélité absolue non démontrée.

## Audit statique du commit 79c02fbf37f3ef8fdada30e6a3e9c520c1a3c93d
- fg-rendu/src/ac3d.rs : DG500 utilise DG101G ; Discus2c/ASH31 utilisent ASW20 ; ASK21 correspond ; WT9 commun aux remorqueurs. GliderAcMeshes regroupe body/trim/dark/canopy et redimensionne.
- fg-rendu/src/cockpit_view.rs : cockpit provisoire, échelles d'instruments non vérifiées ; fil de laine calculé via s.vel transformée sans soustraction explicite du vent.
- fg-vol/src/cable.rs : step ne reçoit aucun Ground, intégration sans collision, Vec alloué par sous-pas ; on_a accumulée seulement si attached, à corriger pour la corde restée côté remorqueur.
- fg-sim/src/tow.rs : start_on_ground câble tendu, 17 nœuds, réglages hypothétiques.
- fg-rendu/src/tow_view.rs : lignes gizmos colorées, WT9/repli procédural.
- fg-rendu/src/crew_view.rs : capsules/sphères, aile à 10 m latéral fixe, gestes à vérifier.
- fg-vol/src/tug.rs : IA principalement cinématique, pas de 6 DDL propre, dégagement prescrit.
- fg-sim/src/training.rs : seuils d'essai non validés, vitesse sol remorqueur, pas de sillage réel.
- TODO : orthophotos 228 lots et 14 vs 4,6 ms dans une mesure historique. Reprofiler à configuration identique avant d'optimiser.
Audit sans compilation, lecture visuelle de tous les modèles ni mesure matérielle indépendante.

## Aircraft SDK
Créer un pack par type et variante : aircraft.toml, références avec origine/incertitude, sources Blender, extérieur, cockpit(s), instruments, animations, polaires, systèmes, audio, LOD, licences, tests. Axes/units/CG documentés, références glTF nommées (hook, wingtip, control surfaces, camera, lever, instrument needle). Ne pas confondre modèle 3D et modèle de vol. Importer hiérarchies AC3D et animations XML si licites, pas seulement les maillages aplatis. Convertir hors ligne avec Blender Python, conserver sources et scripts. Cadrans vectoriels avec graduations vérifiées ; Tripo pour props ou ébauches, pas comme preuve dimensionnelle. Priorité ASK21, puis un biplace/monoplace supplémentaire ; 15–25 types à terme. Remorqueurs DR400/Rallye/WT9/Pawnee selon données et droits.

## Remorquage et cockpit
Machine à états côté fg-sim : parking -> roulage et mise en place -> câble libre -> connexion validée -> reprise du mou -> prêt -> roulage -> montée -> largage/rupture -> séparation -> retour. États interrompables ; gestes exacts et phraséologie configurables selon références validées. Le crochet s'ouvre via poignée physique et événement ; la main du personnage suit un ancrage, le coureur suit le vrai saumon. Checklists, verrière, harnais, trim, aérofreins, train, volets, batterie, instruments, PTT et radio ; souris/joystick/clavier produisent les mêmes événements. Pilotes 6 DDL couplés aux crochets, forces après séparation sur le côté restant, sillage et turbulence. Dégagement sûr avec profil local documenté, sans imposer de piqué universel.
Câble : contraintes unilatérales de traction, contact terrain et obstacles, frottement, masse, rupture, extrémités libres, rendu tressé ; bench masse-ressort vs XPBD si nécessaire. Fil : flux local relatif, mouvement et contact verrière, lecture stable en tous modes.

## Modes
Salon : vol express, aide à la conjugaison ailerons/palonnier, aide de stabilité/trim facultative, auto-remorquage facultatif, indicateurs, sessions courtes, reset opérateur, mode offline et manette. Expert : aucun assistant imposé, commandes complètes, instruments réels, formation et compétition. Académie : double commande, instructeur, replay, scénarios, erreurs contextualisées ; seuils non validés explicitement marqués. Les aides ne changent pas la physique de base, sont journalisées et séparées des scores experts.

## France et optimisation
IGN en source principale, licences par couche ; packs départementaux/régionaux versionnés, manifestes, checksums, caches disque, quota, LOD, préchargement directionnel, origine flottante et altitudes cohérentes. France grossière puis détail progressif, Corbas/Saint-Auban pour validation du pipeline, DROM avec projections adaptées. Les textures peuvent occuper des dizaines de Go sans charger tout en RAM.
Priorité : matériau commun orthophotos, instanciation arbres/bâtiments, atlas, culling, texture compressée KTX2/BC, préchauffage shaders, résolution dynamique décor, LOD et budgets VRAM. Pas de régression de lisibilité cockpit ou fréquence physique. Cibles indicatives à tester : UHD620 720p/30, Iris Xe 720p/60 puis 120, GTX1050Ti 1080p/60, RTX3080 1440p/120 ; non mesurées. Mesurer p50/p95/p99, RAM/VRAM, temps à froid, longue session, scènes identiques et cache documenté.
Menu : vol express, académie, hangar interactif, carte France, multijoueur, paramètres, accessibilité et FR/EN. Captures réelles, pas de fausses promesses graphiques.

## Livraison
Voir TODO.md NG-01 à NG-38, OPEN-ASSETS.md et NEXT-GENERATION-AGENTS.md. Aucun code de simulation n'est livré par cette PR documentaire.
