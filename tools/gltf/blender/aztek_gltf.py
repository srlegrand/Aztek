"""Aztek batch script for the glTF interoperability harness.

Set AZTEK_GLTF_ACTION to "import", "export", "export_geometry", "export_skin", "export_skin_multi", "export_morph",
"export_morph_in_between", "export_morph_sparse", "export_morph_node_weights", "export_textures",
"export_materials", "export_animation_takes", "export_animation_modes", "export_animation_morph",
"export_animation_range_cycle", "export_animation_clips", "export_scene", "export_scene_selection",
"export_scene_metadata", "export_static_matrix", "export_static_matrix_quantized", "export_skin_quantized",
"export_morph_quantized", "export_quantize_uv_fallback", "export_quantize_animation", "export_quantize_zup",
"export_quantize_no_mesh", "export_webp_textures", "export_webp_fixture",
"export_compressed_optional" and run through `aztek --batch --script`:
  import:               AZTEK_GLTF_INPUT, AZTEK_GLTF_REPORT
  export:               AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_geometry:      AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR
  export_skin:          AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_skin_multi:    AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_morph:               AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_morph_in_between:    AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_morph_sparse:        AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR
  export_morph_node_weights:  AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR
  export_textures:            AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_TEXTURE_DIR
  export_materials:           AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, AZTEK_GLTF_MATERIAL_FIXTURE,
                              optional AZTEK_GLTF_FIXTURE_DIR
  export_animation_takes:     AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR
  export_animation_modes:     AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR
  export_animation_morph:     AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR
  export_animation_range_cycle: AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR
  export_animation_clips:     AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_scene:               AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_scene_selection:     AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_scene_metadata:      AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR
  export_static_matrix:       AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_STATIC_MATRIX_FIXTURE
  export_static_matrix_quantized: AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_STATIC_MATRIX_FIXTURE
  export_skin_quantized:      AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_morph_quantized:     AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_quantize_uv_fallback: AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_quantize_animation:  AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_quantize_zup:        AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_quantize_no_mesh:    AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT
  export_webp_textures:       AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR
  export_webp_fixture:        AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR
  export_compressed_optional: AZTEK_GLTF_OUTDIR, AZTEK_GLTF_REPORT, optional AZTEK_GLTF_FIXTURE_DIR

Reports use Z-up coordinates in centimetres. World matrices are 16 floats in column-major order (translation at 12..14),
the same layout Blender's scene manifest uses after conversion to metres. Mesh entries include the geometry attributes
#2250 covers: UV values per layer, colour sets, corner normals and hard edge count. Skin scenes add `joints` and `skins`
with current and bind-pose world matrices, influence names, per-rest-position weights, unique weight rows and weight
sums, plus current and bind-pose bounds for skinned meshes. Morph scenes add `morph` with the blendShape nodes and
their targets (name, index, effective weight including envelope), local rest-relative deltas and isolated world bounds,
plus rest bounds with all targets at zero. Resource reports list every file node with its file path, bytes hash,
existence, colorSpace, uvSet, connected place2dTexture placement attributes and the file node's own placement
attributes (#2253). Material reports add the #2254 graph attributes and channel source chains (multiplyDivide
factors, file/place2dTexture/uvSet, reverse opacity, bump2d normal, extension attributes and file textures) and the
shape doubleSided flag.
"""

import array
import hashlib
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


def scalar_attr(node, attr, default=None):
    try:
        value = cmds.getAttr(node + "." + attr)
    except (RuntimeError, TypeError):
        return default
    while isinstance(value, (list, tuple)) and len(value) == 1 and isinstance(value[0], (list, tuple)):
        value = value[0]
    if isinstance(value, (list, tuple)):
        if not value:
            return default
        value = value[0]
    return value


def pair_attr(node, attr, default):
    try:
        value = cmds.getAttr(node + "." + attr)
    except (RuntimeError, TypeError):
        return list(default)
    while isinstance(value, (list, tuple)) and len(value) == 1 and isinstance(value[0], (list, tuple)):
        value = value[0]
    if isinstance(value, (list, tuple)) and len(value) >= 2:
        return [float(value[0]), float(value[1])]
    return list(default)


def bool_attr(node, attr, default):
    value = scalar_attr(node, attr, None)
    if value is None:
        return bool(default)
    return bool(value)


def float_attr(node, attr, default):
    value = scalar_attr(node, attr, None)
    if value is None:
        return float(default)
    try:
        return float(value)
    except (TypeError, ValueError):
        return float(default)


def string_attr(node, attr, default=""):
    value = scalar_attr(node, attr, None)
    if value is None:
        return default
    return str(value)


def optional_float_attr(node, attr):
    value = scalar_attr(node, attr, None)
    if value is None:
        return None
    try:
        return float(value)
    except (TypeError, ValueError):
        return None


def json_attr(node, attr):
    text = string_attr(node, attr, "")
    if not text:
        return None
    try:
        return json.loads(text)
    except ValueError:
        return text


def forward_from_matrix(matrix):
    direction = [-float(matrix[8]), -float(matrix[9]), -float(matrix[10])]
    length = (direction[0] ** 2 + direction[1] ** 2 + direction[2] ** 2) ** 0.5
    if length < 1e-12:
        return [0.0, 0.0, -1.0]
    return [value / length for value in direction]


def all_shapes(node):
    shapes = cmds.listRelatives(node, children=True, shapes=True, fullPath=True) or []
    result = []
    for raw_shape in shapes:
        try:
            if cmds.getAttr(raw_shape + ".intermediateObject"):
                continue
        except (RuntimeError, TypeError):
            pass
        result.append(raw_shape)
    return result


def camera_info(node, shape, matrix):
    orthographic = bool_attr(shape, "orthographic", False)
    hfa = float_attr(shape, "horizontalFilmAperture", 1.41732)
    vfa = float_attr(shape, "verticalFilmAperture", 0.94488)
    near = float_attr(shape, "nearClipPlane", 0.1)
    far = float_attr(shape, "farClipPlane", 10000.0)
    infinite = bool_attr(shape, "gltfFarClipInfinite", False)
    return {
        "name": string_attr(shape, "gltfCameraName", leaf(node)),
        "type": "orthographic" if orthographic else "perspective",
        "orthographic": orthographic,
        "lens": float_attr(shape, "focalLength", 35.0),
        "horizontal_film_aperture": hfa,
        "vertical_film_aperture": vfa,
        "aspect": hfa / vfa if vfa else 1.5,
        "near_clip": near,
        "far_clip": None if infinite else far,
        "far_infinite": infinite,
        "orthographic_width": float_attr(shape, "orthographicWidth", 30.0),
        "film_fit": float_attr(shape, "filmFit", 1.0),
        "forward": forward_from_matrix(matrix),
        "extras": json_attr(shape, "gltfCameraExtras"),
    }


LIGHT_TYPES = {
    "directionalLight": "directional",
    "pointLight": "point",
    "spotLight": "spot",
}


def light_info(node, shape, matrix):
    shape_type = cmds.nodeType(shape)
    color = attr_values(shape, "color") or [1.0, 1.0, 1.0]
    info = {
        "name": string_attr(shape, "gltfLightName", leaf(node)),
        "type": LIGHT_TYPES.get(shape_type, shape_type),
        "shape_type": shape_type,
        "color": color[:3],
        "intensity": float_attr(shape, "intensity", 1.0),
        "decay_rate": float_attr(shape, "decayRate", 0.0),
        "range": optional_float_attr(shape, "gltfLightRange"),
        "forward": forward_from_matrix(matrix),
        "extras": json_attr(shape, "gltfLightExtras"),
    }
    if shape_type == "spotLight":
        info["cone_angle_deg"] = float_attr(shape, "coneAngle", 40.0)
        info["penumbra_angle_deg"] = float_attr(shape, "penumbraAngle", 0.0)
    return info


def connection_sources(node, attr):
    try:
        found = cmds.listConnections(node + "." + attr, source=True, destination=False) or []
    except (RuntimeError, TypeError):
        found = []
    if isinstance(found, str):
        found = [found]
    return [leaf(item) for item in found]


def image_file_info(path):
    exists = bool(path) and os.path.isfile(path)
    return {
        "file_texture_name": path,
        "file_name": os.path.basename(path) if path else "",
        "extension": os.path.splitext(path)[1].lower() if path else "",
        "exists": exists,
        "size": os.path.getsize(path) if exists else None,
        "sha256": hashlib.sha256(open(path, "rb").read()).hexdigest() if exists else None,
    }


def placement_info(node):
    return {
        "wrapU": bool_attr(node, "wrapU", True),
        "wrapV": bool_attr(node, "wrapV", True),
        "mirrorU": bool_attr(node, "mirrorU", False),
        "mirrorV": bool_attr(node, "mirrorV", False),
        "repeatUV": pair_attr(node, "repeatUV", [1.0, 1.0]),
        "offset": pair_attr(node, "offset", [0.0, 0.0]),
        "rotateUV": float_attr(node, "rotateUV", 0.0),
    }


