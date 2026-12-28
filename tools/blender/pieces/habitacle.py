"""Structure d'un poste : habillage intérieur du fuselage, consoles, siège, planche « champignon » percée, capot, cadre."""

from __future__ import annotations

import numpy as np

from base import Repere, pave, sens, vis


def nappe(S, noeud, mat, G, vers, pas=None, dehors=False):
    """Grille (nu, nv, 3) -> maillage lissé, face visible du côté `vers` (direction ou point intérieur ; dehors : du côté opposé) ; UV métriques."""
    G = np.asarray(G, float)
    nu, nv = G.shape[:2]
    N = np.cross(np.gradient(G, axis=0), np.gradient(G, axis=1))
    N /= np.maximum(np.linalg.norm(N, axis=2, keepdims=True), 1e-12)
    v = np.asarray(vers, float)
    if v.ndim == 2:  # un point intérieur par rangée
        v = v[:, None] - G
    if ((N * v).sum() < 0) != dehors:
        N = -N
    au = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(G, axis=0), axis=2).mean(1))])
    av = np.concatenate([np.zeros((nu, 1)), np.cumsum(np.linalg.norm(np.diff(G, axis=1), axis=2), 1)], 1)
    U = np.stack([av - av[:, -1:] / 2, np.repeat(au[:, None], nv, 1)], -1).reshape(-1, 2) / (pas or .2)
    i, j = np.meshgrid(np.arange(nu - 1), np.arange(nv - 1), indexing="ij")
    k = (i * nv + j).ravel()
    T = np.concatenate([np.stack([k, k + 1, k + nv + 1], -1), np.stack([k, k + nv + 1, k + nv], -1)])
    P, N = G.reshape(-1, 3), N.reshape(-1, 3)
    S.ajoute(noeud, mat, P, N, U, sens(P, N, T))


def dans_coque(F, G, jeu=.012):
    """Ramène une nappe à l'intérieur de la peau (hauteur puis largeur)."""
    P = np.array(G, float).reshape(-1, 3)
    h, b, *_ = F.lignes(P[:, 1])
    P[:, 2] = np.clip(P[:, 2], b + jeu, h - jeu)
    w = np.maximum(F.demi_largeur(P[:, 1], P[:, 2]) - jeu, 0)
    P[:, 0] = np.clip(P[:, 0], -w, w)
    return P.reshape(np.shape(G))


def bord_ouverture(contour, y):
    """Demi-angle de l'ouverture de verrière à chaque station (0 : fuselage fermé)."""
    th = np.linspace(0, np.pi, 361)
    out = np.zeros(len(y))
    for i, v in enumerate(y):
        d = contour(np.full(361, v), th)
        k = np.where(d > 0)[0]
        if len(k):
            j = k[-1]
            out[i] = th[j] + (th[1] - th[0]) * np.clip(d[j] / max(d[j] - d[min(j + 1, 360)], 1e-9), 0, 1)
    return out


def paroi(S, noeud, F, contour, y0, y1, n=70, ep=.020):
    """Habillage intérieur : suit la peau à `ep`, remonte jusqu'au bord de l'ouverture (rebord plat)."""
    yc = contour.P[:, 0]
    a, b = yc.min(), yc.max()
    c = lambda u, v, k: 0.5 * (u + v) - 0.5 * (v - u) * np.cos(np.linspace(0, np.pi, k))
    y = np.unique(np.concatenate([np.linspace(y0, a, 6), c(a, b, n), np.linspace(b, y1, 14)] + [np.linspace(p - e, p + e, 40) for p, e in getattr(contour, "arceaux", [])]))
    ths = bord_ouverture(contour, y)
    v = np.concatenate([[0, .004, .012, .03], np.linspace(.06, .5, 13)])
    v = np.concatenate([v, 1 - v[::-1][1:]])
    dec = np.interp(np.minimum(v, 1 - v), [0, .004, .012, .03], [.004, ep, ep + .010, ep])
    q = F.q(y)
    G = np.zeros((len(y), len(v), 3))
    for i in range(len(y)):
        th = ths[i] + (2 * np.pi - 2 * ths[i]) * v
        Q = np.stack([np.full(len(v), q[i]), np.where(th > np.pi, th - 2 * np.pi, th)], -1)
        d = np.where(ths[i] > 0, dec, ep)
        X = F.S(Q) - F.N(Q) * d[:, None]
        X[:, 1] = y[i]
        G[i] = X
    zc = F.lignes(y)[3]
    nappe(S, noeud, "Cab_Paroi", G, np.stack([0 * y, y, zc], -1), .22)
    return y, ths


