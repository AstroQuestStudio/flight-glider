"""Rend 4 aperçus du cockpit (et du pilote s'il existe) depuis les .glb exportés -> docs/images/37-cockpit-apercu-N.jpg

Lancer :  blender.exe --background --python tools/blender/apercus.py
Vues : 1 depuis l'oeil du pilote, 2 de côté, 3 de dessus, 4 gros plan de la planche.
Aperçus seulement : le fond, le sol et les lumières ne sont pas dans les .glb.
"""
import math
import os
import sys

import bpy
from mathutils import Vector as V

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fg_common as C  # noqa: E402

SORTIE = os.path.join(C.RACINE, "docs", "images")
os.makedirs(SORTIE, exist_ok=True)


def importer(nom):
    chemin = os.path.join(C.MODELES, nom)
    if os.path.exists(chemin):
        bpy.ops.import_scene.gltf(filepath=chemin)
        return True
    return False


def cacher(prefixes):
    for ob in bpy.data.objects:
        if any(ob.name == p or ob.name.startswith(p + ".") for p in prefixes):
            ob.hide_render = True
            ob.hide_viewport = True


def vitre_apercu():
    """Aperçu seulement : EEVEE floute la transmission (voile laiteux). On rend donc la vitre en alpha très
    faible (0,10) avec les mêmes rugosité/normale. Le .glb, lui, garde la transmission (KHR)."""
    for m in bpy.data.materials:
        if m.name.split(".")[0] == "glass" and m.use_nodes:
            p = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
            for nom in ("Transmission Weight",):
                if nom in p.inputs:
                    p.inputs[nom].default_value = 0.0
            p.inputs["Base Color"].default_value = (0.01, 0.015, 0.02, 1.0)  # seulement les reflets
            p.inputs["Alpha"].default_value = 0.18
            try:
                m.surface_render_method = "BLENDED"
            except Exception:
                pass


def regarder(cam, loc, cible, haut=V((0, 0, 1))):
    cam.location = V(loc)
    d = V(cible) - V(loc)
    cam.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
    bpy.context.view_layer.update()


def scene_base():
    sc = bpy.context.scene
    sc.render.engine = "BLENDER_EEVEE"
    try:
        sc.eevee.taa_render_samples = 24
        sc.eevee.use_raytracing = True
    except Exception as e:
        print("eevee", e)
    sc.render.resolution_x, sc.render.resolution_y = 1280, 720
    sc.render.image_settings.file_format = "JPEG"
    sc.render.image_settings.quality = 82
    try:
        sc.view_settings.view_transform = "AgX"
        sc.view_settings.exposure = -0.8
    except Exception:
        pass
    # ciel
    w = bpy.data.worlds.new("ciel")
    sc.world = w
    w.use_nodes = True
    nt = w.node_tree
    bg = nt.nodes["Background"]
    try:
        sky = nt.nodes.new("ShaderNodeTexSky")
        sky.sun_elevation = math.radians(42)
        sky.sun_rotation = math.radians(120)
        sky.sun_disc = False   # le soleil est la lampe ci-dessous (évite le double éclairage)
        nt.links.new(sky.outputs["Color"], bg.inputs["Color"])
        bg.inputs["Strength"].default_value = 0.55
    except Exception as e:
        print("sky", e)
        bg.inputs["Color"].default_value = (0.45, 0.62, 0.9, 1)
    soleil = bpy.data.lights.new("soleil", "SUN")
    soleil.energy = 2.2
    so = bpy.data.objects.new("soleil", soleil)
    sc.collection.objects.link(so)
    so.rotation_euler = (math.radians(48), 0, math.radians(120))
    # sol d'aperçu (hors modèle)
    bpy.ops.mesh.primitive_plane_add(size=60, location=(0, 1, -1.4))
    sol = bpy.context.object
    m = bpy.data.materials.new("sol")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.05, 0.09, 0.03, 1)
    sol.data.materials.append(m)
    cam = bpy.data.cameras.new("cam")
    co = bpy.data.objects.new("cam", cam)
    sc.collection.objects.link(co)
    sc.camera = co
    cam.clip_start = 0.01
    cam.clip_end = 50
    return sc, co, cam


def rendre(sc, nom):
    sc.render.filepath = os.path.join(SORTIE, nom)
    bpy.ops.render.render(write_still=True)
    print("RENDU", sc.render.filepath, os.path.getsize(sc.render.filepath) // 1024, "Ko")


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    ok_c = importer("cockpit.glb")
    ok_p = importer("pilote.glb")
    print("cockpit", ok_c, "pilote", ok_p)
    sc, co, cam = scene_base()
    vitre_apercu()

    # 1 : depuis l'oeil (tête et cheveux cachés)
    cacher(["head", "hair", "head_hair", "neck"])
    cam.type = "PERSP"
    cam.lens = 15
    regarder(co, C.EYE, C.EYE + V((0, 1, -0.30)))
    rendre(sc, "37-cockpit-apercu-1.jpg")
    for ob in bpy.data.objects:
        if ob.name.split(".")[0] in ("head", "hair"):
            ob.hide_render = False
            ob.hide_viewport = False

    # 2 : de côté, en coupe (cuve et nez masqués pour voir l'intérieur)
    cacher(["cockpit_tub", "nose_deck"])
    cam.type = "ORTHO"
    cam.ortho_scale = 2.9
    regarder(co, V((4.0, 0.95, 0.12)), V((0, 0.95, 0.12)))
    rendre(sc, "37-cockpit-apercu-2.jpg")

    # 3 : de dessus (nez en haut de l'image)
    for ob in bpy.data.objects:
        if ob.name in ("cockpit_tub", "nose_deck"):
            ob.hide_render = False
            ob.hide_viewport = False

    cam.sensor_fit = "VERTICAL"
    cam.ortho_scale = 3.0
    regarder(co, V((0, 1.0, 4.0)), V((0, 1.0, 0.0)))
    co.rotation_euler = (0, 0, 0)
    rendre(sc, "37-cockpit-apercu-3.jpg")

    # 4 : gros plan de la planche, vu du pilote
    cam.type = "PERSP"
    cam.sensor_fit = "AUTO"
    cam.lens = 40
    cacher(["head", "hair"])
    cible = C.PANEL_P0 + C.PANEL_V * 0.01
    regarder(co, cible + C.PANEL_N * 0.55 + V((0.0, 0, 0.0)), cible)
    rendre(sc, "37-cockpit-apercu-4.jpg")


main()
