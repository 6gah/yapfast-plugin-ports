//! Send Timestamps: Discord timestamps from a composer button and from what
//! you type.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's SendTimestamps
//! and BetterDiscord's InsertTimestamps and ReplaceTimestamps (all GPL-3.0); no
//! code of them is used. The button opens a picker (a date, a time, a format)
//! whose Insert writes `<t:...>` into the composer; a message about to be sent
//! has its backticked times, and optionally plain times, dates and relative
//! times, turned into the same markdown.

pub mod when;

use kit::{Host, form, ui};
use when::{Config, FORMATS, Style};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// How long an offset from UTC is trusted before it is read again.
const ZONE_FRESH_MS: u64 = 30 * 60_000;

/// The settings page's sections: the keys each caption heads.
const SECTIONS: [(&str, &[&str]); 3] = [
    (
        "Typed shortcuts",
        &["replace_message_contents", "roll_backtick", "plain_shortcuts", "plain_times", "plain_dates", "plain_relative", "roll_plain", "apply_to_edits"],
    ),
    ("Reading dates", &["date_order", "yearless_dates", "style"]),
    ("Timestamp picker", &["show_button", "composer_menu", "start_at", "extra_formats", "default_format", "show_raw", "add_space"]),
];

/// What the picker dialog holds while it is open.
#[derive(Clone, Debug, Default)]
struct Picker {
    room: String,
    date: String,
    time: String,
    format: String,
}

#[derive(Default)]
struct SendTimestamps {
    host: Host,
    /// The conversation last opened, for the keybind.
    room: String,
    offset: i64,
    us: bool,
    zone_at: u64,
    picker: Option<Picker>,
    /// What the page's Try it field holds.
    test: String,
}

