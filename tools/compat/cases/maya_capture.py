# sources: maya-capture
"""maya-capture: imports and builds its option sets."""
import os, site, sys

sys.path[:0] = [p for p in os.environ.get("AZTEK_COMPAT_PATHS", "").split(os.pathsep) if p]
if os.environ.get("AZTEK_COMPAT_SITE"):
    site.addsitedir(os.environ["AZTEK_COMPAT_SITE"])
TMP = os.environ.get("AZTEK_COMPAT_TMP", ".")

import capture

assert "displayAppearance" in capture.DisplayOptions or isinstance(capture.DisplayOptions, dict)
opts = capture.ViewportOptions.copy()
assert isinstance(opts, dict) and opts
assert callable(capture.capture) and callable(capture.snap)
print("maya-capture ok")
