# The reference's render setup model for scripts (Mantis, Lighting 6.1d3b1): maya.app.renderSetup.model.renderSetup
# and the modules beside it. Written from the reference's documented interface; none of its code is used.
#
# The objects are thin handles on the scene's nodes (render_setup.rs holds what they mean): `renderSetup`, its
# `renderSetupLayer`s, their `collection`s and `renderSettingsCollection`, each collection's `simpleSelector`, and the
# overrides under them: `absOverride`s and `absUniqueOverride`s set a value, `relOverride`s and `relUniqueOverride`s
# scale and shift the value outside the layer by their `multiply` and `offset` (Lighting 6.1d3c1). A layer's lights
# collection picks every light and holds a collection for each light it changes; its AOV collection holds a collection
# for each AOV it changes, whose selector names the `aiAOV` node (Lighting 6.1d3c2). Lists are linked as the reference's files link them: a parent's
# `listItems` into each child's `parentList`, a child's `next` into the following one's `previous`. Each setup layer
# drives a render layer named `rs_` and its name. Every call that changes the setup is one undo step, and when the
# layer it changes is the visible one, the render layer is brought in line at once.

import maya.cmds as cmds

_PLUGIN = "renderSetup.py"
_SETUP = "renderSetup"
_LEGACY_PREFIX = "rs_"
_DEFAULT = "defaultRenderLayer"


# ---------------------------------------------------------------------------------------------------------------------
# Type ids


class _TypeId(object):
    """A render setup node type, as typeIDs names it. Compared by its type name."""

    def __init__(self, name):
        self._name = name

    def typeName(self):
        return self._name

    def __eq__(self, other):
        return isinstance(other, _TypeId) and other._name == self._name

    def __ne__(self, other):
        return not self == other

    def __hash__(self):
        return hash(self._name)

    def __repr__(self):
        return "typeIDs(%s)" % self._name


class typeIDs(object):
    renderSetup = _TypeId("renderSetup")
    renderSetupLayer = _TypeId("renderSetupLayer")
    collection = _TypeId("collection")
    renderSettingsCollection = _TypeId("renderSettingsCollection")
    simpleSelector = _TypeId("simpleSelector")
    absOverride = _TypeId("absOverride")
    absUniqueOverride = _TypeId("absUniqueOverride")
    relOverride = _TypeId("relOverride")
    relUniqueOverride = _TypeId("relUniqueOverride")
    lightsCollection = _TypeId("lightsCollection")
    lightsChildCollection = _TypeId("lightsChildCollection")
    aovCollection = _TypeId("aovCollection")
    aovChildCollection = _TypeId("aovChildCollection")
    aovChildSelector = _TypeId("arnoldAOVChildSelector")


_COLLECTION_TYPES = ("collection", "renderSettingsCollection", "lightsCollection", "lightsChildCollection", "aovCollection", "aovChildCollection")


# ---------------------------------------------------------------------------------------------------------------------
# Helpers


def _ensure_plugin():
    if not cmds.pluginInfo(_PLUGIN, query=True, loaded=True):
        cmds.loadPlugin(_PLUGIN, quiet=True)


def _exists(node):
    return bool(node) and cmds.objExists(node)


def _type(node):
    return cmds.nodeType(node)


def _sources(plug):
    return cmds.listConnections(plug, source=True, destination=False, plugs=False) or []


def _destinations(plug):
    return cmds.listConnections(plug, source=False, destination=True, plugs=False) or []


def _disconnect_all(node, attr):
    plug = node + "." + attr
    for src in cmds.listConnections(plug, source=True, destination=False, plugs=True) or []:
        cmds.disconnectAttr(src, plug)
    for dst in cmds.listConnections(plug, source=False, destination=True, plugs=True) or []:
        cmds.disconnectAttr(plug, dst)


def _children(parent):
    """The parent's list in order: from the item with no `previous` along `next`; any not reached after them."""
    items = _destinations(parent + ".listItems")
    seen = []
    pool = set(items)
    heads = [i for i in items if not [p for p in _sources(i + ".previous") if p in pool]]
    for head in heads:
        node = head
        while node and node in pool and node not in seen:
            seen.append(node)
            nxt = [n for n in _destinations(node + ".next") if n in pool]
            node = nxt[0] if nxt else None
    return seen + [i for i in items if i not in seen]


def _append(parent, child, enabled_from=None):
    """Puts the child at the end of the parent's list."""
    last = _children(parent)
    cmds.connectAttr(parent + ".listItems", child + ".parentList", force=True)
    if last:
        cmds.connectAttr(last[-1] + ".next", child + ".previous", force=True)
    if enabled_from is not None:
        cmds.connectAttr(enabled_from + ".enabled", child + ".parentEnabled", force=True)


