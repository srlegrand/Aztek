//! The names the reference's renderer gives its settings nodes and itself. Scenes and scripts written for the
//! reference use them, so each one answers for Harold's own: looking a node up, creating one with `-s` from a file,
//! `renderer -exists`. Saving a scene writes these names again, so the file keeps its settings when the reference
//! opens it. Everything else in Aztek uses Harold's names. This file is the only place the old names are kept.

/// (the reference's name, Harold's) for the settings nodes every scene has.
pub const NODE_NAMES: &[(&str, &str)] = &[
    ("defaultArnoldRenderOptions", "defaultHaroldRenderOptions"),
    ("defaultArnoldFilter", "defaultHaroldFilter"),
    ("defaultArnoldDriver", "defaultHaroldDriver"),
    ("defaultArnoldDisplayDriver", "defaultHaroldDisplayDriver"),
];

/// Harold's name in the renderer registry and in defaultRenderGlobals.currentRenderer.
pub const RENDERER: &str = "harold";
/// The same renderer under the reference's name.
pub const FILE_RENDERER: &str = "arnold";

/// The render command under the reference's name: hrender with the same flags.
pub const RENDER_COMMAND: &str = "arnoldRender";

/// The renderer name a script or file gave, as Harold's: the reference's name becomes "harold".
pub fn renderer(name: &str) -> &str {
    if name == FILE_RENDERER { RENDERER } else { name }
}

/// Harold's name for a node name or path, keeping any namespace and parents: `ns:defaultArnoldFilter` is
/// `ns:defaultHaroldFilter`. Any other name comes back as it is.
pub fn node_name(name: &str) -> std::borrow::Cow<'_, str> {
    let (ns, leaf) = match name.rfind([':', '|']) {
        Some(i) => name.split_at(i + 1),
        None => ("", name),
    };
    match NODE_NAMES.iter().find(|(old, _)| *old == leaf) {
        Some((_, new)) => std::borrow::Cow::Owned(format!("{ns}{new}")),
        None => std::borrow::Cow::Borrowed(name),
    }
}

/// A scene file's text with Harold's names put back as the reference's: the settings nodes, and the renderer
/// defaultRenderGlobals names.
pub fn to_file_names(text: &str) -> String {
    let mut out = text.to_string();
    for (old, new) in NODE_NAMES {
        out = out.replace(new, old);
    }
    out.replace(
        &format!("\".ren\" -type \"string\" \"{RENDERER}\""),
        &format!("\".ren\" -type \"string\" \"{FILE_RENDERER}\""),
    )
}

/// How an aliased attribute's children are named in the reference's files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compound {
    /// No children.
    None,
    /// A colour: the name with r, g, b after it (`scr`), which Harold writes name + R, G, B (`colorR`).
    Colour,
}

/// Where a reference attribute name is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Every plug a file names: setAttr, connectAttr and the rest.
    Any,
    /// Connections only: the name also means something else, on Harold's node, when it is given a value.
    Connection,
}

/// A name the reference gives an attribute of one node type, and Harold's for it. The names are scoped to the node type: a
/// plain `sc` is Harold's shadowColor on a light, and means colour only on a sky dome.
#[derive(Clone, Copy, Debug)]
pub struct AttrAlias {
    pub node_type: &'static str,
    pub name: &'static str,
    pub harold: &'static str,
    pub compound: Compound,
    pub scope: Scope,
    /// Harold keeps the connection in a list, where the reference's plug is a single one: an index is added when none is given.
    pub slot: bool,
}

const fn alias(node_type: &'static str, name: &'static str, harold: &'static str, compound: Compound, scope: Scope, slot: bool) -> AttrAlias {
    AttrAlias { node_type, name, harold, compound, scope, slot }
}

/// The reference's attribute names that differ from Harold's, by node type. Add a line here for each new one: nothing else
/// in the reader knows the reference's names.
pub const ATTR_ALIASES: &[AttrAlias] = &[
    // The sky dome's colour, which an aiPhysicalSky or an image feeds.
    alias("aiSkyDomeLight", "sc", "color", Compound::Colour, Scope::Any, false),
    // The sky's output colour.
    alias("aiPhysicalSky", "out", "outColor", Compound::Colour, Scope::Any, false),
    // Background (Legacy): the options node's background plug takes a node's message. Harold's `background` is the colour
    // the render shows where nothing is hit, so only a connection to it is taken for the node.
    alias("aiOptions", "background", "aiBackground", Compound::None, Scope::Connection, true),
];

