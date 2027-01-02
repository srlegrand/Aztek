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
import os
import sys

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import blender_report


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
    report = blender_report.scene_report("blender", bpy.app.version_string, units="metres")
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
