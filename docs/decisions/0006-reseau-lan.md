# ADR 0006 — Jeu en réseau local (LAN) : un remorqueur et un planeur

**Statut : PROPOSÉ (22/11/2026)** — demande de Mathis : deux joueurs dans la même simulation, l'un dans le remorqueur, l'autre dans le planeur ; plus tard plusieurs planeurs, puis deux sièges dans un biplace. La **couche réseau** (crate `fg-net`, §6) et son **lien avec le cœur** (crate `fg-lan`, §7) sont codés ; le client Bevy (`fg-rendu`) n'est pas branché.

## 1. Ce que le code permet déjà
- Cœur **déterministe**, pas fixe de 240 Hz, entiers/flottants identiques d'une exécution à l'autre ; **rejeu exact bit à bit** (schéma 12) : mêmes commandes + mêmes réglages = même état, vérifié par empreinte.
- Remorquage = **un seul** objet `Tow` (remorqueur, câble, planeur) calculé dans un seul pas : la force du câble est une ressource partagée entre les deux appareils.
- Depuis le 22/11 : `Controls::tug_turn` (le remorqueur reçoit des commandes du joueur) ; mais **un seul planeur** et **un seul remorqueur** existent dans `Sim`, et le remorqueur est cinématique.

## 2. Options
| Option | Principe | + | − |
|---|---|---|---|
| **A. Hôte autoritaire** | L'hôte exécute le cœur ; chaque joueur envoie ses commandes (≈ 60 Hz) et reçoit des instantanés (≈ 30 Hz) qu'il interpole | simple, tolérant à la perte de paquets, le câble n'est calculé qu'une fois, adapté au LAN | l'hôte a toutes les ressources ; latence d'un aller-retour sur les commandes du joueur distant (≈ 1–5 ms en LAN) |
| **B. Lockstep déterministe** | Chaque machine exécute le même cœur ; seules les commandes (par pas de contrôle) s'échangent | trafic minimal, exact | un paquet perdu bloque tout le monde ; exige le déterminisme **entre machines** (libm déjà utilisée, mais à vérifier sur deux CPU différents) ; latence = la plus lente |
| **C. Client prédictif + réconciliation** | Chaque client simule son appareil, l'hôte corrige | commandes immédiates | complexité élevée (retour arrière de 240 Hz), câble difficile |

**Recommandation : A (hôte autoritaire)**, car le câble couple les deux appareils et que le réseau local est rapide. B reste possible plus tard (le rejeu exact en est la preuve de faisabilité) pour des courses en ligne.

## 3. Conception de l'option A
- **Transport** : UDP (`std::net`), trames de taille bornée ; fiabilité = numéros de séquence + commandes redondantes (chaque paquet contient les 4 dernières commandes). Pas de dépendance réseau externe au départ.
- **Messages** : `Rejoindre{rôle, version}`, `Commandes{pas, Controls}` (déjà sérialisable : codage du rejeu), `Instantané{pas, Snapshot réduit}`, `Événement{largage, rupture, panne}`, `Ping`.
- **Rôles** : `Planeur(i)`, `Remorqueur`, `Spectateur`. Une commande n'agit que sur le rôle de son émetteur ; l'hôte ignore les autres (anti-erreur, pas anti-triche : LAN de confiance).
- **Interpolation** : le client affiche l'état avec ≈ 2 instantanés de retard (déjà fait en local entre pas de simulation).
- **Câble** : calculé par l'hôte ; les clients ne reçoivent que les nœuds (17 positions) et la tension.
- **IA de remplissage** : un rôle sans joueur reste piloté par l'IA existante (planeur : `tow::autopilot`, remorqueur : `TugAi`), ce qui permet de jouer seul ou à deux sans changer le cœur.

