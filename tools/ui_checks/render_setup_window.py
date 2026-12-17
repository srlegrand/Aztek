#!/usr/bin/env python3
"""Check the Render Setup window in the running application under Xvfb (Lighting 6.1d3b3), driven with xdotool: with the
unit scene `a_render_setup_of_two_layers` open, Windows > Rendering Editors > Render Setup (`RenderSetupWindow`) shows
the scene and the setup's layers, collections and overrides in their order. Clicks make a layer visible, select a
collection (the scene's selection follows) and fill the property editor; typing changes its selector's pattern and an
override's value; the context menu makes a collection and an absolute override; the toolbar makes a layer; Delete takes
it away; a rename by F2; undo takes each back. The Outliner's Find in Render Layers selects and marks the collections.
A relative override's multiply is typed in and undone. The wrong way: the window opened twice, an override of an attribute nothing picked has, Delete with nothing selected,
a new empty scene with the window open, the window closed and opened again; Aztek is still there after each.
Usage: xvfb-run -a -s "-screen 0 1920x1080x24" render_setup_window.py build/Aztek/AppRun [folder for pictures].
With a folder, the screen with the main window and the Render Setup window is saved there as
`render_setup_window.png`, and the window alone as `render_setup_window_alone.png`."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
units = Path(__file__).resolve().parents[2] / "tests/unit_scenes"
with tempfile.TemporaryDirectory(prefix="aztek_render_setup_window_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QTimer, Qt
from PySide6.QtGui import QBrush
from PySide6.QtWidgets import (QApplication, QWidget, QTreeWidget, QLineEdit, QInputDialog,
                               QDoubleSpinBox, QToolBar, QMenu)
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
units = Path(os.environ["AZTEK_CONTEXT_UNITS"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
SCENE = str(units / "lighting/a_render_setup_of_two_layers.ma")


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def setup_window():
    found = [w for w in QApplication.topLevelWidgets() if w.objectName() == "renderSetupWindow" and w.isVisible()]
    return found[0] if found else None


def tree():
    return setup_window().findChild(QTreeWidget, "renderSetupTree")


def walk():
    # Through the model's indexes, not QTreeWidgetItem wrappers: the window rebuilds its rows whenever the scene moves,
    # and a wrapper of a row it has deleted is either refused or, freed later, crashes.
    out = []
    m = tree().model()
    stack = [(m.index(r, 0), 0) for r in reversed(range(m.rowCount()))]
    while stack:
        i, depth = stack.pop()
        out.append((depth, i))
        stack.extend((m.index(r, 0, i), depth + 1) for r in reversed(range(m.rowCount(i))))
    return out


def rows():
    return ["  " * d + i.data() for d, i in walk()]


def item(name):
    for _, i in walk():
        if i.data() == name:
            return i
    raise RuntimeError("no row " + name + " in " + repr(rows()))


def cell(name, column):
    i = item(name)
    return i.sibling(i.row(), column)


def click_at(widget, point, button=1, double=False):
    g = widget.mapToGlobal(point)
    xdotool("mousemove", g.x(), g.y())
    settle(0.2)
    xdotool("click", "--repeat", 2 if double else 1, button)
    settle(0.8)


def click_row(name, column=0, button=1):
    t = tree()
    t.scrollTo(item(name))
    settle(0.2)
    # Found again: the window rebuilds its rows when the scene moves, and the one found before may be gone.
    r = t.visualRect(item(name))
    x = t.header().sectionViewportPosition(column)
    if column == 0:
        x += 60
    else:
        # The tick box sits at the start of its cell.
        x += 12
    from PySide6.QtCore import QPoint
    click_at(t.viewport(), QPoint(x, r.center().y()), button)


def menu_pick(label):
    # Where to click is worked out and every wrapper of the menu and its actions let go before the click: the menu is
    # deleted by the application when the choice is made, and a wrapper outliving it can crash on its way out.
    m = QApplication.activePopupWidget()
    if not isinstance(m, QMenu):
        raise RuntimeError("no menu open for " + label)
    found = [m.actionGeometry(a).center() for a in m.actions() if a.text() == label]
    names = [a.text() for a in m.actions()]
    if not found:
        raise RuntimeError("no " + label + " in " + repr(names))
    g = m.mapToGlobal(found[0])
    del m, found
    xdotool("mousemove", g.x(), g.y())
    settle(0.2)
    xdotool("click", 1)
    settle(0.8)


def menu_on(name, label):
    # The menu runs its own loop until a choice is made, so the choice is set up before the click opens it.
    def pick():
        if isinstance(QApplication.activePopupWidget(), QMenu):
            menu_pick(label)
        else:
            QTimer.singleShot(200, pick)
    QTimer.singleShot(600, pick)
    click_row(name, 0, 3)
    settle(0.5)


def props():
    return setup_window().findChild(QWidget, "renderSetupProperties")


def type_into(edit, text):
    edit.setFocus()
    settle(0.2)
    click_at(edit, edit.rect().center())
    xdotool("key", "ctrl+a")
    xdotool("type", "--delay", 30, text)
    xdotool("key", "Return")
    settle(0.8)


def answer_dialog(text, after_ms=900):
    tries = [0]

    def fill():
        dialogs = [w for w in QApplication.topLevelWidgets() if isinstance(w, QInputDialog) and w.isVisible()]
        if dialogs:
            dialogs[0].setTextValue(text)
            dialogs[0].accept()
            return
        tries[0] += 1
        if tries[0] < 50:
            QTimer.singleShot(200, fill)
    QTimer.singleShot(after_ms, fill)


def current_layer():
    return cmds.editRenderLayerGlobals(query=True, currentRenderLayer=True)


def alive():
    return cmds.about(version=True) is not None


check = {"wrong": {}}


def run():
    cmds.file(SCENE, o=True, f=True)
    settle(1.0)
    mel.eval("RenderSetupWindow")
    settle(1.0)
    w = setup_window()
    xdotool("windowmove", int(w.winId()), 760, 140)
    xdotool("windowsize", int(w.winId()), 1100, 640)
    settle(1.0)
    check["rows"] = rows()
    # A layer made visible by its tick.
    click_row("beauty", 1)
    check["visible_after_tick"] = current_layer()
    check["beauty_bold"] = item("beauty").data(Qt.FontRole).bold()
    # A collection selected by a click: the scene's selection follows, the property editor shows its selector.
    click_row("props")
    check["selected"] = cmds.ls(selection=True)
    edits = [e for e in props().findChildren(QLineEdit) if e.isVisible()]
    check["prop_texts"] = [e.text() for e in edits]
    include = [e for e in edits if e.text() == "ball, box"][0]
    type_into(include, "ball")
    check["pattern"] = cmds.getAttr("propsSelector.pattern")
    check["props_holds"] = cell("props", 3).data()
    cmds.undo()
    settle(0.8)
    check["pattern_undone"] = cmds.getAttr("propsSelector.pattern")
    # An override's value typed in.
    click_row("intensity")
    spin = [s for s in props().findChildren(QDoubleSpinBox) if s.isVisible()][0]
    type_into(spin.lineEdit(), "7.25")
    check["intensity"] = cmds.getAttr("intensity.attrValue")
    check["key_intensity"] = cmds.getAttr("keyShape.intensity")
    # The context menu: a collection under beauty.
    menu_on("beauty", "Create Collection")
    settle(0.5)
    check["after_collection"] = rows()
    # An absolute override on the new collection, through the dialog: an attribute nothing it picks has.
    answer_dialog("noSuchAttribute", 2500)
    menu_on("collection1", "Create Absolute Override...")
    settle(1.0)
    check["wrong"]["override_of_nothing"] = [rows() == check["after_collection"], alive()]
    # And one that is there: props picks the ball and box transforms, their visibility.
    answer_dialog("visibility", 2500)
    menu_on("props", "Create Absolute Override...")
    settle(1.0)
    check["after_override"] = rows()
    # The toolbar's Create Render Layer, then Delete on it, then undo.
    bar = setup_window().findChild(QToolBar)
    button = bar.widgetForAction([a for a in bar.actions() if a.text() == "Create Render Layer"][0])
    click_at(button, button.rect().center())
    check["after_layer"] = mel.eval("renderSetup -query -renderLayers")
    click_row("layer1")
    xdotool("key", "Delete")
    settle(1.0)
    check["after_delete"] = mel.eval("renderSetup -query -renderLayers")
    cmds.undo()
    settle(1.0)
    check["delete_undone"] = mel.eval("renderSetup -query -renderLayers")
    # A rename with F2.
    click_row("collection1")
    xdotool("key", "F2")
    settle(0.4)
    xdotool("key", "ctrl+a")
    xdotool("type", "--delay", 30, "extras")
    xdotool("key", "Return")
    settle(1.0)
    check["renamed"] = cmds.objExists("extras") and not cmds.objExists("collection1")
    # Back to the scene by the Scene row's tick.
    click_row("Scene", 1)
    check["visible_scene"] = current_layer()
    # The Outliner's Find in Render Layers: the collections that pick the ball are selected and marked.
    cmds.select("ball", replace=True)
    mel.eval("source OutlinerEdMenu")
    mel.eval('findInRenderLayers({"beauty"})')
    settle(1.0)
    check["found_selected"] = sorted(cmds.ls(selection=True))
    check["marked"] = sorted(n for n in ["props", "propShapes", "keys", "extras"] if (item(n).data(Qt.BackgroundRole) or QBrush()).color().red() > 100)
    if keep:
        # A collection under props, so props shows its mark beside the selected row.
        click_row("propShapes")
        settle(1.0)
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / "render_setup_window.png"))
        setup_window().grab().save(str(Path(keep) / "render_setup_window_alone.png"))
    # The wrong ways.
    cmds.select(clear=True)
    settle(0.5)
    tree().clearSelection()
    settle(0.3)
    tree().setFocus()
    xdotool("key", "Delete")
    settle(0.5)
    check["wrong"]["delete_nothing"] = [mel.eval("renderSetup -query -renderLayers"), alive()]
    mel.eval("RenderSetupWindow")
    mel.eval("RenderSetupWindow")
    settle(0.5)
    check["wrong"]["twice"] = len([x for x in QApplication.topLevelWidgets() if x.objectName() == "renderSetupWindow"])
    cmds.file(new=True, force=True)
    settle(1.0)
    check["wrong"]["empty_scene"] = rows()
    setup_window().close()
    settle(0.5)
    cmds.file(SCENE, o=True, f=True)
    settle(0.5)
    mel.eval("RenderSetupWindow")
    settle(1.0)
    check["wrong"]["reopened"] = rows()
    # A relative override: its multiply typed in, and undone.
    cmds.file(str(units / "lighting/a_render_setup_that_dims_and_tints.ma"), o=True, f=True)
    settle(1.0)
    click_row("intensity1")
    check["relative_holds"] = cell("intensity1", 3).data()
    spins = [s for s in props().findChildren(QDoubleSpinBox) if s.isVisible()]
    check["relative_fields"] = len(spins)
    type_into(spins[0].lineEdit(), "0.25")
    del spins
    check["relative_multiply"] = cmds.getAttr("intensity1.multiply")
    cmds.undo()
    settle(0.8)
    check["relative_undone"] = cmds.getAttr("intensity1.multiply")
    # One made from the menu: multiplying by 1 and adding 0 until set.
    answer_dialog("intensity", 2500)
    menu_on("fillLight", "Create Relative Override...")
    settle(1.0)
    made = [n for n in cmds.ls(type="relOverride") if n not in ("intensity", "intensity1", "color")]
    check["relative_made"] = [made, [cmds.getAttr(n + ".multiply") for n in made]]
    check["alive"] = alive()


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
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_UNITS=str(units), AZTEK_ECHO="1")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, timeout=600, stderr=subprocess.PIPE, text=True)
    assert done.returncode == 0, "Aztek ended with %d; its last lines:\n%s" % (done.returncode, "\n".join(done.stderr.splitlines()[-40:]))
    got = json.loads(result.read_text())
    print(json.dumps(got, indent=1))
    assert "failed" not in got, got["failed"]
    assert got["rows"] == ["Scene", "beauty", "  props", "    propShapes", "      castsShadows", "  keys", "    intensity",
                           "shadow", "  RenderSettingsCollection", "    width", "  catcher", "  off"], "rows: %r" % got
    assert got["visible_after_tick"] == "rs_beauty" and got["beauty_bold"], "visible: %r" % got
    assert got["selected"] == ["props"], "selected: %r" % got
    assert "ball, box" in got["prop_texts"], "property editor: %r" % got
    assert got["pattern"] == "ball" and got["props_holds"] == "picks 1", "pattern: %r" % got
    assert got["pattern_undone"] == "ball, box", "undo: %r" % got
    assert abs(got["intensity"] - 7.25) < 1e-6 and abs(got["key_intensity"] - 7.25) < 1e-6, "override value: %r" % got
    assert "  collection1" in got["after_collection"], "new collection: %r" % got
    assert got["wrong"]["override_of_nothing"] == [True, True], "override of nothing: %r" % got
    assert "    visibility" in got["after_override"], "new override: %r" % got
    assert got["after_layer"] == ["beauty", "shadow", "layer1"], "new layer: %r" % got
    assert got["after_delete"] == ["beauty", "shadow"] and got["delete_undone"] == ["beauty", "shadow", "layer1"], "delete: %r" % got
    assert got["renamed"], "rename: %r" % got
    assert got["visible_scene"] == "defaultRenderLayer", "scene: %r" % got
    assert got["found_selected"] == ["beauty", "props"], "find in render layers: %r" % got
    # propShapes picks the ball's shape, which is under the ball, not above it.
    assert got["marked"] == ["props"], "marked: %r" % got
    assert got["wrong"]["delete_nothing"][0] == ["beauty", "shadow", "layer1"] and got["wrong"]["delete_nothing"][1], "delete nothing: %r" % got
    assert got["wrong"]["twice"] == 1, "one window: %r" % got
    assert got["wrong"]["empty_scene"] == ["Scene"], "empty scene: %r" % got
    assert got["wrong"]["reopened"][:2] == ["Scene", "beauty"] and got["alive"], "reopened: %r" % got
    assert got["relative_holds"] == "intensity × 0.5 + 0.05" and got["relative_fields"] == 2, "relative override: %r" % got
    assert len(got["relative_made"][0]) == 1 and got["relative_made"][1] == [1.0], "relative override made: %r" % got
    assert abs(got["relative_multiply"] - 0.25) < 1e-6 and abs(got["relative_undone"] - 0.5) < 1e-6, "multiply: %r" % got
    errors = [l for l in done.stderr.splitlines() if (l.startswith("// Error") or l.startswith("# Error")) and "noSuchAttribute" not in l]
    assert not errors, "error lines: %s" % errors
print("The Render Setup window in the application passed.")
