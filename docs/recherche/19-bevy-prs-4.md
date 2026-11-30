# Bevy : PR ouvertes, tranche 4 (lignes 496 à 659 du export)

Périmètre : 164 PR ouvertes de `bevyengine/bevy`, numéros 7929 à 19559, lues depuis `bevy-prs.jsonl` (lignes 496 à 659).
Méthode : pertinence d'après titre et étiquettes pour les 164 PR. Pour les 18 PR HAUTE ou MOYENNE, description lue via `gh pr view` (titre, corps tronqué, lignes ajoutées et supprimées, fichiers, brouillon, revue, étiquettes).
Cible : Bevy 0.20.1 épinglé. Aucune PR n'a été testée sur 0.20.1 ni clonée. Les états `mergeable` renvoyés par `gh` valent `UNKNOWN` pour toutes les PR lues. L'étiquette `S-Merge-Conflicts` est présente sur presque toutes : toutes sont à reporter à la main.

## (1) Tableau complet

Pertinence : HAUTE, MOYENNE, FAIBLE, AUCUNE.

| N° | Titre court | Pertinence |
|---|---|---|
| 19559 | Object-centered text layout | FAIBLE |
| 19491 | Bundle refactor (Option, Box dyn Bundle) | FAIBLE |
| 19489 | Single et Populated échouent au lieu de sauter | FAIBLE |
| 19485 | Erreur si même label d'asset ajouté deux fois | FAIBLE |
| 19484 | Assets::get_many | FAIBLE |
| 19473 | Componentiser QueryState interne | FAIBLE |
| 19463 | ZIndex, YSort, SortBias (2D) | AUCUNE |
| 19457 | Exemple barre de vie | AUCUNE |
| 19456 | Composants partagés | FAIBLE |
| 19450 | Maintenance du passage de build du planning | AUCUNE |
| 19446 | Diagnostics frame_count déplacés dans un plugin | FAIBLE |
| 19445 | Erreur si `#[entities]` mal placé | AUCUNE |
| 19438 | Découpage de la détection de changement du texte | FAIBLE |
| 19415 | Fonction de mesure de texte | FAIBLE |
| 19344 | Style des nœuds feuilles UI et barres de défilement | MOYENNE |
| 19340 | Rotation des images UI | FAIBLE |
| 19208 | Configuration des SystemParam | FAIBLE |
| 19187 | Correction de AssetServer::load_with_settings | FAIBLE |
| 19176 | MeshRayCast cast_ray sans mut | FAIBLE |
| 19168 | GlobalVolume met à jour les sinks audio en cours | MOYENNE |
| 19153 | Composants à valeur fragmentée | FAIBLE |
| 19152 | Refonte du sparse set de composants | MOYENNE |
| 19135 | Macro select_type de bevy_reflect | AUCUNE |
| 19133 | Sortir std::Path de bevy_asset | FAIBLE |
| 19096 | Mise en cache des colonnes de composants dans les archétypes | MOYENNE |
| 19095 | Test des filtres de mipmap | FAIBLE |
| 19070 | Support no_std minimal de bevy_asset | FAIBLE |
| 19064 | Panique à la spécialisation de matériaux spawnés en PostUpdate | MOYENNE |
| 19063 | Ids de colonnes dans les tables pour sauter les cartes de composants | MOYENNE |
| 18992 | Marquer comme modifiés les composants après retrait de Disabled | FAIBLE |
| 18970 | Docs spécifiques au web pour CursorGrabMode | FAIBLE |
| 18954 | Transitions d'animation avec plusieurs animations actives | FAIBLE |
| 18936 | Support de toutes les cibles de surface wgpu | FAIBLE |
| 18925 | Éléments génériques pour RelationshipSourceCollection | AUCUNE |
| 18911 | Requirements de composants (Default ou struct unitaire) | AUCUNE |
| 18885 | Désérialiseur de types : repli sur les chemins courts | AUCUNE |
| 18863 | Padding des uniforms shader pour WebGL2 | FAIBLE |
| 18800 | Variante Invalid pour AssetId | FAIBLE |
| 18788 | Détection de changement par colonne pour composants immuables | FAIBLE |
| 18786 | Serialize/Deserialize pour Hashed | AUCUNE |
| 18767 | Composants hérités et prefabs | FAIBLE |
| 18743 | Réduire la dépendance de la vue mesh aux ressources liées | FAIBLE |
| 18723 | Réexport de la crate uuid | AUCUNE |
| 18674 | Interpolation unifiée | FAIBLE |
| 18625 | System pour Box<dyn System> | FAIBLE |
| 18585 | run_if_dyn chaînable | FAIBLE |
| 18574 | Test de transition d'animation | FAIBLE |
| 18548 | Asset::get_mut_untracked et map_asset_unchanged | FAIBLE |
| 18527 | resource_scope_by_id | FAIBLE |
| 18489 | Refactor de la construction de LightingInput (PBR) | FAIBLE |
| 18487 | Lints et imports de bevy_gizmos | FAIBLE |
| 18422 | Exemple multi_window_camera_ui | FAIBLE |
| 18370 | Infobulle des composants requis sur docs.rs | AUCUNE |
| 18356 | abort et exit sur toutes les plateformes | AUCUNE |
| 18353 | Module io dans bevy_platform_support | AUCUNE |
| 18262 | Attachements d'os (bone attachments) | FAIBLE |
| 18246 | Erreurs de surface lors du redimensionnement sous WSL2 | FAIBLE |
| 18234 | Méthodes get_many_entities séparées | AUCUNE |
| 18226 | Dependabot : smol_str | AUCUNE |
| 18211 | ReflectClone | AUCUNE |
| 18207 | Réintroduction des lumières ambiantes remplacées par les environment maps | MOYENNE |
| 18194 | Test des transformations de mesh | FAIBLE |
| 18162 | Combiner Query et QueryLens | FAIBLE |
| 18156 | LeafNode : interdire les enfants Node | FAIBLE |
| 18046 | Scènes de type deferred_rendering dans le testbed 3D | FAIBLE |
| 17989 | Génération de tangentes Gram-Schmidt rapide | FAIBLE |
| 17947 | Bug de désérialisation de OptionVisitor | AUCUNE |
| 17929 | Améliorations de ComputedNodeTarget | FAIBLE |
| 17907 | ComputedNode.logical_size() | FAIBLE |
| 17861 | TypePath::crate_version | AUCUNE |
| 17847 | Retrait de l'id de PointerId::Touch | FAIBLE |
| 17836 | Exemple de documentation : composant réflexif | AUCUNE |
| 17821 | Sections par trait sur docs.rs | AUCUNE |
| 17808 | Découpage de PointerId (id et PointerKind) | FAIBLE |
| 17771 | Nombre minimal de threads pour TaskPoolOptions | FAIBLE |
| 17769 | Exemple de système de prefabs | FAIBLE |
| 17726 | Correction du clonage avec plusieurs linked_spawn | FAIBLE |
| 17705 | Docs de build mobile | AUCUNE |
| 17622 | SceneMapSerializer accepte Box<dyn Reflect> | AUCUNE |
| 17608 | Requête par valeur indexée de composant | FAIBLE |
| 17588 | Création de OrthographicProjection::area | FAIBLE |
| 17527 | Exemple d'échantillonnage stochastique de texture | MOYENNE |
| 17377 | Limite de load_internal concurrents (descripteurs de fichiers) | MOYENNE |
| 17316 | Clonage complet du monde | FAIBLE |
| 17208 | scale_factor_override ignoré à la création de fenêtre | MOYENNE |
| 17197 | EntityMapper faillible | AUCUNE |
| 17140 | Exigences de sûreté de *_assume_mut | AUCUNE |
| 17036 | System Yielding | FAIBLE |
| 16886 | Backend de picking pour Text2d | FAIBLE |
| 16789 | Far culling avec PerspectiveProjection | HAUTE |
| 16754 | Macro reflect_fn! | AUCUNE |
| 16732 | Mise à jour des rectangles de clip dans ui_layout_system | FAIBLE |
| 16728 | Documentation du groupe par défaut des plugins | AUCUNE |
| 16598 | PlaybackMode déplacé dans AudioPlayer | FAIBLE |
| 16564 | Cache d'ArchetypeId dans QueryManyIter | FAIBLE |
| 16560 | Helper include_entity sur les itérateurs de requête | AUCUNE |
| 16507 | Correction de la symétrie de la réflexion | AUCUNE |
| 16383 | Gestion des changements de hiérarchie dans bevy_ui/layout | FAIBLE |
| 16365 | Polices système | FAIBLE |
| 16362 | Mappings internes de bevy_ui/layout | FAIBLE |
| 16275 | System::system_metas | AUCUNE |
| 16004 | PressedButtons dans PickingInteraction | FAIBLE |
| 15923 | Outils de parcours de l'arbre UI | FAIBLE |
| 15880 | Accès disjoints dans QueryData | FAIBLE |
| 15813 | Assets en Arc | FAIBLE |
| 15724 | Ray casting sur formes primitives | FAIBLE |
| 15532 | Traits de cast pour types enveloppes (Box) | AUCUNE |
| 15416 | API world et commands pour child_builders | AUCUNE |
| 15359 | Verrouillage d'assets | FAIBLE |
| 15131 | Désérialisation des dynamiques | AUCUNE |
| 14928 | Suppression du sparse set dans le stockage Table | MOYENNE |
| 14879 | Bornes Self: Sized sur Bundle | AUCUNE |
| 14654 | Sous-ensemble de formats de texture pour le rendu | FAIBLE |
| 14162 | VisitAssetDependencies pour HashSet et HashMap | FAIBLE |
| 13794 | Durée de vie de derive(SystemParam) | AUCUNE |
| 13607 | QueryRecursive | FAIBLE |
| 13543 | Helper de chargement de dossier d'assets | FAIBLE |
| 13448 | Suppression des sparse sets dans Archetype et Table | MOYENNE |
| 13357 | Gestion de ModifiersChanged (winit) | FAIBLE |
| 13253 | Diff de réflexion | AUCUNE |
| 13219 | Stepping : sets de systèmes ignorables | AUCUNE |
| 13050 | Exemple de plusieurs sprites sous un parent | AUCUNE |
| 13048 | Retrait de crossbeam-channel | FAIBLE |
| 12939 | Conversion de couleur dans les shaders | FAIBLE |
| 12873 | Benchmark de l'exécuteur de planning | AUCUNE |
| 12869 | Optimisation du prochain task (exécuteur multithread) | FAIBLE |
| 12849 | Flag DownLevel pour les textures cube array (ombres ponctuelles) | FAIBLE |
| 12835 | Évaluation statistique de distributions spatiales | FAIBLE |
| 12789 | Réallocations des buffers d'accès | FAIBLE |
| 12690 | Panique wasm sans contexte GL (WebGL2) | FAIBLE |
| 12290 | Exemple de système générique | AUCUNE |
| 12241 | Refactor de build-templated-pages | AUCUNE |
| 12149 | Pas de panique dans le fetch ECS | FAIBLE |
| 12071 | Ne pas sérialiser Instant | AUCUNE |
| 11873 | TextureAtlasLoader | FAIBLE |
| 11834 | Exemple remote_asset_loader | FAIBLE |
| 11716 | Opacité UI | FAIBLE |
| 11656 | shader_prepass pour le deferred (adopté) | FAIBLE |
| 11647 | Performance des ombres (batching et tri) | HAUTE |
| 11646 | Reflect pour Box<[T]> | AUCUNE |
| 11625 | Dépréciation de #[reflect(Debug)] | AUCUNE |
| 11584 | Groupes de composants | FAIBLE |
| 11492 | Infrastructure parallèle minimale avec Rayon | FAIBLE |
| 11367 | Composition de composants | FAIBLE |
| 11249 | QueryParIter::map_collect | FAIBLE |
| 11183 | Itération dans la partie générique des drop | FAIBLE |
| 11155 | SystemMeta::new public | AUCUNE |
| 11137 | NoAsset, NoAssetLoader, NoProcess | FAIBLE |
| 11120 | Détection de changement au niveau colonne ou table | FAIBLE |
| 10793 | NonUniqueResource | AUCUNE |
| 10606 | Utilitaires AccessFilters | AUCUNE |
| 10481 | AssetMode::Processed avec Option<bool> | FAIBLE |
| 10333 | Clés de pipeline (macro PipelineKey) | MOYENNE |
| 10188 | Receiver plane depth bias (ombres, auto-ombrage) | HAUTE |
| 10169 | Masques de sprites | AUCUNE |
| 9929 | Reflect pour Box<T> | AUCUNE |
| 9908 | Exécuteur mono-thread dans les benchmarks | AUCUNE |
| 9654 | Benchmark du rendu UI | FAIBLE |
| 9323 | Chemins d'attributs par défaut dans bevy_reflect | AUCUNE |
| 9180 | init_resource_with | AUCUNE |
| 9122 | Ressources non Send hors du World | FAIBLE |
| 8976 | Schedules Main et Render à cadences réelles différentes | MOYENNE |
| 8953 | Fenêtres Wayland non prêtes traitées comme focalisées | FAIBLE |
| 7929 | Propagation des transforms dans FixedUpdate | MOYENNE |

