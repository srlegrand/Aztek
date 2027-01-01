#!/usr/bin/env python3
"""Channel Box pick clearing and middle-drag regression check (issue #2236).

Usage: channel_box_middle_mouse.py build/Aztek/AppRun

Runs on an X display; without one, run with QT_QPA_PLATFORM=offscreen and AZTEK_VIEWPORT=opengl.
Edits an attribute in the Channel Box, clicks in the viewport, and checks that the picked channel is let go and the
next middle drag moves with the manipulator instead. Locked channels do not take the middle-drag slider, and the
Channel Box slider itself still works while its channel stays picked.
"""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

BIN = os.path.abspath(sys.argv[1])
work = Path(tempfile.mkdtemp(prefix="aztek_channel_box_middle_"))
result = work / "result.txt"
driver = work / "driver.py"
mel = work / "driver.mel"

driver.write_text(r'''
import os
import traceback
from PySide6 import QtCore, QtGui, QtWidgets
from PySide6.QtTest import QTest
import maya.cmds as cmds
import maya.mel as mel

RESULT = os.environ["CHANNEL_MIDDLE_RESULT"]
open(RESULT, "w").close()
app = QtWidgets.QApplication.instance()
failures = []


def log(s):
    with open(RESULT, "a") as f:
        f.write(str(s) + "\n")


def check(name, ok, detail=""):
    log(("ok   " if ok else "FAIL ") + name + ((" " + str(detail)) if detail != "" else ""))
    if not ok:
        failures.append(name)


def wait(ms=160):
    QTest.qWait(ms)
    app.processEvents()


def mel_q(expr):
    return mel.eval(expr + ";")


def main_window():
    return next(w for w in app.topLevelWidgets() if w.objectName() == "MayaWindow")


def viewport(w):
    return next(v for v in w.findChildren(QtWidgets.QWidget)
                if v.isVisible() and v.metaObject().className() == "az::ViewportWidget")


def channel_label(w, attr):
    return next(l for l in w.findChildren(QtWidgets.QLabel)
                if l.isVisible() and l.objectName() == "channelName" and l.property("attr") == attr)


def channel_field(w, attr):
    return next(f for f in w.findChildren(QtWidgets.QLineEdit)
                if f.isVisible() and f.property("attr") == attr and f.objectName().startswith("channel"))


def picks():
    return list(mel_q("channelBox -q -selectedMainAttributes mainChannelBox") or [])


def edit_field(w, attr, text):
    f = channel_field(w, attr)
    QTest.mouseClick(f, QtCore.Qt.LeftButton)
    wait(160)
    f.selectAll()
    QTest.keyClicks(f, text)
    QTest.keyClick(f, QtCore.Qt.Key_Return)
    wait(360)


def click_view(v, pos=None):
    if pos is None:
        pos = v.rect().center()
    QTest.mouseClick(v, QtCore.Qt.LeftButton, QtCore.Qt.NoModifier, pos)
    wait(260)


def send(view, kind, x, y, button, buttons):
    local = QtCore.QPointF(float(x), float(y))
    glob = QtCore.QPointF(view.mapToGlobal(QtCore.QPoint(int(x), int(y))))
    ev = QtGui.QMouseEvent(kind, local, glob, button, buttons, QtCore.Qt.NoModifier)
    QtWidgets.QApplication.sendEvent(view, ev)
    app.processEvents()


def drag_middle(w, dx, dy, start=None):
    v = viewport(w)
    v.setFocus()
    wait(80)
    if start is None:
        x0, y0 = v.width() * 0.25, v.height() * 0.25
    else:
        x0, y0 = start
    send(v, QtCore.QEvent.MouseButtonPress, x0, y0, QtCore.Qt.MiddleButton, QtCore.Qt.MiddleButton)
    for i in range(1, 5):
        send(v, QtCore.QEvent.MouseMove, x0 + dx * i / 4, y0 + dy * i / 4, QtCore.Qt.NoButton, QtCore.Qt.MiddleButton)
    send(v, QtCore.QEvent.MouseButtonRelease, x0 + dx, y0 + dy, QtCore.Qt.MiddleButton, QtCore.Qt.NoButton)
    wait(240)


def drag_rotate(w, dx=120):
    v = viewport(w)
    drag_middle(w, dx, 0, (v.width() * 0.5, v.height() * 0.5 + 140.0))


def run():
    try:
        w = main_window()
        w.resize(1700, 1050)
        w.show()
        wait(500)
        cmds.file(new=True, force=True)
        cmds.polyCube(name="box", width=8, height=8, depth=8)
        cmds.select("box", replace=True)
        mel_q("viewFit -all")
        mel_q("manipRotateContext -e -ah 1 Rotate")
        wait(420)

        # Edit Translate X in the Channel Box, as in the report: the value commits and the channel stays picked.
        edit_field(w, "translateX", "2.5")
        check("typed Channel Box value commits", abs(float(cmds.getAttr("box.translateX")) - 2.5) < 1e-4,
              cmds.getAttr("box.translateX"))
        check("edited channel is picked", picks() == ["tx"], picks())
        check("edited channel is highlighted", bool(channel_label(w, "translateX").property("picked")))

        # A left click in the viewport keeps the selected object but lets the picked channel go.
        v = viewport(w)
        click_view(v)
        check("viewport click keeps the object selected", list(cmds.ls(selection=True) or []) == ["box"],
              cmds.ls(selection=True))
        check("viewport click clears the Channel Box pick", picks() == [], picks())
        check("viewport click removes the highlight",
              not bool(channel_label(w, "translateX").property("picked")))

        # Middle drag now turns the manipulator, not the previously picked channel.
        mel_q("RotateTool")
        wait(200)
        before_tx = float(cmds.getAttr("box.translateX"))
        before_ry = float(cmds.getAttr("box.rotateY"))
        drag_rotate(w)
        after_tx = float(cmds.getAttr("box.translateX"))
        after_ry = float(cmds.getAttr("box.rotateY"))
        check("viewport middle drag rotates the object", abs(after_ry - before_ry) > 1e-3,
              (before_ry, after_ry))
        check("viewport middle drag leaves the old channel alone", abs(after_tx - before_tx) < 1e-4,
              (before_tx, after_tx))

        # A locked picked channel does not take the virtual slider: middle drag still turns the manipulator.
        cmds.setAttr("box.translateX", 2.0)
        cmds.setAttr("box.translateY", 0)
        cmds.setAttr("box.translateZ", 0)
        cmds.setAttr("box.translateX", lock=True)
        mel_q("manipMoveContext -e -ah 2 Move")
        wait(320)
        QTest.mouseClick(channel_label(w, "translateX"), QtCore.Qt.LeftButton)
        wait(240)
        check("locked channel can still be picked", picks() == ["tx"], picks())
        drag_middle(w, 80, 0)
        check("middle drag with a locked picked channel moves with the manipulator",
              abs(float(cmds.getAttr("box.translateZ"))) > 1e-3,
              (cmds.getAttr("box.translateY"), cmds.getAttr("box.translateZ")))
        check("locked channel keeps its value", abs(float(cmds.getAttr("box.translateX")) - 2.0) < 1e-4,
              cmds.getAttr("box.translateX"))
        click_view(viewport(w))
        check("viewport click clears a locked picked channel", picks() == [], picks())
        cmds.setAttr("box.translateX", lock=False)
        cmds.setAttr("box.translateZ", 0)
        cmds.setAttr("box.rotateY", 0)
        wait(260)

        # The Channel Box's own virtual slider still works while its channel is picked.
        QTest.mouseClick(channel_label(w, "translateX"), QtCore.Qt.LeftButton)
        wait(220)
        check("channel picked for the slider", picks() == ["tx"], picks())
        drag_middle(w, 80, 0)
        slid = float(cmds.getAttr("box.translateX"))
        check("middle drag with a picked channel slides it", abs(slid - 2.0) > 0.1, slid)
        check("slider drag leaves rotation alone", abs(float(cmds.getAttr("box.rotateY"))) < 1e-4,
              cmds.getAttr("box.rotateY"))
        cmds.undo()
        wait(260)
        check("one undo restores the slid channel", abs(float(cmds.getAttr("box.translateX")) - 2.0) < 1e-4,
              cmds.getAttr("box.translateX"))

        check("no check failures", not failures, failures)
    except Exception:
        log("FAIL exception\n" + traceback.format_exc())
        failures.append("exception")
    log("DONE PASS" if not failures else "DONE FAIL")
    app.quit()


QtCore.QTimer.singleShot(900, run)
''')

mel.write_text('python("exec(open(\'%s\').read())");\n' % driver.as_posix())
env = dict(os.environ, CHANNEL_MIDDLE_RESULT=str(result),
           XDG_CONFIG_HOME=str(work / "config"), XDG_DATA_HOME=str(work / "data"),
           AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "app"))
env.setdefault("QT_QPA_PLATFORM", "xcb" if os.environ.get("DISPLAY") else "offscreen")
log_path = work / "app.log"
with open(log_path, "w") as log:
    try:
        subprocess.run([BIN, "--script", str(mel)], env=env, stdout=log, stderr=log, timeout=90, check=False)
    except subprocess.TimeoutExpired:
        pass
try:
    lines = result.read_text().splitlines()
except OSError:
    lines = []
if not lines or lines[-1] != "DONE PASS" or any(line.startswith("FAIL") for line in lines):
    print("\n".join(lines))
    print("app log:", log_path.read_text()[-3000:])
ok = bool(lines) and lines[-1] == "DONE PASS" and not any(line.startswith("FAIL") for line in lines)
print("channel_box_middle_mouse: " + ("PASS" if ok else "FAIL") + " (" + str(work) + ")")
sys.exit(0 if ok else 1)
