"""Harnais 4 points : sangles posées sur le siège par lancer de rayons, coulisses, boucle tournante."""

from __future__ import annotations

import numpy as np

from base import Repere, pave, sens, tour


class Drap:
    """Pose des sangles sur le siège : lancer de rayons sur les surfaces déjà versées."""

    def __init__(self, S, noeuds):
        from mathutils.bvhtree import BVHTree

        P, F, d = [], [], 0
        for n in noeuds:
            for m, l in S.noeuds[n]["prims"].items():
                for p, _, _, t, _ in l:
                    P.append(p)
                    F.append(t + d)
                    d += len(p)
        self.a = BVHTree.FromPolygons(np.concatenate(P).tolist(), np.concatenate(F).tolist())

    def pose(self, p, direction, haut=.25, dec=.004):
        from mathutils import Vector

        v = np.asarray(direction, float)
        v = v / np.linalg.norm(v)
        h = self.a.ray_cast(Vector(np.asarray(p, float) - v * haut), Vector(v), haut + .30)
        return np.asarray(p, float) if h[0] is None else np.array(h[0]) - v * dec


def sangle(S, noeud, pts, larg=.045, ep=.0016, n=40, mat="Cab_Sangle", normale=None):
    """Bande souple le long de points ; normale moyenne donnée par point."""
    from noyau import lisse

    pts, normale = np.asarray(pts, float), np.asarray(normale, float)
    l = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(pts, axis=0), axis=1))])
    t = np.linspace(0, l[-1], n)
    k = min(9, len(pts) + 2)
    C = np.stack([lisse(l, pts[:, i], k, 1e-6)(t) for i in range(3)], -1)
    M = np.stack([np.interp(t, l, normale[:, i]) for i in range(3)], -1)
    d = np.gradient(C, axis=0)
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    b = np.cross(d, M)
    b /= np.linalg.norm(b, axis=1, keepdims=True)
    M = np.cross(b, d)
    v = np.array([-1, -.96, -.5, 0, .5, .96, 1])
    bombe = np.array([0, .9, 1, 1, 1, .9, 0])
    for sg in (1, -1):
        P = C[:, None] + b[:, None] * v[None, :, None] * larg / 2 + M[:, None] * (sg * ep / 2 * bombe)[None, :, None]
        N = M[:, None] * sg + b[:, None] * np.array([-.5, -.25, 0, 0, 0, .25, .5])[None, :, None] * 1.0
        N /= np.linalg.norm(N, axis=2, keepdims=True)
        U = np.stack([np.tile(v * .5 + .5, (n, 1)), np.repeat((t / (larg * 2))[:, None], 7, 1)], -1)
        i, j = np.meshgrid(np.arange(n - 1), np.arange(6), indexing="ij")
        a = (i * 7 + j).ravel()
        T = np.concatenate([np.stack([a, a + 7, a + 8], -1), np.stack([a, a + 8, a + 1], -1)])
        P, N = P.reshape(-1, 3), N.reshape(-1, 3)
        S.ajoute(noeud, mat, P, N, U.reshape(-1, 2), sens(P, N, T))
    return C, M, d


def boucle_reglage(S, noeud, c, d, m, larg=.045):
    """Coulisse métallique d'une sangle."""
    b = np.cross(d, m)
    R = np.stack([b, -m, d], 1)
    r = Repere(c, 0)
    r.R = R
    for s in (-1, 1):
        pave(S, noeud, "Cab_Metal", r, (0, -.001, s * .012), (larg + .010, .0045, .005), chanfrein=.0012)
        pave(S, noeud, "Cab_Metal", r, (s * (larg / 2 + .003), -.001, 0), (.004, .0045, .028), chanfrein=.0012)
    pave(S, noeud, "Cab_Metal", r, (0, -.0025, 0), (larg + .004, .0035, .005), chanfrein=.0010)


def harnais(S, noeud, drap, hanche, epaules, ancrage, dossier):
    """Harnais 4 points posé sur le siège vide : bretelles, ventrales, boucle tournante."""
    hanche = np.asarray(hanche, float)
    vb = np.array([0, -.55, -1.0])
    bcl = drap.pose(hanche, vb, dec=.012)
    nb = -vb / np.linalg.norm(vb)
    for sx in (-1, 1):
        pts, nrm = [], []
        for t in np.linspace(0, 1, 15):
            p = np.array([sx * (.075 + .012 * np.sin(np.pi * t)) * (1 - t) + sx * .020 * t, 0, 0]) + (
                np.asarray(epaules, float) * (1 - t) + (hanche + (0, -.035, .02)) * t)
            v = np.array([0, -1.0, -.25]) * (1 - t) + vb * t
            pts.append(drap.pose(p, v, dec=.0055))
            nrm.append(-v / np.linalg.norm(v))
        # Passage par-dessus le dossier.
        haut = np.asarray(dossier, float) * (1, 1, 1)
        pts = [np.array([sx * .070, haut[1] - .10, haut[2] - .05]), np.array([sx * .072, haut[1] - .035, haut[2] + .012])] + pts
        nrm = [np.array([0, -.5, 1.0]), np.array([0, 0, 1.0])] + nrm
        C, M, d = sangle(S, noeud, pts, normale=nrm, n=70)
        i = 34
        boucle_reglage(S, noeud, C[i] + M[i] * .002, d[i], M[i] / np.linalg.norm(M[i]))
        # Ventrale.
        A = np.asarray(ancrage, float) * (sx, 1, 1)
        pts, nrm = [], []
        for t in np.linspace(0, 1, 11):
            p = A * (1 - t) + (bcl + (sx * .030, 0, 0)) * t
            v = np.array([sx * .9 * (1 - t), -.35, -1.0])
            q = drap.pose(p + (0, 0, .02), v, dec=.0060) if .12 < t < .97 else p
            pts.append(q)
            nrm.append(-v / np.linalg.norm(v))
        C, M, d = sangle(S, noeud, pts, normale=nrm, n=40)
        boucle_reglage(S, noeud, C[15] + M[15] * .002, d[15], M[15] / np.linalg.norm(M[15]))
        r = Repere(A, 0)
        tour(S, noeud, "Cab_Metal", r, (0, 0, 0), [(.012, .006), (.012, -.006), (.007, -.007), (0, -.007)], n=18, axe="x")
    # Boucle tournante.
    r = Repere(bcl + nb * .006, 0)
    x = np.array([1.0, 0, 0])
    r.R = np.stack([x, -nb, np.cross(x, -nb)], 1)
    tour(S, noeud, "Cab_Metal", r, (0, 0, 0), [(.0300, .006), (.0300, -.004), (.0280, -.006), (.0250, -.006), (.0250, -.010), (.0225, -.0125), (0, -.0135)], n=48)
    tour(S, noeud, "Cab_Rouge", r, (0, 0, 0), [(.0155, -.0128), (.0150, -.0150), (0, -.0155)], n=32)
    pave(S, noeud, "Cab_Index", r, (0, -.0157, 0), (.002, .0004, .020))
    for sx, sz in ((-1, 1), (1, 1), (-1, -.15), (1, -.15)):
        pave(S, noeud, "Cab_Metal", r, (sx * (.020 if sz > 0 else .036), .001, sz * .034), (.030 if sz > 0 else .026, .004, .026 if sz > 0 else .030), chanfrein=.001)
