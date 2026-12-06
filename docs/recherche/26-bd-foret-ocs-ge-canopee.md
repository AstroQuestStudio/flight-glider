# 26 — BD Forêt V2, OCS GE et hauteur de canopée (MNH LiDAR HD)

*Mesuré le 06/12/2026 sur la Géoplateforme (`data.geopf.fr`). Objet : choisir les sources pour l'essence des arbres, la classe de sol et la hauteur des arbres, à la place de la couleur de la photo et du type seul de la BD TOPO.*

## Résumé (10 lignes)

1. La **BD Forêt V2** existe toujours (`LANDCOVER.FORESTINVENTORY.V2:formation_vegetale`) : elle donne l'**essence** (hêtre, douglas, pin sylvestre, sapin-épicéa, peuplier, feuillus, mixte), mais son millésime affiché est **2006-2019**, et elle n'a **pas de hauteur**.
2. La **BD TOPO « zone de végétation »** (édition 2026-09-15) reste la source la plus à jour pour le type (haie, bois, forêt fermée feuillus/conifères/mixte, peupleraie, lande).
3. La **BD TOPO « zone d'occupation du sol »** n'existe pas sur la Géoplateforme. Le produit équivalent à grande échelle est l'**OCS GE** (couverture + usage, millésime 2023 et 2024-2026).
4. L'**OCS GE** n'a **pas de WFS** : on l'obtient en archive GPKG par département (Rhône D069 : **131,3 Mo** en 7z, édition 2023) ou en interrogation ponctuelle (WMS-R GetFeatureInfo).
5. Pour la **hauteur**, la seule couche trouvée est le **MNH LiDAR HD** (`IGNF_LIDAR-HD_MNH_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93`), en float32 via WMS-R `FORMAT=image/x-bil;bits=32`.
6. Un carré de 5 km sur Corbas pèse **100 Mo brut à 1 m** (**4 Mo à 5 m**) ; la plaine entière (≈ 4 680 km²) pèse **≈ 749 Mo brut à 5 m** (estimé).
7. Les **BD CARTO** et **CORINE Land Cover** sont trop grossières pour un sol par zone (16 et 22 polygones sur 25 km²).
8. Licence : CGU `cartes.gouv.fr` = Licence Ouverte Etalab à défaut de mention ; à confirmer par couche (NON VÉRIFIÉ).
9. La résolution native du MNH et sa définition exacte (bâti inclus ?) sont **NON VÉRIFIÉES**.
10. Aucune donnée n'a été téléchargée dans le dépôt ; les fichiers de mesure sont dans le dossier de travail temporaire.

## Tableau des couches

| Couche | Nom exact (service) | Format | Attributs utiles | Licence | Poids mesuré, carré 5 km Corbas (846 515–851 515 ; 6 505 378–6 510 378) | Corridor 65 × 72 km (4 680 km², 187,2 carrés) |
|---|---|---|---|---|---|---|
| BD Forêt V2 | `LANDCOVER.FORESTINVENTORY.V2:formation_vegetale` (WFS) | GeoJSON (WFS) | `code_tfv`, `tfv`, `tfv_g11`, `essence` ; **pas de hauteur** ; titre « 2006-2019 » | Etalab (NON VÉRIFIÉ) | **214 558 o**, 54 polygones (Corbas) ; Pilat : 1 761 746 o, 56 polygones | ≈ 40 Mo (plaine), ≈ 330 Mo si tout ressemblait au Pilat : **estimé** |
| OCS GE 2.0, Rhône, édition 2023 | `OCS-GE_2-0__GPKG_LAMB93_D069_2023-01-01` (archive 7z, GPKG) ; WMS-R `OCSGE.COUVERTURE.2021-2023`, `OCSGE.USAGE.2021-2023` | 7z (GPKG) ; WMS-R (GetFeatureInfo) | GetFeatureInfo : `code_cs`, `code_us`, `millesime`, `artif`, `aire` ; couverture 2024-2026 aussi | Etalab (CGU cartes.gouv.fr, à défaut) | Archive Rhône **131 342 745 o** (`gpf_dl:length`). Carré 5 km : **non mesuré** (7-Zip absent, pas de WFS) | ≈ 189 Mo pour le corridor, densité du Rhône (3 258 km², doc 21) : **estimé**, ≈ 1 Mo par carré 5 km : **estimé** |
| BD TOPO zone de végétation | `BDTOPO_V3:zone_de_vegetation` (WFS) | GeoJSON (WFS) | `nature` : Haie, Bois, Forêt fermée de feuillus, **Forêt fermée de conifères**, Forêt fermée mixte, Peupleraie, Lande ligneuse, Forêt ouverte | Etalab (NON VÉRIFIÉ) | **1 069 497 o**, 440 objets (Corbas) ; Pilat : 2 100 462 o, 246 objets | ≈ 200 Mo (plaine), ≈ 393 Mo (Pilat) : **estimé** |
| Masque Forêt 2021-2023 | `IGNF_MASQUE-FORET.2021-2023:masque_foret` (WFS) | GeoJSON (WFS) | `nature` (Forêt), `usage`, `millesime` = 2023, `modele_ia` | Etalab (NON VÉRIFIÉ) | **77 168 o**, 45 polygones (Corbas) ; Pilat : 651 743 o, 47 | ≈ 14 Mo / ≈ 122 Mo : **estimé** |
| BD CARTO occupation du sol | `BDCARTO_V5:occupation_du_sol` (WFS) | GeoJSON (WFS) | `nature` : Bâti, Prairie, Zone d'activités, Eau libre, Carrière, Forêt | Etalab (NON VÉRIFIÉ) | **283 768 o**, 16 polygones | ≈ 53 Mo : **estimé**, trop grossière |
| CORINE Land Cover 2018 France | `LANDCOVER.CLC18_FR:clc18_fr` (WFS) | GeoJSON (WFS) | `code_18` (44 postes), `area_ha` | Etalab (NON VÉRIFIÉ) | **453 163 o**, 22 polygones ; Pilat : 474 217 o, 20 | ≈ 85 Mo : **estimé**, trop grossière |
| MNH LiDAR HD (hauteur de végétation) | `IGNF_LIDAR-HD_MNH_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93` (WMS-R) | float32 brut (`image/x-bil;bits=32`) | hauteur en m, **une bande**, pas de classe | Etalab (NON VÉRIFIÉ) | **5 000 × 5 000 px (1 m) : 100 000 000 o brut** ; zlib -6 : 35 519 665 o ; **à 5 m (1 000 px) : 4 000 000 o brut**, 1 945 981 o zlib | 1 m : ≈ 18,7 Go brut / ≈ 6,65 Go zlib ; 5 m : ≈ 749 Mo brut / ≈ 364 Mo zlib : **estimé** |

