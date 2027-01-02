"""Scene manifest helpers shared by the Blender side of the glTF interoperability harness.

Reports use Z-up coordinates in metres. World matrices are 16 floats in column-major order (translation at 12..14),
the same layout Maya/Aztek's xform command returns, so the two sides compare without transposing.
"""

import bpy


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def _material_info(mat):
    info = {"name": mat.name, "type": "principled", "base_color": [1.0, 1.0, 1.0], "opacity": 1.0, "metallic": 0.0, "roughness": 0.5}
    nodes = mat.node_tree.nodes if mat.node_tree is not None else None
    bsdf = None
    if nodes is not None:
        for node in nodes:
            if node.type == "BSDF_PRINCIPLED":
                bsdf = node
                break
    if bsdf is not None:
        inputs = bsdf.inputs
        if "Base Color" in inputs:
            base = list(inputs["Base Color"].default_value)
            if len(base) >= 3:
                info["base_color"] = [float(base[0]), float(base[1]), float(base[2])]
            if len(base) >= 4:
                info["opacity"] = float(base[3])
        if "Alpha" in inputs:
            info["opacity"] = float(inputs["Alpha"].default_value)
        if "Metallic" in inputs:
            info["metallic"] = float(inputs["Metallic"].default_value)
        if "Roughness" in inputs:
            info["roughness"] = float(inputs["Roughness"].default_value)
        return info
    # Materials imported without node trees still carry viewport values.
    diffuse = [float(x) for x in mat.diffuse_color]
    if len(diffuse) >= 3:
        info["base_color"] = diffuse[:3]
    if len(diffuse) >= 4:
        info["opacity"] = diffuse[3]
    info["metallic"] = float(mat.metallic)
    info["roughness"] = float(mat.roughness)
    info["type"] = "viewport"
    return info


def _object_entry(obj):
    parent = obj.parent.name if obj.parent is not None else None
    kind = "empty" if obj.type == "EMPTY" else "mesh" if obj.type == "MESH" else obj.type.lower()
    matrix = [float(obj.matrix_world[r][c]) for c in range(4) for r in range(4)]
    entry = {"name": obj.name, "type": kind, "parent": parent, "world_matrix": matrix, "bounds": None, "mesh": None}
    mats = {}
    if obj.type == "MESH":
        me = obj.data
        world = [obj.matrix_world @ vertex.co for vertex in me.vertices]
        bounds = None
        if world:
            lo = [float(min(point[i] for point in world)) for i in range(3)]
            hi = [float(max(point[i] for point in world)) for i in range(3)]
            bounds = {"min": lo, "max": hi}
        triangles = sum(max(0, len(poly.vertices) - 2) for poly in me.polygons)
        uv_names = [layer.name for layer in me.uv_layers]
        uv_count = max((len(layer.data) for layer in me.uv_layers), default=0)
        materials = [mat for mat in me.materials if mat is not None]
        entry["bounds"] = bounds
        entry["mesh"] = {
            "name": me.name,
            "vertices": len(me.vertices),
            "polygons": len(me.polygons),
            "triangles": triangles,
            "uv_layers": uv_names,
            "uv_count": uv_count,
            "materials": [mat.name for mat in materials],
        }
        for mat in materials:
            mats[mat.name] = _material_info(mat)
    return entry, mats


def scene_report(source, version, units="metres"):
    bpy.context.view_layer.update()
    entries = []
    mats = {}

    def visit(obj):
        entry, found = _object_entry(obj)
        entries.append(entry)
        mats.update(found)
        for child in sorted(obj.children, key=lambda item: item.name):
            visit(child)

    roots = sorted([obj for obj in bpy.context.scene.objects if obj.parent is None], key=lambda item: item.name)
    for root in roots:
        visit(root)
    entries.sort(key=lambda item: item["name"])
    return {
        "source": source,
        "version": version,
        "units": units,
        "up_axis": "Z",
        "objects": entries,
        "materials": {name: mats[name] for name in sorted(mats)},
    }
