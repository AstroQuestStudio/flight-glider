"""Poste de pilotage vu de l'extérieur : coque intérieure, baquet, harnais et pilote, planche, manche, manettes."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from formes import Peau

ICI = Path(__file__).resolve().parent
RACINE = ICI.parents[2]
HANCHE = np.array([0.0, 2.55, 0.28])  # point de hanche du pilote amont (repère du fichier source, nez vers +y)

GRIS_COQUE = (0.62, 0.63, 0.63)
GRIS_FONCE = (0.055, 0.058, 0.065)
TISSU = (0.10, 0.12, 0.17)


def lire_pilote(nom="pilot"):
    """Pilote assis du modèle FlightGear ASK 21 (GPL-2.0-or-later), déjà présent dans le dépôt."""
    L = (RACINE / "assets/models/cockpit/pilots.ac").read_text(errors="ignore").splitlines()
    i = next(k for k, l in enumerate(L) if l.strip() == f'name "{nom}"')
    loc, V, F, U = np.zeros(3), [], [], []
    while i < len(L):
        t = L[i].split()
        if t[0] == "data":
            i += 1
        elif t[0] == "loc":
            loc = np.array(t[1:4], float)
        elif t[0] == "numvert":
            n = int(t[1])
            V = np.array([L[i + 1 + j].split()[:3] for j in range(n)], float) + loc
            i += n
        elif t[0] == "refs":
            n = int(t[1])
            r = [L[i + 1 + j].split() for j in range(n)]
            i += n
            f = [int(q[0]) for q in r]
            for k in range(1, n - 1):
                if len({f[0], f[k], f[k + 1]}) == 3:
                    F.append((f[0], f[k], f[k + 1]))
                    U.append([(float(r[j][1]), float(r[j][2])) for j in (0, k, k + 1)])
        elif t[0] == "kids":
            break
        i += 1
    P = np.stack([-V[:, 2], -V[:, 0], V[:, 1]], -1)
    return P, np.array(F), np.array(U)


def deplier(P, T):
    """Dépliage automatique (Blender) : un îlot par fragment, coordonnées en mètres."""
    import bpy

    me = bpy.data.meshes.new("d")
    me.from_pydata(P.tolist(), [], T.tolist())
    ob = bpy.data.objects.new("d", me)
    bpy.context.collection.objects.link(ob)
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=np.radians(75), island_margin=0.004)
    bpy.ops.object.mode_set(mode="OBJECT")
    u = np.empty(len(me.loops) * 2, np.float32)
    me.uv_layers.active.data.foreach_get("uv", u)
    u = u.reshape(-1, 3, 2)
    bpy.data.objects.remove(ob)
    a3 = 0.5 * np.linalg.norm(np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]), axis=1).sum()
    e1, e2 = u[:, 1] - u[:, 0], u[:, 2] - u[:, 0]
    a2 = 0.5 * np.abs(e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]).sum()
    return u * (a3 / a2) ** 0.5


def composantes_dehors(P, T, U):
    """Retourne vers l'extérieur les morceaux dessinés à l'envers (lunettes, sangles)."""
    # Sommets confondus soudés, puis union des triangles.
    _, inv = np.unique(np.round(P, 4), axis=0, return_inverse=True)
    pere = np.arange(inv.max() + 1)

    def racine(i):
        while pere[i] != i:
            pere[i] = pere[pere[i]]
            i = pere[i]
        return i

    for a, b, c in inv.reshape(-1)[T]:
        ra, rb, rc = racine(a), racine(b), racine(c)
        pere[rb] = pere[rc] = ra
        pere[racine(rc)] = racine(ra)
    g = np.array([racine(i) for i in inv.reshape(-1)[T[:, 0]]])
    f = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    T, U = T.copy(), U.copy()
    for k in np.unique(g):
        m = g == k
        c = P[T[m]].reshape(-1, 3)
        petit = m.sum() < 400
        # Petites pièces : l'extérieur est à l'opposé de l'axe de la tête et du tronc.
        centre = c.mean(0)
        ref = np.array([0.0, centre[1] - 0.12, centre[2] - 0.04]) if petit else centre
        if ((P[T[m]].mean(1) - ref) * f[m]).sum() < 0:
            i = np.where(m)[0]
            T[i] = T[i][:, [0, 2, 1]]
            U[i] = U[i][:, [0, 2, 1]]
    return T, U


def pilote(mod, hanche, echelle=1.0, nom="pilot", chemise=(0.42, 0.05, 0.05), densite=0.55, noeud="cockpit_tub_pilote", incl=0.0, F=None, y_max=9.0):
    P, T, U = lire_pilote(nom)
    if nom == "copilot":
        P = P - (np.array([0, 1.50, 0.325]) - HANCHE)
    T, U = composantes_dehors(P, T, U)
    P = (P - HANCHE) * echelle
    # Pilote semi-allongé : le buste bascule autour de la hanche, moins les avant-bras et les jambes (mains sur les commandes).
    u = np.clip((P[:, 1] - .05) / .35, 0, 1)
    a = np.radians(incl) * (1 - .62 * u * u * (3 - 2 * u))
    P = np.stack([P[:, 0], P[:, 1] * np.cos(a) - P[:, 2] * np.sin(a), P[:, 1] * np.sin(a) + P[:, 2] * np.cos(a)], -1) + np.asarray(hanche, float)
    f = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    ok = np.linalg.norm(f, axis=1) > 1e-9
    T, U = T[ok], U[ok]
    if F is not None:  # jambes cachées par la planche, et tout ce qui sortirait de la coque
        yq = np.clip(P[:, 1], F.y_fin + .01, F.y_nez - .01)
        bon = (P[:, 1] < y_max) & (np.abs(P[:, 0]) < F.demi_largeur(yq, P[:, 2]) - .004)
        g = bon[T].all(1)
        T, U = T[g], U[g]
        ok = np.where(ok)[0][g]
    N = np.zeros_like(P)
    for k in range(3):
        np.add.at(N, T[:, k], f[ok])
    N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)
    M = deplier(P, T)
    # Un sommet par (sommet, uv amont, uv d'atlas) : fusion des doublons.
    cle = np.concatenate([T.reshape(-1, 1), np.round(U.reshape(-1, 2), 5), np.round(M.reshape(-1, 2), 5)], 1)
    u, inv = np.unique(cle, axis=0, return_inverse=True)
    iv = u[:, 0].astype(int)
    aux = np.hstack([u[:, 1:3], np.zeros((len(u), 2))])
    # Le maillage est double face par endroits (chapeau) : on garde l'ordre des sommets d'origine.
    mod.ajoute(noeud, P[iv], inv.reshape(-1, 3), N[iv], u[:, 3:5], "Mat_Dark", "pilote", aux, densite,
               oriente_auto=False, chemise=chemise)


def coque_interieure(mod, fus, contours, y0, y1, marge=0.024, dec=0.014, z_plancher=None):
    """Paroi intérieure du poste : la peau décalée vers l'intérieur, coupée au ras des verrières."""
    pe = Peau(fus, np.sqrt(fus.y_nez - np.linspace(y1, y0, 26)), np.linspace(-np.pi, np.pi, 33))

    def champ(y, th):
        return np.maximum.reduce([c(y, th) for c in contours]) - marge

    pe.coupe(champ, "ouvert")
    Q, T, P, N = pe.extrait(["peau"], dec)
    if z_plancher is not None:
        P[:, 2] = np.maximum(P[:, 2], z_plancher)
    mod.ajoute("cockpit_tub", P, T[:, [0, 2, 1]], -N, pe.uv(Q), "Mat_Dark", "coque", densite=0.35, oriente_auto=False,
               couleur=GRIS_COQUE, rugosite=0.75)


