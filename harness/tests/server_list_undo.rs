//! Server List Undo in the helper: the line offering Undo after a change of
//! the list, Folder settings from a folder's menu, and a new folder's colour.
use ports_harness::{Fake, denied, words};
use serde_json::{Value, json};

fn lone(id: &str) -> Value {
    json!({ "servers": [id] })
}
fn folder(id: &str, name: Option<&str>, colour: Option<&str>, servers: &[&str]) -> Value {
    let mut f = json!({ "id": id });
    if let Some(name) = name {
        f["name"] = json!(name);
    }
    if let Some(colour) = colour {
        f["colour"] = json!(colour);
    }
    json!({ "folder": f, "servers": servers })
}
fn start(settings: &[(&str, Value)]) -> Fake {
    let mut builder = Fake::new("server-list-undo");
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    let mut fake = builder.start();
    // The first list after start: only the baseline, nothing offered.
    fake.folders_change(vec![lone("1"), folder("7", Some("Games"), None, &["2"]), lone("3")]);
    fake
}
fn undo_offered(fake: &Fake) -> bool {
    fake.slots.get("banner").is_some_and(|toast| words(toast).contains("Your server list changed."))
}

#[test]
fn a_drop_offers_undo_which_sends_the_old_list_back_once() {
    let mut fake = start(&[]);
    assert!(!undo_offered(&fake), "the first list says nothing");
    let before = fake.api.rail.clone();
    // Server 3 dropped into the folder.
    fake.folders_change(vec![lone("1"), folder("7", Some("Games"), None, &["2", "3"])]);
    assert!(undo_offered(&fake));
    let toast = fake.slots["banner"].to_string();
    assert!(toast.contains("Undo") && toast.contains("Dismiss") && toast.contains("folder"), "{toast}");

    fake.click("banner", "undo", "");
    fake.finish("servers.arrange", json!(true));
    assert_eq!(fake.api.rail, before, "the whole list as it was");
    assert_eq!(fake.called_with("servers.arrange").len(), 1);
    assert!(!undo_offered(&fake), "the line goes");
    // Its own write coming back offers nothing new; a second Undo does nothing.
    fake.folders_change(before.clone());
    assert!(!undo_offered(&fake));
    fake.click("banner", "undo", "");
    assert_eq!(fake.called_with("servers.arrange").len(), 1);
    fake.assert_clean();
}

#[test]
fn dismissed_or_a_joined_server_leaves_nothing_to_undo() {
    let mut fake = start(&[]);
    fake.folders_change(vec![folder("7", Some("Games"), None, &["2", "3"]), lone("1")]);
    assert!(undo_offered(&fake));
    fake.input(json!({ "kind": "dismissed", "slot": "banner" }));
    fake.click("banner", "undo", "");
    assert!(fake.called_with("servers.arrange").is_empty(), "gone after the line went");

    // A server joined is not a drop.
    fake.folders_change(vec![lone("1"), lone("2"), lone("3"), lone("9")]);
    fake.click("banner", "undo", "");
    assert!(fake.called_with("servers.arrange").is_empty());
}

#[test]
fn undo_can_be_turned_off() {
    let mut fake = start(&[("undo", json!(false))]);
    fake.folders_change(vec![lone("3"), lone("1"), folder("7", Some("Games"), None, &["2"])]);
    assert!(!undo_offered(&fake));
    assert!(fake.called_with("servers.arrange").is_empty());
}

#[test]
fn a_refused_undo_says_so() {
    let mut fake = start(&[]);
    fake.folders_change(vec![lone("3"), lone("1"), folder("7", Some("Games"), None, &["2"])]);
    fake.click("banner", "undo", "");
    fake.finish("servers.arrange", denied("refused"));
    assert!(fake.toasts.last().is_some_and(|t| t.contains("Couldn't put your server list back")), "{:?}", fake.toasts);
}

#[test]
fn folder_settings_name_and_colour_save_in_the_whole_list() {
    let mut fake = start(&[]);
    fake.menu("settings", "discord-folder:7");
    let dialog = fake.slots["dialog"].to_string();
    for expected in ["Folder settings", "Folder name", "Folder colour", "Cancel", "Done", "\"Games\""] {
        assert!(dialog.contains(expected), "{expected} in {dialog}");
    }
    assert_eq!(dialog.matches("\"kind\":\"tile\"").count(), 21, "Discord's 21 swatches");
    assert!(dialog.contains("assets/swatch-20.png"));

    fake.set_widget("dialog", "name", "  Raids ", "");
    fake.click("dialog", "c.5", "");
    let picked = fake.slots["dialog"].to_string();
    assert!(picked.contains("\"selected\":true"), "the chosen swatch is lit");
    fake.click("dialog", "save", "");
    fake.finish("servers.arrange", json!(true));
    let saved = &fake.api.rail[1]["folder"];
    assert_eq!((saved["name"].as_str(), saved["colour"].as_str()), (Some("Raids"), Some("#e91e63")));
    assert_eq!(fake.api.rail[1]["servers"], json!(["2"]));
    assert_eq!(fake.api.rail.len(), 3, "the rest of the list is as it was");
    assert!(!undo_offered(&fake), "a save is no drop");
    fake.folders_change(fake.api.rail.clone());
    assert!(!undo_offered(&fake));
}

