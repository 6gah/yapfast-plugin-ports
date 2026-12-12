//! The plugin's settings and storage, read when they're first wanted.
//!
//! Yapfast's helper answers a setting or a stored value inside the call that
//! asks for it, hooks included. [`Host`] reads each one the first time a port
//! wants it, keeps it, follows `settings.on_change` so a changed setting is
//! read fresh, and writes storage through to the store. A read Yapfast was too
//! busy to answer in time (`pending`) falls back to the manifest's default, or
//! to what was last read, and is read again next time.
//!
//! [`Host::ask`] makes any other call: an answer that comes at once is handed
//! straight back, and one that comes later arrives in [`Host::absorb`] under
//! the tag it was given. Ports handle both the same way.

use std::cell::RefCell;
use std::collections::HashMap;

use serde::Serialize;
use serde::de::DeserializeOwned;
use yapfast_pdk::call::{self, HostReturn};
use yapfast_pdk::json::{self, Map, Value, json};
use yapfast_pdk::plugin::Context;
use yapfast_pdk::wire::method;

/// What a batch's answers changed.
#[derive(Debug, Default)]
pub struct Answers {
    /// Settings that changed in this batch, with their new values kept.
    pub settings: Vec<String>,
    /// Answers to [`Host::ask`] that came later, by the tag it was given.
    pub replies: Vec<(String, HostReturn)>,
}

impl Answers {
    /// Whether a setting changed, which a port that draws redraws on.
    pub fn touched(&self) -> bool {
        !self.settings.is_empty()
    }
}

#[derive(Debug, Default)]
pub struct Host {
    defaults: Map<String, Value>,
    /// Each declared setting's `type`, by key.
    kinds: Map<String, Value>,
    /// Settings read so far; a key is read again once a change names it.
    settings: RefCell<Map<String, Value>>,
    /// Stored values read or written so far; `Null` for one read as absent.
    stored: RefCell<Map<String, Value>>,
    out: HashMap<u64, String>,
    watch: Option<u64>,
    started: bool,
}

impl Host {
    /// Takes the manifest's defaults and asks to be told of setting changes.
    /// Call it once, from `activate`; nothing is read until it is wanted.
    pub fn load(&mut self, manifest: &str) {
        if self.started {
            return;
        }
        self.started = true;
        let manifest: Value = json::from_str(manifest).unwrap_or(Value::Null);
        for setting in manifest["settings"].as_array().into_iter().flatten() {
            if let (Some(key), Some(default)) = (setting["key"].as_str(), default_of(setting)) {
                self.defaults.insert(key.to_owned(), default);
                self.kinds.insert(key.to_owned(), setting["type"].clone());
            }
        }
        if let Ok(HostReturn::Pending { tag }) = call::send(method::SETTINGS_ON_CHANGE, json!({}))
            && let Ok(id) = tag.parse()
        {
            self.watch = Some(id);
        }
    }

    /// Reads this batch's answers: setting changes and the replies to calls
    /// that came later. Call it first thing in `answered`.
    pub fn absorb(&mut self, ctx: &Context<'_>) -> Answers {
        let mut answers = Answers::default();
        for result in ctx.results() {
            if Some(result.call) == self.watch {
                if let HostReturn::Ok(value) = &result.answer
                    && let Some(Value::Object(changed)) = value.get("changed")
                {
                    let mut settings = self.settings.borrow_mut();
                    for (key, value) in changed {
                        settings.insert(key.clone(), value.clone());
                        answers.settings.push(key.clone());
                    }
                }
                continue;
            }
            if let Some(tag) = self.out.remove(&result.call) {
                answers.replies.push((tag, result.answer.clone()));
            }
        }
        answers
    }

    /// Makes a call. An answer that comes at once is handed back; one that
    /// comes later is `None` here and arrives in [`Host::absorb`] under `tag`.
    pub fn ask(&mut self, method: &str, payload: impl Serialize, tag: &str) -> Option<HostReturn> {
        let payload = json::to_value(payload).unwrap_or(Value::Null);
        match call::send(method, payload) {
            Ok(HostReturn::Pending { tag: id }) => {
                if let Ok(id) = id.parse() {
                    self.out.insert(id, tag.to_owned());
                }
                None
            }
            Ok(answer) => Some(answer),
            Err(error) => Some(HostReturn::Error {
                message: error.to_string(),
            }),
        }
    }

    /// Reads every setting the manifest declares now, so a call with a short
    /// deadline (a decoration has 16 ms, an identity or a hook not much more)
    /// finds them kept instead of asking. Call it from `activate`, which has
    /// two seconds.
    pub fn read_all(&self) {
        let keys: Vec<String> = self.defaults.keys().cloned().collect();
        for key in keys {
            let _ = self.setting(&key);
        }
    }

