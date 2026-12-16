#!/usr/bin/env python3
"""Check the modelling node's list of edits in the Geometry context under Xvfb, with real clicks from xdotool: the
square of an edit that is off turns it on and again off, Move Up in a row's right-click menu moves the edit, the
settings window opened by a double click on a row changes a setting (typed in) as one step of undo, Cancel there
changes nothing, and a wrong value typed in is an error that changes nothing.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" fold_rows.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
scenes = Path(__file__).resolve().parents[2] / "tests/unit_scenes"

with tempfile.TemporaryDirectory(prefix="aztek_fold_rows_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint, QTimer
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QDialog, QLineEdit, QWidget
from maya import cmds

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
scenes = Path(os.environ["AZTEK_SCENES"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
LIT = (232, 200, 110)


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def screen(name):
    if keep:
        settle(1.5)
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (name + ".png")))


def patches():
    # Every patch of the lit colour as (left, top, right, bottom) in the canvas's own units: the node's button and the
    # squares of the rows that are on.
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
    # The rows' squares: small, about as wide as tall, top down.
    found = [b for b in patches() if 3 < b[2] - b[0] < 40 and abs((b[2] - b[0]) - (b[3] - b[1])) <= 2]
    return sorted(found, key=lambda b: b[1])


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def at(x, y):
    p = canvas().mapToGlobal(QPoint(int(x), int(y)))
    return p.x(), p.y()


def click(x, y, button=1, times=1):
    gx, gy = at(x, y)
    xdotool("mousemove", gx, gy)
    settle(0.2)
    xdotool("click", "--repeat", times, "--delay", 80, button)
    settle(0.6)


def place(widget, x, y, w, h):
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)


def rows_now():
    return cmds.polyEdits("boxEdits", q=True)


def on(i):
    return cmds.polyEdits("boxEdits", q=True, index=i, on=True)


def setting(i, name):
    pairs = cmds.polyEdits("boxEdits", q=True, index=i, settings=True)
    return pairs[pairs.index(name) + 1]


check = {}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    wide = QApplication.primaryScreen().size().width() >= 3840
    if wide:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(str(scenes / "geometry/edits_of_a_fold_changed_one_by_one.ma"), o=True, f=True)
    cmds.select("box")
    cmds.contextView(context="geometry", root="box")
    cmds.ScriptEditor()
    settle(1.0)
    if wide:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                place(w, 330, 700, 1100, 300)
    cmds.select(clear=True)
    # The box filling the view, and the Script Editor's history clear of this script's own lines.
    cmds.viewFit("persp", all=True)
    try:
        cmds.scriptEditorInfo(clearHistory=True)
    except Exception:
        pass
    settle(1.0)
    check["order"] = rows_now()
    check["on"] = [on(i) for i in range(5)]
    lit = squares()
    check["lit"] = len(lit)
    screen("fold_rows_1_listed")
    # Rows 0, 1, 2 and 4 are lit; the fourth, off, is a pitch below the third.
    pitch = lit[1][1] - lit[0][1]
    off = (lit[2][0], lit[2][1] + pitch, lit[2][2], lit[2][3] + pitch)
    row_y = lambda k: (lit[0][1] + lit[0][3]) / 2 + k * pitch
    text_x = lit[0][2] + 40

    # The square of the edit that is off turns it on, and again off.
    click((off[0] + off[2]) / 2, (off[1] + off[3]) / 2)
    check["turned_on"] = on(3)
    check["lit_after_on"] = len(squares())
    click((off[0] + off[2]) / 2, (off[1] + off[3]) / 2)
    check["turned_off"] = on(3)

    # The smooth's row: its right-click menu, and Move Up picked with the pointer.
    entries = []

    def pick(label, shot):
        def go():
            menu = QApplication.activePopupWidget()
            if menu is None:
                return
            entries[:] = [a.text() for a in menu.actions()]
            if shot and keep:
                QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (shot + ".png")))
            wanted = [a for a in menu.actions() if a.text() == label]
            if wanted:
                spot = menu.mapToGlobal(menu.actionGeometry(wanted[0]).center())
                subprocess.Popen(["sh", "-c", "xdotool mousemove %d %d; sleep 0.3; xdotool click 1" % (spot.x(), spot.y())])
            else:
                subprocess.Popen(["xdotool", "key", "Escape"])
        return go

    gx, gy = at(text_x, row_y(4))
    xdotool("mousemove", gx, gy)
    settle(0.2)
    QTimer.singleShot(1200, pick("Move Up", "fold_rows_2_menu"))
    subprocess.Popen(["xdotool", "click", "3"])
    settle(3.0)
    check["menu"] = list(entries)
    check["after_move"] = rows_now()

    # A double click on the bevel's row: its settings, offset typed in, OK.
    def type_in(value, accept, shot=None):
        def go():
            dialog = next((w for w in QApplication.topLevelWidgets() if isinstance(w, QDialog) and w.isVisible() and w.objectName() == "contextEditSettings"), None)
            if dialog is None:
                check.setdefault("no_dialog", 0)
                check["no_dialog"] += 1
                return
            field = dialog.findChild(QLineEdit, "setting_offset")
            spot = field.mapToGlobal(field.rect().center())
            keys = "ctrl+a" + (" Return" if accept else " Escape")
            shot_cmd = ""
            subprocess.Popen(["sh", "-c", "xdotool mousemove %d %d; sleep 0.2; xdotool click 1; sleep 0.2; xdotool key ctrl+a; xdotool type --delay 40 '%s'; sleep 1.8; %s xdotool key %s"
                              % (spot.x(), spot.y(), value, shot_cmd, "Return" if accept else "Escape")])
            if shot and keep:
                QTimer.singleShot(1500, lambda: QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (shot + ".png"))))
        return go

    QTimer.singleShot(1500, type_in("0.2", True, "fold_rows_3_settings"))
    click(text_x, row_y(0), 1, 2)
    settle(5.0)
    check["offset_after_ok"] = float(setting(0, "offset"))
    # Cancel changes nothing.
    QTimer.singleShot(1500, type_in("0.05", False))
    click(text_x, row_y(0), 1, 2)
    settle(5.0)
    check["offset_after_cancel"] = float(setting(0, "offset"))
    # A wrong value is an error, and nothing changes.
    QTimer.singleShot(1500, type_in("lots", True))
    click(text_x, row_y(0), 1, 2)
    settle(5.0)
    check["offset_after_wrong"] = float(setting(0, "offset"))
    screen("fold_rows_4_after")
    # One step of undo takes the setting back.
    cmds.undo()
    check["offset_after_undo"] = float(setting(0, "offset"))
    check["alive"] = cmds.polyCube(name="stillHere")[0]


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
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_SCENES=str(scenes), AZTEK_ECHO="1")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=300, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed_probe" not in got, got["failed_probe"]
    order = ["polyBevel3", "polyTweak", "polyExtrudeFace", "polyExtrudeFace", "polySmoothFace"]
    assert got["order"] == order and got["on"] == [True, True, True, False, True], got
    assert got["lit"] == 4, "four rows on, one off: %r" % got
    assert got["turned_on"] is True and got["lit_after_on"] == 5 and got["turned_off"] is False, "the square turns the edit: %r" % got
    assert got["menu"] == ["Turn Off", "Settings...", "Move Up", "Take Out"], "the last row's menu: %r" % got
    assert got["after_move"] == order[:3] + ["polySmoothFace", "polyExtrudeFace"], "Move Up moved the smooth: %r" % got
    assert "no_dialog" not in got, "a double click on the row opens its settings: %r" % got
    assert abs(got["offset_after_ok"] - 0.2) < 1e-9, got
    assert abs(got["offset_after_cancel"] - 0.2) < 1e-9 and abs(got["offset_after_wrong"] - 0.2) < 1e-9, got
    assert abs(got["offset_after_undo"] - 0.1) < 1e-9, "one step of undo: %r" % got
    assert got["alive"] == "stillHere", got
    said = [l for l in done.stderr.splitlines() if "polyEdits" in l or "Error" in l]
    assert any("offset takes a number, not lots" in l for l in said), done.stderr[-3000:]
    if pictures:
        (pictures / "fold_rows_script_editor_lines.txt").write_text("\n".join(said) + "\n")
print("Fold rows passed.")
