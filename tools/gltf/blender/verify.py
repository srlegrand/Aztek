#!/usr/bin/env python3
"""Checks the scene manifests, raw glTF inspections and validator reports produced by the Blender glTF harness.

Modes:
  source                 Compare generator source report with the manifest scenes and source checks.
  import                 Compare Aztek import report, top nodes, warnings and hard edge counts with a fixture entry.
  export                 Compare Aztek export report, Blender import report and raw glTF inspection with an export case.
  validator-fixtures     Check a validate.sh --json --manifest fixture report against manifest expectations.
  validator-exports      Check a validate.sh --json file report for an export case against manifest expectations.
  validator-summary      Check a validate.sh --json --manifest report outcome/counts without strict info codes.

Exit status: 0 when every check passes, 1 when any check fails, 2 for usage or unreadable inputs.
"""

import argparse
import copy
import json
import math
import os
import sys

MATRIX_TOL = 5e-4
BOUNDS_TOL = 1e-3
MATERIAL_TOL = 1e-4
UV_TOL = 1e-3
COLOR_TOL = 0.005
NORMAL_TOL = 2e-3
WEIGHT_TOL = 2e-3
POSITION_TOL = 3e-3
MORPH_TOL = 2e-3
MORPH_WEIGHT_TOL = 1e-3
ANIM_TRANSLATION_TOL = 4e-3
ANIM_ROTATION_TOL = 6e-2
ANIM_SCALE_TOL = 4e-3
ANIM_BOUNDS_TOL = 6e-2
ANIM_MORPH_TOL = 2e-3
ANIM_TIME_TOL = 1e-3
SPEC_WATTS_TO_LUMENS = 683.0
CAMERA_TOL = 2e-3
CAMERA_FORWARD_TOL = 5e-3
LIGHT_COLOR_TOL = 1e-3
LIGHT_ENERGY_TOL = 5e-3
LIGHT_RANGE_TOL = 1e-3
LIGHT_ANGLE_TOL = 2e-3
LIGHT_FORWARD_TOL = 5e-3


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


def quaternion_matches(want, got, tol=2e-3):
    if not isinstance(want, list) or not isinstance(got, list) or len(want) != 4 or len(got) != 4:
        return False
    same = all(close(want[i], got[i], tol) for i in range(4))
    negated = all(close(want[i], -got[i], tol) for i in range(4))
    return same or negated


def compare_raw_node_spec(checker, label, name, expected, actual):
    if not isinstance(actual, dict):
        checker.check(False, f"{label}: node {name} present")
        return
    for key in expected.get("absent_keys", []):
        checker.check(actual.get(key) is None, f"{label}/node {name}: {key} absent ({actual.get(key)!r})")
    for key, value in expected.items():
        if key == "absent_keys":
            continue
        got = actual.get(key)
        if key == "rotation":
            ok = quaternion_matches(value, got)
            checker.check(ok, f"{label}/node {name}: rotation {got} matches {value} (either sign)")
            if not ok:
                print(f"  detail {label}/node {name} rotation: got {got} want {value}")
        elif key == "extras":
            ok = json_values_match(value, got)
            checker.check(ok, f"{label}/node {name}: extras {got!r} matches {value!r}")
        elif isinstance(value, list):
            ok = isinstance(got, list) and len(value) == len(got) and all(
                close(value[i], got[i], 2e-3) if isinstance(value[i], (int, float)) else value[i] == got[i]
                for i in range(len(value))
            )
            checker.check(ok, f"{label}/node {name}: {key} {got} matches {value}")
            if not ok:
                print(f"  detail {label}/node {name} {key}: got {got} want {value}")
        else:
            ok = matches_subset(value, got, 2e-3)
            checker.check(ok, f"{label}/node {name}: {key} {got!r} is {value!r}")


def check_scene_raw_fields(checker, label, item, expected):
    for key in ("scene_name", "scene_extras"):
        if key in expected:
            got = item.get(key)
            ok = json_values_match(expected[key], got)
            checker.check(ok, f"{label}: {key} {got!r} matches {expected[key]!r}")
    if "scene_root_names" in expected:
        got = sorted(item.get("scene_root_names") or [])
        want = sorted(expected["scene_root_names"])
        checker.check(got == want, f"{label}: scene root names {got} match {want}")
    if "node_names" in expected:
        got = sorted(item.get("node_names") or [])
        want = sorted(expected["node_names"])
        checker.check(got == want, f"{label}: node names {got} match {want}")
    for key in ("extensions_used", "extensions_required"):
        if key in expected:
            got = item.get(key)
            checker.check(got == sorted(expected[key]), f"{label}: {key} {got!r} is {sorted(expected[key])!r}")
    for key, count_key in (("cameras", "camera_count"), ("lights", "light_count")):
        if count_key in expected:
            actual_count = len(item.get(key, []))
            checker.check(actual_count == int(expected[count_key]), f"{label}: {count_key} {actual_count} is {expected[count_key]}")
        if key in expected:
            expected_entries = expected[key]
            actual_entries = {entry.get("name"): entry for entry in item.get(key, [])}
            if isinstance(expected_entries, dict):
                checker.check(
                    set(actual_entries) == set(expected_entries),
                    f"{label}: {key} {sorted(actual_entries)} match {sorted(expected_entries)}",
                )
                for entry_name, spec in sorted(expected_entries.items()):
                    actual = actual_entries.get(entry_name)
                    checker.check(actual is not None, f"{label}: {key} {entry_name} present")
                    if actual is not None:
                        compare_subset(checker, f"{label}/{key} {entry_name}", spec, actual, 1e-3)
            else:
                checker.check(
                    matches_subset(expected_entries, item.get(key, []), 1e-3),
                    f"{label}: {key} entries match {expected_entries}",
                )
    if "nodes" in expected:
        actual_nodes = {node.get("name"): node for node in item.get("nodes", [])}
        for node_name, spec in sorted(expected["nodes"].items()):
            compare_raw_node_spec(checker, label, node_name, spec, actual_nodes.get(node_name))


def close(a, b, tol):
    return abs(float(a) - float(b)) <= tol


def matches_subset(expected, actual, tol=1e-4):
    if isinstance(expected, dict):
        return isinstance(actual, dict) and all(
            key in actual and matches_subset(value, actual[key], tol) for key, value in expected.items()
        )
    if isinstance(expected, list):
        return isinstance(actual, list) and len(expected) == len(actual) and all(
            matches_subset(left, right, tol) for left, right in zip(expected, actual)
        )
    if isinstance(expected, bool) or isinstance(actual, bool):
        return expected == actual
    if isinstance(expected, (int, float)) and isinstance(actual, (int, float)):
        return close(expected, actual, tol)
    return expected == actual


def compare_subset(checker, label, expected, actual, tol=1e-3):
    ok = matches_subset(expected, actual, tol)
    checker.check(ok, f"{label}: {actual if len(str(actual)) < 220 else str(actual)[:220] + '...'} matches {expected}")
    if not ok:
        print(f"  detail {label}: got {actual} want {expected}")
    return ok


def json_values_match(want, got, tol=1e-4):
    if isinstance(want, dict):
        return isinstance(got, dict) and set(want) == set(got) and all(
            json_values_match(want[key], got[key], tol) for key in want
        )
    if isinstance(want, list):
        return isinstance(got, list) and len(want) == len(got) and all(
            json_values_match(left, right, tol) for left, right in zip(want, got)
        )
    if isinstance(want, bool) or isinstance(got, bool):
        return want == got
    if isinstance(want, (int, float)) and isinstance(got, (int, float)):
        return close(want, got, tol)
    return want == got


def canonical_blender_camera(camera):
    if not isinstance(camera, dict):
        return None
    result = {
        "name": camera.get("name"),
        "type": camera.get("type"),
        "extras": camera.get("extras"),
        "clip_start": camera.get("clip_start"),
        "clip_end": camera.get("clip_end"),
        "infinite_far": bool(camera.get("infinite_far", False)),
        "forward": camera.get("forward"),
    }
    if camera.get("type") == "perspective":
        result["lens"] = camera.get("lens")
        result["sensor_width"] = camera.get("sensor_width")
        result["sensor_height"] = camera.get("sensor_height")
    elif camera.get("type") == "orthographic":
        result["ortho_scale"] = camera.get("ortho_scale")
    return result


def canonical_aztek_camera(camera):
    if not isinstance(camera, dict):
        return None
    orthographic = bool(camera.get("orthographic", camera.get("type") == "orthographic"))
    far_infinite = bool(camera.get("far_infinite", False))
    far_clip = camera.get("far_clip")
    near_clip = camera.get("near_clip")
    result = {
        "name": camera.get("name"),
        "type": "orthographic" if orthographic else "perspective",
        "extras": camera.get("extras"),
        "clip_start": float(near_clip) * 0.01 if near_clip is not None else None,
        "clip_end": None if far_infinite or far_clip is None else float(far_clip) * 0.01,
        "infinite_far": far_infinite,
        "forward": camera.get("forward"),
    }
    if orthographic:
        width = camera.get("orthographic_width")
        result["ortho_scale"] = float(width) * 0.01 if width is not None else None
    else:
        result["lens"] = camera.get("lens")
        result["sensor_width"] = float(camera.get("horizontal_film_aperture", 1.41732)) * 25.4
        result["sensor_height"] = float(camera.get("vertical_film_aperture", 0.94488)) * 25.4
    return result


def canonical_blender_light(light):
    if not isinstance(light, dict):
        return None
    result = {
        "name": light.get("name"),
        "type": light.get("type"),
        "color": light.get("color"),
        "energy": light.get("energy"),
        "range": light.get("range"),
        "forward": light.get("forward"),
        "extras": light.get("extras"),
    }
    if light.get("type") == "spot":
        result["spot_inner_angle"] = light.get("spot_inner_angle")
        result["spot_outer_angle"] = light.get("spot_outer_angle")
    return result


def canonical_aztek_light(light):
    if not isinstance(light, dict):
        return None
    light_type = light.get("type")
    if light_type not in ("directional", "point", "spot"):
        shape_type = light.get("shape_type", "")
        light_type = {
            "directionalLight": "directional",
            "pointLight": "point",
            "spotLight": "spot",
        }.get(shape_type, light_type)
    intensity = float(light.get("intensity", 1.0))
    if light_type == "directional":
        energy = intensity / SPEC_WATTS_TO_LUMENS
    else:
        energy = intensity / SPEC_WATTS_TO_LUMENS * 4.0 * math.pi
    range_value = light.get("range")
    result = {
        "name": light.get("name"),
        "type": light_type,
        "color": light.get("color"),
        "energy": energy,
        "range": float(range_value) * 0.01 if range_value is not None else None,
        "forward": light.get("forward"),
        "extras": light.get("extras"),
    }
    if light_type == "spot":
        cone_deg = float(light.get("cone_angle_deg", 40.0))
        penumbra_deg = float(light.get("penumbra_angle_deg", 0.0))
        result["spot_inner_angle"] = math.radians(cone_deg * 0.5)
        result["spot_outer_angle"] = math.radians(cone_deg * 0.5 + penumbra_deg)
    return result


def canonical_blender_object(obj):
    result = dict(obj)
    result["extras"] = obj.get("extras")
    result["visibility"] = bool(obj.get("visibility", True))
    result["camera"] = canonical_blender_camera(obj.get("camera")) if obj.get("camera") else None
    result["light"] = canonical_blender_light(obj.get("light")) if obj.get("light") else None
    return result


def canonical_aztek_object(obj):
    result = dict(obj)
    result["extras"] = obj.get("extras")
    result["visibility"] = bool(obj.get("visibility", True))
    result["camera"] = canonical_aztek_camera(obj.get("camera")) if obj.get("camera") else None
    result["light"] = canonical_aztek_light(obj.get("light")) if obj.get("light") else None
    return result


def scaled_report_scene(report, unit_scale):
    scene = {
        "objects": copy.deepcopy(report.get("objects", [])),
        "materials": copy.deepcopy(report.get("materials", {})),
    }
    for entry in scene["objects"]:
        if entry.get("world_matrix"):
            entry["world_matrix"] = scaled_matrix(entry["world_matrix"], unit_scale)
        for key in ("bounds", "rest_bounds"):
            if entry.get(key):
                entry[key] = scaled_bounds(entry[key], unit_scale)
        mesh = entry.get("mesh")
        if isinstance(mesh, dict) and isinstance(mesh.get("uv_layers"), list):
            mesh["uv_layers"] = len(mesh["uv_layers"])
        canonical = canonical_aztek_object(entry)
        entry["extras"] = canonical["extras"]
        entry["visibility"] = canonical["visibility"]
        entry["camera"] = canonical["camera"]
        entry["light"] = canonical["light"]
    if "joints" in report:
        scene["joints"] = copy.deepcopy(report.get("joints", []))
        for joint in scene["joints"]:
            for key in ("world_matrix", "bind_world_matrix"):
                if joint.get(key):
                    joint[key] = scaled_matrix(joint[key], unit_scale)
    if "skins" in report:
        scene["skins"] = copy.deepcopy(report.get("skins", []))
    return scene


