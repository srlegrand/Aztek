#!/usr/bin/env python3
"""Checks the scene manifests and validator reports produced by the Blender glTF harness.

Modes:
  source                 Compare generator source report with manifest baseline_scene.
  import                 Compare Aztek import report, top nodes and warnings with a fixture manifest entry.
  export                 Compare Aztek export report and Blender import report with manifest baseline_scene.
  validator-fixtures     Check a validate.sh --json --manifest fixture report against manifest expectations.
  validator-exports      Check a validate.sh --json file report for Aztek exports against manifest expectations.

Exit status: 0 when every check passes, 1 when any check fails, 2 for usage or unreadable inputs.
"""

import argparse
import json
import os
import sys

MATRIX_TOL = 5e-4
BOUNDS_TOL = 1e-3
MATERIAL_TOL = 1e-4


def load_json(path):
    try:
        with open(path, "r", encoding="utf-8") as handle:
            return json.load(handle)
    except (OSError, ValueError) as exc:
        raise SystemExit(f"verify.py: cannot read {path}: {exc}")


class Checker:
    def __init__(self):
        self.failures = []
        self.checks = 0

    def check(self, ok, message):
        self.checks += 1
        if ok:
            print(f"PASS {message}")
        else:
            print(f"FAIL {message}")
            self.failures.append(message)

    def close(self, summary):
        print(f"{summary}: {self.checks} checks, {len(self.failures)} failed.")
        return 1 if self.failures else 0


def close(a, b, tol):
    return abs(float(a) - float(b)) <= tol


def scaled_matrix(matrix, unit_scale):
    values = [float(item) for item in matrix]
    for index in (12, 13, 14):
        values[index] *= unit_scale
    return values


def scaled_bounds(bounds, unit_scale):
    return {
        "min": [float(item) * unit_scale for item in bounds["min"]],
        "max": [float(item) * unit_scale for item in bounds["max"]],
    }


def compare_scene(checker, label, expected_scene, actual_report, unit_scale, expected_materials=None):
    expected_objects = {item["name"]: item for item in expected_scene["objects"]}
    actual_objects = {item["name"]: item for item in actual_report.get("objects", [])}
    checker.check(
        set(actual_objects) == set(expected_objects),
        f"{label}: objects {sorted(actual_objects)} match expected {sorted(expected_objects)}",
    )
    for name in sorted(expected_objects):
        want = expected_objects[name]
        got = actual_objects.get(name)
        if got is None:
            continue
        checker.check(got.get("type") == want["type"], f"{label}/{name}: type {got.get('type')!r} is {want['type']!r}")
        checker.check(got.get("parent") == want["parent"], f"{label}/{name}: parent {got.get('parent')!r} is {want['parent']!r}")
        got_matrix = scaled_matrix(got.get("world_matrix", []), unit_scale)
        matrix_ok = len(got_matrix) == 16 and len(want["world_matrix"]) == 16 and all(
            close(got_matrix[i], want["world_matrix"][i], MATRIX_TOL) for i in range(16)
        )
        checker.check(matrix_ok, f"{label}/{name}: world matrix matches in metres (tolerance {MATRIX_TOL})")
        if not matrix_ok and len(got_matrix) == 16:
            diffs = [abs(got_matrix[i] - want["world_matrix"][i]) for i in range(16)]
            print(f"  detail {label}/{name}: max matrix difference {max(diffs):.6g}")
        if want["bounds"] is None:
            checker.check(got.get("bounds") is None, f"{label}/{name}: no bounds expected")
        else:
            got_bounds = got.get("bounds")
            if got_bounds is None:
                checker.check(False, f"{label}/{name}: bounds missing")
            else:
                got_bounds = scaled_bounds(got_bounds, unit_scale)
                bounds_ok = all(
                    close(got_bounds[edge][i], want["bounds"][edge][i], BOUNDS_TOL)
                    for edge in ("min", "max")
                    for i in range(3)
                )
                checker.check(bounds_ok, f"{label}/{name}: world bounds match in metres (tolerance {BOUNDS_TOL})")
                if not bounds_ok:
                    print(f"  detail {label}/{name}: bounds got {got_bounds} want {want['bounds']}")
        if want["mesh"] is None:
            checker.check(got.get("mesh") is None, f"{label}/{name}: no mesh expected")
        else:
            got_mesh = got.get("mesh")
            if got_mesh is None:
                checker.check(False, f"{label}/{name}: mesh missing")
                continue
            checker.check(
                int(got_mesh.get("triangles", -1)) == int(want["mesh"]["triangles"]),
                f"{label}/{name}: {got_mesh.get('triangles')} triangles equals {want['mesh']['triangles']}",
            )
            uv_names = got_mesh.get("uv_layers") or []
            uv_ok = len(uv_names) == int(want["mesh"]["uv_layers"]) and int(got_mesh.get("uv_count", 0)) > 0
            checker.check(uv_ok, f"{label}/{name}: {len(uv_names)} UV layer(s), non-empty ({got_mesh.get('uv_count')} UVs)")
            checker.check(
                sorted(got_mesh.get("materials", [])) == sorted(want["mesh"]["materials"]),
                f"{label}/{name}: materials {got_mesh.get('materials')} match {want['mesh']['materials']}",
            )
    expected_materials = expected_materials if expected_materials is not None else expected_scene["materials"]
    actual_materials = actual_report.get("materials", {})
    checker.check(
        set(actual_materials) == set(expected_materials),
        f"{label}: material set {sorted(actual_materials)} matches {sorted(expected_materials)}",
    )
    for name in sorted(expected_materials):
        want = expected_materials[name]
        got = actual_materials.get(name)
        if got is None:
            continue
        base = got.get("base_color", [])
        base_ok = len(base) == 3 and all(close(base[i], want["base_color"][i], MATERIAL_TOL) for i in range(3))
        other_ok = all(close(got.get(key, -1.0), want[key], MATERIAL_TOL) for key in ("metallic", "roughness", "opacity"))
        checker.check(base_ok and other_ok, f"{label}: material {name} factors match (base colour, metallic, roughness, opacity)")


