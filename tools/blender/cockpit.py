"""Cockpit générique provisoire de planeur monoplace (21 m d'envergure) -> assets/models/cockpit.glb

Lancer :  "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" --background --python tools/blender/cockpit.py
(après `python tools/blender/textures.py`, qui fabrique les textures dans assets/textures/)

Repère Blender : nez +Y, haut +Z, droite +X, mètres, origine = centre de gravité.
Export glTF : (x, y, z) -> (x, z, -y) : nez -Z, haut +Y, droite +X.

ATTENTION : cockpit générique PROVISOIRE, à remplacer par un modèle fait d'après un planeur réel.
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fg_common as C  # noqa: E402
from fg_common import V, Matrix, mat, emit, empty, new_bm  # noqa: E402

DEG = math.radians

# ====================================================================== matériaux
def materiaux():
    m = {}
    m["carbon"] = mat("carbon", (1, 1, 1), rough=0.35, base_tex="carbon_weave.jpg",
                      rough_tex="scratches_roughness_carbon.png", normal_tex="scratches_normal.png",
                      normal_force=0.6)
    m["gelcoat_white"] = mat("gelcoat_white", (0.90, 0.90, 0.87), rough=0.25)
    m["panel_dark"] = mat("panel_dark", (0.035, 0.036, 0.040), rough=0.6,
                          rough_tex="scratches_roughness_panel.png", normal_tex="scratches_normal.png",
                          normal_force=0.8)
    m["panel_dark_worn"] = mat("panel_dark_worn", (0.055, 0.056, 0.060), rough=0.42,
                               normal_tex="scratches_normal.png", normal_force=1.0)
    m["metal_brushed"] = mat("metal_brushed", (0.82, 0.83, 0.85), rough=0.35, metal=1.0)
    m["fabric_harness"] = mat("fabric_harness", (0.50, 0.035, 0.035), rough=0.9)
    m["fabric_seat"] = mat("fabric_seat", (0.055, 0.057, 0.065), rough=0.95)
    m["glass"] = mat("glass", (0.90, 0.96, 0.97), rough=0.02, ior=1.5, transmission=1.0,
                     rough_tex="scratches_roughness.png", normal_tex="scratches_normal.png",
                     normal_force=0.35)
    m["rubber"] = mat("rubber", (0.018, 0.018, 0.019), rough=0.85)
    m["dial_face"] = mat("dial_face", (0.008, 0.008, 0.010), rough=0.5)
    m["needle_white"] = mat("needle_white", (0.95, 0.95, 0.92), rough=0.45, emission=(1, 1, 1),
                            emission_force=0.3)
    m["release_yellow"] = mat("release_yellow", (0.95, 0.72, 0.02), rough=0.4)
    m["airbrake_blue"] = mat("airbrake_blue", (0.02, 0.10, 0.65), rough=0.4)
    m["button_red"] = mat("button_red", (0.65, 0.02, 0.02), rough=0.4)
    for nom, img in (("asi", "dial_asi.png"), ("alt", "dial_alt.png"), ("vario", "dial_vario.png"),
                     ("compass", "dial_compass.png"), ("slip", "dial_slip.png")):
        m["dial_" + nom] = mat("dial_" + nom, (1, 1, 1), rough=0.35, base_tex=img, extend=True)
    m["compass_rose"] = mat("compass_rose", (1, 1, 1), rough=0.4, base_tex="compass_rose.png", extend=True)
    m["screen_main"] = mat("screen_main", (0.0, 0.0, 0.0), rough=0.3, emission=(1, 1, 1), emission_force=0.8,
                           emission_tex="screen_main.png", extend=True)
    return m


# ====================================================================== profils du cockpit
def interp(tab, y):
    """Interpolation lisse (Hermite monotone, type PCHIP) d'une table [(y, valeur)...]."""
    n = len(tab)
    if y <= tab[0][0]:
        return tab[0][1]
    if y >= tab[-1][0]:
        return tab[-1][1]
    xs = [t[0] for t in tab]
    vs = [t[1] for t in tab]
    d = [(vs[i + 1] - vs[i]) / (xs[i + 1] - xs[i]) for i in range(n - 1)]
    m = [0.0] * n
    m[0], m[-1] = d[0], d[-1]
    for i in range(1, n - 1):
        m[i] = 0.0 if d[i - 1] * d[i] <= 0 else 2 * d[i - 1] * d[i] / (d[i - 1] + d[i])
    for i in range(n - 1):
        if xs[i] <= y <= xs[i + 1]:
            h = xs[i + 1] - xs[i]
            t = (y - xs[i]) / h
            h00, h10 = 2 * t**3 - 3 * t**2 + 1, t**3 - 2 * t**2 + t
            h01, h11 = -2 * t**3 + 3 * t**2, t**3 - t**2
            return h00 * vs[i] + h10 * h * m[i] + h01 * vs[i + 1] + h11 * h * m[i + 1]
    return vs[-1]


