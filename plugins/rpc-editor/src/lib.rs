//! RPCEditor: edit what Yapfast publishes for the games and apps you run.
//!
//! Re-implemented from the behaviour of Equicord's RPCEditor (rules per
//! application id that change an activity's type, name, details, state,
//! images and timestamps, with `:name:`-style variables); no code of it is
//! used. Yapfast's `activity_pre_publish` hook hands over the activities
//! about to be published and takes the list to publish instead.

use kit::{Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::json::{Map, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Apps remembered for the "Running activities" list.
const SEEN: usize = 24;

/// Most rules the page keeps.
const MOST: usize = 100;

#[derive(Default)]
struct RpcEditor {
    host: Host,
    seen: Vec<(String, String)>,
    rules: Vec<Rule>,
    /// The rule open for editing.
    open: Option<usize>,
    /// `seen` changed in the hook and is not stored or drawn yet.
    seen_dirty: bool,
}

/// One rule, as the person set it up on the page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub on: bool,
    pub app: String,
    pub kind: String,
    pub stream_url: String,
    pub name: String,
    pub details: String,
    pub state: String,
    pub large_text: String,
    pub large_image: String,
    pub small_text: String,
    pub small_image: String,
    pub hide_assets: bool,
    pub hide_timestamps: bool,
    pub hide: bool,
}

impl Default for Rule {
    fn default() -> Self {
        Rule {
            on: true,
            app: String::new(),
            kind: "keep".into(),
            stream_url: String::new(),
            name: String::new(),
            details: String::new(),
            state: String::new(),
            large_text: String::new(),
            large_image: String::new(),
            small_text: String::new(),
            small_image: String::new(),
            hide_assets: false,
            hide_timestamps: false,
            hide: false,
        }
    }
}

const KINDS: [(&str, &str); 6] = [
    ("keep", "Keep as it is"),
    ("playing", "Playing"),
    ("streaming", "Streaming"),
    ("listening", "Listening"),
    ("watching", "Watching"),
    ("competing", "Competing"),
];

impl Rule {
    /// Whether the rule is for `activity`: its application id, or (a game
    /// Yapfast detected has none) its name, whatever the case.
    pub fn applies(&self, activity: &Value) -> bool {
        if !self.on || self.app.is_empty() {
            return false;
        }
        let id = activity["application_id"].as_str().unwrap_or_default();
        (!id.is_empty() && id == self.app) || kit::hooks::activity_name(activity).eq_ignore_ascii_case(&self.app)
    }

    /// The activity with the rule's edits, none when the rule hides it.
    pub fn edit(&self, activity: &Value) -> Option<Value> {
        if self.hide {
            return None;
        }
        let mut out = activity.clone();
        let Some(map) = out.as_object_mut() else { return Some(out) };
        let code = match self.kind.as_str() {
            "playing" => Some(0),
            "streaming" => Some(1),
            "listening" => Some(2),
            "watching" => Some(3),
            "competing" => Some(5),
            _ => None,
        };
        if let Some(code) = code {
            map.insert("type".into(), json!(code));
        }
        if code == Some(1) && !self.stream_url.is_empty() {
            map.insert("url".into(), json!(self.stream_url));
        }
        if !self.name.is_empty() {
            let name = fill(&self.name, activity);
            // An activity can't go without a name: "null" leaves it.
            if !name.is_empty() {
                map.insert("name".into(), json!(name));
            }
        }
        for (key, text) in [("details", &self.details), ("state", &self.state)] {
            if !text.is_empty() {
                set_or_clear(map, key, fill(text, activity));
            }
        }
        if self.hide_assets {
            map.remove("assets");
        } else {
            let mut assets = map.get("assets").and_then(Value::as_object).cloned().unwrap_or_default();
            for (key, text) in [
                ("large_text", &self.large_text),
                ("large_image", &self.large_image),
                ("small_text", &self.small_text),
                ("small_image", &self.small_image),
            ] {
                if !text.is_empty() {
                    set_or_clear(&mut assets, key, fill(text, activity));
                }
            }
            if assets.is_empty() {
                map.remove("assets");
            } else {
                map.insert("assets".into(), Value::Object(assets));
            }
        }
        if self.hide_timestamps {
            map.remove("timestamps");
        }
        Some(out)
    }
}

fn set_or_clear(map: &mut Map<String, Value>, key: &str, text: String) {
    if text.is_empty() {
        map.remove(key);
    } else {
        map.insert(key.into(), json!(text));
    }
}

/// A rule's text with the original activity's parts filled in for
/// `:name:`, `:details:`, `:state:`, `:large_image:`, `:large_text:`,
/// `:small_image:` and `:small_text:`; the word `null` is an empty line.
pub fn fill(text: &str, original: &Value) -> String {
    if text == "null" {
        return String::new();
    }
    let part = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    text.replace(":name:", &part(&original["name"]))
        .replace(":details:", &part(&original["details"]))
        .replace(":state:", &part(&original["state"]))
        .replace(":large_image:", &part(&original["assets"]["large_image"]))
        .replace(":large_text:", &part(&original["assets"]["large_text"]))
        .replace(":small_image:", &part(&original["assets"]["small_image"]))
        .replace(":small_text:", &part(&original["assets"]["small_text"]))
}

/// The activities to publish: every rule applied in order to the
/// activities it is for; `None` when nothing changes.
pub fn rewrite(rules: &[Rule], given: &[Value]) -> Option<Vec<Value>> {
    let mut out = Vec::with_capacity(given.len());
    for activity in given {
        let mut current = Some(activity.clone());
        if !kit::hooks::is_custom_status(activity) {
            for rule in rules {
                let Some(now) = current.as_ref() else { break };
                if rule.applies(now) {
                    current = rule.edit(now);
                }
            }
        }
        out.extend(current);
    }
    (out != given).then_some(out)
}

/// What a widget of the page did.
#[derive(Debug, PartialEq)]
enum Edit {
    None,
    /// Only the layout changes (open, close): redraw.
    Redraw,
    /// Text typed: save, no redraw (the box keeps its focus).
    Typed,
    /// Anything else: save and redraw.
    Changed,
}

fn label_of(kind: &str) -> &'static str {
    KINDS.iter().find(|(value, _)| *value == kind).map_or(KINDS[0].1, |(_, label)| label)
}

