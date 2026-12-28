"""Fabrique les affiches en couches de `assets/menu/affiches/` : rend les éléments, peint le ciel, place les nuages.

Usage : python3 monter.py [nom…]  (noms : les affiches, et « dehors » pour le fond du hangar) [--brouillon] [--sortie DIR] [--travail DIR]
Les éléments déjà rendus dans le dossier de travail sont repris (l'effacer pour tout refaire).
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ICI = Path(__file__).resolve().parent
RACINE = ICI.parents[2]
TOILE = (2048, 1152)

# Chaque couche, de l'arrière vers l'avant : profondeur (0 lointain … 1 sous le nez : suit la souris d'autant plus),
# dérive en pixels de toile par seconde, balancement (pixels) et sa période (s), grossissement par seconde.
AFFICHES = {
    "cumulus": {
        "ambiance": "midi",
        "planeur": ("ask21.glb", "croisiere"),
        "place_planeur": (0.08, -0.04, 1.0),
        # (graine, centre x, base y, largeur) en fractions de la toile ; les lointains sont pâlis par la brume.
        "loin": [(12, 0.08, 0.425, 0.13), (21, 0.27, 0.415, 0.09), (5, 0.44, 0.405, 0.07), (8, 0.61, 0.42, 0.11),
                 (14, 0.80, 0.41, 0.08), (30, 0.95, 0.43, 0.15), (33, 0.17, 0.35, 0.12), (41, 0.70, 0.33, 0.14)],
        "pres": [(3, 0.17, 0.36, 0.46), (44, 0.93, 0.22, 0.36)],
    },
    "couchant": {
        "ambiance": "soir",
        "planeur": ("dg500_trainer.glb", "face"),
        "place_planeur": (0.13, -0.02, 1.0),
        "loin": [(7, 0.12, 0.43, 0.20), (19, 0.36, 0.415, 0.10), (27, 0.55, 0.42, 0.14), (52, 0.84, 0.425, 0.22),
                 (61, 0.67, 0.31, 0.13)],
        "pres": [(3, 0.12, 0.33, 0.40), (71, 0.96, 0.25, 0.34)],
    },
}

CIELS = {
    # (hauteur en fraction, couleur), puis le halo du soleil : (x, y, rayon, couleur, force)
    "midi": ([(0.0, (46, 92, 168)), (0.22, (86, 138, 205)), (0.38, (163, 195, 226)), (0.45, (205, 217, 230))],
             (0.10, 0.02, 0.45, (255, 246, 224), 0.55)),
    "soir": ([(0.0, (38, 40, 88)), (0.18, (92, 76, 134)), (0.30, (196, 112, 122)), (0.40, (250, 162, 96)),
              (0.45, (255, 196, 128))], (0.06, 0.38, 0.55, (255, 208, 130), 0.95)),
}


def ciel(ambiance, graine=4):
    largeur, hauteur = TOILE
    arrets, (sx, sy, rayon, couleur, force) = CIELS[ambiance]
    v = np.linspace(0.0, 1.0, hauteur)
    colonne = np.stack([np.interp(v, [a for a, _ in arrets], [c[i] for _, c in arrets]) for i in range(3)], 1)
    img = np.repeat(colonne[:, None, :], largeur, 1).astype(np.float32)
    x, y = np.meshgrid(np.linspace(0, 1, largeur), v)
    d = np.hypot((x - sx) * largeur / hauteur, y - sy)
    halo = force * np.exp(-((d / rayon) ** 2) * 3.0) + 0.9 * force * np.exp(-((d / 0.035) ** 2))
    img += (np.array(couleur, np.float32) - img) * np.clip(halo, 0, 1)[:, :, None]
    # Voiles de haute altitude : un bruit très étiré.
    alea = np.random.default_rng(graine)
    voiles = np.zeros((hauteur, largeur), np.float32)
    for (w, h, poids) in [(14, 24, 0.55), (32, 70, 0.3), (80, 200, 0.15)]:
        petit = Image.fromarray((alea.random((h, w)) * 255).astype(np.uint8))
        voiles += poids * np.asarray(petit.resize(TOILE, Image.BICUBIC), np.float32) / 255.0
    voiles = np.clip((voiles - 0.52) * 3.2, 0, 1) * np.clip((0.34 - y) / 0.2, 0, 1) * 0.42
    clair = np.array(couleur, np.float32) * 0.5 + 127.0
    img += (clair - img) * voiles[:, :, None]
    img += alea.random((hauteur, largeur, 1)) - 0.5  # Grain : un dégradé lisse se voit en paliers.
    return Image.fromarray(np.clip(img, 0, 255).astype(np.uint8), "RGB")


def appeler(commande, sortie):
    if sortie.exists():
        return
    print("rendu", sortie.name, flush=True)
    r = subprocess.run(commande, cwd=ICI, capture_output=True, text=True)
    if r.returncode != 0 or not sortie.exists():
        sys.exit(f"échec : {' '.join(map(str, commande))}\n{r.stdout[-3000:]}\n{r.stderr[-3000:]}")


class Fabrique:
    def __init__(self, travail, brouillon):
        self.travail, self.brouillon = travail, brouillon
        self.options = ["--brouillon"] if brouillon else []

    def blender(self, element, nom, ambiance):
        sortie = self.travail / f"{nom}_{ambiance}.png"
        soir = ["--soir"] if ambiance == "soir" else []
        appeler(["blender", "-b", "--python-exit-code", "1", "--python", "rendre.py", "--", element, str(sortie),
                 *soir, *self.options], sortie)
        return Image.open(sortie).convert("RGBA")

    def nuage(self, graine, ambiance):
        sortie = self.travail / f"nuage{graine}_{ambiance}.png"
        soir = ["--soir"] if ambiance == "soir" else []
        appeler([sys.executable, "nuage.py", str(graine), str(sortie), *soir, *self.options], sortie)
        im = Image.open(sortie).convert("RGBA")
        return im.crop(im.getchannel("A").point(lambda a: 255 if a > 4 else 0).getbbox())


def poser(toile, nuage, cx, base, largeur, brume=None, voile=0.0, opacite=1.0):
    w = int(largeur * TOILE[0])
    h = max(1, int(nuage.height * w / nuage.width))
    im = nuage.resize((w, h), Image.LANCZOS)
    if brume is not None or opacite < 1.0:
        a = np.asarray(im, np.float32)
        if brume is not None:
            a[:, :, :3] += (np.array(brume, np.float32) - a[:, :, :3]) * voile
        a[:, :, 3] *= opacite
        im = Image.fromarray(a.astype(np.uint8), "RGBA")
    calque = Image.new("RGBA", TOILE)
    calque.paste(im, (int(cx * TOILE[0] - w / 2), int(base * TOILE[1] - h)))
    toile.alpha_composite(calque)


def monter(nom, fabrique, sortie):
    a = AFFICHES[nom]
    amb = a["ambiance"]
    dossier = sortie / nom
    dossier.mkdir(parents=True, exist_ok=True)
    horizon = CIELS[amb][0][-1][1]

    sol = fabrique.blender("paysage", "paysage", amb).resize(TOILE, Image.LANCZOS)

    loin = Image.new("RGBA", TOILE)
    for graine, cx, base, largeur in a["loin"]:
        voile = 0.62 if base > 0.38 else 0.35
        poser(loin, fabrique.nuage(graine, amb), cx, base, largeur, brume=horizon, voile=voile, opacite=0.94)

    pres = Image.new("RGBA", TOILE)
    for graine, cx, base, largeur in a["pres"]:
        poser(pres, fabrique.nuage(graine, amb), cx, base, largeur)

    glb, pose = a["planeur"]
    brut = fabrique.blender(f"planeur:{glb}:{pose}", f"planeur_{Path(glb).stem}_{pose}", amb)
    dx, dy, k = a["place_planeur"]
    brut = brut.resize((int(TOILE[0] * k), int(TOILE[1] * k)), Image.LANCZOS)
    planeur = Image.new("RGBA", TOILE)
    planeur.paste(brut, (int(dx * TOILE[0]), int(dy * TOILE[1])), brut)

    # Lambeaux tout proches, flous, qui passent aux bords : c'est eux qui donnent la vitesse.
    devant = Image.new("RGBA", TOILE)
    for graine, cx, base, largeur, opacite in [(12, 0.0, 1.16, 0.62, 0.50), (21, 1.04, 1.12, 0.48, 0.36)]:
        poser(devant, fabrique.nuage(graine, amb), cx, base, largeur, opacite=opacite)
    devant = devant.filter(ImageFilter.GaussianBlur(30))

    couches = [
        ("0_ciel", ciel(amb), {"profondeur": 0.02}),
        ("1_sol", sol, {"profondeur": 0.10, "zoom": 0.0016}),
        ("2_nuages_loin", loin, {"profondeur": 0.14, "derive": [2.2, 0.0]}),
        ("3_nuages", pres, {"profondeur": 0.32, "derive": [6.0, 0.0]}),
        ("4_planeur", planeur, {"profondeur": 0.55, "balancement": [6.0, 14.0], "periode": 7.5, "roulis": 0.6}),
        ("5_voiles", devant, {"profondeur": 1.0, "derive": [-26.0, 3.0]}),
    ]
    fiche = []
    for fichier, image, reglages in couches:
        chemin = dossier / f"{fichier}.webp"
        image.save(chemin, "WEBP", quality=90, method=6, alpha_quality=92)
        fiche.append({"image": chemin.name, **reglages})
    (dossier / "affiche.json").write_text(json.dumps({"couches": fiche}, indent=2) + "\n", encoding="utf-8")

    apercu = Image.new("RGBA", TOILE)
    for _, image, _ in couches:
        apercu.alpha_composite(image.convert("RGBA"))
    apercu.convert("RGB").resize((1280, 720), Image.LANCZOS).save(fabrique.travail / f"apercu_{nom}.jpg", quality=92)
    print(nom, "->", dossier)


def monter_dehors(fabrique, sortie):
    """Le fond que l'on voit par les portes du hangar."""
    image = ciel("midi").convert("RGBA")
    horizon = CIELS["midi"][0][-1][1]
    for graine, cx, base, largeur in [(12, 0.12, 0.40, 0.22), (21, 0.38, 0.38, 0.14), (8, 0.60, 0.36, 0.20),
                                      (30, 0.86, 0.39, 0.24), (41, 0.73, 0.24, 0.20)]:
        poser(image, fabrique.nuage(graine, "midi"), cx, base, largeur, brume=horizon, voile=0.3)
    image.alpha_composite(fabrique.blender("dehors", "dehors", "midi").resize(TOILE, Image.LANCZOS))
    sortie.mkdir(parents=True, exist_ok=True)
    image.convert("RGB").save(sortie / "dehors.webp", "WEBP", quality=90, method=6)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("noms", nargs="*", default=[*AFFICHES, "dehors"])
    p.add_argument("--brouillon", action="store_true")
    p.add_argument("--sortie", type=Path, default=RACINE / "assets/menu/affiches")
    p.add_argument("--travail", type=Path, default=Path("/tmp/affiches-flight-glider"))
    a = p.parse_args()
    a.travail.mkdir(parents=True, exist_ok=True)
    fabrique = Fabrique(a.travail.resolve(), a.brouillon)
    for nom in a.noms:
        if nom == "dehors":
            monter_dehors(fabrique, RACINE / "assets/menu/hangar")
        else:
            monter(nom, fabrique, a.sortie.resolve())


if __name__ == "__main__":
    main()