def _unlink(child):
    """Takes the child out of its list, joining its neighbours."""
    prev = _sources(child + ".previous")
    nxt = _destinations(child + ".next")
    for attr in ("previous", "next", "parentList", "parentEnabled"):
        if cmds.attributeQuery(attr, node=child, exists=True):
            _disconnect_all(child, attr)
    if prev and nxt:
        cmds.connectAttr(prev[0] + ".next", nxt[0] + ".previous", force=True)


def _undoable(fn):
    def wrapper(*args, **kwargs):
        cmds.undoInfo(openChunk=True, chunkName="renderSetup." + fn.__name__)
        try:
            return fn(*args, **kwargs)
        finally:
            cmds.undoInfo(closeChunk=True)

    wrapper.__name__ = fn.__name__
    wrapper.__doc__ = fn.__doc__
    return wrapper


def _wrap(node):
    if not _exists(node):
        return None
    t = _type(node)
    cls = {
        "renderSetupLayer": RenderLayer,
        "collection": Collection,
        "renderSettingsCollection": RenderSettingsCollection,
        "simpleSelector": SimpleSelector,
        "absOverride": AbsOverride,
        "absUniqueOverride": AbsUniqueOverride,
        "relOverride": RelOverride,
        "relUniqueOverride": RelUniqueOverride,
        "lightsCollection": LightsCollection,
        "lightsChildCollection": LightsChildCollection,
        "aovCollection": AOVCollection,
        "aovChildCollection": AOVChildCollection,
        "arnoldAOVChildSelector": AOVChildSelector,
    }.get(t)
    return cls(node) if cls else None


def _layer_of(node):
    """The setup layer above a list item."""
    seen = set()
    while node and node not in seen:
        seen.add(node)
        if _exists(node) and _type(node) == "renderSetupLayer":
            return node
        up = _sources(node + ".parentList") if _exists(node) else []
        node = up[0] if up else None
    return None


def _refresh(layer_node):
    """When the setup layer's render layer is the current one, it takes what the setup now says."""
    if not layer_node or not _exists(layer_node):
        return
    legacy = _sources(layer_node + ".legacyRenderLayer")
    if legacy and cmds.editRenderLayerGlobals(query=True, currentRenderLayer=True) == legacy[0]:
        cmds.editRenderLayerGlobals(currentRenderLayer=legacy[0])


def _child_ends(plug):
    """How the children of a plug of three end, for an override's value of the same kind: R, G and B for a colour,
    X, Y and Z for a vector, as the plug's own children end."""
    owner, _, name = plug.partition(".")
    try:
        kids = cmds.attributeQuery(name, node=owner, listChildren=True) or []
    except Exception:
        kids = []
    ends = [k[len(name):] if k.startswith(name) and len(k) > len(name) else axis for k, axis in zip(kids, "XYZ")]
    return ends if len(ends) == 3 and len(set(ends)) == 3 else list("XYZ")


def _unique_child_name(name, default):
    name = (name or "").strip() or default
    return name


# ---------------------------------------------------------------------------------------------------------------------
# Nodes


class _Node(object):
    """A render setup node, held by its UUID so a rename keeps the handle."""

    _kind = None

    def __init__(self, node):
        if not _exists(node):
            raise RuntimeError("%s does not exist" % node)
        self._uuid = (cmds.ls(node, uuid=True) or [None])[0]
        self._last = (cmds.ls(node) or [node])[0]

    def name(self):
        if self._uuid:
            found = cmds.ls(self._uuid) or []
            if found:
                self._last = found[0]
                return found[0]
        if _exists(self._last):
            return self._last
        raise RuntimeError("the render setup node %s has been deleted" % self._last)

    @_undoable
    def setName(self, newName):
        return cmds.rename(self.name(), newName)

    def typeName(self):
        return _type(self.name())

    def typeId(self):
        return _TypeId(self.typeName())

    def __eq__(self, other):
        return isinstance(other, _Node) and other.name() == self.name()

    def __ne__(self, other):
        return not self == other

    def __hash__(self):
        return hash(self._uuid or self._last)

    def __repr__(self):
        try:
            return "<%s %s>" % (type(self).__name__, self.name())
        except RuntimeError:
            return "<%s (deleted)>" % type(self).__name__


