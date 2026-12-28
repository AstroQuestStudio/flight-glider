"""Cinématique des pièces mobiles : rotations, contrefiche à genou, courbes de séquencement."""

from __future__ import annotations

import numpy as np

R_ = np.radians


def tourner(axe, a):
    """Matrice de rotation d'angle a (rad), sens main droite."""
    u = np.asarray(axe, float) / np.linalg.norm(axe)
    K = np.array([[0, -u[2], u[1]], [u[2], 0, -u[0]], [-u[1], u[0], 0]])
    return np.eye(3) + np.sin(a) * K + (1 - np.cos(a)) * K @ K


def sequence(a, b, n=1):
    """Courbe de commande : immobile avant a, course complète en b."""
    c = [[0.0, 0.0]] if a > 0 else []
    c += [[a + (b - a) * k / n, k / n] for k in range(n + 1)]
    return c + ([[1.0, 1.0]] if b < 1 else [])


def simplifie(v, f, tol=2e-4):
    """Points (v, f) réduits à la ligne brisée la plus courte qui reste à moins de tol."""
    garde = [0]

    def coupe(i, j):
        if j <= i + 1:
            return
        g = f[i] + (f[j] - f[i]) * (v[i + 1:j] - v[i]) / (v[j] - v[i])
        e = np.abs(f[i + 1:j] - g)
        k = int(e.argmax())
        if e[k] > tol:
            coupe(i, i + 1 + k)
            garde.append(i + 1 + k)
            coupe(i + 1 + k, j)

    coupe(0, len(v) - 1)
    garde.append(len(v) - 1)
    return [[v[k], f[k]] for k in garde]


def genou(B, C, l1, l2, signe):
    """Articulation K entre B et C (plan y, z) : |BK| = l1, |KC| = l2, du côté `signe`."""
    d = C - B
    r = np.hypot(*d)
    r = min(r, l1 + l2 - 1e-9)
    u = d / np.hypot(*d)
    x = (r * r + l1 * l1 - l2 * l2) / (2 * r)
    h = np.sqrt(max(l1 * l1 - x * x, 0))
    return B + u * x + signe * h * np.array([-u[1], u[0]])


def angle_plan(d):
    """Angle du vecteur (y, z) mesuré autour de +x (de +y vers +z)."""
    return np.arctan2(d[..., 1], d[..., 0])


def contrefiche(A, C0, phi, B, signe, cassure=0.004, n=241):
    """Bras BK + KC qui suit C quand la jambe tourne de phi(v) autour de A, v de 0 à 1.

    Renvoie l1, l2, K0, courses (rad, autour de +x) et courbes : bielle haute (fixée en B) et bielle basse (portée par la jambe,
    articulée en C, angle compté dans le repère de la jambe)."""
    A, B, C0 = (np.asarray(x, float) for x in (A, B, C0))
    v = np.linspace(0, 1, n)
    l = np.hypot(*(C0 - B)) / 2
    l = np.hypot(l, cassure)  # presque aligné : genou passé de quelques millimètres, position verrouillée
    a = np.array([phi(x) for x in v])
    C = np.stack([A + np.array([[np.cos(t), -np.sin(t)], [np.sin(t), np.cos(t)]]) @ (C0 - A) for t in a])
    K = np.stack([genou(B, c, l, l, signe) for c in C])
    h = np.unwrap(angle_plan(K - B))
    b = np.unwrap(angle_plan(K - C)) - a
    out = []
    for q in (h, b):
        q = q - q[0]
        m = q[np.abs(q).argmax()]
        out += [m, simplifie(v, q / m, 6e-4)]
    return l, K[0], *out
