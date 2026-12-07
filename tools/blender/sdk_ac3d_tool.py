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


def load_toml_pivots(toml_path: Path) -> list[dict]:
    import tomllib

    data = tomllib.loads(toml_path.read_text(encoding="utf-8"))
    return data.get("pivots", [])


def build_blender_rig(report: dict, pivots: list[dict], export_glb: Path | None) -> dict:
    import bpy

    bpy.ops.wm.read_factory_settings(use_empty=True)
    arm_data = bpy.data.armatures.new("AircraftRig")
    arm_obj = bpy.data.objects.new("AircraftRig", arm_data)
    bpy.context.collection.objects.link(arm_obj)
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode="EDIT")

    created_bones = []
    missing_objects = []
    for p in pivots:
        name = p["name"]
        obj_info = report["named"].get(name)
        if obj_info and obj_info.get("bbox"):
            mn = obj_info["bbox"]["min"]
            mx = obj_info["bbox"]["max"]
            head = (
                0.5 * (mn[0] + mx[0]),
                0.5 * (mn[1] + mx[1]),
                mn[2],
            )
        else:
            missing_objects.append(name)
            head = (0.0, 0.0, 0.0)
        ax = p.get("axis", [0.0, 1.0, 0.0])
        bone = arm_data.edit_bones.new(name)
        bone.head = head
        bone.tail = (
            head[0] + ax[0] * 0.25,
            head[1] + ax[1] * 0.25,
            head[2] + ax[2] * 0.25,
        )
        created_bones.append(
            {
                "bone": name,
                "role": p.get("role", ""),
                "head": [round(v, 4) for v in head],
                "min_deg": p.get("min_deg", 0.0),
                "max_deg": p.get("max_deg", 0.0),
            }
        )
    bpy.ops.object.mode_set(mode="OBJECT")

    if export_glb is not None:
        export_glb.parent.mkdir(parents=True, exist_ok=True)
        bpy.ops.export_scene.gltf(
            filepath=str(export_glb),
            export_format="GLB",
            use_selection=False,
        )

    return {
        "bones_created": len(created_bones),
        "missing_objects": missing_objects,
        "bones": created_bones,
        "exported_glb": str(export_glb) if export_glb else None,
    }


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    target = Path(argv[0]) if argv else Path("assets/models/planeurs/ask21.ac")
    sdk_toml = None
    export_glb = None
    i = 1
    while i < len(argv):
        if argv[i] == "--sdk" and i + 1 < len(argv):
            sdk_toml = Path(argv[i + 1])
            i += 2
        elif argv[i] == "--export-glb" and i + 1 < len(argv):
            export_glb = Path(argv[i + 1])
            i += 2
        else:
            i += 1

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
    if sdk_toml is not None:
        pivots = load_toml_pivots(sdk_toml)
        if report["blender_version"] != "standalone-python":
            summary["rig"] = build_blender_rig(report, pivots, export_glb)
        else:
            summary["rig_checked_pivots"] = [p["name"] for p in pivots]
    print(json.dumps(summary, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
