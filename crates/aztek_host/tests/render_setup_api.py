# The render setup model for scripts (Mantis, Lighting 6.1d3b1), run by render_setup_api.rs. Prints "render setup api
# ok" at the end; any failure raises.
import os
import tempfile

import maya.cmds as cmds
import maya.app.renderSetup.model.renderSetup as renderSetup
import maya.app.renderSetup.model.renderLayer as renderLayer
import maya.app.renderSetup.model.collection as collection
import maya.app.renderSetup.model.override as override
import maya.app.renderSetup.model.selector as selector
import maya.app.renderSetup.model.typeIDs as typeIDs


def raises(fn, *args):
    try:
        fn(*args)
    except Exception as e:  # noqa: BLE001
        return str(e)
    raise AssertionError("%s%r did not raise" % (getattr(fn, "__name__", fn), args))


def current():
    return cmds.editRenderLayerGlobals(query=True, currentRenderLayer=True)


def scene():
    cmds.file(new=True, force=True)
    cmds.polySphere(name="ball")
    cmds.polyCube(name="box")
    cmds.polyPlane(name="floor")
    cmds.pointLight(name="key")
    cmds.setAttr("defaultResolution.width", 640)


scene()
assert not renderSetup.hasInstance()
rs = renderSetup.instance()
assert renderSetup.hasInstance() and rs.name() == "renderSetup"
assert renderSetup.instance() == rs
assert rs.getRenderLayers() == []
assert isinstance(rs.getVisibleRenderLayer(), renderLayer.DefaultRenderLayer)

# Layers.
beauty = rs.createRenderLayer("beauty")
assert beauty.name() == "beauty" and beauty._getLegacyNodeName() == "rs_beauty", beauty._getLegacyNodeName()
shadow = renderLayer.create("shadow")
assert [l.name() for l in rs.getRenderLayers()] == ["beauty", "shadow"]
assert rs.getRenderLayer("shadow") == shadow
assert "not found" in raises(rs.getRenderLayer, "nope")
assert cmds.listConnections("renderSetup.firstRenderLayer") == ["beauty"]
assert cmds.listConnections("renderSetup.lastRenderLayer") == ["shadow"]
assert beauty.isRenderable() and not beauty.isVisible()

# Collections, selectors and overrides.
props = beauty.createCollection("props")
sel = props.getSelector()
assert isinstance(sel, selector.SimpleSelector)
sel.setPattern("ball, box")
assert sel.getPattern() == "ball, box"
shapes = props.createCollection("propShapes")
shapes.getSelector().setPattern("*")
shapes.getSelector().setFilterType(selector.Filters.kShapes)
assert shapes.getSelector().getFilterType() == 2
assert cmds.listConnections(props.getSelector().name() + ".output") == [shapes.getSelector().name()]
cs = shapes.createOverride("castsShadows", typeIDs.absOverride)
assert isinstance(cs, override.AbsOverride)
cs.finalize("ballShape.castsShadows")
assert cs.attributeName() == "castsShadows" and cs.getAttrValue() in (True, 1)
cs.setAttrValue(False)
assert props.getCollections() == [shapes] and shapes.getOverrides() == [cs]
assert beauty.getCollectionByName("propShapes", nested=True) == shapes
assert "cannot be made yet" in raises(shapes.createOverride, "conn", "connectionOverride")
assert raises(cs.finalize, "ballShape.noSuchAttribute")
assert raises(cs.finalize, "notAPlug")

# The other layer: a static selection and a light's colour.
keys = shadow.createCollection("keys")
keys.getSelector().staticSelection.set(["key"])
keys.getSelector().staticSelection.add(["keyShape"])
assert keys.getSelector().staticSelection.asList() == ["key", "keyShape"]
keys.getSelector().staticSelection.remove(["key"])
keys.getSelector().setFilterType(selector.Filters.kLights)
colour = keys.createAbsoluteOverride("keyShape", "color")
colour.setAttrValue((1.0, 0.5, 0.25))
intensity = keys.createAbsoluteOverride("keyShape", "intensity")
intensity.setAttrValue(4.0)
res = shadow.renderSettingsCollectionInstance()
assert shadow.renderSettingsCollectionInstance() == res
width = res.createAbsoluteOverride("defaultResolution", "width")
assert isinstance(width, override.AbsUniqueOverride) and width.targetNodeName() == "defaultResolution"
width.setAttrValue(320)

# Switching layers applies the setup and puts back what was there.
rs.switchToLayer(beauty)
assert current() == "rs_beauty" and beauty.isVisible() and rs.getVisibleRenderLayer() == beauty
members = set(cmds.editRenderLayerMembers("rs_beauty", query=True) or [])
assert {"ball", "box"} <= members and "floor" not in members, members
assert cmds.getAttr("ballShape.castsShadows") is False
assert cmds.getAttr("floorShape.castsShadows") is True

