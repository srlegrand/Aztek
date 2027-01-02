# Blender glTF interoperability harness

Headless, reproducible two-way glTF 2.0 checks between Aztek and Blender 5.3. This is the optional companion harness
for issue #2258 and uses the Aztek validator runner and diagnostics from #2249. It covers the static baseline scene
and the #2250 geometry and vertex attribute round-trip (normals, hard edges, tangents, colours and multiple UV sets).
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
   (`baseline_static.*` and `blender_geometry.*`, including the external `.bin` sidecars).
2. Imports all four checked-in fixtures (`.glb` and `.gltf` for both scenes) with Aztek `importGltf` in
   `--batch --script` mode and checks the returned top nodes, hierarchy, world matrices, world bounds, triangles, UV
   layers and values, colour sets and values, corner normals, hard edge flags where asserted, material factors and
   exact import warnings.
3. Builds the baseline scene in Aztek (`upAxis z`), exports `aztek_baseline.glb` and `aztek_baseline.gltf` with
   `exportGltf`, checks the export result counts and notes, validates them, and imports both into headless Blender to
   compare the Blender scene manifest against the baseline manifest.
4. Builds the geometry export scene in Aztek: imports the #2250 `geometry_attributes.gltf` fixture under
   `GeoExportRoot` with a non-trivial transform and adds a MEL `polyCube` (`CubeHard`) with a second UV set, vertex
   colours, hard edges and generated tangents. Exports `aztek_geometry.glb` and `aztek_geometry.gltf`, inspects the
   raw glTF accessors and buffer data, validates them, imports both into headless Blender and compares the Blender
   scene manifest and attribute values against the Aztek manifest.
5. Runs the Khronos validator in `--manifest` mode on the Blender fixture manifest, on a generated manifest covering
   the Aztek exports and regenerated Blender outputs, and on the #2249/#2250 synthetic fixture manifest. It also runs
   file-mode validation on each Aztek export case and checks expected counts and issue codes.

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

### Validator expectations

| Output | Errors | Warnings | Infos | Expected codes |
| --- | ---: | ---: | ---: | --- |
| `baseline_static.glb` / `.gltf` (Blender) | 0 | 0 | 2 | `UNUSED_OBJECT` (one per `TEXCOORD_0`) |
| `blender_geometry.glb` / `.gltf` (Blender) | 0 | 0 | 3 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0`, `TEXCOORD_1`) |
| `aztek_baseline.glb` / `.gltf` (Aztek) | 0 | 0 | 4 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (one each per mesh) |
| `aztek_geometry.glb` / `.gltf` (Aztek) | 0 | 0 | 6 | `UNUSED_MESH_TANGENT`, `UNUSED_OBJECT` (`TEXCOORD_0`, `TEXCOORD_1` per mesh) |

The synthetic fixture manifest (`crates/aztek_host/tests/fixtures/gltf/manifest.json`, 19 fixtures including the
#2250 geometry fixtures) keeps its own expectations, including its two expected invalid files (`INVALID_JSON` and
`GLB_UNEXPECTED_END_OF_CHUNK_DATA`); no expected-valid fixture has validator errors.

## Expected differences and known limitations

These are recorded as expected behavior, not hidden:

- Aztek's importer now reads `NORMAL`, `TANGENT`, `COLOR_0` and every `TEXCOORD_n` (#2250), so both baseline fixtures
  and both geometry fixtures import with zero warnings. The old #2258 `vertex attributes not read: NORMAL` warning is
  gone and must not return.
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
- Blender 5.3's glTF importer builds a material's Base Color as a Mix multiply of the vertex colour attribute and
  `baseColorFactor`. `blender_report.py` reads the factor from the Mix node's B input so material factors compare
  against Aztek; the shader still multiplies by `COLOR_0` as glTF requires.
- Blender 5.3's glTF exporter writes `.gltf` with a separate `.bin` buffer (`GLTF_SEPARATE`); it has no embedded-JSON
  export option. Both `baseline_static.gltf` and `blender_geometry.gltf` need their `.bin` sidecar beside them.
  Aztek writes `.gltf` with an embedded data-URI buffer.
- Baseline cube UV layouts differ in V between Blender's default cube UV map and Aztek's `polyCube` map, so the
  baseline manifest compares UV layer count and presence only. The geometry scene compares exact UV value sets on
  both sides because its data is authored or imported with known values.
- The baseline materials have no textures, so the Khronos validator reports `UNUSED_OBJECT` infos for `TEXCOORD_0`
  and, for the #2250 Aztek exports, `UNUSED_MESH_TANGENT` infos because no material has a normal texture. Both
  directions expect 0 errors and 0 warnings; the table above lists the exact info counts.
- Aztek's batch warning is printed twice on stderr: once by the `log` capture (`WARN: importGltf: ...`) and once as
  the script history line (`// Warning: importGltf: ... //`). `verify.py` checks the script-history line and counts
  each warning once; logs are kept in the artifact directory.
