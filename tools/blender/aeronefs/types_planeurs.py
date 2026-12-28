"""Fiches des types : cotes, plans et formes. Les sources sont citées à côté de chaque valeur dans COTES.

Repère de chaque fiche : +y avant, +z haut, x droite (m), origine quelconque ; `origine` = centre de gravité approché, soustrait
à l'export. Les lignes marquées « relevé » viennent de la mesure des coupes d'un modèle existant (voir COTES), celles marquées
« estimé » de proportions relevées sur les cotes publiées.
"""

from __future__ import annotations

import numpy as np

import cabine as cab
from exterieur import crochet, fil_laine, hublot, patin, pitot_nez, puits, roue, sonde_derive
from noyau import marche

R = np.radians

# Charnières (repère de la fiche) : pivot, axe tel qu'une rotation positive ouvre, angle en degrés. La verrière avant bascule vers
# l'avant, l'arrière vers l'arrière ; pivots et angles relevés dans les animations du modèle ASK 21 de FlightGear.
CHARNIERES_ASK21 = dict(canopy=((0, 3.561, 0.82), (-1, 0, 0), 50.0), canopy_rear=((0, 1.269, 1.11), (1, 0, 0), 50.0))


def PALIER(a, s1, b, l=.06):
    """Dièdre constant par morceaux : le changement tient dans quelques centimètres, au joint des gouvernes (axes droits)."""
    return lambda s: a + (b - a) * np.clip((np.asarray(s, float) - s1) / l + .5, 0, 1)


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
        crochet(mod, F, 3.72, nom="tow_hook_nose")
        crochet(mod, F, 1.75)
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
            aerofrein=(2.723, 4.126, 0.385, 0.052), prof_frein=0.150,
            trim_s=7.955, carenages=[(6.55, 0.17)], zigzag=(0.60, 0.5, 7.9), conge=0.070, vrillage=lambda s: -R(1.5) * np.clip(s / 8.5, 0, 1),
            joints_s=[7.955], trous=[(1.0, .5), (3.0, .5), (5.0, .5), (7.8, .5)], roulette_saumon=0.075, marque=("FG1", 5.1, 0.36, 0.42)),
        derive=dict(
            z0=0.655, z1=1.985, plan=[(0.655, -2.925, 1.228), (0.90, -3.030, 1.120), (1.05, -3.115, 1.034), (1.985, -3.318, 0.820)],
            ep=0.115, charniere=[(0.65, -3.790), (2.0, -3.845)], gouverne=(0.655, 1.985), conge=0.055, arrondi=0.02,
            joints_z=[], rayon_cassure=0.12, trim_z=1.62, marque=("FG1", -3.555, 1.33, 0.26), z_fixe=1.968),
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

        vers_exterieur(mod, F, lambda S: monter_mono(S, F, f), f, **anemo(f))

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
        teintes_poste=dict(Cab_Paroi=(.92, .97, 1.0), Cab_Toile=(.45, .34, .22)),  # gris clair et velours sombre : photo F-GAL-200-003
        nom="asw20", fuselage=FUS_ASW20, couture=0.0, origine=(0, 0.12, -.08), ouvertures=[],
        verrieres=[[(1.86, None), (1.82, -.10), (1.66, -.185), (1.30, -.165), (.90, -.115), (.62, -.075), (.46, .02), (.385, .15), (.365, None)]],
        charnieres=dict(canopy=((0, 1.835, -.095), (-1, 0, 0), 55.0)),
        poste=dict(hanche=(0, 1.02, -.455), oeil=(0, .735, .130), planche=(1.47, -.085), y0=.30, y1=2.08, accoudoir=(-.265, -.300), larg_planche=.44,
                   haut_planche=.26, train=True, volets=True, cote_train=-1, limites=(85, 180, 265, 90), planche_mobile=False,
                   plaquette=("ASW 20", [("VNE", "265 km/h"), ("Rough air", "180 km/h")])),
        aile=dict(
            demi=7.5, z=-.020, diedre=PALIER(R(3.2), 4.45, R(4.8)), bout=[(.05, R(6)), (.06, R(6))], arrondi=.06,
            plan=[(0, .365, .905), (4.45, .336, .690), (7.40, .255, .415), (7.6, .245, .39)],
            profils=[(0, "fx62k131", .144), (4.45, "fx62k131", .144), (7.4, "fx60126", None), (7.6, "fx60126", None)],
            charniere=lambda s: np.interp(s, [.3, 4.45, 7.4], [.835, .800, .740]), volet=(.36, 4.45), aileron=(4.45, 7.38), deb_volet=(11, 38), deb_aileron=(18, 12), suivi_aileron=(8, 8),
            suivi_courbe=[(.35, 1), (1, 1)], etages=2,
            aerofrein=(1.88, 3.14, .585, .046), prof_frein=.085, trim_s=7.12, carenages=[(1.6, .15), (3.7, .15), (5.6, .14)],
            conge=.055, zigzag=(.68, .5, 7.2), joints_s=[], trous=[(2.0, .4), (6.0, .4)], marque=("FG2", 5.6, .33, .30)),
        derive=dict(z0=-.150, z1=1.200, plan=[(-.150, -3.63, .945), (.10, -3.70, .880), (.40, -3.76, .795), (.80, -3.845, .688), (1.20, -3.93, .575)],
                    ep=.13, charniere=[(-.15, -4.262), (1.20, -4.262)], gouverne=(-.150, 1.200), conge=.045, arrondi=.02, rayon_cassure=.10,
                    trim_z=9, marque=("FG2", -4.030, .62, .20), z_fixe=1.185),
        stab=dict(z=1.215, plan=[(0, -3.90, .455), (.5, -3.945, .405), (1.07, -4.00, .338)], ep=.12, charniere=-4.255, gouverne=(.05, 1.03), arrondi=.045),
        prises=[(-1.2, -.06, .004)], salissure=.1)

    f["train"] = dict(y=.32, z=-.575, r=.165, e=.125, y0=.02, y1=.56, hw=.092, recul=.13)

    def extra(mod, F, S):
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
        nom="dg101g", fuselage=fus, couture=-.35, origine=(0, .10, -.02), ouvertures=[],
        verrieres=[[(2.075, None), (2.03, -.150), (1.80, -.185), (1.40, -.175), (.90, -.165), (.54, -.140), (.42, -.05), (.395, .10), (.31, .22), (.20, .31), (.187, None)]],
        charnieres=dict(canopy=((0, 2.050, -.105), (-1, 0, 0), 55.0)),
        poste=dict(hanche=(0, .98, -.375), oeil=(0, .690, .200), planche=(1.43, -.055), y0=.12, y1=2.02, accoudoir=(-.275, -.300), larg_planche=.42,
                   haut_planche=.25, x_console=.205, train=True, limites=(75, 165, 260, 90),
                   plaquette=("DG-101 G", [("VNE", "260 km/h"), ("Aerotow", "165 km/h"), ("Winch launch", "130 km/h")])),
        aile=dict(
            demi=7.5, z=.050, diedre=lambda s: R(3.0) + 0 * s, bout=[(.05, R(3)), (.06, R(3))], arrondi=.06,
            plan=[(0, .284, .945), (4.5, .284, .749), (7.0, .284, .441), (7.6, .284, .36)],
            profils=[(0, "fx61184", None), (4.5, "fx61184", None), (7.4, "fx60126", None), (7.6, "fx60126", None)],
            charniere=lambda s: np.interp(s, [4.49, 7.09], [.752, .668]), aileron=(4.49, 7.09),
            aerofrein=(1.99, 3.50, .545, .046), prof_frein=.100, etages=2, trim_s=7.12, carenages=[(5.7, .15)],
            conge=.060, zigzag=None, joints_s=[], trous=[(2.0, .4), (6.0, .4)], marque=("FG3", 5.6, .33, .30)),
        derive=dict(z0=-.070, z1=1.155, plan=[(-.070, -3.857, .936), (.30, -3.958, .817), (.60, -4.040, .719), (.90, -4.122, .622), (1.155, -4.192, .540)],
                    ep=.125, charniere=[(-.07, -4.328), (1.155, -4.456)], gouverne=(-.070, 1.155), conge=.045, arrondi=.02, rayon_cassure=.08,
                    trim_z=9, marque=("FG3", -4.200, .52, .19), z_fixe=1.140),
        stab=dict(z=1.170, plan=[(0, -4.02, .474), (.55, -4.085, .432), (1.10, -4.20, .318)], ep=.12, charniere=-4.41, gouverne=(.05, 1.06), arrondi=.045),
        prises=[(-1.5, 0, .004)], salissure=-.05)

    f["train"] = dict(y=.163, z=-.440, r=.175, e=.125, y0=-.17, y1=.42, hw=.092, recul=.15)

    def extra(mod, F, S):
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
        nom="discus2c", fuselage=fus, couture=0.0, origine=(0, .10, -.08), ouvertures=[],
        verrieres=[[(1.93, None), (1.88, z(-.17)), (1.68, z(-.225)), (1.30, z(-.175)), (.90, z(-.120)), (.62, z(-.080)), (.46, z(.02)), (.385, z(.15)),
                    (.365, None)]],
        # Verrière basculant sur le côté droit, planche relevable indépendante (essai SoaringNZ du Discus-2c).
        charnieres=dict(canopy=((.262, 1.13, z(-.135)), (0, 1, 0), 80.0)),
        poste=dict(hanche=(0, 1.04, z(-.455)), oeil=(0, .745, z(.130) + .012), planche=(1.48, z(-.10)), y0=.30, y1=2.08, accoudoir=(z(-.265), z(-.300)),
                   larg_planche=.42, haut_planche=.24, x_console=.215, train=True, planche_mobile=False, cotes_verrou=(-1,), poignee_avant=True, limites=(90, 200, 280, 100),
                   plaquette=("Discus-2c", [("Span", "15 / 18 m"), ("VNE", "280 km/h")])),
        aile=dict(
            demi=9.0, z=-.005, diedre=PALIER(R(3.0), 5.0, R(3.6)), bout=[(.10, R(35)), (.09, R(74)), (.33, R(80))],
            arrondi=.05, rayon_cassure=.25,
            plan=[(0, .335, .800), (3.6, .323, .740), (5.9, .250, .620), (7.6, .125, .470), (8.65, -.020, .335), (8.90, -.070, .275), (9.35, -.235, .125)],
            profils=[(0, "hq3014", .140), (7.6, "hq3014", .135), (9.3, "hq3014", .12)],
            charniere=lambda s: np.interp(s, [5.0, 8.5], [.800, .770]), aileron=(5.05, 8.40),
            aerofrein=(2.10, 3.55, .560, .046), prof_frein=.082, etages=2, trim_s=8.72, carenages=[(6.4, .14)],
            conge=.050, zigzag=(.72, .5, 8.4), joints_s=[5.0], trous=[], marque=("FG4", 5.9, .33, .28)),
        derive=dict(z0=-.150, z1=1.120, plan=[(-.150, -3.50, .960), (.10, -3.60, .870), (.40, -3.685, .765), (.80, -3.79, .640), (1.12, -3.87, .545)],
                    ep=.13, charniere=[(-.15, -4.130), (1.12, -4.178)], gouverne=(-.120, 1.120), conge=.045, arrondi=.02, rayon_cassure=.10,
                    trim_z=9, marque=("FG4", -3.950, .58, .19), z_fixe=1.105),
        stab=dict(z=1.135, plan=[(0, -3.85, .420), (.6, -3.885, .370), (1.05, -3.945, .290), (1.25, -3.99, .225)], ep=.12, charniere=-4.165,
                  gouverne=(.05, 1.18), arrondi=.05),
        prises=[(-1.2, -.06, .004)], salissure=.1)

    f["train"] = dict(y=.31, z=-.525, r=.165, e=.115, y0=.0, y1=.55, hw=.086, recul=.14)

    def extra(mod, F, S):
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
    kz = .877 / .860
    # Profil et largeurs mesurés sur le trois-vues du constructeur (89,7 px/m) : (distance au nez, dessus, dessous, demi-largeur).
    rel = [(0, 0, 0, 0), (.05, .068, -.066, .058), (.10, .102, -.103, .080), (.20, .160, -.145, .115), (.35, .228, -.190, .160), (.50, .290, -.223, .195),
           (.75, .372, -.267, .247), (1.0, .443, -.291, .284), (1.25, .500, -.301, .308), (1.5, .540, -.291, .320), (1.75, .562, -.262, .318), (2.0, .567, -.226, .300),
           (2.25, .560, -.184, .276), (2.5, .535, -.140, .246), (2.75, .497, -.098, .218), (3.0, .457, -.060, .196), (3.25, .424, -.026, .176), (3.5, .392, -.002, .158),
           (4.0, .338, .032, .130), (4.5, .302, .053, .110), (5.0, .275, .067, .096), (5.5, .256, .078, .084), (6.0, .242, .089, .074), (6.4, .232, .098, .064),
           (6.70, .222, .106, .052)]
    zc = lambda d: np.interp(d, [0, .3, 1.0, 1.75, 2.75, 3.5, 6.8], [0, .02, .09, .165, .20, .19, .165])
    fus = [(2.444 - d, a - .314, b - .314, w, float(zc(d)) - .314, 2 + .06 * min(d, 1), 2 + .35 * np.exp(-((d - 1.3) / .8) ** 2)) for d, a, b, w in rel]
    z = lambda v: -.12 + (v + .12) * kz
    f = dict(
        # Habitacle gris sombre, sellerie bordeaux et noire : photos 31-Mi-Cockpit-001 à 006.
        teintes_poste=dict(Cab_Paroi=(.30, .31, .33), Cab_Toile=(3.2, .22, .16), Cab_Gris=(.105, .110, .118), Cab_Moquette=(.8, .8, .8)), bordure="Cab_Cuir",
        nom="ash31mi", fuselage=fus, couture=0.0, origine=(0, .08, -.08), ouvertures=[],
        verrieres=[[(2.00, None), (1.95, z(-.17)), (1.72, z(-.225)), (1.32, z(-.175)), (.92, z(-.120)), (.64, z(-.080)), (.48, z(.02)), (.405, z(.15)),
                    (.385, None)]],
        charnieres=dict(canopy=((0, 1.975, -.085), (-1, 0, 0), 56.0)),
        poste=dict(hanche=(0, 1.06, z(-.455)), oeil=(0, .765, z(.130)), planche=(1.52, z(-.085)), y0=.32, y1=2.14, accoudoir=(z(-.265), z(-.300)),
                   larg_planche=.44, haut_planche=.27, deux_poignees=True, console_moteur=True, train=True, volets=True, planche_mobile=True, limites=(90, 200, 270, 100),
                   plaquette=("ASH 31 Mi", [("Span", "18 / 21 m"), ("VNE", "270 km/h")])),
        aile=dict(
            demi=10.5, z=-.005, diedre=PALIER(R(2.8), 6.04, R(6.2)), bout=[(.10, R(38)), (.09, R(76)), (.42, R(82))], arrondi=.05, rayon_cassure=.25,
            plan=[(0, .345, .790), (4.6, .325, .710), (7.6, .270, .565), (9.4, .185, .410), (10.2, .095, .300), (10.42, .045, .250), (10.95, -.150, .120)],
            profils=[(0, "du86137_25", .130), (9.4, "du86137_25", .130), (11, "du86137_25", .12)],
            charniere=lambda s: np.interp(s, [.3, 6.0, 10.0], [.850, .835, .790]), volet=(.36, 6.04), aileron=(6.04, 10.02), deb_volet=(12, 38), deb_aileron=(18, 12), suivi_aileron=(10, 8),
            suivi_courbe=[(.35, .8), (1, .8)], etages=2,
            aerofrein=(2.45, 3.95, .600, .044), prof_frein=.075, trim_s=10.30, carenages=[(3.0, .13), (7.6, .13)],
            conge=.050, zigzag=(.74, .5, 10), joints_s=[6.04], trous=[], marque=("FG5", 7.2, .33, .28)),
        derive=dict(z0=-.150, z1=1.180, plan=[(-.150, -3.640, .960), (.05, -3.722, .885), (.40, -3.800, .808), (.80, -3.879, .731), (1.18, -3.954, .658)],
                    ep=.13, charniere=[(-.15, -4.322), (1.18, -4.412)], gouverne=(-.150, 1.165), conge=.045, arrondi=.02, rayon_cassure=.10,
                    trim_z=9, marque=("FG5", -4.095, .60, .20), z_fixe=1.165),
        stab=dict(z=1.195, plan=[(0, -3.955, .470), (.7, -4.000, .405), (1.2, -4.065, .315), (1.425, -4.110, .245)], ep=.12, charniere=-4.300,
                  gouverne=(.05, 1.35), arrondi=.05),
        prises=[(-1.9, -.06, .004)], salissure=.1)

    f["train"] = dict(y=.552, z=-.712, r=.180, e=.125, y0=.030, y1=.720, hw=.092, recul=.310, avance=.100, manivelle=.055, portee=.045, angle_manivelle=241)
    # Baie, mât et hélice : cotes relevées sur le même plan (voir pieces/moteur.py).
    f["moteur"] = dict(y0=-.136, y1=-1.940, h0=.166, h1=.078, pivot=(-.262, .080), L=.915, avant=.084, couche=11.0, verin=(-.700, -.075), x_verin=-.045)

    def extra(mod, F, S):
        roue(mod, "wheel_tail", (0, -4.115, -.180), .100, .060, n=32)
        sonde_derive(mod, (0, -3.95, .90), .30)
        pitot_nez(mod, F, F.y_nez, float(F.lignes(np.array(F.y_nez))[3]))
        crochet(mod, F, .80)
        fil_laine(mod, F, 1.80, .12)
        hublot(mod, F, [(1.22, z(-.075)), (1.02, z(-.055)), (1.02, z(.055)), (1.22, z(.030))], -1)

    f["extra"] = extra
    f["ouvertures"].append((-4.230, -4.000, .036, .03))
    return mono(f, (.10, .14, .20), incl=19, ech=.94)


