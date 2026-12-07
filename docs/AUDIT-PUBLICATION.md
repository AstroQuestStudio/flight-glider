# Audit de gouvernance et de pré-publication (NG-01)

Date : 07/12/2026 · Périmètre : dépôt `AstroQuestStudio/flight-glider` (branche `main`, post-PR #231).

---

## 1. Vérification des droits des contributeurs et historique Git

- **Historique complet contrôlé** : 320 commits d'origine sur `main` (du 18/11/2026 au 07/12/2026) + fusion PR #230/#231.
- **Adresse e-mail unique d'auteur** : `astroqueststudio@gmail.com` (`AstroQuestStudio` · 304+ commits ; `trufacadav` · 16 commits).
- **Contributions externes / associatives** : **0 commit** issu d'un compte IPSA Flight ou d'un contributeur humain tiers.
- **Décision de gouvernance actée (`NEXT-GENERATION.md` / `TODO.md` NG-01)** : **AstroQuestStudio** pilote le projet et dirige ses orientations techniques et open source ; **IPSA Flight** est un utilisateur associatif potentiel au même titre que tout autre club, école ou pilote, sans exclusivité ni transfert tacite.
- **Mention historique dans `BIBLE.md` / `LICENSE`** : les formulations provisoires de novembre 2026 qui attribuaient le dépôt privé à IPSA Flight doivent être corrigées conformément au droit d'auteur réel constaté dans l'historique, sans effacer le contexte historique ni modifier automatiquement la visibilité du dépôt sans accord explicite de Mathis.

---

## 2. Audit secrets, jetons, données personnelles et points d'accès réseau

- **Secrets / clés API / jetons** (`crates/`, `tools/`, `docs/`, `config/`, historique complet `git log`) : **aucun secret détecté** (`ghp_`, `gho_`, `github_pat_`, `sk-`, `AIza`, `AKIA`, `PRIVATE KEY`, `Bearer` : 0 occurrence).
- **Points d'accès externes utilisés par le code** :
  - `crates/fg-rendu/src/ign_stream.rs` et `tools/telecharger-*.ps1` : `data.geopf.fr` (IGN Géoplateforme, accès public sans jeton, Licence Ouverte Etalab 2.0).
  - `crates/fg-rendu/src/live_weather.rs` : `api.open-meteo.com` (sans jeton). **Point de vigilance (`tools/telecharger-climat.ps1`)** : l'API gratuite Open-Meteo est réservée aux usages non commerciaux ; avant distribution large ou usage mixte, privilégier les jeux Copernicus ERA5 (CC-BY-4.0) avec attribution ou une source commerciale/libre sans clause NC.
- **Chemins locaux de postes de travail présents dans des fichiers documentaires** *(aucune donnée sensible, aucun secret)* :
  - `docs/recherche/01`, `02`, `03`, `05`, `06` et `.claude/ateliers.json`, `docs/prompts/PROMPT-5-ANALYSE-ULTIME.md` : contiennent `<utilisateur>/...`.
  - `docs/recherche/19-bevy-prs-4.md`, `25-axes-joystick-palonnier-bevy.md`, `tools/telecharger-sols.ps1` : contiennent des exemples `<utilisateur>\...`.
  - `crates/` : **0 chemin utilisateur codé en dur**.
  - **Action recommandée avant ouverture publique** : anonymiser les préfixes `<utilisateur>` et `<utilisateur>` dans `docs/` et `tools/telecharger-sols.ps1`.

---

## 3. Audit des licences : code, dépendances et assets

| Élément | État actuel | Compatibilité `GPL-3.0-or-later` | Bloquants / Actions avant publication publique |
|---|---|---|---|
| **Code Rust (`crates/fg-*`)** | `Cargo.toml` : `GPL-3.0-or-later` | Code 100 % auteur `AstroQuestStudio` publié sous `GPL-3.0-or-later` | Validé |
| **Dépendances Rust (`Cargo.lock`)** | `bevy =0.20.1` (`MIT OR Apache-2.0`), `glam`, `rodio`, `image`, `gltf` | Compatibles GPLv3 | Générer le relevé complet (`cargo metadata` / `cargo-about`) avant la v1 publique (`NG-38`) |
| **Polices (`assets/fonts/Barlow*`)** | `SIL OFL 1.1` (`OFL-Barlow.txt`) | Compatible | Conserver `OFL-Barlow.txt` et mentionner dans `THIRD_PARTY_NOTICES.md` |
| **Textures `ambientCG` (`assets/textures/{facades,sol}/`)** | `CC0 1.0 Universal` | Compatible | Conservation attribution optionnelle / notice recommandée |
| **Modèles `.ac` FlightGear (`assets/models/{planeurs,remorqueur,cockpit}/`)** | `GNU GPL v2+` annoncé (`REGISTRE.md`) | `GPL-2.0-or-later` est compatible avec `GPL-3.0-or-later` (**attention : GPLv2-only ne le serait pas**) | **NG-02 requis** : vérifier `COPYING` et en-têtes par fichier amont, figer les SHA-256 et commits |
| **Données aérodromes (`assets/carte/aerodromes.csv`, `pistes_fr.csv`)** | OurAirports (Domaine public) | Compatible | Ajouter `pistes_fr.csv` et les SHA-256 dans `assets/REGISTRE.md` (**NG-02**) |
| **Contour France (`assets/carte/france_contour.txt`)** | `gregoiredavid/france-geojson` (IGN Admin Express 2018, Etalab 2.0) | Etalab 2.0 compatible | Vérifié et approuvé dans `assets/manifest.json` |
| **Textures & captures (`assets/textures/gen/*`, `assets/menu/*`)** | Synthèse procédurale CC0 (`tools/gen_cc0_textures.py`) + captures moteur (`--capture`) | `CC0-1.0` / Etalab 2.0 / GPL-2.0+ | **Quarantaine levée (0 quarantaine)** : 99 assets approuvés (`assets/manifest.json`) ; `.ac` non vérifiés (`dg101g.ac`, `asw20.ac`, `wt9_dynamic.ac`) retirés |

---

## 4. Liste de contrôle bloquante avant passage public (`NG-38`)

1. [x] Auditer l'historique Git complet (vérifier absence d'apports tiers non couverts).
2. [x] Auditer l'absence de secrets, jetons API et données personnelles dans les sources et l'historique.
3. [x] Clarifier la gouvernance (`AstroQuestStudio` pilote ; `IPSA Flight` utilisateur sans exclusivité) dans `README.md`, `CONTRIBUTING.md` et `GOVERNANCE.md`.
4. [x] Lever toutes les quarantaines `NG-02` (99 assets approuvés, **0 quarantaine**, `assets/textures/gen/*` régénérés en CC0 par `tools/gen_cc0_textures.py`, captures menu propres, `.ac` sans `COPYING` retirés).
5. [x] Nettoyer les chemins locaux `C:/Users/...` dans `docs/` et `tools/telecharger-sols.ps1`.
6. [ ] Arbitrer l'usage Open-Meteo gratuit (clause non commerciale) / passer les téléchargements climat sur ERA5 Copernicus pur si distribution commerciale ou libre large.
7. [x] Autorisation explicite de Mathis : `LICENSE` et `Cargo.toml` passés en `GPL-3.0-or-later`, templates/CI `.github/` prêts (`NG-34`) et visibilité publique activable.
