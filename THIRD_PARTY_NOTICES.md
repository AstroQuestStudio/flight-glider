# THIRD-PARTY NOTICES — Flight Glider

Ce fichier rassemble automatiquement les attributions et licences des ressources tierces intégrées dans `assets/` (généré par `tools/audit_assets.py` depuis `assets/manifest.json`).

## Résumé des statuts (NG-02)
- Total des assets suivis dans Git : **109**
- Approuvés : **109**
- En quarantaine (à clarifier ou remplacer avant distribution publique `NG-38`) : **0**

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

## Inventaire Cargo.lock (08/12/2026)

Généré avec `cargo metadata --format-version 1 --locked` : toutes les plateformes et dépendances résolues, y compris outils et tests ; la présence dans cette liste ne prouve pas leur distribution. Les expressions sont reproduites telles que déclarées en amont : `OR` laisse un choix, `AND` impose plusieurs termes. Consulter les sources et fichiers de licence de chaque paquet pour ses avis de copyright ; ce relevé ne les remplace pas. Les textes génériques sont dans `LICENSES/`. Réexécuter lors de toute modification de Cargo.lock.

| Paquet | Version | Licence déclarée | Source |
|---|---|---|---|
| ab_glyph | 0.2.32 | Apache-2.0 | https://crates.io/crates/ab_glyph/0.2.32 |
| ab_glyph_rasterizer | 0.1.10 | Apache-2.0 | https://crates.io/crates/ab_glyph_rasterizer/0.1.10 |
| accesskit | 0.24.1 | MIT OR Apache-2.0 | https://crates.io/crates/accesskit/0.24.1 |
| accesskit_consumer | 0.38.0 | MIT OR Apache-2.0 | https://crates.io/crates/accesskit_consumer/0.38.0 |
| accesskit_ios | 0.1.2 | MIT OR Apache-2.0 | https://crates.io/crates/accesskit_ios/0.1.2 |
| accesskit_macos | 0.26.3 | MIT OR Apache-2.0 | https://crates.io/crates/accesskit_macos/0.26.3 |
| accesskit_windows | 0.34.0 | MIT OR Apache-2.0 | https://crates.io/crates/accesskit_windows/0.34.0 |
| accesskit_winit | 0.33.2 | Apache-2.0 | https://crates.io/crates/accesskit_winit/0.33.2 |
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | https://crates.io/crates/adler2/2.0.1 |
| ahash | 0.8.12 | MIT OR Apache-2.0 | https://crates.io/crates/ahash/0.8.12 |
| aho-corasick | 1.1.5 | Unlicense OR MIT | https://crates.io/crates/aho-corasick/1.1.5 |
| allocator-api2 | 0.2.21 | MIT OR Apache-2.0 | https://crates.io/crates/allocator-api2/0.2.21 |
| alsa | 0.11.0 | Apache-2.0/MIT | https://crates.io/crates/alsa/0.11.0 |
| alsa-sys | 0.4.0 | MIT | https://crates.io/crates/alsa-sys/0.4.0 |
| android-activity | 0.6.1 | MIT OR Apache-2.0 | https://crates.io/crates/android-activity/0.6.1 |
| android-properties | 0.2.2 | MIT | https://crates.io/crates/android-properties/0.2.2 |
| android_log-sys | 0.3.2 | MIT OR Apache-2.0 | https://crates.io/crates/android_log-sys/0.3.2 |
| android_system_properties | 0.1.6 | MIT OR Apache-2.0 | https://crates.io/crates/android_system_properties/0.1.6 |
| annotate-snippets | 0.12.18 | MIT OR Apache-2.0 | https://crates.io/crates/annotate-snippets/0.12.18 |
| anstream | 1.0.0 | MIT OR Apache-2.0 | https://crates.io/crates/anstream/1.0.0 |
| anstyle | 1.0.14 | MIT OR Apache-2.0 | https://crates.io/crates/anstyle/1.0.14 |
| anstyle-parse | 1.0.0 | MIT OR Apache-2.0 | https://crates.io/crates/anstyle-parse/1.0.0 |
| anstyle-query | 1.1.5 | MIT OR Apache-2.0 | https://crates.io/crates/anstyle-query/1.1.5 |
| anstyle-wincon | 3.0.11 | MIT OR Apache-2.0 | https://crates.io/crates/anstyle-wincon/3.0.11 |
| approx | 0.5.1 | Apache-2.0 | https://crates.io/crates/approx/0.5.1 |
| arboard | 3.7.0 | MIT OR Apache-2.0 | https://crates.io/crates/arboard/3.7.0 |
| arrayref | 0.3.9 | BSD-2-Clause | https://crates.io/crates/arrayref/0.3.9 |
| arrayvec | 0.7.8 | MIT OR Apache-2.0 | https://crates.io/crates/arrayvec/0.7.8 |
| as-raw-xcb-connection | 1.0.1 | MIT OR Apache-2.0 | https://crates.io/crates/as-raw-xcb-connection/1.0.1 |
| ash | 0.38.0+1.3.281 | MIT OR Apache-2.0 | https://crates.io/crates/ash/0.38.0+1.3.281 |
| assert_type_match | 0.1.1 | MIT OR Apache-2.0 | https://crates.io/crates/assert_type_match/0.1.1 |
| async-broadcast | 0.7.2 | MIT OR Apache-2.0 | https://crates.io/crates/async-broadcast/0.7.2 |
| async-channel | 2.5.0 | Apache-2.0 OR MIT | https://crates.io/crates/async-channel/2.5.0 |
| async-executor | 1.14.1 | Apache-2.0 OR MIT | https://crates.io/crates/async-executor/1.14.1 |
| async-fs | 2.2.0 | Apache-2.0 OR MIT | https://crates.io/crates/async-fs/2.2.0 |
| async-io | 2.6.0 | Apache-2.0 OR MIT | https://crates.io/crates/async-io/2.6.0 |
| async-lock | 3.5.0 | Apache-2.0 OR MIT | https://crates.io/crates/async-lock/3.5.0 |
| async-task | 4.7.1 | Apache-2.0 OR MIT | https://crates.io/crates/async-task/4.7.1 |
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT | https://crates.io/crates/atomic-waker/1.1.2 |
| atomicow | 1.2.0 | MIT OR Apache-2.0 | https://crates.io/crates/atomicow/1.2.0 |
| autocfg | 1.5.1 | Apache-2.0 OR MIT | https://crates.io/crates/autocfg/1.5.1 |
| base64 | 0.23.1 | MIT OR Apache-2.0 | https://crates.io/crates/base64/0.23.1 |
| bevy | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy/0.20.1 |
| bevy_a11y | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_a11y/0.20.1 |
| bevy_android | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_android/0.20.1 |
| bevy_animation | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_animation/0.20.1 |
| bevy_animation_macros | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_animation_macros/0.20.1 |
| bevy_anti_alias | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_anti_alias/0.20.1 |
| bevy_app | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_app/0.20.1 |
| bevy_asset | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_asset/0.20.1 |
| bevy_asset_macros | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_asset_macros/0.20.1 |
| bevy_audio | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_audio/0.20.1 |
| bevy_camera | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_camera/0.20.1 |
| bevy_clipboard | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_clipboard/0.20.1 |
| bevy_color | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_color/0.20.1 |
| bevy_core_pipeline | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_core_pipeline/0.20.1 |
| bevy_curve | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_curve/0.20.1 |
| bevy_derive | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_derive/0.20.1 |
| bevy_dev_tools | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_dev_tools/0.20.1 |
| bevy_diagnostic | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_diagnostic/0.20.1 |
| bevy_ecs | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_ecs/0.20.1 |
| bevy_ecs_macro_logic | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_ecs_macro_logic/0.20.1 |
| bevy_ecs_macros | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_ecs_macros/0.20.1 |
| bevy_encase_derive | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_encase_derive/0.20.1 |
| bevy_extract | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_extract/0.20.1 |
| bevy_extract_macros | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_extract_macros/0.20.1 |
| bevy_feathers | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_feathers/0.20.1 |
| bevy_gilrs | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_gilrs/0.20.1 |
| bevy_gizmos | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_gizmos/0.20.1 |
| bevy_gizmos_macros | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_gizmos_macros/0.20.1 |
| bevy_gizmos_render | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_gizmos_render/0.20.1 |
| bevy_gltf | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_gltf/0.20.1 |
| bevy_image | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_image/0.20.1 |
| bevy_input | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_input/0.20.1 |
| bevy_input_focus | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_input_focus/0.20.1 |
| bevy_internal | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_internal/0.20.1 |
| bevy_light | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_light/0.20.1 |
| bevy_log | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_log/0.20.1 |
| bevy_macro_utils | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_macro_utils/0.20.1 |
| bevy_material | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_material/0.20.1 |
| bevy_material_macros | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_material_macros/0.20.1 |
| bevy_math | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_math/0.20.1 |
| bevy_mesh | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_mesh/0.20.1 |
| bevy_mikktspace | 1.0.0 | Zlib AND (MIT OR Apache-2.0) | https://crates.io/crates/bevy_mikktspace/1.0.0 |
| bevy_pbr | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_pbr/0.20.1 |
| bevy_picking | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_picking/0.20.1 |
| bevy_platform | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_platform/0.20.1 |
| bevy_post_process | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_post_process/0.20.1 |
| bevy_ptr | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_ptr/0.20.1 |
| bevy_reflect | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_reflect/0.20.1 |
| bevy_reflect_derive | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_reflect_derive/0.20.1 |
| bevy_render | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_render/0.20.1 |
| bevy_render_macros | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_render_macros/0.20.1 |
| bevy_scene | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_scene/0.20.1 |
| bevy_scene_macros | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_scene_macros/0.20.1 |
| bevy_shader | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_shader/0.20.1 |
| bevy_shape | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_shape/0.20.1 |
| bevy_sprite | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_sprite/0.20.1 |
| bevy_sprite_render | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_sprite_render/0.20.1 |
| bevy_state | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_state/0.20.1 |
| bevy_state_macros | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_state_macros/0.20.1 |
| bevy_tasks | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_tasks/0.20.1 |
| bevy_text | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_text/0.20.1 |
| bevy_time | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_time/0.20.1 |
| bevy_transform | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_transform/0.20.1 |
| bevy_ui | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_ui/0.20.1 |
| bevy_ui_render | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_ui_render/0.20.1 |
| bevy_ui_widgets | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_ui_widgets/0.20.1 |
| bevy_utils | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_utils/0.20.1 |
| bevy_window | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_window/0.20.1 |
| bevy_winit | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_winit/0.20.1 |
| bevy_world_serialization | 0.20.1 | MIT OR Apache-2.0 | https://crates.io/crates/bevy_world_serialization/0.20.1 |
| bit-set | 0.10.0 | Apache-2.0 OR MIT | https://crates.io/crates/bit-set/0.10.0 |
| bit-vec | 0.9.1 | Apache-2.0 OR MIT | https://crates.io/crates/bit-vec/0.9.1 |
| bitflags | 1.3.2 | MIT/Apache-2.0 | https://crates.io/crates/bitflags/1.3.2 |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | https://crates.io/crates/bitflags/2.13.2 |
| bitvec | 1.1.1 | MIT | https://crates.io/crates/bitvec/1.1.1 |
| blake3 | 1.8.7 | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception | https://crates.io/crates/blake3/1.8.7 |
| block2 | 0.5.1 | MIT | https://crates.io/crates/block2/0.5.1 |
| block2 | 0.6.2 | MIT | https://crates.io/crates/block2/0.6.2 |
| blocking | 1.7.0 | Apache-2.0 OR MIT | https://crates.io/crates/blocking/1.7.0 |
| bumpalo | 3.20.4 | MIT OR Apache-2.0 | https://crates.io/crates/bumpalo/3.20.4 |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/bytemuck/1.25.2 |
| bytemuck_derive | 1.12.1 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/bytemuck_derive/1.12.1 |
| byteorder | 1.5.0 | Unlicense OR MIT | https://crates.io/crates/byteorder/1.5.0 |
| byteorder-lite | 0.1.0 | Unlicense OR MIT | https://crates.io/crates/byteorder-lite/0.1.0 |
| bytes | 1.12.2 | MIT | https://crates.io/crates/bytes/1.12.2 |
| calloop | 0.13.0 | MIT | https://crates.io/crates/calloop/0.13.0 |
| calloop-wayland-source | 0.3.0 | MIT | https://crates.io/crates/calloop-wayland-source/0.3.0 |
| cc | 1.11.3 | MIT OR Apache-2.0 | https://crates.io/crates/cc/1.11.3 |
| cesu8 | 1.1.0 | Apache-2.0/MIT | https://crates.io/crates/cesu8/1.1.0 |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | https://crates.io/crates/cfg-if/1.0.5 |
| cfg_aliases | 0.2.2 | MIT | https://crates.io/crates/cfg_aliases/0.2.2 |
| clipboard-win | 5.4.3 | BSL-1.0 | https://crates.io/crates/clipboard-win/5.4.3 |
| codespan-reporting | 0.13.1 | Apache-2.0 | https://crates.io/crates/codespan-reporting/0.13.1 |
| colorchoice | 1.0.5 | MIT OR Apache-2.0 | https://crates.io/crates/colorchoice/1.0.5 |
| combine | 4.6.9 | MIT | https://crates.io/crates/combine/4.6.9 |
| concurrent-queue | 2.5.0 | Apache-2.0 OR MIT | https://crates.io/crates/concurrent-queue/2.5.0 |
| console_error_panic_hook | 0.1.7 | Apache-2.0/MIT | https://crates.io/crates/console_error_panic_hook/0.1.7 |
| const-fnv1a-hash | 1.1.0 | MIT | https://crates.io/crates/const-fnv1a-hash/1.1.0 |
| const_panic | 0.2.17 | Zlib | https://crates.io/crates/const_panic/0.2.17 |
| const_soft_float | 0.1.4 | MIT OR Apache-2.0 | https://crates.io/crates/const_soft_float/0.1.4 |
| constant_time_eq | 0.4.2 | CC0-1.0 OR MIT-0 OR Apache-2.0 | https://crates.io/crates/constant_time_eq/0.4.2 |
| constgebra | 0.1.4 | MIT OR Apache-2.0 | https://crates.io/crates/constgebra/0.1.4 |
| convert_case | 0.10.0 | MIT | https://crates.io/crates/convert_case/0.10.0 |
| core-foundation | 0.9.4 | MIT OR Apache-2.0 | https://crates.io/crates/core-foundation/0.9.4 |
| core-foundation-sys | 0.8.7 | MIT OR Apache-2.0 | https://crates.io/crates/core-foundation-sys/0.8.7 |
| core-graphics | 0.23.2 | MIT OR Apache-2.0 | https://crates.io/crates/core-graphics/0.23.2 |
| core-graphics-types | 0.1.3 | MIT OR Apache-2.0 | https://crates.io/crates/core-graphics-types/0.1.3 |
| coreaudio-rs | 0.14.2 | MIT/Apache-2.0 | https://crates.io/crates/coreaudio-rs/0.14.2 |
| cpal | 0.17.3 | Apache-2.0 | https://crates.io/crates/cpal/0.17.3 |
| cpufeatures | 0.3.1 | MIT OR Apache-2.0 | https://crates.io/crates/cpufeatures/0.3.1 |
| crc32fast | 1.5.5 | MIT OR Apache-2.0 | https://crates.io/crates/crc32fast/1.5.5 |
| critical-section | 1.2.0 | MIT OR Apache-2.0 | https://crates.io/crates/critical-section/1.2.0 |
| crossbeam-channel | 0.5.17 | MIT OR Apache-2.0 | https://crates.io/crates/crossbeam-channel/0.5.17 |
| crossbeam-queue | 0.3.14 | MIT OR Apache-2.0 | https://crates.io/crates/crossbeam-queue/0.3.14 |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 | https://crates.io/crates/crossbeam-utils/0.8.23 |
| crunchy | 0.2.4 | MIT | https://crates.io/crates/crunchy/0.2.4 |
| ctrlc | 3.5.3 | MIT/Apache-2.0 | https://crates.io/crates/ctrlc/3.5.3 |
| cursor-icon | 1.2.0 | MIT OR Apache-2.0 OR Zlib | https://crates.io/crates/cursor-icon/1.2.0 |
| dasp_sample | 0.11.0 | MIT OR Apache-2.0 | https://crates.io/crates/dasp_sample/0.11.0 |
| derive_more | 2.1.1 | MIT | https://crates.io/crates/derive_more/2.1.1 |
| derive_more-impl | 2.1.1 | MIT | https://crates.io/crates/derive_more-impl/2.1.1 |
| dispatch | 0.2.0 | MIT | https://crates.io/crates/dispatch/0.2.0 |
| dispatch2 | 0.3.1 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/dispatch2/0.3.1 |
| displaydoc | 0.2.7 | MIT OR Apache-2.0 | https://crates.io/crates/displaydoc/0.2.7 |
| disqualified | 1.1.0 | MIT OR Apache-2.0 | https://crates.io/crates/disqualified/1.1.0 |
| dlib | 0.5.3 | MIT | https://crates.io/crates/dlib/0.5.3 |
| document-features | 0.2.12 | MIT OR Apache-2.0 | https://crates.io/crates/document-features/0.2.12 |
| downcast-rs | 1.2.1 | MIT/Apache-2.0 | https://crates.io/crates/downcast-rs/1.2.1 |
| downcast-rs | 2.0.2 | MIT OR Apache-2.0 | https://crates.io/crates/downcast-rs/2.0.2 |
| dpi | 0.1.2 | Apache-2.0 AND MIT | https://crates.io/crates/dpi/0.1.2 |
| either | 1.19.0 | MIT OR Apache-2.0 | https://crates.io/crates/either/1.19.0 |
| encase | 0.12.1 | MIT-0 | https://crates.io/crates/encase/0.12.1 |
| encase_derive | 0.12.1 | MIT-0 | https://crates.io/crates/encase_derive/0.12.1 |
| encase_derive_impl | 0.12.1 | MIT-0 | https://crates.io/crates/encase_derive_impl/0.12.1 |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | https://crates.io/crates/equivalent/1.0.3 |
| erased-serde | 0.4.11 | MIT OR Apache-2.0 | https://crates.io/crates/erased-serde/0.4.11 |
| errno | 0.3.15 | MIT OR Apache-2.0 | https://crates.io/crates/errno/0.3.15 |
| error-code | 3.4.0 | BSL-1.0 | https://crates.io/crates/error-code/3.4.0 |
| euclid | 0.22.14 | MIT OR Apache-2.0 | https://crates.io/crates/euclid/0.22.14 |
| event-listener | 5.4.2 | Apache-2.0 OR MIT | https://crates.io/crates/event-listener/5.4.2 |
| event-listener-strategy | 0.5.4 | Apache-2.0 OR MIT | https://crates.io/crates/event-listener-strategy/0.5.4 |
| fastrand | 2.5.0 | Apache-2.0 OR MIT | https://crates.io/crates/fastrand/2.5.0 |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 | https://crates.io/crates/fdeflate/0.3.7 |
| find-msvc-tools | 0.1.15 | MIT OR Apache-2.0 | https://crates.io/crates/find-msvc-tools/0.1.15 |
| fixedbitset | 0.5.9 | MIT OR Apache-2.0 | https://crates.io/crates/fixedbitset/0.5.9 |
| flate2 | 1.1.11 | MIT OR Apache-2.0 | https://crates.io/crates/flate2/1.1.11 |
| fnv | 1.0.7 | Apache-2.0 / MIT | https://crates.io/crates/fnv/1.0.7 |
| foldhash | 0.1.5 | Zlib | https://crates.io/crates/foldhash/0.1.5 |
| foldhash | 0.2.0 | Zlib | https://crates.io/crates/foldhash/0.2.0 |
| font-types | 0.12.7 | MIT OR Apache-2.0 | https://crates.io/crates/font-types/0.12.7 |
| fontique | 0.11.1 | Apache-2.0 OR MIT | https://crates.io/crates/fontique/0.11.1 |
| foreign-types | 0.5.0 | MIT/Apache-2.0 | https://crates.io/crates/foreign-types/0.5.0 |
| foreign-types-macros | 0.2.4 | MIT/Apache-2.0 | https://crates.io/crates/foreign-types-macros/0.2.4 |
| foreign-types-shared | 0.3.1 | MIT/Apache-2.0 | https://crates.io/crates/foreign-types-shared/0.3.1 |
| funty | 2.0.0 | MIT | https://crates.io/crates/funty/2.0.0 |
| futures-channel | 0.3.34 | MIT OR Apache-2.0 | https://crates.io/crates/futures-channel/0.3.34 |
| futures-core | 0.3.34 | MIT OR Apache-2.0 | https://crates.io/crates/futures-core/0.3.34 |
| futures-io | 0.3.34 | MIT OR Apache-2.0 | https://crates.io/crates/futures-io/0.3.34 |
| futures-lite | 2.6.1 | Apache-2.0 OR MIT | https://crates.io/crates/futures-lite/2.6.1 |
| futures-macro | 0.3.34 | MIT OR Apache-2.0 | https://crates.io/crates/futures-macro/0.3.34 |
| futures-task | 0.3.34 | MIT OR Apache-2.0 | https://crates.io/crates/futures-task/0.3.34 |
| futures-util | 0.3.34 | MIT OR Apache-2.0 | https://crates.io/crates/futures-util/0.3.34 |
| gethostname | 1.1.0 | Apache-2.0 | https://crates.io/crates/gethostname/1.1.0 |
| getrandom | 0.3.4 | MIT OR Apache-2.0 | https://crates.io/crates/getrandom/0.3.4 |
| getrandom | 0.4.3 | MIT OR Apache-2.0 | https://crates.io/crates/getrandom/0.4.3 |
| gilrs | 0.11.2 | Apache-2.0/MIT | https://crates.io/crates/gilrs/0.11.2 |
| gilrs-core | 0.6.8 | Apache-2.0/MIT | https://crates.io/crates/gilrs-core/0.6.8 |
| gl_generator | 0.14.0 | Apache-2.0 | https://crates.io/crates/gl_generator/0.14.0 |
| glam | 0.33.12 | MIT OR Apache-2.0 | https://crates.io/crates/glam/0.33.12 |
| glam | 0.34.3 | MIT OR Apache-2.0 | https://crates.io/crates/glam/0.34.3 |
| glob | 0.3.4 | MIT OR Apache-2.0 | https://crates.io/crates/glob/0.3.4 |
| glow | 0.17.0 | MIT OR Apache-2.0 OR Zlib | https://crates.io/crates/glow/0.17.0 |
| gltf | 1.4.1 | MIT OR Apache-2.0 | https://crates.io/crates/gltf/1.4.1 |
| gltf-derive | 1.4.1 | MIT OR Apache-2.0 | https://crates.io/crates/gltf-derive/1.4.1 |
| gltf-json | 1.4.1 | MIT OR Apache-2.0 | https://crates.io/crates/gltf-json/1.4.1 |
| glutin_wgl_sys | 0.6.1 | Apache-2.0 | https://crates.io/crates/glutin_wgl_sys/0.6.1 |
| gpu-allocator | 0.28.0 | MIT OR Apache-2.0 | https://crates.io/crates/gpu-allocator/0.28.0 |
| guillotiere | 0.7.0 | MIT/Apache-2.0 | https://crates.io/crates/guillotiere/0.7.0 |
| half | 2.7.1 | MIT OR Apache-2.0 | https://crates.io/crates/half/2.7.1 |
| harfrust | 0.12.0 | MIT | https://crates.io/crates/harfrust/0.12.0 |
| hash32 | 0.3.1 | MIT OR Apache-2.0 | https://crates.io/crates/hash32/0.3.1 |
| hashbrown | 0.15.5 | MIT OR Apache-2.0 | https://crates.io/crates/hashbrown/0.15.5 |
| hashbrown | 0.16.1 | MIT OR Apache-2.0 | https://crates.io/crates/hashbrown/0.16.1 |
| hashbrown | 0.17.1 | MIT OR Apache-2.0 | https://crates.io/crates/hashbrown/0.17.1 |
| heapless | 0.9.4 | MIT OR Apache-2.0 | https://crates.io/crates/heapless/0.9.4 |
| hermit-abi | 0.5.3 | MIT OR Apache-2.0 | https://crates.io/crates/hermit-abi/0.5.3 |
| hexasphere | 19.0.0 | MIT OR Apache-2.0 | https://crates.io/crates/hexasphere/19.0.0 |
| icu_collections | 2.4.0 | Unicode-3.0 | https://crates.io/crates/icu_collections/2.4.0 |
| icu_locale_core | 2.4.0 | Unicode-3.0 | https://crates.io/crates/icu_locale_core/2.4.0 |
| icu_locale_fallback | 2.4.0 | Unicode-3.0 | https://crates.io/crates/icu_locale_fallback/2.4.0 |
| icu_locale_fallback_data | 2.4.0 | Unicode-3.0 | https://crates.io/crates/icu_locale_fallback_data/2.4.0 |
| icu_normalizer | 2.4.0 | Unicode-3.0 | https://crates.io/crates/icu_normalizer/2.4.0 |
| icu_normalizer_data | 2.4.0 | Unicode-3.0 | https://crates.io/crates/icu_normalizer_data/2.4.0 |
| icu_properties | 2.4.0 | Unicode-3.0 | https://crates.io/crates/icu_properties/2.4.0 |
| icu_properties_data | 2.4.0 | Unicode-3.0 | https://crates.io/crates/icu_properties_data/2.4.0 |
| icu_provider | 2.4.0 | Unicode-3.0 | https://crates.io/crates/icu_provider/2.4.0 |
| icu_segmenter | 2.4.0 | Unicode-3.0 | https://crates.io/crates/icu_segmenter/2.4.0 |
| icu_segmenter_data | 2.4.0 | Unicode-3.0 | https://crates.io/crates/icu_segmenter_data/2.4.0 |
| image | 0.25.10 | MIT OR Apache-2.0 | https://crates.io/crates/image/0.25.10 |
| indexmap | 2.14.2 | Apache-2.0 OR MIT | https://crates.io/crates/indexmap/2.14.2 |
| inflections | 1.1.1 | MIT | https://crates.io/crates/inflections/1.1.1 |
| inotify | 0.11.5 | ISC | https://crates.io/crates/inotify/0.11.5 |
| inotify-sys | 0.1.8 | ISC | https://crates.io/crates/inotify-sys/0.1.8 |
| inventory | 0.3.25 | MIT OR Apache-2.0 | https://crates.io/crates/inventory/0.3.25 |
| is_terminal_polyfill | 1.70.2 | MIT OR Apache-2.0 | https://crates.io/crates/is_terminal_polyfill/1.70.2 |
| itertools | 0.14.0 | MIT OR Apache-2.0 | https://crates.io/crates/itertools/0.14.0 |
| itertools | 0.15.0 | MIT OR Apache-2.0 | https://crates.io/crates/itertools/0.15.0 |
| itoa | 1.0.19 | MIT OR Apache-2.0 | https://crates.io/crates/itoa/1.0.19 |
| jni | 0.21.1 | MIT/Apache-2.0 | https://crates.io/crates/jni/0.21.1 |
| jni | 0.22.4 | MIT OR Apache-2.0 | https://crates.io/crates/jni/0.22.4 |
| jni-macros | 0.22.4 | MIT OR Apache-2.0 | https://crates.io/crates/jni-macros/0.22.4 |
| jni-sys | 0.3.1 | MIT OR Apache-2.0 | https://crates.io/crates/jni-sys/0.3.1 |
| jni-sys | 0.4.1 | MIT OR Apache-2.0 | https://crates.io/crates/jni-sys/0.4.1 |
| jni-sys-macros | 0.4.1 | MIT OR Apache-2.0 | https://crates.io/crates/jni-sys-macros/0.4.1 |
| jobserver | 0.1.35 | MIT OR Apache-2.0 | https://crates.io/crates/jobserver/0.1.35 |
| js-sys | 0.3.107 | MIT OR Apache-2.0 | https://crates.io/crates/js-sys/0.3.107 |
| khronos-egl | 6.0.0 | MIT/Apache-2.0 | https://crates.io/crates/khronos-egl/6.0.0 |
| khronos_api | 3.1.0 | Apache-2.0 | https://crates.io/crates/khronos_api/3.1.0 |
| ktx2 | 0.5.0 | Apache-2.0 | https://crates.io/crates/ktx2/0.5.0 |
| lalrpop-util | 0.23.2 | Apache-2.0 OR MIT | https://crates.io/crates/lalrpop-util/0.23.2 |
| lazy_static | 1.5.1 | MIT OR Apache-2.0 | https://crates.io/crates/lazy_static/1.5.1 |
| lexical | 7.0.5 | MIT/Apache-2.0 | https://crates.io/crates/lexical/7.0.5 |
| lexical-core | 1.0.6 | MIT/Apache-2.0 | https://crates.io/crates/lexical-core/1.0.6 |
| lexical-parse-float | 1.0.6 | MIT/Apache-2.0 | https://crates.io/crates/lexical-parse-float/1.0.6 |
| lexical-parse-integer | 1.0.6 | MIT/Apache-2.0 | https://crates.io/crates/lexical-parse-integer/1.0.6 |
| lexical-util | 1.0.7 | MIT/Apache-2.0 | https://crates.io/crates/lexical-util/1.0.7 |
| lexical-write-float | 1.0.6 | MIT/Apache-2.0 | https://crates.io/crates/lexical-write-float/1.0.6 |
| lexical-write-integer | 1.0.6 | MIT/Apache-2.0 | https://crates.io/crates/lexical-write-integer/1.0.6 |
| libc | 0.2.191 | MIT OR Apache-2.0 | https://crates.io/crates/libc/0.2.191 |
| libloading | 0.8.9 | ISC | https://crates.io/crates/libloading/0.8.9 |
| libm | 0.2.16 | MIT | https://crates.io/crates/libm/0.2.16 |
| libredox | 0.1.25 | MIT | https://crates.io/crates/libredox/0.1.25 |
| libudev-sys | 0.1.4 | MIT | https://crates.io/crates/libudev-sys/0.1.4 |
| linebender_resource_handle | 0.1.1 | Apache-2.0 OR MIT | https://crates.io/crates/linebender_resource_handle/0.1.1 |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://crates.io/crates/linux-raw-sys/0.12.1 |
| linux-raw-sys | 0.4.15 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://crates.io/crates/linux-raw-sys/0.4.15 |
| litemap | 0.8.3 | Unicode-3.0 | https://crates.io/crates/litemap/0.8.3 |
| litrs | 1.0.1 | MIT OR Apache-2.0 | https://crates.io/crates/litrs/1.0.1 |
| lock_api | 0.4.14 | MIT OR Apache-2.0 | https://crates.io/crates/lock_api/0.4.14 |
| log | 0.4.35 | MIT OR Apache-2.0 | https://crates.io/crates/log/0.4.35 |
| logos | 0.16.1 | MIT OR Apache-2.0 | https://crates.io/crates/logos/0.16.1 |
| logos-codegen | 0.16.1 | MIT OR Apache-2.0 | https://crates.io/crates/logos-codegen/0.16.1 |
| logos-derive | 0.16.1 | MIT OR Apache-2.0 | https://crates.io/crates/logos-derive/0.16.1 |
| mach2 | 0.5.0 | BSD-2-Clause OR MIT OR Apache-2.0 | https://crates.io/crates/mach2/0.5.0 |
| matchers | 0.2.0 | MIT | https://crates.io/crates/matchers/0.2.0 |
| memchr | 2.8.3 | Unlicense OR MIT | https://crates.io/crates/memchr/2.8.3 |
| memmap2 | 0.9.12 | MIT OR Apache-2.0 | https://crates.io/crates/memmap2/0.9.12 |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 | https://crates.io/crates/miniz_oxide/0.8.9 |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 | https://crates.io/crates/miniz_oxide/0.9.1 |
| moxcms | 0.8.1 | BSD-3-Clause OR Apache-2.0 | https://crates.io/crates/moxcms/0.8.1 |
| mutants | 0.0.3 | MIT | https://crates.io/crates/mutants/0.0.3 |
| naga | 30.0.2 | MIT OR Apache-2.0 | https://crates.io/crates/naga/30.0.2 |
| naga-types | 30.0.2 | MIT OR Apache-2.0 | https://crates.io/crates/naga-types/30.0.2 |
| ndk | 0.9.0 | MIT OR Apache-2.0 | https://crates.io/crates/ndk/0.9.0 |
| ndk-context | 0.1.1 | MIT OR Apache-2.0 | https://crates.io/crates/ndk-context/0.1.1 |
| ndk-sys | 0.6.0+11769913 | MIT OR Apache-2.0 | https://crates.io/crates/ndk-sys/0.6.0+11769913 |
| nix | 0.31.4 | MIT | https://crates.io/crates/nix/0.31.4 |
| nix | 0.32.0 | MIT | https://crates.io/crates/nix/0.32.0 |
| nom | 8.0.0 | MIT | https://crates.io/crates/nom/8.0.0 |
| nonmax | 0.5.5 | MIT OR Apache-2.0 | https://crates.io/crates/nonmax/0.5.5 |
| ntapi | 0.4.3 | Apache-2.0 OR MIT | https://crates.io/crates/ntapi/0.4.3 |
| nu-ansi-term | 0.50.3 | MIT | https://crates.io/crates/nu-ansi-term/0.50.3 |
| num-bigint | 0.4.8 | MIT OR Apache-2.0 | https://crates.io/crates/num-bigint/0.4.8 |
| num-derive | 0.4.2 | MIT OR Apache-2.0 | https://crates.io/crates/num-derive/0.4.2 |
| num-integer | 0.1.47 | MIT OR Apache-2.0 | https://crates.io/crates/num-integer/0.1.47 |
| num-rational | 0.4.2 | MIT OR Apache-2.0 | https://crates.io/crates/num-rational/0.4.2 |
| num-traits | 0.2.19 | MIT OR Apache-2.0 | https://crates.io/crates/num-traits/0.2.19 |
| num_enum | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | https://crates.io/crates/num_enum/0.7.6 |
| num_enum_derive | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | https://crates.io/crates/num_enum_derive/0.7.6 |
| objc-sys | 0.3.5 | MIT | https://crates.io/crates/objc-sys/0.3.5 |
| objc2 | 0.5.3 | MIT | https://crates.io/crates/objc2/0.5.3 |
| objc2 | 0.6.5 | MIT | https://crates.io/crates/objc2/0.6.5 |
| objc2-app-kit | 0.2.2 | MIT | https://crates.io/crates/objc2-app-kit/0.2.2 |
| objc2-app-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/objc2-app-kit/0.3.2 |
| objc2-audio-toolbox | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/objc2-audio-toolbox/0.3.2 |
| objc2-avf-audio | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/objc2-avf-audio/0.3.2 |
| objc2-cloud-kit | 0.2.2 | MIT | https://crates.io/crates/objc2-cloud-kit/0.2.2 |
| objc2-contacts | 0.2.2 | MIT | https://crates.io/crates/objc2-contacts/0.2.2 |
| objc2-core-audio | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/objc2-core-audio/0.3.2 |
| objc2-core-audio-types | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/objc2-core-audio-types/0.3.2 |
| objc2-core-data | 0.2.2 | MIT | https://crates.io/crates/objc2-core-data/0.2.2 |
| objc2-core-foundation | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/objc2-core-foundation/0.3.2 |
| objc2-core-graphics | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/objc2-core-graphics/0.3.2 |
| objc2-core-image | 0.2.2 | MIT | https://crates.io/crates/objc2-core-image/0.2.2 |
| objc2-core-location | 0.2.2 | MIT | https://crates.io/crates/objc2-core-location/0.2.2 |
| objc2-encode | 4.1.0 | MIT | https://crates.io/crates/objc2-encode/4.1.0 |
| objc2-foundation | 0.2.2 | MIT | https://crates.io/crates/objc2-foundation/0.2.2 |
| objc2-foundation | 0.3.2 | MIT | https://crates.io/crates/objc2-foundation/0.3.2 |
| objc2-io-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/objc2-io-kit/0.3.2 |
| objc2-io-surface | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/objc2-io-surface/0.3.2 |
| objc2-link-presentation | 0.2.2 | MIT | https://crates.io/crates/objc2-link-presentation/0.2.2 |
| objc2-metal | 0.2.2 | MIT | https://crates.io/crates/objc2-metal/0.2.2 |
| objc2-metal | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/objc2-metal/0.3.2 |
| objc2-quartz-core | 0.2.2 | MIT | https://crates.io/crates/objc2-quartz-core/0.2.2 |
| objc2-quartz-core | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/objc2-quartz-core/0.3.2 |
| objc2-symbols | 0.2.2 | MIT | https://crates.io/crates/objc2-symbols/0.2.2 |
| objc2-ui-kit | 0.2.2 | MIT | https://crates.io/crates/objc2-ui-kit/0.2.2 |
| objc2-uniform-type-identifiers | 0.2.2 | MIT | https://crates.io/crates/objc2-uniform-type-identifiers/0.2.2 |
| objc2-user-notifications | 0.2.2 | MIT | https://crates.io/crates/objc2-user-notifications/0.2.2 |
| offset-allocator | 0.2.0 | MIT | https://crates.io/crates/offset-allocator/0.2.0 |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | https://crates.io/crates/once_cell/1.21.4 |
| once_cell_polyfill | 1.70.2 | MIT OR Apache-2.0 | https://crates.io/crates/once_cell_polyfill/1.70.2 |
| orbclient | 0.3.55 | MIT | https://crates.io/crates/orbclient/0.3.55 |
| ordered-float | 5.5.1 | MIT | https://crates.io/crates/ordered-float/5.5.1 |
| os_pipe | 1.2.3 | MIT | https://crates.io/crates/os_pipe/1.2.3 |
| owned_ttf_parser | 0.25.1 | Apache-2.0 | https://crates.io/crates/owned_ttf_parser/0.25.1 |
| parking | 2.2.1 | Apache-2.0 OR MIT | https://crates.io/crates/parking/2.2.1 |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 | https://crates.io/crates/parking_lot/0.12.5 |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 | https://crates.io/crates/parking_lot_core/0.9.12 |
| parlance | 0.1.1 | Apache-2.0 OR MIT | https://crates.io/crates/parlance/0.1.1 |
| parley | 0.11.1 | Apache-2.0 OR MIT | https://crates.io/crates/parley/0.11.1 |
| parley_data | 0.11.1 | Apache-2.0 OR MIT | https://crates.io/crates/parley_data/0.11.1 |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 | https://crates.io/crates/percent-encoding/2.3.2 |
| petgraph | 0.8.3 | MIT OR Apache-2.0 | https://crates.io/crates/petgraph/0.8.3 |
| pin-project | 1.2.0 | Apache-2.0 OR MIT | https://crates.io/crates/pin-project/1.2.0 |
| pin-project-internal | 1.2.0 | Apache-2.0 OR MIT | https://crates.io/crates/pin-project-internal/1.2.0 |
| pin-project-lite | 0.2.18 | Apache-2.0 OR MIT | https://crates.io/crates/pin-project-lite/0.2.18 |
| piper | 0.2.5 | MIT OR Apache-2.0 | https://crates.io/crates/piper/0.2.5 |
| pkg-config | 0.3.34 | MIT OR Apache-2.0 | https://crates.io/crates/pkg-config/0.3.34 |
| plain | 0.2.3 | MIT/Apache-2.0 | https://crates.io/crates/plain/0.2.3 |
| png | 0.18.1 | MIT OR Apache-2.0 | https://crates.io/crates/png/0.18.1 |
| polling | 3.11.0 | Apache-2.0 OR MIT | https://crates.io/crates/polling/3.11.0 |
| portable-atomic | 1.15.0 | Apache-2.0 OR MIT | https://crates.io/crates/portable-atomic/1.15.0 |
| portable-atomic-util | 0.2.8 | Apache-2.0 OR MIT | https://crates.io/crates/portable-atomic-util/0.2.8 |
| potential_utf | 0.1.6 | Unicode-3.0 | https://crates.io/crates/potential_utf/0.1.6 |
| presser | 0.3.1 | MIT OR Apache-2.0 | https://crates.io/crates/presser/0.3.1 |
| proc-macro-crate | 3.5.0 | MIT OR Apache-2.0 | https://crates.io/crates/proc-macro-crate/3.5.0 |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | https://crates.io/crates/proc-macro2/1.0.107 |
| profiling | 1.0.18 | MIT OR Apache-2.0 | https://crates.io/crates/profiling/1.0.18 |
| pxfm | 0.1.30 | BSD-3-Clause OR Apache-2.0 | https://crates.io/crates/pxfm/0.1.30 |
| quick-xml | 0.41.0 | MIT | https://crates.io/crates/quick-xml/0.41.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 | https://crates.io/crates/quote/1.0.47 |
| r-efi | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | https://crates.io/crates/r-efi/5.3.0 |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | https://crates.io/crates/r-efi/6.0.0 |
| radium | 0.7.0 | MIT | https://crates.io/crates/radium/0.7.0 |
| radsort | 0.1.1 | MIT OR Apache-2.0 | https://crates.io/crates/radsort/0.1.1 |
| rand | 0.10.4 | MIT OR Apache-2.0 | https://crates.io/crates/rand/0.10.4 |
| rand_core | 0.10.1 | MIT OR Apache-2.0 | https://crates.io/crates/rand_core/0.10.1 |
| rand_distr | 0.6.0 | MIT OR Apache-2.0 | https://crates.io/crates/rand_distr/0.6.0 |
| range-alloc | 0.1.5 | MIT OR Apache-2.0 | https://crates.io/crates/range-alloc/0.1.5 |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib | https://crates.io/crates/raw-window-handle/0.6.2 |
| raw-window-metal | 1.1.0 | MIT OR Apache-2.0 | https://crates.io/crates/raw-window-metal/1.1.0 |
| read-fonts | 0.41.0 | MIT OR Apache-2.0 | https://crates.io/crates/read-fonts/0.41.0 |
| rectangle-pack | 0.4.2 | MIT/Apache-2.0 | https://crates.io/crates/rectangle-pack/0.4.2 |
| redox_syscall | 0.4.1 | MIT | https://crates.io/crates/redox_syscall/0.4.1 |
| redox_syscall | 0.5.18 | MIT | https://crates.io/crates/redox_syscall/0.5.18 |
| redox_syscall | 0.9.5 | MIT | https://crates.io/crates/redox_syscall/0.9.5 |
| regex-automata | 0.4.19 | MIT OR Apache-2.0 | https://crates.io/crates/regex-automata/0.4.19 |
| regex-syntax | 0.8.12 | MIT OR Apache-2.0 | https://crates.io/crates/regex-syntax/0.8.12 |
| renderdoc-sys | 1.1.0 | MIT OR Apache-2.0 | https://crates.io/crates/renderdoc-sys/1.1.0 |
| rodio | 0.22.2 | MIT OR Apache-2.0 | https://crates.io/crates/rodio/0.22.2 |
| ron | 0.12.3 | MIT OR Apache-2.0 | https://crates.io/crates/ron/0.12.3 |
| rustc-hash | 1.1.0 | Apache-2.0/MIT | https://crates.io/crates/rustc-hash/1.1.0 |
| rustc-hash | 2.1.3 | Apache-2.0 OR MIT | https://crates.io/crates/rustc-hash/2.1.3 |
| rustc_version | 0.4.1 | MIT OR Apache-2.0 | https://crates.io/crates/rustc_version/0.4.1 |
| rustix | 0.38.44 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://crates.io/crates/rustix/0.38.44 |
| rustix | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://crates.io/crates/rustix/1.1.6 |
| rustversion | 1.0.23 | MIT OR Apache-2.0 | https://crates.io/crates/rustversion/1.0.23 |
| ruzstd | 0.9.1 | MIT | https://crates.io/crates/ruzstd/0.9.1 |
| same-file | 1.0.6 | Unlicense/MIT | https://crates.io/crates/same-file/1.0.6 |
| scoped-tls | 1.0.1 | MIT/Apache-2.0 | https://crates.io/crates/scoped-tls/1.0.1 |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 | https://crates.io/crates/scopeguard/1.2.0 |
| sctk-adwaita | 0.10.1 | MIT | https://crates.io/crates/sctk-adwaita/0.10.1 |
| semver | 1.0.28 | MIT OR Apache-2.0 | https://crates.io/crates/semver/1.0.28 |
| send_wrapper | 0.6.0 | MIT/Apache-2.0 | https://crates.io/crates/send_wrapper/0.6.0 |
| serde | 1.0.229 | MIT OR Apache-2.0 | https://crates.io/crates/serde/1.0.229 |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | https://crates.io/crates/serde_core/1.0.229 |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | https://crates.io/crates/serde_derive/1.0.229 |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | https://crates.io/crates/serde_json/1.0.154 |
| serde_spanned | 1.1.3 | MIT OR Apache-2.0 | https://crates.io/crates/serde_spanned/1.1.3 |
| sharded-slab | 0.1.7 | MIT | https://crates.io/crates/sharded-slab/0.1.7 |
| shlex | 2.0.1 | MIT OR Apache-2.0 | https://crates.io/crates/shlex/2.0.1 |
| simd-adler32 | 0.3.10 | MIT | https://crates.io/crates/simd-adler32/0.3.10 |
| simd_cesu8 | 1.2.0 | Apache-2.0 OR MIT | https://crates.io/crates/simd_cesu8/1.2.0 |
| simdutf8 | 0.1.5 | MIT OR Apache-2.0 | https://crates.io/crates/simdutf8/0.1.5 |
| skrifa | 0.44.0 | MIT OR Apache-2.0 | https://crates.io/crates/skrifa/0.44.0 |
| slab | 0.4.12 | MIT | https://crates.io/crates/slab/0.4.12 |
| slotmap | 1.1.1 | Zlib | https://crates.io/crates/slotmap/1.1.1 |
| smallvec | 1.16.6 | MIT OR Apache-2.0 | https://crates.io/crates/smallvec/1.16.6 |
| smithay-client-toolkit | 0.19.2 | MIT | https://crates.io/crates/smithay-client-toolkit/0.19.2 |
| smol_str | 0.2.2 | MIT OR Apache-2.0 | https://crates.io/crates/smol_str/0.2.2 |
| spin | 0.12.3 | MIT | https://crates.io/crates/spin/0.12.3 |
| spirv | 0.4.0+sdk-1.4.341.0 | Apache-2.0 | https://crates.io/crates/spirv/0.4.0+sdk-1.4.341.0 |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 | https://crates.io/crates/stable_deref_trait/1.2.1 |
| stackfuture | 0.3.1 | MIT | https://crates.io/crates/stackfuture/0.3.1 |
| static_assertions | 1.1.0 | MIT OR Apache-2.0 | https://crates.io/crates/static_assertions/1.1.0 |
| strict-num | 0.1.1 | MIT | https://crates.io/crates/strict-num/0.1.1 |
| swash | 0.2.10 | Apache-2.0 OR MIT | https://crates.io/crates/swash/0.2.10 |
| syn | 2.0.119 | MIT OR Apache-2.0 | https://crates.io/crates/syn/2.0.119 |
| syn | 3.0.10 | MIT OR Apache-2.0 | https://crates.io/crates/syn/3.0.10 |
| synstructure | 0.14.0 | MIT | https://crates.io/crates/synstructure/0.14.0 |
| sys-locale | 0.3.2 | MIT OR Apache-2.0 | https://crates.io/crates/sys-locale/0.3.2 |
| sysinfo | 0.39.6 | MIT | https://crates.io/crates/sysinfo/0.39.6 |
| taffy | 0.14.0 | MIT | https://crates.io/crates/taffy/0.14.0 |
| tap | 1.0.1 | MIT | https://crates.io/crates/tap/1.0.1 |
| thiserror | 1.0.69 | MIT OR Apache-2.0 | https://crates.io/crates/thiserror/1.0.69 |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | https://crates.io/crates/thiserror/2.0.21 |
| thiserror-impl | 1.0.69 | MIT OR Apache-2.0 | https://crates.io/crates/thiserror-impl/1.0.69 |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 | https://crates.io/crates/thiserror-impl/2.0.21 |
| thread_local | 1.1.10 | MIT OR Apache-2.0 | https://crates.io/crates/thread_local/1.1.10 |
| tiny-skia | 0.11.4 | BSD-3-Clause | https://crates.io/crates/tiny-skia/0.11.4 |
| tiny-skia-path | 0.11.4 | BSD-3-Clause | https://crates.io/crates/tiny-skia-path/0.11.4 |
| tinystr | 0.8.5 | Unicode-3.0 | https://crates.io/crates/tinystr/0.8.5 |
| tinyvec | 1.13.3 | Zlib OR Apache-2.0 OR MIT | https://crates.io/crates/tinyvec/1.13.3 |
| tokio | 1.54.1 | MIT | https://crates.io/crates/tokio/1.54.1 |
| toml | 1.2.2+spec-1.1.0 | MIT OR Apache-2.0 | https://crates.io/crates/toml/1.2.2+spec-1.1.0 |
| toml_datetime | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 | https://crates.io/crates/toml_datetime/1.1.3+spec-1.1.0 |
| toml_edit | 0.25.20+spec-1.1.0 | MIT OR Apache-2.0 | https://crates.io/crates/toml_edit/0.25.20+spec-1.1.0 |
| toml_parser | 1.1.6+spec-1.1.0 | MIT OR Apache-2.0 | https://crates.io/crates/toml_parser/1.1.6+spec-1.1.0 |
| toml_writer | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 | https://crates.io/crates/toml_writer/1.2.0+spec-1.1.0 |
| tracing | 0.1.44 | MIT | https://crates.io/crates/tracing/0.1.44 |
| tracing-attributes | 0.1.31 | MIT | https://crates.io/crates/tracing-attributes/0.1.31 |
| tracing-core | 0.1.36 | MIT | https://crates.io/crates/tracing-core/0.1.36 |
| tracing-log | 0.2.0 | MIT | https://crates.io/crates/tracing-log/0.2.0 |
| tracing-oslog | 0.3.0 | Zlib | https://crates.io/crates/tracing-oslog/0.3.0 |
| tracing-subscriber | 0.3.23 | MIT | https://crates.io/crates/tracing-subscriber/0.3.23 |
| tracing-wasm | 0.2.1 | MIT OR Apache-2.0 | https://crates.io/crates/tracing-wasm/0.2.1 |
| tree_magic_mini | 3.2.2 | MIT | https://crates.io/crates/tree_magic_mini/3.2.2 |
| ttf-parser | 0.25.1 | MIT OR Apache-2.0 | https://crates.io/crates/ttf-parser/0.25.1 |
| twox-hash | 2.1.5 | MIT | https://crates.io/crates/twox-hash/2.1.5 |
| typeid | 1.0.3 | MIT OR Apache-2.0 | https://crates.io/crates/typeid/1.0.3 |
| typewit | 1.15.2 | Zlib | https://crates.io/crates/typewit/1.15.2 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | https://crates.io/crates/unicode-ident/1.0.27 |
| unicode-segmentation | 1.13.3 | MIT OR Apache-2.0 | https://crates.io/crates/unicode-segmentation/1.13.3 |
| unicode-width | 0.2.3 | MIT OR Apache-2.0 | https://crates.io/crates/unicode-width/0.2.3 |
| unicode-xid | 0.2.6 | MIT OR Apache-2.0 | https://crates.io/crates/unicode-xid/0.2.6 |
| unsynn | 0.3.0 | MIT OR Apache-2.0 | https://crates.io/crates/unsynn/0.3.0 |
| utf8_iter | 1.1.0 | Apache-2.0 OR MIT | https://crates.io/crates/utf8_iter/1.1.0 |
| utf8parse | 0.2.2 | Apache-2.0 OR MIT | https://crates.io/crates/utf8parse/0.2.2 |
| utf_types | 1.0.0 | Apache-2.0 OR MIT | https://crates.io/crates/utf_types/1.0.0 |
| uuid | 1.29.3 | Apache-2.0 OR MIT | https://crates.io/crates/uuid/1.29.3 |
| valuable | 0.1.1 | MIT | https://crates.io/crates/valuable/0.1.1 |
| variadics_please | 2.0.0 | MIT OR Apache-2.0 | https://crates.io/crates/variadics_please/2.0.0 |
| vec_map | 0.8.2 | MIT/Apache-2.0 | https://crates.io/crates/vec_map/0.8.2 |
| version_check | 0.9.5 | MIT/Apache-2.0 | https://crates.io/crates/version_check/0.9.5 |
| walkdir | 2.5.1 | Unlicense/MIT | https://crates.io/crates/walkdir/2.5.1 |
| wasip2 | 1.0.4+wasi-0.2.12 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://crates.io/crates/wasip2/1.0.4+wasi-0.2.12 |
| wasm-bindgen | 0.2.130 | MIT OR Apache-2.0 | https://crates.io/crates/wasm-bindgen/0.2.130 |
| wasm-bindgen-futures | 0.4.80 | MIT OR Apache-2.0 | https://crates.io/crates/wasm-bindgen-futures/0.4.80 |
| wasm-bindgen-macro | 0.2.130 | MIT OR Apache-2.0 | https://crates.io/crates/wasm-bindgen-macro/0.2.130 |
| wasm-bindgen-macro-support | 0.2.130 | MIT OR Apache-2.0 | https://crates.io/crates/wasm-bindgen-macro-support/0.2.130 |
| wasm-bindgen-shared | 0.2.130 | MIT OR Apache-2.0 | https://crates.io/crates/wasm-bindgen-shared/0.2.130 |
| wayland-backend | 0.3.17 | MIT | https://crates.io/crates/wayland-backend/0.3.17 |
| wayland-client | 0.31.15 | MIT | https://crates.io/crates/wayland-client/0.31.15 |
| wayland-csd-frame | 0.3.0 | MIT | https://crates.io/crates/wayland-csd-frame/0.3.0 |
| wayland-cursor | 0.31.14 | MIT | https://crates.io/crates/wayland-cursor/0.31.14 |
| wayland-protocols | 0.32.13 | MIT | https://crates.io/crates/wayland-protocols/0.32.13 |
| wayland-protocols-plasma | 0.3.12 | MIT | https://crates.io/crates/wayland-protocols-plasma/0.3.12 |
| wayland-protocols-wlr | 0.3.12 | MIT | https://crates.io/crates/wayland-protocols-wlr/0.3.12 |
| wayland-scanner | 0.31.11 | MIT | https://crates.io/crates/wayland-scanner/0.31.11 |
| wayland-sys | 0.31.11 | MIT | https://crates.io/crates/wayland-sys/0.31.11 |
| weak-table | 0.4.0 | MIT | https://crates.io/crates/weak-table/0.4.0 |
| web-sys | 0.3.107 | MIT OR Apache-2.0 | https://crates.io/crates/web-sys/0.3.107 |
| web-task | 1.1.3 | MIT OR Apache-2.0 | https://crates.io/crates/web-task/1.1.3 |
| web-time | 1.1.0 | MIT OR Apache-2.0 | https://crates.io/crates/web-time/1.1.0 |
| wesl | 0.6.0 | MIT OR Apache-2.0 | https://crates.io/crates/wesl/0.6.0 |
| wesl-core | 0.1.0 | MIT OR Apache-2.0 | https://crates.io/crates/wesl-core/0.1.0 |
| wesl-macros | 0.6.0 | MIT OR Apache-2.0 | https://crates.io/crates/wesl-macros/0.6.0 |
| wgpu | 30.0.2 | MIT OR Apache-2.0 | https://crates.io/crates/wgpu/30.0.2 |
| wgpu-core | 30.0.2 | MIT OR Apache-2.0 | https://crates.io/crates/wgpu-core/30.0.2 |
| wgpu-core-deps-apple | 30.0.2 | MIT OR Apache-2.0 | https://crates.io/crates/wgpu-core-deps-apple/30.0.2 |
| wgpu-core-deps-wasm | 30.0.2 | MIT OR Apache-2.0 | https://crates.io/crates/wgpu-core-deps-wasm/30.0.2 |
| wgpu-core-deps-windows-linux-android | 30.0.2 | MIT OR Apache-2.0 | https://crates.io/crates/wgpu-core-deps-windows-linux-android/30.0.2 |
| wgpu-hal | 30.0.2 | MIT OR Apache-2.0 | https://crates.io/crates/wgpu-hal/30.0.2 |
| wgpu-naga-bridge | 30.0.2 | MIT OR Apache-2.0 | https://crates.io/crates/wgpu-naga-bridge/30.0.2 |
| wgpu-types | 30.0.2 | MIT OR Apache-2.0 | https://crates.io/crates/wgpu-types/30.0.2 |
| wgsl-parse | 0.6.0 | MIT OR Apache-2.0 | https://crates.io/crates/wgsl-parse/0.6.0 |
| wgsl-types | 0.6.0 | MIT OR Apache-2.0 | https://crates.io/crates/wgsl-types/0.6.0 |
| winapi | 0.3.9 | MIT/Apache-2.0 | https://crates.io/crates/winapi/0.3.9 |
| winapi-i686-pc-windows-gnu | 0.4.0 | MIT/Apache-2.0 | https://crates.io/crates/winapi-i686-pc-windows-gnu/0.4.0 |
| winapi-util | 0.1.11 | Unlicense OR MIT | https://crates.io/crates/winapi-util/0.1.11 |
| winapi-x86_64-pc-windows-gnu | 0.4.0 | MIT/Apache-2.0 | https://crates.io/crates/winapi-x86_64-pc-windows-gnu/0.4.0 |
| windows | 0.62.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows/0.62.2 |
| windows-collections | 0.3.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows-collections/0.3.2 |
| windows-core | 0.62.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows-core/0.62.2 |
| windows-future | 0.3.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows-future/0.3.2 |
| windows-implement | 0.60.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows-implement/0.60.2 |
| windows-interface | 0.59.3 | MIT OR Apache-2.0 | https://crates.io/crates/windows-interface/0.59.3 |
| windows-link | 0.2.1 | MIT OR Apache-2.0 | https://crates.io/crates/windows-link/0.2.1 |
| windows-numerics | 0.3.1 | MIT OR Apache-2.0 | https://crates.io/crates/windows-numerics/0.3.1 |
| windows-result | 0.4.1 | MIT OR Apache-2.0 | https://crates.io/crates/windows-result/0.4.1 |
| windows-strings | 0.5.1 | MIT OR Apache-2.0 | https://crates.io/crates/windows-strings/0.5.1 |
| windows-sys | 0.45.0 | MIT OR Apache-2.0 | https://crates.io/crates/windows-sys/0.45.0 |
| windows-sys | 0.52.0 | MIT OR Apache-2.0 | https://crates.io/crates/windows-sys/0.52.0 |
| windows-sys | 0.59.0 | MIT OR Apache-2.0 | https://crates.io/crates/windows-sys/0.59.0 |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows-sys/0.61.2 |
| windows-targets | 0.42.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows-targets/0.42.2 |
| windows-targets | 0.52.6 | MIT OR Apache-2.0 | https://crates.io/crates/windows-targets/0.52.6 |
| windows-threading | 0.2.1 | MIT OR Apache-2.0 | https://crates.io/crates/windows-threading/0.2.1 |
| windows_aarch64_gnullvm | 0.42.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows_aarch64_gnullvm/0.42.2 |
| windows_aarch64_gnullvm | 0.52.6 | MIT OR Apache-2.0 | https://crates.io/crates/windows_aarch64_gnullvm/0.52.6 |
| windows_aarch64_msvc | 0.42.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows_aarch64_msvc/0.42.2 |
| windows_aarch64_msvc | 0.52.6 | MIT OR Apache-2.0 | https://crates.io/crates/windows_aarch64_msvc/0.52.6 |
| windows_i686_gnu | 0.42.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows_i686_gnu/0.42.2 |
| windows_i686_gnu | 0.52.6 | MIT OR Apache-2.0 | https://crates.io/crates/windows_i686_gnu/0.52.6 |
| windows_i686_gnullvm | 0.52.6 | MIT OR Apache-2.0 | https://crates.io/crates/windows_i686_gnullvm/0.52.6 |
| windows_i686_msvc | 0.42.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows_i686_msvc/0.42.2 |
| windows_i686_msvc | 0.52.6 | MIT OR Apache-2.0 | https://crates.io/crates/windows_i686_msvc/0.52.6 |
| windows_x86_64_gnu | 0.42.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows_x86_64_gnu/0.42.2 |
| windows_x86_64_gnu | 0.52.6 | MIT OR Apache-2.0 | https://crates.io/crates/windows_x86_64_gnu/0.52.6 |
| windows_x86_64_gnullvm | 0.42.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows_x86_64_gnullvm/0.42.2 |
| windows_x86_64_gnullvm | 0.52.6 | MIT OR Apache-2.0 | https://crates.io/crates/windows_x86_64_gnullvm/0.52.6 |
| windows_x86_64_msvc | 0.42.2 | MIT OR Apache-2.0 | https://crates.io/crates/windows_x86_64_msvc/0.42.2 |
| windows_x86_64_msvc | 0.52.6 | MIT OR Apache-2.0 | https://crates.io/crates/windows_x86_64_msvc/0.52.6 |
| winit | 0.30.13 | Apache-2.0 | https://crates.io/crates/winit/0.30.13 |
| winnow | 1.0.5 | MIT | https://crates.io/crates/winnow/1.0.5 |
| wit-bindgen | 0.57.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://crates.io/crates/wit-bindgen/0.57.1 |
| wl-clipboard-rs | 0.9.5 | MIT OR Apache-2.0 | https://crates.io/crates/wl-clipboard-rs/0.9.5 |
| writeable | 0.6.4 | Unicode-3.0 | https://crates.io/crates/writeable/0.6.4 |
| wyz | 0.5.1 | MIT | https://crates.io/crates/wyz/0.5.1 |
| x11-dl | 2.21.0 | MIT | https://crates.io/crates/x11-dl/2.21.0 |
| x11rb | 0.13.2 | MIT OR Apache-2.0 | https://crates.io/crates/x11rb/0.13.2 |
| x11rb-protocol | 0.13.2 | MIT OR Apache-2.0 | https://crates.io/crates/x11rb-protocol/0.13.2 |
| xcursor | 0.3.11 | MIT | https://crates.io/crates/xcursor/0.3.11 |
| xkbcommon-dl | 0.4.2 | MIT | https://crates.io/crates/xkbcommon-dl/0.4.2 |
| xkeysym | 0.2.1 | MIT OR Apache-2.0 OR Zlib | https://crates.io/crates/xkeysym/0.2.1 |
| xml-rs | 0.8.29 | MIT | https://crates.io/crates/xml-rs/0.8.29 |
| yazi | 0.2.2 | Apache-2.0 OR MIT | https://crates.io/crates/yazi/0.2.2 |
| yoke | 0.8.4 | Unicode-3.0 | https://crates.io/crates/yoke/0.8.4 |
| yoke-derive | 0.8.4 | Unicode-3.0 | https://crates.io/crates/yoke-derive/0.8.4 |
| zeno | 0.3.3 | Apache-2.0 OR MIT | https://crates.io/crates/zeno/0.3.3 |
| zerocopy | 0.8.64 | BSD-2-Clause OR Apache-2.0 OR MIT | https://crates.io/crates/zerocopy/0.8.64 |
| zerocopy-derive | 0.8.64 | BSD-2-Clause OR Apache-2.0 OR MIT | https://crates.io/crates/zerocopy-derive/0.8.64 |
| zerofrom | 0.1.8 | Unicode-3.0 | https://crates.io/crates/zerofrom/0.1.8 |
| zerofrom-derive | 0.1.8 | Unicode-3.0 | https://crates.io/crates/zerofrom-derive/0.1.8 |
| zerotrie | 0.2.5 | Unicode-3.0 | https://crates.io/crates/zerotrie/0.2.5 |
| zerovec | 0.11.9 | Unicode-3.0 | https://crates.io/crates/zerovec/0.11.9 |
| zerovec-derive | 0.11.7 | Unicode-3.0 | https://crates.io/crates/zerovec-derive/0.11.7 |
| zlib-rs | 0.6.8 | Zlib | https://crates.io/crates/zlib-rs/0.6.8 |
| zmij | 1.0.23 | MIT | https://crates.io/crates/zmij/1.0.23 |
| zune-core | 0.5.3 | MIT OR Apache-2.0 OR Zlib | https://crates.io/crates/zune-core/0.5.3 |
| zune-jpeg | 0.5.15 | MIT OR Apache-2.0 OR Zlib | https://crates.io/crates/zune-jpeg/0.5.15 |