def fond(S, noeud, F, y, vers, mat="Cab_Moquette", ep=.02):
    """Cloison plane fermant l'habillage à la station y."""
    th = np.linspace(-np.pi, np.pi, 41)
    B = F.S(np.stack([np.full(41, F.q(y)), th], -1))
    c = np.array([0, y, F.lignes(np.array(y))[3]])
    B[:, 1] = y
    B = c + (B - c) * (1 - ep / np.maximum(np.linalg.norm(B - c, axis=1, keepdims=True), ep * 1.5))
    nappe(S, noeud, mat, np.stack([np.repeat(c[None], 41, 0), c + (B - c) * .5, B]), np.array([0, vers, 0.0]), .16)


def console(S, noeud, F, y0, y1, z0, z1, x_int, haut=.17):
    """Accoudoirs des deux côtés : dessus plat le long de la paroi, chute arrondie vers le siège."""
    y = np.linspace(y0, y1, 22)
    z = np.linspace(z0, z1, 22)
    for s in (-1, 1):
        x = F.demi_largeur(y, z) - .018
        xi = np.minimum(x_int, x - .025)
        a = np.linspace(0, np.pi / 2, 6)
        G = [np.stack([s * x, y, z], -1), np.stack([s * (xi + .5 * (x - xi)), y, z], -1)]
        G += [np.stack([s * (xi + .022 * (1 - np.sin(k))), y, z - .022 * (1 - np.cos(k))], -1) for k in a]
        G += [np.stack([s * xi, y, z - haut * k], -1) for k in (.5, 1)]
        G = dans_coque(F, np.stack(G, 1))
        m = np.stack([0 * y, y, z + .15], -1)
        nappe(S, noeud, "Cab_Paroi", G, m, .22)
        B = G[-1]  # joue avant
        C = np.stack([B, B * (0, 1, 0) + (0, 0, 0) + np.stack([np.full(len(B), s * x[-1]), 0 * B[:, 1], np.full(len(B), z[-1] - haut)], -1)])
        C = dans_coque(F, C)
        nappe(S, noeud, "Cab_Paroi", C, np.array([0, 1.0, 0]), .22)


PROFIL = [(-0.40, 0.62), (-0.345, 0.50), (-0.255, 0.33), (-0.155, 0.16), (-0.05, 0.035), (0.08, -0.010), (0.26, 0.010), (0.43, 0.055), (0.50, 0.060)]


def incline(p, angle):
    """Couche le dossier de `angle` degrés de plus autour de la hanche ; p : (…, y, z) relatif à la hanche."""
    p = np.asarray(p, float)
    o = np.array([-.05, .035])  # pli entre l'assise et le dossier
    a = np.radians(angle) * np.clip((o[0] - p[..., 0]) / .03, 0, 1)
    d = p - o
    return np.stack([d[..., 0] * np.cos(a) - d[..., 1] * np.sin(a), d[..., 0] * np.sin(a) + d[..., 1] * np.cos(a)], -1) + o


def dossier_sous_verriere(F, h, jeu=.030):
    """Plus petite inclinaison supplémentaire qui garde l'appuie-tête sous la verrière."""
    for a in range(0, 40):
        y, z = incline(np.array(PROFIL[0]), a) + (h[1], h[2])
        if z + .145 < float(F.z_dessus(np.array(y), np.array(.10))) - jeu:
            return a
    return 40


