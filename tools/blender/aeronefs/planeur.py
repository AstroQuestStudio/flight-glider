"""Assemblage d'un planeur à partir de sa fiche (types_planeurs.py)."""

from __future__ import annotations

import numpy as np

import cabine as cab
from exterieur import geometrie_train, goutte, puits, roue, sabot_saumon, train
from formes import Contour, Fuselage, Gouverne, Peau, Voilure, batir_gouverne, batir_voilure, conge, ligne, pas
from noyau import Modele, adouci, lineaire, lisse, marche, profil, profil_symetrique
from mecanique import tourner
from moteur import Baie, moteur
from peinture import bruit, dedans, marque, trait


# ------------------------------------------------------------------------------------------------ voilure


def epine(demi, diedre, bout):
    """Épine de l'aile : diedre(x) = pente (rad) de la partie plane ; bout = [(longueur, angle final rad)...]
    après la partie plane. Renvoie x(s), z(s), dévers(s), s où commence le bout, s total ; x(s_total) = demi."""

    def trace(plat):
        s = [np.linspace(0, plat, 300)]
        a = [diedre(s[0])]
        a0, s0 = float(diedre(np.array([plat]))[0]), plat
        for l, af in bout:
            t = np.linspace(0, 1, 40)[1:]
            s.append(s0 + l * t)
            a.append(a0 + (af - a0) * t)
            s0, a0 = s0 + l, af
        s, a = np.concatenate(s), np.concatenate(a)
        ds = np.diff(s)
        am = 0.5 * (a[1:] + a[:-1])
        x = np.concatenate([[0], np.cumsum(np.cos(am) * ds)])
        z = np.concatenate([[0], np.cumsum(np.sin(am) * ds)])
        return s, a, x, z

    lo, hi = demi * 0.8, demi * 1.02
    for _ in range(50):
        m = 0.5 * (lo + hi)
        if trace(m)[2].max() < demi:
            lo = m
        else:
            hi = m
    s, a, x, z = trace(m)
    return lineaire(s, x), lineaire(s, z), lineaire(s, a), m, s[-1]


def bout_arrondi(s_max, r):
    """Facteur qui referme en ellipse les r derniers mètres."""
    return lambda s: np.sqrt(np.clip(1 - np.clip((np.asarray(s, float) - (s_max - r)) / r, 0, 1) ** 2, 0, 1))


