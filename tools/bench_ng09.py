#!/usr/bin/env python3
"""Suite de banc de référence NG-09 : exécute le binaire release sur des scènes reproductibles
(froid vs chaud, même graine, profilage CPU/GPU, RAM et ressources), sauvegarde les JSON
et génère le rapport Markdown `docs/mesures/banc-ng-09.md` uniquement à partir des mesures réelles."""

from __future__ import annotations

import argparse
import json
import os
import platform
import statistics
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


# Objectifs de cadence (CA-28) : on juge le p95 et le p99, pas la moyenne. 60 i/s : p95 <= 16,67 ms et p99 <= 20 ms.
OBJECTIF_60_P95_MS = 1000.0 / 60.0
OBJECTIF_60_P99_MS = 20.0
METRIQUES = ("mean_ms", "p50_ms", "p95_ms", "p99_ms", "max_ms", "avg_fps", "low_1pct_fps")


def agreger(passages: list[dict]) -> dict:
    """Résume les mesures d'images de plusieurs passages d'un même scénario : médiane, minimum et maximum de chaque
    indicateur. Un seul passage donne une plage réduite à sa propre valeur (n = 1) : rien n'est inventé."""
    if not passages:
        raise ValueError("aucun passage à agréger")
    out: dict = {"n": len(passages)}
    for cle in METRIQUES:
        valeurs = [float(p["frames"][cle]) for p in passages]
        out[cle] = {
            "median": statistics.median(valeurs),
            "min": min(valeurs),
            "max": max(valeurs),
        }
    return out


def verdict_60_ips(p95_ms: float, p99_ms: float) -> str:
    """« atteint » seulement si les deux seuils de l'objectif 60 i/s tiennent ; sinon dit lequel manque, avec la valeur."""
    manques = []
    if p95_ms > OBJECTIF_60_P95_MS:
        manques.append(f"p95 {p95_ms:.2f} > {OBJECTIF_60_P95_MS:.2f} ms")
    if p99_ms > OBJECTIF_60_P99_MS:
        manques.append(f"p99 {p99_ms:.2f} > {OBJECTIF_60_P99_MS:.2f} ms")
    return "atteint" if not manques else "non atteint (" + " ; ".join(manques) + ")"


def plage(m: dict, decimales: int = 2) -> str:
    """Médiane suivie de la plage [min-max] quand elle existe (plusieurs passages)."""
    med = f"{m['median']:.{decimales}f}"
    if m["min"] == m["max"]:
        return med
    return f"{med} [{m['min']:.{decimales}f}-{m['max']:.{decimales}f}]"


def barriere_p99(stats: dict[str, dict], seuil_ms: float) -> list[str]:
    """Scénarios dont le p99 médian dépasse `seuil_ms` : sert de barrière de régression (code de sortie non nul)."""
    return [
        nom for nom, s in stats.items() if s["p99_ms"]["median"] > seuil_ms
    ]


