"""Fiches des types : cotes, plans et formes. Les sources sont citées à côté de chaque valeur dans COTES.

Repère de chaque fiche : +y avant, +z haut, x droite (m), origine quelconque ; `origine` = centre de gravité approché, soustrait
à l'export. Les lignes marquées « relevé » viennent de la mesure des coupes d'un modèle existant (voir COTES), celles marquées
« estimé » de proportions relevées sur les cotes publiées.
"""

from __future__ import annotations

import numpy as np

import cabine as cab
from exterieur import crochet, fil_laine, hublot, patin, pitot_nez, puits, roue, sonde_derive, train
from noyau import marche

R = np.radians

# Charnières (repère de la fiche) : pivot, axe tel qu'une rotation positive ouvre, angle en degrés. La verrière avant bascule vers
# l'avant, l'arrière vers l'arrière ; pivots et angles relevés dans les animations du modèle ASK 21 de FlightGear.
CHARNIERES_ASK21 = dict(canopy=((0, 3.561, 0.82), (-1, 0, 0), 50.0), canopy_rear=((0, 1.269, 1.11), (1, 0, 0), 50.0))


def bande_laterale(points, y0=-99, y1=99):
    """Bande colorée du fuselage : points = [(y, z bas, z haut)], des deux côtés."""
    p = np.array(sorted(points), float)

    def f(F, y, th):
        z = F.S(np.stack([F.q(y), th], -1))[:, 2]
        b, h = np.interp(y, p[:, 0], p[:, 1]), np.interp(y, p[:, 0], p[:, 2])
        return np.minimum(np.minimum(z - b, h - z), np.minimum(y - p[0, 0], p[-1, 0] - y))

    return f


def nez_colore(y0, pente=0.0):
    def f(F, y, th):
        z = F.S(np.stack([F.q(y), th], -1))[:, 2]
        return y - y0 - pente * z

    return f


# ------------------------------------------------------------------------------------------------ ASK 21


