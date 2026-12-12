//! Custom RPC: an activity of the person's own on their profile.
//!
//! Re-implemented from the behaviour of Vencord's CustomRPC (GPL-3.0); no code
//! of it is used. Yapfast publishes the activity with `activity.set` after its
//! own game or song, and uploads http pictures through Discord's external
//! assets, as a game using Rich Presence would.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Map, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Rpc {
    host: Host,
    started: u64,
    shown: Option<Value>,
    /// Minutes east of UTC, from app.locale.
    offset_minutes: i64,
    /// Vencord's RPC profiles, kept in storage; the settings are the
    /// selected one's fields.
    profiles: Vec<Profile>,
    selected: String,
}

/// The settings a profile holds: every one but Enable Presence.
pub const PROFILE_KEYS: &[&str] = &[
    "kind", "app_id", "name", "details", "state", "stream_url", "party_size", "party_max", "party_id", "large_image",
    "large_text", "small_image", "small_text", "button1", "url1", "button2", "url2", "timer", "start", "end",
];

/// One of Vencord's RPC profiles: its name and its fields' values.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub values: Map<String, Value>,
}

/// The names the Profile select shows, one per profile and unique, then
/// Vencord's "Add profile".
pub fn profile_names(profiles: &[Profile]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for profile in profiles {
        let base = if profile.label.trim().is_empty() { "Unnamed profile".to_owned() } else { profile.label.trim().to_owned() };
        let mut name = base.clone();
        let mut n = 2;
        while names.contains(&name) || name == "Add profile" {
            name = format!("{base} ({n})");
            n += 1;
        }
        names.push(name);
    }
    names.push("Add profile".to_owned());
    names
}

/// The `activity.set` payload for these settings, or `None` with nothing to show.
/// The start of today on the person's clock, in ms, for Vencord's "Same as
/// your current time" (the timer shows the time of day).
pub fn local_midnight(now_ms: u64, offset_minutes: i64) -> u64 {
    let day = 86_400_000i64;
    let local = now_ms as i64 + offset_minutes * 60_000;
    (now_ms as i64 - local.rem_euclid(day)).max(0) as u64
}

pub fn activity(get: &dyn Fn(&str) -> String, started: u64, midnight: u64) -> Option<Value> {
    let name = get("name");
    if name.trim().is_empty() {
        return None;
    }
    let mut out = Map::new();
    out.insert("name".into(), json!(name.trim()));
    out.insert("kind".into(), json!(get("kind")));
    // Yapfast refuses the whole activity for a picture with no Discord application
    // (a number of up to 20 digits) or an http one, so those pictures are left out.
    let app = get("app_id");
    let app = app.trim();
    let app_ok = !app.is_empty() && app.len() <= 20 && app.bytes().all(|b| b.is_ascii_digit());
    for key in ["details", "state", "large_image", "large_text", "small_image", "small_text"] {
        let value = get(key);
        let value = value.trim();
        let picture = key.ends_with("_image");
        if value.is_empty() || (picture && (!app_ok || value.starts_with("http://"))) {
            continue;
        }
        out.insert(key.into(), json!(value));
    }
    if get("kind") == "streaming" {
        let url = get("stream_url");
        // The addresses Discord shows as streaming (and Yapfast accepts).
        let streams = ["https://twitch.tv/", "https://www.twitch.tv/", "https://youtube.com/", "https://www.youtube.com/"];
        if streams.iter().any(|start| url.starts_with(start)) {
            out.insert("url".into(), json!(url));
        } else {
            // Discord shows a stream only with its Twitch or YouTube address.
            out.insert("kind".into(), json!("playing"));
        }
    }
    let party_size: u64 = get("party_size").parse().unwrap_or(0);
    let party_max: u64 = get("party_max").parse().unwrap_or(0);
    if party_max > 0 {
        let mut party = Map::new();
        let id = get("party_id");
        if !id.trim().is_empty() {
            party.insert("id".into(), json!(id.trim()));
        }
        party.insert("size".into(), json!([party_size.min(party_max), party_max]));
        out.insert("party".into(), Value::Object(party));
    }
    if app_ok {
        out.insert("application_id".into(), json!(app));
    }
    match get("timer").as_str() {
        "since_start" if started > 0 => {
            out.insert("start_ms".into(), json!(started));
        }
        "time" if midnight > 0 => {
            out.insert("start_ms".into(), json!(midnight));
        }
        "custom" => {
            let start: u64 = get("start").parse().unwrap_or(0);
            let end: u64 = get("end").parse().unwrap_or(0);
            if start > 0 {
                out.insert("start_ms".into(), json!(start * 1000));
            }
            if end > 0 && end >= start {
                out.insert("end_ms".into(), json!(end * 1000));
            }
        }
        _ => {}
    }
    let buttons: Vec<Value> = [("button1", "url1"), ("button2", "url2")]
        .iter()
        .filter_map(|(label, url)| {
            let (label, url) = (get(label), get(url));
            (!label.trim().is_empty() && url.starts_with("https://")).then(|| json!({ "label": label.trim(), "url": url }))
        })
        .collect();
    if !buttons.is_empty() {
        out.insert("buttons".into(), Value::Array(buttons));
    }
    Some(Value::Object(out))
}