class _ListItem(_Node):
    def parent(self):
        up = _sources(self.name() + ".parentList")
        if not up:
            return None
        if _type(up[0]) == "renderSetup":
            return instance()
        return _wrap(up[0])

    def isSelfEnabled(self):
        return bool(cmds.getAttr(self.name() + ".selfEnabled"))

    @_undoable
    def setSelfEnabled(self, value):
        cmds.setAttr(self.name() + ".selfEnabled", bool(value))
        _refresh(_layer_of(self.name()))

    def isEnabled(self):
        """On when it and every list above it are on."""
        node = self.name()
        seen = set()
        while node and node not in seen:
            seen.add(node)
            if cmds.attributeQuery("selfEnabled", node=node, exists=True) and not cmds.getAttr(node + ".selfEnabled"):
                return False
            up = _sources(node + ".parentList")
            node = up[0] if up and _type(up[0]) != "renderSetup" else None
        return True


class SimpleSelector(_Node):
    """What a collection picks: a pattern of names, a static list of nodes, and a kind of node."""

    class _Static(object):
        def __init__(self, selector):
            self._selector = selector

        def asList(self):
            return self._selector._static_list()

        def set(self, nodes):
            self._selector.setStaticSelection("\n".join(_names(nodes)))

        def add(self, nodes):
            have = self.asList()
            self._selector.setStaticSelection("\n".join(have + [n for n in _names(nodes) if n not in have]))

        def remove(self, nodes):
            gone = set(_names(nodes))
            self._selector.setStaticSelection("\n".join(n for n in self.asList() if n not in gone))

        def __len__(self):
            return len(self.asList())

        def __iter__(self):
            return iter(self.asList())

    def __init__(self, node):
        _Node.__init__(self, node)
        self.staticSelection = SimpleSelector._Static(self)

    def _static_list(self):
        text = cmds.getAttr(self.name() + ".staticSelection") or ""
        return [line.strip() for line in text.splitlines() if line.strip()]

    def getPattern(self):
        return cmds.getAttr(self.name() + ".pattern") or ""

    @_undoable
    def setPattern(self, pattern):
        cmds.setAttr(self.name() + ".pattern", pattern or "", type="string")
        _refresh(self._layer())

    def getStaticSelection(self):
        return cmds.getAttr(self.name() + ".staticSelection") or ""

    @_undoable
    def setStaticSelection(self, text):
        cmds.setAttr(self.name() + ".staticSelection", text or "", type="string")
        _refresh(self._layer())

    def getFilterType(self):
        return cmds.getAttr(self.name() + ".typeFilter")

    @_undoable
    def setFilterType(self, value):
        cmds.setAttr(self.name() + ".typeFilter", int(value))
        _refresh(self._layer())

    def collection(self):
        users = _destinations(self.name() + ".collection")
        return _wrap(users[0]) if users else None

    def _layer(self):
        users = _destinations(self.name() + ".collection")
        return _layer_of(users[0]) if users else None


class AOVChildSelector(_Node):
    """What an AOV child collection picks: the one AOV node (`aiAOV`) it names."""

    def getAOVNodeName(self):
        return cmds.getAttr(self.name() + ".arnoldAOVNodeName") or ""

    @_undoable
    def setAOVNodeName(self, name):
        cmds.setAttr(self.name() + ".arnoldAOVNodeName", name or "", type="string")
        _refresh(self._layer())

    def collection(self):
        users = _destinations(self.name() + ".collection")
        return _wrap(users[0]) if users else None

    def _layer(self):
        users = _destinations(self.name() + ".collection")
        return _layer_of(users[0]) if users else None


class Filters(object):
    """The kinds of node a selector takes (render_setup.rs, `typeFilter`)."""

    kAll = 0
    kTransforms = 1
    kShapes = 2
    kShaders = 3
    kLights = 4


def _names(nodes):
    if isinstance(nodes, str):
        nodes = [nodes]
    out = []
    for n in nodes or []:
        n = n.name() if hasattr(n, "name") and callable(n.name) else str(n)
        out.append(n)
    return out


_VALUE_TYPES = {
    "bool": ("bool", None),
    "long": ("long", None),
    "short": ("long", None),
    "byte": ("long", None),
    "char": ("long", None),
    "enum": ("long", None),
    "float": ("double", None),
    "double": ("double", None),
    "doubleLinear": ("double", None),
    "doubleAngle": ("double", None),
    "floatLinear": ("double", None),
    "floatAngle": ("double", None),
    "time": ("double", None),
    "string": (None, "string"),
    "float3": ("float3", None),
    "double3": ("double3", None),
}