def aile(mod, F, W):
    z0 = W["z"]
    x, z, dev, s_plat, s_max = epine(W["demi"], W["diedre"], W["bout"])
    st = np.array(W["plan"], float)
    ba, co = adouci(st[:, 0], st[:, 1], W.get("rayon_cassure", 0.12)), adouci(st[:, 0], st[:, 2], W.get("rayon_cassure", 0.12))
    fin = bout_arrondi(s_max, W.get("arrondi", 0.05))
    corde = lambda s: co(s) * (0.35 + 0.65 * fin(s))
    b_a = lambda s: ba(s) - co(s) * 0.65 * (1 - fin(s)) * W.get("arrondi_ba", 0.45)
    profils = [(s, profil(n, e)) for s, n, e in W["profils"]]


    V = Voilure(s_max, x, lambda s: z0 + z(s), dev, b_a, corde, profils, lambda s: np.maximum(fin(s), 0.02),
                vrillage=W.get("vrillage"))
    W["V"], W["s_max"], W["s_plat"] = V, s_max, s_plat
    ch = W["charniere"]
    a0, a1 = W["aileron"]
    v0 = W.get("volet")
    f0, f1, fc, fl = W["aerofrein"]  # début, fin, position x/c, largeur (m)
    fa, fb = lambda s: fc - 0.5 * fl / corde(s), lambda s: fc + 0.5 * fl / corde(s)
    # La fente est droite : ses bords sont des droites entre ses deux extrémités.
    y0, y1 = b_a(np.array([f0, f1])) - fc * corde(np.array([f0, f1]))
    yf = lambda s: y0 + (y1 - y0) * (np.asarray(s) - f0) / (f1 - f0)
    xf = lambda s: (b_a(s) - yf(s)) / corde(s)
    s_c = lambda s: np.clip(s, f0 - .05, f1 + .05)
    fa = lambda s: xf(s_c(s)) - 0.5 * fl / corde(s_c(s))
    fb = lambda s: xf(s_c(s)) + 0.5 * fl / corde(s_c(s))
    xr = float(F.lignes(np.array(b_a(np.array([0.3]))[0] - 0.4 * corde(np.array([0.3]))[0]))[2])
    blocs = [(xr * 0.80, xr + 0.12, 15), (xr + 0.12, f0, 9), (f0, f1, 9), (f1, a0 if not v0 else v0[1], 9)]
    if v0:
        blocs = [(xr * 0.80, v0[0], 12), (v0[0], v0[0] + 0.14, 5), (v0[0] + 0.14, f0, 8), (f0, f1, 9), (f1, v0[1], 8),
                 (v0[1], a0, 2)]
    blocs += [(a0, a1, 22), (a1, s_plat, 4)]
    n_b = W.get("n_bout", 16)
    t = np.linspace(0, 1, n_b)
    fin_s = s_plat + (s_max - s_plat) * (1 - (1 - t) ** 1.6)
    # Coude d'une ailette : une rangée tous les 6° de courbure, pour qu'aucune facette ne se voie.
    coude, s0, a0_ = [], s_plat, float(dev(np.array([s_plat]))[0])
    for l, af in W["bout"]:
        k = int(np.ceil(abs(af - a0_) / np.radians(6)))
        if k > 1:
            coude.extend(np.linspace(s0, min(s0 + l, s_max), k + 1))
        s0, a0_ = s0 + l, af
    r = np.unique(np.concatenate([pas(*blocs), fin_s, coude, [k for k in W.get("rangees", [])]]))
    r = r[np.concatenate([[True], np.diff(r) > 1e-4])]
    trim_s = W.get("trim_s", 1e9)
    if trim_s < s_max:
        r = np.unique(np.append(r, trim_s))
    mat = lambda s: "Mat_Trim" if s > trim_s else "Mat_Body"

    def garde(s, face, z):
        if face == "h" and z == 1 and f0 < s < f1:
            return False
        der = 3 if face == "h" else 1
        if z == der and (a0 < s < a1 or (v0 and v0[0] < s < v0[1])):
            return False
        return True

    # Gouvernes : débattements (degrés) = aileron (haut, bas), volet (négatif, positif) ; l'aileron suit le volet en partie.
    ah, ab = W.get("deb_aileron", (22, 12))
    vn, vp = W.get("deb_volet", (0, 0))
    sn, sp_ = W.get("suivi_aileron", (0, 0))  # part du volet reprise par l'aileron, en degrés
    G = {}
    if v0:
        G["flap"] = Gouverne(V, v0[0], v0[1], ch, vn, vp, "h", bout=.0025)
    G["aileron"] = Gouverne(V, a0, a1, ch, ah + sn, ab + sp_, "h", bout=.0025)
    joint = bool(v0) and abs(v0[1] - a0) < 1e-6

    def coupe(f):
        def g(s):
            s = np.asarray(s, float)
            A = G["aileron"]
            out = A.coupe(np.clip(s, a0, a1), f) - A.ch(np.clip(s, a0, a1)) + ch(s)
            m = (s >= a0) & (s <= a1)
            out[m] = A.coupe(s[m], f)
            if v0:
                B = G["flap"]
                q = np.clip(s, *v0)
                d = B.coupe(q, f) - B.ch(q) + ch(s)
                m = (s >= v0[0]) & (s <= v0[1])
                d[m] = B.coupe(s[m], f)
                out = np.where(s < .5 * (v0[1] + a0) - 1e-9, d, np.minimum(out, d) if joint else out)
            return out
        return g

    def charn(s):
        s = np.asarray(s, float)
        out = ch(s)
        for g in G.values():
            m = (s >= g.s0) & (s <= g.s1)
            out = np.where(m, g.ch(np.clip(s, g.s0, g.s1)), out)
        return out

    W["ch_vrai"] = charn
    for cote, tag in ((1, "R"), (-1, "L")):
        U = V if cote > 0 else V.miroir()
        batir_voilure(mod, U, f"wing{tag}", r, [fa, fb, coupe("h")], [coupe("b")], garde, W.get("n_col", (14, 9)), mat,
                      coutures=(W["coutures"] if "coutures" in W else (a0,)), tag="aile", W=W)
        conge(mod, U, F, f"wing{tag}", W.get("conge", 0.075), (xr * 0.55, xr + 0.25))
        batir_gouverne(mod, G["aileron"], f"aileron{tag}", n_s=20, fixe=f"wing{tag}", tag="aile", W=W, mat=mat, V=U,
                       rangees_sup=[k for k in (trim_s,) if a0 < k < a1], nervures=(not joint, True))
        mir = np.array([cote, 1.0, 1.0])
        # Axe de rotation « bord de fuite vers le bas », même geste des deux côtés.
        bas = lambda g: g.axe * mir * cote
        A = G["aileron"]
        par = None
        if v0:
            B = G["flap"]
            batir_gouverne(mod, B, f"flap{tag}", n_s=22, fixe=f"wing{tag}", tag="aile", W=W, V=U, nervures=(True, not joint))
            mod.mobile(f"flap{tag}", B.P0 * mir, bas(B), vp, "volets", courbe=[(-1, -vn / vp), (0, 0), (1, 1)])
            if sp_ or sn:
                par = mod.mobile(f"flaperon{tag}", A.P0 * mir, bas(A), max(sp_, sn), "volets",
                                 courbe=[(-1, -sn / max(sp_, sn)), (0, 0)] + W.get("suivi_courbe", [(1, sp_ / max(sp_, sn))]))
        if cote > 0:
            mod.mobile("aileronR", A.P0 * mir, -bas(A), ah, "aileron_d", courbe=[(-1, -ab / ah), (0, 0), (1, 1)], parent=par)
        else:
            mod.mobile("aileronL", A.P0 * mir, bas(A), ah, "aileron_g", courbe=[(-1, -1), (0, 0), (1, ab / ah)], parent=par)
        aerofrein(mod, U, tag, f0, f1, fa, fb, W)
        # Commandes sous l'aile : carénage en goutte, moitié avant sur l'aile, moitié arrière sur la gouverne.
        for sp, long in W.get("carenages", [(0.5 * (a0 + a1), 0.16)]):
            n, g = ("aileron", G["aileron"]) if sp >= a0 else ("flap", G.get("flap"))
            if g is not None and g.s0 < sp < g.s1:
                goutte(mod, U, f"wing{tag}", f"{n}{tag}", sp, g, long)
        if W.get("roulette_saumon"):
            sp = s_max - W["roulette_saumon"]
            p = ligne(U, np.array([sp]), 0.42, "b")[0]
            n = f"wheel_tip{tag}"
            roue(mod, n, p + (0, 0, -.012), .036, .022, n=26)
            sabot_saumon(mod, U, f"wing{tag}", p + (0, 0, -.012), .036, .022)


