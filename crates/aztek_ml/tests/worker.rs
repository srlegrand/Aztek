//! The worker program by itself: jobs in, lines out, and how it ends. A very small model written here stands in for
//! a real one.

use aztek_ml::worker::{self, Job, Said};
use aztek_ml::{estimate, image_gen, inspect, tiny};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek-ml-worker-own-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn job(id: &str, model: &std::path::Path, tokens: usize) -> Job {
    Job { id: id.into(), kind: "text".into(), model: model.into(), prompt: "a wall of red bricks".into(), seed: 1, max_tokens: tokens, ..Default::default() }
}

struct Worker {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}

fn start(fault: &str) -> Worker {
    let mut c = Command::new(env!("CARGO_BIN_EXE_aztek-ml-worker"));
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    if !fault.is_empty() {
        c.env("AZTEK_ML_WORKER_FAULT", fault);
    }
    let mut child = c.spawn().unwrap();
    let (input, output) = (child.stdin.take(), BufReader::new(child.stdout.take().unwrap()));
    Worker { child, input, output }
}

impl Worker {
    fn send(&mut self, line: &str) {
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{line}").unwrap();
        input.flush().unwrap();
    }
    fn ask(&mut self, job: &Job) {
        self.send(&serde_json::to_string(job).unwrap());
    }
    /// The next line that is a `Said`; `None` when the worker's output has closed.
    fn hear(&mut self) -> Option<Said> {
        loop {
            let mut line = String::new();
            if self.output.read_line(&mut line).unwrap() == 0 {
                return None;
            }
            if let Ok(said) = serde_json::from_str::<Said>(&line) {
                return Some(said);
            }
        }
    }
    /// The end of a job: its last line, and how many lines said how far it was.
    fn end(&mut self, id: &str) -> (Said, usize) {
        let mut going = 0;
        loop {
            match self.hear().expect("the worker ended before the job did") {
                Said::Going { id: i, .. } if i == id => going += 1,
                Said::Going { .. } => {}
                said => return (said, going),
            }
        }
    }
    fn ended_within(&mut self, time: Duration) -> Option<std::process::ExitStatus> {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            if start.elapsed() > time {
                let _ = self.child.kill();
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn the_small_model_is_a_text_model_that_runs() {
    let d = dir("tiny");
    tiny::write_text_model(&d, 7).unwrap();
    let info = inspect::inspect(&d).unwrap();
    assert_eq!((info.kind.as_str(), info.architecture.as_str(), info.runnable), ("text", "llama", true));
    let mut said = Vec::new();
    let a = worker::run(&job("a", &d, 16), &mut |t| said.push(t)).unwrap();
    assert_eq!(a.split_whitespace().count(), 16, "{a}");
    assert!(a.split_whitespace().all(|w| tiny::WORDS.contains(&w)), "{a}");
    assert!(said.last().is_some_and(|t| t.starts_with("writing, ")), "{said:?}");
    // A prompt longer than the model holds is said in words, and an answer stops where the model's room ends.
    let long = worker::run(&Job { prompt: "wall ".repeat(20000), ..job("a", &d, 16) }, &mut |_| {}).unwrap_err();
    assert!(long.contains("the prompt is 20000 pieces of text long and the model holds 8256 at most"), "{long}");
    let full = worker::run(&Job { prompt: "wall ".repeat(8250), ..job("a", &d, 16) }, &mut |_| {}).unwrap();
    assert_eq!(full.split_whitespace().count(), 6, "{full}");
    // Words it does not know, and no words at all.
    assert!(worker::run(&Job { prompt: "zzz \u{0} \u{1F600}".into(), ..job("a", &d, 4) }, &mut |_| {}).is_ok());
    // The same seed, the same model, the same words; another seed, another model.
    assert_eq!(worker::run(&job("a", &d, 16), &mut |_| {}).unwrap(), a);
    let other = dir("tiny-other");
    tiny::write_text_model(&other, 8).unwrap();
    assert_ne!(std::fs::read(other.join("model.safetensors")).unwrap(), std::fs::read(d.join("model.safetensors")).unwrap());
}

#[test]
fn a_worker_does_its_jobs_in_order_and_ends_when_its_input_closes() {
    let d = dir("order");
    tiny::write_text_model(&d, 7).unwrap();
    let want = worker::run(&job("x", &d, 12), &mut |_| {}).unwrap();
    let mut w = start("");
    w.ask(&job("one", &d, 12));
    w.ask(&job("two", &d, 5));
    let (one, going) = w.end("one");
    assert!(going >= 1);
    match one {
        Said::Done { id, result, seconds, peak, reused, held } => {
            assert_eq!((id.as_str(), result.as_str()), ("one", want.as_str()));
            assert!(seconds >= 0.0);
            assert!(peak > 0 || !cfg!(target_os = "linux"), "Linux says how much memory it held");
            assert!(!reused, "the first job loads its model");
            assert!(held > 0 || !cfg!(target_os = "linux"), "and says what it holds afterwards");
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(w.end("two").0, Said::Done { ref id, ref result, .. } if id == "two" && result.split_whitespace().count() == 5));
    drop(w.input.take());
    assert_eq!(w.ended_within(Duration::from_secs(10)).and_then(|s| s.code()), Some(0));
}

/// The end of a job that ended well: its answer, and whether its model was loaded already.
fn done(w: &mut Worker, id: &str) -> (String, bool) {
    match w.end(id).0 {
        Said::Done { result, reused, .. } => (result, reused),
        other => panic!("{id}: {other:?}"),
    }
}

#[test]
fn a_worker_keeps_its_model_loaded_for_the_next_job() {
    let d = dir("kept");
    let other = dir("kept-other");
    tiny::write_text_model(&d, 7).unwrap();
    tiny::write_text_model(&other, 8).unwrap();
    let fresh = worker::run(&job("x", &d, 24), &mut |_| {}).unwrap();
    let fresh_other = worker::run(&job("x", &other, 24), &mut |_| {}).unwrap();
    assert_ne!(fresh, fresh_other);
    let mut w = start("");
    w.ask(&job("first", &d, 24));
    assert_eq!(done(&mut w, "first"), (fresh.clone(), false));
    // The same model again: not loaded again, and the answer is the one a model just loaded gives. What the model
    // read for the first job is forgotten: a shorter and a longer job, and another prompt between them.
    w.ask(&job("second", &d, 24));
    assert_eq!(done(&mut w, "second"), (fresh.clone(), true));
    w.ask(&Job { prompt: "the sky is blue".into(), ..job("between", &d, 9) });
    let (between, reused) = done(&mut w, "between");
    assert!(reused);
    assert_eq!(between, worker::run(&Job { prompt: "the sky is blue".into(), ..job("x", &d, 9) }, &mut |_| {}).unwrap());
    w.ask(&job("third", &d, 24));
    assert_eq!(done(&mut w, "third"), (fresh.clone(), true));
    // Another model: the first is let go, so one model is held and not two.
    w.ask(&job("other", &other, 24));
    assert_eq!(done(&mut w, "other"), (fresh_other.clone(), false));
    w.ask(&job("back", &d, 24));
    assert_eq!(done(&mut w, "back"), (fresh.clone(), false));
    // A job that fails leaves nothing loaded: the next one starts clean.
    w.ask(&Job { prompt: String::new(), ..job("empty", &d, 4) });
    assert!(matches!(w.end("empty").0, Said::Failed { .. }));
    w.ask(&job("after", &d, 24));
    assert_eq!(done(&mut w, "after"), (fresh.clone(), false));
    // The model's files changed under the same name: it is another model, and is read again.
    std::thread::sleep(Duration::from_millis(20));
    tiny::write_text_model(&d, 8).unwrap();
    w.ask(&job("changed", &d, 24));
    assert_eq!(done(&mut w, "changed"), (fresh_other, false));
    // The files gone: an error that says so, not the model that was there.
    std::fs::remove_file(d.join("model.safetensors")).unwrap();
    w.ask(&job("gone", &d, 24));
    assert!(matches!(w.end("gone").0, Said::Failed { .. }));
    drop(w.input.take());
    assert_eq!(w.ended_within(Duration::from_secs(10)).and_then(|s| s.code()), Some(0), "idle with a model loaded, it ends when its input closes");
}

#[test]
fn an_error_inside_a_job_leaves_no_model_half_used() {
    let d = dir("kept-panic");
    tiny::write_text_model(&d, 7).unwrap();
    let mut kept = None;
    let (first, reused) = worker::run_kept(&job("a", &d, 12), &mut kept, &mut |_| {}).unwrap();
    assert!(!reused && kept.is_some());
    // The job stops on an error half way, as the worker's own loop catches it.
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut count = 0;
        worker::run_kept(&job("b", &d, 12), &mut kept, &mut |_| {
            count += 1;
            if count == 4 {
                panic!("half way");
            }
        })
    }));
    assert!(stopped.is_err());
    assert!(kept.is_none(), "the model that was in use is not kept");
    let (again, reused) = worker::run_kept(&job("c", &d, 12), &mut kept, &mut |_| {}).unwrap();
    assert_eq!((again, reused), (first, false));
    // A kind the worker does not know leaves what is kept alone.
    assert!(worker::run_kept(&Job { kind: "song".into(), ..job("d", &d, 4) }, &mut kept, &mut |_| {}).is_err());
    assert!(kept.is_some());
}

#[test]
fn what_cannot_be_done_is_said_and_the_worker_goes_on() {
    let d = dir("refused");
    tiny::write_text_model(&d, 7).unwrap();
    let mut w = start("");
    w.send("this is not a job");
    assert!(matches!(w.hear(), Some(Said::Failed { ref id, ref error }) if id.is_empty() && error.starts_with("a job that could not be read")));
    w.ask(&job("gone", &d.join("not-there"), 4));
    assert!(matches!(w.end("gone").0, Said::Failed { ref id, ref error } if id == "gone" && error.contains("config.json")));
    w.ask(&Job { kind: "song".into(), ..job("song", &d, 4) });
    assert!(matches!(w.end("song").0, Said::Failed { ref error, .. } if error.starts_with("song: not a kind of run")));
    w.ask(&Job { prompt: String::new(), ..job("empty", &d, 4) });
    assert!(matches!(w.end("empty").0, Said::Failed { ref error, .. } if error.contains("the prompt is empty")));
    // A picture that could not be written is refused before any of the work, not after it.
    std::fs::write(d.join("a-file"), b"x").unwrap();
    w.ask(&Job { kind: "image".into(), output: d.join("a-file/out.png"), ..job("nowhere", &d, 4) });
    assert!(matches!(w.end("nowhere").0, Said::Failed { ref error, .. } if error.contains("the folder cannot be made")), "a folder under a file");
    w.ask(&Job { kind: "image".into(), output: d.join("out.exr"), ..job("format", &d, 4) });
    assert!(matches!(w.end("format").0, Said::Failed { ref error, .. } if error.contains("a picture is written as .png or .jpg")));
    w.ask(&Job { kind: "image".into(), output: d.clone(), ..job("folder", &d, 4) });
    assert!(matches!(w.end("folder").0, Said::Failed { .. }), "a folder named as the file");
    w.ask(&Job { kind: "image".into(), ..job("unnamed", &d, 4) });
    assert!(matches!(w.end("unnamed").0, Said::Failed { ref error, .. } if error.contains("not a file name")));
    // A picture asked of a folder that holds no picture model.
    w.ask(&Job { kind: "image".into(), output: d.join("out.png"), ..job("picture", &d, 4) });
    assert!(matches!(w.end("picture").0, Said::Failed { ref error, .. } if error.contains("not a Stable Diffusion 1.x model")));
    assert!(!d.join("out.png").exists());
    assert!(std::fs::read_dir(&d).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().starts_with(".part-")), "no probe file left");
    // And after all that, a job that can be done is done.
    w.ask(&job("fine", &d, 4));
    assert!(matches!(w.end("fine").0, Said::Done { .. }));
}

