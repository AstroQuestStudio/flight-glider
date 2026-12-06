"""Arbres procéduraux (flight-glider) : 7 espèces x 3 niveaux de détail -> assets/models/arbres/<espece>_lod<N>.glb

Tout est généré par script, sans licence tierce, sans téléchargement ni texture. Déterministe (graines fixes).
Les formes, hauteurs et proportions sont INVENTÉES (inspirées de silhouettes d'arbres d'Europe, jamais mesurées
sur de vrais arbres) : voir tools/blender/README.md, section « Arbres ».

Repère du .glb : haut +Y, pied de l'arbre en y = 0, tronc centré en x = z = 0, **hauteur nominale 1,0**
(le code multiplie par la hauteur réelle). Couleurs : couleurs de sommets (COLOR_0), un seul matériau.

Lancer :  blender.exe --background --factory-startup --python tools/blender/arbres.py
"""
import math
import os
import random
import sys

import bpy
from mathutils import Vector as V, noise

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fg_common as C  # noqa: E402

SORTIE = os.path.join(C.MODELES, "arbres")
BUDGETS = (1500, 300, 40)          # triangles maximum par niveau de détail (LOD0, LOD1, LOD2)


def lin(r, g, b):
    return V((r, g, b))


def clamp(x, a=0.0, b=1.0):
    return max(a, min(b, x))


# ------------------------------------------------------------------ maillage brut (repère glTF : Y haut)
class Maillage:
    """Soupe de triangles avec une couleur par sommet. L'orientation de chaque triangle est corrigée pour
    que la normale s'éloigne d'un point de référence situé à l'intérieur de la pièce."""

    def __init__(self):
        self.p = []
        self.c = []
        self.f = []
        self.lisse = []

    def sommet(self, pos, col):
        self.p.append(V(pos))
        self.c.append(V(col))
        return len(self.p) - 1

    def tri(self, a, b, c, ref, lisse):
        pa, pb, pc = self.p[a], self.p[b], self.p[c]
        n = (pb - pa).cross(pc - pa)
        if n.dot((pa + pb + pc) / 3.0 - V(ref)) < 0:
            b, c = c, b
        self.f.append((a, b, c))
        self.lisse.append(lisse)


def luminosite(y, y0, y1):
    """Éclairage supposé : plus clair en haut de la couronne, plus sombre dessous (occlusion)."""
    g = clamp((y - y0) / max(y1 - y0, 1e-6))
    return 0.58 + 0.52 * g, g


def teinte(base, lum, g, jitter=(1.0, 1.0, 1.0)):
    """Couleur linéaire : base x luminosité, un peu plus jaune en haut, un peu plus bleue en bas."""
    return V((base[0] * lum * (1.0 + 0.07 * g) * jitter[0],
              base[1] * lum * jitter[1],
              base[2] * lum * (1.0 - 0.14 * g) * jitter[2]))


def bruit(d, dec):
    """Bruit de valeur lissé, deux octaves, dans [-1, 1] environ."""
    return 0.65 * noise.noise(d * 2.1 + dec) + 0.35 * noise.noise(d * 4.6 + dec * 1.7)


def blob(m, centre, rayons, seg, anneaux, rng, amp, base, y0, y1, ombre=1.0, plat=0.0):
    """Amas de feuillage : ellipsoïde dont la surface est perturbée par du bruit (silhouette cassée).
    Triangles : 2 x seg + (anneaux - 2) x 2 x seg."""
    centre = V(centre)
    rayons = tuple(r * rng.uniform(0.86, 1.16) for r in rayons)
    dec = V((rng.uniform(0, 50), rng.uniform(0, 50), rng.uniform(0, 50)))
    phase = rng.uniform(0, math.tau)
    jit = (1 + rng.uniform(-0.06, 0.06), 1 + rng.uniform(-0.06, 0.06), 1 + rng.uniform(-0.05, 0.05))
    dirs = [V((0, -1, 0))]
    for i in range(1, anneaux):
        ph = -math.pi / 2 + math.pi * i / anneaux
        for j in range(seg):
            a = phase + math.tau * j / seg
            dirs.append(V((math.cos(ph) * math.cos(a), math.sin(ph), math.cos(ph) * math.sin(a))))
    dirs.append(V((0, 1, 0)))
    idx = []
    for d in dirs:
        f = 1.0 + amp * bruit(d, dec)
        dy = d.y * (1.0 - plat) if d.y < 0 else d.y
        pos = centre + V((rayons[0] * f * d.x, rayons[1] * f * dy, rayons[2] * f * d.z))
        lum, g = luminosite(pos.y, y0, y1)
        loc = 0.86 + 0.14 * d.y
        idx.append(m.sommet(pos, teinte(base, lum * loc * ombre, g, jit)))
    bas, haut = idx[0], idx[-1]
    ring = lambda i: idx[1 + (i - 1) * seg: 1 + i * seg]
    for j in range(seg):
        j2 = (j + 1) % seg
        m.tri(bas, ring(1)[j2], ring(1)[j], centre, True)
        m.tri(haut, ring(anneaux - 1)[j], ring(anneaux - 1)[j2], centre, True)
    for i in range(1, anneaux - 1):
        a, b = ring(i), ring(i + 1)
        for j in range(seg):
            j2 = (j + 1) % seg
            m.tri(a[j], a[j2], b[j2], centre, True)
            m.tri(a[j], b[j2], b[j], centre, True)


