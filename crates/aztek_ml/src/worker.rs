//! Model work done in a process of its own, so that nothing a run does can end Aztek: not running out of memory, not
//! an error inside the run, not a run that never comes back.
//!
//! The program `aztek-ml-worker` is this module's `serve`. Aztek starts it, writes it jobs and reads what it says.
//! Both ways are lines of JSON: a `Job` a line on the worker's input, a `Said` a line on its output. A line on the
//! output that is not a `Said` means nothing and is passed over. The worker runs one job at a time, in the order
//! they come.
//!
//! The worker lives as long as its input is open. When the input closes while a job runs (Aztek cancelled it by
//! closing or killing, or Aztek itself is gone) the worker ends at once, so none is ever left behind.

use crate::{image_gen, text};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Instant;

/// The worker program's file name on this system.
pub const PROGRAM: &str = if cfg!(windows) { "aztek-ml-worker.exe" } else { "aztek-ml-worker" };

/// One run asked of the worker.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Job {
    /// Whatever the asker knows the run by: it comes back on every line about it.
    pub id: String,
    /// `text` or `image`.
    pub kind: String,
    /// The model's folder.
    pub model: PathBuf,
    pub prompt: String,
    pub seed: u64,
    // For text.
    pub max_tokens: usize,
    pub temperature: f64,
    pub system: String,
    // For pictures.
    pub width: usize,
    pub height: usize,
    pub steps: usize,
    pub guidance: f64,
    pub negative: String,
    /// The picture's file.
    pub output: PathBuf,
}

/// One line from the worker.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Said {
    /// How far a job is, in words fit to show.
    Going { id: String, text: String },
    /// A job's result: the text written, or the picture's file. `seconds` is how long it took and `peak` the most
    /// memory the worker held during it that it could not have given back, in bytes (0 where the system does not
    /// say).
    Done { id: String, result: String, seconds: f64, peak: u64 },
    /// A job that did not work, and why.
    Failed { id: String, error: String },
}

impl Said {
    pub fn id(&self) -> &str {
        match self {
            Said::Going { id, .. } | Said::Done { id, .. } | Said::Failed { id, .. } => id,
        }
    }
}

fn say(said: &Said) {
    let Ok(line) = serde_json::to_string(said) else { return };
    let out = std::io::stdout();
    let mut out = out.lock();
    // Nobody reads any more: whoever asked is gone, and so is the reason to go on.
    if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() {
        std::process::exit(0);
    }
}

/// The memory this process holds now that it cannot give back, in bytes: its own, not the files it reads in place.
/// 0 where the system does not say (it does on Linux).
fn memory_held() -> u64 {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else { return 0 };
    status.lines().find_map(|l| l.strip_prefix("RssAnon:")).and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok()).map_or(0, |kb| kb * 1024)
}

/// When the machine runs out of memory, Linux picks a process to end. This asks it to pick the worker before Aztek or
/// anything else of the user's. A process may always make itself the likelier choice.
fn stand_first_for_ending() {
    let _ = std::fs::write("/proc/self/oom_score_adj", "1000");
}

/// A fault brought on from outside, for the tests that check Aztek outlives every way a worker can go wrong:
/// `AZTEK_ML_WORKER_FAULT` is `panic`, `abort`, `exit`, `hang`, `garbage` or `slow`, and it strikes when a job first
/// says how far it is (`slow` at every such moment). Unset, as it always is outside those tests, nothing happens.
fn fault(first: bool) {
    let Ok(kind) = std::env::var("AZTEK_ML_WORKER_FAULT") else { return };
    match kind.as_str() {
        "slow" => std::thread::sleep(std::time::Duration::from_millis(20)),
        _ if !first => {}
        "panic" => panic!("a fault asked for by AZTEK_ML_WORKER_FAULT"),
        "abort" => {
            eprintln!("memory allocation of 1099511627776 bytes failed");
            std::process::abort();
        }
        "exit" => std::process::exit(3),
        "hang" => loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        },
        "garbage" => {
            let out = std::io::stdout();
            let mut out = out.lock();
            let _ = writeln!(out, "{{\"going\": not json at all");
            let _ = writeln!(out, "a line of plain words");
            let _ = writeln!(out, "{{\"done\":{{\"id\":\"someone else's\",\"result\":\"x\",\"seconds\":0,\"peak\":0}}}}");
            let _ = out.flush();
        }
        _ => {}
    }
}

