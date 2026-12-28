"""Atelier : rangement des îlots dans l'atlas, tramage, cuisson de l'occlusion (Cycles), écriture du GLB."""

from __future__ import annotations

import io
import json
import struct
import time

import numpy as np
from PIL import Image

CELLULE = 4  # px de l'atlas par case de rangement


def _cases(uv, T, ech):
    """Masque des cases couvertes par un îlot à l'échelle ech (px/m), marge d'une case comprise."""
    p = uv * ech / CELLULE + 1.0
    w, h = np.ceil(p.max(0)).astype(int) + 2
    m = np.zeros((h, w), bool)
    a, b, c = p[T[:, 0]], p[T[:, 1]], p[T[:, 2]]
    l = np.maximum(np.maximum(np.linalg.norm(b - a, axis=1), np.linalg.norm(c - b, axis=1)),
                   np.linalg.norm(a - c, axis=1))
    k = np.clip(np.ceil(l * 2.2).astype(int), 1, 400)
    for n in np.unique(k):
        q = k == n
        i, j = np.meshgrid(np.arange(n + 1), np.arange(n + 1), indexing="ij")
        g = i + j <= n
        u, v = (i[g] / n)[None, :, None], (j[g] / n)[None, :, None]
        x = a[q][:, None] * (1 - u - v) + b[q][:, None] * u + c[q][:, None] * v
        x = x.reshape(-1, 2).astype(int)
        m[x[:, 1], x[:, 0]] = True
    d = m.copy()
    d[1:] |= m[:-1]
    d[:-1] |= m[1:]
    m = d.copy()
    d[:, 1:] |= m[:, :-1]
    d[:, :-1] |= m[:, 1:]
    return d


def ranger(pieces, taille):
    """Trouve la plus grande échelle qui loge tous les îlots ; renvoie px/m et (UV en px) par pièce."""
    N = taille // CELLULE
    uvs = []
    for p in pieces:
        u = (p.UV - p.UV.min(0)) * p.densite
        uvs.append(u)
    aire = sum(0.5 * np.abs(np.cross(u[p.T[:, 1]] - u[p.T[:, 0]], u[p.T[:, 2]] - u[p.T[:, 0]])).sum()
               for u, p in zip(uvs, pieces))

    def essai(ech):
        cas = [_cases(u, p.T, ech) for u, p in zip(uvs, pieces)]
        ordre = sorted(range(len(cas)), key=lambda i: -(max(cas[i].shape) * 1.0 + 0.002 * cas[i].sum()))
        occ = np.zeros((N, N), np.float32)
        F = None
        res = [None] * len(cas)
        for i in ordre:
            best = None
            if F is None:
                F = np.fft.rfft2(occ)
            for rot in (0, 1):
                m = cas[i].T if rot else cas[i]
                h, w = m.shape
                if h > N or w > N:
                    continue
                c = np.fft.irfft2(F * np.conj(np.fft.rfft2(m, (N, N))), (N, N))[:N - h + 1, :N - w + 1]
                libre = c < 0.5
                if not libre.any():
                    continue
                y, x = np.nonzero(libre)
                cout = np.maximum(y + h, x + w) * 4.0 + (y + x) * 0.5
                k = int(np.argmin(cout))
                if best is None or cout[k] < best[0]:
                    best = (cout[k], rot, x[k], y[k], m)
            if best is None:
                return None
            _, rot, x, y, m = best
            occ[y:y + m.shape[0], x:x + m.shape[1]] += m
            F = None
            res[i] = (rot, x, y)
        return res

    haut = taille / aire ** 0.5
    ech, bon = haut * 0.86, None
    pasr = 0.95
    while bon is None:
        bon = essai(ech)
        if bon is None:
            ech *= pasr
    out = []
    for (rot, x, y), u in zip(bon, uvs):
        q = u * ech + CELLULE
        if rot:
            q = q[:, ::-1]
        out.append(q + np.array([x, y]) * CELLULE)
    return ech, out


