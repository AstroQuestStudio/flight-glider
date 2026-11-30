# 18 — Ombres cuites dans la texture du sol

*Rédigé le 30/11/2026. Cœur seulement (`fg-zone::shadow`) : l'application dans la texture du client (`fg-rendu`) reste à faire. Ce qui est vérifié, ce qui ne l'est pas.*

## But et limites
Soleil **fixe** : les ombres des bâtiments et des arbres sont calculées une fois par morceau de texture de sol, sous forme d'un masque d'octets que le client multiplie dans la couleur du sol. Aucune ombre dynamique, aucune ombre portée sur les objets eux-mêmes (planeur, bâtiments entre eux), aucune ombre du relief (montagne qui cache le soleil).

Le module est pur calcul (pas de Bevy, pas de `data/`) et déterministe : même entrée, même masque, octet pour octet.

## API (`fg_zone::shadow`)
| Élément | Rôle |
|---|---|
| `Sun { dir }` | vecteur **vers** le soleil, repère local (x est, y nord, z haut). `Sun::new(dir)` normalise et refuse les directions non finies, nulles, rasantes ou sous l'horizon ; `Sun::from_azimuth_elevation(az°, él°)` (azimut depuis le nord vers l'est : 180 = soleil au sud). |
| `MIN_SUN_Z = 0,02` | seuil de la composante verticale (≈ 1,1° d'élévation) : en dessous, tout est éclairé. |
| `Occluder::Building { footprint, height_m }` / `Occluder::Tree { x, y, height_m, kind }` | un objet qui projette une ombre ; `from_building(&Building)` et `from_tree(&Tree)` pour les types du chargeur. |
| `shadow_reach(h, sun)` | portée de l'ombre `h·√(1−sz²)/sz` (m), distance horizontale pied → ombre du sommet. |
| `occluder_shadow_bbox(o, sun)` | boîte `[xmin, ymin, xmax, ymax]` de l'ombre (pied et couronne compris) : la bonne façon de choisir les occulteurs qui touchent un carré. |
| `shadow_mask(x0, y0, size, n, sun, occluders)` | `n²` octets, ligne 0 au nord ; 255 = soleil, `SHADOW_LEVEL = 120` = ombre franche. |
| `apply_to_rgba(rgba, mask)` | RGB × `mask/255` (arrondi au plus proche), alpha inchangé, 255 = couleur inchangée. |

**Sélection des occulteurs par le client.** `shadow_mask` écarte lui-même, à bas coût, tout occulteur dont la boîte d'ombre ne touche pas le carré (marge d'un texel comprise) : on peut lui passer plus d'objets que nécessaire. Mais pour ne pas parcourir tout le jeu de données, l'appelant doit chercher dans une couronne autour du carré : largeur = `shadow_reach(h_max, sun)` + demi-étendue de l'objet (bâtiments rangés par `bati::grid` dans la cellule de leur **centroïde** : ajouter la plus grande demi-emprise ; arbres : 0,36·h). Par exemple, un bâtiment de 40 m avec un soleil à 45° projette son ombre à 40 m ; un arbre de 25 m avec un soleil à 20° (portée 69 m) à ≈ 78 m. Un soleil à 5° d'élévation donne une portée de ≈ 11,4·h : à manier avec une hauteur maximale connue.

## Convention de texels
Celle de `fg-rendu::ortho::chunk_texture` : texel `(r, c)` ↔ `x = x0 + size·c/(n−1)`, `y = y0 + size·(1 − r/(n−1))`. Le module calcule `c/(n−1)` d'abord (donc le dernier texel tombe exactement sur `x0 + size`, à l'ulp près), ce qui diffère de l'écriture de `chunk_texture` par au plus quelques ulp, sans conséquence.

**Arêtes communes.** Deux carrés voisins (même `size`, même `n`, `x0'` = `x0 + size`) lisent les mêmes points le long de leur arête commune. Le masque y est identique parce que le flou n'utilise pas de bord replié : la couverture est tramée sur une grille élargie d'un texel de chaque côté (avec les occulteurs voisins), puis lissée, puis rognée. Testé (arête est/ouest et arête nord/sud, 60 bâtiments et 200 arbres, soleil à 38°). **Non testé** : carrés de niveaux de détail différents (pas différent, donc points différents) ; il y aura une marche à la jonction, comme pour la couleur.

