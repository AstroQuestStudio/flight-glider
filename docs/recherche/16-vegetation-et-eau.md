# 16 — Végétation et eau réelles (BD TOPO, IGN)

*Rédigé le 30/11/2026. Ce qui est vérifié, ce qui ne l'est pas.*

## Source et licence
- **Donnée** : BD TOPO® de l'IGN, servie par la Géoplateforme (`https://data.geopf.fr/wfs/ows`, service WFS 2.0.0, projection Lambert-93 EPSG:2154, sortie `application/json`). Même service et même méthode que le bâti (`tools/telecharger-bati.ps1`).
- **Licence** : Licence Ouverte Etalab 2.0 (voir `12-relief-ign.md`). Mention à conserver : « Source : IGN ». **Non vérifié** : les quotas du service Géoplateforme pour un usage intensif. Aucune donnée n'est versionnée (`data/` est ignoré).

## Couches et attributs (vérifiés par `DescribeFeatureType` le 30/11/2026)
Les noms viennent d'une requête réelle `GetCapabilities` / `DescribeFeatureType`, pas de la mémoire.

| Dossier | Couche WFS | Géométrie | Attributs téléchargés |
|---|---|---|---|
| `data/vegetation/` | `BDTOPO_V3:zone_de_vegetation` | `MultiSurface` (rendue en `MultiPolygon`) | `cleabs`, `nature` |
| `data/eau/` | `BDTOPO_V3:surface_hydrographique` | `MultiSurface` (`MultiPolygon`) | `cleabs`, `nature`, `persistance`, `position_par_rapport_au_sol` |
| `data/cours_eau/` | `BDTOPO_V3:troncon_hydrographique` | `Curve` (`LineString`, avec altitude Z) | `cleabs`, `nature`, `persistance`, `position_par_rapport_au_sol`, `classe_de_largeur` |

- **Il n'y a pas d'attribut `largeur`** sur les tronçons : seulement `classe_de_largeur` (texte). La largeur numérique de `River::width_m` est donc **approchée** (milieu de classe, NON VÉRIFIÉ ; voir plus bas).
- Les autres attributs existent (`etat_de_l_objet`, `statut`, `sens_de_l_ecoulement`, `navigabilite`, `salinite`, toponymes…) mais ne sont pas téléchargés. `persistance` (`Permanent` / `Intermittent`) l'est mais `fg-zone` ne l'utilise pas encore.
- Couches voisines non téléchargées : `detail_hydrographique` (sources, cascades…), `noeud_hydrographique`.

## Ce que fait le code
- `tools/telecharger-sols.ps1` : même structure que le bâti (carrés de 6,4 km identiques au relief, pagination `startIndex`/`count` triée par `cleabs`, fichier écrit seulement quand toutes les pages sont reçues, reprise possible, `origine.txt` copié dans chaque dossier). `-Dossier` désigne le dossier de données (contient `mnt\origine.txt`, reçoit `vegetation\`, `eau\`, `cours_eau\`) ; `-Couches` limite aux couches voulues ; `-IxMin/-IxMax/-IyMin/-IyMax` étendent la zone (par défaut les 4 tuiles autour de l'origine).
- `fg-zone::vegetation` : `Forest`, `WaterBody`, `River`, `load_forests`, `load_water`, `load_rivers` (dédoublonnage par `cleabs`, `Polygon` / `MultiPolygon` / `LineString` / `MultiLineString`, JSON invalide refusé par `Err`, jamais de panique), `point_in_rings` (règle pair-impair, trous exclus), index spatiaux `forest_grid` / `water_grid` / `river_grid` (un objet est rangé dans **toutes** les cellules que touche sa boîte, contrairement au bâti rangé par centroïde), `tree_profile`, `scatter_trees`, `width_of_class`. Le code de lecture partagé vient de `fg-zone::bati` (`open_dir`, `read_ring`, `number`).
- **Anneaux** : un polygone garde son anneau extérieur **et ses trous** (le bâti, lui, comble les cours intérieures). Un `MultiPolygon` donne un objet par polygone (`cleabs`, `cleabs#1`…).
- **Tronçons souterrains** : `position_par_rapport_au_sol = "-1"` (14 tronçons, tous de nature `Conduit buse`) sont écartés. L'interprétation « -1 = souterrain » est déduite de cette coïncidence et du sens courant de l'attribut ; **non vérifiée dans la documentation IGN**.
- **Ensemencement** (`scatter_trees`) : un arbre candidat par case d'une grille de pas `spacing_m` ancrée à l'origine, position tirée par `fg_base::hash_cell(seed, i, j, sel)` (jitter de 10 % à 90 % de la case), gardé s'il est dans le polygone et dans la cellule demandée (intervalles semi-ouverts). Position, hauteur et type ne dépendent que de `(seed, i, j)` et du polygone : deux cellules voisines ne dupliquent ni ne perdent aucun arbre (testé, y compris avec des bords sur la grille). Densité ≈ 1 arbre par `spacing_m²`.

### Valeurs NON VÉRIFIÉES
La BD TOPO ne donne aucune hauteur de végétation. Les valeurs ci-dessous sont des ordres de grandeur à l'estime, à remplacer par des mesures (MNH issu du LiDAR HD de l'IGN, par exemple) :