class _Override(_ListItem):
    def attributeName(self):
        return cmds.getAttr(self.name() + ".attribute") or ""

    def _value_plug(self):
        node = self.name()
        if not cmds.attributeQuery("attrValue", node=node, exists=True):
            return None
        return node + ".attrValue"

    def getAttrValue(self):
        plug = self._value_plug()
        if plug is None:
            return None
        v = cmds.getAttr(plug)
        if isinstance(v, list) and len(v) == 1 and isinstance(v[0], tuple):
            return v[0]
        return v

    @_undoable
    def setAttrValue(self, value):
        plug = self._value_plug()
        if plug is None:
            raise RuntimeError("%s: finalize the override on a plug before setting its value" % self.name())
        kind = cmds.getAttr(plug, type=True)
        if kind == "string":
            cmds.setAttr(plug, "" if value is None else str(value), type="string")
        elif kind in ("float3", "double3"):
            x, y, z = value
            cmds.setAttr(plug, x, y, z, type=kind)
        else:
            cmds.setAttr(plug, value)
        _refresh(_layer_of(self.name()))

    def _make_value(self, plug):
        """Gives the override an `attrValue` of the plug's type, holding the plug's value now."""
        kind = cmds.getAttr(plug, type=True)
        if kind not in _VALUE_TYPES:
            raise RuntimeError("%s: an override of a %s attribute is not done yet" % (plug, kind))
        at, dt = _VALUE_TYPES[kind]
        node = self.name()
        if cmds.attributeQuery("attrValue", node=node, exists=True):
            cmds.deleteAttr(node + ".attrValue")
        if dt:
            cmds.addAttr(node, longName="attrValue", shortName="atv", dataType=dt)
        elif at in ("float3", "double3"):
            child = "float" if at == "float3" else "double"
            cmds.addAttr(node, longName="attrValue", shortName="atv", attributeType=at, usedAsColor=kind == "float3")
            for end in _child_ends(plug):
                cmds.addAttr(node, longName="attrValue" + end, shortName="atv" + end.lower(), attributeType=child, parent="attrValue")
        else:
            cmds.addAttr(node, longName="attrValue", shortName="atv", attributeType=at)
        value = cmds.getAttr(plug)
        target = node + ".attrValue"
        if dt:
            cmds.setAttr(target, value or "", type="string")
        elif at in ("float3", "double3"):
            x, y, z = value[0]
            cmds.setAttr(target, x, y, z, type=at)
        else:
            cmds.setAttr(target, value)


class AbsOverride(_Override):
    """An absolute value for an attribute, on every object of its collection that has it."""

    @_undoable
    def finalize(self, plugName):
        """Takes the attribute from the plug (`node.attr`), and the plug's value as the override's value."""
        if "." not in plugName:
            raise RuntimeError("finalize: %s is not a plug (node.attribute)" % plugName)
        if not cmds.objExists(plugName):
            raise RuntimeError("finalize: %s does not exist" % plugName)
        attr = plugName.split(".", 1)[1]
        node = plugName.split(".", 1)[0]
        long_name = cmds.attributeQuery(attr, node=node, longName=True)
        self._make_value(plugName)
        cmds.setAttr(self.name() + ".attribute", long_name, type="string")
        _refresh(_layer_of(self.name()))


class AbsUniqueOverride(AbsOverride):
    """An absolute value for one node's attribute, the node named."""

    def targetNodeName(self):
        return cmds.getAttr(self.name() + ".targetNodeName") or ""

    @_undoable
    def finalize(self, plugName):
        if "." not in plugName or not cmds.objExists(plugName):
            raise RuntimeError("finalize: %s is not a plug in the scene" % plugName)
        node, attr = plugName.split(".", 1)
        long_name = cmds.attributeQuery(attr, node=node, longName=True)
        self._make_value(plugName)
        cmds.setAttr(self.name() + ".attribute", long_name, type="string")
        cmds.setAttr(self.name() + ".targetNodeName", node, type="string")
        _refresh(_layer_of(self.name()))


# The kinds of plug a relative override takes, and the type its multiply and offset are made with.
_RELATIVE_TYPES = {
    "long": "double",
    "short": "double",
    "byte": "double",
    "char": "double",
    "float": "double",
    "double": "double",
    "doubleLinear": "double",
    "doubleAngle": "double",
    "floatLinear": "double",
    "floatAngle": "double",
    "time": "double",
    "float3": "float3",
    "double3": "double3",
}


