#!/usr/bin/env python3
"""Checks the scene manifests, raw glTF inspections and validator reports produced by the Blender glTF harness.

Modes:
  source                 Compare generator source report with the manifest scenes and source checks.
  import                 Compare Aztek import report, top nodes, warnings and hard edge counts with a fixture entry.
  export                 Compare Aztek export report, Blender import report and raw glTF inspection with an export case.
  validator-fixtures     Check a validate.sh --json --manifest fixture report against manifest expectations.
  validator-exports      Check a validate.sh --json file report for an export case against manifest expectations.

Exit status: 0 when every check passes, 1 when any check fails, 2 for usage or unreadable inputs.
"""

import argparse
import json
import os
import sys

MATRIX_TOL = 5e-4
BOUNDS_TOL = 1e-3
MATERIAL_TOL = 1e-4
UV_TOL = 1e-3
COLOR_TOL = 0.005
NORMAL_TOL = 2e-3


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


def compare_rows(checker, label, expected_rows, actual_rows, width, tol):
    if len(expected_rows) != len(actual_rows):
        checker.check(False, f"{label}: {len(actual_rows)} unique row(s) match {len(expected_rows)}")
        return
    mismatch = None
    for expected, actual in zip(expected_rows, actual_rows):
        if len(actual) < width or any(not close(expected[i], actual[i], tol) for i in range(width)):
            mismatch = (expected, actual)
            break
    checker.check(mismatch is None, f"{label}: {len(actual_rows)} unique row(s) match within {tol}")
    if mismatch is not None:
        print(f"  detail {label}: expected {mismatch[0]} got {mismatch[1]}")


def compare_mesh_attributes(checker, label, want_mesh, got_mesh):
    if "uv_values" in want_mesh:
        want_uvs = want_mesh["uv_values"]
        got_uvs = got_mesh.get("uv_values") or []
        if len(want_uvs) != len(got_uvs):
            checker.check(False, f"{label}: {len(got_uvs)} UV value set(s) match {len(want_uvs)}")
        else:
            for index, (want, got) in enumerate(zip(want_uvs, got_uvs)):
                compare_rows(checker, f"{label}/UV{index}", want, got, 2, UV_TOL)
    if "colors" in want_mesh:
        want_colors = want_mesh["colors"]
        got_colors = got_mesh.get("colors") or []
        if len(want_colors) != len(got_colors):
            checker.check(False, f"{label}: {len(got_colors)} colour set(s) match {len(want_colors)}")
        else:
            for index, (want, got) in enumerate(zip(want_colors, got_colors)):
                compare_rows(checker, f"{label}/COLOR{index}", want, got, 4, COLOR_TOL)
    if "normals" in want_mesh:
        compare_rows(checker, f"{label}/NORMAL", want_mesh["normals"], got_mesh.get("normals") or [], 3, NORMAL_TOL)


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
            uv_ok = len(uv_names) == int(want["mesh"]["uv_layers"]) and (
                int(want["mesh"]["uv_layers"]) == 0 or int(got_mesh.get("uv_count", 0)) > 0
            )
            checker.check(uv_ok, f"{label}/{name}: {len(uv_names)} UV layer(s), non-empty ({got_mesh.get('uv_count')} UVs)")
            checker.check(
                sorted(got_mesh.get("materials", [])) == sorted(want["mesh"]["materials"]),
                f"{label}/{name}: materials {got_mesh.get('materials')} match {want['mesh']['materials']}",
            )
            compare_mesh_attributes(checker, f"{label}/{name}", want["mesh"], got_mesh)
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
    report_scenes = report.get("scenes", {})
    for name, scene in manifest["scenes"].items():
        if name == "geometry_export":
            continue
        if name not in report_scenes:
            checker.check(False, f"source: scene {name} missing from generator report")
            continue
        compare_scene(checker, f"generator source {name}", scene, report_scenes[name], 1.0)
    for scene_name, objects in manifest.get("source_checks", {}).items():
        scene_report = report_scenes.get(scene_name, {})
        actual_objects = {item["name"]: item for item in scene_report.get("objects", [])}
        for object_name, fields in objects.items():
            mesh = (actual_objects.get(object_name) or {}).get("mesh") or {}
            for key, expected in fields.items():
                actual = mesh.get(key)
                checker.check(actual == expected, f"source {scene_name}/{object_name}: {key} {actual!r} is {expected!r}")
    return checker.close("source manifest")


