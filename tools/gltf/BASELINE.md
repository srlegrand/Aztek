# glTF 2.0 baseline compatibility report

Checked 02/01/2027 against the current glTF import/export implementation and the pinned Khronos glTF Validator
`2.0.0-dev.3.10`. This report is the baseline for the glTF compatibility and Blender companion issues: it lists what
Aztek reads and writes today, the known gaps, and the commands that reproduce the validator and fixture results.

## Extension support matrix

`extensionsUsed` and `extensionsRequired` are validated on import before buffers are read or validated: a wrong JSON
type, a non-string or invalid name, a duplicate entry, a required extension missing from `extensionsUsed`, or an
unsupported required extension fails the import deterministically without a misleading buffer diagnostic. Supported
extensions are accepted in both lists; optional unsupported extensions warn once
and are ignored (fallback data still imports); unsupported required extensions fail with an actionable diagnostic.
On export, `extensionsUsed` lists only extensions needed by features actually written, in sorted order, and
`extensionsRequired` is emitted only when an extension cannot be safely ignored (currently `KHR_mesh_quantization` and
WebP-only `EXT_texture_webp`).

| Extension | Status | Import | Export | Notes |
| --- | --- | --- | --- | --- |
| `KHR_texture_transform` | Supported | Read | Written | Texture scale, offset, rotation and `texCoord` on every texture channel. |
| `KHR_materials_unlit` | Supported | Read | Written | `surfaceShader` material. |
| `KHR_materials_emissive_strength` | Supported | Read | Written | Emission intensity preserved. |
| `KHR_materials_clearcoat` | Supported | Read | Written | Coat factor, roughness, texture and normal. |
| `KHR_materials_transmission` | Supported | Read | Written | Transmission factor and texture. |
| `KHR_materials_ior` | Supported | Read | Written | Index of refraction. |
| `KHR_materials_specular` | Supported | Read | Written | Specular factor, colour and textures. |
| `KHR_materials_sheen` | Supported | Read | Written | Sheen colour, roughness and textures. |
| `KHR_materials_anisotropy` | Supported | Read | Written | Strength, rotation and texture; direction channels noted lossy on import. |
| `KHR_lights_punctual` | Supported | Read | Written | Directional, point and spot lights; written to `extensionsUsed` only when a light is written, never required. |
| `KHR_node_visibility` | Supported | Read | Written | `visible: false` only; written to `extensionsUsed` only when a hidden node is written. |
| `KHR_mesh_quantization` | Supported | Read | Written with `-quantize` | Normalized/raw byte and short positions, normals, tangents, UVs and morph deltas; bounds and node/skin dequantization transforms; required in both lists. |
| `EXT_texture_webp` | Supported | Read | Written | Pure Rust `image-webp` decoder through the existing `image` crate; WebP-only exports are required because no PNG/JPEG fallback is generated. |
| `KHR_draco_mesh_compression` | Rejected | Required fails, optional warns and falls back | Never written | No Draco decoder is built in; decompress the mesh or import an uncompressed glTF. |
| `EXT_meshopt_compression` | Rejected | Required fails, optional warns and falls back | Never written | No meshopt codec is built in; provide uncompressed buffer data or convert the asset. |
| `KHR_texture_basisu` | Rejected | Required fails, optional warns and falls back | Never written | KTX2/Basis Universal is not decoded; provide a PNG/JPEG fallback or convert the texture. |
| Other/vendor extensions | Unsupported | Optional warns as `extensions not read: ...`; required fails | Never written | Vendor-specific features outside the supported set are diagnosed rather than dropped silently. |

Dependency decision: WebP needed only the existing pure-Rust `image-webp` crate enabled through `image`'s `webp`
feature, with no native library or packaging change on any platform. Draco (C++), meshopt (C++) and Basis Universal
(KTX2 transcoder) would add native toolchains or large decoders for all-platform bundles, so they are explicitly
rejected with tested diagnostics instead.

## Commands

From the repository root:

```sh
# One-time local setup for the validator runner (normal Aztek builds do not need Node).
npm ci --prefix tools/gltf

# Validate the synthetic fixture corpus against its manifest (expected failures included).
tools/gltf/validate.sh --manifest crates/aztek_host/tests/fixtures/gltf/manifest.json

# Run the Rust fixture and diagnostic tests (no Node needed; use the agent's CPU pool as AGENTS.md directs).
tools/ci/limited-cargo.sh test -p aztek_host --test gltf_fixtures
tools/ci/limited-cargo.sh test -p aztek_host --test gltf_export
tools/ci/limited-cargo.sh test -p aztek_host --test scene_import

# Validate arbitrary exports, directories or quoted globs. Without --manifest every file is expected to pass.
tools/gltf/validate.sh path/to/export.glb path/to/export.gltf
tools/gltf/validate.sh 'exports/**/*.glb'
```

`--json` prints a timestampless structured report with per-file counts, issues, expected outcome and summary.
Exit status: 0 all passed, 1 validation or expectation failure, 2 usage/setup error. See
[`tools/gltf/README.md`](README.md) for setup details.

## Current import support

`importGltf path` returns the top nodes made (the existing top-node array shape) and logs warnings for features it
leaves out. No new feature toggles are added; the existing `-upAxis y|z|none` option is preserved.

Read:

- `.gltf` JSON with buffers as data URIs or relative files beside the `.gltf`, and `.glb` with a JSON chunk and BIN
  chunk. Relative resource URIs are percent-decoded, resolved safely inside the `.gltf` folder (absolute paths, URL
  schemes and escaping `..` paths are refused) and shared/deduplicated. Missing, unreadable or malformed buffers fail
  the import with a precise diagnostic naming the buffer index and URI.
- Default scene selection: a file's `scene` imports only its roots and descendants; without one every node imports and
  orphan nodes not in any scene are reported. Skipped other scenes/nodes are diagnosed deterministically. Transform-only
  nodes, empties and locators import as transform nodes with their `matrix` or `translation`/`rotation`/`scale`,
  names, `extras` (kept as JSON in the `gltfExtras` string attribute) and scene name/extras. `KHR_node_visibility`
  `visible: false` sets the node's `visibility`; invalid values are diagnosed. Nodes a skin names become joints.