#[test]
fn an_error_inside_a_job_ends_the_job_and_not_the_worker() {
    let d = dir("panic");
    tiny::write_text_model(&d, 7).unwrap();
    let mut w = start("panic");
    w.ask(&job("one", &d, 8));
    assert!(matches!(w.end("one").0, Said::Failed { ref error, .. } if error == "an error inside the run (a fault asked for by AZTEK_ML_WORKER_FAULT)"));
    w.ask(&job("two", &d, 8));
    assert!(matches!(w.end("two").0, Said::Failed { .. }), "the fault strikes each job, and each is answered");
    drop(w.input.take());
    assert_eq!(w.ended_within(Duration::from_secs(10)).and_then(|s| s.code()), Some(0));
}

#[test]
fn a_worker_whose_input_closes_half_way_ends_at_once() {
    let d = dir("closed");
    tiny::write_text_model(&d, 7).unwrap();
    for fault in ["slow", "hang"] {
        let mut w = start(fault);
        w.ask(&job("long", &d, 8000));
        if fault == "slow" {
            assert!(matches!(w.hear(), Some(Said::Going { .. })));
        } else {
            std::thread::sleep(Duration::from_millis(300));
        }
        // Whoever asked is gone: the pipe closes, as it does when Aztek ends for any reason.
        drop(w.input.take());
        assert!(w.ended_within(Duration::from_secs(10)).is_some(), "{fault}: the worker stayed behind");
    }
}

