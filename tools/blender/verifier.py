"""Contrôle des .glb produits : noeuds nommés, matériaux, triangles, tailles, textures, champ de vision.
Échoue (code de sortie 1) s'il manque quelque chose ou si une limite est dépassée.

Lancer :  blender.exe --background --factory-startup --python tools/blender/verifier.py
"""
import json
import math
import os
import struct
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector as V

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fg_common as C  # noqa: E402

ECHECS = []


def verifie(cond, msg):
    print(("  OK   " if cond else "  ECHEC ") + msg)
    if not cond:
        ECHECS.append(msg)


COCKPIT_NOEUDS = [
    "eye", "yaw_string_anchor", "pilot_seat_origin", "canopy_glass", "dial_asi", "dial_alt", "dial_vario",
    "dial_compass", "dial_slip", "screen_main", "needle_asi", "needle_alt_long", "needle_alt_short",
    "needle_vario", "needle_compass", "stick", "pedal_left", "pedal_right", "release_handle",
    "airbrake_handle", "flap_lever", "gear_lever", "trim_lever", "ballast_bar", "seat_shell", "headrest",
    "harness_straps", "harness_buckle", "console_left", "console_right", "floor_mat", "cockpit_floor",
    "cockpit_tub", "instrument_panel", "visor", "panel_frame", "canopy_arch_front", "canopy_arch_rear",
    "canopy_rail_left", "canopy_rail_right", "slip_ball",
]
COCKPIT_MATERIAUX = ["carbon", "gelcoat_white", "panel_dark", "metal_brushed", "fabric_harness", "glass",
                     "rubber", "dial_face", "needle_white", "release_yellow", "airbrake_blue"]
ANIMES = ["needle_asi", "needle_alt_long", "needle_alt_short", "needle_vario", "needle_compass", "stick",
          "pedal_left", "pedal_right", "airbrake_handle", "flap_lever", "gear_lever", "trim_lever",
          "release_handle", "ballast_bar"]
PILOTE_NOEUDS = ["head", "arm_left_upper", "arm_left_lower", "arm_right_upper", "arm_right_lower",
                 "leg_left_upper", "leg_left_lower", "leg_left_foot", "leg_right_upper", "leg_right_lower",
                 "leg_right_foot", "torso", "pelvis", "eye", "hand_left", "hand_right", "hair"]


def lire_glb(chemin):
    with open(chemin, "rb") as f:
        data = f.read()
    magic, ver, total = struct.unpack("<4sII", data[:12])
    assert magic == b"glTF"
    off = 12
    js, binc = None, b""
    while off < len(data):
        ln, typ = struct.unpack("<II", data[off:off + 8])
        chunk = data[off + 8:off + 8 + ln]
        if typ == 0x4E4F534A:
            js = json.loads(chunk)
        elif typ == 0x004E4942:
            binc = chunk
        off += 8 + ln
    return js, binc


def dim_image(js, binc, img):
    bv = js["bufferViews"][img["bufferView"]]
    b = binc[bv.get("byteOffset", 0):bv.get("byteOffset", 0) + bv["byteLength"]]
    if b[:8] == b"\x89PNG\r\n\x1a\n":
        return struct.unpack(">II", b[16:24])
    i = 2
    while i < len(b):
        if b[i] != 0xFF:
            i += 1
            continue
        m = b[i + 1]
        if m in (0xC0, 0xC1, 0xC2):
            h, w = struct.unpack(">HH", b[i + 5:i + 9])
            return w, h
        i += 2 + struct.unpack(">H", b[i + 2:i + 4])[0]
    return (0, 0)


def matrice_noeud(n):
    M = Matrix.Identity(4)
    if "matrix" in n:
        return Matrix([n["matrix"][i::4] for i in range(4)])
    t = V(n.get("translation", (0, 0, 0)))
    q = n.get("rotation", (0, 0, 0, 1))
    s = V(n.get("scale", (1, 1, 1)))
    Mq = Quaternion((q[3], q[0], q[1], q[2])).to_matrix().to_4x4()
    S = Matrix.Diagonal((*s, 1.0))
    return Matrix.Translation(t) @ Mq @ S


def controle_glb(nom, requis, triangle_max, materiaux=()):
    chemin = os.path.join(C.MODELES, nom)
    print(f"\n=== {nom}")
    verifie(os.path.exists(chemin), "fichier présent")
    taille = os.path.getsize(chemin)
    verifie(taille < 3 * 1024 * 1024, f"taille {taille / 1024:.0f} Ko < 3 Mo")
    js, binc = lire_glb(chemin)
    noms = {}
    parent = {}
    for i, n in enumerate(js["nodes"]):
        noms[n.get("name")] = i
        for c in n.get("children", []):
            parent[c] = i
    for r in requis:
        verifie(r in noms, f"noeud {r}")
    doubles = [k for k in noms if k and len([n for n in js["nodes"] if n.get("name") == k]) > 1]
    verifie(not doubles, f"noms uniques {doubles or ''}")
    mats = {m.get("name") for m in js.get("materials", [])}
    for m in materiaux:
        verifie(m in mats, f"matériau {m}")
    # textures
    for img in js.get("images", []):
        w, h = dim_image(js, binc, img)
        verifie(max(w, h) <= 2048, f"texture {img.get('name', '?')} {w}x{h} <= 2048")
    # triangles (depuis les accesseurs d'indices)
    tri = 0
    for me in js["meshes"]:
        for p in me["primitives"]:
            if "indices" in p:
                tri += js["accessors"][p["indices"]]["count"] // 3
    verifie(tri <= triangle_max, f"{tri} triangles <= {triangle_max}")
    return js, noms, parent, tri, taille