def match_multiset(expected_list, actual_list):
    remaining = list(actual_list)
    missing = []
    for expected in expected_list:
        found = None
        for index, actual in enumerate(remaining):
            if matches_subset(expected, actual):
                found = index
                break
        if found is None:
            missing.append(expected)
        else:
            remaining.pop(found)
    return not missing and not remaining, missing, remaining


PLACEMENT_KEYS = ("wrapU", "wrapV", "mirrorU", "mirrorV", "repeatUV", "offset", "rotateUV")


def compare_placement(checker, label, expected, actual):
    if actual is None:
        checker.check(False, f"{label}: placement data present")
        return
    for key, want in expected.items():
        if key == "name":
            continue
        got = actual.get(key)
        if isinstance(want, list):
            ok = isinstance(got, list) and len(got) == len(want) and all(close(got[i], want[i], 1e-4) for i in range(len(want)))
        elif isinstance(want, bool):
            ok = got == want
        elif isinstance(want, (int, float)):
            ok = got is not None and close(got, want, 1e-4)
        else:
            ok = got == want
        checker.check(ok, f"{label}: {key} {got!r} is {want!r}")


def compare_resources(checker, label, expected, actual):
    if not isinstance(actual, dict):
        checker.check(False, f"{label}: resource report present")
        return
    expected_files = expected.get("files", [])
    actual_files = {item.get("name"): item for item in actual.get("files", [])}
    expected_count = expected.get("file_count", len(expected_files))
    checker.check(
        actual.get("file_count") == expected_count and len(actual_files) == expected_count,
        f"{label}: file node count {actual.get('file_count')} is {expected_count}",
    )
    checker.check(
        set(actual_files) == {item["name"] for item in expected_files},
        f"{label}: file nodes {sorted(actual_files)} match {sorted(item['name'] for item in expected_files)}",
    )
    for want in expected_files:
        name = want["name"]
        got = actual_files.get(name)
        if got is None:
            continue
        for key in ("exists", "size", "sha256", "extension", "file_name", "file_texture_name", "file_texture_name", "color_space", "uv_set", "type"):
            if key in want:
                checker.check(got.get(key) == want[key], f"{label}/{name}: {key} {got.get(key)!r} is {want[key]!r}")
        if "file_name_ends_with" in want:
            checker.check(
                str(got.get("file_name", "")).endswith(want["file_name_ends_with"]),
                f"{label}/{name}: file_name {got.get('file_name')!r} ends with {want['file_name_ends_with']!r}",
            )
        if "path_ends_with" in want:
            checker.check(
                str(got.get("file_texture_name", "")).replace("\\", "/").endswith(want["path_ends_with"]),
                f"{label}/{name}: path {got.get('file_texture_name')!r} ends with {want['path_ends_with']!r}",
            )
        if "file_placement" in want:
            compare_placement(checker, f"{label}/{name} file placement", want["file_placement"], got.get("file_placement"))
        if "place_nodes" in want:
            got_places = got.get("place_nodes", [])
            checker.check(
                len(got_places) == len(want["place_nodes"]),
                f"{label}/{name}: place2dTexture count {len(got_places)} is {len(want['place_nodes'])}",
            )
            for index, want_place in enumerate(want["place_nodes"]):
                if index >= len(got_places):
                    continue
                compare_placement(checker, f"{label}/{name} place {index}", want_place, got_places[index])
        if "place_count" in want:
            got_places = got.get("place_nodes", [])
            checker.check(
                len(got_places) == int(want["place_count"]),
                f"{label}/{name}: place2dTexture count {len(got_places)} is {want['place_count']}",
            )
    for group in expected.get("same_image_files", []):
        entries = [actual_files.get(name) for name in group]
        checker.check(all(entry is not None for entry in entries), f"{label}: shared image file nodes present ({group})")
        present = [entry for entry in entries if entry is not None]
        if len(present) > 1:
            paths = {entry.get("file_texture_name") for entry in present}
            hashes = {entry.get("sha256") for entry in present}
            checker.check(
                len(paths) == 1 and len(hashes) == 1,
                f"{label}: file nodes {group} share one image path and content",
            )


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


def scaled_rows(rows, unit_scale):
    return sorted({
        tuple(round(float(value) * unit_scale, 5) for value in row)
        for row in rows
    })


def bounds_ok(want, got, unit_scale, tol=BOUNDS_TOL):
    if want is None or got is None:
        return want is None and got is None
    got_scaled = scaled_bounds(got, unit_scale)
    return all(close(got_scaled[edge][i], want[edge][i], tol) for edge in ("min", "max") for i in range(3))


def compare_morph(checker, label, want_morph, got_morph, unit_scale):
    if want_morph is None:
        return
    if got_morph is None:
        checker.check(False, f"{label}: morph data missing")
        return
    want_targets = want_morph.get("targets", [])
    got_targets = got_morph.get("targets", [])
    checker.check(
        len(got_targets) == len(want_targets),
        f"{label}: morph target count {len(got_targets)} is {len(want_targets)}",
    )
    for index, want in enumerate(want_targets):
        if index >= len(got_targets):
            continue
        got = got_targets[index]
        target_label = f"{label}/morph target {index} ({want.get('name')})"
        checker.check(
            got.get("name") == want.get("name"),
            f"{target_label}: name {got.get('name')!r} is {want.get('name')!r}",
        )
        weight = got.get("weight")
        checker.check(
            weight is not None and close(weight, want.get("weight", 0.0), MORPH_WEIGHT_TOL),
            f"{target_label}: weight {weight} is {want.get('weight')}",
        )
        compare_rows(
            checker,
            f"{target_label}/deltas",
            want.get("deltas", []),
            scaled_rows(got.get("deltas", []), unit_scale),
            3,
            MORPH_TOL,
        )
        bounds = got.get("bounds")
        checker.check(
            bounds_ok(want.get("bounds"), bounds, unit_scale),
            f"{target_label}: world bounds match in metres (tolerance {BOUNDS_TOL})",
        )
        if not bounds_ok(want.get("bounds"), bounds, unit_scale):
            print(f"  detail {target_label}: bounds got {bounds} want {want.get('bounds')}")


def scaled_translation(matrix, factor):
    values = [float(item) for item in matrix]
    for index in (12, 13, 14):
        values[index] *= factor
    return values


def _column_norm(matrix, column):
    start = column * 4
    return math.sqrt(sum(matrix[start + row] ** 2 for row in range(3)))


def _normalized_linear(matrix):
    columns = []
    for column in range(3):
        start = column * 4
        norm = math.sqrt(sum(matrix[start + row] ** 2 for row in range(3)))
        columns.append([matrix[start + row] / norm if norm > 1e-12 else 0.0 for row in range(3)])
    return [columns[c][r] for c in range(3) for r in range(3)]


def animation_matrix_metrics(want, got, want_scale=1.0, got_scale=1.0):
    want = scaled_translation(want, want_scale)
    got = scaled_translation(got, got_scale)
    if len(want) != 16 or len(got) != 16:
        return 1e9, 1e9, 1e9
    translation = max(abs(want[i] - got[i]) for i in (12, 13, 14))
    scale = max(abs(_column_norm(want, c) - _column_norm(got, c)) for c in range(3))
    want_rotation = _normalized_linear(want)
    got_rotation = _normalized_linear(got)
    rotation = max(abs(a - b) for a, b in zip(want_rotation, got_rotation))
    return translation, rotation, scale


def animation_bounds_metrics(want, got, want_scale=1.0, got_scale=1.0):
    if want is None or got is None:
        return 0.0 if want is got else 1e9
    diff = 0.0
    for edge in ("min", "max"):
        for index in range(3):
            diff = max(diff, abs(float(want[edge][index]) * want_scale - float(got[edge][index]) * got_scale))
    return diff


def animation_take_list(report):
    animations = report.get("animations") if isinstance(report, dict) else None
    if not isinstance(animations, dict):
        return []
    takes = animations.get("takes")
    return takes if isinstance(takes, list) else []


def animation_clips(report):
    animations = report.get("animations") if isinstance(report, dict) else None
    if not isinstance(animations, dict):
        return [], []
    characters = animations.get("characters") or []
    clips = []
    channels = []
    for character in characters:
        clips.extend(character.get("clips") or [])
        channels.extend(character.get("channels") or [])
    return clips, channels


def compare_clip_metadata(checker, label, expected, report):
    animations = report.get("animations") if isinstance(report, dict) else None
    if expected.get("character_count") is not None:
        characters = (animations or {}).get("characters", []) if isinstance(animations, dict) else []
        checker.check(
            len(characters) == int(expected["character_count"]),
            f"{label}: character count {len(characters)} is {expected['character_count']}",
        )
    clips, channels = animation_clips(report)
    if "clips" in expected:
        expected_clips = expected["clips"]
        checker.check(
            [item.get("name") for item in clips] == [item["name"] for item in expected_clips],
            f"{label}: clip names {[item.get('name') for item in clips]} match {[item['name'] for item in expected_clips]}",
        )
        for index, want in enumerate(expected_clips):
            if index >= len(clips):
                break
            got = clips[index]
            for key in ("start", "source_start", "source_end", "scale", "pre_cycle", "post_cycle", "hold"):
                if key in want:
                    value = got.get(key)
                    ok = value is not None and close(value, want[key], ANIM_TIME_TOL)
                    checker.check(ok, f"{label}/{want['name']}: {key} {value!r} is {want[key]!r}")
            for key in ("enabled", "track", "index"):
                if key in want:
                    checker.check(
                        got.get(key) == want[key],
                        f"{label}/{want['name']}: {key} {got.get(key)!r} is {want[key]!r}",
                    )
    if "sources" in expected:
        actual_sources = []
        for character in ((animations or {}).get("characters", []) if isinstance(animations, dict) else []):
            actual_sources.extend(character.get("sources") or [])
        checker.check(
            sorted(actual_sources) == sorted(expected["sources"]),
            f"{label}: source clips {sorted(actual_sources)} match {sorted(expected['sources'])}",
        )
    if "channels" in expected:
        checker.check(
            sorted(channels) == sorted(expected["channels"]),
            f"{label}: character channels {sorted(channels)} match {sorted(expected['channels'])}",
        )
    if "channels_include" in expected:
        missing = [name for name in expected["channels_include"] if name not in channels]
        checker.check(not missing, f"{label}: character channels include {expected['channels_include']} (missing {missing})")
    if "takes" in expected:
        takes = {item.get("name"): item for item in animation_take_list(report)}
        for take_name, want in expected["takes"].items():
            got = takes.get(take_name)
            checker.check(got is not None, f"{label}: take {take_name!r} present")
            if got is None:
                continue
            if "steps" in want:
                checker.check(got.get("steps") == want["steps"], f"{label}/{take_name}: steps {got.get('steps')} is {want['steps']}")
            for key in ("frame_start", "frame_end"):
                if key in want:
                    checker.check(
                        got.get(key) is not None and close(got.get(key), want[key], ANIM_TIME_TOL),
                        f"{label}/{take_name}: {key} {got.get(key)!r} is {want[key]!r}",
                    )