#[test]
fn a_picture_is_whole_or_not_there() {
    let d = dir("picture");
    let file = d.join("deep/er/out.png");
    image_gen::save_whole(&file, &[255u8; 4 * 4 * 3], 4, 4).unwrap();
    assert_eq!(&std::fs::read(&file).unwrap()[1..4], b"PNG");
    assert_eq!(std::fs::read_dir(file.parent().unwrap()).unwrap().count(), 1, "nothing left beside it");
    // Bytes that are not the picture's size, a name with an ending no format has, a folder that is a file.
    assert!(image_gen::save_whole(&d.join("short.png"), &[0u8; 5], 4, 4).is_err());
    assert!(image_gen::save_whole(&d.join("what.nothing"), &[0u8; 48], 4, 4).is_err());
    assert!(image_gen::save_whole(&file.join("under-a-file.png"), &[0u8; 48], 4, 4).is_err());
    assert!(image_gen::save_whole(std::path::Path::new(""), &[0u8; 48], 4, 4).is_err());
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "no part files left: {:?}", std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().path()).collect::<Vec<_>>());
}

#[test]
fn a_larger_picture_needs_more_memory() {
    let nowhere = std::path::Path::new("/no/such/model");
    let small = estimate::image(nowhere, 256, 256, true);
    let usual = estimate::image(nowhere, 512, 512, true);
    let large = estimate::image(nowhere, 1024, 1024, true);
    assert!(small < usual && usual < large, "{small} {usual} {large}");
    assert!(estimate::image(nowhere, 512, 512, false) < usual, "following the prompt takes a second pass");
    // Sizes are taken as the run takes them: a width out of range is the nearest the network takes.
    assert_eq!(estimate::image(nowhere, 100_000, 512, true), estimate::image(nowhere, 2048, 512, true));
    assert_eq!(estimate::image(nowhere, 0, 0, true), estimate::image(nowhere, 64, 64, true));
    // A small picture is held most while it is turned into pixels, which following the prompt has no part in.
    assert_eq!(estimate::image(nowhere, 256, 256, false), small);
    assert!(estimate::image(nowhere, 384, 384, true) > small);
    let d = dir("estimate");
    tiny::write_text_model(&d, 7).unwrap();
    assert!(estimate::text(&d) > estimate::text(nowhere), "a model's own size counts");
    assert_eq!(estimate::said(64 * 1024 * 1024), "64 MB");
    assert_eq!(estimate::said(3 * 1024 * 1024 * 1024 + 512 * 1024 * 1024), "3.5 GB");
}

