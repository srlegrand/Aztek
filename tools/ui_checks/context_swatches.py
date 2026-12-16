#!/usr/bin/env python3
"""The Materials context's swatches under Xvfb: they are drawn by Harold in the background while the view stays free
to use, and the wrong ways do not end the program. Opens `swatches_of_every_kind` in the Context View and measures the
longest the interface is held while its swatches are drawn, then, while swatches are being drawn: changes a colour
over and over, deletes a material, opens a new scene, goes to another context and back, opens the unit scene of
missing images, and closes the Context View. It fails when the program falls, the interface is held for more than a
second at a time, or a line of the Script Editor is an error.
Usage: xvfb-run -a -s "-screen 0 1920x1080x24" context_swatches.py build/Aztek/AppRun [picture.png]"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
picture = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
units = Path(__file__).resolve().parents[2] / "tests/unit_scenes/materials"

with tempfile.TemporaryDirectory(prefix="aztek_context_swatches_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import time
from pathlib import Path
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
units = Path(os.environ["AZTEK_SWATCH_UNITS"])
keep = os.environ.get("AZTEK_SWATCH_PICTURE")
check = {}


def settle(seconds):
    # The longest one turn of the event loop took: what the user waits for at most while swatches are drawn.
    longest = 0.0
    end = time.time() + seconds
    while time.time() < end:
        t = time.time()
        QApplication.processEvents()
        longest = max(longest, time.time() - t)
        time.sleep(0.01)
    return longest


def run():
    window.showMaximized()
    settle(1.0)
    cmds.file(str(units / "swatches_of_every_kind.ma"), o=True, f=True)
    cmds.ContextView()
    cmds.contextView(context="materials")
    held = {"first": settle(25.0)}
    if keep:
        QApplication.primaryScreen().grabWindow(0).save(keep)
    # A colour changed over and over: each change is a new picture, the old ones are let go.
    for k in range(6):
        cmds.setAttr("lambertSwatch.color", 0.1 * k, 0.9 - 0.1 * k, 0.3, type="double3")
        held["colour %d" % k] = settle(0.15)
    # A material deleted while it is drawn.
    cmds.setAttr("blinnSwatch.color", 0.2, 0.3, 0.9, type="double3")
    held["before delete"] = settle(0.05)
    cmds.delete("blinnSwatch")
    held["delete"] = settle(2.0)
    # Undo brings it back, and its swatch with it.
    cmds.undo()
    held["undo"] = settle(3.0)
    # Another context and back while swatches are drawn.
    cmds.setAttr("phongSwatch.color", 0.9, 0.9, 0.2, type="double3")
    cmds.contextView(context="lighting")
    held["away"] = settle(0.5)
    cmds.contextView(context="materials")
    held["back"] = settle(2.0)
    # A new scene while swatches are drawn: the pictures of the old scene's nodes are let go.
    cmds.setAttr("lambertSwatch.color", 0.5, 0.1, 0.9, type="double3")
    settle(0.05)
    cmds.file(new=True, force=True)
    held["new scene"] = settle(2.0)
    check["after new"] = cmds.contextView(nodes=True, context="materials")
    # File textures with nothing to read.
    cmds.file(str(units / "swatches_of_missing_images.ma"), o=True, f=True)
    held["missing"] = settle(8.0)
    # The same scene again at once, twice.
    for k in range(2):
        cmds.file(str(units / "swatches_of_every_kind.ma"), o=True, f=True)
        held["again %d" % k] = settle(0.3)
    # The view closed while swatches are drawn.
    for w in QApplication.topLevelWidgets():
        if w.isVisible() and w.findChildren(QWidget, "contextCanvas") and w is not window:
            w.close()
    held["closed"] = settle(3.0)
    check["held"] = held
    check["alive"] = True


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_SWATCH_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_SWATCH_PROBE=str(result), AZTEK_SWATCH_UNITS=str(units), AZTEK_ECHO="1")
    if picture:
        env["AZTEK_SWATCH_PICTURE"] = str(picture)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=600, stderr=subprocess.PIPE, text=True)
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or "Traceback" in l or "panicked" in l]
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\\n%s" % (done.returncode, done.stderr[-2000:])}
    print(json.dumps(got, indent=1))
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got
    assert got["after new"] == ["lambert1", "initialShadingGroup"] or sorted(got["after new"]) == ["initialShadingGroup", "lambert1"], got["after new"]
    slow = {k: v for k, v in got["held"].items() if v > 1.0}
    assert not slow, "the interface was held for more than a second: %r" % slow
    assert not errors, "errors:\\n" + "\\n".join(errors)
    print("Swatches passed: held at most %.2f s." % max(got["held"].values()))
