"""Arbres de la forêt : maillage proche et imposteurs hémi-octaédriques.

Pour chaque essence : un arbre très détaillé (milliers de cartes de feuillage) est « photographié » depuis 8 × 8 directions
(couleur puis normale) ; un arbre allégé du même squelette sert de près. Formes et proportions inventées d'après les
silhouettes courantes (voir tools/blender/README.md), hauteur nominale 1.

Usage :
  python3 tools/blender/foret_textures.py
  blender -b --python-exit-code 1 --python tools/blender/foret.py -- --vues /tmp/vues [essences…]
  python3 tools/blender/foret_atlas.py /tmp/vues

Repère de la grille (à tenir identique dans `foret.wesl`) : case (i, j), e = (i, j)/7 × 2 − 1,
p = ((e.x + e.y)/2, (e.x − e.y)/2), direction vers la caméra = normaliser(p.x, 1 − |p.x| − |p.y|, p.y) en repère glTF.
"""

from __future__ import annotations

import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

RACINE = Path(__file__).resolve().parent.parent.parent
ATLAS = RACINE / "assets" / "textures" / "foret" / "feuillage.png"
SORTIE = RACINE / "assets" / "models" / "foret"

ESSENCES = ["chene", "hetre", "peuplier", "erable", "epicea", "pin_sylvestre", "sapin", "buisson"]
N_VUES = 8
RAYON = 0.64  # sphère englobante, centre à mi-hauteur
CENTRE = Vector((0.0, 0.0, 0.5))


class Toile:
    """Soupe de triangles : positions (Blender, Z haut), normales, UV, couleurs."""

    def __init__(self):
        self.p, self.n, self.uv, self.c, self.f, self.mat = [], [], [], [], [], []

    def sommet(self, p, n, uv, c):
        self.p.append(p)
        self.n.append(n)
        self.uv.append(uv)
        self.c.append(c)
        return len(self.p) - 1

    def face(self, idx, mat):
        self.f.append(idx)
        self.mat.append(mat)


def tube(t: Toile, a: Vector, b: Vector, r0: float, r1: float, cotes: int, teinte):
    axe = (b - a).normalized()
    u = axe.orthogonal().normalized()
    v = axe.cross(u)
    bas, haut = [], []
    for k in range(cotes):
        ang = k / cotes * math.tau
        n = u * math.cos(ang) + v * math.sin(ang)
        c = teinte
        bas.append(t.sommet(a + n * r0, n, (0, 0), c))
        haut.append(t.sommet(b + n * r1, n, (0, 0), c))
    for k in range(cotes):
        j = (k + 1) % cotes
        t.face((bas[k], bas[j], haut[j], haut[k]), 1)


def carte(t: Toile, essence: int, base: Vector, axe: Vector, cote: Vector, long: float, large: float, centre_houppier: Vector, ombre: float):
    """Rameau : `base` au pied de la case, `axe` vers la pointe. Normales bombées autour du houppier."""
    col, lig = essence % 4, essence // 4
    coins = [(-0.5, 0.0), (0.5, 0.0), (0.5, 1.0), (-0.5, 1.0)]
    idx = []
    for x, y in coins:
        p = base + cote * (x * large) + axe * (y * long)
        d = p - centre_houppier
        n = (d.normalized() + Vector((0, 0, 0.35))).normalized()
        u = (col + 0.004 + 0.992 * (x + 0.5)) / 4.0
        v = 1.0 - (lig + 0.996 - 0.992 * y) / 2.0
        idx.append(t.sommet(p, n, (u, v), (ombre, ombre, ombre, 1.0)))
    t.face(tuple(idx), 0)


def au_hasard(rng) -> Vector:
    while True:
        v = Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), rng.uniform(-1, 1)))
        if 0.05 < v.length <= 1.0:
            return v.normalized()


