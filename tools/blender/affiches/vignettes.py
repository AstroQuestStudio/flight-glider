"""Rend la vignette de chaque version de planeur dans `assets/menu/vignettes/<code>.webp`.

Usage : python3 vignettes.py [--travail DIR]
"""

import argparse
import subprocess
import sys
from pathlib import Path

from PIL import Image

ICI = Path(__file__).resolve().parent
RACINE = ICI.parents[2]
# (code de la version dans `menu_data.rs`, modèle)
VERSIONS = [
    ("ask21", "ask21"), ("ask21mi", "ask21_mi"), ("dg101g", "dg101g"), ("asw20", "asw20"), ("asw20-w", "asw20_w"),
    ("asw20l", "asw20_l"), ("ash31", "ash31mi"), ("ash31-18", "ash31mi_18m"), ("discus2c", "discus2c"),
    ("discus2c-15", "discus2c_15m"), ("dg500", "dg500"), ("dg500-20", "dg500_20"), ("dg500t", "dg500_trainer"),
]


def recadrer(im):
    """Cadre au plus juste, puis complète au format 2:1 (celui de la case)."""
    im = im.crop(im.getchannel("A").point(lambda a: 255 if a > 8 else 0).getbbox())
    largeur = max(im.width, 2 * im.height) + 4
    toile = Image.new("RGBA", (largeur, largeur // 2))
    toile.paste(im, ((largeur - im.width) // 2, (largeur // 2 - im.height) // 2))
    return toile.resize((320, 160), Image.LANCZOS)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--travail", type=Path, default=Path("/tmp/affiches-flight-glider"))
    a = p.parse_args()
    a.travail.mkdir(parents=True, exist_ok=True)
    sortie = RACINE / "assets/menu/vignettes"
    sortie.mkdir(parents=True, exist_ok=True)
    for code, glb in VERSIONS:
        png = a.travail.resolve() / f"vignette_{code}.png"
        r = subprocess.run(["blender", "-b", "--python-exit-code", "1", "--python", "rendre.py", "--",
                            f"vignette:{glb}.glb", str(png)], cwd=ICI, capture_output=True, text=True)
        if r.returncode != 0 or not png.exists():
            sys.exit(f"échec {code}\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
        recadrer(Image.open(png).convert("RGBA")).save(sortie / f"{code}.webp", "WEBP", quality=90, method=6)
        print(code, flush=True)


if __name__ == "__main__":
    main()
