"""Planches de contrôle : chaque commande aux extrêmes et entre les deux, en gros plan, pour chaque planeur.

python3 tools/blender/aeronefs/planches.py SORTIE [types] [--source DOSSIER] [--rayons N] [--seulement groupe,groupe]
Les cadrages sont pris sur les pivots des nœuds du fichier : ils suivent la géométrie.
"""

import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

from verifier import Modele, lire

ICI = Path(__file__).resolve().parent
L, H = 520, 390


def cadrages(M):
    """[(groupe, légende, poses, vue)] ; repère x droite, y avant, z haut, origine au centre de gravité."""
    P = {n: (o[0], -o[2], o[1]) for n, o in zip(M.noms, M.org)}
    g = np.array
    V = []

    def vue(gr, lab, pose, cible, recul, f=50):
        a, b = g(cible, float) + g(recul, float), g(cible, float)
        V.append((gr, lab, pose, "%.3f,%.3f,%.3f>%.3f,%.3f,%.3f@%g" % (*a, *b, f)))

    av = "verriere=%g,verriere_arriere=%g,verrou=%g,verrou_arriere=%g"
    c = g((0, P["canopy"][1] - .75, .05))
    for v in (0, .5, 1):
        vue("verriere", f"verriere {v}", av % (v, v, v > 0, v > 0), c, (2.7, 2.3, 1.5), 42)
    vue("verriere", "verriere 1, de derriere", av % (1, 1, 1, 1), c, (-2.3, -1.9, 1.7), 42)
    e = g(P["speedbrakeR"])
    for v in (0, .5, 1):
        vue("aerofreins", f"aerofreins {v}", f"aerofreins={v}", e, (1.0, -1.7, .75), 42)
    vue("aerofreins", "aerofreins 1, de devant", "aerofreins=1", e, (.9, 1.6, .55), 42)
    a = g(P["aileronR"])
    for v in (-1, 0, 1):
        vue("ailerons", f"aileron droit {v}", f"aileron_d={v},aileron_g={v}", a, (-.45, -.85, .35), 45)
    vue("ailerons", "aileron droit 1, dessous", "aileron_d=1,aileron_g=1", a, (-.45, -.85, -.35), 45)
    if "flapR" in P:
        f = g(P["flapR"]) + (.30, 0, 0)
        for v in (-1, 0, 1):
            vue("volets", f"volets {v}", f"volets={v}", f, (-.10, -1.5, .60), 45)
        vue("volets", "volets 1, dessous", "volets=1", f, (.4, -1.4, -.55), 45)
    r = g(P["rudder"]) + (0, 0, .35)
    for v in (-1, 0, 1):
        vue("empennage", f"direction {v}", f"direction={v}", r, (1.3, -1.9, .5), 42)
    q = g(P["elevator"]) + (.0, 0, 0)
    for v in (-1, 1):
        vue("empennage", f"profondeur {v}", f"profondeur={v}", q, (.9, -1.5, .6), 42)
    w = g(P["wheel_main"])
    vue("train", "roue et crochet", "roue=.1,largage=0", w, (1.1, .9, -.15), 50)
    if "wheel_leg" in P:
        w = w + (0, -.05, .12)
        for v in (0, .35, .6, .85, 1):
            vue("train", f"rentree_train {v}", f"rentree_train={v}", w, (1.1, 1.0, -.55), 50)
    k = g(P["tow_hook"])
    for v in (0, 1):
        vue("train", f"largage {v}", f"largage={v}", k, (.32, .30, -.22), 50)
    if "engine_mast" in P:
        m = g(P["engine_mast"]) + (0, -.6, .35)
        for v in (0, .2, .5, .8, 1):
            vue("moteur", f"sortie_moteur {v}", f"sortie_moteur={v}", m, (1.7, -2.3, .9), 42)
        vue("moteur", "sortie_moteur 1, helice tournee", "sortie_moteur=1,helice=.12", m, (1.6, 2.2, .7), 42)
        vue("moteur", "baie", "sortie_moteur=1", m + (0, -.2, -.40), (.25, -1.0, 1.0), 45)
    if "wheel_tail" in P:
        vue("empennage", "roue arriere", "roue=.1", P["wheel_tail"], (.6, -.5, .15), 45)
    return V


def main():
    a = sys.argv[1:]
    opt = lambda n, d: a[a.index(n) + 1] if n in a else d
    source, rayons = Path(opt("--source", ICI.parents[2] / "assets/models/planeurs")), opt("--rayons", "20")
    seul = opt("--seulement", "")
    pris = {str(source), rayons, seul}
    sortie = Path(a[0])
    sortie.mkdir(parents=True, exist_ok=True)
    types = [x for x in a[1:] if not x.startswith("--") and x not in pris] or sorted(p.stem for p in source.glob("*.glb") if "_cockpit" not in p.stem)
    for t in types:
        V = [v for v in cadrages(Modele(*lire(source / f"{t}.glb"))) if not seul or v[0] in seul.split(",")]
        tmp = sortie / f".{t}"
        tmp.mkdir(exist_ok=True)
        A = []
        for i, (_, _, pose, vue) in enumerate(V):
            A += [str(tmp / f"{i:02}.png"), pose, vue]
        subprocess.run(["blender", "-b", "--python-exit-code", "1", "--python", str(ICI / "poser.py"), "--", str(source / f"{t}.glb"), *A,
                        "--taille", f"{L}x{H}", "--rayons", rayons], check=True, stdout=subprocess.DEVNULL)
        gr = list(dict.fromkeys(v[0] for v in V))
        lignes = []
        for n in gr:
            k = [i for i, v in enumerate(V) if v[0] == n]
            lignes += [k[j:j + 4] for j in range(0, len(k), 4)]
        im = Image.new("RGB", (4 * L, len(lignes) * H), (32, 32, 32))
        d = ImageDraw.Draw(im)
        for y, k in enumerate(lignes):
            for x, i in enumerate(k):
                im.paste(Image.open(tmp / f"{i:02}.png").convert("RGB"), (x * L, y * H))
                d.text((x * L + 8, y * H + 6), V[i][1], fill=(150, 0, 0))
                (tmp / f"{i:02}.png").unlink()
        tmp.rmdir()
        im.save(sortie / f"{t}{'_' + seul.replace(',', '_') if seul else ''}.jpg", quality=86)
        print(sortie / f"{t}.jpg", len(V), "vues", flush=True)


main()
