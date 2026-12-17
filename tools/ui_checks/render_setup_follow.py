#!/usr/bin/env python3
"""Check under Xvfb that a render setup layer follows the scene while it is current (Lighting 6.1d3c3): the unit
scene `a_render_setup_layer_that_follows_the_scene` opens in its layer festival with the Lighting context up; a lantern
hung from MEL is red-orange and doubled at once and the Render Setup window counts it; the bulb renamed into the
pattern takes the overrides and renamed back loses them; the override's colour set from MEL (a part of it too) lights
every lantern at once and is undone; the default layer puts every value back. Then the wrong way: forty lanterns hung
in a loop, the file opened twice more, and a new scene with the context and the window up.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" render_setup_follow.py build/Aztek/AppRun [folder for pictures].
With a folder, the app at 1920x1080 on the left and the Context View filling 1920x1080 on the right are saved there as
`render_setup_follow_two_screens.png`, placed with xdotool."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
units = Path(__file__).resolve().parents[2] / "tests/unit_scenes"
with tempfile.TemporaryDirectory(prefix="aztek_render_setup_follow_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtWidgets import QApplication, QDockWidget, QTreeWidget, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
units = Path(os.environ["AZTEK_CONTEXT_UNITS"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
SCENE = str(units / "lighting/a_render_setup_layer_that_follows_the_scene.ma")


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def light(name):
    shape = name if cmds.objectType(name) == "pointLight" else name + "Shape"
    return [round(cmds.getAttr(shape + ".intensity"), 4), [round(v, 4) for v in cmds.getAttr(shape + ".color")[0]]]


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def two_screens(name):
    if not keep:
        return
    dock = next(d for d in window.findChildren(QDockWidget) if d.windowTitle() == "Context View")
    for widget, x in [(window, 0), (dock, 1920)]:
        xdotool("windowmove", int(widget.winId()), x, 0)
        xdotool("windowsize", int(widget.winId()), 1920, 1080)
    # The view through the shot's camera, lit by the scene's lights; the Render Setup window over the Attribute Editor.
    for panel in cmds.getPanel(type="modelPanel") or []:
        cmds.lookThru(panel, "shotCam")
        cmds.modelEditor(panel, e=True, displayLights="all", displayTextures=True)
    setup = [w for w in QApplication.topLevelWidgets() if w.objectName() == "renderSetupWindow" and w.isVisible()]
    if setup:
        xdotool("windowmove", int(setup[0].winId()), 1190, 560)
        xdotool("windowsize", int(setup[0].winId()), 720, 420)
    settle(3.0)
    subprocess.run(["import", "-window", "root", str(Path(keep) / (name + ".png"))], check=True)


def tree_words():
    # Through the model's indexes, not QTreeWidgetItem wrappers: the window rebuilds its rows whenever the setup moves.
    found = [w for w in QApplication.topLevelWidgets() if w.objectName() == "renderSetupWindow" and w.isVisible()]
    if not found:
        return []
    m = found[0].findChild(QTreeWidget, "renderSetupTree").model()
    words, stack = [], [m.index(r, 0) for r in range(m.rowCount())]
    while stack:
        i = stack.pop()
        words.append(" ".join(str(m.index(i.row(), c, i.parent()).data() or "") for c in range(m.columnCount(i.parent()))))
        stack.extend(m.index(r, 0, i) for r in range(m.rowCount(i)))
    return words


check = {"reopened": []}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    cmds.file(SCENE, o=True, f=True)
    cmds.select(cl=True)
    cmds.contextView(context="lighting")
    mel.eval("RenderSetupWindow;")
    settle(1.5)
    check["layer"] = cmds.editRenderLayerGlobals(q=True, crl=True)
    check["opened"] = [light(n) for n in ("lanternA", "lanternC", "bulb")]
    check["window_opened"] = [w for w in tree_words() if w.startswith("lanterns")]
    mel.eval('pointLight -n "lanternE" -intensity 0.6 -rgb 1 0.95 0.8; move 0 3 1.4 lanternE;')
    settle(1.0)
    check["hung"] = light("lanternE")
    check["hung_member"] = "lanternEShape" in (cmds.editRenderLayerMembers("rs_festival", q=True) or [])
    check["hung_in_window"] = [w for w in tree_words() if w.startswith("lanterns")]
    cmds.rename("bulb", "lanternBulb")
    settle(0.5)
    check["renamed_in"] = light("lanternBulb")
    cmds.rename("lanternBulb", "bulb")
    settle(0.5)
    check["renamed_out"] = light("bulb")
    over = [o for o in cmds.ls(type="absOverride") if cmds.getAttr(o + ".attribute") == "color"][0]
    cmds.setAttr(over + ".attrValue", 0.2, 0.6, 1.0, type="float3")
    settle(0.5)
    check["blue"] = light("lanternB")
    cmds.setAttr(over + ".attrValueG", 0.9)
    settle(0.5)
    check["green_part"] = light("lanternB")
    cmds.undo()
    cmds.undo()
    settle(0.5)
    check["undone"] = light("lanternB")
    cmds.select("lanternE")
    two_screens("render_setup_follow_two_screens")
    cmds.select(cl=True)
    cmds.editRenderLayerGlobals(crl="defaultRenderLayer")
    settle(0.5)
    check["outside"] = [light(n) for n in ("lanternA", "lanternC", "lanternE", "bulb")]
    # The wrong way: many hung in a loop while current, the file opened twice more, a new scene with all of it up.
    cmds.editRenderLayerGlobals(crl="rs_festival")
    start = time.time()
    for i in range(40):
        last = cmds.pointLight(n="lanternRow%d" % i, intensity=0.6, rgb=(1, 0.95, 0.8))
    check["row_seconds"] = round(time.time() - start, 2)
    check["row_last"] = light(last)
    settle(1.0)
    for _ in range(2):
        cmds.file(SCENE, o=True, f=True)
        settle(1.0)
        check["reopened"].append([cmds.editRenderLayerGlobals(q=True, crl=True), light("lanternC")])
    cmds.file(new=True, force=True)
    settle(1.0)
    check["empty"] = cmds.ls(type="renderSetupLayer") or []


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
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=900, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]
    print(json.dumps(got, indent=1))
    festive = [1.2, [1.0, 0.35, 0.12]]
    plain = [0.6, [1.0, 0.95, 0.8]]
    bulb = [0.4, [0.8, 0.9, 1.0]]
    assert got["layer"] == "rs_festival", "opened in festival: %r" % got
    assert got["opened"] == [festive, festive, bulb], "lanterns festive, the bulb not: %r" % got
    assert got["hung"] == festive and got["hung_member"], "a lantern hung in the layer: %r" % got
    assert any("picks 4" in w for w in got["window_opened"]), "the window's lanterns pick four: %r" % got
    assert any("picks 5" in w for w in got["hung_in_window"]), "and five once one is hung: %r" % got
    assert got["renamed_in"] == [0.8, [1.0, 0.35, 0.12]], "the bulb renamed into the pattern: %r" % got
    assert got["renamed_out"] == bulb, "renamed back: %r" % got
    assert got["blue"] == [1.2, [0.2, 0.6, 1.0]], "the override's colour set: %r" % got
    assert got["green_part"] == [1.2, [0.2, 0.9, 1.0]], "a part of it set: %r" % got
    assert got["undone"] == festive, "undone: %r" % got
    assert got["outside"] == [plain, plain, plain, bulb], "the values outside the layer: %r" % got
    assert got["row_last"] == festive, "the last of forty hung in a loop: %r" % got
    assert all(r == ["rs_festival", festive] for r in got["reopened"]), "opened again: %r" % got
    assert got["empty"] == [], "a new scene holds no setup: %r" % got
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or l.startswith("# Error")]
    assert not errors, "error lines: %s" % errors
print("A render setup layer that follows the scene passed.")
