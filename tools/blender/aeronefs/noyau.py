"""Noyau géométrique des aéronefs : courbes lissées, surfaces paramétriques, découpes exactes, pièces à dépliage métrique.

Repère de travail (Blender) : +X droite, +Y avant, +Z haut, en mètres. Tout est en numpy, sans modificateur Blender :
les normales viennent des surfaces analytiques, donc aucun raccord ni aucune découpe ne se voit dans les reflets.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np

PROFILS = Path(__file__).resolve().parent / "profils"


# ------------------------------------------------------------------------------------------------ courbes


def _base_bspline(t, n):
    """Matrice (len(t), n + 3) des B-splines cubiques uniformes sur n intervalles, t dans [0, 1]."""
    x = np.clip(np.asarray(t, float), 0, 1) * n
    i = np.minimum(x.astype(int), n - 1)
    f = x - i
    b = np.stack([(1 - f) ** 3, 3 * f ** 3 - 6 * f ** 2 + 4, -3 * f ** 3 + 3 * f ** 2 + 3 * f + 1, f ** 3], -1) / 6
    m = np.zeros((len(x), n + 3))
    lignes = np.arange(len(x))
    for k in range(4):
        m[lignes, i + k] = b[:, k]
    return m


def lisse(xs, ys, n=10, regul=1e-4, poids=None):
    """Courbe C2 au plus près des points (moindres carrés) : pas d'ondulation dans les reflets."""
    xs, ys = np.asarray(xs, float), np.asarray(ys, float)
    x0, x1 = xs.min(), xs.max()
    a = _base_bspline((xs - x0) / (x1 - x0), n)
    w = np.ones(len(xs)) if poids is None else np.asarray(poids, float)
    d = np.zeros((n + 1, n + 3))
    for i in range(n + 1):
        d[i, i:i + 3] = (1, -2, 1)
    g = np.vstack([a * w[:, None], d * regul ** 0.5])
    c = np.linalg.lstsq(g, np.concatenate([ys * w, np.zeros(n + 1)]), rcond=None)[0]

    def f(x):
        x = np.asarray(x, float)
        return (_base_bspline(((x - x0) / (x1 - x0)).ravel(), n) @ c).reshape(x.shape)

    return f


def lineaire(xs, ys):
    xs, ys = np.asarray(xs, float), np.asarray(ys, float)
    return lambda x: np.interp(x, xs, ys)


def adouci(xs, ys, r):
    """Ligne brisée dont les cassures sont arrondies sur +/- r (moyenne glissante de la droite)."""
    f = lineaire(xs, ys)
    k = np.linspace(-1, 1, 9)
    p = 1 - k ** 2 + 0.05
    p /= p.sum()
    lo, hi = min(xs), max(xs)

    def g(x):
        x = np.asarray(x, float)
        rr = np.minimum(r, np.minimum(np.abs(x - lo), np.abs(hi - x)))
        return sum(pi * f(x + ki * rr) for ki, pi in zip(k, p))

    return g


