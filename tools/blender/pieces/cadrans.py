"""Cadrans, écrans et plaquettes du poste, dessinés aux graduations réelles, sans marque de fabricant.

Angles en degrés dans le sens horaire vu du pilote, 0 = vers le haut. Chaque cadran occupe une case de l'atlas 4 x 4.
"""

from __future__ import annotations

import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

RACINE = Path(__file__).resolve().parents[3]
CASE, SUR = 512, 2
BLANC, NOIR = (238, 238, 232), (11, 11, 12)
VERT, JAUNE, ROUGE = (28, 128, 62), (238, 200, 20), (205, 28, 24)

# Anémomètre à échelle étalée sur 510 degrés (30-300 km/h) : (km/h, degrés depuis le zéro placé en bas).
BADIN = [(0, 0), (40, 21.6 / 40 * 40 + 8.6), (55.8, 59.3), (60, 83.4), (70, 114.5), (80, 140.7), (90, 165.8), (100, 189.6),
         (110, 210), (120, 228), (130, 244), (140, 261), (150, 280), (160, 294), (170, 314), (180, 331), (190, 347), (200, 363),
         (210, 378), (220, 392), (230, 410), (240, 425), (250, 441), (260, 460), (270, 475), (280, 488), (290, 500), (300, 510)]
VARIO80 = [(-5, -135), (0, 0), (5, 135)]


def badin(v):
    return float(np.interp(v, [p[0] for p in BADIN], [p[1] for p in BADIN]))


def police(t, gras=True):
    return ImageFont.truetype(str(RACINE / "assets/fonts" / ("Barlow-Bold.ttf" if gras else "Barlow-Medium.ttf")), int(t))


