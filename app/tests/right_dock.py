# In a fresh default workspace, pass --script a MEL file containing
# python("exec(open('app/tests/right_dock.py').read())");
# Use isolated preferences. The test resizes both docks and exits the app.
from PySide6.QtCore import QEventLoop, QSettings, Qt, QTimer
from PySide6.QtWidgets import QApplication, QDockWidget, QMainWindow, QPushButton


def settle():
    loop = QEventLoop()
    QTimer.singleShot(250, loop.quit)
    loop.exec()


def check_right_dock():
    window = next(w for w in QApplication.topLevelWidgets()
                  if isinstance(w, QMainWindow) and w.findChild(QDockWidget, "channelDock"))
    channel = window.findChild(QDockWidget, "channelDock")
    editor = window.findChild(QDockWidget, "attrDock")
    if editor not in window.tabifiedDockWidgets(channel):
        return False

    width = max(300, channel.minimumSizeHint().width())
    window.resizeDocks([channel], [width], Qt.Horizontal)
    settle()
    narrow = channel.width()
    if narrow > width:
        return False

    editor.show()
    editor.raise_()
    settle()
    if editor.width() <= narrow:
        return False
    # Dragged as narrow as it goes, the editor still shows its three buttons whole and is wider than the Channel Box.
    window.resizeDocks([editor], [100], Qt.Horizontal)
    settle()
    least = editor.minimumWidth()
    buttons = editor.findChildren(QPushButton, "aeBottomButton")
    if editor.width() != least or len(buttons) != 3 or any(b.width() < b.sizeHint().width() for b in buttons):
        return False

    channel.show()
    channel.raise_()
    settle()
    if channel.width() != narrow:
        return False

    # Dragged as wide as it goes, the Channel Box stays narrower.
    window.resizeDocks([channel], [900], Qt.Horizontal)
    settle()
    if channel.width() >= least:
        return False
    window.resizeDocks([channel], [narrow], Qt.Horizontal)
    settle()

    # Restore a width less than one vertical tab bar above the group minimum.
    target = least + 10
    settings = QSettings()
    key = "docks/side/attrDock"
    settings.setValue(key, target)
    for _ in range(3):
        editor.show()
        editor.raise_()
        settle()
        if editor.width() != target or int(settings.value(key)) != target:
            return False
        channel.show()
        channel.raise_()
        settle()
        if channel.width() != narrow:
            return False

    window.showNormal()
    window.resize(window.minimumSizeHint().width() + 40, window.height())
    settle()
    settings.setValue(key, 900)
    editor.show()
    editor.raise_()
    settle()
    if editor.width() >= 900 or int(settings.value(key)) != 900:
        return False

    # One of the two at a time, whichever was shown last.
    for shown, other in ((channel, editor), (editor, channel)):
        shown.show()
        settle()
        if shown.isHidden() or not other.isHidden():
            return False
        if (channel.width() >= least) if shown is channel else (editor.width() < least):
            return False
    # Afloat, both can be open.
    editor.setFloating(True)
    channel.show()
    settle()
    return not channel.isHidden() and not editor.isHidden()


def run():
    status = 1
    try:
        status = 0 if check_right_dock() else 1
    finally:
        QApplication.exit(status)


QTimer.singleShot(1000, run)