def tube(m, pts, rayons, cotes, coul, cap_haut=False):
    """Tube effilé le long d'une polyligne (arêtes franches : ombrage plat). coul(i, p) -> couleur du sommet."""
    pts = [V(p) for p in pts]
    anneaux = []
    for i, p in enumerate(pts):
        t = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
        ref = V((0, 0, 1)) if abs(t.z) < 0.9 else V((1, 0, 0))
        u = t.cross(ref).normalized()
        w = t.cross(u)
        anneaux.append([m.sommet(p + (u * math.cos(math.tau * k / cotes) + w * math.sin(math.tau * k / cotes))
                                 * rayons[i], coul(i, p)) for k in range(cotes)])
    for i in range(len(pts) - 1):
        a, b = anneaux[i], anneaux[i + 1]
        ref = (pts[i] + pts[i + 1]) / 2
        for k in range(cotes):
            k2 = (k + 1) % cotes
            m.tri(a[k], a[k2], b[k2], ref, False)
            m.tri(a[k], b[k2], b[k], ref, False)
    if cap_haut:
        c = m.sommet(pts[-1], coul(len(pts) - 1, pts[-1]))
        for k in range(cotes):
            m.tri(anneaux[-1][k], anneaux[-1][(k + 1) % cotes], c, pts[-2], False)


# ------------------------------------------------------------------ espèces
ESPECES = {
    # teintes : (clair, moyen, sombre) du feuillage, linéaires ; la teinte « moyen » est cuite dans le .glb
    "chene": dict(
        type="feuillu", graine=11, centre=0.62, R=(0.25, 0.20, 0.25), rc=(0.11, 0.16), n=(10, 4), tronc_haut=0.52,
        tronc_r=0.046, derive=(0.02, -0.01), amp=0.34, branches=8, forme=(1.08, 0.74, 1.05), dome=False,
        teintes=(lin(0.24, 0.38, 0.09), lin(0.16, 0.30, 0.07), lin(0.10, 0.21, 0.06)),
        ecorce=lin(0.085, 0.060, 0.040), seg=(10, 8), anneaux=(6, 4)),
    "hetre": dict(
        type="feuillu", graine=23, centre=0.57, R=(0.18, 0.33, 0.18), rc=(0.10, 0.15), n=(11, 4), tronc_haut=0.40,
        tronc_r=0.032, derive=(-0.01, 0.01), amp=0.18, branches=5, forme=(1.0, 0.95, 1.0), dome=False,
        teintes=(lin(0.30, 0.45, 0.10), lin(0.20, 0.36, 0.08), lin(0.13, 0.25, 0.06)),
        ecorce=lin(0.22, 0.19, 0.16), seg=(10, 8), anneaux=(6, 4)),
    "peuplier": dict(
        type="feuillu", graine=37, centre=0.60, R=(0.065, 0.36, 0.065), rc=(0.075, 0.11), n=(10, 4), tronc_haut=0.50,
        tronc_r=0.022, derive=(0.01, 0.01), amp=0.20, branches=4, forme=(1.0, 1.35, 1.0), dome=False,
        teintes=(lin(0.32, 0.46, 0.12), lin(0.22, 0.36, 0.09), lin(0.14, 0.25, 0.07)),
        ecorce=lin(0.20, 0.17, 0.12), seg=(10, 8), anneaux=(6, 4)),
    "erable": dict(
        type="feuillu", graine=51, centre=0.60, R=(0.21, 0.19, 0.21), rc=(0.13, 0.20), n=(10, 4), tronc_haut=0.40,
        tronc_r=0.034, derive=(0.03, -0.02), amp=0.20, branches=5, forme=(1.0, 0.92, 1.0), dome=True,
        teintes=(lin(0.30, 0.42, 0.07), lin(0.18, 0.33, 0.06), lin(0.12, 0.22, 0.05)),
        ecorce=lin(0.14, 0.10, 0.07), seg=(10, 8), anneaux=(6, 4)),
    "epicea": dict(
        type="conifere", graine=61, R=0.17, rmin=0.05, y0=0.10, etages=(18, 8), cotes=(12, 8), jag=0.30, affaisse=0.22,
        hfac=2.0, tronc_r=0.024, ombre=0.80, forme_pointe=1.0,
        teintes=(lin(0.10, 0.23, 0.11), lin(0.07, 0.17, 0.09), lin(0.04, 0.11, 0.06)),
        ecorce=lin(0.15, 0.07, 0.04)),
    "sapin": dict(
        type="conifere", graine=73, R=0.21, rmin=0.04, y0=0.07, etages=(12, 7), cotes=(14, 8), jag=0.07, affaisse=0.05,
        hfac=2.2, tronc_r=0.026, ombre=0.88, forme_pointe=1.0,
        teintes=(lin(0.15, 0.31, 0.18), lin(0.10, 0.24, 0.14), lin(0.06, 0.16, 0.10)),
        ecorce=lin(0.20, 0.17, 0.15)),
    "pin_sylvestre": dict(
        type="pin", graine=89, centre=0.84, R=(0.20, 0.07, 0.18), rc=(0.10, 0.15), n=(9, 5), tronc_haut=0.88,
        tronc_r=0.024, derive=(0.05, -0.03), amp=0.34, branches=7, forme=(1.0, 0.60, 0.95),
        teintes=(lin(0.17, 0.28, 0.13), lin(0.11, 0.21, 0.11), lin(0.07, 0.14, 0.08)),
        ecorce=lin(0.11, 0.07, 0.05), ecorce_haut=lin(0.36, 0.15, 0.06), seg=(10, 8), anneaux=(6, 4)),
}
ORDRE = ["chene", "hetre", "peuplier", "erable", "epicea", "pin_sylvestre", "sapin"]


