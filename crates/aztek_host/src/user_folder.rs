//! The user folder: where scripts, plug-ins, modules and preferences a person keeps between versions are looked for.
//! Laid out as the reference lays out its own (`scripts`, `plug-ins`, `modules`, `prefs`, and the same again under a
//! version's folder), so an existing one can be used as it is.
//!
//! Three choices, kept in `userFolder.json` beside Aztek's other preferences:
//! - `aztek`: Aztek's own folder (`~/aztek`), the default. An existing folder can be copied into it.
//! - `link`: an existing folder of the reference's, used in place and written to only by Help > Install > mGear,
//!   which puts its module in its `modules` folder.
//! - `custom`: any other folder with the same layout.
//!
//! Applying a choice puts its folders on the script, plug-in and module paths (through `AZTEK_SCRIPT_PATH`,
//! `AZTEK_PLUG_IN_PATH`, `AZTEK_MODULE_PATH` and `PYTHONPATH`, which everything that searches reads), reads the
//! folder's environment file and its modules' `.mod` files, and offers its saved optionVars as defaults.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use aztek_ops::{ArgType, Args, CmdResult, CommandDef, CommandError, FlagDef};
use aztek_scene::Session;
use serde_json::{json, Value};

/// What was chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// "aztek", "link" or "custom".
    pub mode: String,
    /// The folder for link and custom.
    pub folder: String,
    /// The version's subfolder to use ("2025"); empty takes the newest there is.
    pub version: String,
    /// Whether userSetup scripts run at start.
    pub user_setup: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Choice { mode: "aztek".into(), folder: String::new(), version: String::new(), user_setup: true }
    }
}

/// A module a `.mod` file describes.
#[derive(Clone, Debug)]
pub struct Module {
    pub name: String,
    pub version: String,
    pub path: PathBuf,
    pub definition: PathBuf,
}

/// What is in force: the folders on each path, in order, and the modules found.
#[derive(Clone, Debug, Default)]
pub struct Applied {
    pub root: PathBuf,
    pub version: String,
    pub scripts: Vec<PathBuf>,
    pub plugins: Vec<PathBuf>,
    pub modules: Vec<PathBuf>,
    pub prefs: Option<PathBuf>,
    pub found: Vec<Module>,
    /// The environment file read, if one was.
    pub env_file: Option<PathBuf>,
    /// What the environment file asked for and did not get.
    pub warnings: Vec<String>,
    /// What each path variable was given, to take back when the choice changes.
    added: Vec<(String, PathBuf)>,
}

/// `MAYA_APP_DIR` as it was given from outside, and what a session set it to: scripts read it for the user folder in
/// use, while the first start reads what the system said to find the reference's folder.
static APP_DIR: Mutex<(Option<std::ffi::OsString>, Option<std::ffi::OsString>)> = Mutex::new((None, None));

fn given_app_dir() -> Option<std::ffi::OsString> {
    let now = std::env::var_os("MAYA_APP_DIR");
    let kept = APP_DIR.lock().unwrap();
    if kept.1.is_some() && now == kept.1 {
        kept.0.clone()
    } else {
        now
    }
}

fn set_app_dir(root: &Path) {
    let given = given_app_dir();
    let ours = root.as_os_str().to_os_string();
    std::env::set_var("MAYA_APP_DIR", &ours);
    *APP_DIR.lock().unwrap() = (given, Some(ours));
}

static APPLIED: Mutex<Option<Applied>> = Mutex::new(None);

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default())
}

/// Where Aztek's own preference files are.
pub fn prefs_base() -> PathBuf {
    aztek_core::paths::user_prefs_dir()
}

/// Aztek's own user folder: `AZTEK_APP_DIR`, or `~/aztek` (in Documents on Windows, where such folders live).
pub fn own_folder() -> PathBuf {
    if let Some(d) = std::env::var_os("AZTEK_APP_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    if cfg!(windows) {
        home().join("Documents").join("aztek")
    } else {
        home().join("aztek")
    }
}

/// Where the reference keeps its user folder on this system, if one is there: `MAYA_APP_DIR`, or its default place.
pub fn detect_reference_folder() -> Option<PathBuf> {
    let mut places = Vec::new();
    if let Some(d) = given_app_dir().filter(|d| !d.is_empty()) {
        places.push(PathBuf::from(d));
    }
    if cfg!(windows) {
        places.push(home().join("Documents").join("maya"));
    } else if cfg!(target_os = "macos") {
        places.push(home().join("Library").join("Preferences").join("Autodesk").join("maya"));
    } else {
        places.push(home().join("maya"));
    }
    places.into_iter().find(|p| p.is_dir())
}

/// The versions a folder holds, newest first: its subfolders named by a year, or a year and a suffix, that hold
/// `prefs`, `scripts`, `plug-ins` or `modules`.
pub fn versions(folder: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut out: Vec<String> = rd
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.len() >= 4 && n.chars().take(4).all(|c| c.is_ascii_digit()))
        .filter(|n| ["prefs", "scripts", "plug-ins", "modules"].iter().any(|s| folder.join(n).join(s).is_dir()))
        .collect();
    out.sort_by(|a, b| b.cmp(a));
    out
}

fn choice_file() -> PathBuf {
    prefs_base().join("userFolder.json")
}

pub fn load_choice() -> Choice {
    let Some(v) = std::fs::read_to_string(choice_file()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return Choice::default() };
    let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let mode = text("mode");
    Choice {
        mode: if ["aztek", "link", "custom"].contains(&mode.as_str()) { mode } else { "aztek".into() },
        folder: text("folder"),
        version: text("version"),
        user_setup: v["userSetup"].as_bool().unwrap_or(true),
    }
}

pub fn save_choice(c: &Choice) -> std::io::Result<()> {
    std::fs::create_dir_all(prefs_base())?;
    std::fs::write(choice_file(), json!({"mode": c.mode, "folder": c.folder, "version": c.version, "userSetup": c.user_setup}).to_string())
}

/// The folder a choice points at.
pub fn root_of(c: &Choice) -> PathBuf {
    match c.mode.as_str() {
        "link" | "custom" if !c.folder.is_empty() => PathBuf::from(&c.folder),
        _ => own_folder(),
    }
}

