#!/usr/bin/env python3
"""Allège le pack PBR France : normales et rugosités en JPEG 1024 px maximum.

Les albédos ne sont pas retouchés (pas de seconde perte JPEG). Les normales sont
réduites puis renormalisées avant l'encodage JPEG 4:4:4. Met à jour index.json.
"""
import hashlib
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

DOSSIER = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent / "assets/textures/pbr-fr"
COTE_MAX = 1024


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def reduire(image, cote):
    """Réduction qui respecte le raccord : le bord est complété par la tuile voisine."""
    n = image.size[0]
    if n <= cote:
        return image
    pad = 32 * n // cote
    a = np.pad(np.asarray(image), ((pad, pad), (pad, pad)) + ((0, 0),) * (np.asarray(image).ndim - 2), mode="wrap")
    big = Image.fromarray(a).resize((cote + 64, cote + 64), Image.Resampling.LANCZOS)
    return big.crop((32, 32, 32 + cote, 32 + cote))


def normale(src, dst):
    image = reduire(Image.open(src).convert("RGB"), COTE_MAX)
    v = np.asarray(image, dtype=np.float32) / 127.5 - 1.0
    v /= np.maximum(np.linalg.norm(v, axis=2, keepdims=True), 1e-6)
    out = np.rint((v * 0.5 + 0.5) * 255).astype(np.uint8)
    Image.fromarray(out).save(dst, quality=92, subsampling=0, optimize=True)


def rugosite(src, dst):
    reduire(Image.open(src).convert("L"), COTE_MAX).save(dst, quality=90, optimize=True)


def main():
    index_path = DOSSIER / "index.json"
    index = json.loads(index_path.read_text(encoding="utf-8"))
    for mat in index["materiaux"]:
        for kind, fn in (("normal", normale), ("rugosite", rugosite)):
            carte = mat["cartes"][kind]
            src = DOSSIER / carte["fichier"]
            if src.suffix != ".png":
                continue
            dst = src.with_suffix(".jpg")
            fn(src, dst)
            src.unlink()
            carte["fichier"] = dst.name
            carte["sha256"] = sha256(dst)
        cote = min(mat["dimensions_cartes"][0], COTE_MAX)
        mat["dimensions_normale_rugosite"] = [cote, cote]
    index_path.write_text(json.dumps(index, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