def ask21():
    # Relevé sur flightgear-ask21 (GPL-2.0-or-later), recalé : longueur 8,35 m, hauteur 1,55 m, envergure 17 m.
    fus = [  # y, dessus, dessous, demi-largeur, z maître-couple, exposant haut, exposant bas
        (4.190, 0.450, 0.450, 0.000, 0.450, 2.0, 2.0),
        (4.100, 0.546, 0.362, 0.076, 0.455, 2.0, 2.0),
        (3.950, 0.640, 0.317, 0.124, 0.466, 2.0, 2.05),
        (3.800, 0.720, 0.286, 0.168, 0.480, 2.0, 2.1),
        (3.600, 0.812, 0.248, 0.214, 0.498, 2.02, 2.15),
        (3.400, 0.893, 0.222, 0.255, 0.516, 2.05, 2.2),
        (3.200, 0.962, 0.203, 0.288, 0.534, 2.05, 2.25),
        (3.000, 1.021, 0.188, 0.312, 0.552, 2.05, 2.3),
        (2.600, 1.116, 0.171, 0.341, 0.590, 2.08, 2.4),
        (2.200, 1.178, 0.174, 0.350, 0.630, 2.1, 2.45),
        (1.800, 1.204, 0.194, 0.350, 0.664, 2.1, 2.45),
        (1.400, 1.192, 0.226, 0.344, 0.692, 2.1, 2.35),
        (1.000, 1.158, 0.276, 0.326, 0.712, 2.08, 2.25),
        (0.600, 1.106, 0.340, 0.300, 0.725, 2.05, 2.15),
        (0.200, 1.054, 0.398, 0.274, 0.732, 2.0, 2.05),
        (-0.20, 1.010, 0.446, 0.251, 0.732, 2.0, 2.0),
        (-0.60, 0.977, 0.480, 0.232, 0.730, 2.0, 2.0),
        (-1.00, 0.949, 0.505, 0.215, 0.728, 2.0, 2.0),
        (-1.40, 0.922, 0.527, 0.197, 0.725, 2.0, 2.0),
        (-1.80, 0.900, 0.545, 0.178, 0.723, 2.0, 2.0),
        (-2.20, 0.879, 0.564, 0.159, 0.722, 2.0, 2.0),
        (-2.60, 0.860, 0.583, 0.138, 0.721, 2.0, 2.0),
        (-3.00, 0.843, 0.601, 0.116, 0.721, 2.0, 2.0),
        (-3.40, 0.828, 0.622, 0.088, 0.722, 2.0, 2.0),
        (-3.79, 0.815, 0.645, 0.055, 0.725, 2.0, 2.0),
    ]
    av = [(3.565, None), (3.50, 0.845), (3.36, 0.72), (3.22, 0.625), (3.00, 0.640), (2.70, 0.682), (2.50, 0.715), (2.412, 0.83),
          (2.404, 1.00), (2.400, None)]
    ar = [(2.376, None), (2.380, 1.00), (2.372, 0.83), (2.30, 0.752), (2.00, 0.770), (1.76, 0.795), (1.60, 0.885), (1.40, 0.985),
          (1.335, 1.08), (1.318, None)]

    def extra(mod, F, S):
        # Carénage de roue principale : « canot » sous le ventre, fendu pour la roue.
        from formes import Fuselage, Peau
        from planeur import tourne

        t = [(1.66, .235, .235, 0, .235, 2, 2), (1.60, .30, .195, .060, .26, 2, 2.2), (1.45, .36, .155, .112, .28, 2, 2.6),
             (1.25, .40, .130, .142, .30, 2, 2.8), (1.00, .42, .140, .150, .31, 2, 2.8), (0.75, .43, .190, .138, .33, 2, 2.6),
             (0.50, .44, .265, .105, .36, 2, 2.3), (0.25, .45, .345, .055, .40, 2, 2), (0.10, .45, .395, .02, .42, 2, 2)]
        G = Fuselage(t, n=7)
        pe = Peau(G, np.linspace(0, G.q_fin, 70), np.linspace(-np.pi, np.pi, 61))
        ch = puits(mod, G, 0.80, 1.215, 0.092, 0.05)
        pe.coupe(lambda y, th: ch(G, y, th), "vide")
        # Seule la moitié basse sort du fuselage.
        pe.coupe(lambda y, th: np.cos(th) - 0.35, "cache", ("peau",))
        Q, T, P, N = pe.extrait(["peau"])
        mod.ajoute("fuselage", P, tourne(P, N, T), N, pe.uv(Q), "Mat_Body", "carenage", densite=0.8, oriente_auto=False)
        roue(mod, "wheel_main", (0, 1.010, 0.194), 0.190, 0.150)
        roue(mod, "wheel_nose", (0, 3.270, 0.197), 0.128, 0.090, n=36)
        roue(mod, "wheel_tail", (0, -3.600, 0.574), 0.105, 0.064, n=32)
        # Carénage de roulette arrière (deux joues).
        t = [(-3.36, .60, .60, 0, .60, 2, 2), (-3.42, .66, .575, .030, .62, 2, 2.4), (-3.55, .70, .545, .046, .63, 2, 2.6),
             (-3.68, .70, .56, .040, .63, 2, 2.6), (-3.76, .70, .60, .022, .64, 2, 2), (-3.785, .68, .65, .003, .66, 2, 2)]
        G2 = Fuselage(t, n=5)
        pe = Peau(G2, np.linspace(0, G2.q_fin, 50), np.linspace(-np.pi, np.pi, 45))
        ch2 = puits(mod, G2, -3.715, -3.485, 0.036, 0.02)
        pe.coupe(lambda y, th: ch2(G2, y, th), "vide")
        pe.coupe(lambda y, th: np.cos(th) - 0.80, "cache", ("peau",))
        Q, T, P, N = pe.extrait(["peau"])
        mod.ajoute("fuselage", P, tourne(P, N, T), N, pe.uv(Q), "Mat_Body", "carenage", densite=0.8, oriente_auto=False)
        sonde_derive(mod, (0, -3.36, 1.62), 0.30)
        pitot_nez(mod, F, 4.19, 0.45)
        crochet(mod, F, 3.72, 0.0)
        crochet(mod, F, 1.75, 0.0)
        fil_laine(mod, F, 3.30, 0.13)
        hublot(mod, F, [(2.961, 0.702), (2.785, 0.722), (2.785, 0.839), (2.961, 0.812)], -1)
        hublot(mod, F, [(1.888, 0.843), (1.714, 0.852), (1.714, 0.970), (1.888, 0.958)], -1, noeud="canopy_rear")

    def detail(mod, F):
        from poste import monter_ask21, vers_exterieur

        vers_exterieur(mod, F, monter_ask21)

    return dict(
        nom="ask21", fuselage=fus, verrieres=[av, ar], n_q=138, n_th=73, couture=0.05,
        ouvertures=[(3.140, 3.402, 0.055, 0.10)],
        origine=(0, 1.185, 0.59),
        noeuds_verriere=["canopy", "canopy_rear"], charnieres=CHARNIERES_ASK21,
        poste=dict(detail=detail, pilotes=[
            dict(h=(0, 2.55, 0.28), chemise=(0.40, 0.035, 0.03), noeud="cockpit_tub_pilot_front"),
            dict(h=(0, 1.50, 0.325), nom="copilot", chemise=(0.03, 0.10, 0.30), noeud="cockpit_tub_pilot_rear")]),
        aile=dict(
            demi=8.5, z=0.735 - 0.4 * np.tan(R(4)) - 0.012, diedre=lambda s: R(4.0) + 0 * s,
            bout=[(0.10, R(-5)), (0.17, R(-38))], arrondi=0.055, arrondi_ba=0.35,
            # Double trapèze ; flèche inverse légère du bord d'attaque : relevé. Surface visée 17,95 m2.
            plan=[(0, 1.640, 1.515), (4.33, 1.643, 1.098), (8.10, 1.615, 0.570), (8.40, 1.610, 0.530), (8.7, 1.605, 0.49)],
            profils=[(0, "fxs02196", None), (4.33, "fxs02196", 0.18), (8.0, "fx60126", None), (8.7, "fx60126", None)],
            charniere=lambda s: np.interp(s, [5.158, 7.94], [0.765, 0.655]), aileron=(5.158, 7.941),
            aerofrein=(2.723, 4.126, 0.385, 0.052), prof_frein=0.150, lame=0.142,
            trim_s=7.955, carenages=[(6.55, 0.17)], zigzag=(0.60, 0.5, 7.9), conge=0.070, vrillage=lambda s: -R(1.5) * np.clip(s / 8.5, 0, 1),
            joints_s=[7.955], trous=[(1.0, .5), (3.0, .5), (5.0, .5), (7.8, .5)], roulette_saumon=0.075, marque=("FG1", 5.1, 0.36, 0.42)),
        derive=dict(
            z0=0.655, z1=1.985, plan=[(0.655, -2.925, 1.228), (0.90, -3.030, 1.120), (1.05, -3.115, 1.034), (1.985, -3.318, 0.820)],
            ep=0.115, charniere=[(0.65, -3.790), (2.0, -3.845)], gouverne=(0.655, 1.985), conge=0.055, arrondi=0.02,
            joints_z=[], rayon_cassure=0.12, trim_z=1.62, marque=("FG1", -3.62, 1.33, 0.26), z_fixe=1.968),
        stab=dict(z=2.008, plan=[(0, -3.262, 0.700), (0.5, -3.341, 0.640), (1.0, -3.422, 0.527), (1.51, -3.507, 0.400)], ep=0.125,
                  charniere=-3.775, gouverne=(0.055, 1.47), arrondi=0.045),
        bandes=[bande_laterale([(-2.75, 0.700, 0.712), (0.0, 0.590, 0.655), (2.2, 0.430, 0.530), (3.55, 0.405, 0.455), (3.98, 0.432, 0.440)])],
        prises=[(-1.2, 0.76, 0.004), (-1.2, 0.70, 0.004)], panneaux=[(0.05, 0.86, 0.05)], salissure=0.80,
        extra=extra)


