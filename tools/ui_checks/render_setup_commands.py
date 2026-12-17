#!/usr/bin/env python3
"""Check the commands scripts call on a render setup in the running application under Xvfb (Lighting 6.1d3b2): with
the unit scene `a_render_setup_of_two_layers` open and the Lighting context up, MEL typed into the Script Editor's
history asks `renderSetup -query -renderLayers`, `renderSetupLegacyLayer`, `renderSetupFind` (as the reference's
Outliner menu builds the call, `-includeLayers` glued to the last layer), `renderLayerMembers`, and selects a layer and
a collection with `renderSetupSelect`, which the Lighting context draws selected; undo takes the selection back. The
wrong way: names not in the scene, a mesh given to renderSetupSelect, -additive with -deselect, every command in a new
empty scene and twice over; Aztek is still there and the selection unchanged after each.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" render_setup_commands.py build/Aztek/AppRun [folder for pictures].
With a folder, the app at 1920x1080 on the left (its Script Editor showing the answers) and the Context View filling
1920x1080 on the right are saved there as `render_setup_commands_two_screens.png`."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
units = Path(__file__).resolve().parents[2] / "tests/unit_scenes"
with tempfile.TemporaryDirectory(prefix="aztek_render_setup_commands_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
units = Path(os.environ["AZTEK_CONTEXT_UNITS"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
SCENE = str(units / "lighting/a_render_setup_of_two_layers.ma")


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def picture():
    return canvas().grab().toImage().convertToFormat(QImage.Format_RGB888)


def changed(a, b):
    # How many pixels differ between two pictures of the canvas.
    if a.size() != b.size():
        return -1
    da, db, line, width = bytes(a.constBits()), bytes(b.constBits()), a.bytesPerLine(), a.width() * 3
    # Row by row, leaving out the padding at each row's end, which holds nothing drawn.
    return sum(1 for y in range(a.height()) for x in range(0, width, 3)
               if da[y * line + x:y * line + x + 3] != db[y * line + x:y * line + x + 3])


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def place(widget, x, y, w, h):
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)


def melq(line):
    # A MEL line as a script would run it; what it prints lands in the Script Editor.
    return mel.eval(line)


def alive():
    return cmds.about(version=True) is not None


check = {"wrong": []}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    wide = QApplication.primaryScreen().size().width() >= 3840
    if wide:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(SCENE, o=True, f=True)
    cmds.select(cl=True)
    cmds.contextView(context="lighting")
    cmds.ScriptEditor()
    settle(1.5)
    if wide:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                place(w, 330, 520, 1100, 440)
    settle(1.0)
    check["layers"] = melq("renderSetup -query -renderLayers")
    check["legacy"] = melq("renderSetupLegacyLayer beauty")
    check["found"] = melq("renderSetupFind |ball|ballShape |floor -inRenderLayers beauty shadow-includeLayers")
    check["members"] = melq("renderLayerMembers ball box floor key rim -renderLayers beauty")
    check["not_members"] = melq("renderLayerMembers ball box floor key rim -notIn true -renderLayers beauty")
    melq('print ("// renderSetup -q -rl: " + stringArrayToString(`renderSetup -q -rl`, " ") + "\\\\n")')
    melq('print ("// renderSetupLegacyLayer beauty: " + `renderSetupLegacyLayer beauty` + "\\\\n")')
    melq('print ("// renderSetupFind ballShape floor -irl beauty shadow -il: " + stringArrayToString(`renderSetupFind |ball|ballShape |floor -inRenderLayers beauty shadow-includeLayers`, " ") + "\\\\n")')
    melq('print ("// renderLayerMembers ball box floor key rim -rl beauty: " + stringArrayToString(`renderLayerMembers ball box floor key rim -renderLayers beauty`, " ") + "\\\\n")')
    before = picture()
    melq("renderSetupSelect beauty props")
    settle(1.0)
    after = picture()
    check["selected"] = cmds.ls(selection=True)
    check["selected_layers"] = melq("renderSetupSelect -query -renderLayers")
    check["selected_collections"] = melq("renderSetupSelect -query -collections")
    check["drawn_changed"] = changed(before, after)
    melq('print ("// renderSetupSelect beauty props; renderSetupSelect -q -rl: " + stringArrayToString(`renderSetupSelect -q -rl`, " ") + "\\\\n")')
    settle(1.0)
    if keep:
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / "render_setup_commands_two_screens.png"))
    cmds.undo()
    settle(0.8)
    check["undone"] = cmds.ls(selection=True)
    undone = picture()
    check["undone_drawn_changed"] = changed(before, undone)
    if keep:
        for name, image in [("before", before), ("selected", after), ("undone", undone)]:
            image.save(str(Path(keep) / ("render_setup_commands_canvas_" + name + ".png")))
    cmds.redo()
    settle(0.5)
    check["redone"] = cmds.ls(selection=True)
    # The wrong way: each fails with its line and leaves the selection as it was.
    for line in ["renderSetupFind noSuchThing", "renderSetupFind ball -inRenderLayers props", "renderSetupSelect ball",
                 "renderSetupSelect -additive -deselect props", "renderSetupLegacyLayer noSuchLayer", "renderSetup",
                 "renderLayerMembers ball", "renderSetupSelect -q"]:
        ok = mel.eval('catchQuiet(eval("' + line + '"))')
        check["wrong"].append([line, ok, cmds.ls(selection=True)])
    # Twice over, then in a new scene with the context up, then the scene opened again.
    for _ in range(2):
        check["twice"] = melq("renderSetupFind ballShape -includeLayers")
    cmds.file(new=True, force=True)
    settle(1.0)
    check["empty"] = [melq("renderSetup -query -renderLayers"), melq("renderSetupSelect -query -renderLayers"),
                      melq("renderLayerMembers persp -renderLayers defaultRenderLayer")]
    cmds.file(SCENE, o=True, f=True)
    settle(1.0)
    check["reopened"] = melq("renderSetup -query -renderLayers")
    check["alive"] = alive()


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
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_UNITS=str(units), AZTEK_ECHO="1")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=600, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]
    print(json.dumps(got, indent=1))
    assert got["layers"] == ["beauty", "shadow"], "the setup's layers: %r" % got
    assert got["legacy"] == "rs_beauty", "beauty's render layer: %r" % got
    assert got["found"] == ["beauty", "props", "propShapes", "shadow", "catcher"], "found: %r" % got
    # The key light's shape is picked, not its transform.
    assert got["members"] == ["ball", "box"], "beauty's members among them: %r" % got
    assert got["not_members"] == ["floor", "key", "rim"], "not in beauty: %r" % got
    assert sorted(got["selected"]) == ["beauty", "props"], "selected: %r" % got
    assert got["selected_layers"] == ["beauty"] and got["selected_collections"] == ["props"], "queried: %r" % got
    assert got["drawn_changed"] > 0, "the Lighting context draws the selection: %r" % got
    assert got["undone"] == [] and got["undone_drawn_changed"] == 0, "undo takes the selection back: %r" % got
    assert sorted(got["redone"]) == ["beauty", "props"], "redo: %r" % got
    for line, ok, sel in got["wrong"]:
        assert ok == 1, "%s should fail: %r" % (line, got)
        assert sorted(sel) == ["beauty", "props"], "%s changed the selection: %r" % (line, got)
    assert got["twice"] == ["beauty", "props", "propShapes"], "twice: %r" % got
    assert got["empty"] == [[], [], ["persp"]], "an empty scene: %r" % got
    assert got["reopened"] == ["beauty", "shadow"] and got["alive"], "opened again: %r" % got
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or l.startswith("# Error")]
    assert not errors, "error lines: %s" % errors
print("The render setup's commands in the application passed.")
