//! The worker processes that do model runs for Aztek: started here, fed a job, watched, and ended.
//!
//! A run is never done in Aztek's own process. Whatever happens to a worker (it runs out of memory and the system
//! ends it, it stops on an error, it never answers and is cancelled) is a failed or cancelled run and nothing more:
//! Aztek goes on, and the scene is as it was. `aztek_ml::worker` is the other side and says what the two write to
//! each other.
//!
//! A worker whose run ended well is kept, idle, with its model loaded: the next run of the same model goes to it and
//! starts at once. One worker is kept, the one of the last run that ended well. It is ended when its memory is
//! wanted (a run of another model starts, the machine's free memory falls under a mark, `mlRun -unload`), when its
//! run is cancelled or fails, and when Aztek closes, since its input closes with Aztek. A kept worker that is gone
//! when the next run comes (the system may end it at any time) is no error: the run starts a worker of its own.
//!
//! A training (`ml_train.rs`) has a worker of its own from start to end: it is given to no kept worker, ends none,
//! and is not kept when it is done, since it holds no model. A download (`modelFetch`, `ml.rs`) is the same: a worker
//! of its own, which says how far it is in numbers as well as words, and gives the folder and the amount at the end.

use crate::ml::{set_work, work_of, Work};
use aztek_ml::worker::{Job, Said, PROGRAM};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The kind of job that trains a model instead of running one.
const TRAIN: &str = "train";
/// The kind of job that downloads a model.
pub(crate) const FETCH: &str = "fetch";

/// Whether a kind of job has a worker of its own from start to end: one that holds no model, is given to no kept
/// worker, ends none and is not kept.
fn own(kind: &str) -> bool {
    kind == TRAIN || kind == FETCH
}

/// What a worker is started with: the same model run with another of these is another worker's work.
#[derive(Clone, PartialEq)]
struct Made {
    program: PathBuf,
    env: Vec<(String, String)>,
}

/// The run a worker is at work on.
#[derive(Clone)]
struct RunOf {
    key: String,
    /// The job's id: the worker's lines about it carry it.
    id: String,
    /// The job as it was written to the worker, should it have to be given to another.
    line: String,
    /// It was given to a worker kept from an earlier run, which has said nothing about it yet. A kept worker can be
    /// gone before it hears of its next job; the job then goes to a new one.
    unheard: bool,
}

/// A worker: at work on one run, or idle and kept for the model it holds.
struct Worker {
    /// Taken out when the worker has ended and is waited for.
    child: Option<Child>,
    pid: u32,
    /// Held open for as long as the worker is wanted: it ends when this closes.
    input: Option<ChildStdin>,
    made: Made,
    /// The kind and folder of the model it was last given.
    kind: String,
    model: PathBuf,
    run: Option<RunOf>,
    cancelled: bool,
    /// On its way out: not to be given anything more.
    leaving: bool,
    /// What it holds while idle, in bytes, as it said at the end of its last run.
    held: u64,
}

impl Worker {
    fn idle(&self) -> bool {
        self.run.is_none() && !self.leaving
    }
    /// Lets the worker go: its input closes and it is ended. Whoever reads its output sees it end and waits for it.
    fn end(&mut self) {
        self.leaving = true;
        drop(self.input.take());
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
        }
    }
}

fn workers() -> &'static Mutex<BTreeMap<u64, Worker>> {
    static W: OnceLock<Mutex<BTreeMap<u64, Worker>>> = OnceLock::new();
    W.get_or_init(Default::default)
}

/// Counts up whenever the kept workers change, so that whoever shows them knows to look again.
static CHANGES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn changes() -> u64 {
    CHANGES.load(Ordering::Relaxed)
}

/// What happened to a kept worker with nobody asking, as lines for the script history.
fn events() -> &'static Mutex<Vec<String>> {
    static E: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    E.get_or_init(Default::default)
}

pub(crate) fn take_events() -> Vec<String> {
    std::mem::take(&mut *events().lock().unwrap())
}

/// A model kept loaded by an idle worker.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub kind: String,
    pub model: PathBuf,
    /// What the worker holds, in bytes (0 where the system does not say).
    pub held: u64,
    pub pid: u32,
}