class RelOverride(_Override):
    """Scales and shifts a number or a colour on every object of its collection that has it: the value outside the
    layer (or the one an override before it in the layer set) times `multiply`, plus `offset`."""

    def multiplyPlugName(self):
        return self.name() + ".multiply"

    def offsetPlugName(self):
        return self.name() + ".offset"

    def _get(self, attr):
        node = self.name()
        if not cmds.attributeQuery(attr, node=node, exists=True):
            return None
        v = cmds.getAttr(node + "." + attr)
        if isinstance(v, list) and len(v) == 1 and isinstance(v[0], tuple):
            return v[0]
        return v

    def _set(self, attr, value):
        node = self.name()
        if not cmds.attributeQuery(attr, node=node, exists=True):
            raise RuntimeError("%s: finalize the override on a plug before setting its %s" % (node, attr))
        plug = node + "." + attr
        kind = cmds.getAttr(plug, type=True)
        if kind in ("float3", "double3"):
            if isinstance(value, (int, float)):
                value = (value, value, value)
            x, y, z = value
            cmds.setAttr(plug, x, y, z, type=kind)
        else:
            if not isinstance(value, (int, float)) or isinstance(value, bool):
                raise RuntimeError("%s: %s takes a number, not %r" % (node, attr, value))
            cmds.setAttr(plug, value)
        _refresh(_layer_of(node))

    def getMultiply(self):
        return self._get("multiply")

    def getOffset(self):
        return self._get("offset")

    @_undoable
    def setMultiplyVal(self, value):
        self._set("multiply", value)

    @_undoable
    def setOffsetVal(self, value):
        self._set("offset", value)

    def _make_factors(self, plug):
        """Gives the override a `multiply` of 1 and an `offset` of 0, of the plug's kind."""
        kind = cmds.getAttr(plug, type=True)
        if kind not in _RELATIVE_TYPES:
            raise RuntimeError("%s: a relative override takes a number or a colour, not a %s attribute" % (plug, kind))
        at = _RELATIVE_TYPES[kind]
        node = self.name()
        for attr, default in (("multiply", 1.0), ("offset", 0.0)):
            if cmds.attributeQuery(attr, node=node, exists=True):
                cmds.deleteAttr(node + "." + attr)
            if at in ("float3", "double3"):
                child = "float" if at == "float3" else "double"
                cmds.addAttr(node, longName=attr, shortName=attr, attributeType=at, usedAsColor=kind == "float3")
                for end in _child_ends(plug):
                    cmds.addAttr(node, longName=attr + end, shortName=attr + end, attributeType=child, parent=attr, defaultValue=default)
                cmds.setAttr(node + "." + attr, default, default, default, type=at)
            else:
                cmds.addAttr(node, longName=attr, shortName=attr, attributeType=at, defaultValue=default)
                cmds.setAttr(node + "." + attr, default)

    def _plug_parts(self, plugName):
        if "." not in plugName or not cmds.objExists(plugName):
            raise RuntimeError("finalize: %s is not a plug in the scene" % plugName)
        node, attr = plugName.split(".", 1)
        return node, cmds.attributeQuery(attr, node=node, longName=True)

    @_undoable
    def finalize(self, plugName):
        """Takes the attribute from the plug (`node.attr`), with a multiply of 1 and an offset of 0."""
        node, long_name = self._plug_parts(plugName)
        self._make_factors(plugName)
        cmds.setAttr(self.name() + ".attribute", long_name, type="string")
        _refresh(_layer_of(self.name()))


class RelUniqueOverride(RelOverride):
    """Scales and shifts one node's number or colour, the node named."""

    def targetNodeName(self):
        return cmds.getAttr(self.name() + ".targetNodeName") or ""

    @_undoable
    def finalize(self, plugName):
        node, long_name = self._plug_parts(plugName)
        self._make_factors(plugName)
        cmds.setAttr(self.name() + ".attribute", long_name, type="string")
        cmds.setAttr(self.name() + ".targetNodeName", node, type="string")
        _refresh(_layer_of(self.name()))


class Collection(_ListItem):
    """Objects picked by its selector, the overrides set on them, and collections that pick among them."""

    def getSelector(self):
        sel = _sources(self.name() + ".selector")
        return _wrap(sel[0]) if sel else None

    def getChildren(self):
        return [w for w in (_wrap(c) for c in _children(self.name())) if w is not None]

    def getCollections(self):
        return [c for c in self.getChildren() if isinstance(c, Collection)]

    def getOverrides(self):
        return [c for c in self.getChildren() if isinstance(c, _Override)]

    def getCollectionByName(self, name, nested=False):
        for c in self.getCollections():
            if c.name() == name:
                return c
            if nested:
                found = c.getCollectionByName(name, nested=True)
                if found:
                    return found
        return None

    def _new_selector(self, node, name):
        sel = cmds.createNode("simpleSelector", name=name + "Selector", skipSelect=True)
        cmds.connectAttr(sel + ".collection", node + ".selector", force=True)
        return sel

    @_undoable
    def createCollection(self, name):
        """A collection under this one, picking among what this one picks."""
        node = _make_collection("collection", name, self.name(), self)
        mine = _sources(self.name() + ".selector")
        theirs = _sources(node + ".selector")
        if mine and theirs:
            cmds.connectAttr(mine[0] + ".output", theirs[0] + ".input", force=True)
        _refresh(_layer_of(self.name()))
        return Collection(node)

    @_undoable
    def createOverride(self, overrideName, overrideType):
        """An override of the type (typeIDs.absOverride, .absUniqueOverride, .relOverride, .relUniqueOverride); finalize
        gives it its plug."""
        type_name = overrideType.typeName() if isinstance(overrideType, _TypeId) else str(overrideType)
        if type_name not in ("absOverride", "absUniqueOverride", "relOverride", "relUniqueOverride"):
            raise RuntimeError("createOverride: a %s is kept from files but cannot be made yet" % type_name)
        node = cmds.createNode(type_name, name=_unique_child_name(overrideName, type_name), skipSelect=True)
        _append(self.name(), node, enabled_from=self.name())
        return _wrap(node)

    @_undoable
    def createAbsoluteOverride(self, nodeName, attrName):
        """An absolute override of the attribute, its value taken from that node's."""
        o = self.createOverride(attrName, typeIDs.absOverride)
        o.finalize(nodeName + "." + attrName)
        return o

    @_undoable
    def createRelativeOverride(self, nodeName, attrName):
        """A relative override of the attribute, multiplying by 1 and adding 0 until set."""
        o = self.createOverride(attrName, typeIDs.relOverride)
        o.finalize(nodeName + "." + attrName)
        return o

    @_undoable
    def detachChild(self, child):
        _unlink(child.name())


