"""Statistiques de luminosité des textures du catalogue ambientCG (cartes Color).

Pour chaque matériau du manifeste dont la carte `<id>_color.jpg` est présente dans
`assets/textures/catalogue/<id>/`, calcule :

  - luminosite_lineaire_moyenne : moyenne, sur tous les pixels, de
        Y = 0,2126 R + 0,7152 G + 0,0722 B   avec  R, G, B = (valeur sRVB / 255) ** 2,2
    (approximation gamma 2,2 de la courbe sRVB, comme demandé ; l'écart avec la
    vraie courbe sRVB par morceaux n'est PAS mesuré ici) ;
  - ecart_relatif : écart-type de Y sur tous les pixels, divisé par la moyenne
    (coefficient de variation) ; il mesure le contraste interne de la texture.

Écrit `assets/textures/stats-textures.json` (versionné, petit) et recopie les deux
valeurs dans `assets/textures/manifeste-ambientcg.json` (sauf avec --sans-manifeste).

Usage (depuis la racine du dépôt) :
    python -I tools/stats-textures.py
    python -I tools/stats-textures.py --catalogue chemin/vers/catalogue
"""

import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

# Poids de luminance (Rec. 709) appliqués aux composantes linéarisées.
POIDS = np.array([0.2126, 0.7152, 0.0722], dtype=np.float64)
GAMMA = 2.2


def statistiques(chemin: Path) -> dict:
    """Mesure la luminosité linéaire moyenne et l'écart relatif d'une carte Color."""
    with Image.open(chemin) as im:
        largeur, hauteur = im.size
        rvb = np.asarray(im.convert("RGB"), dtype=np.float64) / 255.0
    lineaire = np.power(rvb, GAMMA)
    luminance = lineaire @ POIDS
    moyenne = float(luminance.mean())
    ecart = float(luminance.std())
    return {
        "luminosite_lineaire_moyenne": round(moyenne, 5),
        "ecart_relatif": round(ecart / moyenne, 5) if moyenne > 0 else None,
        "largeur": largeur,
        "hauteur": hauteur,
    }


def main() -> int:
    # Les accents des messages doivent passer même sur une console Windows en cp1252.
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")
    racine = Path(__file__).resolve().parent.parent
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--catalogue", type=Path, default=racine / "assets" / "textures" / "catalogue")
    p.add_argument("--manifeste", type=Path, default=racine / "assets" / "textures" / "manifeste-ambientcg.json")
    p.add_argument("--sortie", type=Path, default=racine / "assets" / "textures" / "stats-textures.json")
    p.add_argument("--sans-manifeste", action="store_true", help="ne pas recopier les valeurs dans le manifeste")
    args = p.parse_args()

    manifeste = json.loads(args.manifeste.read_text(encoding="utf-8"))
    resultat = {}
    absents = []
    for entree in manifeste:
        ident = entree["id"]
        carte = args.catalogue / ident / f"{ident}_color.jpg"
        if not carte.is_file():
            absents.append(ident)
            continue
        stats = statistiques(carte)
        resultat[ident] = stats
        entree["luminosite_lineaire_moyenne"] = stats["luminosite_lineaire_moyenne"]
        entree["ecart_relatif"] = stats["ecart_relatif"]
        print(f"{ident:20s} Y = {stats['luminosite_lineaire_moyenne']:.4f}  écart relatif = {stats['ecart_relatif']:.3f}  ({stats['largeur']}x{stats['hauteur']})")

    sortie = {
        "description": "Luminosité linéaire moyenne et écart relatif des cartes Color du catalogue ambientCG (outil : tools/stats-textures.py).",
        "gamma": GAMMA,
        "poids_luminance": [0.2126, 0.7152, 0.0722],
        "materiaux": resultat,
    }
    args.sortie.write_text(json.dumps(sortie, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    if not args.sans_manifeste:
        args.manifeste.write_text(json.dumps(manifeste, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{len(resultat)} matériaux mesurés -> {args.sortie}")
    if absents:
        print(f"ABSENTS (non mesurés, lancer tools/telecharger-textures.ps1) : {', '.join(absents)}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
