//! manipPivot's reset mode: the centre-pivot or zero-pivot choice the pivot reset reads.

use aztek_host::Core;
use serde_json::json;

#[test]
fn the_reset_mode_is_stored_and_queried() {
    let mut c = Core::new();
    assert_eq!(c.mel_checked("manipPivot -q -resetMode;").unwrap(), json!(0));
    c.mel_checked("manipPivot -e -resetMode 1;").unwrap();
    assert_eq!(c.mel_checked("manipPivot -q -resetMode;").unwrap(), json!(1));
}
