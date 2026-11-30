"""Outils communs aux scripts Blender du cockpit et du pilote (flight-glider).

Repère Blender : nez vers +Y, haut vers +Z, droite vers +X, mètres, origine = centre de gravité.
L'export glTF (Y haut) convertit (x, y, z) Blender -> (x, z, -y) : nez vers -Z, haut +Y, droite +X.

Ce module ne dépend que de bpy / bmesh / mathutils (Python de Blender).
"""
import math
import os

import bmesh
import bpy
from mathutils import Matrix, Vector

RACINE = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
TEXTURES = os.path.join(RACINE, "assets", "textures")
MODELES = os.path.join(RACINE, "assets", "models")

# ------------------------------------------------------------------ constantes partagées
V = Vector
EYE = V((0.0, 0.90, 0.42))            # point d'oeil imposé

# Pilote assis (adulte moyen, 1,75 m), semi-allongé : tronc incliné d'environ 27 degrés
HIP = V((0.0, 1.045, -0.22))           # centre des hanches
NECK = V((0.0, 0.79, 0.28))           # base du cou (pivot de la tête)
TRUNK_LEN = (NECK - HIP).length
T_AX = (NECK - HIP).normalized()       # axe du tronc, bassin -> cou
FB = V((0.0, -T_AX.z, T_AX.y)).normalized()  # direction « devant » du tronc (perpendiculaire à l'axe)
if FB.y < 0:
    FB = -FB
HEAD_C = V((0.0, 0.805, 0.425))       # centre de la tête
SHOULDER_X = 0.185
HIP_X = 0.105
ANKLE_X = 0.12
ANKLE_Y = 1.90
ANKLE_Z = -0.24
FOOT_DIR = V((0.0, 0.82, 0.57)).normalized()    # talon -> orteils (pointe vers l'avant et le haut)
SOLE_N = V((0.0, 0.57, -0.82)).normalized()     # normale de la semelle (vers l'avant et le bas)
AIRBRAKE_PIVOT = V((-0.255, 1.26, 0.0))   # levier d'aérofreins (console gauche)
AIRBRAKE_TILT = 20.0                       # inclinaison vers l'arrière (degrés)
AIRBRAKE_LEN = 0.12
STICK_PIVOT = V((0.0, 1.25, -0.34))
STICK_LEN = 0.45
SEAT_SURFACE_Z = -0.335               # dessus du coussin sous le bassin
SEAT_ORIGIN = V((0.0, 1.045, -0.335))  # pilot_seat_origin : sur la surface d'assise, sous les hanches

# Planche de bord : plan incliné, face vers le pilote (haut vers l'avant)
PANEL_TILT = math.radians(20.0)
PANEL_P0 = V((0.0, 1.62, 0.09))       # centre de la face avant de la planche
PANEL_U = V((1.0, 0.0, 0.0))
PANEL_V = V((0.0, math.sin(PANEL_TILT), math.cos(PANEL_TILT)))      # haut de la planche
PANEL_N = V((0.0, -math.cos(PANEL_TILT), math.sin(PANEL_TILT)))     # normale vers le pilote
# Repère local du panneau : X = droite, Y = -normale (vers l'avant, derrière la face), Z = haut du panneau.
# Après export glTF : X, Y glTF = Z_b = haut du panneau, Z glTF = -Y_b = normale vers le pilote.
PANEL_M = Matrix((PANEL_U, -PANEL_N, PANEL_V)).transposed().to_4x4()
PANEL_M.translation = PANEL_P0


TORSO_REF = 0.505                      # longueur de référence des sections (m)
KS = TRUNK_LEN / TORSO_REF             # le tronc réel est plus long : s est exprimé en unités de référence


def torso_point(s, x=0.0, f=0.0):
    """Point dans le repère du tronc : s = abscisse le long de l'axe (unités de référence, 0,505 = cou),
    x = latéral, f = décalage vers l'avant du tronc."""
    return HIP + T_AX * (s * KS) + FB * f + V((x, 0, 0))


