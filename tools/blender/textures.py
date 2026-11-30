"""Génère les textures du cockpit (Python système : NumPy + Pillow, PAS le Python de Blender).

Usage :  python tools/blender/textures.py
Sorties dans assets/textures/ :
  scratches_normal.png               normale des micro-rayures (1024 px, répétable)
  scratches_roughness.png            rugosité pour la vitre (base ~0,04, rayures, trait de poussière)
  scratches_roughness_panel.png      rugosité pour panel_dark (base ~0,60)
  scratches_roughness_carbon.png     rugosité pour carbon (base ~0,35)
  carbon_weave.jpg                   couleur du carbone tissé (sergé 2x2, répétable)
  dial_asi.png dial_alt.png dial_vario.png dial_compass.png dial_slip.png   cadrans 512 px
  compass_rose.png                   rose mobile du compas (512 px)
  screen_main.png                    petit écran (512 x 256)

Tout est généré par script, sans licence tierce. Graine fixe : résultat reproductible.
Les valeurs des cadrans sont NON VÉRIFIÉES (planeur générique) : voir README.md.
"""
import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

RACINE = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
DOSSIER = os.path.join(RACINE, "assets", "textures")
os.makedirs(DOSSIER, exist_ok=True)

N = 1024
rng = np.random.default_rng(20261130)

# ---------------------------------------------------------------- rayures

def lignes_rayures(nb, long_min, long_max, force_min, force_max, taille=N, graine=1):
    """Image 'L' (0..255) de traits fins orientés au hasard, répétable (dessin avec repli)."""
    r = np.random.default_rng(graine)
    S = 2  # sur-échantillonnage
    img = Image.new("L", (taille * S, taille * S), 0)
    d = ImageDraw.Draw(img)
    T = taille * S
    for _ in range(nb):
        x, y = r.uniform(0, T, 2)
        ang = r.uniform(0, math.pi)
        # orientation privilégiée : un peu de cohérence (essuyage) + beaucoup de hasard
        if r.random() < 0.35:
            ang = r.normal(0.6, 0.15)
        L = r.uniform(long_min, long_max) * S
        f = int(r.uniform(force_min, force_max))
        dx, dy = math.cos(ang) * L, math.sin(ang) * L
        for ox in (-T, 0, T):
            for oy in (-T, 0, T):
                d.line((x + ox, y + oy, x + dx + ox, y + dy + oy), fill=f, width=1)
    img = img.filter(ImageFilter.GaussianBlur(0.7))
    return np.asarray(img.resize((taille, taille), Image.LANCZOS), dtype=np.float32) / 255.0


def voronoi_f1(taille=N, cellules=48, graine=2):
    """Distance au point de Voronoï le plus proche (répétable), normalisée 0..1."""
    r = np.random.default_rng(graine)
    pts = r.random((cellules, cellules, 2))
    c = taille / cellules
    ys, xs = np.mgrid[0:taille, 0:taille].astype(np.float32)
    gx = (xs / c)
    gy = (ys / c)
    ix = np.floor(gx).astype(int)
    iy = np.floor(gy).astype(int)
    best = np.full((taille, taille), 9.0, dtype=np.float32)
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            cx = (ix + dx) % cellules
            cy = (iy + dy) % cellules
            px = ix + dx + pts[cy, cx, 0]
            py = iy + dy + pts[cy, cx, 1]
            dist = np.hypot(gx - px, gy - py)
            best = np.minimum(best, dist)
    return np.clip(best / 0.9, 0, 1)


def hauteur_rayures():
    fines = lignes_rayures(1100, 8, 60, 40, 140, graine=11)
    longues = lignes_rayures(160, 80, 340, 90, 255, graine=12)
    vor = voronoi_f1()
    # relief : rayures creusées + grain de Voronoï très doux (peau d'orange)
    h = -(0.45 * fines + 0.55 * longues) + 0.03 * vor
    return h, fines, longues, vor