- Cameras: perspective and orthographic entries on nodes import as camera nodes. Perspective `yfov` (radians),
  optional `aspectRatio` and `znear`/`zfar` map to focal length, horizontal/vertical film back and near/far clips
  (metres to centimetres); orthographic `xmag`/`ymag` and clipping map to `orthographicWidth`, film aspect and clips.
  Camera names and `extras` are kept on the camera shape (`gltfCameraName`/`gltfCameraExtras`), an omitted `zfar`
  stays infinite (`gltfFarClipInfinite`). Unsupported camera types, malformed projection objects, invalid values and
  unknown properties are diagnosed; invalid cameras leave their node as a transform. Camera and light node local -Z
  semantics convert correctly into a Z-up scene.
- `KHR_lights_punctual` directional, point and spot lights import as `directionalLight`, `pointLight` and `spotLight`
  nodes with colour, intensity, inverse-square decay, spot `coneAngle`/`penumbraAngle` from inner/outer cone angles,
  name/extras on the light shape (`gltfLightName`/`gltfLightExtras`), and optional `range` in centimetres on
  `gltfLightRange`. Imported lights join `defaultLightSet`. Unsupported light types, missing/invalid values,
  directional ranges, unknown properties and invalid node light index references are diagnosed; skipped definitions
  leave the node as a transform. `KHR_lights_punctual` and `KHR_node_visibility` are accepted in `extensionsRequired`.
- Skins: every `JOINTS_n`/`WEIGHTS_n` set (including multiple sets past four influences), with joint indices checked
  against the skin's joints, invalid entries dropped and deterministically reported, duplicate influences merged and
  each point's weights normalized to one. `inverseBindMatrices` are read column-major (identity when absent), and
  invalid or short accessors fall back to identity with a warning. Multiple skins create separate skinClusters with
  their bind pre-matrices, weights, bind pose and skeleton roots; joint hierarchy and transforms are preserved. A
  skinned mesh is evaluated in glTF skin space: its mesh node and ancestor transforms are ignored for skinning (rest
  and posed bounds, bind pose and inverse bind matrices are unaffected by a parent transform), while non-skinned
  meshes keep normal transform handling.
- Triangle primitives (`mode` 4), triangle strips (`mode` 5) and triangle fans (`mode` 6), with `POSITION`, optional
  `indices` (or vertex order), `NORMAL`, `TANGENT`, `COLOR_0` (VEC3 or VEC4) and every `TEXCOORD_n` set. Corner and
  index mapping is kept, so normals, tangents, colour sets, multiple UV sets, hard-edge split vertices and UV seams
  come in per corner. Normals are stored and mark hard edges; tangents keep their xyz and w bitangent sign.
- Morph targets: each primitive's `targets` `POSITION`, `NORMAL` and `TANGENT` deltas (dense and sparse core accessors,
  with or without a base buffer), `extras.targetNames`, mesh `weights` default weights and `node.weights` overrides.
  Targets become one blendShape deformer per mesh with targets in glTF order, names as target aliases, weights as they
  stand and the position, normal and tangent deltas; authored normal and tangent deltas are kept for export. Morphs
  apply before a skinCluster on the same mesh, matching glTF order. Missing targets/names/weights default to zero
  deltas, default names and zero weights with deterministic diagnostics.
- Animations: every `animations[]` entry becomes a named source clip and scheduled take on a generated character named
  after the file stem plus `Character`. Channels targeting node `translation`, `rotation`, `scale` and morph
  `weights` are read for skinned joints, mesh nodes and blendShape targets; `STEP`, `LINEAR` and `CUBICSPLINE`
  interpolation, `input`/`output` accessors and key times are converted from seconds to frames at the scene rate;
  float32 times within 1e-3 frames of a whole frame snap to it so STEP keys at frame boundaries are inclusive.
  Clip names come from `animation.name` (unnamed takes use `Take 001`, `Take 002`, ...); the first take is enabled
  and later takes are scheduled disabled on their own tracks with their own source ranges, and the playback range is
  set to the union of the imported takes' ranges. Translation, scale and weight curves keep their key times and
  CUBICSPLINE tangents; rotation `STEP` keeps its keys, `LINEAR` slerps and `CUBICSPLINE` evaluates the quaternion
  Hermite spline, sampled at key and whole frame times into Euler clip curves because Aztek clip curves interpolate
  axes independently.
- Core accessors with float and integer component types, `normalized` integer decoding for byte/short/unsigned
  components, `byteStride` interleaving, accessor offsets, and sparse overrides on a base buffer or a zero-filled
  accessor without a bufferView. Matrix accessors honour glTF's 4-byte column padding. `KHR_mesh_quantization`
  accessors decode normalized and unnormalized byte/short positions, normalized byte/short normals (renormalized
  after decoding) and tangents, normalized/raw byte/short UVs and quantized morph `POSITION`/`NORMAL`/`TANGENT`
  deltas, with node transforms and skin bind matrices applying the dequantization scale/offset. Quantized accessors
  without the extension are decoded with a deterministic diagnostic, and invalid quantized formats are left out with
  a diagnostic.
- Core images: external relative PNG/JPEG files (including percent-encoded paths), data URIs (base64 or percent
  encoded) and `.glb` bufferView images with `mimeType`. `EXT_texture_webp` textures decode WebP images (external,
  data URI or GLB bufferView) through the pure-Rust `image-webp` support in `image`, preferring the WebP source when
  present and falling back to the core source when it is not. Images are decoded to verify format/dimensions; embedded
  and data-URI bytes are cached as image files, images are deduplicated by resolved resource/content, and each
  readable texture makes a shared file node and place2dTexture through the importer's texture/file-node path.
- Samplers (wrapS/wrapT, magFilter/minFilter, with deterministic warnings for unsupported values) and textures
  (name, source image, sampler, shared file-node key) are parsed and validated for material channel binding. Invalid
  image or sampler references are diagnosed.
