"""Assemblage d'un planeur à partir de sa fiche (types_planeurs.py)."""

from __future__ import annotations

import numpy as np

import cabine as cab
from exterieur import goutte, puits, roue, tore
from formes import Contour, Fuselage, Peau, Voilure, batir_gouverne, batir_voilure, conge, ligne, pas
from noyau import Modele, adouci, lineaire, lisse, marche, profil, profil_symetrique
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
    r = np.unique(np.concatenate([pas(*blocs), fin_s, [k for k in W.get("rangees", [])]]))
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

    for cote, tag in ((1, "R"), (-1, "L")):
        U = V if cote > 0 else V.miroir()
        batir_voilure(mod, U, f"wing{tag}", r, [fa, fb, ch], [ch], garde, W.get("n_col", (14, 9)), mat,
                      coutures=(W["coutures"] if "coutures" in W else (a0,)), tag="aile", W=W)
        conge(mod, U, F, f"wing{tag}", W.get("conge", 0.075), (xr * 0.55, xr + 0.25))
        batir_gouverne(mod, U, f"aileron{tag}", a0, a1, ch, n_s=20, fixe=f"wing{tag}", tag="aile", W=W, mat=mat,
                       rangees_sup=[k for k in (trim_s,) if a0 < k < a1])
        if v0:
            batir_gouverne(mod, U, f"flap{tag}", v0[0], v0[1], ch, n_s=22, fixe=f"wing{tag}", tag="aile", W=W)
        aerofrein(mod, U, tag, f0, f1, fa, fb, W)
        # Ferrures de commande sous l'aile : petits carénages en goutte.
        for sp, long in W.get("carenages", [(0.5 * (a0 + a1), 0.16)]):
            goutte(mod, U, f"wing{tag}", sp, ch, long)
        if W.get("roulette_saumon"):
            sp = s_max - W["roulette_saumon"]
            p = ligne(U, np.array([sp]), 0.42, "b")[0]
            mod.tour(f"wing{tag}", p + (0, 0, -0.012), tore(0.036, 0.020), axe=0, n=22, mat="Mat_Body", densite=0.5,
                     tag="pneu", couleur=(0.03, 0.03, 0.032), rugosite=0.9, cx=p[0])