def read_warnings(log_path):
    warnings = []
    other = []
    try:
        with open(log_path, "r", encoding="utf-8", errors="replace") as handle:
            lines = handle.readlines()
    except OSError as exc:
        raise SystemExit(f"verify.py: cannot read log {log_path}: {exc}")
    for raw in lines:
        line = raw.strip()
        if not (line.startswith("// Warning:") and line.endswith("//")):
            continue
        inner = line[len("// Warning:"):-2].strip()
        if inner.startswith("importGltf: "):
            warnings.append(inner[len("importGltf: "):])
        elif inner not in other:
            other.append(inner)
    return warnings, other


def mode_source(args, checker):
    manifest = load_json(args.manifest)
    report = load_json(args.report)
    compare_scene(checker, "generator source", manifest["baseline_scene"], report, 1.0)
    return checker.close("source manifest")


def mode_import(args, checker):
    manifest = load_json(args.manifest)
    entry = next((item for item in manifest["fixtures"] if item["file"] == args.fixture), None)
    if entry is None:
        raise SystemExit(f"verify.py: {args.fixture} is not in {args.manifest}")
    report = load_json(args.report)
    expected_import = entry["aztek_import"]
    checker.check(
        report.get("top_nodes") == expected_import["top_nodes"],
        f"import {args.fixture}: top nodes {report.get('top_nodes')} match {expected_import['top_nodes']}",
    )
    compare_scene(checker, f"aztek import {args.fixture}", manifest["baseline_scene"], report, 0.01)
    warnings, other = read_warnings(args.log)
    checker.check(not other, f"import {args.fixture}: no unrelated warnings in stderr ({other})")
    checker.check(
        warnings == expected_import["warnings"],
        f"import {args.fixture}: warnings {warnings} match {expected_import['warnings']}",
    )
    checker.check(
        len(warnings) == int(expected_import.get("warning_count", len(expected_import["warnings"]))),
        f"import {args.fixture}: warning count is {len(warnings)}",
    )
    return checker.close(f"import {args.fixture}")


def mode_export(args, checker):
    manifest = load_json(args.manifest)
    aztek = load_json(args.aztek_report)
    blender = load_json(args.blender_report)
    expected_scene = manifest["baseline_scene"]
    compare_scene(checker, "aztek export scene", expected_scene, aztek, 0.01)
    compare_scene(checker, f"blender import {args.format}", expected_scene, blender, 1.0)
    expected_result = manifest["aztek_export"]["result"]
    exports = aztek.get("exports", {})
    for ext in ("glb", "gltf"):
        got = exports.get(ext)
        if not isinstance(got, dict):
            checker.check(False, f"aztek export .{ext}: missing export result")
            continue
        ok = all(got.get(key) == expected_result[key] for key in ("nodes", "meshes", "materials", "textures", "skins", "animations", "notes"))
        checker.check(ok, f"aztek export .{ext}: result counts and notes match {expected_result}")
        if not ok:
            print(f"  detail .{ext}: got {got}")
    imported = blender.get("imported", {})
    if imported:
        checker.check(imported.get("result") == ["FINISHED"], f"blender import {args.format}: importer returned FINISHED")
    return checker.close(f"export {args.format}")