def dg500():
    """DG-500/22 Elan : envergure 22,0 m, surface 18,29 m2, longueur 8,66 m, volets, train rentrant (EASA TCDS A.233, indice 05).

    Coupes et contours : relevés à l'échelle sur la photo de profil « DG 500 Anflug Hellenhagen » (Wikimedia Commons, repère
    photographique seul), nez en y = 3,0. Largeurs, plan d'aile intermédiaire et plan horizontal : estimés."""
    fus = [  # y, dessus, dessous, demi-largeur, z maître-couple, exposants
        (3.000, .000, .000, .000, .000, 2, 2), (2.950, .052, -.040, .052, .004, 2, 2), (2.800, .110, -.078, .112, .012, 2, 2.05),
        (2.600, .188, -.110, .174, .024, 2, 2.1), (2.300, .372, -.145, .246, .060, 2, 2.2), (2.000, .535, -.165, .288, .105, 2.05, 2.3),
        (1.600, .690, -.178, .330, .160, 2.1, 2.4), (1.200, .790, -.176, .352, .215, 2.1, 2.45), (.800, .832, -.160, .355, .265, 2.1, 2.45),
        (.400, .840, -.128, .340, .305, 2.1, 2.35), (.000, .812, -.082, .312, .335, 2.05, 2.2), (-.400, .755, -.022, .272, .350, 2, 2.1),
        (-.800, .692, .045, .232, .356, 2, 2.05), (-1.200, .640, .105, .198, .360, 2, 2), (-1.600, .600, .150, .172, .363, 2, 2),
        (-2.000, .570, .182, .152, .366, 2, 2), (-2.800, .528, .212, .126, .364, 2, 2), (-3.600, .497, .228, .104, .360, 2, 2),
        (-4.400, .470, .242, .080, .356, 2, 2), (-5.000, .450, .254, .058, .353, 2, 2), (-5.250, .440, .262, .046, .352, 2, 2)]
    f = dict(
        teintes_poste=dict(Cab_Paroi=(.95, .96, .97), Cab_Toile=(.75, .80, .85)),
        nom="dg500", fuselage=fus, couture=-.55, origine=(0, -.03, .33), ouvertures=[], n_q=142,
        verrieres=[[(2.60, None), (2.56, .130), (2.44, .118), (2.20, .170), (1.80, .262), (1.48, .322), (1.375, .375), (1.350, .52), (1.345, .66), (1.342, None)],
                   [(1.290, None), (1.293, .66), (1.288, .52), (1.265, .385), (1.18, .348), (.85, .392), (.58, .428), (.44, .495), (.33, .64), (.24, .76), (.20, None)]],
        noeuds_verriere=["canopy", "canopy_rear"],
        # Verrières articulées à droite : poignée blanc-rouge à gauche, largage rouge à droite (manuel DG-500 Orion, 7.15).
        charnieres=dict(canopy=((.300, 1.95, .225), (0, 1, 0), 80.0), canopy_rear=((.350, .75, .405), (0, 1, 0), 80.0)),
        poste=dict(hanche=(0, 1.640, .000), oeil=(0, 1.365, .605), planche=(2.075, .235), y0=1.33, y1=2.80, accoudoir=(.150, .130), larg_planche=.42,
                   haut_planche=.25, x_console=.225, train=True, volets=True, limites=(90, 197, 270, 100), poignee_avant=True, cotes_verrou=(-1,),
                   crans=(0, .2, .4, .6, .8, 1), cran_neutre=.4, plafond=.62,
                   plaquette=("DG-500/22", [("VNE", "270 km/h"), ("Rough air", "197 km/h"), ("Winch", "140 km/h")])),
        poste_arriere=dict(hanche=(0, .640, .130), oeil=(0, .400, .720), planche=(1.120, .405), y0=.12, y1=1.30, y_plancher=1.21, y_pedales=1.375, accoudoir=(.265, .265), larg_planche=.42,
                           haut_planche=.24, x_console=.235, train=True, volets=True, poignee_avant=True, cotes_verrou=(-1,), x_pedales=.236,
                           incl=6, crans=(0, .2, .4, .6, .8, 1), cran_neutre=.4),
        aile=dict(
            demi=11.0, z=.405, diedre=PALIER(R(3.0), 6.20, R(3.6)), bout=[(.10, R(4)), (.10, R(4))], arrondi=.10, arrondi_ba=.65,
            plan=[(0, .315, 1.060), (6.20, .262, .880), (8.60, .205, .670), (10.60, .110, .430), (11.10, .070, .330)],
            profils=[(0, "fx62k131", .170), (6.20, "fx62k131", .165), (10.6, "fx60126", None), (11.2, "fx60126", None)],
            charniere=lambda s: np.interp(s, [.3, 6.2, 10.6], [.835, .825, .770]), volet=(.42, 6.20), aileron=(6.20, 10.52),
            deb_volet=(10, 15), deb_aileron=(20, 12), suivi_aileron=(8, 8), suivi_courbe=[(.667, 1), (1, 1)], etages=2,
            aerofrein=(3.05, 4.62, .540, .050), prof_frein=.105, trim_s=10.62, carenages=[(2.4, .15), (5.0, .15), (7.4, .14), (9.4, .13)],
            conge=.075, zigzag=(.70, .6, 10.5), joints_s=[8.60], trous=[(3.0, .4), (8.2, .4)], marque=("FG6", 6.6, .33, .38), roulette_saumon=.22),
        derive=dict(z0=.300, z1=1.930, plan=[(.300, -4.470, 1.200), (.60, -4.545, 1.105), (1.20, -4.665, .925), (1.930, -4.815, .700)],
                    ep=.13, charniere=[(.300, -5.262), (1.930, -5.215)], gouverne=(.300, 1.930), conge=.060, arrondi=.02, rayon_cassure=.10,
                    trim_z=9, marque=("FG6", -4.960, 1.02, .28), z_fixe=1.912),
        stab=dict(z=1.945, plan=[(0, -4.695, .720), (.7, -4.765, .620), (1.4, -4.850, .490), (1.68, -4.895, .420)], ep=.12, charniere=-5.230,
                  gouverne=(.06, 1.62), arrondi=.05),
        bandes=[bande_laterale([(.42, .318, .372), (1.30, .245, .295), (2.40, .060, .090), (2.90, -.002, .004)]), nez_colore(2.86)],
        prises=[(-2.4, .37, .004)], panneaux=[(-.55, .60, .05)], salissure=-.35)
    f["train"] = dict(y=.00, z=-.215, r=.190, e=.150, y0=-.345, y1=.300, hw=.106, recul=.13, avance=.080)
    c, a = f["poste"], f["poste_arriere"]
    c["detail"] = detail_mono(f)
    c["pilotes"] = [dict(h=c["hanche"], ech=.95, incl=12, y_max=c["planche"][0] - .015, nom="pilot", chemise=(.05, .12, .30), noeud="cockpit_tub_pilot_front"),
                    dict(h=a["hanche"], ech=.93, incl=6, y_max=a["planche"][0] + .02, nom="copilot", chemise=(.45, .42, .36), noeud="cockpit_tub_pilot_rear")]

    def extra(mod, F, S):
        # Roue de nez carénée (260 x 85) et roulette de queue (200 x 50) : TCDS et manuel DG-500 Orion.
        roue(mod, "wheel_nose", (0, 2.255, -.165), .130, .085, n=40)
        roue(mod, "wheel_tail", (0, -4.980, .245), .100, .050, n=32)
        sonde_derive(mod, (0, -4.62, 1.45), .32)
        pitot_nez(mod, F, F.y_nez, 0.0)
        crochet(mod, F, 2.74, nom="tow_hook_nose")
        crochet(mod, F, .40)
        fil_laine(mod, F, 2.40, .13)
        hublot(mod, F, [(1.86, .285), (1.64, .325), (1.64, .455), (1.86, .420)], -1)
        hublot(mod, F, [(1.02, .420), (.82, .440), (.82, .560), (1.02, .555)], -1, noeud="canopy_rear")

    f["extra"] = extra
    f["ouvertures"] += [(2.100, 2.410, .055, .10), (-5.100, -4.860, .032, .05)]
    return f


