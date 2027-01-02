"""Imports a glTF/GLB file into a clean headless Blender scene and writes a JSON scene manifest.

The manifest includes geometry attributes, material factors, base-colour and PBR channel texture links, node graph
details for alpha/normal/occlusion/emission and material extensions (#2253/#2254), loaded images, joints and skins.
The helper icosphere bone shape is disabled so it is not reported as an extra mesh object.

Run with Blender 5.3 headless:
  flatpak run --branch=stable --arch=x86_64 --command=blender org.blender.Blender \
    --background --factory-startup --python tools/gltf/blender/blender_import_report.py -- \
    --input export.glb --report build/gltf-blender/blender-import/export/report.json
"""

import argparse
import json
import math
import os
import struct
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import blender_report


def load_gltf_document(path):
    with open(path, "rb") as handle:
        raw = handle.read()
    if raw[:4] == b"glTF":
        offset = 12
        while offset + 8 <= len(raw):
            length, kind = struct.unpack_from("<I4s", raw, offset)
            chunk = raw[offset + 8:offset + 8 + length]
            if kind == b"JSON":
                return json.loads(chunk.decode("utf-8"))
            offset += 8 + length
        return {}
    return json.loads(raw.decode("utf-8"))


def gltf_node_matrix(node):
    if "matrix" in node and isinstance(node["matrix"], list) and len(node["matrix"]) == 16:
        m = node["matrix"]
        return Matrix(
            (
                (m[0], m[4], m[8], m[12]),
                (m[1], m[5], m[9], m[13]),
                (m[2], m[6], m[10], m[14]),
                (m[3], m[7], m[11], m[15]),
            )
        )
    translation = Vector(node.get("translation", [0.0, 0.0, 0.0]))
    rotation = node.get("rotation", [0.0, 0.0, 0.0, 1.0])
    quaternion = Quaternion((rotation[3], rotation[0], rotation[1], rotation[2]))
    scale = node.get("scale", [1.0, 1.0, 1.0])
    return Matrix.Translation(translation) @ quaternion.to_matrix().to_4x4() @ Matrix.Diagonal((scale[0], scale[1], scale[2], 1.0))


def gltf_animation_base(path):
    try:
        doc = load_gltf_document(path)
    except (OSError, ValueError, KeyError, UnicodeDecodeError):
        return None
    if not doc:
        return None
    to_blender = Matrix.Rotation(math.pi / 2.0, 4, "X")
    back = to_blender.inverted()
    objects = {}
    morphs = {}
    for node in doc.get("nodes", []):
        name = node.get("name")
        if not name:
            continue
        if "skin" not in node:
            matrix = to_blender @ gltf_node_matrix(node) @ back
            location, rotation, scale = matrix.decompose()
            objects[name] = {
                "location": tuple(location),
                "rotation_quaternion": tuple(rotation),
                "rotation_euler": tuple(rotation.to_euler("XYZ")),
                "scale": tuple(scale),
            }
        mesh_index = node.get("mesh")
        if isinstance(mesh_index, int) and 0 <= mesh_index < len(doc.get("meshes", [])):
            mesh = doc["meshes"][mesh_index]
            target_count = max(
                (len(primitive.get("targets", [])) for primitive in mesh.get("primitives", [])),
                default=0,
            )
            if target_count:
                weights = node.get("weights", mesh.get("weights", []))
                weights = [float(value) for value in weights] if isinstance(weights, list) else []
                weights.extend([0.0] * (target_count - len(weights)))
                morphs[name] = weights[:target_count]
    return {"objects": objects, "morphs": morphs}


def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    parser = argparse.ArgumentParser(description="Import a glTF/GLB file in Blender and write its scene manifest.")
    parser.add_argument("--input", required=True, help="The .glb or .gltf file to import.")
    parser.add_argument("--report", required=True, help="JSON manifest to write.")
    return parser.parse_args(argv)


def main():
    args = parse_args()
    source = os.path.abspath(args.input)
    blender_report.reset_scene()
    result = bpy.ops.import_scene.gltf(filepath=source, disable_bone_shape=True)
    bpy.context.view_layer.update()
    animation_base = gltf_animation_base(source)
    report = blender_report.scene_report("blender", bpy.app.version_string, units="metres", animation_base=animation_base)
    report["imported"] = {"file": os.path.basename(source), "result": sorted(result)}
    directory = os.path.dirname(os.path.abspath(args.report))
    if directory:
        os.makedirs(directory, exist_ok=True)
    with open(args.report, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")
    print("blender_import_report: wrote", args.report)


if __name__ == "__main__":
    main()
