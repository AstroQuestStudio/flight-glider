"""Générateur Blender procédural CC0-1.0 de la flotte Flight Glider (.glb PBR). Blender 4.0 et suivants.

Silhouettes originales calées sur les seules cotes publiques (envergure, longueur) :
  - assets/models/planeurs/dg101g.glb       (15,0 m)
  - assets/models/planeurs/asw20.glb        (15,0 m, winglets)
  - assets/models/planeurs/discus2c.glb     (18,0 m, winglets)
  - assets/models/planeurs/ash31mi.glb      (21,0 m, winglets)
  - assets/models/remorqueur/dr400_180r.glb (8,72 m)

Les profils sont des approximations visuelles : le vol est calculé ailleurs (polaire), pas sur ce maillage.

Noms lus par le moteur : `aileronL/R`, `elevator`, `rudder`, `speedbrakeL/R` (gouvernes), `canopy`, `wheel*`,
`cockpit_tub`, `tow_hook`, `spinner` ; matériaux `Mat_Body`, `Mat_Trim`, `Mat_Dark`, `Mat_Canopy`.

Repère Blender : +Y avant, +Z haut, +X droite (exporté en repère glTF, -Z avant).

Usage : blender --background --python tools/blender/build_fleet_glb.py
"""

from __future__ import annotations

import math
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

ROOT = Path(__file__).resolve().parent.parent.parent
GLIDERS_DIR = ROOT / "assets" / "models" / "planeurs"
TUG_DIR = ROOT / "assets" / "models" / "remorqueur"

MATS: dict[str, bpy.types.Material] = {}


def reset_scene() -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    MATS.clear()


def make_mat(name: str, rgba, rough: float, metal: float = 0.0) -> None:
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = rgba
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metal
    if rgba[3] < 0.99:
        bsdf.inputs["Alpha"].default_value = rgba[3]
        mat.blend_method = "BLEND"
    MATS[name] = mat


def materials(trim_rgba) -> None:
    make_mat("Mat_Body", (0.93, 0.94, 0.93, 1.0), 0.16, 0.0)
    make_mat("Mat_Trim", trim_rgba, 0.22, 0.05)
    make_mat("Mat_Dark", (0.045, 0.05, 0.062, 1.0), 0.6, 0.15)
    make_mat("Mat_Canopy", (0.055, 0.12, 0.19, 0.38), 0.04, 0.1)


def mesh_object(name: str, verts, faces, face_mats=None, mat: str = "Mat_Body", sharp_deg: float = 38.0):
    """Crée un objet lissé ; les arêtes au-delà de `sharp_deg` restent vives."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(v) for v in verts], [], faces)
    used = [mat] if face_mats is None else sorted(set(face_mats))
    for m in used:
        mesh.materials.append(MATS[m])
    if face_mats is not None:
        for poly, m in zip(mesh.polygons, face_mats):
            poly.material_index = used.index(m)
    for poly in mesh.polygons:
        poly.use_smooth = True
    mesh.update()
    if hasattr(mesh, "use_auto_smooth"):
        mesh.use_auto_smooth = True
        mesh.auto_smooth_angle = math.radians(sharp_deg)
    else:
        mesh.set_sharp_from_angle(angle=math.radians(sharp_deg))
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def loft(name: str, rings, mat: str = "Mat_Body", ring_mats=None, caps: bool = True):
    """Peau tendue entre des sections de même nombre de points. `ring_mats[i]` colore la bande i."""
    n = len(rings[0])
    verts = [p for ring in rings for p in ring]
    faces, face_mats = [], []
    for i in range(len(rings) - 1):
        band = mat if ring_mats is None else ring_mats[i]
        for j in range(n):
            k = (j + 1) % n
            faces.append((i * n + j, i * n + k, (i + 1) * n + k, (i + 1) * n + j))
            face_mats.append(band)
    if caps:
        faces.append(tuple(reversed(range(n))))
        face_mats.append(mat if ring_mats is None else ring_mats[0])
        faces.append(tuple(range((len(rings) - 1) * n, len(rings) * n)))
        face_mats.append(mat if ring_mats is None else ring_mats[-1])
    obj = mesh_object(name, verts, faces, face_mats, mat)
    fix_normals(obj)
    return obj


def fix_normals(obj) -> None:
    import bmesh

    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(obj.data)
    bm.free()


def spline(keys, x: float):
    """Interpolation de Catmull-Rom (non uniforme) des colonnes de `keys`, la première étant l'abscisse croissante."""
    if x <= keys[0][0]:
        return keys[0][1:]
    if x >= keys[-1][0]:
        return keys[-1][1:]
    i = next(k for k in range(len(keys) - 1) if keys[k][0] <= x <= keys[k + 1][0])
    p0, p1 = keys[i], keys[i + 1]
    h = p1[0] - p0[0]
    t = (x - p0[0]) / h
    out = []
    for c in range(1, len(p0)):
        secant = (p1[c] - p0[c]) / h

        def slope(j, other):
            if j <= 0 or j >= len(keys) - 1:
                return other
            return (keys[j + 1][c] - keys[j - 1][c]) / (keys[j + 1][0] - keys[j - 1][0])

        m0, m1 = slope(i, secant), slope(i + 1, secant)
        t2, t3 = t * t, t * t * t
        out.append(
            (2 * t3 - 3 * t2 + 1) * p0[c]
            + (t3 - 2 * t2 + t) * h * m0
            + (-2 * t3 + 3 * t2) * p1[c]
            + (t3 - t2) * h * m1
        )
    return tuple(out)


