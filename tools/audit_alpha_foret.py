"""Compter les texels de l'atlas source. Aucune simulation de latence GPU.

Lancer avec Python 3.10+ et Pillow 9.1+. Un bloc est vide si tous ses texels
sont sous le seuil. Les rectangles sont alignés dans le PNG, avant BC3,
filtrage, choix de mip, projection et mélange des vues.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path

from PIL import Image


def audit(chemin):
    with Image.open(chemin) as src:
        alpha = src.getchannel("A")
    largeur, hauteur = alpha.size
    if largeur % 32 or hauteur % 16 or largeur // 32 != hauteur // 16:
        raise ValueError("Attendu 32 × 16 vues carrées")
    cote = largeur // 32
    if cote % 8:
        raise ValueError("La taille de chaque vue doit être divisible par 8")
    nombre = largeur * hauteur
    seuil = math.ceil(0.42 * 255)
    hist = alpha.histogram()
    masque = alpha.point([0 if a < seuil else 255 for a in range(256)])
    vides = {}
    for x, y in ((1, 1), (2, 2), (8, 4), (8, 8)):
        # Même un seul 255 donne une moyenne supérieure à 0 après arrondi (64 texels au plus).
        groupes = masque.resize((largeur // x, hauteur // y), Image.Resampling.BOX)
        vides[f"{x}x{y}"] = round(100 * groupes.histogram()[0] * x * y / nombre, 4)
    vues = []
    for y in range(0, hauteur, cote):
        for x in range(0, largeur, cote):
            vus = masque.crop((x, y, x + cote, y + cote)).histogram()[0]
            vues.append(100 * vus / (cote * cote))
    return {
        "sha256_png": hashlib.sha256(chemin.read_bytes()).hexdigest(),
        "dimensions": [largeur, hauteur], "vues": len(vues), "cote_vue": cote,
        "texels": nombre, "alpha_nul": hist[0], "alpha_sous_042": sum(hist[:seuil]),
        "alpha_entre_042_inclus_et_05_exclu": sum(hist[seuil:128]),
        "groupes_entierement_sous_042_pct": vides,
        "par_vue_sous_042_pct_min_max": [round(min(vues), 4), round(max(vues), 4)],
    }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--atlas", type=Path, default=Path("assets/textures/foret/imposteurs_couleur.png"))
    print(json.dumps(audit(p.parse_args().atlas), indent=2))