- Metallic-roughness materials bind to `standardSurface` graphs (or `surfaceShader` for `KHR_materials_unlit`) using
  the shared image/sampler file nodes:
  - base colour: `baseColorFactor` RGB/alpha and sRGB `baseColorTexture`, with the factor on a multiplyDivide when it
    is not white; alpha on `opacity` (through a reverse node from `outTransparency`) for BLEND/MASK or on
    `outTransparency` for surfaceShader, with the factor multiplied in.
  - metalness/roughness: `metallicFactor` and `roughnessFactor` with the packed `metallicRoughnessTexture` channels B
    (metalness) and G (roughness), each channel multiplied by its factor.
  - normal: `normalTexture` through a tangent-space `bump2d` (`bumpInterp` 1, `bumpDepth` from `scale`) into
    `normalCamera`.
  - occlusion: `occlusionTexture` on a custom colour `occlusion` attribute with `gltfOcclusionStrength` for
    `strength`; the renderer does not apply it, which is diagnosed as a lossy mapping.
  - emission: `emissiveFactor`, `emissiveTexture` and `KHR_materials_emissive_strength` (`emission` weight,
    `emissionColor`, and `gltfEmissiveStrength` metadata when the extension is present).
  - alpha and sidedness: `alphaMode` OPAQUE/MASK/BLEND, `alphaCutoff` (kept on `gltfAlphaMode`/`gltfAlphaCutoff`
    user attributes; MASK cutoff is not applied by the renderer, noted deterministically) and `doubleSided` on the
    shapes wearing the material.
  - `KHR_texture_transform` on every texture channel (`scale`/`offset`/`rotation`, converted to place2dTexture
    repeat/offset/rotateUV around the top/bottom-origin V difference) and `texCoord` UV sets (`uvSet` attribute on the
    file node); variants with different placements get separate file nodes while images/samplers stay deduplicated.
  - `KHR_materials_unlit` as surfaceShader and the supported common material extensions `KHR_materials_clearcoat`,
    `KHR_materials_transmission`, `KHR_materials_ior`, `KHR_materials_specular`, `KHR_materials_sheen` and
    `KHR_materials_anisotropy` (factors and their texture channels, with anisotropy direction channels noted lossy and
    its strength channel used). Supported required material extensions are accepted.
- Lengths from metres to centimetres; Y up into a Z-up scene (or `-upAxis z`/`none` as chosen). Normals and tangents
  change basis with the points and lengths. Camera film back/lens and light cone angles convert units; camera and
  punctual-light transforms preserve their local -Z direction in the scene's up axis.

Reported and left out (one deterministic warning per feature, deduplicated across shared meshes and resources):

- Extension negotiation runs before buffer loading: malformed `extensionsUsed`/`extensionsRequired` lists (wrong
  type, non-string, invalid name), duplicate entries, required extensions missing from `extensionsUsed`, and
  unsupported required extensions fail the import deterministically (`unsupported required extension: ...`, with an
  actionable hint for compressed formats) even when the compressed buffer data is empty or missing.
  Supported extensions are accepted in both lists. Optional unsupported extensions warn once: compressed Draco,
  meshopt and KTX2/Basis gets specific actionable notes (`...: not supported, ignored; ...`) and leaves fallback data
  in place, while other unknown/vendor extensions are listed in `extensions not read: ...`. Images referenced only by
  `KHR_texture_basisu` are left unread so the user sees the extension diagnostic once.
- Missing external images, unreadable/corrupt PNG/JPEG/WebP data, unsupported image formats or MIME types, malformed unsafe
  image URIs, invalid/out-of-range bufferView image references, unsupported sampler filter/wrap values and invalid
  texture source/sampler references. Missing/unreadable/unsupported buffers fail the import rather than being skipped.
  A material channel whose image or texture could not be bound is diagnosed (`<channel> could not be bound`).
- Unsupported material and textureInfo extensions, invalid or out-of-range material factors/alpha mode/cutoff, and
  lossy mappings: `occlusionTexture` stored on the non-rendered `occlusion` attribute, MASK cutoff preserved without
  renderer cutout, `alphaMode OPAQUE` ignoring a non-unit `baseColorFactor` alpha, unlit non-base channels ignored,
  and `anisotropyTexture` direction channels not represented (its strength channel is used).
- Scene selection, camera, light and visibility diagnostics: skipped other scenes, nodes outside the default scene,
  orphan nodes without a default scene, unsupported camera/light types, invalid optics/light values, unknown
  properties on cameras/lights, invalid camera/light references and invalid visibility values. Affected definitions
  are left out or clamped/defaulted and named by index/node; their transform nodes still import.
- Invalid animation data: empty or missing samplers/channels, invalid input or output accessor references, non-SCALAR
  or wrong-format accessors, unreadable accessors, negative, non-finite or non-increasing input times, unsupported
  interpolation values, missing samplers/targets/paths, unsupported target paths, invalid target node indices,
  duplicate targets, weight channels on nodes without morph targets, output accessor count mismatches (including
  per-target weight counts and CUBICSPLINE triple counts), invalid values and invalid rotation quaternions. Each is
  diagnosed deterministically and the affected sampler/channel/take is left out.
- Invalid morph target data: unreadable or wrong-format/width target accessors, target accessors with the wrong
  vertex count, target `NORMAL`/`TANGENT` deltas with no matching base attribute, unsupported target attributes,
  primitives with different morph target counts (missing targets contribute zero deltas), and mismatched
  `extras.targetNames` or `weights` counts are diagnosed deterministically and left out or defaulted. Duplicate
  warnings are deduplicated across shared meshes.
- Skin definitions and weights that cannot be bound: missing or empty joint lists, joints naming missing nodes,
  missing/short/unreadable/invalid `inverseBindMatrices` accessors (identity used instead), invalid skeleton roots,
  `JOINTS_n`/`WEIGHTS_n` pairs that are incomplete or have unsupported accessor formats, out-of-range joint indices,
  negative or non-finite weights, and vertices with no weights. Diagnostics are deterministic, count-based and
  deduplicated across shared meshes.
- Point and line primitive modes (`POINTS`, `LINES`, `LINE_LOOP`, `LINE_STRIP`) and unknown modes, skipped with the
  primitive's mode named.
