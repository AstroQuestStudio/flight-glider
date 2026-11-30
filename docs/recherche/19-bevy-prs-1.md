# Bevy : PR ouvertes, tranche 1 (lignes 1 à 165 du relevé)

Périmètre : 165 PR ouvertes de `bevyengine/bevy`, relevé du 30/11/2026 (fichier scratchpad `bevy-prs.jsonl`). La pertinence est jugée d'après le titre et les étiquettes. Les 41 PR HAUTE ou MOYENNE ont été lues via `gh pr view` ; 12 PR FAIBLE ont aussi été relues pour trancher, soit 53 lectures au total. Aucune PR n'est en brouillon. Toutes ciblent `main`, donc une base postérieure à 0.20.1 : aucune n'a été vérifiée contre le tag 0.20.1 (dépôt non cloné, par consigne). Aucune n'a de décision de revue (`reviewDecision` vide). Aucune recherche de code n'a été faite : pas de ligne « Cortex raté ».

Légende : H = HAUTE, M = MOYENNE, F = FAIBLE, A = AUCUNE. « Fusionnable » = `mergeable` à MERGEABLE ; « conflits » = CONFLICTING, à la date de la lecture.

## 1. Tableau complet des PR de la tranche

| N° PR | Titre (court) | Pertinence |
|---|---|---|
| #26726 | Fix PanCamera incorrectly adding additional drag observers. | FAIBLE |
| #26722 | Clip rect lights without a dynamically indexed polygon array | FAIBLE |
| #26721 | Skip the rect light clearcoat integral on uncoated surfaces | FAIBLE |
| #26720 | Skip rect light evaluation outside its range | FAIBLE |
| #26719 | Keep typed asset loads alive when dropping a `load_untyped` handle | MOYENNE |
| #26717 | Make `AnimationTargetId` hashing platform-independent | FAIBLE |
| #26714 | Improve the formatting of system ambiguity reporting. | FAIBLE |
| #26712 | Fix: Don't compress the shared sprite quad | FAIBLE |
| #26709 | Update zbus requirement from 5.13 to 6.2 | FAIBLE |
| #26708 | Add clipboard UI example | FAIBLE |
| #26707 | Solari: Material proxies | MOYENNE |
| #26705 | Solari: Mipmap support | FAIBLE |
| #26704 | Fix dead links in docs and comments | AUCUNE |
| #26703 | Run the text testbed in screenshot CI | AUCUNE |
| #26701 | Add ImageBufferInfo struct for image buffer settings | FAIBLE |
| #26700 | Add fuzzy search example using the `bevy_fuzzy` crate | FAIBLE |
| #26699 | Add `actions-label-merge-conflict` | AUCUNE |
| #26698 | Add pause, step and speed controls to the inspector overlay | FAIBLE |
| #26697 | pbr: don't load prepass normals for blended meshes | FAIBLE |
| #26696 | Allow adding an asset with a specific asset path. | FAIBLE |
| #26695 | Skip hidden fog volumes during extraction | MOYENNE |
| #26694 | Minimal `Val::Calc` implementation | FAIBLE |
| #26693 | Solari: MIS for world cache updates | FAIBLE |
| #26685 | `ValContext` doc comment correction | AUCUNE |
| #26682 | Order the inspector systems that conflict | FAIBLE |
| #26681 | Order the feathers text cursor color systems | FAIBLE |
| #26680 | Bump actions/setup-java from 6.2.0 to 6.3.0 | AUCUNE |
| #26679 | Show component change ticks in the inspector details panel | FAIBLE |
| #26677 | Solari: Make the world cache more reactive | FAIBLE |
| #26675 | Heapless security advisory | FAIBLE |
| #26674 | Delete full_ui testbed | AUCUNE |
| #26673 | Add a Testbed for Feathers | AUCUNE |
| #26672 | Skip render debug overlay setup without mesh view layouts | FAIBLE |
| #26671 | SVG document assets | FAIBLE |
| #26667 | Show entity internals in the inspector details panel | FAIBLE |
| #26666 | Fix large-object slab creation for unaligned index buffers | MOYENNE |
| #26663 | Standardized Error Sources | FAIBLE |
| #26662 | Fix unbounded growth of VisibilityClass | MOYENNE |
| #26655 | Lay the inspector overlay out as a dock | FAIBLE |
| #26654 | Fix layout updates for Text2d when no sprites are visible (#26653) | FAIBLE |
| #26651 | Refactor methods to modify relationships (in related_methods.rs) to specialize … | FAIBLE |
| #26650 | Allow bailing out from the `func` in `initialize_struct_raw` and `initialize_ar… | FAIBLE |
| #26645 | Add typed ShaderBuffer records with encase layout checks | FAIBLE |
| #26644 | Improved mark_dirty_tree performance gap when entities have no children | MOYENNE |
| #26643 | Improve contiguous batching and indexed change tracking | MOYENNE |
| #26639 | Bugfixes for DLSS-RR guide buffer handling | FAIBLE |
| #26634 | Coalesce adjacent indirect draw parameter build jobs | HAUTE |
| #26631 | Solari: Separate local and directional light samples for NEE | MOYENNE |
| #26623 | Add render fallback for unsupported cube arrays | FAIBLE |
| #26620 | Improve iOS mobile example and simulator CI | AUCUNE |
| #26614 | Allow enum variants to initialize a memory location instead of needing to alloc… | FAIBLE |
| #26612 | Add benchmarks for Query::par_iter_many methods | FAIBLE |
| #26609 | Accept any type in `#[bind_group_data(..)]` and error on a bad one | FAIBLE |
| #26608 | Allow using `Self` or generics in on_* component hooks | FAIBLE |
| #26601 | Reflect2: Pointers | FAIBLE |
| #26591 | Let an asset Reader hand out static bytes without copying | MOYENNE |
| #26590 | Filter fog volumes by the view's RenderLayers | MOYENNE |
| #26589 | Load glTF textures serially to avoid a stack overflow | HAUTE |
| #26588 | Fix GPU clustering leaking a staging buffer handle every frame | HAUTE |
| #26580 | Batch scene-unpacking uploads to reduce staging allocations | MOYENNE |
| #26579 | Match prefixes and PascalCase initials in fuzzy name search | FAIBLE |
| #26578 | Make GPU light clustering respect camera `RenderLayers` | FAIBLE |
| #26569 | Fix GPU targets retention for inactive and removed cameras | MOYENNE |
| #26567 | Fix missing diffuse light on meshes outside irradiance volume | FAIBLE |
| #26564 | Take the processor transaction lock once per asset load | FAIBLE |
| #26561 | web assets: add request headers for web assets | FAIBLE |
| #26555 | web assets: read the body on the blocking thread and tolerate cache errors | FAIBLE |
| #26552 | fix: reverse ordering of volumetric lights | FAIBLE |
| #26547 | Reorder `bevy_animation` systems | FAIBLE |
| #26546 | Create a very simple "loading screen" API. | MOYENNE |
| #26514 | Keep a mesh's material entry when its `Mesh3d` is removed | FAIBLE |
| #26510 | Fix: AnimationClip where an AnimationTargetId is only used for Events. | FAIBLE |
| #26507 | Don't destroy slabs that are refilled before commit | MOYENNE |
| #26506 | Fix cube-shaped artifacts in EnvironmentMapLight::hemispherical_gradient | FAIBLE |
| #26504 | Fix morph weights not applied after a mesh becomes visible again | FAIBLE |
| #26502 | Fix preregistered asset loader notification deadlock | FAIBLE |
| #26501 | Compact old change ticks instead of clamping them | FAIBLE |
| #26498 | Fix cached scenes that aren't resolved not failing to resolve. | FAIBLE |
| #26494 | Use wgslfmt for formatting WESL code | AUCUNE |
| #26487 | Stricter `Val` arithmetic with keywords | FAIBLE |
| #26480 | Despawn shadow views when a point or spot light is hidden | FAIBLE |
| #26476 | Update AtmosphereSettings doc comment to mention camera requirement | FAIBLE |
| #26475 | Update SunDisk doc comment to account for AtmosphereSettings | FAIBLE |
| #26472 | Fix meshlet materials on views with `ScreenSpaceTransmission` | MOYENNE |
| #26466 | Size main textures to viewport not render target | MOYENNE |
| #26463 | Fix clustered lights dropping out when beyond the cluster far plane | FAIBLE |
| #26449 | Speed up EntityHashMap lookups on wasm32 by up to 4x | FAIBLE |
| #26442 | Draw deferred materials forward on views without a DeferredPrepass | FAIBLE |
| #26441 | Dither alpha mode | MOYENNE |
| #26439 | Speed up Mesh::write_packed_vertex_buffer_data | MOYENNE |
| #26436 | Update zbus requirement from 5.13 to 6.2 | AUCUNE |
| #26434 | Make it possible for end users to use HashedStr and get their str back | FAIBLE |
| #26433 | Make asset processors take an explicit name instead of using its type path. | FAIBLE |
| #26432 | Ensure correct tracking of bindless binding entry insertion | FAIBLE |
| #26431 | Ensure the old binding is freed when a material binding is replaced | FAIBLE |
| #26428 | bevy_winit: exit with an error instead of panicking when no event loo… | FAIBLE |
| #26424 | Add a pre-scaling wall-time cap to virtual time | FAIBLE |
| #26423 | Implement (EntityWorldMut/EntityCommands)SceneExt::spawn_related_scenes | FAIBLE |
| #26422 | change workflows commenting on PRs to not use pull_request_target | AUCUNE |
| #26421 | Add table shrinking to release unused storage capacity | FAIBLE |
| #26418 | Cache GPU mesh preprocessing bind groups | HAUTE |
| #26411 | Billboard extension material | MOYENNE |
| #26409 | Val calc support | FAIBLE |
| #26405 | Only keep VALIDATION_INDIRECT_CALL when DX12 can be picked | FAIBLE |
| #26396 | Update wgpu to 30.0.2 | FAIBLE |
| #26391 | BSN formatter + CLI | FAIBLE |
| #26388 | Improves the ScheduleBuildPass API for more flexibility | FAIBLE |
| #26382 | Sort UI stack by camera order and camera | FAIBLE |
| #26372 | Enable GPU occlusion culling on WebGPU | FAIBLE |
| #26370 | Adopt: Multiple active animation transitions | FAIBLE |
| #26366 | BRP: Add input.move_cursor and input.scroll methods. | FAIBLE |
| #26365 | Adds more granularities control to `bevy_transform` related to bevy dependencies | FAIBLE |
| #26361 | Document `Projection` variants and `ScalingMode` fields | FAIBLE |
| #26359 | Apply Solari atmosphere transmittance in the pathtracer | MOYENNE |
| #26358 | Read display HDR state and resolve DisplayTarget | MOYENNE |
| #26357 | Encode HDR display output | MOYENNE |
| #26345 | Let Font::from_bytes take any AsRef<[u8]> | FAIBLE |
| #26341 | Fix Blend/Add animation node ignoring per-player weight | FAIBLE |
| #26340 | Modifier reconciliation incorrectly releases remapped modifier keys in Bevy 0.20 | MOYENNE |
| #26334 | Trigger animation events in paused state while seeking | FAIBLE |
| #26324 | fix invert_culling | FAIBLE |
| #26323 | Fix text wrapping due to sub-pixel floating-point differences | FAIBLE |
| #26321 | fix(render): synchronize bindless fallback for ExtendedMaterial | MOYENNE |
| #26319 | Match Solari tangent interpolation to raster shading | FAIBLE |
| #26315 | Speed up `World::get` and `World::get_mut` | MOYENNE |
| #26313 | Fix entity reference remapping during linked cloning | FAIBLE |
| #26306 | Solari MetalFX Denoising support | FAIBLE |
| #26303 | Honor BEVY_SETTINGS_DIR on mobile | FAIBLE |
| #26301 | Avoid allocating on every bundle removal with Discard/Remove observers | FAIBLE |
| #26299 | feat(pbr): add depth bias support for wireframes | FAIBLE |
| #26297 | Use `UniqueEntityVec` in `Children` | FAIBLE |
| #26278 | improve(render): add early validation for depth-stencil format compatibility | FAIBLE |
| #26264 | Require `FromReflect` for all implementors of `Reflect`. | FAIBLE |
| #26263 | Named global Z layers for `bevy_ui` | FAIBLE |
| #26260 | Named UI paint layers | FAIBLE |
| #26241 | Fix debug overlays with main-pass resolution overrides | FAIBLE |
| #26240 | Fix meshlet rendering with main-pass resolution overrides | MOYENNE |
| #26239 | Fix GPU occlusion culling for reduced and offset viewports | HAUTE |
| #26229 | Rework and optimize transform propagation | HAUTE |
| #26211 | Pre-expose views with auto exposure's adapted exposure | MOYENNE |
| #26210 | Meter auto exposure in absolute scene luminance | HAUTE |
| #26208 | Improve atmosphere LUT precision | HAUTE |
| #26186 | Adding SetLocal<T> and SetLocalMut<T> to share set-local state across all syste… | FAIBLE |
| #26181 | Expose material cull_mode on MaterialProperties | FAIBLE |
| #26177 | Move DLSS-RR specular motion vectors out of Solari's lighting pass | FAIBLE |
| #26175 | Use OpenPBR's dielectric specular model | HAUTE |
| #26168 | Fix occlusion culling crash for views smaller than 32px | MOYENNE |
| #26144 | Add Aerosol and ScatteringMedium::earth_with_aerosol | MOYENNE |
| #26142 | Add a default entry point to `spirv_shader_passthrough` | FAIBLE |
| #26122 | Minimal Many-to-Many Relationships 2 | FAIBLE |
| #26117 | Propagate a panic out of `TaskPool::scope` instead of hanging | FAIBLE |
| #26114 | Support max_texture_size in CompressedImageSaver | MOYENNE |
| #26112 | Fix meshes not rendering when `use_gpu_instance_buffer_builder` is `false` | FAIBLE |
| #26107 | Fix `EntityEquivalentIndexMap` unsoundness | FAIBLE |
| #26102 | Document embedded shader ordering and capture readiness | FAIBLE |
| #26101 | Preserve unlit colors in Solari composition | FAIBLE |
| #26095 | Clear stale scene unpacking jobs and bind groups every frame | MOYENNE |
| #26077 | preserve PointerClick and PointerRelease for same-frame taps | FAIBLE |
| #26076 | deliver PointerCancel to hovered and pressed targets | FAIBLE |
| #26061 | Dual inspector's remote world (entity listing and details) | FAIBLE |
| #26054 | Fix rem euclid math | FAIBLE |
| #26053 | Add initial 2d lighting support | FAIBLE |
| #26052 | Bring back World::register_resource_with_descriptor | FAIBLE |
| #26049 | Fix UB in transform propagation when children contains duplicates | MOYENNE |
| #26047 | Enable ambiguity detection by default. | FAIBLE |

