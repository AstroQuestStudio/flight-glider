"""Cuit les imposteurs de cumulus : densité 3D inventée par code, photographiée sous plusieurs angles avec l'éclairage
venant de six directions (droite, gauche, haut, bas, devant, derrière). Le jeu recompose la lumière du soleil à partir
de ces six images : un nuage éclairé juste, à contre-jour comme de face, pour quelques lectures de texture.

Usage : python3 tools/nuages.py  →  assets/textures/nuages/cumulus_a.png (droite, haut, derrière, opacité)
                                    assets/textures/nuages/cumulus_b.png (gauche, bas, devant)

Grille de l'atlas (à tenir identique dans `nuages.wesl`) : colonne = élévation de la caméra (ELEVATIONS), ligne =
forme × 4 + azimut. Caméra vers d = (sin az·cos el, sin el, cos az·cos el), droite = (cos az, 0, −sin az),
haut = d × droite ; l'image couvre un carré de demi-côté RAYON autour du centre du nuage (largeur du nuage ≈ 1).
"""

from __future__ import annotations

import math
from pathlib import Path

import numpy as np
from PIL import Image

SORTIE = Path(__file__).resolve().parent.parent / "assets" / "textures" / "nuages"
ELEVATIONS = [-90.0, -50.0, -22.0, -4.0, 18.0, 55.0]
AZIMUTS = 4
FORMES = 4
CASE = 192
RAYON = 0.64
N = 128  # côté de la grille de densité d'une vue
SIGMA = 22.0  # extinction par unité de longueur (opacité du cœur)
ECHELLE = 1.25  # le nuage remplit mieux sa case


def bruit_valeur(points: np.ndarray, table: np.ndarray) -> np.ndarray:
    """Bruit lisse 3D en [0, 1] aux points (…, 3), table périodique."""
    n = table.shape[0]
    i = np.floor(points).astype(np.int64)
    f = points - i
    f = f * f * (3 - 2 * f)
    out = 0.0
    for dx in (0, 1):
        wx = f[..., 0] if dx else 1 - f[..., 0]
        for dy in (0, 1):
            wy = f[..., 1] if dy else 1 - f[..., 1]
            for dz in (0, 1):
                wz = f[..., 2] if dz else 1 - f[..., 2]
                out = out + wx * wy * wz * table[(i[..., 0] + dx) % n, (i[..., 1] + dy) % n, (i[..., 2] + dz) % n]
    return out


def forme(graine: int):
    """Un cumulus : des bourrelets sphériques sur une base plate, érodés par un bruit « chou-fleur »."""
    rng = np.random.default_rng(graine)
    boules = []
    for _ in range(9):  # socle large
        a, r = rng.uniform(0, math.tau), math.sqrt(rng.uniform()) * 0.30
        boules.append((np.array([math.cos(a) * r, -0.08 + rng.uniform(-0.02, 0.04), math.sin(a) * r * 0.85]), rng.uniform(0.11, 0.18)))
    for _ in range(8 + graine % 5):  # tours
        a, r = rng.uniform(0, math.tau), math.sqrt(rng.uniform()) * 0.22
        h = rng.uniform(0.0, 0.20) * (1.0 - r / 0.3)
        boules.append((np.array([math.cos(a) * r, h, math.sin(a) * r]), rng.uniform(0.07, 0.15)))
    for c, rb in list(boules):  # petits bourgeons en surface
        for _ in range(5):
            v = rng.normal(size=3)
            v /= np.linalg.norm(v)
            v[1] = abs(v[1])
            boules.append((c + v * rb * 0.92, rb * rng.uniform(0.28, 0.48)))
    table = rng.random((32, 32, 32))

    def densite(p: np.ndarray) -> np.ndarray:
        # Déformation douce : des bords ni ronds ni réguliers.
        w = np.stack([bruit_valeur(p * 9.0 + k * 7.3, table) for k in range(3)], axis=-1) - 0.5
        q = p + w * 0.07
        d = np.full(p.shape[:-1], 9.0)
        for c, rb in boules:
            d = np.minimum(d, np.linalg.norm(q - c, axis=-1) - rb)
        fin = bruit_valeur(q * 22.0, table) * 0.6 + bruit_valeur(q * 47.0, table) * 0.4
        d = d + (0.5 - fin) * 0.075
        dens = np.clip(-d / 0.035, 0.0, 1.0)
        dens *= np.clip((p[..., 1] + 0.16) / 0.045, 0.0, 1.0)  # base plate
        dens *= 0.75 + 0.5 * bruit_valeur(q * 13.0 + 3.0, table)
        return np.where(d < 0.04, dens, 0.0)

    return densite


