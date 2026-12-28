"""Scène glTF à nœuds hiérarchiques : pivots, propriétés « axe / course / mouvement », matériaux PBR libres, occlusion par sommet."""

from __future__ import annotations

import json
import struct

import numpy as np


def vers_gltf(a):
    a = np.asarray(a, float)
    return np.stack([a[..., 0], a[..., 2], -a[..., 1]], -1)


class Scene:
    """Positions et pivots en repère de travail (+X droite, +Y avant, +Z haut), convertis à l'écriture."""

    def __init__(self, origine=(0, 0, 0)):
        self.o = np.asarray(origine, float)
        self.noeuds: dict[str, dict] = {}
        self.mats: dict[str, dict] = {}
        self.images: dict[str, tuple] = {}

    def image(self, nom, octets, mime):
        self.images[nom] = (octets, mime)

    def materiau(self, nom, couleur=(1, 1, 1), rugosite=0.6, metal=0.0, base=None, normale=None, orm=None, alpha=1.0,
                 force_n=1.0, emissif=None, emissif_tex=None, double=False):
        m = {"name": nom, "pbrMetallicRoughness": {"baseColorFactor": [*map(float, couleur), float(alpha)],
                                                   "metallicFactor": float(metal), "roughnessFactor": float(rugosite)}}
        p = m["pbrMetallicRoughness"]
        if base:
            p["baseColorTexture"] = base
        if orm:
            p["metallicRoughnessTexture"] = orm
        if normale:
            m["normalTexture"] = normale
        if alpha < 1:
            m["alphaMode"] = "BLEND"
        if emissif is not None:
            m["emissiveFactor"] = list(map(float, emissif))
        if emissif_tex:
            m["emissiveTexture"] = emissif_tex
        if double:
            m["doubleSided"] = True
        m["_fn"] = force_n
        self.mats[nom] = m

    def noeud(self, nom, pivot=None, parent=None, **extras):
        """Déclare un nœud ; pivot en coordonnées de la fiche (None : origine)."""
        n = self.noeuds.setdefault(nom, dict(pivot=None, parent=None, extras={}, prims={}))
        if pivot is not None:
            n["pivot"] = np.asarray(pivot, float)
        if parent:
            n["parent"] = parent
        for k, v in extras.items():
            if k == "axe":
                a = vers_gltf(np.asarray(v, float))
                v = [round(float(x), 6) + 0.0 for x in a / np.linalg.norm(a)]
            n["extras"][k] = v
        return nom

    def ajoute(self, nom, mat, P, N, U=None, T=None):
        n = self.noeuds.setdefault(nom, dict(pivot=None, parent=None, extras={}, prims={}))
        P = np.asarray(P, float).reshape(-1, 3)
        T = np.arange(len(P)).reshape(-1, 3) if T is None else np.asarray(T, int)
        U = np.zeros((len(P), 2)) if U is None else np.asarray(U, float).reshape(-1, 2)
        n["prims"].setdefault(mat, []).append([P, np.asarray(N, float).reshape(-1, 3), U, T, None])

    # -- occlusion ------------------------------------------------------------------------------------------------

    def occlusion(self, rayons=48, portee=1.6, sauf=(), plancher=0.30, gamma=0.75, dehors=None):
        from mathutils import Vector
        from mathutils.bvhtree import BVHTree

        S, F, d = [], [], 0
        for nom, n in self.noeuds.items():
            for m, l in n["prims"].items():
                if self.mats[m].get("alphaMode") or m in sauf:
                    continue
                for P, N, U, T, _ in l:
                    S.append(P)
                    F.append(T + d)
                    d += len(P)
        if dehors is not None:
            S.append(dehors[0])
            F.append(dehors[1] + d)
        S, F = np.concatenate(S), np.concatenate(F)
        arbre = BVHTree.FromPolygons(S.tolist(), F.tolist(), epsilon=0.0)
        k = np.arange(rayons) + 0.5
        r, ph = np.sqrt(k / rayons), k * 2.399963
        H = np.stack([r * np.cos(ph), r * np.sin(ph), np.sqrt(1 - k / rayons)], -1)
        for n in self.noeuds.values():
            for m, l in n["prims"].items():
                if self.mats[m].get("alphaMode"):
                    continue
                for b in l:
                    P, N = b[0], b[1]
                    cle = np.round(np.hstack([P * 2000, N * 20])).astype(int)
                    _, i0, inv = np.unique(cle, axis=0, return_index=True, return_inverse=True)
                    v = np.empty(len(i0))
                    for j, i in enumerate(i0):
                        nn = N[i]
                        t = np.cross(nn, (1.0, 0, 0) if abs(nn[0]) < 0.8 else (0, 1.0, 0))
                        t /= np.linalg.norm(t) + 1e-12
                        R = H @ np.stack([t, np.cross(nn, t), nn])
                        o = Vector(P[i] + nn * 0.0015)
                        s = 0.0
                        for q in R:
                            h = arbre.ray_cast(o, Vector(q), portee)
                            s += 1.0 if h[3] is None else (h[3] / portee) ** 0.6 * 0.75
                        v[j] = s / rayons
                    b[4] = plancher + (1 - plancher) * v[inv.reshape(-1)] ** gamma

    # -- écriture -------------------------------------------------------------------------------------------------

    def ecrire(self, chemin, extras=None):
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

        def att(a, typ, comp, cible=34962, bornes=False, norme=False):
            d = {"bufferView": vue(a.tobytes(), cible), "componentType": comp, "count": len(a), "type": typ}
            if bornes:
                d["min"], d["max"] = a.min(0).tolist(), a.max(0).tolist()
            if norme:
                d["normalized"] = True
            acces.append(d)
            return len(acces) - 1

        noms_img = list(self.images)
        utiles = [m for m in self.mats if any(m in n["prims"] for n in self.noeuds.values())]

        def tex(t, **k):
            nom, ech = t if isinstance(t, tuple) else (t, None)
            d = {"index": noms_img.index(nom), **k}
            return d

        mats = []
        for m in utiles:
            d = json.loads(json.dumps(self.mats[m]))
            fn = d.pop("_fn")
            p = d["pbrMetallicRoughness"]
            for bloc, c, ex in ((p, "baseColorTexture", {}), (p, "metallicRoughnessTexture", {}),
                                (d, "normalTexture", {"scale": fn}), (d, "emissiveTexture", {})):
                if c in bloc:
                    bloc[c] = tex(bloc[c], **ex)
            mats.append(d)
        nds, mail, ntri, nsom = [], [], 0, 0
        idx = {n: i for i, n in enumerate(self.noeuds)}
        piv = {n: (self.o if v["pivot"] is None else v["pivot"]) for n, v in self.noeuds.items()}
        for nom, n in self.noeuds.items():
            d = {"name": nom}
            t = piv[nom] - (piv[n["parent"]] if n["parent"] else self.o)
            if np.abs(t).max() > 1e-9:
                d["translation"] = [round(float(x), 6) for x in vers_gltf(t)]
            if n["extras"]:
                d["extras"] = n["extras"]
            enf = [idx[e] for e, v in self.noeuds.items() if v["parent"] == nom]
            if enf:
                d["children"] = enf
            prims = []
            for m, l in n["prims"].items():
                dec = np.cumsum([0] + [len(b[0]) for b in l])
                P, N, U = (np.concatenate([b[k] for b in l]) for k in (0, 1, 2))
                T = np.concatenate([b[3] + e for b, e in zip(l, dec)])
                C = None
                if l[0][4] is not None:
                    C = np.concatenate([b[4] for b in l])
                # Soudure des coins identiques.
                cle = [np.round(P * 1e5), np.round(N * 200), np.round(U * 8192)]
                if C is not None:
                    cle.append(np.round(C[:, None] * 255))
                _, i0, inv = np.unique(np.hstack(cle).astype(np.int64), axis=0, return_index=True, return_inverse=True)
                I = inv.reshape(-1)[T.reshape(-1)]
                P, N, U = P[i0], N[i0], U[i0]
                P = vers_gltf(P - piv[nom]).astype(np.float32)
                N = vers_gltf(N).astype(np.float32)
                N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-9)
                A = {"POSITION": att(P, "VEC3", 5126, bornes=True), "NORMAL": att(N, "VEC3", 5126)}
                M = self.mats[m]
                if any(k in M or k in M["pbrMetallicRoughness"] for k in
                       ("baseColorTexture", "normalTexture", "metallicRoughnessTexture")):
                    A["TEXCOORD_0"] = att(U.astype(np.float32), "VEC2", 5126)
                if C is not None:
                    c = np.clip(C[i0], 0, 1)
                    A["COLOR_0"] = att((np.stack([c, c, c, np.ones_like(c)], -1) * 255 + 0.5).astype(np.uint8), "VEC4", 5121,
                                       norme=True)
                court = len(P) < 65535
                prims.append({"attributes": A, "indices": att(I.astype(np.uint16 if court else np.uint32), "SCALAR",
                                                              5123 if court else 5125, 34963), "material": utiles.index(m)})
                ntri += len(I) // 3
                nsom += len(P)
            if prims:
                mail.append({"name": nom, "primitives": prims})
                d["mesh"] = len(mail) - 1
            nds.append(d)
        images = [{"name": n, "bufferView": vue(o), "mimeType": t} for n, (o, t) in self.images.items()]
        while len(tampon) % 4:
            tampon.append(0)
        doc = {"asset": {"version": "2.0", "generator": "flight-glider tools/blender/aeronefs", **(extras or {})},
               "scene": 0, "scenes": [{"name": "Scene", "nodes": [idx[n] for n, v in self.noeuds.items() if not v["parent"]]}],
               "nodes": nds, "meshes": mail, "materials": mats,
               "textures": [{"source": i, "sampler": 0} for i in range(len(images))], "images": images,
               "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}],
               "accessors": acces, "bufferViews": vues, "buffers": [{"byteLength": len(tampon)}]}
        j = json.dumps(doc, separators=(",", ":")).encode()
        j += b" " * (-len(j) % 4)
        chemin.parent.mkdir(parents=True, exist_ok=True)
        with open(chemin, "wb") as f:
            f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(j) + len(tampon)))
            f.write(struct.pack("<I4s", len(j), b"JSON") + j)
            f.write(struct.pack("<I4s", len(tampon), b"BIN\0") + tampon)
        return ntri, nsom


def subdivise(P, N, U, long):
    """Coupe les arêtes plus longues que `long` (découpe conforme) : l'occlusion par sommet reste douce."""
    P, N, U = P.reshape(-1, 3, 3), N.reshape(-1, 3, 3), U.reshape(-1, 3, 2)
    for _ in range(7):
        l = np.linalg.norm(P - np.roll(P, -1, 1), axis=2)
        k = l.argmax(1)
        m = l.max(1) > long
        if not m.any():
            break
        i = np.where(m)[0]
        out = []
        for A in (P, N, U):
            a, b, c = A[i, k[i]], A[i, (k[i] + 1) % 3], A[i, (k[i] + 2) % 3]
            q = 0.5 * (a + b)
            out.append(np.concatenate([A[~m], np.stack([a, q, c], 1), np.stack([q, b, c], 1)]))
        P, N, U = out
        N = N / np.maximum(np.linalg.norm(N, axis=2, keepdims=True), 1e-9)
    return P.reshape(-1, 3), N.reshape(-1, 3), U.reshape(-1, 2)
