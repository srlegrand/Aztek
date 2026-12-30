#!/usr/bin/env python3
"""Time Slider and Range Slider check (issue #2175), driven through the built app's embedded Qt.

Usage: time_range_sliders.py build/aztek

Exercises the Classic layout, transport controls, scrubbing, range dragging, right-click menus (including disabled
entries with "Not implemented yet"), Time Display, theme propagation for Classic, custom and system-font preferences.
Runs with QT_QPA_PLATFORM=offscreen when no window manager is available. Exits 0 when every check passes.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

BIN = os.path.abspath(sys.argv[1])
work = Path(tempfile.mkdtemp(prefix="aztek_time_sliders_"))
prefs = work / "prefs"
config = work / "config/aztek/Aztek.conf"
config.parent.mkdir(parents=True)
config.write_text("[prefs]\ntheme=classic\nfontSize=12\nplaybackLoop=Once\nplaybackSpeed=Play every frame\nrangePlaybackFields=true\nkeyTicks=Selected\n")
themes_dir = prefs / "themes"
themes_dir.mkdir(parents=True)
custom = {
    "id": "user-slider-check",
    "name": "Slider Check",
    "colours": {
        "window": "#243648", "chrome": "#1c2b38", "base": "#101e2c", "alt": "#23384c",
        "menu": "#2c4054", "button": "#3a5268", "hover": "#4a6379", "hi": "#ff2299",
        "hitext": "#ffffff", "text": "#d8e8f5", "bright": "#ffffff", "dim": "#9ab2c6",
        "disabled": "#62788c", "border": "#07121d", "handle": "#4a6379",
        "light": "#688096", "shadow": "#0a1622",
    },
    "font": ["DejaVu Serif"],
    "pointSize": 11,
    "menuItalic": False,
    "menuBold": False,
    "fill": "flat",
    "bevel": "single",
    "radius": 7,
    "border": 2,
    "tabs": "boxed",
    "arrows": "triangle",
    "scrollbar": "standard",
    "padding": 5,
    "buttons": "soft",
    "frames": "line",
    "titles": "auto",
}
(themes_dir / "user-slider-check.json").write_text(json.dumps(custom))
result = work / "result.json"
driver = work / "driver.py"
mel = work / "driver.mel"

driver.write_text(r'''
import json
import os
import traceback
from PySide6 import QtCore, QtGui, QtWidgets
from PySide6.QtGui import QAction
from PySide6.QtTest import QTest
import aztek.mel as mel

RESULT = os.environ["AZTEK_SLIDER_RESULT"]
open(RESULT, "w").close()
app = QtWidgets.QApplication.instance()
failures = []
report = {}
menus = []
keep = []

def check(name, ok, detail=""):
    if not ok:
        failures.append(name + ((" " + str(detail)) if detail else ""))
    with open(RESULT, "a") as f:
        f.write(("ok   " if ok else "FAIL ") + name + ((" " + str(detail)) if detail else "") + "\n")

def finish():
    with open(RESULT, "a") as f:
        f.write("DONE " + ("PASS" if not failures else "FAIL") + "\n")
    app.exit(0)

def mel_q(expr):
    return mel.eval(expr + ";")

def window():
    return next(w for w in app.topLevelWidgets() if w.metaObject().className() == "az::MainWindow")

def find_menu_actions(menu, out=None):
    out = [] if out is None else out
    for a in menu.actions():
        out.append(a)
        if a.menu():
            find_menu_actions(a.menu(), out)
    return out

def pixel(widget, x, y):
    img = widget.grab().toImage()
    return img.pixelColor(min(max(0, x), img.width() - 1), min(max(0, y), img.height() - 1)).name().lower()

def step_through(stages, i=0):
    if i >= len(stages):
        finish()
        return
    with open(RESULT, "a") as f:
        f.write("STAGE " + stages[i].__name__ + "\n")
    try:
        stages[i](lambda: QtCore.QTimer.singleShot(60, lambda: step_through(stages, i + 1)))
    except Exception:
        failures.append("stage " + stages[i].__name__ + " exception")
        with open(RESULT, "a") as f:
            f.write("FAIL stage " + stages[i].__name__ + " " + traceback.format_exc() + "\n")
        finish()

def open_menu(w, method, prop, inspect, done):
    # The slot builds the same menu the right-click handler pops; inspecting it directly avoids a modal loop under
    # offscreen. The built menu is stored on a Q_PROPERTY so Python can inspect it.
    try:
        invoked = w.metaObject().invokeMethod(w, method)
        popup = w.property(prop)
        menus.append(popup)
        check("menu builder " + method, bool(invoked and popup is not None))
        if popup is not None:
            inspect(popup)
            popup.hide()
    except Exception:
        failures.append("menu exception " + traceback.format_exc())
        with open(RESULT, "a") as f:
            f.write("FAIL menu exception " + traceback.format_exc() + "\n")
    QtCore.QTimer.singleShot(50, done)

def setup(done):
    w = window()
    w.resize(2560, 1440)
    app.processEvents()
    import shiboken6
    state = {"cur": None, "stable": 0}
    def poll():
        cur = w.findChild(QtWidgets.QSpinBox, "timeCurrentSpin")
        if cur is not None and shiboken6.isValid(cur):
            ptr = shiboken6.getCppPointer(cur)[0]
            state["stable"] = state["stable"] + 1 if state["cur"] == ptr else 0
            state["cur"] = ptr
            if state["stable"] >= 25:
                done()
                return
        else:
            state["cur"] = None
            state["stable"] = 0
        QtCore.QTimer.singleShot(100, poll)
    QtCore.QTimer.singleShot(300, poll)

def layout(done):
    w = window()
    tr = w.findChild(QtWidgets.QWidget, "timeSliderRow")
    rr = w.findChild(QtWidgets.QWidget, "rangeSliderRow")
    ts = w.findChild(QtWidgets.QWidget, "timeSlider")
    rs = w.findChild(QtWidgets.QWidget, "rangeSlider")
    cur = w.findChild(QtWidgets.QSpinBox, "timeCurrentSpin")
    play = w.findChild(QtWidgets.QToolBar, "playback")
    check("rows and sliders exist", all([tr, rr, ts, rs, cur, play]))
    def rel_x(widget):
        return widget.mapTo(tr, QtCore.QPoint(0, 0)).x()
    check("ruler spans the left, current field then transport on the right",
          rel_x(ts) < rel_x(cur) < rel_x(play),
          (rel_x(ts), rel_x(cur), rel_x(play)))
    check("Time Slider geometry at 2560 width",
          ts.width() == 2226 and cur.width() == 51 and abs(play.width() - 215) <= 2 and
          rel_x(cur) == 2235 and rel_x(play) == 2321 and rel_x(play) + play.width() == 2536 and
          cur.mapTo(tr, QtCore.QPoint(0, 0)).y() == 20 and play.mapTo(tr, QtCore.QPoint(0, 0)).y() == 20,
          (ts.width(), cur.width(), rel_x(cur), rel_x(play), play.width()))
    toolbox = w.findChild(QtWidgets.QDockWidget, "toolboxDock")
    toolbar = w.findChild(QtWidgets.QToolBar, "toolbox")
    check("Tool Box is a vertical dock column",
          toolbox is not None and toolbar is not None and toolbox.width() == 34 and
          toolbar.height() > 500 and toolbar.height() > toolbar.width() * 4,
          (toolbox.width(), toolbar.width(), toolbar.height()) if toolbox and toolbar else None)
    tips = [a.toolTip() for a in play.actions()]
    check("eight transport controls in reference order", tips == [
        "Go to Start of Playback Range", "Step Back One Frame", "Step Back One Key",
        "Play Backwards", "Play Forwards", "Step Forward One Key", "Step Forward One Frame",
        "Go to End of Playback Range"], tips)
    check("transport icons are drawn", all(not a.icon().isNull() and
          not a.icon().pixmap(16, 16).isNull() for a in play.actions()))
    fields = w.findChildren(QtWidgets.QSpinBox, "rangeField")
    check("range field tooltips", [f.toolTip() for f in fields] == [
        "Animation Start Time", "Playback Start Time", "Playback End Time", "Animation End Time"])
    check("range field values match playbackOptions",
          [f.value() for f in fields] == [int(float(mel_q('playbackOptions -q -ast'))),
                                          int(float(mel_q('playbackOptions -q -min'))),
                                          int(float(mel_q('playbackOptions -q -max'))),
                                          int(float(mel_q('playbackOptions -q -aet')))],
          [f.value() for f in fields])
    settings = QtCore.QSettings()
    # Playback Range Fields preference is on at start: both playback fields show in order.
    check("startup Playback Range Fields preference shows four fields",
          len(fields) == 4 and all(f.isVisible() for f in fields) and
          [f.x() for f in fields] == sorted(f.x() for f in fields) and
          all(f.width() == 51 and f.height() == 20 for f in fields) and
          fields[0].x() < fields[1].x() < fields[2].x() < fields[3].x() < rs.x() + rs.width() + 80 and
          str(settings.value("prefs/rangePlaybackFields", "false")).lower() in ("true", "1"),
          [(f.x(), f.width(), f.height(), f.isVisible()) for f in fields])
    def toggle_fields_off(popup):
        action = find_action(popup, "Playback Range Fields")
        check("Range Slider menu has Playback Range Fields", action is not None and action.isChecked())
        if action is not None:
            action.trigger()
    def after_fields_hidden():
        check("Playback Range Fields off hides the inner two fields",
              [f.isVisible() for f in fields] == [True, False, False, True] and
              str(settings.value("prefs/rangePlaybackFields", "true")).lower() in ("false", "0"))
        order = [(c.objectName(), c.x()) for c in rr.children()
                 if isinstance(c, QtWidgets.QWidget) and c.isVisible() and c.objectName() in
                 ("rangeSlider", "rangeField", "sliderBookmark", "sliderPropertyField", "fpsBox", "sliderLoopButton")]
        check("range bar and controls in order", [o[0] for o in sorted(order, key=lambda o: o[1])] ==
              ["rangeField", "rangeSlider", "rangeField", "sliderBookmark", "sliderPropertyField",
               "sliderPropertyField", "fpsBox", "sliderLoopButton"], order)
        check("Range Slider geometry at 2560 width",
              fields[0].width() == 51 and abs(rs.width() - 1706) <= 2 and fields[3].width() == 51 and
              fields[0].x() == 1 and fields[3].x() + fields[3].width() == 1825 and
              rs.x() == 60 and rs.x() + rs.width() == 1766,
              (fields[0].width(), fields[0].x(), rs.width(), rs.x(), fields[3].x(), fields[3].width()))
        bm = w.findChild(QtWidgets.QToolButton, "sliderBookmark")
        check("bookmark button carries a drawn icon", bm is not None and not bm.icon().isNull() and bm.width() == 22)
        check("key tick and auto key controls exist",
              w.findChild(QAction, "autoKey") is not None)
        disabled = [x for x in w.findChildren(QtWidgets.QWidget, "sliderPropertyField")]
        right_buttons = [w.findChild(QtWidgets.QToolButton, n) for n in
                         ("sliderCutView", "sliderSound", "sliderClock", "sliderRightButton")]
        check("character and animation-layer selectors match reference widths",
              len(disabled) == 2 and all(x.width() == 98 and x.height() == 20 for x in disabled))
        check("unimplemented range controls present, greyed out and drawn",
              all(b is not None and not b.isEnabled() and b.toolTip() == "Not implemented yet" and
                  not b.icon().isNull() for b in right_buttons),
              [(b.objectName(), b.icon().isNull()) for b in right_buttons if b is not None])
        loop_button = w.findChild(QtWidgets.QToolButton, "sliderLoopButton")
        check("looping button carries a drawn icon", loop_button is not None and not loop_button.icon().isNull())
        check("fields use theme font", cur.font() == app.font(), (cur.font().family(), app.font().family()))
        check("startup playbackLoop=Once survives refresh",
              mel_q("playbackOptions -q -loop").lower() == "once" and
              w.findChild(QtWidgets.QComboBox, "loopBox").currentText() == "Once" and
              settings.value("prefs/playbackLoop") == "Once",
              (mel_q("playbackOptions -q -loop"), w.findChild(QtWidgets.QComboBox, "loopBox").currentText(),
               settings.value("prefs/playbackLoop")))
        check("startup playbackSpeed=Play every frame reaches host and combo",
              float(mel_q("playbackOptions -q -playbackSpeed")) == 0 and
              w.findChild(QtWidgets.QComboBox, "speedBox").currentText() == "Play every frame" and
              settings.value("prefs/playbackSpeed") == "Play every frame",
              (mel_q("playbackOptions -q -playbackSpeed"), w.findChild(QtWidgets.QComboBox, "speedBox").currentText(),
               settings.value("prefs/playbackSpeed")))
        check("startup keyTicks=Selected reaches host and preference",
              mel_q("timeControl -q -showKeys") == "selected" and
              settings.value("prefs/keyTicks") == "Selected",
              (mel_q("timeControl -q -showKeys"), settings.value("prefs/keyTicks")))
        done()

    open_menu(w, "make_range_slider_menu", "rangeSliderMenu", toggle_fields_off, after_fields_hidden)

def interaction(done):
    aet = float(mel_q("playbackOptions -q -aet"))
    def check_scrub():
        cur = window().findChild(QtWidgets.QSpinBox, "timeCurrentSpin")
        play = window().findChild(QtWidgets.QToolBar, "playback")
        t = int(float(mel_q("currentTime -q")))
        check("scrubbing on the ruler sets the scene time", t > 1 and cur.value() == t, (t, cur.value()))
        play.actions()[7].trigger()  # Go to End of Playback Range
        check("last-frame button goes to playback end",
              abs(int(float(mel_q("currentTime -q"))) - int(float(mel_q("playbackOptions -q -max")))) <= 1)
        play.actions()[0].trigger()  # Go to Start of Playback Range
        check("first-frame button goes to playback start",
              abs(int(float(mel_q("currentTime -q"))) - int(float(mel_q("playbackOptions -q -min")))) <= 1)
        play.actions()[1].trigger()  # Step Back One Frame
        check("step back stops playback and moves by one frame",
              int(float(mel_q("play -q -state"))) == 0 and
              window().findChild(QtWidgets.QSpinBox, "timeCurrentSpin").value() == int(float(mel_q("playbackOptions -q -min"))))
        play.actions()[6].trigger()  # Step Forward One Frame
        check("step forward moves by one frame",
              window().findChild(QtWidgets.QSpinBox, "timeCurrentSpin").value() == int(float(mel_q("playbackOptions -q -min"))) + 1)
        before = float(mel_q("playbackOptions -q -min"))
        ast = float(mel_q("playbackOptions -q -ast"))
        rs = window().findChild(QtWidgets.QWidget, "rangeSlider")
        left_x = max(5.0, (before - ast) / max(1.0, aet - ast) * rs.width())
        QTest.mousePress(rs, QtCore.Qt.LeftButton, QtCore.Qt.NoModifier, QtCore.QPoint(int(left_x), rs.height() // 2))
        QtCore.QTimer.singleShot(60, lambda: QTest.mouseMove(rs, QtCore.QPoint(int(left_x) + 40, rs.height() // 2)))
        QtCore.QTimer.singleShot(120, lambda: QTest.mouseRelease(rs, QtCore.Qt.LeftButton, QtCore.Qt.NoModifier, QtCore.QPoint(int(left_x) + 40, rs.height() // 2)))
        QtCore.QTimer.singleShot(200, lambda: check_drag(before))
    def check_drag(before):
        after = float(mel_q("playbackOptions -q -min"))
        check("dragging the range grip changes minTime", after > before, (before, after))
        rs = window().findChild(QtWidgets.QWidget, "rangeSlider")
        QTest.mouseDClick(rs, QtCore.Qt.LeftButton, QtCore.Qt.NoModifier, QtCore.QPoint(rs.width() // 2, rs.height() // 2))
        QtCore.QTimer.singleShot(100, check_double)
    def check_double():
        check("double-click resets the playback range to full",
              abs(float(mel_q("playbackOptions -q -min")) - 1.0) < 0.01 and
              abs(float(mel_q("playbackOptions -q -max")) - 200.0) < 0.01,
              (mel_q("playbackOptions -q -min"), mel_q("playbackOptions -q -max")))
        done()
    def do_click():
        try:
            ts = window().findChild(QtWidgets.QWidget, "timeSlider")
            QTest.mouseClick(ts, QtCore.Qt.LeftButton, QtCore.Qt.NoModifier, QtCore.QPoint(ts.width() // 2, 15))
            QtCore.QTimer.singleShot(120, check_scrub)
        except BaseException:
            with open(RESULT, "a") as f:
                f.write("FAIL interaction exception " + traceback.format_exc() + "\n")
            failures.append("interaction exception")
            done()
    QtCore.QTimer.singleShot(0, do_click)

def time_menu(done):
    w = window()
    def inspect(popup):
        check("Time Slider right-click menu opens", popup is not None)
        if not popup:
            return
        actions = find_menu_actions(popup)
        labels = [a.text() for a in actions]
        expected = ["Cut", "Copy", "Paste", "Delete", "Snap", "Keys", "Tangents", "Blue Pencil",
                    "Create Shot", "Show Key Channels", "Playback Speed", "Display Key Ticks",
                    "Playback Looping", "Set Range To", "Time Display", "Stepped Preview", "Auto Snap",
                    "Sound", "Playback Cache", "Playblast", "Playblast Options..."]
        check("full Time Slider menu present", all(x in labels for x in expected),
              [x for x in expected if x not in labels])
        disabled = [a for a in actions if not a.isEnabled()]
        check("missing features disabled with the required tooltip",
              len(disabled) >= 10 and all(a.toolTip() == "Not implemented yet" for a in disabled),
              [(a.text(), a.toolTip()) for a in disabled if a.toolTip() != "Not implemented yet"])
    open_menu(w, "make_time_slider_menu", "timeSliderMenu", inspect, done)

def range_menu(done):
    w = window()
    def inspect(popup):
        check("Range Slider right-click menu opens", popup is not None)
        if not popup:
            return
        labels = [a.text() for a in popup.actions()]
        check("Range Slider menu items",
              all(x in labels for x in ["Playback Range Fields", "Set Range To", "Frame Playback Range",
                                        "Playback Range Lock", "Cut View"]), labels)
        disabled = [a for a in popup.actions() if not a.isEnabled()]
        check("Range Slider unimplemented entries greyed out",
              len(disabled) >= 2 and all(a.toolTip() == "Not implemented yet" for a in disabled))
    open_menu(w, "make_range_slider_menu", "rangeSliderMenu", inspect, done)

def find_action(popup, label, parent_label=None):
    acts = find_menu_actions(popup)
    if parent_label is None:
        return next((a for a in acts if a.text() == label), None)
    parent = next((a for a in acts if a.text() == parent_label), None)
    return next((a for a in parent.menu().actions() if a.text() == label), None) if parent and parent.menu() else None

def options_sync(done):
    w = window()
    ts = w.findChild(QtWidgets.QWidget, "timeSlider")
    loop = w.findChild(QtWidgets.QComboBox, "loopBox")
    speed = w.findChild(QtWidgets.QComboBox, "speedBox")
    settings = QtCore.QSettings()
    # Loop combo writes the host, the preference and the menu check state.
    loop.setCurrentText("Once")
    loop.activated.emit(loop.currentIndex())
    check("loop combo sets playbackOptions and preference",
          mel_q("playbackOptions -q -loop").lower() == "once" and settings.value("prefs/playbackLoop") == "Once")
    def check_loop_menu(popup):
        once = find_action(popup, "Once", "Playback Looping")
        check("loop menu follows the combo", once is not None and once.isChecked())
        continuous = find_action(popup, "Continuous", "Playback Looping")
        if continuous:
            continuous.trigger()
    open_menu(w, "make_time_slider_menu", "timeSliderMenu", check_loop_menu, lambda: QtCore.QTimer.singleShot(60, loop_menu_done))
    def loop_menu_done():
        check("loop menu action updates combo and host",
              loop.currentText() == "Continuous" and mel_q("playbackOptions -q -loop").lower() == "continuous"
              and settings.value("prefs/playbackLoop") == "Continuous",
              (loop.currentText(), mel_q("playbackOptions -q -loop")))
        # Speed combo writes playbackOptions, preference and menu check state.
        speed.setCurrentText("Play every frame")
        speed.activated.emit(speed.currentIndex())
        check("speed combo sets playbackOptions and preference",
              float(mel_q("playbackOptions -q -playbackSpeed")) == 0 and
              settings.value("prefs/playbackSpeed") == "Play every frame")
        def check_speed_menu(popup):
            free = find_action(popup, "Play Every Frame, Free", "Playback Speed")
            check("speed menu follows the combo", free is not None and free.isChecked())
            realtime = find_action(popup, "Real-time", "Playback Speed")
            if realtime:
                realtime.trigger()
        open_menu(w, "make_time_slider_menu", "timeSliderMenu", check_speed_menu, lambda: QtCore.QTimer.singleShot(60, speed_menu_done))
    def speed_menu_done():
        check("speed menu action updates combo and host",
              speed.currentText() == "Real-time" and float(mel_q("playbackOptions -q -playbackSpeed")) == 1
              and settings.value("prefs/playbackSpeed") == "Real-time",
              (speed.currentText(), mel_q("playbackOptions -q -playbackSpeed")))
        # Key tick menu updates the host's showKeys and the key-tick preference.
        def key_ticks_menu(popup):
            channel_box = find_action(popup, "Channel Box", "Display Key Ticks")
            check("key tick menu reflects startup keyTicks preference",
                  channel_box is not None and channel_box.isChecked())
            none = find_action(popup, "None", "Display Key Ticks")
            if none:
                none.trigger()
        open_menu(w, "make_time_slider_menu", "timeSliderMenu", key_ticks_menu, lambda: QtCore.QTimer.singleShot(60, ticks_done))
    def ticks_done():
        check("key tick menu reaches host and preference",
              mel_q("timeControl -q -showKeys") == "none" and settings.value("prefs/keyTicks") == "None",
              (mel_q("timeControl -q -showKeys"), settings.value("prefs/keyTicks")))
        def restore_ticks(popup):
            mel.eval("timeControl -edit -showKeys active;")
            settings.setValue("prefs/keyTicks", "Active")
        open_menu(w, "make_time_slider_menu", "timeSliderMenu", restore_ticks, lambda: QtCore.QTimer.singleShot(60, ticks_restored))
    def ticks_restored():
        check("key ticks restored to Active", mel_q("timeControl -q -showKeys") == "active")
        done()

def view_zoom_pan(done):
    w = window()
    ts = w.findChild(QtWidgets.QWidget, "timeSlider")
    before = ts.grab().toImage().copy()
    pos = QtCore.QPointF(ts.width() // 2, 15.0)
    gpos = QtCore.QPointF(ts.mapToGlobal(QtCore.QPoint(int(pos.x()), int(pos.y()))))
    ev = QtGui.QWheelEvent(pos, gpos, QtCore.QPoint(0, 0), QtCore.QPoint(0, 120),
                           QtCore.Qt.NoButton, QtCore.Qt.NoModifier, QtCore.Qt.ScrollUpdate, False)
    QtWidgets.QApplication.sendEvent(ts, ev)
    app.processEvents()
    zoomed = ts.grab().toImage().copy()
    check("wheel zooms the Time Slider ruler",
          any(zoomed.pixel(x, 30) != before.pixel(x, 30) for x in range(20, ts.width() - 20, 5)))
    def check_pan():
        panned = ts.grab().toImage().copy()
        diff = sum(1 for x in range(0, ts.width(), 4) for y in (16, 25, 35)
                   if panned.pixel(x, y) != zoomed.pixel(x, y))
        check("middle-drag pans the Time Slider ruler", diff > 20, diff)
        QTest.mouseDClick(ts, QtCore.Qt.LeftButton, QtCore.Qt.NoModifier, QtCore.QPoint(ts.width() // 2, 15))
        QtCore.QTimer.singleShot(120, check_reset)
    def check_reset():
        check("double-click resets the Time Slider view", ts.grab().toImage() == before)
        state = {}
        def pan_no_zoom():
            pan_event(QtCore.QEvent.MouseButtonPress, 420, QtCore.Qt.MiddleButton, QtCore.Qt.MiddleButton)
            pan_event(QtCore.QEvent.MouseMove, 520, QtCore.Qt.NoButton, QtCore.Qt.MiddleButton)
            pan_event(QtCore.QEvent.MouseButtonRelease, 520, QtCore.Qt.MiddleButton, QtCore.Qt.NoButton)
        def after_plain_pan():
            state["view"] = ts.viewStart()
            check("middle-drag alone pans the view", state["view"] != 1.0, state["view"])
            mel.eval("currentTime 55;")
            QtCore.QTimer.singleShot(250, after_refresh)
        def after_refresh():
            check("panned view survives a scene refresh", ts.viewStart() == state["view"],
                  (state["view"], ts.viewStart()))
            QTest.mouseDClick(ts, QtCore.Qt.LeftButton, QtCore.Qt.NoModifier, QtCore.QPoint(ts.width() // 2, 15))
            QtCore.QTimer.singleShot(150, after_final_reset)
        def after_final_reset():
            check("double-click resets a plain pan too", ts.viewStart() == 1.0, ts.viewStart())
            done()
        QtCore.QTimer.singleShot(60, lambda: safe(pan_no_zoom, "plain pan"))
        QtCore.QTimer.singleShot(180, after_plain_pan)
    def safe(fn, label):
        try:
            fn()
        except Exception:
            with open(RESULT, "a") as f:
                f.write("FAIL " + label + " " + traceback.format_exc() + "\n")
            failures.append(label)
    def pan_event(kind, x, button, buttons):
        pos = QtCore.QPointF(x, 15)
        gpos = QtCore.QPointF(ts.mapToGlobal(QtCore.QPoint(x, 15)))
        ev = QtGui.QMouseEvent(kind, pos, gpos, button, buttons, QtCore.Qt.NoModifier)
        QtWidgets.QApplication.sendEvent(ts, ev)
    def do_pan():
        pan_event(QtCore.QEvent.MouseButtonPress, 420, QtCore.Qt.MiddleButton, QtCore.Qt.MiddleButton)
        pan_event(QtCore.QEvent.MouseMove, 620, QtCore.Qt.NoButton, QtCore.Qt.MiddleButton)
        pan_event(QtCore.QEvent.MouseButtonRelease, 620, QtCore.Qt.MiddleButton, QtCore.Qt.NoButton)
    QtCore.QTimer.singleShot(60, lambda: safe(do_pan, "pan"))
    QtCore.QTimer.singleShot(180, check_pan)

def time_display(done):
    w = window()
    cur = w.findChild(QtWidgets.QSpinBox, "timeCurrentSpin")
    mel.eval("currentTime 26;")
    ok = w.metaObject().invokeMethod(w, "apply_time_display", QtCore.Qt.DirectConnection,
                                     QtCore.Q_ARG(str, "fulltimecode"))
    check("Time Code display applied", bool(ok) and mel_q("animDisplay -q -timeCode") == "fulltimecode" and
          ":" in cur.text(), (cur.text(), mel_q("animDisplay -q -timeCode")))
    def inspect(popup):
        check("Time Slider menu still builds in timecode mode",
              any(a.text() == "Time Display" for a in popup.actions()))
    open_menu(w, "make_time_slider_menu", "timeSliderMenu", inspect, lambda: QtCore.QTimer.singleShot(60, restore))
    def restore():
        mel.eval("animDisplay -e -timeCode frame;")
        QtCore.QTimer.singleShot(250, after_frame_scene)
    def after_frame_scene():
        check("scene animDisplay frame drives the fields", mel_q("animDisplay -q -timeCode") == "frame" and
              cur.text().isdigit(), cur.text())
        mel.eval("animDisplay -e -timeCode fulltimecode;")
        QtCore.QTimer.singleShot(250, after_tc_scene)
    def after_tc_scene():
        check("scene animDisplay timecode drives the fields", mel_q("animDisplay -q -timeCode") == "fulltimecode" and
              ":" in cur.text(), cur.text())
        mel.eval("animDisplay -e -timeCode frame;")
        QtCore.QTimer.singleShot(250, after_final_scene)
    def after_final_scene():
        check("frame display restored", mel_q("animDisplay -q -timeCode") == "frame" and
              cur.text().isdigit(), cur.text())
        done()

def prefs_loop(done):
    w = window()
    settings = QtCore.QSettings()
    def prefs_dialog():
        return next((d for d in app.topLevelWidgets()
                     if isinstance(d, QtWidgets.QDialog) and d.isVisible() and d.windowTitle() == "Preferences"), None)
    def open_dialog():
        mel.eval('preferencesWnd "animation";')
        QtCore.QTimer.singleShot(120, edit_prefs)
    def edit_prefs():
        d = prefs_dialog()
        check("Preferences opens for the loop preference", d is not None)
        if d is None:
            done()
            return
        combos = d.findChildren(QtWidgets.QComboBox)
        combo = next((c for c in combos
                      if [c.itemText(i) for i in range(c.count())] == ["Once", "Oscillate", "Continuous"]), None)
        speed = next((c for c in combos
                      if [c.itemText(i) for i in range(c.count())] == ["Play every frame", "Real-time", "Half", "Twice"]), None)
        ticks = next((c for c in combos
                      if [c.itemText(i) for i in range(c.count())] == ["Active", "Selected", "None"]), None)
        check("Preferences has the Looping, playback speed and key tick choices",
              combo is not None and speed is not None and ticks is not None)
        if combo is not None:
            combo.setCurrentText("Oscillate")
        if speed is not None:
            speed.setCurrentText("Half")
        if ticks is not None:
            ticks.setCurrentText("Active")
        box = d.findChild(QtWidgets.QDialogButtonBox)
        save = box.button(QtWidgets.QDialogButtonBox.Save) if box else None
        if save is not None:
            save.click()
        QtCore.QTimer.singleShot(120, verify)
    def verify():
        host_loop = mel_q("playbackOptions -q -loop")
        loop = w.findChild(QtWidgets.QComboBox, "loopBox")
        speed = w.findChild(QtWidgets.QComboBox, "speedBox")
        combo_loop = loop.currentText()
        pref_loop = settings.value("prefs/playbackLoop")
        check("changing Looping in Preferences persists",
              host_loop.lower() == "oscillate" and combo_loop == "Oscillate" and pref_loop == "Oscillate",
              (host_loop, combo_loop, pref_loop))
        check("changing Playback speed in Preferences persists",
              float(mel_q("playbackOptions -q -playbackSpeed")) == 1 and speed.currentText() == "Half" and
              settings.value("prefs/playbackSpeed") == "Half",
              (mel_q("playbackOptions -q -playbackSpeed"), speed.currentText(), settings.value("prefs/playbackSpeed")))
        check("changing Key ticks in Preferences persists",
              mel_q("timeControl -q -showKeys") == "active" and settings.value("prefs/keyTicks") == "Active",
              (mel_q("timeControl -q -showKeys"), settings.value("prefs/keyTicks")))
        loop.setCurrentText("Continuous")
        loop.activated.emit(loop.currentIndex())
        check("Looping restored to Continuous", mel_q("playbackOptions -q -loop").lower() == "continuous")
        speed.setCurrentText("Real-time")
        speed.activated.emit(speed.currentIndex())
        check("Playback speed restored to Real-time",
              speed.currentText() == "Real-time" and float(mel_q("playbackOptions -q -playbackSpeed")) == 1)
        done()
    QtCore.QTimer.singleShot(60, open_dialog)

def theme_fields(done):
    w = window()
    settings = QtCore.QSettings()
    def toggle_on(popup):
        action = find_action(popup, "Playback Range Fields")
        check("Playback Range Fields starts hidden", action is not None and not action.isChecked())
        if action is not None:
            action.trigger()
    def after_on():
        fields = w.findChildren(QtWidgets.QSpinBox, "rangeField")
        check("playback fields restore geometry after theme cycle",
              len(fields) == 4 and all(f.isVisible() and f.width() == 51 and f.height() == 20 for f in fields) and
              [f.x() for f in fields] == sorted(f.x() for f in fields) and
              str(settings.value("prefs/rangePlaybackFields")).lower() in ("true", "1"),
              [(f.x(), f.width(), f.height(), f.isVisible()) for f in fields])
        def toggle_off(popup):
            action = find_action(popup, "Playback Range Fields")
            if action is not None:
                action.trigger()
        open_menu(w, "make_range_slider_menu", "rangeSliderMenu", toggle_off, lambda: QtCore.QTimer.singleShot(60, done))
    open_menu(w, "make_range_slider_menu", "rangeSliderMenu", toggle_on, lambda: QtCore.QTimer.singleShot(60, after_on))

def sample(w):
    ts = w.findChild(QtWidgets.QWidget, "timeSlider")
    rs = w.findChild(QtWidgets.QWidget, "rangeSlider")
    cur = w.findChild(QtWidgets.QSpinBox, "timeCurrentSpin")
    play = w.findChild(QtWidgets.QToolBar, "playback")
    ph_x = int((cur.value() - 1) / 199.0 * ts.width())
    return {
        "ts_bg": pixel(ts, ts.width() - 20, 30),
        "ts_playhead": pixel(ts, ph_x, 30),
        "rs_bg": pixel(rs, rs.width() - 4, 20),
        "rs_bar": pixel(rs, 250, 15),
        "app_base": app.palette().color(QtGui.QPalette.Base).name().lower(),
        "field": cur.palette().color(QtGui.QPalette.Base).name().lower(),
        "field_text": cur.palette().color(QtGui.QPalette.Text).name().lower(),
        "font": cur.font().family(),
        "point_size": cur.font().pointSize(),
        "radius_rule": "border-radius: 6px" in app.styleSheet(),
        "padding_rule": "padding: 3px 2px" in app.styleSheet(),
        "cur_w": cur.width(), "cur_h": cur.height(), "ts_w": ts.width(), "rs_w": rs.width(), "play_w": play.width(),
        "field_w": [f.width() for f in w.findChildren(QtWidgets.QSpinBox, "rangeField") if f.isVisible()],
    }

def themes(done):
    w = window()
    box = w.findChild(QtWidgets.QComboBox, "themeBox")
    def select(theme_id):
        i = box.findData(theme_id)
        check("theme available: " + theme_id, i >= 0)
        box.setCurrentIndex(i)
        box.activated.emit(i)
        app.processEvents()
        return sample(w)
    report["classic"] = sample(w)
    check("Classic time slider well", report["classic"]["ts_bg"] == "#2b2b2b", report["classic"]["ts_bg"])
    check("Classic playhead is red",
          int(report["classic"]["ts_playhead"][1:3], 16) > int(report["classic"]["ts_playhead"][3:5], 16) + 60,
          report["classic"]["ts_playhead"])
    check("Classic range bar", report["classic"]["rs_bar"] == "#444444", report["classic"]["rs_bar"])
    check("Classic font size follows system font preference at startup", report["classic"]["point_size"] == 12,
          report["classic"]["point_size"])
    report["obsidian"] = select("obsidian")
    check("obsidian theme keeps its own point size", report["obsidian"]["point_size"] == 9,
          report["obsidian"]["point_size"])
    check("obsidian playhead follows the accent",
          report["obsidian"]["ts_playhead"] == "#00e5ff", report["obsidian"]["ts_playhead"])
    check("obsidian repaints slider and fields",
          report["obsidian"]["ts_bg"] != report["classic"]["ts_bg"] and
          report["obsidian"]["app_base"] != report["classic"]["app_base"], report["obsidian"])
    check("obsidian theme font applied", report["obsidian"]["font"] != report["classic"]["font"],
          (report["obsidian"]["font"], report["classic"]["font"]))
    report["custom"] = select("user-slider-check")
    check("custom theme base and highlight propagate",
          report["custom"]["ts_bg"] == "#101e2c" and report["custom"]["app_base"] == "#101e2c" and
          report["custom"]["rs_bar"] == "#3a5268", report["custom"])
    check("custom theme playhead follows the accent", report["custom"]["ts_playhead"] == "#ff2299",
          report["custom"]["ts_playhead"])
    check("custom theme font and size propagate",
          report["custom"]["font"] == "DejaVu Serif" and report["custom"]["point_size"] == 11,
          (report["custom"]["font"], report["custom"]["point_size"]))
    check("custom theme QSS radius and padding propagate",
          report["custom"]["radius_rule"] and report["custom"]["padding_rule"], report["custom"])
    report["paper"] = select("paper")
    check("light theme changes painted slider and fields",
          report["paper"]["ts_bg"] != report["obsidian"]["ts_bg"] and
          report["paper"]["app_base"] != report["obsidian"]["app_base"], report["paper"])
    check("theme switches keep the Slider column widths and propagate padding",
          report["custom"]["cur_w"] == 51 and report["custom"]["field_w"] == [51, 51] and
          report["obsidian"]["cur_w"] == 51 and report["paper"]["cur_w"] == 51 and
          report["obsidian"]["cur_h"] >= 20 and report["custom"]["cur_h"] > 20,
          {k: (report[k]["cur_w"], report[k]["cur_h"], report[k]["field_w"]) for k in ("obsidian", "custom", "paper")})
    report["classic_again"] = select("classic")
    check("switching back to Classic restores the look and geometry",
          report["classic_again"]["ts_bg"] == report["classic"]["ts_bg"] and
          report["classic_again"]["rs_bar"] == report["classic"]["rs_bar"] and
          report["classic_again"]["font"] == report["classic"]["font"] and
          report["classic_again"]["point_size"] == 12 and
          report["classic_again"]["ts_w"] == 2226 and report["classic_again"]["rs_w"] == 1706 and
          report["classic_again"]["play_w"] == 215 and report["classic_again"]["field_w"] == [51, 51] and
          report["classic_again"]["cur_h"] == 20,
          {k: report["classic_again"][k] for k in ("ts_w", "rs_w", "play_w", "field_w", "cur_h")})
    check("no check failures", not failures, failures)
    done()

stages = [setup, layout, interaction, time_menu, range_menu, options_sync, view_zoom_pan, time_display, prefs_loop, themes, theme_fields]
QtCore.QTimer.singleShot(1000, lambda: step_through(stages))
''')

mel.write_text('python("exec(open(\'%s\').read())");\n' % driver.as_posix())
env = dict(os.environ, AZTEK_SLIDER_RESULT=str(result), QT_QPA_PLATFORM="offscreen",
           XDG_CONFIG_HOME=str(work / "config"), XDG_DATA_HOME=str(work / "data"),
           AZTEK_PREFS=str(prefs), AZTEK_APP_DIR=str(work / "app"))
log_path = work / "app.log"
with open(log_path, "w") as log:
    try:
        subprocess.run([BIN, "--script", str(mel)], env=env, stdout=log, stderr=log, timeout=60, check=False)
    except subprocess.TimeoutExpired:
        pass
try:
    lines = result.read_text().splitlines()
except OSError:
    lines = []
print("\n".join(lines))
if not lines or lines[-1] != "DONE PASS":
    print("app log:", (log_path.read_text())[-1500:])
print("time_range_sliders: " + ("PASS" if lines and lines[-1] == "DONE PASS" else "FAIL") + " (" + str(work) + ")")
sys.exit(0 if lines and lines[-1] == "DONE PASS" else 1)
