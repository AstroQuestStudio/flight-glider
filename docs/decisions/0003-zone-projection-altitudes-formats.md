# 0003 — zone, projection, altitudes et formats (21/11/2026)

Statut : **ACCEPTÉ le 21/11/2026** par délégation de Mathis (« c'est toi qui gères à 100 % le repo »). Ce qui reste explicitement ouvert est listé en fin de document ; Mathis peut rouvrir cette décision à tout moment.

## 1. Contexte
Chaque élément (relief, thermiques, vent, sol) est adapté aux données locales d'une zone ; on construit donc un **paquet de zone** reproductible, Lyon d'abord, puis d'autres régions sans modifier le code (critère de `0001`). Données 100 % locales, aucun streaming réseau.

## 2. Décisions proposées

### 2.1 Repère
- **Lambert-93 (EPSG:2154)** pour la France : natif des données IGN, donc sans reprojection. Positions du cœur en mètres `f64` dans le plan de la zone.
- La **courbure terrestre est appliquée à l'affichage** (nuanceur de sommets) : 196 m d'abaissement à 50 km, 785 m à 100 km (d²/2R, estimation) ; sans elle les Alpes sont mal vues depuis la plaine.
- Distances et secteurs de tâche en WGS84 par projection inverse. Une autre région = une autre projection conforme déclarée dans son manifeste de zone.
- Rejeté pour la v1 : ECEF `f64` + ENU local (`09`, `A2`, `C2`). Il reste le plan B si la zone dépasse l'emprise où la projection plane est acceptable (à reconsidérer pour la moitié de la France ; question à trancher avant le palier « demi-France »).

### 2.2 Altitudes : quatre grandeurs, jamais mélangées
| Grandeur | Usage |
|---|---|
| hauteur **ellipsoïdale** (GNSS) | export IGC GNSS, croisement avec les traces |
| altitude **IGN69** (orthométrique) | cartes et MNT IGN, altitude des aérodromes |
| altitude **pression** | altimètre (QNH/1013), IGC pression, espaces aériens |
| hauteur **sol** | atmosphère (zi, thermiques), rendu |

Types distincts dans `fg-base` (pas de `f64` nu). Le passage ellipsoïdale ↔ IGN69 utilise la grille de conversion de l'IGN : **NON VÉRIFIÉ ici** (nom, licence et emprise de la grille à contrôler à la source avant de coder).

### 2.3 Origine flottante du rendu
`f32` relatif à une origine recentrée tous les ~8 km (méthode Veystralis, 0,33 mm mesuré au sol). Critère : un changement d'origine en finale déplace le point de contact de **moins de 1 cm** (`09` §3). À chaque changement d'origine : position, vitesse, orientation et vent sont transformés ensemble.

### 2.4 Terrain
- Quadtree **CDLOD** avec morphose, **une seule grille partagée** (65² ou 129² sommets) déplacée par une texture de hauteur par nœud (pas un `Mesh` par nœud : 240 Mo au sol chez Veystralis, `08` §1.2).
- Tuiles de hauteur `u16` (pas de 0,1 m) compressées zstd ; imagerie en tuiles de 512² en blocs BC1/BC7, pyramide au pas ×2 ; occupation du sol `u8`.
- Chargement hors du fil de rendu, téléversement plafonné (≤ 2 ms/image), préchargement dans l'axe de la vitesse, **repli sur la tuile parente**, jamais de blocage.
- **Un seul terrain physique** : une même pyramide d'altitudes alimente collision, pente et affichage (`09` §3) ; la résolution de contact est fixée par le paquet, indépendante du profil graphique ; le cœur a son propre cache CPU. Si les données manquent au départ, le lancement est suspendu et la tuile identifiée.
- Le **codec maison** (`0005`) se branche derrière un trait `TileDecoder` ; la référence simple (hauteurs 16 bits + zstd, BC7) est le défaut.

### 2.5 Paquet de zone (dossier, tous les fichiers portent un champ `schema`)
`zone.toml` (projection, emprise, couches, **SHA-256**, licences et mentions) · pyramides de tuiles · table `climat` (binaire ou Parquet) · aérodromes (CUP) · espaces aériens (OpenAir) · vecteurs. Paquets **immuables**, activation atomique d'un manifeste complet, retour à la version précédente.
**`zonegen` refuse de produire une couche sans licence déclarée.**

### 2.6 Autres formats versionnés
- **Planeur** : dossier `planeur.toml` + polaires de profils CSV (α, Re → Cl, Cd, Cm) + glTF + `validation.toml` ; chaque valeur porte `source` et `statut` (fait, estimation, hypothèse) ; SI.
- **Tâche** : import/export `.cup` ; forme interne TOML.
- **Trace** : IGC en sortie ; rejeu interne selon ADR 0004.
- **Instantané** : voir ADR 0004.

### 2.7 Tailles et paliers (estimations `08` §3.1, vérifiées par recalcul dans `10` §1)
| Palier | Contenu | Taille |
|---|---|---|
| Socle | hauteur 25 m + imagerie 5 m, toute l'emprise | < 10 Go |
| Standard | imagerie 2,5 m (≈ Condor 3 : 2,81 m/px) | ~5 Go par zone de la taille de Lyon |
| Haute définition, par région | imagerie 1,25 m + hauteur 5 m | ~22 Go |

Exclus : hauteur 1 m partout (550 Go), ortho 20 cm partout (3,44 To) ; pastilles de 4 × 4 km autour des aérodromes seulement.

### 2.8 Données et licences (`BIBLE.md` §4, `CONTRIBUTING.md` §5)
Admis : IGN (RGE ALTI, BD ORTHO, BD TOPO, LiDAR HD ; Licence Ouverte 2.0), Copernicus, ERA5 (CC-BY), ESA WorldCover. **BD TOPO à la place d'OSM** (ODbL exclu du paquet). **Interdits** : thermal.kk7.ch, Bing/Google, aspiration de WeGlide. Le WMTS IGN, limité à 5 requêtes / 5 s pour le téléchargement de fichiers, sera tiré à débit poli après un mot à l'IGN. Chaque licence relue une fois par un juriste avant la vente.

## 3. Zone de la première tranche
Corridor **Lyon–Pilat (~60 × 30 km)** détaillé ; banc 100 × 100 km (`PLAN-ULTIME` §2).

## 4. Mesures et critères
- Raccords, trous, datum, hauteur GPS contre un carré de contrôle (RGE ALTI).
- Banc n°1 : `bevytiles` contre terrain maison (p99 ≤ 16,6 ms, VRAM ≤ 4 Go, `10` §2).
- Un paquet d'une autre région généré **sans modifier le code**.

## 5. Risques
- Imagerie 5 m via WMTS dépend de l'accord et du débit IGN.
- Copernicus GLO-30 : restrictions 2026 signalées par `C2`, **non vérifiées** ; lire le site avant tout usage hors France.
- La projection plane peut devenir insuffisante au palier « demi-France ».

## 6. À décider par Mathis
1. Valider Lambert-93 pour la v1 et le renvoi du plan B ECEF au palier « demi-France ».
2. Q3 : quelle moitié de la France ; Q2 : paliers installés par défaut.
3. Accord de l'IGN pour le tirage WMTS (action de Mathis).