def compare_animation_samples(
    checker,
    label,
    expected_report,
    actual_report,
    expected_scale=1.0,
    actual_scale=1.0,
    ignore_extra_objects=False,
    compare_bounds=True,
    ignore_object_matrices=(),
):
    ignore_matrix_names = set(ignore_object_matrices)
    expected_takes = {item.get("name"): item for item in animation_take_list(expected_report)}
    actual_takes = {item.get("name"): item for item in animation_take_list(actual_report)}
    checker.check(
        set(actual_takes) == set(expected_takes),
        f"{label}: animation takes {sorted(actual_takes)} match {sorted(expected_takes)}",
    )
    skinned = set()
    for report in (expected_report, actual_report):
        for skin in report.get("skins") or []:
            if skin.get("mesh"):
                skinned.add(skin["mesh"])
    for take_name in sorted(set(expected_takes) & set(actual_takes)):
        want_take = expected_takes[take_name]
        got_take = actual_takes[take_name]
        want_steps = want_take.get("steps")
        got_steps = got_take.get("steps")
        if want_steps != got_steps:
            checker.check(False, f"{label}/{take_name}: sample steps {got_steps} match {want_steps}")
            continue
        max_translation = 0.0
        max_rotation = 0.0
        max_scale = 0.0
        max_bounds = 0.0
        max_joint_translation = 0.0
        max_joint_rotation = 0.0
        max_joint_scale = 0.0
        max_morph = 0.0
        worst_transform_score = 0.0
        worst_joint_score = 0.0
        worst = {
            "transform": None,
            "bounds": None,
            "joint": None,
            "morph": None,
        }
        bounds_compared = False
        morph_compared = False
        for want_sample, got_sample in zip(want_take.get("samples", []), got_take.get("samples", [])):
            step = want_sample.get("step")
            want_objects = want_sample.get("objects") or {}
            got_objects = got_sample.get("objects") or {}
            missing_objects = set(want_objects) - set(got_objects)
            unexpected_objects = set() if ignore_extra_objects else set(got_objects) - set(want_objects)
            checker.check(
                not missing_objects and not unexpected_objects,
                f"{label}/{take_name} step {step}: objects {sorted(want_objects)} match {sorted(got_objects)}"
                + (f" (missing {sorted(missing_objects)})" if missing_objects else "")
                + (f" (unexpected {sorted(unexpected_objects)})" if unexpected_objects else ""),
            )
            for name in sorted(set(want_objects) & set(got_objects)):
                want_object = want_objects[name]
                got_object = got_objects[name]
                if name not in ignore_matrix_names:
                    translation, rotation, scale = animation_matrix_metrics(
                        want_object.get("world_matrix", []),
                        got_object.get("world_matrix", []),
                        expected_scale,
                        actual_scale,
                    )
                    max_translation = max(max_translation, translation)
                    max_rotation = max(max_rotation, rotation)
                    max_scale = max(max_scale, scale)
                    score = max(
                        translation / ANIM_TRANSLATION_TOL,
                        rotation / ANIM_ROTATION_TOL,
                        scale / ANIM_SCALE_TOL,
                    )
                    if score > worst_transform_score:
                        worst_transform_score = score
                        worst["transform"] = (step, name, translation, rotation, scale)
                if compare_bounds:
                    want_bounds = want_object.get("bounds")
                    got_bounds = got_object.get("bounds")
                    if name in skinned and want_bounds and got_bounds:
                        continue
                    if want_bounds is not None or got_bounds is not None:
                        bounds_compared = True
                        diff = animation_bounds_metrics(want_bounds, got_bounds, expected_scale, actual_scale)
                        if diff > max_bounds:
                            max_bounds = diff
                            worst["bounds"] = (step, name, diff, want_bounds, got_bounds)
            want_joints = want_sample.get("joints") or {}
            got_joints = got_sample.get("joints") or {}
            checker.check(
                set(got_joints) == set(want_joints),
                f"{label}/{take_name} step {step}: joints {sorted(got_joints)} match {sorted(want_joints)}",
            )
            for name in sorted(set(want_joints) & set(got_joints)):
                translation, rotation, scale = animation_matrix_metrics(
                    want_joints[name].get("world_matrix", []),
                    got_joints[name].get("world_matrix", []),
                    expected_scale,
                    actual_scale,
                )
                max_joint_translation = max(max_joint_translation, translation)
                max_joint_rotation = max(max_joint_rotation, rotation)
                max_joint_scale = max(max_joint_scale, scale)
                score = max(
                    translation / ANIM_TRANSLATION_TOL,
                    rotation / ANIM_ROTATION_TOL,
                    scale / ANIM_SCALE_TOL,
                )
                if score > worst_joint_score:
                    worst_joint_score = score
                    worst["joint"] = (step, name, translation, rotation, scale)
            want_morph = want_sample.get("morph") or {}
            got_morph = got_sample.get("morph") or {}
            checker.check(
                set(got_morph) == set(want_morph),
                f"{label}/{take_name} step {step}: morph objects {sorted(got_morph)} match {sorted(want_morph)}",
            )
            for name in sorted(set(want_morph) & set(got_morph)):
                morph_compared = True
                want_entry = want_morph[name]
                got_entry = got_morph[name]
                checker.check(
                    got_entry.get("names") == want_entry.get("names"),
                    f"{label}/{take_name} step {step} morph {name}: names {got_entry.get('names')} match {want_entry.get('names')}",
                )
                want_weights = want_entry.get("weights") or []
                got_weights = got_entry.get("weights") or []
                if len(want_weights) == len(got_weights):
                    diff = max((abs(a - b) for a, b in zip(want_weights, got_weights)), default=0.0)
                    if diff > max_morph:
                        max_morph = diff
                        worst["morph"] = (step, name, want_weights, got_weights)
                else:
                    max_morph = 1e9
                    worst["morph"] = (step, name, want_weights, got_weights)
        transforms_ok = (
            max_translation <= ANIM_TRANSLATION_TOL
            and max_rotation <= ANIM_ROTATION_TOL
            and max_scale <= ANIM_SCALE_TOL
        )
        checker.check(
            transforms_ok,
            f"{label}/{take_name}: sampled transforms within tolerances "
            f"(translation max {max_translation:.5f} <= {ANIM_TRANSLATION_TOL}, "
            f"rotation max {max_rotation:.5f} <= {ANIM_ROTATION_TOL}, "
            f"scale max {max_scale:.5f} <= {ANIM_SCALE_TOL})",
        )
        if not transforms_ok:
            print(f"  detail {label}/{take_name}: worst transform {worst['transform']}")
        if compare_bounds and bounds_compared:
            checker.check(
                max_bounds <= ANIM_BOUNDS_TOL,
                f"{label}/{take_name}: sampled bounds within {ANIM_BOUNDS_TOL} (max {max_bounds:.5f})",
            )
            if max_bounds > ANIM_BOUNDS_TOL:
                print(f"  detail {label}/{take_name}: worst bounds {worst['bounds']}")
        joints_ok = (
            max_joint_translation <= ANIM_TRANSLATION_TOL
            and max_joint_rotation <= ANIM_ROTATION_TOL
            and max_joint_scale <= ANIM_SCALE_TOL
        )
        checker.check(
            joints_ok,
            f"{label}/{take_name}: sampled joints within tolerances "
            f"(translation max {max_joint_translation:.5f} <= {ANIM_TRANSLATION_TOL}, "
            f"rotation max {max_joint_rotation:.5f} <= {ANIM_ROTATION_TOL}, "
            f"scale max {max_joint_scale:.5f} <= {ANIM_SCALE_TOL})",
        )
        if not joints_ok:
            print(f"  detail {label}/{take_name}: worst joint {worst['joint']}")
        if morph_compared:
            checker.check(
                max_morph <= ANIM_MORPH_TOL,
                f"{label}/{take_name}: sampled morph weights within {ANIM_MORPH_TOL} (max {max_morph:.5f})",
            )
            if max_morph > ANIM_MORPH_TOL:
                print(f"  detail {label}/{take_name}: worst morph {worst['morph']}")


def animation_channel_matches(actual, spec, tol=1e-4):
    for key in ("interpolation", "target_is_joint", "target_has_morphs"):
        if key in spec and actual.get(key) != spec[key]:
            return False, f"{key} {actual.get(key)!r} is {spec[key]!r}"
    for key in ("key_count", "output_count"):
        if key in spec and actual.get(key) != spec[key]:
            return False, f"{key} {actual.get(key)!r} is {spec[key]!r}"
    for key in ("time_min", "time_max"):
        if key in spec and not close(actual.get(key, 1e9), spec[key], tol):
            return False, f"{key} {actual.get(key)!r} is {spec[key]!r}"
    if "times" in spec:
        got = actual.get("times") or []
        if len(got) != len(spec["times"]) or any(not close(a, b, tol) for a, b in zip(got, spec["times"])):
            return False, f"times {got} is {spec['times']}"
    for key in ("values", "first_values", "last_values"):
        if key not in spec:
            continue
        want = spec[key]
        got = actual.get("values") or []
        if key == "first_values":
            got = got[: len(want)]
        elif key == "last_values":
            got = got[-len(want):] if want else []
        if len(got) != len(want):
            return False, f"{key} row count {len(got)} is {len(want)}"
        for want_row, got_row in zip(want, got):
            if len(want_row) != len(got_row) or any(not close(a, b, tol) for a, b in zip(want_row, got_row)):
                return False, f"{key} {got} is {want}"
    return True, ""


def compare_raw_animations(checker, label, expected, animations):
    actual_by_name = {item.get("name", ""): item for item in animations}
    if "names" in expected:
        names = [item.get("name", "") for item in animations]
        checker.check(names == expected["names"], f"{label}: animation names {names} match {expected['names']}")
    if "animation_count" in expected:
        checker.check(
            len(animations) == int(expected["animation_count"]),
            f"{label}: animation count {len(animations)} is {expected['animation_count']}",
        )
    for name, spec in expected.get("animations", {}).items():
        actual = actual_by_name.get(name)
        checker.check(actual is not None, f"{label}: animation {name!r} present")
        if actual is None:
            continue
        if "channel_count" in spec:
            checker.check(
                len(actual.get("channels", [])) == int(spec["channel_count"]),
                f"{label}/{name}: channel count {len(actual.get('channels', []))} is {spec['channel_count']}",
            )
        if "sampler_count" in spec:
            checker.check(
                len(actual.get("samplers", [])) == int(spec["sampler_count"]),
                f"{label}/{name}: sampler count {len(actual.get('samplers', []))} is {spec['sampler_count']}",
            )
        if "targets" in spec:
            compare_subset(checker, f"{label}/{name} targets", spec["targets"], actual.get("targets") or {})
        expected_channels = spec.get("channels")
        if expected_channels is not None:
            actual_channels = actual.get("channels", [])
            checker.check(
                len(actual_channels) == len(expected_channels),
                f"{label}/{name}: channels {[(c.get('node'), c.get('path')) for c in actual_channels]} count "
                f"{len(actual_channels)} is {len(expected_channels)}",
            )
            remaining = list(actual_channels)
            for want in expected_channels:
                match_index = None
                failure = None
                for index, candidate in enumerate(remaining):
                    if candidate.get("node") != want.get("node") or candidate.get("path") != want.get("path"):
                        continue
                    ok, reason = animation_channel_matches(candidate, want)
                    if ok:
                        match_index = index
                        break
                    failure = reason
                checker.check(match_index is not None, f"{label}/{name} channel {want.get('node')}.{want.get('path')}")
                if match_index is None:
                    print(f"  detail {label}/{name} {want.get('node')}.{want.get('path')}: {failure}")
                else:
                    remaining.pop(match_index)
            if remaining:
                checker.check(False, f"{label}/{name}: unexpected channels {[(c.get('node'), c.get('path')) for c in remaining]}")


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


def is_mesh_entry(entry):
    return entry.get("mesh") is not None


def compare_vector(checker, label, want, got, tol, tolerance_name):
    ok = (
        isinstance(want, list)
        and isinstance(got, list)
        and len(want) == 3
        and len(got) == 3
        and all(close(want[i], got[i], tol) for i in range(3))
    )
    checker.check(ok, f"{label}: {got} matches {want} (tolerance {tolerance_name} {tol})")
    if not ok:
        print(f"  detail {label}: got {got} want {want}")


def compare_camera_info(checker, label, want, got):
    if not isinstance(want, dict) or not isinstance(got, dict):
        checker.check(want is None and got is None, f"{label}: camera data {'present' if got else 'absent'}")
        return
    for key in ("type", "name"):
        checker.check(want.get(key) == got.get(key), f"{label}: {key} {got.get(key)!r} is {want.get(key)!r}")
    checker.check(
        bool(want.get("infinite_far")) == bool(got.get("infinite_far")),
        f"{label}: infinite_far {got.get('infinite_far')!r} is {want.get('infinite_far')!r}",
    )
    for key in ("clip_start", "clip_end"):
        if key == "clip_end" and (want.get("infinite_far") or got.get("infinite_far")):
            continue
        if want.get(key) is None or got.get(key) is None:
            ok = want.get(key) is None and got.get(key) is None
            checker.check(ok, f"{label}: {key} {got.get(key)!r} is {want.get(key)!r}")
        else:
            ok = close(want[key], got[key], CAMERA_TOL)
            checker.check(ok, f"{label}: {key} {got.get(key)} is {want.get(key)} (tolerance {CAMERA_TOL})")
    if want.get("type") == "perspective":
        for key in ("lens", "sensor_width", "sensor_height"):
            value = got.get(key)
            expected = want.get(key)
            ok = value is not None and expected is not None and close(value, expected, CAMERA_TOL)
            checker.check(ok, f"{label}: {key} {value} is {expected} (tolerance {CAMERA_TOL})")
    elif want.get("type") == "orthographic":
        value = got.get("ortho_scale")
        expected = want.get("ortho_scale")
        ok = value is not None and expected is not None and close(value, expected, CAMERA_TOL)
        checker.check(ok, f"{label}: ortho_scale {value} is {expected} (tolerance {CAMERA_TOL})")
    compare_vector(checker, f"{label} forward", want.get("forward"), got.get("forward"), CAMERA_FORWARD_TOL, "camera forward")
    ok = json_values_match(want.get("extras"), got.get("extras"))
    checker.check(ok, f"{label}: extras {got.get('extras')!r} match {want.get('extras')!r}")
    if not ok:
        print(f"  detail {label} extras: got {got.get('extras')} want {want.get('extras')}")


