# Modules de Bevy corrigés pour Flight Glider

`bevy_pbr/` est la version 0.20.1 publiée sur crates.io (licences MIT ou Apache-2.0, fichiers `LICENSE-*` conservés),
branchée par `[patch.crates-io]` dans le `Cargo.toml` racine. Les passages modifiés sont commentés « Flight Glider ».

| Fichier | Changement | Pourquoi |
|---|---|---|
| `src/cluster/gpu.rs` | La liste des lectures « en attente » est supprimée | Elle gagnait une entrée à chaque image et n'était jamais vidée (mesuré dans le jeu ; PR Bevy n° 26588) |
| `src/cluster/gpu.rs`, `mod.rs` | Sans lampe, sonde ni décalque : tampons vides posés une fois, aucune passe | En vol, les tampons étaient recréés et réécrits à chaque image pour rien |
| `src/render/pbr_fragment.wesl` | Anticrénelage des reflets | Les reflets nets scintillent sur les surfaces courbes et les arêtes |

Retirés de la copie, car aucune fonction activée ne les lit : `stbn.ktx2`, `ltc.ktx2`, `dfg.ktx2`,
`meshlet_preview.png`, et le `Cargo.lock` du paquet. Activer `bluenoise_texture`, `area_light_luts` ou `dfg_lut` oblige à
les reprendre.

**Mettre Bevy à jour** : recopier le nouveau `bevy_pbr`, reporter les trois passages, ou retirer le `[patch]` si Bevy les
a corrigés de son côté.
