#!/usr/bin/env bash
# Headless two-way Blender/Aztek glTF interoperability harness.
# Usage: tools/gltf/blender/run.sh [--update-fixtures]
# Environment:
#   AZTEK_BIN    Aztek launcher (default: build/Aztek/AppRun)
#   BLENDER      Blender command override, split like shell words
#                (default: flatpak run --branch=stable --arch=x86_64 --command=blender org.blender.Blender)
#   ARTIFACTS    Directory for reports, logs and generated files (default: build/gltf-blender)
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
FIXTURES="$HERE/fixtures"
AZTEK_BIN="${AZTEK_BIN:-$ROOT/build/Aztek/AppRun}"
ARTIFACTS="${ARTIFACTS:-$ROOT/build/gltf-blender}"
VALIDATOR="$ROOT/tools/gltf/validate.sh"
MANIFEST="$FIXTURES/manifest.json"
SYNTHETIC_MANIFEST="$ROOT/crates/aztek_host/tests/fixtures/gltf/manifest.json"
UPDATE_FIXTURES=0
FAILURES=0

usage() {
  sed -n '2,9p' "$0"
}

for arg in "$@"; do
  case "$arg" in
    --update-fixtures) UPDATE_FIXTURES=1 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "run.sh: unknown option $arg" >&2; usage >&2; exit 2 ;;
  esac
done

if [[ -n "${BLENDER:-}" ]]; then
  read -r -a BLENDER_CMD <<< "$BLENDER"
else
  BLENDER_CMD=(flatpak run --branch=stable --arch=x86_64 --command=blender org.blender.Blender)
fi

if [[ ! -x "$AZTEK_BIN" ]]; then
  echo "run.sh: Aztek binary is missing or not executable: $AZTEK_BIN" >&2
  echo "Build it first (see README.md) or set AZTEK_BIN." >&2
  exit 2
fi
if ! command -v "${BLENDER_CMD[0]}" >/dev/null 2>&1; then
  echo "run.sh: Blender command not found: ${BLENDER_CMD[0]}" >&2
  exit 2
fi
if ! command -v python3 >/dev/null 2>&1; then
  echo "run.sh: python3 is required" >&2
  exit 2
fi
if [[ ! -d "$ROOT/tools/gltf/node_modules/gltf-validator" ]]; then
  echo "run.sh: gltf-validator is not installed; run: npm ci --prefix tools/gltf" >&2
  exit 2
