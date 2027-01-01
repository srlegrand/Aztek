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
import shutil
import subprocess
import sys
import tempfile

BIN = os.path.abspath(sys.argv[1])
work = Path(tempfile.mkdtemp(prefix="aztek_channel_box_middle_"))
result = work / "result.txt"
driver = work / "driver.py"
mel = work / "driver.mel"

driver.write_text(r'''
import json
import os
import traceback
import _aztek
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


def input_node_button(w, node):
    return next((b for b in w.findChildren(QtWidgets.QPushButton)
                 if b.isVisible() and b.objectName() == "channelNodeButton" and b.text() == node), None)


def input_label(w, attr):
    return next((l for l in w.findChildren(QtWidgets.QLabel)
                 if l.isVisible() and l.objectName() == "channelName"
                 and l.property("attr") == attr and l.property("inputPlug")), None)


def picks():
    return list(mel_q("channelBox -q -selectedMainAttributes mainChannelBox") or [])


def history_picks():
    return list(mel_q("channelBox -q -selectedHistoryAttributes mainChannelBox") or [])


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


def send(view, kind, x, y, button, buttons, mods=QtCore.Qt.NoModifier):
    local = QtCore.QPointF(float(x), float(y))
    glob = QtCore.QPointF(view.mapToGlobal(QtCore.QPoint(int(x), int(y))))
    ev = QtGui.QMouseEvent(kind, local, glob, button, buttons, mods)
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


def manip_handle(w, attr):
    v = viewport(w)
    data = json.loads(_aztek.node_manip_widget(int(v.property("viewId"))))
    return next((h for h in data.get("handles", [])
                 if h.get("attr") == attr and h.get("screenLogical")), None)


def channel_edit_action(w, label):
    cb = next((x for x in w.findChildren(QtWidgets.QWidget)
               if x.isVisible() and x.objectName() == "channelBox"), None)
    if cb is None:
        return None
    edit = next((m for m in cb.findChildren(QtWidgets.QMenu)
                 if m.title().replace("&", "") == "Edit"), None)
    if edit is None:
        return None
    edit.aboutToShow.emit()
    wait(100)
    return next((a for a in edit.actions() if a.text().replace("&", "") == label), None)


def rename_in_dialog(name):
    for top in app.topLevelWidgets():
        if isinstance(top, QtWidgets.QInputDialog) and top.isVisible():
            top.setTextValue(name)
            top.accept()
            return


def drag_left(w, dx, dy, start=None):
    v = viewport(w)
    v.setFocus()
    wait(80)
    if start is None:
        x0, y0 = v.width() * 0.5, v.height() * 0.5
    else:
        x0, y0 = start
    send(v, QtCore.QEvent.MouseButtonPress, x0, y0, QtCore.Qt.LeftButton, QtCore.Qt.LeftButton)
    for i in range(1, 5):
        send(v, QtCore.QEvent.MouseMove, x0 + dx * i / 4, y0 + dy * i / 4, QtCore.Qt.NoButton, QtCore.Qt.LeftButton)
    send(v, QtCore.QEvent.MouseButtonRelease, x0 + dx, y0 + dy, QtCore.Qt.LeftButton, QtCore.Qt.NoButton)
    wait(280)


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

        # A left drag on the temporary channel manipulator uses its displayed tool and keeps the pick.
        mel_q("SelectTool")
        cmds.setAttr("box.translateX", 0)
        cmds.setAttr("box.translateY", 0)
        cmds.setAttr("box.translateZ", 0)
        cmds.setAttr("box.rotateX", 0)
        cmds.setAttr("box.rotateY", 0)
        cmds.setAttr("box.rotateZ", 0)
        cmds.select("box", replace=True)
        mel_q("viewFit -all")
        wait(380)
        QTest.mouseClick(channel_label(w, "translateX"), QtCore.Qt.LeftButton)
        wait(220)
        check("translateX picked for the temporary manipulator", picks() == ["tx"], picks())
        v = viewport(w)
        drag_left(w, 60, 40, (v.width() * 0.5, v.height() * 0.5))
        moved = (abs(float(cmds.getAttr("box.translateX"))) + abs(float(cmds.getAttr("box.translateY"))) +
                 abs(float(cmds.getAttr("box.translateZ"))))
        check("left drag on the temporary channel manipulator moves the object", moved > 1e-2, moved)
        check("left drag on the temporary channel manipulator keeps the pick", picks() == ["tx"], picks())
        click_view(viewport(w))
        check("plain viewport click still clears the pick after the drag", picks() == [], picks())

        # A keyed channel still slides at the current frame, where setAttr holds the value.
        cmds.polyCube(name="keyed", width=4, height=4, depth=4)
        cmds.select("keyed", replace=True)
        cmds.currentTime(1)
        cmds.setKeyframe("keyed.translateX", time=1, value=2)
        wait(520)
        QTest.mouseClick(channel_label(w, "translateX"), QtCore.Qt.LeftButton)
        wait(220)
        check("keyed channel is picked", picks() == ["tx"], picks())
        drag_middle(w, 80, 0)
        keyed_tx = float(cmds.getAttr("keyed.translateX"))
        check("middle drag slides a keyed channel at the current frame", abs(keyed_tx - 2.0) > 0.1, keyed_tx)
        cmds.undo()
        wait(260)
        check("one undo restores the keyed channel",
              abs(float(cmds.getAttr("keyed.translateX")) - 2.0) < 1e-4,
              cmds.getAttr("keyed.translateX"))

        # A picked INPUTS channel lights its Show Manipulator handle; dragging it keeps the pick, and a viewport click
        # lets both go.
        cmds.select("box", replace=True)
        wait(220)
        mel_q("viewFit")
        wait(300)
        mel_q("ShowManipulators")
        wait(280)
        button = input_node_button(w, "polyCube1")
        check("INPUTS node button is listed", button is not None)
        if button is not None:
            QTest.mouseClick(button, QtCore.Qt.LeftButton)
            wait(360)
            label = input_label(w, "width")
            check("INPUTS width channel is listed", label is not None)
            if label is not None:
                QTest.mouseClick(label, QtCore.Qt.LeftButton)
                wait(220)
                check("INPUTS channel is picked", history_picks() == ["width"], history_picks())
                handle = manip_handle(w, "width")
                check("INPUTS Show Manipulator width handle is shown", handle is not None)
                if handle is not None:
                    v = viewport(w)
                    hx, hy = handle["screenLogical"]
                    cx, cy = v.width() * 0.5, v.height() * 0.5
                    ux, uy = hx - cx, hy - cy
                    length = max((ux * ux + uy * uy) ** 0.5, 1.0)
                    width_before = float(cmds.getAttr("polyCube1.width"))
                    drag_left(w, 60 * ux / length, 60 * uy / length, (hx, hy))
                    check("left drag on the INPUTS Show Manipulator handle changes width",
                          abs(float(cmds.getAttr("polyCube1.width")) - width_before) > 0.05,
                          (width_before, cmds.getAttr("polyCube1.width")))
                    check("INPUTS handle drag keeps the picked channel", history_picks() == ["width"], history_picks())
                width_before = float(cmds.getAttr("polyCube1.width"))
                v = viewport(w)
                drag_point = (v.width() * 0.12, v.height() * 0.88)
                drag_middle(w, 80, 0, drag_point)
                check("middle drag while INPUTS width is picked manipulates it",
                      abs(float(cmds.getAttr("polyCube1.width")) - width_before) > 0.1,
                      (width_before, cmds.getAttr("polyCube1.width")))
                width_before = float(cmds.getAttr("polyCube1.width"))
                click_view(viewport(w))
                check("viewport click clears the INPUTS channel pick", history_picks() == [], history_picks())
                label = input_label(w, "width")
                check("viewport click removes the INPUTS highlight",
                      label is not None and not bool(label.property("picked")))
                drag_middle(w, 80, 0, drag_point)
                check("Show Manipulator middle drag no longer takes the old INPUTS handle",
                      abs(float(cmds.getAttr("polyCube1.width")) - width_before) < 1e-4,
                      (width_before, cmds.getAttr("polyCube1.width")))

        # Picking a main channel after INPUTS, a script pick replacement and No Manipulators all let the side handle go.
        cmds.select("box", replace=True)
        wait(220)
        if input_label(w, "width") is None:
            btn = input_node_button(w, "polyCube1")
            if btn is not None:
                QTest.mouseClick(btn, QtCore.Qt.LeftButton)
                wait(320)
        lab = input_label(w, "width")
        check("INPUTS width available for stale-handle checks", lab is not None)
        if lab is not None:
            QTest.mouseClick(lab, QtCore.Qt.LeftButton)
            wait(180)
            check("INPUTS width picked again", history_picks() == ["width"], history_picks())
            QTest.mouseClick(channel_label(w, "translateX"), QtCore.Qt.LeftButton)
            wait(180)
            check("main channel replaces the INPUTS pick",
                  picks() == ["tx"] and history_picks() == [], (picks(), history_picks()))
            cmds.setAttr("box.translateX", lock=True)
            wait(140)
            v = viewport(w)
            drag_point = (v.width() * 0.12, v.height() * 0.88)
            width_before = float(cmds.getAttr("polyCube1.width"))
            drag_middle(w, 80, 0, drag_point)
            check("main pick clears the stale INPUTS Show Manipulator handle",
                  abs(float(cmds.getAttr("polyCube1.width")) - width_before) < 1e-4,
                  (width_before, cmds.getAttr("polyCube1.width")))
            cmds.setAttr("box.translateX", lock=False)
            wait(140)
            QTest.mouseClick(input_label(w, "width"), QtCore.Qt.LeftButton)
            wait(180)
            check("INPUTS width picked before script replacement", history_picks() == ["width"], history_picks())
            mel_q("channelBox -e -select box.translateX mainChannelBox;")
            wait(160)
            check("script pick selects the main channel", picks() == ["tx"], picks())
            cmds.setAttr("box.translateX", lock=True)
            wait(140)
            width_before = float(cmds.getAttr("polyCube1.width"))
            drag_middle(w, 80, 0, drag_point)
            check("script pick replacement clears the stale INPUTS handle",
                  abs(float(cmds.getAttr("polyCube1.width")) - width_before) < 1e-4,
                  (width_before, cmds.getAttr("polyCube1.width")))
            cmds.setAttr("box.translateX", lock=False)
            QTest.mouseClick(input_label(w, "width"), QtCore.Qt.LeftButton)
            wait(180)
            check("INPUTS width picked before No Manipulators", history_picks() == ["width"], history_picks())
            width_before = float(cmds.getAttr("polyCube1.width"))
            mel_q("channelBox -e -useManips none mainChannelBox;")
            check("No Manipulators is set live", mel_q("channelBox -q -useManips mainChannelBox") == "none",
                  mel_q("channelBox -q -useManips mainChannelBox"))
            drag_middle(w, 80, 0, drag_point)
            check("No Manipulators clears the INPUTS Show Manipulator handle at once",
                  abs(float(cmds.getAttr("polyCube1.width")) - width_before) < 1e-4,
                  (width_before, cmds.getAttr("polyCube1.width")))
            mel_q("channelBox -e -useManips standard mainChannelBox;")
            wait(200)

        # The picked side plugs follow another object's expanded INPUTS hierarchy on refresh.
        cmds.select("keyed", replace=True)
        wait(340)
        next_button = next((b for b in w.findChildren(QtWidgets.QPushButton)
                            if b.isVisible() and b.objectName() == "channelNodeButton"), None)
        check("second object's INPUTS node button is listed", next_button is not None)
        if next_button is not None:
            QTest.mouseClick(next_button, QtCore.Qt.LeftButton)
            wait(380)
            check("expanded second INPUTS lists its width channel", input_label(w, "width") is not None)
            check("expanded INPUTS hierarchy updates host side plugs", history_picks() == ["width"], history_picks())

        # No Manipulators from a live channelBox command clears the temporary override and tool at once.
        cmds.select("box", replace=True)
        cmds.setAttr("box.translateX", 2.0)
        cmds.setAttr("box.translateY", 0)
        cmds.setAttr("box.translateZ", 0)
        cmds.setAttr("box.rotateX", 0)
        cmds.setAttr("box.rotateY", 0)
        cmds.setAttr("box.rotateZ", 0)
        mel_q("manipRotateContext -e -ah 1 Rotate")
        mel_q("RotateTool")
        wait(200)
        QTest.mouseClick(channel_label(w, "translateX"), QtCore.Qt.LeftButton)
        wait(180)
        check("translateX picked before No Manipulators", picks() == ["tx"], picks())
        mel_q("channelBox -e -useManips none mainChannelBox")
        check("No Manipulators is live at once", mel_q("channelBox -q -useManips mainChannelBox") == "none")
        drag_rotate(w)
        check("middle drag immediately after No Manipulators follows Rotate, not the picked axis",
              abs(float(cmds.getAttr("box.rotateY"))) > 1e-3 and
              abs(float(cmds.getAttr("box.translateX")) - 2.0) < 1e-4,
              (cmds.getAttr("box.translateX"), cmds.getAttr("box.rotateY")))
        check("translateX stays picked under No Manipulators", picks() == ["tx"], picks())

        mel_q("channelBox -e -useManips standard mainChannelBox")
        check("Standard Manipulators is restored live",
              mel_q("channelBox -q -useManips mainChannelBox") == "standard")
        cmds.setAttr("box.translateX", 2.0)
        cmds.setAttr("box.rotateY", 0)
        QTest.mouseClick(channel_label(w, "translateX"), QtCore.Qt.LeftButton)
        wait(180)
        drag_middle(w, 80, 0)
        check("middle drag slides again after Standard Manipulators returns",
              abs(float(cmds.getAttr("box.translateX")) - 2.0) > 0.1,
              cmds.getAttr("box.translateX"))

        # Activating Rotate while a channel is picked cancels the override across the next Channel Box refresh.
        click_view(viewport(w))
        mel_q("SelectTool")
        cmds.select("box", replace=True)
        cmds.setAttr("box.translateX", 2.0)
        cmds.setAttr("box.translateY", 0)
        cmds.setAttr("box.translateZ", 0)
        cmds.setAttr("box.rotateX", 0)
        cmds.setAttr("box.rotateY", 0)
        cmds.setAttr("box.rotateZ", 0)
        cmds.setAttr("box.translateX", lock=True)
        mel_q("manipRotateContext -e -ah 1 Rotate")
        mel_q("manipMoveContext -e -ah 2 Move")
        wait(360)
        QTest.mouseClick(channel_label(w, "translateX"), QtCore.Qt.LeftButton)
        wait(220)
        check("locked translateX picked before activating Rotate", picks() == ["tx"], picks())
        mel_q("RotateTool")
        wait(560)
        check("tool activation keeps the picked channel", picks() == ["tx"], picks())
        cmds.setAttr("box.rotateY", 0)
        cmds.setAttr("box.translateZ", 0)
        drag_rotate(w)
        check("activated Rotate stays active across the refresh",
              abs(float(cmds.getAttr("box.rotateY"))) > 1e-3 and
              abs(float(cmds.getAttr("box.translateZ"))) < 1e-4 and
              abs(float(cmds.getAttr("box.translateX")) - 2.0) < 1e-4,
              (cmds.getAttr("box.translateX"), cmds.getAttr("box.translateZ"), cmds.getAttr("box.rotateY")))
        cmds.setAttr("box.rotateY", 0)
        cmds.setAttr("box.translateZ", 0)
        QTest.mouseClick(channel_label(w, "translateX"), QtCore.Qt.LeftButton)
        wait(220)
        drag_rotate(w)
        check("fresh pick re-enables the channel override",
              abs(float(cmds.getAttr("box.translateZ"))) > 1e-3 and
              abs(float(cmds.getAttr("box.rotateY"))) < 1e-4,
              (cmds.getAttr("box.translateZ"), cmds.getAttr("box.rotateY")))

        # Alt+click navigation leaves the picked channel alone.
        QTest.mouseClick(viewport(w), QtCore.Qt.LeftButton, QtCore.Qt.AltModifier, QtCore.QPoint(60, 60))
        wait(260)
        check("Alt+click in the view keeps the picked channel", picks() == ["tx"], picks())
        cmds.setAttr("box.translateX", lock=False)

        # A keyed pairBlend-driven channel does not swallow the drag: it falls through to the manipulator.
        mel_q("polyCube -n pbBox; pairBlend -n pbBlend -node pbBox -attribute translate; "
              "setAttr pbBlend.weight 0; setKeyframe -t 1 -v 2 pbBox.tx; currentTime 1; select -r pbBox;")
        wait(420)
        check("keyed pairBlend channel has its keyed value",
              abs(float(cmds.getAttr("pbBox.translateX")) - 2.0) < 1e-4, cmds.getAttr("pbBox.translateX"))
        QTest.mouseClick(channel_label(w, "translateX"), QtCore.Qt.LeftButton)
        wait(220)
        check("pairBlend translateX picked", picks() == ["tx"], picks())
        mel_q("manipRotateContext -e -ah 1 Rotate")
        mel_q("RotateTool")
        wait(420)
        cmds.setAttr("pbBox.rotateY", 0)
        drag_rotate(w)
        check("keyed pairBlend channel falls through to the manipulator",
              abs(float(cmds.getAttr("pbBox.rotateY"))) > 1e-3 and
              abs(float(cmds.getAttr("pbBox.translateX")) - 2.0) < 1e-4,
              (cmds.getAttr("pbBox.translateX"), cmds.getAttr("pbBox.rotateY")))

        # Edit Attribute on an INPUTS channel keeps its host plug; a failed rename keeps the old pick.
        cmds.select("box", replace=True)
        wait(300)
        if input_label(w, "width") is None:
            btn = input_node_button(w, "polyCube1")
            if btn is not None:
                QTest.mouseClick(btn, QtCore.Qt.LeftButton)
                wait(320)
        mel_q("addAttr -ln inputA -at double -k 1 polyCube1;")
        wait(360)
        input_a = input_label(w, "inputA")
        check("INPUTS added attribute is listed", input_a is not None)
        if input_a is not None:
            QTest.mouseClick(input_a, QtCore.Qt.LeftButton)
            wait(180)
            check("INPUTS added attribute is picked", history_picks() == ["inputA"], history_picks())
            action = channel_edit_action(w, "Edit Attribute")
            check("Edit Attribute is available for an INPUTS channel", action is not None)
            if action is not None:
                QtCore.QTimer.singleShot(140, lambda: rename_in_dialog("renamedInput"))
                action.trigger()
                wait(420)
                check("INPUTS attribute is renamed",
                      bool(cmds.attributeQuery("renamedInput", node="polyCube1", exists=True)))
                check("INPUTS rename keeps the host side plug", history_picks() == ["renamedInput"], history_picks())
                label = input_label(w, "renamedInput")
                check("INPUTS renamed channel stays picked",
                      label is not None and bool(label.property("picked")))
        mel_q("addAttr -ln inputB -at double -k 1 polyCube1;")
        wait(360)
        input_b = input_label(w, "inputB")
        check("second INPUTS added attribute is listed", input_b is not None)
        if input_b is not None:
            QTest.mouseClick(input_b, QtCore.Qt.LeftButton)
            wait(180)
            check("second INPUTS added attribute is picked", history_picks() == ["inputB"], history_picks())
            action = channel_edit_action(w, "Edit Attribute")
            if action is not None:
                QtCore.QTimer.singleShot(140, lambda: rename_in_dialog("height"))
                action.trigger()
                wait(320)
                check("failed INPUTS rename keeps the attribute",
                      bool(cmds.attributeQuery("inputB", node="polyCube1", exists=True)))
                check("failed rename keeps the old pick", history_picks() == ["inputB"], history_picks())
                label = input_label(w, "inputB")
                check("failed rename keeps the old highlight",
                      label is not None and bool(label.property("picked")))

        # Edit Attribute and Delete Attributes resync the host picks.
        cmds.select("box", replace=True)
        mel_q("addAttr -ln customA -at double -k 1 -dv 1 box;")
        wait(360)
        QTest.mouseClick(channel_label(w, "customA"), QtCore.Qt.LeftButton)
        wait(220)
        check("added custom attribute picked", picks() == ["customA"], picks())
        action = channel_edit_action(w, "Edit Attribute")
        check("Edit Attribute action is available", action is not None)
        if action is not None:
            QtCore.QTimer.singleShot(140, lambda: rename_in_dialog("renamedA"))
            action.trigger()
            wait(420)
            check("Edit Attribute renames the attribute",
                  bool(cmds.attributeQuery("renamedA", node="box", exists=True)))
            check("Edit Attribute resyncs the host picks", picks() == ["renamedA"], picks())
            label = channel_label(w, "renamedA")
            check("Edit Attribute keeps the renamed channel picked",
                  label is not None and bool(label.property("picked")))
        mel_q("polyCube -n box2; addAttr -ln doomedA -at double -k 1 box box2; select -r box;")
        wait(460)
        QTest.mouseClick(channel_label(w, "doomedA"), QtCore.Qt.LeftButton)
        wait(220)
        check("attribute to delete picked", picks() == ["doomedA"], picks())
        action = channel_edit_action(w, "Delete Attributes")
        check("Delete Attributes action is available", action is not None)
        if action is not None:
            action.trigger()
            wait(460)
            check("Delete Attributes removes the attribute",
                  not bool(cmds.attributeQuery("doomedA", node="box", exists=True)))
            check("Delete Attributes clears the host picks", picks() == [], picks())
            cmds.select("box2", replace=True)
            wait(360)
            check("deleted pick does not carry to another object with that attribute", picks() == [], picks())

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
ok = False
try:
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
finally:
    if ok:
        shutil.rmtree(work, ignore_errors=True)
sys.exit(0 if ok else 1)
