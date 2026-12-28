"""Surfaces d'aéronef : fuselage défini par ses lignes, voilure à profils réels, congés de raccord, gouvernes à charnière."""

from __future__ import annotations

import numpy as np

from noyau import adouci, compacte, contours, decoupe, grille, lisse, normales_surface, oriente, pont


class Fuselage:
    """Lignes dessus / dessous / demi-largeur / hauteur du maître-couple en fonction de y (nez = plus grand y).

    La coupe est une superellipse par moitié (exposants haut et bas). Les lignes sont lissées en fonction de
    q = sqrt(y_nez - y), ce qui donne d'office un nez rond.
    """

    def __init__(self, table, n=11, regul=3e-4):
        t = np.array(sorted(table, key=lambda r: -r[0]), float)
        self.y_nez, self.y_fin = t[0, 0], t[-1, 0]
        q = np.sqrt(self.y_nez - t[:, 0])
        w = np.ones(len(q))
        w[0] = 6
        # Le nez se referme sur la hauteur du centre.
        z0 = t[0, 4]
        t[0, 1:4] = z0, z0, 0.0
        qd = np.linspace(0, q[-1], 90)
        c = [np.interp(qd, q, t[:, k]) for k in range(1, 7)]
        # Interpolation d'abord cubique locale (Catmull) pour ne pas aplatir les lignes entre stations.
        c = [_catmull(q, t[:, k], qd) for k in range(1, 7)]
        wd = np.ones(90)
        wd[0] = 12
        f = [lisse(qd, v, n + 4, regul, wd) for v in c]
        self._haut, self._bas, self._larg, self._zc, self._nh, self._nb = f
        self.q_fin = q[-1]

    def q(self, y):
        return np.sqrt(np.maximum(self.y_nez - np.asarray(y, float), 0))

    def lignes(self, y):
        q = self.q(y)
        zc = self._zc(q)
        eps = 1e-4
        return (np.maximum(self._haut(q), zc + eps), np.minimum(self._bas(q), zc - eps),
                np.maximum(self._larg(q), eps), zc, self._nh(q), self._nb(q))

    def S(self, Q, dec=0.0):
        """Q = (q, theta) ; theta = 0 en haut, positif à droite."""
        q, th = Q[:, 0], Q[:, 1]
        y = self.y_nez - q ** 2
        h, b, w, zc, nh, nb = self.lignes(y)
        s, c = np.sin(th), np.cos(th)
        n = np.where(c >= 0, nh, nb)
        k = np.where(c >= 0, h - zc, zc - b)
        r = ((np.abs(s) / w) ** n + (np.abs(c) / k) ** n) ** (-1 / n)
        return np.stack([r * s, y, zc + r * c], -1)

    def N(self, Q):
        Q = Q.copy()
        Q[:, 0] = np.maximum(Q[:, 0], 0.012)
        n = normales_surface(self.S, Q, 2e-3)
        p = self.S(Q)
        zc = self._zc(Q[:, 0])
        ext = np.stack([p[:, 0], np.zeros(len(p)), p[:, 2] - zc], -1)
        s = np.sign(np.einsum("ij,ij->i", n, ext))
        return n * np.where(s == 0, 1, s)[:, None]

    def demi_largeur(self, y, z):
        h, b, w, zc, nh, nb = self.lignes(y)
        haut = z >= zc
        n, k = np.where(haut, nh, nb), np.where(haut, h - zc, zc - b)
        u = np.clip(np.abs(z - zc) / k, 0, 1)
        return w * np.clip(1 - u ** n, 0, 1) ** (1 / n)

    def z_dessus(self, y, x, dessous=False):
        h, b, w, zc, nh, nb = self.lignes(y)
        n, k = (nb, zc - b) if dessous else (nh, h - zc)
        u = np.clip(np.abs(x) / w, 0, 1)
        z = k * np.clip(1 - u ** n, 0, 1) ** (1 / n)
        return zc - z if dessous else zc + z

    def theta(self, y, z):
        """Angle polaire du point de peau de droite à la hauteur z (z = None : dessus)."""
        if z is None:
            return 0.0
        zc = float(self.lignes(y)[3])
        return float(np.arctan2(self.demi_largeur(np.array(y), np.array(z)), z - zc))