- Primitives without `POSITION`, unreadable primitive/attribute accessors, and vertex attributes other than
  `POSITION`, `NORMAL`, `TANGENT`, `COLOR_0`, numeric `TEXCOORD_n` and `JOINTS_n`/`WEIGHTS_n` (`COLOR_1` and up,
  custom attributes).

Known import gaps beyond the diagnostics list: rotation `LINEAR`/`CUBICSPLINE` clip curves are resampled at key and
whole frame times into Euler keys (so subframe interpolation between samples is approximate), glTF has no loop flag to
import, material extensions outside the supported list (for example `KHR_materials_volume`, `KHR_materials_iridescence`,
dispersion or diffuse transmission) and vendor extensions are diagnosed and left out, occlusion and MASK cutout are
not applied by the renderer, imported light `range` is kept as metadata because the renderer has no range cutoff,
node visibility animation is not read, camera depth of field/pan-zoom is not read, no curve or line geometry and only
the default scene imports. `KHR_draco_mesh_compression`, `EXT_meshopt_compression` and `KHR_texture_basisu` payloads
are not decoded; optional uses rely on their core fallback data and required uses refuse the file with an actionable
error. `.gltf` files that require any other unsupported extension are refused rather than partially read.

## Current export support

`exportGltf path [objects...]` keeps its result object and `notes` array. Existing options are preserved:
`-all`, `-upAxis y|z`, `-materials`, `-skins`, `-blendShapes`, `-animation`, `-startTime`, `-endTime`, plus
`-separateBuffer` for a `.gltf` sibling `.bin` buffer (off by default, so the default embedded buffer is unchanged)
and `-quantize` for `KHR_mesh_quantization` vertex attributes (off by default).

Written:

- `.glb` (binary, textures embedded, deduplicated) or `.gltf` (JSON, embedded base64 buffer by default, or a sibling
  `.bin` with `-separateBuffer`; images by portable relative URI), in metres and Y up by default; Z-up scene converted
  without an extra node, or kept Z up with `-upAxis z` (noted).
- Portable `.gltf` image URIs: images already under the output folder are referenced relatively in place (with
  percent-encoded path segments); images outside it are copied beside the `.gltf` with collision-free names so no
  absolute or `..` path is ever emitted. Deduplication covers image files (canonical source path), samplers (identical
  wrap/filter settings) and textures (same image and sampler). PNG, JPEG and WebP are detected from their content;
  WebP images are emitted as `EXT_texture_webp` textures (no PNG/JPEG fallback is generated, so `EXT_texture_webp` is
  in both `extensionsUsed` and `extensionsRequired`); other, unreadable or uncopyable images are noted clearly and left
  off their material.
- Transform hierarchy leading to meshes; selected transform-only roots, empties, locators, cameras and lights and
  intermediate transforms; triangulated meshes with `POSITION`, `NORMAL`, `TANGENT`, every UV set
  (`TEXCOORD_0`, `TEXCOORD_1`, ...), `COLOR_0`, valid `uint` triangle indices and one primitive per shading group.
  Vertices split along hard edges, UV seams, colour borders and tangent differences. Stored tangents are kept when
  finite and usable; otherwise MikkTSpace tangents are computed from the first exported UV set. A mesh without UVs or
  stored tangents writes normals but no `TANGENT`. A selected camera, light or empty with or without a mesh exports its
  node; unrelated empty branches under an exported root are left out with a note. Node `extras` (`gltfExtras` JSON),
  imported scene name/extras and `KHR_node_visibility` (only for hidden nodes, with the extension in `extensionsUsed`)
  are kept. `-all` exports every top-level transform except the startup cameras.
- Quantized meshes with `-quantize`: positions are normalized unsigned-short `VEC3` with 8-byte stride and raw integer
  `min`/`max` bounds, normals and tangents are normalized signed-byte `VEC3`/`VEC4` with unit-length-aware rounding,
  and UVs inside [-1, 1] are normalized unsigned/signed short. The position dequantization scale/offset is folded into
  the mesh node transform (or into `inverseBindMatrices` for skinned meshes and animation samples), so world bounds
  stay correct. A quantized mesh sharing a node with children, a camera or a light rides on a child node of its own so
  the dequantization never moves them. Morph-target meshes keep float positions with a deterministic note while still
  quantizing other attributes; UVs outside [-1, 1] stay float with a note. `KHR_mesh_quantization` is emitted in both
  `extensionsUsed` and `extensionsRequired` only when an attribute was actually quantized.
- Cameras: selected or child Aztek camera shapes write perspective cameras (`yfov` from focal length and vertical film
  back, `aspectRatio` from the film back, metres near/far clips) or orthographic cameras (`xmag`/`ymag` from
  `orthographicWidth`, film aspect and film fit, near/far clips), with names, `extras`, infinite far clips from
  `gltfFarClipInfinite` and Z-up/Y-up semantic orientation conversion. Invalid optics/near/far values are noted or the
  camera is left out.
- Lights: selected or child `directionalLight`, `pointLight` and `spotLight` shapes write `KHR_lights_punctual` lights
  with colour, intensity, Aztek `gltfLightRange` converted to metres, spot inner/outer angles from
  `coneAngle`/`penumbraAngle`, light names/extras and node extensions; the light sits on the same node as any mesh.
  `KHR_lights_punctual` is in `extensionsUsed` only when a light is written and never `extensionsRequired`.
  Unsupported light types (`ambientLight`, `areaLight`, `volumeLight`, Arnolds and photometric lights) and lossy
  attributes (`decayRate` other than inverse-square, spot `dropoff`, `emitDiffuse`/`emitSpecular` off) are diagnosed;
  ranges on non-point/spot lights are left out with a note.
- Materials as metallic-roughness mapped from supported shading graphs: base colour factor and texture (including
  multiplyDivide factors; read from the base-colour input and its base weight, without the renderer's
  transmission-tinted preview colour, so transmission extensions keep `baseColorFactor` exact), metalness/roughness
  factors and the packed B/G `metallicRoughnessTexture` (same file node on both channels), tangent-space normal map and
  `scale` from a bump2d, occlusion texture and `strength` from the occlusion attribute, emission factor/texture and
  `KHR_materials_emissive_strength` (with exact factor/strength split preserved from import metadata), material-driven
  `doubleSided` from the shape, `alphaMode` OPAQUE/MASK/BLEND with `alphaCutoff` (from
  `gltfAlphaMode`/`gltfAlphaCutoff` metadata attributes when present, else inferred), `KHR_texture_transform` with
  repeat, offset, rotation and `texCoord`, `KHR_materials_unlit` for surfaceShader, and the supported
  `KHR_materials_clearcoat`, `KHR_materials_transmission`, `KHR_materials_ior`, `KHR_materials_specular`,
  `KHR_materials_sheen` and `KHR_materials_anisotropy` extensions with their textures/factors and normal scale.