# ------------------------------------------------------------------------------------------------ accessoires


# ------------------------------------------------------------------------------------------------ monoplaces


def detail_mono(f):
    def g(mod, F):
        from poste import anemo, monter_mono, vers_exterieur

        vers_exterieur(mod, F, lambda S: monter_mono(S, F, f), **anemo(f))

    return g


def mono(f, chemise, incl=12, ech=0.95):
    """Complète une fiche de monoplace : poste visible du dehors, pilote semi-allongé, charnière de verrière."""
    c = f["poste"]
    c["detail"] = detail_mono(f)
    c["pilotes"] = [dict(h=c["hanche"], ech=ech, incl=incl, y_max=c["planche"][0] - .015, nom="copilot" if c.get("autre") else "pilot", chemise=chemise,
                         noeud="cockpit_tub_pilot_front")]
    f.setdefault("noeuds_verriere", ["canopy"])
    return f


# Fuselage de l'ASW 20 : coupes relevées ; l'arrière est allongé de 6,3 % pour retrouver la longueur publiée (6,82 m).
FUS_ASW20 = [
    (2.250, -.310, -.310, .000, -.310, 2, 2), (2.200, -.262, -.356, .048, -.308, 2, 2), (2.050, -.156, -.418, .116, -.291, 2, 2.05),
    (1.700, .032, -.513, .230, -.240, 2, 2.15), (1.350, .161, -.559, .299, -.200, 2.05, 2.3), (1.000, .246, -.570, .335, -.160, 2.05, 2.4),
    (.650, .290, -.560, .336, -.120, 2.05, 2.4), (.300, .282, -.513, .317, -.105, 2.05, 2.3), (-.053, .245, -.447, .275, -.095, 2, 2.15),
    (-.425, .207, -.382, .234, -.085, 2, 2.05), (-.797, .172, -.330, .204, -.080, 2, 2), (-1.169, .139, -.289, .179, -.076, 2, 2),
    (-1.541, .106, -.253, .156, -.074, 2, 2), (-1.913, .080, -.227, .137, -.074, 2, 2), (-2.657, .043, -.204, .112, -.080, 2, 2),
    (-3.402, .007, -.180, .086, -.086, 2, 2), (-4.146, -.030, -.156, .060, -.092, 2, 2), (-4.255, -.036, -.152, .055, -.094, 2, 2)]