impl SendTimestamps {
    /// This computer's offset from UTC, read again when it is half an hour old
    /// (clocks change).
    fn refresh_zone(&mut self, now: u64) {
        if self.zone_at != 0 && now.saturating_sub(self.zone_at) < ZONE_FRESH_MS {
            return;
        }
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.zone_at = now;
            self.offset = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
            self.us = locale["locale"].as_str().is_some_and(|l| l.eq_ignore_ascii_case("en-us"));
        }
    }

    /// What the shorthand needs, or None when the clock can't be read.
    fn config(&mut self) -> Option<Config> {
        let now = kit::now_ms();
        if now == 0 {
            return None;
        }
        self.refresh_zone(now);
        Some(Config {
            offset: self.offset,
            now: (now / 1000) as i64,
            month_first: self.host.string("date_order") == "month",
            style: Style::parse(&self.host.string("style")),
            yearless: self.host.boolean("yearless_dates"),
            roll: false,
            times: self.host.boolean("plain_times"),
            dates: self.host.boolean("plain_dates"),
            relative: self.host.boolean("plain_relative"),
        })
    }

    /// A message as it will be sent.
    fn rewrite(&mut self, text: &str) -> String {
        let backticks = self.host.boolean("replace_message_contents");
        let plain = self.host.boolean("plain_shortcuts");
        if !backticks && !plain {
            return text.to_owned();
        }
        let Some(mut config) = self.config() else { return text.to_owned() };
        let mut out = text.to_owned();
        if backticks {
            config.roll = self.host.boolean("roll_backtick");
            out = when::backticked(&out, &config);
        }
        if plain {
            config.roll = self.host.boolean("roll_plain");
            out = when::plain(&out, &config);
        }
        out
    }

    // ---- The composer's button.

    fn draw_button(&self) {
        if self.host.boolean("show_button") {
            ui::set_slot("composer", ui::tree([ui::row([ui::icon_button("open", "calendar", "Insert timestamp")])]));
        } else {
            ui::clear_slot("composer");
        }
    }

    // ---- The picker.

    fn formats(&self) -> Vec<&'static str> {
        let extra = self.host.boolean("extra_formats");
        FORMATS.iter().copied().filter(|f| extra || !matches!(*f, "s" | "S")).collect()
    }

    fn open_picker(&mut self, room: &str) {
        let Some(config) = self.config() else {
            ui::toast("Yapfast couldn't read the time");
            return;
        };
        let start = match self.host.string("start_at").as_str() {
            "hour" => (config.now / 3600 + 1) * 3600,
            "tomorrow" => config.now + 86_400,
            _ => config.now,
        };
        let c = when::civil(start, self.offset);
        let wanted = self.host.string("default_format");
        let format = if self.formats().contains(&wanted.as_str()) { wanted } else { "f".to_owned() };
        let room = if room.is_empty() { self.room.clone() } else { room.to_owned() };
        self.picker = Some(Picker { room, date: when::day_text(&c), time: when::clock_text(&c), format });
        self.draw_picker();
    }

    /// The moment the fields name, and what is wrong with them. A field that
    /// isn't a date or a time stands for now's, as Vencord's empty field does.
    fn picked(&self, picker: &Picker, now: i64) -> (i64, Vec<&'static str>) {
        let here = when::civil(now, self.offset);
        let mut problems = Vec::new();
        let month_first = self.host.string("date_order") == "month";
        let day = match when::parse_day(&picker.date, month_first) {
            Some(day) => day,
            None => {
                if !picker.date.trim().is_empty() {
                    problems.push("The date isn't one Yapfast can read (try 2026-12-24), so today stands in for it.");
                }
                (here.year, i64::from(here.month), i64::from(here.day))
            }
        };
        let clock = match when::parse_clock(&picker.time) {
            Some(clock) => clock,
            None => {
                if !picker.time.trim().is_empty() {
                    problems.push("The time isn't one Yapfast can read (try 18:30 or 6:30 pm), so the time now stands in for it.");
                }
                (i64::from(here.hour), i64::from(here.minute), 0)
            }
        };
        (when::at(day.0, day.1, day.2, clock.0, clock.1, clock.2, self.offset), problems)
    }

    fn draw_picker(&mut self) {
        let Some(picker) = self.picker.clone() else { return };
        let now = self.config().map(|c| c.now).unwrap_or(0);
        let (unix, problems) = self.picked(&picker, now);
        let formatted = when::markdown(unix, &picker.format);

        let mut rows = vec![
            ui::row([ui::title("Timestamp Picker")]),
            ui::row([ui::setting(
                "Date",
                "Year, month, day: 2026-12-24",
                ui::input("date", "YYYY-MM-DD", &picker.date),
            )]),
            ui::row([ui::setting(
                "Time",
                "Hours and minutes: 18:30 or 6:30 pm",
                ui::input("time", "HH:MM", &picker.time),
            )]),
            ui::row([
                ui::small(ui::secondary("q.now", "Now")),
                ui::small(ui::secondary("q.hour", "+1 hour")),
                ui::small(ui::secondary("q.day", "+1 day")),
                ui::small(ui::secondary("q.week", "+1 week")),
            ]),
        ];
        for problem in problems {
            rows.push(ui::row([ui::toned(ui::icon_text("calendar", problem), "warning")]));
        }
        rows.push(ui::row([ui::caption("Format")]));
        let buttons = self.formats().into_iter().map(|code| {
            let words = when::example(unix, code, self.offset, now, self.us);
            let id = format!("fmt.{code}");
            let button = if code == picker.format { ui::primary(&id, &words) } else { ui::secondary(&id, &words) };
            ui::tip(button, &format!("{}: {code}", when::format_name(code)))
        });
        // Two columns until the host's grid buttons fill their column and wrap
        // their words: three cut the longer ones. Go back to 3 then.
        rows.push(ui::row([ui::grid(2, buttons)]));
        if self.host.boolean("show_raw") {
            rows.push(ui::row([ui::muted("Raw Markdown"), ui::code(&formatted)]));
        }
        rows.push(ui::end_buttons([ui::secondary("copy", "Copy"), ui::primary("insert", "Insert")]));
        ui::dialog(ui::tree(rows));
    }

    /// A click or a change in the picker.
    fn picker_input(&mut self, id: &str, value: String) {
        let Some(mut picker) = self.picker.clone() else { return };
        let now = self.config().map(|c| c.now).unwrap_or(0);
        match id {
            "date" => picker.date = value,
            "time" => picker.time = value,
            "q.now" | "q.hour" | "q.day" | "q.week" => {
                let (unix, _) = self.picked(&picker, now);
                let moved = match id {
                    "q.now" => now,
                    "q.hour" => unix + 3600,
                    "q.day" => unix + 86_400,
                    _ => unix + 7 * 86_400,
                };
                let c = when::civil(moved, self.offset);
                picker.date = when::day_text(&c);
                picker.time = when::clock_text(&c);
            }
            "copy" | "insert" => {
                let (unix, _) = self.picked(&picker, now);
                let text = when::markdown(unix, &picker.format);
                if id == "copy" {
                    kit::post(method::CLIPBOARD_WRITE, json!({ "text": text }));
                    ui::toast_icon("Copied", "check");
                } else if picker.room.is_empty() {
                    ui::toast("Open a conversation to insert it into");
                } else {
                    let space = if self.host.boolean("add_space") { " " } else { "" };
                    kit::post(method::COMPOSER_INSERT, json!({ "room": picker.room, "text": format!("{text}{space}") }));
                    self.picker = None;
                    ui::clear_slot("dialog");
                }
                return;
            }
            _ => {
                if let Some(code) = id.strip_prefix("fmt.") {
                    if let Some(code) = FORMATS.iter().find(|f| **f == code) {
                        picker.format = (*code).to_owned();
                    }
                } else {
                    return;
                }
            }
        }
        self.picker = Some(picker);
        self.draw_picker();
    }

    // ---- The settings page.

    fn page(&mut self) {
        let mut rows = vec![ui::row([ui::muted(
            "Write a time in backticks, like `18:30`, and it is sent as a timestamp that shows in each reader's own time zone. The calendar button beside the composer picks any date and format.",
        )])];
        rows.extend(form::sections(&SECTIONS[..1]));
        rows.extend(self.try_it());
        rows.extend(form::sections(&SECTIONS[1..]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// Vencord's examples, and a field to try anything on.
    fn try_it(&mut self) -> Vec<Value> {
        let mut rows = vec![ui::row([ui::input("try", "Type a message to try the shortcuts on", &self.test)])];
        let samples: Vec<String> = if self.test.is_empty() {
            ["`12:00`", "`3:51`", "`17:59`", "`24:00`", "`12:00 AM`", "`0:13PM`"].iter().map(|s| (*s).to_owned()).collect()
        } else {
            vec![self.test.clone()]
        };
        let mut table = Vec::new();
        for sample in samples {
            let sent = self.rewrite(&sample);
            let now = kit::now_ms() as i64 / 1000;
            let reads = when::spelled_out(&sent, self.offset, now, self.us);
            table.push(vec![format!("`{sample}`"), if sent == sample { "sent as written".to_owned() } else { reads }]);
        }
        rows.push(ui::row([ui::table(&["You write", "Readers see"], table)]));
        ui::group("Try it", rows)
    }
}

impl Plugin for SendTimestamps {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.draw_button();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw_button();
            self.page();
            if self.picker.is_some() {
                self.draw_picker();
            }
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, value, subject } => match slot.as_str() {
                "composer" if id == "open" => self.open_picker(&subject),
                "dialog" => self.picker_input(&id, value),
                "settings.page" => match id.as_str() {
                    "#opened" => self.page(),
                    "try" => {
                        self.test = value;
                        self.page();
                    }
                    _ => {}
                },
                _ => {}
            },
            Input::Menu { action, target } if action == "picker" => self.open_picker(&target),
            Input::Keybind { action } if action == "picker" => self.open_picker(""),
            _ => {}
        }
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let wanted = match hook.hook {
            HookKind::MessagePreSend => true,
            HookKind::MessagePreEdit => self.host.boolean("apply_to_edits"),
            _ => false,
        };
        let Some(draft) = hook.draft().filter(|_| wanted) else {
            return Ok(HookOutcome::unchanged());
        };
        let rewritten = self.rewrite(&draft.body);
        if rewritten == draft.body {
            return Ok(HookOutcome::unchanged());
        }
        Ok(HookOutcome::changed_draft(Draft { body: rewritten, ..draft.clone() }))
    }
}

yapfast_plugin!(SendTimestamps);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_has_a_place_on_the_page() {
        assert!(form::missing(MANIFEST, &SECTIONS).is_empty(), "{:?}", form::missing(MANIFEST, &SECTIONS));
    }
}