## 2. À intégrer ou à suivre

Classement du plus utile au moins utile pour le simulateur (rendu sur carte intégrée et carte dédiée, ciel, PBR, chargement).

### 1. #26418, cache des bind groups de préparation GPU (HAUTE)
- Apporte : met en cache les bind groups recréés à chaque frame par `prepare_preprocess_bind_groups` (déballage de bins, précalcul frustum et occlusion, paramètres indirects). Corrige #26257.
- État : ouverte, fusionnable, mise à jour le 13/11. Ampleur : +760/−194, 3 fichiers.
- Risque 0.20.1 : dépend de #26095 (inclus à part, voir plus bas). Grosse réécriture du chemin GPU, à tester avant tout portage.
- Pour nous : moins de surcoût CPU de mise en file avec des centaines de maillages et plusieurs vues.

### 2. #26634, fusion des jobs de paramètres de draw indirects (HAUTE)
- Apporte : regroupe les plages adjacentes (même vue, phase et classe de maillage). Sur le cas de l'auteur (eau en phase `Transmissive3d`, sans batching automatique), 434 dispatchs de compute deviennent 2 ; l'auteur signale une perte d'environ 20 % de FPS.
- État : ouverte, fusionnable, 22/11. Ampleur : +111/−30, 1 fichier.
- Risque 0.20.1 : petit diff, mais dans le chemin de rendu indirect ; à relire contre 0.20.1.
- Pour nous : gain CPU et GPU pour l'eau (lacs) et tout matériau transmissif (verre).

