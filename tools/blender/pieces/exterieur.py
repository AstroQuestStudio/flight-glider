"""Pièces extérieures : roue et pneu, logement de roue, crochet, pitot, antenne de dérive, carénage de commande, fil de laine,
fenêtre coulissante. Elles se versent dans un `noyau.Modele` (atlas unique du GLB extérieur)."""

from __future__ import annotations

import numpy as np

from formes import ligne


def tore(r, e):
    """Profil de pneu : rayon r, demi-largeur e/2."""
    w = e / 2
    a = np.linspace(-np.pi / 2, np.pi / 2, 11)
    haut = [(w * np.sin(k), r - w * 0.85 + w * 0.85 * max(np.cos(k), 0) ** 0.75) for k in a]
    return [(-w * 0.55, r * 0.52), (-w * 0.9, r * 0.60)] + haut + [(w * 0.9, r * 0.60), (w * 0.55, r * 0.52)]


def roue(mod, nom, c, r, e, moyeu=(0.62, 0.63, 0.64), n=60):
    c = np.asarray(c, float)
    mod.tour(nom, c, tore(r, e), n=n, densite=0.7, tag="pneu", couleur=(0.022, 0.022, 0.024), rugosite=0.88, cx=c[0],
             rainures=(-e * .22, -e * .08, e * .08, e * .22))
    w = e / 2
    jante = [(-w * .56, r * .54), (-w * .50, r * .50), (-w * .30, r * .44), (-w * .30, r * .22), (-w * .75, r * .18),
             (-w * .75, 0.0005)]
    for s in (1, -1):
        a = np.linspace(0, 2 * np.pi, n // 2 + 1)
        G = np.array([np.stack([np.full(len(a), -s * x), y * np.cos(a), y * np.sin(a)], -1) for x, y in jante]) + c
        mod.nappe(nom, G, boucle=True, vers=(s, 0, 0), densite=0.8, tag="jante", couleur=moyeu, rugosite=0.35, metal=0.85)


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


def goutte(mod, U, noeud, s, ch, long, rx=0.016, rz=0.020):
    """Carénage de renvoi de commande, à cheval sur la charnière, sous l'aile."""
    p = ligne(U, np.array([s]), ch, "b")[0] + (0, 0.02, 0.004)
    t = np.linspace(0, 1, 12)
    r = np.sqrt(np.clip(t, 0, 1)) * (1 - t) ** 0.8 * 2.2
    r = np.clip(r / r.max(), 0.001, 1)
    a = np.linspace(-0.15, np.pi + 0.15, 11)
    G = np.stack([np.stack([p[0] + rx * ri * np.cos(a), np.full(11, p[1] + long * (0.45 - ti)), p[2] - rz * ri * np.sin(a)], -1)
                  for ti, ri in zip(t, r)])
    mod.nappe(noeud, G, "Mat_Body", vers=(0, 0, -1), densite=0.6)


def sonde_derive(mod, p, long, coude=0.0):
    """Antenne de compensation (énergie totale) dans le bord d'attaque de la dérive : tube coudé percé."""
    p = np.asarray(p, float)
    mod.tube("tow_hook_probe", [p + (0, -0.06, 0), p + (0, long * 0.5, 0.0), p + (0, long * 0.93, 0.0), p + (0, long * 0.98, 0.010),
                                p + (0, long, 0.035), p + (0, long * 1.02, 0.075)], [.006, .006, .005, .005, .005, .0045],
             n=8, couleur=(.65, .65, .66), metal=.9, rugosite=.35)


def pitot_nez(mod, F, y, z):
    mod.tour("tow_hook_pitot", (0, y, z), [(-0.03, .015), (0.001, .0135), (0.006, .010), (0.004, .008), (-0.02, .007), (-0.02, .0002)],
             axe=1, n=18, couleur=(.03, .03, .03), rugosite=.5)


def crochet(mod, F, y, x=0.0):
    """Crochet de remorquage : platine, logement sombre et bec d'acier."""
    z = float(F.z_dessus(np.array([y]), np.array([x]), dessous=True)[0])
    n = "tow_hook"
    mod.pave(n, (x, y, z + 0.004), (0.036, 0.085, 0.012), couleur=(.02, .02, .02), rugosite=.7)
    a = np.linspace(-0.3, 1.25 * np.pi, 12)
    pts = np.stack([np.full(12, x), y + 0.016 * np.cos(a), z - 0.012 - 0.016 * np.sin(a)], -1)
    mod.tube(n, pts, 0.0045, n=8, couleur=(.55, .55, .56), metal=.9, rugosite=.35)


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


def train(mod, F, y, z, r, e, y0, y1, hw, angle=100):
    """Train principal escamotable, sorti : roue, fourche à deux jambes, vérin et portes de logement ouvertes."""
    roue(mod, "wheel_main", (0, y, z), r, e)
    zh = float(F.z_dessus(np.array([y]), np.array([0.0]), dessous=True)[0]) + 0.10
    acier = dict(couleur=(.30, .31, .32), rugosite=.45, metal=.6)
    for s in (-1, 1):
        x = s * (e / 2 + .014)
        mod.tube("wheel_leg", [(x, y, z), (x, y + .03, 0.5 * (z + zh)), (x, y + .09, zh)], [.013, .015, .016], n=12, **acier)
        mod.tube("wheel_leg", [(x, y, z), (x, y - .10, zh)], .009, n=10, **acier)
        mod.tour("wheel_leg", (x, y, z), [(-.010, .0002), (-.010, .021), (.010, .021), (.010, .0002)], axe=0, n=20, **acier)
        # Porte : morceau de peau qui pivote sur son bord extérieur.
        u, v = np.linspace(0.02, 1, 9), np.linspace(y0 + .003, y1 - .003, 16)
        X = np.repeat((hw * u)[None], 16, 0)
        Y = np.repeat(v[:, None], 9, 1)
        Z = F.z_dessus(Y.ravel(), X.ravel(), dessous=True).reshape(16, 9)
        px, pz = X[:, -1:], Z[:, -1:]
        a = np.radians(angle)
        dx, dz = X - px, Z - pz
        G = np.stack([s * (px + dx * np.cos(a) - dz * np.sin(a) + .003), Y, pz + dx * np.sin(a) + dz * np.cos(a)], -1)
        mod.nappe(f"gear_door{'R' if s > 0 else 'L'}", G, "Mat_Body", vers=(s, 0, 0), densite=.8)


def patin(mod, y0, y1, z, larg=.030, haut=.05):
    """Patin de queue en caoutchouc."""
    t = np.linspace(0, 1, 14)
    a = np.linspace(-np.pi / 2, np.pi / 2, 9)
    p = np.sin(np.pi * np.clip(t, .001, .999)) ** .5
    G = np.stack([np.stack([larg / 2 * np.sin(a) * k ** .5, np.full(9, y0 + (y1 - y0) * u), z + haut - haut * k * np.cos(a) ** .6], -1) for u, k in zip(t, p)])
    mod.nappe("tow_hook_skid", G, vers=(0, 0, -1), densite=.6, couleur=(.03, .03, .03), rugosite=.9)