class RenderSettingsCollection(Collection):
    """The render settings nodes, whose overrides each name the node they set."""

    @_undoable
    def createAbsoluteOverride(self, nodeName, attrName):
        o = self.createOverride(attrName, typeIDs.absUniqueOverride)
        o.finalize(nodeName + "." + attrName)
        return o

    @_undoable
    def createRelativeOverride(self, nodeName, attrName):
        o = self.createOverride(attrName, typeIDs.relUniqueOverride)
        o.finalize(nodeName + "." + attrName)
        return o


class LightsCollection(Collection):
    """A layer's lights: it picks every light in the scene, so each is in the layer, and holds a collection for each
    light the layer changes."""

    @_undoable
    def createCollection(self, name):
        """A collection of one light under it: its selector takes lights. When `name` is a node in the scene (a light or
        its transform), the selector names it; else it names none until given one."""
        node = _make_collection("lightsChildCollection", name, self.name(), self)
        sel = _sources(node + ".selector")[0]
        cmds.setAttr(sel + ".typeFilter", Filters.kLights)
        if name and cmds.objExists(name):
            cmds.setAttr(sel + ".staticSelection", name, type="string")
        _refresh(_layer_of(self.name()))
        return LightsChildCollection(node)


class LightsChildCollection(Collection):
    """One light of a layer, and the overrides on it."""


class AOVCollection(Collection):
    """A layer's AOVs: a collection for each AOV the layer changes."""

    @_undoable
    def createCollection(self, name):
        """A collection of one AOV under it. When an AOV node is named `name` or `aiAOV_` and `name`, its selector
        names that node; else it names none until setAOVNodeName."""
        node = _make_collection("aovChildCollection", name, self.name(), self, selector_type="arnoldAOVChildSelector")
        sel = _sources(node + ".selector")[0]
        for candidate in (name, "aiAOV_" + (name or "")):
            if candidate and cmds.objExists(candidate) and cmds.nodeType(candidate) == "aiAOV":
                cmds.setAttr(sel + ".arnoldAOVNodeName", candidate, type="string")
                break
        _refresh(_layer_of(self.name()))
        return AOVChildCollection(node)


class AOVChildCollection(Collection):
    """One AOV of a layer, and the overrides on its node (`enabled` above all)."""


def _make_collection(type_name, name, parent, parent_obj, selector_type="simpleSelector"):
    node = cmds.createNode(type_name, name=_unique_child_name(name, type_name), skipSelect=True)
    sel = cmds.createNode(selector_type, name=node + "Selector", skipSelect=True)
    cmds.connectAttr(sel + ".collection", node + ".selector", force=True)
    enabled_from = parent if parent_obj is not None and _type(parent) in _COLLECTION_TYPES else None
    _append(parent, node, enabled_from=enabled_from)
    return node


def _delete_item(node):
    """Deletes a list item, what is under it and its selector."""
    for child in _children(node) if cmds.attributeQuery("listItems", node=node, exists=True) else []:
        _delete_item(child)
    if cmds.attributeQuery("selector", node=node, exists=True):
        for sel in _sources(node + ".selector"):
            cmds.delete(sel)
    _unlink(node)
    cmds.delete(node)


