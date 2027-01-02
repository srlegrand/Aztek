# Blender glTF interoperability harness

Headless, reproducible two-way glTF 2.0 checks between Aztek and Blender 5.3. This is the optional companion harness
for issues #2258, #2250, #2251, #2252, #2253, #2254, #2255, #2256 and the final static matrix #2259, and uses the
Aztek validator runner and diagnostics from #2249/#2251. It covers the static baseline scene, the #2250 geometry and
vertex attribute round-trip (normals,
hard edges, tangents, colours and multiple UV sets), the #2251 skin slice (joints, vertex-group weights, bind pose,
inverse bind matrices, skeleton roots and deformation, including multiple influence sets past four influences), the
#2252 morph-target/blend-shape slice (dense and sparse POSITION/NORMAL/TANGENT deltas, target names, mesh and node
weight overrides, rest/target/morphed bounds, in-between notes and Blender shape-key round-trips), the #2253 image and
texture resource slice (Blender-authored PNG/JPEG material base-colour textures with UVs, external percent-encoded
image URIs in `.gltf`, data-URI and GLB bufferView images on import, file nodes and place2dTexture wrap/mirror
metadata, cached image bytes and deterministic missing/corrupt/unsupported diagnostics, plus Aztek export of
portable relative image URIs, embedded `.glb` images, image/texture/sampler deduplication and `-separateBuffer`), the
#2254 PBR material slice: Blender-authored base colour factor/texture with alpha BLEND, packed metallic-roughness
channels and factors on a second UV set, texture transform scale/offset/rotation on a second UV set, MASK cutoff,
single- and double-sidedness, normal map scale, occlusion strength, emissive factor/texture/strength, Background
unlit, clearcoat/transmission/IOR/specular/sheen/anisotropy and an unsupported iridescence material; and Aztek
round-trips of the #2254 synthetic material fixtures through raw glTF inspection, Khronos validation and Blender 5.3
import, the #2255 animation slice: Blender-authored multi-take NLA scenes (root TRS, skinned armature joints and
shape key weights) and Actions-mode STEP/LINEAR/CUBICSPLINE scenes, Aztek imports of the #2255 synthetic valid and
invalid animation fixtures, Aztek exports of multiple named clips with ranges, cycles, TRS, joint and morph-weight
channels, raw animation inspection, Khronos validation and Blender 5.3 import/evaluation; the #2256 scene, camera
and light slice: Blender-authored transformed empties, extras, perspective and orthographic cameras and
directional/point/spot `KHR_lights_punctual` lights, Aztek imports of the #2256 synthetic scene/camera/light valid and
invalid fixtures, Aztek exports of native, selected and metadata/visibility scene cases with raw scene/node/camera/
light inspection, Khronos validation and Blender 5.3 import of cameras, lights, empties and transforms; and the #2259
combined static matrix: a Blender-authored scene mixing transformed empties/extras, two-UV vertex-coloured hard-edge
geometry with tangents, PNG/JPEG PBR textures and materials (base colour, packed metallic-roughness on UV2, normal,
occlusion, emissive, alpha BLEND and MASK, clearcoat/transmission/IOR/specular/sheen/anisotropy), perspective and
orthographic cameras and directional/point/spot lights, imported by Aztek and re-exported to `.glb`/`.gltf` for raw
inspection, Khronos validation and Blender re-import; and the #2257/#2261 extension and compressed-asset matrix:
`KHR_mesh_quantization` export with `-quantize`/`qz` (static multi-UV/colors/normals/tangents/hierarchy/cameras/lights,
rigged skin, morph targets, UV fallback, animation, Z-up and no-mesh extension-list cases), `EXT_texture_webp` import
and export in `.glb`/`.gltf`/`-separateBuffer` with Blender WebP import and a Blender-authored WebP fixture, synthetic
extension-negotiation fixtures (malformed/duplicate/inconsistent extension lists, optional warnings, exact required
rejection for Draco/meshopt/KTX2/Basis, unmarked quantization and WebP missing/corrupt/non-WebP/undeclared diagnostics),
Blender-authored Draco and meshopt exports, and validator checks for the updated 68-file synthetic fixture manifest.
It is a local test tool; the normal Aztek build and test tools do not use Blender or Node.

## Prerequisites

- A built Aztek bundle at `build/Aztek/AppRun`. Build it from the repository root as usual (`./build.sh`, or through
  `AZTEK_CPU_SET=... tools/ci/limited-cargo.sh` for the Rust steps followed by a pool-limited CMake build).
- Blender 5.3 installed through Flatpak (`org.blender.Blender`, branch `stable`). The harness invokes it directly:
  `flatpak run --branch=stable --arch=x86_64 --command=blender org.blender.Blender --background --factory-startup ...`.
  Do not use the `/usr/bin/blender` wrapper: it drops arguments and hangs. Override the command when needed with
  `BLENDER`, split like shell words, for example:
  `BLENDER="flatpak run --branch=stable --arch=x86_64 --command=blender org.blender.Blender"` (the default) or
  `BLENDER="/path/to/blender"`.
- Node.js 20 or newer and the pinned Khronos validator package:
  `npm ci --prefix tools/gltf`.
- Python 3 for `verify.py` and `inspect_gltf.py`.

The Flatpak sandbox cannot see `/tmp`. Keep scripts, fixtures and artifacts under the repository or another home
path visible to the sandbox. The default artifact directory is `build/gltf-blender`, which is already ignored by Git.

## Run

From the repository root:

```sh
npm ci --prefix tools/gltf
./build.sh
tools/gltf/blender/run.sh
```

`run.sh` runs, in order:

1. Regenerates the Blender-authored fixtures in `build/gltf-blender/generated-fixtures` with Blender and verifies
   that they are byte-for-byte identical to the checked-in fixtures in `tools/gltf/blender/fixtures`
   (`baseline_static.*`, `blender_geometry.*`, `blender_skin.*`, `blender_morph.*`, `blender_textures.*`,
   `blender_materials.*`, `blender_animation.*`, `blender_animation_modes.*`, `blender_scene.*`,
   `blender_static_matrix.*`, `blender_webp.*`, `blender_draco.*` and `blender_meshopt.*`, including the external
   `.bin` sidecars, `Checker One.png`, `pixel.jpg`, `Pbr RGBA.png`, `Pbr MR.png`, `Pbr Normal.png`, `Pbr Emissive.png`,
   the Blender-packed `Pbr Emissive-Pbr MR.png` and `WebP Tile.webp`). It also raw-inspects the regenerated material,
   animation, scene, combined static matrix and WebP fixtures and checks the exported material, animation, camera,
   light, node-extras, visibility, WebP texture and combined static properties against `source_raw` in the manifest.
2. Imports the #2257/#2261 extension and compressed fixtures (`mesh_quantization.gltf`,
   `mesh_quantization_morph.gltf`, `webp_texture.gltf`, `compressed_optional.gltf`, `compressed_required.gltf`,
   `duplicate_extensions_used.gltf`, `required_meshopt_empty_buffer.gltf`/`.glb` and the synthetic malformed/
   duplicate/inconsistent extension, unmarked quantization and missing/corrupt/non-WebP/undeclared-WebP diagnostics
   fixtures under
   `tools/gltf/blender/fixtures/extensions/`) with Aztek `importGltf` and checks top nodes, world bounds, UV/normal
   values, blendShape/morph values, cached WebP/PNG resources and exact warning/error messages. The quantized and WebP
   fixtures are also imported into headless Blender and compared against expected bounds, UVs, normals, morph targets
   and material texture links (documenting Blender's supported `KHR_mesh_quantization` and `EXT_texture_webp` import).
3. Imports all twenty-six checked-in fixtures (`.glb` and `.gltf` for the ten Blender scenes plus `blender_webp.*`
   and the Blender-authored `blender_draco.*`/`blender_meshopt.*` compressed fixtures) with Aztek `importGltf` in
   `--batch --script` mode and checks the returned top nodes, hierarchy, world matrices, world bounds, rest/posed
   bounds, triangles, UV layers and values, colour sets and values, corner normals, hard edge flags where asserted,
   material factors and channels, joint hierarchy and transforms, skin clusters, weights, bind pose, blendShape
   targets, target names and weights, local deltas, target bounds, resource file nodes, image bytes hashes and
   dimensions, place2dTexture wrap/mirror and texture-transform metadata, shared file nodes, UV-set references,
   alpha/facedness metadata, animation character clips/ranges/channels and sampled poses, joints, bounds and morph
   weights, scene node extras and visibility, camera type/lens/sensor/aspect/clipping/forward direction, light
   type/colour/energy/range/spot cones/forward direction, and double-sidedness against the Blender source report, and
   exact import warnings (including no stale texture-channel-not-read, camera-not-read, light-not-read or
   empty-transform-not-read warnings and the deterministic unsupported-extension and lossy diagnostics).
4. Imports five #2256 synthetic scene fixtures (`ignored_cameras_lights.gltf`, `scene_nodes_metadata.gltf`,
   `cameras.gltf`, `lights_punctual.gltf` and `unsupported_scene_properties.gltf`) with Aztek `importGltf` in the
   Z-up scene and checks top nodes, object names/types/parents/world matrices, node extras and visibility, camera
   optics and clipping (including the infinite far plane), light colour/intensity/range/decay/spot angles and forward
   axes, exact deterministic warnings (21 diagnostics for the unsupported properties fixture) and the absence of
   stale camera/light/empty-transform not-read warnings.
5. Imports the #2253 synthetic resource fixtures (`external_textures.gltf`, `data_uri_image.gltf`,
   `glb_buffer_view_image.glb`, `sampler_dedup.gltf`, `missing_image.gltf`, `unreadable_image.gltf` and
   `unsupported_image.gltf`) with Aztek `importGltf` and checks top nodes, mesh counts, exact #2254 material channel
   diagnostics, file node names, cached/external image hashes and file existence, shared file nodes, place2dTexture
   wrap/mirror metadata and the deterministic missing, corrupt and unsupported diagnostics.
6. Builds the baseline scene in Aztek (`upAxis z`), exports `aztek_baseline.glb` and `aztek_baseline.gltf` with
   `exportGltf`, checks the export result counts and notes, validates them, and imports both into headless Blender to
   compare the Blender scene manifest against the baseline manifest.
7. Builds the geometry export scene in Aztek: imports the #2250 `geometry_attributes.gltf` fixture under
   `GeoExportRoot` with a non-trivial transform and adds a MEL `polyCube` (`CubeHard`) with a second UV set, vertex
   colours, hard edges and generated tangents. Exports `aztek_geometry.glb` and `aztek_geometry.gltf`, inspects the
   raw glTF accessors and buffer data, validates them, imports both into headless Blender and compares the Blender
   scene manifest and attribute values against the Aztek manifest.
8. Builds two skinned scenes in Aztek: a three-joint `SkinRoot`/`SkinMid`/`SkinTip` chain with painted weights and a
   six-joint `MultiRoot`..`MultiJ5` chain with a six-influence vertex pattern. Poses both after binding, exports
   `aztek_skin.glb`/`.gltf` and `aztek_skin_multi.glb`/`.gltf` with `exportGltf`, raw-inspects `JOINTS_n`,
   `WEIGHTS_n`, normalization, `skins`, `inverseBindMatrices` and `skeleton`, validates them, imports both formats
   into headless Blender and compares armature, joint hierarchy, weights, rest/posed bounds, materials and meshes.
9. Builds four morph export scenes in Aztek: a MEL `MorphBase` cube with the `MorphBS` blendShape targets
   `LiftTarget` and `TwistTarget` (weights `1.0` and `0.75`, plus a skipped `MidTarget` in-between) under
   `MorphExportRoot`; the same `MidTarget` in-between scene with `LiftTarget` at fractional weight `0.4` under
   `MorphExportRoot` to check the #2252 in-between base-mesh regression; the #2252 `morph_sparse_deltas.gltf` fixture
   imported under `MorphSparseRoot` with sparse POSITION/NORMAL/TANGENT target deltas; and the #2252
   `morph_node_weights.gltf` fixture under `MorphWeightsRoot` with mesh default weights and node weight overrides.
   Exports `aztek_morph.glb`/`.gltf`, `aztek_morph_in_between.glb`/`.gltf`,
   `aztek_morph_sparse.glb`/`.gltf` and `aztek_morph_node_weights.glb`/`.gltf`, raw-inspects primitive targets,
   POSITION/NORMAL/TANGENT deltas, `extras.targetNames`, mesh/node weights and sparse/dense output, validates them,
   imports all formats into headless Blender and compares shape keys, names, values, deltas, rest/target/morphed
   bounds, materials and meshes.
10. Builds the textured Aztek export scene with four UV-mapped cubes and four materials using out-of-tree PNG and
   JPEG source images (the checked-in `Checker One.png` and `pixel.jpg`). Exports `aztek_textures.glb`,
   `aztek_textures.gltf` (embedded buffer, relative percent-encoded image URI) and `aztek_textures_separate.gltf`
   (`-separateBuffer`, sibling `aztek_textures_separate.bin`), raw-inspects buffers, images, textures, samplers,
   URI safety and deduplication, validates them, imports all three into headless Blender and verifies the images load
   and each material's Base Color is linked to the right image texture with the mesh and UVs intact.
11. Imports six #2254 synthetic PBR material fixtures with Aztek `importGltf` and exports each as `.glb` and `.gltf`:
   `pbr_core_channels.gltf` (base/metal-rough/normal/occlusion/emissive, alpha BLEND, texture transform and
   doubleSided), `pbr_alpha_mask.gltf` (MASK cutoff, alpha factor, single-sided), `pbr_texture_transform_unlit.gltf`
   (unlit, transformed UV1 texture), `pbr_material_extensions.gltf` (clearcoat/transmission/IOR/specular/sheen/
   anisotropy factors and textures), `pbr_unsupported_material.gltf` (lossy channels and dropped unsupported
   extensions) and `pbr_gradient_mapping.gltf` (shared gradient image). Raw-inspects materials, texture info and
   extensions, UV transforms/factors/alpha modes/cutoff/doubleSided, resources and image bytes, validates every
   export, imports each into headless Blender and compares Blender's material graph and scene with the Aztek report.
12. Imports ten #2255 synthetic animation fixtures (the five valid TRS/morph/interpolation/multiple-take/range
    fixtures, `ignored_skin_animation.gltf` with an animated joint, `animation_step_boundaries.gltf` with float32
    STEP key times near frames 1 and 13, and the three invalid channel/accessor/target fixtures) with Aztek
    `importGltf` and checks top nodes, mesh counts, character clip names/ranges/channels, sampled takes and the exact
    deterministic animation diagnostics.
13. Exports five Aztek animation cases as `.glb` and `.gltf` with `-animation`: the imported #2255 multiple-takes,
    interpolation-modes and morph-weight fixtures, the #2255 range fixture with its `Late` clip scheduled over two
    cycles, and a MEL rig/morph/transform scene with two named clips `Walk` (two cycles) and `Wave`. Raw-inspects
    animation names, channels, samplers, targets, time ranges, key counts, interpolation and values, validates them
    and imports both formats into headless Blender to compare imported actions, objects, joints and shape key
    values against the Aztek report at the same sample steps.
14. Exports three Aztek #2256 scene cases as `.glb` and `.gltf`: `scene` (a Z-up native hierarchy with
    transformed empties, a locator, hidden marker, double-sided-false material cube, perspective and
    orthographic cameras and directional/point/spot lights exported through `RigRoot` plus explicitly
    selected empties/locator/hidden marker), `scene_selection` (explicitly selected transform-only empties,
    locator, hidden node, camera and point light with unrelated top-level objects and mesh omitted) and
    `scene_metadata` (the #2256 `scene_nodes_metadata.gltf` fixture imported and re-exported with scene
    name/extras, `KHR_node_visibility` and node extras). Raw inspection checks nodes, extras, visibility,
    cameras, lights, extensionsUsed/Required, transforms and Z-up-to-Y-up axis conversion, validates each
    output and imports both formats into headless Blender to compare empties, cameras, lights, transforms,
    bounds and material sidedness with the Aztek report (documenting Blender range/visibility limitations).
15. Imports the #2259 combined static matrix fixture (`blender_static_matrix.gltf`) with Aztek `importGltf`, hides
    `MatrixMarker`, exports `aztek_static_matrix.glb` and `aztek_static_matrix.gltf` with `exportGltf`, raw-inspects
    nodes, extras, visibility, cameras, lights, materials, textures, samplers, images, mesh attributes and tangents,
    validates both outputs and imports both into headless Blender to compare hierarchy, transforms, bounds, geometry
    attributes, material factors/channels/extensions, camera/light data and resources with the Aztek report
    (documenting the Blender range, visibility, aspect and sampler-filter limitations).
16. Runs the #2257/#2261 Aztek extension export cases as `.glb` and `.gltf`: `-quantize` of the combined static
    matrix (multi-UV/colors/normals/tangents/hierarchy/cameras/lights), `-qz` of the rigged skin scene,
    `-quantize` of the MEL morph scene (with the deterministic float-morph-position note), fallback UVs outside
    [-1, 1] (float TEXCOORD note and node scale dequantization), an animated `-quantize -animation` cube, Z-up
    `-quantize -upAxis z`, a no-mesh `-quantize` export that must not list the extension, WebP-textured exports to
    `.glb`/`.gltf`/`-separateBuffer`, WebP fixture round-trip export and optional-compression fallback export.
    Raw inspection checks `extensionsUsed`/`extensionsRequired`, byte/short/unsigned/signed component types,
    normalized flags, `byteStride`, raw integer accessor min/max bounds, decoded bounds, node dequantization
    transforms, adjusted inverse bind matrices, animation channels, WebP image bytes/mime/URI/format and absence of
    compressed extensions; each output is validated and imported into headless Blender (except the Z-up file), and
    the quantized skin exports are re-imported into Aztek to check posed bounds and weights.
17. Runs the Khronos validator in `--manifest` mode on the Blender fixture manifest (26 fixtures including the WebP
    and Blender Draco/meshopt exports), on a generated manifest covering every Aztek export (including the
    quantization and WebP export cases) and regenerated Blender outputs, on the #2257 synthetic fixture manifest
    (68 fixtures including the skin, morph, resource, PBR material, animation, scene node/camera/light, quantization,
    WebP and compressed-extension fixtures) and checks the synthetic manifest summary. It also runs file-mode
    validation on each Aztek export case and checks expected counts and issue codes.