def mode_import(args, checker):
    manifest = load_json(args.manifest)
    entry = next((item for item in manifest["fixtures"] if item["file"] == args.fixture), None)
    if entry is None:
        raise SystemExit(f"verify.py: {args.fixture} is not in {args.manifest}")
    report = load_json(args.report)
    expected_import = entry["aztek_import"]
    scene_name = entry.get("scene", "baseline_static")
    expected_scene = manifest["scenes"][scene_name]
    checker.check(
        report.get("top_nodes") == expected_import["top_nodes"],
        f"import {args.fixture}: top nodes {report.get('top_nodes')} match {expected_import['top_nodes']}",
    )
    compare_scene(checker, f"aztek import {args.fixture}", expected_scene, report, 0.01)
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
    actual_objects = {item["name"]: item for item in report.get("objects", [])}
    for object_name, expected in expected_import.get("hard_edges", {}).items():
        mesh = (actual_objects.get(object_name) or {}).get("mesh") or {}
        checker.check(
            mesh.get("hard_edges") == expected,
            f"import {args.fixture}/{object_name}: hard edges {mesh.get('hard_edges')!r} is {expected!r}",
        )
    return checker.close(f"import {args.fixture}")


def compare_raw_rows(checker, label, expected, actual, width, tol):
    compare_rows(checker, label, expected, actual, width, tol)


def check_raw(checker, label, entry, report):
    files = {item["file"]: item for item in report.get("files", [])}
    expected_files = entry["files"]
    checker.check(set(files) == set(expected_files), f"{label}: raw inspection files {sorted(files)} match {sorted(expected_files)}")
    raw = entry.get("raw", {})
    expected_parents = raw.get("node_parents", {})
    expected_formats = raw.get("formats", {})
    for filename in expected_files:
        item = files.get(filename)
        if item is None:
            continue
        checker.check(item.get("format") == expected_formats.get(filename), f"{label}/{filename}: format is {item.get('format')}")
        checker.check(item.get("asset", {}).get("version") == "2.0", f"{label}/{filename}: glTF asset version is 2.0")
        nodes = {node["name"]: node for node in item.get("nodes", [])}
        for node_name, parent in expected_parents.items():
            node = nodes.get(node_name)
            checker.check(node is not None, f"{label}/{filename}: node {node_name} present")
            if node is not None:
                checker.check(node.get("parent") == parent, f"{label}/{filename}: node {node_name} parent {node.get('parent')!r} is {parent!r}")
        meshes = {mesh["name"]: mesh for mesh in item.get("meshes", [])}
        for mesh_name, expected in raw.get("meshes", {}).items():
            mesh = meshes.get(mesh_name)
            checker.check(mesh is not None, f"{label}/{filename}: mesh {mesh_name} present")
            if mesh is None:
                continue
            primitives = mesh.get("primitives", [])
            checker.check(len(primitives) == expected.get("primitives", 1), f"{label}/{filename}/{mesh_name}: primitive count {len(primitives)}")
            for prim_index, primitive in enumerate(primitives):
                plabel = f"{label}/{filename}/{mesh_name}/primitive {prim_index}"
                attrs = primitive.get("attributes", {})
                for name in expected.get("required_attributes", []):
                    checker.check(name in attrs, f"{plabel}: attribute {name} present")
                for name, spec in expected.get("attributes", {}).items():
                    got = attrs.get(name)
                    checker.check(got is not None, f"{plabel}: attribute {name} present for accessor check")
                    if got is None:
                        continue
                    if "type" in spec:
                        checker.check(got.get("type") == spec["type"], f"{plabel}/{name}: type {got.get('type')} is {spec['type']}")
                    if "componentType" in spec:
                        checker.check(got.get("componentType") == spec["componentType"], f"{plabel}/{name}: componentType {got.get('componentType')} is {spec['componentType']}")
                    if "normalized" in spec:
                        checker.check(got.get("normalized") == spec["normalized"], f"{plabel}/{name}: normalized {got.get('normalized')} is {spec['normalized']}")
                    if "count" in spec:
                        checker.check(got.get("count") == spec["count"], f"{plabel}/{name}: count {got.get('count')} is {spec['count']}")
                    if "unique" in spec:
                        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}.get(spec.get("type", got.get("type")), 3)
                        compare_raw_rows(checker, f"{plabel}/{name}", spec["unique"], got.get("unique", []), width, spec.get("tol", 1e-3))
                if "triangles" in expected:
                    checker.check(primitive.get("triangles") == expected["triangles"], f"{plabel}: triangles {primitive.get('triangles')} is {expected['triangles']}")
                if "indices" in expected:
                    indices = primitive.get("indices", {})
                    for key, value in expected["indices"].items():
                        checker.check(indices.get(key) == value, f"{plabel}: indices {key} {indices.get(key)!r} is {value!r}")
                checks = expected.get("tangent_checks")
                if checks:
                    tangent_checks = primitive.get("tangent_checks")
                    checker.check(tangent_checks is not None, f"{plabel}: tangent checks present")
                    if tangent_checks:
                        for key, value in checks.items():
                            actual = tangent_checks.get(key)
                            if key in ("max_xyz_length", "max_abs_w", "max_abs_normal_dot"):
                                ok = actual is not None and actual <= value
                            elif key in ("min_xyz_length", "min_abs_w"):
                                ok = actual is not None and actual >= value
                            else:
                                ok = actual == value
                            checker.check(ok, f"{plabel}: tangent {key} {actual!r} matches {value!r}")