def cloison(mod, fus, y, vers, dec=0.012, couleur=GRIS_COQUE):
    th = np.linspace(-np.pi, np.pi, 41)
    q = np.full(41, float(fus.q(y)))
    Q = np.stack([q, th], -1)
    B = fus.S(Q) - fus.N(Q) * dec
    B[:, 1] = y
    c = B.mean(0)
    mod.nappe("cockpit_tub", np.stack([np.repeat(c[None], 41, 0), B]), vers=(0, vers, 0), densite=0.3, couleur=couleur,
              rugosite=0.8)


def baquet(mod, h, larg=0.235, tete=True, couleur=TISSU, haut=1.0):
    """Assise et dossier d'une pièce, bords relevés, coussins gonflés, appuie-tête."""
    h = np.asarray(h, float)
    cle = np.array([(-0.285, 0.70 * haut), (-0.245, 0.50), (-0.185, 0.30), (-0.115, 0.12), (-0.03, 0.0), (0.12, -0.045),
                    (0.30, -0.03), (0.46, 0.045), (0.54, 0.055), (0.57, 0.0)])
    t = np.linspace(0, 1, len(cle))
    tt = np.linspace(0, 1, 34)
    from noyau import lisse

    c = np.stack([lisse(t, cle[:, k], 9, 1e-6)(tt) for k in (0, 1)], -1)
    d = np.gradient(c, axis=0)
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    n = np.stack([-d[:, 1], d[:, 0]], -1)
    n *= np.sign(n[17, 1])
    v = np.linspace(-1, 1, 15)
    G = np.zeros((34, 15, 3))
    bord = np.abs(v) ** 4 * 0.075 - 0.012 * np.cos(v * np.pi * 1.5) ** 2
    G[..., 0] = larg * v * (1 - 0.12 * np.exp(-((tt - 0.05) / 0.1) ** 2))[:, None]
    G[..., 1] = c[:, :1] + n[:, :1] * bord
    G[..., 2] = c[:, 1:] + n[:, 1:] * bord
    mod.nappe("cockpit_tub_seat", G + h, tag="tissu", vers=(0, 0.6, 1), densite=0.5, couleur=couleur, rugosite=0.92)
    mod.nappe("cockpit_tub_seat", G + h - (0, 0.012, 0.006), vers=(0, -0.6, -1), densite=0.2, couleur=GRIS_COQUE, rugosite=0.7)
    if tete:
        g = np.linspace(-1, 1, 11)
        a = np.linspace(-1, 1, 9)
        X, Z = np.meshgrid(g, a, indexing="ij")
        e = 0.035 * (np.clip(1 - np.abs(X) ** 4, 0, 1) * np.clip(1 - np.abs(Z) ** 4, 0, 1)) ** 0.5
        G = np.stack([0.095 * X, -0.262 + e + 0.03 * -Z * 0.5, 0.765 + 0.065 * Z], -1)
        mod.nappe("cockpit_tub_seat", G + h, tag="tissu", vers=(0, 1, 0), densite=0.5, couleur=GRIS_FONCE, rugosite=0.9)
        mod.nappe("cockpit_tub_seat", G * (1, 0, 1) + (0, -0.262, 0) + h - (0, 0.03 * 0, 0), vers=(0, -1, 0), densite=0.2,
                  couleur=GRIS_FONCE, rugosite=0.9)


