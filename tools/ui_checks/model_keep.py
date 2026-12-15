#!/usr/bin/env python3
"""Check that a model stays loaded between runs, from the Context View under Xvfb: Run on one question starts a
worker, which stays when the run is done, and the model's node says loaded; Run on a second question of the same model
is done by the same worker and its line in the Script Editor says the model was loaded already; Unload in the model's
right-click menu ends the worker and the node stops saying loaded; a kept worker ended from outside is no error, the
next run is done by a new one; and when Aztek closes no worker is left.
Nothing comes from outside unless a model's folder is named: the worker program writes a very small model.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" model_keep.py build/Aztek/AppRun [folder for pictures] [model folder]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
real = Path(sys.argv[3]).resolve() if len(sys.argv) > 3 else None
examples = Path(__file__).resolve().parents[2] / "tests/unit_scenes"
worker = app.parent / "usr/bin/aztek-ml-worker"

with tempfile.TemporaryDirectory(prefix="aztek_model_keep_") as directory:
    work = Path(directory)
    model = real or work / "small"
    if not real:
        subprocess.run([str(worker), "--small-model", str(model)], check=True, stdout=subprocess.DEVNULL)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QMessageBox, QWidget
from maya import cmds

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
examples = Path(os.environ["AZTEK_CONTEXT_EXAMPLES"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
BUTTON = (232, 200, 110)


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def screen(name):
    # The whole display: both halves of a two-screen desk, and any small window on top.
    if keep:
        # The panels and the view catch up first, and the Script Editor has its last line.
        settle(1.5)
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (name + ".png")))


def buttons():
    # Each button as (left, top, right, bottom) in the canvas's own units, left to right.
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


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def click(widget, x, y):
    # A real click from the pointer, at a place in a widget.
    from PySide6.QtCore import QPoint
    at = widget.mapToGlobal(QPoint(int(x), int(y)))
    xdotool("mousemove", at.x(), at.y())
    settle(0.2)
    xdotool("click", 1)
    settle(0.3)


def place(widget, x, y, w, h):
    # A window put where it is wanted, as a hand would with no window manager to ask.
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)



def status(node):
    return cmds.getAttr(node + ".status") or ""


def until(what, seconds=60):
    end = time.time() + seconds
    while time.time() < end:
        settle(0.2)
        if what():
            return True
    return False


def workers():
    found = subprocess.run(["pgrep", "-P", str(os.getpid()), "-f", "aztek-ml-worker"], capture_output=True, text=True)
    return [int(p) for p in found.stdout.split()]


def kept():
    # The process ids of the workers kept with a model loaded.
    return [int(line.split("|")[3]) for line in cmds.mlRun(loaded=True) or []]


def press(node):
    # The model stands over its two questions, first on the left and second on the right.
    low = sorted(sorted(buttons(), key=lambda b: b[1])[1:])
    b = low[0 if node == "first" else 1]
    click(canvas(), (b[0] + b[2]) / 2, (b[1] + b[3]) / 2)


def unload_from_the_menu():
    # The model's node is left of its button: a right click on it opens its menu, and Unload is picked with the
    # pointer. The menu holds the program until it closes, so what is done in it is set going before the click.
    from PySide6.QtCore import QPoint, QTimer
    entries = []

    def pick():
        menu = QApplication.activePopupWidget()
        if menu is None:
            return
        entries.extend(a.text() for a in menu.actions())
        if keep:
            QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / "model_keep_3_menu.png"))
        wanted = [a for a in menu.actions() if a.text() == "Unload"]
        if wanted:
            spot = menu.mapToGlobal(menu.actionGeometry(wanted[0]).center())
            subprocess.Popen(["sh", "-c", "xdotool mousemove %d %d; sleep 0.3; xdotool click 1" % (spot.x(), spot.y())])
        else:
            subprocess.Popen(["xdotool", "key", "Escape"])

    b = min(buttons(), key=lambda b: b[1])
    at = canvas().mapToGlobal(QPoint(int(b[0] - 60), int((b[1] + b[3]) / 2)))
    xdotool("mousemove", at.x(), at.y())
    settle(0.2)
    QTimer.singleShot(1200, pick)
    subprocess.Popen(["xdotool", "click", "3"])
    settle(3.0)
    return entries


check = {}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    wide = QApplication.primaryScreen().size().width() >= 3840
    if wide:
        # The application on the left screen, the Context View filling the right one.
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(str(examples / "machine_learning/a_model_kept_loaded.ma"), o=True, f=True)
    cmds.setAttr("smol.file", os.environ["AZTEK_RUN_MODEL"], type="string")
    cmds.modelLoad("smol")
    cmds.contextView(context="ml")
    cmds.ScriptEditor()
    settle(1.0)
    if wide:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                place(w, 330, 640, 1100, 320)
    settle(1.0)
    check["buttons_before"] = len(buttons())
    check["kept_before"] = kept()

    # The first run starts a worker, and the worker stays when the run is done.
    press("first")
    check["first_done"] = until(lambda: status("first") == "done", 120)
    check["second_untouched"] = status("second")
    check["kept_after_first"] = kept()
    check["workers_after_first"] = workers()
    screen("model_keep_1_loaded")

    # The second question goes to the same worker.
    press("second")
    check["second_done"] = until(lambda: status("second") == "done", 120)
    check["kept_after_second"] = kept()
    check["answers"] = [len((cmds.getAttr(n + ".text") or "").split()) for n in ("first", "second")]
    screen("model_keep_2_second_run")

    # Unload, from the model's own menu.
    check["menu"] = unload_from_the_menu()
    check["unloaded"] = until(lambda: not kept() and not workers(), 10)
    screen("model_keep_4_unloaded")

    # Loaded again by the next run; then the kept worker is ended from outside, and the run after that is no error.
    press("first")
    check["again_done"] = until(lambda: status("first") == "done" and len(kept()) == 1, 120)
    lost = kept()
    for pid in lost:
        os.kill(pid, 9)
    settle(0.3)
    press("second")
    check["after_loss_done"] = until(lambda: status("second") == "done" and len(kept()) == 1, 120)
    check["new_worker"] = kept() != lost
    check["alive"] = cmds.polyCube(name="stillHere")[0]
    check["last_kept"] = kept()
    screen("model_keep_5_after_a_lost_worker")


try:
    run()
except Exception:
    import traceback
    check["failed_probe"] = traceback.format_exc()
Path(os.environ["AZTEK_CONTEXT_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_EXAMPLES=str(examples), AZTEK_ECHO="1", AZTEK_RUN_MODEL=str(model))
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=900, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed_probe" not in got, got["failed_probe"]
    said = [l for l in done.stderr.splitlines() if l.startswith("// mlRun: ") or l.startswith("// Error: mlRun: ")]
    if pictures:
        (pictures / "model_keep_script_editor_lines.txt").write_text("\n".join(said) + "\n")
    assert got["buttons_before"] == 3 and got["kept_before"] == [], "a model with Read and two questions with Run, nothing loaded: %r" % got
    assert got["first_done"] and got["second_untouched"] == "", "Run on first runs first: %r" % got
    assert len(got["kept_after_first"]) == 1 and got["workers_after_first"] == got["kept_after_first"], "its worker stays: %r" % got
    assert got["second_done"] and got["kept_after_second"] == got["kept_after_first"], "the same worker does the second run: %r" % got
    assert all(n > 0 for n in got["answers"]), "both wrote something: %r" % got
    assert got["menu"][:2] == ["Read", "Unload"], "the model's menu offers Unload while it is loaded: %r" % got
    assert got["unloaded"], "Unload ends the worker: %r" % got
    assert got["again_done"] and got["after_loss_done"] and got["new_worker"], "a kept worker that is gone is no error: %r" % got
    assert got["alive"] == "stillHere", got
    assert not [l for l in said if l.startswith("// Error")], said
    done_lines = [l for l in said if ": done in " in l]
    assert len(done_lines) == 4, said
    assert "loaded already" not in done_lines[0] and done_lines[1].endswith(", the model was loaded already //"), said
    assert "loaded already" not in done_lines[2] and "loaded already" not in done_lines[3], said
    # Aztek has closed: the worker it kept is gone with it.
    for pid in got["last_kept"]:
        for _ in range(100):
            if not Path("/proc/%d" % pid).exists():
                break
            time.sleep(0.1)
        assert not Path("/proc/%d" % pid).exists(), "worker %d outlived Aztek" % pid
print("Model keep passed: %s" % " | ".join(said))
