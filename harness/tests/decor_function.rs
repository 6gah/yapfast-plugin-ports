//! Decor with the real identity request: `person` is a BARE snowflake, the lookup URL carries
//! a JSON array of that bare id, and the answer is a picture URL on Decor's CDN.
use ports_harness::{Fake, http_text, real};
use serde_json::json;

fn decoded(url: &str) -> String {
    // Percent-decode the `ids` value.
    let raw = url.split("ids=").nth(1).unwrap();
    let mut out = Vec::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            out.push(u8::from_str_radix(&raw[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

#[test]
fn the_bare_id_is_looked_up_as_a_json_array_and_the_picture_is_a_cdn_url() {
    let mut fake = Fake::new("decor").start();
    assert!(fake.identity(real::ALICE, Some(real::GUILD), "Alice").is_null());
    let asked = fake.finish("http.fetch", http_text(200, &format!("{{\"{}\":\"a_cafe123\"}}", real::ALICE)));
    let url = asked["url"].as_str().unwrap();
    assert_eq!(decoded(url), format!("[\"{}\"]", real::ALICE), "{url}");
    assert!(url.starts_with("https://decor.fieryflames.dev/api/users?ids="));
    // Animated by default; `animate` off drops the a_ prefix.
    assert_eq!(fake.identity(real::ALICE, None, "Alice"), json!({ "decoration": "https://ugc.decor.fieryflames.dev/a_cafe123.png" }));
    fake.change(json!({ "animate": false }));
    assert_eq!(fake.identity(real::ALICE, None, "Alice"), json!({ "decoration": "https://ugc.decor.fieryflames.dev/cafe123.png" }));
    // A person Decor has nobody for: nothing drawn, and not asked again within the hours.
    assert!(fake.identity(real::BOB, None, "Bob").is_null());
    fake.finish("http.fetch", http_text(200, "{}"));
    fake.clear();
    assert!(fake.identity(real::BOB, None, "Bob").is_null());
    assert!(fake.called_with("http.fetch").is_empty());
}

/// A prefixed id (never sent for identity, but a timeline author is) must not become part of the
/// URL as `discord:<id>`.
#[test]
fn no_yapfast_id_shape_reaches_the_url() {
    let mut fake = Fake::new("decor").start();
    fake.identity(&real::person_id(real::ALICE), None, "Alice");
    let url = fake.last("http.fetch")["url"].as_str().unwrap().to_owned();
    assert_eq!(decoded(&url), format!("[\"{}\"]", real::ALICE));
}