Override paths with environment variables:

```sh
AZTEK_BIN=/path/to/Aztek/AppRun \
BLENDER="/path/to/blender" \
ARTIFACTS="$PWD/build/gltf-blender-custom" \
tools/gltf/blender/run.sh
```

To regenerate the checked-in fixtures after an intentional fixture change, use `--update-fixtures`:

```sh
tools/gltf/blender/run.sh --update-fixtures
```

Then update `tools/gltf/blender/fixtures/manifest.json` if the expected scenes or attributes changed. Without
`--update-fixtures`, the harness fails when regeneration differs from the checked-in fixtures, which keeps the
fixtures reproducible.

## What is checked

### Baseline static scene

- `FixtureRoot`: empty transform at `(0.5, -0.25, 1.0)` metres, 20 degree turn around Z.
- `Block`: 2 m cube under `FixtureRoot`, local location `(1.0, 0.5, 0.25)`, 15 degree turn around Z, scale
  `(1.2, 0.9, 0.75)`, material `Clay` (base colour `0.8, 0.25, 0.1`, metallic `0.25`, roughness `0.4`).
- `Trim`: 1 m cube under `Block`, local location `(-0.75, 0.8, 0.5)`, 35 degree turn around Z, scale
  `(0.75, 0.5, 1.25)`, material `Glossy` (base colour `0.1, 0.3, 0.8`, metallic `0.75`, roughness `0.25`).
- Both cubes have one UV set. The Blender workspace is Z-up; the harness sets Aztek's scene to Z-up with
  `upAxis -ax z` so comparisons use the same orientation. World matrices are stored as 16 column-major floats and
  compared after converting Aztek centimetres to metres.

### Geometry scene (#2250)

- `GeoRoot`: empty transform at `(0.5, -0.25, 1.25)` metres with a rotation of `(20, -15, 35)` degrees on X, Y and Z.
- `AttrCube`: 2 m cube under `GeoRoot` at `(1.0, 0.5, 0.25)`, rotation `(15, -10, 25)` degrees, scale
  `(1.2, 0.9, 0.75)`, material `GeoClay` (base colour `0.2, 0.6, 0.4`, metallic `0.1`, roughness `0.55`).
  - Two UV maps: `UVMap` (4 unique UV pairs from the cube corners) and `UV2` (6 unique pairs, distinct from `UVMap`).
  - One `FLOAT_COLOR` corner attribute `Colour` with 8 unique RGBA values from the cube corners and alpha values
    `1.0` and `0.5` (exported as normalized `COLOR_0`).
  - All faces smooth, with 11 edges explicitly marked sharp and one edge left soft. The exported corner normals have
    7 unique values: six face normals and the averaged `(0, -0.7071, 0.7071)` normal across the soft edge.
  - `TANGENT` is exported by Blender and imported by Aztek without warnings.
- The manifest compares hierarchy, world matrices, world bounds, triangle count, UV layer count and exact UV value
  sets, colour sets and values, unique corner normals and materials. `source_checks` also asserts the explicit sharp
  edge and effective hard edge counts in the Blender source mesh.

### Aztek geometry export scene (#2250)

- `GeoExportRoot`: empty at `(50, -25, 125)` cm, rotation `(20, -15, 35)` degrees.
- `geometry_attributes`: the #2250 `geometry_attributes.gltf` fixture imported under `GeoExportRoot` with local
  translation `(100, 50, 25)` cm, rotation `(15, -10, 25)` degrees and scale `(1.2, 0.9, 0.75)`. It carries the
  fixture's stored `NORMAL`, signed `TANGENT` values (`w` +1 and -1), `COLOR_0`, `TEXCOORD_0`, `TEXCOORD_1` and
  triangle indices.
- `CubeHard`: a MEL `polyCube` (200 x 100 x 50 cm) under `GeoExportRoot` with translation `(-75, 80, 50)` cm,
  rotation `35` degrees around Z and scale `(0.75, 0.5, 1.25)`, a copied and scaled second UV set, vertex colours
  with several values and alpha values, hard face normals and computed MikkTSpace tangents.
- Both meshes carry `GeoClay`. The raw glTF inspection checks nodes and parents, accessor types, counts and unique
  values for `POSITION`, `NORMAL`, `TANGENT`, `COLOR_0`, `TEXCOORD_0` and `TEXCOORD_1`, index bounds and triangle
  counts, and tangent sanity: xyz length 1, `w` magnitude 1, tangent perpendicular to normal, and the stored tangent
  sign counts (2 positive and 2 negative for `geometry_attributes`, 24 positive computed tangents for `CubeHard`).
  The `geometry_attributes` accessor values are asserted to match the input fixture exactly, including both UV sets
  and all four colour values.

### Skin scene (#2251)

- `Rig`: armature object at `(0.25, -0.5, 0.75)` metres, rotated `(10, -15, 25)` degrees on X, Y, Z, with a
  three-bone chain `root` -> `mid` -> `tip`. Bone heads, tails and rolls are non-axis-aligned: `root` from `(0, 0, 0)`
  to `(0, 0.5, 0.25)`, `mid` to `(0.4, 1.2, 0.8)` and `tip` to `(0.8, 1.8, 1.0)`, rolls 15, -20 and 30 degrees.
- `SkinBody`: a 16-vertex prism parented to `Rig`, `SkinClay` material (base colour `0.55, 0.25, 0.65`, metallic
  `0.15`, roughness `0.45`) and one UV set. Vertex groups assign four weight patterns down the prism: `root` 1.0,
  `root`/`mid` 0.5/0.5, `mid`/`tip` 0.5/0.5 and `tip` 1.0. The armature modifier deforms it.
- The exported current pose moves and rotates `root`, rotates `mid` and rotates `tip`, so current joint transforms
  differ from the bind pose stored in `inverseBindMatrices`. The source report records current (posed) bounds and
  rest bounds, current and bind joint world matrices, and per-rest-position vertex weights.
- The Aztek import report compares the same joint hierarchy, names, current/bind world matrices, skin influence list,
  max influences, weight rows, per-rest-position weights, `weight_sum_min`/`weight_sum_max`, rest/posed bounds and
  material. The expected import warnings are empty: the old "skins not read" warning and any skin/joint/weight
  diagnostics must stay absent.

### Aztek skin export scenes (#2251)

- `skin`: top-level joints `SkinRoot` -> `SkinMid` -> `SkinTip` with non-trivial local translations and rotations bound
  to `SkinBody` (24 x 120 x 20 cm `polyCube`, `SkinClay` material) with four weight patterns (`SkinRoot` 1.0,
  `SkinRoot`/`SkinMid` 0.5/0.5, `SkinMid`/`SkinTip` 0.5/0.5, `SkinTip` 1.0). Joints are posed after binding so the
  exported node transforms differ from the bind pose. The raw inspection asserts `JOINTS_0`/`WEIGHTS_0`, skin name,
  joints order, `skeleton: SkinRoot`, `inverseBindMatrices` accessor and values, weight sums 1, no negative,
  duplicate or out-of-range joint entries and no unweighted vertices. Blender imports the armature, four weight
  rows, per-position weights, rest/posed bounds, `SkinClay` material and bone hierarchy, with joint current/bind
  world matrices matching the Aztek report after Blender's bone-frame conversion.
- `skin_multi`: `MultiRoot` -> `MultiJ1` -> ... -> `MultiJ5` bound to `MultiBody` with `MultiClay` material. One
  vertex pattern carries six influences (`0.2, 0.2, 0.2, 0.2, 0.1, 0.1`), the others two. `exportGltf` notes
  `MultiBodyShape: 6 points have more than four influences; extra influences are written in
  JOINTS_1/WEIGHTS_1 and later sets, which many readers ignore` for both `.glb` and `.gltf`. Raw inspection checks
  both `JOINTS_0`/`WEIGHTS_0` and `JOINTS_1`/`WEIGHTS_1`, complete sets, `max_influences` 6, `min_weight_sum` and
  `max_weight_sum` 1, no duplicate joint indices per vertex, joint indices within the six-joint skin, and the
  `skeleton: MultiRoot` root. Blender 5.3's importer reads all six influences and joins them into six vertex groups;
  the Blender manifest still matches every rest-position weight row. The Aztek export result counts (7 nodes, 1 mesh,
  1 material, 1 skin) and >4-influence note are asserted for both formats.

### Morph scene (#2252)

- `MorphRoot`: empty transform at `(0.5, -0.25, 1.0)` metres, rotated `(20, -15, 35)` degrees on X, Y and Z.
- `MorphBody`: a wedge mesh under `MorphRoot` with local location `(0.25, 0.4, -0.15)`, rotation `(10, 20, -15)`
  degrees and scale `(1.1, 0.9, 1.2)`, one `UVMap`, `MorphClay` material and smooth normals. The mesh has a Basis and
  two relative shape keys: `Swell` at default weight `0.35` and `Shift` at default weight `0.60`, each moving every
  vertex by distinct offsets so rest, isolated-target and combined bounds differ.
- Blender exports `blender_morph.glb`/`.gltf` (`.bin` sidecar) with target names in `extras.targetNames`, mesh
  `weights`, `POSITION`/`NORMAL`/`TANGENT` deltas and base `POSITION`/`NORMAL`/`TANGENT`/`TEXCOORD_0`. The source
  report records shape key names, weights, local rest-relative deltas and isolated world bounds.
- Aztek imports both formats as a `blendShape1` deformer with targets `Swell` (weight `0.35`) and `Shift` (weight
  `0.60`). `verify.py` compares hierarchy, world matrices, current bounds, rest bounds, each target's name, weight,
  sorted unique local deltas and isolated world bounds, material factors and exact warnings. The exact warning list
  is empty, so the old "morph targets are not read" warning must not return.

### Aztek morph export scenes (#2252)

- `morph`: `MorphExportRoot` at `(50, -25, 125)` cm rotated `(20, -15, 35)` degrees; `MorphBase`, a 100 x 80 x 60 cm
  `polyCube` under it with local translation `(10, 20, -5)` cm, rotation `(5, 10, -15)` degrees and scale
  `(1.1, 0.9, 1.2)`, `MorphClay` material and UVs. `MorphBS` has targets `LiftTarget` (weight `1.0`) and
  `TwistTarget` (weight `0.75`) plus a `MidTarget` in-between at `0.5` on `LiftTarget`. `exportGltf` writes
  `extras.targetNames` `["LiftTarget", "TwistTarget"]`, mesh weights `[1.0, 0.75]`, dense `POSITION`, `NORMAL` and
  `TANGENT` deltas, and the note `MorphBS: in-between shapes of LiftTarget are left out`. Raw inspection checks node
  parents, target count/names/weights, accessor formats, dense output, nonzero delta counts and tangent deltas;
  Blender import checks shape key names, values, local deltas and rest/target/current bounds.
