#!/usr/bin/env python3
"""The Graph Editor restores the pre-clip channel selection after a Trax clip is selected and deselected.

Usage: graph_editor_clip_selection.py build/aztek [shots dir]

An object with two animated channels is selected, and just translateX is picked in the Graph Editor outliner. Selecting
a Trax clip shows the clip curves; deselecting it must restore the still-live translateX selection, not lose it.
No xdotool: the app script drives the Graph Editor widgets itself and falls back to the offscreen Qt platform.
"""
import os
import subprocess
import sys
import tempfile

BIN = os.path.abspath(sys.argv[1])
SHOTS = sys.argv[2] if len(sys.argv) > 2 else None
work = tempfile.mkdtemp(prefix="aztek_ge_clip_selection_")
result = os.path.join(work, "result.txt")
driver = os.path.join(work, "driver.py")

DRIVER = r'''
import maya.cmds as cmds
import maya.mel as mel
import os, traceback
RESULT = os.environ["GE_CLIP_SELECTION_RESULT"]
SHOT = os.environ.get("GE_CLIP_SELECTION_SHOT")

open(RESULT, "w").write("RUNNING\n")

def log(s):
    with open(RESULT, "a") as f:
        f.write(s + "\n")

def check(what, ok, detail=""):
    log(("ok " if ok else "FAIL ") + what + ((" " + str(detail)) if detail else ""))
    return ok

try:
    from PySide6.QtCore import QPoint, QTimer, Qt
    from PySide6.QtTest import QTest
    from PySide6.QtWidgets import QApplication, QWidget

    app = QApplication.instance()
    state = {"step": 0}

    def finish(ok):
        log("DONE " + ("PASS" if ok else "FAIL"))
        app.exit(0 if ok else 1)

    def graph_window():
        for w in app.topLevelWidgets():
            if w.isVisible() and w.windowTitle() == "Graph Editor":
                return w
        return None

    def selected_curves(win):
        value = win.property("selectedCurves")
        if value is None:
            return []
        return sorted(str(x) for x in value)

    def shot(win, name):
        if not SHOT:
            return
        os.makedirs(SHOT, exist_ok=True)
        win.grab().save(os.path.join(SHOT, name + ".png"))

    def poll():
        state["step"] += 1
        try:
            step = state["step"]
            if step == 1:
                cmds.file(new=True, force=True)
                cmds.polyCube(name="box")
                cmds.setKeyframe("box.translateX", t=1, v=0)
                cmds.setKeyframe("box.translateX", t=11, v=10)
                cmds.setKeyframe("box.translateY", t=1, v=2)
                cmds.setKeyframe("box.translateY", t=11, v=4)
                # A separate character whose clip is selected in the Trax Editor while box keeps its channel selection.
                cmds.polyCube(name="clipbox")
                cmds.setKeyframe("clipbox.translateX", t=1, v=0)
                cmds.setKeyframe("clipbox.translateX", t=11, v=10)
                cmds.setKeyframe("clipbox.translateY", t=1, v=2)
                cmds.setKeyframe("clipbox.translateY", t=11, v=4)
                mel.eval("character -n hero clipbox.translateX clipbox.translateY;")
                mel.eval("clip -n walk -s 1 -end 11 hero;")
                cmds.select("box")
                mel.eval("GraphEditor;")
                QTimer.singleShot(800, poll)
                return
            if step == 2:
                win = graph_window()
                panel = None if win is None else win.findChild(QWidget, "graphChannelList")
                if win is None or panel is None or panel.height() < 54:
                    log("waiting for Graph Editor outliner")
                    QTimer.singleShot(300, poll)
                    return
                # Rows: object, translateX, translateY. Click translateX (x outside the pin/lock/mute icons).
                x = min(100, max(70, panel.width() // 2))
                QTest.mouseClick(panel, Qt.LeftButton, Qt.NoModifier, QPoint(x, 27))
                QTimer.singleShot(300, poll)
                return
            if step == 3:
                win = graph_window()
                before = selected_curves(win)
                ok = check("just translateX is selected before the clip", before == ["box_translateX"], before)
                shot(win, "before_clip")
                cmds.clipEditor(edit=True, selectClip="walk")
                QTimer.singleShot(800, poll)
                state["ok"] = ok
                return
            if step == 4:
                win = graph_window()
                during = selected_curves(win)
                ok = check("selecting the Trax clip selects its clip curves",
                           during == ["walkSource_clipbox_translateX", "walkSource_clipbox_translateY"], during)
                shot(win, "clip_selected")
                cmds.clipEditor(edit=True, deselectAll=True)
                QTimer.singleShot(800, poll)
                state["ok"] = state.get("ok", False) and ok
                return
            if step == 5:
                win = graph_window()
                after = selected_curves(win)
                ok = check("deselecting the clip restores just translateX", after == ["box_translateX"], after)
                shot(win, "clip_deselected")
                finish(state.get("ok", False) and ok)
                return
        except Exception:
            log("FAIL exception\n" + traceback.format_exc())
            finish(False)

    QTimer.singleShot(600, poll)
    QTimer.singleShot(30000, lambda: finish(False))
except Exception:
    with open(RESULT, "a") as f:
        f.write("FAIL setup\n" + traceback.format_exc() + "\nDONE FAIL\n")
'''

open(driver, "w").write(DRIVER)
env = dict(os.environ)
env["XDG_CONFIG_HOME"] = work
env["XDG_DATA_HOME"] = work
env["AZTEK_PREFS"] = work
env["AZTEK_APP_DIR"] = work
env["GE_CLIP_SELECTION_RESULT"] = result
if SHOTS:
    env["GE_CLIP_SELECTION_SHOT"] = SHOTS
if "DISPLAY" not in env and "WAYLAND_DISPLAY" not in env:
    env["QT_QPA_PLATFORM"] = "offscreen"
else:
    env["QT_QPA_PLATFORM"] = "xcb"
proc = subprocess.run([BIN, "--script", driver], env=env, timeout=90)
try:
    text = open(result).read()
except FileNotFoundError:
    sys.exit("the app wrote no result")
print(text)
if "DONE PASS" not in text:
    sys.exit(1)
