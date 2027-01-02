"""Scene manifest helpers shared by the Blender side of the glTF interoperability harness.

Reports use Z-up coordinates in metres. World matrices are 16 floats in column-major order (translation at 12..14),
the same layout Maya/Aztek's xform command returns, so the two sides compare without transposing.

The mesh entries also carry the geometry attributes #2250 round-trips: per UV layer the sorted unique rounded UV pairs,
per colour attribute the sorted unique rounded RGBA values, the sorted unique corner normals, the explicit sharp edge
count and an effective hard edge count derived from the corner normals with the same rule Aztek's importer uses.
Meshes with shape keys add `morph`: each relative shape key in target order with its default weight, local rest-relative
deltas and world bounds when only that key is at 1, so morph deformation and the #2252 blendShape round-trip compare.

Skin scenes add `joints` (bone/joint names, joint parent, current and bind-pose world matrices) and `skins` (armature
mesh bindings with sorted influence names, per-position weights by joint name, unique weight rows and weight sums).
Armature objects are reported as `empty` transforms; bones are reported in `joints` instead of `objects`, so the same
report shape compares against Aztek's transform and joint nodes.

Texture scenes add `base_color_texture` to each material driven by an image texture (image name, size, loaded data,
packed state, wrap extension and interpolation) and a top-level `images` list with every image datablock the scene or
import loaded. That lets the #2253 resource checks verify material texture channels after Blender imports an Aztek
export while keeping Aztek import checks aware that material channel binding is still #2254.
"""

import math

import bpy
from mathutils import Matrix

# Blender bone matrices use Blender bone local axes; multiplying on the right by this quarter turn about X gives the
# glTF joint frame convention Aztek imports (the same frame raw glTF node matrices become after the Y-up to Z-up basis).
_BONE_FRAME_TO_GLTF = Matrix(((1.0, 0.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0), (0.0, -1.0, 0.0, 0.0), (0.0, 0.0, 0.0, 1.0)))


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def _base_color(inputs):
    socket = inputs["Base Color"]
    if socket.is_linked:
        node = socket.links[0].from_node
        # Blender 5.3's glTF importer multiplies COLOR_0 (Attribute) by baseColorFactor in a MIX node, and links an
        # image texture straight into Base Color when the factor is white; the linked socket keeps Blender's 0.8
        # default, so report white for a direct image link.
        if node.type == "MIX":
            for upstream in node.inputs:
                if upstream.name == "B" and upstream.type == "RGBA" and not upstream.is_linked:
                    return [float(upstream.default_value[0]), float(upstream.default_value[1]), float(upstream.default_value[2]), float(upstream.default_value[3])]
        if node.type == "TEX_IMAGE":
            return [1.0, 1.0, 1.0, 1.0]
    return list(socket.default_value)


def _linked_image_node(socket):
    """The image texture node feeding a BSDF input, following a Mix multiply when the importer builds one."""
    if not socket.is_linked:
        return None
    stack = [socket.links[0].from_node]
    seen = set()
    while stack:
        node = stack.pop()
        if node.name in seen:
            continue
        seen.add(node.name)
        if node.type == "TEX_IMAGE" and node.image is not None:
            return node
        if node.type == "MIX":
            for upstream in node.inputs:
                if upstream.is_linked:
                    stack.append(upstream.links[0].from_node)
    return None


def _image_texture_info(node):
    image = node.image
    return {
        "node": node.name,
        "image": image.name,
        "image_size": [int(image.size[0]), int(image.size[1])],
        "image_has_data": bool(image.has_data),
        "image_packed": image.packed_file is not None,
        "extension": node.extension,
        "interpolation": node.interpolation,
        "colorspace": image.colorspace_settings.name,
    }


def _image_info(image):
    return {
        "name": image.name,
        "filepath": image.filepath,
        "size": [int(image.size[0]), int(image.size[1])],
        "source": image.source,
        "has_data": bool(image.has_data),
        "packed": image.packed_file is not None,
    }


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
            texture_node = _linked_image_node(inputs["Base Color"])
            if texture_node is not None:
                info["base_color_texture"] = _image_texture_info(texture_node)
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


def _matrix(mat):
    return [float(mat[r][c]) for c in range(4) for r in range(4)]


def _bounds(points):
    if not points:
        return None
    return {
        "min": [float(min(point[i] for point in points)) for i in range(3)],
        "max": [float(max(point[i] for point in points)) for i in range(3)],
    }


def _evaluated_world_points(obj):
    depsgraph = bpy.context.evaluated_depsgraph_get()
    evaluated = obj.evaluated_get(depsgraph)
    mesh = evaluated.to_mesh()
    try:
        matrix = evaluated.matrix_world
        return [matrix @ vertex.co for vertex in mesh.vertices]
    finally:
        evaluated.to_mesh_clear()


def _weight_summary(mesh_obj, bone_names):
    group_names = {group.index: group.name for group in mesh_obj.vertex_groups}
    by_position = {}
    rows = set()
    max_influences = 0
    sums = []
    for vertex in mesh_obj.data.vertices:
        weights = {}
        for group in vertex.groups:
            name = group_names.get(group.group)
            if name in bone_names and group.weight > 1e-6:
                weights[name] = round(float(group.weight), 5)
        if not weights:
            continue
        row = tuple(sorted(weights.items()))
        rows.add(row)
        max_influences = max(max_influences, len(weights))
        sums.append(sum(weights.values()))
        world = mesh_obj.matrix_world @ vertex.co
        key = tuple(round(float(value), 3) for value in world)
        record = {"position": [round(float(value), 4) for value in world], "weights": {name: weight for name, weight in row}}
        previous = by_position.get(key)
        if previous is None:
            by_position[key] = record
        elif previous["weights"] != record["weights"]:
            # Split vertices at one position with different weights are kept apart by suffixing the key.
            suffix = 1
            while (key, suffix) in by_position:
                suffix += 1
            by_position[(key, suffix)] = record
    ordered_positions = [by_position[key] for key in sorted(by_position, key=lambda item: (item[0], item[1] if len(item) > 1 else 0))]
    unique_rows = [{"weights": {name: weight for name, weight in row}} for row in sorted(rows)]
    return {
        "influences": sorted(bone_names),
        "unique_rows": unique_rows,
        "by_position": ordered_positions,
        "max_influences": max_influences,
        "weight_sum_min": round(min(sums), 5) if sums else None,
        "weight_sum_max": round(max(sums), 5) if sums else None,
    }


