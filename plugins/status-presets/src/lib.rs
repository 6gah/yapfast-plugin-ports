//! Status Presets: custom statuses you can set again later.
//!
//! Re-implemented from the behaviour of Equicord's StatusPresets (GPL-3.0) and
//! BetterDiscord's CustomStatusPresets; no code of either is used. Discord's own
//! status editor can't be opened by a plugin, so presets are set from commands and
//! from buttons on the plugin's page.

use std::collections::BTreeMap;

use kit::{Host, field, ui};
use yapfast_pdk::json::json;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Clone, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Preset {
    pub text: String,
    pub emoji: String,
    pub minutes: u64,
    /// CustomStatusPresets' Clear after: `minutes` (the number above),
    /// `never`, `today`, or a number of minutes.
    #[serde(default)]
    pub clear: String,
    /// The online status set with it; empty keeps the one you have.
    #[serde(default)]
    pub status: String,
    /// CustomStatusPresets' switch: off, the preset isn't offered.
    #[serde(default = "yes")]
    pub on: bool,
}

fn yes() -> bool {
    true
}

impl Preset {
    /// Seconds until it clears, `now_ms` and the offset for "Today".
    pub fn clear_after(&self, now_ms: u64, offset_minutes: i64) -> Option<u64> {
        match self.clear.as_str() {
            "never" => None,
            "today" => {
                let day = 86_400i64;
                let local = (now_ms / 1000) as i64 + offset_minutes * 60;
                Some((day - local.rem_euclid(day)) as u64)
            }
            "" | "minutes" => (self.minutes > 0).then_some(self.minutes * 60),
            other => other.parse::<u64>().ok().filter(|m| *m > 0).map(|m| m * 60),
        }
    }
}

#[derive(Default)]
struct Presets {
    host: Host,
    offset_minutes: i64,
}

/// A pasted `<:name:id>` / `<a:name:id>` as `:name:`, which is how the host names a custom emoji.
pub fn custom_emoji_name(emoji: &str) -> String {
    let inner = emoji.strip_prefix('<').and_then(|e| e.strip_suffix('>'));
    if let Some(inner) = inner
        && let Some(rest) = inner.strip_prefix("a:").or_else(|| inner.strip_prefix(':'))
        && let Some((name, _)) = rest.split_once(':')
        && !name.is_empty()
    {
        return format!(":{name}:");
    }
    emoji.to_owned()
}

/// The call that sets a preset.
pub fn payload(preset: &Preset, now_ms: u64, offset_minutes: i64) -> yapfast_pdk::json::Value {
    let mut out = json!({ "text": preset.text });
    let emoji = custom_emoji_name(preset.emoji.trim());
    if !emoji.is_empty() {
        out["emoji"] = json!(emoji);
    }
    if let Some(seconds) = preset.clear_after(now_ms, offset_minutes) {
        out["clear_after"] = json!(seconds);
    }
    out
}

/// "clears after 30 minutes", "clears at midnight" or nothing.
fn clears(preset: &Preset) -> String {
    let minutes = match preset.clear.as_str() {
        "never" => return String::new(),
        "today" => return ", clears at midnight".into(),
        "" | "minutes" => preset.minutes,
        other => other.parse().unwrap_or(0),
    };
    match minutes {
        0 => String::new(),
        1 => ", clears after 1 minute".into(),
        m if m % 60 == 0 && m >= 60 => format!(", clears after {} hour{}", m / 60, if m == 60 { "" } else { "s" }),
        m => format!(", clears after {m} minutes"),
    }
}

impl Presets {
    /// Every preset by lower-case name: the settings' list, then those saved
    /// by command.
    fn all(&self) -> BTreeMap<String, Preset> {
        let mut all = BTreeMap::new();
        for row in self.host.rows("presets") {
            let name = field(&row, "name").trim().to_owned();
            if !name.is_empty() {
                let minutes = field(&row, "minutes").parse().unwrap_or(0);
                all.insert(name, Preset {
                    text: field(&row, "text"),
                    emoji: field(&row, "emoji"),
                    minutes,
                    clear: field(&row, "clear"),
                    status: field(&row, "status").replace("keep", ""),
                    on: kit::flag(&row, "on", true),
                });
            }
        }
        let made: BTreeMap<String, Preset> = self.host.get("made").unwrap_or_default();
        for (name, preset) in made {
            all.entry(name).or_insert(preset);
        }
        all
    }

    fn find(&self, name: &str) -> Option<(String, Preset)> {
        let all = self.all();
        let wanted = name.trim().to_lowercase();
        all.into_iter().find(|(known, _)| known.to_lowercase() == wanted)
    }