/// Harold's name for one attribute name of a node type as the reference's file gives it, without an index. Any other name
/// comes back as it is, so Harold's own names and Maya's keep working. `in_connection` says the name is in a connectAttr.
pub fn attr_name<'a>(node_type: &str, name: &'a str, in_connection: bool) -> std::borrow::Cow<'a, str> {
    for a in ATTR_ALIASES.iter().filter(|a| a.node_type == node_type && (a.scope == Scope::Any || in_connection)) {
        if name == a.name {
            return std::borrow::Cow::Borrowed(a.harold);
        }
        if a.compound == Compound::Colour {
            if let Some(ch) = name.strip_prefix(a.name) {
                if let Some(k) = ["r", "g", "b"].iter().position(|c| *c == ch) {
                    return std::borrow::Cow::Owned(format!("{}{}", a.harold, ["R", "G", "B"][k]));
                }
            }
        }
    }
    std::borrow::Cow::Borrowed(name)
}

/// Harold's names for a plug path a file gives for a node type: `sc`, `scr`, `sc.scr`, `ip[0].ig`. Each part is translated
/// before anything looks it up, so a name the reference means one way is never found as the same name meaning another. An
/// index on a part stays with it.
pub fn attr_path(node_type: &str, path: &str, in_connection: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    for part in path.split('.') {
        let (name, index) = match part.find('[') {
            Some(i) => part.split_at(i),
            None => (part, ""),
        };
        let translated = attr_name(node_type, name, in_connection);
        let slot = index.is_empty() && ATTR_ALIASES.iter().any(|a| a.slot && a.node_type == node_type && a.harold == translated && (a.scope == Scope::Any || in_connection));
        parts.push(if slot { format!("{translated}[0]") } else { format!("{translated}{index}") });
    }
    parts.join(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_domes_sc_is_its_colour() {
        assert_eq!(attr_name("aiSkyDomeLight", "sc", false), "color");
        assert_eq!(attr_name("aiSkyDomeLight", "scr", false), "colorR");
        assert_eq!(attr_name("aiSkyDomeLight", "scb", true), "colorB");
        assert_eq!(attr_path("aiSkyDomeLight", "sc.scg", false), "color.colorG");
    }

    #[test]
    fn sc_stays_the_shadow_colour_on_other_nodes_and_by_its_long_name() {
        // The name is scoped to the node type: a light's own sc is Harold's shadowColor.
        assert_eq!(attr_name("aiAreaLight", "sc", false), "sc");
        assert_eq!(attr_name("pointLight", "sc", true), "sc");
        assert_eq!(attr_name("aiSkyDomeLight", "shadowColor", false), "shadowColor");
        assert_eq!(attr_name("aiSkyDomeLight", "color", false), "color");
    }

    #[test]
    fn the_physical_skys_out_is_its_output_colour() {
        assert_eq!(attr_name("aiPhysicalSky", "out", true), "outColor");
        assert_eq!(attr_name("aiPhysicalSky", "outr", true), "outColorR");
        assert_eq!(attr_name("aiPhysicalSky", "turbidity", true), "turbidity");
        assert_eq!(attr_name("aiStandardSurface", "out", true), "out");
    }

    #[test]
    fn the_background_plug_is_a_connection_only() {
        assert_eq!(attr_path("aiOptions", "background", true), "aiBackground[0]");
        assert_eq!(attr_path("aiOptions", "background[1]", true), "aiBackground[1]");
        // A value given to it is Harold's colour.
        assert_eq!(attr_path("aiOptions", "background", false), "background");
        assert_eq!(attr_path("aiOptions", "atmosphere", true), "atmosphere");
    }

    #[test]
    fn indices_and_other_names_pass_through() {
        assert_eq!(attr_path("mesh", "uvst[0].uvsp[0:13]", false), "uvst[0].uvsp[0:13]");
        assert_eq!(attr_path("aiSkyDomeLight", "ws[2]", true), "ws[2]");
    }
}