/// The folders a choice puts on each path. A folder goes on whether or not it exists yet, so a script dropped in
/// later is found; the lists hold only the layout, not what a module adds.
fn layout(c: &Choice) -> Applied {
    let root = root_of(c);
    let version = if c.version.is_empty() { versions(&root).into_iter().next().unwrap_or_default() } else { c.version.clone() };
    let mut a = Applied { root: root.clone(), version: version.clone(), ..Default::default() };
    let bases: Vec<PathBuf> = if version.is_empty() { vec![root.clone()] } else { vec![root.join(&version), root.clone()] };
    for b in &bases {
        a.scripts.push(b.join("scripts"));
        a.plugins.push(b.join("plug-ins"));
        a.modules.push(b.join("modules"));
    }
    let prefs = bases[0].join("prefs");
    a.scripts.push(prefs.join("scripts"));
    a.prefs = Some(prefs);
    a
}

fn path_list(var: &str) -> Vec<PathBuf> {
    std::env::var_os(var).map(|v| std::env::split_paths(&v).filter(|p| !p.as_os_str().is_empty()).collect()).unwrap_or_default()
}

fn set_path_list(var: &str, list: &[PathBuf]) {
    match std::env::join_paths(list) {
        Ok(v) if !list.is_empty() => std::env::set_var(var, v),
        _ => std::env::remove_var(var),
    }
}

fn add_to(a: &mut Applied, var: &str, dir: &Path) {
    let mut list = path_list(var);
    if list.iter().any(|p| p == dir) {
        return;
    }
    list.push(dir.to_path_buf());
    set_path_list(var, &list);
    a.added.push((var.to_string(), dir.to_path_buf()));
}

