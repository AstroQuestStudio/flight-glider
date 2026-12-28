"""Matériaux et textures communs aux postes de pilotage (un seul jeu d'images pour toutes les pièces)."""

from __future__ import annotations

import io
from pathlib import Path

import numpy as np
from PIL import Image

import cadrans

ECRAN = 1932.0  # repère dans lequel les zones de la planche « garniture » ont été relevées
SOURCES = Path(__file__).resolve().parents[1] / "aeronefs/sources_gpl"


def jpeg(im, q=90):
    b = io.BytesIO()
    im.convert("RGB").save(b, "JPEG", quality=q, subsampling=0, optimize=True)
    return b.getvalue(), "image/jpeg"


def relief(h, force):
    """Hauteur (tuile) -> carte de normales glTF."""
    gx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * force
    gy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) * force
    n = np.stack([-gx, gy, np.ones_like(h)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return Image.fromarray(((n * .5 + .5) * 255).astype(np.uint8))


def bruit_tuile(n, sigma, graine):
    r = np.random.default_rng(graine).random((n, n))
    f = np.fft.fftfreq(n)
    g = np.exp(-2 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None] ** 2))
    v = np.fft.ifft2(np.fft.fft2(r) * g).real
    return (v - v.min()) / (v.max() - v.min())


def tissu(couleur, n=512, plis=False):
    """Toile tissée ; plis : boudins cousus en travers (coussins)."""
    y, x = np.mgrid[0:n, 0:n] / n
    m = 64
    a = np.abs(np.sin(np.pi * x * m)) * ((np.floor(x * m) + np.floor(y * m)) % 2)
    b = np.abs(np.sin(np.pi * y * m)) * ((np.floor(x * m) + np.floor(y * m) + 1) % 2)
    h = (a + b) * .5
    c = np.asarray(couleur, float) * (0.80 + .28 * h + .18 * (bruit_tuile(n, 10, 3) - .5) + .15 * (bruit_tuile(n, 1, 4) - .5))[..., None]
    return c, h


def srgb(c):
    c = np.clip(c, 0, 1)
    return Image.fromarray((np.where(c <= .0031308, c * 12.92, 1.055 * np.maximum(c, 1e-6) ** (1 / 2.4) - .055) * 255).astype(np.uint8))