def _catmull(x, y, xi):
    m = np.gradient(y, x)
    i = np.clip(np.searchsorted(x, xi) - 1, 0, len(x) - 2)
    h = x[i + 1] - x[i]
    t = (xi - x[i]) / h
    return ((2 * t ** 3 - 3 * t ** 2 + 1) * y[i] + (t ** 3 - 2 * t ** 2 + t) * h * m[i]
            + (-2 * t ** 3 + 3 * t ** 2) * y[i + 1] + (t ** 3 - t ** 2) * h * m[i + 1])


class Contour:
    """Contour fermé tracé sur la peau en (y, abscisse curviligne depuis le dessus), symétrique ; distance signée."""

    R = 0.33

    def __init__(self, fus: Fuselage, points, ouvert_haut=True, lissage=2):
        P = np.array([(y, fus.theta(y, z) * self.R) for y, z in points], float)
        if ouvert_haut:  # points de l'avant (dessus) à l'arrière (dessus) par le côté droit ; on ajoute le miroir
            P = np.concatenate([P, (P * (1, -1))[::-1][1:-1]])
        for _ in range(lissage):  # Chaikin : arrondit les angles sans déborder
            Q = np.roll(P, -1, 0)
            P = np.stack([0.8 * P + 0.2 * Q, 0.2 * P + 0.8 * Q], 1).reshape(-1, 2)
        self.P = P

    def __call__(self, y, th):
        X = np.stack([np.asarray(y, float), np.asarray(th, float) * self.R], -1)
        A, B = self.P, np.roll(self.P, -1, 0)
        d2 = np.full(len(X), 1e9)
        dans = np.zeros(len(X), bool)
        for a, b in zip(A, B):
            ab, ax = b - a, X - a
            l2 = max(ab @ ab, 1e-12)
            t = np.clip(ax @ ab / l2, 0, 1)
            d2 = np.minimum(d2, ((ax - t[:, None] * ab) ** 2).sum(1))
            c = (a[1] > X[:, 1]) != (b[1] > X[:, 1])
            with np.errstate(divide="ignore", invalid="ignore"):
                xi = a[0] + (X[:, 1] - a[1]) * ab[0] / (ab[1] if ab[1] else 1e-12)
            dans ^= c & (X[:, 0] < xi)
        return np.sqrt(d2) * np.where(dans, 1, -1)