def siege(S, noeud, h, larg=.235, profil=PROFIL, tete=True, F=None, dos=False, bordure=None):
    """Baquet de fibre et coussins bleus matelassés ; h : point de hanche, dossier incliné (pilote semi-allongé)."""
    from noyau import lisse

    h = np.asarray(h, float)
    c = np.array(profil, float)
    l = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(c, axis=0), axis=1))])
    t = np.linspace(0, l[-1], 60)
    C = np.stack([lisse(l, c[:, k], 9, 1e-6)(t) for k in (0, 1)], -1)
    d = np.gradient(C, axis=0)
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    n = np.stack([-d[:, 1], d[:, 0]], -1)
    if n[30] @ np.array([.5, 1.0]) < 0:
        n = -n

    def nap(v, e, q=t):  # v : abscisse relative, e(q, v) : élévation, q : abscisses curvilignes
        w = larg * (1 - .10 * np.exp(-((q - .02) / .09) ** 2))
        E = e(q[:, None], v[None])
        cy, cz, ny, nz = (np.interp(q, t, a) for a in (C[:, 0], C[:, 1], n[:, 0], n[:, 1]))
        G = np.stack([v * w[:, None], cy[:, None] + ny[:, None] * E + h[1], cz[:, None] + nz[:, None] * E + h[2]], -1)
        if F is not None:  # reste dans la coque : largeur puis hauteur limitées par la peau
            y, E = G[..., 1].ravel(), np.broadcast_to(E, G.shape[:2])
            w = F.lignes(y)[2].reshape(E.shape) - .040
            G[..., 0] = np.clip(G[..., 0], -w, w)
            G[..., 2] = np.maximum(G[..., 2], F.z_dessus(y, G[..., 0].ravel(), dessous=True).reshape(E.shape) + .016 + E * .5)
        return G

    v = np.linspace(-1, 1, 25)
    nappe(S, noeud, "Cab_Paroi", nap(v, lambda t, v: np.abs(v) ** 6 * .060 - .010 * (1 - v ** 2)), np.array([0, .6, 1]), .22)
    if dos:  # envers du dossier, vu de la place arrière
        q = t[t < l[4]]
        nappe(S, noeud, "Cab_Paroi", nap(v, lambda t, v: np.abs(v) ** 6 * .060 - .010 * (1 - v ** 2) - .012, q), np.array([0, -1.0, -.4]), .22)
    k = l[-1]
    k0 = l[3] + .45 * (l[4] - l[3])  # jonction des deux coussins

    def coussin(a, b):
        def e(t, v):
            u = np.clip((t - a) / (b - a), 0, 1)
            bord = np.clip(1 - np.abs(2 * u - 1) ** 16, 0, 1) * np.clip(1 - np.abs(v) ** 14, 0, 1)
            boudin = .0045 * np.abs(np.sin(np.pi * (t - a) / .067)) ** .5
            return -.004 + (.026 + boudin) * bord ** .35
        return e

    for a, b in ((.03, k0 - .004), (k0 + .004, k - .02)):
        q = (a + b) / 2 - (b - a) / 2 * np.cos(np.linspace(.12, np.pi - .12, 44)) / np.cos(.12)
        if bordure:  # flancs d'un autre cuir, comme sur la sellerie de l'ASH 31 Mi
            for v0, v1, mt in ((-.86, -.50, bordure), (-.50, .50, "Cab_Toile"), (.50, .86, bordure)):
                nappe(S, noeud, mt, nap(np.linspace(v0, v1, 11), coussin(a, b), q), np.array([0, .6, 1]), .20)
            continue
        nappe(S, noeud, "Cab_Toile", nap(np.linspace(-.86, .86, 21), coussin(a, b), q), np.array([0, .6, 1]), .20)
    if tete:
        X, Z = np.meshgrid(np.linspace(-1, 1, 17), np.linspace(-1, 1, 13), indexing="ij")
        b = np.clip(1 - np.abs(X) ** 6, 0, 1) * np.clip(1 - np.abs(Z) ** 6, 0, 1)
        o = h + (0, c[0, 0] + .015, c[0, 1] + .075)
        G = np.stack([.098 * X, .045 * b ** .4 - .10 * Z * .35, .070 * Z], -1) + o
        nappe(S, noeud, "Cab_Toile" if bordure else "Cab_Cuir", G, np.array([0, 1.0, 0]), .20 if bordure else .06)
        G = np.stack([.098 * X, -.02 - .10 * Z * .35, .070 * Z], -1) + o
        nappe(S, noeud, "Cab_Paroi", G, np.array([0, -1.0, 0]), .16)
        pave(S, noeud, "Cab_Metal", Repere(o + (0, -.02, -.09), 0), (0, 0, 0), (.05, .012, .10), chanfrein=.002)