def mode_export(args, checker):
    manifest = load_json(args.manifest)
    entry = manifest["exports"].get(args.case)
    if entry is None:
        raise SystemExit(f"verify.py: export case {args.case} is not in {args.manifest}")
    aztek = load_json(args.aztek_report)
    blender = load_json(args.blender_report)
    expected_scene = manifest["scenes"][entry["scene"]]
    compare_scene(checker, f"aztek export {args.case}", expected_scene, aztek, 0.01)
    compare_scene(checker, f"blender import {args.format}", expected_scene, blender, 1.0)
    expected_result = entry["result"]
    exports = aztek.get("exports", {})
    for ext in ("glb", "gltf"):
        got = exports.get(ext)
        if not isinstance(got, dict):
            checker.check(False, f"aztek export {args.case} .{ext}: missing export result")
            continue
        ok = all(got.get(key) == expected_result[key] for key in ("nodes", "meshes", "materials", "textures", "skins", "animations", "notes"))
        checker.check(ok, f"aztek export {args.case} .{ext}: result counts and notes match {expected_result}")
        if not ok:
            print(f"  detail .{ext}: got {got}")
    imported = blender.get("imported", {})
    if imported:
        checker.check(imported.get("result") == ["FINISHED"], f"blender import {args.format}: importer returned FINISHED")
    blender_checks = entry.get("blender_checks", {})
    for object_entry in blender.get("objects", []):
        if object_entry.get("mesh") is None:
            continue
        name = object_entry["name"]
        mesh = object_entry["mesh"]
        for key in ("custom_normals", "sharp_edges"):
            if key in blender_checks:
                checker.check(
                    mesh.get(key) == blender_checks[key],
                    f"blender import {args.format}/{name}: {key} {mesh.get(key)!r} is {blender_checks[key]!r}",
                )
        if "tangent_attribute" in blender_checks:
            has_tangent = "tangent" in [name.lower() for name in mesh.get("attribute_names", [])]
            checker.check(
                has_tangent == blender_checks["tangent_attribute"],
                f"blender import {args.format}/{name}: tangent attribute present {has_tangent!r} is {blender_checks['tangent_attribute']!r}",
            )
    if "raw" in entry:
        raw_path = getattr(args, "raw_report", "")
        if not raw_path:
            checker.check(False, f"aztek export {args.case}: raw report path required")
        else:
            check_raw(checker, f"raw {args.case}", entry, load_json(raw_path))
    return checker.close(f"export {args.case} {args.format}")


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
    entry = manifest["exports"].get(args.case)
    if entry is None:
        raise SystemExit(f"verify.py: export case {args.case} is not in {args.manifest}")
    expected_files = entry["files"]
    checker.check(report.get("ok") is True, f"validator exports {args.case}: report ok")
    summary = report.get("summary", {})
    checker.check(
        summary.get("total") == len(expected_files) and summary.get("passed") == len(expected_files) and summary.get("failed") == 0,
        f"validator exports {args.case}: summary {summary} covers {len(expected_files)} file(s)",
    )
    by_name = {os.path.basename(item.get("path", "")): item for item in report.get("files", [])}
    checker.check(set(by_name) == set(expected_files), f"validator exports {args.case}: file set {sorted(by_name)} matches manifest")
    for name in expected_files:
        item = by_name.get(name)
        if item is not None:
            check_validator_file(checker, f"validator export {args.case} {name}", item, entry["validator"])
    return checker.close(f"validator exports {args.case}")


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
    p_export.add_argument("--case", required=True)
    p_export.add_argument("--aztek-report", required=True)
    p_export.add_argument("--blender-report", required=True)
    p_export.add_argument("--format", required=True)
    p_export.add_argument("--raw-report", default="")

    p_vf = sub.add_parser("validator-fixtures")
    add_common(p_vf)
    p_vf.add_argument("--report", required=True)

    p_ve = sub.add_parser("validator-exports")
    add_common(p_ve)
    p_ve.add_argument("--case", required=True)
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
