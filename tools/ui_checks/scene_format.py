#!/usr/bin/env python3
"""Check Aztek's own scene text (.aza, docs/SCENE_FORMAT.md) in the interface, under Xvfb with xdotool. The Lighthouse
example is opened, File > Save Scene As offers aztekAscii (*.aza), the type is chosen and a name typed with no
ending, and the file is saved as `.aza` under Aztek's header. A new scene, then File > Open Scene offers the type and
opens the file: the same nodes are back and the window's title names it. File > Save Scene saves it again as `.aza`.
Then the binary form: Save Scene As with aztekBinary (*.azb) and a name with no ending writes an `.azb`, Open Scene
offers the type and opens it with the same nodes, and the title names it. The wrong ways: Save Scene As cancelled
writes nothing, Open Scene of a file that is not there leaves the scene, a file of junk bytes named `.aza`, an empty
one and an `.azb` cut off half way leave Aztek working, the last with the scene open before untouched.
Usage: xvfb-run -a -s "-screen 0 1920x1080x24" scene_format.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
example = Path(__file__).resolve().parents[2] / "examples/mantis/geometry/a_lighthouse_on_the_rocks.ma"

with tempfile.TemporaryDirectory(prefix="aztek_scene_format_") as directory:
    work = Path(directory)
    # The example's images, found from where it is saved as they are from the example's own folder.
    (work / "sourceimages").symlink_to(example.parents[1] / "sourceimages")
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint, QTimer
from PySide6.QtGui import QAction
from PySide6.QtWidgets import QApplication, QComboBox, QDialogButtonBox, QFileDialog, QLineEdit, QMessageBox, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
work = Path(os.environ["AZTEK_FORMAT_WORK"])
keep = os.environ.get("AZTEK_FORMAT_PICTURES")
check = {}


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


def press(widget):
    at = widget.mapToGlobal(QPoint(widget.width() // 2, widget.height() // 2))
    xdotool("mousemove", at.x(), at.y())
    xdotool("click", 1)


def action(text):
    for a in window.findChildren(QAction):
        if a.text().split("\t")[0].replace("&", "").rstrip(".").strip() == text:
            return a
    raise RuntimeError("no menu item " + text)


def dialog(item, filter_wanted=None, typed=None, accept=True, picture=None):
    # Triggers a menu item that opens a file dialog and, while it is up, reads it, picks a type, types a name with
    # xdotool and presses its button (or Escape). Gives what was seen.
    note = {"dialog": False}

    tries = {"open": 0, "close": 0}

    def first():
        d = QApplication.activeModalWidget()
        if not isinstance(d, QFileDialog):
            # A slow machine: the dialog may not be up yet.
            tries["open"] += 1
            if d is None and tries["open"] < 40:
                QTimer.singleShot(500, first)
                return
            note["instead"] = type(d).__name__ if d is not None else "nothing"
            if d is not None:
                d.close()
            return
        note.update(dialog=True, title=d.windowTitle(), filters=d.nameFilters())
        if filter_wanted:
            d.selectNameFilter(filter_wanted)
        d.setDirectory(str(work))
        settle(0.3)
        name = d.findChild(QLineEdit, "fileNameEdit")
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
        note["chosen_filter"] = d.selectedNameFilter()
        note["typed"] = d.findChild(QLineEdit, "fileNameEdit").text()
        if QApplication.activePopupWidget() is not None:
            QApplication.activePopupWidget().hide()
        if picture:
            screen(picture)
        name = d.findChild(QLineEdit, "fileNameEdit")
        name.setFocus()
        xdotool("windowfocus", int(d.winId()))
        xdotool("key", "Return" if accept else "Escape")
        QTimer.singleShot(1500, third)

    def third():
        d = QApplication.activeModalWidget()
        tries["close"] += 1
        if tries["close"] > 6 and d is not None:
            # A dialog that will not take the name (a question each time): given up on, and said.
            note["would_not_close"] = True
            if isinstance(d, QFileDialog):
                d.reject()
            else:
                d.close()
            return
        if isinstance(d, QFileDialog):
            # The key went elsewhere (no window manager gives the dialog focus): the dialog's own accept or reject,
            # which reads the name typed as the button does.
            note["by_key"] = False
            if accept:
                d.accept()
            else:
                d.reject()
            QTimer.singleShot(800, third)
        elif d is not None:
            note["left_up"] = type(d).__name__ + (": " + d.text() if isinstance(d, QMessageBox) else "")
            d.close()
            QTimer.singleShot(300, third)

    QTimer.singleShot(500, first)
    action(item).trigger()
    settle(3.0)
    note.setdefault("by_key", True)
    return note


def step(what):
    import sys
    print("scene_format step: " + what, file=sys.stderr, flush=True)


def meshes():
    return sorted(cmds.ls(type="mesh") or [])


def run():
    window.resize(1920, 1080)
    window.move(0, 0)
    cmds.file(os.environ["AZTEK_FORMAT_EXAMPLE"], open=True, force=True)
    settle(2.0)
    before = meshes()
    check["meshes"] = len(before)
    aza = work / "lighthouse.aza"

    step("cancel")
    # Cancelled: nothing is written and the scene keeps its name.
    name_before = cmds.file(q=True, sceneName=True)
    check["cancelled"] = dialog("Save Scene As", "aztekAscii (*.aza)", "cancelled", accept=False)
    check["cancelled_wrote"] = sorted(p.name for p in work.iterdir() if p.name.startswith("cancelled"))
    check["cancelled_name_kept"] = cmds.file(q=True, sceneName=True) == name_before

    step("save as")
    # Saved as aztekAscii with no ending typed.
    check["save_as"] = dialog("Save Scene As", "aztekAscii (*.aza)", "lighthouse", picture="mantis-scene-format-save-as")
    check["saved_there"] = aza.exists()
    check["first_line"] = aza.read_text().splitlines()[0] if aza.exists() else ""
    check["name_after_save"] = cmds.file(q=True, sceneName=True)
    check["type_after_save"] = cmds.file(q=True, type=True)

    step("open")
    # A new scene, then Open Scene on the file.
    cmds.file(new=True, force=True)
    settle(1.0)
    check["open"] = dialog("Open Scene", "aztekAscii (*.aza)", str(aza))
    settle(3.0)
    check["meshes_back"] = meshes() == before
    check["title"] = window.windowTitle()
    # Through the scene's own camera, textured, as the example is meant to be seen.
    mel.eval('string $p = `getPanel -withFocus`; if (`getPanel -typeOf $p` != "modelPanel") $p = "modelPanel4"; lookThru $p shotCam; modelEditor -e -displayTextures 1 -displayAppearance "smoothShaded" $p;')
    settle(4.0)
    screen("mantis-scene-format-opened")

    step("save again")
    # Save Scene, with a change: .aza again.
    cmds.polyCube(name="added_after")
    check["save_again"] = mel.eval("file -save")
    check["still_aza"] = aza.read_text().splitlines()[0] if aza.exists() else ""
    check["added_saved"] = "added_after" in aza.read_text()

    step("binary")
    # Saved as aztekBinary from Save Scene As, a new scene, opened from Open Scene.
    azb = work / "lighthouse_binary.azb"
    with_binary = meshes()
    check["save_as_azb"] = dialog("Save Scene As", "aztekBinary (*.azb)", "lighthouse_binary", picture="mantis-scene-format-azb-save-as")
    check["azb_there"] = azb.exists()
    check["azb_magic"] = azb.read_bytes()[:8].hex() if azb.exists() else ""
    check["azb_size"] = azb.stat().st_size if azb.exists() else 0
    check["aza_size"] = aza.stat().st_size if aza.exists() else 0
    check["type_after_azb"] = cmds.file(q=True, type=True)
    cmds.file(new=True, force=True)
    settle(1.0)
    check["open_azb"] = dialog("Open Scene", "aztekBinary (*.azb)", str(azb))
    settle(3.0)
    check["azb_meshes_back"] = meshes() == with_binary
    check["azb_title"] = window.windowTitle()
    mel.eval('string $p = `getPanel -withFocus`; if (`getPanel -typeOf $p` != "modelPanel") $p = "modelPanel4"; lookThru $p shotCam; modelEditor -e -displayTextures 1 -displayAppearance "smoothShaded" $p;')
    settle(4.0)
    screen("mantis-scene-format-azb-opened")
    # Cut off half way: an error, and the scene open stays.
    half = work / "half.azb"
    half.write_bytes(azb.read_bytes()[: check["azb_size"] // 2])
    try:
        cmds.file(str(half), open=True, force=True)
        check["half_opened"] = True
    except Exception as e:
        check["half_error"] = str(e)
    check["scene_kept_after_half"] = meshes() == with_binary

    step("wrong ways")
    # The wrong ways.
    try:
        cmds.file(str(work / "not_there.aza"), open=True, force=True)
        check["missing_opened"] = True
    except Exception as e:
        check["missing_error"] = str(e)
    check["scene_kept_after_missing"] = cmds.objExists("added_after")
    junk = work / "junk.aza"
    junk.write_bytes(bytes((i * 2654435761 >> 13) & 255 for i in range(20000)))
    try:
        cmds.file(str(junk), open=True, force=True)
    except Exception as e:
        check["junk_error"] = str(e)
    empty = work / "empty.aza"
    empty.write_text("")
    cmds.file(str(empty), open=True, force=True)
    cmds.polySphere(name="still_working")
    check["working_after_junk"] = cmds.objExists("still_working")


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_FORMAT_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")

    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_FORMAT_PROBE=str(result), AZTEK_FORMAT_WORK=str(work), AZTEK_FORMAT_EXAMPLE=str(example), AZTEK_ECHO="1")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_FORMAT_PICTURES"] = str(pictures)
    log = work / "aztek.log"
    with open(log, "w") as err:
        run = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=900, stderr=err, text=True)
    assert run.returncode == 0 and result.exists(), "Aztek ended with %d:\n%s" % (run.returncode, log.read_text()[-3000:])
    got = json.loads(result.read_text())
    print(json.dumps(got, indent=1))
    assert "failed" not in got, got["failed"]
    n = got["cancelled"]
    assert n["dialog"] and "aztekAscii (*.aza)" in n["filters"], "Save Scene As offers aztekAscii: %r" % n
    assert got["cancelled_wrote"] == [] and got["cancelled_name_kept"], "cancelled writes nothing: %r" % got
    n = got["save_as"]
    assert n["dialog"] and n["chosen_filter"] == "aztekAscii (*.aza)" and "left_up" not in n, n
    assert got["saved_there"] and got["first_line"] == "//Aztek ASCII 1.0 scene", got
    assert got["name_after_save"].endswith("lighthouse.aza") and got["type_after_save"] == ["aztekAscii"], got
    n = got["open"]
    assert n["dialog"] and "aztekAscii (*.aza)" in n["filters"] and "left_up" not in n, n
    assert got["meshes_back"] and got["meshes"] > 5, got
    assert "lighthouse.aza" in got["title"], got["title"]
    assert got["still_aza"] == "//Aztek ASCII 1.0 scene" and got["added_saved"], got
    assert "missing_opened" not in got and got["scene_kept_after_missing"], got
    assert got["working_after_junk"], got
    n = got["save_as_azb"]
    assert n["dialog"] and n["chosen_filter"] == "aztekBinary (*.azb)" and "left_up" not in n, n
    assert got["azb_there"] and got["azb_magic"] == "89415a420d0a1a0a" and got["type_after_azb"] == ["aztekBinary"], got
    assert 0 < got["azb_size"] < got["aza_size"], got
    n = got["open_azb"]
    assert n["dialog"] and "aztekBinary (*.azb)" in n["filters"] and "left_up" not in n, n
    assert got["azb_meshes_back"] and "lighthouse_binary.azb" in got["azb_title"], got
    assert "half_opened" not in got and "cut off" in got.get("half_error", "") and got["scene_kept_after_half"], got
print("Scene format passed: saved as .aza and .azb from Save Scene As, opened from Open Scene, saved again; cancelled, missing, junk, empty and cut off files left Aztek working.")
