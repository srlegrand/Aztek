#!/usr/bin/env python3
"""The playblast output (azPlayblastOut) from the Context View, under Xvfb with xdotool, on two screens: the application
at 1920x1080 on the left and the Context View filling 1920x1080 on the right (workspace Mantis - Two Screens).
a_playblast_through_a_camera: Run on dailies, pressed with the pointer, writes movies/dailies.0001.png to .0024.png at
640 by 360, drawn by Aztek started again in a window of its own, while the scene here stays as it was; pressed again
it writes them again. playblasts_that_fail: Run on each of its three nodes leaves an error line that names the node,
starts nothing and writes nothing. A Playblast made from the Tab menu runs too. It fails when a frame is missing or of
another size, a failure gives no error line, a hidden working folder is left, or Aztek is gone.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" playblast.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "tests/unit_scenes/compute"

with tempfile.TemporaryDirectory(prefix="aztek_playblast_") as directory:
    work = Path(directory)
    project = work / "project"
    project.mkdir()
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint
from PySide6.QtGui import QImage
from PySide6.QtCore import QTimer
from PySide6.QtWidgets import QApplication, QMenu, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
examples = Path(os.environ["AZTEK_PB_EXAMPLES"])
project = Path(os.environ["AZTEK_PB_PROJECT"])
keep = os.environ.get("AZTEK_PB_PICTURES")
BUTTON = (232, 200, 110)
check = {}


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def place(widget, x, y, w, h):
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def click_canvas(x, y, button=1):
    at = canvas().mapToGlobal(QPoint(int(x), int(y)))
    xdotool("mousemove", at.x(), at.y())
    settle(0.2)
    xdotool("click", button)
    settle(0.5)


def buttons():
    # Each button beside a node as (left, top, right, bottom) in the canvas's units, left to right.
    image = canvas().grab().toImage().convertToFormat(QImage.Format_RGB888)
    data, line, want = bytes(image.constBits()), image.bytesPerLine(), bytes(BUTTON)
    boxes = []
    for y in range(image.height()):
        row = data[y * line:y * line + image.width() * 3]
        x = 0
        while x < image.width():
            if row[x * 3:x * 3 + 3] == want:
                start = x
                while x < image.width() and row[x * 3:x * 3 + 3] == want:
                    x += 1
                for box in boxes:
                    if start <= box[2] + 4 and x - 1 >= box[0] - 4 and box[1] - 2 <= y <= box[3] + 2:
                        box[0], box[1], box[2], box[3] = min(box[0], start), min(box[1], y), max(box[2], x - 1), max(box[3], y)
                        break
                else:
                    boxes.append([start, y, x - 1, y])
            else:
                x += 1
    ratio = image.width() / max(1, canvas().width())
    return sorted(tuple(v / ratio for v in box) for box in boxes if box[2] - box[0] > 12 and box[3] - box[1] > 6)


def press_all():
    # Each button pressed with the pointer, left to right; the canvas is framed first.
    click_canvas(canvas().width() // 2, canvas().height() - 8)
    xdotool("key", "a")
    settle(1.0)
    found = buttons()
    for b in found:
        click_canvas((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
        settle(1.0)
    return len(found)


def lines():
    return mel.eval("scriptEditorInfo -q -historyFilename") or ""


def written():
    return sorted(str(p.relative_to(project)).replace(os.sep, "/") for p in (project / "movies").rglob("*") if p.is_file())


def leftovers():
    return [str(p) for p in project.rglob("*") if ".playblast-" in p.name]


def shot(name):
    if keep:
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (name + ".png")))


def png_size(path):
    b = path.read_bytes()
    return (int.from_bytes(b[16:20], "big"), int.from_bytes(b[20:24], "big")) if b[1:4] == b"PNG" else None


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    check["two_screens"] = QApplication.primaryScreen().size().width() >= 3840
    if check["two_screens"]:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    # Right: one playblast through shotCam, by its button, twice.
    cmds.file(str(examples / "a_playblast_through_a_camera.ma"), o=True, f=True)
    mel.eval('workspace -openWorkspace "%s"' % project.as_posix())
    cmds.contextView(context="compute")
    settle(1.0)
    time_before = cmds.currentTime(q=True)
    modified_before = cmds.file(q=True, modified=True)
    started = time.time()
    check["buttons"] = press_all()
    check["seconds"] = round(time.time() - started, 1)
    check["first"] = written()
    check["sizes"] = sorted({str(png_size(project / p)) for p in check["first"] if p.endswith(".png")})
    check["same_scene"] = cmds.currentTime(q=True) == time_before and cmds.file(q=True, modified=True) == modified_before
    stamps = {p: (project / p).stat().st_mtime_ns for p in check["first"]}
    time.sleep(0.05)
    press_all()
    check["again"] = sorted(p for p in written() if (project / p).stat().st_mtime_ns != stamps.get(p))
    cmds.select("dailies", r=True)
    settle(1.5)
    shot("mantis-compute-playblast")
    # Wrong: three that fail. Each leaves an error and writes nothing.
    before = set(written())
    cmds.file(str(examples / "playblasts_that_fail.ma"), o=True, f=True)
    mel.eval('workspace -openWorkspace "%s"' % project.as_posix())
    cmds.contextView(context="compute")
    settle(1.0)
    check["fail_buttons"] = press_all()
    check["fail_new_files"] = sorted(set(written()) - before)
    check["ball_still_there"] = cmds.objExists("ball")
    cmds.select("notACamera", r=True)
    settle(1.5)
    shot("mantis-compute-playblast-fail")
    # The Tab menu makes one, and its Run writes the frames of the time slider through persp.
    cmds.file(new=True, force=True)
    mel.eval('workspace -openWorkspace "%s"' % project.as_posix())
    cmds.polyCube(n="crate")
    cmds.playbackOptions(min=1, max=3)
    cmds.contextView(context="compute")
    settle(0.5)
    click_canvas(canvas().width() // 2, canvas().height() // 2)
    seen = {}

    def press_entry():
        m = QApplication.activePopupWidget()
        if not isinstance(m, QMenu):
            seen.setdefault("tries", 0)
            seen["tries"] += 1
            if seen["tries"] < 20:
                QTimer.singleShot(250, press_entry)
            return
        entries = [a for a in m.actions() if not a.isSeparator()]
        seen.setdefault("menus", []).append([a.text() for a in entries])
        hit = next((a for a in entries if a.text().replace("&", "") == "Playblast"), None)
        if hit is None:
            hit = next((a for a in entries if a.menu() is not None and any(b.text().replace("&", "") == "Playblast" for b in a.menu().actions())), None)
            if hit is None:
                m.close()
                return
            g = m.mapToGlobal(m.actionGeometry(hit).center())
            xdotool("mousemove", g.x(), g.y())
            QTimer.singleShot(800, press_entry)
            return
        g = m.mapToGlobal(m.actionGeometry(hit).center())
        xdotool("mousemove", g.x(), g.y())
        xdotool("click", 1)
        seen["pressed"] = True

    QTimer.singleShot(700, press_entry)
    xdotool("key", "Tab")
    settle(2.0)
    check["tab_menu"] = seen
    made = cmds.ls(type="azPlayblastOut") or []
    check["tab_made"] = made
    if made:
        cmds.setAttr(made[0] + ".width", 320)
        cmds.setAttr(made[0] + ".height", 180)
        press_all()
    check["tab_files"] = [p for p in written() if made and p.startswith("movies/" + made[0] + ".")]
    check["leftovers"] = leftovers()
    check["alive"] = True


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_PB_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_PB_PROBE=str(result), AZTEK_PB_EXAMPLES=str(examples), AZTEK_PB_PROJECT=str(project), AZTEK_ECHO="1")
    env.pop("MAYA_PROJECT", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_PB_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=900, stderr=subprocess.PIPE, text=True)
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error")]
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\n%s" % (done.returncode, done.stderr[-2000:])}
    got["errors"] = errors
    print(json.dumps(got, indent=1))
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got
    assert got["two_screens"], "run under xvfb-run -s '-screen 0 3840x1080x24'"
    assert got["buttons"] == 1, got["buttons"]
    assert got["first"] == ["movies/dailies.%04d.png" % f for f in range(1, 25)], got["first"]
    assert got["sizes"] == ["(640, 360)"], got["sizes"]
    assert got["same_scene"], "the scene here was changed by the playblast"
    assert got["again"] == got["first"], "each written again by the second press: %r" % got["again"]
    assert got["fail_buttons"] == 3 and not got["fail_new_files"] and got["ball_still_there"], got
    for node in ("noCamera", "notACamera", "tooWide"):
        assert any(node + ": " in e for e in errors), "an error line names %s: %r" % (node, errors)
    assert len(errors) == 3, "only the three that fail give errors: %r" % errors
    assert got["tab_made"] and len(got["tab_files"]) == 3, got
    assert not got["leftovers"], got["leftovers"]
    print("Playblast passed.")
