# sources: tweenMachine
"""tweenMachine: a breakdown key between the keys either side."""
import os, site, sys

sys.path[:0] = [p for p in os.environ.get("AZTEK_COMPAT_PATHS", "").split(os.pathsep) if p]
if os.environ.get("AZTEK_COMPAT_SITE"):
    site.addsitedir(os.environ["AZTEK_COMPAT_SITE"])
TMP = os.environ.get("AZTEK_COMPAT_TMP", ".")

from maya import cmds
import tweenMachine

cmds.file(new=True, force=True)
c = cmds.polyCube(name="box")[0]
cmds.setKeyframe("box.tx", time=1, value=0)
cmds.setKeyframe("box.tx", time=11, value=10)
cmds.currentTime(5)
cmds.select(c)
tweenMachine.tween(0.25, nodes=[c])
assert abs(cmds.getAttr("box.tx", time=5) - 2.5) < 1e-4, cmds.getAttr("box.tx", time=5)
assert cmds.keyframe("box.tx", query=True, keyframeCount=True) == 3
print("tweenMachine ok")
