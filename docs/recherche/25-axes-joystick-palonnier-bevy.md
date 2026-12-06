# Axes de joystick, palonnier et gaz avec Bevy 0.20.1

Date : 2026-12-06. Recherche sur les sources locales (registre Cargo) ; aucun `cargo` lancé.

Base des chemins Bevy et gilrs (registre) : `C:\Users\mathi\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\`.
Chemins courts ci-dessous : `bevy_input/…` = `bevy_input-0.20.1/…`, `bevy_gilrs/…` = `bevy_gilrs-0.20.1/…`, `gilrs/…` = `gilrs-0.11.2/…`, `gilrs-core/…` = `gilrs-core-0.6.8/…`.

## Résumé

1. Bevy 0.20.1 ne connaît que 6 axes et 19 boutons standard (manette de console). Tout le reste passe par `GamepadAxis::Other(u32)` et `GamepadButton::Other(u32)`.
2. Sous Windows, bevy_gilrs passe par gilrs-core `windows_wgi` (WGI, pas DirectInput). Les axes d'un joystick générique n'ont pas de nom : ils sont numérotés 0, 1, 2… dans l'ordre WGI.
3. La conversion positionnelle de gilrs est trompeuse : l'axe 2 devient `RightStickX`, les axes 3, 4, 6, 7 deviennent des **boutons** (`LeftTrigger2`, `RightTrigger2`, `RightTrigger`, `LeftTrigger`), l'axe 5 devient `RightStickY`. Le code actuel lit `RightTrigger2` comme gaz : sur un HOTAS, ce bouton est l'axe 4, qui n'est pas forcément la manette des gaz.
4. Le palonnier à deux pédales sur un seul axe, la manette des gaz et le curseur de volets se lisent comme n'importe quel axe `Other(n)`, à condition d'identifier `n` une fois (écran de commandes).
5. Bevy fournit une zone morte et un seuil de changement par axe (`AxisSettings`), mais ni inversion, ni courbe, ni étalonnage min/max. Ces trois choses se font dans l'application.
6. Nom et identifiants : `Name` (nom WGI), `Gamepad::vendor_id()` et `product_id()`. Pas d'UUID ni de numéro de série exposés : deux périphériques identiques ne se distinguent pas.
7. Points non vérifiés : l'ordre exact des axes WGI, la présence des HOTAS dans la base SDL intégrée à gilrs (fichier non présent dans le registre), et le comportement WGI face aux périphériques DirectInput purs.

## (1) Variantes de `GamepadAxis` et `GamepadButton` (Bevy 0.20.1)

`GamepadButton` (`bevy_input/src/gamepad.rs:581-629`) :

| Variante | Ligne | Note |
|---|---|---|
| South, East, North, West | 583, 585, 587, 589 | A, B, Y, X sur Xbox |
| C, Z | 592, 594 | boutons « C » et « Z » (gilrs) |
| LeftTrigger, LeftTrigger2 | 597, 599 | gâchette et second bouton de gâchette |
| RightTrigger, RightTrigger2 | 601, 603 | idem à droite |
| Select, Start, Mode | 605, 607, 609 | |
| LeftThumb, RightThumb | 612, 614 | clics des sticks |
| DPadUp, DPadDown, DPadLeft, DPadRight | 617, 619, 621, 623 | croix directionnelle |
| **Other(u32)** | **628** | « boutons non standard », valeur « pas forcément stable entre plateformes » (doc ligne 625-627) |

`GamepadButton::all()` (ligne 633) renvoie 19 variantes standard.

`GamepadAxis` (`bevy_input/src/gamepad.rs:675-694`) :

| Variante | Ligne | Note |
|---|---|---|
| LeftStickX, LeftStickY | 677, 679 | |
| LeftZ | 682 | doc : « généralement l'axe des gaz d'un HOTAS » (ligne 680-681) |
| RightStickX, RightStickY | 684, 686 | |
| RightZ | 689 | doc : « lacet du manche principal, non supporté sur les manettes » (ligne 687-688) |
| **Other(u32)** | **693** | « HOTAS, potentiomètres, curseurs » ; valeur « pas forcément stable entre plateformes » (ligne 690-692) |

`GamepadAxis::all()` (ligne 698) renvoie 6 variantes standard. `GamepadInput` (ligne 718) regroupe `Axis(GamepadAxis)` et `Button(GamepadButton)`.

## (2) Conversion gilrs vers Bevy pour un périphérique générique

Chaîne complète, sous Windows, avec les réglages de Bevy :

- Bevy construit gilrs sans filtres par défaut : `bevy_gilrs/src/lib.rs:92-94` (`with_default_filters(false)`, `set_update_state(false)`). Le système tourne en `PreUpdate`, avant `InputSystems` (`lib.rs:110`).
- Seul filtre appliqué : `axis_dpad_to_button` (`bevy_gilrs/src/gilrs_system.rs:48`). Il convertit les axes DPad en boutons.
- Les événements `Axis` passent par `convert_axis` (`bevy_gilrs/src/converter.rs:28-42`). Les axes standard sont convertis (30-35). **Axe inconnu** : `GamepadAxis::Other(code.into_u32())` (ligne 36). Les DPadX/DPadY renvoient `None` (ligne 40), et l'événement est ignoré (`gilrs_system.rs:97-99`).
- Les événements `Button` passent par `convert_button` (`converter.rs:3-26`). **Bouton inconnu** : `GamepadButton::Other(code.into_u32())` (ligne 24).
- Un axe mappé sur un bouton (cas des gâchettes) arrive comme `ButtonChanged` (`gilrs_system.rs:82-95`) et est stocké comme valeur analogique de bouton.
- Côté gilrs, `AxisValueChanged` est traité dans `gilrs/src/gamepad.rs:288-330` : si le code est mappé sur un bouton, on émet `ButtonChanged` (294-320) ; si mappé sur un axe, `AxisChanged` (321-323) ; sinon `Axis::Unknown` (324-328), donc `Other`.
- Normalisation : `axis_value` (`gilrs/src/gamepad.rs:1155-1179`) ramène la valeur entière dans [-1, 1] ; `btn_value` (1181-1187) la ramène dans [0, 1] pour les boutons.
- Mapping par défaut (`gilrs/src/mapping/mod.rs:62-170`) : seuls les codes natifs connus sont mappés. Ce tableau est le piège principal sous Windows, voir le tableau ci-dessous.
- Codes natifs WGI (`gilrs-core/src/platform/windows_wgi/gamepad.rs`) : axes 0 LSTICKX (802-805), 1 LSTICKY (806-809), 2 RSTICKX (810-813), 3 LT2 (814-817), 4 RT2 (818-821), 5 RSTICKY (822-825), 6 RT (826-829), 7 LT (830-833), 8 LEFTZ (834-837), 9 RIGHTZ (838-841). Hat : Switch 0 et 1 = DPADX et DPADY (843-850). Boutons : 0 WEST (852-855), 1 SOUTH (856-859), 2 EAST (860-863), 3 NORTH (864-867), 4 LT (868-871), 5 RT (872-875), 6 LT2 (876-879), 7 RT2 (880-883), 8 SELECT (884-887), 9 START (888-891), 10 LTHUMB (892-895), 11 RTHUMB (896-899), 12 MODE (900-903), 13 C (904-907), 14 Z (908-911).
- Mapping par défaut (`gilrs/src/mapping/mod.rs:79-113`) : `AXIS_LT2` et `AXIS_RT2` vers `Btn(LeftTrigger2)` et `Btn(RightTrigger2)` (102-103) ; `AXIS_LT` et `AXIS_RT` vers `Btn` (100-101) ; `AXIS_LSTICKX/Y` (105-106), `AXIS_LEFTZ` (107), `AXIS_RSTICKX/Y` (108-109), `AXIS_RIGHTZ` (110), DPadX/Y (111-112).
- Les codes absents du périphérique sont retirés (`mapping/mod.rs:152-162`).
- Si la base SDL intégrée contient l'UUID du périphérique, son mapping remplace le mapping par défaut (`gilrs/src/gamepad.rs:1005-1029`, `mapping/mod.rs:267-371`). UUID WGI d'un périphérique brut : bus USB, vendor et product (`gilrs-core/.../windows_wgi/gamepad.rs:557-586`).

**Conséquence pour un périphérique à 4 axes (X, Y, lacet ou gaz, curseur) sans entrée SDL**, à partir du mapping par défaut ci-dessus :

| Axe WGI (index) | Bevy |
|---|---|
| 0 | `GamepadAxis::LeftStickX` |
| 1 | `GamepadAxis::LeftStickY` |
| 2 | `GamepadAxis::RightStickX` (mauvais nom si c'est un curseur ou un axe Z) |
| 3 | `GamepadButton::LeftTrigger2` (bouton, valeur 0 à 1, repos à 0,5) |
| 4 | `GamepadButton::RightTrigger2` (bouton, idem) |
| 5 | `GamepadAxis::RightStickY` |
| 6 | `GamepadButton::RightTrigger` (bouton) |
| 7 | `GamepadButton::LeftTrigger` (bouton) |
| 8 | `GamepadAxis::LeftZ` |
| 9 | `GamepadAxis::RightZ` |
| 10 et plus | `GamepadAxis::Other(0x10000 + index)` (calcul `(kind << 16) | index`, `gilrs-core/.../windows_wgi/gamepad.rs:788-790`, `EvCodeKind::Axis = 1`, `gilrs-core/.../windows_wgi/gamepad.rs:763-767`) |

Boutons WGI : index 0 à 14 sont nommés (`GamepadButton::West`, `South`, `East`, `North`, `LeftTrigger`, `RightTrigger`, `LeftTrigger2`, `RightTrigger2`, `Select`, `Start`, `LeftThumb`, `RightThumb`, `Mode`, `C`, `Z`). Index 15 et plus : `GamepadButton::Other(index)` (`EvCodeKind::Button = 0`, donc `into_u32()` = index). Le bouton 0 d'un manche est donc `West`, pas un numéro.

Hat (croix du chapeau) : deux axes Switch, convertis en DPadX/Y (`gilrs/src/ev/filter.rs:241`, `270`), puis en boutons DPad par `axis_dpad_to_button`. Le chapeau arrive donc en `DPadUp/Down/Left/Right`.

Le code actuel (`crates/fg-rendu/src/scene.rs:391-392` pour le manche, `:400` pour `RightTrigger2`) suit ce mapping. Avec un HOTAS branché, le gaz lu en `RightTrigger2` est l'axe 4, qui peut être autre chose.

## (3) Valeur brute et identité d'un axe `Other`

- Lecture de la valeur : `Gamepad::get(GamepadAxis::Other(n))` (`bevy_input/src/gamepad.rs:406-408`, borné à [-1, 1]) ou `get_unclamped` (413-415). `Gamepad` est un composant d'entité : `bevy_input/src/gamepad.rs:376-388`.
- Valeur stockée : la valeur brute, sans zone morte (`gamepad.rs:1617-1623`, `filtered_value.raw` stocké à la ligne 1623). La valeur avec zone morte n'est que dans `GamepadAxisChangedEvent` (ligne 1625).
- Valeur absente : `Axis::get` renvoie `None` tant que l'axe n'a jamais bougé (`bevy_input/src/axis.rs:55-60`). Un axe qui ne bouge jamais n'a donc pas de valeur de repos connue.
- Entier brut : non exposé. La valeur est normalisée par gilrs en f32 (`gilrs/src/gamepad.rs:1155-1179`).
- Nom du périphérique : `Name` inséré à la connexion (`bevy_input/src/gamepad.rs:1527-1528`) à partir de `DisplayName` WGI (`gilrs-core/.../windows_wgi/gamepad.rs:552-555`, repli « unknown » ligne 554). Exemple de la doc Bevy : « HID-compliant game controller » (`bevy_input/src/gamepad.rs:1574`).
- Identifiants : `Gamepad::vendor_id()` (392-397) et `product_id()` (399-404), issus de `HardwareVendorId` et `HardwareProductId` WGI (`gilrs-core/.../windows_wgi/gamepad.rs:616-622`).
- UUID : Bevy ne l'expose pas (commentaire `bevy_input/src/gamepad.rs:1552-1553`, renvoi à gilrs issue 153). gilrs l'expose (`gilrs/src/gamepad.rs:830`), mais le `Gilrs` de Bevy est `pub(crate)` (`bevy_gilrs/src/lib.rs:46`), donc inaccessible.
- Identifiant de l'instance : `NonRoamableId` existe dans gilrs-core (`windows_wgi/gamepad.rs:546-548`) mais gilrs ne l'expose pas (aucune occurrence dans `gilrs/src`). Deux manches identiques (même VID, PID et nom) sont indistinguables.
- Persistance : à la déconnexion, `Gamepad` est retiré mais l'entité est conservée (`bevy_input/src/gamepad.rs:1542-1545`). Un composant `GamepadSettings` posé sur l'entité survit donc à la reconnexion.

Clé de configuration proposée : « nom + VID:PID ». Elle est ambiguë pour deux périphériques identiques.

## (4) Zone morte, étalonnage et seuil fournis par Bevy

- `GamepadSettings` (`bevy_input/src/gamepad.rs:744-756`) : composant requis par `Gamepad` (ligne 375). Champs : `default_axis_settings` (748), `axis_settings: HashMap<GamepadAxis, AxisSettings>` (754). Le `HashMap` est par entité, donc par périphérique. Accès : `get_axis_settings` (790-793), repli sur la valeur par défaut.
- `AxisSettings` (992-1002) : quatre bornes et un seuil. Valeurs par défaut (1005-1013) : `livezone_upperbound` 1.0, `deadzone_upperbound` 0.05, `deadzone_lowerbound` -0.05, `livezone_lowerbound` -1.0, `threshold` 0.01.
- Constructeur : `AxisSettings::new(livezone_lowerbound, deadzone_lowerbound, deadzone_upperbound, livezone_upperbound, threshold)` (1039-1046). Setters `set_*` et `try_set_*` pour chaque borne et le seuil (1090-1264).
- Fonction de zone morte : `clamp` (1270-1280) met à 0 dans la zone morte et à ±1 au-delà de la zone active. Entre les deux, interpolation linéaire (`get_axis_position_from_value`, 1311-1331). **Pas de courbe ni d'inversion** : il n'y a aucun champ pour cela.
- Seuil : `filter` (1295-1308) ne met à jour `analog` que si la variation est supérieure ou égale à `threshold` (1284-1288). La valeur lue peut donc être en retard d'au plus 0,01 par défaut. Plage acceptée pour le seuil : 0,0 à 2,0 (message d'erreur, `gamepad.rs:318`).
- Étalonnage min/max d'un axe : non fourni. Un manche qui n'atteint pas ses vraies butées n'est pas corrigé. Il faut le faire dans l'application.
- Zone morte gilrs : `gilrs/src/gamepad.rs:181-188` n'applique la zone morte gilrs (`deadzone`, 0,1 par défaut, ligne 41) et le filtre Jitter que si `default_filters` est vrai. Bevy le désactive (`bevy_gilrs/src/lib.rs:93`), donc la zone morte gilrs n'est pas appliquée. Seul `AxisSettings` agit.

## (5) Limites connues de gilrs sous Windows (joysticks)

Vérifié dans les sources :

- Backend Windows : WGI uniquement. Le paquet gilrs a la fonctionnalité `wgi` par défaut (`gilrs/Cargo.toml:44`). Les modules Windows sont `windows_wgi` et `windows_xinput` (`gilrs-core/src/platform/mod.rs:41-46`), parmi les modules `default`, `linux`, `macos`, `wasm` (`gilrs-core/src/platform/`). Il n'y a pas de module DirectInput dans le registre.
- XInput : seulement pour les manettes Xbox. `xinput` n'est pas dans les fonctionnalités par défaut (`gilrs/Cargo.toml:50`).
- Énumération : `RawGameControllers()` (`windows_wgi/gamepad.rs:84`). Un périphérique que WGI ne voit pas comme contrôleur brut n'apparaît pas.
- Valeurs : WGI donne un axe en [0, 1] ; gilrs le convertit en `(valeur × 65535 − 32768)` (`windows_wgi/gamepad.rs:406`), donc dans la plage i16 (`axis_info` 689-696). Pas de min/max ni de zone morte fournis par WGI : l'étalonnage est à faire par l'application.
- Nommage : aucun nom d'axe (pas de « rudder » ni « throttle ») : seul le numéro WGI est connu. Le lien numéro vers fonction dépend de l'ordre du descripteur HID.
- Au-delà de 10 axes : pas de limite dans gilrs (liste `AxisCount`, `windows_wgi/gamepad.rs:724-742`), mais les axes 10 et plus sont `Other`.
- Hat : deux axes Switch ; la convention de signe Y est inversée dans gilrs (`windows_wgi/gamepad.rs:451`).
- Nom : `DisplayName` peut être générique (voir ci-dessus), donc non unique.

NON VÉRIFIÉ (sources hors registre, non lues) :
- ordre des axes WGI pour un HOTAS donné (dépend du descripteur HID du périphérique, pas des sources locales) ;
- présence des HOTAS courants dans la base SDL intégrée à gilrs (le fichier `gamecontrollerdb.txt` est généré dans `OUT_DIR` et n'est pas dans le registre) ;
- comportement de WGI face aux périphériques DirectInput purs (absents de WGI) ;
- valeur initiale d'un axe au repos : si WGI n'émet pas d'événement à la première lecture, un axe jamais bougé n'a pas de valeur (voir (3)). Test à faire en matériel.

## Proposition de conception : écran « Commandes »

Une seule source de vérité : `config/commandes.txt`, par périphérique, à côté de `fenetre.txt` et `graphismes.txt`. Lecture à l'ouverture et à chaque connexion.

1. Liste des fonctions : roulis, tangage, palonnier, gaz, volets, air-frein, trim. Chaque ligne : « Détecter ».
2. Détection : « bougez le manche ». On écoute `GamepadAxisChangedEvent` (`bevy_input/src/gamepad.rs:266`). Axe retenu : celui dont l'écart à sa position de repos dépasse 0,3 en 2 s. Enregistre `GamepadAxis::Other(n)` ou l'axe standard, et `Gamepad` (entité) pour le nom et VID:PID.
3. Clé du périphérique : « nom|VID:PID » (voir (3) pour l'ambiguïté des périphériques identiques).
4. Par fonction, réglages : `axe` (ou `bouton`, ou `chapeau` pour DPad), `inverse` (booléen), `zone_morte` (0 à 0,3), `courbe` (exposant p, 0,5 à 3, sur la valeur signée), `min` et `max` (étalonnage : l'utilisateur bouge chaque axe à fond ; on garde les extrêmes vus).
5. Pipeline dans fg-rendu, pas dans Bevy : lire `Gamepad::get` (valeur brute), étalonnage linéaire min..max vers -1..1, zone morte, puis courbe, puis inversion. Bevy ne fournit rien de cela (voir (4)).
6. Seuil Bevy : mettre `threshold` à 0,0 sur le `GamepadSettings` du périphérique (`try_set_threshold`, `gamepad.rs:1251`) pour supprimer le retard de 0,01.
7. Aperçu en direct : pour chaque fonction, une barre avec la valeur brute (`get`) et la valeur traitée, plus le numéro `Other(n)` détecté.
8. Gaz et volets : pas de zone morte par défaut ; un curseur ou une manette des gaz doit aller à 0 au repos. Le repos de la gâchette `LeftTrigger2` (0,5) doit être pris en compte dans l'étalonnage.
9. Rétrocompatibilité : si aucun réglage, garder le comportement actuel (manette de console : `LeftStickX/Y`, `RightTrigger2`).
10. Garde-fous : bloquer la détection si deux fonctions prennent le même axe ; avertir si un axe n'a jamais bougé pendant l'étalonnage.
11. Test en matériel (NON VÉRIFIÉ jusqu'ici) : valeur de repos d'un axe jamais bougé, ordre des axes du HOTAS cible, présence ou absence de mapping SDL pour ce périphérique.

## Rapport

- Recherche faite dans les sources du registre (Bevy 0.20.1, gilrs 0.11.2, gilrs-core 0.6.8) ; aucun `cargo` lancé, aucun fichier existant modifié.
- Le mapping gilrs par défaut mappe les axes 3, 4, 6 et 7 sur des boutons de gâchette ; le gaz lu en `RightTrigger2` (`scene.rs:400`) peut être un autre axe sur un HOTAS.
- Bevy n'a ni inversion, ni courbe, ni étalonnage : tout est à faire côté application.
- Non vérifié : ordre des axes WGI, présence des HOTAS dans la base SDL, comportement avec les périphériques DirectInput purs, valeur de repos d'un axe jamais bougé.

Cortex raté : "lecture des axes gamepad dans la fonction input" → crates/fg-rendu/src/scene.rs:330 (trouvé, mais en 6e position ; les premiers résultats n'ont rien à voir).