def node_plug_sources(node, attr):
    """Source plug strings feeding node.attr, resolved to node names and output attributes."""
    full = node + "." + attr
    if not cmds.objExists(full):
        return []
    try:
        found = cmds.listConnections(full, source=True, destination=False, plugs=True) or []
    except (RuntimeError, TypeError):
        try:
            found = cmds.listConnections(full, source=True, destination=False) or []
        except (RuntimeError, TypeError):
            found = []
    if isinstance(found, str):
        found = [found]
    result = []
    for item in found:
        text = str(item)
        if "." in text:
            source_node, source_attr = text.rsplit(".", 1)
        else:
            source_node, source_attr = text, ""
        result.append((leaf(source_node), source_attr))
    return result


def attr_entry(node, attr):
    full = node + "." + attr
    if not cmds.objExists(full):
        return None
    try:
        value = cmds.getAttr(full)
    except (RuntimeError, TypeError):
        return None
    while isinstance(value, (list, tuple)) and len(value) == 1 and isinstance(value[0], (list, tuple)):
        value = value[0]
    if isinstance(value, str):
        return value
    if isinstance(value, bool):
        return value
    if isinstance(value, (list, tuple)):
        try:
            return [float(item) for item in value]
        except (TypeError, ValueError):
            return [str(item) for item in value]
    try:
        return float(value)
    except (TypeError, ValueError):
        return str(value)


def file_description(node):
    raw = node
    if not cmds.objExists(raw):
        matches = cmds.ls(raw) or []
        if not matches:
            return {"type": "unknown", "name": leaf(raw)}
        raw = matches[0]
    path = string_attr(raw, "fileTextureName", "")
    entry = {"type": "file", "name": leaf(raw), "color_space": string_attr(raw, "colorSpace", "")}
    entry.update(image_file_info(path))
    entry["uv_set"] = string_attr(raw, "uvSet", "")
    entry["file_placement"] = placement_info(raw)
    places = []
    for connection in connection_sources(raw, "uvCoord"):
        try:
            if cmds.nodeType(connection) != "place2dTexture":
                continue
        except RuntimeError:
            continue
        place = {"name": leaf(connection)}
        place.update(placement_info(connection))
        places.append(place)
    entry["place_nodes"] = places
    return entry


def describe_source(node_name, source_attr, depth=0):
    raw = node_name
    if not cmds.objExists(raw):
        matches = cmds.ls(raw) or []
        if not matches:
            return {"type": "unknown", "name": leaf(raw), "output": source_attr}
        raw = matches[0]
    try:
        node_type = cmds.nodeType(raw)
    except RuntimeError:
        return {"type": "unknown", "name": leaf(raw), "output": source_attr}
    if node_type == "file":
        return file_description(raw)
    entry = {"type": node_type, "name": leaf(raw), "output": source_attr}
    if node_type == "multiplyDivide":
        entry["operation"] = attr_entry(raw, "operation")
        entry["input2"] = attr_entry(raw, "input2")
        for candidate in ("input1", "input1X", "input1Y", "input1Z"):
            sources = node_plug_sources(raw, candidate)
            if sources:
                entry["input1"] = describe_source(sources[0][0], sources[0][1], depth + 1)
                break
    elif node_type in ("reverse", "bump2d", "place2dTexture"):
        if node_type == "reverse":
            for candidate in ("input", "inputX", "inputY", "inputZ"):
                sources = node_plug_sources(raw, candidate)
                if sources:
                    entry["input"] = describe_source(sources[0][0], sources[0][1], depth + 1)
                    break
        elif node_type == "bump2d":
            entry["bump_interp"] = attr_entry(raw, "bumpInterp")
            entry["bump_depth"] = attr_entry(raw, "bumpDepth")
            for candidate in ("bumpValue", "bumpValueX", "bumpValueY"):
                sources = node_plug_sources(raw, candidate)
                if sources:
                    entry["bump_value"] = describe_source(sources[0][0], sources[0][1], depth + 1)
                    break
        else:
            entry.update(placement_info(raw))
    elif depth < 6:
        for candidate in ("input", "input1", "input1X", "input1Y", "input1Z", "in", "color"):
            sources = node_plug_sources(raw, candidate)
            if sources:
                entry["input"] = describe_source(sources[0][0], sources[0][1], depth + 1)
                break
    return entry


def channel_source(name, attr):
    sources = node_plug_sources(name, attr)
    if not sources:
        return None
    return describe_source(sources[0][0], sources[0][1])


MATERIAL_ATTRS = [
    "baseColor", "metalness", "specularRoughness", "opacity", "normalCamera", "emission", "emissionColor",
    "gltfEmissiveStrength", "occlusion", "gltfOcclusionStrength", "gltfOcclusionStrength", "gltfAlphaMode",
    "gltfAlphaCutoff", "coat", "coatRoughness", "coatNormal", "transmission", "specularIOR", "specular",
    "specularColor", "sheen", "sheenColor", "sheenRoughness", "specularAnisotropy", "specularRotation",
    "outColor", "outTransparency", "color", "transparency", "incandescence",
]


def material_graph(name):
    attributes = {}
    channels = {}
    for attr in MATERIAL_ATTRS:
        value = attr_entry(name, attr)
        if value is not None:
            attributes[attr] = value
        source = channel_source(name, attr)
        if source is not None:
            channels[attr] = source
    return {"attributes": attributes, "channels": channels}


def resource_report():
    files = cmds.ls(type="file") or []
    if isinstance(files, str):
        files = [files]
    entries = []
    for raw in sorted(files, key=leaf):
        name = leaf(raw)
        path = string_attr(raw, "fileTextureName", "")
        entry = {"name": name, "type": cmds.nodeType(raw)}
        entry.update(image_file_info(path))
        entry["color_space"] = string_attr(raw, "colorSpace", "")
        entry["uv_set"] = string_attr(raw, "uvSet", "")
        entry["file_placement"] = placement_info(raw)
        places = []
        for connection in connection_sources(raw, "uvCoord"):
            try:
                if cmds.nodeType(connection) != "place2dTexture":
                    continue
            except RuntimeError:
                continue
            place = {"name": leaf(connection)}
            place.update(placement_info(connection))
            places.append(place)
        entry["place_nodes"] = places
        entries.append(entry)
    return {"file_count": len(entries), "files": entries}


def channel_output_index(channel):
    output = str(channel.get("output", "") or "")
    if output.endswith("X"):
        return 0
    if output.endswith("Y"):
        return 1
    if output.endswith("Z"):
        return 2
    return None


def color_factor_from_graph(graph, attr, fallback):
    channel = graph["channels"].get(attr)
    if channel is None:
        return fallback
    if channel.get("type") == "file":
        return [1.0, 1.0, 1.0]
    if channel.get("type") == "multiplyDivide":
        vec = channel.get("input2")
        if isinstance(vec, list) and len(vec) >= 3:
            return [float(vec[0]), float(vec[1]), float(vec[2])]
        if isinstance(vec, (int, float)):
            return [float(vec)] * 3
    return fallback


def scalar_factor_from_graph(graph, attr, fallback, component=None):
    channel = graph["channels"].get(attr)
    if channel is None:
        return fallback
    if channel.get("type") in ("file", "reverse"):
        return 1.0
    if channel.get("type") == "multiplyDivide":
        vec = channel.get("input2")
        index = component if component is not None else channel_output_index(channel)
        if isinstance(vec, list) and vec:
            if index is not None and index < len(vec):
                return float(vec[index])
            return float(vec[0])
        if isinstance(vec, (int, float)):
            return float(vec)
    return fallback


def material_info(name, node_type):
    info = {"name": name, "type": node_type}
    graph = material_graph(name)
    colour_attr = "baseColor" if node_type in ("standardSurface", "aiStandardSurface", "openPBRSurface") else "color"
    if node_type == "surfaceShader":
        colour_attr = "outColor"
    raw_base = attr_values(name, colour_attr) or attr_values(name, "baseColor") or attr_values(name, "color") or [1.0, 1.0, 1.0]
    base = color_factor_from_graph(graph, colour_attr, raw_base[:3])
    # Aztek's exporter writes a white baseColorFactor when a colour texture drives the material directly.
    if graph["channels"].get(colour_attr, {}).get("type") == "file":
        base = [1.0, 1.0, 1.0]
    info["base_color"] = base[:3]
    raw_metal = attr_values(name, "metalness")
    metal_default = raw_metal[0] if raw_metal else 0.0
    info["metallic"] = scalar_factor_from_graph(graph, "metalness", metal_default)
    raw_rough = attr_values(name, "specularRoughness") or attr_values(name, "roughness")
    rough_default = raw_rough[0] if raw_rough else 0.5
    rough_attr = "specularRoughness" if "specularRoughness" in graph["channels"] or node_type != "surfaceShader" else "roughness"
    info["roughness"] = scalar_factor_from_graph(graph, rough_attr, rough_default, component=1 if rough_attr == "specularRoughness" else None)
    raw_opacity = attr_values(name, "opacity")
    opacity_default = raw_opacity[0] if raw_opacity else 1.0
    info["opacity"] = scalar_factor_from_graph(graph, "opacity", opacity_default)
    if "base_color_texture" in info:
        del info["base_color_texture"]
    channel = graph["channels"].get(colour_attr)
    if channel is not None and channel.get("type") == "file":
        texture = {
            "file": channel.get("name", ""),
            "file_name": channel.get("file_name", ""),
            "sha256": channel.get("sha256"),
            "size": channel.get("size"),
            "exists": channel.get("exists", False),
            "extension": channel.get("extension", ""),
        }
        info["base_color_texture"] = texture
    info["graph"] = graph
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