- Skins: joints as nodes in their hierarchy, bind-pose mesh with normalized `JOINTS_n`/`WEIGHTS_n` in sets of four
  (all influences kept, duplicates merged, invalid entries dropped, unweighted points bound to the first joint and
  noted), column-major inverse bind matrices, and each skin's `skeleton` root. Meshes modified after their skin by
  another deformer are written as they stand without weights and noted.
- Blend shapes as dense morph targets with `extras.targetNames` and current weights (envelope included): hero-target
  `POSITION` deltas times per-point weights, plus `NORMAL` and `TANGENT` deltas when the base mesh has them (stored
  imported deltas, otherwise computed relative to the base normals/tangents from the deformed target shape). The base
  mesh is evaluated with every blendShape on the history at zero weight, so skipped in-betweens and other unexported
  target parts never contaminate base `POSITION`/`NORMAL`/`TANGENT`, even when the exported hero weight is not 1.
  Multiple blendShapes on a mesh are combined in history order and each blendShape's targets in target index order;
  in-betweens are skipped and noted per target with no silent loss. Dense deltas are valid glTF; imported sparse targets
  are written dense.
- Animation: every scheduled character clip driving exported objects (enabled or disabled, so imported inactive takes
  keep their clips) goes out as one named glTF animation each over the clip's scheduled range (pre/post cycles and
  time scale included), with transform, joint/skin and morph-weight channels
  using the same exported node and target mappings. A scene without such clips samples the requested frame range as
  `Take 001`. Both paths sample once per frame with LINEAR samplers from the evaluated scene curves, so imported STEP,
  LINEAR and CUBICSPLINE keys and clip loop/range behavior are preserved at frame samples and resampled on export;
  explicit `-startTime`/`-endTime` limit timeline sampling and also clip clip animations to that range; static node
  transforms use each node's authored rest/base values rather than the current clip pose. Empty,
  non-varying, out-of-range, non-exported and curve-less clips are diagnosed deterministically in `notes`.

Reported in `notes` (and shown as warnings by File > Export), deduplicated and deterministic:

- Omitted unrelated empty branches (with the node path), unsupported light types, non-mesh shapes, invalid camera
  optics/clips and lossy light attributes (decay rate, spot dropoff, emit flags, invalid/out-of-type range).
- Lossy or skipped material mappings: separate transparency texture that cannot be packed into base colour alpha,
  colour texture networks that are baked or unresolved, non-tangent-space normal or bump networks, source channels
  other than the glTF channel (for example roughness from `outAlpha` instead of G), metalness and roughness using
  different textures (only the metalness texture is written), one-sided packed metallicRoughness channel sharing, and
  texture-driven material inputs that no supported channel covers (`texture channels not written: ...`). Unsupported
  Aztek material features such as coat/transmission are now exported through their glTF extensions rather than
  noted.
- Images that are not PNG/JPEG/WebP, unreadable images, images that cannot be copied beside a `.gltf`, quantization
  notes (morph positions or out-of-range UVs kept as float), skin/bind
  limitations, left-out in-between blend shapes, missing skeleton joints, empty or unsupported clips (`has no curves`,
  `drives no exported channels`, `has no frames in the requested range`, `has no frame range`, `no channels change`)
  and the Z-up note.
- Points with more than four influences, noting that extra influences go in `JOINTS_1`/`WEIGHTS_1` and later sets
  because many consumers only read `JOINTS_0`/`WEIGHTS_0`; points with no usable weights bound to the first joint;
  meshes changed after their skin by later modifiers written without weights.

Known export gaps: morph targets are written dense (no sparse deltas) and in-betweens are skipped with a note; material
export covers the supported channels/extensions above but not `KHR_materials_volume`, iridescence, dispersion, diffuse
transmission or vendor extensions; textures are limited to PNG, JPEG and WebP; Draco, meshopt and KTX2/Basis
compression are never written; quantization keeps morph-target positions float and out-of-range UVs float with notes,
and quantized skinned meshes fold the dequantization into inverse bind matrices; animation is resampled once per frame with
LINEAR samplers (no key-time compression or STEP/CUBICSPLINE output interpolation); no extensions beyond
`KHR_texture_transform`, `KHR_materials_unlit`, `KHR_materials_emissive_strength`, clearcoat, transmission, IOR,
specular, sheen, anisotropy, `KHR_lights_punctual`, `KHR_node_visibility`, `KHR_mesh_quantization` and
`EXT_texture_webp`. `extensionsUsed` is emitted only for extensions actually written, sorted, and `extensionsRequired`
only for the required ones (`KHR_mesh_quantization`, WebP-only `EXT_texture_webp`). `KHR_lights_punctual` has no ambient,
area, volume, photometric or sky-dome light, no decay/dropoff/emit/shadow attributes and never writes `range` without
`gltfLightRange`; camera depth of field, lens squeeze, pan/zoom and film offsets are not written and only one camera or
light attaches to a node (extras are left out with a note); multiple glTF scenes are not exported (one scene with the
exported roots); visibility is static `false` only; scene name/extras live in the session from import. Feature-option
parity is limited to preserving and documenting the existing options plus the #2257 `-quantize` option.

Feature flags: `importGltf` keeps `-upAxis`; `exportGltf` keeps `-separateBuffer` for a `.gltf` sibling `.bin` buffer
(also in the glTF export options panel), `-animation`, `-startTime` and `-endTime` and all the flags listed above, and
adds `-quantize` (short `qz`, also a "Quantize mesh attributes" checkbox in the glTF export options panel) for
`KHR_mesh_quantization`. `-animation` now also exports character clips as named animations,
`-startTime`/`-endTime` still select the timeline range and clip clip ranges, and `exportGltf` keeps
`-all`, `-upAxis`, `-materials`, `-skins` and `-blendShapes`. Import metadata (alpha mode/cutoff, emissive strength,
occlusion strength, camera/light names/extras, infinite far clip, light range, node extras/options) is stored as user
attributes on imported nodes and shapes.

