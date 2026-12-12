//! Show Badges In Chat in the helper: a person's profile badges (asked of
//! Discord with `people.badges`) and the Vencord and Equicord lists become
//! pictures on the author line, in the member list and on a DM's row.
use ports_harness::{Fake, http_text, ok, pending};
use serde_json::json;

const ADA: &str = "100000000000000001";
/// Vendicated, in Vencord's own list of contributors.
const VEE: &str = "343383572805058560";
const ICON: &str = "https://cdn.discordapp.com/badge-icons/a.png";
const NITRO: &str = "https://cdn.discordapp.com/badge-icons/n.png";

fn badges() -> serde_json::Value {
    json!([
        { "id": "hypesquad_house_1", "description": "HypeSquad Bravery", "icon": ICON },
        { "id": "premium", "description": "Subscriber since Jan 1", "icon": NITRO }
    ])
}

fn fake() -> ports_harness::Builder {
    Fake::new("show-badges-in-chat").answer("people.badges", |_| ok(badges())).answer("http.fetch", |_| http_text(404, "{}"))
}

#[test]
fn profile_badges_beside_the_name() {
    let mut fake = fake().start();
    // Asked on sight; the answer came at once, so the same row already shows it on the next ask.
    fake.decorate("discord:1:2", "d:1", ADA, "hi", false);
    assert_eq!(fake.called_with("people.badges"), vec![json!({ "person": ADA })]);
    let row = fake.decorate("discord:1:2", "d:2", ADA, "again", false);
    let images = &row["author"][0]["images"];
    assert_eq!(images[0], json!({ "src": ICON, "tooltip": "HypeSquad Bravery" }), "{row}");
    // Nitro stands after the profile badges (positions 6 and 7).
    assert_eq!(images[1]["tooltip"], "Subscriber since Jan 1");
    assert!(row["author"][0].get("text").is_none_or(|text| text == ""));
    assert_eq!(fake.called_with("people.badges").len(), 1, "kept, not asked again");
    fake.keep_drawings("show-badges-in-chat");
    fake.assert_clean();
}

#[test]
fn the_member_list_and_the_places() {
    let mut fake = fake().start();
    fake.member_with(ADA, "ada", false, &[], &[], false, "0");
    let badge = fake.member_with(ADA, "ada", false, &[], &[], false, "0");
    assert_eq!(badge["images"][1]["src"], NITRO, "{badge}");
    // Chat off: nothing under messages, the member list keeps its badges.
    fake.change(json!({ "in_chat": false }));
    assert!(fake.decorate("discord:1:2", "d:3", ADA, "x", false).get("author").is_none());
    fake.change(json!({ "in_chat": true }));
    // Nitro moved to the front by its position.
    fake.change(json!({ "pos_discord_nitro": 0 }));
    let row = fake.decorate("discord:1:2", "d:4", ADA, "x", false);
    assert_eq!(row["author"][0]["images"][0]["tooltip"], "Subscriber since Jan 1", "{row}");
    // A kind hidden, a family kept out of chat.
    fake.change(json!({ "show_discord_nitro": false }));
    fake.change(json!({ "where_hypesquad_bravery": "members" }));
    assert!(fake.decorate("discord:1:2", "d:5", ADA, "x", false).get("author").is_none());
    assert_eq!(fake.member_with(ADA, "ada", false, &[], &[], false, "0")["images"].as_array().map(Vec::len), Some(1));
    fake.assert_clean();
}

