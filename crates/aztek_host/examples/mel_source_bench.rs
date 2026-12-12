//! Times `source` of a built-in script against running the same text through `eval`, which reads it every time.
//! `cargo run --release -p aztek_host --example mel_source_bench -- [script name] [runs]`

use aztek_host::Core;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap_or_else(|| "fileOptions".into());
    let runs: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(100);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts");
    let text = ["startup", "others", "AETemplates"]
        .iter()
        .find_map(|d| std::fs::read_to_string(root.join(d).join(format!("{name}.mel"))).ok())
        .unwrap_or_else(|| panic!("no scripts/*/{name}.mel"));
    let mut c = Core::new();
    let t = Instant::now();
    let bad = aztek_host::mel::parse_builtin_scripts();
    let (n, _) = aztek_host::mel::builtin_scripts_parsed();
    println!("parse all {n} built-in scripts: {:?} ({} failed)", t.elapsed(), bad.len());

    c.mel_checked(&format!("source \"{name}.mel\";")).unwrap();
    let t = Instant::now();
    for _ in 0..runs {
        c.mel_checked(&format!("source \"{name}.mel\";")).unwrap();
    }
    let built_in = t.elapsed() / runs;

    let quoted = text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    let t = Instant::now();
    for _ in 0..runs {
        c.mel_checked(&format!("eval \"{quoted}\";")).unwrap();
    }
    let read_each_time = t.elapsed() / runs;
    println!("{name}.mel ({} bytes): source {built_in:?}, read each time {read_each_time:?}", text.len());
}
