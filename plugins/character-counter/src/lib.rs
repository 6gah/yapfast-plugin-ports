//! Character Counter: how long the message in the box is, against Discord's limit.
//!
//! Re-implemented from the behaviour of Vencord's CharacterCounter and
//! BetterDiscord's CharCounter (GPL-3.0); no code of either is used. The box's
//! text arrives with `composer_change` after each burst of typing; the count is
//! UTF-16 units, as the originals' `text.length` and Discord's own limit.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The settings sections of the plugin's page.
const SECTIONS: &[(&str, &[&str])] = &[
    ("Limit", &["plan", "custom_limit", "count_spaces"]),
    ("Counter", &["where", "format", "show_after", "show_empty", "show_selected"]),
    ("Colours", &["colour_effects", "warn_at", "danger_at"]),
];

/// What the counter says, from the settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub limit: usize,
    pub format: String,
    pub show_after: f64,
    pub show_empty: bool,
    pub show_selected: bool,
    pub effects: bool,
    pub warn_at: f64,
    pub danger_at: f64,
}

/// A box's count: its length and the selected part's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counted {
    pub length: usize,
    pub selected: usize,
}

/// What is drawn: the words, their tone and a line for the tooltip.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub words: String,
    pub tone: &'static str,
    pub detail: String,
}

/// The box's length as Discord counts it: UTF-16 units, spaces and line breaks
/// included unless asked.
pub fn length(text: &str, spaces: bool) -> usize {
    if spaces {
        text.encode_utf16().count()
    } else {
        text.chars().filter(|c| !c.is_whitespace()).map(char::len_utf16).sum()
    }
}

/// The selection's length: `selection` is `[start, end]` as byte offsets in `body`.
pub fn selected(body: &str, selection: Option<(usize, usize)>, spaces: bool) -> usize {
    let Some((start, end)) = selection else { return 0 };
    body.get(start.min(end)..start.max(end)).map_or(0, |part| length(part, spaces))
}

/// The tone for `percent` of the limit: muted, then warning, then danger (the
/// originals' yellow, orange and red); `normal` when the effects are off.
pub fn tone(percent: f64, look: &Look) -> &'static str {
    if !look.effects {
        "normal"
    } else if percent >= look.danger_at {
        "danger"
    } else if percent >= look.warn_at {
        "warning"
    } else {
        "muted"
    }
}

/// What to draw for a box, or `None` when nothing shows (empty, or before the
/// level the person set).
pub fn view(count: Counted, look: &Look) -> Option<View> {
    if count.length == 0 && !look.show_empty {
        return None;
    }
    let limit = look.limit.max(1);
    let percent = count.length as f64 * 100.0 / limit as f64;
    if percent < look.show_after && count.length != 0 {
        return None;
    }
    let shown = match look.format.as_str() {
        "left" => {
            let left = limit as i64 - count.length as i64;
            if left >= 0 { format!("{left} left") } else { format!("{} over", -left) }
        }
        "used" => count.length.to_string(),
        "percent" => format!("{}%", percent.floor() as u64),
        _ => format!("{}/{limit}", count.length),
    };
    let words = if look.show_selected && count.selected > 0 { format!("{}/{shown}", count.selected) } else { shown };
    let mut detail = format!("{} of {limit} characters ({}%)", count.length, percent.floor() as u64);
    if count.length > limit {
        detail.push_str(&format!(", {} over: it needs {} messages", count.length - limit, count.length.div_ceil(limit)));
    } else {
        detail.push_str(&format!(", {} left", limit - count.length));
    }
    if count.selected > 0 {
        detail.push_str(&format!("; {} selected", count.selected));
    }
    Some(View { words, tone: tone(percent, look), detail })
}

/// The composer slot's tree: the count as words, and in front of it a glyph in
/// the level's tone from the warning level up (the words can't take a tone, and
/// a glyph at the muted level would read as a formatting button).
pub fn composer_tree(view: &View) -> Value {
    let mut cells = Vec::new();
    if matches!(view.tone, "warning" | "danger") {
        let mut glyph = ui::icon_button("level", "text-case", &view.detail);
        glyph["tone"] = json!(view.tone);
        // A composer icon button draws its tone only while selected.
        glyph["selected"] = json!(true);
        cells.push(glyph);
    }
    cells.push(ui::tip(ui::button("count", &view.words), &view.detail));
    ui::tree([ui::row(cells)])
}