# demi-largeur de la cuve / de la base de verrière
WB = [(-0.35, 0.22), (0.0, 0.31), (0.4, 0.34), (1.0, 0.34), (1.3, 0.325), (1.6, 0.295), (1.72, 0.265),
      (2.0, 0.21), (2.3, 0.15)]
# hauteur du bord de cuve (base de verrière) ; au-delà de 1,72 : le becquet / nez
ZB = [(-0.35, 0.14), (0.0, 0.11), (0.2, 0.10), (1.2, 0.12), (1.45, 0.185), (1.72, 0.255), (2.0, 0.19),
      (2.3, 0.10)]
# dessus de la verrière
ZT = [(-0.32, 0.19), (-0.2, 0.40), (0.0, 0.54), (0.3, 0.625), (0.6, 0.64), (0.95, 0.595), (1.25, 0.50),
      (1.50, 0.385), (1.72, 0.255)]
# plancher de la cuve
ZF = [(-0.30, -0.28), (0.0, -0.40), (0.4, -0.44), (1.3, -0.44), (1.7, -0.40), (2.1, -0.33), (2.3, -0.25)]
P_SUPER = 2.6
Y_FRONT = 1.72
Y_REAR = -0.32


def anneau_verriere(y, k=33):
    wb, zb, zt = interp(WB, y), interp(ZB, y), interp(ZT, y)
    pts = []
    for i in range(k):
        th = math.pi * (1 - i / (k - 1))
        c, s = math.cos(th), math.sin(th)
        pts.append(V((wb * math.copysign(abs(c) ** (2 / P_SUPER), c), y,
                      zb + (zt - zb) * abs(s) ** (2 / P_SUPER))))
    return pts


def catmull(pts, sub=4):
    """Lissage Catmull-Rom d'une polyligne (sub points intermédiaires par segment)."""
    pts = [V(p) for p in pts]
    out = []
    n = len(pts)
    for i in range(n - 1):
        p0, p1, p2, p3 = pts[max(i - 1, 0)], pts[i], pts[i + 1], pts[min(i + 2, n - 1)]
        for s in range(sub):
            t = s / sub
            out.append(0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t
                              + (-p0 + 3 * p1 - 3 * p2 + p3) * t ** 3))
    out.append(pts[-1])
    return out


def PL(u, v, y=0.0):
    """Point local du panneau (u droite, v haut, y = profondeur : négatif = vers le pilote)."""
    return V((u, y, v))


