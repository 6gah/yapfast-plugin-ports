//! Unit Converter: metric to imperial and back, for the units a message says.
//!
//! Re-implemented from the behaviour of Equicord's UnitConverter; no code of it
//! is used. Its rules are in `original.rs`; a hover bar button converts the
//! whole message and the result is drawn under it with a Dismiss.

mod original;

use kit::{DecorateRequest, Decoration, Host, ui};
use original::Kind;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Converter {
    host: Host,
    room: String,
    /// Conversions asked for from the hover bar, by message id: drawn
    /// under that message, as the original's accessory is.
    shown: std::collections::HashMap<String, String>,
}

/// Each kind's switch, by the same name.
const KINDS: [&str; 4] = ["length", "weight", "temperature", "speed"];

/// The conversion of `text`: every rule of the direction `to` names, the original's way.
pub fn conversion(text: &str, kinds: &[&str], digits: usize, to: &str) -> String {
    let kinds: Vec<Kind> = Kind::ALL.into_iter().filter(|kind| kinds.contains(&kind.name())).collect();
    original::convert(text, to, &kinds, digits)
}

/// The manifest's settings, in sections (the old `kinds` text isn't drawn).
pub const SECTIONS: &[(&str, &[&str])] = &[("Converting", &["button", "auto", "digits"]), ("Kinds to convert", &KINDS)];
/// My units, drawn on the page as a segmented control over the manifest's
/// select (2 short options): (value, words).
const MY_UNITS: [(&str, &str); 2] = [("imperial", "Imperial"), ("metric", "Metric")];

/// The settings page: My units on top (its own card: a caption over a custom
/// row and then a form would split into two cards), then the sections.
fn page(to: &str) {
    let words: Vec<&str> = MY_UNITS.iter().map(|(_, words)| *words).collect();
    let chosen = MY_UNITS.iter().find(|(value, _)| *value == to).unwrap_or(&MY_UNITS[0]).1;
    let mut rows = vec![ui::row([ui::setting(
        "My units",
        "The units you use and want things converted to. Imperial converts metric units into imperial, Metric the other way, as the original does.",
        ui::segmented("seg.to", &words, chosen),
    )])];
    rows.extend(kit::form::sections(SECTIONS));
    ui::set_slot("settings.page", ui::tree(rows));
}

impl Converter {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn kinds(&self) -> Vec<String> {
        KINDS.iter().filter(|kind| self.host.boolean(kind)).map(|kind| (*kind).to_owned()).collect()
    }

    fn run(&self, text: &str) -> String {
        let kinds = self.kinds();
        let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
        conversion(text, &kinds, self.host.integer("digits").clamp(0, 6) as usize, &self.host.string("to"))
    }

    /// The hover bar button, or none.
    fn draw(&self) {
        if self.host.boolean("button") {
            ui::set_slot("message.actions", ui::tree([ui::row([ui::icon_button("convert", "refresh", "Convert units")])]));
        } else {
            ui::clear_slot("message.actions");
        }
    }

    /// The message's own text converted, kept and drawn under it as the original's accessory is: the text, a dash and a Dismiss.
    fn show(&mut self, message: &str, text: &str) {
        if self.shown.len() >= 200 {
            self.shown.clear();
        }
        let converted = self.run(text);
        self.shown.insert(message.to_owned(), converted);
        kit::redecorate();
    }

    fn fetch(&mut self, message: &str) {
        let room = self.open_room();
        if room.is_empty() {
            return;
        }
        if let Some(answer) = self.host.ask(method::MESSAGES_GET, json!({ "room": room, "message": message }), &format!("get:{message}")) {
            self.got(message, answer);
        }
    }

    fn got(&mut self, message: &str, answer: yapfast_pdk::call::HostReturn) {
        if let yapfast_pdk::call::HostReturn::Ok(value) = answer {
            // The raw text, as the original converts `message.content`.
            let text = value["body_raw"].as_str().filter(|text| !text.is_empty()).or(value["body"].as_str()).unwrap_or_default();
            if !text.is_empty() {
                self.show(message, text);
            }
        }
    }
}

impl Plugin for Converter {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // The kinds were one line of text ("length, weight"): each is a switch
        // now, set once from that line when it was changed.
        for kind in KINDS {
            kit::settings::migrate(&mut self.host, "kinds", kind, |old| {
                let listed = old.as_str()?.split(',').any(|k| k.trim().eq_ignore_ascii_case(kind));
                Some(Value::Bool(listed))
            });
        }
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        page(&self.host.string("to"));
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            page(&self.host.string("to"));
            self.draw();
        }
        for (tag, answer) in answers.replies {
            if let Some(message) = tag.strip_prefix("get:") {
                self.got(message, answer);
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
        if let Input::Widget { slot, id, value, .. } = &input
            && slot == "settings.page"
        {
            if id == "seg.to"
                && let Some((to, _)) = MY_UNITS.iter().find(|(_, words)| *words == value.as_str())
            {
                self.host.set("to", to);
            }
            page(&self.host.string("to"));
            return;
        }
        if let Input::Widget { id, subject, .. } = &input
            && id == "dismiss"
        {
            let message = subject.strip_prefix("e:").unwrap_or(subject);
            if self.shown.remove(message).is_some() {
                kit::redecorate();
            }
            return;
        }
        if let Input::Widget { id, subject, .. } = &input
            && id == "convert"
        {
            self.fetch(subject.strip_prefix("e:").unwrap_or(subject));
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        Ok(Reply::notice(self.run(command.required_string("text")?)))
    }
}

impl kit::Decorate for Converter {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        // Asked for from the hover bar: the original's accessory, the converted text with a
        // small convert icon before it, a dash and a Dismiss after it.
        if let Some(text) = self.shown.get(&request.message) {
            let tree = ui::tree([ui::row([ui::muted(&format!("{text} - ")), ui::small(ui::link_button("dismiss", "Dismiss"))])]);
            return Decoration::card(tree).into_answer();
        }
        if !self.host.boolean("auto") || request.body.is_empty() {
            return None;
        }
        let text = if request.body_raw.is_empty() { &request.body } else { &request.body_raw };
        let converted = self.run(text);
        if converted == *text {
            return None;
        }
        Decoration::annotation(converted, "muted").into_answer()
    }
}

yapfast_plugin!(Converter);
kit::export!(decorate: Converter);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_but_the_old_text_is_in_a_section() {
        assert_eq!(kit::form::missing(MANIFEST, SECTIONS), ["to", "kinds"], "My units is the page's own row");
    }

    #[test]
    fn kinds_filter_and_plain_words_are_left() {
        assert_eq!(conversion("10 km", &["weight"], 2, "imperial"), "10 km");
        assert_eq!(conversion("I have 3 apples and 12 friends", &KINDS, 2, "imperial"), "I have 3 apples and 12 friends");
        assert_eq!(conversion("10 km and 6 mi", &KINDS, 2, "metric"), "10 km and 6 mi", "metric has no mile rule");
        assert_eq!(conversion("10 km", &KINDS, 2, "imperial"), "6.22mi");
    }
}
