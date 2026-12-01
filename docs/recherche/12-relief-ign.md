# 12 — Relief réel de la région Lyon–Pilat (IGN)

*Rédigé le 21/11/2026. Ce qui est vérifié, ce qui ne l'est pas.*

## Source et licence
- **Correction du 01/12/2026 : le relief actuellement chargé n'est PAS du RGE ALTI mais de la BD ALTI® à 25 m** (`GetCapabilities` de la couche `ELEVATION.ELEVATIONGRIDCOVERAGE` : « MNT BDAlti V1 », « BDAlti V1 au pas de 25m » ; mesure de l'agent d'étude, doc 21 §2.1, que j'ai recoupée). Le RGE ALTI à 5 m est la couche `…HIGHRES`.
- **Mise à jour 01/12/2026** : le RGE ALTI à 5 m (couche `…HIGHRES`, **2 912 tuiles de 1,28 km, 740 Mo**, corridor de 65,5 × 71,7 km) est posé sur la BD ALTI avec un fondu de 600 m (`fg_zone::tile::Blend`) et **chargé à la demande** (`fg_zone::real::LazyMosaic`, cache de 512 tuiles) ; écart mesuré entre les deux sources : −0,8 m en moyenne autour de Corbas (jusqu'à 25 m aux carrières), −0,2 m en moyenne au Pilat avec un |écart| moyen de 3,1 m (jusqu'à 33 m sur les versants).
- **Donnée** : ~~RGE ALTI®~~ BD ALTI® (pas de 25 m) de l'IGN, servie par la Géoplateforme (`data.geopf.fr`, service WMS, couche `ELEVATION.ELEVATIONGRIDCOVERAGE`, projection Lambert-93, format BIL 32 bits). Accès testé le 21/11/2026 : réponse `200` ; première tuile (autour de 848 000 / 6 500 000, au sud-ouest de Corbas) à ≈ 252 m, cohérente avec la plaine lyonnaise.
- **Licence** : l'IGN a ouvert ses données publiques (BD ORTHO®, RGE ALTI®, BD TOPO®…) sous Licence Ouverte Etalab 2.0 au 1ᵉʳ janvier 2021 ([IGN, communiqué repris par ActuIA](https://www.actuia.com/index.php/en/news/the-igns-public-data-relating-to-topography-relief-and-visualization-of-the-territory-are-free-and-open-to-the-public/) ; [fiche data.gouv.fr du RGE](https://www.data.gouv.fr/fr/datasets/referentiel-a-grande-echelle-rge/)). Mention à conserver : « Source : IGN ». **Non vérifié** : les conditions d'usage propres au service Géoplateforme (quotas, usage intensif) : à relire sur geoservices.ign.fr avant toute distribution à grande échelle. Aucune donnée n'est versionnée dans le dépôt (`data/` est ignoré) : chacun la télécharge avec le script.
- L'accord avec l'IGN évoqué dans le brief n'est donc pas nécessaire pour le relief (licence ouverte) ; il le resterait pour tout usage hors licence ouverte.

## Ce que fait le code
- `tools/telecharger-mnt.ps1` : télécharge 132 tuiles de 257 × 257 nœuds (maille 25 m, 6,4 km de côté), soit une zone de 65 km × 70 km : du Pilat à l'ouest et au sud, à l'est lyonnais, au nord de Lyon. ≈ 35 Mo. Reprise automatique : les tuiles présentes sont conservées.
- `fg-zone::real::load_mosaic` : lit les tuiles (première ligne au nord → retournée), comble les « sans donnée », les range dans la `Mosaic` (erreur de quantification ≤ 0,05 m). Repère local : x est, y nord, origine = aérodrome de Lyon-Corbas. Hors zone : sol plat de repli.
- Client : `fg-rendu --lyon` (dossier `data/mnt` par défaut) ; `--pos x y` pour partir ailleurs (le Crêt de la Perdrix est à ≈ (−24 600, −31 800)).
- Mesure : altitudes de la zone 125 à 1 428 m (le Crêt de la Perdrix culmine à 1 432 m) ; 132 tuiles chargées en quelques centaines de millisecondes.

