# ADR 0007 — Zones de France, paliers de qualité, cuisson locale et streaming

**Statut : PROPOSÉ (01/12/2026)** — demande de Mathis : une fois le jeu téléchargé, le client peut **cuire** (télécharger et préparer en local) **n'importe quelle zone de France** à **différents niveaux de qualité**, ou la **streamer** (aussi avec plusieurs niveaux de qualité) ; des textures boostent la qualité ; l'ensemble doit offrir un niveau de qualité **massif**, avec des **maisons 3D de qualité majeure** et des LOD pour les performances. Aucun code de ce gestionnaire n'existe encore ; cet ADR fixe ce qu'on construit et dans quel ordre. **Pas d'ADR sans validation de Mathis.**

## 1. Ce qui existe déjà (mesuré sur le dépôt, zone Lyon-Corbas)
| Donnée | Outil | Résolution / maille | Taille mesurée | Par tuile de 6,4 km (41 km²) |
|---|---|---|---|---|
| Relief (RGE ALTI) | `telecharger-mnt.ps1`, `fgpack` | 25 m ; codec 3, ε = 1 m | 34 Mo brut, **1,4 Mo codé** (132 tuiles ; ×24,7) | brut 262 Ko, **codé ≈ 10,6 Ko** |
| Photos larges (BD ORTHO) | `telecharger-ortho.ps1` | 12,5 m par pixel (512 px) ; 3,1 m au centre (2048 px) | 11 Mo (132 tuiles) | ≈ 58 Ko (large), ≈ 727 Ko (centre) |
| Photos détail (BD ORTHO) | `telecharger-ortho-detail.ps1` | **0,5 m** (3200 px par 1,6 km) | **25 Mo pour 16 tuiles = 41 km²** | ≈ **25 Mo** (0,61 Mo/km²) |
| Bâti (BD TOPO) | `telecharger-bati.ps1` | emprises + hauteur | 34 Mo pour 4 tuiles = 164 km², 56 897 bâtiments | ≈ 8,5 Mo (GeoJSON brut) |
| Végétation, eau, cours d'eau (BD TOPO) | `telecharger-sols.ps1` | polygones, polylignes | 9,9 Mo, 0,6 Mo, 0,65 Mo (4 tuiles) | ≈ 2,5 / 0,15 / 0,16 Mo |
| Climat (ERA5) | `telecharger-climat.ps1` | série horaire 1995–2024 | 27 Mo (une fois) | — |

Le client sait déjà charger ces dossiers (`--lyon [dossier]`), décoder les photos à la demande (cache de 160 Mo), construire le bâti, les arbres et l'eau par cellules, et se replier proprement quand une donnée manque.

