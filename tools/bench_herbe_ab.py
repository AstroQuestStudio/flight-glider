"""Corbas au sol, comparaison A/B appariée des grilles, API ou shaders de forêt.

Lancer depuis la racine. Le dossier de résultats doit être neuf. Un passage de
chauffe de chaque variante précède les paires AB et BA. Aucun score GPU simulé.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
from statistics import median
import subprocess

GRAINE = 20261207
MARQUE = re.compile(r"FG_HERBE_VISIBLE mode=([01]) candidats=(\d+) entites=(\d+)")
METRIQUES = ("p50_ms", "p95_ms", "p99_ms", "low_1pct_fps")


def plan(cycles):
    return [("A", True), ("B", True)] + [(v, False) for v in "ABBA" * cycles]


def verifier(d, log, nom, api, blocs, res, secondes):
    """Refuser le repli silencieux, une scène vide ou une variante non activée."""
    g = d["gpu"]
    if not g["name"] or not g["backend"] or g["type"].lower() == "cpu":
        raise ValueError("Adaptateur matériel non identifié")
    if api != "auto" and g["backend"].lower() != api:
        raise ValueError(f"API demandée {api}, obtenue {g['backend']}")
    if d["label"] != nom or d["seed"] != GRAINE or d["resolution"] != res:
        raise ValueError("Étiquette, graine ou résolution incorrecte")
    if d["quality"] != "moyen" or not d["aa"] or not d["glider"] or not d["site"]:
        raise ValueError("Scène ou qualité incorrecte")
    if d["load"]["terrain_ready_ms"] is None or d["memory"]["terrain_chunks"] < 1:
        raise ValueError("Terrain incomplet")
    f = d["frames"]
    if f["count"] < 100 or not (0.95 * secondes <= f["duration_s"] <= secondes + 2):
        raise ValueError("Mesure trop courte ou durée inattendue")
    if not all(math.isfinite(f[k]) and f[k] > 0 for k in METRIQUES):
        raise ValueError("Métriques absentes ou invalides")
    if not f["p50_ms"] <= f["p95_ms"] <= f["p99_ms"]:
        raise ValueError("Centiles incohérents")
    if "forêt indisponible" in log.lower():
        raise ValueError("Atlas de forêt manquant")
    if re.search(r"shader.*(?:failed|error)|validation error|failed to (?:compile|process).*shader",
                 log, re.I):
        raise ValueError("Erreur graphique dans le journal")
    marques = set(MARQUE.findall(log))
    if blocs is not None:
        attendu = (str(blocs), "303755", "76" if blocs else "3")
        if marques != {attendu}:
            raise ValueError(f"Herbe attendue {attendu}, obtenue {marques}. Vérifier photo fine et binaire.")
    return (d["glider"], d["site"], d["quality"], d["aa"], d["memory"]["terrain_chunks"])


def resume(mesures):
    """Garder le signe des gains lisible, fournir les ratios de chaque paire."""
    sorties = {}
    if not mesures or len(mesures) % 4:
        raise ValueError("Série ABBA incomplète")
    for k in METRIQUES:
        gains = []
        for i in range(0, len(mesures), 2):
            paire = {v: d["frames"][k] for v, d in mesures[i:i + 2]}
            if set(paire) != {"A", "B"}:
                raise ValueError("Paire incomplète")
            delta = 100 * (paire["B"] / paire["A"] - 1)
            gains.append(delta if k.endswith("fps") else -delta)
        sorties[k] = {
            v: median(d["frames"][k] for variante, d in mesures if variante == v)
            for v in "AB"
        } | {"gains_paires_pct": [round(x, 3) for x in gains],
             "gain_median_pct": round(median(gains), 3)}
    return sorties


def comparer(args):
    exe = Path(args.exe).resolve(strict=True)
    if (args.test == "foret") != bool(args.exe_b):
        raise ValueError("--exe-b requis uniquement pour le test forêt")
    executables = {"A": exe, "B": Path(args.exe_b).resolve(strict=True) if args.exe_b else exe}
    if not Path("data/mnt").is_dir():
        raise ValueError("Lancer à la racine avec les données IGN et la photo fine de Corbas")
    res = list(map(int, args.res.split("x")))
    configs = ({"A": (args.backend, 0), "B": (args.backend, 1)} if args.test == "herbe"
               else {"A": ("vulkan", None), "B": ("dx12", None)})
    if args.test == "foret":
        configs = {v: (args.backend, None) for v in "AB"}
    if args.test == "api" and args.backend != "auto":
        raise ValueError("Le test API sélectionne Vulkan puis DX12 lui-même")
    dossier = Path(args.sortie).resolve()
    dossier.mkdir(parents=True, exist_ok=False)
    empreintes = {}
    for v, fichier in executables.items():
        with fichier.open("rb") as binaire:
            h = hashlib.sha256()
            for bloc in iter(lambda: binaire.read(1024 * 1024), b""):
                h.update(bloc)
        empreintes[v] = h.hexdigest()
    if args.test == "foret" and empreintes["A"] == empreintes["B"]:
        raise ValueError("Deux exécutables identiques pour le test forêt")
    passes = []
    scene = None
    adaptateurs = {}
    for i, (v, chauffe) in enumerate(plan(args.cycles)):
        api, blocs = configs[v]
        nom = f"corbas-{i:02}-{v}" + ("-chauffe" if chauffe else "")
        cible = dossier / (nom + ".json")
        env = os.environ.copy()
        for cle in ("WGPU_BACKEND", "FG_HERBE_BLOCS"):
            env.pop(cle, None)
        if api != "auto":
            env["WGPU_BACKEND"] = api
        if blocs is not None:
            env["FG_HERBE_BLOCS"] = str(blocs)
        cmd = [str(executables[v]), "--lyon", "data/mnt", "--remorque", "--sol",
               "--planeur", "ask21", "--view", "cockpit", "--qualite", "moyen",
               "--herbe", "105", "--densite-herbe", "30", "--res", args.res,
               "--graine", str(GRAINE), "--bench", str(args.secondes), "--attendre-terrain",
               "--bench-chaud", "--bench-nom", nom, "--bench-out", str(cible)]
        if args.test == "foret":
            cmd.extend(["--rayon-arbres", str(args.rayon), "--rayon-detail-arbres", "0",
                        "--cam-fixe", *map(str, args.cam_fixe)])
        if args.profil:
            cmd.append("--profil")
        print(f"{nom} {api} blocs={blocs}", flush=True)
        journal = dossier / (nom + ".log")
        with journal.open("wb") as f:
            subprocess.run(cmd, env=env, check=True, stdout=f, stderr=subprocess.STDOUT,
                           timeout=450 + args.secondes)
        d = json.loads(cible.read_text(encoding="utf-8"))
        cle = verifier(d, journal.read_text(encoding="utf-8", errors="replace"),
                       nom, api, blocs, res, args.secondes)
        if scene is not None and scene != cle:
            raise ValueError("Scène différente entre passages")
        scene = cle
        if adaptateurs.setdefault(v, d["gpu"]) != d["gpu"]:
            raise ValueError("Adaptateur, API ou pilote instable")
        if len(adaptateurs) == 2:
            a, b = adaptateurs["A"], adaptateurs["B"]
            if a["name"] != b["name"] or (args.test != "api" and a != b):
                raise ValueError("Comparaison de cartes ou de configurations différentes")
        if not chauffe:
            passes.append((v, d))
    resultat = {"exe_sha256": empreintes, "options": vars(args), "variantes": configs,
                "gpu": adaptateurs, "scene": scene, "gains_positifs_si_B_meilleur": resume(passes)}
    contenu = json.dumps(resultat, ensure_ascii=False, indent=2, allow_nan=False)
    (dossier / "bilan.json").write_text(contenu + "\n", encoding="utf-8")
    print(contenu)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--exe", default="target/release/fg-rendu.exe")
    p.add_argument("--exe-b", help="Binaire candidat avec le shader modifié, pour --test foret")
    p.add_argument("--rayon", choices=(1000, 1800), type=int, default=1800)
    p.add_argument("--cam-fixe", type=float, nargs=5, default=[0, 0, 150, 135, -12],
                   help="Caméra du test forêt, x y agl az el")
    p.add_argument("--sortie", required=True)
    p.add_argument("--test", choices=("herbe", "api", "foret"), default="herbe")
    p.add_argument("--backend", choices=("auto", "vulkan", "dx12"), default="auto")
    p.add_argument("--res", choices=("1280x720", "1920x1080", "2560x1440"), default="1280x720")
    p.add_argument("--secondes", type=int, default=12)
    p.add_argument("--cycles", type=int, default=3, help="Un cycle ABBA fournit deux paires")
    p.add_argument("--profil", action="store_true", help="Horodatages GPU si disponibles")
    a = p.parse_args()
    if not 1 <= a.cycles <= 50 or not 5 <= a.secondes <= 120:
        p.error("Accepte 1 à 50 cycles et 5 à 120 secondes")
    comparer(a)
