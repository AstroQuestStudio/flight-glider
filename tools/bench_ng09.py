#!/usr/bin/env python3
"""Suite de banc de référence NG-09 : exécute le binaire release sur des scènes reproductibles
(froid vs chaud, même graine, profilage CPU/GPU, RAM et ressources), sauvegarde les JSON
et génère le rapport Markdown `docs/mesures/banc-ng-09.md` uniquement à partir des mesures réelles."""

from __future__ import annotations

import argparse
import json
import os
import platform
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path


SCENARIOS = [
    {
        "id": "corbas-sol-froid",
        "title": "Corbas sol cockpit (froid, ASK 21 + IGN 5m/ortho/bâti/forêts, qualité moyen)",
        "args": [
            "--lyon", "data/mnt",
            "--remorque", "--sol",
            "--planeur", "ask21",
            "--view", "cockpit",
            "--qualite", "moyen",
            "--res", "1280x720",
            "--graine", "20261207",
            "--bench", "8",
            "--profil",
            "--attendre-terrain",
            "--bench-nom", "corbas-sol-froid",
        ],
    },
    {
        "id": "corbas-sol-chaud",
        "title": "Corbas sol cockpit (chaud, même graine et scène)",
        "args": [
            "--lyon", "data/mnt",
            "--remorque", "--sol",
            "--planeur", "ask21",
            "--view", "cockpit",
            "--qualite", "moyen",
            "--res", "1280x720",
            "--graine", "20261207",
            "--bench", "8",
            "--profil",
            "--attendre-terrain",
            "--bench-chaud",
            "--bench-nom", "corbas-sol-chaud",
        ],
    },
    {
        "id": "corbas-vol-eleve",
        "title": "Corbas vol 900 m AGL vue extérieure (ASK 21 + IGN, qualité élevé)",
        "args": [
            "--lyon", "data/mnt",
            "--planeur", "ask21",
            "--agl", "900",
            "--view", "chase",
            "--qualite", "eleve",
            "--res", "1280x720",
            "--graine", "20261207",
            "--bench", "8",
            "--profil",
            "--attendre-terrain",
            "--bench-nom", "corbas-vol-eleve",
        ],
    },
    {
        "id": "proc-vol-leger",
        "title": "Vol procédural 900 m cockpit (ASK 21, qualité léger)",
        "args": [
            "--planeur", "ask21",
            "--agl", "900",
            "--view", "cockpit",
            "--qualite", "leger",
            "--res", "1280x720",
            "--graine", "20261207",
            "--bench", "8",
            "--profil",
            "--attendre-terrain",
            "--bench-nom", "proc-vol-leger",
        ],
    },
]


def render_markdown(reports: list[dict], out_md: Path) -> None:
    lines: list[str] = [
        "# Banc de référence NG-09 — Mesures réelles (`--release`)",
        "",
        f"Généré le {datetime.now(timezone.utc).strftime('%Y-%m-%d %H:%M UTC')} sur `{platform.node()}` ({platform.system()} {platform.release()}, `{platform.machine()}`).",
        "Toute valeur ci-dessous provient directement des exécutions de `target/release/fg-rendu.exe` (sans extrapolation ni promesse de cadence).",
        "",
    ]
    if reports:
        gpu = reports[0].get("gpu", {})
        lines += [
            "## Configuration matérielle mesurée",
            f"- Adaptateur GPU : `{gpu.get('name', 'inconnu')}` (`{gpu.get('type', '?')}`, backend `{gpu.get('backend', '?')}`, pilote `{gpu.get('driver', '?')}`)",
            f"- Graine commune : `{reports[0].get('seed')}` · Résolution : `{reports[0].get('resolution', ['?', '?'])[0]}×{reports[0].get('resolution', ['?', '?'])[1]}`",
            "",
        ]

    lines += [
        "## Synthèse des scénarios",
        "",
        "| Scénario | Froid/Chaud | Préparation (ms) | Terrain prêt (ms) | Moyenne (ms / i/s) | 1 % min (i/s) | p50 (ms) | p95 (ms) | p99 (ms) | Max (ms) | RAM RSS / Pic (MiB) | Actifs Img+Mesh (MiB) |",
        "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]

    for r in reports:
        load = r["load"]
        fr = r["frames"]
        mem = r["memory"]
        tr_ms = f"{load['terrain_ready_ms']:.0f}" if load.get("terrain_ready_ms") is not None else "n/d"
        lines.append(
            f"| `{r['label']}` | `{r['run_kind']}` | {load['prepare_ms']:.0f} | {tr_ms} | "
            f"{fr['mean_ms']:.2f} ms ({fr['avg_fps']:.1f} i/s) | {fr['low_1pct_fps']:.1f} | "
            f"{fr['p50_ms']:.2f} | {fr['p95_ms']:.2f} | {fr['p99_ms']:.2f} | {fr['max_ms']:.2f} | "
            f"{mem['rss_mib']:.0f} / {mem['peak_rss_mib']:.0f} | "
            f"{mem['assets_images_mib']:.1f} + {mem['assets_meshes_mib']:.1f} |"
        )

    lines.append("")
    lines.append("## Détail CPU / GPU par scénario")
    for r in reports:
        lines += [
            "",
            f"### `{r['label']}` (`{r['site']}`, `{r['glider']}`, qualité `{r['quality']}`, AA `{r['aa']}`)",
            f"- Images mesurées : {r['frames']['count']} en {r['frames']['duration_s']:.1f} s · Entités monde : {r['memory']['world_entities']} · Morceaux terrain : {r['memory']['terrain_chunks']}",
        ]
        cpu = r.get("cpu_scopes_ms_per_frame", [])
        if cpu:
            top = ", ".join(f"`{c['name']}` ({c['ms_per_frame']:.3f} ms)" for c in cpu[:5])
            lines.append(f"- Top sections CPU client : {top}")
        rcpu = r.get("render_cpu_passes_ms", [])
        if rcpu:
            top = ", ".join(f"`{p['name']}` ({p['ms']:.3f} ms)" for p in rcpu[:4])
            lines.append(f"- Top passes encodage CPU rendu : {top}")
        gpu = r.get("gpu_passes_ms", [])
        if gpu:
            top = ", ".join(f"`{p['name']}` ({p['ms']:.3f} ms)" for p in gpu[:5])
            lines.append(f"- Top passes GPU : {top}")
        else:
            lines.append("- Passes GPU : non disponibles (`TIMESTAMP_QUERY` non exposé sur ce pilote/adaptateur ou fenêtre trop courte).")

    out_md.parent.mkdir(parents=True, exist_ok=True)
    out_md.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", default="target/release/fg-rendu.exe")
    parser.add_argument("--out-dir", default="docs/mesures")
    args = parser.parse_args()

    exe = Path(args.exe)
    if not exe.is_file():
        print(f"Binaire release introuvable : {exe}", file=sys.stderr)
        return 1

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    reports: list[dict] = []

    for sc in SCENARIOS:
        json_path = out_dir / f"ng09-{sc['id']}.json"
        cmd = [str(exe), *sc["args"], "--bench-out", str(json_path)]
        print(f"[NG-09] Exécution : {' '.join(cmd)}", flush=True)
        res = subprocess.run(cmd, check=False)
        if res.returncode != 0:
            print(f"[NG-09] Échec ({res.returncode}) sur {sc['id']}", file=sys.stderr)
            return res.returncode
        data = json.loads(json_path.read_text(encoding="utf-8"))
        reports.append(data)

    md_path = out_dir / "banc-ng-09.md"
    render_markdown(reports, md_path)
    print(f"[NG-09] Rapport généré : {md_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
