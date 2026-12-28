"""Poste de pilotage détaillé, en GLB séparé (vue pilote) : ASK 21, deux places.

Structure, garnitures et commandes : modèle ASK 21 de FlightGear (GPL-2.0-or-later, fichiers d'origine dans `sources_gpl/`),
déjà coté sur l'appareil. Instruments, aiguilles, harnais, soufflets, textures : bibliothèque `tools/blender/pieces/`.
"""

from __future__ import annotations

import io
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ICI = Path(__file__).resolve().parent
sys.path[:0] = [str(ICI), str(ICI.parent / "pieces")]

import ac3d
from base import Repere, pave, sens, tour
from commandes import tuyau, articule_manche, soufflet
from harnais import Drap, harnais
from instruments import altimetre, badin, bille, boite_flarm, compas, poste_radio, vario
from matieres import ECRAN, images, materiaux
from scene_glb import Scene, subdivise
from types_planeurs import CHARNIERES_ASK21

R_ = np.radians


ZONES = [  # x0, y0, x1, y1 (repère ECRAN) -> matériau
    ((975, 144, 1145, 315), "Cab_Jaune"), ((1145, 144, 1315, 315), "Cab_Bleu"), ((1315, 144, 1486, 315), "Cab_Vert"),
    ((1486, 144, 1656, 315), "Cab_Rouge"), ((966, 473, 1515, 721), "Cab_Metal"), ((966, 720, 1515, 966), "Cab_Garniture"),
    ((1515, 473, 1685, 645), "Cab_Gris"), ((1515, 645, 1685, 966), "Cab_Gris"), ((1355, 1448, 1932, 1640), "Cab_Toile"),
    ((966, 965, 1932, 1450), "Cab_Paroi"), ((1669, 0, 1790, 107), "Cab_Moquette"), ((1520, 314, 1656, 414), "Cab_Gomme"),
    ((1166, 1448, 1355, 1640), "Cab_Blanc"), ((1685, 720, 1932, 966), "Cab_Paroi")]
METRIQUE = {"Cab_Paroi": .22, "Cab_Toile": .20, "Cab_Moquette": .16}


def uv_metrique(P, N, pas):
    """Projection par face dominante, en mètres."""
    a = np.abs(N.reshape(-1, 3, 3).sum(1)).argmax(1).repeat(3)
    u = np.where(a[:, None] == 0, P[:, [1, 2]], np.where(a[:, None] == 1, P[:, [0, 2]], P[:, [0, 1]]))
    return u / pas


def decoupe(P, N, U, champ):
    """Triangles rognés là où `champ` (évalué aux sommets) est négatif : le bord suit la ligne de coupe, pas les facettes."""
    P, N, U = (a.reshape(-1, 3, a.shape[1]) for a in (P, N, U))
    D = champ(P.reshape(-1, 3)).reshape(-1, 3)
    sortie = [np.concatenate([P, N, U], -1)[(D >= 0).all(1)]]
    for i in np.where((D >= 0).any(1) & (D < 0).any(1))[0]:
        T, d, poly = np.concatenate([P[i], N[i], U[i]], -1), D[i], []
        for a, b in ((0, 1), (1, 2), (2, 0)):
            if d[a] >= 0:
                poly.append(T[a])
            if (d[a] >= 0) != (d[b] >= 0):
                poly.append(T[a] + (T[b] - T[a]) * d[a] / (d[a] - d[b]))
        sortie.append(np.array([[poly[0], poly[k], poly[k + 1]] for k in range(1, len(poly) - 1)]))
    A = np.concatenate(sortie).reshape(-1, 8)
    return A[:, :3], A[:, 3:6], A[:, 6:]


