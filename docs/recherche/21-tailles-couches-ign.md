# 21 — Tailles réelles des couches IGN par palier de qualité

*Mesuré le 01/12/2026 sur échantillons téléchargés depuis la Géoplateforme (`data.geopf.fr`, Licence ouverte Etalab 2.0, « Source : IGN »). Objet : remplacer par des mesures les estimations de l'[ADR 0007](../decisions/0007-PROPOSITION-zones-de-france-et-paliers-de-qualite.md) pour décider ce qui tient dans un jeu de 50 Go. Chaque chiffre porte une étiquette : **mesuré** (obtenu par une commande citée), **estimé** (calcul ou extrapolation à partir de mesures) ou **NON VÉRIFIÉ**.*

## Les résultats en bref

| Résultat | Chiffre | Étiquette |
|---|---|---|
| Relief 5 m, France entière, codec `fgpack` (erreur ≤ 1 m) | ≈ 1,1 Go en plaine, ≈ 2,4 Go au rythme du Pilat | mesuré sur 4 + 1 sites, extrapolé : **estimé** |
| Photos aériennes JPEG de la Géoplateforme, France entière : 3 m / 1 m / 0,5 m / 0,2 m | 12,9 Go / 106 Go / 380 Go / 1,74 To | mesuré par km², extrapolé : **estimé** |
| Dalle LiDAR HD (nuage de points `.copc.laz`) | 191 186 710 octets pour la dalle de l'aérodrome ; **209 Mo par dalle en moyenne** sur les 100 dalles de la zone de 10 km × 10 km (20,9 Go) | **mesuré** |
| BD TOPO (bâti + végétation + eau + cours d'eau) en GeoJSON brut, France | ≈ 64 Go (≈ 6 Go après compression générique xz) | **estimé** (nombre national d'objets mesuré × taille par objet mesurée à Lyon) |
| « Le 25 m actuel est du RGE ALTI » | **faux** : la couche utilisée est la BD ALTI au pas de 25 m (voir §2.1) | **mesuré** |

## 1. Méthode

