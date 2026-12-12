//! The Cache & Render and Compute contexts' own nodes and commands. They are Aztek's: the reference has neither.
//!
//! An output node (`azRenderOut`, `azCacheOut`) holds what one render or cache writes; `outputRun` runs it here. A job
//! (`azJob`) cuts the frames of the outputs wired into it into tasks, and its dispatcher (`azDispatcher`) says where the
//! tasks run: this machine's cores, other machines over ssh, MPI ranks, a queue (Slurm, Deadline) or a cloud's batch
//! service. Every way runs the same thing on the far side: `aztek --batch <scene> --command "computeTask -index i <job>"`,
//! so what a task does never depends on who ran it. `computePlan` shows the command lines or writes the submission
//! files; `computeRun` runs them.

use aztek_ops::{fail, ArgType, CmdResult, CommandDef, CommandError, FlagDef};
use aztek_scene::attr_defs::{bool_attr, enum_attr};
use aztek_scene::graph::Graph;
use aztek_scene::node::{types, NodeType, Plain};
use aztek_scene::plug::{flags, AttrDef, NodeId, PlugType, PlugValue};
use aztek_scene::session::Session;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RENDER_OUT: &str = "azRenderOut";
pub const CACHE_OUT: &str = "azCacheOut";
pub const JOB: &str = "azJob";
pub const DISPATCHER: &str = "azDispatcher";

/// Where a dispatcher sends tasks, in its `mode` attr's order.
pub const MODES: &[&str] = &["local", "hosts", "mpi", "slurm", "deadline", "awsBatch", "azureBatch", "gcpBatch", "kubernetes"];
pub const CACHE_FORMATS: &[&str] = &["alembic", "usd"];


pub(crate) fn stored(name: &str, short: &str, ty: PlugType, d: PlugValue, doc: &str) -> AttrDef {
    AttrDef { name: name.into(), short_name: short.into(), ty, default_value: d, flags: flags::INPUT | flags::STORABLE, doc: doc.into(), ..Default::default() }
}

pub(crate) fn text(name: &str, short: &str, d: &str, doc: &str) -> AttrDef {
    stored(name, short, PlugType::String, PlugValue::String(d.into()), doc)
}

pub(crate) fn number(name: &str, short: &str, d: f64, doc: &str) -> AttrDef {
    stored(name, short, PlugType::Float, PlugValue::Float(d), doc)
}

pub(crate) fn whole(name: &str, short: &str, d: i64, lo: f64, doc: &str) -> AttrDef {
    AttrDef { min_value: Some(lo), ..stored(name, short, PlugType::Int, PlugValue::Int(d), doc) }
}

pub(crate) fn wires_in(name: &str, short: &str, doc: &str) -> AttrDef {
    AttrDef { name: name.into(), short_name: short.into(), ty: PlugType::Int, default_value: PlugValue::Int(0), flags: flags::INPUT | flags::ARRAY, doc: doc.into(), ..Default::default() }
}

pub(crate) fn short(a: AttrDef, s: &str) -> AttrDef {
    AttrDef { short_name: s.into(), ..a }
}