class Trame:
    """Texels de l'atlas : pièce, position, normale, canaux de peinture."""

    def __init__(self, pieces, px, taille, ech):
        self.taille = taille
        self.pieces = pieces
        self.id = np.full((taille, taille), -1, np.int32)
        self.tri = np.full((taille, taille), -1, np.int32)
        dat = np.zeros((taille, taille, 10), np.float32)
        for ip, (p, q) in enumerate(zip(pieces, px)):
            A = np.hstack([p.P, p.N, p.aux[:, :4]])
            X = q - 0.5
            for it, (a, b, c) in enumerate(p.T):
                xa, xb, xc = X[a], X[b], X[c]
                x0, y0 = np.floor(np.minimum(np.minimum(xa, xb), xc)).astype(int)
                x1, y1 = np.ceil(np.maximum(np.maximum(xa, xb), xc)).astype(int)
                det = (xb[0] - xa[0]) * (xc[1] - xa[1]) - (xc[0] - xa[0]) * (xb[1] - xa[1])
                if abs(det) < 1e-9:
                    continue
                gx, gy = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1))
                u = ((gx - xa[0]) * (xc[1] - xa[1]) - (xc[0] - xa[0]) * (gy - xa[1])) / det
                v = ((xb[0] - xa[0]) * (gy - xa[1]) - (gx - xa[0]) * (xb[1] - xa[1])) / det
                e = 0.02
                m = (u >= -e) & (v >= -e) & (u + v <= 1 + e)
                if not m.any():
                    continue
                yy, xx, u, v = gy[m], gx[m], u[m][:, None], v[m][:, None]
                g = (yy >= 0) & (yy < taille) & (xx >= 0) & (xx < taille)
                yy, xx, u, v = yy[g], xx[g], u[g], v[g]
                self.id[yy, xx] = ip
                dat[yy, xx] = A[a] * (1 - u - v) + A[b] * u + A[c] * v
        self.P, self.N, self.A = dat[..., :3], dat[..., 3:6], dat[..., 6:]
        self.ppm = np.zeros(len(pieces) + 1, np.float32)
        self.ppm[:-1] = [ech * p.densite for p in pieces]
        self.px = 1.0 / np.maximum(self.ppm[self.id], 1e-3)  # taille d'un texel (m)


OUVERT = dict(verriere=1, verriere_arriere=1, sortie_moteur=1, aerofreins=1, volets=1)


def poser_pieces(mod, commandes):
    """Points de chaque pièce avec les commandes données : [(R, t)] par pièce, x' = R x + t (repère de travail)."""
    from mecanique import tourner

    fait = {}

    def etat(n):
        if n not in fait:
            d = mod.noeuds.get(n)
            if d is None:
                fait[n] = (np.eye(3), np.zeros(3))
            else:
                e, (R0, t0) = d.get("extras", {}), etat(d["parent"]) if d.get("parent") else (np.eye(3), np.zeros(3))
                if "commande" not in e:
                    fait[n] = (R0, t0)
                    return fait[n]
                v = commandes.get(e["commande"], 0)
                f = np.interp(v, *np.array(e["courbe"]).T) if "courbe" in e else v
                a, p = np.array([e["axe"][0], -e["axe"][2], e["axe"][1]]), d["pivot"]
                if e["mouvement"] == "rotation":
                    R = tourner(a, np.radians(f * e["course"]))
                    t = p - R @ p
                else:
                    R, t = np.eye(3), a * f * e["course"]
                fait[n] = (R0 @ R, R0 @ t + t0)
        return fait[n]

    return [etat(p.noeud) for p in mod.pieces]


