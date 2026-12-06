"""Contrôle des .glb d'arbres : triangles par LOD, pied à y = 0, hauteur nominale 1,0, étalement, COLOR_0, matériau.
Échoue (code de sortie 1) si une limite est dépassée. Lit les .glb directement (aucune dépendance à bpy).

Lancer :  blender.exe --background --factory-startup --python tools/blender/verifier_arbres.py
          (ou simplement : python tools/blender/verifier_arbres.py)
"""
import json
import math
import os
import struct
import sys

RACINE = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
DOSSIER = os.path.join(RACINE, "assets", "models", "arbres")
ESPECES = ["chene", "hetre", "peuplier", "erable", "epicea", "pin_sylvestre", "sapin"]
BUDGETS = (1500, 300, 40)
TAILLE_MAX_TOTALE = 3 * 1024 * 1024

ECHECS = []


def verifie(cond, msg):
    print(("  OK   " if cond else "  ECHEC ") + msg)
    if not cond:
        ECHECS.append(msg)


def lire_glb(chemin):
    data = open(chemin, "rb").read()
    magic, version, _ = struct.unpack("<4sII", data[:12])
    assert magic == b"glTF" and version == 2, "pas un .glb 2.0"
    off, js = 12, None
    while off < len(data):
        ln, typ = struct.unpack("<II", data[off:off + 8])
        if typ == 0x4E4F534A:
            js = json.loads(data[off + 8:off + 8 + ln])
        off += 8 + ln
    return js


def controle(espece, lod):
    nom = f"{espece}_lod{lod}.glb"
    chemin = os.path.join(DOSSIER, nom)
    print(f"\n=== {nom}")
    if not os.path.exists(chemin):
        verifie(False, "fichier présent")
        return None
    js = lire_glb(chemin)
    meshes = js.get("meshes", [])
    verifie(len(meshes) == 1 and len(meshes[0]["primitives"]) == 1, "un seul maillage, une seule primitive")
    prim = meshes[0]["primitives"][0]
    acc = js["accessors"]
    verifie(prim.get("mode", 4) == 4, "topologie TRIANGLES")
    tri = acc[prim["indices"]]["count"] // 3
    verifie(tri <= BUDGETS[lod], f"{tri} triangles <= {BUDGETS[lod]} (budget LOD{lod})")
    attrs = prim["attributes"]
    verifie("COLOR_0" in attrs, "attribut COLOR_0 présent")
    verifie("NORMAL" in attrs, "normales présentes")
    verifie("TEXCOORD_0" not in attrs, "pas de texture ni d'UV")
    verifie(len(js.get("materials", [])) == 1, "un seul matériau")
    mt = js["materials"][0] if js.get("materials") else {}
    pbr = mt.get("pbrMetallicRoughness", {})
    verifie(abs(pbr.get("roughnessFactor", 1.0) - 0.9) < 1e-3, f"rugosité {pbr.get('roughnessFactor', 1.0):.2f} = 0,9")
    verifie(pbr.get("metallicFactor", 1.0) == 0.0, "métal 0")
    verifie("baseColorTexture" not in pbr, "pas de texture de couleur")
    # étendue : POSITION min/max (la transformation du noeud doit être l'identité)
    noeuds = js["nodes"]
    verifie(len(noeuds) == 1 and not any(k in noeuds[0] for k in ("matrix", "translation", "rotation", "scale")),
            "noeud unique à transformation identité")
    pos = acc[attrs["POSITION"]]
    (x0, y0, z0), (x1, y1, z1) = pos["min"], pos["max"]
    hauteur = y1 - y0
    verifie(abs(y0) <= 0.01, f"pied à y = {y0:+.4f} (|y| <= 1 cm)")
    verifie(abs(hauteur - 1.0) <= 0.02, f"hauteur {hauteur:.4f} = 1,0 +- 2 %")
    largeur = max(x1 - x0, z1 - z0)
    verifie(0.15 <= largeur <= 0.9, f"étalement {largeur:.3f} de la hauteur dans [0,15 ; 0,9]")
    cx, cz = (x0 + x1) / 2, (z0 + z1) / 2
    verifie(math.hypot(cx, cz) <= 0.12, f"centré sur le tronc (milieu de la boîte à {math.hypot(cx, cz):.3f} de l'axe)")
    verifie(abs(js["nodes"][0].get("extras", {}).get("hauteur_nominale", 0) - 1.0) < 1e-6, "extras : hauteur_nominale = 1")
    return tri, largeur, os.path.getsize(chemin)


def main():
    mesures = {}
    total = 0
    for e in ESPECES:
        for lod in range(3):
            r = controle(e, lod)
            if r:
                mesures[(e, lod)] = r
                total += r[2]
    verifie(total < TAILLE_MAX_TOTALE, f"taille totale {total / 1024 / 1024:.2f} Mo < 3 Mo")
    print("\n| espèce | LOD0 | LOD1 | LOD2 | largeur / hauteur (LOD0) |\n|---|---|---|---|---|")
    for e in ESPECES:
        if all((e, l) in mesures for l in range(3)):
            print("| %s | %d | %d | %d | %.2f |" % (e, mesures[(e, 0)][0], mesures[(e, 1)][0], mesures[(e, 2)][0],
                                                   mesures[(e, 0)][1]))
    print("\n%d échec(s), taille totale %.0f Ko" % (len(ECHECS), total / 1024))
    if ECHECS:
        for m in ECHECS:
            print("   -", m)
        sys.exit(1)
    print("TOUT EST OK")


main()
