//! Content Warning: words you list are covered until you click them.
//!
//! Re-implemented from the behaviour of Equicord's ContentWarning (GPL-3.0);
//! no code of it is used. The original blurs a message that says one of the
//! trigger words until it is hovered or clicked. Here a decoration lays
//! `spoiler` marks over the words (or over the whole message's text), which
//! Yapfast covers until they are clicked and counts apart from the message's
//! own spoilers, can cover the message's pictures with `blur_media`, and can
//! say under the text that something was covered.

use kit::{Decorate, DecorateRequest, Decoration, Host, Mark, ui};
use regex_lite::{Regex, RegexBuilder};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

use kit::scope;
use scope::Picker;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The longest run of words one mark names.
const MAX_CHARS: usize = Mark::MAX_CHARS;
/// Markdown's own characters, which split a line into differently styled runs.
const MARKDOWN: &[char] = &['*', '_', '~', '|', '`'];

/// How the words are matched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Matching {
    pub regex: bool,
    pub whole_word: bool,
    pub case: bool,
}

/// One trigger compiled: a pattern as it is or a word as written, a whole
/// word when asked, with or without case.
pub fn compile(word: &str, how: Matching) -> Result<Regex, String> {
    let word = word.trim();
    if word.is_empty() {
        return Err("empty".to_owned());
    }
    let mut source = if how.regex { format!("(?:{word})") } else { regex_lite::escape(word) };
    if how.whole_word {
        let wordy = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        // A boundary only where the word has a word character to meet it.
        if how.regex || wordy(word.chars().next()) {
            source = format!(r"\b{source}");
        }
        if how.regex || wordy(word.chars().last()) {
            source = format!(r"{source}\b");
        }
    }
    RegexBuilder::new(&source).case_insensitive(!how.case).build().map_err(|why| why.to_string())
}

/// What a match names, as a mark can: one line, without markdown's own
/// characters at its edges, 1 to 200 characters.
fn as_mark(text: &str) -> Option<String> {
    let text = text.trim_matches(|c: char| c.is_whitespace() || MARKDOWN.contains(&c));
    (!text.is_empty() && !text.contains('\n') && text.chars().count() <= MAX_CHARS).then(|| text.to_owned())
}

/// Every distinct piece of `body` the triggers match, as marks name them.
pub fn found(body: &str, triggers: &[Regex]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in body.lines() {
        for trigger in triggers {
            for hit in trigger.find_iter(line) {
                if let Some(text) = as_mark(hit.as_str())
                    && !out.contains(&text)
                {
                    out.push(text);
                }
            }
        }
    }
    out
}

/// Whether a word is a link, a mention, a channel or a custom emoji, which
/// Yapfast draws as its own run and a mark never covers.
fn special(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || (token.starts_with('<') && token.ends_with('>'))
}

/// The whole message's plain runs, as best marks can name them: each line cut
/// at markdown's characters and around links, mentions and emoji, longest
/// first.
pub fn segments(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in body.lines() {
        let line = line.trim_start_matches(['>', '#', '-', ' ']);
        for piece in line.split(MARKDOWN) {
            let mut words: Vec<&str> = Vec::new();
            let flush = |words: &mut Vec<&str>, out: &mut Vec<String>| {
                let joined = words.join(" ");
                words.clear();
                // A long run goes as pieces a mark takes.
                let chars: Vec<char> = joined.chars().collect();
                for chunk in chars.chunks(MAX_CHARS) {
                    let chunk: String = chunk.iter().collect();
                    if let Some(text) = as_mark(&chunk)
                        && !out.contains(&text)
                    {
                        out.push(text);
                    }
                }
            };
            for word in piece.split(' ') {
                if special(word) {
                    flush(&mut words, &mut out);
                } else {
                    words.push(word);
                }
            }
            flush(&mut words, &mut out);
        }
    }
    out.sort_by_key(|text| std::cmp::Reverse(text.chars().count()));
    out
}

/// The decoration for what was found: spoiler marks, and the parts the
/// settings ask for.
pub fn answer(covered: &[String], named: &[String], notice: &str, blur: bool) -> Option<Value> {
    if covered.is_empty() {
        return None;
    }
    let marks = covered.iter().map(|text| Mark::new(text.as_str(), "spoiler")).collect();
    let line = match notice {
        "warn" => Some("Covered: click to show".to_owned()),
        "words" => {
            let mut words: Vec<String> = Vec::new();
            for word in named.iter().map(|word| word.to_lowercase()) {
                if !words.contains(&word) {
                    words.push(word);
                }
            }
            Some(format!("Covered: {}", words.join(", ")))
        }
        _ => None,
    };
    let base = match line {
        Some(line) => Decoration::annotation(line, "warning"),
        None => Decoration::default(),
    };
    Decoration { marks, blur_media: blur, ..base }.into_answer()
}

#[derive(Default)]
struct ContentWarning {
    host: Host,
    picker: Picker,
    triggers: Vec<Regex>,
    /// The words as listed, with what didn't compile and why.
    listed: Vec<(String, Result<(), String>)>,
    probe: String,
}

impl ContentWarning {
    fn matching(&self) -> Matching {
        Matching { regex: self.host.boolean("regex"), whole_word: self.host.boolean("whole_word"), case: self.host.boolean("case") }
    }

    fn rebuild(&mut self) {
        let how = self.matching();
        self.triggers.clear();
        self.listed.clear();
        for row in self.host.rows("words") {
            let word = kit::field(&row, "word");
            if word.trim().is_empty() {
                continue;
            }
            match compile(&word, how) {
                Ok(regex) => {
                    self.triggers.push(regex);
                    self.listed.push((word, Ok(())));
                }
                Err(why) => self.listed.push((word, Err(why))),
            }
        }
    }

