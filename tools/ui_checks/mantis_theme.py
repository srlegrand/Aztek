#!/usr/bin/env python3
"""Check that Mantis is the theme of a first start, under Xvfb. Usage: mantis_theme.py build/Aztek/AppRun."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


app = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="aztek_theme_") as directory:
    work = Path(directory)
    settings = work / "config/aztek/Aztek.conf"
    settings.parent.mkdir(parents=True)
    probe = work / "probe.py"
    probe.write_text("""
import json
import os
from pathlib import Path
from PySide6.QtGui import QPalette
from PySide6.QtWidgets import QApplication, QComboBox

window = next(w for w in QApplication.topLevelWidgets() if w.objectName() == "MayaWindow")
box = window.findChild(QComboBox, "themeBox")
pick = os.environ.get("AZTEK_THEME_PICK")
if pick:
    index = box.findData(pick)
    box.setCurrentIndex(index)
    box.activated.emit(index)
    for _ in range(10):
        QApplication.processEvents()
names = [box.itemText(i) for i in range(box.count())]
check = [box.currentData(), "Mantis" in names, "Classic" in names, QApplication.palette().color(QPalette.Highlight).name()]
Path(os.environ["AZTEK_THEME_PROBE"]).write_text(json.dumps(check))
window.close()
QApplication.instance().quit()
""")
    result = work / "result.json"
    env = dict(os.environ, XDG_CONFIG_HOME=str(work / "config"), AZTEK_PREFS=str(work / "prefs"),
               AZTEK_APP_DIR=str(work / "aztek"), AZTEK_THEME_PROBE=str(result))

    def start(pick=""):
        result.unlink(missing_ok=True)
        subprocess.run([str(app), "--script", str(probe)], env=dict(env, AZTEK_THEME_PICK=pick), check=True, timeout=60)
        return json.loads(result.read_text())

    orange = "#f08a1c"
    # No settings at all: Mantis, with its orange for what is picked.
    assert start() == ["mantis", True, True, orange], "first start"
    # Classic picked in the Themes box stays over the next start.
    assert start("classic")[0] == "classic", "pick classic"
    assert start()[0] == "classic", "classic kept"
    # Settings from a build without Mantis, which saved Classic at every start: moved to Mantis once.
    settings.write_text("[prefs]\ntheme=classic\n")
    assert start() == ["mantis", True, True, orange], "classic from an earlier build"
    # Another theme from such a build is a choice, and is kept.
    settings.write_text("[prefs]\ntheme=shaq\n")
    assert start()[0] == "shaq", "another theme kept"
print("Mantis theme default passed.")