#[test]
fn folder_settings_blank_name_default_colour_and_no_change() {
    let mut fake = start(&[]);
    fake.menu("settings", "discord-folder:7");
    fake.set_widget("dialog", "name", " ", "");
    fake.click("dialog", "save", "");
    fake.finish("servers.arrange", json!(true));
    assert!(fake.api.rail[1]["folder"].get("name").is_none(), "blank is named by its servers");

    // Unchanged sends nothing; Cancel and a server's menu send nothing.
    fake.menu("settings", "discord-folder:7");
    fake.click("dialog", "save", "");
    assert_eq!(fake.called_with("servers.arrange").len(), 1);
    fake.menu("settings", "discord-folder:7");
    fake.click("dialog", "cancel", "");
    fake.menu("settings", "1");
    assert!(!fake.slots.contains_key("dialog") || fake.slots["dialog"].is_null() || words(&fake.slots["dialog"]).is_empty());
    assert_eq!(fake.called_with("servers.arrange").len(), 1);
}

#[test]
fn a_colour_another_client_picked_shows_as_its_own_and_is_kept() {
    let mut fake = Fake::new("server-list-undo").start();
    fake.folders_change(vec![folder("7", Some("Games"), Some("#123456"), &["2", "3"])]);
    fake.menu("settings", "discord-folder:7");
    let dialog = fake.slots["dialog"].to_string();
    assert!(dialog.contains("#123456") && dialog.contains("swatch"), "{dialog}");
    fake.set_widget("dialog", "name", "Play", "");
    fake.click("dialog", "save", "");
    assert_eq!(fake.last("servers.arrange")["entries"][0]["folder"]["colour"], "#123456");
}

#[test]
fn a_new_folder_takes_the_chosen_colour_and_an_old_one_keeps_its_own() {
    let mut fake = start(&[("colour_new", json!(true)), ("new_colour", json!("#2ECC71"))]);
    let made = vec![folder("8", None, None, &["1", "3"]), folder("7", Some("Games"), None, &["2"])];
    fake.folders_change(made);
    let sent = fake.last("servers.arrange");
    assert_eq!(sent["entries"][0]["folder"]["colour"], "#2ecc71");
    assert!(sent["entries"][1]["folder"].get("colour").is_none(), "an existing folder keeps its own");
    fake.finish("servers.arrange", json!(true));
    assert!(undo_offered(&fake), "Undo is still offered for the drop");
    // Its own write coming back is quiet and keeps the undo to the list before the drop.
    let coloured = fake.api.rail.clone();
    fake.folders_change(coloured);
    fake.click("banner", "undo", "");
    let back = fake.last("servers.arrange");
    assert_eq!(back["entries"][0]["servers"], json!(["1"]));
    assert_eq!(fake.called_with("servers.arrange").len(), 2);
}

#[test]
fn a_new_folder_stays_plain_by_default() {
    let mut fake = start(&[]);
    fake.folders_change(vec![folder("8", None, None, &["1", "3"]), folder("7", Some("Games"), None, &["2"])]);
    assert!(fake.called_with("servers.arrange").is_empty());
}

#[test]
fn the_line_goes_after_six_seconds_or_on_dismiss() {
    let mut fake = start(&[]);
    fake.folders_change(vec![lone("1"), folder("7", Some("Games"), None, &["2", "3"])]);
    assert!(undo_offered(&fake));
    fake.tick("undo_gone.1");
    assert!(!undo_offered(&fake), "gone after the timer");
    fake.click("banner", "undo", "");
    assert!(fake.called_with("servers.arrange").is_empty());

    // A later drawing restarts the time: the first timer is ignored.
    fake.folders_change(vec![folder("7", Some("Games"), None, &["2", "3"]), lone("1")]);
    fake.folders_change(vec![lone("1"), folder("7", Some("Games"), None, &["2", "3"])]);
    fake.tick("undo_gone.2");
    assert!(undo_offered(&fake));
    fake.click("banner", "dismiss", "");
    assert!(!undo_offered(&fake));
    fake.click("banner", "undo", "");
    assert!(fake.called_with("servers.arrange").is_empty());
}

#[test]
fn undo_refuses_when_another_client_changed_the_list() {
    let mut fake = start(&[]);
    fake.folders_change(vec![lone("1"), folder("7", Some("Games"), None, &["2", "3"])]);
    // Another client renames the folder; the event has not reached the plugin yet.
    fake.api.rail = vec![lone("1"), folder("7", Some("Renamed"), None, &["2", "3"])];
    fake.click("banner", "undo", "");
    assert!(fake.called_with("servers.arrange").is_empty(), "nothing sent over the other change");
    assert!(fake.toasts.last().is_some_and(|t| t.contains("Couldn't undo")), "{:?}", fake.toasts);
}

#[test]
fn undo_says_so_when_a_server_was_joined() {
    let mut fake = start(&[]);
    fake.folders_change(vec![lone("1"), folder("7", Some("Games"), None, &["2", "3"])]);
    fake.api.rail = vec![lone("1"), lone("9"), folder("7", Some("Games"), None, &["2", "3"])];
    fake.click("banner", "undo", "");
    assert!(fake.called_with("servers.arrange").is_empty());
    assert!(fake.toasts.last().is_some_and(|t| t.contains("joined or left")), "{:?}", fake.toasts);
}

#[test]
fn the_colour_goes_on_the_list_as_it_is_now() {
    let mut fake = start(&[("colour_new", json!(true)), ("new_colour", json!("#2ECC71"))]);
    // The list is read fresh before writing: a rename by another client in between stays.
    fake.api.rail = vec![folder("8", None, None, &["1", "3"]), folder("7", Some("Renamed"), None, &["2"])];
    fake.event("folders_change", None, None, false, json!({ "entries": [folder("8", None, None, &["1", "3"]), folder("7", Some("Games"), None, &["2"])] }));
    let sent = fake.last("servers.arrange");
    assert_eq!(sent["entries"][0]["folder"]["colour"], "#2ecc71");
    assert_eq!(sent["entries"][1]["folder"]["name"], "Renamed");
    assert!(sent["entries"][1]["folder"].get("colour").is_none());
}