def recale(table, ky=lambda y: y, kx=1.0, kz=1.0, z0=-.12, dz=0.0):
    z = lambda v: z0 + (v - z0) * kz + dz
    return [(ky(y), z(a), z(b), w * kx, z(c), nh, nb) for y, a, b, w, c, nh, nb in table]


def asw20():
    f = dict(
        nom="asw20", fuselage=FUS_ASW20, couture=0.0, origine=(0, 0.12, -.08), ouvertures=[(.10, .54, .085, .10)],
        verrieres=[[(1.86, None), (1.82, -.10), (1.66, -.185), (1.30, -.165), (.90, -.115), (.62, -.075), (.46, .02), (.385, .15), (.365, None)]],
        charnieres=dict(canopy=((0, 1.84, -.13), (-1, 0, 0), 55.0)),
        poste=dict(hanche=(0, 1.02, -.455), oeil=(0, .735, .130), planche=(1.47, -.085), y0=.30, y1=2.08, accoudoir=(-.265, -.300), larg_planche=.44,
                   haut_planche=.26, train=True, volets=True, limites=(85, 180, 265, 90), planche_mobile=False,
                   plaquette=("ASW 20", [("VNE", "265 km/h"), ("Rough air", "180 km/h")])),
        aile=dict(
            demi=7.5, z=-.020, diedre=lambda s: R(3.2) + R(.55) * np.maximum(s - 4.0, 0), bout=[(.05, R(6)), (.06, R(6))], arrondi=.06,
            plan=[(0, .365, .905), (4.45, .336, .690), (7.40, .255, .415), (7.6, .245, .39)],
            profils=[(0, "fx62k131", .144), (4.45, "fx62k131", .144), (7.4, "fx60126", None), (7.6, "fx60126", None)],
            charniere=lambda s: np.interp(s, [.3, 4.45, 7.4], [.835, .800, .740]), volet=(.36, 4.44), aileron=(4.46, 7.38),
            aerofrein=(1.88, 3.14, .585, .046), prof_frein=.085, lame=.078, trim_s=7.12, carenages=[(1.6, .15), (3.7, .15), (5.6, .14)],
            conge=.055, zigzag=(.68, .5, 7.2), joints_s=[], trous=[(2.0, .4), (6.0, .4)], marque=("FG2", 5.6, .33, .30)),
        derive=dict(z0=-.150, z1=1.200, plan=[(-.150, -3.63, .945), (.10, -3.70, .880), (.40, -3.76, .795), (.80, -3.845, .688), (1.20, -3.93, .575)],
                    ep=.13, charniere=[(-.15, -4.262), (1.20, -4.262)], gouverne=(-.150, 1.200), conge=.045, arrondi=.02, rayon_cassure=.10,
                    trim_z=9, marque=("FG2", -4.030, .62, .20), z_fixe=1.185),
        stab=dict(z=1.215, plan=[(0, -3.90, .455), (.5, -3.945, .405), (1.07, -4.00, .338)], ep=.12, charniere=-4.255, gouverne=(.05, 1.03), arrondi=.045),
        prises=[(-1.2, -.06, .004)], salissure=.1)

    def extra(mod, F, S):
        train(mod, F, .32, -.575, .165, .125, .10, .54, .085)
        patin(mod, -4.24, -3.90, -.205, haut=.06)
        sonde_derive(mod, (0, -3.86, .90), .30)
        pitot_nez(mod, F, 2.25, -.31)
        crochet(mod, F, .66)
        fil_laine(mod, F, 1.66, .12)
        hublot(mod, F, [(1.18, -.075), (1.00, -.055), (1.00, .045), (1.18, .015)], -1)

    f["extra"] = extra
    return mono(f, (.05, .16, .10), incl=22, ech=.93)