FEUILLUS = {
    # essence : (bas du houppier, rayon horizontal, demi-hauteur, hauteur du centre, tronc)
    "chene": (0.20, 0.38, 0.37, 0.61, 0.036),
    "hetre": (0.16, 0.33, 0.41, 0.58, 0.030),
    "peuplier": (0.08, 0.14, 0.46, 0.53, 0.024),
    "erable": (0.22, 0.34, 0.35, 0.63, 0.030),
    "buisson": (0.0, 0.46, 0.46, 0.46, 0.0),
}
ECORCE = {"chene": (0.11, 0.075, 0.045), "hetre": (0.22, 0.20, 0.17), "peuplier": (0.19, 0.17, 0.11), "erable": (0.15, 0.11, 0.07),
          "epicea": (0.10, 0.060, 0.038), "pin_sylvestre": (0.26, 0.11, 0.045), "sapin": (0.13, 0.11, 0.09), "buisson": (0.10, 0.07, 0.04)}


def feuillu(essence: str, fin: bool) -> Toile:
    rang = ESSENCES.index(essence)
    rng = random.Random(500 + rang)
    bas, rx, rz, cz, r = FEUILLUS[essence]
    centre = Vector((0, 0, cz))
    t = Toile()
    bois = (*ECORCE[essence], 1.0)
    # Bosses du houppier : la silhouette n'est jamais une boule.
    # Des grosses et des petites, certaines détachées : contour déchiqueté, trouées de ciel.
    lobes = []
    for k in range(17):
        d = au_hasard(rng)
        loin = 0.62 if k < 11 else 0.92
        rayon = rng.uniform(0.34, 0.54) if k < 11 else rng.uniform(0.16, 0.28)
        lobes.append((Vector((d.x * rx * loin, d.y * rx * loin, cz + d.z * rz * (loin + 0.04))), rayon))
    lobes.append((centre.copy(), 0.56))
    if r > 0:
        tube(t, Vector((0, 0, 0)), Vector((0, 0, cz * 0.75)), r * 1.5, r * 0.75, 7 if fin else 5, bois)
        tube(t, Vector((0, 0, cz * 0.75)), Vector((0, 0, cz + rz * 0.5)), r * 0.75, r * 0.15, 5, bois)
        for k, (c, _) in enumerate(lobes[:-1]):
            if not fin and k % 2:
                continue
            depart = Vector((0, 0, max(bas * 0.8, c.z - rng.uniform(0.12, 0.24))))
            tube(t, depart, c, r * 0.45, r * 0.08, 4, bois)
    n, taille = (3600, 0.082) if fin else (390, 0.19)
    if essence == "buisson":
        n, taille = (1900, 0.12) if fin else (160, 0.26)
    if essence == "peuplier":
        n, taille = (2600, 0.068) if fin else (320, 0.145)
    for i in range(n):
        lc, lr = lobes[i % len(lobes)]
        d = au_hasard(rng)
        k = lr * rng.uniform(0.62, 1.0)
        p = lc + Vector((d.x * rx * k, d.y * rx * k, d.z * rz * k))
        if p.z < max(0.02, bas):
            p.z = max(0.02, bas) + rng.uniform(0.0, 0.08)
        dehors = (p - Vector((0, 0, cz))).normalized()
        axe = (dehors * 0.7 + au_hasard(rng) * 0.8 + Vector((0, 0, 0.25))).normalized()
        cote = axe.cross(au_hasard(rng)).normalized()
        # Ombre propre : sombre au cœur et en bas.
        e = math.hypot(p.x, p.y) / rx
        h = (p.z - cz) / rz
        ombre = max(0.38, min(1.0, 0.45 + 0.40 * math.hypot(e, h) + 0.20 * h))
        long = taille * rng.uniform(0.8, 1.2)
        carte(t, rang, p - axe * (long * 0.5), axe, cote, long, long, centre, ombre)
    return t