- `morph_in_between`: the same `MorphBase`/`MorphBS` scene as `morph`, but with `LiftTarget` weight `0.4` and the
  absolute `MidTarget` in-between at `0.5`. `exportGltf` still notes `MorphBS: in-between shapes of LiftTarget are
  left out`, keeps `extras.targetNames` `["LiftTarget", "TwistTarget"]` and mesh weights `[0.4, 0.75]`, and writes
  the hero POSITION/NORMAL/TANGENT deltas. Raw inspection asserts the base `POSITION` accessor contains exactly the
  eight rest cube corners (regression for the #2252 base-mesh corruption fixed in `cf81ed9fe`), target deltas are
  nonzero and correct and accessors remain dense. Blender import checks shape key names, values, deltas, rest bounds
  and isolated target bounds. Current weighted bounds are intentionally not compared between Aztek and Blender for
  this case because the skipped in-between shape legitimately differs from the hero-only exported morph at weight
  `0.4`.
- `morph_sparse`: `MorphSparseRoot` with a non-trivial transform and the #2252 `morph_sparse_deltas.gltf` fixture
  imported under it. `blendShape1` has targets `bump` (weight `0.5`) and `twist` (weight `0.25`). The input uses
  sparse target accessors; Aztek writes dense targets (`sparse` false) while preserving the authored `bump` POSITION,
  NORMAL and TANGENT deltas and the `twist` POSITION delta. Raw inspection checks exact authored delta rows and dense
  accessor metadata; Blender import checks shape keys, weights, deltas and bounds. This covers the sparse-import
  fixture and normal/tangent delta preservation.
- `morph_node_weights`: `MorphWeightsRoot` with the #2252 `morph_node_weights.gltf` fixture imported under it;
  `mesh_default` and `mesh_override` share the same mesh source but import with mesh default weights `[0.25, 0.75]`
  and node override weights `[0.5, 0.0]`. `exportGltf` writes one mesh per instance with those mesh weights (no
  `node.weights`), raw inspection checks both mesh weights and that node weights are absent, and Blender import checks
  both objects' `one`/`two` shape keys, values, deltas and bounds.

### Texture resource scene (#2253)

- `TextureRoot`: empty transform at `(0.5, -0.25, 1.0)` metres, 20 degree turn around Z, with four UV-mapped cubes:
  `PngBody` and `PngShared` share material `PngClay` and the same 2x2 PNG image (`Checker One.png`, image name
  `Checker One`); `PngMirrorBody` uses material `PngMirror` with the same PNG and a mirrored sampler; `JpgBody` uses
  material `JpgClay` with a 2x2 JPEG (`pixel.jpg`). The PNG and JPEG pixels are generated in memory by the fixture
  script and saved deterministically (no third-party assets).
- `PngClay` links the image texture to Base Color with `CLIP` extension (clamp both axes) and `Closest`
  interpolation (nearest mag/min filters); `PngMirror` uses `MIRROR` (mirrored repeat both axes) and `Linear`;
  `JpgClay` uses `REPEAT` and `Linear`. Blender writes `blender_textures.gltf` with external percent-encoded image
  URI `Checker%20One.png` and `pixel.jpg` plus `blender_textures.bin`, and `blender_textures.glb` with both images
  embedded as bufferView PNG/JPEG images with `mimeType`. Both files validate with 0 errors, warnings or infos
  because the material uses `TEXCOORD_0` and the exporter writes no tangents.
- The source report records the linked image name, 2x2 dimensions, loaded data and wrap/interpolation per material
  plus the image datablocks. Aztek imports both formats with top node `TextureRoot`, one mesh per cube, 12 triangles
  and one UV layer per mesh, material factors `baseColor` `[1, 1, 1]` with metallic/roughness `0.10/0.40`,
  `0.15/0.45` and `0.20/0.50`, zero material warnings, and each `standardSurface.baseColor` connected to the right
  #2254 base-colour file channel (the stale `texture channels not read` warning is gone).
- The resource report checks three file nodes (`pixel`, `Checker_One`, `Checker_One1`): `pixel` is the JPEG with the
  expected size/SHA-256 and repeat placement; `Checker_One` (clamp) and `Checker_One1` (mirror) share one image path
  and SHA-256 (external path ending `Checker One.png` for `.gltf`, cached `.png` for `.glb`) and carry
  place2dTexture `wrapU`/`wrapV`/`mirrorU`/`mirrorV` values matching clamp and mirror. No missing, unsafe,
  unsupported, sampler or image warnings appear.

### Resource fixture diagnostics (#2253)

- The synthetic resource fixtures are imported through Aztek and checked against exact warnings and resource
  reports: `external_textures.gltf` (two external PNGs including percent-encoded `textures/checker%20one.png`, clamp
  U and mirror V placement), `data_uri_image.gltf` (inline JPEG cached with `.jpg` extension and source bytes),
  `glb_buffer_view_image.glb` (PNG bufferView cached with `.png` extension and source bytes),
  `sampler_dedup.gltf` (duplicate images, equivalent samplers and repeated textures share two file nodes with one
  cached image path, plus mirror placement), and the failure fixtures `missing_image.gltf`, `unreadable_image.gltf`
  and `unsupported_image.gltf` (mesh still imports, exact deterministic image warning, material channel warning, no
  file node and no image bytes). `missing_buffer.gltf` stays covered by the Rust fixture tests and validator manifest.

### Aztek textured export scene (#2253)

- `TexExportRoot`: empty at `(50, -25, 125)` cm rotated `(20, -15, 35)` degrees, with four UV-mapped `polyCube`
  objects and four `standardSurface` materials using the out-of-tree checked-in `Checker One.png` and `pixel.jpg`
  files as file texture nodes: `PngBody` (`PngClay`, `PngTex` PNG, clamp U and mirror V), `JpgBody` (`JpgClay`,
  `JpgTex` JPEG, the same clamp/mirror sampler), `PngShared` (`PngSharedClay`, `PngSharedTex` PNG, default repeat
  sampler) and `PngShared2` (`PngShared2Clay`, `PngShared2Tex` PNG, default repeat sampler). All materials use a
  white base colour factor with metallic/roughness `0.10/0.40`, `0.20/0.50`, `0.15/0.45` and `0.25/0.35`.
- `exportGltf` writes `aztek_textures.glb`, `aztek_textures.gltf` (embedded data-URI buffer) and
  `aztek_textures_separate.gltf` with `-separateBuffer` plus sibling `aztek_textures_separate.bin`; `.glb` ignores
  the flag and keeps its BIN chunk. Raw inspection checks two images (PNG `Checker One.png` and JPEG `pixel.jpg`),
  three textures and two samplers: identical source PNGs deduplicate to one image; the clamp/mirror sampler is
  shared by PNG and JPEG; the two default-sampler PNG materials share one repeat texture. The `.gltf` exports use
  relative percent-encoded image URIs `Checker%20One.png` and `pixel.jpg` copied beside the `.gltf` from outside the
  output folder, no absolute or escaping URI, and the separate export's buffer URI is `aztek_textures_separate.bin`
  with a non-empty sibling file matching its declared byte length.
- Blender imports all three exports, resolves and loads both 2x2 images, links every material's Base Color to the
  expected image texture with its wrap/interpolation (`EXTEND` for the clamp U custom sampler, `REPEAT` for the
  default sampler; Blender models the mirrored V with UV math nodes, `Linear` interpolation) and imports the four
  meshes, transforms, bounds, UVs and material factors matching the Aztek report. The validator reports 0 errors and
  0 warnings with four `UNUSED_MESH_TANGENT` infos (one per primitive; `TEXCOORD_0` is used by the base-colour
  texture).

### Material scene (#2254)

- `MaterialRoot`: empty transform at `(0.5, -0.25, 1.0)` metres, 20 degree turn around Z, with seven UV-mapped cubes
  and seven materials. Four generated 2x2 PNG images are checked in: `Pbr RGBA.png` (sRGB, varying alpha),
  `Pbr MR.png` (Non-Color; R 1, G roughness, B metallic), `Pbr Normal.png` (Non-Color tangent normal) and
  `Pbr Emissive.png` (sRGB, shared by emission and occlusion).
- `PbrCore` (object `CoreBody`): base colour texture multiplied by factor `[0.8, 0.5, 0.2]` through a Mix multiply
  node, metallic `0.35`, roughness `0.65`, alpha texture multiplied by `0.8` for `alphaMode` BLEND,
  normal map `Pbr Normal` with scale `0.5`, emissive texture multiplied by `[0.5, 0.25, 0.75]` with Emission Strength
  `2.0`, occlusion texture `Pbr Emissive` through a Mix-with-white factor `0.6` on the `glTF Material Output` group's
  Occlusion input, and double-sidedness.
- `PbrExtensions` (`ExtensionsBody`): clearcoat weight `0.8` and roughness `0.2` with a clearcoat normal map scale
  `0.75`, transmission `0.6`, IOR `1.33`, specular IOR level `0.35` (specularFactor `0.7`) and specular tint
  `[0.9, 0.8, 0.7]`, sheen tint `[0.3, 0.2, 0.1]` with weight `1.0` and roughness `0.4`, anisotropic strength `0.5`
  and rotation `0.125` turns (`0.7854` rad), double-sided.
- `PbrMask` (`MaskBody`): base colour texture multiplied by `[0.9, 0.8, 0.7]`, metallic `0.1`, roughness `0.7`,
  alpha clip `1 - (alpha < 0.35)` for `alphaMode` MASK with `alphaCutoff` `0.35`, and backface culling enabled
  (single-sided, `doubleSided` false).
- `PbrPacked` (`PackedBody`): base colour `[0.3, 0.6, 0.9]`, packed `Pbr MR` on the second UV set (`UV2` ->
  `TEXCOORD_1`) with Blue -> metallic multiplied by `0.7` and Green -> roughness multiplied by `0.3`, double-sided.
- `PbrTransform` (`TransformBody`): base colour texture on `UV2` through a `POINT` Mapping node chosen so the glTF
  `KHR_texture_transform` exports offset `[0.25, 0.5]`, rotation `0.5` rad and scale `[1.5, 2.0]` with `texCoord` 1;
  metallic `0`, roughness `0.5`, double-sided.
- `PbrUnlit` (`UnlitBody`): Background shader linked to the Material Output Surface with the base colour texture
  multiplied by `[0.8, 0.6, 0.4]`, exported as `KHR_materials_unlit` with double-sidedness.
- `PbrUnsupported` (`UnsupportedBody`): Principled material carrying `KHR_materials_iridescence` (factor `0.5`,
  thickness maximum `300` from Blender's Thin Film Thickness) so the #2254 importer's unsupported-extension
  diagnostic is exercised.
- The material fixtures are exported as `blender_materials.glb` and `blender_materials.gltf` plus
  `blender_materials.bin` with tangents enabled (the core and clearcoat normal maps require a tangent space).
  Blender writes `extensionsRequired: ["KHR_texture_transform"]`, ten `extensionsUsed` entries, four images, nine
  textures and one sampler; `.gltf` uses percent-encoded external URIs (`Pbr%20RGBA.png`, `Pbr%20MR.png`,
  `Pbr%20Normal.png`, `Pbr%20Emissive.png`) and `.glb` embeds the PNGs as bufferView images with `mimeType`.
  Raw inspection (`source_raw`) checks all seven materials' factors, alpha modes/cutoff, doubleSided, texture
  references/transforms/UV sets, normal scale, occlusion strength, emissive factor/strength and extension details.
- Blender source report (`source_materials`) checks the linked Image Texture/Mapping/UV Map/Normal Map/Mix/Math
  nodes, `glTF Material Output` occlusion strength/texture, emission and strength, alpha mode/factor/cutoff, unlit
  Background colour factor/texture and the extension values. Aztek import checks every material graph: the
  standardSurface/surfaceShader node type, factor attributes, multiplyDivide factor/texture connections, reverse
  nodes for opacity, tangent-space `bump2d` depth and file, `gltfAlphaMode`/`gltfAlphaCutoff`,
  `gltfEmissiveStrength`/`gltfOcclusionStrength`, extension attributes and texture connections, file node/place2d
  placement metadata, `uvSet` binding and shape `doubleSided` flags.
- Expected Aztek import warnings are exactly four: PbrCore's occlusion is stored on the non-rendered `occlusion`
  attribute, PbrMask's MASK cutoff is preserved for export but not applied by the renderer, PbrUnlit's Blender
  exporter writes non-default metallic/roughness factors (`0`/`0.9`) which the unlit importer reports as ignored
  non-base channels, and PbrUnsupported's `KHR_materials_iridescence` extension is not read. No
  `texture channels not read` warning remains.

### Aztek PBR material export scenes (#2254)

- Six export cases import the #2254 synthetic fixtures with Aztek and export each as `.glb` and `.gltf`:
  - `pbr_core` (`pbr_core_channels.gltf`): base colour factor/texture with transform scale `[2, 3]`, offset
    `[0.1, 0.2]` and rotation `0.5` rad, metallic `0.7`/roughness `0.3` from packed `pixel.jpg` B/G channels,
    normal map scale `0.5`, occlusion strength `0.6`, emissive factor `[0.25, 0.5, 0.75]` texture and
    `KHR_materials_emissive_strength` `2.0`, BLEND alpha `0.75`, doubleSided true and the clamp/mirror MR sampler.
  - `pbr_alpha_mask` (`pbr_alpha_mask.gltf`): MASK cutoff `0.3`, base colour factor alpha `0.6`, metallic `0`,
    roughness `0.8`, single-sided.
  - `pbr_unlit` (`pbr_texture_transform_unlit.gltf`): surfaceShader unlit export with `KHR_materials_unlit`,
    base colour factor `[0.2, 0.4, 0.6]`, texture transform scale `[1.5, 1.5]`, offset `[0.25, 0.5]`, rotation
    `1.0472` rad on `TEXCOORD_1` and doubleSided true.
  - `pbr_extensions` (`pbr_material_extensions.gltf`): clearcoat, transmission, IOR, specular, sheen and anisotropy
    extensions with their factors and texture channels/normal scale, anisotropy rotation `0.7854` rad and single-sided
    shape (fixture omits `doubleSided`).
  - `pbr_unsupported` (`pbr_unsupported_material.gltf`): unsupported iridescence/vendor extensions dropped on import,
    OPAQUE alpha factor normalised to `[0.5, 0.5, 0.5, 1.0]`, second primitive's unlit material exported with
    `KHR_materials_unlit` and its non-base normal/emissive channels dropped.
  - `pbr_gradient` (`pbr_gradient_mapping.gltf`): shared 4x1 gradient PNG used by base colour and packed
    metallic-roughness, exported as one image/texture with exact source bytes.
- Raw inspection checks each export's `extensionsUsed`, `extensionsRequired`, material factors, texture references
  (image names/URIs, SHA-256, format, dimensions, sampler wrap/mirror, texCoord, texture transforms, normal scale,
  occlusion strength), extension objects, alpha mode/cutoff, doubleSided and resource image dedup; `.gltf` images are
  copied beside the file with relative percent-encoded URIs and `.glb` images are embedded bufferViews. The Aztek
  export report material graph (base colour multiplyDivide factor and file, packed metal/rough factors, normal
  bump2d, occlusion attribute, emission/strength metadata, reverse opacity chain, extension attributes and channels)
  is checked against the imported fixtures, and Blender's imported scene, transforms, bounds, meshes, materials,
  loaded images and material node graph (base colour and channel textures, factors, alpha mode/cutoff, doubleSided
  via backface culling, normal map strength, occlusion group strength/texture, emission strength/factor/texture,
  clearcoat/transmission/IOR/specular/sheen/anisotropy sockets and textures, unlit Emission graph, and Mapping/UV
  Map nodes) are checked against both the Aztek report and explicit expectations. The `pbr_extensions` checks guard
  the base-colour/transmission separation regression fixed in #2254 follow-up `33c2aec36`.

### Animation scenes (#2255)

- `animation`: a Blender scene at 24 fps over frames 1..25 with two NLA takes merged by track name across owners:
  `Idle` (frames 1..25) and `Wave` (frames 1..13). `AnimRoot` animates location, rotation and scale; the `AnimRig`
  armature has bones `base` and `bend` with pose translation and rotation; `AnimBody` is skinned to the armature;
  `AnimFace` has two shape keys `Smile` and `Puff` with animated values. Blender exports `blender_animation.glb` and
  `blender_animation.gltf` with `export_animation_mode="NLA_TRACKS"`, which samples each track per frame as LINEAR
  channels named after the track. The source report samples each take at steps `[0,6,12,18,24]` (`Idle`) and
  `[0,3,6,9,12]` (`Wave`) with object world matrices and bounds, joint-frame bone matrices and shape key weights.
- `animation_modes`: a Blender scene with Actions-mode animations exported with `export_animation_mode="ACTIONS"` and
  `export_force_sampling=False`. Three boxes (`StepBox`, `LinearBox`, `CubicBox`) animate location, rotation and scale
  with CONSTANT/LINEAR/BEZIER keys (`StepSlide`, `LinearSlide`, `CubicSlide`); three morph meshes (`StepMorph`,
  `LinearMorph`, `CubicMorph`) animate one shape key with the same three interpolation modes (`StepSwell`,
  `LinearSwell`, `CubicSwell`); three armatures with one bone each (`step_bone`, `linear_bone`, `cubic_bone`) animate
  bone translation and rotation (`StepJoint`, `LinearJoint`, `CubicJoint`). Blender exports the STEP/LINEAR/
  CUBICSPLINE samplers from keyframe interpolation. The source report samples every take at steps `[0,6,12,18,24]`.
- Aztek imports both `.glb` and `.gltf` formats of both scenes with `importGltf`. The import checks clip names,
  effective ranges, source ranges, enabled/track state, character channels, exact warnings and, for each take, sampled
  object transforms, joint matrices, non-skinned bounds and morph weights against the Blender source report.
  Tolerances: translation `4e-3` m, scale `4e-3`, rotation matrix `6e-2`, bounds `6e-2` m, morph weights `2e-3`
  (LINEAR/CUBICSPLINE Euler F-curves in Blender interpolate components while glTF quaternion samplers slerp).
- The synthetic #2255 animation fixtures in `crates/aztek_host/tests/fixtures/gltf` cover TRS, morph weights, STEP/
  LINEAR/CUBICSPLINE, multiple takes with generated names, offset ranges, joint animation, float32 STEP key times
  near integer frame boundaries (`animation_step_boundaries.gltf`) and the three invalid channel/accessor/target
  diagnostics. They are imported with Aztek and checked for clip ranges/channels and exact warnings, and all 68
  fixtures are checked by the Khronos validator in `--manifest` mode.

### Aztek animation exports (#2255)

Five export cases exercise `exportGltf -animation`, one character per scene, with named clips, ranges, cycles, TRS,
joint/skin and morph-weight channels:

- `animation_takes`: imports `animation_multiple_takes.gltf` and exports `Walk` (12 frames), `Run` (18 frames) and
  `Take 003` (24 frames) as LINEAR `.glb` and `.gltf` animations with the original source ranges and node targets.
- `animation_modes`: imports `animation_interpolation_modes.gltf` and exports `Interp` (translation, rotation, scale)
  and `CubicSpin` (rotation) resampled once per frame to LINEAR.
- `animation_morph`: imports `animation_morph_weights.gltf` and exports `Pulse` and `CubicPulse` as morph-weight
  channels sampled once per frame.
- `animation_range_cycle`: imports `animation_range.gltf`, schedules `Late` with `postCycle=2` and exports 49 frames
  from 0 to 2 seconds (the clip range is frames 12..60).
- `animation_clips`: MEL scene with `ClipHero` character over `ClipProp` TRS, `ClipElbow` joint translation/rotation
  (skinned `ClipArm`) and `ClipFace` morph weights (`ClipMorph` targets `SmileT`/`PuffT`). `Walk` spans frames 1..21
  with `postCycle=2` (21 samples) and `Wave` spans frames 1..11 (11 samples); both are exported as named LINEAR
  animations over 3 meshes, 6 nodes and 1 skin.

Raw inspection records every animation name, channel target node/path, sampler interpolation, input/output counts,
time range, key count and first/last values, plus whether each target is a joint or has morph targets. Exports are
checked by the Khronos validator and imported into headless Blender; `verify.py` checks imported action names and
compares sampled object transforms, joint matrices, non-skinned bounds and shape key values against the Aztek report
at the same clip steps. The export actions run before the Aztek report is built so the harness does not leave a bind
pose restored before the clip sampler runs.

### Scene, camera and light scene (#2256)

- `SceneRoot`: empty transform at `(0.75, -0.5, 1.25)` metres, rotation `(15, -10, 25)` degrees, extras
  `{"role": "root", "level": 2}`. Its children are:
  - `SceneChildEmpty`: empty at local `(0.2, 0.3, 0.4)`, rotated 30 degrees around Y, extras `{"tag": "child"}`,
    with `SceneChildLeaf` empty at local `(0, 0, 0.25)`.
  - `SceneMarker`: empty at local `(0.5, -0.5, 0.2)`, rotated -10 degrees around Z.
  - `SceneBody`: cube scaled `(1.2, 0.8, 0.6)` at local `(1.0, -0.5, 0.25)`, rotated 15 degrees around Z, one UV map,
    material `SceneClay` (base colour `0.3, 0.55, 0.7`, metallic `0.2`, roughness `0.45`, backface culling on so
    `doubleSided` is false) and extras `{"part": "body"}`.
  - `PerspCam`: perspective camera at `(0.4, -0.8, 0.6)`, rotation `(65, -10, 35)` degrees, lens 42 mm, sensor
    36 x 24 mm with horizontal fit, clip 0.2..180 m, camera data extras `{"lensTag": "wide"}` and node extras
    `{"nodeCam": true}`. The scene render resolution is 1500 x 1000 (aspect 1.5) so the exported `yfov` matches the
    42 mm / 24 mm vertical sensor exactly and Aztek's focal length maps back to 42 mm.
  - `OrthoCam`: orthographic camera at `(-0.8, 0.4, 0.5)`, rotation `(30, 15, -25)` degrees, `ortho_scale` 6.5 m,
    clip 0.5..80 m, camera data extras `{"kind": "plan"}`.
  - `SunLight`: directional light at `(0, 1, 2)`, rotation `(-50, 25, 0)` degrees, colour `(1, 0.85, 0.7)`, energy
    2.5 W, light data extras `{"role": "key"}`.
  - `BulbLight`: point light at `(1.5, -1, 2.2)`, colour `(0.3, 0.6, 0.9)`, energy 12 W, custom cutoff distance
    5.5 m (`KHR_lights_punctual` range 5.5), light data extras `{"role": "fill"}`.
  - `ConeLight`: spot light at `(-1.2, 0.6, 1.6)`, rotation `(20, 0, 15)` degrees, colour `(1, 0.4, 0.2)`, energy
    7.5 W, custom cutoff distance 9 m, spot size 60 degrees and blend 0.25 (inner 22.5 degrees, outer 30 degrees),
    light data extras `{"role": "rim"}`.
- Blender exports `blender_scene.glb`/`.gltf` with `export_cameras`, `export_lights` and `export_extras` enabled.
  Its default SPEC lighting conversion writes intensity `energy * 683` for directional lights and
  `energy * 683 / (4 pi)` for point and spot lights (1707.5, 652.216957 and 407.635598), writes `KHR_lights_punctual`
  in both `extensionsUsed` and `extensionsRequired`, and writes external camera/light data custom properties as
  camera/light `extras` and object custom properties as node `extras`. Blender's glTF exporter has no
  `KHR_node_visibility` option, so visibility is not representable in the Blender-authored fixture (the #2256
  synthetic and Aztek export cases cover `KHR_node_visibility`).
- `source_raw` checks the generated `.glb`/`.gltf` scene name, node names/parents/extras/visibility, transforms,
  camera and light arrays, and extension lists. Aztek imports both formats in the Z-up scene and checks hierarchy,
  names, world matrices, bounds, material factors and `doubleSided` false, camera type/name/lens/film back/clip/
  extras/forward direction, light type/name/colour/energy/range/spot inner and outer cone angles/forward direction/
  extras against the Blender source with no warnings and with the stale camera/light/empty-transform not-read warning
  guards active.

### Aztek scene, selection and metadata exports (#2256)

- `scene`: Z-up Aztek scene built with `RigRoot` empty at `(75, -50, 125)` cm rotated `(15, -10, 25)` degrees,
  `RigMesh` cube (`120 x 80 x 60` cm, scale `(1.2, 0.8, 0.6)`, rotation 15 degrees around Z, `SceneClay` shape
  `doubleSided` false), child empty `RigEmpty` with nested `RigEmptyLeaf`, locator `RigMarker`, hidden empty
  `HiddenMarker` (`visibility` false), an empty branch `EmptyBranch` with `EmptyBranchLeaf`, perspective camera
  `PerspCam` (lens 42 mm, film back 1.41732 x 0.94488 in, clip 20..18000 cm, camera extras), orthographic camera
  `OrthoCam` (width 650 cm, clip 50..8000 cm, camera extras), directional `SunLight`, point `BulbLight` (custom
  `gltfLightRange` 550 cm, decaying rate 2) and spot `ConeLight` (range 900 cm, cone angle 45 degrees and penumbra
  7.5 degrees, decay rate 2), plus unselected top-level `UnrelatedTop`/`UnrelatedChild`. Exporting `RigRoot` with the
  explicitly selected transform-only empties/locator/hidden marker includes all hierarchy nodes, writes both
  `KHR_lights_punctual` and `KHR_node_visibility` in `extensionsUsed` (not required), omits `UnrelatedTop` silently
  and `EmptyBranch` with the deterministic note `EmptyBranch: has no meshes, cameras or lights under it, so it was
  left out`. Raw inspection asserts node names/parents/extras/visibility, transforms (including Z-up to Y-up
  translation and semantic camera/light orientation conversion), camera optics, light values/ranges/spot cones and
  extension lists; Blender import checks the same hierarchy, matrices, material factors/double-sidedness, camera
  type/lens/sensor/clipping/orientation, light type/colour/energy/spot angles/orientation and extras.
- `scene_selection`: top-level selected empty `SelectedEmpty` with nested `SelectedEmptyChild`, locator
  `SelectedLocator`, hidden `SelectedHidden`, perspective camera `SelectedCam` (lens 35 mm, clip 10..5000 cm) and
  point light `SelectedLight` (range 400 cm, decay 2) exported by explicit object names while unselected top-level
  empty `UnselectedTop` and mesh `UnselectedMesh` are omitted. Raw inspection asserts the exact six node names,
  five scene roots, hierarchy, extras, hidden visibility, camera/light values and `extensionsUsed`; Blender imports
  the empties, camera and light and compares them with the Aztek report.
- `scene_metadata`: imports the #2256 `scene_nodes_metadata.gltf` fixture (scene name `Main Scene`, scene extras
  `{"sceneTag": "main", "count": 2}`, hidden hierarchy via `KHR_node_visibility`, nested node extras, default-scene
  selection diagnostics) and re-exports `root`, `hidden_group`, `hidden_marker` and `empty_root`. Raw inspection
  asserts scene name/extras, node names/hierarchy/extras/visibility, transform values and `KHR_node_visibility` in
  `extensionsUsed`; Blender imports the objects and compares their transforms/bounds.
- Z-up conversion: the native `scene` and `scene_selection` actions start in Aztek's Z-up scene (`upAxis z`) and
  export Y-up glTF by default. Raw node translations follow `(x, z, -y)` metres and camera/light nodes keep their
  semantic local -Z direction (spherical lights carry the basis quarter turn as Blender's exporter does), and the
  Blender import recovers the original Z-up world matrices, camera clipping/optics and camera/light forward
  directions. `scene_metadata` round-trips the fixture imported into the Z-up scene back to its original Y-up file
  transforms.

### #2256 synthetic scene fixtures

- `ignored_cameras_lights.gltf` (perspective camera and point light beside a triangle) imports all three top nodes
  as mesh/camera/light with zero warnings; the old camera and light not-read warnings must not return.
- `scene_nodes_metadata.gltf` imports the default scene roots `root`/`empty_root` and descendants with transforms,
  extras and `KHR_node_visibility` visibility, skips `alt_mesh` and `orphan_node`, and diagnoses the skipped second
  scene and two out-of-scene nodes exactly.
- `cameras.gltf` imports perspective, orthographic and infinite-far-plane cameras with focal length/film back/
  aspect/clip/extras/forward direction converted into the Z-up scene.
- `lights_punctual.gltf` imports directional, point and spot lights with colour, intensity, ranges (cm), spot
  `coneAngle`/`penumbraAngle`, inverse-square decay, extras and Z-up forward axes; both files validate with 0 issues.
- `unsupported_scene_properties.gltf` produces the exact 21 deterministic warnings for unsupported camera/light
  types, invalid optics/light properties, inverted spot angles, invalid node references, invalid visibility and the
  vendor extension, while the valid camera/light on `good_cam_light` and the clamped/defaulted lights still import.
- `scene_fixtures` entries in `tools/gltf/blender/fixtures/manifest.json` also check object names/checks, counts,
  world matrices, camera/light fields and warning lists; `verify.py import` enforces the stale-warning guards on
  every fixture import.

### Combined static matrix scene (#2259)

`blender_static_matrix.glb` and `blender_static_matrix.gltf` (plus `.bin` and the Blender-packed
`Pbr Emissive-Pbr MR.png`) put all static slices in one Blender-authored scene:

- `MatrixRoot`: empty at `(0.6, -0.35, 1.15)` metres, rotation `(12, -8, 28)` degrees, extras
  `{"role": "matrix", "level": 3}`. Its children are `MatrixChildEmpty` at local `(0.15, 0.25, 0.35)` rotated 25
  degrees around Y with extras `{"tag": "child"}` and child `MatrixChildLeaf` at `(0, 0, 0.2)`, `MatrixMarker` at
  `(0.45, -0.4, 0.25)` rotated -15 degrees around Z with extras `{"marker": true}`, four mesh cubes, two cameras and
  three lights.
- `MatrixBody`: cube scaled `(1.1, 0.85, 0.7)` at `(0.8, -0.4, 0.2)`, rotated `(12, -8, 25)` degrees, with two UV
  sets (`UVMap` per-face authored so the top face V spans 1..2 and shares the soft edge UV row/orientation with the
  -Y face, and `UV2`), a `FLOAT_COLOR` corner `Colour` attribute with eight RGBA values and alpha 0.5/1.0, all faces
  smooth with 11 sharp edges and one soft edge, and material `MatrixPbr`: `Pbr RGBA` base colour times
  `[0.8, 0.5, 0.2]` with alpha BLEND factor 0.8, packed `Pbr MR` on `UV2` with metallic/roughness 0.35/0.65, `Pbr
  Normal` normal map scale 0.5, `Pbr Emissive` occlusion strength 0.6, emissive `Pbr Emissive` times
  `[0.5, 0.25, 0.75]` with strength 2.0 and double-sidedness. Because the material has both occlusion and
  metallic-roughness textures, Blender 5.3 packs occlusion R and MR G/B into the deterministic
  `Pbr Emissive-Pbr MR.png` image referenced by both channels.
- `MatrixExtBody`: cube with material `MatrixExtensions`: `pixel.jpg` base colour times `[0.2, 0.4, 0.6]`, clearcoat
  weight 0.8/roughness 0.2 with the shared `Pbr Normal` coat normal map scale 0.75, transmission 0.6, IOR 1.33,
  specular factor 0.7 and tint `[0.9, 0.8, 0.7]`, sheen weight 1.0/tint `[0.3, 0.2, 0.1]`/roughness 0.4, anisotropy
  strength 0.5/rotation 0.125 turns, double-sided.
- `MatrixMaskBody`: cube with material `MatrixMask`: shared `Checker One.png` base colour through a CLIP/Closest
  sampler times `[0.9, 0.8, 0.7]`, metallic 0.1, roughness 0.7, alpha MASK cutoff 0.35 and single-sidedness.
- `MatrixSharedBody`: cube with material `MatrixShared`: the same `Checker One.png` through a MIRROR/Linear sampler,
  white factor, metallic 0.25 and roughness 0.35.
- `MatrixPerspCam`: perspective camera, lens 42 mm, sensor 36 x 24 mm horizontal fit, clip 0.25..140 m, data extras
  `{"lensTag": "matrix"}` and node extras `{"nodeCam": true}`; `MatrixOrthoCam`: orthographic camera, `ortho_scale`
  5.5 m, clip 0.4..70 m, data extras `{"kind": "plan"}`. The scene resolution is 1500 x 1000 (aspect 1.5).
- `MatrixSunLight`: directional light at energy 2.2 W, colour `(1, 0.88, 0.72)`, extras `{"role": "key"}`;
  `MatrixBulbLight`: point light at 9.5 W, colour `(0.35, 0.6, 0.9)`, custom range 4.5 m, extras
  `{"role": "fill"}`; `MatrixConeLight`: spot light at 6.5 W, colour `(1, 0.45, 0.25)`, range 7.5 m, spot size 55
  degrees, blend 0.3 (inner 19.25, outer 27.5 degrees), extras `{"role": "rim"}`.
- Blender exports both formats with tangents, active vertex colours, cameras, lights and extras: six images, eight
  textures, three samplers, `extensionsUsed` `KHR_materials_clearcoat`, `KHR_materials_transmission`,
  `KHR_materials_emissive_strength`, `KHR_materials_specular`, `KHR_materials_anisotropy`, `KHR_materials_ior`,
  `KHR_lights_punctual` and `KHR_materials_sheen`, with `KHR_lights_punctual` required. The validator reports 0
  errors, 0 warnings and 3 infos (`UNUSED_MESH_TANGENT` on the two meshes without normal maps and one `NODE_EMPTY`).
- Aztek imports both formats with top node `MatrixRoot`: 13 objects, 2 cameras, 3 lights, 4 meshes, exact hierarchy,
  world matrices, bounds, UV/colour/normal sets for `MatrixBody`, hard edge counts (`MatrixBody` 22, the other cubes
  24), double-sided flags, the four material graphs (base colour factors/textures, UV2 metallic-roughness on
  `uvSet1`, normal bump depth 0.5 and 0.75, occlusion/emissive channels, alpha BLEND/MASK metadata and extension
  attributes), eight file nodes (shared `Checker One` clamp/mirror placements and shared combined MR/occlusion image
  with separate default/`uvSet1` file nodes), camera/lens/clip/extras/forward and light colour/intensity/range/spot
  cone/extras, with exactly the two deterministic #2254 warnings (occlusion not applied, MASK cutoff not applied).
- The `static_matrix` Aztek export imports that fixture, hides `MatrixMarker` to exercise `KHR_node_visibility`, and
  writes `aztek_static_matrix.glb`/`.gltf` (13 nodes, 4 meshes, 4 materials, 7 textures, 2 cameras, 3 lights, no
  notes). Raw inspection checks extension lists, node extras/visibility/transforms, cameras, lights, materials and
  extensions, resources and image hashes, mesh attributes and tangent unit/perpendicularity checks; the validator
  reports 0 errors, 0 warnings and 4 infos (`UNSUPPORTED_EXTENSION` for `KHR_node_visibility`, two
  `UNUSED_MESH_TANGENT` and one `NODE_EMPTY`). Blender imports both formats and compares hierarchy, transforms,
  bounds, geometry attributes, material factors/channels/extensions, camera/light data and loaded resources against
  the Aztek report, with `blender_visibility_ignored` (`MatrixMarker`) and `blender_light_range_ignored`
  (`MatrixBulbLight`, `MatrixConeLight`) documenting the Blender importer limits and `MatrixMask`'s Closest filter
  becoming Linear because Aztek does not store sampler filters.

### Final static matrix (#2259)

The final static matrix runs every static slice in both directions and keeps the non-static skin, morph and
animation slices as regression coverage:

| Static area | Blender to Aztek fixtures and checks | Aztek to Blender exports and checks | Combined #2259 coverage |
| --- | --- | --- | --- |
| Mesh geometry and attributes | `blender_geometry.*`, `blender_static_matrix.*` import with normals, hard edges, two UV sets, vertex colours and tangents; `blender_geometry` source checks 11 sharp edges and 7 unique normals | `aztek_geometry.*`, `aztek_static_matrix.*` raw accessor/tangent inspection, Blender import manifest and validator | `MatrixBody` carries two UV sets, vertex colours, hard/soft edges, 7 unique normals and tangents beside a normal-mapped PBR material |
| Images, textures and resources | `blender_textures.*`, `blender_materials.*`, `blender_static_matrix.*` and the #2253 synthetic resource fixtures cover PNG/JPEG, embedded GLB bufferView, data URIs, percent-encoded external URIs, shared/deduplicated images, clamp/mirror/repeat samplers, place2dTexture metadata, missing/unreadable/unsupported diagnostics | `aztek_textures.*` (including `-separateBuffer`), `aztek_pbr_*.*`, `aztek_static_matrix.*` raw buffer/image/texture/sampler/URI safety checks, Blender image loading and validator | Combined fixture shares `Checker One.png` across MASK and MIRROR materials, shares `Pbr Normal` across base and clearcoat normal maps, uses PNG RGBA/MR/normal/emissive plus JPEG base colour and a Blender-packed ORM PNG; Aztek exports seven textures and portable relative/embedded images |
| PBR materials | `blender_materials.*`, `blender_static_matrix.*` and the #2254 synthetic PBR fixtures cover factors, textures, UV sets, texture transforms, alpha BLEND/MASK, double-sidedness, normal/occlusion/emissive channels and clearcoat/transmission/IOR/specular/sheen/anisotropy | `aztek_pbr_core`, `pbr_alpha_mask`, `pbr_unlit`, `pbr_extensions`, `pbr_unsupported`, `pbr_gradient` and `aztek_static_matrix.*` raw material/extension checks, Blender graph checks and validator | Combined fixture puts core PBR on `MatrixBody` (MR on UV2), extensions on `MatrixExtBody`, MASK on `MatrixMaskBody` and shared texture on `MatrixSharedBody`; Aztek export preserves all four material graphs and extensions |
| Scene nodes, empties, cameras and lights | `blender_scene.*`, `blender_static_matrix.*` and the #2256 synthetic scene fixtures cover hierarchy, extras, `KHR_node_visibility`, perspective/orthographic cameras, `KHR_lights_punctual` types/ranges/cones and Z-up conversion | `aztek_scene`, `aztek_scene_selection`, `aztek_scene_metadata` and `aztek_static_matrix.*` raw node/camera/light checks, Blender import and validator | Combined fixture places four meshes, nested empties, two cameras, three lights and extras under one transformed root; Aztek export adds a hidden marker and preserves the full hierarchy, cameras, lights and extras |
| Validator coverage | Blender fixture manifest (`tools/gltf/blender/fixtures/manifest.json`, 26 fixtures including the WebP and Blender Draco/meshopt fixtures), regenerated Blender outputs and synthetic #2249-#2257 manifest (68 fixtures) | Generated exports manifest and per-case file-mode validation for every Aztek export including `aztek_static_matrix.*`, the quantization cases and the WebP/compressed-fallback cases | All expected-valid files have 0 errors; expected invalid synthetic fixtures and exact informational codes are checked by `verify.py` |

### Extensions, quantization and WebP (#2257/#2261)

- **KHR_mesh_quantization export**: `quantize_static` exports the #2259 combined static matrix with `-quantize`,
  `quantize_skin` exports the three-joint skin scene with `-qz`, `quantize_morph` exports the MEL morph scene, and
  `quantize_uv_fallback`, `quantize_animation`, `quantize_zup` and `quantize_no_mesh` cover UVs outside [-1, 1],
  animation resampling, `-upAxis z` and an extension-free no-mesh scene. Raw checks assert
  `extensionsUsed`/`extensionsRequired`, normalized unsigned short positions with `byteStride` 8 and raw integer
  `min`/`max` (0..65535 or per-axis raw bounds), normalized byte normals/tangents with `byteStride` 4, signed/unsigned
  short normalized UVs, float colours/morph positions/target deltas, `declared_bounds_integer` and
  `declared_bounds_match_bounds`, node translation/rotation/scale dequantization transforms, adjusted skin inverse
  bind matrices and animation translation/scale values with dequantization folded in. The `.glb` and `.gltf` outputs
  validate cleanly, Blender imports the static, skin, morph, UV-fallback, animation and no-mesh outputs with bounds,
  material factors, UV/colour/normal values and animation bounds checked against the Aztek scene reports, and the
  deterministic notes (`morph target positions stay float under KHR_mesh_quantization`,
  `TEXCOORD_0 outside [-1, 1] stays float under KHR_mesh_quantization`, Z-up notice) are checked exactly.
  Quantized mesh node pivots move to the dequantized mesh origin, so the harness compares world bounds and mesh
  attributes for those nodes and checks uniformity of all other world matrices; for the quantized skin the folded
  inverse bind matrices change the bind pose representation while the posed bounds, weights and unique weight rows
  match the unquantized scene. The quantized skin `.glb`/`.gltf` exports are also re-imported into Aztek in
  `aztek-reimport/` and compared against the unquantized skin scene with rest/bind/rest-position comparisons ignored
  while current posed bounds and weight rows are checked.
- **Blender quantization support**: Blender 5.3 imports `mesh_quantization.gltf` and
  `mesh_quantization_morph.gltf` without warnings into the expected world bounds, transforms, UV sets, normals and
  shape-key delta/bounds; both Aztek and Blender reports are checked against the expected values. Blender 5.3's glTF
  exporter does not expose a `KHR_mesh_quantization` option, so Blender-authored quantization is covered by importing
  the #2257 quantized fixtures into Aztek and comparing Aztek values against the expected bounds/normals/UVs/morphs;
  Aztek's own quantized exports are imported back into Blender. The skin export case also exercises the `-qz` short
  flag.
- **EXT_texture_webp**: `webp_texture` exports a WebP-textured cube to `.glb`, `.gltf` and `-separateBuffer` `.gltf`;
  raw checks assert `EXT_texture_webp` in both `extensionsUsed` and `extensionsRequired`, no core `source` on the
  texture, embedded `image/webp` or relative `pixel.webp` bytes matching the 4x4 lossless WebP source, and Blender
  resolves the image and Base Color link for all three files. `webp_texture.gltf` imports into Aztek with the cached
  file node, hash, size and material texture link checked, and round-trips through `webp_fixture_roundtrip` in both
  formats. `webp_texture.gltf` also imports into Blender headless with the 4x4 WebP image and material link resolved.
- **Blender-authored WebP and compressed fixtures**: `blender_make_fixtures.py` generates a WebP-textured cube scene
  with `export_image_format="WEBP"` (writing `EXT_texture_webp` in used and required with no fallback, external
  `WebP Tile.webp` in `.gltf` and embedded `image/webp` in `.glb`), a Draco-compressed cube and a meshopt-compressed
  cube. Aztek imports `blender_webp.glb`/`.gltf` and checks the file node, hash, material texture link and scene
  transforms; it must reject the Blender Draco exports with the actionable required-extension diagnostic. The harness
  also checks `blender_meshopt.glb`/`.gltf` reject with the exact actionable required `EXT_meshopt_compression`
  diagnostic before buffer loading; both pass after the #2257 follow-up `d8ee89d35` validates extensions before
  buffers are read.
- **Extension negotiation and compressed rejection**: `extension_fixtures` imports `compressed_optional.gltf`
  (three exact optional warnings and fallback geometry/PNG), `compressed_required.gltf` (required Draco/meshopt/KTX2
  diagnostic), `required_meshopt_empty_buffer.gltf`/`.glb` (required meshopt over an unresolvable or missing 840-byte
  buffer fails with the exact required-extension diagnostic before buffer loading) and `duplicate_extensions_used.gltf`
  (duplicate rejection), plus synthetic fixtures for malformed
  `extensionsUsed`/`extensionsRequired` (not an array, non-string, invalid name), duplicate entries, required-not-used
  inconsistency, optional unknown extension warning, all-supported extension lists, unmarked quantized accessors
  (seven exact warnings while values still decode), and WebP missing, corrupt, non-WebP source and undeclared WebP
  image diagnostics. `compressed_optional` also round-trips through Aztek export to `.glb`/`.gltf` with no compressed
  extension emitted and the fallback PNG preserved.
- **Validator coverage**: the #2257 synthetic manifest (`crates/aztek_host/tests/fixtures/gltf/manifest.json`, 68
  fixtures including `mesh_quantization.gltf`, `mesh_quantization_morph.gltf`, `duplicate_extensions_used.gltf`,
  `webp_texture.gltf`, `compressed_optional.gltf`, `compressed_required.gltf` and
  `required_meshopt_empty_buffer.gltf`/`.glb`) validates with
  `tools/gltf/validate.sh --manifest`; the Blender fixture manifest (26 fixtures), regenerated Blender outputs and
  every new Aztek export are also validated, with expected pass/issue codes and counts checked by `verify.py`.

### Validator expectations

| Output | Errors | Warnings | Infos | Expected codes |
| --- | ---: | ---: | ---: | --- |
| `baseline_static.glb` / `.gltf` (Blender) | 0 | 0 | 2 | `UNUSED_OBJECT` (one per `TEXCOORD_0`) |
| `blender_geometry.glb` / `.gltf` (Blender) | 0 | 0 | 3 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0`, `TEXCOORD_1`) |
| `blender_skin.glb` / `.gltf` (Blender) | 0 | 1 | 1 | `NODE_SKINNED_MESH_NON_ROOT`, `UNUSED_OBJECT` (`TEXCOORD_0`) |
| `aztek_baseline.glb` / `.gltf` (Aztek) | 0 | 0 | 4 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (one each per mesh) |
| `aztek_geometry.glb` / `.gltf` (Aztek) | 0 | 0 | 6 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0`, `TEXCOORD_1` per mesh) |
| `aztek_skin.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0`) |
| `aztek_skin_multi.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0`) |
| `blender_morph.glb` / `.gltf` (Blender) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0`) |
| `aztek_morph.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0`) |
| `aztek_morph_in_between.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0`) |
| `aztek_morph_sparse.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0`) |
| `aztek_morph_node_weights.glb` / `.gltf` (Aztek) | 0 | 0 | 0 | none |
| `blender_textures.glb` / `.gltf` (Blender) | 0 | 0 | 0 | none |
| `aztek_textures.glb` / `.gltf` / `_separate.gltf` (Aztek) | 0 | 0 | 4 | `UNUSED_MESH_TANGENT` (one per primitive; `TEXCOORD_0` is used by the base-colour texture) |
| `blender_materials.glb` / `.gltf` (Blender) | 0 | 0 | 8 | `UNUSED_MESH_TANGENT` (5 meshes without normal maps), `UNUSED_OBJECT` (UV0 unused on the 3 UV1/untextured meshes) |
| `aztek_pbr_core.glb` / `.gltf` (Aztek) | 0 | 0 | 0 | none |
| `aztek_pbr_alpha_mask.glb` / `.gltf` (Aztek) | 0 | 0 | 1 | `UNUSED_MESH_TANGENT` |
| `aztek_pbr_unlit.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0` unused with UV1) |
| `aztek_pbr_extensions.glb` / `.gltf` (Aztek) | 0 | 0 | 0 | none |
| `aztek_pbr_unsupported.glb` / `.gltf` (Aztek) | 0 | 0 | 3 | `UNUSED_MESH_TANGENT` (two primitives), `UNUSED_OBJECT` (unlit primitive `TEXCOORD_0`) |
| `aztek_pbr_gradient.glb` / `.gltf` (Aztek) | 0 | 0 | 1 | `UNUSED_MESH_TANGENT` |
| `blender_animation.glb` / `.gltf` (Blender) | 0 | 1 | 0 | `NODE_SKINNED_MESH_NON_ROOT` |
| `blender_animation_modes.glb` / `.gltf` (Blender) | 0 | 3 | 0 | `NODE_SKINNED_MESH_NON_ROOT` (three armatures) |
| `aztek_animation_takes.glb` / `.gltf` (Aztek) | 0 | 0 | 0 | none |
| `aztek_animation_modes.glb` / `.gltf` (Aztek) | 0 | 0 | 0 | none |
| `aztek_animation_morph.glb` / `.gltf` (Aztek) | 0 | 0 | 0 | none |
| `aztek_animation_range_cycle.glb` / `.gltf` (Aztek) | 0 | 0 | 0 | none |
| `aztek_animation_clips.glb` / `.gltf` (Aztek) | 0 | 0 | 6 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (three meshes) |
| `blender_scene.glb` / `.gltf` (Blender) | 0 | 0 | 3 | `UNUSED_OBJECT` (`TEXCOORD_0`), `NODE_EMPTY` (two empties) |
| `blender_static_matrix.glb` / `.gltf` (Blender) | 0 | 0 | 3 | `UNUSED_MESH_TANGENT` (two meshes without normal maps), `NODE_EMPTY` |
| `aztek_scene.glb` / `.gltf` (Aztek) | 0 | 0 | 5 | `UNSUPPORTED_EXTENSION` (`KHR_node_visibility`), `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0`), `NODE_EMPTY` (two empties) |
| `aztek_scene_selection.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNSUPPORTED_EXTENSION` (`KHR_node_visibility`), `NODE_EMPTY` |
| `aztek_scene_metadata.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNSUPPORTED_EXTENSION` (`KHR_node_visibility`), `NODE_EMPTY` |
| `aztek_static_matrix.glb` / `.gltf` (Aztek) | 0 | 0 | 4 | `UNSUPPORTED_EXTENSION` (`KHR_node_visibility`), `UNUSED_MESH_TANGENT` (two meshes without normal maps), `NODE_EMPTY` |
| `blender_webp.glb` / `.gltf` (Blender) | 0 | 1 | 0 | `IMAGE_FEATURES_UNSUPPORTED` |
| `blender_draco.glb` / `.gltf` (Blender) | 0 | 0 | 3 | `UNSUPPORTED_EXTENSION`, `UNUSED_OBJECT` (two) |
| `blender_meshopt.glb` / `.gltf` (Blender) | 0 | 0 | 3 | `UNSUPPORTED_EXTENSION`, `UNUSED_OBJECT` (two) |
| `aztek_static_matrix_quantized.glb` / `.gltf` (Aztek) | 0 | 0 | 4 | `UNSUPPORTED_EXTENSION` (`KHR_node_visibility`), `UNUSED_MESH_TANGENT` (two), `NODE_EMPTY` |
| `aztek_skin_quantized.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` |
| `aztek_morph_quantized.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` |
| `aztek_quantize_uv_fallback.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` |
| `aztek_quantize_animation.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` |
| `aztek_quantize_zup.glb` / `.gltf` (Aztek) | 0 | 0 | 2 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` |
| `aztek_quantize_no_mesh.glb` / `.gltf` (Aztek) | 0 | 0 | 1 | `NODE_EMPTY` |
| `aztek_webp.glb` / `.gltf` / `_separate.gltf` (Aztek) | 0 | 0 | 1 | `UNUSED_MESH_TANGENT` |
| `aztek_webp_fixture.glb` / `.gltf` (Aztek) | 0 | 0 | 1 | `UNUSED_MESH_TANGENT` |
| `aztek_compressed_optional.glb` / `.gltf` (Aztek) | 0 | 0 | 1 | `UNUSED_MESH_TANGENT` |