def dg101g():
    fus = [
        (2.210, -.185, -.185, .000, -.185, 2, 2), (2.190, -.146, -.224, .040, -.185, 2, 2), (2.100, -.088, -.264, .077, -.185, 2, 2.05),
        (1.750, .079, -.376, .184, -.183, 2, 2.15), (1.400, .196, -.448, .243, -.210, 2.05, 2.3), (1.050, .281, -.480, .286, -.235, 2.1, 2.4),
        (.700, .336, -.478, .309, -.210, 2.1, 2.4), (.350, .362, -.420, .307, -.160, 2.05, 2.3), (0, .348, -.363, .290, -.110, 2.05, 2.2),
        (-.350, .302, -.305, .240, -.060, 2, 2.05), (-.700, .231, -.232, .213, -.015, 2, 2), (-1.050, .196, -.196, .196, 0, 2, 2),
        (-1.750, .170, -.170, .170, 0, 2, 2), (-2.450, .144, -.144, .144, 0, 2, 2), (-3.150, .119, -.119, .119, 0, 2, 2),
        (-3.850, .093, -.093, .080, 0, 2, 2), (-4.200, .080, -.080, .062, 0, 2, 2), (-4.325, .074, -.074, .050, 0, 2, 2)]
    f = dict(
        nom="dg101g", fuselage=fus, couture=-.35, origine=(0, .10, -.02), ouvertures=[(-.06, .39, .085, .10)],
        verrieres=[[(2.075, None), (2.03, -.150), (1.80, -.185), (1.40, -.175), (.90, -.165), (.54, -.140), (.42, -.05), (.395, .10), (.31, .22), (.20, .31), (.187, None)]],
        charnieres=dict(canopy=((0, 2.05, -.16), (-1, 0, 0), 55.0)),
        poste=dict(hanche=(0, .98, -.375), oeil=(0, .690, .200), planche=(1.43, -.055), y0=.12, y1=2.02, accoudoir=(-.275, -.300), larg_planche=.42,
                   haut_planche=.25, x_console=.205, train=True, limites=(75, 165, 260, 90),
                   plaquette=("DG-101 G", [("VNE", "260 km/h"), ("Aerotow", "165 km/h"), ("Winch launch", "130 km/h")])),
        aile=dict(
            demi=7.5, z=.050, diedre=lambda s: R(3.0) + 0 * s, bout=[(.05, R(3)), (.06, R(3))], arrondi=.06,
            plan=[(0, .284, .945), (4.5, .284, .749), (7.0, .284, .441), (7.6, .284, .36)],
            profils=[(0, "fx61184", None), (4.5, "fx61184", None), (7.4, "fx60126", None), (7.6, "fx60126", None)],
            charniere=lambda s: np.interp(s, [4.49, 7.09], [.752, .668]), aileron=(4.49, 7.09),
            aerofrein=(1.99, 3.50, .545, .046), prof_frein=.100, lame=.092, trim_s=7.12, carenages=[(5.7, .15)],
            conge=.060, zigzag=None, joints_s=[], trous=[(2.0, .4), (6.0, .4)], marque=("FG3", 5.6, .33, .30)),
        derive=dict(z0=-.070, z1=1.155, plan=[(-.070, -3.857, .936), (.30, -3.958, .817), (.60, -4.040, .719), (.90, -4.122, .622), (1.155, -4.192, .540)],
                    ep=.125, charniere=[(-.07, -4.328), (1.155, -4.456)], gouverne=(-.070, 1.155), conge=.045, arrondi=.02, rayon_cassure=.08,
                    trim_z=9, marque=("FG3", -4.200, .52, .19), z_fixe=1.140),
        stab=dict(z=1.170, plan=[(0, -4.02, .474), (.55, -4.085, .432), (1.10, -4.20, .318)], ep=.12, charniere=-4.41, gouverne=(.05, 1.06), arrondi=.045),
        prises=[(-1.5, 0, .004)], salissure=-.05)

    def extra(mod, F, S):
        train(mod, F, .163, -.440, .175, .125, -.06, .39, .085)
        roue(mod, "wheel_tail", (0, -4.12, -.092), .100, .060, n=32)
        sonde_derive(mod, (0, -4.12, .90), .30)
        pitot_nez(mod, F, 2.21, -.185)
        crochet(mod, F, .52)
        fil_laine(mod, F, 1.80, .12)
        hublot(mod, F, [(1.20, -.120), (1.00, -.115), (1.00, -.010), (1.20, -.040)], -1)

    f["extra"] = extra
    f["ouvertures"].append((-4.235, -4.005, .036, .03))
    return mono(f, (.30, .30, .33), incl=24, ech=.92)