def run_mel(source):
    import _aztek

    result = json.loads(_aztek.mel(source))
    if isinstance(result, dict) and "__error__" in result:
        raise RuntimeError(result["__error__"])
    return result


def blend_shapes_for_shape(raw_shape):
    shape = leaf(raw_shape)
    names = []
    try:
        history = cmds.listHistory(raw_shape, type="blendShape") or []
    except (RuntimeError, TypeError):
        history = []
    for item in history:
        name = leaf(item)
        if name not in names:
            names.append(name)
    if names:
        return names
    for item in cmds.ls(type="blendShape") or []:
        name = leaf(item)
        try:
            geos = cmds.blendShape(item, query=True, geometry=True) or []
        except (RuntimeError, TypeError):
            geos = []
        if isinstance(geos, str):
            geos = [geos]
        if any(leaf(geo) == shape for geo in geos) and name not in names:
            names.append(name)
    return names


def blend_weight_count(bs):
    try:
        return int(mel_json("blendShape -q -wc %s;" % bs))
    except (RuntimeError, TypeError, ValueError):
        return 0


def mel_json(source):
    return run_mel(source)


def blend_effective_weight(bs, index):
    try:
        value = cmds.getAttr("%s.weight[%d]" % (bs, index))
    except (RuntimeError, TypeError):
        return 0.0
    if isinstance(value, (list, tuple)) and value:
        value = value[0]
    try:
        return float(value)
    except (TypeError, ValueError):
        return 0.0


def blend_envelope(bs):
    try:
        value = cmds.getAttr(bs + ".envelope")
    except (RuntimeError, TypeError):
        return 1.0
    if isinstance(value, (list, tuple)) and value:
        value = value[0]
    try:
        return float(value)
    except (TypeError, ValueError):
        return 1.0


def blend_target_specs(bs):
    names = {}
    try:
        aliases = mel_json("aliasAttr -q %s;" % bs)
    except RuntimeError:
        aliases = []
    if isinstance(aliases, str):
        aliases = [aliases]
    for slot in range(0, len(aliases) - 1, 2):
        alias = str(aliases[slot])
        attr = str(aliases[slot + 1])
        if attr.startswith("weight[") and attr.endswith("]"):
            try:
                index = int(attr[len("weight["):-1])
            except ValueError:
                continue
            names[index] = alias
    count = blend_weight_count(bs)
    for index in names:
        if index + 1 > count:
            count = index + 1
    envelope = blend_envelope(bs)
    targets = []
    for index in range(count):
        raw = blend_effective_weight(bs, index)
        targets.append({
            "index": index,
            "name": names.get(index, "target%d" % index),
            "weight": rounded(raw * envelope, 5),
            "raw_weight": rounded(raw, 5),
        })
    return envelope, targets


def mesh_morph_report(raw_shape, node):
    names = blend_shapes_for_shape(raw_shape)
    if not names:
        return None, None
    shape = leaf(raw_shape)
    sid = node_id(raw_shape, shape)
    deformers = []
    specs = []
    saved = {}
    for bs in names:
        envelope, targets = blend_target_specs(bs)
        count = blend_weight_count(bs)
        saved[bs] = (count, [blend_effective_weight(bs, index) for index in range(count)])
        deformers.append({
            "name": bs,
            "envelope": rounded(envelope, 5),
            "targets": [
                {"index": target["index"], "name": target["name"], "weight": target["weight"]}
                for target in targets
            ],
        })
        for target in targets:
            specs.append((bs, target["index"], target["name"], target["weight"], envelope))
    if sid is None or not specs:
        return {"deformers": deformers, "targets": []}, None

    def set_weight(bs, index, value):
        cmds.setAttr("%s.weight[%d]" % (bs, index), float(value))

    def set_all_zero():
        for bs in names:
            for index in range(saved[bs][0]):
                set_weight(bs, index, 0.0)

    def restore():
        for bs in names:
            for index, value in enumerate(saved[bs][1]):
                set_weight(bs, index, value)

    try:
        import _aztek

        set_all_zero()
        arrays = _aztek.mesh_arrays(sid)
        rest_flat = decode_doubles(arrays["points"])
        rest_points = [rest_flat[i:i + 3] for i in range(0, len(rest_flat) - 2, 3)]
        rest_bounds = bounds_for_nodes([node])
        targets_out = []
        for bs, index, name, effective, envelope in specs:
            set_all_zero()
            isolate = 1.0 / envelope if abs(envelope) > 1e-9 else 1.0
            set_weight(bs, index, isolate)
            arrays = _aztek.mesh_arrays(sid)
            flat = decode_doubles(arrays["points"])
            points = [flat[i:i + 3] for i in range(0, len(flat) - 2, 3)]
            deltas = sorted_unique(
                tuple(rounded(points[i][k] - rest_points[i][k]) for k in range(3))
                for i in range(min(len(points), len(rest_points)))
            )
            targets_out.append({
                "index": index,
                "name": name,
                "weight": effective,
                "blend_shape": bs,
                "deltas": deltas,
                "bounds": bounds_for_nodes([node]),
            })
        return {"deformers": deformers, "targets": targets_out}, rest_bounds
    finally:
        restore()