/// The models kept loaded: one at most, but for the moment between a run ending and the worker before it going.
pub fn kept() -> Vec<Kept> {
    workers().lock().unwrap().values().filter(|w| w.idle()).map(|w| Kept { kind: w.kind.clone(), model: w.model.clone(), held: w.held, pid: w.pid }).collect()
}

/// Ends the workers that are idle with a model loaded and gives their memory back. Returns how many there were.
pub fn unload() -> usize {
    let mut all = workers().lock().unwrap();
    let mut count = 0;
    for w in all.values_mut().filter(|w| w.idle()) {
        w.end();
        count += 1;
    }
    if count > 0 {
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
    count
}

/// The memory a run would get back from the idle workers: the one that holds its model already has what the run
/// needs of it, and any other is ended as the run starts.
pub(crate) fn would_free() -> u64 {
    workers().lock().unwrap().values().filter(|w| w.idle()).map(|w| w.held).sum()
}

/// The free memory under which a kept worker is let go, and how often it is looked at. `None`: an eighth of the
/// machine's memory, no less than 512 MB and no more than 2 GB.
fn low_mark() -> &'static Mutex<(Option<u64>, Duration)> {
    static L: OnceLock<Mutex<(Option<u64>, Duration)>> = OnceLock::new();
    L.get_or_init(|| Mutex::new((None, Duration::from_secs(2))))
}

/// Sets the free memory under which a kept worker is let go and how often it is looked at; `None` is the usual
/// mark. For the tests, which cannot fill a machine's memory.
pub fn keep_while_free(mark: Option<u64>, every: Duration) {
    *low_mark().lock().unwrap() = (mark, every.max(Duration::from_millis(10)));
}

/// What the system says is free, whatever a test told its own thread.
fn free_now() -> Option<u64> {
    let mut s = sysinfo::System::new();
    s.refresh_memory();
    let mut free = s.available_memory();
    if let Some(inside) = container_free() {
        free = free.min(inside);
    }
    Some(free).filter(|&b| b > 0)
}

/// Starts, once, the watch that lets kept workers go when the machine's memory is wanted elsewhere.
fn watch_memory() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = std::thread::Builder::new().name("ml-worker-memory".into()).spawn(|| loop {
            let every = low_mark().lock().unwrap().1;
            std::thread::sleep(every);
            let mark = low_mark().lock().unwrap().0;
            if !workers().lock().unwrap().values().any(|w| w.idle()) {
                continue;
            }
            let mark = mark.unwrap_or_else(|| {
                let mut s = sysinfo::System::new();
                s.refresh_memory();
                (s.total_memory() / 8).clamp(512 << 20, 2 << 30)
            });
            let Some(free) = free_now().filter(|&free| free < mark) else { continue };
            let mut all = workers().lock().unwrap();
            for w in all.values_mut().filter(|w| w.idle()) {
                let held = if w.held > 0 { format!(", which held {}", aztek_ml::estimate::said(w.held)) } else { String::new() };
                events().lock().unwrap().push(format!("// mlRun: the model kept loaded ({}){held} was let go: {} of memory was free //", w.model.display(), aztek_ml::estimate::said(free)));
                w.end();
                CHANGES.fetch_add(1, Ordering::Relaxed);
            }
        });
    });
}

/// What is known of a run that ended well, beside its result: how long it took, the most memory its worker held, and
/// whether the model was loaded already.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Note {
    pub seconds: f64,
    pub peak: u64,
    pub reused: bool,
}

fn notes() -> &'static Mutex<BTreeMap<String, Note>> {
    static N: OnceLock<Mutex<BTreeMap<String, Note>>> = OnceLock::new();
    N.get_or_init(Default::default)
}

