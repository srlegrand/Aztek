//! Every unit scene and every Mantis example, saved as Aztek's own text (`.aza`, docs/SCENE_FORMAT.md) and as its
//! binary (`.azb`) and read back, is the same scene as saved as `.ma` and read back: the same `.ma` text comes out of
//! all three, and the `.azb` holds the `.aza` text byte for byte. Each failing scene is reported by name.
//! Every unit scene is also kept in all three forms (`X.ma`, `X.aza`, `X.azb`, written by
//! `examples/tools/save_unit_scenes_in_every_form.py`), and the three files on disk open into the same scene.

use aztek_host::Core;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The tests open scenes one at a time: a Core's playback range is the process's, and two at once mix them.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn repo(sub: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(sub)
}

fn scenes(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut all: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    all.sort();
    for p in all {
        if p.is_dir() {
            scenes(&p, out);
        } else if p.extension().is_some_and(|e| e == "ma" || e == "aza" || e == "azb") {
            out.push(p);
        }
    }
}

fn slashed(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// Opens `from`, saves it as `to` in `ty`, and returns what went wrong.
fn open_and_save(from: &Path, to: &Path, ty: &str) -> Result<(), String> {
    let mut c = Core::new();
    c.mel_checked(&format!("file -f -o \"{}\";", slashed(from)))?;
    c.mel_checked(&format!("file -rename \"{}\"; file -f -save -type \"{ty}\";", slashed(to)))?;
    Ok(())
}

/// The file's text without the lines that name the file it was saved as.
/// A saved scene's text without what says only what this session has open: the file's name, and a USD proxy shape's
/// stage id and the names of the layers this session made for it (`/tmp/.../session1.usda`, `anon:13:anon_root_4.usda`).
fn body(p: &Path) -> String {
    let session_only = |l: &str| [".stageCacheId\"", ".sessionLayerName\"", ".rootLayerName\" -type \"string\" \"anon:"].iter().any(|k| l.contains(k));
    std::fs::read_to_string(p).unwrap_or_default().lines().filter(|l| !l.starts_with("//Name:") && !l.starts_with("// End of") && !session_only(l)).collect::<Vec<_>>().join("\n")
}

/// A unit scene's `.aza` or `.azb` kept beside its `.ma`: the same scene in another form, which
/// `every_unit_scene_is_kept_alike_in_all_three_forms` checks against the `.ma`.
fn a_kept_form(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "aza" || e == "azb") && p.with_extension("ma").exists()
}

