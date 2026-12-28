"""Moteur escamotable de l'ASH 31 Mi. Le bloc rotatif et le silencieux restent fixes dans le fuselage ; seul le mât sort, avec l'hélice
bipale rigide entraînée par courroie, son radiateur et la prise d'air, entre deux longues trappes.

Formes et disposition : photographies « 31-Mi-Motor-001 à 004 » et plan trois vues d'Alexander Schleicher (observés, rien n'en est
repris). Hélice AS2F1-1/R153-92-N1 (note technique ASH 31 Mi n° 5) : diamètre 1,53 m. Cotes prises sur le trois-vues à 5 mm près :
plan de l'hélice à 2,60 m du nez, moyeu à 0,71 m au-dessus du dos, trappes de 2,58 à 4,31 m. Le reste est estimé sur les photos.
"""

from __future__ import annotations

import numpy as np

from exterieur import ACIER, _courbe, _phi
from mecanique import simplifie, tourner

NOIR = dict(couleur=(.018, .018, .020), rugosite=.42)
CARBONE = dict(couleur=(.030, .031, .034), rugosite=.30)
INOX = dict(couleur=(.56, .55, .53), rugosite=.30, metal=.95)
ALU = dict(couleur=(.66, .67, .68), rugosite=.38, metal=.9)
BLANC = dict(rugosite=.22)
GRIS = dict(couleur=(.21, .22, .235), rugosite=.55)
R_HELICE = .765


class Baie:
    """Baie dorsale : bords rectilignes (axes des trappes), de y0 (avant) à y1 (arrière)."""

    def __init__(self, F, y0, y1, h0, h1):
        self.F, self.y0, self.y1, self.h0, self.h1 = F, y0, y1, h0, h1

    def hw(self, y):
        return self.h0 + (self.h1 - self.h0) * (self.y0 - np.asarray(y, float)) / (self.y0 - self.y1)

    def champ(self, F, y, th):
        """Distance signée à l'ouverture, coins arrondis."""
        X = F.S(np.stack([F.q(y), th], -1))
        m, d = .5 * (self.y0 + self.y1), .5 * (self.y0 - self.y1)
        u = (np.abs(X[:, 0]) / self.hw(y)) ** 14 + (np.abs(y - m) / d) ** 40
        return np.where(np.cos(th) > 0, 1 - u ** (1 / 14), -1.0)

    def bord(self, v):
        """Facteur de largeur le long de la baie (v de -1 à 1) : mêmes coins que `champ`."""
        return np.clip(1 - np.abs(v) ** 40, 1e-4, 1) ** (1 / 14)


def coffre(mod, B):
    """Intérieur de la baie : la coque peinte en gris, de charnière à charnière, et deux cloisons."""
    F = B.F
    y = np.linspace(B.y0, B.y1, 26)
    G = []
    for v in y:
        x = float(B.hw(v)) - .001
        z = float(F.z_dessus(np.array([v]), np.array([x]))[0])
        t0 = float(F.theta(v, z))
        th = np.linspace(t0, 2 * np.pi - t0, 25)
        th = np.where(th > np.pi, th - 2 * np.pi, th)
        Q = np.stack([np.full(25, float(F.q(v))), th], -1)
        d = np.full(25, .014)
        d[[0, -1]] = .0005
        X = F.S(Q) - F.N(Q) * d[:, None]
        X[:, 1] = v
        G.append(X)
    G = np.array(G)
    c = np.stack([0 * y, y, F.lignes(y)[3]], -1)
    mod.nappe("fuselage", G, "Mat_Body", densite=.45, vers=(0, 0, 1), **GRIS)
    p = mod.pieces[-1]
    if (p.N * (np.repeat(c, 25, 0) - p.P)).sum() < 0:
        p.N, p.T = -p.N, p.T[:, [0, 2, 1]]
    for i, s in ((0, -1), (-1, 1)):
        R = G[i]
        m = R.mean(0)
        H = np.linspace(R[0], R[-1], 25) * (1, 1, 0) + (0, 0, 1) * F.z_dessus(np.full(25, y[i]), np.linspace(R[0, 0], R[-1, 0], 25))[:, None]
        mod.nappe("fuselage", np.stack([H, R]), "Mat_Body", densite=.35, vers=(0, s, 0), **GRIS)