def shape_has_uvs(raw_shape, sid):
    if sid is None:
        return False
    try:
        import _aztek

        return bool(_aztek.mesh_arrays(sid).get("has_uvs", False))
    except (ImportError, RuntimeError, KeyError):
        return True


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
    sets = cmds.polyUVSet(shape, query=True, allUVSets=True) if shape_has_uvs(raw_shape, sid) else []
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
    camera_shape = None
    light_shape = None
    for raw_shape in all_shapes(node):
        shape_type = cmds.nodeType(raw_shape)
        if shape_type == "camera" and camera_shape is None:
            camera_shape = raw_shape
        elif shape_type in LIGHT_TYPES or shape_type in ("ambientLight", "areaLight") and light_shape is None:
            light_shape = raw_shape
    if node_kind == "joint":
        kind = "joint"
    elif shapes:
        kind = "mesh"
    elif camera_shape is not None:
        kind = "camera"
    elif light_shape is not None:
        kind = "light"
    else:
        kind = "empty"
    entry = {
        "name": leaf(node),
        "type": kind,
        "parent": parent,
        "world_matrix": matrix,
        "bounds": None,
        "rest_bounds": None,
        "mesh": None,
        "extras": json_attr(node, "gltfExtras"),
        "visibility": bool_attr(node, "visibility", True),
        "camera": camera_info(node, camera_shape, matrix) if camera_shape is not None else None,
        "light": light_info(node, light_shape, matrix) if light_shape is not None else None,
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
        double_sided = None
        for raw_shape in shapes:
            shape = leaf(raw_shape)
            shape_sided = attr_entry(raw_shape, "doubleSided")
            if isinstance(shape_sided, bool):
                double_sided = shape_sided
            vertices += int(round(float(cmds.polyEvaluate(shape, vertex=True))))
            faces += int(round(float(cmds.polyEvaluate(shape, face=True))))
            triangles += int(round(float(cmds.polyEvaluate(shape, triangle=True))))
            shape_sid = node_id(raw_shape, shape)
            sets = cmds.polyUVSet(shape, query=True, allUVSets=True) if shape_has_uvs(raw_shape, shape_sid) else []
            if isinstance(sets, str):
                sets = [sets]
            for uv_set in sets:
                if uv_set not in uv_layers:
                    uv_layers.append(uv_set)
            if sets:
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
        morph, rest_bounds = mesh_morph_report(shapes[0], node)
        entry["bounds"] = bounds
        entry["rest_bounds"] = rest_bounds if morph is not None else bounds
        if morph is not None:
            entry["morph"] = morph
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
            "double_sided": double_sided,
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


def sample_steps(start, end):
    span = max(0, int(round(float(end) - float(start))))
    if span == 0:
        return [0]
    steps = []
    for value in [0, span // 4, span // 2, (3 * span) // 4, span]:
        if value not in steps:
            steps.append(value)
    return steps


def morph_weight_snapshot(node):
    for raw_shape in visible_shapes(node):
        deformers = blend_shapes_for_shape(raw_shape)
        names = []
        weights = []
        for bs in deformers:
            _envelope, targets = blend_target_specs(bs)
            for target in targets:
                names.append(target["name"])
                weights.append(rounded(target["weight"], 6))
        if names:
            return {"names": names, "weights": weights}
    return None


def animation_report(entries, joints):
    """Characters, clips, channels and sampled poses, joints, bounds and morph weights for each clip."""
    characters = []
    takes = []
    clips_to_sample = []
    saved_time = None
    saved_enabled = []
    char_names = [leaf(item) for item in (cmds.ls(type="character") or [])]
    try:
        try:
            saved_time = cmds.currentTime(query=True)
        except (RuntimeError, TypeError):
            saved_time = None
        for char in char_names:
            channels = cmds.character(char, query=True) or []
            if isinstance(channels, str):
                channels = [channels]
            schedule = cmds.clipSchedule(char, query=True) or []
            if isinstance(schedule, str):
                schedule = [schedule]
            clips = []
            for line in schedule:
                parts = [part.strip() for part in str(line).split(",")]
                if len(parts) < 9:
                    continue
                name = parts[0]
                clip = {
                    "name": name,
                    "index": int(float(parts[1])),
                    "start": float(parts[2]),
                    "source_start": float(parts[3]),
                    "source_end": float(parts[4]),
                    "scale": float(parts[5]),
                    "pre_cycle": float(parts[6]),
                    "post_cycle": float(parts[7]),
                    "hold": float(parts[8]),
                }
                try:
                    clip["enabled"] = bool(cmds.clipSchedule(char, query=True, name=name, enable=True))
                except (RuntimeError, TypeError):
                    clip["enabled"] = True
                try:
                    clip["track"] = int(cmds.clipSchedule(char, query=True, name=name, track=True))
                except (RuntimeError, TypeError):
                    clip["track"] = clip["index"]
                try:
                    clip["source"] = str(cmds.clip(char, query=True, name=name, sourceClipName=True))
                except (RuntimeError, TypeError):
                    clip["source"] = name + "Source"
                saved_enabled.append((char, name, clip["enabled"]))
                clips.append(clip)
                span = (clip["source_end"] - clip["source_start"]) * max(abs(clip["scale"]), 1e-9)
                lo = clip["start"] - clip["pre_cycle"] * span
                hi = clip["start"] + span * max(clip["post_cycle"], 1.0)
                if abs(clip["scale"]) < 1e-9:
                    hi = lo
                clips_to_sample.append((char, name, lo, hi))
            sources = cmds.clip(char, query=True, allSourceClips=True) or []
            if isinstance(sources, str):
                sources = [sources]
            characters.append({
                "name": char,
                "channels": [str(item) for item in channels],
                "clips": clips,
                "sources": [str(item) for item in sources],
            })
        if clips_to_sample:
            for char in char_names:
                for clip in next(item["clips"] for item in characters if item["name"] == char):
                    cmds.clipSchedule(char, edit=True, name=clip["name"], enable=False)
            for char, name, lo, hi in clips_to_sample:
                for other in char_names:
                    for clip in next(item["clips"] for item in characters if item["name"] == other):
                        cmds.clipSchedule(other, edit=True, name=clip["name"], enable=(other == char and clip["name"] == name))
                steps = sample_steps(lo, hi)
                samples = []
                for step in steps:
                    frame = lo + step
                    cmds.currentTime(frame + 1000.0)
                    cmds.currentTime(frame)
                    objects = {}
                    morph = {}
                    for entry in entries:
                        node = entry["name"]
                        matrix = [float(value) for value in (cmds.xform(node, query=True, matrix=True, worldSpace=True) or [])]
                        bounds = bounds_for_nodes([node]) if entry.get("mesh") is not None else None
                        objects[node] = {
                            "type": entry.get("type", "empty"),
                            "world_matrix": matrix,
                            "bounds": bounds,
                        }
                        if entry.get("mesh") is not None:
                            snapshot = morph_weight_snapshot(node)
                            if snapshot is not None:
                                morph[node] = snapshot
                    joint_samples = {}
                    for joint in joints:
                        node = joint["name"]
                        if not cmds.objExists(node):
                            continue
                        matrix = [float(value) for value in (cmds.xform(node, query=True, matrix=True, worldSpace=True) or [])]
                        joint_samples[node] = {"world_matrix": matrix}
                    samples.append({
                        "step": step,
                        "frame": frame,
                        "objects": objects,
                        "joints": joint_samples,
                        "morph": morph,
                    })
                takes.append({
                    "name": name,
                    "character": char,
                    "frame_start": lo,
                    "frame_end": hi,
                    "steps": steps,
                    "samples": samples,
                })
    finally:
        if char_names:
            for char, name, enabled in saved_enabled:
                try:
                    cmds.clipSchedule(char, edit=True, name=name, enable=enabled)
                except (RuntimeError, TypeError):
                    pass
        if saved_time is not None:
            try:
                cmds.currentTime(float(saved_time))
            except (RuntimeError, TypeError):
                pass
    return {"characters": characters, "takes": takes}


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
    animations = animation_report(entries, merge_joints(current_joints, {}))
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
        "resources": resource_report(),
        "animations": animations,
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
    try:
        made = cmds.importGltf(source)
    except Exception as exc:
        if os.environ.get("AZTEK_GLTF_CAPTURE_ERROR") != "1":
            raise
        write_report(report_path, {
            "import_error": str(exc),
            "top_nodes": [],
            "objects": [],
            "joints": [],
            "skins": [],
            "materials": {},
            "resources": {"file_count": 0, "files": []},
        })
        return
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


def texture_dir():
    configured = os.environ.get("AZTEK_GLTF_TEXTURE_DIR", "")
    if configured:
        return configured
    here = os.path.dirname(os.path.abspath(__file__))
    return os.path.join(here, "fixtures")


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

def setup_morph_mel_scene(lift_weight):
    clean_scene()

    cmds.group(em=True, n="MorphExportRoot")
    set_vec("MorphExportRoot", "translate", [50.0, -25.0, 125.0])
    set_vec("MorphExportRoot", "rotate", [20.0, -15.0, 35.0])

    run_mel("""
        polyCube -n MorphBase -w 100 -h 80 -d 60;
        polyCube -n LiftTarget -w 100 -h 80 -d 60;
        move -r 10 20 5 LiftTarget.vtx[0];
        move -r -8 12 4 LiftTarget.vtx[2];
        move -r 6 18 -6 LiftTarget.vtx[5];
        polyCube -n TwistTarget -w 100 -h 80 -d 60;
        move -r -15 5 12 TwistTarget.vtx[1];
        move -r 12 14 -8 TwistTarget.vtx[3];
        move -r 0 -10 16 TwistTarget.vtx[4];
        move -r 8 6 10 TwistTarget.vtx[6];
        polyCube -n MidTarget -w 100 -h 80 -d 60;
        move -r 5 12 0 MidTarget.vtx[0];
        move -r 0 18 0 MidTarget.vtx[2];
        blendShape -n MorphBS LiftTarget TwistTarget MorphBase;
        blendShape -e -ib -t MorphBase 0 MidTarget 0.5 MorphBS;
    """)
    cmds.setAttr("MorphBS.weight[0]", float(lift_weight))
    cmds.setAttr("MorphBS.weight[1]", 0.75)
    cmds.parent("MorphBase", "MorphExportRoot")
    set_vec("MorphBase", "translate", [10.0, 20.0, -5.0])
    set_vec("MorphBase", "rotate", [5.0, 10.0, -15.0])
    set_vec("MorphBase", "scale", [1.1, 0.9, 1.2])

    mat = cmds.shadingNode("standardSurface", asShader=True, n="MorphClay")
    cmds.setAttr(mat + ".baseColor", 0.35, 0.65, 0.25, type="double3")
    cmds.setAttr(mat + ".metalness", 0.10)
    cmds.setAttr(mat + ".specularRoughness", 0.40)
    cmds.select("MorphBaseShape")
    cmds.hyperShade(assign=mat)


def export_morph_scene(stem, lift_weight, quantize=False):
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    setup_morph_mel_scene(lift_weight)

    report = scene_report(["MorphExportRoot"])
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, stem + "." + ext)
        if quantize:
            exports[ext] = cmds.exportGltf(path, "MorphExportRoot", quantize=True)
        else:
            exports[ext] = cmds.exportGltf(path, "MorphExportRoot")
    report["exports"] = exports
    write_report(report_path, report)


def action_export_morph():
    export_morph_scene("aztek_morph", 1.0)


def action_export_morph_quantized():
    export_morph_scene("aztek_morph_quantized", 1.0, quantize=True)


def action_export_morph_in_between():
    export_morph_scene("aztek_morph_in_between", 0.4)


def action_export_morph_sparse():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()

    cmds.group(em=True, n="MorphSparseRoot")
    set_vec("MorphSparseRoot", "translate", [25.0, -40.0, 60.0])
    set_vec("MorphSparseRoot", "rotate", [10.0, -20.0, 30.0])

    source = os.path.join(fixture_dir(), "morph_sparse_deltas.gltf")
    made = cmds.importGltf(source)
    if isinstance(made, str):
        made = [made]
    imported = leaf(made[0])
    cmds.parent(imported, "MorphSparseRoot")
    set_vec(imported, "translate", [15.0, 10.0, -5.0])
    set_vec(imported, "rotate", [5.0, 10.0, -15.0])
    set_vec(imported, "scale", [1.1, 0.9, 1.2])

    mat = cmds.shadingNode("standardSurface", asShader=True, n="MorphSparseClay")
    cmds.setAttr(mat + ".baseColor", 0.3, 0.5, 0.7, type="double3")
    cmds.setAttr(mat + ".metalness", 0.15)
    cmds.setAttr(mat + ".specularRoughness", 0.5)
    for shape in visible_shapes(imported):
        cmds.select(shape)
        cmds.hyperShade(assign=mat)

    report = scene_report(["MorphSparseRoot"])
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_morph_sparse." + ext)
        exports[ext] = cmds.exportGltf(path, "MorphSparseRoot")
    report["exports"] = exports
    write_report(report_path, report)


def action_export_morph_node_weights():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()

    cmds.group(em=True, n="MorphWeightsRoot")
    set_vec("MorphWeightsRoot", "translate", [-20.0, 35.0, 45.0])
    set_vec("MorphWeightsRoot", "rotate", [12.0, -18.0, 24.0])

    source = os.path.join(fixture_dir(), "morph_node_weights.gltf")
    made = cmds.importGltf(source)
    if isinstance(made, str):
        made = [made]
    imported = [leaf(name) for name in made]
    for name in imported:
        cmds.parent(name, "MorphWeightsRoot")
        set_vec(name, "translate", [10.0, 5.0, -8.0])
        set_vec(name, "rotate", [4.0, -6.0, 9.0])
        set_vec(name, "scale", [1.05, 0.95, 1.1])

    mat = cmds.shadingNode("standardSurface", asShader=True, n="MorphWeightClay")
    cmds.setAttr(mat + ".baseColor", 0.6, 0.4, 0.2, type="double3")
    cmds.setAttr(mat + ".metalness", 0.05)
    cmds.setAttr(mat + ".specularRoughness", 0.6)
    for name in imported:
        for shape in visible_shapes(name):
            cmds.select(shape)
            cmds.hyperShade(assign=mat)

    report = scene_report(["MorphWeightsRoot"])
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_morph_node_weights." + ext)
        exports[ext] = cmds.exportGltf(path, "MorphWeightsRoot")
    report["exports"] = exports
    write_report(report_path, report)


def make_texture_material(name, file_node, base_color, metallic, roughness, texture_path, wrap_u=None, mirror_v=False):
    mat = cmds.shadingNode("standardSurface", asShader=True, n=name)
    cmds.setAttr(mat + ".baseColor", base_color[0], base_color[1], base_color[2], type="double3")
    cmds.setAttr(mat + ".metalness", metallic)
    cmds.setAttr(mat + ".specularRoughness", roughness)
    tex = cmds.shadingNode("file", asTexture=True, n=file_node)
    cmds.setAttr(tex + ".fileTextureName", texture_path, type="string")
    if wrap_u is not None:
        cmds.setAttr(tex + ".wrapU", 1 if wrap_u else 0)
    if mirror_v:
        cmds.setAttr(tex + ".mirrorV", 1)
    cmds.connectAttr(tex + ".outColor", mat + ".baseColor", force=True)
    return mat


def make_textured_cube(name, material, width, height, depth, translate, rotate, scale, parent="TexExportRoot"):
    cmds.polyCube(n=name, w=width, h=height, d=depth)
    cmds.parent(name, parent)
    set_vec(name, "translate", translate)
    set_vec(name, "rotate", rotate)
    set_vec(name, "scale", scale)
    shapes = visible_shapes(name)
    cmds.select(leaf(shapes[0]))
    cmds.hyperShade(assign=material)


def action_export_textures():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()

    sources = texture_dir()
    png = os.path.join(sources, "Checker One.png")
    jpg = os.path.join(sources, "pixel.jpg")
    if not (os.path.isfile(png) and os.path.isfile(jpg)):
        raise RuntimeError("texture source images are missing under " + sources)

    cmds.group(em=True, n="TexExportRoot")
    set_vec("TexExportRoot", "translate", [50.0, -25.0, 125.0])
    set_vec("TexExportRoot", "rotate", [20.0, -15.0, 35.0])

    png_clay = make_texture_material("PngClay", "PngTex", [1.0, 1.0, 1.0], 0.10, 0.40, png, wrap_u=False, mirror_v=True)
    jpg_clay = make_texture_material("JpgClay", "JpgTex", [1.0, 1.0, 1.0], 0.20, 0.50, jpg, wrap_u=False, mirror_v=True)
    png_shared = make_texture_material("PngSharedClay", "PngSharedTex", [1.0, 1.0, 1.0], 0.15, 0.45, png)
    png_shared2 = make_texture_material("PngShared2Clay", "PngShared2Tex", [1.0, 1.0, 1.0], 0.25, 0.35, png)

    make_textured_cube("PngBody", png_clay, 100.0, 80.0, 60.0, [90.0, 40.0, 20.0], [5.0, 10.0, -15.0], [1.1, 0.9, 1.2])
    make_textured_cube("JpgBody", jpg_clay, 100.0, 80.0, 60.0, [-70.0, 50.0, -15.0], [-8.0, 5.0, 22.0], [0.8, 1.0, 0.9])
    make_textured_cube("PngShared", png_shared, 80.0, 60.0, 50.0, [20.0, -60.0, 30.0], [12.0, -10.0, 5.0], [1.0, 1.0, 1.0])
    make_textured_cube("PngShared2", png_shared2, 60.0, 50.0, 40.0, [100.0, -50.0, -20.0], [-5.0, 15.0, -20.0], [0.9, 1.1, 0.8])

    report = scene_report(["TexExportRoot"])
    exports = {}
    for filename, extra in (
        ("aztek_textures.glb", {}),
        ("aztek_textures.gltf", {}),
        ("aztek_textures_separate.gltf", {"separateBuffer": True}),
    ):
        path = os.path.join(out_dir, filename)
        exports[filename] = cmds_export(path, extra)
    report["exports"] = exports
    write_report(report_path, report)


def cmds_export(path, extra):
    if extra:
        return cmds.exportGltf(path, "TexExportRoot", **extra)
    return cmds.exportGltf(path, "TexExportRoot")


MATERIAL_EXPORTS = {
    "pbr_core_channels.gltf": "aztek_pbr_core",
    "pbr_alpha_mask.gltf": "aztek_pbr_alpha_mask",
    "pbr_texture_transform_unlit.gltf": "aztek_pbr_unlit",
    "pbr_material_extensions.gltf": "aztek_pbr_extensions",
    "pbr_unsupported_material.gltf": "aztek_pbr_unsupported",
    "pbr_gradient_mapping.gltf": "aztek_pbr_gradient",
}


def action_export_materials():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    fixture_name = os.environ["AZTEK_GLTF_MATERIAL_FIXTURE"]
    if fixture_name not in MATERIAL_EXPORTS:
        raise RuntimeError("unknown material fixture: " + fixture_name)
    stem = MATERIAL_EXPORTS[fixture_name]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()

    source = os.path.join(fixture_dir(), fixture_name)
    made = cmds.importGltf(source)
    if isinstance(made, str):
        made = [made]
    roots = [leaf(name) for name in (made or [])]
    if not roots:
        raise RuntimeError("importGltf made no top node for " + fixture_name)

    report = scene_report(roots)
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, stem + "." + ext)
        exports[ext] = cmds.exportGltf(path, roots[0])
    report["exports"] = exports
    write_report(report_path, report)


