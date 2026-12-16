//! The modelling node's edits as a list in Aztek's own scene text (`.aza`, and `.azb`, which holds the same text).
//!
//! `.ma` carries an `azPolyEdits` node's edits as one string, the only way the reference can carry them. In `.aza`
//! each edit is a statement of its own under the node, its settings one per line:
//!
//! ```text
//! createNode azPolyEdits -n "boxEdits";
//!     polyEdit "polyBevel3" -components "e[0]" -on true -symmetryAxis -1 -symmetryOffset 0.0
//!         -setting "offset" 0.25
//!         -setting "segments" 3;
//!     polyEdit "polyTweak" -on true -points [[2,0.0,0.4,0.0]];
//! ```
//!
//! The statement's first word is the edit's kind. Each `-name value` after it is one field of the edit and each
//! `-setting "name" value` one of its settings; values are written as JSON values. `-settings {}` stands for an edit
//! whose settings are empty. Writing goes from the `.ma` text to the list and reading from the list back to the
//! `.ma` text, so the reader of scene text is the same for every form. A list is written only when reading it back
//! gives the very string it came from; anything else stays the `.ma` line.

use serde_json::{Map, Value};
use std::fmt::Write as _;

/// The statement word of one edit.
pub const STATEMENT: &str = "polyEdit";
const NODE_LINE: &str = "createNode azPolyEdits ";
const EDITS_LINE: &str = "\tsetAttr \".edits\" -type \"string\" ";

