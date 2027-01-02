"""Builds the Blender-authored static glTF baseline fixtures (.glb and .gltf with an external .bin).

Run with Blender 5.3 headless:
  flatpak run --branch=stable --arch=x86_64 --command=blender org.blender.Blender \
    --background --factory-startup --python tools/gltf/blender/blender_make_fixtures.py -- \
    --out tools/gltf/blender/fixtures --report build/gltf-blender/generated-fixtures/source-report.json
"""

import argparse
import json
import math
import os
import sys

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import blender_report


def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    parser = argparse.ArgumentParser(description="Create the Blender-authored glTF baseline fixtures.")
    parser.add_argument("--out", required=True, help="Directory for baseline_static.glb, baseline_static.gltf and baseline_static.bin.")
    parser.add_argument("--report", default="", help="Optional JSON file for the source scene manifest.")
    return parser.parse_args(argv)


def make_material(name, base_color, metallic, roughness):
    mat = bpy.data.materials.new(name)
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = next(node for node in mat.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (base_color[0], base_color[1], base_color[2], 1.0)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Alpha"].default_value = 1.0
    mat.diffuse_color = (base_color[0], base_color[1], base_color[2], 1.0)
    mat.metallic = metallic
    mat.roughness = roughness
    return mat


def ensure_uv(obj):
    if not obj.data.uv_layers:
        obj.data.uv_layers.new(name="UVMap")
    else:
        obj.data.uv_layers[0].name = "UVMap"


def build_scene():
    blender_report.reset_scene()

    root = bpy.data.objects.new("FixtureRoot", None)
    root.empty_display_type = "PLAIN_AXES"
    bpy.context.scene.collection.objects.link(root)
    root.location = (0.5, -0.25, 1.0)
    root.rotation_mode = "XYZ"
    root.rotation_euler = (0.0, 0.0, math.radians(20.0))

    bpy.ops.mesh.primitive_cube_add(size=2.0, enter_editmode=False, align="WORLD", location=(0.0, 0.0, 0.0), rotation=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))
    block = bpy.context.active_object
    block.name = "Block"
    block.data.name = "BlockMesh"
    block.parent = root
    block.matrix_parent_inverse.identity()
    block.location = (1.0, 0.5, 0.25)
    block.rotation_mode = "XYZ"
    block.rotation_euler = (0.0, 0.0, math.radians(15.0))
    block.scale = (1.2, 0.9, 0.75)
    ensure_uv(block)
    block.data.materials.clear()
    block.data.materials.append(make_material("Clay", (0.8, 0.25, 0.1), 0.25, 0.40))

    bpy.ops.mesh.primitive_cube_add(size=1.0, enter_editmode=False, align="WORLD", location=(0.0, 0.0, 0.0), rotation=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))
    trim = bpy.context.active_object
    trim.name = "Trim"
    trim.data.name = "TrimMesh"
    trim.parent = block
    trim.matrix_parent_inverse.identity()
    trim.location = (-0.75, 0.8, 0.5)
    trim.rotation_mode = "XYZ"
    trim.rotation_euler = (0.0, 0.0, math.radians(35.0))
    trim.scale = (0.75, 0.5, 1.25)
    ensure_uv(trim)
    trim.data.materials.clear()
    trim.data.materials.append(make_material("Glossy", (0.1, 0.3, 0.8), 0.75, 0.25))

    bpy.context.view_layer.update()


def export_fixtures(out_dir):
    os.makedirs(out_dir, exist_ok=True)
    common = {
        "use_selection": False,
        "export_apply": False,
        "export_yup": True,
        "export_cameras": False,
        "export_lights": False,
        "export_animations": False,
        "export_texcoords": True,
        "export_normals": True,
        "export_materials": "EXPORT",
        "export_tangents": False,
    }
    result = {}
    for fmt, filename in (("GLB", "baseline_static.glb"), ("GLTF_SEPARATE", "baseline_static.gltf")):
        path = os.path.join(out_dir, filename)
        status = bpy.ops.export_scene.gltf(filepath=path, export_format=fmt, **common)
        result[filename] = sorted(status)
    return result


def main():
    args = parse_args()
    build_scene()
    exported = export_fixtures(args.out)
    report = blender_report.scene_report("blender", bpy.app.version_string, units="metres")
    report["exported"] = exported
    if args.report:
        os.makedirs(os.path.dirname(os.path.abspath(args.report)), exist_ok=True)
        with open(args.report, "w", encoding="utf-8") as handle:
            json.dump(report, handle, indent=2, sort_keys=True)
            handle.write("\n")
    print("blender_make_fixtures: wrote", json.dumps(exported, sort_keys=True))


if __name__ == "__main__":
    main()