def aerofrein(mod, U, tag, f0, f1, fa, fb, W):
    """Aérofrein Schempp-Hirth d'extrados : lame(s) d'aluminium montée(s) en parallélogramme sur des bras qui pivotent dans le caisson,
    couvercle affleurant porté par la lame haute. W["etages"] = 2 : seconde lame, accrochée à mi-bras, qui sort derrière la première."""
    aile_, cote, etages = f"wing{tag}", U.cote, W.get("etages", 1)
    s = np.linspace(f0, f1, 14)
    A, B = ligne(U, s, fa, "h"), ligne(U, s, fb, "h")
    ep = np.linalg.norm(.5 * (A + B) - .5 * (ligne(U, s, fa, "b") + ligne(U, s, fb, "b")), axis=1).min()
    prof = min(W["prof_frein"], ep - .009)
    # Repère de la fente : e vers le saumon, w vers l'avant, u vers le haut.
    m0, m1 = .5 * (A[0] + B[0]), .5 * (A[-1] + B[-1])
    long = np.linalg.norm(m1 - m0)
    e = (m1 - m0) / long
    w = np.array([0, 1.0, 0]) - e * e[1]
    w /= np.linalg.norm(w)
    u = np.cross(w, e)
    if u[2] < 0:
        u = -u
    X = lambda a, b, c: m0 + np.multiply.outer(np.asarray(a, float), e) + np.multiply.outer(np.asarray(b, float), w) + np.multiply.outer(
        np.asarray(c, float), u)
    peint = dict(tag="gorge")
    bas = -u
    mod.nappe(aile_, np.stack([A, A + bas * prof], 1), "Mat_Body", vers=(0, -1, 0), densite=0.35, **peint)
    mod.nappe(aile_, np.stack([B, B + bas * prof], 1), "Mat_Body", vers=(0, 1, 0), densite=0.35, **peint)
    mod.nappe(aile_, np.stack([A + bas * prof, B + bas * prof], 1), "Mat_Body", vers=(0, 0, 1), densite=0.3, **peint)
    for i, v in ((0, cote), (-1, -cote)):
        G = np.stack([np.stack([A[i], B[i]]), np.stack([A[i], B[i]]) + bas * prof])
        mod.nappe(aile_, G, "Mat_Body", vers=(v, 0, 0), densite=0.35, **peint)
    # -- cinématique : hauteurs comptées depuis la peau, le long de u
    h = prof - .008  # hauteur de lame
    z_axe = -prof * .52
    q0 = -h + .012  # articulation basse de la lame haute, rentrée
    if etages == 1:
        q1 = q0 + h - .010
        L = max(.105, 1.25 * (q1 - z_axe), 1.25 * (z_axe - q0))
    else:
        # La lame basse est articulée à mi-bras : elle monte de moitié et son pied reste dans la fente.
        bas_fin = q0 + 2 * (h - .012)
        q1 = bas_fin
        L = 1.12 * (q1 - z_axe)
    t0, t1 = np.arcsin((q0 - z_axe) / L), np.arcsin((q1 - z_axe) / L)
    x = lambda t: L * np.cos(t)
    course = np.degrees(t1 - t0)
    # Sens : rotation positive autour de `ax` = le bras se lève.
    ax = np.cross(e, u)
    glisse = L * (1 - np.cos(max(abs(t0), abs(np.arcsin(np.clip((q0 + h - z_axe) / L, -1, 1))))))
    noms_bras = []
    n_bras = 3 if long > 1.35 else 2
    marge = L + .045
    pieds = np.linspace(.05, long - marge - .02, n_bras)
    alu = dict(couleur=(0.72, 0.73, 0.74), rugosite=0.38, metal=0.9)
    acier = dict(couleur=(0.52, 0.53, 0.55), rugosite=0.40, metal=0.9)
    # Dans la largeur de la fente : lame basse en arrière, bras au milieu, lame haute en avant.
    fl = np.linalg.norm(A[0] - B[0])
    wh, wb = fl * .20, -fl * .20
    for k, xp in enumerate(pieds):
        nb = f"airbrake_arm{tag}{k + 1}"
        P = X(xp, 0, z_axe)
        mod.mobile(nb, P, ax, course, "aerofreins")
        noms_bras.append(nb)
        d = np.cos(t0) * e + np.sin(t0) * u
        n = np.cross(w, d)
        larg = np.array([.008, .0095, .0085, .008, .0075])
        lg = np.array([-.010, 0, .5 * L, L, L + .008])
        for sg in (1, -1):
            c = [P + d * a + n * b * sg2 + w * sg * .002 for a, b, sg2 in [(lg[i], larg[i], 1) for i in range(5)] + [(lg[i], larg[i], -1) for i in range(4, -1, -1)]]
            mod.plaque(nb, c, .0015, "Mat_Body", densite=.5, normale=w * sg, **acier)
        for a, r in ((0, .0045), (L, .0040)) + (((.5 * L, .0040),) if etages == 2 else ()):
            q = P + d * a
            fin = wh if a == L else (wb if a else fl * .30)
            mod.tube(nb, [q - w * (fl * .30 if a == 0 else .004 * np.sign(fin)), q + w * fin], r, "Mat_Body", n=8, densite=.3, **acier)
        # Chape vissée au fond du caisson.
        for sg in (1, -1):
            mod.pave(aile_, X(xp, sg * (.0055), .5 * (z_axe - prof) + .004), (.020, .0018, prof + z_axe + .008), "Mat_Body",
                     R=np.stack([e, w, u], 1), densite=.25, **acier)
    # -- couvercle : suit le profil, jeu de 1,5 mm
    sj = np.linspace(f0 + 0.0025, f1 - 0.0025, 14)
    n = 5
    k = np.linspace(0, 1, n)
    j = 0.0015 / U.corde(sj)
    xc = (fa(sj) + j)[:, None] * (1 - k) + (fb(sj) - j)[:, None] * k
    Q = np.stack([np.repeat(sj[:, None], n, 1), np.sqrt(xc)], -1).reshape(-1, 2)
    P, N = U.S(Q).reshape(14, n, 3), U.N(Q).reshape(14, n, 3)
    noeud = f"speedbrake{tag}"
    dessus = P + N * 0.0003
    aux = np.zeros((14 * n, 4))
    aux[:, 0], aux[:, 1], aux[:, 2] = Q[:, 0], Q[:, 1], cote
    mod.nappe(noeud, dessus, "Mat_Body", vers=(0, 0, 1), densite=1.0, tag="couvercle", aux=aux)
    dessous = P - N * 0.0035
    mod.nappe(noeud, dessous, "Mat_Body", vers=(0, 0, -1), densite=0.3, couleur=(.45, .45, .45))
    for l in (0, n - 1):
        mod.nappe(noeud, np.stack([dessus[:, l], dessous[:, l]], 1), "Mat_Body", vers=(0, 1 if l == 0 else -1, 0), densite=0.3)
    for l, v in ((0, -cote), (13, cote)):
        mod.nappe(noeud, np.stack([dessus[l], dessous[l]], 1), "Mat_Body", vers=(v, 0, 0), densite=0.3)

    def lame(nom, xa, xb, wl, haut, bas_, porte):
        """Tôle verticale raidie : deux faces percées (perçages peints), pied plié, tranches."""
        a = np.linspace(xa, xb, 14)
        if porte:  # sous le couvercle : suit sa face intérieure
            pt = .5 * (dessous[:, 1] + dessous[:, 3])
            z = np.interp(a, (pt - m0) @ e, (pt - m0) @ u) + .0005
        else:
            z = np.full(14, haut)
        ax_ = np.zeros((14, 2, 4))
        ax_[..., 0] = a[:, None]
        ax_[:, 1, 1] = z - bas_
        T, B_ = X(a, wl, z), X(a, wl, np.full(14, bas_))
        for sg in (1, -1):
            mod.nappe(nom, np.stack([T + w * sg * .0011, B_ + w * sg * .0011], 1), "Mat_Body", vers=(0, sg, 0), densite=0.9, tag="lame", aux=ax_,
                      h=h, xa=xa, xb=xb, **alu)
        for g, v in ((np.stack([T[[0, 0]] + np.array([[1], [-1]]) * w * .0011, B_[[0, 0]] + np.array([[1], [-1]]) * w * .0011], 1), -e),
                     (np.stack([T[[-1, -1]] + np.array([[1], [-1]]) * w * .0011, B_[[-1, -1]] + np.array([[1], [-1]]) * w * .0011], 1), e)):
            mod.nappe(nom, g, "Mat_Body", vers=v, densite=.3, **alu)
        # Pied plié et cornière haute (sur le couvercle).
        sens_ = -np.sign(wl)
        for zz, lp in ((np.full(14, bas_), .007),) + (((z, .012),) if porte else ((np.full(14, haut), .006),)):
            for d_, v in ((.0008, u), (-.0008, -u)):
                g = np.stack([X(a, wl, zz + d_), X(a, wl + sens_ * lp, zz + d_)], 1)
                mod.nappe(nom, g, "Mat_Body", vers=v, densite=.3, **alu)

    # -- lame haute : enfant du premier bras, contre-rotation égale (parallélogramme : elle reste parallèle à elle-même)
    pin = X(pieds[0], 0, z_axe) + (np.cos(t0) * e + np.sin(t0) * u) * L
    mod.mobile(noeud, pin, -ax, course, "aerofreins", parent=noms_bras[0])
    recul = glisse + .006
    lame(noeud, .006 + recul, long - .006, wh, 0, -h, True)
    if etages == 2:
        nb2 = f"airbrake_low{tag}"
        pin2 = X(pieds[0], 0, z_axe) + (np.cos(t0) * e + np.sin(t0) * u) * L * .5
        mod.mobile(nb2, pin2, -ax, course, "aerofreins", parent=noms_bras[0])
        rec = .5 * L * (np.cos(t0) - np.cos(t1)) + .008
        lame(nb2, .006 + rec, long - .010, wb, -.006, -h, False)
    W["course_frein"] = float(q1 - q0)
    if cote > 0:
        print(f"  aerofrein : caisson {prof * 1000:.0f} mm, lame {h * 1000:.0f} mm x {etages}, bras {L * 1000:.0f} mm, "
              f"{np.degrees(t0):.0f} a {np.degrees(t1):.0f} deg, sortie {(q1 - q0) * 1000:.0f} mm")