pub(crate) fn take_note(key: &str) -> Option<Note> {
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
    free_now()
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
    workers().lock().unwrap().values().filter(|w| w.run.as_ref().is_some_and(|r| r.key.starts_with(prefix))).map(|w| w.pid).collect()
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

/// Writing to a worker that has ended must be an error to read, not the end of Aztek: on Unix a write to a closed
/// pipe sends the writer a signal that ends it unless the signal is set aside. A Rust program sets it aside as it
/// starts; Aztek's own program is not one. Done once, and only where nobody has set a handler of their own.
fn writes_fail_quietly() {
    #[cfg(unix)]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe {
            let mut now: libc::sigaction = std::mem::zeroed();
            if libc::sigaction(libc::SIGPIPE, std::ptr::null(), &mut now) == 0 && now.sa_sigaction == libc::SIG_DFL {
                libc::signal(libc::SIGPIPE, libc::SIG_IGN);
            }
        });
    }
}

fn env_now() -> Vec<(String, String)> {
    ENV.with(|e| e.borrow().clone())
}

/// Starts a new worker with a run as its first job, and the threads that listen to it for as long as it lives.
fn spawn(made: &Made, kind: &str, model: &std::path::Path, run: RunOf) -> Result<(), String> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut command = Command::new(&made.program);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for (n, v) in &made.env {
        command.env(n, v);
    }
    #[cfg(windows)]
    {
        // No console window flashes up beside Aztek.
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|e| format!("the worker program could not be started ({}): {e}", made.program.display()))?;
    let (Some(mut input), Some(output), Some(errors)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("the worker program could not be spoken to".into());
    };
    if let Err(e) = writeln!(input, "{}", run.line).and_then(|_| input.flush()) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("the worker program ended as it started: {e}"));
    }
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let key = run.key.clone();
    let pid = child.id();
    workers().lock().unwrap().insert(serial, Worker { child: Some(child), pid, input: Some(input), made: made.clone(), kind: kind.to_string(), model: model.to_path_buf(), run: Some(run), cancelled: false, leaving: false, held: 0 });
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
    let watch = std::thread::Builder::new().name("ml-worker".into()).spawn(move || {
        for line in BufReader::new(output).lines() {
            let Ok(line) = line else { break };
            // Anything that is not a line about the job in hand means nothing.
            let Ok(said) = serde_json::from_str::<Said>(&line) else { continue };
            let mut all = workers().lock().unwrap();
            let Some(w) = all.get_mut(&serial) else { break };
            // A run cancelled meanwhile stays cancelled: its worker is being ended, and that is waited for below.
            if w.cancelled || w.leaving {
                continue;
            }
            let Some(run) = w.run.as_mut().filter(|r| r.id == said.id()) else { continue };
            run.unheard = false;
            let key = run.key.clone();
            match said {
                Said::Going { text, amount, .. } => {
                    if matches!(work_of(&key), Some(Work::Going(_))) {
                        if let Some(amount) = amount {
                            crate::ml::note_amount(&key, amount);
                        }
                        set_work(&key, Work::Going(text));
                    }
                }
                Said::Done { result, seconds, peak, reused, held, .. } => {
                    notes().lock().unwrap().insert(key.clone(), Note { seconds, peak, reused });
                    let result = match (w.kind == FETCH).then(|| aztek_ml::fetch::read_fetched(&result)).flatten() {
                        // A download's end carries the last amount beside the folder: the folder is what it gives.
                        Some((folder, amount)) => {
                            crate::ml::note_amount(&key, amount);
                            folder.to_string_lossy().into_owned()
                        }
                        None => result,
                    };
                    set_work(&key, Work::Done(result));
                    if own(&w.kind) {
                        // A training's or a download's worker holds nothing worth keeping, and a model kept by
                        // another stays.
                        w.run = None;
                        w.end();
                        continue;
                    }
                    // The worker stays, idle, with its model loaded; any kept before it goes: one is kept.
                    w.run = None;
                    w.held = held;
                    for (_, other) in all.iter_mut().filter(|(n, w)| **n != serial && w.idle()) {
                        other.end();
                    }
                    CHANGES.fetch_add(1, Ordering::Relaxed);
                    drop(all);
                    watch_memory();
                }
                Said::Failed { error, .. } => {
                    // A run that failed leaves a worker nobody should build on: it goes, and the next run starts
                    // clean.
                    set_work(&key, Work::Failed(error));
                    w.run = None;
                    w.end();
                }
            }
        }
        // The worker's output has closed: it has ended or is ending, however that came about. It is waited for, so
        // none is left behind, and a run it was at work on ends with it.
        let child = workers().lock().unwrap().get_mut(&serial).and_then(|w| {
            drop(w.input.take());
            w.child.take()
        });
        let status = child.and_then(|mut child| {
            let _ = child.kill();
            child.wait().ok()
        });
        if let Ok(l) = listen {
            let _ = l.join();
        }
        let mut all = workers().lock().unwrap();
        let Some(w) = all.remove(&serial) else { return };
        CHANGES.fetch_add(1, Ordering::Relaxed);
        let Some(run) = w.run else { return };
        if w.cancelled {
            set_work(&run.key, Work::Cancelled);
        } else if run.unheard {
            // A kept worker that was gone before it heard of this run: the run goes to a new one.
            drop(all);
            let (key, again) = (run.key.clone(), RunOf { unheard: false, ..run });
            if let Err(e) = spawn(&w.made, &w.kind, &w.model, again) {
                set_work(&key, Work::Failed(e));
            }
        } else {
            set_work(&run.key, Work::Failed(why(status, &last_words(&words.lock().unwrap()))));
        }
    });
    if let Err(e) = watch {
        // Nothing watches the worker: it is ended here, and the run with it.
        if let Some(mut w) = workers().lock().unwrap().remove(&serial) {
            w.end();
            if let Some(mut child) = w.child.take() {
                let _ = child.wait();
            }
        }
        set_work(&key, Work::Failed(format!("the worker could not be watched: {e}")));
        return Err(format!("the worker could not be watched: {e}"));
    }
    Ok(())
}