def monde(js, parent, i):
    M = matrice_noeud(js["nodes"][i])
    while i in parent:
        i = parent[i]
        M = matrice_noeud(js["nodes"][i]) @ M
    return M


def controle_animes(js, noms, parent):
    print("\n--- nœuds animés : transform propre non nul, axes")
    eye = V((0, 0.42, -0.90))  # glTF
    for a in ANIMES:
        n = js["nodes"][noms[a]]
        nul = V(n.get("translation", (0, 0, 0))).length < 1e-6
        verifie(not nul, f"{a} : translation propre non nulle {tuple(round(x, 3) for x in n.get('translation', (0, 0, 0)))}")
    for a in [x for x in ANIMES if x.startswith("needle_")]:
        n = js["nodes"][noms[a]]
        q = n.get("rotation", (0, 0, 0, 1))
        verifie(abs(abs(q[3]) - 1) < 1e-5, f"{a} : rotation de repos identité")
        W = monde(js, parent, noms[a])
        z = W.to_3x3() @ V((0, 0, 1))
        vers_oeil = (eye - W.translation).normalized()
        verifie(z.dot(vers_oeil) > 0.9, f"{a} : +Z local pointe vers le pilote (cos={z.dot(vers_oeil):.2f})")
    for a in ("eye", "yaw_string_anchor"):
        W = monde(js, parent, noms[a])
        z = W.to_3x3() @ V((0, 0, -1))
        verifie(z.dot(V((0, 0, -1))) > 0.999, f"{a} : -Z local = avant du planeur")
    W = monde(js, parent, noms["eye"])
    verifie((W.translation - V((0, 0.42, -0.90))).length < 1e-4,
            f"eye en glTF (0, 0.42, -0.90) : {tuple(round(x, 4) for x in W.translation)}")
    for a in ("stick", "pedal_left", "pedal_right", "release_handle", "airbrake_handle", "flap_lever",
              "gear_lever", "trim_lever", "ballast_bar"):
        n = js["nodes"][noms[a]]
        q = n.get("rotation", (0, 0, 0, 1))
        verifie(abs(abs(q[3]) - 1) < 1e-5, f"{a} : axes locaux alignés sur le monde (rotation identité)")


def champ_de_vue(avec_pilote):
    """Rayons depuis l'oeil : ±35° horizontal, -15°..+25° vertical."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(C.MODELES, "cockpit.glb"))
    if avec_pilote:
        bpy.ops.import_scene.gltf(filepath=os.path.join(C.MODELES, "pilote.glb"))
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    scene = bpy.context.scene
    ignore = ("canopy_glass", "head", "hair", "neck")
    exemptes = ("instrument_panel", "visor", "nose_deck", "cockpit_tub", "canopy_arch_front", "canopy_rail_left",
                "canopy_rail_right", "panel_frame", "screen_bezel", "dial_", "bezel_", "needle_", "screen_main",
                "slip_ball", "radio_box", "switch_", "dial")
    haut_par_objet = {}
    nb = 0
    for az in range(-35, 36, 2):
        for el in range(-15, 26, 1):
            a, e = math.radians(az), math.radians(el)
            d = V((math.sin(a) * math.cos(e), math.cos(a) * math.cos(e), math.sin(e)))
            o = C.EYE.copy()
            for _ in range(8):
                ok, loc, nor, idx, ob, mw = scene.ray_cast(dg, o, d)
                if not ok:
                    break
                base = ob.name.split(".")[0]
                if base in ignore or ob.name.startswith(ignore):
                    o = loc + d * 0.002
                    continue
                nb += 1
                haut_par_objet[base] = max(haut_par_objet.get(base, -99), el)
                break
    print(f"\n--- champ de vue ({'cockpit + pilote' if avec_pilote else 'cockpit seul'}) : {nb} rayons arrêtés sur 1599")
    for k, v in sorted(haut_par_objet.items(), key=lambda kv: -kv[1]):
        print(f"      {k:22s} bloque jusqu'à l'élévation {v:+d} deg")
    for k, v in haut_par_objet.items():
        est_exempte = k.startswith(exemptes)
        verifie(est_exempte, f"{k} (obstacle dans le cône) fait partie de la planche / visière / auvent")
        verifie(v <= -10, f"{k} : le plus haut point masqué est à {v:+d} deg (<= -10 deg, bas du champ)")
    # vue dégagée au-dessus
    verifie(all(v <= -10 for v in haut_par_objet.values()), "cône ±35° x [-10°, +25°] entièrement libre")
    return haut_par_objet


def main():
    js, noms, parent, tri, taille = controle_glb("cockpit.glb", COCKPIT_NOEUDS, 80000, COCKPIT_MATERIAUX)
    controle_animes(js, noms, parent)
    print("\nCOCKPIT : %d triangles, %.0f Ko" % (tri, taille / 1024))
    js2, noms2, parent2, tri2, taille2 = controle_glb("pilote.glb", PILOTE_NOEUDS, 30000)
    print("PILOTE : %d triangles, %.0f Ko" % (tri2, taille2 / 1024))
    champ_de_vue(False)
    champ_de_vue(True)
    print("\n%d échec(s)" % len(ECHECS))
    if ECHECS:
        for e in ECHECS:
            print("   -", e)
        sys.exit(1)
    print("TOUT EST OK")


main()