def verse(S, noeud, o, filtre=None, long=None, mat=None, tourne=None, champ=None):
    """Verse un objet AC3D dans un nœud en répartissant ses faces par matériau d'après leur place sur la planche de textures."""
    P, N, U = o.coins()
    U = np.stack([U[:, 0], 1 - U[:, 1]], -1)
    if filtre is not None:
        m = np.repeat(filtre(P.reshape(-1, 3, 3).mean(1)), 3)
        P, N, U = P[m], N[m], U[m]
    if champ is not None and len(P):
        P, N, U = decoupe(P, N, U, champ)
    if not len(P):
        return
    if tourne is not None:
        R, t = tourne
        P, N = P @ R.T + t, N @ R.T
    if mat:
        m = np.full(len(P) // 3, mat, object)
    elif "leather" in o.texture:
        m = np.full(len(P) // 3, "Cab_Cuir", object)
    elif "panels" in o.texture:
        c = (U.reshape(-1, 3, 2).mean(1) % 1 * 64).astype(int).clip(0, 63)
        im = np.asarray(Image.open(ICI / "sources_gpl/panels.png").convert("RGB"), int)[c[:, 1], c[:, 0]]
        m = np.where((im[:, 0] - im[:, 2]) > 60, "Cab_Laiton", "Cab_Noir").astype(object)
    else:
        c = U.reshape(-1, 3, 2).mean(1) * ECRAN
        m = np.full(len(c), "Cab_Garniture", object)
        for (x0, y0, x1, y1), n in ZONES:
            m[(c[:, 0] > x0) & (c[:, 0] < x1) & (c[:, 1] > y0) & (c[:, 1] < y1)] = n
    for n in np.unique(m.astype(str)):
        k = np.repeat(m == n, 3)
        p, nn, u = P[k], N[k], U[k]
        if n in METRIQUE:
            u = uv_metrique(p, nn, METRIQUE[n])
        if long:
            p, nn, u = subdivise(p, nn, u, long)
        S.ajoute(noeud, n, p, nn, u)


# -- harnais -----------------------------------------------------------------------------------------------------


# ------------------------------------------------------------------------------------------------ ASK 21



def charnieres(S, table):
    for n, (p, a, c) in table.items():
        S.noeud(n, pivot=p, axe=a, course=c, mouvement="rotation", commande="verriere_arriere" if n.endswith("rear") else "verriere")


def monter_ask21(S, fin=None):
    """Verse tout le poste de l'ASK 21 dans la scène S (images et matériaux déjà déclarés)."""
    uv = S.uv
    src = ICI / "sources_gpl"
    O = ac3d.lire(src / "interior.ac")
    S.noeud("cockpit")
    charnieres(S, CHARNIERES_ASK21)
    # -- structure
    av = lambda P: P[:, 1] > 2.45
    gaine = lambda P: (P[:, 0] > .10) & (P[:, 0] < .309) & (P[:, 1] > 2.553) & (P[:, 1] < 2.818) & (P[:, 2] > .667)
    verse(S, "cockpit", O["interior"], filtre=lambda P: ~gaine(P), long=fin)
    S.noeud("vent_hose")
    verse(S, "vent_hose", O["interior"], filtre=gaine)
    verse(S, "cockpit", O["interior.001"], long=fin)
    # Les flancs sous le cadre restent au fuselage : seules la planche et sa casquette se lèvent (photo 21-Cockpit-001).
    seuil = lambda P: P[:, 2] + .002 - np.interp(P[:, 1], [2.9, 3.06, 3.22, 3.30, 3.34, 3.42, 3.54], [.652, .628, .604, .598, .607, .676, .785])
    leve = lambda P: np.maximum(seuil(P), .200 - np.abs(P[:, 0]))
    equerre = lambda P: (P[:, 0] > .225) & (P[:, 1] < 3.049) & (P[:, 2] < .64)
    verse(S, "cockpit", O["glareshield"], filtre=lambda P: ~av(P) | equerre(P), long=fin)
    verse(S, "cockpit", O["glareshield"], filtre=lambda P: av(P) & ~equerre(P), champ=lambda P: -leve(P), long=fin)
    verse(S, "canopy", O["glareshield"], filtre=lambda P: av(P) & ~equerre(P), champ=leve, long=fin)
    for n in ("seatF.cushion",):
        verse(S, "cockpit", O[n], long=fin)
    for n in ("armrest.L2", "armrest.L2.below", "armrest.R2", "armrest.R2.below", "placards.front", "pedalsR", "airventF", "airventR",
              "trim.ind.f", "trim.ind.R"):
        verse(S, "cockpit", O[n])
    for n, k in O.items():
        if ".handle." in n or n in ("canopy.rear.left", "canopy.rear.right"):
            continue
        if n.startswith("canopy.F.") and k.texture:
            verse(S, "canopy", k)
        elif n.startswith("canopy.R.") and k.texture:
            verse(S, "canopy_rear", k)
    # Verrouillage : leviers articulés sur le cadre et tringles qui coulissent avec eux.
    for c, n in ((-1, "L"), (1, "R")):
        S.noeud(f"canopy_lock_{n}", pivot=(c * .2755, 2.956, .675), parent="canopy", axe=(0, 0, c), course=70.0, mouvement="rotation", commande="verrou",
                sens="positif = levier ecarte du cadre (deverrouille)")
        verse(S, f"canopy_lock_{n}", O[f"canopy.F.handle.{n}.1"])
        S.noeud(f"canopy_rod_{n}", pivot=(c * .298, 2.69, .715), parent="canopy", axe=(0, 1, -.15), course=.016, mouvement="translation", commande="verrou")
        verse(S, f"canopy_rod_{n}", O[f"canopy.F.handle.{n}.2"])
        S.noeud(f"canopy_lock_{n}_rear", pivot=(c * .3235, 2.0215, .7945), parent="canopy_rear", axe=(0, -c, 0), course=55.0, mouvement="rotation",
                commande="verrou_arriere", sens="positif = levier releve (deverrouille)")
        verse(S, f"canopy_lock_{n}_rear", O["canopy.rear.left" if c < 0 else "canopy.rear.right"])
    S.noeud("canopy_rod_rear", pivot=(0, 2.13, .777), parent="canopy_rear", axe=(0, 1, .1), course=.016, mouvement="translation", commande="verrou_arriere")
    verse(S, "canopy_rod_rear", O["canopy.rear.bars"])
    from formes import Contour, Fuselage
    from types_planeurs import FICHES

    f21 = FICHES["ask21"]()
    F21 = Fuselage(f21["fuselage"], n=12)
    import habitacle as ha

    for v, n in zip(f21["verrieres"], ("canopy", "canopy_rear")):
        ha.ferrures_verriere(S, n, F21, Contour(F21, v), CHARNIERES_ASK21[n][0], CHARNIERES_ASK21[n][1], blanc=n == "canopy_rear")
    # Fenêtre coulissante, son volet d'aération et la fenêtre arrière : plexiglas transparent.
    for n, k in (("canopy", "canopy.F.window"), ("canopy", "canopy.F.window.small_window"), ("canopy_rear", "canopy.R.window")):
        verse(S, n, O[k], mat="Cab_Plexi")
    # -- commandes animées : pivots relevés dans le fichier d'animation du modèle
    X, M = (1, 0, 0), np.array
    for n, src_n, piv, tr, sf in (("stick", "stick-front", (0, 3.137, .34858), None, ""), ("stick_rear", "stick-rear", (0, 1.99529, .38177), None, "")):
        articule_manche(S, n, piv)
        verse(S, n, O[src_n])
    verse(S, "stick", O["ptt-front"], mat="Cab_Rouge")
    rep = Repere((0, 0, 0), 0)
    tour(S, "stick", "Cab_Rouge", rep, (0, 3.1225, .5985), [(.0052, .0), (.0052, -.0030), (.0040, -.0042), (0, -.0045)], n=20, axe="z")
    tour(S, "stick_rear", "Cab_Rouge", rep, (0, 2.0175, .7365), [(.0052, .0), (.0052, -.0030), (.0040, -.0042), (0, -.0045)], n=20, axe="z")
    soufflet(S, "stick", (0, 3.1345, .318), .040, .0135, .075)
    soufflet(S, "stick_rear", (0, 1.997, .372), .042, .0135, .080)
    for n, o, piv in (("trim_lever", "trim-front", (0, 3.13763, .37503)), ("trim_lever_rear", "trim-rear", (0, 2.00266, .40279))):
        S.noeud(n, pivot=piv, axe=X, course=10.0, mouvement="rotation", commande="compensateur", sens="positif = vers l'arriere (a cabrer), de -10 a +10")
        verse(S, n, O[o])
    for n, o, y, z in (("pedal_L", "pedalFL", 3.70169, .37877), ("pedal_R", "pedalFR", 3.70169, .37877),
                       ("pedal_L_rear", "pedalRL", 2.41629, .27413), ("pedal_R_rear", "pedalRR", 2.41629, .27413)):
        V = O[o].V
        S.noeud(n, pivot=(float(V[:, 0].mean()), y, z), axe=(1 if "_L" in n else -1, 0, 0), course=28.0, mouvement="rotation",
                commande="direction", sens="positif = pied droit vers l'avant")
        verse(S, n, O[o])
    for n, o, a, b in (("airbrake_lever", "airbrake-front", (-.24893, 3.10624, .47521), (-.27476, 2.81179, .53454)),
                       ("airbrake_lever_rear", "airbrake-rear", (-.27942, 2.17081, .58221), (-.29, 1.87227, .62263))):
        S.noeud(n, pivot=O[o].V.mean(0), axe=M(b) - M(a), course=.21, mouvement="translation", commande="aerofreins", sens="positif = sortie des aerofreins")
        verse(S, n, O[o])
    for n, o in (("release_knob", "releasecable-front"), ("release_knob_rear", "releasecable-rear")):
        S.noeud(n, pivot=O[o].V.mean(0), axe=(.35, -1, .15), course=.05, mouvement="translation", commande="largage", sens="positif = tirer (largage)")
        verse(S, n, O[o])
        a, c = np.array([.35, -1, .15]) / np.linalg.norm([.35, -1, .15]), O[o].V.mean(0)  # câble, et sa gaine fixe
        fond = c - a * float(((c - O[o].V) @ a).max())
        tuyau(S, n, "Cab_Metal", [c, fond - a * .075], .0016, n=8, seg=2)
        tuyau(S, "cockpit", "Cab_Noir", [fond - a * .004, fond - a * .080], .0042, n=12, seg=2)
    S.noeud("canopy_jettison", pivot=(0, 3.382, .8215), parent="canopy", axe=(0, .2583, .9661), course=40.0, mouvement="rotation",
            sens="positif = vers la gauche (largage de la verriere avant)")
    verse(S, "canopy_jettison", O["canopy.jettison"])
    # -- planche avant (solidaire de la verrière) : disposition du modèle, instruments 80 et 57 mm
    A = Repere((0, 3.27, .647), R_(5))
    pf = ac3d.lire(src / "panelF.ac")
    for n in ("panel_leather", "panel_hole_walls"):
        verse(S, "canopy", pf[n], tourne=(A.R, A.o), long=None if n == "panel_hole_walls" else fin)
    N = "canopy"
    badin(S, N, A, -.085, .125, uv, "needle_asi", N)
    altimetre(S, N, A, -.085, .035, uv, "needle_alt", N)
    vario(S, N, A, .085, .125, uv, "needle_vario", parent=N)
    vario(S, N, A, 0, .040, uv, "needle_vario_elec", 57, "vario_electrique", 24.0, N)
    compas(S, N, A, .170, .033, uv, "compass_card", N)
    bille(S, N, A, 0, -.025, uv, "needle_turn", "slip_ball", N)
    poste_radio(S, N, A, 0, -.090, uv)
    boite_flarm(S, N, A, 0, -.004, .103)
    pave(S, N, "Cab_Noir", A, (.085, -.0008, .036), (.066, .0016, .066), lambda a, b: uv("plaquette_controle", a, b))
    for dx, n in ((-.180, "MASTER"), (-.160, "")):
        tour(S, N, "Cab_Metal", A, (dx, 0, .033), [(.0062, .001), (.0062, -.0020), (.0040, -.0024), (.0032, -.0060), (0, -.0060)], n=6)
        tour(S, N, "Cab_Metal", A, (dx, -.006, .0345), [(.0016, 0), (.0022, -.010), (.0018, -.0125), (0, -.013)], n=12)
    # -- planche arrière
    B = Repere((0, 2.19, .745), R_(5.5))
    pr = ac3d.lire(src / "panelR.ac")
    for n in ("panel_leather", "panel_hole_walls"):
        verse(S, "cockpit", pr[n], tourne=(B.R, B.o), long=None if n == "panel_hole_walls" else fin)
    N = "cockpit"
    vario(S, N, B, -.08, .125, uv, "needle_vario_rear")
    vario(S, N, B, -.08, .035, uv, "needle_vario_elec_rear", 57, "moyenneur", 24.0)
    badin(S, N, B, .08, .125, uv, "needle_asi_rear")
    altimetre(S, N, B, .08, .035, uv, "needle_alt_rear")
    compas(S, N, B, .22, .055, uv, "compass_card_rear")
    tour(S, N, "Cab_Rouge", B, (-.24, 0, .04), [(.0075, .001), (.0075, -.003), (.0058, -.004), (.0055, -.007), (0, -.0075)], n=24)
    # -- plaquette des limites, paroi droite (emplacement cité par le manuel)
    drap = Drap(S, ["cockpit"])
    for y, z in ((2.62, .632), (1.80, .700)):
        w, h = .034, .034
        q = [drap.pose((.20, y + a * w, z + b * h), (1, 0, 0), haut=.02, dec=.0012) for a, b in ((1, -1), (-1, -1), (-1, 1), (1, 1))]
        q = M(q)
        n = np.cross(q[1] - q[0], q[2] - q[0])
        n = n / np.linalg.norm(n) * (-1 if n[0] > 0 else 1)
        T = np.array([[0, 1, 2], [0, 2, 3]])
        S.ajoute("cockpit", "Cab_Cadrans", q, np.tile(n, (4, 1)), uv("plaquette_vitesses", M([-1, 1, 1, -1]), M([-1, -1, 1, 1])), sens(q, np.tile(n, (4, 1)), T))
    # -- harnais
    S.noeud("harness_front")
    S.noeud("harness_rear")
    harnais(S, "harness_front", drap, (0, 2.60, .40), (0, 2.37, .66), (.215, 2.50, .40), (0, 2.36, .72))
    harnais(S, "harness_rear", drap, (0, 1.60, .46), (0, 1.385, .76), (.215, 1.50, .46), (0, 1.375, .80))
    # -- yeux du pilote assis
    S.noeud("eye_front", pivot=(0, 2.50, .97))
    S.noeud("eye_rear", pivot=(0, 1.46, 1.045))


def monter_mono(S, F, f, fin=None):
    """Poste assemblé avec la bibliothèque de pièces, aux cotes de la fiche f : une place, ou deux en tandem (f["poste_arriere"])."""
    import habitacle as ha
    from formes import Contour

    cts = [Contour(F, v) for v in f["verrieres"]]
    S.noeud("cockpit")
    charnieres(S, f["charnieres"])
    c = f["poste"]
    ar = f.get("poste_arriere")
    if ar:
        class Union:  # les deux ouvertures bordent le même habillage
            P = np.concatenate([k.P for k in cts])
            R = cts[0].R
            arceaux = [(.5 * (cts[0].P[:, 0].min() + cts[1].P[:, 0].max()), .055)]  # stations serrées au montant entre les verrières

            def __call__(self, y, th):
                return np.maximum.reduce([k(y, th) for k in cts])
        ct = Union()
    else:
        ct = cts[0]
    ha.paroi(S, "cockpit", F, ct, (ar or c)["y0"], c["y1"], n=110 if ar else 70)
    ha.fond(S, "cockpit", F, (ar or c)["y0"], 1.0)
    ha.fond(S, "cockpit", F, c["y1"], -1.0)
    monter_place(S, F, f, c, cts[0], "", "canopy")
    if ar:
        monter_place(S, F, f, ar, cts[1], "_rear", "canopy_rear")
    if f.get("train"):
        from exterieur import geometrie_train

        g, t_ = geometrie_train(F, f["train"]), f["train"]
        ha.caisson(S, "cockpit", F, max(t_["y0"], (ar or c)["y0"]) + .002, t_["y1"] + .012, t_["hw"] + .010, max(g["haut"], g["zb"] + .10) + .010)


def monter_place(S, F, f, c, ct, suf, verriere):
    """Une place : siège, consoles, planche, commandes, verrière. suf : suffixe des nœuds (« _rear » à l'arrière).

    f["poste"] : hanche, oeil, planche (y, z du milieu de l'arche), largeur/hauteur, y0/y1 de l'habillage, accoudoirs (z arrière, z avant),
    train, volets, moteur."""
    import habitacle as ha
    from commandes import crans, fente, levier_compensateur, manche, manette, palonnier, tirette

    uv = S.uv
    verrou = "verrou_arriere" if suf else "verrou"
    C = "cockpit"
    h = np.asarray(c["hanche"], float)
    yp, zp = c["planche"]
    zav, zar = c["accoudoir"][1], c["accoudoir"][0]
    xi = c.get("x_console", .232)
    ya, yb = h[1] - .22, yp - .10
    ha.console(S, C, F, ya, yb, zar, zav, xi)
    zc = lambda y: zar + (zav - zar) * (y - ya) / (yb - ya)
    dossier = ha.dossier_sous_verriere(F, h)
    print(f'  dossier incline de {dossier} deg de plus')
    ha.siege(S, C, h, min(.225, xi - .008), profil=ha.incline(ha.PROFIL, dossier), tete=True, F=F, dos=bool(f.get("poste_arriere")) and not suf, bordure=f.get("bordure"))
    # Plancher sous les jambes, jusqu'aux palonniers.
    y = np.linspace(h[1] + .42, c.get("y_plancher", c["y1"] - .02), 16)
    zf = np.maximum(np.interp(y, [h[1] + .42, h[1] + .60, max(c["y1"], h[1] + .61)], [h[2] - .02, h[2] - .035, h[2] + .05]), F.lignes(y)[1] + .035)
    w = F.demi_largeur(y, zf) - .012
    v = np.linspace(-1, 1, 9)
    ha.nappe(S, C, "Cab_Moquette", np.stack([w[:, None] * v, np.repeat(y[:, None], 9, 1), np.repeat(zf[:, None], 9, 1)], -1), (0, 0, 1.0), .16)
    # -- planche
    l, k = c.get("larg_planche", .42), c.get("haut_planche", .26)
    while True:  # la planche et sa casquette restent sous la verrière
        K = ha.contour_champignon(l, k, .112, .16)
        z_ = zp + K[:, 1]
        m_ = max(float(np.max(np.abs(K[:, 0]) - F.demi_largeur(np.full(len(K), yp + d_), z_))) for d_ in (-.03, .03))
        if m_ < -.014 or l < .34:
            break
        l, k = l - .008, k - .004
    A = Repere((0, yp, zp), R_(c.get("incl", 8)))
    N = verriere if c.get("planche_mobile") else C
    r8, r5 = .0415, .0300
    e = min(.092, l * .5 - r8 - .030)
    I = dict(asi=(-e, .030), vario=(0, .072 + (.004 if k > .25 else 0)), alt=(e, .030), elec=(-.055 - (e - .085) * .4, -.052), comp=(.055 + (e - .085) * .4, -.052),
             radio=(0, -.018 - .112))
    rad = I["radio"]
    trous = [(*I[n], r8) for n in ("asi", "vario", "alt")] + [(*I[n], r5) for n in ("elec", "comp")]
    print(f'  planche {l:.3f} x {k:.3f}, marge {-m_:.3f}')
    ha.planche(S, N, A, K, trous, prof=.022)
    par = N if N == verriere else None
    badin(S, N, A, *I["asi"], uv, "needle_asi" + suf, par)
    vario(S, N, A, *I["vario"], uv, "needle_vario" + suf, parent=par)
    altimetre(S, N, A, *I["alt"], uv, "needle_alt" + suf, par)
    vario(S, N, A, *I["elec"], uv, "needle_vario_elec" + suf, 57, "vario_electrique", 24.0, par)
    compas(S, N, A, *I["comp"], uv, "compass_card" + suf, par)
    if not suf:
        poste_radio(S, N, A, *rad, uv)
    seuil = lambda y_: float(F.S(np.array([[float(F.q(y_)), float(ha.bord_ouverture(ct, np.array([y_]))[0])]]))[0, 2])
    yc = ct.P[:, 0].max()
    if not suf:
        ha.capot(S, N, A, l, k, F, yc - .02, seuil)
        boite_flarm(S, N, A, 0, .004, k * .60 + .024)
    for dx in (-.012, .012):
        x, z = l / 2 - .040 + dx, -.030
        tour(S, N, "Cab_Metal", A, (x, 0, z), [(.0062, .001), (.0062, -.0020), (.0040, -.0024), (.0032, -.0060), (0, -.0060)], n=6)
        tour(S, N, "Cab_Metal", A, (x, -.006, z + .0015), [(.0016, 0), (.0022, -.010), (.0018, -.0125), (0, -.013)], n=12)
    # -- commandes
    M = np.array
    manche(S, "stick" + suf, (0, h[1] + .385, h[2] + .012), h[2] + .300, h[1] + .345)
    ym = h[1] + .45
    zpal = float(np.interp(c["y1"] - c.get("recul_pedales", .26), y, zf)) + .012
    xp_ = c.get("x_pedales", .076)
    for sx, n in ((-1, "pedal_L"), (1, "pedal_R")):
        if suf:  # pieds de part et d'autre du siège avant, au fond de la coque
            yq = c["y_pedales"]
            palonnier(S, n + suf, sx * xp_, yq, float(F.z_dessus(M(yq), M(xp_), dessous=True)) + .034)
        else:
            palonnier(S, n, sx * xp_, c["y1"] - .26, zpal + .008)
    X = lambda y_, z_: float(F.demi_largeur(M(y_), M(z_))) - .022

    def glisse(nom, y0, y1, dz, coul, cote, fractions=None, **q):
        a, b = M([0, y0, zc(y0) + dz]), M([0, y1, zc(y1) + dz])
        x = min(X(y0, a[2]), X(y1, b[2]))
        fente(S, C, a, b, cote * x, cote)
        if fractions:
            crans(S, C, a, b, cote * x, cote, fractions)
        a[0] = b[0] = cote * (x - .048)
        manette(S, nom, a, b, coul, cote, **q)

    glisse("airbrake_lever" + suf, ym + .02, ym - .20, .070, "Cab_Bleu", -1, commande="aerofreins", sens="positif = sortie des aerofreins")
    if c.get("volets"):
        glisse("flap_lever" + suf, ym - .08, ym - .26, .125, "Cab_Noir", -1, long=.085, r=.0115, fractions=c.get("crans", (0, .2, .4, .6, .8, 1)),
               depart=c.get("cran_neutre", .4), commande="volets", sens="positif = volets vers le positif")
    if c.get("train"):
        glisse("gear_lever" + suf, ym - .02, ym - .26, .075 if c.get("cote_train", 1) > 0 else .022, "Cab_Noir", c.get("cote_train", 1), r=.0135, cran="gear_lever_catch" + suf, commande="rentree_train",
               courbe=[[0, 0], [.07, 0], [.90, 1], [1, 1]], sens="positif = train rentre")
    y_ = yp - .13
    tirette(S, "release_knob" + suf, (-X(y_, zc(y_) + .05) + .040, y_, zc(y_) + .055), (.45, -1, .1), sens="positif = tirer (largage)")
    levier_compensateur(S, "trim_lever" + suf, (-xi - .030, ym - .13, zc(ym - .13) - .012))
    pave(S, C, "Cab_Noir", Repere((-xi - .030, ym - .13, zc(ym - .13) + .0005), 0), (0, 0, 0), (.012, .070, .003), chanfrein=.0008)
    # -- verrière : cadre, poignées (ouverture blanche à gauche, largage rouge à droite)
    ha.cadre_verriere(S, verriere, F, ct)
    yv = c.get("y_poignee", yp - .16)
    zv = seuil(yv) + .020
    xv = float(F.demi_largeur(M(yv), M(zv))) - .020
    ha.poignee_verriere(S, verriere, "canopy_lock_L" + suf, (-xv, yv, zv), -1, c.get("mat_poignee", "Cab_Blanc"), avant=c.get("poignee_avant", False), commande=verrou)
    if c.get("deux_poignees"):
        ha.poignee_verriere(S, verriere, "canopy_lock_R" + suf, (xv, yv, zv), 1, "Cab_Blanc", commande=verrou)
        yj = yv - .16
        zj = seuil(yj) + .020
        xj = float(F.demi_largeur(M(yj), M(zj))) - .020
        for sx, n in ((-1, "L"), (1, "R")):
            ha.poignee_verriere(S, verriere, f"canopy_jettison_{n}{suf}", (sx * xj, yj, zj), sx, "Cab_Rouge", long=.055, commande=None)
    else:
        ha.poignee_verriere(S, verriere, "canopy_jettison" + suf, (xv, yv, zv), 1, "Cab_Rouge", avant=c.get("poignee_avant", False), commande=None)
    k = f["charnieres"][verriere]
    ha.ferrures_verriere(S, verriere, F, ct, k[0], k[1])
    if c.get("console_moteur"):
        yb = h[1] + .505
        ha.console_moteur(S, C, (0, yb, h[2] + .105))
    ha.tringlerie(S, verriere, "canopy_rod" + suf, F, ct, c.get("cotes_verrou", (-1, 1)), yv, commande=verrou)
    # -- plaquettes, harnais, aération
    drap = Drap(S, [C])
    zq = zc(h[1] + .07) + .060
    k_ = np.linspace(-1, 1, 7)
    G = M([[drap.pose((.20, h[1] + .07 - a * .036, zq + b * .036), (1, 0, 0), haut=.02, dec=.007) for a in k_] for b in k_])
    n = np.cross(G[-1, -1] - G[0, 0], G[-1, 0] - G[0, -1])
    n = n / np.linalg.norm(n) * (-1 if n[0] > 0 else 1)
    q, nq = G.reshape(-1, 3), np.tile(n, (49, 1))
    B, A_ = (x.ravel() for x in np.meshgrid(k_, k_, indexing="ij"))
    i = (np.arange(6)[:, None] * 7 + np.arange(6)).ravel()
    T = np.concatenate([np.stack([i, i + 1, i + 8], -1), np.stack([i, i + 8, i + 7], -1)])
    S.ajoute(C, "Cab_Cadrans", q, nq, uv("plaquette_vitesses", A_, B), sens(q, nq, T))
    pave(S, N, "Cab_Noir", A, (0, .004, -.215), (.050, .0016, .050), lambda a, b: uv("plaquette_controle", a, b))
    h_ = "harness_rear" if suf else "harness_front"
    S.noeud(h_)
    epaules, dos = (h + (0, *ha.incline(M(q_), dossier)) for q_ in ((-.33, .52), (-.385, .60)))
    harnais(S, h_, drap, h + (0, .07, .11), epaules, M([xi - .012, h[1] - .02, h[2] + .03]), dos)
    S.noeud("eye_rear" if suf else "eye_front", pivot=c["oeil"])


def habiller(S, f):
    """Teintes de l'habitacle propres au type : facteur appliqué aux textures communes."""
    for n, t in f.get("teintes_poste", {}).items():
        S.mats[n]["pbrMetallicRoughness"]["baseColorFactor"] = [*map(float, t), 1.0]


def anemo(f):
    return {k: f["poste"][k] for k in ("limites", "plaquette") if k in f["poste"]}


def rentre(S, F, marge=.003):
    """Ramène à l'intérieur de la peau du fuselage les points qui la touchent (les deux GLB se superposent)."""
    for n in S.noeuds.values():
        for l in n["prims"].values():
            for b in l:
                P = b[0]
                y = np.clip(P[:, 1], F.y_fin, F.y_nez - 1e-4)
                zc = F.lignes(y)[3]
                th = np.arctan2(P[:, 0], P[:, 2] - zc)
                K = F.S(np.stack([F.q(y), th], -1))
                r0 = np.hypot(K[:, 0], K[:, 2] - zc) - marge
                r = np.hypot(P[:, 0], P[:, 2] - zc)
                e = .012  # resserrement progressif : l'ordre des couches est gardé, rien ne se confond
                r1 = r0 - e * np.exp(-np.clip(r - (r0 - e), 0, None) / e)
                k = np.where((r > r0 - e) & (r0 > .02), r1 / np.maximum(r, 1e-9), 1.0)
                b[0] = np.stack([P[:, 0] * k, P[:, 1], zc + (P[:, 2] - zc) * k], -1)


def vers_exterieur(mod, F, monter, fiche=None, **marques):
    """Version allégée du poste pour le GLB extérieur : mêmes formes, couleurs portées par l'atlas (matériau Mat_Dark)."""
    from cabine import deplier

    S = Scene()
    S.uv = images(S, **marques)
    materiaux(S)
    habiller(S, fiche or {})
    monter(S)
    rentre(S, F)
    plan = {n: np.asarray(Image.open(io.BytesIO(S.images[n][0])), np.float32) / 255 for n in ("garniture", "cadrans")}
    racine = lambda n: n if S.noeuds[n]["parent"] is None else racine(S.noeuds[n]["parent"])
    lots: dict = {}
    ANIMEES = ("verrou", "verrou_arriere", "rentree_train", "volets", "compensateur", "largage")
    anime = lambda n: S.noeuds[n]["extras"].get("commande") in ANIMEES

    def porteur(n):
        """Nœud extérieur qui reçoit une pièce : la pièce animée elle-même, sinon sa verrière ou le poste."""
        while n is not None and not anime(n) and not n in ("canopy", "canopy_rear"):
            n = S.noeuds[n]["parent"]
        if n is None:
            return None
        return n.replace("canopy", "cockpit_tub_canopy", 1) if n.startswith("canopy") else "cockpit_tub_" + n

    for nom, n in S.noeuds.items():
        if anime(nom):
            mod.noeuds[porteur(nom)] = dict(pivot=np.asarray(n["pivot"], float).copy(), parent=porteur(n["parent"]), extras=dict(n["extras"]))
    for nom, n in S.noeuds.items():
        r = racine(nom)
        if r == "vent_hose":  # gaine souple : traverserait le pilote assis
            continue
        cible = r.replace("canopy", "cockpit_tub_canopy") if r.startswith("canopy") else (
            "cockpit_tub_harness" if r.startswith("harness") else "cockpit_tub")
        cible = porteur(nom) or cible
        for m, l in n["prims"].items():
            if "Verre" in m or m in ("Cab_Laiton", "Cab_Plexi"):
                continue
            for P, N, U, T, _ in l:
                e = np.ptp(P, axis=0).max()
                if e < .011 or (nom.startswith(("needle", "slip")) and m != "Cab_Index"):
                    continue
                lots.setdefault((cible, m), []).append((P, N, U, T))
    for (cible, m), l in sorted(lots.items()):
        d = np.cumsum([0] + [len(b[0]) for b in l])
        P, N, U = (np.concatenate([b[k] for b in l]) for k in (0, 1, 2))
        T = np.concatenate([b[3] + e for b, e in zip(l, d)])
        f = np.linalg.norm(np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]), axis=1)
        T = T[f > 1e-10]
        # Dépliage sur un maillage soudé, puis un sommet par (position, normale, uv).
        _, i0, inv = np.unique(np.round(P * 2e4).astype(np.int64), axis=0, return_index=True, return_inverse=True)
        W = inv.reshape(-1)[T]
        bon = (W[:, 0] != W[:, 1]) & (W[:, 1] != W[:, 2]) & (W[:, 0] != W[:, 2])
        T, W = T[bon], W[bon]
        M = deplier(P[i0], W).reshape(-1, 2)
        c = T.reshape(-1)
        cle = np.hstack([np.round(P[c] * 2e4), np.round(N[c] * 100), np.round(M * 1e4), np.round(U[c] * 4096)]).astype(np.int64)
        _, j0, k = np.unique(cle, axis=0, return_index=True, return_inverse=True)
        q = c[j0]
        mat = S.mats[m]
        pbr = mat["pbrMetallicRoughness"]
        st = dict(couleur=tuple(np.multiply(COULEURS_MOYENNES.get(m, (1, 1, 1)), pbr["baseColorFactor"][:3])), rugosite=pbr["roughnessFactor"], metal=pbr["metallicFactor"])
        t = pbr.get("baseColorTexture")
        if t in plan:
            st["planche_uv"] = plan[t]
        aux = np.hstack([U[q], np.zeros((len(q), 2))])
        dens = {"Cab_Cadrans": 1.5, "Cab_Paroi": .22, "Cab_Cuir": .22, "Cab_Garniture": .30, "Cab_Toile": .25}.get(m, .2)
        mod.ajoute(cible, P[q], k.reshape(-1, 3), N[q], M[j0], "Mat_Dark", "poste", aux, dens, oriente_auto=False, **st)


