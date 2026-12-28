"""Pièces extérieures : roue et pneu, logement de roue, crochet, pitot, antenne de dérive, carénage de commande, fil de laine,
fenêtre coulissante. Elles se versent dans un `noyau.Modele` (atlas unique du GLB extérieur)."""

from __future__ import annotations

import numpy as np

from formes import ligne
from mecanique import contrefiche, simplifie, tourner


def tore(r, e):
    """Profil de pneu : rayon r, demi-largeur e/2."""
    w = e / 2
    a = np.linspace(-np.pi / 2, np.pi / 2, 11)
    haut = [(w * np.sin(k), r - w * 0.85 + w * 0.85 * max(np.cos(k), 0) ** 0.75) for k in a]
    return [(-w * 0.55, r * 0.52), (-w * 0.9, r * 0.60)] + haut + [(w * 0.9, r * 0.60), (w * 0.55, r * 0.52)]


ACIER = dict(couleur=(.30, .31, .32), rugosite=.45, metal=.6)


def roue(mod, nom, c, r, e, moyeu=(0.62, 0.63, 0.64), n=60, parent=None, disque=False):
    """Roue qui tourne (commande « roue ») : pneu rainuré, voile ajouré et boulonné, valve ; disque de frein à gauche."""
    c = np.asarray(c, float)
    mod.mobile(nom, c, (-1, 0, 0), 360, "roue", parent=parent, rayon=round(float(r), 4))
    mod.tour(nom, c, tore(r, e), n=n, densite=0.7, tag="pneu", couleur=(0.022, 0.022, 0.024), rugosite=0.88, cx=c[0],
             rainures=(-e * .22, -e * .08, e * .08, e * .22))
    w = e / 2
    jante = [(-w * .56, r * .54), (-w * .52, r * .52), (-w * .50, r * .50), (-w * .30, r * .46), (-w * .30, r * .17), (-w * .66, r * .15),
             (-w * .70, r * .13), (-w * .70, 0.0005)]
    a = np.linspace(0, 2 * np.pi, n // 2 + 1)
    for s in (1, -1):
        G = np.array([np.stack([np.full(len(a), -s * x), y * np.cos(a), y * np.sin(a)], -1) for x, y in jante])
        aux = np.zeros(G.shape[:2] + (4,))
        aux[..., :2] = G[..., 1:] / r
        mod.nappe(nom, G + c, boucle=True, vers=(s, 0, 0), densite=1.3, tag="jante", couleur=moyeu, rugosite=0.35, metal=0.85, aux=aux)
    v = c + (w * .32, 0, r * .42)
    mod.tube(nom, [v, v + (w * .25, 0, -r * .03), v + (w * .45, 0, -r * .05)], [.0035, .0035, .0028], n=8, densite=.4, couleur=(.05, .05, .05), rugosite=.6)
    if disque:
        rd = r * .50
        mod.tour(nom, c, [(-w * .74, r * .14), (-w * .74, rd), (-w * .74 - .004, rd), (-w * .74 - .004, r * .14)], n=n // 2, densite=.8,
                 couleur=(.55, .54, .52), rugosite=.28, metal=.95)


def puits(mod, F, y0, y1, hw, h, noeud="fuselage", mat="Mat_Body", r=0.03):
    """Logement de roue : parois et plafond au-dessus d'une ouverture ventrale rectangulaire arrondie."""
    a = np.linspace(0, 2 * np.pi, 41)
    e = 7.0
    x = np.sign(np.cos(a)) * np.abs(np.cos(a)) ** (2 / e) * hw
    y = 0.5 * (y0 + y1) + np.sign(np.sin(a)) * np.abs(np.sin(a)) ** (2 / e) * 0.5 * (y1 - y0)
    z = F.z_dessus(y, x, dessous=True)
    b = np.stack([x, y, z], -1)
    t = b.copy()
    t[:, 2] = z.max() + h
    c = t.mean(0)
    mod.nappe(noeud, np.stack([b, t]), mat, vers=None, dehors=None, densite=0.3, tag="gorge") if False else None
    G = np.stack([b, t])
    n = np.cross(G[1, :-1] - G[0, :-1], G[0, 1:] - G[0, :-1])
    versc = c - b[:-1]
    s = np.sign((n * versc).sum())
    mod.nappe(noeud, G if s > 0 else G[:, ::-1], mat, densite=0.3, tag="gorge")
    mod.nappe(noeud, np.stack([np.repeat(c[None], 41, 0), t]), mat, vers=(0, 0, -1), densite=0.3, tag="gorge")

    def champ(F_, yq, th):
        """Distance signée approchée au rectangle, sur la peau."""
        X = F_.S(np.stack([F_.q(yq), th], -1))
        k = np.abs(np.abs(th)) > np.pi / 2
        ym = 0.5 * (y0 + y1)
        u = (np.abs(X[:, 0]) / hw) ** e + (np.abs(yq - ym) / (0.5 * (y1 - y0))) ** e
        return np.where(k, 1 - u ** (1 / e), -1.0)

    return champ


def goutte(mod, U, fixe, mobile, s, g, long, rx=0.016, rz=0.020):
    """Carénage du renvoi de commande sous la charnière : moitié avant sur l'aile, moitié arrière sur la gouverne, séparées du jeu
    nécessaire au braquage vers le bas."""
    p = ligne(U, np.array([s]), g.ch, "b")[0]
    prof = float(g.epaisseur(np.array([s]))[0]) + rz
    jeu = prof * np.tan(g.db / 2) + .002
    t = np.linspace(0, 1, 90)
    r = np.sqrt(t) * (1 - t) ** 0.8 * 2.2
    r = np.clip(r / r.max(), 0.001, 1)
    ys = long * (.48 - t)
    a = np.linspace(-0.15, np.pi + 0.15, 11)
    c0 = float(U.corde(np.array([s]))[0])
    for nd, y in ((fixe, np.linspace(ys[0], jeu, 9)), (mobile, np.linspace(0, ys[-1], 9))):
        y = y if nd == mobile else ys[0] + (jeu - ys[0]) * np.linspace(0, 1, 9) ** 1.6
        ri = np.interp(-y, -ys, r)
        tau = -np.sqrt(np.clip(g.ch(np.full(9, s)) - y / c0, 0, 1))
        zp = U.S(np.stack([np.full(9, s), tau], -1))[:, 2] + .004
        G = np.stack([np.stack([p[0] + rx * k * np.cos(a), np.full(11, p[1] + v), z - rz * k * np.sin(a)], -1) for k, v, z in zip(ri, y, zp)])
        mod.nappe(nd, G, "Mat_Body", vers=(0, 0, -1), densite=0.6)
        B = G[-1] if nd == fixe else G[0]
        mod.nappe(nd, np.stack([np.repeat(B.mean(0)[None], 11, 0), B]), "Mat_Body", vers=(0, -1 if nd == fixe else 1, 0), densite=.3, couleur=(.25, .25, .25))


def sabot_saumon(mod, U, noeud, p, r, e):
    """Sabot fixe de la roulette de saumon : bossage profilé sous l'aile, l'essieu dedans, la roue dépasse en bas."""
    p = np.asarray(p, float)
    t = np.linspace(0, 1, 21)
    f = np.sqrt(t) * (1 - t) ** .75 * 2.05
    f = np.clip(f / f.max(), .001, 1)
    y = p[1] + 1.7 * r - 4.6 * r * t
    a = np.linspace(-.12, np.pi + .12, 17)
    G = np.stack([np.stack([p[0] + (e / 2 + .010) * k * np.cos(a), np.full(17, v), p[2] + .012 + .004 - (.012 + .55 * r) * k * np.sin(a)], -1) for k, v in zip(f, y)])
    mod.nappe(noeud, G, "Mat_Body", vers=(0, 0, -1), densite=.7)
    mod.tube(noeud, [p - (e / 2 + .006, 0, 0), p + (e / 2 + .006, 0, 0)], .005, n=10, densite=.3, **ACIER)


def sonde_derive(mod, p, long, coude=0.0):
    """Antenne de compensation (énergie totale) dans le bord d'attaque de la dérive : tube coudé percé."""
    p = np.asarray(p, float)
    mod.tube("tow_hook_probe", [p + (0, -0.06, 0), p + (0, long * 0.5, 0.0), p + (0, long * 0.93, 0.0), p + (0, long * 0.98, 0.010),
                                p + (0, long, 0.035), p + (0, long * 1.02, 0.075)], [.006, .006, .005, .005, .005, .0045],
             n=8, couleur=(.65, .65, .66), metal=.9, rugosite=.35)


def pitot_nez(mod, F, y, z):
    mod.tour("tow_hook_pitot", (0, y, z), [(-0.03, .015), (0.001, .0135), (0.006, .010), (0.004, .008), (-0.02, .007), (-0.02, .0002)],
             axe=1, n=18, couleur=(.03, .03, .03), rugosite=.5)


def crochet(mod, F, y, x=0.0, nom="tow_hook"):
    """Crochet de remorquage : platine encastrée, joues, bec d'acier qui bascule vers l'avant (commande « largage »), anneau de butée."""
    z = float(F.z_dessus(np.array([y]), np.array([x]), dessous=True)[0])
    base = nom + "_base"
    mod.pave(base, (x, y, z + 0.004), (0.040, 0.092, 0.010), couleur=(.02, .02, .02), rugosite=.7)
    for s in (-1, 1):
        mod.pave(base, (x + s * .0135, y + .004, z - .006), (.0025, .052, .020), couleur=(.42, .43, .44), rugosite=.4, metal=.8)
        mod.tour(base, (x + s * .0155, y + .016, z - .008), [(-.002, .0002), (-.002, .0045), (.002, .0045), (.002, .0002)], n=6, **ACIER)
    piv = np.array([x, y + .016, z - .008])
    a = np.linspace(np.radians(80), np.radians(-165), 14)
    # Bec : crochet ouvert vers l'avant une fois basculé, l'anneau du câble tombe.
    arc = np.stack([np.full(14, x), y - .006 + .0135 * np.cos(a), z - .021 + .0135 * np.sin(a)], -1)
    mod.tube(nom, np.concatenate([[piv], arc]), np.concatenate([[.0055], np.linspace(.0055, .0038, 14)]), n=8, couleur=(.60, .60, .61), metal=.9, rugosite=.3)
    mod.mobile(nom, piv, (1, 0, 0), 70, "largage")


def fil_laine(mod, F, y, long):
    """Fil de laine collé sur la verrière : il la suit quand elle s'ouvre."""
    p = [(0.001 * np.sin(k * 2), y - long * k / 7, float(F.z_dessus(np.array([y - long * k / 7]), np.array([0.0]))[0]) + 0.004)
         for k in range(8)]
    mod.tube("cockpit_tub_canopy", p, 0.0022, n=6, couleur=(.65, .02, .02), rugosite=.95)


def hublot(mod, F, pts, cote, r=0.004, noeud="canopy"):
    """Fenêtre coulissante : filet arrondi collé à la verrière, plus une écope."""
    P = np.array(pts, float)
    for _ in range(3):
        Q = np.roll(P, -1, 0)
        P = np.stack([.78 * P + .22 * Q, .22 * P + .78 * Q], 1).reshape(-1, 2)
    P = np.concatenate([P, P[:1]])
    th = np.array([cote * F.theta(y, z) for y, z in P])
    Q = np.stack([F.q(P[:, 0]), th], -1)
    X = F.S(Q) + F.N(Q) * 0.003
    # Panneau coulissant : seconde épaisseur de plexiglas, transparente, en éventail autour du centre.
    d = F.S(Q.mean(0, keepdims=True)) + F.N(Q.mean(0, keepdims=True)) * 0.003
    V = np.concatenate([d, X[:-1]])
    m = len(X) - 1
    k = np.arange(m)
    N = np.concatenate([F.N(Q.mean(0, keepdims=True)), F.N(Q[:-1])])
    T = np.stack([0 * k, 1 + k, 1 + (k + 1) % m], -1)
    f = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]])
    if (f * N[T[:, 1]]).sum() < 0:
        T = T[:, [0, 2, 1]]
    mod.verre.append((noeud, V, N, T))
    mod.tube(noeud.replace("canopy", "cockpit_tub_canopy"), X, r, n=6, couleur=(.16, .17, .18), rugosite=.3, bouts=False)