def discus2c():
    """Discus-2c, 18 m : cotes publiées (envergure, longueur, surface, allongement) ; coupes estimées d'après la classe."""
    kz, kx = .86, .92
    ky = lambda y: y * 1.012 + .03 if y > 0 else y * .982 + .03
    fus = recale(FUS_ASW20, ky, kx, kz)
    z = lambda v: -.12 + (v + .12) * kz
    f = dict(
        nom="discus2c", fuselage=fus, couture=0.0, origine=(0, .10, -.08), ouvertures=[(.10, .52, .080, .10)],
        verrieres=[[(1.93, None), (1.88, z(-.17)), (1.68, z(-.225)), (1.30, z(-.175)), (.90, z(-.120)), (.62, z(-.080)), (.46, z(.02)), (.385, z(.15)),
                    (.365, None)]],
        charnieres=dict(canopy=((0, 1.90, z(-.19)), (-1, 0, 0), 50.0)),
        poste=dict(hanche=(0, 1.04, z(-.455)), oeil=(0, .745, z(.130) + .012), planche=(1.48, z(-.10)), y0=.30, y1=2.08, accoudoir=(z(-.265), z(-.300)),
                   larg_planche=.42, haut_planche=.24, x_console=.215, train=True, planche_mobile=True, limites=(90, 200, 280, 100),
                   plaquette=("Discus-2c", [("Span", "18 m"), ("Wing area", "11.36 m2")])),
        aile=dict(
            demi=9.0, z=-.005, diedre=lambda s: R(3.0) + R(.25) * np.maximum(s - 5.5, 0), bout=[(.10, R(35)), (.09, R(74)), (.33, R(80))],
            arrondi=.05, rayon_cassure=.25,
            plan=[(0, .335, .800), (3.6, .323, .740), (5.9, .250, .620), (7.6, .125, .470), (8.65, -.020, .335), (8.90, -.070, .275), (9.35, -.235, .125)],
            profils=[(0, "hq3014", .140), (7.6, "hq3014", .135), (9.3, "hq3014", .12)],
            charniere=lambda s: np.interp(s, [5.0, 8.5], [.800, .770]), aileron=(5.05, 8.40),
            aerofrein=(2.10, 3.55, .560, .046), prof_frein=.082, lame=.076, trim_s=8.72, carenages=[(6.4, .14)],
            conge=.050, zigzag=(.72, .5, 8.4), joints_s=[5.0], trous=[], marque=("FG4", 5.9, .33, .28)),
        derive=dict(z0=-.150, z1=1.120, plan=[(-.150, -3.50, .960), (.10, -3.60, .870), (.40, -3.685, .765), (.80, -3.79, .640), (1.12, -3.87, .545)],
                    ep=.13, charniere=[(-.15, -4.130), (1.12, -4.178)], gouverne=(-.120, 1.120), conge=.045, arrondi=.02, rayon_cassure=.10,
                    trim_z=9, marque=("FG4", -3.950, .58, .19), z_fixe=1.105),
        stab=dict(z=1.135, plan=[(0, -3.85, .420), (.6, -3.885, .370), (1.05, -3.945, .290), (1.25, -3.99, .225)], ep=.12, charniere=-4.165,
                  gouverne=(.05, 1.18), arrondi=.05),
        prises=[(-1.2, -.06, .004)], salissure=.1)

    def extra(mod, F, S):
        train(mod, F, .31, -.525, .165, .125, .10, .52, .080)
        roue(mod, "wheel_tail", (0, -3.92, -.160), .080, .050, n=30)
        sonde_derive(mod, (0, -3.80, .85), .30)
        pitot_nez(mod, F, F.y_nez, float(F.lignes(np.array(F.y_nez))[3]))
        crochet(mod, F, .66)
        fil_laine(mod, F, 1.75, .12)
        hublot(mod, F, [(1.20, z(-.075)), (1.00, z(-.055)), (1.00, z(.055)), (1.20, z(.030))], -1)

    f["extra"] = extra
    f["ouvertures"].append((-4.015, -3.825, .032, .03))
    return mono(f, (.40, .42, .45), incl=30, ech=.885)


