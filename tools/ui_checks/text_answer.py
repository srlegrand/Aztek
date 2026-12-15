#!/usr/bin/env python3
"""Check a text answer from the Context View's Run button, under Xvfb: the example `ask_a_small_model` is opened, its
model read from the models folder with Download, the question run with Run, and the answer must be in the Script
Editor as a comment line with the node's name, in the node's `text`, and in no file: nothing is asked for and nothing
is written.
Nothing comes from outside and no real model is used: this script writes a stand-in where the catalog's smallest
model would be downloaded to. It has the layout of a llama text model and weights that make it recite one sentence
whatever it is asked, so the answer is known; the tokenizer, the network and the sampler that run it are the real ones.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" text_answer.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "tests/unit_scenes"

ANSWER = "Hinge, ball and universal."


def reciting_model(folder, words):
    """A model that says `words` and stops: each token leads to the next. The embedding is the identity, the one
    layer's weights are zero so it adds nothing, and the head maps a token to the one after it. A prompt's words are
    unknown to its tokenizer, so the answer starts at the first word."""
    folder.mkdir(parents=True)
    vocab = ["<unk>", "</s>"] + list(words)
    if len(vocab) % 2:
        vocab.append("<pad>")
    n, inner, last = len(vocab), 2, 1 + len(words)
    (folder / "tokenizer.json").write_text(json.dumps({
        "version": "1.0", "truncation": None, "padding": None, "added_tokens": [], "normalizer": None,
        "pre_tokenizer": {"type": "Whitespace"}, "post_processor": None, "decoder": None,
        "model": {"type": "WordLevel", "vocab": {w: i for i, w in enumerate(vocab)}, "unk_token": "<unk>"}}))
    (folder / "config.json").write_text(json.dumps({
        "model_type": "llama", "hidden_size": n, "intermediate_size": inner, "vocab_size": n, "num_hidden_layers": 1,
        "num_attention_heads": 1, "num_key_value_heads": 1, "rms_norm_eps": 1e-5, "rope_theta": 10000.0,
        "bos_token_id": 0, "eos_token_id": 1, "max_position_embeddings": 4096, "tie_word_embeddings": False}))
    identity = [1.0 if i // n == i % n else 0.0 for i in range(n * n)]
    head = [0.0] * (n * n)
    for now in range(n):
        following = 2 if now == 0 else now + 1 if 2 <= now < last else 1
        head[following * n + now] = 1.0
    layer = "model.layers.0."
    tensors = [("model.embed_tokens.weight", [n, n], identity)]
    tensors += [(layer + "self_attn.%s_proj.weight" % p, [n, n], [0.0] * (n * n)) for p in "qkvo"]
    tensors += [(layer + "mlp.gate_proj.weight", [inner, n], [0.0] * (inner * n)), (layer + "mlp.up_proj.weight", [inner, n], [0.0] * (inner * n)),
                (layer + "mlp.down_proj.weight", [n, inner], [0.0] * (n * inner)),
                (layer + "input_layernorm.weight", [n], [1.0] * n), (layer + "post_attention_layernorm.weight", [n], [1.0] * n),
                ("model.norm.weight", [n], [1.0] * n), ("lm_head.weight", [n, n], head)]
    header, data = {}, b""
    for name, shape, values in tensors:
        start = len(data)
        data += struct.pack("<%df" % len(values), *values)
        header[name] = {"dtype": "F32", "shape": shape, "data_offsets": [start, len(data)]}
    text = json.dumps(header).encode()
    text += b" " * (-len(text) % 8)
    (folder / "model.safetensors").write_bytes(struct.pack("<Q", len(text)) + text + data)


with tempfile.TemporaryDirectory(prefix="aztek_text_answer_") as directory:
    work = Path(directory)
    models = work / "models"
    reciting_model(models / "HuggingFaceTB--SmolLM2-135M-Instruct", ANSWER.split())
    project = work / "project"
    project.mkdir()
    start_in = work / "started_here"
    start_in.mkdir()
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QDialog, QFileDialog, QMessageBox, QWidget
from maya import cmds, mel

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
    if keep:
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (name + ".png")))


def buttons():
    # Each button as (left, top, right, bottom) in the canvas's own units, top to bottom.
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
    return sorted((tuple(v / ratio for v in box) for box in boxes if box[2] - box[0] > 12 and box[3] - box[1] > 6), key=lambda b: b[1])


def xdotool(*words):
    subprocess.run(["xdotool", *[str(w) for w in words]], check=True)


def click(widget, x, y):
    at = widget.mapToGlobal(QPoint(int(x), int(y)))
    xdotool("mousemove", at.x(), at.y())
    settle(0.2)
    xdotool("click", 1)
    settle(0.3)


def place(widget, x, y, w, h):
    xdotool("windowmove", int(widget.winId()), x, y)
    xdotool("windowsize", int(widget.winId()), w, h)
    settle(0.5)


def asking():
    # Any window that asks for something: a file dialog, a message, a dialog of any kind but the download's word.
    found = []
    for w in QApplication.topLevelWidgets():
        if w.isVisible() and isinstance(w, (QFileDialog, QMessageBox, QDialog)) and w.objectName() != "modelFetchedBox":
            found.append([type(w).__name__, w.windowTitle()])
    return found


def press(box):
    click(canvas(), (box[0] + box[2]) / 2, (box[1] + box[3]) / 2)


check = {}


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    wide = QApplication.primaryScreen().size().width() >= 3840
    if wide:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    check["project_at_start"] = cmds.workspace(q=True, rootDirectory=True)
    if os.environ.get("AZTEK_TEXT_PROJECT"):
        mel.eval('workspace -openWorkspace "%s"' % os.environ["AZTEK_TEXT_PROJECT"])
    check["project"] = cmds.workspace(q=True, rootDirectory=True)
    cmds.file(str(examples / "machine_learning/ask_a_small_model.ma"), o=True, f=True)
    cmds.contextView(context="ml")
    cmds.ScriptEditor()
    settle(1.0)
    if wide:
        for w in QApplication.topLevelWidgets():
            if w.isVisible() and "Script Editor" in w.windowTitle():
                place(w, 330, 560, 900, 400)
    settle(1.0)
    check["output_file_before"] = cmds.getAttr("ask.outputFile") or ""
    screen("text_answer_1_before")
    # The model is above its question: its button is the upper one. The stand-in is where a download would put it,
    # so Download finds it here and sets the node's file.
    press(buttons()[0])
    start = time.time()
    while time.time() - start < 30 and not cmds.getAttr("smol.file"):
        settle(0.3)
    settle(1.0)
    check["file"] = cmds.getAttr("smol.file") or ""
    check["kind"] = cmds.getAttr("smol.kind") or ""
    # Run, the lower button. Nothing else is pressed and no command is run but looks at the node.
    press(buttons()[-1])
    start = time.time()
    check["asked_for"] = []
    while time.time() - start < 60:
        settle(0.2)
        check["asked_for"] += [a for a in asking() if a not in check["asked_for"]]
        if (cmds.getAttr("ask.status") or "") not in ("", "running"):
            break
    settle(1.5)
    check["asked_for"] += [a for a in asking() if a not in check["asked_for"]]
    check["took"] = round(time.time() - start, 1)
    check["status"] = cmds.getAttr("ask.status") or ""
    check["text"] = cmds.getAttr("ask.text") or ""
    check["output_file_after"] = cmds.getAttr("ask.outputFile") or ""
    screen("text_answer_2_done")
    # Run again: the answer is said again, once.
    press(buttons()[-1])
    start = time.time()
    settle(0.5)
    while time.time() - start < 60 and (cmds.getAttr("ask.status") or "") == "running":
        settle(0.2)
    settle(1.5)
    check["status_again"] = cmds.getAttr("ask.status") or ""
    screen("text_answer_3_again")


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

    def files_under(folder):
        return sorted(str(p.relative_to(folder)) for p in folder.rglob("*") if p.is_file())

    def once(name, with_project):
        result = work / (name + ".json")
        env = dict(os.environ, XDG_CONFIG_HOME=str(work / name / "config"), AZTEK_PREFS=str(work / name / "prefs"), AZTEK_APP_DIR=str(work / name / "aztek"),
                   AZTEK_CONTEXT_PROBE=str(result), AZTEK_CONTEXT_EXAMPLES=str(examples), AZTEK_ECHO="1", AZTEK_MODELS=str(models),
                   AZTEK_MODEL_HOST="http://127.0.0.1:9")
        if with_project:
            env["AZTEK_TEXT_PROJECT"] = str(project)
        if pictures and with_project:
            pictures.mkdir(parents=True, exist_ok=True)
            env["AZTEK_CONTEXT_PICTURES"] = str(pictures)
        before = files_under(start_in)
        done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=start_in, check=True, timeout=300, stderr=subprocess.PIPE, text=True)
        got = json.loads(result.read_text())
        assert "failed" not in got, got["failed"]
        said = [l for l in done.stderr.splitlines() if l.startswith("// ask: ")]
        errors = [l for l in done.stderr.splitlines() if l.startswith("// Error")]
        if pictures and with_project:
            (pictures / "text_answer_script_editor_lines.txt").write_text("\n".join(l for l in done.stderr.splitlines() if l.startswith("//") or l.startswith("mlRun") or l.startswith("modelFetch")) + "\n")
        where = "%s (project %r)" % (name, got["project"])
        assert got["kind"] == "text" and got["file"], "%s: Download set the model's file and read it as text: %r" % (where, got)
        assert got["status"] == "done" and got["status_again"] == "done", "%s: the run ended as done: %r, errors %r" % (where, got, errors)
        assert got["text"] == ANSWER, "%s: the answer is in the node's text: %r" % (where, got["text"])
        assert said == ["// ask: %s //" % ANSWER] * 2, "%s: each of the two runs printed its answer once: %r" % (where, said)
        assert not errors, "%s: no error line: %r" % (where, errors)
        assert got["asked_for"] == [], "%s: no window asked for anything: %r" % (where, got["asked_for"])
        assert got["output_file_before"] == "" and got["output_file_after"] == "", "%s: outputFile stays empty: %r" % (where, got)
        assert files_under(start_in) == before, "%s: nothing written where Aztek was started: %r" % (where, files_under(start_in))
        return got

    first = once("with_a_project", True)
    assert files_under(project) == [], "nothing written in the project: %r" % files_under(project)
    second = once("no_project_set", False)
print("Text answer passed: with a project in %s s, with none set in %s s (project at start %r)." % (first["took"], second["took"], second["project_at_start"]))