def _phi(a, b, course):
    """Mouvement doux entre les valeurs de commande a et b."""
    def f(v):
        u = np.clip((v - a) / (b - a), 0, 1)
        return course * u * u * (3 - 2 * u)
    return f


def _courbe(f, course, n=121):
    v = np.linspace(0, 1, n)
    return simplifie(v, np.array([f(x) for x in v]) / course, 4e-3)


def geometrie_train(F, T):
    """Cinématique du train : roue sortie C0, rentrée C1, axe de la fourche A à égale distance des deux."""
    y, z, r, y0, y1 = (T[k] for k in ("y", "z", "r", "y0", "y1"))
    yb = np.linspace(y0, y1, 30)
    zb = F.lignes(yb)[1]
    C0 = np.array([y, z])
    yr = y - T["recul"]
    C1 = np.array([yr, float(np.interp(yr, yb, zb)) + r + .016])
    ya = y + T.get("avance", .075)
    m, d = .5 * (C0 + C1), C1 - C0
    A = np.array([ya, m[1] - (ya - m[0]) * d[0] / d[1]])
    an = lambda P: np.arctan2(P[1] - A[1], P[0] - A[0])
    course = an(C1) - an(C0)
    course = (course + np.pi) % (2 * np.pi) - np.pi
    if course > 0:
        course -= 2 * np.pi  # la roue passe par l'arrière
    return dict(C0=C0, C1=C1, A=A, course=course, haut=C1[1] + r + .02, zb=float(zb.max()), L=np.hypot(*(C0 - A)))