# ---------------------------------------------------------------------------------------------------------------------
# Surfaces portantes
# ---------------------------------------------------------------------------------------------------------------------

N_PROFIL = 20


def airfoil(u0: float, u1: float, thickness: float, camber: float):
    """Contour fermé (u, hauteur) en cordes unitaires, de `u0` à `u1` ; épaisseur maximale vers 40 % de la corde."""

    def half(u):
        m = 0.40
        if u < m:
            s = math.sqrt(max(0.0, 1.0 - ((m - u) / m) ** 2))
        else:
            s = 1.0 - ((u - m) / (1.0 - m)) ** 1.55
        return 0.5 * thickness * s + 0.0012 * u

    us = [u0 + (u1 - u0) * 0.5 * (1.0 - math.cos(math.pi * i / N_PROFIL)) for i in range(N_PROFIL + 1)]
    upper = [(u, 4 * camber * u * (1 - u) + half(u)) for u in us]
    lower = [(u, 4 * camber * u * (1 - u) - half(u) * 0.8) for u in reversed(us)]
    if u0 <= 1e-6:
        lower = lower[:-1]
    return upper + lower


def section(station, u0: float, u1: float, thickness: float, camber: float):
    """Points 3D d'une section. `station` = (x, y_bord_d_attaque, z, corde, dévers) ; le dévers (rad) incline
    l'épaisseur vers l'intérieur pour les winglets, avec le signe de x."""
    x, y_le, z, chord, cant = station
    side = 1.0 if x >= 0 else -1.0
    pts = []
    for u, h in airfoil(u0, u1, thickness, camber):
        t = h * chord
        pts.append(Vector((x - side * t * math.sin(cant), y_le - u * chord, z + t * math.cos(cant))))
    return pts


def fin_section(y_le: float, z: float, chord: float, u0: float, u1: float, thickness: float):
    return [Vector((h * chord, y_le - u * chord, z)) for u, h in airfoil(u0, u1, thickness, 0.0)]


