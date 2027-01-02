#!/usr/bin/env python3
"""Inspect raw glTF/GLB accessors and write a JSON summary for the Blender interoperability harness.

Usage:
  inspect_gltf.py --out report.json file.glb [file.gltf ...]

The summary records node transforms and weights, mesh primitive and target accessors, sorted unique rounded values
for vertex attributes #2250 writes (NORMAL, TANGENT, TEXCOORD_0, TEXCOORD_1, COLOR_0), bounds, sparse flags, nonzero
counts and tangent sanity checks (unit xyz length, w bitangent sign and dot product against NORMAL). #2251 skin
inspection adds skins (joints, skeleton root, inverse bind matrix accessor and values), per-node skin indices and
primitives' JOINTS_n/WEIGHTS_n set completeness, weight sums, normalization, influence counts, duplicate joint
indices, out-of-range indices and unweighted vertices. #2252 morph inspection adds mesh `extras.targetNames`, mesh
weights, node weights and each primitive target's POSITION/NORMAL/TANGENT accessor summaries. #2253 resource
inspection adds buffer URI kinds and byte lengths, image URIs/sources, decoded format/dimensions/size and SHA-256 of
the image bytes, normalized samplers, resolved texture image and sampler settings and a URI audit for absolute or
escaping paths. #2254 material inspection adds normalized alphaMode/cutoff, doubleSided, base/metallic/roughness/
emissive factors, resolved texture info (image hash, sampler, texCoord, KHR_texture_transform, normal scale,
occlusion strength), extensionsUsed/Required and clearcoat, transmission, IOR, specular, sheen, anisotropy, unlit
emissive-strength details, and #2256 scene metadata, node extras/visibility, cameras and KHR_lights_punctual lights. Standard library only.
"""

import argparse
import base64
import hashlib
import json
import math
import os
import struct
import sys
import urllib.parse

COMPONENT_FORMATS = {
    5120: ("b", 1),
    5121: ("B", 1),
    5122: ("h", 2),
    5123: ("H", 2),
    5125: ("I", 4),
    5126: ("f", 4),
}

TYPE_WIDTHS = {
    "SCALAR": 1,
    "VEC2": 2,
    "VEC3": 3,
    "VEC4": 4,
    "MAT2": 4,
    "MAT3": 9,
    "MAT4": 16,
}


def parse_args():
    parser = argparse.ArgumentParser(description="Inspect raw glTF accessors.")
    parser.add_argument("--out", required=True, help="JSON report to write.")
    parser.add_argument("inputs", nargs="+", help=".glb or .gltf files to inspect.")
    return parser.parse_args()


def safe_relative_uri(uri):
    if not uri or uri.startswith("/") or uri.startswith("\\"):
        return False
    if ":" in uri.split("/", 1)[0]:
        return False
    decoded = urllib.parse.unquote(uri)
    return not (decoded.startswith("/") or decoded.startswith("\\") or ".." in decoded.replace("\\", "/").split("/"))


def load_file(path):
    raw = open(path, "rb").read()
    bin_chunk = None
    if raw[:4] == b"glTF":
        magic, version, length = struct.unpack_from("<4sII", raw, 0)
        if magic != b"glTF" or version != 2 or length != len(raw):
            raise ValueError("invalid GLB header")
        offset = 12
        doc = None
        while offset < len(raw):
            chunk_length, chunk_type = struct.unpack_from("<I4s", raw, offset)
            chunk = raw[offset + 8:offset + 8 + chunk_length]
            if chunk_type == b"JSON":
                doc = json.loads(chunk.decode("utf-8"))
            elif chunk_type == b"BIN\0":
                bin_chunk = chunk
            offset += 8 + chunk_length
        if doc is None:
            raise ValueError("GLB has no JSON chunk")
        fmt = "glb"
    else:
        doc = json.loads(raw.decode("utf-8"))
        fmt = "gltf"
    base = os.path.dirname(os.path.abspath(path))
    buffers = []
    for index, buffer in enumerate(doc.get("buffers", [])):
        uri = buffer.get("uri")
        if uri is None:
            if bin_chunk is None:
                raise ValueError(f"buffer {index} has no uri and no BIN chunk")
            buffers.append(bin_chunk)
        elif uri.startswith("data:"):
            buffers.append(base64.b64decode(uri.split(",", 1)[1]))
        else:
            decoded = urllib.parse.unquote(uri)
            with open(os.path.join(base, decoded), "rb") as handle:
                buffers.append(handle.read())
    return doc, buffers, fmt


def decode_component(raw, component_type, normalized):
    fmt, _ = COMPONENT_FORMATS[component_type]
    value = struct.unpack_from("<" + fmt, raw, 0)[0]
    if not normalized:
        return float(value)
    if component_type == 5120:
        return max(value / 127.0, -1.0)
    if component_type == 5121:
        return value / 255.0
    if component_type == 5122:
        return max(value / 32767.0, -1.0)
    if component_type == 5123:
        return value / 65535.0
    if component_type == 5125:
        return value / 4294967295.0
    return float(value)


