#!/usr/bin/env python3
"""Check making and editing a stage's render settings in the Lighting context under Xvfb, in the example
`a_gallery_after_hours` (Lighting 6.1e3b). With the stage selected, Tab, "Render Settings from" and Return make
settings from the scene's own (its size, its render camera written into the stage, a product of its AOVs); a double
click on the new settings' row opens its settings and a resolution typed in and OK sets it; right click on the row has
Make Default, Render (which writes the product at that size) and Add Product of the Scene's AOVs; Take Out on the new
product's row takes it out again. Then the wrong ways: a resolution of 0 0 (an error line, nothing changed), Cancel
(nothing runs), the Tab entry for the selected camera with no camera selected (an error, nothing made); five undos
(and those of the selection) leave the stage as the example has it, and a new scene.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_stage_render_settings_edit.py build/Aztek/AppRun [folder].
With a folder, the app at 1920x1080 on the left and the Context View filling 1920x1080 on the right are saved there
as `stage_render_settings_edit_two_screens.png` (the rows after the edits) and
`stage_render_settings_edit_dialog.png` (the settings window over them)."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
example = Path(__file__).resolve().parents[2] / "examples/mantis/lighting/a_gallery_after_hours.ma"
with tempfile.TemporaryDirectory(prefix="aztek_context_stage_render_settings_edit_") as directory:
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
import maya.mel as mel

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


def place(widget, x, y, w, h):
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)


def proxy():
    return cmds.ls(type="mayaUsdProxyShape", long=True)[0]


def query(path):
    return json.loads(json.dumps(cmds.usdRenderSettings(proxy() + "," + path)))


check = {}


def images():
    return Path(cmds.workspace(q=True, rootDirectory=True)) / "images"


def menu_pick(x, y, label, entries):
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
    gx, gy = at(x, y)
    xdotool("mousemove", gx, gy)
    settle(0.2)
    QTimer.singleShot(1200, go)
    subprocess.Popen(["xdotool", "click", "3"])
    settle(3.0)


def edit_row(x, y, field, value, accept, shot=None):
    # A double click on the row; in its settings window, the field typed over, then Return (OK) or Escape (Cancel).
    seen = {}

    def go(tries=20):
        dialog = next((w for w in QApplication.topLevelWidgets() if isinstance(w, QDialog) and w.isVisible() and w.objectName() == "contextEditSettings"), None)
        if dialog is None:
            # Not up yet: look again a little later, so a slow window is not left open with nobody to close it.
            if tries > 0:
                QTimer.singleShot(500, lambda: go(tries - 1))
            return
        seen["fields"] = sorted(e.objectName() for e in dialog.findChildren(QLineEdit))
        line = dialog.findChild(QLineEdit, "setting_" + field)
        spot = line.mapToGlobal(line.rect().center())
        shoot = ("import -window root '%s';" % shot) if shot else ""
        subprocess.Popen(["sh", "-c", "xdotool mousemove %d %d; sleep 0.2; xdotool click 1; sleep 0.2; xdotool key ctrl+a; xdotool type --delay 40 '%s'; sleep 1.2; %s xdotool key %s"
                          % (spot.x(), spot.y(), value, shoot, "Return" if accept else "Escape")])
    QTimer.singleShot(1500, lambda: go())
    gx, gy = at(x, y)
    xdotool("mousemove", gx, gy)
    settle(0.2)
    xdotool("click", "--repeat", "2", "--delay", "80", "1")
    settle(6.0)
    return seen


def tab_pick(text):
    # The Tab menu over an empty part of the view (focus given to the view without a click, which would clear the
    # selection the entry works on), the entry's words typed into its search, Return.
    c = canvas()
    c.window().activateWindow()
    c.setFocus()
    gx, gy = at(c.width() - 120, c.height() - 80)
    xdotool("mousemove", gx, gy)
    settle(0.5)
    QTimer.singleShot(900, lambda: subprocess.Popen(["sh", "-c", "xdotool type --delay 30 '%s'; sleep 0.4; xdotool key Return" % text]))
    xdotool("key", "Tab")
    settle(4.0)


def wait_for(paths, seconds):
    end = time.time() + seconds
    while time.time() < end and not all(p.exists() for p in paths):
        settle(0.5)
    settle(1.0)


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    if QApplication.primaryScreen().size().width() >= 3840:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(scene, o=True, f=True)
    cmds.currentTime(60)
    cmds.setAttr("defaultHaroldRenderOptions.AASamples", 2)
    cmds.select(cmds.listRelatives(proxy(), parent=True, fullPath=True)[0], r=True)
    cmds.contextView(context="lighting")
    settle(2.0)
    check["before"] = cmds.usdRenderSettings(proxy(), list=True)
    lit = squares()
    first = lit[0]
    pitch = lit[1][1] - lit[0][1]
    row = lambda k: (first[2] + 80, (first[1] + first[3]) / 2 + k * pitch)

    # Tab: Render Settings from the Scene, with the stage selected.
    tab_pick("Render Settings from")
    check["after_tab"] = cmds.usdRenderSettings(proxy(), list=True)
    made = query("/Render/settings")
    check["made_camera"] = made["camera"]
    check["made_products"] = [p["path"] for p in made["products"]]
    # The rows: eight lights, statueShot and its two products, then the new settings (11) and its product (12).
    shot = str(Path(keep) / "stage_render_settings_edit_dialog.png") if keep else None
    seen = edit_row(*row(11), "resolution", "160 90", True, shot)
    check["fields"] = seen.get("fields", [])
    check["resolution"] = query("/Render/settings")["resolution"]

    entries = []
    menu_pick(*row(11), "Make Default", entries)
    check["menu"] = entries
    check["default"] = query("/Render/settings")["default"]

    out = images()
    target = out / "settings.exr"
    if target.exists():
        target.unlink()
    # The default comes first: now the new settings are row 8, its product 9, statueShot 10 and its products 11 and 12.
    menu_pick(*row(8), "Render", [])
    wait_for([target], 300)
    check["rendered"] = target.exists()

    menu_pick(*row(8), "Add Product of the Scene's AOVs", [])
    check["two_products"] = [p["path"] for p in query("/Render/settings")["products"]]
    if keep:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                w.close()
        settle(2.5)
        subprocess.run(["import", "-window", "root", str(Path(keep) / "stage_render_settings_edit_two_screens.png")], check=True)
    product_entries = []
    menu_pick(*row(10), "Take Out", product_entries)
    check["product_menu"] = product_entries
    check["one_product"] = [p["path"] for p in query("/Render/settings")["products"]]

    # The wrong ways: a size of nothing, Cancel, and the selected-camera entry with no camera selected.
    edit_row(*row(8), "resolution", "0 0", True)
    check["after_wrong"] = query("/Render/settings")["resolution"]
    edit_row(*row(8), "resolution", "320 180", False)
    check["after_cancel"] = query("/Render/settings")["resolution"]
    cmds.select(cmds.listRelatives(proxy(), parent=True, fullPath=True)[0], r=True)
    tab_pick("through the Selected Camera")
    check["after_no_camera"] = cmds.usdRenderSettings(proxy(), list=True)

    # Undo until the stage is as the example has it: Take Out, Add Product, Make Default, the resolution and the
    # settings made are a step each; selecting the stage (again, and by the clicks on its node) are steps of their own,
    # as in the reference. The wrong ways and Cancel left none.
    check["undo_names"] = []
    while len(check["undo_names"]) < 10 and "/Render/settings" in cmds.usdRenderSettings(proxy(), list=True):
        check["undo_names"].append(cmds.undoInfo(q=True, undoName=True))
        cmds.undo()
    settle(1.5)
    check["undone"] = cmds.usdRenderSettings(proxy(), list=True)
    check["default_back"] = cmds.usdRenderSettings(proxy())["path"]
    cmds.file(new=True, force=True)
    settle(1.0)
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
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=900, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    print(json.dumps(got, indent=1))
    if "failed" in got:
        print("\n".join(l for l in done.stderr.splitlines() if "Error" in l or "Warning" in l or "usdRenderSettings" in l or "Render Settings" in l)[-4000:])
    assert "failed" not in got, got["failed"]
    assert got["before"] == ["/Render/statueShot"], got
    assert got["after_tab"] == ["/Render/statueShot", "/Render/settings"], got
    assert got["made_camera"].startswith("/Render/Cameras/"), got
    assert got["made_products"] == ["/Render/Products/settings"], got
    assert "setting_resolution" in got["fields"] and "setting_productName" not in got["fields"], got
    assert got["resolution"] == [160, 90], got
    assert got["menu"] == ["Render", "Select", "Settings...", "Add Product of the Scene's AOVs", "Make Default"], got
    assert got["default"] is True, got
    assert got["rendered"], got
    assert got["two_products"] == ["/Render/Products/settings", "/Render/Products/settings1"], got
    assert got["product_menu"] == ["Render", "Select", "Settings...", "Take Out"], got
    assert got["one_product"] == ["/Render/Products/settings"], got
    assert got["after_wrong"] == [160, 90] and got["after_cancel"] == [160, 90], got
    assert got["after_no_camera"] == ["/Render/settings", "/Render/statueShot"], got
    assert got["undone"] == ["/Render/statueShot"] and got["default_back"] == "/Render/statueShot", got
    ours = [n for n in got["undo_names"] if n != "select"]
    assert len(ours) == 5, "five steps of ours: %r" % got["undo_names"]
    assert got["alive"] == "stillHere", got
    # The error lines are the two asked for: the size of nothing and no camera selected.
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or l.startswith("# Error")]
    assert len(errors) == 2 and "1 to 16384" in errors[0] and "Select a camera" in errors[1], "error lines: %s" % errors
print("Making and editing a stage's render settings in the Lighting context passed.")
