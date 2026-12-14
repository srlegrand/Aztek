//! The Machine Learning context: model nodes, the learned deformer, and (when models are on disk) real runs.
//!
//! The runs need models nobody packages. Point AZTEK_TEST_MODELS at a models folder that has them (`modelFetch -wait`
//! fills one) and they run; without it they are skipped and say so.

use aztek_host::context_graph::network;
use aztek_host::Core;
use serde_json::{json, Value};

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn point(c: &mut Core, name: &str) -> [f64; 3] {
    let v = c.mel_checked(&format!("xform -q -ws -t {name}")).unwrap();
    let a = v.as_array().unwrap();
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The learned deformer is trained by the worker program: sees to it that it is where the host looks for it, beside
/// the test programs' folder, unless `AZTEK_ML_WORKER` names one.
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

/// Two copies of one skinned tube. The slow one also has a cluster that bulges it as the joint bends.
fn tubes(c: &mut Core) {
    worker();
    c.mel_checked(
        "select -cl; joint -n root -p 0 -2 0; joint -n mid -p 0 0 0; joint -n tip -p 0 2 0; \
         polyCylinder -n fast -h 4 -sy 6 -sx 8 -r 0.5; skinCluster root mid tip fast; \
         polyCylinder -n slow -h 4 -sy 6 -sx 8 -r 0.5; skinCluster root mid tip slow; \
         select -r slow.vtx[16:39]; cluster -n bulge; \
         playbackOptions -min 1 -max 29; \
         setKeyframe -t 1 -v 0 mid.rz; setKeyframe -t 15 -v 70 mid.rz; setKeyframe -t 29 -v 0 mid.rz; \
         setKeyframe -t 1 -v 0 bulgeHandle.tx; setKeyframe -t 15 -v 0.8 bulgeHandle.tx; setKeyframe -t 29 -v 0 bulgeHandle.tx; \
         keyTangent -itt linear -ott linear mid.rz bulgeHandle.tx;",
    )
    .unwrap();
}

#[test]
fn a_learned_deformer_stands_in_for_the_slow_one() {
    let mut c = Core::new();
    tubes(&mut c);
    c.mel_checked("currentTime 8;").unwrap();
    let before = apart(point(&mut c, "fast.vtx[20]"), point(&mut c, "slow.vtx[20]"));
    assert!(before > 0.1, "the slow mesh bulges where the fast one does not: {before}");
    let file = std::env::temp_dir().join(format!("aztek-ml-deformer-{}.safetensors", std::process::id()));
    let r = c.mel_checked(&format!("mlDeformerTrain -file \"{}\" fast slow root", file.to_string_lossy().replace('\\', "/"))).unwrap();
    let got = r.as_array().unwrap();
    assert_eq!(got[0], "mlDeformer1");
    assert!(got[1].as_f64().unwrap() < 0.01, "error on the learned poses: {}", got[1]);
    assert_eq!(got[2].as_i64().unwrap(), 29);
    // At every frame, the fast mesh is now where the slow one is: one learned, one it never saw exactly (a half frame).
    for frame in ["8", "15", "22.5"] {
        c.mel_checked(&format!("currentTime {frame};")).unwrap();
        for v in [0, 20, 30, 39] {
            let d = apart(point(&mut c, &format!("fast.vtx[{v}]")), point(&mut c, &format!("slow.vtx[{v}]")));
            assert!(d < 0.03, "frame {frame} vertex {v}: {d} apart");
        }
    }
    // The envelope turns it off, and the model file reads as a deformer through the one model node.
    c.mel_checked("currentTime 8; setAttr mlDeformer1.envelope 0;").unwrap();
    assert!(apart(point(&mut c, "fast.vtx[20]"), point(&mut c, "slow.vtx[20]")) > 0.1);
    c.mel_checked(&format!("createNode -n trained azModel; setAttr -type \"string\" trained.file \"{}\";", file.to_string_lossy().replace('\\', "/"))).unwrap();
    let lines = strings(&c.mel_checked("modelLoad trained").unwrap());
    assert!(lines.contains(&"kind=deformer".to_string()) && lines.contains(&"architecture=pose-mlp".to_string()), "{lines:?}");
    assert_eq!(c.mel_checked("getAttr trained.kind").unwrap(), "deformer");
    // One undo takes the deformer off again.
    c.mel_checked("setAttr mlDeformer1.envelope 1; undo; undo; undo; undo;").unwrap();
    let _ = std::fs::remove_file(file);
}

#[test]
fn a_learned_deformer_comes_back_from_a_saved_scene() {
    let mut c = Core::new();
    tubes(&mut c);
    c.mel_checked("mlDeformerTrain fast slow root;").unwrap();
    c.mel_checked("currentTime 15;").unwrap();
    let want = point(&mut c, "fast.vtx[20]");
    let scene = std::env::temp_dir().join(format!("aztek-ml-scene-{}.ma", std::process::id()));
    let path = scene.to_string_lossy().replace('\\', "/");
    c.mel_checked(&format!("file -rename \"{path}\"; file -type \"mayaAscii\"; file -save;")).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("file -f -o \"{path}\"; currentTime 15;")).unwrap();
    assert_eq!(strings(&c.mel_checked("ls -type azMLDeformer").unwrap()), vec!["mlDeformer1"]);
    let d = apart(point(&mut c, "fast.vtx[20]"), want);
    assert!(d < 1e-4, "{d} from where it was saved");
    let _ = std::fs::remove_file(scene);
}