def trappes(mod, B, angle=100, seq=(.0, .20)):
    """Deux longues trappes à charnière extérieure ; cellules solaires sur la moitié avant ; intérieur gris."""
    F = B.F
    v = np.linspace(-1, 1, 41)
    v = np.sign(v) * np.abs(v) ** .85
    j = .002
    y = .5 * (B.y0 + B.y1) - v * (.5 * (B.y0 - B.y1) - j)
    k = np.linspace(0, 1, 9)
    lx = (B.hw(y) - j) * B.bord(v * .995)
    X = j / 2 + (lx[:, None] - j / 2) * k[None]
    Y = np.repeat(y[:, None], 9, 1)
    Z = F.z_dessus(Y.ravel(), X.ravel()).reshape(X.shape)
    ye = np.array([B.y0 - .02, B.y1 + .02])
    ze = F.z_dessus(ye, B.hw(ye))
    for s, tag in ((1, "R"), (-1, "L")):
        H0, H1 = (np.array([s * float(B.hw(a)), a, b]) for a, b in zip(ye, ze))
        ax = (H1 - H0) / np.linalg.norm(H1 - H0)
        if (tourner(ax, .1) @ (np.array([0, H0[1], H0[2]]) - H0))[2] < 0:
            ax = -ax  # positif : le bord central monte puis s'écarte
        nom = mod.mobile(f"engine_door{tag}", H0, ax, angle, "sortie_moteur", courbe=_courbe(_phi(*seq, 1.0), 1.0))
        G = np.stack([s * X, Y, Z], -1)
        N = np.cross(np.gradient(G, axis=0), np.gradient(G, axis=1))
        N /= np.maximum(np.linalg.norm(N, axis=2, keepdims=True), 1e-12)
        N *= np.sign(N[..., 2:])
        I = G - N * .005
        mod.nappe(nom, G, "Mat_Body", vers=(0, 0, 1), densite=1.0)
        mod.nappe(nom, I, "Mat_Body", vers=(0, 0, -1), densite=.5, **GRIS)
        for a, b, c in ((G[0], I[0], G[1]), (G[-1], I[-1], G[-2]), (G[:, 0], I[:, 0], G[:, 1]), (G[:, -1], I[:, -1], G[:, -2])):
            mod.nappe(nom, np.stack([a, b]), "Mat_Body", vers=(a - c).mean(0), densite=.3, couleur=(.75, .75, .74))
        # Cellules solaires.
        ys = np.linspace(B.y0 - .07, B.y0 - .80, 22)
        t = np.linspace(.36, .93, 6)
        P = np.stack([np.stack([s * (float(B.hw(a)) * t), np.full(6, a), F.z_dessus(np.full(6, a), float(B.hw(a)) * t)], -1) for a in ys])
        n = np.cross(np.gradient(P, axis=0), np.gradient(P, axis=1))
        n /= np.linalg.norm(n, axis=2, keepdims=True)
        n *= np.sign(n[..., 2:])
        aux = np.zeros(P.shape[:2] + (4,))
        aux[..., 0], aux[..., 1] = np.repeat((B.y0 - ys)[:, None], 6, 1), t
        mod.nappe(nom, P + n * .0006, "Mat_Dark", vers=(0, 0, 1), densite=1.3, tag="solaire", couleur=(.012, .013, .020), rugosite=.16, aux=aux)
        # Compas de retenue : biellette fixée sous la trappe.
        for yk in (B.y0 - .10, B.y0 - 1.05):
            h = float(B.hw(yk))
            zk = float(F.z_dessus(np.array([yk]), np.array([h]))[0])
            mod.tube(nom, [(s * h * .55, yk, zk + .002), (s * (h - .006), yk, zk - .018)], .004, "Mat_Dark", n=8, **ACIER)


def pale(mod, nom, c, sens, R=R_HELICE):
    """Une pale rigide : large, resserrée au moyeu, bout arrondi ; vrillée. `sens` = +1 vers le haut."""
    r = np.array([.055, .085, .12, .17, .24, .32, .41, .50, .58, .65, .71, .745, .760, R])
    co = np.interp(r, [.055, .085, .12, .17, .24, .32, .41, .50, .58, .65, .71, .745, .760, R], [.066, .056, .058, .080, .114, .138, .143, .130, .110, .090, .071, .054, .038, .010])
    ep = np.interp(r, [.055, .12, .24, .41, .60, R], [.040, .032, .021, .0155, .011, .003])
    pas_ = np.radians(np.interp(r, [.055, .12, .24, .41, .60, R], [62, 50, 38, 27, 20, 16]))
    a = np.linspace(0, 2 * np.pi, 21)
    G = []
    for ri, ci, ei, pi_ in zip(r, co, ep, pas_):
        u = .5 * np.cos(a)
        e = np.sin(a) * (1 - .55 * (u + .5) ** 2) * (1 if ri > .1 else 1.0)
        x, y = ci * (u + .06), .5 * ei * e
        G.append(np.stack([(x * np.cos(pi_ * .55) - y * np.sin(pi_ * .55)) * sens, y * np.cos(pi_ * .55) + x * np.sin(pi_ * .55), np.full(21, sens * ri)], -1) + c)
    G = np.array(G)
    m = G[:, :-1].mean(1)
    G = np.concatenate([G, np.repeat(m[-1:, None] + (0, 0, sens * .001), 21, 1)])
    m = np.concatenate([m, m[-1:]])
    mod.nappe(nom, G, "Mat_Body", boucle=True, densite=1.1, dehors=m[:, None], **BLANC)


