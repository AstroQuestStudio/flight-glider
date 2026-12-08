# Banc de référence NG-09 — Mesures réelles (`--release`)

Généré le 2026-12-08 01:18 UTC sur `Lenovo-X1` (Windows 11, `AMD64`).
Toute valeur ci-dessous provient directement des exécutions de `target/release/fg-rendu.exe` (sans extrapolation ni promesse de cadence).

## Configuration matérielle mesurée
- Adaptateur GPU : `Intel(R) Iris(R) Xe Graphics` (`IntegratedGpu`, backend `Vulkan`, pilote `101.7026`)
- Graine commune : `20261207` · Résolution : `1280×720`

## Synthèse des scénarios

| Scénario | Froid/Chaud | Préparation (ms) | Terrain prêt (ms) | Moyenne (ms / i/s) | 1 % min (i/s) | p50 (ms) | p95 (ms) | p99 (ms) | Max (ms) | RAM RSS / Pic (MiB) | Actifs Img+Mesh (MiB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `corbas-sol-froid` | `cold` | 668 | 15840 | 9.81 ms (101.9 i/s) | 47.2 | 9.56 | 11.45 | 20.15 | 22.00 | 2263 / 2379 | 16.0 + 8.5 |
| `corbas-sol-chaud` | `warm` | 595 | 16241 | 10.02 ms (99.8 i/s) | 39.0 | 9.65 | 11.44 | 20.87 | 50.51 | 2256 / 2389 | 16.0 + 8.5 |
| `corbas-vol-eleve` | `cold` | 581 | 16587 | 15.70 ms (63.7 i/s) | 28.6 | 15.44 | 18.22 | 26.20 | 55.76 | 2572 / 2606 | 15.0 + 8.5 |
| `proc-vol-leger` | `cold` | 4 | 2221 | 7.71 ms (129.7 i/s) | 45.7 | 7.54 | 8.70 | 13.78 | 35.42 | 1717 / 1717 | 15.0 + 8.5 |

## Détail CPU / GPU par scénario

### `corbas-sol-froid` (`data/mnt`, `ask21`, qualité `moyen`, AA `smaa-haut`)
- Images mesurées : 816 en 8.0 s · Entités monde : 2274 · Morceaux terrain : 228
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (18.469 ms), `sky::update (nuages)` (0.372 ms), `main::advance_sim` (0.161 ms), `terrain::stream_terrain` (0.153 ms), `bati_view::update` (0.151 ms)
- Top passes encodage CPU rendu : `render/main_transparent_pass_3d/elapsed_cpu` (0.126 ms), `render/bloom/elapsed_cpu` (0.093 ms), `render/main_opaque_pass_3d/elapsed_cpu` (0.073 ms), `render/smaa/elapsed_cpu` (0.041 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (3.573 ms), `render/main_transparent_pass_3d/elapsed_gpu` (2.549 ms), `render/bloom/elapsed_gpu` (0.890 ms), `render/smaa/elapsed_gpu` (0.519 ms), `render/tonemapping/elapsed_gpu` (0.335 ms)

### `corbas-sol-chaud` (`data/mnt`, `ask21`, qualité `moyen`, AA `smaa-haut`)
- Images mesurées : 800 en 8.0 s · Entités monde : 2259 · Morceaux terrain : 216
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (18.995 ms), `sky::update (nuages)` (0.382 ms), `main::advance_sim` (0.164 ms), `terrain::stream_terrain` (0.154 ms), `bati_view::update` (0.152 ms)
- Top passes encodage CPU rendu : `render/main_transparent_pass_3d/elapsed_cpu` (0.131 ms), `render/bloom/elapsed_cpu` (0.093 ms), `render/main_opaque_pass_3d/elapsed_cpu` (0.074 ms), `render/smaa/elapsed_cpu` (0.043 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (3.606 ms), `render/main_transparent_pass_3d/elapsed_gpu` (2.552 ms), `render/bloom/elapsed_gpu` (0.874 ms), `render/smaa/elapsed_gpu` (0.506 ms), `render/tonemapping/elapsed_gpu` (0.331 ms)

### `corbas-vol-eleve` (`data/mnt`, `ask21`, qualité `eleve`, AA `taa`)
- Images mesurées : 510 en 8.0 s · Entités monde : 2558 · Morceaux terrain : 228
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (33.574 ms), `sky::update (nuages)` (0.439 ms), `bati_view::update` (0.249 ms), `terrain::stream_terrain` (0.248 ms), `trees_view::update` (0.153 ms)
- Top passes encodage CPU rendu : `render/main_transparent_pass_3d/elapsed_cpu` (0.244 ms), `render/bloom/elapsed_cpu` (0.089 ms), `render/early prepass/elapsed_cpu` (0.077 ms), `render/per_view_shadow_pass/elapsed_cpu` (0.072 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (2.876 ms), `render/main_transparent_pass_3d/elapsed_gpu` (2.730 ms), `render/per_view_shadow_pass/elapsed_gpu` (1.951 ms), `render/early prepass/elapsed_gpu` (1.343 ms), `render/taa/elapsed_gpu` (0.973 ms)

### `proc-vol-leger` (`defaut`, `ask21`, qualité `leger`, AA `smaa-moyen`)
- Images mesurées : 1039 en 8.0 s · Entités monde : 3101 · Morceaux terrain : 228
- Top sections CPU client : `terrain::build_chunk (tâches de fond)` (0.426 ms), `sky::update (nuages)` (0.326 ms), `main::advance_sim` (0.112 ms), `terrain::stream_terrain` (0.081 ms), `hud::update` (0.039 ms)
- Top passes encodage CPU rendu : `render/bloom/elapsed_cpu` (0.079 ms), `render/smaa/elapsed_cpu` (0.036 ms), `render/clustering/elapsed_cpu` (0.034 ms), `render/main_opaque_pass_3d/elapsed_cpu` (0.031 ms)
- Top passes GPU : `render/main_opaque_pass_3d/elapsed_gpu` (5.232 ms), `render/bloom/elapsed_gpu` (0.837 ms), `render/smaa/elapsed_gpu` (0.453 ms), `render/tonemapping/elapsed_gpu` (0.325 ms), `render/clustering/elapsed_gpu` (0.163 ms)
