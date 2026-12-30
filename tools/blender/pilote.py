"""Corps de pilote assis (adulte moyen, chemise bleue et pantalon sombre, tête nue stylisée) -> assets/models/pilote.glb

Lancer :  "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" --background --python tools/blender/pilote.py

Même repère que le cockpit (Blender : nez +Y, haut +Z, droite +X, origine = centre de gravité du planeur).
La pose assise est cuite dans la géométrie (cinématique inverse calculée par le script) ; chaque noeud a sa
rotation locale identité et son origine sur l'articulation : le code fait tourner les noeuds autour de ces
origines à partir de la pose de repos.
Forme neutre et stylisée, sans visage : aucune ressemblance avec une personne réelle.
"""
import math
import os
import sys

import bmesh
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fg_common as C  # noqa: E402
from fg_common import V, Matrix, mat, emit, empty, new_bm  # noqa: E402

L_ARM_UP, L_ARM_LO = 0.30, 0.27
L_THIGH, L_SHIN = 0.44, 0.43


def materiaux():
    return {
        # couleurs linéaires : pantalon clair pour que les jambes se détachent du siège dans l'ombre du poste
        "shirt": mat("pilot_shirt", (0.10, 0.14, 0.23), rough=0.95),
        "trousers": mat("pilot_trousers", (0.185, 0.160, 0.118), rough=0.95),
        "skin": mat("pilot_skin", (0.40, 0.22, 0.145), rough=0.55),
        "hair": mat("pilot_hair", (0.07, 0.055, 0.045), rough=0.7),
        "shoes": mat("pilot_shoes", (0.045, 0.045, 0.050), rough=0.6),
        "watch": mat("pilot_watch", (0.025, 0.027, 0.030), rough=0.25, metal=0.6),
    }


def posture():
    """Positions des articulations (monde) : cinématique inverse des bras et des jambes."""
    P = {}
    # mains : la droite serre le manche (vertical, au plancher), la gauche tient la poignée d'aérofreins
    fist_r = V((0.0, C.STICK_PIVOT.y, 0.055))
    t = math.radians(C.AIRBRAKE_TILT)
    knob = C.AIRBRAKE_PIVOT + V((0, -math.sin(t), math.cos(t))) * (C.AIRBRAKE_LEN + 0.015)
    P["fist"] = {1: fist_r, -1: knob}
    P["wrist"] = {1: fist_r + V((0.032, -0.068, 0.030)), -1: knob + V((-0.012, -0.070, 0.040))}
    for sgn in (-1, 1):
        sh = C.torso_point(0.452, sgn * C.SHOULDER_X, -0.004)
        P[("sh", sgn)] = sh
        P[("el", sgn)] = C.two_bone(sh, P["wrist"][sgn], L_ARM_UP, L_ARM_LO, V((sgn * 0.25, -0.3, -0.9)))
        hip = V((sgn * C.HIP_X, C.HIP.y, C.HIP.z))
        ank = V((sgn * C.ANKLE_X, C.ANKLE_Y, C.ANKLE_Z))
        P[("hip", sgn)] = hip
        P[("kn", sgn)] = C.two_bone(hip, ank, L_THIGH, L_SHIN, V((sgn * 0.12, 0.0, 1.0)))
        P[("an", sgn)] = ank
    return P


