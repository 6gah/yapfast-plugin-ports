//! A settings page in sections, for a port whose settings all live in its
//! manifest: each section a caption over the manifest form's rows for its
//! keys, as Settings groups its own.
//!
//! ```ignore
//! kit::form::show(Some("What the plugin does, in one line."), &[
//!     ("General", &["enabled", "style"]),
//!     ("Advanced", &["delay"]),
//! ]);
//! ```
//!
//! How Yapfast draws it (plugins-next3 `settings/pages/plugins.rs`
//! `custom_page`): every `settings_form` row is the manifest's form for the
//! keys it names, in the manifest's order, drawn as a card of its own; a row
//! holding only a caption right over it heads that card. So several forms with
//! key subsets on one page each draw their own card, and a key no subset names
//! is not drawn at all (an empty subset draws every shown key). Rows that
//! aren't forms (the intro, a preview, a picker) are drawn in a card of their
//! own between them. A key a `when.show` test hides is left out as on the
//! plain form; a section whose keys are all hidden shows only its caption.

use yapfast_pdk::json::{self, Value};

use crate::ui;

/// The rows of `sections`: per section, its caption (none for an empty
/// title) and the manifest form for its keys. Put them where they go among a
/// page's own rows.
pub fn sections(sections: &[(&str, &[&str])]) -> Vec<Value> {
    let mut rows = Vec::new();
    for (title, keys) in sections {
        if keys.is_empty() {
            // An empty subset would draw every key a second time.
            continue;
        }
        if !title.trim().is_empty() {
            rows.push(ui::row([ui::caption(title)]));
        }
        rows.push(ui::row([ui::settings_form(keys)]));
    }
    rows
}

/// A whole page: an optional intro line (muted, over the sections), then
/// [`sections`].
pub fn page(intro: Option<&str>, parts: &[(&str, &[&str])]) -> Value {
    let mut rows = Vec::new();
    if let Some(intro) = intro.map(str::trim).filter(|intro| !intro.is_empty()) {
        rows.push(ui::row([ui::muted(intro)]));
    }
    rows.extend(sections(parts));
    ui::tree(rows)
}

/// Draws [`page`] as the plugin's settings page (`settings.page`). Call it
/// from `activate`; it needs nothing redrawn on a setting's change, since the
/// forms show the values themselves.
pub fn show(intro: Option<&str>, parts: &[(&str, &[&str])]) {
    ui::set_slot("settings.page", page(intro, parts));
}

/// The manifest's settings that no section names, which the page would not
/// draw: for a port's unit test (`assert!(missing(MANIFEST, SECTIONS).is_empty())`).
/// A list's fields are inside their list, so only top-level keys count.
pub fn missing(manifest: &str, parts: &[(&str, &[&str])]) -> Vec<String> {
    let manifest: Value = json::from_str(manifest).unwrap_or(Value::Null);
    manifest["settings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|setting| setting["key"].as_str())
        .filter(|key| !parts.iter().any(|(_, keys)| keys.contains(key)))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::json::json;

    const PARTS: &[(&str, &[&str])] = &[("General", &["a", "b"]), ("", &["c"]), ("Empty", &[])];

    #[test]
    fn each_section_is_a_caption_over_its_form() {
        let tree = page(Some("  Does a thing.  "), PARTS);
        assert_eq!(
            tree,
            json!({ "rows": [
                { "cells": [{ "kind": "muted", "text": "Does a thing." }] },
                { "cells": [{ "kind": "caption", "text": "General" }] },
                { "cells": [{ "kind": "settings_form", "options": ["a", "b"] }] },
                { "cells": [{ "kind": "settings_form", "options": ["c"] }] },
            ] })
        );
        assert_eq!(page(Some(" "), &[])["rows"], json!([]), "no intro, no sections");
    }

    #[test]
    fn keys_no_section_names_are_found() {
        let manifest = r#"{ "settings": [
            { "key": "a", "type": "bool" }, { "key": "c", "type": "bool" },
            { "key": "d", "type": "list", "fields": [{ "key": "inner", "type": "string" }] }
        ] }"#;
        assert_eq!(missing(manifest, PARTS), ["d"]);
        assert!(missing("not json", PARTS).is_empty());
    }
}
