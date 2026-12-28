"""Le hangar du club : charpente, bardage, sol en béton marqué, portes coulissantes ouvertes, mobilier d'atelier.

Usage : blender -b --python-exit-code 1 --python construire.py [-- sortie.glb]
Écrit `assets/models/hangar/hangar.glb`. Repère Blender : z vers le haut, les portes au fond (+y), le planeur à l'origine.
Les faces n'ont qu'un côté, tourné vers l'intérieur : vu de dehors ou d'en haut, le bâtiment s'efface.
"""

import math
import random
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector

RACINE = Path(__file__).resolve().parents[3]
DEMI_LARGEUR = 22.0
FOND, ENTREE = 17.0, -28.0  # y des portes et du mur arrière
EGOUT, FAITE = 7.4, 10.6
PORTE_DEMI, PORTE_HAUT = 18.0, 6.4

MATIERES = {}


def matiere(nom, couleur, rugosite=0.6, metal=0.0, emission=0.0, texture=None):
    if nom in MATIERES:
        return MATIERES[nom]
    m = bpy.data.materials.new(nom)
    m.use_nodes = True
    m.use_backface_culling = True
    p = m.node_tree.nodes["Principled BSDF"]
    p.inputs["Base Color"].default_value = (*couleur, 1.0)
    p.inputs["Roughness"].default_value = rugosite
    p.inputs["Metallic"].default_value = metal
    if emission:
        p.inputs["Emission Color"].default_value = (*couleur, 1.0)
        p.inputs["Emission Strength"].default_value = emission
    if texture is not None:
        t = m.node_tree.nodes.new("ShaderNodeTexImage")
        t.image = texture
        m.node_tree.links.new(t.outputs["Color"], p.inputs["Base Color"])
    MATIERES[nom] = m
    return m


def objet(nom, verts, faces, mat, uvs=None, lisse=False):
    m = bpy.data.meshes.new(nom)
    m.from_pydata(verts, [], faces)
    m.materials.append(mat)
    if uvs is not None:
        couche = m.uv_layers.new(name="UVMap")
        k = 0
        for p in m.polygons:
            for i in p.vertices:
                couche.data[k].uv = uvs[i]
                k += 1
    for p in m.polygons:
        p.use_smooth = lisse
    o = bpy.data.objects.new(nom, m)
    bpy.context.scene.collection.objects.link(o)
    return o


def quad(nom, a, b, c, d, mat, uvs=None):
    """Quadrilatère a→b→c→d : la face visible est celle d'où ils tournent dans le sens direct."""
    return objet(nom, [a, b, c, d], [(0, 1, 2, 3)], mat, uvs)