def check_validator_file(checker, label, item, expected_validator):
    counts = item.get("counts", {})
    expected_counts = expected_validator.get("counts")
    checker.check(item.get("passed") is True, f"{label}: passed expectation")
    checker.check(item.get("actual") == expected_validator.get("outcome", "pass"), f"{label}: outcome {item.get('actual')}")
    if expected_counts:
        checker.check(counts == expected_counts, f"{label}: counts {counts} match {expected_counts}")
    messages = item.get("messages", [])
    codes = [message.get("code") for message in messages]
    expected_codes = expected_validator.get("codes", [])
    checker.check(all(code in codes for code in expected_codes), f"{label}: expected code(s) {expected_codes} present")
    checker.check(
        all(code in expected_codes for code in codes),
        f"{label}: no unexpected validator codes ({codes})",
    )


def mode_validator_fixtures(args, checker):
    manifest = load_json(args.manifest)
    report = load_json(args.report)
    expected_files = [item["file"] for item in manifest["fixtures"]]
    checker.check(report.get("ok") is True, "validator fixtures: report ok")
    checker.check(report.get("mode") == "manifest", "validator fixtures: report mode is manifest")
    summary = report.get("summary", {})
    checker.check(
        summary.get("total") == len(expected_files) and summary.get("passed") == len(expected_files) and summary.get("failed") == 0,
        f"validator fixtures: summary {summary} covers {len(expected_files)} file(s)",
    )
    by_name = {os.path.basename(item.get("path", "")): item for item in report.get("files", [])}
    checker.check(set(by_name) == set(expected_files), f"validator fixtures: file set {sorted(by_name)} matches manifest")
    for entry in manifest["fixtures"]:
        item = by_name.get(entry["file"])
        if item is not None:
            check_validator_file(checker, f"validator fixture {entry['file']}", item, entry.get("validator", {}))
    return checker.close("validator fixtures")


def mode_validator_exports(args, checker):
    manifest = load_json(args.manifest)
    report = load_json(args.report)
    expected = manifest["aztek_export"]
    expected_files = expected["files"]
    checker.check(report.get("ok") is True, "validator aztek exports: report ok")
    summary = report.get("summary", {})
    checker.check(
        summary.get("total") == len(expected_files) and summary.get("passed") == len(expected_files) and summary.get("failed") == 0,
        f"validator aztek exports: summary {summary} covers {len(expected_files)} file(s)",
    )
    by_name = {os.path.basename(item.get("path", "")): item for item in report.get("files", [])}
    checker.check(set(by_name) == set(expected_files), f"validator aztek exports: file set {sorted(by_name)} matches manifest")
    for name in expected_files:
        item = by_name.get(name)
        if item is not None:
            check_validator_file(checker, f"validator aztek export {name}", item, expected["validator"])
    return checker.close("validator exports")


def main():
    parser = argparse.ArgumentParser(description="Check Blender glTF harness manifests and reports.")
    sub = parser.add_subparsers(dest="mode", required=True)

    def add_common(subparser):
        subparser.add_argument("--manifest", required=True)

    p_source = sub.add_parser("source")
    add_common(p_source)
    p_source.add_argument("--report", required=True)

    p_import = sub.add_parser("import")
    add_common(p_import)
    p_import.add_argument("--fixture", required=True)
    p_import.add_argument("--report", required=True)
    p_import.add_argument("--log", required=True)

    p_export = sub.add_parser("export")
    add_common(p_export)
    p_export.add_argument("--aztek-report", required=True)
    p_export.add_argument("--blender-report", required=True)
    p_export.add_argument("--format", required=True)

    p_vf = sub.add_parser("validator-fixtures")
    add_common(p_vf)
    p_vf.add_argument("--report", required=True)

    p_ve = sub.add_parser("validator-exports")
    add_common(p_ve)
    p_ve.add_argument("--report", required=True)

    args = parser.parse_args()
    checker = Checker()
    if args.mode == "source":
        code = mode_source(args, checker)
    elif args.mode == "import":
        code = mode_import(args, checker)
    elif args.mode == "export":
        code = mode_export(args, checker)
    elif args.mode == "validator-fixtures":
        code = mode_validator_fixtures(args, checker)
    elif args.mode == "validator-exports":
        code = mode_validator_exports(args, checker)
    else:
        raise SystemExit(f"verify.py: unknown mode {args.mode}")
    return code


if __name__ == "__main__":
    sys.exit(main())
