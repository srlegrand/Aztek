# sources: cmt
"""cmt: a skeleton written out as data and built again, and its shortcuts."""
import os, site, sys

sys.path[:0] = [p for p in os.environ.get("AZTEK_COMPAT_PATHS", "").split(os.pathsep) if p]
if os.environ.get("AZTEK_COMPAT_SITE"):
    site.addsitedir(os.environ["AZTEK_COMPAT_SITE"])
TMP = os.environ.get("AZTEK_COMPAT_TMP", ".")

from maya import cmds
import cmt.shortcuts as shortcuts
import cmt.rig.skeleton as skeleton

cmds.file(new=True, force=True)
cmds.select(clear=True)
cmds.joint(name="root", position=(0, 0, 0))
cmds.joint(name="mid", position=(0, 3, 0))
cmds.joint(name="tip", position=(0, 6, 1))
data = skeleton.dumps("root")
before = [cmds.xform(j, query=True, worldSpace=True, translation=True) for j in ("root", "mid", "tip")]
cmds.delete("root")
skeleton.create(data)
after = [cmds.xform(j, query=True, worldSpace=True, translation=True) for j in ("root", "mid", "tip")]
for a, b in zip(before, after):
    assert max(abs(x - y) for x, y in zip(a, b)) < 1e-4, (a, b)
assert abs(shortcuts.distance("root", "mid") - 3) < 1e-4
cube = cmds.polyCube(name="box")[0]
assert shortcuts.get_shape(cube).endswith("boxShape")
assert shortcuts.get_namespace_from_name("a:b:c") == "a:b:"
print("cmt ok")