    fn page(&mut self) {
        let mut tried = vec![ui::row([ui::input("probe", "Type a message to see what is covered", &self.probe)])];
        if self.listed.is_empty() {
            tried.push(ui::row([ui::empty_state("search", "No trigger words yet", "Add some above, then type here to see what is covered.")]));
        }
        for (word, state) in &self.listed {
            let (said, tone) = match state {
                Err(why) => (ui::clip(why, 60), "danger"),
                Ok(()) => ("Works".to_owned(), "success"),
            };
            tried.push(ui::row([ui::code(word), ui::at_end(ui::badge(&said, tone))]));
        }
        if !self.probe.trim().is_empty() && !self.listed.is_empty() {
            let covered = found(&self.probe, &self.triggers);
            tried.push(ui::card(if covered.is_empty() {
                vec![ui::muted("Nothing in it would be covered.")]
            } else {
                let words: Vec<String> = covered.iter().map(|word| format!("`{}`", word.replace('`', "'"))).collect();
                vec![ui::muted("Would be covered"), ui::text(&words.join("  "))]
            }));
        }
        // The original's Flagged Words first, then the port's rows in sections.
        let mut rows = vec![ui::row([ui::settings_form(&["words"])])];
        rows.extend(ui::group("Matching", [ui::row([ui::settings_form(&["regex", "whole_word", "case"])])]));
        rows.extend(ui::group("What is covered", [ui::row([ui::settings_form(&["cover", "notice", "blur_media", "own"])])]));
        rows.extend(self.picker.rows("Where trigger words are covered."));
        rows.extend(ui::group("Try it", tried));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh_page(&mut self) {
        self.picker.refresh(&mut self.host);
        self.page();
    }
}

impl Decorate for ContentWarning {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if request.body.is_empty() || self.triggers.is_empty() {
            return None;
        }
        if request.own && !self.host.boolean("own") {
            return None;
        }
        if !self.picker.scope.covers(&request.room) {
            return None;
        }
        let named = found(&request.body, &self.triggers);
        if named.is_empty() {
            return None;
        }
        let covered = if self.host.string("cover") == "message" { segments(&request.body) } else { named.clone() };
        answer(&covered, &named, &self.host.string("notice"), self.host.boolean("blur_media"))
    }
}

impl Plugin for ContentWarning {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not inside a 16 ms decoration.
        self.host.read_all();
        self.picker.load(&self.host);
        self.rebuild();
        self.refresh_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in &answers.replies {
            if tag == scope::SERVERS_TAG && self.picker.servers_answered(answer) {
                redraw = true;
            }
        }
        if answers.touched() {
            self.rebuild();
            kit::redecorate();
            self.page();
        }
        if redraw {
            // Only drawn again: asking for the servers again from their
            // answer would ask for ever.
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, value, .. } = input else { return };
        if slot != "settings.page" {
            return;
        }
        if id == "#opened" {
            self.refresh_page();
        } else if id == "probe" {
            self.probe = value;
            self.page();
        } else if self.picker.input(&mut self.host, &id, &value) {
            kit::redecorate();
            self.page();
        } else if self.picker.take_redraw() {
            self.page();
        }
    }
}

yapfast_plugin!(ContentWarning);
kit::export!(decorate: ContentWarning);

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::json::json;

    fn triggers(words: &[&str], how: Matching) -> Vec<Regex> {
        words.iter().map(|word| compile(word, how).unwrap()).collect()
    }

    #[test]
    fn words_match_as_asked() {
        let loose = Matching::default();
        assert_eq!(found("Spiders and a spider", &triggers(&["spider"], loose)), vec!["Spider", "spider"]);
        assert_eq!(found("concatenate", &triggers(&["cat"], loose)), vec!["cat"], "inside words, as the original");
        let whole = Matching { whole_word: true, ..loose };
        assert!(found("concatenate", &triggers(&["cat"], whole)).is_empty());
        assert_eq!(found("a cat!", &triggers(&["cat"], whole)), vec!["cat"]);
        let case = Matching { case: true, ..loose };
        assert!(found("SPIDER", &triggers(&["spider"], case)).is_empty());
        let regex = Matching { regex: true, ..loose };
        assert_eq!(found("blood and bloody", &triggers(&["blood(y)?"], regex)), vec!["blood", "bloody"]);
        assert!(compile("(", regex).is_err());
        assert_eq!(found("**gore** here", &triggers(&["gore"], loose)), vec!["gore"]);
        assert_eq!(found("**gore**", &triggers(&[r"\*\*gore\*\*"], regex)), vec!["gore"], "markdown's edges are left out");
    }

    #[test]
    fn the_whole_message_as_runs() {
        assert_eq!(segments("hello **big** world"), vec!["hello", "world", "big"]);
        assert_eq!(segments("see https://x.y now <@123> ok"), vec!["see", "now", "ok"]);
        assert_eq!(segments("> quoted line\n- item"), vec!["quoted line", "item"]);
    }

    #[test]
    fn the_answer() {
        assert!(answer(&[], &[], "warn", true).is_none());
        let shown = answer(&["Gore".into()], &["Gore".into()], "words", true).unwrap();
        assert_eq!(shown["marks"], json!([{ "text": "Gore", "style": "spoiler" }]));
        assert_eq!(shown["annotation"]["text"], "Covered: gore");
        assert_eq!(shown["blur_media"], true);
        let plain = answer(&["x".into()], &["x".into()], "off", false).unwrap();
        assert!(plain.get("annotation").is_none() && plain.get("blur_media").is_none());
        let many: Vec<String> = (0..40).map(|n| n.to_string()).collect();
        assert_eq!(answer(&many, &many, "off", false).unwrap()["marks"].as_array().unwrap().len(), 16);
    }
}
