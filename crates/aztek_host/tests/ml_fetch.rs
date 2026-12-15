//! A model's download: the lines it writes in the script history, the node's file set when it is here, and the word
//! to the shell at the end.
//!
//! Nothing is fetched from outside: a small server in this file stands in for the hub (`AZTEK_MODEL_HOST`) and hands
//! out files slowly, cut short, or with no size, as a real one can.
//!
//! A download is done by a worker process (`aztek-ml-worker`), which cargo builds the first time a test here needs it
//! unless `AZTEK_ML_WORKER` names one. The tests end it half way in every way it can end: cancelled, ended from
//! outside as the system ends one, an error inside it, a worker that never answers, a worker program that is missing.

use aztek_host::context_graph::network;
use aztek_host::{ml, take_ui_requests_for_tests, Core};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How one file is handed out.
#[derive(Clone, Default)]
struct Served {
    bytes: Vec<u8>,
    /// The pause after each piece sent.
    pause: Duration,
    /// The first time it is asked for, the connection drops after this many bytes.
    cut: Option<usize>,
    /// Sent with no Content-Length.
    no_size: bool,
}

struct Hub {
    port: u16,
    files: Mutex<BTreeMap<String, Served>>,
    /// How many times each path was fetched with GET.
    gets: Mutex<BTreeMap<String, usize>>,
    served: AtomicUsize,
}

const PIECE: usize = 16 * 1024;

fn answer(hub: &Hub, mut stream: TcpStream) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() {
        return;
    }
    let mut range = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
        if let Some(r) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
            range = r.trim().trim_end_matches('-').parse().unwrap_or(0);
        }
    }
    let mut parts = first.split_whitespace();
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    hub.served.fetch_add(1, Ordering::Relaxed);
    // The list of a repository's files.
    if let Some(repo) = path.strip_prefix("/api/models/").map(|p| p.split('?').next().unwrap_or(p)) {
        let prefix = format!("/{repo}/resolve/main/");
        let names: Vec<Value> = hub.files.lock().unwrap().iter().filter_map(|(p, f)| p.strip_prefix(&prefix).map(|n| json!({"rfilename": n, "size": f.bytes.len()}))).collect();
        let body = json!({"siblings": names}).to_string();
        let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        return;
    }
    let Some(file) = hub.files.lock().unwrap().get(path).cloned() else {
        let _ = write!(stream, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    };
    let size = if file.no_size { String::new() } else { format!("Content-Length: {}\r\n", file.bytes.len().saturating_sub(range)) };
    if method == "HEAD" {
        let _ = write!(stream, "HTTP/1.1 200 OK\r\n{size}Connection: close\r\n\r\n");
        return;
    }
    let nth = {
        let mut gets = hub.gets.lock().unwrap();
        let n = gets.entry(path.to_string()).or_insert(0);
        *n += 1;
        *n
    };
    if range >= file.bytes.len() && range > 0 {
        let _ = write!(stream, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    let head = if range > 0 { format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {range}-{}/{}\r\n", file.bytes.len() - 1, file.bytes.len()) } else { "HTTP/1.1 200 OK\r\n".to_string() };
    if write!(stream, "{head}{size}Connection: close\r\n\r\n").is_err() {
        return;
    }
    let mut sent = 0;
    for piece in file.bytes[range..].chunks(PIECE) {
        if nth == 1 && file.cut.is_some_and(|c| sent >= c) {
            // The line drops: the far side sees fewer bytes than it was promised.
            return;
        }
        if stream.write_all(piece).and_then(|_| stream.flush()).is_err() {
            return;
        }
        sent += piece.len();
        std::thread::sleep(file.pause);
    }
}

/// The one stand-in hub of this file, and the models folder its downloads go to.
fn hub() -> &'static Arc<Hub> {
    worker();
    static HUB: OnceLock<Arc<Hub>> = OnceLock::new();
    HUB.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let hub = Arc::new(Hub { port: listener.local_addr().unwrap().port(), files: Default::default(), gets: Default::default(), served: AtomicUsize::new(0) });
        let models = std::env::temp_dir().join(format!("aztek-ml-fetch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&models);
        std::env::set_var("AZTEK_MODELS", &models);
        std::env::set_var("AZTEK_MODEL_HOST", format!("http://127.0.0.1:{}", hub.port));
        ml::progress_every(Duration::from_millis(20));
        let h = hub.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let h = h.clone();
                std::thread::spawn(move || answer(&h, stream));
            }
        });
        hub
    })
}