The synthetic fixture manifest (`crates/aztek_host/tests/fixtures/gltf/manifest.json`, 68 fixtures including the
#2250 geometry, #2251 skin, #2252 morph, #2253 resource, #2254 PBR material, #2255 animation and #2256 scene/
camera/light fixtures) keeps its own expectations, including seventeen expected invalid skin/malformed/morph/resource/
animation/scene-property/compressed files with their validator codes (51 expected-valid files with 0 errors); no
expected-valid fixture has validator errors. `required_meshopt_empty_buffer.gltf` passes the validator with one
`UNSUPPORTED_EXTENSION` info; `required_meshopt_empty_buffer.glb` is expected to fail with `BUFFER_MISSING_GLB_DATA`
and `UNSUPPORTED_EXTENSION`. The #2251 skin fixtures added to that corpus are `skin_multi_set.gltf`, `skin_ibm_bind_pose.gltf`,
`skin_missing_ibm.gltf`, `skin_multiple.gltf`, `skin_parent_transform.gltf` (valid) and
`skin_invalid_weights.gltf`, `skin_invalid_ibm.gltf`, `skin_missing_weights.gltf`, `skin_invalid_joints.gltf`
(invalid expectations). The #2252 morph fixtures added to that corpus are `morph_multiple_targets.gltf`,
`morph_sparse_deltas.gltf`, `morph_node_weights.gltf` (valid) and `morph_invalid_targets.gltf`,
`morph_unequal_targets.gltf` (invalid expectations); `ignored_morph_targets.gltf` now imports as a blendShape target
instead of warning. The #2253 resource fixtures added to that corpus are `external_textures.gltf`,
`data_uri_image.gltf`, `glb_buffer_view_image.glb`, `sampler_dedup.gltf` (valid, 0 validator issues) and
`missing_image.gltf`, `unreadable_image.gltf`, `missing_buffer.gltf` (invalid expectations `IO_ERROR`,
`IMAGE_UNEXPECTED_EOS`, `IO_ERROR`); `unsupported_image.gltf` passes with one `IMAGE_UNRECOGNIZED_FORMAT` warning.
The #2254 PBR fixtures added to that corpus are `pbr_core_channels.gltf`, `pbr_alpha_mask.gltf`,
`pbr_texture_transform_unlit.gltf`, `pbr_material_extensions.gltf`, `pbr_unsupported_material.gltf` and
`pbr_gradient_mapping.gltf`; all six validate as expected pass. Their infos are `UNUSED_MESH_TANGENT` on
`pbr_alpha_mask.gltf`, `pbr_texture_transform_unlit.gltf`, `pbr_unsupported_material.gltf` and
`pbr_gradient_mapping.gltf`, `UNUSED_OBJECT` on `pbr_texture_transform_unlit.gltf`'s unused `TEXCOORD_0`, and two
`UNSUPPORTED_EXTENSION` info messages for the vendor extensions on `pbr_unsupported_material.gltf`; the other three
PBR fixtures have 0 validator messages. The #2255 animation fixtures added to that corpus are
`animation_trs_linear.gltf`, `animation_morph_weights.gltf`, `animation_interpolation_modes.gltf`,
`animation_multiple_takes.gltf` and `animation_range.gltf` (valid with 0 validator issues),
`ignored_skin_animation.gltf` (now imports its joint animation), `animation_step_boundaries.gltf` (float32 STEP key
times near frames 1 and 13 snap inclusively) and `animation_invalid_channels.gltf`,
`animation_invalid_accessors.gltf` and `animation_missing_targets.gltf` (invalid expectations with their validator
codes; `animation_missing_targets.gltf` now also diagnoses the skipped out-of-scene node). The #2256 scene fixtures
added to that corpus are `scene_nodes_metadata.gltf`, `cameras.gltf` and `lights_punctual.gltf` (valid pass;
`scene_nodes_metadata.gltf` has 4 infos, `cameras.gltf` and `lights_punctual.gltf` have 0 validator issues) and
`unsupported_scene_properties.gltf` (expected fail with 11 errors, 5 warnings and 6 infos including the
`VENDOR_aztek_bogus` unsupported-extension info); `ignored_cameras_lights.gltf` now passes with 0 issues. The #2257
extension fixtures added to that corpus are `mesh_quantization.gltf`, `mesh_quantization_morph.gltf`,
`webp_texture.gltf`, `compressed_optional.gltf` (valid pass; `compressed_optional.gltf` has one
`IMAGE_UNRECOGNIZED_FORMAT` info) and `duplicate_extensions_used.gltf` and `compressed_required.gltf` (expected fail
with `DUPLICATE_ELEMENTS` and `UNSUPPORTED_EXTENSION` codes). The Rust fixture tests cover all 68 manifests and the
#2254 material round-trip exports validate with 0 errors as recorded in `tools/gltf/BASELINE.md`; the #2255
animation, #2256 scene and #2257 quantization/WebP export fixtures and their raw inspection expectations are in
`tools/gltf/blender/fixtures/manifest.json`.

