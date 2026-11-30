# Bevy : PR ouvertes, tranche 3 (lignes 331 à 495 de bevy-prs.jsonl)

Périmètre : 165 PR ouvertes de `bevyengine/bevy`, de la plus récente à la plus ancienne dans la tranche (créations du 2025-06-25 au 2026-04-19). Relevé du 2026-11-30.

Référence de version : Bevy 0.20.1 publiée le 2026-10-28 (vérifié via `gh release view`). Toutes les PR de cette tranche sont encore ouvertes à cette date : aucune n'est dans 0.20.1. Intégrer l'une d'elles sur 0.20.1 revient donc à un portage manuel. Le champ `mergeable` lu sur GitHub est calculé par rapport à la branche `main` actuelle, pas par rapport au tag 0.20.1.

Légende de pertinence : HAUTE, MOYENNE, FAIBLE, AUCUNE. Pertinence jugée d'après le titre, les étiquettes et, pour HAUTE et MOYENNE, la description de la PR.

Lecture : 21 PR ont été lues via `gh pr view` (titre, corps, ampleur, `mergeable`, `reviewDecision`). Les PR marquées FAIBLE ou AUCUNE n'ont été jugées que sur leur titre et leurs étiquettes, sauf indication contraire.

## 1. Tableau complet

| N° | Titre court | Pertinence |
|---|---|---|
| 23886 | Tâches terminées réveillent la boucle winit | FAIBLE |
| 23824 | Bloom : mips corrigés, passes inutiles sautées | MOYENNE |
| 23805 | Exemple Solari (raytracing) | FAIBLE |
| 23768 | Accès aux attachements de texture (ordering atomique) | FAIBLE |
| 23760 | Croissance géométrique des buffers de rendu | MOYENNE |
| 23741 | Exemple de texture space shading | FAIBLE |
| 23738 | Hooks d'entrée et de sortie de schedule | AUCUNE |
| 23730 | Dépréciation de `bevy_ui_widgets::observe` | FAIBLE |
| 23706 | Exemple feux tricolores (Bevy City) | FAIBLE |
| 23658 | Brouillon : invariant d'archétype (ECS) | FAIBLE |
| 23623 | `Bounded3d` compatible dyn | FAIBLE |
| 23588 | Fog volumétrique : artefacts de faces arrière | MOYENNE |
| 23586 | Support BSN fmt et outil CLI | AUCUNE |
| 23583 | Picking de maillage skinné | FAIBLE |
| 23539 | Producteur de transform concurrent | MOYENNE |
| 23522 | `AutoExposure` et `ColorGrading` avec `Tonemapping::None` | FAIBLE |
| 23505 | Sous-assets glTF référencés par nom | FAIBLE |
| 23486 | Limiteur d'images winit (brouillon) | FAIBLE |
| 23467 | `TextureAtlasBuilder` : textures non placées renvoyées | FAIBLE |
| 23445 | Variantes traitées retirées de `AssetSourceBuilder` | FAIBLE |
| 23424 | Attributs et index UI compacts | MOYENNE |
| 23416 | `HalfSpace` organisé, primitives 2D et 3D | FAIBLE |
| 23400 | `PointLight` en LTC | MOYENNE |
| 23377 | Contraintes sur `AppLabel` | FAIBLE |
| 23373 | `bevy_undo` (éditeur, brouillon) | AUCUNE |
| 23353 | Conversion de coordonnées glTF | FAIBLE |
| 23340 | Rejet des `scale_factor_override` invalides | FAIBLE |
| 23235 | `InheritableFont` enveloppe `TextFont` | FAIBLE |
| 23224 | Propagation de visibilité aware de `Disabled` | MOYENNE |
| 23204 | Compilateurs de shaders personnalisés (brouillon) | FAIBLE |
| 23137 | Index de variante d'enum dans `GetPath` | AUCUNE |
| 23132 | Extrusion des bords de l'atlas dynamique | FAIBLE |
| 23129 | Composants requis enregistrés par id (brouillon) | FAIBLE |
| 23056 | Padding de l'atlas de textures | FAIBLE |
| 22968 | Retirer les ressources des scènes | AUCUNE |
| 22964 | Gizmos rendus dès la frame demandée | FAIBLE |
| 22961 | Événements de cycle de vie `BeforeAdd` et `AfterRemove` | FAIBLE |
| 22939 | Assets comme entités (v0) | MOYENNE |
| 22896 | Chemin racine des lecteurs et écrivains d'assets | FAIBLE |
| 22890 | Bind groups de tonemapping préparés à l'avance | FAIBLE |
| 22855 | Label d'app pour `ExtractPlugin` (brouillon) | FAIBLE |
| 22818 | Composants mutuellement exclusifs | FAIBLE |
| 22721 | Réflexion optionnelle | FAIBLE |
| 22670 | `WorldQuery` initialisé avec `&World` | FAIBLE |
| 22599 | Résolution de chemins `AssetPath` par segments | FAIBLE |
| 22568 | Requête des échantillons MSAA supportés | HAUTE |
| 22557 | Priorités de transfert GPU des assets | HAUTE |
| 22538 | Déduplication `EntityRef` et `EntityMut` | FAIBLE |
| 22500 | Refonte `QueryData` et `QueryFilter` | FAIBLE |
| 22369 | Carte d'entités à la sauvegarde de scène | AUCUNE |
| 22316 | Exclusion par entité des passes de rendu (partie 1 sur 2) | MOYENNE |
| 22310 | Copie de buffer en moins (chargement WASM) | FAIBLE |
| 22284 | MeshPass v2 (pipelines de maillage personnalisés) | MOYENNE |
| 22272 | PCSS : ombres molles plus justes | MOYENNE |
| 22248 | `FloatOrd` avec `total_cmp` | AUCUNE |
| 22185 | Trait `ConditionalSendStream` | FAIBLE |
| 22046 | Réglages glTF pour le lecteur d'animations | FAIBLE |
| 21986 | `InfallibleMesh` (construction sans `unwrap`) | FAIBLE |
| 21977 | `run_if` avec conditions boxées | FAIBLE |
| 21955 | Denylist Mali : culling plutôt que preprocessing GPU | FAIBLE |
| 21933 | Documentation des commandes d'enfants | AUCUNE |
| 21929 | Ambiguïtés ignorées dans une ressource séparée | FAIBLE |
| 21922 | Documentation de `GridTrack::percent` | AUCUNE |
| 21920 | `AssetServer::get_path_ref` sans clonage (#10685) | FAIBLE |
| 21893 | Exécuter des `SystemSet` individuels | FAIBLE |
| 21890 | Sources d'assets ajoutables à l'exécution | FAIBLE |
| 21889 | Traitement d'assets un-vers-plusieurs | FAIBLE |
| 21873 | Crash de `bevy_dev_tools` | FAIBLE |
| 21843 | Constantes de repère `Dir3` | AUCUNE |
| 21839 | `DirectionalLight` opt-in pour la diffusion atmosphérique | HAUTE |
| 21812 | UI en espace monde | MOYENNE |
| 21811 | Paramètre `SystemRunner` | FAIBLE |
| 21772 | Dépréciation de l'upcasting en réflexion | AUCUNE |
| 21762 | Message d'erreur dans `parse_internal` | AUCUNE |
| 21756 | Tilemaps | FAIBLE |
| 21744 | Primitive d'accès ECS asynchrone | FAIBLE |
| 21714 | `parallaxed_uv` indépendant de `StandardMaterial` | MOYENNE |
| 21710 | Documentation de `run_if` chaîné | AUCUNE |
| 21709 | Documentation de `SystemState` | AUCUNE |
| 21707 | Documentation de `run_system_cached` | AUCUNE |
| 21680 | Cache LRU (brouillon) | FAIBLE |
| 21677 | Repli `Instant` sur aarch64 | FAIBLE |
| 21639 | Méthodes de relations dynamiques | AUCUNE |
| 21638 | Erreurs manquantes du crate `errors` | AUCUNE |
| 21637 | `SpawnableList` (plusieurs entités par itération) | FAIBLE |
| 21635 | Requêtes multi-sources (brouillon) | FAIBLE |
| 21607 | Requêtes non mises en cache | FAIBLE |
| 21588 | Accesseurs `try_get_*` | AUCUNE |
| 21535 | Comptage de références des polices (hooks) | FAIBLE |
| 21532 | Time 2.0 (brouillon) | FAIBLE |
| 21513 | Feature `wordvec` pour les collections de relations | FAIBLE |
| 21509 | `Name` de débogage seulement (brouillon) | FAIBLE |
| 21504 | `RecordDiagnostics::time_span` prend un `CommandEncoder` | MOYENNE |
| 21496 | Racines de texte implicites | FAIBLE |
| 21494 | `BEVY_REFLECT_AUTO_REGISTER` exige un dossier cible | FAIBLE |
| 21493 | Composant `DepthStencilFormat` par vue | FAIBLE |
| 21486 | `FreeCam` : vitesse de marche | FAIBLE |
| 21480 | Primitives gizmos composites (brouillon) | FAIBLE |
| 21454 | `MovingPtr<Bundle>` avec `typeid` | AUCUNE |
| 21448 | Refonte de `SubCameraView` | HAUTE |
| 21443 | `MovingPtr<Bundle>` implémente `Bundle` (brouillon) | AUCUNE |
| 21430 | Scope d'entité v1 (brouillon) | FAIBLE |
| 21368 | Système « Replace » | FAIBLE |
| 21326 | Options de l'overlay FPS | FAIBLE |
| 21299 | Filtrer les descendants de hiérarchies | FAIBLE |
| 21287 | `RenderPlugin` personnalisable | FAIBLE |
| 21259 | Composant `WindowIcon` | FAIBLE |
| 21149 | Champ `dragged` sur les clics pointeur | AUCUNE |
| 21145 | Outils CI (brouillon) | AUCUNE |
| 21135 | Normalisation du `path` d'`AssetPath` | FAIBLE |
| 21114 | Plugins en double sans panique (brouillon) | FAIBLE |
| 21106 | `PREPASS_FRAGMENT` dans le prepass | FAIBLE |
| 21091 | Retrait de la feature `bevy_ui_debug` | FAIBLE |
| 20985 | Avertissement sur un schedule vide | AUCUNE |
| 20982 | Champs de `ui::Node` en composants requis (brouillon) | FAIBLE |
| 20947 | Couleur du pouce des widgets | FAIBLE |
| 20933 | Panics dans les constructeurs de composants requis (brouillon) | FAIBLE |
| 20930 | Plugins non `Sync` | FAIBLE |
| 20924 | Défauts de `Tonemapping` selon la feature LUT | FAIBLE |
| 20914 | Lint contre `unwrap` | AUCUNE |
| 20901 | Verrous non empoisonnables | FAIBLE |
| 20895 | Matériaux UI dynamiques | FAIBLE |
| 20874 | Unification des handles `Asset<A>` et `AssetServer` | FAIBLE |
| 20800 | `replace_related` sans événements de cycle de vie | AUCUNE |
| 20791 | `http-cache` pour les assets web | FAIBLE |
| 20784 | Mémoire des `Edges` (brouillon) | FAIBLE |
| 20768 | Mises à jour FPS dans l'exemple de texte UI | AUCUNE |
| 20758 | Retrait des fonctions génériques de `Components` | FAIBLE |
| 20718 | Exemple d'écran d'inventaire | FAIBLE |
| 20717 | Animations : type `Time` avec `QueryFilter` | FAIBLE |
| 20699 | Consolidation des `TaskPools` (brouillon) | FAIBLE |
| 20668 | Priorités de threads configurables | MOYENNE |
| 20649 | `TaskPools` dans des statiques (brouillon) | FAIBLE |
| 20575 | Dépendances d'un asset qui le marquent modifié | FAIBLE |
| 20572 | Décorations de nœuds UI | FAIBLE |
| 20545 | Alpha prémultiplié | FAIBLE |
| 20539 | `no_std` pour `bevy_log` (brouillon) | AUCUNE |
| 20438 | Phase de `MouseWheel` (souris ou pavé tactile) | FAIBLE |
| 20407 | `Startup` comme feature réelle | FAIBLE |
| 20396 | Derives serde pour les types de rendu | FAIBLE |
| 20377 | Relations plusieurs-à-plusieurs | FAIBLE |
| 20358 | `DisplayHandle` pour l'`Instance` wgpu (brouillon) | FAIBLE |
| 20357 | Découpage de `RawHandleWrapper` (brouillon) | FAIBLE |
| 20331 | Fork vendu d'`async_executor` | FAIBLE |
| 20300 | Intersection de segments 2D | AUCUNE |
| 20289 | Seuil de taille binaire de l'exemple breakout | FAIBLE |
| 20205 | Entités de tuiles (brouillon) | FAIBLE |
| 20112 | Mémoire GPU non allouée à l'extraction de maillages | MOYENNE |
| 20094 | Primitives scalables | FAIBLE |
| 20059 | Gizmos `ConvexPolygon` | AUCUNE |
| 20049 | Primitives gizmos 3D extensibles | FAIBLE |
| 19974 | `get_full_extension` pour noms non UTF-8 | FAIBLE |
| 19932 | Optimisation de `spawn_batch` et des relations | FAIBLE |
| 19809 | Support de `wgpu::PipelineCache` | MOYENNE |
| 19787 | `Query` et `QueryLens` combinés | FAIBLE |
| 19786 | Schéma JSON pour BRP | AUCUNE |
| 19771 | Menu de sélection (brouillon) | FAIBLE |
| 19768 | Wrappers de bundle pour le mode d'insertion (brouillon) | AUCUNE |
| 19761 | Découpage de `Bundle` et `StaticBundle` | FAIBLE |
| 19760 | `load_batch` remplace `load_folder` | FAIBLE |
| 19726 | `RelationshipTarget` sur `SpawnRelatedBundle` | AUCUNE |
| 19666 | Re-rendu de `Text` quand `Children` est retiré | FAIBLE |
| 19616 | Benchmark des composants immuables avec hooks | AUCUNE |
| 19599 | Titres du modèle de PR | AUCUNE |
| 19577 | `ImageMeasure` et ratio d'aspect (brouillon) | FAIBLE |

## 2. À intégrer ou à suivre

Classement de la plus utile à la moins utile pour le simulateur. Les PR sont toutes ouvertes, non brouillon sauf mention, et aucune n'a été fusionnée ni n'est présente dans 0.20.1.

### 1. #22568 : requête des échantillons MSAA supportés (HAUTE)
- **Ce qu'elle apporte** : une méthode sur `Msaa` renvoie les nombres d'échantillons supportés par le GPU, et un constructeur choisit le plus haut supporté. Cela évite les erreurs de validation wgpu fatales.
- **État** : ouverte, non brouillon, `CONFLICTING`, pas de revue.
- **Ampleur** : +63 / −11 lignes, 2 fichiers.
- **Risque 0.20.1** : faible. Patch court, mais à reporter à la main sur 0.20.1. L'auteur n'a testé que macOS, le web et un iGPU Windows.
- **Pour nous** : sur l'Iris Xe du portable, ne proposer que les MSAA réellement supportés dans les réglages d'anticrénelage. Même logique sur la carte dédiée.

### 2. #22316 : exclusion par entité des passes de rendu, partie 1 sur 2 (MOYENNE)
- **Ce qu'elle apporte** : un composant `RenderPasses` (masque de bits) retire une entité du rendu principal (opaque, alpha mask, transparent, transmissif) et/ou des ombres, sans contourner le matériau.
- **État** : ouverte, non brouillon, `CONFLICTING`, pas de revue. La partie 2 (prepass) n'est pas dans cette PR ; elle est sur une branche de l'auteur.
- **Ampleur** : +287 / −3 lignes, 8 fichiers.
- **Risque 0.20.1** : moyen. Nouvelle API dans la file de rendu. Sans la partie 2, le prepass n'est pas couvert.
- **Pour nous** : retirer des cascades d'ombres les maillages qui n'en projettent pas (terrain lointain, ciel, éléments de cabine). Gain potentiel sur iGPU, à mesurer. Permet aussi d'isoler un élément pour une vue hors axe.

### 3. #21448 : refonte de `SubCameraView` (HAUTE)
- **Ce qu'elle apporte** : `SubCameraView` passe de (`full_size`, `offset`, `size`) à (`scale`, `offset` en pourcentage). Nouvelle API, exemple et documentation. Corrige #20399.
- **État** : ouverte, non brouillon, `mergeable` encore `UNKNOWN` à la lecture (calcul GitHub en cours), pas de revue.
- **Ampleur** : +676 / −326 lignes, 8 fichiers.
- **Risque 0.20.1** : moyen. Changement d'API cassant, donc migration nécessaire. Vérifier la fusion avec `main` avant tout portage.
- **Pour nous** : c'est le besoin nommé « `SubCameraView` » dans nos besoins : projection hors axe pour plusieurs écrans ou fenêtres (cabine, écran de briefing).

### 4. #22557 : priorités de transfert GPU des assets (HAUTE)
- **Ce qu'elle apporte** : une priorité (`Immediate` ou `Priority(i16)`) pour les transferts GPU limités par `RenderAssetBytesPerFrame`. Les polices et les LUT de tonemapping passent en `Immediate` pour éviter le scintillement.
- **État** : ouverte, non brouillon, `CONFLICTING`, pas de revue.
- **Ampleur** : +1029 / −232 lignes, 74 fichiers. Très gros.
- **Risque 0.20.1** : élevé. Diff large sur la chaîne d'assets, les maillages et les images. Portage manuel obligatoire.
- **Pour nous** : streaming du terrain (230 morceaux). Charger d'abord les tuiles proches, et empêcher une vidéo ou des textures lointaines de bloquer la géométrie.

### 5. #22272 : PCSS, ombres molles plus justes (MOYENNE)
- **Ce qu'elle apporte** : le rayon de recherche des bloqueurs est exprimé en texels (128 texels divisés par la taille de la shadow map) au lieu de `light_size / diamètre de cascade`. Des rotations aléatoires du noyau suppriment les ombres fantômes.
- **État** : ouverte, non brouillon, `CONFLICTING`, étiquette « waiting on author », pas de revue.
- **Ampleur** : +18 / −14 lignes, 1 fichier (shader).
- **Risque 0.20.1** : faible en code. La qualité n'a pas de vérité terrain (l'auteur le signale). Le corps de la PR cite du code MIT de SpartanEngine : vérifier la licence et l'attribution avant de reprendre quoi que ce soit. Coût PCSS à mesurer sur iGPU.
- **Pour nous** : ombres plus crédibles sur les cascades, pour peu de code.