### 3. #26588, fuite d'un buffer de lecture GPU à chaque frame (HAUTE)
- Apporte : la liste `metadata_staging_pending_buffers` n'est jamais vidée ; le clustering GPU ajoute un buffer par vue et par frame (corrige #26283). Le buffer est libéré par le callback de lecture.
- État : ouverte, fusionnable, 24/11. Testée par l'auteur sur macOS (Metal). Ampleur : +2/−8, 1 fichier.
- Risque 0.20.1 : très faible. L'auteur décrit le code courant ; à vérifier sur 0.20.1.
- Pour nous : mémoire stable sur de longues sessions de vol. Premier correctif à reprendre.

### 4. #26239, occlusion GPU avec résolution réduite ou viewport décalé (HAUTE)
- Apporte : la pyramide de profondeur n'est construite que sur la partie du tampon rendue par la passe principale. Avant, des maillages cachés étaient dessinés avec une résolution réduite (DLSS) ou un viewport changeant.
- État : ouverte, fusionnable, 28/10. Base de #26240 et #26241. Ampleur : +135/−91, 10 fichiers.
- Risque 0.20.1 : moyen ; touche le culling GPU. À porter avec #26240 si l'on veut toute la chaîne.
- Pour nous : croise trois besoins : occlusion, résolution dynamique, viewports décalés (`SubCameraView`, multi-écrans).