# ====================================================================== coque, verrière
def construire_coque(M):
    # ---- vitre (surface + épaisseur par modificateur)
    ys = [Y_FRONT - i * (Y_FRONT - Y_REAR) / 60 for i in range(61)]
    bm = new_bm()
    C.loft(bm, [anneau_verriere(y) for y in ys], ring_closed=False)
    C.orient_outward(bm, V((0, 0.8, 0.3)), outward=True)
    emit("canopy_glass", bm, M["glass"], V((0, 0.8, 0.12)), tile=0.6, solidify=0.005, angle=60)

    # ---- cadre de verrière : arc avant, longerons (sill), arc arrière
    sec = C.circle_section(12, 0.0085, 0.0058)
    bm = new_bm()
    pts = [V((-interp(WB, Y_FRONT) + 2 * interp(WB, Y_FRONT) * i / 12,
              Y_FRONT + 0.018 * (1 - (2 * i / 12 - 1) ** 2), interp(ZB, Y_FRONT) - 0.002)) for i in range(13)]
    C.sweep(bm, pts, sec, 1.0, side=V((0, 1, 0)).cross(V((0, 0, 1))))
    emit("canopy_arch_front", bm, M["carbon"], V((0, Y_FRONT, interp(ZB, Y_FRONT))), tile=0.25)

    for sgn, nom in ((-1, "canopy_rail_left"), (1, "canopy_rail_right")):
        ys_r = [Y_FRONT - i * (Y_FRONT - Y_REAR) / 60 for i in range(61)]
        pts = [V((sgn * (interp(WB, y) + 0.002), y, interp(ZB, y) + 0.002)) for y in ys_r]
        bm = new_bm()
        C.sweep(bm, pts, C.circle_section(12, 0.0095, 0.0075), 1.0, side=V((1, 0, 0)))
        emit(nom, bm, M["carbon"], V((sgn * 0.32, 0.8, 0.12)), tile=0.25)

    bm = new_bm()
    yr = 0.05
    ring = [p + V((0, 0, 0)) for p in anneau_verriere(yr, 25)]
    C.sweep(bm, ring, C.circle_section(12, 0.0075, 0.0085), 1.0, side=V((0, 1, 0)))
    emit("canopy_arch_rear", bm, M["carbon"], V((0, yr, 0.12)), tile=0.25)

    # ---- cuve de cockpit (intérieur gelcoat) : bord à la hauteur de ZB, profil en U
    ys_t = [Y_REAR + i * (2.3 - Y_REAR) / 30 for i in range(31)]
    bm = new_bm()
    rings = []
    for y in ys_t:
        w, zr = interp(WB, y), interp(ZB, y)
        depth = zr - interp(ZF, y)
        ring = []
        for i in range(25):
            th = math.pi * (1 - i / 24)
            c, s = math.cos(th), math.sin(th)
            ring.append(V((w * math.copysign(abs(c) ** (2 / P_SUPER), c), y,
                           zr - depth * abs(s) ** (2 / P_SUPER))))
        rings.append(ring)
    C.loft(bm, rings, ring_closed=False, cap_start="ngon", cap_end="ngon")
    C.orient_outward(bm, V((0, 1.0, -0.1)), outward=False)
    emit("cockpit_tub", bm, M["gelcoat_white"], V((0, 1.0, -0.2)), solidify=0.01, angle=60)

    # ---- plancher carbone (bande centrale légèrement surélevée) + tapis
    bm = new_bm()
    rings = []
    for y in [0.15 + i * (2.15 - 0.15) / 24 for i in range(25)]:
        w, zr = interp(WB, y), interp(ZB, y)
        depth = zr - interp(ZF, y)
        ring = []
        for i in range(9):
            th = math.pi * (0.62 - 0.24 * i / 8)
            c, s = math.cos(th), math.sin(th)
            ring.append(V((-w * math.copysign(abs(c) ** (2 / P_SUPER), c), y,
                           zr - depth * abs(s) ** (2 / P_SUPER) + 0.003)))
        rings.append(ring)
    C.loft(bm, rings, ring_closed=False)
    C.orient_outward(bm, V((0, 1.0, -0.1)), outward=False)
    emit("cockpit_floor", bm, M["carbon"], V((0, 1.0, -0.43)), tile=0.25, angle=60)

    bm = new_bm()
    C.box(bm, (0.26, 0.95, 0.010), Matrix.Translation((0, 1.45, -0.428)), bevel=0.004)
    emit("floor_mat", bm, M["rubber"], V((0, 1.45, -0.428)))

    # ---- nez (becquet) fermant la cuve devant la planche
    bm = new_bm()
    rings = []
    for y in (1.66, 1.72, 1.80, 1.95, 2.10, 2.30):
        w, zr = interp(WB, y), interp(ZB, y)
        crown = 0.03 * min(max((y - 1.72) / 0.4, 0.0), 1.0)
        rings.append([V((w * s, y, zr + crown * (1 - s * s) + 0.002)) for s in [-1 + 0.25 * i for i in range(9)]])
    C.loft(bm, rings, ring_closed=False)
    C.orient_outward(bm, V((0, 2.0, -0.2)), outward=True)
    emit("nose_deck", bm, M["gelcoat_white"], V((0, 2.0, 0.18)), solidify=0.01, angle=60)


