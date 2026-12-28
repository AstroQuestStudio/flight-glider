"""Construit les planeurs : blender -b --python tools/blender/aeronefs/construire.py -- [types] [--brouillon] [--sans-poste|--poste-seul] [--sortie DOSSIER]

Chaîne : fiche -> surfaces analytiques -> atlas 2048 -> peinture -> occlusion cuite (Cycles) -> GLB autonome,
puis poste de pilotage détaillé dans <type>_cockpit.glb (même repère).
"""

import json
import sys
from pathlib import Path

ICI = Path(__file__).resolve().parent
sys.path[:0] = [str(ICI), str(ICI.parent / "pieces")]

import atelier  # noqa: E402
import peinture  # noqa: E402
import planeur  # noqa: E402
import poste  # noqa: E402
import types_planeurs as types  # noqa: E402

RACINE = ICI.parents[2]


def main():
    a = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    brouillon = "--brouillon" in a
    sortie = Path(a[a.index("--sortie") + 1]) if "--sortie" in a else RACINE / "assets/models/planeurs"
    noms = [n for n in a if n in types.FICHES] or list(types.FICHES)
    bilan = {}
    for nom in noms:
        print("==", nom, flush=True)
        if "--poste-seul" in a:
            poste.batir(nom, sortie / f"{nom}_cockpit.glb", brouillon)
            continue
        S = types.FICHES[nom]()
        mod = planeur.construire(S)
        t = types.TEINTES[nom]
        teintes = {"Mat_Body": (1.0, 1.0, 1.0), "Mat_Trim": t, "Mat_Dark": (1.0, 1.0, 1.0)}
        W = S["aile"]
        extras = {"extras": {"course_aerofrein_m": round(W["course_frein"], 3), "origine": "centre de gravite"}}
        bilan[nom] = atelier.fabriquer(mod, sortie / f"{nom}.glb", lambda tr: peinture.peindre(tr, planeur.peinture_planeur(S)),
                                       teintes, 1024 if brouillon else 2048, 0 if brouillon else 64, extras)
        if "--sans-poste" not in a and nom in types.POSTES_PROPRES:
            poste.batir(nom, sortie / f"{nom}_cockpit.glb", brouillon)
    print("BILAN", json.dumps(bilan))


main()