def helice(mod, nom, c, parent):
    c = np.asarray(c, float)
    mod.mobile(nom, c, (0, -1, 0), 360, "helice", parent=parent)
    for s in (1, -1):
        pale(mod, nom, c, s)
    # Moyeu : corps, plateau avant à six vis.
    mod.tour(nom, c, [(-.030, .0005), (-.030, .044), (-.022, .058), (.012, .060), (.020, .054), (.0205, .0005)], axe=1, n=44, mat="Mat_Body", densite=1.0, **BLANC)
    mod.tour(nom, c, [(.020, .0005), (.0255, .010), (.0255, .046), (.0205, .048)], axe=1, n=44, mat="Mat_Body", densite=1.0, couleur=(.86, .86, .85), rugosite=.35)
    for k in range(6):
        b = c + (.033 * np.cos(k * np.pi / 3 + .3), .0255, .033 * np.sin(k * np.pi / 3 + .3))
        mod.tour(nom, b, [(0, .0068), (.0015, .0068), (.0015, .0052), (.0075, .0052), (.0085, .0040), (.0085, .0003)], axe=1, n=6, **INOX)
    mod.tour(nom, c, [(.0255, .0055), (.0285, .0050), (.0285, .0003)], axe=1, n=16, **INOX)


def mat_helice(mod, piv, L, avant, seq):
    """Mât en portique. piv : axe de basculement ; L : hauteur du moyeu ; avant : avancée du plan de l'hélice."""
    nom = "engine_mast"
    P = lambda x, y, z: piv + np.array([x, y, z])
    xl, rt = .088, .088
    zc = L  # le sommet du portique est centré sur le moyeu
    base = .105
    # Axe du portique : jambe gauche, voûte, jambe droite.
    zj = np.concatenate([np.linspace(base, L * .60, 9), np.linspace(L * .615, zc, 7)[:-1]])
    an = np.linspace(np.pi, 0, 19)
    axe = [(-xl, z) for z in zj] + [(rt * np.cos(q), zc + rt * np.sin(q)) for q in an] + [(xl, z) for z in zj[::-1]]
    axe = np.array(axe)
    tg = np.gradient(axe, axis=0)
    tg /= np.linalg.norm(tg, axis=1, keepdims=True)
    no = np.stack([-tg[:, 1], tg[:, 0]], -1)  # vers l'extérieur du portique
    no *= np.sign((no * (axe - (0, L * .5))).sum(1))[:, None]
    h = axe[:, 1] / L
    ep = np.interp(h, [.10, .13, .20, .58, .62, .80, 1.1], [.038, .040, .034, .036, .046, .046, .044])  # dans le plan du portique
    prof = np.interp(h, [.10, .14, .20, .58, .62, .86, 1.0, 1.1], [.074, .100, .092, .080, .104, .112, .098, .066])
    yc = np.interp(h, [.1, .6, .9, 1.1], [.0, .0, -.004, -.012])
    a = np.linspace(0, 2 * np.pi, 33)
    e = 2 / 3.2
    ux, uy = np.sign(np.cos(a)) * np.abs(np.cos(a)) ** e, np.sign(np.sin(a)) * np.abs(np.sin(a)) ** e
    G = np.stack([np.stack([piv[0] + q[0] + n[0] * ux * w * .5, piv[1] + y + uy * d * .5, piv[2] + q[1] + n[1] * ux * w * .5], -1)
                  for q, n, w, d, y in zip(axe, no, ep, prof, yc)])
    # Coiffe blanche devant et dehors, carbone noir derrière.
    m = G[:, :-1].mean(1)
    for sl, st, mt in ((np.r_[np.arange(27, 32), np.arange(0, 19)], BLANC, "Mat_Body"), (np.arange(18, 28), CARBONE, "Mat_Dark")):
        mod.nappe(nom, G[:, sl], mt, densite=.9, dehors=m[:, None], **st)
    for i, s in ((0, -1), (-1, 1)):
        mod.nappe(nom, np.stack([np.repeat(m[i][None], 33, 0), G[i]]), "Mat_Dark", vers=(0, 0, -1), densite=.4, **CARBONE)
    # Vis de fixation des coiffes.
    for s in (-1, 1):
        for zz in (.17, .40, .66, .86):
            q = P(s * (xl + float(np.interp(zz, h[:16], ep[:16])) * .5 - .001), .012, zz * L)
            mod.tour(nom, q, [(-.002, .0042), (.0012, .0042), (.0012, .0003)] if s > 0 else [(.002, .0042), (-.0012, .0042), (-.0012, .0003)], axe=0, n=10, densite=.4, **INOX)
    # Platine arrière du moyeu : tôle noire en arche, palier alésé clair, vis.
    t = np.linspace(0, np.pi, 17)
    r = rt - .004
    C = [P(r * np.cos(q), -.028, L + r * np.sin(q)) for q in t] + [P(-r, -.028, L - .085), P(-.045, -.028, L - .100), P(-.028, -.028, L - .128), P(.028, -.028, L - .128),
                                                                 P(.045, -.028, L - .100), P(r, -.028, L - .085)]
    mod.plaque(nom, C, .010, "Mat_Dark", densite=1.0, normale=(0, -1, 0), **NOIR)
    C = [c + (0, .052, 0) for c in C]
    mod.plaque(nom, C, .008, "Mat_Dark", densite=.8, normale=(0, 1, 0), **NOIR)
    mod.tour(nom, P(0, -.028, L), [(0, .044), (-.006, .043), (-.008, .036), (-.012, .034), (-.012, .024), (-.020, .022), (-.022, .015), (-.022, .0085), (-.012, .008), (-.012, .0003)],
             axe=1, n=40, densite=1.0, **ALU)
    for k in range(6):
        b = P(.0385 * np.cos(k * np.pi / 3), -.0345, L + .0385 * np.sin(k * np.pi / 3))
        mod.tour(nom, b, [(0, .0036), (-.004, .0036), (-.004, .0003)], axe=1, n=6, densite=.4, **INOX)
    for q in np.linspace(.15, np.pi - .15, 6):
        mod.tour(nom, P(.074 * np.cos(q), -.028, L + .074 * np.sin(q)), [(0, .0035), (-.003, .0035), (-.003, .0003)], axe=1, n=8, densite=.4, **INOX)
    # Arbre du moyeu vers l'hélice.
    mod.tour(nom, P(0, 0, L), [(.024, .034), (avant - .030, .034), (avant - .030, .0005)], axe=1, n=28, densite=.6, **INOX)
    # Poulie et courroies crantées, le long des jambes, derrière les coiffes.
    mod.tour(nom, P(0, -.002, L), [(-.014, .040), (-.014, .050), (.014, .050), (.014, .040)], axe=1, n=36, densite=.5, **ALU)
    for s in (-1, 1):
        zz = np.linspace(-.02, L - .02, 14)
        x = np.interp(zz, [-.02, .10, L * .80, L - .02], [.040, .062, .062, .052])
        for sg in (1, -1):
            g = np.stack([P(0, 0, 0) + np.stack([s * x + sg * .0014, np.full(14, b), zz], -1) for b in (-.013, .013)], 1)
            mod.nappe(nom, g, "Mat_Dark", vers=(sg, 0, 0), densite=.7, tag="courroie", **NOIR)
    # Bas de jambes : deux bras de carbone vers l'axe, traverse, tube d'axe.
    for s in (-1, 1):
        mod.tube(nom, [P(s * xl, .0, base + .03), P(s * (xl + .002), -.004, .05), P(s * .086, 0, 0)], [.017, .019, .021], n=14, densite=.6, **CARBONE)
        mod.tour(nom, P(s * .086, 0, 0), [(-.014, .0005), (-.014, .024), (.014, .024), (.014, .0005)], axe=0, n=24, densite=.5, **INOX)
        # Bossage de la jambe et boulon noir, vus sur la photo 003.
        q = P(s * (xl + .014), .0, .150)
        mod.tour(nom, q, [(-.012 * s, .034), (.004 * s, .030), (.011 * s, .017), (.011 * s, .0125)], axe=0, n=26, mat="Mat_Body", densite=.8, **BLANC)
        mod.tour(nom, q, [(.011 * s, .0125), (.004 * s, .0120), (.004 * s, .0085), (.0095 * s, .0085), (.0095 * s, .0003)], axe=0, n=18, densite=.8, **NOIR)
    mod.tube(nom, [P(-.098, 0, 0), P(.098, 0, 0)], .013, n=18, **INOX)
    mod.tube(nom, [P(-xl, -.018, .125), P(xl, -.018, .125)], .008, n=12, **INOX)
    # Butée de caoutchouc de la pale basse, sur la traverse.
    mod.tour(nom, P(-.034, .030, .140), [(-.030, .0005), (-.030, .013), (-.024, .017), (.024, .017), (.030, .013), (.030, .0005)], axe=0, n=22, densite=.7, couleur=(.05, .05, .055), rugosite=.85)
    mod.pave(nom, P(-.034, .006, .132), (.020, .044, .010), densite=.4, **INOX)
    # Radiateur derrière les jambes, lié au mât (photos 001 et 002).
    zr0, zr1, yr, lr = .075, .420, -.098, .056
    mod.pave(nom, P(0, yr, .5 * (zr0 + zr1)), (2 * lr, .036, zr1 - zr0 - .05), densite=1.0, tag="radiateur", couleur=(.13, .135, .14), rugosite=.5, metal=.7)
    for zz in (zr0 + .012, zr1 - .012):
        mod.pave(nom, P(0, yr, zz), (2 * lr + .006, .044, .026), densite=.6, **ALU)
    for s in (-1, 1):
        mod.pave(nom, P(s * (lr + .001), yr, .5 * (zr0 + zr1)), (.004, .044, zr1 - zr0), densite=.5, **ALU)
        mod.pave(nom, P(s * (lr + .012), yr + .055, .30), (.010, .070, .018), densite=.4, **INOX)
        mod.pave(nom, P(s * (lr + .012), yr + .055, .135), (.010, .070, .018), densite=.4, **INOX)
    mod.tour(nom, P(-.012, yr, zr1 + .004), [(-.006, .015), (.006, .015), (.007, .019), (.014, .019), (.016, .015), (.016, .0003)], axe=2, n=22, densite=.8, couleur=(.05, .05, .05), rugosite=.5)
    mod.pave(nom, P(-.012, yr, zr1 + .0205), (.030, .009, .004), densite=.8, couleur=(.45, .02, .02), rugosite=.5)
    mod.tube(nom, [P(-.040, yr, zr0 + .008), P(-.042, yr - .005, zr0 - .03), P(-.045, yr + .03, .02), P(-.05, -.02, -.012)], .013, n=12, densite=.5, **NOIR)
    helice(mod, "propeller", P(0, avant, L), nom)
    return nom


