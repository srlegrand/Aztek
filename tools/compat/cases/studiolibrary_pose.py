# sources: studiolibrary
"""Studio Library's mutils: a pose saved to disk and loaded back."""
import os, site, sys

sys.path[:0] = [p for p in os.environ.get("AZTEK_COMPAT_PATHS", "").split(os.pathsep) if p]
if os.environ.get("AZTEK_COMPAT_SITE"):
    site.addsitedir(os.environ["AZTEK_COMPAT_SITE"])
TMP = os.environ.get("AZTEK_COMPAT_TMP", ".")

from maya import cmds
import mutils

cmds.file(new=True, force=True)
a = cmds.polyCube(name="ctlA")[0]
b = cmds.spaceLocator(name="ctlB")[0]
cmds.setAttr("ctlA.tx", 4)
cmds.setAttr("ctlB.ry", 30)
path = os.path.join(TMP, "test.pose")
mutils.savePose(path, [a, b])
assert os.path.exists(path)
cmds.setAttr("ctlA.tx", 0)
cmds.setAttr("ctlB.ry", 0)
mutils.loadPose(path, objects=[a, b])
assert abs(cmds.getAttr("ctlA.tx") - 4) < 1e-6, cmds.getAttr("ctlA.tx")
assert abs(cmds.getAttr("ctlB.ry") - 30) < 1e-4, cmds.getAttr("ctlB.ry")
print("studiolibrary pose ok")
