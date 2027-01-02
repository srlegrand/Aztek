"""Builds the Blender-authored glTF fixtures (.glb and .gltf with an external .bin).

The baseline scene covers the static hierarchy, transforms, materials and single UV set from #2258. The geometry
scene adds #2250 attributes: two UV maps, a vertex colour attribute, and a cube shaded smooth with every edge marked
sharp except one soft edge, so the exported normals include face normals, split hard edges and one averaged normal.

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
    parser = argparse.ArgumentParser(description="Create the Blender-authored glTF fixtures.")
    parser.add_argument(
        "--out",
        required=True,
        help="Directory for baseline_static.* and blender_geometry.* (.glb, .gltf and .bin).",
    )
    parser.add_argument("--report", default="", help="Optional JSON file for the source scene manifests.")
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


def build_baseline_scene():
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


def build_geometry_scene():
    blender_report.reset_scene()

    root = bpy.data.objects.new("GeoRoot", None)
    root.empty_display_type = "PLAIN_AXES"
    bpy.context.scene.collection.objects.link(root)
    root.location = (0.5, -0.25, 1.25)
    root.rotation_mode = "XYZ"
    root.rotation_euler = (math.radians(20.0), math.radians(-15.0), math.radians(35.0))

    bpy.ops.mesh.primitive_cube_add(size=2.0, enter_editmode=False, align="WORLD", location=(0.0, 0.0, 0.0), rotation=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))
    cube = bpy.context.active_object
    cube.name = "AttrCube"
    cube.data.name = "AttrCubeMesh"
    cube.parent = root
    cube.matrix_parent_inverse.identity()
    cube.location = (1.0, 0.5, 0.25)
    cube.rotation_mode = "XYZ"
    cube.rotation_euler = (math.radians(15.0), math.radians(-10.0), math.radians(25.0))
    cube.scale = (1.2, 0.9, 0.75)

    me = cube.data
    ensure_uv(cube)
    uv0 = me.uv_layers[0]
    uv0.name = "UVMap"
    uv1 = me.uv_layers.new(name="UV2")
    colour = me.color_attributes.new(name="Colour", type="FLOAT_COLOR", domain="CORNER")
    me.color_attributes.active_color = colour
    for poly in me.polygons:
        poly.use_smooth = True
    for loop in me.loops:
        vertex = me.vertices[loop.vertex_index].co
        uv0.data[loop.index].uv = ((vertex.x + 1.0) / 2.0, (vertex.y + 1.0) / 2.0)
        uv1.data[loop.index].uv = ((vertex.z + 1.0) / 2.0, (vertex.x + vertex.y + 2.0) / 4.0)
        colour.data[loop.index].color = (
            (vertex.x + 1.0) / 2.0,
            (vertex.y + 1.0) / 2.0,
            (vertex.z + 1.0) / 2.0,
            0.5 if vertex.z > 0.0 else 1.0,
        )
    for edge in me.edges:
        a = me.vertices[edge.vertices[0]].co
        b = me.vertices[edge.vertices[1]].co
        midpoint = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, (a.z + b.z) / 2.0)
        soft = abs(midpoint[0]) < 1e-6 and abs(midpoint[1] + 1.0) < 1e-6 and abs(midpoint[2] - 1.0) < 1e-6
        edge.use_edge_sharp = not soft
    me.update()
    me.materials.clear()
    me.materials.append(make_material("GeoClay", (0.2, 0.6, 0.4), 0.10, 0.55))

    bpy.context.view_layer.update()


def export_fixtures(out_dir, stem, tangents):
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
        "export_tangents": tangents,
    }
    if tangents:
        common.update({
            "export_vertex_color": "ACTIVE",
            "export_all_vertex_colors": False,
            "export_active_vertex_color_when_no_material": True,
        })
    result = {}
    for fmt, suffix in (("GLB", "glb"), ("GLTF_SEPARATE", "gltf")):
        filename = f"{stem}.{suffix}"
        path = os.path.join(out_dir, filename)
        status = bpy.ops.export_scene.gltf(filepath=path, export_format=fmt, **common)
        result[filename] = sorted(status)
    return result


def main():
    args = parse_args()
    exported = {}
    scenes = {}

    build_baseline_scene()
    exported.update(export_fixtures(args.out, "baseline_static", tangents=False))
    scenes["baseline_static"] = blender_report.scene_report("blender", bpy.app.version_string, units="metres")

    build_geometry_scene()
    exported.update(export_fixtures(args.out, "blender_geometry", tangents=True))
    scenes["geometry"] = blender_report.scene_report("blender", bpy.app.version_string, units="metres")

    report = {
        "source": "blender",
        "version": bpy.app.version_string,
        "units": "metres",
        "up_axis": "Z",
        "scenes": scenes,
        "exported": exported,
    }
    if args.report:
        os.makedirs(os.path.dirname(os.path.abspath(args.report)), exist_ok=True)
        with open(args.report, "w", encoding="utf-8") as handle:
            json.dump(report, handle, indent=2, sort_keys=True)
            handle.write("\n")
    print("blender_make_fixtures: wrote", json.dumps(exported, sort_keys=True))


if __name__ == "__main__":
    main()