# ------------------------------------------------------------------------------------------------ versions
# Une version = la fiche du type, puis seulement ce qui change. Envergures et surfaces : fiches de navigabilité EASA (A.233
# DG-500, A.538 ASH 31 Mi, A.221 ASK 21, A.049 Discus-2c, ASW 20). Les plans d'aile des versions (cassures, gouvernes) sont
# estimés : aucun trois-vues coté n'a été consulté pour elles.

# Ailette du DG-500/20 et de l'ASH 31 (la même en 18 et 21 m : prospectus Schleicher).
AILETTE = [(.10, R(38)), (.09, R(76)), (.42, R(82))]


def version(base, nom, aile=(), **reste):
    def f():
        S = base()
        S["nom"] = nom
        S["aile"].update(dict(aile))
        S.update(reste)
        return S

    return f


def plaquette(S, titre, lignes):
    for cle in ("poste", "poste_arriere"):
        if cle in S:
            S[cle]["plaquette"] = (titre, lignes)


def dg500_20():
    """DG-500/20 Elan : 20,0 m, 17,59 m2, quatre tronçons à ailettes, volets (EASA A.233, section C)."""
    S = version(dg500, "dg500_20", dict(
        demi=10.0, diedre=PALIER(R(3.0), 6.20, R(3.6)), bout=AILETTE, arrondi=.05, arrondi_ba=.45, rayon_cassure=.22,
        plan=[(0, .315, 1.060), (6.20, .262, .880), (8.60, .205, .670), (9.45, .150, .520), (9.70, .085, .370), (9.95, .040, .280),
              (10.45, -.160, .130)],
        profils=[(0, "fx62k131", .170), (6.20, "fx62k131", .165), (9.2, "fx60126", None), (10.6, "fx60126", None)],
        aileron=(6.20, 9.40), trim_s=9.75, carenages=[(2.4, .15), (5.0, .15), (7.4, .14)], zigzag=(.70, .6, 9.4), roulette_saumon=None,
        marque=("FG7", 6.6, .33, .38)))()
    plaquette(S, "DG-500/20", [("VNE", "270 km/h"), ("Rough air", "197 km/h"), ("Span", "20 m")])
    return S


