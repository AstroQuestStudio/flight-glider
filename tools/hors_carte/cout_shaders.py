#!/usr/bin/env python3
"""Coût des shaders sur une carte AMD donnée, sans la carte.

Le pilote RADV du système compile pour la puce demandée (`AMD_FORCE_FAMILY`) et annonce ses statistiques ; la couche
`couche.c` répond à sa place à tout ce qui devrait s'exécuter. Les chiffres sont STATIQUES : une boucle n'y est comptée
qu'une fois, ni la mémoire ni le filtrage des textures n'y sont simulés. Ils comparent deux versions d'un shader, ils ne
donnent pas des images par seconde.

    python3 tools/hors_carte/cout_shaders.py --binaire target/debug/fg-rendu --sortie /tmp/cout -- --zone-ign LFAS \\
        48.9272 -0.1447 --sol --qualite eleve --capture /tmp/cout/k.png --capture-delai 90
    python3 tools/hors_carte/cout_shaders.py --relire /tmp/cout [--temoin /tmp/cout_avant]
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ICI = Path(__file__).resolve().parent
ETAGES = {"Vertex": "sommets", "Pixel": "pixels", "Compute": "calcul"}
MESURES = {
    "Instructions": "instructions",
    "Code size": "octets",
    "VGPRs": "vgpr",
    "Spilled VGPRs": "vgpr_debordes",
    "VMEM": "lectures_memoire",
    "Latency": "latence",
    "Inverse Throughput": "debit_inverse",
}
# Noms de fonctions ou de variables du shader qui disent de quel effet il s'agit.
EFFETS = (
    ("revetements", "sol"),
    ("piece", "facades_et_toits"),
    ("foret", "foret"),
    ("herbe_vent", "herbe"),
    ("herbe", "herbe"),
    ("tuba", "tuba"),
    ("ciel", "nuages"),
    ("eau_surface", "eau"),
)


def effet_du_module(octets: bytes) -> str | None:
    noms = set(re.findall(rb"[A-Za-z_][A-Za-z0-9_]{3,}", octets))
    for marque, effet in EFFETS:
        if any(n == marque.encode() or n.startswith(marque.encode() + b"_") for n in noms):
            return effet
    return None


def lire(dossier: Path) -> list[dict]:
    """Un enregistrement par étage compilé : pipeline, effet, étage et mesures."""
    modules = {f.stem: effet_du_module(f.read_bytes()) for f in (dossier / "modules").glob("*.spv")}
    noms: dict[str, str] = {}
    pipelines: list[dict] = []
    numeros: dict[str, str] = {}
    courant = None
    bloc = etage = None
    for ligne in (dossier / "run.log").read_text(errors="replace").splitlines():
        if ligne.startswith("[couche] debut"):
            courant = {"modules": [], "etages": []}
        elif ligne.startswith("[couche] module "):
            _, _, poignee, numero = ligne.split()
            numeros[poignee] = numero
        elif ligne.startswith("[couche] etage ") and courant is not None:
            courant["modules"].append(numeros.get(ligne.split()[3]))
        elif ligne.startswith("[couche] fin ") and courant is not None:
            courant["poignee"] = ligne.split()[3]
            pipelines.append(courant)
            courant = None
        elif ligne.startswith("[couche] nom "):
            _, _, poignee, nom = ligne.split(" ", 3)
            noms[poignee] = nom
        elif courant is None:
            continue
        elif " Shader" in ligne and ligne.endswith(":"):
            etage = ETAGES.get(ligne.split()[0], ligne)
        elif ligne.startswith("*** SHADER STATS"):
            bloc = {"etage": etage}
        elif bloc is not None and ligne.startswith("****"):
            courant["etages"].append(bloc)
            bloc = None
        elif bloc is not None and ":" in ligne:
            cle, _, valeur = ligne.partition(":")
            if cle in MESURES and valeur.strip().isdigit():
                bloc[MESURES[cle]] = int(valeur)
    lignes = []
    for p in pipelines:
        effets = [modules.get(m) for m in p["modules"]]
        effet = next((e for e in effets if e), "")
        for e in p["etages"]:
            lignes.append({"pipeline": noms.get(p["poignee"], "?"), "effet": effet, **e})
    return lignes


def resumer(lignes: list[dict]) -> dict[str, dict]:
    """La variante la plus lourde de chaque (pipeline, effet, étage)."""
    pire: dict[str, dict] = {}
    for l in lignes:
        cle = f"{l['pipeline']} | {l['effet'] or '-'} | {l['etage']}"
        if l.get("instructions", 0) >= pire.get(cle, {}).get("instructions", -1):
            pire[cle] = l
    return pire


def tableau(resume: dict[str, dict], temoin: dict[str, dict] | None) -> str:
    colonnes = ("instructions", "lectures_memoire", "latence", "vgpr")
    sortie = [f"{'pipeline | effet | étage':70}" + "".join(f"{c:>18}" for c in colonnes)]
    for cle, l in sorted(resume.items(), key=lambda kv: -kv[1].get("instructions", 0)):
        cases = []
        for c in colonnes:
            v = l.get(c, 0)
            avant = temoin.get(cle, {}).get(c) if temoin else None
            cases.append(f"{v:>18}" if avant in (None, v) else f"{f'{avant} → {v}':>18}")
        sortie.append(f"{cle[:70]:70}" + "".join(cases))
    return "\n".join(sortie)


def lancer(binaire: Path, sortie: Path, famille: str, options: list[str]) -> None:
    (sortie / "modules").mkdir(parents=True, exist_ok=True)
    couche = sortie / "couche"
    couche.mkdir(exist_ok=True)
    subprocess.run(
        ["gcc", "-shared", "-fPIC", "-O1", "-o", str(couche / "libhorscarte.so"), str(ICI / "couche.c"), "-lpthread"],
        check=True,
    )
    (couche / "VkLayer_horscarte.json").write_bytes((ICI / "VkLayer_horscarte.json").read_bytes())
    env = dict(
        os.environ,
        AMD_FORCE_FAMILY=famille,
        RADV_FORCE_FAMILY=famille,
        VK_DRIVER_FILES="/usr/share/vulkan/icd.d/radeon_icd.json",
        VK_ADD_LAYER_PATH=str(couche),
        VK_INSTANCE_LAYERS="VK_LAYER_AQ_horscarte",
        RADV_DEBUG="nocache,shaderstats",
        WGPU_BACKEND="vulkan",
        COUCHE_MODULES=str(sortie / "modules"),
    )
    with (sortie / "run.log").open("w") as journal:
        subprocess.run(
            ["xvfb-run", "-a", "-s", "-screen 0 1280x720x24", str(binaire), *options],
            env=env,
            stdout=journal,
            stderr=subprocess.STDOUT,
            timeout=900,
            check=False,
        )


def main() -> int:
    a = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    a.add_argument("--binaire", type=Path)
    a.add_argument("--sortie", type=Path)
    a.add_argument("--famille", default="navi23", help="puce AMD visée (navi23 = RX 6600)")
    a.add_argument("--relire", type=Path, help="dossier d'un passage précédent")
    a.add_argument("--temoin", type=Path, help="dossier à comparer (avant → après)")
    a.add_argument("options", nargs="*", help="options du jeu, après --")
    args = a.parse_args()
    dossier = args.relire
    if dossier is None:
        if not (args.binaire and args.sortie):
            a.error("--binaire et --sortie, ou --relire")
        lancer(args.binaire.resolve(), args.sortie.resolve(), args.famille, args.options)
        dossier = args.sortie
    lignes = lire(dossier)
    if not lignes:
        print("aucune statistique : voir run.log", file=sys.stderr)
        return 1
    (dossier / "cout.json").write_text(json.dumps(lignes, ensure_ascii=False, indent=1))
    temoin = resumer(lire(args.temoin)) if args.temoin else None
    print(f"{len(lignes)} étages compilés")
    print(tableau(resumer(lignes), temoin))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