#[test]
fn asked_on_its_command_line_it_writes_the_small_model_and_nothing_else() {
    let d = dir("by-hand");
    let out = Command::new(env!("CARGO_BIN_EXE_aztek-ml-worker")).arg("--small-model").arg(d.join("m")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(inspect::inspect(&d.join("m")).unwrap().runnable);
    assert_eq!(std::fs::read(d.join("m/model.safetensors")).unwrap(), {
        tiny::write_text_model(&d.join("same"), 7).unwrap();
        std::fs::read(d.join("same/model.safetensors")).unwrap()
    });
    // A folder that cannot be made, and words it does not know: an error and a code, no worker left reading.
    std::fs::write(d.join("a-file"), b"x").unwrap();
    assert_eq!(Command::new(env!("CARGO_BIN_EXE_aztek-ml-worker")).arg("--small-model").arg(d.join("a-file/under")).output().unwrap().status.code(), Some(1));
    let out = Command::new(env!("CARGO_BIN_EXE_aztek-ml-worker")).arg("--help").stdin(Stdio::null()).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("started by Aztek"));
}

/// A file of poses for a training: `count` poses of one joint and three points that move with it.
fn poses(file: &std::path::Path, count: usize) {
    let mut w = aztek_mldeform::SamplesWriter::create(file, 1, 6, 9).unwrap();
    for i in 0..count {
        let a = i as f64 / count as f64;
        w.push(&[a.cos(), a.sin(), 0.0, -a.sin(), a.cos(), 0.0], &[a.sin(), 0.0, 0.0, 0.0, a * a, 0.0, 0.0, 0.0, a]).unwrap();
    }
    w.finish().unwrap();
}