## Expected differences and known limitations

These are recorded as expected behavior, not hidden:

- Aztek's importer now reads `NORMAL`, `TANGENT`, `COLOR_0` and every `TEXCOORD_n` (#2250), reads skins, joints
  and weights (#2251), imports morph targets as blendShapes (#2252), reads images, samplers, textures and shared
  file nodes (#2253), binds PBR material channels/factors/extensions/alpha/facedness (#2254) and imports scene
  nodes, extras, `KHR_node_visibility`, cameras and `KHR_lights_punctual` lights (#2256). The baseline/geometry/
  skin/morph/texture Blender fixtures and the #2256 `blender_scene` pair import with zero warnings; the
  `blender_materials` pair imports with the four deterministic #2254 diagnostics listed above; the #2259
  `blender_static_matrix` pair imports with the two deterministic occlusion/MASK diagnostics listed for its combined
  `MatrixPbr`/`MatrixMask` materials. The old #2258
  `vertex attributes not read: NORMAL`, skin, old morph-target-not-read, old `texture channels not read` and old
  camera/light/empty-transform not-read warnings are gone and must not return; `verify.py import` guards against
  all of them.
- Aztek keeps glTF vertices split as the file provides them. The imported `blender_geometry` cube therefore has split
  topology and 22 hard edge flags rather than Blender's 11 explicit sharp source edges; shading is checked through
  the matching 7 unique corner normals, and the expected Aztek hard edge count is asserted per fixture. On the
  reverse path Blender's glTF importer stores the imported normals as custom split normals (`custom_normal`,
  `has_custom_normals` true) and leaves `use_edge_sharp` false (`sharp_edges` 0, effective hard edge count derived
  from the normals). The harness compares unique normals on both sides and documents the sharp-edge representation
  difference.
- Blender's glTF importer does not keep `TANGENT` as a mesh attribute. Tangent handling is checked on the raw glTF
  `TANGENT` accessors (values, signs, unit length and perpendicularity), and the Blender manifest asserts that no
  tangent attribute is exposed.
- Blender's glTF importer stores `COLOR_0` in a `BYTE_COLOR` corner attribute, so colour values are quantized (for
  example `0.5` reads as `0.502`, `0.9` as `0.8963`). The harness compares colour values with tolerance `0.005` and
  records both the raw glTF floats and the Blender-read values.
- Blender 5.3's glTF importer builds a material's Base Color as a Mix multiply of the vertex colour attribute (or
  image texture) and `baseColorFactor`. `blender_report.py` reads the factor from the Mix node's B input so material
  factors compare against Aztek; when the factor is white and an image texture links straight into Base Color, the
  linked socket keeps Blender's 0.8 default and `blender_report.py` reports the glTF default white factor instead.
  The shader still multiplies by `COLOR_0` as glTF requires.
- Blender 5.3's glTF exporter writes `.gltf` with a separate `.bin` buffer (`GLTF_SEPARATE`); it has no embedded-JSON
  export option. `baseline_static.gltf`, `blender_geometry.gltf`, `blender_skin.gltf`, `blender_morph.gltf`,
  `blender_materials.gltf`, `blender_scene.gltf` and `blender_static_matrix.gltf` need their `.bin` sidecar beside
  them (and `blender_textures.gltf`/`blender_static_matrix.gltf` also need their external PNG/JPEG images beside the
  file). Aztek writes `.gltf` with an embedded data-URI buffer by default and a sibling `.bin` with
  `-separateBuffer`.
- Baseline cube UV layouts differ in V between Blender's default cube UV map and Aztek's `polyCube` map, so the
  baseline manifest compares UV layer count and presence only. The geometry scene compares exact UV value sets on
  both sides because its data is authored or imported with known values.
- The baseline materials have no textures, so the Khronos validator reports `UNUSED_OBJECT` infos for `TEXCOORD_0`
  and, for the #2250 Aztek exports, `UNUSED_MESH_TANGENT` infos because no material has a normal texture. Both
  directions expect 0 errors and 0 warnings; the table above lists the exact info counts.
- Aztek's batch warning is printed twice on stderr: once by the `log` capture (`WARN: importGltf: ...`) and once as
  the script history line (`// Warning: importGltf: ... //`). `verify.py` checks the script-history line and counts
  each warning once; logs are kept in the artifact directory.
- Blender 5.3's glTF exporter writes a skinned mesh node as a child of the armature node without a `skeleton`
  property, and bakes the rest mesh into world coordinates. The validator therefore reports
  `NODE_SKINNED_MESH_NON_ROOT` ("Parent transforms will not affect a skinned mesh") for `blender_skin.*`; this is
  expected, not an error. Aztek's importer must ignore the transform of a skinned mesh node and its parents, as
  glTF requires, so the imported rest/posed bounds, bind pose and joint matrices match the Blender source despite
  `Rig`'s non-trivial armature transform. See the current #2251 defect note below.
- Blender bone matrices use Blender's bone-local axis convention, while glTF/aztek joint nodes use the joint frame.
  `blender_report.py` multiplies each armature bone world matrix on the right by a quarter turn about X
  (`_BONE_FRAME_TO_GLTF`) to report glTF joint-frame matrices in the Z-up scene. That makes both directions compare
  exact current and bind world matrices: Blender source -> Aztek import and Aztek export -> Blender import. Bounds,
  translations and skin deformation are unchanged by this frame convention.
- Blender 5.3's glTF importer creates an armature object named from the glTF skin name (for example `SkinCluster`
  or `MultiSkin`) and parents the skinned mesh to it. `blender_report.py` reports armature objects as `empty`
  transforms plus an `armatures` list and names the armature on each skin; `verify.py` accepts the armature object and
  its parent relationship on the Blender import side of an Aztek export while still asserting the armature exists and
  that every skin names an armature. `blender_import_report.py` passes `disable_bone_shape=True` so Blender's helper
  icosphere bone shape is not imported as an extra mesh object.
