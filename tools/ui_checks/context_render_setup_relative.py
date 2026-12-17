#!/usr/bin/env python3
"""Check relative overrides of a render setup in the Lighting context under Xvfb (Lighting 6.1d3c1): the unit scene
`a_render_setup_that_dims_and_tints` opens outside its setup; its setup layer lateNight's Make Current button, clicked
(each button is clicked on the way until the layer is current), scales the key down to a third, the fill to a half plus
0.05, the candle flames' colour by (1, 0.75, 0.5) and the picture's height to a half, each from the value outside the
layer; made current again from MEL it does not scale twice; the default layer puts every value back. Then a multiply is
changed from Python while the layer is current, undone, the file opened twice more, and the scene cleared with the
context up.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_render_setup_relative.py build/Aztek/AppRun [folder for pictures].
With a folder, the app at 1920x1080 on the left and the Context View filling 1920x1080 on the right are saved there as
`render_setup_relative_two_screens.png`, placed with xdotool."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
units = Path(__file__).resolve().parents[2] / "tests/unit_scenes"
with tempfile.TemporaryDirectory(prefix="aztek_context_render_setup_rel_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QEvent, QPointF, Qt
from PySide6.QtGui import QImage, QMouseEvent
from PySide6.QtWidgets import QApplication, QDockWidget, QWidget
from maya import cmds

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
units = Path(os.environ["AZTEK_CONTEXT_UNITS"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
BUTTON = (232, 200, 110)
SCENE = str(units / "lighting/a_render_setup_that_dims_and_tints.ma")


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def buttons():
    image = canvas().grab().toImage().convertToFormat(QImage.Format_RGB888)
    data, line, want = bytes(image.constBits()), image.bytesPerLine(), bytes(BUTTON)
    runs = []
    for y in range(image.height()):
        row = data[y * line:y * line + image.width() * 3]
        x = 0
        while x < image.width():
            if row[x * 3:x * 3 + 3] == want:
                start = x
                while x < image.width() and row[x * 3:x * 3 + 3] == want:
                    x += 1
                runs.append((y, start, x - 1))
            else:
                x += 1
    boxes = []
    for y, a, b in runs:
        for box in boxes:
            if a <= box[2] + 4 and b >= box[0] - 4 and box[1] - 2 <= y <= box[3] + 2:
                box[0], box[1], box[2], box[3] = min(box[0], a), min(box[1], y), max(box[2], b), max(box[3], y)
                break
        else:
            boxes.append([a, y, b, y])
    ratio = image.width() / max(1, canvas().width())
    found = [tuple(v / ratio for v in box) for box in boxes if box[2] - box[0] > 12 and box[3] - box[1] > 6]
    return sorted(found, key=lambda b: (round(b[1] / 10), b[0]))


def click(at):
    where = QPointF(at[0], at[1])
    for kind, button, held in [(QEvent.MouseButtonPress, Qt.LeftButton, Qt.LeftButton), (QEvent.MouseButtonRelease, Qt.LeftButton, Qt.NoButton)]:
        QApplication.sendEvent(canvas(), QMouseEvent(kind, where, canvas().mapToGlobal(where), button, held, Qt.NoModifier))
    settle(0.8)


def state():
    return [cmds.editRenderLayerGlobals(q=True, crl=True), round(cmds.getAttr("keyShape.intensity"), 4),
            round(cmds.getAttr("fillShape.intensity"), 4), [round(v, 4) for v in cmds.getAttr("flameBShape.color")[0]],
            cmds.getAttr("defaultResolution.height")]


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def two_screens(name):
    if not keep:
        return
    dock = next(d for d in window.findChildren(QDockWidget) if d.windowTitle() == "Context View")
    for widget, x in [(window, 0), (dock, 1920)]:
        xdotool("windowmove", int(widget.winId()), x, 0)
        xdotool("windowsize", int(widget.winId()), 1920, 1080)
    settle(3.0)
    subprocess.run(["import", "-window", "root", str(Path(keep) / (name + ".png"))], check=True)


check = {"reopened": []}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    cmds.file(SCENE, o=True, f=True)
    cmds.select(cl=True)
    cmds.contextView(context="lighting")
    settle(1.5)
    check["opened"] = state()
    check["buttons"] = len(buttons())
    for _ in range(8):
        for b in buttons():
            click(((b[0] + b[2]) / 2, (b[1] + b[3]) / 2))
            if cmds.editRenderLayerGlobals(q=True, crl=True) == "rs_lateNight":
                break
        if cmds.editRenderLayerGlobals(q=True, crl=True) == "rs_lateNight":
            break
    check["late"] = state()
    cmds.editRenderLayerGlobals(crl="rs_lateNight")
    settle(0.5)
    check["again"] = state()
    # Changed from Python while current: worked out from the values outside again; undone.
    import maya.app.renderSetup.model.renderSetup as renderSetup
    rs = renderSetup.instance()
    key = rs.getRenderLayer("lateNight").getCollectionByName("keyLight").getOverrides()[0]
    key.setMultiplyVal(0.5)
    settle(0.5)
    check["edited"] = state()
    cmds.undo()
    settle(0.5)
    check["undone"] = state()
    cmds.select("candleA")
    two_screens("render_setup_relative_two_screens")
    cmds.select(cl=True)
    cmds.editRenderLayerGlobals(crl="defaultRenderLayer")
    settle(0.5)
    check["outside"] = state()
    # The wrong way: opened again twice over in the layer, and a new scene with the context up.
    for _ in range(2):
        cmds.file(SCENE, o=True, f=True)
        settle(1.0)
        cmds.editRenderLayerGlobals(crl="rs_lateNight")
        check["reopened"].append(state())
    cmds.file(new=True, force=True)
    settle(1.0)
    check["empty"] = cmds.ls(type="relOverride") or []


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_CONTEXT_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_UNITS=str(units), AZTEK_ECHO="1")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=600, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]
    print(json.dumps(got, indent=1))
    out = got["opened"]
    assert out[0] == "defaultRenderLayer" and out[1] == 1.6 and out[2] == 0.5, "opened outside the layers: %r" % got
    late = ["rs_lateNight", 0.528, 0.3, [1.0, 0.525, 0.175], round(out[4] * 0.5)]
    assert got["buttons"] >= 1, "a Make Current button on lateNight: %r" % got
    assert got["late"] == late, "lateNight from its button: %r" % got
    assert got["again"] == late, "made current again, not scaled twice: %r" % got
    assert got["edited"][1] == 0.8, "the key's multiply set to 0.5 while current: %r" % got
    assert got["undone"] == late, "undone: %r" % got
    assert got["outside"] == out, "the values outside the layers back: %r" % got
    assert all(r == late for r in got["reopened"]), "opened again: %r" % got
    assert got["empty"] == [], "a new scene holds no relative override: %r" % got
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or l.startswith("# Error")]
    assert not errors, "error lines: %s" % errors
print("Relative overrides in the Lighting context passed.")
