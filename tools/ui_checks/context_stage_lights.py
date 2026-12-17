#!/usr/bin/env python3
"""Check a USD stage's own lights in the Lighting context under Xvfb, in the example `a_gallery_after_hours`: the
stage's node lists its eight lights as rows, seven on (their squares lit) and the cleaners' light off, and its
`evening` variant set as a row of its own (its square lit, a variant chosen); a click on the
moon's square turns it off (its visibility) and another turns it on; a row's right-click menu has Turn Off and
Select, Light Everything and Light Nothing, and Select selects the prim; undo takes back the last turn. With the
head selected, the vase spot's menu offers Light head, which lights it, and undo takes that back; the row's whole
text shows over it. Then the wrong way: the scene opened twice more,
the stage pointed at a file that is not there and back while the context is up, and a new scene.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_stage_lights.py build/Aztek/AppRun [folder for pictures].
With a folder, the app at 1920x1080 on the left and the Context View filling 1920x1080 on the right are saved there
as `stage_lights_two_screens.png`, placed with xdotool."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
example = Path(__file__).resolve().parents[2] / "examples/mantis/lighting/a_gallery_after_hours.ma"
with tempfile.TemporaryDirectory(prefix="aztek_context_stage_lights_") as directory:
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


def visible(light):
    # A prim's visibility reads as USD's token, inherited or invisible.
    return cmds.getAttr(proxy() + ",/Gallery/Lights/" + light + ".visibility") != "invisible"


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
    lit = squares()
    check["lit"] = len(lit)
    check["on"] = [visible(l) for l in ["moon", "dusk", "statueSpot", "vaseSpot", "wallWash", "exitSign", "torch", "cleaners"]]
    moon = lit[0]
    pitch = lit[1][1] - lit[0][1]
    # The moon's square: off, then on again.
    click((moon[0] + moon[2]) / 2, (moon[1] + moon[3]) / 2)
    check["moon_off"] = visible("moon")
    check["lit_after_off"] = len(squares())
    click((moon[0] + moon[2]) / 2, (moon[1] + moon[3]) / 2)
    check["moon_on"] = visible("moon")
    check["lit_after_on"] = len(squares())
    # Undo takes the last turn back: the moon is off again; redo turns it on.
    cmds.undo()
    check["undone"] = visible("moon")
    cmds.redo()
    check["redone"] = visible("moon")
    # The vase spot's row (the fourth): its right-click menu, Select picked with the pointer.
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

    gx, gy = at(moon[2] + 60, (moon[1] + moon[3]) / 2 + 3 * pitch)
    xdotool("mousemove", gx, gy)
    settle(0.2)
    QTimer.singleShot(1200, pick("Select"))
    subprocess.Popen(["xdotool", "click", "3"])
    settle(3.0)
    check["menu"] = list(entries)
    check["selected"] = cmds.ls(sl=True) or []
    # The head selected (as the outliner or the view would), the vase spot's menu offers to light it: picked, the spot
    # lights the vase and the head, and undo takes it back.
    vase = proxy() + ",/Gallery/Lights/vaseSpot"
    cmds.select(proxy() + ",/Gallery/Sculptures/head", r=True)
    settle(1.0)
    xdotool("mousemove", gx, gy)
    settle(0.2)
    QTimer.singleShot(1200, pick("Light head"))
    subprocess.Popen(["xdotool", "click", "3"])
    settle(3.0)
    check["link_menu"] = list(entries)
    check["linked"] = cmds.usdPrim(vase, q=True, lightLinks=True)["text"]
    cmds.undo()
    check["unlinked"] = cmds.usdPrim(vase, q=True, lightLinks=True)["text"]
    cmds.redo()
    settle(1.0)
    # The row's whole text shows over it, as the node's width cuts it short.
    from PySide6.QtWidgets import QToolTip
    xdotool("mousemove", gx + 3, gy)
    settle(1.5)
    check["tooltip"] = QToolTip.text() if QToolTip.isVisible() else ""
    if keep:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                w.close()
        settle(2.5)
        subprocess.run(["import", "-window", "root", str(Path(keep) / "stage_lights_two_screens.png")], check=True)
    cmds.select(cl=True)
    # The wrong way: opened again twice, the stage's file taken away and given back with the context up, a new scene.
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
    assert got["on"] == [True, True, True, True, True, True, True, False], "seven lights on and the cleaners' off: %r" % got
    assert got["lit"] == 8, "a lit square for each light on, and one for the evening variant set: %r" % got
    assert got["moon_off"] is False and got["lit_after_off"] == got["lit"] - 1, "the moon's square turns it off: %r" % got
    assert got["moon_on"] is True and got["lit_after_on"] == got["lit"], "and on again: %r" % got
    assert got["undone"] is False and got["redone"] is True, "undo and redo: %r" % got
    assert got["menu"] == ["Turn Off", "Select", "Light Everything", "Light Nothing"], "a row's menu: %r" % got
    assert got["link_menu"] == ["Turn Off", "Select", "Light head", "Light Everything", "Light Nothing"], "with a prim selected: %r" % got
    assert got["tooltip"].endswith("only vase, head"), "a row's whole text over it: %r" % got
    assert got["linked"] == "only vase, head" and got["unlinked"] == "only vase", "the head lit from the menu, undone: %r" % got
    assert any(s.endswith(",/Gallery/Lights/vaseSpot") for s in got["selected"]), "Select selects the prim: %r" % got
    assert got["reopened"] == [got["lit"]] * 2, "opened again: %r" % got
    assert got["no_file"] == 0 and got["file_back"] == got["lit"], "a missing file, then the file back: %r" % got
    assert got["empty"] == [] and got["alive"] == "stillHere", got
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or l.startswith("# Error")]
    assert not errors, "error lines: %s" % errors
print("A stage's lights in the Lighting context passed.")
