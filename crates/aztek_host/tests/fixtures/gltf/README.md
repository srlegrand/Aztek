# glTF test fixtures

Small synthetic glTF 2.0 files checked in for Aztek's import/export tests and for the local Khronos glTF Validator
runner. None is a third-party asset: each file is made from glTF JSON and raw little-endian buffers written for these
tests, including the inline 1x1 PNG/JPEG images, the synthetic 4x4 lossless WebP and KTX2 placeholder files under
`textures/` and the synthetic image/buffer files under `textures/` and `buffers/`.
The files are covered by the repository's MIT-0 license.

`manifest.json` is the source of truth for what each file tests. Its `import` block says whether `importGltf` succeeds
or fails, the top nodes and mesh count it makes, and the exact warning substrings and count when it succeeds. Its
`validator` block says whether the Khronos validator should pass (no errors) or fail and which issue codes it should
report. The fixtures cover vertex normals, tangents, colours, multiple UV sets, triangle strips and fans, sparse
accessors with and without a base buffer, byteStride and normalized integer accessors, point/line diagnostics and
missing attributes, morph targets with dense/sparse/normal/tangent deltas and diagnostics, skins with multiple weight
sets, inverse bind matrices, missing IBM identity, multiple skins, invalid skin data, skinned meshes under transformed
parents, animation channels and samplers with STEP/LINEAR/CUBICSPLINE interpolation, morph weights, multiple takes and
time ranges, invalid animation channels/accessors/targets, external and percent-encoded image/buffer resources,
data-URI and GLB bufferView images, sampler/texture
deduplication, missing/unreadable/unsupported image and buffer diagnostics, PBR metallic-roughness channels, factors,
alpha modes/cutoffs, doubleSided, texture transforms, supported material extensions, lossy mappings, plus the
unsupported features diagnosed by the importer.