# Sections du tronc : (s, demi-largeur, demi-profondeur, décalage avant)
TORSO_SECTIONS = [
    (0.04, 0.168, 0.108, 0.000),
    (0.18, 0.150, 0.096, 0.006),
    (0.32, 0.168, 0.112, 0.010),
    (0.42, 0.176, 0.104, 0.000),
    (0.47, 0.186, 0.084, -0.010),
    (0.49, 0.118, 0.068, -0.010),
    (0.505, 0.066, 0.056, -0.010),
]
SUPER_P = 2.4


def section_at(s):
    ss = TORSO_SECTIONS
    if s <= ss[0][0]:
        return ss[0][1:]
    for a, b in zip(ss, ss[1:]):
        if a[0] <= s <= b[0]:
            k = (s - a[0]) / (b[0] - a[0])
            return tuple(a[i] * (1 - k) + b[i] * k for i in (1, 2, 3))
    return ss[-1][1:]


def torso_surface(s, x=0.0, front=True):
    """Décalage f de la surface du tronc (devant ou derrière) à l'abscisse s et au latéral x."""
    rx, rf, off = section_at(s)
    q = max(0.0, 1.0 - (abs(x) / rx) ** SUPER_P) ** (1.0 / SUPER_P)
    return off + rf * q if front else off - rf * q


def two_bone(root, target, l1, l2, pole):
    """Position du coude/genou pour une chaîne à deux os (cinématique inverse analytique)."""
    d = target - root
    dist = d.length
    dh = d / dist
    dist = min(dist, (l1 + l2) * 0.9995)
    a = (l1 * l1 - l2 * l2 + dist * dist) / (2 * dist)
    h = math.sqrt(max(l1 * l1 - a * a, 0.0))
    p = pole - dh * pole.dot(dh)
    p.normalize()
    return root + dh * a + p * h


# ------------------------------------------------------------------ scène
def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    MATS.clear()
    WORLD.clear()
    TEXTURED.clear()


WORLD = {}          # nom d'objet -> matrice monde voulue (évite d'attendre la mise à jour du graphe)
MATS = {}
TEXTURED = set()    # matériaux qui ont des textures (=> UV nécessaires)


# ------------------------------------------------------------------ matériaux
def _image(nom, couleur):
    chemin = os.path.join(TEXTURES, nom)
    if not os.path.exists(chemin):
        raise FileNotFoundError(f"texture absente : {chemin} (lancer d'abord : python tools/blender/textures.py)")
    for im in bpy.data.images:
        if im.name == nom:
            return im
    im = bpy.data.images.load(chemin)
    im.name = nom
    im.colorspace_settings.name = couleur
    return im