- This harness covers the #2250 geometry and vertex attribute portion. The full Blender static matrix for cameras,
  lights, textures, animation, skin, morph targets, sparse accessors, non-triangle primitives and extra attributes
  remains covered by the synthetic #2249/#2250 corpus; the broader #2259 static matrix remains blocked by
  #2253/#2254/#2256.

## Artifacts

Everything is written under `ARTIFACTS` (`build/gltf-blender` by default, ignored by Git):

- `generated-fixtures/`: Blender regenerated `baseline_static.*`, `blender_geometry.*` (`.glb`, `.gltf`, `.bin`),
  `source-report.json` (both scene manifests), `stdout.log`, `stderr.log`, `verify.txt`.
- `aztek-import/<fixture>/`: `report.json` (Aztek scene manifest in centimetres/Z-up, including `top_nodes`, UV
  values, colour sets, normals and hard edges), `stdout.log`, `stderr.log`, `verify.txt`.
- `aztek-export/`: `aztek_baseline.glb`, `aztek_baseline.gltf`, `report.json`, `baseline-stdout.log`,
  `baseline-stderr.log`; `aztek_geometry.glb`, `aztek_geometry.gltf`, `report-geometry.json`,
  `geometry-stdout.log`, `geometry-stderr.log`, `inspect-geometry.json` (raw accessor inspection).
- `blender-import/<export>/`: `report.json` (Blender scene manifest in metres/Z-up, including attribute values,
  `custom_normals`, `sharp_edges`, `attribute_names` and materials), `stdout.log`, `stderr.log`, `verify.txt`.
- `validator/`: `blender-fixtures.txt` and `.json`, `aztek-baseline-exports.txt` and `.json`,
  `aztek-geometry-exports.txt` and `.json`, `synthetic-fixtures.txt`, `exported-outputs.txt` and `.json`, each with
  `.stderr` and `.verify.txt` where applicable. `exports-manifest.json` is the generated manifest used for the
  exported outputs.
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

Inspect raw glTF accessors and tangent data:

```sh
python3 tools/gltf/blender/inspect_gltf.py \
  --out build/gltf-blender/aztek-export/inspect-geometry.json \
  build/gltf-blender/aztek-export/aztek_geometry.glb \
  build/gltf-blender/aztek-export/aztek_geometry.gltf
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
  build/gltf-blender/aztek-export/aztek_geometry.gltf
```

Verify reports directly with `tools/gltf/blender/verify.py`:

```sh
python3 tools/gltf/blender/verify.py source \
  --manifest tools/gltf/blender/fixtures/manifest.json \
  --report build/gltf-blender/generated-fixtures/source-report.json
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

- `run.sh`: regenerates fixtures, runs both directions, raw accessor inspection and validator checks, and writes
  reports/logs.
- `blender_make_fixtures.py`: builds the baseline and geometry Blender scenes and exports `.glb` and `.gltf` (`.bin`
  sidecars).
- `blender_import_report.py`: imports a `.glb`/`.gltf` into clean Blender and writes a scene manifest with geometry
  attributes and material factors.
- `blender_report.py`: shared Blender scene manifest helper.
- `aztek_gltf.py`: Aztek batch script for `importGltf`, `exportGltf` and the geometry export scene, plus Aztek scene
  manifests with UV, colour and normal values and hard edge counts.
- `inspect_gltf.py`: standard-library raw glTF/GLB accessor and tangent summary.
- `verify.py`: compares scene manifests, raw accessor summaries and validator reports against `fixtures/manifest.json`.
- `fixtures/`: checked-in Blender-authored `baseline_static.glb`, `baseline_static.gltf`, `baseline_static.bin`,
  `blender_geometry.glb`, `blender_geometry.gltf`, `blender_geometry.bin` and `manifest.json`. Generated for Aztek
  tests with Blender 5.3.0; no third-party assets; covered by MIT-0. The manifest is also accepted by
  `tools/gltf/validate.sh --manifest` (`fixtures` array with `validator` expectations) and carries the `scenes`,
  `source_checks` and `exports` expectations used by `verify.py`.