def soufflet_inox(mod, noeud, pts, r, anneaux=26, **st):
    """Tuyau d'échappement souple : tube annelé."""
    pts = np.asarray(pts, float)
    l = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(pts, axis=0), axis=1))])
    t = np.linspace(0, l[-1], anneaux * 4 + 1)
    from noyau import lisse

    C = np.stack([lisse(l / l[-1], pts[:, k], max(4, len(pts)), 1e-7)(t / l[-1]) for k in range(3)], -1)
    mod.tube(noeud, C, r + .0022 * np.cos(np.arange(len(t)) * np.pi / 2), n=16, densite=.8, bouts=False, **(st or INOX))


def bloc(mod, B, piv):
    """Groupe fixe : moteur rotatif à refroidissement liquide, berceau de tubes, échappement souple, silencieux, durites, réservoir."""
    F = B.F
    n = "engine_block"
    zb = lambda y: float(F.lignes(np.array(y))[1])
    ym = piv[1] - .36
    c = np.array([0, ym, zb(ym) + .135])
    # Carter rotatif : trois flasques, contour ovale (épitrochoïde), ailettes d'huile.
    a = np.linspace(0, 2 * np.pi, 49)
    rr = .082 * (1 + .16 * np.cos(2 * a))
    ovale = np.stack([rr * np.sin(a) * .98, 0 * a, rr * np.cos(a) * .98], -1)
    y_ = [-.095, -.095, -.060, -.060, -.052, -.052, .052, .052, .060, .060, .090, .090]
    k_ = [.02, .92, .96, 1.06, 1.06, .97, .97, 1.06, 1.06, .96, .90, .02]
    G = np.stack([c + ovale * k + (0, y, 0) for y, k in zip(y_, k_)])
    mod.nappe(n, G, boucle=True, dehors=np.array([c + (0, y * .9, 0) for y in y_])[:, None], densite=1.0, couleur=(.25, .255, .26), rugosite=.45, metal=.75)
    for k in range(12):
        q = 2 * np.pi * k / 12
        r = .082 * (1 + .16 * np.cos(2 * q)) * 1.0
        mod.tour(n, c + (r * np.sin(q), .060, r * np.cos(q)), [(0, .0055), (.006, .0055), (.006, .0003)], axe=1, n=6, densite=.4, **INOX)
    # Volant et poulie motrice, face au mât.
    mod.tour(n, c + (0, .10, 0), [(-.01, .070), (.010, .070), (.012, .060), (.012, .034), (.050, .032), (.050, .0005)], axe=1, n=40, densite=.8, **ALU)
    mod.tour(n, c + (0, .135, .0), [(-.012, .038), (.012, .038)], axe=1, n=36, densite=.7, tag="courroie", **NOIR)
    # Bougies, câbles, durites.
    for s in (-1, 1):
        q = c + (s * .080, .015, .012)
        mod.tube(n, [q, q + (s * .018, 0, .006)], [.008, .007], n=10, densite=.4, couleur=(.75, .75, .72), rugosite=.4)
        mod.tube(n, [q + (s * .018, 0, .006), q + (s * .026, -.05, .035), q + (s * .010, -.14, .050), q + (-s * .02, -.21, .03)], .0045, n=8, densite=.4, couleur=(.35, .02, .02), rugosite=.6)
    mod.tube(n, [c + (-.045, .05, .075), c + (-.050, .13, .085), piv + (-.05, -.05, -.030), piv + (-.05, -.02, -.012)], .013, n=12, densite=.5, **NOIR)
    mod.tube(n, [c + (.040, -.04, .080), c + (.048, -.11, .082), c + (.030, -.19, .060)], .012, n=12, densite=.5, couleur=(.22, .06, .03), rugosite=.6)
    # Réservoir d'huile et filtre à air de refroidissement.
    q = c + (.045, -.175, .030)
    mod.tour(n, q, [(-.045, .0005), (-.045, .034), (-.040, .038), (.036, .038), (.042, .032), (.042, .0005)], axe=2, n=28, densite=.7, **ALU)
    mod.tour(n, q + (0, 0, .042), [(0, .014), (.010, .014), (.011, .0003)], axe=2, n=16, densite=.5, **NOIR)
    # Berceau : quatre tubes d'acier et silentblocs.
    for s in (-1, 1):
        for y, z in ((.075, .055), (-.085, .055)):
            p = c + (s * .066, y, z)
            w = float(F.demi_largeur(np.array(p[1] + .10), np.array(p[2] + .02))) - .018
            e = np.array([s * w, p[1] + .10, p[2] + .02])
            mod.tube(n, [p, e], .0065, n=10, densite=.5, **INOX)
            mod.tour(n, e, [(-.010, .0005), (-.010, .014), (.010, .014), (.010, .0005)], axe=0, n=16, densite=.4, **NOIR)
            mod.tour(n, p, [(-.007, .0005), (-.007, .011), (.007, .011), (.007, .0005)], axe=0, n=14, densite=.4, **INOX)
    # Échappement : tuyau souple, collier rouge, silencieux à grosse sortie ronde.
    ys = ym - .44
    s0 = np.array([0, ys, zb(ys) + .095])
    soufflet_inox(mod, n, [c + (-.050, -.060, -.010), c + (-.062, -.12, .040), c + (-.052, -.20, .060), s0 + (-.030, .14, .040), s0 + (-.012, .085, .012)], .021)
    mod.tour(n, s0 + (-.013, .088, .014), [(-.007, .0245), (.007, .0245)], axe=1, n=24, densite=.6, couleur=(.50, .05, .02), rugosite=.4)
    w = min(.072, float(F.demi_largeur(np.array(ys - .20), np.array(s0[2]))) - .022)
    mod.tour(n, s0, [(.10, .0005), (.10, .020), (.085, .026), (.045, w), (.030, w + .003), (-.175, w * .92), (-.190, w * .86), (-.225, .030), (-.225, .0005)], axe=1, n=40, densite=.9, **INOX)
    for y in (.030, -.172):
        mod.tour(n, s0 + (0, y, 0), [(-.004, w * (1.03 if y > 0 else .93) + .003), (.004, w * (1.03 if y > 0 else .93) + .003)], axe=1, n=40, densite=.5, **INOX)
    o = s0 + (0, -.085, w * .70)
    an = np.radians(24)
    d = np.array([0, -np.sin(an), np.cos(an)])
    for r0, dd in ((.040, True), (.0365, False)):
        t = np.linspace(0, 2 * np.pi, 33)
        g = np.stack([o + d * h + r0 * (np.cos(t)[:, None] * np.array([1.0, 0, 0]) + np.sin(t)[:, None] * np.cross(d, (1.0, 0, 0))) for h in (0, .052)])
        ax = np.stack([np.repeat((o + d * h)[None], 33, 0) for h in (0, .052)])
        if dd:
            mod.nappe(n, g, boucle=True, dehors=ax[:, :1], densite=.8, **INOX)
        else:
            mod.nappe(n, g[::-1], boucle=True, dehors=ax[:, :1], densite=.8, couleur=(.05, .045, .04), rugosite=.8)
            p_ = mod.pieces[-1]
            p_.T, p_.N = p_.T[:, [0, 2, 1]], -p_.N
        bord = g[1]
        if dd:
            lev = bord
        else:
            mod.nappe(n, np.stack([lev, bord]), vers=d, densite=.6, **INOX)
    mod.tour(n, o + d * .006, [(0, .0365), (0, .0003)], axe=2, n=30, densite=.5, couleur=(.02, .018, .016), rugosite=.9)
    for s in (-1, 1):
        p = s0 + (s * w * .9, .01, .03)
        e = np.array([s * (float(F.demi_largeur(np.array(p[1]), np.array(p[2] + .04))) - .016), p[1], p[2] + .04])
        mod.tube(n, [p, e], .005, n=8, densite=.4, **INOX)
    # Plancher gris derrière le silencieux, sous la pale couchée (photo 002).
    y = np.linspace(ys - .235, B.y1 + .012, 16)
    z = piv[2] + .080 - (piv[1] - y) * np.tan(np.radians(11)) - .062
    w = np.minimum(F.demi_largeur(y, z) - .010, .40)
    mod.nappe(n, np.stack([np.stack([k * w, y, z], -1) for k in np.linspace(-1, 1, 5)], 1), "Mat_Body", vers=(0, 0, 1), densite=.5, couleur=(.36, .37, .38), rugosite=.5)
    # Biellettes de reprise le long des flancs, rotules et brides ; caisson d'admission ; durites.
    for s in (-1, 1):
        y = np.array([piv[1] - .05, piv[1] - .30, piv[1] - .62, piv[1] - .84])
        x = s * (B.hw(y) - .020)
        z = F.z_dessus(y, x) - .050
        P_ = np.stack([x, y, z], -1)
        mod.tube(n, P_, .0055, n=10, densite=.5, couleur=(.70, .70, .69), rugosite=.35, metal=.4)
        for q in P_:
            mod.tour(n, q, [(-.011, .0005), (-.011, .0095), (.011, .0095), (.011, .0005)], axe=1, n=12, densite=.4, **INOX)
            f = float(F.demi_largeur(np.array(q[1]), np.array(q[2] - .035))) - .008
            mod.tube(n, [q, (s * f, q[1], q[2] - .035)], .0038, n=8, densite=.4, **INOX)
        mod.tube(n, [c + (s * .070, .02, .040), c + (s * .092, .10, .060), (s * .095, piv[1] - .16, piv[2] - .125), (s * .085, piv[1] - .05, piv[2] - .085)], .0065, n=10, densite=.5, **NOIR)
    mod.pave(n, c + (-.020, -.015, .098), (.085, .110, .030), densite=.5, couleur=(.30, .31, .32), rugosite=.45, metal=.6)
    for dx, dy in ((-.034, -.045), (.034, -.045), (-.034, .045), (.034, .045)):
        mod.tour(n, c + (-.020 + dx, -.015 + dy, .113), [(0, .0045), (.003, .0045), (.003, .0003)], axe=2, n=6, densite=.4, **INOX)
    # Supports de l'axe du mât.
    for s in (-1, 1):
        w_ = float(B.hw(piv[1])) - .006
        mod.pave(n, (s * .5 * (.112 + w_), piv[1], piv[2] - .012), (w_ - .112, .050, .060), densite=.4, **CARBONE)
        mod.pave(n, (s * .108, piv[1], piv[2] - .010), (.008, .060, .070), densite=.5, **INOX)


