#!/usr/bin/env python3
"""A Compute render node by a USD stage's render settings, under Xvfb with xdotool, on two screens (Lighting 6.1e3c).
The unit scene a_render_by_a_stages_settings_in_a_job: the stage `shots` is wired into frontShots and draftShots, whose
lines say whose settings they render by; Run on each, pressed with the pointer, renders them in the background in a
process of its own while the window goes on answering (Harold 7.1c1) (frontShots: the front EXR and the plan PNG for frames 1 to 4, draftShots: a beauty named draft); the job's Run renders
them again as tasks of two frames. The scene and its time are as they were, and no hidden folder is left. Then the wrong
way: a node pointed at settings that are not there (an error, nothing started, the app goes on), and Run again by MEL.
A process that fails, dies or says nothing is checked with stand-ins in crates/aztek_host/tests/stage_render_out.rs.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" stage_render_out.py build/Aztek/AppRun [folder for pictures].
With a folder, the screen is saved there as `mantis-compute-stage-render.png` and the plan the render wrote as
`mantis-compute-stage-render-plan.png`."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
scene = Path(__file__).resolve().parents[2] / "tests/unit_scenes/compute/a_render_by_a_stages_settings_in_a_job.ma"
with tempfile.TemporaryDirectory(prefix="aztek_stage_render_out_") as directory:
    work = Path(directory)
    project = work / "project"
    project.mkdir()
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
scene = os.environ["AZTEK_SRO_SCENE"]
project = Path(os.environ["AZTEK_SRO_PROJECT"])
keep = os.environ.get("AZTEK_SRO_PICTURES")
BUTTON = (232, 200, 110)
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


def click_canvas(x, y, button=1):
    at = canvas().mapToGlobal(QPoint(int(x), int(y)))
    xdotool("mousemove", at.x(), at.y())
    settle(0.2)
    xdotool("click", button)
    settle(0.5)


def buttons():
    image = canvas().grab().toImage().convertToFormat(QImage.Format_RGB888)
    data, line, want = bytes(image.constBits()), image.bytesPerLine(), bytes(BUTTON)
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
                    if start <= box[2] + 4 and x - 1 >= box[0] - 4 and box[1] - 2 <= y <= box[3] + 2:
                        box[0], box[1], box[2], box[3] = min(box[0], start), min(box[1], y), max(box[2], x - 1), max(box[3], y)
                        break
                else:
                    boxes.append([start, y, x - 1, y])
            else:
                x += 1
    ratio = image.width() / max(1, canvas().width())
    # The Run buttons only: a stage light's on and off square (as small as it is square) is not pressed.
    return sorted(tuple(v / ratio for v in box) for box in boxes if box[2] - box[0] > 1.5 * (box[3] - box[1]) and box[3] - box[1] > 6)


def frame_all():
    click_canvas(canvas().width() // 2, canvas().height() - 8)
    xdotool("key", "a")
    settle(1.0)


def press_all():
    # Presses each Run, and waits for what a render node runs in the background to end before the next. Notes the
    # longest the window took to answer meanwhile: a render done in Aztek's own process would hold it for the whole one.
    frame_all()
    found = buttons()
    check["longest_answer"] = []
    for b in found:
        longest = 0.0
        click_canvas((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
        end = time.time() + 600
        first = True
        while first or (cmds.outputRun(running=True) and time.time() < end):
            first = False
            for _ in range(20):
                t = time.time()
                QApplication.processEvents()
                longest = max(longest, time.time() - t)
                time.sleep(0.05)
        check["longest_answer"].append(round(longest, 2))
    return len(found)


def written():
    return sorted(p.name for p in (project / "images").glob("*") if p.is_file())


def hidden():
    return sorted(p.name for p in (project / "images").glob(".*"))


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    check["two_screens"] = QApplication.primaryScreen().size().width() >= 3840
    if check["two_screens"]:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(scene, o=True, f=True)
    mel.eval('workspace -openWorkspace "%s"' % project.as_posix())
    cmds.currentTime(3)
    cmds.contextView(context="compute")
    settle(1.5)
    time_before = cmds.currentTime(q=True)
    nodes_before = sorted(cmds.ls())
    started = time.time()
    check["buttons"] = press_all()
    check["seconds"] = round(time.time() - started, 1)
    check["written"] = written()
    check["hidden"] = hidden()
    check["same_time"] = cmds.currentTime(q=True) == time_before
    check["same_nodes"] = sorted(cmds.ls()) == nodes_before
    plan = project / "images" / "two_shots_top.0003.png"
    if plan.exists():
        size = QImage(str(plan)).size()
        check["plan_size"] = [size.width(), size.height()]
        if keep:
            QImage(str(plan)).scaled(512, 512).save(str(Path(keep) / "mantis-compute-stage-render-plan.png"))
    cmds.select("frontShots", r=True)
    frame_all()
    settle(2.0)
    if keep:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                w.close()
        settle(1.0)
        subprocess.run(["import", "-window", "root", str(Path(keep) / "mantis-compute-stage-render.png")], check=True)
    # Wrong: settings that are not there. An error, nothing started, the app goes on.
    cmds.setAttr("draftShots.usdRenderSettings", "shots,/Render/nothing", type="string")
    before = written()
    try:
        mel.eval("outputRun draftShots")
        check["missing"] = "ran"
    except Exception as e:
        check["missing"] = str(e)
    # Run twice more by MEL: the same files again, no hidden folder.
    cmds.setAttr("draftShots.usdRenderSettings", "shots,/Render/draft", type="string")
    check["again"] = [Path(f).name for f in mel.eval("outputRun -frames \\"2 2\\" draftShots")]
    check["hidden_after"] = hidden()
    cmds.file(new=True, force=True)
    settle(1.0)
    check["new_files_after_wrong"] = sorted(set(written()) - set(before))
    check["alive"] = cmds.polyCube(name="stillHere")[0]


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_SRO_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_SRO_PROBE=str(result), AZTEK_SRO_SCENE=str(scene), AZTEK_SRO_PROJECT=str(project), AZTEK_ECHO="1")
    env.pop("MAYA_PROJECT", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_SRO_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=Path(__file__).resolve().parents[2], timeout=1800, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    print(json.dumps(got, indent=1))
    assert "failed" not in got, got["failed"]
    assert got["buttons"] == 3, "Run on frontShots, draftShots and the job: %r" % got
    # The job's Run waits for its tasks (computeRun); the two render nodes' Run must leave the window answering.
    assert sorted(got["longest_answer"])[1] < 3.0, "the window did not answer while a render node ran: %r" % got["longest_answer"]
    frames = ["0001", "0002", "0003", "0004"]
    want = sorted(["two_shots_front.%s.exr" % f for f in frames] + ["two_shots_top.%s.png" % f for f in frames] + ["draft.%s.exr" % f for f in frames])
    assert got["written"] == want, got["written"]
    assert got["hidden"] == [], "a hidden folder was left: %r" % got["hidden"]
    assert got["same_time"] and got["same_nodes"], got
    assert got["plan_size"] == [128, 128], got
    assert "/Render/nothing is not a RenderSettings prim of shots" in got["missing"], got["missing"]
    assert got["again"] == ["draft.0002.exr"] and got["hidden_after"] == [], got
    assert got["new_files_after_wrong"] == [] and got["alive"] == "stillHere", got
    errors = [l for l in done.stderr.splitlines() if (l.startswith("// Error") or l.startswith("# Error")) and "/Render/nothing" not in l]
    assert not errors, "error lines: %s" % errors
print("A render by a stage's render settings from Compute passed.")