- Blender's glTF exporter defaults to four influences per vertex (`export_influence_nb` 4, `export_all_influences`
  false). The Blender-authored skin fixture only needs two influences per vertex; exporting more than four from
  Blender requires raising `export_influence_nb` or enabling `export_all_influences` (the harness passes both for the
  skin fixture so it is ready for that case). Blender 5.3's glTF importer reads every `JOINTS_n`/`WEIGHTS_n` set: on
  `aztek_skin_multi.*` it imports all six influences into six vertex groups with weights summing to one. The
  `MultiBody` `exportGltf` note about points with more than four influences is still expected because many other
  readers stop at four.
- The Blender-authored skin fixture has 16 source vertices and 40 glTF points after Blender splits normals/UVs; the
  Aztek skin export splits a cube into 24 points; Blender import of that export has 8 rest positions. Weight
  comparisons therefore record each weight set's sorted unique rows and per-rest-position weights (rounded position
  and 5-decimal weights), not raw vertex counts or indices, which differ with vertex splitting. The number of points
  is still asserted through raw accessor counts.
- Both Aztek skin exports include `TANGENT` because the mesh has UVs and exported normals; the material has no
  normal texture, so the validator reports the expected `UNUSED_MESH_TANGENT` and `UNUSED_OBJECT` (`TEXCOORD_0`)
  infos (2 infos per file) and zero errors/warnings.
- Blender shape keys are relative to the `Basis` key block, and Blender's glTF exporter converts current shape key
  values into mesh `weights` and shape key names into `extras.targetNames`. Blender's glTF importer recreates a
  `Basis` plus one shape key per morph target, with the imported mesh `weights` as shape key values. The harness
  compares target names in order, shape key values/weights within `1e-3`, and ignores Blender's Basis value (`1.0`)
  and slider metadata.
- Shape key and Aztek blendShape deltas are local rest-relative offsets. Blender reports them in metres in the mesh
  local Z-up frame; Aztek reports them in centimetres in the same local Z-up frame after glTF's Y-up conversion, so
  `verify.py` scales Aztek deltas by `0.01` before comparing. Bounds and node transforms are world-space and compare
  in metres after the same unit conversion.
- Aztek skips in-between blendShape items on glTF export and notes each skipped target explicitly; Blender's glTF
  exporter has no in-between representation. The MEL morph scene includes a `MidTarget` in-between to check that
  the note is emitted and that only hero targets become `extras.targetNames`/Blender shape keys. The
  `morph_in_between` case exports the same in-between scene at hero weight `0.4` and checks that the base mesh is
  zero-weight rest geometry (base `POSITION` rest corners), while hero deltas, names, weights and the note stay
  correct; it deliberately skips the current deformed bounds comparison for Blender because the skipped in-between
  shape and the hero-only exported morph differ at fractional weight. In-between items imported from glTF are not
  present in the #2252 fixtures; the Rust tests cover that behavior further.
- Sparse morph target accessors are imported by Aztek and written dense on export (`sparse` is false in every
  exported target accessor). Blender's exporter also writes dense target accessors. The sparse fixture round-trip
  therefore checks authored sparse delta values after dense export, not sparse output preservation.
- Blender 5.3's glTF importer stores morph positions as shape key coordinates but does not expose separate normal or
  tangent morph channels on Blender meshes (shape keys only carry vertex positions). Raw glTF inspection checks that
  `NORMAL` and `TANGENT` target deltas are present, nonzero and preserved in the file; Blender import checks the
  `POSITION` shape key deltas, names, weights and bounds. Blender's exporter writes morph `NORMAL`/`TANGENT` deltas
  when the base mesh has normals/tangents and the export options enable them; the `blender_morph` fixture enables
  `export_tangents`, `export_morph_normal` and `export_morph_tangent`.
- Aztek combines multiple blendShapes on a mesh in history order and each blendShape's targets in target index order;
  Blender exports/imports shape keys in target list order. The MEL morph scene uses one blendShape with two targets and
  checks the order `["LiftTarget", "TwistTarget"]`; the node-weight fixture checks target order and per-instance
  values across two objects.
- Aztek's glTF importer reads `node.weights` overrides into per-instance blendShape weights, but its exporter writes
  mesh `weights` only and omits `node.weights`; `morph_node_weights` checks the resulting per-mesh weights and that
  node weights are absent. Blender imports each node's mesh weights as its shape key values.
- The Blender fixture exporter writes `TANGENT` and target `TANGENT` deltas and the validator reports
  `UNUSED_MESH_TANGENT` because the material has no normal texture; the material has no texture so `TEXCOORD_0` is
  also reported as `UNUSED_OBJECT`. Those informational messages are expected, with zero errors and warnings.
- #2254 binds the #2253 image/texture resources to material channels. Importing `blender_textures.glb`/`.gltf`
  and the #2253 resource fixtures now gives no `texture channels not read` warning: base colour textures connect to
  `standardSurface.baseColor` (with a multiplyDivide factor when the factor is not white), missing/unreadable/
  unsupported images warn `<channel> could not be bound`, and the material graph is checked through channels, file
  node SHA-256/colorSpace, place2dTexture/UV set placement and alpha metadata. The stale "texture channels not read"
  warning text must not return; `verify.py` asserts its absence on every import.
- Blender 5.3's glTF exporter writes `extensionsRequired: ["KHR_texture_transform"]` (as well as
  `extensionsUsed`) whenever a Mapping node produces a texture transform, so both `blender_materials.glb` and
  `.gltf` declare the extension required; the validator reports 0 errors and 8 informational `UNUSED_MESH_TANGENT`/
  `UNUSED_OBJECT` messages (tangents are exported for the two normal maps, and UV0 is unused on the UV1-only and
  untextured meshes).
- Blender 5.3's Background-node unlit export writes `metallicFactor` 0 and `roughnessFactor` 0.9 even though unlit
  materials ignore them. Aztek's #2254 importer diagnoses any unlit material with non-default metallic/roughness or
  non-base channels (`unlit material's non-base-colour channels are ignored`), so `blender_materials` expects that
  warning for PbrUnlit; the harness also uses it to verify determinism rather than suppressing it. Aztek's unlit
  `surfaceShader` has no metallic/roughness semantics, so the Blender and Aztek material-factor comparison records
  `0.0`/`0.5` placeholders for unlit factors; the checks assert the real base colour factor/texture and extension.
- Occlusion maps have no renderer input on either side. Aztek stores the #2254 `occlusionTexture` on a custom
  `occlusion` colour attribute with `gltfOcclusionStrength` and warns that the renderer does not apply it; Blender
  5.3 imports occlusion into a `glTF Material Output` group node (the Occlusion input is connected through a
  Mix-with-white strength node and Separate Color R), which the harness reads and compares. `occlusionTexture`
  therefore round-trips factors, strength, image bytes and placement on both sides, while neither renderer shades
  it. The same applies to `alphaMode` MASK cutoff: Aztek keeps `gltfAlphaMode`/`gltfAlphaCutoff` metadata and the
  alpha factor/connection (warning that the renderer does not apply the cutoff); Blender imports the cutoff as an
  Alpha Clip `LESS_THAN`/`SUBTRACT` node chain and reports the mode, cutoff and factor.
- Blender 5.3's glTF importer maps `doubleSided` to `Material.use_backface_culling = not doubleSided`, imports
  unlit as an Emission/Light Path/Mix Shader graph, imports clearcoat, transmission, IOR, specular, sheen and
  anisotropy onto Principled sockets (with texture channels and factor nodes), and reconstructs
  `KHR_texture_transform` as a `POINT` Mapping node plus UV Map node using the inverse offset conversion. It does not
  have a Principled/standard output socket for occlusion (it uses the `glTF Material Output` group) and does not
  model `alphaMode` MASK's cutoff on the Eevee render method beyond the node graph; those limits are recorded in
  `blender_materials` expected checks instead of asserted as renderer behavior.
- Aztek drops unsupported material extensions and channels on import with deterministic warnings; the
  `blender_materials` PbrUnsupported material's `KHR_materials_iridescence` is imported as a plain standardSurface
  with no extension metadata, and the `pbr_unsupported` round-trip export omits iridescence/vendor extensions while
  diagnosing the OPAQUE alpha-factor loss and unlit non-base channels. Blender's glTF importer itself understands
  iridescence, but that path is not reached for Aztek exports because the unsupported extension is already dropped.
- Sampler `magFilter` and `minFilter` values are parsed and validated by #2253 with deterministic warnings for
  unsupported codes, but Aztek has no file/place attribute that exposes them; only wrap and mirror are stored on the
  place2dTexture (wrapU/wrapV, mirrorU/mirrorV). The Blender texture fixture uses valid nearest/linear/mipmap filters
  and expects no sampler warnings. Aztek's export writes its fixed sampler `magFilter` 9729 and `minFilter` 9987 with
  wrap/mirror derived from the file node placement attributes, so the `pbr_core` MR sampler's original
  `9728`/`9729` filters become `9729`/`9987` while `wrapS` clamp (`33071`) and `wrapT` mirrored repeat (`33648`)
  round-trip.
- Aztek's texture-transform conversion and Blender's Mapping conversion are inverse around the top-left/bottom-left
  UV origin difference: `blender_materials` PbrTransform exports offset `[0.25, 0.5]`, rotation `0.5`, scale
  `[1.5, 2.0]` from Mapping Location `(1.208851, -1.255165)`; Aztek converts that to place2dTexture repeatUV
  `[1.5, 2.0]`, offset `[0.280604, -1.619856]` and `rotateUV` `28.6479` degrees. `pbr_core` converts offset
  `[0.1, 0.2]`, rotation `0.5`, scale `[2, 3]` to repeatUV `[2, 3]`, offset `[0.005139, -2.428495]` and
  `rotateUV` `28.6479` degrees; `pbr_unlit` converts offset `[0.25, 0.5]`, rotation `1.0472` rad and scale
  `[1.5, 1.5]` to `uvSet1`, repeatUV `[1.5, 1.5]`, offset `[0.375, -1.216506]` and `rotateUV` `60` degrees.
- Exported `.gltf` images have relative percent-encoded URIs copied beside the `.gltf` (`checker.png`,
  `checker%20one.png`, `pixel.jpg` or `pixel_2.jpg` on a name collision, `gradient.png`) and no `name` in the image object; `.glb` images are embedded
  bufferViews whose names are the source file stems (`checker`, `checker one`, `pixel`, `gradient`). Both formats
  preserve the exact source image bytes (SHA-256), dimensions and PNG/JPEG format, and image/texture dedup. The
  checked-in `blender_materials` `.gltf` has external URIs and the `.glb` has bufferView images with `mimeType`.
  Blender 5.3 names `.glb`-imported image datablocks from the glTF image name (`checker`, `pixel`, ...) but names
  `.gltf`-imported datablocks from the URI basename including extension (`checker.png`, `pixel.jpg`, ...); the
  Blender import expectations are kept per format. Because the harness reuses `aztek-export/` for the #2253 texture
  export before the material exports, the 1187-byte Blender fixture `pixel.jpg` already exists when the 286-byte
  `pbr_core` fixture `pixel.jpg` is copied, so Aztek's collision-safe `portable_image_uri` writes `pixel_2.jpg` and
  the Blender `.gltf` import expectation records that name; the copied bytes are still checked by SHA-256.
  Blender's importer shares one image datablock when a glTF image feeds both colour and data channels (for example
  checker base colour plus occlusion, pixel metallic-roughness plus emissive, gradient base plus MR); setting
  `is_data` for the data channel makes the shared image `Non-Color` in the Blender import report. This is recorded
  as a Blender importer limitation rather than asserted as the glTF color-space value.
- Aztek's importer binds `TEXCOORD_n` to a custom `uvSet` string on the file node (`uvSet1` for `TEXCOORD_1`),
  places `KHR_texture_transform` repeat/offset/rotation on both the file node and its place2dTexture, and shares
  file nodes by image path + sampler + placement; the material graph checks assert `uvSet1`, placement values and
  the shared/deduplicated file nodes. Normal, metallic-roughness and occlusion file nodes keep Aztek's default
  `colorSpace` `sRGB` metadata (the #2254 importer explicitly tests `sRGB` for base colour only); the harness records
  this as an expected #2254 implementation detail and does not treat normal/MR color-space metadata as validated.
- Aztek's importer evaluates connected material attributes through the file node's `defaultColor` (0.5) when
  `getAttr` is read directly: for example a metallic multiplyDivide factor `0.7` over a default file reports
  `metalness` 0.35, and a connected `baseColor` reports half its factor. The harness reads authored factors from the
  multiplyDivide `input2`/component and file node in the material graph channel checks, not from the evaluated
  attribute snapshot; `source_materials`, `aztek_materials` and Blender material checks therefore verify the real
  glTF factors. This getAttr evaluation behavior is documented so it is not mistaken for a material-factor mismatch.
- `pbr_extensions` guards the #2254 base-colour/transmission separation regression fixed in `33c2aec36`.
  `pbr_material_extensions.gltf` has `baseColorFactor` `[1, 1, 1, 1]` and `KHR_materials_transmission` factor
  `0.6` with its texture. Before the fix, `gltf_export.rs` used `draw_material`'s transmission-tinted `d.color`
  (with the evaluated transmission attribute 0.3) and wrote `baseColorFactor: [0.88, 0.88, 0.88, 1.0]`; now both
  `.glb` and `.gltf` raw inspection assert `baseColorFactor: [1, 1, 1, 1]`, transmission factor `0.6` and the
  checker texture, and Blender import asserts base colour `[1, 1, 1]` with the Transmission Weight factor `0.6`
  and texture channel intact. This is a regression expectation, not an expected difference.
- Unlit exports write `metallicFactor` 0 and `roughnessFactor` 1 because `surfaceShader` has no metallic/roughness
  semantics; `pbr_unsupported`'s unlit material therefore drops the fixture's non-base channels `metallicFactor`
  0.5, normal and emissive factors as diagnosed on import (the validator and harness assert the resulting unlit
  extension, base colour factor `[0.7, 0.7, 0.7, 1]`, `metallicFactor` 0, `roughnessFactor` 1 and absence of
  normal/emissive channels).
- External `.gltf` images point at the checked-in image files beside the fixture (including the percent-encoded
  `Checker%20One.png` URI resolving to `Checker One.png`), while `.glb` and data-URI images are cached under Aztek's
  temporary image cache with a name derived from the glTF file stem and content hash. The harness compares file
  existence, byte size, SHA-256 hash and extension, not the absolute cache path. Exported `.gltf` images are copied
  beside the export with relative percent-encoded URIs; `.glb` images are embedded bufferViews and `-separateBuffer`
  writes the sibling `.bin`, while the default `.gltf` keeps its embedded data-URI buffer.
- The glTF export options panel in `app/src/fileoptions.cpp` includes the `Separate .bin buffer` checkbox and
  persists `gltf/separateBuffer` in QSettings, read by `gltf_export_flags()`. The app build compiles that file; this
  headless harness drives the `exportGltf -separateBuffer` command flag and does not click Qt widgets or read the
  saved GUI checkbox state.
- Blender 5.3's glTF exporter writes `KHR_lights_punctual` in both `extensionsUsed` and `extensionsRequired`; Aztek's
  exporter writes it in `extensionsUsed` only (not required). Both validate; the raw inspection checks the exact
  list per side. Blender's default SPEC light conversion exports intensity `energy * 683` for directional lights and
  `energy * 683 / (4 pi)` for point and spot lights; Aztek imports glTF intensity unchanged and exports its
  `intensity` attribute unchanged. `verify.py` converts Aztek intensity back to Blender SPEC energy with the same
  683 constant and `4 pi` factor before comparing across the two tools, and raw checks assert the exact glTF
  intensity values. Blender's glTF importer uses the same SPEC conversion back to light energy.
- Blender 5.3's glTF importer does not read `KHR_lights_punctual` `range` (the addon has a `# TODO range` in
  `blender/imp/light.py`), leaving `use_custom_distance` false and `range` unset. Aztek imports range (in centimetres
  on `gltfLightRange`) and exports it (metres) correctly; range is verified on the Aztek report and raw glTF, and the
  Aztek export cases explicitly assert Blender's `range` is absent/false as a documented Blender importer limitation.
  Blender-authored `use_custom_distance`/`cutoff_distance` ranges do export to glTF and are verified on Aztek import.
- Blender 5.3's glTF importer ignores `KHR_node_visibility`, so hidden Aztek nodes import visible in Blender. Aztek's
  importer reads the extension into `visibility`; Aztek's exporter writes it only for hidden nodes and lists
  `KHR_node_visibility` in `extensionsUsed`. Raw export and Aztek import checks verify hidden state; Blender import
  checks record `visible: true` for the hidden nodes as an expected importer limitation. Blender's exporter also has
  no option to write `KHR_node_visibility`, so the Blender-authored scene fixture cannot carry hidden state.
- Blender 5.3's glTF importer has `# TODO fov/aspect ratio` for perspective cameras: it assigns `yfov` to
  `angle_y`, sets `sensor_fit = "VERTICAL"` and leaves the default 36 x 24 mm sensor, while Aztek models `aspectRatio`
  through the horizontal/vertical film back and `znear`/`zfar` through near/far clips. The Aztek exports use a 1.5
  aspect ratio matching Blender's 36 x 24 mm default sensor, so lens and clipping compare exactly; raw inspection
  checks `aspectRatio` 1.5. Orthographic Blender cameras keep their default 50 mm lens value (unused by orthographic
  projection); the harness compares camera type, `ortho_scale`, clipping and orientation for orthographic cameras and
  skips the unused lens.
