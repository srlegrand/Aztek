#!/usr/bin/env python3
"""Check Render Sequence on a scene with render layers under Xvfb: the window offers the scene's layers, Every
renderable layer writes one image a layer into a folder named after each (a layer that is not renderable passed
over), one layer chosen writes only its own, and the scene's current layer is as it was. The scene is the unit scene
`layers_rendered_one_by_one`.
Usage: xvfb-run -a -s "-screen 0 1920x1080x24" render_sequence_layers.py build/Aztek/AppRun [folder for pictures]."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
scene = Path(__file__).resolve().parents[2] / "tests/unit_scenes/lighting/layers_rendered_one_by_one.ma"
with tempfile.TemporaryDirectory(prefix="aztek_render_sequence_layers_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import os
import time
from pathlib import Path
from PySide6.QtWidgets import QApplication, QComboBox, QDialog, QDoubleSpinBox, QLineEdit, QPlainTextEdit, QPushButton, QSpinBox
from maya import cmds, mel

out = Path(os.environ["AZTEK_SEQ_OUT"])
keep = os.environ.get("AZTEK_SEQ_PICTURES")


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def say(*parts):
    # The application keeps a script's print to itself; the lines go to a file the runner prints.
    with open(out / "probe.log", "a") as f:
        f.write(" ".join(str(p) for p in parts) + "\\n")


def fail(text):
    say("FAIL " + text)
    os._exit(1)


say("opening the scene")
cmds.file(os.environ["AZTEK_SEQ_SCENE"], open=True, force=True)
say("opened")
cmds.editRenderLayerGlobals(currentRenderLayer="crateAlone")
mel.eval("RenderSequence;")
say("asked for Render Sequence")
settle(1.0)
dialog = next((w for w in QApplication.topLevelWidgets() if isinstance(w, QDialog) and w.windowTitle() == "Render Sequence" and w.isVisible()), None)
if dialog is None:
    fail("no Render Sequence window")
combos = [c for c in dialog.findChildren(QComboBox) if c.isVisible()]
layers = next((c for c in combos if c.itemText(0) == "Every renderable layer"), None)
if layers is None:
    fail("no Render layers choice: " + str([c.itemText(0) for c in combos]))
items = [layers.itemText(i) for i in range(layers.count())]
say("layers offered", items)
for want in ("Current layer", "masterLayer", "ballAlone", "crateAlone", "markerOnly"):
    if want not in items:
        fail("%s not offered: %s" % (want, items))
spins = dialog.findChildren(QDoubleSpinBox)
spins[0].setValue(1)
spins[1].setValue(1)
sizes = dialog.findChildren(QSpinBox)
sizes = [s for s in sizes if not isinstance(s, QDoubleSpinBox)]
sizes[0].setValue(96)
sizes[1].setValue(54)
fmt = next(c for c in combos if c.findText("png") >= 0 and c.findText("exr") >= 0)
fmt.setCurrentText("png")
line = next(e for e in dialog.findChildren(QLineEdit) if e.isVisible() and not isinstance(e.parent(), (QSpinBox, QDoubleSpinBox)))
# The folder offered is the images folder itself, not the current layer's folder inside it.
if line.text().rstrip("/").split("/")[-1] != "images":
    fail("the output folder offered is " + line.text())
log = dialog.findChildren(QPlainTextEdit)[0]
go = next(b for b in dialog.findChildren(QPushButton) if b.text() == "Render")


def render(folder, choice):
    line.setText(str(folder))
    layers.setCurrentIndex(layers.findText(choice))
    log.clear()
    go.click()
    end = time.time() + 600
    while "Finished" not in log.toPlainText() and "failed" not in log.toPlainText() and time.time() < end:
        settle(0.2)
    text = log.toPlainText()
    say(text)
    if "Finished" not in text:
        fail("the render did not finish with " + choice)
    return sorted(str(p.relative_to(folder)) for p in folder.rglob("*.png"))


every = render(out / "every", "Every renderable layer")
say("every", every)
want = ["ballAlone/layers_rendered_one_by_one.0001.png", "crateAlone/layers_rendered_one_by_one.0001.png", "masterLayer/layers_rendered_one_by_one.0001.png"]
if every != want:
    fail("every renderable layer wrote %s" % every)
if keep:
    settle(0.3)
    dialog.grab().save(str(Path(keep) / "mantis-render-sequence-layers.png"))
one = render(out / "one", "ballAlone")
say("one", one)
if one != ["ballAlone/layers_rendered_one_by_one.0001.png"]:
    fail("ballAlone alone wrote %s" % one)
current = render(out / "current", "Current layer")
if current != ["crateAlone/layers_rendered_one_by_one.0001.png"]:
    fail("the current layer wrote %s" % current)
if cmds.editRenderLayerGlobals(query=True, currentRenderLayer=True) != "crateAlone":
    fail("the scene's current layer changed")
say("PASS")
os._exit(0)
""")
    env = dict(os.environ, AZTEK_SEQ_OUT=str(work), AZTEK_SEQ_SCENE=str(scene))
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_SEQ_PICTURES"] = str(pictures)
    r = subprocess.run([str(app), "--script", str(probe)], env=env, capture_output=True, text=True, timeout=1200)
    log = (work / "probe.log").read_text() if (work / "probe.log").exists() else ""
    print(log)
    if r.returncode != 0 or "PASS" not in log:
        print(r.stderr[-4000:])
        sys.exit(1)
