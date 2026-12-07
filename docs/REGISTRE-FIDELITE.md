# Registre de fidélité — Flight Glider (NG-10)

> **Avertissement fondamental (NG-10) :** **Flight Glider est un outil pédagogique et de simulation NON HOMOLOGUÉ.** Aucun modèle aérodynamique, procédure de formation, valeur de câble ou performance d'appareil ne prétend remplacer un manuel de vol certifié ni l'instruction en club.

Classification explicite des niveaux de fidélité :
- **`Constructeur`** : issu d'une fiche de navigabilité (TCDS EASA), d'un manuel de vol constructeur ou d'une source officielle citée.
- **`Mesure`** : issu de données géographiques ou climatiques réelles mesurées (IGN RGE ALTI / BD ORTHO / ERA5 / traces IGC).
- **`Estime`** : déduit par calcul d'avant-projet (Helmbold, bilan énergétique, tables FlightGear XML non recalées sur vol réel) ou repli documenté.
- **`Inconnu`** : paramètre non mesuré ou absent de nos sources.

---

## 1. Planeurs et modèles de vol

| Appareil | Modèle 3D | Statut en formation validée | Géométrie & masses | Polaire & vol normal | Vrille, débattements & efforts manche |
|---|---|---|---|---|---|
| **ASK 21** (`ask21`) | `ask21.ac` + `interior.ac` (FlightGear GPL-2.0-or-later) | Autorisé comme référence ouverte (`NG-05`) | **`Estime` / `Constructeur` partiel** (`17,0 m`, `17,95 m²`, `360 kg` vide, `MTOM 600 kg`, `Vne 280 km/h`) | **`Estime`** (finesse `~34`, chute mini `~0,65 m/s` — en cours de calage `NG-05`) | **`Inconnu` / `Estime`** |
| **DG-101G** (`dg101g`) | `dg101g.ac` (FGMEMBERS, **quarantaine NG-02**) | **Interdit** (`[PROTOTYPE]`) | **`Estime`** (`15,0 m`) | **`Inconnu`** (utilise actuellement `Airframe` ASH 31 provisoire) | **`Inconnu`** |
| **ASW 20** (`asw20`) | `asw20.ac` (FGMEMBERS, **quarantaine NG-02**) | **Interdit** (`[PROTOTYPE]`) | **`Estime`** (`15,0 m`) | **`Inconnu`** (utilise actuellement `Airframe` ASH 31 provisoire) | **`Inconnu`** |
| **ASH 31 Mi** (`ash31`) | Repli procédural 21 m | **Interdit** (`[PROTOTYPE]`) | **`Constructeur` partiel** (`21,0 m`, `13,16 m²`, `MTOM 700 kg`, TCDS via `docs/recherche/04`) | **`Estime`** (polaire calée sur finesse `56`, chute `0,47 m/s`) | **`Inconnu`** (vrille `≈ 122 m/tour`, inerties estimées) |

---

## 2. Remorqueurs (`fg-vol::tug`)

| Identifiant | Maillage 3D | Puissance & masses | Montée en remorquage | Modèle de vol remorqueur |
|---|---|---|---|---|
| **Aerospool WT-9 Dynamic** (`wt9`) | `wt9_dynamic.ac` (réel, quarantaine NG-02) | **`Estime`** (`100 ch`, `305/600 kg`) | **`Estime`** (bilan puissance) | Cinématique IA + bilan énergie (**pas encore 6 DDL** -> `NG-14`) |
| **Rallye Commodore 180 / 150**, **DR400/180R**, **Pawnee**, **Super Cub**, **Wilga**, **Husky**, **Do 27** | Repli procédural **`[PROTOTYPE 3D]`** | Sources mixtes **`Fait`** (Wikipedia/Jane's) et **`Estimation`** | **`Estime`** (recalé si taux publié) | Cinématique IA + bilan énergie (**pas encore 6 DDL** -> `NG-14`) |

---

## 3. Systèmes, câbles, atmosphère et formation

| Sous-système | Fichier | Fidélité actuelle | Réserves explicites |
|---|---|---|---|
| **Câble de remorquage** | `fg-vol/src/cable.rs` | **`Estime`** (60 m, EA 100 kN, maillon faible 6 kN) | Aucun relevé de tension réel de club (`Q4/Q5`) |
| **Aérodromes & pistes** | `assets/carte/{aerodromes,pistes_fr}.csv` | **`Estime`** (`OurAirports`, 57 terrains, 47 pistes) | Liste non vérifiée SIA / FFVP |
| **Relief, photos & bâti** | `ign_stream.rs`, `fg-zone` | **`Mesure`** (`IGN RGE ALTI 5m`, `BD ORTHO`, `BD TOPO`) | Toits et géométries de façades simplifiés |
| **Climat & ascendances** | `fg-atmo` | **`Mesure`** (`ERA5` 30 ans) + **`Estime`** (`Allen 2006`) | Sans CFD temps réel ni onde vérifiée sur trace IGC |
| **Seuils de formation remorqueur** | `fg-sim/src/training.rs` | **`Inconnu` / `Estime`** | Seuils d'essai explicitement non homologués ni relus par instructeurs |
| **Cadrans cockpit** | `cockpit_dials.rs` | **`Estime`** (Winter ASI/vario/altimètre/bille/compas) | Graduations et étalonnages détaillés à valider (`NG-13`) |