impl RpcEditor {
    /// One labelled text box of an open rule.
    fn text_row(index: usize, field: &str, label: &str, hint: &str, value: &str) -> Value {
        ui::row([ui::setting(label, hint, ui::input(&format!("rule.{index}.{field}"), label, value))])
    }

    fn rule_rows(&self, index: usize, rule: &Rule) -> Vec<Value> {
        let id = |field: &str| format!("rule.{index}.{field}");
        let title = format!("Application {}", index + 1);
        let mut part = vec![
            ui::row([ui::setting_with(
                &title,
                "",
                [ui::small(ui::ghost(&id("close"), "Close")), ui::small(ui::ghost(&id("delete"), "Delete"))],
            )]),
            ui::row([ui::switch(&id("on"), "Apply edits to app", "Turn this rule off without losing it", rule.on)]),
            Self::text_row(index, "app", "Application ID or name", "The ID of the app or game, or its name as your profile shows it", &rule.app),
        ];
        if !self.seen.is_empty() {
            let options: Vec<(String, String)> = self.seen.iter().map(|(name, id)| (Self::seen_label(name, id), String::new())).collect();
            part.push(ui::row([ui::setting(
                "Pick a running app",
                "Fills in the application ID from an app seen running",
                ui::picker_with_icons(&id("pick"), "", &options, ""),
            )]));
        }
        let kinds: Vec<&str> = KINDS.iter().map(|(_, label)| *label).collect();
        part.push(ui::row([ui::setting("New activity type", "", ui::dropdown(&id("kind"), "", &kinds, label_of(&rule.kind)))]));
        if rule.kind == "streaming" {
            part.push(Self::text_row(index, "stream_url", "Stream URL", "Must be a YouTube or Twitch address", &rule.stream_url));
        }
        let playing = rule.kind == "playing" || rule.kind == "keep";
        let (first, second, third) = if playing { ("(first line)", "(second line)", "(third line)") } else { ("", "(first line)", "(second line)") };
        part.push(Self::text_row(index, "name", &format!("New name {first}").trim_end().to_owned(), "", &rule.name));
        part.push(Self::text_row(index, "details", &format!("New details {second}"), "", &rule.details));
        part.push(Self::text_row(index, "state", &format!("New state {third}"), "", &rule.state));
        if !rule.hide_assets {
            part.push(Self::text_row(index, "large_text", "Large image text", "", &rule.large_text));
            part.push(Self::text_row(index, "large_image", "Large image URL or key", "", &rule.large_image));
            part.push(Self::text_row(index, "small_text", "Small image text", "", &rule.small_text));
            part.push(Self::text_row(index, "small_image", "Small image URL or key", "", &rule.small_image));
        }
        part.push(ui::row([ui::switch(&id("hide_assets"), "Hide assets", "Leave out the large and small images", rule.hide_assets)]));
        part.push(ui::row([ui::switch(&id("hide_timestamps"), "Hide timestamps", "Leave out the elapsed or remaining time", rule.hide_timestamps)]));
        part.push(ui::row([ui::switch(&id("hide"), "Hide this activity completely", "Publish nothing for this app. For a game Yapfast detects, Settings > Games > Never show as a game does this too; this one works by rule, matches by name or ID, and also covers an app's own Rich Presence", rule.hide)]));
        vec![ui::card(part.into_iter().flat_map(|row| row["cells"].as_array().cloned().unwrap_or_default()))]
    }

