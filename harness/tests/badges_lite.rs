//! Badges (lite) in the helper: a person's menu row opens a window with their
//! badges, titled as Yapfast's own badge window is, and the reasons it can't.
use ports_harness::{Fake, denied, ok, pending, words};
use serde_json::json;

const ADA: &str = "343383572805058560";
const ME: &str = "175928847299117063";
const ICON: &str = "https://cdn.discordapp.com/badge-icons/a.png";

fn badges() -> serde_json::Value {
    json!([
        { "id": "active_developer", "description": "Active Developer", "icon": ICON },
        { "id": "verified_bot", "description": "Verified Bot", "icon": ICON, "link": "https://discord.com/application-directory" }
    ])
}

fn fake() -> ports_harness::Builder {
    Fake::new("badges-lite")
        .answer("people.get", |payload| {
            if payload["person"] == ME { ok(json!({ "id": ME, "name": "Me", "own": true })) } else { ok(json!({ "id": ADA, "name": "Ada", "own": false })) }
        })
        .answer("people.badges", |_| ok(badges()))
}

#[test]
fn starts_quietly() {
    let fake = fake().start();
    assert!(fake.slots.get("dialog").is_none());
    assert!(fake.called_with("people.badges").is_empty());
    fake.assert_clean();
}

#[test]
fn a_menu_row_opens_their_badges() {
    let mut fake = fake().start();
    fake.menu("badges", ADA);
    assert_eq!(fake.called_with("people.badges"), vec![json!({ "person": ADA })]);
    // Opens at once on Loading, then the badges replace it (two draws, no more).
    assert_eq!(fake.called_with("ui.open_dialog").len(), 2);
    assert!(words(&fake.called_with("ui.open_dialog")[0]["tree"]).contains("Loading the badges..."));
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.starts_with("Ada's Badges"), "{shown}");
    let (active, bot) = (shown.find("Active Developer").unwrap(), shown.find("Verified Bot").unwrap());
    assert!(active < bot, "Discord's order: {shown}");
    // The rows are native list rows with the badge's picture; the bot's has its link.
    let tree = fake.slots["dialog"].to_string();
    assert!(tree.contains(ICON) && tree.contains("open.0") && !tree.contains("open.1"), "{tree}");
    fake.keep_drawings("badges-lite");
    fake.click("dialog", "open.0", "");
    assert_eq!(fake.last("open.url"), json!({ "url": "https://discord.com/application-directory" }));
    fake.assert_clean();
}

#[test]
fn your_own_window() {
    let mut fake = fake().start();
    fake.menu("badges", &format!("discord:{ME}"));
    assert_eq!(fake.called_with("people.badges"), vec![json!({ "person": ME })]);
    assert!(words(&fake.slots["dialog"]).starts_with("Your Badges"));
    fake.assert_clean();
}

#[test]
fn badges_that_come_later_show_loading_first() {
    let mut fake = Fake::new("badges-lite")
        .answer("people.get", |_| ok(json!({ "id": ADA, "name": "Ada", "own": false })))
        .answer("people.badges", |_| pending("badges"))
        .start();
    fake.menu("badges", ADA);
    assert!(words(&fake.slots["dialog"]).contains("Loading the badges..."));
    fake.finish("people.badges", ok(badges()));
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Active Developer") && !shown.contains("Loading"), "{shown}");
    fake.assert_clean();
}

#[test]
fn nobody_and_failures_say_so() {
    let mut fake = Fake::new("badges-lite")
        .answer("people.get", |_| denied("not now"))
        .answer("people.badges", |_| ok(json!([])))
        .start();
    fake.menu("badges", ADA);
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.starts_with("Badges") && shown.contains("No badges."), "{shown}");

    let mut fake = Fake::new("badges-lite").answer("people.get", |_| ok(json!({ "id": ADA, "name": "Ada" }))).answer("people.badges", |_| denied("Discord said no")).start();
    fake.menu("badges", ADA);
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.starts_with("Ada's Badges") && shown.contains("Discord said no"), "{shown}");
    fake.assert_clean();
}

#[test]
fn a_late_answer_for_the_previous_person_is_ignored() {
    let mut fake = Fake::new("badges-lite")
        .answer("people.get", |payload| ok(json!({ "id": payload["person"], "name": if payload["person"] == ADA { "Ada" } else { "Me" }, "own": false })))
        .answer("people.badges", |_| pending("badges"))
        .start();
    fake.menu("badges", ADA);
    fake.menu("badges", ME);
    // Ada's answer lands after the window was opened for the other person.
    let first = fake.finish("people.badges", ok(badges()));
    assert_eq!(first["person"], ADA);
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Loading the badges...") && !shown.contains("Active Developer"), "{shown}");
    fake.finish("people.badges", ok(json!([{ "id": "x", "description": "Early Supporter", "icon": ICON }])));
    let shown = words(&fake.slots["dialog"]);
    assert!(shown.contains("Early Supporter") && !shown.contains("Active Developer"), "{shown}");
    fake.assert_clean();
}