/// Hands a job to a worker. From here on `work_of(key)` says how the run is: going with what the worker last said,
/// done with its result, failed with the reason, or cancelled. Returns once a worker has the job; the run goes on by
/// itself. The worker kept from the last run takes it when it holds the job's model; a worker kept with another
/// model is ended first, so that its memory is free for this run.
pub(crate) fn start(key: &str, job: &Job) -> Result<(), String> {
    writes_fail_quietly();
    let made = Made { program: program()?, env: env_now() };
    let line = serde_json::to_string(job).map_err(|e| format!("the run could not be written down: {e}"))?;
    let run = RunOf { key: key.to_string(), id: job.id.clone(), line, unheard: false };
    notes().lock().unwrap().remove(key);
    if !own(&job.kind) {
        let mut all = workers().lock().unwrap();
        let mut given = false;
        for w in all.values_mut().filter(|w| w.idle()) {
            let same = !given && w.made == made && w.kind == job.kind && w.model == job.model;
            if same && w.input.as_mut().is_some_and(|input| writeln!(input, "{}", run.line).and_then(|_| input.flush()).is_ok()) {
                set_work(key, Work::Going("starting".into()));
                w.run = Some(RunOf { unheard: true, ..run.clone() });
                given = true;
            } else {
                // Another model's worker, or one that has ended meanwhile.
                w.end();
            }
            CHANGES.fetch_add(1, Ordering::Relaxed);
        }
        if given {
            return Ok(());
        }
    }
    // Said before the worker is there, so that its first line finds the run going.
    set_work(key, Work::Going("starting".into()));
    spawn(&made, &job.kind, &job.model, run)
}

/// Ends the worker of a run that is going. The run then reads as cancelled. False when no worker is at work on it.
pub(crate) fn cancel(key: &str) -> bool {
    let mut all = workers().lock().unwrap();
    let Some(w) = all.values_mut().find(|w| w.run.as_ref().is_some_and(|r| r.key == key)) else { return false };
    w.cancelled = true;
    w.end();
    // Said at once: whoever asks next hears cancelled, not the last thing the worker said.
    set_work(key, Work::Cancelled);
    true
}

/// Waits until the worker of a run that was ended is gone, a few seconds at most. False when it is still there.
pub(crate) fn wait_gone(key: &str) -> bool {
    let start = Instant::now();
    while is_running(key) {
        if start.elapsed().as_secs() >= 5 {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

/// Whether a worker is at work on a run.
pub(crate) fn is_running(key: &str) -> bool {
    workers().lock().unwrap().values().any(|w| w.run.as_ref().is_some_and(|r| r.key == key))
}
