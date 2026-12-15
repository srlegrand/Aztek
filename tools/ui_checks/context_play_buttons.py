#!/usr/bin/env python3
"""Check Real-Time's Play and Build buttons at the top left of the Context View, under Xvfb: there in every Real-Time
network and in no other context, the yellow and the round ends of a node's button at a normal size, clear of the
network, still when the network is panned or zoomed, and Play starting the graph, reading Stop and stopping it.
Build... opens a folder dialog, so it is not pressed here.
Usage: context_play_buttons.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "tests/unit_scenes"
with tempfile.TemporaryDirectory(prefix="aztek_context_play_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import time
from pathlib import Path
from PySide6.QtCore import QEvent, QPoint, QPointF, Qt
from PySide6.QtGui import QImage, QMouseEvent, QWheelEvent
from PySide6.QtWidgets import QApplication, QPushButton, QWidget
from maya import cmds

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
examples = Path(os.environ["AZTEK_CONTEXT_EXAMPLES"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
BUTTON = (232, 200, 110)
GROUND = ((46, 46, 49), (62, 62, 66))


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def bar():
    # The buttons in sight, left to right, each with its place in the canvas.
    found = [b for b in canvas().findChildren(QPushButton, "contextButton") if b.isVisible()]
    found.sort(key=lambda b: b.mapTo(canvas(), QPoint(0, 0)).x())
    return found


def place(b):
    at = b.mapTo(canvas(), QPoint(0, 0))
    return [at.x(), at.y(), b.width(), b.height()]


def picture(name=None):
    image = canvas().grab().toImage()
    if keep and name:
        image.save(str(Path(keep) / (name + ".png")))
    return image.convertToFormat(QImage.Format_RGB888)


def pixel(image, x, y):
    ratio = image.width() / max(1, canvas().width())
    c = image.pixelColor(int(x * ratio), int(y * ratio))
    return (c.red(), c.green(), c.blue())


def mouse(target, kind, at, button, buttons):
    where = QPointF(at[0], at[1])
    QApplication.sendEvent(target, QMouseEvent(kind, where, target.mapToGlobal(where), button, buttons, Qt.NoModifier))


def press(b):
    at = (b.width() / 2, b.height() / 2)
    mouse(b, QEvent.MouseButtonPress, at, Qt.LeftButton, Qt.LeftButton)
    mouse(b, QEvent.MouseButtonRelease, at, Qt.LeftButton, Qt.NoButton)
    settle(0.8)


def look(name):
    # What the buttons are, how they are drawn, and whether any of the network is under them.
    image = picture(name)
    found = bar()
    out = {"labels": [b.text() for b in found], "places": [place(b) for b in found], "focus": [int(b.focusPolicy() == Qt.NoFocus) for b in found]}
    out["middle"] = [pixel(image, p[0] + 7, p[1] + p[3] / 2) == BUTTON for p in out["places"]]
    # A round end leaves the corner of the button's box to the ground behind it.
    out["corner"] = [pixel(image, p[0], p[1]) in GROUND and pixel(image, p[0] + p[2] - 1, p[1] + p[3] - 1) in GROUND for p in out["places"]]
    # With the buttons out of the way, nothing but the ground and its dots is where they stand.
    holder = found[0].parentWidget() if found else None
    if holder:
        holder.hide()
        settle(0.2)
        bare = picture()
        holder.show()
        settle(0.2)
        left = min(p[0] for p in out["places"]) - 4
        top = min(p[1] for p in out["places"]) - 4
        right = max(p[0] + p[2] for p in out["places"]) + 4
        bottom = max(p[1] + p[3] for p in out["places"]) + 4
        out["under"] = sum(1 for y in range(int(top), int(bottom)) for x in range(int(left), int(right)) if pixel(bare, x, y) not in GROUND)
    return out


check = {}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    # A wide graph: framed under the buttons.
    cmds.file(str(examples / "real_time/eight_bars_on_one_clock.ma"), o=True, f=True)
    cmds.contextView(context="realtime")
    settle(1.0)
    check["wide"] = look("real_time_eight_bars")

    # Panned and zoomed, the network moves and the buttons do not.
    before = picture()
    c = canvas()
    a, b = (c.width() / 2, c.height() - 40), (c.width() / 2 - 160, c.height() - 140)
    mouse(c, QEvent.MouseButtonPress, a, Qt.MiddleButton, Qt.MiddleButton)
    for k in range(1, 9):
        mouse(c, QEvent.MouseMove, (a[0] + (b[0] - a[0]) * k / 8, a[1] + (b[1] - a[1]) * k / 8), Qt.NoButton, Qt.MiddleButton)
        settle(0.03)
    mouse(c, QEvent.MouseButtonRelease, b, Qt.MiddleButton, Qt.NoButton)
    where = QPointF(c.width() / 2, c.height() / 2)
    QApplication.sendEvent(c, QWheelEvent(where, c.mapToGlobal(where), QPoint(0, 0), QPoint(0, 240), Qt.NoButton, Qt.NoModifier, Qt.NoScrollPhase, False))
    settle(0.5)
    after = picture("real_time_panned_and_zoomed")
    check["network_moved"] = before != after
    check["after_pan"] = {"labels": [x.text() for x in bar()], "places": [place(x) for x in bar()]}

    # The least there is to play. Play starts it and reads Stop; Stop puts the scene back.
    cmds.file(str(examples / "real_time/press_play_a_ball_rises.ma"), o=True, f=True)
    cmds.contextView(context="realtime")
    settle(1.0)
    check["small"] = look("real_time_at_rest")
    check["rest"] = [cmds.getAttr("ball.ty"), cmds.getAttr("ball.ry")]
    press(bar()[0])
    check["playing"] = look("real_time_playing")
    first = [cmds.getAttr("ball.ty"), cmds.getAttr("ball.ry")]
    settle(0.7)
    check["moving"] = [first, [cmds.getAttr("ball.ty"), cmds.getAttr("ball.ry")]]
    press(bar()[0])
    check["stopped"] = look("real_time_stopped")
    check["back"] = [cmds.getAttr("ball.ty"), cmds.getAttr("ball.ry")]
    settle(0.7)
    check["still"] = [cmds.getAttr("ball.ty"), cmds.getAttr("ball.ry")]

    # Started from a script, the button follows.
    cmds.rtPlay()
    settle(0.8)
    check["script_play"] = [x.text() for x in bar()]
    cmds.rtStop()
    settle(0.8)
    check["script_stop"] = [x.text() for x in bar()]

    # An empty graph has them; another context does not.
    cmds.file(new=True, force=True)
    cmds.contextView(context="realtime")
    settle(0.8)
    check["empty"] = [x.text() for x in bar()]
    for other in ("scene", "compute", "ml"):
        cmds.contextView(context=other)
        settle(0.6)
        check["in_" + other] = [x.text() for x in bar()]


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_CONTEXT_PROBE"]).write_text(json.dumps(check))
try:
    cmds.rtStop()
except Exception:
    pass
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_EXAMPLES=str(examples), AZTEK_ECHO="1")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=240, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]

    def drawn(seen, labels, what):
        assert seen["labels"] == labels, "%s: the buttons read %r, not %r" % (what, seen["labels"], labels)
        assert all(seen["focus"]), "%s: a button takes the keys from the network: %r" % (what, seen)
        assert all(seen["middle"]), "%s: each button in the yellow of a node's button: %r" % (what, seen)
        assert all(seen["corner"]), "%s: each button with round ends: %r" % (what, seen)
        first, second = seen["places"]
        assert first[0] <= 16 and first[1] <= 16, "%s: at the top left: %r" % (what, seen["places"])
        assert second[0] >= first[0] + first[2] and second[1] == first[1], "%s: side by side: %r" % (what, seen["places"])
        # A normal button: the height of a line of text and room around it, not the small one beside a node.
        assert all(22 <= p[3] <= 40 and p[2] >= 50 for p in seen["places"]), "%s: a normal button's size: %r" % (what, seen["places"])
        assert seen["under"] == 0, "%s: %d points of the network under the buttons" % (what, seen["under"])

    drawn(got["wide"], ["Play", "Build..."], "eight bars")
    assert got["network_moved"] is True, "the pan and the zoom moved the network"
    assert got["after_pan"] == {"labels": got["wide"]["labels"], "places": got["wide"]["places"]}, "panned and zoomed, the buttons stay: %r" % got["after_pan"]
    drawn(got["small"], ["Play", "Build..."], "a ball at rest")
    drawn(got["playing"], ["Stop", "Build..."], "a ball while it plays")
    assert got["playing"]["places"][0][:2] == got["small"]["places"][0][:2], "Stop stands where Play stood: %r" % got["playing"]["places"]
    assert got["moving"][0] != got["moving"][1], "the graph is playing: %r" % got["moving"]
    drawn(got["stopped"], ["Play", "Build..."], "a ball stopped")
    assert got["back"] == got["rest"], "Stop puts the scene back where the graph starts: %r, not %r" % (got["back"], got["rest"])
    assert got["still"] == got["back"], "stopped, nothing moves: %r then %r" % (got["back"], got["still"])
    assert got["script_play"] == ["Stop", "Build..."] and got["script_stop"] == ["Play", "Build..."], "rtPlay and rtStop from a script turn the button: %r" % got
    assert got["empty"] == ["Play", "Build..."], "an empty graph has the buttons: %r" % got["empty"]
    for other in ("scene", "compute", "ml"):
        assert got["in_" + other] == [], "%s has no such buttons: %r" % (other, got["in_" + other])
    assert "rtPlay" in done.stderr and "rtStop" in done.stderr, "the buttons ran the commands: %s" % done.stderr[-600:]
    assert "nothing is playing" not in done.stderr, "no step was asked of a stopped graph: %s" % done.stderr[-600:]
print("Context View Play and Build buttons passed.")
