//! The first slice of issue 1882: the obsolete callbacks, the run-up wrappers, the graph-editor
//! option procedures, key scaling/snapping and the small UI helpers.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn strs(c: &mut Core, src: &str) -> Vec<String> {
    ok(c, src)
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn nums(c: &mut Core, src: &str) -> Vec<f64> {
    ok(c, src)
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default()
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn the_retired_birail_callbacks_warn_and_leave_the_scene_alone() {
    let mut c = Core::new();
    ok(&mut c, "source dpBirailProperties; source dpBirailValues; source dpBirailHistoryAttributes; source dpBirailHistoryLink; source dpBirailHistoryReset;");
    ok(&mut c, "dpBirailProperties();");
    ok(&mut c, "dpBirailValues(\"birailTool\");");
    ok(&mut c, "dpBirailHistoryAttributes(\"parent\", \"birail1\");");
    ok(&mut c, "dpBirailHistoryLink(\"parent\", \"birail1\");");
    assert_eq!(ok(&mut c, "dpBirailHistoryReset(\"parent\", \"birail1\", \"widget\");"), json!(""));
    assert_eq!(ok(&mut c, "objExists birail1;"), json!(false));
}

#[test]
fn the_drag_payload_names_the_deformer_reorder_callback() {
    let mut c = Core::new();
    ok(&mut c, "source dragDeformersReorder;");
    assert_eq!(strs(&mut c, "`dragDeformersReorder(\"node\", 10, 20, 0)`;"), vec!["deformersReorder".to_string()]);
}

#[test]
fn the_obsolete_runup_is_reported_and_the_two_runup_helpers_run() {
    let mut c = Core::new();
    ok(&mut c, "source dynRunupAndCache; source dynRunup; source dynRunupForBatchRender;");
    assert_eq!(int(&mut c, "dynRunupAndCache();"), 1);
    assert_eq!(int(&mut c, "dynRunup(12);"), 1);
    ok(&mut c, "polyCube -n runupCube; dynRunupForBatchRender();");
    assert_eq!(ok(&mut c, "objExists runupCube;"), json!(true));
}

#[test]
fn the_body_part_toggle_keeps_the_selection() {
    let mut c = Core::new();
    ok(&mut c, "source doToggleAutoActivateBodyPart; sphere -n body; select -r body;");
    ok(&mut c, "doToggleAutoActivateBodyPart();");
    assert_eq!(strs(&mut c, "`ls -sl`;"), vec!["body".to_string()]);
}

#[test]
fn the_custom_filter_flag_is_returned() {
    let mut c = Core::new();
    ok(&mut c, "source filterUICustomFiltersLoaded;");
    assert_eq!(int(&mut c, "filterUICustomFiltersLoaded();"), 0);
    ok(&mut c, "global int $gFilterUICustomFiltersLoaded; $gFilterUICustomFiltersLoaded = 1;");
    assert_eq!(int(&mut c, "filterUICustomFiltersLoaded();"), 1);
}

#[test]
fn the_max_distance_switch_enables_and_dims_the_slider() {
    let mut c = Core::new();
    ok(&mut c, "source dynMaxDistance;");
    ok(&mut c, "window maxDistWindow; columnLayout maxDistColumn; floatSliderGrp maxDistSlider;");
    ok(&mut c, "dynMaxDistance(\"maxDistColumn\", \"maxDistSlider\", 0);");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -enable maxDistSlider;"), json!(false));
    ok(&mut c, "dynMaxDistance(\"maxDistColumn\", \"maxDistSlider\", 1);");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -enable maxDistSlider;"), json!(true));
}

#[test]
fn scaling_keys_moves_the_keys_around_the_time_pivot() {
    let mut c = Core::new();
    ok(&mut c, "source doScaleKeyArgList;");
    ok(&mut c, "polyCube -n scaleBox; setKeyframe -t 1 -v 0 scaleBox.tx; setKeyframe -t 10 -v 4 scaleBox.tx; select -r scaleBox;");
    let args = "\"1\",\"\",\"1\",\"0\",\"20\",\"2\",\"0\",\"1\",\"0\",\"none\",\"0\",\"0\",\"0\",\"0\",\"animationList\",\"1\",\"noOptions\",\"0\",\"0\",\"0\",\"1\"";
    let rc = int(&mut c, &format!("doScaleKeyArgList(\"4\", {{{args}}});"));
    assert!(rc > 0, "scaleKey reported {rc}");
    assert_eq!(nums(&mut c, "`keyframe -q -tc scaleBox.tx`;"), vec![2.0, 20.0]);
    assert_eq!(int(&mut c, "`keyframe -q -kc scaleBox.tx`;"), 2);
}

#[test]
fn snapping_keys_uses_the_time_multiple() {
    let mut c = Core::new();
    ok(&mut c, "source doSnapKeyArgList;");
    ok(&mut c, "polyCube -n snapBox; setKeyframe -t 1 -v 0 snapBox.tx; setKeyframe -t 12 -v 4 snapBox.tx; select -r snapBox;");
    let args = "\"0\",\"none\",\"0\",\"0\",\"0\",\"0\",\"1\",\"\",\"1\",\"0\",\"5\",\"1\",\"0\",\"animationList\",\"noOptions\",\"0\",\"0\",\"1\"";
    ok(&mut c, &format!("doSnapKeyArgList(\"3\", {{{args}}});"));
    let times = nums(&mut c, "`keyframe -q -tc snapBox.tx`;");
    assert_eq!(times, vec![0.0, 10.0]);
}

#[test]
fn a_sound_import_returns_the_audio_node() {
    let mut c = Core::new();
    // A mono, 8-bit, 8 kHz WAV with one sample.
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&37u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&1u32.to_le_bytes());
    wav.push(128);
    std::fs::write("/tmp/aztek_issue1882_sound.wav", wav).unwrap();
    ok(&mut c, "source doSoundImportArgList; global string $gPlayBackSlider; $gPlayBackSlider = \"\";");
    let node = ok(&mut c, "doSoundImportArgList(\"1\", {\"/tmp/aztek_issue1882_sound.wav\", \"0\"});");
    let name = node.as_str().unwrap_or("").to_string();
    assert!(!name.is_empty(), "no sound node: {node}");
    assert_eq!(ok(&mut c, &format!("objExists {name};")), json!(true));
    assert_eq!(ok(&mut c, "size(`ls -type audio`);"), json!(1));
}

#[test]
fn the_graph_editor_option_procedures_edit_an_editor() {
    let mut c = Core::new();
    ok(&mut c, "source doShowBufferCurvesArgList; source doShowResultsArgList; source doStackedCurvesArgList;");
    ok(&mut c, "window graphOptWindow; animCurveEditor graphOptEditor;");
    ok(&mut c, "doShowBufferCurvesArgList(\"1\", {\"1\", \"graphOptEditor\"});");
    assert_eq!(ok(&mut c, "animCurveEditor -q -showBufferCurves graphOptEditor;"), json!(true));
    ok(&mut c, "doShowResultsArgList(\"1\", {\"1\", \"8\", \"interactive\", \"graphOptEditor\"});");
    assert_eq!(ok(&mut c, "animCurveEditor -q -showResults graphOptEditor;"), json!(true));
    ok(&mut c, "doStackedCurvesArgList(\"1\", {\"0\", \"10\", \"2\", \"graphOptEditor\"});");
    assert_eq!(ok(&mut c, "animCurveEditor -q -stackedCurves graphOptEditor;"), json!(true));
}