def axe_tronc(esp, ymax, n):
    """Points de l'axe du tronc (léger fruit et sinuosité)."""
    dx, dz = esp["derive"]
    pts = []
    for i in range(n + 1):
        s = i / n
        y = ymax * s
        pts.append(V((dx * s ** 1.6 + 0.008 * math.sin(5.0 * s + esp["graine"]), y,
                      dz * s ** 1.6 + 0.008 * math.cos(4.0 * s + esp["graine"]))))
    return pts


def tronc(m, esp, ymax, cotes, anneaux, haut_fin=0.30, couleur_haut=None):
    pts = axe_tronc(esp, ymax, anneaux)
    r0 = esp["tronc_r"]
    rayons = [r0 * (1.0 - (1.0 - haut_fin) * (i / anneaux)) for i in range(anneaux + 1)]
    rayons[0] *= 1.35                       # empattement
    if anneaux >= 4:
        rayons[1] *= 1.08
    base, haut = esp["ecorce"], couleur_haut or esp["ecorce"]

    def coul(i, p):
        s = clamp(p.y / ymax)
        c = base.lerp(haut, clamp((s - 0.35) / 0.5)) if couleur_haut else base
        return c * (0.78 + 0.30 * s)

    tube(m, pts, rayons, cotes, coul)
    return pts


def branche(m, esp, depart, arrivee, r0, cotes, couleur):
    mid = depart.lerp(arrivee, 0.5) + V((0, 0.035, 0))
    tube(m, [depart, mid, arrivee], [r0, r0 * 0.6, r0 * 0.28], cotes, lambda i, p: couleur * 0.9)


def amas(esp, rng, n, haut_lod):
    """Positions et rayons des amas de feuillage : points de Fibonacci sur une coque ellipsoïdale (x rayon aléatoire)."""
    cy, (rx, ry, rz) = esp["centre"], esp["R"]
    rmin, rmax = esp["rc"]
    ech = 1.0 + 0.40 * haut_lod             # LOD plus bas : moins d'amas, plus gros
    forme = esp["forme"]
    out = []
    y_min = -0.30 if esp.get("dome") else -1.0
    for i in range(n):
        yy = 1.0 - (1.0 - y_min) * (i + 0.5) / n
        rr = math.sqrt(max(0.0, 1.0 - yy * yy))
        th = i * 2.399963 + rng.uniform(-0.3, 0.3)
        rho = rng.uniform(0.62, 1.0)
        pos = V((rx * rho * rr * math.cos(th), cy + ry * rho * yy, rz * rho * rr * math.sin(th)))
        r = rng.uniform(rmin, rmax) * ech
        out.append((pos, r, rho))
    return out


