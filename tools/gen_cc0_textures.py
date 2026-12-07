#!/usr/bin/env python3
"""Générateur déterministe CC0-1.0 des textures de décor et du logo menu (NG-02 / NG-38).

Remplace les anciens fichiers générés par IA (sans provenance archivable) par des
textures procédurales sans couture (périodiques / tuilables mathématiquement) sous
licence CC0-1.0 dédiée par AstroQuestStudio.

Usage :
  python tools/gen_cc0_textures.py
"""

from __future__ import annotations

from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
TEX_DIR = ROOT / "assets" / "textures" / "gen"
MENU_DIR = ROOT / "assets" / "menu"


def periodic_fbm(n: int, octaves: int, seed: int, aniso_x: float = 1.0, aniso_y: float = 1.0) -> np.ndarray:
    """Bruit fBm périodique 2D tuilable calculé par synthèse spectrale FFT."""
    rng = np.random.default_rng(seed)
    ky = np.fft.fftfreq(n, d=1.0 / n)[:, None] * aniso_y
    kx = np.fft.fftfreq(n, d=1.0 / n)[None, :] * aniso_x
    freq = np.sqrt(kx * kx + ky * ky)
    spec = np.zeros((n, n), dtype=np.complex128)
    for o in range(octaves):
        f_min = 2**o
        f_max = 2 ** (o + 1) * 2
        amp = 0.55**o
        mask = (freq >= f_min) & (freq < f_max)
        phases = rng.uniform(0.0, 2.0 * np.pi, size=(n, n))
        mag = rng.normal(0.0, 1.0, size=(n, n)) * mask
        spec += amp * mag * np.exp(1j * phases)
    field = np.fft.ifft2(spec).real
    field -= field.min()
    mx = field.max()
    return field / mx if mx > 1e-9 else field


def to_rgb_uint8(arr: np.ndarray) -> Image.Image:
    clipped = np.clip(arr * 255.0, 0.0, 255.0).astype(np.uint8)
    return Image.fromarray(clipped, mode="RGB")