## 2. Extrapolation à la France métropolitaine (ordres de grandeur, **NON VÉRIFIÉ**)
**Mise à jour du 01/12/2026 : mesures réelles.** Le tableau ci-dessous est l'estimation initiale ; [`docs/recherche/21`](../recherche/21-tailles-couches-ign.md) la remplace par des **mesures sur échantillons** (extrapolées linéairement, donc **estimées**). Corrections : (1) le bâti BD TOPO brut fait **≈ 31 Go** (pas 114 Go : l'estimation étendait la densité de Lyon à tout le pays), la BD TOPO brute complète ≈ 64 Go ; (2) photos JPEG de la Géoplateforme : 3 m ≈ 13 Go, 1 m ≈ 106 Go, **0,5 m ≈ 380 Go** (pas 336), 0,2 m ≈ 1,7 To ; (3) relief **5 m** compressé par `fgpack` (ε = 1 m) ≈ **1,1 Go** pour toute la France (≈ 2,4 Go au rythme du Pilat, un seul échantillon) ; MNT LiDAR HD à 0,5 m ≈ 20 Go ; (4) **le relief actuel du simulateur est de la BD ALTI à 25 m, pas du RGE ALTI** (corrigé le 01/12, voir doc 12) ; (5) **budget 50 Go** (consigne du 01/12) : base France ≈ 20 Go, il reste ≈ 29 Go, soit ≈ 40 000 km² de photos à 0,5 m ou ≈ 9 000 km² à 0,2 m. Le chargement des tuiles de relief **à la demande** (`fg_zone::real::LazyMosaic`, PR de la même date) lève la contrainte de mémoire pour le relief fin.
Surface prise à ≈ 551 000 km² (≈ 13 450 tuiles de 6,4 km ; chiffre de mémoire, à confirmer avec une source IGN).
| Palier | Contenu | Taille France estimée | Remarque |
|---|---|---|---|
| **Léger** | relief 25 m codé + photos 12,5 m | **≈ 0,15 + 0,8 ≈ 1 Go** | tient dans le jeu livré (cible 20 Go) |
| **Standard** | + bâti compacté + végétation + eau | quelques Go, **dépend du format compact du bâti** (le GeoJSON brut ferait ≈ 114 Go : inacceptable, à recoder) | le bâti brut est 40 fois plus lourd que le relief codé : le recodage est le vrai chantier |
| **Élevé** | photos 3 m + relief 5 m | à mesurer (relief 5 m ≈ 25 fois les mailles du 25 m) | |
| **Massif** | photos **0,5 m** + relief 1 m | photos seules **≈ 336 Go** | impossible à tout cuire : réservé à des **zones choisies** (rayon de quelques dizaines de km autour d'un aérodrome) ou au **streaming** |

**Conclusion** : « n'importe quelle zone à n'importe quelle qualité » ne tient qu'en travaillant **par zone** (rectangle ou disque choisi par le joueur) avec une **estimation de taille affichée avant de lancer**, et **par palier**.

## 3. Conception
- **Catalogue de zones** : fichier versionné décrivant la grille de tuiles de 6,4 km (mêmes indices que le relief), les paliers disponibles par couche et la taille par tuile. Zones livrées avec le jeu : Lyon-Corbas au palier massif (déjà là) + le reste de la France au palier léger.
- **Cuisson locale** (« cook ») : l'utilisateur choisit une zone (carte de France du menu, déjà là), un palier par couche (relief, photos, bâti, arbres, eau) ; le gestionnaire affiche **taille estimée et temps estimé**, télécharge depuis les services IGN (WMS/WFS **data.geopf.fr**, déjà utilisés par nos scripts), convertit (relief → `fgpack`, photos → JPEG/BC1, bâti → format compact à définir), reprend après coupure (les scripts le font déjà : « relancer reprend où il s'est arrêté »). Tout dans un dossier de données choisi par le joueur.
- **Streaming** : tuiles demandées à la volée autour de l'appareil (rayon par palier), **cache disque borné** et réglable, remplacé par ancienneté ; **repli** automatique sur le palier cuit puis sur le palier léger si le réseau tarde ; aucune coupure de vol sur un échec réseau.
- **Qualité de rendu par palier** : chaque palier fixe la résolution des photos, le relief, la **densité de détail** (maisons à paliers de LOD, arbres, détail fin du sol) et les **textures de boost** (packs PBR) ; le préréglage graphique (léger, moyen, élevé, ultra) choisit ses limites ; le plancher visé reste **120 i/s en 720p, 60 i/s en 1080p**.
- **Bâtiments** (priorité demandée) : paliers de LOD : proche (détail : débord, cheminée, porte, puis lucarnes, balcons, volets, tuiles texturées, façades PBR), moyen (forme actuelle), lointain (volumes simples) ; fondu entre paliers ; mesure avant et après à chaque étape. Le palier proche est fusionné (PR #98), le reste est au TODO §5 quater.

## 4. Licences et sources (à vérifier avant publication)
Les services IGN utilisés sont sous **Licence Ouverte Etalab 2.0** (mention « Source : IGN ») d'après les métadonnées des scripts ; **à confirmer** pour une redistribution commerciale du jeu et pour la **mise en cache** d'images streamées. Le streaming « à la Flight Simulator » exige de relire les conditions d'usage de `data.geopf.fr` (limites de débit, usage intensif) : **aucun usage intensif n'a été testé**.

## 5. Ordre de travail proposé
1. Mesurer par tuile les tailles réelles aux autres paliers (relief 5 m, photos 3 m et 20 cm, LiDAR HD) : **rien n'est estimé de façon fiable aujourd'hui**.
2. Définir un **format compact du bâti** (emprises codées, hauteur, forme de toit) et l'outil de conversion ; objectif ≥ 10 fois plus petit que le GeoJSON.
3. Écrire le **catalogue** et l'outil de cuisson par zone (ligne de commande d'abord, menu ensuite) avec estimation de taille.
4. Brancher le **menu** (écran de choix de zone et de palier, carte de France déjà là).
5. **Streaming** avec cache disque et replis.
6. Packs de **textures de boost** et niveaux de détail du sol.

## 6. Ce qui reste à décider par Mathis
- Taille maximale acceptable du jeu livré et du dossier de données cuit (on supposait 20 Go livrés, 40 Go au plus, le 30/11) : **consigne de Mathis du 01/12 : 50 Go installés acceptés, streaming accepté** (fibre 500 Mbit/s supposée).
- Zones livrées avec le jeu (au-delà de Lyon).
- Accord sur le recours aux services IGN pour le streaming (conditions d'usage à relire).
- Priorité entre « bâti détaillé » (déjà commencé) et « gestionnaire de zones » (grand chantier).
