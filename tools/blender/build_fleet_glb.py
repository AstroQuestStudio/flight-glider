"""Générateur Blender 5.3 procédural CC0-1.0 de la flotte Flight Glider (.glb PBR).

Construit des géométries aérodynamiques paramétriques loftées (profils cambrés,
fuselages elliptiques, empennages en T, winglets, train, verrières et gouvernes
articulées nommées) exportées directement en `.glb` repère Bevy (-Z avant, +Y haut, +X droite) :
  - assets/models/planeurs/dg101g.glb       (DG-101G, 15,0 m)
  - assets/models/planeurs/asw20.glb        (ASW 20, 15,0 m à volets)
  - assets/models/planeurs/discus2c.glb     (Discus-2c, 18,0 m)
  - assets/models/planeurs/ash31mi.glb      (ASH 31 Mi, 21,0 m)
  - assets/models/remorqueur/dr400_180r.glb (Robin DR400-180R Remorqueur, 8,72 m)

Licence : CC0-1.0 Universal (AstroQuestStudio, génération 100 % mathématique sans actif tiers).
Usage : blender --background --python tools/blender/build_fleet_glb.py
"""

from __future__ import annotations

import math
from pathlib import Path
import bpy
import bmesh
from mathutils import Vector

ROOT = Path(__file__).resolve().parent.parent.parent
GLIDERS_DIR = ROOT / "assets" / "models" / "planeurs"
TUG_DIR = ROOT / "assets" / "models" / "remorqueur"


def reset_scene() -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)


def make_mat(name: str, rgba: tuple[float, float, float, float], rough: float, metal: float = 0.0) -> bpy.types.Material:
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = rgba
        bsdf.inputs["Roughness"].default_value = rough
        bsdf.inputs["Metallic"].default_value = metal
        if rgba[3] < 0.99 and "Transmission Weight" in bsdf.inputs:
            bsdf.inputs["Transmission Weight"].default_value = 0.65
            bsdf.inputs["Alpha"].default_value = rgba[3]
    return mat


def airfoil_pts(chord: float, thickness: float, camber: float, n_half: int = 12) -> list[tuple[float, float]]:
    """Profil NACA cambré dans le plan (y_avant, z_haut) en coordonnées Blender (+Y avant)."""
    pts: list[tuple[float, float]] = []
    # Dessus : bord d'attaque (+0.25c) vers bord de fuite (-0.75c)
    for i in range(n_half + 1):
        u = 0.5 * (1.0 - math.cos(math.pi * i / n_half))
        y = (0.28 - u) * chord
        yt = 5.0 * thickness * (
            0.2969 * math.sqrt(max(u, 0.0))
            - 0.1260 * u
            - 0.3516 * u * u
            + 0.2843 * u**3
            - 0.1036 * u**4
        )
        yc = camber * 4.0 * u * (1.0 - u)
        pts.append((y, (yc + yt) * chord))
    # Dessous : bord de fuite vers bord d'attaque
    for i in range(n_half - 1, 0, -1):
        u = 0.5 * (1.0 - math.cos(math.pi * i / n_half))
        y = (0.28 - u) * chord
        yt = 5.0 * thickness * (
            0.2969 * math.sqrt(max(u, 0.0))
            - 0.1260 * u
            - 0.3516 * u * u
            + 0.2843 * u**3
            - 0.1036 * u**4
        )
        yc = camber * 4.0 * u * (1.0 - u)
        pts.append((y, (yc - yt * 0.72) * chord))
    return pts


