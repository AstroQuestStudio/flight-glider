"""Planche d'aperçu des arbres procéduraux -> docs/images/99-arbres-procedureaux.jpg

En haut : les 7 espèces en LOD0 ; en dessous : leurs LOD1 (gauche) et LOD2 (droite). Les .glb sont ré-importés
tels qu'exportés (aucune donnée de l'aperçu n'est cuite dans les modèles). Le ciel uni, le soleil et les disques de
terre sous les pieds ne sont là que pour le rendu.

Lancer :  blender.exe --background --factory-startup --python tools/blender/apercus_arbres.py
"""
import math
import os
import sys

import bpy
from mathutils import Vector as V

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fg_common as C  # noqa: E402

ORDRE = ["chene", "hetre", "peuplier", "erable", "epicea", "pin_sylvestre", "sapin"]
NOMS = {"chene": "Chêne", "hetre": "Hêtre", "peuplier": "Peuplier", "erable": "Érable", "epicea": "Épicéa",
        "pin_sylvestre": "Pin sylvestre", "sapin": "Sapin"}
SORTIE = os.path.join(C.RACINE, "docs", "images", "99-arbres-procedureaux.jpg")
PAS = 1.45          # écart entre colonnes
ECH0, ECH1 = 1.75, 0.95
Z_HAUT, Z_BAS = 0.0, -1.95


def importer(nom, pos, echelle):
    avant = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(C.MODELES, "arbres", nom + ".glb"))
    nouveaux = [o for o in bpy.data.objects if o not in avant]
    racines = [o for o in nouveaux if o.parent is None]
    for o in racines:
        o.location = pos
        o.scale = (echelle,) * 3
    # disque de terre sous le pied (aperçu seulement)
    bpy.ops.mesh.primitive_circle_add(vertices=24, radius=0.16 * echelle * 1.6, fill_type="NGON",
                                      location=(pos[0], pos[1], pos[2] + 0.002))
    d = bpy.context.object
    d.data.materials.append(MAT_TERRE)
    return nouveaux


def etiquette(texte, pos, taille):
    cv = bpy.data.curves.new("txt", "FONT")
    cv.body = texte
    cv.size = taille
    cv.align_x = "CENTER"
    ob = bpy.data.objects.new("txt", cv)
    bpy.context.scene.collection.objects.link(ob)
    ob.location = pos
    ob.rotation_euler = (math.radians(90), 0, 0)
    ob.data.materials.append(MAT_TEXTE)


def mat_simple(nom, couleur, rough=1.0):
    m = bpy.data.materials.new(nom)
    m.use_nodes = True
    p = m.node_tree.nodes["Principled BSDF"]
    p.inputs["Base Color"].default_value = (*couleur, 1.0)
    p.inputs["Roughness"].default_value = rough
    return m


bpy.ops.wm.read_factory_settings(use_empty=True)
MAT_TERRE = mat_simple("terre", (0.20, 0.17, 0.12))
MAT_TEXTE = mat_simple("texte", (0.02, 0.02, 0.02))
sc = bpy.context.scene

compte = {}
for i, e in enumerate(ORDRE):
    x = (i - 3) * PAS
    importer(f"{e}_lod0", (x, 0.0, Z_HAUT), ECH0)
    importer(f"{e}_lod1", (x - 0.37, 0.0, Z_BAS), ECH1)
    importer(f"{e}_lod2", (x + 0.37, 0.0, Z_BAS), ECH1)
    etiquette(NOMS[e], (x, -0.4, Z_BAS - 0.42), 0.17)
etiquette("LOD0 (haut)  ·  LOD1 puis LOD2 (bas)", (0.0, -0.4, Z_BAS - 0.80), 0.13)

# rendu
sc.render.engine = "BLENDER_EEVEE"
try:
    sc.eevee.taa_render_samples = 32
except Exception as ex:
    print("eevee", ex)
sc.render.resolution_x, sc.render.resolution_y = 2700, 1250
sc.render.image_settings.file_format = "JPEG"
sc.render.image_settings.quality = 90
sc.view_settings.view_transform = "Standard"
w = bpy.data.worlds.new("ciel")
sc.world = w
w.use_nodes = True
bg = w.node_tree.nodes["Background"]
bg.inputs["Color"].default_value = (0.42, 0.62, 0.90, 1.0)
bg.inputs["Strength"].default_value = 0.85
soleil = bpy.data.lights.new("soleil", "SUN")
soleil.energy = 3.2
soleil.angle = math.radians(2.0)
so = bpy.data.objects.new("soleil", soleil)
sc.collection.objects.link(so)
so.rotation_euler = (math.radians(52), math.radians(8), math.radians(-32))
cam = bpy.data.cameras.new("cam")
cam.type = "ORTHO"
cam.ortho_scale = 11.3
cam.clip_start, cam.clip_end = 0.1, 60
co = bpy.data.objects.new("cam", cam)
sc.collection.objects.link(co)
sc.camera = co
co.location = (0.0, -12.0, -0.45 + 12.0 * math.tan(math.radians(9)))
co.rotation_euler = (math.radians(90 - 9), 0, 0)
os.makedirs(os.path.dirname(SORTIE), exist_ok=True)
sc.render.filepath = SORTIE
bpy.ops.render.render(write_still=True)
print("RENDU", SORTIE, os.path.getsize(SORTIE) // 1024, "Ko")

