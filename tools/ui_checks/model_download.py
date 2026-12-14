#!/usr/bin/env python3
"""Check a model's download from the Context View's Download button, under Xvfb: the Script Editor's lines while it
runs, the node's file set with no further click, the button gone, and the small window at the end.
Nothing comes from outside: a server in this script stands in for the hub and hands out a made-up model slowly.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" model_download.py build/Aztek/AppRun [folder for pictures]."""
import http.server
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile
import threading
import time


app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "examples/mantis"

# A safetensors file of one tensor, so the node can read what it is once it is here.
COUNT = 1_500_000
header = json.dumps({"weights": {"dtype": "F32", "shape": [COUNT], "data_offset": [0, 4 * COUNT]}}).encode()
header += b" " * (-len(header) % 8)
FILES = {
    "config.json": json.dumps({"model_type": "llama"}).encode(),
    "tokenizer.json": b"{}",
    "model.safetensors": struct.pack("<Q", len(header)) + header + bytes(4 * COUNT),
}
SECONDS = 10.0
asked = []


class Hub(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"

    def log_message(self, *a):
        pass

    def body(self):
        name = self.path.rsplit("/", 1)[-1]
        if "/resolve/main/" not in self.path or name not in FILES:
            self.send_error(404)
            return None
        data = FILES[name]
        self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        return data

    def do_HEAD(self):
        self.body()

    def do_GET(self):
        data = self.body()
        if data is None:
            return
        asked.append(self.path)
        piece = 32 * 1024
        pause = SECONDS * piece / len(FILES["model.safetensors"])
        for at in range(0, len(data), piece):
            self.wfile.write(data[at:at + piece])
            self.wfile.flush()
            if len(data) > piece:
                time.sleep(pause)


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Hub)
threading.Thread(target=server.serve_forever, daemon=True).start()

with tempfile.TemporaryDirectory(prefix="aztek_model_download_") as directory:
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


def boxes():
    return [w for w in QApplication.topLevelWidgets() if isinstance(w, QMessageBox) and w.objectName() == "modelFetchedBox" and w.isVisible()]


check = {}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    wide = QApplication.primaryScreen().size().width() >= 3840
    if wide:
        # The application on the left screen, the Context View filling the right one.
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    cmds.file(str(examples / "machine_learning/a_download_to_watch.ma"), o=True, f=True)
    cmds.contextView(context="ml")
    cmds.ScriptEditor()
    settle(1.0)
    if wide:
        # The Script Editor under the view, clear of the menus.
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                place(w, 330, 560, 900, 400)
    settle(1.0)
    before = buttons()
    check["buttons_before"] = [round(b[2] - b[0]) for b in before]
    check["file_before"] = cmds.getAttr("smol.file") or ""
    screen("model_download_1_before")
    # Download is the wider of the two buttons, on the model; Run is on the question.
    download = max(before, key=lambda b: b[2] - b[0])
    click(canvas(), (download[0] + download[2]) / 2, (download[1] + download[3]) / 2)
    start = time.time()
    check["said"] = []
    shot = False
    # Nothing more is pressed and no command is run but the look at the node's file.
    while time.time() - start < 90:
        settle(0.5)
        check["said"].append(cmds.modelFetch("smollm2-135m", status=True))
        if not shot and time.time() - start > 5:
            screen("model_download_2_going")
            shot = True
        if cmds.getAttr("smol.file"):
            break
    check["took"] = round(time.time() - start, 1)
    settle(1.0)
    check["file_after"] = cmds.getAttr("smol.file") or ""
    check["summary"] = cmds.getAttr("smol.summary") or ""
    check["buttons_after"] = [round(b[2] - b[0]) for b in buttons()]
    found = boxes()
    check["boxes"] = [[b.windowTitle(), b.text(), b.isModal()] for b in found]
    screen("model_download_3_done")
    if found:
        ok = found[0].button(QMessageBox.Ok)
        click(ok, ok.width() / 2, ok.height() / 2)
        settle(0.5)
    check["boxes_after_ok"] = len(boxes())
    screen("model_download_4_after_ok")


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
    models = work / "models"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_EXAMPLES=str(examples), AZTEK_ECHO="1",
               AZTEK_MODELS=str(models), AZTEK_MODEL_HOST="http://127.0.0.1:%d" % server.server_address[1])
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, check=True, timeout=300, stderr=subprocess.PIPE, text=True)
    got = json.loads(result.read_text())
    assert "failed" not in got, got["failed"]
    folder = models / "HuggingFaceTB--SmolLM2-135M-Instruct"
    said = [l for l in done.stderr.splitlines() if l.startswith("// modelFetch: ") or l.startswith("// Error: modelFetch: ")]
    if pictures:
        (pictures / "model_download_script_editor_lines.txt").write_text("\n".join(said) + "\n")
    name = "SmolLM2 135M Instruct (smollm2-135m)"
    going = [int(m.group(1)) for m in (re.fullmatch(r"// modelFetch: %s: \d+ [KM]B of 6 MB, (\d+)%% //" % re.escape(name), l) for l in said) if m]
    assert len(got["buttons_before"]) == 2 and got["file_before"] == "", "a model not fetched and a question, each with its button: %r" % got
    assert len(going) >= 3 and going == sorted(going), "lines keep coming while it downloads, the amount rising: %r" % said
    assert said[-1] == "// modelFetch: %s: downloaded, 6 MB in %s //" % (name, folder), "the last line says it is here: %r" % said[-3:]
    assert got["file_after"] == str(folder), "the node's file is set with no further click: %r" % got
    assert got["summary"].startswith("2M parameters, 6 MB, "), "and the node has read what it is: %r" % got["summary"]
    assert len(got["buttons_after"]) == 2 and max(got["buttons_after"]) < max(got["buttons_before"]) - 8, "Download has given way to the shorter Read: %r" % got
    assert got["boxes"] == [["Model Download", name + " downloaded successfully.", False]], "one small window says so: %r" % got["boxes"]
    assert got["boxes_after_ok"] == 0, "and OK closes it: %r" % got
    assert any(s.startswith("fetching ") for s in got["said"]), "modelFetch -status answered meanwhile: %r" % got["said"][:5]
    assert sorted(p.rsplit("/", 1)[-1] for p in asked) == sorted(FILES), "each file fetched once: %r" % asked
    assert "mlPoll" not in "".join(l for l in done.stderr.splitlines() if not l.startswith("//")), "no mlPoll shows in the history"
print("Model download passed: %d lines in %s s." % (len(said), got["took"]))
