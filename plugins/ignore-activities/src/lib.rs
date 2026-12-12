//! IgnoreActivities: keeps chosen activities off the status Yapfast publishes.
//!
//! A port of Vencord's IgnoreActivities (GPL-3.0-or-later, Nuckyz, Kylie; Equicord's copy is the
//! same). The original patches Discord's local activity store; Yapfast's `activity_pre_publish`
//! hook hands over the activities about to be published and takes the list to publish instead, so
//! an ignored activity is left out of the status only. Settings: a filter list with Whitelist or
//! Blacklist mode, a switch per activity kind, and per-app ignores picked from the activities
//! Yapfast has seen. Both lists live in storage and are edited on the plugin's own page.

use kit::{Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Activities remembered for the page's list.
const SEEN: usize = 30;
/// Most entries one list keeps.
const MOST: usize = 200;

/// An app or game, by its application id, or its name when it has none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct App {
    pub key: String,
    pub name: String,
}

#[derive(Default)]
struct IgnoreActivities {
    host: Host,
    /// Apps ignored one by one (the original's `ignoredActivities`).
    ignored: Vec<App>,
    /// The filter list (the original's `idsList`).
    filter: Vec<App>,
    /// (name, application id, type) of what was seen being published, newest first.
    seen: Vec<(String, String, u64)>,
    seen_dirty: bool,
    /// What is typed in the add box.
    typed: String,
}

fn type_label(kind: u64) -> &'static str {
    match kind {
        0 => "Playing",
        1 => "Streaming",
        2 => "Listening",
        3 => "Watching",
        5 => "Competing",
        _ => "Activity",
    }
}

/// How an activity is named in a list: its application id, or its name.
fn key_of(activity: &Value) -> String {
    let id = activity["application_id"].as_str().unwrap_or_default();
    if id.is_empty() { kit::hooks::activity_name(activity).to_owned() } else { id.to_owned() }
}

fn listed(list: &[App], activity: &Value) -> bool {
    let id = activity["application_id"].as_str().unwrap_or_default();
    let name = kit::hooks::activity_name(activity);
    list.iter().any(|app| (!id.is_empty() && app.key == id) || (!name.is_empty() && app.key.eq_ignore_ascii_case(name)))
}

/// The original's `isActivityNotIgnored`, inverted: whether `activity` stays off the status.
pub fn ignored(whitelist: bool, kinds: [bool; 5], ignored: &[App], filter: &[App], activity: &Value) -> bool {
    if kit::hooks::is_custom_status(activity) {
        return false;
    }
    let on_filter = listed(filter, activity);
    let by_kind = match kit::hooks::activity_type(activity) {
        0 => kinds[0],
        1 => kinds[1],
        2 => kinds[2],
        3 => kinds[3],
        5 => kinds[4],
        _ => false,
    };
    // A filter-list app is decided by the mode alone, as the original's `isActivityTypeIgnored` does.
    if if on_filter { !whitelist } else { by_kind } {
        return true;
    }
    listed(ignored, activity) && !(whitelist && on_filter)
}

impl IgnoreActivities {
    fn whitelist(&self) -> bool {
        self.host.string("list_mode") != "blacklist"
    }

    fn kinds(&self) -> [bool; 5] {
        ["ignore_playing", "ignore_streaming", "ignore_listening", "ignore_watching", "ignore_competing"].map(|key| self.host.boolean(key))
    }

    fn save(&mut self) {
        let (ignored, filter) = (self.ignored.clone(), self.filter.clone());
        self.host.put("ignored", &ignored);
        self.host.put("filter", &filter);
    }

    fn remember(&mut self, given: &[Value]) {
        let before = self.seen.clone();
        for activity in given {
            let name = kit::hooks::activity_name(activity).to_owned();
            if kit::hooks::is_custom_status(activity) || name.is_empty() {
                continue;
            }
            let id = activity["application_id"].as_str().unwrap_or_default().to_owned();
            let kind = kit::hooks::activity_type(activity);
            self.seen.retain(|(n, i, _)| !(n == &name && i == &id));
            self.seen.insert(0, (name, id, kind));
        }
        self.seen.truncate(SEEN);
        // The hook has 150 ms: only note the change; the timer redraws.
        if self.seen != before && !self.seen_dirty {
            self.seen_dirty = true;
            let _ = timers::after(0, "seen");
        }
    }

    fn app_row(prefix: &str, index: usize, app: &App, sub: &str, action: &str, label: &str) -> Value {
        let title = if app.name.is_empty() { app.key.clone() } else { app.name.clone() };
        ui::row([ui::list_row("", &title, sub, false, [ui::ghost(&format!("{prefix}.{index}.{action}"), label)])])
    }

