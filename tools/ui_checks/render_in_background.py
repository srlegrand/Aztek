#!/usr/bin/env python3
"""A render node run in the background from the Compute context, under Xvfb with xdotool, on two screens (Harold 7.1c1).
The unit scene a_render_in_the_background: Run on turntable, pressed with the pointer, renders its 48 frames by a process
of its own; the window keeps answering (a box made, moved and undone meanwhile), the button turns to Cancel and the line
under the node counts the frames; Cancel, pressed with the pointer, ends the process and keeps the frames done. Then
the wrong ways: Run twice, Cancel with nothing running, a camera that is not one, a new scene while it renders (the
process ended, none left).
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" render_in_background.py build/Aztek/AppRun [folder for pictures].
With a folder, the screen while it renders is saved there as `mantis-compute-render-in-the-background.png`."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
scene = Path(__file__).resolve().parents[2] / "tests/unit_scenes/compute/a_render_in_the_background.ma"
with tempfile.TemporaryDirectory(prefix="aztek_render_in_background_") as directory:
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
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
scene = os.environ["AZTEK_RIB_SCENE"]
project = Path(os.environ["AZTEK_RIB_PROJECT"])
keep = os.environ.get("AZTEK_RIB_PICTURES")
BUTTON = (232, 200, 110)
check = {"longest_answer": 0.0}
PHASE = ["opening"]


def settle(seconds=0.5):
    # Notes the longest the window took to answer: a render done in Aztek's own process would hold it.
    end = time.time() + seconds
    while time.time() < end:
        t = time.time()
        QApplication.processEvents()
        took = round(time.time() - t, 2)
        if took > check["longest_answer"]:
            check["longest_answer"] = took
            check["longest_during"] = PHASE[0]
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
    # The Run buttons only: a stage light's on and off square (as small as it is square) is not pressed.
    return sorted(tuple(v / ratio for v in box) for box in boxes if box[2] - box[0] > 1.5 * (box[3] - box[1]) and box[3] - box[1] > 6)


def frame_all():
    click_canvas(canvas().width() // 2, canvas().height() - 8)
    xdotool("key", "a")
    settle(1.0)




def wait(test, seconds):
    end = time.time() + seconds
    while time.time() < end:
        if test():
            return True
        settle(0.5)
    return False


def frames_done():
    names = sorted(p.name for p in (project / "images").glob("a_render_in_the_background.*.png"))
    return len(names)


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    check["two_screens"] = QApplication.primaryScreen().size().width() >= 3840
    if check["two_screens"]:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(scene, o=True, f=True)
    mel.eval('workspace -openWorkspace "%s"' % project.as_posix())
    cmds.contextView(context="compute")
    cmds.lookThru("orbitCam")
    settle(1.5)
    frame_all()
    # What the window takes to answer with nothing rendering: an edit redraws the view and the context in software.
    PHASE[0] = "baseline"
    check["longest_answer"] = 0.0
    for v in (301, 300):
        cmds.setAttr("turntable.stallLimit", v)
        settle(3.0)
    check["baseline_answer"] = check["longest_answer"]
    check["longest_answer"] = 0.0
    nodes_before = sorted(cmds.ls())
    PHASE[0] = "rendering"
    found = buttons()
    check["buttons"] = len(found)
    # Each Run in turn, by the pointer, until turntable is the one running.
    for b in found:
        click_canvas((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
        settle(1.0)
        going = cmds.outputRun(running=True) or []
        if "turntable" in going:
            check["turntable_button"] = list(b)
            break
        wait(lambda: not cmds.outputRun(running=True), 300)
    check["running"] = cmds.outputRun(running=True) or []
    # The window goes on meanwhile: a box made, moved and undone.
    cmds.polyCube(name="meanwhile")
    cmds.move(0, 3, 0, "meanwhile")
    cmds.undo()
    cmds.undo()
    started = time.time()
    check["two_frames"] = wait(lambda: frames_done() >= 2, 600)
    check["render_seconds"] = round(time.time() - started, 1)
    settle(2.0)
    if keep:
        subprocess.run(["import", "-window", "root", str(Path(keep) / "mantis-compute-render-in-the-background.png")], check=True)
    # Cancel: the same button, by the pointer.
    b = check.get("turntable_button")
    if b:
        click_canvas((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
    check["ended"] = wait(lambda: not cmds.outputRun(running=True), 60)
    check["kept"] = frames_done()
    check["hidden"] = sorted(p.name for p in (project / "images").glob(".*"))
    check["same_nodes"] = sorted(cmds.ls()) == nodes_before
    # Wrong ways: Run twice, cancel what is not running, a camera that is not one.
    cmds.outputRun("turntable", background=True)
    try:
        cmds.outputRun("turntable", background=True)
        check["twice"] = "ran"
    except Exception as e:
        check["twice"] = str(e)
    cmds.outputRun("turntable", cancel=True)
    wait(lambda: not cmds.outputRun(running=True), 60)
    try:
        cmds.outputRun("turntable", cancel=True)
        check["cancel_again"] = "ran"
    except Exception as e:
        check["cancel_again"] = str(e)
    cmds.setAttr("closeUp.camera", "table", type="string")
    try:
        cmds.outputRun("closeUp", background=True)
        check["not_a_camera"] = "ran"
    except Exception as e:
        check["not_a_camera"] = str(e)
    # A new scene while it renders ends it.
    cmds.outputRun("turntable", background=True)
    cmds.file(new=True, force=True)
    settle(2.0)
    check["after_new_scene"] = cmds.outputRun(running=True) or []
    out = subprocess.run(["pgrep", "-f", "turntable.render-"], capture_output=True, text=True).stdout.split()
    check["processes_left"] = out
    check["alive"] = cmds.polyCube(name="stillHere")[0]


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_RIB_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_RIB_PROBE=str(result), AZTEK_RIB_SCENE=str(scene), AZTEK_RIB_PROJECT=str(project), AZTEK_ECHO="1")
    env.pop("MAYA_PROJECT", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_RIB_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=Path(__file__).resolve().parents[2], timeout=1800, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    print(json.dumps(got, indent=1))
    lines = [l for l in done.stderr.splitlines() if "turntable" in l or "closeUp" in l]
    print("\n".join(lines))
    assert "failed" not in got, got["failed"]
    assert got["running"] == ["turntable"], got
    assert got["two_frames"] and got["ended"] and got["kept"] >= 2, got
    # Software drawing: a redraw of the textured view after an edit takes seconds with nothing rendering (baseline). The
    # window may be a little slower while the render shares the processors, but is never held for the render.
    assert got["longest_answer"] < max(5.0, 2 * got["baseline_answer"]), "the window did not answer for %s s" % got["longest_answer"]
    assert got["longest_answer"] < got["render_seconds"], got
    assert got["hidden"] == [] and got["same_nodes"], got
    assert "rendering in the background already" in got["twice"], got
    assert "not rendering in the background" in got["cancel_again"], got
    assert "table is not a camera" in got["not_a_camera"], got
    assert got["after_new_scene"] == [] and got["processes_left"] == [], got
    assert got["alive"] == "stillHere", got
    assert any("turntable: cancelled" in l for l in lines), lines
    assert any("cancelled: another scene was opened" in l for l in lines), lines
print("A render in the background from Compute passed.")