# ====================================================================== planche de bord
def construire_planche(M):
    pf = empty("panel_frame", C.PANEL_M, kind="ARROWS", size=0.05)
    P = C.PANEL_M

    def loc(u, v, y=0.0):
        return P @ Matrix.Translation(PL(u, v, y))

    # plaque de la planche (face avant à y = 0, épaisseur vers l'avant du planeur)
    bm = new_bm()
    C.box(bm, (0.536, 0.012, 0.34), Matrix.Translation((0, 0.006, 0.0)), bevel=0.004)
    emit("instrument_panel", bm, M["panel_dark"], P, parent=pf, local=True, tile=0.3)

    # visière anti-éblouissement : plaque débordant vers le pilote, légèrement baissée
    top = C.PANEL_P0 + C.PANEL_V * 0.17 + V((0, 0.018, 0))
    delta = DEG(6)
    W = V((0, -math.cos(delta), -math.sin(delta)))
    Up = V((0, -math.sin(delta), math.cos(delta)))
    half = 0.268
    pts = [top + V((-half, 0, 0))]
    pts.append(top + V((half, 0, 0)))
    for i in range(17):
        u = half - 2 * half * i / 16
        d = 0.125 - 0.050 * (u / half) ** 2
        pts.append(top + V((u, 0, 0)) + W * d)
    bm = new_bm()
    C.extrude_poly(bm, pts, Up * 0.008)
    C.closed_normals(bm)
    bmesh_bevel(bm, 0.0025)
    emit("visor", bm, M["panel_dark"], top, tile=0.3)

    def dial(nom, u, v, r, tex_mat, texture_scale=1.0):
        # disque (cadran) : plan XZ local, normale vers -Y (= vers le pilote)
        bm = new_bm()
        c = bm.verts.new(V((0, 0, 0)))
        n = 48
        ring = [bm.verts.new(V((r * math.cos(2 * math.pi * j / n), 0, r * math.sin(2 * math.pi * j / n))))
                for j in range(n)]
        for j in range(n):
            bm.faces.new((c, ring[j], ring[(j + 1) % n]))
        C.uv_disc(bm, r)
        emit("dial_" + nom, bm, tex_mat, loc(u, v, -0.0006), parent=pf, local=True, uv_done=True,
             extras={"dial_radius_m": r})
        # lunette en relief (anneau)
        ro, h = r + 0.0050, 0.0075
        prof = [(r - 0.0003, 0.0), (ro, 0.0), (ro, h * 0.62), (ro - 0.0013, h), (r + 0.0012, h),
                (r - 0.0003, h * 0.45)]
        bm = new_bm()
        C.lathe(bm, prof, C.rot_to(V((0, -1, 0))), segs=40, closed_profile=True)
        C.closed_normals(bm)
        emit("bezel_" + nom, bm, M["metal_brushed"], loc(u, v, 0.0), parent=pf, local=True)

    def needle(nom, u, v, y, longueur, largeur, theta0, extras, materiau="needle_white", queue=0.25,
               hub=0.0055):
        d = V((math.sin(DEG(theta0)), 0, math.cos(DEG(theta0))))
        p = V((math.cos(DEG(theta0)), 0, -math.sin(DEG(theta0))))
        L = longueur
        pts = [d * L, d * (0.30 * L) + p * largeur, -d * (queue * L) + p * (largeur * 0.7),
               -d * (queue * L) - p * (largeur * 0.7), d * (0.30 * L) - p * largeur]
        bm = new_bm()
        C.extrude_poly(bm, pts, V((0, -0.0012, 0)))
        C.cone(bm, hub, hub, 0.0030, C.rot_to(V((0, -1, 0))) @ Matrix.Translation((0, 0, 0.0007)), segs=16)
        C.closed_normals(bm)
        emit(nom, bm, M[materiau], loc(u, v, y), parent=pf, local=True, extras=extras)

    # ---- rangée haute : badin, variomètre, altimètre (80 mm)
    R80, R57 = 0.0400, 0.0285
    top_v = 0.070
    dial("asi", -0.175, top_v, R80, M["dial_asi"])
    dial("vario", 0.0, top_v, R80, M["dial_vario"])
    dial("alt", 0.175, top_v, R80, M["dial_alt"])
    # ---- rangée basse : compas, bille (57 mm)
    dial("compass", -0.215, -0.055, R57, M["dial_compass"])
    dial("slip", -0.140, -0.055, R57, M["dial_slip"])

    # aiguilles : le repos (rotation locale identité) = début de l'échelle.
    # Rotation autour de l'axe local Z glTF ; sens horaire vu du pilote = angle négatif.
    needle("needle_asi", -0.175, top_v, -0.0022, 0.0355, 0.0022, 210.0,
           {"cadran": "badin", "unite": "km/h", "valeur_repos": 0.0, "valeur_max": 300.0,
            "angle_total_deg": 330.0, "deg_par_unite": 1.1, "sens": "horaire = angle negatif autour de Z local"})
    needle("needle_vario", 0.0, top_v, -0.0022, 0.0355, 0.0022, 135.0,
           {"cadran": "variometre", "unite": "m/s", "valeur_repos": -5.0, "valeur_max": 5.0,
            "angle_total_deg": 270.0, "deg_par_unite": 27.0, "sens": "horaire = angle negatif autour de Z local"})
    needle("needle_alt_long", 0.175, top_v, -0.0022, 0.0365, 0.0020, 0.0,
           {"cadran": "altimetre grande aiguille", "unite": "m", "valeur_repos": 0.0,
            "m_par_tour": 1000.0, "deg_par_unite": 0.36, "sens": "horaire = angle negatif autour de Z local"})
    needle("needle_alt_short", 0.175, top_v, -0.0040, 0.0240, 0.0030, 0.0,
           {"cadran": "altimetre petite aiguille", "unite": "m", "valeur_repos": 0.0,
            "m_par_tour": 10000.0, "deg_par_unite": 0.036, "sens": "horaire = angle negatif autour de Z local"},
           queue=0.0, hub=0.0075)

    # rose du compas : disque texturé qui tourne (cap 0 au repos)
    bm = new_bm()
    c = bm.verts.new(V((0, 0, 0)))
    rr = 0.0235
    n = 40
    ring = [bm.verts.new(V((rr * math.cos(2 * math.pi * j / n), 0, rr * math.sin(2 * math.pi * j / n))))
            for j in range(n)]
    for j in range(n):
        bm.faces.new((c, ring[j], ring[(j + 1) % n]))
    C.uv_disc(bm, rr, 0.84)
    emit("needle_compass", bm, M["compass_rose"], loc(-0.215, -0.055, -0.0020), parent=pf, local=True,
         uv_done=True,
         extras={"cadran": "compas (rose)", "unite": "degres de cap", "valeur_repos": 0.0,
                 "deg_par_unite": 1.0,
                 "sens": "cap h -> rotation de +h degres autour de Z local (anti-horaire vu du pilote)"})

    # bille : petite sphère dans le tube courbe
    bm = new_bm()
    C.sphere(bm, (0.0017, 0.0017, 0.0017), V((0, 0, 0)), segs=10, rings=6)
    emit("slip_ball", bm, M["metal_brushed"], loc(-0.140, -0.055 - 0.0031, -0.0022), parent=pf, local=True,
         extras={"cadran": "bille", "course_x_m": 0.0105})

    # petit écran rectangulaire
    bm = new_bm()
    C.box(bm, (0.162, 0.008, 0.087), Matrix.Translation((0, 0.0, 0.0)), bevel=0.003)
    emit("screen_bezel", bm, M["dial_face"], loc(0.07, -0.055, -0.004), parent=pf, local=True)
    bm = new_bm()
    w, h = 0.075, 0.0375
    vs = [bm.verts.new(V(p)) for p in ((-w, 0, -h), (w, 0, -h), (w, 0, h), (-w, 0, h))]
    bm.faces.new(vs)
    C.uv_rect(bm, 2 * w, 2 * h)
    emit("screen_main", bm, M["screen_main"], loc(0.07, -0.055, -0.0085), parent=pf, local=True,
         uv_done=True, extras={"ecran": "512x256", "texture": "assets/textures/screen_main.png"})

    # radio : petit boîtier + deux boutons
    bm = new_bm()
    C.box(bm, (0.060, 0.016, 0.090), Matrix.Translation((0, 0, 0)), bevel=0.003)
    for k, du in enumerate((-0.015, 0.015)):
        C.cone(bm, 0.0075, 0.0065, 0.010, Matrix.Translation((du, -0.013, -0.02)) @ C.rot_to(V((0, -1, 0))), segs=14)
    emit("radio_box", bm, M["dial_face"], loc(0.215, -0.055, -0.008), parent=pf, local=True)

    # pupitre de commutateurs
    bm = new_bm()
    C.box(bm, (0.40, 0.014, 0.040), Matrix.Translation((0, 0, 0)), bevel=0.003)
    emit("switch_plate", bm, M["panel_dark"], loc(0.0, -0.135, -0.007), parent=pf, local=True)
    bm = new_bm()
    for k in range(8):
        u = -0.168 + 0.048 * k
        base = PL(u, -0.135, -0.014)
        tilt = 0.45 if k % 2 == 0 else -0.45
        tip = base + V((0.0, -0.014, tilt * 0.014))
        C.cone(bm, 0.0045, 0.0045, 0.004, Matrix.Translation(base) @ C.rot_to(V((0, -1, 0))), segs=10)
        C.tube_between(bm, base, tip, 0.0025, 0.0020, segs=8)
        C.sphere(bm, (0.0042, 0.0042, 0.0042), tip, segs=8, rings=5)
    emit("switch_bank", bm, M["metal_brushed"], P, parent=pf, local=True)
    return pf