    fn page(&self) {
        let mut rows = vec![
            ui::row([ui::muted(
                "Keeps activities off your status only. A game Yapfast detects still shows as detected in Settings > Games, as the original's does; it is just left out of what others see.",
            )]),
            ui::row([ui::settings_form(&[])]),
            ui::row([ui::caption("Ignored apps")]),
        ];
        if self.ignored.is_empty() {
            rows.push(ui::row([ui::empty_state("eye-off", "No app is ignored", "Ignore an app from the list of what Yapfast has seen below, or add one by its ID or name.")]));
        }
        for (index, app) in self.ignored.iter().enumerate() {
            rows.push(Self::app_row("ignored", index, app, &app.key, "remove", "Allow again"));
        }
        rows.push(ui::row([ui::caption(if self.whitelist() { "Filter list (never ignored)" } else { "Filter list (always ignored)" })]));
        rows.push(ui::row([ui::muted(
            "Application IDs or names of Rich Presence apps. In Whitelist mode these are never ignored, not even by the kinds above; in Blacklist mode they are always ignored.",
        )]));
        for (index, app) in self.filter.iter().enumerate() {
            rows.push(Self::app_row("filter", index, app, &app.key, "remove", "Remove"));
        }
        rows.push(ui::row([ui::input("add.key", "Application ID or name", ""), ui::secondary("add.ignored", "Ignore app"), ui::secondary("add.filter", "Add to filter list")]));
        rows.push(ui::row([ui::caption("Seen running")]));
        if self.seen.is_empty() {
            rows.push(ui::row([ui::muted("None seen yet. A game or app you run shows here once Yapfast publishes it.")]));
        }
        for (index, (name, id, kind)) in self.seen.iter().enumerate() {
            let sub = if id.is_empty() { type_label(*kind).to_owned() } else { format!("{} \u{b7} {id}", type_label(*kind)) };
            let app = App { key: if id.is_empty() { name.clone() } else { id.clone() }, name: name.clone() };
            let (action, label) = if self.ignored.iter().any(|one| one.key == app.key) { ("allow", "Allow again") } else { ("ignore", "Ignore") };
            rows.push(Self::app_row("seen", index, &app, &sub, action, label));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn add(&mut self, filter: bool, app: App) {
        let list = if filter { &mut self.filter } else { &mut self.ignored };
        if app.key.is_empty() || list.len() >= MOST || list.iter().any(|one| one.key == app.key) {
            return;
        }
        list.push(app);
        self.save();
    }

    fn edit(&mut self, id: &str, value: &str) {
        if id == "add.key" {
            self.typed = value.chars().take(120).collect::<String>().trim().to_owned();
            return;
        }
        if let Some(which) = id.strip_prefix("add.") {
            let key = std::mem::take(&mut self.typed);
            self.add(which == "filter", App { key: key.clone(), name: key });
            return;
        }
        let Some((list, rest)) = id.split_once('.') else { return };
        let Some((index, action)) = rest.split_once('.') else { return };
        let Ok(index) = index.parse::<usize>() else { return };
        match (list, action) {
            ("ignored", "remove") if index < self.ignored.len() => {
                self.ignored.remove(index);
                self.save();
            }
            ("filter", "remove") if index < self.filter.len() => {
                self.filter.remove(index);
                self.save();
            }
            ("seen", "ignore") | ("seen", "allow") if index < self.seen.len() => {
                let (name, id, _) = self.seen[index].clone();
                let key = if id.is_empty() { name.clone() } else { id };
                if action == "ignore" {
                    self.add(false, App { key, name });
                } else if let Some(at) = self.ignored.iter().position(|one| one.key == key) {
                    self.ignored.remove(at);
                    self.save();
                }
            }
            _ => {}
        }
    }
}

impl Plugin for IgnoreActivities {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not inside the hook's 25 ms.
        self.host.read_all();
        self.ignored = self.host.get("ignored").unwrap_or_default();
        self.filter = self.host.get("filter").unwrap_or_default();
        self.seen = self.host.get::<Vec<(String, String, u64)>>("seen").unwrap_or_default();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, value, .. } = input else { return };
        if slot != "settings.page" {
            return;
        }
        self.edit(&id, &value);
        if id != "add.key" {
            self.page();
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "seen" && self.seen_dirty {
            self.seen_dirty = false;
            let seen = self.seen.clone();
            self.host.put("seen", &seen);
            self.page();
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(given) = hook.activities() else { return Ok(HookOutcome::unchanged()) };
        self.remember(given);
        let (whitelist, kinds) = (self.whitelist(), self.kinds());
        let kept: Vec<Value> = given.iter().filter(|a| !ignored(whitelist, kinds, &self.ignored, &self.filter, a)).cloned().collect();
        Ok(if kept.len() == given.len() { HookOutcome::unchanged() } else { HookOutcome::activities(kept) })
    }
}

yapfast_plugin!(IgnoreActivities);

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: &str, name: &str, kind: u64) -> Value {
        if id.is_empty() { json!({ "type": kind, "name": name }) } else { json!({ "type": kind, "name": name, "application_id": id }) }
    }

    fn app(key: &str) -> App {
        App { key: key.into(), name: key.into() }
    }

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["settings"].as_array().unwrap().len(), 6);
    }

    #[test]
    fn nothing_is_ignored_by_default() {
        assert!(!ignored(true, [false; 5], &[], &[], &game("1", "Minecraft", 0)));
    }

    #[test]
    fn a_kind_can_be_ignored_and_a_whitelisted_app_is_the_exception() {
        let kinds = [true, false, false, false, false];
        assert!(ignored(true, kinds, &[], &[], &game("1", "Minecraft", 0)));
        assert!(!ignored(true, kinds, &[], &[], &game("1", "Minecraft", 2)));
        assert!(!ignored(true, kinds, &[], &[app("1")], &game("1", "Minecraft", 0)), "whitelisted");
        assert!(ignored(false, [false; 5], &[], &[app("1")], &game("1", "Minecraft", 0)), "blacklisted");
    }

    #[test]
    fn one_app_by_id_or_by_name() {
        assert!(ignored(true, [false; 5], &[app("1")], &[], &game("1", "Minecraft", 0)));
        assert!(ignored(true, [false; 5], &[app("minecraft")], &[], &game("", "Minecraft", 0)), "a detected game has no id");
        assert!(!ignored(true, [false; 5], &[app("2")], &[], &game("1", "Minecraft", 0)));
        assert!(!ignored(true, [false; 5], &[app("1")], &[app("1")], &game("1", "Minecraft", 0)), "the whitelist beats it");
    }

    #[test]
    fn the_custom_status_is_never_touched() {
        assert!(!ignored(false, [true; 5], &[], &[app("Custom Status")], &json!({ "type": 4, "name": "Custom Status" })));
    }
}