def mat(nom, couleur=(0.5, 0.5, 0.5), rough=0.5, metal=0.0, emission=None, emission_force=0.0,
        ior=None, transmission=None, base_tex=None, rough_tex=None, normal_tex=None, normal_force=1.0,
        emission_tex=None, extend=False):
    """Matériau PBR (Principled BSDF). Les textures sont chargées depuis assets/textures/."""
    if nom in MATS:
        return MATS[nom]
    m = bpy.data.materials.new(nom)
    m.use_nodes = True
    m.use_backface_culling = True   # glTF doubleSided = false
    nt = m.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (700, 0)
    p = nt.nodes.new("ShaderNodeBsdfPrincipled")
    p.location = (400, 0)
    nt.links.new(p.outputs["BSDF"], out.inputs["Surface"])
    p.inputs["Base Color"].default_value = (*couleur, 1.0)
    p.inputs["Metallic"].default_value = metal
    p.inputs["Roughness"].default_value = rough
    if ior is not None:
        p.inputs["IOR"].default_value = ior
    if transmission is not None:
        p.inputs["Transmission Weight"].default_value = transmission
    if emission is not None:
        p.inputs["Emission Color"].default_value = (*emission, 1.0)
        p.inputs["Emission Strength"].default_value = emission_force

    def tex(nom_img, couleur_img, y):
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = _image(nom_img, couleur_img)
        t.location = (-200, y)
        t.interpolation = "Linear"
        t.extension = "EXTEND" if extend else "REPEAT"
        return t

    if base_tex:
        t = tex(base_tex, "sRGB", 300)
        nt.links.new(t.outputs["Color"], p.inputs["Base Color"])
        TEXTURED.add(nom)
    if emission_tex:
        t = tex(emission_tex, "sRGB", 0)
        nt.links.new(t.outputs["Color"], p.inputs["Emission Color"])
        p.inputs["Emission Strength"].default_value = emission_force
        TEXTURED.add(nom)
    if rough_tex:
        t = tex(rough_tex, "Non-Color", -300)
        sep = nt.nodes.new("ShaderNodeSeparateColor")
        sep.location = (100, -300)
        nt.links.new(t.outputs["Color"], sep.inputs["Color"])
        nt.links.new(sep.outputs["Green"], p.inputs["Roughness"])
        TEXTURED.add(nom)
    if normal_tex:
        t = tex(normal_tex, "Non-Color", -600)
        nm = nt.nodes.new("ShaderNodeNormalMap")
        nm.location = (100, -600)
        nm.inputs["Strength"].default_value = normal_force
        nt.links.new(t.outputs["Color"], nm.inputs["Color"])
        nt.links.new(nm.outputs["Normal"], p.inputs["Normal"])
        TEXTURED.add(nom)
    MATS[nom] = m
    return m


# ------------------------------------------------------------------ géométrie bmesh
def rot_to(direction, ref=V((0, 0, 1))):
    """Matrice 4x4 qui envoie ref sur direction."""
    d = V(direction).normalized()
    q = ref.rotation_difference(d)
    return q.to_matrix().to_4x4()


def _new_verts(bm, avant):
    return [v for v in bm.verts if v not in avant]


def box(bm, size, M=None, bevel=0.0, seg=2):
    """Parallélépipède centré (size = (sx, sy, sz)), transformé par M (monde), biseauté."""
    avant = set(bm.verts)
    r = bmesh.ops.create_cube(bm, size=1.0)
    for v in r["verts"]:
        v.co = V((v.co.x * size[0], v.co.y * size[1], v.co.z * size[2]))
    if bevel > 0:
        geom = list({e for v in r["verts"] for e in v.link_edges})
        bmesh.ops.bevel(bm, geom=geom, offset=bevel, offset_type="OFFSET", segments=seg, profile=0.5,
                        affect="EDGES")
    nv = _new_verts(bm, avant)
    if M is not None:
        bmesh.ops.transform(bm, matrix=M, verts=nv)
    return nv


def cone(bm, r1, r2, h, M=None, segs=16, caps=True):
    """Cône tronqué / cylindre centré, axe Z local, base r1 en -h/2, sommet r2 en +h/2."""
    avant = set(bm.verts)
    bmesh.ops.create_cone(bm, cap_ends=caps, cap_tris=False, segments=segs, radius1=r1, radius2=r2, depth=h)
    nv = _new_verts(bm, avant)
    if M is not None:
        bmesh.ops.transform(bm, matrix=M, verts=nv)
    return nv


def tube_between(bm, a, b, r1, r2=None, segs=12, caps=True):
    a, b = V(a), V(b)
    mid = (a + b) * 0.5
    M = Matrix.Translation(mid) @ rot_to(b - a)
    return cone(bm, r1, r1 if r2 is None else r2, (b - a).length, M, segs, caps)


