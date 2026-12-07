# Banc de référence NG-09 — Mesures réelles (`--release`)

Généré le 2026-12-07 23:14 UTC sur `Lenovo-X1` (Windows 11, `AMD64`).
Toute valeur ci-dessous provient directement des exécutions de `target/release/fg-rendu.exe` (sans extrapolation ni promesse de cadence).

## Configuration matérielle mesurée
- Adaptateur GPU : `Intel(R) Iris(R) Xe Graphics` (`IntegratedGpu`, backend `Vulkan`, pilote `101.7026`)
- Graine commune : `20261207` · Résolution : `1280×720`

## Synthèse des scénarios

| Scénario | Froid/Chaud | Préparation (ms) | Terrain prêt (ms) | Moyenne (ms / i/s) | 1 % min (i/s) | p50 (ms) | p95 (ms) | p99 (ms) | Max (ms) | RAM RSS / Pic (MiB) | Actifs Img+Mesh (MiB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `corbas-sol-froid` | `cold` | 720 | 15850 | 10.13 ms (98.8 i/s) | 33.0 | 9.70 | 11.82 | 20.77 | 68.03 | 2267 / 2315 | 24.0 + 10.0 |
| `corbas-sol-chaud` | `warm` | 610 | 15587 | 10.11 ms (98.9 i/s) | 34.6 | 9.65 | 11.80 | 21.79 | 44.58 | 2254 / 2317 | 24.0 + 10.0 |
| `corbas-vol-eleve` | `cold` | 616 | 15926 | 15.74 ms (63.5 i/s) | 37.2 | 15.60 | 17.89 | 24.94 | 28.79 | 2835 / 2862 | 24.0 + 10.0 |
| `proc-vol-leger` | `cold` | 3 | 2485 | 7.04 ms (142.1 i/s) | 44.9 | 6.77 | 8.42 | 16.25 | 51.97 | 1486 / 1513 | 24.0 + 10.0 |

## Détail CPU / GPU par scénario

### `corbas-sol-froid` (`data/mnt`, `ask21`, qualité `moyen`, AA `smaa-haut`)
- Images mesurées : 791 en 8.0 s · Entités monde : 2219 · Morceaux terrain : 228
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (18.616 ms), `sky::update (nuages)` (0.377 ms), `main::advance_sim` (0.162 ms), `terrain::stream_terrain` (0.152 ms), `bati_view::update` (0.150 ms)
- Top passes encodage CPU rendu : `render/main_transparent_pass_3d/elapsed_cpu` (0.130 ms), `render/bloom/elapsed_cpu` (0.089 ms), `render/main_opaque_pass_3d/elapsed_cpu` (0.078 ms), `render/smaa/elapsed_cpu` (0.043 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (3.641 ms), `render/main_transparent_pass_3d/elapsed_gpu` (2.529 ms), `render/bloom/elapsed_gpu` (0.892 ms), `render/smaa/elapsed_gpu` (0.522 ms), `render/tonemapping/elapsed_gpu` (0.332 ms)

### `corbas-sol-chaud` (`data/mnt`, `ask21`, qualité `moyen`, AA `smaa-haut`)
- Images mesurées : 792 en 8.0 s · Entités monde : 2219 · Morceaux terrain : 228
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (18.469 ms), `sky::update (nuages)` (0.382 ms), `main::advance_sim` (0.164 ms), `terrain::stream_terrain` (0.154 ms), `bati_view::update` (0.153 ms)
- Top passes encodage CPU rendu : `render/main_transparent_pass_3d/elapsed_cpu` (0.126 ms), `render/bloom/elapsed_cpu` (0.089 ms), `render/main_opaque_pass_3d/elapsed_cpu` (0.074 ms), `render/smaa/elapsed_cpu` (0.041 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (3.627 ms), `render/main_transparent_pass_3d/elapsed_gpu` (2.538 ms), `render/bloom/elapsed_gpu` (0.877 ms), `render/smaa/elapsed_gpu` (0.500 ms), `render/tonemapping/elapsed_gpu` (0.330 ms)

### `corbas-vol-eleve` (`data/mnt`, `ask21`, qualité `eleve`, AA `taa`)
- Images mesurées : 509 en 8.0 s · Entités monde : 2501 · Morceaux terrain : 228
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (31.451 ms), `sky::update (nuages)` (0.434 ms), `terrain::stream_terrain` (0.251 ms), `bati_view::update` (0.232 ms), `trees_view::update` (0.148 ms)
- Top passes encodage CPU rendu : `render/main_transparent_pass_3d/elapsed_cpu` (0.255 ms), `render/bloom/elapsed_cpu` (0.098 ms), `render/early prepass/elapsed_cpu` (0.080 ms), `render/per_view_shadow_pass/elapsed_cpu` (0.077 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (2.852 ms), `render/main_transparent_pass_3d/elapsed_gpu` (2.688 ms), `render/per_view_shadow_pass/elapsed_gpu` (1.948 ms), `render/early prepass/elapsed_gpu` (1.299 ms), `render/taa/elapsed_gpu` (0.981 ms)

### `proc-vol-leger` (`defaut`, `ask21`, qualité `leger`, AA `smaa-moyen`)
- Images mesurées : 1138 en 8.0 s · Entités monde : 3045 · Morceaux terrain : 228
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (0.351 ms), `sky::update (nuages)` (0.302 ms), `main::advance_sim` (0.094 ms), `terrain::stream_terrain` (0.074 ms), `hud::update` (0.035 ms)
- Top passes encodage CPU rendu : `render/bloom/elapsed_cpu` (0.079 ms), `render/smaa/elapsed_cpu` (0.040 ms), `render/main_opaque_pass_3d/elapsed_cpu` (0.033 ms), `render/clustering/elapsed_cpu` (0.032 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (4.010 ms), `render/bloom/elapsed_gpu` (0.858 ms), `render/smaa/elapsed_gpu` (0.459 ms), `render/tonemapping/elapsed_gpu` (0.331 ms), `render/clustering/elapsed_gpu` (0.170 ms)