**Statistiques du MNH (mesurées sur le carré de 5 km, à 1 m)** :

| Zone | Min | Max | Moyenne | Part de zéros | Part ≥ 2 m | Part ≥ 5 m |
|---|---|---|---|---|---|---|
| Corbas | −1,52 m | 41,84 m | 1,72 m | 60,0 % | 20,7 % | 12,5 % |
| Pilat (822 000 ; 6 476 000 : carré 819 500–824 500 ; 6 473 500–6 478 500) | −1,12 m | 47,40 m | 11,03 m | 22,7 % | 68,9 % | 63,3 % |

Le carré de 5 km à 5 m donne les mêmes proportions (Corbas : 11,8 % ≥ 5 m ; moyenne 1,72 m).

## Commandes des mesures

- GetCapabilities WFS : `curl -s "https://data.geopf.fr/wfs/ows?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetCapabilities"` (5,5 Mo, 881 couches).
- GetCapabilities WMS-R : `curl -s "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&REQUEST=GetCapabilities"` (956 Ko).
- Comptage : `...&REQUEST=GetFeature&TYPENAMES=<couche>&BBOX=846515,6505378,851515,6510378,EPSG:2154&resultType=hits` (l'ordre X,Y est vérifié : les coordonnées renvoyées tombent dans le carré).
- Poids : `...&outputFormat=application/json&count=5000` puis `wc -c`.
- MNH : `https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=IGNF_LIDAR-HD_MNH_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93&STYLES=&CRS=EPSG:2154&BBOX=846515,6505378,851515,6510378&WIDTH=5000&HEIGHT=5000&FORMAT=image/x-bil;bits=32` (`FORMAT=image/png` renvoie une exception « data format FLOAT32 » ; le format BIL 32 bits est celui de `tools/telecharger-mnt.ps1`).
- OCS GE : `https://data.geopf.fr/telechargement/resource/OCSGE/OCS-GE_2-0__GPKG_LAMB93_D069_2023-01-01` (entrée Atom, `gpf_dl:length="131342745"`) ; liste complète : `?page=1..51` (505 entrées).
- GetFeatureInfo OCS GE : `REQUEST=GetFeatureInfo&LAYERS=OCSGE.COUVERTURE.2021-2023&...&INFO_FORMAT=text/plain&FORMAT=image/png` (au centre de Corbas : `code_cs=CS2.2.1`, `code_us=US1.1`, `millesime=2023`, `source=calcul`).

## Recommandation (≤ 15 lignes)

- **(c) Hauteur des arbres : MNH LiDAR HD**, en premier. Télécharger le MNH en float32 à 5 m (4 Mo par carré de 5 km, 749 Mo brut pour la plaine), puis calculer hors ligne une hauteur par polygone de la BD TOPO « zone de végétation » (médiane ou percentile 90). Le MNH brut ne sert qu'à ce calcul hors ligne ; seul le résultat par arbre irait dans le jeu livré.
- **(b) Classe de sol : OCS GE** (couverture + usage, millésime 2023 et 2024-2026), en second. Les archives GPKG par département sont la voie de production (131 Mo pour le Rhône). Les BD CARTO et CLC sont exclues (trop grossières).
- **(a) Essence : BD Forêt V2**, en troisième. Elle donne l'essence, mais son millésime (2006-2019) est ancien. Il faut la croiser avec le type à jour de la BD TOPO et ne l'utiliser que si les deux s'accordent.
- Ordre d'intégration proposé : (1) hauteur MNH par polygone BD TOPO, (2) sol OCS GE pour remplacer l'heuristique de couleur, (3) essence BD Forêt V2 croisée avec BD TOPO. Tester chaque étape sur un carré de 5 km avant le corridor.
- Ne pas livrer le MNH brut : 18,7 Go à 1 m pour le corridor.
- Points à vérifier avant d'intégrer (NON VÉRIFIÉ) : résolution native du MNH ; présence du bâti dans le MNH (définition MNH = MNS − MNT) ; signification des 60 % de zéros ; codes `CS2.2.1` / `US1.1` de l'OCS GE (nomenclature non lue) ; licence de chaque couche ; date d'édition de la BD Forêt V2.
- La couche RPG « prairies permanentes 2025 » (`IGNF_RPG_PRAIRIES-PERMANENTES_2025:prairies_permanentes`) existe mais n'est pas mesurée ici.

## Limites

- Les extrapolations au corridor supposent une densité uniforme ; elles sont **estimées**, pas mesurées.
- L'OCS GE n'a pas pu être lue (archive 7z, pas d'extracteur installé sur la machine) : seul le poids de l'archive est mesuré.
