//! Decor in the helper: a person is looked up through Decor's API, and their
//! decoration answered from then on.
use ports_harness::{Fake, http_text};
use serde_json::json;

#[test]
fn a_decoration_is_looked_up_then_answered() {
    let id = "886685857560539176";
    let mut fake = Fake::new("decor").setting("animate", json!(false)).start();
    assert_eq!(fake.identity(id, None, "x"), json!(null));
    let asked = fake.finish("http.fetch", http_text(200, &format!("{{\"{id}\":\"a_cafe\"}}")));
    assert!(asked["url"].as_str().unwrap().starts_with("https://decor.fieryflames.dev/api/users?ids="));
    fake.clear();
    assert_eq!(fake.identity(id, None, "x"), json!({ "decoration": "https://ugc.decor.fieryflames.dev/cafe.png" }));
    assert!(fake.methods().is_empty(), "an identity asks nothing once known, the time included: {:?}", fake.methods());
    fake.keep_drawings("decor");
    fake.assert_clean();
}
