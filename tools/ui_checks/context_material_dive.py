#!/usr/bin/env python3
"""Going into a material in the Materials context, and its network in the UberShade, under Xvfb with xdotool. Opens
`the_apothecarys_shop` on a two-screen layout (Mantis - Two Screens: the application on the left 1920x1080, the
Context View on the right), selects the shop floor's material, gives the view the keys and presses I: the view shows
the material's own network and the path reads Materials / shopFloorSurface. Then it clicks Graph in UberShade over
the view: the UberShade opens with the same network in its work area. The wrong ways: the button pressed twice, the
UberShade closed and the button pressed again, the material deleted while the view is inside it (the whole context
comes back) and undone, a new scene while inside, a name that is not a material, and U back out. It fails when the
program falls, a step leaves an error in the Script Editor, or the view shows what it should not.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_material_dive.py build/Aztek/AppRun [folder for pictures]"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "examples/mantis"

with tempfile.TemporaryDirectory(prefix="aztek_material_dive_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint
from PySide6.QtWidgets import QAbstractButton, QApplication, QWidget
import shiboken6
from maya import cmds

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
examples = Path(os.environ["AZTEK_DIVE_EXAMPLES"])
keep = os.environ.get("AZTEK_DIVE_PICTURES")
check = {}


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def place(widget, x, y, w, h):
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def crumbs():
    # The path's buttons sit beside the up arrow (contextUp); the row is made again on each change.
    view = canvas().parentWidget()
    while view is not None and view.findChild(QWidget, "contextUp") is None:
        view = view.parentWidget()
    if view is None:
        return ["no path"]
    up = view.findChild(QWidget, "contextUp")
    row = up.parentWidget()
    out = []
    for b in row.findChildren(QAbstractButton):
        try:
            if shiboken6.isValid(b) and b.isVisible() and b.text() and b is not up and b.objectName() != "contextUp":
                out.append((b.x(), b.text()))
        except RuntimeError:
            pass
    return [t for _, t in sorted(out)]


def click(widget):
    at = widget.mapToGlobal(QPoint(widget.width() // 2, widget.height() // 2))
    xdotool("mousemove", at.x(), at.y())
    xdotool("click", 1)
    settle(1.0)


def bar_button(label):
    found = [b for b in canvas().findChildren(QAbstractButton) if b.isVisible() and b.text() == label]
    return found[0] if found else None


def key(k):
    c = canvas()
    c.setFocus()
    settle(0.2)
    xdotool("key", k)
    settle(1.0)


def ubershade():
    return [w for w in QApplication.topLevelWidgets() if w.isVisible() and w.windowTitle() == "UberShade"]


def shot(name):
    if keep:
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (name + ".png")))


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    check["two_screens"] = QApplication.primaryScreen().size().width() >= 3840
    if check["two_screens"]:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(str(examples / "materials/the_apothecarys_shop.ma"), o=True, f=True)
    for panel in set(cmds.getPanel(type="modelPanel") or []) & set(cmds.getPanel(visiblePanels=True) or []):
        cmds.modelEditor(panel, edit=True, displayTextures=True)
        if cmds.objExists("shotCam"):
            cmds.lookThru(panel, "shotCam")
    cmds.contextView(context="materials")
    settle(2.0)
    check["whole"] = len(cmds.contextView(nodes=True, context="materials"))
    # Into the floor's material: selected, then I on the view.
    cmds.select("shopFloorSurface", r=True)
    settle(0.5)
    key("i")
    check["crumbs_in"] = crumbs()
    check["inside"] = sorted(cmds.contextView(nodes=True, context="materials", root="shopFloorSurface"))
    check["button"] = bar_button("Graph in UberShade") is not None
    settle(20.0)
    shot("mantis-materials-into-a-material")
    # Its network in the UberShade, twice.
    for k in range(2):
        b = bar_button("Graph in UberShade")
        if b:
            click(b)
        settle(1.5)
    check["ubershade_open"] = len(ubershade())
    check["selected"] = cmds.ls(sl=True)
    hs = ubershade()
    if hs:
        place(hs[0], 1920, 0, 1920, 1080)
        settle(6.0)
        shot("mantis-materials-in-ubershade")
        # Closed, then the button again opens it again.
        hs[0].close()
        settle(1.0)
    check["ubershade_closed"] = len(ubershade())
    b = bar_button("Graph in UberShade")
    if b:
        click(b)
    check["ubershade_again"] = len(ubershade())
    for w in ubershade():
        w.close()
    settle(0.5)
    # The material deleted while the view is inside it: the whole context comes back; undo brings the material back.
    cmds.delete("shopFloorSurface")
    settle(1.5)
    check["crumbs_deleted"] = crumbs()
    check["button_deleted"] = bar_button("Graph in UberShade") is not None
    cmds.undo()
    settle(1.5)
    check["undo_back"] = cmds.objExists("shopFloorSurface")
    # Into another material by the command, then a new scene while inside.
    cmds.contextView(context="materials", root="copperSurface")
    settle(1.5)
    check["crumbs_copper"] = crumbs()
    cmds.file(new=True, force=True)
    settle(1.5)
    check["crumbs_new"] = crumbs()
    # A name that is not a material: the whole context.
    cmds.file(str(examples / "materials/the_apothecarys_shop.ma"), o=True, f=True)
    cmds.contextView(context="materials", root="floorTiles")
    settle(1.5)
    check["crumbs_texture"] = crumbs()
    # In again, and U back out.
    cmds.contextView(context="materials", root="marbleSurface")
    settle(1.5)
    key("u")
    check["crumbs_out"] = crumbs()
    check["alive"] = True


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_DIVE_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_DIVE_PROBE=str(result), AZTEK_DIVE_EXAMPLES=str(examples), AZTEK_ECHO="1")
    env.pop("MAYA_PROJECT", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_DIVE_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=900, stderr=subprocess.PIPE, text=True)
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or "Traceback" in l or "panicked" in l]
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\n%s" % (done.returncode, done.stderr[-2000:])}
    print(json.dumps(got, indent=1))
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got
    assert got["two_screens"], "the screen is not 3840 wide: run under xvfb-run -s '-screen 0 3840x1080x24'"
    assert got["crumbs_in"][-2:] == ["Materials", "shopFloorSurface"], got["crumbs_in"]
    assert "shopFloorSG" in got["inside"] and "floorTiles" in got["inside"] and "copperSurface" not in got["inside"], got["inside"]
    assert len(got["inside"]) < got["whole"], (got["inside"], got["whole"])
    assert got["button"], "Graph in UberShade over the view inside a material"
    assert got["ubershade_open"] == 1 and got["ubershade_closed"] == 0 and got["ubershade_again"] == 1, got
    assert got["selected"] == ["shopFloorSG", "shopFloorSurface"], got["selected"]
    assert got["crumbs_deleted"][-1] == "Materials" and not got["button_deleted"], got["crumbs_deleted"]
    assert got["undo_back"]
    assert got["crumbs_copper"][-1] == "copperSurface", got["crumbs_copper"]
    assert got["crumbs_new"][-1] == "Materials", got["crumbs_new"]
    assert got["crumbs_texture"][-1] == "Materials", got["crumbs_texture"]
    assert got["crumbs_out"][-1] == "Materials", got["crumbs_out"]
    assert not errors, "errors in the Script Editor:\n" + "\n".join(errors)
    print("Going into a material passed.")