# ------------------------------------------------------------------------------------------------ roues


# ------------------------------------------------------------------------------------------------ construction


def construire(S):
    """S : fiche du type (voir types_planeurs.py). Renvoie le modèle, la peinture et le décalage d'origine."""
    mod = Modele(S["nom"])
    F = Fuselage(S["fuselage"], n=S.get("n_fus", 12))
    S["F"] = F
    contours = [Contour(F, c) for c in S["verrieres"]]
    # -- peau du fuselage
    q_fin = F.q_fin
    q = np.linspace(0, q_fin, S.get("n_q", 132))
    pe = Peau(F, q, np.linspace(-np.pi, np.pi, S.get("n_th", 73)))
    cadre = S.get("cadre", 0.024)
    for i, c in enumerate(contours):
        pe.coupe(c, f"cadre{i}")
        pe.coupe(lambda y, th, c=c: c(y, th) - cadre, f"verre{i}", (f"cadre{i}",))
    T = S.get("train")
    ouvertures = list(S.get("ouvertures", []))
    if T:
        g = geometrie_train(F, T)
        S["logement"] = (T["y0"], T["y1"], T["hw"], max(g["haut"] - g["zb"], .10))
        ouvertures.append(S["logement"])
        print(f"  train : fourche {g['L'] * 1000:.0f} mm, course {np.degrees(g['course']):.0f} deg, logement {S['logement'][3] * 1000:.0f} mm")
    for o in ouvertures:
        ch = puits(mod, F, *o)
        pe.coupe(lambda y, th: ch(F, y, th), "vide")
    if S.get("moteur"):
        m = S["moteur"]
        baie = Baie(F, m["y0"], m["y1"], m["h0"], m["h1"])
        pe.coupe(lambda y, th: baie.champ(F, y, th), "vide")
    for b in S.get("bandes", []):
        pe.coupe(lambda y, th, b=b: b(F, y, th), "bande")
    ys = S["couture"]
    pe.coupe(lambda y, th: ys - y, "peau_ar", ("peau",))
    pe.coupe(lambda y, th: ys - y, "bande_ar", ("bande",))
    for groupe in (("peau", "bande"), ("peau_ar", "bande_ar")):
        T = pe.T[np.isin(pe.zone, groupe)]
        zz = pe.zone[np.isin(pe.zone, groupe)]
        from noyau import compacte

        T, Q = compacte(T, pe.Q)
        P, N = F.S(Q), F.N(Q)
        T = tourne(P, N, T)
        m = np.where(np.char.startswith(zz.astype(str), "bande"), "Mat_Trim", "Mat_Body").astype(object)
        mod.ajoute("fuselage", P, T, N, pe.uv(Q), m, "fuselage", np.hstack([Q, np.zeros((len(Q), 2))]), oriente_auto=False)
    # Culot arrière.
    th = np.linspace(-np.pi, np.pi, 41)
    B = F.S(np.stack([np.full(41, q_fin), th], -1))
    c = B.mean(0) + (0, 0.02, 0)
    mod.nappe("fuselage", np.stack([np.repeat(c[None], 41, 0), B]), "Mat_Body", vers=(0, -1, 0), densite=0.4, tag="gorge")
    # Verrières : cadre peint, tranche et verre dans un nœud dont l'origine est la charnière.
    noms = S.get("noeuds_verriere", ["canopy"])
    for i, (c, nom) in enumerate(zip(contours, noms)):
        cad = nom.replace("canopy", "frame")  # nœud enfant : le moteur rend en verre tout ce qui s'appelle « canopy »
        Q, T, P, N = pe.extrait([f"cadre{i}"])
        mod.ajoute(cad, P + N * 0.0006, tourne(P, N, T), N, pe.uv(Q), S.get("mat_cadre", "Mat_Body"), "cadre", densite=0.8,
                   oriente_auto=False, **S.get("style_cadre", dict(rugosite=0.25)))
        Q, T, P, N = pe.extrait([f"verre{i}"])
        mod.verre.append((nom, P + N * 0.0004, N, tourne(P, N, T)))
        for zone, dedans_ in ((f"verre{i}", True), (f"bord{i}", False)):
            bords = pe.bord([f"verre{i}"]) if dedans_ else pe.bord([f"cadre{i}", f"verre{i}"])
            for bcl in bords[:1]:
                b = pe.Q[bcl + bcl[:1]]
                p, n = F.S(b), F.N(b)
                k = 0.012
                mod.nappe(cad, np.stack([p, p - n * k]), S.get("mat_cadre", "Mat_Body"), densite=0.3, couleur=(0.72, 0.72, 0.71), rugosite=0.5)
                G = mod.pieces[-1]
                d = (G.N * (G.P - G.P.mean(0))).sum(1).mean()
                if (d > 0) == dedans_:
                    G.T, G.N = G.T[:, [0, 2, 1]], -G.N
        # Feuillure du fuselage sous le cadre.
        for bcl in pe.bord([f"cadre{i}", f"verre{i}"])[:1]:
            b = pe.Q[bcl + bcl[:1]]
            p, n = F.S(b), F.N(b)
            mod.nappe("fuselage", np.stack([p, p - n * 0.016]), "Mat_Body", densite=0.3, tag="gorge")
            G = mod.pieces[-1]
            if (G.N * (G.P - G.P.mean(0))).sum(1).mean() > 0:
                G.T, G.N = G.T[:, [0, 2, 1]], -G.N
    for nom, (piv, axe, course) in S.get("charnieres", {}).items():
        mod.mobile(nom, piv, axe, course, "verriere_arriere" if nom.endswith("rear") else "verriere")
        for enfant in (nom.replace("canopy", "frame"), nom.replace("canopy", "cockpit_tub_canopy")):
            mod.noeuds[enfant] = dict(pivot=np.asarray(piv, float), parent=nom)
    # -- poste
    cs = S["poste"]
    if "detail" in cs:
        cs["detail"](mod, F)
    else:
        cab.coque_interieure(mod, F, contours, *cs["coque"], z_plancher=cs.get("plancher"), marge=cadre)
        for y, v in cs["cloisons"]:
            cab.cloison(mod, F, y, v)
        for p in cs["planches"]:
            cab.planche(mod, *p)
        for c in cs["casquettes"]:
            cab.casquette(mod, F, *c)
    for k in cs["pilotes"]:
        if "detail" not in cs:
            cab.baquet(mod, k["h"], haut=k.get("haut", 1.0), larg=k.get("larg", 0.225), couleur=k.get("tissu", cab.TISSU))
            cab.commandes(mod, k["h"], k.get("train", False), k.get("volets", False))
        cab.pilote(mod, k["h"], k.get("ech", 1.0), k.get("nom", "pilot"), k.get("chemise", (0.35, 0.04, 0.04)),
                   k.get("densite", 0.5), noeud=k.get("noeud", "cockpit_tub_pilot"), incl=k.get("incl", 0.0), F=F, y_max=k.get("y_max", 9.0))
    cs.get("extra", lambda *_: None)(mod, F)
    # -- ailes
    aile(mod, F, S["aile"])
    # -- dérive
    empennage(mod, F, S)
    if S.get("train"):
        train(mod, F, S["train"])
    if S.get("moteur"):
        moteur(mod, F, S["moteur"])
    S.get("extra", lambda *_: None)(mod, F, S)
    # Origine : centre de gravité.
    o = np.asarray(S["origine"], float)
    for p in mod.pieces:
        p.P = p.P - o
        if p.tag == "pneu":
            p.style["cx"] -= o[0]
    yv = np.concatenate([[q[0] for q in c] for c in S["verrieres"]])
    mod.habitacle = (yv.min() - o[1] - 0.15, yv.max() - o[1] + 0.35)
    for v in mod.noeuds.values():
        v["pivot"] = v["pivot"] - o
    mod.verre = [(n, P - o, N, T) for n, P, N, T in mod.verre]
    return mod


