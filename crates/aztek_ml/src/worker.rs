//! Model work done in a process of its own, so that nothing a run does can end Aztek: not running out of memory, not
//! an error inside the run, not a run that never comes back.
//!
//! The program `aztek-ml-worker` is this module's `serve`. Aztek starts it, writes it jobs and reads what it says.
//! Both ways are lines of JSON: a `Job` a line on the worker's input, a `Said` a line on its output. A line on the
//! output that is not a `Said` means nothing and is passed over. The worker runs one job at a time, in the order
//! they come.
//!
//! The model of the last job that ended well stays loaded: the next job that asks for the same model, with its files
//! unchanged, starts at once and says so (`reused`). A job for another model lets the first go before it loads its
//! own, and so does a job that failed. A text model is kept whole; of a picture model the largest part is kept
//! (`image_gen::ImageModel`).
//!
//! A training (`train`) is a job as any other: it reads the poses Aztek wrote to a file, works the learned deformer's
//! model out (`aztek_mldeform`) and writes it to another file. It keeps nothing loaded, and leaves a model kept from
//! a run before as it is.
//!
//! A download (`fetch`) is a job as any other too: it fetches a model's files into the models folder (`fetch`), says
//! how far it is with the numbers beside the words, and gives back the folder and the amount. It keeps nothing loaded.
//! A download stopped half way, by a cancel or anything else, leaves its `.part` file, and the next picks up there.
//!
//! The worker lives as long as its input is open. When the input closes while a job runs (Aztek cancelled it by
//! closing or killing, or Aztek itself is gone) the worker ends at once, so none is ever left behind.

use crate::fetch::Amount;
use crate::{fetch, image_gen, text};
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
    /// `text`, `image`, `train` or `fetch`.
    pub kind: String,
    /// The model's folder. A training has none.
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
    /// The picture's file, or the file a training writes its model to.
    pub output: PathBuf,
    // For a training (`seed` above is where the network's first weights come from).
    /// The file of poses to learn from, as `aztek_mldeform::SamplesWriter` writes it.
    pub samples: PathBuf,
    pub shapes: usize,
    pub hidden: usize,
    pub epochs: usize,
    // For a download.
    /// What is fetched: a catalog name or publisher/name.
    pub name: String,
    /// The models folder it is fetched into.
    pub models: PathBuf,
}

/// One line from the worker.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Said {
    /// How far a job is, in words fit to show, and for a download in numbers too.
    Going {
        id: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        amount: Option<Amount>,
    },
    /// A job's result: the text written, the picture's file, or for a training or a download a line of JSON
    /// (`trained`, `fetch::fetched`). `seconds` is how long it took and `peak` the most
    /// memory the worker held during it that it could not have given back, in bytes (0 where the system does not
    /// say). `reused`: the model was loaded already, by the job before. `held`: what the worker holds now that the job
    /// is over, the model it keeps loaded for the next one, in bytes (0 where the system does not say).
    Done {
        id: String,
        result: String,
        seconds: f64,
        peak: u64,
        #[serde(default)]
        reused: bool,
        #[serde(default)]
        held: u64,
    },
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

/// A model kept loaded between jobs, and what it was read from.
pub struct Kept {
    stamp: String,
    model: Model,
}

enum Model {
    Text(Box<text::TextModel>),
    Image(Box<image_gen::ImageModel>),
}

/// What a kept model is known by: its kind, its folder, and the size and time of each file it was read from. A model
/// fetched again or changed on disk is another model, and is read again.
fn stamp(job: &Job) -> String {
    let files: Vec<PathBuf> = match job.kind.as_str() {
        "text" => ["config.json", "tokenizer.json", "model.safetensors"].iter().map(|f| job.model.join(f)).collect(),
        _ => image_gen::part_weights(&job.model, "unet").into_iter().collect(),
    };
    let mut stamp = format!("{}|{}", job.kind, job.model.display());
    for f in files {
        let (size, time) = std::fs::metadata(&f).map(|m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos()))).unwrap_or((0, 0));
        stamp.push_str(&format!("|{size}:{time}"));
    }
    stamp
}

/// What a training gives back as its result, a line of JSON: the model's file, how far off the model is on the poses
/// it learned from (root mean square, in the scene's units), the poses read and the shapes kept.
pub fn trained(file: &std::path::Path, error: f64, poses: usize, shapes: usize) -> String {
    serde_json::json!({"file": file.to_string_lossy(), "error": error, "poses": poses, "shapes": shapes}).to_string()
}

/// Trains a learned deformer's model from a file of poses and writes it to the job's output.
fn train(job: &Job, going: &mut dyn FnMut(String)) -> crate::Result<String> {
    // Said first of all, so that whoever asked knows the job has arrived.
    going("reading the poses".into());
    let samples = aztek_mldeform::read_samples(&job.samples)?;
    let settings = aztek_mldeform::TrainSettings { shapes: job.shapes.clamp(1, 256), hidden: job.hidden.clamp(1, 1024), epochs: job.epochs.clamp(1, 100_000), seed: job.seed };
    let poses = samples.inputs.len();
    let (model, error) = aztek_mldeform::train_going(&samples.inputs, &samples.deltas, samples.joints, &settings, going)?;
    going("writing the model".into());
    model.save(&job.output).map_err(|e| format!("{}: {e}", job.output.display()))?;
    Ok(trained(&job.output, error, poses, model.shapes.len()))
}