def normale_depuis_hauteur(h, force):
    gx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * 0.5
    gy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) * 0.5
    nx = -gx * force
    ny = gy * force   # V inversé : PNG en haut = V=1
    nz = np.ones_like(h)
    n = np.sqrt(nx * nx + ny * ny + nz * nz)
    rgb = np.stack([nx / n, ny / n, nz / n], axis=-1) * 0.5 + 0.5
    q = (np.clip(rgb, 0, 1) * 255 + 0.5).astype(np.uint8) // 8 * 8 + 4  # quantifié : PNG bien plus petit
    q[..., 2] = np.maximum(q[..., 2], 200)
    return Image.fromarray(q, "RGB")


def trait_poussiere(taille=N):
    """Bande de poussière fine et irrégulière, répétable."""
    img = Image.new("L", (taille, taille), 0)
    d = ImageDraw.Draw(img)
    pts = []
    for i in range(0, taille + 1, 16):
        pts.append((i, taille * 0.32 + 24 * math.sin(i / taille * 2 * math.pi * 1.0)
                    + 6 * math.sin(i * 0.11)))
    for k, w in ((15, 70), (7, 130), (3, 255)):
        d.line(pts, fill=w, width=k, joint="curve")
    img = img.filter(ImageFilter.GaussianBlur(3))
    a = np.asarray(img, dtype=np.float32) / 255.0
    grain = np.random.default_rng(5).random((taille, taille)).astype(np.float32)
    return a * (0.5 + 0.5 * grain)


