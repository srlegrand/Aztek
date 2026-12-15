#!/usr/bin/env python3
"""Compute's mpi mode from the interface, under Xvfb on two screens, with xdotool for every click and Open MPI's own
mpirun. `open_mpi_on_this_machine`: right-click on each node until the job's menu (it has Show Plan), then Run; the
ranks write which rank they were into data/ and the cache's four parts are written. Run a second time. Then the
wrong way, `more_ranks_than_hosts`: Show Plan, and Run with hosts that do not exist here, which fails with an error
line and leaves Aztek and the scene as they were.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" mpi_run.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "tests/unit_scenes"

with tempfile.TemporaryDirectory(prefix="aztek_mpi_run_") as directory:
    work = Path(directory)
    start_in = work / "started_here"
    start_in.mkdir()
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import sys
import time
from pathlib import Path
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
examples = Path(os.environ["AZTEK_CONTEXT_EXAMPLES"])
keep = os.environ.get("AZTEK_CONTEXT_PICTURES")
BUTTON = (232, 200, 110)
PORT = (206, 206, 206)


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def canvas():
    return next(c for c in window.findChildren(QWidget, "contextCanvas") if c.isVisible())


def screen(name):
    # The whole display: both halves of a two-screen desk, and any small window on top.
    if keep:
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (name + ".png")))


def buttons():
    # Each button as (left, top, right, bottom) in the canvas's own units, left to right.
    image = canvas().grab().toImage().convertToFormat(QImage.Format_RGB888)
    data, line, want = bytes(image.constBits()), image.bytesPerLine(), bytes(BUTTON)
    boxes = []
    for y in range(image.height()):
        row = data[y * line:y * line + image.width() * 3]
        x = 0
        while x < image.width():
            if row[x * 3:x * 3 + 3] == want:
                start = x
                while x < image.width() and row[x * 3:x * 3 + 3] == want:
                    x += 1
                for box in boxes:
                    if start <= box[2] + 4 and x - 1 >= box[0] - 4 and box[1] - 2 <= y <= box[3] + 2:
                        box[0], box[1], box[2], box[3] = min(box[0], start), min(box[1], y), max(box[2], x - 1), max(box[3], y)
                        break
                else:
                    boxes.append([start, y, x - 1, y])
            else:
                x += 1
    ratio = image.width() / max(1, canvas().width())
    return sorted(tuple(v / ratio for v in box) for box in boxes if box[2] - box[0] > 12 and box[3] - box[1] > 6)


def nodes():
    # Each node as (centre x, centre y, upper port y, lower port y) in the canvas's own units, top row first. A node
    # is found by its two port dots, one above the other, with the node's body between them (not the background,
    # which is what lies between the lower dot of one node and the upper dot of the next).
    image = canvas().grab().toImage().convertToFormat(QImage.Format_RGB888)
    data, line, w, h = bytes(image.constBits()), image.bytesPerLine(), image.width(), image.height()
    want = bytes(PORT)

    def px(x, y):
        return data[y * line + x * 3:y * line + x * 3 + 3]

    counts = {}
    for y in range(0, h, 7):
        for x in range(0, w, 7):
            k = px(x, y)
            counts[k] = counts.get(k, 0) + 1
    background = max(counts, key=counts.get)
    # A dot is drawn smooth, so its pixels of the exact grey come in pieces: those within a dot's width of each other
    # are one dot, at their middle.
    pieces = []
    for y in range(h):
        row = data[y * line:y * line + w * 3]
        x = row.find(want)
        while x != -1:
            if x % 3 == 0:
                cx = x // 3
                for d in pieces:
                    if abs(d[0] / d[2] - cx) <= 12 and abs(d[1] / d[2] - y) <= 12:
                        d[0], d[1], d[2] = d[0] + cx, d[1] + y, d[2] + 1
                        break
                else:
                    pieces.append([cx, y, 1])
            x = row.find(want, x + 3)
    dots = [(round(d[0] / d[2]), round(d[1] / d[2])) for d in pieces]
    found = []
    for a in dots:
        below = sorted((b for b in dots if abs(b[0] - a[0]) <= 4 and 20 < b[1] - a[1] < 200), key=lambda b: b[1])
        if not below:
            continue
        b = below[0]
        mid = (a[1] + b[1]) // 2
        if 25 <= a[0] < w - 25 and px(a[0] - 25, mid) != background and px(a[0] + 25, mid) != background:
            found.append((a[0], mid, a[1], b[1]))
    ratio = w / max(1, canvas().width())
    return sorted((tuple(v / ratio for v in n) for n in found), key=lambda n: (n[1], n[0]))


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def click(widget, x, y):
    # A real click from the pointer, at a place in a widget.
    from PySide6.QtCore import QPoint
    at = widget.mapToGlobal(QPoint(int(x), int(y)))
    xdotool("mousemove", at.x(), at.y())
    settle(0.2)
    xdotool("click", 1)
    settle(0.3)


def place(widget, x, y, w, h):
    # A window put where it is wanted, as a hand would with no window manager to ask.
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)



from PySide6.QtCore import QTimer
from PySide6.QtWidgets import QDialog, QMenu

check = {"scenes": {}}
seen = {"dialogs": [], "popup": None, "since": 0.0}


def popup():
    return QApplication.activePopupWidget()


def janitor():
    # A menu or a small window waits for an answer inside the press that opened it, so nothing after that press runs
    # until it is closed. This runs on a timer all through the pass and closes, as a person would, any small window
    # that is up and any menu left up for more than two seconds.
    for w in QApplication.topLevelWidgets():
        if w.isVisible() and isinstance(w, QDialog) and w is not canvas().window() and w is not window:
            seen["dialogs"].append(w.windowTitle() or w.objectName())
            w.close()
    p = popup()
    if p is None:
        seen["popup"] = None
    elif seen["popup"] is not p:
        seen["popup"], seen["since"] = p, time.time()
    elif time.time() - seen["since"] > 2.0:
        p.close()


sweep = QTimer()
sweep.timeout.connect(janitor)
sweep.start(250)


def key(name):
    xdotool("key", name)
    settle(0.4)


def while_up(what, after=0.7):
    # Does something to the menu a press is about to open, while it is up: what(menu, note). The note says what
    # was met, for the press's caller to read once the menu has closed.
    note = {"menu": False, "entries": []}

    def fire():
        m = popup()
        if isinstance(m, QMenu):
            note["menu"] = True
            note["entries"] = [a.text() for a in m.actions() if not a.isSeparator() and a.isEnabled()]
            what(m, note)
        elif m is not None:
            note["menu"] = True
            what(m, note)
    QTimer.singleShot(int(after * 1000), fire)
    return note


def press_entry(i):
    # Presses the i-th entry of the menu with the pointer.
    def press(menu, note):
        if not isinstance(menu, QMenu):
            return
        entries = [a for a in menu.actions() if not a.isSeparator() and a.isEnabled()]
        if i >= len(entries) or "Build" in entries[i].text():
            # Past the end, or an entry that opens the system's file dialog (left for a hand): the menu is closed.
            menu.close()
            return
        note["pressed"] = entries[i].text()
        g = menu.mapToGlobal(menu.actionGeometry(entries[i]).center())
        xdotool("mousemove", g.x(), g.y())
        xdotool("click", 1)
    return press


def close_it(menu, note):
    menu.close()


def at(x, y):
    from PySide6.QtCore import QPoint
    p = canvas().mapToGlobal(QPoint(int(x), int(y)))
    return p.x(), p.y()


def right_click(x, y):
    gx, gy = at(x, y)
    xdotool("mousemove", gx, gy)
    settle(0.2)
    xdotool("click", 3)
    settle(1.2)


def drag(x0, y0, x1, y1):
    a, b = at(x0, y0), at(x1, y1)
    xdotool("mousemove", a[0], a[1])
    settle(0.2)
    xdotool("mousedown", 1)
    for step in range(1, 7):
        xdotool("mousemove", a[0] + (b[0] - a[0]) * step // 6, a[1] + (b[1] - a[1]) * step // 6)
        settle(0.05)
    xdotool("mouseup", 1)
    settle(1.2)



def press_named(label):
    def press(menu, note):
        if not isinstance(menu, QMenu):
            return
        for a in menu.actions():
            if a.text() == label and a.isEnabled():
                note["pressed"] = label
                g = menu.mapToGlobal(menu.actionGeometry(a).center())
                xdotool("mousemove", g.x(), g.y())
                xdotool("click", 1)
                return
        menu.close()
    return press


def job_menu(label):
    # Right-click on each node in turn until the one whose menu has Show Plan: that is the job's. Presses label there.
    for n in nodes():
        note = while_up(press_named(label))
        right_click(n[0], n[1])
        settle(1.0)
        if "Show Plan" in note["entries"]:
            return note
    return None


def wait_for(test, seconds):
    end = time.time() + seconds
    while time.time() < end and not test():
        settle(0.5)
    return test()


def opened(name):
    cmds.file(str(examples / ("compute/" + name + ".ma")), o=True, f=True)
    cmds.contextView(context="compute")
    settle(2.0)


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    if QApplication.primaryScreen().size().width() >= 3840:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    root = Path(cmds.workspace(q=True, rootDirectory=True))
    check["project"] = str(root)
    opened("open_mpi_on_this_machine")
    screen("mpi_1_opened")
    note = job_menu("Run")
    check["job_menu"] = note
    data, cache = root / "data", root / "cache"
    check["ran"] = wait_for(lambda: (data / "stack_rank.txt").exists(), 120)
    check["ranks"] = {p.name: p.read_text().strip() for p in sorted(data.glob("*_rank.txt"))}
    check["cache"] = sorted(p.name for p in cache.glob("crateCache.*.abc"))
    check["runs"] = list(cmds.computePlan("mpiJob", runs=True) or [])
    cmds.contextView(context="compute")
    settle(1.0)
    screen("mpi_2_run")
    # Twice: a second run of its own, beside the first.
    for p in data.glob("*_rank.txt"):
        p.unlink()
    job_menu("Run")
    check["ran_again"] = wait_for(lambda: (data / "stack_rank.txt").exists(), 120)
    check["runs_after"] = len(cmds.computePlan("mpiJob", runs=True) or [])
    # The wrong way: hosts that are not here.
    opened("more_ranks_than_hosts")
    check["plan_menu"] = job_menu("Show Plan")
    settle(1.0)
    check["plan"] = list(cmds.computePlan("rankJob") or [])
    job_menu("Run")
    settle(3.0)
    check["after_fail"] = {"nodes": len(cmds.contextView(context="compute", nodes=True) or []), "ball": cmds.objExists("ball")}
    screen("mpi_3_hosts_not_here")


check = {}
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
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_EXAMPLES=str(examples), AZTEK_ECHO="1",
               OMPI_ALLOW_RUN_AS_ROOT="1", OMPI_ALLOW_RUN_AS_ROOT_CONFIRM="1")
    env.pop("MAYA_PROJECT", None)
    env.pop("MAYA_PROJECTS_DIR", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    run = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=start_in, timeout=1500, stderr=subprocess.PIPE, text=True)
    echo = run.stderr
    assert result.exists(), "Aztek ended with %d before the check was done:\n%s" % (run.returncode, echo[-4000:])
    got = json.loads(result.read_text())
    print(json.dumps(got, indent=1))
    assert run.returncode == 0, "Aztek ended with %d:\n%s" % (run.returncode, echo[-3000:])
    assert "failed" not in got, got["failed"]
    assert got["job_menu"] and got["job_menu"].get("pressed") == "Run", got
    assert got["ran"] and got["ran_again"], "the ranks wrote their notes"
    assert got["ranks"] == {"stack_rank.txt": "rank 0 of 2", "whichRank_rank.txt": "rank 0 of 2"}, got["ranks"]
    assert got["cache"] == ["crateCache.1-5.abc", "crateCache.11-15.abc", "crateCache.16-20.abc", "crateCache.6-10.abc"], got["cache"]
    assert got["runs_after"] == len(got["runs"]) + 1, "a second run has a folder of its own"
    assert got["plan"][0].startswith("mpirun -np 8 --host render01:4,render02:4 "), got["plan"]
    assert "rankJob: 1 of 1 failed: 0 (exit" in echo, "the failed run is an error line"
    assert got["after_fail"]["ball"], got
    left = sorted(str(p.relative_to(start_in)) for p in start_in.rglob("*") if p.is_file())
    assert left == [], "nothing is written where Aztek was started: %r" % left
print("mpi from the interface passed: Run twice under a real mpirun, Show Plan, and hosts that are not here.")