### 6. #23760 : croissance géométrique des buffers de rendu (MOYENNE)
- **Ce qu'elle apporte** : `RawBufferVec`, `AtomicRawBufferVec`, `StorageBuffer`, `DynamicStorageBuffer` et `UniformBuffer` doublent leur capacité au lieu de se redimensionner exactement. Un benchmark `buffer_vec` est ajouté.
- **État** : ouverte, non brouillon, `CONFLICTING`, pas de revue.
- **Ampleur** : +75 / −15 lignes, 5 fichiers.
- **Risque 0.20.1** : faible. Contrepartie : mémoire légèrement surdimensionnée.
- **Pour nous** : moins de réallocations GPU quand le nombre de maillages et d'instances augmente. Gain à mesurer.

### 7. #23824 : bloom, mips corrigés et passes inutiles sautées (MOYENNE)
- **Ce qu'elle apporte** : `max_mip_dimension` borne désormais la largeur et la hauteur. Les mips inutiles ne sont plus créés, et les passes des niveaux de poids nul sont sautées.
- **État** : ouverte, non brouillon, `MERGEABLE` (la seule des PR lues sans conflit), pas de revue. Étiquette `M-Deliberate-Rendering-Change`.
- **Ampleur** : +38 / −18 lignes, 1 fichier.
- **Risque 0.20.1** : faible. Change le rendu du bloom : à valider visuellement.
- **Pour nous** : petit gain de passes si le bloom est actif. Intérêt limité.