COULEURS_MOYENNES = {"Cab_Paroi": (.47, .48, .475), "Cab_Cuir": (.016, .016, .018), "Cab_Toile": (.045, .075, .150),
                     "Cab_Moquette": (.030, .031, .034), "Cab_Sangle": (.020, .024, .034)}


def batir(nom, chemin, brouillon=False):
    """GLB du poste d'un type : même repère et même échelle que son GLB extérieur."""
    from formes import Fuselage
    from types_planeurs import FICHES

    f = FICHES[nom]()
    F = Fuselage(f["fuselage"], n=f.get("n_fus", 12))
    S = Scene(f["origine"])
    S.uv = images(S, **anemo(f))
    materiaux(S)
    habiller(S, f)
    fin = None if brouillon else .055
    if nom == "ask21":
        monter_ask21(S, fin)
        rentre(S, F)
    else:
        monter_mono(S, F, f, fin)
    if not brouillon:
        S.occlusion()
    n, s = S.ecrire(chemin, dict(extras=dict(type=nom, licence="GPL-3.0-or-later" + (" (derive de GPL-2.0-or-later)" if nom == "ask21" else ""))))
    print(f"OK poste {nom} : {n} triangles, {s} sommets, {chemin.stat().st_size / 1e6:.2f} Mo", flush=True)


if __name__ == "__main__":  # blender -b --python poste.py -- type chemin.glb [--brouillon]
    a = sys.argv[sys.argv.index("--") + 1:]
    batir(a[0], Path(a[1]), "--brouillon" in a)
