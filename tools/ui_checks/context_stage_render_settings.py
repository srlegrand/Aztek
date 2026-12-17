#!/usr/bin/env python3
"""Check a USD stage's render settings in the Lighting context under Xvfb, in the example `a_gallery_after_hours`
(Lighting 6.1e3a): the stage's line counts one render settings, its node lists the settings `statueShot` (the
default) under its eight lights with a row for each of its two products; the settings row's right-click menu has
Render and Select; Render, picked with the pointer, writes the statue's EXR (beauty, albedo, normals, depth) for the
current frame and the preview PNG with its diffuse part beside it, at the products' sizes; Select on a product's row
selects its prim. Then the wrong way: Render again (the same files), the stage pointed at a file that is not there
and Render asked from MEL (an error, nothing written, the app goes on), the file given back, and a new scene.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_stage_render_settings.py build/Aztek/AppRun [folder for pictures].
With a folder, the app at 1920x1080 on the left and the Context View filling 1920x1080 on the right are saved there
as `stage_render_settings_two_screens.png`, placed with xdotool, and the preview Harold wrote as
`stage_render_settings_preview.png`."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
example = Path(__file__).resolve().parents[2] / "examples/mantis/lighting/a_gallery_after_hours.ma"
with tempfile.TemporaryDirectory(prefix="aztek_context_stage_render_settings_") as directory:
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


def wait_for(paths, seconds):
    end = time.time() + seconds
    while time.time() < end and not all(p.exists() for p in paths):
        settle(0.5)
    settle(1.0)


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
    check["list"] = cmds.usdRenderSettings(proxy(), list=True)
    lit = squares()
    moon = lit[0]
    pitch = lit[1][1] - lit[0][1]
    row = lambda k: (moon[2] + 80, (moon[1] + moon[3]) / 2 + k * pitch)
    out = images()
    files = [out / "gallery_statue.0060.exr", out / "gallery_statue_preview.png", out / "gallery_statue_preview_diffuse.png"]
    for f in files:
        if f.exists():
            f.unlink()
    # The settings' row, the ninth under the eight lights: Render.
    entries = []
    menu_pick(*row(8), "Render", entries)
    wait_for(files, 300)
    check["menu"] = list(entries)
    check["written"] = [f.name for f in files if f.exists()]
    if files[1].exists():
        size = QImage(str(files[1])).size()
        check["preview_size"] = [size.width(), size.height()]
        if keep:
            QImage(str(files[1])).save(str(Path(keep) / "stage_render_settings_preview.png"))
    stamp = files[0].stat().st_mtime if files[0].exists() else 0
    # A product's row: Select selects its prim.
    entries2 = []
    menu_pick(*row(9), "Select", entries2)
    settle(3.0)
    check["product_menu"] = list(entries2)
    check["selected"] = cmds.ls(sl=True) or []
    if keep:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                w.close()
        settle(2.5)
        subprocess.run(["import", "-window", "root", str(Path(keep) / "stage_render_settings_two_screens.png")], check=True)
    cmds.select(cl=True)
    # The wrong way: Render again from MEL (the same files, newer), the stage's file taken away and Render asked, given
    # back, opened again, and a new scene.
    again = mel.eval('usdRenderSettings -render "%s"' % proxy())
    check["again"] = [Path(f).name for f in again]
    check["newer"] = files[0].exists() and files[0].stat().st_mtime >= stamp
    cmds.setAttr(proxy() + ".filePath", "/no/such/stage.usda", type="string")
    settle(1.5)
    try:
        mel.eval('usdRenderSettings -render "%s"' % proxy())
        check["missing"] = "rendered"
    except Exception as e:
        check["missing"] = str(e)
    cmds.undo()
    settle(1.5)
    check["file_back"] = cmds.usdRenderSettings(proxy(), list=True)
    for _ in range(2):
        cmds.file(scene, o=True, f=True)
        settle(1.0)
        check["reopened"].append(len(squares()))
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
    assert got["list"] == ["/Render/statueShot"], got
    assert got["menu"] == ["Render", "Select", "Settings...", "Add Product of the Scene's AOVs"], "the settings row's menu: %r" % got
    assert got["written"] == ["gallery_statue.0060.exr", "gallery_statue_preview.png", "gallery_statue_preview_diffuse.png"], got
    assert got["preview_size"] == [480, 270], "the preview product's own size: %r" % got
    assert got["product_menu"] == ["Render", "Select", "Settings...", "Take Out"], got
    assert any(s.endswith(",/Render/Products/statue") for s in got["selected"]), "Select selects the product: %r" % got
    assert got["again"] == got["written"] and got["newer"], got
    assert "usdRenderSettings" in got["missing"] and got["missing"] != "rendered", got
    assert got["file_back"] == ["/Render/statueShot"], got
    assert got["reopened"] == [8, 8], "opened again, the squares of the seven lights on and the evening variant set: %r" % got
    assert got["empty"] == [] and got["alive"] == "stillHere", got
    # The one error line is the one asked for, the stage without its file.
    errors = [l for l in done.stderr.splitlines() if (l.startswith("// Error") or l.startswith("# Error")) and "no/such/stage" not in l and "usdRenderSettings" not in l]
    assert not errors, "error lines: %s" % errors
print("A stage's render settings in the Lighting context passed.")