pub fn register_types() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let frames = || {
            vec![
                short(bool_attr("useTimeSlider", true, "Take the frames from the time slider's range; off, from startFrame and endFrame."), "uts"),
                number("startFrame", "sf", 1.0, "First frame, with useTimeSlider off."),
                number("endFrame", "ef", 24.0, "Last frame, with useTimeSlider off."),
                AttrDef { min_value: Some(0.001), ..number("byFrame", "bf", 1.0, "Frames between the ones written.") },
            ]
        };
        let make = |name: &str, icon: &str, doc: &str, attrs: Vec<AttrDef>| {
            let _ = types::register_type(NodeType { name: name.into(), icon: icon.into(), doc: doc.into(), own_attrs: attrs, create: Some(Arc::new(|| Box::new(Plain))), ..Default::default() });
        };
        let mut render = vec![text("camera", "cam", "", "The camera rendered through; empty, the render settings' camera.")];
        render.extend(frames());
        make(RENDER_OUT, "photo", "A render to run: Harold through one camera over a frame range, written where the render settings say. outputRun runs it; a job spreads its frames over machines.", render);
        let mut cache = vec![
            wires_in("objects", "obj", "The objects cached: wire each one's message here. None wired, objectNames is used."),
            text("objectNames", "on", "", "Names of the objects cached, space separated, when none is wired in. Empty and none wired: every object."),
            AttrDef { flags: flags::INPUT | flags::STORABLE | flags::FILE, ..text("file", "f", "", "The file written. Empty: cache/<node>.abc or .usd in the project.") },
            short(enum_attr("format", CACHE_FORMATS, 0, "The file's format."), "fmt"),
        ];
        cache.extend(frames());
        make(CACHE_OUT, "database-export", "A geometry cache to write: objects over a frame range to an Alembic or USD file. outputRun writes it.", cache);
        make(
            JOB,
            "stack-2",
            "Work to hand out: the frames of the outputs wired in, cut into tasks of chunkSize frames. Its dispatcher says where they run.",
            vec![
                wires_in("outputs", "out", "The output nodes this job runs: wire each one's message here."),
                wires_in("dispatcher", "dsp", "The dispatcher that runs the tasks: wire its message to dispatcher[0]. None: this machine."),
                whole("chunkSize", "cs", 10, 1.0, "Frames in a task."),
            ],
        );
        make(
            DISPATCHER,
            "topology-star-3",
            "Where a job's tasks run: this machine's cores, machines over ssh, MPI ranks, a queue or a cloud's batch service.",
            vec![
                short(enum_attr("mode", MODES, 0, "local: processes on this machine. hosts: over ssh on the machines named. mpi: one mpirun, a rank per share of the tasks. The rest write what the queue or cloud's own tool submits."), "md"),
                whole("maxTasks", "mt", 0, 0.0, "Tasks running at once (local, hosts) or ranks (mpi). 0: one per core, or per host."),
                text("hosts", "hs", "", "Machines, comma separated: for hosts and for mpi's --host."),
                text("program", "prg", "", "The aztek program on the machines that run tasks. Empty: this one's path."),
                text("scene", "scn", "", "The scene file as the machines that run tasks see it. Empty: this scene's path."),
                text("queue", "q", "", "The queue, partition, pool or job queue submitted to, as the mode's tool names it."),
                text("image", "img", "", "The container image tasks run in: awsBatch's job definition, azureBatch's job id, gcpBatch's and kubernetes' image."),
            ],
        );
    });
}

pub(crate) fn find(g: &Graph, name: &str, types_wanted: &[&str], what: &str) -> CmdResult<NodeId> {
    let Some(id) = g.find(name).map_err(|e| CommandError::new(e.to_string()))? else { fail!("No object matches name: {name}") };
    if !g.node(id).is_some_and(|n| types_wanted.iter().any(|t| n.ty().name == *t)) {
        fail!("{name} is not {what}");
    }
    Ok(id)
}

pub(crate) fn value(g: &Graph, id: NodeId, attr: &str) -> Option<PlugValue> {
    let n = g.node(id)?;
    n.ty().attr_index(attr).map(|i| n.value(i).clone())
}

pub(crate) fn string(g: &Graph, id: NodeId, attr: &str) -> String {
    match value(g, id, attr) {
        Some(PlugValue::String(s)) => s,
        _ => String::new(),
    }
}

pub(crate) fn float(g: &Graph, id: NodeId, attr: &str) -> f64 {
    match value(g, id, attr) {
        Some(PlugValue::Float(f)) => f,
        Some(PlugValue::Int(i)) => i as f64,
        _ => 0.0,
    }
}

pub(crate) fn int(g: &Graph, id: NodeId, attr: &str) -> i64 {
    match value(g, id, attr) {
        Some(PlugValue::Int(i)) => i,
        Some(PlugValue::Float(f)) => f as i64,
        Some(PlugValue::Bool(b)) => b as i64,
        _ => 0,
    }
}

