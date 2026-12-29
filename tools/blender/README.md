# Planeurs et leurs cockpits (`aeronefs/`, `pieces/`)

Les dix fichiers `assets/models/planeurs/*.glb` (ASK 21, DG-101G, ASW 20, Discus-2c, ASH 31 Mi, extérieur et cockpit) sont construits par script à partir de pièces réutilisables (`pieces/`) et de la description de chaque type (`aeronefs/types_planeurs.py`).

```
blender -b --python-exit-code 1 --python tools/blender/aeronefs/construire.py -- [types…] [--brouillon] [--sans-poste] [--sortie DIR]
python3 tools/blender/aeronefs/verifier.py
```

Le moteur lit les propriétés des nœuds (`axe`, `course`, `graduation`, `axe_roulis`) pour animer verrière, commandes et aiguilles.

**Limites.** Les cotes viennent des valeurs publiées ; les fuselages du Discus-2c et de l'ASH 31 sont estimés, les postes des monoplaces ont une disposition supposée. Rien n'a été comparé à des photos ni à un plan trois vues. Provenance et licences (dont les éléments FlightGear GPL de `aeronefs/sources_gpl/`) : `THIRD_PARTY_NOTICES.md`.

Le remorqueur reste généré par `build_fleet_glb.py`.

# Cockpit et pilote (Blender, script, sans interface)

**Cockpit générique provisoire, à remplacer par un modèle fait d'après un planeur réel.** Ce n'est pas un planeur réel : monoplace moderne de 21 m d'envergure, forme et dimensions inventées. Le pilote est un mannequin neutre, sans ressemblance avec une personne réelle. Tout est généré par script, sans licence tierce, sans téléchargement.

## Relancer

```
# 1. textures (Python système : NumPy + Pillow ; `pip install pillow` si absent)
python tools/blender/textures.py

# 2. modèles (Blender 5.3, ligne de commande)
"C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" --background --factory-startup --python tools/blender/cockpit.py
"C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" --background --factory-startup --python tools/blender/pilote.py

# 3. contrôle (échoue si un nœud manque ou si une limite est dépassée)
"C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" --background --factory-startup --python tools/blender/verifier.py

# 4. aperçus -> docs/images/37-cockpit-apercu-1..4.jpg
"C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" --background --factory-startup --python tools/blender/apercus.py
```

