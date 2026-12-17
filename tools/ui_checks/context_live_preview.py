#!/usr/bin/env python3
"""The Lighting context's live preview under Xvfb (Lighting 6.1f): the renderer's settings node shows Harold's picture
of the scene through the render camera, refined while the view stays free to use and drawn again after a change.
Opens the unit scene `a_live_preview_through_the_shot_camera` in the Context View with the preview paused (the optionVar
azContextPreviewPaused) to measure a change with no render, resumes it, waits for the picture, checks it is
there (not the dark square), turns the key light up and down over and over while it renders, moves the render camera,
deletes it and undoes the delete, opens the unit scene with no camera, deletes every camera and makes one, opens the
same scene twice at once, goes to another context and back, opens a new scene, and closes the Context View, measuring
the longest the interface is held. It fails when the program falls, the interface is held for more than 1.5 s past
what a change holds it for with the preview paused (on a machine with no GPU the view's own drawing takes most of that), the
picture never comes, or a line of the Script Editor is an error.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_live_preview.py build/Aztek/AppRun [folder for pictures].
With a folder, the app at 1920x1080 on the left and the Context View filling 1920x1080 on the right are saved there as
`lighting_live_preview_two_screens.png`, placed with xdotool, and the canvas alone as `lighting_live_preview.png`."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
units = Path(__file__).resolve().parents[2] / "tests/unit_scenes/lighting"

with tempfile.TemporaryDirectory(prefix="aztek_context_live_preview_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QDockWidget, QWidget
from maya import cmds

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
units = Path(os.environ["AZTEK_PREVIEW_UNITS"])
keep = os.environ.get("AZTEK_PREVIEW_PICTURES")
SCENE = str(units / "a_live_preview_through_the_shot_camera.ma")
check = {"held": {}}


def settle(seconds):
    longest = 0.0
    end = time.time() + seconds
    while time.time() < end:
        t = time.time()
        QApplication.processEvents()
        longest = max(longest, time.time() - t)
        time.sleep(0.01)
    return longest


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def colours():
    # How many distinct colours the canvas holds: the network alone has few; a rendered picture has many.
    image = canvas().grab().toImage().convertToFormat(QImage.Format_RGB888)
    data, line = bytes(image.constBits()), image.bytesPerLine()
    seen = set()
    for y in range(0, image.height(), 2):
        row = data[y * line:y * line + image.width() * 3]
        for x in range(0, image.width() * 3, 6):
            seen.add(row[x:x + 3])
    return len(seen)


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    cmds.file(SCENE, o=True, f=True)
    cmds.select(cl=True)
    # What a change holds the interface for with the preview paused, on this machine: the view's own drawing and the
    # Lighting network read again are in it, and on a machine with no GPU the drawing is most of it.
    cmds.optionVar(iv=("azContextPreviewPaused", 1))
    cmds.contextView(context="lighting")
    settle(3.0)
    check["paused colours"] = colours()
    base = 0.0
    for k in range(3):
        cmds.setAttr("keyShape.intensity", 1 + k)
        base = max(base, settle(1.5))
    check["baseline"] = base
    cmds.setAttr("keyShape.intensity", 3)
    cmds.contextView(context="scene")
    settle(0.5)
    cmds.optionVar(iv=("azContextPreviewPaused", 0))
    cmds.contextView(context="lighting")
    check["empty colours"] = colours()
    check["held"]["first"] = settle(20.0)
    check["colours"] = colours()
    if keep:
        dock = next(d for d in window.findChildren(QDockWidget) if d.windowTitle() == "Context View")
        for widget, x in [(window, 0), (dock, 1920)]:
            xdotool("windowmove", int(widget.winId()), x, 0)
            xdotool("windowsize", int(widget.winId()), 1920, 1080)
        check["held"]["placed"] = settle(20.0)
        subprocess.run(["import", "-window", "root", str(Path(keep) / "lighting_live_preview_two_screens.png")], check=True)
        canvas().grab().save(str(Path(keep) / "lighting_live_preview.png"))
    # The key turned up and down while it renders: each change starts it again.
    for k in range(8):
        cmds.setAttr("keyShape.intensity", 1 + k % 4)
        check["held"]["key %d" % k] = settle(0.15)
    # The render camera moved, deleted while it renders, and brought back.
    cmds.setAttr("shotCam.translateX", 1.5)
    check["held"]["moved"] = settle(0.3)
    cmds.delete("shotCam")
    check["held"]["deleted"] = settle(1.5)
    cmds.undo()
    check["held"]["undone"] = settle(3.0)
    # A file with no camera: the startup cameras are made again as it opens, and the preview looks through persp.
    cmds.file(str(units / "a_live_preview_with_no_camera.ma"), o=True, f=True)
    check["held"]["no camera"] = settle(2.0)
    check["no camera"] = cmds.haroldPreview(id="probe")
    cmds.haroldPreview(id="probe", stop=True)
    # Every camera deleted: the line says there is none, and a camera made afterwards is looked through.
    for c in cmds.ls(type="camera") or []:
        t = cmds.listRelatives(c, p=True)[0]
        cmds.camera(t, e=True, startupCamera=False)
        cmds.delete(t)
    check["held"]["cameras deleted"] = settle(2.0)
    check["none left"] = cmds.haroldPreview(id="probe")
    cmds.camera(n="madeLater")
    check["held"]["camera made"] = settle(3.0)
    check["made later"] = cmds.haroldPreview(id="probe")
    cmds.haroldPreview(id="probe", stop=True)
    # The same scene twice at once while it renders.
    for k in range(2):
        cmds.file(SCENE, o=True, f=True)
        check["held"]["again %d" % k] = settle(0.3)
    # Another context and back.
    cmds.contextView(context="materials")
    check["held"]["away"] = settle(1.0)
    cmds.contextView(context="lighting")
    check["held"]["back"] = settle(4.0)
    check["colours back"] = colours()
    # A new scene while it renders.
    cmds.setAttr("keyShape.intensity", 2.5)
    settle(0.05)
    cmds.file(new=True, force=True)
    check["held"]["new scene"] = settle(3.0)
    # The view closed while it renders.
    cmds.file(SCENE, o=True, f=True)
    settle(0.3)
    for w in QApplication.topLevelWidgets():
        if w.isVisible() and w.findChildren(QWidget, "contextCanvas") and w is not window:
            w.close()
    for d in window.findChildren(QDockWidget):
        if d.windowTitle() == "Context View":
            d.close()
    check["held"]["closed"] = settle(3.0)
    check["alive"] = True


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_PREVIEW_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_PREVIEW_PROBE=str(result), AZTEK_PREVIEW_UNITS=str(units), AZTEK_ECHO="1")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_PREVIEW_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=900, stderr=subprocess.PIPE, text=True)
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or "Traceback" in l or "panicked" in l]
    warnings = [l for l in done.stderr.splitlines() if "Harold preview" in l]
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\n%s" % (done.returncode, done.stderr[-2000:])}
    print(json.dumps(got, indent=1))
    print("\n".join(warnings))
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got
    assert got["colours"] > got["paused colours"] + 1500, "paused, no picture is rendered: %r" % got
    assert got["colours"] > got["empty colours"] + 200, "the picture never came: %r" % got
    assert got["colours back"] > got["empty colours"] + 200, "no picture after coming back: %r" % got
    assert got["no camera"]["camera"] == "persp" and got["no camera"]["status"] != "failed", got["no camera"]
    assert got["none left"]["status"] == "failed" and "no camera" in got["none left"]["message"], got["none left"]
    assert got["made later"]["status"] != "failed", got["made later"]
    # Held no more than one and a half seconds past what a change holds the interface for paused, on this machine.
    # Placing the windows for the picture is not the preview's.
    slow = {k: v for k, v in got["held"].items() if v > got["baseline"] + 1.5 and k != "placed"}
    assert not slow, "the interface was held for more than 1.5 s past %.2f s: %r" % (got["baseline"], slow)
    assert not errors, "errors:\n" + "\n".join(errors)
    print("The live preview passed: held at most %.2f s, %.2f s paused." % (max(got["held"].values()), got["baseline"]))