## Inventaire des actifs du manifeste

Relevé de `assets/manifest.json` ; voir aussi `assets/REGISTRE.md` pour auteurs, dates, modifications et empreintes. Les captures mixtes et LicenseRef exigent une vérification par actif ; un statut approved ne prouve pas les droits de tous les éléments de l’image. Les fichiers facultatifs du catalogue ambientCG ne sont pas inclus dans le décompte ci-dessous.

| Chemin | Licence déclarée | Source | Attribution |
|---|---|---|---|
| assets/REGISTRE.md | LicenseRef-FlightGlider-ProjectDoc | local:AstroQuestStudio/flight-glider | — |
| assets/aircraft/ash31/aircraft.toml | LicenseRef-FlightGlider-Code | local:Aircraft-SDK | — |
| assets/aircraft/ask21/aircraft.toml | LicenseRef-FlightGlider-Code | local:Aircraft-SDK | — |
| assets/aircraft/asw20/aircraft.toml | LicenseRef-FlightGlider-Code | local:Aircraft-SDK | — |
| assets/aircraft/dg101g/aircraft.toml | LicenseRef-FlightGlider-Code | local:Aircraft-SDK | — |
| assets/aircraft/discus2c/aircraft.toml | LicenseRef-FlightGlider-Code | local:Aircraft-SDK | — |
| assets/aircraft/dr400_180r/aircraft.toml | LicenseRef-FlightGlider-Code | local:Aircraft-SDK | — |
| assets/carte/aerodromes.csv | CC0-1.0 | https://davidmegginson.github.io/ourairports-data/airports.csv | Data derived from OurAirports (Public Domain) |
| assets/carte/france_contour.txt | Etalab-2.0 | https://github.com/gregoiredavid/france-geojson/blob/5d34ee6d0140c29f785fdb047d9329f1aab58833/metropole.geojson | Contient des informations publiques IGN Admin Express 2018 via gregoiredavid/france-geojson (Licence Ouverte Etalab, README/composer.json vérifiés) |
| assets/carte/pistes_fr.csv | CC0-1.0 | https://davidmegginson.github.io/ourairports-data/runways.csv | Data derived from OurAirports (Public Domain) |
| assets/fonts/Barlow-Bold.ttf | OFL-1.1 | https://github.com/google/fonts/tree/main/ofl/barlow | Barlow Font Family — Copyright 2017 The Barlow Project Authors (SIL OFL 1.1) |
| assets/fonts/Barlow-Medium.ttf | OFL-1.1 | https://github.com/google/fonts/tree/main/ofl/barlow | Barlow Font Family — Copyright 2017 The Barlow Project Authors (SIL OFL 1.1) |
| assets/fonts/Barlow-Regular.ttf | OFL-1.1 | https://github.com/google/fonts/tree/main/ofl/barlow | Barlow Font Family — Copyright 2017 The Barlow Project Authors (SIL OFL 1.1) |
| assets/fonts/Barlow-SemiBold.ttf | OFL-1.1 | https://github.com/google/fonts/tree/main/ofl/barlow | Barlow Font Family — Copyright 2017 The Barlow Project Authors (SIL OFL 1.1) |
| assets/fonts/BarlowCondensed-SemiBold.ttf | OFL-1.1 | https://github.com/google/fonts/tree/main/ofl/barlow | Barlow Font Family — Copyright 2017 The Barlow Project Authors (SIL OFL 1.1) |
| assets/fonts/OFL-Barlow.txt | OFL-1.1 | https://github.com/google/fonts/tree/main/ofl/barlow | Barlow Font Family — Copyright 2017 The Barlow Project Authors (SIL OFL 1.1) |
| assets/manifest.json | LicenseRef-FlightGlider-ProjectDoc | local:AstroQuestStudio/flight-glider | — |
| assets/menu/logo.png | CC0-1.0 | local:tools/gen_cc0_textures.py | Logo Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/menu/scene1.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene10.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene11.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene12.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene13.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene14.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene15.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene2.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene3.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene4.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene5.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene6.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene7.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene8.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene9.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene_alpes.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/menu/scene_corbas_pro.jpg | LicenseRef-Capture-IGN-Mixed | local:fg-rendu --capture | Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0) |
| assets/models/arbres/chene_lod0.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/chene_lod1.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/chene_lod2.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/epicea_lod0.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/epicea_lod1.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/epicea_lod2.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/erable_lod0.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/erable_lod1.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/erable_lod2.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/hetre_lod0.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/hetre_lod1.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/hetre_lod2.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/peuplier_lod0.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/peuplier_lod1.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/peuplier_lod2.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/pin_sylvestre_lod0.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/pin_sylvestre_lod1.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/pin_sylvestre_lod2.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/sapin_lod0.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/sapin_lod1.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/arbres/sapin_lod2.glb | LicenseRef-FlightGlider-Code | local:tools/blender/arbres.py | — |
| assets/models/cockpit.glb | LicenseRef-FlightGlider-Code | local:tools/blender/cockpit.py | — |
| assets/models/cockpit/57mm_compass.ac | GPL-2.0-or-later | https://github.com/viktorradnai/flightgear-ask21/tree/fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6/Models/Interior/Panel/Instruments/ | Schleicher ASK 21 (FlightGear) — Viktor Radnai, Heiko Schulz, Detlef Faber, Thomas Polzer, Benedikt Wolf, Gilberto Agostinho & contributors (GPL-2.0-or-later) |
| assets/models/cockpit/ball.ac | GPL-2.0-or-later | https://github.com/viktorradnai/flightgear-ask21/tree/fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6/Models/Interior/Panel/Instruments/ | Schleicher ASK 21 (FlightGear) — Viktor Radnai, Heiko Schulz, Detlef Faber, Thomas Polzer, Benedikt Wolf, Gilberto Agostinho & contributors (GPL-2.0-or-later) |
| assets/models/cockpit/interior.ac | GPL-2.0-or-later | https://github.com/viktorradnai/flightgear-ask21/tree/fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6/Models/Interior/interior.ac | Schleicher ASK 21 (FlightGear) — Viktor Radnai, Heiko Schulz, Detlef Faber, Thomas Polzer, Benedikt Wolf, Gilberto Agostinho & contributors (GPL-2.0-or-later) |
| assets/models/cockpit/panelF.ac | GPL-2.0-or-later | https://github.com/viktorradnai/flightgear-ask21/tree/fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6/Models/Interior/Panel/panelF.ac | Schleicher ASK 21 (FlightGear) — Viktor Radnai, Heiko Schulz, Detlef Faber, Thomas Polzer, Benedikt Wolf, Gilberto Agostinho & contributors (GPL-2.0-or-later) |
| assets/models/cockpit/pilots.ac | GPL-2.0-or-later | https://github.com/viktorradnai/flightgear-ask21/tree/fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6/Models/Interior/Pilots/pilots.ac | Schleicher ASK 21 (FlightGear) — Viktor Radnai, Heiko Schulz, Detlef Faber, Thomas Polzer, Benedikt Wolf, Gilberto Agostinho & contributors (GPL-2.0-or-later) |
| assets/models/cockpit/winter-4110.ac | GPL-2.0-or-later | https://github.com/viktorradnai/flightgear-ask21/tree/fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6/Models/Interior/Panel/Instruments/ | Schleicher ASK 21 (FlightGear) — Viktor Radnai, Heiko Schulz, Detlef Faber, Thomas Polzer, Benedikt Wolf, Gilberto Agostinho & contributors (GPL-2.0-or-later) |
| assets/models/cockpit/winter-asi-6221.ac | GPL-2.0-or-later | https://github.com/viktorradnai/flightgear-ask21/tree/fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6/Models/Interior/Panel/Instruments/ | Schleicher ASK 21 (FlightGear) — Viktor Radnai, Heiko Schulz, Detlef Faber, Thomas Polzer, Benedikt Wolf, Gilberto Agostinho & contributors (GPL-2.0-or-later) |
| assets/models/cockpit/winter-vario-5stv5.ac | GPL-2.0-or-later | https://github.com/viktorradnai/flightgear-ask21/tree/fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6/Models/Interior/Panel/Instruments/ | Schleicher ASK 21 (FlightGear) — Viktor Radnai, Heiko Schulz, Detlef Faber, Thomas Polzer, Benedikt Wolf, Gilberto Agostinho & contributors (GPL-2.0-or-later) |
| assets/models/cockpit/wool-thread.ac | GPL-2.0-or-later | https://github.com/viktorradnai/flightgear-ask21/tree/fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6/Models/Interior/Panel/Instruments/ | Schleicher ASK 21 (FlightGear) — Viktor Radnai, Heiko Schulz, Detlef Faber, Thomas Polzer, Benedikt Wolf, Gilberto Agostinho & contributors (GPL-2.0-or-later) |
| assets/models/pilote.glb | LicenseRef-FlightGlider-Code | local:tools/blender/pilote.py | — |
| assets/models/planeurs/ash31mi.glb | CC0-1.0 | local:tools/blender/build_fleet_glb.py | Flotte paramétrique Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/models/planeurs/ask21.ac | GPL-2.0-or-later | https://github.com/viktorradnai/flightgear-ask21/tree/fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6/Models/ask21.ac | Schleicher ASK 21 (FlightGear) — Viktor Radnai, Heiko Schulz, Detlef Faber, Thomas Polzer, Benedikt Wolf, Gilberto Agostinho & contributors (GPL-2.0-or-later) |
| assets/models/planeurs/asw20.glb | CC0-1.0 | local:tools/blender/build_fleet_glb.py | Flotte paramétrique Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/models/planeurs/dg101g.glb | CC0-1.0 | local:tools/blender/build_fleet_glb.py | Flotte paramétrique Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/models/planeurs/discus2c.glb | CC0-1.0 | local:tools/blender/build_fleet_glb.py | Flotte paramétrique Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/models/remorqueur/dr400_180r.glb | CC0-1.0 | local:tools/blender/build_fleet_glb.py | Flotte paramétrique Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/textures/carbon_weave.jpg | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/compass_rose.png | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/dial_alt.png | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/dial_asi.png | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/dial_compass.png | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/dial_slip.png | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/dial_vario.png | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/facades/enduit_color.jpg | CC0-1.0 | https://ambientcg.com/view?id=PaintedPlaster017 | Texture PaintedPlaster017 by ambientCG (CC0 1.0 Universal) |
| assets/textures/facades/enduit_normal.jpg | CC0-1.0 | https://ambientcg.com/view?id=PaintedPlaster017 | Texture PaintedPlaster017 by ambientCG (CC0 1.0 Universal) |
| assets/textures/facades/enduit_rugosite.jpg | CC0-1.0 | https://ambientcg.com/view?id=PaintedPlaster017 | Texture PaintedPlaster017 by ambientCG (CC0 1.0 Universal) |
| assets/textures/facades/tuiles_color.jpg | CC0-1.0 | https://ambientcg.com/view?id=RoofingTiles013A | Texture RoofingTiles013A by ambientCG (CC0 1.0 Universal) |
| assets/textures/facades/tuiles_normal.jpg | CC0-1.0 | https://ambientcg.com/view?id=RoofingTiles013A | Texture RoofingTiles013A by ambientCG (CC0 1.0 Universal) |
| assets/textures/facades/tuiles_rugosite.jpg | CC0-1.0 | https://ambientcg.com/view?id=RoofingTiles013A | Texture RoofingTiles013A by ambientCG (CC0 1.0 Universal) |
| assets/textures/gen/champ_ble_sillons.jpg | CC0-1.0 | local:tools/gen_cc0_textures.py | Textures procédurales Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/textures/gen/cirrus_clouds.jpg | CC0-1.0 | local:tools/gen_cc0_textures.py | Textures procédurales Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/textures/gen/cockpit_carbone_tableau.jpg | CC0-1.0 | local:tools/gen_cc0_textures.py | Textures procédurales Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/textures/gen/foret_coniferes_canopee.jpg | CC0-1.0 | local:tools/gen_cc0_textures.py | Textures procédurales Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/textures/gen/foret_feuillus_canopee.jpg | CC0-1.0 | local:tools/gen_cc0_textures.py | Textures procédurales Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/textures/gen/manche_a_air.jpg | CC0-1.0 | local:tools/gen_cc0_textures.py | Textures procédurales Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/textures/gen/neige_glacier_alpes.jpg | CC0-1.0 | local:tools/gen_cc0_textures.py | Textures procédurales Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/textures/gen/piste_asphalte_marquage.jpg | CC0-1.0 | local:tools/gen_cc0_textures.py | Textures procédurales Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/textures/gen/roche_falaise_alpes.jpg | CC0-1.0 | local:tools/gen_cc0_textures.py | Textures procédurales Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/textures/gen/toit_canal_fr.jpg | CC0-1.0 | local:tools/gen_cc0_textures.py | Textures procédurales Flight Glider (CC0 1.0 Universal · AstroQuestStudio) |
| assets/textures/manifeste-ambientcg.json | LicenseRef-FlightGlider-ProjectDoc | local:assets/textures/manifeste-ambientcg.json | — |
| assets/textures/scratches_normal.png | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/scratches_roughness.png | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/scratches_roughness_carbon.png | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/scratches_roughness_panel.png | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/screen_main.png | LicenseRef-FlightGlider-Code | local:tools/blender/textures.py | — |
| assets/textures/sol/asphalte_color.jpg | CC0-1.0 | https://ambientcg.com/view?id=Asphalt031 | Texture Asphalt031 by ambientCG (CC0 1.0 Universal) |
| assets/textures/sol/asphalte_normal.jpg | CC0-1.0 | https://ambientcg.com/view?id=Asphalt031 | Texture Asphalt031 by ambientCG (CC0 1.0 Universal) |
| assets/textures/sol/herbe_color.jpg | CC0-1.0 | https://ambientcg.com/view?id=Grass004 | Texture Grass004 by ambientCG (CC0 1.0 Universal) |
| assets/textures/sol/herbe_normal.jpg | CC0-1.0 | https://ambientcg.com/view?id=Grass004 | Texture Grass004 by ambientCG (CC0 1.0 Universal) |
| assets/textures/sol/terre_color.jpg | CC0-1.0 | https://ambientcg.com/view?id=Ground037 | Texture Ground037 by ambientCG (CC0 1.0 Universal) |
| assets/textures/sol/terre_normal.jpg | CC0-1.0 | https://ambientcg.com/view?id=Ground037 | Texture Ground037 by ambientCG (CC0 1.0 Universal) |
| assets/textures/stats-textures.json | LicenseRef-FlightGlider-ProjectDoc | local:assets/textures/stats-textures.json | — |

Décision du projet : les nouveaux actifs originaux générés sont proposés sous CC-BY-4.0, attribution Mathis / AstroQuestStudio ; cette décision ne modifie pas les droits des éléments tiers ni les dédicaces CC0 déjà publiées. Le registre et le manifeste doivent être harmonisés actif par actif avant toute distribution.
