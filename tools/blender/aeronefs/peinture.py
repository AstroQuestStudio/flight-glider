"""Peinture procédurale de l'atlas : couleur, rugosité, métal et relief, en coordonnées réelles (mètres)."""

from __future__ import annotations

import math
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ICI = Path(__file__).resolve().parent
RACINE = ICI.parents[2]
BLANC = (0.955, 0.955, 0.945)


def trait(d, larg, px):
    """Couverture d'un trait de largeur `larg` à la distance d (bord lissé sur un texel)."""
    return np.clip(0.5 + (0.5 * larg - np.abs(d)) / px, 0, 1) * np.minimum(1, larg / px + 0.35)


def dedans(d, px):
    """Couverture d'une région d > 0."""
    return np.clip(0.5 + d / px, 0, 1)


def _police(t):
    return ImageFont.truetype(str(RACINE / "assets/fonts/Barlow-Bold.ttf"), t)


@lru_cache(None)
def texte(s, h=256):
    f = _police(h)
    b = f.getbbox(s)
    im = Image.new("L", (b[2] - b[0] + 8, b[3] - b[1] + 8), 0)
    ImageDraw.Draw(im).text((4 - b[0], 4 - b[1]), s, font=f, fill=255)
    return np.asarray(im, np.float32) / 255


def bilin(img, u, v):
    """Échantillonne img (H, W[, C]) ; u à droite, v vers le bas, dans [0, 1] ; 0 au dehors."""
    H, W = img.shape[:2]
    x, y = u * (W - 1), v * (H - 1)
    ok = (x >= 0) & (y >= 0) & (x <= W - 1) & (y <= H - 1)
    x, y = np.clip(x, 0, W - 1.001), np.clip(y, 0, H - 1.001)
    i, j = y.astype(int), x.astype(int)
    a, b = y - i, x - j
    if img.ndim == 3:
        a, b = a[:, None], b[:, None]
    r = (img[i, j] * (1 - a) * (1 - b) + img[i + 1, j] * a * (1 - b) + img[i, j + 1] * (1 - a) * b
         + img[i + 1, j + 1] * a * b)
    return r * (ok[:, None] if img.ndim == 3 else ok)


def marque(s, a, b, haut, u0, v0, px=None):
    """Masque du texte s : a = abscisse de lecture (m), b = hauteur (m), centré en (u0, v0), lettres de `haut` m.

    La lettre est dessinée à la finesse de l'atlas (un texel = un pixel) : bords lissés, sans crénelage."""
    m = texte(s, 256 if px is None or not len(px) else int(np.clip(1.2 * haut / np.median(px), 24, 512)))
    larg = haut * m.shape[1] / m.shape[0]
    return bilin(m, (a - u0) / larg + 0.5, 0.5 - (b - v0) / haut)


