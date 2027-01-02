"""Builds the Blender-authored glTF fixtures (.glb and .gltf with an external .bin).

The baseline scene covers the static hierarchy, transforms, materials and single UV set from #2258. The geometry
scene adds #2250 attributes: two UV maps, a vertex colour attribute, and a cube shaded smooth with every edge marked
sharp except one soft edge, so the exported normals include face normals, split hard edges and one averaged normal.
The skin scene adds #2251 rigging: a three-bone armature with non-trivial rest transforms, a vertex-group weighted
mesh and a non-rest current pose exported as the joint transforms beside the bind-pose inverse bind matrices.
The morph scene adds #2252 blend shapes: a Basis plus two relative shape keys with distinct vertex movements, names and
default weights, on a mesh under a non-trivial parent and local transform, exported with normals, tangents and morph
normal/tangent deltas.
The texture scene adds #2253 image resources: a 2x2 PNG and a 2x2 JPEG generated in memory, linked to material base
colour through UV-mapped Image Texture nodes, with one PNG shared by two objects and a second PNG material using a
mirrored sampler. Exported `.gltf` files carry percent-encoded external image URIs and `.glb` files embed the images.
The material scene adds #2254 PBR materials: base colour texture with factor and alpha BLEND, packed
metallic-roughness texture channels with factors on a second UV set, base colour texture transform (Mapping scale,
offset and rotation) on a second UV set, alpha MASK cutoff on a single-sided material, emissive texture with factor
and strength, occlusion texture with strength, normal map with scale, a Background-node unlit material, and a
Principled material carrying clearcoat (with normal map), transmission, IOR, specular, sheen and anisotropy factors
plus an iridescence material that the Aztek importer reports as unsupported.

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
        help="Directory for baseline_static.*, blender_geometry.*, blender_skin.*, blender_morph.*, blender_textures.* and blender_materials.* (.glb, .gltf, .bin and external texture images).",
    )
    parser.add_argument("--report", default="", help="Optional JSON file for the source scene manifests.")
    return parser.parse_args(argv)


def make_material(name, base_color, metallic, roughness, image=None, texture_extension="REPEAT", texture_interpolation="Linear"):
    mat = bpy.data.materials.new(name)
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = next(node for node in mat.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (base_color[0], base_color[1], base_color[2], 1.0)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Alpha"].default_value = 1.0
    if image is not None:
        texture = mat.node_tree.nodes.new("ShaderNodeTexImage")
        texture.name = name + "Tex"
        texture.image = image
        texture.extension = texture_extension
        texture.interpolation = texture_interpolation
        mat.node_tree.links.new(texture.outputs["Color"], bsdf.inputs["Base Color"])
    mat.diffuse_color = (base_color[0], base_color[1], base_color[2], 1.0)
    mat.metallic = metallic
    mat.roughness = roughness
    return mat


def make_texture_image(out_dir, name, filename, file_format, pixels):
    path = os.path.join(out_dir, filename)
    image = bpy.data.images.new(name, width=2, height=2, alpha=True)
    image.pixels[:] = pixels
    image.filepath_raw = path
    image.file_format = file_format
    image.save()
    image.reload()
    image.filepath = path
    return image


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


def build_skin_scene():
    blender_report.reset_scene()

    armature_data = bpy.data.armatures.new("RigData")
    arm = bpy.data.objects.new("Rig", armature_data)
    bpy.context.scene.collection.objects.link(arm)
    arm.location = (0.25, -0.5, 0.75)
    arm.rotation_mode = "XYZ"
    arm.rotation_euler = (math.radians(10.0), math.radians(-15.0), math.radians(25.0))
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    root = armature_data.edit_bones.new("root")
    root.head = (0.0, 0.0, 0.0)
    root.tail = (0.0, 0.5, 0.25)
    root.roll = math.radians(15.0)
    mid = armature_data.edit_bones.new("mid")
    mid.head = root.tail
    mid.tail = (0.4, 1.2, 0.8)
    mid.parent = root
    mid.use_connect = True
    mid.roll = math.radians(-20.0)
    tip = armature_data.edit_bones.new("tip")
    tip.head = mid.tail
    tip.tail = (0.8, 1.8, 1.0)
    tip.parent = mid
    tip.use_connect = True
    tip.roll = math.radians(30.0)
    bpy.ops.object.mode_set(mode="OBJECT")

    ys = [0.0, 0.5, 1.1, 1.7]
    vertices = []
    for y in ys:
        for x, z in [(-0.25, -0.15), (0.25, -0.15), (0.25, 0.15), (-0.25, 0.15)]:
            vertices.append((x + 0.2 * y, y, z + 0.15 * y))
    faces = []
    for ring in range(len(ys) - 1):
        for i in range(4):
            a = ring * 4 + i
            b = ring * 4 + (i + 1) % 4
            c = (ring + 1) * 4 + (i + 1) % 4
            d = (ring + 1) * 4 + i
            faces.append((a, b, c, d))
    faces.append((3, 2, 1, 0))
    base = (len(ys) - 1) * 4
    faces.append((base, base + 1, base + 2, base + 3))

    mesh = bpy.data.meshes.new("SkinBodyMesh")
    mesh.from_pydata(vertices, [], faces)
    mesh.update()
    body = bpy.data.objects.new("SkinBody", mesh)
    bpy.context.scene.collection.objects.link(body)
    body.parent = arm
    body.matrix_parent_inverse.identity()
    body.location = (0.0, 0.0, 0.0)
    body.rotation_mode = "XYZ"
    body.rotation_euler = (0.0, 0.0, 0.0)
    body.scale = (1.0, 1.0, 1.0)

    uv0 = mesh.uv_layers.new(name="UVMap")
    for loop in mesh.loops:
        co = mesh.vertices[loop.vertex_index].co
        uv0.data[loop.index].uv = (co.x + 0.5, co.y / 2.0)
    mesh.materials.clear()
    mesh.materials.append(make_material("SkinClay", (0.55, 0.25, 0.65), 0.15, 0.45))

    groups = {name: body.vertex_groups.new(name=name) for name in ("root", "mid", "tip")}
    ring_weights = [
        {"root": 1.0},
        {"root": 0.5, "mid": 0.5},
        {"mid": 0.5, "tip": 0.5},
        {"tip": 1.0},
    ]
    for ring, weights in enumerate(ring_weights):
        for corner in range(4):
            vertex = ring * 4 + corner
            for bone, weight in weights.items():
                groups[bone].add([vertex], weight, "REPLACE")

    modifier = body.modifiers.new("Armature", "ARMATURE")
    modifier.object = arm

    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="POSE")
    root_pose = arm.pose.bones["root"]
    root_pose.rotation_mode = "XYZ"
    root_pose.location = (0.05, -0.02, 0.03)
    root_pose.rotation_euler = (math.radians(5.0), math.radians(-5.0), math.radians(10.0))
    mid_pose = arm.pose.bones["mid"]
    mid_pose.rotation_mode = "XYZ"
    mid_pose.rotation_euler = (math.radians(20.0), 0.0, math.radians(15.0))
    tip_pose = arm.pose.bones["tip"]
    tip_pose.rotation_mode = "XYZ"
    tip_pose.rotation_euler = (math.radians(-30.0), math.radians(25.0), 0.0)
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.context.view_layer.update()


def build_morph_scene():
    blender_report.reset_scene()

    root = bpy.data.objects.new("MorphRoot", None)
    root.empty_display_type = "PLAIN_AXES"
    bpy.context.scene.collection.objects.link(root)
    root.location = (0.5, -0.25, 1.0)
    root.rotation_mode = "XYZ"
    root.rotation_euler = (math.radians(20.0), math.radians(-15.0), math.radians(35.0))

    vertices = [
        (-0.5, -0.4, -0.3),
        (0.5, -0.4, -0.3),
        (0.5, 0.4, -0.3),
        (-0.5, 0.4, -0.3),
        (-0.25, -0.2, 0.4),
        (0.25, -0.2, 0.4),
        (0.25, 0.2, 0.4),
        (-0.25, 0.2, 0.4),
    ]
    faces = [
        (0, 1, 2, 3),
        (4, 7, 6, 5),
        (0, 4, 5, 1),
        (1, 5, 6, 2),
        (2, 6, 7, 3),
        (3, 7, 4, 0),
    ]
    mesh = bpy.data.meshes.new("MorphMesh")
    mesh.from_pydata(vertices, [], faces)
    mesh.update()
    mesh.validate()
    body = bpy.data.objects.new("MorphBody", mesh)
    bpy.context.scene.collection.objects.link(body)
    body.parent = root
    body.matrix_parent_inverse.identity()
    body.location = (0.25, 0.4, -0.15)
    body.rotation_mode = "XYZ"
    body.rotation_euler = (math.radians(10.0), math.radians(20.0), math.radians(-15.0))
    body.scale = (1.1, 0.9, 1.2)

    for poly in mesh.polygons:
        poly.use_smooth = True
    uv = mesh.uv_layers.new(name="UVMap")
    for loop in mesh.loops:
        co = mesh.vertices[loop.vertex_index].co
        uv.data[loop.index].uv = (co.x + 0.5, (co.y + 0.4) / 0.8)
    mesh.materials.clear()
    mesh.materials.append(make_material("MorphClay", (0.35, 0.65, 0.25), 0.10, 0.40))

    body.shape_key_add(name="Basis", from_mix=False)
    shape_keys = {
        "Swell": (
            0.35,
            [
                (-0.10, -0.05, 0.0),
                (0.10, -0.05, 0.0),
                (0.10, 0.05, 0.0),
                (-0.10, 0.05, 0.0),
                (0.05, 0.0, 0.22),
                (0.05, 0.0, 0.28),
                (0.05, 0.0, 0.18),
                (-0.05, 0.0, 0.24),
            ],
        ),
        "Shift": (
            0.60,
            [
                (0.0, 0.0, 0.08),
                (0.12, 0.04, 0.0),
                (-0.06, 0.10, 0.05),
                (0.0, -0.08, 0.0),
                (0.15, 0.0, 0.0),
                (-0.04, 0.08, 0.10),
                (0.02, -0.06, 0.06),
                (-0.08, 0.0, 0.0),
            ],
        ),
    }
    for name, (value, deltas) in shape_keys.items():
        key = body.shape_key_add(name=name, from_mix=False)
        key.value = value
        for index, delta in enumerate(deltas):
            base = vertices[index]
            key.data[index].co = (base[0] + delta[0], base[1] + delta[1], base[2] + delta[2])
    bpy.context.view_layer.update()


def build_texture_scene(out_dir):
    blender_report.reset_scene()
    os.makedirs(out_dir, exist_ok=True)
    png_pixels = [
        1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0,
        0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0,
    ]
    jpg_pixels = [
        0.8, 0.2, 0.1, 1.0, 0.1, 0.7, 0.3, 1.0,
        0.2, 0.3, 0.9, 1.0, 0.9, 0.8, 0.2, 1.0,
    ]
    png = make_texture_image(out_dir, "Checker One", "Checker One.png", "PNG", png_pixels)
    jpg = make_texture_image(out_dir, "pixel", "pixel.jpg", "JPEG", jpg_pixels)

    root = bpy.data.objects.new("TextureRoot", None)
    root.empty_display_type = "PLAIN_AXES"
    bpy.context.scene.collection.objects.link(root)
    root.location = (0.5, -0.25, 1.0)
    root.rotation_mode = "XYZ"
    root.rotation_euler = (0.0, 0.0, math.radians(20.0))

    png_mat = make_material("PngClay", (1.0, 1.0, 1.0), 0.10, 0.40, image=png, texture_extension="CLIP", texture_interpolation="Closest")
    png_mirror = make_material("PngMirror", (1.0, 1.0, 1.0), 0.15, 0.45, image=png, texture_extension="MIRROR", texture_interpolation="Linear")
    jpg_mat = make_material("JpgClay", (1.0, 1.0, 1.0), 0.20, 0.50, image=jpg, texture_extension="REPEAT", texture_interpolation="Linear")

    def cube(name, size, material, location, rotation, scale):
        bpy.ops.mesh.primitive_cube_add(size=size, enter_editmode=False, align="WORLD", location=(0.0, 0.0, 0.0), rotation=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))
        obj = bpy.context.active_object
        obj.name = name
        obj.data.name = name + "Mesh"
        obj.parent = root
        obj.matrix_parent_inverse.identity()
        obj.location = location
        obj.rotation_mode = "XYZ"
        obj.rotation_euler = tuple(math.radians(value) for value in rotation)
        obj.scale = scale
        ensure_uv(obj)
        obj.data.materials.clear()
        obj.data.materials.append(material)

    cube("PngBody", 1.2, png_mat, (0.8, 0.4, 0.2), (10.0, -5.0, 15.0), (1.1, 0.9, 1.2))
    cube("PngShared", 0.8, png_mat, (-0.7, 0.5, -0.15), (0.0, 0.0, -20.0), (0.8, 1.0, 0.9))
    cube("PngMirrorBody", 1.0, png_mirror, (0.2, -0.9, 0.35), (-8.0, 12.0, 25.0), (1.0, 0.75, 1.1))
    cube("JpgBody", 1.4, jpg_mat, (-0.4, -0.5, 1.1), (15.0, -10.0, 5.0), (0.9, 1.15, 0.7))
    bpy.context.view_layer.update()


def make_material_texture_image(out_dir, name, filename, pixels, colorspace="sRGB", alpha=True):
    path = os.path.join(out_dir, filename)
    image = bpy.data.images.new(name, width=2, height=2, alpha=alpha)
    image.colorspace_settings.name = colorspace
    image.pixels[:] = pixels
    image.filepath_raw = path
    image.file_format = "PNG"
    image.save()
    image.reload()
    image.filepath = path
    return image


def new_principled_material(name):
    mat = bpy.data.materials.new(name)
    if mat.node_tree is None:
        mat.use_nodes = True
    tree = mat.node_tree
    bsdf = next(node for node in tree.nodes if node.type == "BSDF_PRINCIPLED")
    output = next(node for node in tree.nodes if node.type == "OUTPUT_MATERIAL")
    return mat, tree, bsdf, output


def add_image_node(tree, name, image, vector_socket=None, extension="REPEAT", interpolation="Linear"):
    node = tree.nodes.new("ShaderNodeTexImage")
    node.name = name
    node.image = image
    node.extension = extension
    node.interpolation = interpolation
    if vector_socket is not None:
        tree.links.new(vector_socket, node.inputs["Vector"])
    return node


def add_mix_multiply(tree, source_socket, factor):
    node = tree.nodes.new("ShaderNodeMix")
    node.data_type = "RGBA"
    node.blend_type = "MULTIPLY"
    node.inputs[0].default_value = 1.0
    tree.links.new(source_socket, node.inputs[6])
    node.inputs[7].default_value = (factor[0], factor[1], factor[2], 1.0)
    return node.outputs[2]


def add_math_multiply(tree, source_socket, factor):
    node = tree.nodes.new("ShaderNodeMath")
    node.operation = "MULTIPLY"
    tree.links.new(source_socket, node.inputs[0])
    node.inputs[1].default_value = factor
    return node.outputs[0]


def add_uv_map(tree, name="UVMap"):
    node = tree.nodes.new("ShaderNodeUVMap")
    node.uv_map = name
    return node.outputs[0]


def add_mapping(tree, vector_socket, location, rotation_z, scale):
    node = tree.nodes.new("ShaderNodeMapping")
    node.vector_type = "POINT"
    tree.links.new(vector_socket, node.inputs["Vector"])
    node.inputs["Location"].default_value = (location[0], location[1], 0.0)
    node.inputs["Rotation"].default_value = (0.0, 0.0, rotation_z)
    node.inputs["Scale"].default_value = (scale[0], scale[1], 1.0)
    return node.outputs[0]


def add_normal_map(tree, image_node, strength):
    node = tree.nodes.new("ShaderNodeNormalMap")
    tree.links.new(image_node.outputs["Color"], node.inputs["Color"])
    node.inputs["Strength"].default_value = strength
    return node.outputs["Normal"]


def get_gltf_material_settings_group():
    name = "glTF Material Output"
    if name in bpy.data.node_groups:
        return bpy.data.node_groups[name]
    group = bpy.data.node_groups.new(name, "ShaderNodeTree")
    group.interface.new_socket("Occlusion", socket_type="NodeSocketFloat")
    thickness = group.interface.new_socket("Thickness", socket_type="NodeSocketFloat")
    thickness.default_value = 0.0
    dispersion = group.interface.new_socket("Dispersion", socket_type="NodeSocketFloat")
    dispersion.default_value = 0.0
    iridescence = group.interface.new_socket("Iridescence Factor", socket_type="NodeSocketFloat")
    iridescence.default_value = 0.0
    iridescence_min = group.interface.new_socket("Iridescence Thickness Minimum", socket_type="NodeSocketFloat")
    iridescence_min.default_value = 100.0
    group.nodes.new("NodeGroupOutput")
    group.nodes.new("NodeGroupInput")
    return group


def build_material_scene(out_dir):
    blender_report.reset_scene()
    os.makedirs(out_dir, exist_ok=True)
    rgba = make_material_texture_image(
        out_dir,
        "Pbr RGBA",
        "Pbr RGBA.png",
        [
            1.0, 0.2, 0.2, 1.0, 0.2, 1.0, 0.2, 0.75,
            0.2, 0.2, 1.0, 0.5, 0.9, 0.9, 0.2, 0.25,
        ],
    )
    mr = make_material_texture_image(
        out_dir,
        "Pbr MR",
        "Pbr MR.png",
        [
            1.0, 0.2, 0.3, 1.0, 1.0, 0.4, 0.5, 1.0,
            1.0, 0.6, 0.7, 1.0, 1.0, 0.8, 0.9, 1.0,
        ],
        colorspace="Non-Color",
    )
    normal = make_material_texture_image(
        out_dir,
        "Pbr Normal",
        "Pbr Normal.png",
        [
            0.5, 0.5, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0,
            0.5, 0.5, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0,
        ],
        colorspace="Non-Color",
        alpha=False,
    )
    emissive = make_material_texture_image(
        out_dir,
        "Pbr Emissive",
        "Pbr Emissive.png",
        [
            0.9, 0.2, 0.4, 1.0, 0.3, 0.8, 0.2, 1.0,
            0.2, 0.4, 0.9, 1.0, 0.7, 0.7, 0.2, 1.0,
        ],
    )

    root = bpy.data.objects.new("MaterialRoot", None)
    root.empty_display_type = "PLAIN_AXES"
    bpy.context.scene.collection.objects.link(root)
    root.location = (0.5, -0.25, 1.0)
    root.rotation_mode = "XYZ"
    root.rotation_euler = (0.0, 0.0, math.radians(20.0))

    # Base colour texture + factor, metallic/roughness values, normal map with scale, occlusion with strength,
    # emissive texture + factor + strength, alpha BLEND with factor, double-sided.
    core, tree, bsdf, output = new_principled_material("PbrCore")
    base_tex = add_image_node(tree, "PbrCoreBase", rgba)
    tree.links.new(add_mix_multiply(tree, base_tex.outputs["Color"], (0.8, 0.5, 0.2)), bsdf.inputs["Base Color"])
    bsdf.inputs["Metallic"].default_value = 0.35
    bsdf.inputs["Roughness"].default_value = 0.65
    tree.links.new(add_math_multiply(tree, base_tex.outputs["Alpha"], 0.8), bsdf.inputs["Alpha"])
    normal_tex = add_image_node(tree, "PbrCoreNormal", normal)
    tree.links.new(add_normal_map(tree, normal_tex, 0.5), bsdf.inputs["Normal"])
    emissive_tex = add_image_node(tree, "PbrCoreEmissive", emissive)
    tree.links.new(
        add_mix_multiply(tree, emissive_tex.outputs["Color"], (0.5, 0.25, 0.75)), bsdf.inputs["Emission Color"]
    )
    bsdf.inputs["Emission Strength"].default_value = 2.0
    settings = tree.nodes.new("ShaderNodeGroup")
    settings.node_tree = get_gltf_material_settings_group()
    separate = tree.nodes.new("ShaderNodeSeparateColor")
    tree.links.new(emissive_tex.outputs["Color"], separate.inputs[0])
    occlusion_mix = tree.nodes.new("ShaderNodeMix")
    occlusion_mix.data_type = "RGBA"
    occlusion_mix.blend_type = "MIX"
    occlusion_mix.inputs[0].default_value = 0.6
    occlusion_mix.inputs[6].default_value = (1.0, 1.0, 1.0, 1.0)
    tree.links.new(separate.outputs["Red"], occlusion_mix.inputs[7])
    tree.links.new(occlusion_mix.outputs[2], settings.inputs["Occlusion"])
    core.use_backface_culling = False
    core.surface_render_method = "BLENDED"

    # Packed metallic-roughness channels with factors on the second UV set, solid base colour.
    packed, tree, bsdf, output = new_principled_material("PbrPacked")
    bsdf.inputs["Base Color"].default_value = (0.3, 0.6, 0.9, 1.0)
    packed_uv = add_uv_map(tree, "UV2")
    mr_tex = add_image_node(tree, "PbrPackedMR", mr, vector_socket=packed_uv)
    mr_sep = tree.nodes.new("ShaderNodeSeparateColor")
    tree.links.new(mr_tex.outputs["Color"], mr_sep.inputs[0])
    tree.links.new(add_math_multiply(tree, mr_sep.outputs["Blue"], 0.7), bsdf.inputs["Metallic"])
    tree.links.new(add_math_multiply(tree, mr_sep.outputs["Green"], 0.3), bsdf.inputs["Roughness"])

    # Base colour texture transform (glTF offset [0.25, 0.5], rotation 0.5 rad, scale [1.5, 2]) on the second UV set.
    transform, tree, bsdf, output = new_principled_material("PbrTransform")
    transform_rot = 0.5
    transform_scale = (1.5, 2.0)
    transform_offset = (0.25, 0.5)
    mapping_location = (
        transform_offset[0] + transform_scale[1] * math.sin(transform_rot),
        1.0 - transform_offset[1] - transform_scale[1] * math.cos(transform_rot),
    )
    transform_uv = add_uv_map(tree, "UV2")
    mapped = add_mapping(tree, transform_uv, mapping_location, transform_rot, transform_scale)
    transform_tex = add_image_node(tree, "PbrTransformBase", rgba, vector_socket=mapped)
    tree.links.new(transform_tex.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Metallic"].default_value = 0.0
    bsdf.inputs["Roughness"].default_value = 0.5

    # Alpha MASK with cutoff, base colour factor and single-sidedness.
    mask, tree, bsdf, output = new_principled_material("PbrMask")
    mask_tex = add_image_node(tree, "PbrMaskBase", rgba)
    tree.links.new(add_mix_multiply(tree, mask_tex.outputs["Color"], (0.9, 0.8, 0.7)), bsdf.inputs["Base Color"])
    bsdf.inputs["Metallic"].default_value = 0.1
    bsdf.inputs["Roughness"].default_value = 0.7
    less = tree.nodes.new("ShaderNodeMath")
    less.operation = "LESS_THAN"
    tree.links.new(mask_tex.outputs["Alpha"], less.inputs[0])
    less.inputs[1].default_value = 0.35
    subtract = tree.nodes.new("ShaderNodeMath")
    subtract.operation = "SUBTRACT"
    subtract.inputs[0].default_value = 1.0
    tree.links.new(less.outputs[0], subtract.inputs[1])
    tree.links.new(subtract.outputs[0], bsdf.inputs["Alpha"])
    mask.use_backface_culling = True
    mask.surface_render_method = "DITHERED"

    # Unlit material (Background node) with base colour texture and factor.
    unlit = bpy.data.materials.new("PbrUnlit")
    if unlit.node_tree is None:
        unlit.use_nodes = True
    unlit_tree = unlit.node_tree
    unlit_tree.nodes.clear()
    background = unlit_tree.nodes.new("ShaderNodeBackground")
    unlit_output = unlit_tree.nodes.new("ShaderNodeOutputMaterial")
    unlit_tree.links.new(background.outputs[0], unlit_output.inputs["Surface"])
    unlit_tex = add_image_node(unlit_tree, "PbrUnlitBase", rgba)
    unlit_tree.links.new(
        add_mix_multiply(unlit_tree, unlit_tex.outputs["Color"], (0.8, 0.6, 0.4)), background.inputs["Color"]
    )
    unlit.use_backface_culling = False

    # Supported Principled extensions: clearcoat (with normal map), transmission, IOR, specular, sheen, anisotropy.
    extensions, tree, bsdf, output = new_principled_material("PbrExtensions")
    bsdf.inputs["Base Color"].default_value = (0.2, 0.4, 0.6, 1.0)
    bsdf.inputs["Metallic"].default_value = 0.0
    bsdf.inputs["Roughness"].default_value = 0.4
    bsdf.inputs["Coat Weight"].default_value = 0.8
    bsdf.inputs["Coat Roughness"].default_value = 0.2
    coat_normal_tex = add_image_node(tree, "PbrExtensionsCoatNormal", normal)
    tree.links.new(add_normal_map(tree, coat_normal_tex, 0.75), bsdf.inputs["Coat Normal"])
    bsdf.inputs["Transmission Weight"].default_value = 0.6
    bsdf.inputs["IOR"].default_value = 1.33
    bsdf.inputs["Specular IOR Level"].default_value = 0.35
    bsdf.inputs["Specular Tint"].default_value = (0.9, 0.8, 0.7, 1.0)
    bsdf.inputs["Sheen Weight"].default_value = 1.0
    bsdf.inputs["Sheen Tint"].default_value = (0.3, 0.2, 0.1, 1.0)
    bsdf.inputs["Sheen Roughness"].default_value = 0.4
    bsdf.inputs["Anisotropic"].default_value = 0.5
    bsdf.inputs["Anisotropic Rotation"].default_value = 0.125

    # Material extension the Aztek importer reports as unsupported: KHR_materials_iridescence.
    unsupported, tree, bsdf, output = new_principled_material("PbrUnsupported")
    bsdf.inputs["Base Color"].default_value = (0.5, 0.5, 0.5, 1.0)
    bsdf.inputs["Metallic"].default_value = 0.0
    bsdf.inputs["Roughness"].default_value = 0.5
    unsupported_settings = tree.nodes.new("ShaderNodeGroup")
    unsupported_settings.node_tree = get_gltf_material_settings_group()
    unsupported_settings.inputs["Iridescence Factor"].default_value = 0.5
    unsupported_settings.inputs["Iridescence Thickness Minimum"].default_value = 100.0
    bsdf.inputs["Thin Film Thickness"].default_value = 300.0
    bsdf.inputs["Thin Film IOR"].default_value = 1.3

    def cube(name, material, location, rotation, scale, second_uv=False):
        bpy.ops.mesh.primitive_cube_add(
            size=1.0, enter_editmode=False, align="WORLD", location=(0.0, 0.0, 0.0), rotation=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0)
        )
        obj = bpy.context.active_object
        obj.name = name
        obj.data.name = name + "Mesh"
        obj.parent = root
        obj.matrix_parent_inverse.identity()
        obj.location = location
        obj.rotation_mode = "XYZ"
        obj.rotation_euler = tuple(math.radians(value) for value in rotation)
        obj.scale = scale
        ensure_uv(obj)
        if second_uv:
            layer = obj.data.uv_layers.new(name="UV2")
            for loop in obj.data.loops:
                co = obj.data.vertices[loop.vertex_index].co
                layer.data[loop.index].uv = ((co.z + 0.5), (co.x + co.y + 1.0) / 2.0)
        obj.data.materials.clear()
        obj.data.materials.append(material)

    cube("CoreBody", core, (0.8, 0.4, 0.2), (10.0, -5.0, 15.0), (1.1, 0.9, 1.2))
    cube("PackedBody", packed, (-0.7, 0.6, -0.1), (0.0, 8.0, -20.0), (0.9, 1.0, 0.8), second_uv=True)
    cube("TransformBody", transform, (0.3, -0.8, 0.35), (-8.0, 12.0, 25.0), (1.0, 0.75, 1.1), second_uv=True)
    cube("MaskBody", mask, (-0.4, -0.5, 1.1), (15.0, -10.0, 5.0), (0.8, 1.15, 0.7))
    cube("UnlitBody", unlit, (1.1, -0.1, 1.0), (0.0, 0.0, 30.0), (0.7, 0.7, 0.7))
    cube("ExtensionsBody", extensions, (-1.1, -0.2, 1.2), (5.0, 0.0, -10.0), (0.75, 0.75, 0.75))
    cube("UnsupportedBody", unsupported, (0.0, 1.1, 0.4), (0.0, 15.0, 0.0), (0.6, 0.6, 0.6))
    bpy.context.view_layer.update()


def export_skin_fixtures(out_dir, stem):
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
        "export_skins": True,
        "export_influence_nb": 8,
        "export_all_influences": True,
        "export_rest_position_armature": False,
        "export_reset_pose_bones": False,
    }
    result = {}
    for fmt, suffix in (("GLB", "glb"), ("GLTF_SEPARATE", "gltf")):
        filename = f"{stem}.{suffix}"
        path = os.path.join(out_dir, filename)
        status = bpy.ops.export_scene.gltf(filepath=path, export_format=fmt, **common)
        result[filename] = sorted(status)
    return result


def export_morph_fixtures(out_dir, stem):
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
        "export_tangents": True,
        "export_morph": True,
        "export_morph_normal": True,
        "export_morph_tangent": True,
    }
    result = {}
    for fmt, suffix in (("GLB", "glb"), ("GLTF_SEPARATE", "gltf")):
        filename = f"{stem}.{suffix}"
        path = os.path.join(out_dir, filename)
        status = bpy.ops.export_scene.gltf(filepath=path, export_format=fmt, **common)
        result[filename] = sorted(status)
    return result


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

    build_skin_scene()
    exported.update(export_skin_fixtures(args.out, "blender_skin"))
    scenes["skin"] = blender_report.scene_report("blender", bpy.app.version_string, units="metres")

    build_morph_scene()
    exported.update(export_morph_fixtures(args.out, "blender_morph"))
    scenes["morph"] = blender_report.scene_report("blender", bpy.app.version_string, units="metres")

    build_texture_scene(args.out)
    exported.update(export_fixtures(args.out, "blender_textures", tangents=False))
    scenes["textures"] = blender_report.scene_report("blender", bpy.app.version_string, units="metres")

    build_material_scene(args.out)
    exported.update(export_fixtures(args.out, "blender_materials", tangents=True))
    scenes["materials"] = blender_report.scene_report("blender", bpy.app.version_string, units="metres")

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