| `nature` | Type | Hauteur (m) |
|---|---|---|
| `Forêt fermée de feuillus` | feuillu | 12 à 25 |
| `Forêt fermée de conifères` | conifère | 12 à 25 |
| `Forêt fermée mixte` | 50 % / 50 % par arbre | 12 à 25 |
| `Forêt ouverte` | mélange | 8 à 15 |
| `Bois` | mélange | 8 à 20 |
| `Peupleraie` | feuillu | 18 à 25 |
| autre `Forêt…` | mélange | 8 à 20 |
| `Haie`, `Vigne`, `Verger`, `Lande ligneuse`, autre | **aucun arbre** | — |

Largeurs de cours d'eau (milieu de classe, NON VÉRIFIÉ) : `Entre 0 et 5 m` 2,5 m ; `Entre 5 et 15 m` 10 m ; `Entre 15 et 50 m` 30 m (classe non rencontrée sur nos tuiles, valeur supposée) ; `Plus de 50 m` 60 m (arbitraire, classe ouverte) ; `Sans objet` / `En attente de mise à jour` / absente : 2,5 m.

## Mesures sur les 4 tuiles autour de Lyon-Corbas (ix, iy ∈ {-1, 0})

### Tailles des fichiers
| Dossier | −1_−1 | 0_−1 | −1_0 | 0_0 | Total |
|---|---|---|---|---|---|
| `vegetation` | 3,19 Mo | 3,03 Mo | 1,92 Mo | 1,67 Mo | **9,81 Mo** (10 287 023 octets) |
| `eau` | 0,23 Mo | 0,03 Mo | 0,20 Mo | 0,12 Mo | **0,58 Mo** (603 640 octets) |
| `cours_eau` | 0,28 Mo | 0,32 Mo | 0,03 Mo | 0,01 Mo | **0,63 Mo** (660 479 octets) |

Total ≈ **11 Mo** (seuil fixé : 150 Mo).

### Comptes
| Couche | Objets reçus (4 tuiles) | Doublons (même `cleabs`) | Uniques |
|---|---|---|---|
| `zone_de_vegetation` | 4 738 | 79 | **4 659** (4 659 polygones, 132 trous, 0 géométrie invalide) |
| `surface_hydrographique` | 376 | 6 | **370** (13 trous) |
| `troncon_hydrographique` | 588 | 13 | **575**, dont 14 souterrains écartés, soit **561** gardés |

Par tuile (objets reçus, doublons compris) : végétation 1 515 / 1 231 / 1 055 / 937 ; eau 78 / 34 / 151 / 113 ; tronçons 301 / 244 / 36 / 7 (ordre −1_−1, 0_−1, −1_0, 0_0).

### Valeurs de `nature` rencontrées (comptes par `cleabs` unique)
**`zone_de_vegetation`** (4 659) :

| `nature` | Nombre |
|---|---|
| `Haie` | 2 323 |
| `Bois` | 1 894 |
| `Forêt fermée de feuillus` | 295 |
| `Lande ligneuse` | 37 |
| `Forêt ouverte` | 36 |
| `Verger` | 35 |
| `Peupleraie` | 22 |
| `Forêt fermée mixte` | 11 |
| `Forêt fermée de conifères` | 4 |
| `Vigne` | 2 |