def sphere(bm, radii, center, rot=None, segs=14, rings=8):
    """Ellipsoïde (rx, ry, rz) centrée en center ; rot = matrice 3x3/4x4 optionnelle."""
    avant = set(bm.verts)
    r = bmesh.ops.create_uvsphere(bm, u_segments=segs, v_segments=rings, radius=1.0)
    for v in r["verts"]:
        v.co = V((v.co.x * radii[0], v.co.y * radii[1], v.co.z * radii[2]))
    nv = _new_verts(bm, avant)
    M = Matrix.Translation(center)
    if rot is not None:
        M = M @ Matrix(rot).to_4x4()
    bmesh.ops.transform(bm, matrix=M, verts=nv)
    return nv


def superellipse(count, a, b, p=2.4):
    pts = []
    for i in range(count):
        t = 2 * math.pi * i / count
        c, s = math.cos(t), math.sin(t)
        pts.append((a * math.copysign(abs(c) ** (2 / p), c), b * math.copysign(abs(s) ** (2 / p), s)))
    return pts


def loft(bm, rings, ring_closed=True, loop=False, cap_start="none", cap_end="none"):
    """Surface passant par des anneaux de points (listes de Vector de même taille)."""
    vr = [[bm.verts.new(p) for p in ring] for ring in rings]
    m, k = len(vr), len(vr[0])
    nseg = k if ring_closed else k - 1
    faces = []
    for i in range(m if loop else m - 1):
        a, b = vr[i], vr[(i + 1) % m]
        for j in range(nseg):
            j2 = (j + 1) % k
            try:
                faces.append(bm.faces.new((a[j], a[j2], b[j2], b[j])))
            except ValueError:
                pass
    for ring, mode, rev in ((vr[0], cap_start, True), (vr[-1], cap_end, False)):
        if mode == "ngon":
            try:
                faces.append(bm.faces.new(list(reversed(ring)) if rev else ring))
            except ValueError:
                pass
        elif mode == "fan":
            c = sum((v.co for v in ring), V()) / len(ring)
            ap = bm.verts.new(c)
            for j in range(k):
                j2 = (j + 1) % k
                try:
                    faces.append(bm.faces.new((ring[j2], ring[j], ap) if rev else (ring[j], ring[j2], ap)))
                except ValueError:
                    pass
    return faces


def sweep(bm, pts, section, radii=1.0, side=None, cap="ngon", loop=False):
    """Balaye une section 2D [(a, b)...] le long d'une polyligne.
    a = axe « côté » (side si fourni, sinon transport parallèle), b = axe normal."""
    pts = [V(p) for p in pts]
    n = len(pts)
    rings = []
    prev = None
    for i, p in enumerate(pts):
        if loop:
            t = pts[(i + 1) % n] - pts[(i - 1) % n]
        else:
            t = pts[min(i + 1, n - 1)] - pts[max(i - 1, 0)]
        t = t.normalized()
        if side is not None:
            S = V(side) - t * V(side).dot(t)
        else:
            ref = prev if prev is not None else (V((0, 0, 1)) if abs(t.z) < 0.9 else V((1, 0, 0)))
            S = ref - t * ref.dot(t)
        S.normalize()
        prev = S
        Nn = t.cross(S)
        r = radii[i] if isinstance(radii, (list, tuple)) else radii
        rings.append([p + S * (a * r) + Nn * (b * r) for a, b in section])
    return loft(bm, rings, True, loop, cap, cap)


def circle_section(segs, a=1.0, b=1.0):
    return [(a * math.cos(2 * math.pi * i / segs), b * math.sin(2 * math.pi * i / segs)) for i in range(segs)]