def resineux(essence: str, fin: bool) -> Toile:
    rang = ESSENCES.index(essence)
    rng = random.Random(700 + rang)
    t = Toile()
    bois = (*ECORCE[essence], 1.0)
    pin = essence == "pin_sylvestre"
    # Le pin sylvestre : écorce brune en bas, saumonée vers la cime.
    bas_bois = (0.11, 0.070, 0.045, 1.0) if pin else bois
    tube(t, Vector((0, 0, 0)), Vector((0, 0, 0.55)), 0.030, 0.018, 7 if fin else 5, bas_bois)
    tube(t, Vector((0, 0, 0.55)), Vector((0, 0, 0.95)), 0.018, 0.003, 5, bois)
    if pin:
        centre = Vector((0, 0, 0.66))
        touffes = []
        for k in range(30):
            a = k * 2.4 + rng.uniform(-0.3, 0.3)
            z = 0.34 + 0.62 * (k / 29) + rng.uniform(-0.03, 0.03)
            portee = 0.24 * math.sqrt(max(0.06, 1.0 - ((z - 0.60) / 0.40) ** 2)) * rng.uniform(0.65, 1.15)
            bout = Vector((math.cos(a) * portee, math.sin(a) * portee, z + 0.03))
            tube(t, Vector((0, 0, z - 0.07)), bout, 0.010, 0.002, 4, bois)
            touffes.append(bout)
        n, taille = (2400, 0.12) if fin else (240, 0.23)
        for i in range(n):
            c = touffes[i % len(touffes)]
            d = au_hasard(rng)
            p = c + Vector((d.x * 0.09, d.y * 0.09, d.z * 0.045))
            axe = (au_hasard(rng) + Vector((0, 0, 0.7))).normalized()
            cote = axe.cross(au_hasard(rng)).normalized()
            ombre = max(0.35, min(1.0, 0.45 + 0.45 * (p.z - 0.3) + d.z * 0.35))
            carte(t, rang, p - axe * (taille * 0.45), axe, cote, taille, taille, centre, ombre)
        return t
    sapin = essence == "sapin"
    pied, base = (0.13, 0.27) if sapin else (0.07, 0.29)
    etages, par = (44, 8) if fin else (17, 6)
    for k in range(etages):
        u = k / (etages - 1)
        z = pied + (0.97 - pied) * u
        rayon = base * (1.0 - u) ** (0.75 if sapin else 0.95) + 0.035
        for j in range(par):
            a = j / par * math.tau + k * 0.9 + rng.uniform(-0.25, 0.25)
            dehors = Vector((math.cos(a), math.sin(a), 0))
            pente = (-0.42 + 0.75 * u) if not sapin else (-0.12 + 0.45 * u)
            axe = (dehors + Vector((0, 0, pente + rng.uniform(-0.1, 0.1)))).normalized()
            cote = axe.cross(Vector((0, 0, 1))).normalized()
            # Le rameau est un peu roulé : visible de côté comme de dessus.
            cote = (Matrix.Rotation(rng.uniform(-0.7, 0.7), 3, axe) @ cote).normalized()
            long = rayon * rng.uniform(0.85, 1.12)
            large = long * (0.92 if fin else 1.15)
            ombre = max(0.40, min(1.0, 0.55 + 0.45 * u + rng.uniform(-0.08, 0.08)))
            carte(t, rang, Vector((0, 0, z)), axe, cote, long, large, Vector((0, 0, z - 0.18)), ombre)
    for j in range(4):
        a = j * math.pi / 4
        carte(t, rang, Vector((0, 0, 0.86)), Vector((0, 0, 1)), Vector((math.cos(a), math.sin(a), 0)), 0.14, 0.09, Vector((0, 0, 0.8)), 1.0)
    return t


def arbre(essence: str, fin: bool) -> Toile:
    return resineux(essence, fin) if essence in ("epicea", "pin_sylvestre", "sapin") else feuillu(essence, fin)


def maillage(nom: str, t: Toile, materiaux) -> bpy.types.Mesh:
    me = bpy.data.meshes.new(nom)
    me.from_pydata([tuple(p) for p in t.p], [], [list(f) for f in t.f])
    for m in materiaux:
        me.materials.append(m)
    uv = me.uv_layers.new(name="UVMap")
    col = me.color_attributes.new(name="Col", type="FLOAT_COLOR", domain="POINT")
    for poly, mat in zip(me.polygons, t.mat):
        poly.material_index = mat
        poly.use_smooth = True
        for li in poly.loop_indices:
            uv.data[li].uv = t.uv[me.loops[li].vertex_index]
    for i, c in enumerate(t.c):
        col.data[i].color = c
    me.use_auto_smooth = True
    me.normals_split_custom_set_from_vertices([tuple(n) for n in t.n])
    return me


