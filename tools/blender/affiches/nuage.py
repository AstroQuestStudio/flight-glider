"""Un cumulus à base plate, calculé sans Blender : densité en trois dimensions, puis lumière et regard traversés pas à pas.

Usage : python3 nuage.py <graine> <sortie.png> [--soir] [--brouillon]
Vue presque horizontale le long de +y (vers le fond), x vers la droite, z vers le haut ; image RGBA à alpha droit.
"""

import random
import sys

import numpy as np
from PIL import Image, ImageFilter

LUMIERES = {
    # direction vers le soleil (x, y, z), couleur du soleil, couleur d'ombre en bas, couleur d'ombre en haut
    "midi": ((-0.50, -0.45, 0.74), (1.00, 0.97, 0.92), (0.47, 0.55, 0.69), (0.66, 0.74, 0.88)),
    "soir": ((-0.86, 0.34, 0.22), (1.00, 0.66, 0.38), (0.34, 0.28, 0.45), (0.62, 0.50, 0.66)),
}
X0, X1, Y0, Y1, Z0, Z1 = -5.0, 5.0, -2.6, 2.6, -0.35, 4.4


class Bruit:
    """Bruit de valeurs périodique, échantillonné par interpolation trilinéaire."""

    def __init__(self, graine, n=64):
        self.n = n
        self.t = np.random.default_rng(graine).random((n, n, n), dtype=np.float32)

    def __call__(self, x, y, z):
        n = self.n
        ix, iy, iz = (np.floor(v).astype(np.int32) for v in (x, y, z))
        fx, fy, fz = (v - np.floor(v) for v in (x, y, z))
        fx, fy, fz = (f * f * (3.0 - 2.0 * f) for f in (fx, fy, fz))
        ix, iy, iz = ix % n, iy % n, iz % n
        jx, jy, jz = (ix + 1) % n, (iy + 1) % n, (iz + 1) % n
        t = self.t
        a = t[ix, iy, iz] * (1 - fx) + t[jx, iy, iz] * fx
        b = t[ix, jy, iz] * (1 - fx) + t[jx, jy, iz] * fx
        c = t[ix, iy, jz] * (1 - fx) + t[jx, iy, jz] * fx
        d = t[ix, jy, jz] * (1 - fx) + t[jx, jy, jz] * fx
        return (a * (1 - fy) + b * fy) * (1 - fz) + (c * (1 - fy) + d * fy) * fz


def bouillons(bruit, x, y, z, octaves):
    """Somme d'octaves « en boules » (|2n−1|), qui donne le relief en chou-fleur d'un cumulus."""
    total, ampleur, frequence, norme = 0.0, 1.0, 1.0, 0.0
    for o in range(octaves):
        # Chaque octave est tournée : un réseau aligné sur les axes se verrait en quadrillage.
        x, y, z = (0.00 * x + 0.80 * y + 0.60 * z, -0.80 * x + 0.36 * y - 0.48 * z, -0.60 * x - 0.48 * y + 0.64 * z)
        v = bruit(x * frequence + 17.3 * o, y * frequence + 5.1 * o, z * frequence + 9.7 * o)
        total = total + ampleur * (1.0 - np.abs(2.0 * v - 1.0))
        norme += ampleur
        ampleur *= 0.55
        frequence *= 2.03
    return total / norme


def boules(graine):
    a = random.Random(graine)
    liste = []
    for _ in range(14):
        x = a.uniform(-3.0, 3.0)
        r = a.uniform(0.55, 1.2) * (1.0 - 0.45 * abs(x) / 3.0)
        liste.append((x, a.uniform(-0.8, 0.8), r * 0.45, r))
    # Une à deux tours qui montent, là où l'ascendance est la plus forte.
    for _ in range(a.randint(1, 2)):
        x, z, r = a.uniform(-1.3, 1.3), 0.7, a.uniform(0.8, 1.05)
        while z + r < 3.5:
            liste.insert(0, (x, a.uniform(-0.4, 0.4), z, r))
            z += r * 0.75
            x += a.uniform(-0.35, 0.35)
            r *= a.uniform(0.74, 0.9)
    # Tourgeonnements en surface.
    for _ in range(60):
        x, y, z, r = a.choice(liste[:18])
        dx, dy, dz = a.gauss(0, 1), a.gauss(0, 1), abs(a.gauss(0, 1)) + 0.3
        n = (dx * dx + dy * dy + dz * dz) ** 0.5
        petit = r * a.uniform(0.34, 0.66)
        liste.append((x + dx / n * r * 0.85, y + dy / n * r * 0.85, z + dz / n * r * 0.85, petit))
    return liste


