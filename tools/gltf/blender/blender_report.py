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


def animation_sample_steps(start, end):
    """Relative integer frame offsets sampled for a take: both ends, quarters and the midpoint."""
    span = max(0, int(round(float(end) - float(start))))
    if span == 0:
        return [0]
    steps = []
    for value in [0, span // 4, span // 2, (3 * span) // 4, span]:
        if value not in steps:
            steps.append(value)
    return steps


def _animation_owners():
    owners = []
    for obj in sorted(bpy.context.scene.objects, key=lambda item: item.name):
        if obj.animation_data is not None:
            owners.append((obj.name, obj.animation_data))
        if obj.type == "MESH" and obj.data.shape_keys is not None and obj.data.shape_keys.animation_data is not None:
            owners.append((obj.name + "ShapeKeys", obj.data.shape_keys.animation_data))
    return owners


def _actions_summary():
    actions = []
    for action in sorted(bpy.data.actions, key=lambda item: item.name):
        curve_count = 0
        paths = set()
        key_count = 0
        for layer in action.layers:
            for strip in layer.strips:
                for bag in strip.channelbags:
                    for curve in bag.fcurves:
                        curve_count += 1
                        paths.add(curve.data_path)
                        key_count += len(curve.keyframe_points)
        actions.append({
            "name": action.name,
            "frame_range": [round(float(action.frame_range[0]), 6), round(float(action.frame_range[1]), 6)],
            "fcurve_count": curve_count,
            "key_count": key_count,
            "paths": sorted(paths),
            "slots": sorted(slot.identifier for slot in action.slots),
        })
    return actions


def _sync_pose():
    bpy.context.view_layer.update()


def animation_report(animation_base=None):
    """Evaluate each NLA track name as a take at deterministic sample frames in the Z-up scene.

    Returns takes with world matrices and bounds for scene objects, joint-frame world matrices for armature
    bones, and shape key weights in target order. Actions and NLA track metadata are included for Blender
    import checks. The scene frame, active actions and rest values are restored before returning.

    When animation_base is given (Blender glTF import reports), the base transforms and morph weights parsed from
    the glTF file replace Blender's current evaluated properties so channels absent from a take use the node's
    static base transform instead of the first imported action's pose.
    """
    scene = bpy.context.scene
    saved_frame = scene.frame_current
    owners = _animation_owners()
    saved_actions = []
    saved_slots = []
    saved_use_nla = []
    for _, data in owners:
        saved_actions.append(data.action)
        saved_slots.append(getattr(data, "action_slot", None))
        saved_use_nla.append(getattr(data, "use_nla", True))
    base_objects = (animation_base or {}).get("objects", {}) if animation_base else {}
    base_morphs = (animation_base or {}).get("morphs", {}) if animation_base else {}
    rest_objects = {}
    rest_shape_keys = {}
    for obj in scene.objects:
        state = {
            "location": tuple(obj.location),
            "rotation_euler": tuple(obj.rotation_euler),
            "rotation_quaternion": tuple(obj.rotation_quaternion),
            "rotation_axis_angle": tuple(obj.rotation_axis_angle),
            "scale": tuple(obj.scale),
            "bones": {
                bone.name: {
                    "location": tuple(bone.location),
                    "rotation_euler": tuple(bone.rotation_euler),
                    "rotation_quaternion": tuple(bone.rotation_quaternion),
                    "scale": tuple(bone.scale),
                }
                for bone in (obj.pose.bones if obj.type == "ARMATURE" else [])
            },
        }
        if animation_base is not None:
            for bone in (obj.pose.bones if obj.type == "ARMATURE" else []):
                state["bones"][bone.name] = {
                    "location": (0.0, 0.0, 0.0),
                    "rotation_euler": (0.0, 0.0, 0.0),
                    "rotation_quaternion": (1.0, 0.0, 0.0, 0.0),
                    "scale": (1.0, 1.0, 1.0),
                }
            base = base_objects.get(obj.name)
            if base is not None:
                state["location"] = base["location"]
                state["rotation_euler"] = base["rotation_euler"]
                state["rotation_quaternion"] = base["rotation_quaternion"]
                state["scale"] = base["scale"]
        rest_objects[obj.name] = state
        if obj.type == "MESH" and obj.data.shape_keys is not None:
            if animation_base is not None and obj.name in base_morphs:
                weights = base_morphs[obj.name]
                values = {}
                blocks = list(obj.data.shape_keys.key_blocks)
                for index, block in enumerate(blocks):
                    values[block.name] = (
                        float(weights[index - 1]) if 0 < index <= len(weights) else float(block.value)
                    )
                rest_shape_keys[obj.name] = values
            else:
                rest_shape_keys[obj.name] = {
                    block.name: float(block.value) for block in obj.data.shape_keys.key_blocks
                }

    def restore_rest():
        for obj in scene.objects:
            state = rest_objects.get(obj.name)
            if state is None:
                continue
            obj.location = state["location"]
            obj.rotation_euler = state["rotation_euler"]
            obj.rotation_quaternion = state["rotation_quaternion"]
            obj.rotation_axis_angle = state["rotation_axis_angle"]
            obj.scale = state["scale"]
            if obj.type == "ARMATURE":
                for name, bone_state in state["bones"].items():
                    bone = obj.pose.bones.get(name)
                    if bone is None:
                        continue
                    bone.location = bone_state["location"]
                    bone.rotation_euler = bone_state["rotation_euler"]
                    bone.rotation_quaternion = bone_state["rotation_quaternion"]
                    bone.scale = bone_state["scale"]
            if obj.type == "MESH" and obj.data.shape_keys is not None:
                values = rest_shape_keys.get(obj.name, {})
                for block in obj.data.shape_keys.key_blocks:
                    if block.name in values:
                        block.value = values[block.name]

    take_names = sorted({track.name for _, data in owners for track in data.nla_tracks if track.strips})
    takes = []
    try:
        for _, data in owners:
            data.action = None
            if hasattr(data, "use_nla"):
                data.use_nla = False
        for take_name in take_names:
            starts = []
            ends = []
            action_starts = []
            assignments = []
            for _, data in owners:
                action = None
                slot = None
                for track in data.nla_tracks:
                    if track.name == take_name and track.strips:
                        strip = track.strips[0]
                        action = strip.action
                        slot = strip.action_slot
                        starts.extend(float(item.frame_start) for item in track.strips)
                        ends.extend(float(item.frame_end) for item in track.strips)
                        action_starts.extend(float(item.action_frame_start) for item in track.strips)
                        break
                assignments.append((action, slot))
            if not starts or not ends:
                continue
            start = min(starts)
            end = max(ends)
            action_start = min(action_starts) if action_starts else start
            steps = animation_sample_steps(start, end)
            restore_rest()
            for index, (_, data) in enumerate(owners):
                action, slot = assignments[index]
                data.action = action
                if action is not None and slot is not None and hasattr(data, "action_slot"):
                    try:
                        data.action_slot = slot
                    except (AttributeError, TypeError, RuntimeError):
                        pass
            _sync_pose()
            samples = []
            for step in steps:
                frame = start + step
                action_frame = action_start + step
                scene.frame_set(int(round(action_frame)) if abs(action_frame - round(action_frame)) < 1e-9 else action_frame)
                _sync_pose()
                objects = {}
                joints = {}
                morph = {}
                for obj in sorted(scene.objects, key=lambda item: item.name):
                    world = _matrix(obj.matrix_world)
                    bounds = None
                    if obj.type == "MESH":
                        bounds = _bounds(_evaluated_world_points(obj))
                    objects[obj.name] = {
                        "type": "empty" if obj.type == "ARMATURE" else ("mesh" if obj.type == "MESH" else "empty"),
                        "world_matrix": world,
                        "bounds": bounds,
                    }
                    if obj.type == "MESH" and obj.data.shape_keys is not None:
                        blocks = list(obj.data.shape_keys.key_blocks)
                        if len(blocks) > 1:
                            morph[obj.name] = {
                                "names": [block.name for block in blocks[1:]],
                                "weights": [round(float(block.value), 6) for block in blocks[1:]],
                            }
                    if obj.type == "ARMATURE":
                        for bone in obj.data.bones:
                            pose_bone = obj.pose.bones.get(bone.name)
                            pose = pose_bone.matrix if pose_bone is not None else bone.matrix_local
                            joint_matrix = (obj.matrix_world @ pose) @ _BONE_FRAME_TO_GLTF
                            joints[bone.name] = {"world_matrix": _matrix(joint_matrix)}
                samples.append({
                    "step": step,
                    "frame": frame,
                    "objects": objects,
                    "joints": joints,
                    "morph": morph,
                })
            takes.append({
                "name": take_name,
                "frame_start": start,
                "frame_end": end,
                "steps": steps,
                "samples": samples,
            })
    finally:
        restore_rest()
        for index, (_, data) in enumerate(owners):
            data.action = saved_actions[index]
            if saved_slots[index] is not None and hasattr(data, "action_slot"):
                try:
                    data.action_slot = saved_slots[index]
                except (AttributeError, TypeError, RuntimeError):
                    pass
            if hasattr(data, "use_nla"):
                data.use_nla = saved_use_nla[index]
        scene.frame_set(saved_frame)
        _sync_pose()
    return {
        "takes": takes,
        "actions": _actions_summary(),
    }


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def _image_texture_info(node):
    image = node.image
    info = {
        "node": node.name,
        "image": image.name,
        "image_size": [int(image.size[0]), int(image.size[1])],
        "image_has_data": bool(image.has_data),
        "image_packed": image.packed_file is not None,
        "extension": node.extension,
        "interpolation": node.interpolation,
        "colorspace": image.colorspace_settings.name,
    }
    vector = node.inputs.get("Vector")
    transform = _vector_chain(vector) if vector is not None else None
    if transform is not None:
        info.update(transform)
    return info


def _vector_chain(socket):
    """Mapping transform and fixed UV map feeding an image texture node, when present."""
    result = {}
    node_result = None
    stack = []
    if socket.is_linked:
        stack.append(socket.links[0].from_node)
    seen = set()
    while stack:
        node = stack.pop(0)
        if node.name in seen:
            continue
        seen.add(node.name)
        if node.type == "MAPPING":
            result["mapping"] = {
                "location": [float(value) for value in node.inputs["Location"].default_value],
                "rotation": [float(value) for value in node.inputs["Rotation"].default_value],
                "scale": [float(value) for value in node.inputs["Scale"].default_value],
            }
            node_result = node
            if node.inputs["Vector"].is_linked:
                stack.append(node.inputs["Vector"].links[0].from_node)
        elif node.type == "UVMAP":
            result["uv_map"] = node.uv_map
        elif node.type not in ("REROUTE",):
            for upstream in node.inputs:
                if upstream.is_linked:
                    stack.append(upstream.links[0].from_node)
    return result if result else None


def _linked_image_node(socket):
    """The image texture node feeding a socket, following multiply/mix/separate/color-space node chains."""
    if not socket.is_linked:
        return None
    stack = [socket.links[0].from_node]
    seen = set()
    while stack:
        node = stack.pop(0)
        if node.name in seen:
            continue
        seen.add(node.name)
        if node.type == "TEX_IMAGE" and node.image is not None:
            return node
        for upstream in node.inputs:
            if upstream.is_linked:
                stack.append(upstream.links[0].from_node)
    return None


def _channel_of_link(socket):
    """The Separate Color channel name feeding a socket, or None."""
    if not socket.is_linked:
        return None
    source = socket.links[0].from_node
    if source.type != "SEPARATE_COLOR":
        return None
    for output in source.outputs:
        if output.is_linked and output.links and output.links[0].to_socket == socket:
            return output.name
    return None


def _trace_rgba(socket, depth=0):
    """Factor, constant and texture behind a colour socket, following glTF importer Mix multiply chains."""
    if depth > 12:
        return {"factor": [1.0, 1.0, 1.0], "texture": None, "constant": None}
    if not socket.is_linked:
        value = [float(channel) for channel in socket.default_value[:3]]
        return {"factor": value, "texture": None, "constant": value}
    source = socket.links[0].from_node
    if source.type == "TEX_IMAGE" and source.image is not None:
        return {"factor": [1.0, 1.0, 1.0], "texture": source, "constant": None}
    if source.type == "RGB":
        value = [float(channel) for channel in source.outputs[0].default_value[:3]]
        return {"factor": value, "texture": None, "constant": value}
    if source.type == "MIX" and source.data_type == "RGBA" and source.blend_type == "MULTIPLY":
        factor_input = source.inputs[0]
        if abs(float(factor_input.default_value) - 1.0) <= 1e-6:
            a, b = source.inputs[6], source.inputs[7]
            if a.is_linked and not b.is_linked:
                inner = _trace_rgba(a, depth + 1)
                factor = [float(channel) for channel in b.default_value[:3]]
                return {
                    "factor": [inner["factor"][i] * factor[i] for i in range(3)],
                    "texture": inner["texture"],
                    "constant": None,
                }
            if b.is_linked and not a.is_linked:
                inner = _trace_rgba(b, depth + 1)
                factor = [float(channel) for channel in a.default_value[:3]]
                return {
                    "factor": [inner["factor"][i] * factor[i] for i in range(3)],
                    "texture": inner["texture"],
                    "constant": None,
                }
    # Fall back to the first linked input for pass-through nodes (separate color, math, etc.).
    for upstream in source.inputs:
        if upstream.is_linked:
            traced = _trace_rgba(upstream, depth + 1)
            traced["texture"] = traced["texture"] or _linked_image_node(socket)
            return traced
    return {"factor": [1.0, 1.0, 1.0], "texture": _linked_image_node(socket), "constant": None}


def _trace_scalar(socket, depth=0):
    """Factor, constant, texture and channel behind a scalar socket."""
    if depth > 16:
        return {"factor": 1.0, "texture": None, "channel": None, "constant": None}
    if not socket.is_linked:
        value = float(socket.default_value)
        return {"factor": value, "texture": None, "channel": None, "constant": value}
    source = socket.links[0].from_node
    if source.type == "TEX_IMAGE" and source.image is not None:
        channel = None
        for output in source.outputs:
            if output.is_linked and output.links and output.links[0].to_socket == socket:
                channel = output.name
                break
        return {"factor": 1.0, "texture": source, "channel": channel, "constant": None}
    if source.type == "SEPARATE_COLOR":
        channel = _channel_of_link(socket)
        traced = _trace_scalar(source.inputs[0], depth + 1) if source.inputs[0].is_linked else {
            "factor": 1.0,
            "texture": None,
            "channel": channel,
            "constant": None,
        }
        traced["channel"] = channel
        return traced
    if source.type == "MATH" and source.operation == "MULTIPLY":
        a, b = source.inputs[0], source.inputs[1]
        if a.is_linked and not b.is_linked:
            inner = _trace_scalar(a, depth + 1)
            factor = float(b.default_value)
            return {
                "factor": inner["factor"] * factor,
                "texture": inner["texture"],
                "channel": inner["channel"],
                "constant": None,
            }
        if b.is_linked and not a.is_linked:
            inner = _trace_scalar(b, depth + 1)
            factor = float(a.default_value)
            return {
                "factor": inner["factor"] * factor,
                "texture": inner["texture"],
                "channel": inner["channel"],
                "constant": None,
            }
    if source.type == "VALUE":
        value = float(source.outputs[0].default_value)
        return {"factor": value, "texture": None, "channel": None, "constant": value}
    for upstream in source.inputs:
        if upstream.is_linked:
            traced = _trace_scalar(upstream, depth + 1)
            traced["texture"] = traced["texture"] or _linked_image_node(socket)
            return traced
    return {"factor": 1.0, "texture": _linked_image_node(socket), "channel": None, "constant": None}


def _trace_normal(socket):
    if not socket.is_linked:
        return None
    source = socket.links[0].from_node
    if source.type != "NORMAL_MAP":
        return None
    image_node = _linked_image_node(source.inputs["Color"])
    result = {
        "strength": float(source.inputs["Strength"].default_value),
    }
    if source.uv_map:
        result["uv_map"] = source.uv_map
    if image_node is not None:
        result["texture"] = _image_texture_info(image_node)
    return result


def _trace_alpha(socket):
    """Alpha mode, factor, cutoff and texture behind the Principled Alpha socket."""
    if not socket.is_linked:
        value = float(socket.default_value)
        return {
            "mode": "OPAQUE" if value >= 0.999 else "BLEND",
            "factor": value,
            "cutoff": None,
            "texture": None,
        }
    factor = 1.0
    cutoff = None
    mode = "BLEND"
    stack = [socket]
    seen = set()
    while stack:
        current = stack.pop(0)
        if not current.is_linked:
            break
        source = current.links[0].from_node
        if source.name in seen:
            break
        seen.add(source.name)
        if source.type == "TEX_IMAGE":
            return {
                "mode": mode,
                "factor": factor,
                "cutoff": cutoff,
                "texture": _image_texture_info(source) if source.image is not None else None,
            }
        if source.type == "SEPARATE_COLOR":
            stack.insert(0, source.inputs[0])
            continue
        if source.type == "MATH" and source.operation == "SUBTRACT":
            a, b = source.inputs[0], source.inputs[1]
            if not a.is_linked and abs(float(a.default_value) - 1.0) <= 1e-6 and b.is_linked:
                inner_source = b.links[0].from_node
                if inner_source.type == "MATH" and inner_source.operation == "LESS_THAN":
                    clip_a, clip_b = inner_source.inputs[0], inner_source.inputs[1]
                    if not clip_b.is_linked:
                        cutoff = float(clip_b.default_value)
                        mode = "MASK"
                        stack.insert(0, clip_a)
                        continue
                    if not clip_a.is_linked:
                        cutoff = float(clip_a.default_value)
                        mode = "MASK"
                        stack.insert(0, clip_b)
                        continue
            stack.insert(0, b if not a.is_linked else a)
            continue
        if source.type == "MATH" and source.operation == "MULTIPLY":
            a, b = source.inputs[0], source.inputs[1]
            if a.is_linked and not b.is_linked:
                factor *= float(b.default_value)
                stack.insert(0, a)
                continue
            if b.is_linked and not a.is_linked:
                factor *= float(a.default_value)
                stack.insert(0, b)
                continue
        linked = [upstream for upstream in source.inputs if upstream.is_linked]
        if not linked:
            break
        stack.insert(0, linked[0])
    texture_node = _linked_image_node(socket)
    return {
        "mode": mode,
        "factor": factor,
        "cutoff": cutoff,
        "texture": _image_texture_info(texture_node) if texture_node is not None else None,
    }


def _trace_occlusion(tree):
    for node in tree.nodes:
        if node.type != "GROUP" or node.node_tree is None:
            continue
        if node.node_tree.name not in ("glTF Material Output", "glTF Settings"):
            continue
        occlusion = node.inputs.get("Occlusion")
        if occlusion is None or not occlusion.is_linked:
            continue
        strength = 1.0
        stack = [occlusion]
        seen = set()
        image_node = None
        while stack:
            current = stack.pop(0)
            if not current.is_linked:
                continue
            source = current.links[0].from_node
            if source.name in seen:
                continue
            seen.add(source.name)
            if source.type == "MIX" and source.data_type == "RGBA" and source.blend_type == "MIX":
                a, b = source.inputs[6], source.inputs[7]
                factor = float(source.inputs[0].default_value)
                a_white = not a.is_linked and all(abs(float(c) - 1.0) <= 1e-6 for c in a.default_value[:3])
                b_white = not b.is_linked and all(abs(float(c) - 1.0) <= 1e-6 for c in b.default_value[:3])
                if a_white and b.is_linked:
                    strength = factor
                    stack.insert(0, b)
                    continue
                if b_white and a.is_linked:
                    strength = 1.0 - factor
                    stack.insert(0, a)
                    continue
            if source.type == "TEX_IMAGE" and source.image is not None:
                image_node = source
                break
            for upstream in source.inputs:
                if upstream.is_linked:
                    stack.append(upstream)
        if image_node is None:
            image_node = _linked_image_node(occlusion)
        if image_node is None:
            continue
        result = {"strength": strength, "texture": _image_texture_info(image_node)}
        return result
    return None


def _trace_anisotropy_rotation(socket):
    """Anisotropy rotation as a Blender fraction of a turn plus its glTF radians when linked."""
    if not socket.is_linked:
        value = float(socket.default_value)
        return {"fraction": value, "radians": value * 2.0 * math.pi}
    # The importer builds: ADD(rotation, link) -> DIVIDE(2*pi) -> Anisotropic Rotation.
    stack = [socket]
    seen = set()
    radians = None
    while stack:
        current = stack.pop(0)
        if not current.is_linked:
            continue
        source = current.links[0].from_node
        if source.name in seen:
            continue
        seen.add(source.name)
        if source.type == "MATH" and source.operation == "DIVIDE":
            divisor = source.inputs[1]
            if not divisor.is_linked and abs(float(divisor.default_value) - 2.0 * math.pi) <= 1e-4:
                stack.insert(0, source.inputs[0])
                continue
        if source.type == "MATH" and source.operation == "ADD":
            a, b = source.inputs[0], source.inputs[1]
            if a.is_linked and not b.is_linked:
                radians = float(b.default_value)
                break
            if b.is_linked and not a.is_linked:
                radians = float(a.default_value)
                break
        for upstream in source.inputs:
            if upstream.is_linked:
                stack.append(upstream)
    if radians is None:
        return {"fraction": float(socket.default_value), "radians": None}
    return {"fraction": radians / (2.0 * math.pi), "radians": radians}


def _scalar_info(socket, scale=1.0):
    traced = _trace_scalar(socket)
    info = {"factor": traced["factor"] * scale}
    if traced["constant"] is not None:
        info["constant"] = traced["constant"] * scale
    if traced["channel"]:
        info["channel"] = traced["channel"]
    if traced["texture"] is not None:
        info["texture"] = _image_texture_info(traced["texture"])
    return info


def _color_info(socket):
    traced = _trace_rgba(socket)
    info = {"factor": traced["factor"]}
    if traced["constant"] is not None:
        info["constant"] = traced["constant"]
    if traced["texture"] is not None:
        info["texture"] = _image_texture_info(traced["texture"])
    return info


def _material_info(mat):
    info = {
        "name": mat.name,
        "type": "principled",
        "base_color": [1.0, 1.0, 1.0],
        "opacity": 1.0,
        "metallic": 0.0,
        "roughness": 0.5,
        "double_sided": not bool(mat.use_backface_culling),
    }
    nodes = mat.node_tree.nodes if mat.node_tree is not None else None
    tree = mat.node_tree
    bsdf = None
    if nodes is not None:
        for node in nodes:
            if node.type == "BSDF_PRINCIPLED":
                bsdf = node
                break
    if bsdf is not None:
        inputs = bsdf.inputs
        color = _color_info(inputs["Base Color"])
        info["base_color"] = color["factor"]
        info["base_color_info"] = color
        if "texture" in color:
            info["base_color_texture"] = color["texture"]
        alpha = _trace_alpha(inputs["Alpha"])
        info["alpha"] = alpha
        info["opacity"] = alpha["factor"]
        metallic = _scalar_info(inputs["Metallic"])
        roughness = _scalar_info(inputs["Roughness"])
        info["metallic"] = metallic["factor"]
        info["roughness"] = roughness["factor"]
        info["metallic_info"] = metallic
        info["roughness_info"] = roughness
        normal = _trace_normal(inputs["Normal"])
        if normal is not None:
            info["normal"] = normal
        emission_color = _color_info(inputs["Emission Color"])
        emission_strength = float(inputs["Emission Strength"].default_value)
        if abs(emission_strength) > 1e-9 or emission_color.get("texture") is not None:
            info["emissive"] = {
                "factor": emission_color["factor"],
                "strength": emission_strength,
                "texture": emission_color.get("texture"),
            }
        occlusion = _trace_occlusion(tree)
        if occlusion is not None:
            info["occlusion"] = occlusion
        extensions = {}
        clearcoat = _scalar_info(inputs["Coat Weight"])
        coat_roughness = _scalar_info(inputs["Coat Roughness"])
        coat_normal = _trace_normal(inputs["Coat Normal"])
        if clearcoat["factor"] != 0.0 or "texture" in clearcoat or "texture" in coat_roughness or coat_normal is not None:
            clearcoat_entry = {"factor": clearcoat["factor"], "roughness": coat_roughness["factor"]}
            if "texture" in clearcoat:
                clearcoat_entry["texture"] = clearcoat["texture"]
            if "texture" in coat_roughness:
                clearcoat_entry["roughness_texture"] = coat_roughness["texture"]
            if coat_normal is not None:
                clearcoat_entry["normal"] = coat_normal
            extensions["clearcoat"] = clearcoat_entry
        transmission = _scalar_info(inputs["Transmission Weight"])
        if transmission["factor"] != 0.0 or "texture" in transmission:
            extensions["transmission"] = transmission
        info["ior"] = float(inputs["IOR"].default_value)
        specular = _scalar_info(inputs["Specular IOR Level"])
        specular_color = _color_info(inputs["Specular Tint"])
        if abs(specular["factor"] - 0.5) > 1e-6 or "texture" in specular or any(
            abs(value - 1.0) > 1e-6 for value in specular_color["factor"]
        ) or "texture" in specular_color:
            extensions["specular"] = {
                "ior_level": specular["factor"],
                "factor": specular["factor"] * 2.0,
                "color_factor": specular_color["factor"],
            }
            if "texture" in specular:
                extensions["specular"]["texture"] = specular["texture"]
            if "texture" in specular_color:
                extensions["specular"]["color_texture"] = specular_color["texture"]
        sheen_weight = float(inputs["Sheen Weight"].default_value)
        sheen_tint = _color_info(inputs["Sheen Tint"])
        sheen_roughness = _scalar_info(inputs["Sheen Roughness"])
        if sheen_weight != 0.0 or "texture" in sheen_tint or "texture" in sheen_roughness:
            sheen_entry = {
                "weight": sheen_weight,
                "color_factor": sheen_tint["factor"],
                "roughness": sheen_roughness["factor"],
            }
            if "texture" in sheen_tint:
                sheen_entry["color_texture"] = sheen_tint["texture"]
            if "texture" in sheen_roughness:
                sheen_entry["roughness_texture"] = sheen_roughness["texture"]
            extensions["sheen"] = sheen_entry
        anisotropy = _scalar_info(inputs["Anisotropic"])
        anisotropic_rotation = _trace_anisotropy_rotation(inputs["Anisotropic Rotation"])
        if anisotropy["factor"] != 0.0 or "texture" in anisotropy or abs(anisotropic_rotation["fraction"]) > 1e-9:
            entry = {
                "strength": anisotropy["factor"],
                "rotation": anisotropic_rotation["fraction"],
                "rotation_radians": anisotropic_rotation["radians"],
            }
            if "texture" in anisotropy:
                entry["texture"] = anisotropy["texture"]
            linked_tangent = inputs["Tangent"].is_linked if "Tangent" in inputs else False
            entry["tangent_linked"] = bool(linked_tangent)
            extensions["anisotropy"] = entry
        if extensions:
            info["extensions"] = extensions
        return info
    # Unlit glTF materials import as an Emission node with a Light Path mix, and the Background-node authoring
    # form uses a Background node; both carry the base colour factor and texture on the colour socket.
    unlit_socket = None
    if nodes is not None:
        for node in nodes:
            if node.type == "EMISSION":
                unlit_socket = node.inputs["Color"]
                break
        if unlit_socket is None:
            for node in nodes:
                if node.type == "BACKGROUND":
                    unlit_socket = node.inputs["Color"]
                    break
    if unlit_socket is not None:
        color = _color_info(unlit_socket)
        info["type"] = "unlit"
        info["unlit"] = True
        info["base_color"] = color["factor"]
        info["base_color_info"] = color
        if "texture" in color:
            info["base_color_texture"] = color["texture"]
        info["opacity"] = 1.0
        info["metallic"] = 0.0
        info["roughness"] = 0.5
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


def _image_info(image):
    return {
        "name": image.name,
        "filepath": image.filepath,
        "size": [int(image.size[0]), int(image.size[1])],
        "source": image.source,
        "has_data": bool(image.has_data),
        "packed": image.packed_file is not None,
    }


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


def _custom_property_value(value):
    if isinstance(value, bpy.types.ID):
        return None
    if isinstance(value, bool):
        return bool(value)
    if isinstance(value, (int, float, str)):
        return value
    if isinstance(value, (list, tuple)):
        items = [_custom_property_value(item) for item in value]
        return [item for item in items if item is not None]
    if hasattr(value, "to_list"):
        return _custom_property_value(value.to_list())
    if hasattr(value, "to_dict"):
        return _custom_property_value(value.to_dict())
    return str(value)


def _custom_properties(block):
    props = {}
    if block is None:
        return None
    for key in block.keys():
        if key.startswith("_") or key.startswith("gltf2_") or key == "blender_object_data":
            continue
        value = _custom_property_value(block[key])
        if value is not None:
            props[key] = value
    return props or None


def _forward_vector(obj):
    m = obj.matrix_world
    direction = [-float(m[0][2]), -float(m[1][2]), -float(m[2][2])]
    length = math.sqrt(sum(value * value for value in direction))
    if length < 1e-12:
        return [0.0, 0.0, -1.0]
    return [value / length for value in direction]


def _camera_info(obj):
    data = obj.data
    kind = "orthographic" if data.type == "ORTHO" else "perspective"
    info = {
        "name": data.name,
        "type": kind,
        "lens": float(data.lens),
        "lens_unit": data.lens_unit,
        "sensor_fit": data.sensor_fit,
        "sensor_width": float(data.sensor_width),
        "sensor_height": float(data.sensor_height),
        "angle_x": float(data.angle_x),
        "angle_y": float(data.angle_y),
        "clip_start": float(data.clip_start),
        "clip_end": float(data.clip_end),
        "infinite_far": bool(data.clip_end >= 1e11),
        "forward": _forward_vector(obj),
        "extras": _custom_properties(data),
    }
    if data.type == "ORTHO":
        info["ortho_scale"] = float(data.ortho_scale)
    return info


def _light_info(obj):
    data = obj.data
    gltf_type = {"SUN": "directional", "POINT": "point", "SPOT": "spot"}.get(data.type, data.type.lower())
    info = {
        "name": data.name,
        "type": gltf_type,
        "blender_type": data.type,
        "color": [float(channel) for channel in data.color],
        "energy": float(data.energy),
        "exposure": float(data.exposure),
        "normalize": bool(data.normalize),
        "use_custom_distance": bool(data.use_custom_distance),
        "cutoff_distance": float(data.cutoff_distance),
        "range": float(data.cutoff_distance) if data.use_custom_distance else None,
        "forward": _forward_vector(obj),
        "extras": _custom_properties(data),
    }
    if data.type == "SPOT":
        outer = float(data.spot_size) * 0.5
        info["spot_size"] = float(data.spot_size)
        info["spot_blend"] = float(data.spot_blend)
        info["spot_outer_angle"] = outer
        info["spot_inner_angle"] = outer * (1.0 - float(data.spot_blend))
    return info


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
    entry["extras"] = _custom_properties(obj)
    entry["visibility"] = bool(not obj.hide_viewport and not obj.hide_render)
    entry["camera"] = _camera_info(obj) if obj.type == "CAMERA" else None
    entry["light"] = _light_info(obj) if obj.type == "LIGHT" else None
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


def scene_report(source, version, units="metres", animation_base=None):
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
        "animations": animation_report(animation_base),
    }