def export_animation_fixture(stem, fixture_name):
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    source = os.path.join(fixture_dir(), fixture_name)
    made = cmds.importGltf(source)
    if isinstance(made, str):
        made = [made]
    roots = [leaf(name) for name in (made or [])]
    if not roots:
        raise RuntimeError("importGltf made no top node for " + fixture_name)
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, stem + "." + ext)
        exports[ext] = cmds.exportGltf(path, *roots, animation=True)
    report = scene_report(roots)
    report["exports"] = exports
    write_report(report_path, report)


def action_export_animation_takes():
    export_animation_fixture("aztek_animation_takes", "animation_multiple_takes.gltf")


def action_export_animation_modes():
    export_animation_fixture("aztek_animation_modes", "animation_interpolation_modes.gltf")


def action_export_animation_morph():
    export_animation_fixture("aztek_animation_morph", "animation_morph_weights.gltf")


def action_export_animation_range_cycle():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    source = os.path.join(fixture_dir(), "animation_range.gltf")
    made = cmds.importGltf(source)
    if isinstance(made, str):
        made = [made]
    roots = [leaf(name) for name in (made or [])]
    chars = cmds.ls(type="character") or []
    if not chars:
        raise RuntimeError("animation_range.gltf imported no character")
    cmds.clipSchedule(chars[0], edit=True, name="Late", postCycle=2)
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_animation_range_cycle." + ext)
        exports[ext] = cmds.exportGltf(path, *roots, animation=True)
    report = scene_report(roots)
    report["exports"] = exports
    write_report(report_path, report)


