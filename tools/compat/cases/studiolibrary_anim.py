# sources: studiolibrary
"""Studio Library's mutils: animation saved to disk and loaded onto the same objects."""
import os, site, sys

sys.path[:0] = [p for p in os.environ.get("AZTEK_COMPAT_PATHS", "").split(os.pathsep) if p]
if os.environ.get("AZTEK_COMPAT_SITE"):
    site.addsitedir(os.environ["AZTEK_COMPAT_SITE"])
TMP = os.environ.get("AZTEK_COMPAT_TMP", ".")

from maya import cmds
import mutils

cmds.file(new=True, force=True)
a = cmds.polyCube(name="ctlA")[0]
cmds.setKeyframe("ctlA.tx", time=1, value=0)
cmds.setKeyframe("ctlA.tx", time=10, value=9)
path = os.path.join(TMP, "test.anim")
mutils.saveAnim([a], path, time=(1, 10), metadata={})
cmds.cutKey("ctlA", clear=True)
cmds.setAttr("ctlA.tx", 0)
anim = mutils.Animation.fromPath(path)
anim.load(objects=[a])
assert cmds.keyframe("ctlA.tx", query=True, keyframeCount=True) == 2
assert abs(cmds.getAttr("ctlA.tx", time=10) - 9) < 1e-4
print("studiolibrary anim ok")
