//! Anonymise File Names, function test with snowflake-length real ids: the new
//! name is what goes up, only in the places the scope covers, as settings say.
use ports_harness::real;
use ports_harness::{Fake, ok, pending};
use serde_json::{Value, json};

fn rooms() -> Value {
    ok(json!([
        real::room_view(&real::room(real::GUILD, real::CHANNEL), "general"),
        real::room_view(&real::room(real::GUILD, real::THREAD), "a-thread"),
        real::room_view(&real::dm_room(real::DM_CHANNEL), "Bob"),
    ]))
}

fn fake() -> Fake {
    Fake::new("anonymise-file-names")
        .answer("rooms.list", |_| rooms())
        .answer("servers.list", |_| pending("later"))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .start()
}

fn name_in(fake: &mut Fake, room: &str, name: &str) -> String {
    let out = fake.upload(room, name, 100, 7);
    out["changed"]["attachment"]["name"].as_str().unwrap_or(name).to_owned()
}

#[test]
fn a_listed_server_covers_its_threads_and_a_dm_is_not_a_server() {
    let mut fake = fake();
    let chan = real::room(real::GUILD, real::CHANNEL);
    let thread = real::room(real::GUILD, real::THREAD);
    let dm = real::dm_room(real::DM_CHANNEL);
    fake.change(json!({ "method": "consistent", "consistent_name": "photo" }));
    // the picker lists servers by the bare guild id servers.list gives
    fake.event("room_selected", Some(&chan), None, true, json!({ "id": chan, "name": "general" }));
    fake.finish("servers.list", ok(json!([{ "id": real::GUILD, "name": "Fox Den", "muted": false }])));
    fake.set_widget("settings.page", "scope.pick.servers", "Fox Den", "");
    fake.click("settings.page", "scope.add.servers", "");
    assert_eq!(fake.storage["scope"]["servers"][0]["id"], real::GUILD);
    // default mode is "everywhere except": the server is left alone, a thread of it too
    assert_eq!(name_in(&mut fake, &chan, "me.png"), "me.png");
    assert_eq!(name_in(&mut fake, &thread, "me.png"), "me.png");
    assert_eq!(name_in(&mut fake, &dm, "me.png"), "photo.png", "a DM is not in any server");
    fake.set_widget("settings.page", "scope.mode", "Only in these", "");
    assert_eq!(name_in(&mut fake, &thread, "me.png"), "photo.png");
    assert_eq!(name_in(&mut fake, &dm, "me.png"), "me.png");
    fake.assert_clean();
}

#[test]
fn the_name_never_holds_an_id_or_the_original_and_settings_switch_it() {
    let mut fake = fake();
    let chan = real::room(real::GUILD, real::CHANNEL);
    let secret = "me at the beach.JPG";
    let out = name_in(&mut fake, &chan, secret);
    assert!(out.ends_with(".JPG") && !out.contains("beach") && !out.contains(real::GUILD) && !out.contains("discord"), "{out}");
    fake.change(json!({ "method": "pattern", "pattern": "{prefix}{original}-{suffix}", "prefix": "x", "suffix": "y" }));
    assert_eq!(name_in(&mut fake, &chan, "a.png"), "xa-y.png");
    fake.change(json!({ "anonymise": false }));
    assert_eq!(name_in(&mut fake, &chan, "a.png"), "a.png");
    fake.change(json!({ "spoiler": true }));
    assert_eq!(name_in(&mut fake, &chan, "a.png"), "SPOILER_a.png");
    fake.change(json!({ "anonymise": true, "method": "consistent", "consistent_name": "i", "prefix": "", "suffix": "", "extension_mode": "only", "extensions": "png, gif", "spoiler": false }));
    assert_eq!(name_in(&mut fake, &chan, "x.PNG"), "i.PNG");
    assert_eq!(name_in(&mut fake, &chan, "x.zip"), "x.zip");
    fake.change(json!({ "extension_mode": "except" }));
    assert_eq!(name_in(&mut fake, &chan, "x.zip"), "i.zip");
    fake.assert_clean();
}

#[test]
fn the_button_is_drawn_when_started_with_a_room_open() {
    let room = real::room(real::GUILD, real::CHANNEL);
    let answer = room.clone();
    let fake = Fake::new("anonymise-file-names")
        .answer("rooms.selected", move |_| ok(real::room_view(&answer, "general")))
        .answer("rooms.list", |_| rooms())
        .answer("servers.list", |_| pending("later"))
        .answer("app.locale", |_| ok(json!({ "locale": "en-GB", "utc_offset_minutes": 0 })))
        .start();
    assert!(fake.slots.contains_key("composer"), "the composer button, though no room_selected was heard");
    fake.assert_clean();
}