def exporter(essence: str) -> int:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    mats = [bpy.data.materials.new("Feuillage"), bpy.data.materials.new("Ecorce")]
    for m in mats:
        m.use_nodes = True
        nt = m.node_tree
        attr = nt.nodes.new("ShaderNodeVertexColor")
        attr.layer_name = "Col"
        nt.links.new(attr.outputs["Color"], nt.nodes["Principled BSDF"].inputs["Base Color"])
    t = arbre(essence, False)
    ob = bpy.data.objects.new(essence, maillage(essence, t, mats))
    bpy.context.collection.objects.link(ob)
    SORTIE.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(SORTIE / f"{essence}.glb"), export_format="GLB", export_yup=True,
                              export_normals=True, export_colors=True, export_apply=False)
    return sum(len(f) - 2 for f in t.f)


def matiere_rendu(nom: str, passe: str, feuillage: bool, image) -> bpy.types.Material:
    m = bpy.data.materials.new(nom)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    sortie = nt.nodes.new("ShaderNodeOutputMaterial")
    emission = nt.nodes.new("ShaderNodeEmission")
    couleur = nt.nodes.new("ShaderNodeVertexColor")
    couleur.layer_name = "Col"
    tex = None
    if feuillage:
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = image
    if passe == "couleur":
        if tex:
            mult = nt.nodes.new("ShaderNodeVectorMath")
            mult.operation = "MULTIPLY"
            nt.links.new(tex.outputs["Color"], mult.inputs[0])
            nt.links.new(couleur.outputs["Color"], mult.inputs[1])
            nt.links.new(mult.outputs[0], emission.inputs["Color"])
        else:
            nt.links.new(couleur.outputs["Color"], emission.inputs["Color"])
    else:
        if feuillage:
            # Normale bombée autour du houppier, calculée dans le repère de l'arbre.
            coord = nt.nodes.new("ShaderNodeTexCoord")
            sous = nt.nodes.new("ShaderNodeVectorMath")
            sous.operation = "SUBTRACT"
            sous.inputs[1].default_value = (0.0, 0.0, 0.55)
            nt.links.new(coord.outputs["Object"], sous.inputs[0])
            norm = nt.nodes.new("ShaderNodeVectorMath")
            norm.operation = "NORMALIZE"
            nt.links.new(sous.outputs[0], norm.inputs[0])
            haut = nt.nodes.new("ShaderNodeVectorMath")
            haut.operation = "ADD"
            haut.inputs[1].default_value = (0.0, 0.0, 0.35)
            nt.links.new(norm.outputs[0], haut.inputs[0])
            source = nt.nodes.new("ShaderNodeVectorMath")
            source.operation = "NORMALIZE"
            nt.links.new(haut.outputs[0], source.inputs[0])
            vecteur = source.outputs[0]
        else:
            geo = nt.nodes.new("ShaderNodeNewGeometry")
            vers = nt.nodes.new("ShaderNodeVectorTransform")
            vers.vector_type, vers.convert_from, vers.convert_to = "NORMAL", "WORLD", "OBJECT"
            nt.links.new(geo.outputs["Normal"], vers.inputs[0])
            vecteur = vers.outputs[0]
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        nt.links.new(vecteur, sep.inputs[0])
        neg = nt.nodes.new("ShaderNodeMath")
        neg.operation = "MULTIPLY"
        neg.inputs[1].default_value = -1.0
        nt.links.new(sep.outputs["Y"], neg.inputs[0])
        comb = nt.nodes.new("ShaderNodeCombineXYZ")  # repère glTF : (x, z, −y)
        nt.links.new(sep.outputs["X"], comb.inputs["X"])
        nt.links.new(sep.outputs["Z"], comb.inputs["Y"])
        nt.links.new(neg.outputs[0], comb.inputs["Z"])
        code = nt.nodes.new("ShaderNodeVectorMath")
        code.operation = "MULTIPLY_ADD"
        code.inputs[1].default_value = (0.5, 0.5, 0.5)
        code.inputs[2].default_value = (0.5, 0.5, 0.5)
        nt.links.new(comb.outputs[0], code.inputs[0])
        nt.links.new(code.outputs[0], emission.inputs["Color"])
    if tex:
        melange = nt.nodes.new("ShaderNodeMixShader")
        vide = nt.nodes.new("ShaderNodeBsdfTransparent")
        nt.links.new(tex.outputs["Alpha"], melange.inputs["Fac"])
        nt.links.new(vide.outputs[0], melange.inputs[1])
        nt.links.new(emission.outputs[0], melange.inputs[2])
        nt.links.new(melange.outputs[0], sortie.inputs["Surface"])
    else:
        nt.links.new(emission.outputs[0], sortie.inputs["Surface"])
    return m


