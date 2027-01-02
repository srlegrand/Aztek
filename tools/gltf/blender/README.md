# Blender glTF interoperability harness

Headless, reproducible two-way glTF 2.0 checks between Aztek and Blender 5.3. This is the optional companion harness
for issue #2258 and uses the Aztek validator runner and diagnostics from #2249. It is a local test tool; the normal
Aztek build and test tools do not use Blender or Node.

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
- Python 3 for `verify.py`.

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

1. Regenerates the Blender-authored baseline fixtures in `build/gltf-blender/generated-fixtures` with Blender and
   verifies that they are byte-for-byte identical to the checked-in fixtures in `tools/gltf/blender/fixtures`.
2. Imports the checked-in `baseline_static.glb` and `baseline_static.gltf` with Aztek `importGltf` in `--batch --script`
   mode and checks the returned top nodes, hierarchy, world matrices, world bounds, triangles, UV layers, material
   factors and import warnings.
3. Builds the same static baseline in Aztek (`upAxis z`), exports it as `aztek_baseline.glb` and `aztek_baseline.gltf`
   with `exportGltf`, and checks the export result counts and empty notes list.
4. Imports both Aztek exports into headless Blender, writes Blender scene manifests and checks hierarchy, world
   matrices, world bounds, triangles, UV layers and material factors against the same baseline manifest.
5. Runs `tools/gltf/validate.sh` and its `--json` form on the Blender fixture manifest, the Aztek exports and the
   #2249 synthetic fixture manifest, checking validator outcomes, counts and issue codes.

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

Then update `tools/gltf/blender/fixtures/manifest.json` if the expected scene changed. Without `--update-fixtures`,
the harness fails when regeneration differs from the checked-in fixtures, which keeps the baseline reproducible.

## What is checked

Both directions use the same baseline scene from `fixtures/manifest.json`:

- `FixtureRoot`: empty transform at `(0.5, -0.25, 1.0)` metres, 20 degree turn around Z.
- `Block`: 2 m cube under `FixtureRoot`, local location `(1.0, 0.5, 0.25)`, 15 degree turn around Z, scale
  `(1.2, 0.9, 0.75)`, material `Clay` (base colour `0.8, 0.25, 0.1`, metallic `0.25`, roughness `0.4`).
- `Trim`: 1 m cube under `Block`, local location `(-0.75, 0.8, 0.5)`, 35 degree turn around Z, scale
  `(0.75, 0.5, 1.25)`, material `Glossy` (base colour `0.1, 0.3, 0.8`, metallic `0.75`, roughness `0.25`).
- Both cubes have a `UVMap`/`map1` UV set. The Blender workspace is Z-up; the harness sets Aztek's scene to Z-up with
  `upAxis -ax z` so comparisons use the same orientation. World matrices are stored as 16 column-major floats and
  compared after converting Aztek centimetres to metres.

The manifests also record mesh vertex/polygon counts and UV counts for inspection, but the cross-application checks
compare triangles, UV layer count and non-empty UV data because Blender and Aztek split vertices differently on export.

## Expected differences and known limitations

These are recorded as expected diagnostics, not hidden:

- Blender writes `NORMAL` attributes on its fixtures. Aztek's importer currently leaves normals out and reports
  `vertex attributes not read: NORMAL` once per import. Both `baseline_static.glb` and `baseline_static.gltf` expect
  warning count 1 with exactly that text. See `tools/gltf/BASELINE.md` for the full importer gap list.
- Blender 5.3's glTF exporter writes `.gltf` with a separate `.bin` buffer (`GLTF_SEPARATE`); it has no embedded-JSON
  export option. The checked-in `baseline_static.gltf` therefore needs `baseline_static.bin` beside it. Aztek reads the
  external buffer without a warning.
- The baseline materials have no textures, so the Khronos validator reports two `UNUSED_OBJECT` infos for the
  `TEXCOORD_0` attributes on both sides. Both directions expect 0 errors, 0 warnings, 2 infos and the `UNUSED_OBJECT`
  code. The synthetic #2249 fixture manifest keeps its own expected outcomes (including its two expected invalid
  files).
- Aztek's batch warning is printed twice on stderr: once by the `log` capture (`WARN: importGltf: ...`) and once as
  the script history line (`// Warning: importGltf: ... //`). `verify.py` checks the script-history line and counts
  each warning once; logs are kept in the artifact directory.
