#!/usr/bin/env python3
"""NG-04 : Validateur CLI pour les manifestes Aircraft SDK (`assets/aircraft/*/aircraft.toml`).

Usage :
  python tools/validate_aircraft.py
"""

from __future__ import annotations

import math
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AIRCRAFT_DIR = ROOT / "assets" / "aircraft"


def validate_one(toml_path: Path) -> list[str]:
    errs: list[str] = []
    data = tomllib.loads(toml_path.read_text(encoding="utf-8"))

    if data.get("units") != "SI":
        errs.append(f"{toml_path}: units doit être 'SI'")
    if data.get("certified") is not False:
        errs.append(f"{toml_path}: certified doit être false (outil non homologué)")

    prov = data.get("provenance", {})
    for req in ("source_url", "license_spdx", "status"):
        if not prov.get(req):
            errs.append(f"{toml_path}: provenance.{req} manquant")

    masses = data.get("masses", {})
    empty = float(masses.get("empty_kg", 0))
    pmin = float(masses.get("pilot_min_kg", 0))
    mtow = float(masses.get("mtow_kg", 0))
    if empty <= 0 or pmin <= 0 or empty + pmin > mtow:
        errs.append(f"{toml_path}: masses incohérentes ({empty} + {pmin} > {mtow})")

    geom = data.get("geometry", {})
    span = float(geom.get("wingspan_m", 0))
    area = float(geom.get("wing_area_m2", 0))
    if span <= 2.0 or area <= 1.0:
        errs.append(f"{toml_path}: wingspan_m/wing_area_m2 invalide")

    for piv in data.get("pivots", []):
        ax = piv.get("axis", [0, 0, 0])
        norm = math.sqrt(sum(float(c) ** 2 for c in ax))
        if abs(norm - 1.0) > 0.02:
            errs.append(f"{toml_path}: pivot {piv.get('name')} axe non unitaire ({norm:.3f})")

    meshes = data.get("meshes", {})
    ext = meshes.get("exterior", "")
    if ext and not (ROOT / ext).exists():
        errs.append(f"{toml_path}: maillage extérieur introuvable: {ext}")
    cockpit = meshes.get("cockpit")
    if cockpit and not (ROOT / cockpit).exists():
        errs.append(f"{toml_path}: maillage cockpit introuvable: {cockpit}")

    if not data.get("lods"):
        errs.append(f"{toml_path}: au moins un LOD requis")

    return errs


def main() -> int:
    if not AIRCRAFT_DIR.exists():
        print("Aucun dossier assets/aircraft encore présent.")
        return 0
    files = sorted(AIRCRAFT_DIR.glob("*/aircraft.toml"))
    if not files:
        print("Aucun manifeste aircraft.toml trouvé.")
        return 1
    all_errs: list[str] = []
    for f in files:
        all_errs.extend(validate_one(f))
    if all_errs:
        for e in all_errs:
            print("ERREUR:", e, file=sys.stderr)
        return 1
    print(f"OK: {len(files)} manifeste(s) Aircraft SDK validé(s).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