impl Rpc {
    fn apply(&mut self) {
        // "Since Yapfast started" waits for the first event, the only clock a plugin has.
        if self.started == 0 && self.host.string("timer") == "since_start" {
            return;
        }
        let host = &self.host;
        let wanted = if host.boolean("on") { activity(&|key| host.string(key), self.started, local_midnight(kit::now_ms(), self.offset_minutes)) } else { None };
        if wanted == self.shown {
            return;
        }
        match &wanted {
            Some(payload) => {
                self.host.ask(method::ACTIVITY_SET, payload.clone(), "set");
            }
            None => {
                self.host.ask(method::ACTIVITY_CLEAR, json!({}), "clear");
            }
        }
        self.shown = wanted;
    }
}

/// Vencord's ActivityPreview, as near as a card gets: what the activity says
/// on a profile, its picture, and its buttons (which open nothing here).
pub fn preview(activity: &Value) -> Value {
    let text = |key: &str| activity[key].as_str().unwrap_or_default().to_owned();
    let verb = match text("kind").as_str() {
        "streaming" => "Streaming",
        "listening" => "Listening to",
        "watching" => "Watching",
        "competing" => "Competing in",
        _ => "Playing",
    };
    let mut lines: Vec<String> = [text("details"), text("state")].into_iter().filter(|line| !line.is_empty()).collect();
    if let Some([now, most]) = activity["party"]["size"].as_array().map(Vec::as_slice) {
        lines.push(format!("({now} of {most})"));
    }
    let large = text("large_image");
    let picture = if large.starts_with("https://") { large } else { String::new() };
    let mut cells = vec![ui::muted(&format!("{verb} {}", text("name"))), ui::list_row(&picture, &text("name"), &lines.join("\n"), false, Vec::<Value>::new())];
    let buttons: Vec<Value> = activity["buttons"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, button)| ui::enabled(ui::secondary(&format!("preview.button{i}"), button["label"].as_str().unwrap_or_default()), false))
        .collect();
    if !buttons.is_empty() {
        cells.push(ui::grid(buttons.len() as u8, buttons));
    }
    ui::card(cells)
}

impl Rpc {
    /// The fields now, as a profile keeps them.
    fn snapshot(&self) -> Map<String, Value> {
        PROFILE_KEYS.iter().filter_map(|key| self.host.setting(key).map(|value| ((*key).to_owned(), value))).collect()
    }

    fn save_profiles(&mut self) {
        let (profiles, selected) = (self.profiles.clone(), self.selected.clone());
        self.host.put("profiles", &profiles);
        self.host.put("selected", &selected);
    }

    /// Reads the profiles; the first time, the settings become "Default"
    /// (named after the application), as Vencord's move to profiles did.
    fn load_profiles(&mut self) {
        self.profiles = self.host.get("profiles").unwrap_or_default();
        self.selected = self.host.get("selected").unwrap_or_default();
        if self.profiles.is_empty() && self.host.get::<bool>("profiles_made").is_none() {
            let name = self.host.string("name");
            let label = if name.trim().is_empty() { "Default".to_owned() } else { name.trim().to_owned() };
            self.profiles.push(Profile { id: "default".into(), label, values: self.snapshot() });
            self.selected = "default".into();
            self.host.put("profiles_made", &true);
            self.save_profiles();
        }
        if !self.profiles.iter().any(|p| p.id == self.selected) {
            self.selected = self.profiles.first().map(|p| p.id.clone()).unwrap_or_default();
        }
    }

    /// The settings changed: the selected profile keeps them.
    fn keep_in_profile(&mut self) {
        let values = self.snapshot();
        let selected = self.selected.clone();
        if let Some(profile) = self.profiles.iter_mut().find(|p| p.id == selected)
            && profile.values != values
        {
            profile.values = values;
            self.save_profiles();
        }
    }

