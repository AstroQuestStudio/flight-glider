# Bevy : PR ouvertes, tranche 2 (lignes 166 à 330 du relevé)

Date du relevé : 2026-11-30. Dépôt : `bevyengine/bevy`. Base de Bevy utilisée : 0.20.1 (épinglée).
Source : `bevy-prs.jsonl` (lignes 166 à 330, soit 165 PR), détails lus avec `gh pr view`.

Légende de pertinence : HAUTE, MOYENNE, FAIBLE, AUCUNE (d'après titre, étiquettes, puis description pour HAUTE et MOYENNE).

Point de méthode qui change la lecture : toutes ces PR sont **ouvertes** et visent `main` (la prochaine version, 0.21 en cours). Aucune n'est donc dans 0.20.1. Intégrer signifie soit reprendre le diff à la main sur 0.20.1, soit attendre 0.21. Les mentions « CONFLICTING » et « BLOCKED » ci-dessous proviennent de `gh` (`mergeStateStatus`) : CONFLICTING/DIRTY = conflits avec `main` ; BLOCKED = revue ou CI en attente ; CLEAN = fusion mécanique possible.

## 1. Tableau complet (165 PR)

| N° | Titre court | Pertinence |
|---|---|---|
| 26030 | Préserver les attributs quantifiés KHR_mesh_quantization sur GPU | MOYENNE |
| 26024 | Réorganiser les drapeaux de fonctionnalités de bevy_dev_tools | FAIBLE |
| 26019 | Avertir quand une caméra retonemappe des pixels déjà tonemappés | FAIBLE |
| 26015 | Android : recréation de l'activité (AndroidApp) | AUCUNE |
| 26005 | Texture de profondeur 2D configurable | FAIBLE |
| 25998 | Limites GPU en cache, conversion WASM | FAIBLE |
| 25997 | Exposer la fonctionnalité screenrecording | FAIBLE |
| 25978 | GpuBatchedMesh3d : instances écrites par GPU, dessinées via le pipeline matériau | HAUTE |
| 25975 | Composant lié à Mut | FAIBLE |
| 25956 | Ordre de dessin GPU trié et liaisons de matériau différées | MOYENNE |
| 25943 | tvOS traité comme iOS (cfg) | AUCUNE |
| 25939 | Comptage de pixels d'image en usize | FAIBLE |
| 25934 | Réduire les buffers de clustering GPU quand la charge baisse | MOYENNE |
| 25928 | Rastériser les faces arrière dans le rastériseur logiciel des meshlets | MOYENNE |
| 25925 | Erreurs de compilation pour cibles sans atomics complets | FAIBLE |
| 25922 | Mise à jour de tera (dépendance) | AUCUNE |
| 25912 | Corruption du canal alpha MSAA avec ClearColorConfig::None | MOYENNE |
| 25874 | Réécriture de la propagation des transforms (sans filtre Changed) | HAUTE |
| 25858 | Remplacer les schedules par des system sets | FAIBLE |
| 25817 | Solari : valeur de profondeur guide sur miroir | FAIBLE |
| 25794 | Autoriser la suppression des ressources | FAIBLE |
| 25784 | Exemple compute_mesh : finitions | FAIBLE |
| 25764 | Changement de RenderLayers sur une vue avec NoCpuCulling | MOYENNE |
| 25739 | Clé de pipeline morph et bind group incohérents | FAIBLE |
| 25737 | RectLight : panique/NaN si échelle nulle | FAIBLE |
| 25736 | Journal dupliqué sur Android | AUCUNE |
| 25708 | Retrier les éléments transparents retenus quand l'entité bouge | MOYENNE |
| 25702 | Rendre observables les événements de cycle de vie de fenêtre | FAIBLE |
| 25686 | Requêtes d'observateurs ergonomiques (SystemParam) | FAIBLE |
| 25676 | Annulation de « un espace de composition par pile de caméras » | FAIBLE |
| 25671 | Mise à jour de tera 2.3 | AUCUNE |
| 25664 | Chargement d'assets sans utiliser le type du chargement | FAIBLE |
| 25662 | Trait HitDataEvent | FAIBLE |
| 25660 | Plus de types enveloppés dans des wrappers wgpu | FAIBLE |
| 25650 | Observateurs conditionnels dans bsn! | FAIBLE |
| 25647 | OwnedDisplayHandle transmis à wgpu (Instance attentive au compositeur) | FAIBLE |
| 25631 | Documentation des dépendances Nix | AUCUNE |
| 25630 | Supprimer define_atomic_id, identifiants de ressources adossés à wgpu | FAIBLE |
| 25629 | Simplification de Column::swap_remove_unchecked | FAIBLE |
| 25628 | Suppression de composants sûre face aux paniques (abort) | FAIBLE |
| 25625 | Encoder UI, gizmos 2D et FXAA dans l'espace de composition | MOYENNE |
| 25580 | Responsabilité de last_trigger_id | FAIBLE |
| 25573 | Rendre UnsafeWorldCell::increment_trigger_id public | FAIBLE |
| 25568 | Plugin d'entrée pan_orbit_camera par picking | FAIBLE |
| 25567 | Rendre observables les événements de fenêtre | FAIBLE |
| 25553 | Despawn_with_all (théorie) | FAIBLE |
| 25549 | Échange du stockage et du buffer des gizmos | FAIBLE |
| 25528 | Migration de anisotropy vers Feathers | FAIBLE |
| 25527 | Refactorisation de examples/helpers/checkbox.rs | FAIBLE |
| 25521 | Migration de bounding_2d vers Feathers | FAIBLE |
| 25516 | CI expérimentale | AUCUNE |
| 25508 | Job CI : étiqueter les PR ouvertes en conflit | AUCUNE |
| 25505 | Case à cocher : pas de focus au clic | FAIBLE |
| 25496 | PluginGroupBuilder : replace et try_replace | FAIBLE |
| 25490 | ButtonInput plus robuste aux entrées fantômes | FAIBLE |
| 25472 | Métadonnées de couleurs primaires sur les images | FAIBLE |
| 25459 | Formateur wgslfmt (instantané) | AUCUNE |
| 25449 | Disposition flex-wrap de feathers_gallery | FAIBLE |
| 25436 | Migration de 3d_shapes vers Feathers | FAIBLE |
| 25431 | Migration de bloom_2d vers Feathers | FAIBLE |
| 25430 | SparseBufferVec non atomique | FAIBLE |
| 25425 | Ordre d'itération UiStack dans le layout UI | FAIBLE |
| 25399 | Code de conduite (« trolling ») | AUCUNE |
| 25396 | Coller sur wasm via l'événement paste | FAIBLE |
| 25369 | Normales et tangentes de Mesh2d | FAIBLE |
| 25368 | Angle extérieur dégénéré des spots | FAIBLE |
| 25355 | RFC : biais angulaire des rayons d'ombres de contact | MOYENNE |
| 25352 | ShaderModule asynchrone, infos de compilation | FAIBLE |
| 25346 | Migration de light_gizmos vers Feathers | FAIBLE |
| 25345 | MSAA combiné à l'OIT | MOYENNE |
| 25330 | Marquer les composants changés à la suppression d'un composant désactivant | FAIBLE |
| 25317 | Screen boxing (masquage du rapport d'aspect), ébauche | FAIBLE |
| 25309 | Jusqu'à 16 influences de skinning par sommet | FAIBLE |
| 25298 | WGPU_SETTINGS_PRIO avec trace_tracy (timestamps) | MOYENNE |
| 25293 | Remplacement des composants fixes | FAIBLE |
| 25289 | Layout UI extrait | FAIBLE |
| 25286 | Rendu FogVolume et lumière ambiante (synchro VolumetricFog) | HAUTE |
| 25281 | Résolution de modules (chemins target.*) | AUCUNE |
| 25279 | unsafe superflu de ErasedBundleTemplate::apply | FAIBLE |
| 25272 | Exigence de sûreté manquante | FAIBLE |
| 25271 | Exigence de sûreté sur le transfert | FAIBLE |
| 25266 | insert_by_ids avec itérateur court | FAIBLE |
| 25258 | post_process_write prend une référence mutable | FAIBLE |
| 25248 | Use-after-free dans TaskPool::scope lors d'un déroulement | FAIBLE |
| 25235 | bevy_gilrs ne panique plus sur une vibration inconnue | FAIBLE |
| 25226 | Info de la texture principale dans ViewTargetInfo, rendu sur toute la texture | MOYENNE |
| 25221 | Mise à jour de rodio, flag realtime sur Android | FAIBLE |
| 25218 | Mise à jour de lens_distortion.wgsl | FAIBLE |
| 25217 | Formule Homebrew (config_fast_builds) | AUCUNE |
| 25214 | Popover : flèche adaptative | FAIBLE |
| 25203 | Passe principale fusionnée (réglage) | MOYENNE |
| 25191 | UIVertexArena pour l'UI en mode retenu | FAIBLE |
| 25168 | Infobulles headless et implémentation Feathers | MOYENNE |
| 25158 | Hémiellipsoïde et ellipsoïde en gizmos 3D | FAIBLE |
| 25154 | Pressed en newtype bool (détection de changement) | FAIBLE |
| 25141 | LocalUiStack | FAIBLE |
| 25120 | Robustesse des normales et tangentes de maillage | FAIBLE |
| 25116 | Remplacement de ShaderType par const_shader_layout | FAIBLE |
| 25114 | Graphe de routes bevy_city | FAIBLE |
| 25077 | Passage par seuil alpha dans le picking UI | FAIBLE |
| 25067 | App::setup_non_send, dépréciation de insert_non_send | FAIBLE |
| 25054 | Turbofish dans les constructeurs bsn! | AUCUNE |
| 25033 | Exemple compute_mesh plus clair | FAIBLE |
| 25015 | Despawn des entités liées lors de l'application d'une scène | FAIBLE |
| 24992 | Profondeur filtrable (SSR et PCSS) | MOYENNE |
| 24965 | ImageNode avec atlas dans bsn | FAIBLE |
| 24963 | Suppression de la dépendance bevy_camera (world_serialization) | FAIBLE |
| 24961 | Documentation de post_process_write, exemple HDR | FAIBLE |
| 24954 | Décalcomanies groupées qui disparaissent en pente forte | HAUTE |
| 24932 | Fonction merge_scene | FAIBLE |
| 24930 | Réflexion pour les scènes | FAIBLE |
| 24920 | Plugins déclaratifs (graphe) | FAIBLE |
| 24910 | Filtrer les messages | FAIBLE |
| 24900 | Blocs if/else dans bsn! | FAIBLE |
| 24888 | Atmosphère : transmittance appliquée seulement dans l'atmosphère | FAIBLE |
| 24883 | Lancer de rayons primitif (ray casting) | FAIBLE |
| 24851 | Retrait du contournement de viewport WebGL2 | FAIBLE |
| 24849 | Primitive ellipsoïde | FAIBLE |
| 24800 | Packed Vals (UI) | FAIBLE |
| 24754 | Documentation de App::update() | AUCUNE |
| 24751 | AppExit::Error avec message optionnel | FAIBLE |
| 24675 | Fenêtre Windows : écran noir après redimensionnement (modes sans VSync) | MOYENNE |
| 24625 | Cartes d'ombres ponctuelles et spot par caméra | MOYENNE |
| 24623 | BindGroupEntry envoyé entre threads (prepare_mesh_view_bind_groups) | FAIBLE |
| 24616 | Encodage de l'angle de tangente (compression de maillage) | MOYENNE |
| 24593 | Composants requis ressuscités à tort | FAIBLE |
| 24585 | bevy_reflect : accès à Type depuis dyn PartialReflect | FAIBLE |
| 24552 | IOR paramètre la réflectance spéculaire des diélectriques | HAUTE |
| 24535 | Compression TBN en axe-angle | MOYENNE |
| 24522 | Carte d'environnement générée à la demande | MOYENNE |
| 24518 | bevy_reflect : callbacks d'enregistrement | FAIBLE |
| 24463 | Surface reconfigurée sur présentation « suboptimal » (Linux) | FAIBLE |
| 24452 | Mode de sortie caméra : blending alpha par défaut | MOYENNE |
| 24447 | Type SpectralColor | FAIBLE |
| 24437 | AnimationEventView et events_iter | FAIBLE |
| 24428 | Lumières monochromes (minimum viable) | FAIBLE |
| 24427 | Anticrénelage spéculaire (specular AA) optionnel | HAUTE |
| 24397 | Prise en charge de KHR_texture_basisu (bevy-gltf) | MOYENNE |
| 24394 | Formatage TOML avec Tombi | AUCUNE |
| 24393 | Suppression de composants sûre face aux paniques | FAIBLE |
| 24383 | bevy_reflect : infos génériques optionnelles | FAIBLE |
| 24351 | Composants de désactivation pilotés par état | FAIBLE |
| 24301 | Documentation Nix (Linux) | AUCUNE |
| 24280 | Taille, format et partage de la texture principale configurables | HAUTE |
| 24269 | Courbes de décroissance de la lumière | FAIBLE |
| 24233 | Fuzzing des macros bsn! | AUCUNE |
| 24218 | Delta temporel à la reprise après pause | FAIBLE |
| 24207 | Hook de chargement de texture pour les extensions glTF | MOYENNE |
| 24205 | previous_asset dans PrepareNextFrameAssets | FAIBLE |
| 24201 | Mouvement racine (root motion) | FAIBLE |
| 24140 | Paramètre Scratch | FAIBLE |
| 24102 | Plages d'entités (ComponentId non denses) | FAIBLE |
| 24091 | Glisser du gizmo de transformation (état obsolète) | FAIBLE |
| 24080 | SpinBox headless | MOYENNE |
| 24079 | Saisie numérique headless, NumberInput et RangedNumberInput | MOYENNE |
| 24071 | Toasts Feathers | FAIBLE |
| 24070 | Calcul précalculé des maths de shader (EffectStack) | FAIBLE |
| 24056 | Étiquettes et formats de Image en Cow et SmallVec | FAIBLE |
| 24012 | Macro remplaçant LoadTransformAndSave | FAIBLE |
| 24003 | Caractères latins accentués dans text_gizmos | FAIBLE |
| 23992 | AssetPath::path en CowArc<str> | FAIBLE |
| 23981 | bsn! : pas de panique sur un AssetPath invalide | FAIBLE |
| 23957 | WinitUserEvent::WakeUp (onglets navigateur en arrière-plan) | FAIBLE |
| 23929 | Shader de tilemap avec mipmaps | FAIBLE |
| 23925 | Filtrage RenderLayers pour les lumières | FAIBLE |

## 2. À intégrer ou à suivre (HAUTE et MOYENNE, de la plus utile à la moins utile)

Toutes ces PR ont été lues (description tronquée à environ 800 caractères, plus une suite pour #25934 et #25978). « Ampleur » = additions/suppressions et fichiers touchés.

### HAUTE

**#25978 : GpuBatchedMesh3d, instances écrites par GPU** (HAUTE)
- Apporte : un nouveau type d'entité dont les instances sont écrites par un compute shader, puis culling par vue, dessin avec n'importe quel `Material`, ombres, prepass et deferred, en un seul draw indirect par lot.
- État : ouverte, visant `main`, `MERGEABLE` mais `BLOCKED` (revue en attente). L'étiquette « S-Merge-Conflicts » peut être obsolète.
- Ampleur : +2314 / -291, 28 fichiers.
- Risque 0.20.1 : très élevé. Elle ajoute un chemin dans le préprocessing des maillages (`MeshInputUniform`). Reprise à la main, pas un simple cherry-pick.
- Pour nous : instanciation GPU de la végétation, des détails du sol et des centaines de maillages, avec culling et ombres natifs, au lieu de nos instances écrites à la main.

**#24280 : taille, format et partage de la texture principale configurables** (HAUTE, brouillon)
- Apporte : la texture principale suit la taille du viewport (et non celle de la cible) ; une relation caméra vers `ColorTarget` permet de la partager ou non. C'est la base du suréchantillonnage et de la résolution dynamique.
- État : brouillon, `CONFLICTING`. Scindée de #25226 (qui est aussi en conflit).
- Ampleur : +1424 / -989, 79 fichiers.
- Risque 0.20.1 : très élevé (changement d'API caméra et de cycle de rendu). À suivre, pas à intégrer.
- Pour nous : le suréchantillonnage (SSAA) et la résolution dynamique, utiles pour absorber la différence entre le portable (Iris Xe) et la carte dédiée.

**#24427 : anticrénelage spéculaire (specular AA) optionnel** (HAUTE)
- Apporte : atténuation géométrique du scintillement des reflets sur `StandardMaterial`, d'après Tokuyoshi et Kaplanyan (I3D 2019). Trois champs ajoutés, désactivé par défaut.
- État : `CONFLICTING`, +560 / -0, 6 fichiers.
- Risque 0.20.1 : faible à moyen. Ajout de champs sur `StandardMaterial` et modification du shader PBR. Les conflits sont mécaniques.
- Pour nous : réduit le scintillement des speculaires (verrière, peinture, sol humide) sans MSAA, et contribue à la qualité visuelle.

**#24954 : décalcomanies groupées qui disparaissent en pente forte** (HAUTE)
- Apporte : correctif d'un bug où, caméra inclinée vers le bas, les facteurs de clusters valaient l'infini (division par `ln(far/near) = 0`), donc plus aucune décalcomanie clusterisée. Les bornes `near`/`far` sont passées au shader directement.
- État : `CONFLICTING`, +15 / -19, 3 fichiers.
- Risque 0.20.1 : faible, petit diff.
- Pour nous : c'est exactement le cas du pilote qui regarde le sol en piqué. À reprendre tôt si on utilise des décalcomanies clusterisées.

**#25286 : synchronisation du brouillard volumétrique** (HAUTE)
- Apporte : `VolumetricFog` et les pipelines associés suivent le composant par `SyncComponent` (fin du `TODO`). Retirer `VolumetricFog` désactive bien le brouillard (corrige #25284). Le titre parle de « lumière ambiante », mais le corps décrit surtout cette synchronisation.
- État : `CONFLICTING`, +14 / -17, 3 fichiers.
- Risque 0.20.1 : faible.
- Pour nous : brouillard et atmosphère volumétriques. Petit correctif, utile si l'on active `VolumetricFog` par caméra.

**#24552 : IOR paramètre la réflectance des diélectriques** (HAUTE)
- Apporte : F0 des diélectriques dérivé de `ior`, au lieu du champ `reflectance` séparé. Conforme à la documentation Filament et à KHR_materials_ior.
- État : `CONFLICTING`, +196 / -154, 29 fichiers.
- Risque 0.20.1 : moyen. Change l'API de `StandardMaterial` (migration nécessaire).
- Pour nous : matériaux PBR réalistes (vernis, composites, verre) avec des paramètres physiquement cohérents.

**#25874 : propagation des transforms sans filtre Changed** (HAUTE)
- Apporte : les systèmes de propagation partagent leur propre tick de changement et leur lecteur de suppressions, au lieu que chaque instance réagisse au même changement.
- État : `CONFLICTING`, +274 / -53, 2 fichiers. Étiquettes « S-Needs-Benchmarking » et « S-Blocked ».
- Risque 0.20.1 : moyen. Touche le cœur ECS, et les auteurs demandent encore un benchmark.
- Pour nous : coût CPU de la hiérarchie des transforms (planeur, ~230 morceaux de terrain, maillages). Gain à mesurer avant intégration.

### MOYENNE

**#26030 : garder les attributs quantifiés (KHR_mesh_quantization)** (MOYENNE)
- Apporte : les attributs quantifiés restent compressés sur GPU, environ 20 octets par sommet au lieu de 48 (vraie économie de mémoire d'environ 2,4 fois). Activé par défaut.
- État : `MERGEABLE`, `CLEAN`, +1442 / -542, 18 fichiers. Dépend de #25954 (chargement KHR_mesh_quantization).
- Risque 0.20.1 : moyen à élevé (format des sommets, décodage CPU via `decoded_*`).
- Pour nous : utile seulement si nos glTF utilisent KHR_mesh_quantization. Gain mémoire pour les centaines de maillages du sol.

**#25956 : bogues de préprocessing GPU (ordre des transparents, liaisons de matériau)** (MOYENNE)
- Apporte : rétablit l'ordre de tri des transparents (la compaction atomique le détruisait), corrige les liaisons de matériau obsolètes après attente de textures, et un maillage qui disparaissait après retrait et ajout de `Mesh3d` (corrige #21739).
- État : `MERGEABLE`, `CLEAN`, +19 / -13, 4 fichiers. Lié à #25595 (corrigé séparément par #26095).
- Risque 0.20.1 : faible à moyen. Chaque instance triée reçoit son propre draw indirect, donc plus de draws (surcoût CPU possible).
- Pour nous : ordre correct des éléments transparents (verrière, effets) pendant le vol.

**#25934 : réduire les buffers de clustering GPU après un pic** (MOYENNE)
- Apporte : les buffers de clustering reviennent à une taille proportionnelle après un pic (sinon ils restent gonflés et coûtent 10 à 11 ms par image à vide). Mesuré sur Intel Arc 140V (Mesa, 1280x720, Bevy 0.19.1) : cadre de 7,0 ms de base, puis 100 000 `PointLight` puis suppression, RSS de 1 Go contre 320 Mo.
- État : `MERGEABLE`, `CLEAN`, +31 / -0, 1 fichier.
- Risque 0.20.1 : faible, petit diff. La mesure est faite sur une version antérieure.
- Pour nous : mesure directement utile sur la machine portable (Intel), mais nous n'avons pas de pic de lumières ponctuelles, donc gain réel faible.

**#24675 : fenêtre Windows, écran noir après redimensionnement en mode sans VSync** (MOYENNE)
- Apporte : sur Windows, en `Immediate`, `Mailbox` ou `AutoNoVsync`, la surface est d'abord reconfigurée en `Fifo` pour forcer la recréation de la swapchain DXGI (corrige #24657).
- État : `CONFLICTING`, +20 / -2, 1 fichier.
- Risque 0.20.1 : faible, petit correctif.
- Pour nous : la machine de développement et la cible sont sous Windows. Utile si l'on utilise un mode sans VSync.

**#24522 : carte d'environnement générée à la demande** (MOYENNE)
- Apporte : `GeneratedEnvironmentMapLight` ne reconvertit plus le cubemap à chaque image ; champ `regenerate` et composant de reprise tant que le filtrage n'a pas tourné.
- État : `CONFLICTING`, +114 / -22, 4 fichiers.
- Risque 0.20.1 : faible à moyen (cycle de vie des ressources, reprises).
- Pour nous : coût de l'éclairage IBL généré, seulement si l'on génère des cartes d'environnement.

**#25345 : MSAA combiné à l'OIT** (MOYENNE)
- Apporte : l'OIT et le MSAA fonctionnent ensemble (avant, Bevy paniquait), grâce à un masque de couverture par échantillon.
- État : `CONFLICTING`, +149 / -33, 10 fichiers. L'auteur l'a testé en portage sur Bevy 0.17.
- Risque 0.20.1 : moyen (pipeline de transparence).
- Pour nous : transparence (verrière, effets) et anticrénelage MSAA dans la même scène.

**#25708 : retrier les éléments transparents quand une entité bouge** (MOYENNE)
- Apporte : `DirtySortKeys` relance le tri des phases transparentes quand un `GlobalTransform` change (corrige #24826, introduit par #22966).
- État : `MERGEABLE`, `BLOCKED`, avec `CHANGES_REQUESTED`. +336 / -27, 6 fichiers.
- Risque 0.20.1 : moyen. Une revue demande des changements ; les tests ne couvrent que la position.
- Pour nous : ordre de dessin des objets transparents qui se déplacent (planeur en vol).

**#25764 : RenderLayers d'une vue et meshes NoCpuCulling** (MOYENNE)
- Apporte : un changement de `RenderLayers` sur une vue est pris en compte pour les maillages `NoCpuCulling` (culling GPU).
- État : `CONFLICTING`, +105 / -23, 5 fichiers. Suite de #25690.
- Risque 0.20.1 : moyen (dépend de #25690, non lu).
- Pour nous : plusieurs caméras et visibilité par couche (cockpit, vue externe), si l'on utilise le culling GPU.

**#25625 : encodage UI, gizmos 2D et FXAA dans l'espace de composition** (MOYENNE)
- Apporte : les couleurs de l'UI et des gizmos 2D sont encodées comme le reste (corrige des couleurs fausses) ; FXAA cesse de produire des NaN avec Oklab.
- État : `MERGEABLE`, `CLEAN`, +407 / -195, 39 fichiers.
- Risque 0.20.1 : élevé. Dépend de l'espace de composition (#25481), que #25676 vient d'annuler sur `main` : à vérifier avant toute reprise.
- Pour nous : FXAA et couleurs UI, seulement si l'on utilise l'espace de composition.

**#25355 : RFC, biais angulaire des ombres de contact** (MOYENNE, brouillon)
- Apporte : le rayon de l'ombre de contact est courbé vers la normale, pour éviter les fausses ombres sur les pentes raides.
- État : RFC, `MERGEABLE`, `BLOCKED`, +41 / -11, 3 fichiers. La description est signalée comme générée par IA (le code est écrit à la main).
- Risque 0.20.1 : faible en code, mais la conception n'est pas tranchée.
- Pour nous : ombres de contact sur le relief et les pentes du terrain.

**#24992 : profondeur filtrable pour SSR et PCSS** (MOYENNE)
- Apporte : vérifie si la profondeur est filtrable au lieu de se fier à `cfg(wasm)`, désactive PCSS sinon, remplace l'émulation linéaire par `textureGather`. Retire `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` des réglages par défaut.
- État : `CONFLICTING`, +88 / -50, 7 fichiers.
- Risque 0.20.1 : moyen. Le changement des réglages par défaut peut modifier le comportement sur Intel et sur carte dédiée.
- Pour nous : ombres douces PCSS et SSR. À tester sur les deux machines.

**#24625 : cartes d'ombres ponctuelles et spot par caméra** (MOYENNE)
- Apporte : option par caméra pour les cartes d'ombres des lumières ponctuelles et spot, héritant du comportement des couches. Corrige #23978 et débloque #23925.
- État : `CONFLICTING`, +926 / -209, 12 fichiers.
- Risque 0.20.1 : élevé (grosse diff).
- Pour nous : faible, car notre soleil est directionnel. À suivre seulement pour les intérieurs.

**#24616 : encodage de l'angle de tangente** (MOYENNE, alternative à #24535)
- Apporte : la tangente est encodée en angle snorm16 dans `position.w`, sans toucher à la normale ; plus précis selon l'auteur.
- État : `MERGEABLE`, `BLOCKED`, +350 / -30, 12 fichiers. Dépend de #24572 (non lu).
- Risque 0.20.1 : moyen (compression de maillage, dépendance non lue).
- Pour nous : mémoire de sommets. Choisir cette option ou #24535, pas les deux.

**#24535 : compression TBN en axe-angle** (MOYENNE, alternative à #24616)
- Apporte : TBN compressé en axe-angle, économie de 4 octets par sommet.
- État : `CONFLICTING`, +606 / -130, 13 fichiers.
- Risque 0.20.1 : moyen à élevé (diff important, format).
- Pour nous : même gain que #24616 avec un diff plus gros. Préférer #24616.

**#24452 : blending alpha par défaut en sortie de caméra** (MOYENNE)
- Apporte : `blend_state: None` désactive le blending ; le défaut reste l'alpha (comportement multi-caméras conservé). Corrige #24263.
- État : `MERGEABLE`, `BLOCKED`, +16 / -18, 3 fichiers. Changement de défaut, donc migration à prévoir.
- Risque 0.20.1 : faible.
- Pour nous : superposition de caméras (cockpit, écran partagé).

**#24397 : KHR_texture_basisu dans bevy-gltf** (MOYENNE)
- Apporte : les glTF avec textures Basis Universal sont chargeables (reprise de #24380).
- État : `CONFLICTING`, +312 / -6, 4 fichiers.
- Risque 0.20.1 : moyen (chargement d'images, indices de documents).
- Pour nous : textures compressées dans les glTF, si notre chaîne d'assets passe par Basis.

**#24207 : hook de chargement de texture pour les extensions glTF** (MOYENNE, brouillon)
- Apporte : un hook `on_texture_load` dans `GltfExtensionHandler`, avec chargeurs HDR et EXR pour les textures externes (corrige #21185).
- État : brouillon, `CONFLICTING`, +215 / -141, 4 fichiers.
- Risque 0.20.1 : moyen (API d'extension).
- Pour nous : extensions glTF personnalisées. À suivre.

**#24080 : SpinBox headless** (MOYENNE, brouillon)
- Apporte : widget SpinBox sans style (direction, boutons d'incrément et de décrément) et exemple `spinbox_months`.
- État : brouillon, `CONFLICTING`, +527 / -0, 5 fichiers.
- Risque 0.20.1 : moyen (widget nouveau, dépend de la saisie numérique).
- Pour nous : réglages numériques par paliers dans les menus.

**#24079 : saisie numérique headless (NumberInput, RangedNumberInput)** (MOYENNE, brouillon)
- Apporte : saisie numérique typée, sans style, avec un enrobage Feathers.
- État : brouillon, `CONFLICTING`, +1233 / -267, 6 fichiers. Feathers reste derrière la fonctionnalité `experimental_bevy_feathers`.
- Risque 0.20.1 : élevé (diff important, API expérimentale).
- Pour nous : saisie précise des réglages (vitesse, sensibilité), mais avec une API encore expérimentale.

**#25168 : infobulles headless et implémentation Feathers** (MOYENNE, priorité basse)
- Apporte : `TooltipPlugin` sans style (contenu automatique, délais, texte détaillé, événements).
- État : `CONFLICTING`, +1517 / -3, 10 fichiers. Phases 1 et 2 de #20601.
- Risque 0.20.1 : moyen (gros ajout).
- Pour nous : aides contextuelles dans les réglages.

**#25226 : ViewTargetInfo et rendu sur toute la texture principale** (MOYENNE)
- Apporte : la texture principale est rendue en entier par caméra, et sa taille, son format et son échantillonnage vont dans `ViewTargetInfo`. Corrige #22453 et #25608.
- État : `CONFLICTING`, +809 / -914, 73 fichiers. Scindée de #24280.
- Risque 0.20.1 : très élevé (refactor large).
- Pour nous : même objectif que #24280 (résolution dynamique, écran partagé), à suivre avec lui.

**#25203 : passe principale fusionnée (réglage)** (MOYENNE)
- Apporte : `main_merged_pass_2d` et `main_merged_pass_3d` fusionnent les passes principales (gain de performance, et MSAA transient possible plus tard). Le mode 3D est désactivé par défaut et incompatible avec `ScreenSpaceTransmission`.
- État : `CONFLICTING`, +606 / -85, 21 fichiers. Dépend de #25201 (non lu).
- Risque 0.20.1 : élevé (dépendance non lue, conflits).
- Pour nous : gain possible de bande passante sur l'iGPU ; à mesurer.

**#25298 : timestamps GPU avec trace_tracy et WGPU_SETTINGS_PRIO** (MOYENNE, outil)
- Apporte : active les timestamp queries avec `tracing-tracy`, pour profiler sur les limites WebGPU et WebGL2.
- État : `MERGEABLE`, `BLOCKED`, +24 / -2, 3 fichiers.
- Risque 0.20.1 : très faible.
- Pour nous : profilage Tracy et horodatages GPU sur la machine de développement.

**#25928 : faces arrière dans le rastériseur logiciel des meshlets** (MOYENNE)
- Apporte : les faces arrière ne disparaissent plus quand un cluster passe du rastériseur matériel au logiciel (géométrie ouverte).
- État : `MERGEABLE`, `CLEAN`, +14 / -5, 1 fichier.
- Risque 0.20.1 : faible.
- Pour nous : seulement si l'on utilise les meshlets (maillage virtuel).

**#25912 : canal alpha corrompu en MSAA hors écran (ClearColorConfig::None)** (MOYENNE)
- Apporte : correction de l'opération de chargement pour forcer un effacement transparent à la première image.
- État : `MERGEABLE`, `CLEAN`, +4 / -1, 1 fichier.
- Risque 0.20.1 : très faible.
- Pour nous : caméras hors écran (rétroviseur, miroir).

**#25317 : screen boxing (masquage du rapport d'aspect)** : FAIBLE, lu. Brouillon, il manque le scaling et l'auteur refuse les revues assistées par IA. Pas à suivre.

**#24102, #23957, #24463, #25998, #25352, #26019, #24888** : lus, reclassés FAIBLE. Les raisons sont dans le tableau. #25998 ne vaut que pour le web (WASM). #24463 concerne surtout Linux et Vulkan. #23957 concerne les onglets navigateur en arrière-plan. #24888 ne touche que les caméras hors atmosphère.

## 3. Conclusion : les 5 PR qui apporteraient le plus

1. **#25978** (GpuBatchedMesh3d) : instanciation GPU complète, le gain structurel le plus fort, mais diff de 2300 lignes et revue en attente. À suivre, reprise tardive.
2. **#24280** (texture principale configurable) : clé du suréchantillonnage et de la résolution dynamique. Brouillon, très risqué. À suivre avec #25226.
3. **#24427** (specular AA) : qualité visuelle, faible risque, option désactivée par défaut.
4. **#24954** (décalcomanies en pente forte) : bug qui touche directement le pilote qui regarde le sol. Petit diff, à reprendre tôt.
5. **#26030** (attributs quantifiés conservés) : mémoire de sommets divisée par environ 2,4 pour les glTF concernés. Diff moyen, état « CLEAN ».

Honorable mention : #25874 (propagation des transforms, ECS) et #25956 (bogues de tri des transparents), à mesurer ou à intégrer après validation sur 0.20.1.

Non lu : rien de HAUTE ou MOYENNE. Les PR de pertinence FAIBLE ou AUCUNE ne sont pas décrites.
