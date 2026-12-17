#!/usr/bin/env python3
"""What the view draws over Harold's picture (Mantis, plan item 7.1b), under Xvfb. The views start with Harold in their
Renderer menu (AZTEK_VIEW_RENDERER=harold) and the unit scene `tests/unit_scenes/viewport/selection_over_harold.ma` is
opened through shotCam. Pictures are taken of the finished render with nothing selected, with the red ball selected
(its wire must show over the picture, in the selection's colour), with the green box's front and top faces selected in
face mode (their tint must show), and with the grid turned off (the grid must have shown round the floor and not through
the ball). The wrong way after that: every face of every mesh selected at once, the selection changed ten times in a
row while it renders, component mode with the grid off and on, wireframe on shaded, a new scene with components
selected. It fails when one of those is not seen, the Script Editor gets a line from Harold in the view, or Aztek is
gone.
Usage: xvfb-run -a -s "-screen 0 1920x1080x24" harold_selection_over_picture.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
root = Path(__file__).resolve().parents[2]
scene = root / "tests/unit_scenes/viewport/selection_over_harold.ma"

with tempfile.TemporaryDirectory(prefix="aztek_harold_over_") as directory:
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
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
keep = os.environ.get("AZTEK_HO_PICTURES")
work = Path(os.environ["AZTEK_HO_WORK"])
check = {}


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def viewport():
    found = [w for w in window.findChildren(QWidget) if w.metaObject().className() == "az::ViewportWidget" and w.isVisible()]
    return max(found, key=lambda w: w.width() * w.height())


def grab(name, wait):
    # The viewport draws outside Qt's own painting, so the screen is taken, not the widget.
    settle(wait)
    path = (Path(keep) if keep and name.startswith("mantis-") else work) / name
    g = window.frameGeometry()
    subprocess.run(["import", "-window", "root", "-crop", "%dx%d+%d+%d" % (g.width(), g.height(), g.x(), g.y()), str(path)], check=True)
    return QImage(str(path))


def box_on_screen(obj, cam, grow=0.0):
    # The object's box in the image, in pixels, through the camera looked through: the eight corners projected.
    b = cmds.exactWorldBoundingBox(obj)
    m = cmds.xform(cam, query=True, worldSpace=True, matrix=True)
    eye, right, up, back = m[12:15], m[0:3], m[4:7], m[8:11]
    fov = cmds.camera(cam, query=True, horizontalFieldOfView=True)
    v = viewport()
    tx = math.tan(math.radians(fov) / 2)
    ty = tx / (v.width() / v.height())
    at = v.mapToGlobal(QPoint(0, 0))
    g = window.frameGeometry()
    xs, ys = [], []
    for cx in (b[0], b[3]):
        for cy in (b[1], b[4]):
            for cz in (b[2], b[5]):
                d = [cx - eye[0], cy - eye[1], cz - eye[2]]
                z = -sum(d[i] * back[i] for i in range(3))
                sx = sum(d[i] * right[i] for i in range(3)) / (z * tx)
                sy = sum(d[i] * up[i] for i in range(3)) / (z * ty)
                xs.append((sx + 1) / 2 * v.width() + at.x() - g.x())
                ys.append((1 - sy) / 2 * v.height() + at.y() - g.y())
    w, h = max(xs) - min(xs), max(ys) - min(ys)
    return (int(min(xs) + w * grow), int(min(ys) + h * grow), int(max(xs) - w * grow), int(max(ys) - h * grow))


def count(img, box, test, step=2):
    x0, y0, x1, y1 = box
    n = 0
    for y in range(max(y0, 0), min(y1, img.height()), step):
        for x in range(max(x0, 0), min(x1, img.width()), step):
            c = img.pixelColor(x, y)
            if test(c.red(), c.green(), c.blue()):
                n += 1
    return n


def differ(a, b, box, step=2, by=24):
    x0, y0, x1, y1 = box
    n = 0
    for y in range(max(y0, 0), min(y1, a.height(), b.height()), step):
        for x in range(max(x0, 0), min(x1, a.width(), b.width()), step):
            p, q = a.pixelColor(x, y), b.pixelColor(x, y)
            if max(abs(p.red() - q.red()), abs(p.green() - q.green()), abs(p.blue() - q.blue())) > by:
                n += 1
    return n


def redder(a, b, box, step=2, by=40):
    # Pixels whose red went up by more than `by` from a to b: an orange tint laid over a blue surface.
    x0, y0, x1, y1 = box
    n = 0
    for y in range(max(y0, 0), min(y1, a.height(), b.height()), step):
        for x in range(max(x0, 0), min(x1, a.width(), b.width()), step):
            if b.pixelColor(x, y).red() - a.pixelColor(x, y).red() > by:
                n += 1
    return n


def run():
    window.showMaximized()
    settle(1.0)
    cmds.file(os.environ["AZTEK_HO_SCENE"], open=True, force=True)
    cmds.lookThru("shotCam")
    cmds.select(clear=True)
    mel.eval("grid -toggle 1")
    plain = grab("plain.png", 25.0)
    ball = box_on_screen("ball", "shotCam", 0.2)
    box = box_on_screen("box", "shotCam", 0.1)
    floor = box_on_screen("floor", "shotCam")
    v = viewport()
    at = v.mapToGlobal(QPoint(0, 0))
    g = window.frameGeometry()
    vx, vy = at.x() - g.x(), at.y() - g.y()
    # The view below and beside the floor, where only the grid and Harold's background are.
    beside = (vx + 4, max(floor[3] + 4, vy + v.height() * 3 // 4), vx + v.width() - 4, vy + v.height() - 4)
    check["boxes"] = {"ball": ball, "box": box, "floor": floor, "beside": beside}

    # The selected ball's wire: pixels much greener than the red ball and the picture round it.
    greenish = lambda r, gg, b: gg > 150 and gg > r + 60
    cmds.select("ball", replace=True)
    wired = grab("mantis-harold-selection-over-picture.png", 12.0)
    check["ball_wire_before"] = count(plain, ball, greenish)
    check["ball_wire_after"] = count(wired, ball, greenish)

    # The box's front and top faces selected in face mode: their orange tint over the green box.
    cmds.select(clear=True)
    mel.eval("selectMode -component; selectType -facet true")
    cmds.select("box.f[0:1]", replace=True)
    tinted = grab("mantis-harold-faces-over-picture.png", 12.0)
    check["box_tint"] = redder(plain, tinted, box)
    check["box_pixels"] = (box[2] - box[0]) * (box[3] - box[1]) // 4
    mel.eval("selectMode -object")
    cmds.select(clear=True)

    # The grid: off, the area beside the floor changes and the ball does not.
    mel.eval("grid -toggle 0")
    gridless = grab("gridless.png", 12.0)
    mel.eval("grid -toggle 1")
    check["grid_beside"] = differ(plain, gridless, beside)
    check["grid_on_ball"] = differ(plain, gridless, ball)
    check["ball_pixels"] = (ball[2] - ball[0]) * (ball[3] - ball[1]) // 4

    # The wrong way.
    mel.eval("selectMode -component; selectType -facet true")
    cmds.select([m + ".f[*]" for m in ("ball", "box", "cone", "floor")], replace=True)
    settle(3.0)
    for k in range(10):
        cmds.select(["ball.f[%d]" % k, "box.vtx[%d]" % (k % 8)], replace=True)
        settle(0.2)
    mel.eval("grid -toggle 0")
    settle(1.0)
    mel.eval("grid -toggle 1")
    settle(1.0)
    mel.eval("selectMode -object")
    cmds.select("ball", "box", replace=True)
    for panel in cmds.getPanel(type="modelPanel") or []:
        cmds.modelEditor(panel, edit=True, wireframeOnShaded=True)
    settle(3.0)
    for panel in cmds.getPanel(type="modelPanel") or []:
        cmds.modelEditor(panel, edit=True, wireframeOnShaded=False)
    mel.eval("selectMode -component; selectType -vertex true")
    cmds.select("ball.vtx[0:20]", replace=True)
    settle(1.0)
    cmds.file(new=True, force=True)
    settle(3.0)
    mel.eval("selectMode -object")
    check["alive"] = True


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_HO_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_HO_PROBE=str(result), AZTEK_HO_SCENE=str(scene), AZTEK_HO_WORK=str(work), AZTEK_ECHO="1",
               AZTEK_VIEW_RENDERER="harold")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_HO_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=1200, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\n%s" % (done.returncode, done.stderr[-2000:])}
    said = [line for line in done.stderr.splitlines() if "Harold in the view" in line]
    print(json.dumps(got, indent=1))
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got
    assert not said, "the Script Editor got: %s" % said[:5]
    assert got["ball_wire_after"] > max(40, 4 * got["ball_wire_before"]), "the selected ball's wire is not over the picture"
    assert got["box_tint"] > max(40, got["box_pixels"] // 10), "the box's selected faces are not tinted over the picture"
    assert got["grid_beside"] > 30, "the grid does not show beside the floor over the picture"
    assert got["grid_on_ball"] < max(4, got["ball_pixels"] // 200), "the grid shows through the ball"
    print("The selection and the grid over Harold's picture passed.")