## Baseline validator results

Fixture corpus (`tools/gltf/validate.sh --manifest crates/aztek_host/tests/fixtures/gltf/manifest.json`):

- 68 files, 68 passed expectations: 51 expected valid (0 validator errors), 17 expected invalid: `malformed_json.gltf`
  (`INVALID_JSON`), `truncated_glb.glb` (`GLB_UNEXPECTED_END_OF_CHUNK_DATA`), `skin_invalid_weights.gltf`
  (`ACCESSOR_JOINTS_INDEX_OOB`, `ACCESSOR_WEIGHTS_NEGATIVE`, `ACCESSOR_WEIGHTS_NON_NORMALIZED`),
  `skin_invalid_ibm.gltf` (`INVALID_IBM_ACCESSOR_COUNT`), `skin_missing_weights.gltf`
  (`MESH_PRIMITIVE_JOINTS_WEIGHTS_MISMATCH`, `NODE_SKIN_WITH_NON_SKINNED_MESH`), `skin_invalid_joints.gltf`
  (`UNRESOLVED_REFERENCE`), `morph_invalid_targets.gltf` (`MESH_INVALID_WEIGHTS_COUNT`, `UNRESOLVED_REFERENCE`,
  `MESH_PRIMITIVE_MORPH_TARGET_NO_BASE_ACCESSOR`, `MESH_PRIMITIVE_MORPH_TARGET_INVALID_ATTRIBUTE_COUNT`),
  `morph_unequal_targets.gltf` (`MESH_PRIMITIVES_UNEQUAL_TARGETS_COUNT`), `missing_image.gltf` (`IO_ERROR`),
  `unreadable_image.gltf` (`IMAGE_UNEXPECTED_EOS`), `missing_buffer.gltf` (`IO_ERROR`),
  `animation_invalid_channels.gltf` (`VALUE_NOT_IN_LIST`, `UNDEFINED_PROPERTY`, `UNRESOLVED_REFERENCE`,
  `ANIMATION_CHANNEL_TARGET_NODE_WEIGHTS_NO_MORPHS`, `ANIMATION_SAMPLER_OUTPUT_ACCESSOR_INVALID_FORMAT`),
  `animation_invalid_accessors.gltf` (`ANIMATION_SAMPLER_INPUT_ACCESSOR_INVALID_FORMAT`,
  `ANIMATION_SAMPLER_OUTPUT_ACCESSOR_INVALID_COUNT`, `ANIMATION_SAMPLER_OUTPUT_ACCESSOR_INVALID_FORMAT`,
  `ACCESSOR_ANIMATION_INPUT_NON_INCREASING`, `ACCESSOR_ANIMATION_INPUT_NEGATIVE`, `ACCESSOR_INVALID_FLOAT`,
  `UNRESOLVED_REFERENCE`, `VALUE_NOT_IN_LIST`), `animation_missing_targets.gltf`
  (`ANIMATION_CHANNEL_TARGET_NODE_WEIGHTS_NO_MORPHS`, `ANIMATION_SAMPLER_OUTPUT_ACCESSOR_INVALID_COUNT`) and
  `unsupported_scene_properties.gltf` (`CAMERA_ZFAR_LEQUAL_ZNEAR`, `VALUE_NOT_IN_RANGE`, `TYPE_MISMATCH`,
  `KHR_LIGHTS_PUNCTUAL_LIGHT_SPOT_ANGLES`, `UNDEFINED_PROPERTY`, `UNRESOLVED_REFERENCE`, `VALUE_NOT_IN_LIST`,
  `UNEXPECTED_PROPERTY`), `duplicate_extensions_used.gltf` (`DUPLICATE_ELEMENTS`) and
  `required_meshopt_empty_buffer.glb` (`BUFFER_MISSING_GLB_DATA`).
- No expected-valid fixture has validator errors. The six expected-valid animation fixtures
  (`animation_trs_linear.gltf`, `animation_morph_weights.gltf`, `animation_interpolation_modes.gltf`,
  `animation_multiple_takes.gltf`, `animation_range.gltf`, `animation_step_boundaries.gltf`) and the new
  `cameras.gltf` and `lights_punctual.gltf` fixtures have 0 errors, 0 warnings and 0 infos.
  `scene_nodes_metadata.gltf` has 4 infos: the validator does not know `KHR_node_visibility` (`UNSUPPORTED_EXTENSION`)
  and reports two empty nodes and an unused orphan node (`NODE_EMPTY` twice, `UNUSED_OBJECT`).
  `unsupported_scene_properties.gltf` has 11 errors, 5 warnings and 6 infos beside its clean invalid-property import
  diagnostics. `missing_position.gltf` has 1 warning (`MESH_PRIMITIVE_NO_POSITION`) beside its valid primitive,
  `skin_parent_transform.gltf` has 1 warning (`NODE_SKINNED_MESH_NON_ROOT`) for its skinned mesh under a transformed
  parent, and `unsupported_image.gltf` has 1 warning (`IMAGE_UNRECOGNIZED_FORMAT`) beside its clean invalid-image import
  diagnostic. Info messages appear only where attributes are unused: `unsupported_required_extension.gltf` has 1
  (`UNSUPPORTED_EXTENSION`); `ignored_extra_attributes.gltf` and `geometry_attributes.gltf` have 3 each
  (`UNUSED_MESH_TANGENT` and unused `TEXCOORD_0`/`TEXCOORD_1`); `normalized_strided_attributes.gltf` has 2 (unused
  `TEXCOORD_0`/`TEXCOORD_1`); `triangle_strip_fan.gltf`, `missing_position.gltf` and `morph_sparse_deltas.gltf` have 1
  or 2 each; the morph fixture's are unused `TANGENT` and `TEXCOORD_0`. `pbr_alpha_mask.gltf` and
  `pbr_gradient_mapping.gltf` have 1 info each (unused `TANGENT`), `pbr_texture_transform_unlit.gltf` has 2 (unused
  `TANGENT` and `TEXCOORD_0`), and `pbr_unsupported_material.gltf` has 3 (two vendor extension infos and an unused
  `TANGENT`); `pbr_core_channels.gltf` and `pbr_material_extensions.gltf` have 0 errors/warnings/infos. The external,
  data-URI, GLB bufferView and sampler-dedup texture fixtures (`external_textures.gltf`, `data_uri_image.gltf`,
  `glb_buffer_view_image.glb`, `sampler_dedup.gltf`), the valid skin/morph fixtures, the valid camera/light fixtures,
  the valid animation fixtures, `webp_texture.gltf`, `mesh_quantization_morph.gltf` and the required/optional
  compressed fixtures' expected outcomes have no unexpected errors. `mesh_quantization.gltf` has 4 unused
  tangent/UV infos; `compressed_optional.gltf` has 1 `IMAGE_UNRECOGNIZED_FORMAT` warning and 5 infos (three
  `UNSUPPORTED_EXTENSION` infos for the rejected Draco, meshopt and KTX2 extensions, two unused-object infos);
  `compressed_required.gltf`, `required_meshopt_empty_buffer.gltf` and `unsupported_required_extension.gltf` have
  their `UNSUPPORTED_EXTENSION` infos (the `.glb` required meshopt fixture also has `BUFFER_MISSING_GLB_DATA`).
