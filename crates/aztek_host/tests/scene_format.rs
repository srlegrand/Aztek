//! Every unit scene and every Mantis example, saved as Aztek's own text (`.aza`, docs/SCENE_FORMAT.md) and as its
//! binary (`.azb`) and read back, is the same scene as saved as `.ma` and read back: the same `.ma` text comes out of
//! all three, and the `.azb` holds the `.aza` text byte for byte. Each failing scene is reported by name.

use aztek_host::Core;
use std::path::{Path, PathBuf};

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
fn body(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default().lines().filter(|l| !l.starts_with("//Name:") && !l.starts_with("// End of")).collect::<Vec<_>>().join("\n")
}

#[test]
fn every_scene_reads_back_the_same_from_aza_and_azb() {
    let mut all = Vec::new();
    scenes(&repo("tests/unit_scenes"), &mut all);
    scenes(&repo("examples/mantis"), &mut all);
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
