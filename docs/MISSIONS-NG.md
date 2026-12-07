# Plan d'exécution Next Generation — 8 Missions parallèles (NG-01 à NG-38 & R00 à R23)

Ce document structure les **38 chantiers NG** et **24 pistes R&D** de `TODO.md` en **8 missions parallèles** (`A` à `H`, cf. [NEXT-GENERATION-AGENTS.md](NEXT-GENERATION-AGENTS.md)), avec contrats d'interfaces inter-crates, ordre d'exécution et vérifications techniques initiales sur `main` (`65fbe9a`).

> **Gouvernance :** AstroQuestStudio pilote Flight Glider ; IPSA Flight est un utilisateur potentiel parmi d'autres. Outil non homologué tant que la validation documentaire et instructeur n'est pas complète.

---

## 1. Vérification des constats techniques sur l'état de base (`65fbe9a`)

| Constat de `NEXT-GENERATION.md` | Vérifié dans le code | Détail factuel observé |
|---|---|---|
| Faux appareils / substitutions (`ac3d.rs`, `menu_data.rs`, `tow_view.rs`) | Oui | `Dg500 -> dg101g.ac`, `Discus2c/Ash31Mi -> asw20.ac`, `wt9_dynamic.ac` utilisé pour tout `TugKind` (`Commodore180`, etc.), polaires uniques ASH 31 Mi |
| Fil de laine basé sur vitesse sol (`cockpit_view.rs:804`) | Oui | `s.quat.conjugate() * s.vel` sans soustraction du vent ; `Snapshot` n'expose que `air_w: f64` au lieu de `wind: DVec3` complet |
| Câble sans sol, allocation sous-pas, `on_a` nul après largage (`cable.rs`) | Oui | `step` ne reçoit aucun `Ground`, alloue `vec![DVec3::ZERO; n + 1]` à chaque sous-pas, et `if self.is_attached()` annule `acc.on_a` après largage/rupture |
| Remorquage sol sans cycle d'attelage (`tow.rs`) | Oui | `Tow::start_on_ground` démarre câble déjà accroché et tendu (17 nœuds) ; pas de machine à états `parking -> attelage -> mou -> prêt -> séparation -> retour` |
| Personnel au sol procédural (`crew_view.rs`) | Oui | Capsules/sphères avec décalage latéral fixe `10.0 m`, aucune prise sur saumon/crochet |
| Inventaire assets & licences (`assets/REGISTRE.md`, `LICENSE`) | Oui | 257 fichiers sous `assets/` : 24 fichiers trackés manquants au registre (`pistes_fr.csv`, 10 `textures/gen/*.jpg`, 3 visuels IA menu, `scene6..15.jpg`), 13 `.ac` sans SHA-256 ni commit amont, `LICENSE` encore IPSA Flight alors que 320/320 commits sont de `astroqueststudio@gmail.com` |
| Outils disponibles localement | Oui | `Blender 5.3`, `Python 3.12`, `Cargo 1.100.1`, `gh` présents ; tests de référence verts (`fg-rendu` 176/176 passés) |

---

## 2. Organisation des 38 chantiers et 24 R&D en 8 missions

| Mission | Périmètre `NG` | R&D liées | Crates / dossiers principaux | Dépendances & interfaces |
|---|---|---|---|---|
| **A — SDK Aéronefs & Assets** | **NG-02**, **NG-03**, **NG-04**, **NG-05**, NG-11, NG-22, NG-33 | R00, R01, R02, R10, R18 | `assets/`, `tools/blender/`, `fg-vol`, `fg-rendu/src/ac3d.rs` | Schéma `aircraft.toml`, hiérarchie `.ac`/glTF préservée, manifeste `assets/manifest.json` |
| **B — Cockpit & Instruments** | **NG-07**, NG-12, NG-13 | R16 | `fg-sim/src/lib.rs`, `fg-avionique`, `fg-rendu/src/cockpit_view.rs`, `cockpit_dials.rs` | Lit `Snapshot::wind` / `Snapshot::beta` / commandes unifiées ; expose événements cliquables |
| **C — Câble & Opérations sol** | **NG-06**, **NG-08**, NG-15, NG-16 | R11, R12 | `fg-vol/src/cable.rs`, `fg-sim/src/tow.rs`, `fg-rendu/src/crew_view.rs` | Contrat `Cable::step(dt, a, b, wind, ground)` ; `TowPhase` déterministe sérialisable |
| **D — Remorqueur 6 DDL, Trafic & Radio** | NG-14, NG-17, NG-18, NG-23 | R13, R14, R15 | `fg-vol/src/tug.rs`, `fg-sim/src/tow.rs`, `fg-atmo`, `fg-rendu/src/tow_view.rs` | Consomme forces `on_a` du câble, expose sillage et profils par type |
| **E — Perf, Orthos, Streaming & LOD** | **NG-09**, NG-24, NG-25, NG-26, NG-27, NG-28 | R03–R09, R20, R21 | `fg-rendu/src/{terrain,ortho,trees_view,bati_view,prof,scene}.rs` | Rapport `--bench --profil` (`p50/p95/p99`, 1% low, RAM, CPU/GPU) avant toute opti |
| **F — Modes Salon/Expert, Académie & UI** | NG-19, NG-20, NG-21, NG-32, NG-35, NG-36 | R19 | `fg-sim/src/{difficulty,training,replay}.rs`, `fg-rendu/src/{menu,hud,bilan}.rs`, `fg-lan`, `fg-es` | Bloque prototypes en mode validé (`NG-03`), aides hors du cœur |
| **G — France fidèle, Aérodromes & Visuel** | NG-29, NG-30, NG-31 | R17 | `fg-zone`, `fg-rendu/src/{ign_stream,airfield_view,sky,eau_view}.rs` | Packs IGN versionnés Corbas/Saint-Auban en tranche pilote |
| **H — Gouvernance, Fidélité & Publication** | **NG-01**, **NG-10**, NG-34, NG-37, NG-38 | R22, R23 | `LICENSE`, `Cargo.toml`, `docs/`, `assets/REGISTRE.md`, `THIRD_PARTY_NOTICES.md` | Audite les preuves et bloque la publication sans `NG-01` + `NG-02` + `NG-10` |

