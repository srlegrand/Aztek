#!/usr/bin/env python3
"""Check a copy or publish (azCopyOut) in the Compute context under Xvfb, with xdotool for every click.
`a_publish_of_a_cache_and_notes` is opened on two screens. Right-click on dailies, Run With What It Copies: the cache
and the script run, then v001 is published. The Run button beside dailies: v002, from what they wrote. The wrong
ways: Run on a copy whose outputs have not run (an error in the Script Editor, nothing made), Run on a copy with
nothing to copy, the destination's folder button cancelled and then taken, and the scene opened again so what was
written is forgotten.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" copy_out.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "tests/unit_scenes"

with tempfile.TemporaryDirectory(prefix="aztek_copy_out_") as directory:
    work = Path(directory)
    start_in = work / "started_here"
    start_in.mkdir()
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
import shiboken6
from PySide6.QtCore import QPoint, QTimer
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QDockWidget, QFileDialog, QLineEdit, QMenu, QScrollArea, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
examples = Path(os.environ["AZTEK_CONTEXT_EXAMPLES"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
BUTTON = (232, 200, 110)


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def screen(name):
    if keep:
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (name + ".png")))


def place(widget, x, y, w, h):
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def buttons():
    # Each node's button on the screen as (left, top, right, bottom), top down then left to right: the patches of the
    # button's colour in a picture of the canvas.
    c = canvas()
    image = c.grab().toImage().convertToFormat(QImage.Format_RGB888)
    data, line, want = bytes(image.constBits()), image.bytesPerLine(), bytes(BUTTON)
    boxes = []
    for y in range(image.height()):
        row = data[y * line:y * line + image.width() * 3]
        x = 0
        while x < image.width():
            if row[x * 3:x * 3 + 3] == want:
                a = x
                while x < image.width() and row[x * 3:x * 3 + 3] == want:
                    x += 1
                for box in boxes:
                    if a <= box[2] + 4 and x - 1 >= box[0] - 4 and box[1] - 2 <= y <= box[3] + 2:
                        box[0], box[1], box[2], box[3] = min(box[0], a), min(box[1], y), max(box[2], x - 1), max(box[3], y)
                        break
                else:
                    boxes.append([a, y, x - 1, y])
            else:
                x += 1
    ratio = image.width() / max(1, c.width())
    found = []
    for b in boxes:
        if b[2] - b[0] > 12 and b[3] - b[1] > 6:
            tl = c.mapToGlobal(QPoint(int(b[0] / ratio), int(b[1] / ratio)))
            br = c.mapToGlobal(QPoint(int(b[2] / ratio), int(b[3] / ratio)))
            found.append((tl.x(), tl.y(), br.x(), br.y()))
    return sorted(found, key=lambda b: (round(b[1] / 10), b[0]))


def click_at(x, y, button=1):
    xdotool("mousemove", int(x), int(y))
    xdotool("click", button)


def pick_from_menu(label, note):
    # While the menu is up: the entries it offers, and a click on the one asked for.
    def pick():
        m = QApplication.activePopupWidget()
        if not isinstance(m, QMenu):
            note["menu"] = None
            return
        note["menu"] = [a.text() for a in m.actions()]
        for a in m.actions():
            if a.text() == label:
                r = m.actionGeometry(a)
                at = m.mapToGlobal(r.center())
                click_at(at.x(), at.y())
                return
        xdotool("key", "Escape")
    QTimer.singleShot(1200, pick)


def show(node):
    cmds.select(node)
    for dock in window.findChildren(QDockWidget):
        if dock.windowTitle() == "Attribute Editor":
            dock.show()
            dock.raise_()
    settle(1.5)


def folder_button(plug):
    for w in QApplication.instance().allWidgets():
        if isinstance(w, QLineEdit) and shiboken6.isValid(w) and w.property("plugKey") == plug and w.isVisible():
            area = w.parentWidget()
            while area is not None and not isinstance(area, QScrollArea):
                area = area.parentWidget()
            if area is not None:
                area.ensureWidgetVisible(w)
            settle(0.6)
            return w.mapToGlobal(QPoint(w.width() + 14, w.height() // 2))
    raise RuntimeError("no field for " + plug)


def browse_folder(plug, accept, picture=None):
    note = {"dialog": False}
    at = folder_button(plug)

    def first():
        d = QApplication.activeModalWidget()
        if not isinstance(d, QFileDialog):
            note["instead"] = type(d).__name__ if d is not None else "nothing"
            return
        note.update(dialog=True, folders=d.fileMode() == QFileDialog.Directory, folder=d.directory().absolutePath(), title=d.windowTitle())
        if picture:
            screen(picture)
        xdotool("windowfocus", int(d.winId()))
        if accept:
            d.accept()
        else:
            xdotool("key", "Escape")

    QTimer.singleShot(1500, first)
    click_at(at.x(), at.y())
    settle(4.0)
    note["value"] = cmds.getAttr(plug) or ""
    return note


check = {}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    if QApplication.primaryScreen().size().width() >= 3840:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    root = Path(cmds.workspace(q=True, rootDirectory=True))
    check["project"] = str(root)
    publish = root / "publish/dailies"
    cmds.file(str(examples / "compute/a_publish_of_a_cache_and_notes.ma"), o=True, f=True)
    cmds.contextView(context="compute")
    settle(1.5)
    found = buttons()
    check["buttons"] = len(found)
    # The lowest button is dailies': it stands below what it copies.
    b = found[-1]
    screen("copy_1_as_opened")
    # The wrong way first: Run with nothing run yet.
    click_at((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
    settle(2.0)
    check["run_before"] = publish.exists()
    # Right-click on the node, left of its button: Run With What It Copies.
    note = {}
    pick_from_menu("Run With What It Copies", note)
    click_at(b[0] - 60, (b[1] + b[3]) / 2, 3)
    settle(8.0)
    check["menu"] = note.get("menu")
    check["v001"] = sorted(p.name for p in (publish / "v001").iterdir()) if (publish / "v001").is_dir() else None
    screen("copy_2_published")
    # The button again: v002 from what was written.
    click_at((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
    settle(3.0)
    check["v002"] = sorted(p.name for p in (publish / "v002").iterdir()) if (publish / "v002").is_dir() else None
    # The destination's folder button: cancelled, then taken.
    show("dailies")
    check["browse_cancelled"] = browse_folder("dailies.destination", False)
    check["browse_taken"] = browse_folder("dailies.destination", True, picture="copy_3_destination_folder")
    # Opened again: what was written is forgotten, so Run says so and makes nothing.
    cmds.file(str(examples / "compute/a_publish_of_a_cache_and_notes.ma"), o=True, f=True)
    cmds.contextView(context="compute")
    settle(1.5)
    b = buttons()[-1]
    click_at((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
    settle(2.0)
    check["after_reopen"] = sorted(p.name for p in publish.iterdir())
    # A copy with nothing to copy, and the job example: Run on each copy, nothing ends the program.
    cmds.file(str(examples / "compute/copies_of_named_files.ma"), o=True, f=True)
    cmds.contextView(context="compute")
    settle(1.5)
    for b in buttons():
        click_at((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
        settle(1.0)
    screen("copy_4_named_files")
    check["named_ran"] = True
    cmds.file(str(examples / "compute/a_publish_as_the_last_task_of_a_job.ma"), o=True, f=True)
    cmds.contextView(context="compute")
    settle(1.5)
    screen("copy_5_a_job")
    # The job's own Run button: the lowest-but-one row holds the job, beside its dispatcher.
    check["job_run"] = mel.eval("computeRun publishJob")
    check["release"] = sorted(p.name for p in (root / "publish/release/v001").iterdir()) if (root / "publish/release/v001").is_dir() else None
    cmds.contextView(context="compute")
    settle(1.0)
    screen("copy_6_a_job_published")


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
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_EXAMPLES=str(examples), AZTEK_ECHO="1", AZTEK_MODELS=str(work / "models"),
               AZTEK_MODEL_HOST="http://127.0.0.1:9")
    env.pop("MAYA_PROJECT", None)
    env.pop("MAYA_PROJECTS_DIR", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    run = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=start_in, timeout=1500, stderr=subprocess.PIPE, text=True)
    echo = run.stderr
    assert result.exists(), "Aztek ended with %d before the check was done:\n%s" % (run.returncode, echo[-4000:])
    got = json.loads(result.read_text())
    print(json.dumps(got, indent=1))
    assert run.returncode == 0, "Aztek ended with %d:\n%s" % (run.returncode, echo[-3000:])
    assert "failed" not in got, got["failed"]
    assert got["buttons"] == 3, got
    assert not got["run_before"], "Run before what it copies ran publishes nothing"
    assert "has not run here yet" in echo, "the reason is in the Script Editor's history"
    assert got["menu"] == ["Run", "Run With What It Copies"], got
    assert got["v001"] == ["boxCache.abc", "manifest.json", "notes.txt"], got
    assert got["v002"] == ["boxCache.abc", "manifest.json", "notes.txt"], got
    n = got["browse_cancelled"]
    assert n["dialog"] and n["folders"] and n["value"] == "", "a folder is asked for; cancelled, nothing is set: %r" % n
    project = got["project"].rstrip("/")
    assert n["folder"] == project + "/publish/dailies", n
    n = got["browse_taken"]
    assert n["dialog"] and n["value"] == project + "/publish/dailies", n
    assert got["after_reopen"] == ["v001", "v002"], got
    assert "there is nothing to copy" in echo and "nothing matches" in echo, "each copy that cannot run says why"
    assert got["release"] == ["manifest.json", "ringCache.1-4.abc", "ringCache.5-8.abc", "ringCache.9-12.abc", "stamp.txt"], got
    left = sorted(str(p.relative_to(start_in)) for p in start_in.rglob("*") if p.is_file())
    assert left == [], "nothing is written where Aztek was started: %r" % left
print("Copy and publish passed: Run With What It Copies, Run, the folder button and the wrong ways, all by xdotool.")