/// Does one job here and now with nothing kept before or after, saying how far it is through `going`. Returns the
/// text written or the picture's file.
pub fn run(job: &Job, going: &mut dyn FnMut(String)) -> crate::Result<String> {
    run_kept(job, &mut None, going).map(|(result, _)| result)
}

/// Does one job with the model `kept` holds when it is the job's model, and leaves the job's model in `kept` when
/// the job ended well; a job that failed leaves nothing there. Returns the text written or the picture's file, and
/// whether the model was loaded already.
pub fn run_kept(job: &Job, kept: &mut Option<Kept>, going: &mut dyn FnMut(String)) -> crate::Result<(String, bool)> {
    if job.kind == "train" {
        // No model is loaded for it, and one kept stays as it is.
        return train(job, going).map(|result| (result, false));
    }
    if job.kind == "fetch" {
        // Nothing is loaded for it either. The numbers of how far it is are left out here: `serve` sends them.
        return fetch::fetch_model(&job.models, &job.name, &mut |text, _| going(text)).map(|(folder, amount)| (fetch::fetched(&folder, amount), false));
    }
    if !matches!(job.kind.as_str(), "text" | "image") {
        return Err(format!("{}: not a kind of run the worker knows (text, image, train, fetch)", job.kind));
    }
    if job.kind == "image" {
        image_gen::can_write(&job.output)?;
    }
    let stamp = stamp(job);
    // Taken out for the length of the job: whatever stops the job, an error inside it included, nothing half used
    // is left to be used again.
    let mut have = kept.take().filter(|k| k.stamp == stamp);
    let reused = have.is_some();
    // Said first of all, so that whoever asked knows the job has arrived.
    going(if reused { "the model is loaded already" } else { "loading the model" }.into());
    if have.is_none() {
        // Another model's memory was given back above, before this one's is taken.
        let model = match job.kind.as_str() {
            "text" => Model::Text(Box::new(text::TextModel::load(&job.model)?)),
            _ => Model::Image(Box::new(image_gen::ImageModel::load(&job.model)?)),
        };
        have = Some(Kept { stamp, model });
    }
    let mut have = have.expect("loaded just now or before");
    let result = match &mut have.model {
        Model::Text(model) => {
            let settings = text::TextSettings { max_tokens: job.max_tokens.clamp(1, 8192), temperature: job.temperature.max(0.0), seed: job.seed, system: job.system.clone(), ..Default::default() };
            let mut so_far = 0usize;
            model.generate(&job.prompt, &settings, &mut |piece| {
                so_far += piece.len();
                going(format!("writing, {so_far} characters"));
                true
            })?
        }
        Model::Image(model) => {
            let settings = image_gen::ImageSettings { width: job.width.max(64), height: job.height.max(64), steps: job.steps.max(1), guidance: job.guidance, seed: job.seed, negative: job.negative.clone() };
            let (rgb, w, h) = model.generate(&job.prompt, &settings, &mut |i, n| {
                going(format!("step {i} of {n}"));
                true
            })?;
            going("writing the picture".into());
            image_gen::save_whole(&job.output, &rgb, w, h)?;
            job.output.to_string_lossy().into_owned()
        }
    };
    *kept = Some(have);
    Ok((result, reused))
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
    let mut kept: Option<Kept> = None;
    while let Ok(job) = jobs.recv() {
        busy.store(true, Ordering::SeqCst);
        peak.store(0, Ordering::Relaxed);
        let start = Instant::now();
        let id = job.id.clone();
        let mut last: Option<Instant> = None;
        let mut first = true;
        // An error inside the run that nothing foresaw ends the job, not the worker.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if job.kind == "fetch" {
                // A download says how far it is about every tenth of a second already, and each line carries the
                // numbers, so none is held back: the last before the end is the one that counts.
                let mut going = |text: String, amount: Amount| {
                    fault(std::mem::take(&mut first));
                    say(&Said::Going { id: id.clone(), text, amount: Some(amount) });
                };
                return fetch::fetch_model(&job.models, &job.name, &mut going).map(|(folder, amount)| (fetch::fetched(&folder, amount), false));
            }
            let mut going = |text: String| {
                fault(std::mem::take(&mut first));
                // Often enough to follow, seldom enough to cost nothing.
                if last.is_none_or(|t| t.elapsed().as_millis() >= 100) {
                    last = Some(Instant::now());
                    say(&Said::Going { id: id.clone(), text, amount: None });
                }
            };
            run_kept(&job, &mut kept, &mut going)
        }));
        // What the job worked in goes back to the system before the worker says what it holds and waits for the next.
        crate::give_back();
        say(&match result {
            Ok(Ok((result, reused))) => Said::Done { id: job.id.clone(), result, seconds: start.elapsed().as_secs_f64(), peak: peak.load(Ordering::Relaxed).max(memory_held()), reused, held: memory_held() },
            Ok(Err(error)) => Said::Failed { id: job.id.clone(), error },
            Err(payload) => Said::Failed { id: job.id.clone(), error: format!("an error inside the run ({})", panic_words(payload)) },
        });
        busy.store(false, Ordering::SeqCst);
    }
    0
}
