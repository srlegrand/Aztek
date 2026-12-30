#!/usr/bin/env python3
"""Show Manipulator Tool pane, discrete-step snapping and theme propagation check (issue #2176).

Usage: show_manipulator_step_snap.py build/aztek [shots dir]

Opens the Show Manipulator Tool pane in Tool Settings, checks its Move/Rotate/Scale discrete-step controls,
the greyed-out missing controls and their tooltips, drives the J discrete-step runtime commands on a UV projection
widget, and switches Classic, Macintosh, Brinsmead and Kovacs to verify the pane's palette, fonts, frames, labels,
checkboxes, fields and tooltips follow the theme at startup and on runtime switches.
"""
import os
import subprocess
import sys
import tempfile

BIN = os.path.abspath(sys.argv[1])
SHOTS = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 and sys.argv[2] else None
if SHOTS:
    os.makedirs(SHOTS, exist_ok=True)

work = tempfile.mkdtemp(prefix="aztek_show_manip_step_")
result = os.path.join(work, "result.txt")
driver = os.path.join(work, "driver.py")
mel = os.path.join(work, "driver.mel")

DRIVER = r'''
import os, json, traceback, math
from PySide6 import QtCore, QtGui, QtWidgets
from PySide6.QtTest import QTest
import aztek.cmds as cmds
import aztek.mel as mel
import _aztek

RESULT = os.environ["SHOW_MANIP_RESULT"]
SHOTS = os.environ.get("SHOW_MANIP_SHOTS", "")
failures = []
def log(s):
    with open(RESULT, "a") as f:
        f.write(str(s) + "\n")
def check(what, ok, detail=""):
    log(("ok   " if ok else "FAIL ") + what + ((" " + str(detail)) if detail != "" else ""))
    if not ok:
        failures.append(what)
    return ok
def app():
    return QtWidgets.QApplication.instance()
def wait(ms=160):
    QTest.qWait(ms)
def view():
    return next(w for w in app().allWidgets() if w.isVisible() and w.inherits("az::ViewportWidget"))
def info():
    v = view()
    return json.loads(_aztek.node_manip_widget(int(v.property("viewId"))))
def handle(data, role):
    for h in data.get("handles", []):
        if h.get("role") == role:
            return h
    return None
def mouse(kind, pos, button=QtCore.Qt.LeftButton):
    v = view()
    local = QtCore.QPointF(float(pos[0]), float(pos[1]))
    glob = QtCore.QPointF(v.mapToGlobal(local.toPoint()))
    if kind == 0:
        ev = QtGui.QMouseEvent(QtCore.QEvent.MouseButtonPress, local, glob, button, button, QtCore.Qt.NoModifier)
    elif kind == 1:
        ev = QtGui.QMouseEvent(QtCore.QEvent.MouseMove, local, glob, QtCore.Qt.NoButton, QtCore.Qt.LeftButton, QtCore.Qt.NoModifier)
    else:
        ev = QtGui.QMouseEvent(QtCore.QEvent.MouseButtonRelease, local, glob, button, QtCore.Qt.NoButton, QtCore.Qt.NoModifier)
    QtWidgets.QApplication.sendEvent(v, ev)
    wait(40)
def drag_role(role, by, steps=4):
    h = handle(info(), role)
    if h is None:
        check("handle " + role + " exists for drag", False)
        return
    p = h["screenLogical"]
    mouse(0, p)
    for k in range(1, steps + 1):
        mouse(1, [p[0] + by[0] * k / steps, p[1] + by[1] * k / steps])
    mouse(2, [p[0] + by[0], p[1] + by[1]])
    wait(150)
def multiple_of(v, start, step, tol=1e-4):
    return abs((v - start) / step - round((v - start) / step)) < tol
def rgb(qc):
    return (qc.red(), qc.green(), qc.blue())
def widget(pane, cls, name):
    for w in pane.findChildren(cls, name):
        if w.isVisible():
            return w
    return None
def ctx_q(flag, ctx="ShowManips"):
    return mel.eval('showManipCtx -query -%s %s' % (flag, ctx))
def shot(name):
    if not SHOTS:
        return
    w = app().activeWindow() or app().topLevelWidgets()[0]
    w.grab().save(os.path.join(SHOTS, name + ".png"))

def main():
    try:
        cmds.file(new=True, force=True)
        cmds.polyCube(name="projCube")
        cmds.select("projCube.f[*]", replace=True)
        mel.eval("polyProjection -type planar -md y projCube.f[*];")
        cmds.select("projCube", replace=True)
        wait(200)
        mel.eval("ShowManipulators;")
        dock = next((w for w in app().allWidgets() if isinstance(w, QtWidgets.QDockWidget) and w.objectName() == "toolDock"), None)
        check("Tool Settings dock present", dock is not None)
        if dock is not None:
            dock.show()
            getattr(dock, "raise")()
        wait(300)
        pane = widget(dock, QtWidgets.QWidget, "showManipToolPane") if dock else None
        check("Show Manipulator Tool pane in Tool Settings", pane is not None)
        if pane is None:
            log("DONE FAIL")
            os._exit(1)
        title = [w.text() for w in dock.findChildren(QtWidgets.QLabel, "toolTitle") if w.isVisible()]
        check("pane title is Show Manipulator Tool", title == ["Show Manipulator Tool"], title)

        # The reference software's three discrete-step frames and their controls.
        heads = [b.text() for b in pane.findChildren(QtWidgets.QToolButton) if b.objectName() == "foldHead"]
        for name in ("Move Settings", "Rotate Settings", "Scale Settings", "General"):
            check("fold " + name, name in heads, heads)
        defaults = [("Move", 1.0), ("Rotate", 10.0), ("Scale", 1.0)]
        rows = []
        for name, default in defaults:
            disc = widget(pane, QtWidgets.QCheckBox, "showManip" + name + "Discrete")
            rel = widget(pane, QtWidgets.QCheckBox, "showManip" + name + "Relative")
            step = widget(pane, QtWidgets.QDoubleSpinBox, "showManip" + name + "Step")
            check(name + " Discrete checkbox", disc is not None and disc.text() == "Discrete " + name)
            check(name + " Relative checkbox", rel is not None and rel.text() == "Relative")
            check(name + " Step Size field", step is not None and abs(step.value() - default) < 1e-6,
                  step.value() if step else None)
            check(name + " controls start disabled until Discrete is on",
                  rel is not None and step is not None and not rel.isEnabled() and not step.isEnabled())
            rows.append((name, disc, rel, step))
        labels = [l.text() for l in pane.findChildren(QtWidgets.QLabel) if l.isVisible()]
        check("three Step Size labels", labels.count("Step Size:") == 3, labels.count("Step Size:"))

        # Missing reference software controls: greyed out with the exact tooltip.
        missing = [w for w in pane.findChildren(QtWidgets.QAbstractButton)
                   if w.objectName() in ("showManipLockSelection", "showManipOptions") or w.text() in ("Reset", "Help")]
        check("missing controls are present", len(missing) >= 4, [w.objectName() or w.text() for w in missing])
        for w in missing:
            check("greyed out with tooltip: " + (w.objectName() or w.text()),
                  not w.isEnabled() and w.toolTip() == "Not implemented yet", w.toolTip())

        # Theme propagation at startup and on runtime switches.
        box = next((w for w in app().allWidgets() if w.objectName() == "themeBox"), None)
        check("theme selector present", box is not None)
        snapshots = {}
        first_classic = None
        if box is not None:
            for theme_id, theme in (("classic", "Classic"), ("macos", "Macintosh"), ("obsidian", "Brinsmead"),
                                    ("midnight", "Kovacs"), ("classic", "Classic")):
                idx = box.findData(theme_id)
                if idx < 0:
                    check("theme " + theme + " available", False)
                    continue
                box.setCurrentIndex(idx)
                box.activated.emit(idx)
                wait(350)
                app().processEvents()
                disc, rel, step = rows[0][1], rows[0][2], rows[0][3]
                head = widget(pane, QtWidgets.QToolButton, "foldHead")
                bg = app().palette().color(QtGui.QPalette.Window)
                snap = {
                    "window": rgb(bg),
                    "fold": rgb(head.palette().color(QtGui.QPalette.ButtonText)) if head else None,
                    "check": rgb(disc.palette().color(QtGui.QPalette.WindowText)),
                    "field": rgb(step.palette().color(QtGui.QPalette.Base)),
                    "fieldText": rgb(step.palette().color(QtGui.QPalette.Text)),
                    "font": (disc.font().family(), disc.font().pointSizeF()),
                    "foldStyle": head.styleSheet() if head else "",
                    "appStyle": app().styleSheet()[:80],
                }
                snapshots[theme] = snap
                if first_classic is None and theme == "Classic":
                    first_classic = dict(snap)
                check(theme + ": fold head and fields visible", head is not None and step is not None)
                check(theme + ": checkbox and field text readable",
                      snap["check"] != snap["field"] or snap["fieldText"] != snap["field"], snap)
                check(theme + ": missing controls still greyed out with tooltip",
                      all(not w.isEnabled() and w.toolTip() == "Not implemented yet" for w in missing))
                if theme == "Classic":
                    shot("2176-show-manip-classic")
                elif theme == "Kovacs":
                    shot("2176-show-manip-kovacs")
            if "Classic" in snapshots and "Macintosh" in snapshots:
                a, b = snapshots["Classic"], snapshots["Macintosh"]
                check("theme switch changes palette or frame styling",
                      a["window"] != b["window"] or a["field"] != b["field"] or a["fold"] != b["fold"] or a["appStyle"] != b["appStyle"],
                      (a, b))
            check("returning to Classic restores the palette", snapshots.get("Classic") == first_classic)

        # The controls drive showManipCtx and the views' step settings.
        name, disc, rel, step = rows[0]
        disc.setChecked(True)
        wait(180)
        check("Discrete Move writes incSnap", 1 in (ctx_q("incSnap") or []), ctx_q("incSnap"))
        check("Relative and Step Size enable with Discrete Move", rel.isEnabled() and step.isEnabled())
        step.setValue(2.5)
        wait(180)
        val = ctx_q("incSnapValue")
        check("Step Size writes incSnapValue", isinstance(val, (list, tuple)) and abs(val[0] - 2.5) < 1e-6, val)
        rel.setChecked(False)
        wait(180)
        check("Relative writes incSnapRelative", 1 not in (ctx_q("incSnapRelative") or []), ctx_q("incSnapRelative"))
        rel.setChecked(True)
        step.setValue(1.0)
        wait(180)
        disc.setChecked(False)
        wait(180)
        check("turning Discrete Move off clears incSnap", 1 not in (ctx_q("incSnap") or []), ctx_q("incSnap"))
        check("controls disable again", not rel.isEnabled() and not step.isEnabled())

        # J held (the DiscreteRotatePress/Release runtime commands bound to J) snaps the projection handles.
        cx0 = cmds.getAttr("polyPlanarProj1.projectionCenterX")
        drag_role("move_x", (59, 0))
        cx1 = cmds.getAttr("polyPlanarProj1.projectionCenterX")
        check("free drag before J does not snap", abs(cx1 - cx0) > 1e-4 and not multiple_of(cx1, cx0, 1.0), (cx0, cx1))
        mel.eval("DiscreteRotatePress;")
        wait(120)
        cx2 = cmds.getAttr("polyPlanarProj1.projectionCenterX")
        drag_role("move_x", (63, 0))
        cx3 = cmds.getAttr("polyPlanarProj1.projectionCenterX")
        check("J held snaps the projection move handle in 1 unit steps",
              abs(cx3 - cx2) > 1e-4 and multiple_of(cx3, cx2, 1.0), (cx2, cx3))
        mel.eval("DiscreteRotateRelease;")
        wait(120)
        cx4 = cmds.getAttr("polyPlanarProj1.projectionCenterX")
        drag_role("move_x", (37, 0))
        cx5 = cmds.getAttr("polyPlanarProj1.projectionCenterX")
        check("J released frees the handle again",
              abs(cx5 - cx4) > 1e-4 and not multiple_of(cx5, cx4, 1.0), (cx4, cx5))

        # Discrete Move checkbox alone (no J) steps the same handle.
        disc.setChecked(True)
        step.setValue(2.0)
        wait(180)
        cx6 = cmds.getAttr("polyPlanarProj1.projectionCenterX")
        drag_role("move_x", (61, 0))
        cx7 = cmds.getAttr("polyPlanarProj1.projectionCenterX")
        check("Discrete Move checkbox steps the projection move handle",
              rel.isChecked() and abs(cx7 - cx6) > 1e-4 and multiple_of(cx7, cx6, 2.0), (cx6, cx7))
        disc.setChecked(False)
        wait(120)

        check("no check failures", not failures, failures)
    except Exception:
        log("FAIL exception\n" + traceback.format_exc())
        failures.append("exception")
    log("DONE PASS" if not failures else "DONE FAIL")
    os._exit(0)

QtCore.QTimer.singleShot(900, main)
'''

open(driver, "w").write(DRIVER)
open(mel, "w").write('''python("exec(open('%s').read())");
''' % driver.replace("\\", "/"))
env = dict(os.environ, SHOW_MANIP_RESULT=result)
if SHOTS:
    env["SHOW_MANIP_SHOTS"] = SHOTS
env["XDG_CONFIG_HOME"] = os.path.join(work, "config")
env["XDG_DATA_HOME"] = os.path.join(work, "data")
log_path = os.path.join(work, "app.log")
with open(log_path, "w") as log:
    try:
        subprocess.run([BIN, "--script", mel], env=env, stdout=log, stderr=log, timeout=180, check=False)
    except subprocess.TimeoutExpired:
        pass
try:
    lines = open(result).read().splitlines()
except OSError:
    lines = []
ok = bool(lines) and lines[-1] == "DONE PASS" and "FAIL" not in "\n".join(lines)
print("\n".join(lines) if lines else open(log_path).read()[-4000:])
print("show_manipulator_step_snap: " + ("PASS" if ok else "FAIL") + " (" + work + ")")
sys.exit(0 if ok else 1)
