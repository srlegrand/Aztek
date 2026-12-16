#!/usr/bin/env python3
"""Check that a node's button in the Context View is clear of the node beside it, stays in sight when a node is
moved over it, and takes the click, under Xvfb.
Usage: context_buttons.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "examples/mantis"
with tempfile.TemporaryDirectory(prefix="aztek_context_buttons_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import time
from pathlib import Path
from PySide6.QtCore import QEvent, QPoint, QPointF, Qt
from PySide6.QtGui import QImage, QMouseEvent
from PySide6.QtWidgets import QApplication, QWidget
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


def picture(name=None):
    image = canvas().grab().toImage()
    if keep and name:
        image.save(str(Path(keep) / (name + ".png")))
    return image


def buttons(image):
    # Each button as (left, top, right, bottom) in the canvas's own units, left to right then top down: the patches
    # of the button's colour, joined where they touch.
    image = image.convertToFormat(QImage.Format_RGB888)
    data, line, want = bytes(image.constBits()), image.bytesPerLine(), bytes(BUTTON)
    runs = []
    for y in range(image.height()):
        row = data[y * line:y * line + image.width() * 3]
        x = 0
        while x < image.width():
            if row[x * 3:x * 3 + 3] == want:
                start = x
                while x < image.width() and row[x * 3:x * 3 + 3] == want:
                    x += 1
                runs.append((y, start, x - 1))
            else:
                x += 1
    boxes = []
    for y, a, b in runs:
        for box in boxes:
            # The word in a button cuts its rows into pieces: join anything close.
            if a <= box[2] + 4 and b >= box[0] - 4 and box[1] - 2 <= y <= box[3] + 2:
                box[0], box[1], box[2], box[3] = min(box[0], a), min(box[1], y), max(box[2], b), max(box[3], y)
                break
        else:
            boxes.append([a, y, b, y])
    ratio = image.width() / max(1, canvas().width())
    found = [tuple(v / ratio for v in box) for box in boxes if box[2] - box[0] > 12 and box[3] - box[1] > 6]
    return sorted(found, key=lambda b: (round(b[1] / 10), b[0]))


def mouse(kind, at, button, buttons):
    where = QPointF(at[0], at[1])
    QApplication.sendEvent(canvas(), QMouseEvent(kind, where, canvas().mapToGlobal(where), button, buttons, Qt.NoModifier))


def click(at):
    mouse(QEvent.MouseButtonPress, at, Qt.LeftButton, Qt.LeftButton)
    mouse(QEvent.MouseButtonRelease, at, Qt.LeftButton, Qt.NoButton)
    settle()


def drag(a, b):
    mouse(QEvent.MouseButtonPress, a, Qt.LeftButton, Qt.LeftButton)
    for k in range(1, 9):
        mouse(QEvent.MouseMove, (a[0] + (b[0] - a[0]) * k / 8, a[1] + (b[1] - a[1]) * k / 8), Qt.NoButton, Qt.LeftButton)
        settle(0.03)
    mouse(QEvent.MouseButtonRelease, b, Qt.LeftButton, Qt.NoButton)
    settle()


check = {}


def run():
    # The workspace that gives the Context View half a screen, so the buttons are large enough to read.
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    # Five outputs in a row and the job under them: six Run buttons, each whole.
    cmds.file(str(examples / "../../tests/unit_scenes/compute/five_outputs_one_job.ma"), o=True, f=True)
    cmds.contextView(context="compute")
    settle(1.0)
    found = buttons(picture("compute_five_outputs"))
    check["compute"] = [[round(b[2] - b[0]), round(b[3] - b[1])] for b in found]

    # A row with nothing wired: three Download buttons and two Run.
    cmds.file(str(examples / "../../tests/unit_scenes/machine_learning/models_to_choose_from.ma"), o=True, f=True)
    cmds.contextView(context="ml")
    settle(1.0)
    found = buttons(picture("ml_models_to_choose_from"))
    check["ml"] = [[round(b[2] - b[0]), round(b[3] - b[1])] for b in found]

    # The last node of the row is moved onto the button of the one before it: the button is still whole, and a
    # click on it is the button's (askShort has no model, so Run says so and askLong stays where it was put).
    widths = sorted(found, key=lambda b: b[0])
    target, mover = widths[-2], widths[-1]
    # Held by its right end, clear of the ports in its middle.
    grip = (mover[0] - 30, (mover[1] + mover[3]) / 2)
    drag(grip, (grip[0] - (mover[0] - target[0]) + 70, grip[1]))
    after = buttons(picture("ml_a_node_moved_over_a_button"))
    check["covered"] = [[round(b[2] - b[0]), round(b[3] - b[1])] for b in after]
    check["moved"] = round(sorted(after, key=lambda b: b[0])[-1][0]) != round(mover[0])
    again = [b for b in after if abs(b[0] - target[0]) < 2]
    check["still_there"] = len(again) == 1
    before = cmds.ls(sl=True) or []
    click(((target[0] + target[2]) / 2, (target[1] + target[3]) / 2))
    # A click that reached the node under the button would have selected it.
    check["click_selected"] = sorted(set(cmds.ls(sl=True) or []) - set(before))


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
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_EXAMPLES=str(examples), AZTEK_ECHO="1")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=180, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]

    def whole(sizes, count, what):
        assert len(sizes) == count, "%s: %d buttons, not %d: %r" % (what, len(sizes), count, sizes)
        assert all(abs(h - sizes[0][1]) <= 1 for _, h in sizes), "%s: every button as tall as the next: %r" % (what, sizes)

    whole(got["compute"], 6, "five outputs and a job")
    assert max(w for w, _ in got["compute"]) - min(w for w, _ in got["compute"]) <= 1, "six Run buttons of one width: %r" % got["compute"]
    whole(got["ml"], 5, "three models and two questions")
    wide = sorted(w for w, _ in got["ml"])
    assert wide[1] - wide[0] <= 1 and wide[4] - wide[2] <= 1 and wide[2] > wide[1] + 8, "two Run and three Download: %r" % got["ml"]
    assert got["moved"] is True, "the last node moved: %r" % got
    assert sorted(got["covered"]) == sorted(got["ml"]) and got["still_there"] is True, "a node moved over a button leaves it whole: %r" % got
    assert got["click_selected"] == [], "the click was the button's, not the node's under it: %r" % got
    assert "mlRun" in done.stderr and "no model is wired into it" in done.stderr, "Run ran: %s" % done.stderr[-600:]
print("Context View buttons passed.")
