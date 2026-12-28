"""Instruments de planche 80 et 57 mm, radio, FLARM : boîtier, cadran, glace transparente, aiguilles à leur vrai pivot."""

from __future__ import annotations

import numpy as np

import cadrans
from base import disque, pave, sens, tour, vis

R_ = np.radians


def aiguille(S, nom, rep, c, angle0, forme, axe=None, parent=None, moyeu=.0036, mat="Cab_Index", **extras):
    """Aiguille séparée : pivot au centre du cadran, au repos sur son zéro. forme = [(distance, demi-largeur)]."""
    c = np.asarray(c, float)
    S.noeud(nom, pivot=rep.p(c), parent=parent, axe=rep.n([0, -1, 0]), mouvement="rotation", **extras)
    t = R_(angle0)
    ux, uy = np.array([np.sin(t), 0, np.cos(t)]), np.array([np.cos(t), 0, -np.sin(t)])
    f = np.asarray(forme, float)
    queue = f[f[:, 0] < 0]
    f = f[f[:, 0] >= 0]
    if len(queue):  # contrepoids noir, comme sur les instruments réels
        tour(S, nom, "Cab_Noir", rep, c + ux * queue[0, 0] * .7, [(queue[0, 1] * 1.5, .0002), (queue[0, 1] * 1.5, -.0008), (0, -.0008)], n=16)
    f = np.concatenate([[[0, f[0, 1]]], f])
    for y, sg in ((-.0007, -1), (.0002, 1)):
        P = np.concatenate([[c + ux * d + uy * w + (0, y, 0), c + ux * d - uy * w + (0, y, 0)] for d, w in f])
        N = np.tile([0, sg, 0.0], (len(P), 1))
        k = np.arange(len(f) - 1) * 2
        T = np.concatenate([np.stack([k, k + 1, k + 3], -1), np.stack([k, k + 3, k + 2], -1)])
        S.ajoute(nom, mat, rep.p(P), rep.n(N), None, sens(P, N, T))
    tour(S, nom, "Cab_Noir", rep, c, [(moyeu, .0004), (moyeu, -.0018), (moyeu * .7, -.0026), (0, -.0026)], n=20)


def boitier(S, noeud, rep, x, z, diam, visserie=True, recul=.0085):
    """Lunette encastrée d'un instrument de planche (80 ou 57 mm), glace et vis. Renvoie (rayon du cadran, y du cadran)."""
    r = {80: .0385, 57: .0268}[diam]
    trou = {80: .0415, 57: .0300}[diam]
    c = (x, 0, z)
    tour(S, noeud, "Cab_Noir", rep, c, [(trou + .006, .0022), (r + .0012, .0014), (r + .0002, .0022), (r - .0004, recul)], n=56)
    disque(S, noeud, "Cab_Verre", rep, (x, .0026, z), r, n=40)
    if visserie:
        e = {80: .0357, 57: .0236}[diam]
        for sx in (-1, 1):
            for sz in (-1, 1):
                if diam == 80 and sx < 0 and sz < 0:
                    continue
                vis(S, noeud, rep, (x + sx * e, 0, z + sz * e))
    return r, recul


def bouton(S, noeud, rep, c, r, h, mat="Cab_Noir", index=True, n=24):
    tour(S, noeud, mat, rep, c, [(r, .001), (r, -h * .82), (r * .90, -h), (0, -h)], n=n)
    if index:
        pave(S, noeud, "Cab_Index", rep, np.asarray(c, float) + (0, -h - .0001, r * .55), (r * .16, .0004, r * .75))


def grad(pts):
    return [[float(a), float(b)] for a, b in pts]


def badin(S, noeud, rep, x, z, uv, nom, parent=None):
    r, y = boitier(S, noeud, rep, x, z, 80)
    disque(S, noeud, "Cab_Cadrans", rep, (x, y, z), r, lambda a, b: uv("anemometre", a, b))
    aiguille(S, nom, rep, (x, y - .0025, z), 180, [(-.012, .0016), (-.004, .0014), (.004, .0012), (.026, .0013), (.0345, .0002)], parent=parent,
             course=510.0, unite="km/h", graduation=grad(cadrans.BADIN[:1] + cadrans.BADIN[2:]),
             sens="graduation en degres horaires vus du pilote depuis le repos : rotation = -angle autour de axe")