def planche(mod, y, z_haut, larg, haut, incl=0.18, noeud="cockpit_tub_panel", pied=None):
    """Planche de bord « champignon » avec cadrans peints ; inclinée, face au pilote."""
    a = np.linspace(0, np.pi, 17)
    x = np.sign(np.cos(a)) * np.abs(np.cos(a)) ** 0.55 * larg / 2
    z = np.abs(np.sin(a)) ** 0.6 * haut * 0.36
    C = [(xi, zi) for xi, zi in zip(x, z)]
    b = pied or haut * 0.64
    C += [(-larg / 2, -b * 0.42), (-larg * 0.44, -b * 0.55), (-larg * 0.20, -b * 0.62), (-larg * 0.17, -b),
          (larg * 0.17, -b), (larg * 0.20, -b * 0.62), (larg * 0.44, -b * 0.55), (larg / 2, -b * 0.42)]
    C = np.array(C)
    n = np.array([0, -np.cos(incl), np.sin(incl)])
    up = np.array([0, np.sin(incl), np.cos(incl)])
    P = np.array([0, y, z_haut - haut * 0.36]) + C[:, :1] * np.array([1.0, 0, 0]) + C[:, 1:] * up
    mod.plaque(noeud, P, 0.03, normale=n, densite=2.6, couleur=GRIS_FONCE, rugosite=0.65,
               face=dict(tag="planche", dims=(larg, haut)))


