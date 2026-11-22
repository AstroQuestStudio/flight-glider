# ADR 0006 — Jeu en réseau local (LAN) : un remorqueur et un planeur

**Statut : PROPOSÉ (22/11/2026)** — demande de Mathis : deux joueurs dans la même simulation, l'un dans le remorqueur, l'autre dans le planeur ; plus tard plusieurs planeurs, puis deux sièges dans un biplace. Rien n'est implémenté.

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