- Import expectations for all 68 fixtures pass in `crates/aztek_host/tests/gltf_fixtures.rs`, including exact warning
  text and counts, plus an export round-trip after each successful import. The transformed-parent fixture checks rest
  and posed world bounds, bind pose, inverse bind matrices, weights and joint hierarchy; the morph fixtures check
  target names, weights, order, deformations and diagnostics; the animation fixtures check clip names, take ranges,
  frame conversion, STEP/LINEAR/CUBICSPLINE values (including slerp and quaternion Hermite rotation and cubic weight
  tangents), morph-weight curves, joint animation import, float32 near-frame STEP boundaries and deterministic
  invalid channel/accessor/target diagnostics. The scene fixtures check transform-only hierarchy, scene node extras,
  `KHR_node_visibility`, skipped scenes/nodes/orphans, camera optics and names/extras, punctual light colour,
  intensity, range, cone angles and default-light-set membership, unsupported property diagnostics, and Z-up semantic
  axis/unit conversion for cameras and lights.
  The texture fixtures check external percent-encoded
  paths, data-URI and GLB bufferView image decoding, cached image bytes, shared file nodes, sampler wrap/mirror
  placement, and deterministic missing/unreadable/unsupported/unsafe resource diagnostics. The PBR material fixtures
  check graph wiring, factors, texture transform conversion (including rotation and texCoord), alpha modes/cutoffs,
  doubleSided, emissive strength, supported extensions, lossy diagnostics and exported JSON; a gradient PNG fixture
  checks exact byte round-trip through shared base-color/metallic-roughness channels. Extension negotiation tests
  cover every supported extension in both lists, optional vendor and compressed warnings, malformed/duplicate lists and
  required-in-used validation; new tests cover quantized geometry, quantized morphs, WebP round-trips and compressed
  fallback export.
- Round-trip exports (with `-materials false`) of all 60 fixtures that import successfully (60 `.glb` files generated by
  the fixture loop) validate with 0 errors, carrying only the known `NODE_SKINNED_MESH_NON_ROOT` warning for
  `skin_parent_transform.gltf`, the unused tangent/UV infos noted above and empty-node infos on camera/light/empty-only
  scenes. `cameras_rt.gltf`/`.glb` and `lights_rt.gltf`/`.glb` from the camera and light fixtures validate with 0 errors,
  0 warnings and 0 infos; `scene_nodes_rt.gltf`/`.glb` validate with 0 errors and only `KHR_node_visibility` unsupported
  (the validator predates that ratified extension) and empty-node infos. An authored Z-up scene with a selected camera,
  point/spot/directional lights, empty/locator rig and mesh exports to `.gltf` with `-upAxis y` and `-upAxis z` and
  validates with 0 errors, 0 warnings and one empty-node info.
- Material round-trip exports (with materials on) of `pbr_core_channels.gltf`, `pbr_alpha_mask.gltf`,
  `pbr_texture_transform_unlit.gltf`, `pbr_material_extensions.gltf`, `pbr_unsupported_material.gltf`,
  `pbr_gradient_mapping.gltf`, `ignored_textures.gltf` and `sampler_dedup.gltf` in both `.glb` and `.gltf` (16 files)
  validate with 0 errors; the only infos are unused tangents and unused `TEXCOORD_0` on the relevant fixtures, and
  `pbr_unsupported_material.gltf`'s vendor extension infos.
- Round-trip exports of the geometry fixture set in both `.glb` and `.gltf` validate with 0 errors and only the same
  unused-tangent/UV info messages. Round-trip exports of `skin_ibm_bind_pose.gltf`, `skin_multi_set.gltf` and
  `skin_multiple.gltf` validate with 0 errors and preserve bind pose, inverse bind matrices, skeleton roots, weights
  and multiple influence sets. Round-trip exports of the morph fixtures (`ignored_morph_targets.gltf`,
  `morph_multiple_targets.gltf`, `morph_sparse_deltas.gltf`, `morph_node_weights.gltf`, `morph_invalid_targets.gltf`
  and `morph_unequal_targets.gltf`) in both `.glb` and `.gltf` validate with 0 errors and only the same unused-UV/tangent
  infos, preserving names, weights and dense morph deltas. A morphed scene with an in-between, morph-weight animation
  and multiple blendShapes evaluates and exports with 0 validator errors; the in-between skip is reported in the
  export notes. The `gltf_export.rs` regression test with an in-between at 0.5 and hero weights 0.4/0.75 checks the
  exported base corners, normals and tangents are the rest shape while the hero deltas, weights and in-between note
  stay exact. Animation round-trip exports of the imported animation fixtures (named takes, STEP/CUBICSPLINE
  resampled `Interp` and `CubicSpin`, and a clip cycle export) validate with 0 errors; joint/skin and morph-weight
  clip exports validate with 0 errors (the usual skinned-mesh local-transform warning and tangent/UV infos) and report
  non-varying or out-of-range clips deterministically in `notes`. Static node transforms in clip exports use the
  authored rest/base transform (clips disabled), not the current evaluated take pose, so a take that does not animate
  a channel keeps that channel at its base value.
