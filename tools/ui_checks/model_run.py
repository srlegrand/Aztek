#!/usr/bin/env python3
"""Check a model run from the Context View's Run button, under Xvfb: a worker process does it while Aztek stays free
to work in, the button reads Cancel while it goes and ends it, a worker ended from outside (as the system ends one
that ran out of memory) is the node's status and an error line in the Script Editor with Aztek still there, and a run
left alone comes back done.
Nothing comes from outside: the worker program writes a very small model, and is slowed so a run lasts.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" model_run.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "tests/unit_scenes"
worker = app.parent / "usr/bin/aztek-ml-worker"

with tempfile.TemporaryDirectory(prefix="aztek_model_run_") as directory:
    work = Path(directory)
    model = work / "small"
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



def status():
    return cmds.getAttr("longAnswer.status") or ""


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


def press_run():
    # The button of the question is the one furthest right: Run, or Cancel while it goes.
    b = buttons()[-1]
    click(canvas(), (b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
    return round(b[2] - b[0])


check = {}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    wide = QApplication.primaryScreen().size().width() >= 3840
    if wide:
        # The application on the left screen, the Context View filling the right one.
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(str(examples / "machine_learning/a_run_to_cancel.ma"), o=True, f=True)
    cmds.setAttr("smol.file", os.environ["AZTEK_RUN_MODEL"], type="string")
    cmds.modelLoad("smol")
    cmds.contextView(context="ml")
    cmds.ScriptEditor()
    settle(1.0)
    if wide:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                place(w, 330, 640, 900, 320)
    settle(1.0)
    check["buttons_before"] = len(buttons())
    screen("model_run_1_before")

    # Run, and while it goes Aztek does other work.
    check["run_width"] = press_run()
    check["under_way"] = until(lambda: len(workers()) == 1 and status() == "running", 20)
    settle(2.0)
    start = time.time()
    cmds.polyCube(name="madeMeanwhile")
    cmds.move(3, 0, 0, "madeMeanwhile")
    cmds.scale(4, 4, 4, "madeMeanwhile")
    cmds.refresh(force=True)
    check["cube_seconds"] = round(time.time() - start, 2)
    check["cube_there"] = cmds.objExists("madeMeanwhile")
    check["still_running"] = status() == "running" and len(workers()) == 1
    screen("model_run_2_going")

    # The same button now ends it.
    check["cancel_width"] = press_run()
    check["cancelled"] = until(lambda: status() == "cancelled", 20)
    check["workers_after_cancel"] = until(lambda: not workers(), 10)
    check["text_after_cancel"] = cmds.getAttr("longAnswer.text") or ""
    screen("model_run_3_cancelled")

    # Run again, and the worker is ended from outside with no word, as the system ends one that took all the memory.
    press_run()
    check["under_way_again"] = until(lambda: len(workers()) == 1 and status() == "running", 20)
    settle(1.5)
    for pid in workers():
        os.kill(pid, 9)
    check["failed"] = until(lambda: status().startswith("failed"), 20)
    check["status_failed"] = status()
    check["alive_after"] = cmds.polyEvaluate("madeMeanwhile", face=True)
    screen("model_run_4_worker_ended")

    # Left alone, a run comes back.
    cmds.setAttr("longAnswer.maxTokens", 40)
    press_run()
    check["done"] = until(lambda: status() == "done", 60)
    check["words"] = len((cmds.getAttr("longAnswer.text") or "").split())
    check["buttons_after"] = len(buttons())
    screen("model_run_5_done")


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
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_EXAMPLES=str(examples), AZTEK_ECHO="1",
               AZTEK_RUN_MODEL=str(model), AZTEK_ML_WORKER_FAULT="slow")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=400, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed_probe" not in got, got["failed_probe"]
    said = [l for l in done.stderr.splitlines() if l.startswith("// mlRun: ") or l.startswith("// Error: mlRun: ")]
    if pictures:
        (pictures / "model_run_script_editor_lines.txt").write_text("\n".join(said) + "\n")
    assert got["buttons_before"] == 2, "a model with Read and a question with Run: %r" % got
    assert got["under_way"] and got["still_running"], "Run starts one worker and the node says running: %r" % got
    assert got["cube_there"] and got["cube_seconds"] < 2, "Aztek makes a cube while the run goes: %r" % got
    assert got["cancel_width"] > got["run_width"] + 8, "while it goes the button is the wider Cancel: %r" % got
    assert got["cancelled"] and got["workers_after_cancel"] and got["text_after_cancel"] == "", "Cancel ends the worker and nothing is written: %r" % got
    assert got["under_way_again"] and got["failed"], "a worker ended from outside is a failed run: %r" % got
    assert got["status_failed"].startswith("failed: the system ended the worker, which it does when the machine runs out of memory"), got["status_failed"]
    assert got["alive_after"] == 6, "and Aztek is still there with its scene: %r" % got
    assert got["done"] and got["words"] == 40 and got["buttons_after"] == 2, "left alone, a run comes back: %r" % got
    assert said[0] == "// mlRun: longAnswer: cancelled //", said
    assert said[1].startswith("// Error: mlRun: longAnswer: the run failed: the system ended the worker"), said
    assert said[2].startswith("// mlRun: longAnswer: done in ") and len(said) == 3, said
print("Model run passed: %s" % " | ".join(said))