def feuillu(m, esp, lod):
    rng = random.Random(esp["graine"])
    n = esp["n"][min(lod, 1)] if lod < 2 else 0
    base = esp["teintes"][1]
    cy = esp["centre"]
    ry = esp["R"][1]
    rmin, rmax = esp["rc"]
    haut_trone = esp["tronc_haut"]
    if lod == 2:
        # silhouette seule : un ellipsoïde + un tronc triangulaire
        rx, ry_, rz = esp["R"]
        rr = rmax * 0.9
        y0, y1 = cy - ry_ - 0.05, cy + ry_ + rr
        blob(m, (esp["derive"][0] * 0.4, cy + 0.02, esp["derive"][1] * 0.4),
             (rx * 0.80 + rr * 0.85, ry_ * 1.0 + rr * 0.95, rz * 0.80 + rr * 0.85), 5, 4,
             random.Random(esp["graine"] + 3), 0.0, base, 0.0, y1, 1.0, 0.25 if esp.get("dome") else 0.0)
        tronc(m, esp, cy - 0.05, 3, 1, 0.6)
        return
    cl = amas(esp, rng, n, lod)
    y_min = min(p.y - r for p, r, _ in cl)
    y_max = max(p.y + r for p, r, _ in cl)
    forme = esp["forme"]
    seg, anneaux = esp["seg"][lod], esp["anneaux"][lod]
    # noyau et sommet : évitent les trous au centre et la tête creuse
    noy_r = rmax * (1.05 if lod == 0 else 1.25)
    rayon_noyau = V((noy_r * 0.9 + esp["R"][0] * 0.35, noy_r * forme[1] * 1.4 + esp["R"][1] * 0.2,
                     noy_r * 0.9 + esp["R"][2] * 0.35))
    blob(m, (0, cy, 0), rayon_noyau, seg, anneaux, rng, esp["amp"], base, y_min, y_max, 0.86)
    for p, r, rho in sorted(cl, key=lambda t: t[0].y):
        rr = (r * forme[0], r * forme[1], r * forme[2])
        blob(m, p, rr, seg, anneaux, rng, esp["amp"], base, y_min, y_max, 0.78 + 0.22 * rho,
             0.30 if (esp.get("dome") and p.y < cy) else 0.0)
    if lod == 0:
        branches_vers = sorted([c for c in cl if math.hypot(c[0].x, c[0].z) > 0.07], key=lambda c: c[0].y)
        axe = None
    tr = tronc(m, esp, haut_trone, 6 if lod == 0 else 5, 4 if lod == 0 else 2)
    if lod == 0:
        for k, (p, r, rho) in enumerate(branches_vers[:esp["branches"]]):
            ty = haut_trone * (0.55 + 0.45 * ((k % 3) / 2.0))
            dep = V((esp["derive"][0] * (ty / haut_trone) ** 1.6, ty, esp["derive"][1] * (ty / haut_trone) ** 1.6))
            arr = dep.lerp(p, 0.82)
            branche(m, esp, dep, arr, esp["tronc_r"] * 0.42, 4, esp["ecorce"] * (0.9 + 0.2 * (ty / haut_trone)))