    fn seen_label(name: &str, id: &str) -> String {
        if id.is_empty() { name.to_owned() } else { format!("{name} ({id})") }
    }

    /// The rule a person's page widget changed.
    fn input(&mut self, id: &str, value: &str) -> Edit {
        let Some(rest) = id.strip_prefix("rule.") else { return Edit::None };
        if rest == "new" {
            if self.rules.len() >= MOST {
                return Edit::None;
            }
            self.rules.push(Rule::default());
            self.open = Some(self.rules.len() - 1);
            return Edit::Changed;
        }
        let Some((index, what)) = rest.split_once('.') else { return Edit::None };
        let Ok(index) = index.parse::<usize>() else { return Edit::None };
        if index >= self.rules.len() {
            return Edit::None;
        }
        let on = value == "true";
        let seen = self.seen.clone();
        let rule = &mut self.rules[index];
        let text: String = value.chars().take(300).collect();
        match what {
            "open" => {
                self.open = Some(index);
                return Edit::Redraw;
            }
            "close" => {
                self.open = None;
                return Edit::Redraw;
            }
            "delete" => {
                self.rules.remove(index);
                self.open = None;
                return Edit::Changed;
            }
            "on" => rule.on = on,
            "hide_assets" => rule.hide_assets = on,
            "hide_timestamps" => rule.hide_timestamps = on,
            "hide" => rule.hide = on,
            "kind" => {
                rule.kind = KINDS.iter().find(|(_, label)| *label == value).map_or("keep", |(kind, _)| kind).to_owned();
            }
            "pick" => {
                let Some((name, app)) = seen.iter().find(|(name, app)| Self::seen_label(name, app) == value) else { return Edit::None };
                rule.app = if app.is_empty() { name.clone() } else { app.clone() };
            }
            "app" => {
                rule.app = text.trim().to_owned();
                return Edit::Typed;
            }
            "stream_url" => rule.stream_url = text.trim().to_owned(),
            "name" => rule.name = text,
            "details" => rule.details = text,
            "state" => rule.state = text,
            "large_text" => rule.large_text = text,
            "large_image" => rule.large_image = text,
            "small_text" => rule.small_text = text,
            "small_image" => rule.small_image = text,
            _ => return Edit::None,
        }
        if matches!(what, "name" | "details" | "state" | "large_text" | "large_image" | "small_text" | "small_image" | "stream_url") {
            return Edit::Typed;
        }
        Edit::Changed
    }

    fn save(&mut self) {
        let rules = self.rules.clone();
        self.host.put("rules", &rules);
    }