def prise_air(mod, piv, seq):
    """Prise d'air : tube noir et filtre conique plissé ; elle se dresse derrière le mât, à droite."""
    nom = "engine_intake"
    p = np.array([.112, piv[1] - .125, piv[2] - .100])
    haut = p + np.array([.004, -.055, .435])
    v = haut - p
    d = v / np.linalg.norm(v)
    couche = np.array([-.012, -1.0, -.115])
    ax = np.cross(couche / np.linalg.norm(couche), d)
    ax /= np.linalg.norm(ax)
    course = np.degrees(np.arccos(np.clip(d @ (couche / np.linalg.norm(couche)), -1, 1)))
    f = _phi(*seq, 1.0)
    mod.mobile(nom, p, ax, course, "sortie_moteur", courbe=_courbe(f, 1.0))
    R = tourner(ax, -np.radians(course))  # la forme est donnée sortie : on la range
    pose = lambda Q: (np.asarray(Q, float) - p) @ R.T + p
    mod.tube(nom, pose([p, p + v * .15, p + v * .45, p + v * .74]), [.017, .020, .0205, .021], n=16, densite=.7, **NOIR)
    mod.tube(nom, pose([p + v * .715, p + v * .745]), .0245, n=18, densite=.5, **INOX)
    # Filtre plissé.
    t = np.linspace(0, 2 * np.pi, 97)
    u = np.cross(d, (1.0, 0, 0))
    u /= np.linalg.norm(u)
    w = np.cross(d, u)
    g = []
    for h, r in ((.75, .0375), (.97, .0315)):
        rr = r - .0034 * (np.arange(97) % 4 >= 2)
        g.append(p + v * h + rr[:, None] * (np.cos(t)[:, None] * u + np.sin(t)[:, None] * w))
    c = np.stack([np.repeat((p + v * h)[None], 97, 0) for h in (.75, .97)])
    mod.nappe(nom, np.stack([pose(k) for k in g]), boucle=True, lisse_n=False, dehors=np.stack([pose(k) for k in c])[:, :1], densite=1.2, couleur=(.105, .026, .030), rugosite=.85)
    for h0, h1, r in ((.735, .762, .0395), (.965, 1.0, .0335)):
        mod.tube(nom, pose([p + v * h0, p + v * h1]), r, n=26, densite=.6, **NOIR)
    # Rotule fixe.
    mod.tour("engine_block", p, [(-.012, .0005), (-.012, .024), (.012, .024), (.012, .0005)], axe=0, n=20, densite=.5, **NOIR)


