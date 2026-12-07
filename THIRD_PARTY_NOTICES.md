# THIRD-PARTY NOTICES — Flight Glider

Ce fichier rassemble automatiquement les attributions et licences des ressources tierces intégrées dans `assets/` (généré par `tools/audit_assets.py` depuis `assets/manifest.json`).

## Résumé des statuts (NG-02)
- Total des assets suivis dans Git : **101**
- Approuvés : **81**
- En quarantaine (à clarifier ou remplacer avant distribution publique `NG-38`) : **20**

---

## Licences tierces approuvées

### 1. Schleicher ASK 21 (modèles `.ac` extérieur, cockpit et instruments Winter) — GNU GPL v2 ou ultérieure (`GPL-2.0-or-later`)
- Source : https://github.com/viktorradnai/flightgear-ask21 (commit `fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6`)
- Auteurs : Heiko Schulz, Detlef Faber, Thomas Polzer, Viktor Radnai, Benedikt Wolf, Gilberto Agostinho & FlightGear ASK21 contributors
- Licence : `GPL-2.0-or-later` (confirmée dans `AUTHORS.md` et en-têtes Nasal amont ; compatible `GPL-3.0-or-later`).

### 2. Textures PBR `ambientCG` — Creative Commons CC0 1.0 Universal (`CC0-1.0`)
- Source : https://ambientcg.com (`PaintedPlaster017`, `RoofingTiles013A`, `Grass004`, `Ground037`, `Asphalt031` + catalogue optionnel `manifeste-ambientcg.json`).

### 3. Polices `Barlow` — SIL Open Font License 1.1 (`OFL-1.1`)
- Source : https://github.com/google/fonts/tree/main/ofl/barlow
- Copyright 2017 The Barlow Project Authors (`assets/fonts/OFL-Barlow.txt`).

### 4. Données géographiques et aéronautiques
- **IGN (Géoplateforme / Admin Express 2018)** : Licence Ouverte Etalab 2.0 (`Etalab-2.0`), incluant `gregoiredavid/france-geojson` (`5d34ee6d`).
- **OurAirports** (`aerodromes.csv`, `pistes_fr.csv`) : Domaine public (`CC0-1.0` / PD).

---

## Ressources en quarantaine (bloquantes avant publication `NG-38`)

| Fichier | Raison / SPDX actuel | Note |
|---|---|---|
| `assets/menu/logo.png` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : visuel généré par IA sans preuve de redistribution publique archivée. À remplacer avant publication publique. |
| `assets/menu/scene6.jpg` | `LicenseRef-Capture-With-QuarantineTextures` | QUARANTAINE NG-02 : capture incluant des textures de assets/textures/gen/ (à recapturer après remplacement) |
| `assets/menu/scene7.jpg` | `LicenseRef-Capture-With-QuarantineTextures` | QUARANTAINE NG-02 : capture incluant des textures de assets/textures/gen/ (à recapturer après remplacement) |
| `assets/menu/scene8.jpg` | `LicenseRef-Capture-With-QuarantineTextures` | QUARANTAINE NG-02 : capture incluant des textures de assets/textures/gen/ (à recapturer après remplacement) |
| `assets/menu/scene9.jpg` | `LicenseRef-Capture-With-QuarantineTextures` | QUARANTAINE NG-02 : capture incluant des textures de assets/textures/gen/ (à recapturer après remplacement) |
| `assets/menu/scene_alpes.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : visuel généré par IA sans preuve de redistribution publique archivée. À remplacer avant publication publique. |
| `assets/menu/scene_corbas_pro.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : visuel généré par IA sans preuve de redistribution publique archivée. À remplacer avant publication publique. |
| `assets/models/planeurs/asw20.ac` | `LicenseRef-GNU-GPL-Version-Unspecified` | QUARANTAINE NG-02 : README.asw20.html cite GNU GPL sans préciser v2-only vs v2-or-later, pas de COPYING racine. À confirmer ou remplacer avant distribution publique. |
| `assets/models/planeurs/dg101g.ac` | `LicenseRef-FlightGear-Unverified-NoCOPYING` | QUARANTAINE NG-02 : aucun fichier COPYING/LICENSE ni en-tête de licence explicite dans FGMEMBERS/DG-101G ou FGAddon/DG-101G. À confirmer ou remplacer avant distribution publique. |
| `assets/models/remorqueur/wt9_dynamic.ac` | `LicenseRef-FlightGear-Unverified-NoCOPYING` | QUARANTAINE NG-02 : aucun fichier COPYING/LICENSE ni en-tête de licence explicite dans FGMEMBERS/DG-101G ou FGAddon/DG-101G. À confirmer ou remplacer avant distribution publique. |
| `assets/textures/gen/champ_ble_sillons.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : absence de preuve de droits de redistribution open-source / prompt archivé. À remplacer par textures ambientCG CC0 / Blender avant publication publique (NG-33 / NG-38). |
| `assets/textures/gen/cirrus_clouds.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : absence de preuve de droits de redistribution open-source / prompt archivé. À remplacer par textures ambientCG CC0 / Blender avant publication publique (NG-33 / NG-38). |
| `assets/textures/gen/cockpit_carbone_tableau.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : absence de preuve de droits de redistribution open-source / prompt archivé. À remplacer par textures ambientCG CC0 / Blender avant publication publique (NG-33 / NG-38). |
| `assets/textures/gen/foret_coniferes_canopee.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : absence de preuve de droits de redistribution open-source / prompt archivé. À remplacer par textures ambientCG CC0 / Blender avant publication publique (NG-33 / NG-38). |
| `assets/textures/gen/foret_feuillus_canopee.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : absence de preuve de droits de redistribution open-source / prompt archivé. À remplacer par textures ambientCG CC0 / Blender avant publication publique (NG-33 / NG-38). |
| `assets/textures/gen/manche_a_air.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : absence de preuve de droits de redistribution open-source / prompt archivé. À remplacer par textures ambientCG CC0 / Blender avant publication publique (NG-33 / NG-38). |
| `assets/textures/gen/neige_glacier_alpes.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : absence de preuve de droits de redistribution open-source / prompt archivé. À remplacer par textures ambientCG CC0 / Blender avant publication publique (NG-33 / NG-38). |
| `assets/textures/gen/piste_asphalte_marquage.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : absence de preuve de droits de redistribution open-source / prompt archivé. À remplacer par textures ambientCG CC0 / Blender avant publication publique (NG-33 / NG-38). |
| `assets/textures/gen/roche_falaise_alpes.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : absence de preuve de droits de redistribution open-source / prompt archivé. À remplacer par textures ambientCG CC0 / Blender avant publication publique (NG-33 / NG-38). |
| `assets/textures/gen/toit_canal_fr.jpg` | `LicenseRef-AI-Generated-Unverified` | QUARANTAINE NG-02 : absence de preuve de droits de redistribution open-source / prompt archivé. À remplacer par textures ambientCG CC0 / Blender avant publication publique (NG-33 / NG-38). |