def compare_light_info(checker, label, want, got, compare_range=True):
    if not isinstance(want, dict) or not isinstance(got, dict):
        checker.check(want is None and got is None, f"{label}: light data {'present' if got else 'absent'}")
        return
    for key in ("type", "name"):
        checker.check(want.get(key) == got.get(key), f"{label}: {key} {got.get(key)!r} is {want.get(key)!r}")
    compare_vector(checker, f"{label} color", want.get("color"), got.get("color"), LIGHT_COLOR_TOL, "light colour")
    value = got.get("energy")
    expected = want.get("energy")
    ok = value is not None and expected is not None and close(value, expected, LIGHT_ENERGY_TOL)
    checker.check(ok, f"{label}: energy {value} is {expected} (tolerance {LIGHT_ENERGY_TOL})")
    if compare_range:
        value = got.get("range")
        expected = want.get("range")
        if value is None or expected is None:
            ok = value is None and expected is None
            checker.check(ok, f"{label}: range {value!r} is {expected!r}")
        else:
            ok = close(value, expected, LIGHT_RANGE_TOL)
            checker.check(ok, f"{label}: range {value} is {expected} (tolerance {LIGHT_RANGE_TOL})")
    if want.get("type") == "spot":
        for key in ("spot_inner_angle", "spot_outer_angle"):
            value = got.get(key)
            expected = want.get(key)
            ok = value is not None and expected is not None and close(value, expected, LIGHT_ANGLE_TOL)
            checker.check(ok, f"{label}: {key} {value} is {expected} (tolerance {LIGHT_ANGLE_TOL})")
    compare_vector(checker, f"{label} forward", want.get("forward"), got.get("forward"), LIGHT_FORWARD_TOL, "light forward")
    ok = json_values_match(want.get("extras"), got.get("extras"))
    checker.check(ok, f"{label}: extras {got.get('extras')!r} match {want.get('extras')!r}")
    if not ok:
        print(f"  detail {label} extras: got {got.get('extras')} want {want.get('extras')}")


def compare_scene(
    checker,
    label,
    expected_scene,
    actual_report,
    unit_scale,
    expected_materials=None,
    compare_parent=True,
    ignore_missing_armatures=False,
    ignore_current_bounds=False,
    actual_format="blender",
    ignore_extras=False,
    ignore_visibility=False,
    ignore_materials=False,
    compare_light_range=True,
    ignore_missing_objects=(),
    ignore_object_matrices=(),
    ignore_rest_bounds=False,
    ignore_bind_matrices=False,
    ignore_weight_positions=False,
):
    ignore_matrix_names = set(ignore_object_matrices)
    expected_objects = {
        item["name"]: item for item in expected_scene["objects"] if item["name"] not in set(ignore_missing_objects)
    }
    actual_objects = {item["name"]: item for item in actual_report.get("objects", [])}
    armatures = set(actual_report.get("armatures", []))
    if ignore_missing_armatures:
        actual_objects = {name: item for name, item in actual_objects.items() if name in expected_objects or name not in armatures}
    checker.check(
        set(actual_objects) == set(expected_objects),
        f"{label}: objects {sorted(actual_objects)} match expected {sorted(expected_objects)}",
    )
    for name in sorted(expected_objects):
        want = expected_objects[name]
        raw_got = actual_objects.get(name)
        if raw_got is None:
            continue
        got = canonical_aztek_object(raw_got) if actual_format == "aztek" else canonical_blender_object(raw_got)
        checker.check(got.get("type") == want["type"], f"{label}/{name}: type {got.get('type')!r} is {want['type']!r}")
        if compare_parent:
            parent_ok = got.get("parent") == want["parent"]
            armature_parent = (
                ignore_missing_armatures
                and want["parent"] is None
                and got.get("parent") in armatures
                and is_mesh_entry(got)
            )
            checker.check(
                parent_ok or armature_parent,
                f"{label}/{name}: parent {got.get('parent')!r} is {want['parent']!r}"
                + (" (Blender armature parent)" if armature_parent and not parent_ok else ""),
            )
        got_matrix = scaled_matrix(got.get("world_matrix", []), unit_scale)
        if name in ignore_matrix_names:
            checker.check(
                len(got_matrix) == 16 and all(math.isfinite(value) for value in got_matrix),
                f"{label}/{name}: world matrix is finite (dequantized mesh node pivot not compared)",
            )
        else:
            matrix_ok = len(got_matrix) == 16 and len(want["world_matrix"]) == 16 and all(
                close(got_matrix[i], want["world_matrix"][i], MATRIX_TOL) for i in range(16)
            )
            checker.check(matrix_ok, f"{label}/{name}: world matrix matches in metres (tolerance {MATRIX_TOL})")
            if not matrix_ok and len(got_matrix) == 16:
                diffs = [abs(got_matrix[i] - want["world_matrix"][i]) for i in range(16)]
                print(f"  detail {label}/{name}: max matrix difference {max(diffs):.6g}")
        if "extras" in want and not ignore_extras:
            ok = json_values_match(want.get("extras"), got.get("extras"))
            checker.check(ok, f"{label}/{name}: extras {got.get('extras')!r} match {want.get('extras')!r}")
            if not ok:
                print(f"  detail {label}/{name} extras: got {got.get('extras')} want {want.get('extras')}")
        if "visibility" in want and not ignore_visibility:
            ok = bool(want.get("visibility")) == bool(got.get("visibility", True))
            checker.check(ok, f"{label}/{name}: visibility {got.get('visibility')!r} is {want.get('visibility')!r}")
        if "camera" in want:
            compare_camera_info(checker, f"{label}/{name} camera", want.get("camera"), got.get("camera"))
        if "light" in want:
            compare_light_info(
                checker,
                f"{label}/{name} light",
                want.get("light"),
                got.get("light"),
                compare_range=compare_light_range,
            )
        if want["bounds"] is None:
            checker.check(got.get("bounds") is None, f"{label}/{name}: no bounds expected")
        else:
            if ignore_current_bounds:
                checker.check(got.get("bounds") is not None, f"{label}/{name}: current bounds present (not compared)")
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
            if "rest_bounds" in want and want["rest_bounds"] is not None and not ignore_rest_bounds:
                got_rest = got.get("rest_bounds")
                if got_rest is None:
                    checker.check(False, f"{label}/{name}: rest bounds missing")
                else:
                    got_rest = scaled_bounds(got_rest, unit_scale)
                    rest_ok = all(
                        close(got_rest[edge][i], want["rest_bounds"][edge][i], BOUNDS_TOL)
                        for edge in ("min", "max")
                        for i in range(3)
                    )
                    checker.check(rest_ok, f"{label}/{name}: rest bounds match in metres (tolerance {BOUNDS_TOL})")
                    if not rest_ok:
                        print(f"  detail {label}/{name}: rest bounds got {got_rest} want {want['rest_bounds']}")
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
            if "morph" in want:
                compare_morph(checker, f"{label}/{name}", want.get("morph"), got.get("morph"), unit_scale)
    if not ignore_materials:
        expected_materials = expected_materials if expected_materials is not None else expected_scene.get("materials", {})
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
    compare_skins(
        checker,
        label,
        expected_scene,
        actual_report,
        unit_scale,
        ignore_bind_matrices=ignore_bind_matrices,
        ignore_weight_positions=ignore_weight_positions,
    )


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


def compare_weight_maps(label, expected, actual, tol=WEIGHT_TOL):
    expected_filtered = {name: float(value) for name, value in expected.items() if float(value) > 1e-5}
    actual_filtered = {name: float(value) for name, value in actual.items() if float(value) > 1e-5}
    if set(expected_filtered) != set(actual_filtered):
        return False, f"{label}: joints {sorted(actual_filtered)} match {sorted(expected_filtered)}"
    for name in expected_filtered:
        if not close(expected_filtered[name], actual_filtered[name], tol):
            return False, f"{label}: weight {name} {actual_filtered[name]} is {expected_filtered[name]}"
    return True, ""


def compare_weight_rows(checker, label, expected_rows, actual_rows, tol=WEIGHT_TOL):
    remaining = list(actual_rows)
    ok = len(expected_rows) == len(actual_rows)
    detail = ""
    if ok:
        for expected in expected_rows:
            matched_index = None
            for index, actual in enumerate(remaining):
                same, _ = compare_weight_maps(label, expected.get("weights", {}), actual.get("weights", {}), tol)
                if same:
                    matched_index = index
                    break
            if matched_index is None:
                ok = False
                detail = f"expected row {expected.get('weights')} not found in {actual_rows}"
                break
            remaining.pop(matched_index)
    else:
        detail = f"{len(actual_rows)} unique row(s) match {len(expected_rows)}"
    checker.check(ok, f"{label}: {len(expected_rows)} unique weight row(s) match within {tol}")
    if not ok:
        print(f"  detail {label}: {detail}")


def compare_weight_positions(checker, label, expected_positions, actual_positions, unit_scale, tol=POSITION_TOL):
    remaining = list(actual_positions)
    ok = len(expected_positions) == len(actual_positions)
    detail = ""
    if ok:
        for expected in expected_positions:
            want_pos = expected.get("position", [])
            matched_index = None
            for index, actual in enumerate(remaining):
                got_pos = [float(value) * unit_scale for value in actual.get("position", [])]
                if len(want_pos) == 3 and len(got_pos) == 3 and all(close(want_pos[i], got_pos[i], tol) for i in range(3)):
                    same, _ = compare_weight_maps(label, expected.get("weights", {}), actual.get("weights", {}))
                    if same:
                        matched_index = index
                        break
            if matched_index is None:
                ok = False
                detail = f"expected position {want_pos} with {expected.get('weights')} not found in {actual_positions}"
                break
            remaining.pop(matched_index)
    else:
        detail = f"{len(actual_positions)} unique rest position(s) match {len(expected_positions)}"
    checker.check(ok, f"{label}: {len(expected_positions)} rest position weight row(s) match within {tol}")
    if not ok:
        print(f"  detail {label}: {detail}")


def compare_skins(
    checker,
    label,
    expected_scene,
    actual_report,
    unit_scale,
    ignore_bind_matrices=False,
    ignore_weight_positions=False,
):
    if "joints" in expected_scene:
        expected_joints = {item["name"]: item for item in expected_scene.get("joints", [])}
        actual_joints = {item["name"]: item for item in actual_report.get("joints", [])}
        checker.check(
            set(actual_joints) == set(expected_joints),
            f"{label}: joints {sorted(actual_joints)} match expected {sorted(expected_joints)}",
        )
        for name in sorted(expected_joints):
            want = expected_joints[name]
            got = actual_joints.get(name)
            if got is None:
                continue
            checker.check(got.get("parent") == want["parent"], f"{label}/joint {name}: parent {got.get('parent')!r} is {want['parent']!r}")
            got_matrix = scaled_matrix(got.get("world_matrix", []), unit_scale)
            matrix_ok = len(got_matrix) == 16 and len(want["world_matrix"]) == 16 and all(
                close(got_matrix[i], want["world_matrix"][i], MATRIX_TOL) for i in range(16)
            )
            checker.check(matrix_ok, f"{label}/joint {name}: current world matrix matches in metres")
            if not matrix_ok and len(got_matrix) == 16:
                diffs = [abs(got_matrix[i] - want["world_matrix"][i]) for i in range(16)]
                print(f"  detail {label}/joint {name}: max current matrix difference {max(diffs):.6g}")
            if "bind_world_matrix" in want and not ignore_bind_matrices:
                got_bind = scaled_matrix(got.get("bind_world_matrix", []), unit_scale)
                bind_ok = len(got_bind) == 16 and len(want["bind_world_matrix"]) == 16 and all(
                    close(got_bind[i], want["bind_world_matrix"][i], MATRIX_TOL) for i in range(16)
                )
                checker.check(bind_ok, f"{label}/joint {name}: bind world matrix matches in metres")
                if not bind_ok and len(got_bind) == 16:
                    diffs = [abs(got_bind[i] - want["bind_world_matrix"][i]) for i in range(16)]
                    print(f"  detail {label}/joint {name}: max bind matrix difference {max(diffs):.6g}")
    if "skins" in expected_scene:
        expected_skins = {item["mesh"]: item for item in expected_scene.get("skins", [])}
        actual_skins = {item["mesh"]: item for item in actual_report.get("skins", [])}
        checker.check(
            set(actual_skins) == set(expected_skins),
            f"{label}: skinned meshes {sorted(actual_skins)} match expected {sorted(expected_skins)}",
        )
        for mesh in sorted(expected_skins):
            want = expected_skins[mesh]
            got = actual_skins.get(mesh)
            if got is None:
                continue
            checker.check(
                sorted(got.get("influences", [])) == sorted(want.get("influences", [])),
                f"{label}/skin {mesh}: influences {got.get('influences')} match {want.get('influences')}",
            )
            want_weights = want.get("weights", {})
            got_weights = got.get("weights", {})
            checker.check(
                int(got_weights.get("max_influences", -1)) == int(want_weights.get("max_influences", -2)),
                f"{label}/skin {mesh}: max influences {got_weights.get('max_influences')} is {want_weights.get('max_influences')}",
            )
            for key in ("weight_sum_min", "weight_sum_max"):
                if key in want_weights and want_weights[key] is not None:
                    actual = got_weights.get(key)
                    checker.check(
                        actual is not None and close(actual, want_weights[key], WEIGHT_TOL),
                        f"{label}/skin {mesh}: {key} {actual} is {want_weights[key]}",
                    )
            if "unique_rows" in want_weights:
                compare_weight_rows(checker, f"{label}/skin {mesh}", want_weights["unique_rows"], got_weights.get("unique_rows", []))
            if "by_position" in want_weights and not ignore_weight_positions:
                compare_weight_positions(
                    checker,
                    f"{label}/skin {mesh}",
                    want_weights["by_position"],
                    got_weights.get("by_position", []),
                    unit_scale,
                )