Seuls 2 262 zones sur 4 659 (`Bois`, `Forêt…`, `Peupleraie`) reçoivent des arbres ; près de la moitié sont des haies. Les conifères sont rares sur ces tuiles (4 zones fermées de conifères, plus les mélanges).

**`surface_hydrographique`** (370) : `Réservoir-bassin` 205, `Retenue` 82, `Réservoir-bassin d'orage` 55, `Ecoulement naturel` 12, `Mare` 10, `Plan d'eau de gravière` 4, `Retenue-barrage` 1, `Retenue-bassin portuaire` 1. `persistance` : `Intermittent` 258, `Permanent` 112. `position_par_rapport_au_sol` : `0` pour les 370.

**`troncon_hydrographique`** (575 uniques avant écartement des souterrains) : `Ecoulement naturel` 513, `Canal` 33, `Conduit buse` 14, `Retenue-barrage` 5, `Retenue` 3, `Ecoulement canalisé` 3, `Réservoir-bassin d'orage` 2, `Réservoir-bassin` 1, `Retenue-bassin portuaire` 1. `persistance` : `Intermittent` 430, `Permanent` 145. `position_par_rapport_au_sol` : `0` ×561, `-1` ×14. `classe_de_largeur` : `Entre 0 et 5 m` 527, `Entre 5 et 15 m` 23, `Sans objet` 9, `Plus de 50 m` 8, `En attente de mise à jour` 8. Après écartement : 17 largeurs par défaut (`Sans objet` + `En attente`).

### Chargement et ensemencement
Test `#[ignore]` `mesure_sur_les_vraies_donnees` (`FG_DATA=<dossier data du dépôt principal> cargo test -j 1 -p fg-zone mesure_sur_les_vraies_donnees -- --ignored --nocapture`) : les trois dossiers se chargent en ≈ 190 ms (machine de développement, mode `dev` optimisé) ; étendue de la végétation x ∈ [−7 474 ; 8 414], y ∈ [−7 359 ; 7 192] m en repère local. Ensemencement d'une cellule de 200 m dans la plus grande forêt réelle (pas 8 m) : 49 arbres, ≈ 1,4 ms.

## Limites connues
- **Hauteurs, types et densité des arbres : inventés** (voir le tableau NON VÉRIFIÉ). Aucun lien avec les vrais arbres ; la BD TOPO n'a que des contours et une `nature`. Le LiDAR HD / un MNH donnerait des hauteurs réelles.
- **Haies, vignes, vergers, landes** : pas d'arbres de haute tige ; leur rendu (arbustes, rangs) reste à décider. Elles représentent 51 % des zones de végétation (2 397 sur 4 659).
- **Largeurs de cours d'eau** : classes, pas des mesures ; la classe `Plus de 50 m` est fixée à 60 m à l'estime. Les ruisseaux intermittents (75 % des tronçons) sont tracés comme permanents.
- **Altitude de l'eau** : non traitée. Les tronçons portent un Z (ignoré) ; le rendu devra poser l'eau sur le relief (RGE ALTI à 25 m) et gérer les ponts et les rives. Les surfaces d'eau ne sont pas triangulées (le `triangulate` du bâti ne gère pas les trous).
- **Cohérence entre couches** : non vérifiée (arbres sous un bâtiment, sur une route ou dans l'eau ; bâti et forêt peuvent se recouvrir).
- **Détail de la BD TOPO** : la végétation est cartographiée sur des critères de saisie IGN (seuils de surface) ; des bosquets et des arbres isolés manquent, et le millésime de saisie varie d'une zone à l'autre. `DescribeFeatureType` ne donne pas la date de la donnée.
- **Coût de `scatter_trees`** : O(cases × sommets du polygone) par appel, sans accélération par anneau ; à appeler par cellule de quelques centaines de mètres, avec `forest_grid`. Plafond de 2^24 cases par appel (liste vide au-delà).
- **Pas de rendu** : ce document et `fg-zone::vegetation` ne fournissent que les données ; rien n'est branché dans `fg-rendu`.