# Edits to the visible layer show at once.
cs.setAttrValue(True)
assert cmds.getAttr("ballShape.castsShadows") is True
cs.setAttrValue(False)
assert cmds.getAttr("ballShape.castsShadows") is False
cs.setSelfEnabled(False)
assert not cs.isEnabled() and cmds.getAttr("ballShape.castsShadows") is True
cs.setSelfEnabled(True)
assert cmds.getAttr("ballShape.castsShadows") is False
props.setSelfEnabled(False)
assert not cs.isEnabled() and cmds.getAttr("ballShape.castsShadows") is True
props.setSelfEnabled(True)
sel.setPattern("box")
assert cmds.getAttr("ballShape.castsShadows") is True and cmds.getAttr("boxShape.castsShadows") is False
sel.setPattern("ball, box")

# Undo takes back one call at a time.
cs.setAttrValue(True)
assert cmds.getAttr("ballShape.castsShadows") is True
cmds.undo()
assert cs.getAttrValue() in (False, 0), cs.getAttrValue()

rs.switchToLayer(shadow)
assert cmds.getAttr("ballShape.castsShadows") is True
assert cmds.getAttr("defaultResolution.width") == 320
assert cmds.getAttr("keyShape.intensity") == 4.0
assert [round(v, 3) for v in cmds.getAttr("keyShape.color")[0]] == [1.0, 0.5, 0.25]
rs.switchToLayer(None)
assert current() == "defaultRenderLayer"
assert cmds.getAttr("defaultResolution.width") == 640 and cmds.getAttr("keyShape.intensity") == 1.0
rs.switchToLayerUsingLegacyName("rs_shadow")
assert shadow.isVisible()

# A rename keeps the handle and the render layer follows.
shadow.setName("shadows")
assert shadow.name() == "shadows" and shadow._getLegacyNodeName() == "rs_shadows"
assert rs.getRenderLayer("shadows") == shadow

# Saved and opened again: the same setup, applied when switched to.
path = os.path.join(tempfile.gettempdir(), "aztek_render_setup_api.ma")
rs.switchToLayer(None)
cmds.file(rename=path)
cmds.file(save=True, type="mayaAscii", force=True)
cmds.file(path, open=True, force=True)
rs = renderSetup.instance()
assert [l.name() for l in rs.getRenderLayers()] == ["beauty", "shadows"]
beauty = rs.getRenderLayer("beauty")
cs = beauty.getCollectionByName("propShapes", nested=True).getOverrides()[0]
assert cs.attributeName() == "castsShadows"
rs.switchToLayer(beauty)
assert cmds.getAttr("ballShape.castsShadows") is False
rs.switchToLayer(rs.getRenderLayer("shadows"))
assert cmds.getAttr("defaultResolution.width") == 320

# Deleting the visible layer goes back to the default layer with the values outside.
renderLayer.delete(rs.getRenderLayer("shadows"))
assert current() == "defaultRenderLayer" and cmds.getAttr("defaultResolution.width") == 640
assert not cmds.objExists("rs_shadows") and [l.name() for l in rs.getRenderLayers()] == ["beauty"]
assert cmds.listConnections("renderSetup.lastRenderLayer") == ["beauty"]
cmds.undo()
assert [l.name() for l in rs.getRenderLayers()] == ["beauty", "shadows"]
cmds.redo()
assert [l.name() for l in rs.getRenderLayers()] == ["beauty"]

# Collections and overrides deleted.
rs.switchToLayer(beauty)
props = beauty.getCollectionByName("props")
collection.delete(props)
assert beauty.getCollections() == [] and cmds.getAttr("ballShape.castsShadows") is True
assert not cmds.ls(type="simpleSelector") or all(cmds.listConnections(s + ".collection") for s in cmds.ls(type="simpleSelector"))
assert "deleted" in raises(props.name)

# Wrong ways: an empty name, the same name twice, many layers, clearing twice.
unnamed = rs.createRenderLayer("")
again = rs.createRenderLayer("beauty")
assert unnamed.name() and again.name() != "beauty" and again._getLegacyNodeName() != "rs_beauty"
many = [rs.createRenderLayer("many") for _ in range(40)]
assert len(rs.getRenderLayers()) == 43
rs.switchToLayer(many[-1])
rs.clearAll()
assert rs.getRenderLayers() == [] and current() == "defaultRenderLayer"
assert not [l for l in cmds.ls(type="renderLayer") if l.startswith("rs_")]
rs.clearAll()
assert raises(renderLayer.delete, rs.getDefaultRenderLayer())

