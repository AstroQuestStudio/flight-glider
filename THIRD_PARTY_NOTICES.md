# THIRD-PARTY NOTICES — Flight Glider

Ce fichier rassemble automatiquement les attributions et licences des ressources tierces intégrées dans `assets/` (généré par `tools/audit_assets.py` depuis `assets/manifest.json`).

## Résumé des statuts (NG-02)
- Total des assets suivis dans Git : **227**
- Approuvés : **227**
- En quarantaine (à clarifier ou remplacer avant distribution publique `NG-38`) : **0**

---

## Licences tierces approuvées

### 1. Schleicher ASK 21 (modèles `.ac` extérieur, cockpit et instruments Winter) — GNU GPL v2 ou ultérieure (`GPL-2.0-or-later`)
- Source : https://github.com/viktorradnai/flightgear-ask21 (commit `fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6`)
- Auteurs : Heiko Schulz, Detlef Faber, Thomas Polzer, Viktor Radnai, Benedikt Wolf, Gilberto Agostinho & FlightGear ASK21 contributors
- Licence : `GPL-2.0-or-later` (confirmée dans `AUTHORS.md` et en-têtes Nasal amont ; compatible `GPL-3.0-or-later`).

#### Planeurs et cockpits `.glb` (`assets/models/planeurs/`) — GNU GPL v2 ou ultérieure
- Sources : https://github.com/MrChillStorm/ask21 (commit `875ee91491b99e4b4ed5a814199a67c99d1f52fb`) et https://github.com/viktorradnai/flightgear-ask21.
- Auteurs : Heiko Schulz, Detlef Faber, Thomas Polzer, Viktor Radnai, Bea & Benedikt Wolf, Gilberto Agostinho, Patrice Poly, Herbert Wagner, Anders Gidenstam, MrChillStorm.
- Repris et modifiés : pilote assis (les cinq planeurs), intérieur, planches et textures du poste de l'ASK 21.
- Source préférée pour modification : `tools/blender/aeronefs/` (fichiers amont dans `sources_gpl/`, texte de la licence dans `sources_gpl/COPYING`) et `tools/blender/pieces/`.
- Profils d'aile : base UIUC (Michael Selig) via le paquet `aerosandbox` (MIT).

### 2. Textures PBR `ambientCG` — Creative Commons CC0 1.0 Universal (`CC0-1.0`)
- Source : https://ambientcg.com (`PaintedPlaster017`, `RoofingTiles013A`, `Grass004`, `Ground037`, `Asphalt031` + catalogue optionnel `manifeste-ambientcg.json`).

### 3. Polices `Barlow` — SIL Open Font License 1.1 (`OFL-1.1`)
- Source : https://github.com/google/fonts/tree/main/ofl/barlow
- Copyright 2017 The Barlow Project Authors (`assets/fonts/OFL-Barlow.txt`).

### 4. Données géographiques et aéronautiques
- **Registre parcellaire graphique (IGN et ASP)** : Licence Ouverte Etalab 2.0, téléchargé à l'exécution (couche `RPG.LATEST:parcelles_graphiques`), aucune donnée redistribuée dans le dépôt.
- **Parcellaire Express (cadastre, IGN)** : Licence Ouverte Etalab 2.0, « Source : IGN », téléchargé à l'exécution (couche `CADASTRALPARCELS.PARCELLAIRE_EXPRESS:parcelle`), aucune donnée redistribuée dans le dépôt.
- **IGN (Géoplateforme / Admin Express 2018)** : Licence Ouverte Etalab 2.0 (`Etalab-2.0`), incluant `gregoiredavid/france-geojson` (`5d34ee6d`).
- **OurAirports** (`aerodromes.csv`, `aerodromes_monde.csv`, `pistes_fr.csv`, `pistes_monde.csv`) : Domaine public (`CC0-1.0` / PD).
- **OpenStreetMap** (`assets/aerodromes/`) : © les contributeurs d'OpenStreetMap, Open Database License (`ODbL-1.0`), https://www.openstreetmap.org/copyright. Les fiches d'aérodrome sont elles-mêmes publiées sous ODbL.

Données téléchargées pendant le jeu, hors de France (non redistribuées avec lui, gardées en cache local) :

- **Terrain Tiles** (AWS Open Data) : relief. Attributions : https://github.com/tilezen/joerd/blob/master/docs/attribution.md
- **Sentinel-2 cloudless 2016** : « Sentinel-2 cloudless - https://s2maps.eu by EOX IT Services GmbH (Contains modified Copernicus Sentinel data 2016) », `CC-BY-4.0`. Les millésimes suivants sont sous licence non commerciale : ne pas les substituer.

### 5. Textures PBR France — Creative Commons Attribution 4.0 (`CC-BY-4.0`)
- Attribution : AstroQuestStudio. Sources et modifications : [assets/textures/pbr-fr/index.json](assets/textures/pbr-fr/index.json).
- Licence : https://creativecommons.org/licenses/by/4.0/.

---

## Ressources en quarantaine (bloquantes avant publication `NG-38`)

| Fichier | Raison / SPDX actuel | Note |
|---|---|---|
