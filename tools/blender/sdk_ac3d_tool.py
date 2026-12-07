"""NG-04 / NG-05 : Inspecteur / exportateur Blender 5.3 pour modèles AC3D (.ac).

Exécuté hors ligne avec Blender :
  "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" -b -P tools/blender/sdk_ac3d_tool.py -- assets/models/planeurs/ask21.ac
"""

import json
import math
import sys
from pathlib import Path


def parse_ac_hierarchy(path: Path) -> dict:
    """Parse léger préservant l'arborescence AC3D et calculant les bornes par objet nommé."""
    lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    stack = []
    roots = []
    named = {}
    i = 0
    while i < len(lines):
        line = lines[i].strip()
        i += 1
        if line.startswith("OBJECT "):
            node = {
                "type": line.split(None, 1)[1],
                "name": "",
                "loc": [0.0, 0.0, 0.0],
                "verts": 0,
                "surfs": 0,
                "bbox": None,
                "kids_expected": 0,
                "children": [],
            }
            if stack:
                stack[-1]["children"].append(node)
            else:
                roots.append(node)
            stack.append(node)
        elif not stack:
            continue
        elif line.startswith("name "):
            raw = line[5:].strip()
            stack[-1]["name"] = raw.strip('"')
        elif line.startswith("loc "):
            parts = [float(x) for x in line.split()[1:4]]
            if len(parts) == 3:
                stack[-1]["loc"] = parts
        elif line.startswith("numvert "):
            n = int(line.split()[1])
            stack[-1]["verts"] = n
            mn = [math.inf, math.inf, math.inf]
            mx = [-math.inf, -math.inf, -math.inf]
            for _ in range(n):
                if i < len(lines):
                    coords = [float(x) for x in lines[i].split()[:3]]
                    i += 1
                    if len(coords) == 3:
                        for k in range(3):
                            mn[k] = min(mn[k], coords[k])
                            mx[k] = max(mx[k], coords[k])
            if n > 0 and mn[0] != math.inf:
                stack[-1]["bbox"] = {"min": mn, "max": mx}
        elif line.startswith("numsurf "):
            n = int(line.split()[1])
            stack[-1]["surfs"] = n
        elif line.startswith("kids "):
            k = int(line.split()[1])
            stack[-1]["kids_expected"] = k
            top = stack[-1]
            if top["name"]:
                named[top["name"]] = {
                    "type": top["type"],
                    "verts": top["verts"],
                    "surfs": top["surfs"],
                    "loc": top["loc"],
                    "bbox": top["bbox"],
                }
            while stack and len(stack[-1]["children"]) >= stack[-1]["kids_expected"]:
                stack.pop()
    return {"file": str(path), "named_count": len(named), "named": named, "roots": roots}


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    target = Path(argv[0]) if argv else Path("assets/models/planeurs/ask21.ac")
    report = parse_ac_hierarchy(target)
    try:
        import bpy  # noqa: F401
        report["blender_version"] = bpy.app.version_string
    except ImportError:
        report["blender_version"] = "standalone-python"
    summary = {
        "file": report["file"],
        "blender_version": report["blender_version"],
        "named_objects": report["named_count"],
        "sample_names": sorted(report["named"].keys())[:25],
    }
    print(json.dumps(summary, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