def faces_vues(mod, tri_total=None, n=128, seuil=3, tags_caches=("poste", "pilote")):
    """Lancer de rayons (verrière transparente) : retire du poste ce que rien ne montre du dehors, et marque les dos visibles."""
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree

    d = np.cumsum([0] + [len(p.P) for p in mod.pieces])
    tri = np.concatenate([p.T + k for p, k in zip(mod.pieces, d)]).tolist()
    ouvert = poser_pieces(mod, OUVERT)
    arbres = [BVHTree.FromPolygons(np.concatenate([p.P for p in mod.pieces]).tolist(), tri),  # au repos, puis tout ouvert
              BVHTree.FromPolygons(np.concatenate([p.P @ R.T + t for p, (R, t) in zip(mod.pieces, ouvert)]).tolist(), tri)]
    k = np.arange(n) + 0.5
    r, ph = np.sqrt(k / n), k * 2.399963
    H = np.stack([r * np.cos(ph), r * np.sin(ph), np.sqrt(1 - k / n)], -1)
    ote = dos = 0
    for p, pose in zip(mod.pieces, ouvert):
        A, B, C = (p.P[p.T[:, i]] for i in range(3))
        f = np.cross(B - A, C - A)
        f /= np.linalg.norm(f, axis=1, keepdims=True) + 1e-15
        c = (A + B + C) / 3
        t = np.cross(f, np.where(np.abs(f[:, :1]) < .8, [[1.0, 0, 0]], [[0, 1.0, 0]]))
        t /= np.linalg.norm(t, axis=1, keepdims=True) + 1e-15
        b = np.cross(f, t)

        def libres(i, sg, s):
            D = H[:, :1] * t[i] + H[:, 1:2] * b[i] + H[:, 2:] * f[i] * sg
            o, m = c[i] + f[i] * sg * 3e-4, 0
            for k, arbre in enumerate(arbres):
                if k:
                    o, D, m = pose[0] @ o + pose[1], D @ pose[0].T, 0
                v = Vector(o)
                for q in D.tolist():
                    if arbre.ray_cast(v, Vector(q), 40.0)[0] is None:
                        m += 1
                        if m >= s:
                            return m
            return m

        aire = 0.5 * np.linalg.norm(np.cross(B - A, C - A), axis=1)
        p.envers = np.array([libres(i, -1, seuil) >= seuil for i in range(len(p.T))], bool)
        if p.tag in tags_caches:
            g = np.array([p.envers[i] or aire[i] > 4e-4 or libres(i, 1, 1) > 0 for i in range(len(p.T))], bool)
            ote += int((~g).sum())
            p.T, p.mat, p.envers = p.T[g], p.mat[g], p.envers[g]
        if p.tag == "fuselage" and getattr(mod, "habitacle", None):  # dedans de la coque, vu par les jours du poste
            y0, y1 = mod.habitacle
            y = c[:, 1]
            p.envers |= (y > y0) & (y < y1)
        dos += int(p.envers.sum())
    mod.pieces = [p for p in mod.pieces if len(p.T)]
    print(f"  faces cachees retirees {ote}, dos visibles ajoutes {dos}", flush=True)


def etaler(img, plein, tours=8):
    """Déborde les îlots dans la marge pour éviter les liserés au filtrage."""
    img, plein = img.copy(), plein.copy()
    for _ in range(tours):
        s = np.zeros_like(img, np.float32)
        n = np.zeros(plein.shape, np.float32)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
            r = np.roll(plein, (dy, dx), (0, 1))
            s += np.roll(img, (dy, dx), (0, 1)) * r[..., None]
            n += r
        m = ~plein & (n > 0)
        img[m] = s[m] / n[m][:, None]
        plein |= m
    return img


def flou_par_ilot(v, ids, r):
    """Flou gaussien séparable qui ne traverse pas les bords d'îlot (bruit de la cuisson)."""
    k = np.exp(-0.5 * (np.arange(-r, r + 1) / (0.5 * r)) ** 2)
    for ax in (0, 1):
        s, n = np.zeros_like(v), np.zeros_like(v)
        for i, w in zip(range(-r, r + 1), k):
            m = np.roll(ids, i, ax) == ids
            s += w * np.roll(v, i, ax) * m
            n += w * m
        v = s / np.maximum(n, 1e-6)
    return v


