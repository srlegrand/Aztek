//! Unbind Skin option box: setup and callback.
use aztek_host::Core;
use serde_json::json;
fn ok(c: &mut Core, s: &str) -> serde_json::Value { c.mel_checked(s).unwrap_or_else(|e| panic!("{s}: {e}")) }
#[test]
fn the_detach_options_round_trip() {
    let mut c = Core::new();
    ok(&mut c, "source performDetachSkin; performDetachSkin 1;");
    assert_eq!(ok(&mut c, "control -exists detachSkinHistory;"), json!(true));
    ok(&mut c, "detachSkinSetup(\"detachSkinOptionsLayout\", 1);");
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select detachSkinHistory;"), json!(1));
    ok(&mut c, "radioButtonGrp -e -select 3 detachSkinHistory; checkBoxGrp -e -v1 0 detachSkinRemoveColors; detachSkinCallback(\"detachSkinOptionsLayout\", 0);");
    assert_eq!(ok(&mut c, "optionVar -q detachSkinHistory;"), json!(3));
    assert_eq!(ok(&mut c, "optionVar -q detachSkinRemoveColors;"), json!(0));
    let cmd = ok(&mut c, "performDetachSkin 2;");
    assert!(cmd.as_str().unwrap().contains("\"3\",\"0\""), "{cmd}");
}