/// The banner's tree: the count in its tone and what it comes to.
pub fn banner_tree(view: &View) -> Value {
    ui::tree([ui::row([
        ui::with_icon(ui::toned(ui::text(&view.words), view.tone), "text-case"),
        ui::muted(&view.detail),
    ])])
}

#[derive(Default)]
struct Counter {
    host: Host,
    /// The conversation on screen.
    room: String,
    counts: HashMap<String, Counted>,
    /// Which slot holds the drawing now.
    drawn: Option<&'static str>,
}

impl Counter {
    fn look(&self) -> Look {
        let limit = match self.host.string("plan").as_str() {
            "nitro" => 4000,
            "custom" => self.host.integer("custom_limit").clamp(1, 100_000) as usize,
            _ => 2000,
        };
        Look {
            limit,
            format: self.host.string("format"),
            show_after: self.host.number("show_after").clamp(0.0, 100.0),
            show_empty: self.host.boolean("show_empty"),
            show_selected: self.host.boolean("show_selected"),
            effects: self.host.boolean("colour_effects"),
            warn_at: self.host.number("warn_at"),
            danger_at: self.host.number("danger_at"),
        }
    }

    fn clear(&mut self) {
        if let Some(slot) = self.drawn.take() {
            ui::clear_slot(slot);
        }
    }

    /// Draws the open conversation's count where the person chose.
    fn draw(&mut self) {
        let look = self.look();
        let count = self.counts.get(&self.room).copied().unwrap_or_default();
        let Some(view) = view(count, &look) else {
            self.clear();
            return;
        };
        let (slot, tree) = if self.host.string("where") == "banner" {
            ("banner", banner_tree(&view))
        } else {
            ("composer", composer_tree(&view))
        };
        if self.drawn.is_some_and(|old| old != slot) {
            self.clear();
        }
        ui::set_slot(slot, tree);
        self.drawn = Some(slot);
    }