def action_export_animation_clips():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()

    cmds.polyCylinder(n="ClipArm", r=1, h=8, sy=8)
    cmds.select(clear=True)
    cmds.joint(n="ClipRoot", p=(0, 0, 0))
    cmds.joint(n="ClipElbow", p=(0, 4, 0))
    cmds.joint(n="ClipWrist", p=(0, 8, 0))
    cmds.skinCluster("ClipRoot", "ClipElbow", "ClipWrist", "ClipArm", n="ClipSkin")

    cmds.polyPlane(n="ClipFace", sx=1, sy=1, w=100, h=100)
    cmds.polyPlane(n="SmileT", sx=1, sy=1, w=100, h=100)
    cmds.move(0, 20, 0, "SmileT.vtx[0]", r=True)
    cmds.polyPlane(n="PuffT", sx=1, sy=1, w=100, h=100)
    cmds.move(20, 0, 0, "PuffT.vtx[3]", r=True)
    cmds.blendShape("SmileT", "PuffT", "ClipFace", n="ClipMorph")

    cmds.polyCube(n="ClipProp", w=30, h=20, d=10)
    cmds.move(60, 10, 20, "ClipProp")
    members = [
        "ClipProp.tx", "ClipProp.ty", "ClipProp.tz",
        "ClipProp.rx", "ClipProp.ry", "ClipProp.rz",
        "ClipProp.sx", "ClipProp.sy", "ClipProp.sz",
        "ClipElbow.tx", "ClipElbow.ty", "ClipElbow.rz",
        "ClipFace.tx", "ClipMorph.weight[0]", "ClipMorph.weight[1]",
    ]
    cmds.character(*members, n="ClipHero")

    walk_prop = {
        1: (0, 0, 0, 0, 0, 0, 1, 1, 1),
        6: (15, 20, 5, 10, 15, 20, 1.2, 1.1, 0.9),
        11: (30, -10, 20, 20, -25, 40, 1.5, 1.0, 1.3),
    }
    for frame, values in walk_prop.items():
        for attr, value in zip(("tx", "ty", "tz", "rx", "ry", "rz", "sx", "sy", "sz"), values):
            cmds.setKeyframe("ClipProp." + attr, t=frame, v=value)
    for frame, values in {1: (0, 0, 0), 6: (10, 0, 25), 11: (30, 5, 50)}.items():
        for attr, value in zip(("tx", "ty", "rz"), values):
            cmds.setKeyframe("ClipElbow." + attr, t=frame, v=value)
    cmds.setKeyframe("ClipFace.tx", t=1, v=0)
    cmds.setKeyframe("ClipFace.tx", t=11, v=40)
    for frame, first, second in [(1, 0.0, 0.0), (6, 0.25, 0.6), (11, 1.0, 0.2)]:
        cmds.setKeyframe("ClipMorph.weight[0]", t=frame, v=first)
        cmds.setKeyframe("ClipMorph.weight[1]", t=frame, v=second)
    cmds.clip(n="Walk", st=1, et=11, ch="ClipHero")
    cmds.clip(duplicate=True, n="Walk", startTime=1)
    copies = [name for name in (cmds.clip("ClipHero", query=True, allClips=True) or []) if name != "Walk"]
    if not copies:
        raise RuntimeError("clip duplicate made no second take")
    cmds.clip(newName="Wave", name=copies[0], character="ClipHero")

    wave_prop = {
        1: (-20, 10, 5, -10, 0, 0, 1, 1, 1),
        6: (0, 30, -10, 0, 10, -20, 0.8, 1.2, 1.0),
        11: (20, 15, 25, 5, 20, 10, 1.1, 0.9, 1.2),
    }
    for frame, values in wave_prop.items():
        for attr, value in zip(("tx", "ty", "tz", "rx", "ry", "rz", "sx", "sy", "sz"), values):
            cmds.setKeyframe("ClipProp." + attr, t=frame, v=value, clip="Wave")
    for frame, values in {1: (-5, 0, 10), 6: (0, 10, 30), 11: (15, -5, 45)}.items():
        for attr, value in zip(("tx", "ty", "rz"), values):
            cmds.setKeyframe("ClipElbow." + attr, t=frame, v=value, clip="Wave")
    cmds.setKeyframe("ClipFace.tx", t=1, v=15, clip="Wave")
    cmds.setKeyframe("ClipFace.tx", t=11, v=25, clip="Wave")
    for frame, first, second in [(1, 0.3, 0.1), (6, 0.8, 0.4), (11, 0.1, 0.9)]:
        cmds.setKeyframe("ClipMorph.weight[0]", t=frame, v=first, clip="Wave")
        cmds.setKeyframe("ClipMorph.weight[1]", t=frame, v=second, clip="Wave")
    cmds.clipSchedule("ClipHero", edit=True, name="Walk", postCycle=2)

    roots = ["ClipArm", "ClipFace", "ClipProp"]
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_animation_clips." + ext)
        exports[ext] = cmds.exportGltf(path, *roots, animation=True)
    report = scene_report(roots)
    report["exports"] = exports
    write_report(report_path, report)


def ensure_custom_attr(node, attr, data_type):
    if not cmds.objExists(node + "." + attr):
        cmds.addAttr(node, longName=attr, dataType=data_type)


def set_extras_attr(node, attr, payload):
    if payload is None:
        return
    ensure_custom_attr(node, attr, "string")
    cmds.setAttr(node + "." + attr, json.dumps(payload, sort_keys=True), type="string")


def set_range_attr(shape, range_cm):
    if range_cm is None:
        return
    ensure_custom_attr(shape, "gltfLightRange", "double")
    cmds.setAttr(shape + "." + "gltfLightRange", float(range_cm))


def camera_pair(name, **kwargs):
    made = cmds.camera(n=name, **kwargs)
    if isinstance(made, (list, tuple)):
        transform = leaf(made[0])
        shape = leaf(made[1]) if len(made) > 1 else transform + "Shape"
    else:
        transform = name
        shape = leaf(made)
    return transform, shape


def light_transform_shape(name, made):
    if isinstance(made, (list, tuple)):
        return leaf(made[0]), leaf(made[1])
    return name, leaf(made)