### 8. #19809 : `wgpu::PipelineCache`, cache de pipelines sur disque (MOYENNE)
- **Ce qu'elle apporte** : une ressource `PersistentPipelineCache` lit et écrit les pipelines compilés, pour éviter la recompilation au démarrage. Vulkan seulement, selon la description.
- **État** : ouverte, non brouillon, `CONFLICTING`, pas de revue. Ouverte depuis le 2025-06-25.
- **Ampleur** : +383 / −14 lignes, 4 fichiers.
- **Risque 0.20.1** : moyen. Dépend de la version de wgpu embarquée par Bevy 0.20.1 (non vérifié). Écriture disque depuis le render world, que l'auteur qualifie de bricolage.
- **Pour nous** : démarrage plus rapide, utile si beaucoup de shaders (ombres, atmosphère) se compilent au premier lancement. Intérêt nul si notre cible n'est pas Vulkan (à vérifier pour DX12).

### 9. #21839 : `DirectionalLight` opt-in pour la diffusion atmosphérique (HAUTE)
- **Ce qu'elle apporte** : un composant `AtmosphericScattering` : seule une lumière directionnelle marquée influence l'atmosphère Bevy. Ferme #21748. Ajoute l'exemple `atmosphere_multiple_directional_lights`.
- **État** : ouverte, non brouillon, `CONFLICTING`, pas de revue.
- **Ampleur** : +236 / −35 lignes, 8 fichiers.
- **Risque 0.20.1** : moyen. Dépend de l'atmosphère Bevy telle qu'elle existe en 0.20.1 (à vérifier).
- **Pour nous** : intérêt limité. Notre atmosphère (`fg-atmo`) et le soleil mobile sont à nous. Utile seulement pour comparer ou pour une seconde source (lune).