def verin(mod, piv, course, phi, B_, r=.135, x=.0):
    """Vérin électrique à vis : le corps pivote sur son attache, la tige suit le mât."""
    A = piv[1:]
    C0 = A + r * np.array([np.cos(phi(0) + np.pi / 2), np.sin(phi(0) + np.pi / 2)])
    v = np.linspace(0, 1, 161)
    C = np.array([A + r * np.array([np.cos(phi(k) + np.pi / 2), np.sin(phi(k) + np.pi / 2)]) for k in v])
    b = np.unwrap(np.arctan2(C[:, 1] - B_[1], C[:, 0] - B_[0]))
    l = np.hypot(*(C - B_).T)
    rel = b - np.array([phi(k) for k in v])
    out = {}
    for n, q in (("corps", b), ("tige", rel)):
        q = q - q[0]
        m = q[np.abs(q).argmax()]
        out[n] = (np.degrees(m), simplifie(v, q / m, 2e-3))
    P = lambda q, dx=0.0: np.array([x + dx, q[0], q[1]])
    u = np.array([np.cos(b[0]), np.sin(b[0])])
    c = mod.mobile("engine_jack", P(B_), (1, 0, 0), out["corps"][0], "sortie_moteur", courbe=out["corps"][1])
    t = mod.mobile("engine_jack_rod", P(C0), (1, 0, 0), out["tige"][0], "sortie_moteur", courbe=out["tige"][1], parent="engine_mast")
    lc = l.min() - .035
    mod.tube(c, [P(B_), P(B_ + u * lc)], .0125, n=18, densite=.6, **NOIR)
    mod.tube(c, [P(B_ + u * (lc - .012)), P(B_ + u * (lc + .004))], .0150, n=18, densite=.5, **INOX)
    lt = l.max() - lc + .05
    mod.tube(t, [P(C0), P(C0 - u * lt)], .0070, n=12, densite=.5, **INOX)
    mod.tour(t, P(C0), [(-.012, .0005), (-.012, .014), (.012, .014), (.012, .0005)], axe=0, n=18, densite=.5, **INOX)
    for d in (-.019, .019):  # chape du mât
        mod.tube("engine_mast", [P(A, d), P(C0, d)], [.012, .010], n=12, densite=.5, **INOX)
    mod.tube("engine_mast", [P(C0, -.024), P(C0, .024)], .0055, n=12, densite=.4, **INOX)
    mod.tour("engine_block", P(B_), [(-.026, .0005), (-.026, .012), (.026, .012), (.026, .0005)], axe=0, n=16, densite=.4, **INOX)
    return l