/// The nodes wired into an array attr, by element.
pub(crate) fn wired(g: &Graph, id: NodeId, attr: &str) -> Vec<NodeId> {
    let mut found: Vec<(i32, NodeId)> = g.connections().into_iter().filter(|(d, _)| d.node == id && g.attr(d).name == attr).map(|(d, s)| (d.element, s.node)).collect();
    found.sort();
    found.into_iter().map(|(_, n)| n).collect()
}

fn ask_float(s: &mut Session, command: &str, flag: &str) -> Option<f64> {
    s.run(command, json!({"query": true, "queried": [flag]})).ok().and_then(|v| v.as_f64().or_else(|| v.as_array().and_then(|a| a.first()).and_then(Value::as_f64)))
}

/// An output node's frames: first, last, step.
pub fn frame_range(s: &mut Session, id: NodeId) -> (f64, f64, f64) {
    let by = float(&s.graph, id, "byFrame").max(0.001);
    if int(&s.graph, id, "useTimeSlider") != 0 {
        let a = ask_float(s, "playbackOptions", "minTime").unwrap_or(1.0);
        let b = ask_float(s, "playbackOptions", "maxTime").unwrap_or(a);
        return (a, b.max(a), by);
    }
    let a = float(&s.graph, id, "startFrame");
    (a, float(&s.graph, id, "endFrame").max(a), by)
}

fn frames_of(range: (f64, f64, f64)) -> Vec<f64> {
    let (a, b, by) = range;
    let n = ((b - a) / by + 1e-6).floor() as usize + 1;
    (0..n).map(|k| a + k as f64 * by).collect()
}

pub(crate) fn number_text(f: f64) -> String {
    crate::mel::fmt_float(f)
}

pub(crate) fn project_dir(s: &mut Session, sub: &str) -> PathBuf {
    let root = s.run("workspace", json!({"query": true, "queried": ["rootDirectory"]})).ok().and_then(|v| v.as_str().map(str::to_string)).filter(|p| !p.is_empty());
    match (root, s.scene_path.as_deref().and_then(|p| Path::new(p).parent())) {
        (Some(r), _) => Path::new(&r).join(sub),
        (None, Some(p)) => p.join(sub),
        (None, None) => std::env::temp_dir().join("aztek").join(sub),
    }
}

/// Runs one output node over frames (its own when None). Returns the files written.
fn run_output(s: &mut Session, id: NodeId, frames: Option<(f64, f64, f64)>) -> CmdResult<Vec<Value>> {
    let ty = s.graph.node(id).map(|n| n.ty().name.clone()).unwrap_or_default();
    let name = s.graph.path(id);
    let (a, b, by) = frames.unwrap_or_else(|| frame_range(s, id));
    let listed = |v: Value| match v {
        Value::Array(items) => items,
        Value::Null => Vec::new(),
        one => vec![one],
    };
    if ty == RENDER_OUT {
        let camera = string(&s.graph, id, "camera");
        let mut call = json!({"seq": format!("{} {} {}", number_text(a), number_text(b), number_text(by))});
        if !camera.is_empty() {
            call["args"] = json!([camera]);
        }
        return Ok(listed(s.run("hrender", call)?));
    }
    // A cache: the objects wired in, else the ones named, else every object.
    let mut objects: Vec<String> = wired(&s.graph, id, "objects").into_iter().map(|n| s.graph.full_path(n)).collect();
    if objects.is_empty() {
        for n in string(&s.graph, id, "objectNames").split_whitespace() {
            let Some(found) = s.graph.find(n).map_err(|e| CommandError::new(e.to_string()))? else { fail!("{name}: No object matches name: {n}") };
            objects.push(s.graph.full_path(found));
        }
    }
    if objects.is_empty() {
        objects = s.graph.roots().iter().copied().filter(|&r| s.graph.node(r).is_some_and(|n| n.ty().dag && !aztek_scene::defaults::is_default_node(n.name()))).map(|r| s.graph.full_path(r)).collect();
    }
    if objects.is_empty() {
        fail!("{name}: there is nothing to cache");
    }
    let usd = int(&s.graph, id, "format") == 1;
    let mut file = string(&s.graph, id, "file");
    if file.is_empty() {
        let leaf = s.graph.node(id).map(|n| n.name().to_string()).unwrap_or_default();
        file = project_dir(s, "cache").join(format!("{leaf}.{}", if usd { "usd" } else { "abc" })).to_string_lossy().into_owned();
    }
    // A share of the frames goes to its own file, so tasks never write the same one.
    if frames.is_some() && frames != Some(frame_range(s, id)) {
        let p = Path::new(&file);
        let stem = p.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = p.extension().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        file = p.with_file_name(format!("{stem}.{}-{}.{ext}", number_text(a), number_text(b))).to_string_lossy().into_owned();
    }
    if let Some(dir) = Path::new(&file).parent() {
        std::fs::create_dir_all(dir).map_err(|e| CommandError::new(format!("{name}: {}: {e}", dir.display())))?;
    }
    if usd {
        let was: Vec<NodeId> = s.graph.selection().to_vec();
        s.run("select", json!({"args": objects, "replace": true}))?;
        let r = s.run("mayaUSDExport", json!({"file": file, "selection": true, "frameRange": [a, b], "frameStride": by}));
        let names: Vec<String> = was.iter().map(|&n| s.graph.full_path(n)).collect();
        if names.is_empty() {
            let _ = s.run("select", json!({"clear": true}));
        } else {
            let _ = s.run("select", json!({"args": names, "replace": true}));
        }
        r?;
    } else {
        let roots: String = objects.iter().map(|o| format!(" -root {o}")).collect();
        let job = format!("-frameRange {} {} -step {}{roots} -file {file}", number_text(a), number_text(b), number_text(by));
        s.run("AbcExport", json!({"jobArg": [job]}))?;
    }
    Ok(vec![json!(file)])
}

