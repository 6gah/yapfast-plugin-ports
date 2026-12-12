//! Talk In Reverse: a composer switch that sends what you write backwards.
//!
//! Re-implemented from the behaviour of Equicord's TalkInReverse; no code of it
//! is used. As the original's `lastState`, the switch lives only until the
//! plugin or the app stops: it starts off and is never written to storage.

use kit::{Host, ui};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Reverse {
    host: Host,
    on: bool,
}

fn flip(text: &str) -> String {
    text.chars().rev().collect()
}

/// Whether a piece of text has to go as written. What is in the composer is what
/// was typed, not Discord's text: a mention picked from the list reads `@Name`
/// and a custom emoji `:name:` (Yapfast turns them into `<@id>` and
/// `<:name:id>` after this), so those, and Discord's own tags, stay as they are.
fn untouchable(word: &str) -> bool {
    let named = word.trim_end_matches(['.', ',', '!', '?', ')', ';']);
    let shortcode = named.len() >= 3
        && named.starts_with(':')
        && named.ends_with(':')
        && named[1..named.len() - 1].chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    word.starts_with("http://")
        || word.starts_with("https://")
        || word.starts_with("<@")
        || word.starts_with("<#")
        || word.starts_with("<:")
        || word.starts_with("<a:")
        || word.starts_with("<t:")
        || (word.starts_with('@') && word.len() > 1)
        || shortcode
}

/// Splits text into runs of code (kept) and the rest.
fn runs(text: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('`') {
        if at > 0 {
            out.push((false, &rest[..at]));
        }
        let from = &rest[at..];
        let ticks = from.chars().take_while(|c| *c == '`').count();
        let fence = &from[..ticks];
        let end = from[ticks..].find(fence).map_or(from.len(), |close| ticks + close + ticks);
        out.push((true, &from[..end]));
        rest = &from[end..];
    }
    if !rest.is_empty() {
        out.push((false, rest));
    }
    out
}

fn plain(text: &str, mode: &str, keep: bool) -> String {
    if mode == "letters" && !keep {
        return flip(text);
    }
    // Words, with the white space between them kept in place.
    let mut pieces: Vec<(bool, String)> = Vec::new();
    let mut word = String::new();
    let mut space = String::new();
    for c in text.chars() {
        if c.is_whitespace() {
            if !word.is_empty() {
                pieces.push((true, std::mem::take(&mut word)));
            }
            space.push(c);
        } else {
            if !space.is_empty() {
                pieces.push((false, std::mem::take(&mut space)));
            }
            word.push(c);
        }
    }
    if !word.is_empty() {
        pieces.push((true, word));
    }
    if !space.is_empty() {
        pieces.push((false, space));
    }
    let mut words: Vec<usize> = pieces.iter().enumerate().filter(|(_, p)| p.0).map(|(i, _)| i).collect();
    if mode == "letters" {
        // Reverse the letters of the whole text, but a kept word stays as written.
        let originals: Vec<String> = pieces.iter().map(|p| p.1.clone()).collect();
        let n = originals.len();
        let mut out = vec![String::new(); n];
        for (i, piece) in originals.iter().enumerate() {
            let target = n - 1 - i;
            out[target] = if piece.is_empty() || (pieces[i].0 && untouchable(piece)) { piece.clone() } else { flip(piece) };
        }
        return out.concat();
    }
    let kept: Vec<bool> = pieces.iter().map(|p| keep && p.0 && untouchable(&p.1)).collect();
    let keepable = |i: usize| kept[i];
    if mode == "words" {
        let movable: Vec<usize> = words.iter().copied().filter(|i| !keepable(*i)).collect();
        let values: Vec<String> = movable.iter().map(|i| pieces[*i].1.clone()).collect();
        for (slot, value) in movable.iter().zip(values.into_iter().rev()) {
            pieces[*slot].1 = value;
        }
    } else {
        for i in words.drain(..) {
            if !keepable(i) {
                pieces[i].1 = flip(&pieces[i].1);
            }
        }
    }
    pieces.into_iter().map(|p| p.1).collect()
}

/// What goes out for `text`.
pub fn reversed(text: &str, mode: &str, keep: bool) -> String {
    if !keep {
        return plain(text, mode, false);
    }
    let parts = runs(text);
    if mode == "letters" {
        // Whole message backwards: code and links stay as written, in their mirrored places.
        let n = parts.len();
        let mut out = vec![String::new(); n];
        for (i, (code, piece)) in parts.iter().enumerate() {
            out[n - 1 - i] = if *code { (*piece).to_owned() } else { plain(piece, mode, true) };
        }
        return out.concat();
    }
    parts
        .iter()
        .map(|(code, piece)| if *code { (*piece).to_owned() } else { plain(piece, mode, true) })
        .collect()
}

impl Reverse {
    fn draw(&self) {
        if !self.host.boolean("show_button") {
            ui::clear_slot("composer");
            return;
        }
        // TalkInReverse's own tooltips: what a click does.
        let words = if self.on { "Disable Reverse Message" } else { "Enable Reverse Message" };
        // As the original: the button turns green when on (a green wash here).
        let mut button = ui::icon_button("toggle", "refresh", words);
        if self.on {
            button["selected"] = true.into();
            button["tone"] = "success".into();
        }
        ui::set_slot("composer", ui::tree([ui::row([button])]));
    }

    fn flip_switch(&mut self) {
        self.on = !self.on;
        // The button shows the state; a toast only when there is no button to.
        if !self.host.boolean("show_button") {
            ui::toast(if self.on { "Sending backwards" } else { "Sending normally" });
        }
        self.draw();
    }
}

impl Plugin for Reverse {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        self.on = false;
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.draw();
        }
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(draft) = hook.draft().filter(|_| hook.hook == HookKind::MessagePreSend) else {
            return Ok(HookOutcome::unchanged());
        };
        if !self.on || draft.body.trim().is_empty() {
            return Ok(HookOutcome::unchanged());
        }
        let body = reversed(&draft.body, &self.host.string("mode"), self.host.boolean("keep"));
        Ok(HookOutcome::changed_draft(Draft { body, ..draft.clone() }))
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { id, .. } if id == "toggle" => self.flip_switch(),
            Input::Keybind { action } if action == "toggle" => self.flip_switch(),
            _ => {}
        }
    }
}

yapfast_plugin!(Reverse);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_words_and_each_word() {
        assert_eq!(reversed("hello world", "letters", false), "dlrow olleh");
        assert_eq!(reversed("one two three", "words", false), "three two one");
        assert_eq!(reversed("one two", "each_word", false), "eno owt");
    }

    #[test]
    fn code_links_and_mentions_stay_as_written() {
        assert_eq!(reversed("ab https://x.y cd", "each_word", true), "ba https://x.y dc");
        assert_eq!(reversed("ab `cd` ef", "each_word", true), "ba `cd` fe");
        assert_eq!(reversed("a <@1> b", "words", true), "b <@1> a");
        assert_eq!(reversed("abc `def`", "letters", true), "`def` cba");
        // What is typed: a picked mention reads @Name, a custom emoji :name:.
        assert_eq!(reversed("hi @Bob :wave: there", "each_word", true), "ih @Bob :wave: ereht");
        assert_eq!(reversed("a <t:1767225600:R> b", "words", true), "b <t:1767225600:R> a");
        assert_eq!(reversed("one @Bob two", "words", true), "two @Bob one");
        assert_eq!(reversed("ab ::", "each_word", true), "ba ::");
    }
}