def mode_source(args, checker):
    manifest = load_json(args.manifest)
    report = load_json(args.report)
    report_scenes = report.get("scenes", {})
    for name, scene in manifest["scenes"].items():
        if name.endswith("_export"):
            continue
        if name not in report_scenes:
            checker.check(False, f"source: scene {name} missing from generator report")
            continue
        compare_scene(checker, f"generator source {name}", scene, report_scenes[name], 1.0)
    for scene_name, expected_animation in manifest.get("source_animations", {}).items():
        scene_report = report_scenes.get(scene_name, {})
        animations = scene_report.get("animations") or {}
        takes = {item.get("name"): item for item in animations.get("takes", [])}
        if "takes" in expected_animation:
            checker.check(
                list(takes) == list(expected_animation["takes"]),
                f"source {scene_name}: take names {list(takes)} match {list(expected_animation['takes'])}",
            )
            for take_name, want in expected_animation["takes"].items():
                got = takes.get(take_name)
                if got is None:
                    continue
                for key in ("frame_start", "frame_end"):
                    if key in want:
                        checker.check(
                            close(got.get(key), want[key], ANIM_TIME_TOL),
                            f"source {scene_name}/{take_name}: {key} {got.get(key)!r} is {want[key]!r}",
                        )
                if "steps" in want:
                    checker.check(
                        got.get("steps") == want["steps"],
                        f"source {scene_name}/{take_name}: steps {got.get('steps')} is {want['steps']}",
                    )
                if "samples" in want:
                    checker.check(
                        len(got.get("samples", [])) == want["samples"],
                        f"source {scene_name}/{take_name}: sample count {len(got.get('samples', []))} is {want['samples']}",
                    )
        if "actions" in expected_animation:
            actions = sorted(item.get("name") for item in animations.get("actions", []))
            checker.check(
                actions == sorted(expected_animation["actions"]),
                f"source {scene_name}: action names {actions} match {sorted(expected_animation['actions'])}",
            )
    for scene_name, objects in manifest.get("source_checks", {}).items():
        scene_report = report_scenes.get(scene_name, {})
        actual_objects = {item["name"]: item for item in scene_report.get("objects", [])}
        for object_name, fields in objects.items():
            mesh = (actual_objects.get(object_name) or {}).get("mesh") or {}
            for key, expected in fields.items():
                actual = mesh.get(key)
                checker.check(actual == expected, f"source {scene_name}/{object_name}: {key} {actual!r} is {expected!r}")
    for scene_name, materials in manifest.get("source_material_textures", {}).items():
        report_materials = report_scenes.get(scene_name, {}).get("materials", {})
        for material_name, expected in materials.items():
            material = report_materials.get(material_name) or {}
            actual = material.get("base_color_texture")
            checker.check(actual is not None, f"source {scene_name}/{material_name}: base colour texture linked")
            if actual is not None:
                checker.check(
                    matches_subset(expected, actual),
                    f"source {scene_name}/{material_name}: base colour texture {actual} matches {expected}",
                )
                if not matches_subset(expected, actual):
                    print(f"  detail source {scene_name}/{material_name}: got {actual} want {expected}")
    for scene_name, expected_images in manifest.get("source_images", {}).items():
        report_images = report_scenes.get(scene_name, {}).get("images", [])
        actual_images = {item.get("name"): item for item in report_images}
        checker.check(
            set(actual_images) == {item["name"] for item in expected_images},
            f"source {scene_name}: images {sorted(actual_images)} match {sorted(item['name'] for item in expected_images)}",
        )
        for expected in expected_images:
            name = expected["name"]
            actual = actual_images.get(name)
            if actual is None:
                continue
            checker.check(
                matches_subset(expected, actual),
                f"source {scene_name}/image {name}: {actual} matches {expected}",
            )
    for scene_name, materials in manifest.get("source_materials", {}).items():
        report_materials = report_scenes.get(scene_name, {}).get("materials", {})
        checker.check(
            set(report_materials) == set(materials),
            f"source {scene_name}: materials {sorted(report_materials)} match {sorted(materials)}",
        )
        for material_name, expected in sorted(materials.items()):
            compare_subset(
                checker,
                f"source {scene_name}/{material_name}",
                expected,
                report_materials.get(material_name) or {},
            )
    if getattr(args, "raw_report", "") and manifest.get("source_raw"):
        raw_report = load_json(args.raw_report)
        files = {item["file"]: item for item in raw_report.get("files", [])}
        for filename, expected in manifest["source_raw"].items():
            item = files.get(filename)
            checker.check(item is not None, f"source raw: {filename} inspected")
            if item is None:
                continue
            check_scene_raw_fields(checker, f"source raw {filename}", item, expected)
            for key in ("extensions_used", "extensions_required"):
                if key in expected:
                    checker.check(item.get(key) == expected[key], f"source raw {filename}: {key} {item.get(key)!r} is {expected[key]!r}")
            if "image_count" in expected:
                checker.check(len(item.get("images", [])) == expected["image_count"], f"source raw {filename}: image count {len(item.get('images', []))} is {expected['image_count']}")
            if "texture_count" in expected:
                checker.check(len(item.get("textures", [])) == expected["texture_count"], f"source raw {filename}: texture count {len(item.get('textures', []))} is {expected['texture_count']}")
            if "sampler_count" in expected:
                checker.check(len(item.get("samplers", [])) == expected["sampler_count"], f"source raw {filename}: sampler count {len(item.get('samplers', []))} is {expected['sampler_count']}")
            if "images" in expected:
                actual_images = {image.get("name"): image for image in item.get("images", [])}
                for image_name, spec in expected["images"].items():
                    compare_subset(checker, f"source raw {filename}/image {image_name}", spec, actual_images.get(image_name) or {})
            if "materials" in expected:
                actual_materials = {material.get("name"): material for material in item.get("materials", [])}
                checker.check(
                    set(actual_materials) == set(expected["materials"]),
                    f"source raw {filename}: materials {sorted(actual_materials)} match {sorted(expected['materials'])}",
                )
                for material_name, spec in sorted(expected["materials"].items()):
                    compare_subset(
                        checker,
                        f"source raw {filename}/material {material_name}",
                        spec,
                        actual_materials.get(material_name) or {},
                    )
            if "animations" in expected:
                compare_raw_animations(
                    checker,
                    f"source raw {filename}",
                    expected["animations"],
                    item.get("animations", []),
                )
    return checker.close("source manifest")


def mode_import(args, checker):
    manifest = load_json(args.manifest)
    entries = (
        list(manifest.get("fixtures", []))
        + list(manifest.get("resource_fixtures", []))
        + list(manifest.get("animation_fixtures", []))
        + list(manifest.get("scene_fixtures", []))
        + list(manifest.get("extension_fixtures", []))
    )
    entry = next((item for item in entries if item["file"] == args.fixture), None)
    if entry is None:
        raise SystemExit(f"verify.py: {args.fixture} is not in {args.manifest}")
    report = load_json(args.report)
    expected_import = entry["aztek_import"]
    if expected_import.get("outcome") == "error":
        error = report.get("import_error")
        checker.check(isinstance(error, str) and bool(error), f"import {args.fixture}: import fails with an error")
        for needle in expected_import.get("error_contains", []):
            checker.check(
                isinstance(error, str) and needle in error,
                f"import {args.fixture}: error contains {needle!r}",
            )
        if "error_contains" in expected_import:
            checker.check(
                isinstance(error, str) and all(needle in error for needle in expected_import["error_contains"]),
                f"import {args.fixture}: error message matches {expected_import['error_contains']}",
            )
        if "error_equals" in expected_import:
            checker.check(error == expected_import["error_equals"], f"import {args.fixture}: error equals {expected_import['error_equals']!r}")
        warnings, other = read_warnings(args.log)
        checker.check(not warnings, f"import {args.fixture}: no import warnings on failure ({warnings})")
        checker.check(not other, f"import {args.fixture}: no unrelated warnings in stderr ({other})")
        checker.check(int(expected_import.get("warning_count", 0)) == 0, f"import {args.fixture}: expected warning count is 0")
        return checker.close(f"import {args.fixture}")
    expected_nodes = expected_import.get("top_nodes", expected_import.get("nodes"))
    if expected_nodes is not None:
        checker.check(
            report.get("top_nodes") == expected_nodes,
            f"import {args.fixture}: top nodes {report.get('top_nodes')} match {expected_nodes}",
        )
    if entry.get("scene"):
        scene_name = entry["scene"]
        expected_scene = manifest["scenes"][scene_name]
        compare_scene(checker, f"aztek import {args.fixture}", expected_scene, report, 0.01, actual_format="aztek")
    if "meshes" in expected_import:
        mesh_count = sum(1 for item in report.get("objects", []) if item.get("mesh") is not None)
        checker.check(
            mesh_count == int(expected_import["meshes"]),
            f"import {args.fixture}: mesh count {mesh_count} is {expected_import['meshes']}",
        )
    if "camera_count" in expected_import:
        camera_count = sum(1 for item in report.get("objects", []) if item.get("camera") is not None)
        checker.check(
            camera_count == int(expected_import["camera_count"]),
            f"import {args.fixture}: camera count {camera_count} is {expected_import['camera_count']}",
        )
    if "light_count" in expected_import:
        light_count = sum(1 for item in report.get("objects", []) if item.get("light") is not None)
        checker.check(
            light_count == int(expected_import["light_count"]),
            f"import {args.fixture}: light count {light_count} is {expected_import['light_count']}",
        )
    if "object_names" in expected_import:
        actual_names = sorted(item.get("name") for item in report.get("objects", []))
        checker.check(
            actual_names == sorted(expected_import["object_names"]),
            f"import {args.fixture}: object names {actual_names} match {sorted(expected_import['object_names'])}",
        )
    warnings, other = read_warnings(args.log)
    checker.check(not other, f"import {args.fixture}: no unrelated warnings in stderr ({other})")
    non_animation_warnings = [warning for warning in warnings if not warning.startswith("animation ")]
    checker.check(
        not any(
            "skin" in warning.lower() or "joint" in warning.lower() or "weight" in warning.lower()
            for warning in non_animation_warnings
        ),
        f"import {args.fixture}: no skin/joint/weight import warnings ({warnings})",
    )
    checker.check(
        not any("morph" in warning.lower() or "target" in warning.lower() for warning in non_animation_warnings),
        f"import {args.fixture}: no morph-target import warnings ({warnings})",
    )
    checker.check(
        not any("texture channels not read" in warning for warning in warnings),
        f"import {args.fixture}: no stale texture-channel-not-read warnings ({warnings})",
    )
    stale_camera_light = [
        "cameras are not read",
        "lights (KHR_lights_punctual) are not read",
        "empty transforms are not read",
    ]
    checker.check(
        not any(needle in warning for warning in warnings for needle in stale_camera_light),
        f"import {args.fixture}: no stale camera/light/empty-transform not-read warnings ({warnings})",
    )
    checker.check(
        warnings == expected_import["warnings"],
        f"import {args.fixture}: warnings {warnings} match {expected_import['warnings']}",
    )
    checker.check(
        len(warnings) == int(expected_import.get("warning_count", len(expected_import["warnings"]))),
        f"import {args.fixture}: warning count is {len(warnings)}",
    )
    if "animation" in expected_import:
        compare_clip_metadata(checker, f"import {args.fixture} animation", expected_import["animation"], report)
    if entry.get("animation_scene") and getattr(args, "source_report", ""):
        source = load_json(args.source_report)
        source_scene = (source.get("scenes") or {}).get(entry["animation_scene"])
        if source_scene is None:
            checker.check(False, f"import {args.fixture}: source scene {entry['animation_scene']!r} present")
        else:
            compare_animation_samples(
                checker,
                f"aztek import {args.fixture} vs Blender source",
                source_scene,
                report,
                expected_scale=1.0,
                actual_scale=0.01,
            )
    if "resources" in expected_import:
        compare_resources(checker, f"import {args.fixture} resources", expected_import["resources"], report.get("resources"))
    actual_objects = {item["name"]: item for item in report.get("objects", [])}
    for object_name, expected in expected_import.get("hard_edges", {}).items():
        mesh = (actual_objects.get(object_name) or {}).get("mesh") or {}
        checker.check(
            mesh.get("hard_edges") == expected,
            f"import {args.fixture}/{object_name}: hard edges {mesh.get('hard_edges')!r} is {expected!r}",
        )
    if "blend_shapes" in expected_import:
        deformers = []
        for item in report.get("objects", []):
            for deformer in (item.get("morph") or {}).get("deformers", []):
                if deformer.get("name") not in deformers:
                    deformers.append(deformer.get("name"))
        checker.check(
            sorted(deformers) == sorted(expected_import["blend_shapes"]),
            f"import {args.fixture}: blendShape nodes {deformers} match {expected_import['blend_shapes']}",
        )
    if "materials" in expected_import:
        actual_materials = report.get("materials", {})
        checker.check(
            set(expected_import["materials"]).issubset(set(actual_materials)),
            f"import {args.fixture}: materials {sorted(actual_materials)} include {sorted(expected_import['materials'])}",
        )
        for material_name, expected in sorted(expected_import["materials"].items()):
            compare_subset(
                checker,
                f"import {args.fixture}/material {material_name}",
                expected,
                actual_materials.get(material_name) or {},
            )
    for object_name, expected in expected_import.get("double_sided", {}).items():
        mesh = (actual_objects.get(object_name) or {}).get("mesh") or {}
        checker.check(
            mesh.get("double_sided") == expected,
            f"import {args.fixture}/{object_name}: double_sided {mesh.get('double_sided')!r} is {expected!r}",
        )
    for object_name, expected in expected_import.get("object_checks", {}).items():
        actual = actual_objects.get(object_name)
        checker.check(actual is not None, f"import {args.fixture}: object {object_name} present")
        if actual is not None:
            compare_subset(checker, f"import {args.fixture}/{object_name}", expected, actual, 1e-3)
    return checker.close(f"import {args.fixture}")