    /// Reads the draft with its selection; the answer reaches [`Self::reply`].
    fn ask_draft(&mut self, room: &str) {
        if room.is_empty() {
            return;
        }
        let tag = format!("draft:{room}");
        if let Some(answer) = self.host.ask(method::COMPOSER_GET_DRAFT, json!({ "room": room, "detail": true }), &tag) {
            self.reply(tag, answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        let Some(room) = tag.strip_prefix("draft:") else { return };
        // A failed read is quiet: the count stays what the last edit said.
        let HostReturn::Ok(draft) = answer else { return };
        let spaces = self.host.boolean("count_spaces");
        let (body, selection) = match &draft {
            Value::String(body) => (body.clone(), None),
            other => (
                other["body"].as_str().unwrap_or_default().to_owned(),
                other["selection"].as_array().and_then(|pair| Some((pair.first()?.as_u64()? as usize, pair.get(1)?.as_u64()? as usize))),
            ),
        };
        let count = Counted { length: length(&body, spaces), selected: selected(&body, selection, spaces) };
        self.counts.insert(room.to_owned(), count);
        if room == self.room {
            self.draw();
        }
    }
}

impl Plugin for Counter {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        kit::form::show(
            Some("Counts what you type in the message box against Discord's limit, and warns you before a message gets too long."),
            SECTIONS,
        );
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            self.reply(tag, answer);
        }
        if touched {
            self.clear();
            self.draw();
            // The count was made under the old settings (spaces, say): count the draft again.
            let room = self.room.clone();
            if !room.is_empty() {
                self.ask_draft(&room);
            }
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match event.kind().to_string().as_str() {
            "room_selected" => {
                self.room = event.room().unwrap_or_default().to_owned();
                let room = self.room.clone();
                self.draw();
                // A draft left unsent there counts too.
                self.ask_draft(&room);
            }
            "composer_change" => {
                let room = event.payload()["room"].as_str().or(event.room()).unwrap_or_default().to_owned();
                let text = event.payload()["text"].as_str().unwrap_or_default();
                let spaces = self.host.boolean("count_spaces");
                // An edit ends a selection; the next read says if a new one is there.
                self.counts.insert(room.clone(), Counted { length: length(text, spaces), selected: 0 });
                if self.room.is_empty() {
                    self.room = room.clone();
                }
                if room == self.room {
                    self.draw();
                    if self.host.boolean("show_selected") {
                        self.ask_draft(&room);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, .. } = input else { return };
        if slot == "composer" && (id == "count" || id == "level") {
            // A click reads the selection and says what the count comes to.
            let room = self.room.clone();
            self.ask_draft(&room);
            let look = self.look();
            let count = self.counts.get(&room).copied().unwrap_or_default();
            let shown = Look { show_after: 0.0, show_empty: true, ..look };
            if let Some(view) = view(count, &shown) {
                ui::toast(&view.detail);
            }
        }
    }
}

yapfast_plugin!(Counter);

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look {
            limit: 2000,
            format: "count".into(),
            show_after: 0.0,
            show_empty: false,
            show_selected: false,
            effects: true,
            warn_at: 50.0,
            danger_at: 90.0,
        }
    }

    #[test]
    fn counts_utf16_like_discord() {
        assert_eq!(length("héllo", true), 5);
        assert_eq!(length("a\u{1F600}", true), 3);
        assert_eq!(length("a b\nc", true), 5);
        assert_eq!(length("a b\nc", false), 3);
    }

    #[test]
    fn selection_is_byte_offsets() {
        assert_eq!(selected("héllo wörld", Some((0, 6)), true), 5);
        assert_eq!(selected("abc", Some((2, 1)), true), 1);
        assert_eq!(selected("abc", None, true), 0);
        // Inside a character: nothing, never a panic.
        assert_eq!(selected("é", Some((0, 1)), true), 0);
        assert_eq!(selected("abc", Some((0, 99)), true), 0);
    }

    #[test]
    fn tones_follow_the_levels() {
        let l = look();
        assert_eq!(tone(10.0, &l), "muted");
        assert_eq!(tone(50.0, &l), "warning");
        assert_eq!(tone(89.9, &l), "warning");
        assert_eq!(tone(90.0, &l), "danger");
        assert_eq!(tone(120.0, &l), "danger");
        assert_eq!(tone(95.0, &Look { effects: false, ..l }), "normal");
    }

    #[test]
    fn views_by_format_and_threshold() {
        let l = look();
        assert!(view(Counted::default(), &l).is_none());
        assert_eq!(view(Counted::default(), &Look { show_empty: true, ..look() }).unwrap().words, "0/2000");
        let some = Counted { length: 120, selected: 0 };
        assert_eq!(view(some, &l).unwrap().words, "120/2000");
        assert_eq!(view(some, &Look { format: "left".into(), ..look() }).unwrap().words, "1880 left");
        assert_eq!(view(Counted { length: 2005, selected: 0 }, &Look { format: "left".into(), ..look() }).unwrap().words, "5 over");
        assert_eq!(view(some, &Look { format: "used".into(), ..look() }).unwrap().words, "120");
        assert_eq!(view(some, &Look { format: "percent".into(), ..look() }).unwrap().words, "6%");
        assert!(view(some, &Look { show_after: 50.0, ..look() }).is_none());
        assert!(view(Counted { length: 1000, selected: 0 }, &Look { show_after: 50.0, ..look() }).is_some());
        let picked = Counted { length: 120, selected: 3 };
        assert_eq!(view(picked, &Look { show_selected: true, ..look() }).unwrap().words, "3/120/2000");
        assert_eq!(view(picked, &l).unwrap().words, "120/2000");
        let over = view(Counted { length: 4500, selected: 0 }, &l).unwrap();
        assert!(over.detail.contains("3 messages") && over.tone == "danger", "{over:?}");
    }

    #[test]
    fn every_setting_is_on_the_page() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty());
    }
}