def dg500_trainer():
    """DG-500 Elan Trainer : 18,0 m, 16,65 m2, sans volets ni ailettes, train fixe (rentrant en option) : EASA A.233, section B."""
    S = version(dg500, "dg500_trainer", dict(
        demi=9.0, diedre=lambda s: R(3.0) + 0 * s, bout=[(.10, R(4)), (.10, R(4))], arrondi=.10, arrondi_ba=.65,
        plan=[(0, .315, 1.060), (6.20, .262, .880), (8.60, .190, .610), (9.10, .160, .520)],
        profils=[(0, "fx62k131", .170), (6.20, "fx62k131", .165), (8.6, "fx60126", None), (9.2, "fx60126", None)],
        charniere=lambda s: np.interp(s, [.3, 5.2, 8.8], [.800, .790, .745]), volet=None, aileron=(5.20, 8.55), deb_aileron=(20, 12),
        suivi_aileron=(0, 0), suivi_courbe=[(1, 1)], trim_s=8.65, carenages=[(6.8, .14)], zigzag=(.70, .6, 8.5), joints_s=[],
        trous=[(3.0, .4), (6.4, .4)], marque=("FG8", 5.6, .33, .38)))()
    del S["train"]
    # Roue principale fixe, à demi sortie sous le ventre.
    S["ouvertures"].append((-.215, .215, .088, .20))
    for c in (S["poste"], S["poste_arriere"]):
        c["train"] = c["volets"] = False
        c.pop("crans", None)
        c.pop("cran_neutre", None)
    plaquette(S, "DG-500 Trainer", [("Rough air", "205 km/h"), ("Span", "18 m")])
    avant = S["extra"]

    def extra(mod, F, S):
        avant(mod, F, S)
        roue(mod, "wheel_main", (0, 0.0, -.090), .190, .140, n=44)

    S["extra"] = extra
    return S


