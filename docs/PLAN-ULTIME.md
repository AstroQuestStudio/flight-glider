# Plan « l'ultime » : qualité maximale, coût minimal, grande carte

*22/11/2026. Demande de Mathis : sol et textures parfaits, codec de carte maison, nuages volumétriques, performances au sommet (éléments majeurs, LOD), textures virtuelles pour la grande carte. Ce document dit **où on en est, mesures à l'appui**, et ce qui reste. « Parfait » n'est pas promis : chaque ligne est mesurée ou marquée non faite.*

## 1. Sol et textures
| Brique | État | Mesure / limite |
|---|---|---|
| Relief IGN (RGE ALTI, 25 m) | ✅ | 132 tuiles, altitudes 125 à 1 428 m |
| Photos aériennes (BD ORTHO) | ✅ | 12,5 m par pixel, 3 m autour de l'aérodrome |
| Mipmaps + anisotrope ×8 | ✅ | pas de scintillement au loin |
| Compression GPU BC1 (encodeur maison) | ✅ | +12 % d'images/s, −270 Mo, à-coup max 30 ms contre 86 ms |
| Photos en streaming + pyramide + cache LRU | ✅ | mémoire indépendante de la taille de la carte (principe) ; Pilat 989 Mo |
| Bâti 3D (BD TOPO) | ✅ | 56 897 bâtiments, +275 Mo, −5 % d'images/s dans la zone la plus dense |
| **Coutures entre niveaux de détail** | ❌ | visibles ; piste : bordure d'un texel partagée entre morceaux voisins, ou texture virtuelle unique |
| **Résolution de près** | 🟡 | 3 m par pixel autour de l'aérodrome seulement ; le reste à 12,5 m |
| **Forêts, eau, routes en 3D** | ❌ | seulement dans la photo |
| **Textures de façade, toits en pente** | ❌ | toits plats, couleur par hachage |

## 2. Codec de carte
- **Fait** : FGT1 codec 1 (prédiction plane + Golomb-Rice) : relief ×6,6 à ×11,5 plus petit que le BIL selon l'erreur tolérée (5 à 25 cm), mesuré sur 40 tuiles réelles. BC1 pour les textures (GPU).
- **Objectif ×20 non atteint.** Pistes, par gain attendu : (1) codeur arithmétique adaptatif à contexte (typiquement 15 à 25 % de mieux que Rice) ; (2) transformée en ondelettes (CDF 5/3) avec quantification bornée, adaptée aux grands relieffs lisses (gain ×2 à ×4 attendu sur la plaine, non mesuré) ; (3) stocker la pyramide de réductions sur disque pour ne jamais décoder la pleine résolution au loin.
- **Photos** : le JPEG de l'IGN est déjà à ≈ 0,3 bit/pixel ; un recodage maison n'apporterait que peu. Le vrai gain disque est ailleurs : ne télécharger que la zone volée.

## 3. Textures virtuelles et grande carte
Aujourd'hui une texture est fabriquée **par morceau de terrain** à partir des photos décodées à la demande. Pour une carte de la taille de la France :
1. **Pyramide de tuiles sur disque** (z/x/y, 256² en BC1 ou ASTC), générée hors ligne depuis les sources ;
2. **table de pages** (virtual texture) : une grande texture « atlas » en mémoire graphique, plus une table qui dit quelle tuile est résidente où ; le terrain échantillonne l'atlas, plus de texture par morceau (supprime les coutures) ;
3. **retour de visibilité** (quelles tuiles voit-on ?) puis chargement asynchrone prioritaire par distance, éviction LRU, budget mémoire fixe ;
4. **sources** : tuilage IGN complet (WMTS) à la demande, avec cache disque.
Prérequis déjà posés : cache LRU, niveaux de réduction, décodage hors fil de rendu, BC1.

## 4. Nuages volumétriques
- **État** : cumulus = amas de sphères lissées (256 au plus), placés d'après les thermiques ; lisibles, pas volumétriques.
- **Objectif** : lancer de rayons dans un volume de densité (bruit de Worley-Perlin), éclairage par diffusion simple vers le soleil, résolution réduite avec reconstruction temporelle pour tenir sur l'iGPU.
- **Pistes** : (a) volumes de brouillard intégrés à Bevy (`FogVolume` + texture 3D de densité), mais ils demandent des ombres de lumière directionnelle (coût) ; (b) passe de post-traitement WGSL maison sur un buffer à demi-résolution ; (c) imposteurs (sprites éclairés) pour les nuages lointains. **Non commencé** : exige des essais visuels et des mesures sur l'iGPU avant tout choix.

## 5. Performances : éléments majeurs
Mesuré (portable, Roblox en parallèle donc relatif) : la scène complète (relief, photos BC1, bâti 4,5 km, ciel, planeur) tourne à 105-115 i/s à 720p, p99 ≈ 16-18 ms. Leviers par ordre de gain probable, à confirmer par mesure :
1. **Bâti** : fusionner par cellule → déjà fait ; ajouter LOD (toits seuls au loin, fondu d'apparition), instancier les formes répétées ;
2. **Terrain** : maillages par morceau (65² sommets) → grille partagée déplacée par une texture de hauteurs sur GPU (clipmaps), géomorphing, culling par morceau ;
3. **Nuages** : une seule passe volumétrique à résolution réduite plutôt que 256 maillages ;
4. **Ombres** : désactivées aujourd'hui ; cascades à 2 niveaux à étudier ;
5. **Protocole** : refaire tous les bancs **machine libre** (Roblox fermé), mesurer la mémoire graphique, ajouter un profil `release`.

## 6. Ordre proposé
1. Mesures machine libre + profil release (1 h, débloque les décisions).
2. Texture virtuelle avec table de pages (supprime les coutures, ouvre la grande carte).
3. Codec 2 du relief (arithmétique à contexte) puis ondelettes.
4. Nuages volumétriques (après essais sur l'iGPU).
5. LOD du bâti, clipmaps du terrain.
6. Forêts, eau, textures de façade.