def compare_raw_rows(checker, label, expected, actual, width, tol):
    compare_rows(checker, label, expected, actual, width, tol)


RAW_COMPONENT_RANGES = {
    5120: (-128, 127),
    5121: (0, 255),
    5122: (-32768, 32767),
    5123: (0, 65535),
    5125: (0, 4294967295),
}


def raw_decode_component(value, component_type, normalized):
    if not normalized:
        return float(value)
    if component_type == 5120:
        return max(value / 127.0, -1.0)
    if component_type == 5121:
        return value / 255.0
    if component_type == 5122:
        return max(value / 32767.0, -1.0)
    if component_type == 5123:
        return value / 65535.0
    if component_type == 5125:
        return value / 4294967295.0
    return float(value)


def check_raw_attribute(checker, label, spec, got):
    for key in ("type", "componentType", "normalized", "sparse", "count", "byteStride", "target"):
        if key in spec:
            checker.check(got.get(key) == spec[key], f"{label}: {key} {got.get(key)!r} is {spec[key]!r}")
    if "nonzero_count" in spec:
        checker.check(got.get("nonzero_count") == spec["nonzero_count"], f"{label}: nonzero_count {got.get('nonzero_count')!r} is {spec['nonzero_count']!r}")
    if "min_nonzero_count" in spec:
        checker.check(got.get("nonzero_count") is not None and got.get("nonzero_count") >= spec["min_nonzero_count"], f"{label}: nonzero_count {got.get('nonzero_count')!r} matches at least {spec['min_nonzero_count']!r}")
    if "max_nonzero_count" in spec:
        checker.check(got.get("nonzero_count") is not None and got.get("nonzero_count") <= spec["max_nonzero_count"], f"{label}: nonzero_count {got.get('nonzero_count')!r} matches at most {spec['max_nonzero_count']!r}")
    if "max_abs" in spec:
        checker.check(got.get("max_abs") is not None and close(got.get("max_abs"), spec["max_abs"], spec.get("abs_tol", 1e-3)), f"{label}: max_abs {got.get('max_abs')!r} matches {spec['max_abs']!r}")
    if "min_max_abs" in spec:
        checker.check(got.get("max_abs") is not None and got.get("max_abs") >= spec["min_max_abs"], f"{label}: max_abs {got.get('max_abs')!r} matches at least {spec['min_max_abs']!r}")
    if "max_max_abs" in spec:
        checker.check(got.get("max_abs") is not None and got.get("max_abs") <= spec["max_max_abs"], f"{label}: max_abs {got.get('max_abs')!r} matches at most {spec['max_max_abs']!r}")
    for edge in ("min", "max"):
        key = "declared_" + edge
        if key in spec:
            want = spec[key]
            actual = got.get(key)
            ok = isinstance(actual, list) and len(actual) == len(want) and all(
                (actual[i] == want[i] if isinstance(want[i], bool) or not isinstance(want[i], (int, float)) else close(actual[i], want[i], 1e-6))
                for i in range(len(want))
            )
            checker.check(ok, f"{label}: {key} {actual!r} is {want!r}")
        bkey = "bounds_" + edge
        if bkey in spec:
            want = spec[bkey]
            actual = got.get(bkey)
            tol = spec.get("bounds_tol", 1e-3)
            ok = isinstance(actual, list) and len(actual) == len(want) and all(close(actual[i], want[i], tol) for i in range(len(want)))
            checker.check(ok, f"{label}: {bkey} {actual!r} matches {want!r} (tolerance {tol})")
    if spec.get("declared_bounds_integer"):
        component = got.get("componentType")
        lo, hi = RAW_COMPONENT_RANGES.get(component, (None, None))
        for edge in ("declared_min", "declared_max"):
            values = got.get(edge)
            ok = isinstance(values, list) and bool(values) and lo is not None and all(
                isinstance(v, int) and not isinstance(v, bool) and lo <= v <= hi for v in values
            )
            checker.check(ok, f"{label}: {edge} {values!r} are raw integers in [{lo}, {hi}]")
    if spec.get("declared_bounds_match_bounds"):
        component = got.get("componentType")
        normalized = bool(got.get("normalized", False))
        tol = spec.get("bounds_tol", 2e-3)
        for edge in ("min", "max"):
            declared = got.get("declared_" + edge)
            bounds = got.get("bounds_" + edge)
            ok = (
                isinstance(declared, list)
                and isinstance(bounds, list)
                and len(declared) == len(bounds)
                and all(close(raw_decode_component(declared[i], component, normalized), bounds[i], tol) for i in range(len(bounds)))
            )
            checker.check(ok, f"{label}: declared_{edge} {declared!r} decodes to bounds_{edge} {bounds!r}")
    if "bounds_within" in spec:
        lo, hi = spec["bounds_within"]
        tol = spec.get("bounds_tol", 1e-3)
        for edge in ("bounds_min", "bounds_max"):
            values = got.get(edge)
            ok = isinstance(values, list) and bool(values) and all(lo - tol <= v <= hi + tol for v in values)
            checker.check(ok, f"{label}: {edge} {values!r} within [{lo}, {hi}]")
    if "unique_count" in spec:
        unique = got.get("unique", [])
        checker.check(len(unique) == spec["unique_count"], f"{label}: unique row count {len(unique)} is {spec['unique_count']}")
    if "unique" in spec:
        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}.get(spec.get("type", got.get("type")), 3)
        compare_raw_rows(checker, f"{label}", spec["unique"], got.get("unique", []), width, spec.get("tol", 1e-3))


def check_attribute_map(checker, label, attrs, expected):
    for name in expected.get("required_attributes", []):
        checker.check(name in attrs, f"{label}: attribute {name} present")
    for name, spec in expected.get("attributes", {}).items():
        got = attrs.get(name)
        checker.check(got is not None, f"{label}: attribute {name} present for accessor check")
        if got is None:
            continue
        check_raw_attribute(checker, f"{label}/{name}", spec, got)


def check_file_resources(checker, label, expected, item):
    checker.check(
        item.get("all_buffers_match_declared_length") is True,
        f"{label}: each buffer byteLength matches the bytes read",
    )
    expected_uri_safety = expected.get("contains_absolute_or_unsafe_uri", False)
    checker.check(
        item.get("contains_absolute_or_unsafe_uri") is expected_uri_safety,
        f"{label}: absolute/unsafe URI flag is {item.get('contains_absolute_or_unsafe_uri')} (expected {expected_uri_safety})",
    )
    for uri in item.get("external_uris", []):
        checker.check(
            uri.get("safe_relative") is True and uri.get("exists") is True,
            f"{label}: external URI {uri.get('uri')} is relative, inside the folder and present",
        )
    for key in ("buffers", "images", "textures", "samplers"):
        if key not in expected:
            continue
        expected_list = expected[key]
        actual_list = item.get(key, [])
        if "count" in expected and key not in ("buffers", "images", "textures", "samplers"):
            continue
        checker.check(
            len(actual_list) == len(expected_list),
            f"{label}: {key} count {len(actual_list)} is {len(expected_list)}",
        )
        matched, missing, extra = match_multiset(expected_list, actual_list)
        checker.check(matched, f"{label}: {key} entries match {expected_list}")
        if not matched:
            print(f"  detail {label}/{key}: missing {missing} extra {extra}")
    for field in ("buffer_count", "image_count", "texture_count", "sampler_count"):
        if field in expected:
            actual_key = field[:-len("_count")]
            actual_list = item.get("buffers" if actual_key == "buffer" else actual_key + "s", [])
            checker.check(len(actual_list) == expected[field], f"{label}: {field} {len(actual_list)} is {expected[field]}")
    for buffer in item.get("buffers", []):
        checker.check(
            buffer.get("byteLength") == buffer.get("actual_byte_length"),
            f"{label}: buffer {buffer.get('index')} declared byteLength matches bytes",
        )
        if buffer.get("byteLength") is not None:
            checker.check(buffer.get("byteLength", 0) > 0, f"{label}: buffer {buffer.get('index')} is not empty")