fn output_run(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let mut names: Vec<String> = a.positional.iter().filter_map(Value::as_str).map(str::to_string).collect();
    if names.is_empty() {
        names = s.graph.selection().iter().map(|&n| s.graph.path(n)).collect();
    }
    if names.is_empty() {
        fail!("outputRun: name the output nodes to run, or select them");
    }
    let frames = match a.get("frames").and_then(Value::as_str) {
        Some(t) => {
            let n: Vec<f64> = t.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            match n.as_slice() {
                [one] => Some((*one, *one, 1.0)),
                [x, y] => Some((*x, y.max(*x), 1.0)),
                [x, y, by] if *by > 0.0 => Some((*x, y.max(*x), *by)),
                _ => fail!("outputRun: -frames takes \"first last\", \"first last step\" or one frame"),
            }
        }
        None => None,
    };
    let mut files = Vec::new();
    for n in names {
        let id = find(&s.graph, &n, &[RENDER_OUT, CACHE_OUT], "an output node")?;
        files.extend(run_output(s, id, frames)?);
    }
    Ok(json!(files))
}

/// One piece of a job: an output node and the frames of it this task does.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub output: String,
    pub first: f64,
    pub last: f64,
    pub by: f64,
}

/// A job's tasks, in order: each output's frames in chunks.
pub fn tasks(s: &mut Session, job: NodeId) -> CmdResult<Vec<Task>> {
    let chunk = int(&s.graph, job, "chunkSize").max(1) as usize;
    let outputs = wired(&s.graph, job, "outputs");
    if outputs.is_empty() {
        fail!("{}: no output is wired into its outputs", s.graph.path(job));
    }
    let mut out = Vec::new();
    for o in outputs {
        if !s.graph.node(o).is_some_and(|n| n.ty().name == RENDER_OUT || n.ty().name == CACHE_OUT) {
            fail!("{}: {} is not an output node", s.graph.path(job), s.graph.path(o));
        }
        let range = frame_range(s, o);
        for part in frames_of(range).chunks(chunk) {
            out.push(Task { output: s.graph.path(o), first: part[0], last: *part.last().unwrap(), by: range.2 });
        }
    }
    Ok(out)
}

fn dispatcher_of(g: &Graph, job: NodeId) -> Option<NodeId> {
    wired(g, job, "dispatcher").into_iter().find(|&d| g.node(d).is_some_and(|n| n.ty().name == DISPATCHER))
}