def boite(nom, centre, taille, mat, angle=0.0):
    x, y, z = (t / 2 for t in taille)
    v = [(-x, -y, -z), (x, -y, -z), (x, y, -z), (-x, y, -z), (-x, -y, z), (x, -y, z), (x, y, z), (-x, y, z)]
    f = [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
    o = objet(nom, v, f, mat)
    o.location, o.rotation_euler.z = centre, angle
    return o


def poutre(a, b, section, mat):
    a, b = Vector(a), Vector(b)
    o = boite("poutre", (a + b) / 2, (section, section, (b - a).length), mat)
    o.rotation_euler = (b - a).to_track_quat("Z", "Y").to_euler()
    return o


def cylindre(nom, a, b, rayon, mat, cotes=14):
    a, b = Vector(a), Vector(b)
    n = b - a
    q = n.to_track_quat("Z", "Y")
    verts = []
    for h in (0.0, n.length):
        for i in range(cotes):
            t = 2 * math.pi * i / cotes
            verts.append(a + q @ Vector((rayon * math.cos(t), rayon * math.sin(t), h)))
    faces = [(i, (i + 1) % cotes, (i + 1) % cotes + cotes, i + cotes) for i in range(cotes)]
    faces += [tuple(reversed(range(cotes))), tuple(range(cotes, 2 * cotes))]
    return objet(nom, verts, faces, mat)


def bardage(nom, depart, arrivee, z0, z1, mat, pas=0.62, creux=0.07):
    """Tôle nervurée verticale entre deux points au sol ; visible à droite du sens départ → arrivée."""
    a, b = Vector((*depart, 0.0)), Vector((*arrivee, 0.0))
    u = b - a
    longueur = u.length
    u.normalize()
    dehors = Vector((-u.y, u.x, 0.0))
    profil = [(0.0, 0.0), (0.55, 0.0), (0.66, 1.0), (0.89, 1.0), (1.0, 0.0)]
    points, s = [], 0.0
    while s < longueur - 1e-6:
        for f, c in profil[:-1]:
            if s + f * pas <= longueur:
                points.append((s + f * pas, c))
        s += pas
    points.append((longueur, 0.0))
    verts = []
    for s, c in points:
        p = a + u * s + dehors * (c * creux)
        verts.append((p.x, p.y, z0))
        verts.append((p.x, p.y, z1))
    faces = [(2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1) for i in range(len(points) - 1)]
    return objet(nom, verts, faces, mat)


# --- Sol -----------------------------------------------------------------------------------------------------------------

def beton(largeur=2048, hauteur=2048):
    """Béton poncé : marbrures, joints de dilatation, taches, lignes jaunes de rangement."""
    alea = np.random.default_rng(5)
    img = np.full((hauteur, largeur), 0.0, np.float32)
    for n, poids in [(6, 0.45), (24, 0.3), (96, 0.16), (384, 0.09)]:
        g = alea.random((n + 2, n + 2)).astype(np.float32)
        x = np.linspace(0, n, largeur)
        i, f = x.astype(int), (x % 1.0).astype(np.float32)
        f = f * f * (3 - 2 * f)
        lignes = g[:, i] * (1 - f) + g[:, i + 1] * f
        img += poids * (lignes[i] * (1 - f[:, None]) + lignes[i + 1] * f[:, None])
    teinte = 0.215 + 0.20 * (img - 0.5) + (alea.random((hauteur, largeur)) - 0.5) * 0.035
    rgb = np.dstack([teinte * 1.0, teinte * 0.99, teinte * 0.96])
    # Le carré couvre 44 × 45 m : un joint tous les 5,5 m.
    px = largeur / (2 * DEMI_LARGEUR)
    py = hauteur / (FOND - ENTREE)
    for k in range(1, 8):
        c = int(k * 5.5 * px)
        rgb[:, c - 1:c + 2] *= 0.55
        c = int(k * 5.6 * py)
        rgb[c - 1:c + 2, :] *= 0.55
    yy, xx = np.mgrid[0:hauteur, 0:largeur]
    for _ in range(90):
        cx, cy = alea.integers(0, largeur), alea.integers(0, hauteur)
        r = float(alea.uniform(6, 34))
        d = np.hypot(xx[max(0, cy - 40):cy + 40, max(0, cx - 40):cx + 40] - cx,
                     yy[max(0, cy - 40):cy + 40, max(0, cx - 40):cx + 40] - cy)
        rgb[max(0, cy - 40):cy + 40, max(0, cx - 40):cx + 40] *= (1.0 - 0.22 * np.clip(1 - d / r, 0, 1))[:, :, None]
    jaune = np.array([0.82, 0.62, 0.06])

    def ligne(x0, y0, x1, y1, e=0.12):
        i0, i1 = sorted((int((x0 + DEMI_LARGEUR) * px), int((x1 + DEMI_LARGEUR) * px)))
        j0, j1 = sorted((int((y0 - ENTREE) * py), int((y1 - ENTREE) * py)))
        w = max(2, int(e * px))
        zone = rgb[j0:j1 + w, i0:i1 + w]
        usure = alea.uniform(0.62, 1.0, zone.shape[:2])[:, :, None]
        zone += (jaune - zone) * usure * 0.85

    for x in (-17.5, 17.5):
        ligne(x, -20.0, x, 16.0)
    ligne(-17.5, -20.0, 17.5, -20.0)
    ligne(0.0, 9.0, 0.0, 17.0)
    img = bpy.data.images.new("beton", largeur, hauteur, alpha=True)
    rgba = np.dstack([np.clip(rgb, 0, 1), np.ones((hauteur, largeur))]).astype(np.float32)
    img.pixels.foreach_set(rgba.ravel())
    img.pack()
    return img


def sol():
    w, a, b = DEMI_LARGEUR, ENTREE, FOND
    quad("sol", (-w, a, 0), (w, a, 0), (w, b, 0), (-w, b, 0),
         matiere("Beton", (1, 1, 1), 0.78, texture=beton()), uvs=[(0, 0), (1, 0), (1, 1), (0, 1)])
    # Dehors : la dalle devant les portes, puis l'herbe.
    quad("parvis", (-32, b, -0.01), (32, b, -0.01), (32, b + 9, -0.01), (-32, b + 9, -0.01),
         matiere("Parvis", (0.13, 0.125, 0.115), 0.9))
    quad("herbe", (-70, b + 9, -0.02), (70, b + 9, -0.02), (70, b + 34, -0.02), (-70, b + 34, -0.02),
         matiere("Herbe", (0.045, 0.095, 0.018), 0.95))


# --- Bâtiment -------------------------------------------------------------------------------------------------------------

def batiment():
    w, a, b = DEMI_LARGEUR, ENTREE, FOND
    tole = matiere("Tole", (0.42, 0.45, 0.47), 0.45, 0.55)
    soubassement = matiere("Soubassement", (0.20, 0.21, 0.22), 0.85)
    acier = matiere("Acier", (0.085, 0.11, 0.15), 0.45, 0.6)
    toit = matiere("Toit", (0.30, 0.32, 0.34), 0.55, 0.45)
    jour = matiere("Jour", (0.80, 0.88, 1.0), 0.9, emission=0.16)

    # Murs latéraux et arrière.
    bardage("mur_gauche", (-w, a), (-w, b), 1.1, EGOUT, tole)
    bardage("mur_droit", (w, b), (w, a), 1.1, EGOUT, tole)
    bardage("mur_arriere", (w, a), (-w, a), 1.1, EGOUT, tole)
    for p, q in [((-w, a), (-w, b)), ((w, b), (w, a)), ((w, a), (-w, a))]:
        quad("soubassement", (*p, 0), (*q, 0), (*q, 1.1), (*p, 1.1), soubassement)
    # Pignons.
    objet("pignon_arriere", [(w, a, EGOUT), (-w, a, EGOUT), (0, a, FAITE)], [(0, 1, 2)], tole)
    objet("pignon_portes", [(-w, b, EGOUT), (w, b, EGOUT), (0, b, FAITE)], [(0, 1, 2)], tole)
    quad("linteau", (-w, b, PORTE_HAUT), (w, b, PORTE_HAUT), (w, b, EGOUT), (-w, b, EGOUT), tole)
    for s in (-1, 1):
        x0, x1 = sorted((s * PORTE_DEMI, s * w))
        quad("jambage", (x0, b, 0), (x1, b, 0), (x1, b, PORTE_HAUT), (x0, b, PORTE_HAUT), tole)
        # Vantaux repoussés, l'un derrière l'autre.
        for k in range(2):
            x = s * (PORTE_DEMI + 0.4 - k * 1.3)
            y = b - 0.25 - k * 0.22
            x0, x1 = sorted((x, x + s * 3.6))
            boite("vantail", ((x0 + x1) / 2, y, PORTE_HAUT / 2), (x1 - x0, 0.12, PORTE_HAUT - 0.05),
                  matiere("Vantail", (0.13, 0.22, 0.34), 0.5, 0.35))
            for i in range(1, 6):
                boite("nervure", (x0 + i * (x1 - x0) / 6, y - 0.08, PORTE_HAUT / 2), (0.07, 0.05, PORTE_HAUT - 0.2),
                      acier)
    boite("rail", (0, b - 0.3, PORTE_HAUT + 0.12), (2 * w, 0.22, 0.22), acier)

    # Toit : deux pans, avec des bandes translucides.
    travee = (b - a) / 9
    for i in range(9):
        y0, y1 = a + i * travee, a + (i + 1) * travee
        for s in (-1, 1):
            bas, haut = (s * w, EGOUT), (0.0, FAITE)
            decoupes = [(0.0, 0.42, toit), (0.42, 0.56, jour if i % 2 == 1 else toit), (0.56, 1.0, toit)]
            for f0, f1, mat in decoupes:
                p0 = (bas[0] + (haut[0] - bas[0]) * f0, bas[1] + (haut[1] - bas[1]) * f0)
                p1 = (bas[0] + (haut[0] - bas[0]) * f1, bas[1] + (haut[1] - bas[1]) * f1)
                coins = [(p0[0], y0, p0[1]), (p0[0], y1, p0[1]), (p1[0], y1, p1[1]), (p1[0], y0, p1[1])]
                if s > 0:
                    coins.reverse()
                quad("toit", *coins, mat)

    # Portiques : poteaux, arbalétriers et treillis.
    for i in range(10):
        y = min(b - 0.3, max(a + 0.3, a + i * travee))
        for s in (-1, 1):
            boite("poteau", (s * (w - 0.18), y, EGOUT / 2), (0.3, 0.2, EGOUT), acier)
            poutre((s * w, y, EGOUT - 0.1), (0, y, FAITE - 0.1), 0.2, acier)
        poutre((-w, y, EGOUT - 0.75), (w, y, EGOUT - 0.75), 0.13, acier)
        for k in range(-7, 8):
            x = k * w / 8
            z_haut = FAITE - 0.1 - abs(x) / w * (FAITE - EGOUT)
            poutre((x, y, EGOUT - 0.75), (x, y, z_haut), 0.07, acier)
            if k < 7:
                x2 = (k + 1) * w / 8
                z2 = FAITE - 0.1 - abs(x2) / w * (FAITE - EGOUT)
                poutre((x, y, EGOUT - 0.75), (x2, y, z2), 0.06, acier)
        # Suspensions allumées.
        if i % 2 == 0 and 0 < i < 9:
            for x in (-11.0, 0.0, 11.0):
                cylindre("cable", (x, y, EGOUT - 0.75), (x, y, EGOUT - 1.25), 0.012, acier, 6)
                cylindre("cloche", (x, y, EGOUT - 1.55), (x, y, EGOUT - 1.25), 0.26, acier)
                cylindre("ampoule", (x, y, EGOUT - 1.57), (x, y, EGOUT - 1.55), 0.2,
                         matiere("Lampe", (1.0, 0.92, 0.75), 0.9, emission=0.2))
    for x in (-w * 0.66, -w * 0.33, 0.0, w * 0.33, w * 0.66):
        z = FAITE - 0.25 - abs(x) / w * (FAITE - EGOUT)
        poutre((x, a, z), (x, b, z), 0.1, acier)

    # Marquage du terrain sur les murs.
    blanc = matiere("Lettres", (0.75, 0.76, 0.78), 0.6)
    for s in (-1, 1):
        texte("LFAS", (s * (w - 0.16), -2.0, 4.3), 2.4, blanc, (math.pi / 2, 0, -s * math.pi / 2))
        texte("FALAISE · MONTS D'ERAINES", (s * (w - 0.16), -2.0, 2.6), 0.62, blanc, (math.pi / 2, 0, -s * math.pi / 2))


def texte(chaine, position, taille, mat, rotation):
    c = bpy.data.curves.new("t", "FONT")
    police = RACINE / "assets/fonts/BarlowCondensed-SemiBold.ttf"
    c.font = bpy.data.fonts.load(str(police))
    c.body, c.size = chaine, taille
    c.align_x, c.align_y = "CENTER", "CENTER"
    c.resolution_u = 3
    o = bpy.data.objects.new("texte", c)
    bpy.context.scene.collection.objects.link(o)
    o.location, o.rotation_euler = position, rotation
    bpy.context.view_layer.update()
    m = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    m.materials.clear()
    m.materials.append(mat)
    plein = bpy.data.objects.new("lettres", m)
    plein.matrix_world = o.matrix_world.copy()
    bpy.context.scene.collection.objects.link(plein)
    bpy.data.objects.remove(o)


# --- Mobilier --------------------------------------------------------------------------------------------------------------

def remorque(x, y):
    """Remorque fermée de planeur : long coffre blanc à dos rond, sur un essieu."""
    blanc = matiere("Coque", (0.72, 0.74, 0.76), 0.3)
    noir = matiere("Caoutchouc", (0.02, 0.02, 0.022), 0.8)
    n, longueur = 12, 9.6
    section = [(-0.75, 0.55)] + [(-0.75 * math.cos(math.pi * i / n), 1.35 + 0.55 * math.sin(math.pi * i / n))
                                 for i in range(n + 1)] + [(0.75, 0.55)]
    verts = [(x + sx, y - longueur / 2, sz) for sx, sz in section] + [(x + sx, y + longueur / 2, sz) for sx, sz in section]
    k = len(section)
    faces = [(i, i + k, (i + 1) % k + k, (i + 1) % k) for i in range(k)]
    faces += [tuple(range(k)), tuple(reversed(range(k, 2 * k)))]
    objet("remorque", verts, faces, blanc)
    for s in (-1, 1):
        cylindre("roue", (x + s * 0.78, y - 0.6, 0.34), (x + s * 0.98, y - 0.6, 0.34), 0.34, noir, 20)
    poutre((x, y + longueur / 2, 0.55), (x, y + longueur / 2 + 1.3, 0.45), 0.1, matiere("Acier", (0, 0, 0)))


def servante(x, y, angle):
    rouge = matiere("Rouge", (0.55, 0.03, 0.02), 0.35, 0.3)
    metal = matiere("Alu", (0.62, 0.64, 0.66), 0.35, 0.8)
    boite("servante", (x, y, 0.58), (1.1, 0.55, 0.9), rouge, angle)
    dx, dy = math.sin(angle), -math.cos(angle)
    for i in range(5):
        boite("tiroir", (x + dx * 0.285, y + dy * 0.285, 0.28 + i * 0.16), (0.9, 0.02, 0.025), metal, angle)


def etabli(x, y, angle):
    bois = matiere("Bois", (0.30, 0.17, 0.06), 0.55)
    acier = matiere("Acier", (0, 0, 0))
    boite("plateau", (x, y, 0.9), (2.4, 0.8, 0.07), bois, angle)
    c, s = math.cos(angle), math.sin(angle)
    for dx in (-1.1, 1.1):
        for dy in (-0.33, 0.33):
            boite("pied", (x + c * dx - s * dy, y + s * dx + c * dy, 0.43), (0.07, 0.07, 0.86), acier)
    alea = random.Random(int(x * 10 + y))
    for i in range(6):
        dx, dy = alea.uniform(-1.0, 1.0), alea.uniform(-0.25, 0.25)
        boite("outil", (x + c * dx - s * dy, y + s * dx + c * dy, 0.98), (0.22, 0.12, alea.uniform(0.05, 0.22)),
              [matiere("Rouge", (0, 0, 0)), matiere("Alu", (0, 0, 0)), matiere("Bleu", (0.02, 0.09, 0.32), 0.4)][i % 3],
              angle + alea.uniform(-0.5, 0.5))


def treteau(x, y):
    """Tréteau d'aile à berceau garni."""
    acier = matiere("Jaune", (0.75, 0.48, 0.01), 0.45, 0.2)
    for s in (-1, 1):
        poutre((x - 0.35, y + s * 0.28, 0), (x, y + s * 0.28, 0.85), 0.05, acier)
        poutre((x + 0.35, y + s * 0.28, 0), (x, y + s * 0.28, 0.85), 0.05, acier)
    boite("berceau", (x, y, 0.9), (0.24, 0.75, 0.1), matiere("Caoutchouc", (0, 0, 0)))


def extincteur(x, y):
    cylindre("extincteur", (x, y, 0.55), (x, y, 1.15), 0.13, matiere("Rouge", (0, 0, 0)))
    cylindre("tete", (x, y, 1.15), (x, y, 1.27), 0.045, matiere("Caoutchouc", (0, 0, 0)))


def mobilier():
    w = DEMI_LARGEUR
    remorque(-w + 1.6, 6.0)
    remorque(-w + 3.7, 5.0)
    etabli(w - 0.7, 7.0, math.pi / 2)
    etabli(w - 0.7, 1.0, math.pi / 2)
    servante(w - 0.9, 10.2, -math.pi / 2)
    servante(w - 0.9, 4.0, -math.pi / 2)
    for y in (-9.0, -10.6, -12.2):
        treteau(w - 1.5, y)
    for y in (9.5, -8.0):
        extincteur(-w + 0.35, y)
    extincteur(w - 0.35, 13.5)
    for i, y in enumerate((-6.0, -4.9, -3.8)):
        boite("armoire", (-w + 0.4, y, 1.0), (0.6, 1.0, 2.0), matiere("Armoire", (0.10, 0.16, 0.22), 0.5, 0.4))
        boite("poignee", (-w + 0.72, y + 0.3, 1.05), (0.03, 0.04, 0.25), matiere("Alu", (0, 0, 0)))


def main():
    reste = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    sortie = Path(reste[0]) if reste else RACINE / "assets/models/hangar/hangar.glb"
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sol()
    batiment()
    mobilier()
    # Une pièce par matière : peu d'appels de dessin.
    for mat in list(bpy.data.materials):
        groupe = [o for o in bpy.context.scene.collection.objects if o.type == "MESH" and o.data.materials[0] == mat]
        if len(groupe) > 1:
            bpy.ops.object.select_all(action="DESELECT")
            for o in groupe:
                o.select_set(True)
            bpy.context.view_layer.objects.active = groupe[0]
            bpy.ops.object.join()
        if groupe:
            groupe[0].name = mat.name.lower()
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    sortie.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(sortie.resolve()), export_format="GLB", export_yup=True,
                              export_image_format="JPEG", export_jpeg_quality=88)
    tris = sum(len(p.vertices) - 2 for o in bpy.context.scene.collection.objects if o.type == "MESH" for p in o.data.polygons)
    print("triangles:", tris, "octets:", sortie.stat().st_size)


main()