def action_export_scene():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()

    cmds.group(em=True, n="RigRoot")
    set_vec("RigRoot", "translate", [75.0, -50.0, 125.0])
    set_vec("RigRoot", "rotate", [15.0, -10.0, 25.0])
    set_extras_attr("RigRoot", "gltfExtras", {"role": "root", "level": 2})

    cmds.polyCube(n="RigMesh", w=120.0, h=80.0, d=60.0)
    cmds.parent("RigMesh", "RigRoot")
    set_vec("RigMesh", "translate", [100.0, -50.0, 25.0])
    set_vec("RigMesh", "rotate", [0.0, 0.0, 15.0])
    set_vec("RigMesh", "scale", [1.2, 0.8, 0.6])
    assign_material("RigMeshShape", "SceneClay", (0.3, 0.55, 0.7), 0.2, 0.45)
    if cmds.objExists("RigMeshShape.doubleSided"):
        cmds.setAttr("RigMeshShape.doubleSided", 0)
    set_extras_attr("RigMesh", "gltfExtras", {"part": "body"})

    cmds.group(em=True, n="RigEmpty")
    cmds.parent("RigEmpty", "RigRoot")
    set_vec("RigEmpty", "translate", [20.0, 30.0, 40.0])
    set_vec("RigEmpty", "rotate", [0.0, 30.0, 0.0])
    set_extras_attr("RigEmpty", "gltfExtras", {"tag": "child"})

    cmds.group(em=True, n="RigEmptyLeaf")
    cmds.parent("RigEmptyLeaf", "RigEmpty")
    set_vec("RigEmptyLeaf", "translate", [0.0, 0.0, 25.0])
    set_vec("RigEmptyLeaf", "rotate", [0.0, 0.0, 0.0])
    set_vec("RigEmptyLeaf", "scale", [1.0, 1.0, 1.0])

    locator = cmds.spaceLocator(n="RigMarker")
    locator = leaf(locator[0] if isinstance(locator, (list, tuple)) else locator)
    cmds.parent(locator, "RigRoot")
    set_vec(locator, "translate", [50.0, -50.0, 20.0])
    set_vec(locator, "rotate", [0.0, 0.0, -10.0])

    cmds.group(em=True, n="HiddenMarker")
    cmds.parent("HiddenMarker", "RigRoot")
    set_vec("HiddenMarker", "translate", [-30.0, 20.0, 10.0])
    set_vec("HiddenMarker", "rotate", [0.0, 0.0, 0.0])
    set_vec("HiddenMarker", "scale", [1.0, 1.0, 1.0])
    cmds.setAttr("HiddenMarker.visibility", 0)
    set_extras_attr("HiddenMarker", "gltfExtras", {"hidden": True})

    cmds.group(em=True, n="EmptyBranch")
    cmds.parent("EmptyBranch", "RigRoot")
    set_vec("EmptyBranch", "translate", [10.0, 10.0, 10.0])
    cmds.group(em=True, n="EmptyBranchLeaf")
    cmds.parent("EmptyBranchLeaf", "EmptyBranch")

    persp, persp_shape = camera_pair("PerspCam", fl=42.0, hfa=1.41732, vfa=0.94488, ncp=20.0, fcp=18000.0)
    cmds.parent(persp, "RigRoot")
    set_vec(persp, "translate", [40.0, -80.0, 60.0])
    set_vec(persp, "rotate", [65.0, -10.0, 35.0])
    set_extras_attr(persp, "gltfExtras", {"nodeCam": True})
    set_extras_attr(persp_shape, "gltfCameraExtras", {"lensTag": "wide"})

    ortho, ortho_shape = camera_pair("OrthoCam", o=True, ow=650.0, ncp=50.0, fcp=8000.0)
    cmds.parent(ortho, "RigRoot")
    set_vec(ortho, "translate", [-80.0, 40.0, 50.0])
    set_vec(ortho, "rotate", [30.0, 15.0, -25.0])
    set_extras_attr(ortho_shape, "gltfCameraExtras", {"kind": "plan"})

    made = cmds.directionalLight(n="SunLight", rgb=(1.0, 0.85, 0.7), intensity=1707.5)
    sun, sun_shape = light_transform_shape("SunLight", made)
    cmds.parent(sun, "RigRoot")
    set_vec(sun, "translate", [0.0, 100.0, 200.0])
    set_vec(sun, "rotate", [-50.0, 25.0, 0.0])
    cmds.setAttr(sun_shape + ".decayRate", 2)
    set_extras_attr(sun_shape, "gltfLightExtras", {"role": "key"})

    made = cmds.pointLight(n="BulbLight", rgb=(0.3, 0.6, 0.9), intensity=652.2169567905871)
    bulb, bulb_shape = light_transform_shape("BulbLight", made)
    cmds.parent(bulb, "RigRoot")
    set_vec(bulb, "translate", [150.0, -100.0, 220.0])
    set_vec(bulb, "rotate", [0.0, 0.0, 0.0])
    cmds.setAttr(bulb_shape + ".decayRate", 2)
    set_range_attr(bulb_shape, 550.0)
    set_extras_attr(bulb_shape, "gltfLightExtras", {"role": "fill"})

    made = cmds.spotLight(n="ConeLight", rgb=(1.0, 0.4, 0.2), intensity=407.63559799411695, coneAngle=45.0, penumbra=7.5)
    cone, cone_shape = light_transform_shape("ConeLight", made)
    cmds.parent(cone, "RigRoot")
    set_vec(cone, "translate", [-120.0, 60.0, 160.0])
    set_vec(cone, "rotate", [20.0, 0.0, 15.0])
    cmds.setAttr(cone_shape + ".decayRate", 2)
    set_range_attr(cone_shape, 900.0)
    set_extras_attr(cone_shape, "gltfLightExtras", {"role": "rim"})

    cmds.group(em=True, n="UnrelatedTop")
    set_vec("UnrelatedTop", "translate", [-100.0, 0.0, 0.0])
    cmds.group(em=True, n="UnrelatedChild")
    cmds.parent("UnrelatedChild", "UnrelatedTop")

    report = scene_report(["RigRoot"])
    selected_empties = ["RigRoot", "RigEmpty", "RigEmptyLeaf", locator, "HiddenMarker"]
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_scene." + ext)
        exports[ext] = cmds.exportGltf(path, *selected_empties)
    report["exports"] = exports
    write_report(report_path, report)


def action_export_scene_selection():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()

    cmds.group(em=True, n="SelectedEmpty")
    set_vec("SelectedEmpty", "translate", [30.0, 40.0, 50.0])
    set_vec("SelectedEmpty", "rotate", [10.0, 20.0, 30.0])
    set_extras_attr("SelectedEmpty", "gltfExtras", {"selected": True})
    cmds.group(em=True, n="SelectedEmptyChild")
    cmds.parent("SelectedEmptyChild", "SelectedEmpty")
    set_vec("SelectedEmptyChild", "translate", [0.0, 0.0, 20.0])
    set_vec("SelectedEmptyChild", "rotate", [0.0, 0.0, 15.0])
    set_extras_attr("SelectedEmptyChild", "gltfExtras", {"nested": True})

    locator = cmds.spaceLocator(n="SelectedLocator")
    locator = leaf(locator[0] if isinstance(locator, (list, tuple)) else locator)
    set_vec(locator, "translate", [-20.0, 15.0, 10.0])
    set_vec(locator, "rotate", [0.0, 0.0, -10.0])

    cmds.group(em=True, n="SelectedHidden")
    set_vec("SelectedHidden", "translate", [5.0, -5.0, 5.0])
    cmds.setAttr("SelectedHidden.visibility", 0)
    set_extras_attr("SelectedHidden", "gltfExtras", {"hidden": True})

    cam, cam_shape = camera_pair("SelectedCam", fl=35.0, hfa=1.41732, vfa=0.94488, ncp=10.0, fcp=5000.0)
    set_vec(cam, "translate", [0.0, -50.0, 20.0])
    set_vec(cam, "rotate", [60.0, 0.0, 0.0])
    set_extras_attr(cam_shape, "gltfCameraExtras", {"selection": True})

    made = cmds.pointLight(n="SelectedLight", rgb=(0.9, 0.8, 0.7), intensity=100.0)
    light, light_shape = light_transform_shape("SelectedLight", made)
    set_vec(light, "translate", [25.0, 10.0, 30.0])
    cmds.setAttr(light_shape + ".decayRate", 2)
    set_range_attr(light_shape, 400.0)
    set_extras_attr(light_shape, "gltfLightExtras", {"selection": True})

    cmds.group(em=True, n="UnselectedTop")
    set_vec("UnselectedTop", "translate", [-100.0, 0.0, 0.0])
    cmds.polyCube(n="UnselectedMesh", w=50.0, h=50.0, d=50.0)
    set_vec("UnselectedMesh", "translate", [200.0, 0.0, 0.0])

    roots = ["SelectedEmpty", "SelectedEmptyChild", "SelectedLocator", "SelectedHidden", "SelectedCam", "SelectedLight"]
    report = scene_report(roots)
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_scene_selection." + ext)
        exports[ext] = cmds.exportGltf(path, *roots)
    report["exports"] = exports
    write_report(report_path, report)


def action_export_scene_metadata():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    source = os.path.join(fixture_dir(), "scene_nodes_metadata.gltf")
    made = cmds.importGltf(source)
    if isinstance(made, str):
        made = [made]
    roots = [leaf(name) for name in (made or [])]
    if not roots:
        raise RuntimeError("importGltf made no top node for scene_nodes_metadata.gltf")
    report = scene_report(roots)
    export_roots = list(roots)
    for name in ("hidden_group", "hidden_marker"):
        if cmds.objExists(name):
            export_roots.append(name)
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_scene_metadata." + ext)
        exports[ext] = cmds.exportGltf(path, *export_roots)
    report["exports"] = exports
    write_report(report_path, report)


def setup_static_matrix_scene():
    source = os.environ.get("AZTEK_GLTF_STATIC_MATRIX_FIXTURE") or os.path.join(
        texture_dir(), "blender_static_matrix.gltf"
    )
    made = cmds.importGltf(source)
    if isinstance(made, str):
        made = [made]
    roots = [leaf(name) for name in (made or [])]
    if not roots:
        raise RuntimeError("importGltf made no top node for " + source)
    root = roots[0]
    if cmds.objExists("MatrixMarker"):
        cmds.setAttr("MatrixMarker.visibility", 0)
    export_roots = [root]
    for name in ("MatrixChildEmpty", "MatrixChildLeaf", "MatrixMarker"):
        if cmds.objExists(name) and name not in export_roots:
            export_roots.append(name)
    return roots, export_roots