class Peau:
    """Peau du fuselage en grille (q, theta), découpée par des champs successifs, puis versée en pièces."""

    def __init__(self, fus: Fuselage, q, th):
        self.fus = fus
        Q = np.stack(np.meshgrid(q, th, indexing="ij"), -1).reshape(-1, 2)
        self.Q, self.T = Q, grille(len(q), len(th))
        self.zone = np.full(len(self.T), "peau", object)

    def coupe(self, champ, nom, dans=("peau",)):
        """Les triangles de zones `dans` où champ(y, theta) > 0 deviennent la zone `nom` (bord exact)."""
        f = lambda Q: champ(self.fus.y_nez - Q[:, 0] ** 2, Q[:, 1])
        m = np.isin(self.zone, dans)
        zones, tris, zs = np.unique(self.zone.astype(str)), [], []
        # Toute la grille est coupée ensemble : les voisins restent raccordés.
        id_z = {z: i for i, z in enumerate(zones)}
        Q2, T2, ded, orig = _decoupe_suivie(self.Q, self.T, f)
        z = self.zone[orig]
        z[ded & m[orig]] = nom
        self.Q, self.T, self.zone = Q2, T2, z

    def extrait(self, zones, dec=0.0):
        """Q, T, P, N d'un ensemble de zones ; dec > 0 : décalage vers l'intérieur."""
        T, Q = compacte(self.T[np.isin(self.zone, zones)], self.Q)
        P, N = self.fus.S(Q), self.fus.N(Q)
        return Q, oriente(P, N, T), P - N * dec, N

    def uv(self, Q):
        """Dépliage : abscisse le long du profil, puis arc de circonférence depuis le dessus."""
        qs = np.linspace(0, self.fus.q_fin, 400)
        h, b, w, zc, *_ = self.fus.lignes(self.fus.y_nez - qs ** 2)
        pas = np.hypot(np.diff(qs ** 2), 0.6 * np.diff(w))
        u = np.interp(Q[:, 0], qs, np.concatenate([[0], np.cumsum(pas)]))
        # Arc : intégré sur une table (q, theta).
        th = np.linspace(-np.pi, np.pi, 181)
        qt = np.linspace(0.0, self.fus.q_fin, 160)
        G = np.stack(np.meshgrid(qt, th, indexing="ij"), -1).reshape(-1, 2)
        X = self.fus.S(G).reshape(160, 181, 3)
        a = np.concatenate([np.zeros((160, 1)), np.cumsum(np.linalg.norm(np.diff(X, axis=1), axis=2), 1)], 1)
        a -= a[:, 90:91]
        i = np.clip(Q[:, 0] / self.fus.q_fin * 159, 0, 158.999)
        j = np.clip((Q[:, 1] + np.pi) / (2 * np.pi) * 180, 0, 179.999)
        i0, j0 = i.astype(int), j.astype(int)
        fi, fj = i - i0, j - j0
        v = ((1 - fi) * (1 - fj) * a[i0, j0] + fi * (1 - fj) * a[i0 + 1, j0]
             + (1 - fi) * fj * a[i0, j0 + 1] + fi * fj * a[i0 + 1, j0 + 1])
        return np.stack([u, v], -1)

    def bord(self, zones):
        """Boucles de bord (indices dans Q) d'un ensemble de zones."""
        T = self.T[np.isin(self.zone, zones)]
        return contours(oriente(self.fus.S(self.Q), self.fus.N(self.Q), T))


def _decoupe_suivie(Q, T, f):
    """decoupe() en gardant l'indice du triangle d'origine (par sous-lots : intacts puis coupés)."""
    v = f(Q)
    s = np.sign(v)[T]
    actif = (s.max(1) > 0) & (s.min(1) < 0)
    if not actif.any():
        return Q, T, f(Q[T].mean(1)) > 0, np.arange(len(T))
    Q2, T2, d2 = decoupe(Q, T, f)
    # Le triangle d'origine contient le centre du nouveau : on le retrouve par la grille des centres.
    c = Q2[T2].mean(1)
    orig = np.empty(len(T2), int)
    cle = {tuple(sorted(t)): i for i, t in enumerate(T.tolist())}
    reste = []
    for i, t in enumerate(T2.tolist()):
        k = cle.get(tuple(sorted(t)))
        if k is None:
            reste.append(i)
        else:
            orig[i] = k
    reste = np.array(reste, int)
    if len(reste):
        cand = np.where(actif)[0]
        A, B, C = Q[T[cand, 0]], Q[T[cand, 1]], Q[T[cand, 2]]
        det = (B[:, 0] - A[:, 0]) * (C[:, 1] - A[:, 1]) - (C[:, 0] - A[:, 0]) * (B[:, 1] - A[:, 1])
        for i in reste:
            p = c[i]
            l1 = ((B[:, 0] - p[0]) * (C[:, 1] - p[1]) - (C[:, 0] - p[0]) * (B[:, 1] - p[1])) / det
            l2 = ((C[:, 0] - p[0]) * (A[:, 1] - p[1]) - (A[:, 0] - p[0]) * (C[:, 1] - p[1])) / det
            orig[i] = cand[np.argmax(np.minimum(np.minimum(l1, l2), 1 - l1 - l2))]
    return Q2, T2, d2, orig