Bilan du tableau : 3 HAUTE, 15 MOYENNE, les autres FAIBLE ou AUCUNE (164 au total).

## (2) À intégrer ou à suivre

Classement du plus utile au moins utile pour le simulateur. Toutes les PR sont non approuvées ; aucune n'a de statut « approuvée ». Lignes = additions + suppressions, d'après `gh`.

### 1. #16789 : Far culling avec PerspectiveProjection (HAUTE)
- **Ce qu'elle apporte** : le culling de visibilité tient compte du plan lointain pour les caméras perspectives ; aujourd'hui seuls les plans proches et latéraux comptent, si bien que des objets au-delà du plan lointain sont envoyés au GPU et écrêtés. `far()` passe de `f32` à `Option<f32>` (`None` pour la perspective, par défaut, = comportement actuel).
- **État** : non brouillon, pas de revue, `mergeable` inconnu, étiquettes `S-Merge-Conflicts` et `S-Adopt-Me` (personne n'a repris la PR). Créée en 2024 (reprise de #8205).
- **Ampleur** : +63 / -32, 8 fichiers.
- **Risque sur 0.20.1** : PR écrite pour une version antérieure ; conflits certains, à reporter à la main. Changement d'API cassant (`far` devient `Option`, `Frustum::from_clip_from_world_custom_far` change de signature) : notre code qui fixe `far` devra être adapté.
- **Pour nous** : réduit les appels de dessin sur les ~230 morceaux de terrain et les maillages lointains, sans changer le rendu visible. Gain CPU de visibilité à mesurer sur la carte intégrée.

### 2. #11647 : performance des ombres (HAUTE)
- **Ce qu'elle apporte** : tri des éléments d'ombre par identifiant de maillage et batching de matériaux pour les matériaux qui partagent la sortie du prepass de profondeur (le `StandardMaterial` opaque en fait partie, via `Material::shadow_material_key`). Les `ExtendedMaterial` ne sont pas groupés par défaut.
- **Mesures de l'auteur** : sur `many_cubes` avec ombres et matériaux distincts, de 2,5 à 12 images/s (x5) ; sur une scène réelle, de 50 à 64 images/s avec ombres, sans changement si le matériau est partagé.
- **État** : non brouillon, en attente de l'auteur (`S-Waiting-on-Author`), `S-Merge-Conflicts`, aucune revue.
- **Ampleur** : +107 / -14, 6 fichiers.
- **Risque sur 0.20.1** : code d'ombres de 2024 ; le pipeline d'ombres a probablement changé (cascades, extraction). Relecture et portage nécessaires. Le gain ne joue que si nos matériaux sont distincts et si notre matériau personnalisé déclare sa clé d'ombre.
- **Pour nous** : le terrain et les centaines de maillages ont des matériaux différents, c'est le cas qui gagne le plus. Gain attendu surtout sur la carte intégrée, où les ombres coûtent le plus ; à mesurer sur les deux machines.

### 3. #10188 : Receiver plane depth bias (HAUTE)
- **Ce qu'elle apporte** : corrige les bandes d'auto-ombrage (shadow acne) visibles avec les nouveaux filtrages PCF quand la surface est inclinée, en calculant le biais de profondeur selon le plan récepteur (méthode de Isidoro, implémentation de TheRealMJP). Les captures de l'auteur montrent les bandes avant, leur disparition après.
- **État** : non brouillon, pas de revue, `S-Adopt-Me`, `S-Merge-Conflicts`, label `C-Bug`.
- **Ampleur** : +264 / -109, 2 fichiers (shader et code Rust).
- **Risque sur 0.20.1** : le shader a probablement évolué ; l'implémentation est à rebaser. Changement de qualité d'ombre à valider visuellement sur le terrain.
- **Pour nous** : le terrain incliné (pentes des montagnes) est exactement le cas où les bandes apparaissent. Intérêt fort pour la qualité des ombres, pas pour les performances.

### 4. #19063 et #19096 : ids de colonnes et cache de colonnes dans les archétypes (MOYENNE, alternatives)
- **Ce qu'elles apportent** : préparent le passage des cartes de composants vers des tables de hachage (composants comme entités). Elles évitent une recherche de cartes de composants à chaque requête, la plus coûteuse pour `Table::columns` ; #19096 est présentée comme alternative à #19063. Les deux PR ne se combinent pas.
- **État** : non brouillons, en revue (`S-Needs-Review`), `S-Merge-Conflicts`, aucune revue.
- **Ampleur** : #19063 +364 / -154, 4 fichiers ; #19096 +385 / -164, 9 fichiers.
- **Risque sur 0.20.1** : cœur de l'ECS, très touché par les versions récentes ; à porter à la main. Pas de chiffres de performance dans le corps lu.
- **Pour nous** : utile si la simulation et le rendu gèrent beaucoup d'entités (terrain, arbres, planeurs). Gain à mesurer ; un bench sur notre scène reste à faire.

### 5. #19064 : panique à la spécialisation de matériaux pour les entités créées en PostUpdate (MOYENNE)
- **Ce qu'elle apporte** : corrige une panique quand une entité qui demande une spécialisation de matériau est créée en `PostUpdate`, avant le `CheckVisibility`. Déplace les systèmes `check_entities_needing_specialization` vers `Last`.
- **État** : non brouillon, `S-Adopt-Me`, `S-Merge-Conflicts`, étiquette `I-Crash`, aucune revue.
- **Ampleur** : +8 / -12, 2 fichiers : la PR la plus petite de la tranche.
- **Risque sur 0.20.1** : faible ; si le code de `PostUpdate` a changé, le déplacement de systèmes est à vérifier.
- **Pour nous** : la création de tuiles de terrain ou de planeurs en `PostUpdate` peut faire planter le jeu. Correction à faire dès qu'elle est portable.

### 6. #17377 : limite de `load_internal` concurrents (MOYENNE)
- **Ce qu'elle apporte** : un sémaphore limite les chargements d'assets simultanés pour rester sous la limite de descripteurs de fichiers du système. Testée sur iOS avec 1 500 images et 1 500 GLB, avec une limite de 127.
- **État** : non brouillon, `S-Waiting-on-Author`, `S-Merge-Conflicts`, étiquettes `C-Bug`, `O-iOS`.
- **Ampleur** : +34 / 0, 1 fichier.
- **Risque sur 0.20.1** : faible, petite modification ; la limite concerne surtout iOS. Sous Windows, le problème est peu probable.
- **Pour nous** : chargement par lots de tuiles de terrain et de maillages ; utile si le streaming charge des centaines de fichiers d'un coup.

### 7. #17208 : `scale_factor_override` ignoré à la création de fenêtre (MOYENNE)
- **Ce qu'elle apporte** : corrige la résolution de la première image quand un facteur d'échelle forcé est défini (la fenêtre était créée avec l'échelle du système).
- **État** : non brouillon, `C-Bug`, `S-Merge-Conflicts`, aucune revue.
- **Ampleur** : +15 / -3, 1 fichier.
- **Risque sur 0.20.1** : faible.
- **Pour nous** : utile si l'on fixe un facteur d'échelle pour le DPI ; sinon, sans effet.

### 8. #19168 : `GlobalVolume` met à jour les sinks audio en cours (MOYENNE)
- **Ce qu'elle apporte** : un système recalcule le volume des sinks audio en lecture (y compris spatiaux) quand `GlobalVolume` change. Corrige #18952. L'exemple `game_menu` utilise un curseur de volume qui agit en direct.
- **État** : non brouillon, `S-Needs-Review`, `S-Merge-Conflicts`, `S-Needs-Design`.
- **Ampleur** : +88 / -9, 4 fichiers.
- **Risque sur 0.20.1** : faible à moyen ; dépend de la structure des sinks audio, à vérifier.
- **Pour nous** : réglage du volume en direct (curseurs des réglages, son du vario).

### 9. #18207 : réintroduction des lumières ambiantes remplacées par des environment maps (MOYENNE)
- **Ce qu'elle apporte** : remplace la lumière ambiante uniforme par un éclairage par environment map (IBL), plus proche du physique. L'auteur justifie que le changement de rendu observé à l'époque venait de la physique plus juste, et non d'une régression.
- **État** : non brouillon, `CHANGES_REQUESTED` (revue demandant des changements), `M-Deliberate-Rendering-Change`, `S-Merge-Conflicts`.
- **Ampleur** : +405 / -280, 40 fichiers : la PR la plus large de la tranche qui touche au rendu.
- **Risque sur 0.20.1** : élevé ; changement de comportement d'éclairage par défaut. Attendre la version finale et un tri des modifications.
- **Pour nous** : éclairage ciel et atmosphère plus cohérent avec les matériaux PBR ; à suivre, pas à intégrer maintenant.

### 10. #17527 : exemple d'échantillonnage stochastique de texture (MOYENNE)
- **Ce qu'elle apporte** : un exemple de matériau qui répète une texture de façon stochastique pour éviter le motif visible de répétition (issue #13682). L'auteur indique que ce n'est pas une solution complète.
- **État** : non brouillon, `S-Needs-Review`, `S-Merge-Conflicts`.
- **Ampleur** : +174 / 0, 5 fichiers, exemple seulement.
- **Risque sur 0.20.1** : faible à partir de l'exemple ; le code du shader est à relire.
- **Pour nous** : pistes contre la répétition des textures de sol sur de grandes surfaces ; à reprendre comme idée plutôt que comme dépendance.

### 11. #19344 : style des nœuds feuilles UI et barres de défilement (MOYENNE)
- **Ce qu'elle apporte** : bordures et marges sur les nœuds feuilles, mise à l'échelle des images, rendu de barres de défilement (piste et curseur), avec clipping recalculé.
- **État** : non brouillon, `S-Needs-Review`, `S-Merge-Conflicts`, `X-Contentious` (sujet controversé).
- **Ampleur** : +1 211 / -333, 14 fichiers : très large.
- **Risque sur 0.20.1** : élevé ; la PR touche au layout UI. Les tailles de barres sont des constantes (pas de réglage en pixels).
- **Pour nous** : menus de réglages avec longues listes. Utile plus tard, pas maintenant.

### 12. #14928 : suppression du sparse set dans le stockage Table (MOYENNE)
- **Ce qu'elle apporte** : remplace l'index `ImmutableSparseSet<ComponentId>` de `Storage::Table` par deux vecteurs triés en parallèle ; préparation des relations (ids de composants très élevés).
- **État** : non brouillon, `S-Waiting-on-Author`, `S-Merge-Conflicts`, `S-Needs-Benchmarking` (pas encore de benchmarks).
- **Ampleur** : +416 / -128, 12 fichiers.
- **Risque sur 0.20.1** : moyen ; cœur de l'ECS.
- **Pour nous** : pas de gain démontré ; à suivre pour les relations, pas pour le simulateur.

### 13. #19152 : refonte du sparse set de composants (MOYENNE, brouillon)
- **Ce qu'elle apporte** : une table de correspondance entre lignes d'entités et lignes du sparse set, sans suppression par permutation, et une colonne allégée (`ThinColumn`). Vise des insertions et suppressions plus rapides.
- **État** : brouillon (`d` vrai), WIP ; l'auteur annonce benchmarks et tests à venir.
- **Ampleur** : +406 / -616, 5 fichiers.
- **Risque sur 0.20.1** : élevé ; brouillon à l'API instable.
- **Pour nous** : le sparse set sert aux composants insérés et retirés souvent (ex. marqueurs d'état des planeurs) ; gain non démontré. À suivre.

### 14. #13448 : suppression des sparse sets dans Archetype et Table (MOYENNE, brouillon)
- **Ce qu'elle apporte** : prépare les relations en retirant les sparse sets d'Archetype et de Table : le nombre de composants va exploser avec les relations.
- **État** : brouillon, `X-Contentious`, `S-Waiting-on-Author`, `S-Merge-Conflicts`.
- **Ampleur** : +75 / -79, 5 fichiers.
- **Risque sur 0.20.1** : élevé ; ordre d'itération non garanti (tests fragiles).
- **Pour nous** : aucun intérêt direct. À suivre seulement si l'on utilise les relations.

### 15. #10333 : clés de pipeline (macro PipelineKey) (MOYENNE, brouillon)
- **Ce qu'elle apporte** : remplace les clés de pipeline en champs de bits par des types dérivables (`PipelineKey`), avec clés dynamiques et clés systèmes.
- **État** : brouillon, `X-Contentious`, `S-Merge-Conflicts`.
- **Ampleur** : +3 436 / -1 730, 64 fichiers : énorme.
- **Risque sur 0.20.1** : très élevé ; réécriture transverse du rendu.
- **Pour nous** : utile seulement pour un moteur de rendu modulaire ; à ne pas porter.

### 16. #8976 : Schedules Main et Render à cadences réelles différentes (MOYENNE)
- **Ce qu'elle apporte** : découple la cadence du schedule principal (simulation) de celle du rendu, via la fonction runner et `SubApp::extract`.
- **État** : non brouillon, `S-Waiting-on-Author`, `X-Needs-SME` (expert requis), empilée sur #8961, `S-Merge-Conflicts`. Créée en 2023.
- **Ampleur** : +235 / -146, 44 fichiers.
- **Risque sur 0.20.1** : très élevé ; dépend d'une PR parente non lue ici et d'une architecture de runner qui a changé.
- **Pour nous** : pertinent si la simulation doit tourner à une cadence découplée du rendu (non vérifié dans le dépôt : le mode de cadence actuel de `fg-sim` n'a pas été relu). À suivre, pas à porter.

### 17. #7929 : propagation des transforms dans FixedUpdate (MOYENNE)
- **Ce qu'elle apporte** : ajoute la propagation de `GlobalTransform` dans `FixedUpdate` (issue #7836).
- **État** : non brouillon, `S-Blocked` (bloquée ; cause non vérifiée), `S-Waiting-on-Author`, `S-Merge-Conflicts`. Créée en 2023.
- **Ampleur** : +21 / -20, 1 fichier.
- **Risque sur 0.20.1** : moyen ; la propagation des transforms a pu changer depuis 2023 ; la PR ne sera pas fusionnée telle quelle.
- **Pour nous** : utile si des systèmes en `FixedUpdate` doivent lire des `GlobalTransform` à jour à chaque pas. Le dépôt n'a pas été relu pour savoir si c'est le cas : à vérifier avant tout portage.

### Non lues en détail
Toutes les PR HAUTE et MOYENNE ont été lues. Les PR FAIBLE et AUCUNE ne sont pas décrites (tableau uniquement).

## (3) Conclusion : les 5 PR qui apporteraient le plus

1. **#16789** : far culling pour la perspective. Réduit les appels de dessin sur le terrain lointain ; petit diff, mais à rebaser et à adapter à l'API `far` (`Option`).
2. **#11647** : batching et tri des ombres. Gain mesuré x5 dans un cas synthétique, +28 % sur une scène réelle ; matériaux distincts nécessaires, donc terrain et maillages concernés.
3. **#10188** : biais par plan récepteur. Corrige l'auto-ombrage sur les pentes, donc la qualité des ombres sur le relief.
4. **#19063** (ou alternative **#19096**) : ids de colonnes ECS. Accélère les requêtes sur beaucoup d'entités ; à mesurer.
5. **#19064** : correction d'une panique de spécialisation de matériaux. Petit diff, risque de crash réel pour la création d'entités en `PostUpdate`.

Remarque : toutes ces PR sont anciennes (2023 à 2025), non approuvées, avec conflits à résoudre ; elles ne se fusionnent pas telles quelles sur 0.20.1. Il faut les porter à la main, en repartant de leur idée, et mesurer sur les machines cibles avant d'intégrer.

## (4) Rapport court

- Tranche : 164 PR lues (lignes 496 à 659), toutes classées ; 0 non lue parmi HAUTE et MOYENNE.
- HAUTE : 3 (#16789, #11647, #10188). MOYENNE : 15.
- Les 5 meilleures : #16789 (far culling), #11647 (batching ombres), #10188 (biais ombres), #19063 ou #19096 (colonnes ECS), #19064 (crash matériaux).
- Aucune PR n'est approuvée ; #18207 a des modifications demandées ; toutes portent `S-Merge-Conflicts`.
- Aucune PR n'a été compilée ni testée sur 0.20.1 ; les mesures sont celles des auteurs.
- Fichier : `C:\Users\mathi\Documents\planeur\docs\recherche\19-bevy-prs-4.md`.
