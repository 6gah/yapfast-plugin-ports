//! Ingtoninator: adds "ington" to a random word of each message you send.
//!
//! Re-implemented from the behaviour of Equicord's Ingtoninator (GPL-3.0); no
//! code of it is used. Words of letters only, not "I", not ending in a vowel
//! or y, and none inside a link, a mention, an emoji or code are candidates.

use kit::settings::{self, Moved};
use kit::{Host, ui};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Ington {
    host: Host,
    on: bool,
}

/// Byte ranges of `text` no word may be taken from.
fn protected(text: &str, code: bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let end = if code && rest.starts_with("```") {
            Some(rest[3..].find("```").map_or(rest.len(), |e| e + 6))
        } else if code && rest.starts_with('`') {
            Some(rest[1..].find('`').map_or(rest.len(), |e| e + 2))
        } else if rest.starts_with("http://") || rest.starts_with("https://") {
            Some(rest.find(char::is_whitespace).unwrap_or(rest.len()))
        } else if rest.starts_with('<') {
            rest.find('>').map(|e| e + 1)
        } else if (rest.starts_with('@') || rest.starts_with('#')) && !text[..at].chars().next_back().is_some_and(char::is_alphanumeric) {
            // What the composer holds for a picked mention or channel: Yapfast turns
            // `@Name` into `<@id>` after this runs, so the name must stay exactly as typed.
            let word = rest[1..].find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))).unwrap_or(rest.len() - 1);
            Some(1 + word)
        } else if rest.starts_with(':') && !text[..at].chars().next_back().is_some_and(char::is_alphanumeric) {
            // A typed custom emoji, `:name:`, which becomes `<:name:id>` after this runs.
            let word = rest[1..].find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len() - 1);
            (word > 0 && rest[1 + word..].starts_with(':')).then_some(word + 2)
        } else {
            None
        };
        match end {
            Some(length) if length > 0 => {
                out.push((at, at + length));
                at += length;
            }
            _ => {
                at += 1;
                while at < text.len() && !text.is_char_boundary(at) {
                    at += 1;
                }
            }
        }
        let _ = bytes;
    }
    out
}

/// Whether a word may take the ending.
pub fn legal(word: &str) -> bool {
    if word.eq_ignore_ascii_case("i") {
        return false;
    }
    !matches!(word.chars().last().map(|c| c.to_ascii_lowercase()), Some('a' | 'e' | 'o' | 'u' | 'y'))
}

/// The word with the ending on, sharing any overlap; `None` if it already has it.
pub fn ingtonise(word: &str, suffix: &str) -> Option<String> {
    let lower = word.to_lowercase();
    let suffix_lower = suffix.to_lowercase();
    let chars: Vec<char> = suffix_lower.chars().collect();
    let mut overlap = 0;
    for k in (1..=chars.len().min(lower.chars().count())).rev() {
        let head: String = chars[..k].iter().collect();
        if lower.ends_with(&head) {
            overlap = k;
            break;
        }
    }
    if overlap == chars.len() {
        return None;
    }
    let tail: String = suffix.chars().skip(overlap).collect();
    let shout = word.chars().count() > 1 && word.chars().all(|c| !c.is_lowercase());
    Some(format!("{word}{}", if shout { tail.to_uppercase() } else { tail }))
}

/// `body` with `count` random words changed, `seed` choosing which.
pub fn apply(body: &str, suffix: &str, count: usize, code: bool, mut seed: u64) -> Option<String> {
    if suffix.is_empty() {
        return None;
    }
    let skip = protected(body, code);
    let mut words: Vec<(usize, usize)> = Vec::new();
    let mut start: Option<usize> = None;
    for (at, c) in body.char_indices().chain(std::iter::once((body.len(), ' '))) {
        let inside = skip.iter().any(|&(a, b)| at >= a && at < b);
        if c.is_alphabetic() && !inside {
            start.get_or_insert(at);
        } else if let Some(from) = start.take() {
            if legal(&body[from..at]) {
                words.push((from, at));
            }
        }
    }
    if words.is_empty() {
        return None;
    }
    let mut chosen = Vec::new();
    let mut pool = words;
    for _ in 0..count.min(pool.len()) {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        chosen.push(pool.remove((seed % pool.len() as u64) as usize));
    }
    chosen.sort_unstable();
    let mut out = String::new();
    let mut last = 0;
    let mut changed = false;
    for (from, to) in chosen {
        out.push_str(&body[last..from]);
        match ingtonise(&body[from..to], suffix) {
            Some(word) => {
                out.push_str(&word);
                changed = true;
            }
            None => out.push_str(&body[from..to]),
        }
        last = to;
    }
    out.push_str(&body[last..]);
    changed.then_some(out)
}