### 10. #23224 : propagation de visibilité aware de `Disabled` (MOYENNE)
- **Ce qu'elle apporte** : la propagation de visibilité voit les entités `Disabled`, ce qui redessine une entité réactivée. 12 lignes.
- **État** : ouverte, non brouillon, `CONFLICTING`, pas de revue. L'auteur signale une frame de transform périmée.
- **Ampleur** : +12 / −4 lignes, 1 fichier.
- **Risque 0.20.1** : faible, mais l'auteur doute de l'approche.
- **Pour nous** : utile seulement si nous désactivons des morceaux de terrain via `Disabled` plutôt que de les détruire.

### 11. #23539 : producteur de transform concurrent (MOYENNE)
- **Ce qu'elle apporte** : l'itération des racines tourne en parallèle avec la propagation des transforms, au lieu de s'exécuter en séquence.
- **État** : ouverte, non brouillon, `CONFLICTING`, pas de revue. Aucun benchmark (la description dit « YOLO »).
- **Ampleur** : +480 / −105 lignes, 4 fichiers.
- **Risque 0.20.1** : élevé. Change le planning ECS sans mesure. À benchmarker avant toute adoption.
- **Pour nous** : gain CPU possible si la propagation des transforms pèse (230 morceaux et des centaines de maillages). Non prouvé.

