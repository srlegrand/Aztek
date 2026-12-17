#!/usr/bin/env python3
"""Check a USD stage's variant sets in the Lighting context under Xvfb, in the example `a_gallery_after_hours`
(Lighting 6.1e4a): the stage's `evening` set is the last row, after the eight lights; a click on its square steps to
opening night, which adds three lights (three more lit squares), and another steps back to after hours; its
right-click menu has Next, Choose and Select, and Choose openingNight picked with the pointer chooses it; undo and redo.
Then the wrong way: the square pressed ten times fast and undone ten times, a choice the set does not hold (its square
dark), the scene opened twice more, the stage pointed at a file that is not there and back, and a new scene.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_stage_variants.py build/Aztek/AppRun [folder for pictures].
With a folder, the app at 1920x1080 on the left and the Context View filling 1920x1080 on the right on opening night
are saved there as `stage_variants_two_screens.png`, placed with xdotool."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
example = Path(__file__).resolve().parents[2] / "examples/mantis/lighting/a_gallery_after_hours.ma"
with tempfile.TemporaryDirectory(prefix="aztek_context_stage_variants_") as directory:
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


def evening():
    return cmds.usdPrim(proxy() + ",/Gallery/Lights/Evening", q=True)["variantSets"][0]["selection"]


def lights():
    # The lights the evening set adds: the children of its prim.
    return len(cmds.usdPrim(proxy() + ",/Gallery/Lights/Evening", q=True, children=True) or [])


check = {"reopened": []}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    wide = QApplication.primaryScreen().size().width() >= 3840
    if wide:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(scene, o=True, f=True)
    cmds.currentTime(60)
    cmds.select(cl=True)
    cmds.contextView(context="lighting")
    settle(2.0)
    check["start"] = evening()
    check["lit"] = len(squares())
    # The evening row is the last row: its square steps to opening night, which adds three lights, and back.
    var = squares()[-1]
    click((var[0] + var[2]) / 2, (var[1] + var[3]) / 2)
    settle(1.0)
    check["after_one"] = evening()
    check["lit_opening"] = len(squares())
    var = squares()[-1]
    click((var[0] + var[2]) / 2, (var[1] + var[3]) / 2)
    settle(1.0)
    check["after_two"] = evening()
    check["lit_after_two"] = len(squares())
    # Its menu, Choose openingNight picked with the pointer.
    entries = []

    def pick(label):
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
        return go

    var = squares()[-1]
    gx, gy = at(var[2] + 60, (var[1] + var[3]) / 2)
    xdotool("mousemove", gx, gy)
    settle(0.2)
    QTimer.singleShot(1200, pick("Choose openingNight"))
    subprocess.Popen(["xdotool", "click", "3"])
    settle(3.0)
    check["menu"] = list(entries)
    check["chosen"] = evening()
    check["lights_opening"] = lights()
    if keep:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                w.close()
        # Time for the live preview to refine the opening night.
        settle(40.0)
        subprocess.run(["import", "-window", "root", str(Path(keep) / "stage_variants_two_screens.png")], check=True)
    # Undo takes the choice back; redo makes it again.
    cmds.undo()
    check["undone"] = evening()
    cmds.redo()
    check["redone"] = evening()
    # The wrong way: the square pressed ten times fast, then undone ten times.
    for _ in range(10):
        var = squares()[-1]
        gx, gy = at((var[0] + var[2]) / 2, (var[1] + var[3]) / 2)
        xdotool("mousemove", gx, gy)
        xdotool("click", 1)
        settle(0.15)
    settle(1.0)
    check["after_ten"] = evening()
    for _ in range(10):
        cmds.undo()
    settle(1.0)
    check["after_ten_undone"] = evening()
    # A choice the set does not hold: the row is struck out and its square dark.
    cmds.usdPrim(proxy() + ",/Gallery/Lights/Evening", setVariant=("evening", "noSuchNight"))
    settle(1.5)
    check["unknown_lit"] = len(squares())
    # Opened again twice, the file taken away and given back, a new scene.
    for _ in range(2):
        cmds.file(scene, o=True, f=True)
        settle(1.0)
        check["reopened"].append(len(squares()))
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
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=600, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]
    print(json.dumps(got, indent=1))
    assert got["start"] == "afterHours", got
    assert got["lit"] == 8, "seven lights on and the variant set: %r" % got
    assert got["after_one"] == "openingNight" and got["lit_opening"] == 11, "the square steps to opening night: %r" % got
    assert got["after_two"] == "afterHours" and got["lit_after_two"] == 8, "and round to after hours: %r" % got
    assert got["menu"] == ["Next: openingNight", "Choose openingNight", "Select"], "the row's menu: %r" % got
    assert got["chosen"] == "openingNight" and got["lights_opening"] == 3, "Choose: %r" % got
    assert got["undone"] == "afterHours" and got["redone"] == "openingNight", "undo and redo: %r" % got
    assert got["after_ten"] == "openingNight" and got["after_ten_undone"] == "openingNight", "ten steps and ten undos: %r" % got
    assert got["unknown_lit"] == 7, "a choice not in the set: its square dark: %r" % got
    assert got["reopened"] == [8, 8], "opened again: %r" % got
    assert got["no_file"] == 0 and got["file_back"] == 8, "a missing file, then the file back: %r" % got
    assert got["empty"] == [] and got["alive"] == "stillHere", got
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or l.startswith("# Error")]
    assert not errors, "error lines: %s" % errors
print("A stage's variant sets in the Lighting context passed.")
