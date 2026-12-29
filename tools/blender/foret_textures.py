"""Peint l'atlas de feuillage des arbres : une grappe (rameau et feuilles ou aiguilles) par essence.

Tout est dessiné par code (graines fixes), sans photo ni texture tierce. Formes de feuilles d'après la botanique
courante (chêne lobé, hêtre ovale, érable palmé, peuplier deltoïde, aiguilles d'épicéa, de sapin et de pin) : ce sont
des dessins simplifiés, pas des relevés.

Usage : python3 tools/blender/foret_textures.py  →  assets/textures/foret/feuillage.png (4 × 2 cases de 512 px)
"""

from __future__ import annotations

import math
import random
from pathlib import Path

from PIL import Image, ImageDraw

SORTIE = Path(__file__).resolve().parent.parent.parent / "assets" / "textures" / "foret" / "feuillage.png"
CASE, SUR = 512, 3  # côté final d'une case et suréchantillonnage (anticrénelage)
ESSENCES = ["chene", "hetre", "peuplier", "erable", "epicea", "pin_sylvestre", "sapin", "buisson"]


def ton(base, rng, ampl=0.16):
    k = 1.0 + rng.uniform(-ampl, ampl)
    j = rng.uniform(-8, 8)
    return (int(max(0, min(255, base[0] * k + j))), int(max(0, min(255, base[1] * k))), int(max(0, min(255, base[2] * k - j))), 255)


def contour(forme: str, rng):
    """Contour d'une feuille, pétiole en (0, 0), pointe en (1, 0), largeur en y."""
    n = 36
    haut = []
    for i in range(n + 1):
        t = i / n
        base = math.sin(math.pi * t) ** 0.8
        if forme == "chene":
            w = 0.30 * base * (1.0 + 0.34 * math.sin(t * math.pi * 7.0))
        elif forme == "hetre":
            w = 0.31 * base * (1.0 + 0.03 * math.sin(t * math.pi * 16.0))
        elif forme == "peuplier":
            w = 0.46 * math.sin(math.pi * min(1.0, t * 1.15) ** 0.6) * (1.0 - t) ** 0.35
        else:  # buisson
            w = 0.34 * base
        haut.append((t, w))
    return haut + [(t, -w) for t, w in reversed(haut)]


def palme(rng):
    """Érable : cinq lobes pointus en étoile autour du pétiole."""
    pts = [(0.0, 0.0)]
    for ang, r in ((-115, 0.42), (-58, 0.72), (0, 1.0), (58, 0.72), (115, 0.42)):
        a = math.radians(ang)
        for da, k in ((-22, 0.45), (-9, 0.8), (-6, 0.68), (0, 1.0), (6, 0.68), (9, 0.8), (22, 0.45)):
            b = a + math.radians(da)
            pts.append((0.12 + r * k * math.cos(b) * 0.88, r * k * math.sin(b) * 0.88))
    return pts


def feuille(d, x, y, angle, longueur, forme, couleur, nervure, rng):
    c, s = math.cos(angle), math.sin(angle)
    pts = palme(rng) if forme == "erable" else contour(forme, rng)
    monde = [(x + (u * c - v * s) * longueur, y + (u * s + v * c) * longueur) for u, v in pts]
    d.polygon(monde, fill=couleur)
    d.line([(x, y), (x + c * longueur * 0.9, y + s * longueur * 0.9)], fill=nervure, width=max(1, SUR))
    for t in (0.3, 0.5, 0.68):
        for sens in (-1, 1):
            px, py = x + c * longueur * t, y + s * longueur * t
            a = angle + sens * 0.8
            d.line([(px, py), (px + math.cos(a) * longueur * 0.2, py + math.sin(a) * longueur * 0.2)], fill=nervure, width=max(1, SUR - 2))


def rameau_feuillu(d, rng, forme, vert):
    """Grappe de feuilles sur quelques brindilles partant du bas de la case."""
    t = CASE * SUR
    cx, cy = t * 0.5, t * 0.54
    bois = (74, 58, 42, 255)
    bouts = []
    for k in range(9):
        a = -math.pi / 2 + (k - 4) * 0.52 + rng.uniform(-0.15, 0.15)
        r = t * rng.uniform(0.22, 0.34)
        fin = (cx + math.cos(a) * r, cy + math.sin(a) * r)
        d.line([(cx, t * 0.9), (cx, cy), fin], fill=bois, width=SUR * 4, joint="curve")
        bouts.append((fin, a))
        # Ramilles latérales : la grappe reste ajourée, le bois se devine entre les feuilles.
        for u in (0.35, 0.6, 0.85):
            px, py = cx + (fin[0] - cx) * u, cy + (fin[1] - cy) * u
            b = a + rng.choice((-1, 1)) * rng.uniform(0.6, 1.2)
            bout = (px + math.cos(b) * t * 0.09, py + math.sin(b) * t * 0.09)
            d.line([(px, py), bout], fill=bois, width=SUR * 2)
    taille = {"chene": 0.078, "hetre": 0.068, "peuplier": 0.062, "erable": 0.074, "buisson": 0.052}[forme]
    n = {"chene": 380, "hetre": 470, "peuplier": 480, "erable": 350, "buisson": 750}[forme]
    for i in range(n):
        (fx, fy), a = bouts[i % len(bouts)]
        u = rng.random()
        # Vers le bout des brindilles surtout, en petits paquets : des trous restent entre eux.
        u = u ** 0.6
        x = cx + (fx - cx) * u + rng.gauss(0, t * 0.045)
        y = cy + (fy - cy) * u + rng.gauss(0, t * 0.045)
        if math.hypot(x - cx, y - cy) > t * 0.39:
            continue
        ang = a + rng.uniform(-1.3, 1.3)
        lumiere = 0.78 + 0.36 * (i / n)  # les dernières posées sont devant, plus claires
        base = tuple(int(v * lumiere) for v in vert)
        col = ton(base, rng)
        nerv = (min(255, int(col[0] * 1.22)), min(255, int(col[1] * 1.18)), int(col[2] * 1.05), 255)
        feuille(d, x, y, ang, t * taille * rng.uniform(0.75, 1.2), forme, col, nerv, rng)