def add_loft_mesh(
    name: str,
    rings: list[list[tuple[float, float, float]]],
    mat: bpy.types.Material,
    cap_start: bool = True,
    cap_end: bool = True,
) -> bpy.types.Object:
    mesh = bpy.data.meshes.new(name)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.data.materials.append(mat)

    bm = bmesh.new()
    bm_rings = []
    for ring in rings:
        bm_rings.append([bm.verts.new(Vector(p)) for p in ring])

    m = len(bm_rings[0])
    for r_idx in range(len(bm_rings) - 1):
        r0 = bm_rings[r_idx]
        r1 = bm_rings[r_idx + 1]
        for j in range(m):
            jn = (j + 1) % m
            try:
                bm.faces.new((r0[j], r0[jn], r1[jn], r1[j]))
            except ValueError:
                pass

    if cap_start and len(bm_rings[0]) >= 3:
        try:
            bm.faces.new(list(reversed(bm_rings[0])))
        except ValueError:
            pass
    if cap_end and len(bm_rings[-1]) >= 3:
        try:
            bm.faces.new(bm_rings[-1])
        except ValueError:
            pass

    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()

    for poly in mesh.polygons:
        poly.use_smooth = True
    return obj


def add_box(
    name: str,
    center: tuple[float, float, float],
    size: tuple[float, float, float],
    mat: bpy.types.Material,
    rot_euler: tuple[float, float, float] = (0.0, 0.0, 0.0),
) -> bpy.types.Object:
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=center, rotation=rot_euler)
    obj = bpy.context.active_object
    obj.name = name
    obj.data.name = name
    obj.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    obj.data.materials.append(mat)
    return obj


def add_fuselage(
    name: str,
    stations: list[tuple[float, float, float, float]],  # (y_fwd, z_center, rx, rz)
    mat: bpy.types.Material,
    n_seg: int = 16,
) -> bpy.types.Object:
    rings: list[list[tuple[float, float, float]]] = []
    for y_fwd, z_ctr, rx, rz in stations:
        ring = []
        for k in range(n_seg):
            ang = 2.0 * math.pi * k / n_seg
            ring.append((rx * math.cos(ang), y_fwd, z_ctr + rz * math.sin(ang)))
        rings.append(ring)
    return add_loft_mesh(name, rings, mat, cap_start=True, cap_end=True)


def add_wing_side(
    name: str,
    sign: float,
    stations: list[tuple[float, float, float, float, float]],  # (x_abs, y_le_offset, z_offset, chord, thickness)
    mat: bpy.types.Material,
) -> bpy.types.Object:
    rings: list[list[tuple[float, float, float]]] = []
    for x_abs, y_off, z_off, chord, thick in stations:
        prof = airfoil_pts(chord, thick, 0.025, n_half=10)
        ring = [(sign * x_abs, y_off + py, z_off + pz) for (py, pz) in prof]
        rings.append(ring)
    if sign < 0:
        rings = [list(reversed(r)) for r in rings]
    return add_loft_mesh(name, rings, mat, cap_start=True, cap_end=True)


def add_glider_canopy(
    name: str,
    y_front: float,
    y_back: float,
    z_base: float,
    height: float,
    width: float,
    mat: bpy.types.Material,
) -> bpy.types.Object:
    stations = []
    for i in range(9):
        u = i / 8.0
        y = y_front + (y_back - y_front) * u
        arch = math.sin(math.pi * min(max(u, 0.04), 0.96)) ** 0.72
        rx = width * 0.5 * arch
        rz = height * arch
        stations.append((y, z_base + 0.02, max(rx, 0.02), max(rz, 0.015)))
    return add_fuselage(name, stations, mat, n_seg=14)


def add_vertical_fin(
    name: str,
    y_base_le: float,
    z_base: float,
    height: float,
    root_chord: float,
    tip_chord: float,
    sweep: float,
    mat: bpy.types.Material,
) -> bpy.types.Object:
    rings = []
    for i in range(4):
        u = i / 3.0
        c = root_chord + (tip_chord - root_chord) * u
        y_off = y_base_le - u * sweep - 0.28 * c
        z = z_base + u * height
        prof = airfoil_pts(c, 0.10, 0.0, n_half=7)
        ring = [(pz, y_off + py, z) for (py, pz) in prof]
        rings.append(ring)
    return add_loft_mesh(name, rings, mat, cap_start=True, cap_end=True)