fi
if [[ "${BLENDER_CMD[0]}" == "flatpak" && "$ARTIFACTS" == /tmp/* ]]; then
  echo "run.sh: warning: Flatpak Blender cannot see /tmp; use ARTIFACTS under the repository or home." >&2
fi

fresh_dir() {
  rm -rf "$1"
  mkdir -p "$1"
}

mkdir -p "$(dirname "$ARTIFACTS")"
ARTIFACTS="$(cd "$(dirname "$ARTIFACTS")" && pwd)/$(basename "$ARTIFACTS")"
fresh_dir "$ARTIFACTS"
fresh_dir "$ARTIFACTS/generated-fixtures"
fresh_dir "$ARTIFACTS/aztek-env"
mkdir -p "$ARTIFACTS/aztek-env/home" "$ARTIFACTS/aztek-env/config"
fresh_dir "$ARTIFACTS/aztek-import"
fresh_dir "$ARTIFACTS/aztek-export"
fresh_dir "$ARTIFACTS/blender-import"
fresh_dir "$ARTIFACTS/validator"

echo "== Blender fixture generation =="
if [[ "$UPDATE_FIXTURES" -eq 1 ]]; then
  GEN_OUT="$FIXTURES"
else
  GEN_OUT="$ARTIFACTS/generated-fixtures"
fi
"${BLENDER_CMD[@]}" --background --factory-startup --python "$HERE/blender_make_fixtures.py" -- \
  --out "$GEN_OUT" --report "$ARTIFACTS/generated-fixtures/source-report.json" \
  > "$ARTIFACTS/generated-fixtures/stdout.log" 2> "$ARTIFACTS/generated-fixtures/stderr.log"
python3 "$HERE/inspect_gltf.py" --out "$ARTIFACTS/generated-fixtures/material-raw.json" \
  "$GEN_OUT/blender_materials.glb" "$GEN_OUT/blender_materials.gltf" \
  "$GEN_OUT/blender_animation.glb" "$GEN_OUT/blender_animation.gltf" \
  "$GEN_OUT/blender_animation_modes.glb" "$GEN_OUT/blender_animation_modes.gltf" \
  "$GEN_OUT/blender_scene.glb" "$GEN_OUT/blender_scene.gltf" \
  "$GEN_OUT/blender_static_matrix.glb" "$GEN_OUT/blender_static_matrix.gltf" \
  "$GEN_OUT/blender_webp.glb" "$GEN_OUT/blender_webp.gltf"
python3 "$HERE/verify.py" source --manifest "$MANIFEST" \
  --report "$ARTIFACTS/generated-fixtures/source-report.json" \
  --raw-report "$ARTIFACTS/generated-fixtures/material-raw.json" | tee "$ARTIFACTS/generated-fixtures/verify.txt" || FAILURES=$((FAILURES + 1))
if [[ "$UPDATE_FIXTURES" -eq 0 ]]; then
  for name in baseline_static.glb baseline_static.gltf baseline_static.bin blender_geometry.glb blender_geometry.gltf blender_geometry.bin blender_skin.glb blender_skin.gltf blender_skin.bin blender_morph.glb blender_morph.gltf blender_morph.bin blender_textures.glb blender_textures.gltf blender_textures.bin blender_materials.glb blender_materials.gltf blender_materials.bin blender_animation.glb blender_animation.gltf blender_animation.bin blender_animation_modes.glb blender_animation_modes.gltf blender_animation_modes.bin blender_scene.glb blender_scene.gltf blender_scene.bin blender_static_matrix.glb blender_static_matrix.gltf blender_static_matrix.bin blender_webp.glb blender_webp.gltf blender_webp.bin blender_draco.glb blender_draco.gltf blender_draco.bin blender_meshopt.glb blender_meshopt.gltf blender_meshopt.bin "WebP Tile.webp" "Checker One.png" pixel.jpg "Pbr RGBA.png" "Pbr MR.png" "Pbr Normal.png" "Pbr Emissive.png" "Pbr Emissive-Pbr MR.png"; do
    if ! cmp -s "$GEN_OUT/$name" "$FIXTURES/$name"; then
      echo "run.sh: regenerated $name differs from $FIXTURES/$name; run tools/gltf/blender/run.sh --update-fixtures if intended." >&2
      exit 1
    fi
  done
  echo "PASS regenerated fixtures match checked-in fixtures (baseline_static.*, blender_geometry.*, blender_skin.*, blender_morph.*, blender_textures.*, blender_materials.*, blender_animation.*, blender_animation_modes.*, blender_scene.*, blender_static_matrix.*, blender_webp.*, blender_draco.*, blender_meshopt.*)"
fi

aztek_batch() {
  local script="$1" stdout="$2" stderr="$3"
  HOME="$ARTIFACTS/aztek-env/home" \
  XDG_CONFIG_HOME="$ARTIFACTS/aztek-env/config" \
  AZTEK_PREFS="$ARTIFACTS/aztek-env/config/aztek" \
  AZTEK_GLTF_CAPTURE_ERROR=1 \
  AZTEK_GLTF_FIXTURE_DIR="$ROOT/crates/aztek_host/tests/fixtures/gltf" \
  AZTEK_GLTF_TEXTURE_DIR="$FIXTURES" \
    "$AZTEK_BIN" --batch --script "$script" > "$stdout" 2> "$stderr"
}

echo "== #2257/#2261 synthetic extension and compressed fixtures -> Aztek importGltf and Blender import =="
while IFS=$'\t' read -r fixture source outcome has_blender; do
  dir="$ARTIFACTS/aztek-import-extensions/$fixture"
  mkdir -p "$dir"
  export AZTEK_GLTF_ACTION=import
  export AZTEK_GLTF_INPUT="$ROOT/$source"
  export AZTEK_GLTF_REPORT="$dir/report.json"
  aztek_batch "$HERE/aztek_gltf.py" "$dir/stdout.log" "$dir/stderr.log"
  python3 "$HERE/verify.py" import --manifest "$MANIFEST" --fixture "$fixture" \
    --report "$dir/report.json" --log "$dir/stderr.log" | tee "$dir/verify.txt" || FAILURES=$((FAILURES + 1))
  if [[ "$has_blender" == "1" ]]; then
    bdir="$ARTIFACTS/blender-extension-import/$fixture"
    mkdir -p "$bdir"
    "${BLENDER_CMD[@]}" --background --factory-startup --python "$HERE/blender_import_report.py" -- \
      --input "$ROOT/$source" --report "$bdir/report.json" \
      > "$bdir/stdout.log" 2> "$bdir/stderr.log"
    python3 "$HERE/verify.py" extension-blender --manifest "$MANIFEST" --fixture "$fixture" \
      --report "$bdir/report.json" | tee "$bdir/verify.txt" || FAILURES=$((FAILURES + 1))
  fi
done < <(python3 - "$MANIFEST" <<'PYLIST'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for entry in manifest.get("extension_fixtures", []):
    outcome = entry["aztek_import"].get("outcome", "ok")
    has_blender = "1" if entry.get("blender_checks") else "0"
    print(entry["file"] + "\t" + entry["source"] + "\t" + outcome + "\t" + has_blender)
PYLIST
)

echo "== Blender-authored fixtures -> Aztek importGltf =="
while IFS= read -r fixture; do
  dir="$ARTIFACTS/aztek-import/$fixture"
  mkdir -p "$dir"
  export AZTEK_GLTF_ACTION=import
  export AZTEK_GLTF_INPUT="$FIXTURES/$fixture"
  export AZTEK_GLTF_REPORT="$dir/report.json"
  aztek_batch "$HERE/aztek_gltf.py" "$dir/stdout.log" "$dir/stderr.log"
  python3 "$HERE/verify.py" import --manifest "$MANIFEST" --fixture "$fixture" \
    --report "$dir/report.json" --log "$dir/stderr.log" \
    --source-report "$ARTIFACTS/generated-fixtures/source-report.json" | tee "$dir/verify.txt" || FAILURES=$((FAILURES + 1))
done < <(python3 - "$MANIFEST" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for entry in manifest["fixtures"]:
    print(entry["file"])
PY
)

echo "== #2253 synthetic resource fixtures -> Aztek importGltf =="
while IFS=$'\t' read -r fixture source; do
  dir="$ARTIFACTS/aztek-import-resources/$fixture"
  mkdir -p "$dir"
  export AZTEK_GLTF_ACTION=import
  export AZTEK_GLTF_INPUT="$ROOT/$source"
  export AZTEK_GLTF_REPORT="$dir/report.json"
  aztek_batch "$HERE/aztek_gltf.py" "$dir/stdout.log" "$dir/stderr.log"
  python3 "$HERE/verify.py" import --manifest "$MANIFEST" --fixture "$fixture" \
    --report "$dir/report.json" --log "$dir/stderr.log" | tee "$dir/verify.txt" || FAILURES=$((FAILURES + 1))
done < <(python3 - "$MANIFEST" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for entry in manifest.get("resource_fixtures", []):
    print(entry["file"] + "\t" + entry["source"])
PY
)

echo "== #2255 synthetic animation fixtures -> Aztek importGltf =="
while IFS=$'\t' read -r fixture source; do
  dir="$ARTIFACTS/aztek-import-animations/$fixture"
  mkdir -p "$dir"
  export AZTEK_GLTF_ACTION=import
  export AZTEK_GLTF_INPUT="$ROOT/$source"
  export AZTEK_GLTF_REPORT="$dir/report.json"
  aztek_batch "$HERE/aztek_gltf.py" "$dir/stdout.log" "$dir/stderr.log"
  python3 "$HERE/verify.py" import --manifest "$MANIFEST" --fixture "$fixture" \
    --report "$dir/report.json" --log "$dir/stderr.log" | tee "$dir/verify.txt" || FAILURES=$((FAILURES + 1))
done < <(python3 - "$MANIFEST" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for entry in manifest.get("animation_fixtures", []):
    print(entry["file"] + "\t" + entry["source"])
PY
)

echo "== #2256 synthetic scene fixtures -> Aztek importGltf =="
while IFS=$'\t' read -r fixture source; do
  dir="$ARTIFACTS/aztek-import-scenes/$fixture"
  mkdir -p "$dir"
  export AZTEK_GLTF_ACTION=import
  export AZTEK_GLTF_INPUT="$ROOT/$source"
  export AZTEK_GLTF_REPORT="$dir/report.json"
  aztek_batch "$HERE/aztek_gltf.py" "$dir/stdout.log" "$dir/stderr.log"
  python3 "$HERE/verify.py" import --manifest "$MANIFEST" --fixture "$fixture" \
    --report "$dir/report.json" --log "$dir/stderr.log" | tee "$dir/verify.txt" || FAILURES=$((FAILURES + 1))
done < <(python3 - "$MANIFEST" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for entry in manifest.get("scene_fixtures", []):
    print(entry["file"] + "\t" + entry["source"])
PY
)

run_export_case() {
  local case="$1" action="$2" report_name="$3" log_stem="$4"
  export AZTEK_GLTF_ACTION="$action"
  export AZTEK_GLTF_OUTDIR="$ARTIFACTS/aztek-export"
  export AZTEK_GLTF_REPORT="$ARTIFACTS/aztek-export/$report_name"
  aztek_batch "$HERE/aztek_gltf.py" "$ARTIFACTS/aztek-export/${log_stem}-stdout.log" "$ARTIFACTS/aztek-export/${log_stem}-stderr.log"
  local raw_report="${5:-}"
  while IFS= read -r file; do
    if [[ ! -s "$ARTIFACTS/aztek-export/$file" ]]; then
      echo "run.sh: Aztek did not write $ARTIFACTS/aztek-export/$file" >&2
      exit 1
    fi
    local dir="$ARTIFACTS/blender-import/$file"
    mkdir -p "$dir"
    "${BLENDER_CMD[@]}" --background --factory-startup --python "$HERE/blender_import_report.py" -- \
      --input "$ARTIFACTS/aztek-export/$file" --report "$dir/report.json" \
      > "$dir/stdout.log" 2> "$dir/stderr.log"
    local raw_args=()
    if [[ -n "$raw_report" ]]; then
      raw_args=(--raw-report "$raw_report")
    fi
    python3 "$HERE/verify.py" export --manifest "$MANIFEST" --case "$case" \
      --aztek-report "$ARTIFACTS/aztek-export/$report_name" \
      --blender-report "$dir/report.json" --format "$file" "${raw_args[@]}" | tee "$dir/verify.txt" || FAILURES=$((FAILURES + 1))
  done < <(python3 - "$MANIFEST" "$case" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for name in manifest["exports"][sys.argv[2]]["files"]:
    print(name)
PY
)
}

echo "== Aztek baseline -> exportGltf -> Blender import =="
run_export_case baseline_static export report.json baseline

echo "== Aztek geometry -> exportGltf -> raw accessor inspection -> Blender import =="
export AZTEK_GLTF_ACTION=export_geometry
export AZTEK_GLTF_OUTDIR="$ARTIFACTS/aztek-export"
export AZTEK_GLTF_REPORT="$ARTIFACTS/aztek-export/report-geometry.json"
aztek_batch "$HERE/aztek_gltf.py" "$ARTIFACTS/aztek-export/geometry-stdout.log" "$ARTIFACTS/aztek-export/geometry-stderr.log"
python3 "$HERE/inspect_gltf.py" --out "$ARTIFACTS/aztek-export/inspect-geometry.json" \
  "$ARTIFACTS/aztek-export/aztek_geometry.glb" "$ARTIFACTS/aztek-export/aztek_geometry.gltf"
while IFS= read -r file; do
  if [[ ! -s "$ARTIFACTS/aztek-export/$file" ]]; then
    echo "run.sh: Aztek did not write $ARTIFACTS/aztek-export/$file" >&2
    exit 1
  fi
  dir="$ARTIFACTS/blender-import/$file"
  mkdir -p "$dir"
  "${BLENDER_CMD[@]}" --background --factory-startup --python "$HERE/blender_import_report.py" -- \
    --input "$ARTIFACTS/aztek-export/$file" --report "$dir/report.json" \
    > "$dir/stdout.log" 2> "$dir/stderr.log"
  python3 "$HERE/verify.py" export --manifest "$MANIFEST" --case geometry \
    --aztek-report "$ARTIFACTS/aztek-export/report-geometry.json" \
    --blender-report "$dir/report.json" --format "$file" \
    --raw-report "$ARTIFACTS/aztek-export/inspect-geometry.json" | tee "$dir/verify.txt" || FAILURES=$((FAILURES + 1))
done < <(python3 - "$MANIFEST" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for name in manifest["exports"]["geometry"]["files"]:
    print(name)
PY
)

run_skin_export_case() {
  local case="$1" action="$2" report_name="$3" log_stem="$4" raw_name="$5"
  export AZTEK_GLTF_ACTION="$action"
  export AZTEK_GLTF_OUTDIR="$ARTIFACTS/aztek-export"
  export AZTEK_GLTF_REPORT="$ARTIFACTS/aztek-export/$report_name"
  aztek_batch "$HERE/aztek_gltf.py" "$ARTIFACTS/aztek-export/${log_stem}-stdout.log" "$ARTIFACTS/aztek-export/${log_stem}-stderr.log"
  local files=()
  local file
  while IFS= read -r file; do
    files+=("$ARTIFACTS/aztek-export/$file")
  done < <(python3 - "$MANIFEST" "$case" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for name in manifest["exports"][sys.argv[2]]["files"]:
    print(name)
PY
)
  local output
  for output in "${files[@]}"; do
    if [[ ! -s "$output" ]]; then
      echo "run.sh: Aztek did not write $output" >&2
      exit 1
    fi
  done
  python3 "$HERE/inspect_gltf.py" --out "$ARTIFACTS/aztek-export/$raw_name" "${files[@]}"
  for output in "${files[@]}"; do
    local name
    name="$(basename "$output")"
    local dir="$ARTIFACTS/blender-import/$name"
    mkdir -p "$dir"
    "${BLENDER_CMD[@]}" --background --factory-startup --python "$HERE/blender_import_report.py" -- \
      --input "$output" --report "$dir/report.json" \
      > "$dir/stdout.log" 2> "$dir/stderr.log"
    python3 "$HERE/verify.py" export --manifest "$MANIFEST" --case "$case" \
      --aztek-report "$AZTEK_GLTF_REPORT" \
      --blender-report "$dir/report.json" --format "$name" \
      --raw-report "$ARTIFACTS/aztek-export/$raw_name" | tee "$dir/verify.txt" || FAILURES=$((FAILURES + 1))
  done
}

echo "== Aztek skin -> exportGltf -> raw accessor inspection -> Blender import =="
run_skin_export_case skin export_skin report-skin.json skin inspect-skin.json

echo "== Aztek multi-influence skin -> exportGltf -> raw accessor inspection -> Blender import =="
run_skin_export_case skin_multi export_skin_multi report-skin_multi.json skin-multi inspect-skin-multi.json

echo "== Aztek MEL morph -> exportGltf -> raw accessor inspection -> Blender import =="
run_skin_export_case morph export_morph report-morph.json morph inspect-morph.json

echo "== Aztek in-between morph at fractional hero weight -> exportGltf -> raw accessor inspection -> Blender import =="
run_skin_export_case morph_in_between export_morph_in_between report-morph_in_between.json morph-in-between inspect-morph-in-between.json

echo "== Aztek sparse-import morph -> exportGltf -> raw accessor inspection -> Blender import =="
run_skin_export_case morph_sparse export_morph_sparse report-morph_sparse.json morph-sparse inspect-morph-sparse.json

echo "== Aztek node-weight morph -> exportGltf -> raw accessor inspection -> Blender import =="
run_skin_export_case morph_node_weights export_morph_node_weights report-morph_node_weights.json morph-node-weights inspect-morph-node-weights.json

echo "== Aztek textured scene -> exportGltf (.glb, .gltf, separate .bin) -> raw resource inspection -> Blender import =="
run_skin_export_case textures export_textures report-textures.json textures inspect-textures.json

run_material_export_case() {
  local case="$1" fixture="$2" report_name="$3" log_stem="$4" raw_name="$5"
  export AZTEK_GLTF_ACTION=export_materials
  export AZTEK_GLTF_MATERIAL_FIXTURE="$fixture"
  export AZTEK_GLTF_OUTDIR="$ARTIFACTS/aztek-export"
  export AZTEK_GLTF_REPORT="$ARTIFACTS/aztek-export/$report_name"
  aztek_batch "$HERE/aztek_gltf.py" "$ARTIFACTS/aztek-export/${log_stem}-stdout.log" "$ARTIFACTS/aztek-export/${log_stem}-stderr.log"
  local files=()
  local file
  while IFS= read -r file; do
    files+=("$ARTIFACTS/aztek-export/$file")
  done < <(python3 - "$MANIFEST" "$case" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for name in manifest["exports"][sys.argv[2]]["files"]:
    print(name)
PY
)
  local output
  for output in "${files[@]}"; do
    if [[ ! -s "$output" ]]; then
      echo "run.sh: Aztek did not write $output" >&2
      exit 1
    fi
  done
  python3 "$HERE/inspect_gltf.py" --out "$ARTIFACTS/aztek-export/$raw_name" "${files[@]}"
  for output in "${files[@]}"; do
    local name
    name="$(basename "$output")"
    local dir="$ARTIFACTS/blender-import/$name"
    mkdir -p "$dir"
    "${BLENDER_CMD[@]}" --background --factory-startup --python "$HERE/blender_import_report.py" -- \
      --input "$output" --report "$dir/report.json" \
      > "$dir/stdout.log" 2> "$dir/stderr.log"
    python3 "$HERE/verify.py" export --manifest "$MANIFEST" --case "$case" \
      --aztek-report "$AZTEK_GLTF_REPORT" \
      --blender-report "$dir/report.json" --format "$name" \
      --raw-report "$ARTIFACTS/aztek-export/$raw_name" | tee "$dir/verify.txt" || FAILURES=$((FAILURES + 1))
  done
}

echo "== Aztek #2254 PBR core fixture -> exportGltf (.glb, .gltf) -> raw material inspection -> Blender import =="
run_material_export_case pbr_core pbr_core_channels.gltf report-pbr_core.json pbr-core inspect-pbr-core.json
echo "== Aztek #2254 alpha MASK fixture -> exportGltf (.glb, .gltf) -> raw material inspection -> Blender import =="
run_material_export_case pbr_alpha_mask pbr_alpha_mask.gltf report-pbr_alpha_mask.json pbr-alpha-mask inspect-pbr-alpha-mask.json
echo "== Aztek #2254 texture transform and unlit fixture -> exportGltf (.glb, .gltf) -> raw material inspection -> Blender import =="
run_material_export_case pbr_unlit pbr_texture_transform_unlit.gltf report-pbr_unlit.json pbr-unlit inspect-pbr-unlit.json
echo "== Aztek #2254 material extensions fixture -> exportGltf (.glb, .gltf) -> raw material inspection -> Blender import =="
run_material_export_case pbr_extensions pbr_material_extensions.gltf report-pbr_extensions.json pbr-extensions inspect-pbr-extensions.json
echo "== Aztek #2254 lossy/unsupported material fixture -> exportGltf (.glb, .gltf) -> raw material inspection -> Blender import =="
run_material_export_case pbr_unsupported pbr_unsupported_material.gltf report-pbr_unsupported.json pbr-unsupported inspect-pbr-unsupported.json
echo "== Aztek #2254 gradient mapping fixture -> exportGltf (.glb, .gltf) -> raw material inspection -> Blender import =="
run_material_export_case pbr_gradient pbr_gradient_mapping.gltf report-pbr_gradient.json pbr-gradient inspect-pbr-gradient.json

run_animation_export_case() {
  local case="$1" action="$2" report_name="$3" log_stem="$4" raw_name="$5"
  export AZTEK_GLTF_ACTION="$action"
  export AZTEK_GLTF_OUTDIR="$ARTIFACTS/aztek-export"
  export AZTEK_GLTF_REPORT="$ARTIFACTS/aztek-export/$report_name"
  aztek_batch "$HERE/aztek_gltf.py" "$ARTIFACTS/aztek-export/${log_stem}-stdout.log" "$ARTIFACTS/aztek-export/${log_stem}-stderr.log"
  local files=()
  local file
  while IFS= read -r file; do
    files+=("$ARTIFACTS/aztek-export/$file")
  done < <(python3 - "$MANIFEST" "$case" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for name in manifest["exports"][sys.argv[2]]["files"]:
    print(name)
PY
)
  local output
  for output in "${files[@]}"; do
    if [[ ! -s "$output" ]]; then
      echo "run.sh: Aztek did not write $output" >&2
      exit 1
    fi
  done
  python3 "$HERE/inspect_gltf.py" --out "$ARTIFACTS/aztek-export/$raw_name" "${files[@]}"
  for output in "${files[@]}"; do
    local name
    name="$(basename "$output")"
    local dir="$ARTIFACTS/blender-import/$name"
    mkdir -p "$dir"
    "${BLENDER_CMD[@]}" --background --factory-startup --python "$HERE/blender_import_report.py" -- \
      --input "$output" --report "$dir/report.json" \
      > "$dir/stdout.log" 2> "$dir/stderr.log"
    python3 "$HERE/verify.py" export --manifest "$MANIFEST" --case "$case" \
      --aztek-report "$AZTEK_GLTF_REPORT" \
      --blender-report "$dir/report.json" --format "$name" \
      --raw-report "$ARTIFACTS/aztek-export/$raw_name" | tee "$dir/verify.txt" || FAILURES=$((FAILURES + 1))
  done
}

echo "== Aztek #2255 multiple takes fixture -> exportGltf -> raw animation inspection -> Blender import =="
run_animation_export_case animation_takes export_animation_takes report-animation_takes.json animation-takes inspect-animation-takes.json
echo "== Aztek #2255 interpolation modes fixture -> exportGltf -> raw animation inspection -> Blender import =="
run_animation_export_case animation_modes export_animation_modes report-animation_modes.json animation-modes inspect-animation-modes.json
echo "== Aztek #2255 morph weights fixture -> exportGltf -> raw animation inspection -> Blender import =="
run_animation_export_case animation_morph export_animation_morph report-animation_morph.json animation-morph inspect-animation-morph.json
echo "== Aztek #2255 range and cycle clip -> exportGltf -> raw animation inspection -> Blender import =="
run_animation_export_case animation_range_cycle export_animation_range_cycle report-animation_range_cycle.json animation-range-cycle inspect-animation-range-cycle.json
echo "== Aztek MEL multi-take rig/morph clip scene -> exportGltf -> raw animation inspection -> Blender import =="
run_animation_export_case animation_clips export_animation_clips report-animation-clips.json animation-clips inspect-animation-clips.json

echo "== Aztek #2256 scene nodes/cameras/lights -> exportGltf -> raw inspection -> Blender import =="
run_skin_export_case scene export_scene report-scene.json scene inspect-scene.json
echo "== Aztek #2256 selected empties/locator/camera/light -> exportGltf -> raw inspection -> Blender import =="
run_skin_export_case scene_selection export_scene_selection report-scene_selection.json scene-selection inspect-scene-selection.json
echo "== Aztek #2256 scene metadata/extras/visibility fixture -> exportGltf -> raw inspection -> Blender import =="
run_skin_export_case scene_metadata export_scene_metadata report-scene_metadata.json scene-metadata inspect-scene-metadata.json

echo "== Aztek #2259 combined static matrix fixture -> exportGltf -> raw inspection -> Blender import =="
export AZTEK_GLTF_STATIC_MATRIX_FIXTURE="$FIXTURES/blender_static_matrix.gltf"
run_skin_export_case static_matrix export_static_matrix report-static_matrix.json static-matrix inspect-static-matrix.json

echo "== Aztek #2257/#2261 quantized static matrix -> exportGltf -quantize -> raw inspection -> Blender import =="
run_skin_export_case quantize_static export_static_matrix_quantized report-quantize_static.json quantize-static inspect-quantize-static.json
unset AZTEK_GLTF_STATIC_MATRIX_FIXTURE
echo "== Aztek #2257/#2261 quantized skinned scene -> exportGltf -qz -> raw inspection -> Blender import =="
run_skin_export_case quantize_skin export_skin_quantized report-quantize_skin.json quantize-skin inspect-quantize-skin.json
while IFS= read -r file; do
  dir="$ARTIFACTS/aztek-reimport/$file"
  mkdir -p "$dir"
  export AZTEK_GLTF_ACTION=import
  export AZTEK_GLTF_INPUT="$ARTIFACTS/aztek-export/$file"
  export AZTEK_GLTF_REPORT="$dir/report.json"
  aztek_batch "$HERE/aztek_gltf.py" "$dir/stdout.log" "$dir/stderr.log"
  python3 "$HERE/verify.py" export-reimport --manifest "$MANIFEST" --case quantize_skin \
    --report "$dir/report.json" --log "$dir/stderr.log" | tee "$dir/verify.txt" || FAILURES=$((FAILURES + 1))
done < <(python3 - "$MANIFEST" <<'PYLIST'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for name in manifest["exports"]["quantize_skin"]["files"]:
    print(name)
PYLIST
)
echo "== Aztek #2257/#2261 quantized morph scene -> exportGltf -quantize -> raw inspection -> Blender import =="
run_skin_export_case quantize_morph export_morph_quantized report-quantize_morph.json quantize-morph inspect-quantize-morph.json
echo "== Aztek #2257/#2261 quantized UV fallback -> exportGltf -quantize -> raw inspection -> Blender import =="
run_skin_export_case quantize_uv_fallback export_quantize_uv_fallback report-quantize_uv_fallback.json quantize-uv-fallback inspect-quantize-uv-fallback.json
echo "== Aztek #2257/#2261 quantized animation -> exportGltf -quantize -animation -> raw inspection -> Blender import =="
run_skin_export_case quantize_animation export_quantize_animation report-quantize_animation.json quantize-animation inspect-quantize-animation.json
echo "== Aztek #2257/#2261 quantized Z-up -> exportGltf -quantize -upAxis z -> raw inspection =="
run_skin_export_case quantize_zup export_quantize_zup report-quantize_zup.json quantize-zup inspect-quantize-zup.json
echo "== Aztek #2257 no-mesh -quantize -> exportGltf -> raw extension-list inspection =="
run_skin_export_case quantize_no_mesh export_quantize_no_mesh report-quantize_no_mesh.json quantize-no-mesh inspect-quantize-no-mesh.json
echo "== Aztek #2257/#2261 WebP textures -> exportGltf (.glb, .gltf, separate .bin) -> raw resource inspection -> Blender import =="
run_skin_export_case webp_texture export_webp_textures report-webp.json webp inspect-webp.json
echo "== Aztek #2257 WebP fixture import -> exportGltf -> raw resource inspection -> Blender import =="
run_skin_export_case webp_fixture_roundtrip export_webp_fixture report-webp-fixture.json webp-fixture inspect-webp-fixture.json
echo "== Aztek #2257 optional-compression fallback -> exportGltf -> raw resource inspection -> Blender import =="
run_skin_export_case compressed_optional export_compressed_optional report-compressed-optional.json compressed-optional inspect-compressed-optional.json

run_validator() {
  local label="$1"
  shift
  local text="$ARTIFACTS/validator/$label.txt"
  local json="$ARTIFACTS/validator/$label.json"
  local err="$ARTIFACTS/validator/$label.stderr"
  if ! "$VALIDATOR" "$@" > "$text" 2> "$err"; then
    cat "$text" >&2
    cat "$err" >&2
    echo "run.sh: validator failed for $label" >&2
    exit 1
  fi
  if ! "$VALIDATOR" --json "$@" > "$json" 2>> "$err"; then
    cat "$json" >&2
    cat "$err" >&2
    echo "run.sh: validator JSON failed for $label" >&2
    exit 1
  fi
  cat "$text"
}

echo "== Khronos glTF Validator =="
run_validator blender-fixtures --manifest "$MANIFEST"
python3 "$HERE/verify.py" validator-fixtures --manifest "$MANIFEST" \
  --report "$ARTIFACTS/validator/blender-fixtures.json" | tee "$ARTIFACTS/validator/blender-fixtures.verify.txt" || FAILURES=$((FAILURES + 1))
run_validator aztek-baseline-exports \
  "$ARTIFACTS/aztek-export/aztek_baseline.glb" "$ARTIFACTS/aztek-export/aztek_baseline.gltf"
python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case baseline_static \
  --report "$ARTIFACTS/validator/aztek-baseline-exports.json" | tee "$ARTIFACTS/validator/aztek-baseline-exports.verify.txt" || FAILURES=$((FAILURES + 1))
run_validator aztek-geometry-exports \
  "$ARTIFACTS/aztek-export/aztek_geometry.glb" "$ARTIFACTS/aztek-export/aztek_geometry.gltf"
python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case geometry \
  --report "$ARTIFACTS/validator/aztek-geometry-exports.json" | tee "$ARTIFACTS/validator/aztek-geometry-exports.verify.txt" || FAILURES=$((FAILURES + 1))
run_validator aztek-skin-exports \
  "$ARTIFACTS/aztek-export/aztek_skin.glb" "$ARTIFACTS/aztek-export/aztek_skin.gltf"
python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case skin \
  --report "$ARTIFACTS/validator/aztek-skin-exports.json" | tee "$ARTIFACTS/validator/aztek-skin-exports.verify.txt" || FAILURES=$((FAILURES + 1))
run_validator aztek-skin-multi-exports \
  "$ARTIFACTS/aztek-export/aztek_skin_multi.glb" "$ARTIFACTS/aztek-export/aztek_skin_multi.gltf"
python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case skin_multi \
  --report "$ARTIFACTS/validator/aztek-skin-multi-exports.json" | tee "$ARTIFACTS/validator/aztek-skin-multi-exports.verify.txt" || FAILURES=$((FAILURES + 1))
run_validator aztek-morph-exports \
  "$ARTIFACTS/aztek-export/aztek_morph.glb" "$ARTIFACTS/aztek-export/aztek_morph.gltf"
python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case morph \
  --report "$ARTIFACTS/validator/aztek-morph-exports.json" | tee "$ARTIFACTS/validator/aztek-morph-exports.verify.txt" || FAILURES=$((FAILURES + 1))
run_validator aztek-morph-in-between-exports \
  "$ARTIFACTS/aztek-export/aztek_morph_in_between.glb" "$ARTIFACTS/aztek-export/aztek_morph_in_between.gltf"
python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case morph_in_between \
  --report "$ARTIFACTS/validator/aztek-morph-in-between-exports.json" | tee "$ARTIFACTS/validator/aztek-morph-in-between-exports.verify.txt" || FAILURES=$((FAILURES + 1))
run_validator aztek-morph-sparse-exports \
  "$ARTIFACTS/aztek-export/aztek_morph_sparse.glb" "$ARTIFACTS/aztek-export/aztek_morph_sparse.gltf"
python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case morph_sparse \
  --report "$ARTIFACTS/validator/aztek-morph-sparse-exports.json" | tee "$ARTIFACTS/validator/aztek-morph-sparse-exports.verify.txt" || FAILURES=$((FAILURES + 1))
run_validator aztek-morph-node-weights-exports \
  "$ARTIFACTS/aztek-export/aztek_morph_node_weights.glb" "$ARTIFACTS/aztek-export/aztek_morph_node_weights.gltf"
python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case morph_node_weights \
  --report "$ARTIFACTS/validator/aztek-morph-node-weights-exports.json" | tee "$ARTIFACTS/validator/aztek-morph-node-weights-exports.verify.txt" || FAILURES=$((FAILURES + 1))
run_validator aztek-texture-exports \
  "$ARTIFACTS/aztek-export/aztek_textures.glb" "$ARTIFACTS/aztek-export/aztek_textures.gltf" "$ARTIFACTS/aztek-export/aztek_textures_separate.gltf"
python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case textures \
  --report "$ARTIFACTS/validator/aztek-texture-exports.json" | tee "$ARTIFACTS/validator/aztek-texture-exports.verify.txt" || FAILURES=$((FAILURES + 1))
for case in pbr_core pbr_alpha_mask pbr_unlit pbr_extensions pbr_unsupported pbr_gradient; do
  mapfile -t material_files < <(python3 - "$MANIFEST" "$case" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for name in manifest["exports"][sys.argv[2]]["files"]:
    print(name)
PY
)
  material_paths=()
  for name in "${material_files[@]}"; do
    material_paths+=("$ARTIFACTS/aztek-export/$name")
  done
  run_validator "aztek-${case}-exports" "${material_paths[@]}"
  python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case "$case" \
    --report "$ARTIFACTS/validator/aztek-${case}-exports.json" | tee "$ARTIFACTS/validator/aztek-${case}-exports.verify.txt" || FAILURES=$((FAILURES + 1))
done
for case in animation_takes animation_modes animation_morph animation_range_cycle animation_clips; do
  mapfile -t animation_files < <(python3 - "$MANIFEST" "$case" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for name in manifest["exports"][sys.argv[2]]["files"]:
    print(name)
PY
)
  animation_paths=()
  for name in "${animation_files[@]}"; do
    animation_paths+=("$ARTIFACTS/aztek-export/$name")
  done
  run_validator "aztek-${case}-exports" "${animation_paths[@]}"
  python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case "$case" \
    --report "$ARTIFACTS/validator/aztek-${case}-exports.json" | tee "$ARTIFACTS/validator/aztek-${case}-exports.verify.txt" || FAILURES=$((FAILURES + 1))
done
for case in scene scene_selection scene_metadata static_matrix; do
  mapfile -t scene_files < <(python3 - "$MANIFEST" "$case" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for name in manifest["exports"][sys.argv[2]]["files"]:
    print(name)
PY
)
  scene_paths=()
  for name in "${scene_files[@]}"; do
    scene_paths+=("$ARTIFACTS/aztek-export/$name")
  done
  run_validator "aztek-${case}-exports" "${scene_paths[@]}"
  python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case "$case" \
    --report "$ARTIFACTS/validator/aztek-${case}-exports.json" | tee "$ARTIFACTS/validator/aztek-${case}-exports.verify.txt" || FAILURES=$((FAILURES + 1))
done
for case in quantize_static quantize_skin quantize_morph quantize_uv_fallback quantize_animation quantize_zup quantize_no_mesh webp_texture webp_fixture_roundtrip compressed_optional; do
  mapfile -t extension_files < <(python3 - "$MANIFEST" "$case" <<'PYLIST'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for name in manifest["exports"][sys.argv[2]]["files"]:
    print(name)
PYLIST
)
  extension_paths=()
  for name in "${extension_files[@]}"; do
    extension_paths+=("$ARTIFACTS/aztek-export/$name")
  done
  run_validator "aztek-${case}-exports" "${extension_paths[@]}"
  python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" --case "$case" \
    --report "$ARTIFACTS/validator/aztek-${case}-exports.json" | tee "$ARTIFACTS/validator/aztek-${case}-exports.verify.txt" || FAILURES=$((FAILURES + 1))
done
run_validator synthetic-fixtures --manifest "$SYNTHETIC_MANIFEST"
python3 "$HERE/verify.py" validator-summary --manifest "$SYNTHETIC_MANIFEST" \
  --report "$ARTIFACTS/validator/synthetic-fixtures.json" | tee "$ARTIFACTS/validator/synthetic-fixtures.verify.txt" || FAILURES=$((FAILURES + 1))

python3 - "$MANIFEST" "$ARTIFACTS" <<'PY'
import json, os, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
artifacts = sys.argv[2]
entries = []
for case, export in manifest["exports"].items():
    validator = export["validator"]
    for name in export["files"]:
        entries.append({
            "file": "aztek-export/" + name,
            "provenance": f"Aztek exportGltf output for {case}",
            "description": f"Aztek .{name.rsplit('.', 1)[1]} export checked against the Khronos validator.",
            "validator": validator,
        })
for fixture in manifest["fixtures"]:
    generated = os.path.join("generated-fixtures", fixture["file"])
    if os.path.exists(os.path.join(artifacts, generated)):
        entries.append({
            "file": generated,
            "provenance": fixture["provenance"],
            "description": fixture["description"],
            "validator": fixture["validator"],
        })
with open(os.path.join(artifacts, "exports-manifest.json"), "w", encoding="utf-8") as handle:
    json.dump({"schema": 1, "description": "Generated manifest for the Aztek exports and Blender regenerated fixtures.", "fixtures": entries}, handle, indent=2)
    handle.write("\n")
PY
run_validator exported-outputs --manifest "$ARTIFACTS/exports-manifest.json"

if [[ "$FAILURES" -gt 0 ]]; then
  echo "run.sh: $FAILURES check group(s) failed." >&2
  echo "Artifacts: $ARTIFACTS" >&2
  exit 1
fi
echo "All Blender glTF interoperability checks passed."
echo "Artifacts: $ARTIFACTS"