def train(mod, F, T):
    """Train principal escamotable : fourche soudée qui bascule vers l'arrière, contrefiche à genou verrouillée au point mort,
    trappes articulées sur leurs bords extérieurs, qui se ferment en dernier."""
    g = geometrie_train(F, T)
    r, e, hw, y0, y1 = (T[k] for k in ("r", "e", "hw", "y0", "y1"))
    A, C0, course = g["A"], g["C0"], g["course"]
    phi = _phi(.02, .74, course)
    P = lambda q, x=0.0: np.array([x, q[0], q[1]])
    bas = mod.mobile("wheel_leg", P(A), (1, 0, 0), np.degrees(course), "rentree_train", courbe=_courbe(phi, course))
    roue(mod, "wheel_main", P(C0), r, e, parent=bas, disque=True)
    d = (C0 - A) / g["L"]
    n = np.array([-d[1], d[0]])
    peint = dict(couleur=(.46, .47, .48), rugosite=.42, metal=.25)
    xf = e / 2 + .010
    mod.tube(bas, [P(A, -hw + .008), P(A, hw - .008)], .011, n=14, **peint)
    q = A + d * (g["L"] - r - .035)
    if g["L"] - r - .035 > .03:
        mod.tube(bas, [P(q, -xf), P(q, xf)], .008, n=12, **peint)
    for s in (-1, 1):
        lg, la = np.array([-.018, 0, .35, .75, 1.0, 1.06]) * np.array([1, 1, g["L"], g["L"], g["L"], g["L"]]), [.010, .020, .021, .018, .019, .010]
        c = [P(A + d * a + n * b, s * (xf + .0045)) for a, b in zip(lg, la)] + [P(A + d * a - n * b, s * (xf + .0045)) for a, b in zip(lg[::-1], la[::-1])]
        mod.plaque(bas, c, .0055, densite=.6, normale=(s, 0, 0), **peint)
        # Ferrure d'axe de roue et écrou.
        mod.tour(bas, P(C0, s * xf), [(-.004, .0002), (-.004, .016), (.007, .016), (.007, .0002)], n=20, **peint)
        mod.tour(bas, P(C0, s * (xf + .009)), [(-.004, .0002), (-.004, .009), (.004, .009), (.004, .0002)], n=6, **ACIER)
        mod.tube("fuselage", [P(A, s * (hw - .012)), P(A, s * (hw + .004))], .019, n=16, tag="gorge")
    # Étrier de frein sur le bras gauche.
    k = C0 - d * r * .42 + n * .004
    mod.pave(bas, P(k, -(xf - .006)), (.022, .038, .030), densite=.4, couleur=(.10, .10, .11), rugosite=.5, metal=.5)
    # -- contrefiche : manivelle de la fourche, deux biellettes, genou au point mort quand le train est sorti
    lc = T.get("manivelle", .070)
    th = np.arctan2(d[1], d[0]) + np.radians(T.get("angle_manivelle", 205))
    M0 = A + lc * np.array([np.cos(th), np.sin(th)])
    fin = th + course
    M1 = A + lc * np.array([np.cos(fin), np.sin(fin)])
    B = M1 + (M1 - A) / lc * T.get("portee", .055)
    l, K0, mh, ch, mb, cb = contrefiche(A, M0, phi, B, T.get("genou", 1))
    up = mod.mobile("gear_brace_up", P(B), (1, 0, 0), np.degrees(mh), "rentree_train", courbe=ch)
    lo = mod.mobile("gear_brace_low", P(M0), (1, 0, 0), np.degrees(mb), "rentree_train", courbe=cb, parent=bas)

    def bielle(nd, a, b, x, ep, larg):
        u = (b - a) / np.hypot(*(b - a))
        m = np.array([-u[1], u[0]])
        t = np.linspace(-np.pi / 2, np.pi / 2, 6)
        c = [P(b + larg * (u * np.cos(k) + m * np.sin(k)), x + ep / 2) for k in t] + [P(a + larg * (-u * np.cos(k) - m * np.sin(k)), x + ep / 2) for k in t]
        mod.plaque(nd, c, ep, densite=.5, normale=(1, 0, 0), **ACIER)

    for s in (-1, 1):
        bielle(up, B, K0, s * .0115, .004, .0095)
        bielle(bas, A, M0, s * .0185, .005, .013)
        mod.pave("fuselage", P(B + (.012, .012), s * .0185), (.004, .050, .050), densite=.3, couleur=(.30, .31, .32), rugosite=.5, metal=.4)
    bielle(lo, M0, K0, 0, .010, .0095)
    mod.tube(up, [P(B, -.022), P(B, .022)], .005, n=10, **ACIER)
    mod.tube(up, [P(K0, -.017), P(K0, .017)], .005, n=10, **ACIER)
    mod.tube(bas, [P(M0, -.024), P(M0, .024)], .005, n=10, **ACIER)
    # -- trappes
    ferme = np.radians(T.get("angle", 97))
    v = np.linspace(-1, 1, 25)
    v = np.sign(v) * np.abs(v) ** .8
    j = .0022
    larg = (hw - j) * np.clip(1 - np.abs(v * .985) ** 7, .02, 1) ** (1 / 7)
    Y = .5 * (y0 + y1) + v * (.5 * (y1 - y0) - j)
    k = np.linspace(0, 1, 8)
    X = j / 2 + (larg[:, None] - j / 2) * k[None]
    Yg = np.repeat(Y[:, None], 8, 1)
    Z = F.z_dessus(Yg.ravel(), X.ravel(), dessous=True).reshape(X.shape)
    zh = F.z_dessus(np.array([y0 + .03, y1 - .03]), np.array([hw, hw]), dessous=True)
    for s in (-1, 1):
        H0, H1 = np.array([s * hw, y0 + .03, zh[0]]), np.array([s * hw, y1 - .03, zh[1]])
        ax = (H1 - H0) / np.linalg.norm(H1 - H0)
        G = np.stack([s * X, Yg, Z], -1)
        Ng = np.cross(np.gradient(G, axis=0), np.gradient(G, axis=1))
        Ng /= np.maximum(np.linalg.norm(Ng, axis=2, keepdims=True), 1e-12)
        Ng *= -np.sign(Ng[..., 2:])
        # Sens d'ouverture : le bord intérieur descend.
        sens = 1 if (tourner(ax, .1) @ (np.array([0, H0[1], zh[0]]) - H0))[2] < 0 else -1
        R = tourner(ax, sens * ferme)
        pose = lambda Q: (Q - H0) @ R.T + H0
        ext, inte = pose(G), pose(G - Ng * .0045)
        dehors = R @ np.array([0, 0, -1.0])
        nom = mod.mobile(f"gear_door{'R' if s > 0 else 'L'}", H0, -sens * ax, np.degrees(ferme), "rentree_train",
                         courbe=_courbe(_phi(.74, 1.0, 1.0), 1.0))
        mod.nappe(nom, ext, "Mat_Body", vers=dehors, densite=.8)
        mod.nappe(nom, inte, "Mat_Body", vers=-dehors, densite=.5, couleur=(.62, .63, .62), rugosite=.6)
        for a, b, c in ((ext[0], inte[0], ext[1]), (ext[-1], inte[-1], ext[-2]), (ext[:, 0], inte[:, 0], ext[:, 1]), (ext[:, -1], inte[:, -1], ext[:, -2])):
            mod.nappe(nom, np.stack([a, b]), "Mat_Body", vers=(a - c).mean(0), densite=.3, couleur=(.72, .72, .71))
        # Charnières : col de cygne sur la trappe.
        for yk in (y0 + .22 * (y1 - y0), y0 + .78 * (y1 - y0)):
            zk = float(F.z_dessus(np.array([yk]), np.array([hw * .8]), dessous=True)[0])
            pts = np.array([(s * hw * .55, yk, zk + .007), (s * hw * .80, yk, zk + .010), (s * (hw - .004), yk, zk + .013)])
            mod.tube(nom, pose(pts), .004, n=8, **ACIER)
    return g


def patin(mod, y0, y1, z, larg=.030, haut=.05):
    """Patin de queue en caoutchouc."""
    t = np.linspace(0, 1, 14)
    a = np.linspace(-np.pi / 2, np.pi / 2, 9)
    p = np.sin(np.pi * np.clip(t, .001, .999)) ** .5
    G = np.stack([np.stack([larg / 2 * np.sin(a) * k ** .5, np.full(9, y0 + (y1 - y0) * u), z + haut - haut * k * np.cos(a) ** .6], -1) for u, k in zip(t, p)])
    mod.nappe("tow_hook_skid", G, vers=(0, 0, -1), densite=.6, couleur=(.03, .03, .03), rugosite=.9)