### 12. #22284 : MeshPass v2, pipelines de maillage personnalisés (MOYENNE)
- **Ce qu'elle apporte** : `MeshPassPlugin` gère l'extraction, la spécialisation et la mise en file d'un pipeline de maillage personnalisé, avec des passes supplémentaires (exemple : contour).
- **État** : ouverte, non brouillon, `CONFLICTING`, étiquette `S-Waiting-on-SME`, pas de revue. Remplace #21880.
- **Ampleur** : +3532 / −2126 lignes, 52 fichiers. Très gros.
- **Risque 0.20.1** : très élevé. Architecture de rendu. Probablement incompatible avec 0.20.1 sans réécriture.
- **Pour nous** : pipelines personnalisés (surbrillance du planeur, shader de sol) sans fork du rendu. À suivre, pas à intégrer.

### 13. #23588 : fog volumétrique, artefacts de faces arrière (MOYENNE)
- **Ce qu'elle apporte** : corrige les artefacts du fog volumétrique quand la caméra tourne (ombres qui basculent). Test de régression inclus.
- **État** : ouverte, non brouillon, `CONFLICTING`, étiquette `S-Nominated-To-Close` (proposée à la fermeture).
- **Ampleur** : +250 / −48 lignes, 2 fichiers.
- **Risque 0.20.1** : moyen. Proposée à la fermeture : peut ne jamais être fusionnée.
- **Pour nous** : seulement si nous utilisons le fog volumétrique.