fn quoted(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:,@+".contains(c)) {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// What a job hands out and how: read once, then every mode words it its own way.
pub struct Plan {
    pub job: String,
    pub mode: String,
    pub count: usize,
    pub program: String,
    pub scene: String,
    pub hosts: Vec<String>,
    pub max_tasks: usize,
    pub queue: String,
    pub image: String,
}

impl Plan {
    /// The command a machine runs for task `index` (a number, or a shell expression that gives one).
    pub fn task_command(&self, index: &str) -> String {
        let mel = format!("computeTask -index {index} {}", self.job);
        format!("{} --batch {} --command \"{mel}\"", quoted(&self.program), quoted(&self.scene))
    }

    fn name(&self) -> String {
        self.job.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>().trim_matches('-').to_string()
    }

    /// The command lines that run the job, for the modes that are command lines: local, hosts, mpi.
    pub fn lines(&self) -> Vec<String> {
        match self.mode.as_str() {
            "hosts" => (0..self.count).map(|i| format!("ssh {} {}", quoted(&self.hosts[i % self.hosts.len()]), quoted(&self.task_command(&i.to_string())))).collect(),
            "mpi" => {
                let ranks = if self.max_tasks > 0 { self.max_tasks } else { self.hosts.len().max(1) }.min(self.count.max(1));
                let hosts = if self.hosts.is_empty() { String::new() } else { format!(" --host {}", quoted(&self.hosts.join(","))) };
                let mel = format!("computeTask -rank {}", self.job);
                vec![format!("mpirun -np {ranks}{hosts} {} --batch {} --command \"{mel}\"", quoted(&self.program), quoted(&self.scene))]
            }
            _ => (0..self.count).map(|i| self.task_command(&i.to_string())).collect(),
        }
    }

    /// The files a queue or cloud mode submits: name and text, then the command that submits them.
    pub fn submission(&self) -> (Vec<(String, String)>, String) {
        let n = self.count;
        let name = self.name();
        let last = n.saturating_sub(1);
        match self.mode.as_str() {
            "slurm" => {
                let partition = if self.queue.is_empty() { String::new() } else { format!("#SBATCH --partition={}\n", self.queue) };
                let limit = if self.max_tasks > 0 { format!("%{}", self.max_tasks) } else { String::new() };
                let text = format!("#!/bin/sh\n#SBATCH --job-name={name}\n#SBATCH --array=0-{last}{limit}\n{partition}#SBATCH --output={name}-%a.log\n{}\n", self.task_command("$SLURM_ARRAY_TASK_ID"));
                (vec![(format!("{name}.sbatch"), text)], format!("sbatch {name}.sbatch"))
            }
            "deadline" => {
                let pool = if self.queue.is_empty() { String::new() } else { format!(" -pool {}", quoted(&self.queue)) };
                let arguments = format!("--batch {} --command \"computeTask -index <STARTFRAME> {}\"", self.scene, self.job);
                (Vec::new(), format!("deadlinecommand -SubmitCommandLineJob -executable {} -arguments {} -frames 0-{last} -chunksize 1 -name {name}{pool}", quoted(&self.program), quoted(&arguments)))
            }
            "awsBatch" => {
                let overrides = json!({"command": ["sh", "-c", self.task_command("${AWS_BATCH_JOB_ARRAY_INDEX:-0}")]});
                let mut job = json!({"jobName": name, "jobQueue": self.queue, "jobDefinition": self.image, "containerOverrides": overrides});
                // An array job needs two tasks or more: one task is a plain job.
                if n > 1 {
                    job["arrayProperties"] = json!({"size": n});
                }
                (vec![(format!("{name}.aws.json"), format!("{}\n", serde_json::to_string_pretty(&job).unwrap_or_default()))], format!("aws batch submit-job --cli-input-json file://{name}.aws.json"))
            }
            "azureBatch" => {
                let tasks: Vec<Value> = (0..n).map(|i| json!({"id": format!("{name}-{i}"), "commandLine": format!("/bin/sh -c {}", quoted(&self.task_command(&i.to_string())))})).collect();
                (vec![(format!("{name}.azure.json"), format!("{}\n", serde_json::to_string_pretty(&json!(tasks)).unwrap_or_default()))], format!("az batch task create --job-id {} --json-file {name}.azure.json", quoted(&self.image)))
            }
            "gcpBatch" => {
                let mut runnable = json!({"script": {"text": self.task_command("$BATCH_TASK_INDEX")}});
                if !self.image.is_empty() {
                    runnable = json!({"container": {"imageUri": self.image, "entrypoint": "/bin/sh", "commands": ["-c", self.task_command("$BATCH_TASK_INDEX")]}});
                }
                let mut group = json!({"taskCount": n, "taskSpec": {"runnables": [runnable]}});
                if self.max_tasks > 0 {
                    group["parallelism"] = json!(self.max_tasks);
                }
                let job = json!({"taskGroups": [group], "logsPolicy": {"destination": "CLOUD_LOGGING"}});
                let location = if self.queue.is_empty() { "us-central1".to_string() } else { self.queue.clone() };
                (vec![(format!("{name}.gcp.json"), format!("{}\n", serde_json::to_string_pretty(&job).unwrap_or_default()))], format!("gcloud batch jobs submit {name} --location {} --config {name}.gcp.json", quoted(&location)))
            }
            "kubernetes" => {
                let parallel = if self.max_tasks > 0 { self.max_tasks } else { n };
                let namespace = if self.queue.is_empty() { String::new() } else { format!("  namespace: {}\n", self.queue) };
                let command = serde_json::to_string(&self.task_command("$JOB_COMPLETION_INDEX")).unwrap_or_default();
                let text = format!(
                    "apiVersion: batch/v1\nkind: Job\nmetadata:\n  name: {name}\n{namespace}spec:\n  completions: {n}\n  parallelism: {parallel}\n  completionMode: Indexed\n  template:\n    spec:\n      restartPolicy: Never\n      containers:\n        - name: aztek\n          image: {}\n          command: [\"/bin/sh\", \"-c\", {command}]\n",
                    serde_json::to_string(&self.image).unwrap_or_default()
                );
                (vec![(format!("{name}.k8s.yaml"), text)], format!("kubectl apply -f {name}.k8s.yaml"))
            }
            _ => (Vec::new(), String::new()),
        }
    }
}

pub fn plan(s: &mut Session, job: NodeId) -> CmdResult<Plan> {
    let count = tasks(s, job)?.len();
    let d = dispatcher_of(&s.graph, job);
    let g = &s.graph;
    let mode = d.map(|d| MODES.get(int(g, d, "mode") as usize).copied().unwrap_or("local")).unwrap_or("local").to_string();
    let get = |attr: &str| d.map(|d| string(g, d, attr)).unwrap_or_default();
    let mut program = get("program");
    if program.is_empty() {
        program = std::env::var("AZTEK_BIN").ok().filter(|p| !p.is_empty()).or_else(|| std::env::current_exe().ok().map(|p| p.to_string_lossy().into_owned())).unwrap_or_else(|| "aztek".into());
    }
    let mut scene = get("scene");
    if scene.is_empty() {
        scene = s.scene_path.clone().unwrap_or_default();
    }
    let name = g.path(job);
    if scene.is_empty() {
        fail!("{name}: save the scene first: the machines that run its tasks open the file");
    }
    let hosts: Vec<String> = get("hosts").split(',').map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).collect();
    if mode == "hosts" && hosts.is_empty() {
        fail!("{name}: its dispatcher's hosts is empty");
    }
    let (queue, image) = (get("queue"), get("image"));
    for (wanted, value, what) in [("awsBatch", &queue, "queue (the job queue)"), ("awsBatch", &image, "image (the job definition)"), ("azureBatch", &image, "image (the Batch job's id)"), ("kubernetes", &image, "image")] {
        if mode == wanted && value.is_empty() {
            fail!("{name}: its dispatcher's {what} is empty");
        }
    }
    Ok(Plan { job: name, mode, count, program, scene, hosts, max_tasks: d.map(|d| int(g, d, "maxTasks").max(0) as usize).unwrap_or(0), queue, image })
}

