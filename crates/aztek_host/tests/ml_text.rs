//! A text run: the answer is printed in the script history as well as going into `text`, and no file is asked for.
//!
//! No model is downloaded. Each test writes a stand-in: a folder in the layout of a llama text model (`config.json`,
//! `tokenizer.json`, `model.safetensors`) whose weights make it recite one given run of words whatever it is asked.
//! It is a few hundred bytes and is run by the same code as a real model: a worker process, the tokenizer, the network
//! and the sampler. (`aztek_ml::tiny` writes a small model of random weights; this one's answer is known.)

use aztek_host::Core;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Writes a model that recites `words` and stops. The words are tokens: each may be given once.
///
/// One token leads to the next: the embedding is the identity, the one layer adds nothing (its weights are zero) and
/// the head maps each token to the one after it. Anything the prompt says is unknown to the tokenizer, so the answer
/// starts at the first word. With `again`, the last word leads back to the first and the model never stops by itself.
fn reciting_model(name: &str, words: &[&str], again: bool) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-ml-text-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // Tokens: 0 unknown, 1 the stop, then the words. The size is kept even, as the network's positions need it.
    let mut vocab: Vec<String> = vec!["<unk>".into(), "</s>".into()];
    vocab.extend(words.iter().map(|w| w.to_string()));
    if vocab.len() % 2 == 1 {
        vocab.push("<pad>".into());
    }
    let n = vocab.len();
    let tokens: serde_json::Map<String, serde_json::Value> = vocab.iter().enumerate().map(|(i, w)| (w.clone(), serde_json::json!(i))).collect();
    let tokenizer = serde_json::json!({
        "version": "1.0", "truncation": null, "padding": null, "added_tokens": [], "normalizer": null,
        "pre_tokenizer": {"type": "Whitespace"}, "post_processor": null, "decoder": null,
        "model": {"type": "WordLevel", "vocab": tokens, "unk_token": "<unk>"}
    });
    std::fs::write(dir.join("tokenizer.json"), tokenizer.to_string()).unwrap();
    let inner = 2;
    let config = serde_json::json!({
        "model_type": "llama", "hidden_size": n, "intermediate_size": inner, "vocab_size": n, "num_hidden_layers": 1,
        "num_attention_heads": 1, "num_key_value_heads": 1, "rms_norm_eps": 1e-5, "rope_theta": 10000.0,
        "bos_token_id": 0, "eos_token_id": 1, "max_position_embeddings": 4096, "tie_word_embeddings": false
    });
    std::fs::write(dir.join("config.json"), config.to_string()).unwrap();
    let identity: Vec<f32> = (0..n * n).map(|i| if i / n == i % n { 1.0 } else { 0.0 }).collect();
    // head[next][now] = 1: unknown leads to the first word, the last word to the stop (or back to the first).
    let mut head = vec![0.0f32; n * n];
    let last = 1 + words.len();
    for now in 0..n {
        let next = if now == 0 { 2.min(last) } else if now >= 2 && now < last { now + 1 } else if now == last && again && !words.is_empty() { 2 } else { 1 };
        let next = if words.is_empty() { 1 } else { next };
        head[next * n + now] = 1.0;
    }
    let layer = "model.layers.0";
    let tensors: Vec<(String, Vec<usize>, Vec<f32>)> = vec![
        ("model.embed_tokens.weight".into(), vec![n, n], identity),
        (format!("{layer}.self_attn.q_proj.weight"), vec![n, n], vec![0.0; n * n]),
        (format!("{layer}.self_attn.k_proj.weight"), vec![n, n], vec![0.0; n * n]),
        (format!("{layer}.self_attn.v_proj.weight"), vec![n, n], vec![0.0; n * n]),
        (format!("{layer}.self_attn.o_proj.weight"), vec![n, n], vec![0.0; n * n]),
        (format!("{layer}.mlp.gate_proj.weight"), vec![inner, n], vec![0.0; inner * n]),
        (format!("{layer}.mlp.up_proj.weight"), vec![inner, n], vec![0.0; inner * n]),
        (format!("{layer}.mlp.down_proj.weight"), vec![n, inner], vec![0.0; n * inner]),
        (format!("{layer}.input_layernorm.weight"), vec![n], vec![1.0; n]),
        (format!("{layer}.post_attention_layernorm.weight"), vec![n], vec![1.0; n]),
        ("model.norm.weight".into(), vec![n], vec![1.0; n]),
        ("lm_head.weight".into(), vec![n, n], head),
    ];
    let mut header = serde_json::Map::new();
    let mut data: Vec<u8> = Vec::new();
    for (name, shape, values) in &tensors {
        let start = data.len();
        for v in values {
            data.extend_from_slice(&v.to_le_bytes());
        }
        header.insert(name.clone(), serde_json::json!({"dtype": "F32", "shape": shape, "data_offsets": [start, data.len()]}));
    }
    let mut head_text = serde_json::Value::Object(header).to_string().into_bytes();
    while head_text.len() % 8 != 0 {
        head_text.push(b' ');
    }
    let mut file = (head_text.len() as u64).to_le_bytes().to_vec();
    file.extend(head_text);
    file.extend(data);
    std::fs::write(dir.join("model.safetensors"), file).unwrap();
    dir
}

