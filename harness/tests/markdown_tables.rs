//! Markdown Tables in the helper: a table in the text is drawn as a table.
use ports_harness::Fake;
use serde_json::{Value, json};

const TABLE: &str = "see this\n| Name | Qty |\n|---|---:|\n| apples | 3 |\n| pears | 5 |";
const SOURCE: &str = "| Name | Qty |\n|---|---:|\n| apples | 3 |\n| pears | 5 |";

fn rows(card: &Value) -> &Vec<Value> {
    card["tree"]["rows"].as_array().unwrap_or_else(|| panic!("no tree: {card}"))
}

#[test]
fn a_table_becomes_a_table_widget_and_its_text_goes() {
    let mut fake = Fake::new("markdown-tables").start();
    let card = fake.decorate("discord:1:2", "d:1", "9", TABLE, false);
    let table = &rows(&card)[0]["cells"][0];
    assert_eq!(table["kind"], "table", "{card}");
    // The header is the first row, in bold, as the original's.
    assert!(table["header"].as_array().is_none_or(Vec::is_empty), "{table}");
    assert_eq!(table["table"], json!([["**Name**", "**Qty**"], ["apples", "3"], ["pears", "5"]]));
    // The pipes text is shown as nothing (with the line break before it, as it ends the message): "see this" stays.
    assert_eq!(card["replace"], json!([{ "from": format!("\n{SOURCE}"), "to": "" }]), "{card}");
    fake.change(json!({ "markdown": false }));
    let plain = fake.decorate("discord:1:2", "d:3", "9", TABLE, false);
    assert_eq!(rows(&plain)[0]["cells"][0]["header"], json!(["Name", "Qty"]), "no Markdown: the widget's own header");
    assert!(fake.decorate("discord:1:2", "d:2", "9", "just | a pipe", false).is_null());
    fake.assert_clean();
}

#[test]
fn the_text_of_a_table_in_the_middle_takes_its_line_break() {
    let mut fake = Fake::new("markdown-tables").start();
    let card = fake.decorate("discord:1:2", "d:1", "9", &format!("before\n{SOURCE}\nafter"), false);
    assert_eq!(card["replace"][0]["from"], format!("{SOURCE}\n"), "{card}");
    let card = fake.decorate("discord:1:2", "d:2", "9", &format!("{SOURCE}\nafter"), false);
    assert_eq!(card["replace"][0]["from"], format!("{SOURCE}\n"), "{card}");
}

#[test]
fn the_text_can_stay_above_the_table() {
    let mut fake = Fake::new("markdown-tables").setting("hide_source", json!(false)).start();
    let card = fake.decorate("discord:1:2", "d:1", "9", TABLE, false);
    assert!(card.get("replace").is_none(), "{card}");
    assert_eq!(rows(&card)[0]["cells"][0]["kind"], "table");
}

#[test]
fn aligned_text_replaces_the_table_in_place() {
    let mut fake = Fake::new("markdown-tables").setting("style", json!("text")).start();
    let card = fake.decorate("discord:1:2", "d:1", "9", TABLE, false);
    assert!(card.get("tree").is_none(), "no widget, no toggle: {card}");
    assert_eq!(card["replace"][0]["from"], SOURCE);
    assert_eq!(card["replace"][0]["to"], "```\n| Name   | Qty |\n|--------|-----|\n| apples |   3 |\n| pears  |   5 |\n```");
    fake.change(json!({ "rows": 1, "max_cell": 8 }));
    let cut = fake.decorate("discord:1:2", "d:2", "9", "| Name | Qty |\n|---|---|\n| a very long cell | 1 |\n| b | 2 |", false);
    let text = cut["replace"][0]["to"].as_str().unwrap();
    assert!(text.contains("a very …") && text.contains("… 1 more rows"), "{text}");
    fake.assert_clean();
}

#[test]
fn long_tables_are_cut_and_say_so() {
    let mut body = String::from("| n | v |\n|---|---|\n");
    for i in 0..30 {
        body.push_str(&format!("| r{i} | {i} |\n"));
    }
    let mut fake = Fake::new("markdown-tables").setting("rows", json!(5)).setting("mine", json!(false)).start();
    let card = fake.decorate("discord:1:2", "d:1", "9", &body, false);
    assert_eq!(rows(&card)[0]["cells"][0]["table"].as_array().unwrap().len(), 6, "the header and 5 rows");
    assert!(ports_harness::words(&card["tree"]).contains("25 more rows not drawn"));
    // 500-character pieces, the first one's words shown as nothing.
    assert!(card["replace"].as_array().unwrap().iter().all(|s| s["from"].as_str().unwrap().chars().count() <= 500 && s["to"] == ""), "{card}");
    assert!(fake.decorate("discord:1:2", "d:2", "9", TABLE, true).is_null());
}