    /// The plugin's page, as the original's submenu of the status menu: a
    /// row for each preset, its emoji and status text, that sets it when
    /// clicked; then clearing the status, and the settings.
    fn draw(&self) {
        if !self.host.boolean("panel") {
            ui::clear_slot("settings.page");
            return;
        }
        let all: Vec<(String, Preset)> = self.all().into_iter().filter(|(_, preset)| preset.on).collect();
        let mut rows = vec![ui::row([ui::caption("Set your status")])];
        if all.is_empty() {
            rows.push(ui::row([ui::empty_state("inbox", "No presets yet", "Add one below, or save one with /status-save.")]));
        } else {
            for (i, (name, preset)) in all.iter().enumerate() {
                let label = if preset.emoji.is_empty() { preset.text.clone() } else { format!("{} {}", preset.emoji, preset.text) };
                let mut sub = format!("/status {name}");
                sub.push_str(&clears(preset));
                if !preset.status.is_empty() {
                    sub.push_str(&format!(", {}", status_name(&preset.status)));
                }
                rows.push(ui::row([ui::tip(ui::list_choice(&format!("p{i}"), "", &label, &sub, false, false), &format!("Set your status to “{}”", preset.text))]));
            }
        }
        rows.push(ui::row([ui::setting("Clear your custom status", "", ui::small(ui::secondary("clear", "Clear")))]));
        rows.extend(ui::group("Edit presets", [ui::row([ui::settings_form(&["presets", "panel"])])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn set(&mut self, preset: &Preset) {
        kit::post(method::DISCORD_SET_CUSTOM_STATUS, payload(preset, kit::now_ms(), self.offset_minutes));
        if !preset.status.is_empty() {
            kit::post(method::DISCORD_SET_STATUS, json!({ "status": preset.status }));
        }
    }
}

fn status_name(status: &str) -> &str {
    match status {
        "online" => "Online",
        "idle" => "Idle",
        "dnd" => "Do Not Disturb",
        "invisible" => "Invisible",
        other => other,
    }
}

impl Plugin for Presets {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            if let (true, HostReturn::Ok(locale)) = (tag == "locale", answer) {
                self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
            }
        }
        if answers.touched() {
            self.draw();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { id, .. } = &input
            && id == "clear"
        {
            kit::post(method::DISCORD_SET_CUSTOM_STATUS, json!({ "text": "" }));
            return;
        }
        if let Input::Widget { id, .. } = input
            && let Some(index) = id.strip_prefix('p').and_then(|n| n.parse::<usize>().ok())
            && let Some((_, preset)) = self.all().into_iter().filter(|(_, preset)| preset.on).nth(index)
        {
            self.set(&preset);
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let name = command.string("name").unwrap_or_default().trim().to_owned();
        match command.name.as_str() {
            "status" => match self.find(&name) {
                Some((name, preset)) if !preset.on => Ok(Reply::failed(format!("The preset `{name}` is turned off in settings."))),
                Some((name, preset)) => {
                    self.set(&preset);
                    Ok(Reply::notice(format!("Status set to “{}” ({name}).", preset.text)))
                }
                None => Ok(Reply::failed(format!("No preset called `{name}`. /status-list lists them."))),
            },
            "status-save" => {
                if name.is_empty() {
                    return Ok(Reply::failed("A preset needs a name."));
                }
                let preset = Preset {
                    text: command.required_string("text")?.trim().to_owned(),
                    emoji: command.string("emoji").unwrap_or_default().trim().to_owned(),
                    minutes: command.integer("minutes").unwrap_or(0).max(0) as u64,
                    clear: String::new(),
                    status: String::new(),
                    on: true,
                };
                let mut made: BTreeMap<String, Preset> = self.host.get("made").unwrap_or_default();
                made.insert(name.clone(), preset);
                self.host.put("made", &made);
                self.draw();
                Ok(Reply::notice(format!("Successfully Saved Status `{name}`")))
            }
            "status-delete" => {
                let mut made: BTreeMap<String, Preset> = self.host.get("made").unwrap_or_default();
                let wanted = name.to_lowercase();
                let key = made.keys().find(|k| k.to_lowercase() == wanted).cloned();
                match key.and_then(|k| made.remove(&k)) {
                    Some(_) => {
                        self.host.put("made", &made);
                        self.draw();
                        Ok(Reply::notice(format!("Removed the preset `{name}`.")))
                    }
                    None => Ok(Reply::failed(format!("No preset `{name}` saved with /status-save; presets in settings are removed there."))),
                }
            }
            "status-clear" => {
                kit::post(method::DISCORD_SET_CUSTOM_STATUS, json!({ "text": "" }));
                Ok(Reply::notice("Custom status cleared."))
            }
            _ => {
                let all = self.all();
                if all.is_empty() {
                    return Ok(Reply::notice("No presets yet: /status-save makes one."));
                }
                let lines: Vec<String> = all.iter().map(|(n, p)| format!("`{n}`: {} {}", p.emoji, p.text).replace("  ", " ")).collect();
                Ok(Reply::notice(lines.join("\n")))
            }
        }
    }
}

yapfast_plugin!(Presets);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_call() {
        let lunch = Preset { text: "lunch".into(), on: true, ..Preset::default() };
        assert_eq!(payload(&lunch, 0, 0), json!({ "text": "lunch" }));
        let soon = Preset { emoji: "🍜".into(), minutes: 30, ..lunch.clone() };
        assert_eq!(payload(&soon, 0, 0), json!({ "text": "lunch", "emoji": "🍜", "clear_after": 1800 }));
        // CustomStatusPresets' Clear after choices.
        assert_eq!(Preset { clear: "240".into(), ..lunch.clone() }.clear_after(0, 0), Some(14_400));
        assert_eq!(Preset { clear: "never".into(), ..soon.clone() }.clear_after(0, 0), None);
        assert_eq!(Preset { clear: "today".into(), ..lunch.clone() }.clear_after(82_800_000, 0), Some(3600), "23:00 UTC: an hour to midnight");
        assert_eq!(Preset { clear: "today".into(), ..lunch.clone() }.clear_after(82_800_000, 60), Some(86_400), "midnight there: a day");
        assert_eq!(clears(&Preset { clear: "1440".into(), ..lunch }), ", clears after 24 hours");
    }
}