@lru_cache(None)
def image_planche(larg, haut, n_grand=3):
    """Planche de bord : anémomètre, altimètre, variomètre, compas, bille, radio, calculateur (cadrans génériques)."""
    S = 1400
    W, H = int(larg * S), int(haut * S)
    im = Image.new("RGB", (W, H), (20, 21, 24))
    d = ImageDraw.Draw(im)
    r = 0.040 * S

    def cadran(x, y, r, genre):
        d.ellipse((x - r * 1.14, y - r * 1.14, x + r * 1.14, y + r * 1.14), fill=(9, 9, 10), outline=(70, 72, 76), width=5)
        d.ellipse((x - r, y - r, x + r, y + r), fill=(4, 4, 5), outline=(120, 122, 126), width=3)
        n, a0, a1 = {"vit": (13, -90, 230), "alt": (10, -90, 234), "var": (11, 30, 330), "g": (9, -240, 60)}[genre]
        if genre == "vit":
            for c, x0, x1 in (((60, 170, 70), 10, 130), ((225, 190, 30), 130, 195), ((210, 40, 35), 195, 203)):
                d.arc((x - r * .93, y - r * .93, x + r * .93, y + r * .93), x0 - 60, x1 - 60, fill=c, width=int(r * .10))
        for k in range(n):
            a = math.radians(a0 + (a1 - a0) * k / (n - 1))
            c, s = math.cos(a), math.sin(a)
            d.line((x + c * r * .70, y + s * r * .70, x + c * r * .92, y + s * r * .92), fill=(240, 240, 235), width=5)
            t = str(k if genre != "var" else abs(k - 5))
            f = _police(int(r * .26))
            b = f.getbbox(t)
            d.text((x + c * r * .52 - (b[2] + b[0]) / 2, y + s * r * .52 - (b[3] + b[1]) / 2), t, font=f, fill=(235, 235, 230))
        a = math.radians({"vit": -30, "alt": -140, "var": 180, "g": -120}[genre])
        c, s = math.cos(a), math.sin(a)
        d.line((x - c * r * .2, y - s * r * .2, x + c * r * .82, y + s * r * .82), fill=(250, 250, 250), width=8)
        d.ellipse((x - r * .09, y - r * .09, x + r * .09, y + r * .09), fill=(30, 30, 32))

    cx = W / 2
    e = min(0.098 * S, W * .30)
    cadran(cx - e, H * .24, r, "vit")
    cadran(cx + e, H * .24, r, "alt")
    cadran(cx, H * .20, r, "var")
    cadran(cx - e * .82, H * .47, r * .72, "var")
    cadran(cx + e * .82, H * .47, r * .72, "g")
    x0, x1, y0, y1 = cx - .034 * S, cx + .034 * S, H * .36, H * .56
    d.rounded_rectangle((x0 - 8, y0 - 8, x1 + 8, y1 + 8), 12, fill=(8, 8, 9), outline=(70, 70, 74), width=3)
    d.rectangle((x0, y0, x1, y1), fill=(14, 46, 60))
    d.line((x0 + 10, y1 - 20, cx, y0 + 30, x1 - 12, y1 - 34), fill=(90, 225, 170), width=6)
    d.ellipse((cx - 9, cx - 9 - cx + (y0 + y1) / 2, cx + 9, (y0 + y1) / 2 + 9), fill=(255, 210, 60))
    ry = H * .68
    d.rounded_rectangle((cx - .03 * S, ry - .022 * S, cx + .03 * S, ry + .022 * S), 8, fill=(10, 10, 11), outline=(80, 80, 84), width=3)
    f = _police(int(.020 * S))
    d.text((cx - .024 * S, ry - .014 * S), "123.50", font=f, fill=(255, 150, 40))
    for k in range(4):
        x = cx - .024 * S + k * .016 * S
        d.ellipse((x - 9, H * .80 - 9, x + 9, H * .80 + 9), fill=(150, 152, 156))
    return np.asarray(im, np.float32) / 255


@lru_cache(None)
def texture_pilote():
    return np.asarray(Image.open(ICI / "pilotes/pilote_tex.png").convert("RGB"), np.float32) / 255


def bruit(P, f, graine=0):
    """Bruit de valeur lisse en 3D (trilinéaire), dans [0, 1]."""
    r = np.random.default_rng(graine).random((32, 32, 32), np.float32)
    q = P * f + 100
    i = np.floor(q).astype(int)
    t = q - i
    t = t * t * (3 - 2 * t)
    v = 0
    for a in (0, 1):
        for b in (0, 1):
            for c in (0, 1):
                w = (t[:, 0] if a else 1 - t[:, 0]) * (t[:, 1] if b else 1 - t[:, 1]) * (t[:, 2] if c else 1 - t[:, 2])
                v = v + w * r[(i[:, 0] + a) % 32, (i[:, 1] + b) % 32, (i[:, 2] + c) % 32]
    return v