def normales_depuis_hauteur(tr: Trame, h):
    def der(ax):
        a, b = np.roll(h, -1, ax), np.roll(h, 1, ax)
        ma, mb = np.roll(tr.id, -1, ax) == tr.id, np.roll(tr.id, 1, ax) == tr.id
        a, b = np.where(ma, a, h), np.where(mb, b, h)
        return (a - b) / np.maximum(ma.astype(np.float32) + mb, 1) / tr.px

    gc, gr = der(1), der(0)
    n = np.stack([-gc, gr, np.ones_like(gc)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    n[tr.id < 0] = (0, 0, 1)
    return n


def cuire_occlusion(pieces, px, taille, echantillons=64, distance=1.2):
    """Occlusion ambiante de l'appareil (sans la verrière) cuite par Cycles dans l'atlas."""
    import bpy

    bpy.ops.wm.read_factory_settings(use_empty=True)
    P = np.concatenate([p.P for p in pieces])
    dec = np.cumsum([0] + [len(p.P) for p in pieces])
    T = np.concatenate([p.T + d for p, d in zip(pieces, dec)])
    U = np.concatenate(px) / taille
    U[:, 1] = 1 - U[:, 1]
    me = bpy.data.meshes.new("cuisson")
    me.from_pydata(P.tolist(), [], T.tolist())
    uv = me.uv_layers.new(name="UV")
    uv.data.foreach_set("uv", U[T.ravel()].astype(np.float32).ravel())
    N = np.concatenate([p.N for p in pieces])
    me.polygons.foreach_set("use_smooth", np.ones(len(T), bool))
    me.normals_split_custom_set_from_vertices(N.tolist())
    me.use_auto_smooth = True if hasattr(me, "use_auto_smooth") else False
    ob = bpy.data.objects.new("cuisson", me)
    bpy.context.collection.objects.link(ob)
    img = bpy.data.images.new("ao", taille, taille, float_buffer=True)
    mat = bpy.data.materials.new("m")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    me.materials.append(mat)
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = echantillons
    sc.cycles.use_denoising = False
    sc.render.bake.margin = 0
    w = bpy.data.worlds.new("w")
    sc.world = w
    w.light_settings.distance = distance
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.bake(type="AO")
    a = np.empty(taille * taille * 4, np.float32)
    img.pixels.foreach_get(a)
    return a.reshape(taille, taille, 4)[::-1, :, 0].copy()


# ------------------------------------------------------------------------------------------------ GLB


def image_octets(a, fmt="JPEG", q=90, sous=0):
    b = io.BytesIO()
    im = Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8), "RGB")
    if fmt == "JPEG":
        im.save(b, "JPEG", quality=q, subsampling=sous, optimize=True)
    else:
        im.save(b, "PNG", optimize=True)
    return b.getvalue(), "image/jpeg" if fmt == "JPEG" else "image/png"