def generate_textures() -> None:
    TEX_DIR.mkdir(parents=True, exist_ok=True)
    n = 512
    yy, xx = np.mgrid[0:n, 0:n] / float(n)

    # 1. Cirrus wisps
    f1 = periodic_fbm(n, 5, 101, aniso_x=0.35, aniso_y=1.6)
    f2 = periodic_fbm(n, 4, 102, aniso_x=0.5, aniso_y=2.2)
    wisp = np.clip((f1 * 0.65 + f2 * 0.35 - 0.38) * 2.1, 0.0, 1.0)
    sky = np.stack(
        [
            0.38 + 0.60 * wisp,
            0.54 + 0.44 * wisp,
            0.78 + 0.21 * wisp,
        ],
        axis=-1,
    )
    to_rgb_uint8(sky).save(TEX_DIR / "cirrus_clouds.jpg", quality=92)

    # 2. Piste asphalte + marquages
    grain = periodic_fbm(n, 6, 201)
    speck = periodic_fbm(n, 3, 202, aniso_x=4.0, aniso_y=4.0)
    asph = 0.16 + 0.08 * grain + 0.04 * speck
    band = (np.abs(xx - 0.5) < 0.045) & (((yy * 4.0) % 1.0) < 0.62)
    paint = np.where(band, 0.88 - 0.08 * grain, 0.0)
    rgb = np.stack([asph + paint * 0.85, asph + paint * 0.85, asph + paint * 0.82], axis=-1)
    to_rgb_uint8(rgb).save(TEX_DIR / "piste_asphalte_marquage.jpg", quality=92)

    # 3. Toit canal français (tuiles terracotta en rangées tuilées)
    waves = 0.5 + 0.5 * np.sin(xx * 2.0 * np.pi * 12.0)
    rows = (yy * 10.0) % 1.0
    row_idx = np.floor(yy * 10.0) % 2.0
    offset_waves = 0.5 + 0.5 * np.sin((xx + 0.5 / 12.0 * row_idx) * 2.0 * np.pi * 12.0)
    tile_shade = 0.72 + 0.28 * offset_waves * (1.0 - 0.45 * np.exp(-rows * 14.0))
    clay_var = periodic_fbm(n, 4, 303)
    rgb = np.stack(
        [
            (0.68 + 0.12 * clay_var) * tile_shade,
            (0.32 + 0.08 * clay_var) * tile_shade,
            (0.20 + 0.05 * clay_var) * tile_shade,
        ],
        axis=-1,
    )
    to_rgb_uint8(rgb).save(TEX_DIR / "toit_canal_fr.jpg", quality=92)

    # 4. Manche à air rouge/blanche (bandes nettes + grain toile)
    weave = 0.94 + 0.06 * (np.sin(xx * 2.0 * np.pi * 96.0) * np.sin(yy * 2.0 * np.pi * 96.0))
    stripe = ((np.floor(xx * 5.0) % 2.0) == 0.0)
    rgb = np.stack(
        [
            np.where(stripe, 0.90, 0.95) * weave,
            np.where(stripe, 0.18, 0.95) * weave,
            np.where(stripe, 0.10, 0.94) * weave,
        ],
        axis=-1,
    )
    to_rgb_uint8(rgb).save(TEX_DIR / "manche_a_air.jpg", quality=92)

    # 5. Champ de blé / sillons
    furrows = 0.5 + 0.5 * np.sin(yy * 2.0 * np.pi * 24.0 + 1.5 * periodic_fbm(n, 3, 501))
    stalks = periodic_fbm(n, 5, 502, aniso_x=1.5, aniso_y=0.6)
    g = 0.65 + 0.25 * furrows + 0.10 * stalks
    rgb = np.stack([0.66 * g, 0.56 * g, 0.25 * g], axis=-1)
    to_rgb_uint8(rgb).save(TEX_DIR / "champ_ble_sillons.jpg", quality=92)

    # 6. Roche falaise alpine
    strata = periodic_fbm(n, 6, 601, aniso_x=0.5, aniso_y=2.0)
    cracks = 1.0 - np.abs(periodic_fbm(n, 4, 602) - 0.5) * 1.6
    rock = 0.34 + 0.26 * strata + 0.12 * cracks
    rgb = np.stack([rock * 0.98, rock * 0.95, rock * 0.91], axis=-1)
    to_rgb_uint8(rgb).save(TEX_DIR / "roche_falaise_alpes.jpg", quality=92)

    # 7. Neige / glacier alpin
    sastrugi = periodic_fbm(n, 5, 701, aniso_x=0.45, aniso_y=1.7)
    ice = periodic_fbm(n, 4, 702)
    snow = 0.80 + 0.18 * sastrugi
    rgb = np.stack([snow * 0.95 - 0.04 * (1 - ice), snow * 0.97, snow], axis=-1)
    to_rgb_uint8(rgb).save(TEX_DIR / "neige_glacier_alpes.jpg", quality=92)

    # 8. Canopée conifères
    crowns = periodic_fbm(n, 6, 801)
    needle = periodic_fbm(n, 3, 802, aniso_x=2.5, aniso_y=2.5)
    c = 0.5 + 0.5 * crowns * needle
    rgb = np.stack([0.11 + 0.12 * c, 0.21 + 0.20 * c, 0.12 + 0.10 * c], axis=-1)
    to_rgb_uint8(rgb).save(TEX_DIR / "foret_coniferes_canopee.jpg", quality=92)

    # 9. Canopée feuillus
    leaves = periodic_fbm(n, 6, 901)
    clusters = periodic_fbm(n, 4, 902)
    c = 0.55 * leaves + 0.45 * clusters
    rgb = np.stack([0.16 + 0.22 * c, 0.30 + 0.32 * c, 0.13 + 0.12 * c], axis=-1)
    to_rgb_uint8(rgb).save(TEX_DIR / "foret_feuillus_canopee.jpg", quality=92)

    # 10. Carbone tableau de bord (sergé 2×2 mathématique)
    cell_u = np.floor(xx * 64.0).astype(np.int32)
    cell_v = np.floor(yy * 64.0).astype(np.int32)
    twill = ((cell_u + cell_v) % 4) < 2
    sub_u = (xx * 64.0) % 1.0
    sub_v = (yy * 64.0) % 1.0
    sheen_a = np.sin(sub_u * np.pi) * 0.85
    sheen_b = np.sin(sub_v * np.pi) * 0.55
    carb = np.where(twill, 0.07 + 0.11 * sheen_a, 0.04 + 0.07 * sheen_b)
    rgb = np.stack([carb, carb * 1.02, carb * 1.06], axis=-1)
    to_rgb_uint8(rgb).save(TEX_DIR / "cockpit_carbone_tableau.jpg", quality=92)


def generate_logo() -> None:
    MENU_DIR.mkdir(parents=True, exist_ok=True)
    size = 256
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # Anneau bleu alpin + cercle intérieur propre
    d.ellipse([12, 12, 244, 244], fill=(16, 36, 68, 245), outline=(228, 236, 248, 255), width=6)
    d.arc([28, 28, 228, 228], start=195, end=345, fill=(242, 166, 38, 255), width=5)

    # Relief alpin stylisé en bas de médaillon
    d.polygon([(36, 178), (92, 118), (132, 154), (168, 108), (220, 178)], fill=(48, 86, 134, 255))
    d.polygon([(92, 118), (108, 135), (82, 140)], fill=(235, 244, 255, 255))
    d.polygon([(168, 108), (186, 134), (154, 136)], fill=(235, 244, 255, 255))

    # Planeur vu de 3/4 face montant vers la droite (ailes 17 m nettes)
    d.polygon([(34, 124), (222, 82), (224, 92), (36, 132)], fill=(248, 250, 255, 255))
    d.polygon([(112, 92), (144, 96), (130, 152), (120, 148)], fill=(232, 240, 250, 255))
    d.polygon([(110, 146), (144, 142), (144, 148), (110, 152)], fill=(242, 166, 38, 255))

    img.save(MENU_DIR / "logo.png")


if __name__ == "__main__":
    generate_textures()
    generate_logo()
    print("OK: 10 textures CC0-1.0 + logo.png générés")
