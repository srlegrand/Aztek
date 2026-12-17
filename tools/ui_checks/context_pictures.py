#!/usr/bin/env python3
"""Take a two-screen picture of each context for the README, under Xvfb with xdotool: the application at 1920x1080 on
the left and the Context View filling 1920x1080 on the right (workspace Mantis - Two Screens). Each context opens one
of its example scenes, selects a node so the Attribute Editor has something to show, and frames the network with A.
It fails when a scene does not open, its context shows no node, or a key or click leaves an error in the Script
Editor. The wrong ways: every context shown twice, a context shown on an empty scene, and an unknown context.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_pictures.py build/Aztek/AppRun [folder for pictures] [contexts],
where contexts is a comma list of context keys (rig,lighting) to take those pictures alone."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "examples/mantis"
only = set(sys.argv[3].split(",")) if len(sys.argv) > 3 else None

# Context key, example scene, node to select, name of the picture, and the frame to show where it is not the first.
SHOTS = [
    ("scene", "scene/a_village_street.ma", "load", "mantis-context-scene"),
    ("geometry", "../../tests/unit_scenes/geometry/two_branches_into_one.ma", "mix", "mantis-context-geometry"),
    ("geometry", "../../tests/unit_scenes/geometry/a_run_of_edits_in_one_node.ma", "boxEdits", "mantis-geometry-fold"),
    ("geometry", "../../tests/unit_scenes/geometry/new_edits_joining_a_fold.ma", "boxEdits", "mantis-geometry-join"),
    ("simulation", "../../tests/unit_scenes/simulation/particles_wired_by_dragging.ma", "drops", "mantis-context-simulation"),
    ("simulation", "simulation/washing_day_in_a_gale.ma", "gale", "mantis-example-washing-day", 60),
    ("rig", "rig_and_animation/a_robot_that_walks.ma", "lLegIk", "mantis-context-rig"),
    # A unit scene opened from its kept binary form (.azb), the one whose reading warned before 16/12/2026.
    ("rig", "../../tests/unit_scenes/rig_and_animation/a_skinned_arm_with_ik.azb", "armIk", "mantis-unit-scene-azb"),
    ("materials", "materials/the_apothecarys_shop.ma", "greenGlassSurface", "mantis-context-materials"),
    ("materials", "../../tests/unit_scenes/materials/swatches_of_every_kind.ma", "standardSurfaceSwatch", "mantis-materials-swatches"),
    ("lighting", "lighting/a_courtyard_at_noon.ma", "sun", "mantis-context-lighting"),
    ("lighting", "lighting/the_last_act.ma", "followSpot", "mantis-lighting-links", 60),
    ("lighting", "lighting/the_night_market.ma", "lanternGlow", "mantis-lighting-collections", 60),
    ("lighting", "../../tests/unit_scenes/lighting/a_filter_on_two_lights_and_one_on_none.ma", "tint", "mantis-lighting-filters"),
    ("lighting", "lighting/the_last_act.ma", "dappledDoors", "mantis-lighting-gobo", 60),
    ("lighting", "../../tests/unit_scenes/lighting/three_layers_and_their_overrides.ma", "statueAlone", "mantis-lighting-layers"),
    ("lighting", "lighting/the_night_market.ma", "midnight", "mantis-lighting-layers-market", 60),
    ("compute", "../../tests/unit_scenes/compute/five_outputs_one_job.ma", "allOfIt", "mantis-context-compute"),
    ("compute", "compute/the_mill_overnight.ma", "tonight", "mantis-example-mill", 48),
    ("compositing", "compositing/a_boat_for_the_bay.ma", "greenKey", "mantis-context-compositing", 24),
    ("ml", "../../tests/unit_scenes/machine_learning/one_model_three_questions.ma", "ask1", "mantis-context-ml"),
    ("ml", "machine_learning/the_smith_and_the_apprentice.ma", "learnedSwing", "mantis-example-smith", 12),
    ("realtime", "../../tests/unit_scenes/real_time/a_coin_game.ma", "ring", "mantis-context-realtime"),
]
if only:
    unknown = only - {s[0] for s in SHOTS}
    assert not unknown, "no picture for the contexts %s" % sorted(unknown)
    SHOTS = [s for s in SHOTS if s[0] in only]

with tempfile.TemporaryDirectory(prefix="aztek_context_pictures_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
examples = Path(os.environ["AZTEK_CONTEXT_EXAMPLES"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
shots = json.loads(os.environ["AZTEK_CONTEXT_SHOTS"])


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


def key_on_canvas(key):
    c = canvas()
    at = c.mapToGlobal(QPoint(c.width() // 2, c.height() - 8))
    xdotool("mousemove", at.x(), at.y())
    xdotool("click", 1)
    settle(0.3)
    xdotool("key", key)
    settle(0.8)


check = {"shots": []}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    check["two_screens"] = QApplication.primaryScreen().size().width() >= 3840
    if check["two_screens"]:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    # The wrong ways first: every context on an empty scene, and one that is not there.
    cmds.file(new=True, force=True)
    empty = {}
    for key, *_rest in shots:
        cmds.contextView(context=key)
        settle(0.3)
        empty[key] = len(cmds.contextView(nodes=True, context=key) or [])
    check["empty"] = empty
    try:
        cmds.contextView(context="nothingOfThatName")
        check["unknown"] = "accepted"
    except Exception as e:
        check["unknown"] = "refused: %s" % e
    settle(0.3)
    for round in (1, 2):
        for key, scene, select, name, *frame in shots:
            cmds.file(str(examples / scene), o=True, f=True)
            # A simulation is stepped frame by frame up to the frame shown.
            for t in range(2, (frame[0] if frame else 1) + 1):
                cmds.currentTime(t)
            # The examples are shaded and textured: the view shows the images, through the scene's camera where it has one.
            for panel in set(cmds.getPanel(type="modelPanel") or []) & set(cmds.getPanel(visiblePanels=True) or []):
                cmds.modelEditor(panel, edit=True, displayTextures=True)
                if cmds.objExists("shotCam"):
                    cmds.lookThru(panel, "shotCam")
            cmds.contextView(context=key)
            settle(1.0)
            nodes = cmds.contextView(nodes=True, context=key) or []
            shot = {"context": key, "scene": scene, "nodes": len(nodes), "round": round}
            # A click on the canvas gives it the keys (and clears the selection), A frames, then the node is selected.
            key_on_canvas("a")
            if select:
                cmds.select(select, r=True)
            # Materials and textures are drawn by Harold in the background, one at a time, as they come on screen.
            settle(20.0 if key == "materials" else 1.0)
            shot["selected"] = cmds.ls(sl=True)
            if keep and round == 2:
                path = Path(keep) / (name + ".png")
                QApplication.primaryScreen().grabWindow(0).save(str(path))
                shot["picture"] = str(path)
            check["shots"].append(shot)
    check["alive"] = True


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
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_EXAMPLES=str(examples), AZTEK_ECHO="1", AZTEK_MODELS=str(work / "models"),
               AZTEK_MODEL_HOST="http://127.0.0.1:9", AZTEK_CONTEXT_SHOTS=json.dumps(SHOTS))
    env.pop("MAYA_PROJECT", None)
    env.pop("MAYA_PROJECTS_DIR", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=900, stderr=subprocess.PIPE, text=True)
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or "Traceback" in l]
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\n%s" % (done.returncode, done.stderr[-2000:])}
    print(json.dumps(got, indent=1))
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got
    assert got["two_screens"], "the screen is not 3840 wide: run under xvfb-run -s '-screen 0 3840x1080x24'"
    assert got["unknown"].startswith("refused"), "an unknown context is refused: %r" % got["unknown"]
    for shot in got["shots"]:
        assert shot["nodes"] > 0, "the context shows nothing: %r" % shot
        assert shot["selected"], "the node to show was selected: %r" % shot
    firsts = {s["scene"]: s["nodes"] for s in got["shots"] if s["round"] == 1}
    seconds = {s["scene"]: s["nodes"] for s in got["shots"] if s["round"] == 2}
    assert firsts == seconds, "the same scene opened twice shows the same nodes: %r %r" % (firsts, seconds)
    assert not errors, "errors in the Script Editor:\n" + "\n".join(errors)
    print("Context pictures passed: %d scenes, each opened twice." % len(firsts))
