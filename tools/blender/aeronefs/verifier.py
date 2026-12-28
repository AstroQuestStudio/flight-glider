"""Contrôle des GLB des planeurs, sans Blender : python3 verifier.py [dossier ou fichiers]. Sort en erreur si le contrat n'est pas tenu.

Pour chaque pièce mobile : commande connue, axe unitaire, course, courbe croissante ; l'axe touche à la fois la pièce et son support
(une rotation autour d'un axe commun ne peut ni décoller ni déplacer la pièce, quel que soit le braquage), et les pièces qui
coulissent restent au contact à toutes les positions. Rien de la verrière ne doit rester fixe.
"""

import io
import json
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image

COMMANDES = {"aileron_g": -1, "aileron_d": -1, "profondeur": -1, "direction": -1, "volets": -1, "compensateur": -1, "aerofreins": 0, "rentree_train": 0,
             "roue": 0, "verriere": 0, "verriere_arriere": 0, "verrou": 0, "verrou_arriere": 0, "largage": 0, "sortie_moteur": 0, "helice": 0}
MOBILES = {"aileronL", "aileronR", "elevator", "rudder", "speedbrakeL", "speedbrakeR", "canopy", "tow_hook", "wheel_main", "wheel_tail"}
POSTE = {"stick", "pedal_L", "pedal_R", "airbrake_lever", "release_knob", "trim_lever", "needle_asi", "needle_alt", "needle_vario", "canopy", "canopy_lock_L"}
VOLETS = {"asw20", "asw20_l", "asw20_w", "ash31mi", "ash31mi_18m", "dg500", "dg500_20"}
TRAIN = VOLETS | {"dg101g", "discus2c", "discus2c_15m"}  # le DG-500 Trainer et les ASK 21 sont à train fixe
TOLERANCE = {"roue": .03}


def lire(p):
    b = p.read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    return json.loads(b[20:20 + n]), b[28 + n:]


class Modele:
    def __init__(self, d, tampon):
        self.d, self.noms = d, [n["name"] for n in d["nodes"]]
        self.par = {e: i for i, n in enumerate(d["nodes"]) for e in n.get("children", [])}
        self.org = [self._origine(i) for i in range(len(d["nodes"]))]
        self.tri, self.verre = {}, {}
        for i, n in enumerate(d["nodes"]):
            L, V = [], []
            for q in d["meshes"][n["mesh"]]["primitives"] if "mesh" in n else []:
                P = self._acc(tampon, q["attributes"]["POSITION"]).reshape(-1, 3) + self.org[i]
                T = P[self._acc(tampon, q["indices"]).astype(int).reshape(-1, 3)]
                (V if d["materials"][q["material"]].get("alphaMode") == "BLEND" else L).append(T)
            self.tri[i] = np.concatenate(L + V) if L + V else np.zeros((0, 3, 3))
            self.verre[i] = np.concatenate(V) if V else np.zeros((0, 3, 3))

    def _origine(self, i):
        t = np.array(self.d["nodes"][i].get("translation", (0, 0, 0)), float)
        return t + (self._origine(self.par[i]) if i in self.par else 0)

    def _acc(self, tampon, k):
        a = self.d["accessors"][k]
        v = self.d["bufferViews"][a["bufferView"]]
        t = {5126: np.float32, 5123: np.uint16, 5125: np.uint32, 5121: np.uint8}[a["componentType"]]
        n = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
        return np.frombuffer(tampon, t, a["count"] * n, v.get("byteOffset", 0) + a.get("byteOffset", 0))

    def famille(self, i):
        out = [i]
        for e in self.d["nodes"][i].get("children", []):
            out += self.famille(e)
        return out

    def ancetres(self, i):
        while i in self.par:
            i = self.par[i]
            yield i


