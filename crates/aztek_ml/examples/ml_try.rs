//! Tries the pieces from a terminal: `ml_try fetch <id or repo>`, `ml_try info <path>`, `ml_try text <folder> <prompt>`,
//! `ml_try image <folder> <prompt> <out.png> [size] [steps]`. Models go to $AZTEK_MODELS, or ./models.

use aztek_ml::{catalog, fetch, image_gen, inspect, text};
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let models = PathBuf::from(std::env::var("AZTEK_MODELS").unwrap_or_else(|_| "models".into()));
    let r = match args.first().map(String::as_str) {
        Some("fetch") => {
            let id = &args[1];
            let (repo, files): (&str, Vec<&str>) = match catalog::find(id) {
                Some(e) => (e.repo, e.files.to_vec()),
                None => (id.as_str(), image_gen::FILES.to_vec()),
            };
            let mut last = 0;
            fetch::fetch(&models, repo, &files, &mut |file, done, total| {
                if done - last > 50_000_000 || done == total {
                    last = done;
                    eprintln!("{file}: {} of {}", inspect::short_size(done), inspect::short_size(total));
                }
            })
            .map(|p| p.display().to_string())
        }
        Some("info") => inspect::inspect(Path::new(&args[1])).map(|i| format!("{i:#?}")),
        Some("text") => {
            let t = std::time::Instant::now();
            let mut n = 0;
            let r = text::generate(Path::new(&args[1]), &args[2], &text::TextSettings::default(), &mut |_| {
                n += 1;
                true
            });
            eprintln!("{n} pieces in {:?}", t.elapsed());
            r
        }
        Some("image") => {
            let size = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(256);
            let steps = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(8);
            let t = std::time::Instant::now();
            let settings = image_gen::ImageSettings { width: size, height: size, steps, ..Default::default() };
            image_gen::generate(Path::new(&args[1]), &args[2], &settings, &mut |i, n| {
                eprintln!("step {i} of {n} at {:?}", t.elapsed());
                true
            })
            .and_then(|(rgb, w, h)| image_gen::save(Path::new(&args[3]), &rgb, w, h).map(|_| format!("{} ({w}x{h})", args[3])))
        }
        _ => Err("fetch, info, text or image".into()),
    };
    match r {
        Ok(s) => println!("{s}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