class Wing:
    """Demi-voilure décrite par sa forme en plan le long de la demi-envergure réduite s (0 à 1)."""

    def __init__(self, side: float, half_span: float, plan, z_root: float, dihedral, winglet: float):
        self.side, self.hs, self.plan, self.z_root, self.dihedral = side, half_span, plan, z_root, dihedral
        self.winglet = winglet
        # Demi-envergure de la partie plane : le winglet (raccord + lame) finit exactement à la demi-envergure.
        self.blend, self.cant = 0.16, math.radians(80)
        self.flat = half_span - (self.blend * math.sin(self.cant) + winglet * math.cos(self.cant) if winglet else 0.0)

    def station(self, s: float):
        y_le, chord = spline(self.plan, s)
        lin, quad = self.dihedral
        z = self.z_root + self.hs * (lin * s + quad * s * s)
        return (self.side * self.flat * s, y_le, z, chord, 0.0)

    def point(self, s: float, u: float, dz: float = 0.0):
        x, y_le, z, chord, _ = self.station(s)
        return Vector((x, y_le - u * chord, z + dz))

    def tip_stations(self):
        x, y_le, z, chord, _ = self.station(1.0)
        out = [(x, y_le, z, chord, 0.0)]
        r, cant = self.blend, self.cant
        for i in range(1, 7):
            a = cant * i / 6
            out.append(
                (x + self.side * r * math.sin(a), y_le - 0.09 * i / 6, z + r * (1 - math.cos(a)),
                 chord * (1.0 - 0.28 * i / 6), a)
            )
        bx, by, bz, bc, _ = out[-1]
        for i in range(1, 5):
            d = self.winglet * i / 4
            out.append(
                (bx + self.side * d * math.cos(cant), by - 0.26 * i / 4, bz + d * math.sin(cant),
                 bc * (1.0 - 0.55 * i / 4), cant)
            )
        return out

    def build(self, name: str, aileron=(0.56, 0.94), hinge: float = 0.74, thickness=0.135, camber=0.028):
        a0, a1 = aileron
        spans = [("in", 0.0, a0, 1.0), ("ail", a0, a1, hinge), ("out", a1, 1.0, 1.0)]
        for part, s0, s1, u1 in spans:
            steps = max(3, int((s1 - s0) * 26))
            stations = [self.station(s0 + (s1 - s0) * i / steps) for i in range(steps + 1)]
            loft(f"{name}_{part}", [section(st, 0.0, u1, thickness, camber) for st in stations])
        tag = "R" if self.side > 0 else "L"
        steps = 10
        loft(
            f"aileron{tag}",
            [
                section(self.station(a0 + 0.006 + (a1 - a0 - 0.012) * i / steps), hinge + 0.012, 1.0, thickness, camber)
                for i in range(steps + 1)
            ],
        )
        if self.winglet:
            stations = self.tip_stations()
            bands = ["Mat_Body"] * 7 + ["Mat_Trim"] * (len(stations) - 8)
            loft(f"{name}_winglet", [section(st, 0.0, 1.0, 0.11, 0.015) for st in stations], ring_mats=bands)
        else:
            x, y_le, z, chord, _ = self.station(1.0)
            tip = [
                (x, y_le, z, chord, 0.0),
                (x + self.side * 0.05, y_le - 0.05, z + 0.005, chord * 0.8, 0.0),
                (x + self.side * 0.08, y_le - 0.14, z + 0.008, chord * 0.35, 0.0),
            ]
            loft(f"{name}_tip", [section(st, 0.0, 1.0, thickness, camber) for st in tip], "Mat_Trim")

    def airbrake(self, s: float, length: float, blade: float, thickness=0.135, camber=0.028):
        """Aérofrein : lame rentrée dans l'aile et son couvercle affleurant ; le moteur le fait monter."""
        tag = "R" if self.side > 0 else "L"
        u = 0.48
        _, _, _, chord, _ = self.station(s)
        top = max(h for uu, h in airfoil(0.0, 1.0, thickness, camber) if abs(uu - u) < 0.07) * chord
        ds = length * 0.5 / self.flat
        verts, faces = [], []

        def box(du, z0, z1):
            base = len(verts)
            for ss in (s - ds, s + ds):
                for uu, z in ((u - du, z0), (u + du, z0), (u + du, z1), (u - du, z1)):
                    verts.append(self.point(ss, uu, z))
            faces.extend(
                tuple(base + i for i in f)
                for f in ((0, 1, 2, 3), (4, 7, 6, 5), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0))
            )

        box(0.052, top - 0.004, top + 0.003)
        box(0.004, top - blade, top - 0.004)
        fix_normals(mesh_object(f"speedbrake{tag}", verts, faces, mat="Mat_Body", sharp_deg=20.0))