impl Ington {
    fn draw(&self) {
        if !self.host.boolean("show_button") {
            ui::clear_slot("composer");
            return;
        }
        // Ingtoninator's own tooltips: the state it is in.
        let words = if self.on { "Ingtoninator Enabled" } else { "Ingtoninator Disabled" };
        // One glyph in both states, as the original's leaf: plain when on, a
        // red wash (its --status-danger) when off.
        let mut button = ui::icon_button("toggle", "star", words);
        if !self.on {
            button["selected"] = true.into();
            button["tone"] = "danger".into();
        }
        ui::set_slot("composer", ui::tree([ui::row([button])]));
    }
}

impl Plugin for Ington {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A hook has 25 ms: the settings it reads are read now.
        self.host.read_all();
        // The button used to keep its state in storage (`on`) apart from
        // Start Enabled; both now live in Is Enabled, as the original's
        // isEnabled, which the button flips. The stored state wins: it is
        // what the button last said.
        match settings::migrate(&mut self.host, "on", "is_enabled", Some) {
            Moved::Moved(_) | Moved::Kept => self.host.put(&settings::marker("start_on", "is_enabled"), &true),
            Moved::Nothing => {
                settings::migrate(&mut self.host, "start_on", "is_enabled", Some);
            }
            Moved::Later => {}
        }
        self.on = self.host.boolean("is_enabled");
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.on = self.host.boolean("is_enabled");
            self.draw();
        }
    }


    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(draft) = hook.draft().filter(|_| self.on && hook.hook == HookKind::MessagePreSend) else {
            return Ok(HookOutcome::unchanged());
        };
        let seed = kit::now_ms()
            ^ draft.body.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
        let count = self.host.integer("words").max(1) as usize;
        let suffix = self.host.string("suffix");
        match apply(&draft.body, &suffix, count, self.host.boolean("skip_code"), seed | 1) {
            Some(body) => Ok(HookOutcome::changed_draft(Draft { body, ..draft.clone() })),
            None => Ok(HookOutcome::unchanged()),
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { id, .. } = input
            && id == "toggle"
        {
            // As the original's button: it flips the setting itself.
            self.on = !self.on;
            self.host.set("is_enabled", self.on);
            self.draw();
        }
    }
}

yapfast_plugin!(Ington);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endings_share_overlap_and_match_case() {
        assert_eq!(ingtonise("cat", "ington").as_deref(), Some("catington"));
        assert_eq!(ingtonise("walking", "ington").as_deref(), Some("walkington"));
        assert_eq!(ingtonise("Washington", "ington"), None);
        assert_eq!(ingtonise("CAT", "ington").as_deref(), Some("CATINGTON"));
        assert_eq!(ingtonise("Bit", "ington").as_deref(), Some("Bitington"));
    }

    #[test]
    fn only_legal_words_outside_links_and_code() {
        assert!(!legal("I") && !legal("cake") && !legal("happy") && legal("cat"));
        assert_eq!(apply("a e https://x.test/cat `dog`", "ington", 1, true, 7), None);
        assert_eq!(apply("pet <@123> https://cat.test", "ington", 1, true, 7).as_deref(), Some("petington <@123> https://cat.test"));
        assert_eq!(apply("red bat one", "ington", 5, true, 3).unwrap().matches("ington").count(), 2);
        assert_eq!(apply("@Marcus :cat: #chat dog", "ington", 9, true, 3).as_deref(), Some("@Marcus :cat: #chat dogington"));
    }
}
