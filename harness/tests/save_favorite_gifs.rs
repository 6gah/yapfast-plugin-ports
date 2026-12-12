//! Save Favorite GIFs in the helper: the favourites go to the save dialog, all
//! of them or only those whose sites still have them.
use ports_harness::{Fake, denied, ok, words};
use serde_json::json;

fn favourites() -> serde_json::Value {
    ok(json!([
        { "url": "https://tenor.com/view/cat-1", "src": "https://media.tenor.com/a/cat.gif", "video": false, "width": 220, "height": 200 },
        { "url": "https://tenor.com/view/gone-2", "src": "https://media.tenor.com/b/gone.gif", "video": false, "width": 220, "height": 200 },
        { "url": "https://cdn.discordapp.com/attachments/1/2/dance.gif", "src": "", "video": false, "width": 0, "height": 0 },
        { "url": "https://example.com/elsewhere.gif", "src": "", "video": false, "width": 0, "height": 0 }
    ]))
}

#[test]
fn every_favourite_is_saved_and_the_working_check_leaves_out_broken_ones() {
    let mut fake = Fake::new("save-favorite-gifs")
        .setting("dated", json!(false))
        .answer("gifs.favourites", |_| favourites())
        .answer("media.get", |_| denied("`https://cdn.discordapp.com/attachments/1/2/dance.gif` is over 786000 bytes, and one answer carries at most that"))
        .start();
    assert!(words(&fake.slots["settings.page"]).contains("Save only working GIFs"));

    fake.command("savegifs", json!({}));
    let saved = fake.waiting("files.save");
    assert_eq!(saved[0]["name"], "favorite-gifs.txt");
    assert_eq!(
        saved[0]["text"],
        "https://tenor.com/view/cat-1\nhttps://tenor.com/view/gone-2\nhttps://cdn.discordapp.com/attachments/1/2/dance.gif\nhttps://example.com/elsewhere.gif\n"
    );
    fake.finish("files.save", ok(json!({ "saved": true, "name": "favorite-gifs.txt" })));
    assert!(fake.toasts.iter().any(|t| t == "Saved GIFs successfully as favorite-gifs.txt"), "{:?}", fake.toasts);

    // The working check: HEAD to Tenor, the Discord file through Yapfast,
    // the unknown site kept unchecked.
    fake.clear();
    fake.click("settings.page", "working", "");
    let asked = fake.waiting("http.fetch");
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(asked[0]["method"], "HEAD");
    assert_eq!(asked[0]["url"], "https://media.tenor.com/a/cat.gif");
    assert_eq!(fake.last("media.get")["url"], "https://cdn.discordapp.com/attachments/1/2/dance.gif");
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "https://media.tenor.com/a/cat.gif", "bytes": 0 })));
    fake.finish("http.fetch", ok(json!({ "status": 404, "headers": [], "url": "https://media.tenor.com/b/gone.gif", "bytes": 0 })));
    let saved = fake.waiting("files.save");
    assert_eq!(saved.len(), 1, "{:?}", fake.methods());
    assert_eq!(saved[0]["name"], "working-gifs.txt");
    assert_eq!(
        saved[0]["text"],
        "https://tenor.com/view/cat-1\nhttps://cdn.discordapp.com/attachments/1/2/dance.gif\nhttps://example.com/elsewhere.gif\n"
    );
    assert!(words(&fake.slots["settings.page"]).contains("2 work, 1 look broken, 1 couldn't be checked."));
    fake.finish("files.save", ok(json!({ "saved": false })));
    fake.keep_drawings("save-favorite-gifs");
    fake.assert_clean();
}

#[test]
fn other_formats_and_a_head_refusal_falls_back_to_get() {
    let mut fake = Fake::new("save-favorite-gifs")
        .setting("dated", json!(false))
        .setting("format", json!("csv"))
        .setting("keep_unchecked", json!(false))
        .setting("check_discord", json!(false))
        .answer("gifs.favourites", |_| favourites())
        .start();
    fake.command("saveworkinggifs", json!({}));
    fake.finish("http.fetch", ok(json!({ "status": 405, "headers": [], "url": "https://media.tenor.com/a/cat.gif", "bytes": 0 })));
    let get = fake.waiting("http.fetch");
    assert!(get.iter().any(|request| request["method"] == "GET" && request["url"] == "https://media.tenor.com/a/cat.gif"), "{get:?}");
    fake.finish("http.fetch", ok(json!({ "status": 410, "headers": [], "url": "https://media.tenor.com/b/gone.gif", "bytes": 0 })));
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "https://media.tenor.com/a/cat.gif", "bytes": 3, "body_id": 9 })));
    assert_eq!(fake.last("http.release"), json!({ "body": 9 }));
    let saved = fake.last("files.save");
    assert_eq!(saved["name"], "working-gifs.csv");
    assert_eq!(saved["text"], "url,src,video,width,height\nhttps://tenor.com/view/cat-1,https://media.tenor.com/a/cat.gif,false,220,200\n");
    fake.assert_clean();
}

#[test]
fn a_check_past_the_click_waits_for_a_click_on_its_toast() {
    let mut fake = Fake::new("save-favorite-gifs")
        .setting("dated", json!(false))
        .setting("check_discord", json!(false))
        .answer("gifs.favourites", |_| favourites())
        .start();
    fake.command("saveworkinggifs", json!({}));
    // The checks take longer than Yapfast's five seconds for a click.
    fake.clock_ms += 10_000;
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "https://media.tenor.com/a/cat.gif", "bytes": 0 })));
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "https://media.tenor.com/b/gone.gif", "bytes": 0 })));
    assert!(fake.called_with("files.save").is_empty(), "no save dialog without a click");
    let toast = fake.last("ui.toast");
    assert_eq!(toast["id"], "save");
    assert!(toast["text"].as_str().unwrap().contains("Click here to save working-gifs.txt"), "{toast}");
    fake.input(json!({ "kind": "clicked", "from": "toast", "id": "save" }));
    assert_eq!(fake.waiting("files.save")[0]["name"], "working-gifs.txt");
    fake.assert_clean();
}

#[test]
fn the_settings_page_has_groups() {
    let mut fake = ports_harness::Fake::new("save-favorite-gifs").start();
    fake.input(serde_json::json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    for words in ["The file", "Working check", "toasts", "check_discord", "settings_form"] {
        assert!(page.contains(words), "{words}: {page}");
    }
    fake.keep_drawings("save-favorite-gifs-page");
}