def densite(graine, nx, ny, nz):
    bruit = Bruit(graine)
    xs = np.linspace(X0, X1, nx, dtype=np.float32)
    ys = np.linspace(Y0, Y1, ny, dtype=np.float32)
    zs = np.linspace(Z0, Z1, nz, dtype=np.float32)
    liste = boules(graine)
    d = np.zeros((nx, ny, nz), np.float32)
    base_z = np.clip((zs - 0.0) / 0.22, 0.0, 1.0)
    for i in range(0, nx, 32):
        x, y, z = np.meshgrid(xs[i:i + 32], ys, zs, indexing="ij")
        # Distorsion du domaine : des bords moins géométriques.
        wx = bruit(x * 1.3, y * 1.3, z * 1.3) - 0.5
        wz = bruit(x * 1.3 + 31.0, y * 1.3, z * 1.3) - 0.5
        px, pz = x + 0.45 * wx, z + 0.45 * wz
        dist = np.full(x.shape, 10.0, np.float32)
        for cx, cy, cz, r in liste:
            e = np.sqrt((px - cx) ** 2 + (y - cy) ** 2 + (pz - cz) ** 2) - r
            h = np.clip(0.5 + 0.5 * (dist - e) / 0.18, 0.0, 1.0)
            dist = dist * (1 - h) + e * h - 0.18 * h * (1 - h)
        relief = bouillons(bruit, x * 2.1, y * 2.1, z * 2.1, 5)
        v = np.clip((-dist + 0.52 * (relief - 0.62)) / 0.10, 0.0, 1.0)
        d[i:i + 32] = v * base_z[None, None, :]
    return d


def profondeur_au_soleil(d, soleil, pas_voxel):
    """Épaisseur optique entre chaque point et le soleil, sur une grille deux fois plus lâche."""
    g = d[::2, ::2, ::2]
    voxel = np.array(pas_voxel) * 2.0
    s = np.array(soleil) / np.linalg.norm(soleil)
    tau = np.zeros_like(g)
    loin, longueur = 0.0, 0.035
    for _ in range(34):
        loin += longueur
        dec = np.round(s * loin / voxel).astype(int)
        src, dst = [], []
        for axe in range(3):
            k, n = int(dec[axe]), g.shape[axe]
            if abs(k) >= n:
                break
            dst.append(slice(max(0, -k), n - max(0, k)))
            src.append(slice(max(0, k), n + min(0, k)))
        else:
            tau[tuple(dst)] += g[tuple(src)] * longueur
        longueur *= 1.07
    gros = tau.repeat(2, 0).repeat(2, 1).repeat(2, 2)[:d.shape[0], :d.shape[1], :d.shape[2]]
    # Lissage : sans lui, la grille lâche se voit en trame.
    for axe in range(3):
        v = np.moveaxis(gros, axe, 0)
        v[1:-1] = 0.25 * v[:-2] + 0.5 * v[1:-1] + 0.25 * v[2:]
    return gros


def rendre(graine, ambiance, brouillon):
    k = 0.5 if brouillon else 1.0
    nx, ny, nz = int(720 * k), int(260 * k), int(342 * k)
    d = densite(graine, nx, ny, nz)
    pas = ((X1 - X0) / nx, (Y1 - Y0) / ny, (Z1 - Z0) / nz)
    soleil, c_soleil, c_bas, c_haut = LUMIERES[ambiance]
    tau = profondeur_au_soleil(d, soleil, pas)
    zs = np.linspace(Z0, Z1, nz, dtype=np.float32)
    h = np.clip(zs / 3.0, 0.0, 1.0)[None, :, None]
    ombre = np.array(c_bas, np.float32) * (1 - h) + np.array(c_haut, np.float32) * h
    couleur = np.zeros((nx, nz, 3), np.float32)
    trans = np.ones((nx, nz), np.float32)
    sigma = 11.0
    for j in range(ny):
        tranche = d[:, j, :]
        a = 1.0 - np.exp(-tranche * sigma * pas[1])
        if not a.any():
            continue
        t = tau[:, j, :]
        # Direct atténué, plus un terme large pour les rebonds multiples ; les bords minces s'illuminent.
        direct = 0.85 * np.exp(-t * 4.5) + 0.25 * np.exp(-t * 0.9)
        lum = ombre * 0.70 + direct[:, :, None] * np.array(c_soleil, np.float32) * 0.62
        couleur += (trans * a)[:, :, None] * lum
        trans *= 1.0 - a
    alpha = 1.0 - trans
    rgb = couleur / np.maximum(alpha, 1e-4)[:, :, None]
    img = np.dstack([np.clip(rgb, 0, 1), np.clip(alpha * 1.04, 0, 1)])
    img = (img.transpose(1, 0, 2)[::-1] * 255.0 + 0.5).astype(np.uint8)
    im = Image.fromarray(img, "RGBA")
    im = im.resize((int(1440 * k), int(1440 * k * (Z1 - Z0) / (X1 - X0))), Image.LANCZOS)
    return im.filter(ImageFilter.GaussianBlur(0.8 * k))


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    graine, sortie = int(args[0]), args[1]
    ambiance = "soir" if "--soir" in sys.argv else "midi"
    rendre(graine, ambiance, "--brouillon" in sys.argv).save(sortie)


if __name__ == "__main__":
    main()
