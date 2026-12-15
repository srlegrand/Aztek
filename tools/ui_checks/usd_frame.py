#!/usr/bin/env python3
"""A USD stage framed in the viewport, under Xvfb with xdotool. The stage is a proxy shape on the Open Chess Set that
tools/mantis_usd_scenes.py fetches (it is skipped when absent) and a cube is set far off. With the camera thrown away,
F pressed over the viewport with the stage selected frames the board, A frames the board and the cube, and View Fit
frames them as well; the stage's box (exactWorldBoundingBox and boundingBoxMin/Max) is the board's size. A stage on a
file that is not there is then selected and F pressed: nothing moves, nothing ends, and the camera stays finite.
It fails when a frame leaves the box out of the view or far from its middle, a box is empty, or Aztek is gone.
Usage: xvfb-run -a -s "-screen 0 1920x1080x24" usd_frame.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
root = Path(__file__).resolve().parents[2]
chess = root / "tests/production/usd/OpenChessSet/chess_set.usda"
if not chess.is_file():
    print("skipped: %s is absent (python3 tools/mantis_usd_scenes.py fetches it)" % chess)
    sys.exit(0)

with tempfile.TemporaryDirectory(prefix="aztek_usd_frame_") as directory:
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
keep = os.environ.get("AZTEK_FRAME_PICTURES")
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


def press_over_view(key):
    v = viewport()
    at = v.mapToGlobal(QPoint(v.width() // 2, v.height() // 2))
    xdotool("mousemove", at.x(), at.y())
    settle(0.3)
    xdotool("key", key)
    settle(2.0)


def throw_camera():
    # Far off, looking down at the board from one side, as a frame keeps the camera's direction.
    cmds.xform("persp", worldSpace=True, translation=(900, 600, 700))
    cmds.xform("persp", worldSpace=True, rotation=(-28, 52, 0))
    settle(0.5)


def framed(box):
    # Whether every corner of the box is in front of the camera and inside its view, and how far the box's middle is
    # from the view's middle, as a fraction of the half view.
    m = cmds.xform("persp", query=True, worldSpace=True, matrix=True)
    eye = m[12:15]
    right, up, back = m[0:3], m[4:7], m[8:11]
    fov = cmds.camera("perspShape", query=True, horizontalFieldOfView=True)
    aspect = viewport().width() / viewport().height()
    tx = math.tan(math.radians(fov) / 2)
    ty = tx / aspect
    def project(p):
        d = [p[i] - eye[i] for i in range(3)]
        z = -sum(d[i] * back[i] for i in range(3))
        if z <= 0:
            return None
        return (sum(d[i] * right[i] for i in range(3)) / (z * tx), sum(d[i] * up[i] for i in range(3)) / (z * ty))
    corners = [(box[0 if k & 1 == 0 else 3], box[1 if k & 2 == 0 else 4], box[2 if k & 4 == 0 else 5]) for k in range(8)]
    shown = [project(c) for c in corners]
    inside = all(s is not None and abs(s[0]) <= 1.02 and abs(s[1]) <= 1.02 for s in shown)
    middle = project([(box[i] + box[i + 3]) / 2 for i in range(3)])
    off = math.hypot(*middle) if middle else 99.0
    return inside, off, [round(v, 3) for v in eye]


def picture(name):
    # The viewport draws outside Qt's own painting, so the screen is taken, not the widget.
    if keep:
        settle(6.0)
        g = window.frameGeometry()
        subprocess.run(["import", "-window", "root", "-crop", "%dx%d+%d+%d" % (g.width(), g.height(), g.x(), g.y()), str(Path(keep) / name)], check=True)


def run():
    window.showMaximized()
    settle(1.0)
    shape = mel.eval('mayaUsd_createStageFromFile "%s"' % os.environ["AZTEK_FRAME_CHESS"])
    board = cmds.listRelatives(shape, parent=True)[0]
    cube = cmds.polyCube(name="farCube", width=0.2, height=0.2, depth=0.2)[0]
    cmds.move(1.2, 0.1, 0.0, cube)
    settle(1.0)
    box = cmds.exactWorldBoundingBox(board)
    check["box"] = [round(v, 4) for v in box]
    check["bbmin"] = [round(v, 4) for v in cmds.getAttr(shape + ".boundingBoxMin")[0]]
    check["bbmax"] = [round(v, 4) for v in cmds.getAttr(shape + ".boundingBoxMax")[0]]

    cmds.select(board, replace=True)
    throw_camera()
    press_over_view("f")
    check["f"] = framed(box)
    picture("mantis-usd-frame-selected.png")

    cmds.select(clear=True)
    throw_camera()
    press_over_view("a")
    both = cmds.exactWorldBoundingBox(board, cube)
    check["both"] = [round(v, 4) for v in both]
    check["a"] = framed(both)
    picture("mantis-usd-frame-all.png")

    cmds.select(board, replace=True)
    throw_camera()
    cmds.viewFit()
    settle(1.0)
    check["viewFit"] = framed(box)

    # The wrong way: a stage on a file that is not there, selected and framed.
    lost = cmds.createNode("mayaUsdProxyShape", name="lostShape")
    cmds.setAttr(lost + ".filePath", os.path.join(os.environ["AZTEK_FRAME_WORK"], "not_there.usda"), type="string")
    check["lost_box"] = cmds.exactWorldBoundingBox(lost)
    cmds.select(cmds.listRelatives(lost, parent=True)[0], replace=True)
    before = cmds.xform("persp", query=True, worldSpace=True, translation=True)
    press_over_view("f")
    after = cmds.xform("persp", query=True, worldSpace=True, translation=True)
    check["lost_finite"] = all(math.isfinite(v) for v in after)
    check["lost_moved"] = [round(a - b, 4) for a, b in zip(after, before)]
    # F twice on the board, quickly: the same frame.
    cmds.select(board, replace=True)
    press_over_view("f")
    first = cmds.xform("persp", query=True, worldSpace=True, translation=True)
    press_over_view("f")
    second = cmds.xform("persp", query=True, worldSpace=True, translation=True)
    check["twice"] = max(abs(a - b) for a, b in zip(first, second))
    check["alive"] = True


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_FRAME_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_FRAME_PROBE=str(result), AZTEK_FRAME_CHESS=str(chess), AZTEK_FRAME_WORK=str(work), AZTEK_ECHO="1")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_FRAME_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=900, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\n%s" % (done.returncode, done.stderr[-2000:])}
    print(json.dumps(got, indent=1))
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got
    box = got["box"]
    assert all(box[i + 3] - box[i] > 0.01 for i in (0, 2)), "the stage has no box: %r" % box
    assert got["bbmin"] == box[:3] and got["bbmax"] == box[3:], got
    for key in ("f", "a", "viewFit"):
        inside, off, eye = got[key]
        assert inside, "%s left part of the box out of the view (camera at %r)" % (key, eye)
        assert off < 0.15, "%s put the box's middle %.2f of the half view from the view's middle" % (key, off)
    assert got["lost_box"] == [0, 0, 0, 0, 0, 0], got["lost_box"]
    assert got["lost_finite"], got
    assert got["twice"] < 1e-3, got["twice"]
    print("USD frame passed.")