def direction(i: int, j: int) -> Vector:
    """Direction vers la caméra, repère glTF."""
    ex, ey = i / (N_VUES - 1) * 2 - 1, j / (N_VUES - 1) * 2 - 1
    px, pz = (ex + ey) / 2, (ex - ey) / 2
    return Vector((px, 1 - abs(px) - abs(pz), pz)).normalized()


def photographier(essence: str, dossier: Path, cote_vue: int) -> None:
    toile = arbre(essence, True)
    for passe in ("couleur", "normale"):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        sc = bpy.context.scene
        image = bpy.data.images.load(str(ATLAS))
        mats = [matiere_rendu("f", passe, True, image), matiere_rendu("e", passe, False, None)]
        me = maillage(essence, toile, mats)
        pas = 2 * RAYON
        for j in range(N_VUES):
            for i in range(N_VUES):
                d = direction(i, j)
                droite = Vector((d.z, 0, -d.x))
                droite = droite.normalized() if droite.length > 1e-5 else Vector((1, 0, 0))
                haut = d.cross(droite).normalized()
                b = lambda v: Vector((v.x, -v.z, v.y))  # glTF → Blender
                m = Matrix((b(droite), -b(d), b(haut)))
                case = Vector(((i - (N_VUES - 1) / 2) * pas, 0.0, ((N_VUES - 1) / 2 - j) * pas))
                ob = bpy.data.objects.new(f"v{i}_{j}", me)
                ob.matrix_world = Matrix.Translation(case - m @ CENTRE) @ m.to_4x4()
                sc.collection.objects.link(ob)
        cam = bpy.data.cameras.new("cam")
        cam.type, cam.ortho_scale = "ORTHO", N_VUES * pas
        cam.clip_start, cam.clip_end = 0.1, 100.0
        co = bpy.data.objects.new("cam", cam)
        co.location, co.rotation_euler = (0, -30, 0), (math.pi / 2, 0, 0)
        sc.collection.objects.link(co)
        sc.camera = co
        sc.render.engine = "CYCLES"
        sc.cycles.samples = 24 if passe == "couleur" else 12
        sc.cycles.use_denoising = False
        sc.cycles.use_adaptive_sampling = False
        sc.cycles.transparent_max_bounces = 256
        sc.cycles.max_bounces = 2
        sc.cycles.filter_width = 1.2
        sc.render.film_transparent = True
        sc.render.resolution_x = sc.render.resolution_y = N_VUES * cote_vue
        sc.view_settings.view_transform = "Standard" if passe == "couleur" else "Raw"
        sc.render.image_settings.file_format = "PNG"
        sc.render.image_settings.color_mode = "RGBA"
        sc.render.dither_intensity = 0.0
        sc.render.filepath = str(dossier / f"{essence}_{passe}.png")
        bpy.ops.render.render(write_still=True)


def main() -> None:
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    dossier, cote = None, 128
    noms = []
    it = iter(args)
    for a in it:
        if a == "--vues":
            dossier = Path(next(it))
        elif a == "--cote":
            cote = int(next(it))
        else:
            noms.append(a)
    for e in noms or ESSENCES:
        print(f"{e} : {exporter(e)} triangles de près", flush=True)
        if dossier:
            dossier.mkdir(parents=True, exist_ok=True)
            photographier(e, dossier, cote)
            print(f"{e} : vues rendues", flush=True)


if __name__ == "__main__":
    main()