/// `$VAR`, `${VAR}` and `%VAR%` filled in from the environment; `~` at the start is the home folder.
fn expand(text: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    while i < chars.len() {
        match chars[i] {
            '~' if i == 0 && (chars.len() == 1 || chars[1] == '/' || chars[1] == '\\') => out.push_str(&home().to_string_lossy()),
            '$' if chars.get(i + 1) == Some(&'{') => {
                let end = chars[i..].iter().position(|&c| c == '}').map(|e| i + e).unwrap_or(chars.len());
                out.push_str(&var(&chars[i + 2..end].iter().collect::<String>()));
                i = end;
            }
            '$' => {
                let mut j = i + 1;
                while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                if j == i + 1 {
                    out.push('$');
                } else {
                    out.push_str(&var(&chars[i + 1..j].iter().collect::<String>()));
                    i = j - 1;
                }
            }
            '%' => match chars[i + 1..].iter().position(|&c| c == '%') {
                Some(e) if e > 0 => {
                    out.push_str(&var(&chars[i + 1..i + 1 + e].iter().collect::<String>()));
                    i += e + 1;
                }
                _ => out.push('%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    out
}

const PATH_VARS: &[&str] = &["MAYA_SCRIPT_PATH", "MAYA_PLUG_IN_PATH", "MAYA_MODULE_PATH", "AZTEK_SCRIPT_PATH", "AZTEK_PLUG_IN_PATH", "AZTEK_MODULE_PATH", "PYTHONPATH", "XBMLANGPATH", "PATH", "MAYA_SHELF_PATH", "MAYA_PRESET_PATH"];

/// What an environment file cannot set: the user folder and the home folder, as in the reference, and where the
/// application is.
const NOT_FROM_FILE: &[&str] = &["MAYA_APP_DIR", "AZTEK_APP_DIR", "MAYA_LOCATION", "AZTEK_LOCATION", "HOME", "USERPROFILE"];

/// The environment file to read: `Aztek.env` or `Maya.env` in the folder `AZTEK_ENV_DIR` or `MAYA_ENV_DIR` names, or
/// the first found in the version's folder and then the user folder. One file, as the reference reads one.
fn env_file(bases: &[PathBuf]) -> Option<PathBuf> {
    let dirs = match aztek_core::env::get("MAYA_ENV_DIR") {
        Some(d) => vec![PathBuf::from(expand(&d))],
        None => bases.to_vec(),
    };
    dirs.iter().flat_map(|d| ["Aztek.env", "Maya.env"].map(|n| d.join(n))).find(|p| p.is_file())
}

/// The folder's environment file: `NAME = value` lines, `#` and `//` comments. A variable the process already has
/// is left as it is, except the path lists, which the file's folders are added to.
fn read_env_file(a: &mut Applied, file: &Path) {
    let Ok(text) = std::fs::read_to_string(file) else { return };
    a.env_file = Some(file.to_path_buf());
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else { continue };
        let (name, value) = (name.trim(), expand(value.trim().trim_matches('"')));
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        if NOT_FROM_FILE.contains(&name) {
            a.warnings.push(format!("{}: {name} cannot be set in an environment file", file.display()));
            continue;
        }
        if PATH_VARS.contains(&name) {
            for p in std::env::split_paths(&value).filter(|p| !p.as_os_str().is_empty()) {
                add_to(a, name, &p);
            }
        } else if std::env::var_os(name).is_none() {
            std::env::set_var(name, value);
        }
    }
}

fn platform_matches(cond: &str) -> bool {
    let want = cond.to_ascii_lowercase();
    if cfg!(windows) {
        want.starts_with("win")
    } else if cfg!(target_os = "macos") {
        want.starts_with("mac") || want.starts_with("osx") || want.starts_with("darwin")
    } else {
        want.starts_with("linux")
    }
}

/// Reads one `.mod` file: each `+ [conditions] name version path` line starts a module, and the lines under it add
/// to the environment (`VAR = value`, `VAR := folder in the module`, `VAR += value`, `VAR +:= folder`) or move one of
/// its folders (`scripts: folder`, `plug-ins: folder`). A module's `scripts` and `plug-ins` folders go on the paths.
/// A block for another platform is skipped; a block for `MAYAVERSION:aztek` is taken first; of several blocks for
/// versions of the reference, the one for the chosen version is taken, or the first when none is chosen or none matches.
fn read_mod_file(a: &mut Applied, file: &Path, version: &str) {
    let Ok(text) = std::fs::read_to_string(file) else { return };
    let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
    struct Block {
        name: String,
        version: String,
        path: PathBuf,
        for_version: Option<String>,
        lines: Vec<String>,
    }
    let mut blocks: Vec<Block> = Vec::new();
    let mut skipping = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('+') || line.starts_with('-') {
            skipping = line.starts_with('-');
            if skipping {
                continue;
            }
            let mut parts: Vec<&str> = line[1..].split_whitespace().collect();
            let mut for_version = None;
            let mut wrong_platform = false;
            while let Some(first) = parts.first() {
                let Some((key, value)) = first.split_once(':') else { break };
                match key.to_ascii_uppercase().as_str() {
                    "MAYAVERSION" => for_version = Some(value.to_string()),
                    "PLATFORM" => wrong_platform |= !platform_matches(value),
                    "LOCALE" => {}
                    _ => break,
                }
                parts.remove(0);
            }
            if wrong_platform || parts.len() < 3 {
                skipping = true;
                continue;
            }
            let given = expand(&parts[2..].join(" "));
            let path = if Path::new(&given).is_absolute() { PathBuf::from(given) } else { dir.join(given) };
            blocks.push(Block { name: parts[0].to_string(), version: parts[1].to_string(), path, for_version, lines: Vec::new() });
        } else if !skipping {
            if let Some(b) = blocks.last_mut() {
                b.lines.push(line.to_string());
            }
        }
    }
    let mut names: Vec<String> = Vec::new();
    for b in &blocks {
        if !names.contains(&b.name) {
            names.push(b.name.clone());
        }
    }
    for name in names {
        if a.found.iter().any(|m| m.name == name) {
            continue;
        }
        let of: Vec<&Block> = blocks.iter().filter(|b| b.name == name).collect();
        // The block for the chosen version of the reference; else the one for the version Aztek answers as; else one
        // for any version; else the newest that is not newer than that; else the first.
        let year = |b: &&&Block| b.for_version.as_deref().and_then(|v| v.parse::<u32>().ok());
        let ours: u32 = aztek_core::REFERENCE_VERSION.parse().unwrap_or(0);
        let pick = of
            .iter()
            .find(|b| b.for_version.as_deref().is_some_and(|v| v.eq_ignore_ascii_case("aztek")))
            .or_else(|| of.iter().find(|b| b.for_version.as_deref() == Some(version) && !version.is_empty()))
            .or_else(|| of.iter().find(|b| b.for_version.as_deref() == Some(aztek_core::REFERENCE_VERSION)))
            .or_else(|| of.iter().find(|b| b.for_version.is_none()))
            .or_else(|| of.iter().filter(|b| year(b).is_some_and(|y| y <= ours)).max_by_key(|b| year(b)))
            .or(of.first());
        let Some(b) = pick else { continue };
        let root = aztek_core::paths::normalize(&b.path);
        let (mut scripts, mut plugins, mut icons) = (root.join("scripts"), root.join("plug-ins"), root.join("icons"));
        for line in &b.lines {
            if let Some((key, value)) = line.split_once(':').filter(|(k, v)| !k.contains('=') && !k.contains('+') && !v.starts_with('=')) {
                let key = key.trim().trim_start_matches("[r]").trim();
                // A folder may be given from a block's folder that is not there: the path is worked out as written.
                let dir = aztek_core::paths::normalize(&root.join(expand(value.trim())));
                match key {
                    "scripts" => scripts = dir,
                    "plug-ins" => plugins = dir,
                    "icons" => icons = dir,
                    _ => {}
                }
                continue;
            }
            let (name_part, value, relative, append) = if let Some((n, v)) = line.split_once("+:=") {
                (n, v, true, true)
            } else if let Some((n, v)) = line.split_once(":=") {
                (n, v, true, false)
            } else if let Some((n, v)) = line.split_once("+=") {
                (n, v, false, true)
            } else if let Some((n, v)) = line.split_once('=') {
                (n, v, false, false)
            } else {
                continue;
            };
            let var = name_part.trim();
            if var.is_empty() || !var.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let value = expand(value.trim());
            let value = if relative { root.join(&value).to_string_lossy().into_owned() } else { value };
            if append || PATH_VARS.contains(&var) {
                for p in std::env::split_paths(&value).filter(|p| !p.as_os_str().is_empty()) {
                    add_to(a, var, &p);
                }
            } else {
                std::env::set_var(var, value);
            }
        }
        if scripts.is_dir() {
            add_to(a, "AZTEK_SCRIPT_PATH", &scripts);
            add_to(a, "PYTHONPATH", &scripts);
        }
        if plugins.is_dir() {
            add_to(a, "AZTEK_PLUG_IN_PATH", &plugins);
        }
        if icons.is_dir() {
            add_to(a, "XBMLANGPATH", &icons);
        }
        a.found.push(Module { name, version: b.version.clone(), path: root, definition: file.to_path_buf() });
    }
}

/// Takes back what the last choice put on the paths.
fn withdraw() {
    let Some(old) = APPLIED.lock().unwrap().take() else { return };
    for (var, dir) in old.added {
        let list: Vec<PathBuf> = path_list(&var).into_iter().filter(|p| *p != dir).collect();
        set_path_list(&var, &list);
    }
}

/// Puts a choice in force: its folders on the paths, its environment file read, its modules found.
pub fn apply(c: &Choice) -> Applied {
    withdraw();
    let mut a = layout(c);
    let bases: Vec<PathBuf> = if a.version.is_empty() { vec![a.root.clone()] } else { vec![a.root.join(&a.version), a.root.clone()] };
    set_app_dir(&a.root);
    if let Some(file) = env_file(&bases) {
        read_env_file(&mut a, &file);
    }
    if let Some(icons) = a.prefs.as_ref().map(|p| p.join("icons")).filter(|p| p.is_dir()) {
        add_to(&mut a, "XBMLANGPATH", &icons);
    }
    for d in a.scripts.clone() {
        add_to(&mut a, "AZTEK_SCRIPT_PATH", &d);
        add_to(&mut a, "PYTHONPATH", &d);
    }
    for d in a.plugins.clone() {
        add_to(&mut a, "AZTEK_PLUG_IN_PATH", &d);
    }
    for d in a.modules.clone() {
        add_to(&mut a, "AZTEK_MODULE_PATH", &d);
    }
    let mut module_dirs = path_list("AZTEK_MODULE_PATH");
    module_dirs.extend(path_list("MAYA_MODULE_PATH"));
    let version = a.version.clone();
    let mut files: Vec<PathBuf> = Vec::new();
    for d in module_dirs {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut here: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mod")).collect();
        here.sort();
        files.extend(here);
    }
    // A module built for Aztek (a block for MAYAVERSION:aztek, as mGear's for Aztek) comes before one of the same
    // name built for the reference, wherever each is: the reference's plug-ins can't load here.
    let for_aztek = |f: &PathBuf| std::fs::read_to_string(f).is_ok_and(|t| t.to_ascii_lowercase().contains("mayaversion:aztek"));
    let (ours, theirs): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().partition(for_aztek);
    for f in ours.into_iter().chain(theirs) {
        read_mod_file(&mut a, &f, &version);
    }
    *APPLIED.lock().unwrap() = Some(a.clone());
    a
}

/// What is in force, applying the saved choice if nothing has been yet.
pub fn applied() -> Applied {
    if let Some(a) = APPLIED.lock().unwrap().clone() {
        return a;
    }
    apply(&load_choice())
}

/// The modules found.
pub fn modules() -> Vec<Module> {
    applied().found
}

/// The optionVars a folder's `prefs/userPrefs.mel` sets: its `optionVar` statements read as data, not run.
pub fn saved_option_vars(prefs: &Path) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(prefs.join("userPrefs.mel")) else { return out };
    // Words and quoted strings; a statement ends at a semicolon outside quotes.
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    let flush = |cur: &mut String, tokens: &mut Vec<String>| {
        if !cur.is_empty() {
            tokens.push(std::mem::take(cur));
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                flush(&mut cur, &mut tokens);
                let mut s = String::from("\"");
                while let Some(d) = chars.next() {
                    match d {
                        '\\' => match chars.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some(e) => s.push(e),
                            None => {}
                        },
                        '"' => break,
                        d => s.push(d),
                    }
                }
                tokens.push(s);
            }
            '/' if chars.peek() == Some(&'/') => {
                flush(&mut cur, &mut tokens);
                for d in chars.by_ref() {
                    if d == '\n' {
                        break;
                    }
                }
            }
            ';' => {
                flush(&mut cur, &mut tokens);
                tokens.push(";".into());
            }
            c if c.is_whitespace() => flush(&mut cur, &mut tokens),
            c => cur.push(c),
        }
    }
    flush(&mut cur, &mut tokens);
    let text_of = |t: &str| t.strip_prefix('"').unwrap_or(t).to_string();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] != "optionVar" {
            i += 1;
            continue;
        }
        i += 1;
        while i < tokens.len() && tokens[i] != ";" {
            let flag = tokens[i].clone();
            let (name, value) = (tokens.get(i + 1).map(|t| text_of(t)), tokens.get(i + 2).cloned());
            match (flag.as_str(), name, value) {
                ("-iv" | "-intValue", Some(n), Some(v)) => {
                    out.insert(n, json!(v.parse::<i64>().unwrap_or(0)));
                    i += 3;
                }
                ("-fv" | "-floatValue", Some(n), Some(v)) => {
                    out.insert(n, json!(v.parse::<f64>().unwrap_or(0.0)));
                    i += 3;
                }
                ("-sv" | "-stringValue", Some(n), Some(v)) => {
                    out.insert(n, json!(text_of(&v)));
                    i += 3;
                }
                ("-iva" | "-intValueAppend", Some(n), Some(v)) => {
                    append(&mut out, n, json!(v.parse::<i64>().unwrap_or(0)));
                    i += 3;
                }
                ("-fva" | "-floatValueAppend", Some(n), Some(v)) => {
                    append(&mut out, n, json!(v.parse::<f64>().unwrap_or(0.0)));
                    i += 3;
                }
                ("-sva" | "-stringValueAppend", Some(n), Some(v)) => {
                    append(&mut out, n, json!(text_of(&v)));
                    i += 3;
                }
                ("-ca" | "-clearArray", Some(n), _) => {
                    out.insert(n, json!([]));
                    i += 2;
                }
                _ => i += 1,
            }
        }
    }
    out
}

