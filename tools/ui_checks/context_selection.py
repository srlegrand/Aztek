#!/usr/bin/env python3
"""Check that the Outliner and the Context View show one selection, both ways, under Xvfb.
Usage: context_selection.py build/Aztek/AppRun."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
scene = Path(__file__).resolve().parents[2] / "examples/mantis/scene/two_boxes_of_one_name.ma"
with tempfile.TemporaryDirectory(prefix="aztek_context_selection_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import time
from pathlib import Path
from PySide6.QtCore import QEvent, QPoint, QPointF, Qt
from PySide6.QtGui import QImage, QMouseEvent
from PySide6.QtWidgets import QApplication, QTreeWidget, QTreeWidgetItemIterator, QWidget
from maya import cmds

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


cmds.file(os.environ["AZTEK_CONTEXT_SCENE"], o=True, f=True)
cmds.contextView(context="scene")
settle(1.0)
# The ones on screen: a workspace keeps other panels of the same kind hidden.
trees = [t for t in window.findChildren(QTreeWidget, "outliner") if t.isVisible()]
canvases = [c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible()]
seen = [len(trees), len(canvases), [(t.isVisible(), t.topLevelItemCount()) for t in window.findChildren(QTreeWidget, "outliner")]]
# The Outliner's list, not the empty second pane under it.
tree = max(trees, key=lambda t: t.topLevelItemCount()) if trees else None
canvas = canvases[0] if canvases else None


def rows():
    out = {}
    it = QTreeWidgetItemIterator(tree)
    while it.value():
        out[it.value().data(0, Qt.UserRole)] = it.value()
        it += 1
    return out


def pick_in_outliner(path):
    tree.clearSelection()
    settle(0.2)
    found = rows()
    assert path in found, "no row %s in the Outliner: %s" % (path, (sorted(str(k) for k in found), seen))
    item = found[path]
    up = item.parent()
    while up:
        up.setExpanded(True)
        up = up.parent()
    item.setSelected(True)
    settle()


def outliner_selected():
    return sorted(i.data(0, Qt.UserRole) for i in tree.selectedItems())


def picked():
    # The scene's selection as the Outliner names its rows: the shortest name that says which node.
    return sorted(cmds.ls(sl=True) or [])


def picture():
    return canvas.grab().toImage()


def pixels(image):
    # Rows of (r, g, b) bytes: far quicker to read than a call per pixel.
    image = image.convertToFormat(QImage.Format_RGB888)
    data = bytes(image.constBits())
    line = image.bytesPerLine()
    return [data[y * line:y * line + image.width() * 3] for y in range(image.height())]


def count(image, rgb):
    want = bytes(rgb)
    n = 0
    for row in pixels(image):
        at = row.find(want)
        while at >= 0:
            if at % 3 == 0:
                n += 1
            at = row.find(want, at + 1)
    return n


def meshes(image):
    # The middles of the mesh nodes, left to right: columns of their green, cut where a gap shows.
    want = bytes((72, 112, 78))
    columns = {}
    for y, row in enumerate(pixels(image)):
        at = row.find(want)
        while at >= 0:
            if at % 3 == 0:
                columns.setdefault(at // 3, []).append(y)
            at = row.find(want, at + 1)
    found, run = [], []
    for x in sorted(columns):
        if run and x > run[-1] + 8:
            found.append(run)
            run = []
        run.append(x)
    if run:
        found.append(run)
    ratio = image.width() / max(1, canvas.width())
    out = []
    for run in found:
        ys = [y for x in run for y in columns[x]]
        out.append(QPoint(int((run[0] + run[-1]) / 2 / ratio), int((min(ys) + max(ys)) / 2 / ratio)))
    return out


def click(at, shift=False):
    mods = Qt.ShiftModifier if shift else Qt.NoModifier
    where = QPointF(at)
    for kind, buttons in ((QEvent.MouseButtonPress, Qt.LeftButton), (QEvent.MouseButtonRelease, Qt.NoButton)):
        QApplication.sendEvent(canvas, QMouseEvent(kind, where, canvas.mapToGlobal(where), Qt.LeftButton, buttons, mods))
    settle()


white = (255, 255, 255)
check = {}


def note(what):
    if os.environ.get("AZTEK_CONTEXT_TRACE"):
        with open(os.environ["AZTEK_CONTEXT_TRACE"], "a") as f:
            f.write(what + "\\n")


def run():
    assert tree and canvas, "an Outliner and a Context View on screen: %r" % seen

    # The Outliner to the Context View. One of two boxes of one name: its group at the top carries the ring and no node is lit.
    pick_in_outliner("left|box")
    check["selected"] = cmds.ls(sl=True, long=True)
    note("selected")
    check["top_lit"] = count(picture(), white) > 0
    note("top_lit")
    # Inside its group the box is lit; inside the other group, the box of the same name is not.
    cmds.contextView(context="scene", root="left")
    settle()
    check["left_lit"] = count(picture(), white) > 0
    note("left_lit")
    cmds.contextView(context="scene", root="right")
    settle()
    check["right_lit"] = count(picture(), white) > 0
    note("right_lit")

    # The Context View to the Outliner: a click on a node selects it and the Outliner's row follows.
    spots = meshes(picture())
    check["nodes_in_right"] = len(spots)
    note("nodes_in_right")
    click(spots[0])
    check["click"] = [picked(), outliner_selected(), count(picture(), white) > 0]
    note("click")
    # Shift click on the other: both, in the scene and in the Outliner.
    click(spots[1], shift=True)
    check["shift_adds"] = [picked(), outliner_selected()]
    note("shift_adds")
    # Shift click on the first again: it leaves the selection.
    click(spots[0], shift=True)
    check["shift_removes"] = [picked(), outliner_selected()]
    note("shift_removes")
    # A click on nothing clears it, here and there.
    click(QPoint(4, 4))
    check["cleared"] = [picked(), outliner_selected(), count(picture(), white) > 0]
    note("cleared")


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_CONTEXT_PROBE"]).write_text(json.dumps(check))
# Selecting marks the scene changed: a new scene, so closing asks nothing.
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"),
               AZTEK_APP_DIR=str(work / "aztek"), AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_SCENE=str(scene))
    subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=120)
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]
    assert got["selected"] == ["|left|box"], got
    assert got["top_lit"] is False, "a group around the selection is ringed, not lit: %r" % got
    assert got["left_lit"] is True, got
    assert got["right_lit"] is False, "the other box of the same name is not selected: %r" % got
    assert got["nodes_in_right"] == 2, got
    one, rows, lit = got["click"]
    assert one in (["right|box"], ["marble"]) and rows == one and lit is True, got
    both, rows = got["shift_adds"]
    assert both == ["marble", "right|box"] and rows == both, got
    other, rows = got["shift_removes"]
    assert len(other) == 1 and other != one and rows == other, got
    assert got["cleared"] == [[], [], False], got
print("Context View and Outliner selection passed.")