- Blender's IDProperty storage turns nested dictionary extras into a string when importing an Aztek export (the
  #2256 `scene_metadata` fixture's root extras contain `{"nested": {"k": [1, 2]}}`); top-level extras values such as
  `role` survive, and the raw glTF output and Aztek round-trip keep the full nested JSON. The harness ignores Blender
  extras comparison for `scene_metadata` and checks the surviving top-level key plus raw glTF JSON.
- Blender 5.3's glTF exporter writes `KHR_lights_punctual` light data custom properties as light `extras` and object
  custom properties as node `extras` when `export_extras` is enabled; camera data custom properties become camera
  `extras` and object custom properties become node `extras`. Aztek imports those into `gltfExtras`,
  `gltfCameraExtras` and `gltfLightExtras` string attributes (parsed as JSON in reports) and re-exports them; the
  report is compared on both sides. Blender's importer sets camera/light extras on camera/light data and node extras
  on objects.
- The #2256 `scene_metadata` export case has a material-less mesh: Aztek's importer creates the default `lambert1`
  material (base colour 0.5, metallic 0, roughness 0.5) and Blender imports a default `lambert1` material with
  Blender roughness 1.0. That default material is outside the #2256 scene scope, so `verify.py` ignores material
  factor comparison for this case and verifies object hierarchy, transforms, bounds, raw scene metadata/extras/
  visibility and node extras instead.
- Aztek root exports include descendants with meshes/cameras/lights but omit transform-only empty branches unless
  they are explicitly selected, noting each omitted branch (`EmptyBranch: has no meshes, cameras or lights under it,
  so it was left out`); unrelated top-level objects are not written and not noted. Explicitly selecting empty
  transforms/locators/intermediate transforms writes them as nodes. The `scene` and `scene_selection` cases and raw
  node-name/extensions checks assert both rules.
- Z-up scene export converts ordinary node positions/axes with the glTF Y-up basis; camera and light nodes preserve
  their local -Z semantic direction by carrying the basis turn on semantic nodes (as Blender's exporter does), so
  raw camera/light node rotations differ from ordinary node rotation composition. The harness checks raw translations,
  sign-insensitive quaternions, camera/light forward directions and Blender Z-up world matrices for the native Z-up
  scene exports.
- This harness covers the #2250 geometry slice, the #2251 skin slice, the #2252 morph slice, the #2253
  image/texture/buffer resource slice, the #2254 PBR material slice, the #2255 animation slice, the #2256 scene
  node/camera/light slice and the #2259 combined static matrix, including all static cross-feature combinations in
  `blender_static_matrix.*` and `aztek_static_matrix.*`; the synthetic #2249/#2251/#2252/#2253/#2254/#2255/#2256
  corpus also covers invalid/unsupported diagnostics and Z-up conversion.
- The combined #2259 fixture intentionally has `MatrixBody` UVMap coordinates with V in 1..2 on the top face so the
  soft edge stays a shared topological edge with one tangent handedness across the glTF vertex split; this preserves
  the averaged `(0, -0.7071, 0.7071)` corner normal (7 unique normals) and perpendicular tangents. Blender's exporter
  packs the `MatrixPbr` occlusion red channel and metallic-roughness green/blue channels into the checked-in
  `Pbr Emissive-Pbr MR.png` image; Aztek imports that combined image as shared file nodes per UV set (`Pbr_Emissive_Pbr_MR`
  default for occlusion and `Pbr_Emissive_Pbr_MR1` with `uvSet1` for metallic-roughness) and exports the same image
  bytes once for both channels. The combined Aztek export hides `MatrixMarker`, so Blender's importer limitations
  apply exactly as in the #2256 scene export: `KHR_node_visibility` is ignored (hidden Aztek node imports visible),
  `KHR_lights_punctual` ranges are ignored, the orthographic camera lens is unused, and `MatrixMask`'s Closest sampler
  becomes Linear because Aztek does not store sampler filters; its CLIP wrap (`EXTEND`) and MIRROR wrap are preserved.
- The #2259 combined static matrix also records the previously documented Blender limitations: extras nested
  dictionaries are stringified when Blender imports an Aztek export (the #2256 `scene_metadata` fixture's nested
  extras), perspective `aspectRatio` is not read by Blender's importer (the Aztek exports use aspect 1.5 matching
  Blender's 36 x 24 mm default sensor), and orthographic cameras keep Blender's default 50 mm lens value. The combined
  fixture uses top-level scalar extras so its extras compare exactly; nested-extras coverage stays in `scene_metadata`.
- Blender 5.3's glTF exporter samples NLA tracks (`export_animation_mode="NLA_TRACKS"`) once per frame and writes
  LINEAR samplers named after the NLA track, so the multi-take `blender_animation` fixture exercises names, ranges,
  TRS, joint, morph, sampling and round-trip values but not STEP/CUBICSPLINE output. It writes STEP/LINEAR/
  CUBICSPLINE only in ACTIONS mode with `export_force_sampling=False` and matching CONSTANT/LINEAR/BEZIER keyframe
  interpolation, which is what `blender_animation_modes` uses. Blender CUBICSPLINE rotates quaternions through the
  exporter's Bezier tangent conversion while Blender's source viewport interpolates Euler components; the harness
  compares matrices with a `6e-2` linear tolerance and splits scale (`4e-3`) and translation (`4e-3`) so
  interpolation representation differences do not mask scale or translation errors.
- Blender's glTF exporter writes animation input times as absolute frame times divided by 24 fps (frame 1 at
  `1/24` s), and Aztek imports them as clip frames 1..N. Aztek's exporter normalizes each clip's samples to start at
  time 0 and writes one LINEAR sample per frame over the clip span (cycles included); Blender's importer maps
  glTF t=0 to scene frame 1 with an NLA strip and action keys starting at frame 0. The harness reports sample steps
  relative to each take's start and matches Blender scene frame `1+step` against Aztek clip timeline frame
  `clip.start+step`, avoiding any off-by-one frame convention.
- Blender's glTF importer names actions after the glTF animation names and puts each animation on NLA tracks named
  after it, with slotted actions shared across the object, shape keys and armature. The harness evaluates each take
  by assigning the take's action, clearing the rest values to the imported rest pose, and reading world matrices,
  joint-frame bone matrices and shape key values; without the rest reset, a channel absent from one clip retains
  the previous clip's value (for example the `Interp` scale leaking into `CubicSpin`).
- Skinned mesh evaluated bounds are not compared in animated samples because Aztek's skinned bounds under the
  non-uniform animated `AnimRoot` differ from Blender's evaluated bounds even when every joint world matrix and
  weight row matches; object transforms, joint matrices, non-skinned mesh bounds and morph weights are compared.
  The raw `JOINTS_0`/`WEIGHTS_0`/bind data are unchanged from #2251 and static bounds checks remain in the skin
  export cases.
- Blender shape key actions and weights are reported by target name and value; the modes fixture uses `CONSTANT`
  keyframes for STEP morph weights, and the harness samples key frames 13 and 25 as well as intermediates. Blender
  states (and the harness expects) that `CONSTANT` holds the previous value until the next key time; if a float32
  glTF key snaps to frame 13, frame 13 itself takes the new value.
- The #2255 synthetic invalid animation fixtures intentionally emit animation diagnostics that mention morph
  targets or weights; the harness checks their exact warning list and exempts those animation-prefixed warnings from
  the legacy "stale skin/morph warning" guards. Valid animation fixtures expect no warnings at all.
- The two #2255 follow-up fixes in `ffc5e1e6b70472af7f5cb69fd965e4437f6a9431` are covered by this harness:
  - `blender_animation_modes.glb`/`.gltf` frame-13 checks (`StepSlide`, `StepSwell`, `StepJoint`) now pass because
    `sec_to_frame` snaps float32 near-integer times and `animation_step_boundaries.gltf` imports with clip range
    1..13 and inclusive STEP values.
  - `aztek_animation_modes.glb`/`.gltf` `CubicSpin` now passes because clip export snapshots rest/base TRS with all
    clips disabled; its static `interp_node` transform is identity and the non-animated scale channel no longer
    leaks the `Interp` pose. The Blender import report reads the node's static base transform and morph weights
    from the glTF document so resets do not inherit a stale active action pose.

### Extensions, quantization and WebP limitations

- Blender 5.3's glTF exporter exposes no `KHR_mesh_quantization` option (its compression options are Draco and
  meshopt). Quantization coverage is therefore Aztek export -> Blender import/expected values plus importing the
  #2257 quantized fixtures into both consumers; Blender re-exports the dequantized float attributes rather than the
  extension.
- `KHR_mesh_quantization` node dequantization moves the node translation/scale to the quantized mesh bounds, so the
  mesh node origin (pivot) changes even though world geometry, bounds and attributes match the unquantized scene. The
  harness checks all bounds/attributes and ignores the pivot difference only for the quantized mesh nodes in Blender
  comparisons; raw node transforms still assert the exact dequantization translation/scale/rotation.
- For quantized skinned meshes Aztek folds the quantization dequantization transform into `inverseBindMatrices` (the
  node transform is ignored by glTF skinning), which is mathematically equivalent for posed geometry but changes the
  inverse bind matrices and the bind/rest-pose representation reported by Blender and Aztek. The harness checks raw
  adjusted inverse bind matrices, current posed bounds, weights and unique weight rows, and ignores rest bounds, bind
  matrices and rest-position weight rows in the quantized Blender scene comparison. Morph target positions stay float
  under `KHR_mesh_quantization` (with the deterministic note) while base normals/tangents/UVs quantize; morph deltas
  and bounds are checked against the unquantized morph scene.
- Blender reports byte-quantized normals differently at the 2e-3 unique-normal tolerance in some skin/morph cases;
  static quantized scenes compare normals, tangents, UVs and colours against the expected static matrix, while
  skin/morph quantized scenes compare their raw attribute components/bounds, UV/morph values and posed/morphed bounds.
- Blender 5.3 imports `EXT_texture_webp` from both Aztek and Blender exports and resolves the WebP image and material
  link; the Khronos validator reports one `IMAGE_FEATURES_UNSUPPORTED` warning for the Blender WebP fixtures (WebP
  support is via the extension, not core). Aztek writes no PNG/JPEG fallback for WebP textures, so consumers without
  `EXT_texture_webp` cannot read them.
- `compressed_optional.gltf` contains synthetic placeholder compressed payloads (Draco/meshopt/KTX2) that are not
  decodable; Aztek warns and imports the fallback geometry/PNG, while Blender's importer attempts to decode the
  placeholder extension payloads and errors. The harness therefore does not import that optional fixture into Blender
  and verifies the Aztek round-trip fallback in both formats instead.
- Blender 5.3 exports valid required Draco and meshopt files, but its meshopt files use
  `EXT_meshopt_compression` with no fallback buffer data. Aztek's #2257 importer rejects both the Blender Draco and
  meshopt files with the exact actionable required-extension diagnostic before loading buffers, and the
  `required_meshopt_empty_buffer.gltf`/`.glb` regression fixtures cover the same ordering for missing/empty buffers.
  Blender itself can decode its meshopt files; Aztek does not decode Draco/meshopt/KTX2 content and always reports
  the required-extension diagnostic instead.

## Artifacts

Everything is written under `ARTIFACTS` (`build/gltf-blender` by default, ignored by Git):