### 5. #26208, précision des LUT d'atmosphère (HAUTE)
- Apporte : les LUT en demi-flottant perdent de la précision à forte exposition (ciel nocturne en luminance réelle) : blocs, bandes, saut de luminosité quand la transmittance tombe à zéro. Le correctif pré-expose les LUT et stocke des profondeurs optiques ou leurs logarithmes.
- État : ouverte, CONFLITS avec `main`, 16/11. Ampleur : +259/−94, 16 fichiers.
- Risque 0.20.1 : conflit à résoudre ; touche les shaders d'atmosphère. Les chiffres sont ceux de l'auteur, non vérifiés.
- Pour nous : ciel et lumière cohérents sur notre soleil mobile (commit #72), de la nuit au jour.

### 6. #26210, exposition automatique en luminance absolue (HAUTE)
- Apporte : l'exposition auto mesure la luminance réelle de la scène en EV100, au lieu de valeurs déjà multipliées par `Exposure`. La même scène, de 0,25 lux à 100 000 lux, donne la même image une fois l'exposition auto active.
- État : ouverte, CONFLITS, 16/11. Socle de #26211. Ampleur : +332/−166, 9 fichiers.
- Risque 0.20.1 : conflit ; change le comportement de l'exposition auto (guide de migration à lire). À porter avec #26208.
- Pour nous : exposition juste avec un soleil réel et une nuit réelle.

### 7. #26229, refonte de la propagation des transforms (HAUTE)
- Apporte : passe unique `propagate_transforms`, plus rapide sur `bevy_city`. Corrige une UB (des `&mut` d'enfants créés avant la vérification du parent). L'auteur signale que `Children` doit encore être sans doublons pour une solidité complète.
- État : ouverte, fusionnable, 29/11. Marquée « empilée informellement » sur #26213 (non lue). Ampleur : +1118/−1002, 13 fichiers.
- Risque 0.20.1 : élevé : gros diff, code ECS avec unsafe, dépendance à #26213. Remplacerait #26644 et #26049.
- Pour nous : propagation plus rapide avec beaucoup d'entités (terrain, arbres). À suivre, pas à porter tel quel.

### 8. #26589, textures glTF chargées en série (HAUTE)
- Apporte : charger plusieurs glTF en même temps fait déborder la pile d'un thread IO (#15271). Le correctif charge les textures une à une. L'auteur porte ce changement dans son fork depuis mars 2025 ; la repro de #15271 n'a pas encore été relancée.
- État : ouverte, fusionnable, 17/11. Ampleur : +17/−52, 1 fichier.
- Risque 0.20.1 : très faible.
- Pour nous : charge en flux de nombreux petits glTF, comme un terrain qui en réclame beaucoup.

### 9. #26175, spéculaire diélectrique OpenPBR (HAUTE)
- Apporte : remplace `reflectance` de `StandardMaterial` par un IOR et un poids spéculaire (modèle OpenPBR). Les glTF avec `KHR_materials_ior` et `KHR_materials_specular` rendent alors comme chez les autres visualiseurs. Reprend le travail de Christophe Dehais, commits conservés.
- État : ouverte, CONFLITS, 07/11. Ampleur : +1259/−345, 55 fichiers, la plus grosse PR de la tranche.
- Risque 0.20.1 : très élevé : changement d'API publique (guide de migration), conflits, base externe. Ne pas porter avant fusion.
- Pour nous : PBR réaliste (vernis, verre, composites) et glTF fidèles. À suivre de près.

### 10. #26569, textures GPU des caméras inactives ou retirées (MOYENNE)
- Apporte : une caméra désactivée ou retirée gardait ses textures GPU indéfiniment, et parfois continuait à rendre. Le correctif nettoie les ressources de vue.
- État : ouverte, fusionnable, 26/11. Ampleur : +45/−1, 5 fichiers.
- Risque 0.20.1 : faible.
- Pour nous : utile si l'on multiplie les caméras (rendus en texture, vues secondaires).

### 11. #26666, slabs de gros objets avec index impairs (MOYENNE)
- Apporte : un nombre impair d'indices `u16` fait échouer la création du buffer (validation wgpu, #26457). Le correctif arrondit l'allocation à `COPY_BUFFER_ALIGNMENT`.
- État : ouverte, fusionnable, 29/11. Ampleur : +113/−3, 1 fichier.
- Risque 0.20.1 : faible.
- Pour nous : évite un crash selon le nombre d'indices des maillages.

### 12. #26507, slabs vidés puis remplis dans la même frame (MOYENNE)
- Apporte : un slab vidé puis rempli avant la validation n'est plus détruit ; les slabs réellement vidés restent libérés.
- État : ouverte, fusionnable, 13/11. Ampleur : +123/−31, 2 fichiers.
- Risque 0.20.1 : moyen (allocation GPU) ; à tester.
- Pour nous : moins de réallocations quand une tuile de terrain est réextraite.

### 13. #26662, croissance illimitée de `VisibilityClass` (MOYENNE)
- Apporte : retirer puis réinsérer un composant rendable ajoutait une entrée à `VisibilityClass` à chaque fois ; le correctif ajoute le hook de retrait.
- État : ouverte, fusionnable, 29/11. Ampleur : +41/−1, 1 fichier.
- Risque 0.20.1 : faible.
- Pour nous : mémoire et visibilité stables si l'on recycle des entités (tuiles, objets rechargés).

### 14. #26168, crash de l'occlusion GPU sous 32 px (MOYENNE)
- Apporte : une caméra avec `OcclusionCulling` plantait (validation wgpu) quand sa vue faisait moins de 32 px, par exemple fenêtre minimisée.
- État : ouverte, fusionnable, 16/10. Ampleur : +34/−32, 2 fichiers.
- Risque 0.20.1 : faible.
- Pour nous : fenêtre minimisée ou petite vue (rétroviseur) sans plantage.

### 15. #26240, meshlets avec résolution de passe principale réduite (MOYENNE)
- Apporte : le rendu meshlet et son culling utilisent le viewport de la passe principale quand la résolution est surchargée ; le LOD reste à la résolution de sortie. Testé sur RTX 5090 (Vulkan).
- État : ouverte, fusionnable, 28/10. Dépend de #26239. Ampleur : +180/−118, 13 fichiers.
- Risque 0.20.1 : moyen ; à empiler sur #26239.
- Pour nous : meshlets et résolution dynamique ensemble.

### 16. #26695, volumes de brouillard cachés ignorés (MOYENNE)
- Apporte : un `FogVolume` en `Visibility::Hidden` était quand même dessiné (#26688). L'extraction lit désormais `InheritedVisibility`.
- État : ouverte, fusionnable, 29/11. Ampleur : +57/−7, 1 fichier.
- Risque 0.20.1 : faible.
- Pour nous : brouillard volumétrique masqué sans coût de rendu.

### 17. #26590, volumes de brouillard filtrés par `RenderLayers` (MOYENNE)
- Apporte : un `FogVolume` s'affichait dans toutes les caméras `VolumetricFog`, quels que soient les calques. Le correctif respecte les calques comme pour les maillages et les lumières.
- État : ouverte, fusionnable, 29/11. Ampleur : +43/−17, 1 fichier.
- Risque 0.20.1 : faible.
- Pour nous : brouillard propre à une vue (cockpit, rendu secondaire).

### 18. #26644, marquage des arbres de transforms (MOYENNE)
- Apporte : `mark_dirty_trees` n'alimente plus que les entités utiles à un arbre de transforms. L'auteur donne des mesures (16 threads Windows, criterion) sur des scènes où tous les transforms sont modifiés.
- État : ouverte, fusionnable, 25/11. Interagit avec #26229, qui la remplacerait. Ampleur : +266/−2, 3 fichiers.
- Risque 0.20.1 : faible, mais à arbitrer avec #26229.
- Pour nous : gain si beaucoup d'entités sont sans enfants (objets isolés).

### 19. #26643, lots contigus et indexation des changements (MOYENNE)
- Apporte : les lots du parcours parallèle contigu se dimensionnent sur la somme des tables et non sur la plus grande, ce qui évite un excès de tâches sur un monde fragmenté. L'indexation des mutations est aussi améliorée.
- État : ouverte, fusionnable, 26/11. Ampleur : +579/−32, 5 fichiers.
- Risque 0.20.1 : moyen, cœur de l'ECS ; à tester.
- Pour nous : parallélisme plus régulier avec beaucoup d'entités dispersées.

### 20. #26315, accélération de `World::get` et `get_mut` (MOYENNE)
- Apporte : saute une vérification de bornes et exploite davantage le paramètre générique. Gains unitaires, sans changement d'API.
- État : ouverte, fusionnable, 30/10. Ampleur : +356/−95, 18 fichiers.
- Risque 0.20.1 : moyen à élevé (unsafe dans `bevy_ecs`, nombreux fichiers).
- Pour nous : gain modeste et diffus ; utile seulement sur des boucles très chargées.

### 21. #26049, déduplication des enfants dans la propagation (MOYENNE)
- Apporte : corrige une UB (data race) si `Children` contient des doublons, en dédoublonnant à chaque propagation. L'auteur prévoit une régression de performance.
- État : ouverte, fusionnable, 29/11. Alternative compatible à #25811 ; remplacée par #26229 si elle passe. Ampleur : +32/−9, 1 fichier.
- Risque 0.20.1 : faible ; coût CPU à mesurer.
- Pour nous : solidité du graphe de transforms, cas rare.

### 22. #26439, `Mesh::write_packed_vertex_buffer_data` (MOYENNE)
- Apporte : entrelace positions, normales et UV en une seule passe avec des copies de taille fixe. L'ancienne version repassait sur tout le tampon pour chaque attribut, donc sortait du cache à chaque passe.
- État : ouverte, fusionnable, 08/11. Ampleur : +527/−15, 7 fichiers.
- Risque 0.20.1 : faible ; mesures de l'auteur à reproduire.
- Pour nous : utile seulement si l'on construit des maillages sur le CPU à l'exécution (tuiles de terrain générées).

### 23. #26580, envois groupés du déballage de scène (MOYENNE)
- Apporte : trois buffers réutilisables par vue et phase remplacent un envoi par lot ; moins d'allocations de staging. Gain signalé sur le chemin WebGPU et GPU dédié.
- État : ouverte, fusionnable, 16/11. Ampleur : +245/−61, 2 fichiers. Lié à #26095.
- Risque 0.20.1 : moyen ; à porter avec #26095.
- Pour nous : surcoût CPU du rendu piloté par GPU avec beaucoup de lots.

### 24. #26095, travaux de déballage périmés (MOYENNE)
- Apporte : nettoie chaque frame les travaux de déballage et bind groups périmés. Corrige un scintillement avec ombres de lumières ponctuelles (macOS, 0.19 et 0.20). L'auteur indique que 0.20.0 contient le même code.
- État : ouverte, fusionnable, 11/11. Ampleur : +11/−8, 2 fichiers. Prérequis de #26418.
- Risque 0.20.1 : très faible.
- Pour nous : à inclure avec #26418.

### 25. #26719, `load_untyped` lâché et chargement typé (MOYENNE)
- Apporte : lâcher un handle `load_untyped` n'annule plus un chargement typé en cours (#26711). Les tâches de chargement deviennent partagées (`Arc<Task>`).
- État : ouverte, fusionnable, 29/11. Ampleur : +571/−119, 3 fichiers.
- Risque 0.20.1 : moyen (modèle des tâches d'asset).
- Pour nous : robustesse du streaming d'assets.

### 26. #26591, lecture d'assets sans copie (MOYENNE)
- Apporte : un `Reader` peut rendre des octets statiques (binaire, archive mappée en mémoire) sans les recopier.
- État : ouverte, fusionnable, 18/11. Ampleur : +38/−1, 2 fichiers.
- Risque 0.20.1 : faible.
- Pour nous : mémoire et temps de chargement si les assets sont en archive mappée.

### 27. #26546, API « loading screen » (MOYENNE)
- Apporte : `AwaitLoads` et `AwaitDependencies` attendent des assets sans rien afficher ; la progression est prévue plus tard. Traite les issues #1701, #14368 et #24949.
- État : ouverte, fusionnable, 17/11. Étiquette X-Contentious (API discutée). Ampleur : +1041/−129, 4 fichiers.
- Risque 0.20.1 : API susceptible de changer.
- Pour nous : attendre le terrain avant la première image, sans écran de chargement imposé.

### 28. #26114, `max_texture_size` pour `CompressedImageSaver` (MOYENNE)
- Apporte : réduit les images dont le grand côté dépasse la limite, avant compression (backends ctt et universal).
- État : ouverte, fusionnable, 16/10. Ampleur : +122/−6, 3 fichiers.
- Risque 0.20.1 : faible.
- Pour nous : poids et mémoire des textures BC ou KTX2.

### 29. #26340, touches modificatrices remappées relâchées à tort (MOYENNE)
- Apporte : 0.20.0 relâchait immédiatement les modificateurs remappés (#26188). Le correctif utilise le sens logique de la touche pour réconcilier l'état.
- État : ouverte, fusionnable, 22/11. Ampleur : +321/−85, 4 fichiers.
- Risque 0.20.1 : à vérifier si le bug existe encore sur 0.20.1.
- Pour nous : commandes du planeur au clavier, selon la disposition (AZERTY à tester).

### 30. #26321, repli bindless de `ExtendedMaterial` (MOYENNE)
- Apporte : si la base supporte le bindless et l'extension non, les layouts étaient incompatibles (#26279). Le correctif les synchronise.
- État : ouverte, fusionnable, 07/11. Ampleur : +270/−4, 3 fichiers.
- Risque 0.20.1 : moyen.
- Pour nous : matériaux personnalisés sur un GPU sans bindless (poste de développement).

### 31. #26472, matériaux meshlet avec `ScreenSpaceTransmission` (MOYENNE)
- Apporte : corrige un crash signalé par l'auteur sur son GPU. Le correctif fait 6 lignes et n'est pas testé dans la description.
- État : ouverte, fusionnable, 10/11. Ampleur : +6/−0, 1 fichier.
- Risque 0.20.1 : faible, mais non documenté ; à tester.
- Pour nous : meshlets et verre ensemble.

### 32. #26441, mode alpha « dither » (MOYENNE)
- Apporte : un fondu sans blend, qui reste en phase binned et écrit la profondeur (réutilise le dithering de `VisibilityRange`).
- État : ouverte, fusionnable, 08/11. Ampleur : +211/−43, 16 fichiers.
- Risque 0.20.1 : moyen (diff large).
- Pour nous : végétation et fondus sans transparence triée.

### 33. #26411, matériau billboard (MOYENNE)
- Apporte : sprites toujours orientés vers la caméra, textures seulement, pour s'approcher de `bevy_mod_billboard`. Limites documentées.
- État : ouverte, fusionnable, 29/11. Ampleur : +708/−0, 7 fichiers.
- Risque 0.20.1 : code nouveau, sans historique.
- Pour nous : marqueurs ou végétation lointaine.

### 34. #26144, aérosol pour `ScatteringMedium::earth_with_aerosol` (MOYENNE)
- Apporte : paramètres de brume standards (profondeur optique à 550 nm, exposant d'Ångström, albédo, asymétrie). La valeur par défaut reste celle de l'atmosphère actuelle.
- État : ouverte, fusionnable, 27/10. Repose sur #26143 (non lue). Ampleur : +161/−16, 1 fichier.
- Risque 0.20.1 : faible, mais dépend de #26143.
- Pour nous : brume réglable pour notre ciel.

### 35. #26359, transmittance atmosphérique dans le path tracer (MOYENNE)
- Apporte : la transmittance est appliquée dans `calculate_resolved_light_contribution`, pour que le path tracer et le temps réel concordent avec un `Atmosphere`.
- État : ouverte, CONFLITS, 27/11. Ampleur : +180/−102, 12 fichiers.
- Risque 0.20.1 : conflit ; concerne Solari seulement.
- Pour nous : seulement si l'on utilise Solari.

### 36. #26707, proxies de matériaux pour Solari (MOYENNE)
- Apporte : `RaytracingMaterial3d` permet d'utiliser Solari avec des matériaux personnalisés, avec des proxies moins chers dans la scène de rayons.
- État : ouverte, fusionnable, 29/11. Ampleur : +109/−27, 6 fichiers.
- Risque 0.20.1 : moyen ; dépend de l'usage de Solari.
- Pour nous : seulement si l'on passe par Solari (suivi du matériel RT).

### 37. #26631, NEE séparé pour Solari (MOYENNE)
- Apporte : le soleil n'était presque jamais choisi quand beaucoup de lumières locales existent, d'où du bruit. Le NEE fait désormais un RIS sur les lumières locales, puis un candidat du soleil.
- État : ouverte, fusionnable, 27/11. Ampleur : +466/−235, 13 fichiers.
- Risque 0.20.1 : moyen ; Solari seulement.
- Pour nous : seulement si l'on passe par Solari ; à suivre.

### 38. #26211, pré-exposition des vues (MOYENNE)
- Apporte : la texture HDR garde sa précision quand l'exposition auto est active, en pré-exposant la vue avec l'exposition adaptée. Évite la perte de précision des demi-flottants sur une nuit.
- État : ouverte, CONFLITS, 16/11. Empilée sur #26210 (incluse dans cette PR). Ampleur : +1026/−284, 32 fichiers.
- Risque 0.20.1 : très élevé.
- Pour nous : précision HDR de nuit, une fois #26210 fusionnée.

### 39. #26466, texture principale dimensionnée au viewport (MOYENNE)
- Apporte : chaque caméra a sa texture principale à la taille de son viewport, et non à celle de la cible. Corrige #25608 (deux caméras divisées plus une caméra sans clear).
- État : ouverte, CONFLITS, 09/11. Ampleur : +385/−291, 42 fichiers. Changement de comportement pour `ClearColorConfig::None`.
- Risque 0.20.1 : élevé.
- Pour nous : vues multiples et `SubCameraView` plus propres, en gardant en tête le changement de comportement.

### 40. #26357, encodage de sortie HDR (MOYENNE)
- Apporte : le blit final encode chaque vue HDR pour l'écran (primaires, luminosité de référence, PQ, scRGB ou sRGB étendu).
- État : ouverte, fusionnable, 07/11. Ampleur : +284/−23, 12 fichiers.
- Risque 0.20.1 : moyen ; utile seulement sur écran HDR.
- Pour nous : sortie HDR seulement, si l'on vise ce type d'écran.

### 41. #26358, lecture de l'état HDR de l'écran (MOYENNE)
- Apporte : lit la luminosité de référence et le pic de l'écran fournis par l'OS, et les met à jour quand la fenêtre change d'écran. Fait partie de la même série HDR que #26357 (même auteur).
- État : ouverte, fusionnable, 31/10. Ampleur : +450/−90, 5 fichiers.
- Risque 0.20.1 : moyen ; à porter avec #26357.
- Pour nous : même réserve que #26357.

## 3. Conclusion

Les 5 PR qui apporteraient le plus au simulateur, dans l'ordre :

1. #26418 : moins de surcoût CPU de mise en file, avec des centaines de maillages (à porter avec #26095).
2. #26239 : occlusion GPU correcte avec résolution dynamique et viewports décalés.
3. #26634 : fusion des dispatchs indirects, utile pour l'eau et le verre.
4. #26588 : fuite GPU à chaque frame, correctif de 10 lignes.
5. #26208 : LUT d'atmosphère précises pour notre cycle jour-nuit (conflit à résoudre).

Ensuite viennent #26210 (exposition réelle) et #26175 (PBR OpenPBR, à suivre, sans portage avant fusion). Aucune PR de la tranche n'est sûre à porter sur 0.20.1 sans vérification : toutes ciblent `main`.