def limb(bm, A, B, r0, r1, segs=12, cap_seg=3, mids=None):
    """Capsule effilée de A (rayon r0) à B (rayon r1), extrémités hémisphériques.
    mids = [(t, facteur_rayon)] pour renfler (t de 0 à 1 le long de A->B)."""
    A, B = V(A), V(B)
    d = (B - A).normalized()
    L = (B - A).length
    rings = []
    for i in range(1, cap_seg + 1):
        ph = (math.pi / 2) * i / cap_seg
        rings.append((A - d * r0 * math.cos(ph), r0 * math.sin(ph)))
    for t, k in (mids or []):
        rr = r0 + (r1 - r0) * t
        rings.append((A + d * L * t, rr * k))
    for i in range(cap_seg, 0, -1):
        ph = (math.pi / 2) * i / cap_seg
        rings.append((B + d * r1 * math.cos(ph), r1 * math.sin(ph)))
    out = []
    ref = V((1, 0, 0)) if abs(d.x) < 0.9 else V((0, 1, 0))
    S = (ref - d * ref.dot(d)).normalized()
    Nn = d.cross(S)
    for c, r in rings:
        out.append([c + S * (r * math.cos(2 * math.pi * j / segs)) + Nn * (r * math.sin(2 * math.pi * j / segs))
                    for j in range(segs)])
    return loft(bm, out, True, False, "fan", "fan")


def lathe(bm, profile, M=None, segs=24, closed_profile=False, apex_start=False, apex_end=False):
    """Solide de révolution autour de Z : profile = [(rayon, z)...]. closed_profile : boucle
    (ex. anneau). apex_* : fermer par un éventail (rayon 0 sur l'axe)."""
    rings = [[V((r * math.cos(2 * math.pi * j / segs), r * math.sin(2 * math.pi * j / segs), z))
              for j in range(segs)] for r, z in profile]
    avant = set(bm.verts)
    loft(bm, rings, True, closed_profile,
         "fan" if apex_start else "none", "fan" if apex_end else "none")
    nv = _new_verts(bm, avant)
    if M is not None:
        bmesh.ops.transform(bm, matrix=M, verts=nv)
    return nv


def extrude_poly(bm, pts, vec):
    """Prisme : polygone (liste de points 3D, ordre quelconque) extrudé de vec."""
    vs = [bm.verts.new(p) for p in pts]
    f = bm.faces.new(vs)
    r = bmesh.ops.extrude_face_region(bm, geom=[f])
    nv = [e for e in r["geom"] if isinstance(e, bmesh.types.BMVert)]
    bmesh.ops.translate(bm, vec=V(vec), verts=nv)
    return vs + nv


def mirror_x(bm, verts):
    """Duplique verts en miroir (x -> -x). Retourne les nouveaux sommets."""
    r = bmesh.ops.mirror(bm, geom=verts_geom(verts), axis="X", merge_dist=-1)
    return r


def verts_geom(verts):
    geom = list(verts)
    for v in verts:
        geom.extend(v.link_edges)
        geom.extend(v.link_faces)
    out = []
    seen = set()
    for g in geom:
        if g not in seen:
            seen.add(g)
            out.append(g)
    return out


def orient_outward(bm, point, outward=True):
    """Surface ouverte : oriente les normales vers l'extérieur (ou l'intérieur) par rapport à point."""
    bm.normal_update()
    tot = 0.0
    for f in bm.faces:
        tot += f.normal.dot(f.calc_center_median() - point) * f.calc_area()
    if (tot < 0) == outward:
        bmesh.ops.reverse_faces(bm, faces=list(bm.faces))


def closed_normals(bm):
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))


def uv_box(bm, tile):
    """UV par projection « boîte » en mètres (face -> axe dominant), tile = taille du motif en m."""
    uvl = bm.loops.layers.uv.verify()
    bm.normal_update()
    for f in bm.faces:
        n = f.normal
        ax = max(range(3), key=lambda i: abs(n[i]))
        for lp in f.loops:
            c = lp.vert.co
            if ax == 0:
                uv = (c.y, c.z)
            elif ax == 1:
                uv = (c.x, c.z)
            else:
                uv = (c.x, c.y)
            lp[uvl].uv = (uv[0] / tile, uv[1] / tile)


