#!/usr/bin/env python3
"""A stability pass over one context of the Context View, under Xvfb: every scene of the context, its examples
(`examples/mantis/<folder>`) and then its unit scenes (`tests/unit_scenes/<folder>`), is opened
and what can be pressed is pressed with the pointer and the keys (the buttons beside the nodes, a right click on each
node and every entry of the menu it opens, Tab and its first entry, a wire dragged from under a node to nothing and
onto another node, Delete, undo). It passes when Aztek is still there at the end, and prints every error line the
Script Editor got on the way, by scene, for a person to read: an error can be right (a model not downloaded yet).
Nothing is fetched from outside: downloads are pointed at an address nothing answers on, as with no network.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" context_stability.py build/Aztek/AppRun machine_learning ml [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
folder, context = sys.argv[2], sys.argv[3]
pictures = Path(sys.argv[4]).resolve() if len(sys.argv) > 4 else None
examples = Path(__file__).resolve().parents[2] / "examples/mantis"
units = Path(__file__).resolve().parents[2] / "tests/unit_scenes"

with tempfile.TemporaryDirectory(prefix="aztek_context_stability_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QMessageBox, QWidget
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


def one_scene(path):
    done = {"pressed": 0, "menus": 0, "entries": [], "notes": []}
    seen["dialogs"] = []
    cmds.file(str(path), o=True, f=True)
    cmds.contextView(context=os.environ["AZTEK_STABILITY_CONTEXT"])
    settle(1.0)
    c = canvas()
    xdotool("windowfocus", int(c.window().winId()))
    # An empty corner takes the focus, then everything is framed.
    click(c, c.width() - 40, c.height() - 40)
    key("a")
    found = buttons()
    done["buttons"] = len(found)
    # Every button beside a node, pressed twice: the second press meets whatever the first began.
    for b in found:
        for _ in range(2):
            near = [n for n in buttons() if abs(n[1] - b[1]) < 6 and abs(n[0] - b[0]) < 40]
            if not near:
                break
            click(c, (near[0][0] + near[0][2]) / 2, (near[0][1] + near[0][3]) / 2)
            done["pressed"] += 1
            settle(0.6)
    settle(1.0)
    # A right click on each node, found by its ports, and every entry of its menu, one opening each.
    done["nodes"] = len(nodes())
    for n in nodes()[:8]:
        x, y = n[0], n[1]
        note = while_up(close_it)
        right_click(x, y)
        if note["menu"]:
            done["menus"] += 1
        for i in range(min(len(note["entries"]), 12)):
            n = while_up(press_entry(i))
            right_click(x, y)
            if "pressed" in n:
                done["entries"].append(n["pressed"])
            settle(0.6)
    # A right click on nothing, and Tab with its first entry.
    note = while_up(close_it)
    right_click(c.width() - 60, c.height() - 60)
    done["empty_menu"] = len(note["entries"])
    click(c, c.width() - 40, c.height() - 40)
    note = while_up(lambda m, n: xdotool("key", "Return"))
    key("Tab")
    settle(1.0)
    done["tab_menu"] = note["menu"]
    # A wire pulled from under the first node to nothing, with the first entry of what is offered, then a wire
    # dropped on the next node.
    now = nodes()
    if now:
        first = now[0]
        x, y = first[0], first[3]
        note = while_up(press_entry(0))
        drag(x, y, min(x + 260, c.width() - 30), min(y + 200, c.height() - 30))
        done["drag_offers"] = note["entries"][:6]
        now = nodes()
        if len(now) > 1:
            x, y = now[0][0], now[0][3]
            n = now[1]
            note = while_up(press_entry(0))
            drag(x, y, n[0], n[1])
            done["drop_offers"] = note["entries"][:6]
    # A box over everything, Delete, and undo by the command until the scene has its nodes again.
    click(c, c.width() - 40, c.height() - 40)
    drag(20, 60, c.width() - 80, c.height() - 80)
    key("Delete")
    settle(0.5)
    for _ in range(40):
        try:
            cmds.undo()
        except Exception:
            break
    settle(0.5)
    done["dialogs"] = sorted(set(seen["dialogs"]))
    if keep:
        screen("stability_" + path.stem)
    # Whatever was started is ended with the scene.
    cmds.file(new=True, force=True)
    settle(0.5)
    return done


try:
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    if QApplication.primaryScreen().size().width() >= 3840:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    # Script outputs run in __main__, where this runs too: a name of this pass's own that a scene's script will not
    # take for itself (an example's script sets `path`).
    _stability_scenes = [p for root in (examples, Path(os.environ["AZTEK_STABILITY_UNITS"])) for p in sorted(q for ext in (".ma", ".aza", ".azb") for q in (root / os.environ["AZTEK_STABILITY_FOLDER"]).glob(os.environ.get("AZTEK_STABILITY_SCENES", "*") + ext) if q.suffix == ".ma" or not q.with_suffix(".ma").exists())]
    for _stability_scene in _stability_scenes:
        print("// stability: " + _stability_scene.stem + " //", file=sys.stderr, flush=True)
        check["scenes"][_stability_scene.stem] = one_scene(_stability_scene)
        Path(os.environ["AZTEK_CONTEXT_PROBE"]).write_text(json.dumps(check))
    check["finished"] = True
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
               AZTEK_STABILITY_FOLDER=folder, AZTEK_STABILITY_CONTEXT=context, AZTEK_STABILITY_UNITS=str(units),
               AZTEK_MODELS=str(work / "models"), AZTEK_MODEL_HOST="http://127.0.0.1:9")
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    # AZTEK_STABILITY_SCENES narrows the scenes by name (a glob, `mocap_*`). Every entry of every node's menu is
    # pressed, which takes minutes a scene on a slow machine: a scene is allowed 10 minutes. What Aztek writes goes to
    # a file as it comes, so a pass that runs out of time still says where it was.
    # A unit scene's .aza and .azb kept beside its .ma are the same scene, pressed once as the .ma.
    scenes = [p for root in (examples, units) for p in sorted(q for ext in (".ma", ".aza", ".azb") for q in (root / folder).glob(os.environ.get("AZTEK_STABILITY_SCENES", "*") + ext) if q.suffix == ".ma" or not q.with_suffix(".ma").exists())]
    assert scenes, "no scenes in %s or %s" % (examples / folder, units / folder)
    log = work / "aztek.log"
    with open(log, "w") as out:
        try:
            done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=str(work), timeout=600 * len(scenes) + 300, stderr=out)
        except subprocess.TimeoutExpired:
            tail = log.read_text(errors="replace").splitlines()[-25:]
            raise AssertionError("Aztek did not finish in time; the last lines it wrote:\n" + "\n".join(tail))
    done.stderr = log.read_text(errors="replace")
    got = json.loads(result.read_text()) if result.exists() else {"scenes": {}}
    # The error lines, under the scene they came in.
    scene, errors, fell = "before the first scene", {}, []
    for line in done.stderr.splitlines():
        if line.startswith("// stability: "):
            scene = line[len("// stability: "):-3]
        elif line.startswith("// Error") or line.startswith("# Error"):
            errors.setdefault(scene, [])
            if line not in errors[scene]:
                errors[scene].append(line)
        elif "panicked at" in line or "Segmentation fault" in line or "core dumped" in line:
            fell.append("%s: %s" % (scene, line))
    for name in [s.stem for s in scenes]:
        did = got["scenes"].get(name)
        print("%s: %s" % (name, json.dumps(did) if did else "NOT REACHED"))
        for line in errors.get(name, []):
            print("    " + line[:300])
    assert not fell, "Aztek stopped on an error inside it: %r" % fell
    assert done.returncode == 0, "Aztek ended with code %s in %s" % (done.returncode, scene)
    assert "failed" not in got, got["failed"]
    assert got.get("finished") and len(got["scenes"]) == len(scenes), "the pass stopped in %s" % scene
print("Stability pass over %s (%d scenes) ended with Aztek still there." % (folder, len(scenes)))