    /// Selects a profile: its fields become the settings.
    fn select(&mut self, id: &str) {
        self.keep_in_profile();
        let Some(profile) = self.profiles.iter().find(|p| p.id == id).cloned() else { return };
        for key in PROFILE_KEYS {
            let wanted = profile.values.get(*key).cloned().or_else(|| self.host.default_of(key).cloned()).unwrap_or(Value::Null);
            if !wanted.is_null() && self.host.setting(key) != Some(wanted.clone()) {
                self.host.set(key, wanted);
            }
        }
        self.selected = id.to_owned();
        self.save_profiles();
        self.apply();
        self.page();
    }

    fn add_profile(&mut self) {
        let id = format!("p{}", kit::now_ms());
        let values = PROFILE_KEYS.iter().filter_map(|key| self.host.default_of(key).map(|v| ((*key).to_owned(), v.clone()))).collect();
        self.keep_in_profile();
        self.profiles.push(Profile { id: id.clone(), label: "New profile".into(), values });
        self.select(&id);
    }

    fn profile_input(&mut self, id: &str, value: &str) {
        match id {
            "profile.pick" => {
                let names = profile_names(&self.profiles);
                match names.iter().position(|name| name == value) {
                    Some(at) if at == self.profiles.len() => self.add_profile(),
                    Some(at) => {
                        let id = self.profiles[at].id.clone();
                        self.select(&id);
                    }
                    None => {}
                }
            }
            "profile.name" => {
                let selected = self.selected.clone();
                if let Some(profile) = self.profiles.iter_mut().find(|p| p.id == selected) {
                    profile.label = value.chars().take(64).collect();
                    self.save_profiles();
                }
            }
            "profile.delete" => {
                let Some(profile) = self.profiles.iter().find(|p| p.id == self.selected) else { return };
                ui::dialog(ui::tree([
                    ui::row([ui::title("Delete profile")]),
                    ui::row([ui::muted(&format!("Delete \"{}\"?", profile.label))]),
                    ui::dialog_buttons(Some(("profile.cancel", "Cancel")), ("profile.confirm", "Delete"), "danger"),
                ]));
            }
            "profile.confirm" => {
                let selected = self.selected.clone();
                self.profiles.retain(|p| p.id != selected);
                ui::clear_slot("dialog");
                match self.profiles.first().map(|p| p.id.clone()) {
                    Some(first) => {
                        self.selected = String::new();
                        self.select(&first);
                    }
                    None => {
                        self.selected.clear();
                        self.save_profiles();
                        self.page();
                    }
                }
            }
            "profile.cancel" => ui::clear_slot("dialog"),
            _ => {}
        }
    }

    /// Vencord's Profile select (with Add profile), the profile's name and
    /// Delete profile.
    fn profile_rows(&self) -> Vec<Value> {
        let names = profile_names(&self.profiles);
        let at = self.profiles.iter().position(|p| p.id == self.selected);
        let options: Vec<&str> = names.iter().map(String::as_str).collect();
        let shown = at.map_or("", |at| options[at]);
        let mut rows = vec![ui::row([ui::setting("Profile", "Select a profile", ui::dropdown("profile.pick", "", &options, shown))])];
        if let Some(at) = at {
            rows.push(ui::row([ui::setting("Profile name", "", ui::input("profile.name", "Profile name", &self.profiles[at].label))]));
            rows.push(ui::row([ui::setting("Delete profile", "", ui::small(ui::secondary("profile.delete", "Delete")))]));
        }
        rows
    }