def uv_disc(bm, radius, scale=1.0, plane="XZ"):
    """UV planaires centrés : le disque de rayon `radius` couvre l'image (scale < 1 = zoom)."""
    uvl = bm.loops.layers.uv.verify()
    for f in bm.faces:
        for lp in f.loops:
            c = lp.vert.co
            a, b = (c.x, c.z) if plane == "XZ" else (c.x, c.y)
            lp[uvl].uv = (0.5 + 0.5 * scale * a / radius, 0.5 + 0.5 * scale * b / radius)


def uv_rect(bm, w, h, plane="XZ"):
    uvl = bm.loops.layers.uv.verify()
    for f in bm.faces:
        for lp in f.loops:
            c = lp.vert.co
            a, b = (c.x, c.z) if plane == "XZ" else (c.x, c.y)
            lp[uvl].uv = (0.5 + a / w, 0.5 + b / h)


# ------------------------------------------------------------------ objets
def _matrix(pivot):
    if isinstance(pivot, Matrix):
        return pivot.copy()
    return Matrix.Translation(V(pivot))


def emit(nom, bm, materiau, pivot, parent=None, tile=0.3, smooth=True, angle=40.0, local=False,
         extras=None, solidify=0.0, uv_done=False):
    """Crée l'objet `nom` depuis bm. pivot = point ou matrice monde du pivot (origine du noeud).
    Géométrie en coordonnées monde (local=False) ou déjà dans le repère du noeud (local=True)."""
    W = _matrix(pivot)
    if not local:
        bmesh.ops.transform(bm, matrix=W.inverted(), verts=bm.verts)
    if smooth:
        bm.normal_update()
        lim = math.radians(angle)
        for e in bm.edges:
            if len(e.link_faces) == 2 and e.calc_face_angle(0.0) > lim:
                e.smooth = False
        for f in bm.faces:
            f.smooth = True
    if materiau.name in TEXTURED and not uv_done:
        uv_box(bm, tile)
    me = bpy.data.meshes.new(nom)
    bm.to_mesh(me)
    bm.free()
    me.materials.append(materiau)
    ob = bpy.data.objects.new(nom, me)
    bpy.context.scene.collection.objects.link(ob)
    _place(ob, W, parent)
    if solidify:
        md = ob.modifiers.new("epaisseur", "SOLIDIFY")
        md.thickness = solidify
        md.offset = -1.0
    for k, v in (extras or {}).items():
        ob[k] = v
    return ob


def _place(ob, W, parent):
    WORLD[ob.name] = W
    if parent is not None:
        ob.parent = parent
        ob.matrix_parent_inverse = Matrix.Identity(4)
        ob.matrix_basis = WORLD[parent.name].inverted() @ W
    else:
        ob.matrix_world = W


def empty(nom, pivot, parent=None, kind="PLAIN_AXES", size=0.03, extras=None):
    ob = bpy.data.objects.new(nom, None)
    ob.empty_display_type = kind
    ob.empty_display_size = size
    bpy.context.scene.collection.objects.link(ob)
    _place(ob, _matrix(pivot), parent)
    for k, v in (extras or {}).items():
        ob[k] = v
    return ob


def new_bm():
    return bmesh.new()


# ------------------------------------------------------------------ export
def export_glb(chemin):
    os.makedirs(os.path.dirname(chemin), exist_ok=True)
    bpy.context.view_layer.update()
    bpy.ops.export_scene.gltf(
        filepath=chemin, export_format="GLB", export_apply=True, export_yup=True, export_extras=True,
        export_cameras=False, export_lights=False, export_animations=False,
        export_image_format="AUTO", export_materials="EXPORT", use_selection=False,
        export_texcoords=True, export_normals=True)
    print("EXPORT", chemin, os.path.getsize(chemin), "octets")


def triangles(objs=None):
    dg = bpy.context.evaluated_depsgraph_get()
    n = 0
    for ob in (objs or bpy.data.objects):
        if ob.type == "MESH":
            me = ob.evaluated_get(dg).to_mesh()
            n += sum(len(p.vertices) - 2 for p in me.polygons)
            ob.evaluated_get(dg).to_mesh_clear()
    return n
