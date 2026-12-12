//! Better Folders in the helper: the column lists the open folders as servers.folders reports them, follows
//! folder_toggle, closes the other folders when asked, opens a server's folder as the server opens, closes
//! them all for a server outside any or for home, badges the folders' tiles, and goes when the column is off.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const WORK: &str = "discord-folder:1";
const GAMES: &str = "discord-folder:2";

fn entries(work_open: bool, games_open: bool) -> Value {
    json!([
        { "folder": { "id": WORK, "name": "Work", "colour": "#5865f2", "open": work_open }, "servers": ["10", "11"] },
        { "servers": ["20"] },
        { "folder": { "id": GAMES, "open": games_open }, "servers": ["30"] }
    ])
}

fn builder(work_open: bool, games_open: bool) -> ports_harness::Builder {
    let folders = entries(work_open, games_open);
    Fake::new("better-folders")
        .room_open("discord:20:200")
        .answer("servers.folders", move |_| ok(folders.clone()))
}

fn column(fake: &Fake) -> Value {
    fake.slots.get("rail.column").cloned().unwrap_or(Value::Null)
}

fn listed(fake: &Fake) -> Vec<(String, String)> {
    column(fake)["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| (item["kind"].as_str().unwrap_or_default().to_owned(), item["id"].as_str().unwrap_or_default().to_owned()))
                .collect()
        })
        .unwrap_or_default()
}

fn toggle(fake: &mut Fake, folder: &str, open: bool, servers: &[&str]) {
    fake.event("folder_toggle", None, None, false, json!({ "folder": folder, "open": open, "servers": servers }));
}

fn opened(fake: &Fake) -> Vec<(String, bool)> {
    fake.called_with("ui.open_folder")
        .into_iter()
        .map(|call| (call["folder"].as_str().unwrap_or_default().to_owned(), call["open"].as_bool().unwrap_or(false)))
        .collect()
}

#[test]
fn the_column_lists_the_open_folders_with_lines_between_and_badges_the_tiles() {
    let mut fake = builder(true, false).start();
    assert_eq!(listed(&fake), [("folder".to_owned(), WORK.to_owned())]);
    assert_eq!(column(&fake)["folder_faces"], true);
    let badges = fake.called_with("ui.mark_place");
    assert!(badges.iter().any(|mark| mark["id"] == WORK && mark["badges"][0]["text"] == "2"), "{badges:?}");
    toggle(&mut fake, GAMES, true, &["30"]);
    let kinds: Vec<String> = listed(&fake).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds, ["folder", "divider", "folder"]);
    fake.change(json!({ "add_separators": false, "show_folder_icon": "never" }));
    assert_eq!(listed(&fake).len(), 2);
    assert_eq!(column(&fake)["folder_faces"], false);
    fake.change(json!({ "show_folder_icon": "more_than_one" }));
    assert_eq!(column(&fake)["folder_faces"], true);
    toggle(&mut fake, GAMES, false, &["30"]);
    assert_eq!(column(&fake)["folder_faces"], false, "one open folder");
    assert_eq!(listed(&fake), [("folder".to_owned(), WORK.to_owned())]);
    fake.assert_clean();
}

#[test]
fn opening_a_folder_closes_the_others_when_asked() {
    let mut fake = builder(true, false).setting("close_others", json!(true)).start();
    toggle(&mut fake, GAMES, true, &["30"]);
    assert_eq!(opened(&fake), [(WORK.to_owned(), false)]);
    // The window reports the close: the column lists the games folder alone.
    toggle(&mut fake, WORK, false, &["10", "11"]);
    assert_eq!(listed(&fake), [("folder".to_owned(), GAMES.to_owned())]);
    fake.assert_clean();
}

#[test]
fn a_servers_folder_opens_and_closes_as_you_switch() {
    let mut fake = builder(false, false).setting("force_open", json!(true)).start();
    fake.event("room_selected", Some("discord:11:110"), None, false, json!({ "id": "discord:11:110", "name": "chat", "server": "11", "dm": false }));
    assert_eq!(opened(&fake), [(WORK.to_owned(), true)]);
    toggle(&mut fake, WORK, true, &["10", "11"]);
    assert_eq!(listed(&fake), [("folder".to_owned(), WORK.to_owned())]);
    fake.change(json!({ "force_open": false, "close_server_folder": true }));
    fake.event("room_selected", Some("discord:10:100"), None, false, json!({ "id": "discord:10:100", "name": "chat", "server": "10", "dm": false }));
    assert_eq!(opened(&fake).last(), Some(&(WORK.to_owned(), false)));
    fake.assert_clean();
}

#[test]
fn leaving_for_a_server_outside_any_folder_or_home_closes_them_all() {
    let mut fake = builder(true, true).setting("close_all_folders", json!(true)).setting("close_all_home_button", json!(true)).start();
    fake.event("room_selected", Some("discord:20:200"), None, false, json!({ "id": "discord:20:200", "name": "chat", "server": "20", "dm": false }));
    assert!(opened(&fake).is_empty(), "the start-up room's server is where we already are");
    fake.event("room_selected", Some("discord:10:100"), None, false, json!({ "id": "discord:10:100", "name": "chat", "server": "10", "dm": false }));
    fake.event("room_selected", Some("discord:20:200"), None, false, json!({ "id": "discord:20:200", "name": "chat", "server": "20", "dm": false }));
    let closed: Vec<String> = opened(&fake).into_iter().filter(|(_, open)| !open).map(|(folder, _)| folder).collect();
    assert_eq!(closed, [WORK, GAMES]);
    // Home: the DM list.
    toggle(&mut fake, WORK, true, &["10", "11"]);
    fake.event("room_selected", Some("discord:@me:9"), None, false, json!({ "id": "discord:@me:9", "name": "Ann", "dm": true }));
    assert_eq!(opened(&fake).last(), Some(&(WORK.to_owned(), false)));
    fake.assert_clean();
}

#[test]
fn the_column_goes_when_turned_off_and_with_the_plugin() {
    let mut fake = builder(true, false).start();
    assert!(fake.slots.contains_key("rail.column"));
    fake.change(json!({ "sidebar": false }));
    assert!(!fake.slots.contains_key("rail.column"));
    assert!(!fake.called_with("ui.clear_column").is_empty());
    fake.change(json!({ "sidebar": true, "show_count_badge": false }));
    assert!(fake.slots.contains_key("rail.column"));
    assert!(!fake.called_with("ui.clear_places").is_empty(), "the badges go");
    fake.assert_clean();
}