def tail(y_le_root: float, z_base: float, height: float, c_root: float, c_tip: float, sweep: float,
         half_span: float, stab_chord: float, mat_top: str = "Mat_Trim") -> None:
    """Dérive, direction, plan horizontal en T et profondeur."""
    hinge = 0.64

    def fin_at(t):
        return (y_le_root - sweep * t, z_base + height * t, c_root + (c_tip - c_root) * t)

    ts = [i / 10 for i in range(11)]
    bands = ["Mat_Body"] * 8 + [mat_top] * 2
    loft("fin", [fin_section(*fin_at(t), 0.0, hinge, 0.11) for t in ts], ring_mats=bands)
    loft("rudder", [fin_section(*fin_at(0.03 + 0.93 * t), hinge + 0.015, 1.0, 0.11) for t in ts])
    y_top, z_top, c_top = fin_at(1.0)
    z = z_top + 0.015
    y_le_stab = y_top + 0.04

    def stab_at(x):
        s = abs(x) / half_span
        chord = stab_chord * (1.0 - 0.42 * s ** 1.6)
        return (x, y_le_stab - 0.13 * s ** 1.6, z, chord, 0.0)

    xs = [half_span * i / 12 for i in range(13)]
    for side, tag in ((1.0, "R"), (-1.0, "L")):
        loft(f"stab{tag}", [section(stab_at(side * x), 0.0, hinge, 0.09, 0.0) for x in xs])
    elevator = [stab_at(-half_span * 0.97 + 1.94 * half_span * 0.97 * i / 24) for i in range(25)]
    loft("elevator", [section(st, hinge + 0.015, 1.0, 0.09, 0.0) for st in elevator])


# ---------------------------------------------------------------------------------------------------------------------
# Fuselage, verrière, roues
# ---------------------------------------------------------------------------------------------------------------------


def fuselage(name: str, keys, canopy=None, stripe=None, nose_trim_from=None, n_around: int = 48,
             n_along: int = 90) -> None:
    """`keys` = (y, z_centre, demi-largeur, rayon_haut, rayon_bas), y croissant (queue vers nez).

    `canopy` = (y_arrière, y_avant, sinus_min) : ces facettes de la peau deviennent la verrière, affleurante.
    `stripe` = (y0, y1, sinus_bas, sinus_haut) : filet de couleur."""
    y0, y1 = keys[0][0], keys[-1][0]
    ys = []
    for i in range(n_along + 1):
        t = i / n_along
        # Plus de sections aux deux bouts, là où la courbure est forte.
        ys.append(y0 + (y1 - y0) * (0.75 * t + 0.25 * (0.5 - 0.5 * math.cos(math.pi * t))))
    rings = []
    for y in ys:
        zc, rx, ru, rd = spline(keys, y)
        ring = []
        for k in range(n_around):
            a = 2 * math.pi * k / n_around
            c, s = math.cos(a), math.sin(a)
            e = 0.92
            x = math.copysign(abs(c) ** e, c) * max(rx, 0.004)
            z = math.copysign(abs(s) ** e, s) * max(ru if s >= 0 else rd, 0.004)
            ring.append(Vector((x, y, zc + z)))
        rings.append(ring)
    verts = [p for r in rings for p in r]
    skin, skin_mats, glass = [], [], []
    for i in range(n_along):
        ym = 0.5 * (ys[i] + ys[i + 1])
        for k in range(n_around):
            j = (k + 1) % n_around
            face = (i * n_around + k, i * n_around + j, (i + 1) * n_around + j, (i + 1) * n_around + k)
            s = math.sin(2 * math.pi * (k + 0.5) / n_around)
            if canopy:
                back, front, s_min = canopy
                if back < ym < front:
                    u = (ym - back) / (front - back)
                    if s > s_min + (1.0 - s_min) * abs(2 * u - 1) ** 3.2:
                        glass.append(face)
                        continue
            m = "Mat_Body"
            if stripe and stripe[0] < ym < stripe[1] and stripe[2] < s < stripe[3]:
                m = "Mat_Trim"
            if nose_trim_from is not None and ym > nose_trim_from:
                m = "Mat_Trim"
            skin.append(face)
            skin_mats.append(m)
    skin.append(tuple(reversed(range(n_around))))
    skin_mats.append("Mat_Body")
    skin.append(tuple(range(n_along * n_around, (n_along + 1) * n_around)))
    skin_mats.append("Mat_Trim" if nose_trim_from is not None else "Mat_Body")

    # Le bord de la verrière suit l'escalier de la grille : on le lisse dans la peau elle-même, avant de découper.
    loop = border_loop(glass) if glass else []
    for _ in range(8):
        smoothed = [(verts[loop[i - 1]] + verts[v] * 2 + verts[loop[(i + 1) % len(loop)]]) / 4
                    for i, v in enumerate(loop)]
        for v, point in zip(loop, smoothed):
            verts[v] = point

    def compact(obj_name, faces, face_mats, mat):
        index, pts, out = {}, [], []
        for f in faces:
            out.append(tuple(index.setdefault(v, len(index)) for v in f))
        pts = [None] * len(index)
        for v, i in index.items():
            pts[i] = verts[v]
        return mesh_object(obj_name, pts, out, face_mats, mat, sharp_deg=60.0)

    compact(name, skin, skin_mats, "Mat_Body")
    if glass:
        compact("canopy", glass, None, "Mat_Canopy")
        tube("cockpit_tub_frame", [verts[i] for i in loop], 0.012, "Mat_Dark", closed=True)