class Voilure:
    """Surface portante le long d'une épine (x, z, dévers) avec bord d'attaque, corde et profil variables.

    Q = (s, tau) : s = abscisse le long de l'épine, tau dans [-1, 1] (> 0 : extrados ; x/c = tau^2).
    """

    def __init__(self, s_max, x, z, devers, ba, corde, profils, epaisseur=None, vrillage=None, cote=1):
        self.s_max, self.x, self.z, self.devers, self.ba, self.corde = s_max, x, z, devers, ba, corde
        self.profils, self.ep, self.vr, self.cote = profils, epaisseur, vrillage, cote

    def miroir(self):
        v = Voilure(self.s_max, self.x, self.z, self.devers, self.ba, self.corde, self.profils, self.ep, self.vr,
                    -self.cote)
        return v

    def _profil(self, s, tau):
        ss = [p[0] for p in self.profils]
        z = np.zeros(len(s))
        for k, (_, f) in enumerate(self.profils):
            poids = np.interp(s, ss, np.eye(len(ss))[k])
            m = poids > 0
            if m.any():
                z[m] += poids[m] * f(tau[m])
        return z * (1 if self.ep is None else self.ep(s))

    def S(self, Q):
        s, tau = Q[:, 0], np.clip(Q[:, 1], -1, 1)
        c, y0 = self.corde(s), self.ba(s)
        a = self.devers(s)
        xc, zc = tau ** 2, self._profil(s, tau)
        if self.vr is not None:
            r = self.vr(s)
            xc, zc = 0.25 + (xc - 0.25) * np.cos(r) + zc * np.sin(r), zc * np.cos(r) - (xc - 0.25) * np.sin(r)
        dy, dn = -xc * c, zc * c
        X, Z = self.x(s), self.z(s)

        def monte(dy, dn):
            return np.stack([X - dn * np.sin(a), y0 + dy, Z + dn * np.cos(a)], -1)

        P = monte(dy, dn)
        if self.cote < 0:
            P = P * (-1, 1, 1)
        return P

    def N(self, Q):
        Q = Q.copy()
        # Au bord de fuite, la dérivée se prend juste avant.
        Q[:, 1] = np.clip(Q[:, 1], -0.995, 0.995)
        Q[:, 0] = np.minimum(Q[:, 0], self.s_max - 2e-3)
        n = normales_surface(self.S, Q, 1.5e-3)
        # ds x dtau pointe vers l'intérieur à droite, vers l'extérieur sur la voilure miroir.
        return n * (-1.0 if self.cote > 0 else 1.0)




def batir_voilure(mod, V: Voilure, noeud, rangees, ruptures_haut, ruptures_bas, garde=None, n_col=(9, 5), mat=None,
                  coutures=(), tag="aile", densite=1.0, **style):
    """Verse une voilure en pièces.

    rangees : liste croissante de s. ruptures_haut / ruptures_bas : fonctions s -> x/c où passe une colonne exacte.
    garde(s_milieu, zone_haut, zone_bas) -> bool ; zones numérotées depuis le bord d'attaque.
    mat(s_milieu) -> matériau. coutures : valeurs de s où l'on coupe l'îlot de dépliage.
    """
    s = np.asarray(rangees, float)

    def cote_tau(rupt):
        B = [np.zeros(len(s))] + [np.sqrt(np.clip(r(s), 0, 1)) for r in rupt] + [np.ones(len(s))]
        cols, zones = [], []
        for k in range(len(B) - 1):
            larg = float(np.mean(B[k + 1] - B[k]))
            n = max(1, int(round(larg * (n_col[0] + n_col[1]) + (n_col[1] if k == 0 else 0))))
            for i in range(n):
                cols.append(B[k] + (B[k + 1] - B[k]) * i / n)
                zones.append(k)
        cols.append(B[-1])
        return np.stack(cols, 1), zones

    th, zh = cote_tau(ruptures_haut)
    tb, zb = cote_tau(ruptures_bas)
    tau = np.concatenate([-tb[:, ::-1], th[:, 1:]], 1)
    zones = [("b", z) for z in zb[::-1]] + [("h", z) for z in zh]
    nu, nv = tau.shape
    Q = np.stack([np.repeat(s[:, None], nv, 1), tau], -1).reshape(-1, 2)
    P, N = V.S(Q), V.N(Q)
    G = P.reshape(nu, nv, 3)
    arc = np.concatenate([np.zeros((nu, 1)), np.cumsum(np.linalg.norm(np.diff(G, axis=1), axis=2), 1)], 1)
    j0 = tb.shape[1] - 1
    arc -= arc[:, j0:j0 + 1]
    UV = np.stack([Q[:, 0] * V.cote, arc.reshape(-1)], -1)
    aux = np.stack([Q[:, 0], Q[:, 1], np.full(len(Q), V.cote), np.zeros(len(Q))], -1)
    bornes = [-1e9, *coutures, 1e9]
    sm = 0.5 * (s[1:] + s[:-1])
    for a, b in zip(bornes[:-1], bornes[1:]):
        g = np.zeros((nu - 1, nv - 1), bool)
        for i in np.where((sm > a) & (sm < b))[0]:
            for j, (face, z) in enumerate(zones):
                g[i, j] = garde is None or garde(sm[i], face, z)
        if not g.any():
            continue
        T = grille(nu, nv, g)
        # Matériau par rangée.
        i, j = np.where(g)
        m = [mat(sm[k]) if mat else "Mat_Body" for k in i] * 2
        T2, P2, N2, U2, A2 = compacte(T, P, N, UV, aux)
        # Orientation d'après les normales sans perdre la correspondance des matériaux.
        f = np.cross(P2[T2[:, 1]] - P2[T2[:, 0]], P2[T2[:, 2]] - P2[T2[:, 0]])
        ok = np.linalg.norm(f, axis=1) > 1e-11
        T2, f, m = T2[ok], f[ok], np.array(m, object)[ok]
        inv = np.einsum("ij,ij->i", f, N2[T2].sum(1)) < 0
        T2[inv] = T2[inv][:, [0, 2, 1]]
        mod.ajoute(noeud, P2, T2, N2, U2, m, tag, A2, densite, oriente_auto=False, **style)