def contour_champignon(l, h, pied_l=.105, pied_h=.12):
    """Contour (x, z) de planche : arche haute, flancs rentrants, pied central ; origine au milieu de l'arche."""
    a = np.linspace(0, np.pi, 25)
    x = np.sign(np.cos(a)) * np.abs(np.cos(a)) ** .62 * l / 2
    z = np.sin(a) ** .80 * h * .60
    C = [(u, v) for u, v in zip(x, z)]
    C += [(-l * .485, -h * .22), (-l * .40, -h * .36), (-pied_l * .85, -h * .42), (-pied_l / 2, -h * .52), (-pied_l / 2, -h * .52 - pied_h)]
    C += [(-u, v) for u, v in C[:24:-1]]
    P = np.array(C)
    for _ in range(2):
        Q = np.roll(P, -1, 0)
        P = np.stack([.8 * P + .2 * Q, .2 * P + .8 * Q], 1).reshape(-1, 2)
    return P


def planche(S, noeud, rep, C, trous, prof=.11):
    """Planche gainée percée : trous = [(x, z, rayon)] ; lèvre arrondie, flancs vers l'avant et dos."""
    from mathutils import Vector
    from mathutils.geometry import tessellate_polygon

    boucles = [C]
    for x, z, r in trous:
        a = np.linspace(0, 2 * np.pi, 49)[:-1]
        boucles.append(np.stack([x + r * np.cos(a), z + r * np.sin(a)], -1))
    V = np.concatenate(boucles)
    T = np.array(tessellate_polygon([[Vector((p[0], p[1], 0)) for p in b] for b in boucles]))
    P = np.stack([V[:, 0], 0 * V[:, 0], V[:, 1]], -1)
    N = np.tile([0, -1.0, 0], (len(P), 1))
    S.ajoute(noeud, "Cab_Cuir", rep.p(P), rep.n(N), V / .06, sens(P, N, T))
    # Lèvre : tore autour du contour, puis flanc.
    B = np.concatenate([C, C[:1]])
    d = np.gradient(B, axis=0)
    d[0] = d[-1] = B[1] - B[-2]
    n = np.stack([d[:, 1], -d[:, 0]], -1) / np.linalg.norm(d, axis=1, keepdims=True)
    if (n * (B - B.mean(0))).sum() < 0:
        n = -n
    a = np.linspace(-np.pi / 2, np.pi / 2, 8)
    G = [np.stack([B[:, 0] + n[:, 0] * .007 * np.cos(k), np.full(len(B), .006 + .007 * np.sin(k)) - .002, B[:, 1] + n[:, 1] * .007 * np.cos(k)], -1) for k in a]
    G += [np.stack([B[:, 0], np.full(len(B), prof), B[:, 1]], -1)]
    G = rep.p(np.stack(G, 1).reshape(-1, 3)).reshape(len(B), len(a) + 1, 3)
    c = rep.p(np.array([[0, prof / 2, 0]]))
    vers = 2 * G.mean((0, 1)) * 0 + (G - G.mean(0, keepdims=True)).mean(1)
    nappe(S, noeud, "Cab_Cuir", G, G.mean(1) + vers, .06)
    P2 = P[:len(C)] + (0, prof, 0)
    T2 = np.array(tessellate_polygon([[Vector((p[0], p[1], 0)) for p in C]]))
    S.ajoute(noeud, "Cab_Noir", rep.p(P2), rep.n(-N[:len(C)]), None, sens(P2, -N[:len(C)], T2))
    for x, z, r in trous:  # parois des trous
        a = np.linspace(0, 2 * np.pi, 41)
        Q = np.stack([x + r * np.cos(a), 0 * a, z + r * np.sin(a)], -1)
        G = np.stack([rep.p(Q), rep.p(Q + (0, .012, 0))], 1)
        nappe(S, noeud, "Cab_Noir", G, np.tile(rep.p(np.array([[x, .006, z]])), (41, 1)), .16)