fn append(out: &mut BTreeMap<String, Value>, name: String, v: Value) {
    match out.get_mut(&name) {
        Some(Value::Array(a)) => a.push(v),
        _ => {
            out.insert(name, json!([v]));
        }
    }
}

/// What copying a folder did.
#[derive(Default, Debug)]
pub struct Copied {
    pub files: usize,
    pub kept: usize,
    pub failed: Vec<String>,
}

fn copy_tree(from: &Path, to: &Path, r: &mut Copied) {
    let Ok(rd) = std::fs::read_dir(from) else { return };
    if std::fs::create_dir_all(to).is_err() {
        r.failed.push(to.to_string_lossy().into_owned());
        return;
    }
    for e in rd.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        // Followed, so a linked folder is copied as what it holds.
        if src.is_dir() {
            copy_tree(&src, &dst, r);
        } else if dst.exists() {
            r.kept += 1;
        } else if std::fs::copy(&src, &dst).is_ok() {
            r.files += 1;
        } else {
            r.failed.push(src.to_string_lossy().into_owned());
        }
    }
}

/// Copies an existing folder into Aztek's own: the chosen version's and the shared `scripts`, `plug-ins` and
/// `modules` into one of each, the version's `prefs`, and its environment file as `Aztek.env`. Nothing already in
/// Aztek's folder is replaced, and the folder copied from is only read.
pub fn copy_into_own(from: &Path, version: &str) -> Copied {
    let mut r = Copied::default();
    let to = own_folder();
    // Made even when there is nothing to copy, so the choice holds at the next start.
    if std::fs::create_dir_all(&to).is_err() {
        r.failed.push(to.to_string_lossy().into_owned());
    }
    let version = if version.is_empty() { versions(from).into_iter().next().unwrap_or_default() } else { version.to_string() };
    let bases: Vec<PathBuf> = if version.is_empty() { vec![from.to_path_buf()] } else { vec![from.join(&version), from.to_path_buf()] };
    for b in &bases {
        for sub in ["scripts", "plug-ins", "modules"] {
            copy_tree(&b.join(sub), &to.join(sub), &mut r);
        }
    }
    copy_tree(&bases[0].join("prefs"), &to.join("prefs"), &mut r);
    let env = bases[0].join("Maya.env");
    if env.is_file() && !to.join("Aztek.env").exists() {
        match std::fs::create_dir_all(&to).and_then(|_| std::fs::copy(&env, to.join("Aztek.env"))) {
            Ok(_) => r.files += 1,
            Err(_) => r.failed.push(env.to_string_lossy().into_owned()),
        }
    }
    r
}

fn slashed(p: &Path) -> String {
    let mut s = p.to_string_lossy().replace('\\', "/");
    if !s.ends_with('/') {
        s.push('/');
    }
    s
}

/// Whether start-up asks where the user folder is: on the first start, and whenever the folder in use is gone (Aztek's
/// own folder deleted, or a linked folder moved away).
pub fn needs_choice(c: &Choice) -> bool {
    !choice_file().is_file() || !root_of(c).is_dir()
}

