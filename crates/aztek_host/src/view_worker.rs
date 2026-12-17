//! Harold's picture in a viewport (the Renderer menu's Harold), made by a process of its own. Aztek's own.
//!
//! Each view that shows Harold has one worker: Aztek started again with no window (`aztek --batch --script ...`), fed
//! what the view looks at as lines of JSON on its input, and saying how far it is as lines on its output. The worker
//! holds a copy of the scene, written again when the scene changes (at most a few times a second while something is
//! dragged), and renders it with `haroldPreview` through the view's eye at the view's size, writing each refined
//! picture to a file the view reads. A change of camera, frame or size needs no new copy: only a new line.
//!
//! Whatever happens to the worker (it fails, panics, runs out of memory and is ended by the system, is killed from
//! outside, says nothing for too long) is a line in the Script Editor and a view without Harold's picture, nothing
//! more: the scene here is never touched by it. The view starts a new worker when what it looks at changes, a few
//! seconds after the last one ended; after three that ended in a row with no picture between, it stops trying until
//! Harold is chosen again in the Renderer menu.
//!
//! The worker ends with its view (Harold no longer chosen, the view closed), when Aztek closes (its input closes),
//! and on Linux with Aztek however Aztek ends.

use aztek_scene::harold::swatch::Picture;
use aztek_scene::harold::view_render::ViewCamera;
use aztek_scene::session::Session;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What the worker's own lines start with; anything else it prints is its log.
const MARK: &str = "AZVIEW ";
/// The least time between two copies of a changing scene.
const SCENE_EVERY: Duration = Duration::from_millis(300);
/// How long after a worker ended the next may be started.
const RESTART_AFTER: Duration = Duration::from_secs(3);
/// Workers that ended in a row with no picture between, after which the view stops trying.
const GIVE_UP_AFTER: u32 = 3;
/// Lines of the worker's log kept for the message when it ends.
const TAIL: usize = 30;

/// Seconds a worker may say nothing while it has work before it is taken as stopped: `AZTEK_VIEW_RENDER_STALL`, or two
/// minutes. The worker says it is there every two seconds while it waits; only a scene that takes long to open or
/// translate keeps it quiet.
fn stall_limit() -> Duration {
    let s = std::env::var("AZTEK_VIEW_RENDER_STALL").ok().and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(120.0);
    Duration::from_secs_f64(s)
}

/// What a request was made from. Another key is another request.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    serial: u64,
    version: u64,
    time: u64,
    camera_node: String,
    camera: [u64; 19],
    width: u32,
    height: u32,
}

fn key(s: &Session, camera_node: &str, cam: &ViewCamera, width: u32, height: u32) -> Key {
    let mut c = [0u64; 19];
    for (i, v) in cam.to_world.to_cols_array().iter().enumerate() {
        c[i] = v.to_bits();
    }
    c[16] = cam.hfov.to_bits();
    c[17] = cam.orthographic as u64;
    c[18] = cam.ortho_width.to_bits();
    Key { serial: s.graph.scene_serial(), version: s.graph.version(), time: s.graph.time().to_bits(), camera_node: camera_node.to_string(), camera: c, width, height }
}

/// How the worker's render of the latest request stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorkerStatus {
    pub pass: u32,
    pub passes: u32,
    pub done: bool,
}

/// The folder of a worker's script, scene copies and pictures, removed with the worker.
struct Stage(PathBuf);

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A running worker.
struct Proc {
    child: Child,
    input: Option<ChildStdin>,
    said: Receiver<Value>,
    tail: Arc<Mutex<VecDeque<String>>>,
    stage: Stage,
    /// The last time it said anything.
    heard: Instant,
}