class RenderLayer(_ListItem):
    """A render setup layer: its collections, and the render layer it drives."""

    def _legacy(self):
        found = _sources(self.name() + ".legacyRenderLayer")
        return found[0] if found else None

    def _getLegacyNodeName(self):
        return self._legacy()

    def getChildren(self):
        return [w for w in (_wrap(c) for c in _children(self.name())) if w is not None]

    def getCollections(self):
        return [c for c in self.getChildren() if isinstance(c, Collection)]

    def getCollectionByName(self, name, nested=False):
        for c in self.getCollections():
            if c.name() == name:
                return c
            if nested:
                found = c.getCollectionByName(name, nested=True)
                if found:
                    return found
        return None

    def hasCollection(self, name):
        return self.getCollectionByName(name, nested=True) is not None

    @_undoable
    def createCollection(self, name):
        node = _make_collection("collection", name, self.name(), None)
        _refresh(self.name())
        return Collection(node)

    def _special(self, cls):
        for c in self.getCollections():
            if type(c) is cls:
                return c
        return None

    def hasLightsCollectionInstance(self):
        return self._special(LightsCollection) is not None

    @_undoable
    def lightsCollectionInstance(self):
        """The layer's lights collection, made the first time it is asked for: it picks every light."""
        found = self._special(LightsCollection)
        if found:
            return found
        node = _make_collection("lightsCollection", "LightsCollection", self.name(), None)
        sel = _sources(node + ".selector")[0]
        cmds.setAttr(sel + ".pattern", "*", type="string")
        cmds.setAttr(sel + ".typeFilter", Filters.kLights)
        _refresh(self.name())
        return LightsCollection(node)

    def hasAOVCollectionInstance(self):
        return self._special(AOVCollection) is not None

    @_undoable
    def aovCollectionInstance(self):
        """The layer's AOV collection, made the first time it is asked for."""
        found = self._special(AOVCollection)
        if found:
            return found
        node = _make_collection("aovCollection", "AOVCollection", self.name(), None)
        return AOVCollection(node)

    def hasRenderSettingsCollectionInstance(self):
        return any(isinstance(c, RenderSettingsCollection) for c in self.getCollections())

    @_undoable
    def renderSettingsCollectionInstance(self):
        """The layer's render settings collection, made the first time it is asked for."""
        found = self._special(RenderSettingsCollection)
        if found:
            return found
        node = _make_collection("renderSettingsCollection", "RenderSettingsCollection", self.name(), None)
        sel = _sources(node + ".selector")[0]
        cmds.setAttr(sel + ".staticSelection", "defaultRenderGlobals\ndefaultResolution", type="string")
        return RenderSettingsCollection(node)

    @_undoable
    def detachCollection(self, coll):
        _unlink(coll.name())
        _refresh(self.name())

    def isVisible(self):
        legacy = self._legacy()
        return bool(legacy) and cmds.editRenderLayerGlobals(query=True, currentRenderLayer=True) == legacy

    def isRenderable(self):
        legacy = self._legacy()
        return bool(legacy) and bool(cmds.getAttr(legacy + ".renderable"))

    @_undoable
    def setRenderable(self, value):
        legacy = self._legacy()
        if legacy:
            cmds.setAttr(legacy + ".renderable", bool(value))

    @_undoable
    def setName(self, newName):
        new = cmds.rename(self.name(), newName)
        legacy = self._legacy()
        if legacy:
            cmds.rename(legacy, _LEGACY_PREFIX + new)
        return new


class DefaultRenderLayer(object):
    """The layer outside the render setup: every object, no overrides."""

    def name(self):
        return _DEFAULT

    def _getLegacyNodeName(self):
        return _DEFAULT

    def isVisible(self):
        return cmds.editRenderLayerGlobals(query=True, currentRenderLayer=True) == _DEFAULT

    def isRenderable(self):
        return bool(cmds.getAttr(_DEFAULT + ".renderable"))

    def setRenderable(self, value):
        cmds.setAttr(_DEFAULT + ".renderable", bool(value))

    def __eq__(self, other):
        return isinstance(other, DefaultRenderLayer)

    def __ne__(self, other):
        return not self == other

    def __hash__(self):
        return hash(_DEFAULT)

    def __repr__(self):
        return "<DefaultRenderLayer>"