def main():
    C.reset()
    M = materiaux()
    P = posture()
    X = V((1, 0, 0))
    rot_trunk = Matrix((X, C.FB, C.T_AX)).transposed()          # colonnes : X, devant, axe du tronc
    root = empty("pilot_root", V((0, 0, 0)), kind="PLAIN_AXES", size=0.05)
    empty("eye", C.EYE, parent=root, kind="SPHERE", size=0.03,
          extras={"info": "point d'oeil ; -Z local (glTF) = avant du planeur"})
    empty("pilot_seat_origin", C.SEAT_ORIGIN, parent=root, kind="ARROWS", size=0.05,
          extras={"info": "origine du siege : le bassin du pilote est 0,115 m au-dessus"})

    # ---- bassin (pantalon)
    bm = new_bm()
    C.sphere(bm, (0.178, 0.125, 0.080), C.HIP - C.FB * 0.010 - C.T_AX * 0.030, rot_trunk, segs=18, rings=10)
    C.closed_normals(bm)
    pelvis = emit("pelvis", bm, M["trousers"], C.HIP, parent=root,
                  extras={"anim": "racine du corps assis ; les jambes et le tronc en dépendent"})

    # ---- tronc (chemise) : sections elliptiques le long de l'axe, de la taille aux épaules
    bm = new_bm()
    rings = []
    n_s = 16
    for i in range(n_s + 1):
        s = 0.04 + (0.505 - 0.04) * i / n_s
        rx, rf, off = C.section_at(s)
        c = C.torso_point(s, 0, off)
        rings.append([c + X * a + C.FB * b for a, b in C.superellipse(24, rx, rf, C.SUPER_P)])
    C.loft(bm, rings, True, False, "fan", "fan")
    C.closed_normals(bm)
    torso = emit("torso", bm, M["shirt"], C.HIP, parent=pelvis,
                 extras={"anim": "pivot a la taille (bassin) ; tete, bras en enfants"})

    # ---- tête : pivot à la base du cou ; cou + crâne + oreilles ; cheveux en enfant
    bm = new_bm()
    C.limb(bm, C.NECK + V((0, 0, -0.01)), V((0.0, 0.795, 0.345)), 0.054, 0.048, segs=14, cap_seg=2)
    C.sphere(bm, (0.078, 0.0955, 0.117), C.HEAD_C, segs=20, rings=14)
    for sgn in (-1, 1):
        C.sphere(bm, (0.010, 0.020, 0.030), C.HEAD_C + V((sgn * 0.077, -0.004, -0.012)), segs=8, rings=6)
    C.closed_normals(bm)
    head = emit("head", bm, M["skin"], C.NECK, parent=torso,
                extras={"anim": "pivot au cou", "masquer_en_vue_subjective": True,
                        "point_oeil": "0, 0.90, 0.42 (Blender)"})
    bm = new_bm()
    hc = C.HEAD_C + V((0, -0.004, 0.003))
    C.sphere(bm, (0.0815, 0.0985, 0.1195), hc, segs=32, rings=22)
    # coupe nette par un plan incliné (ligne des cheveux : haute devant, basse derrière)
    nrm = V((0, -0.5, 1.0)).normalized()
    bmesh.ops.bisect_plane(bm, geom=list(bm.verts) + list(bm.edges) + list(bm.faces), dist=0.0005,
                           plane_co=hc + V((0, 0, 0.03)), plane_no=nrm, clear_inner=True, clear_outer=False)
    hair = emit("hair", bm, M["hair"], hc, parent=head)

    # ---- bras : épaule -> coude -> poignet ; main
    for sgn, nom in ((-1, "left"), (1, "right")):
        sh, el, wr = P[("sh", sgn)], P[("el", sgn)], P["wrist"][sgn]
        bm = new_bm()
        C.limb(bm, sh, el, 0.050, 0.040, segs=12, cap_seg=3, mids=[(0.35, 1.06)])
        up = emit(f"arm_{nom}_upper", bm, M["shirt"], sh, parent=torso,
                  extras={"anim": "pivot a l'epaule"})
        bm = new_bm()
        C.limb(bm, el, wr, 0.040, 0.024, segs=12, cap_seg=3, mids=[(0.3, 1.08)])
        dos = (wr - el).normalized()
        C.tube_between(bm, wr - dos * 0.052, wr - dos * 0.012, 0.0305, 0.0295, segs=14)   # poignet de chemise
        lo = emit(f"arm_{nom}_lower", bm, M["shirt"], el, parent=up, extras={"anim": "pivot au coude"})
        if sgn < 0:   # montre au poignet gauche
            bm = new_bm()
            C.tube_between(bm, wr - dos * 0.010, wr + dos * 0.008, 0.0262, 0.0262, segs=16)   # bracelet
            C.sphere(bm, (0.019, 0.019, 0.008), wr - dos * 0.001 + V((0, 0, 0.027)), segs=18, rings=6)   # boîtier
            C.closed_normals(bm)
            emit("watch", bm, M["watch"], wr, parent=lo)
        # main refermée sur la poignée : paume derrière, quatre doigts enroulés par devant, pouce par-dessus
        fist = P["fist"][sgn]
        bm = new_bm()
        C.sphere(bm, (0.024, 0.030, 0.042), fist + V((sgn * 0.016, -0.014, -0.002)), segs=14, rings=10)
        C.limb(bm, wr, fist + V((sgn * 0.010, -0.026, 0.004)), 0.028, 0.030, segs=12, cap_seg=2)
        for k in range(4):
            dz = 0.028 - 0.019 * k
            court = 1.0 if k < 3 else 0.85
            phalanges = [V((sgn * 0.028, -0.006, dz)), V((sgn * 0.022, 0.026 * court, dz - 0.002)),
                         V((-sgn * 0.004, 0.033 * court, dz - 0.004)), V((-sgn * 0.022 * court, 0.014, dz - 0.005))]
            for m, (a, b) in enumerate(zip(phalanges, phalanges[1:])):
                r = 0.0098 - 0.0009 * m
                C.limb(bm, fist + a, fist + b, r, r - 0.0008, segs=8, cap_seg=2)
        pouce = [V((sgn * 0.010, -0.022, 0.030)), V((-sgn * 0.010, -0.004, 0.043)), V((-sgn * 0.022, 0.016, 0.036))]
        for a, b in zip(pouce, pouce[1:]):
            C.limb(bm, fist + a, fist + b, 0.012, 0.0095, segs=8, cap_seg=2)
        C.closed_normals(bm)
        emit(f"hand_{nom}", bm, M["skin"], wr, parent=lo, extras={"anim": "pivot au poignet"})

    # ---- jambes : hanche -> genou -> cheville ; pied
    sole_frame = Matrix((X, C.FOOT_DIR, -C.SOLE_N)).transposed()
    for sgn, nom in ((-1, "left"), (1, "right")):
        hip, kn, an = P[("hip", sgn)], P[("kn", sgn)], P[("an", sgn)]
        bm = new_bm()
        C.limb(bm, hip, kn, 0.088, 0.062, segs=14, cap_seg=3, mids=[(0.4, 1.04)])
        up = emit(f"leg_{nom}_upper", bm, M["trousers"], hip, parent=pelvis, extras={"anim": "pivot a la hanche"})
        bm = new_bm()
        C.limb(bm, kn, an, 0.060, 0.040, segs=12, cap_seg=3, mids=[(0.28, 1.10)])
        lo = emit(f"leg_{nom}_lower", bm, M["trousers"], kn, parent=up, extras={"anim": "pivot au genou"})
        bm = new_bm()
        centre = an + C.FOOT_DIR * 0.080 + C.SOLE_N * 0.030
        C.sphere(bm, (0.048, 0.135, 0.040), centre, sole_frame, segs=16, rings=10)
        C.closed_normals(bm)
        emit(f"leg_{nom}_foot", bm, M["shoes"], an, parent=lo, extras={"anim": "pivot a la cheville"})

    chemin = os.path.join(C.MODELES, "pilote.glb")
    C.export_glb(chemin)
    print("TRIANGLES pilote :", C.triangles())

    # mesures de proportions (monde)
    def tous(prefixes):
        pts = []
        for ob in C.bpy.data.objects:
            if ob.type == "MESH" and ob.name in prefixes:
                W = C.WORLD[ob.name]
                pts += [W @ v.co for v in ob.data.vertices]
        return pts
    bas = min(tous(["pelvis"]), key=lambda p: p.z)
    haut = max(tous(["head", "hair"]), key=lambda p: p.z)
    print("MESURE fesse -> sommet de la tete : distance %.3f m, hauteur verticale %.3f m" % ((haut - bas).length, haut.z - bas.z))
    print("MESURE point le plus avance de la tete : y=%.4f (oeil y=0.90)" % max(p.y for p in tous(["head"])))
    print("MESURE sommet tete z=%.3f ; angle du tronc %.1f deg" % (haut.z, math.degrees(math.atan2(-C.T_AX.y, C.T_AX.z))))
    for sgn, nom in ((-1, "gauche"), (1, "droite")):
        print("MESURE coude", nom, tuple(round(c, 3) for c in P[("el", sgn)]), "genou", tuple(round(c, 3) for c in P[("kn", sgn)]))


main()