def read_rows(doc, buffers, accessor_index):
    accessor = doc["accessors"][accessor_index]
    component_type = accessor["componentType"]
    kind = accessor["type"]
    width = TYPE_WIDTHS[kind]
    _, size = COMPONENT_FORMATS[component_type]
    normalized = bool(accessor.get("normalized", False))
    count = accessor["count"]
    if "bufferView" in accessor:
        view = doc["bufferViews"][accessor["bufferView"]]
        buffer = buffers[view.get("buffer", 0)]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        stride = view.get("byteStride", size * width)
        elem_size = size * width
        rows = []
        for index in range(count):
            at = start + index * stride
            rows.append([decode_component(buffer[at + k * size:at + (k + 1) * size], component_type, normalized) for k in range(width)])
    else:
        rows = [[0.0] * width for _ in range(count)]
    sparse = accessor.get("sparse")
    if sparse:
        index_view = doc["bufferViews"][sparse["indices"]["bufferView"]]
        value_view = doc["bufferViews"][sparse["values"]["bufferView"]]
        index_component = sparse["indices"]["componentType"]
        index_fmt, index_size = COMPONENT_FORMATS[index_component]
        value_buffer = buffers[value_view.get("buffer", 0)]
        value_start = value_view.get("byteOffset", 0) + sparse["values"].get("byteOffset", 0)
        index_buffer = buffers[index_view.get("buffer", 0)]
        index_start = index_view.get("byteOffset", 0) + sparse["indices"].get("byteOffset", 0)
        for k in range(sparse["count"]):
            target = struct.unpack_from("<" + index_fmt, index_buffer, index_start + k * index_size)[0]
            at = value_start + k * size * width
            rows[target] = [decode_component(value_buffer[at + j * size:at + (j + 1) * size], component_type, normalized) for j in range(width)]
    return rows, accessor


def rounded(value):
    return round(float(value), 4)


def rounded6(value):
    return round(float(value), 6)


def unique_rows(rows):
    return [list(row) for row in sorted({tuple(rounded(value) for value in row) for row in rows})]


def attribute_summary(doc, buffers, accessor_index):
    rows, accessor = read_rows(doc, buffers, accessor_index)
    summary = {
        "componentType": accessor["componentType"],
        "type": accessor["type"],
        "normalized": bool(accessor.get("normalized", False)),
        "sparse": bool(accessor.get("sparse")),
        "count": accessor["count"],
        "unique": unique_rows(rows),
        "nonzero_count": sum(1 for row in rows if any(abs(value) > 1e-7 for value in row)),
        "max_abs": rounded(max((abs(value) for row in rows for value in row), default=0.0)),
    }
    view_index = accessor.get("bufferView")
    if isinstance(view_index, int) and 0 <= view_index < len(doc.get("bufferViews", [])):
        view = doc["bufferViews"][view_index]
        if "byteStride" in view:
            summary["byteStride"] = view["byteStride"]
        if "target" in view:
            summary["target"] = view["target"]
    if "min" in accessor:
        summary["declared_min"] = accessor["min"]
    if "max" in accessor:
        summary["declared_max"] = accessor["max"]
    width = TYPE_WIDTHS[accessor["type"]]
    if rows and width:
        summary["bounds_min"] = [rounded(min(row[i] for row in rows)) for i in range(width)]
        summary["bounds_max"] = [rounded(max(row[i] for row in rows)) for i in range(width)]
    return summary, rows