#[test]
fn code_blocks_and_one_table_too_wide_to_take_away_stay_as_they_are() {
    let mut fake = Fake::new("markdown-tables").start();
    assert!(fake.decorate("discord:1:2", "d:1", "9", &format!("```\n{SOURCE}\n```"), false).is_null());
    let wide = format!("| a | b |\n|---|---|\n| {} | 1 |", "x".repeat(520));
    let card = fake.decorate("discord:1:2", "d:2", "9", &wide, false);
    assert!(card.get("replace").is_none(), "a line over 500 characters can't be found: {card}");
    assert_eq!(rows(&card)[0]["cells"][0]["kind"], "table");
}

#[test]
fn drawn_for_the_screenshots() {
    let mut fake = Fake::new("markdown-tables").start();
    let body = "the plan\n| Who | Task | When | Notes |\n|---|---|---|---|\n| Ada | **Design** the new settings page | Monday | waiting on the copy from Bob, who is away |\n| Bob | Copy | Tuesday | `draft.md` |\n| Cy | Review | Friday | ~~maybe~~ yes |";
    let card = fake.decorate("discord:1:2", "d:1", "9", body, false);
    assert_eq!(rows(&card)[0]["cells"][0]["kind"], "table", "{card}");
    fake.assert_clean();
    fake.keep_drawings("markdown-tables");
}

#[test]
fn the_table_raw_toggle_when_not_hidden() {
    let mut fake = Fake::new("markdown-tables").start();
    let card = fake.decorate("discord:1:2", "d:1", "9", TABLE, false);
    assert_eq!(rows(&card)[0]["cells"][0]["kind"], "table", "hidden by default, as the original");
    fake.change(json!({ "hide_toggle": false }));
    let card = fake.decorate("discord:1:2", "d:1", "9", TABLE, false);
    assert_eq!(rows(&card)[0]["cells"][0], json!({ "kind": "segmented", "id": "view", "options": ["Table", "Raw"], "value": "Table" }));
    assert_eq!(rows(&card)[1]["cells"][0]["kind"], "table");
    fake.set_widget("message", "view", "Raw", "d:1");
    assert!(!fake.called_with("ui.redecorate").is_empty());
    let card = fake.decorate("discord:1:2", "d:1", "9", TABLE, false);
    assert_eq!(rows(&card).len(), 1, "Raw: only the toggle; {card}");
    assert_eq!(rows(&card)[0]["cells"][0]["value"], "Raw");
    // The table's own text, as markdown code, is the original's Raw.
    assert_eq!(card["replace"], json!([{ "from": SOURCE, "to": format!("```markdown\n{SOURCE}\n```") }]), "{card}");
    let other = fake.decorate("discord:1:2", "d:2", "9", TABLE, false);
    assert_eq!(rows(&other)[1]["cells"][0]["kind"], "table", "another message keeps its table");
    fake.set_widget("message", "view", "Table", "d:1");
    assert_eq!(rows(&fake.decorate("discord:1:2", "d:1", "9", TABLE, false))[1]["cells"][0]["kind"], "table");
    fake.keep_drawings("markdown-tables-toggle");
    fake.assert_clean();
}

#[test]
fn the_toggle_works_for_aligned_text_too() {
    let mut fake = Fake::new("markdown-tables").setting("style", json!("text")).setting("hide_toggle", json!(false)).start();
    let card = fake.decorate("discord:1:2", "d:1", "9", TABLE, false);
    assert_eq!(rows(&card).len(), 1);
    assert!(card["replace"][0]["to"].as_str().unwrap().starts_with("```\n| Name"));
    fake.set_widget("message", "view", "Raw", "d:1");
    let card = fake.decorate("discord:1:2", "d:1", "9", TABLE, false);
    assert!(card["replace"][0]["to"].as_str().unwrap().starts_with("```markdown\n"));
}
