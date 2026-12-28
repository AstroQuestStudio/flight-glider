"""Commandes de vol : manche, palonniers, manettes et poignées aux couleurs normalisées."""

from __future__ import annotations

import numpy as np

from base import Repere, pave, sens, tour

R_ = np.radians


def soufflet(S, noeud, c, r0, r1, h, plis=6):
    """Manchon de cuir plissé au pied du manche."""
    r = Repere(c, 0)
    t = np.linspace(0, 1, plis * 8 + 1)
    prof = [(r0 + (r1 - r0) * k ** .8 + .0035 * (1 - .4 * k) * np.cos(2 * np.pi * plis * k), h * k) for k in t]
    P = [(a, -b) for a, b in prof]
    tour(S, noeud, "Cab_Gomme", r, (0, 0, 0), P, n=28, axe="z", lisse=True)


def manche(S, nom, pied, z_haut, y_haut, yp=None, course=10.0):
    """Manche : tube coudé, poignée caoutchouc annelée, bouton d'émission, soufflet. Pivot au pied."""
    pied = np.asarray(pied, float)
    S.noeud(nom, pivot=pied, axe=(1, 0, 0), course=course, mouvement="rotation", axe_roulis=[0.0, 0.0, -1.0], course_roulis=course,
            sens="positif = tirer (axe) ; positif = a droite (axe_roulis)")
    H = z_haut - pied[2]
    P = np.array([(0, pied[1], pied[2]), (0, pied[1] - .004, pied[2] + .45 * H), (0, y_haut + .012, z_haut - .135), (0, y_haut, z_haut)])
    tuyau(S, nom, "Cab_Blanc", P[:3], .0095)
    d = P[3] - P[2]
    d /= np.linalg.norm(d)
    t = np.linspace(0, 1, 61)
    r = .0148 + .0016 * np.abs(np.cos(np.pi * 11 * t)) - .003 * np.clip((t - .9) / .1, 0, 1) ** 2 + .0012 * np.cos(2 * np.pi * (t - .4))
    R = Repere(P[2] - d * .004, 0)
    R.R = repere_axe(d)
    tour(S, nom, "Cab_Gomme", R, (0, 0, 0), [(a, -b * .142) for a, b in zip(r, t)] + [(0, -.1425)], n=24, lisse=True)
    tour(S, nom, "Cab_Rouge", R, (0, -.1424, 0), [(.0055, 0), (.0055, -.003), (.004, -.0042), (0, -.0045)], n=20)
    soufflet(S, nom, pied - (0, 0, .012), .046, .0135, .085)


def repere_axe(d):
    """Repère dont l'axe -y (vers le pilote dans `base`) suit la direction d."""
    d = np.asarray(d, float) / np.linalg.norm(d)
    x = np.cross((0, 1.0, 0) if abs(d[1]) < .9 else (0, 0, 1.0), d)
    x /= np.linalg.norm(x)
    return np.stack([x, -d, np.cross(x, -d)], 1)


def tuyau(S, noeud, mat, P, r, n=14, seg=24):
    """Tube rond lissé passant par les points P ; r : rayon ou liste de rayons (un par point)."""
    P = np.asarray(P, float)
    l = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))])
    t = np.linspace(0, l[-1], max(seg, 2))
    if len(P) > 2:
        m = np.gradient(P, l, axis=0)
        i = np.clip(np.searchsorted(l, t) - 1, 0, len(l) - 2)
        h = l[i + 1] - l[i]
        u = ((t - l[i]) / h)[:, None]
        h = h[:, None]
        C = ((2 * u ** 3 - 3 * u ** 2 + 1) * P[i] + (u ** 3 - 2 * u ** 2 + u) * h * m[i] + (-2 * u ** 3 + 3 * u ** 2) * P[i + 1]
             + (u ** 3 - u ** 2) * h * m[i + 1])
    else:
        C = P[0] + (P[-1] - P[0]) * (t / l[-1])[:, None]
    rr = np.interp(t, l, np.broadcast_to(r, len(P)))
    d = np.gradient(C, axis=0)
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    e = np.cross(d[0], (1.0, 0, 0) if abs(d[0][0]) < .8 else (0, 0, 1.0))
    a = np.linspace(0, 2 * np.pi, n + 1)
    X, N = [], []
    for c, k, q in zip(C, d, rr):
        e = e - k * (e @ k)
        e /= np.linalg.norm(e)
        f = np.cross(k, e)
        v = e * np.cos(a)[:, None] + f * np.sin(a)[:, None]
        X.append(c + v * q)
        N.append(v)
    X, N = np.concatenate(X), np.concatenate(N)
    i, j = np.meshgrid(np.arange(len(C) - 1), np.arange(n), indexing="ij")
    k = (i * (n + 1) + j).ravel()
    T = np.concatenate([np.stack([k, k + 1, k + n + 2], -1), np.stack([k, k + n + 2, k + n + 1], -1)])
    U = np.stack([np.tile(a / (2 * np.pi), len(C)), np.repeat(t, n + 1) / .05], -1)
    S.ajoute(noeud, mat, X, N, U, sens(X, N, T))
    for c, v, s in ((C[0], -d[0], 0), (C[-1], d[-1], len(C) - 1)):
        m = X[s * (n + 1):(s + 1) * (n + 1)]
        V = np.concatenate([[c], m])
        q = np.arange(n)
        S.ajoute(noeud, mat, V, np.tile(v, (len(V), 1)), None, sens(V, np.tile(v, (len(V), 1)), np.stack([0 * q, 1 + q, 2 + q], -1)))


