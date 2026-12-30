"""Flight Glider, expériences CPU pour dimensionner les essais de rendu.

Exécuter depuis la racine avec Python 3.10+ sans dépendance. Chaque résultat
est un compte, un calcul ou un modèle synthétique. Aucun chiffre n'est un FPS.
"""
from __future__ import annotations

import argparse
import heapq
import json
import math
from pathlib import Path
import random
import re

CELL = 500
RADIUS = 2500
MARGIN = 300
PAGES = 8
SEGMENTS = (
    # Premier code, première distance en mètres, pas, code de fin inclus.
    (0, 0, 1 / 64, 19200),
    (19200, 300, 1 / 16, 23360),
    (23360, 560, 1 / 4, 25600),
    (25600, 1120, 1, 26528),
    (26528, 2048, 2, 65504),
)


def check_constants(root: Path) -> None:
    """Signaler les hypothèses périmées, même si les modèles Python passent."""
    render = "fg-rendu/src/"
    expected = {
        render + "routes_view.rs": {"CASE_M": CELL, "PORTEE_M": RADIUS, "MARGE_M": MARGIN},
        render + "ground_detail.rs": {"PROCHE_COTE_M": 1024, "PROCHE_PX": 2048,
                                       "PROCHE_PAS_M": 128, "PROCHE_SOL_PX": 1024},
        render + "ciel_vol.rs": {"PORTEE_M": 80000, "BANDES": 64},
        render + "foret_gpu.rs": {"OCTETS_PAR_ARBRE": 24},
        "fg-zone/src/arbres.rs": {"ESSENCES": 8, "VARIANTES": 3, "VUES": 8, "VUE_PX": 128},
    }
    for path, values in expected.items():
        src = (root / "crates" / path).read_text(encoding="utf-8")
        for key, value in values.items():
            m = re.search(r"\bconst\s+" + key + r"\s*:\s*\w+\s*=\s*([0-9_.]+)\s*;", src)
            if not m or float(m[1].replace("_", "")) != value:
                raise ValueError(f"{path} / {key} a changé. Recalibrer le modèle avant usage.")


def window(center):
    """Coordonnées absolues des 64 pages de 128 m."""
    x, y = center
    return {(x + i, y + j) for i in range(-4, 4) for j in range(-4, 4)}


def ring_slot(page):
    return page[0] % PAGES, page[1] % PAGES


def refresh(cache, center, revision):
    """L'identité inclut la version de la source. Une arrivée peut affecter plusieurs pages."""
    changed = set()
    for page in window(center):
        slot = ring_slot(page)
        value = (page, revision.get(page, 0))
        if cache.get(slot) != value:
            cache[slot] = value
            changed.add(page)
    return changed


