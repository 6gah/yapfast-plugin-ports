//! Clean Channel Name in the helper: a decorated channel or category is renamed in the sidebar (ui.mark_row name), a plain
//! one is left alone, Keep original name takes the rename back, and each switch changes what is cleaned.
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

const FIRE: &str = "discord:1:10";
const PLAIN: &str = "discord:1:11";

fn rooms() -> Value {
    ok(json!([
        { "id": FIRE, "name": "🔥┃general-chat", "voice": false, "category_id": "9", "category_name": "✨・TEXT・✨" },
        { "id": PLAIN, "name": "random", "voice": false },
        { "id": "discord:1:12", "name": "🎮 | game night", "voice": true },
        { "id": "discord:@me:5", "name": "Ann", "dm": true },
    ]))
}

fn builder() -> ports_harness::Builder {
    Fake::new("clean-channel-name").answer("rooms.list", |_| rooms())
}

fn names(fake: &Fake) -> Vec<(String, String)> {
    fake.called_with("ui.mark_row").iter().map(|mark| (mark["room"].as_str().unwrap_or_default().to_owned(), mark["name"].as_str().unwrap_or_default().to_owned())).collect()
}

#[test]
fn decorated_names_are_renamed_and_plain_ones_left_alone() {
    let fake = builder().start();
    let marks = names(&fake);
    assert!(marks.contains(&(FIRE.to_owned(), "general-chat".to_owned())), "{marks:?}");
    assert!(marks.contains(&("discord:1:12".to_owned(), "game night".to_owned())), "a voice channel keeps its space: {marks:?}");
    assert!(marks.iter().any(|(id, name)| id == "9" && name == "TEXT"), "the category is renamed by its id: {marks:?}");
    assert!(!marks.iter().any(|(id, _)| id == PLAIN || id == "discord:@me:5"), "{marks:?}");
    fake.keep_drawings("clean-channel-name");
    fake.assert_clean();
}

#[test]
fn keep_original_name_takes_the_rename_back_and_again_cleans() {
    let mut fake = builder().start();
    fake.menu("keep", FIRE);
    assert!(fake.called_with("ui.clear_rows").iter().any(|call| call["room"] == json!(FIRE)), "{:?}", fake.methods());
    fake.clear();
    fake.menu("keep", FIRE);
    assert!(names(&fake).contains(&(FIRE.to_owned(), "general-chat".to_owned())));
    fake.keep_drawings("clean-channel-name");
    fake.assert_clean();
}

#[test]
fn switches_decide_what_is_cleaned() {
    let fake = builder().setting("emoji", json!(false)).setting("categories", json!(false)).start();
    let marks = names(&fake);
    assert!(!marks.iter().any(|(id, _)| id == "9"), "{marks:?}");
    assert!(marks.iter().all(|(_, name)| !name.is_empty()));
    fake.assert_clean();
}