class Toile:
    """Vue d'une pièce : les texels qu'elle occupe, avec accumulation de peinture."""

    def __init__(self, tr, ip):
        self.m = tr.id == ip
        self.P, self.N, self.A = tr.P[self.m].astype(float), tr.N[self.m].astype(float), tr.A[self.m].astype(float)
        self.px = tr.px[self.m].astype(float)
        n = len(self.P)
        self.c, self.r, self.me, self.h = np.zeros((n, 3)), np.zeros(n), np.zeros(n), np.zeros(n)

    def teinte(self, k, couleur, r=None, metal=None):
        k = np.clip(k, 0, 1)
        self.c += (np.asarray(couleur, float) - self.c) * k[:, None]
        if r is not None:
            self.r += (r - self.r) * k
        if metal is not None:
            self.me += (metal - self.me) * k

    def fonce(self, k):
        self.c *= (1 - np.clip(k, 0, 1))[:, None]

    def joint(self, d, larg=0.0025, prof=0.0006, force=0.42):
        """Ligne de joint : rainure en relief, fond un peu sale."""
        k = trait(d, larg, self.px)
        self.fonce(force * k)
        self.r += 0.25 * k
        self.h -= prof * np.exp(-(d / np.maximum(larg * .7, self.px * .8)) ** 2)

    def ruban(self, d, larg, ep=0.0002):
        """Bande adhésive ou lèvre de mylar : à peine plus mate et un peu épaisse."""
        k = trait(d, larg, self.px)
        self.c *= (1 - 0.045 * k)[:, None]
        self.r += 0.12 * k
        self.h += ep * k


def peindre(tr, atelier_specifique):
    """Applique la peinture de base de chaque pièce puis la peinture propre à l'appareil."""
    T = tr.taille
    base, rugo, metal, haut = np.full((T, T, 3), .8, np.float32), np.full((T, T), .5, np.float32), np.zeros((T, T), np.float32), np.zeros((T, T), np.float32)
    for ip, p in enumerate(tr.pieces):
        t = Toile(tr, ip)
        if not len(t.P):
            continue
        st = p.style
        sombre = p.mat[0] == "Mat_Dark"
        t.c[:] = st.get("couleur", GRIS if sombre else BLANC)
        t.r[:] = st.get("rugosite", 0.6 if sombre else 0.17)
        t.me[:] = st.get("metal", 0.0)
        if not sombre:
            t.c *= (0.985 + 0.03 * (bruit(t.P, 1.3) - .5))[:, None]
            t.r += 0.05 * (bruit(t.P, 6.0, 2) - .5)
        if p.tag == "planche":
            L, H = st["dims"]
            im = image_planche(L, H)
            t.c = bilin(im, t.A[:, 0] / L + .5, .5 - (t.A[:, 1]) / H) ** 2.2 * .9 + .006
            t.r[:] = 0.42
        elif p.tag == "poste":
            if "planche_uv" in st:
                t.c = bilin(st["planche_uv"], t.A[:, 0], t.A[:, 1]) ** 2.2
        elif p.tag == "pilote":
            im = texture_pilote()
            u, v = t.A[:, 0] % 1.0, 1 - t.A[:, 1] % 1.0
            c = bilin(im, u, v)
            chem = (u > .27) & (u < .69) & (v > .56) & (v < .95)
            lum = c.mean(1)
            c[chem] = np.asarray(st["chemise"]) * (lum[chem] / .22)[:, None]
            t.c = np.clip(c * 1.5, 0.02, 1) ** 1.8
            t.r[:] = 0.85
        elif p.tag == "tissu":
            q = t.P * 55
            t.h += 0.0006 * np.sin(q[:, 0] * 2 * np.pi) * np.sin(q[:, 1] * 2 * np.pi)
            t.c *= (0.85 + 0.3 * bruit(t.P, 30))[:, None]
        elif p.tag == "gorge":
            t.c[:] = 0.42
            t.r[:] = 0.7
        elif p.tag == "pneu":
            x = t.P[:, 0] - st["cx"]
            for k in st.get("rainures", ()):
                t.joint(x - k, 0.004, 0.002, 0.5)
            t.c *= (0.8 + .5 * bruit(t.P, 25))[:, None]
        atelier_specifique(t, p)
        m = t.m
        base[m], rugo[m], metal[m], haut[m] = np.clip(t.c, 0, 1), np.clip(t.r, .04, 1), np.clip(t.me, 0, 1), t.h
    # L'atlas de couleur est en sRGB : les couleurs ci-dessus sont linéaires, sauf les images déjà converties.
    srgb = np.where(base <= .0031308, base * 12.92, 1.055 * np.maximum(base, 1e-6) ** (1 / 2.4) - .055)
    return srgb.astype(np.float32), rugo, metal, haut


GRIS = (0.05, 0.052, 0.058)
