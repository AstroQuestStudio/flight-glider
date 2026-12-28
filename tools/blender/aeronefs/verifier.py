"""Contrôle des GLB des planeurs, sans Blender : python3 verifier.py [dossier]. Sort en erreur si le contrat n'est pas tenu."""

import io
import json
import struct
import sys
from pathlib import Path

from PIL import Image

MOBILES = {"aileronL", "aileronR", "elevator", "rudder", "speedbrakeL", "speedbrakeR", "canopy"}
POSTE = {"stick", "pedal_L", "pedal_R", "airbrake_lever", "release_knob", "trim_lever", "needle_asi", "needle_alt", "needle_vario", "canopy"}


def lire(p):
    b = p.read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    return json.loads(b[20:20 + n]), b[28 + n:]


def controle(p):
    d, tampon = lire(p)
    poste = p.stem.endswith("_cockpit")
    fautes = []
    ok = lambda c, m: c or fautes.append(m)
    tri = sum(d["accessors"][q["indices"]]["count"] // 3 for m in d["meshes"] for q in m["primitives"])
    mo = p.stat().st_size / 1e6
    ok(tri <= (120_000 if poste else 150_000), f"{tri} triangles")
    ok(mo <= 6, f"{mo:.2f} Mo")
    noms = {n["name"]: n for n in d["nodes"]}
    ok(len(noms) == len(d["nodes"]), "noms de noeuds en double")
    ok(not ((POSTE | {"eye_front"}) if poste else MOBILES) - set(noms), f"noeuds manquants {((POSTE | {'eye_front'}) if poste else MOBILES) - set(noms)}")
    for n in (POSTE if poste else {"canopy"}) & set(noms):
        e = noms[n].get("extras", {})
        ok(len(e.get("axe", [])) == 3 and e.get("course") and e.get("mouvement") in ("rotation", "translation"), f"{n} : axe, course ou mouvement")
        ok("translation" in noms[n], f"{n} : pivot a l'origine")
    ok(poste or len(d["materials"]) <= 4, "plus de 4 materiaux")
    for m in d["materials"]:
        a = m["pbrMetallicRoughness"].get("baseColorFactor", [1, 1, 1, 1])[3]
        ok((m.get("alphaMode") == "BLEND") == (a < .95), f"{m['name']} : transparence incoherente")
    cotes = []
    for i in d["images"]:
        v = d["bufferViews"][i["bufferView"]]
        cotes.append(max(Image.open(io.BytesIO(tampon[v.get("byteOffset", 0):][:v["byteLength"]])).size))
    ok(max(cotes) <= 2048, "texture > 2048")
    print(f"{p.name:26} {tri:7} triangles {mo:5.2f} Mo  {len(d['nodes']):3} noeuds {len(d['materials']):3} materiaux  textures {max(cotes)}  "
          + ("CONFORME" if not fautes else "FAUTES " + " ; ".join(fautes)))
    return not fautes


if __name__ == "__main__":
    dossier = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[3] / "assets/models/planeurs"
    sys.exit(0 if all([controle(p) for p in sorted(dossier.glob("*.glb"))]) else 1)