def ash31mi():
    """ASH 31 Mi, 21 m : envergure, longueur 7,07 m, habitacle 0,66 x 0,877 m, plan horizontal 2,85 m, ailettes 0,50 m publiés."""
    kz, kx = .877 / .860, .66 / .674
    ky = lambda y: y * 1.073 + .03 if y > 0 else y * 1.030 + .03
    fus = recale(FUS_ASW20, ky, kx, kz)
    z = lambda v: -.12 + (v + .12) * kz
    f = dict(
        nom="ash31mi", fuselage=fus, couture=0.0, origine=(0, .08, -.08), ouvertures=[(.08, .54, .088, .10)],
        verrieres=[[(2.00, None), (1.95, z(-.17)), (1.72, z(-.225)), (1.32, z(-.175)), (.92, z(-.120)), (.64, z(-.080)), (.48, z(.02)), (.405, z(.15)),
                    (.385, None)]],
        charnieres=dict(canopy=((0, 1.97, z(-.19)), (-1, 0, 0), 50.0)),
        poste=dict(hanche=(0, 1.06, z(-.455)), oeil=(0, .765, z(.130)), planche=(1.52, z(-.085)), y0=.32, y1=2.14, accoudoir=(z(-.265), z(-.300)),
                   larg_planche=.44, haut_planche=.27, train=True, volets=True, planche_mobile=True, limites=(90, 200, 270, 100),
                   plaquette=("ASH 31 Mi", [("Span", "21 m"), ("Wing area", "13.2 m2")])),
        aile=dict(
            demi=10.5, z=-.005, diedre=lambda s: R(2.5) + 2 * .0045 * s * .8, bout=[(.10, R(38)), (.09, R(76)), (.42, R(82))], arrondi=.05, rayon_cassure=.25,
            plan=[(0, .345, .790), (4.6, .325, .710), (7.6, .270, .565), (9.4, .185, .410), (10.2, .095, .300), (10.42, .045, .250), (10.95, -.150, .120)],
            profils=[(0, "du86137_25", .130), (9.4, "du86137_25", .130), (11, "du86137_25", .12)],
            charniere=lambda s: np.interp(s, [.3, 6.0, 10.0], [.850, .835, .790]), volet=(.36, 6.03), aileron=(6.05, 10.02),
            aerofrein=(2.45, 3.95, .600, .044), prof_frein=.075, lame=.069, trim_s=10.30, carenages=[(3.0, .13), (7.6, .13)],
            conge=.050, zigzag=(.74, .5, 10), joints_s=[6.04], trous=[], marque=("FG5", 7.2, .33, .28)),
        derive=dict(z0=-.150, z1=1.180, plan=[(-.150, -3.62, .990), (.10, -3.72, .900), (.40, -3.81, .790), (.80, -3.925, .660), (1.18, -4.03, .545)],
                    ep=.13, charniere=[(-.15, -4.335), (1.18, -4.345)], gouverne=(-.120, 1.180), conge=.045, arrondi=.02, rayon_cassure=.10,
                    trim_z=9, marque=("FG5", -4.105, .60, .20), z_fixe=1.165),
        stab=dict(z=1.195, plan=[(0, -4.01, .430), (.7, -4.045, .375), (1.2, -4.105, .290), (1.425, -4.15, .225)], ep=.12, charniere=-4.335,
                  gouverne=(.05, 1.35), arrondi=.05),
        trappes_dos=[(-1.62, -.30, .105)], prises=[(-1.9, -.06, .004)], salissure=.1)

    def extra(mod, F, S):
        train(mod, F, .31, -.590, .175, .125, .08, .54, .088)
        roue(mod, "wheel_tail", (0, -4.10, -.175), .100, .060, n=32)
        sonde_derive(mod, (0, -3.95, .90), .30)
        pitot_nez(mod, F, F.y_nez, float(F.lignes(np.array(F.y_nez))[3]))
        crochet(mod, F, .68)
        fil_laine(mod, F, 1.80, .12)
        hublot(mod, F, [(1.22, z(-.075)), (1.02, z(-.055)), (1.02, z(.055)), (1.22, z(.030))], -1)

    f["extra"] = extra
    f["ouvertures"].append((-4.215, -3.985, .036, .03))
    return mono(f, (.10, .14, .20), incl=19, ech=.94)


# Nom du modèle -> fiche ; l'ASK 21 d'abord : c'est la référence de qualité.
FICHES = dict(ask21=ask21, discus2c=discus2c, asw20=asw20, dg101g=dg101g, ash31mi=ash31mi)
TEINTES = dict(ask21=(0.55, 0.018, 0.022), discus2c=(0.02, 0.10, 0.42), asw20=(0.62, 0.05, 0.02), dg101g=(0.012, 0.13, 0.50),
               ash31mi=(0.010, 0.20, 0.13))