def border_loop(faces) -> list[int]:
    """Sommets du bord d'une région de facettes, dans l'ordre."""
    edges: dict[tuple[int, int], int] = {}
    for f in faces:
        for a, b in zip(f, f[1:] + f[:1]):
            key = (min(a, b), max(a, b))
            edges[key] = edges.get(key, 0) + 1
    links: dict[int, list[int]] = {}
    for (a, b), n in edges.items():
        if n == 1:
            links.setdefault(a, []).append(b)
            links.setdefault(b, []).append(a)
    path, previous = [min(links)], None
    while True:
        nxt = [v for v in links[path[-1]] if v != previous]
        if not nxt or nxt[0] == path[0]:
            return path
        previous = path[-1]
        path.append(nxt[0])


def tube(name: str, pts, radius: float, mat: str, closed: bool = False, n: int = 6) -> None:
    rings = []
    count = len(pts)
    for i, p in enumerate(pts):
        a = pts[(i - 1) % count] if closed or i > 0 else p
        b = pts[(i + 1) % count] if closed or i < count - 1 else p
        d = (b - a).normalized()
        u = d.orthogonal().normalized()
        if rings:
            last = rings[-1][0] - pts[i - 1]
            u = (last - d * last.dot(d)).normalized()
        v = d.cross(u)
        rings.append([p + (u * math.cos(2 * math.pi * k / n) + v * math.sin(2 * math.pi * k / n)) * radius
                      for k in range(n)])
    if closed:
        rings.append(rings[0])
    loft(name, rings, mat, caps=not closed)


def ellipsoid(name: str, center, radii, mat: str, n: int = 16, m: int = 10) -> None:
    rings = []
    for i in range(1, m):
        a = -math.pi / 2 + math.pi * i / m
        rings.append([
            Vector((center[0] + radii[0] * math.cos(a) * math.cos(2 * math.pi * k / n),
                    center[1] + radii[1] * math.sin(a),
                    center[2] + radii[2] * math.cos(a) * math.sin(2 * math.pi * k / n)))
            for k in range(n)
        ])
    loft(name, rings, mat)