def rameau_aiguilles(d, rng, vert, pin=False, plat=False):
    """Rameau de résineux : axe, ramilles, aiguilles. `plat` : aiguilles en deux rangs (sapin)."""
    t = CASE * SUR
    bois = (82, 60, 42, 255)

    def brin(x0, y0, a, lon, epais):
        x1, y1 = x0 + math.cos(a) * lon, y0 + math.sin(a) * lon
        d.line([(x0, y0), (x1, y1)], fill=bois, width=epais)
        pas = max(3.0 * SUR, lon / 70)
        s = 0.0
        while s < lon:
            px, py = x0 + math.cos(a) * s, y0 + math.sin(a) * s
            for sens in (-1, 1):
                if plat:
                    b, l = a + sens * rng.uniform(1.25, 1.55), t * 0.040
                else:
                    b, l = a + sens * rng.uniform(0.45, 1.25), t * 0.034
                lum = 0.75 + 0.45 * s / lon
                col = ton(tuple(int(v * lum) for v in vert), rng, 0.14)
                d.line([(px, py), (px + math.cos(b) * l, py + math.sin(b) * l)], fill=col, width=int(SUR * 2.4))
            s += pas

    if pin:
        for _ in range(26):
            x = t * 0.5 + rng.gauss(0, t * 0.16)
            y = t * 0.52 + rng.gauss(0, t * 0.15)
            d.line([(t * 0.5, t * 0.88), (x, y)], fill=bois, width=SUR * 4)
            axe = math.atan2(y - t * 0.88, x - t * 0.5)
            for _ in range(46):
                b = axe + rng.uniform(-1.7, 1.7)
                l = t * rng.uniform(0.07, 0.125)
                col = ton(vert, rng, 0.22)
                d.line([(x, y), (x + math.cos(b) * l, y + math.sin(b) * l)], fill=col, width=int(SUR * 1.7))
        return
    brin(t * 0.5, t * 0.96, -math.pi / 2, t * 0.86, SUR * 9)
    for i in range(9):
        u = 0.08 + 0.085 * i
        y = t * (0.96 - 0.86 * u)
        for sens in (-1, 1):
            a = -math.pi / 2 + sens * rng.uniform(0.85, 1.15)
            brin(t * 0.5, y, a, t * 0.40 * (1.0 - u) + t * 0.05, SUR * 4)


def case(essence: str) -> Image.Image:
    rng = random.Random(1000 + ESSENCES.index(essence))
    im = Image.new("RGBA", (CASE * SUR, CASE * SUR), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    if essence == "chene":
        rameau_feuillu(d, rng, "chene", (78, 112, 46))
    elif essence == "hetre":
        rameau_feuillu(d, rng, "hetre", (86, 124, 48))
    elif essence == "peuplier":
        rameau_feuillu(d, rng, "peuplier", (108, 138, 52))
    elif essence == "erable":
        rameau_feuillu(d, rng, "erable", (96, 128, 46))
    elif essence == "buisson":
        rameau_feuillu(d, rng, "buisson", (80, 108, 44))
    elif essence == "epicea":
        rameau_aiguilles(d, rng, (48, 86, 50))
    elif essence == "sapin":
        rameau_aiguilles(d, rng, (40, 78, 54), plat=True)
    else:
        rameau_aiguilles(d, rng, (60, 94, 58), pin=True)
    return im.resize((CASE, CASE), Image.LANCZOS)


def etaler(im: Image.Image, passes: int = 24) -> Image.Image:
    """Étale la couleur dans le vide : sans cela les niveaux de mip noircissent les bords des feuilles."""
    import numpy as np

    a = np.array(im).astype(np.float32)
    rgb, plein = a[..., :3], a[..., 3] > 8
    for _ in range(passes):
        somme, poids = np.zeros_like(rgb), np.zeros(plein.shape, np.float32)
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            p = np.roll(plein, (dy, dx), (0, 1))
            somme += np.roll(rgb, (dy, dx), (0, 1)) * p[..., None]
            poids += p
        neuf = (~plein) & (poids > 0)
        rgb[neuf] = somme[neuf] / poids[neuf][:, None]
        plein = plein | neuf
    moyenne = rgb[plein].mean(0)
    rgb[~plein] = moyenne
    return Image.fromarray(a.round().clip(0, 255).astype("uint8"), "RGBA")


def main() -> None:
    atlas = Image.new("RGBA", (CASE * 4, CASE * 2))
    for i, e in enumerate(ESSENCES):
        atlas.paste(etaler(case(e)), ((i % 4) * CASE, (i // 4) * CASE))
    SORTIE.parent.mkdir(parents=True, exist_ok=True)
    atlas.save(SORTIE, optimize=True)
    print(f"{SORTIE} : {atlas.size}, {SORTIE.stat().st_size // 1024} Ko")


if __name__ == "__main__":
    main()
