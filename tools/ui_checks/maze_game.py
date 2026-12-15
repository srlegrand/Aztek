#!/usr/bin/env python3
"""Play out_of_the_hedge_maze, the maze, under Xvfb, in the application and as a build.

In the application (workspace Mantis - Two Screens, the application at 1920x1080 on the left and the Context View
filling the right): the game is opened, Play is pressed and the gardener is walked through the maze by keys given with
rtInput and the graph stepped with rtStep (the window's own steps wait while a script runs): the first key, past the
ghost into the pocket for the second, the third in the west, and to the open gate, where a two-screen picture is taken.
Play is pressed again (it reads Stop) and the scene must be as it was. The wrong ways: rtPlay twice, rtStop with nothing playing, rtBuild while playing, a build into a folder that cannot
be made.

Then rtBuild writes the game with -noRuntime into a folder, the textures are checked beside it, and the build's launcher
is started on its own with this bundle standing in for `aztek`: keys go to its window by xdotool and a picture is taken
of it as the gardener walks. The build is in a temporary folder and gone at the end.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" maze_game.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
scene = Path(__file__).resolve().parents[2] / "examples/mantis/real_time/out_of_the_hedge_maze.ma"

with tempfile.TemporaryDirectory(prefix="aztek_maze_game_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import math
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint
from PySide6.QtWidgets import QApplication, QPushButton, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
scene = os.environ["AZTEK_MAZE_SCENE"]
keep = os.environ.get("AZTEK_MAZE_PICTURES")
builds = os.environ["AZTEK_MAZE_BUILDS"]


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def place(widget, x, y, w, h):
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def button(label):
    return next(b for b in canvas().findChildren(QPushButton, "contextButton") if b.isVisible() and b.text() == label)


def click(widget):
    at = widget.mapToGlobal(QPoint(widget.width() // 2, widget.height() // 2))
    xdotool("mousemove", at.x(), at.y())
    xdotool("click", 1)
    settle(0.5)


def refused(cmd):
    try:
        mel.eval(cmd)
        return "accepted"
    except Exception as e:
        return "refused: %s" % e


check = {}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    check["two_screens"] = QApplication.primaryScreen().size().width() >= 3840
    if check["two_screens"]:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    check["stop_idle"] = refused("rtStop")
    cmds.file(scene, o=True, f=True)
    cmds.contextView(context="realtime")
    settle(1.0)
    mel.eval("lookThru gameCam; modelEditor -e -displayAppearance smoothShaded -displayTextures 1 -displayLights default modelPanel4;")
    settle(2.0)
    before = {a: cmds.getAttr(a) for a in ("gardener.tx", "gardener.tz", "key1.v", "keyLamp1.v", "life3.v", "winFlag.ty", "follow.tx", "sunShape.intensity", "candle.sy", "gateHingeW.ry")}
    check["nodes"] = len(cmds.contextView(nodes=True, context="realtime") or [])
    click(button("Play"))
    check["playing"] = bool(mel.eval("rtPlaying"))
    check["play_twice"] = refused("rtPlay")
    check["build_playing"] = refused('rtBuild -noRuntime -output "%s"' % builds)
    # A player: one key held at a time from the centre of one cell to the next, the ghost let by before its path and
    # waited out in the pocket. The window's own steps wait while this script holds the session, so the script steps
    # the graph as the window does, with rtStep; the build below is played by its window's steps.
    began = time.time()
    steps = [0]

    def step():
        mel.eval("rtStep -dt 0.02")
        steps[0] += 1

    def walk(*cells):
        for row, col in cells:
            tx, tz = -8 + 4 * col, -8 + 4 * row
            x, z = cmds.getAttr("gardener.tx"), cmds.getAttr("gardener.tz")
            if abs(tx - x) > 0.3:
                key, attr, target = ("d" if tx > x else "a"), "gardener.tx", tx
            else:
                key, attr, target = ("s" if tz > z else "w"), "gardener.tz", tz
            mel.eval("rtInput -key %s -down" % key)
            for _ in range(400):
                if abs(target - cmds.getAttr(attr)) < 0.05:
                    break
                step()
            mel.eval("rtInput -key %s -up" % key)

    def ghost_crosses(past, way):
        was = cmds.getAttr("ghost.tz")
        for _ in range(1000):
            step()
            z = cmds.getAttr("ghost.tz")
            if (was - past) * way <= 0 and (z - past) * way > 0:
                return
            was = z

    walk((4, 3), (3, 3), (3, 4), (4, 4), (3, 4), (2, 4), (1, 4), (1, 3), (0, 3))
    ghost_crosses(-4, 1)
    walk((0, 2), (2, 2), (2, 3))
    ghost_crosses(-6, -1)
    walk((2, 2), (3, 2), (3, 1), (1, 1), (1, 0), (3, 0), (1, 0))
    for _ in range(100):
        step()
    check["steps"], check["seconds"] = steps[0], round(time.time() - began, 1)
    check["keys"] = cmds.getAttr("keysFoundAll.out")
    check["touches"] = cmds.getAttr("touches.out")
    check["gate"] = cmds.getAttr("gateHingeW.ry")
    check["day"] = cmds.getAttr("dayTime.out")
    settle(3.0)
    if keep:
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / "mantis-maze-game.png"))
    walk((0, 0))
    mel.eval("rtInput -key w -down")
    for _ in range(80):
        step()
    mel.eval("rtInput -clear")
    check["won"] = cmds.getAttr("gameWon.out")
    settle(0.5)
    click(button("Stop"))
    check["stopped"] = not bool(mel.eval("rtPlaying"))
    after = {a: cmds.getAttr(a) for a in before}
    check["put_back"] = before == after
    check["before"], check["after"] = before, after
    # Built where a file stands in the way of the folder: refused, nothing half written.
    blocker = Path(builds) / "blocked"
    blocker.parent.mkdir(parents=True, exist_ok=True)
    blocker.write_text("a file")
    check["build_blocked"] = refused('rtBuild -noRuntime -output "%s"' % blocker)
    check["built"] = mel.eval('rtBuild -noRuntime -output "%s"' % builds)
    check["alive"] = True


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_MAZE_PROBE"]).write_text(json.dumps(check, default=str))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    builds = work / "builds"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_MAZE_PROBE=str(result), AZTEK_MAZE_SCENE=str(scene), AZTEK_MAZE_BUILDS=str(builds), AZTEK_ECHO="1",
               AZTEK_MODELS=str(work / "models"), AZTEK_MODEL_HOST="http://127.0.0.1:9")
    env.pop("MAYA_PROJECT", None)
    env.pop("MAYA_PROJECTS_DIR", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_MAZE_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=2400, stderr=subprocess.PIPE, text=True)
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") or "Traceback" in l]
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\n%s" % (done.returncode, done.stderr[-2000:])}
    print(json.dumps(got, indent=1))
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got
    assert got["two_screens"], "the screen is not 3840 wide: run under xvfb-run -s '-screen 0 3840x1080x24'"
    assert got["nodes"] > 40, got["nodes"]
    assert got["playing"] and got["stopped"], got
    for wrong in ("stop_idle", "play_twice", "build_playing", "build_blocked"):
        print(wrong, got[wrong])
    assert got["build_playing"].startswith("refused") and got["build_blocked"].startswith("refused"), got
    assert got["keys"] == 3 and got["touches"] == 0 and got["gate"] > 80 and got["won"] == 1, "not out of the maze: %r" % got
    assert got["put_back"], "Stop put the scene back: %r" % got
    unexpected = [e for e in errors if "rtPlay" not in e and "rtStop" not in e and "rtBuild" not in e]
    assert not unexpected, "errors in the Script Editor:\n" + "\n".join(unexpected)

    # The build, on its own: its textures beside it, the launcher run with this bundle as `aztek`.
    game = builds / "out_of_the_hedge_maze"
    for name in ("ground.jpg", "grass.jpg", "planks.jpg", "rust.jpg", "bark.jpg", "brick.jpg", "cobbles.jpg", "wood.jpg", "sky_clear.hdr"):
        assert (game / "textures" / name).is_file(), name
    text = (game / "scene.ma").read_text()
    assert '"textures/ground.jpg"' in text
    shim = work / "bin"
    shim.mkdir()
    (shim / "aztek").write_text('#!/bin/sh\nexec "%s" "$@"\n' % app)
    (shim / "aztek").chmod(0o755)
    played = subprocess.Popen([str(game / "out_of_the_hedge_maze")], env=dict(env, PATH="%s:%s" % (shim, os.environ["PATH"])), cwd=work, stderr=subprocess.PIPE, text=True)
    try:
        # The window is the player once it carries the scene's name.
        wid = None
        for _ in range(180):
            time.sleep(1)
            assert played.poll() is None, "the build ended by itself: %s" % played.stderr.read()[-2000:]
            found = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "^out_of_the_hedge_maze$"], capture_output=True, text=True).stdout.split()
            if found:
                wid = found[-1]
                break
        assert wid, "the build opened no player window"
        subprocess.run(["xdotool", "windowmove", wid, "0", "0"])
        subprocess.run(["xdotool", "windowsize", wid, "1920", "1080"])
        # With no GPU the view draws in software, a frame can take a second or more, and a step is at most a tenth of
        # a second of play: the game goes in slow motion here, so the waits are long.
        time.sleep(20)
        subprocess.run(["xdotool", "mousemove", "960", "540", "click", "1"])
        subprocess.run(["xdotool", "windowfocus", "--sync", wid])
        # East along the south row, then north up the third column: D, then W.
        subprocess.run(["xdotool", "keydown", "d"])
        time.sleep(15)
        subprocess.run(["xdotool", "keyup", "d"])
        subprocess.run(["xdotool", "keydown", "w"])
        time.sleep(8)
        subprocess.run(["xdotool", "keyup", "w"])
        time.sleep(10)
        assert played.poll() is None, "the build ended while played: %s" % played.stderr.read()[-2000:]
        if pictures:
            subprocess.run(["import", "-window", "root", "-crop", "1920x1080+0+0", str(pictures / "mantis-maze-game-build.png")], check=True)
    finally:
        played.terminate()
        try:
            played.wait(timeout=20)
        except subprocess.TimeoutExpired:
            played.kill()
    print("build played and closed")