    /// The settings page as the original's: a card when the presence is off,
    /// its notes on where IDs and pictures come from, then the settings.
    fn page(&self) {
        let mut rows = Vec::new();
        if !self.host.boolean("on") {
            rows.push(ui::card([
                ui::heading("Custom RPC disabled"),
                ui::text("The \"Enable Presence\" setting is disabled, so your presence won't show. If this was unintentional, enable it below."),
            ]));
        }
        for line in [
            "Go to the [Discord Developer Portal](https://discord.com/developers/applications) to create an application and get the application ID.",
            "Upload images in the Rich Presence tab to get the image keys.",
            "If you want to use an image link, download your image and reupload the image to [Imgur](https://imgur.com) and get the image link by right-clicking the image and selecting \"Copy image address\".",
            "You can't see your own buttons on your profile, but everyone else can see it fine.",
            "Some weird unicode text (\"fonts\" 𝖑𝖎𝖐𝖊 𝖙𝖍𝖎𝖘) may cause the rich presence to not show up, try using normal letters instead.",
        ] {
            rows.push(ui::row([ui::text(line)]));
        }
        // Vencord's "Enable Presence" switch, its live preview, then the form
        // in the groups its dividers make.
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        rows.push(form(&["on"]));
        rows.extend(ui::group("Profile", self.profile_rows()));
        let host = &self.host;
        if let Some(shown) = activity(&|key| host.string(key), self.started.max(1), 0) {
            rows.extend(ui::group("Preview", [preview(&shown)]));
        }
        rows.extend(ui::group("Activity", [form(&["kind", "app_id", "name", "details", "state", "stream_url", "party_size", "party_max", "party_id"])]));
        rows.extend(ui::group("Images", [form(&["large_image", "large_text", "small_image", "small_text"])]));
        rows.extend(ui::group("Buttons", [form(&["button1", "url1", "button2", "url2"])]));
        rows.extend(ui::group("Time", [form(&["timer", "start", "end"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for Rpc {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
        self.started = kit::now_ms();
        self.load_profiles();
        self.apply();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            match answer {
                HostReturn::Ok(locale) if tag == "locale" => {
                    self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
                }
                HostReturn::Error { message } | HostReturn::Denied { reason: message } => {
                    ui::toast(&format!("Couldn't show your activity: {message}"));
                    self.shown = None;
                }
                _ => {}
            }
        }
        if touched {
            self.keep_in_profile();
            self.apply();
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, value, .. } = input else { return };
        match (slot.as_str(), id.as_str()) {
            ("settings.page", "#opened") => self.page(),
            ("settings.page" | "dialog", _) => self.profile_input(&id, &value),
            _ => {}
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if self.started == 0 {
            self.started = event.at();
            self.shown = None;
            self.apply();
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        // The switch is the person's setting; /rpc keeps its own override in storage.
        let on = command.boolean("on").unwrap_or(self.shown.is_none());
        if on {
            self.shown = None;
            let host = &self.host;
            match activity(&|key| host.string(key), self.started, local_midnight(kit::now_ms(), self.offset_minutes)) {
                Some(payload) => {
                    self.host.ask(method::ACTIVITY_SET, payload.clone(), "set");
                    self.shown = Some(payload);
                    Ok(Reply::notice("Your custom activity is showing"))
                }
                None => Ok(Reply::failed("Give the activity a name in the plugin's settings first")),
            }
        } else {
            self.host.ask(method::ACTIVITY_CLEAR, json!({}), "clear");
            self.shown = Some(Value::Null);
            Ok(Reply::notice("Your custom activity is hidden until /rpc on"))
        }
    }
}

yapfast_plugin!(Rpc);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_names_are_unique() {
        let p = |label: &str| Profile { label: label.into(), ..Profile::default() };
        assert_eq!(profile_names(&[p("Game"), p("Game"), p("")]), ["Game", "Game (2)", "Unnamed profile", "Add profile"]);
    }

    #[test]
    fn payloads() {
        let get = |key: &str| match key {
            "name" => "Minecraft".into(),
            "kind" => "playing".into(),
            "details" => "Building".into(),
            "timer" => "since_start".into(),
            "button1" => "Site".into(),
            "url1" => "https://hurt.bio".into(),
            _ => String::new(),
        };
        assert_eq!(activity(&get, 5000, 0).unwrap(), json!({ "name": "Minecraft", "kind": "playing", "details": "Building",
            "start_ms": 5000, "buttons": [{ "label": "Site", "url": "https://hurt.bio" }] }));
        assert_eq!(activity(&|_| String::new(), 0, 0), None);
        // "Same as your current time": today's midnight on the person's clock.
        let time = |key: &str| if key == "timer" { "time".into() } else { get(key) };
        assert_eq!(activity(&time, 5000, 86_400_000).unwrap()["start_ms"], 86_400_000);
        assert_eq!(local_midnight(86_400_000 + 3_600_000, 0), 86_400_000);
        assert_eq!(local_midnight(86_400_000 + 3_600_000, 120), 86_400_000 - 7_200_000);
        let card = preview(&activity(&get, 5000, 0).unwrap()).to_string();
        assert!(card.contains("Playing Minecraft") && card.contains("Building") && card.contains("\"Site\""), "{card}");
    }
}
