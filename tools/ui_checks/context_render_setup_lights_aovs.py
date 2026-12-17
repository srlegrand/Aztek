#!/usr/bin/env python3
"""Check the light and AOV collections of a render setup in the Lighting context under Xvfb (Lighting 6.1d3c2): the
unit scene `a_render_setup_with_light_and_aov_collections` opens outside its setup, both lights lit and both AOVs on;
its setup layer moonOnly's Make Current button, clicked (each button is clicked on the way until the layer is current),
puts the lamp out, tints the moon and turns the diffuse AOV off; lampOnly from MEL puts the moon out and leaves the
AOVs on; the default layer puts every value back. Then the moon's collection under moonOnly is turned off from Python
while current and undone, the AOV node is deleted while current and the deletion undone, the file is opened twice
more, and the scene cleared with the context up.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_render_setup_lights_aovs.py build/Aztek/AppRun [folder].
With a folder, the app at 1920x1080 on the left and the Context View filling 1920x1080 on the right are saved there as
`render_setup_lights_aovs_two_screens.png`, placed with xdotool."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
units = Path(__file__).resolve().parents[2] / "tests/unit_scenes"
with tempfile.TemporaryDirectory(prefix="aztek_context_render_setup_lights_") as directory:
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
SCENE = str(units / "lighting/a_render_setup_with_light_and_aov_collections.ma")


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
    return [cmds.editRenderLayerGlobals(q=True, crl=True), round(cmds.getAttr("lampShape.intensity"), 4),
            round(cmds.getAttr("moonShape.intensity"), 4), [round(v, 4) for v in cmds.getAttr("moonShape.color")[0]],
            bool(cmds.getAttr("aiAOV_diffuse.enabled")), bool(cmds.getAttr("aiAOV_specular.enabled"))]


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
            if cmds.editRenderLayerGlobals(q=True, crl=True) == "rs_moonOnly":
                break
        if cmds.editRenderLayerGlobals(q=True, crl=True) == "rs_moonOnly":
            break
    check["moon"] = state()
    cmds.editRenderLayerGlobals(crl="rs_moonOnly")
    settle(0.5)
    check["again"] = state()
    cmds.editRenderLayerGlobals(crl="rs_lampOnly")
    settle(0.5)
    check["lamp"] = state()
    cmds.editRenderLayerGlobals(crl="rs_moonOnly")
    settle(0.5)
    # Changed from Python while current: the moon's own collection off, then undone.
    import maya.app.renderSetup.model.renderSetup as renderSetup
    rs = renderSetup.instance()
    lights = rs.getRenderLayer("moonOnly").lightsCollectionInstance()
    tint = [c for c in lights.getCollections() if c.getSelector().getStaticSelection() == "moon"][0]
    tint.setSelfEnabled(False)
    settle(0.5)
    check["edited"] = state()
    cmds.undo()
    settle(0.5)
    check["undone"] = state()
    # The AOV node deleted while current, and the deletion undone.
    cmds.delete("aiAOV_diffuse")
    settle(0.5)
    check["deleted"] = cmds.objExists("aiAOV_diffuse")
    cmds.undo()
    settle(0.5)
    check["restored"] = state()
    cmds.select("mug")
    cmds.lookThru("shotCam")
    two_screens("render_setup_lights_aovs_two_screens")
    cmds.lookThru("persp")
    cmds.select(cl=True)
    cmds.editRenderLayerGlobals(crl="defaultRenderLayer")
    settle(0.5)
    check["outside"] = state()
    # The wrong way: opened again twice over in the layer, and a new scene with the context up.
    for _ in range(2):
        cmds.file(SCENE, o=True, f=True)
        settle(1.0)
        cmds.editRenderLayerGlobals(crl="rs_moonOnly")
        check["reopened"].append(state())
    cmds.file(new=True, force=True)
    settle(1.0)
    check["empty"] = cmds.ls(type=["lightsCollection", "aovCollection", "aovChildCollection"]) or []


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
    assert out == ["defaultRenderLayer", 2.2, 0.6, [0.75, 0.8, 1.0], True, True], "opened outside the layers: %r" % got
    moon = ["rs_moonOnly", 0.0, 0.6, [0.55, 0.65, 1.0], False, True]
    assert got["buttons"] >= 1, "a Make Current button on moonOnly: %r" % got
    assert got["moon"] == moon, "moonOnly from its button: %r" % got
    assert got["again"] == moon, "made current again: %r" % got
    assert got["lamp"] == ["rs_lampOnly", 2.2, 0.0, [0.75, 0.8, 1.0], True, True], "lampOnly: %r" % got
    assert got["edited"] == ["rs_moonOnly", 0.0, 0.6, [0.75, 0.8, 1.0], False, True], "the moon's collection off: %r" % got
    assert got["undone"] == moon, "undone: %r" % got
    assert got["deleted"] is False, "the AOV node deleted: %r" % got
    assert got["restored"] == moon, "the deletion undone: %r" % got
    assert got["outside"] == out, "the values outside the layers back: %r" % got
    assert all(r == moon for r in got["reopened"]), "opened again: %r" % got
    assert got["empty"] == [], "a new scene holds no light or AOV collection: %r" % got
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or l.startswith("# Error")]
    assert not errors, "error lines: %s" % errors
print("Light and AOV collections in the Lighting context passed.")
