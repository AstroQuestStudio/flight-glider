# 19 — Les 659 pull requests ouvertes de Bevy : ce qui peut servir au simulateur

*30/11/2026. Quatre agents ont trié les 659 PR ouvertes de `bevyengine/bevy` (liste du jour, tranches de 165 lignes) ; les rapports détaillés sont `19-bevy-prs-1.md` à `19-bevy-prs-4.md` (tableaux complets, résumés, risques). **Rien n'a été compilé ni essayé** : les chiffres de performance sont ceux des auteurs des PR.*

## Ce qu'il faut savoir d'abord
- **Nous sommes déjà sur la dernière version publiée** : Bevy 0.20.1 (28/10/2026). Les versions suivantes (0.21) sont en cours sur `main`.
- **Aucune** de ces PR n'est dans la 0.20.1, presque toutes portent des conflits avec `main` (et plus encore avec le tag 0.20.1), aucune n'est approuvée au sens strict. Intégrer = **porter à la main sur une copie locale de Bevy 0.20.1** (`[patch.crates-io]` vers un dépôt `vendor/bevy`), puis mesurer.
- **Coût d'une modification de Bevy : une recompilation d'environ une heure** (plus sur la machine bridée). On regroupe donc les correctifs par lots, et on ne porte une PR que si une mesure montre que le problème existe chez nous.
- Bilan des tris : **23 PR de pertinence haute, 89 moyenne** sur 659 ; le reste ne nous concerne pas (UI, 2D, WASM, Linux, outils…).

## Candidats, du plus rentable au moins rentable pour nous

### Petits et peu risqués (à porter en premier, en lot)
| PR | Apporte | Pour nous |
|---|---|---|
| #26588 | corrige une fuite de ressource GPU à chaque image (+2/−8 lignes) | stabilité sur de longs vols |
| #19064 | corrige une panique de spécialisation de matériaux créés en `PostUpdate` (8 lignes) | nos morceaux de terrain et cellules de bâti sont créés en cours de vol |
| #22568 | demande à la carte quels niveaux de MSAA elle supporte | réglages graphiques qui s'adaptent à la carte (NVIDIA, Intel…) |
| #24427 | anticrénelage spéculaire (option désactivée par défaut) | **verrière, composite, cadre du cockpit : reflets qui scintillent** |
| #24954 | corrige les décalcomanies sur pentes raides | c'est ce que voit le pilote qui regarde le sol |
| #16789 | « far culling » en perspective | moins d'appels de dessin sur le terrain lointain |

### Moyens (à porter ensuite, si les mesures le justifient)
| PR | Apporte | Pour nous |
|---|---|---|
| #26418 (avec #26095) | cache des groupes de liaison GPU : moins de coût CPU de mise en file avec beaucoup de maillages | **attaque directement notre plancher CPU de rendu (~1,5 ms à 720p, 228 morceaux + cellules)** |
| #11647 | regroupement et tri des ombres (×5 en synthétique, +28 % sur une scène réelle d'après l'auteur) | ombres dynamiques du profil « ultra » |
| #10188 | biais d'ombre par plan récepteur | auto-ombrage sur les pentes du relief |
| #22316 (partie 1) | exclure des passes les objets sans ombre | coût des ombres dynamiques |
| #26030 | garde les attributs de sommets quantifiés : mémoire de sommets ÷ 2,4 pour les glTF concernés | cockpit et modèles du planeur (glTF) |
| #24280 (avec #25226) | texture principale configurable : suréchantillonnage et résolution dynamique | clé d'un FSR/DLSS-like et de la résolution dynamique ; brouillon très risqué |
| #21448 | `SubCameraView` (vues hors axe) | **plusieurs vidéoprojecteurs** : à vérifier d'abord ce que la 0.20.1 fait déjà (le type existe, la PR en change l'API) |

### Gros (à suivre, pas de portage avant leur fusion)
| PR | Apporte | Pourquoi on attend |
|---|---|---|
| #25978 | instanciation GPU complète (`GpuBatchedMesh3d`, 2 300 lignes) | **arbres et bâtiments en instances** : gain structurel, mais revue en attente |
| #22557 | priorités de transfert GPU | streaming du terrain sans à-coups ; portage lourd |
| #26239 | occlusion culling GPU avec résolution dynamique | utile avec le suréchantillonnage ; dépend d'autres PR |
| #26208 | tables d'atmosphère précises (cycle jour-nuit) | notre soleil mobile ; conflit à résoudre |
| #22272 | ombres douces PCSS | code MIT tiers à vérifier (licence) |
| #26175 | matériau OpenPBR | **verre, composite, vernis réalistes** ; 55 fichiers, changement d'API, à suivre |
| #25874, #19063 / #19096 | propagation des transformations, colonnes ECS plus rapides | beaucoup d'entités ; à mesurer |

## Plan retenu
1. **Mesurer d'abord** (machine reposée, `--bench --profil`) où est le coût CPU de rendu avec SMAA et les nouveaux modules : si le goulot est la mise en file de maillages, porter #26418 + #26095 ; sinon ne rien porter.
2. **Un lot de petits correctifs** (#26588, #19064, #22568, #24427, #24954, #16789) dans un dépôt `vendor/bevy` épinglé sur 0.20.1, une seule recompilation, mesure avant et après.
3. **Ombres dynamiques** (#11647, #10188, #22316) seulement pour le profil « ultra », après les packs de matériaux.
4. **Suivre** `#25978` (instances GPU), `#26175` (OpenPBR), `#24280` (suréchantillonnage) : on les adopte à la sortie de la 0.21 plutôt que de les porter.
5. **Ne rien porter sans mesure** : une PR non mesurée sur nos deux machines (Iris Xe et carte dédiée) n'entre pas.

**Suite (31/12/2026)** : `vendor/bevy_pbr` existe (voir `vendor/README.md`). #26588 y est reportée après mesure dans le
jeu ; le besoin de #24427 (anticrénelage des reflets) y est couvert par quelques lignes à nous.

## Limites de ce tri
- Les PR de pertinence faible ou nulle n'ont été lues que sur le titre et les étiquettes.
- L'état de revue lu (`mergeable`, `reviewDecision`) est relatif à `main`, pas au tag 0.20.1.
- Certaines étiquettes sont obsolètes (par exemple #25978 porte `S-Merge-Conflicts` alors que GitHub la dit fusionnable).
- Des dépendances entre PR sont signalées sans avoir été lues (#26240 et #26241 sur #26239, #26211 sur #26210, #26030 sur #25954…).
