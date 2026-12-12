# sources: cmdx
"""cmdx: nodes, plugs, connections and hierarchy through the 2.0 API."""
import os, site, sys

sys.path[:0] = [p for p in os.environ.get("AZTEK_COMPAT_PATHS", "").split(os.pathsep) if p]
if os.environ.get("AZTEK_COMPAT_SITE"):
    site.addsitedir(os.environ["AZTEK_COMPAT_SITE"])
TMP = os.environ.get("AZTEK_COMPAT_TMP", ".")

from maya import cmds
import cmdx

cmds.file(new=True, force=True)
parent = cmdx.createNode("transform", name="parent")
child = cmdx.createNode("transform", name="child", parent=parent)
parent["translateX"] = 5
child["ty"] = 2.5
assert abs(cmds.getAttr("parent.tx") - 5) < 1e-6
assert abs(child["ty"].read() - 2.5) < 1e-6
assert child.parent() == parent
assert [c.name() for c in parent.children()] == ["child"]
parent["tx"] >> child["tz"]
assert cmds.listConnections("child.tz", plugs=True) == ["parent.tx"]
assert abs(cmds.getAttr("child.tz") - 5) < 1e-6
found = cmdx.encode("child")
assert found == child and found.path() == "|parent|child"
with cmdx.DagModifier() as mod:
    made = mod.createNode("transform", name="made")
    mod.setAttr(made["sx"], 3)
assert abs(cmds.getAttr("made.sx") - 3) < 1e-6
print("cmdx ok")