def ash31mi_18m():
    """ASH 31 Mi en 18 m : 11,83 m2, mêmes ailettes qu'en 21 m (EASA A.538, prospectus Schleicher)."""
    return version(ash31mi, "ash31mi_18m", dict(
        demi=9.0,
        plan=[(0, .345, .790), (4.6, .325, .710), (7.6, .262, .535), (8.45, .170, .360), (8.72, .095, .300), (8.94, .045, .250),
              (9.47, -.150, .120)],
        profils=[(0, "du86137_25", .130), (8.2, "du86137_25", .130), (9.6, "du86137_25", .12)],
        charniere=lambda s: np.interp(s, [.3, 6.0, 8.5], [.850, .835, .800]), aileron=(6.04, 8.55), trim_s=8.85,
        carenages=[(3.0, .13), (7.4, .13)], zigzag=(.74, .5, 8.6), marque=("FG5", 6.4, .33, .28)))()


def discus2c_15m():
    """Discus-2c en 15 m : 10,58 m2, ailettes (EASA A.049)."""
    return version(discus2c, "discus2c_15m", dict(
        demi=7.5,
        plan=[(0, .335, .800), (3.6, .323, .740), (5.9, .250, .605), (7.0, .120, .420), (7.20, .060, .340), (7.42, -.010, .275),
              (7.87, -.180, .125)],
        profils=[(0, "hq3014", .140), (6.6, "hq3014", .135), (8.0, "hq3014", .12)],
        charniere=lambda s: np.interp(s, [4.3, 7.0], [.800, .770]), aileron=(4.30, 7.05), aerofrein=(1.90, 3.35, .560, .046),
        trim_s=7.30, carenages=[(5.4, .14)], zigzag=(.72, .5, 7.0), joints_s=[], marque=("FG9", 4.6, .33, .28)))()