def sauver_gris(arr, nom):
    im = Image.fromarray((np.clip(arr, 0, 1) * 255 + 0.5).astype(np.uint8) // 4 * 4, "L")
    im.save(os.path.join(DOSSIER, nom), optimize=True)


def generer_rayures():
    h, fines, longues, vor = hauteur_rayures()
    normale_depuis_hauteur(h, 9.0).save(os.path.join(DOSSIER, "scratches_normal.png"), optimize=True)
    rayure = np.clip(0.6 * fines + longues, 0, 1)
    poussiere = trait_poussiere()
    # vitre : très lisse, rayures plus rugueuses, poussière nette
    glass = 0.02 + 0.10 * rayure + 0.14 * poussiere + 0.01 * vor
    sauver_gris(glass, "scratches_roughness.png")
    # plastique mat : base 0,60, les rayures polissent légèrement (plus lisse)
    panel = 0.60 - 0.10 * rayure + 0.05 * (vor - 0.5)
    sauver_gris(panel, "scratches_roughness_panel.png")
    # carbone verni : base 0,35, rayures plus mates
    carbon = 0.35 + 0.22 * rayure + 0.03 * (vor - 0.5)
    sauver_gris(carbon, "scratches_roughness_carbon.png")


# ---------------------------------------------------------------- carbone

def generer_carbone():
    taille = 1024
    periodes = 56
    p = taille / periodes
    ys, xs = np.mgrid[0:taille, 0:taille].astype(np.float32)
    u = (xs / p) % 1.0
    v = (ys / p) % 1.0
    iu = np.floor(xs / p).astype(int)
    iv = np.floor(ys / p).astype(int)
    # sergé 2x2 : un fil de chaîne passe dessus si (iu + iv) % 4 < 2
    dessus_chaine = ((iu + iv) % 4) < 2
    # éclat le long du fil : chaîne = verticale, trame = horizontale
    profil_c = np.sin(np.pi * u) ** 1.5  # fil vertical : bombé selon u
    profil_t = np.sin(np.pi * v) ** 1.5
    lum = np.where(dessus_chaine, 0.045 + 0.075 * profil_c, 0.035 + 0.060 * profil_t)
    fibres = np.random.default_rng(7).random((taille, taille)).astype(np.float32)
    lum = lum * (0.85 + 0.30 * fibres)
    # sRGB approximatif
    s = np.clip(lum, 0, 1) ** (1 / 2.2)
    rgb = np.stack([s, s, s * 1.04], axis=-1)
    Image.fromarray((np.clip(rgb, 0, 1) * 255).astype(np.uint8), "RGB").save(
        os.path.join(DOSSIER, "carbon_weave.jpg"), quality=90)


# ---------------------------------------------------------------- cadrans

def police(taille, gras=True):
    for nom in ("arialbd.ttf" if gras else "arial.ttf", "arial.ttf", "DejaVuSans-Bold.ttf", "DejaVuSans.ttf"):
        for base in ("C:/Windows/Fonts/", "/usr/share/fonts/truetype/dejavu/", ""):
            try:
                return ImageFont.truetype(base + nom, taille)
            except OSError:
                continue
    return ImageFont.load_default(taille)


S = 2          # sur-échantillonnage des cadrans
T = 512 * S
C = T / 2
R = C - 6 * S   # rayon utile
NOIR = (14, 14, 16)
BLANC = (240, 240, 235)
VERT = (40, 190, 70)
JAUNE = (245, 205, 30)
ROUGE = (225, 40, 35)
ORANGE = (240, 130, 30)


def pt(ang_deg, rayon):
    """Point à l'angle horaire depuis midi (degrés), rayon en pixels."""
    a = math.radians(ang_deg)
    return C + rayon * math.sin(a), C - rayon * math.cos(a)


def texte_centre(d, xy, s, fnt, fill=BLANC, rot=None):
    d.text(xy, s, font=fnt, fill=fill, anchor="mm")


def fond_cadran():
    img = Image.new("RGB", (T, T), (0, 0, 0))
    d = ImageDraw.Draw(img)
    d.ellipse((C - R, C - R, C + R, C + R), fill=NOIR)
    return img, d


def arc(d, a0, a1, r_ext, ep, fill):
    """Arc coloré d'épaisseur ep entre angles horaires a0 -> a1 (a1 > a0)."""
    box = (C - r_ext, C - r_ext, C + r_ext, C + r_ext)
    # Pillow : 0° = 3 h, sens horaire ; horaire depuis midi = pillow - 90
    d.arc(box, a0 - 90, a1 - 90, fill=fill, width=int(ep))


def graduation(d, ang, r_ext, longueur, ep, fill=BLANC):
    d.line([pt(ang, r_ext), pt(ang, r_ext - longueur)], fill=fill, width=int(ep))


def enregistrer(img, nom, taille=512):
    img.resize((taille, taille), Image.LANCZOS).save(os.path.join(DOSSIER, nom), optimize=True)


def cadran_badin():
    """0..300 km/h, 330 deg, départ 210 deg (7 h), 1,1 deg par km/h."""
    img, d = fond_cadran()
    a0, k = 210.0, 1.1
    ang = lambda v: a0 + k * v
    r = R - 8 * S
    arc(d, ang(85), ang(190), r - 6 * S, 7 * S, VERT)
    arc(d, ang(190), ang(280), r - 6 * S, 7 * S, JAUNE)
    # trait rouge à 280
    d.line([pt(ang(280), r), pt(ang(280), r - 30 * S)], fill=ROUGE, width=6 * S)
    for v in range(0, 301, 5):
        if v % 20 == 0:
            graduation(d, ang(v), r, 22 * S, 3.5 * S)
        elif v % 10 == 0:
            graduation(d, ang(v), r, 14 * S, 2.5 * S)
        else:
            graduation(d, ang(v), r, 8 * S, 1.6 * S)
    f = police(27 * S)
    for v in range(20, 301, 20):
        texte_centre(d, pt(ang(v), r - 44 * S), str(v), f)
    texte_centre(d, (C, C - 78 * S), "km/h", police(26 * S), BLANC)
    texte_centre(d, (C, C + 98 * S), "AIR SPEED", police(20 * S, False), (170, 170, 170))
    enregistrer(img, "dial_asi.png")


def cadran_altimetre():
    """Grande aiguille : 1000 m par tour. Petite : 10 000 m par tour. Départ 0 deg (midi), horaire."""
    img, d = fond_cadran()
    r = R - 8 * S
    for i in range(0, 100):
        a = i * 3.6
        if i % 10 == 0:
            graduation(d, a, r, 22 * S, 4 * S)
        elif i % 5 == 0:
            graduation(d, a, r, 15 * S, 2.8 * S)
        else:
            graduation(d, a, r, 9 * S, 1.6 * S)
    f = police(46 * S)
    for i in range(10):
        texte_centre(d, pt(i * 36, r - 52 * S), str(i), f)
    texte_centre(d, (C, C - 100 * S), "ALT", police(24 * S), BLANC)
    texte_centre(d, (C, C + 84 * S), "100 m", police(20 * S, False), (170, 170, 170))
    texte_centre(d, (C, C + 108 * S), "x 1000 m", police(18 * S, False), (170, 170, 170))
    enregistrer(img, "dial_alt.png")


def cadran_vario():
    """-5..+5 m/s sur 270 deg, départ -5 = 135 deg (4 h 30), 0 = 270 deg (9 h), +5 = 45 deg (1 h 30)."""
    img, d = fond_cadran()
    a0, k = 135.0, 27.0
    ang = lambda v: a0 + k * (v + 5)
    r = R - 8 * S
    arc(d, ang(0), ang(5), r - 6 * S, 6 * S, VERT)
    arc(d, ang(-5), ang(0), r - 6 * S, 6 * S, ROUGE)
    for i in range(-50, 51):
        v = i / 10.0
        if i % 10 == 0:
            graduation(d, ang(v), r, 24 * S, 4 * S)
        elif i % 5 == 0:
            graduation(d, ang(v), r, 16 * S, 2.8 * S)
        else:
            graduation(d, ang(v), r, 9 * S, 1.5 * S)
    f = police(34 * S)
    for v in range(-5, 6):
        texte_centre(d, pt(ang(v), r - 48 * S), str(abs(v)), f)
    texte_centre(d, (C + 30 * S, C - 70 * S), "+", police(40 * S), VERT)
    texte_centre(d, (C + 30 * S, C + 78 * S), "-", police(40 * S), ROUGE)
    texte_centre(d, (C + 18 * S, C + 4 * S), "m/s", police(26 * S), BLANC)
    texte_centre(d, (C + 18 * S, C + 36 * S), "VARIO", police(20 * S, False), (170, 170, 170))
    enregistrer(img, "dial_vario.png")


def cadran_compas():
    """Fond fixe du compas : couronne graduée + trait de foi (la rose est une texture à part)."""
    img, d = fond_cadran()
    r = R - 6 * S
    d.ellipse((C - r, C - r, C + r, C + r), outline=(90, 90, 95), width=5 * S)
    for a in range(0, 360, 10):
        graduation(d, a, r - 5 * S, 12 * S if a % 30 else 18 * S, 2 * S, (150, 150, 150))
    # trait de foi (ligne de foi) en haut, en orange, et repères 45 degrés
    d.polygon([pt(0, r - 4 * S), pt(-6, r - 38 * S), pt(6, r - 38 * S)], fill=ORANGE)
    for a in (90, 180, 270):
        d.polygon([pt(a, r - 4 * S), pt(a - 4, r - 24 * S), pt(a + 4, r - 24 * S)], fill=(180, 180, 180))
    enregistrer(img, "dial_compass.png")


def rose_compas():
    """Rose mobile (disque), cap 0 en haut : N, E, S, W et chiffres /10."""
    img = Image.new("RGB", (T, T), (0, 0, 0))
    d = ImageDraw.Draw(img)
    r = R - 40 * S
    d.ellipse((C - r, C - r, C + r, C + r), fill=(22, 22, 26))
    for a in range(0, 360, 5):
        graduation(d, a, r - 4 * S, 18 * S if a % 10 == 0 else 9 * S, 2.5 * S if a % 10 == 0 else 1.5 * S)
    fm = police(26 * S)
    fg = police(46 * S)
    for a in range(0, 360, 30):
        if a % 90 == 0:
            lettre = {0: "N", 90: "E", 180: "S", 270: "W"}[a]
            col = ROUGE if a == 0 else BLANC
            # lettre orientée radialement (pied vers le centre)
            tmp = Image.new("RGBA", (120 * S, 120 * S), (0, 0, 0, 0))
            td = ImageDraw.Draw(tmp)
            td.text((60 * S, 60 * S), lettre, font=fg, fill=col, anchor="mm")
            tmp = tmp.rotate(-a, resample=Image.BICUBIC)  # rotation horaire de a degrés
            x, y = pt(a, r - 66 * S)
            img.paste(tmp, (int(x - 60 * S), int(y - 60 * S)), tmp)
        else:
            tmp = Image.new("RGBA", (90 * S, 90 * S), (0, 0, 0, 0))
            td = ImageDraw.Draw(tmp)
            td.text((45 * S, 45 * S), str(a // 10), font=fm, fill=BLANC, anchor="mm")
            tmp = tmp.rotate(-a, resample=Image.BICUBIC)
            x, y = pt(a, r - 58 * S)
            img.paste(tmp, (int(x - 45 * S), int(y - 45 * S)), tmp)
    # fine croix centrale
    d.ellipse((C - 7 * S, C - 7 * S, C + 7 * S, C + 7 * S), fill=(70, 70, 76))
    enregistrer(img, "compass_rose.png")


def cadran_bille():
    """Bille (inclinomètre) : tube courbe horizontal, repères centraux."""
    img, d = fond_cadran()
    # tube : arc de cercle de grand rayon, vers le bas
    rc = 330 * S
    cx, cy = C, C - rc + 28 * S
    box = (cx - rc, cy - rc, cx + rc, cy + rc)
    d.arc(box, 90 - 24, 90 + 24, fill=(70, 74, 80), width=44 * S)
    d.arc(box, 90 - 23, 90 + 23, fill=(25, 28, 32), width=34 * S)
    for a in (-5.5, 5.5):
        x = cx + rc * math.sin(math.radians(a))
        y = cy + rc * math.cos(math.radians(a))
        d.line([(x, y - 24 * S), (x, y + 24 * S)], fill=BLANC, width=4 * S)
    texte_centre(d, (C, C - 52 * S), "SLIP", police(24 * S), BLANC)
    texte_centre(d, (C - 98 * S, C - 6 * S), "L", police(26 * S), (170, 170, 170))
    texte_centre(d, (C + 98 * S, C - 6 * S), "R", police(26 * S), (170, 170, 170))
    enregistrer(img, "dial_slip.png")


def ecran():
    W, H = 512, 256
    img = Image.new("RGB", (W * S, H * S), (6, 10, 14))
    d = ImageDraw.Draw(img)
    # bandeau + trois zones : cap, vitesse, cap de vol
    d.rectangle((0, 0, W * S, 26 * S), fill=(18, 40, 58))
    d.text((10 * S, 13 * S), "FG-NAV  (provisoire)", font=police(15 * S), fill=(170, 220, 255), anchor="lm")
    d.text((W * S - 10 * S, 13 * S), "12:00", font=police(15 * S), fill=(170, 220, 255), anchor="rm")
    # carte stylisée
    for i in range(7):
        y = (50 + i * 30) * S
        d.line([(10 * S, y), (W * S - 10 * S, y + int(8 * S * math.sin(i)))], fill=(24, 54, 40), width=2 * S)
    d.ellipse((240 * S, 120 * S, 272 * S, 152 * S), outline=(255, 210, 40), width=3 * S)
    d.polygon([(256 * S, 118 * S), (250 * S, 140 * S), (262 * S, 140 * S)], fill=(255, 210, 40))
    d.text((12 * S, 232 * S), "GS 95 km/h", font=police(20 * S), fill=(120, 230, 150), anchor="lm")
    d.text((W * S - 12 * S, 232 * S), "L/D 38", font=police(20 * S), fill=(120, 230, 150), anchor="rm")
    img.resize((W, H), Image.LANCZOS).save(os.path.join(DOSSIER, "screen_main.png"), optimize=True)


def main():
    generer_rayures()
    generer_carbone()
    cadran_badin()
    cadran_altimetre()
    cadran_vario()
    cadran_compas()
    rose_compas()
    cadran_bille()
    ecran()
    for f in sorted(os.listdir(DOSSIER)):
        print(f, os.path.getsize(os.path.join(DOSSIER, f)) // 1024, "Ko")


if __name__ == "__main__":
    sys.exit(main())
