#!/usr/bin/env python3
"""Check the modelling node's edits held as a list in Aztek's own scene text (scene format 4.1c1) in the interface,
under Xvfb on two screens. The unit scene `a_modelling_node_as_a_list.aza` is opened: the Geometry context lists the
walls' five edits with the subdivide off, and the roof's fold. One setting is changed and the scene saved as `.aza`:
the file holds the new value on that edit's line. A copy with one statement broken opens with a warning (the command line's
result field and the echoed Script Editor lines) that names the node and the line, and the node keeps the other four edits. Saved again as `.azb` and opened, the
list is the same. Aztek is still working at the end.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" fold_list_file.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
scene = Path(__file__).resolve().parents[2] / "tests/unit_scenes/scene/a_modelling_node_as_a_list.aza"

with tempfile.TemporaryDirectory(prefix="aztek_fold_list_") as directory:
    work = Path(directory)
    (work / "examples/mantis").mkdir(parents=True)
    (work / "examples/mantis/sourceimages").symlink_to(scene.parents[3] / "examples/mantis/sourceimages")
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
work = Path(os.environ["AZTEK_LIST_WORK"])
scene = os.environ["AZTEK_LIST_SCENE"]
keep = os.environ.get("AZTEK_LIST_PICTURES")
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


def screen(name):
    if keep:
        settle(1.5)
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (name + ".png")))


def show(root):
    cmds.select(clear=True)
    cmds.contextView(context="geometry", root=root)
    cmds.viewFit("persp", all=True)
    settle(1.5)


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    wide = QApplication.primaryScreen().size().width() >= 3840
    if wide:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.ScriptEditor()
    settle(1.0)
    if wide:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                place(w, 330, 700, 1100, 300)
    try:
        cmds.scriptEditorInfo(clearHistory=True)
    except Exception:
        pass

    cmds.file(scene, o=True, f=True)
    check["type"] = cmds.file(q=True, type=True)
    check["walls"] = cmds.polyEdits("wallEdits", q=True)
    check["walls_on"] = [cmds.polyEdits("wallEdits", q=True, index=i, on=True) for i in range(len(check["walls"]))]
    check["roof"] = cmds.polyEdits("roofEdits", q=True)
    show("walls")
    screen("fold_list_1_opened_from_aza")

    # One setting changed and saved: the file holds the new value on that edit's line.
    cmds.polyEdits("wallEdits", e=True, index=0, setting=("offset", 0.3))
    # Three folders down, as the unit scenes are, so their images are found the same way.
    deep = work / "tests/unit_scenes/scene"
    deep.mkdir(parents=True, exist_ok=True)
    saved = str(deep / "wellhouse.aza")
    cmds.file(rename=saved)
    cmds.file(save=True, f=True)
    text = Path(saved).read_text()
    check["statements"] = sum(1 for l in text.splitlines() if l.lstrip().startswith("polyEdit "))
    check["offset_line"] = any(l.strip() == '-setting "offset" 0.3' for l in text.splitlines())
    check["no_string"] = 'setAttr ".edits"' not in text

    # A copy with the point move's statement broken: a warning naming the node and line, the other edits kept.
    broken = str(deep / "wellhouse_broken.aza")
    Path(broken).write_text(text.replace('polyEdit "polyTweak" -on true', 'polyEdit "polyTweak" -on perhaps', 1))
    try:
        cmds.scriptEditorInfo(clearHistory=True)
    except Exception:
        pass
    cmds.file(broken, o=True, f=True)
    settle(1.0)
    check["broken_walls"] = cmds.polyEdits("wallEdits", q=True)
    show("walls")
    screen("fold_list_2_broken_statement")

    # The same list through .azb.
    cmds.file(saved, o=True, f=True)
    want = cmds.getAttr("wallEdits.edits")
    binary = str(deep / "wellhouse.azb")
    cmds.file(rename=binary)
    cmds.file(save=True, f=True, type="aztekBinary")
    cmds.file(binary, o=True, f=True)
    check["azb_same"] = cmds.getAttr("wallEdits.edits") == want
    check["alive"] = mel.eval('string $s = "stillHere"; $s;')


try:
    run()
except Exception:
    import traceback
    check["failed_probe"] = traceback.format_exc()
Path(os.environ["AZTEK_LIST_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_LIST_PROBE=str(result), AZTEK_LIST_WORK=str(work), AZTEK_LIST_SCENE=str(scene), AZTEK_ECHO="1")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_LIST_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=300, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed_probe" not in got, got["failed_probe"]
    assert got["type"] == ["aztekAscii"] or got["type"] == "aztekAscii", got
    assert got["walls"] == ["polyBevel3", "polyExtrudeFace", "polySubdFace", "polyTweak", "polyDelFacet"], got
    assert got["walls_on"] == [True, True, False, True, True], got
    assert len(got["roof"]) >= 1, got
    assert got["statements"] == len(got["walls"]) + len(got["roof"]), got
    assert got["offset_line"] and got["no_string"], got
    assert got["broken_walls"] == ["polyBevel3", "polyExtrudeFace", "polySubdFace", "polyDelFacet"], got
    # The warning, as the Script Editor's lines go out with AZTEK_ECHO, naming the node and the line.
    warned = [l for l in done.stderr.splitlines() if "wallEdits: line" in l and "left out" in l]
    assert warned, done.stderr[-3000:]
    assert got["azb_same"] and got["alive"] == "stillHere", got
print("Fold list file passed.")
