//! File Upload in the helper: a big file is held, streamed to Catbox as a
//! form, and its link put in the composer; a small one goes to Discord.
use ports_harness::{Fake, http_text};
use serde_json::json;

#[test]
fn a_big_file_goes_to_catbox() {
    let mut fake = Fake::new("file-upload").setting("service", json!("catbox")).setting("insert", json!(true)).setting("auto_copy", json!(false)).start();
    assert_eq!(fake.upload("discord:1:2", "small.png", 1000, 3), json!("unchanged"));
    let held = fake.upload("discord:1:2", "video.mp4", 50 * 1024 * 1024, 7);
    assert_eq!(held["changed"]["attachment"]["hold"], true);
    let request = fake.finish("http.fetch", http_text(200, "https://files.catbox.moe/x1y2.mp4"));
    assert_eq!(request["url"], "https://catbox.moe/user/api.php");
    assert_eq!(request["body_upload"]["upload"], 7);
    assert_eq!(request["body_upload"]["form"]["field"], "fileToUpload");
    assert_eq!(fake.last("uploads.finish"), json!({ "upload": 7, "send": "nothing", "insert": "https://files.catbox.moe/x1y2.mp4 " }));
    fake.assert_clean();
}

#[test]
fn a_failed_upload_lets_the_file_go_to_discord() {
    let mut fake = Fake::new("file-upload").setting("service", json!("catbox")).setting("when", json!("always")).start();
    fake.upload("discord:1:2", "a.txt", 10, 8);
    fake.finish("http.fetch", http_text(500, "oops"));
    assert_eq!(fake.last("uploads.finish"), json!({ "upload": 8, "send": "original" }));
}

#[test]
fn a_zipline_server_with_a_token() {
    let mut fake = Fake::new("file-upload")
        .setting("when", json!("always"))
        .setting("service", json!("custom"))
        .setting("url", json!("https://zip.example/api/upload"))
        .setting("header", json!("authorization"))
        .setting("token", json!("secret"))
        .setting("path", json!("files.0.url"))
        .setting("insert", json!(true))
        .start();
    fake.upload("discord:1:2", "a.png", 10, 9);
    let request = fake.finish("http.fetch", http_text(200, r#"{"files":[{"url":"https://zip.example/u/a.png"}]}"#));
    assert!(request["headers"].to_string().contains("secret"));
    assert_eq!(fake.last("uploads.finish")["insert"], "https://zip.example/u/a.png ");
}

#[test]
fn equicords_zipline_with_its_headers() {
    let mut fake = Fake::new("file-upload")
        .setting("when", json!("always"))
        .setting("service", json!("zipline"))
        .setting("zipline_url", json!("https://zip.example/"))
        .setting("zipline_token", json!("tok"))
        .setting("zipline_folder", json!("f1"))
        .setting("zipline_strip_extension", json!(true))
        .setting("original_name", json!(false))
        .setting("insert", json!(true))
        .start();
    fake.upload("discord:1:2", "holiday.png", 10, 11);
    let request = fake.finish("http.fetch", http_text(200, r#"{"files":[{"url":"https://zip.example/u/x?sig=1"}]}"#));
    assert_eq!(request["url"], "https://zip.example/api/upload");
    let headers = request["headers"].to_string();
    assert!(headers.contains("tok") && headers.contains("x-zipline-folder") && headers.contains("x-zipline-extensionless"), "{headers}");
    assert_eq!(request["body_upload"]["form"]["filename"], "upload.png", "Preserve Original Filename off");
    assert_eq!(fake.last("uploads.finish")["insert"], "https://zip.example/u/x?sig=1 ");
}

#[test]
fn a_nextcloud_share_link_copied_not_inserted() {
    let mut fake = Fake::new("file-upload")
        .setting("when", json!("always"))
        .setting("service", json!("webdav"))
        .setting("webdav_url", json!("https://cloud.example/remote.php/dav/files/ada"))
        .setting("webdav_username", json!("ada"))
        .setting("webdav_password", json!("pw"))
        .setting("webdav_directory", json!("up"))
        .setting("insert", json!(false))
        .setting("auto_copy", json!(true))
        .setting("strip_query", json!(true))
        .start();
    fake.upload("discord:1:2", "a b.txt", 10, 12);
    let put = fake.finish("http.fetch", http_text(201, ""));
    assert_eq!((put["method"].as_str(), put["url"].as_str()), (Some("PUT"), Some("https://cloud.example/remote.php/dav/files/ada/up/a%20b.txt")));
    let share = fake.finish("http.fetch", http_text(200, r#"{"ocs":{"data":{"token":"T0k","url":"https://cloud.example/s/T0k?x=1"}}}"#));
    assert_eq!(share["url"], "https://cloud.example/ocs/v2.php/apps/files_sharing/api/v1/shares?format=json");
    assert_eq!(fake.last("clipboard.write")["text"], "https://cloud.example/s/T0k");
    assert_eq!(fake.last("uploads.finish"), json!({ "upload": 12, "send": "nothing" }));
    assert_eq!(fake.toasts.last().unwrap(), "Upload successful, URL copied to clipboard");
}

#[test]
fn a_filtered_type_goes_to_discord_and_the_page_has_groups() {
    let mut fake = Fake::new("file-upload").setting("when", json!("always")).setting("allowed_types", json!("png, jpg")).start();
    assert_eq!(fake.upload("discord:1:2", "a.exe", 10, 13), json!("unchanged"));
    assert_eq!(fake.toasts.last().unwrap(), "File type not allowed by current filter");
    let page = fake.slots["settings.page"].to_string();
    for words in ["Upload service", "Upload behavior", "Discord integration", "zipline_url", "allowed_types"] {
        assert!(page.contains(words), "{words}: {page}");
    }
    fake.keep_drawings("file-upload-page");
    fake.assert_clean();
}