fn job_arg(s: &Session, a: &aztek_ops::Args, command: &str) -> CmdResult<NodeId> {
    let name = match a.positional.first().and_then(Value::as_str) {
        Some(n) => n.to_string(),
        None => match s.graph.selection().first() {
            Some(&n) => s.graph.path(n),
            None => fail!("{command}: name a job, or select one"),
        },
    };
    find(&s.graph, &name, &[JOB], "a job")
}

fn compute_plan(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let job = job_arg(s, a, "computePlan")?;
    if a.bool("tasks") {
        return Ok(json!(tasks(s, job)?.into_iter().map(|t| format!("{} {} {} {}", t.output, number_text(t.first), number_text(t.last), number_text(t.by))).collect::<Vec<_>>()));
    }
    let p = plan(s, job)?;
    if matches!(p.mode.as_str(), "local" | "hosts" | "mpi") {
        return Ok(json!(p.lines()));
    }
    let (files, submit) = p.submission();
    if let Some(dir) = a.get("write").and_then(Value::as_str) {
        std::fs::create_dir_all(dir).map_err(|e| CommandError::new(format!("computePlan: {dir}: {e}")))?;
        let mut out = Vec::new();
        for (name, text) in &files {
            let path = Path::new(dir).join(name);
            std::fs::write(&path, text).map_err(|e| CommandError::new(format!("computePlan: {}: {e}", path.display())))?;
            out.push(path.to_string_lossy().into_owned());
        }
        out.push(submit);
        return Ok(json!(out));
    }
    let mut out: Vec<String> = files.into_iter().map(|(_, text)| text).collect();
    out.push(submit);
    Ok(json!(out))
}