def wheel(name: str, center, radius: float, width: float) -> None:
    """Pneu arrondi et moyeu, axe selon X."""

    def turn(profile, part, mat):
        n = 32
        rings = [
            [Vector((center[0] + x, center[1] + r * math.cos(2 * math.pi * k / n),
                     center[2] + r * math.sin(2 * math.pi * k / n))) for k in range(n)]
            for x, r in profile
        ]
        loft(part, rings, mat)

    w, r = width * 0.5, radius
    turn([(-w * 0.55, r * 0.55), (-w, r * 0.72), (-w * 0.82, r * 0.94), (-w * 0.4, r),
          (w * 0.4, r), (w * 0.82, r * 0.94), (w, r * 0.72), (w * 0.55, r * 0.55)], name, "Mat_Dark")
    turn([(-w * 0.72, r * 0.2), (-w * 0.62, r * 0.5), (w * 0.62, r * 0.5), (w * 0.72, r * 0.2)],
         f"{name}_hub", "Mat_Body")


def export(path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(path),
        export_format="GLB",
        export_yup=True,
        export_normals=True,
        export_materials="EXPORT",
    )


# ---------------------------------------------------------------------------------------------------------------------
# Appareils
# ---------------------------------------------------------------------------------------------------------------------


def build_sailplane(out_path: Path, span: float, length: float, winglets: bool, trim_rgba,
                    wheel_retract: bool = True) -> None:
    reset_scene()
    materials(trim_rgba)
    hs = span * 0.5
    nose = length * 0.36
    aft = -length * 0.64

    fuselage(
        "fuselage",
        [
            (aft + 0.05, 0.11, 0.022, 0.07, 0.07),
            (aft + 0.55, 0.09, 0.062, 0.11, 0.105),
            (-2.40, 0.07, 0.095, 0.115, 0.11),
            (-1.40, 0.055, 0.135, 0.15, 0.15),
            (-0.70, 0.045, 0.245, 0.235, 0.25),
            (-0.10, 0.030, 0.305, 0.285, 0.31),
            (nose * 0.30, 0.015, 0.320, 0.335, 0.31),
            (nose * 0.58, -0.005, 0.295, 0.310, 0.275),
            (nose * 0.82, -0.025, 0.215, 0.205, 0.195),
            (nose * 0.95, -0.035, 0.105, 0.095, 0.095),
            (nose, -0.038, 0.008, 0.008, 0.008),
        ],
        canopy=(-0.30, nose * 0.86, 0.30),
        stripe=(aft + 0.9, nose * 0.9, -0.40, -0.14),
        nose_trim_from=nose * 0.955,
    )

    # Intérieur visible à travers la verrière : baignoire, appuie-tête, pilote et planche.
    fuselage(
        "cockpit_tub",
        [
            (-0.34, 0.03, 0.05, 0.02, 0.05),
            (0.05, 0.02, 0.25, 0.05, 0.20),
            (nose * 0.55, 0.00, 0.25, 0.05, 0.19),
            (nose * 0.80, -0.02, 0.10, 0.03, 0.09),
        ],
        n_around=24,
        n_along=20,
    )
    for o in bpy.data.objects:
        if o.name.startswith("cockpit_tub") and o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(MATS["Mat_Dark"])
            for p in o.data.polygons:
                p.material_index = 0
    ellipsoid("cockpit_tub_torso", (0.0, 0.34, 0.09), (0.155, 0.11, 0.17), "Mat_Trim")
    ellipsoid("cockpit_tub_head", (0.0, 0.37, 0.245), (0.082, 0.092, 0.082), "Mat_Body")
    ellipsoid("cockpit_tub_visor", (0.0, 0.437, 0.252), (0.062, 0.032, 0.03), "Mat_Dark")
    ellipsoid("cockpit_tub_panel", (0.0, nose * 0.62, 0.11), (0.15, 0.09, 0.085), "Mat_Dark")

    chord = 0.90 if span >= 18.0 else 0.94
    plan = [
        (0.00, 0.26, chord),
        (0.36, 0.235, chord * 0.86),
        (0.70, 0.150, chord * 0.64),
        (0.90, 0.045, chord * 0.47),
        (1.00, -0.055, chord * 0.34),
    ]
    for side, tag in ((-1.0, "L"), (1.0, "R")):
        wing = Wing(side, hs, plan, 0.14, (0.022, 0.018), 0.40 if winglets else 0.0)
        wing.build(f"wing{tag}")
        wing.airbrake(0.30, 1.30, 0.085)

    tail(aft + 0.80, 0.11, 1.20, 0.92, 0.55, 0.30, 1.40, 0.56)

    # Roue principale (rentrée : à demi noyée ; fixe : sous le ventre) et roulette de queue.
    main_z = -0.28 if wheel_retract else -0.34
    wheel("wheel_main", (0.0, 0.22, main_z), 0.16, 0.11)
    wheel("wheel_tail", (0.0, aft + 0.30, 0.0), 0.062, 0.05)
    tube("tow_hook", [Vector((0.0, nose * 0.80, -0.19)), Vector((0.0, nose * 0.80 + 0.04, -0.235)),
                      Vector((0.0, nose * 0.80 + 0.08, -0.22))], 0.012, "Mat_Dark")
    # Antenne de prise totale en haut de dérive.
    tube("tow_hook_probe", [Vector((0.0, aft + 0.48, 1.05)), Vector((0.0, aft + 0.80, 1.07))], 0.008, "Mat_Dark")

    export(out_path)


