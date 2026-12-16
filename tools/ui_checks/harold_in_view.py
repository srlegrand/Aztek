#!/usr/bin/env python3
"""Harold in the viewport (Mantis, plan item 7a), under Xvfb with xdotool. The views start with Harold in their
Renderer menu (AZTEK_VIEW_RENDERER=harold), `a_still_life` is opened, and the view is left to refine. Then the teapot
is selected with the Move tool, so its manipulator is drawn over the picture, and an apple is clicked in the view,
which must select it. The wrong way after that: the teapot moved ten times in a row while it renders, the frame
changed, the window made smaller and larger, a new scene while it renders and the example opened again, F over the
view. It fails when the view shows a flat colour where the render should be, the click selects nothing, the Script
Editor gets a line from Harold in the view, or Aztek is gone.
Usage: xvfb-run -a -s "-screen 0 1920x1080x24" harold_in_view.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
root = Path(__file__).resolve().parents[2]
example = root / "examples/mantis/lighting/a_still_life.ma"

with tempfile.TemporaryDirectory(prefix="aztek_harold_view_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import math
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
keep = os.environ.get("AZTEK_HV_PICTURES")
work = Path(os.environ["AZTEK_HV_WORK"])
check = {}


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def viewport():
    found = [w for w in window.findChildren(QWidget) if w.metaObject().className() == "az::ViewportWidget" and w.isVisible()]
    return max(found, key=lambda w: w.width() * w.height())


def grab(path):
    # The viewport draws outside Qt's own painting, so the screen is taken, not the widget.
    g = window.frameGeometry()
    subprocess.run(["import", "-window", "root", "-crop", "%dx%d+%d+%d" % (g.width(), g.height(), g.x(), g.y()), str(path)], check=True)


def spread(path):
    # How much the view's middle varies: a flat colour (no picture) is near 0.
    from PySide6.QtGui import QImage
    v = viewport()
    at = v.mapToGlobal(QPoint(0, 0))
    g = window.frameGeometry()
    img = QImage(str(path))
    x0, y0 = at.x() - g.x() + v.width() // 4, at.y() - g.y() + v.height() // 4
    values = []
    for y in range(y0, y0 + v.height() // 2, 4):
        for x in range(x0, x0 + v.width() // 2, 4):
            c = img.pixelColor(x, y)
            values.append((c.red() + c.green() + c.blue()) / 765.0)
    mean = sum(values) / max(len(values), 1)
    return (sum((x - mean) ** 2 for x in values) / max(len(values), 1)) ** 0.5


def picture(name, wait):
    settle(wait)
    path = (Path(keep) if keep else work) / name
    grab(path)
    return spread(path)


def on_screen(obj, cam):
    # Where the middle of an object's box falls in the view, in screen pixels, through the camera looked through.
    box = cmds.exactWorldBoundingBox(obj)
    p = [(box[i] + box[i + 3]) / 2 for i in range(3)]
    m = cmds.xform(cam, query=True, worldSpace=True, matrix=True)
    eye, right, up, back = m[12:15], m[0:3], m[4:7], m[8:11]
    fov = cmds.camera(cam, query=True, horizontalFieldOfView=True)
    v = viewport()
    tx = math.tan(math.radians(fov) / 2)
    ty = tx / (v.width() / v.height())
    d = [p[i] - eye[i] for i in range(3)]
    z = -sum(d[i] * back[i] for i in range(3))
    sx = sum(d[i] * right[i] for i in range(3)) / (z * tx)
    sy = sum(d[i] * up[i] for i in range(3)) / (z * ty)
    return v.mapToGlobal(QPoint(int((sx + 1) / 2 * v.width()), int((1 - sy) / 2 * v.height())))


def run():
    window.showMaximized()
    settle(1.0)
    cmds.file(os.environ["AZTEK_HV_EXAMPLE"], open=True, force=True)
    cam = "shotCam" if cmds.objExists("shotCam") else "persp"
    cmds.lookThru(cam)
    cmds.select(clear=True)
    check["first"] = picture("mantis-harold-in-the-view.png", 90.0)

    meshes = [cmds.listRelatives(s, parent=True)[0] for s in cmds.ls(type="mesh")]
    teapot = next((t for t in meshes if "teapot" in t.lower() or "body" in t.lower()), meshes[0])
    cmds.select(teapot, replace=True)
    mel.eval("MoveTool")
    check["manip"] = picture("mantis-harold-in-the-view-move.png", 45.0)

    # A click in the view still selects: an apple, picked where its middle falls.
    apple = next((t for t in meshes if "apple" in t.lower()), None)
    if apple:
        cmds.select(clear=True)
        mel.eval("SelectTool")
        settle(1.0)
        at = on_screen(apple, cam)
        xdotool("mousemove", at.x(), at.y())
        settle(0.5)
        xdotool("click", 1)
        settle(2.0)
        check["clicked"] = cmds.ls(selection=True) or []
        check["apple"] = apple

    # The wrong way.
    cmds.select(teapot, replace=True)
    for k in range(10):
        cmds.move(0.02, 0, 0, teapot, relative=True)
        settle(0.1)
    for frame in (5, 30, 1):
        cmds.currentTime(frame)
        settle(0.3)
    g = window.geometry()
    window.showNormal()
    window.resize(700, 500)
    settle(2.0)
    window.resize(1500, 900)
    settle(2.0)
    window.showMaximized()
    settle(1.0)
    v = viewport()
    at = v.mapToGlobal(QPoint(v.width() // 2, v.height() // 2))
    xdotool("mousemove", at.x(), at.y())
    xdotool("key", "f")
    settle(2.0)
    cmds.file(new=True, force=True)
    settle(3.0)
    cmds.file(os.environ["AZTEK_HV_EXAMPLE"], open=True, force=True)
    settle(5.0)
    check["alive"] = True


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_HV_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_HV_PROBE=str(result), AZTEK_HV_EXAMPLE=str(example), AZTEK_HV_WORK=str(work), AZTEK_ECHO="1",
               AZTEK_VIEW_RENDERER="harold")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_HV_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=1200, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\n%s" % (done.returncode, done.stderr[-2000:])}
    said = [line for line in done.stderr.splitlines() if "Harold in the view" in line]
    print(json.dumps(got, indent=1))
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got
    assert not said, "the Script Editor got: %s" % said[:5]
    assert got["first"] > 0.02, "the view's middle is a flat colour (%.4f): no picture" % got["first"]
    assert got["manip"] > 0.02, "a flat colour with the manipulator (%.4f)" % got["manip"]
    if "apple" in got:
        assert got["clicked"], "a click on %s in the view selected nothing" % got["apple"]
    print("Harold in the view passed.")
