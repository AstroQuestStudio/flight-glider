"""Formes de base des pièces de cockpit, versées dans une `scene_glb.Scene` : révolution, disque, pavé, vis."""

from __future__ import annotations

import numpy as np


class Repere:
    """Plan de planche : x droite, y vers l'avant (dans la planche), z haut ; o = origine, a = inclinaison (rad)."""

    def __init__(self, o, a):
        self.o = np.asarray(o, float)
        self.R = np.array([[1, 0, 0], [0, np.cos(a), -np.sin(a)], [0, np.sin(a), np.cos(a)]])

    def p(self, X):
        return np.asarray(X, float) @ self.R.T + self.o

    def n(self, X):
        return np.asarray(X, float) @ self.R.T


def tour(S, noeud, mat, rep, c, prof, n=40, axe="y", lisse=False):
    """Révolution autour de la normale de planche : prof = [(rayon, profondeur)] vu du pilote, arêtes vives par défaut."""
    prof = np.asarray(prof, float)
    a = np.linspace(0, 2 * np.pi, n + 1)
    P, N, T, d = [], [], [], 0
    seg = [prof] if lisse else [prof[i:i + 2] for i in range(len(prof) - 1)]
    for s in seg:
        t = np.gradient(s, axis=0) if len(s) > 2 else np.repeat(s[1:] - s[:1], 2, 0)
        nn = np.stack([-t[:, 1], t[:, 0]], -1)
        nn /= np.linalg.norm(nn, axis=1, keepdims=True) + 1e-12
        for (r, y), (nr, ny) in zip(s, nn):
            P.append(np.stack([r * np.cos(a), np.full(n + 1, y), r * np.sin(a)], -1))
            N.append(np.stack([nr * np.cos(a), np.full(n + 1, ny), nr * np.sin(a)], -1))
        for i in range(len(s) - 1):
            k = np.arange(n) + d + i * (n + 1)
            T += [np.stack([k, k + 1, k + n + 2], -1), np.stack([k, k + n + 2, k + n + 1], -1)]
        d += len(s) * (n + 1)
    P, N, T = np.concatenate(P), np.concatenate(N), np.concatenate(T)
    if axe == "z":  # tourne le solide pour un axe vertical (y du profil -> -z)
        Q = np.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]], float)
        P, N = P @ Q.T, N @ Q.T
    if axe == "x":
        Q = np.array([[0, 1, 0], [-1, 0, 0], [0, 0, 1]], float)
        P, N = P @ Q.T, N @ Q.T
    T = sens(P, N, T)
    S.ajoute(noeud, mat, rep.p(P + np.asarray(c, float)), rep.n(N), None, T)


def sens(P, N, T):
    f = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    ok = np.linalg.norm(f, axis=1) > 1e-14
    T, f = T[ok], f[ok]
    m = np.einsum("ij,ij->i", f, N[T].sum(1)) < 0
    T = T.copy()
    T[m] = T[m][:, [0, 2, 1]]
    return T


def disque(S, noeud, mat, rep, c, r, uv=None, n=48):
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    X = np.concatenate([[[0, 0]], np.stack([np.sin(a), np.cos(a)], -1)])
    P = np.stack([X[:, 0] * r, np.zeros(n + 1), X[:, 1] * r], -1) + np.asarray(c, float)
    k = np.arange(n)
    T = np.stack([0 * k, 1 + k, 1 + (k + 1) % n], -1)
    N = np.tile([0, -1.0, 0], (n + 1, 1))
    S.ajoute(noeud, mat, rep.p(P), rep.n(N), None if uv is None else uv(X[:, 0], X[:, 1]), sens(P, N, T))


def pave(S, noeud, mat, rep, c, dims, uv=None, chanfrein=0.0):
    """Boîte ; la face côté pilote peut porter une texture ; chanfrein : biseau de la face avant."""
    w, d, h = np.asarray(dims, float) / 2
    e = chanfrein
    av = np.array([[-w + e, -d, -h + e], [w - e, -d, -h + e], [w - e, -d, h - e], [-w + e, -d, h - e]])
    mi = np.array([[-w, -d + e, -h], [w, -d + e, -h], [w, -d + e, h], [-w, -d + e, h]])
    ar = mi * (1, 0, 1) + (0, d, 0)
    faces = [(av, uv)]
    for A, B in ((av, mi), (mi, ar)) if e > 0 else ((mi, ar),):
        for i in range(4):
            j = (i + 1) % 4
            faces.append((np.array([A[i], A[j], B[j], B[i]]), None))
    faces.append((ar[::-1], None))
    for q, g in faces:
        n = np.cross(q[1] - q[0], q[2] - q[0])
        n /= np.linalg.norm(n)
        if n @ (q.mean(0)) < 0:
            q, n = q[::-1], -n
        U = None
        if g is not None:
            U = g(q[:, 0] / (w - e), q[:, 2] / (h - e))
        T = np.array([[0, 1, 2], [0, 2, 3]])
        P = q + np.asarray(c, float)
        S.ajoute(noeud, "Cab_Cadrans" if g is not None else mat, rep.p(P), rep.n(np.tile(n, (4, 1))), U, sens(P, np.tile(n, (4, 1)), T))


def vis(S, noeud, rep, c, r=.0032, mat="Cab_Noir"):
    tour(S, noeud, mat, rep, c, [(r, .001), (r, -.0008), (r * .7, -.0018), (r * .5, -.0018), (r * .42, -.0006), (0, -.0006)], n=14)