/// `.ma` text with each modelling node's edits string written as a list of `polyEdit` statements.
pub fn to_lists(text: &str) -> String {
    if !text.contains(NODE_LINE) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut in_node = false;
    for line in text.split_inclusive('\n') {
        if line.starts_with("createNode ") {
            in_node = line.starts_with(NODE_LINE);
        } else if !line.starts_with('\t') {
            in_node = false;
        }
        if in_node {
            if let Some(list) = line.strip_prefix(EDITS_LINE).and_then(list_of_line) {
                out.push_str(&list);
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

/// The statements for one `setAttr ".edits"` line's value (what follows the type), or None to keep the line.
fn list_of_line(rest: &str) -> Option<String> {
    let rest = rest.trim_end().strip_suffix(';')?.trim_end();
    let json = unquote(rest)?;
    let Ok(Value::Array(edits)) = serde_json::from_str::<Value>(&json) else { return None };
    if edits.is_empty() {
        return None;
    }
    let mut list = String::new();
    for e in &edits {
        list.push_str(&statement(e)?);
    }
    // Only a list that gives back the same string is written.
    let (back, notes) = edits_of_list(&list);
    (notes.is_empty() && Value::Array(back).to_string() == json).then_some(list)
}

/// One edit as a statement, or None when it is not an object with a kind.
fn statement(e: &Value) -> Option<String> {
    let o = e.as_object()?;
    let ty = o.get("type")?.as_str()?;
    let mut s = String::new();
    let _ = write!(s, "\t{STATEMENT} {}", Value::String(ty.to_string()));
    for (k, v) in o {
        if k == "type" || k == "settings" {
            continue;
        }
        if !is_name(k) || k == "setting" {
            return None;
        }
        let _ = write!(s, " -{k} {v}");
    }
    match o.get("settings") {
        None => {}
        Some(Value::Object(m)) if m.is_empty() => s.push_str(" -settings {}"),
        Some(Value::Object(m)) => {
            for (k, v) in m {
                let _ = write!(s, "\n\t\t-setting {} {v}", Value::String(k.clone()));
            }
        }
        Some(other) => {
            let _ = write!(s, " -settings {other}");
        }
    }
    s.push_str(";\n");
    Some(s)
}

fn is_name(k: &str) -> bool {
    let mut c = k.chars();
    c.next().is_some_and(|f| f.is_ascii_alphabetic() || f == '_') && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
}

/// Scene text with every run of `polyEdit` statements under a modelling node turned back into the `.ma` line, and a
/// note for each statement that could not be read (left out; the rest are kept).
pub fn from_lists(text: &str) -> (String, Vec<String>) {
    if !text.contains(STATEMENT) {
        return (text.to_string(), Vec::new());
    }
    let mut out = String::with_capacity(text.len());
    let mut notes = Vec::new();
    let mut in_node = false;
    let mut node = String::new();
    let mut at = 0usize;
    let mut line_no = 1usize;
    while at < text.len() {
        let end = text[at..].find('\n').map_or(text.len(), |i| at + i + 1);
        let line = &text[at..end];
        if line.starts_with("createNode ") {
            in_node = line.starts_with(NODE_LINE);
            node = line.split("-n \"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("").to_string();
        } else if !line.starts_with('\t') {
            in_node = false;
        }
        if in_node && is_statement(line) {
            // The run of statements from here.
            let start = at;
            let mut stop = at;
            while stop < text.len() && is_statement(&text[stop..]) {
                stop = statement_end(text, stop);
            }
            let block = &text[start..stop];
            let (edits, more) = edits_of_list(block);
            notes.extend(more.iter().map(|n| format!("{node}: {}", shift_line(n, line_no))));
            out.push_str(EDITS_LINE);
            out.push_str(&quote(&Value::Array(edits).to_string()));
            out.push_str(";\n");
            line_no += block.matches('\n').count();
            at = stop;
            continue;
        }
        out.push_str(line);
        line_no += 1;
        at = end;
    }
    (out, notes)
}

fn is_statement(line: &str) -> bool {
    line.trim_start_matches([' ', '\t']).strip_prefix(STATEMENT).is_some_and(|r| r.starts_with([' ', '\t']))
}

/// Line numbers in notes are counted from the run's first line; this makes them the file's.
fn shift_line(note: &str, first: usize) -> String {
    let Some((head, rest)) = note.split_once("line ") else { return note.to_string() };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    match digits.parse::<usize>() {
        Ok(n) => format!("{head}line {}{}", n + first - 1, &rest[digits.len()..]),
        Err(_) => note.to_string(),
    }
}

/// Where the statement starting at `at` ends: after its `;` and the end of that line. A statement that cannot be
/// read to its `;` ends with the last of its lines that go on with a flag, or with a line ending in `;`.
fn statement_end(text: &str, at: usize) -> usize {
    let line_end = |i: usize| text[i..].find('\n').map_or(text.len(), |k| i + k + 1);
    let mut p = Parser { s: text, i: at };
    if p.statement().is_ok() {
        return line_end(p.i);
    }
    let mut i = line_end(at);
    if text[at..i].trim_end().ends_with(';') {
        return i;
    }
    while i < text.len() {
        let e = line_end(i);
        let line = &text[i..e];
        if !line.trim_start().starts_with('-') {
            return i;
        }
        i = e;
        if line.trim_end().ends_with(';') {
            return i;
        }
    }
    text.len()
}

/// The edits a run of statements holds, and a note for each one that cannot be read.
fn edits_of_list(block: &str) -> (Vec<Value>, Vec<String>) {
    let mut edits = Vec::new();
    let mut notes = Vec::new();
    let mut at = 0usize;
    while at < block.len() {
        let rest = &block[at..];
        let skip = rest.len() - rest.trim_start().len();
        if skip == rest.len() {
            break;
        }
        let start = at + skip;
        let line = 1 + block[..start].matches('\n').count();
        let mut p = Parser { s: block, i: start };
        match p.statement() {
            Ok(e) => {
                edits.push(e);
                at = p.i;
            }
            Err(why) => {
                notes.push(format!("line {line}: an edit that cannot be read was left out ({why})"));
                let end = statement_end(block, start);
                at = if end > start { end } else { block.len() };
            }
        }
    }
    (edits, notes)
}

struct Parser<'a> {
    s: &'a str,
    i: usize,
}

impl Parser<'_> {
    fn space(&mut self) {
        let r = &self.s[self.i..];
        self.i += r.len() - r.trim_start().len();
    }
    fn value(&mut self) -> Result<Value, String> {
        self.space();
        let r = &self.s[self.i..];
        // A number or a word ends at a space or the `;`; serde wants nothing else after one.
        if !r.starts_with(['"', '[', '{']) {
            let n = r.find(|c: char| c.is_whitespace() || c == ';').unwrap_or(r.len());
            if n == 0 {
                return Err("a value is missing".into());
            }
            let v = serde_json::from_str::<Value>(&r[..n]).map_err(|_| format!("{:?} is not a value", r[..n].chars().take(24).collect::<String>()))?;
            self.i += n;
            return Ok(v);
        }
        let mut it = serde_json::Deserializer::from_str(r).into_iter::<Value>();
        match it.next() {
            Some(Ok(v)) => {
                self.i += it.byte_offset();
                Ok(v)
            }
            Some(Err(e)) => Err(format!("a value: {e}")),
            None => Err("a value is missing".into()),
        }
    }
    fn name(&mut self) -> Result<String, String> {
        let r = &self.s[self.i..];
        let n: String = r.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if n.is_empty() || !is_name(&n) {
            return Err(format!("a flag name at {:?}", r.chars().take(16).collect::<String>()));
        }
        self.i += n.len();
        Ok(n)
    }
    /// One `polyEdit` statement, through its `;`.
    fn statement(&mut self) -> Result<Value, String> {
        self.space();
        if !self.s[self.i..].starts_with(STATEMENT) {
            return Err(format!("not a {STATEMENT} statement"));
        }
        self.i += STATEMENT.len();
        let Value::String(ty) = self.value()? else { return Err("the kind of edit is not a string".into()) };
        let mut e = Map::new();
        e.insert("type".into(), Value::String(ty));
        let mut settings: Option<Map<String, Value>> = None;
        loop {
            self.space();
            let r = &self.s[self.i..];
            if r.starts_with(';') {
                self.i += 1;
                break;
            }
            if !r.starts_with('-') {
                return Err(if r.is_empty() { "no ; at the end".into() } else { format!("{:?} where a flag or ; goes", r.chars().take(16).collect::<String>()) });
            }
            self.i += 1;
            let flag = self.name()?;
            match flag.as_str() {
                "setting" => {
                    let Value::String(k) = self.value()? else { return Err("a setting's name is not a string".into()) };
                    let v = self.value()?;
                    settings.get_or_insert_with(Map::new).insert(k, v);
                }
                "settings" => match self.value()? {
                    Value::Object(m) => settings.get_or_insert_with(Map::new).extend(m),
                    other => {
                        e.insert("settings".into(), other);
                    }
                },
                "type" => return Err("-type is the statement's first word".into()),
                _ => {
                    let v = self.value()?;
                    e.insert(flag, v);
                }
            }
        }
        if let Some(m) = settings {
            e.insert("settings".into(), Value::Object(m));
        }
        Ok(Value::Object(e))
    }
}

/// A scene-text string as the `.ma` writer quotes it.
fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The string a quoted scene-text string holds, when `s` is exactly one, quoted as `quote` quotes.
fn unquote(s: &str) -> Option<String> {
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut c = inner.chars();
    while let Some(x) = c.next() {
        match x {
            '\\' => match c.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                't' => out.push('\t'),
                _ => return None,
            },
            '"' => return None,
            x => out.push(x),
        }
    }
    (quote(&out) == s).then_some(out)
}