def images(S, **marques):
    """Déclare les images communes ; marques : `limites` et `plaquette` propres au type (voir cadrans.atlas)."""
    src = SOURCES
    # Plaquettes, vis, gaine : planche d'origine, sans le nom du constructeur.
    im = Image.open(src / "interior.png").convert("RGB")
    k = im.width / ECRAN
    a = np.asarray(im).copy()
    bt = lambda *z: tuple(int(v * k) for v in z)
    for y0 in (1299, 1617):
        x0, y, x1, y1 = bt(14, y0, 520, y0 + 21)
        a[y:y1, x0:x1] = (12, 12, 12)
    x0, y0, x1, y1 = bt(1656, 141, 1932, 376)  # toile
    t = a[y0:y1, x0:x1].astype(float).mean(-1, keepdims=True)
    a[y0:y1, x0:x1] = np.clip(t * np.array([.42, .43, .46]), 0, 255)
    S.image("garniture", *jpeg(Image.fromarray(a), 88))
    # Cuir grainé.
    cu = Image.open(src / "leather.png").convert("RGB")
    h = np.asarray(cu.convert("L"), float) / 255
    h = (h - h.min()) / (h.max() - h.min())
    S.image("cuir", *jpeg(cu, 88))
    S.image("cuir_n", *jpeg(relief(h, 1.4), 90))
    # Coussins : toile bleue ; boudins en relief dans la carte de normales.
    c, h = tissu((0.045, 0.075, 0.150))
    y, x = np.mgrid[0:512, 0:512] / 512
    v = (y * 3) % 1  # boudins cousus tous les 67 mm
    creux = np.minimum(v, 1 - v) * 67  # mm depuis la couture
    c = c * (1 - .55 * np.exp(-(creux / 1.6) ** 2) - .12 * np.exp(-(creux / 9) ** 2))[..., None]
    h = h * .5 + 9 * (1 - np.exp(-creux / 9))
    S.image("toile", *jpeg(srgb(c), 86))
    S.image("toile_n", *jpeg(relief(h, .9), 88))
    c, h = tissu((0.030, 0.031, 0.034))
    S.image("moquette", *jpeg(srgb(c), 80))
    S.image("moquette_n", *jpeg(relief(h, .9), 84))
    # Sangle : toile serrée à chevrons.
    c, _ = tissu((0.020, 0.024, 0.034))
    h = np.abs(((x * 16 + np.abs(((y * 8) % 1) - .5) * 2) % 1) - .5) * 2
    c = c * (0.7 + .6 * h)[..., None]
    bord = np.clip(np.abs(x - .5) * 2 - .90, 0, .1) * 10
    S.image("sangle", *jpeg(srgb(c * (1 - .3 * bord)[..., None]), 86))
    S.image("sangle_n", *jpeg(relief(h * .7, 1.2), 88))
    # Peinture intérieure : gris clair moucheté.
    g = bruit_tuile(512, .9, 8)
    c = np.full((512, 512, 3), (0.50, 0.51, 0.505)) * (1 + .05 * (bruit_tuile(512, 40, 9) - .5))[..., None]
    c = np.where((g > .80)[..., None], c * .62, np.where((g < .19)[..., None], np.minimum(c * 1.35, .85), c))
    S.image("paroi", *jpeg(srgb(c), 84))
    S.image("paroi_n", *jpeg(relief(bruit_tuile(512, 3.2, 10), 2.2), 88))
    at, uv = cadrans.atlas(**marques)
    S.image("cadrans", *jpeg(at, 92))
    return uv


def materiaux(S):
    m = S.materiau
    m("Cab_Garniture", base="garniture", rugosite=.55)
    m("Cab_Paroi", base="paroi", normale="paroi_n", rugosite=.50, force_n=.28)
    m("Cab_Cuir", base="cuir", normale="cuir_n", rugosite=.62)
    m("Cab_Toile", base="toile", normale="toile_n", rugosite=.93)
    m("Cab_Moquette", base="moquette", normale="moquette_n", rugosite=.97)
    m("Cab_Sangle", base="sangle", normale="sangle_n", rugosite=.80)
    m("Cab_Cadrans", base="cadrans", rugosite=.55, emissif=(.05, .05, .05), emissif_tex="cadrans")
    m("Cab_Noir", couleur=(.012, .012, .013), rugosite=.55)
    m("Cab_Gomme", couleur=(.016, .016, .017), rugosite=.85)
    m("Cab_Metal", couleur=(.60, .61, .62), rugosite=.30, metal=.95)
    m("Cab_Laiton", couleur=(.62, .45, .20), rugosite=.35, metal=.95)
    m("Cab_Blanc", couleur=(.78, .78, .76), rugosite=.40)
    m("Cab_Index", couleur=(.90, .90, .86), rugosite=.55, emissif=(.05, .05, .05))
    m("Cab_Jaune", couleur=(.80, .50, .012), rugosite=.32)
    m("Cab_Bleu", couleur=(.012, .070, .36), rugosite=.36)
    m("Cab_Vert", couleur=(.012, .22, .045), rugosite=.36)
    m("Cab_Rouge", couleur=(.52, .012, .010), rugosite=.34)
    m("Cab_Gris", couleur=(.22, .225, .23), rugosite=.5)
    m("Cab_Plexi", couleur=(.055, .10, .13), rugosite=.04, alpha=.16)
    m("Cab_Verre", couleur=(.01, .012, .014), rugosite=.05, alpha=.05)