def distance(P, T, lot=60000):
    """Distance de chaque point aux triangles T (n, 3, 3)."""
    best = np.full(len(P), 1e9)
    for k in range(0, len(T), lot):
        A, B, C = (T[k:k + lot, j] for j in range(3))
        for i, p in enumerate(P):
            ab, ac, ap = B - A, C - A, p - A
            d1, d2 = (ab * ap).sum(1), (ac * ap).sum(1)
            a, b, c = (ab * ab).sum(1), (ab * ac).sum(1), (ac * ac).sum(1)
            det = np.maximum(a * c - b * b, 1e-18)
            u, v = (c * d1 - b * d2) / det, (a * d2 - b * d1) / det
            q = np.where(((u >= 0) & (v >= 0) & (u + v <= 1))[:, None], A + ab * u[:, None] + ac * v[:, None], 1e9)
            m = ((q - p) ** 2).sum(1).min()
            for o, e in ((A, ab), (A, ac), (B, C - B)):
                t = np.clip(((p - o) * e).sum(1) / np.maximum((e * e).sum(1), 1e-18), 0, 1)
                m = min(m, ((o + e * t[:, None] - p) ** 2).sum(1).min())
            best[i] = min(best[i], m ** .5)
    return best


def fraction(e, v):
    c = e.get("courbe")
    return v if not c else float(np.interp(v, [q[0] for q in c], [q[1] for q in c]))