impl Proc {
    fn end(&mut self) {
        self.input = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn log_tail(&self) -> String {
        let lines: Vec<String> = self.tail.lock().map(|t| t.iter().cloned().collect()).unwrap_or_default();
        let errors: Vec<&String> = lines.iter().filter(|l| l.contains("Error") || l.contains("error:") || l.contains("panicked")).collect();
        let pick: Vec<&String> = if errors.is_empty() { lines.iter().rev().take(3).rev().collect() } else { errors.into_iter().rev().take(3).rev().collect() };
        pick.into_iter().map(String::as_str).collect::<Vec<_>>().join(" / ")
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        self.end();
    }
}

/// Harold's render for one view, done by a worker process.
#[derive(Default)]
pub struct ViewWorker {
    proc: Option<Proc>,
    /// The number of the latest request; the worker's lines about older ones are let go.
    seq: u64,
    /// What the latest request was made from.
    key: Option<Key>,
    /// The scene the worker holds a copy of (scene serial, version), and when it was written.
    scene_sent: Option<(u64, u64)>,
    scene_written: Option<Instant>,
    /// A change waits for the next copy, held back so a drag does not write one each frame.
    pending: bool,
    status: Option<WorkerStatus>,
    /// Why the latest request failed, kept so it is not tried again until something changes.
    failed: Option<String>,
    /// A failure not said yet.
    to_say: Option<String>,
    /// The newest picture of the latest request, not read yet: its file and size.
    newest: Option<(u64, PathBuf)>,
    pictures: u64,
    /// Workers that ended in a row with no picture between, and when the last ended.
    deaths: u32,
    died: Option<Instant>,
    gave_up: bool,
    /// Workers started, for the stage's name.
    started: u64,
}

fn number_text(x: f64) -> Value {
    serde_json::Number::from_f64(x).map(Value::Number).unwrap_or(json!(0))
}

/// A Python text, quoted.
fn py(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn slashed(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// The worker's script: open the project, then for each line it is given, open the scene copy it names, go to its
/// frame, and render through its eye with `haroldPreview`, saying how far it is and where each picture is. It ends
/// when its input closes.
fn worker_script(project: Option<&str>, stage: &str) -> String {
    let project = project
        .map(|p| {
            let mel = format!("workspace -openWorkspace \"{}\"", p.replace('\\', "/").replace('"', "\\\""));
            format!("try:\n    maya.mel.eval({})\nexcept Exception as e:\n    print('// Warning: the project: %s //' % e)\n", py(&mel))
        })
        .unwrap_or_default();
    format!(
        r#"# Harold's picture for a view, made by Aztek in a process of its own.
import json
import os
import queue
import sys
import threading
import time
import maya.cmds as cmds
import maya.mel

STAGE = {stage}
MARK = {mark}

def say(value):
    os.write(1, (MARK + json.dumps(value) + '\n').encode('utf-8'))

{project}
inbox = queue.Queue()

def read_input():
    # Aztek's lines; the end of them (Aztek closed, or gone) is the end of this process.
    held = b''
    while True:
        try:
            chunk = os.read(0, 65536)
        except OSError:
            chunk = b''
        if not chunk:
            inbox.put(None)
            return
        held += chunk
        while b'\n' in held:
            line, held = held.split(b'\n', 1)
            if line.strip():
                inbox.put(line)

threading.Thread(target=read_input, daemon=True).start()

def serve():
    asked = None
    finished = True
    pictures = 0
    last_said = time.time()
    say({{'ready': True}})
    while True:
        lines = []
        try:
            lines.append(inbox.get(timeout=0.1 if not finished else 1.0))
            while True:
                lines.append(inbox.get_nowait())
        except queue.Empty:
            pass
        if None in lines:
            return 0
        for raw in lines:
            try:
                m = json.loads(raw)
            except Exception:
                continue
            if m.get('quit'):
                return 0
            seq = m.get('seq', 0)
            if m.get('scene'):
                try:
                    cmds.file(m['scene'], open=True, force=True)
                    if m.get('name'):
                        cmds.file(rename=m['name'])
                    say({{'seq': seq, 'opened': m['scene']}})
                except Exception as e:
                    say({{'seq': seq, 'status': 'failed', 'message': 'the scene did not open: %s' % e}})
                    asked, finished = None, True
                    continue
            try:
                cmds.currentTime(m['frame'])
            except Exception as e:
                print('// Warning: frame %s: %s //' % (m.get('frame'), e))
            asked, finished = m, False
        if asked is not None and not finished:
            part = os.path.join(STAGE, 'picture.part.pam')
            try:
                r = cmds.haroldPreview(id='view', camera=asked['camera'], viewMatrix=asked['matrix'],
                                       horizontalFieldOfView=asked['hfov'], orthographic=asked['ortho'],
                                       orthographicWidth=asked['orthoWidth'], width=asked['width'],
                                       height=asked['height'], file=part)
                r = dict(r) if isinstance(r, dict) else json.loads(r)
            except Exception as e:
                r = {{'status': 'failed', 'message': str(e)}}
            out = {{'seq': asked['seq'], 'status': r.get('status', 'failed'), 'pass': r.get('pass', 0),
                   'passes': r.get('passes', 0)}}
            if r.get('message'):
                out['message'] = r['message']
            if r.get('file'):
                pictures += 1
                final = os.path.join(STAGE, 'picture-%d.pam' % pictures)
                try:
                    os.replace(part, final)
                    out['file'] = final
                except OSError as e:
                    out['status'] = 'failed'
                    out['message'] = 'the picture: %s' % e
            if out['status'] in ('done', 'failed'):
                finished = True
            if 'file' in out or finished or time.time() - last_said > 2.0:
                say(out)
                last_said = time.time()
        elif time.time() - last_said > 2.0:
            say({{'alive': True}})
            last_said = time.time()

code = serve()
cmds.quit(force=True, exitCode=code)
"#,
        stage = py(stage),
        mark = py(MARK),
        project = project,
    )
}

/// A picture the worker wrote: a PAM of 8 bit RGBA.
fn read_pam(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", slashed(path)))?;
    let end = bytes.windows(7).position(|w| w == b"ENDHDR\n").ok_or("no picture header")?;
    let head = std::str::from_utf8(&bytes[..end]).map_err(|_| "a broken picture header")?;
    let (mut w, mut h, mut depth) = (0u32, 0u32, 0u32);
    for line in head.lines() {
        let mut it = line.split_whitespace();
        match (it.next(), it.next().and_then(|v| v.parse::<u32>().ok())) {
            (Some("WIDTH"), Some(v)) => w = v,
            (Some("HEIGHT"), Some(v)) => h = v,
            (Some("DEPTH"), Some(v)) => depth = v,
            _ => {}
        }
    }
    let data = &bytes[end + 7..];
    if depth != 4 || w == 0 || h == 0 || data.len() != w as usize * h as usize * 4 {
        return Err(format!("a picture of {w} by {h} by {depth} with {} bytes", data.len()));
    }
    Ok((w, h, data.to_vec()))
}

impl ViewWorker {
    /// Sends what the view looks at to the worker when it changed, starting a worker when there is none. `Ok(true)` when
    /// a new request went out, `Ok(false)` when the latest goes on (or waits), `Err` with what went wrong, once each:
    /// a worker that could not be started or ended, a copy that could not be written, a render that failed.
    pub fn update(&mut self, s: &mut Session, camera_node: &str, cam: &ViewCamera, width: u32, height: u32) -> Result<bool, String> {
        let (width, height) = (width.max(1), height.max(1));
        self.listen();
        let k = key(s, camera_node, cam, width, height);
        if let Some(why) = self.to_say.take() {
            // A worker found gone as the view changed: the change is still to be sent, by the next worker.
            if self.key.as_ref() != Some(&k) && self.proc.is_none() && !self.gave_up {
                self.pending = true;
            }
            return Err(why);
        }
        if self.key.as_ref() == Some(&k) && !self.pending {
            return Ok(false);
        }
        if self.gave_up {
            return Ok(false);
        }
        if self.proc.is_none() {
            if self.died.is_some_and(|d| d.elapsed() < RESTART_AFTER) {
                self.pending = true;
                return Ok(false);
            }
            if let Err(why) = self.start(s) {
                return Err(self.fail(why, k));
            }
        }
        // A changed scene goes as a new copy, at most every SCENE_EVERY.
        let scene = (k.serial, k.version);
        let mut copy = None;
        if self.scene_sent != Some(scene) {
            if self.scene_written.is_some_and(|t| t.elapsed() < SCENE_EVERY) {
                self.pending = true;
                return Ok(false);
            }
            match self.write_copy(s) {
                Ok(p) => copy = Some(p),
                Err(why) => return Err(self.fail(format!("the scene's copy: {why}"), k)),
            }
        }
        // Taken after: writing the copy may evaluate the scene and move its version, and that is no change.
        let k = key(s, camera_node, cam, width, height);
        if copy.is_some() {
            self.scene_sent = Some((k.serial, k.version));
            self.scene_written = Some(Instant::now());
        }
        self.pending = false;
        self.seq += 1;
        let mut line = json!({
            "seq": self.seq,
            "frame": number_text(s.graph.time() * aztek_scene::anim::fps()),
            "camera": camera_node,
            "matrix": cam.to_world.to_cols_array().iter().map(|&x| number_text(x)).collect::<Vec<_>>(),
            "hfov": number_text(cam.hfov),
            "ortho": cam.orthographic,
            "orthoWidth": number_text(cam.ortho_width),
            "width": width,
            "height": height,
        });
        if let Some(p) = &copy {
            line["scene"] = json!(slashed(p));
            if let Some(name) = s.scene_path.as_deref().filter(|n| !n.is_empty()) {
                line["name"] = json!(name);
            }
        }
        self.key = Some(k.clone());
        self.failed = None;
        self.status = Some(WorkerStatus::default());
        self.forget_newest();
        let sent = self.proc.as_mut().and_then(|p| p.input.as_mut()).map(|i| i.write_all(format!("{line}\n").as_bytes()).and_then(|_| i.flush()));
        if !matches!(sent, Some(Ok(()))) {
            // The worker is gone; listening says how it ended.
            self.listen();
            if let Some(why) = self.to_say.take() {
                return Err(why);
            }
        }
        Ok(true)
    }

    /// The failure of the latest request, kept, said once.
    fn fail(&mut self, why: String, k: Key) -> String {
        self.failed = Some(why.clone());
        self.key = Some(k);
        self.pending = false;
        self.status = None;
        why
    }

    fn start(&mut self, s: &mut Session) -> Result<(), String> {
        self.started += 1;
        static STAGES: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!("aztek-view-render-{}-{}", std::process::id(), STAGES.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", slashed(&dir)))?;
        let stage = Stage(dir);
        let root = s.run("workspace", json!({"query": true, "queried": ["rootDirectory"]})).ok().and_then(|v| v.as_str().map(str::to_string)).filter(|p| !p.is_empty() && Path::new(p).is_dir());
        let script = stage.0.join("view.py");
        std::fs::write(&script, worker_script(root.as_deref(), &slashed(&stage.0))).map_err(|e| format!("{}: {e}", slashed(&script)))?;
        let log = std::fs::File::create(stage.0.join("worker.log")).map_err(|e| e.to_string())?;
        let program = crate::playblast_out::program();
        let mut cmd = Command::new(&program);
        cmd.args(["--batch", "--script", &slashed(&script)]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(log);
        cmd.env_remove("AZTEK_ECHO");
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            unsafe {
                cmd.pre_exec(|| {
                    // Below the application, so the window it shares the processors with goes on answering.
                    libc::setpriority(libc::PRIO_PROCESS, 0, 10);
                    #[cfg(target_os = "linux")]
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                    Ok(())
                });
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(BELOW_NORMAL_PRIORITY_CLASS | CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|e| format!("{program} could not be started to render: {e}"))?;
        let input = child.stdin.take();
        let output = child.stdout.take().ok_or("the render process has no output")?;
        let (tx, said) = channel();
        let tail = Arc::new(Mutex::new(VecDeque::new()));
        let t = tail.clone();
        let reader = std::thread::Builder::new().name("view-render-worker".into()).spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { break };
                if let Some(rest) = line.strip_prefix(MARK) {
                    if let Ok(v) = serde_json::from_str::<Value>(rest) {
                        if tx.send(v).is_err() {
                            break;
                        }
                        continue;
                    }
                }
                if let Ok(mut t) = t.lock() {
                    t.push_back(line);
                    while t.len() > TAIL {
                        t.pop_front();
                    }
                }
            }
        });
        if let Err(e) = reader {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("the render process could not be listened to: {e}"));
        }
        self.proc = Some(Proc { child, input, said, tail, stage, heard: Instant::now() });
        self.scene_sent = None;
        self.scene_written = None;
        Ok(())
    }

    /// Writes the scene as it is, unsaved changes and all, into the worker's folder, as a save writes it but quietly.
    fn write_copy(&mut self, s: &mut Session) -> Result<PathBuf, String> {
        let stage = self.proc.as_ref().map(|p| p.stage.0.clone()).ok_or("no render process")?;
        let path = stage.join(format!("scene-{}.ma", self.seq + 1));
        if s.commands.find("aztekUsdBeforeSave").is_some() {
            let _ = s.run("aztekUsdBeforeSave", json!({}));
        }
        let name = slashed(&path);
        let (text, _) = aztek_scene::ma_file::write_text(s, &name, None);
        std::fs::write(&path, text).map_err(|e| format!("{name}: {e}"))?;
        Ok(path)
    }

    /// Reads what the worker said, and sees whether it is still there.
    fn listen(&mut self) {
        let Some(p) = self.proc.as_mut() else { return };
        let mut said = Vec::new();
        let mut closed = false;
        loop {
            match p.said.try_recv() {
                Ok(v) => said.push(v),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    closed = true;
                    break;
                }
            }
        }
        if !said.is_empty() {
            p.heard = Instant::now();
        }
        for v in said {
            self.hear(v);
        }
        let Some(p) = self.proc.as_mut() else { return };
        let ended = match p.child.try_wait() {
            Ok(Some(status)) => Some(match status.code() {
                Some(c) => format!("ended with code {c}"),
                None => {
                    #[cfg(unix)]
                    {
                        use std::os::unix::process::ExitStatusExt;
                        match status.signal() {
                            Some(9) => "was killed (out of memory, or ended from outside)".to_string(),
                            Some(sig) => format!("was ended by signal {sig}"),
                            None => "ended".to_string(),
                        }
                    }
                    #[cfg(not(unix))]
                    {
                        "ended".to_string()
                    }
                }
            }),
            Ok(None) if closed => {
                // Its output closed but it goes on: it cannot be heard, so it is no use.
                Some("stopped saying anything".to_string())
            }
            Ok(None) => {
                let working = self.status.as_ref().is_some_and(|s| !s.done) && self.failed.is_none();
                let limit = stall_limit();
                (working && p.heard.elapsed() > limit).then(|| format!("said nothing for {} s and was ended", limit.as_secs()))
            }
            Err(e) => Some(format!("could not be watched: {e}")),
        };
        if let Some(how) = ended {
            // What it printed last may still be on its way through the reader.
            let t = Instant::now();
            while t.elapsed() < Duration::from_millis(300) {
                match p.said.try_recv() {
                    Ok(_) => {}
                    Err(TryRecvError::Disconnected) => break,
                    Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
            let tail = p.log_tail();
            let mut p = self.proc.take().expect("there is a process");
            p.end();
            let why = if tail.is_empty() { format!("the render process {how}") } else { format!("the render process {how}: {tail}") };
            self.deaths += 1;
            self.died = Some(Instant::now());
            self.scene_sent = None;
            self.status = None;
            self.newest = None;
            let why = if self.deaths >= GIVE_UP_AFTER {
                self.gave_up = true;
                format!("{why}; it ended {} times in a row, so Harold in this view stops until it is chosen again in the Renderer menu", self.deaths)
            } else {
                format!("{why}; another starts when the scene, the frame, the camera or the size changes")
            };
            self.failed = Some(why.clone());
            self.to_say = Some(why);
        }
    }

    fn hear(&mut self, v: Value) {
        let seq = v.get("seq").and_then(Value::as_u64);
        if let Some(opened) = v.get("opened").and_then(Value::as_str) {
            // Older copies are of no more use.
            if let Some(p) = &self.proc {
                if let Ok(entries) = std::fs::read_dir(&p.stage.0) {
                    let keep = Path::new(opened).file_name().map(|n| n.to_os_string());
                    for e in entries.flatten() {
                        let n = e.file_name();
                        if n.to_string_lossy().starts_with("scene-") && Some(&n) != keep.as_ref() {
                            let _ = std::fs::remove_file(e.path());
                        }
                    }
                }
            }
            return;
        }
        let Some(status) = v.get("status").and_then(Value::as_str) else { return };
        let file = v.get("file").and_then(Value::as_str).map(PathBuf::from);
        if seq != Some(self.seq) {
            if let Some(f) = file {
                let _ = std::fs::remove_file(f);
            }
            return;
        }
        if status == "failed" {
            let why = v.get("message").and_then(Value::as_str).unwrap_or("the render failed").to_string();
            if self.failed.as_deref() != Some(why.as_str()) {
                self.to_say = Some(why.clone());
            }
            self.failed = Some(why);
            self.status = None;
            return;
        }
        let num = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
        self.status = Some(WorkerStatus { pass: num("pass"), passes: num("passes"), done: status == "done" });
        if let Some(f) = file {
            self.forget_newest();
            self.newest = Some((self.seq, f));
        }
    }

    fn forget_newest(&mut self) {
        if let Some((_, f)) = self.newest.take() {
            let _ = std::fs::remove_file(f);
        }
    }

    /// The latest request's failure, if it failed.
    pub fn failure(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    /// How the latest request's render stands, while a worker has one.
    pub fn status(&self) -> Option<WorkerStatus> {
        self.proc.as_ref().and(self.status.clone())
    }

    /// Whether the view should be drawn again soon: a render going on, or a change waiting to be sent.
    pub fn busy(&self) -> bool {
        if self.gave_up {
            return false;
        }
        self.pending || (self.proc.is_some() && self.failed.is_none() && self.status.as_ref().is_some_and(|s| !s.done)) || self.newest.is_some()
    }

    /// Whether a worker is running.
    pub fn running(&self) -> bool {
        self.proc.is_some()
    }

    /// The worker's process id, while it runs.
    pub fn pid(&self) -> Option<u32> {
        self.proc.as_ref().map(|p| p.child.id())
    }

    /// The newest picture of the latest request, once: 8 bit sRGB encoded with alpha, top row first. `view_id` tells
    /// the views apart in the picture's key. A picture that cannot be read is let go; the next is tried.
    pub fn picture(&mut self, view_id: u64) -> Option<Picture> {
        self.listen();
        let (seq, file) = self.newest.take()?;
        let read = read_pam(&file);
        let _ = std::fs::remove_file(&file);
        if seq != self.seq {
            return None;
        }
        let (width, height, rgba) = match read {
            Ok(x) => x,
            Err(e) => {
                log::warn!("Harold in the view: a picture could not be read: {e}");
                return None;
            }
        };
        self.deaths = 0;
        self.pictures += 1;
        let n = (rgba.len() / 4).max(1) as f32;
        let mut mean = [0.0f32; 3];
        for p in rgba.chunks(4) {
            for c in 0..3 {
                mean[c] += p[c] as f32 / 255.0 / n;
            }
        }
        Some(Picture { key: format!("swatch:harold-view-{view_id}:w{}-{}", self.started, self.pictures), width, height, rgba, mean })
    }

    /// Ends the worker, as the view goes back to another renderer or closes.
    pub fn stop(&mut self) {
        if let Some(mut p) = self.proc.take() {
            if let Some(i) = p.input.as_mut() {
                let _ = i.write_all(b"{\"quit\": true}\n");
            }
            p.end();
        }
        self.key = None;
        self.status = None;
        self.newest = None;
        self.scene_sent = None;
    }
}

impl Drop for ViewWorker {
    fn drop(&mut self) {
        self.stop();
    }
}
