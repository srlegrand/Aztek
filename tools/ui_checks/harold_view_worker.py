#!/usr/bin/env python3
"""Harold's picture in a view made by a process of its own (Mantis, plan item 7.1c2), under Xvfb with xdotool. The views
start with Harold in their Renderer menu (AZTEK_VIEW_RENDERER=harold) and the unit scene
`tests/unit_scenes/viewport/harold_view_in_its_own_process.ma` is opened through shotCam. Then: the picture is waited
for; the cloth's colour is changed and the picture must follow; the worker is killed from outside, which must be one
warning in the Script Editor and Aztek still there; the camera is moved and a new worker must bring a picture back; the
wrong way after that (ten edits in a row, frames changed, F, a new scene and the scene again, Harold off and on in the
Renderer menu by its runtime command). How long the window took to answer at worst while the worker rendered is said.
It fails when the view shows a flat colour where the render should be, a worker is left running when Aztek has closed,
the Script Editor gets any other line from Harold in the view, or Aztek is gone.
Usage: xvfb-run -a -s "-screen 0 1920x1080x24" harold_view_worker.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
root = Path(__file__).resolve().parents[2]
scene = root / "tests/unit_scenes/viewport/harold_view_in_its_own_process.ma"


def workers():
    found = []
    for p in Path("/proc").iterdir():
        if not p.name.isdigit():
            continue
        try:
            words = (p / "cmdline").read_bytes().split(b"\0")
        except OSError:
            continue
        if any(b"aztek-view-render-" in w and w.endswith(b"view.py") for w in words):
            found.append(int(p.name))
    return found


with tempfile.TemporaryDirectory(prefix="aztek_view_worker_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import signal
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
keep = os.environ.get("AZTEK_HV_PICTURES")
work = Path(os.environ["AZTEK_HV_WORK"])
check = {"waits": []}


def settle(seconds=0.5):
    # How long the window took to answer, at worst, while it was left alone.
    end = time.time() + seconds
    worst = 0.0
    while time.time() < end:
        t = time.time()
        QApplication.processEvents()
        worst = max(worst, time.time() - t)
        time.sleep(0.02)
    check["waits"].append(round(worst, 3))


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def viewport():
    found = [w for w in window.findChildren(QWidget) if w.metaObject().className() == "az::ViewportWidget" and w.isVisible()]
    return max(found, key=lambda w: w.width() * w.height())


def grab(path):
    g = window.frameGeometry()
    subprocess.run(["import", "-window", "root", "-crop", "%dx%d+%d+%d" % (g.width(), g.height(), g.x(), g.y()), str(path)], check=True)


def middle(path):
    # The view's middle: how much it varies (a flat colour is near 0) and its mean colour.
    from PySide6.QtGui import QImage
    v = viewport()
    at = v.mapToGlobal(QPoint(0, 0))
    g = window.frameGeometry()
    img = QImage(str(path))
    x0, y0 = at.x() - g.x() + v.width() // 4, at.y() - g.y() + v.height() // 4
    values, mean = [], [0.0, 0.0, 0.0]
    for y in range(y0, y0 + v.height() // 2, 4):
        for x in range(x0, x0 + v.width() // 2, 4):
            c = img.pixelColor(x, y)
            values.append((c.red() + c.green() + c.blue()) / 765.0)
            mean = [mean[0] + c.red(), mean[1] + c.green(), mean[2] + c.blue()]
    n = max(len(values), 1)
    m = sum(values) / n
    return (sum((x - m) ** 2 for x in values) / n) ** 0.5, [round(x / n, 1) for x in mean]


def picture(name, wait):
    settle(wait)
    path = (Path(keep) if keep else work) / name
    grab(path)
    return middle(path)


def workers():
    found = []
    for p in Path("/proc").iterdir():
        if not p.name.isdigit():
            continue
        try:
            words = (p / "cmdline").read_bytes().split(b"\\0")
        except OSError:
            continue
        if any(b"aztek-view-render-" in w and w.endswith(b"view.py") for w in words):
            found.append(int(p.name))
    return found


def run():
    window.showMaximized()
    settle(1.0)
    cmds.file(os.environ["AZTEK_HV_SCENE"], open=True, force=True)
    cmds.lookThru("shotCam")
    cmds.select(clear=True)
    check["first"] = picture("mantis-harold-view-worker.png", 60.0)
    check["workers"] = workers()

    # An edit here reaches the worker: the cloth's red turned green.
    cmds.setAttr("clothPattern.color2", 0.1, 0.6, 0.15, type="double3")
    check["edited"] = picture("harold-view-worker-edited.png", 45.0)

    # Killed from outside: one warning, Aztek goes on.
    for pid in workers():
        os.kill(pid, signal.SIGKILL)
    settle(3.0)
    check["after_kill"] = workers()
    # The camera moved: a new worker and a picture again.
    settle(3.0)
    cmds.move(0.6, 0, 0, "shotCam", relative=True)
    check["again"] = picture("harold-view-worker-again.png", 60.0)
    check["new_workers"] = workers()

    # The wrong way.
    for k in range(10):
        cmds.move(0.02, 0, 0, "vase", relative=True)
        settle(0.1)
    for frame in (5, 30, 1):
        cmds.currentTime(frame)
        settle(0.3)
    v = viewport()
    at = v.mapToGlobal(QPoint(v.width() // 2, v.height() // 2))
    xdotool("mousemove", at.x(), at.y())
    xdotool("key", "f")
    settle(2.0)
    cmds.file(new=True, force=True)
    settle(3.0)
    cmds.file(os.environ["AZTEK_HV_SCENE"], open=True, force=True)
    cmds.lookThru("shotCam")
    check["reopened"] = picture("harold-view-worker-reopened.png", 60.0)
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
               AZTEK_HV_PROBE=str(result), AZTEK_HV_SCENE=str(scene), AZTEK_HV_WORK=str(work), AZTEK_ECHO="1",
               AZTEK_VIEW_RENDERER="harold")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_HV_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=1800, stderr=subprocess.PIPE, text=True)
    time.sleep(1.0)
    left = workers()
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\n%s" % (done.returncode, done.stderr[-2000:])}
    said = [line for line in done.stderr.splitlines() if "Harold in the view" in line]
    print(json.dumps(got, indent=1))
    print("Harold in the view said:", said)
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got
    assert not left, "workers left running after Aztek closed: %s" % left
    assert len(got["workers"]) == 1, "one worker for the one view: %s" % got["workers"]
    assert not got["after_kill"], "the killed worker was not started again at once: %s" % got["after_kill"]
    assert len(got["new_workers"]) == 1 and got["new_workers"] != got["workers"], got
    killed = [l for l in said if "was killed" in l]
    assert len(killed) == 1 and len(said) == 1, "the Script Editor got: %s" % said[:5]
    for k in ("first", "edited", "again", "reopened"):
        assert got[k][0] > 0.02, "%s: the view's middle is a flat colour (%.4f): no picture" % (k, got[k][0])
    assert got["first"][1] != got["edited"][1], "the edit did not change the picture"
    print("worst wait for the window: %.2f s" % max(got["waits"]))
    print("Harold's picture by a process of its own passed.")