def mecanique(M, ok, poste):
    lu = {}
    for i, n in enumerate(M.d["nodes"]):
        e = n.get("extras", {})
        k = e.get("commande")
        if k is None:
            continue
        nom = n["name"]
        ok(k in COMMANDES, f"{nom} : commande inconnue {k}")
        ax = np.array(e.get("axe", [0, 0, 0]), float)
        ok(abs(np.linalg.norm(ax) - 1) < 1e-3, f"{nom} : axe non unitaire")
        ok(e.get("course", 0) > 0 and e.get("mouvement") in ("rotation", "translation"), f"{nom} : course ou mouvement")
        if k == "roue":
            ok(e.get("rayon", 0) > 0, f"{nom} : rayon")
        if "courbe" in e:
            c = np.array(e["courbe"])
            ok((np.diff(c[:, 0]) > 0).all() and np.abs(c[:, 1]).max() <= 1.0001, f"{nom} : courbe non croissante ou hors course")
            ok(abs(fraction(e, 0)) < 1e-6, f"{nom} : pose de repos differente de la commande 0")
        fam = M.famille(i)
        A = np.concatenate([M.tri[j] for j in fam])
        B = [M.tri[j] for j in range(len(M.noms)) if j not in fam]
        B = np.concatenate(B)
        if not len(A):
            ok(False, f"{nom} : aucune forme")
            continue
        o = M.org[i]
        tol = .012 if not poste else .035
        if e["mouvement"] == "rotation":
            t = (A.reshape(-1, 3) - o) @ ax
            pts = o + np.linspace(t.min(), t.max(), 25)[:, None] * ax
            B = B[np.linalg.norm(B.mean(1) - pts.mean(0), axis=1) < np.ptp(t) + 1.2]
            da, db = distance(pts, A).min(), distance(pts, B).min() if len(B) else 9
            ok(da < tol, f"{nom} : axe a {da * 1000:.0f} mm de la piece")
            ok(db < tol + (.02 if k == "roue" else 0), f"{nom} : axe a {db * 1000:.0f} mm de son support")
            lu[nom] = (k, da, db)
        else:
            g = A.reshape(-1, 3)
            g = g[np.linspace(0, len(g) - 1, 160).astype(int)]
            d = [distance(g + ax * fraction(e, v) * e["course"], B[np.linalg.norm(B.mean(1) - o, axis=1) < 1.0]).min() for v in (0, .5, 1)]
            ok(max(d) < tol, f"{nom} : decolle de {max(d) * 1000:.0f} mm")
            lu[nom] = (k, 0, max(d))
    # Verrière : tout nœud qui en porte le nom descend de la verrière.
    for i, n in enumerate(M.noms):
        if ("canopy" in n or n.startswith("frame")) and n not in ("canopy", "canopy_rear"):
            racine = [M.noms[j] for j in M.ancetres(i)]
            v = "canopy_rear" if n.rstrip("0123456789").endswith("rear") else "canopy"
            ok(v in racine, f"{n} : hors de {v}")
    # Rien de fixe ne doit toucher le vitrage (à plus de 6 cm de ses bords).
    for v in ("canopy", "canopy_rear"):
        if v not in M.noms:
            continue
        i = M.noms.index(v)
        G = M.verre[i]
        if not len(G):
            continue
        fam = M.famille(i)
        F = np.concatenate([M.tri[j].reshape(-1, 3) for j in range(len(M.noms)) if j not in fam and not M.noms[j].startswith("cockpit_tub_pilot")])
        lo, hi = G.reshape(-1, 3).min(0), G.reshape(-1, 3).max(0)
        F = F[((F > lo + (0, .10, .08)) & (F < hi - (0, 0, .08))).all(1)]
        if len(F):
            F = np.unique(np.round(F, 3), axis=0)
            F = F[:: max(1, len(F) // 500)]
            d = distance(F, G)
            ok((d < .004).sum() == 0, f"{v} : {(d < .004).sum()} points fixes contre le vitrage, ex. {F[d.argmin()].round(3).tolist()}")
    return lu


def controle(p, detail=False):
    d, tampon = lire(p)
    poste, type_ = p.stem.endswith("_cockpit"), p.stem.replace("_cockpit", "")
    fautes = []
    ok = lambda c, m: c or fautes.append(m)
    tri = sum(d["accessors"][q["indices"]]["count"] // 3 for m in d["meshes"] for q in m["primitives"])
    mo = p.stat().st_size / 1e6
    # La qualité passe avant le budget : ce plafond ne sert qu'à repérer une géométrie partie en vrille.
    ok(tri <= (150_000 if poste else 220_000), f"{tri} triangles")
    ok(mo <= 8, f"{mo:.2f} Mo")
    noms = {n["name"]: n for n in d["nodes"]}
    ok(len(noms) == len(d["nodes"]), "noms de noeuds en double")
    veut = (POSTE | {"eye_front"}) if poste else set(MOBILES)
    if type_ in ("ask21", "dg500"):
        veut |= {"canopy_rear"} | ({"eye_rear", "stick_rear"} if poste else set())
    if type_ in VOLETS:
        veut |= {"flap_lever"} if poste else {"flapL", "flapR"}
    if type_ in TRAIN:
        veut |= {"gear_lever", "gear_lever_catch"} if poste else {"wheel_leg", "gear_brace_up", "gear_brace_low", "gear_doorL", "gear_doorR"}
    if type_ == "ash31mi" and not poste:
        veut |= {"engine_mast", "propeller", "engine_doorL", "engine_doorR"}
    if type_.startswith("asw20"):
        veut -= {"wheel_tail"}
    ok(not veut - set(noms), f"noeuds manquants {veut - set(noms)}")
    ok(poste or len(d["materials"]) <= 4, "plus de 4 materiaux")
    for m in d["materials"]:
        a = m["pbrMetallicRoughness"].get("baseColorFactor", [1, 1, 1, 1])[3]
        ok((m.get("alphaMode") == "BLEND") == (a < .95), f"{m['name']} : transparence incoherente")
    cotes = []
    for i in d["images"]:
        v = d["bufferViews"][i["bufferView"]]
        cotes.append(max(Image.open(io.BytesIO(tampon[v.get("byteOffset", 0):][:v["byteLength"]])).size))
    ok(max(cotes) <= 2048, "texture > 2048")
    M = Modele(d, tampon)
    for i, t in M.tri.items():
        ok(np.isfinite(t).all(), f"{M.noms[i]} : sommets non finis")
    lu = mecanique(M, ok, poste)
    print(f"{p.name:26} {tri:7} triangles {mo:5.2f} Mo  {len(d['nodes']):3} noeuds dont {len(lu):2} mobiles  {len(d['materials']):2} materiaux  textures {max(cotes)}  "
          + ("CONFORME" if not fautes else "FAUTES " + " ; ".join(fautes)), flush=True)
    if detail:
        for n, (k, a, b) in lu.items():
            print(f"    {n:28} {k:16} piece {a * 1000:5.1f} mm  support {b * 1000:5.1f} mm")
    return not fautes


if __name__ == "__main__":
    arg = [a for a in sys.argv[1:] if not a.startswith("--")]
    chemins = [Path(a) for a in arg] or [Path(__file__).resolve().parents[3] / "assets/models/planeurs"]
    fichiers = [q for p in chemins for q in (sorted(p.glob("*.glb")) if p.is_dir() else [p])]
    sys.exit(0 if all([controle(p, "--detail" in sys.argv) for p in fichiers]) else 1)