### 14. #23400 : `PointLight` en LTC (MOYENNE)
- **Ce qu'elle apporte** : les lumières sphériques (`PointLight` avec rayon) passent au modèle LTC (Heitz et Hill, SIGGRAPH 2017). Éclairage plus juste des sources étendues. Perd l'anisotropie pour ces lumières.
- **État** : ouverte, non brouillon, `CONFLICTING`, pas de revue.
- **Ampleur** : +271 / −141 lignes, 2 fichiers.
- **Risque 0.20.1** : moyen. Suite de #23288 selon l'auteur : il faut intégrer les deux. Gain de performance annoncé sur iGPU, à vérifier.
- **Pour nous** : éclairage plus réaliste des sources étendues (balises, feux). Intérêt faible pour le ciel.

### 15. #21504 : `RecordDiagnostics::time_span` prend un `CommandEncoder` (MOYENNE)
- **Ce qu'elle apporte** : `time_span` prend un `CommandEncoder` au lieu d'être générique sur l'encodeur ou la passe. Évite la régression #21167 / #21238 sur les horodatages GPU.
- **État** : ouverte, non brouillon, `mergeable` `UNKNOWN`, pas de revue.
- **Ampleur** : +26 / −14 lignes, 2 fichiers.
- **Risque 0.20.1** : faible, mais touche l'API de diagnostic.
- **Pour nous** : horodatages GPU dans nos diagnostics (Tracy, temps par passe). Utile pour mesurer ombres et sol sur les deux machines.