def render_markdown(
    reports: list[dict],
    out_md: Path,
    stats: dict[str, dict] | None = None,
) -> None:
    # `stats` : agrégat par étiquette de scénario (voir `agreger`) ; absent, chaque rapport compte pour un seul passage.
    stats = stats or {r["label"]: agreger([r]) for r in reports}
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
        mem = r["memory"]
        s = stats[r["label"]]
        tr_ms = f"{load['terrain_ready_ms']:.0f}" if load.get("terrain_ready_ms") is not None else "n/d"
        lines.append(
            f"| `{r['label']}` | `{r['run_kind']}` | {load['prepare_ms']:.0f} | {tr_ms} | "
            f"{plage(s['mean_ms'])} ms ({plage(s['avg_fps'], 1)} i/s) | {plage(s['low_1pct_fps'], 1)} | "
            f"{plage(s['p50_ms'])} | {plage(s['p95_ms'])} | {plage(s['p99_ms'])} | {plage(s['max_ms'])} | "
            f"{mem['rss_mib']:.0f} / {mem['peak_rss_mib']:.0f} | "
            f"{mem['assets_images_mib']:.1f} + {mem['assets_meshes_mib']:.1f} |"
        )

    passages = max(s["n"] for s in stats.values())
    lines += [
        "",
        f"Chaque indicateur d'images est la **médiane de {passages} passage(s)**"
        + (", suivie de la plage [min-max]" if passages > 1 else " (un seul passage : aucune plage, donc aucune idée de la dispersion)")
        + ". Préparation, terrain prêt et mémoire viennent du premier passage.",
        "",
        "## Objectif 60 i/s (CA-28)",
        "",
        f"On juge le p95 (≤ {OBJECTIF_60_P95_MS:.2f} ms) et le p99 (≤ {OBJECTIF_60_P99_MS:.2f} ms), pas la moyenne. "
        "Verdict calculé sur les médianes mesurées ci-dessus ; il ne dit rien d'une autre machine ni d'une autre scène.",
        "",
        "| Scénario | p95 médian (ms) | p99 médian (ms) | Verdict 60 i/s |",
        "|---|---:|---:|---|",
    ]
    for r in reports:
        s = stats[r["label"]]
        lines.append(
            f"| `{r['label']}` | {s['p95_ms']['median']:.2f} | {s['p99_ms']['median']:.2f} | "
            f"{verdict_60_ips(s['p95_ms']['median'], s['p99_ms']['median'])} |"
        )
    lines += [
        "",
        "**Sens de « froid »** : le script lance le scénario sans `--bench-chaud` (première exécution) et `--bench-chaud` pour "
        "la seconde. Cela ne prouve **pas** un cache du système d'exploitation froid : aucune mesure de ce rapport n'établit "
        "que ce cache a été vidé entre les passages. Lire « froid » comme « première exécution du script », pas comme un "
        "démarrage à froid du système.",
    ]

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
    parser.add_argument(
        "--repetitions",
        type=int,
        default=1,
        help="nombre de passages par scénario (CA-27 : 5 au minimum pour parler de dispersion)",
    )
    parser.add_argument(
        "--seuil-p99-ms",
        type=float,
        default=None,
        help="barrière de régression : sortie 3 si le p99 médian d'un scénario dépasse ce seuil",
    )
    args = parser.parse_args()
    if args.repetitions < 1:
        print("--repetitions doit valoir au moins 1", file=sys.stderr)
        return 2

    exe = Path(args.exe)
    if not exe.is_file():
        print(f"Binaire release introuvable : {exe}", file=sys.stderr)
        return 1

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    reports: list[dict] = []
    stats: dict[str, dict] = {}

    for sc in SCENARIOS:
        passages: list[dict] = []
        for k in range(args.repetitions):
            # Le premier passage garde le nom historique ; les suivants sont numérotés (rien n'est écrasé).
            suffixe = "" if k == 0 else f"-r{k + 1}"
            json_path = out_dir / f"ng09-{sc['id']}{suffixe}.json"
            cmd = [str(exe), *sc["args"], "--bench-out", str(json_path)]
            print(f"[NG-09] Exécution {k + 1}/{args.repetitions} : {' '.join(cmd)}", flush=True)
            res = subprocess.run(cmd, check=False)
            if res.returncode != 0:
                print(f"[NG-09] Échec ({res.returncode}) sur {sc['id']}", file=sys.stderr)
                return res.returncode
            passages.append(json.loads(json_path.read_text(encoding="utf-8")))
        reports.append(passages[0])
        stats[passages[0]["label"]] = agreger(passages)

    md_path = out_dir / "banc-ng-09.md"
    render_markdown(reports, md_path, stats)
    print(f"[NG-09] Rapport généré : {md_path}")
    if args.seuil_p99_ms is not None:
        depasses = barriere_p99(stats, args.seuil_p99_ms)
        if depasses:
            print(
                f"[NG-09] Barrière p99 > {args.seuil_p99_ms} ms dépassée : {', '.join(depasses)}",
                file=sys.stderr,
            )
            return 3
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