## Méthode
1. **Bâtiment (prisme vertical).** Pour un soleil de pente `p = (sx/sz, sy/sz)`, un point de hauteur `z` projette son ombre en `(x, y) − z·p`. L'ombre du prisme est le balayage de l'emprise par le segment `[0, d]`, `d = −h·p`. Ce balayage est exactement l'union de : l'emprise, l'emprise décalée de `d` et le parallélogramme balayé par chaque arête (un point du balayage qui n'est ni dans l'une ni dans l'autre traverse le bord de l'emprise, donc est dans un parallélogramme). Chaque pièce est remplie par lignes de balayage, règle **pair-impair** : l'anneau peut être concave, orienté dans un sens ou dans l'autre. Le remplissage compte un texel dans la pièce si son centre y est (arête haute et bord droit exclus), donc le sens de l'anneau ne change rien (testé : masques égaux).
2. **Feuillu.** Couronne = ellipsoïde de révolution (rayon 0,36·h, demi-hauteur 0,42·h, centre à 0,62·h, comme `trees_view.rs`). Sa projection oblique sur le sol est exactement une ellipse : centre à `(x, y) − 0,62·h·p`, demi-axe perpendiculaire à la direction d'ombre `a = 0,36·h`, demi-axe le long de la direction `√(a² + b²·|p|²)` avec `b = 0,42·h` (forme quadratique `Q = I − p·pᵀ/(|p|² + a²/b²)`, vérifiée par le cas du soleil au zénith : disque de rayon `a`). Plus un trait de tronc : rectangle du pied à l'ombre du bas de la couronne (0,2·h), demi-largeur `max(0,015·h ; 0,1 m)`, prolongé de sa demi-largeur à chaque bout (valeurs NON VÉRIFIÉES ; `trees_view.rs` ne dessine pas de tronc).
3. **Conifère.** Cône de `trees_view.rs` (base de rayon 0,22·h à 0,12·h du sol, sommet à h) : disque de la base (la projection d'un cercle horizontal est un cercle de même rayon) ∪ triangle formé du sommet et des deux points de tangence (enveloppe convexe exacte), plus le trait de tronc jusqu'à la base.
4. **Union.** Tout est marqué dans une même grille de couverture 0/1 : les recouvrements ne rendent jamais plus sombre que `SHADOW_LEVEL`.
5. **Pénombre.** Noyau binomial 3×3 `[1 2 1]⊗[1 2 1]/16` sur la couverture (passes séparables, entiers). Niveau final `255 − couverture·135/16` arrondi. Le flou fait ± 1 texel (≈ 1 m pour 2048 m en 2048 texels), indépendamment de la distance à l'objet : c'est le choix « simple » proposé ; un rayon proportionnel à la distance (pénombre réelle, voir plus bas) n'est pas fait.

## Approximations NON VÉRIFIÉES
- **Sol plat** sous chaque objet : la pente du terrain est ignorée. Sur un versant orienté vers le soleil l'ombre réelle est plus courte, sur un versant opposé elle est plus longue ; sur un terrain à 15° l'erreur de longueur peut atteindre quelques dizaines de pour cent. Aucune mesure faite.
- Toits plats et verticalité des murs (`Building::height` : hauteur du toit au-dessus du sol local, `Building::ground` ignoré).
- Forme des couronnes : ellipsoïde ou cône réguliers, comme le rendu 3D (donc cohérents avec lui), mais une couronne réelle est irrégulière et en partie translucide : l'ombre d'un feuillu est moins franche que `SHADOW_LEVEL` en réalité (non quantifié).
- Pénombre constante de ±1 texel. La pénombre réelle a une largeur d'environ `d × 0,0093` pour un objet qui projette à la distance `d` (diamètre apparent du Soleil ≈ 0,53°, valeur d'ordre de grandeur de mémoire, non vérifiée dans ce dépôt) : 0,1 m pour une ombre de 10 m, bien moins qu'un texel. Le flou de 1 texel est donc plus doux que la réalité, voulu pour masquer le crénelage.
- `SHADOW_LEVEL = 120` (soit 47 % de la lumière directe) est un choix visuel. Il ne distingue pas lumière directe et lumière diffuse.
- Un texel se compte dans l'ombre si son centre y est : un objet plus étroit qu'un texel (tronc de 0,2 m, sommet d'un cône) peut disparaître ou n'apparaître qu'en pénombre (observé en test : 204 au pied d'un tronc, 171 près du sommet d'un cône de 20 m).
- Le soleil est fixe : l'heure de la journée est un paramètre de lancement, pas de mise à jour pendant le vol.

## Entrées invalides
Ignorées sans panique, jamais de masque partiellement faux : soleil non fini / nul / rasant / sous l'horizon, `n < 2`, `size ≤ 0` ou non fini, `x0` / `y0` non finis → masque entièrement à 255 (vide si `n²` déborde `usize`) ; occulteur avec une coordonnée non finie, une hauteur négative, nulle ou non finie, ou un anneau de moins de 3 points → ignoré. Une direction non unitaire est tolérée (seuls les rapports `sx/sz`, `sy/sz` comptent).

## Mesures
Machine du développement (fréquence du processeur non relevée ; une séance précédente l'avait notée bridée à ≈ 1,2 GHz, donc ces temps sont plutôt un majorant), profil `dev` du dépôt (`opt-level = 1`, dépendances à 3 : le module est dans le crate, donc en `opt-level = 1`), un seul fil, 5 essais, `cargo test -j 1 -p fg-zone cout_2048 -- --ignored --nocapture`. Carré de 2048 m en 2048 × 2048 texels, 2 000 bâtiments de 8 à 25 m (5 sommets, hauteur 6 à 20 m) et 20 000 arbres de 8 à 25 m répartis au hasard (déterministe) :

| Soleil | `shadow_mask` | Part du carré à l'ombre |
|---|---|---|
| élévation 45°, azimut 180° | 32–33 ms | 69 % |
| élévation 20°, azimut 220° | 47–50 ms | 91 % |

- `apply_to_rgba` sur 2048² texels : ≈ 7 ms.
- Un morceau de 256 m en 256² texels, tous les occulteurs passés (le test de boîte les écarte) : ≈ 1,1 ms.
- Mémoire : 3 tampons d'environ `n²` octets (couverture, passe horizontale, sortie).

Remarque : la densité de ce banc (20 000 arbres sur 4,2 km²) est volontairement élevée ; elle donne de l'ordre de la moitié du carré à l'ombre, ce qui est irréaliste pour un paysage ouvert. Le coût est dominé par le flou (≈ 4 millions de texels × 2 passes) et par l'élargissement du tramage, pas par le nombre d'occulteurs. Mesure faite sur ce banc seulement : pas de mesure sur les vraies données de Lyon.

## Tests
`crates/fg-zone/src/shadow.rs`, sans `data/` : 20 tests (+ 1 `#[ignore]` de mesure) couvrant : bâtiment de 10 m au soleil de 45° venant du sud (intérieur sombre, 5,5 m au nord sombre, 20,5 m au nord éclairé, sud/est/ouest éclairés), azimuts est et nord, pénombre monotone et plancher `SHADOW_LEVEL` en cas de recouvrement, bâtiment en L (angle rentrant éclairé), anneau inversé (égalité exacte), occulteur hors du carré (avec `shadow_reach` et `occluder_shadow_bbox`), carrés voisins (arêtes est/ouest et nord/sud identiques), feuillu (ombre au nord, zénith = disque), conifère, soleil rasant ou invalide, entrées invalides, déterminisme et indépendance de l'ordre, direction non normalisée, types du chargeur, `apply_to_rgba` (alpha intact, 255 neutre, longueurs différentes, texture avec mipmaps).

## Ce qui reste à faire
- Brancher le masque dans `fg-rendu` (texture de sol, une fois par morceau ; régénérer les mipmaps après `apply_to_rgba`, qui ne traite que le niveau 0).
- Ombre du **relief** et prise en compte de la pente (altitude du sol sous chaque objet : un modèle d'ombre sur terrain par lancer de rayons sur le MNT).
- Pénombre proportionnelle à la distance à l'objet ; ombre moins franche pour la végétation.
- Éclairage cohérent avec le soleil fixe sur les maillages (bâtiments, arbres) : hors du périmètre de ce module.