def capot(S, noeud, rep, l, h, F, y1, z_seuil, avance=.018):
    """Casquette souple au-dessus de la planche, qui plonge vers la pointe avant de la verrière."""
    a = np.linspace(0, np.pi, 33)
    ex = np.sign(np.cos(a)) * np.abs(np.cos(a)) ** .62
    ez = np.sin(a) ** .80
    o = rep.p(np.array([[0, -avance, 0]]))[0]
    G = []
    for t in np.linspace(0, 1, 14):
        y = o[1] + (y1 - o[1]) * t
        zs = z_seuil(y)
        z0 = o[2] * (1 - t) + zs * t
        z0 = max(z0, zs - .02) if t > .3 else z0
        w = min(l / 2 + .010, float(F.demi_largeur(np.array(y), np.array(z0))) - .016)
        G.append(np.stack([w * ex, np.full(33, y), z0 + (h * .60 + .010) * (1 - t ** 1.8) * ez], -1))
    G = dans_coque(F, np.array(G))
    m = np.stack([0 * G[:, 0, 0], G[:, 0, 1], G[:, 0, 2] - .05], -1)
    nappe(S, noeud, "Cab_Cuir", G, m, .06, dehors=True)
    nappe(S, noeud, "Cab_Noir", G - (0, 0, .003), m - (0, 0, .3), .16)


def cadre_verriere(S, noeud, F, contour, larg=.022, ep=.016):
    """Cadre intérieur de la verrière, le long de l'ouverture."""
    B = np.concatenate([contour.P, contour.P[:1]])
    d = np.gradient(B, axis=0)
    n = np.stack([d[:, 1], -d[:, 0]], -1) / np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
    if (n * (B - B.mean(0))).sum() > 0:
        n = -n
    G = []
    for e, p in ((.002, .003), (.002, ep), (larg, ep), (larg, .003)):
        X = B + n * e
        Q = np.stack([F.q(X[:, 0]), X[:, 1] / contour.R], -1)
        G.append(F.S(Q) - F.N(Q) * p)
    G = np.stack(G, 1)
    for i in range(3):
        g = G[:, i:i + 2]
        r = G.mean(1) if i < 1 else None
        vers = [G[:, 2] * 2 - G[:, 1], None, None][i]
        c = np.stack([0 * B[:, 0], G[:, 0, 1], F.lignes(G[:, 0, 1])[3]], -1)
        nappe(S, noeud, "Cab_Gris", g, c if i == 1 else (2 * g.mean(1) - G[:, 2] if i == 0 else 2 * g.mean(1) - G[:, 0]), .2)


def poignee_verriere(S, parent, nom, p, cote, mat, long=.085, avant=False, commande="verrou"):
    """Levier de verrière : pivot vertical sur le cadre, bras plat ; il s'écarte du cadre vers l'intérieur quand on déverrouille.

    avant : fermé, le levier pointe vers le nez (sinon vers l'arrière). commande None : levier de secours, sans commande."""
    k = dict(commande=commande) if commande else {}
    v = 1 if avant else -1
    S.noeud(nom, pivot=p, parent=parent, axe=(0, 0, cote * v), course=75.0, mouvement="rotation", **k)
    R = Repere(p, 0)
    x = -cote * .012
    from base import tour as tr

    tr(S, nom, "Cab_Metal", R, (x, 0, 0), [(0, -.013), (.0085, -.013), (.0095, -.011), (.0095, .011), (0, .011)], n=20, axe="z")
    pave(S, nom, mat, R, (x, v * long * .52, 0), (.007, long, .019), chanfrein=.0022)
    pave(S, nom, mat, R, (x - cote * .004, v * long * .93, 0), (.012, .022, .021), chanfrein=.004)
    pave(S, parent, "Cab_Gris", R, (-cote * .001, 0, 0), (.004, .040, .026), chanfrein=.001)