### 1.1 Zone et échantillons
- **Zone de 10 km × 10 km** centrée sur l'origine du dépôt (aérodrome de Lyon-Corbas, Lambert 93 X = 849 015 m, Y = 6 507 878 m, lue dans `tools/telecharger-mnt.ps1` et `docs/recherche/12-relief-ign.md`) : X de 844 015 à 854 015, Y de 6 502 878 à 6 512 878, soit **100 km²**.
- **Quatre carrés de 1 km² (« sites »)**, choisis d'après le nombre de bâtiments BD TOPO par carré de 1 km (requêtes WFS `resultType=hits` sur les 100 carrés de la zone), **pas d'après une inspection visuelle** (la nature « pavillonnaire » ou « rural » n'est donc **NON VÉRIFIÉE**) :

| Site | Coin sud-ouest (X, Y) | Bâtiments BD TOPO dans le carré | Rôle |
|---|---|---|---|
| `dense` | 844 015 ; 6 504 878 | 1 951 (le maximum de la zone) | urbain dense |
| `pav` | 851 015 ; 6 508 878 | 1 538 | pavillonnaire (supposé) |
| `rural` | 850 015 ; 6 502 878 | 9 | rural (champs, bois) |
| `aero` | 849 015 ; 6 507 878 | 38 | l'aérodrome et ses abords |

- **Un cinquième site de relief marqué**, pour borner l'effet du terrain : `mont`, 1 km² autour du Crêt de la Perdrix (Pilat), coin sud-ouest (824 000 ; 6 476 000), altitudes 1 046 à 1 382 m. Utilisé seulement pour le relief.
- Les extrapolations linéaires s'appuient sur la **moyenne des quatre sites de plaine** (la plaine de l'Est lyonnais, très plate : le relief y est plus léger qu'en montagne). Surface de référence de la France : **551 695 km²** (valeur du brief ; recoupée à 0,5 % près par la somme des surfaces communales de `geo.api.gouv.fr`, 548 966 km², Corse comprise). Département de référence : **le Rhône, 3 258 km²** (somme des 266 communes, `https://geo.api.gouv.fr/communes?codeDepartement=69&fields=surface`).

### 1.2 Commandes d'origine
- **Relief**, WMS Lambert 93, BIL 32 bits, un nœud de plus que de cellules et emprise élargie d'une demi-maille (comme `tools/telecharger-mnt.ps1`) :
  `https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=<couche>&STYLES=&CRS=EPSG:2154&BBOX=<x0-m/2>,<y0-m/2>,<x0+1000+m/2>,<y0+1000+m/2>&WIDTH=<n>&HEIGHT=<n>&FORMAT=image/x-bil;bits=32`
  avec `<couche>` = `ELEVATION.ELEVATIONGRIDCOVERAGE` (25 m), `ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES` (5 m) ou `IGNF_LIDAR-HD_MNT_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93` (1 m et 0,5 m). Le serveur plafonne à 5 010 pixels par côté (`GetCapabilities`).
- **Compression du relief** : binaire `target/release/fgpack.exe` du dépôt principal (**non recompilé**, version non vérifiée ; compilation interdite par la consigne), lancé sur un dossier de 4 tuiles `<i>_0.bil` + `origine.txt` par couche et par palier : `fgpack <dossier> <sortie> --sans-perte | --eps 0.5 | --eps 1.0`. « Sans perte » désigne le codec 2 : **erreur ≤ 5 cm** (quantification à 0,1 m), pas une identité binaire. L'erreur affichée par l'outil est relue sur le `.fgt` décodé : elle vaut ε pour les modes `--eps`. Compression générique de comparaison : `zlib` niveau 9 et `xz` préréglage 9 (Python) sur le BIL brut.
- **Photos** : `…/wms-r/wms?…LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&CRS=EPSG:2154&BBOX=<x0>,<y0>,<x0+1000>,<y0+1000>&WIDTH=<px>&HEIGHT=<px>&FORMAT=image/jpeg` avec `px` = 80, 333, 1000, 2000, 5000 (12,5 m, 3 m, 1 m, 0,5 m, 0,2 m par pixel). Taille mesurée = octets du fichier reçu. **BC1** = **calcul** : 0,5 octet par texel (`px² × 0,5`), × 4/3 avec la chaîne de mipmaps ; aucun encodage BC1 n'a été fait.
- **BD TOPO** : WFS `https://data.geopf.fr/wfs/ows?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&SRSNAME=EPSG:2154&outputFormat=application/json&sortBy=cleabs&TYPENAMES=BDTOPO_V3:<couche>&PROPERTYNAME=<attributs>&count=5000&startIndex=<n>&BBOX=<…>,EPSG:2154`, **mêmes couches et mêmes attributs que `tools/telecharger-bati.ps1` et `tools/telecharger-sols.ps1`** ; la taille est celle du GeoJSON assemblé comme les scripts le font (en-tête + objets + `]}`). Mesures sur les 4 sites **et** sur la zone entière de 100 km² (35 682 bâtiments) ; un objet à cheval sur deux carrés est compté dans les deux, ce qui gonfle un peu les sites de 1 km² (surtout pour la végétation : de grands polygones sont renvoyés entiers) : la zone entière est donc la mesure de référence.
- **LiDAR HD** : métadonnées par WFS `IGNF_LIDAR-HD_METADONNEE:metadata` (champs `url_npl`, `nombre_points`, `url_mnt`), puis taille par `HEAD` (`content-length`) de chaque dalle ; **une dalle (0849_6508) a été téléchargée en entier** (191 186 710 octets reçus = `content-length`) puis supprimée. Le MNT LiDAR d'origine (`url_mnt`, GeoTIFF 0,5 m) a aussi été téléchargé pour cette dalle : 16 000 513 octets.
- **Tailles départementales et nationales officielles** : le service de téléchargement Atom `https://data.geopf.fr/telechargement/resource/<RGEALTI|BDORTHO|BDTOPO>/<archive>` donne la longueur de chaque archive (`gpf_dl:length`), sans téléchargement ; somme faite sur la dernière édition de chaque département. Corse (2A, 2B) non comptée dans ces sommes.

### 1.3 Budget et incidents
- Téléchargé : ≈ 0,7 Go au total (dont 191 Mo pour la dalle LiDAR, supprimée après vérification ; le plus gros échantillon conservé dans `_agents/tailles-ign/`, ignoré par git, fait 16 Mo). Aucun fichier de données n'est versionné.
- **Aucun refus (403/429) sur les WMS/WFS.** Un seul 403 : le client `urllib` de Python avec son identifiant par défaut a été refusé par le service de téléchargement (`/telechargement/resource/…`), alors que `curl` passait ; j'ai ensuite envoyé un en-tête `User-Agent` explicite (`flight-glider-mesure-tailles/1.0`), qui a été accepté. Ce n'est pas un contournement d'authentification, mais c'est une adaptation que le lecteur doit connaître.
- **Limite de débit observée** : la réponse aux `HEAD` des dalles LiDAR porte `x-ratelimit-limit-second: 1` et `ratelimit-limit: 10` ; je me suis limité à ≈ 1 requête par seconde pour ces dalles.
- Le **temps de réponse du WMS** : une requête de 1 km² à 0,2 m (5 000 × 5 000 pixels, 3,24 Mo) a pris **13,9 s** (≈ 0,23 Mo/s), une requête à 0,5 m (2 000 × 2 000, 0,72 Mo) 5,7 s. **Mesure unique**, sans répétition : le serveur génère l'image à la volée, ce qui est sans rapport avec la fibre à 500 Mbit/s.

## 2. Résultats par couche

Convention des tableaux : « /km² » est la moyenne des quatre sites de plaine (octets par km²) ; « ×100 km² », « Rhône » (3 258 km²) et « France » (551 695 km²) sont des **extrapolations linéaires** de cette moyenne (**estimé**). Les mesures brutes par site sont en annexe A.

### 2.1 Relief

**Constat sur ce que sert chaque couche** (mesuré) :
- `ELEVATION.ELEVATIONGRIDCOVERAGE` est décrite par le serveur comme « **MNT BDAlti V1 au pas de 25 m** » (`GetCapabilities`). Demandée à 1 m, elle renvoie des valeurs à 96 % localement linéaires (436 valeurs distinctes sur 1 002 001 nœuds) : c'est du 25 m interpolé. **C'est la couche que `tools/telecharger-mnt.ps1` utilise** ; les tuiles de 25 m du dépôt sont donc de la **BD ALTI 25 m, pas du RGE ALTI**, contrairement à ce que disent `docs/recherche/12-relief-ign.md` (titre et §Source) et le commentaire du script (« le service rééchantillonne le MNT à 1 m »). Aucun code n'est modifié ici.
- `ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES` (RGE ALTI) **n'est pas du 1 m natif** : à 1 m, les valeurs se répètent par plateaux de **3,3 nœuds en X et 4,65 nœuds en Y** en moyenne (mesuré sur les 3 fichiers `dense`, `aero` et `mont` à 1 m ; à 5 m, aucun plateau), ce qui évoque une grille source géographique d'environ 0,15″ (≈ 4,65 m nord-sud, ≈ 3,25 m est-ouest à cette latitude) suréchantillonnée au plus proche voisin (**hypothèse**, non vérifiée auprès de l'IGN ; le constat des plateaux, lui, est mesuré). Donc : la ligne « RGE ALTI 5 m » ci-dessous est représentative, mais **la ligne « RGE ALTI 1 m » ne peut pas être mesurée par le WMS** ; elle est remplacée par le MNT LiDAR HD au pas de 1 m (réellement détaillé, `part_lineaire` 4 %) et par les tailles d'archives officielles (§2.5).
- `IGNF_LIDAR-HD_MNT_…` est détaillé (472 408 valeurs distinctes pour le site `aero` à 1 m) ; son pas natif est de 0,5 m (`url_mnt` : `WIDTH=2000` pour 1 km).

| Couche × palier | Mode | /km² | ×100 km² | Rhône | France | Étiquette |
|---|---|---|---|---|---|---|
| BD ALTI 25 m (couche actuelle), BIL f32 | brut | 6,72 Ko | 672 Ko | 21,9 Mo | 3,71 Go | brut **mesuré** (6 724 o par km²), extrapolé **estimé** |
| idem | `fgpack` ε = 1 m | 260 o | 26 Ko | 845 Ko | 143 Mo | **estimé** (mesuré sur 4 sites) |
| idem | `fgpack` ε = 0,5 m | 340 o | 34 Ko | 1,11 Mo | 188 Mo | **estimé** |
| idem | `fgpack` sans perte (≤ 5 cm) | 703 o | 70 Ko | 2,29 Mo | 388 Mo | **estimé** |
| RGE ALTI 5 m (WMS HIGHRES), BIL f32 | brut | 162 Ko | 16,2 Mo | 527 Mo | 89,2 Go | **estimé** |
| idem | `fgpack` ε = 1 m | 2,05 Ko | 205 Ko | 6,68 Mo | **1,13 Go** | **estimé** |
| idem | `fgpack` ε = 0,5 m | 3,27 Ko | 327 Ko | 10,7 Mo | 1,80 Go | **estimé** |
| idem | `fgpack` sans perte (≤ 5 cm) | 11,5 Ko | 1,15 Mo | 37,3 Mo | 6,32 Go | **estimé** |
| MNT LiDAR HD 1 m (WMS), BIL f32 | brut | 4,01 Mo | 401 Mo | 13,1 Go | 2,21 To | **estimé** (4 008 004 o par km², mesuré) |
| idem | `fgpack` ε = 1 m | 13,5 Ko | 1,35 Mo | 44,0 Mo | **7,44 Go** | **estimé** |
| idem | `fgpack` ε = 0,5 m | 23,4 Ko | 2,34 Mo | 76,4 Mo | 12,9 Go | **estimé** |
| idem | `fgpack` sans perte (≤ 5 cm) | 110 Ko | 11,0 Mo | 357 Mo | 60,5 Go | **estimé** |
| MNT LiDAR HD 0,5 m (natif), GeoTIFF f32 | brut | 16,0 Mo | 1,60 Go | 52,2 Go | 8,84 To | GeoTIFF d'une dalle **mesuré** : 16 000 513 o ; extrapolation **estimée** |
| idem | `fgpack` ε = 1 m | 37,0 Ko | 3,70 Mo | 121 Mo | **20,4 Go** | **estimé** |
| idem | `fgpack` ε = 0,5 m | 66,4 Ko | 6,64 Mo | 216 Mo | 36,6 Go | **estimé** |
| idem | `fgpack` sans perte (≤ 5 cm) | 405 Ko | 40,5 Mo | 1,32 Go | 223 Go | **estimé** |
| RGE ALTI « 1 m » et « 0,5 m » par WMS HIGHRES | — | — | — | — | — | **non mesurable** (suréchantillonnage, voir ci-dessus) ; chiffres bruts en annexe A pour mémoire |

**Effet du terrain.** Sur le site `mont` (Pilat, 1 km², **un seul échantillon**), les tailles `fgpack` sont **1,5 à 3,5 fois** celles de la moyenne de plaine : par exemple RGE ALTI 5 m à ε = 1 m : 4,43 Ko (contre 2,05 Ko), soit **2,4 Go** pour la France à ce rythme ; MNT LiDAR 0,5 m à ε = 1 m : 89,9 Ko (contre 37,0 Ko), soit **49,6 Go** pour la France à ce rythme (**estimé**, borne haute grossière : la France n'est pas faite que de Pilat). La vraie valeur nationale est entre les deux lignes ; **elle n'a pas été mesurée**.

**Compression générique pour comparaison** (moyenne des 4 sites de plaine, par km², **mesuré**) : RGE ALTI 5 m 161 604 o → zlib 124 185 / xz 90 820 ; LiDAR 1 m 4 008 004 o → zlib 2 917 288 / xz 2 067 257 ; LiDAR 0,5 m 16 016 004 o → zlib 11 580 738 / xz 8 126 520 ; BD ALTI 25 m 6 724 o → zlib 2 468 / xz 2 084. Sur le LiDAR, `fgpack` fait ≈ **19 à 20 fois mieux que xz** en mode « sans perte » (≤ 5 cm) et ≈ **150 à 220 fois mieux** à ε = 1 m (×153 sur le pas de 1 m, ×219 sur le pas de 0,5 m), car il quantifie (la comparaison n'est donc pas à erreur égale).

### 2.2 Photos aériennes

| Palier | JPEG WMS /km² (moyenne ; min – max des 4 sites) | ×100 km² | Rhône | France | BC1 /km² (calcul, avec mips) | France en BC1 (calcul) |
|---|---|---|---|---|---|---|
| 12,5 m (80 px) | 2,04 Ko (1,67 – 2,35) | 204 Ko | 6,65 Mo | 1,13 Go | 3,2 Ko (4,3 Ko) | 1,77 Go (2,35 Go) |
| 3 m (333 px) | 23,5 Ko (15,0 – 30,9) | 2,35 Mo | 76,4 Mo | **12,9 Go** | 55 Ko (74 Ko) | 30,6 Go (40,8 Go) |
| 1 m (1 000 px) | 191 Ko (131 – 248) | 19,1 Mo | 623 Mo | **106 Go** | 500 Ko (667 Ko) | 276 Go (368 Go) |
| 0,5 m (2 000 px) | 688 Ko (522 – 844) | 68,8 Mo | 2,24 Go | **380 Go** | 2,00 Mo (2,67 Mo) | 1,10 To (1,47 To) |
| 0,2 m (5 000 px) | 3,16 Mo (2,69 – 3,60) | 316 Mo | 10,3 Go | **1,74 To** | 12,5 Mo (16,7 Mo) | 6,90 To (9,19 To) |

Étiquettes : colonnes JPEG « /km² » **mesurées** (taille des fichiers reçus ; détail en annexe A) ; ×100, Rhône, France **estimés** ; colonnes BC1 **estimées par calcul**.
- La finesse **réelle** de la couche n'est pas démontrée : `ORTHOIMAGERY.ORTHOPHOTOS` est une mosaïque dont la date et la résolution varient selon la zone ; l'entrée BD ORTHO du Rhône est une édition 2023 à 0,20 m (§2.5), mais je n'ai **pas vérifié** que le WMS sert cette édition à Corbas. Les croissances de taille entre 0,5 m et 0,2 m (×4,6) et entre 1 m et 0,5 m (×3,6) restent sous le ×6,25 et le ×4 des pixels : cohérent avec des données natives, sans le prouver.
- **Contrôle croisé** : `data/ortho-detail` (existant, 0,5 m, 16 tuiles = 41 km²) pèse 25 221 696 o, soit 0,615 Mo/km² ; le site `aero` mesuré ici fait 0,561 Mo/km² et la moyenne 0,688 Mo/km².
- **BC1 est 4 à 5 fois plus gros que le JPEG** (même à 0,5 octet par texel). Conséquence : le BC1 est un format de mémoire vidéo, **pas un format de stockage** pour la France entière ; le stockage se fait en JPEG (ou JPEG 2000), le BC1 se produit à la volée ou en cache local limité.

### 2.3 BD TOPO (GeoJSON des scripts du dépôt)

Mesure de référence : la **zone entière de 100 km²** (35 682 bâtiments, 2 880 zones de végétation, 226 surfaces d'eau, 325 tronçons de cours d'eau).

| Couche | Zone 100 km², brut | /km² brut | /km² après xz9 (mesuré) | Rapport xz | Rhône brut (densité de la zone) | France brut, densité de la zone (borne haute) |
|---|---|---|---|---|---|---|
| Bâtiments | 21 634 585 o | 216 Ko | 18,0 Ko | ×12,0 | 705 Mo | 119 Go |
| Végétation | 5 700 158 o | 57,0 Ko | 5,7 Ko | ×10,0 | 186 Mo | 31,5 Go |
| Surfaces d'eau | 375 409 o | 3,75 Ko | 0,42 Ko | ×8,9 | 12,2 Mo | 2,07 Go |
| Cours d'eau | 370 117 o | 3,70 Ko | 0,44 Ko | ×8,5 | 12,1 Mo | 2,04 Go |
| **Total** | **28 080 269 o** | **281 Ko** | **24,6 Ko** | ×11,4 | **915 Mo** | **155 Go** |

Les colonnes Rhône et France de ce tableau supposent la **densité de la zone de Lyon partout** : c'est une borne haute, car la zone est péri-urbaine (357 bâtiments/km², contre 93 en moyenne nationale, voir ci-dessous). **Estimé.**

**Extrapolation par nombre d'objets** (plus réaliste) : le WFS donne, sans filtre, le nombre national d'objets (`resultType=hits`, **mesuré** le 01/12/2026) : 51 484 368 bâtiments, 13 868 344 zones de végétation, 992 259 surfaces d'eau, 3 380 754 tronçons. Avec la taille moyenne par objet mesurée sur la zone (606 o par bâtiment, 1 979 o par zone de végétation, 1 661 o par surface d'eau, 1 139 o par tronçon) :

| Couche | Nombre national (mesuré) | France brut (estimé) | France xz9 (estimé) |
|---|---|---|---|
| Bâtiments | 51 484 368 | 31,2 Go | 2,6 Go |
| Végétation | 13 868 344 | 27,5 Go | 2,7 Go |
| Surfaces d'eau | 992 259 | 1,65 Go | 0,19 Go |
| Cours d'eau | 3 380 754 | 3,85 Go | 0,46 Go |
| **Total** | | **≈ 64 Go** | **≈ 6,0 Go** |

Soit 116 Ko/km² brut en moyenne nationale, **≈ 380 Mo brut pour le Rhône à densité nationale**. Limites : le service WFS compte aussi l'outre-mer (nombre national un peu surestimé pour la métropole) ; la taille par objet vient d'une zone péri-urbaine (les polygones de forêts et les tronçons ruraux peuvent être plus gros ou plus petits ailleurs) ; la ligne « xz9 » est une compression générique, **pas** un format compact : l'objectif « ≥ 10 fois plus petit que le GeoJSON » de l'ADR est donc **déjà atteint par xz seul** pour le bâti (×12,0), ce qui ne dit rien sur le coût de décodage au vol.

Détail des 4 sites de 1 km² (octets de GeoJSON brut ; **mesuré**) :

| Site | Bâtiments | Végétation | Eau | Cours d'eau |
|---|---|---|---|---|
| `dense` | 1 146 531 (1 951 objets) | 141 595 (66) | 139 496 (8) | 15 623 (20) |
| `pav` | 897 794 (1 538) | 24 557 (19) | 566 (1) | vide (42) |
| `rural` | 4 729 (9) | 179 901 (22) | vide (42) | 17 231 (12) |
| `aero` | 23 163 (38) | 44 015 (16) | vide (42) | vide (42) |

(« vide » = collection sans objet, 42 octets.) La végétation du site `rural` est plus lourde que celle du site `dense` malgré moins d'objets : de grands polygones forestiers renvoyés entiers.

### 2.4 LiDAR HD (nuage de points classé, dalles de 1 km²)

Source : `LiDARHD-NUALID` (fichiers `LHD_FXX_<X>_<Y>_PTS_LAMB93_IGN69.copc.laz`, format COPC, classification manuelle et automatique, bloc `OL` du 20/02/2025 pour la zone de Corbas).

| Mesure | Valeur | Étiquette |
|---|---|---|
| Dalle de l'aérodrome `0849_6508` | **191 186 710 octets**, 42 222 776 points (4,53 o/point) | **mesuré** (téléchargée et vérifiée, puis supprimée) |
| Dalle `0850_6503` (la plus lourde des 137 relevées ; bord sud, hors des 100 comptées) | 345 128 674 o, 62 136 286 points | **mesuré** (`HEAD`) |
| Les **100 dalles** de la zone 10 km × 10 km (centre dans la zone) | **20 923 835 736 o = 20,9 Go**, moyenne **209,2 Mo**, médiane 205,1 Mo, min 133,1 Mo, max 321,7 Mo ; 4,35 milliards de points (4,81 o/point) | **mesuré** (`HEAD` des 100 dalles) |
| Bloc `OL` entier (2 500 dalles, ≈ 2 500 km²) | 422,0 Go ; moyenne **168,8 Mo**, médiane 149,7 Mo, p10 96,8 Mo, p90 263,9 Mo | **mesuré** (une dalle sur 2 501 absente de mon relevé) |
| Nombre de dalles du catalogue national | 563 192 (somme des 234 blocs) | **mesuré** (compte du service, qui peut inclure l'outre-mer et quelques fichiers annexes) |
| Extrapolation France | 563 192 × 169 Mo ≈ **95 To** ; au rythme de la zone de Lyon (209 Mo) ≈ **118 To** | **estimé** |
| Extrapolation Rhône (3 258 km²) | 0,55 à 0,68 To | **estimé** |

Le nuage de points pèse ≈ 200 Mo par km², soit **≈ 2 300 fois le budget moyen** d'un jeu de 50 Go réparti sur la France (50 Go / 551 695 km² ≈ 90 Ko/km²) : il ne peut servir qu'à produire hors ligne le relief, le bâti ou la canopée, pas à être livré ni streamé tel quel. Le MNT dérivé (§2.1) est, lui, ≈ 5 600 fois plus petit (LiDAR 0,5 m, `fgpack` ε = 1 m : 37 Ko/km²) à ≈ 15 500 fois plus petit (LiDAR 1 m : 13,5 Ko/km²).

### 2.5 Tailles officielles d'archives (cross-check, **mesuré** par `gpf_dl:length`)

Archives 7z de diffusion (ASCII ou JPEG 2000 déjà comprimés), pas des formats de jeu ; elles servent de **contre-mesure indépendante** des chiffres par km².

| Produit | Rhône (D069), octets | Rhône par km² | Départements comptés (surface) | Total comptés | France (×551 695 km²) |
|---|---|---|---|---|---|
| RGE ALTI 5 m ASC (2023-08-10) | 276 183 196 | 0,085 Mo | 94 (540 242 km²) | 32,3 Go | ≈ 33,0 Go |
| RGE ALTI 1 m ASC (2023-07-28) | 3 407 952 528 | 1,05 Mo | 94 | 506 Go | ≈ 517 Go |
| RGE ALTI 1 m GeoTIFF (2023-07-28) | 4 216 098 564 | 1,29 Mo | 94 | 646 Go | ≈ 660 Go |
| BD ORTHO RVB 0,20 m JP2 (Rhône : édition 2023-01-01, 4 volumes) | 16 411 928 167 | 5,04 Mo | 92 (526 397 km²) | 2 477 Go | ≈ 2,60 To |
| BD ORTHO RVB 0,50 m JP2 (Rhône : édition 2014-01-01) | 2 666 038 777 | 0,82 Mo | 81 (462 437 km²) | 354 Go | ≈ 423 Go |
| BD TOPO 3.5 GPKG, tous thèmes (2026-09-15) | 396 162 864 | 0,12 Mo | 90 (513 209 km²) | 30,5 Go | ≈ 32,8 Go |

La colonne France est une **extrapolation par la surface** (**estimé**) ; les nombres de départements diffèrent selon les produits (éditions manquantes ou sans taille lisible). Le BD ORTHO à 0,20 m n'a pas de taille lisible pour le Loiret et la Vienne ; ces deux départements n'ont que le 0,50 m dans mon relevé. Le JPEG 2000 national à 0,2 m (4,70 Mo/km²) est **plus lourd** que le JPEG WMS mesuré (3,16 Mo/km²) ; la cause (qualité de compression de l'archive, éditions différentes) n'a pas été examinée. Seules les archives RVB sont comptées (pas l'infrarouge couleur).

## 3. Comparaison avec les estimations de l'ADR 0007

| Ligne de l'ADR | ADR | Mesure | Écart / verdict |
|---|---|---|---|
| Relief 25 m codé, 132 tuiles de 41 km² | 1,4 Mo (≈ 217 o/km²) | 260 o/km² (4 sites ; 139 – 388) | cohérent (+20 %, dans la dispersion) ; **mais la source est la BD ALTI 25 m, pas le RGE ALTI** |
| Photos 12,5 m, par tuile de 6,4 km | ≈ 58 Ko (≈ 1,4 Ko/km²) | 2,04 Ko/km² en WMS de 80 px (1,67 – 2,35) | écart de +45 % imputable aux petits fichiers (en-têtes JPEG) ; `data/ortho` reste la référence réelle |
| Palier **Léger**, France | ≈ 1 Go (0,15 + 0,8) | 0,14 + 1,13 = 1,27 Go avec le WMS de 80 px ; ≈ 0,92 Go avec les 58 Ko/tuile du dépôt | **confirmé**, à ±30 % |
| Photos 0,5 m, par km² | 0,61 Mo (25 Mo pour 41 km²) | 0,69 Mo (0,52 – 0,84) | +13 % |
| Photos 0,5 m, France (**Massif**) | ≈ 336 Go | **380 Go** | **+13 %** : l'ordre de grandeur est bon |
| Bâti GeoJSON brut, France (**Standard**) | ≈ 114 Go (8,5 Mo/tuile × 13 450) | **≈ 31 Go** (nombre national d'objets × taille moyenne mesurée) ; 119 Go seulement si toute la France était aussi dense que la zone de Lyon | **l'ADR surestime d'un facteur ≈ 3,7** : il a étendu la densité de Lyon (357 bâtiments/km²) à tout le territoire (93/km² en moyenne). Le « bâti 40 fois plus lourd que le relief codé » reste vrai pour la zone de Lyon, pas pour la France |
| Végétation, eau, cours d'eau, par km² (2,5 / 0,15 / 0,16 Mo par tuile de 41 km²) | 61 / 3,7 / 3,9 Ko | 57,0 / 3,75 / 3,70 Ko | **confirmé** (±7 %) |
| Palier **Élevé**, relief 5 m : « ≈ 25 fois les mailles du 25 m » | ≈ 3,6 Go (25 × 0,14) | **1,13 Go** (ε = 1 m), 1,80 Go (ε = 0,5 m), 6,32 Go (≤ 5 cm) ; 2,44 Go au rythme du Pilat | le nombre de nœuds est bien ×25, mais le codec ne grossit que ×8 : **l'ADR surestime** d'un facteur 2 à 3 pour ε = 1 m |
| Palier **Élevé**, photos 3 m | « à mesurer » | **12,9 Go** JPEG (France) | nouveau chiffre |
| Palier **Massif**, relief 1 m | non chiffré | LiDAR 1 m : **7,4 Go** (ε = 1 m, plaine) à 19,9 Go (Pilat) ; **le RGE ALTI 1 m natif n'est pas mesurable par WMS** (archives officielles : 517 Go en ASC 7z, 660 Go en GeoTIFF 7z) | nouveau chiffre |
| Palier **Massif**, relief 0,5 m (LiDAR) | non chiffré | **20,4 Go** (ε = 1 m, plaine) à 49,6 Go (Pilat) ; 36,6 Go à ε = 0,5 m | nouveau chiffre |
| LiDAR HD | « à mesurer » | 209 Mo par dalle (Lyon), 169 Mo (bloc OL) ; ≈ 95 – 118 To pour la France | nouveau chiffre |
| Source du relief 25 m | « RGE ALTI » | BD ALTI 25 m (mesuré, §2.1) | **correction à reporter** dans l'ADR et dans le doc 12 |

## 4. Ce que cela implique pour un jeu à 50 Go

Toutes les tailles ci-dessous sont des **estimations** tirées des mesures par km² (plaine lyonnaise) ; les montagnes pèsent davantage (relief × 1,5 à 3,5 d'après le site `mont`, **un seul échantillon**). Photos en **JPEG** stocké (le BC1 est trop gros pour la France entière, §2.2).

### 4.1 Ce qui tient pour la France entière

| Couche | Palier | France entière | Tient dans 50 Go ? |
|---|---|---|---|
| Relief | 25 m (`fgpack` ε = 1 m) | 0,14 Go | oui, négligeable |
| Relief | 5 m (`fgpack` ε = 1 m) | 1,1 Go (2,4 Go au rythme du Pilat) | oui |
| Relief | LiDAR 1 m (`fgpack` ε = 1 m) | 7,4 Go (19,9 Go au rythme du Pilat) | oui, mais coûteux ; ε = 0,5 m : 12,9 Go |
| Relief | LiDAR 0,5 m (`fgpack` ε = 1 m) | 20,4 Go (49,6 Go au rythme du Pilat) | à la limite ; à réserver à des zones |
| Photos | 12,5 m | 1,13 Go | oui |
| Photos | 3 m | 12,9 Go | **oui** |
| Photos | 1 m | 106 Go | **non** (2 fois la capacité) |
| Photos | 0,5 m | 380 Go | **non** |
| Photos | 0,2 m | 1,74 To | **non** |
| BD TOPO (4 couches), GeoJSON brut | — | ≈ 64 Go | **non** |
| BD TOPO (4 couches), compressé xz (non utilisable tel quel à l'exécution) | — | ≈ 6 Go | oui ; un format compact de jeu reste à écrire |
| Nuage de points LiDAR | — | ≈ 95 – 118 To | **non**, jamais |

### 4.2 Combinaisons possibles (estimé)

- **Base nationale « Standard » : ≈ 20 à 21 Go** = relief 5 m ε = 1 m (1,1 à 2,4 Go) + photos 3 m (12,9 Go) + BD TOPO sous un format compact de l'ordre de la compression générique (≈ 6 Go, **NON VÉRIFIÉ** : nécessite un format dédié). Reste ≈ 29 Go pour les zones détaillées.
- **Zones détaillées dans les 29 Go restants** (photos + relief LiDAR 0,5 m ε = 1 m, soit 0,69 + 0,04 ≈ 0,73 Mo/km², bâti et végétation inclus dans la base nationale) :
  - photos **0,5 m** : ≈ **40 000 km²** (≈ 7 % du territoire, un carré d'environ 200 km de côté) ;
  - photos **0,2 m** : 3,16 + 0,04 ≈ 3,2 Mo/km² → ≈ **9 000 km²** (un carré d'environ 95 km de côté) ;
  - photos **1 m** : 0,19 + 0,04 → ≈ **126 000 km²** (23 % du territoire).
- Pour **un département comme le Rhône (3 258 km²)** le jeu tient tout en haute qualité : photos 0,2 m 10,3 Go + relief LiDAR 0,5 m 0,12 Go + BD TOPO brute 0,4 à 0,9 Go (≈ 11 Go en tout).
- Pour **la zone de 10 km × 10 km autour d'un aérodrome** : photos 0,2 m 316 Mo + relief LiDAR 0,5 m 3,7 Mo + BD TOPO 28 Mo brut ≈ **350 Mo**, ce qui rend possible un très grand nombre d'aérodromes détaillés (100 zones de ce type ≈ 35 Go).

### 4.3 Streaming et fibre à 500 Mbit/s (62,5 Mo/s)

**Calculs** (estimé, à partir des tailles mesurées et d'un planeur à 200 km/h = 55 m/s) :
- Photos 0,2 m dans une bande de 5 km de large : 0,28 km²/s × 3,16 Mo/km² ≈ 0,9 Mo/s ≈ **7 Mbit/s**, soit 1,4 % de la fibre. Photos 0,5 m sur 20 km de large : 1,1 km²/s × 0,69 Mo/km² ≈ 0,8 Mo/s.
- Le **nuage de points** à 209 Mo/km² sur la même bande de 5 km : 0,28 km²/s × 209 Mo ≈ **58 Mo/s, 92 % de la fibre** : impossible à streamer, confirmant §2.4.
- **Le goulot n'est pas la bande passante mais le serveur** : 13,9 s pour générer une image de 1 km² à 0,2 m en WMS (mesure unique), donc ≈ 0,07 km²/s par requête séquentielle, 4 fois moins que les 0,28 km²/s nécessaires ; il faudrait des requêtes en parallèle, mais **la limite de débit réelle du service n'a pas été testée** (seule la valeur 1 requête/s est affichée dans les en-têtes des dalles LiDAR). Pour du streaming réel, les tuiles pré-calculées (WMTS) seraient à mesurer ; ce n'est pas fait ici (**NON VÉRIFIÉ**). L'ADR le notait déjà : aucun usage intensif n'a été testé, et ces mesures ne le changent pas.

### 4.4 Recommandations (à valider par Mathis)
1. Chiffrer les paliers de l'ADR avec ces mesures : « Léger » ≈ 1,3 Go, « Standard » ≈ 21 Go en y mettant un format compact de la BD TOPO, « Élevé » ≈ 14 Go (relief 5 m + photos 3 m, sans le bâti), « Massif » **par zone**, jamais par pays.
2. Corriger l'ADR sur le bâti (≈ 31 Go brut pour la France, pas 114 Go) et l'élevé (relief 5 m ≈ 1,1 à 2,4 Go, pas 3,6 Go).
3. Corriger la source du relief actuel (BD ALTI 25 m) ; pour un vrai relief détaillé, **utiliser le MNT LiDAR HD** (réellement à 0,5 m), pas la couche `HIGHRES` par WMS.
4. Stocker les photos en JPEG (ou JPEG 2000) et ne produire du BC1 qu'à la volée ou pour les zones cuites en cache local.
5. Mesurer ensuite : le débit et les limites des services IGN en usage parallèle ; les tuiles WMTS ; une montagne représentative (plus d'un site) pour le relief ; le format compact du bâti.

## 5. Limites et ce qui n'est pas vérifié
- **Un seul site de relief marqué** (Pilat) ; les sites de plaine sont très plats : les extrapolations nationales de relief sont des ordres de grandeur, **pas** des moyennes nationales.
- **Les noms de sites** (« dense », « pavillonnaire », « rural ») viennent d'un compte d'objets, pas d'un examen des images.
- **`fgpack`** : binaire non recompilé ; version non vérifiée ; l'outil quantifie à 0,1 m (le MNT LiDAR est à 1 cm) : « sans perte » signifie « erreur ≤ 5 cm ».
- **`HIGHRES`** : pas du 1 m natif (§2.1) ; aucune mesure de la couche RGE ALTI 1 m ; seules les archives officielles (ASCII, 7z) donnent sa taille.
- **BC1** : calculé (0,5 octet par texel), jamais encodé ; la qualité visuelle à 0,2 m en BC1 n'est pas évaluée.
- **BD TOPO nationale** : nombre d'objets mesuré, taille par objet issue d'une seule zone péri-urbaine ; compte WFS incluant très probablement l'outre-mer.
- **Totaux nationaux officiels** : Corse non comptée ; éditions de dates différentes selon le département.
- **Dates** : les photos WMS peuvent mélanger plusieurs campagnes ; l'édition servie à Corbas n'est pas identifiée.
- Surfaces : 551 695 km² (brief) ; 3 258 km² pour le Rhône (somme communale `geo.api.gouv.fr`, non confrontée à une surface officielle).
- **Aucun test de débit parallèle**, aucune mesure du WMTS, aucun encodage GPU.

## Annexe A — Mesures brutes par site (octets)

### A.1 Relief, `fgpack` par site (ordre : `dense`, `pav`, `rural`, `aero`, `mont` = Pilat)
| Couche × palier | Mode | dense | pav | rural | aero | mont |
|---|---|---|---|---|---|---|
| BD ALTI 25 m (41² nœuds, 6 724 o) | sans perte | 862 | 439 | 942 | 569 | 1 062 |
| | ε = 0,5 m | 429 | 188 | 496 | 248 | 589 |
| | ε = 1 m | 329 | 139 | 388 | 182 | 474 |
| RGE ALTI 5 m (201² nœuds, 161 604 o) | sans perte | 15 050 | 9 887 | 13 469 | 7 400 | 16 750 |
| | ε = 0,5 m | 4 606 | 1 948 | 4 928 | 1 604 | 6 278 |
| | ε = 1 m | 2 908 | 1 132 | 3 235 | 930 | 4 429 |
| WMS HIGHRES « 1 m » (non natif, 1 001² nœuds) | sans perte | 38 035 | 26 369 | 37 690 | 21 763 | 38 867 |
| | ε = 0,5 m | 12 522 | 4 921 | 16 129 | 4 273 | 21 268 |
| | ε = 1 m | 7 617 | 2 763 | 10 232 | 2 499 | 18 961 |
| WMS HIGHRES « 0,5 m » (non natif, 2 001² nœuds) | sans perte | 56 476 | 38 961 | 58 939 | 32 245 | 60 460 |
| | ε = 0,5 m | 18 434 | 7 547 | 24 340 | 6 873 | 34 463 |
| | ε = 1 m | 11 311 | 4 607 | 15 317 | 4 315 | 29 025 |
| LiDAR HD 1 m (1 001² nœuds, 4 008 004 o) | sans perte | 143 022 | 90 067 | 135 712 | 69 775 | 176 080 |
| | ε = 0,5 m | 32 839 | 14 233 | 35 561 | 11 160 | 54 642 |
| | ε = 1 m | 18 533 | 7 889 | 20 555 | 6 988 | 35 984 |
| LiDAR HD 0,5 m (2 001² nœuds, 16 016 004 o) | sans perte | 486 905 | 335 953 | 501 065 | 295 048 | 640 546 |
| | ε = 0,5 m | 87 408 | 45 756 | 92 893 | 39 447 | 152 041 |
| | ε = 1 m | 48 552 | 24 827 | 51 495 | 23 273 | 89 865 |

Les « nœuds » incluent un nœud de bord de plus que de cellules (comme les tuiles du dépôt) : le surcoût par rapport à 1 km² exact est de 1 % à 5 m, 5 % à 25 m, et négligeable (≤ 0,2 %) aux pas de 1 m et 0,5 m.

### A.2 Photos JPEG WMS par site (octets)
| Palier | dense | pav | rural | aero |
|---|---|---|---|---|
| 12,5 m (80 px) | 2 350 | 2 194 | 1 668 | 1 954 |
| 3 m (333 px) | 30 217 | 30 878 | 14 986 | 17 764 |
| 1 m (1 000 px) | 241 017 | 248 291 | 131 318 | 144 373 |
| 0,5 m (2 000 px) | 825 061 | 843 624 | 522 052 | 561 411 |
| 0,2 m (5 000 px) | 3 556 629 | 3 597 323 | 2 688 870 | 2 807 901 |

### A.3 Existant du dépôt (`data/`, mesuré le 01/12/2026 sur le disque)
`data/mnt` 34 873 930 o (BIL 25 m) ; `data/mnt-fgt` 1 172 676 o ; `data/ortho` 10 493 719 o ; `data/ortho-detail` 25 221 696 o ; `data/bati` 34 658 761 o ; `data/vegetation` 10 287 081 o ; `data/eau` 603 698 o ; `data/cours_eau` 660 537 o ; `data/climat` 27 708 610 o.

### A.4 Dalles LiDAR HD de la zone
100 dalles dont le centre est dans le carré de 10 km × 10 km : `HEAD` de `https://data.geopf.fr/telechargement/download/LiDARHD-NUALID/NUALHD_1-0__LAZ_LAMB93_OL_2025-02-20/LHD_FXX_<XXXX>_<YYYY>_PTS_LAMB93_IGN69.copc.laz` pour `XXXX` de 0844 à 0853 et `YYYY` de 6503 à 6512 (coin nord-ouest, en km). Un `GetFeature` WFS sur `IGNF_LIDAR-HD_METADONNEE:metadata` avec la même emprise renvoie 137 dalles (celles qui touchent le carré) ; seules les 100 dont le centre est dans le carré ont été comptées.