def altimetre(S, noeud, rep, x, z, uv, nom, parent=None):
    r, y = boitier(S, noeud, rep, x, z, 80)
    disque(S, noeud, "Cab_Cadrans", rep, (x, y, z), r, lambda a, b: uv("altimetre", a, b))
    s = "rotation = -angle autour de axe ; angle = 0,36 degre par metre (aiguille longue), 0,036 (aiguille courte)"
    aiguille(S, nom + "_km", rep, (x, y - .0014, z), 180, [(-.010, .0016), (.003, .0015), (.012, .0030), (.0195, .0002)], parent=parent,
             course=360.0, unite="m", graduation=[[0, 0], [10000, 360]], sens=s)
    aiguille(S, nom, rep, (x, y - .0036, z), 180, [(-.012, .0018), (.003, .0013), (.026, .0015), (.0350, .0002)], parent=parent,
             course=360.0, unite="m", graduation=[[0, 0], [1000, 360]], sens=s)
    bouton(S, noeud, rep, (x - .0325, 0, z - .0325), .0072, .014)


def vario(S, noeud, rep, x, z, uv, nom, diam=80, case="variometre", pas=27.0, parent=None):
    r, y = boitier(S, noeud, rep, x, z, diam)
    disque(S, noeud, "Cab_Cadrans", rep, (x, y, z), r, lambda a, b: uv(case, a, b))
    k = r / .0385
    aiguille(S, nom, rep, (x, y - .0022, z), -90, [(-.009 * k, .0018 * k), (.004 * k, .0014 * k), (.027 * k, .0014 * k), (.0350 * k, .0002)],
             parent=parent, course=5 * pas, unite="m/s", graduation=[[-5, -5 * pas], [0, 0], [5, 5 * pas]],
             sens="rotation = -angle autour de axe")
    if diam == 80:  # couronne de calage MacCready
        tour(S, noeud, "Cab_Noir", rep, (x, 0, z), [(.0440, .001), (.0440, -.0030), (.0425, -.0042), (.0395, -.0042), (.0385, .002)], n=72)
        for a in range(0, 360, 10):
            t = R_(a)
            p = np.array([x + .0441 * np.sin(t), -.0020, z + .0441 * np.cos(t)])
            pave(S, noeud, "Cab_Noir", rep, p, (.0024, .0032, .0024))
        t = R_(-90)
        pave(S, noeud, "Cab_Index", rep, (x + .0410 * np.sin(t), -.0043, z), (.004, .0003, .0012))


def compas(S, noeud, rep, x, z, uv, nom, parent=None):
    """Compas de planche 57 mm : rose cylindrique derrière une fenêtre, ligne de foi."""
    r, y = boitier(S, noeud, rep, x, z, 57, recul=.004)
    w, h = .0195, .0095
    # Face noire percée d'une fenêtre rectangulaire.
    a = np.linspace(0, 2 * np.pi, 49)
    C = np.stack([np.sin(a), np.cos(a)], -1)
    k = 1 / np.maximum(np.abs(C[:, 0]) / w, np.abs(C[:, 1]) / h)
    I = C * k[:, None]
    P = np.concatenate([np.stack([C[:, 0] * r, 0 * a, C[:, 1] * r], -1), np.stack([I[:, 0], 0 * a, I[:, 1]], -1),
                        np.stack([I[:, 0], 0 * a + .012, I[:, 1]], -1)]) + (x, y, z)
    j = np.arange(48)
    f = lambda p, q: np.concatenate([np.stack([p + j, p + j + 1, q + j + 1], -1), np.stack([p + j, q + j + 1, q + j], -1)])
    N = np.tile([0, -1.0, 0], (len(P), 1))
    S.ajoute(noeud, "Cab_Noir", rep.p(P), rep.n(N), None, sens(P, N, f(0, 49)))
    N2 = np.concatenate([N[:49], -np.stack([I[:, 0] / w, 0 * a, I[:, 1] / h], -1), -np.stack([I[:, 0] / w, 0 * a, I[:, 1] / h], -1)])
    S.ajoute(noeud, "Cab_Noir", rep.p(P), rep.n(N2 / np.linalg.norm(N2, axis=1, keepdims=True)), None, sens(P, N2, f(49, 98)))
    # Rose : on lit la face tournée vers le pilote ; le cap 0 est en face au repos.
    c = np.array([x, y + .0265, z])
    S.noeud(nom, pivot=rep.p(c), parent=parent, axe=rep.n([0, 0, 1]), mouvement="rotation", course=360.0, unite="degres",
            sens="rotation = +cap autour de axe (vertical)")
    t = np.linspace(0, 2 * np.pi, 73)
    q = .0215
    P = np.stack([np.stack([q * np.sin(t), -q * np.cos(t), 0 * t + s * .0088], -1) for s in (-1, 1)]).reshape(-1, 3) + c
    N = np.tile(np.stack([np.sin(t), -np.cos(t), 0 * t], -1), (2, 1))
    U = np.concatenate([uv("rose", t / np.pi - 1 + 0 * t, 0 * t + s) for s in (-1, 1)])
    U[:, 0] = np.tile(t / (2 * np.pi), 2) + 0.0
    k = np.arange(72)
    T = np.concatenate([np.stack([k, k + 1, k + 74], -1), np.stack([k, k + 74, k + 73], -1)])
    S.ajoute(nom, "Cab_Cadrans", rep.p(P), rep.n(N), U, sens(P, N, T))
    pave(S, noeud, "Cab_Index", rep, (x, y + .0022, z), (.0007, .0004, .019))