# Relative overrides (Lighting 6.1d3c1): the value outside the layer, or the one set before them, times multiply
# plus offset.
scene()
cmds.setAttr("keyShape.intensity", 2.0)
cmds.setAttr("keyShape.color", 0.8, 0.8, 0.8)
rs = renderSetup.instance()
night = rs.createRenderLayer("night")
lamps = night.createCollection("lamps")
lamps.getSelector().setPattern("key*")
lamps.getSelector().setFilterType(selector.Filters.kLights)
dim = lamps.createRelativeOverride("keyShape", "intensity")
assert isinstance(dim, override.RelOverride) and dim.attributeName() == "intensity"
assert dim.getMultiply() == 1.0 and dim.getOffset() == 0.0, (dim.getMultiply(), dim.getOffset())
assert dim.multiplyPlugName() == dim.name() + ".multiply"
dim.setMultiplyVal(0.5)
dim.setOffsetVal(0.25)
tint = lamps.createRelativeOverride("keyShape", "color")
assert tuple(round(v, 3) for v in tint.getMultiply()) == (1.0, 1.0, 1.0), tint.getMultiply()
tint.setMultiplyVal((1.0, 0.5, 0.25))
half = night.renderSettingsCollectionInstance().createRelativeOverride("defaultResolution", "width")
assert isinstance(half, override.RelUniqueOverride) and half.targetNodeName() == "defaultResolution"
half.setMultiplyVal(0.5)
assert lamps.getOverrides() == [dim, tint]
rs.switchToLayer(night)
assert abs(cmds.getAttr("keyShape.intensity") - 1.25) < 1e-6, cmds.getAttr("keyShape.intensity")
assert [round(v, 3) for v in cmds.getAttr("keyShape.color")[0]] == [0.8, 0.4, 0.2], cmds.getAttr("keyShape.color")
assert cmds.getAttr("defaultResolution.width") == 320, cmds.getAttr("defaultResolution.width")
# Edited while the layer is visible: worked out from the value outside again, not from what it shows.
dim.setMultiplyVal(2.0)
assert abs(cmds.getAttr("keyShape.intensity") - 4.25) < 1e-6, cmds.getAttr("keyShape.intensity")
cmds.undo()
assert abs(cmds.getAttr("keyShape.intensity") - 1.25) < 1e-6, cmds.getAttr("keyShape.intensity")
rs.switchToLayer(None)
assert cmds.getAttr("keyShape.intensity") == 2.0 and cmds.getAttr("defaultResolution.width") == 640
# Wrong ways: a bool, a string, a plug that is not there, a value that is not a number.
assert "number or a colour" in raises(lamps.createRelativeOverride, "keyShape", "emitDiffuse")
assert raises(lamps.createRelativeOverride, "keyShape", "noSuchAttribute")
assert "takes a number" in raises(dim.setMultiplyVal, "a lot")
bare = lamps.createOverride("bare", typeIDs.relOverride)
assert "finalize" in raises(bare.setOffsetVal, 1.0)
override.delete(bare)
# Saved and opened: the same factors, applied when switched to.
rel_path = os.path.join(tempfile.gettempdir(), "aztek_render_setup_rel_api.ma")
cmds.file(rename=rel_path)
cmds.file(save=True, type="mayaAscii", force=True)
cmds.file(rel_path, open=True, force=True)
rs = renderSetup.instance()
night = rs.getRenderLayer("night")
dim = night.getCollectionByName("lamps").getOverrides()[0]
assert isinstance(dim, override.RelOverride) and dim.getMultiply() == 0.5 and dim.getOffset() == 0.25
rs.switchToLayer(night)
assert abs(cmds.getAttr("keyShape.intensity") - 1.25) < 1e-6
assert cmds.getAttr("defaultResolution.width") == 320
rs.switchToLayer(None)
os.remove(rel_path)

# The light and AOV collections (Lighting 6.1d3c2): a layer's lights collection picks every light; a collection of one
# light under it holds the overrides on that light. The AOV collection holds a collection for each AOV the layer
# changes, its selector naming the AOV node.
scene()
cmds.pointLight(name="rim")
cmds.setAttr("rimShape.intensity", 2.0)
for aov in ("diffuse", "specular"):
    node = cmds.createNode("aiAOV", name="aiAOV_" + aov, skipSelect=True)
    cmds.setAttr(node + ".name", aov, type="string")
