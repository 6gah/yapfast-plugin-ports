//! Writing the plugin's own settings, and moving a renamed or retyped one.
//!
//! [`set`] posts `settings.set` (Yapfast checks the value as its page checks
//! typing, shows it on the page and tells `settings.on_change`); a port that
//! keeps a [`Host`] uses [`Host::set`], which also keeps the new value at once.
//!
//! [`migrate`] moves a saved value once, from a setting or a stored value that
//! was renamed or retyped to its new key. Yapfast only answers `settings.get`
//! for a key the manifest declares, so an old *setting* stays declared, hidden
//! by two `when.show` tests that can't both hold, over any setting declared
//! before it (a test can't name its own setting; `empty` takes a string or a
//! list, a bool takes `is: true` and `is: false`):
//!
//! ```json
//! { "key": "old_key", "type": "string", "label": "Old", "default": "",
//!   "when": { "show": [{ "setting": "first", "empty": true }, { "setting": "first", "empty": false }] } }
//! ```
//!
//! and a custom page leaves it out of its `settings_form` keys. The move is
//! marked in storage (`kit.migrated.<old>.<new>`), so the plugin needs the
//! `storage` capability.

use serde::Serialize;
use yapfast_pdk::call::{self, HostReturn};
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::wire::method;

use crate::Host;

/// Writes one of the plugin's own settings (`settings.set`), posted: a select
/// takes its option's value, a bool `true`/`false`, a number or a string the
/// text the page would take. A `list` or `widget` setting can't be written
/// whole. Prefer [`Host::set`], which also keeps the value.
pub fn set(key: &str, value: impl Serialize) {
    let value = json::to_value(value).unwrap_or(Value::Null);
    crate::post(method::SETTINGS_SET, json!({ "key": key, "value": value }));
}

/// The storage key that marks `old` as moved to `new`.
pub fn marker(old: &str, new: &str) -> String {
    format!("kit.migrated.{old}.{new}")
}

/// What [`migrate`] did.
#[derive(Clone, Debug, PartialEq)]
pub enum Moved {
    /// Moved before (the marker is there), or nothing was saved under the
    /// old key: marked, and never tried again.
    Nothing,
    /// The old value, converted, was written to the new key.
    Moved(Value),
    /// The new key already holds a value of its own, which wins: marked.
    Kept,
    /// Yapfast was too busy to answer a read in time: try again later (the
    /// next `activate`); nothing was marked.
    Later,
}

/// Moves the value saved under `old_key` to `new_key`, once.
///
/// The old value is read as a setting when the manifest still declares
/// `old_key` (an unset one, at its default, counts as nothing saved), and as
/// a stored value otherwise. `convert` turns it into the new key's value
/// (`None` drops it). It is written as a setting (`settings.set`) when the
/// manifest declares `new_key` and it isn't a `list`, and stored otherwise
/// (a picker's storage, or a list kept by the plugin). A new setting that is
/// already off its default is left alone. Call it from `activate`, after
/// [`Host::load`].
pub fn migrate(host: &mut Host, old_key: &str, new_key: &str, convert: impl FnOnce(Value) -> Option<Value>) -> Moved {
    let mark = marker(old_key, new_key);
    match read(method::STORAGE_GET, &mark) {
        Read::Value(Value::Null) => {}
        Read::Value(_) => return Moved::Nothing,
        Read::Later => return Moved::Later,
    }
    let old = if host.declares(old_key) {
        match read(method::SETTINGS_GET, old_key) {
            Read::Value(value) if Some(&value) == host.default_of(old_key) => Value::Null,
            Read::Value(value) => value,
            Read::Later => return Moved::Later,
        }
    } else {
        match read(method::STORAGE_GET, old_key) {
            Read::Value(value) => value,
            Read::Later => return Moved::Later,
        }
    };
    let as_setting = host.declares(new_key) && !matches!(host.kind_of(new_key), Some("list" | "widget"));
    let outcome = match (old.is_null(), convert_value(old, convert)) {
        (true, _) | (false, None) => Moved::Nothing,
        (false, Some(new)) if as_setting => match read(method::SETTINGS_GET, new_key) {
            Read::Value(now) if !now.is_null() && Some(&now) != host.default_of(new_key) => Moved::Kept,
            Read::Value(_) => {
                host.set(new_key, &new);
                Moved::Moved(new)
            }
            Read::Later => return Moved::Later,
        },
        (false, Some(new)) => match read(method::STORAGE_GET, new_key) {
            Read::Value(Value::Null) => {
                host.put(new_key, &new);
                Moved::Moved(new)
            }
            Read::Value(_) => Moved::Kept,
            Read::Later => return Moved::Later,
        },
    };
    host.put(&mark, &true);
    outcome
}

fn convert_value(old: Value, convert: impl FnOnce(Value) -> Option<Value>) -> Option<Value> {
    if old.is_null() { None } else { convert(old).filter(|new| !new.is_null()) }
}

enum Read {
    Value(Value),
    Later,
}

/// One read whose "not answered in time" matters: [`Host`]'s reads fall back
/// to the default there, which would mark a move that never happened.
fn read(method: &str, key: &str) -> Read {
    match call::send(method, json!({ "key": key })) {
        Ok(HostReturn::Ok(value)) => Read::Value(value),
        Ok(HostReturn::Pending { .. }) => Read::Later,
        // Refused or failed (an undeclared key, no storage): nothing to read.
        _ => Read::Value(Value::Null),
    }
}

/// Typed-id lists the originals kept as text ("123, 456 789"): the ids in it,
/// for a converter that turns them into a picker's entries.
pub fn ids_in(text: &str) -> Vec<String> {
    text.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_names_both_keys() {
        assert_eq!(marker("ignoreUsers", "ignored"), "kit.migrated.ignoreUsers.ignored");
    }

    #[test]
    fn typed_ids_split() {
        assert_eq!(ids_in(" 123, 456  789;10 "), ["123", "456", "789", "10"]);
        assert!(ids_in("  ").is_empty());
    }

    #[test]
    fn a_converter_dropping_it_moves_nothing() {
        assert_eq!(convert_value(json!("x"), |_| None), None);
        assert_eq!(convert_value(json!("x"), |_| Some(Value::Null)), None);
        assert_eq!(convert_value(Value::Null, |_| Some(json!(1))), None);
        assert_eq!(convert_value(json!("3"), |v| v.as_str().and_then(|s| s.parse::<u32>().ok()).map(|n| json!(n))), Some(json!(3)));
    }
}
