#!/usr/bin/env python3
"""Check render layers in the Lighting context under Xvfb: each layer stands as a node with a button, a click on a
layer's Make Current button makes it current (the view and the values change with it), and its overrides stand as
nodes of their own. The scene is `three_layers_and_their_overrides`, saved in `statueAlone`.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_layers.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
units = Path(__file__).resolve().parents[2] / "tests/unit_scenes"
with tempfile.TemporaryDirectory(prefix="aztek_context_layers_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import time
from pathlib import Path
from PySide6.QtCore import QEvent, QPointF, Qt
from PySide6.QtGui import QImage, QMouseEvent
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
units = Path(os.environ["AZTEK_CONTEXT_UNITS"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
BUTTON = (232, 200, 110)


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def picture(name=None):
    image = canvas().grab().toImage()
    if keep and name:
        image.save(str(Path(keep) / (name + ".png")))
    return image


def buttons(image):
    # Each button as (left, top, right, bottom) in the canvas's own units: the patches of the button's colour.
    image = image.convertToFormat(QImage.Format_RGB888)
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


def mouse(kind, at, button, held):
    where = QPointF(at[0], at[1])
    QApplication.sendEvent(canvas(), QMouseEvent(kind, where, canvas().mapToGlobal(where), button, held, Qt.NoModifier))


def click(at):
    mouse(QEvent.MouseButtonPress, at, Qt.LeftButton, Qt.LeftButton)
    mouse(QEvent.MouseButtonRelease, at, Qt.LeftButton, Qt.NoButton)
    settle(0.8)


check = {"visited": [], "intensity": {}}


def state():
    layer = cmds.editRenderLayerGlobals(q=True, crl=True)
    return layer, cmds.getAttr("keyShape.intensity"), cmds.getAttr("fillShape.intensity")


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    cmds.file(str(units / "lighting/three_layers_and_their_overrides.ma"), o=True, f=True)
    cmds.select(cl=True)
    cmds.contextView(context="lighting")
    settle(1.5)
    check["opened"] = state()
    found = buttons(picture("layers_opened"))
    check["buttons"] = len(found)
    # Each button in turn, found again after each click since a layer's buttons change when it is made current.
    for k in range(len(found)):
        now = buttons(picture())
        if k >= len(now):
            break
        b = now[k]
        click(((b[0] + b[2]) / 2, (b[1] + b[3]) / 2))
        layer, key, fill = state()
        check["visited"].append(layer)
        check["intensity"][layer] = [key, fill]
    # Back into the layer the scene was saved in, from its own button.
    for _ in range(6):
        if cmds.editRenderLayerGlobals(q=True, crl=True) == "statueAlone":
            break
        now = buttons(picture())
        for b in now:
            click(((b[0] + b[2]) / 2, (b[1] + b[3]) / 2))
            if cmds.editRenderLayerGlobals(q=True, crl=True) == "statueAlone":
                break
    check["back"] = state()
    picture("layers_back")
    # Undo takes the last switch back, one step.
    cmds.undo()
    settle(0.5)
    check["undone"] = state()
    cmds.redo()
    settle(0.5)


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
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=300, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]
    print(json.dumps(got, indent=1))
    assert got["opened"] == ["statueAlone", 320.0, 0.3], "opened in the layer it was saved in: %r" % got
    assert got["buttons"] == 4, "a button on each of the four layers: %r" % got
    assert {"defaultRenderLayer", "noFill", "fence"} <= set(got["visited"]), "each Make Current made its layer current: %r" % got
    assert got["intensity"]["defaultRenderLayer"] == [200.0, 0.3], "the values outside any layer: %r" % got
    assert got["intensity"]["noFill"] == [200.0, 0.0], "noFill's own value: %r" % got
    assert got["back"][0] == "statueAlone" and got["back"][1] == 320.0, "back in statueAlone from its button: %r" % got
    assert got["undone"][0] != "statueAlone", "undo takes the switch back: %r" % got
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or l.startswith("# Error")]
    assert not errors, "error lines: %s" % errors
print("Render layers in the Lighting context passed.")