def tourne(P, N, T):
    f = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    s = np.einsum("ij,ij->i", f, N[T].sum(1)) < 0
    T = T.copy()
    T[s] = T[s][:, [0, 2, 1]]
    return T


def empennage(mod, F, S):
    D = S["derive"]
    zs, h = D["z0"], D["z1"] - D["z0"]
    st = np.array(D["plan"], float)  # (z, y bord d'attaque, corde)
    rc = D.get("rayon_cassure", 0.03)
    ba, co = adouci(st[:, 0] - zs, st[:, 1], rc), adouci(st[:, 0] - zs, st[:, 2], rc)
    if D.get("ba_lisse"):
        ba = lisse(st[:, 0] - zs, st[:, 1], 5, 1e-5)
        fuite = lineaire(st[:, 0] - zs, st[:, 1] - st[:, 2])
        co = lambda s: ba(s) - fuite(s)
    fin = bout_arrondi(h, D.get("arrondi", 0.03))
    pr = profil_symetrique(D["ep"])
    ep = lambda s: np.interp(s, [0, h], [1, D.get("ep_haut", 1.0)]) * np.maximum(fin(s), 0.02)


    V = Voilure(h, lambda s: 0 * s, lambda s: zs + s, lambda s: 0 * s + np.pi / 2, ba, co, [(0, pr), (h, pr)], ep)
    yh = lineaire([D["charniere"][0][0] - zs, D["charniere"][1][0] - zs], [D["charniere"][0][1], D["charniere"][1][1]])
    ych = lambda s: D["charniere"][0][1] + (np.asarray(s) + zs - D["charniere"][0][0]) * (
        D["charniere"][1][1] - D["charniere"][0][1]) / (D["charniere"][1][0] - D["charniere"][0][0])
    ch = lambda s: np.clip((ba(s) - ych(s)) / co(s), 0.05, 0.98)
    g0, g1 = D["gouverne"][0] - zs, D["gouverne"][1] - zs
    ts = D.get("trim_z", 1e9) - zs
    haut_fin = D.get("z_fixe", D["z1"]) - zs
    blocs = np.unique(np.concatenate([np.linspace(0, haut_fin, 26), np.linspace(0, 0.30, 19), [g0, g1] if g0 > 0 else [g1], [ts] if ts < haut_fin else [],
                                      haut_fin - (haut_fin) * np.linspace(0, .06, 6) ** 1.5 if haut_fin == h else [haut_fin]]))
    blocs = blocs[(blocs >= 0) & (blocs <= haut_fin + 1e-9)]
    blocs = blocs[np.concatenate([[True], np.diff(blocs) > 1e-4])]
    mat = lambda s: "Mat_Trim" if s > ts else "Mat_Body"
    garde = lambda s, f, z: not (z == 1 and s < g1)
    GD = Gouverne(V, max(g0, 0.0), g1, ch, D.get("deb", 30), D.get("deb", 30), "milieu")
    cd = lambda s: GD.coupe(np.clip(s, GD.s0, GD.s1), "h") - GD.ch(np.clip(s, GD.s0, GD.s1)) + ch(s)
    batir_voilure(mod, V, "fin", blocs, [cd], [cd], garde, (12, 7), mat, tag="derive", densite=1.45, D=D)
    conge(mod, V, F, "fin", D.get("conge", 0.06), (0.0, 0.30), dessus=True, xmax=float(cd(np.array([0.06]))[0]) - 0.002, fuite=0.6)
    mr = D.get("mat_gouverne", mat)
    batir_gouverne(mod, GD, "rudder", n_s=22, tag="derive", densite=1.45, D=D, mat=mr,
                   rangees_sup=[ts] if ts < g1 else [], fixe="fin", nervures=("nez", "nez"))
    ax = GD.axe if GD.axe[2] > 0 else -GD.axe
    mod.mobile("rudder", GD.P0, ax, D.get("deb", 30), "direction")
    if haut_fin < h - 1e-6:  # dessus plat de la dérive, sous le plan
        s = np.full(15, haut_fin)
        t = np.sqrt(np.linspace(0, float(cd(np.array([haut_fin]))[0]), 15))
        G = np.stack([V.S(np.stack([s, t], -1)), V.S(np.stack([s, -t], -1))], 1)
        mod.nappe("fin", G, mat(haut_fin), vers=(0, 0, 1), densite=0.4)
    # -- plan horizontal
    E = S["stab"]
    st = np.array(E["plan"], float)
    dm = st[-1, 0]
    fe = bout_arrondi(dm, E.get("arrondi", 0.05))
    ba2, co2 = adouci(st[:, 0], st[:, 1], 0.05), adouci(st[:, 0], st[:, 2], 0.05)
    corde = lambda s: co2(s) * (0.45 + 0.55 * fe(s))
    b2 = lambda s: ba2(s) - co2(s) * 0.55 * (1 - fe(s)) * 0.6
    pe = profil_symetrique(E["ep"])
    H = Voilure(dm, lambda s: s, lambda s: E["z"] + 0 * s, lambda s: 0 * s, b2, corde, [(0, pe), (dm, pe)],
                lambda s: np.maximum(fe(s), 0.02))
    ye = E["charniere"]
    che = lambda s: np.clip((b2(s) - ye) / corde(s), 0.05, 0.97)
    e0, e1 = E["gouverne"]
    eh, eb = E.get("deb", (25, 20))
    GE = Gouverne(H, e0, e1, che, eh, eb, "milieu")
    ce = lambda f: lambda s: GE.coupe(np.clip(s, e0, e1), f) - GE.ch(np.clip(s, e0, e1)) + che(s)
    mod.mobile("elevator", (0, ye, E["z"]), (-1, 0, 0), eh, "profondeur", courbe=[(-1, -eb / eh), (0, 0), (1, 1)])
    t = np.linspace(0, 1, 9)
    r = np.unique(np.concatenate([np.linspace(0, dm - 0.08, 18), [e0, e1], dm - 0.08 * (1 - t) ** 1.7]))
    r = r[np.concatenate([[True], np.diff(r) > 1e-4])]
    for cote, tag in ((1, "R"), (-1, "L")):
        U = H if cote > 0 else H.miroir()
        batir_voilure(mod, U, f"stab{tag}", r, [ce("h")], [ce("b")], lambda s, f, z: not (z == 1 and s < e1), (11, 7), tag="stab", E=E)
        batir_gouverne(mod, GE, "elevator", n_s=16, tag="stab", E=E, fixe=f"stab{tag}", V=U, nervures=("nez", True))
        # Le raccord central laissé libre par la gouverne (échancrure de la direction) reçoit sa propre gorge.
        if e0 > 0.02:
            s = np.linspace(0, e0, 4)
            A, B = ligne(U, s, ce("h"), "h"), ligne(U, s, ce("b"), "b")
            from formes import pont

            mod.nappe(f"stab{tag}", pont(A, B, 0.15, (0, 1, 0)), "Mat_Body", vers=(0, -1, 0), densite=0.4)
    S["_V"], S["_H"], S["_ch"], S["_che"] = V, H, ch, che


