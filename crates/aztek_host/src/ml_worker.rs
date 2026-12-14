//! The worker processes that do model runs for Aztek: started here, fed a job, watched, and ended.
//!
//! A run is never done in Aztek's own process. Whatever happens to a worker (it runs out of memory and the system
//! ends it, it stops on an error, it never answers and is cancelled) is a failed or cancelled run and nothing more:
//! Aztek goes on, and the scene is as it was. `aztek_ml::worker` is the other side and says what the two write to
//! each other.

use crate::ml::{set_work, work_of, Work};
use aztek_ml::worker::{Job, Said, PROGRAM};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, OnceLock};

/// A worker at work on one run.
struct Running {
    child: Child,
    /// Held open for as long as the run is wanted: the worker ends when it closes.
    input: Option<ChildStdin>,
    cancelled: bool,
}

fn running() -> &'static Mutex<BTreeMap<String, Running>> {
    static R: OnceLock<Mutex<BTreeMap<String, Running>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// What is known of a run that ended well, beside its result: how long it took and the most memory it held.
fn notes() -> &'static Mutex<BTreeMap<String, (f64, u64)>> {
    static N: OnceLock<Mutex<BTreeMap<String, (f64, u64)>>> = OnceLock::new();
    N.get_or_init(Default::default)
}

pub(crate) fn take_note(key: &str) -> Option<(f64, u64)> {
    notes().lock().unwrap().remove(key)
}

thread_local! {
    // For the tests: what the workers started from this thread find in their environment, and the free memory this
    // thread is told there is.
    static ENV: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static FREE: RefCell<Option<u64>> = const { RefCell::new(None) };
}

/// Sets a variable in the environment of the workers this thread starts from now on. The tests bring faults on
/// with it (`AZTEK_ML_WORKER_FAULT`) and name the worker program (`AZTEK_ML_WORKER`).
pub fn worker_env(name: &str, value: &str) {
    ENV.with(|e| {
        let mut e = e.borrow_mut();
        e.retain(|(n, _)| n != name);
        e.push((name.to_string(), value.to_string()));
    });
}

/// Tells this thread how much memory is free, in place of asking the system; `None` asks the system again. For the
/// tests of a run too large for the machine.
pub fn pretend_free_memory(bytes: Option<u64>) {
    FREE.with(|f| *f.borrow_mut() = bytes);
}

/// The memory a new process could have without the machine swapping, in bytes. `None` when the system does not say.
pub fn free_memory() -> Option<u64> {
    if let Some(bytes) = FREE.with(|f| *f.borrow()) {
        return Some(bytes);
    }
    let mut s = sysinfo::System::new();
    s.refresh_memory();
    let mut free = s.available_memory();
    if let Some(inside) = container_free() {
        free = free.min(inside);
    }
    Some(free).filter(|&b| b > 0)
}

/// What is free under the memory limits this process runs inside (a container's, a job's on a farm): the smallest
/// over its control group and every group above it. What a group's programs hold of their own comes off its limit;
/// what they hold of files read does not, since that is given back when memory is wanted. `None` where there is no
/// limit to read (and off Linux).
fn container_free() -> Option<u64> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let own = std::fs::read_to_string("/proc/self/cgroup").ok()?;
    let number = |p: &std::path::Path| std::fs::read_to_string(p).ok().and_then(|t| t.trim().parse::<u64>().ok());
    let mut free: Option<u64> = None;
    for line in own.lines() {
        let mut parts = line.splitn(3, ':');
        let (Some(_), Some(controllers), Some(path)) = (parts.next(), parts.next(), parts.next()) else { continue };
        // The one hierarchy of the newer layout, or the memory hierarchy of the older.
        let (root, limit, held) = if controllers.is_empty() {
            ("/sys/fs/cgroup", "memory.max", "anon")
        } else if controllers.split(',').any(|c| c == "memory") {
            ("/sys/fs/cgroup/memory", "memory.limit_in_bytes", "total_rss")
        } else {
            continue;
        };
        let root = std::path::Path::new(root);
        let mut dir = root.join(path.trim_start_matches('/'));
        while dir.starts_with(root) {
            // No limit reads as a word or as a number larger than any machine: neither lowers what is free.
            if let Some(max) = number(&dir.join(limit)) {
                let stat = std::fs::read_to_string(dir.join("memory.stat")).unwrap_or_default();
                let holds = stat.lines().find_map(|l| l.strip_prefix(held).and_then(|v| v.trim().parse::<u64>().ok().filter(|_| v.starts_with(' '))));
                if let Some(holds) = holds {
                    let left = max.saturating_sub(holds);
                    free = Some(free.map_or(left, |f| f.min(left)));
                }
            }
            if dir == root || !dir.pop() {
                break;
            }
        }
    }
    free
}