/// Sees to it that the worker program that does the runs is where the host looks for it: cargo builds it the first
/// time a test here needs it, unless `AZTEK_ML_WORKER` names one.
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

fn slashes(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// A model node and a question wired to it.
fn ask(c: &mut Core, model: &str, node: &str, dir: &Path) {
    worker();
    c.mel_checked(&format!(
        "createNode -n {model} azModel; setAttr -type \"string\" {model}.file \"{}\"; createNode -n {node} azInfer; connectAttr {model}.message {node}.model[0]; \
         setAttr -type \"string\" {node}.prompt \"Name three kinds of joint in a character rig.\";",
        slashes(dir)
    ))
    .unwrap();
}

/// The history lines not read yet, as text.
fn lines(c: &mut Core) -> Vec<String> {
    c.take_log().as_array().unwrap().iter().map(|l| l["text"].as_str().unwrap().to_string()).collect()
}

fn text(c: &mut Core, plug: &str) -> String {
    c.mel_checked(&format!("getAttr {plug}")).unwrap().as_str().unwrap_or("").to_string()
}

/// Idle steps, as the shell makes them, until `done` or a minute. Returns every history line written meanwhile.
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
        assert!(start.elapsed().as_secs() < 60, "still waiting; said so far: {all:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

const JOINTS: &[&str] = &["Hinge,", "ball", "and", "universal."];

#[test]
fn the_stand_in_reads_as_a_text_model_that_runs() {
    let dir = reciting_model("reads", JOINTS, false);
    let mut c = Core::new();
    ask(&mut c, "readsModel", "readsAsk", &dir);
    let info: Vec<String> = c.mel_checked("modelLoad readsModel").unwrap().as_array().unwrap().iter().map(|l| l.as_str().unwrap().to_string()).collect();
    for want in ["kind=text", "architecture=llama", "format=safetensors", "runnable=true"] {
        assert!(info.contains(&want.to_string()), "{want} not in {info:?}");
    }
}

#[test]
fn an_answer_waited_for_is_printed_with_the_nodes_name() {
    let dir = reciting_model("waited", JOINTS, false);
    let mut c = Core::new();
    ask(&mut c, "waitedModel", "waitedAsk", &dir);
    lines(&mut c);
    let answer = c.mel_checked("mlRun -wait waitedAsk").unwrap();
    assert_eq!(answer, "Hinge, ball and universal.");
    let said = lines(&mut c);
    assert_eq!(said.iter().filter(|l| *l == "// waitedAsk: Hinge, ball and universal. //").count(), 1, "{said:?}");
    assert_eq!(text(&mut c, "waitedAsk.text"), "Hinge, ball and universal.");
    assert_eq!(text(&mut c, "waitedAsk.status"), "done");
    // Asked again, it is said again: each run prints its answer.
    c.mel_checked("mlRun -wait waitedAsk").unwrap();
    let said = lines(&mut c);
    assert_eq!(said.iter().filter(|l| *l == "// waitedAsk: Hinge, ball and universal. //").count(), 1, "{said:?}");
}

#[test]
fn the_run_button_prints_the_answer_from_the_idle_step() {
    let dir = reciting_model("button", JOINTS, false);
    let mut c = Core::new();
    ask(&mut c, "buttonModel", "buttonAsk", &dir);
    lines(&mut c);
    // What Run beside the node does: the command with no -wait, and nothing after it but the shell's idle steps.
    assert_eq!(c.mel_checked("mlRun buttonAsk").unwrap(), "running");
    let said = idle_until(&mut c, |c| text(c, "buttonAsk.status") == "done");
    assert_eq!(said.iter().filter(|l| *l == "// buttonAsk: Hinge, ball and universal. //").count(), 1, "{said:?}");
    assert_eq!(text(&mut c, "buttonAsk.text"), "Hinge, ball and universal.");
    // Nothing more is said afterwards: not by further idle steps, not by a poll.
    c.idle();
    c.mel_checked("mlPoll").unwrap();
    c.idle();
    let after = lines(&mut c);
    assert!(!after.iter().any(|l| l.starts_with("// buttonAsk:")), "{after:?}");
}

#[test]
fn an_answer_of_several_lines_is_a_comment_line_each() {
    let dir = reciting_model("several", &["Hinge:", "elbows.", "\n", "\n\n", "Ball:", "shoulders."], false);
    let mut c = Core::new();
    ask(&mut c, "severalModel", "severalAsk", &dir);
    lines(&mut c);
    c.mel_checked("mlRun -wait severalAsk").unwrap();
    // The words are joined by spaces, so the answer is "Hinge: elbows. \n \n\n Ball: shoulders.": four lines, two of
    // them blank, and the last keeps the space it starts with.
    let said: Vec<String> = lines(&mut c).into_iter().filter(|l| l.starts_with("// severalAsk:")).collect();
    assert_eq!(said, vec!["// severalAsk: Hinge: elbows. //", "// severalAsk: //", "// severalAsk: //", "// severalAsk:  Ball: shoulders. //"]);
    assert!(text(&mut c, "severalAsk.text").contains('\n'));
}

#[test]
fn a_model_that_writes_nothing_says_so() {
    let dir = reciting_model("nothing", &[], false);
    let mut c = Core::new();
    ask(&mut c, "nothingModel", "nothingAsk", &dir);
    lines(&mut c);
    assert_eq!(c.mel_checked("mlRun -wait nothingAsk").unwrap(), "");
    let said = lines(&mut c);
    assert!(said.contains(&"// nothingAsk: the model wrote nothing //".to_string()), "{said:?}");
    assert_eq!(text(&mut c, "nothingAsk.status"), "done");
}

#[test]
fn a_text_run_asks_for_no_output_file_and_writes_none() {
    let dir = reciting_model("nofile", JOINTS, false);
    // A project of this test's own, so anything written for the run would be seen.
    let project = std::env::temp_dir().join(format!("aztek-ml-text-{}-project", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(&project).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("workspace -openWorkspace \"{}\";", slashes(&project))).unwrap();
    ask(&mut c, "nofileModel", "nofileAsk", &dir);
    // outputFile empty, as the node is made.
    assert_eq!(text(&mut c, "nofileAsk.outputFile"), "");
    assert_eq!(c.mel_checked("mlRun -wait nofileAsk").unwrap(), "Hinge, ball and universal.");
    assert_eq!(text(&mut c, "nofileAsk.outputFile"), "", "the run sets no file");
    // A file named where nothing can be written changes nothing either: text reads no outputFile.
    c.mel_checked("setAttr -type \"string\" nofileAsk.outputFile \"/nowhere/at/all/answer.png\";").unwrap();
    assert_eq!(c.mel_checked("mlRun -wait nofileAsk").unwrap(), "Hinge, ball and universal.");
    let written: Vec<PathBuf> = std::fs::read_dir(&project).unwrap().flatten().map(|e| e.path()).filter(|p| p.join("ml").exists() || p.extension().is_some_and(|x| x == "png")).collect();
    assert!(written.is_empty(), "{written:?}");
    assert!(!project.join("images").join("ml").exists());
    assert!(!Path::new("/nowhere").exists());
    let _ = std::fs::remove_dir_all(project);
}

#[test]
fn a_node_deleted_while_it_runs_has_no_answer_said() {
    // A model that never stops, so the run lasts as long as maxTokens lets it.
    let dir = reciting_model("deleted", JOINTS, true);
    let mut c = Core::new();
    ask(&mut c, "deletedModel", "deletedAsk", &dir);
    c.mel_checked("setAttr deletedAsk.maxTokens 4000;").unwrap();
    lines(&mut c);
    assert_eq!(c.mel_checked("mlRun deletedAsk").unwrap(), "running");
    c.mel_checked("delete deletedAsk;").unwrap();
    let said = idle_until(&mut c, |c| c.mel_checked("mlPoll").unwrap().as_array().unwrap().is_empty());
    // The run was the node's: its worker is ended, and no answer of a node that is not there is printed.
    assert!(!said.iter().any(|l| l.starts_with("// deletedAsk: ")), "{said:?}");
    assert_eq!(c.mel_checked("ls -type azInfer").unwrap().as_array().map_or(0, |a| a.len()), 0);
    c.mel_checked("polyCube -n afterTheRun;").unwrap();
}

#[test]
fn a_new_scene_while_it_runs_harms_nothing() {
    let dir = reciting_model("newscene", JOINTS, true);
    let mut c = Core::new();
    ask(&mut c, "newsceneModel", "newsceneAsk", &dir);
    c.mel_checked("setAttr newsceneAsk.maxTokens 400;").unwrap();
    assert_eq!(c.mel_checked("mlRun newsceneAsk").unwrap(), "running");
    c.mel_checked("file -f -new;").unwrap();
    idle_until(&mut c, |c| c.mel_checked("mlPoll").unwrap().as_array().unwrap().is_empty());
    assert_eq!(c.mel_checked("ls -type azInfer").unwrap().as_array().map_or(0, |a| a.len()), 0);
}

#[test]
fn a_long_answer_is_printed_whole_on_its_line() {
    let dir = reciting_model("long", JOINTS, true);
    let mut c = Core::new();
    ask(&mut c, "longModel", "longAsk", &dir);
    c.mel_checked("setAttr longAsk.maxTokens 2000;").unwrap();
    lines(&mut c);
    let answer = c.mel_checked("mlRun -wait longAsk").unwrap();
    let answer = answer.as_str().unwrap().to_string();
    assert_eq!(answer.split_whitespace().count(), 2000);
    let said = lines(&mut c);
    assert!(said.contains(&format!("// longAsk: {answer} //")), "{} lines", said.len());
}

#[test]
fn a_run_that_fails_prints_no_answer() {
    let dir = reciting_model("fails", JOINTS, false);
    // Weights cut short: the header promises more than the file holds.
    let weights = dir.join("model.safetensors");
    let bytes = std::fs::read(&weights).unwrap();
    std::fs::write(&weights, &bytes[..bytes.len() - 64]).unwrap();
    let mut c = Core::new();
    ask(&mut c, "failsModel", "failsAsk", &dir);
    lines(&mut c);
    assert!(c.mel_checked("mlRun -wait failsAsk").is_err());
    let said = lines(&mut c);
    assert!(!said.iter().any(|l| l.starts_with("// failsAsk:")), "{said:?}");
    assert!(text(&mut c, "failsAsk.status").starts_with("failed: "), "{}", text(&mut c, "failsAsk.status"));
    // The scene is as it was and the next command runs.
    assert_eq!(text(&mut c, "failsAsk.text"), "");
    c.mel_checked("polyCube -n afterTheFailure;").unwrap();
}

#[test]
fn a_locked_answer_does_not_lose_another_nodes_result() {
    let dir = reciting_model("locked", JOINTS, false);
    let mut c = Core::new();
    ask(&mut c, "lockedModel", "lockedAsk", &dir);
    c.mel_checked("createNode -n openAsk azInfer; connectAttr lockedModel.message openAsk.model[0]; setAttr -type \"string\" openAsk.prompt \"And again?\"; setAttr -lock true lockedAsk.text;").unwrap();
    lines(&mut c);
    c.mel_checked("mlRun lockedAsk; mlRun openAsk;").unwrap();
    // Two workers run side by side and either can be through first: both are waited for.
    let said = idle_until(&mut c, |c| text(c, "openAsk.status") == "done" && text(c, "lockedAsk.status") != "running");
    // Both answers are said; the one that could not be written is an error line, and the other node has its text.
    assert!(said.contains(&"// lockedAsk: Hinge, ball and universal. //".to_string()), "{said:?}");
    assert!(said.contains(&"// openAsk: Hinge, ball and universal. //".to_string()), "{said:?}");
    assert_eq!(text(&mut c, "openAsk.text"), "Hinge, ball and universal.");
    assert_eq!(text(&mut c, "lockedAsk.text"), "");
}
