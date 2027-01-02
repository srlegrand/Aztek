# Run with isolated preferences in a fresh scene. This check exits the application.
from PySide6.QtCore import Qt, QTimer
from PySide6.QtTest import QTest
from PySide6.QtWidgets import QApplication, QDoubleSpinBox, QLineEdit
import aztek.cmds as cmds
import aztek.mel as mel


def focus(field):
    field.window().activateWindow()
    field.setFocus()
    QTest.qWait(150)


def attribute(plug):
    return next(w for w in QApplication.allWidgets()
                if isinstance(w, QLineEdit) and w.isVisible() and w.property("plugKey") == plug)


def check_undo():
    result = 1
    try:
        tabs = next(w for w in QApplication.allWidgets() if w.objectName() == "aeTabs" and w.isVisible())
        tabs.setCurrentIndex(0)
        QTest.qWait(200)
        x = attribute("pCube1.translateX")
        focus(x)
        x.selectAll()
        QTest.keyClicks(x, "7")
        # Committing X rebuilds the page. Find Y again after the focus change.
        QTest.keyClick(x, Qt.Key_Tab)
        QTest.qWait(250)
        y = attribute("pCube1.translateY")
        original = y.text()
        y.selectAll()
        QTest.keyClicks(y, "42")
        QTest.keyClick(y, Qt.Key_Z, Qt.ControlModifier)
        assert y.text() == original
        assert y.hasFocus()
        assert cmds.getAttr("pCube1.translateX") == 7
        QTest.keyClick(y, Qt.Key_Z, Qt.ControlModifier)
        QTest.qWait(200)
        assert cmds.getAttr("pCube1.translateX") == 0

        mel.eval("RenderGlobalsWindow;")
        QTest.qWait(500)
        sizes = {w.toolTip(): w for w in QApplication.allWidgets()
                 if isinstance(w, QDoubleSpinBox) and w.isVisible()}
        width = sizes["defaultResolution.width"]
        height = sizes["defaultResolution.height"]
        before = cmds.getAttr("defaultResolution.width")
        focus(width)
        width.selectAll()
        QTest.keyClicks(width, "1234")
        QTest.keyClick(width, Qt.Key_Tab)
        QTest.qWait(250)
        assert height.hasFocus()
        assert cmds.getAttr("defaultResolution.width") == 1234
        QTest.keyClick(height, Qt.Key_Z, Qt.ControlModifier)
        QTest.qWait(200)
        assert cmds.getAttr("defaultResolution.width") == before
        assert width.value() == before
        QTest.keyClick(height, Qt.Key_Z, Qt.ControlModifier | Qt.ShiftModifier)
        QTest.qWait(200)
        assert cmds.getAttr("defaultResolution.width") == 1234
        assert width.value() == 1234
        result = 0
    finally:
        QTimer.singleShot(300, lambda: QApplication.exit(result))


cmds.polyCube(name="pCube1")
cmds.select("pCube1")
mel.eval("AttributeEditor;")
QTimer.singleShot(1200, check_undo)