def check_raw(checker, label, entry, report):
    files = {item["file"]: item for item in report.get("files", [])}
    expected_files = entry["files"]
    checker.check(set(files) == set(expected_files), f"{label}: raw inspection files {sorted(files)} match {sorted(expected_files)}")
    raw = entry.get("raw", {})
    per_file_keys = (
        "extensions_used",
        "extensions_required",
        "scene_name",
        "scene_extras",
        "scene_root_names",
        "node_names",
    )
    direct_keys = ("camera_count", "light_count", "cameras", "lights", "nodes")
    expected_parents = raw.get("node_parents", {})
    expected_formats = raw.get("formats", {})
    expected_resources = raw.get("resources", {})
    for filename in expected_files:
        item = files.get(filename)
        if item is None:
            continue
        checker.check(item.get("format") == expected_formats.get(filename), f"{label}/{filename}: format is {item.get('format')}")
        file_expected = {}
        for key in per_file_keys:
            if key in raw and isinstance(raw[key], dict) and filename in raw[key]:
                file_expected[key] = raw[key][filename]
        for key in direct_keys:
            if key in raw:
                file_expected[key] = raw[key]
        if file_expected:
            check_scene_raw_fields(checker, f"{label}/{filename}", item, file_expected)
        if filename in expected_resources:
            check_file_resources(checker, f"{label}/{filename}/resources", expected_resources[filename], item)
        checker.check(item.get("asset", {}).get("version") == "2.0", f"{label}/{filename}: glTF asset version is 2.0")
        if filename in raw.get("animations", {}):
            compare_raw_animations(
                checker,
                f"{label}/{filename}",
                raw["animations"][filename],
                item.get("animations", []),
            )
        if filename in raw.get("extensions_used", {}):
            checker.check(
                item.get("extensions_used") == raw["extensions_used"][filename],
                f"{label}/{filename}: extensionsUsed {item.get('extensions_used')!r} is {raw['extensions_used'][filename]!r}",
            )
        if filename in raw.get("materials", {}):
            expected_materials = raw["materials"][filename]
            actual_materials = {material.get("name"): material for material in item.get("materials", [])}
            checker.check(
                set(actual_materials) == set(expected_materials),
                f"{label}/{filename}: materials {sorted(actual_materials)} match {sorted(expected_materials)}",
            )
            for material_name, spec in sorted(expected_materials.items()):
                compare_subset(
                    checker,
                    f"{label}/{filename}/material {material_name}",
                    spec,
                    actual_materials.get(material_name) or {},
                )
        nodes = {node["name"]: node for node in item.get("nodes", [])}
        for node_name, parent in expected_parents.items():
            node = nodes.get(node_name)
            checker.check(node is not None, f"{label}/{filename}: node {node_name} present")
            if node is not None:
                checker.check(node.get("parent") == parent, f"{label}/{filename}: node {node_name} parent {node.get('parent')!r} is {parent!r}")
        for node_name, skin_index in raw.get("node_skins", {}).items():
            node = nodes.get(node_name)
            checker.check(node is not None, f"{label}/{filename}: skinned node {node_name} present")
            if node is not None:
                checker.check(node.get("skin") == skin_index, f"{label}/{filename}: node {node_name} skin {node.get('skin')!r} is {skin_index!r}")
        for node_name, expect_weights in raw.get("node_weights", {}).items():
            node = nodes.get(node_name)
            checker.check(node is not None, f"{label}/{filename}: weighted node {node_name} present")
            if node is not None:
                got_weights = node.get("weights")
                if expect_weights is None:
                    checker.check(got_weights is None, f"{label}/{filename}: node {node_name} has no node weights ({got_weights!r})")
                else:
                    weights_ok = isinstance(got_weights, list) and len(got_weights) == len(expect_weights) and all(
                        close(got_weights[i], expect_weights[i], MORPH_WEIGHT_TOL) for i in range(len(expect_weights))
                    )
                    checker.check(weights_ok, f"{label}/{filename}: node {node_name} weights {got_weights!r} match {expect_weights!r}")
        actual_skins = item.get("skins", [])
        expected_skins = raw.get("skins")
        if expected_skins is not None:
            checker.check(len(actual_skins) == len(expected_skins), f"{label}/{filename}: skin count {len(actual_skins)} is {len(expected_skins)}")
        for index, expected_skin in enumerate(expected_skins or []):
            if index >= len(actual_skins):
                continue
            skin = actual_skins[index]
            if "name" in expected_skin:
                checker.check(skin.get("name") == expected_skin["name"], f"{label}/{filename}/skin {index}: name {skin.get('name')!r} is {expected_skin['name']!r}")
            for key in ("joints", "skeleton"):
                if key in expected_skin:
                    checker.check(skin.get(key) == expected_skin[key], f"{label}/{filename}/skin {index}: {key} {skin.get(key)!r} is {expected_skin[key]!r}")
            want_ibm = expected_skin.get("inverse_bind_matrices")
            got_ibm = skin.get("inverse_bind_matrices")
            if want_ibm is None:
                checker.check(got_ibm is None, f"{label}/{filename}/skin {index}: no inverse bind matrices expected")
            elif isinstance(want_ibm, dict):
                checker.check(got_ibm is not None, f"{label}/{filename}/skin {index}: inverse bind matrices present")
                if got_ibm is not None:
                    for key in ("componentType", "type", "count"):
                        if key in want_ibm:
                            checker.check(
                                got_ibm.get(key) == want_ibm[key],
                                f"{label}/{filename}/skin {index}: inverseBindMatrices {key} {got_ibm.get(key)!r} is {want_ibm[key]!r}",
                            )
                    if "matrices" in want_ibm:
                        want_mats = want_ibm["matrices"]
                        got_mats = got_ibm.get("matrices", [])
                        matrices_ok = len(want_mats) == len(got_mats) and all(
                            len(want_row) == 16
                            and len(got_row) == 16
                            and all(close(want_row[i], got_row[i], 2e-3) for i in range(16))
                            for want_row, got_row in zip(want_mats, got_mats)
                        )
                        checker.check(matrices_ok, f"{label}/{filename}/skin {index}: inverseBindMatrices values match")
                        if not matrices_ok:
                            print(f"  detail inverseBindMatrices got {got_mats} want {want_mats}")
        meshes = {mesh["name"]: mesh for mesh in item.get("meshes", [])}
        for mesh_name, expected in raw.get("meshes", {}).items():
            mesh = meshes.get(mesh_name)
            checker.check(mesh is not None, f"{label}/{filename}: mesh {mesh_name} present")
            if mesh is None:
                continue
            if "target_names" in expected:
                checker.check(
                    mesh.get("target_names") == expected["target_names"],
                    f"{label}/{filename}/{mesh_name}: targetNames {mesh.get('target_names')!r} match {expected['target_names']!r}",
                )
            if "weights" in expected:
                got_weights = mesh.get("weights")
                expected_weights = expected["weights"]
                weights_ok = isinstance(got_weights, list) and len(got_weights) == len(expected_weights) and all(
                    close(got_weights[i], expected_weights[i], MORPH_WEIGHT_TOL) for i in range(len(expected_weights))
                )
                checker.check(weights_ok, f"{label}/{filename}/{mesh_name}: mesh weights {got_weights!r} match {expected_weights!r}")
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
                    check_raw_attribute(checker, f"{plabel}/{name}", spec, got)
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
                expected_skin_checks = expected.get("skin_checks")
                if expected_skin_checks:
                    actual_skin_checks = primitive.get("skin_checks") or {}
                    for key, value in expected_skin_checks.items():
                        actual = actual_skin_checks.get(key)
                        if key in ("min_weight_sum", "max_weight_sum"):
                            ok = actual is not None and close(actual, value, 5e-4)
                        else:
                            ok = actual == value
                        checker.check(ok, f"{plabel}: skin check {key} {actual!r} matches {value!r}")
                expected_targets = expected.get("targets")
                if expected_targets is not None:
                    actual_targets = primitive.get("targets", [])
                    checker.check(
                        len(actual_targets) == len(expected_targets),
                        f"{plabel}: morph target count {len(actual_targets)} is {len(expected_targets)}",
                    )
                    for target_index, expected_target in enumerate(expected_targets):
                        if target_index >= len(actual_targets):
                            continue
                        target_attrs = actual_targets[target_index].get("attributes", {})
                        check_attribute_map(checker, f"{plabel}/target {target_index}", target_attrs, expected_target)


def mode_export(args, checker):
    manifest = load_json(args.manifest)
    entry = manifest["exports"].get(args.case)
    if entry is None:
        raise SystemExit(f"verify.py: export case {args.case} is not in {args.manifest}")
    aztek = load_json(args.aztek_report)
    blender = load_json(args.blender_report)
    ignore_blender_extras = bool(entry.get("blender_ignore_extras", False))
    ignore_blender_visibility = bool(entry.get("blender_ignore_visibility", False))
    ignore_blender_materials = bool(entry.get("blender_ignore_materials", False))
    ignore_blender_light_range = bool(entry.get("blender_ignore_light_range", False))
    blender_compare_options = {
        "ignore_extras": ignore_blender_extras,
        "ignore_visibility": ignore_blender_visibility,
        "ignore_materials": ignore_blender_materials,
        "compare_light_range": not ignore_blender_light_range,
        "ignore_missing_objects": entry.get("blender_ignore_missing_objects", []),
        "ignore_object_matrices": entry.get("blender_ignore_object_matrices", []),
        "ignore_rest_bounds": bool(entry.get("blender_ignore_rest_bounds", False)),
        "ignore_bind_matrices": bool(entry.get("blender_ignore_bind_matrices", False)),
        "ignore_weight_positions": bool(entry.get("blender_ignore_weight_positions", False)),
    }
    skip_blender = bool(entry.get("skip_blender_compare", False))
    expected_scene = {}
    if entry.get("animation_only"):
        expected_scene = {}
    elif entry.get("compare_blender_to_aztek"):
        if "scene" in entry:
            expected_scene = manifest["scenes"][entry["scene"]]
            compare_scene(checker, f"aztek export {args.case}", expected_scene, aztek, 0.01, actual_format="aztek")
            if not skip_blender:
                compare_scene(
                    checker,
                    f"blender import {args.format}",
                    expected_scene,
                    blender,
                    1.0,
                    ignore_missing_armatures=True,
                    ignore_current_bounds=entry.get("skip_blender_current_bounds", False),
                    **blender_compare_options,
                )
        else:
            expected_scene = scaled_report_scene(aztek, 0.01)
            if not skip_blender:
                compare_scene(
                    checker,
                    f"blender import {args.format} vs aztek report",
                    expected_scene,
                    blender,
                    1.0,
                    ignore_missing_armatures=True,
                    ignore_current_bounds=entry.get("skip_blender_current_bounds", False),
                    **blender_compare_options,
                )
    else:
        expected_scene = manifest["scenes"][entry["scene"]]
        compare_scene(checker, f"aztek export {args.case}", expected_scene, aztek, 0.01, actual_format="aztek")
        if not skip_blender:
            compare_scene(
                checker,
                f"blender import {args.format}",
                expected_scene,
                blender,
                1.0,
                ignore_missing_armatures=True,
                ignore_current_bounds=entry.get("skip_blender_current_bounds", False),
                **blender_compare_options,
            )
    if expected_scene.get("skins") or expected_scene.get("joints"):
        armatures = blender.get("armatures", [])
        checker.check(bool(armatures), f"blender import {args.format}: armature created ({armatures})")
        for skin in blender.get("skins", []):
            checker.check(
                skin.get("armature") in armatures,
                f"blender import {args.format}/{skin.get('mesh')}: skin armature {skin.get('armature')!r} is an armature",
            )
    exports = aztek.get("exports", {})
    if "results" in entry:
        expected_results = entry["results"]
        for filename, expected_result in expected_results.items():
            got = exports.get(filename)
            if not isinstance(got, dict):
                checker.check(False, f"aztek export {args.case} {filename}: missing export result")
                continue
            compare_keys = [key for key in ("nodes", "meshes", "materials", "textures", "skins", "animations", "notes", "cameras", "lights") if key in expected_result]
            ok = all(got.get(key) == expected_result[key] for key in compare_keys)
            checker.check(ok, f"aztek export {args.case} {filename}: result counts and notes match {expected_result}")
            if not ok:
                print(f"  detail {filename}: got {got}")
    else:
        expected_result = entry["result"]
        for ext in ("glb", "gltf"):
            got = exports.get(ext)
            if not isinstance(got, dict):
                checker.check(False, f"aztek export {args.case} .{ext}: missing export result")
                continue
            compare_keys = [key for key in ("nodes", "meshes", "materials", "textures", "skins", "animations", "notes", "cameras", "lights") if key in expected_result]
            ok = all(got.get(key) == expected_result[key] for key in compare_keys)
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
    if "aztek_resources" in entry:
        compare_resources(checker, f"aztek export {args.case} resources", entry["aztek_resources"], aztek.get("resources"))
    if "aztek_materials" in entry:
        actual_aztek_materials = aztek.get("materials", {})
        checker.check(
            set(entry["aztek_materials"]).issubset(set(actual_aztek_materials)),
            f"aztek export {args.case}: materials {sorted(actual_aztek_materials)} include {sorted(entry['aztek_materials'])}",
        )
        for material_name, expected in sorted(entry["aztek_materials"].items()):
            compare_subset(
                checker,
                f"aztek export {args.case}/material {material_name}",
                expected,
                actual_aztek_materials.get(material_name) or {},
            )
    for object_name, expected in entry.get("aztek_double_sided", {}).items():
        actual_objects = {item.get("name"): item for item in aztek.get("objects", [])}
        mesh = (actual_objects.get(object_name) or {}).get("mesh") or {}
        checker.check(
            mesh.get("double_sided") == expected,
            f"aztek export {args.case}/{object_name}: double_sided {mesh.get('double_sided')!r} is {expected!r}",
        )
    aztek_objects = {item.get("name"): item for item in aztek.get("objects", [])}
    blender_objects = {item.get("name"): item for item in blender.get("objects", [])}
    for object_name in entry.get("blender_visibility_ignored", []):
        aztek_visibility = (aztek_objects.get(object_name) or {}).get("visibility")
        blender_visibility = (blender_objects.get(object_name) or {}).get("visibility")
        checker.check(
            aztek_visibility is False and blender_visibility is True,
            f"blender import {args.format}/{object_name}: Blender importer ignores KHR_node_visibility "
            f"(Aztek {aztek_visibility!r}, Blender {blender_visibility!r})",
        )
    for object_name in entry.get("blender_light_range_ignored", []):
        aztek_light = (aztek_objects.get(object_name) or {}).get("light") or {}
        blender_light = (blender_objects.get(object_name) or {}).get("light") or {}
        checker.check(
            aztek_light.get("range") is not None
            and blender_light.get("range") is None
            and blender_light.get("use_custom_distance") is False,
            f"blender import {args.format}/{object_name}: Blender importer ignores KHR light range "
            f"(Aztek {aztek_light.get('range')!r}, Blender {blender_light.get('range')!r})",
        )
    for object_name, expected_extras in entry.get("blender_extra_checks", {}).items():
        actual_extras = (blender_objects.get(object_name) or {}).get("extras") or {}
        checker.check(
            matches_subset(expected_extras, actual_extras),
            f"blender import {args.format}/{object_name}: extras {actual_extras} include {expected_extras}",
        )
    expected_blender_materials = entry.get("blender_materials", {})
    if "blender_materials_by_format" in entry:
        extension = args.format.rsplit(".", 1)[-1]
        expected_blender_materials = entry["blender_materials_by_format"].get(extension, expected_blender_materials)
    if expected_blender_materials:
        actual_blender_materials = blender.get("materials", {})
        checker.check(
            set(expected_blender_materials).issubset(set(actual_blender_materials)),
            f"blender import {args.format}: materials {sorted(actual_blender_materials)} include {sorted(expected_blender_materials)}",
        )
        for material_name, expected in sorted(expected_blender_materials.items()):
            compare_subset(
                checker,
                f"blender import {args.format}/material {material_name}",
                expected,
                actual_blender_materials.get(material_name) or {},
            )
    if "blender_resources" in entry:
        blender_resources = entry["blender_resources"]
        actual_materials = blender.get("materials", {})
        for material_name, expected_texture in blender_resources.get("materials", {}).items():
            material = actual_materials.get(material_name) or {}
            actual_texture = material.get("base_color_texture")
            checker.check(
                actual_texture is not None,
                f"blender import {args.format}/{material_name}: base colour texture linked",
            )
            if actual_texture is not None:
                checker.check(
                    matches_subset(expected_texture, actual_texture),
                    f"blender import {args.format}/{material_name}: base colour texture {actual_texture} matches {expected_texture}",
                )
                if not matches_subset(expected_texture, actual_texture):
                    print(f"  detail blender import {args.format}/{material_name}: got {actual_texture} want {expected_texture}")
        if "images" in blender_resources:
            expected_images = blender_resources["images"]
            actual_images = list(blender.get("images", []))
            checker.check(
                len(actual_images) == len(expected_images),
                f"blender import {args.format}: image count {len(actual_images)} is {len(expected_images)}",
            )
            remaining = list(actual_images)
            for expected in expected_images:
                found = None
                for index, actual in enumerate(remaining):
                    if "name" in expected and actual.get("name") != expected["name"]:
                        continue
                    if "name_contains" in expected and expected["name_contains"] not in str(actual.get("name", "")):
                        continue
                    subset = {key: value for key, value in expected.items() if key not in ("name", "name_contains")}
                    if matches_subset(subset, actual):
                        found = index
                        break
                checker.check(found is not None, f"blender import {args.format}: image matches {expected}")
                if found is not None:
                    remaining.pop(found)
            if remaining:
                checker.check(False, f"blender import {args.format}: unexpected images {remaining}")
    if "raw" in entry:
        raw_path = getattr(args, "raw_report", "")
        if not raw_path:
            checker.check(False, f"aztek export {args.case}: raw report path required")
        else:
            check_raw(checker, f"raw {args.case}", entry, load_json(raw_path))
    if entry.get("animation_only") or "aztek_animations" in entry:
        if "aztek_animations" in entry:
            compare_clip_metadata(checker, f"aztek export {args.case}", entry["aztek_animations"], aztek)
        if "blender_actions" in entry:
            actual_actions = sorted(
                action.get("name") for action in ((blender.get("animations") or {}).get("actions") or [])
            )
            checker.check(
                actual_actions == sorted(entry["blender_actions"]),
                f"blender import {args.format}: actions {actual_actions} match {sorted(entry['blender_actions'])}",
            )
        if entry.get("animation_only"):
            if aztek.get("skins"):
                armatures = blender.get("armatures", [])
                checker.check(bool(armatures), f"blender import {args.format}: armature created ({armatures})")
                for skin in blender.get("skins", []):
                    checker.check(
                        skin.get("armature") in armatures,
                        f"blender import {args.format}/{skin.get('mesh')}: skin armature {skin.get('armature')!r} is an armature",
                    )
            compare_animation_samples(
                checker,
                f"blender import {args.format} vs aztek export",
                aztek,
                blender,
                expected_scale=0.01,
                actual_scale=1.0,
                ignore_extra_objects=True,
                ignore_object_matrices=entry.get("animation_ignore_object_matrices", []),
            )
            raw_path = getattr(args, "raw_report", "")
            if raw_path:
                raw_report = load_json(raw_path)
                files = {item.get("file"): item for item in raw_report.get("files", [])}
                raw_item = files.get(os.path.basename(args.format))
                checker.check(raw_item is not None, f"raw {args.case} {args.format}: inspected")
                if raw_item is not None:
                    raw_names = [animation.get("name", "") for animation in raw_item.get("animations", [])]
                    take_names = [take.get("name") for take in animation_take_list(aztek)]
                    checker.check(
                        raw_names == take_names,
                        f"raw {args.case} {args.format}: animation names {raw_names} match Aztek takes {take_names}",
                    )
    expected_aztek_morph = entry.get("aztek_morph")
    if expected_aztek_morph:
        deformers = []
        for item in aztek.get("objects", []):
            for deformer in (item.get("morph") or {}).get("deformers", []):
                if deformer.get("name") not in deformers:
                    deformers.append(deformer.get("name"))
        if "deformers" in expected_aztek_morph:
            checker.check(
                sorted(deformers) == sorted(expected_aztek_morph["deformers"]),
                f"aztek export {args.case}: blendShape nodes {deformers} match {expected_aztek_morph['deformers']}",
            )
    return checker.close(f"export {args.case} {args.format}")


