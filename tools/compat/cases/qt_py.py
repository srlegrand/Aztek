# sources: Qt.py
"""Qt.py picks the binding Aztek ships and gives its classes under the common names."""
import os, site, sys

sys.path[:0] = [p for p in os.environ.get("AZTEK_COMPAT_PATHS", "").split(os.pathsep) if p]
if os.environ.get("AZTEK_COMPAT_SITE"):
    site.addsitedir(os.environ["AZTEK_COMPAT_SITE"])
TMP = os.environ.get("AZTEK_COMPAT_TMP", ".")

import Qt
from Qt import QtCore, QtGui, QtWidgets

assert Qt.__binding__ == "PySide6", Qt.__binding__
assert QtCore.QPoint(1, 2).x() == 1
assert hasattr(QtWidgets, "QWidget") and hasattr(QtGui, "QColor")
print("Qt.py on", Qt.__binding__, Qt.__binding_version__)
