#!/usr/bin/env python3
"""Check where a picture goes, under Xvfb: Aztek is started in an empty folder with no project set, so the project
must be the default one (`projects/default` in the user folder, made at start). The example `a_texture_from_words`
is opened: its node `bricks` has the bare name `bricks.png` in `outputFile`, which must go to the default project's
`images` folder, and the wall's file node reads `images/bricks.png` there. A stand-in picture is then written where
the run would write it and the node's text and status set as the end of a run sets them, and the wall in the viewport must take its colours. The default project is deleted while Aztek
runs and must be made again when the path is asked for. Nothing may be written where Aztek was started.
No model is run: the picture model is not in this session. The stand-in is drawn here, a wall of bricks.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" picture_project.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "examples/mantis"

with tempfile.TemporaryDirectory(prefix="aztek_picture_project_") as directory:
    work = Path(directory)
    start_in = work / "started_here"
    start_in.mkdir()
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import shutil
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QRect
from PySide6.QtGui import QColor, QImage, QPainter
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
examples = Path(os.environ["AZTEK_CONTEXT_EXAMPLES"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def screen(name):
    if keep:
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (name + ".png")))


def place(widget, x, y, w, h):
    subprocess.run(["xdotool", "windowmove", str(int(widget.winId())), str(x), str(y)], check=True)
    subprocess.run(["xdotool", "windowsize", str(int(widget.winId())), str(w), str(h)], check=True)
    settle(0.5)


def bricks(path):
    # A wall of bricks, drawn: red bricks, pale mortar.
    image = QImage(256, 256, QImage.Format_RGB888)
    image.fill(QColor(205, 200, 190))
    painter = QPainter(image)
    for row in range(8):
        for column in range(-1, 4):
            painter.fillRect(QRect(column * 64 + (32 if row % 2 else 0) + 2, row * 32 + 2, 60, 28), QColor(170 + (row * 7 + column * 13) % 30, 60, 45))
    painter.end()
    # Written beside and renamed, as a run writes its picture.
    part = Path(path).with_name(".part-" + Path(path).name)
    image.save(str(part), "PNG")
    os.replace(part, path)


def reds():
    # How much of the main window is brick red.
    # Taken off the screen: the viewport is not in a grab of the widget.
    at = window.frameGeometry()
    image = QApplication.primaryScreen().grabWindow(0, at.x(), at.y(), at.width(), at.height()).toImage().convertToFormat(QImage.Format_RGB888)
    data, line = bytes(image.constBits()), image.bytesPerLine()
    red = 0
    for y in range(0, image.height(), 3):
        row = data[y * line:y * line + image.width() * 3]
        for x in range(0, image.width(), 3):
            r, g, b = row[x * 3], row[x * 3 + 1], row[x * 3 + 2]
            if r > 70 and g < r * 0.45 and b < r * 0.45:
                red += 1
    return red


check = {}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    if QApplication.primaryScreen().size().width() >= 3840:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    check["project_at_start"] = cmds.workspace(q=True, rootDirectory=True)
    check["images_rule"] = cmds.workspace(fileRuleEntry="images")
    root = Path(check["project_at_start"])
    check["folders_at_start"] = sorted(p.name for p in root.iterdir()) if root.is_dir() else []
    cmds.file(str(examples.parent.parent / "tests/unit_scenes/machine_learning/a_texture_from_words.ma"), o=True, f=True)
    cmds.contextView(context="ml")
    for panel in cmds.getPanel(type="modelPanel") or []:
        cmds.modelEditor(panel, e=True, displayTextures=True, displayAppearance="smoothShaded")
    mel.eval("viewFit -all")
    settle(2.0)
    check["project_after_open"] = cmds.workspace(q=True, rootDirectory=True)
    check["output_file"] = cmds.getAttr("bricks.outputFile")
    check["output_path"] = mel.eval("mlRun -outputPath bricks")
    check["texture_name"] = cmds.getAttr("wallPicture.fileTextureName")
    check["red_before"] = reds()
    screen("picture_project_1_before")
    # The default project is deleted under the running program, and asked for again.
    shutil.rmtree(root)
    check["output_path_again"] = mel.eval("mlRun -outputPath bricks")
    check["folders_again"] = sorted(p.name for p in root.iterdir()) if root.is_dir() else []
    # The picture is written where a run would write it.
    target = Path(check["output_path_again"])
    bricks(target)
    check["written"] = target.is_file()
    # And the node is written to as the end of a run writes to it: the picture's file in text, done in status.
    cmds.setAttr("bricks.text", str(target), type="string")
    cmds.setAttr("bricks.status", "done", type="string")
    start = time.time()
    check["red_after"] = 0
    while time.time() - start < 30:
        cmds.refresh(force=True)
        settle(1.0)
        check["red_after"] = reds()
        if check["red_after"] > check["red_before"] + 2000:
            break
    check["took"] = round(time.time() - start, 1)
    screen("picture_project_2_picture")
    # Run on the node with no model here: an error line, no file, and the program goes on.
    try:
        cmds.setAttr("bricks.status", "", type="string")
        mel.eval("mlRun bricks")
        check["run"] = "started"
    except Exception as e:
        check["run"] = str(e)
    settle(1.0)
    check["status"] = cmds.getAttr("bricks.status") or ""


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

    def files_under(folder):
        return sorted(str(p.relative_to(folder)) for p in folder.rglob("*") if p.is_file())

    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_EXAMPLES=str(examples), AZTEK_ECHO="1", AZTEK_MODELS=str(work / "models"),
               AZTEK_MODEL_HOST="http://127.0.0.1:9")
    env.pop("MAYA_PROJECT", None)
    env.pop("MAYA_PROJECTS_DIR", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=start_in, check=True, timeout=600, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]
    default = (work / "aztek" / "projects" / "default").as_posix()
    assert got["project_at_start"] == default + "/", "with no project set the project is the default one: %r" % got["project_at_start"]
    assert got["project_after_open"] == default + "/", "opening a scene leaves the project: %r" % got["project_after_open"]
    assert got["images_rule"] == "images", "the default project's rules are read: %r" % got["images_rule"]
    for folder in ("scenes", "images", "sourceimages", "workspace.mel"):
        assert folder in got["folders_at_start"], "%s is made at start: %r" % (folder, got["folders_at_start"])
        assert folder in got["folders_again"], "%s is made again after the project was deleted: %r" % (folder, got["folders_again"])
    assert got["output_file"] == "bricks.png" and got["texture_name"] == "images/bricks.png", got
    assert got["output_path"] == default + "/images/bricks.png" == got["output_path_again"], "a bare name goes to the project's images: %r" % got
    assert got["written"], got
    assert got["red_after"] > got["red_before"] + 2000, "the wall takes the picture's colours: %r before, %r after" % (got["red_before"], got["red_after"])
    assert got["run"] != "started" and "diffusion" in got["run"], "Run with no model here is an error that names the model: %r" % got["run"]
    assert files_under(start_in) == [], "nothing is written where Aztek was started: %r" % files_under(start_in)
print("Picture project passed: project %s, picture at %s, on the wall after %s s (red %s to %s)." % (got["project_at_start"], got["output_path"], got["took"], got["red_before"], got["red_after"]))