def mode_export_reimport(args, checker):
    manifest = load_json(args.manifest)
    entry = manifest["exports"].get(args.case)
    if entry is None:
        raise SystemExit(f"verify.py: export case {args.case} is not in {args.manifest}")
    checks = entry.get("aztek_reimport")
    checker.check(isinstance(checks, dict), f"aztek reimport {args.case}: manifest has reimport checks")
    if not isinstance(checks, dict):
        return checker.close(f"aztek reimport {args.case}")
    report = load_json(args.report)
    if "scene" in checks:
        compare_scene(
            checker,
            f"aztek reimport {args.case}",
            manifest["scenes"][checks["scene"]],
            report,
            0.01,
            actual_format="aztek",
            ignore_object_matrices=checks.get("ignore_object_matrices", []),
            ignore_rest_bounds=bool(checks.get("ignore_rest_bounds", False)),
            ignore_bind_matrices=bool(checks.get("ignore_bind_matrices", False)),
            ignore_weight_positions=bool(checks.get("ignore_weight_positions", False)),
            ignore_visibility=bool(checks.get("ignore_visibility", False)),
            ignore_materials=bool(checks.get("ignore_materials", False)),
        )
    warnings, other = read_warnings(args.log)
    checker.check(
        warnings == checks.get("warnings", []),
        f"aztek reimport {args.case}: warnings {warnings} match {checks.get('warnings', [])}",
    )
    checker.check(not other, f"aztek reimport {args.case}: no unrelated warnings in stderr ({other})")
    return checker.close(f"aztek reimport {args.case}")


def mode_extension_blender(args, checker):
    manifest = load_json(args.manifest)
    entries = list(manifest.get("extension_fixtures", []))
    entry = next((item for item in entries if item["file"] == args.fixture), None)
    if entry is None:
        raise SystemExit(f"verify.py: {args.fixture} is not in {args.manifest}")
    checks = entry.get("blender_checks")
    checker.check(isinstance(checks, dict), f"blender import {args.fixture}: manifest has blender checks")
    if not isinstance(checks, dict):
        return checker.close(f"blender import {args.fixture}")
    report = load_json(args.report)
    checker.check(
        report.get("imported", {}).get("result") == ["FINISHED"],
        f"blender import {args.fixture}: importer returned FINISHED",
    )
    if "scene" in checks:
        compare_scene(
            checker,
            f"blender import {args.fixture}",
            checks["scene"],
            report,
            1.0,
            ignore_missing_armatures=checks.get("ignore_missing_armatures", True),
            ignore_materials=checks.get("ignore_materials", True),
            ignore_object_matrices=checks.get("ignore_object_matrices", []),
            ignore_rest_bounds=checks.get("ignore_rest_bounds", False),
            ignore_bind_matrices=checks.get("ignore_bind_matrices", False),
            ignore_weight_positions=checks.get("ignore_weight_positions", False),
        )
    for material_name, expected in checks.get("materials", {}).items():
        actual = (report.get("materials") or {}).get(material_name)
        checker.check(actual is not None, f"blender import {args.fixture}: material {material_name} present")
        if actual is not None:
            compare_subset(checker, f"blender import {args.fixture}/material {material_name}", expected, actual)
    if "images" in checks:
        images = list(report.get("images") or [])
        checker.check(
            len(images) == len(checks["images"]),
            f"blender import {args.fixture}: image count {len(images)} is {len(checks['images'])}",
        )
        for expected in checks["images"]:
            matches = [
                image for image in images
                if ("name" not in expected or image.get("name") == expected["name"])
                and ("name_contains" not in expected or expected["name_contains"] in str(image.get("name", "")))
                and matches_subset({key: value for key, value in expected.items() if key not in ("name", "name_contains")}, image)
            ]
            checker.check(bool(matches), f"blender import {args.fixture}: image matches {expected}")
    return checker.close(f"blender import {args.fixture}")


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


def mode_validator_summary(args, checker):
    manifest = load_json(args.manifest)
    report = load_json(args.report)
    expected_files = [item["file"] for item in manifest["fixtures"]]
    checker.check(report.get("ok") is True, "validator summary: report ok")
    checker.check(report.get("mode") == "manifest", "validator summary: report mode is manifest")
    summary = report.get("summary", {})
    checker.check(
        summary.get("total") == len(expected_files) and summary.get("passed") == len(expected_files) and summary.get("failed") == 0,
        f"validator summary: summary {summary} covers {len(expected_files)} file(s)",
    )
    by_name = {os.path.basename(item.get("path", "")): item for item in report.get("files", [])}
    checker.check(set(by_name) == set(expected_files), f"validator summary: file set matches manifest ({len(expected_files)} files)")
    expected_failures = 0
    actual_failures = 0
    for entry in manifest["fixtures"]:
        item = by_name.get(entry["file"])
        if item is None:
            continue
        outcome = entry.get("validator", {}).get("outcome", "pass")
        if outcome == "fail":
            expected_failures += 1
        checker.check(item.get("actual") == outcome, f"validator summary {entry['file']}: outcome {item.get('actual')} is {outcome}")
        checker.check(item.get("passed") is True, f"validator summary {entry['file']}: expectation passed")
        if outcome == "pass":
            counts = item.get("counts", {})
            checker.check(counts.get("errors") == 0, f"validator summary {entry['file']}: expected-valid file has 0 errors ({counts})")
        if item.get("actual") == "fail":
            actual_failures += 1
    checker.check(
        actual_failures == expected_failures,
        f"validator summary: {actual_failures} expected-invalid file(s) match {expected_failures}",
    )
    return checker.close("validator summary")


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
    p_source.add_argument("--raw-report", default="")

    p_import = sub.add_parser("import")
    add_common(p_import)
    p_import.add_argument("--fixture", required=True)
    p_import.add_argument("--report", required=True)
    p_import.add_argument("--log", required=True)
    p_import.add_argument("--source-report", default="")

    p_export = sub.add_parser("export")
    add_common(p_export)
    p_export.add_argument("--case", required=True)
    p_export.add_argument("--aztek-report", required=True)
    p_export.add_argument("--blender-report", required=True)
    p_export.add_argument("--format", required=True)
    p_export.add_argument("--raw-report", default="")

    p_er = sub.add_parser("export-reimport")
    add_common(p_er)
    p_er.add_argument("--case", required=True)
    p_er.add_argument("--report", required=True)
    p_er.add_argument("--log", required=True)

    p_eb = sub.add_parser("extension-blender")
    add_common(p_eb)
    p_eb.add_argument("--fixture", required=True)
    p_eb.add_argument("--report", required=True)

    p_vf = sub.add_parser("validator-fixtures")
    add_common(p_vf)
    p_vf.add_argument("--report", required=True)

    p_ve = sub.add_parser("validator-exports")
    add_common(p_ve)
    p_ve.add_argument("--case", required=True)
    p_ve.add_argument("--report", required=True)

    p_vs = sub.add_parser("validator-summary")
    add_common(p_vs)
    p_vs.add_argument("--report", required=True)

    args = parser.parse_args()
    checker = Checker()
    if args.mode == "source":
        code = mode_source(args, checker)
    elif args.mode == "import":
        code = mode_import(args, checker)
    elif args.mode == "export":
        code = mode_export(args, checker)
    elif args.mode == "extension-blender":
        code = mode_extension_blender(args, checker)
    elif args.mode == "export-reimport":
        code = mode_export_reimport(args, checker)
    elif args.mode == "validator-fixtures":
        code = mode_validator_fixtures(args, checker)
    elif args.mode == "validator-exports":
        code = mode_validator_exports(args, checker)
    elif args.mode == "validator-summary":
        code = mode_validator_summary(args, checker)
    else:
        raise SystemExit(f"verify.py: unknown mode {args.mode}")
    return code


if __name__ == "__main__":
    sys.exit(main())