def marche(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def profil(nom, epaisseur=None):
    """Profil réel (base UIUC) -> z(tau), tau dans [-1, 1] : tau > 0 extrados, tau < 0 intrados, x = tau^2."""
    pts = []
    for ligne in (PROFILS / f"{nom}.dat").read_text(errors="ignore").splitlines()[1:]:
        try:
            x, z = map(float, ligne.split()[:2])
        except ValueError:
            continue
        if -0.05 <= x <= 1.01 and abs(z) < 0.5:
            pts.append((x, z))
    p = np.array(pts)
    # Deux formats : contour continu (bord de fuite, extrados, nez, intrados) ou extrados puis intrados depuis le nez.
    saut = np.where(np.diff(p[:, 0]) < -0.6)[0]
    if p[0, 0] < 0.5 and len(saut):
        haut, bas = p[:saut[0] + 1], p[saut[0] + 1:]
    else:
        i = int(np.argmin(p[:, 0]))
        haut, bas = p[:i + 1][::-1], p[i:]
    if haut[:, 1].mean() < bas[:, 1].mean():
        haut, bas = bas, haut
    tau = np.concatenate([-np.sqrt(np.clip(bas[:, 0], 0, 1)), np.sqrt(np.clip(haut[:, 0], 0, 1))])
    z = np.concatenate([bas[:, 1], haut[:, 1]])
    f = lisse(np.concatenate([tau, [-1, 1]]), np.concatenate([z, [0, 0]]), 26, 1e-7,
              np.concatenate([np.ones(len(z)), [20, 20]]))
    t = np.linspace(0, 1, 200)
    ep = (f(t) - f(-t)).max()
    if epaisseur is None:
        return f
    k = epaisseur / ep

    def g(q):  # On change l'épaisseur sans toucher à la cambrure.
        q = np.asarray(q, float)
        a, b = f(q), f(-q)
        return 0.5 * (a + b) + 0.5 * (a - b) * k

    return g


def profil_symetrique(ep, xt=0.36):
    """Profil laminaire symétrique (empennages) : nez elliptique, maximum à xt, fuite presque droite."""

    def f(tau):
        x = np.asarray(tau, float) ** 2
        av = np.sqrt(np.clip(1 - ((xt - np.minimum(x, xt)) / xt) ** 2, 0, 1)) ** 1.05
        u = np.clip((x - xt) / (1 - xt), 0, 1)
        ar = 1 - 1.35 * u ** 2 + 0.35 * u ** 3
        return np.sign(tau) * 0.5 * ep * np.where(x < xt, av, np.clip(ar, 0, 1))

    t = np.linspace(-1, 1, 161)
    return lisse(t, f(t), 24, 1e-7)


# ------------------------------------------------------------------------------------------------ grilles


def grille(nu, nv, garde=None):
    """Triangles d'une grille (nu, nv) ; garde[i, j] = cellule conservée."""
    i, j = np.meshgrid(np.arange(nu - 1), np.arange(nv - 1), indexing="ij")
    if garde is None:
        garde = np.ones((nu - 1, nv - 1), bool)
    i, j = i[garde], j[garde]
    a, b, c, d = i * nv + j, (i + 1) * nv + j, (i + 1) * nv + j + 1, i * nv + j + 1
    return np.concatenate([np.stack([a, b, c], -1), np.stack([a, c, d], -1)])


def normales_surface(S, Q, h=1e-4, bornes=None):
    """Normales par différences centrées de la surface S(Q) ; Q = (n, 2)."""
    out = []
    for k in (0, 1):
        e = np.zeros(2)
        e[k] = h
        a, b = Q + e, Q - e
        if bornes is not None:
            a, b = np.clip(a, bornes[0], bornes[1]), np.clip(b, bornes[0], bornes[1])
        out.append(S(a) - S(b))
    n = np.cross(out[0], out[1])
    l = np.linalg.norm(n, axis=1, keepdims=True)
    return n / np.where(l < 1e-14, 1, l)


def normales_maillage(P, T):
    f = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    n = np.zeros_like(P)
    for k in range(3):
        np.add.at(n, T[:, k], f)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-14)


def oriente(P, N, T):
    """Aligne l'ordre des sommets sur les normales, triangle par triangle, et retire les triangles nuls."""
    f = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    garde = np.linalg.norm(f, axis=1) > 1e-10
    T, f = T[garde], f[garde]
    s = np.einsum("ij,ij->i", f, N[T].sum(1)) < 0
    T = T.copy()
    T[s] = T[s][:, [0, 2, 1]]
    return T


