//! follow-voice-user in the real plugin helper: starts clean with its settings read.
use ports_harness::Fake;
#[allow(unused_imports)]
use serde_json::json;

#[test]
fn starts_clean() {
    let fake = Fake::new("follow-voice-user").start();
    fake.assert_clean();
}