### 16. #21812 : UI en espace monde (MOYENNE)
- **Ce qu'elle apporte** : des nœuds UI attachés à un point 3D (`Transform`), avec `UiContainerTarget`, ancrage et dépassement. Pour des écrans situés dans le monde.
- **État** : ouverte, `CHANGES_REQUESTED`, `mergeable` `UNKNOWN`. Le titre indique « Try #5476 ».
- **Ampleur** : +924 / −119 lignes, 16 fichiers.
- **Risque 0.20.1** : élevé. Révision demandée et API encore instable.
- **Pour nous** : instruments (vario, anneaux) dans la cabine ou sur le terrain. À suivre, pas nécessaire en 0.20.1.

### 17. #23424 : attributs et index UI compacts (MOYENNE)
- **Ce qu'elle apporte** : couleurs en `Unorm8x4`, UV en `Unorm16x2`, index en `u16` pour les pipelines UI. Moins de mémoire et de bande passante. Limite : 65 535 sommets par lot UI.
- **État** : ouverte, non brouillon, `CONFLICTING`, pas de revue.
- **Ampleur** : +80 / −44 lignes, 8 fichiers.
- **Risque 0.20.1** : moyen. Change le format des sommets des shaders UI. La limite `u16` est à surveiller sur de très gros menus.
- **Pour nous** : gain faible, sauf interface très chargée.