def decoupe(Q, T, f):
    """Coupe exactement les triangles le long de f(Q) = 0. Renvoie Q', T', dedans (f > 0) par triangle."""
    v = f(Q).astype(float)
    ar = np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0)

    def croise():
        a, b = ar[:, 0], ar[:, 1]
        return ar[(v[a] * v[b] < 0)]

    c = croise()
    t = v[c[:, 0]] / (v[c[:, 0]] - v[c[:, 1]])
    v[c[t < 0.06, 0]] = 0.0
    v[c[t > 0.94, 1]] = 0.0
    c = croise()
    lo, hi = np.zeros(len(c)), np.ones(len(c))
    s0 = np.sign(v[c[:, 0]])
    for _ in range(22):
        m = 0.5 * (lo + hi)
        q = Q[c[:, 0]] * (1 - m[:, None]) + Q[c[:, 1]] * m[:, None]
        meme = np.sign(f(q)) == s0
        lo, hi = np.where(meme, m, lo), np.where(meme, hi, m)
    m = 0.5 * (lo + hi)[:, None]
    base = len(Q)
    neuf = {(int(a), int(b)): base + k for k, (a, b) in enumerate(c)}
    Q2 = np.concatenate([Q, Q[c[:, 0]] * (1 - m) + Q[c[:, 1]] * m])
    sg = np.sign(v).astype(int)
    st = sg[T]
    entier = ~((st.max(1) > 0) & (st.min(1) < 0))
    tris = [T[entier]]
    dedans = [st[entier].max(1) > 0]
    # Triangles entièrement sur la ligne : on tranche au centre.
    zero = np.all(st[entier] == 0, axis=1)
    if zero.any():
        dedans[0][zero] = f(Q[tris[0][zero]].mean(1)) > 0
    ex, ed = [], []

    def coupe(a, b):
        return neuf[(min(a, b), max(a, b))]

    for tri in T[~entier]:
        a, b, d = (int(x) for x in tri)
        for _ in range(3):
            if sg[a] != 0 and sg[b] * sg[d] >= 0 and not (sg[b] == 0 and sg[d] == 0) and (
                    sg[b] != sg[a] or sg[b] == 0) and (sg[d] != sg[a] or sg[d] == 0):
                break
            a, b, d = b, d, a
        if sg[b] == 0:
            q = coupe(a, d)
            ex += [(a, b, q), (b, d, q)]
            ed += [sg[a] > 0, sg[d] > 0]
        elif sg[d] == 0:
            q = coupe(a, b)
            ex += [(a, q, d), (q, b, d)]
            ed += [sg[a] > 0, sg[b] > 0]
        else:
            p, q = coupe(a, b), coupe(a, d)
            ex += [(a, p, q), (p, b, d), (p, d, q)]
            ed += [sg[a] > 0, sg[b] > 0, sg[b] > 0]
    if ex:
        tris.append(np.array(ex))
        dedans.append(np.array(ed))
    return Q2, np.concatenate(tris), np.concatenate(dedans)


def compacte(T, *attributs):
    u, inv = np.unique(T.ravel(), return_inverse=True)
    return (inv.reshape(T.shape),) + tuple(a[u] for a in attributs)


def contours(T):
    """Boucles de bord orientées d'une région de triangles (plus longue d'abord)."""
    e = np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]])
    vus = {(int(a), int(b)) for a, b in e}
    suiv: dict[int, list[int]] = {}
    for a, b in vus:
        if (b, a) not in vus:
            suiv.setdefault(a, []).append(b)
    boucles = []
    while suiv:
        a = next(iter(suiv))
        ch = [a]
        while ch[-1] in suiv:
            l = suiv[ch[-1]]
            n = l.pop()
            if not l:
                del suiv[ch[-1]]
            if n == ch[0]:
                break
            ch.append(n)
        boucles.append(ch)
    return sorted(boucles, key=len, reverse=True)


# ------------------------------------------------------------------------------------------------ pièces


class Piece:
    """Un îlot du dépliage : sommets, normales, coordonnées métriques, matériau par triangle, canaux pour la peinture."""

    def __init__(self, noeud, tag, P, N, UV, T, mat, aux, densite, style):
        self.noeud, self.tag, self.P, self.N, self.UV, self.T = noeud, tag, P, N, UV, T
        self.mat, self.aux, self.densite, self.style = mat, aux, densite, style