## Limites connues
- **Position de l'aérodrome** : 45,6542° N, 4,9136° E d'après une recherche web (autres sources : 45°39′15″ N, 4°54′48″ E, soit ≈ 70 m d'écart). À corriger sur l'AIP (fiche AD 2.LFHJ) ; l'altitude publiée est ≈ 199 m, le MNT donne ≈ 203 m à l'origine choisie. L'orientation réelle de la piste n'est pas reprise : les départs se font vers l'est.
- **Maille de 25 m** : le service rééchantillonne le MNT à 1 m ; la maille fine (1 à 5 m) autour des aérodromes viendra avec les niveaux de détail et le *streaming*.
- **Photos aériennes (BD ORTHO®)** : téléchargées par `tools/telecharger-ortho.ps1` (WMS `ORTHOIMAGERY.ORTHOPHOTOS`, 512 × 512 pixels par tuile de 6,4 km, soit 12,5 m par pixel, 7 Mo en JPEG, 103 Mo décodées en mémoire). Hors couverture, couleurs procédurales. Les quatre tuiles autour de l'aérodrome sont à 2048 pixels (3,1 m par pixel). Textures de morceaux de 512 / 256 / 128 pixels selon le niveau, avec mipmaps et anisotrope ×8, **compressées en BC1** par un encodeur maison (boîte englobante, mode 4 couleurs, PSNR > 28 dB sur le test) : mesuré en zone dense, 115 i/s contre 103 i/s en RGBA8 et −270 Mo de mémoire. **Photos en streaming** : seuls les noms de fichiers et les dimensions (en-tête JPEG) sont gardés ; une photo est décodée à la demande, avec un **niveau de réduction** (pyramide) choisi d'après la taille du texel du morceau demandé (les morceaux lointains lisent des versions réduites, jamais sous 16 × 16 pixels), dans un **cache LRU de 160 Mo** et avec un verrou par tuile contre les décodages simultanés. Mesures (Roblox en parallèle) : Pilat 989 Mo de pic (1 096 Mo avant la pyramide), zone dense 1 292 Mo (1 356 Mo) ; 108 à 112 i/s. Gain modeste aujourd'hui (132 photos tiennent presque dans le cache) mais **le principe passe à l'échelle** : la mémoire ne dépend plus de la taille de la carte. Limites : coutures entre niveaux de détail, textures non compressées sur GPU. **Bâti** : BD TOPO® `BDTOPO_V3:batiment` par WFS (`tools/telecharger-bati.ps1`, 4 tuiles autour de l'aérodrome : 57 884 bâtiments reçus, 56 897 après dédoublonnage, 33 Mo de GeoJSON) ; `fg-zone::bati` (lecture, triangulation par découpage d'oreilles, extrusion, index spatial) ; hauteur médiane 5,2 m, maximum 49,3 m ; hauteurs déduites : 80 par étages (×3 m, NON VÉRIFIÉ), 316 par défaut (6 m, NON VÉRIFIÉ). Reste à faire : forêts et eau (BD TOPO), toits en pente, textures de façade.
- **Codec de tuile** : `FGT1` codec 1 (prédiction plane + Golomb-Rice par blocs de 32, sans perte sur les hauteurs quantifiées). Mesuré sur 40 tuiles réelles de 257 × 257 nœuds : 10,6 Mo de BIL → 1,60 Mo (pas 0,1 m), 1,19 Mo (pas 0,25 m), 0,92 Mo (pas 0,5 m), soit ×6,6, ×8,9 et ×11,5. Non atteint : ×20.
- Pas de météo réelle : le climat ERA5 reste à faire.

## Aérodrome de Lyon-Corbas (LFHJ) : ce qu'on sait, ce qui manque
*Relevé du 22/11/2026 par recherche web ; la fiche AIP officielle (SIA, AD 2.LFHJ) n'a pas pu être lue (visualiseur JavaScript).*

| Information | Valeur | Source | Confiance |
|---|---|---|---|
| Position | 45,652778° N, 4,912222° E (Wikipédia FR, converti depuis DMS) ; 45,654202° N, 4,91361° E (OurAirports) : **190 m d'écart** | Wikipédia, OurAirports | moyenne |
| Altitude | 198 m (650 ft) ; 199 m selon Wikipédia | cvvl.fr, Wikipédia | bonne |
| Pistes | 18L/36R et 18R/36L, 900 m, herbe, l'une réservée aux planeurs (OurAirports ne donne qu'une piste 18/36 d'environ 885 m) | Wikipédia FR, OurAirports | moyenne |
| Remorquage | DR 400 180 ch (club CVVL) | cvvl.fr | bonne (le DR400/180R est au catalogue) |
| Planeurs du CVVL | Astir, Ventus, LS8, Twin Astir, Janus, Duo Discus | cvvl.fr | bonne |
| **MANQUE** | QFU en degrés, circuit de piste, sens de remorquage habituel, bois de Chapotin, hauteur de largage | — | — |

Conséquence : `--cap` est un réglage libre ; l'origine du repère local (45,6542° N, 4,9136° E) peut être décalée de ≈ 190 m par rapport à la piste réelle.

## Codec 2 du relief (22/11/2026)
FGT1 **codec 2** : prédiction plane (comme le codec 1), résidu binarisé façon Elias-gamma, chaque décision codée par un codeur par intervalles binaire adaptatif avec **contextes** (énergie des voisins, signe, motifs d'égalité exacte entre hauteurs voisines : le RGE ALTI est en partie rééchantillonné d'une grille plus grossière, d'où des lignes et colonnes répétées) ; entiers seulement, donc décodage identique sur toute machine. Mesuré sur 40 tuiles réelles de 257 × 257 :

| Pas (erreur max) | codec 1 | codec 2 | gain | contre le BIL | décodage à chaud |
|---|---|---|---|---|---|
| 0,1 m (5 cm) | 1 598 525 o | 1 092 248 o | 31,7 % | ×9,7 | 6,0 ms |
| 0,25 m (12 cm) | 1 189 614 o | 827 890 o | 30,4 % | ×12,8 | 5,2 ms |
| 0,5 m (25 cm) | 918 991 o | 644 625 o | 29,9 % | ×16,4 | 4,4 ms |

Essais sans gain : filtres adaptatifs (NLMS), mélanges de prédicteurs (MED, moyennes), correction de biais par contexte, contextes de grande fenêtre. `from_bytes` lit les trois codecs et refuse proprement les charges tronquées, corrompues (CRC) ou les en-têtes hostiles avant toute allocation. **Reste** : ÷ 20 non atteint **sans perte** ; voir le codec 3 ci-dessous.

### Codec 3 (perte bornée)

Prédiction plane en boucle fermée sur les valeurs reconstruites, résidu quantifié par un pas entier `q` (jusqu'à `2 ε` quand on part des hauteurs sources f64 avec `to_bytes_lossy_from`), même codeur à contextes que le codec 2, décodage entier. L'écart maximal **mesuré** (le codeur rejoue le décodage) est écrit dans l'en-tête (`max_err`). Mesuré sur 40 tuiles réelles de 257 × 257 contre le BIL f32 : **×16,4** (ε = 0,25 m), **×21,8** (ε = 0,5 m), **×29,9** (ε = 1,0 m), écart maximal mesuré égal à ε ; décodage 4 à 6 ms. Essais sans gain face au plan : prédicteurs lissés, LMS, interpolation hiérarchique (les ondelettes CDF 5/3 n'ont donc pas été retenues). `from_bytes` lit les codecs 0 à 3 et refuse pas nul, prédicteur inconnu, erreur absurde, charge tronquée ou corrompue.

## Utilisation à l'exécution

Le codec n'était lu par personne : `load_mosaic` ne connaissait que le BIL. Il est maintenant branché sur la chaîne réelle (30/11/2026).

**Convertir.** `fgpack <dossier_bil> <dossier_sortie> [--eps 1.0] [--sans-perte]` (binaire de `fg-zone`, sans dépendance de plus) lit chaque `<ix>_<iy>.bil`, écrit `<ix>_<iy>.fgt` et copie `origine.txt` dans le dossier de sortie. Par défaut : codec 3 avec une erreur maximale de `--eps` mètres (1,0 par défaut) ; `--sans-perte` : codec 2 (erreur au plus 0,05 m, la quantification de 0,1 m). Chaque `.fgt` est **relu et comparé au BIL** avant d'être compté : l'erreur affichée est mesurée, pas déduite. Le même code est exposé en bibliothèque (`fg_zone::real::pack_dir`).

**Charger.** `load_mosaic(dossier, repli)` accepte des `.bil`, des `.fgt`, ou un mélange, détectés par extension. Si une tuile existe dans les deux formats, **le BIL l'emporte**. Un `.fgt` est vérifié contre `origine.txt` (même nombre de nœuds, même maille, même origine que la tuile BIL du même nom) ; un fichier tronqué, corrompu (CRC), d'un autre format ou d'une autre grille est refusé avec le nom du fichier, sans panique. La structure `Mosaic` et le `RealInfo` obtenus sont les mêmes que via le BIL (mêmes tuiles, mêmes bornes, même repli plat) ; seules les hauteurs diffèrent, d'au plus `eps`. Pour s'en servir : `fgpack data/mnt data/mnt-fgt --eps 1.0`, puis pointer le client sur `data/mnt-fgt` (le dossier de sortie est autonome).

**Mesuré** sur les 132 tuiles réelles de `data/mnt` (257 × 257 nœuds, maille de 25 m, BIL f32 : 264 196 octets par tuile, 34 873 872 octets en tout), erreur maximale mesurée sur les 132 tuiles contre les hauteurs du BIL :

| Mode | FGT1 (total) | Facteur | Erreur max mesurée | Facteur par tuile (min – max) |
|---|---|---|---|---|
| `--sans-perte` (codec 2) | 3 593 788 o | ×9,7 | 0,05 m | non relevé |
| `--eps 0.5` | 1 600 212 o | ×21,8 | 0,50 m | non relevé |
| `--eps 1.0` | 1 172 618 o | ×29,7 | 1,00 m | ×19,8 – ×108,9 |
| `--eps 2.0` | 849 497 o | ×41,1 | 2,00 m | ×25,8 – ×169,8 |

Soit 34,9 Mo de BIL ramenés à 1,2 Mo (ε = 1 m) ou 0,85 Mo (ε = 2 m). Les tuiles les plus légères montent à ×109 (ε = 1 m), la plus lourde reste à ×19,8. Contrôle de bout en bout (test `#[ignore] chaine_reelle_bil_fgt_load_mosaic`, `FG_MNT=<dossier>` pour pointer un autre dossier que `data/mnt`) : les hauteurs de la mosaïque rechargée depuis les `.fgt` diffèrent de celles de la mosaïque BIL de 1,00 m (ε = 1) et 2,00 m (ε = 2) au maximum, aux nœuds. Décodage : 4 à 6 ms par tuile (mesure du codec, plus haut), donc de l'ordre de la demi-seconde pour les 132 tuiles ; non remesuré sur `load_mosaic` complet.

**Ce que ça ne fait pas.** Le client (`fg-rendu`, `fg-sim`) n'a pas été modifié : il appelle toujours `load_mosaic` sur le dossier qu'on lui donne, donc rien ne change tant qu'on ne lui donne pas un dossier de `.fgt`. Le script `tools/telecharger-ortho.ps1` liste encore les tuiles par `*.bil` (il lui faut le dossier BIL). L'erreur ε est mesurée aux nœuds ; entre deux nœuds, l'interpolation bilinéaire (combinaison convexe des quatre nœuds) ne dépasse pas ε non plus par rapport à la même interpolation sur le BIL. En revanche, 1 à 2 m d'erreur sur des pentes de planeur (portance de pente, thermiques déclenchés par le relief) n'a pas été évalué en vol ; Mathis juge « reconnaissable » l'erreur de 2 à 3 m, à confirmer à l'œil sur le rendu.