| Fixture | Purpose |
| --- | --- |
| `valid_minimal.gltf` | Valid minimal JSON glTF with an embedded triangle buffer. |
| `valid_minimal.glb` | Valid minimal binary glTF with aligned JSON and BIN chunks. |
| `malformed_json.gltf` | Truncated JSON document; import and validator both fail clearly. |
| `truncated_glb.glb` | GLB claiming a longer JSON chunk than the file holds; import fails clearly. |
| `unsupported_required_extension.gltf` | `extensionsRequired` naming an unsupported extension; import refuses it. |
| `non_triangle_primitive.gltf` | Triangle plus `LINES` primitive; the line primitive is reported and skipped. |
| `ignored_textures.gltf` | Data-URI PNG image, sampler, texture and full material channels; textures, factors, MASK alpha, emissive and transform bind to the standard surface, with MASK cutoff and occlusion kept for export and diagnosed as renderer-lossy. |
| `ignored_skin_animation.gltf` | Skin, joint attributes, inverse bind matrices and the joint translation animation import bound as a named clip. |
| `ignored_morph_targets.gltf` | One POSITION morph target named `smile` with weight 0.5; imports as a blendShape target. |
| `ignored_cameras_lights.gltf` | Perspective camera and `KHR_lights_punctual` point light; both now import as camera and light nodes. |
| `ignored_extra_attributes.gltf` | Supported NORMAL, TANGENT, COLOR_0, TEXCOORD_0 and TEXCOORD_1 attributes; no warnings. |
| `ignored_sparse_accessor.gltf` | Sparse position accessor override on top of a base accessor; applied without warnings. |
| `geometry_attributes.gltf` | Two-triangle quad with smooth NORMAL, signed TANGENT, COLOR_0 and two distinct UV sets. |
| `hard_edge_normals.gltf` | Two faces meeting at a hard edge, with split vertices and distinct face normals. |
| `normalized_strided_attributes.gltf` | Interleaved stride-36 buffer with normalized unsigned byte/short UV and colour accessors. |
| `triangle_strip_fan.gltf` | One TRIANGLE_STRIP primitive and one TRIANGLE_FAN primitive triangulated on import. |
| `sparse_accessor_no_base.gltf` | Sparse POSITION accessor with no bufferView and unsigned byte sparse indices. |
| `points_and_lines.gltf` | Triangle plus POINTS, LINES, LINE_LOOP and LINE_STRIP primitives diagnosed and skipped. |
| `missing_position.gltf` | One primitive lacking POSITION beside a valid triangle primitive. |
| `skin_multi_set.gltf` | Six-joint chain with JOINTS_0/WEIGHTS_0 and JOINTS_1/WEIGHTS_1, one point carrying six influences. |
| `skin_ibm_bind_pose.gltf` | Column-major inverse bind matrices whose bind pose differs from the current joint pose. |
| `skin_missing_ibm.gltf` | Single-joint skin without inverseBindMatrices; identity per glTF. |
| `skin_multiple.gltf` | Two meshes bound to two independent skins with separate skeleton roots. |
| `skin_invalid_weights.gltf` | Out-of-range joint index, negative weight and all-zero vertex; diagnosed and normalized. |
| `skin_invalid_ibm.gltf` | inverseBindMatrices accessor shorter than its joint list; identity fallback diagnosed. |
| `skin_missing_weights.gltf` | Skinned primitive with JOINTS_0 but no matching WEIGHTS_0. |
| `skin_invalid_joints.gltf` | Skin joints list naming a node index that does not exist. |
| `skin_parent_transform.gltf` | Skinned mesh under a rotated and translated parent; glTF skin space ignores both transforms. |
| `morph_multiple_targets.gltf` | Two dense POSITION morph targets, names and mesh weights import in order. |
| `morph_sparse_deltas.gltf` | Sparse POSITION/NORMAL/TANGENT morph deltas with and without base buffers, plus authored normal/tangent deltas. |
| `morph_node_weights.gltf` | Two nodes sharing a morphed mesh; node weights override the mesh default weights. |
| `morph_invalid_targets.gltf` | Unresolved and short target accessors, a normal target without a base normal, and mismatched names/weights counts. |
| `morph_unequal_targets.gltf` | Primitives with different morph target counts; missing targets contribute zero deltas. |
| `external_textures.gltf` | External PNG images (`textures/checker.png` and the percent-encoded `textures/checker%20one.png`) and an external percent-encoded geometry buffer; sampler wrap/filter metadata makes file nodes. |
| `data_uri_image.gltf` | Inline JPEG data-URI image decoded and cached as an image file. |
| `glb_buffer_view_image.glb` | Binary glTF with a PNG image in a bufferView and declared `mimeType`, decoded and cached. |
| `sampler_dedup.gltf` | Duplicate inline images/samplers and repeated textures share one cached image and file node; a different sampler adds mirrored placement metadata. |
| `missing_image.gltf` | External material image that is not present; diagnosed precisely and left out. |
| `unreadable_image.gltf` | External PNG with a corrupt/truncated body; diagnosed as undecodable and left out. |
| `unsupported_image.gltf` | GIF image outside core PNG/JPEG; diagnosed as unsupported and left out. |
| `missing_buffer.gltf` | External geometry buffer that is not present; import fails naming the buffer and URI. |
| `pbr_core_channels.gltf` | Core metallic-roughness factors and base colour, packed metalness/roughness, normal (scale), occlusion (strength), emissive (texture + strength) channels, alpha BLEND, doubleSided and a rotated texture transform. |
| `pbr_alpha_mask.gltf` | Alpha MASK material with alphaCutoff and base-color alpha factor, single-sided. |
| `pbr_texture_transform_unlit.gltf` | `KHR_materials_unlit` with a rotated/offset/scaled texture transform sampling `TEXCOORD_1`. |
| `pbr_material_extensions.gltf` | Clearcoat, transmission, IOR, specular, sheen and anisotropy extensions with factors and textures; anisotropy direction channels are lossy and diagnosed. |
| `pbr_unsupported_material.gltf` | Unsupported iridescence/vendor material and texture extensions, OPAQUE alpha-factor loss and an unlit material carrying ignored non-base channels. |
| `pbr_gradient_mapping.gltf` | Shared synthetic `textures/gradient.png` used for base colour and packed metallic-roughness with factors; exact bytes round-trip. |
| `animation_trs_linear.gltf` | LINEAR translation, rotation and scale channels on a triangle node; one named clip with exact times and slerped rotation. |
| `animation_morph_weights.gltf` | One morph target with LINEAR and CUBICSPLINE morph-weight animation channels. |
| `animation_interpolation_modes.gltf` | One animation with STEP translation, LINEAR rotation and CUBICSPLINE scale, plus a CUBICSPLINE rotation animation. |
| `animation_multiple_takes.gltf` | Three takes (`Walk`, `Run` and an unnamed take) with different time ranges; named clips and generated fallback name. |
| `animation_range.gltf` | Offset input time range (0.5 s to 1.5 s) converted to frames and playback range. |
| `animation_invalid_channels.gltf` | Unsupported path, missing target, invalid node, weights without morph targets and missing sampler diagnosed deterministically. |
| `animation_invalid_accessors.gltf` | Wrong input/output formats and counts, non-increasing/negative times, unsupported interpolation and non-finite values diagnosed deterministically. |
| `animation_missing_targets.gltf` | Weight animation on a node without morph targets and a weight accessor with the wrong per-target count. |
| `animation_step_boundaries.gltf` | STEP translation, morph weight and joint channels with float32 key times near frames 1 and 13; frame 13 snaps inclusively. |
| `scene_nodes_metadata.gltf` | Transform-only roots, hidden hierarchy via `KHR_node_visibility`, node and scene extras, a second scene and an orphan node. |
| `cameras.gltf` | Perspective and orthographic cameras with aspect ratio, xmag/ymag, finite and infinite clipping, names, extras and transforms. |
| `lights_punctual.gltf` | `KHR_lights_punctual` directional, point and spot lights (also in `extensionsRequired`) with colour, intensity, range, cone angles, names and extras. |
| `unsupported_scene_properties.gltf` | Unsupported camera/light types, invalid optics/light properties, invalid references and an unknown extension diagnosed deterministically. |
| `mesh_quantization.gltf` | `KHR_mesh_quantization` quad and triangle with normalized unsigned short positions, byte/short normals and tangents, normalized/raw UVs and node dequantization transforms. |
| `mesh_quantization_morph.gltf` | Quantized base mesh with normalized short `POSITION` and `NORMAL` morph target deltas. |
| `duplicate_extensions_used.gltf` | Duplicate `KHR_mesh_quantization` entry in `extensionsUsed`; import and validator reject it. |
| `webp_texture.gltf` | External lossless WebP texture referenced only through `EXT_texture_webp` with no PNG/JPEG fallback. |
| `compressed_optional.gltf` | Optional Draco geometry, meshopt bufferView and KTX2/Basis texture extensions with fallback geometry and PNG; unsupported extensions warn and fallbacks import. |
| `compressed_required.gltf` | Required Draco, meshopt and KTX2/Basis extensions; import fails with actionable diagnostics. |
| `required_meshopt_empty_buffer.gltf` | Required meshopt extension with an unresolvable 840-byte buffer and no URI; the required-extension diagnostic must precede buffer validation. |
| `required_meshopt_empty_buffer.glb` | Same required meshopt fixture as a JSON-only GLB with a missing 840-byte BIN chunk; the required-extension diagnostic must precede the GLB buffer error. |