def ecrire_glb(chemin, pieces, px, taille, verres, textures, teintes, extras=None, infos=None):
    """pieces -> nœuds nommés ; un maillage par nœud, une primitive par matériau. Repère glTF : (x, z, -y)."""
    tampon, vues, acces = bytearray(), [], []

    def vue(octets, cible=None):
        while len(tampon) % 4:
            tampon.append(0)
        v = {"buffer": 0, "byteOffset": len(tampon), "byteLength": len(octets)}
        if cible:
            v["target"] = cible
        tampon.extend(octets)
        vues.append(v)
        return len(vues) - 1

    def attribut(a, typ, comp=5126, cible=34962, bornes=False):
        d = {"bufferView": vue(a.tobytes(), cible), "componentType": comp, "count": len(a), "type": typ}
        if bornes:
            d["min"], d["max"] = a.min(0).tolist(), a.max(0).tolist()
        acces.append(d)
        return len(acces) - 1

    noms = ["Mat_Body", "Mat_Trim", "Mat_Dark", "Mat_Canopy"]
    noeuds: dict[str, dict[str, list]] = {}
    for p, q in zip(pieces, px):
        for m in np.unique(p.mat.astype(str)):
            t = p.T[p.mat == m]
            u, inv = np.unique(t.ravel(), return_inverse=True)
            noeuds.setdefault(p.noeud, {}).setdefault(m, []).append(
                (p.P[u], p.N[u], q[u] / taille, inv.reshape(-1, 3)))
        e = getattr(p, "envers", None)
        if e is not None and e.any():  # dos visibles : mêmes texels, normales retournées
            for m in np.unique(p.mat[e].astype(str)):
                t = p.T[e & (p.mat == m)][:, [0, 2, 1]]
                u, inv = np.unique(t.ravel(), return_inverse=True)
                noeuds[p.noeud][m].append((p.P[u] - p.N[u] * 2e-4, -p.N[u], q[u] / taille, inv.reshape(-1, 3)))
    for noeud, P, N, T in verres:
        noeuds.setdefault(noeud, {}).setdefault("Mat_Canopy", []).append((P, N, P[:, :2] * 0.3, T))
    for n, inf in (infos or {}).items():  # nœuds sans maillage : utiles s'ils portent un enfant
        if n not in noeuds and any(v.get("parent") == n for v in infos.values()):
            noeuds[n] = {}
    maillages, nds, ntri, nsom = [], [], 0, 0
    rang = {n: i for i, n in enumerate(noeuds)}
    piv = lambda n: np.asarray((infos or {}).get(n, {}).get("pivot", (0, 0, 0)), float)
    for nom, prims in noeuds.items():
        lst = []
        inf = (infos or {}).get(nom, {})
        pivot = piv(nom)
        for m, blocs in prims.items():
            d = np.cumsum([0] + [len(b[0]) for b in blocs])
            conv = lambda a: np.stack([a[:, 0], a[:, 2], -a[:, 1]], -1).astype(np.float32)
            P = conv(np.concatenate([b[0] for b in blocs]) - pivot)
            N = conv(np.concatenate([b[1] for b in blocs]))
            N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-9)
            U = np.concatenate([b[2] for b in blocs]).astype(np.float32)
            I = np.concatenate([b[3] + k for b, k in zip(blocs, d)]).ravel()
            ntri += len(I) // 3
            nsom += len(P)
            court = len(P) < 65535
            lst.append({"attributes": {"POSITION": attribut(P, "VEC3", bornes=True), "NORMAL": attribut(N, "VEC3"),
                                       "TEXCOORD_0": attribut(U, "VEC2")},
                        "indices": attribut(I.astype(np.uint16 if court else np.uint32), "SCALAR",
                                            5123 if court else 5125, 34963),
                        "material": noms.index(m)})
        nd = {"name": nom}
        if lst:
            maillages.append({"name": nom, "primitives": lst})
            nd["mesh"] = len(maillages) - 1
        dep = pivot - (piv(inf["parent"]) if inf.get("parent") else 0)
        if np.abs(dep).max() > 0:
            nd["translation"] = [round(float(v), 6) + 0.0 for v in (dep[0], dep[2], -dep[1])]
        enfants = [i for n, i in rang.items() if (infos or {}).get(n, {}).get("parent") == nom]
        if enfants:
            nd["children"] = enfants
        if inf.get("extras"):
            nd["extras"] = inf["extras"]
        nds.append(nd)
    images = [{"name": n, "bufferView": vue(o), "mimeType": t} for n, (o, t) in textures.items()]
    mats = []
    for n in noms[:3]:
        mats.append({"name": n, "pbrMetallicRoughness": {
            "baseColorFactor": [*teintes[n], 1.0], "metallicFactor": 1.0, "roughnessFactor": 1.0,
            "baseColorTexture": {"index": 0}, "metallicRoughnessTexture": {"index": 1}},
            "occlusionTexture": {"index": 1}, "normalTexture": {"index": 2}})
    mats.append({"name": "Mat_Canopy", "alphaMode": "BLEND", "doubleSided": True, "pbrMetallicRoughness": {
        "baseColorFactor": [0.055, 0.10, 0.13, 0.24], "metallicFactor": 0.0, "roughnessFactor": 0.03}})
    while len(tampon) % 4:
        tampon.append(0)
    doc = {"asset": {"version": "2.0", "generator": "flight-glider tools/blender/aeronefs", **(extras or {})},
           "scene": 0, "scenes": [{"name": "Scene", "nodes": [i for n, i in rang.items() if not (infos or {}).get(n, {}).get("parent")]}], "nodes": nds,
           "meshes": maillages, "materials": mats,
           "textures": [{"source": i, "sampler": 0} for i in range(len(images))], "images": images,
           "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071}],
           "accessors": acces, "bufferViews": vues, "buffers": [{"byteLength": len(tampon)}]}
    j = json.dumps(doc, separators=(",", ":")).encode()
    j += b" " * (-len(j) % 4)
    chemin.parent.mkdir(parents=True, exist_ok=True)
    with open(chemin, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(j) + len(tampon)))
        f.write(struct.pack("<I4s", len(j), b"JSON") + j)
        f.write(struct.pack("<I4s", len(tampon), b"BIN\0") + tampon)
    return ntri, nsom


