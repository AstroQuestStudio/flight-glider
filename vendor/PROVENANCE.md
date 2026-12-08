# Provenance et licence des crates de `vendor/`

Ce dossier contient cinq crates de Bevy 0.20.1 (`bevy_asset`, `bevy_light`, `bevy_pbr`, `bevy_render`, `wesl` 0.6.0) telles que modifiées par le moteur du jeu Veystralis. Le `Cargo.toml` racine les branche par `[patch.crates-io]`. Le reste de Bevy vient de crates.io sans changement.

## Autorisation de licence

- **Date** : 08/12/2026.
- **Auteur et titulaire des droits** : Mathis Cottereau (AstroQuest Studio), auteur de Veystralis.
- **Décision** : Mathis autorise par écrit à reprendre ses modifications du moteur de Veystralis dans Flight Glider, **relicenciées sous `MIT OR Apache-2.0`**, comme Bevy.
- **Portée** : les modifications du moteur listées ci-dessous, uniquement. Le code du jeu Veystralis (hors `vendor/`), son upscaleur temporel `vey_taau.wesl`, ses textures et ses modèles ne sont pas repris ici et restent sous leur licence d'origine (PolyForm Noncommercial 1.0.0).
- **Compatibilité** : `MIT OR Apache-2.0` est compatible avec la licence `GPL-3.0-or-later` du reste du dépôt (le binaire de Flight Glider reste GPL-3.0-or-later). Les fichiers de `vendor/` restent sous `MIT OR Apache-2.0`, avec les textes `LICENSE-MIT` et `LICENSE-APACHE` d'origine conservés dans chaque crate.

## Source

- **Dépôt** : `github.com/AstroQuestStudio/Veystralis` (privé).
- **Commit source** : `bcc1e9913440832e4ceebc1cb4f04167a20da72c` (17/11/2026), dossier `vendor/`.
- **Base amont** : les crates publiées sur crates.io en version 0.20.1 (`wesl` 0.6.0). `diff -r` contre le registre de cargo : liste des fichiers modifiés dans `_agents/lots/vey/diff-amont.txt` (non versionné).
- **Auteurs des commits** de `vendor/` dans Veystralis (historique GitHub) : identités Git `trufacadav` et `MiniMax002233`, toutes deux poussées par le compte `AstroQuestStudio`. Aucun tiers extérieur à AstroQuest Studio.
- **Correctifs d'amont Bevy** (n° 3 à 6 du `VEYSTRALIS-LISEZMOI.md` : PBR, lumières, atmosphère, clustering ; `MainPassResolutionOverride`, Bevy #26233 à #26236) : déjà sous `MIT OR Apache-2.0`, droits d'auteur des contributeurs de Bevy, en-têtes de licence conservés.

## Fichiers repris

Les cinq crates entières, sans leurs `Cargo.lock` : `vendor/bevy_asset`, `vendor/bevy_light`, `vendor/bevy_pbr`, `vendor/bevy_render`, `vendor/wesl`. Non repris : `vendor/bevy_solari` (absent du graphe de Flight Glider). Le tableau complet des modifications de Veystralis est dans `VEYSTRALIS-LISEZMOI.md` (copie du `vendor/LISEZMOI.md` d'origine, en français).

Fichiers modifiés par Veystralis par rapport à l'amont (tous les autres fichiers des cinq crates sont identiques à crates.io ; liste obtenue par `diff -rq` contre le registre de cargo) :

- `bevy_asset` : `Cargo.toml` (fonctionnalité `vey_shaders_disque`), `src/io/embedded/{mod.rs,embedded_watcher.rs,vey_disque.rs}`, `src/server/{info.rs,mod.rs}`.
- `bevy_light` : `src/{atmosphere.rs,cascade.rs,directional_light.rs,lib.rs,point_light.rs,rect_light.rs,spot_light.rs,volumetric.rs}`, `src/cluster/assign.rs`.
- `bevy_pbr` : `src/{medium.rs}`, `src/atmosphere/{functions.wesl,multiscattering_lut.wesl}`, `src/cluster/cluster_raster.wesl`, `src/deferred/{mod.rs,deferred_lighting.wesl}`, `src/light_probe/{generate.rs,irradiance_volume.wesl}`, `src/render/{light.rs,clustered_forward.wesl,mesh_view_types.wesl,occlusion_culling.wesl,pbr_fragment.wesl,pbr_functions.wesl,pbr_lighting.wesl,shadow_sampling.wesl,shadows.wesl,view_transformations.wesl}`, `src/ssao/{mod.rs,spatial_denoise.wesl,ssao.wesl}`, `src/ssr/{mod.rs,raymarch.wesl}`, `src/ssr.wesl`, `src/transmission/node.rs`, `src/transmission.wesl`, `src/volumetric_fog/{froxel.rs,mod.rs,render.rs,volumetric_froxel.wesl,volumetric_froxel_integrate.wesl}`.
- `bevy_render` : `src/diagnostic/{internal.rs,mod.rs}`, `src/render_resource/pipeline_cache.rs`, `src/settings.rs`.
- `wesl` : `src/pass/link.rs`.

## Ce que Flight Glider en utilise

Voir `crates/fg-rendu/src/gfx/moteur.rs` et la PR « Moteur Veystralis » (mesures A/B). État par défaut : les correctifs du moteur sont présents, mais aucun branchement n'est allumé tant que le banc ne l'a pas justifié. Interrupteurs : ombres du soleil en clipmap `FG_OMBRES=1` (Élevé et Ultra), cache de pipelines du pilote `FG_PIPELINE_CACHE=1`, brouillard en froxels `FG_BRUME=froxel`, rechargement à chaud des shaders `--features dev-shaders`. `MainPassResolutionOverride` pour SSAO/SSR : sans appelant pour l'instant. Les interrupteurs `VEY_*` du moteur modifié ne changent rien tant qu'ils ne sont pas posés, sauf les caches d'environnement et d'ombres locales (actifs par défaut, voir `VEYSTRALIS-LISEZMOI.md` n° 1, 8, 9).

## Mettre à jour ou retirer

Retirer le bloc `[patch.crates-io]` du `Cargo.toml` racine et compiler `fg-rendu` avec `--no-default-features` redonne Bevy 0.20.1 tel que publié.
