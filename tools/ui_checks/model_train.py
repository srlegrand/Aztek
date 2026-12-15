#!/usr/bin/env python3
"""Check the learned deformer's training from the Context View, under Xvfb: Train Learned Deformer in the Tab menu
starts it in a worker process while Aztek stays free to work in, the deformer is there at once and says how far the
training is, its button reads Cancel and ends it, a worker ended from outside (as the system ends one that ran out of
memory) is the deformer's status and an error line in the Script Editor with Aztek still there, and a training left
alone lands its model in the deformer.
Nothing comes from outside. The worker is slowed so a training lasts.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" model_train.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "tests/unit_scenes"

with tempfile.TemporaryDirectory(prefix="aztek_model_train_") as directory:
    work = Path(directory)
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



from PySide6.QtCore import QTimer
from PySide6.QtWidgets import QMenu


def status(node):
    return (cmds.getAttr(node + ".status") or "") if cmds.objExists(node) else ""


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


def off():
    # How far the fast mesh is from where the slow one is, at the frame the arm bends most (slow stands 4 aside).
    cmds.currentTime(40)
    a, b = cmds.pointPosition("fast.vtx[700]", world=True), cmds.pointPosition("slow.vtx[700]", world=True)
    return sum((x - y) ** 2 for x, y in zip(a, b)) ** 0.5


def entries(menu, found=None):
    # Every entry of a menu and of the menus inside it, with the menu each is in.
    found = [] if found is None else found
    for a in menu.actions():
        if a.menu():
            entries(a.menu(), found)
        elif not a.isSeparator():
            found.append((menu, a))
    return found


def train_from_the_tab_menu(picture=None):
    # Tab over the network opens the menu of what can be made; the entry is pressed with the pointer.
    note = {"menu": False, "texts": []}

    def fire():
        menu = QApplication.activePopupWidget()
        if not isinstance(menu, QMenu):
            return
        note["menu"] = True
        top = menu
        while isinstance(top.parent(), QMenu):
            top = top.parent()
        all_entries = entries(top)
        note["texts"] = [a.text() for _, a in all_entries]
        for inside, action in all_entries:
            if action.text().startswith("Train Learned Deformer"):
                if inside is not top:
                    # Its group's menu is opened first, as a hand would.
                    for a in top.actions():
                        if a.menu() is inside:
                            g = top.mapToGlobal(top.actionGeometry(a).center())
                            xdotool("mousemove", g.x(), g.y())
                            xdotool("click", 1)
                            settle(0.5)
                g = inside.mapToGlobal(inside.actionGeometry(action).center())
                xdotool("mousemove", g.x(), g.y())
                if picture:
                    screen(picture)
                xdotool("click", 1)
                note["pressed"] = action.text()
                return
        top.close()
    c = canvas()
    click(c, c.width() - 40, c.height() - 40)
    cmds.select("fast", "slow", "shoulder", replace=True)
    settle(0.3)
    QTimer.singleShot(900, fire)
    xdotool("key", "Tab")
    settle(2.0)
    return note


def press_button():
    # The one button in the network: Cancel beside the deformer that trains.
    b = buttons()[-1]
    click(canvas(), (b[0] + b[2]) / 2, (b[1] + b[3]) / 2)


check = {}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    wide = QApplication.primaryScreen().size().width() >= 3840
    if wide:
        # The application on the left screen, the Context View filling the right one.
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(str(examples / "machine_learning/a_training_to_cancel.ma"), o=True, f=True)
    cmds.contextView(context="ml")
    cmds.ScriptEditor()
    settle(1.0)
    if wide:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                place(w, 330, 640, 900, 320)
    xdotool("windowfocus", int(canvas().window().winId()))
    settle(1.0)
    check["apart_before"] = round(off(), 4)
    check["buttons_before"] = len(buttons())
    screen("model_train_1_before")

    # Train from the Tab menu, and while it goes Aztek does other work.
    note = train_from_the_tab_menu("model_train_2_tab_menu")
    check["tab_menu"], check["pressed"] = note["menu"], note.get("pressed", "")
    check["under_way"] = until(lambda: len(workers()) == 1 and status("mlDeformer1") == "training", 20)
    settle(2.0)
    start = time.time()
    cmds.polyCube(name="madeMeanwhile")
    cmds.move(-4, 0, 0, "madeMeanwhile")
    cmds.scale(2, 2, 2, "madeMeanwhile")
    cmds.refresh(force=True)
    check["cube_seconds"] = round(time.time() - start, 2)
    check["cube_there"] = cmds.objExists("madeMeanwhile")
    check["still_training"] = status("mlDeformer1") == "training" and len(workers()) == 1
    # Counted with nothing selected: what is selected is ringed in the buttons' colour.
    cmds.select(clear=True)
    settle(0.6)
    check["buttons_going"] = len(buttons())
    check["apart_going"] = round(off(), 4)
    screen("model_train_3_going")

    # The deformer's button ends it.
    press_button()
    check["cancelled"] = until(lambda: status("mlDeformer1") == "cancelled", 20)
    check["workers_after_cancel"] = until(lambda: not workers(), 10)
    settle(0.6)
    check["buttons_cancelled"] = len(buttons())
    screen("model_train_4_cancelled")

    # Again, and the worker is ended from outside with no word, as the system ends one that took all the memory.
    train_from_the_tab_menu()
    check["under_way_again"] = until(lambda: len(workers()) == 1 and status("mlDeformer2") == "training", 20)
    settle(1.5)
    for pid in workers():
        os.kill(pid, 9)
    check["failed"] = until(lambda: status("mlDeformer2").startswith("failed"), 20)
    check["status_failed"] = status("mlDeformer2")
    check["alive_after"] = cmds.polyEvaluate("madeMeanwhile", face=True)
    check["apart_failed"] = round(off(), 4)
    screen("model_train_5_worker_ended")

    # Left alone, a training lands its model.
    train_from_the_tab_menu()
    check["trained"] = until(lambda: status("mlDeformer3").startswith("trained"), 120)
    check["status_trained"] = status("mlDeformer3")
    check["workers_after"] = until(lambda: not workers(), 10)
    cmds.select(clear=True)
    settle(0.6)
    check["buttons_after"] = len(buttons())
    check["apart_after"] = round(off(), 4)
    screen("model_train_6_trained")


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
               AZTEK_ML_TRAIN_DIR=str(work / "passing"), AZTEK_ML_WORKER_FAULT="slow")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=str(work), check=True, timeout=600, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed_probe" not in got, got["failed_probe"]
    said = [l for l in done.stderr.splitlines() if l.startswith("// mlDeformerTrain: ") or l.startswith("// Error: mlDeformerTrain: ")]
    if pictures:
        (pictures / "model_train_script_editor_lines.txt").write_text("\n".join(said) + "\n")
    assert got["buttons_before"] == 0, "a deformer that does not train has no button: %r" % got
    assert got["tab_menu"] and got["pressed"].startswith("Train Learned Deformer"), "the Tab menu has the entry: %r" % got
    assert got["under_way"] and got["still_training"], "it starts one worker and the deformer says training: %r" % got
    assert got["cube_there"] and got["cube_seconds"] < 2, "Aztek makes a cube while the training goes: %r" % got
    assert got["buttons_going"] == 1 and abs(got["apart_going"] - got["apart_before"]) < 1e-6, "while it goes there is Cancel, and the mesh is as it was: %r" % got
    assert got["cancelled"] and got["workers_after_cancel"] and got["buttons_cancelled"] == 0, "Cancel ends the worker: %r" % got
    assert got["under_way_again"] and got["failed"], "a worker ended from outside is a failed training: %r" % got
    assert got["status_failed"].startswith("failed: the system ended the worker, which it does when the machine runs out of memory"), got["status_failed"]
    assert got["alive_after"] == 6 and abs(got["apart_failed"] - got["apart_before"]) < 1e-6, "and Aztek is still there with its scene: %r" % got
    assert got["trained"] and got["workers_after"] and got["buttons_after"] == 0, "left alone, a training lands its model: %r" % got
    assert got["status_trained"].startswith("trained: 120 poses, "), got["status_trained"]
    assert got["apart_after"] < got["apart_before"] / 4, "and the fast mesh follows the slow one: %r" % got
    assert not list((work / "passing").glob("*")), "no file of poses is left: %r" % list((work / "passing").glob("*"))
    assert said[0].startswith("// mlDeformerTrain: mlDeformer1: cancelled"), said
    assert said[1].startswith("// Error: mlDeformerTrain: mlDeformer2: the training failed: the system ended the worker"), said
    assert said[2].startswith("// mlDeformerTrain: mlDeformer3: trained in ") and len(said) == 3, said
print("Model train passed: %s" % " | ".join(said))
