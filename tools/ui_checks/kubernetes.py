#!/usr/bin/env python3
"""A job in kubernetes mode run from the Context View against a live cluster (kind), under Xvfb with xdotool, on two
screens: the application at 1920x1080 on the left and the Context View filling 1920x1080 on the right (workspace
Mantis - Two Screens). Needs a cluster up with the task image (sudo tools/kind/local-cluster.sh start, then image)
whose node mounts /var/tmp/aztek-k8s, where the project is made.
a_job_for_a_local_kubernetes: Run on the job, pressed with the pointer, makes the cache's Job, waits until it is
complete, makes the script's and returns; the pods write the cache's three parts, then the script's file.
kubernetes_turns_a_job_away: Run on onNoImage gives an error line saying the container cannot start, and its Job is
deleted. It fails when any of that does not happen or Aztek is gone.
Usage: xvfb-run -a -s "-screen 0 3840x1080x24" kubernetes.py build/Aztek/AppRun [folder for pictures]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
pictures = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
examples = Path(__file__).resolve().parents[2] / "tests/unit_scenes/compute"

shared = Path(os.environ.get("AZTEK_K8S_DIR", "/var/tmp/aztek-k8s"))
shared.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(prefix="ui_", dir=shared) as directory:
    work = Path(directory)
    project = work / "project"
    project.mkdir()
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
import subprocess
import time
from pathlib import Path
from PySide6.QtCore import QPoint
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication, QWidget
from maya import cmds, mel

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
examples = Path(os.environ["AZTEK_KB_EXAMPLES"])
project = Path(os.environ["AZTEK_KB_PROJECT"])
keep = os.environ.get("AZTEK_KB_PICTURES")
BUTTON = (232, 200, 110)
check = {}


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


def click_canvas(x, y, button=1):
    at = canvas().mapToGlobal(QPoint(int(x), int(y)))
    xdotool("mousemove", at.x(), at.y())
    settle(0.2)
    xdotool("click", button)
    settle(0.5)


def buttons():
    # Each button beside a node as (left, top, right, bottom) in the canvas's units, left to right.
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


def press_job():
    # The job stands after its outputs: its Run is the right-most button. Framed first.
    click_canvas(canvas().width() // 2, canvas().height() - 8)
    xdotool("key", "a")
    settle(1.0)
    found = buttons()
    if not found:
        return 0, 0.0
    b = found[-1]
    started = time.time()
    click_canvas((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
    return len(found), round(time.time() - started, 1)


def runs():
    return sorted(str(p) for p in (project / "compute" / "job").glob("*") if p.is_dir())


def kubectl(*words):
    return subprocess.run(["kubectl", *words], capture_output=True, text=True).stdout.strip()


def complete(name):
    return "Complete=True" in kubectl("get", "job", name, "-o", "jsonpath={range .status.conditions[*]}{.type}={.status} {end}")


def shot(name):
    if keep:
        QApplication.primaryScreen().grabWindow(0).save(str(Path(keep) / (name + ".png")))


def run():
    cmds.workspaceLayoutManager(setCurrent="Mantis - Two Screens")
    settle(1.0)
    check["two_screens"] = QApplication.primaryScreen().size().width() >= 3840
    if check["two_screens"]:
        place(window, 0, 0, 1920, 1080)
        place(canvas().window(), 1920, 0, 1920, 1080)
    # Right: the job's two Jobs made by its button, and run by the cluster.
    cmds.file(str(examples / "a_job_for_a_local_kubernetes.ma"), o=True, f=True)
    mel.eval('workspace -openWorkspace "%s"' % project.as_posix())
    cmds.contextView(context="compute")
    settle(1.0)
    check["buttons"], check["held_seconds"] = press_job()
    check["runs"] = runs()
    record = json.loads((Path(check["runs"][-1]) / "run.json").read_text()) if check["runs"] else {}
    ids = record.get("submitted", [])
    check["submitted"] = ids
    # Aztek is free while the last Job runs: the scene can be changed and it answers.
    cmds.polySphere(n="whileItRuns")
    end = time.time() + 600
    while ids and not complete(ids[-1]) and time.time() < end:
        settle(1.0)
    check["complete"] = [complete(i) for i in ids]
    check["cache"] = sorted(p.name for p in (project / "cache").glob("geo.*"))
    packed = project / "data" / "packed.txt"
    check["packed"] = packed.read_text().strip() if packed.exists() else None
    check["logs"] = sorted(p.name for p in Path(check["runs"][-1]).glob("job-*.log")) if check["runs"] else []
    cmds.delete("whileItRuns")
    cmds.select("job", r=True)
    settle(1.5)
    shot("mantis-compute-kubernetes")
    # Wrong: an image the node cannot have. An error line, and the Job is gone again.
    cmds.file(str(examples / "kubernetes_turns_a_job_away.ma"), o=True, f=True)
    mel.eval('workspace -openWorkspace "%s"' % project.as_posix())
    cmds.contextView(context="compute")
    settle(1.0)
    check["refused_buttons"], check["refused_seconds"] = press_job()
    refused = sorted(str(p) for p in (project / "compute" / "onnoimage").glob("*") if p.is_dir())
    record = json.loads((Path(refused[-1]) / "run.json").read_text()) if refused else {}
    check["refused_submitted"] = record.get("submitted", [])
    settle(3.0)
    check["refused_left"] = [kubectl("get", "job", i, "--ignore-not-found", "-o", "name") for i in check["refused_submitted"]]
    check["box_still_there"] = cmds.objExists("box")
    cmds.select("noImage", r=True)
    settle(1.5)
    shot("mantis-compute-kubernetes-refused")
    check["alive"] = True


try:
    run()
except Exception:
    import traceback
    check["failed"] = traceback.format_exc()
Path(os.environ["AZTEK_KB_PROBE"]).write_text(json.dumps(check))
cmds.file(new=True, force=True)
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"), AZTEK_APP_DIR=str(work / "aztek"),
               AZTEK_KB_PROBE=str(result), AZTEK_KB_EXAMPLES=str(examples), AZTEK_KB_PROJECT=str(project), AZTEK_ECHO="1")
    env.pop("MAYA_PROJECT", None)
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        env["AZTEK_KB_PICTURES"] = str(pictures)
    done = subprocess.run([str(app), "--script", str(probe)], env=env, cwd=work, timeout=1200, stderr=subprocess.PIPE, text=True)
    errors = [l for l in done.stderr.splitlines() if l.startswith("// Error")]
    infos = [l for l in done.stderr.splitlines() if "submitted to Kubernetes" in l]
    got = json.loads(result.read_text()) if result.exists() else {"failed": "no result: exit %s\n%s" % (done.returncode, done.stderr[-2000:])}
    got["errors"] = errors
    got["infos"] = infos
    print(json.dumps(got, indent=1))
    for name in got.get("submitted", []):
        subprocess.run(["kubectl", "delete", "job", name, "--wait=false"], capture_output=True)
    assert "failed" not in got, got["failed"]
    assert got.get("alive"), got
    assert got["two_screens"], "run under xvfb-run -s '-screen 0 3840x1080x24'"
    assert len(got["runs"]) == 1 and len(got["submitted"]) == 2, got
    assert got["complete"] == [True, True], got
    assert got["cache"] == ["geo.1-4.abc", "geo.5-8.abc", "geo.9-10.abc"], got["cache"]
    assert got["packed"] == "geo.1-4.abc geo.5-8.abc geo.9-10.abc", got["packed"]
    assert got["logs"] == ["job-0.log", "job-1.log", "job-2.log", "job-3.log"], got["logs"]
    assert len(got["refused_submitted"]) == 1 and got["refused_left"] == [""] and got["box_still_there"], got
    assert len(infos) == 1 and "job: submitted to Kubernetes as Jobs " in infos[0], infos
    assert len(errors) == 1 and "the submission failed" in errors[0] and "cannot start" in errors[0], errors
    print("Kubernetes passed.")
