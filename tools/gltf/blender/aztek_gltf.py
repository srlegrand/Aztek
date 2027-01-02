"""Aztek batch script for the glTF interoperability harness.

Set AZTEK_GLTF_ACTION to "import", "export", "export_geometry", "export_skin" or "export_skin_multi" and run through
`aztek --batch --script`:
  import:            AZTEK_GLTF_INPUT, AZTEK_GLTF_REPORT
  export:            AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_geometry:   AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR
  export_skin:       AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_skin_multi: AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT

Reports use Z-up coordinates in centimetres. World matrices are 16 floats in column-major order (translation at 12..14),
the same layout Blender's scene manifest uses after conversion to metres. Mesh entries include the geometry attributes
#2250 covers: UV values per layer, colour sets, corner normals and hard edge count. Skin scenes add `joints` and `skins`
with current and bind-pose world matrices, influence names, per-rest-position weights, unique weight rows and weight
sums, plus current and bind-pose bounds for skinned meshes.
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


def visible_shapes(node):
    shapes = cmds.listRelatives(node, children=True, shapes=True, type="mesh", fullPath=True) or []
    visible = []
    for raw_shape in shapes:
        try:
            if cmds.getAttr(raw_shape + ".intermediateObject"):
                continue
        except RuntimeError:
            pass
        visible.append(raw_shape)
    return visible


def bounds_for_nodes(nodes):
    bounds = None
    for node in nodes:
        for raw_shape in visible_shapes(node):
            box = cmds.exactWorldBoundingBox(raw_shape)
            if box and len(box) == 6:
                lo = [float(box[0]), float(box[1]), float(box[2])]
                hi = [float(box[3]), float(box[4]), float(box[5])]
                if bounds is None:
                    bounds = {"min": lo, "max": hi}
                else:
                    bounds["min"] = [min(bounds["min"][i], lo[i]) for i in range(3)]
                    bounds["max"] = [max(bounds["max"][i], hi[i]) for i in range(3)]
    return bounds


def object_entry(node):
    parent = None
    parents = cmds.listRelatives(node, parent=True, fullPath=True) or []
    if parents:
        parent = leaf(parents[0])
    matrix = [float(value) for value in (cmds.xform(node, query=True, matrix=True, worldSpace=True) or [])]
    shapes = visible_shapes(node)
    node_kind = cmds.nodeType(node)
    kind = "joint" if node_kind == "joint" else ("mesh" if shapes else "empty")
    entry = {
        "name": leaf(node),
        "type": kind,
        "parent": parent,
        "world_matrix": matrix,
        "bounds": None,
        "rest_bounds": None,
        "mesh": None,
    }
    materials = {}
    if shapes:
        bounds = bounds_for_nodes([node])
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
        entry["rest_bounds"] = bounds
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


def joint_relations(node):
    parents = cmds.listRelatives(node, parent=True, fullPath=True) or []
    if not parents:
        return None, None
    immediate = leaf(parents[0])
    cursor = parents[0]
    while cursor:
        if cmds.nodeType(cursor) == "joint":
            return leaf(cursor), None
        upper = cmds.listRelatives(cursor, parent=True, fullPath=True) or []
        cursor = upper[0] if upper else None
    return None, immediate


def joint_matrices(key):
    result = {}
    for node in cmds.ls(type="joint") or []:
        name = leaf(node)
        parent_joint, parent_object = joint_relations(node)
        matrix = [float(value) for value in (cmds.xform(node, query=True, matrix=True, worldSpace=True) or [])]
        result[name] = {
            "name": name,
            "parent": parent_joint,
            "parent_object": parent_object,
            key: matrix,
        }
    return result


def merge_joints(current, bind):
    joints = []
    for name in sorted(current):
        entry = dict(current[name])
        bind_entry = bind.get(name)
        entry["bind_world_matrix"] = bind_entry["bind_world_matrix"] if bind_entry else current[name]["world_matrix"]
        joints.append(entry)
    return joints


def rounded(value, digits=5):
    return round(float(value), digits)


def collect_skins(clusters):
    transforms = []
    for node in cmds.ls(type="transform") or []:
        if cmds.nodeType(node) == "joint":
            continue
        history = [leaf(item) for item in (cmds.listHistory(node, type="skinCluster") or [])]
        if any(skin in history for skin in clusters):
            transforms.append(leaf(node))
    skins = []
    for skin in sorted(clusters):
        for mesh in sorted(transforms):
            history = [leaf(item) for item in (cmds.listHistory(mesh, type="skinCluster") or [])]
            if skin not in history:
                continue
            shapes = visible_shapes(mesh)
            if not shapes:
                continue
            shape = leaf(shapes[0])
            sid = node_id(shapes[0], shape)
            if sid is None:
                continue
            import _aztek

            influence_order = [leaf(item) for item in (cmds.skinCluster(skin, query=True, inf=True) or [])]
            influences = sorted(influence_order)
            arrays = _aztek.mesh_arrays(sid)
            points = decode_doubles(arrays["points"])
            matrix = [float(value) for value in (cmds.xform(mesh, query=True, matrix=True, worldSpace=True) or [])]
            count = len(points) // 3
            by_position = {}
            rows = set()
            max_influences = 0
            sums = []
            for index in range(count):
                flat = cmds.skinPercent(skin, "%s.vtx[%d]" % (mesh, index), query=True, v=True) or []
                if isinstance(flat, (int, float)):
                    flat = [flat]
                weights = {}
                for slot, value in enumerate(flat):
                    if slot < len(influence_order) and value is not None and float(value) > 1e-6:
                        weights[influence_order[slot]] = rounded(value)
                if not weights:
                    continue
                row = tuple(sorted(weights.items()))
                rows.add(row)
                max_influences = max(max_influences, len(weights))
                sums.append(sum(weights.values()))
                x, y, z = points[index * 3:index * 3 + 3]
                wx = matrix[0] * x + matrix[4] * y + matrix[8] * z + matrix[12]
                wy = matrix[1] * x + matrix[5] * y + matrix[9] * z + matrix[13]
                wz = matrix[2] * x + matrix[6] * y + matrix[10] * z + matrix[14]
                key = (round(wx, 3), round(wy, 3), round(wz, 3))
                record = {"position": [rounded(wx, 4), rounded(wy, 4), rounded(wz, 4)], "weights": {name: weight for name, weight in row}}
                previous = by_position.get(key)
                if previous is None:
                    by_position[key] = record
                elif previous["weights"] != record["weights"]:
                    suffix = 1
                    while (key, suffix) in by_position:
                        suffix += 1
                    by_position[(key, suffix)] = record
            ordered_positions = [
                by_position[key] for key in sorted(by_position, key=lambda item: (item[0], item[1] if len(item) > 1 else 0))
            ]
            unique_rows = [{"weights": {name: weight for name, weight in row}} for row in sorted(rows)]
            skins.append({
                "mesh": mesh,
                "influences": influences,
                "weights": {
                    "influences": influences,
                    "unique_rows": unique_rows,
                    "by_position": ordered_positions,
                    "max_influences": max_influences,
                    "weight_sum_min": rounded(min(sums)) if sums else None,
                    "weight_sum_max": rounded(max(sums)) if sums else None,
                },
            })
    skins.sort(key=lambda item: item["mesh"])
    return skins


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
        is_joint = cmds.nodeType(node) == "joint"
        if not is_joint:
            entry, found = object_entry(name)
            entries.append(entry)
            materials.update(found)
        children = cmds.listRelatives(name, children=True, type="transform", fullPath=True) or []
        for child in sorted(children, key=leaf):
            visit(child)

    for root in sorted(roots):
        visit(root)
    entries.sort(key=lambda item: item["name"])
    current_joints = joint_matrices("world_matrix")
    clusters = [leaf(item) for item in (cmds.ls(type="skinCluster") or [])]
    if clusters:
        for pose in cmds.ls(type="dagPose") or []:
            try:
                cmds.dagPose(pose, restore=True)
            except TypeError:
                cmds.dagPose(pose, r=True)
        for entry in entries:
            if entry["mesh"] is not None:
                entry["rest_bounds"] = bounds_for_nodes([entry["name"]])
        joints = merge_joints(current_joints, joint_matrices("bind_world_matrix"))
        skins = collect_skins(clusters)
    else:
        joints = merge_joints(current_joints, {})
        skins = []
    return {
        "source": "aztek",
        "version": "aztek",
        "units": "centimetres",
        "up_axis": "Z",
        "objects": entries,
        "joints": joints,
        "skins": skins,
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




def build_joint_chain(specs):
    nodes = []
    for name, parent, translate, rotate in specs:
        cmds.select(clear=True)
        made = cmds.joint(n=name)
        node = leaf(made[0] if isinstance(made, (list, tuple)) else made)
        nodes.append(node)
    for (name, parent, translate, rotate), node in zip(specs, nodes):
        if parent is not None:
            cmds.parent(node, parent)
    for (name, parent, translate, rotate), node in zip(specs, nodes):
        set_vec(node, "translate", translate)
        set_vec(node, "rotate", rotate)
    return nodes


def pose_joints(specs):
    for name, rotate in specs:
        set_vec(name, "rotate", rotate)


def assign_material(shape, material_name, base_color, metallic, roughness):
    mat = cmds.shadingNode("standardSurface", asShader=True, n=material_name)
    cmds.setAttr(mat + ".baseColor", base_color[0], base_color[1], base_color[2], type="double3")
    cmds.setAttr(mat + ".metalness", metallic)
    cmds.setAttr(mat + ".specularRoughness", roughness)
    cmds.select(shape)
    cmds.hyperShade(assign=mat)
    return mat


def action_export_skin():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()

    specs = [
        ("SkinRoot", None, [10.0, -40.0, 15.0], [10.0, -15.0, 25.0]),
        ("SkinMid", "SkinRoot", [0.0, 45.0, 12.0], [-20.0, 10.0, 5.0]),
        ("SkinTip", "SkinMid", [10.0, 35.0, 18.0], [15.0, 0.0, -25.0]),
    ]
    joints = build_joint_chain(specs)
    cmds.polyCube(n="SkinBody", w=24.0, h=120.0, d=20.0)
    assign_material("SkinBodyShape", "SkinClay", (0.55, 0.25, 0.65), 0.15, 0.45)
    cmds.select(clear=True)
    cmds.skinCluster(joints[0], joints[1], joints[2], "SkinBody", tsb=False, mi=3, n="SkinCluster")
    cmds.setAttr("SkinCluster.normalizeWeights", 0)
    patterns = [
        [(joints[0], 1.0)],
        [(joints[0], 0.5), (joints[1], 0.5)],
        [(joints[1], 0.5), (joints[2], 0.5)],
        [(joints[2], 1.0)],
    ]
    vertices = int(round(float(cmds.polyEvaluate("SkinBody", vertex=True))))
    for index in range(vertices):
        pattern = patterns[index % len(patterns)]
        cmds.skinPercent("SkinCluster", "SkinBody.vtx[%d]" % index, tv=pattern, zeroRemainingInfluences=True, normalize=True)
    pose_joints([
        ("SkinRoot", [18.0, -10.0, 32.0]),
        ("SkinMid", [10.0, 15.0, -10.0]),
        ("SkinTip", [-15.0, 35.0, 10.0]),
    ])

    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_skin." + ext)
        exports[ext] = cmds.exportGltf(path, "SkinBody", "SkinRoot")
    report = scene_report(["SkinBody", "SkinRoot"])
    report["exports"] = exports
    write_report(report_path, report)


def action_export_skin_multi():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()

    specs = [
        ("MultiRoot", None, [8.0, -30.0, 12.0], [10.0, -15.0, 25.0]),
        ("MultiJ1", "MultiRoot", [0.0, 24.0, 5.0], [-15.0, 8.0, 4.0]),
        ("MultiJ2", "MultiJ1", [12.0, 22.0, 8.0], [12.0, -5.0, 10.0]),
        ("MultiJ3", "MultiJ2", [-8.0, 24.0, 6.0], [-8.0, 12.0, -6.0]),
        ("MultiJ4", "MultiJ3", [10.0, 20.0, 4.0], [14.0, 0.0, 8.0]),
        ("MultiJ5", "MultiJ4", [0.0, 18.0, 10.0], [-10.0, 18.0, 0.0]),
    ]
    joints = build_joint_chain(specs)
    cmds.polyCube(n="MultiBody", w=24.0, h=120.0, d=20.0)
    assign_material("MultiBodyShape", "MultiClay", (0.25, 0.45, 0.7), 0.2, 0.35)
    cmds.select(clear=True)
    cmds.skinCluster(*joints, "MultiBody", tsb=False, mi=6, n="MultiSkin")
    cmds.setAttr("MultiSkin.normalizeWeights", 0)
    patterns = [
        [(joints[0], 0.2), (joints[1], 0.2), (joints[2], 0.2), (joints[3], 0.2), (joints[4], 0.1), (joints[5], 0.1)],
        [(joints[0], 0.5), (joints[1], 0.5)],
        [(joints[2], 0.5), (joints[3], 0.5)],
        [(joints[4], 0.5), (joints[5], 0.5)],
    ]
    vertices = int(round(float(cmds.polyEvaluate("MultiBody", vertex=True))))
    for index in range(vertices):
        pattern = patterns[index % len(patterns)]
        cmds.skinPercent("MultiSkin", "MultiBody.vtx[%d]" % index, tv=pattern, zeroRemainingInfluences=True, normalize=True)
    pose_joints([
        ("MultiRoot", [15.0, -8.0, 30.0]),
        ("MultiJ1", [-5.0, 14.0, 12.0]),
        ("MultiJ2", [20.0, 0.0, 18.0]),
        ("MultiJ3", [-12.0, 22.0, -4.0]),
        ("MultiJ4", [22.0, 6.0, 12.0]),
        ("MultiJ5", [-8.0, 30.0, 8.0]),
    ])

    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_skin_multi." + ext)
        exports[ext] = cmds.exportGltf(path, "MultiBody", "MultiRoot")
    report = scene_report(["MultiBody", "MultiRoot"])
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
    elif action == "export_skin":
        action_export_skin()
    elif action == "export_skin_multi":
        action_export_skin_multi()
    else:
        raise SystemExit("AZTEK_GLTF_ACTION must be import, export, export_geometry, export_skin or export_skin_multi")


main()