rs = renderSetup.instance()
dusk = rs.createRenderLayer("dusk")
assert not dusk.hasLightsCollectionInstance() and not dusk.hasAOVCollectionInstance()
lights = dusk.lightsCollectionInstance()
assert isinstance(lights, collection.LightsCollection) and dusk.hasLightsCollectionInstance()
assert dusk.lightsCollectionInstance() == lights
assert lights.getSelector().getFilterType() == selector.Filters.kLights and lights.getSelector().getPattern() == "*"
rim = lights.createCollection("rim")
assert isinstance(rim, collection.LightsChildCollection) and rim.parent() == lights
assert rim.getSelector().getStaticSelection() == "rim"
rim_out = rim.createAbsoluteOverride("rimShape", "intensity")
rim_out.setAttrValue(0.0)
aovs = dusk.aovCollectionInstance()
assert isinstance(aovs, collection.AOVCollection) and dusk.aovCollectionInstance() == aovs
diffuse = aovs.createCollection("diffuse")
assert isinstance(diffuse, collection.AOVChildCollection)
assert isinstance(diffuse.getSelector(), selector.AOVChildSelector)
assert diffuse.getSelector().getAOVNodeName() == "aiAOV_diffuse"
off = diffuse.createAbsoluteOverride("aiAOV_diffuse", "enabled")
off.setAttrValue(False)
nameless = aovs.createCollection("noSuchAov")
assert nameless.getSelector().getAOVNodeName() == ""
assert [c.name() for c in aovs.getCollections()] == ["diffuse", "noSuchAov"]
rs.switchToLayer(dusk)
assert cmds.getAttr("rimShape.intensity") == 0.0, cmds.getAttr("rimShape.intensity")
assert cmds.getAttr("keyShape.intensity") == 1.0
assert not cmds.getAttr("aiAOV_diffuse.enabled") and cmds.getAttr("aiAOV_specular.enabled")
members = cmds.editRenderLayerMembers("rs_dusk", query=True, fullNames=True) or []
assert any(m.endswith("rimShape") or m.endswith("|rim") for m in members) and any("key" in m for m in members), members
# Edited while visible: in line at once, one undo step.
nameless.getSelector().setAOVNodeName("aiAOV_specular")
assert cmds.getAttr("aiAOV_specular.enabled")
specular_off = nameless.createAbsoluteOverride("aiAOV_specular", "enabled")
specular_off.setAttrValue(False)
assert not cmds.getAttr("aiAOV_specular.enabled")
cmds.undo()
assert cmds.getAttr("aiAOV_specular.enabled")
rim.setSelfEnabled(False)
assert cmds.getAttr("rimShape.intensity") == 2.0, cmds.getAttr("rimShape.intensity")
rim.setSelfEnabled(True)
rs.switchToLayer(None)
assert cmds.getAttr("rimShape.intensity") == 2.0 and cmds.getAttr("aiAOV_diffuse.enabled")
# Saved and opened: the same collections, applied when switched to.
la_path = os.path.join(tempfile.gettempdir(), "aztek_render_setup_lights_api.ma")
cmds.file(rename=la_path)
cmds.file(save=True, type="mayaAscii", force=True)
cmds.file(la_path, open=True, force=True)
rs = renderSetup.instance()
dusk = rs.getRenderLayer("dusk")
assert dusk.hasLightsCollectionInstance() and dusk.hasAOVCollectionInstance()
assert dusk.aovCollectionInstance().getCollections()[0].getSelector().getAOVNodeName() == "aiAOV_diffuse"
rs.switchToLayer(dusk)
assert cmds.getAttr("rimShape.intensity") == 0.0 and not cmds.getAttr("aiAOV_diffuse.enabled")
# Deleted: the layer's lights and AOVs as they were.
collection.delete(dusk.aovCollectionInstance())
assert cmds.getAttr("aiAOV_diffuse.enabled") and not dusk.hasAOVCollectionInstance()
renderLayer.delete(dusk)
assert cmds.getAttr("rimShape.intensity") == 2.0
os.remove(la_path)

# A new scene: no setup until asked for.
cmds.file(new=True, force=True)
assert not renderSetup.hasInstance()
assert renderSetup.instance().getRenderLayers() == []

# utils.nameToUserNode, which the Render Setup window works through: each kind of node by name, and None otherwise.
from maya.app.renderSetup.model import utils
lay = renderSetup.instance().createRenderLayer("byName")
col = lay.createCollection("byNameCol")
ov = col.createOverride("byNameOv", typeIDs.absOverride)
assert isinstance(utils.nameToUserNode("byName"), renderLayer.RenderLayer)
assert isinstance(utils.nameToUserNode("byNameCol"), collection.Collection)
assert isinstance(utils.nameToUserNode("byNameOv"), override.AbsOverride)
assert isinstance(utils.nameToUserNode(col.getSelector().name()), selector.SimpleSelector)
assert utils.nameToUserNode("persp") is None
assert utils.nameToUserNode("noSuchNode") is None
assert utils.nameToUserNode("") is None
renderSetup.instance().clearAll()
os.remove(path)
print("render setup api ok")