/// Sees to it that the worker program is where the host looks for it: beside the test programs' folder.
fn worker() {
    static BUILT: std::sync::Once = std::sync::Once::new();
    BUILT.call_once(|| {
        if std::env::var_os("AZTEK_ML_WORKER").is_some() {
            return;
        }
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let mut build = std::process::Command::new(cargo);
        build.args(["build", "-p", "aztek_ml", "--bin", "aztek-ml-worker"]);
        if !cfg!(debug_assertions) {
            build.arg("--release");
        }
        assert!(build.status().expect("cargo builds the worker").success(), "the worker program did not build");
    });
}

fn models() -> PathBuf {
    hub();
    PathBuf::from(std::env::var("AZTEK_MODELS").unwrap())
}

fn serve(repo: &str, file: &str, served: Served) {
    hub().files.lock().unwrap().insert(format!("/{repo}/resolve/main/{file}"), served);
}

fn bytes(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

/// A model of one file that takes about a second to come.
fn slow(repo: &str, size: usize) {
    serve(repo, "weights.safetensors", Served { bytes: bytes(size), pause: Duration::from_millis(25), ..Default::default() });
}

/// The history lines not read yet, as text.
fn lines(c: &mut Core) -> Vec<String> {
    c.take_log().as_array().unwrap().iter().map(|l| l["text"].as_str().unwrap().to_string()).collect()
}

/// Idle steps, as the shell makes them, until `done` or half a minute. Returns every history line written meanwhile.
fn idle_until(c: &mut Core, mut done: impl FnMut(&mut Core) -> bool) -> Vec<String> {
    let start = Instant::now();
    let mut all = Vec::new();
    loop {
        c.idle();
        all.extend(lines(c));
        if done(c) {
            c.idle();
            all.extend(lines(c));
            return all;
        }
        assert!(start.elapsed().as_secs() < 30, "still waiting; said so far: {all:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn text(c: &mut Core, plug: &str) -> String {
    c.mel_checked(&format!("getAttr {plug}")).unwrap().as_str().unwrap_or("").to_string()
}

/// The percentages of the lines that say how far a model is.
fn percents(all: &[String], name: &str) -> Vec<u32> {
    let start = format!("// modelFetch: {name}: ");
    all.iter().filter_map(|l| l.strip_prefix(&start)?.strip_suffix("% //")?.rsplit(", ").next()?.parse().ok()).collect()
}

fn requests() -> Vec<String> {
    take_ui_requests_for_tests().as_array().unwrap().iter().map(|r| r.as_str().unwrap().to_string()).collect()
}

#[test]
fn the_download_button_says_how_far_it_is_and_sets_the_file() {
    slow("tester/slow-model", 40 * PIECE);
    let folder = models().join("tester--slow-model");
    let mut c = Core::new();
    c.mel_checked("createNode -n m azModel; setAttr -type \"string\" m.source \"tester/slow-model\";").unwrap();
    let net = |c: &Core| network(c, &json!({"context": "ml"}).to_string());
    let button = net(&c)["nodes"][0]["actions"][0][1].as_str().unwrap().to_string();
    assert_eq!(button, "modelFetch -node m");
    requests();
    assert_eq!(c.mel_checked(&button).unwrap(), "fetching");
    // Nothing more is asked: no mlPoll, no -status. The idle steps alone bring it home.
    let mut under_node = Vec::new();
    let all = idle_until(&mut c, |c| {
        under_node.push(net(c)["nodes"][0]["info"].as_str().unwrap().to_string());
        !text(c, "m.file").is_empty()
    });
    assert_eq!(PathBuf::from(text(&mut c, "m.file")), folder);
    assert!(folder.join("weights.safetensors").is_file());
    let got = percents(&all, "tester/slow-model");
    assert!(got.len() >= 4, "lines keep coming while it downloads: {all:?}");
    assert!(got.windows(2).all(|w| w[0] < w[1]) && *got.last().unwrap() <= 100, "{got:?}");
    assert!(all.iter().any(|l| l.contains(" of 655 KB, ")), "what has arrived out of the total: {all:?}");
    let last = all.iter().rfind(|l| l.contains("modelFetch")).unwrap();
    assert_eq!(*last, format!("// modelFetch: tester/slow-model: downloaded, 655 KB in {} //", folder.display()));
    assert_eq!(all.iter().filter(|l| l.contains("downloaded")).count(), 1);
    // The node said the same while it went, and Download has given way to Read now that it has a file.
    assert!(under_node.iter().any(|t| t.contains(" of 655 KB, ")), "{under_node:?}");
    assert_eq!(net(&c)["nodes"][0]["actions"][0], json!(["Read", "modelLoad m"]));
    assert_eq!(c.mel_checked("modelFetch -status tester/slow-model").unwrap(), format!("here {}", folder.display()));
    // The shell is told once, for its small window.
    assert_eq!(requests(), vec!["modelFetched|tester/slow-model".to_string()]);
    c.idle();
    assert!(requests().is_empty() && !lines(&mut c).iter().any(|l| l.contains("// modelFetch:")));
}

#[test]
fn a_script_hears_of_its_download_with_no_node() {
    slow("tester/by-script", 30 * PIECE);
    serve("tester/by-script", "config.json", Served { bytes: b"{}".to_vec(), ..Default::default() });
    let mut c = Core::new();
    requests();
    assert_eq!(c.mel_checked("modelFetch tester/by-script").unwrap(), "fetching");
    // Asked for twice while it goes: one download, one set of lines.
    assert_eq!(c.mel_checked("modelFetch tester/by-script").unwrap(), "fetching");
    let all = idle_until(&mut c, |c| c.mel_checked("modelFetch -status tester/by-script").unwrap().as_str().unwrap().starts_with("here "));
    let got = percents(&all, "tester/by-script");
    assert!(got.len() >= 3 && got.windows(2).all(|w| w[0] < w[1]), "{all:?}");
    assert_eq!(all.iter().filter(|l| l.contains("downloaded, 492 KB in ")).count(), 1, "{all:?}");
    assert_eq!(hub().gets.lock().unwrap()["/tester/by-script/resolve/main/weights.safetensors"], 1);
    assert_eq!(requests(), vec!["modelFetched|tester/by-script".to_string()]);
    let amount = ml::amount_of("tester/by-script").unwrap();
    assert_eq!((amount.done, amount.total, amount.arrived), (30 * PIECE as u64 + 2, 30 * PIECE as u64 + 2, 30 * PIECE as u64 + 2));
}

#[test]
fn a_download_that_fails_says_so_and_carries_on_when_asked_again() {
    serve("tester/cut-short", "weights.safetensors", Served { bytes: bytes(20 * PIECE), pause: Duration::from_millis(10), cut: Some(8 * PIECE), ..Default::default() });
    let folder = models().join("tester--cut-short");
    let mut c = Core::new();
    c.mel_checked("createNode -n m azModel; setAttr -type \"string\" m.source \"tester/cut-short\"; modelFetch -node m;").unwrap();
    requests();
    let all = idle_until(&mut c, |c| c.mel_checked("modelFetch -status -node m").unwrap().as_str().unwrap().starts_with("failed "));
    let failed: Vec<&String> = all.iter().filter(|l| l.starts_with("// Error: modelFetch: tester/cut-short: the download failed: ")).collect();
    assert_eq!(failed.len(), 1, "{all:?}");
    assert!(!all.iter().any(|l| l.contains("downloaded")), "{all:?}");
    assert_eq!(text(&mut c, "m.file"), "");
    assert!(text(&mut c, "m.summary").starts_with("fetch failed: "));
    assert!(requests().is_empty(), "no window says it worked");
    let part = std::fs::metadata(folder.join("weights.safetensors.part")).unwrap().len();
    assert!(part > 0 && part < 20 * PIECE as u64, "{part}");
    // Asked again, it takes up where it stopped: the first line already counts what was here.
    c.mel_checked("modelFetch -node m;").unwrap();
    let all = idle_until(&mut c, |c| !text(c, "m.file").is_empty());
    assert!(all.iter().any(|l| l.contains("downloaded, 328 KB in ")), "{all:?}");
    let amount = ml::amount_of("tester/cut-short").unwrap();
    assert_eq!((amount.done, amount.arrived), (20 * PIECE as u64, 20 * PIECE as u64 - part));
    assert_eq!(std::fs::read(folder.join("weights.safetensors")).unwrap(), bytes(20 * PIECE));
    assert_eq!(requests(), vec!["modelFetched|tester/cut-short".to_string()]);
}

#[test]
fn a_download_waited_for_writes_its_lines_and_one_already_here_says_so() {
    slow("tester/waited", 24 * PIECE);
    let folder = models().join("tester--waited");
    let mut c = Core::new();
    requests();
    let got = c.mel_checked("modelFetch -wait tester/waited").unwrap();
    assert_eq!(PathBuf::from(got.as_str().unwrap()), folder);
    let all = lines(&mut c);
    assert!(percents(&all, "tester/waited").len() >= 3, "{all:?}");
    assert!(all.iter().any(|l| l.contains("tester/waited: downloaded, 393 KB in ")), "{all:?}");
    assert_eq!(requests(), vec!["modelFetched|tester/waited".to_string()]);
    // Once more, to a node: nothing comes over the wire, the line says it was here, the file is set, no window.
    let asked = hub().gets.lock().unwrap()["/tester/waited/resolve/main/weights.safetensors"];
    c.mel_checked("createNode -n m azModel; setAttr -type \"string\" m.source \"tester/waited\"; modelFetch -wait -node m;").unwrap();
    let all = lines(&mut c);
    assert!(all.contains(&format!("// modelFetch: tester/waited: already here, in {} //", folder.display())), "{all:?}");
    assert!(!all.iter().any(|l| l.contains("downloaded")), "{all:?}");
    assert_eq!(PathBuf::from(text(&mut c, "m.file")), folder);
    assert_eq!(hub().gets.lock().unwrap()["/tester/waited/resolve/main/weights.safetensors"], asked);
    assert!(requests().is_empty());
}

#[test]
fn a_server_that_gives_no_size_still_gets_lines() {
    serve("tester/no-size", "weights.safetensors", Served { bytes: bytes(30 * PIECE), pause: Duration::from_millis(25), no_size: true, ..Default::default() });
    let mut c = Core::new();
    c.mel_checked("modelFetch tester/no-size").unwrap();
    let all = idle_until(&mut c, |c| c.mel_checked("modelFetch -status tester/no-size").unwrap().as_str().unwrap().starts_with("here "));
    let going: Vec<&String> = all.iter().filter(|l| l.ends_with("KB, the server did not say out of how much //")).collect();
    assert!(going.len() >= 3, "{all:?}");
    assert!(all.iter().any(|l| l.contains("downloaded, 492 KB in ")), "{all:?}");
}

#[test]
fn a_catalog_model_is_named_by_its_label() {
    for (file, size) in [("config.json", 40), ("tokenizer.json", 3000), ("model.safetensors", 20 * PIECE)] {
        serve("HuggingFaceTB/SmolLM2-360M-Instruct", file, Served { bytes: bytes(size), pause: Duration::from_millis(20), ..Default::default() });
    }
    let mut c = Core::new();
    // Two nodes name the one model, one by its catalog name and one by its repository: one download, both served.
    c.mel_checked(
        "createNode -n m azModel; setAttr -type \"string\" m.source \"smollm2-360m\"; modelFetch -node m; \
         createNode -n r azModel; setAttr -type \"string\" r.source \"HuggingFaceTB/SmolLM2-360M-Instruct\"; modelFetch -node r;",
    )
    .unwrap();
    requests();
    let all = idle_until(&mut c, |c| !text(c, "m.file").is_empty());
    assert_eq!(text(&mut c, "r.file"), text(&mut c, "m.file"));
    assert_eq!(hub().gets.lock().unwrap()["/HuggingFaceTB/SmolLM2-360M-Instruct/resolve/main/model.safetensors"], 1);
    assert_eq!(all.iter().filter(|l| l.contains("downloaded")).count(), 1, "{all:?}");
    assert!(percents(&all, "SmolLM2 360M Instruct (smollm2-360m)").len() >= 2, "{all:?}");
    // The total is the three files together from the first line on.
    assert!(all.iter().filter(|l| l.contains("% //")).all(|l| l.contains(" of 331 KB, ")), "{all:?}");
    assert!(all.iter().any(|l| l.starts_with("// modelFetch: SmolLM2 360M Instruct (smollm2-360m): downloaded, 331 KB in ")), "{all:?}");
    assert_eq!(requests(), vec!["modelFetched|SmolLM2 360M Instruct (smollm2-360m)".to_string()]);
    // A name nobody has: one line that it failed, from the idle step.
    c.mel_checked("modelFetch tester/not-there").unwrap();
    let all = idle_until(&mut c, |c| c.mel_checked("modelFetch -status tester/not-there").unwrap().as_str().unwrap().starts_with("failed "));
    assert_eq!(all.iter().filter(|l| l.starts_with("// Error: modelFetch: tester/not-there: the download failed: ")).count(), 1, "{all:?}");
}

#[test]
fn a_node_deleted_or_a_scene_closed_half_way_harms_nothing() {
    slow("tester/node-goes", 30 * PIECE);
    slow("tester/scene-goes", 30 * PIECE);
    let mut c = Core::new();
    c.mel_checked("createNode -n m azModel; setAttr -type \"string\" m.source \"tester/node-goes\"; modelFetch -node m;").unwrap();
    idle_until(&mut c, |c| c.mel_checked("modelFetch -status tester/node-goes").unwrap().as_str().unwrap().contains('%'));
    c.mel_checked("delete m;").unwrap();
    let all = idle_until(&mut c, |c| c.mel_checked("modelFetch -status tester/node-goes").unwrap().as_str().unwrap().starts_with("here "));
    assert_eq!(all.iter().filter(|l| l.contains("tester/node-goes: downloaded, 492 KB in ")).count(), 1, "{all:?}");
    assert!(!all.iter().any(|l| l.contains("Error")), "{all:?}");
    // The delete is undone after the download: the node is back as it was, and asking again finds the model here.
    c.mel_checked("undo;").unwrap();
    assert_eq!(text(&mut c, "m.file"), "");
    c.mel_checked("modelFetch -node m;").unwrap();
    let all = idle_until(&mut c, |c| !text(c, "m.file").is_empty());
    assert!(all.iter().any(|l| l.contains("tester/node-goes: already here, in ")), "{all:?}");
    // A new scene half way through another download: it ends as any other, and nothing is written into the new scene.
    c.mel_checked("createNode -n n azModel; setAttr -type \"string\" n.source \"tester/scene-goes\"; modelFetch -node n;").unwrap();
    idle_until(&mut c, |c| c.mel_checked("modelFetch -status tester/scene-goes").unwrap().as_str().unwrap().contains('%'));
    c.mel_checked("file -f -new;").unwrap();
    let all = idle_until(&mut c, |c| c.mel_checked("modelFetch -status tester/scene-goes").unwrap().as_str().unwrap().starts_with("here "));
    assert!(all.iter().any(|l| l.contains("tester/scene-goes: downloaded, ")) && !all.iter().any(|l| l.contains("Error")), "{all:?}");
    assert_eq!(c.mel_checked("ls -type azModel").unwrap().as_array().map_or(0, Vec::len), 0);
}

#[test]
fn a_models_folder_that_cannot_be_written_is_a_failed_download() {
    serve("tester/nowhere", "weights.safetensors", Served { bytes: bytes(PIECE), ..Default::default() });
    // A file stands where the model's folder would be made.
    std::fs::create_dir_all(models()).unwrap();
    std::fs::write(models().join("tester--nowhere"), b"in the way").unwrap();
    let mut c = Core::new();
    c.mel_checked("createNode -n m azModel; setAttr -type \"string\" m.source \"tester/nowhere\"; modelFetch -node m;").unwrap();
    requests();
    let all = idle_until(&mut c, |c| c.mel_checked("modelFetch -status tester/nowhere").unwrap().as_str().unwrap().starts_with("failed "));
    assert_eq!(all.iter().filter(|l| l.starts_with("// Error: modelFetch: tester/nowhere: the download failed: ")).count(), 1, "{all:?}");
    assert_eq!(text(&mut c, "m.file"), "");
    assert!(requests().is_empty());
    assert!(c.mel_checked("modelFetch -wait tester/nowhere").is_err());
}

fn status(c: &mut Core, name: &str) -> String {
    c.mel_checked(&format!("modelFetch -status {name}")).unwrap().as_str().unwrap().to_string()
}

/// Waits until no worker is at work on a download and the processes named are gone.
fn no_fetch_worker(name: &str, pids: &[u32]) {
    let start = Instant::now();
    let there = |pid: &u32| cfg!(target_os = "linux") && std::path::Path::new(&format!("/proc/{pid}")).exists();
    while !ml::fetch_worker_ids(name).is_empty() || pids.iter().any(there) {
        assert!(start.elapsed() < Duration::from_secs(10), "a download's worker is still there: {:?} {pids:?}", ml::fetch_worker_ids(name));
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A slow model of `pieces` pieces on a node `m`, its download started and some of it here.
fn under_way(repo: &str, pieces: usize) -> Core {
    slow(repo, pieces * PIECE);
    let mut c = Core::new();
    c.mel_checked(&format!("createNode -n m azModel; setAttr -type \"string\" m.source \"{repo}\"; modelFetch -node m;")).unwrap();
    // Some of it has come over the wire, so there is a part on disk.
    idle_until(&mut c, |_| ml::amount_of(repo).is_some_and(|a| a.arrived > 0));
    c
}

fn button(c: &Core) -> Value {
    network(c, &json!({"context": "ml"}).to_string())["nodes"][0]["actions"][0].clone()
}

#[test]
fn a_download_is_done_by_a_worker_process_that_ends_with_it() {
    let mut c = under_way("tester/by-worker", 40);
    let pids = ml::fetch_worker_ids("tester/by-worker");
    assert_eq!(pids.len(), 1, "one worker for one download");
    assert_ne!(pids[0], std::process::id(), "not Aztek's own process");
    // Asked for again while it goes: the same worker, no second one.
    c.mel_checked("modelFetch tester/by-worker").unwrap();
    assert_eq!(ml::fetch_worker_ids("tester/by-worker"), pids);
    idle_until(&mut c, |c| !text(c, "m.file").is_empty());
    no_fetch_worker("tester/by-worker", &pids);
}

#[test]
fn a_download_cancelled_keeps_what_came_and_carries_on_when_asked_again() {
    let mut c = under_way("tester/cancelled", 60);
    let folder = models().join("tester--cancelled");
    // While it goes, the node's button ends it.
    assert_eq!(button(&c), json!(["Cancel", "modelFetch -cancel -node m"]));
    let pids = ml::fetch_worker_ids("tester/cancelled");
    requests();
    assert_eq!(c.mel_checked("modelFetch -cancel -node m").unwrap(), "cancelled");
    assert_eq!(status(&mut c, "tester/cancelled"), "cancelled");
    no_fetch_worker("tester/cancelled", &pids);
    let all = idle_until(&mut c, |c| text(c, "m.summary") == "fetch cancelled");
    assert_eq!(all.iter().filter(|l| l.as_str() == "// modelFetch: tester/cancelled: cancelled; asked again, it carries on from where it stopped //").count(), 1, "{all:?}");
    assert!(!all.iter().any(|l| l.contains("Error") || l.contains("downloaded")), "{all:?}");
    assert_eq!(text(&mut c, "m.file"), "");
    assert!(requests().is_empty(), "no window says it worked");
    assert_eq!(button(&c), json!(["Download", "modelFetch -node m"]));
    // Cancelled twice, or with nothing going: an error that says so, and nothing else changes.
    assert!(c.mel_checked("modelFetch -cancel -node m").unwrap_err().to_string().contains("is not being downloaded"));
    assert!(c.mel_checked("modelFetch -cancel tester/never-asked").is_err());
    let part = std::fs::metadata(folder.join("weights.safetensors.part")).unwrap().len();
    assert!(part > 0 && part < 60 * PIECE as u64, "{part}");
    // Asked again, it takes up where it stopped.
    c.mel_checked("modelFetch -node m").unwrap();
    idle_until(&mut c, |c| !text(c, "m.file").is_empty());
    let amount = ml::amount_of("tester/cancelled").unwrap();
    assert_eq!((amount.done, amount.arrived), (60 * PIECE as u64, 60 * PIECE as u64 - part));
    assert_eq!(std::fs::read(folder.join("weights.safetensors")).unwrap(), bytes(60 * PIECE));
}

#[test]
fn a_download_whose_worker_is_ended_from_outside_is_a_failed_download_and_nothing_more() {
    let mut c = under_way("tester/killed", 60);
    let pids = ml::fetch_worker_ids("tester/killed");
    // As the system ends a process when the machine runs out of memory.
    assert!(std::process::Command::new("kill").args(["-9", &pids[0].to_string()]).status().unwrap().success());
    let all = idle_until(&mut c, |c| status(c, "tester/killed").starts_with("failed "));
    assert_eq!(all.iter().filter(|l| l.starts_with("// Error: modelFetch: tester/killed: the download failed: the system ended the worker")).count(), 1, "{all:?}");
    no_fetch_worker("tester/killed", &pids);
    c.idle();
    assert!(text(&mut c, "m.summary").starts_with("fetch failed: "));
    // Aztek goes on, and the download carries on when asked again.
    c.mel_checked("modelFetch -node m").unwrap();
    idle_until(&mut c, |c| !text(c, "m.file").is_empty());
    assert_eq!(std::fs::read(models().join("tester--killed/weights.safetensors")).unwrap(), bytes(60 * PIECE));
}

#[test]
fn every_way_a_download_worker_can_go_wrong_is_a_failed_download() {
    for (fault, said) in [("panic", "an error inside the run"), ("abort", "the worker ran out of memory"), ("exit", "the worker stopped on an error inside it (code 3)")] {
        let repo = format!("tester/fault-{fault}");
        slow(&repo, 8 * PIECE);
        ml::worker_env("AZTEK_ML_WORKER_FAULT", fault);
        let mut c = Core::new();
        c.mel_checked(&format!("createNode -n m azModel; setAttr -type \"string\" m.source \"{repo}\"; modelFetch -node m;")).unwrap();
        let all = idle_until(&mut c, |c| status(c, &repo).starts_with("failed "));
        assert!(status(&mut c, &repo).contains(said), "{fault}: {}", status(&mut c, &repo));
        assert_eq!(all.iter().filter(|l| l.starts_with(&format!("// Error: modelFetch: {repo}: the download failed: "))).count(), 1, "{fault}: {all:?}");
        c.idle();
        assert!(text(&mut c, "m.summary").starts_with("fetch failed: "), "{fault}");
        assert_eq!(text(&mut c, "m.file"), "");
        // Waited for, the command's error says it and no line says it twice.
        let e = c.mel_checked(&format!("modelFetch -wait {repo}")).unwrap_err().to_string();
        assert!(e.contains("the download failed") && e.contains(said), "{fault}: {e}");
        let after = lines(&mut c);
        assert!(after.iter().filter(|l| l.contains("the download failed")).count() <= 1, "{fault}: {after:?}");
    }
    // A worker that never answers: Cancel ends it.
    slow("tester/fault-hang", 8 * PIECE);
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "hang");
    let mut c = Core::new();
    c.mel_checked("modelFetch tester/fault-hang").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(status(&mut c, "tester/fault-hang").starts_with("fetching "));
    let pids = ml::fetch_worker_ids("tester/fault-hang");
    assert_eq!(c.mel_checked("modelFetch -cancel tester/fault-hang").unwrap(), "cancelled");
    no_fetch_worker("tester/fault-hang", &pids);
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "");
}

#[test]
fn a_missing_worker_program_is_an_error_that_says_so() {
    serve("tester/no-worker", "weights.safetensors", Served { bytes: bytes(PIECE), ..Default::default() });
    ml::worker_env("AZTEK_ML_WORKER", "/nowhere/aztek-ml-worker");
    let mut c = Core::new();
    c.mel_checked("createNode -n m azModel; setAttr -type \"string\" m.source \"tester/no-worker\";").unwrap();
    let e = c.mel_checked("modelFetch -node m").unwrap_err().to_string();
    assert!(e.contains("the worker program AZTEK_ML_WORKER names is not there"), "{e}");
    assert!(status(&mut c, "tester/no-worker").starts_with("failed "));
    assert!(text(&mut c, "m.summary").starts_with("fetch failed: "));
    assert!(c.mel_checked("modelFetch -wait tester/no-worker").is_err());
    assert!(!matches!(ml::work_of("fetch:tester/no-worker"), Some(ml::Work::Going(_))), "nothing is left going");
    ml::worker_env("AZTEK_ML_WORKER", "");
    c.mel_checked("modelFetch -wait -node m").unwrap();
    assert!(!text(&mut c, "m.file").is_empty());
}