    /// The settings page: the master switch, the rules, the apps seen
    /// running and the variables.
    fn page(&self) {
        let mut rows = vec![
            ui::row([ui::muted(
                "Changes what Yapfast publishes as your activity for the apps you name. There is no limit on what you can set: what others see on your profile is your responsibility, and Discord's rules still apply to it.",
            )]),
            ui::row([ui::settings_form(&["on"])]),
            ui::row([ui::caption(&if self.rules.is_empty() { "Applications".to_owned() } else { format!("Applications \u{b7} {}", self.rules.len()) })]),
        ];
        if self.rules.is_empty() {
            rows.push(ui::row([ui::empty_state("pencil", "No rules yet", "Add an application, then say what to change about its activity.")]));
        }
        for (index, rule) in self.rules.iter().enumerate() {
            if self.open == Some(index) {
                rows.extend(self.rule_rows(index, rule));
                continue;
            }
            let title = if rule.app.is_empty() { "No application yet".to_owned() } else { rule.app.clone() };
            let what = if rule.hide { "Hidden".to_owned() } else { label_of(&rule.kind).to_owned() };
            let sub = format!("Application {} \u{b7} {what}{}", index + 1, if rule.on { "" } else { " \u{b7} Off" });
            rows.push(ui::row([ui::list_row("", &title, &sub, false, [ui::ghost(&format!("rule.{index}.open"), "Edit")])]));
        }
        if self.rules.len() < MOST {
            rows.push(ui::row([ui::secondary("rule.new", "Add application")]));
        }
        rows.push(ui::row([ui::caption("Running activities")]));
        if self.seen.is_empty() {
            rows.push(ui::row([ui::muted("None seen yet. A game or app you run shows here with its application ID.")]));
        }
        for (name, id) in &self.seen {
            rows.push(ui::row([ui::muted(&Self::seen_label(name, id))]));
        }
        rows.push(ui::row([ui::caption("Variables")]));
        rows.push(ui::row([ui::muted(
            "In every field except the stream URL: :name:, :details:, :state:, :large_image:, :large_text:, :small_image:, :small_text: stand for the original's text. Leave a field empty to keep it as it is; write null to clear it.",
        )]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// Remembers the apps in `given` for the page.
    fn remember(&mut self, given: &[Value]) {
        let before = self.seen.clone();
        for activity in given.iter().rev() {
            if kit::hooks::is_custom_status(activity) {
                continue;
            }
            let name = kit::hooks::activity_name(activity).to_owned();
            let id = activity["application_id"].as_str().unwrap_or_default().to_owned();
            if name.is_empty() {
                continue;
            }
            self.seen.retain(|(n, i)| !(n == &name && i == &id));
            self.seen.insert(0, (name, id));
        }
        self.seen.truncate(SEEN);
        // The hook has 150 ms: only note the change; the timer stores and redraws.
        if self.seen != before && !self.seen_dirty {
            self.seen_dirty = true;
            let _ = timers::after(0, "seen");
        }
    }
}

impl Plugin for RpcEditor {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not inside the hook's 25 ms.
        self.host.read_all();
        self.seen = self.host.get("seen").unwrap_or_default();
        self.rules = self.host.get("rules").unwrap_or_default();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, value, .. } = input else { return };
        if slot != "settings.page" {
            return;
        }
        match self.input(&id, &value) {
            Edit::None => {}
            Edit::Redraw => self.page(),
            Edit::Typed => self.save(),
            Edit::Changed => {
                self.save();
                self.page();
            }
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "seen" && self.seen_dirty {
            self.seen_dirty = false;
            let value = self.seen.clone();
            self.host.put("seen", &value);
            self.page();
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(given) = hook.activities() else { return Ok(HookOutcome::unchanged()) };
        self.remember(given);
        if !self.host.boolean("on") {
            return Ok(HookOutcome::unchanged());
        }
        Ok(match rewrite(&self.rules, given) {
            Some(list) => HookOutcome::activities(list.into_iter().take(kit::hooks::ACTIVITIES).collect()),
            None => HookOutcome::unchanged(),
        })
    }
}

yapfast_plugin!(RpcEditor);

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Value {
        json!({ "type": 0, "name": "Minecraft", "application_id": "111111111111111111", "details": "Survival",
                "state": "Day 3", "timestamps": { "start": 5 },
                "assets": { "large_image": "mc", "large_text": "Blocks", "small_image": "s", "small_text": "Steve" } })
    }

    fn rule(app: &str) -> Rule {
        Rule { on: true, app: app.into(), ..Rule::default() }
    }

    #[test]
    fn manifest_parses_and_page_names_every_setting() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
        let keys: Vec<_> = manifest["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap()).collect();
        assert_eq!(keys, ["on"]);
    }

    #[test]
    fn variables_and_null() {
        assert_eq!(fill(":name: (:state:)", &game()), "Minecraft (Day 3)");
        assert_eq!(fill("null", &game()), "");
        assert_eq!(fill(":small_text:/:large_image:", &game()), "Steve/mc");
    }

    #[test]
    fn matches_by_id_or_name() {
        assert!(rule("111111111111111111").applies(&game()));
        assert!(rule("minecraft").applies(&game()));
        assert!(!rule("222").applies(&game()));
        assert!(!rule("").applies(&game()));
        assert!(!Rule { on: false, ..rule("minecraft") }.applies(&game()));
    }

    #[test]
    fn edits_type_text_and_images() {
        let r = Rule { kind: "watching".into(), name: "Watching :name:".into(), state: "null".into(), large_image: "https://x/y.png".into(), ..rule("minecraft") };
        let edited = r.edit(&game()).unwrap();
        assert_eq!(edited["type"], 3);
        assert_eq!(edited["name"], "Watching Minecraft");
        assert_eq!(edited["details"], "Survival");
        assert!(edited.get("state").is_none());
        assert_eq!(edited["assets"]["large_image"], "https://x/y.png");
        assert_eq!(edited["assets"]["small_text"], "Steve");
        assert_eq!(edited["timestamps"]["start"], 5);
    }

    #[test]
    fn streaming_takes_its_url_and_hide_switches_work() {
        let r = Rule { kind: "streaming".into(), stream_url: "https://twitch.tv/a".into(), hide_assets: true, hide_timestamps: true, ..rule("minecraft") };
        let edited = r.edit(&game()).unwrap();
        assert_eq!((edited["type"].as_u64(), edited["url"].as_str()), (Some(1), Some("https://twitch.tv/a")));
        assert!(edited.get("assets").is_none() && edited.get("timestamps").is_none());
        assert!(Rule { hide: true, ..rule("minecraft") }.edit(&game()).is_none());
    }

    #[test]
    fn rewrite_leaves_others_and_the_custom_status() {
        let custom = json!({ "type": 4, "name": "Custom Status", "state": "hi" });
        let other = json!({ "type": 2, "name": "Spotify" });
        let given = vec![game(), custom.clone(), other.clone()];
        assert!(rewrite(&[rule("999")], &given).is_none());
        let out = rewrite(&[Rule { hide: true, ..rule("Minecraft") }], &given).unwrap();
        assert_eq!(out, vec![custom.clone(), other.clone()]);
        let out = rewrite(&[Rule { name: "A".into(), ..rule("Minecraft") }, Rule { details: "B".into(), ..rule("A") }], &given).unwrap();
        assert_eq!((out[0]["name"].as_str(), out[0]["details"].as_str()), (Some("A"), Some("B")), "rules run in order");
        assert_eq!(out[1], custom);
    }

    #[test]
    fn the_page_edits_rules() {
        let mut editor = RpcEditor::default();
        assert_eq!(editor.input("rule.new", ""), Edit::Changed);
        assert_eq!(editor.input("rule.0.app", " Minecraft "), Edit::Typed);
        assert_eq!(editor.input("rule.0.kind", "Streaming"), Edit::Changed);
        assert_eq!(editor.input("rule.0.name", "Hello :name:"), Edit::Typed);
        assert_eq!(editor.input("rule.0.hide_assets", "true"), Edit::Changed);
        assert_eq!((editor.rules[0].app.as_str(), editor.rules[0].kind.as_str()), ("Minecraft", "streaming"));
        assert!(editor.rules[0].hide_assets);
        editor.seen = vec![("Game".into(), "42".into())];
        assert_eq!(editor.input("rule.0.pick", "Game (42)"), Edit::Changed);
        assert_eq!(editor.rules[0].app, "42");
        let page = json!(editor.rule_rows(0, &editor.rules[0].clone())).to_string();
        assert!(page.contains("rule.0.stream_url") && !page.contains("rule.0.large_text"), "{page}");
        assert_eq!(editor.input("rule.0.delete", ""), Edit::Changed);
        assert!(editor.rules.is_empty());
        assert_eq!(editor.input("rule.4.open", ""), Edit::None);
    }
}