The Rust host test `crates/aztek_host/tests/gltf_fixtures.rs` reads `manifest.json` and checks every fixture's import
outcome, visible mesh count, warning set and count through `importGltf`, plus bound weights, bind poses and deformation
for the valid skin fixtures, morph target names, weights and deformation for the valid morph fixtures, animation clip
names, ranges, interpolation values and diagnostics for the animation fixtures, image
resource loading, cached image bytes, file-node deduplication and sampler placement for the texture fixtures, and
material graph wiring, factors, transforms, alpha modes, extensions, lossy notes and material export JSON for the PBR
material fixtures, and scene node hierarchy/extras/visibility, skipped scenes/nodes, camera optics/axes, punctual lights
and invalid camera/light diagnostics for the scene fixtures. Extension negotiation, `KHR_mesh_quantization` geometry
and morph tests, `EXT_texture_webp` round-trips and compressed extension fallback/rejection tests cover the final
extensions and compressed assets matrix. The `textures/` folder holds the synthetic 1x1 PNG/JPEG/GIF inputs, the
corrupt PNG, the 4x1 gradient PNG, the 4x4 lossless WebP image and a minimal KTX2 placeholder; `buffers/` holds the
external little-endian geometry buffer. The corpus has 68 fixtures.

From the repository root, the Khronos validator runner checks the same expectations with the pinned package:

```sh
npm ci --prefix tools/gltf
tools/gltf/validate.sh --manifest crates/aztek_host/tests/fixtures/gltf/manifest.json
```

Without `--manifest`, the validator treats every file as expected to pass (zero validator errors); that is useful for
exported scenes and ad hoc files. See `tools/gltf/README.md` for setup and options.