### 18. #21714 : `parallaxed_uv` indépendant de `StandardMaterial` (MOYENNE)
- **Ce qu'elle apporte** : la fonction `parallaxed_uv` n'est plus liée aux textures de `StandardMaterial` et peut servir à d'autres matériaux (relief par parallaxe).
- **État** : ouverte, `mergeable` `UNKNOWN`. L'auteur signale un blocage : avec les matériaux bindless, l'application se fige sans message d'erreur.
- **Ampleur** : +63 / −27 lignes, 3 fichiers.
- **Risque 0.20.1** : bloquant tant que le bug bindless n'est pas corrigé.
- **Pour nous** : relief de terrain par parallaxe sur un matériau personnalisé. Pas prêt.

### 19. #20668 : priorités de threads configurables (MOYENNE)
- **Ce qu'elle apporte** : règle la priorité des threads de Bevy (principal `AboveNormal`, rendu `Highest` si possible, calcul `AboveNormal`) via la crate `gdt-cpus`.
- **État** : ouverte, `mergeable` `UNKNOWN`, pas de revue. Testée seulement en local, avec des exemples.
- **Ampleur** : +196 / −14 lignes, 5 fichiers.
- **Risque 0.20.1** : moyen. Ajoute une dépendance. Effet sur la fluidité non mesuré. Windows non testé.
- **Pour nous** : moins de hoquets quand le CPU est chargé (portable comme bureau). À tester.

### 20. #20112 : mémoire GPU non allouée à l'extraction de maillages (MOYENNE)
- **Ce qu'elle apporte** : corrige la disparition et le scintillement d'un maillage remplacé à chaud (exemple `alter_mesh`). La mise à jour est reportée à la frame suivante.
- **État** : ouverte, `mergeable` `UNKNOWN`, pas de revue.
- **Ampleur** : +5 / −1 ligne, 1 fichier.
- **Risque 0.20.1** : très faible.
- **Pour nous** : utile si nous remplaçons des maillages de terrain en vol. Sinon marginal.

### 21. #22939 : assets comme entités, v0 (MOYENNE)
- **Ce qu'elle apporte** : supprime la ressource `Assets`. Chaque asset devient une entité, et la chute de son dernier handle la détruit.
- **État** : ouverte, non brouillon, `CONFLICTING`, étiquettes `X-Needs-SME` et `S-Waiting-on-SME` (attente d'un expert), pas de revue.
- **Ampleur** : +5605 / −4810 lignes, 324 fichiers. Énorme.
- **Risque 0.20.1** : très élevé. Refonte de l'API d'assets. L'auteur signale un « back-porting » lourd.
- **Pour nous** : vision à long terme. Pas pour le simulateur maintenant.

## 3. Conclusion : les 5 PR qui apporteraient le plus

1. **#22568** (MSAA) : petit, bas risque, besoin direct d'anticrénelage sur iGPU et carte dédiée.
2. **#22316** (exclusion des passes) : réduit le coût des ombres en retirant ce qui n'en projette pas ; partie 1 seulement.
3. **#21448** (`SubCameraView`) : besoin explicite de projection hors axe, mais changement d'API large.
4. **#22557** (priorités de transfert GPU) : streaming du terrain sans hoquets, au prix d'un portage lourd.
5. **#22272** (PCSS) : ombres plus justes pour peu de code ; code MIT tiers à vérifier avant reprise.

Rappel : aucune de ces PR n'est dans 0.20.1. Si l'une d'elles est retenue, la reporter sur un tag 0.20.1 patché, en la mesurant sur les deux machines.