- Exports in `gltf_export.rs` cover out-of-tree images copied beside the `.gltf` with collision-free relative
  percent-encoded URIs and no absolute source paths, in-tree nested relative image URIs, image/texture/sampler
  deduplication (including shared PNG, JPEG and WebP entries and distinct sampler placement), embedded `.glb`
  PNG/JPEG/WebP images, unsupported-format notes, the `-separateBuffer` sibling `.bin` buffer (default embedded base64 buffer
  unchanged; ignored for `.glb`), selected transform-only roots/intermediates and omitted unrelated empty branches,
  camera-only and light-only exports, optics/clipping/range/cone mapping, `KHR_lights_punctual`/`KHR_node_visibility`
  extension declaration, unsupported light type notes and semantic Z-up basis conversion for cameras, lights and empty
  nodes. Camera and light fixture imports also exercise perspective/orthographic optics, infinite far planes, source
  names/extras, default-light-set membership, invalid property warnings and Z-up orientation.
- `-quantize` and WebP exports were validated through `run_mel`: `quantized_box.gltf`/`.glb`,
  `quantized_fixture.gltf`/`.glb` (re-exported quantized import), `quantized_morph.gltf`, `quantized_skin.glb`,
  `webp_fixture.gltf`/`.glb` all validate with 0 errors, 0 warnings; `quantized_skin.glb` has the expected
  `NODE_SKINNED_MESH_LOCAL_TRANSFORMS` warning and the rest only unused-tangent/UV infos. WebP exports contain
  `EXT_texture_webp` in both `extensionsUsed` and `extensionsRequired`, an `image/webp` GLB bufferView (or relative
  `.webp` URI beside the `.gltf`), and no core texture `source` fallback. Quantized exports contain
  `KHR_mesh_quantization` in both lists, normalized byte/short accessors, raw integer `POSITION` bounds and the
  dequantization transform on the node or inverse bind matrices.
Exported scene baseline (produced through `crates/aztek_host/examples/run_mel.rs` with a box plus sphere, a
`standardSurface`, a Z-up export and a skinned/animated arm; validated with `tools/gltf/validate.sh`):

| Exported file | Errors | Warnings | Infos | Notes |
| --- | ---: | ---: | ---: | --- |
| `export_scene.glb` | 0 | 0 | 4 | `UNUSED_MESH_TANGENT` and `UNUSED_OBJECT` for `TEXCOORD_0` on each of the two meshes. |
| `export_scene.gltf` | 0 | 0 | 4 | Same compact JSON/embedded buffer; same four tangent/UV infos. |
| `export_scene_zup.glb` | 0 | 0 | 2 | Z-up output from `-upAxis z`; one tangent and one UV info. |
| `skinned_anim.glb` | 0 | 1 | 2 | `NODE_SKINNED_MESH_LOCAL_TRANSFORMS` on `/nodes/0`; one tangent and one UV info. |
| `textured_scene.glb` | 0 | 0 | 4 | External PNG and JPEG outside the output folder embedded and deduplicated; unused tangents on three primitives and unused `TEXCOORD_0`. |
| `textured_scene.gltf` | 0 | 0 | 4 | Images copied beside the `.gltf` with relative percent-encoded URIs; same four tangent/UV infos. |
| `textured_separate.gltf` | 0 | 0 | 4 | `-separateBuffer` sibling `.bin` (`separate.bin`) with the same relative copied images; same four infos. |
| `quantized_box.gltf`/`.glb` | 0 | 0 | 2 | `-quantize` box: `KHR_mesh_quantization` in used and required, quantized byte/short accessors and raw bounds. |
| `quantized_skin.glb` | 0 | 1 | 2 | `NODE_SKINNED_MESH_LOCAL_TRANSFORMS`; quantized skinned mesh with dequantization in inverse bind matrices. |
| `webp_fixture.gltf`/`.glb` | 0 | 0 | 1 | `EXT_texture_webp` in used and required; embedded bufferView or relative `.webp` URI, no fallback source. |

All exports pass the Khronos validator with zero errors. The skin warning is the validator's note that local
transforms on a skinned mesh node are ignored by readers; Aztek's exporter keeps the node's scene transform. The
textured sample exports were produced through `run_mel` from a box with two materials reading an external PNG and
JPEG (both outside the output folder), one as a normal `.gltf`, one as `.glb` and one as `.gltf -separateBuffer`;
the `.gltf` folder held only relative copied images and (for the separate export) `separate.bin`.

The skin fixture round-trip exports (`skin_multi_set.glb`/`.gltf`, `skin_ibm_bind_pose.glb`, `skin_missing_ibm.glb`,
`skin_multiple.glb` and the normalized fallback export of `skin_invalid_weights.glb`) validate with 0 errors, 0
warnings and 0 infos. The transformed-parent fixture export (`skin_parent_transform.glb`/`.gltf`) validates with 0
errors and its `NODE_SKINNED_MESH_NON_ROOT` warning. A skinned arm scene with 3 joints writes `skeleton` and inverse
bind matrices and validates with 0 errors, the same `NODE_SKINNED_MESH_LOCAL_TRANSFORMS` warning and unused
tangent/UV infos. A mesh with a `polyExtrudeFacet` after its skinCluster writes without weights and validates with 0
errors.

## Companion work

- Fixtures, manifest expectations and diagnostic strings are the contract for import fixes and Blender round-trip
  checks; run `--manifest` after changing importer diagnostics or fixtures.
- Blender two-way validation should run the runner on exported `.glb`/`.gltf` files and compare failures against the
  known gaps above; new unsupported features should either be implemented in their own issue or diagnosed with tests.
- The runner and fixture changes are Node-free for the app build; only the optional validation step needs
  `npm ci --prefix tools/gltf`.
