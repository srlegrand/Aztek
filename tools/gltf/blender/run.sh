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
UPDATE_FIXTURES=0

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
python3 "$HERE/verify.py" source --manifest "$MANIFEST" \
  --report "$ARTIFACTS/generated-fixtures/source-report.json" | tee "$ARTIFACTS/generated-fixtures/verify.txt"
if [[ "$UPDATE_FIXTURES" -eq 0 ]]; then
  for name in baseline_static.glb baseline_static.gltf baseline_static.bin; do
    if ! cmp -s "$GEN_OUT/$name" "$FIXTURES/$name"; then
      echo "run.sh: regenerated $name differs from $FIXTURES/$name; run tools/gltf/blender/run.sh --update-fixtures if intended." >&2
      exit 1
    fi
  done
  echo "PASS regenerated fixtures match checked-in fixtures (baseline_static.glb, baseline_static.gltf, baseline_static.bin)"
fi

aztek_batch() {
  local script="$1" stdout="$2" stderr="$3"
  HOME="$ARTIFACTS/aztek-env/home" \
  XDG_CONFIG_HOME="$ARTIFACTS/aztek-env/config" \
  AZTEK_PREFS="$ARTIFACTS/aztek-env/config/aztek" \
    "$AZTEK_BIN" --batch --script "$script" > "$stdout" 2> "$stderr"
}

echo "== Blender-authored fixtures -> Aztek importGltf =="
while IFS= read -r fixture; do
  dir="$ARTIFACTS/aztek-import/$fixture"
  mkdir -p "$dir"
  export AZTEK_GLTF_ACTION=import
  export AZTEK_GLTF_INPUT="$FIXTURES/$fixture"
  export AZTEK_GLTF_REPORT="$dir/report.json"
  aztek_batch "$HERE/aztek_gltf.py" "$dir/stdout.log" "$dir/stderr.log"
  python3 "$HERE/verify.py" import --manifest "$MANIFEST" --fixture "$fixture" \
    --report "$dir/report.json" --log "$dir/stderr.log" | tee "$dir/verify.txt"
done < <(python3 - "$MANIFEST" <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1], encoding="utf-8"))
for entry in manifest["fixtures"]:
    print(entry["file"])
PY
)

echo "== Aztek baseline -> exportGltf -> Blender import =="
export AZTEK_GLTF_ACTION=export
export AZTEK_GLTF_OUTDIR="$ARTIFACTS/aztek-export"
export AZTEK_GLTF_REPORT="$ARTIFACTS/aztek-export/report.json"
aztek_batch "$HERE/aztek_gltf.py" "$ARTIFACTS/aztek-export/stdout.log" "$ARTIFACTS/aztek-export/stderr.log"
for ext in glb gltf; do
  file="aztek_baseline.$ext"
  if [[ ! -s "$ARTIFACTS/aztek-export/$file" ]]; then
    echo "run.sh: Aztek did not write $ARTIFACTS/aztek-export/$file" >&2
    exit 1
  fi
  dir="$ARTIFACTS/blender-import/$file"
  mkdir -p "$dir"
  "${BLENDER_CMD[@]}" --background --factory-startup --python "$HERE/blender_import_report.py" -- \
    --input "$ARTIFACTS/aztek-export/$file" --report "$dir/report.json" \
    > "$dir/stdout.log" 2> "$dir/stderr.log"
  python3 "$HERE/verify.py" export --manifest "$MANIFEST" \
    --aztek-report "$ARTIFACTS/aztek-export/report.json" \
    --blender-report "$dir/report.json" --format "$file" | tee "$dir/verify.txt"
done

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
  --report "$ARTIFACTS/validator/blender-fixtures.json" | tee "$ARTIFACTS/validator/blender-fixtures.verify.txt"
run_validator aztek-exports \
  "$ARTIFACTS/aztek-export/aztek_baseline.glb" "$ARTIFACTS/aztek-export/aztek_baseline.gltf"
python3 "$HERE/verify.py" validator-exports --manifest "$MANIFEST" \
  --report "$ARTIFACTS/validator/aztek-exports.json" | tee "$ARTIFACTS/validator/aztek-exports.verify.txt"
run_validator synthetic-fixtures --manifest "$ROOT/crates/aztek_host/tests/fixtures/gltf/manifest.json"

echo "All Blender glTF interoperability checks passed."
echo "Artifacts: $ARTIFACTS"