def bmesh_bevel(bm, off):
    import bmesh
    bmesh.ops.bevel(bm, geom=list(bm.edges), offset=off, offset_type="OFFSET", segments=1, profile=0.5,
                    affect="EDGES")


# ====================================================================== commandes
LEVIER_XY = ((-0.255, 1.26), (-0.255, 1.40), (-0.255, 0.95), (0.255, 1.20), (0.255, 0.98))

def construire_commandes(M):
    # ---- manche : pivot au plancher, repos vertical (l'inclinaison est faite par le code)
    sp = C.STICK_PIVOT
    top = sp + V((0, 0, C.STICK_LEN))
    bm = new_bm()
    C.tube_between(bm, sp, sp + V((0, 0, 0.35)), 0.0115, 0.0105, segs=14)
    C.sphere(bm, (0.018, 0.018, 0.018), sp, segs=12, rings=7)
    emit("stick", bm, M["metal_brushed"], sp,
         extras={"anim": "pivot au plancher ; inclinaison autour de X local (tangage) et Z local (roulis)",
                 "hauteur_m": C.STICK_LEN})
    gb = sp + V((0, 0, 0.30))
    bm = new_bm()
    C.limb(bm, gb, top - V((0, 0, 0.012)), 0.0165, 0.0185, segs=16, cap_seg=3,
           mids=[(0.4, 1.12), (0.75, 1.08)])
    emit("stick_grip", bm, M["rubber"], gb, parent=C.bpy.data.objects["stick"])
    bm = new_bm()
    bpos = top - V((0, 0.0, 0.02)) + V((0, -0.005, 0))
    C.sphere(bm, (0.0075, 0.0075, 0.0045), bpos + V((0, 0.0165, 0.0)), segs=10, rings=5)
    emit("stick_button", bm, M["button_red"], bpos + V((0, 0.0165, 0)), parent=C.bpy.data.objects["stick"])
    bm = new_bm()
    C.cone(bm, 0.050, 0.020, 0.07, Matrix.Translation(sp + V((0, 0, 0.02))), segs=18)
    emit("stick_boot", bm, M["rubber"], sp)

    # ---- palonnier : plaques inclinées sous les pieds, translation le long de Z glTF (= -Y Blender)
    sole_frame = Matrix((V((1, 0, 0)), C.FOOT_DIR, -C.SOLE_N)).transposed().to_4x4()
    for sgn, nom in ((-1, "pedal_left"), (1, "pedal_right")):
        ankle = V((sgn * C.ANKLE_X, C.ANKLE_Y, C.ANKLE_Z))
        centre = ankle + C.FOOT_DIR * 0.09 + C.SOLE_N * 0.076
        Mp = Matrix.Translation(centre) @ sole_frame
        bm = new_bm()
        C.box(bm, (0.105, 0.230, 0.012), Mp, bevel=0.004)
        C.box(bm, (0.105, 0.020, 0.030), Mp @ Matrix.Translation((0, -0.115, 0.012)), bevel=0.004)  # talonnette
        C.tube_between(bm, centre, V((sgn * C.ANKLE_X, 2.06, -0.37)), 0.0095, segs=10)
        C.tube_between(bm, centre + Mp.to_3x3() @ V((0.035, 0.05, 0)), V((sgn * (C.ANKLE_X + 0.035), 2.06, -0.37)),
                       0.0065, segs=8)
        emit(nom, bm, M["metal_brushed"], centre,
             extras={"anim": "translation le long de Z local, +-0,05 m"})
        # semelle caoutchouc (enfant)
        bm = new_bm()
        C.box(bm, (0.095, 0.205, 0.004), Mp @ Matrix.Translation((0, 0.0, 0.0075)), bevel=0.0015)
        emit(nom + "_pad", bm, M["rubber"], centre + C.SOLE_N * -0.0075, parent=C.bpy.data.objects[nom])

    # ---- consoles latérales (profilés trapézoïdaux extrudés dans l'axe Y)
    for sgn, nom in ((-1, "console_left"), (1, "console_right")):
        bm = new_bm()
        poly = [V((sgn * 0.215, 0.72, 0.0)), V((sgn * 0.310, 0.72, 0.0)), V((sgn * 0.285, 0.72, -0.20)),
                V((sgn * 0.215, 0.72, -0.20))]
        C.extrude_poly(bm, poly, V((0, 0.73, 0)))
        C.closed_normals(bm)
        bmesh_bevel(bm, 0.004)
        emit(nom, bm, M["carbon"], V((sgn * 0.26, 1.08, -0.10)), tile=0.25)

    # ---- leviers : (nom, côté x, y du pivot, longueur, matériau, rayon tige, genou)
    def levier(nom, x, y, long_, mname, tilt_deg, knob, extras):
        t = DEG(tilt_deg)
        piv = V((x, y, 0.0))
        d = V((0, -math.sin(t), math.cos(t)))
        tip = piv + d * long_
        bm = new_bm()
        C.tube_between(bm, piv - d * 0.004, tip, 0.0062, 0.0058, segs=10)
        kind = knob[0]
        if kind == "ball":
            C.sphere(bm, (knob[1],) * 3, tip + d * (knob[1] * 0.6), segs=14, rings=8)
        elif kind == "grip":
            C.sphere(bm, (knob[1], knob[1], knob[2]), tip + d * (knob[2] * 0.5), C.rot_to(d).to_3x3(), segs=14, rings=8)
        elif kind == "tbar":
            a = tip + V((0, -0.035, 0)) + d * 0.004
            b = tip + V((0, 0.035, 0)) + d * 0.004
            C.tube_between(bm, a, b, 0.0095, segs=12)
            C.sphere(bm, (0.0095,) * 3, a, segs=10, rings=6)
            C.sphere(bm, (0.0095,) * 3, b, segs=10, rings=6)
        return emit(nom, bm, M[mname], piv, extras=extras)

    levier("airbrake_handle", -0.255, 1.26, 0.12, "airbrake_blue", 20, ("grip", 0.015, 0.030),
           {"anim": "levier : rotation autour de X local", "course_deg": 40.0})
    levier("flap_lever", -0.255, 1.40, 0.11, "panel_dark", 10, ("ball", 0.0155),
           {"anim": "levier : rotation autour de X local", "positions": 5})
    levier("trim_lever", -0.255, 0.95, 0.085, "metal_brushed", 8, ("ball", 0.011),
           {"anim": "levier : rotation autour de X local"})
    levier("gear_lever", 0.255, 1.20, 0.115, "rubber", 12, ("ball", 0.0165),
           {"anim": "levier : rotation autour de X local"})
    levier("ballast_bar", 0.255, 0.98, 0.10, "metal_brushed", 12, ("tbar",),
           {"anim": "barre : rotation autour de X local"})

    # ---- poignée de largage jaune (T) : se déplace de 0,06 m le long de Z local glTF (= -Y Blender)
    piv = V((-0.235, 1.56, -0.125))
    bm = new_bm()
    a, b = piv + V((0, -0.115, 0)), piv
    C.tube_between(bm, a + V((0, 0.004, 0)), b, 0.0055, segs=10)
    C.tube_between(bm, a + V((-0.032, 0, 0)), a + V((0.032, 0, 0)), 0.0105, segs=12)
    C.sphere(bm, (0.0105,) * 3, a + V((-0.032, 0, 0)), segs=10, rings=6)
    C.sphere(bm, (0.0105,) * 3, a + V((0.032, 0, 0)), segs=10, rings=6)
    emit("release_handle", bm, M["release_yellow"], piv,
         extras={"anim": "translation le long de Z local, 0,06 m vers le pilote (+Z glTF)", "course_m": 0.06})

    # ---- supports fixes des leviers + collerettes d'usure (rugosité plus lisse près des poignées)
    bm = new_bm()
    for x, y in LEVIER_XY:
        C.cone(bm, 0.017, 0.015, 0.012, Matrix.Translation((x, y, 0.004)), segs=16)
    C.box(bm, (0.030, 0.030, 0.050), Matrix.Translation((-0.235, 1.575, -0.10)), bevel=0.004)
    emit("lever_mounts", bm, M["metal_brushed"], V((0, 1.1, 0.0)))
    bm = new_bm()
    for x, y in LEVIER_XY:
        C.cone(bm, 0.040, 0.040, 0.0012, Matrix.Translation((x, y, 0.0006)), segs=20)
    emit("console_wear", bm, M["panel_dark_worn"], V((0, 1.1, 0.0)), tile=0.25)