def conifere(m, esp, lod):
    rng = random.Random(esp["graine"])
    base = esp["teintes"][1]
    N = esp["etages"][lod] if lod < 2 else 2
    n = esp["cotes"][lod] if lod < 2 else 6
    y0, yt = esp["y0"], 1.0
    R = esp["R"]
    # tronc (en partie caché par les étages)
    tronc_axe = dict(esp, derive=(0.0, 0.0))
    tronc(m, tronc_axe, 0.90 if lod < 2 else 0.35, 6 if lod == 0 else (5 if lod == 1 else 3),
          4 if lod == 0 else (2 if lod == 1 else 1), 0.25)
    for i in range(N):
        s = i / max(N - 1, 1)
        hi = esp["hfac"] * (yt - y0) / N if lod < 2 else (0.55 if i == 0 else 0.55) * (yt - y0)
        yi = y0 + (yt - y0 - hi) * s if lod < 2 else (y0 if i == 0 else y0 + 0.42)
        ri = R * (esp["rmin"] + (1 - esp["rmin"]) * (1 - s) ** 0.92) if lod < 2 else R * (1.0 if i == 0 else 0.62)
        phase = i * 0.83 + rng.uniform(0, 1)
        jag = esp["jag"] if lod < 2 else 0.0
        affaisse = esp["affaisse"] if lod < 2 else 0.0
        jit = (1 + rng.uniform(-0.05, 0.05), 1 + rng.uniform(-0.05, 0.05), 1 + rng.uniform(-0.04, 0.04))
        bas = []
        for k in range(n):
            a = phase + math.tau * k / n
            rk = ri * (1.0 - jag * (k % 2)) * (1.0 + 0.10 * rng.uniform(-1, 1) * (1 if lod < 2 else 0))
            yk = yi - affaisse * rk * (1.0 if k % 2 == 0 else 0.4)
            pos = V((rk * math.cos(a), yk, rk * math.sin(a)))
            lum, g = luminosite(yk, y0, yt)
            bas.append(m.sommet(pos, teinte(base, lum * 0.95, g, jit)))
        sommet_y = yi + hi
        axe_mid = V((0, yi + hi * 0.4, 0))
        sommet = m.sommet((0, sommet_y, 0), teinte(base, *luminosite(sommet_y, y0, yt), jit))
        if lod < 2:
            mid = []
            for k in range(n):
                a = phase + math.tau * (k + 0.5) / n
                rm = ri * 0.52
                pos = V((rm * math.cos(a), yi + hi * 0.50, rm * math.sin(a)))
                lum, g = luminosite(pos.y, y0, yt)
                mid.append(m.sommet(pos, teinte(base, lum * esp["ombre"], g, jit)))
            for k in range(n):
                k2 = (k + 1) % n
                m.tri(bas[k], bas[k2], mid[k], axe_mid, True)
                m.tri(mid[k], mid[(k - 1) % n], bas[k], axe_mid, True)
                m.tri(mid[k], mid[(k - 1) % n], sommet, axe_mid, True)
        else:
            for k in range(n):
                m.tri(bas[k], bas[(k + 1) % n], sommet, axe_mid, True)
        # dessous : sommets propres (arête franche), plus sombre
        dessous = [m.sommet(m.p[b], m.c[b] * 0.58) for b in bas]
        centre = m.sommet((0, yi + 0.10 * hi, 0), m.c[bas[0]] * 0.45)
        for k in range(n):
            m.tri(dessous[k], dessous[(k + 1) % n], centre, axe_mid, True)


def pin(m, esp, lod):
    rng = random.Random(esp["graine"])
    base = esp["teintes"][1]
    cy = esp["centre"]
    rmin, rmax = esp["rc"]
    forme = esp["forme"]
    haut_tr = esp["tronc_haut"]
    if lod == 2:
        rx, ry, rz = esp["R"]
        blob(m, (esp["derive"][0] * 0.85, cy + 0.04, esp["derive"][1] * 0.85),
             (rx + 0.06, 0.10, rz + 0.05), 5, 4, random.Random(esp["graine"] + 3), 0.0, base, 0.0, 1.0, 1.0)
        tronc(m, esp, cy - 0.02, 3, 1, 0.45, esp["ecorce_haut"])
        return
    n = esp["n"][lod]
    cl = []
    for i in range(n):
        th = i * 2.399963 + rng.uniform(-0.4, 0.4)
        d = esp["R"][0] * (0.25 + 0.75 * math.sqrt((i + 0.5) / n))
        # les amas montent vers le haut : étage régulier de bas en haut
        y = cy - 0.10 + 0.20 * (i + 0.5) / n + rng.uniform(-0.02, 0.02)
        cl.append((V((d * math.cos(th) + esp["derive"][0], y, d * math.sin(th) + esp["derive"][1]))
                   , rng.uniform(rmin, rmax) * (1.0 + 0.45 * lod)))
    y_min = min(p.y - r * forme[1] for p, r in cl)
    y_max = max(p.y + r * forme[1] for p, r in cl)
    seg, anneaux = esp["seg"][lod], esp["anneaux"][lod]
    for k, (p, r) in enumerate(sorted(cl, key=lambda t: t[0].y)):
        blob(m, p, (r * forme[0], r * forme[1], r * forme[2]), seg, anneaux, rng, esp["amp"], base, y_min, y_max,
             0.80 + 0.2 * (k / max(len(cl) - 1, 1)))
    tr = tronc(m, esp, haut_tr, 7 if lod == 0 else 5, 8 if lod == 0 else 3, 0.30, esp["ecorce_haut"])
    if lod == 0:
        arbres = sorted(cl, key=lambda t: t[0].y)
        for k, (p, r) in enumerate(arbres[:esp["branches"]]):
            ty = haut_tr * (0.70 + 0.30 * k / max(esp["branches"] - 1, 1))
            s = ty / haut_tr
            dep = V((esp["derive"][0] * s ** 1.6, ty, esp["derive"][1] * s ** 1.6))
            branche(m, esp, dep, dep.lerp(p, 0.85), esp["tronc_r"] * 0.34, 4, esp["ecorce_haut"])
        # moignons de branches mortes le long du tronc nu
        for k in range(4):
            ty = haut_tr * (0.30 + 0.12 * k)
            s = ty / haut_tr
            dep = V((esp["derive"][0] * s ** 1.6, ty, esp["derive"][1] * s ** 1.6))
            a = k * 2.2 + 0.5
            branche(m, esp, dep, dep + V((0.07 * math.cos(a), 0.035, 0.07 * math.sin(a))), esp["tronc_r"] * 0.30, 3,
                    esp["ecorce"])


