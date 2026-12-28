"""Pose les pièces mobiles d'un GLB d'après leurs propriétés (commande, axe, course, courbe) et rend des vues de contrôle.

blender -b --python tools/blender/aeronefs/poser.py -- fichier.glb sortie.png "aerofreins=1,volets=.5" vue [--taille 900x600] [--rayons 48]
vue = "x,y,z>cx,cy,cz@focale" en repère glTF Blender (x droite, y avant, z haut, mètres) ; plusieurs triplets (sortie, poses, vue) se suivent.
"""

import json
import math
import struct
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Quaternion, Vector


def lire(p):
    b = Path(p).read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    return json.loads(b[20:20 + n])


def fraction(e, v):
    c = e.get("courbe")
    if not c:
        return v
    if v <= c[0][0]:
        return c[0][1]
    for (a, x), (b, y) in zip(c, c[1:]):
        if v <= b:
            return x + (y - x) * (v - a) / (b - a) if b > a else y
    return c[-1][1]


def deplacement(e, v):
    """Matrice locale (repère Blender) de la pièce pour la valeur v."""
    x, y, z = e["axe"]
    a = Vector((x, -z, y))
    f = fraction(e, v) * e["course"]
    return Matrix.Translation(a * f) if e.get("mouvement") == "translation" else Matrix.Rotation(math.radians(f), 4, a)


def charger(chemins, cacher=()):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    mob = []
    for ch in chemins:
        avant = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=str(ch))
        neufs = [o for o in bpy.data.objects if o not in avant]
        doc = {n["name"]: n for n in lire(ch)["nodes"]}
        for o in neufs:
            n = o.name
            if n not in doc and n.rsplit(".", 1)[0] in doc:
                n = n.rsplit(".", 1)[0]
            if any(n.startswith(c) for c in cacher):
                o.hide_render = True
            e = doc.get(n, {}).get("extras", {})
            if "commande" in e:
                mob.append((o, e, o.matrix_basis.copy()))
    return mob


def poser(mob, valeurs):
    for o, e, m in mob:
        o.matrix_basis = m @ deplacement(e, valeurs.get(e["commande"], 0.0))


def studio(taille, rayons):
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.samples = rayons
    sc.cycles.use_denoising = False  # le Blender de la distribution est compilé sans débruiteur
    sc.cycles.caustics_reflective = sc.cycles.caustics_refractive = False
    sc.cycles.sample_clamp_indirect = 2
    sc.cycles.max_bounces = 5
    sc.render.resolution_x, sc.render.resolution_y = taille
    sc.view_settings.view_transform = "Filmic"
    sc.view_settings.look = "Medium High Contrast"
    w = bpy.data.worlds.new("ciel")
    sc.world = w
    w.use_nodes = True
    nt = w.node_tree
    c = nt.nodes.new("ShaderNodeTexSky")
    c.sky_type = "NISHITA"
    c.sun_elevation, c.sun_rotation, c.sun_intensity, c.sun_size = math.radians(42), math.radians(215), .35, math.radians(3)
    nt.links.new(c.outputs[0], nt.nodes["Background"].inputs[0])
    nt.nodes["Background"].inputs[1].default_value = .22
    bpy.ops.mesh.primitive_plane_add(size=80, location=(0, 0, -2.2))
    m = bpy.data.materials.new("sol")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.16, .19, .13, 1)
    m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 1
    bpy.context.object.data.materials.append(m)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.clip_start = .01
    bpy.context.collection.objects.link(cam)
    sc.camera = cam
    return cam


def viser(cam, vue):
    v, f = vue.split("@")
    a, b = (Vector([float(k) for k in q.split(",")]) for q in v.split(">"))
    cam.location = a
    cam.data.lens = float(f)
    cam.rotation_mode = "QUATERNION"
    cam.rotation_quaternion = (b - a).to_track_quat("-Z", "Y")


def main():
    a = sys.argv[sys.argv.index("--") + 1:]
    opt = lambda n, d: a[a.index(n) + 1] if n in a else d
    taille = tuple(int(v) for v in opt("--taille", "900x600").split("x"))
    rayons = int(opt("--rayons", "64"))
    cacher = tuple(k for k in opt("--cacher", "").split(",") if k)
    pos, i = [], 0
    while i < len(a):
        if a[i].startswith("--"):
            i += 2
            continue
        pos.append(a[i])
        i += 1
    mob = charger(pos[0].split("+"), cacher)
    cam = studio(taille, rayons)
    for k in range(1, len(pos), 3):
        val = {q.split("=")[0]: float(q.split("=")[1]) for q in pos[k + 1].split(",") if "=" in q}
        poser(mob, val)
        viser(cam, pos[k + 2])
        bpy.context.scene.render.filepath = pos[k]
        bpy.ops.render.render(write_still=True)
        print("VUE", pos[k], flush=True)


if __name__ == "__main__":
    main()