/// One task, or a rank's share of them, on whatever machine was handed it.
fn compute_task(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let job = job_arg(s, a, "computeTask")?;
    let all = tasks(s, job)?;
    let mine: Vec<usize> = if a.bool("rank") {
        // Under mpirun every rank is this same command: each takes the tasks whose number falls to it.
        let env = |names: &[&str]| names.iter().find_map(|n| std::env::var(n).ok()).and_then(|v| v.parse::<usize>().ok());
        let rank = env(&["OMPI_COMM_WORLD_RANK", "PMIX_RANK", "PMI_RANK"]).unwrap_or(0);
        let size = env(&["OMPI_COMM_WORLD_SIZE", "PMI_SIZE"]).unwrap_or(1).max(1);
        (0..all.len()).filter(|i| i % size == rank).collect()
    } else {
        let Some(i) = a.get("index").and_then(Value::as_i64) else { fail!("computeTask: give -index or -rank") };
        if i < 0 || i as usize >= all.len() {
            fail!("computeTask: {} has tasks 0 to {}", s.graph.path(job), all.len().saturating_sub(1));
        }
        vec![i as usize]
    };
    let mut files = Vec::new();
    for i in mine {
        let t = &all[i];
        let id = find(&s.graph, &t.output, &[RENDER_OUT, CACHE_OUT], "an output node")?;
        files.extend(run_output(s, id, Some((t.first, t.last, t.by)))?);
    }
    Ok(json!(files))
}

/// Runs command lines through the shell, `at_once` at a time. Gives each one's exit code, in order.
fn run_pool(lines: &[String], at_once: usize, log_dir: &Path) -> Vec<i32> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let codes = std::sync::Mutex::new(vec![-1; lines.len()]);
    std::thread::scope(|scope| {
        for _ in 0..at_once.clamp(1, lines.len().max(1)) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if i >= lines.len() {
                    break;
                }
                let log = std::fs::File::create(log_dir.join(format!("task-{i}.log")));
                let mut c = if cfg!(windows) { std::process::Command::new("cmd") } else { std::process::Command::new("sh") };
                c.arg(if cfg!(windows) { "/C" } else { "-c" }).arg(&lines[i]).stdin(std::process::Stdio::null());
                if let Ok(f) = log {
                    if let Ok(g) = f.try_clone() {
                        c.stdout(f).stderr(g);
                    }
                }
                let code = c.status().ok().and_then(|st| st.code()).unwrap_or(-1);
                codes.lock().unwrap()[i] = code;
            });
        }
    });
    codes.into_inner().unwrap()
}