fn training(id: &str, d: &std::path::Path, epochs: usize) -> Job {
    Job { id: id.into(), kind: "train".into(), samples: d.join("poses.bin"), output: d.join("model.safetensors"), seed: 1, shapes: 16, hidden: 16, epochs, ..Default::default() }
}

#[test]
fn a_training_reads_its_poses_and_writes_its_model() {
    let d = dir("train");
    poses(&d.join("poses.bin"), 20);
    let mut w = start("");
    w.ask(&training("t", &d, 200));
    let (said, going) = w.end("t");
    let Said::Done { result, reused, .. } = said else { panic!("{said:?}") };
    assert!(going >= 1 && !reused);
    let v: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert_eq!((v["poses"].as_u64(), v["file"].as_str()), (Some(20), d.join("model.safetensors").to_str()));
    assert!(v["error"].as_f64().unwrap() < 0.05 && v["shapes"].as_u64().unwrap() >= 1, "{v}");
    let model = aztek_mldeform::Model::load(&d.join("model.safetensors")).unwrap();
    assert_eq!((model.joints, model.points), (1, 3));
    // The same job in this process gives the same model: the worker adds nothing of its own.
    let d2 = dir("train-here");
    poses(&d2.join("poses.bin"), 20);
    worker::run(&training("t", &d2, 200), &mut |_| {}).unwrap();
    assert_eq!(aztek_mldeform::Model::load(&d2.join("model.safetensors")).unwrap(), model);
    // What cannot be trained is said, and the worker goes on to the next job.
    w.ask(&Job { samples: d.join("missing.bin"), ..training("none", &d, 10) });
    assert!(matches!(w.end("none").0, Said::Failed { ref error, .. } if error.contains("missing.bin")));
    std::fs::write(d.join("short.bin"), b"AZMLDS1\n and then nothing that fits").unwrap();
    w.ask(&Job { samples: d.join("short.bin"), ..training("short", &d, 10) });
    assert!(matches!(w.end("short").0, Said::Failed { ref error, .. } if error.contains("not a file of poses")));
    poses(&d.join("one.bin"), 1);
    w.ask(&Job { samples: d.join("one.bin"), ..training("one", &d, 10) });
    assert!(matches!(w.end("one").0, Said::Failed { ref error, .. } if error.contains("two poses")));
    w.ask(&Job { output: d.clone(), ..training("folder", &d, 10) });
    assert!(matches!(w.end("folder").0, Said::Failed { .. }));
    w.ask(&training("again", &d, 10));
    assert!(matches!(w.end("again").0, Said::Done { .. }));
    drop(w.input.take());
    assert!(w.ended_within(Duration::from_secs(10)).is_some());
}

#[test]
fn a_training_leaves_the_model_kept_loaded_as_it_is() {
    let d = dir("train-kept");
    tiny::write_text_model(&d.join("model"), 7).unwrap();
    poses(&d.join("poses.bin"), 12);
    let mut w = start("");
    w.ask(&job("a", &d.join("model"), 4));
    assert!(!done(&mut w, "a").1);
    w.ask(&training("t", &d, 20));
    assert!(matches!(w.end("t").0, Said::Done { .. }));
    w.ask(&job("b", &d.join("model"), 4));
    assert!(done(&mut w, "b").1, "the text model was still loaded after the training");
}

#[test]
fn a_training_ended_half_way_leaves_no_model_and_no_half_of_one() {
    let d = dir("train-cut");
    poses(&d.join("poses.bin"), 12);
    let mut w = start("slow");
    w.ask(&training("t", &d, 100_000));
    // Under way: it has said how far it is more than once.
    for _ in 0..3 {
        assert!(matches!(w.hear(), Some(Said::Going { .. })));
    }
    drop(w.input.take());
    assert!(w.ended_within(Duration::from_secs(10)).is_some(), "the worker went on after its input closed");
    let left: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, vec!["poses.bin".to_string()]);
}