/// Does one job here and now, saying how far it is through `going`. Returns the text written or the picture's file.
pub fn run(job: &Job, going: &mut dyn FnMut(String)) -> crate::Result<String> {
    match job.kind.as_str() {
        "text" => {
            let settings = text::TextSettings { max_tokens: job.max_tokens.clamp(1, 8192), temperature: job.temperature.max(0.0), seed: job.seed, system: job.system.clone(), ..Default::default() };
            let mut so_far = 0usize;
            text::generate(&job.model, &job.prompt, &settings, &mut |piece| {
                so_far += piece.len();
                going(format!("writing, {so_far} characters"));
                true
            })
        }
        "image" => {
            let settings = image_gen::ImageSettings { width: job.width.max(64), height: job.height.max(64), steps: job.steps.max(1), guidance: job.guidance, seed: job.seed, negative: job.negative.clone() };
            image_gen::can_write(&job.output)?;
            going("loading the model".into());
            let (rgb, w, h) = image_gen::generate(&job.model, &job.prompt, &settings, &mut |i, n| {
                going(format!("step {i} of {n}"));
                true
            })?;
            going("writing the picture".into());
            image_gen::save_whole(&job.output, &rgb, w, h)?;
            Ok(job.output.to_string_lossy().into_owned())
        }
        other => Err(format!("{other}: not a kind of run the worker knows (text, image)")),
    }
}

fn panic_words(payload: Box<dyn std::any::Any + Send>) -> String {
    payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "no more is known".into())
}

/// The worker program: reads jobs from the input until it closes, and says how each goes on the output. Returns the
/// program's exit code.
pub fn serve() -> i32 {
    stand_first_for_ending();
    let busy = Arc::new(AtomicBool::new(false));
    let (send, jobs) = mpsc::channel::<Job>();
    let reading = busy.clone();
    let reader = std::thread::Builder::new().name("jobs".into()).spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<Job>(&line) {
                Ok(job) => {
                    if send.send(job).is_err() {
                        break;
                    }
                }
                Err(e) => say(&Said::Failed { id: String::new(), error: format!("a job that could not be read: {e}") }),
            }
        }
        // The input is closed: whoever asked wants no more. A job half done is given up there and then.
        if reading.load(Ordering::SeqCst) {
            std::process::exit(0);
        }
    });
    if reader.is_err() {
        return 1;
    }
    // The most memory held, looked at many times a second: the system keeps no such mark of its own for it.
    let peak = Arc::new(AtomicU64::new(0));
    let marked = peak.clone();
    let _ = std::thread::Builder::new().name("memory".into()).spawn(move || loop {
        marked.fetch_max(memory_held(), Ordering::Relaxed);
        std::thread::sleep(std::time::Duration::from_millis(25));
    });
    while let Ok(job) = jobs.recv() {
        busy.store(true, Ordering::SeqCst);
        peak.store(0, Ordering::Relaxed);
        let start = Instant::now();
        let id = job.id.clone();
        let mut last: Option<Instant> = None;
        let mut first = true;
        let mut going = |text: String| {
            fault(std::mem::take(&mut first));
            // Often enough to follow, seldom enough to cost nothing.
            if last.is_none_or(|t| t.elapsed().as_millis() >= 100) {
                last = Some(Instant::now());
                say(&Said::Going { id: id.clone(), text });
            }
        };
        // An error inside the run that nothing foresaw ends the job, not the worker.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&job, &mut going)));
        say(&match result {
            Ok(Ok(result)) => Said::Done { id: job.id.clone(), result, seconds: start.elapsed().as_secs_f64(), peak: peak.load(Ordering::Relaxed).max(memory_held()) },
            Ok(Err(error)) => Said::Failed { id: job.id.clone(), error },
            Err(payload) => Said::Failed { id: job.id.clone(), error: format!("an error inside the run ({})", panic_words(payload)) },
        });
        busy.store(false, Ordering::SeqCst);
    }
    0
}