def palonnier(S, nom, x, y, z, course=28.0):
    """Pédale : bras articulé en bas, barre moletée et arceau de talon ; pivot au plancher."""
    S.noeud(nom, pivot=(x, y, z), axe=(-1, 0, 0), course=course, mouvement="rotation", sens="positif = pied vers l'avant")
    for s in (-1, 1):
        tuyau(S, nom, "Cab_Metal", [(x + s * .038, y, z), (x + s * .040, y - .012, z + .09), (x + s * .040, y - .010, z + .165)], .0055, n=10, seg=8)
    tuyau(S, nom, "Cab_Metal", [(x - .050, y, z), (x + .050, y, z)], .007, n=12, seg=2)
    R = Repere((x, y - .014, z + .115), R_(-6))
    pave(S, nom, "Cab_Noir", R, (0, 0, 0), (.090, .006, .105), chanfrein=.0015)
    for k in range(7):
        pave(S, nom, "Cab_Gomme", R, (0, -.0042, -.042 + .014 * k), (.082, .0035, .006), chanfrein=.001)
    tuyau(S, nom, "Cab_Sangle", [(x - .046, y - .017, z + .080), (x - .030, y - .062, z + .100), (x + .030, y - .062, z + .100),
                                 (x + .046, y - .017, z + .080)], .0045, n=8, seg=16)


def manette(S, nom, a, b, couleur, cote=-1, long=.105, r=.0125, **k):
    """Poignée qui coulisse de a vers b le long d'une paroi, sur une tige ; cote : paroi (-1 gauche)."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    d = (b - a) / np.linalg.norm(b - a)
    S.noeud(nom, pivot=a, axe=b - a, course=round(float(np.linalg.norm(b - a)), 3), mouvement="translation", **k)
    t = np.linspace(-.5, .5, 9)
    tuyau(S, nom, couleur, [a + d * long * q for q in t], [r * .55, r * .92, r, r * .93, r * .97, r * .93, r, r * .92, r * .55], n=18, seg=28)
    m = a + d * long * .28
    tuyau(S, nom, "Cab_Metal", [m, m + (cote * .030, 0, -.004), m + (cote * .062, 0, -.006)], .006, n=10, seg=10)


def fente(S, noeud, a, b, x, cote=-1, larg=.016):
    """Fente sombre d'une manette dans la paroi, avec son enjoliveur vissé."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    d = b - a
    l = np.linalg.norm(d)
    R = Repere(0.5 * (a + b), 0)
    n = np.array([-cote, 0, 0.0])
    u = d / l
    R.R = np.stack([u, -n, np.cross(u, -n)], 1)
    R.o[0] = x
    pave(S, noeud, "Cab_Gris", R, (0, 0, 0), (l + .060, .004, larg + .022), chanfrein=.0014)
    pave(S, noeud, "Cab_Noir", R, (0, -.0004, 0), (l + .030, .004, larg), chanfrein=.0002)


def tirette(S, nom, p, axe, couleur="Cab_Jaune", r=.017, course=.05, **k):
    """Boule de largage au bout de son câble."""
    p, axe = np.asarray(p, float), np.asarray(axe, float) / np.linalg.norm(axe)
    S.noeud(nom, pivot=p, axe=axe, course=course, mouvement="translation", **k)
    R = Repere(p, 0)
    R.R = repere_axe(axe)
    a = np.linspace(0, np.pi, 15)
    tour(S, nom, couleur, R, (0, 0, 0), [(r * np.sin(t), r * np.cos(t)) for t in a], n=28, lisse=True)
    tour(S, nom, "Cab_Metal", R, (0, 0, 0), [(.0045, r + .004), (.0045, r * .8)], n=12)
    tuyau(S, nom, "Cab_Metal", [p, p - axe * (r + .055)], .0018, n=8, seg=2)


def levier_compensateur(S, nom, pied, haut=.075, course=14.0):
    """Petit levier plat à bouton vert, pivot en bas."""
    pied = np.asarray(pied, float)
    S.noeud(nom, pivot=pied, axe=(1, 0, 0), course=course, mouvement="rotation", sens="positif = vers l'arriere (a cabrer)")
    R = Repere(pied, 0)
    pave(S, nom, "Cab_Metal", R, (0, 0, haut / 2), (.003, .012, haut), chanfrein=.0008)
    a = np.linspace(0, np.pi, 13)
    tour(S, nom, "Cab_Vert", R, (0, 0, haut + .008), [(.0125 * np.sin(t), .0125 * np.cos(t)) for t in a], n=22, lisse=True)