/// A stand-in for the hub that serves one file of `size` bytes slowly and answers the size when asked.
fn small_hub(size: usize) -> String {
    use std::io::Read;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let mut stream = stream;
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                    head.push(byte[0]);
                }
                let head = String::from_utf8_lossy(&head).to_string();
                if head.contains("/api/models/") {
                    let body = format!("{{\"siblings\":[{{\"rfilename\":\"weights.safetensors\",\"size\":{size}}}]}}");
                    let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                    return;
                }
                if !head.contains("/resolve/main/weights.safetensors") {
                    let _ = write!(stream, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    return;
                }
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n");
                if head.starts_with("HEAD") {
                    return;
                }
                for piece in vec![7u8; size].chunks(8192) {
                    if stream.write_all(piece).is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
        }
    });
    format!("http://127.0.0.1:{port}")
}

#[test]
fn a_download_is_a_job_that_says_how_far_it_is_in_numbers() {
    let host = small_hub(40 * 8192);
    let models = dir("fetch-models");
    let mut c = Command::new(env!("CARGO_BIN_EXE_aztek-ml-worker"));
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).env("AZTEK_MODEL_HOST", &host);
    let mut child = c.spawn().unwrap();
    let mut w = Worker { input: child.stdin.take(), output: BufReader::new(child.stdout.take().unwrap()), child };
    // A name that is no model, then a model: the first fails and the worker goes on to the second.
    w.ask(&Job { id: "bad".into(), kind: "fetch".into(), name: "not a model".into(), models: models.clone(), ..Default::default() });
    match w.end("bad").0 {
        Said::Failed { error, .. } => assert!(error.contains("not in modelCatalog"), "{error}"),
        other => panic!("{other:?}"),
    }
    w.ask(&Job { id: "get".into(), kind: "fetch".into(), name: "tester/tiny".into(), models: models.clone(), ..Default::default() });
    let mut amounts = Vec::new();
    let end = loop {
        match w.hear().expect("the worker ended before the download did") {
            Said::Going { amount, .. } => amounts.push(amount.expect("a download's lines carry the numbers")),
            said => break said,
        }
    };
    let Said::Done { result, .. } = end else { panic!("{end:?}") };
    let (folder, amount) = aztek_ml::fetch::read_fetched(&result).unwrap();
    assert_eq!(folder, models.join("tester--tiny"));
    assert_eq!((amount.done, amount.total, amount.arrived), (40 * 8192, 40 * 8192, 40 * 8192));
    assert_eq!(std::fs::read(folder.join("weights.safetensors")).unwrap(), vec![7u8; 40 * 8192]);
    assert!(amounts.len() >= 3 && amounts.windows(2).all(|p| p[0].done <= p[1].done), "{amounts:?}");
    // Asked again, nothing comes over the wire.
    w.ask(&Job { id: "again".into(), kind: "fetch".into(), name: "tester/tiny".into(), models: models.clone(), ..Default::default() });
    let Said::Done { result, .. } = w.end("again").0 else { panic!() };
    assert_eq!(aztek_ml::fetch::read_fetched(&result).unwrap().1.arrived, 0);
    drop(w.input.take());
    assert!(w.ended_within(Duration::from_secs(5)).is_some_and(|s| s.success()));
}

#[test]
fn a_server_that_cannot_be_reached_is_named_once_in_the_error() {
    let models = dir("fetch-nowhere");
    let mut c = Command::new(env!("CARGO_BIN_EXE_aztek-ml-worker"));
    // Nothing answers on port 9 here, as with no network.
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).env("AZTEK_MODEL_HOST", "http://127.0.0.1:9");
    let mut child = c.spawn().unwrap();
    let mut w = Worker { input: child.stdin.take(), output: BufReader::new(child.stdout.take().unwrap()), child };
    w.ask(&Job { id: "x".into(), kind: "fetch".into(), name: "smollm2-135m".into(), models, ..Default::default() });
    let Said::Failed { error, .. } = w.end("x").0 else { panic!("it cannot have worked") };
    assert_eq!(error.matches("http://127.0.0.1:9/").count(), 1, "{error}");
    drop(w.input.take());
    assert!(w.ended_within(Duration::from_secs(5)).is_some());
}