fn compute_run(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let job = job_arg(s, a, "computeRun")?;
    let p = plan(s, job)?;
    // The far side opens the file: what it holds has to be what is here.
    if s.run("file", json!({"query": true, "queried": ["modified"]})).ok().and_then(|v| v.as_bool().or_else(|| v.as_i64().map(|i| i != 0))).unwrap_or(false) && !a.bool("force") {
        fail!("{}: the scene has changes that are not saved: save it, or give -force to run the file as it is on disk", p.job);
    }
    let logs = project_dir(s, "compute").join(p.name());
    std::fs::create_dir_all(&logs).map_err(|e| CommandError::new(format!("computeRun: {}: {e}", logs.display())))?;
    let (lines, at_once) = match p.mode.as_str() {
        "local" => {
            let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
            (p.lines(), if p.max_tasks > 0 { p.max_tasks } else { cores })
        }
        "hosts" => (p.lines(), if p.max_tasks > 0 { p.max_tasks } else { p.hosts.len() }),
        "mpi" => (p.lines(), 1),
        _ => {
            let (files, submit) = p.submission();
            for (name, text) in &files {
                std::fs::write(logs.join(name), text).map_err(|e| CommandError::new(format!("computeRun: {name}: {e}")))?;
            }
            (vec![format!("cd {} && {submit}", quoted(&logs.to_string_lossy()))], 1)
        }
    };
    let codes = run_pool(&lines, at_once, &logs);
    let failed: Vec<String> = codes.iter().enumerate().filter(|(_, c)| **c != 0).map(|(i, c)| format!("{i} (exit {c})")).collect();
    if !failed.is_empty() {
        fail!("{}: {} of {} failed: {}. Logs: {}", p.job, failed.len(), codes.len(), failed.join(", "), logs.display());
    }
    Ok(json!(logs.to_string_lossy()))
}

pub fn register(s: &mut Session) {
    register_types();
    s.register(
        CommandDef::<Session>::new(
            "outputRun",
            "Runs output nodes (azRenderOut, azCacheOut) here: the ones named, or selected. Each runs over its own frames, or over -frames. Returns the files written. Aztek's own.",
            output_run,
        )
        .positional("output nodes")
        .undoable(false)
        .flag(FlagDef::new("frames", "f", ArgType::String, Value::Null, "\"first last\", \"first last step\" or one frame, in place of each node's own.")),
    );
    s.register(
        CommandDef::<Session>::new(
            "computePlan",
            "What running a job (azJob) would do, without doing it: the command lines for local, hosts and mpi; for a queue or cloud mode the submission file's text, then the command that submits it. Aztek's own.",
            compute_plan,
        )
        .positional("job")
        .undoable(false)
        .flag(FlagDef::new("tasks", "t", ArgType::Bool, Value::Null, "The tasks instead: \"output first last step\" each."))
        .flag(FlagDef::new("write", "w", ArgType::String, Value::Null, "A folder to write the submission files into; returns their paths, then the command.")),
    );
    s.register(
        CommandDef::<Session>::new(
            "computeRun",
            "Runs a job (azJob) through its dispatcher and waits: processes here, over ssh, under mpirun, or the queue's or cloud's own submit command. Returns the folder of logs. Aztek's own.",
            compute_run,
        )
        .positional("job")
        .undoable(false)
        .flag(FlagDef::new("force", "f", ArgType::Bool, Value::Null, "Run the file as it is on disk although the scene has unsaved changes.")),
    );
    s.register(
        CommandDef::<Session>::new("computeTask", "One task of a job, as the machine handed it runs it: -index n, or under mpirun -rank for this rank's share. Returns the files written. Aztek's own.", compute_task)
            .positional("job")
            .undoable(false)
            .flag(FlagDef::new("index", "i", ArgType::Int, Value::Null, "Which task, from 0."))
            .flag(FlagDef::new("rank", "r", ArgType::Bool, Value::Null, "This MPI rank's tasks: every task whose number, divided by the number of ranks, leaves this rank.")),
    );
}