- Camera, light, texture, animation, skin, morph target, sparse accessor, non-triangle and extra attribute fixtures
  are covered by the #2249 synthetic corpus. This baseline harness is intentionally static mesh, UV, material and
  transform only; extend it with new fixtures and manifest expectations for those matrices.

## Artifacts

Everything is written under `ARTIFACTS` (`build/gltf-blender` by default, ignored by Git):

- `generated-fixtures/`: Blender regenerated `baseline_static.glb`, `.gltf`, `.bin`, `source-report.json`,
  `stdout.log`, `stderr.log`, `verify.txt`.
- `aztek-import/<fixture>/`: `report.json` (Aztek scene manifest in centimetres/Z-up, including `top_nodes`),
  `stdout.log`, `stderr.log` (the importGltf diagnostics), `verify.txt`.
- `aztek-export/`: `aztek_baseline.glb`, `aztek_baseline.gltf`, `report.json` (Aztek scene manifest plus the
  `exportGltf` result objects and notes), `stdout.log`, `stderr.log`.
- `blender-import/<export>/`: `report.json` (Blender scene manifest in metres/Z-up), `stdout.log`, `stderr.log`,
  `verify.txt`.
- `validator/`: `blender-fixtures.txt` and `.json`, `aztek-exports.txt` and `.json`, `synthetic-fixtures.txt` and
  `.json`, each with `.stderr` and `.verify.txt` where applicable.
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
AZTEK_GLTF_INPUT="$PWD/tools/gltf/blender/fixtures/baseline_static.glb" \
AZTEK_GLTF_REPORT="$PWD/build/gltf-blender/aztek-import/baseline_static.glb/report.json" \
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

Import an Aztek export into Blender and write its manifest:

```sh
flatpak run --branch=stable --arch=x86_64 --command=blender org.blender.Blender \
  --background --factory-startup --python tools/gltf/blender/blender_import_report.py -- \
  --input build/gltf-blender/aztek-export/aztek_baseline.glb \
  --report build/gltf-blender/blender-import/aztek_baseline.glb/report.json
```

Validate both sides and the fixture manifest:

```sh
tools/gltf/validate.sh --manifest tools/gltf/blender/fixtures/manifest.json
tools/gltf/validate.sh build/gltf-blender/aztek-export/aztek_baseline.glb \
  build/gltf-blender/aztek-export/aztek_baseline.gltf
tools/gltf/validate.sh --manifest crates/aztek_host/tests/fixtures/gltf/manifest.json
```

Verify reports directly with `tools/gltf/blender/verify.py`:

```sh
python3 tools/gltf/blender/verify.py source \
  --manifest tools/gltf/blender/fixtures/manifest.json \
  --report build/gltf-blender/generated-fixtures/source-report.json
python3 tools/gltf/blender/verify.py import \
  --manifest tools/gltf/blender/fixtures/manifest.json \
  --fixture baseline_static.glb \
  --report build/gltf-blender/aztek-import/baseline_static.glb/report.json \
  --log build/gltf-blender/aztek-import/baseline_static.glb/stderr.log
python3 tools/gltf/blender/verify.py export \
  --manifest tools/gltf/blender/fixtures/manifest.json \
  --aztek-report build/gltf-blender/aztek-export/report.json \
  --blender-report build/gltf-blender/blender-import/aztek_baseline.glb/report.json \
  --format aztek_baseline.glb
```

## Files

- `run.sh`: builds the artifacts, runs both directions and the validator checks, and writes reports/logs.
- `blender_make_fixtures.py`: builds the Blender baseline scene and exports `.glb` and `.gltf` (`.bin` sidecar).
- `blender_import_report.py`: imports a `.glb`/`.gltf` into clean Blender and writes a scene manifest.
- `blender_report.py`: shared Blender scene manifest helper.
- `aztek_gltf.py`: Aztek batch script for `importGltf` and `exportGltf` plus Aztek scene manifests.
- `verify.py`: compares scene manifests and validator reports against `fixtures/manifest.json`.
- `fixtures/`: checked-in Blender-authored `baseline_static.glb`, `baseline_static.gltf`, `baseline_static.bin` and
  `manifest.json`. Generated for Aztek tests with Blender 5.3.0; no third-party assets; covered by MIT-0. The manifest
  is also accepted by `tools/gltf/validate.sh --manifest` (`fixtures` array with `validator` expectations) and carries
  the shared `baseline_scene`, `aztek_import` and `aztek_export` expectations used by `verify.py`.