class Case:
    def __init__(self, fond=NOIR, w=CASE, h=CASE):
        self.w, self.h = w * SUR, h * SUR
        self.im = Image.new("RGB", (self.w, self.h), fond)
        self.d = ImageDraw.Draw(self.im)
        self.R = min(self.w, self.h) / 2
        self.c = (self.w / 2, self.h / 2)

    def pt(self, a, r):
        t = math.radians(a)
        return self.c[0] + math.sin(t) * r * self.R, self.c[1] - math.cos(t) * r * self.R

    def trait(self, a, r0, r1, larg=0.02, coul=BLANC):
        (x0, y0), (x1, y1) = self.pt(a, r0), self.pt(a, r1)
        dx, dy = x1 - x0, y1 - y0
        l = math.hypot(dx, dy) or 1
        n = (-dy / l * larg * self.R / 2, dx / l * larg * self.R / 2)
        self.d.polygon([(x0 + n[0], y0 + n[1]), (x1 + n[0], y1 + n[1]), (x1 - n[0], y1 - n[1]), (x0 - n[0], y0 - n[1])], fill=coul)

    def arc(self, a0, a1, r, larg, coul):
        k = [a0 + (a1 - a0) * i / 90 for i in range(91)]
        self.d.polygon([self.pt(a, r + larg / 2) for a in k] + [self.pt(a, r - larg / 2) for a in k[::-1]], fill=coul)

    def mot(self, s, a, r, t, coul=BLANC, gras=True, tourne=None):
        self.ecrit(s, *self.pt(a, r), t, coul, gras, tourne)

    def ecrit(self, s, x, y, t, coul=BLANC, gras=True, tourne=None, ancre="m"):
        f = police(t * self.R, gras)
        b = f.getbbox(s)
        if tourne:
            m = Image.new("L", (b[2] + 20, b[3] + 20), 0)
            ImageDraw.Draw(m).text((10, 10), s, font=f, fill=255)
            m = m.rotate(-tourne, expand=True, resample=Image.BICUBIC)
            self.im.paste(Image.new("RGB", m.size, coul), (int(x - m.width / 2), int(y - m.height / 2)), m)
        else:
            dx = {"m": (b[0] + b[2]) / 2, "g": b[0], "d": b[2]}[ancre]
            self.d.text((x - dx, y - (b[1] + b[3]) / 2), s, font=f, fill=coul)

    def fin(self, voile=True):
        if voile:  # fond noir mat à peine nuancé vers le bord
            a = np.asarray(self.im, np.float32)
            y, x = np.mgrid[0:self.h, 0:self.w]
            r = np.hypot((x - self.c[0]) / self.R, (y - self.c[1]) / self.R)
            a *= (1.0 - 0.22 * np.clip(r - .55, 0, 1) ** 1.2)[..., None]
            self.im = Image.fromarray(a.clip(0, 255).astype(np.uint8))
        return self.im.resize((self.w // SUR, self.h // SUR), Image.LANCZOS)


# Marques de l'anémomètre : bas de l'arc vert, haut du vert (manœuvre), vitesse à ne pas dépasser, approche conseillée (km/h).
ASK21 = (80, 180, 280, 90)


def anemometre(limites=ASK21):
    bas, man, vne, app = limites
    c = Case()
    z = lambda v: 180 + badin(v)
    c.arc(z(0) + 2, z(bas), .93, .018, BLANC)
    c.arc(z(bas), z(man), .93, .055, VERT)
    # Deux spires : jusqu'à 195 km/h sur la couronne extérieure, au-delà sur la spire intérieure.
    c.arc(z(man), z(195), .93, .055, JAUNE)
    c.arc(z(195), z(vne), .565, .045, JAUNE)
    c.trait(z(195), .54, .957, .016, JAUNE)
    for v in range(0, 200, 10):
        if v in (10, 20, 30):
            continue
        g = v % 20 == 0
        c.trait(z(v), .83 if g else .87, .96, .026 if g else .018)
    for v in range(200, 301, 10):
        g = v % 50 == 0
        c.trait(z(v), .47 if g else .51, .59, .022 if g else .015)
    for v in (40, 60, 80, 100, 120, 140, 160, 180):
        c.mot(str(v), z(v), .725, .105)
    for v in (200, 250, 300):
        c.mot(str(v), z(v), .355, .110)
    c.trait(z(vne), .44, .63, .038, ROUGE)
    # Vitesse d'approche : triangle jaune.
    a = z(app)
    c.d.polygon([c.pt(a, .84), c.pt(a - 4.6, .985), c.pt(a + 4.6, .985)], fill=(240, 205, 25))
    c.ecrit("km/h", c.c[0], c.c[1] - .17 * c.R, .085)
    return c.fin()


def altimetre():
    """Aiguille longue : 1 000 m par tour ; courte : 10 km par tour. Zéro en bas."""
    c = Case()
    for k in range(50):
        g = k % 5 == 0
        c.trait(180 + k * 7.2, .80 if g else .88, .97, .034 if g else .015)
    for k in range(10):
        c.mot(str(k), 180 + 36 * k, .655, .185)
    c.ecrit("100 m", c.c[0], c.c[1] - .20 * c.R, .075)
    c.ecrit("km", c.c[0], c.c[1] - .33 * c.R, .10)
    # Fenêtre de calage.
    x, y, w, h = c.c[0] + .36 * c.R, c.c[1], .15 * c.R, .075 * c.R
    c.d.rounded_rectangle((x - w, y - h, x + w, y + h), 8, fill=(228, 228, 222), outline=(70, 70, 72), width=6)
    c.ecrit("1013", x, y, .10, NOIR)
    c.ecrit("hPa", x, y + .15 * c.R, .065)
    return c.fin()


def variometre():
    c = Case()
    for v in np.arange(-5, 5.01, .5):
        g = abs(v - round(v)) < .01
        c.trait(-90 + 27 * v, .76 if g else .85, .97, .040 if g else .018)
    for v in range(-5, 6):
        c.mot(str(abs(v)), -90 + 27 * v, .61, .17)
    c.ecrit("m/s", c.c[0] + .56 * c.R, c.c[1], .10)
    c.ecrit("+", c.c[0] - .30 * c.R, c.c[1] - .20 * c.R, .16)
    c.ecrit("–", c.c[0] - .30 * c.R, c.c[1] + .20 * c.R, .16)
    return c.fin()


def vario_electrique():
    c = Case()
    for v in np.arange(-5, 5.01, .5):
        g = abs(v - round(v)) < .01
        c.trait(-90 + 24 * v, .74 if g else .83, .95, .050 if g else .022)
    for v in range(-4, 5, 2):
        c.mot(str(abs(v)), -90 + 24 * v, .57, .19)
    c.ecrit("m/s", c.c[0] + .50 * c.R, c.c[1] - .28 * c.R, .12)
    x, y = c.c[0] + .40 * c.R, c.c[1] + .04 * c.R
    c.d.rounded_rectangle((x - .30 * c.R, y - .14 * c.R, x + .30 * c.R, y + .14 * c.R), 14, fill=(150, 163, 140), outline=(50, 50, 52), width=6)
    c.ecrit("+0.0", x, y, .20, (18, 22, 18))
    return c.fin()


def bille_aiguille():
    c = Case()
    for a, w in ((-26, .10), (0, .17), (26, .10)):
        c.trait(a, .62, .80, w)
    c.ecrit("L", c.c[0] - .60 * c.R, c.c[1] - .60 * c.R, .15)
    c.ecrit("R", c.c[0] + .60 * c.R, c.c[1] - .60 * c.R, .15)
    # Tube de bille.
    k = np.linspace(-34, 34, 40)
    r = lambda a, q: (c.c[0] + math.sin(math.radians(a)) * q * c.R, c.c[1] - .72 * c.R + math.cos(math.radians(a)) * q * c.R)
    c.d.polygon([r(a, 1.23) for a in k] + [r(a, .99) for a in k[::-1]], fill=(212, 210, 196))
    for a in (-8.5, 8.5):
        p, q = r(a, 1.235), r(a, .985)
        c.d.line((*p, *q), fill=(15, 15, 15), width=int(.022 * c.R))
    c.ecrit("2 MIN", c.c[0], c.c[1] + .70 * c.R, .10)
    return c.fin()


def radio():
    c = Case((14, 14, 15))
    R, (x, y) = c.R, c.c
    c.d.rounded_rectangle((x - .56 * R, y - .42 * R, x + .56 * R, y + .20 * R), 16, fill=(34, 60, 74), outline=(4, 4, 5), width=10)
    c.ecrit("123.500", x, y - .24 * R, .25, (205, 238, 246))
    c.ecrit("122.800", x + .1 * R, y + .05 * R, .17, (150, 196, 208))
    c.ecrit("SBY", x - .40 * R, y + .05 * R, .10, (150, 196, 208))
    for s, a in (("SQL", -.52), ("MEM", 0), ("MHz", .52)):
        c.ecrit(s, x + a * R * .8, y + .32 * R, .085)
    c.ecrit("VOL", x - .5 * R, y + .80 * R, .085)
    return c.fin(False)


def flarm():
    c = Case((13, 13, 14), 512, 256)
    x, y = c.w * .70, c.h * .5
    for k in range(12):
        a = math.radians(k * 30)
        q = .72 * c.R
        px, py = x + math.sin(a) * q, y - math.cos(a) * q
        c.d.ellipse((px - .06 * c.R, py - .06 * c.R, px + .06 * c.R, py + .06 * c.R), fill=(58, 26, 22))
    c.d.polygon([(x, y - .26 * c.R), (x - .15 * c.R, y + .2 * c.R), (x + .15 * c.R, y + .2 * c.R)], outline=(120, 120, 122), width=5)
    for i, s in enumerate(("RX", "TX", "GPS", "PWR")):
        py = c.h * (.2 + .2 * i)
        c.d.ellipse((c.w * .10 - 18, py - 18, c.w * .10 + 18, py + 18), fill=(40, 190, 70) if i != 1 else (34, 70, 40))
        c.ecrit(s, c.w * .16, py, .17, ancre="g")
    for i in range(5):
        c.d.rectangle((c.w * .41, c.h * (.24 + .12 * i) - 9, c.w * .45, c.h * (.24 + .12 * i) + 9), fill=(58, 26, 22) if i != 2 else (110, 110, 112))
    return c.fin(False)


def moyenneur():
    c = Case()
    for v in np.arange(-5, 5.01, 1):
        c.trait(-90 + 24 * v, .74, .95, .050)
    for v in (-4, -2, 0, 2, 4):
        c.mot(str(abs(v)), -90 + 24 * v, .56, .19)
    c.ecrit("m/s", c.c[0] + .45 * c.R, c.c[1], .13)
    return c.fin()


def rose_compas():
    """Bande déroulée : 360 degrés sur la largeur (les caps lus par la fenêtre arrière de la rose croissent vers la gauche)."""
    w, h = 2048, 128
    im = Image.new("RGB", (w * 2, h * 2), (12, 12, 13))
    d = ImageDraw.Draw(im)
    f = police(118)
    for k in range(0, 360, 5):
        x = (1 - k / 360) * w * 2 % (w * 2)
        l = 78 if k % 10 == 0 else 46
        d.rectangle((x - 5, 2 * h - l, x + 5, 2 * h), fill=BLANC)
        if k % 30 == 0:
            s = {0: "N", 90: "E", 180: "S", 270: "W"}.get(k, str(k // 10))
            b = f.getbbox(s)
            for dx in (0, w * 2):
                d.text((x + dx - (b[0] + b[2]) / 2 - (w * 2 if x > w else 0) * 0, 14 - b[1]), s, font=f, fill=BLANC)
    return im.resize((w, h), Image.LANCZOS)


def plaquette_vitesses():
    """Contenu des limites publiées de l'ASK 21 (manuel de vol) ; les masses propres à un appareil restent vierges."""
    c = Case((12, 12, 13), 512, 512)
    R = c.R
    d = c.d
    d.rounded_rectangle((8, 8, c.w - 9, c.h - 9), 26, outline=BLANC, width=8)
    c.ecrit("ASK 21", 40, 62, .16, ancre="g")
    c.ecrit("DATA AND LOADING", c.w - 40, 62, .085, ancre="d")
    d.line((30, 118, c.w - 30, 118), fill=BLANC, width=5)
    l = [("Max. mass", "600 kg"), ("VNE calm air", "280 km/h"), ("Rough air", "200 km/h"), ("Manoeuvring", "180 km/h"),
         ("Aerotow", "180 km/h"), ("Winch launch", "150 km/h"), ("Weak link winch", "1000 daN"), ("Weak link aerotow", "600 daN")]
    for i, (a, b) in enumerate(l):
        y = 172 + i * 72
        c.ecrit(a, 40, y, .098, gras=False, ancre="g")
        d.rectangle((c.w - 372, y - 31, c.w - 40, y + 31), outline=BLANC, width=4)
        c.ecrit(b, c.w - 56, y, .098, ancre="d")
    y = 172 + 8 * 72
    c.ecrit("Front seat  min / max", 40, y, .085, gras=False, ancre="g")
    d.rectangle((c.w - 372, y - 28, c.w - 40, y + 28), fill=BLANC)
    y += 66
    c.ecrit("Rear seat  max", 40, y, .085, gras=False, ancre="g")
    d.rectangle((c.w - 372, y - 28, c.w - 40, y + 28), fill=BLANC)
    c.ecrit("Tyre  main 2.7 bar", 40, y + 76, .085, gras=False, ancre="g")
    return c.fin(False)


def plaquette_controle():
    c = Case((12, 12, 13))
    d = c.d
    d.rounded_rectangle((8, 8, c.w - 9, c.h - 9), 26, outline=BLANC, width=8)
    c.ecrit("PRE TAKE-OFF CHECK", c.w / 2, 66, .125)
    d.line((30, 118, c.w - 30, 118), fill=BLANC, width=5)
    l = ["Tail dolly removed", "Parachute, static line", "Harness tight", "Controls free", "Airbrakes closed, locked", "Trim set",
         "Ballast, loading", "Altimeter, radio", "Wind", "Canopies locked", "Launch failure plan"]
    for i, s in enumerate(l):
        c.ecrit(f"{i + 1}", 84, 168 + i * 77, .105, ancre="d")
        c.ecrit(s, 116, 168 + i * 77, .105, gras=False, ancre="g")
    return c.fin(False)


CASES = ["anemometre", "altimetre", "variometre", "vario_electrique", "bille_aiguille", "radio", "flarm", "moyenneur",
         "plaquette_vitesses", "plaquette_controle"]


def plaquette_type(nom, lignes):
    """Plaquette de limites d'un autre type : lignes = [(libellé, valeur)] ; seules des valeurs publiées y figurent."""
    c = Case((12, 12, 13), 512, 512)
    d = c.d
    d.rounded_rectangle((8, 8, c.w - 9, c.h - 9), 26, outline=BLANC, width=8)
    c.ecrit(nom, 40, 70, .17, ancre="g")
    d.line((30, 130, c.w - 30, 130), fill=BLANC, width=5)
    for i, (a, b) in enumerate(lignes):
        y = 200 + i * 92
        c.ecrit(a, 40, y, .11, gras=False, ancre="g")
        d.rectangle((c.w - 390, y - 37, c.w - 40, y + 37), outline=BLANC, width=4)
        c.ecrit(b, c.w - 56, y, .11, ancre="d")
    return c.fin(False)


def atlas(limites=ASK21, plaquette=None):
    """Atlas 2048 x 2048 et fonction uv(nom, x, y) avec x, y dans [-1, 1] sur la case (y vers le haut)."""
    A = Image.new("RGB", (2048, 2048), NOIR)
    pos = {}
    for i, n in enumerate(CASES):
        im = anemometre(limites) if n == "anemometre" else (
            plaquette_type(*plaquette) if n == "plaquette_vitesses" and plaquette else globals()[n]())
        x, y = (i % 4) * CASE, (i // 4) * CASE
        A.paste(im, (x, y))
        pos[n] = (x, y, im.width, im.height)
    A.paste(rose_compas(), (0, 1920))
    pos["rose"] = (0, 1920, 2048, 128)

    def uv(nom, x, y):
        x0, y0, w, h = pos[nom]
        e = 0.0 if nom == "rose" else 1.0
        return np.stack([(x0 + e + (np.asarray(x) * .5 + .5) * (w - 2 * e)) / 2048,
                         (y0 + e + (.5 - np.asarray(y) * .5) * (h - 2 * e)) / 2048], -1)

    return A, uv


if __name__ == "__main__":
    import sys

    atlas()[0].save(sys.argv[1])
