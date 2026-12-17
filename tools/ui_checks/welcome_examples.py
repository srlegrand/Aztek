#!/usr/bin/env python3
"""Check the Welcome screen's list of examples (plan item 9d3), under Xvfb. It lists every example the gallery shows,
by the same titles, under the same headings and in the same order, the README's first under Start here; a Mantis
example opened from it opens into its context, as from the gallery, and one of Aztek's own leaves the Context View as
it was. The wrong ways: a heading double-clicked, an example whose file has gone since the list was made, an example
asked for over unsaved changes and the question cancelled, the same example opened twice, the Welcome screen asked
for twice. Browse with pictures opens the gallery, whose Open still opens into the context.
Usage: xvfb-run -a -s "-screen 0 1920x1080x24" welcome_examples.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "examples"

with tempfile.TemporaryDirectory(prefix="aztek_welcome_examples_") as directory:
    work = Path(directory)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import time
from pathlib import Path
from PySide6.QtCore import Qt, QTimer
from PySide6.QtGui import QAction
from PySide6.QtWidgets import QApplication, QDialog, QMessageBox, QPushButton, QTabBar, QTreeWidget, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
keep = os.environ.get("AZTEK_WELCOME_PICTURES")
check = {}


def settle(seconds=0.5):
    end = time.time() + seconds
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)


def welcomes():
    return [w for w in QApplication.topLevelWidgets() if w.objectName() == "welcome" and w.isVisible()]


def welcome():
    mel.eval("appHome -e -visible 1")
    settle(0.8)
    shown = welcomes()
    assert shown, "the Welcome screen did not open"
    return shown[0]


def tree(d):
    return d.findChild(QTreeWidget, "homeLearning")


# Through the model's indexes: PySide can hand back a stale wrapper for a tree item made where a deleted one was.
def listed(d):
    m = tree(d).model()
    out = []
    for g in range(m.rowCount()):
        group = m.index(g, 0)
        for i in range(m.rowCount(group)):
            it = m.index(i, 0, group)
            out.append({"heading": group.data(), "title": it.data(), "path": it.data(Qt.UserRole) or "",
                        "context": it.data(Qt.UserRole + 2) or "", "script": bool(it.data(Qt.UserRole + 1))})
    return out


def find(d, path):
    m = tree(d).model()
    for g in range(m.rowCount()):
        group = m.index(g, 0)
        for i in range(m.rowCount(group)):
            if m.index(i, 0, group).data(Qt.UserRole) == path:
                return m.index(i, 0, group)
    raise AssertionError("not listed: " + path)


def headings(d):
    m = tree(d).model()
    return [m.index(g, 0).data() for g in range(m.rowCount())]


def shown_context():
    bars = [b for b in window.findChildren(QTabBar, "contextTabs")]
    for top in QApplication.topLevelWidgets():
        bars += top.findChildren(QTabBar, "contextTabs")
    for b in bars:
        if b.isVisible() and b.currentIndex() >= 0:
            return b.tabData(b.currentIndex())
    return None


def scene():
    return cmds.file(q=True, sceneName=True) or ""


def activate(d, index):
    # As a double-click or Return does: the view's activated, which the tree passes on as itemActivated.
    tree(d).activated.emit(index)
    settle(1.5)


def run():
    cmds.file(new=True, force=True)
    d = welcome()
    rows = listed(d)
    check["rows"] = rows
    check["headings"] = headings(d)
    if keep:
        d.resize(1100, 760)
        d.move(40, 40)
        settle(0.5)
        t = tree(d)
        for g in range(3):
            t.expand(t.model().index(g, 0))
        settle(0.5)
        d.grab().save(str(Path(keep) / "mantis-welcome-examples.png"))

    # Asked for twice, one Welcome screen.
    mel.eval("appHome -e -visible 1")
    settle(0.5)
    check["welcomes_after_twice"] = len(welcomes())
    d = welcomes()[0]

    # Closed and opened again at once from Help, before the close has gone round the core: it stays up.
    help_item = next(a for a in window.findChildren(QAction) if a.text() == "Welcome Screen")
    d.close()
    help_item.trigger()
    settle(1.0)
    check["reopened_at_once"] = {"up": len(welcomes()), "query": bool(mel.eval("appHome -q -visible"))}
    d = welcome()

    # A heading does nothing and leaves the Welcome screen up.
    activate(d, tree(d).model().index(0, 0))
    check["heading_left_open"] = bool(welcomes())
    check["heading_scene"] = scene()

    # One example from each Mantis folder, and one of Aztek's own; each twice.
    firsts = {}
    for r in rows:
        if r["script"]:
            continue
        key = r["context"] or "none"
        firsts.setdefault(key, r)
    opened = []
    mel.eval("contextView -context scene")
    settle(0.5)
    for key, r in sorted(firsts.items()):
        for time_ in (1, 2):
            cmds.file(new=True, force=True)
            mel.eval("contextView -context scene")
            settle(0.5)
            d = welcome()
            activate(d, find(d, r["path"]))
            opened.append({"path": r["path"], "want": r["context"] or "scene", "scene": scene(),
                           "context": shown_context(), "welcome_closed": not welcomes(), "time": time_})
    check["opened"] = opened

    # The file gone since the list was made: the scene before stays, and so does its context.
    cmds.file(new=True, force=True)
    cmds.polyCube(name="keptCube")
    cmds.file(rename=str(Path(os.environ["AZTEK_WELCOME_WORK"]) / "before.ma"))
    cmds.file(save=True, type="mayaAscii")
    mel.eval("contextView -context scene")
    settle(0.5)
    d = welcome()
    mantis = next(r for r in rows if r["context"] == "simulation")
    gone_path = str(Path(os.environ["AZTEK_WELCOME_WORK"]) / "gone_since.ma")
    tree(d).model().setData(find(d, mantis["path"]), gone_path, Qt.UserRole)
    activate(d, find(d, gone_path))
    check["gone"] = {"scene": scene(), "cube": cmds.objExists("keptCube"), "context": shown_context()}

    # Unsaved changes, the question cancelled: nothing opens and the Welcome screen stays.
    cmds.polySphere(name="unsavedSphere")
    d = welcome()
    answered = []

    def cancel():
        box = QApplication.activeModalWidget()
        if isinstance(box, QMessageBox):
            answered.append(box.text())
            b = next((b for b in box.buttons() if b.text().replace("&", "") == "Cancel"), None)
            (b.click() if b else box.reject())
        elif box is not None:
            answered.append(type(box).__name__)
            box.reject()
        else:
            QTimer.singleShot(200, cancel)

    QTimer.singleShot(300, cancel)
    activate(d, find(d, mantis["path"]))
    check["cancelled"] = {"asked": answered, "sphere": cmds.objExists("unsavedSphere"), "scene": scene(),
                          "welcome_open": bool(welcomes())}

    # Browse with pictures: the gallery, whose Open opens into the context too.
    cmds.file(new=True, force=True)
    d = welcome()
    d.findChild(QPushButton, "homeExamplesBrowse").click()
    settle(1.5)
    galleries = [w for w in QApplication.topLevelWidgets() if w.objectName() == "examplesGallery" and w.isVisible()]
    check["gallery"] = {"shown": bool(galleries), "welcome_closed": not welcomes()}
    if galleries:
        card = next(c for c in galleries[0].findChildren(QWidget, "exampleCard") if c.property("examplePath") == mantis["path"])
        next(b for b in card.findChildren(QPushButton) if b.text() == "Open").click()
        settle(1.5)
        check["gallery"]["scene"] = scene()
        check["gallery"]["context"] = shown_context()
        galleries[0].close()
    check["alive"] = True


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_WELCOME_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")

    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_WELCOME_PROBE=str(result), AZTEK_WELCOME_WORK=str(work), AZTEK_ECHO="1", AZTEK_MODELS=str(work / "models"),
               AZTEK_MODEL_HOST="http://127.0.0.1:9")
    env.pop("MAYA_PROJECT", None)
    env.pop("MAYA_PROJECTS_DIR", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_WELCOME_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=900, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\n%s" % (done.returncode, done.stderr[-2000:])}
    print(json.dumps({k: v for k, v in got.items() if k != "rows"}, indent=1))
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got

    # The same examples as the gallery, by the same titles, the README's first.
    def words(name):
        kept = {"ik": "IK", "fk": "FK", "uv": "UV", "uvs": "UVs", "usd": "USD", "nurbs": "NURBS", "hdri": "HDRI"}
        out = [kept.get(w.lower(), w) for w in name.split("_") if w]
        s = " ".join(out)
        return s[:1].upper() + s[1:]

    want = {}
    for ma in examples.rglob("*.ma"):
        rel = ma.relative_to(examples)
        if ma.name.startswith("ref_") or rel.parts[0] in ("tools", "scripts", "textures"):
            continue
        title, order = None, None
        about = ma.with_suffix(".txt")
        if about.exists():
            for line in about.read_text().splitlines():
                k, _, v = line.partition(":")
                if k.strip().lower() == "title" and v.strip():
                    title = v.strip()
                if k.strip().lower() == "order" and v.strip().isdigit():
                    order = int(v.strip())
        want[ma.resolve().as_posix()] = (title or words(ma.stem), order, rel.parent.as_posix())
    rows = [r for r in got["rows"] if not r["script"]]
    have = {Path(r["path"]).resolve().as_posix(): r for r in rows}
    # The examples folder the program uses may be a copy: match by the path under examples/.
    def under(p):
        p = Path(p).as_posix()
        return p[p.rindex("/examples/") + len("/examples/"):] if "/examples/" in p else p
    have = {under(k): v for k, v in have.items()}
    want = {under(k): v for k, v in want.items()}
    assert sorted(have) == sorted(want), "listed but not an example: %s; an example not listed: %s" % (
        sorted(set(have) - set(want)), sorted(set(want) - set(have)))
    for k, (title, order, section) in want.items():
        assert have[k]["title"] == title, "%s is listed as %r, the gallery's title is %r" % (k, have[k]["title"], title)
        if order is not None:
            assert have[k]["heading"] == "Start here", "%s has an order and is not under Start here" % k
        if section.startswith("mantis/"):
            assert have[k]["context"], "%s opens into no context" % k
    assert got["headings"][0] == "Start here", got["headings"]
    assert any(h.startswith("Mantis / ") for h in got["headings"]), got["headings"]

    assert got["welcomes_after_twice"] == 1, got["welcomes_after_twice"]
    assert got["reopened_at_once"] == {"up": 1, "query": True}, "closed and opened at once: %r" % got["reopened_at_once"]
    assert got["heading_left_open"] and not got["heading_scene"], "a heading opened something"
    contexts = {o["want"] for o in got["opened"]}
    assert {"scene", "geometry", "simulation", "rig", "materials", "lighting", "compute", "compositing", "ml", "realtime"} <= contexts, contexts
    for o in got["opened"]:
        assert Path(o["scene"]).name == Path(o["path"]).name, "did not open: %r" % o
        assert o["context"] == o["want"], "opened into the wrong context: %r" % o
        assert o["welcome_closed"], "the Welcome screen stayed up: %r" % o
    gone = got["gone"]
    assert gone["cube"] and Path(gone["scene"]).name == "before.ma" and gone["context"] == "scene", "a file gone: %r" % gone
    c = got["cancelled"]
    assert c["asked"] and c["sphere"] and Path(c["scene"]).name == "before.ma" and c["welcome_open"], "cancelled: %r" % c
    g = got["gallery"]
    assert g["shown"] and g["welcome_closed"], g
    assert Path(g["scene"]).name == Path(next(r for r in rows if r["context"] == "simulation")["path"]).name and g["context"] == "simulation", g
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error") and "gone_since" not in l]
    assert not errors, "errors in the Script Editor:\n" + "\n".join(errors)
    print("Welcome examples passed: %d examples listed, %d opened." % (len(rows), len(got["opened"])))
