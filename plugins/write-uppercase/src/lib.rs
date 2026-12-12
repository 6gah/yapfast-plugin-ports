//! Write Uppercase: the first letter of each sentence goes out capitalised.
//!
//! Re-implemented from the behaviour of Equicord's WriteUpperCase and
//! BetterDiscord's WriteUppercase; no code of either is used. A sentence starts
//! at the beginning of the text and after a `.`, `!` or `?` (with any closing
//! quote or bracket) followed by white space.

use std::collections::BTreeSet;

use kit::{Host, ui};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The settings page: captions over the manifest form, as the original groups them.
const SECTIONS: &[(&str, &[&str])] = &[("Where", &["quick_toggle", "normal", "edits"]), ("Text", &["blocked", "lines", "skip_code"])];


#[derive(Default)]
struct WriteUppercase {
    host: Host,
    room: String,
    /// The conversations the quick toggle turned it off in (BetterDiscord's channel blacklist).
    off: BTreeSet<String>,
}

/// How the text is read.
#[derive(Clone, Debug)]
pub struct Options {
    pub blocked: Vec<String>,
    pub lines: bool,
    pub skip_code: bool,
}

/// Byte ranges of code that must stay as written.
fn code_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(open) = text[at..].find('`') {
        let start = at + open;
        let ticks = text[start..].chars().take_while(|c| *c == '`').count();
        let fence = "`".repeat(ticks);
        let after = start + ticks;
        match text[after..].find(&fence) {
            Some(close) => {
                let end = after + close + ticks;
                out.push((start, end));
                at = end;
            }
            None => {
                out.push((start, text.len()));
                break;
            }
        }
    }
    out
}

fn in_ranges(ranges: &[(usize, usize)], at: usize) -> bool {
    ranges.iter().any(|(start, end)| at >= *start && at < *end)
}

/// Where sentences start, as byte offsets.
fn starts(text: &str, lines: bool) -> Vec<usize> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = vec![0];
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i].1, '.' | '!' | '?') {
            let mut j = i;
            while j < chars.len() && matches!(chars[j].1, '.' | '!' | '?') {
                j += 1;
            }
            while j < chars.len() && matches!(chars[j].1, '\'' | '"' | ')' | ']') {
                j += 1;
            }
            let space = j;
            while j < chars.len() && chars[j].1.is_whitespace() {
                j += 1;
            }
            if j > space && j < chars.len() {
                out.push(chars[j].0);
            }
            i = j.max(i + 1);
        } else if lines && chars[i].1 == '\n' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].1.is_whitespace() {
                j += 1;
            }
            if j < chars.len() {
                out.push(chars[j].0);
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

/// The text with each sentence's first letter in capitals.
pub fn capitalise(text: &str, options: &Options) -> String {
    let ranges = if options.skip_code { code_ranges(text) } else { Vec::new() };
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for start in starts(text, options.lines) {
        if start < last || in_ranges(&ranges, start) {
            continue;
        }
        let rest = &text[start..];
        let Some(first) = rest.chars().next() else { continue };
        let lower = rest.to_lowercase();
        if options.blocked.iter().any(|word| !word.is_empty() && lower.starts_with(word.as_str())) {
            continue;
        }
        if !first.is_lowercase() {
            continue;
        }
        out.push_str(&text[last..start]);
        out.extend(first.to_uppercase());
        last = start + first.len_utf8();
    }
    out.push_str(&text[last..]);
    out
}

impl WriteUppercase {
    fn options(&self) -> Options {
        Options {
            blocked: self
                .host
                .string("blocked")
                .split(',')
                .map(|word| word.trim().to_lowercase())
                .filter(|word| !word.is_empty())
                .collect(),
            lines: self.host.boolean("lines"),
            skip_code: self.host.boolean("skip_code"),
        }
    }
}

impl WriteUppercase {
    /// BetterDiscord's quick toggle beside the composer: on or off in this
    /// conversation. A composer icon like the others (the "Aa" text-case
    /// glyph, as the original's); on, it is selected.
    fn draw(&self) {
        if !self.host.boolean("quick_toggle") {
            ui::clear_slot("composer");
            return;
        }
        let on = !self.off.contains(&self.room);
        let tip = if on { "Write Uppercase is on here" } else { "Write Uppercase is off here" };
        let mut button = ui::icon_button("toggle", "text-case", tip);
        if on {
            button["selected"] = true.into();
        }
        ui::set_slot("composer", ui::tree([ui::row([button])]));
    }
}

impl Plugin for WriteUppercase {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        kit::form::show(None, SECTIONS);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        self.off = self.host.get("off").unwrap_or_default();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.draw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
            self.draw();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, subject, .. } = input else { return };
        if slot != "composer" || id != "toggle" {
            return;
        }
        let room = if subject.is_empty() { self.room.clone() } else { subject };
        if !self.off.remove(&room) {
            self.off.insert(room);
        }
        let off = self.off.clone();
        self.host.put("off", &off);
        self.draw();
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let wanted = match hook.hook {
            HookKind::MessagePreSend => self.host.boolean("normal"),
            HookKind::MessagePreEdit => self.host.boolean("edits"),
            _ => false,
        };
        let wanted = wanted && !(self.host.boolean("quick_toggle") && hook.draft().is_some_and(|draft| self.off.contains(&draft.room)));
        let Some(draft) = hook.draft().filter(|_| wanted) else {
            return Ok(HookOutcome::unchanged());
        };
        let body = capitalise(&draft.body, &self.options());
        if body == draft.body {
            return Ok(HookOutcome::unchanged());
        }
        Ok(HookOutcome::changed_draft(Draft { body, ..draft.clone() }))
    }
}

yapfast_plugin!(WriteUppercase);

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Options {
        Options { blocked: vec!["http".into(), "ok".into()], lines: false, skip_code: true }
    }

    #[test]
    fn each_sentence_starts_in_capitals() {
        assert_eq!(capitalise("hello there. how are you? fine!  great", &options()), "Hello there. How are you? Fine!  Great");
        assert_eq!(capitalise("(hi.) \"yes.\" no", &options()), "(hi.) \"yes.\" No");
    }

    #[test]
    fn blocked_words_and_code_are_left_alone() {
        assert_eq!(capitalise("ok sure. okay fine. https://x.y", &options()), "ok sure. okay fine. https://x.y");
        assert_eq!(capitalise("`code` here. `a.b` c. d", &options()), "`code` here. `a.b` c. D");
    }

    #[test]
    fn line_breaks_count_only_when_asked() {
        assert_eq!(capitalise("one\ntwo", &options()), "One\ntwo");
        let lines = Options { lines: true, ..options() };
        assert_eq!(capitalise("one\ntwo", &lines), "One\nTwo");
    }

    #[test]
    fn every_setting_has_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).iter().all(|key| key == "after_send"), "{:?}", kit::form::missing(MANIFEST, SECTIONS));
    }
}