# ====================================================================== siège, harnais
def construire_siege(M):
    Mback = Matrix((V((1, 0, 0)), C.FB, C.T_AX)).transposed().to_4x4()
    # coussin d'assise
    bm = new_bm()
    C.box(bm, (0.40, 0.50, 0.05), Matrix.Translation((0, 1.12, -0.360)) @ Matrix.Rotation(DEG(6), 4, "X"),
          bevel=0.016, seg=3)
    emit("seat_pan", bm, M["fabric_seat"], V((0, 1.12, -0.360)))
    # dossier
    Mb = Matrix.Translation(C.torso_point(0.30, 0, -0.130)) @ Mback
    bm = new_bm()
    C.box(bm, (0.38, 0.045, 0.62), Mb, bevel=0.016, seg=3)
    emit("seat_back", bm, M["fabric_seat"], C.torso_point(0.30, 0, -0.130))
    # coque carbone : fond, dossier, ailes
    bm = new_bm()
    C.box(bm, (0.44, 0.60, 0.014), Matrix.Translation((0, 1.10, -0.395)) @ Matrix.Rotation(DEG(6), 4, "X"),
          bevel=0.005)
    C.box(bm, (0.44, 0.020, 0.72), Matrix.Translation(C.torso_point(0.32, 0, -0.165)) @ Mback, bevel=0.006)
    for sgn in (-1, 1):
        C.box(bm, (0.030, 0.62, 0.130), Matrix.Translation((sgn * 0.215, 1.07, -0.305)) @ Matrix.Rotation(DEG(6), 4, "X"),
              bevel=0.008)
        C.box(bm, (0.030, 0.020, 0.45), Matrix.Translation(C.torso_point(0.33, sgn * 0.215, -0.14)) @ Mback,
              bevel=0.006)
    emit("seat_shell", bm, M["carbon"], V((0, 1.05, -0.33)), tile=0.25)
    # appui-tête
    bm = new_bm()
    Mh = Matrix.Translation((0, 0.658, 0.445)) @ Matrix.Rotation(DEG(18), 4, "X")
    C.box(bm, (0.20, 0.055, 0.16), Mh, bevel=0.02, seg=3)
    emit("headrest", bm, M["fabric_seat"], V((0, 0.658, 0.445)))
    bm = new_bm()
    for sgn in (-1, 1):
        C.tube_between(bm, V((sgn * 0.06, 0.62, 0.36)), V((sgn * 0.06, 0.64, 0.45)), 0.008, segs=8)
    C.box(bm, (0.14, 0.04, 0.05), Matrix.Translation((0, 0.60, 0.33)) @ Matrix.Rotation(DEG(27), 4, "X"), bevel=0.006)
    emit("headrest_post", bm, M["metal_brushed"], V((0, 0.62, 0.38)))

    # harnais 4 points
    bm = new_bm()
    sec = [(-0.0225, -0.0025), (0.0225, -0.0025), (0.0225, 0.0025), (-0.0225, 0.0025)]
    bx = V((0, 0, 0))
    buckle = C.torso_point(0.165, 0, C.torso_surface(0.165, 0, True) + 0.010)
    for sgn in (-1, 1):
        x = sgn * 0.085
        path = [C.torso_point(0.545, x * 0.8, -0.20),
                C.torso_point(0.50, x, C.torso_surface(0.50, x, False) - 0.012),
                C.torso_point(0.48, x * 1.05, 0.0),
                C.torso_point(0.45, x, C.torso_surface(0.45, x, True) + 0.010),
                C.torso_point(0.32, x * 0.8, C.torso_surface(0.32, x * 0.8, True) + 0.010),
                C.torso_point(0.20, x * 0.45, C.torso_surface(0.20, x * 0.45, True) + 0.010),
                buckle + V((sgn * 0.012, 0, 0))]
        C.sweep(bm, catmull(path, 4), sec, 1.0, side=V((1, 0, 0)), cap="ngon")
        lap = [C.torso_point(0.01, sgn * 0.215, -0.07),
               C.torso_point(0.05, sgn * 0.185, C.torso_surface(0.05, sgn * 0.185, True) + 0.012),
               C.torso_point(0.11, sgn * 0.12, C.torso_surface(0.11, sgn * 0.12, True) + 0.010),
               buckle + V((sgn * 0.016, 0, -0.004))]
        C.sweep(bm, catmull(lap, 5), sec, 1.0, side=V((1, 0, 0)), cap="ngon")
    emit("harness_straps", bm, M["fabric_harness"], buckle, tile=0.3)
    bm = new_bm()
    C.lathe(bm, [(0.0, 0.0), (0.030, 0.0), (0.032, 0.004), (0.030, 0.008), (0.0, 0.008)],
            Matrix.Translation(buckle + C.FB * 0.002) @ C.rot_to(C.FB),
            segs=24, apex_start=True, apex_end=True)
    C.closed_normals(bm)
    emit("harness_buckle", bm, M["metal_brushed"], buckle)


# ====================================================================== repères (noeuds vides)
def construire_reperes():
    empty("eye", C.EYE, kind="SPHERE", size=0.03,
          extras={"info": "point d'oeil du pilote ; -Z local (glTF) = avant du planeur"})
    empty("yaw_string_anchor", V((0, 1.62, 0.312)), kind="PLAIN_AXES", size=0.03,
          extras={"info": "attache du fil de laine ; -Z local (glTF) = avant du planeur"})
    empty("pilot_seat_origin", C.SEAT_ORIGIN, kind="ARROWS", size=0.05,
          extras={"info": "origine du siege (surface d'assise sous les hanches du pilote)"})


def main():
    C.reset()
    M = materiaux()
    construire_coque(M)
    construire_planche(M)
    construire_commandes(M)
    construire_siege(M)
    construire_reperes()
    chemin = os.path.join(C.MODELES, "cockpit.glb")
    C.export_glb(chemin)
    print("TRIANGLES cockpit :", C.triangles())
    print("OBJETS :", len(C.bpy.data.objects))


main()
