# ADR 0006 — Jeu en réseau local (LAN) : un remorqueur et un planeur

**Statut : PROPOSÉ (22/11/2026)** — demande de Mathis : deux joueurs dans la même simulation, l'un dans le remorqueur, l'autre dans le planeur ; plus tard plusieurs planeurs, puis deux sièges dans un biplace. Seule la **couche réseau** est codée (crate `fg-net`, voir §6) ; elle n'est branchée ni sur `Sim` ni sur le client.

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