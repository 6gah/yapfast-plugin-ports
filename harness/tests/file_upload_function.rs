//! File Upload, function pass: what the host is told to fetch and what lands in the composer.
//! (No ids are involved but the room: uploads are keyed by the host's number.)
use ports_harness::{Fake, http_text, real};
use serde_json::json;

fn up(settings: &[(&str, serde_json::Value)]) -> Fake {
    let mut builder = Fake::new("file-upload").setting("when", json!("always"));
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    builder.start()
}

#[test]
fn the_link_is_inserted_in_the_composer_with_the_angle_spoiler_and_proxy_settings() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let cases: [(&[(&str, serde_json::Value)], &str); 4] = [
        (&[], "https://files.catbox.moe/a.mp4 "),
        (&[("angle", json!(true))], "<https://files.catbox.moe/a.mp4> "),
        (&[("spoiler", json!(true)), ("angle", json!(true))], "||<https://files.catbox.moe/a.mp4>|| "),
        (&[("embed_proxy", json!(true))], "https://discord.nfp.is/?v=https%3A%2F%2Ffiles.catbox.moe%2Fa.mp4 "),
    ];
    for (settings, want) in cases {
        let mut fake = up(settings);
        let held = fake.upload(&room, "clip.mp4", 5_000_000, 21);
        assert_eq!(held["changed"]["attachment"]["hold"], true);
        fake.finish("http.fetch", http_text(200, "https://files.catbox.moe/a.mp4"));
        assert_eq!(fake.last("uploads.finish"), json!({ "upload": 21, "send": "nothing", "insert": want }), "{settings:?}");
    }
}

#[test]
fn name_sent_as_and_strip_query() {
    let room = real::dm_room(real::DM_CHANNEL);
    let mut fake = up(&[("service", json!("0x0")), ("original_name", json!(false)), ("strip_query", json!(true))]);
    fake.upload(&room, "My Holiday.PNG", 10, 3);
    let request = fake.finish("http.fetch", http_text(200, "https://0x0.st/abc.png?token=1\n"));
    assert_eq!(request["body_upload"]["form"]["filename"], "upload.png", "the real name is not sent unless asked");
    assert_eq!(fake.last("uploads.finish")["insert"], "https://0x0.st/abc.png ");
    let mut fake = up(&[("service", json!("0x0")), ("original_name", json!(true))]);
    fake.upload(&room, "My Holiday.PNG", 10, 3);
    let request = fake.finish("http.fetch", http_text(200, "https://0x0.st/abc.png"));
    assert_eq!(request["body_upload"]["form"]["filename"], "My Holiday.PNG");
}

#[test]
fn only_big_files_when_set_to_over() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = up(&[("when", json!("over")), ("over_mb", json!(10))]);
    assert_eq!(fake.upload(&room, "a.zip", 9 * 1024 * 1024, 1), json!("unchanged"));
    assert_eq!(fake.upload(&room, "b.zip", 11 * 1024 * 1024, 2)["changed"]["attachment"]["hold"], true);
}

#[test]
fn no_internal_ids_are_in_any_request_or_toast() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let mut fake = up(&[("auto_copy", json!(true)), ("insert", json!(false))]);
    fake.upload(&room, "a.txt", 3, 4);
    let request = fake.finish("http.fetch", http_text(200, "https://files.catbox.moe/z.txt"));
    assert!(!request.to_string().contains("discord:"), "{request}");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "https://files.catbox.moe/z.txt" }));
    assert_eq!(fake.last("uploads.finish"), json!({ "upload": 4, "send": "nothing" }));
}