def fabriquer(mod, chemin, peindre, teintes, taille=2048, ao=64, extras=None, brouillon=False):
    """Chaîne complète : rangement, tramage, peinture, occlusion, GLB."""
    t0 = time.time()
    faces_vues(mod)
    pieces = mod.pieces
    ech, px = ranger(pieces, taille)
    print(f"  {len(pieces)} ilots, {ech:.0f} px/m, rangement {time.time() - t0:.0f} s", flush=True)
    tr = Trame(pieces, px, taille, ech)
    print(f"  tramage {time.time() - t0:.0f} s, atlas rempli a {(tr.id >= 0).mean() * 100:.0f} %", flush=True)
    base, rugo, metal, haut = peindre(tr)
    print(f"  peinture {time.time() - t0:.0f} s", flush=True)
    plein = tr.id >= 0
    if ao:
        occ = cuire_occlusion(pieces, px, taille, ao)
        occ[~plein] = 1.0
        occ = flou_par_ilot(occ, tr.id, 3)
        # Texels hors triangle au bord (non cuits) : repris des voisins.
        trou = plein & (occ < 1e-4)
        occ = etaler(occ[..., None], plein & ~trou, 3)[..., 0]
    else:
        occ = np.ones_like(rugo)
    print(f"  occlusion {time.time() - t0:.0f} s", flush=True)
    n = normales_depuis_hauteur(tr, haut)
    base = etaler(base, plein)
    orm = etaler(np.stack([occ, rugo, metal], -1), plein)
    nm = etaler(n * 0.5 + 0.5, plein)
    base[~etendu(plein)] = 0.85
    tex = {"base": image_octets(base, q=91), "orm": image_octets(orm, q=86), "normales": image_octets(nm, q=90)}
    ntri, nsom = ecrire_glb(chemin, pieces, px, taille, mod.verre, tex, teintes, extras, mod.noeuds)
    mo = chemin.stat().st_size / 1e6
    P = np.concatenate([p.P for p in pieces] + [v[1] for v in mod.verre])
    dim = P.max(0) - P.min(0)
    print(f"OK {mod.nom}: {ntri} triangles, {nsom} sommets, {mo:.2f} Mo, envergure {dim[0]:.3f}, longueur {dim[1]:.3f}, "
          f"hauteur {dim[2]:.3f}, textures {[len(v[0]) // 1000 for v in tex.values()]} ko, {time.time() - t0:.0f} s",
          flush=True)
    return dict(triangles=ntri, sommets=nsom, mo=mo, dim=dim.tolist(), px_m=ech)


def etendu(m, n=8):
    m = m.copy()
    for _ in range(n):
        m |= np.roll(m, 1, 0) | np.roll(m, -1, 0) | np.roll(m, 1, 1) | np.roll(m, -1, 1)
    return m
