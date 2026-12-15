#!/usr/bin/env python3
"""The Compute context's USD export (azUsdOut) run on open production USD scenes, in Aztek with no window.

For each scene `tools/mantis_usd_scenes.py` fetched into tests/production/usd/: the scene is imported into nodes
(`mayaUSDImport`), an azUsdOut writes it with materials and UVs, and the file is imported again into a new scene,
which must hold as many meshes and faces. Then the scene is opened as a stage instead (a proxy shape) and an azUsdOut
with `exportStagesAsRefs` writes a file that references it. Each step's time and the memory Aztek held are printed.
A scene that was not fetched is skipped. It fails when a step errors, a count differs, or Aztek ends.

    python3 tools/mantis_usd_check.py build/Aztek/AppRun
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SCENES = [
    ("OpenChessSet", "OpenChessSet/chess_set.usda"),
    ("StandardShaderBall", "StandardShaderBall/standard_shader_ball_scene.usda"),
    ("Teapot", "Teapot/Teapot.usd"),
    ("Vehicles", "Vehicles/USD_Mini_Car_Kit/assets/vehicles/vehicleVariants.usda"),
    # Pixar's licence: tests on the machine that fetched it only, no picture of it (docs/MANTIS_USD_SCENES.md).
    ("Kitchen_set", "../pixar/Kitchen_set/Kitchen_set.usd"),
]

INNER = r'''
import json
import os
import sys
import time
from maya import cmds

report = open(os.environ["AZTEK_USD_REPORT"], "a")


def memory():
    fields = {}
    for line in open("/proc/self/status"):
        key, _, value = line.partition(":")
        if key in ("VmRSS", "VmHWM"):
            fields[key] = int(value.split()[0]) // 1024
    return fields.get("VmRSS", 0), fields.get("VmHWM", 0)


def note(scene, step, start, **more):
    rss, peak = memory()
    row = {"scene": scene, "step": step, "seconds": round(time.time() - start, 2), "rss": rss, "peak": peak}
    row.update(more)
    report.write(json.dumps(row) + "\n")
    report.flush()


def counts():
    meshes = cmds.ls(type="mesh", noIntermediate=True) or []
    faces = sum(cmds.polyEvaluate(m, face=True) for m in meshes)
    return len(meshes), faces


name = os.environ["AZTEK_USD_NAME"]
source = os.environ["AZTEK_USD_FILE"]
out_dir = os.environ["AZTEK_USD_OUT"]

cmds.file(new=True, force=True)
t = time.time()
cmds.mayaUSDImport(file=source)
meshes, faces = counts()
note(name, "import", t, meshes=meshes, faces=faces)

node = cmds.createNode("azUsdOut", name="publish")
written = os.path.join(out_dir, name + ".usdc")
cmds.setAttr(node + ".file", written, type="string")
cmds.setAttr(node + ".exportMaterials", 1)
cmds.setAttr(node + ".exportUVs", 1)
t = time.time()
files = cmds.outputRun(node)
assert files and os.path.isfile(written), "azUsdOut wrote nothing: %r" % (files,)
note(name, "azUsdOut", t, kb=os.path.getsize(written) // 1024)

cmds.file(new=True, force=True)
t = time.time()
cmds.mayaUSDImport(file=written)
back = counts()
note(name, "import back", t, meshes=back[0], faces=back[1])
assert back == (meshes, faces), "%s: %r went out, %r came back" % (name, (meshes, faces), back)

cmds.file(new=True, force=True)
t = time.time()
shape = cmds.mayaUsd_createStageFromFile(source)
note(name, "stage", t)
node = cmds.createNode("azUsdOut", name="layout")
ref = os.path.join(out_dir, name + "_layout.usda")
cmds.setAttr(node + ".file", ref, type="string")
cmds.setAttr(node + ".exportStagesAsRefs", 1)
t = time.time()
cmds.outputRun(node)
text = open(ref).read()
assert os.path.basename(source) in text, "%s: the layout does not reference the stage" % name
note(name, "azUsdOut of the stage", t, kb=os.path.getsize(ref) // 1024)
cmds.file(new=True, force=True)
'''


def main():
    app = Path(sys.argv[1]).resolve()
    failed = 0
    with tempfile.TemporaryDirectory(prefix="aztek_usd_check_") as work:
        work = Path(work)
        script = work / "inner.py"
        script.write_text(INNER)
        report = work / "report.jsonl"
        for name, rel in SCENES:
            source = ROOT / "tests" / "production" / "usd" / rel
            if not source.is_file():
                print(f"{name}: skipped, {source} is absent (python3 tools/mantis_usd_scenes.py fetches it)")
                continue
            out = work / name
            out.mkdir()
            env = dict(os.environ, AZTEK_USD_REPORT=str(report), AZTEK_USD_NAME=name, AZTEK_USD_FILE=str(source),
                       AZTEK_USD_OUT=str(out))
            # One Aztek per scene, so each one's memory is its own.
            r = subprocess.run([str(app), "--batch", "--script", str(script)], env=env, capture_output=True, text=True,
                               timeout=3600)
            if r.returncode != 0:
                failed += 1
                tail = "\n".join((r.stdout + r.stderr).strip().splitlines()[-15:])
                print(f"{name}: FAILED (status {r.returncode})\n{tail}")
        if report.exists():
            for line in report.read_text().splitlines():
                row = json.loads(line)
                extra = ", ".join(f"{k} {v}" for k, v in row.items() if k not in ("scene", "step", "seconds", "rss", "peak"))
                print(f"{row['scene']}: {row['step']} in {row['seconds']} s, {row['rss']} MB resident, peak {row['peak']} MB"
                      + (f" ({extra})" if extra else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