#[test]
fn the_training_says_what_is_wrong_with_what_it_is_given() {
    let mut c = Core::new();
    tubes(&mut c);
    c.mel_checked("polyCube -n box;").unwrap();
    assert!(c.mel_checked("mlDeformerTrain fast box root").unwrap_err().contains("the same mesh"));
    assert!(c.mel_checked("mlDeformerTrain fast fast root").unwrap_err().contains("are the same"));
    assert!(c.mel_checked("mlDeformerTrain fast slow box").unwrap_err().contains("not a joint"));
    assert!(c.mel_checked("mlDeformerTrain fast slow").is_err());
}

#[test]
fn the_catalog_and_the_model_nodes_show_in_the_context() {
    let mut c = Core::new();
    let lines = strings(&c.mel_checked("modelCatalog").unwrap());
    assert!(lines.len() >= 3 && lines.iter().all(|l| l.split('|').count() == 7), "{lines:?}");
    assert!(lines.iter().any(|l| l.starts_with("smollm2-135m|")));
    c.mel_checked("createNode -n llm azModel; setAttr -type \"string\" llm.source \"smollm2-135m\"; createNode -n ask azInfer; connectAttr llm.message ask.model[0];").unwrap();
    let v = network(&c, &json!({"context": "ml"}).to_string());
    let node = |id: &str| v["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).unwrap().clone();
    assert_eq!(node("llm")["info"], "smollm2-135m: not fetched");
    assert_eq!(node("llm")["actions"][0], json!(["Download", "modelFetch -node llm"]));
    assert_eq!(node("ask")["actions"][0], json!(["Run", "mlRun ask"]));
    assert!(v["wires"].as_array().unwrap().iter().any(|w| w[0] == "llm" && w[1] == "ask"));
    assert!(v["tools"].as_array().unwrap().iter().any(|t| t[0] == "Download a Model" && t[1].as_str().unwrap().contains("Apache-2.0")));
    assert_eq!(v["contexts"].as_array().unwrap().iter().find(|x| x[0] == "ml").unwrap()[1], "Machine Learning");
    // Nothing runs without a model, a prompt, or a model this build has a runner for.
    assert!(c.mel_checked("mlRun -wait ask").unwrap_err().contains("its file is empty"));
    assert!(c.mel_checked("modelFetch -wait not-a-model").unwrap_err().contains("not in modelCatalog"));
}

fn test_models() -> Option<String> {
    let dir = std::env::var("AZTEK_TEST_MODELS").ok().filter(|d| !d.is_empty());
    if dir.is_none() {
        eprintln!("skipped: set AZTEK_TEST_MODELS to a models folder to run a real model");
    }
    dir
}

#[test]
fn a_text_model_answers() {
    let Some(models) = test_models() else { return };
    std::env::set_var("AZTEK_MODELS", &models);
    let mut c = Core::new();
    c.mel_checked("createNode -n llm azModel; setAttr -type \"string\" llm.source \"smollm2-135m\";").unwrap();
    // Already on disk, the fetch is a look and no more.
    c.mel_checked("modelFetch -wait -node llm").unwrap();
    assert_eq!(c.mel_checked("getAttr llm.kind").unwrap(), "text");
    assert_eq!(c.mel_checked("getAttr llm.architecture").unwrap(), "llama");
    c.mel_checked("createNode -n ask azInfer; connectAttr llm.message ask.model[0]; setAttr ask.maxTokens 24; setAttr -type \"string\" ask.prompt \"What is the capital of France? Answer in one word.\";").unwrap();
    let answer = c.mel_checked("mlRun -wait ask").unwrap();
    let answer = answer.as_str().unwrap();
    assert!(answer.contains("Paris"), "{answer}");
    assert_eq!(c.mel_checked("getAttr ask.text").unwrap().as_str().unwrap(), answer);
    assert_eq!(c.mel_checked("getAttr ask.status").unwrap(), "done");
    // The same seed and no temperature: the same answer.
    assert_eq!(c.mel_checked("mlRun -wait ask").unwrap().as_str().unwrap(), answer);
}

#[test]
fn a_run_in_the_background_comes_back_through_the_poll() {
    let Some(models) = test_models() else { return };
    std::env::set_var("AZTEK_MODELS", &models);
    let mut c = Core::new();
    c.mel_checked("createNode -n llm azModel; setAttr -type \"string\" llm.source \"smollm2-135m\"; modelFetch -wait -node llm; createNode -n ask azInfer; connectAttr llm.message ask.model[0]; setAttr ask.maxTokens 8; setAttr -type \"string\" ask.prompt \"Say hello.\";").unwrap();
    assert_eq!(c.mel_checked("mlRun ask").unwrap(), "running");
    assert!(c.mel_checked("mlRun ask").is_err(), "one run of a node at a time");
    let start = std::time::Instant::now();
    loop {
        let going = strings(&c.mel_checked("mlPoll").unwrap());
        if going.is_empty() {
            break;
        }
        assert!(start.elapsed().as_secs() < 300, "still going: {going:?}");
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    assert_eq!(c.mel_checked("getAttr ask.status").unwrap(), "done");
    assert!(!c.mel_checked("getAttr ask.text").unwrap().as_str().unwrap().is_empty());
}

#[test]
fn a_picture_model_writes_a_picture() {
    let Some(models) = test_models() else { return };
    let folder = std::path::Path::new(&models).join("stable-diffusion-v1-5--stable-diffusion-v1-5");
    if !folder.join("unet").is_dir() {
        eprintln!("skipped: no Stable Diffusion 1.x model in AZTEK_TEST_MODELS");
        return;
    }
    let out = std::env::temp_dir().join(format!("aztek-ml-picture-{}.png", std::process::id()));
    let mut c = Core::new();
    c.mel_checked(&format!(
        "createNode -n sd azModel; setAttr -type \"string\" sd.file \"{}\"; createNode -n paint azInfer; connectAttr sd.message paint.model[0]; \
         setAttr paint.width 128; setAttr paint.height 128; setAttr paint.steps 2; setAttr -type \"string\" paint.prompt \"red bricks\"; setAttr -type \"string\" paint.outputFile \"{}\";",
        folder.to_string_lossy().replace('\\', "/"),
        out.to_string_lossy().replace('\\', "/")
    ))
    .unwrap();
    let file = c.mel_checked("mlRun -wait paint").unwrap();
    assert_eq!(c.mel_checked("getAttr sd.kind").unwrap(), "image");
    let bytes = std::fs::read(file.as_str().unwrap()).unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    assert!(bytes.len() > 1000);
    let _ = std::fs::remove_file(out);
}
