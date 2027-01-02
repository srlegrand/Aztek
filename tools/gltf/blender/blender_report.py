"""Scene manifest helpers shared by the Blender side of the glTF interoperability harness.

Reports use Z-up coordinates in metres. World matrices are 16 floats in column-major order (translation at 12..14),
the same layout Maya/Aztek's xform command returns, so the two sides compare without transposing.

The mesh entries also carry the geometry attributes #2250 round-trips: per UV layer the sorted unique rounded UV pairs,
per colour attribute the sorted unique rounded RGBA values, the sorted unique corner normals, the explicit sharp edge
count and an effective hard edge count derived from the corner normals with the same rule Aztek's importer uses.
"""

import math

import bpy


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def _base_color(inputs):
    socket = inputs["Base Color"]
    if socket.is_linked:
        node = socket.links[0].from_node
        # Blender 5.3's glTF importer multiplies vertex COLOR_0 (Attribute) by baseColorFactor in a MIX node.
        if node.type == "MIX":
            for upstream in node.inputs:
                if upstream.name == "B" and upstream.type == "RGBA" and not upstream.is_linked:
                    return [float(upstream.default_value[0]), float(upstream.default_value[1]), float(upstream.default_value[2]), float(upstream.default_value[3])]
    return list(socket.default_value)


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
            base = _base_color(inputs)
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


def _rounded(values, digits=4):
    return tuple(round(float(value), digits) for value in values)


def _sorted_unique(rows):
    return [list(row) for row in sorted(set(rows))]


def _effective_hard_edges(me, normals):
    """Edges whose adjacent face corners disagree on a normal at either end, or do not have two faces."""
    loops = me.loops
    per_edge = {}
    for poly in me.polygons:
        indices = list(poly.loop_indices)
        for i, li in enumerate(indices):
            lj = indices[(i + 1) % len(indices)]
            la = loops[li]
            lb = loops[lj]
            edge = la.edge_index
            entry = per_edge.setdefault(edge, {})
            entry.setdefault(la.vertex_index, []).append(normals[li])
            entry.setdefault(lb.vertex_index, []).append(normals[lj])
    hard = 0
    for edge in range(len(me.edges)):
        entry = per_edge.get(edge)
        if not entry:
            continue
        if any(len(values) != 2 for values in entry.values()):
            hard += 1
            continue
        differs = False
        for values in entry.values():
            a, b = values
            la = math.sqrt(sum(x * x for x in a))
            lb = math.sqrt(sum(x * x for x in b))
            if la < 1e-12 or lb < 1e-12:
                differs = True
                break
            dot = sum(x * y for x, y in zip(a, b)) / (la * lb)
            if dot < 0.9999:
                differs = True
                break
        if differs:
            hard += 1
    return hard


def _mesh_attributes(me):
    normals = [[float(x) for x in corner.vector] for corner in me.corner_normals]
    uv_layers = [layer.name for layer in me.uv_layers]
    uv_values = []
    for layer in me.uv_layers:
        uv_values.append(_sorted_unique(_rounded(item.uv, 4) for item in layer.data))
    color_attributes = []
    colors = []
    for attr in me.color_attributes:
        values = _sorted_unique(_rounded(item.color, 4) for item in attr.data)
        colors.append(values)
        color_attributes.append({
            "name": attr.name,
            "domain": attr.domain,
            "data_type": attr.data_type,
            "values": values,
        })
    return {
        "uv_layers": uv_layers,
        "uv_values": uv_values,
        "colors": colors,
        "color_attributes": color_attributes,
        "normals": _sorted_unique(_rounded(normal, 4) for normal in normals),
        "hard_edges": _effective_hard_edges(me, normals),
        "sharp_edges": sum(1 for edge in me.edges if edge.use_edge_sharp),
        "custom_normals": bool(me.has_custom_normals),
        "attribute_names": sorted(attr.name for attr in me.attributes),
    }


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
        materials = [mat for mat in me.materials if mat is not None]
        attributes = _mesh_attributes(me)
        entry["bounds"] = bounds
        entry["mesh"] = {
            "name": me.name,
            "vertices": len(me.vertices),
            "polygons": len(me.polygons),
            "triangles": triangles,
            "uv_layers": attributes["uv_layers"],
            "uv_count": max((len(layer.data) for layer in me.uv_layers), default=0),
            "uv_values": attributes["uv_values"],
            "colors": attributes["colors"],
            "color_attributes": attributes["color_attributes"],
            "normals": attributes["normals"],
            "hard_edges": attributes["hard_edges"],
            "sharp_edges": attributes["sharp_edges"],
            "custom_normals": attributes["custom_normals"],
            "attribute_names": attributes["attribute_names"],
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