fn describe(c: &Choice, a: &Applied) -> Value {
    let list = |v: &[PathBuf]| v.iter().map(|p| json!({"path": p.to_string_lossy(), "exists": p.is_dir()})).collect::<Vec<_>>();
    let detected = detect_reference_folder();
    let shelves = a.prefs.as_ref().map(|p| p.join("shelves")).filter(|p| p.is_dir());
    let shelf_files: Vec<String> = shelves
        .as_ref()
        .and_then(|d| std::fs::read_dir(d).ok())
        .map(|rd| {
            let mut v: Vec<String> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mel") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("shelf_"))).map(|p| p.to_string_lossy().into_owned()).collect();
            v.sort();
            v
        })
        .unwrap_or_default();
    json!({
        "mode": c.mode,
        "folder": c.folder,
        "version": c.version,
        "userSetup": c.user_setup,
        "ownFolder": own_folder().to_string_lossy(),
        // Whether Aztek's own folder is there yet, and whether a choice has been made: the first start asks.
        "ownExists": own_folder().is_dir(),
        "chosen": choice_file().is_file(),
        "needsChoice": needs_choice(c),
        "detected": detected.as_ref().map(|p| p.to_string_lossy().into_owned()),
        "detectedVersions": detected.as_ref().map(|p| versions(p)).unwrap_or_default(),
        "root": a.root.to_string_lossy(),
        "usedVersion": a.version,
        "versions": versions(&a.root),
        "scripts": list(&a.scripts),
        "plugins": list(&a.plugins),
        "modules": list(&a.modules),
        "prefs": a.prefs.as_ref().map(|p| p.to_string_lossy().into_owned()),
        "shelves": shelf_files,
        "envFile": a.env_file.as_ref().map(|p| p.to_string_lossy().into_owned()),
        "warnings": a.warnings,
        "found": a.found.iter().map(|m| json!({"name": m.name, "version": m.version, "path": m.path.to_string_lossy(), "definition": m.definition.to_string_lossy()})).collect::<Vec<_>>(),
    })
}

/// The workspaces the window has, in its Workspace box's order; the window says which is shown.
pub const WORKSPACES: &[&str] = &["Mantis", "Mantis - Two Screens", "General", "Modeling - Standard", "Modeling - Expert", "Sculpting", "Pose Sculpting", "UV Editing", "XJEN",
    "XJEN - Interactive Groom", "Rigging", "Animation", "Rendering - Standard", "Rendering - Expert", "Bicrust Fluids"];
static CURRENT_WORKSPACE: Mutex<String> = Mutex::new(String::new());

/// The window tells which workspace it shows.
pub fn set_current_workspace(name: &str) {
    if let Ok(mut c) = CURRENT_WORKSPACE.lock() {
        *c = name.to_string();
    }
}

/// What workspaceLayoutManager keeps for the session: the layouts changed since they were loaded or saved, the callbacks
/// it was given, and whether the main window's controls are collapsed.
#[derive(Default)]
struct Layouts {
    modified: std::collections::BTreeSet<String>,
    set_current_cb: String,
    set_modified_cb: String,
    collapsed: bool,
}

static LAYOUTS: Mutex<Option<Layouts>> = Mutex::new(None);

fn with_layouts<R>(f: impl FnOnce(&mut Layouts) -> R) -> R {
    let mut g = LAYOUTS.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Layouts::default))
}

/// Where layouts saved by the user are: a `.json` file each, in the preferences' `workspaces` folder.
fn workspaces_dir() -> PathBuf {
    prefs_base().join("workspaces")
}

fn layout_files(dir: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<String> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).filter_map(|p| p.file_stem().map(|x| x.to_string_lossy().into_owned())).collect();
    v.sort();
    v
}

/// Layouts modules bring, from each module's `workspaces` folder.
fn module_layouts() -> Vec<String> {
    let mut v = Vec::new();
    for m in modules() {
        for n in layout_files(&m.path.join("workspaces")) {
            if !v.contains(&n) {
                v.push(n);
            }
        }
    }
    v
}

fn current_layout() -> String {
    let c = CURRENT_WORKSPACE.lock().map(|c| c.clone()).unwrap_or_default();
    if c.is_empty() {
        "General".to_string()
    } else {
        c
    }
}

/// FACTORY, MODULE or USER, with _OVERRIDE where the user saved over a factory or module layout; None when unknown.
fn layout_type(name: &str) -> Option<&'static str> {
    let user = workspaces_dir().join(format!("{name}.json")).is_file();
    if WORKSPACES.contains(&name) {
        Some(if user { "FACTORY_OVERRIDE" } else { "FACTORY" })
    } else if module_layouts().iter().any(|m| m == name) {
        Some(if user { "MODULE_OVERRIDE" } else { "MODULE" })
    } else if user {
        Some("USER")
    } else {
        None
    }
}