#[test]
fn every_scene_reads_back_the_same_from_aza_and_azb() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = Vec::new();
    scenes(&repo("tests/unit_scenes"), &mut all);
    scenes(&repo("examples/mantis"), &mut all);
    all.retain(|p| !a_kept_form(p));
    assert!(all.len() > 50, "{} scenes", all.len());
    let tmp = std::env::temp_dir().join(format!("aztek_scene_format_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let mut problems = Vec::new();
    for (i, p) in all.iter().enumerate() {
        let name = slashed(p.strip_prefix(repo("")).unwrap_or(p));
        // Each saved once in its own type, then each read back and saved as .ma.
        let (ma1, aza1) = (tmp.join(format!("{i}_first.ma")), tmp.join(format!("{i}_first.aza")));
        let (ma2, aza2) = (tmp.join(format!("{i}_from_ma.ma")), tmp.join(format!("{i}_from_aza.ma")));
        let (azb1, azb2) = (tmp.join(format!("{i}_first.azb")), tmp.join(format!("{i}_from_azb.ma")));
        let steps = || -> Result<(), String> {
            open_and_save(p, &ma1, "mayaAscii")?;
            open_and_save(p, &aza1, "aztekAscii")?;
            open_and_save(p, &azb1, "aztekBinary")?;
            open_and_save(&ma1, &ma2, "mayaAscii")?;
            open_and_save(&aza1, &aza2, "mayaAscii")?;
            open_and_save(&azb1, &azb2, "mayaAscii")?;
            Ok(())
        };
        if let Err(e) = steps() {
            problems.push(format!("{name}: {e}"));
            continue;
        }
        let head = std::fs::read_to_string(&aza1).unwrap_or_default();
        if !head.starts_with("//Aztek ASCII") || head.contains("//Maya ASCII") || head.lines().any(|l| l.starts_with("requires maya ")) {
            problems.push(format!("{name}: the .aza file has the reference's header"));
        }
        // The binary holds the text the .aza holds, save the line naming the file.
        match aztek_scene::azb_file::decode(&std::fs::read(&azb1).unwrap_or_default()) {
            Ok(text) => {
                let lines = |t: &str| t.lines().filter(|l| !l.starts_with("//Name:") && !l.starts_with("// End of")).map(str::to_string).collect::<Vec<_>>();
                if lines(&text) != lines(&head) {
                    problems.push(format!("{name}: the .azb does not hold the .aza's text"));
                }
            }
            Err(e) => problems.push(format!("{name}: the .azb does not read: {e}")),
        }
        if body(&ma2) != body(&azb2) {
            problems.push(format!("{name}: .ma and .azb read back differently"));
        }
        let (a, b) = (body(&ma2), body(&aza2));
        if a != b {
            let line = a.lines().zip(b.lines()).position(|(x, y)| x != y).unwrap_or(a.lines().count().min(b.lines().count()));
            problems.push(format!(
                "{name}: differs from line {}: .ma gives {:?}, .aza gives {:?}",
                line + 1,
                a.lines().nth(line).unwrap_or("(end)"),
                b.lines().nth(line).unwrap_or("(end)")
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(problems.is_empty(), "{} of {} scenes:\n{}", problems.len(), all.len(), problems.join("\n"));
}

/// Opens `from` and saves it as `.ma` to `to`, and returns what went wrong, a warning or error on opening among it.
fn open_quietly_and_save(from: &Path, to: &Path) -> Result<(), String> {
    // What the file reader warns of comes through the log, as in the application.
    aztek_host::install_logger();
    let mut c = Core::new();
    let before = c.log.len();
    c.mel_checked(&format!("file -f -o \"{}\";", slashed(from)))?;
    let said: Vec<String> = c.log[before..].iter().filter(|l| matches!(l.kind as i32, 2 | 4)).map(|l| l.text.clone()).collect();
    if !said.is_empty() {
        return Err(format!("opening says {said:?}"));
    }
    c.mel_checked(&format!("file -rename \"{}\"; file -f -save -type \"mayaAscii\";", slashed(to)))?;
    Ok(())
}

/// Every unit scene is kept as `.ma`, `.aza` and `.azb`, and the three open quietly into the same scene: each saved
/// as `.ma` gives the same text. A form without its `.ma`, or a `.ma` without both forms, fails by name, with the
/// script that writes them.
#[test]
fn every_unit_scene_is_kept_alike_in_all_three_forms() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = Vec::new();
    scenes(&repo("tests/unit_scenes"), &mut all);
    let ma: Vec<&PathBuf> = all.iter().filter(|p| p.extension().is_some_and(|e| e == "ma")).collect();
    assert!(ma.len() > 100, "{} unit scenes", ma.len());
    let tmp = std::env::temp_dir().join(format!("aztek_three_forms_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let mut problems = Vec::new();
    for (i, p) in ma.iter().enumerate() {
        let name = slashed(p.strip_prefix(repo("tests/unit_scenes")).unwrap_or(p));
        let missing: Vec<&str> = ["aza", "azb"].into_iter().filter(|e| !p.with_extension(e).exists()).collect();
        if !missing.is_empty() {
            problems.push(format!("{name}: no .{} beside it (run examples/tools/save_unit_scenes_in_every_form.py)", missing.join(" or .")));
            continue;
        }
        let mut texts = Vec::new();
        for form in ["ma", "aza", "azb"] {
            let out = tmp.join(format!("{i}_{form}.ma"));
            match open_quietly_and_save(&p.with_extension(form), &out) {
                Ok(()) => texts.push((form, body(&out))),
                Err(e) => problems.push(format!("{name} as .{form}: {e}")),
            }
        }
        if let Some((_, first)) = texts.first() {
            for (form, text) in &texts[1..] {
                if text != first {
                    let line = first.lines().zip(text.lines()).position(|(x, y)| x != y).unwrap_or(first.lines().count().min(text.lines().count()));
                    problems.push(format!(
                        "{name}: the .{form} is not the .ma's scene from line {}: {:?} against {:?}",
                        line + 1,
                        first.lines().nth(line).unwrap_or("(end)"),
                        text.lines().nth(line).unwrap_or("(end)")
                    ));
                }
            }
        }
    }
    for p in all.iter().filter(|p| p.extension().is_some_and(|e| e == "aza" || e == "azb")) {
        // A form whose .ma is gone stays only if it is a scene of its own, kept in that form alone on purpose.
        if !p.with_extension("ma").exists() && p.with_extension("aza").exists() && p.with_extension("azb").exists() {
            let stem = p.with_extension("");
            problems.push(format!("{}: its .aza and .azb are kept but its .ma is gone", slashed(stem.strip_prefix(repo("tests/unit_scenes")).unwrap_or(&stem))));
        }
    }
    problems.dedup();
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(problems.is_empty(), "{} problems over {} unit scenes:\n{}", problems.len(), ma.len(), problems.join("\n"));
}