/// The process ids of the workers at work on the runs whose keys start with `prefix`.
pub(crate) fn ids(prefix: &str) -> Vec<u32> {
    running().lock().unwrap().iter().filter(|(k, _)| k.starts_with(prefix)).map(|(_, r)| r.child.id()).collect()
}

/// Where the worker program is: named by `AZTEK_ML_WORKER`, else beside the program that runs (where a build and an
/// install put it), else in a folder above that one (cargo puts a test program a few folders under its programs).
pub(crate) fn program() -> Result<PathBuf, String> {
    let named = ENV.with(|e| e.borrow().iter().find(|(n, _)| n == "AZTEK_ML_WORKER").map(|(_, v)| v.clone())).or_else(|| std::env::var("AZTEK_ML_WORKER").ok()).filter(|p| !p.is_empty());
    if let Some(p) = named {
        let p = PathBuf::from(p);
        return if p.is_file() { Ok(p) } else { Err(format!("the worker program AZTEK_ML_WORKER names is not there: {}", p.display())) };
    }
    let exe = std::env::current_exe().map_err(|e| format!("the worker program cannot be looked for: {e}"))?;
    match exe.ancestors().skip(1).take(6).map(|d| d.join(PROGRAM)).find(|p| p.is_file()) {
        Some(p) => Ok(p),
        None => Err(format!("the worker program that runs models is missing: {PROGRAM} should be beside Aztek, in {}", exe.parent().map(|p| p.display().to_string()).unwrap_or_default())),
    }
}

/// The end of what a worker wrote to its error output: where an error inside it says what it was.
fn last_words(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("note: run with")).collect();
    let tail = lines[lines.len().saturating_sub(2)..].join("; ");
    let tail: String = tail.chars().rev().take(300).collect::<Vec<_>>().into_iter().rev().collect();
    tail
}

/// Why a worker that ended without a result ended, in words fit to show.
fn why(status: Option<ExitStatus>, words: &str) -> String {
    let said = if words.is_empty() { String::new() } else { format!(": {words}") };
    let Some(status) = status else { return format!("the worker ended and its end could not be read{said}") };
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return match signal {
                9 => {
                    let free = free_memory().map(|b| format!(" ({} is free now)", aztek_ml::estimate::said(b))).unwrap_or_default();
                    format!("the system ended the worker, which it does when the machine runs out of memory{free}{said}")
                }
                6 if words.contains("memory allocation") => format!("the worker ran out of memory{said}"),
                _ => format!("the worker stopped on an error inside it (signal {signal}){said}"),
            };
        }
    }
    match status.code() {
        Some(0) => format!("the worker ended without a result{said}"),
        Some(code) => format!("the worker stopped on an error inside it (code {code}){said}"),
        None => format!("the worker stopped{said}"),
    }
}

