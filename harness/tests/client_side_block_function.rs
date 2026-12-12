//! Client Side Block against the shapes the real host hands out: does a listed
//! person's row get hidden, and do the id lists compare in one shape?
use ports_harness::{Fake, real};
use serde_json::json;

fn plain(d: &serde_json::Value) -> bool {
    ["tree", "annotation", "marks", "hide", "hide_media"].iter().all(|k| d.get(k).is_none())
}

fn room() -> String {
    real::room(real::GUILD, real::CHANNEL)
}

/// What the host SHOULD put in `author` (its doc says "by id"): the timeline's
/// person id, `discord:<snowflake>`. The hide works for this and the bare id.
#[test]
fn a_listed_person_is_hidden_by_either_id_shape() {
    let mut fake = Fake::new("client-side-block").setting("users", json!(real::ALICE)).start();
    let prefixed = real::person_id(real::ALICE);
    assert_eq!(fake.decorate(&room(), &real::message_id(real::MESSAGE), &prefixed, "hi", false)["hide"], true);
    assert_eq!(fake.decorate(&room(), "d:2", real::ALICE, "hi", false)["hide"], true);
    assert!(plain(&fake.decorate(&room(), "d:3", &real::person_id(real::BOB), "hi", false)));
    // Never your own.
    assert!(plain(&fake.decorate(&room(), "d:4", &prefixed, "hi", true)));
}

/// What the real host sends: `author` is the author's bare id and
/// `author_name` the display name, so a person listed by id is hidden.
#[test]
fn a_listed_person_is_hidden_when_the_host_sends_their_id() {
    let mut fake = Fake::new("client-side-block").setting("users", json!(real::ALICE)).start();
    let request = real::decorate_request(&room(), real::MESSAGE, real::ALICE, "Alice", &[real::Part::Text("hi")]);
    let hidden = fake.decorate_request(request);
    assert_eq!(hidden["hide"], true, "{hidden}");
}

#[test]
fn the_menu_target_is_bare_and_servers_compare_bare() {
    // The user menu hands a BARE snowflake; room ids carry the BARE guild.
    let mut fake = Fake::new("client-side-block").setting("servers_off", json!(real::server_id(real::GUILD))).start();
    fake.menu("hide", &real::menu_person(real::BOB));
    assert_eq!(fake.storage["blocked"]["people"][0]["id"], real::BOB, "stored bare, not discord:<id>");
    // A server pasted the way `server_join` writes it still matches the room's bare guild.
    assert!(plain(&fake.decorate(&room(), "d:1", &real::person_id(real::BOB), "x", false)), "server is switched off");
    let other = real::room("1300000000000000099", real::CHANNEL);
    assert_eq!(fake.decorate(&other, "d:2", &real::person_id(real::BOB), "x", false)["hide"], true);
    // A DM is `discord:@me:<channel>`; the DM switch decides.
    let dm = real::dm_room(real::DM_CHANNEL);
    assert_eq!(fake.decorate(&dm, "d:3", &real::person_id(real::BOB), "x", false)["hide"], true);
    fake.change(json!({ "dms": false }));
    assert!(plain(&fake.decorate(&dm, "d:4", &real::person_id(real::BOB), "x", false)));
    fake.assert_clean();
}
