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
  - `docs/recherche/01`, `02`, `03`, `05`, `06` et `.claude/ateliers.json`, `docs/prompts/PROMPT-5-ANALYSE-ULTIME.md` : contiennent `C:/Users/trufa/...`.
  - `docs/recherche/19-bevy-prs-4.md`, `25-axes-joystick-palonnier-bevy.md`, `tools/telecharger-sols.ps1` : contiennent des exemples `C:\Users\mathi\...`.
  - `crates/` : **0 chemin utilisateur codé en dur**.
  - **Action recommandée avant ouverture publique** : anonymiser les préfixes `C:/Users/trufa` et `C:\Users\mathi` dans `docs/` et `tools/telecharger-sols.ps1`.

---

## 3. Audit des licences : code, dépendances et assets

| Élément | État actuel | Compatibilité `GPL-3.0-or-later` | Bloquants / Actions avant publication publique |
|---|---|---|---|
| **Code Rust (`crates/fg-*`)** | `Cargo.toml` : `LicenseRef-Proprietary` | Code 100 % auteur `AstroQuestStudio` ; bascule `GPL-3.0-or-later` possible à tout moment par décision du porteur | Mettre à jour `LICENSE` et `Cargo.toml` au moment du passage public (après résolution des actifs en quarantaine) |
| **Dépendances Rust (`Cargo.lock`)** | `bevy =0.20.1` (`MIT OR Apache-2.0`), `glam`, `rodio`, `image`, `gltf` | Compatibles GPLv3 | Générer le relevé complet (`cargo metadata` / `cargo-about`) avant la v1 publique (`NG-38`) |
| **Polices (`assets/fonts/Barlow*`)** | `SIL OFL 1.1` (`OFL-Barlow.txt`) | Compatible | Conserver `OFL-Barlow.txt` et mentionner dans `THIRD_PARTY_NOTICES.md` |
| **Textures `ambientCG` (`assets/textures/{facades,sol}/`)** | `CC0 1.0 Universal` | Compatible | Conservation attribution optionnelle / notice recommandée |
| **Modèles `.ac` FlightGear (`assets/models/{planeurs,remorqueur,cockpit}/`)** | `GNU GPL v2+` annoncé (`REGISTRE.md`) | `GPL-2.0-or-later` est compatible avec `GPL-3.0-or-later` (**attention : GPLv2-only ne le serait pas**) | **NG-02 requis** : vérifier `COPYING` et en-têtes par fichier amont, figer les SHA-256 et commits |
| **Données aérodromes (`assets/carte/aerodromes.csv`, `pistes_fr.csv`)** | OurAirports (Domaine public) | Compatible | Ajouter `pistes_fr.csv` et les SHA-256 dans `assets/REGISTRE.md` (**NG-02**) |
| **Contour France (`assets/carte/france_contour.txt`)** | `gregoiredavid/france-geojson` (IGN Admin Express 2018) | Etalab 2.0 compatible si confirmée | **Quarantaine** : `REGISTRE.md` indique licence absente de l'API GitHub amont -> vérifier le dépôt amont (**NG-02**) |
| **Visuels générés IA (`assets/textures/gen/*`, `assets/menu/logo.png`, `scene_alpes.jpg`, `scene_corbas_pro.jpg`)** | Absents de `REGISTRE.md` | Conditions redistribuables non vérifiées | **Quarantaine** : vérifier conditions du générateur ou remplacer par Blender/CC0 (**NG-02 / NG-33**) |

---

## 4. Liste de contrôle bloquante avant passage public (`NG-38`)

1. [x] Auditer l'historique Git complet (vérifier absence d'apports tiers non couverts).
2. [x] Auditer l'absence de secrets, jetons API et données personnelles dans les sources et l'historique.
3. [x] Clarifier la gouvernance (`AstroQuestStudio` pilote ; `IPSA Flight` utilisateur sans exclusivité) dans `README.md`, `CONTRIBUTING.md` et `GOVERNANCE.md`.
4. [ ] Lever toutes les quarantaines `NG-02` (`france_contour.txt`, `textures/gen/*`, `menu/*`, `.ac` FlightGear v2+ confirmés, `THIRD_PARTY_NOTICES.md`).
5. [ ] Nettoyer les chemins locaux `C:/Users/...` dans `docs/recherche/` et `tools/telecharger-sols.ps1`.
6. [ ] Arbitrer l'usage Open-Meteo gratuit (clause non commerciale) / passer les téléchargements climat sur ERA5 Copernicus pur si distribution commerciale ou libre large.
7. [ ] Décision explicite de Mathis : adopter `LICENSE` en `GPL-3.0-or-later`, passer `Cargo.toml` à `license = "GPL-3.0-or-later"`, puis ouvrir la visibilité du dépôt.
