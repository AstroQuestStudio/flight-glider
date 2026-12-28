"""Rend les couches des affiches (écrans de chargement et menu) à partir de nos propres modèles.

Une affiche est un dossier `assets/menu/affiches/<nom>/` : quelques images de même cadrage, de l'arrière vers l'avant, et
`affiche.json` qui dit de combien chacune bouge. Remplacer une image (même nom) suffit à changer l'affiche.

Usage : blender -b --python-exit-code 1 --python rendre.py -- <element> <sortie.png> [--brouillon]
  éléments : paysage, dehors, planeur:<fichier.glb>:<pose>, vignette:<fichier.glb>
Le montage des couches (ciel, placement des nuages) se fait dans `monter.py`, hors de Blender.
"""

import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector, noise

RACINE = Path(__file__).resolve().parents[3]
LARGEUR, HAUTEUR = 2048, 1152
# Direction du soleil (vers le soleil), commune à tous les éléments d'une ambiance. Caméra : regard vers +Y, +X à droite.
AMBIANCES = {
    "midi": {"soleil": (-0.45, -0.35, 0.82), "couleur": (1.0, 0.95, 0.88), "force": 4.2,
             "brume": (0.50, 0.62, 0.78), "ambiant": (0.36, 0.50, 0.75), "ambiant_force": 0.85},
    "soir": {"soleil": (-0.82, 0.42, 0.24), "couleur": (1.0, 0.58, 0.28), "force": 5.0,
             "brume": (0.78, 0.45, 0.30), "ambiant": (0.32, 0.30, 0.52), "ambiant_force": 0.8},
}


