"""Aztek batch script for the glTF interoperability harness.

Set AZTEK_GLTF_ACTION to "import", "export" or "export_geometry" and run through `aztek --batch --script`:
  import:          AZTEK_GLTF_INPUT, AZTEK_GLTF_REPORT
  export:          AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_geometry: AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR

Reports use Z-up coordinates in centimetres. World matrices are 16 floats in column-major order (translation at 12..14),
the same layout Blender's scene manifest uses after conversion to metres. Mesh entries include the geometry attributes
#2250 covers: UV values per layer, colour sets, corner normals and hard edge count.
"""

import array
import json
import os
import sys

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


def api(op, **kwargs):
    import _aztek

    return json.loads(_aztek.api(op, json.dumps(kwargs)))


def node_id(raw_shape, shape):
    for candidate in (raw_shape, shape):
        try:
            found = api("node.find", name=candidate)
        except RuntimeError:
            continue
        if isinstance(found, int):
            return found
    return None


def decode_doubles(raw):
    values = array.array("d")
    values.frombytes(raw)
    if sys.byteorder != "little":
        values.byteswap()
    return list(values)


def rounded(value):
    return round(float(value), 4)


def sorted_unique(rows):
    return [list(row) for row in sorted(set(rows))]


def uv_layer_values(shape, uv_set, fallback_count):
    try:
        flat = cmds.polyEditUV(shape + ".map[*]", query=True, uvs=uv_set) or []
    except TypeError:
        flat = cmds.polyEditUV(shape + ".map[*]", q=True, uvs=uv_set) or []
    if isinstance(flat, (int, float)):
        flat = [flat]
    flat = list(flat)
    if len(flat) < 2:
        return []
    return sorted_unique(tuple((rounded(flat[i]), rounded(flat[i + 1]))) for i in range(0, len(flat) - 1, 2))


def mesh_attributes(raw_shape):
    shape = leaf(raw_shape)
    sid = node_id(raw_shape, shape)
    result = {
        "uv_values": [],
        "color_sets": [],
        "colors": [],
        "normals": [],
        "hard_edges": 0,
    }
    if sid is None:
        return result
    sets = cmds.polyUVSet(shape, query=True, allUVSets=True) or []
    if isinstance(sets, str):
        sets = [sets]
    for uv_set in sets:
        result["uv_values"].append(uv_layer_values(shape, uv_set, 0))
    color_sets = cmds.polyColorSet(shape, query=True, allColorSets=True) or []
    if isinstance(color_sets, str):
        color_sets = [color_sets]
    for color_set in color_sets:
        data = api("mesh.colors", id=sid, set=color_set)
        flat = data.get("values", [])
        result["color_sets"].append(color_set)
        result["colors"].append(
            sorted_unique(tuple(rounded(flat[i + k]) for k in range(4)) for i in range(0, len(flat) - 3, 4))
        )
    try:
        import _aztek

        arrays = _aztek.mesh_arrays(sid)
        normals = decode_doubles(arrays["corner_normals"])
        result["normals"] = sorted_unique(
            tuple(rounded(normals[i + k]) for k in range(3)) for i in range(0, len(normals) - 2, 3)
        )
    except (ImportError, RuntimeError, KeyError):
        pass
    try:
        state = api("mesh.edge_state", id=sid)
        result["hard_edges"] = len(state.get("hard", []))
    except RuntimeError:
        pass
    return result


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
        uv_values = []
        colors = []
        color_sets = []
        normals_set = set()
        hard_edges = 0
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
            attributes = mesh_attributes(raw_shape)
            uv_values.extend(attributes["uv_values"])
            colors.extend(attributes["colors"])
            color_sets.extend(attributes["color_sets"])
            normals_set.update(tuple(item) for item in attributes["normals"])
            hard_edges += attributes["hard_edges"]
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
            "uv_values": uv_values,
            "color_sets": color_sets,
            "colors": colors,
            "normals": sorted_unique(normals_set),
            "hard_edges": hard_edges,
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


def write_report(report_path, report):
    directory = os.path.dirname(os.path.abspath(report_path))
    if directory:
        os.makedirs(directory, exist_ok=True)
    with open(report_path, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")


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
    write_report(report_path, report)


def set_vec(node, attr, values, attr_type="double3"):
    cmds.setAttr(node + "." + attr, values[0], values[1], values[2], type=attr_type)


def fixture_dir():
    configured = os.environ.get("AZTEK_GLTF_FIXTURE_DIR", "")
    if configured:
        return configured
    here = os.path.dirname(os.path.abspath(__file__))
    return os.path.normpath(os.path.join(here, "..", "..", "..", "crates", "aztek_host", "tests", "fixtures", "gltf"))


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
    write_report(report_path, report)


def action_export_geometry():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()

    cmds.group(em=True, n="GeoExportRoot")
    set_vec("GeoExportRoot", "translate", [50.0, -25.0, 125.0])
    set_vec("GeoExportRoot", "rotate", [20.0, -15.0, 35.0])

    source = os.path.join(fixture_dir(), "geometry_attributes.gltf")
    made = cmds.importGltf(source)
    if isinstance(made, str):
        made = [made]
    imported = leaf(made[0])
    cmds.parent(imported, "GeoExportRoot")
    set_vec(imported, "translate", [100.0, 50.0, 25.0])
    set_vec(imported, "rotate", [15.0, -10.0, 25.0])
    set_vec(imported, "scale", [1.2, 0.9, 0.75])

    cmds.polyCube(n="CubeHard", w=200.0, h=100.0, d=50.0)
    cmds.parent("CubeHard", "GeoExportRoot")
    set_vec("CubeHard", "translate", [-75.0, 80.0, 50.0])
    set_vec("CubeHard", "rotate", [0.0, 0.0, 35.0])
    set_vec("CubeHard", "scale", [0.75, 0.5, 1.25])
    cmds.polyUVSet("CubeHard", copy=True, uvSet="map1", newUVSet="uvSet1")
    cmds.polyEditUV("CubeHard.map[*]", uvs="uvSet1", scaleU=0.5, scaleV=0.25, pivotU=0.0, pivotV=0.0)
    for vertex, colour, alpha in (
        (0, (0.9, 0.1, 0.1), 1.0),
        (1, (0.1, 0.9, 0.1), 0.5),
        (2, (0.1, 0.1, 0.9), 0.75),
        (3, (0.9, 0.9, 0.1), 1.0),
    ):
        cmds.polyColorPerVertex("CubeHard.vtx[%d]" % vertex, rgb=colour, a=alpha)

    mat = cmds.shadingNode("standardSurface", asShader=True, n="GeoClay")
    cmds.setAttr(mat + ".baseColor", 0.2, 0.6, 0.4, type="double3")
    cmds.setAttr(mat + ".metalness", 0.10)
    cmds.setAttr(mat + ".specularRoughness", 0.55)
    cmds.select("geometry_attributesShape")
    cmds.hyperShade(assign=mat)
    cmds.select("CubeHardShape")
    cmds.hyperShade(assign=mat)

    report = scene_report(["GeoExportRoot"])
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_geometry." + ext)
        exports[ext] = cmds.exportGltf(path, "GeoExportRoot")
    report["exports"] = exports
    write_report(report_path, report)


def main():
    action = os.environ.get("AZTEK_GLTF_ACTION", "")
    if action == "import":
        action_import()
    elif action == "export":
        action_export()
    elif action == "export_geometry":
        action_export_geometry()
    else:
        raise SystemExit("AZTEK_GLTF_ACTION must be import, export or export_geometry")


main()