def action_export_static_matrix():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    roots, export_roots = setup_static_matrix_scene()
    report = scene_report(roots)
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_static_matrix." + ext)
        exports[ext] = cmds.exportGltf(path, *export_roots)
    report["exports"] = exports
    write_report(report_path, report)


def action_export_static_matrix_quantized():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    roots, export_roots = setup_static_matrix_scene()
    report = scene_report(roots)
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_static_matrix_quantized." + ext)
        exports[ext] = cmds.exportGltf(path, *export_roots, quantize=True)
    report["exports"] = exports
    write_report(report_path, report)


def action_export_skin_quantized():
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
        path = os.path.join(out_dir, "aztek_skin_quantized." + ext)
        exports[ext] = cmds.exportGltf(path, "SkinBody", "SkinRoot", qz=True)
    report = scene_report(["SkinBody", "SkinRoot"])
    report["exports"] = exports
    write_report(report_path, report)


def action_export_quantize_uv_fallback():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    cmds.polyCube(n="FallbackCube", w=120.0, h=60.0, d=30.0)
    cmds.polyEditUV("FallbackCube.map[*]", u=2.0, v=2.0)
    report = scene_report(["FallbackCube"])
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_quantize_uv_fallback." + ext)
        exports[ext] = cmds.exportGltf(path, "FallbackCube", quantize=True)
    report["exports"] = exports
    write_report(report_path, report)


def action_export_quantize_animation():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    cmds.polyCube(n="QuantAnimCube", w=120.0, h=60.0, d=30.0)
    cmds.move(20.0, 10.0, -5.0, "QuantAnimCube")
    cmds.playbackOptions(minTime=1, maxTime=11)
    for frame, value in ((1, (20.0, 10.0, -5.0)), (11, (40.0, 10.0, 15.0))):
        cmds.setKeyframe("QuantAnimCube.tx", t=frame, v=value[0])
        cmds.setKeyframe("QuantAnimCube.ty", t=frame, v=value[1])
        cmds.setKeyframe("QuantAnimCube.tz", t=frame, v=value[2])
    for frame, value in ((1, 1.0), (11, 1.5)):
        cmds.setKeyframe("QuantAnimCube.sx", t=frame, v=value)
        cmds.setKeyframe("QuantAnimCube.sy", t=frame, v=value)
    members = [
        "QuantAnimCube.tx", "QuantAnimCube.ty", "QuantAnimCube.tz",
        "QuantAnimCube.sx", "QuantAnimCube.sy",
    ]
    cmds.character(*members, n="QuantHero")
    cmds.clip(n="QuantMove", st=1, et=11, ch="QuantHero")
    report = scene_report(["QuantAnimCube"])
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_quantize_animation." + ext)
        exports[ext] = cmds.exportGltf(path, "QuantAnimCube", quantize=True, animation=True)
    report["exports"] = exports
    write_report(report_path, report)


def action_export_quantize_zup():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    cmds.polyCube(n="ZUpCube", w=100.0, h=80.0, d=60.0)
    cmds.move(30.0, -20.0, 45.0, "ZUpCube")
    cmds.rotate(10.0, 20.0, 30.0, "ZUpCube")
    report = scene_report(["ZUpCube"])
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_quantize_zup." + ext)
        exports[ext] = cmds.exportGltf(path, "ZUpCube", quantize=True, upAxis="z")
    report["exports"] = exports
    write_report(report_path, report)


def action_export_quantize_no_mesh():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    cmds.group(em=True, n="NoMeshRoot")
    cmds.move(10.0, 20.0, 30.0, "NoMeshRoot")
    report = scene_report(["NoMeshRoot"])
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_quantize_no_mesh." + ext)
        exports[ext] = cmds.exportGltf(path, "NoMeshRoot", quantize=True)
    report["exports"] = exports
    write_report(report_path, report)


def action_export_webp_textures():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    webp_path = os.path.join(fixture_dir(), "textures", "pixel.webp")
    if not os.path.isfile(webp_path):
        raise RuntimeError("WebP source image is missing: " + webp_path)
    cmds.group(em=True, n="WebPExportRoot")
    set_vec("WebPExportRoot", "translate", [50.0, -25.0, 125.0])
    set_vec("WebPExportRoot", "rotate", [20.0, -15.0, 35.0])
    material = make_texture_material("WebPClay", "WebPTex", [1.0, 1.0, 1.0], 0.1, 0.4, webp_path)
    make_textured_cube(
        "WebPBody", material, 100.0, 80.0, 60.0, [90.0, 40.0, 20.0], [5.0, 10.0, -15.0], [1.1, 0.9, 1.2],
        parent="WebPExportRoot",
    )
    report = scene_report(["WebPExportRoot"])
    exports = {}
    for filename, flags in (
        ("aztek_webp.glb", {}),
        ("aztek_webp.gltf", {}),
        ("aztek_webp_separate.gltf", {"separateBuffer": True}),
    ):
        path = os.path.join(out_dir, filename)
        exports[filename] = cmds.exportGltf(path, "WebPExportRoot", **flags)
    report["exports"] = exports
    write_report(report_path, report)


def action_export_webp_fixture():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    source = os.path.join(fixture_dir(), "webp_texture.gltf")
    made = cmds.importGltf(source)
    if isinstance(made, str):
        made = [made]
    roots = [leaf(name) for name in (made or [])]
    if not roots:
        raise RuntimeError("importGltf made no top node for " + source)
    report = scene_report(roots)
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_webp_fixture." + ext)
        exports[ext] = cmds.exportGltf(path, roots[0])
    report["exports"] = exports
    write_report(report_path, report)


def action_export_compressed_optional():
    out_dir = os.environ["AZTEK_GLTF_OUTDIR"]
    report_path = os.environ["AZTEK_GLTF_REPORT"]
    os.makedirs(out_dir, exist_ok=True)
    clean_scene()
    source = os.path.join(fixture_dir(), "compressed_optional.gltf")
    made = cmds.importGltf(source)
    if isinstance(made, str):
        made = [made]
    roots = [leaf(name) for name in (made or [])]
    if not roots:
        raise RuntimeError("importGltf made no top node for " + source)
    report = scene_report(roots)
    exports = {}
    for ext in ("glb", "gltf"):
        path = os.path.join(out_dir, "aztek_compressed_optional." + ext)
        exports[ext] = cmds.exportGltf(path, roots[0])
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
    elif action == "export_morph":
        action_export_morph()
    elif action == "export_morph_in_between":
        action_export_morph_in_between()
    elif action == "export_morph_sparse":
        action_export_morph_sparse()
    elif action == "export_morph_node_weights":
        action_export_morph_node_weights()
    elif action == "export_textures":
        action_export_textures()
    elif action == "export_materials":
        action_export_materials()
    elif action == "export_animation_takes":
        action_export_animation_takes()
    elif action == "export_animation_modes":
        action_export_animation_modes()
    elif action == "export_animation_morph":
        action_export_animation_morph()
    elif action == "export_animation_range_cycle":
        action_export_animation_range_cycle()
    elif action == "export_animation_clips":
        action_export_animation_clips()
    elif action == "export_scene":
        action_export_scene()
    elif action == "export_scene_selection":
        action_export_scene_selection()
    elif action == "export_scene_metadata":
        action_export_scene_metadata()
    elif action == "export_static_matrix":
        action_export_static_matrix()
    elif action == "export_static_matrix_quantized":
        action_export_static_matrix_quantized()
    elif action == "export_skin_quantized":
        action_export_skin_quantized()
    elif action == "export_morph_quantized":
        action_export_morph_quantized()
    elif action == "export_quantize_uv_fallback":
        action_export_quantize_uv_fallback()
    elif action == "export_quantize_animation":
        action_export_quantize_animation()
    elif action == "export_quantize_zup":
        action_export_quantize_zup()
    elif action == "export_quantize_no_mesh":
        action_export_quantize_no_mesh()
    elif action == "export_webp_textures":
        action_export_webp_textures()
    elif action == "export_webp_fixture":
        action_export_webp_fixture()
    elif action == "export_compressed_optional":
        action_export_compressed_optional()
    else:
        raise SystemExit(
            "AZTEK_GLTF_ACTION must be import, export, export_geometry, export_skin, export_skin_multi, "
            "export_morph, export_morph_in_between, export_morph_sparse, export_morph_node_weights, "
            "export_textures, export_materials, export_animation_takes, export_animation_modes, "
            "export_animation_morph, export_animation_range_cycle, export_animation_clips, export_scene, "
            "export_scene_selection, export_scene_metadata, export_static_matrix, "
            "export_static_matrix_quantized, export_skin_quantized, export_morph_quantized, "
            "export_quantize_uv_fallback, export_quantize_animation, export_quantize_zup, "
            "export_quantize_no_mesh, export_webp_textures, export_webp_fixture or export_compressed_optional"
        )


main()