    /// Whether any [`Host::ask`] is still out.
    pub fn asking(&self) -> bool {
        !self.out.is_empty()
    }

    /// One setting's value as JSON: read now the first time, then kept until
    /// a change names it.
    pub fn setting(&self, key: &str) -> Option<Value> {
        if let Some(value) = self.settings.borrow().get(key) {
            return Some(value.clone());
        }
        match call::send(method::SETTINGS_GET, json!({ "key": key })) {
            Ok(HostReturn::Ok(value)) if !value.is_null() => {
                self.settings.borrow_mut().insert(key.to_owned(), value.clone());
                Some(value)
            }
            // Unset, or not answered in time: the manifest's default.
            _ => self.defaults.get(key).cloned(),
        }
    }

    pub fn string(&self, key: &str) -> String {
        match self.setting(key) {
            Some(Value::String(text)) => text,
            Some(Value::Number(number)) => number.to_string(),
            _ => String::new(),
        }
    }

    pub fn boolean(&self, key: &str) -> bool {
        self.setting(key).and_then(|value| value.as_bool()).unwrap_or(false)
    }

    pub fn number(&self, key: &str) -> f64 {
        match self.setting(key) {
            Some(value) => value
                .as_f64()
                .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
                .unwrap_or(0.0),
            None => 0.0,
        }
    }

    pub fn integer(&self, key: &str) -> i64 {
        self.number(key).round() as i64
    }

    /// A `list` setting's rows, each an object of its fields.
    pub fn rows(&self, key: &str) -> Vec<Map<String, Value>> {
        match self.setting(key) {
            Some(Value::Array(rows)) => rows.iter().filter_map(|row| row.as_object().cloned()).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether the manifest declares the setting `key`.
    pub fn declares(&self, key: &str) -> bool {
        self.defaults.contains_key(key)
    }

    /// A declared setting's default, as an unset one reads.
    pub fn default_of(&self, key: &str) -> Option<&Value> {
        self.defaults.get(key)
    }

    /// A declared setting's `type` (`string`, `bool`, `select`, `list`…).
    pub fn kind_of(&self, key: &str) -> Option<&str> {
        self.kinds.get(key).and_then(Value::as_str)
    }

    /// Writes one of the plugin's own settings (`settings.set`), as the
    /// person would on its page, and keeps the new value at once: Yapfast
    /// checks it as the page checks typing, shows it on the page and tells
    /// `settings.on_change`. A `list` or `widget` setting can't be written
    /// whole (Yapfast refuses it); a select takes its option's value.
    pub fn set(&mut self, key: &str, value: impl Serialize) {
        let Ok(value) = json::to_value(value) else { return };
        self.settings.borrow_mut().insert(key.to_owned(), value.clone());
        crate::settings::set(key, value);
    }

    /// One stored value: read now the first time, then kept.
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let known = self.stored.borrow().get(key).cloned();
        let value = match known {
            Some(value) => value,
            None => match call::send(method::STORAGE_GET, json!({ "key": key })) {
                Ok(HostReturn::Ok(value)) => {
                    self.stored.borrow_mut().insert(key.to_owned(), value.clone());
                    value
                }
                _ => return None,
            },
        };
        if value.is_null() {
            return None;
        }
        json::from_value(value).ok()
    }

    /// Stores one value, here and in the plugin's store.
    pub fn put<T: Serialize>(&mut self, key: &str, value: &T) {
        let Ok(value) = json::to_value(value) else { return };
        self.stored.borrow_mut().insert(key.to_owned(), value.clone());
        crate::post(method::STORAGE_SET, json!({ "key": key, "value": value }));
    }

    /// Forgets one stored value, here and in the store.
    pub fn remove(&mut self, key: &str) {
        self.stored.borrow_mut().insert(key.to_owned(), Value::Null);
        crate::post(method::STORAGE_DELETE, json!({ "key": key }));
    }
}

/// A setting's default, as Yapfast fills an unset one in.
fn default_of(setting: &Value) -> Option<Value> {
    if let Some(default) = setting.get("default") {
        return Some(default.clone());
    }
    Some(match setting["type"].as_str()? {
        "bool" => json!(false),
        "string" => json!(""),
        "list" => json!([]),
        "select" => {
            let first = &setting["options"][0];
            first.get("value").cloned().unwrap_or_else(|| first.clone())
        }
        "slider" | "number" | "integer" => setting.get("min").cloned().unwrap_or(json!(0)),
        _ => return None,
    })
}

/// One field of a list row, as text; empty when it isn't there.
pub fn field(row: &Map<String, Value>, key: &str) -> String {
    match row.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Bool(on)) => on.to_string(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

/// One bool field of a list row.
pub fn flag(row: &Map<String, Value>, key: &str, default: bool) -> bool {
    row.get(key).and_then(Value::as_bool).unwrap_or(default)
}
