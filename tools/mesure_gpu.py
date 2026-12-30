"""Mesure sur carte graphique physique : chaque optimisation contre son témoin, sur les mêmes scènes.

Lancer depuis la racine du dépôt, après `cargo build --release -p fg-rendu` :

    python -B tools/mesure_gpu.py target/release/fg-rendu mesures/2027-01

Le dossier de résultats doit être neuf. Chaque comparaison fait un passage de chauffe par variante, puis des paires AB et
BA alternées. Une carte logicielle est refusée (sauf `--autoriser-logiciel`, pour essayer l'outil lui-même : les chiffres
ne valent alors rien). La scène fixe exige la preuve que la forêt est dessinée ; la scène en vol ne le peut pas.
"""
from __future__ import annotations

import argparse
import json
import math
import os
from pathlib import Path
import re
from statistics import median
import subprocess

from preuve_foret import verifier_paire

ZONE = ["--zone-ign", "LFAS", "48.9272", "-0.1447", "--heure", "13", "--sans-hud"]
FIXE = ["--sol", "--cam-fixe", "-1085", "-2030", "25", "268", "0", "--view", "chase", "--attendre-terrain"]
# Sans `--sol` ni caméra fixe : le banc vole (virages en S), le terrain défile.
VOL: list[str] = []
SCENES = {"village": FIXE, "vol": VOL}

# nom : (scène, options du témoin, variables d'environnement du témoin)
COMPARAISONS = {
    "sol": ("vol", ["--sans-tore"], {}),
    "nuages": ("village", [], {"FG_CIEL_R32F": "1"}),
    "normales-arbres": ("village", ["--normales-arbres-pleines"], {}),
}

METRIQUES = ("p50_ms", "p95_ms", "p99_ms", "max_ms", "low_1pct_fps")
ERREUR = re.compile(r"failed to process shader|validation error|panicked at|wgpu error", re.I)


def plan(cycles):
    """Chauffe de A et B, puis paires ABBA : (variante, est une chauffe)."""
    return [("A", True), ("B", True)] + [(v, False) for v in "ABBA" * cycles]


def verifier(rapport, journal, logiciel_permis):
    carte = rapport["gpu"]
    if not logiciel_permis and (not carte["name"] or carte["type"].lower() == "cpu"):
        raise ValueError("Carte graphique physique non identifiée")
    images = rapport["frames"]
    if images["count"] < 100 and not logiciel_permis:
        raise ValueError("Mesure trop courte")
    if not all(math.isfinite(images[k]) and images[k] > 0 for k in METRIQUES):
        raise ValueError("Métriques absentes ou invalides")
    if (trouve := ERREUR.search(journal)) is not None:
        raise ValueError(f"Erreur dans le journal : {trouve.group(0)}")


def resume(mesures):
    """Médiane de chaque métrique et de chaque passe GPU par variante, et rapport de l'optimisation au témoin."""
    sortie = {}
    for v in "AB":
        rapports = [r for nom, r in mesures if nom == v]
        passes = {}
        for r in rapports:
            for p in r.get("gpu_passes_ms", []):
                passes.setdefault(p["name"], []).append(p["ms"])
        sortie[v] = {
            **{k: median(r["frames"][k] for r in rapports) for k in METRIQUES},
            "images_mib": median(r["memory"]["assets_images_mib"] for r in rapports),
            "passes_gpu_ms": {k: median(x) for k, x in passes.items()},
        }
    sortie["A_sur_B"] = {k: sortie["A"][k] / sortie["B"][k] for k in METRIQUES}
    return sortie


def tableau(resumes):
    lignes = ["| Comparaison | Métrique | Optimisé | Témoin | Optimisé / témoin |", "|---|---|---|---|---|"]
    for nom, r in resumes.items():
        for k in METRIQUES:
            lignes.append(f"| {nom} | {k} | {r['A'][k]:.2f} | {r['B'][k]:.2f} | {r['A_sur_B'][k]:.3f} |")
    return "\n".join(lignes) + "\n"


def lancer(binaire, scene, options, env, qualite, res, secondes, sortie, etiquette):
    rapport = sortie / f"{etiquette}.json"
    commande = [str(binaire), *ZONE, *SCENES[scene], "--qualite", qualite, "--res", res,
                "--bench", str(secondes), "--bench-out", str(rapport), *options]
    journal = sortie / f"{etiquette}.log"
    with journal.open("w", encoding="utf-8") as f:
        code = subprocess.run(commande, env={**os.environ, **env}, stdout=f, stderr=subprocess.STDOUT).returncode
    if code != 0:
        raise ValueError(f"{etiquette} : code de sortie {code}, voir {journal}")
    return json.loads(rapport.read_text(encoding="utf-8")), journal.read_text(encoding="utf-8", errors="replace")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("binaire", type=Path)
    p.add_argument("sortie", type=Path)
    p.add_argument("--seulement", choices=COMPARAISONS, action="append", help="répétable")
    p.add_argument("--qualite", default="eleve")
    p.add_argument("--res", default="1920x1080")
    p.add_argument("--secondes", type=int, default=45)
    p.add_argument("--cycles", type=int, default=2)
    p.add_argument("--autoriser-logiciel", action="store_true")
    a = p.parse_args()
    a.sortie.mkdir(parents=True, exist_ok=False)
    resumes = {}
    for nom in a.seulement or COMPARAISONS:
        scene, temoin, env_temoin = COMPARAISONS[nom]
        mesures = []
        for i, (v, chauffe) in enumerate(plan(a.cycles)):
            options, env = (temoin, env_temoin) if v == "B" else ([], {})
            rapport, journal = lancer(a.binaire, scene, options, env, a.qualite, a.res, a.secondes, a.sortie,
                                      f"{nom}-{i:02d}-{v}{'-chauffe' if chauffe else ''}")
            verifier(rapport, journal, a.autoriser_logiciel)
            if not chauffe:
                mesures.append((v, rapport))
        if scene == "village":
            premier = next(r for v, r in mesures if v == "A")
            for _, r in mesures:
                verifier_paire(premier, r)
        resumes[nom] = resume(mesures)
        (a.sortie / "resume.json").write_text(json.dumps(resumes, indent=2), encoding="utf-8")
        (a.sortie / "resume.md").write_text(tableau(resumes), encoding="utf-8")
        print(tableau({nom: resumes[nom]}))


if __name__ == "__main__":
    main()
