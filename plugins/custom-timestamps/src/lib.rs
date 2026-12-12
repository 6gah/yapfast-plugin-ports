//! Custom Timestamps: a message's time on its author line in a pattern of your own, by its day.
//!
//! Ports Equicord's CustomTimestamps (GPL-3.0-or-later, Rini, nvhhr, Suffocate, Obsidian) and
//! BetterDiscord's CompleteTimestamps (DevilBro). Yapfast's `ui.time_options` takes four moment.js
//! patterns (today, yesterday, the six days before, older); the 12/24-hour clock, seconds and date
//! order are Settings > Messages already, so this plugin adds only free patterns per day.

mod moment;

use kit::media::TimeOptions;
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The settings form on the page, under the preview.
const SECTIONS: &[(&str, &[&str])] = &[("Patterns", &["preset", "every_day", "same_day", "last_day", "last_week", "other"])];

/// The four days, in the order of the host's fields.
const DAYS: [(&str, &str); 4] =
    [("same_day", "Today"), ("last_day", "Yesterday"), ("last_week", "Three days ago"), ("other", "A year ago")];

/// How many seconds before now each preview row sits.
const AGO: [i64; 4] = [0, 86_400, 3 * 86_400, 365 * 86_400];

/// A preset's four patterns (None keeps Yapfast's words for that day).
fn preset(name: &str) -> [Option<&'static str>; 4] {
    match name {
        "calendar12" => [Some("[Today at] h:mm A"), Some("[Yesterday at] h:mm A"), Some("[Last] dddd [at] h:mm A"), Some("MM/DD/YYYY")],
        "calendar24" => [Some("[Today at] HH:mm"), Some("[Yesterday at] HH:mm"), Some("[Last] dddd [at] HH:mm"), Some("DD/MM/YYYY")],
        "equicord" => [Some("[Today at] HH:mm:ss"), Some("[Yesterday at] HH:mm:ss"), Some("ddd DD.MM.YYYY HH:mm:ss"), Some("ddd DD.MM.YYYY HH:mm:ss")],
        "iso" => [Some("YYYY-MM-DD HH:mm"); 4],
        "weekday" => [Some("HH:mm"), Some("[Yesterday] HH:mm"), Some("ddd HH:mm"), Some("D MMM YYYY HH:mm")],
        _ => [None; 4],
    }
}

#[derive(Default)]
struct CustomTimestamps {
    host: Host,
    /// Minutes the person's clock is ahead of UTC.
    offset_minutes: i64,
}

impl CustomTimestamps {
    /// The four patterns in force: a day's own, else the one for every day, else the preset's.
    fn patterns(&self) -> [Option<String>; 4] {
        let every = self.line("every_day");
        let chosen = self.host.string("preset");
        let base = preset(&chosen);
        let mut out: [Option<String>; 4] = Default::default();
        for (index, (key, _)) in DAYS.iter().enumerate() {
            out[index] = self.line(key).or_else(|| every.clone()).or_else(|| base[index].map(str::to_owned));
        }
        out
    }

    /// A setting's first line, trimmed; blank is none.
    fn line(&self, key: &str) -> Option<String> {
        let text = self.host.string(key);
        let first = text.lines().next().unwrap_or_default().trim();
        (!first.is_empty()).then(|| first.to_owned())
    }

    /// Give Yapfast the patterns, or take them back when none is set.
    fn apply(&self) {
        let [same_day, last_day, last_week, other] = self.patterns();
        let mut options = TimeOptions::new();
        if let Some(text) = &same_day {
            options = options.same_day(text);
        }
        if let Some(text) = &last_day {
            options = options.last_day(text);
        }
        if let Some(text) = &last_week {
            options = options.last_week(text);
        }
        if let Some(text) = &other {
            options = options.other(text);
        }
        options.send();
    }

    /// The settings page: what each day's time looks like now.
    fn page(&self) {
        let now = (kit::now_ms() / 1000) as i64 + self.offset_minutes * 60;
        let patterns = self.patterns();
        let mut rows = ui::group("Preview", []);
        for (index, (_, label)) in DAYS.iter().enumerate() {
            let text = match &patterns[index] {
                Some(pattern) => moment::format(now - AGO[index], pattern),
                None => "Yapfast's own".to_owned(),
            };
            rows.push(ui::row([ui::list_row("", label, &text, false, [])]));
        }
        rows.extend(kit::form::sections(SECTIONS));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for CustomTimestamps {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
        self.apply();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.apply();
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, .. } = input {
            if slot == "settings.page" && id == "#opened" {
                self.page();
            }
        }
    }
}

yapfast_plugin!(CustomTimestamps);

#[cfg(test)]
mod tests {
    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn every_setting_is_on_the_page() {
        assert!(kit::form::missing(super::MANIFEST, super::SECTIONS).is_empty());
    }

    #[test]
    fn presets_fit_the_host() {
        for name in ["yapfast", "equicord", "calendar12", "calendar24", "iso", "weekday"] {
            for pattern in super::preset(name).into_iter().flatten() {
                assert!(pattern.chars().count() <= 64 && !pattern.contains('\n'));
            }
        }
    }
}
