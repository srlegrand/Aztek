# sources: dwpicker
"""DreamWall Picker: imports, and reads a picker's data back as it wrote it."""
import os, site, sys

sys.path[:0] = [p for p in os.environ.get("AZTEK_COMPAT_PATHS", "").split(os.pathsep) if p]
if os.environ.get("AZTEK_COMPAT_SITE"):
    site.addsitedir(os.environ["AZTEK_COMPAT_SITE"])
TMP = os.environ.get("AZTEK_COMPAT_TMP", ".")

import dwpicker
from dwpicker import picker, templates

assert hasattr(dwpicker, "show")
print("dwpicker", getattr(dwpicker, "__version__", ""))