class Modele:
    def __init__(self, nom):
        self.nom = nom
        self.pieces: list[Piece] = []
        self.verre: list[tuple] = []
        self.noeuds: dict[str, dict] = {}  # nom -> pivot (repère de la fiche) et propriétés glTF

    def ajoute(self, noeud, P, T, N=None, UV=None, mat="Mat_Body", tag="", aux=None, densite=1.0, oriente_auto=True,
               **style):
        P = np.asarray(P, float)
        T = np.asarray(T, int)
        if len(T) == 0:
            return None
        if N is None:
            N = normales_maillage(P, T)
        elif oriente_auto:
            T = oriente(P, N, T)
        mats = np.full(len(T), mat, object) if isinstance(mat, str) else np.asarray(mat, object)
        aux = np.zeros((len(P), 4)) if aux is None else np.asarray(aux, float)
        if aux.shape[1] < 4:
            aux = np.hstack([aux, np.zeros((len(P), 4 - aux.shape[1]))])
        p = Piece(noeud, tag, P, N, np.asarray(UV, float), T, mats, aux, densite, style)
        self.pieces.append(p)
        return p

    def mobile(self, nom, pivot, axe, course, commande, courbe=None, mouvement="rotation", parent=None, **extras):
        """Déclare une pièce mobile (contrat du moteur) : pivot sur l'axe, axe en repère de travail, course en degrés ou en mètres."""
        a = np.asarray(axe, float)
        a = a / np.linalg.norm(a)
        if course < 0:
            a, course = -a, -course
        ex = dict(commande=commande, axe=[round(float(v), 6) + 0.0 for v in (a[0], a[2], -a[1])], course=round(float(course), 4),
                  mouvement=mouvement, **extras)
        if courbe is not None:
            ex["courbe"] = [[round(float(u), 4), round(float(v), 5)] for u, v in courbe]
        self.noeuds[nom] = dict(pivot=np.asarray(pivot, float).copy(), parent=parent, extras=ex)
        return nom

    # -- formes simples --------------------------------------------------------------------------------------------

    def nappe(self, noeud, G, mat="Mat_Dark", tag="", densite=0.6, boucle=False, lisse_n=True, vers=None,
              dehors=None, aux=None, **style):
        """Grille de points G (nu, nv, 3) -> pièce, dépliage par longueurs d'arc. boucle : v fermé (dernier = premier).

        Face visible : du côté de la direction `vers`, ou à l'opposé des points `dehors`."""
        G = np.asarray(G, float)
        retourne = False
        if vers is not None or dehors is not None:
            f = np.cross(G[1:, :-1] - G[:-1, :-1], G[:-1, 1:] - G[:-1, :-1]) + np.cross(
                G[1:, 1:] - G[:-1, 1:], G[1:, 1:] - G[1:, :-1])
            m = 0.25 * (G[1:, :-1] + G[:-1, :-1] + G[:-1, 1:] + G[1:, 1:])
            if vers is not None:
                r = np.asarray(vers, float)
            else:
                d = np.asarray(dehors, float)
                r = m - (0.5 * (d[1:, :1] + d[:-1, :1]) if d.ndim == 3 else d)
            retourne = float((f * r).sum()) < 0
        nu, nv = G.shape[:2]
        du = np.gradient(G, axis=0)
        dv = np.gradient(G, axis=1)
        if boucle:
            dv[:, 0] = dv[:, -1] = 0.5 * (G[:, 1] - G[:, -2])
        N = np.cross(du, dv).reshape(-1, 3)
        l = np.linalg.norm(N, axis=1, keepdims=True)
        N = N / np.where(l < 1e-12, 1, l)
        if retourne:
            N = -N
        T = grille(nu, nv)
        P = G.reshape(-1, 3)
        if retourne:
            T = T[:, [0, 2, 1]]
        # Normales nulles (pôles) : reprises du maillage.
        nm = normales_maillage(P, T)
        N = np.where(l < 1e-12, nm, N) if lisse_n else nm
        au = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(G, axis=0), axis=2).max(1))])
        av = np.concatenate([np.zeros((nu, 1)), np.cumsum(np.linalg.norm(np.diff(G, axis=1), axis=2), 1)], 1)
        av = av - av[:, -1:] * 0.5
        UV = np.stack([np.repeat(au[:, None], nv, 1), av], -1).reshape(-1, 2)
        return self.ajoute(noeud, P, T, N, UV, mat, tag, None if aux is None else np.asarray(aux).reshape(nu * nv, -1),
                           densite, oriente_auto=False, **style)

    def tube(self, noeud, pts, r, mat="Mat_Dark", n=10, densite=0.5, bouts=True, **style):
        pts = np.asarray(pts, float)
        r = np.broadcast_to(np.asarray(r, float), (len(pts),))
        d = np.gradient(pts, axis=0)
        d /= np.linalg.norm(d, axis=1, keepdims=True)
        u = np.cross(d[0], (0.0, 0.0, 1.0) if abs(d[0][2]) < 0.9 else (1.0, 0.0, 0.0))
        rings = []
        a = np.linspace(0, 2 * np.pi, n + 1)
        for p, di, ri in zip(pts, d, r):
            u = u - di * u.dot(di)
            u /= np.linalg.norm(u)
            v = np.cross(di, u)
            rings.append(p + ri * (np.cos(a)[:, None] * u + np.sin(a)[:, None] * v))
        G = np.array(rings)
        if bouts:
            G = np.concatenate([np.repeat(pts[:1, None], n + 1, 1), G, np.repeat(pts[-1:, None], n + 1, 1)])
        axe = np.concatenate([pts[:1], pts, pts[-1:]]) if bouts else pts
        return self.nappe(noeud, G, mat, densite=densite, boucle=True, dehors=axe[:, None], **style)

    def tour(self, noeud, centre, prof, axe=0, n=40, mat="Mat_Dark", densite=0.6, **style):
        """Solide de révolution autour de l'axe donné : prof = [(position sur l'axe, rayon)]."""
        a = np.linspace(0, 2 * np.pi, n + 1)
        prof = np.asarray(prof, float)
        G = np.zeros((len(prof), n + 1, 3))
        i, j = [(1, 2), (2, 0), (0, 1)][axe]
        G[..., axe] = prof[:, :1]
        G[..., i] = prof[:, 1:] * np.cos(a)
        G[..., j] = prof[:, 1:] * np.sin(a)
        ax = np.zeros((len(prof), 1, 3))
        ax[..., axe] = prof[:, :1]
        k = np.asarray(centre, float)
        return self.nappe(noeud, G + k, mat, densite=densite, boucle=True, dehors=0.5 * (ax + ax.mean(0)) + k, **style)

    def pave(self, noeud, centre, dims, mat="Mat_Dark", R=None, densite=0.5, arrondi=0.0, **style):
        """Boîte, six faces séparées ; R = matrice 3x3 d'orientation."""
        R = np.eye(3) if R is None else np.asarray(R, float)
        h = np.asarray(dims, float) / 2
        for ax in range(3):
            i, j = (ax + 1) % 3, (ax + 2) % 3
            for s in (-1, 1):
                G = np.zeros((2, 2, 3))
                for a in (0, 1):
                    for b in (0, 1):
                        p = np.zeros(3)
                        p[ax], p[i], p[j] = s * h[ax], (2 * a - 1) * h[i], (2 * b - 1) * h[j]
                        G[a, b] = np.asarray(centre, float) + R @ p
                self.nappe(noeud, G, mat, densite=densite, dehors=np.asarray(centre, float), **style)

    def plaque(self, noeud, contour, epaisseur, mat="Mat_Dark", densite=1.0, normale=None, face=None, **style):
        """Plaque plane convexe ou étoilée depuis son centre : contour (n, 3), extrudée le long de sa normale."""
        C = np.asarray(contour, float)
        c = C.mean(0)
        n = np.cross(C - c, np.roll(C, -1, 0) - c).sum(0)
        n /= np.linalg.norm(n)
        if normale is not None and n.dot(normale) < 0:
            C, n = C[::-1], -n
        u = np.array([1.0, 0, 0]) - n * n[0]
        u = u / np.linalg.norm(u) if np.linalg.norm(u) > 1e-3 else np.array([0, 1.0, 0])
        v = np.cross(n, u)
        for s, dec in ((1, 0.0), (-1, epaisseur)):
            P = np.concatenate([[c], C]) - n * dec
            k = np.arange(len(C))
            T = np.stack([np.zeros_like(k), 1 + k, 1 + (k + 1) % len(C)], -1)
            if s < 0:
                T = T[:, [0, 2, 1]]
            UV = np.stack([(P - c) @ u, (P - c) @ v], -1)
            st = dict(style)
            if s > 0 and face:
                st.update(face)
            self.ajoute(noeud, P, T, np.repeat((n * s)[None], len(P), 0), UV, mat, densite=densite if s > 0 else 0.2,
                        aux=np.hstack([UV, np.zeros((len(P), 2))]), oriente_auto=False, **st)
        F = np.concatenate([C, C[:1]])
        self.nappe(noeud, np.stack([F, F - n * epaisseur]), mat, densite=0.4, dehors=c, **style)


def pont(A, B, bombe, direction, n=7):
    """Nappe entre deux lignes A et B (n, 3), bombée d'une demi-ellipse : fermeture d'une fente ou nez de gouverne."""
    A, B = np.asarray(A, float), np.asarray(B, float)
    ph = np.linspace(0, np.pi, n)
    m, d = 0.5 * (A + B), 0.5 * (A - B)
    r = np.linalg.norm(d, axis=1, keepdims=True) * bombe
    return np.stack([m + d * np.cos(p) + np.asarray(direction, float) * r * np.sin(p) for p in ph], 1)