def add_wheel(name: str, pos: tuple[float, float, float], radius: float, width: float, mat: bpy.types.Material) -> bpy.types.Object:
    bpy.ops.mesh.primitive_cylinder_add(
        vertices=18,
        radius=radius,
        depth=width,
        location=pos,
        rotation=(0.0, math.pi * 0.5, 0.0),
    )
    obj = bpy.context.active_object
    obj.name = name
    obj.data.name = name
    obj.data.materials.append(mat)
    return obj


def build_sailplane(
    out_path: Path,
    span_m: float,
    length_m: float,
    has_winglets: bool,
    trim_rgba: tuple[float, float, float, float],
    wheel_retract: bool = True,
) -> None:
    reset_scene()
    mat_body = make_mat("Mat_Body", (0.96, 0.96, 0.94, 1.0), 0.14, 0.02)
    mat_trim = make_mat("Mat_Trim", trim_rgba, 0.18, 0.05)
    mat_dark = make_mat("Mat_Dark", (0.10, 0.11, 0.13, 1.0), 0.72, 0.25)
    mat_canopy = make_mat("Mat_Canopy", (0.08, 0.15, 0.22, 0.42), 0.05, 0.08)

    hs = span_m * 0.5
    fwd = length_m * 0.36
    aft = -length_m * 0.64

    # Fuselage finement profilé (Blender +Y = avant, +Z = haut)
    add_fuselage(
        "fuselage",
        [
            (fwd, -0.02, 0.02, 0.02),
            (fwd * 0.88, -0.02, 0.14, 0.13),
            (fwd * 0.58, 0.00, 0.28, 0.25),
            (fwd * 0.18, 0.02, 0.31, 0.29),
            (-0.20, 0.04, 0.26, 0.26),
            (-1.25, 0.05, 0.15, 0.16),
            (-2.60, 0.07, 0.10, 0.12),
            (aft * 0.92, 0.10, 0.06, 0.11),
            (aft, 0.13, 0.03, 0.09),
        ],
        mat_body,
        n_seg=18,
    )

    # Baignoire cockpit & appuie-tête sombre visible sous verrière
    add_fuselage(
        "cockpit_tub",
        [
            (fwd * 0.72, 0.03, 0.20, 0.10),
            (fwd * 0.25, 0.05, 0.23, 0.11),
            (-0.08, 0.07, 0.18, 0.09),
        ],
        mat_dark,
        n_seg=12,
    )
    add_glider_canopy("canopy", fwd * 0.76, -0.10, 0.12, 0.28, 0.52, mat_canopy)

    # Voilure gauche et droite avec dièdre + winglets éventuels
    dihedral = 0.038
    base_chord = 0.88 if span_m >= 18.0 else 0.92
    wing_stations = [
        (0.24, 0.00, 0.14, base_chord, 0.145),
        (hs * 0.35, -0.02, 0.14 + hs * 0.35 * dihedral, base_chord * 0.84, 0.138),
        (hs * 0.72, -0.10, 0.14 + hs * 0.72 * dihedral, base_chord * 0.60, 0.130),
        (hs * 0.97, -0.22, 0.14 + hs * 0.97 * dihedral, base_chord * 0.36, 0.120),
    ]
    if has_winglets:
        wing_stations.extend([
            (hs * 0.995, -0.27, 0.14 + hs * 0.97 * dihedral + 0.14, base_chord * 0.24, 0.10),
            (hs, -0.34, 0.14 + hs * 0.97 * dihedral + 0.44, base_chord * 0.13, 0.09),
        ])
    else:
        wing_stations.append((hs, -0.25, 0.14 + hs * dihedral, base_chord * 0.26, 0.11))

    add_wing_side("wingL", -1.0, wing_stations, mat_body)
    add_wing_side("wingR", 1.0, wing_stations, mat_body)

    # Saumons colorés
    tip_z = 0.14 + hs * 0.97 * dihedral
    add_box("trimTipL", (-hs * 0.97, -0.24, tip_z + (0.20 if has_winglets else 0.01)), (0.24, 0.22, 0.12 if not has_winglets else 0.36), mat_trim)
    add_box("trimTipR", (hs * 0.97, -0.24, tip_z + (0.20 if has_winglets else 0.01)), (0.24, 0.22, 0.12 if not has_winglets else 0.36), mat_trim)

    # Gouvernes nommées pour NG-11 (`aileronL/R`, `speedbrakeL/R`, `elevator`, `rudder`)
    ail_x = hs * 0.76
    ail_z = 0.14 + ail_x * dihedral
    ail_span = hs * 0.36
    add_box("aileronL", (-ail_x, -0.34, ail_z), (ail_span, 0.15, 0.028), mat_trim)
    add_box("aileronR", (ail_x, -0.34, ail_z), (ail_span, 0.15, 0.028), mat_trim)

    sb_x = hs * 0.34
    sb_z = 0.14 + sb_x * dihedral + 0.06
    add_box("speedbrakeL", (-sb_x, -0.05, sb_z), (1.15, 0.09, 0.03), mat_trim)
    add_box("speedbrakeR", (sb_x, -0.05, sb_z), (1.15, 0.09, 0.03), mat_trim)

    # Dérive + Empennage en T + Gouvernes arrière
    fin_h = 1.24
    add_vertical_fin("fin", aft + 0.72, 0.08, fin_h, 0.88, 0.56, 0.26, mat_body)
    add_box("rudder", (0.0, aft - 0.06, 0.08 + fin_h * 0.52), (0.045, 0.28, fin_h * 0.92), mat_trim)

    tail_z = 0.08 + fin_h + 0.02
    tail_span = 1.38
    add_wing_side(
        "stabilizerL",
        -1.0,
        [(0.01, aft + 0.18, tail_z, 0.52, 0.10), (tail_span, aft + 0.06, tail_z, 0.32, 0.09)],
        mat_body,
    )
    add_wing_side(
        "stabilizerR",
        1.0,
        [(0.01, aft + 0.18, tail_z, 0.52, 0.10), (tail_span, aft + 0.06, tail_z, 0.32, 0.09)],
        mat_body,
    )
    add_box("elevator", (0.0, aft - 0.12, tail_z), (tail_span * 1.92, 0.16, 0.025), mat_trim)

    # Roue principale + roulette de queue
    wheel_z = -0.28 if wheel_retract else -0.34
    add_wheel("wheel_main", (0.0, 0.22, wheel_z), 0.16, 0.11, mat_dark)
    add_wheel("wheel_tail", (0.0, aft + 0.15, 0.01), 0.065, 0.05, mat_dark)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(out_path),
        export_format="GLB",
        export_yup=True,
        export_normals=True,
        export_materials="EXPORT",
    )