def webp_dimensions(data):
    if len(data) < 16 or data[:4] != b"RIFF" or data[8:12] != b"WEBP":
        return None
    at = 12
    while at + 8 <= len(data):
        fourcc = data[at:at + 4]
        size = struct.unpack_from("<I", data, at + 4)[0]
        payload = data[at + 8:at + 8 + size]
        if fourcc == b"VP8X" and len(payload) >= 10:
            width = 1 + int.from_bytes(payload[4:7], "little")
            height = 1 + int.from_bytes(payload[7:10], "little")
            return [width, height]
        if fourcc == b"VP8 " and len(payload) >= 10 and payload[3:6] == b"\x9d\x01\x2a":
            width = struct.unpack_from("<H", payload, 6)[0] & 0x3FFF
            height = struct.unpack_from("<H", payload, 8)[0] & 0x3FFF
            return [width, height]
        if fourcc == b"VP8L" and len(payload) >= 5 and payload[0] == 0x2F:
            bits = struct.unpack_from("<I", payload, 1)[0]
            return [(bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1]
        at += 8 + size + (size & 1)
    return None


def image_dimensions(data):
    if data.startswith(b"\x89PNG\r\n\x1a\n") and len(data) >= 24:
        width, height = struct.unpack_from(">II", data, 16)
        return "png", [width, height]
    if data[:4] == b"RIFF" and data[8:12] == b"WEBP":
        return "webp", webp_dimensions(data)
    if data.startswith(b"\xff\xd8\xff"):
        at = 2
        while at < len(data):
            if data[at] != 0xFF:
                at += 1
                continue
            while at < len(data) and data[at] == 0xFF:
                at += 1
            if at >= len(data):
                break
            marker = data[at]
            at += 1
            if marker in (0xD8, 0xD9):
                continue
            if at + 2 > len(data):
                break
            length = struct.unpack_from(">H", data, at)[0]
            if marker in (0xC0, 0xC1, 0xC2, 0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF) and at + 7 <= len(data):
                height, width = struct.unpack_from(">HH", data, at + 3)
                return "jpeg", [width, height]
            if length < 2:
                break
            at += length
        return "jpeg", None
    return "unknown", None


def image_resource(path, doc, buffers, base, index, image):
    entry = {"index": index, "name": image.get("name")}
    if "mimeType" in image:
        entry["mimeType"] = image["mimeType"]
    data = None
    uri = image.get("uri")
    if isinstance(uri, str):
        if uri.startswith("data:"):
            entry["uri_kind"] = "data"
            entry["data_uri_length"] = len(uri)
            if "," in uri:
                meta, payload = uri.split(",", 1)
                if ";base64" in meta.lower():
                    data = base64.b64decode(payload)
                else:
                    data = urllib.parse.unquote_to_bytes(payload)
        else:
            entry["uri_kind"] = "external"
            entry["uri"] = uri
            entry["decoded_uri"] = urllib.parse.unquote(uri)
            entry["uri_safe_relative"] = safe_relative_uri(uri)
            full = os.path.join(base, entry["decoded_uri"])
            entry["exists"] = os.path.isfile(full)
            if entry["exists"]:
                with open(full, "rb") as handle:
                    data = handle.read()
    elif "bufferView" in image:
        entry["uri_kind"] = "bufferView"
        view_index = int(image["bufferView"])
        entry["bufferView"] = view_index
        if 0 <= view_index < len(doc.get("bufferViews", [])):
            view = doc["bufferViews"][view_index]
            buffer = buffers[view.get("buffer", 0)]
            start = view.get("byteOffset", 0)
            data = buffer[start:start + view.get("byteLength", 0)]
        else:
            entry["exists"] = False
    else:
        entry["uri_kind"] = "none"
    if data is not None:
        entry["bytes"] = len(data)
        entry["sha256"] = hashlib.sha256(data).hexdigest()
        image_format, size = image_dimensions(data)
        entry["format"] = image_format
        entry["size"] = size
    return entry


def resource_summary(path, doc, buffers, fmt):
    base = os.path.dirname(os.path.abspath(path))
    samplers = []
    for sampler in doc.get("samplers", []):
        samplers.append({
            "name": sampler.get("name"),
            "wrapS": sampler.get("wrapS", 10497),
            "wrapT": sampler.get("wrapT", 10497),
            "magFilter": sampler.get("magFilter"),
            "minFilter": sampler.get("minFilter"),
        })
    images = [image_resource(path, doc, buffers, base, index, image) for index, image in enumerate(doc.get("images", []))]
    textures = []
    for index, texture in enumerate(doc.get("textures", [])):
        texture_extensions = texture.get("extensions") if isinstance(texture.get("extensions"), dict) else {}
        entry = {
            "index": index,
            "name": texture.get("name"),
            "source": texture.get("source"),
            "sampler": texture.get("sampler"),
            "extension_names": sorted(texture_extensions.keys()),
        }
        source = texture.get("source")
        webp = texture_extensions.get("EXT_texture_webp")
        if not isinstance(source, int) and isinstance(webp, dict):
            webp_source = webp.get("source")
            entry["webp_source"] = webp_source
            source = webp_source
        if isinstance(source, int) and 0 <= source < len(images):
            entry["image_name"] = images[source].get("name")
            entry["image_sha256"] = images[source].get("sha256")
            entry["image_format"] = images[source].get("format")
            entry["image_size"] = images[source].get("size")
            entry["image_mime"] = images[source].get("mimeType")
        sampler_index = texture.get("sampler")
        if isinstance(sampler_index, int) and 0 <= sampler_index < len(samplers):
            entry["sampler_settings"] = {
                key: samplers[sampler_index][key] for key in ("wrapS", "wrapT", "magFilter", "minFilter")
            }
        else:
            entry["sampler_settings"] = {"wrapS": 10497, "wrapT": 10497, "magFilter": None, "minFilter": None}
        textures.append(entry)
    buffer_entries = []
    for index, buffer in enumerate(doc.get("buffers", [])):
        entry = {"index": index, "byteLength": buffer.get("byteLength"), "actual_byte_length": len(buffers[index])}
        uri = buffer.get("uri")
        if uri is None:
            entry["uri_kind"] = "embedded"
        elif isinstance(uri, str) and uri.startswith("data:"):
            entry["uri_kind"] = "data"
            entry["data_uri_length"] = len(uri)
        elif isinstance(uri, str):
            entry["uri_kind"] = "external"
            entry["uri"] = uri
            entry["decoded_uri"] = urllib.parse.unquote(uri)
            entry["uri_safe_relative"] = safe_relative_uri(uri)
            full = os.path.join(base, entry["decoded_uri"])
            entry["exists"] = os.path.isfile(full)
        else:
            entry["uri_kind"] = "none"
        buffer_entries.append(entry)
    external_uris = []
    for entry in buffer_entries + images:
        if entry.get("uri_kind") == "external":
            external_uris.append({
                "kind": "buffer" if "actual_byte_length" in entry else "image",
                "uri": entry.get("uri"),
                "safe_relative": bool(entry.get("uri_safe_relative")),
                "exists": bool(entry.get("exists")),
            })
    absolute_uris = any(not item["safe_relative"] for item in external_uris)
    return {
        "format": fmt,
        "buffers": buffer_entries,
        "images": images,
        "textures": textures,
        "samplers": samplers,
        "external_uris": external_uris,
        "contains_absolute_or_unsafe_uri": absolute_uris,
        "all_buffers_match_declared_length": all(
            entry["byteLength"] == entry["actual_byte_length"] for entry in buffer_entries
        ),
    }


def texture_ref_summary(doc, buffers, base, textures, images, info, kind=None):
    if not isinstance(info, dict):
        return None
    entry = {"texCoord": int(info.get("texCoord", 0))}
    extensions = info.get("extensions") if isinstance(info.get("extensions"), dict) else {}
    entry["extension_names"] = sorted(extensions.keys())
    transform = extensions.get("KHR_texture_transform")
    if isinstance(transform, dict):
        entry["transform"] = {
            "scale": [rounded(value) for value in transform.get("scale", [1.0, 1.0])],
            "offset": [rounded(value) for value in transform.get("offset", [0.0, 0.0])],
            "rotation": rounded(transform.get("rotation", 0.0)),
            "texCoord": transform.get("texCoord"),
        }
    if kind == "normal" or kind == "clearcoat_normal":
        entry["scale"] = rounded(info.get("scale", 1.0))
    if kind == "occlusion":
        entry["strength"] = rounded(info.get("strength", 1.0))
    index = info.get("index")
    entry["index"] = index
    if isinstance(index, int) and 0 <= index < len(doc.get("textures", [])):
        texture = doc["textures"][index]
        texture_extensions = texture.get("extensions") if isinstance(texture.get("extensions"), dict) else {}
        entry["texture_name"] = texture.get("name")
        entry["texture_extension_names"] = sorted(texture_extensions.keys())
        source = texture.get("source")
        if not isinstance(source, int):
            webp = texture_extensions.get("EXT_texture_webp")
            if isinstance(webp, dict):
                source = webp.get("source")
        if isinstance(source, int) and 0 <= source < len(doc.get("images", [])):
            image = images[source] if source < len(images) else None
            if image is None:
                image = image_resource("", doc, buffers, base, source, doc["images"][source])
            entry["image_name"] = doc["images"][source].get("name")
            entry["image_sha256"] = image.get("sha256")
            entry["image_format"] = image.get("format")
            entry["image_size"] = image.get("size")
            uri = doc["images"][source].get("uri")
            if isinstance(uri, str):
                entry["image_uri"] = uri
        sampler_index = texture.get("sampler")
        if isinstance(sampler_index, int) and 0 <= sampler_index < len(doc.get("samplers", [])):
            sampler = doc["samplers"][sampler_index]
            entry["sampler"] = {
                "wrapS": sampler.get("wrapS", 10497),
                "wrapT": sampler.get("wrapT", 10497),
                "magFilter": sampler.get("magFilter"),
                "minFilter": sampler.get("minFilter"),
            }
        else:
            entry["sampler"] = {"wrapS": 10497, "wrapT": 10497, "magFilter": None, "minFilter": None}
    return entry


def material_summary(doc, buffers, base, textures, images, material):
    pbr = material.get("pbrMetallicRoughness") if isinstance(material.get("pbrMetallicRoughness"), dict) else {}
    extensions = material.get("extensions") if isinstance(material.get("extensions"), dict) else {}
    entry = {
        "name": material.get("name", ""),
        "alpha_mode": material.get("alphaMode", "OPAQUE"),
        "alpha_cutoff": rounded(material.get("alphaCutoff", 0.5)),
        "double_sided": bool(material.get("doubleSided", False)),
        "base_color_factor": [rounded(value) for value in pbr.get("baseColorFactor", [1.0, 1.0, 1.0, 1.0])],
        "metallic_factor": rounded(pbr.get("metallicFactor", 1.0)),
        "roughness_factor": rounded(pbr.get("roughnessFactor", 1.0)),
        "emissive_factor": [rounded(value) for value in material.get("emissiveFactor", [0.0, 0.0, 0.0])],
        "extension_names": sorted(extensions.keys()),
        "base_color_texture": texture_ref_summary(doc, buffers, base, textures, images, pbr.get("baseColorTexture")),
        "metallic_roughness_texture": texture_ref_summary(
            doc, buffers, base, textures, images, pbr.get("metallicRoughnessTexture")
        ),
        "normal_texture": texture_ref_summary(
            doc, buffers, base, textures, images, material.get("normalTexture"), kind="normal"
        ),
        "occlusion_texture": texture_ref_summary(
            doc, buffers, base, textures, images, material.get("occlusionTexture"), kind="occlusion"
        ),
        "emissive_texture": texture_ref_summary(
            doc, buffers, base, textures, images, material.get("emissiveTexture")
        ),
        "unlit": "KHR_materials_unlit" in extensions,
        "extensions": {},
    }
    details = entry["extensions"]
    if isinstance(extensions.get("KHR_materials_emissive_strength"), dict):
        ext = extensions["KHR_materials_emissive_strength"]
        details["emissive_strength"] = {"strength": rounded(ext.get("emissiveStrength", 1.0))}
    if isinstance(extensions.get("KHR_materials_clearcoat"), dict):
        ext = extensions["KHR_materials_clearcoat"]
        details["clearcoat"] = {
            "factor": rounded(ext.get("clearcoatFactor", 0.0)),
            "roughness": rounded(ext.get("clearcoatRoughnessFactor", 0.0)),
            "texture": texture_ref_summary(doc, buffers, base, textures, images, ext.get("clearcoatTexture")),
            "roughness_texture": texture_ref_summary(
                doc, buffers, base, textures, images, ext.get("clearcoatRoughnessTexture")
            ),
            "normal_texture": texture_ref_summary(
                doc, buffers, base, textures, images, ext.get("clearcoatNormalTexture"), kind="clearcoat_normal"
            ),
        }
    if isinstance(extensions.get("KHR_materials_transmission"), dict):
        ext = extensions["KHR_materials_transmission"]
        details["transmission"] = {
            "factor": rounded(ext.get("transmissionFactor", 0.0)),
            "texture": texture_ref_summary(doc, buffers, base, textures, images, ext.get("transmissionTexture")),
        }
    if isinstance(extensions.get("KHR_materials_ior"), dict):
        details["ior"] = {"ior": rounded(extensions["KHR_materials_ior"].get("ior", 1.5))}
    if isinstance(extensions.get("KHR_materials_specular"), dict):
        ext = extensions["KHR_materials_specular"]
        details["specular"] = {
            "factor": rounded(ext.get("specularFactor", 1.0)),
            "color_factor": [rounded(value) for value in ext.get("specularColorFactor", [1.0, 1.0, 1.0])],
            "texture": texture_ref_summary(doc, buffers, base, textures, images, ext.get("specularTexture")),
            "color_texture": texture_ref_summary(doc, buffers, base, textures, images, ext.get("specularColorTexture")),
        }
    if isinstance(extensions.get("KHR_materials_sheen"), dict):
        ext = extensions["KHR_materials_sheen"]
        details["sheen"] = {
            "color_factor": [rounded(value) for value in ext.get("sheenColorFactor", [0.0, 0.0, 0.0])],
            "roughness": rounded(ext.get("sheenRoughnessFactor", 0.0)),
            "color_texture": texture_ref_summary(doc, buffers, base, textures, images, ext.get("sheenColorTexture")),
            "roughness_texture": texture_ref_summary(
                doc, buffers, base, textures, images, ext.get("sheenRoughnessTexture")
            ),
        }
    if isinstance(extensions.get("KHR_materials_anisotropy"), dict):
        ext = extensions["KHR_materials_anisotropy"]
        details["anisotropy"] = {
            "strength": rounded(ext.get("anisotropyStrength", 0.0)),
            "rotation": rounded(ext.get("anisotropyRotation", 0.0)),
            "texture": texture_ref_summary(doc, buffers, base, textures, images, ext.get("anisotropyTexture")),
        }
    return entry


def base_for_images(path):
    return os.path.dirname(os.path.abspath(path))


def animation_summary(doc, buffers, nodes, skins):
    """Names, channels, samplers, targets, time ranges, key counts, interpolation and values of animations."""
    joint_nodes = set()
    for skin in skins:
        joint_nodes.update(skin.get("joints", []))
    morph_nodes = set()
    for index, node in enumerate(doc.get("nodes", [])):
        mesh_index = node.get("mesh")
        if mesh_index is None or not (0 <= int(mesh_index) < len(doc.get("meshes", []))):
            continue
        primitives = doc["meshes"][int(mesh_index)].get("primitives", [])
        if any(len(primitive.get("targets", [])) > 0 for primitive in primitives):
            morph_nodes.add(nodes[index]["name"])
    animations = []
    for animation in doc.get("animations", []):
        samplers = animation.get("samplers", [])
        sampler_entries = []
        for sampler_index, sampler in enumerate(samplers):
            input_index = sampler.get("input")
            output_index = sampler.get("output")
            entry = {
                "index": sampler_index,
                "interpolation": sampler.get("interpolation", "LINEAR"),
                "input": input_index,
                "output": output_index,
            }
            if isinstance(input_index, int) and 0 <= input_index < len(doc.get("accessors", [])):
                rows, accessor = read_rows(doc, buffers, input_index)
                times = [round(float(row[0]), 6) for row in rows]
                entry["input_type"] = accessor.get("type")
                entry["input_component_type"] = accessor.get("componentType")
                entry["key_count"] = len(times)
                entry["time_min"] = times[0] if times else None
                entry["time_max"] = times[-1] if times else None
            if isinstance(output_index, int) and 0 <= output_index < len(doc.get("accessors", [])):
                rows, accessor = read_rows(doc, buffers, output_index)
                entry["output_type"] = accessor.get("type")
                entry["output_component_type"] = accessor.get("componentType")
                entry["output_count"] = len(rows)
            sampler_entries.append(entry)
        channel_entries = []
        for channel_index, channel in enumerate(animation.get("channels", [])):
            target = channel.get("target", {}) if isinstance(channel.get("target"), dict) else {}
            node_index = target.get("node")
            node_name = None
            if isinstance(node_index, int) and 0 <= node_index < len(nodes):
                node_name = nodes[node_index]["name"]
            sampler_index = channel.get("sampler")
            sampler = samplers[sampler_index] if isinstance(sampler_index, int) and 0 <= sampler_index < len(samplers) else {}
            path = target.get("path", "")
            entry = {
                "index": channel_index,
                "sampler": sampler_index,
                "node": node_name,
                "node_index": node_index,
                "path": path,
                "interpolation": sampler.get("interpolation", "LINEAR"),
                "target_is_joint": node_name in joint_nodes,
                "target_has_morphs": node_name in morph_nodes,
            }
            input_index = sampler.get("input")
            if isinstance(input_index, int) and 0 <= input_index < len(doc.get("accessors", [])):
                rows, _ = read_rows(doc, buffers, input_index)
                times = [round(float(row[0]), 6) for row in rows]
                entry["times"] = times
                entry["key_count"] = len(times)
                entry["time_min"] = times[0] if times else None
                entry["time_max"] = times[-1] if times else None
            output_index = sampler.get("output")
            if isinstance(output_index, int) and 0 <= output_index < len(doc.get("accessors", [])):
                rows, _ = read_rows(doc, buffers, output_index)
                entry["output_count"] = len(rows)
                entry["values"] = [[round(float(value), 6) for value in row] for row in rows]
            channel_entries.append(entry)
        animations.append({
            "name": animation.get("name", ""),
            "samplers": sampler_entries,
            "channels": channel_entries,
            "targets": {
                "nodes": sorted({entry["node"] for entry in channel_entries if entry.get("node")}),
                "paths": sorted({entry["path"] for entry in channel_entries if entry.get("path")}),
                "joint_nodes": sorted({entry["node"] for entry in channel_entries if entry.get("target_is_joint")}),
                "morph_nodes": sorted({entry["node"] for entry in channel_entries if entry.get("target_has_morphs")}),
            },
        })
    return animations


def camera_summary(index, camera):
    entry = {
        "index": index,
        "name": camera.get("name", ""),
        "type": camera.get("type", ""),
        "extras": camera.get("extras"),
    }
    perspective = camera.get("perspective")
    if isinstance(perspective, dict):
        entry["perspective"] = {
            "yfov": rounded6(perspective.get("yfov", 0.0)),
            "aspectRatio": rounded6(perspective["aspectRatio"]) if isinstance(perspective.get("aspectRatio"), (int, float)) else None,
            "znear": rounded6(perspective.get("znear", 0.0)),
            "zfar": rounded6(perspective["zfar"]) if isinstance(perspective.get("zfar"), (int, float)) else None,
        }
    orthographic = camera.get("orthographic")
    if isinstance(orthographic, dict):
        entry["orthographic"] = {
            "xmag": rounded6(orthographic.get("xmag", 0.0)),
            "ymag": rounded6(orthographic.get("ymag", 0.0)),
            "znear": rounded6(orthographic.get("znear", 0.0)),
            "zfar": rounded6(orthographic.get("zfar", 0.0)),
        }
    return entry


def light_summary(index, light):
    entry = {
        "index": index,
        "name": light.get("name", ""),
        "type": light.get("type", ""),
        "color": [rounded6(value) for value in light.get("color", [1.0, 1.0, 1.0])],
        "intensity": rounded6(light.get("intensity", 1.0)),
        "range": rounded6(light["range"]) if isinstance(light.get("range"), (int, float)) else None,
        "extras": light.get("extras"),
    }
    if isinstance(light.get("spot"), dict):
        spot = light["spot"]
        entry["spot"] = {
            "innerConeAngle": rounded6(spot.get("innerConeAngle", 0.0)),
            "outerConeAngle": rounded6(spot.get("outerConeAngle", math.pi / 4.0)),
        }
    return entry


def inspect_file(path):
    doc, buffers, fmt = load_file(path)
    parents = {}
    for index, node in enumerate(doc.get("nodes", [])):
        for child in node.get("children", []):
            parents[child] = index
    cameras = [camera_summary(index, camera) for index, camera in enumerate(doc.get("cameras", []))]
    lights_extension = doc.get("extensions", {}).get("KHR_lights_punctual") if isinstance(doc.get("extensions"), dict) else None
    lights = []
    if isinstance(lights_extension, dict) and isinstance(lights_extension.get("lights"), list):
        lights = [light_summary(index, light) for index, light in enumerate(lights_extension["lights"])]
    nodes = []
    for index, node in enumerate(doc.get("nodes", [])):
        node_extensions = node.get("extensions") if isinstance(node.get("extensions"), dict) else {}
        camera_index = node.get("camera")
        camera_name = None
        if isinstance(camera_index, int) and 0 <= camera_index < len(cameras):
            camera_name = cameras[camera_index].get("name")
        light_index = None
        if isinstance(node_extensions.get("KHR_lights_punctual"), dict):
            value = node_extensions["KHR_lights_punctual"].get("light")
            if isinstance(value, int):
                light_index = value
        light_name = None
        if isinstance(light_index, int) and 0 <= light_index < len(lights):
            light_name = lights[light_index].get("name")
        visibility = True
        if isinstance(node_extensions.get("KHR_node_visibility"), dict):
            visible = node_extensions["KHR_node_visibility"].get("visible")
            if isinstance(visible, bool):
                visibility = visible
        entry = {
            "name": node.get("name", f"node{index + 1}"),
            "parent": None,
            "mesh": node.get("mesh"),
            "skin": node.get("skin"),
            "weights": node.get("weights"),
            "camera": camera_index,
            "camera_name": camera_name,
            "light": light_index,
            "light_name": light_name,
            "extras": node.get("extras"),
            "visible": visibility,
            "extensions": sorted(node_extensions.keys()),
        }
        if index in parents:
            entry["parent"] = doc["nodes"][parents[index]].get("name", f"node{parents[index] + 1}")
        for key in ("matrix", "translation", "rotation", "scale"):
            if key in node:
                entry[key] = node[key]
        nodes.append(entry)
    skins = []
    for skin_index, skin in enumerate(doc.get("skins", [])):
        skin_entry = {"name": skin.get("name", ""), "joints": [], "skeleton": None}
        for joint_index in skin.get("joints", []):
            if 0 <= int(joint_index) < len(doc.get("nodes", [])):
                skin_entry["joints"].append(doc["nodes"][int(joint_index)].get("name", f"node{int(joint_index) + 1}"))
            else:
                skin_entry["joints"].append(f"node{int(joint_index) + 1}")
        skeleton_index = skin.get("skeleton")
        skin_entry["skeleton"] = (
            doc["nodes"][int(skeleton_index)].get("name", f"node{int(skeleton_index) + 1}")
            if skeleton_index is not None and 0 <= int(skeleton_index) < len(doc.get("nodes", []))
            else None
        )
        ibm_index = skin.get("inverseBindMatrices")
        if ibm_index is not None:
            ibm_rows, ibm_accessor = read_rows(doc, buffers, int(ibm_index))
            skin_entry["inverse_bind_matrices"] = {
                "componentType": ibm_accessor["componentType"],
                "type": ibm_accessor["type"],
                "count": ibm_accessor["count"],
                "matrices": [[rounded(value) for value in row] for row in ibm_rows],
            }
        else:
            skin_entry["inverse_bind_matrices"] = None
        skins.append(skin_entry)
    node_skin_count = {}
    for mesh_index, mesh in enumerate(doc.get("meshes", [])):
        counts = set()
        for index, node in enumerate(doc.get("nodes", [])):
            if node.get("mesh") == mesh_index and node.get("skin") is not None:
                si = int(node["skin"])
                if 0 <= si < len(doc.get("skins", [])):
                    counts.add(len(doc["skins"][si].get("joints", [])))
        node_skin_count[mesh_index] = min(counts) if counts else None
    meshes = []
    for mesh_index, mesh in enumerate(doc.get("meshes", [])):
        mesh_name = mesh.get("name", f"mesh{mesh_index}")
        users = [node["name"] for node in nodes if node.get("mesh") == mesh_index]
        primitives = []
        for prim_index, primitive in enumerate(mesh.get("primitives", [])):
            attrs = {}
            rows_by_name = {}
            for name, accessor_index in primitive.get("attributes", {}).items():
                summary, rows = attribute_summary(doc, buffers, accessor_index)
                attrs[name] = summary
                rows_by_name[name] = rows
            targets = []
            for target_index, target in enumerate(primitive.get("targets", [])):
                if not isinstance(target, dict):
                    continue
                target_attrs = {}
                for name, accessor_index in target.items():
                    summary, _ = attribute_summary(doc, buffers, accessor_index)
                    target_attrs[name] = summary
                targets.append({"index": target_index, "attributes": target_attrs})
            prim = {
                "index": prim_index,
                "mode": primitive.get("mode", 4),
                "material": primitive.get("material"),
                "attributes": attrs,
                "targets": targets,
            }
            joint_sets = sorted(
                int(name[len("JOINTS_"):]) for name in rows_by_name if name.startswith("JOINTS_") and name[len("JOINTS_"):].isdigit()
            )
            weight_sets = sorted(
                int(name[len("WEIGHTS_"):]) for name in rows_by_name if name.startswith("WEIGHTS_") and name[len("WEIGHTS_"):].isdigit()
            )
            if joint_sets or weight_sets:
                joint_count = node_skin_count.get(mesh_index)
                complete = joint_sets == weight_sets
                sums = []
                max_influences = 0
                negative_weights = 0
                duplicate_joint_vertices = 0
                out_of_range_joint_weights = 0
                unweighted_vertices = 0
                count_vertices = 0
                if complete and joint_sets:
                    common_sets = joint_sets
                    for set_index in common_sets:
                        count_vertices = max(count_vertices, len(rows_by_name[f"JOINTS_{set_index}"]))
                    for vertex in range(count_vertices):
                        total = 0.0
                        used = set()
                        influences = 0
                        duplicate = False
                        for set_index in common_sets:
                            joints_rows = rows_by_name[f"JOINTS_{set_index}"]
                            weights_rows = rows_by_name[f"WEIGHTS_{set_index}"]
                            if vertex >= len(weights_rows) or vertex >= len(joints_rows):
                                continue
                            for lane in range(4):
                                weight = float(weights_rows[vertex][lane])
                                joint = int(round(float(joints_rows[vertex][lane])))
                                if weight < 0.0:
                                    negative_weights += 1
                                if weight > 1e-7:
                                    total += weight
                                    influences += 1
                                    if joint in used:
                                        duplicate = True
                                    used.add(joint)
                                    if joint_count is not None and (joint < 0 or joint >= joint_count):
                                        out_of_range_joint_weights += 1
                        if duplicate:
                            duplicate_joint_vertices += 1
                        if influences == 0:
                            unweighted_vertices += 1
                        sums.append(total)
                        max_influences = max(max_influences, influences)
                prim["skin_checks"] = {
                    "complete_sets": complete,
                    "joint_sets": joint_sets,
                    "weight_sets": weight_sets,
                    "vertex_count": count_vertices,
                    "skin_joint_count": joint_count,
                    "min_weight_sum": rounded(min(sums)) if sums else None,
                    "max_weight_sum": rounded(max(sums)) if sums else None,
                    "max_influences": max_influences,
                    "negative_weights": negative_weights,
                    "duplicate_joint_vertices": duplicate_joint_vertices,
                    "out_of_range_joint_weights": out_of_range_joint_weights,
                    "unweighted_vertices": unweighted_vertices,
                }
            if "indices" in primitive:
                index_rows, index_accessor = read_rows(doc, buffers, primitive["indices"])
                indices = [int(row[0]) for row in index_rows]
                prim["indices"] = {
                    "componentType": index_accessor["componentType"],
                    "count": index_accessor["count"],
                    "min": min(indices) if indices else None,
                    "max": max(indices) if indices else None,
                }
                prim["triangles"] = len(indices) // 3 if primitive.get("mode", 4) == 4 else None
            else:
                prim["triangles"] = len(rows_by_name.get("POSITION", [])) // 3 if primitive.get("mode", 4) == 4 else None
            if "NORMAL" in rows_by_name and "TANGENT" in rows_by_name:
                normals = rows_by_name["NORMAL"]
                tangents = rows_by_name["TANGENT"]
                lengths = []
                abs_w = []
                dots = []
                negatives = 0
                positives = 0
                for normal, tangent in zip(normals, tangents):
                    length = math.sqrt(sum(tangent[k] * tangent[k] for k in range(3)))
                    lengths.append(length)
                    abs_w.append(abs(tangent[3]))
                    if tangent[3] < 0.0:
                        negatives += 1
                    elif tangent[3] > 0.0:
                        positives += 1
                    dots.append(abs(sum(normal[k] * tangent[k] for k in range(3))))
                prim["tangent_checks"] = {
                    "count": min(len(normals), len(tangents)),
                    "min_xyz_length": rounded(min(lengths)) if lengths else 0.0,
                    "max_xyz_length": rounded(max(lengths)) if lengths else 0.0,
                    "min_abs_w": rounded(min(abs_w)) if abs_w else 0.0,
                    "max_abs_w": rounded(max(abs_w)) if abs_w else 0.0,
                    "max_abs_normal_dot": rounded(max(dots)) if dots else 0.0,
                    "negative_w": negatives,
                    "positive_w": positives,
                }
            primitives.append(prim)
        extras = mesh.get("extras") if isinstance(mesh.get("extras"), dict) else {}
        meshes.append({
            "name": mesh_name,
            "nodes": users,
            "target_names": extras.get("targetNames"),
            "weights": mesh.get("weights"),
            "primitives": primitives,
        })
    resources = resource_summary(path, doc, buffers, fmt)
    materials = [
        material_summary(doc, buffers, base_for_images(path), resources["textures"], resources["images"], material)
        for material in doc.get("materials", [])
    ]
    scenes_doc = doc.get("scenes", []) if isinstance(doc.get("scenes"), list) else []
    scene_index = doc.get("scene", 0) if isinstance(doc.get("scene", 0), int) else 0
    active_scene = scenes_doc[scene_index] if 0 <= scene_index < len(scenes_doc) and isinstance(scenes_doc[scene_index], dict) else {}
    scene_root_indices = active_scene.get("nodes", []) if isinstance(active_scene.get("nodes"), list) else []
    scene_root_names = [
        doc["nodes"][index].get("name", f"node{index + 1}")
        for index in scene_root_indices
        if isinstance(index, int) and 0 <= index < len(doc.get("nodes", []))
    ]
    scene_entries = []
    for scene in scenes_doc:
        if not isinstance(scene, dict):
            continue
        scene_entries.append({
            "name": scene.get("name"),
            "extras": scene.get("extras"),
            "nodes": scene.get("nodes", []),
        })
    return {
        "file": os.path.basename(path),
        "format": fmt,
        "asset": doc.get("asset", {}),
        "scene": scene_index,
        "scene_name": active_scene.get("name"),
        "scene_extras": active_scene.get("extras"),
        "scene_roots": scene_root_indices,
        "scene_root_names": scene_root_names,
        "scenes": scene_entries,
        "nodes": nodes,
        "node_names": sorted(node["name"] for node in nodes),
        "cameras": cameras,
        "camera_count": len(cameras),
        "lights": lights,
        "light_count": len(lights),
        "skins": skins,
        "meshes": meshes,
        "materials": materials,
        "animations": animation_summary(doc, buffers, nodes, skins),
        "extensions_used": sorted(doc.get("extensionsUsed", [])),
        "extensions_required": sorted(doc.get("extensionsRequired", [])),
        "buffers": resources["buffers"],
        "images": resources["images"],
        "textures": resources["textures"],
        "samplers": resources["samplers"],
        "external_uris": resources["external_uris"],
        "contains_absolute_or_unsafe_uri": resources["contains_absolute_or_unsafe_uri"],
        "all_buffers_match_declared_length": resources["all_buffers_match_declared_length"],
    }


def main():
    args = parse_args()
    report = {"files": [inspect_file(path) for path in args.inputs]}
    directory = os.path.dirname(os.path.abspath(args.out))
    if directory:
        os.makedirs(directory, exist_ok=True)
    with open(args.out, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
