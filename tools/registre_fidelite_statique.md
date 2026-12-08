# Registre de fidélité — Flight Glider (NG-10)

> **Avertissement fondamental (NG-10) :** **Flight Glider est un outil pédagogique et de simulation NON HOMOLOGUÉ.** Aucun modèle aérodynamique, procédure de formation, valeur de câble ou performance d'appareil ne prétend remplacer un manuel de vol certifié ni l'instruction en club.

Classification explicite des niveaux de fidélité :
- **`Constructeur`** : issu d'une fiche de navigabilité (TCDS EASA), d'un manuel de vol constructeur ou d'une source officielle citée.
- **`Mesure`** : issu de données géographiques ou climatiques réelles mesurées (IGN RGE ALTI / BD ORTHO / ERA5 / traces IGC).
- **`Estime`** : déduit par calcul d'avant-projet (Helmbold, bilan énergétique, tables FlightGear XML non recalées sur vol réel) ou repli documenté.
- **`Inconnu`** : paramètre non mesuré ou absent de nos sources.

---

<!--APPAREILS-->

---


## 2. Remorqueurs (`fg-vol::tug`)

| Identifiant | Maillage 3D | Puissance & masses | Montée en remorquage | Modèle de vol remorqueur |
|---|---|---|---|---|
| **Aerospool WT-9 Dynamic** (`wt9`) | Aucun maillage dans l'arbre (`wt9_dynamic.ac`, licence non vérifiée, n'y figure plus) : repli procédural **`[PROTOTYPE 3D]`** | **`Estime`** (`100 ch`, `305/600 kg`) | **`Estime`** (bilan puissance) | Cinématique IA + bilan énergie (**pas encore 6 DDL** -> `NG-14`) |
| **DR400/180R** (`dr400_180r`) | `assets/models/remorqueur/dr400_180r.glb` (Blender paramétrique, CC0-1.0) ; identité et capacités dans le manifeste (section 1) | Manifeste : **`Constructeur`** partiel (TCDS EASA.A.367) | **`Estime`** (recalé si taux publié) | Cinématique IA + bilan énergie (**pas encore 6 DDL** -> `NG-14`) |
| **Rallye Commodore 180 / 150**, **Pawnee**, **Super Cub**, **Wilga**, **Husky**, **Do 27** | Repli procédural **`[PROTOTYPE 3D]`** | Sources mixtes **`Fait`** (Wikipedia/Jane's) et **`Estimation`** | **`Estime`** (recalé si taux publié) | Cinématique IA + bilan énergie (**pas encore 6 DDL** -> `NG-14`) |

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
