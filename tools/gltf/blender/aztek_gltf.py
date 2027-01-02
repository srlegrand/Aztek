"""Aztek batch script for the glTF interoperability harness.

Set AZTEK_GLTF_ACTION to "import" or "export" and run through `aztek --batch --script`:
  import: AZTEK_GLTF_INPUT, AZTEK_GLTF_REPORT
  export: AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT

Reports use Z-up coordinates in centimetres. World matrices are 16 floats in column-major order (translation at 12..14),
the same layout Blender's scene manifest uses after conversion to metres.
"""

import json
import os

import maya.cmds as cmds


def leaf(name):
    text = name.split("|")[-1]
    return text.split(":")[-1]


def attr_values(node, attr):
    full = node + "." + attr
    if not cmds.objExists(full):
        return None
    value = cmds.getAttr(full)
    while isinstance(value, (list, tuple)) and len(value) == 1 and isinstance(value[0], (list, tuple)):
        value = value[0]
    if isinstance(value, (list, tuple)):
        return [float(item) for item in value]
    if isinstance(value, bool):
        return [1.0 if value else 0.0]
    try:
        return [float(value)]
    except (TypeError, ValueError):
        return None


def material_info(name, node_type):
    info = {"name": name, "type": node_type}
    base = attr_values(name, "baseColor") or attr_values(name, "color") or [1.0, 1.0, 1.0]
    info["base_color"] = base[:3]
    metal = attr_values(name, "metalness")
    info["metallic"] = metal[0] if metal else 0.0
    rough = attr_values(name, "specularRoughness") or attr_values(name, "roughness")
    info["roughness"] = rough[0] if rough else 0.5
    opacity = attr_values(name, "opacity")
    info["opacity"] = opacity[0] if opacity else 1.0
    return info


def shape_materials(shape):
    names = []
    engines = cmds.listConnections(shape, type="shadingEngine") or []
    for engine in engines:
        shaders = cmds.listConnections(engine + ".surfaceShader", source=True, destination=False) or []
        for shader in shaders:
            if shader not in names:
                names.append(shader)
    return names


def object_entry(node):
    parent = None
    parents = cmds.listRelatives(node, parent=True, fullPath=True) or []
    if parents:
        parent = leaf(parents[0])
    matrix = [float(value) for value in (cmds.xform(node, query=True, matrix=True, worldSpace=True) or [])]
    shapes = cmds.listRelatives(node, children=True, shapes=True, type="mesh", fullPath=True) or []
    kind = "mesh" if shapes else "empty"
    entry = {
        "name": leaf(node),
        "type": kind,
        "parent": parent,
        "world_matrix": matrix,
        "bounds": None,
        "mesh": None,
    }
    materials = {}
    if shapes:
        bounds = None
        uv_layers = []
        vertices = 0
        faces = 0
        triangles = 0
        uv_count = 0
        mat_names = []
        for raw_shape in shapes:
            shape = leaf(raw_shape)
            box = cmds.exactWorldBoundingBox(raw_shape)
            if box and len(box) == 6:
                lo = [float(box[0]), float(box[1]), float(box[2])]
                hi = [float(box[3]), float(box[4]), float(box[5])]
                if bounds is None:
                    bounds = {"min": lo, "max": hi}
                else:
                    bounds["min"] = [min(bounds["min"][i], lo[i]) for i in range(3)]
                    bounds["max"] = [max(bounds["max"][i], hi[i]) for i in range(3)]
            vertices += int(round(float(cmds.polyEvaluate(shape, vertex=True))))
            faces += int(round(float(cmds.polyEvaluate(shape, face=True))))
            triangles += int(round(float(cmds.polyEvaluate(shape, triangle=True))))
            sets = cmds.polyUVSet(shape, query=True, allUVSets=True) or []
            if isinstance(sets, str):
                sets = [sets]
            for uv_set in sets:
                if uv_set not in uv_layers:
                    uv_layers.append(uv_set)
            uv_count += int(round(float(cmds.polyEvaluate(shape, uv=True))))
            for mat in shape_materials(shape):
                if mat not in mat_names:
                    mat_names.append(mat)
                if mat not in materials:
                    materials[mat] = material_info(mat, cmds.nodeType(mat))
        entry["bounds"] = bounds
        entry["mesh"] = {
            "name": leaf(shapes[0]),
            "vertices": vertices,
            "polygons": faces,
            "triangles": triangles,
            "uv_layers": uv_layers,
            "uv_count": uv_count,
            "materials": mat_names,
        }
    return entry, materials