def build_dr400_tug(out_path: Path) -> None:
    """Remorqueur quadriplace à aile basse et bouts relevés, verrière bulle, train tricycle caréné."""
    reset_scene()
    materials((0.62, 0.045, 0.04, 1.0))

    fuselage(
        "fuselage",
        [
            (-4.20, 0.15, 0.03, 0.10, 0.08),
            (-3.45, 0.13, 0.13, 0.22, 0.17),
            (-2.20, 0.11, 0.28, 0.33, 0.30),
            (-0.80, 0.09, 0.47, 0.47, 0.44),
            (0.20, 0.07, 0.56, 0.55, 0.50),
            (1.05, 0.03, 0.52, 0.40, 0.48),
            (1.90, -0.02, 0.43, 0.33, 0.40),
            (2.45, -0.04, 0.33, 0.27, 0.30),
            (2.60, -0.04, 0.20, 0.18, 0.18),
        ],
        canopy=(-0.95, 1.15, 0.36),
        stripe=(-3.8, 2.4, -0.34, -0.08),
        n_along=70,
    )
    fuselage(
        "cockpit_tub",
        [(-1.0, 0.12, 0.2, 0.05, 0.2), (-0.2, 0.12, 0.46, 0.08, 0.3), (1.15, 0.08, 0.4, 0.06, 0.25)],
        n_around=20,
        n_along=12,
    )
    for o in bpy.data.objects:
        if o.name.startswith("cockpit_tub") and o.type == "MESH" and "frame" not in o.name:
            o.data.materials.clear()
            o.data.materials.append(MATS["Mat_Dark"])
            for p in o.data.polygons:
                p.material_index = 0
    ellipsoid("cockpit_tub_torso", (-0.22, 0.05, 0.28), (0.2, 0.15, 0.24), "Mat_Trim")
    ellipsoid("cockpit_tub_head", (-0.22, 0.09, 0.50), (0.10, 0.11, 0.10), "Mat_Body")

    # Aile à plan central plat et bouts relevés (deux lofts raccordés à la cassure).
    def inner(side, t):
        return (side * (0.40 + 2.10 * t), 0.78 - 0.02 * t, -0.24, 1.66 - 0.04 * t, 0.0)

    def outer(side, t):
        return (side * (2.50 + 1.86 * t), 0.76 - 0.36 * t, -0.24 + 0.46 * t, 1.62 - 0.72 * t, 0.0)

    for side, tag in ((-1.0, "L"), (1.0, "R")):
        loft(f"wing{tag}_in", [section(inner(side, i / 8), 0.0, 1.0, 0.15, 0.03) for i in range(9)])
        loft(f"wing{tag}_break", [section(outer(side, t), 0.0, 1.0, 0.14, 0.03) for t in (0.0, 0.05)])
        loft(f"wing{tag}_out", [section(outer(side, 0.05 + 0.80 * i / 8), 0.0, 0.73, 0.13, 0.03) for i in range(9)])
        loft(f"aileron{tag}", [section(outer(side, 0.08 + 0.74 * i / 6), 0.745, 1.0, 0.13, 0.03) for i in range(7)])
        bands = ["Mat_Trim"] * 4
        loft(f"wing{tag}_tip", [section(outer(side, 0.85 + 0.15 * i / 4), 0.0, 1.0, 0.12, 0.02) for i in range(5)],
             ring_mats=bands)

    tail_hinge = 0.62

    def fin_at(t):
        return (-3.20 - 0.55 * t, 0.26 + 1.12 * t, 1.00 - 0.45 * t)

    ts = [i / 8 for i in range(9)]
    loft("fin", [fin_section(*fin_at(t), 0.0, tail_hinge, 0.10) for t in ts], "Mat_Trim")
    loft("rudder", [fin_section(*fin_at(0.02 + 0.96 * t), tail_hinge + 0.015, 1.0, 0.10) for t in ts])

    def stab_at(x):
        s = abs(x) / 1.5
        return (x, -3.40 - 0.12 * s, 0.20, 0.82 - 0.24 * s, 0.0)

    for side, tag in ((1.0, "R"), (-1.0, "L")):
        loft(f"stab{tag}", [section(stab_at(side * 1.5 * i / 8), 0.0, tail_hinge, 0.09, 0.0) for i in range(9)])
    loft("elevator", [section(stab_at(-1.46 + 2.92 * i / 16), tail_hinge + 0.015, 1.0, 0.09, 0.0) for i in range(17)],
         "Mat_Trim")

    # Cône d'hélice seul : les pales tournantes sont ajoutées par le moteur.
    fuselage("spinner", [(2.60, -0.04, 0.17, 0.17, 0.17), (2.78, -0.04, 0.12, 0.12, 0.12),
                         (2.94, -0.04, 0.006, 0.006, 0.006)], nose_trim_from=0.0, n_around=24, n_along=12)

    for name, x, y in (("wheel_nose", 0.0, 1.85), ("wheel_mainL", -1.12, 0.22), ("wheel_mainR", 1.12, 0.22)):
        r = 0.16 if x == 0.0 else 0.19
        wheel(name, (x, y, -0.72), r, 0.11 if x == 0.0 else 0.14)
        tube(f"wheel_strut{x:+.0f}{y:.0f}", [Vector((x * 0.96, y + 0.02, -0.30)), Vector((x, y, -0.66))], 0.045,
             "Mat_Body")
        ellipsoid(f"trim_fairing{x:+.0f}{y:.0f}", (x, y - 0.02, -0.63), (0.12, 0.36, 0.14), "Mat_Trim")
    tube("tow_hook", [Vector((0.0, -4.16, 0.08)), Vector((0.0, -4.34, 0.05))], 0.02, "Mat_Dark")

    export(out_path)


def main() -> None:
    build_sailplane(GLIDERS_DIR / "dg101g.glb", 15.0, 7.00, False, (0.012, 0.15, 0.62, 1.0), wheel_retract=False)
    build_sailplane(GLIDERS_DIR / "asw20.glb", 15.0, 6.82, True, (0.62, 0.02, 0.02, 1.0))
    build_sailplane(GLIDERS_DIR / "discus2c.glb", 18.0, 6.78, True, (0.80, 0.19, 0.012, 1.0))
    build_sailplane(GLIDERS_DIR / "ash31mi.glb", 21.0, 7.21, True, (0.012, 0.28, 0.12, 1.0))
    build_dr400_tug(TUG_DIR / "dr400_180r.glb")
    print("OK: 5 modeles .glb generes sous assets/models/.")


if __name__ == "__main__":
    main()
