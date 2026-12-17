#!/usr/bin/env python3
"""Check the Render View's Layer field under Xvfb: it offers the scene's render layers, one layer chosen renders without
being left current in the scene, Every renderable layer renders the layers one after the other and keeps each image in
the list of snapshots under its layer's name, and Stop half way through a run keeps nothing more. The scene is the unit
scene `layers_rendered_one_by_one`.
Usage: xvfb-run -a -s "-screen 0 1920x1080x24" render_view_layers.py build/Aztek/AppRun [folder for pictures]."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
scene = Path(__file__).resolve().parents[2] / "tests/unit_scenes/lighting/layers_rendered_one_by_one.ma"
with tempfile.TemporaryDirectory(prefix="aztek_render_view_layers_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import os
import time
from pathlib import Path
from PySide6.QtCore import Qt
from PySide6.QtWidgets import QApplication, QComboBox, QDockWidget, QLabel, QListWidget, QToolBar, QWidget
from maya import cmds, mel

out = Path(os.environ["AZTEK_RVL_OUT"])
keep = os.environ.get("AZTEK_RVL_PICTURES")


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def say(*parts):
    with open(out / "probe.log", "a") as f:
        f.write(" ".join(str(p) for p in parts) + "\\n")


def fail(text):
    say("FAIL " + text)
    os._exit(1)


cmds.file(os.environ["AZTEK_RVL_SCENE"], open=True, force=True)
cmds.setAttr("defaultResolution.width", 480)
cmds.setAttr("defaultResolution.height", 270)
cmds.setAttr("defaultArnoldRenderOptions.AASamples", 2)
cmds.editRenderLayerGlobals(currentRenderLayer="crateAlone")
mel.eval("RenderViewWindow;")
settle(1.0)
main = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
view = main.findChild(QWidget, "haroldRenderView") or next((w for w in QApplication.topLevelWidgets() if w.objectName() == "haroldRenderView"), None)
if view is None:
    fail("no Render View")
dock = main.findChild(QDockWidget, "workspace_renderView")
if dock is not None:
    dock.setFloating(True)
    dock.resize(1100, 640)
    dock.move(60, 60)
settle(0.5)
layer = view.findChild(QComboBox, "renderViewLayer")
if layer is None or not layer.isVisible():
    fail("no Layer field in the Render View's toolbar")
items = [layer.itemText(i) for i in range(layer.count())]
say("layers offered", items)
if items != ["Current layer", "masterLayer", "ballAlone", "crateAlone", "markerOnly", "Every renderable layer"]:
    fail("layers offered: %s" % items)
toolbar = view.findChild(QToolBar)
render = next(a for a in toolbar.actions() if a.text() == "Render the current frame")
stop = next(a for a in toolbar.actions() if a.text() == "Stop rendering")
status = [l for l in view.findChildren(QLabel) if l.textInteractionFlags() & Qt.TextSelectableByMouse][-1]
snaps = view.findChild(QListWidget)


def wait_done(want_snaps=None):
    end = time.time() + 900
    while time.time() < end:
        settle(0.2)
        text = status.text()
        if text.startswith("Done") and "to go" not in text and (want_snaps is None or snaps.count() >= want_snaps):
            return text
    fail("the render did not end: " + status.text())


layer.setCurrentIndex(layer.findText("ballAlone"))
render.trigger()
text = wait_done()
say("one layer", text)
if "ballAlone" not in text:
    fail("the status line does not name the layer: " + text)
if cmds.editRenderLayerGlobals(query=True, currentRenderLayer=True) != "crateAlone":
    fail("rendering ballAlone left it current")
if snaps.count() != 0:
    fail("one layer kept an image")
layer.setCurrentIndex(layer.findText("Every renderable layer"))
render.trigger()
settle(0.6)
running = status.text()
say("running", running)
text = wait_done(3)
names = [snaps.item(i).text() for i in range(snaps.count())]
say("every", text, names)
if names != ["masterLayer", "ballAlone", "crateAlone"]:
    fail("kept images: %s" % names)
if "ballAlone" not in snaps.item(1).toolTip():
    fail("the kept image's tooltip does not name its layer: " + snaps.item(1).toolTip())
if cmds.editRenderLayerGlobals(query=True, currentRenderLayer=True) != "crateAlone":
    fail("the run left another layer current")
if keep:
    settle(0.5)
    snaps.setCurrentRow(1)
    settle(0.5)
    (dock if dock is not None else view).grab().save(str(Path(keep) / "mantis-render-view-layers.png"))
# Stopped half way: nothing more kept.
render.trigger()
settle(0.05)
stop.trigger()
settle(2.0)
if snaps.count() != 3:
    fail("a stopped run kept %d images" % snaps.count())
# Twice in a row: the same three again.
render.trigger()
wait_done(6)
names = [snaps.item(i).text() for i in range(snaps.count())]
if names[3:] != ["masterLayer", "ballAlone", "crateAlone"]:
    fail("the second run kept %s" % names)
if cmds.editRenderLayerGlobals(query=True, currentRenderLayer=True) != "crateAlone":
    fail("the scene's current layer changed")
say("PASS")
os._exit(0)
""")
    env = dict(os.environ, AZTEK_RVL_OUT=str(work), AZTEK_RVL_SCENE=str(scene), XDG_CONFIG_HOME=str(work / "config"),
               AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"))
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_RVL_PICTURES"] = str(pictures)
    r = subprocess.run([str(app), "--script", str(probe)], env=env, capture_output=True, text=True, timeout=2400)
    log = (work / "probe.log").read_text() if (work / "probe.log").exists() else ""
    print(log)
    if r.returncode != 0 or "PASS" not in log:
        print(r.stderr[-4000:])
        sys.exit(1)