Sorties : `assets/models/cockpit.glb`, `assets/models/pilote.glb`, textures dans `assets/textures/`. Les scripts sont déterministes (graine fixe). `fg_common.py` contient les outils et les constantes partagées (point d'œil, posture, planche).

## Repère

Blender : nez +Y, haut +Z, droite +X, mètres, origine = centre de gravité. L'export convertit (x, y, z) → (x, z, −y) : dans le `.glb`, **nez −Z, haut +Y, droite +X** (repère Bevy). Point d'œil : Blender (0 ; 0,90 ; 0,42) = glTF (0 ; 0,42 ; −0,90), nœud vide `eye`. Le `.glb` n'a pas d'animation : le code anime les nœuds.

## Conventions d'animation (côté Bevy)

Toutes les rotations ci-dessous sont des rotations **locales glTF**. Rappel : une rotation positive autour de +X envoie le haut (+Y) vers +Z, c'est-à-dire **vers le pilote** (en arrière). Pousser un levier vers l'avant (nez baissé pour le manche) est donc un angle **négatif** autour de X ; si le code raisonne en « positif = vers l'avant », il doit inverser le signe.

| Nœud | Pivot (origine du nœud) | Mouvement |
|---|---|---|
| `needle_*` | axe de l'aiguille, sur le cadran | rotation autour de **+Z local** ; +Z = normale du cadran **dirigée vers le pilote** ; sens horaire vu du pilote = angle négatif ; rotation de repos identité = début d'échelle |
| `stick` | plancher (0 ; 1,25 ; −0,34 en Blender), repos vertical, hauteur 0,45 m | tangage : rotation autour de **X local** (positif = haut du manche vers le pilote, donc « tirer ») ; roulis : autour de **Z local** |
| `pedal_left`, `pedal_right` | centre de la plaque de pied | translation le long de **Z local**, ±0,05 m (−Z = vers l'avant) |
| `airbrake_handle`, `flap_lever`, `gear_lever`, `trim_lever`, `ballast_bar` | pied du levier, sur la console | rotation autour de **X local** (pose modelée = repos) |
| `release_handle` | support sous la planche | translation le long de **Z local**, 0,06 m vers le pilote (+Z) |
| `yaw_string_anchor` | haut du pare-brise, dans l'axe (Blender 0 ; 1,62 ; 0,31) | vide ; **−Z local = avant du planeur** ; le fil s'y attache |
| `eye` | point d'œil | vide ; −Z local = avant du planeur |
| `pilot_seat_origin` | surface d'assise sous les hanches (Blender 0 ; 1,045 ; −0,335) | vide ; le bassin du pilote est 0,115 m au-dessus |

Les rotations de repos des commandes sont l'identité (axes locaux = axes monde). Chaque nœud animé a un nom unique et une translation propre non nulle (vérifié par `verifier.py`). `stick_grip`, `stick_button` sont enfants de `stick` ; `pedal_*_pad` enfant de `pedal_*`.

**Aiguilles : hiérarchie.** Les cadrans sont inclinés de 20 ° (haut de la planche vers l'avant). Pour que la rotation de repos de chaque aiguille soit l'identité, l'inclinaison est portée par le nœud parent `panel_frame` ; les aiguilles et cadrans en sont enfants avec une rotation locale identité. Leur +Z local est donc la normale du cadran, vers le pilote (contrôlé dans `verifier.py`). La rotation de repos du nœud est l'identité : le code écrit directement `transform.rotation = Quat::from_rotation_z(−angle)`. Les aiguilles portent aussi ces valeurs en `extras` glTF (`deg_par_unite`, `valeur_repos`…).

## Cadrans : valeur → angle

**Valeurs NON VÉRIFIÉES**, inspirées d'un planeur générique ; à remplacer par les échelles du planeur réel. Angle = rotation **horaire** vu du pilote depuis le repos ; pour le code : `rotation = Quat::from_rotation_z(−angle)`. Échelles linéaires.

**Badin** (`needle_asi`, 0 à 300 km/h sur 330 °, 1,1 °/(km/h), repos = 0 km/h à 7 h) ; arc vert 85–190 km/h, arc jaune 190–280, trait rouge à 280.

| km/h | 0 | 50 | 85 | 100 | 150 | 190 | 250 | 280 | 300 |
|---|---|---|---|---|---|---|---|---|---|
| angle (°) | 0 | 55 | 93,5 | 110 | 165 | 209 | 275 | 308 | 330 |

**Variomètre** (`needle_vario`, −5 à +5 m/s sur 270 °, 27 °/(m/s), repos = −5 m/s en butée basse, zéro à 9 h, arc vert en montée, rouge en descente).

| m/s | −5 | −2,5 | 0 | +2,5 | +5 |
|---|---|---|---|---|---|
| angle (°) | 0 | 67,5 | 135 | 202,5 | 270 |

**Altimètre** (repos = 0 à 12 h ; chiffres 0 à 9). Grande aiguille `needle_alt_long` : 1000 m par tour, 0,36 °/m. Petite aiguille `needle_alt_short` : 10 000 m par tour, 0,036 °/m (un chiffre = 100 m pour la grande, 1000 m pour la petite).

| altitude (m) | 0 | 250 | 500 | 1000 | 5000 | 10000 |
|---|---|---|---|---|---|---|
| grande, angle (°) | 0 | 90 | 180 | 360 | 360·5 | 360·10 |
| petite, angle (°) | 0 | 9 | 18 | 36 | 180 | 360 |

**Compas** (`needle_compass` = la rose, un disque texturé, cap 0 en haut au repos ; le trait de foi est fixe sur `dial_compass`). La rose tourne à l'inverse du cap : cap h° → rotation de **+h°** autour de +Z (anti-horaire vu du pilote). Échelle 360 °, 1 °/°. Table : cap 0 → 0 ° ; 90 → +90 ; 180 → +180 ; 270 → +270.

**Bille** (`slip_ball`, enfant de `panel_frame`) : à déplacer le long de X local, ±0,0105 m ; pour rester dans le tube courbe (rayon ≈ 0,037 m) la monter de x²/(2·0,037) le long de Z local (≈ 1,5 mm en butée).

## Contenu

- **Verrière** : `canopy_glass` (vitre séparée, `glass` : transmission 1, rugosité très faible, IOR 1,5, léger teint, micro-rayures et trait de poussière par textures), `canopy_arch_front`, `canopy_rail_left`, `canopy_rail_right`, `canopy_arch_rear` (tubes à section elliptique).
- **Coque** : `cockpit_tub` (gelcoat), `cockpit_floor` (carbone), `floor_mat`, `nose_deck` (nez), `console_left`, `console_right`.
- **Planche** : `instrument_panel`, `visor`, cadrans `dial_asi`, `dial_alt`, `dial_vario`, `dial_compass`, `dial_slip` (80 mm : badin, variomètre, altimètre ; 57 mm : compas, bille) avec anneaux `bezel_*` en relief, `screen_main` (+ `screen_bezel`), `radio_box`, `switch_plate`, `switch_bank`.
- **Commandes** : `stick`, `pedal_left`, `pedal_right`, `release_handle` (jaune), `airbrake_handle` (bleue), `flap_lever`, `gear_lever`, `trim_lever`, `ballast_bar`, `lever_mounts`, `console_wear`.
- **Siège** : `seat_shell`, `seat_pan`, `seat_back`, `headrest`, `headrest_post`, `harness_straps` (4 points), `harness_buckle`.
- **Matériaux** : `carbon`, `gelcoat_white`, `panel_dark`, `panel_dark_worn` (zones d'usure près des poignées : rugosité 0,42), `metal_brushed`, `fabric_harness`, `fabric_seat`, `glass`, `rubber`, `dial_face`, `dial_asi`/`dial_alt`/`dial_vario`/`dial_compass`/`dial_slip`, `compass_rose`, `needle_white`, `release_yellow`, `airbrake_blue`, `button_red`, `screen_main`.
- **Pilote** (`pilote.glb`, racine `pilot_root`) : `pelvis` → `torso` → `head` (+ `hair`), `arm_{left,right}_upper` → `arm_*_lower` → `hand_*`, `leg_{left,right}_upper` → `leg_*_lower` → `leg_*_foot`, plus `eye` et `pilot_seat_origin`. Pose assise cuite dans la géométrie (cinématique inverse) : chaque nœud a une rotation locale identité et son origine sur l'articulation (cou, épaule, coude, poignet, hanche, genou, cheville). Main droite sur le manche, main gauche sur la poignée d'aérofreins, pieds sur le palonnier. Le nœud `head` porte `masquer_en_vue_subjective` (le point d'œil est à la surface de la tête). Proportions : 1,75 m assis, 0,915 m de la fesse au sommet de la tête (0,89 m en vertical, tronc incliné de 27 °).

## Limites et réserves

- Cockpit et pilote sont **génériques et provisoires**. Aucune cote n'est tirée d'un planeur réel.
- Les valeurs des cadrans sont **non vérifiées**.
- Vitre : l'export utilise `KHR_materials_transmission`. Si le rendu à transmission coûte trop cher dans Bevy, forcer `AlphaMode::Blend` avec un alpha d'environ 0,15. Les aperçus rendent la vitre en alpha 0,18 (EEVEE floute la transmission jusqu'à un voile laiteux) : c'est un substitut d'aperçu, pas le matériau exporté.
- Les aperçus ont un ciel, un sol et un soleil ajoutés pour le rendu ; la vue de côté est une coupe (cuve et nez masqués) ; la vue depuis l'œil masque la tête.
- Le fuselage extérieur, les ailes et l'empennage ne font pas partie de ce modèle.
- Les textures de normale et de rugosité sont partagées (une image, plusieurs matériaux) ; la rugosité est livrée en trois variantes (`scratches_roughness*.png`) car le format glTF ne permet pas de multiplier une texture de rugosité par un facteur.
- Champ de vue : depuis l'œil, le cône ±35 ° en horizontal × [−10 °, +25 °] en vertical est entièrement libre (vitre exceptée, elle est transparente). Seuls la planche (jusqu'à −14 °), la visière (−12 °), la cuve (−13 °), le becquet et le cadre avant de verrière (−11 °) dépassent dans la bande [−15 °, −10 °], en bas du champ.
