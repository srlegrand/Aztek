#!/usr/bin/env python3
"""Check the folder button beside a file attribute, under Xvfb with xdotool. A file a node writes is browsed for as a
file to save: the button reads Save, a name not there yet is taken, the dialog starts in the folder the file would
go to and the path it gives is set on the attribute. A file a node waits for is taken under any name. A file a node
reads keeps the dialog that opens one.
`a_texture_from_words` is opened as srlegrand had it on 14/12/2026: `bricks` writes `bricks.png` into the project's
`images` folder, where no such file is yet. Then the caches of `caches_not_yet_written` and the three kinds of
`a_file_written_waited_for_and_read`. The wrong ways: cancelled, pressed again, a name with no ending, a file already
there, and the project deleted while the Attribute Editor is open.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" file_browse.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "examples/mantis"

with tempfile.TemporaryDirectory(prefix="aztek_file_browse_") as directory:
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
import shiboken6
from PySide6.QtCore import QPoint, QTimer
from PySide6.QtWidgets import QApplication, QDialogButtonBox, QDockWidget, QFileDialog, QLineEdit, QMessageBox, QScrollArea, QToolButton, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
examples = Path(os.environ["AZTEK_CONTEXT_EXAMPLES"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def screen(name):
    if keep:
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (name + ".png")))


def place(widget, x, y, w, h):
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)


def press(widget):
    at = widget.mapToGlobal(QPoint(widget.width() // 2, widget.height() // 2))
    xdotool("mousemove", at.x(), at.y())
    xdotool("click", 1)


def row(plug, scroll=True):
    # Where the folder button beside a plug's field is on the screen, and its tip, with the row brought into sight.
    # The editor builds its rows again when the scene changes, so they are found anew after the wait, and the button
    # is pressed where it stands: a row built again can stand where an old one did.
    for w in QApplication.instance().allWidgets():
        if isinstance(w, QLineEdit) and shiboken6.isValid(w) and w.property("plugKey") == plug and w.isVisible():
            if scroll:
                area = w.parentWidget()
                while area is not None and not isinstance(area, QScrollArea):
                    area = area.parentWidget()
                if area is not None:
                    area.ensureWidgetVisible(w)
                settle(0.6)
                return row(plug, False)
            at = w.mapToGlobal(QPoint(w.width() + 14, w.height() // 2))
            under = QApplication.widgetAt(at)
            if under is None or not shiboken6.isValid(under) or under.objectName() != "fileBrowse":
                raise RuntimeError("no folder button beside " + plug)
            return at, under.toolTip()
    raise RuntimeError("no field for " + plug + " in the Attribute Editor")


def show(node):
    # The Attribute Editor is tabbed with the Channel Box in the Mantis workspace: its tab is brought to the front.
    cmds.select(node)
    for dock in window.findChildren(QDockWidget):
        if dock.windowTitle() == "Attribute Editor":
            dock.show()
            dock.raise_()
    settle(1.5)


def browse(plug, typed=None, accept=True, picture=None):
    # Presses the folder button beside a plug and, while the dialog is up, reads it, types a name with xdotool and
    # presses its button (or Escape). Gives what was seen.
    note = {"dialog": False}
    at, note["tip"] = row(plug)

    def accept_button(d):
        box = d.findChild(QDialogButtonBox, "buttonBox")
        return next(b for b in box.buttons() if box.buttonRole(b) == QDialogButtonBox.AcceptRole)

    def first():
        d = QApplication.activeModalWidget()
        if not isinstance(d, QFileDialog):
            note["instead"] = type(d).__name__ if d is not None else "nothing"
            if d is not None:
                d.close()
            return
        note.update(dialog=True, title=d.windowTitle(), save=d.acceptMode() == QFileDialog.AcceptSave, any_name=d.fileMode() == QFileDialog.AnyFile,
                    folder=d.directory().absolutePath(), filters=d.nameFilters(), button=accept_button(d).text().replace("&", ""))
        name = d.findChild(QLineEdit, "fileNameEdit")
        note["offered"] = name.text()
        xdotool("windowfocus", int(d.winId()))
        if typed is not None:
            press(name)
            xdotool("key", "ctrl+a")
            xdotool("type", "--delay", "20", typed)
        QTimer.singleShot(1200, second)

    def second():
        d = QApplication.activeModalWidget()
        if not isinstance(d, QFileDialog):
            note["lost"] = True
            return
        note["typed"] = d.findChild(QLineEdit, "fileNameEdit").text()
        note["enabled"] = accept_button(d).isEnabled()
        if picture:
            screen(picture)
        # A name that begins like a file there opens the list of names that complete it, which would take the click.
        if QApplication.activePopupWidget() is not None:
            note["completions"] = True
            QApplication.activePopupWidget().hide()
        if accept:
            press(accept_button(d))
        else:
            xdotool("key", "Escape")
        QTimer.singleShot(1500, third)

    def third():
        d = QApplication.activeModalWidget()
        if d is not None:
            # A question (replace the file? no such file?) or a dialog that did not close.
            note["left_up"] = type(d).__name__ + (": " + d.text() if isinstance(d, QMessageBox) else "")
            d.close()
            QTimer.singleShot(300, third)

    QTimer.singleShot(1500, first)
    xdotool("mousemove", at.x(), at.y())
    xdotool("click", 1)
    settle(6.0)
    note["value"] = cmds.getAttr(plug) or ""
    return note


check = {}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    if QApplication.primaryScreen().size().width() >= 3840:
        canvas = next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())
        place(window, 0, 0, 1920, 1080)
        place(canvas.window(), 1920, 0, 1920, 1080)
    root = Path(cmds.workspace(q=True, rootDirectory=True))
    check["project"] = str(root)
    # 1. The picture of a_texture_from_words: bricks.png in images, not there yet.
    cmds.file(str(examples.parent.parent / "tests/unit_scenes/machine_learning/a_texture_from_words.ma"), o=True, f=True)
    cmds.contextView(context="ml")
    show("bricks")
    check["bricks_there_before"] = (root / "images/bricks.png").exists()
    check["as_it_was"] = browse("bricks.outputFile", picture="file_browse_1_save_a_picture")
    check["as_it_was_path"] = mel.eval("mlRun -outputPath bricks")
    screen("file_browse_2_set")
    # Another name not there, typed.
    check["typed"] = browse("bricks.outputFile", typed="new_wall.png")
    # A name with no ending is given the picture's.
    check["no_ending"] = browse("bricks.outputFile", typed="plain")
    # Cancelled: nothing changes. And pressed again after.
    before = cmds.getAttr("bricks.outputFile")
    check["cancelled"] = browse("bricks.outputFile", typed="never.png", accept=False)
    check["cancelled_kept"] = cmds.getAttr("bricks.outputFile") == before
    # A file already there: chosen with no question, since choosing writes nothing.
    (root / "images/there.png").write_bytes(b"not a picture")
    check["there"] = browse("bricks.outputFile", typed="there.png")
    check["there_untouched"] = (root / "images/there.png").read_bytes() == b"not a picture"
    # The model is read: the dialog that opens a file.
    show("diffusion")
    check["model"] = browse("diffusion.file", accept=False)
    # 2. Caches not written yet.
    cmds.file(str(examples / "../../tests/unit_scenes/compute/caches_not_yet_written.ma"), o=True, f=True)
    cmds.contextView(context="compute")
    show("noName")
    check["cache"] = browse("noName.file", picture="file_browse_3_save_a_cache")
    show("asUsd")
    check["usd"] = browse("asUsd.file", typed="other", accept=True)
    show("inAFolder")
    check["in_a_folder"] = browse("inAFolder.file", accept=False)
    # 3. Written, waited for, read.
    cmds.file(str(examples / "../../tests/unit_scenes/compute/a_file_written_waited_for_and_read.ma"), o=True, f=True)
    show("ringWritten")
    check["waited"] = browse("ringWritten.files", typed="not_there_yet.txt", picture="file_browse_4_a_file_waited_for")
    show("report")
    check["read"] = browse("report.file", accept=False)
    # The project deleted with the Attribute Editor open: the button still opens somewhere that is there.
    show("ringCache")
    shutil.rmtree(root)
    check["project_gone"] = browse("ringCache.file", accept=False)
    check["project_back"] = root.is_dir()
    check["modified_by_cancel"] = cmds.getAttr("ringCache.file")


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
               AZTEK_MODEL_HOST="http://127.0.0.1:9")
    env.pop("MAYA_PROJECT", None)
    env.pop("MAYA_PROJECTS_DIR", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    subprocess.run([str(app), "--script", str(probe)], env=env, cwd=start_in, check=True, timeout=900, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]
    project = (work / "aztek" / "projects" / "default").as_posix()
    images, cache = project + "/images", project + "/cache"

    def saved(note, what):
        assert note["dialog"], "%s: no file dialog came up: %r" % (what, note)
        assert note["save"] and note["any_name"] and note["button"] == "Save", "%s: a file to save, the button reading Save: %r" % (what, note)
        assert "left_up" not in note and "lost" not in note, "%s: the dialog closed with no question: %r" % (what, note)

    def opened(note, what):
        assert note["dialog"] and not note["save"] and not note["any_name"] and note["button"] == "Open", "%s: a file to open: %r" % (what, note)

    # The case of 14/12/2026: bricks.png, not there, accepted as offered.
    n = got["as_it_was"]
    saved(n, "bricks")
    assert not got["bricks_there_before"], "the picture is not there before"
    assert n["folder"] == images and n["offered"] == "bricks.png", "it starts in the project's images with the name written: %r" % n
    assert n["enabled"], "a name not there yet can be accepted: %r" % n
    assert n["value"] == images + "/bricks.png" == got["as_it_was_path"], "the path the dialog gives is set, and is where the picture goes: %r, %r" % (n, got["as_it_was_path"])
    assert any("*.png" in f for f in n["filters"]), n
    assert "save" in n["tip"], n
    n = got["typed"]
    saved(n, "a typed name")
    assert n["typed"] == "new_wall.png" and n["enabled"] and n["value"] == images + "/new_wall.png", "a typed name not there is taken: %r" % n
    n = got["no_ending"]
    saved(n, "a name with no ending")
    assert n["value"] == images + "/plain.png", "a name with no ending gets the picture's: %r" % n
    n = got["cancelled"]
    assert n["dialog"] and got["cancelled_kept"] and n["value"] == images + "/plain.png", "cancelled, nothing changes: %r" % n
    n = got["there"]
    saved(n, "a file already there")
    assert n["value"] == images + "/there.png" and got["there_untouched"], "a file there is chosen with no question and not touched: %r" % n
    opened(got["model"], "the model")
    assert any("*.safetensors" in f for f in got["model"]["filters"]), got["model"]
    n = got["cache"]
    saved(n, "a cache")
    assert n["folder"] == cache and n["offered"] == "noName.abc" and n["value"] == cache + "/noName.abc", "a cache starts in the cache folder under its node's name: %r" % n
    n = got["usd"]
    saved(n, "a USD cache")
    assert n["offered"] == "run.usd" and any("*.usd" in f for f in n["filters"]) and n["value"] == cache + "/other.usd", "a USD cache lists USD files and gets .usd: %r" % n
    n = got["in_a_folder"]
    assert n["dialog"] and n["save"] and n["folder"] == cache and n["offered"] == "run.abc" and n["value"] == "shots/run.abc", "a folder not there yet: the nearest one that is: %r" % n
    n = got["waited"]
    assert n["dialog"] and not n["save"] and n["any_name"] and n["button"] == "Open", "a file waited for: any name, to open: %r" % n
    assert n["folder"] == cache and n["offered"] in ("", "ring.abc"), n
    assert n["enabled"] and "left_up" not in n and n["value"] == cache + "/not_there_yet.txt", "a file waited for need not be there: %r" % n
    opened(got["read"], "a script")
    assert got["read"]["folder"] in (project, project + "/scripts") and got["read"]["value"] == "scripts/report.py", got["read"]
    n = got["project_gone"]
    assert n["dialog"] and n["save"] and got["project_back"] and n["folder"] == cache, "the project deleted meanwhile is made again and the dialog starts in it: %r" % n
    assert got["modified_by_cancel"] == "ring.abc", got
    left = sorted(str(p.relative_to(start_in)) for p in start_in.rglob("*") if p.is_file())
    assert left == [], "nothing is written where Aztek was started: %r" % left
print("File browse passed: a picture, three caches and a waited-for file browsed for as files not there yet, in %s." % project)