fn mel_string(t: &str) -> String {
    format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The current layout was changed (a workspace control docked, floated, closed or resized): it is modified, and
/// -setModifiedCallback hears when that is new.
pub fn layout_modified() {
    set_modified(&current_layout(), true);
}

fn set_modified(name: &str, on: bool) {
    let cb = with_layouts(|l| {
        let changed = if on { l.modified.insert(name.to_string()) } else { l.modified.remove(name) };
        (changed && !l.set_modified_cb.is_empty()).then(|| l.set_modified_cb.clone())
    });
    if let Some(p) = cb {
        crate::scriptui::run_soon(json!(p), Vec::new());
    }
}

/// Saves the current arrangement under a name: the file marks it as the user's, the window keeps the arrangement.
fn save_layout(name: &str) -> Result<(), CommandError> {
    let dir = workspaces_dir();
    std::fs::create_dir_all(&dir).map_err(|e| CommandError::new(format!("workspaceLayoutManager: {}: {e}", dir.display())))?;
    let file = dir.join(format!("{name}.json"));
    let body = json!({ "name": name, "type": if WORKSPACES.contains(&name) { "FACTORY_OVERRIDE" } else { "USER" } });
    std::fs::write(&file, serde_json::to_string_pretty(&body).unwrap_or_default()).map_err(|e| CommandError::new(format!("workspaceLayoutManager: {}: {e}", file.display())))?;
    crate::core::push_ui_request(format!("workspaceSave|{name}"));
    set_modified(name, false);
    Ok(())
}

fn workspace_cmd(_s: &mut Session, a: &Args) -> CmdResult {
    let err = |m: String| CommandError::new(format!("workspaceLayoutManager: {m}"));
    if let Some(p) = a.get("setCurrentCallback").and_then(Value::as_str) {
        with_layouts(|l| l.set_current_cb = p.to_string());
    }
    if let Some(p) = a.get("setModifiedCallback").and_then(Value::as_str) {
        with_layouts(|l| l.set_modified_cb = p.to_string());
    }
    if a.bool("listLayouts") {
        let mut all: Vec<String> = WORKSPACES.iter().map(|s| s.to_string()).collect();
        for n in module_layouts().into_iter().chain(layout_files(&workspaces_dir())) {
            if !all.contains(&n) {
                all.push(n);
            }
        }
        return Ok(json!(all));
    }
    if a.bool("listUserLayouts") {
        return Ok(json!(layout_files(&workspaces_dir()).into_iter().filter(|n| layout_type(n) == Some("USER")).collect::<Vec<_>>()));
    }
    if a.bool("listModuleLayouts") {
        return Ok(json!(module_layouts()));
    }
    if let Some(n) = a.get("type").and_then(Value::as_str) {
        return layout_type(n).map(|t| json!(t)).ok_or_else(|| err(format!("no layout named {n}")));
    }
    if let Some(n) = a.get("modified").and_then(Value::as_str) {
        if layout_type(n).is_none() {
            return Err(err(format!("no layout named {n}")));
        }
        return Ok(json!(with_layouts(|l| l.modified.contains(n))));
    }
    if let Some(n) = a.get("parentWorkspaceControl").and_then(Value::as_str) {
        return Ok(json!(crate::scriptui::parent_workspace_control(n)));
    }
    let current = current_layout();
    if a.bool("query") || a.bool("current") && a.get("setCurrent").is_none() {
        return Ok(json!(current));
    }
    if let Some(name) = a.get("setCurrent").and_then(Value::as_str) {
        if layout_type(name).is_none() {
            return Err(err(format!("no layout named {name}")));
        }
        set_current_workspace(name);
        crate::core::push_ui_request(format!("workspace|{name}"));
        set_modified(name, false);
        let cb = with_layouts(|l| l.set_current_cb.clone());
        if !cb.is_empty() {
            crate::scriptui::run_soon(json!(format!("{cb} {}", mel_string(name))), Vec::new());
        }
        return Ok(json!(name));
    }
    if a.bool("reset") {
        // A factory layout goes back as it ships; one of the user's is read again from its file.
        if layout_type(&current) == Some("USER") {
            crate::core::push_ui_request(format!("workspace|{current}"));
        } else {
            crate::core::push_ui_request(format!("workspaceReset|{current}"));
        }
        set_modified(&current, false);
        return Ok(Value::Null);
    }
    if a.bool("save") {
        save_layout(&current)?;
        return Ok(Value::Null);
    }
    if let Some(name) = a.get("saveAs").and_then(Value::as_str) {
        if name.is_empty() {
            return Err(err("-saveAs needs a name".into()));
        }
        save_layout(name)?;
        set_current_workspace(name);
        return Ok(Value::Null);
    }
    if let Some(name) = a.get("delete").and_then(Value::as_str) {
        let file = workspaces_dir().join(format!("{name}.json"));
        if !file.is_file() {
            return Err(err(format!("{name} is not a layout of the user's")));
        }
        std::fs::remove_file(&file).map_err(|e| err(format!("{}: {e}", file.display())))?;
        crate::core::push_ui_request(format!("workspaceDelete|{name}"));
        with_layouts(|l| l.modified.remove(name));
        if current == name && layout_type(name).is_none() {
            set_current_workspace("General");
            crate::core::push_ui_request("workspace|General".to_string());
        }
        return Ok(Value::Null);
    }
    if let Some(path) = a.get("import").and_then(Value::as_str) {
        let from = PathBuf::from(expand(path));
        let (Some(stem), true) = (from.file_stem().map(|x| x.to_string_lossy().into_owned()), from.is_file()) else { return Err(err(format!("{path} is not a file"))) };
        let dir = workspaces_dir();
        std::fs::create_dir_all(&dir).map_err(|e| err(format!("{}: {e}", dir.display())))?;
        std::fs::copy(&from, dir.join(format!("{stem}.json"))).map_err(|e| err(format!("{path}: {e}")))?;
        return Ok(json!(stem));
    }
    if let Some(v) = a.get("collapseMainWindowControls") {
        let list: Vec<Value> = match v {
            Value::Array(x) => x.clone(),
            o => vec![o.clone()],
        };
        let keep = list.first().and_then(Value::as_str).unwrap_or("").to_string();
        let hide = list.get(1).is_some_and(|x| x.as_bool().unwrap_or_else(|| x.as_f64().is_some_and(|n| n != 0.0)));
        with_layouts(|l| l.collapsed = true);
        crate::core::push_ui_request(format!("workspaceCollapse|{keep}|{}", hide as i32));
        return Ok(Value::Null);
    }
    if a.bool("restoreMainWindowControls") {
        if with_layouts(|l| std::mem::replace(&mut l.collapsed, false)) {
            crate::core::push_ui_request("workspaceRestore|".to_string());
        }
        return Ok(Value::Null);
    }
    Ok(Value::Null)
}

fn user_folder_cmd(_s: &mut Session, a: &Args) -> CmdResult {
    if let Some(from) = a.get("copyFrom").and_then(Value::as_str) {
        let from = PathBuf::from(expand(from));
        if !from.is_dir() {
            return Err(CommandError::new(format!("aztekUserFolder: {} is not a folder", from.display())));
        }
        if aztek_core::paths::normalize(&from) == aztek_core::paths::normalize(&own_folder()) {
            return Err(CommandError::new("aztekUserFolder: that is Aztek's own folder"));
        }
        let r = copy_into_own(&from, &a.string("version", ""));
        let mut c = load_choice();
        c.mode = "aztek".into();
        c.folder.clear();
        c.version.clear();
        save_choice(&c).map_err(|e| CommandError::new(format!("aztekUserFolder: {e}")))?;
        apply(&c);
        return Ok(json!({"copied": r.files, "kept": r.kept, "failed": r.failed, "to": own_folder().to_string_lossy()}));
    }
    if let Some(folder) = a.get("listVersions").and_then(Value::as_str) {
        return Ok(json!(versions(Path::new(&expand(folder)))));
    }
    let mut c = load_choice();
    if a.bool("query") || (a.get("mode").is_none() && a.get("folder").is_none() && a.get("version").is_none() && a.get("userSetup").is_none()) {
        return Ok(describe(&c, &applied()));
    }
    if let Some(m) = a.get("mode").and_then(Value::as_str) {
        if !["aztek", "link", "custom"].contains(&m) {
            return Err(CommandError::new("aztekUserFolder: -mode is aztek, link or custom"));
        }
        c.mode = m.to_string();
    }
    if let Some(f) = a.get("folder").and_then(Value::as_str) {
        c.folder = expand(f);
    }
    if let Some(v) = a.get("version").and_then(Value::as_str) {
        c.version = v.to_string();
    }
    if let Some(v) = a.get("userSetup") {
        c.user_setup = v.as_bool().unwrap_or_else(|| v.as_f64().is_some_and(|x| x != 0.0));
    }
    if c.mode != "aztek" && !Path::new(&c.folder).is_dir() {
        return Err(CommandError::new(format!("aztekUserFolder: {} is not a folder", if c.folder.is_empty() { "(none given)" } else { &c.folder })));
    }
    if c.mode == "aztek" {
        c.folder.clear();
        c.version.clear();
        // Aztek's own folder is made when it is chosen, empty, with the folders the paths look in.
        for sub in ["", "scripts", "plug-ins", "modules", "prefs"] {
            std::fs::create_dir_all(own_folder().join(sub)).map_err(|e| CommandError::new(format!("aztekUserFolder: {}: {e}", own_folder().display())))?;
        }
    }
    save_choice(&c).map_err(|e| CommandError::new(format!("aztekUserFolder: {e}")))?;
    let applied = apply(&c);
    Ok(describe(&c, &applied))
}

/// The folder projects are kept in, which `internalVar -userWorkspaceDir` answers: `MAYA_PROJECTS_DIR`, or
/// `projects` in the user folder in use. Asking does not put a user folder in force.
pub fn projects_dir() -> PathBuf {
    if let Some(d) = aztek_core::env::get("MAYA_PROJECTS_DIR").filter(|d| !d.trim().is_empty()) {
        return PathBuf::from(expand(&d));
    }
    let root = APPLIED.lock().unwrap().as_ref().map(|a| a.root.clone()).unwrap_or_else(|| root_of(&load_choice()));
    root.join("projects")
}

fn internal_var(_s: &mut Session, a: &Args) -> CmdResult {
    let ap = applied();
    let base = if ap.version.is_empty() { ap.root.clone() } else { ap.root.join(&ap.version) };
    let prefs = ap.prefs.clone().unwrap_or_else(|| base.join("prefs"));
    let on = |k: &str| a.bool(k);
    let dir = if on("userAppDir") {
        ap.root.clone()
    } else if on("userScriptDir") {
        base.join("scripts")
    } else if on("userPrefDir") {
        prefs
    } else if on("userShelfDir") {
        prefs.join("shelves")
    } else if on("userMarkingMenuDir") {
        prefs.join("markingMenus")
    } else if on("userBitmapsDir") {
        prefs.join("icons")
    } else if on("userHotkeyDir") {
        prefs.join("hotkeys")
    } else if on("userPresetsDir") {
        base.join("presets")
    } else if on("userWorkspaceDir") {
        projects_dir()
    } else if on("userTmpDir") {
        std::env::temp_dir()
    } else if on("mayaInstallDir") {
        aztek_core::paths::executable_dir()
    } else {
        return Err(CommandError::new("internalVar: ask for one of -userAppDir, -userScriptDir, -userPrefDir, -userShelfDir, -userMarkingMenuDir, -userBitmapsDir, -userHotkeyDir, -userPresetsDir, -userWorkspaceDir, -userTmpDir, -mayaInstallDir"));
    };
    Ok(json!(slashed(&dir)))
}

fn module_info(_s: &mut Session, a: &Args) -> CmdResult {
    let mods = modules();
    if a.bool("listModules") {
        return Ok(json!(mods.iter().map(|m| m.name.clone()).collect::<Vec<_>>()));
    }
    let name = a.string("moduleName", "");
    let Some(m) = mods.iter().find(|m| m.name == name) else { return Err(CommandError::new(format!("moduleInfo: no module named {name}"))) };
    Ok(if a.bool("version") {
        json!(m.version)
    } else if a.bool("definition") {
        json!(m.definition.to_string_lossy())
    } else {
        json!(m.path.to_string_lossy())
    })
}

/// The module definition files on the module paths that haven't been read: what loadModule -scan finds.
fn unread_module_files() -> Vec<PathBuf> {
    let read: Vec<PathBuf> = applied().found.iter().map(|m| m.definition.clone()).collect();
    let mut dirs = path_list("AZTEK_MODULE_PATH");
    dirs.extend(path_list("MAYA_MODULE_PATH"));
    let mut out = Vec::new();
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mod")).collect();
        files.sort();
        for f in files {
            if !read.contains(&f) && !out.contains(&f) {
                out.push(f);
            }
        }
    }
    out
}

