#!/usr/bin/env python3
"""Check a USD stage's shots in the Lighting context under Xvfb, in the example `a_terrace_in_three_shots` (Lighting
6.1e4b), copied with its stage to a folder of its own so the stage is found beside the scene and nothing is written into
the repository. The scene opens with sh020 chosen: five lit lights and sh020's square. A click on sh030's square
chooses it (the candle comes on, the sun goes); its right-click menu has Sequence Alone, Next and Set Frame Range, and
Next: sh010 picked with the pointer chooses sh010; undo and redo. Then the wrong way: sh020's square pressed ten times
fast (choosing it and going back to the sequence alone in turn) and undone ten times, New Shot over the Sequence from
the sequence's menu (a new layer file beside the sequence's), the scene opened again with a shot's file taken away
(its row struck out, the rest as before), the stage pointed at a file that is not there and back, and a new scene.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_stage_shots.py build/Aztek/AppRun [folder for pictures].
With a folder, the app at 1920x1080 on the left and the Context View filling 1920x1080 on the right at dusk (sh020) are
saved there as `stage_shots_two_screens.png`, placed with xdotool."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
mantis = Path(__file__).resolve().parents[2] / "examples/mantis"
with tempfile.TemporaryDirectory(prefix="aztek_context_stage_shots_") as directory:
    work = Path(directory)
    (work / "lighting").mkdir()
    shutil.copy(mantis / "lighting/a_terrace_in_three_shots.ma", work / "lighting")
    shutil.copytree(mantis / "usd/a_terrace_in_three_shots", work / "usd/a_terrace_in_three_shots")
    os.symlink(mantis / "sourceimages", work / "sourceimages")
    example = work / "lighting/a_terrace_in_three_shots.ma"
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint, QTimer
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
scene = os.environ["AZTEK_EXAMPLE"]
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
LIT = (232, 200, 110)


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def patches():
    image = canvas().grab().toImage().convertToFormat(QImage.Format_RGB888)
    data, line, want = bytes(image.constBits()), image.bytesPerLine(), bytes(LIT)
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
                    if start <= box[2] + 2 and x - 1 >= box[0] - 2 and box[1] - 2 <= y <= box[3] + 2:
                        box[0], box[1], box[2], box[3] = min(box[0], start), min(box[1], y), max(box[2], x - 1), max(box[3], y)
                        break
                else:
                    boxes.append([start, y, x - 1, y])
            else:
                x += 1
    ratio = image.width() / max(1, canvas().width())
    return [tuple(v / ratio for v in b) for b in boxes]


def squares():
    found = [b for b in patches() if 3 < b[2] - b[0] < 40 and abs((b[2] - b[0]) - (b[3] - b[1])) <= 2]
    return sorted(found, key=lambda b: b[1])


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def at(x, y):
    p = canvas().mapToGlobal(QPoint(int(x), int(y)))
    return p.x(), p.y()


def click(x, y, button=1):
    gx, gy = at(x, y)
    xdotool("mousemove", gx, gy)
    settle(0.2)
    xdotool("click", button)
    settle(0.8)


def place(widget, x, y, w, h):
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)


def proxy():
    return cmds.ls(type="mayaUsdProxyShape", long=True)[0]


def shots():
    return cmds.usdShot(proxy(), query=True)


def chosen():
    return shots()["chosen"]


# What was found so far, written out at every step, so a check that hangs says where.
class Check(dict):
    def __setitem__(self, key, value):
        super().__setitem__(key, value)
        Path(os.environ["AZTEK_CONTEXT_PROBE"]).write_text(json.dumps(self))


check = Check()
# Where a row's square is: rows are a fixed pitch apart, read from the first two lights' squares (both lit at dusk).
geometry = {}


def shot_square(index):
    # The shots are the last three rows, after the sequence's row: index 0, 1, 2 for sh010, sh020, sh030.
    x, top, pitch = geometry["x"], geometry["sh020"], geometry["pitch"]
    return x, top + (index - 1) * pitch


def pick_from_menu(x, y, label, entries):
    def go():
        menu = QApplication.activePopupWidget()
        if menu is None:
            return
        entries[:] = [a.text() for a in menu.actions()]
        wanted = [a for a in menu.actions() if a.text() == label]
        if wanted:
            spot = menu.mapToGlobal(menu.actionGeometry(wanted[0]).center())
            subprocess.Popen(["sh", "-c", "xdotool mousemove %d %d; sleep 0.3; xdotool click 1" % (spot.x(), spot.y())])
        else:
            subprocess.Popen(["xdotool", "key", "Escape"])
    gx, gy = at(x + 80, y)
    xdotool("mousemove", gx, gy)
    settle(0.2)
    QTimer.singleShot(1200, go)
    subprocess.Popen(["xdotool", "click", "3"])
    settle(3.0)


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    wide = QApplication.primaryScreen().size().width() >= 3840
    if wide:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(scene, o=True, f=True)
    cmds.currentTime(1030)
    cmds.select(cl=True)
    cmds.contextView(context="lighting")
    settle(2.0)
    check["start"] = chosen()
    found = squares()
    check["lit"] = len(found)
    # Lit at dusk: sun, sky, fill, street lamp, window (the candle is off), then sh020's square, the last one.
    geometry["x"] = (found[0][0] + found[0][2]) / 2
    geometry["pitch"] = ((found[1][1] + found[1][3]) - (found[0][1] + found[0][3])) / 2
    geometry["sh020"] = (found[-1][1] + found[-1][3]) / 2
    if keep:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                w.close()
        settle(40.0)
        subprocess.run(["import", "-window", "root", str(Path(keep) / "stage_shots_two_screens.png")], check=True)
    # sh030's square chooses the night.
    click(*shot_square(2))
    settle(1.0)
    check["after_click"] = chosen()
    check["lit_night"] = len(squares())
    # Its menu: Next: sh010 picked with the pointer.
    entries = []
    pick_from_menu(*shot_square(2), "Next: sh010", entries)
    check["menu"] = list(entries)
    check["after_next"] = chosen()
    check["lit_afternoon"] = len(squares())
    cmds.undo()
    check["undone"] = chosen()
    cmds.redo()
    check["redone"] = chosen()
    # The wrong way: sh020's square pressed ten times fast, then undone ten times.
    for _ in range(10):
        gx, gy = at(*shot_square(1))
        xdotool("mousemove", gx, gy)
        xdotool("click", 1)
        settle(0.15)
    settle(1.0)
    check["after_ten"] = chosen()
    for _ in range(10):
        cmds.undo()
    settle(1.0)
    check["after_ten_undone"] = chosen()
    # A new shot from the sequence's menu: the row above sh010's.
    x, y = shot_square(0)
    entries = []
    pick_from_menu(x, y - geometry["pitch"], "New Shot over the Sequence", entries)
    check["sequence_menu"] = list(entries)
    check["after_new"] = chosen()
    check["new_file"] = (Path(scene).parent.parent / "usd/a_terrace_in_three_shots/sh040.usda").is_file()
    check["shots_after_new"] = [s["name"] for s in shots()["shots"]]
    # Opened again with sh010's file taken away: its row says so, the others are there.
    (Path(scene).parent.parent / "usd/a_terrace_in_three_shots/sh010.usda").unlink()
    cmds.file(scene, o=True, f=True)
    settle(1.5)
    got = shots()
    check["reopened"] = [(s["name"], s["missing"]) for s in got["shots"]]
    check["reopened_chosen"] = got["chosen"]
    check["reopened_lit"] = len(squares())
    try:
        cmds.usdShot(proxy(), choose="sh010")
        check["missing_chosen"] = "no error"
    except RuntimeError as e:
        check["missing_chosen"] = str(e)
    cmds.setAttr(proxy() + ".filePath", "/no/such/stage.usda", type="string")
    settle(1.5)
    check["no_file"] = len(squares())
    cmds.undo()
    settle(1.5)
    check["file_back"] = len(squares())
    cmds.file(new=True, force=True)
    settle(1.0)
    check["empty"] = cmds.ls(type="mayaUsdProxyShape") or []
    check["alive"] = cmds.polyCube(name="stillHere")[0]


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
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_EXAMPLE=str(example), AZTEK_ECHO="1")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    try:
        done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=900, stderr=subprocess.PIPE, text=True)
    except subprocess.TimeoutExpired:
        raise SystemExit("Aztek did not finish; got as far as: %s" % (result.read_text() if result.exists() else "nothing"))
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]
    print(json.dumps(got, indent=1))
    assert got["start"] == "sh020", got
    assert got["lit"] == 6, "five lights on at dusk and sh020's square: %r" % got
    assert got["after_click"] == "sh030" and got["lit_night"] == 6, "sh030's square: the candle on, the sun off: %r" % got
    assert got["menu"] == ["Sequence Alone", "Next: sh010", "Set Frame Range"], "the chosen shot's menu: %r" % got
    assert got["after_next"] == "sh010" and got["lit_afternoon"] == 5, "Next: sh010, the lamps off: %r" % got
    assert got["undone"] == "sh030" and got["redone"] == "sh010", "undo and redo: %r" % got
    assert got["after_ten"] in ("", "sh020") and got["after_ten_undone"] == "sh010", "ten presses and ten undos: %r" % got
    assert got["sequence_menu"] == ["Sequence Alone", "Set Frame Range", "New Shot over the Sequence"], got
    assert got["after_new"] == "sh040" and got["new_file"] and got["shots_after_new"] == ["sh010", "sh020", "sh030", "sh040"], got
    assert got["reopened"] == [["sh010", True], ["sh020", False], ["sh030", False]], "opened with sh010's file gone: %r" % got
    assert "can't be read" in got["missing_chosen"], got
    assert got["no_file"] == 0 and got["file_back"] == got["reopened_lit"], "a missing file, then the file back: %r" % got
    assert got["empty"] == [] and got["alive"] == "stillHere", got
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or l.startswith("# Error")]
    assert not errors, "error lines: %s" % errors
print("A stage's shots in the Lighting context passed.")