def _morph_info(obj, me):
    """Shape keys as glTF morph targets: names, weights, rest-relative local deltas and isolated world bounds."""
    keys = me.shape_keys
    if keys is None:
        return None
    blocks = list(keys.key_blocks)
    if len(blocks) < 2:
        return None
    basis = blocks[0]
    saved = [float(block.value) for block in blocks]
    targets = []
    for block in blocks[1:]:
        deltas = _sorted_unique(
            _rounded((block.data[i].co[j] - basis.data[i].co[j] for j in range(3)), 4)
            for i in range(len(me.vertices))
        )
        for other in blocks[1:]:
            other.value = 0.0
        block.value = 1.0
        bpy.context.view_layer.update()
        bounds = _bounds(_evaluated_world_points(obj))
        targets.append({
            "name": block.name,
            "weight": round(float(saved[blocks.index(block)]), 5),
            "relative_to": block.relative_key.name if block.relative_key is not None else None,
            "slider_min": float(block.slider_min),
            "slider_max": float(block.slider_max),
            "mute": bool(block.mute),
            "deltas": deltas,
            "bounds": bounds,
        })
    for block, value in zip(blocks, saved):
        block.value = value
    bpy.context.view_layer.update()
    return {"targets": targets}


def _object_entry(obj):
    parent = obj.parent.name if obj.parent is not None else None
    if obj.type == "ARMATURE":
        kind = "empty"
    elif obj.type == "EMPTY":
        kind = "empty"
    elif obj.type == "MESH":
        kind = "mesh"
    else:
        kind = obj.type.lower()
    matrix = _matrix(obj.matrix_world)
    entry = {"name": obj.name, "type": kind, "parent": parent, "world_matrix": matrix, "bounds": None, "rest_bounds": None, "mesh": None}
    mats = {}
    if obj.type == "MESH":
        me = obj.data
        rest_points = [obj.matrix_world @ vertex.co for vertex in me.vertices]
        evaluated_points = _evaluated_world_points(obj)
        bounds = _bounds(evaluated_points)
        rest_bounds = _bounds(rest_points)
        triangles = sum(max(0, len(poly.vertices) - 2) for poly in me.polygons)
        materials = [mat for mat in me.materials if mat is not None]
        attributes = _mesh_attributes(me)
        entry["bounds"] = bounds
        entry["rest_bounds"] = rest_bounds
        morph = _morph_info(obj, me)
        if morph is not None:
            entry["morph"] = morph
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


def _armature_data(arm_obj):
    joints = []
    bones = [bone for bone in arm_obj.data.bones]
    bone_names = {bone.name for bone in bones}
    for bone in bones:
        pose_bone = arm_obj.pose.bones.get(bone.name)
        pose_matrix = (arm_obj.matrix_world @ (pose_bone.matrix if pose_bone is not None else bone.matrix_local)) @ _BONE_FRAME_TO_GLTF
        bind_matrix = (arm_obj.matrix_world @ bone.matrix_local) @ _BONE_FRAME_TO_GLTF
        joints.append({
            "name": bone.name,
            "parent": bone.parent.name if bone.parent is not None else None,
            "parent_object": arm_obj.name if bone.parent is None else None,
            "armature": arm_obj.name,
            "world_matrix": _matrix(pose_matrix),
            "bind_world_matrix": _matrix(bind_matrix),
        })
    skins = []
    for obj in bpy.context.scene.objects:
        if obj.type != "MESH":
            continue
        modifiers = [mod for mod in obj.modifiers if mod.type == "ARMATURE" and mod.object == arm_obj]
        if not modifiers:
            continue
        skins.append({
            "mesh": obj.name,
            "armature": arm_obj.name,
            "influences": sorted(bone_names),
            "weights": _weight_summary(obj, bone_names),
        })
    return joints, skins


def scene_report(source, version, units="metres"):
    bpy.context.view_layer.update()
    entries = []
    mats = {}
    joints = []
    skins = []
    armatures = []

    def visit(obj):
        entry, found = _object_entry(obj)
        entries.append(entry)
        mats.update(found)
        if obj.type == "ARMATURE":
            armatures.append(obj.name)
            arm_joints, arm_skins = _armature_data(obj)
            joints.extend(arm_joints)
            skins.extend(arm_skins)
        for child in sorted(obj.children, key=lambda item: item.name):
            visit(child)

    roots = sorted([obj for obj in bpy.context.scene.objects if obj.parent is None], key=lambda item: item.name)
    for root in roots:
        visit(root)
    entries.sort(key=lambda item: item["name"])
    joints.sort(key=lambda item: item["name"])
    skins.sort(key=lambda item: (item["mesh"], item["armature"]))
    return {
        "source": source,
        "version": version,
        "units": units,
        "up_axis": "Z",
        "objects": entries,
        "armatures": sorted(armatures),
        "joints": joints,
        "skins": skins,
        "materials": {name: mats[name] for name in sorted(mats)},
        "images": sorted((_image_info(image) for image in bpy.data.images), key=lambda item: item["name"]),
    }
