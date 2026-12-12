//! Shiki Codeblocks in the helper: a block is answered with spans that spell
//! it, coloured by language, and a skipped language stays plain.
use ports_harness::Fake;
use serde_json::json;

fn spelled(spans: &serde_json::Value) -> String {
    spans.as_array().unwrap().iter().map(|s| s["text"].as_str().unwrap()).collect()
}

#[test]
fn blocks_are_coloured_and_spelled_exactly() {
    let mut fake = Fake::new("shiki-codeblocks").start();
    let text = "fn main() {\n    let s = \"hi\"; // greet\n    println!(\"{s} {}\", 42);\n}";
    let spans = fake.code_block(Some("rust"), text);
    assert_eq!(spelled(&spans), text);
    let tones: Vec<&str> = spans.as_array().unwrap().iter().map(|s| s["tone"].as_str().unwrap()).collect();
    for tone in ["keyword", "function", "string", "comment", "number"] {
        assert!(tones.contains(&tone), "{tone} in {spans}");
    }
    let py = "def f():\n    return None  # nothing";
    assert_eq!(spelled(&fake.code_block(Some("py"), py)), py);
    let guessed = fake.code_block(None, "int x = 1; /* c */");
    assert!(guessed.is_array());
    assert_eq!(fake.code_block(Some("txt"), "plain words"), json!(null));
    assert_eq!(fake.code_block(Some("ansi"), "\u{1b}[31mred"), json!(null), "Equicord's default: ansi stays Yapfast's");
    // The rich fixture's block, for the screenshot.
    let fixture = "fn load(path: &Path) -> Result<Theme, Error> {\n    let text = std::fs::read_to_string(path)?;\n    // this clones the whole map every frame\n    let theme: Theme = serde_json::from_str(&text)?;\n    Ok(theme.clone())\n}";
    fake.answers_kept.clear();
    assert_eq!(spelled(&fake.code_block(Some("rust"), fixture)), fixture);
    fake.keep_drawings("shiki-codeblocks");
    fake.assert_clean();
}

#[test]
fn types_can_take_another_tone() {
    let mut fake = Fake::new("shiki-codeblocks").start();
    let tone_of = |spans: &serde_json::Value, word: &str| spans.as_array().unwrap().iter().find(|s| s["text"] == word).map(|s| s["tone"].clone());
    let spans = fake.code_block(Some("rust"), "let x: Theme = 1;");
    assert_eq!(tone_of(&spans, "Theme"), Some(json!("type")), "{spans}");
    fake.change(json!({ "types_as": "function" }));
    let spans = fake.code_block(Some("rust"), "let y: Theme = 1;");
    assert_eq!(tone_of(&spans, "Theme"), Some(json!("function")), "{spans}");
}

#[test]
fn guessing_can_be_turned_off() {
    let mut fake = Fake::new("shiki-codeblocks").setting("guess", json!(false)).start();
    assert_eq!(fake.code_block(None, "int x = 1;"), json!(null));
    assert!(fake.code_block(Some("c"), "int x = 1;").is_array());
}