---

## 3. Contrats d'interface inter-missions (P0)

1. **`fg-vol::cable` (C -> D -> F)** :
   - `Cable::step` prend désormais `ground: &dyn Ground`, utilise un tampon préalloué dans `Cable`, accumule `acc.on_a` même après largage/rupture tant que le câble pend côté remorqueur, et applique frottements + réaction normale au sol.
2. **`fg-sim::Snapshot` (B <-> F)** :
   - Expose `wind: DVec3` (vecteur vent local au centre de gravité, repère du cœur) et conserve `air_w == wind.z`, permettant à la physique du fil de laine (`fg-avionique` / `cockpit_view`) d'utiliser l'écoulement relatif `v_glider - wind` augmenté du terme de rotation `omega × r_fil`.
3. **`fg-sim::tow::TowPhase` (C <-> B/F)** :
   - Machine à états explicite et sérialisable dans `TowSnapshot` et `Replay` ; transitions validées par tests déterministes.
4. **Aircraft SDK (`assets/aircraft/<id>/aircraft.toml` + `ModelFidelity`, A <-> F/H)** :
   - Chaque planeur et remorqueur déclare son statut (`Reference` / `RealMesh` vs `Prototype`) et sa source de données (`Constructeur` / `Mesure` / `Estime` / `Inconnu`). En mode formation/compétition validé, tout appareil `Prototype` est refusé.
5. **Banc de référence (`--bench`, E)** :
   - Exporte `p50`, `p95`, `p99`, `max`, `1% low FPS`, RAM résidente/pic, breakdown CPU/GPU dans `docs/mesures/` au format JSON + Markdown.

---

## 4. Ordre de réalisation P0 (une branche/PR par lot)

1. **`NG-01`** (`docs/ng-01-audit-gouvernance`) — Mission H : audit publication, historique Git, secrets, divergence `IPSA Flight` / `AstroQuestStudio`, préparation `GPL-3.0-or-later`.
2. **`NG-02`** (`assets/ng-02-inventaire-licences`) — Mission A : vérification commits/licences amont, SHA-256 complets, `assets/manifest.json`, `THIRD_PARTY_NOTICES.md`, statut quarantaine.
3. **`NG-03`** (`feat/ng-03-supprimer-faux-appareils`) — Mission A : suppression des substitutions silencieuses (`DG500`, `Discus2c`, `ASH31`, `WT9`), séparation modèles réels vs `[PROTOTYPE]` bloqués en formation validée.
4. **`NG-04` + `NG-10`** (`feat/ng-04-ng-10-aircraft-sdk-fidelite`) — Missions A & H : schéma SDK `aircraft.toml`, validateur automatique, préservation hiérarchie `.ac` (groupes/pivots), scripts Blender export/vérif, `docs/REGISTRE-FIDELITE.md`.
5. **`NG-05`** (`feat/ng-05-ask21-reference`) — Mission A : pack complet ASK 21 (`aircraft.toml`, polaire/géométrie `Airframe::ask21`, sources FlightGear/manuels et inconnues visibles, gouvernes animées).
6. **`NG-06`** (`phys/ng-06-cable-sol`) — Mission C : contact sol + pente + frottement + zéro allocation sous-pas + `on_a` post-largage.
7. **`NG-07`** (`phys/ng-07-fil-de-laine`) — Mission B : flux relatif local (`vel - wind + omega × r`), contact verrière, tests vent traversier et dérapage.
8. **`NG-08`** (`feat/ng-08-cycle-attelage`) — Mission C : machine à états complète du remorquage + rejeu déterministe.
9. **`NG-09`** (`perf/ng-09-banc-reference`) — Mission E : banc reproductible `--release` p50/p95/p99/1% low/RAM/GPU sur scènes fixes et premières mesures chiffrées.