def bille(S, noeud, rep, x, z, uv, nom_a, nom_b, parent=None):
    r, y = boitier(S, noeud, rep, x, z, 57)
    disque(S, noeud, "Cab_Cadrans", rep, (x, y, z), r, lambda a, b: uv("bille_aiguille", a, b))
    aiguille(S, nom_a, rep, (x, y - .0020, z), 0, [(-.004, .0012), (.004, .0011), (.0145, .0016), (.0165, .0002)], parent=parent, moyeu=.0030,
             course=26.0, unite="taux standard", graduation=[[-1, -26], [0, 0], [1, 26]], sens="rotation = -angle autour de axe")
    q = np.array([x, y - .0020, z + .72 * r])
    S.noeud(nom_b, pivot=rep.p(q), parent=parent, axe=rep.n([0, -1, 0]), mouvement="rotation", course=22.0, unite="bille",
            graduation=[[-1, -22], [0, 0], [1, 22]], sens="bille a droite pour une valeur positive : rotation = +angle autour de axe")
    a = np.linspace(0, np.pi, 9)
    tour(S, nom_b, "Cab_Noir", rep, q - (0, 0, 1.11 * r), [(.0030 * np.sin(t), .0030 * np.cos(t)) for t in a], n=16, lisse=True)


def poste_radio(S, noeud, rep, x, z, uv):
    r = .0268
    pave(S, noeud, "Cab_Noir", rep, (x, .001, z), (.0585, .008, .0585), lambda a, b: uv("radio", a, b), chanfrein=.0012)
    bouton(S, noeud, rep, (x - .0145, -.003, z - .0185), .0058, .012)
    bouton(S, noeud, rep, (x + .0145, -.003, z - .0185), .0072, .013, index=False)
    bouton(S, noeud, rep, (x + .0145, -.015, z - .0185), .0048, .008)
    vitre(S, noeud, rep, (x, -.0036, z + .0105), .044, .022)
    for k in (-1, 0, 1):
        pave(S, noeud, "Cab_Gris", rep, (x + k * .0115, -.0036, z - .0065), (.0070, .0014, .0030), chanfrein=.0004)
    for sx in (-1, 1):
        for sz in (-1, 1):
            vis(S, noeud, rep, (x + sx * .0258, -.003, z + sz * .0258), .0022)


def vitre(S, noeud, rep, c, l, h):
    """Glace rectangulaire d'un écran (matériau transparent)."""
    P = np.array([[-l, 0, -h], [l, 0, -h], [l, 0, h], [-l, 0, h]]) / 2 + np.asarray(c, float)
    N = np.tile([0, -1.0, 0], (4, 1))
    S.ajoute(noeud, "Cab_Verre", rep.p(P), rep.n(N), None, sens(P, N, np.array([[0, 1, 2], [0, 2, 3]])))


def boite_flarm(S, noeud, rep, x, y, z):
    uv = S.uv
    pave(S, noeud, "Cab_Noir", rep, (x, y, z), (.050, .012, .025), lambda a, b: uv("flarm", a, b), chanfrein=.0010)
    vitre(S, noeud, rep, (x, y - .0066, z), .046, .021)
