"""The Outliner's double clicks, the Attribute Editor's width, tab and drops, the Connection Editor, the anti-aliasing
preference, the Harold Log and Render Region's button, which needs a view that draws: offscreen it is skipped.

Run with --script tools/ui_checks/outliner_connection_region.py in an isolated Aztek session. Set CHECK_RESULT for the log.
Exits with 0 when all passed."""
import os
import traceback

from PySide6.QtCore import QMimeData, QPoint, QSettings, Qt, QTimer
from PySide6.QtGui import QAction, QDragEnterEvent, QDragMoveEvent, QDropEvent
from PySide6.QtTest import QTest
from PySide6.QtWidgets import (QApplication, QComboBox, QDockWidget, QLabel, QLineEdit, QMainWindow, QPlainTextEdit, QPushButton, QScrollArea, QTabWidget,
                               QToolButton, QTreeWidget, QTreeWidgetItemIterator)
import aztek.cmds as cmds
import aztek.mel as mel


def rows(tree):
    it = QTreeWidgetItemIterator(tree)
    while it.value():
        yield it.value()
        it += 1


def row(tree, name):
    return next(i for i in rows(tree) if i.text(0) == name)


def double_click(tree, name, on_icon):
    item = row(tree, name)
    tree.scrollToItem(item)
    rect = tree.visualItemRect(item)
    x = rect.left() + (tree.iconSize().width() // 2 + 2 if on_icon else tree.iconSize().width() + 20)
    at = QPoint(x, rect.center().y())
    QTest.mouseClick(tree.viewport(), Qt.LeftButton, Qt.NoModifier, at)
    QTest.mouseDClick(tree.viewport(), Qt.LeftButton, Qt.NoModifier, at)
    # Its last release too, as a mouse sends it: the panels wait for the button before they follow the scene.
    QTest.mouseRelease(tree.viewport(), Qt.LeftButton, Qt.NoModifier, at)
    QTest.qWait(400)


def check_outliner(window):
    tree = next(w for w in QApplication.allWidgets() if w.objectName() == "outliner" and w.isVisible() and w.height() > 100)
    attr = window.findChild(QDockWidget, "attrDock")
    channel = window.findChild(QDockWidget, "channelDock")
    # One behind the other, as they start, whatever layout was kept.
    lock = window.findChild(QToolButton, "uiLock")
    if lock and lock.isChecked():
        lock.click()
    for d in (channel, attr):
        d.setFloating(False)
        window.addDockWidget(Qt.RightDockWidgetArea, d)
        d.show()
    window.tabifyDockWidget(channel, attr)
    channel.show()
    channel.raise_()
    QTest.qWait(300)
    # Room to widen in, and a narrow width kept from before.
    window.showNormal()
    window.resize(2100, window.height())
    QTest.qWait(300)
    settings = QSettings()
    kept = 360
    settings.setValue("docks/side/attrDock", kept)

    def editing():
        return [e for e in tree.findChildren(QLineEdit) if e.isVisible()]

    double_click(tree, "ballB", True)
    assert not editing(), "a double click on the icon renames"
    assert cmds.ls(selection=True) == ["ballB"]
    assert not attr.visibleRegion().isEmpty(), "the Attribute Editor is in front"
    tabs = attr.findChild(QTabWidget)
    assert any(tabs.tabText(i) == "ballB" for i in range(tabs.count())), "on the node double clicked"
    # It widens once its rows are laid out.
    for _ in range(60):
        if attr.width() >= min(400, window.width() // 2):
            break
        QTest.qWait(50)
    assert attr.width() >= min(400, window.width() // 2), f"wide enough to read: {attr.width()}"
    assert int(settings.value("docks/side/attrDock")) == kept, "the width kept is not the one it was given"
    channel.show()
    channel.raise_()
    QTest.qWait(300)

    double_click(tree, "ballA", False)
    assert editing(), "a double click on the name renames"
    QTest.keyClick(editing()[0], Qt.Key_Escape)
    assert attr.visibleRegion().isEmpty(), "and leaves the Attribute Editor where it was"


def check_tab_memory(window):
    attr = window.findChild(QDockWidget, "attrDock")
    attr.show()
    attr.raise_()
    tabs = attr.findChild(QTabWidget)

    def pick(name):
        cmds.select(name, replace=True)
        QTest.qWait(300)
        return tabs.tabText(tabs.currentIndex())

    def show(name):
        tabs.setCurrentIndex(next(i for i in range(tabs.count()) if tabs.tabText(i) == name))

    pick("ballA")
    show("ballA")
    assert pick("ballB") == "ballB", "the transform, as the last one"
    show("ballBShape")
    assert pick("ballA") == "ballAShape", "the shape, as the last one"


def check_drops(window):
    """A node dropped on a row of the Attribute Editor opens the Connection Editor; one dropped on nothing does nothing."""
    cmds.shadingNode("lambert", asShader=True, name="dropOn")
    cmds.shadingNode("checker", asTexture=True, name="dropped")
    attr = window.findChild(QDockWidget, "attrDock")
    attr.show()
    attr.raise_()
    cmds.select("dropOn", replace=True)
    QTest.qWait(400)
    tabs = attr.findChild(QTabWidget)
    editor = tabs.parentWidget()
    page = tabs.currentWidget()
    area = page if isinstance(page, QScrollArea) else page.findChild(QScrollArea)
    field = next(w for w in area.widget().findChildren(QLabel) if w.isVisible() and w.property("aePlug") == "dropOn.diffuse")

    def connection_editors():
        return [w for w in QApplication.topLevelWidgets() if w.windowTitle() == "Connection Editor" and w.isVisible()]

    def drop(at):
        mime = QMimeData()
        mime.setData("application/x-aztek-shade-node", b"dropped")
        args = (Qt.CopyAction, mime, Qt.MiddleButton, Qt.NoModifier)
        QApplication.sendEvent(editor, QDragEnterEvent(at, *args))
        move = QDragMoveEvent(at, *args)
        QApplication.sendEvent(editor, move)
        QApplication.sendEvent(editor, QDropEvent(at, *args))
        QTest.qWait(300)
        return move.isAccepted()

    assert not drop(QPoint(editor.width() // 2, editor.height() - 2)), "the buttons at the foot take nothing"
    assert not connection_editors()
    assert drop(field.mapTo(editor, field.rect().center())), "a row takes it"
    opened = connection_editors()
    assert opened, "the Connection Editor"
    assert {"Outputs: dropped", "Inputs: dropOn"} <= {w.text() for w in opened[0].findChildren(QLabel)}
    assert not cmds.listConnections("dropOn.diffuse"), "nothing is connected until asked"
    opened[0].close()


def check_preferences():
    """A count of samples that isn't in the list shows as it is, and is kept."""
    kept = os.environ.get("AZTEK_MSAA")
    mel.eval("PreferencesWindow;")
    QTest.qWait(400)
    combo = next(w for w in QApplication.allWidgets() if isinstance(w, QComboBox) and w.toolTip().startswith("Off draws the 3D views"))
    values = [combo.itemText(i) for i in range(combo.count())]
    assert values[:4] == ["Off", "2 Samples", "4 Samples", "8 Samples"], values
    want = int(kept) if kept else 4
    assert combo.currentText() == ("Off" if want == 1 else f"{want} Samples"), combo.currentText()
    combo.window().close()


def check_log(window):
    cmds.haroldLog(clear=True)
    cmds.haroldClearCache()
    action = next(a for a in window.findChildren(QAction) if a.text().startswith("Harold Log"))
    action.trigger()
    QTest.qWait(700)
    log = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "haroldLog" and w.isVisible())
    text = log.findChild(QPlainTextEdit)
    assert "cache cleared" in text.toPlainText(), text.toPlainText()
    next(b for b in log.findChildren(QPushButton) if b.text() == "Clear").click()
    QTest.qWait(700)
    assert not text.toPlainText() and not cmds.haroldLog()
    log.close()


def check_connections():
    cmds.shadingNode("lambert", asShader=True, name="shade")
    cmds.shadingNode("file", asTexture=True, name="image")
    cmds.connectAttr("image.outColor", "shade.color")
    mel.eval("select -r image;")
    mel.eval("ConnectionEditor;")
    QTest.qWait(300)
    editor = next(w for w in QApplication.allWidgets() if w.windowTitle() == "Connection Editor" and w.isVisible())
    left, right = editor.findChildren(QTreeWidget)
    buttons = {b.text(): b for b in editor.findChildren(QPushButton)}

    def load(side, node):
        cmds.select(node, replace=True)
        QTest.mouseClick(buttons["Reload " + side], Qt.LeftButton)
        QTest.qWait(150)

    def click(tree, name):
        item = row(tree, name)
        tree.scrollToItem(item)
        QTest.mouseClick(tree.viewport(), Qt.LeftButton, Qt.NoModifier, tree.visualItemRect(item).center())
        QTest.qWait(150)

    def grey(tree, name):
        return row(tree, name).foreground(0).style() != Qt.NoBrush

    # The material drives nothing that drives it, and its inputs are told from its output.
    load("Left", "shade")
    load("Right", "image")
    assert grey(left, "diffuse") and not grey(left, "outColor")
    click(left, "outColor")
    assert grey(right, "colorGain"), "a cycle"
    click(right, "colorGain")
    assert not cmds.listConnections("image.colorGain", source=True, destination=False)
    assert any("can't drive" in w.text() for w in editor.findChildren(QLabel))
    # An output, then an input: connected, and disconnected by the next click.
    load("Left", "image")
    load("Right", "shade")
    click(left, "outAlpha")
    assert not grey(right, "diffuse")
    click(right, "diffuse")
    assert cmds.listConnections("shade.diffuse", plugs=True) == ["image.outAlpha"]
    click(right, "diffuse")
    assert not cmds.listConnections("shade.diffuse")
    editor.close()


def check_region(window):
    if QApplication.platformName() == "offscreen":
        return "skipped, no view draws offscreen"
    button = next(b for b in window.findChildren(QToolButton) if b.isVisible() and b.toolTip().startswith("Render Region"))
    assert not button.isChecked()
    button.click()
    QTest.qWait(200)
    assert button.isChecked(), "on until it is turned off"
    button.click()
    QTest.qWait(200)
    assert not button.isChecked()


def check():
    result, log = 1, []
    try:
        window = next(w for w in QApplication.topLevelWidgets() if isinstance(w, QMainWindow) and w.findChild(QDockWidget, "attrDock"))
        parts = (("outliner", lambda: check_outliner(window)), ("tab memory", lambda: check_tab_memory(window)),
                 ("drops", lambda: check_drops(window)), ("connections", check_connections),
                 ("preferences", check_preferences), ("log", lambda: check_log(window)), ("region", lambda: check_region(window)))
        for name, part in parts:
            try:
                log.append(f"{name}: {part() or 'ok'}")
            except Exception:
                log.append(f"{name}: FAILED\n{traceback.format_exc()}")
        result = 1 if any("FAILED" in line for line in log) else 0
    except Exception:
        log.append(traceback.format_exc())
    finally:
        text = "\n".join(log)
        print(text)
        if os.environ.get("CHECK_RESULT"):
            with open(os.environ["CHECK_RESULT"], "w", encoding="utf-8") as f:
                f.write(text + "\n")
        QApplication.exit(result)


cmds.polySphere(name="ballA")
cmds.polySphere(name="ballB")
cmds.select(clear=True)
mel.eval("OutlinerWindow;")
QTimer.singleShot(1500, check)
