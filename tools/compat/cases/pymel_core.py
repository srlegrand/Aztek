# sources: pymel
"""PyMEL: its node classes over commands and the API."""
import os, site, sys

sys.path[:0] = [p for p in os.environ.get("AZTEK_COMPAT_PATHS", "").split(os.pathsep) if p]
if os.environ.get("AZTEK_COMPAT_SITE"):
    site.addsitedir(os.environ["AZTEK_COMPAT_SITE"])
TMP = os.environ.get("AZTEK_COMPAT_TMP", ".")

import pymel.core as pm

pm.newFile(force=True)
cube = pm.polyCube(name="box")[0]
cube.tx.set(3)
assert abs(cube.tx.get() - 3) < 1e-6
grp = pm.group(cube, name="grp")
assert cube.getParent() == grp
assert cube.getShape().nodeType() == "mesh"
assert len(cube.getShape().vtx) == 8
loc = pm.spaceLocator(name="loc")
cube.tx >> loc.ty
assert loc.ty.inputs(plugs=True)[0] == cube.tx
print("pymel ok")