def conge(mod, V: Voilure, F, noeud, rayon, bornes, dessus=False, xmax=1.0, n=84, fuite=0.35, **style):
    """Congé de raccord : nappe de Bézier entre la voilure et le fuselage, le long de leur intersection.

    bornes : intervalle de s où chercher l'intersection. dessus : la voilure sort par le dessus (dérive) et non par le côté.
    xmax < 1 : le congé s'arrête à cette fraction de corde (charnière)."""
    c = V.cote

    def dist(P):
        return P[:, 2] - F.z_dessus(P[:, 1], P[:, 0]) if dessus else c * P[:, 0] - F.demi_largeur(P[:, 1], P[:, 2])

    def colle(P):
        P = P.copy()
        if dessus:
            P[:, 2] = F.z_dessus(P[:, 1], P[:, 0])
        else:
            P[:, 0] = c * F.demi_largeur(P[:, 1], P[:, 2])
        return P

    tm = np.sqrt(xmax)
    k = np.linspace(-1, 1, n)
    tau = tm * np.sign(k) * (0.35 * np.abs(k) + 0.65 * np.abs(k) ** 1.6)
    lo, hi = np.full(n, float(bornes[0])), np.full(n, float(bornes[1]))
    for _ in range(40):
        m = 0.5 * (lo + hi)
        d = dist(V.S(np.stack([m, tau], -1))) < 0
        lo, hi = np.where(d, m, lo), np.where(d, hi, m)
    s0 = 0.5 * (lo + hi)
    x = tau ** 2 / xmax
    r = rayon * (1 - (1 - fuite) * np.clip((x - 0.45) / 0.55, 0, 1) ** 1.5)
    Q0 = np.stack([s0, tau], -1)
    I, N = V.S(Q0), V.N(Q0)
    if dessus:  # le congé ne déborde jamais du flanc du fuselage
        r = np.minimum(r, 0.62 * np.maximum(F.lignes(I[:, 1])[2] - np.abs(I[:, 0]), 0.006))
        r = np.convolve(np.pad(r, 6, mode="edge"), np.ones(13) / 13, "valid")
    W = V.S(np.stack([s0 + r, tau], -1))
    Q1 = np.stack([s0 + r, tau], -1)
    NW = V.N(Q1)
    D = N.copy()
    D[:, 2 if dessus else 0] = 0
    D /= np.maximum(np.linalg.norm(D, axis=1, keepdims=True), 1e-9)
    if xmax >= 1:  # bord de fuite : l'éventail passe de l'extrados à l'intrados par l'arrière
        a = np.linspace(0, 1, 7)[1:-1]
        ar = np.array([0, -1.0, 0])

        def eventail(d0, d1):
            t = np.concatenate([d0 * (1 - 2 * u) + ar * 2 * u if u < .5 else ar * (2 - 2 * u) + d1 * (2 * u - 1) for u in a]).reshape(-1, 3)
            return t / np.linalg.norm(t, axis=1, keepdims=True)

        m = len(a)
        rep = lambda A: np.concatenate([A, np.repeat(A[-1:], m, 0), A[:1]])
        D = np.concatenate([D, eventail(D[-1], D[0]), D[:1]])
        I, W, r = rep(I), rep(W), np.concatenate([r, np.full(m, r[-1]), r[:1]])
        NW = np.concatenate([NW, eventail(NW[-1], NW[0]), NW[:1]])
    B = colle(I + D * r[:, None])
    e = 1e-3
    ey = (colle(B + (0, e, 0)) - colle(B - (0, e, 0)))
    o = np.array([e, 0, 0]) if dessus else np.array([0, 0, e])
    NF = np.cross(ey, colle(B + o) - colle(B - o))
    ext = np.zeros_like(B)
    ext[:, 2 if dessus else 0] = 1 if dessus else c
    NF *= np.sign((NF * ext).sum(1))[:, None]
    NF /= np.linalg.norm(NF, axis=1, keepdims=True)
    # Poignées de Bézier dans les plans tangents : l'intersection sert de point de contrôle.
    t = np.linspace(0, 1, 9)[None, :, None]
    G = (1 - t) ** 2 * W[:, None] + 2 * t * (1 - t) * I[:, None] + t ** 2 * B[:, None]
    G[:, 0] -= NW * 0.0006
    G[:, -1] -= NF * 0.0006
    p = mod.nappe(noeud, G, "Mat_Body", tag="conge", densite=1.0, vers=None, boucle=False, **style)
    # Orientation et normales exactes aux deux bords.
    nv = G.shape[1]
    Nn = p.N.reshape(-1, nv, 3)
    if (Nn[:, nv // 2] * (NW + NF)).sum() < 0:
        p.T, Nn = p.T[:, [0, 2, 1]], -Nn
    q = np.linspace(0, 1, nv)[None, :, None]
    bord = np.where(q < .5, NW[:, None], NF[:, None])
    w = np.abs(2 * q - 1) ** 3
    Nn = Nn * (1 - w) + bord * w
    p.N = (Nn / np.linalg.norm(Nn, axis=2, keepdims=True)).reshape(-1, 3)
    return p


def ligne(V: Voilure, s, xc, face):
    """Points (n, 3) à la fraction de corde xc(s) sur l'extrados ('h') ou l'intrados ('b')."""
    s = np.asarray(s, float)
    t = np.sqrt(np.clip(xc(s) if callable(xc) else np.full(len(s), xc), 0, 1))
    return V.S(np.stack([s, t if face == "h" else -t], -1))


def charniere_droite(V: Voilure, ch, s0, s1):
    """Fraction de corde dont le lieu est une droite en plan entre s0 et s1 : une gouverne tourne autour d'un axe droit."""
    y = lambda s: V.ba(np.array([s]))[0] - float(ch(np.array([s]))[0]) * V.corde(np.array([s]))[0]
    a, b = y(s0), y(s1)
    return lambda s: (V.ba(s) - (a + (b - a) * (np.asarray(s, float) - s0) / (s1 - s0))) / V.corde(s)


class Gouverne:
    """Gouverne entre s0 et s1 : axe droit, nez en arc de cercle centré sur l'axe, gorge concentrique dans la partie fixe.

    face : position de l'axe, « milieu » de l'épaisseur, ou au ras de la peau « h » (extrados) ou « b » (intrados).
    dh, db : débattements extrêmes du bord de fuite vers la face h et vers la face b (degrés). Les lèvres fixes reculent de
    r tan(d/2) : c'est exactement ce qu'il faut pour que la peau mobile ne les traverse jamais, et le nez y reste affleurant."""

    def __init__(self, V: Voilure, s0, s1, ch, dh, db, face="milieu", jeu=.0012, bout=.004):
        self.V, self.s0, self.s1, self.face, self.jeu, self.bout = V, s0, s1, face, jeu, bout
        self.ch = charniere_droite(V, ch, s0, s1)
        self.dh, self.db = np.radians(dh), np.radians(db)
        P = []
        for s in (s0, s1):
            A, B = (ligne(V, np.array([s]), self.ch, f)[0] for f in "hb")
            P.append({"milieu": .5 * (A + B), "h": A, "b": B}[face])
        self.P0, self.P1 = P
        self.axe = (P[1] - P[0]) / np.linalg.norm(P[1] - P[0])

    def epaisseur(self, s):
        return np.linalg.norm(ligne(self.V, s, self.ch, "h") - ligne(self.V, s, self.ch, "b"), axis=1)

    def coupe(self, s, f):
        """Fraction de corde où s'arrête la peau fixe sur la face f."""
        s = np.asarray(s, float)
        t = self.epaisseur(s)
        d = self.dh if f == "h" else self.db
        if self.face == f:
            g = 0 * t
        else:
            g = t * (.5 if self.face == "milieu" else 1) * np.tan(d / 2) + self.jeu
        return self.ch(s) - g / self.V.corde(s)

    def _reperes(self, s):
        A, B = ligne(self.V, s, self.ch, "h"), ligne(self.V, s, self.ch, "b")
        t = np.linalg.norm(A - B, axis=1, keepdims=True)
        u = (A - B) / t
        v = np.array([[0, 1.0, 0]]) - self.axe * self.axe[1]
        v = v - u * (v * u).sum(1, keepdims=True)
        return A, B, t, u, v / np.linalg.norm(v, axis=1, keepdims=True)

    def nez(self, s, n=9):
        """Courbes (len(s), k, 3) de la face h à la face b : nez de la gouverne."""
        A, B, t, u, v = self._reperes(s)
        if self.face == "milieu":
            C, r = .5 * (A + B), t / 2
            return np.stack([C + r * (np.cos(p) * u + np.sin(p) * v) for p in np.linspace(0, np.pi, n)], 1)
        C, w, d = (A, -u, self.dh) if self.face == "h" else (B, u, self.db)
        fin = min(d + np.radians(14), np.radians(75))
        G = [C] + [C + t * (np.cos(p) * w + np.sin(p) * v) for p in np.linspace(fin, 0, n)]
        return np.stack(G if self.face == "h" else G[::-1], 1)

    def gorge(self, s, n=9, j=.004):
        """Courbes de la lèvre h à la lèvre b : creux de la partie fixe, concentrique au nez."""
        A, B, t, u, v = self._reperes(s)
        H, L = ligne(self.V, s, lambda q: self.coupe(q, "h"), "h"), ligne(self.V, s, lambda q: self.coupe(q, "b"), "b")
        c = self.V.corde(s)
        gh, gb = (self.ch(s) - self.coupe(s, "h")) * c, (self.ch(s) - self.coupe(s, "b")) * c
        a = lambda g, r: np.arcsin(np.clip(g / r, 0, .97))[:, None]
        k = np.linspace(0, 1, n)
        if self.face == "milieu":
            C, r = .5 * (A + B), t / 2 + j
            p0, p1 = a(gh, r[:, 0]) + .10, np.pi - a(gb, r[:, 0]) - .10
            return np.stack([H] + [C + r * (np.cos(p0 + (p1 - p0) * q) * u + np.sin(p0 + (p1 - p0) * q) * v) for q in k] + [L], 1)
        haut = self.face == "h"
        C, w, d, o, X = (A, -u, self.dh, self.db, L) if haut else (B, u, self.db, self.dh, H)
        r = t + j
        fin = min(d + o + np.radians(20), np.radians(88))
        p1 = a(gb if haut else gh, r[:, 0]) + .06
        pts = [H if haut else L, C + w * .0025 + v * .0045] + [
            C + r * (np.cos(fin + (p1 - fin) * q) * w + np.sin(fin + (p1 - fin) * q) * v) for q in k] + [X]
        return np.stack(pts if haut else pts[::-1], 1)


def batir_gouverne(mod, G: Gouverne, noeud, n_s=14, mat="Mat_Body", mat_fente="Mat_Body", tag="gouverne", rangees_sup=(),
                   fixe=None, densite=1.0, nervures=(True, True), V=None, **style):
    """Verse la gouverne (peau, nez, joues) dans `noeud` et sa gorge dans `fixe`. V : voilure miroir pour le côté gauche.

    nervures : joues de la partie fixe aux deux bouts ; « nez » quand rien ne prolonge la partie fixe derrière la charnière."""
    if V is not None:
        G = Gouverne(V, G.s0, G.s1, G.ch, np.degrees(G.dh), np.degrees(G.db), G.face, G.jeu, G.bout)
    V = G.V
    s = np.unique(np.concatenate([np.linspace(G.s0 + G.bout, G.s1 - G.bout, n_s), [r for r in rangees_sup if G.s0 < r < G.s1]]))
    batir_voilure(mod, V, noeud, s, [G.ch], [G.ch], lambda a, f, z: z == 1, n_col=(9, 5), tag=tag,
                  mat=(mat if callable(mat) else (lambda _: mat)), densite=densite, **style)
    av = np.array([0.0, 1.0, 0.0])
    mm = mat if isinstance(mat, str) else mat(0.5 * (G.s0 + G.s1))
    tt = np.linspace(0, 1, 7)

    def joue(noeud_j, m, se, sens, tag_j, courbe, bande=True):
        """Tranche fermée : bande entre les deux peaux derrière la charnière, éventail sur la courbe avant."""
        q = np.array([se - 1e-3, se + 1e-3])
        axe = np.array([V.cote * np.diff(V.x(q))[0], 0.0, np.diff(V.z(q))[0]]) * 500 * sens
        c0 = float(np.sqrt(G.ch(np.array([se]))[0]))
        t = c0 + (1 - c0) * tt
        H, L = (V.S(np.stack([np.full(7, se), z * t], -1)) for z in (1, -1))
        if bande:
            mod.nappe(noeud_j, np.stack([H, L], 1), m, densite=0.35, vers=axe, tag=tag_j)
        c = courbe(np.array([se]))[0]
        c = np.concatenate([H[:1], c, L[:1]])
        c = c[np.concatenate([[True], np.linalg.norm(np.diff(c, axis=0), axis=1) > 1e-6])]
        o = .5 * (H[0] + L[0])
        mod.nappe(noeud_j, np.stack([np.repeat(o[None], len(c), 0), c], 1), m, densite=0.35, vers=axe, tag=tag_j)

    mod.nappe(noeud, G.nez(s), mm, densite=0.6, vers=av, tag="nez_gouverne")
    joue(noeud, mm, s[0], -1, "nez_gouverne", G.nez)
    joue(noeud, mm, s[-1], 1, "nez_gouverne", G.nez)
    if fixe:
        s = np.linspace(G.s0, G.s1, max(6, n_s))
        mod.nappe(fixe, G.gorge(s), mat_fente, densite=0.35, vers=-av, tag="gorge")
        for se, sens, ok in ((G.s0, 1, nervures[0]), (G.s1, -1, nervures[1])):
            if ok:
                joue(fixe, mat_fente, se, sens, "gorge", G.gorge, bande=ok != "nez")
    return G


def pas(*blocs):
    """Rangées : (début, fin, n) par bloc, bornes communes fusionnées."""
    v = np.concatenate([np.linspace(a, b, n) for a, b, n in blocs])
    v = np.unique(np.round(v, 6))
    return v[np.concatenate([[True], np.diff(v) > 1e-5])]


__all__ = ["Fuselage", "Contour", "Peau", "Voilure", "batir_voilure", "Gouverne", "batir_gouverne", "conge", "ligne", "pas", "adouci", "lisse"]
