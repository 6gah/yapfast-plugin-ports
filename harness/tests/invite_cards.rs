//! Invite Cards in the helper: a link in a message is looked up once, drawn as
//! the PR's card (Join / Joined / Copy link / invalid), and pressed buttons
//! open the invite or copy its link.
use ports_harness::{Fake, ok, pending, words};
use serde_json::{Value, json};

const ROOM: &str = "discord:1:2";

fn error(message: &str) -> Value {
    json!({ "error": { "message": message } })
}

fn server(member: bool) -> Value {
    json!({ "code": "x", "server": "discord:9", "name": "Cat Club", "icon": "https://cdn.discordapp.com/icons/9/a.png",
        "room": "discord:9:3", "channel": "general", "voice": false, "members": 12345, "online": 678, "member": member })
}

/// A row asked twice: the first draws the placeholder while the lookup is out,
/// the lookup's answer redraws, the second is the card.
fn card_of(fake: &mut Fake, message: &str, body: &str, own: bool) -> Value {
    fake.decorate(ROOM, message, "5", body, own);
    fake.decorate(ROOM, message, "5", body, own)
}

fn started(member: bool) -> Fake {
    Fake::new("invite-cards").invite_card(server(member)).start()
}

#[test]
fn a_link_gets_a_card_with_counts_and_join() {
    let mut fake = started(false);
    let out = card_of(&mut fake, "7", "come https://discord.gg/abc now", false);
    assert_eq!(fake.called_with("discord.invite")[0], json!({ "code": "abc" }));
    let shown = words(&out["tree"]);
    for want in ["You've been invited to join a server", "Cat Club", "Join"] {
        assert!(shown.contains(want), "{want}: {shown}");
    }
    assert!(out["tree"].to_string().contains("678 Online \u{b7} 12,345 Members"), "{out}");
    assert!(!shown.contains("Joined"), "{shown}");
    assert!(out["tree"].to_string().contains("copy.abc") && out["tree"].to_string().contains("Copy link"));
    // The card is one framed (embed) row with the server's icon on the item.
    assert!(out["tree"].to_string().contains("cdn.discordapp.com/icons/9/a.png"));
    fake.keep_drawings("invite-cards");
    fake.assert_clean();
}

#[test]
fn each_invite_is_looked_up_once_and_only_ten_cards() {
    let mut fake = started(false);
    fake.decorate(ROOM, "7", "5", "https://discord.gg/abc https://discord.com/invite/abc <https://discord.gg/def>", false);
    fake.decorate(ROOM, "8", "5", "again https://discord.gg/abc", false);
    let asked: Vec<String> = fake.called_with("discord.invite").iter().map(|p| p["code"].as_str().unwrap().to_owned()).collect();
    assert_eq!(asked, ["abc", "def"]);
    let body: String = (0..14).map(|n| format!("https://discord.gg/code{n:02} ")).collect();
    let out = card_of(&mut fake, "9", &body, false);
    assert_eq!(out["tree"]["rows"].as_array().unwrap().len(), 10);
    fake.assert_clean();
}

#[test]
fn member_says_joined_and_opens_the_server() {
    let mut fake = started(true);
    let out = card_of(&mut fake, "7", "https://discord.gg/abc", true);
    let shown = words(&out["tree"]);
    assert!(shown.contains("You sent an invite to join a server") && shown.contains("Joined"), "{shown}");
    fake.click("message", "join.abc", "7");
    assert_eq!(fake.api.opened_invites, ["abc"]);
    fake.assert_clean();
}

#[test]
fn join_opens_the_invite_and_a_joined_server_flips_the_card() {
    let mut fake = started(false);
    fake.decorate(ROOM, "7", "5", "https://discord.gg/abc", false);
    fake.click("message", "join.abc", "7");
    assert_eq!(fake.api.opened_invites, ["abc"]);
    fake.clear();
    fake.event("server_join", None, None, true, json!({ "server": "discord:9", "name": "Cat Club" }));
    assert_eq!(fake.called_with("ui.redecorate").len(), 1);
    let out = fake.decorate(ROOM, "7", "5", "https://discord.gg/abc", false);
    assert!(words(&out["tree"]).contains("Joined"));
    fake.event("server_remove", None, None, true, json!({ "server": "discord:9", "name": "Cat Club" }));
    let out = fake.decorate(ROOM, "7", "5", "https://discord.gg/abc", false);
    assert!(!words(&out["tree"]).contains("Joined"));
    fake.assert_clean();
}