def casquette(mod, fus, y0, y1, z_dec, h0, larg0, couleur=GRIS_FONCE):
    """Capot de planche : arche qui descend de la planche vers la pointe avant de la verrière."""
    t = np.linspace(0, 1, 10)
    v = np.linspace(-1, 1, 17)
    G = np.zeros((10, 17, 3))
    for i, ti in enumerate(t):
        y = y0 + (y1 - y0) * ti
        z = z_dec(y)
        w = min(float(fus.demi_largeur(np.array(y), np.array(z))) - 0.012, larg0 + 0.6 * ti)
        h = h0 * (1 - ti ** 2)
        G[i] = np.stack([w * v, np.full(17, y), z + h * np.clip(1 - np.abs(v) ** 2.6, 0, 1) ** 0.7], -1)
    mod.nappe("cockpit_tub_panel", G, vers=(0, 0, 1), densite=0.35, couleur=couleur, rugosite=0.95)


def commandes(mod, h, train=False, volets=False, incl=0.0):
    """Manche, manettes à gauche (aérofreins bleu, compensateur vert, train noir), largage jaune."""
    h = np.asarray(h, float)
    n = "cockpit_tub_stick"
    b = h + (0, 0.50, 0.0)
    mod.tube(n, [b, b + (0, 0.0, 0.16), b + (0, -0.02, 0.24)], 0.010, couleur=(0.35, 0.35, 0.36), rugosite=0.4, metal=0.8)
    mod.tube(n, [b + (0, -0.02, 0.23), b + (0, -0.03, 0.29), b + (0, -0.028, 0.35), b + (0, -0.02, 0.365)],
             [0.015, 0.018, 0.017, 0.010], couleur=GRIS_FONCE, rugosite=0.85, n=12)
    mod.tour(n, b + (0, 0, 0.0), [(0, 0.0001), (0.012, 0.035), (0.05, 0.018), (0.075, 0.011)], axe=2, n=18,
             couleur=(0.03, 0.03, 0.03), rugosite=0.95)
    leviers = [(0.30, 0.17, (0.03, 0.12, 0.55), 0.0), (0.18, 0.10, (0.03, 0.35, 0.08), 0.0)]
    if train:
        leviers.append((0.42, 0.13, (0.02, 0.02, 0.02), 0.0))
    if volets:
        leviers.append((0.24, 0.215, (0.02, 0.02, 0.02), 0.0))
    for dy, dz, col, _ in leviers:
        p = h + (-0.255, dy, dz)
        mod.tube(n, [p + (-0.02, 0, 0), p + (0.018, 0, 0)], 0.007, couleur=(0.4, 0.4, 0.4), rugosite=0.4, metal=0.8)
        mod.tube(n, [p + (0.016, -0.045, 0), p + (0.018, -0.02, 0), p + (0.018, 0.02, 0), p + (0.016, 0.045, 0)],
                 [0.010, 0.014, 0.014, 0.010], couleur=col, rugosite=0.5)
    p = h + (-0.13, 0.60, 0.20)
    mod.tour(n, p, [(-0.012, 0.0001), (-0.012, 0.012), (0.0, 0.016), (0.012, 0.012), (0.012, 0.0001)], axe=1, n=14,
             couleur=(0.85, 0.55, 0.02), rugosite=0.4)