def construire(nom, lod):
    esp = ESPECES[nom]
    m = Maillage()
    {"feuillu": feuillu, "conifere": conifere, "pin": pin}[esp["type"]](m, esp, lod)
    # normalisation : pied en y = 0, hauteur exactement 1,0
    ymin = min(p.y for p in m.p)
    ymax = max(p.y for p in m.p)
    k = 1.0 / (ymax - ymin)
    for p in m.p:
        p.y -= ymin
        p *= k
    return m


# ------------------------------------------------------------------ Blender : objet, matériau, export
def materiau(nom):
    mt = bpy.data.materials.new(nom)
    mt.use_nodes = True
    mt.use_backface_culling = True
    nt = mt.node_tree
    p = nt.nodes["Principled BSDF"]
    p.inputs["Roughness"].default_value = 0.9
    p.inputs["Metallic"].default_value = 0.0
    cn = nt.nodes.new("ShaderNodeVertexColor")
    cn.layer_name = "Color"
    nt.links.new(cn.outputs["Color"], p.inputs["Base Color"])
    return mt


def objet(nom, m, esp):
    me = bpy.data.meshes.new(nom)
    # glTF (x, y, z) -> Blender (x, -z, y) : l'export reconvertit vers Y haut
    verts = [(p.x, -p.z, p.y) for p in m.p]
    me.from_pydata(verts, [], m.f)
    me.update()
    for poly, l in zip(me.polygons, m.lisse):
        poly.use_smooth = l
    ca = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    for i, c in enumerate(m.c):
        ca.data[i].color = (c.x, c.y, c.z, 1.0)
    me.materials.append(materiau("arbre"))
    ob = bpy.data.objects.new(nom, me)
    bpy.context.scene.collection.objects.link(ob)
    ob["hauteur_nominale"] = 1.0
    ob["teintes_clair_moyen_sombre_lineaire"] = [round(c, 3) for t in esp["teintes"] for c in t]
    return ob


def exporter(chemin):
    os.makedirs(os.path.dirname(chemin), exist_ok=True)
    bpy.context.view_layer.update()
    bpy.ops.export_scene.gltf(
        filepath=chemin, export_format="GLB", export_apply=True, export_yup=True, export_extras=True,
        export_cameras=False, export_lights=False, export_animations=False, export_materials="EXPORT",
        export_texcoords=False, export_normals=True, export_vertex_color="ACTIVE", use_selection=False)


def main():
    total = 0
    mesures = {}
    for nom in ORDRE:
        for lod in range(3):
            bpy.ops.wm.read_factory_settings(use_empty=True)
            m = construire(nom, lod)
            nb = len(m.f)
            ok = nb <= BUDGETS[lod]
            objet(f"{nom}_lod{lod}", m, ESPECES[nom])
            chemin = os.path.join(SORTIE, f"{nom}_lod{lod}.glb")
            exporter(chemin)
            taille = os.path.getsize(chemin)
            total += taille
            mesures[(nom, lod)] = nb
            print("ARBRE %-14s LOD%d %5d triangles (budget %d)%s  %6.1f Ko" %
                  (nom, lod, nb, BUDGETS[lod], "" if ok else "  DEPASSE", taille / 1024))
    print("TOTAL %.2f Mo" % (total / 1024 / 1024))


main()

