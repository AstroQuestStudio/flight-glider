# Banc de référence NG-09 — Mesures réelles (`--release`)

Généré le 2026-12-07 19:46 UTC sur `Lenovo-X1` (Windows 11, `AMD64`).
Toute valeur ci-dessous provient directement des exécutions de `target/release/fg-rendu.exe` (sans extrapolation ni promesse de cadence).

## Configuration matérielle mesurée
- Adaptateur GPU : `Intel(R) Iris(R) Xe Graphics` (`IntegratedGpu`, backend `Vulkan`, pilote `101.7026`)
- Graine commune : `20261207` · Résolution : `1280×720`

## Synthèse des scénarios

| Scénario | Froid/Chaud | Préparation (ms) | Terrain prêt (ms) | Moyenne (ms / i/s) | 1 % min (i/s) | p50 (ms) | p95 (ms) | p99 (ms) | Max (ms) | RAM RSS / Pic (MiB) | Actifs Img+Mesh (MiB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `corbas-sol-froid` | `cold` | 711 | 15111 | 10.13 ms (98.7 i/s) | 38.0 | 9.69 | 12.19 | 22.14 | 38.79 | 2258 / 2373 | 24.0 + 10.1 |
| `corbas-sol-chaud` | `warm` | 604 | 16565 | 10.51 ms (95.2 i/s) | 43.5 | 10.17 | 12.50 | 21.56 | 25.64 | 2269 / 2315 | 24.0 + 10.1 |
| `corbas-vol-eleve` | `cold` | 599 | 16541 | 16.96 ms (59.0 i/s) | 35.5 | 16.45 | 22.57 | 26.32 | 29.55 | 2802 / 2902 | 24.0 + 10.1 |
| `proc-vol-leger` | `cold` | 4 | 2491 | 7.45 ms (134.2 i/s) | 41.1 | 7.13 | 9.38 | 16.99 | 50.83 | 1497 / 1545 | 24.0 + 10.1 |

## Détail CPU / GPU par scénario

### `corbas-sol-froid` (`data/mnt`, `ask21`, qualité `moyen`, AA `smaa-haut`)
- Images mesurées : 791 en 8.0 s · Entités monde : 2160 · Morceaux terrain : 228
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (19.703 ms), `sky::update (nuages)` (0.407 ms), `terrain::stream_terrain` (0.195 ms), `main::advance_sim` (0.173 ms), `bati_view::update` (0.158 ms)
- Top passes encodage CPU rendu : `render/main_transparent_pass_3d/elapsed_cpu` (0.135 ms), `render/bloom/elapsed_cpu` (0.088 ms), `render/main_opaque_pass_3d/elapsed_cpu` (0.076 ms), `render/smaa/elapsed_cpu` (0.042 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (3.626 ms), `render/main_transparent_pass_3d/elapsed_gpu` (2.710 ms), `render/bloom/elapsed_gpu` (0.915 ms), `render/smaa/elapsed_gpu` (0.494 ms), `render/tonemapping/elapsed_gpu` (0.343 ms)

### `corbas-sol-chaud` (`data/mnt`, `ask21`, qualité `moyen`, AA `smaa-haut`)
- Images mesurées : 763 en 8.0 s · Entités monde : 2156 · Morceaux terrain : 228
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (21.198 ms), `sky::update (nuages)` (0.407 ms), `terrain::stream_terrain` (0.189 ms), `main::advance_sim` (0.184 ms), `bati_view::update` (0.163 ms)
- Top passes encodage CPU rendu : `render/main_transparent_pass_3d/elapsed_cpu` (0.153 ms), `render/bloom/elapsed_cpu` (0.100 ms), `render/main_opaque_pass_3d/elapsed_cpu` (0.085 ms), `render/smaa/elapsed_cpu` (0.050 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (3.923 ms), `render/main_transparent_pass_3d/elapsed_gpu` (2.829 ms), `render/bloom/elapsed_gpu` (0.963 ms), `render/smaa/elapsed_gpu` (0.552 ms), `render/tonemapping/elapsed_gpu` (0.359 ms)

### `corbas-vol-eleve` (`data/mnt`, `ask21`, qualité `eleve`, AA `taa`)
- Images mesurées : 473 en 8.0 s · Entités monde : 2442 · Morceaux terrain : 228
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (36.342 ms), `sky::update (nuages)` (0.445 ms), `terrain::stream_terrain` (0.339 ms), `bati_view::update` (0.264 ms), `trees_view::update` (0.159 ms)
- Top passes encodage CPU rendu : `render/main_transparent_pass_3d/elapsed_cpu` (0.250 ms), `render/bloom/elapsed_cpu` (0.095 ms), `render/per_view_shadow_pass/elapsed_cpu` (0.078 ms), `render/early prepass/elapsed_cpu` (0.077 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (3.259 ms), `render/main_transparent_pass_3d/elapsed_gpu` (2.908 ms), `render/per_view_shadow_pass/elapsed_gpu` (2.146 ms), `render/early prepass/elapsed_gpu` (1.566 ms), `render/taa/elapsed_gpu` (1.025 ms)

### `proc-vol-leger` (`defaut`, `ask21`, qualité `leger`, AA `smaa-moyen`)
- Images mesurées : 1074 en 8.0 s · Entités monde : 2981 · Morceaux terrain : 228
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (0.423 ms), `sky::update (nuages)` (0.322 ms), `main::advance_sim` (0.107 ms), `terrain::stream_terrain` (0.078 ms), `hud::update` (0.036 ms)
- Top passes encodage CPU rendu : `render/bloom/elapsed_cpu` (0.081 ms), `render/smaa/elapsed_cpu` (0.038 ms), `render/clustering/elapsed_cpu` (0.036 ms), `render/main_opaque_pass_3d/elapsed_cpu` (0.032 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (4.371 ms), `render/bloom/elapsed_gpu` (0.957 ms), `render/smaa/elapsed_gpu` (0.490 ms), `render/tonemapping/elapsed_gpu` (0.363 ms), `render/clustering/elapsed_gpu` (0.184 ms)