class RenderSetup(_Node):
    """The render setup: its render layers, as a list."""

    def getRenderLayers(self):
        return [RenderLayer(n) for n in _children(self.name()) if _type(n) == "renderSetupLayer"]

    def getRenderLayer(self, renderLayerName):
        for layer in self.getRenderLayers():
            if layer.name() == renderLayerName:
                return layer
        raise Exception("Render layer %s not found" % renderLayerName)

    def getDefaultRenderLayer(self):
        return DefaultRenderLayer()

    def getVisibleRenderLayer(self):
        current = cmds.editRenderLayerGlobals(query=True, currentRenderLayer=True)
        for layer in self.getRenderLayers():
            if layer._legacy() == current:
                return layer
        return DefaultRenderLayer()

    @_undoable
    def createRenderLayer(self, renderLayerName):
        """A setup layer at the end of the list, and the render layer it drives (`rs_` and its name)."""
        _ensure_plugin()
        name = (renderLayerName or "").strip() or "layer"
        node = cmds.createNode("renderSetupLayer", name=name, skipSelect=True)
        legacy = cmds.createRenderLayer(name=_LEGACY_PREFIX + node, empty=True)
        cmds.connectAttr(legacy + ".message", node + ".legacyRenderLayer", force=True)
        setup = self.name()
        first = [n for n in _children(setup)]
        _append(setup, node)
        if not first:
            cmds.connectAttr(node + ".message", setup + ".firstRenderLayer", force=True)
        cmds.connectAttr(node + ".message", setup + ".lastRenderLayer", force=True)
        return RenderLayer(node)

    @_undoable
    def detachRenderLayer(self, renderLayer):
        """Takes the layer out of the setup's list; it and its render layer stay in the scene."""
        node = renderLayer.name()
        setup = self.name()
        if renderLayer.isVisible():
            cmds.editRenderLayerGlobals(currentRenderLayer=_DEFAULT)
        _unlink(node)
        _relink_ends(setup)

    @_undoable
    def switchToLayer(self, renderLayer):
        """Makes the layer the visible one: its render layer current, holding what the setup says. None or the
        default layer goes back to the scene outside the setup."""
        if renderLayer is None or isinstance(renderLayer, DefaultRenderLayer):
            cmds.editRenderLayerGlobals(currentRenderLayer=_DEFAULT)
            return
        legacy = renderLayer._legacy()
        if not legacy:
            raise RuntimeError("%s drives no render layer" % renderLayer.name())
        cmds.editRenderLayerGlobals(currentRenderLayer=legacy)

    def switchToLayerUsingLegacyName(self, renderLayerName):
        if renderLayerName == _DEFAULT:
            return self.switchToLayer(None)
        for layer in self.getRenderLayers():
            if layer._legacy() == renderLayerName:
                return self.switchToLayer(layer)
        raise Exception("Render layer %s not found" % renderLayerName)

    @_undoable
    def clearAll(self):
        """Deletes every layer of the setup and the render layers they drive, back on the default layer."""
        cmds.editRenderLayerGlobals(currentRenderLayer=_DEFAULT)
        for layer in self.getRenderLayers():
            delete(layer)


def _relink_ends(setup):
    for attr in ("firstRenderLayer", "lastRenderLayer"):
        _disconnect_all(setup, attr)
    items = _children(setup)
    if items:
        cmds.connectAttr(items[0] + ".message", setup + ".firstRenderLayer", force=True)
        cmds.connectAttr(items[-1] + ".message", setup + ".lastRenderLayer", force=True)


def hasInstance():
    return bool(cmds.ls(type="renderSetup"))


def instance():
    """The scene's render setup, made when there is none."""
    found = cmds.ls(type="renderSetup") if _plugin_types() else []
    if found:
        return RenderSetup(found[0])
    _ensure_plugin()
    found = cmds.ls(type="renderSetup")
    if found:
        return RenderSetup(found[0])
    return RenderSetup(_create_setup())


def _plugin_types():
    try:
        return bool(cmds.pluginInfo(_PLUGIN, query=True, loaded=True))
    except Exception:
        return False


@_undoable
def _create_setup():
    return cmds.createNode("renderSetup", name=_SETUP, skipSelect=True)


# renderLayer module functions


def create(name):
    return instance().createRenderLayer(name)


@_undoable
def delete(renderLayer):
    """Deletes the layer, its collections and overrides, and the render layer it drives."""
    if isinstance(renderLayer, DefaultRenderLayer):
        raise RuntimeError("the default render layer cannot be deleted")
    node = renderLayer.name()
    legacy = renderLayer._legacy()
    if renderLayer.isVisible():
        cmds.editRenderLayerGlobals(currentRenderLayer=_DEFAULT)
    setup = _sources(node + ".parentList")
    _delete_item(node)
    if setup and _exists(setup[0]):
        _relink_ends(setup[0])
    if legacy and _exists(legacy):
        cmds.delete(legacy)


# collection and override module functions


@_undoable
def deleteCollection(coll):
    layer = _layer_of(coll.name())
    _delete_item(coll.name())
    _refresh(layer)


@_undoable
def deleteOverride(ov):
    layer = _layer_of(ov.name())
    _delete_item(ov.name())
    _refresh(layer)


def nameToUserNode(name):
    """The render setup object for a node of the setup by name (a layer, collection, selector or override), or None
    for a name not in the scene or a node of another type. maya.app.renderSetup.model.utils shows it."""
    return _wrap(name) if name else None