def aerofrein(mod, U, tag, f0, f1, fa, fb, W):
    noeud, cote = f"speedbrake{tag}", U.cote
    s = np.linspace(f0, f1, 14)
    A, B = ligne(U, s, fa, "h"), ligne(U, s, fb, "h")
    prof = W["prof_frein"]
    bas = np.array([0, 0, -1.0])
    peint = dict(tag="gorge")
    # Puits : deux parois, fond, deux joues.
    mod.nappe(f"wing{tag}", np.stack([A, A + bas * prof], 1), "Mat_Body", vers=(0, -1, 0), densite=0.35, **peint)
    mod.nappe(f"wing{tag}", np.stack([B, B + bas * prof], 1), "Mat_Body", vers=(0, 1, 0), densite=0.35, **peint)
    mod.nappe(f"wing{tag}", np.stack([A + bas * prof, B + bas * prof], 1), "Mat_Body", vers=(0, 0, 1), densite=0.3, **peint)
    for i, v in ((0, cote), (-1, -cote)):
        G = np.stack([np.stack([A[i], B[i]]), np.stack([A[i], B[i]]) + bas * prof])
        mod.nappe(f"wing{tag}", G, "Mat_Body", vers=(v, 0, 0), densite=0.35, **peint)
    # Couvercle : suit le profil, jeu de 1,5 mm.
    sj = np.linspace(f0 + 0.002, f1 - 0.002, 14)
    n = 5
    k = np.linspace(0, 1, n)
    j = 0.0015 / U.corde(sj)
    xc = (fa(sj) + j)[:, None] * (1 - k) + (fb(sj) - j)[:, None] * k
    Q = np.stack([np.repeat(sj[:, None], n, 1), np.sqrt(xc)], -1).reshape(-1, 2)
    P, N = U.S(Q).reshape(14, n, 3), U.N(Q).reshape(14, n, 3)
    dessus = P + N * 0.0008
    aux = np.zeros((14 * n, 4))
    aux[:, 0], aux[:, 1], aux[:, 2] = Q[:, 0], Q[:, 1], cote
    mod.nappe(noeud, dessus, "Mat_Body", vers=(0, 0, 1), densite=1.0, tag="couvercle", aux=aux)
    dessous = P - N * 0.0025
    mod.nappe(noeud, dessous, "Mat_Body", vers=(0, 0, -1), densite=0.3, couleur=(.45, .45, .45))
    for l in (0, n - 1):
        mod.nappe(noeud, np.stack([dessus[:, l], dessous[:, l]], 1), "Mat_Body", vers=(0, 1 if l == 0 else -1, 0), densite=0.3)
    # Lame : double tôle d'aluminium percée (perçages peints), dans le plan de la fente.
    m = 0.5 * (P[:, 1] + P[:, 3])
    h = min(prof - 0.006, W.get("lame", 0.15))
    alu = dict(couleur=(0.72, 0.73, 0.74), rugosite=0.38, metal=0.9)
    aux = np.zeros((14, 2, 4))
    aux[..., 0] = sj[:, None]
    aux[:, 1, 1] = h
    for sg in (1, -1):
        g = np.stack([m + (0, sg * 0.004, -0.003), m + (0, sg * 0.004, -h)], 1)
        mod.nappe(noeud, g, "Mat_Body", vers=(0, sg, 0), densite=0.9, tag="lame", aux=aux, h=h, **alu)
    mod.nappe(noeud, np.stack([m + (0, 0.004, -h), m + (0, -0.004, -h)], 1), "Mat_Body", vers=(0, 0, -1), densite=0.3, **alu)
    W["course_frein"] = h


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
    for o in S.get("ouvertures", []):
        ch = puits(mod, F, *o)
        pe.coupe(lambda y, th: ch(F, y, th), "vide")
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
        a = np.asarray(axe, float)
        mod.noeuds[nom] = dict(pivot=np.asarray(piv, float), extras=dict(axe=[float(a[0]), float(a[2]), float(-a[1]) + 0.0], course=course,
                                                                        mouvement="rotation"))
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
    batir_voilure(mod, V, "fin", blocs, [ch], [ch], garde, (12, 7), mat, tag="derive", densite=1.45, D=D)
    conge(mod, V, F, "fin", D.get("conge", 0.06), (0.0, 0.30), dessus=True, xmax=float(ch(np.array([0.06]))[0]) - 0.002, fuite=0.6)
    mr = D.get("mat_gouverne", mat)
    batir_gouverne(mod, V, "rudder", max(g0, 0.0), g1, ch, jeu=0.006, n_s=22, tag="derive", densite=1.45, D=D, mat=mr,
                   rangees_sup=[ts] if ts < g1 else [], fixe="fin")
    if haut_fin < h - 1e-6:  # dessus plat de la dérive, sous le plan
        s = np.full(15, haut_fin)
        t = np.sqrt(np.linspace(0, float(ch(np.array([haut_fin]))[0]), 15))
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
    t = np.linspace(0, 1, 9)
    r = np.unique(np.concatenate([np.linspace(0, dm - 0.08, 18), [e0, e1], dm - 0.08 * (1 - t) ** 1.7]))
    r = r[np.concatenate([[True], np.diff(r) > 1e-4])]
    for cote, tag in ((1, "R"), (-1, "L")):
        U = H if cote > 0 else H.miroir()
        batir_voilure(mod, U, f"stab{tag}", r, [che], [che], lambda s, f, z: not (z == 1 and s < e1), (11, 7), tag="stab", E=E)
        batir_gouverne(mod, U, "elevator", e0, e1, che, jeu=0.005, n_s=16, tag="stab", E=E, fixe=f"stab{tag}")
        # Le raccord central laissé libre par la gouverne (échancrure de la direction) reçoit sa propre gorge.
        if e0 > 0.02:
            s = np.linspace(0, e0, 4)
            A, B = ligne(U, s, che, "h"), ligne(U, s, che, "b")
            from formes import pont

            mod.nappe(f"stab{tag}", pont(A, B, 0.3, (0, -1, 0)[::1]), "Mat_Body", vers=(0, -1, 0), densite=0.4)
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
            ch = W["charniere"](s)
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
            u = (t.A[:, 0] % 0.05) - 0.025
            for hz in (0.30, 0.68):
                t.teinte(dedans(0.011 - np.hypot(u, t.A[:, 1] - hz * h), t.px), (0.03, 0.03, 0.03), 0.8, 0.1)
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
        elif p.tag == "jante":
            pass

    return f