def scene_report(roots):
    """roots are short names of the top transforms to walk."""
    entries = []
    materials = {}
    seen = set()

    def visit(node):
        name = leaf(node)
        if name in seen:
            return
        seen.add(name)
        entry, found = object_entry(name)
        entries.append(entry)
        materials.update(found)
        children = cmds.listRelatives(name, children=True, type="transform", fullPath=True) or []
        for child in sorted(children, key=leaf):
            visit(child)

    for root in sorted(roots):
        visit(root)
    entries.sort(key=lambda item: item["name"])
    return {
        "source": "aztek",
        "version": "aztek",
        "units": "centimetres",
        "up_axis": "Z",
        "objects": entries,
        "materials": {name: materials[name] for name in sorted(materials)},
    }


def clean_scene():
    cmds.file(new=True, force=True)
    cmds.upAxis(ax="z")


def action_import():
    source = os.environ["AZTEK_GLTF_INPUT"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    clean_scene()
    made = cmds.importGltf(source)
    if isinstance(made, str):
        made = [made]
    top_nodes = [leaf(name) for name in (made or [])]
    report = scene_report(top_nodes)
    report["top_nodes"] = top_nodes
    report["imported"] = {"file": os.path.basename(source)}
    directory = os.path.dirname(os.path.abspath(report_path))
    if directory:
        os.makedirs(directory, exist_ok=True)
    with open(report_path, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")


def action_export():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()

    cmds.polyCube(n="Block", w=200.0, h=200.0, d=200.0)
    cmds.polyCube(n="Trim", w=100.0, h=100.0, d=100.0)
    cmds.group(em=True, n="FixtureRoot")
    cmds.parent("Block", "FixtureRoot")
    cmds.parent("Trim", "Block")

    def set_vec(node, attr, values, attr_type="double3"):
        cmds.setAttr(node + "." + attr, values[0], values[1], values[2], type=attr_type)

    set_vec("FixtureRoot", "translate", [50.0, -25.0, 100.0])
    set_vec("FixtureRoot", "rotate", [0.0, 0.0, 20.0])
    set_vec("Block", "translate", [100.0, 50.0, 25.0])
    set_vec("Block", "rotate", [0.0, 0.0, 15.0])
    set_vec("Block", "scale", [1.2, 0.9, 0.75])
    set_vec("Trim", "translate", [-75.0, 80.0, 50.0])
    set_vec("Trim", "rotate", [0.0, 0.0, 35.0])
    set_vec("Trim", "scale", [0.75, 0.5, 1.25])

    clay = cmds.shadingNode("standardSurface", asShader=True, n="Clay")
    cmds.setAttr(clay + ".baseColor", 0.8, 0.25, 0.1, type="double3")
    cmds.setAttr(clay + ".metalness", 0.25)
    cmds.setAttr(clay + ".specularRoughness", 0.40)
    glossy = cmds.shadingNode("standardSurface", asShader=True, n="Glossy")
    cmds.setAttr(glossy + ".baseColor", 0.1, 0.3, 0.8, type="double3")
    cmds.setAttr(glossy + ".metalness", 0.75)
    cmds.setAttr(glossy + ".specularRoughness", 0.25)
    cmds.select("BlockShape")
    cmds.hyperShade(assign=clay)
    cmds.select("TrimShape")
    cmds.hyperShade(assign=glossy)

    report = scene_report(["FixtureRoot"])
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_baseline." + ext)
        exports[ext] = cmds.exportGltf(path, "FixtureRoot")
    report["exports"] = exports
    directory = os.path.dirname(os.path.abspath(report_path))
    if directory:
        os.makedirs(directory, exist_ok=True)
    with open(report_path, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")


def main():
    action = os.environ.get("AZTEK_GLTF_ACTION", "")
    if action == "import":
        action_import()
    elif action == "export":
        action_export()
    else:
        raise SystemExit("AZTEK_GLTF_ACTION must be import or export")


main()