/// Reads a module definition file into what is in force: its folders go on the paths. Returns the modules it added.
fn load_module_file(file: &Path) -> Vec<String> {
    let mut a = applied();
    let had: Vec<String> = a.found.iter().map(|m| m.name.clone()).collect();
    let version = a.version.clone();
    read_mod_file(&mut a, file, &version);
    let added: Vec<String> = a.found.iter().map(|m| m.name.clone()).filter(|n| !had.contains(n)).collect();
    *APPLIED.lock().unwrap() = Some(a);
    added
}

fn load_module(_s: &mut Session, a: &Args) -> CmdResult {
    if a.bool("scan") {
        return Ok(json!(unread_module_files().iter().map(|p| p.to_string_lossy().replace('\\', "/")).collect::<Vec<_>>()));
    }
    if let Some(f) = a.get("load").and_then(Value::as_str) {
        let p = PathBuf::from(f);
        if !p.is_file() {
            return Err(CommandError::new(format!("loadModule: {f} not found")));
        }
        return Ok(json!(load_module_file(&p)));
    }
    if a.bool("allModules") {
        let mut out = Vec::new();
        for f in unread_module_files() {
            out.extend(load_module_file(&f));
        }
        return Ok(json!(out));
    }
    Err(CommandError::new("loadModule: give -scan, -load or -allModules"))
}

/// The user folder's preferences folder, as internalVar -userPrefDir gives it.
pub fn user_pref_dir() -> PathBuf {
    let ap = applied();
    let base = if ap.version.is_empty() { ap.root.clone() } else { ap.root.join(&ap.version) };
    ap.prefs.clone().unwrap_or_else(|| base.join("prefs"))
}

/// Where a module lives, for getModulePath.
pub fn module_path(name: &str) -> Option<String> {
    modules().into_iter().find(|m| m.name == name).map(|m| m.path.to_string_lossy().into_owned())
}