def vue(volume: np.ndarray, az: float, el: float) -> np.ndarray:
    """Rééchantillonne le volume (grille du monde) dans le repère de la caméra : axes (haut, droite, devant)."""
    d = np.array([math.sin(az) * math.cos(el), math.sin(el), math.cos(az) * math.cos(el)])
    droite = np.array([math.cos(az), 0.0, -math.sin(az)])
    haut = np.cross(d, droite)
    t = (np.arange(N) + 0.5) / N * 2 * RAYON - RAYON
    u, r, f = np.meshgrid(t[::-1], t, t, indexing="ij")  # ligne 0 = haut de l'image
    p = r[..., None] * droite + u[..., None] * haut + f[..., None] * d
    g = (p + RAYON) / (2 * RAYON) * N - 0.5
    i = np.floor(g).astype(np.int32)
    w = (g - i).astype(np.float32)
    out = np.zeros((N, N, N), np.float32)
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                k = i + np.array([dx, dy, dz], np.int32)
                ok = np.all((k >= 0) & (k < N), axis=-1)
                k = np.clip(k, 0, N - 1)
                poids = (w[..., 0] if dx else 1 - w[..., 0]) * (w[..., 1] if dy else 1 - w[..., 1]) * (w[..., 2] if dz else 1 - w[..., 2])
                out += poids * np.where(ok, volume[k[..., 0], k[..., 1], k[..., 2]], 0.0)
    return out


def eclairer(v: np.ndarray):
    """`v` : densité (haut→bas, gauche→droite, arrière→devant). Rend l'opacité et six intensités."""
    pas = 2 * RAYON / N
    tau = v * (SIGMA * pas)
    # Transmittance vers la caméra (devant = dernier indice).
    avant = np.flip(np.cumsum(np.flip(tau, 2), axis=2), 2) - tau
    poids = np.exp(-avant) * (1 - np.exp(-tau))
    alpha = poids.sum(axis=2)

    def depuis(axe: int, sens: int) -> np.ndarray:
        """Lumière reçue en venant du côté `sens` de l'axe (1 : indices croissants)."""
        if sens > 0:
            amont = np.flip(np.cumsum(np.flip(tau, axe), axis=axe), axe) - tau
        else:
            amont = np.cumsum(tau, axis=axe) - tau
        # Diffusions multiples : la lumière pénètre bien plus loin que ne le dit la loi de Beer seule.
        lum = 0.62 * np.exp(-0.55 * amont) + 0.38 * np.exp(-0.11 * amont)
        return (poids * lum).sum(axis=2) / np.maximum(alpha, 1e-4)

    images = {
        "droite": depuis(1, 1), "gauche": depuis(1, -1),
        "haut": depuis(0, -1), "bas": depuis(0, 1),
        "devant": depuis(2, 1), "derriere": depuis(2, -1),
    }
    return alpha, images


def main() -> None:
    SORTIE.mkdir(parents=True, exist_ok=True)
    largeur, hauteur = CASE * len(ELEVATIONS), CASE * FORMES * AZIMUTS
    a = np.zeros((hauteur, largeur, 4), np.float32)
    b = np.zeros((hauteur, largeur, 3), np.float32)
    t = (np.arange(N) + 0.5) / N * 2 * RAYON - RAYON
    monde = np.stack(np.meshgrid(t, t, t, indexing="ij"), axis=-1)
    for s in range(FORMES):
        volume = forme(11 + 5 * s)(monde / ECHELLE).astype(np.float32)
        for k in range(AZIMUTS):
            for e, el in enumerate(ELEVATIONS):
                alpha, im = eclairer(vue(volume, k * math.tau / AZIMUTS, math.radians(el)))
                grand = lambda x: np.asarray(Image.fromarray(x.astype(np.float32), "F").resize((CASE, CASE), Image.BICUBIC))
                y, x = (s * AZIMUTS + k) * CASE, e * CASE
                for c, nom in enumerate(("droite", "haut", "derriere")):
                    a[y:y + CASE, x:x + CASE, c] = grand(im[nom])
                a[y:y + CASE, x:x + CASE, 3] = grand(alpha)
                for c, nom in enumerate(("gauche", "bas", "devant")):
                    b[y:y + CASE, x:x + CASE, c] = grand(im[nom])
        print(f"forme {s} cuite", flush=True)
    for nom, img, mode in (("cumulus_a", a, "RGBA"), ("cumulus_b", b, "RGB")):
        chemin = SORTIE / f"{nom}.png"
        Image.fromarray((img.clip(0, 1) * 255).round().astype(np.uint8), mode).save(chemin, optimize=True)
        print(f"{chemin} : {largeur}×{hauteur}, {chemin.stat().st_size // 1024} Ko")


if __name__ == "__main__":
    main()