#[test]
fn copy_link_copies_and_says_copied() {
    let mut fake = started(false);
    fake.decorate(ROOM, "7", "5", "https://discord.gg/abc", false);
    fake.click("message", "copy.abc", "7");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "https://discord.gg/abc" }));
    let out = fake.decorate(ROOM, "7", "5", "https://discord.gg/abc", false);
    assert!(out["tree"].to_string().contains("Copied"));
    fake.tick("uncopy");
    let out = fake.decorate(ROOM, "7", "5", "https://discord.gg/abc", false);
    assert!(out["tree"].to_string().contains("Copy link"));
    fake.assert_clean();
}

#[test]
fn an_unknown_invite_is_discords_invalid_card_and_an_outage_draws_nothing() {
    let mut fake = Fake::new("invite-cards")
        .answer("discord.invite", |asked| if asked["code"] == "gone" { error("This invite is invalid or has expired.") } else { error("Discord is out of reach") })
        .start();
    let out = card_of(&mut fake, "7", "https://discord.gg/gone", false);
    let shown = words(&out["tree"]);
    assert!(shown.contains("You received an invite, but") && shown.contains("Invalid Invite") && shown.contains("Ask 5 for a new invite"), "{shown}"); // the harness names an author by its id
    let own = card_of(&mut fake, "8", "https://discord.gg/gone", true);
    assert!(words(&own["tree"]).contains("Try sending a new invite"));
    // An outage: no card, not kept, and asked again after the retry timer.
    assert_eq!(card_of(&mut fake, "9", "https://discord.gg/down", false), Value::Null);
    assert_eq!(fake.called_with("discord.invite").iter().filter(|p| p["code"] == "down").count(), 1);
    fake.tick("retry");
    card_of(&mut fake, "9", "https://discord.gg/down", false);
    assert_eq!(fake.called_with("discord.invite").iter().filter(|p| p["code"] == "down").count(), 2);
    fake.assert_clean();
}

#[test]
fn a_late_answer_redraws_the_row() {
    let mut fake = Fake::new("invite-cards").answer("discord.invite", |_| pending("late")).start();
    let out = fake.decorate(ROOM, "7", "5", "https://discord.gg/abc", false);
    assert!(words(&out["tree"]).contains("Resolving invite"), "{out}");
    fake.clear();
    fake.finish("discord.invite", ok(server(false)));
    assert_eq!(fake.called_with("ui.redecorate").len(), 1);
    let out = fake.decorate(ROOM, "7", "5", "https://discord.gg/abc", false);
    assert!(words(&out["tree"]).contains("Cat Club"));
    fake.assert_clean();
}

#[test]
fn settings_change_what_is_drawn() {
    let mut fake = Fake::new("invite-cards")
        .invite_card(server(false))
        .setting("show_header", json!(false))
        .setting("show_online", json!(false))
        .setting("copy_button", json!(false))
        .setting("max_cards", json!(1))
        .start();
    let out = card_of(&mut fake, "7", "https://discord.gg/abc https://discord.gg/def", false);
    let shown = words(&out["tree"]);
    let tree = out["tree"].to_string();
    assert!(!shown.contains("invited") && !tree.contains("Online") && tree.contains("12,345 Members"), "{shown}");
    assert!(!out["tree"].to_string().contains("copy.") && out["tree"]["rows"].as_array().unwrap().len() == 1);
    // Your own messages and invalid cards can be left out.
    fake.change(json!({ "own_messages": false }));
    assert_eq!(fake.decorate(ROOM, "8", "5", "https://discord.gg/abc", true), Value::Null);
    fake.assert_clean();
}

#[test]
fn no_link_no_card_and_no_unasked_calls() {
    let mut fake = started(false);
    for body in ["hello", "https://discord.com/channels/1/2", "discord.gg/abc without a scheme", ""] {
        assert_eq!(fake.decorate(ROOM, "7", "5", body, false), Value::Null, "{body}");
    }
    assert!(fake.called_with("discord.invite").is_empty());
    assert!(fake.called_with("ui.open_invite").is_empty() && fake.called_with("clipboard.write").is_empty());
    fake.assert_clean();
}