#[test]
fn contributors_and_donors() {
    let vencord = json!({ ADA: [{ "tooltip": "read if cute", "badge": "https://badges.vencord.dev/badges/1/a.gif" }] }).to_string();
    let mut fake = Fake::new("show-badges-in-chat")
        .answer("people.badges", |_| ok(json!([])))
        .answer("http.fetch", move |payload| if payload["url"].as_str().is_some_and(|url| url.contains("vencord")) { http_text(200, &vencord) } else { http_text(404, "{}") })
        .start();
    fake.decorate("discord:1:2", "d:1", ADA, "hi", false);
    let row = fake.decorate("discord:1:2", "d:2", ADA, "hi", false);
    assert_eq!(row["author"][0]["images"][0], json!({ "src": "https://badges.vencord.dev/badges/1/a.gif", "tooltip": "read if cute" }), "{row}");
    // A Vencord contributor gets that badge; someone in neither list gets none.
    fake.decorate("discord:1:2", "d:3", VEE, "x", false);
    let dev = fake.decorate("discord:1:2", "d:4", VEE, "x", false);
    assert_eq!(dev["author"][0]["images"][1]["tooltip"], "Vencord Contributor", "Equicord's badge first, by position: {dev}");
    assert!(fake.decorate("discord:1:2", "d:5", "100000000000000002", "x", false).get("author").is_none());
    fake.assert_clean();
}

fn asked(fake: &Fake) -> Vec<String> {
    fake.called_with("people.badges").iter().map(|asked| asked["person"].as_str().unwrap_or_default().to_owned()).collect()
}

/// BetterDiscord's queue: one profile at a time, the next a second after the
/// answer. Someone on screen in chat goes before the DM list's people, and
/// the DM list asks only for its first twenty rows.
#[test]
fn the_people_on_screen_go_first_and_the_dm_list_asks_for_its_first_rows() {
    let dms: Vec<serde_json::Value> = (0..30)
        .map(|at| json!({ "id": format!("discord:@me:{}", 900 + at), "dm": true, "group": false, "members": [format!("2000000000000000{at:02}")] }))
        .collect();
    let mut fake = Fake::new("show-badges-in-chat")
        .answer("rooms.list", move |_| ok(json!(dms.clone())))
        .answer("people.badges", |_| pending("badges"))
        .answer("http.fetch", |_| http_text(404, "{}"))
        .start();
    // The first DM's person is asked as the plugin starts; Ada writes in chat meanwhile.
    assert_eq!(asked(&fake), ["200000000000000000"]);
    assert!(fake.decorate("discord:1:2", "d:1", ADA, "hi", false).get("author").is_none(), "nothing, and no room, until it is known");
    fake.finish("people.badges", ok(json!([])));
    // Not at once: a second after the answer.
    fake.tick("pump");
    assert_eq!(asked(&fake).len(), 1);
    fake.clock_ms += 1_000;
    fake.tick("pump");
    assert_eq!(asked(&fake), ["200000000000000000", ADA], "the chat author jumps the DM list");
    fake.finish("people.badges", ok(badges()));
    let row = fake.decorate("discord:1:2", "d:2", ADA, "hi", false);
    assert_eq!(row["author"][0]["images"][0]["src"], ICON, "{row}");
    for _ in 0..40 {
        fake.clock_ms += 1_000;
        fake.tick("pump");
        if !fake.waiting("people.badges").is_empty() {
            fake.finish("people.badges", ok(json!([])));
        }
    }
    let all = asked(&fake);
    assert_eq!(all.len(), 21, "twenty DM rows and Ada: {all:?}");
    assert!(!all.iter().any(|person| person == "200000000000000020"));
    fake.assert_clean();
}

/// A profile that never answers is given up after thirty seconds, as
/// BetterDiscord's queue does, and the next person is asked.
#[test]
fn a_lost_answer_does_not_stop_the_queue() {
    let mut fake = Fake::new("show-badges-in-chat")
        .answer("people.badges", |_| pending("badges"))
        .answer("http.fetch", |_| http_text(404, "{}"))
        .start();
    let bob = "100000000000000002";
    fake.decorate("discord:1:2", "d:1", ADA, "hi", false);
    fake.decorate("discord:1:2", "d:2", bob, "hi", false);
    assert_eq!(asked(&fake), [ADA]);
    fake.clock_ms += 10_000;
    fake.tick("pump");
    assert_eq!(asked(&fake), [ADA], "still waiting");
    fake.clock_ms += 20_000;
    fake.tick("pump");
    assert_eq!(asked(&fake), [ADA, bob]);
    fake.assert_clean();
}