def moteur(mod, F, M):
    """Tout l'ensemble, rentré (commande 0). M : y0, y1, h0, h1 de la baie ; pivot (y, z) ; L ; avant ; couche (degrés sous l'horizontale)."""
    B = Baie(F, M["y0"], M["y1"], M["h0"], M["h1"])
    coffre(mod, B)
    trappes(mod, B)
    piv = np.array([0, *M["pivot"]], float)
    course = 90 + M["couche"]
    seq = (.20, .92)
    n0 = len(mod.pieces)
    avant_noeuds = set(mod.noeuds)
    mat_helice(mod, piv, M["L"], M["avant"], seq)
    # Le mât est dessiné dressé ; on le couche dans la baie avec tout ce qu'il porte.
    R = tourner((1, 0, 0), np.radians(course))
    for p in mod.pieces[n0:]:
        p.P, p.N = (p.P - piv) @ R.T + piv, p.N @ R.T
    for n in set(mod.noeuds) - avant_noeuds:
        d = mod.noeuds[n]
        d["pivot"] = R @ (d["pivot"] - piv) + piv
        a = d["extras"]["axe"]
        a = R @ np.array([a[0], -a[2], a[1]])
        d["extras"]["axe"] = [round(float(q), 6) + 0.0 for q in (a[0], a[2], -a[1])]
    f = _phi(*seq, -np.radians(course))
    mod.mobile("engine_mast", piv, (1, 0, 0), -course, "sortie_moteur", courbe=_courbe(f, -np.radians(course)))
    phi = lambda v: np.radians(course) + f(v)  # angle du mât depuis la verticale (vers l'arrière)
    l = verin(mod, piv, course, phi, np.array(M["verin"]), x=M.get("x_verin", .0))
    bloc(mod, B, piv)
    prise_air(mod, piv, (.24, .96))
    # Rien ne doit dépasser de la coque, rentré : distance à la peau, comptée vers l'intérieur.
    marge = {}
    for p in mod.pieces[n0:]:
        q = p.P[(p.P[:, 1] < B.y0) & (p.P[:, 1] > B.y1)]
        if len(q):
            haut, bas = F.lignes(q[:, 1])[:2]
            zz = np.clip(q[:, 2], bas + 1e-3, haut - 1e-3)
            m = np.minimum(F.demi_largeur(q[:, 1], zz) - np.abs(q[:, 0]), np.minimum(haut - q[:, 2], q[:, 2] - bas))
            marge[p.noeud] = min(marge.get(p.noeud, 9), float(m.min()))
    print("  marges sous la coque (mm) :", {k: round(v * 1000) for k, v in marge.items()})
    print(f"  moteur : mat bascule de {course:.0f} deg, verin {l.min():.3f} a {l.max():.3f} m")
    return B
