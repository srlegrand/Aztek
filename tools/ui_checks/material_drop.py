"""Run with Aztek --script on an isolated X display. Set DROP_RESULT to an output path."""
import os
import traceback
import maya.cmds as cmds
import maya.mel as mel
from PySide6.QtCore import QMimeData, QPoint, QTimer, Qt
from PySide6.QtGui import QDragEnterEvent, QDropEvent
from PySide6.QtWidgets import QApplication

result = os.environ.get("DROP_RESULT", "out")


def check():
    try:
        view = next(w for w in QApplication.allWidgets()
                    if w.isVisible() and w.metaObject().className() == "az::ViewportWidget")
        mime = QMimeData()
        mime.setData("application/x-aztek-material", b"paint")
        args = (Qt.CopyAction, mime, Qt.MiddleButton, Qt.NoModifier)
        center = view.rect().center()
        for point in (QPoint(3, 3), center):
            enter = QDragEnterEvent(point, *args)
            QApplication.sendEvent(view, enter)
            assert enter.isAccepted(), "material drag rejected"
            drop = QDropEvent(point, *args)
            QApplication.sendEvent(view, drop)
            assert drop.isAccepted() == (point == center), point
        assert cmds.ls(selection=True) == ["other"], cmds.ls(selection=True)
        cmds.hyperShade(objects="paint")
        assert cmds.ls(selection=True) == ["targetShape"], cmds.ls(selection=True)
        message = "PASS"
    except Exception:
        message = traceback.format_exc()
    with open(result, "w") as stream:
        stream.write(message)
    QApplication.quit()


cmds.polyCube(name="target", width=4, height=4, depth=4)
cmds.polyCube(name="other")
cmds.move(15, 0, 0, "other")
cmds.shadingNode("lambert", asShader=True, name="paint")
cmds.select("other")
mel.eval("HypershadeWindow;")
QTimer.singleShot(1500, check)
