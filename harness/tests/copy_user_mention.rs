//! Copy User Mention in the helper: the menu row copies a mention.
use ports_harness::Fake;
use serde_json::json;

#[test]
fn the_row_copies_the_mention() {
    let mut fake = Fake::new("copy-user-mention").start();
    fake.menu("copy", "123456789012345678");
    assert_eq!(fake.last("clipboard.write"), json!({ "text": "<@123456789012345678>" }));
    assert!(fake.called_with("composer.insert").is_empty(), "Yapfast's own Mention row does the composer part");
    assert!(!fake.toasts.iter().any(|t| t.contains("Copied")), "the original copies silently");
    fake.keep_drawings("copy-user-mention");
    fake.menu("copy", "nobody");
    assert_eq!(fake.called_with("clipboard.write").len(), 1);
    fake.assert_clean();
}