def window_bytes(n):
    """Octets utiles en BC1 avec mips plus occupation RGBA8 sans mip.

    Hypothèse de découpage en pages alignées sur des blocs 4 × 4.
    À partir du mip 16², reconstruire tout le niveau dès la première modification.
    N'inclut ni marges, ni alignements des copies, ni double résidence.
    """
    if not 0 <= n <= PAGES**2:
        raise ValueError("Nombre de pages invalide")
    if n == 0:
        return 0
    size = 2048
    photo = 0
    while size:
        blocks = ((size + 3) // 4) ** 2
        photo += blocks * 8 if size < 32 else (blocks * 8 // PAGES**2) * n
        size //= 2
    return photo + (1024 // PAGES)**2 * 4 * n


def window_cases():
    out = {}
    for name, pos in (("fixe", (0, 0)), ("axe", (1, 0)), ("diagonale", (-1, 1)),
                      ("demi_fenetre", (4, 0)), ("saut", (8, -1))):
        cache = {}
        refresh(cache, (0, 0), {})
        n = len(refresh(cache, pos, {}))
        out[name] = {"pages": n, "octets_utiles": window_bytes(n)}
    out["mips_intermediaires_rgba8_octets"] = sum(4 * (2**k)**2 for k in range(11))
    return out


def road_distance(cell, pos):
    x, y, height = pos
    i, j = cell
    return math.hypot(math.hypot((i + 0.5) * CELL - x, (j + 0.5) * CELL - y), height)


def nearby_cells(pos):
    """Superset conservateur des centres possibles. L'altitude ne peut que réduire le disque."""
    if abs(pos[2]) >= RADIUS:
        return
    i, j = math.floor(pos[0] / CELL), math.floor(pos[1] / CELL)
    radius = math.ceil(RADIUS / CELL)
    for x in range(i - radius, i + radius + 1):
        for y in range(j - radius, j + radius + 1):
            yield x, y


def road_step(data, placed, pos, indexed):
    """Même règle de distance, d'hystérésis et de quota que routes_view à la base.

    Les ex aequo sont tranchés par coordonnées pour les deux variantes. Le code
    Rust d'origine peut choisir un autre ordre lors d'une égalité exacte.
    """
    kept = {c for c in placed if road_distance(c, pos) <= RADIUS + MARGIN}
    # Sur carte creuse, itérer les clés occupées reste une option.
    keys = nearby_cells(pos) if indexed else data
    count, missing = 0, []
    for c in keys:
        count += 1
        if c in kept or (indexed and c not in data):
            continue
        d = road_distance(c, pos)
        if d < RADIUS:
            missing.append((d, c))
    chosen = heapq.nsmallest(2, missing) if kept else sorted(missing)
    return kept.union(c for _, c in chosen), chosen, count


def routes(seed, size, fill, samples):
    rng = random.Random(seed)
    data = {(x, y) for x in range(-size // 2, size // 2)
            for y in range(-size // 2, size // 2) if rng.random() < fill}
    ref, new = set(), set()
    ca = cb = 0
    for i in range(samples):
        t = i * 0.071
        pos = (1700 * math.cos(t) + 2 * i, 1100 * math.sin(t), 250 + 200 * math.sin(t))
        ref, a, ra = road_step(data, ref, pos, False)
        new, b, rb = road_step(data, new, pos, True)
        if ref != new or a != b:
            raise AssertionError(f"Routes divergentes à l'étape {i}")
        ca += ra
        cb += rb
    return {"pas": samples, "cases_source": len(data), "cles_parcourues": ca,
            "sondes_locales": cb, "ratio_comptages": round(ca / cb, 3) if cb else None}


def encode(meters):
    if not math.isfinite(meters) or not 0 <= meters <= 80000:
        raise ValueError("Distance hors domaine")
    for start, base, step, end in SEGMENTS:
        if meters <= base + step * (end - start):
            return start + math.floor((meters - base) / step + 0.5)
    raise AssertionError("Distance non représentée")


def decode(q):
    for start, base, step, end in SEGMENTS:
        if start <= q <= end:
            return base + (q - start) * step
    raise ValueError("Code réservé")


def clouds():
    """Décalage latéral d'un point sur un plan. Ne simule pas la composition réelle."""
    focal = 1080 / (2 * math.tan(math.pi / 6))
    # Supremum sur l'intervalle. Entre deux seuils de décision, 1/z
    # est monotone. Il suffit de vérifier les limites à gauche et à droite
    # de chaque seuil, puis les extrémités. Modèle en double précision.
    def bounds(levels, zmin):
        max_inverse = max_m = 0.0
        lower = at_start = levels[0]
        for upper in levels[1:]:
            if upper <= lower:
                raise ValueError("Échelle non monotone")
            split = (lower + upper) * 0.5
            max_m = max(max_m, (upper - lower) * .5)
            if split >= zmin:
                for z in (lower, upper):
                    max_inverse = max(max_inverse, abs(1 / z - 1 / split))
            elif lower <= zmin:
                # Dernier niveau atteint avant la limite.
                at_start = upper
            lower = upper
        max_inverse = max(max_inverse, abs(1 / zmin - 1 / at_start))
        return {"erreur_px_modele": round(focal * 250 * max_inverse, 6),
                "erreur_absolue_max_m": round(max_m, 6)}

    stepped = [decode(i) for i in range(SEGMENTS[-1][3] + 1)]
    linear = [i * 80000 / 65535 for i in range(65536)]
    return {"z_min_200m": {"uniforme": bounds(linear, 200), "segments": bounds(stepped, 200)},
            "z_min_80m": {"uniforme": bounds(linear, 80), "segments": bounds(stepped, 80)},
            "codes_utilises": len(stepped),
            "octets_economises_si_2_octets": {str(w): w * h * 2 * 3
            for w, h in ((1024, 512), (1536, 768), (2048, 1024))}}


def atlas(color, normal):
    """Tailles logiques de BC3 et BC5, une case par direction et 24 variantes au total."""
    def chain(n):
        return sum((n >> i)**2 for i in range(n.bit_length() - 2))
    return 8 * 3 * 8 * 8 * (chain(color) + chain(normal))


def tree_origin(seed, n=10000):
    """Expérience mathématique double précision. Le shader utilise f32 et un sinus GPU."""
    rng = random.Random(seed)
    jump = (6017.5, 151.25)
    def threshold(x, z):
        a = math.floor(x * .25 + .5)
        b = math.floor(z * .25 + .5)
        t = math.sin(a * 12.9898 + b * 78.233) * 43758.547
        return 100 + 24 * (t - math.floor(t)) + 3  # sans TAA, rayon 130, bande 30

    switches = 0
    for _ in range(n):
        angle = rng.random() * math.tau
        radius = rng.uniform(100, 130)
        x, z = radius * math.cos(angle), radius * math.sin(angle)
        old = threshold(x + jump[0], z + jump[1])
        new = threshold(x, z)
        switches += (radius > old) != (radius > new)
    # Proposition pour le seuil et la phase. Une graine de décor est fixée par arbre.
    # Les positions et les seuils de culling restent indépendants de ce code.
    return {"arbres_dans_bande": n, "changement_de_choix_modele_f64": switches,
            "saut_origine_m": list(jump)}


def grass():
    # Mêmes anneaux que le moteur à la densité de référence.
    edges = [math.ceil(2 * radius / step) + 1
             for radius, step in ((13, .072), (38, .25), (105, .75))]
    candidates = sum(x**2 for x in edges)
    return {"candidats": candidates, "sommets_logiques_hors_remplissage": 5 * candidates,
            "octets_liste_visible_32_bits_si_tous": 4 * candidates}


def compute(seed):
    return {"nature": "Calculs de tailles et scénarios CPU synthétiques. Aucun FPS mesuré.",
            "graine": seed, "fenetre": window_cases(),
            "routes": {str(n): routes(seed, n, .35, 180) for n in (16, 64, 256)},
            "distances_nuages": clouds(), "herbe": grass(),
            "atlas_octets": {f"{c}+{n}": atlas(c, n) for c, n in ((128, 128), (128, 64), (64, 64))},
            "recentrage": tree_origin(seed)}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--graine", default=301226, type=int)
    p.add_argument("--racine", type=Path, default=Path(__file__).resolve().parents[1])
    args = p.parse_args()
    check_constants(args.racine)
    print(json.dumps(compute(args.graine), indent=2, allow_nan=False, ensure_ascii=False))