def asw20_l():
    """ASW 20 L : rallonges de bout d'aile, 16,59 m, 11,05 m2 (EASA, fiche ASW 20 ; constructeur)."""
    return version(asw20, "asw20_l", dict(
        demi=8.295,
        plan=[(0, .365, .905), (4.45, .336, .690), (7.40, .262, .425), (8.20, .235, .320), (8.45, .225, .290)],
        profils=[(0, "fx62k131", .144), (4.45, "fx62k131", .144), (7.4, "fx60126", None), (8.5, "fx60126", None)],
        charniere=lambda s: np.interp(s, [.3, 4.45, 7.4], [.835, .800, .740]), trim_s=7.95, zigzag=(.68, .5, 8.0),
        trous=[(2.0, .4), (6.0, .4)]))()


def asw20_w():
    """ASW 20 avec les ailettes du kit tiers Lindner (TN 37, cité au manifeste). Leur forme exacte n'est pas publiée :
    ailettes génériques plus courtes que celles de l'ASH 31, estimées."""
    return version(asw20, "asw20_w", dict(
        bout=[(.08, R(36)), (.07, R(74)), (.28, R(80))], arrondi=.04, rayon_cassure=.18,
        plan=[(0, .365, .905), (4.45, .336, .690), (7.05, .262, .445), (7.45, .200, .340), (7.60, .130, .260), (7.95, -.040, .120)],
        profils=[(0, "fx62k131", .144), (4.45, "fx62k131", .144), (7.2, "fx60126", None), (8.1, "fx60126", None)],
        aileron=(4.45, 7.05), trim_s=7.45, zigzag=(.68, .5, 7.0), roulette_saumon=None,
        trous=[(2.0, .4), (6.0, .4)]))()