def tringlerie(S, parent, nom, F, contour, cotes, y_pivot, avant=False, commande="verrou", course=.014):
    """Tringle de verrouillage le long du cadre, avec ses doigts : elle coulisse d'un seul bloc quand le levier tourne."""
    from commandes import tuyau

    S.noeud(nom, pivot=(0, y_pivot, float(F.lignes(np.array(y_pivot))[3])), parent=parent, axe=(0, 1, 0), course=course, mouvement="translation",
            commande=commande)
    B = contour.P
    yc = .5 * (B[:, 0].min() + B[:, 0].max())
    for s in cotes:
        a = B[(B[:, 1] * s > 0)]
        a = a[np.argsort(a[:, 0])]
        bas = np.abs(a[:, 1])
        k = np.linspace(B[:, 0].min() + .22, B[:, 0].max() - .30, 18)
        th = np.array([bas[np.abs(a[:, 0] - v) < .06].max() if (np.abs(a[:, 0] - v) < .06).any() else np.nan for v in k])
        k, th = k[~np.isnan(th)], th[~np.isnan(th)]
        if len(k) < 4:
            continue
        Q = np.stack([F.q(k), s * (th - .012) / contour.R], -1)
        P = F.S(Q) - F.N(Q) * .021
        tuyau(S, nom, "Cab_Metal", P, .0032, n=8, seg=30)
        for i in (1, len(k) // 2, len(k) - 2):
            q = P[i] + F.N(Q[i:i + 1])[0] * .002 - (0, 0, .010)
            tuyau(S, nom, "Cab_Metal", [q + (0, -.016, 0), q + (0, .014, 0)], [.0042, .0036], n=10, seg=3)
            tuyau(S, nom, "Cab_Metal", [q, P[i]], .003, n=8, seg=2)


def ferrures_verriere(S, parent, F, contour, piv, axe, blanc=False):
    """Charnières de la verrière : bras du cadre à l'axe (partie mobile) et chapes sur la structure (partie fixe)."""
    from commandes import tuyau

    piv, axe = np.asarray(piv, float), np.asarray(axe, float)
    P = contour.P
    Q = np.stack([F.q(P[:, 0]), P[:, 1] / contour.R], -1)
    X = F.S(Q) - F.N(Q) * .016
    m = "Cab_Blanc" if blanc else "Cab_Noir"
    if abs(axe[0]) > .5:  # charnière transversale, à l'avant ou à l'arrière
        av = piv[1] > P[:, 0].mean()
        for s in (-1, 1):
            k = np.where((P[:, 0] > P[:, 0].max() - .22) if av else (P[:, 0] < P[:, 0].min() + .22))[0]
            c = X[k[np.abs(X[k, 0] - s * (.075 if av else .110)).argmin()]]
            a = np.array([s * (.060 if av else .095), piv[1], piv[2]])
            v = c - a
            l = np.linalg.norm(v)
            co = a + v * .45 + np.array([0, 0, -1.0]) * min(.35 * l, .03)
            tuyau(S, parent, m, [a, co, c] if l > .03 else [a, c], .0095 if blanc else .0070, n=12, seg=12)
            tuyau(S, parent, "Cab_Metal", [a - (.012, 0, 0), a + (.012, 0, 0)], .0085, n=14, seg=2)
            z = float(F.z_dessus(a[1:2], a[:1])[0]) - .010
            for d in (-.0155, .0155):  # chape accrochée sous la peau
                tuyau(S, "cockpit", "Cab_Metal", [a + (d - .003, 0, 0), a + (d + .003, 0, 0)], .0105, n=14, seg=2)
                b = np.array([a[0] + d, a[1] + (.020 if av else -.020), max(z, a[2] + .012)])
                tuyau(S, "cockpit", "Cab_Metal", [a + (d, 0, 0), b], .004, n=8, seg=2)
    else:  # charnière latérale
        s = np.sign(piv[0])
        for y in (piv[1] - .24, piv[1] + .30):
            a = np.array([piv[0], y, piv[2]])
            k = np.where(P[:, 1] * s > 0)[0]
            c = X[k[np.hypot(X[k, 1] - y, (X[k, 2] - a[2]) * .5).argmin()]]
            tuyau(S, parent, m, [a, .5 * (a + c) - (s * .006, 0, 0), c], .0055, n=10, seg=8)
            tuyau(S, parent, "Cab_Metal", [a - (0, .014, 0), a + (0, .014, 0)], .0075, n=14, seg=2)
            for d in (-.021, .021):
                tuyau(S, "cockpit", "Cab_Metal", [a + (0, d - .006, 0), a + (0, d + .006, 0)], .0085, n=14, seg=2)
                zb = a[2] - .045
                w = float(F.demi_largeur(np.array(y + d), np.array(zb))) - .010
                tuyau(S, "cockpit", "Cab_Metal", [a + (0, d, 0), (s * w, y + d, zb)], .0045, n=8, seg=2)


def console_moteur(S, noeud, p, larg=.125, prof=.120, haut=.115):
    """Boîtier de commande du moteur, entre les jambes devant le manche : interrupteur rouge, petites manettes, vis (ASH 31 Mi)."""
    p = np.asarray(p, float)
    R = Repere(p, np.radians(-12))
    pave(S, noeud, "Cab_Gris", R, (0, 0, 0), (larg, prof, haut), chanfrein=.010)
    f = -prof / 2
    for x in (-1, 1):
        for z in (-1, 1):
            vis(S, noeud, R, (x * larg * .40, f, z * haut * .38), .0032)
    pave(S, noeud, "Cab_Noir", R, (-.030, f - .0006, .002), (.034, .0016, .070))
    pave(S, noeud, "Cab_Rouge", R, (-.030, f - .012, .012), (.012, .022, .040), chanfrein=.003)
    pave(S, noeud, "Cab_Noir", R, (.022, f - .0006, .012), (.050, .0016, .060))
    from base import tour as tr
    for x, z, m in ((.012, .026, "Cab_Metal"), (.032, .026, "Cab_Metal"), (.012, .000, "Cab_Rouge"), (.032, .000, "Cab_Vert")):
        tr(S, noeud, "Cab_Metal", R, (x, f, z), [(.0055, 0), (.0055, -.003), (.003, -.0034), (0, -.0034)], n=10)
        tr(S, noeud, m, R, (x, f - .003, z), [(.0028, 0), (.0034, -.012), (.0024, -.014), (0, -.0145)], n=12)
    for x in (-.028, .028):
        tr(S, noeud, "Cab_Noir", R, (x, f, -.042), [(.007, 0), (.007, -.014), (.0095, -.018), (.0095, -.034), (.006, -.040), (0, -.041)], n=18)


def caisson(S, noeud, F, y0, y1, hw, z):
    """Coffre du logement de roue, derrière le siège : la roue rentrée ne se voit pas du poste."""
    y = np.linspace(y0, y1, 12)
    zb = F.lignes(y)[1] + .012
    for s in (-1, 1):
        nappe(S, noeud, "Cab_Paroi", np.stack([np.stack([np.full(12, s * hw), y, zb], -1), np.stack([np.full(12, s * hw), y, np.full(12, z)], -1)]), np.array([s, 0, 0.0]), .22)
    nappe(S, noeud, "Cab_Paroi", np.stack([np.stack([np.full(12, -hw), y, np.full(12, z)], -1), np.stack([np.full(12, hw), y, np.full(12, z)], -1)]), np.array([0, 0, 1.0]), .22)
    for i, v in ((0, -1.0), (-1, 1.0)):
        nappe(S, noeud, "Cab_Paroi", np.array([[(-hw, y[i], zb[i]), (hw, y[i], zb[i])], [(-hw, y[i], z), (hw, y[i], z)]]), np.array([0, v, 0]), .22)
