"""Assemble les vues rendues par `foret.py` en deux atlas (4 × 2 essences) et étale les bords dans le vide.

Usage : python3 tools/blender/foret_atlas.py <dossier des vues>
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from foret_textures import ESSENCES, SORTIE, etaler  # noqa: E402

DOSSIER = SORTIE.parent


def main() -> None:
    vues = Path(sys.argv[1])
    for passe in ("couleur", "normale"):
        cote = Image.open(vues / f"{ESSENCES[0]}_{passe}.png").width
        atlas = Image.new("RGBA", (cote * 4, cote * 2))
        for i, e in enumerate(ESSENCES):
            im = Image.open(vues / f"{e}_{passe}.png").convert("RGBA")
            atlas.paste(etaler(im, 8), ((i % 4) * cote, (i // 4) * cote))
        if passe == "normale":
            # Sans transparence : l'alpha de la couleur suffit.
            atlas = atlas.convert("RGB")
        nom = DOSSIER / f"imposteurs_{passe}.png"
        atlas.save(nom, optimize=True)
        print(f"{nom} : {atlas.size}, {nom.stat().st_size // 1024} Ko, couverture "
              f"{(np.array(atlas.convert('RGBA'))[..., 3] > 127).mean():.2f}")


if __name__ == "__main__":
    main()
