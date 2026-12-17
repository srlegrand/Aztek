#!/usr/bin/env python3
"""Check a file holding the reference's render setup in the Lighting context under Xvfb: its setup layers (beauty,
shadow) stand as nodes with their collections and overrides under them, and drive the render layers rs_beauty and
rs_shadow, worked out from the collections when the file was read; each setup layer's Make Current button, clicked,
makes its layer current with the values the setup's overrides give; the default layer's puts every value back; the
collections' Select What It Picks buttons are clicked on the way. Then the file is opened twice more and the scene is cleared while the context
is up. The scene is the unit scene `a_render_setup_of_two_layers`.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_render_setup.py build/Aztek/AppRun [folder for pictures].
With a folder, the app at 1920x1080 on the left and the Context View filling 1920x1080 on the right are saved there as
`render_setup_two_screens.png`, placed with xdotool."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
units = Path(__file__).resolve().parents[2] / "tests/unit_scenes"
with tempfile.TemporaryDirectory(prefix="aztek_context_render_setup_") as directory:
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
SCENE = str(units / "lighting/a_render_setup_of_two_layers.ma")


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
    return [cmds.editRenderLayerGlobals(q=True, crl=True), cmds.getAttr("keyShape.intensity"),
            cmds.getAttr("ballShape.castsShadows"), cmds.getAttr("defaultResolution.width")]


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


check = {"visited": {}, "reopened": []}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    cmds.file(SCENE, o=True, f=True)
    cmds.select(cl=True)
    cmds.contextView(context="lighting")
    settle(1.5)
    check["opened"] = state()
    check["members"] = {l: sorted(cmds.editRenderLayerMembers(l, q=True) or []) for l in ["rs_beauty", "rs_shadow"]}
    found = buttons()
    check["buttons"] = len(found)
    # Each layer's button in turn, found again after each click, until each layer has been current.
    for _ in range(8):
        for b in buttons():
            click(((b[0] + b[2]) / 2, (b[1] + b[3]) / 2))
            now = state()
            check["visited"][now[0]] = now
        if {"rs_beauty", "rs_shadow", "defaultRenderLayer"} <= set(check["visited"]):
            break
    # Into rs_beauty for the picture, from the default layer, so the last click is a switch and undo takes it back.
    cmds.editRenderLayerGlobals(crl="defaultRenderLayer")
    settle(0.8)
    for _ in range(6):
        if cmds.editRenderLayerGlobals(q=True, crl=True) == "rs_beauty":
            break
        for b in buttons():
            click(((b[0] + b[2]) / 2, (b[1] + b[3]) / 2))
            if cmds.editRenderLayerGlobals(q=True, crl=True) == "rs_beauty":
                break
    check["beauty"] = state()
    # Undo takes the last switch back, redo makes it again.
    cmds.undo()
    settle(0.5)
    check["undone"] = state()[0]
    cmds.redo()
    settle(0.5)
    check["redone"] = state()
    cmds.select("ball")
    two_screens("render_setup_two_screens")
    cmds.select(cl=True)
    # The wrong way: opened again twice over, and a new scene with the context up.
    for _ in range(2):
        cmds.file(SCENE, o=True, f=True)
        settle(1.0)
        cmds.editRenderLayerGlobals(crl="rs_shadow")
        check["reopened"].append(state())
    cmds.file(new=True, force=True)
    settle(1.0)
    check["empty"] = cmds.ls(type="renderSetupLayer") or []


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
    assert got["opened"][0] == "defaultRenderLayer" and got["opened"][1] == 120.0, "opened outside the layers: %r" % got
    assert got["members"]["rs_beauty"] == ["ball", "ballShape", "box", "boxShape", "keyShape"], "rs_beauty's members: %r" % got
    assert got["members"]["rs_shadow"] == ["floor"], "rs_shadow's members: %r" % got
    assert got["buttons"] >= 2, "a Make Current button on each layer not current: %r" % got
    v = got["visited"]
    assert v["rs_beauty"][1:3] == [400.0, False], "rs_beauty's overrides: %r" % got
    assert v["rs_shadow"][1:] == [120.0, True, 320], "rs_shadow's overrides: %r" % got
    assert v["defaultRenderLayer"][1:3] == [120.0, True], "the values outside the layers: %r" % got
    assert got["beauty"][0] == "rs_beauty", "into rs_beauty from its button: %r" % got
    assert got["undone"] != "rs_beauty", "undo takes the switch back: %r" % got
    assert got["redone"][:3] == ["rs_beauty", 400.0, False], "redo makes it again: %r" % got
    assert all(r[0] == "rs_shadow" and r[3] == 320 for r in got["reopened"]), "opened again: %r" % got
    assert got["empty"] == [], "a new scene holds no render setup: %r" % got
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or l.startswith("# Error")]
    assert not errors, "error lines: %s" % errors
print("A render setup in the Lighting context passed.")