def vider():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def scene_de_rendu(ambiance, brouillon, echantillons, largeur=LARGEUR, hauteur=HAUTEUR):
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.samples = max(8, echantillons // (6 if brouillon else 1))
    s.cycles.use_denoising = False  # Blender sans débruiteur : on calcule plus, puis on réduit l'image.
    s.render.film_transparent = True
    k = 0.4 if brouillon else 1.0
    s.render.resolution_x, s.render.resolution_y = int(largeur * k), int(hauteur * k)
    s.render.image_settings.file_format = "PNG"
    s.render.image_settings.color_mode = "RGBA"
    s.view_settings.view_transform = "Standard"
    a = AMBIANCES[ambiance]
    monde = bpy.data.worlds.new("monde")
    s.world = monde
    monde.use_nodes = True
    fond = monde.node_tree.nodes["Background"]
    fond.inputs["Color"].default_value = (*a["ambiant"], 1.0)
    fond.inputs["Strength"].default_value = a["ambiant_force"]
    lampe = bpy.data.lights.new("soleil", "SUN")
    lampe.energy = a["force"]
    lampe.color = a["couleur"]
    lampe.angle = math.radians(0.6)
    o = bpy.data.objects.new("soleil", lampe)
    s.collection.objects.link(o)
    o.rotation_euler = Vector(a["soleil"]).normalized().to_track_quat("Z", "Y").to_euler()
    return s


def camera(position, cible, focale, fin=200000.0):
    c = bpy.data.cameras.new("cam")
    c.lens = focale
    c.clip_end = fin
    o = bpy.data.objects.new("cam", c)
    bpy.context.scene.collection.objects.link(o)
    o.location = position
    o.rotation_euler = (Vector(cible) - Vector(position)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.camera = o
    return o


def rendre(sortie):
    bpy.context.scene.render.filepath = str(Path(sortie).resolve())
    bpy.ops.render.render(write_still=True)


# --- Paysage : bocage vu d'en haut -------------------------------------------------------------------------------------

PARCELLES = [(0.085, 0.175, 0.035), (0.13, 0.23, 0.05), (0.19, 0.29, 0.07), (0.47, 0.36, 0.11), (0.36, 0.30, 0.13),
             (0.21, 0.13, 0.07), (0.10, 0.20, 0.06), (0.55, 0.47, 0.20)]


def avec_brume(nt, couleur, ambiance, portee):
    """Sortie de matériau : surface diffuse qui se fond dans la brume avec la distance à l'œil."""
    n = nt.nodes
    diffus = n.new("ShaderNodeBsdfDiffuse")
    nt.links.new(couleur, diffus.inputs["Color"])
    voile = n.new("ShaderNodeEmission")
    voile.inputs["Color"].default_value = (*AMBIANCES[ambiance]["brume"], 1.0)
    dist = n.new("ShaderNodeCameraData")
    echelle = n.new("ShaderNodeMath")
    echelle.operation = "MULTIPLY"
    echelle.inputs[1].default_value = -1.0 / portee
    expo = n.new("ShaderNodeMath")
    expo.operation = "EXPONENT"
    part = n.new("ShaderNodeMath")
    part.operation = "SUBTRACT"
    part.inputs[0].default_value = 1.0
    nt.links.new(dist.outputs["View Distance"], echelle.inputs[0])
    nt.links.new(echelle.outputs[0], expo.inputs[0])
    nt.links.new(expo.outputs[0], part.inputs[1])
    mix = n.new("ShaderNodeMixShader")
    nt.links.new(part.outputs[0], mix.inputs[0])
    nt.links.new(diffus.outputs[0], mix.inputs[1])
    nt.links.new(voile.outputs[0], mix.inputs[2])
    nt.links.new(mix.outputs[0], n["Material Output"].inputs["Surface"])


def materiau_uni(nom, couleur, ambiance, portee):
    m = bpy.data.materials.new(nom)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.remove(nt.nodes["Principled BSDF"])
    rgb = nt.nodes.new("ShaderNodeRGB")
    rgb.outputs[0].default_value = (*couleur, 1.0)
    avec_brume(nt, rgb.outputs[0], ambiance, portee)
    return m


class Bocage:
    """Parcelles en cellules de Voronoï, partagées par la couleur du sol et la pose des haies."""

    def __init__(self, graine, pas=260.0):
        self.alea = random.Random(graine)
        self.pas = pas
        self.germes = {}

    def germe(self, i, j):
        if (i, j) not in self.germes:
            a = random.Random(i * 73856093 ^ j * 19349663)
            self.germes[(i, j)] = ((i + a.random()) * self.pas, (j + a.random()) * self.pas * 1.0,
                                   a.randrange(len(PARCELLES)), a.random())
        return self.germes[(i, j)]

    def cellule(self, x, y):
        """(distance au bord de la parcelle, couleur, hasard de la parcelle) au point (x, y)."""
        # Bords un peu tordus : une haie suit rarement une droite parfaite.
        x += 35.0 * noise.noise((x / 420.0, y / 420.0, 0.0))
        y += 35.0 * noise.noise((x / 420.0, y / 420.0, 7.0))
        i, j = math.floor(x / self.pas), math.floor(y / self.pas)
        deux = [1e9, 1e9]
        proche = None
        for di in (-1, 0, 1):
            for dj in (-1, 0, 1):
                gx, gy, c, h = self.germe(i + di, j + dj)
                d = math.hypot(x - gx, y - gy)
                if d < deux[0]:
                    deux = [d, deux[0]]
                    proche = (c, h)
                elif d < deux[1]:
                    deux[1] = d
        return (deux[1] - deux[0]) * 0.5, PARCELLES[proche[0]], proche[1]


def relief(x, y):
    """Plaine doucement vallonnée ; un coteau (le mont) au second plan à gauche."""
    h = 45.0 * noise.fractal((x / 2600.0, y / 2600.0, 3.0), 0.9, 2.0, 4)
    mont = max(0.0, 1.0 - ((x + 2500.0) / 2400.0) ** 2 - ((y - 5200.0) / 1500.0) ** 2)
    lointain = max(0.0, (y - 14000.0) / 22000.0)
    return h + 130.0 * mont ** 0.5 + lointain * 420.0 * max(0.0, noise.noise((x / 6000.0, y / 6000.0, 11.0)) + 0.25)


def grille(nom, ys, demi_largeur, colonnes, bocage):
    """Secteur de sol : lignes à distances croissantes, largeur proportionnelle (peu de sommets au loin)."""
    verts, couleurs, faces = [], [], []
    for y in ys:
        demi = demi_largeur(y)
        for k in range(colonnes):
            x = demi * (2.0 * k / (colonnes - 1) - 1.0)
            verts.append((x, y, relief(x, y)))
            bord, couleur, h = bocage.cellule(x, y)
            grain = 1.0 + 0.16 * noise.noise((x / 37.0, y / 37.0, 1.0)) + 0.10 * (h - 0.5)
            sillon = 1.0 + 0.06 * math.sin((x * math.cos(h * 6.3) + y * math.sin(h * 6.3)) / 4.0)
            c = tuple(v * grain * sillon for v in couleur)
            if bord < 7.0:
                c = (0.045, 0.085, 0.025)
            couleurs.append((*c, 1.0))
    for i in range(len(ys) - 1):
        for k in range(colonnes - 1):
            a = i * colonnes + k
            faces.append((a, a + 1, a + colonnes + 1, a + colonnes))
    m = bpy.data.meshes.new(nom)
    m.from_pydata(verts, [], faces)
    att = m.color_attributes.new("sol", "FLOAT_COLOR", "POINT")
    att.data.foreach_set("color", [v for c in couleurs for v in c])
    for p in m.polygons:
        p.use_smooth = True
    o = bpy.data.objects.new(nom, m)
    bpy.context.scene.collection.objects.link(o)
    return o


def arbre_type(nom, couleur, ambiance, graine):
    """Houppier bosselé, réutilisé par instances."""
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=3, radius=1.0)
    o = bpy.context.object
    for v in o.data.vertices:
        v.co *= 1.0 + 0.42 * noise.noise(v.co * 2.3 + Vector((graine, 0, 0)))
        v.co.z *= 1.15
        v.co.z += 0.7
    o.data.materials.append(materiau_uni(nom, couleur, ambiance, 17000.0))
    m = o.data
    bpy.data.objects.remove(o)
    return m


def paysage(sortie, ambiance, brouillon):
    vider()
    scene_de_rendu(ambiance, brouillon, 48)
    bocage = Bocage(7)
    ys, y = [], 150.0
    while y < 60000.0:
        ys.append(y)
        y *= 1.0042 if not brouillon else 1.012
    sol = grille("sol", ys, lambda y: 0.75 * y + 700.0, 900 if not brouillon else 300, bocage)
    m = bpy.data.materials.new("sol")
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.remove(nt.nodes["Principled BSDF"])
    att = nt.nodes.new("ShaderNodeAttribute")
    att.attribute_name = "sol"
    avec_brume(nt, att.outputs["Color"], ambiance, 17000.0)
    sol.data.materials.append(m)

    types = [arbre_type(f"arbre{i}", c, ambiance, i * 13.0)
             for i, c in enumerate([(0.045, 0.10, 0.025), (0.07, 0.14, 0.03), (0.035, 0.075, 0.03)])]
    alea = random.Random(3)
    poses = 0

    def planter(x, y, taille):
        o = bpy.data.objects.new("a", alea.choice(types))
        o.location = (x, y, relief(x, y))
        o.scale = (taille, taille, taille * alea.uniform(0.85, 1.35))
        o.rotation_euler.z = alea.uniform(0, 6.3)
        bpy.context.scene.collection.objects.link(o)

    # Haies et bosquets : serrés près de l'œil, puis de plus en plus clairs.
    for _ in range(420000 if not brouillon else 40000):
        y = 200.0 * math.exp(alea.random() * math.log(9000.0 / 200.0))
        x = alea.uniform(-1.0, 1.0) * (0.72 * y + 500.0)
        bord, _, h = bocage.cellule(x, y)
        bois = noise.noise((x / 900.0, y / 900.0, 5.0)) > 0.32
        haie = bord < 6.0 and noise.noise((x / 300.0, y / 300.0, 9.0)) > -0.15
        if bois or haie:
            planter(x, y, alea.uniform(3.5, 7.0))
            poses += 1
    # Un village et son clocher, pour l'échelle.
    mur = materiau_uni("mur", (0.62, 0.55, 0.45), ambiance, 17000.0)
    toit = materiau_uni("toit", (0.20, 0.10, 0.09), ambiance, 17000.0)
    for cx, cy, nb in [(650.0, 2300.0, 70), (-1500.0, 3900.0, 45), (2100.0, 6800.0, 90)]:
        for i in range(nb):
            x, y = cx + alea.gauss(0, 120), cy + alea.gauss(0, 150)
            l, p, hm = alea.uniform(5, 11), alea.uniform(4, 6), alea.uniform(3, 5)
            if i == 0:
                l, p, hm = 4.0, 4.0, 24.0
            z = relief(x, y)
            angle = alea.uniform(0, 3.14)
            v = [(-l, -p, 0), (l, -p, 0), (l, p, 0), (-l, p, 0), (-l, -p, hm), (l, -p, hm), (l, p, hm), (-l, p, hm),
                 (-l, 0, hm + p * 0.9), (l, 0, hm + p * 0.9)]
            f = [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (4, 5, 9, 8), (6, 7, 8, 9), (5, 6, 9), (7, 4, 8)]
            mesh = bpy.data.meshes.new("maison")
            mesh.from_pydata(v, [], f)
            mesh.materials.append(mur)
            mesh.materials.append(toit)
            mesh.polygons[4].material_index = 1
            mesh.polygons[5].material_index = 1
            o = bpy.data.objects.new("maison", mesh)
            o.location, o.rotation_euler.z = (x, y, z), angle
            bpy.context.scene.collection.objects.link(o)
    print("arbres:", poses)
    camera((0.0, 0.0, 620.0), (0.0, 4000.0, 400.0), 30.0)
    rendre(sortie)


# --- Vue du terrain par les portes du hangar ------------------------------------------------------------------------------

def herbe_grasse(nom, teinte, ambiance, bandes=0.0):
    """Herbe marbrée à plusieurs échelles ; `bandes` : contraste des passages de tondeuse."""
    m = bpy.data.materials.new(nom)
    m.use_nodes = True
    nt = m.node_tree
    n = nt.nodes
    n.remove(n["Principled BSDF"])
    coord = n.new("ShaderNodeNewGeometry")

    def bruit(echelle, etirement=(1.0, 1.0, 1.0)):
        carte = n.new("ShaderNodeMapping")
        carte.inputs["Scale"].default_value = etirement
        nt.links.new(coord.outputs["Position"], carte.inputs["Vector"])
        t = n.new("ShaderNodeTexNoise")
        t.inputs["Scale"].default_value = echelle
        t.inputs["Detail"].default_value = 6.0
        t.inputs["Roughness"].default_value = 0.65
        nt.links.new(carte.outputs["Vector"], t.inputs["Vector"])
        return t.outputs["Fac"]

    def math_(op, a_, b_):
        o = n.new("ShaderNodeMath")
        o.operation = op
        for i, v in enumerate((a_, b_)):
            if isinstance(v, (int, float)):
                o.inputs[i].default_value = v
            else:
                nt.links.new(v, o.inputs[i])
        return o.outputs[0]

    # Gain autour de 1 : grandes taches, touffes, brins.
    gain = math_("ADD", math_("MULTIPLY", bruit(0.02), 0.9), math_("MULTIPLY", bruit(0.3, (1.0, 0.25, 1.0)), 0.7))
    gain = math_("ADD", gain, math_("MULTIPLY", bruit(5.0), 0.6))
    gain = math_("SUBTRACT", gain, 0.1)
    if bandes:
        sep = n.new("ShaderNodeSeparateXYZ")
        nt.links.new(coord.outputs["Position"], sep.inputs[0])
        onde = math_("SINE", math_("MULTIPLY", sep.outputs["X"], 0.9), 0.0)
        gain = math_("MULTIPLY", gain, math_("ADD", 1.0, math_("MULTIPLY", math_("SIGN", onde, 0.0), bandes)))
    mul = n.new("ShaderNodeVectorMath")
    mul.operation = "SCALE"
    mul.inputs[0].default_value = teinte
    nt.links.new(gain, mul.inputs["Scale"])
    avec_brume(nt, mul.outputs[0], ambiance, 6000.0)
    return m


def plaque(nom, x0, x1, y0, y1, z, mat):
    m = bpy.data.meshes.new(nom)
    m.from_pydata([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], [], [(0, 1, 2, 3)])
    m.materials.append(mat)
    o = bpy.data.objects.new(nom, m)
    bpy.context.scene.collection.objects.link(o)
    return o


def manche_a_air(x, y, ambiance):
    mat = materiau_uni("mat", (0.35, 0.36, 0.38), ambiance, 6000.0)
    orange = materiau_uni("orange", (0.85, 0.20, 0.02), ambiance, 6000.0)
    blanc = materiau_uni("blanc", (0.80, 0.80, 0.80), ambiance, 6000.0)
    bpy.ops.mesh.primitive_cylinder_add(radius=0.08, depth=6.0, location=(x, y, 3.0))
    bpy.context.object.data.materials.append(mat)
    for i in range(5):
        r0, r1 = 0.45 - i * 0.055, 0.45 - (i + 1) * 0.055
        bpy.ops.mesh.primitive_cone_add(radius1=r0, radius2=r1, depth=0.55, location=(x + 0.35 + i * 0.55, y, 5.9 - i * 0.07),
                                        rotation=(0.0, math.radians(97), 0.0), end_fill_type="NOTHING")
        bpy.context.object.data.materials.append(orange if i % 2 == 0 else blanc)


def dehors(sortie, ambiance, brouillon):
    """La campagne vue à hauteur d'homme : la piste en herbe, des haies, des bois et des coteaux au loin."""
    vider()
    scene_de_rendu(ambiance, brouillon, 64)
    plaque("pre", -200, 200, 3.0, 340.0, 0.0, herbe_grasse("pre", (0.085, 0.165, 0.028), ambiance))
    plaque("piste", -26, 26, 14.0, 330.0, 0.01, herbe_grasse("piste", (0.15, 0.245, 0.05), ambiance, 0.09))
    for k, (y0, y1, teinte) in enumerate([(340.0, 700.0, (0.33, 0.27, 0.085)), (700.0, 1500.0, (0.07, 0.15, 0.03)),
                                           (1500.0, 3000.0, (0.20, 0.17, 0.08)), (3000.0, 30000.0, (0.09, 0.15, 0.05))]):
        d = y1 * 1.2 + 40.0
        plaque(f"champ{k}", -d, d, y0, y1, 0.0, herbe_grasse(f"champ{k}", teinte, ambiance))
    types = [arbre_type(f"arbre{i}", c, ambiance, i * 13.0)
             for i, c in enumerate([(0.045, 0.10, 0.025), (0.07, 0.14, 0.03), (0.035, 0.075, 0.03), (0.09, 0.13, 0.025)])]
    for m in types:
        for p in m.polygons:
            p.use_smooth = True
    alea = random.Random(11)

    def planter(x, y, z, t):
        # Trois houppiers par arbre : la silhouette n'est plus une boule.
        for dx, dz, k in ((0.0, 0.0, 1.0), (0.7, 0.35, 0.62), (-0.6, 0.6, 0.55)):
            o = bpy.data.objects.new("a", alea.choice(types))
            o.location = (x + dx * t + alea.uniform(-0.8, 0.8), y + alea.uniform(-0.8, 0.8), z + dz * t)
            o.scale = (t * k, t * k, t * k * alea.uniform(0.9, 1.4))
            o.rotation_euler = (alea.uniform(-0.2, 0.2), alea.uniform(-0.2, 0.2), alea.uniform(0, 6.3))
            bpy.context.scene.collection.objects.link(o)

    nombre = 2000 if brouillon else 9000
    for _ in range(nombre):
        y = 340.0 * math.exp(alea.random() * math.log(5000.0 / 340.0))
        x = alea.uniform(-0.9, 0.9) * y
        haie = min(abs(y - v) for v in (350.0, 700.0, 1500.0, 3000.0)) < 8.0 + y * 0.008
        if haie and noise.noise((x / 90.0, y / 90.0, 4.0)) < -0.12:
            continue
        if not haie and noise.noise((x / 240.0, y / 240.0, 2.0)) < 0.36:
            continue
        planter(x, y, 0.0, alea.uniform(2.0, 4.6))
    # Coteaux au fond.
    nb = 220
    verts, faces = [], []
    for i in range(nb + 1):
        x = -7000.0 + 14000.0 * i / nb
        h = 120.0 + 150.0 * noise.fractal((x / 2200.0, 0.3, 5.0), 0.9, 2.0, 5)
        verts += [(x, 6000.0, 0.0), (x, 6300.0, max(20.0, h))]
        if i < nb:
            faces.append((2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1))
    m = bpy.data.meshes.new("coteau")
    m.from_pydata(verts, [], faces)
    m.materials.append(herbe_grasse("coteau", (0.05, 0.10, 0.04), ambiance))
    bpy.context.scene.collection.objects.link(bpy.data.objects.new("coteau", m))
    manche_a_air(24.0, 95.0, ambiance)
    # Un planeur en attente au bord de la piste, une aile posée.
    avant = set(bpy.context.scene.collection.all_objects)
    bpy.ops.import_scene.gltf(filepath=str(RACINE / "assets/models/planeurs/asw20.glb"))
    ajoutes = [o for o in bpy.context.scene.collection.all_objects if o not in avant]
    racine = bpy.data.objects.new("attente", None)
    bpy.context.scene.collection.objects.link(racine)
    for o in ajoutes:
        if o.parent is None:
            o.parent = racine
    racine.location = (-19.0, 62.0, 0.75)
    racine.rotation_euler = (0.0, math.radians(5.5), math.radians(118.0))
    camera((0.0, 0.0, 4.0), (0.0, 1000.0, 4.0 - 26.0), 30.0)
    rendre(sortie)


# --- Planeur ------------------------------------------------------------------------------------------------------------

# Pose : (roulis, tangage, lacet) en degrés, position de la caméra (repère de l'appareil), cible, focale.
POSES = {
    "virage": ((-30.0, 6.0, 0.0), (-11.0, -17.0, 6.0), (1.0, 0.0, 0.2), 52.0),
    "croisiere": ((8.0, 1.0, 0.0), (13.0, 14.0, 2.2), (0.0, -0.5, 0.2), 47.0),
    "face": ((14.0, 2.0, 0.0), (6.0, 19.0, 1.0), (0.0, 0.0, 0.3), 49.0),
}


def planeur(sortie, glb, pose, ambiance, brouillon):
    vider()
    scene_de_rendu(ambiance, brouillon, 96)
    # Le blanc d'un planeur au soleil garde son modelé.
    bpy.context.scene.view_settings.exposure = -0.55
    bpy.ops.import_scene.gltf(filepath=str(Path(glb).resolve()))
    objets = list(bpy.context.scene.collection.all_objects)
    racine = bpy.data.objects.new("appareil", None)
    bpy.context.scene.collection.objects.link(racine)
    for o in objets:
        if o.type in ("MESH", "EMPTY") and o.parent is None:
            o.parent = racine
    # En vol : train rentré s'il est escamotable (les roues fixes restent).
    for o in objets:
        if o.name.startswith(("wheel_main", "gear_door")) and o.get("mouvement") == "translation":
            o.hide_render = True
    (roulis, tangage, lacet), cam, cible, focale = POSES[pose]
    rot = (Matrix.Rotation(math.radians(lacet), 4, "Z") @ Matrix.Rotation(math.radians(tangage), 4, "X")
           @ Matrix.Rotation(math.radians(roulis), 4, "Y"))
    racine.matrix_world = rot
    camera(cam, cible, focale)
    rendre(sortie)


# --- Vignettes du hangar -------------------------------------------------------------------------------------------------

def vignette(sortie, glb, brouillon):
    """Petit portrait de trois quarts, posé au sol, cadré au plus juste."""
    vider()
    s = scene_de_rendu("midi", brouillon, 64, 960, 480)
    s.render.resolution_x, s.render.resolution_y = 960, 480
    s.view_settings.exposure = -0.45
    bpy.ops.import_scene.gltf(filepath=str(Path(glb).resolve()))
    cam = camera((7.0, 19.0, 6.5), (0.0, 0.0, 0.3), 70.0)
    bpy.context.view_layer.update()
    coins = []
    for o in s.collection.all_objects:
        if o.type == "MESH" and not o.hide_render:
            for c in o.bound_box:
                coins.extend(o.matrix_world @ Vector(c))
    place, _ = cam.camera_fit_coords(bpy.context.evaluated_depsgraph_get(), coins)
    avant = cam.matrix_world.to_quaternion() @ Vector((0.0, 0.0, 1.0))
    cam.location = Vector(place) + avant * 0.6
    rendre(sortie)


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    brouillon = "--brouillon" in args
    ambiance = "soir" if "--soir" in args else "midi"
    args = [a for a in args if not a.startswith("--")]
    element, sortie = args
    if element == "dehors":
        dehors(sortie, ambiance, brouillon)
    elif element == "paysage":
        paysage(sortie, ambiance, brouillon)
    elif element.startswith("vignette:"):
        vignette(sortie, RACINE / "assets/models/planeurs" / element.split(":")[1], brouillon)
    elif element.startswith("planeur:"):
        _, glb, pose = element.split(":")
        planeur(sortie, RACINE / "assets/models/planeurs" / glb, pose, ambiance, brouillon)
    else:
        raise SystemExit(f"élément inconnu : {element}")


main()
