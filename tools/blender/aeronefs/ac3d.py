"""Lecture des maillages AC3D (modèles FlightGear libres) dans le repère de travail (+X droite, +Y avant, +Z haut)."""

from __future__ import annotations

from pathlib import Path

import numpy as np


class Objet:
    """Triangles non soudés : positions, coordonnées de texture et groupe de lissage par coin."""

    def __init__(self, nom, V, F, U, lisse, pli, texture):
        self.nom, self.V, self.F, self.U, self.lisse, self.pli, self.texture = nom, V, F, U, lisse, pli, texture

    def coins(self):
        """P, N, U (n*3, .) : normales lissées jusqu'à l'angle de pli."""
        V, F = self.V, self.F
        f = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
        a = np.linalg.norm(f, axis=1)
        ok = a > 1e-12
        F, U, f, a, li = F[ok], self.U[ok], f[ok], a[ok], self.lisse[ok]
        u = f / a[:, None]
        # Sommets confondus soudés pour le lissage.
        _, inv = np.unique(np.round(V, 5), axis=0, return_inverse=True)
        W = inv.reshape(-1)[F]
        voisins: dict[int, list] = {}
        for i, t in enumerate(W):
            for k in t:
                voisins.setdefault(int(k), []).append(i)
        N = np.repeat(u[:, None], 3, 1).copy()
        cp = np.cos(np.radians(self.pli))
        for i, t in enumerate(W):
            if not li[i]:
                continue
            for c, k in enumerate(t):
                v = np.array(voisins[int(k)])
                m = v[(u[v] @ u[i]) >= cp]
                n = f[m].sum(0)
                l = np.linalg.norm(n)
                if l > 0:
                    N[i, c] = n / l
        return V[F].reshape(-1, 3), N.reshape(-1, 3), U.reshape(-1, 2)


def lire(chemin, decalage=(0.0, 0.0, 0.0)) -> dict[str, Objet]:
    L = Path(chemin).read_text(errors="ignore").splitlines()
    objets: dict[str, Objet] = {}
    pile = [(np.zeros(3), np.eye(3))]
    restant = [1]
    i, cour = 0, None

    def debut():
        return dict(nom="", tex="", loc=np.zeros(3), rot=np.eye(3), V=np.zeros((0, 3)), F=[], U=[], S=[], pli=45.0)

    while i < len(L):
        t = L[i].split()
        i += 1
        if not t:
            continue
        m = t[0]
        if m == "OBJECT":
            cour = debut()
        elif m == "name":
            cour["nom"] = " ".join(t[1:]).strip('"')
        elif m == "texture":
            cour["tex"] = t[1].strip('"')
        elif m == "data":
            i += 1
        elif m == "crease":
            cour["pli"] = float(t[1])
        elif m == "loc":
            cour["loc"] = np.array(t[1:4], float)
        elif m == "rot":
            cour["rot"] = np.array(t[1:10], float).reshape(3, 3)
        elif m == "numvert":
            n = int(t[1])
            cour["V"] = np.array([L[i + j].split()[:3] for j in range(n)], float).reshape(-1, 3)
            i += n
        elif m == "SURF":
            fl = int(t[1], 16)
        elif m == "refs":
            n = int(t[1])
            r = [L[i + j].split() for j in range(n)]
            i += n
            if (fl & 0xF) == 0 and n >= 3:
                idx = [int(q[0]) for q in r]
                uv = [(float(q[1]), float(q[2])) for q in r]
                for a, b, c in _eventail(cour["V"], idx):
                    cour["F"].append((idx[a], idx[b], idx[c]))
                    cour["U"].append((uv[a], uv[b], uv[c]))
                    cour["S"].append(bool(fl & 0x10))
        elif m == "kids":
            o, R = pile[-1]
            restant[-1] -= 1
            R2 = R @ cour["rot"].T
            o2 = o + R @ cour["loc"]
            if len(cour["F"]):
                V = cour["V"] @ R2.T + o2
                P = np.stack([-V[:, 2], -V[:, 0], V[:, 1]], -1) + np.asarray(decalage)
                objets[cour["nom"]] = Objet(cour["nom"], P, np.array(cour["F"]), np.array(cour["U"], float),
                                            np.array(cour["S"]), cour["pli"], cour["tex"])
            k = int(t[1])
            pile.append((o2, R2))
            restant.append(k)
            while len(restant) > 1 and restant[-1] == 0:
                restant.pop()
                pile.pop()
    return objets


def _eventail(V, idx):
    """Triangulation d'un polygone, concave accepté (découpe d'oreilles)."""
    n = len(idx)
    if n == 3:
        return [(0, 1, 2)]
    P = V[idx]
    nrm = np.zeros(3)
    for k in range(n):
        a, b = P[k], P[(k + 1) % n]
        nrm += np.cross(a, b)
    ax = int(np.argmax(np.abs(nrm)))
    q = np.delete(P, ax, 1)
    s = np.sign(nrm[ax]) * (1 if ax != 1 else -1) or 1.0
    cr = lambda a, b, c: s * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
    r = list(range(n))
    out = []
    garde = 0
    while len(r) > 3 and garde < 4 * n * n:
        for k in range(len(r)):
            a, b, c = r[k - 1], r[k], r[(k + 1) % len(r)]
            garde += 1
            if cr(q[a], q[b], q[c]) <= 1e-14:
                continue
            if any(cr(q[a], q[b], q[p]) >= 0 and cr(q[b], q[c], q[p]) >= 0 and cr(q[c], q[a], q[p]) >= 0
                   for p in r if p not in (a, b, c)):
                continue
            out.append((a, b, c))
            r.pop(k)
            break
        else:
            r_ = [(r[0], r[k], r[k + 1]) for k in range(1, len(r) - 1)]
            return out + r_
    if len(r) == 3:
        out.append(tuple(r))
    return out