def build_dr400_tug(out_path: Path) -> None:
    """Robin DR400-180R Remorqueur (ailes à dièdre Jodel, verrière bulle, train tricycle, crochet)."""
    reset_scene()
    mat_body = make_mat("Mat_Body", (0.96, 0.96, 0.95, 1.0), 0.20, 0.04)
    mat_trim = make_mat("Mat_Trim", (0.85, 0.15, 0.14, 1.0), 0.24, 0.06)
    mat_dark = make_mat("Mat_Dark", (0.11, 0.12, 0.14, 1.0), 0.68, 0.30)
    mat_canopy = make_mat("Mat_Canopy", (0.10, 0.18, 0.26, 0.45), 0.06, 0.10)

    # Fuselage + capot moteur avant
    add_fuselage(
        "fuselage",
        [
            (2.55, -0.04, 0.26, 0.22),
            (1.60, 0.00, 0.46, 0.36),
            (0.65, 0.06, 0.55, 0.42),
            (-0.45, 0.08, 0.50, 0.40),
            (-1.80, 0.10, 0.34, 0.34),
            (-3.45, 0.12, 0.16, 0.22),
            (-4.20, 0.14, 0.08, 0.16),
        ],
        mat_body,
        n_seg=18,
    )
    add_glider_canopy("canopy", 0.92, -0.65, 0.44, 0.38, 0.94, mat_canopy)

    # Aile basse Jodel : plan central plat + extrémités relevées à dièdre marqué (14°)
    jodel = [
        (0.45, 0.12, -0.22, 1.56, 0.15),
        (2.35, 0.10, -0.20, 1.52, 0.14),
        (4.36, 0.00, 0.30, 1.06, 0.12),
    ]
    add_wing_side("wingL", -1.0, jodel, mat_body)
    add_wing_side("wingR", 1.0, jodel, mat_body)
    add_box("trimWingL", (-4.18, -0.04, 0.25), (0.42, 0.95, 0.12), mat_trim, rot_euler=(0.0, -0.24, 0.0))
    add_box("trimWingR", (4.18, -0.04, 0.25), (0.42, 0.95, 0.12), mat_trim, rot_euler=(0.0, 0.24, 0.0))

    # Dérive + stabilisateur monobloc
    add_vertical_fin("fin", -3.25, 0.22, 1.15, 0.96, 0.55, 0.32, mat_trim)
    add_box("rudder", (0.0, -4.08, 0.78), (0.06, 0.32, 1.05), mat_body)
    add_wing_side("stabL", -1.0, [(0.05, -3.55, 0.18, 0.74, 0.10), (1.42, -3.65, 0.18, 0.56, 0.09)], mat_body)
    add_wing_side("stabR", 1.0, [(0.05, -3.55, 0.18, 0.74, 0.10), (1.42, -3.65, 0.18, 0.56, 0.09)], mat_body)
    add_box("elevator", (0.0, -4.06, 0.18), (2.78, 0.20, 0.04), mat_trim)

    # Train tricycle + carénages + crochet de remorquage
    add_wheel("wheel_nose", (0.0, 1.85, -0.72), 0.16, 0.11, mat_dark)
    add_wheel("wheel_mainL", (-1.12, 0.25, -0.72), 0.19, 0.14, mat_dark)
    add_wheel("wheel_mainR", (1.12, 0.25, -0.72), 0.19, 0.14, mat_dark)
    add_box("strut_nose", (0.0, 1.85, -0.46), (0.08, 0.10, 0.52), mat_body)
    add_box("strut_mainL", (-1.12, 0.25, -0.44), (0.09, 0.16, 0.56), mat_body)
    add_box("strut_mainR", (1.12, 0.25, -0.44), (0.09, 0.16, 0.56), mat_body)
    add_box("spinner", (0.0, 2.66, -0.04), (0.28, 0.30, 0.28), mat_trim)
    add_box("tow_hook", (0.0, -4.28, 0.08), (0.06, 0.18, 0.06), mat_dark)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(out_path),
        export_format="GLB",
        export_yup=True,
        export_normals=True,
        export_materials="EXPORT",
    )


def main() -> None:
    build_sailplane(GLIDERS_DIR / "dg101g.glb", 15.0, 7.00, False, (0.10, 0.42, 0.88, 1.0), wheel_retract=False)
    build_sailplane(GLIDERS_DIR / "asw20.glb", 15.0, 6.82, True, (0.85, 0.14, 0.14, 1.0), wheel_retract=True)
    build_sailplane(GLIDERS_DIR / "discus2c.glb", 18.0, 6.78, True, (0.90, 0.20, 0.14, 1.0), wheel_retract=True)
    build_sailplane(GLIDERS_DIR / "ash31mi.glb", 21.0, 7.21, True, (0.14, 0.58, 0.36, 1.0), wheel_retract=True)
    build_dr400_tug(TUG_DIR / "dr400_180r.glb")
    print("OK: 5 modeles .glb PBR generes sous assets/models/.")


if __name__ == "__main__":
    main()
