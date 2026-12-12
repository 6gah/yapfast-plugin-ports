//! Rich Magnet Links in the helper: a magnet link gets a card with its name,
//! size and hash, a highlight over its text, and Copy and Open buttons.
use ports_harness::{Fake, words};
use serde_json::json;

/// A decoration that says nothing.
fn nothing(decoration: &serde_json::Value) -> bool {
    decoration.as_object().is_none_or(|object| object.is_empty())
}

const LINK: &str = "magnet:?xt=urn:btih:c9e15763f722f23e98a29decdfae341b98d53056&dn=Cosmos+Laundromat.mp4&xl=1572864000&tr=udp%3A%2F%2Fexplodie.org%3A6969&tr=wss%3A%2F%2Ftracker.btorrent.xyz";

#[test]
fn magnet_links_become_cards() {
    let mut fake = Fake::new("rich-magnet-links").start();
    let body = format!("here you go {LINK} enjoy");
    // Only the link's text marked: the highlight with the name on hover.
    fake.change(json!({ "show": "mark", "highlight": true, "replace": false }));
    let marked = fake.decorate("discord:1:2", "d:9", "5", &body, false);
    assert!(marked.get("tree").is_none() && marked["marks"][0]["tooltip"] == "Cosmos Laundromat.mp4 · 1.5 GB · 2 trackers", "{marked}");
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"How links show\"") && !page.contains("\"The card\""), "the card's switches only with the card: {page}");
    assert_eq!(marked["marks"][0]["text"], LINK, "the whole link is highlighted");
    assert_eq!(marked["marks"][0]["style"], "highlight");
    // By default: the card, and the link's text left as it is.
    fake.change(json!({ "show": "card", "highlight": false, "replace": false }));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"The card\"") && page.contains("trackers"), "{page}");
    let decoration = fake.decorate("discord:1:2", "d:10", "5", &body, false);
    let card = words(&decoration["tree"]);
    assert!(card.contains("Cosmos Laundromat.mp4") && card.contains("1.5 GB") && card.contains("2 trackers"), "{card}");
    // As small as the original's pill by default: the name, size and Open.
    assert!(!card.contains("c9e15763") && card.contains("Open in torrent app") && !card.contains("Copy magnet link"), "{card}");
    assert!(decoration.get("marks").is_none(), "no highlight by default: {decoration}");
    // The screenshots show the default look alone.
    fake.decorations.remove("d:9");
    fake.keep_drawings("rich-magnet-links");

    fake.change(json!({ "hash": true, "copy": true }));
    let full = words(&fake.decorate("discord:1:2", "d:12", "5", &body, false)["tree"]);
    assert!(full.contains("c9e15763f722f23e98a29decdfae341b98d53056") && full.contains("Copy magnet link"), "{full}");
    fake.click("message", "open.0", "d:10");
    assert_eq!(fake.last("open.url"), json!({ "url": LINK }));
    fake.click("message", "copy.0", "d:10");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": LINK }));
    assert_eq!(fake.toasts.last().map(String::as_str), Some("Copied the magnet link"));

    assert!(nothing(&fake.decorate("discord:1:2", "d:11", "5", "no magnets here", false)));
    fake.assert_clean();
}

#[test]
fn a_line_and_the_trackers_listed() {
    let mut fake = Fake::new("rich-magnet-links").setting("show", json!("line")).start();
    let decoration = fake.decorate("discord:1:2", "d:1", "5", LINK, false);
    assert_eq!(decoration["annotation"]["text"], "Cosmos Laundromat.mp4 · 1.5 GB · 2 trackers");
    assert!(decoration.get("tree").is_none());
    fake.change(json!({ "show": "card", "trackers": true, "highlight": false, "hash": false, "replace": false }));
    let decoration = fake.decorate("discord:1:2", "d:1", "5", LINK, false);
    let card = words(&decoration["tree"]);
    assert!(card.contains("udp://explodie.org:6969") && !card.contains("c9e15763"), "{card}");
    assert!(decoration.get("marks").is_none());
    fake.change(json!({ "own": false }));
    assert!(nothing(&fake.decorate("discord:1:2", "d:1", "5", LINK, true)));
    fake.assert_clean();
}

#[test]
fn a_link_shows_as_its_name() {
    let mut fake = Fake::new("rich-magnet-links").start();
    // On by default: the link's words become the file's name, no highlight.
    let body = format!("here {LINK} and <{LINK}> done");
    let decoration = fake.decorate("discord:1:2", "d:1", "5", &body, false);
    let swaps = decoration["replace"].as_array().expect("replace");
    assert_eq!(swaps.len(), 2, "{decoration}");
    assert_eq!(swaps[0], json!({ "from": format!("<{LINK}>"), "to": "**Cosmos Laundromat.mp4**" }), "the brackets go with it");
    assert_eq!(swaps[1], json!({ "from": LINK, "to": "**Cosmos Laundromat.mp4**" }));
    assert!(decoration.get("marks").is_none() && decoration.get("tooltips").is_none(), "{decoration}");
    // The card no longer repeats the name: size, trackers and Open stay.
    let card = words(&decoration["tree"]);
    assert!(!card.contains("Cosmos Laundromat") && card.contains("1.5 GB") && card.contains("Open in torrent app"), "{card}");
    // A name with markdown in it is escaped.
    let odd = fake.decorate("discord:1:2", "d:2", "5", "magnet:?xt=urn:btih:abc&dn=a_b*c", false);
    assert_eq!(odd["replace"][0]["to"], "**a\\_b\\*c**", "{odd}");
    // Over 500 characters can't be found: the words stay, highlighted.
    fake.change(json!({ "highlight": true }));
    let long = format!("magnet:?xt=urn:btih:abc&dn=Big&tr={}", "x".repeat(520));
    let kept = fake.decorate("discord:1:2", "d:3", "5", &long, false);
    assert!(kept.get("replace").is_none() && kept["marks"].as_array().is_some_and(|m| !m.is_empty()), "{kept}");
    assert!(words(&kept["tree"]).contains("Big"), "the card names it");
    // Off: the link's words stay.
    fake.change(json!({ "replace": false }));
    assert!(fake.decorate("discord:1:2", "d:4", "5", &body, false).get("replace").is_none());
    fake.assert_clean();
}

#[test]
fn a_link_in_code_stays_and_a_replaced_link_keeps_its_tip() {
    let mut fake = Fake::new("rich-magnet-links").start();
    fake.change(json!({ "show": "mark", "highlight": false, "replace": true }));
    let coded = fake.decorate("discord:1:2", "d:20", "5", &format!("try `{LINK}` here"), false);
    assert!(coded.get("replace").is_none(), "no swap inside code: {coded}");
    let plain = fake.decorate("discord:1:2", "d:21", "5", &format!("try {LINK} here"), false);
    assert!(plain["replace"].as_array().is_some_and(|r| !r.is_empty()), "{plain}");
    assert_eq!(plain["marks"][0]["text"], "Cosmos Laundromat.mp4", "{plain}");
    assert_eq!(plain["marks"][0]["tooltip"], "Cosmos Laundromat.mp4 · 1.5 GB · 2 trackers");
}