/// Starts a worker on a job. From here on `work_of(key)` says how the run is: going with what the worker last said,
/// done with its result, failed with the reason, or cancelled. Returns once the worker has the job; the run goes on
/// by itself.
pub(crate) fn start(key: &str, job: &Job) -> Result<(), String> {
    let program = program()?;
    let line = serde_json::to_string(job).map_err(|e| format!("the run could not be written down: {e}"))?;
    let mut command = Command::new(&program);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    ENV.with(|e| {
        for (n, v) in e.borrow().iter() {
            command.env(n, v);
        }
    });
    #[cfg(windows)]
    {
        // No console window flashes up beside Aztek.
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|e| format!("the worker program could not be started ({}): {e}", program.display()))?;
    let (Some(mut input), Some(output), Some(errors)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("the worker program could not be spoken to".into());
    };
    if let Err(e) = writeln!(input, "{line}").and_then(|_| input.flush()) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("the worker program ended as it started: {e}"));
    }
    set_work(key, Work::Going("starting".into()));
    notes().lock().unwrap().remove(key);
    running().lock().unwrap().insert(key.to_string(), Running { child, input: Some(input), cancelled: false });
    // What the worker writes as errors is kept, the end of it at least: it is the reason when it stops.
    let words = Arc::new(Mutex::new(String::new()));
    let kept = words.clone();
    let listen = std::thread::Builder::new().name("ml-worker-errors".into()).spawn(move || {
        let mut errors = errors;
        let mut buf = [0u8; 4096];
        while let Ok(n) = errors.read(&mut buf) {
            if n == 0 {
                break;
            }
            let mut kept = kept.lock().unwrap();
            kept.push_str(&String::from_utf8_lossy(&buf[..n]));
            if kept.len() > 16384 {
                let cut = kept.len() - 8192;
                let cut = (cut..kept.len()).find(|&i| kept.is_char_boundary(i)).unwrap_or(kept.len());
                kept.drain(..cut);
            }
        }
    });
    let (k, id) = (key.to_string(), job.id.clone());
    let watch = std::thread::Builder::new().name("ml-worker".into()).spawn(move || {
        let mut end: Option<Work> = None;
        for line in BufReader::new(output).lines() {
            let Ok(line) = line else { break };
            // Anything that is not a line about this job means nothing.
            let Ok(said) = serde_json::from_str::<Said>(&line) else { continue };
            if said.id() != id {
                continue;
            }
            match said {
                Said::Going { text, .. } => {
                    // A run cancelled meanwhile stays cancelled.
                    if matches!(work_of(&k), Some(Work::Going(_))) && running().lock().unwrap().get(&k).is_some_and(|r| !r.cancelled) {
                        set_work(&k, Work::Going(text));
                    }
                }
                Said::Done { result, seconds, peak, .. } => {
                    notes().lock().unwrap().insert(k.clone(), (seconds, peak));
                    end = Some(Work::Done(result));
                    break;
                }
                Said::Failed { error, .. } => {
                    end = Some(Work::Failed(error));
                    break;
                }
            }
        }
        // The run is over, however it went: the worker is let go and waited for, so none is left behind.
        let gone = running().lock().unwrap().remove(&k);
        let (status, cancelled) = match gone {
            Some(mut r) => {
                drop(r.input.take());
                if end.is_none() || r.cancelled {
                    let _ = r.child.kill();
                }
                (r.child.wait().ok(), r.cancelled)
            }
            None => (None, false),
        };
        if let Ok(l) = listen {
            let _ = l.join();
        }
        let work = match end {
            _ if cancelled => Work::Cancelled,
            Some(w) => w,
            None => Work::Failed(why(status, &last_words(&words.lock().unwrap()))),
        };
        set_work(&k, work);
    });
    if let Err(e) = watch {
        // Nothing watches the worker: it is ended here, and the run with it.
        if let Some(mut r) = running().lock().unwrap().remove(key) {
            let _ = r.child.kill();
            let _ = r.child.wait();
        }
        set_work(key, Work::Failed(format!("the worker could not be watched: {e}")));
        return Err(format!("the worker could not be watched: {e}"));
    }
    Ok(())
}

/// Ends the worker of a run that is going. The run then reads as cancelled. False when no worker is at work on it.
pub(crate) fn cancel(key: &str) -> bool {
    let mut all = running().lock().unwrap();
    let Some(r) = all.get_mut(key) else { return false };
    r.cancelled = true;
    drop(r.input.take());
    let _ = r.child.kill();
    // Said at once: whoever asks next hears cancelled, not the last thing the worker said.
    set_work(key, Work::Cancelled);
    true
}

/// Waits until the worker of a run that was ended is gone, a few seconds at most. False when it is still there.
pub(crate) fn wait_gone(key: &str) -> bool {
    let start = std::time::Instant::now();
    while is_running(key) {
        if start.elapsed().as_secs() >= 5 {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    true
}

/// Whether a worker is at work on a run.
pub(crate) fn is_running(key: &str) -> bool {
    running().lock().unwrap().contains_key(key)
}
