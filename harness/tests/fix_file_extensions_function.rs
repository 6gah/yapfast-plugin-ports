//! Fix File Extensions, function pass: the renamed attachment is what the host uploads.
use ports_harness::{Fake, real};
use serde_json::json;

#[test]
fn the_hook_returns_the_attachment_with_only_the_name_changed() {
    let mut fake = Fake::new("fix-file-extensions").start();
    for room in [real::room(real::GUILD, real::CHANNEL), real::dm_room(real::DM_CHANNEL)] {
        let outcome = fake.upload(&room, "Holiday.Clip.AVI", 123_456, 5);
        let attachment = &outcome["changed"]["attachment"];
        assert_eq!(attachment["name"], "Holiday.Clip.mp4", "{outcome}");
        assert_eq!(attachment["room"], json!(room));
        assert_eq!(attachment["bytes"], 123_456);
        assert_eq!(attachment["upload"], 5);
    }
    // Names that must not change.
    for name in ["cat.png", "noext", "archive.tar.gz", ".hidden", "clip.mp4"] {
        assert_eq!(fake.upload(&real::room(real::GUILD, real::CHANNEL), name, 1, 6), json!("unchanged"), "{name}");
    }
    fake.assert_clean();
}

#[test]
fn settings_switch_the_defaults_and_own_rules() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut off = Fake::new("fix-file-extensions").setting("defaults", json!(false)).start();
    assert_eq!(off.upload(&room, "a.avi", 1, 1), json!("unchanged"), "defaults off");
    let mut own = Fake::new("fix-file-extensions")
        .setting("defaults", json!(false))
        .setting("rules", json!([{ "from": "avi", "to": "webm" }, { "from": ".", "to": "" }]))
        .start();
    assert_eq!(own.upload(&room, "a.AVI", 1, 1)["changed"]["attachment"]["name"], "a.webm", "own rule, dot added, case ignored");
}