# ------------------------------------------------------------------------------------------------ peinture


def peinture_planeur(S):
    """Détails peints communs : joints, rubans, marques, saletés légères. Positions dans le repère de la fiche."""
    o = np.asarray(S["origine"], float)
    W, D, E, F = S["aile"], S["derive"], S["stab"], S["F"]
    V = W["V"]
    encre = (0.035, 0.038, 0.045)
    contours = [Contour(F, c) for c in S["verrieres"]]

    def f(t, p):
        P = t.P + o
        x, y, z = P.T
        ax = np.abs(x)
        if p.tag in ("aile", "couvercle"):
            s, tau, cote = t.A[:, 0], t.A[:, 1], np.sign(t.A[:, 2] + 1e-9)
            xc, c = tau ** 2, V.corde(s)
            haut = tau > 0
            if p.tag == "couvercle":
                return
            for sj in W.get("joints_s", []):
                t.joint(s - sj, 0.0028, 0.0006, 0.45)
            ch = W["ch_vrai"](s)
            a0, a1 = W["aileron"]
            zone = (s > a0) & (s < a1)
            if W.get("volet"):
                zone |= (s > W["volet"][0]) & (s < W["volet"][1])
            if p.noeud.startswith("wing"):
                d = (ch - xc) * c
                t.ruban(np.where(zone, d - 0.011, 9), 0.020)
                t.joint(np.where(zone, d - 0.021, 9), 0.0015, 0.0002, 0.10)
                # Cadre de l'aérofrein : reprise de mastic à peine visible.
            else:
                t.fonce(0.25 * dedans(0.006 - np.abs(xc - ch) * c, t.px))
            zz = W.get("zigzag")
            if zz:
                m = (~haut) & (s > zz[1]) & (s < zz[2])
                t.ruban(np.where(m, (xc - zz[0]) * c + 0.003 * np.abs(((s * 160) % 2) - 1), 9), 0.008, 0.0006)
            # Impacts et moucherons au bord d'attaque ; poussière très légère vers le bord de fuite.
            na = bruit(P, 45, 5) * bruit(P, 9, 6)
            t.fonce(np.where(xc < 0.012, 0.30 * np.clip(na - 0.42, 0, 1) * 4, 0) * 0.35)
            t.r += np.where(xc < 0.02, 0.06, 0)
            for sp, xp in W.get("trous", []):
                t.teinte(dedans(0.004 - np.hypot(s - sp, (xc - xp) * c + 9 * haut), t.px), (0.05, .05, .05), 0.8)
            if W.get("marque") and True:
                tx, sc, xm, hm = W["marque"]
                ok = (~haut) & (cote < 0)
                k = marque(tx, -x, y, hm, sc, float(V.ba(np.array([sc]))[0] - xm * V.corde(np.array([sc]))[0]), t.px)
                t.teinte(np.where(ok, k, 0), encre, 0.3)
        elif p.tag == "lame":
            h = p.style["h"]
            pas_ = min(.055, h * .62)
            u = ((t.A[:, 0] - p.style["xa"]) % pas_) - pas_ / 2
            m = (t.A[:, 0] > p.style["xa"] + .012) & (t.A[:, 0] < p.style["xb"] - .012)
            d = np.where(m, h * .19 - np.hypot(u, t.A[:, 1] - .5 * h), -9)
            t.teinte(dedans(d, t.px), (0.045, 0.045, 0.05), 0.8, 0.1)
            t.teinte(dedans(.0022 - np.abs(d + .0022), t.px), (.80, .81, .82), .30, .9)
        elif p.tag == "derive":
            tau = t.A[:, 1]
            for zj in D.get("joints_z", []):
                t.joint(z - zj, 0.0025)
            if p.noeud == "fin":
                yc = D["charniere"][0][1] + (z - D["charniere"][0][0]) * (D["charniere"][1][1] - D["charniere"][0][1]) / (
                    D["charniere"][1][0] - D["charniere"][0][0])
                t.ruban(y - yc - 0.011, 0.018)
            if D.get("marque"):
                tx, yc, zc, hm = D["marque"]
                k = np.where(x > 0, marque(tx, y, z, hm, yc, zc, t.px), marque(tx, -y, z, hm, -yc, zc, t.px))
                t.teinte(k, encre, 0.3)
        elif p.tag == "stab":
            tau = t.A[:, 1]
            if p.noeud.startswith("stab"):
                d = (S["_che"](t.A[:, 0]) - tau ** 2) * S["_H"].corde(t.A[:, 0])
                t.ruban(np.where(t.A[:, 0] < E["gouverne"][1], d - 0.010, 9), 0.016)
            t.joint(np.where(tau > 0, ax, 9), 0.002, 0.0003, 0.2)
            t.teinte(dedans(0.007 - np.hypot(ax, y - E["charniere"] - 0.55 * E["plan"][0][2] * .7) - 9 * (tau < 0), t.px), (.25, .25, .25), .4, .7)
        elif p.tag == "fuselage":
            th = t.A[:, 1]
            for c in contours:
                d = c(y, th)
                t.joint(d + 0.0035, 0.004, 0.0009, 0.6)
            # Plan de joint des demi-coques, seulement en relief.
            t.joint(np.where(y < S["couture"] + 0.4, x, 9), 0.002, 0.0003, 0.10)
            for (y0, y1, hw) in S.get("trappes", []):
                d = np.maximum(ax - hw, np.abs(y - 0.5 * (y0 + y1)) - 0.5 * (y1 - y0))
                t.joint(np.where(np.abs(th) > np.pi / 2, d, 9), 0.0028)
                t.joint(np.where((np.abs(th) > np.pi / 2) & (d < 0), x, 9), 0.0028)
            for (y0, y1, hw) in S.get("trappes_dos", []):
                d = np.maximum(ax - hw, np.abs(y - 0.5 * (y0 + y1)) - 0.5 * (y1 - y0))
                t.joint(np.where(np.abs(th) < np.pi / 2, d, 9), 0.0028)
                t.joint(np.where((np.abs(th) < np.pi / 2) & (d < 0), x, 9), 0.0028)
            for (yp, zp, r) in S.get("prises", []):
                d = np.hypot(y - yp, z - zp)
                t.teinte(dedans(r - d, t.px), (.03, .03, .03), .8)
                t.joint(d - 0.011, 0.0015, 0.0002, 0.2)
            for (yp, zp, r) in S.get("panneaux", []):
                t.joint(np.hypot(y - yp, z - zp) - r, 0.0025, 0.0004, 0.35)
            for (tx, yc, zc, hm) in S.get("marques", []):
                t.teinte(np.where(x > 0, marque(tx, y, z, hm, yc, zc, t.px), marque(tx, -y, z, hm, -yc, zc, t.px)), encre, .3)
            ys = S.get("salissure")
            if ys is not None:  # traînée derrière la roue
                k = marche(-0.55, -1, np.cos(th)) * np.exp(-np.clip(ys - y, 0, 9) / 0.9) * (y < ys)
                t.fonce(0.35 * k * (0.35 + bruit(P * (3, .6, 3), 7, 8)))
                t.r += 0.25 * k
            t.fonce(0.05 * marche(-0.2, -1, np.cos(th)) * bruit(P, 3, 4))
        elif p.tag == "solaire":  # cellules et liserés d'argent
            u, v = t.A[:, 0], t.A[:, 1]
            t.teinte(dedans(.0010 - np.abs((u + .06) % .125 - .0625), t.px), (.45, .46, .48), .4, .7)
            t.teinte(dedans(.0003 - np.abs((u + .5 * .0062) % .0062 - .0031), t.px), (.16, .17, .19), .3, .5)
        elif p.tag == "radiateur":  # ailettes et tubes
            t.teinte(dedans(.0030 - np.abs((x + .0065) % .013 - .0065), t.px), (.42, .43, .44), .4, .8)
            t.teinte(.6 * dedans(.0008 - np.abs(((y + z) + .5) % .004 - .002), t.px), (.05, .05, .055), .6, .5)
        elif p.tag == "courroie":
            t.teinte(dedans(.0012 - np.abs((z + y + 9) % .008 - .004), t.px), (.045, .045, .048), .7)
        elif p.tag == "jante":  # voile : cinq ajours et cinq boulons
            a, b = t.A[:, 0], t.A[:, 1]
            q = np.hypot(a, b)
            an = (np.arctan2(b, a) % (2 * np.pi / 5)) - np.pi / 5
            t.teinte(dedans((.062 - np.hypot(q - .325, q * an)) * .15, t.px), (.03, .03, .032), .8, .1)
            an = (np.arctan2(b, a) % (2 * np.pi / 5))
            an = np.minimum(an, 2 * np.pi / 5 - an)
            t.teinte(dedans((.018 - np.hypot(q - .215, q * an)) * .15, t.px), (.20, .20, .21), .4, .9)

    return f