- `generated-fixtures/`: Blender regenerated `baseline_static.*`, `blender_geometry.*`, `blender_skin.*`,
  `blender_morph.*`, `blender_textures.*`, `blender_materials.*`, `blender_animation.*`,
  `blender_animation_modes.*`, `blender_scene.*`, `blender_static_matrix.*`, `blender_webp.*`, `blender_draco.*` and
  `blender_meshopt.*` (`.glb`, `.gltf`, `.bin`, plus `Checker One.png`, `pixel.jpg`, `Pbr RGBA.png`, `Pbr MR.png`,
  `Pbr Normal.png`, `Pbr Emissive.png`, `Pbr Emissive-Pbr MR.png` and `WebP Tile.webp`), `source-report.json` (all
  scene manifests plus joints, skins, shape keys,
  animation takes/action metadata and sample values, material/texture/image data), `material-raw.json` (raw
  inspection of the regenerated material, animation, scene and combined static matrix fixtures, including the
  combined fixture's `source_raw` material, node, camera, light and extension checks), `stdout.log`, `stderr.log`,
  `verify.txt`.
- `aztek-import/<fixture>/`: `report.json` (Aztek scene manifest in centimetres/Z-up, including `top_nodes`, UV
  values, colour sets, normals, hard edges, rest/posed bounds, joints, skins and #2253 file node/placement
  resources), `stdout.log`, `stderr.log`, `verify.txt`.
- `aztek-import-resources/<fixture>/`: the same import reports and logs for the synthetic #2253 resource fixtures
  (`external_textures.gltf`, `data_uri_image.gltf`, `glb_buffer_view_image.glb`, `sampler_dedup.gltf`,
  `missing_image.gltf`, `unreadable_image.gltf`, `unsupported_image.gltf`).
- `aztek-import-animations/<fixture>/`: the same import reports and logs for the ten #2255 synthetic animation
  fixtures, including character clips, channel lists, sampled takes and exact animation diagnostics.
- `aztek-export/`: `aztek_baseline.glb`, `aztek_baseline.gltf`, `report.json`, `baseline-stdout.log`,
  `baseline-stderr.log`; `aztek_geometry.glb`, `aztek_geometry.gltf`, `report-geometry.json`,
  `geometry-stdout.log`, `geometry-stderr.log`, `inspect-geometry.json` (raw accessor inspection);
  `aztek_skin.glb`, `aztek_skin.gltf`, `report-skin.json`, `skin-stdout.log`, `skin-stderr.log`,
  `inspect-skin.json`; `aztek_skin_multi.glb`, `aztek_skin_multi.gltf`, `report-skin_multi.json`,
  `skin-multi-stdout.log`, `skin-multi-stderr.log`, `inspect-skin-multi.json`;
  `aztek_morph.glb`, `aztek_morph.gltf`, `report-morph.json`, `morph-stdout.log`, `morph-stderr.log`,
  `inspect-morph.json`; `aztek_morph_in_between.glb`, `aztek_morph_in_between.gltf`,
  `report-morph_in_between.json`, `morph-in-between-stdout.log`, `morph-in-between-stderr.log`,
  `inspect-morph-in-between.json`; `aztek_morph_sparse.glb`, `aztek_morph_sparse.gltf`,
  `report-morph_sparse.json`,
  `morph-sparse-stdout.log`, `morph-sparse-stderr.log`, `inspect-morph-sparse.json`;
  `aztek_morph_node_weights.glb`, `aztek_morph_node_weights.gltf`, `report-morph_node_weights.json`,
  `morph-node-weights-stdout.log`, `morph-node-weights-stderr.log`, `inspect-morph-node-weights.json`;
  `aztek_textures.glb`, `aztek_textures.gltf`, `aztek_textures_separate.gltf`, `aztek_textures_separate.bin`, copied
  `Checker One.png` and `pixel.jpg`, `report-textures.json`, `textures-stdout.log`, `textures-stderr.log`,
  `inspect-textures.json` (raw buffers, images, textures, samplers, image dimensions and URI audit);
  `aztek_pbr_core.*`, `aztek_pbr_alpha_mask.*`, `aztek_pbr_unlit.*`, `aztek_pbr_extensions.*`,
  `aztek_pbr_unsupported.*` and `aztek_pbr_gradient.*` (`.glb` and `.gltf`), copied referenced PNG/JPEG images,
  matching `report-pbr_*.json`, `pbr-*-stdout.log`/`pbr-*-stderr.log` and `inspect-pbr_*.json` raw material
  inspections; `aztek_animation_takes.*`, `aztek_animation_modes.*`, `aztek_animation_morph.*`,
  `aztek_animation_range_cycle.*` and `aztek_animation_clips.*` (`.glb` and `.gltf`), with
  `report-animation_*.json`, `report-animation-*.json`, `animation-*-stdout.log`/`animation-*-stderr.log` and
  `inspect-animation-*.json` raw animation inspections; `aztek_scene.*`, `aztek_scene_selection.*` and
  `aztek_scene_metadata.*` with their reports/inspections; and `aztek_static_matrix.glb`,
  `aztek_static_matrix.gltf`, copied PNG/JPEG images, `report-static_matrix.json`,
  `static-matrix-stdout.log`, `static-matrix-stderr.log` and `inspect-static-matrix.json` for the #2259 combined
  static matrix.
- `blender-import/<export>/`: `report.json` (Blender scene manifest in metres/Z-up, including attribute values,
  `custom_normals`, `sharp_edges`, `attribute_names`, materials, linked `base_color_texture` info and loaded
  `images`), `stdout.log`, `stderr.log`, `verify.txt`.
- `validator/`: `blender-fixtures.txt` and `.json`, `aztek-baseline-exports.txt` and `.json`,
  `aztek-geometry-exports.txt` and `.json`, `aztek-skin-exports.txt` and `.json`, `aztek-skin-multi-exports.txt`
  and `.json`, `aztek-morph-exports.txt` and `.json`, `aztek-morph-in-between-exports.txt` and `.json`,
  `aztek-morph-sparse-exports.txt` and `.json`,
  `aztek-morph-node-weights-exports.txt` and `.json`, `aztek-texture-exports.txt` and `.json`,
  `aztek-pbr_core-exports.txt`/`.json`, `aztek-pbr_alpha_mask-exports.txt`/`.json`,
  `aztek-pbr_unlit-exports.txt`/`.json`, `aztek-pbr_extensions-exports.txt`/`.json`,
  `aztek-pbr_unsupported-exports.txt`/`.json`, `aztek-pbr_gradient-exports.txt`/`.json`,
  `aztek-animation_takes-exports.txt`/`.json`, `aztek-animation_modes-exports.txt`/`.json`,
  `aztek-animation_morph-exports.txt`/`.json`, `aztek-animation_range_cycle-exports.txt`/`.json`,
  `aztek-animation_clips-exports.txt`/`.json`, `aztek-scene-exports.txt`/`.json`,
  `aztek-scene_selection-exports.txt`/`.json`, `aztek-scene_metadata-exports.txt`/`.json`,
  `aztek-static_matrix-exports.txt`/`.json`, the `aztek-quantize_*`/`aztek-webp_*`/`aztek-compressed_optional`
  export validators, `synthetic-fixtures.txt`, `exported-outputs.txt` and `.json`, each with `.stderr` and
  `.verify.txt` where applicable. `exports-manifest.json` is the generated manifest used for
  the exported outputs.
- `aztek-env/`: isolated `HOME`/`XDG_CONFIG_HOME`/`AZTEK_PREFS` used for Aztek batch runs so the user's own
  plug-ins and preferences do not affect results.

## Individual commands

These are the commands `run.sh` runs; they are useful when chasing one direction.

Regenerate the Blender-authored fixtures and source manifest:

```sh
flatpak run --branch=stable --arch=x86_64 --command=blender org.blender.Blender \
  --background --factory-startup --python tools/gltf/blender/blender_make_fixtures.py -- \
  --out tools/gltf/blender/fixtures \
  --report build/gltf-blender/generated-fixtures/source-report.json
```

Import a Blender fixture into Aztek:

```sh
HOME="$PWD/build/gltf-blender/aztek-env/home" \
XDG_CONFIG_HOME="$PWD/build/gltf-blender/aztek-env/config" \
AZTEK_PREFS="$PWD/build/gltf-blender/aztek-env/config/aztek" \
AZTEK_GLTF_ACTION=import \
AZTEK_GLTF_INPUT="$PWD/tools/gltf/blender/fixtures/blender_geometry.glb" \
AZTEK_GLTF_REPORT="$PWD/build/gltf-blender/aztek-import/blender_geometry.glb/report.json" \
  ./build/Aztek/AppRun --batch --script "$PWD/tools/gltf/blender/aztek_gltf.py"
```

Export the Aztek baseline scene:

```sh
HOME="$PWD/build/gltf-blender/aztek-env/home" \
XDG_CONFIG_HOME="$PWD/build/gltf-blender/aztek-env/config" \
AZTEK_PREFS="$PWD/build/gltf-blender/aztek-env/config/aztek" \
AZTEK_GLTF_ACTION=export \
AZTEK_GLTF_OUTDIR="$PWD/build/gltf-blender/aztek-export" \
AZTEK_GLTF_REPORT="$PWD/build/gltf-blender/aztek-export/report.json" \
  ./build/Aztek/AppRun --batch --script "$PWD/tools/gltf/blender/aztek_gltf.py"
```

Export the Aztek geometry scene:

```sh
HOME="$PWD/build/gltf-blender/aztek-env/home" \
XDG_CONFIG_HOME="$PWD/build/gltf-blender/aztek-env/config" \
AZTEK_PREFS="$PWD/build/gltf-blender/aztek-env/config/aztek" \
AZTEK_GLTF_ACTION=export_geometry \
AZTEK_GLTF_OUTDIR="$PWD/build/gltf-blender/aztek-export" \
AZTEK_GLTF_REPORT="$PWD/build/gltf-blender/aztek-export/report-geometry.json" \
AZTEK_GLTF_FIXTURE_DIR="$PWD/crates/aztek_host/tests/fixtures/gltf" \
  ./build/Aztek/AppRun --batch --script "$PWD/tools/gltf/blender/aztek_gltf.py"
```

Export the Aztek morph scenes:

```sh
for action in export_morph export_morph_in_between export_morph_sparse export_morph_node_weights; do
  HOME="$PWD/build/gltf-blender/aztek-env/home" \
  XDG_CONFIG_HOME="$PWD/build/gltf-blender/aztek-env/config" \
  AZTEK_PREFS="$PWD/build/gltf-blender/aztek-env/config/aztek" \
  AZTEK_GLTF_ACTION="$action" \
  AZTEK_GLTF_OUTDIR="$PWD/build/gltf-blender/aztek-export" \
  AZTEK_GLTF_REPORT="$PWD/build/gltf-blender/aztek-export/report-${action#export_}.json" \
    ./build/Aztek/AppRun --batch --script "$PWD/tools/gltf/blender/aztek_gltf.py"
done
```

Export the Aztek textured scene (`.glb`, `.gltf` and `-separateBuffer`):

```sh
HOME="$PWD/build/gltf-blender/aztek-env/home" \
XDG_CONFIG_HOME="$PWD/build/gltf-blender/aztek-env/config" \
AZTEK_PREFS="$PWD/build/gltf-blender/aztek-env/config/aztek" \
AZTEK_GLTF_ACTION=export_textures \
AZTEK_GLTF_OUTDIR="$PWD/build/gltf-blender/aztek-export" \
AZTEK_GLTF_REPORT="$PWD/build/gltf-blender/aztek-export/report-textures.json" \
AZTEK_GLTF_TEXTURE_DIR="$PWD/tools/gltf/blender/fixtures" \
  ./build/Aztek/AppRun --batch --script "$PWD/tools/gltf/blender/aztek_gltf.py"
```

Import and export one #2254 PBR material fixture (`.glb` and `.gltf`):

```sh
HOME="$PWD/build/gltf-blender/aztek-env/home" \
XDG_CONFIG_HOME="$PWD/build/gltf-blender/aztek-env/config" \
AZTEK_PREFS="$PWD/build/gltf-blender/aztek-env/config/aztek" \
AZTEK_GLTF_ACTION=export_materials \
AZTEK_GLTF_MATERIAL_FIXTURE=pbr_core_channels.gltf \
AZTEK_GLTF_FIXTURE_DIR="$PWD/crates/aztek_host/tests/fixtures/gltf" \
AZTEK_GLTF_OUTDIR="$PWD/build/gltf-blender/aztek-export" \
AZTEK_GLTF_REPORT="$PWD/build/gltf-blender/aztek-export/report-pbr_core.json" \
  ./build/Aztek/AppRun --batch --script "$PWD/tools/gltf/blender/aztek_gltf.py"
```

Export the Aztek skin scenes:

```sh
for action in export_skin export_skin_multi; do
  HOME="$PWD/build/gltf-blender/aztek-env/home" \
  XDG_CONFIG_HOME="$PWD/build/gltf-blender/aztek-env/config" \
  AZTEK_PREFS="$PWD/build/gltf-blender/aztek-env/config/aztek" \
  AZTEK_GLTF_ACTION="$action" \
  AZTEK_GLTF_OUTDIR="$PWD/build/gltf-blender/aztek-export" \
  AZTEK_GLTF_REPORT="$PWD/build/gltf-blender/aztek-export/report-${action#export_}.json" \
    ./build/Aztek/AppRun --batch --script "$PWD/tools/gltf/blender/aztek_gltf.py"
done
```

Inspect raw glTF accessors and tangent data:

```sh
python3 tools/gltf/blender/inspect_gltf.py \
  --out build/gltf-blender/aztek-export/inspect-geometry.json \
  build/gltf-blender/aztek-export/aztek_geometry.glb \
  build/gltf-blender/aztek-export/aztek_geometry.gltf
python3 tools/gltf/blender/inspect_gltf.py \
  --out build/gltf-blender/aztek-export/inspect-skin.json \
  build/gltf-blender/aztek-export/aztek_skin.glb \
  build/gltf-blender/aztek-export/aztek_skin.gltf
python3 tools/gltf/blender/inspect_gltf.py \
  --out build/gltf-blender/aztek-export/inspect-skin-multi.json \
  build/gltf-blender/aztek-export/aztek_skin_multi.glb \
  build/gltf-blender/aztek-export/aztek_skin_multi.gltf
python3 tools/gltf/blender/inspect_gltf.py \
  --out build/gltf-blender/aztek-export/inspect-morph.json \
  build/gltf-blender/aztek-export/aztek_morph.glb \
  build/gltf-blender/aztek-export/aztek_morph.gltf
python3 tools/gltf/blender/inspect_gltf.py \
  --out build/gltf-blender/aztek-export/inspect-morph-in-between.json \
  build/gltf-blender/aztek-export/aztek_morph_in_between.glb \
  build/gltf-blender/aztek-export/aztek_morph_in_between.gltf
python3 tools/gltf/blender/inspect_gltf.py \
  --out build/gltf-blender/aztek-export/inspect-morph-sparse.json \
  build/gltf-blender/aztek-export/aztek_morph_sparse.glb \
  build/gltf-blender/aztek-export/aztek_morph_sparse.gltf
python3 tools/gltf/blender/inspect_gltf.py \
  --out build/gltf-blender/aztek-export/inspect-morph-node-weights.json \
  build/gltf-blender/aztek-export/aztek_morph_node_weights.glb \
  build/gltf-blender/aztek-export/aztek_morph_node_weights.gltf
python3 tools/gltf/blender/inspect_gltf.py \
  --out build/gltf-blender/aztek-export/inspect-textures.json \
  build/gltf-blender/aztek-export/aztek_textures.glb \
  build/gltf-blender/aztek-export/aztek_textures.gltf \
  build/gltf-blender/aztek-export/aztek_textures_separate.gltf
python3 tools/gltf/blender/inspect_gltf.py \
  --out build/gltf-blender/aztek-export/inspect-pbr-core.json \
  build/gltf-blender/aztek-export/aztek_pbr_core.glb \
  build/gltf-blender/aztek-export/aztek_pbr_core.gltf
```

Import an Aztek export into Blender and write its manifest:

```sh
flatpak run --branch=stable --arch=x86_64 --command=blender org.blender.Blender \
  --background --factory-startup --python tools/gltf/blender/blender_import_report.py -- \
  --input build/gltf-blender/aztek-export/aztek_geometry.glb \
  --report build/gltf-blender/blender-import/aztek_geometry.glb/report.json
```

Validate the fixtures, exports and generated outputs:

```sh
tools/gltf/validate.sh --manifest tools/gltf/blender/fixtures/manifest.json
tools/gltf/validate.sh --manifest build/gltf-blender/exports-manifest.json
tools/gltf/validate.sh --manifest crates/aztek_host/tests/fixtures/gltf/manifest.json
tools/gltf/validate.sh build/gltf-blender/aztek-export/aztek_baseline.glb \
  build/gltf-blender/aztek-export/aztek_baseline.gltf \
  build/gltf-blender/aztek-export/aztek_geometry.glb \
  build/gltf-blender/aztek-export/aztek_geometry.gltf \
  build/gltf-blender/aztek-export/aztek_skin.glb \
  build/gltf-blender/aztek-export/aztek_skin.gltf \
  build/gltf-blender/aztek-export/aztek_skin_multi.glb \
  build/gltf-blender/aztek-export/aztek_skin_multi.gltf \
  build/gltf-blender/aztek-export/aztek_morph.glb \
  build/gltf-blender/aztek-export/aztek_morph.gltf \
  build/gltf-blender/aztek-export/aztek_morph_in_between.glb \
  build/gltf-blender/aztek-export/aztek_morph_in_between.gltf \
  build/gltf-blender/aztek-export/aztek_morph_sparse.glb \
  build/gltf-blender/aztek-export/aztek_morph_sparse.gltf \
  build/gltf-blender/aztek-export/aztek_morph_node_weights.glb \
  build/gltf-blender/aztek-export/aztek_morph_node_weights.gltf \
  build/gltf-blender/aztek-export/aztek_textures.glb \
  build/gltf-blender/aztek-export/aztek_textures.gltf \
  build/gltf-blender/aztek-export/aztek_textures_separate.gltf \
  build/gltf-blender/aztek-export/aztek_pbr_core.glb \
  build/gltf-blender/aztek-export/aztek_pbr_core.gltf \
  build/gltf-blender/aztek-export/aztek_pbr_alpha_mask.glb \
  build/gltf-blender/aztek-export/aztek_pbr_alpha_mask.gltf \
  build/gltf-blender/aztek-export/aztek_pbr_unlit.glb \
  build/gltf-blender/aztek-export/aztek_pbr_unlit.gltf \
  build/gltf-blender/aztek-export/aztek_pbr_extensions.glb \
  build/gltf-blender/aztek-export/aztek_pbr_extensions.gltf \
  build/gltf-blender/aztek-export/aztek_pbr_unsupported.glb \
  build/gltf-blender/aztek-export/aztek_pbr_unsupported.gltf \
  build/gltf-blender/aztek-export/aztek_pbr_gradient.glb \
  build/gltf-blender/aztek-export/aztek_pbr_gradient.gltf
```

Verify reports directly with `tools/gltf/blender/verify.py`:

```sh
python3 tools/gltf/blender/verify.py source \
  --manifest tools/gltf/blender/fixtures/manifest.json \
  --report build/gltf-blender/generated-fixtures/source-report.json \
  --raw-report build/gltf-blender/generated-fixtures/material-raw.json
python3 tools/gltf/blender/verify.py import \
  --manifest tools/gltf/blender/fixtures/manifest.json \
  --fixture blender_geometry.glb \
  --report build/gltf-blender/aztek-import/blender_geometry.glb/report.json \
  --log build/gltf-blender/aztek-import/blender_geometry.glb/stderr.log
python3 tools/gltf/blender/verify.py export \
  --manifest tools/gltf/blender/fixtures/manifest.json \
  --case geometry \
  --aztek-report build/gltf-blender/aztek-export/report-geometry.json \
  --blender-report build/gltf-blender/blender-import/aztek_geometry.glb/report.json \
  --format aztek_geometry.glb \
  --raw-report build/gltf-blender/aztek-export/inspect-geometry.json
```

## Files

- `run.sh`: regenerates fixtures, runs both directions, resource and animation fixture imports, raw
  accessor/resource/animation inspection and validator checks, and writes reports/logs.
- `blender_make_fixtures.py`: builds the baseline, geometry, skin, morph, texture, PBR material, scene,
  combined static matrix, animation, animation-modes, WebP, Draco and meshopt Blender scenes and exports `.glb` and
  `.gltf` (`.bin` sidecars), including shape keys with default weights and normal/tangent deltas, the deterministic
  2x2 PNG/JPEG/WebP texture images, material image-texture links, packed MR/normal/emissive images,
  Mix/Math alpha/Mapping/Normal Map/`glTF Material Output` nodes, supported/unsupported extensions, multi-take NLA
  tracks, Actions-mode STEP/LINEAR/CUBICSPLINE channels and required-compression diagnostics fixtures.
- `blender_import_report.py`: imports a `.glb`/`.gltf` into clean Blender (with `disable_bone_shape=True`) and
  writes a scene manifest with geometry attributes, material factors/channels/extensions/alpha/double-sidedness and
  node graph details, loaded images, joints, skins, shape keys/morph targets and evaluated animation takes/actions.
- `blender_report.py`: shared Blender scene manifest helper, including glTF joint-frame conversion, per-position
  weight summaries, shape key names, values, local deltas and isolated bounds, material factor/texture/extension/
  alpha/occlusion graph tracing, Mapping/UV Map transforms, image datablock summaries and NLA action/take sampling.
- `aztek_gltf.py`: Aztek batch script for `importGltf` (with expected-error capture), `exportGltf`, the geometry
  export scene, the single-skin and multi-influence skin export scenes, the morph export scenes, the #2253 textured
  scene (`.glb`, `.gltf` and `-separateBuffer` `.gltf`), the #2254 PBR fixture import/export cases, the five #2255
  animation export cases, the #2256 scene/selection/metadata cases, the #2259 combined static matrix import/export
  case and the #2257/#2261 quantized static/skin/morph/UV-fallback/animation/Z-up/no-mesh, WebP, WebP-fixture and
  optional-compression fallback cases, plus Aztek scene manifests with UV, colour, normal, hard edge, joint, skin,
  weight, blendShape target, delta, bounds, material graph/channel/attribute, double-sided, file node/place2dTexture
  resource data, camera/light/extras/visibility, character clip schedule, channels and sampled take poses, joints,
  bounds and morph weights.
- `inspect_gltf.py`: standard-library raw glTF/GLB accessor, target delta, names/weights, tangent, skin, inverse bind
  matrix and weight summary, animation names/channels/samplers/targets/times/key counts/interpolation/values, plus
  buffer/image/texture/sampler resources, image bytes hashes and dimensions (PNG/JPEG/WebP), `EXT_texture_webp`
  source resolution, accessor `byteStride`/raw declared min/max/normalized component details, URI safety audit,
  complete PBR material factors/texture transforms/extensions/alpha modes/doubleSided and extension details.
- `verify.py`: compares scene manifests, joints, skins, weights, morph targets/deltas/bounds, file node/image/
  placement/shared-file resources, material graph subsets, raw accessor/target/influence/resource/material/animation
  summaries including quantized component types/byteStride/raw declared bounds/node dequantization/WebP texture
  source resolution, Blender material texture/node graph expectations, animation clips/channels/samples, expected
  import errors and validator reports against `fixtures/manifest.json`, plus dedicated extension-fixture Blender
  import checks.
- `fixtures/`: checked-in Blender-authored `baseline_static.*`, `blender_geometry.*`, `blender_skin.*`,
  `blender_morph.*`, `blender_textures.*`, `blender_materials.*`, `blender_animation.*`,
  `blender_animation_modes.*`, `blender_scene.*`, `blender_static_matrix.*`, `blender_webp.*`, `blender_draco.*` and
  `blender_meshopt.*` (including their `.bin` sidecars), `Checker One.png`, `pixel.jpg`, `Pbr RGBA.png`, `Pbr MR.png`,
  `Pbr Normal.png`, `Pbr Emissive.png`, `Pbr Emissive-Pbr MR.png`, `WebP Tile.webp`, `manifest.json` and the
  synthetic `fixtures/extensions/` diagnostics fixtures. Generated for Aztek tests with Blender 5.3.0; no third-party
  assets; covered by MIT-0. The manifest is also accepted by
  `tools/gltf/validate.sh --manifest` (`fixtures` array with `validator` expectations) and carries the `scenes`,
  `source_checks`, `source_animations`, `source_materials`, `source_raw`, `source_material_textures`, `source_images`,
  `resource_fixtures`, `animation_fixtures`, `scene_fixtures`, `extension_fixtures` and `exports` expectations used
  by `verify.py`.