## 4. Travail nécessaire (ordre, chaque étape testable)
1. `Sim` à **plusieurs** appareils : un remorqueur piloté (6 ddl, pas cinématique) + N planeurs reliés au câble (le câble ne relie que le premier planeur au départ). *Prérequis cœur, le plus gros morceau.*
2. Sérialisation d'un `Snapshot` réduit et d'un paquet de commandes (réutiliser le format du rejeu), tests d'aller-retour et de troncature.
3. Hôte et client en **boucle locale** (deux threads, `127.0.0.1`), test : le client reproduit l'état de l'hôte avec ≤ 2 pas de retard, avec 20 % de paquets perdus.
4. Interface : choisir le rôle, afficher les joueurs, vue depuis le remorqueur (existe) et vue planeur.
5. Deux machines réelles ; mesure de la latence et de la gigue ; essai à deux avec le club.
6. Ensuite : plusieurs planeurs, puis biplace (deux sièges = deux jeux de commandes sur un même corps).

## 5. Risques et questions ouvertes
- Le remorqueur **cinématique** ne réagit pas à la traction du câble comme un vrai avion : pour de la formation, il faut un modèle 6 ddl (marche à part).
- Déterminisme entre machines non vérifié (utile seulement pour l'option B).
- Pare-feu Windows, ports, découverte des parties sur le LAN (diffusion UDP).
- Besoin du club : scénarios de formation réels, ce qu'un instructeur veut voir et contrôler pendant un remorquage.

## 6. Implémentation de la couche réseau (`crates/fg-net`)
Ajoutée sur demande de Mathis avant la validation de l'ADR ; elle suit l'option A et reste réversible. Le crate ne dépend que de `std` (ni Bevy, ni `Sim` : `fg-base` n'est qu'une dépendance de test, pour vérifier que la cadence de 240 Hz copiée reste celle du cœur).

**Ce qui existe**
- `protocol` : paquets binaires petit-boutistes, écrits champ par champ (même principe que le rejeu), **version 1**. En-tête de 24 octets (magie `FGNT`, version, type, longueur, session, séquence, horloge de simulation en pas de 240 Hz) et CRC-32 final (même algorithme que `fg_zone::tile::crc32` et le rejeu, recopié). Messages `Hello`/`Welcome` (rôle demandé et attribué : Remorqueur, Planeur, Observateur ; refus `RoleTaken`, `UnsupportedVersion`, `HostFull`), `Input` (les 4 dernières commandes, 14 commandes en `f32`, dernier pas d'instantané connu), `State` (jusqu'à 4 aéronefs : position `f64`, vitesse et quaternion `f32`, commandes quantifiées sur 16 bits ; câble : statut et tension ; acquittement des commandes du destinataire), `Ping`/`Pong`, `Bye`. Un `State` à deux aéronefs fait **204 octets** (≈ 12 ko/s par client à 60 Hz) ; maximum d'un paquet : 1 200 octets (pas de fragmentation). Le décodage refuse sans panique : trop court, tronqué, trop long, mauvaise magie, autre version, CRC faux, type inconnu, valeur hors domaine (rôle, nombre d'éléments, pas non croissants, quaternion non unitaire), flottant non fini.
- `transport` : trait `Transport` et `UdpTransport` (`std::net::UdpSocket` non bloquant ; l'erreur `ConnectionReset` de Windows après un envoi vers un port fermé est ignorée).
- `host::Host` et `client::Client` : boucle pilotée par l'appelant (`poll(now_us)`, `send_state`, `send_input`), sans fil d'exécution ni lecture d'horloge (l'heure est passée en argument : tests déterministes, horloge virtuelle). Attribution et refus des rôles (le joueur local de l'hôte peut tenir un rôle), `Hello` répété jusqu'à la réponse (idempotent côté hôte), `State` à fréquence configurable (60 Hz par défaut), commandes redondantes (4 par paquet, livrées **une seule fois** à l'hôte, dans l'ordre), délai de coupure configurable (2 s par défaut) des deux côtés, RTT par ping/pong (moyenne lissée, minimum, gigue), numéros de séquence avec fenêtre de 64 : doublons jetés, paquets en retard comptés, paquets manquants estimés.
- `reconcile` : fonctions pures (`lerp_state`, `slerp`, `extrapolate_state`, `sample_buffer`) et `Interpolator` (tampon trié de 64 instantanés, rendu **100 ms** dans le passé, extrapolation à vitesse constante bornée à 250 ms puis image figée, horloge de rendu synchronisée sur le paquet le plus rapide et corrigée en glissant d'au plus 5 %, donc monotone et sans à-coup).
- `degraded` : enveloppe de `Transport` qui perd, duplique, retarde (fixe + gigue) et réordonne les paquets envoyés, avec une graine fixe et l'horloge virtuelle.

**Mesures** (`cargo test -p fg-net`, 57 tests, moins de 1 s) : 600 `State` reçus dans l'ordre sans perte ni doublon ; avec 18 % de paquets perdus, 5 ms de retard et 0 à 50 ms de gigue (graine fixe), 750 images de rendu à 60 Hz dont 749 interpolées et 1 extrapolée, aucune figée, **saut maximal 0,535 m par image** pour un mouvement de 0,51 m par image (30 m/s), contre **3,0 m** sans tampon, et écart maximal à la trajectoire exacte de 3 mm ; coupure détectée 2 001 ms après le dernier paquet (délai 2 000 ms) ; avec 25 % de perte sur les commandes, 599 pas sur 600 arrivent à l'hôte grâce aux 4 commandes par paquet (≈ 450 sans redondance) ; RTT estimé 41 ms pour un réseau simulé à 2 × 20 ms ; RTT réel de la boucle locale ≈ 0,4–0,8 ms (la mesure inclut un `sleep` de 100 µs par tour de boucle : borne haute, pas la latence du protocole). **Aucun essai sur deux machines ni sur un vrai réseau Wi-Fi/Ethernet** : la perte, la gigue et le retard sont simulés.

**Ce qui reste**
1. **`Sim` à plusieurs aéronefs** (§4, étape 1, prérequis cœur) : `NetControls` et `NetState` sont des types du crate, il faut les convertir depuis `fg_vol::Controls` / `fg_sim::Snapshot` et appliquer les `HostEvent::Input` au bon appareil ; le câble n'est transmis que par son statut et sa tension (pas les 17 nœuds de §3).
2. **`fg-rendu`** (étape 4) : choix du rôle, appel de `Host::poll`/`send_state` et `Client::poll`/`Interpolator::render` dans la boucle de Bevy, affichage des joueurs. Non compilé ni essayé avec Bevy.
3. **Découverte des parties** sur le LAN (diffusion UDP) et pare-feu Windows : non traités, l'adresse de l'hôte se donne à la main.
4. **Plusieurs planeurs et biplace** : un rôle `Glider` est unique ; un indice de planeur et deux jeux de commandes sur un même corps demandent une version 2 du protocole.
5. **Événements fiables** (largage, rupture, panne : §3) : pas de canal fiable ; l'état du câble dans `State` en tient lieu pour l'instant.
6. **Essai sur deux machines** (§4, étape 5), mesure de la latence et de la gigue réelles, réglage du tampon de rendu (100 ms retenu faute de mesure).
7. Déterminisme entre machines (utile seulement pour l'option B) : non vérifié.

## 7. Lien avec le cœur (`crates/fg-lan`)
Ajouté le 30/11/2026 pour brancher `fg-net` sur `fg_sim::Sim` **sans toucher au cœur** : `Sim` ne simule toujours qu'un planeur et un remorqueur, mais `fg_sim::Controls` porte déjà les commandes des deux rôles (`tug_turn`, `tug_throttle`, `tug_pitch` pour le remorqueur). L'étape 1 de §4 (plusieurs aéronefs) n'est donc **pas nécessaire** pour « un joueur remorqueur + un joueur planeur » : l'hôte fusionne les commandes reçues par rôle en **un seul** `Controls`, fait avancer `Sim` et diffuse l'état. Aucune dépendance externe, ni Bevy (le crate se teste sans fenêtre : `cargo test -p fg-lan`).

**Ce qui existe**
- `controls` : `controls_from_role(rôle, &NetControls)` ne garde que la part du rôle (un remorqueur ne commande que `tug_*` ; `release` et tout le reste du planeur ne viennent que du Planeur ; un observateur ne commande rien) ; `merge_controls(planeur, remorqueur)` n'accepte la part planeur que du côté planeur et la part remorqueur que du côté remorqueur (deux garde-fous indépendants). Toute valeur non finie (NaN, ±∞) est ignorée (le champ retombe sur son défaut), toute valeur hors course est bornée. Un rôle sans joueur garde son défaut : remorqueur `tug_throttle = 1`, `tug_pitch = 0`, `tug_turn = 0` (l'IA d'origine) ; planeur : pilote automatique de remorquage de `fg_sim::tow` (par défaut) ou commandes neutres (`GliderFallback`). `has_foreign_commands` repère les paquets qui sortent de leur rôle (compteur `foreign_inputs`).
- `state` : `state_from_snapshot(&Snapshot, tick) -> NetState` (planeur, remorqueur, câble : statut et tension, mou sous 1 N) et `pose_from_state(&NetState) -> Pose` (`BodyPose` : position, vitesse, quaternion renormalisé, commandes d'affichage ; vitesse sol, variomètre = `vel.z`, cap/assiette/inclinaison, hauteur sol d'après le terrain du client). **Précision** : positions en `f64` (aller-retour exact, 0 m, même après encodage et décodage du paquet), vitesses et quaternions en `f32` (mesuré : 1·10⁻⁶ m/s, 1,3·10⁻⁸ rad) ; commandes d'affichage quantifiées sur 16 bits (≤ 1/32 767).
- `host::LanHost<T>` : enveloppe d'un `Sim` et d'un `fg_net::Host`. `step_frame(now_us, &Controls locales)` : `poll`, retient les dernières commandes de chaque rôle (un jeu par pas de client, jamais deux fois le même pas, ni un pas plus ancien), fait avancer `Sim` de `us_to_ticks(écoulé)` pas de 1/240 s (au plus `max_steps_per_frame` : une image très longue ralentit la simulation au lieu de l'emballer), envoie `State` à la cadence de `HostConfig::state_hz`. Le joueur local de l'hôte tient le rôle choisi (`local_role`, Planeur par défaut). Un joueur qui part (`Bye` ou coupure) est oublié aussitôt : son rôle retombe sur son défaut. **L'hôte reste la seule source de vérité** et l'enregistrement du `Controls` fusionné réellement appliqué à chaque pas (`recording()`, 112 octets par pas) se rejoue avec `fg_sim::Recording::replay` ; `replay_fingerprint() == fingerprint()` est vérifié par les tests.
- `viewer::LanViewer<T>` : `Client` + `Interpolator`, aucune simulation locale. `poll` range les `State`, `pose(now_us)` donne la `Pose` interpolée (extrapolée de façon bornée, `last_kind()`), `send_controls` n'émet que les commandes du rôle local (60 Hz au plus, pas de l'hôte estimé strictement croissant), `frame` fait les trois.

**Mesures** (`cargo test -p fg-lan`, 20 tests, moins de 1 s, boucle locale `127.0.0.1`, ports éphémères, horloge virtuelle de 4 ms par tour, scénario `remorque` du cœur ; mesures reproductibles à l'identique d'une exécution à l'autre) :
- (a) hôte Planeur (pilote automatique) + client Remorqueur qui braque à fond à droite 20 s : cap du remorqueur **−172°** (0,15 rad/s × 20 s, virage à droite = cap qui diminue), câble tenu (tension 611 N), planeur en vol. Le client voit −171°, à moins de **0,3 mm** de la position de l'hôte au même pas (planeur et remorqueur, 4 628 poses), image en retard de **102 ms** (tampon de 100 ms).
- (b) un client Remorqueur « brut » qui envoie `release`, manche, aérofreins, palonnier, gaz et volets au maximum pendant 10 s (625 paquets) : tous détectés (`foreign_inputs`), aucun effet, **commandes fusionnées et empreinte identiques bit à bit** à une partie sans client. Inversement, un client Planeur ne touche pas aux commandes du remorqueur de l'hôte.
- (c) déconnexion du client Remorqueur en plein virage, par `Bye` ou par silence (coupure à 2 s) : l'hôte reprend `tug_*` par défaut, le remorqueur vole droit (variation de cap 0°), aucune valeur non finie, câble tenu.
- (d) 20 % de perte, 5 ms de retard et 50 ms de gigue dans les deux sens (402 `State` perdus sur 1 915, 327 paquets du client sur 1 606) : câble tenu, **3,0 m** (remorqueur) et 2,9 m (planeur) d'écart avec le même vol sans réseau après 30 s, 0,16° de cap ; le client voit les mêmes positions à 2,3 mm près, avec 112 ms de retard.
- (e) rejeu exact : l'empreinte du rejeu des `Controls` fusionnés enregistrés est celle de la partie jouée, avec client, avec perte réseau et avec départ du client en cours de partie ; une commande modifiée change l'empreinte.

**Limites**
- **Un seul planeur, un seul remorqueur** : pas de plusieurs aéronefs dans `Sim`, pas de biplace (deux jeux de commandes sur un même corps). Le remorqueur reste celui de `Sim` (cinématique en mode par défaut).
- Un planeur en vol libre (sans remorquage) n'a pas de remorqueur dans `NetState` ; le câble est alors `Absent`.
- Les commandes d'un client sont **tenues** jusqu'au paquet suivant (≈ 60 Hz pour 240 pas) : elles ne sont pas rejouées à leur pas exact côté hôte (l'horloge du client n'est qu'estimée). Le rejeu exact porte sur ce que l'hôte a réellement appliqué.
- `NetState` (protocole v1) ne porte pas la **vitesse air**, la **hauteur sol**, les 17 nœuds du câble ni le facteur de charge : le client dispose de la vitesse sol (= vitesse air sans vent), du variomètre brut et de la hauteur sol calculée avec son propre terrain. Les ajouter demande un champ de plus dans le protocole (version 2).
- L'enregistrement des commandes croît de 27 ko/s (`record: false` pour le couper) ; la vue du câble côté client est un fil entre les crochets.
- Toujours **aucun essai sur deux machines** ni sur un vrai réseau ; perte, retard et gigue sont simulés.

**Ce qui reste**
1. Le **client Bevy** (`fg-rendu`) : options `--heberger` / `--rejoindre`, choix du rôle, appel de `LanHost::step_frame` et `LanViewer::frame` dans la boucle de Bevy, affichage de la `Pose` (planeur, remorqueur, fil du câble), HUD à partir de `BodyPose`. Non compilé ni essayé avec Bevy.
2. ~~Découverte des parties (diffusion UDP)~~ **faite le 01/12** (`fg-net::discovery`, `--parties`, `--rejoindre auto`, essai réel sur la carte réseau de cette machine) ; reste : pare-feu Windows d'une seconde machine, essai à deux machines, réglage du tampon de rendu mesuré sur un vrai réseau.
3. Plusieurs planeurs et biplace (§4, étapes 1 et 6), événements fiables (largage, rupture), vitesse air et nœuds du câble dans le protocole (version 2).

## 8. Branchement dans le client (`--heberger`, `--rejoindre`)

Fait le 30/11/2026 (`crates/fg-rendu/src/lan_play.rs`). L'hôte garde sa simulation locale et fusionne les commandes par rôle
(`fg_lan::merge_controls`) ; le client n'a pas de simulation locale : il envoie les commandes de son rôle et affiche l'état
interpolé de l'hôte (`fg_lan::LanViewer`), sur le modèle du remorqueur du client (vue du poste du pilote, rétroviseur).

* **Essai réel (même machine, hôte et client en mode banc, 45 s)** : 60 états par seconde reçus, RTT ≈ 8,5 ms (deux processus
  Bevy se partagent le portable : la valeur inclut l'attente de la boucle de rendu), aucune coupure.
* **Défaut trouvé par cet essai et corrigé** : le démarrage du client fige la fenêtre une dizaine de secondes ; avec un délai
  d'hôte de 2 s, l'hôte le croyait parti puis lui répondait `UnknownSession`. Maintenant : le client n'ouvre sa liaison qu'après
  60 images rapides, l'hôte attend 8 s, et le client se reconnecte seul.
* **Limites** : jamais essayé sur deux machines ni sur un vrai réseau (pare-feu Windows à autoriser pour l'hôte) ; pas de
  découverte automatique des parties (on tape l'adresse) ; les instruments qui ne voyagent pas (vitesse air, facteur de charge,
  nœuds du câble) ne sont pas ceux de l'hôte côté client ; les nuages du client sont figés ; le tampon de 100 ms n'est pas mesuré.