pub fn register_commands(s: &mut Session) {
    let b = |name: &str, short: &str, doc: &str| FlagDef::new(name, short, ArgType::Bool, Value::Null, doc);
    s.register(
        CommandDef::<Session>::new(
            "workspaceLayoutManager",
            "The window's workspaces, as the reference's: -setCurrent name switches to one, -q -current names the one shown, -listLayouts lists them, -reset puts the current one back as it ships (#134).",
            workspace_cmd,
        )
        .flag(b("query", "q", "Read."))
        .flag(FlagDef::new("setCurrent", "sc", ArgType::String, Value::Null, "Switch to this workspace."))
        .flag(b("current", "cu", "Query: the workspace shown."))
        .flag(b("listLayouts", "ll", "The workspaces there are."))
        .flag(b("listUserLayouts", "lul", "The workspaces the user saved."))
        .flag(b("listModuleLayouts", "lml", "The workspaces modules bring."))
        .flag(b("reset", "rs", "The current workspace as it ships, or as its file has it for one of the user's."))
        .flag(b("save", "s", "Save the current workspace."))
        .flag(FlagDef::new("saveAs", "sa", ArgType::String, Value::Null, "Save the current workspace under this name, which becomes current."))
        .flag(FlagDef::new("delete", "d", ArgType::String, Value::Null, "Delete a workspace the user saved, by its name."))
        .flag(FlagDef::new("import", "i", ArgType::String, Value::Null, "Copy a workspace file into the workspaces folder: an absolute path."))
        .flag(FlagDef::new("modified", "m", ArgType::String, Value::Null, "Whether the workspace named was changed since it was loaded or saved."))
        .flag(FlagDef::new("type", "t", ArgType::String, Value::Null, "FACTORY, FACTORY_OVERRIDE, MODULE, MODULE_OVERRIDE or USER."))
        .flag(FlagDef::new("parentWorkspaceControl", "pwc", ArgType::String, Value::Null, "The workspace control a control or panel is in, or an empty string."))
        .flag(FlagDef::new("collapseMainWindowControls", "cmw", ArgType::Any, Value::Null, "Keep the main window's layout and collapse its controls but the one named; the switch also hides the main window's bars.").multi(2))
        .flag(b("restoreMainWindowControls", "rmw", "Put back the main window's layout -collapseMainWindowControls kept."))
        .flag(FlagDef::new("setCurrentCallback", "scc", ArgType::String, Value::Null, "MEL: a global proc given the layout's name each time -setCurrent makes one current."))
        .flag(FlagDef::new("setModifiedCallback", "smc", ArgType::String, Value::Null, "MEL: a global proc, taking nothing, run when a layout's modified state changes."))
        .undoable(false),
    );
    s.register(
        CommandDef::<Session>::new(
            "aztekParity",
            "How far Aztek is towards the reference, from the parity ledger (parity/ in the source): the share done over all its areas, and each area's counts. Shown at the foot of the welcome screen.",
            |_, _| Ok(crate::mel::parity::measure()),
        )
        .flag(b("query", "q", "Read it (the only mode)."))
        .undoable(false),
    );
    let t = |name: &str, short: &str, doc: &str| FlagDef::new(name, short, ArgType::String, Value::Null, doc);
    s.register(
        CommandDef::<Session>::new(
            "aztekUserFolder",
            "Where scripts, plug-ins, modules and preferences kept between versions are looked for: -mode aztek (Aztek's own folder), link (an existing folder of the reference's, used in place, written to only by Help > Install > mGear) or custom, with -folder and -version; -copyFrom folder copies one into Aztek's own. -q describes what is in force.",
            user_folder_cmd,
        )
        .flag(b("query", "q", "Describe the choice, the folders on each path and the modules found."))
        .flag(t("mode", "m", "aztek, link or custom."))
        .flag(t("folder", "f", "The folder for link and custom."))
        .flag(t("version", "v", "The version's subfolder to use; empty takes the newest."))
        .flag(b("userSetup", "us", "Whether userSetup scripts run at start."))
        .flag(t("copyFrom", "cf", "Copy this folder into Aztek's own and use that."))
        .flag(t("listVersions", "lv", "The versions a folder holds, newest first."))
        .undoable(false),
    );
    s.register(
        CommandDef::<Session>::new("internalVar", "The user folder's places, each ending in a slash: -userAppDir, -userScriptDir, -userPrefDir, -userShelfDir and the rest.", internal_var)
            .flag(b("userAppDir", "uad", "The user folder."))
            .flag(b("userScriptDir", "usd", "Its scripts."))
            .flag(b("userPrefDir", "upd", "Its preferences."))
            .flag(b("userShelfDir", "ush", "Its shelves."))
            .flag(b("userMarkingMenuDir", "umm", "Its marking menus."))
            .flag(b("userBitmapsDir", "ubd", "Its icons."))
            .flag(b("userHotkeyDir", "uhk", "Its hotkeys."))
            .flag(b("userPresetsDir", "ups", "Its presets."))
            .flag(b("userWorkspaceDir", "uwd", "Its projects."))
            .flag(b("userTmpDir", "utd", "The temporary folder."))
            .flag(b("mayaInstallDir", "mid", "Where the application is installed."))
            .undoable(false),
    );
    s.register(
        CommandDef::<Session>::new("loadModule", "Modules added since start-up: -scan lists module files not yet read, -load file reads one, -allModules reads every one -scan finds. Returns the files, or the modules read.", load_module)
            .undoable(false)
            .flag(b("allModules", "a", "Read every module file not read yet."))
            .flag(FlagDef::new("load", "ld", ArgType::String, Value::Null, "Read this module definition file."))
            .flag(b("scan", "sc", "List the module files on the module paths not read yet; nothing is read.")),
    );
    s.register(
        CommandDef::<Session>::new("moduleInfo", "Ask about the modules found: -listModules, or -moduleName with -path, -version or -definition.", module_info)
            .flag(b("listModules", "lm", "Their names."))
            .flag(t("moduleName", "mn", "The module asked about."))
            .flag(b("path", "p", "Where it is."))
            .flag(b("version", "v", "Its version."))
            .flag(b("definition", "d", "Its .mod file."))
            .undoable(false),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_variables() {
        std::env::set_var("AZ_UF_TEST", "there");
        assert_eq!(expand("$AZ_UF_TEST/a"), "there/a");
        assert_eq!(expand("${AZ_UF_TEST}b"), "thereb");
        assert_eq!(expand("%AZ_UF_TEST%\\c"), "there\\c");
        assert_eq!(expand("100% $"), "100% $");
    }
}
