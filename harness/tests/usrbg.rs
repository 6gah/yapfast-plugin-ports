//! USRBG in the helper: a person is checked with a HEAD, and once known their
//! banner is answered.
use ports_harness::{Fake, ok};
use serde_json::json;

#[test]
fn a_banner_is_looked_up_then_answered() {
    let mut fake = Fake::new("usrbg").start();
    let id = "457729810345623558";
    assert_eq!(fake.identity(id, None, "x"), json!(null));
    let asked = fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "", "bytes": 0 })));
    assert_eq!(asked["method"], "HEAD");
    assert_eq!(asked["url"], format!("https://usrbg.is-hardly.online/usrbg/v2/{id}"));
    fake.clear();
    assert_eq!(fake.identity(id, None, "x"), json!({ "banner": format!("https://usrbg.is-hardly.online/usrbg/v2/{id}") }));
    assert!(fake.methods().is_empty(), "an identity asks nothing once known, the time included: {:?}", fake.methods());
    fake.keep_drawings("usrbg");
    let other = "123456789012345678";
    fake.identity(other, None, "y");
    fake.finish("http.fetch", ok(json!({ "status": 404, "headers": [], "url": "", "bytes": 0 })));
    assert_eq!(fake.identity(other, None, "y"), json!(null));
    assert_eq!(fake.waiting("http.fetch").len(), 0, "a 404 is remembered too");
    fake.assert_clean();
}

#[test]
fn a_found_banner_refreshes_the_card() {
    let mut fake = Fake::new("usrbg").start();
    fake.identity("457729810345623558", None, "x");
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "", "bytes": 0 })));
    assert_eq!(fake.called_with("identity.refresh").len(), 1);
}
