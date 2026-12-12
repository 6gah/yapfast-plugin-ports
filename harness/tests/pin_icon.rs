//! Pin Icon in the helper: a pinned row gets a pin on its author line (or a
//! card), an unpinned one nothing, and the page picks where it works from the
//! sidebar's servers and channels.
use ports_harness::{Fake, ok, pending, words};
use serde_json::json;

#[test]
fn pinned_rows_get_a_pin_where_picked() {
    let mut fake = Fake::new("pin-icon")
        .answer("rooms.list", |_| ok(json!([
            { "id": "discord:10:11", "name": "general", "network": "discord", "server": "10" },
            { "id": "discord:20:21", "name": "memes", "network": "discord", "server": "20" }
        ])))
        .answer("servers.list", |_| pending("later"))
        .start();
    assert!(!fake.has("messages.read"), "it never reads what messages say");
    // servers.list answers later; its answer names the servers and redraws
    // the page without asking again.
    fake.finish("servers.list", ok(json!([{ "id": "10", "name": "Fox Den", "muted": false }, { "id": "20", "name": "Memes", "muted": false }])));
    assert_eq!(fake.called_with("servers.list").len(), 1, "a late answer doesn't ask again");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("settings_form") && page.contains("#general · Fox Den") && page.contains("\"Fox Den\""), "{page}");

    let pinned = fake.decorate_row("discord:10:11", "d:1", "7", "", false, true, &[]);
    assert_eq!(pinned, json!({ "author": [{ "text": "", "icon": "pin", "tone": "muted", "tooltip": "Pinned message" }] }), "quiet, as the original's grey pin");
    assert!(fake.decorate_row("discord:10:11", "d:2", "7", "", false, false, &[]).is_null(), "unpinned");

    // Only the servers listed now.
    fake.set_widget("settings.page", "scope.mode", "Only in these", "");
    fake.set_widget("settings.page", "scope.pick.servers", "Memes", "");
    fake.click("settings.page", "scope.add.servers", "");
    assert_eq!(fake.storage["scope"], json!({ "allow": true, "servers": [{ "id": "20", "name": "Memes" }], "channels": [] }));
    assert!(!fake.called_with("ui.redecorate").is_empty(), "a changed scope asks again");
    assert!(fake.decorate_row("discord:10:11", "d:3", "7", "", false, true, &[]).is_null(), "Fox Den isn't listed");
    assert!(fake.decorate_row("discord:20:21", "d:4", "7", "", false, true, &[]).get("author").is_some());

    // A card with words of your own; your own messages left alone.
    fake.change(json!({ "icon": "custom", "custom_icon": "PIN", "place": "card", "own": false }));
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("A card under each pinned message") && page.contains("PIN"), "{page}");
    let card = fake.decorate_row("discord:20:21", "d:5", "7", "a pinned plan", false, true, &[]);
    assert_eq!(words(&card["tree"]), "PIN\nPinned message\n");
    assert!(fake.decorate_row("discord:20:21", "d:6", "me", "", true, true, &[]).is_null(), "your own");
    fake.keep_drawings("pin-icon");
    fake.assert_clean();
}