def ask21_mi():
    """ASK 21 Mi : 17 m, moteur rotatif IAE50R-AA derrière l'aile, hélice AS2F1-1/R153-92-N1 sur mât escamotable (EASA A.221,
    section B) — le même couple moteur-hélice que l'ASH 31 Mi. Cotes de la baie : estimées."""
    S = ask21()
    S["nom"] = "ask21_mi"
    S["moteur"] = dict(y0=.02, y1=-1.78, h0=.160, h1=.078, pivot=(-.106, .895), L=.925, avant=.084, couche=8.0, verin=(-.544, .810), x_verin=-.045)
    return S


# Nom du modèle -> fiche ; l'ASK 21 d'abord : c'est la référence de qualité.
FICHES = dict(ask21=ask21, dg500=dg500, discus2c=discus2c, asw20=asw20, dg101g=dg101g, ash31mi=ash31mi,
              ask21_mi=ask21_mi, dg500_20=dg500_20, dg500_trainer=dg500_trainer, discus2c_15m=discus2c_15m, asw20_l=asw20_l,
              asw20_w=asw20_w,
              ash31mi_18m=ash31mi_18m)
# Versions dont le poste diffère de celui du type de base ; les autres reprennent son fichier de poste.
POSTES_PROPRES = {"ask21", "dg500", "discus2c", "asw20", "dg101g", "ash31mi", "dg500_20", "dg500_trainer"}
TEINTES = dict(ask21=(0.55, 0.018, 0.022), dg500=(0.62, 0.055, 0.012), discus2c=(0.02, 0.10, 0.42), asw20=(0.62, 0.05, 0.02), dg101g=(0.012, 0.13, 0.50),
               ash31mi=(0.010, 0.20, 0.13))
for _v, _base in dict(ask21_mi="ask21", dg500_20="dg500", dg500_trainer="dg500", discus2c_15m="discus2c", asw20_l="asw20", asw20_w="asw20",
                      ash31mi_18m="ash31mi").items():
    TEINTES[_v] = TEINTES[_base]
