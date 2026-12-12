//! Polish Wording: apostrophes, capitals and full stops on what you send.
//!
//! Re-implemented from the behaviour of Equicord's PolishWording (GPL-3.0); no
//! code of it is used. Code spans and links are set aside first, so they come
//! out as they went in.

use kit::Host;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The settings page: captions over the manifest form, as the original groups them.
const SECTIONS: &[(&str, &[&str])] = &[("Words", &["off", "blocked", "apostrophes", "expand"]), ("Sentences", &["capitals", "punctuate", "frequency"])];


/// (spelled with its apostrophe, what it expands to).
const CONTRACTIONS: &[(&str, &str)] = &[
    ("wasn't", "was not"), ("can't", "cannot"), ("don't", "do not"), ("won't", "will not"),
    ("isn't", "is not"), ("aren't", "are not"), ("haven't", "have not"), ("hasn't", "has not"),
    ("hadn't", "had not"), ("doesn't", "does not"), ("didn't", "did not"), ("shouldn't", "should not"),
    ("wouldn't", "would not"), ("couldn't", "could not"), ("weren't", "were not"), ("mustn't", "must not"),
    ("that's", "that is"), ("what's", "what is"), ("there's", "there is"), ("how's", "how is"),
    ("where's", "where is"), ("when's", "when is"), ("who's", "who is"), ("why's", "why is"),
    ("here's", "here is"), ("let's", "let us"),
    ("you'll", "you will"), ("they'll", "they will"), ("it'll", "it will"), ("we'll", "we will"),
    ("i'll", "I will"), ("i'm", "I am"), ("you're", "you are"), ("they're", "they are"), ("we're", "we are"),
    ("he's", "he is"), ("she's", "she is"), ("it's", "it is"),
    ("i've", "I have"), ("you've", "you have"), ("we've", "we have"), ("they've", "they have"),
    ("i'd", "I would"), ("you'd", "you would"), ("he'd", "he would"), ("she'd", "she would"),
    ("it'd", "it would"), ("we'd", "we would"), ("they'd", "they would"),
    ("y'all", "you all"),
];

/// Contractions that are different words once the apostrophe is gone, or that
/// are not worth guessing at: they are never put back.
const NOT_GUESSED: &[&str] = &["ill", "shed", "wed", "its", "hed", "hes", "lets", "were", "id"];

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub apostrophes: bool,
    pub expand: bool,
    pub capitals: bool,
    pub punctuate: bool,
    pub blocked: Vec<String>,
}

fn straight(word: &str) -> String {
    word.replace('\u{2019}', "'")
}

fn without_apostrophe(word: &str) -> String {
    word.chars().filter(|c| *c != '\'').collect()
}

/// `shape`'s capitals laid over `word`: all caps stay all caps, a leading
/// capital stays one.
fn like(word: &str, shape: &str) -> String {
    let letters: Vec<char> = shape.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() > 1 && letters.iter().all(|c| c.is_uppercase()) {
        return word.to_uppercase();
    }
    if letters.first().is_some_and(|c| c.is_uppercase()) {
        let mut chars = word.chars();
        return chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default();
    }
    word.to_owned()
}

fn fix_word(core: &str, options: &Options) -> String {
    let lower = straight(core).to_lowercase();
    if options.expand || options.apostrophes {
        // dont -> don't first, so an expansion sees the apostrophe.
        let mut spelled = lower.clone();
        if !lower.contains('\'')
            && !NOT_GUESSED.contains(&lower.as_str())
            && let Some((with, _)) = CONTRACTIONS.iter().find(|(with, _)| without_apostrophe(with) == lower)
        {
            spelled = (*with).to_owned();
        }
        if options.expand
            && let Some((_, long)) = CONTRACTIONS.iter().find(|(with, _)| *with == spelled)
        {
            return like(long, core);
        }
        if options.apostrophes && spelled != lower {
            return like(&spelled, core);
        }
    }
    core.to_owned()
}

/// The text with code spans swapped for placeholders, and the spans.
fn set_aside(text: &str) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut spans = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('`') {
        out.push_str(&rest[..at]);
        let ticks = rest[at..].chars().take_while(|c| *c == '`').count();
        let fence = "`".repeat(if ticks >= 3 { 3 } else { 1 });
        let after = &rest[at + fence.len()..];
        match after.find(&fence) {
            Some(end) => {
                let span = &rest[at..at + fence.len() + end + fence.len()];
                out.push_str(&format!("\u{1}{}\u{1}", spans.len()));
                spans.push(span.to_owned());
                rest = &rest[at + span.len()..];
            }
            None => {
                out.push_str(&rest[at..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    (out, spans)
}

fn put_back(text: &str, spans: &[String]) -> String {
    let mut out = String::new();
    let mut pieces = text.split('\u{1}');
    out.push_str(pieces.next().unwrap_or_default());
    while let Some(index) = pieces.next() {
        match index.parse::<usize>().ok().and_then(|i| spans.get(i)) {
            Some(span) => out.push_str(span),
            None => out.push_str(index),
        }
        out.push_str(pieces.next().unwrap_or_default());
    }
    out
}

fn word_core(word: &str) -> (&str, &str, &str) {
    let start = word.find(|c: char| c.is_alphanumeric()).unwrap_or(word.len());
    let end = word.rfind(|c: char| c.is_alphanumeric()).map(|i| i + word[i..].chars().next().map_or(1, char::len_utf8)).unwrap_or(start);
    if start >= end {
        return (word, "", "");
    }
    (&word[..start], &word[start..end], &word[end..])
}

/// A word that ends a sentence: ends in . ? or !, but not an ellipsis or an
/// initial such as e.g.
fn ends_sentence(word: &str) -> bool {
    let trimmed = word.trim_end_matches(['"', '\'', ')', '*', '_', '~', '|']);
    if trimmed.ends_with("..") || trimmed.ends_with('\u{2026}') {
        return false;
    }
    if trimmed.ends_with('?') || trimmed.ends_with('!') {
        return true;
    }
    if let Some(stem) = trimmed.strip_suffix('.') {
        let letters = stem.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '.').collect::<String>();
        return !(letters.chars().count() == 1 && letters.chars().all(|c| c.is_alphabetic()) || letters.contains('.'));
    }
    false
}

pub fn polish(text: &str, options: &Options, period: bool) -> String {
    let (plain, spans) = set_aside(text);
    let mut out = String::new();
    let mut start = true;
    let mut pending = false;
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String, start: &mut bool, pending: &mut bool| {
        if word.is_empty() {
            return;
        }
        let whole = std::mem::take(word);
        if whole.contains('\u{1}') || whole.contains("://") || whole.starts_with("www.") || whole.starts_with('<') || whole.starts_with(':') || whole.starts_with('@') {
            out.push_str(&whole);
            *start = false;
            *pending = false;
            return;
        }
        let (lead, core, tail) = word_core(&whole);
        let mut core = fix_word(core, options);
        if options.capitals {
            let lower = straight(&core).to_lowercase();
            if lower == "i" || lower.starts_with("i'") {
                core = like(&core, "I");
                core = format!("I{}", &core[1..]);
            }
            if *start && !options.blocked.iter().any(|b| *b == lower) && !core.starts_with("http") {
                let mut chars = core.chars();
                if let Some(first) = chars.next() {
                    core = first.to_uppercase().chain(chars).collect();
                }
            }
        }
        out.push_str(lead);
        out.push_str(&core);
        out.push_str(tail);
        *start = false;
        *pending = ends_sentence(&whole);
    };
    for c in plain.chars() {
        if c.is_whitespace() {
            flush(&mut word, &mut out, &mut start, &mut pending);
            if c == '\n' || pending {
                start = true;
                pending = false;
            }
            out.push(c);
        } else {
            word.push(c);
        }
    }
    flush(&mut word, &mut out, &mut start, &mut pending);
    if options.punctuate && period {
        out = out
            .split('\n')
            .map(|line| {
                let kept = line.trim_end();
                let last = kept.chars().last();
                // A typed @Name is wired to a mention after the hook: a stop would break it.
                let link = kept.rsplit(' ').next().is_some_and(|w| w.contains("://") || w.starts_with("www.") || w.starts_with('@'));
                if last.is_some_and(|c| c.is_alphanumeric()) && !link {
                    format!("{kept}.")
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    put_back(&out, &spans)
}

#[derive(Default)]
struct Polish {
    host: Host,
}

impl Plugin for Polish {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        kit::form::show(None, SECTIONS);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(draft) = hook.draft().filter(|_| hook.hook == HookKind::MessagePreSend) else {
            return Ok(HookOutcome::unchanged());
        };
        if self.host.boolean("off") {
            return Ok(HookOutcome::unchanged());
        }
        let options = Options {
            apostrophes: self.host.boolean("apostrophes"),
            expand: self.host.boolean("expand"),
            capitals: self.host.boolean("capitals"),
            punctuate: self.host.boolean("punctuate"),
            blocked: self.host.string("blocked").split(',').map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect(),
        };
        let chance = self.host.integer("frequency").clamp(0, 100) as u64;
        let body = polish(&draft.body, &options, kit::now_ms() % 100 < chance || chance == 100);
        if body == draft.body {
            return Ok(HookOutcome::unchanged());
        }
        Ok(HookOutcome::changed_draft(Draft { body, ..draft.clone() }))
    }
}

yapfast_plugin!(Polish);

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Options {
        Options { apostrophes: true, capitals: true, punctuate: true, ..Options::default() }
    }

    #[test]
    fn apostrophes_capitals_and_stops() {
        assert_eq!(polish("i dont know. its fine", &all(), true), "I don't know. Its fine.");
        assert_eq!(polish("Youre RIGHT, wont you", &all(), true), "You're RIGHT, won't you.");
        assert_eq!(polish("see `dont` and http://a.b/dont ok", &all(), true), "See `dont` and http://a.b/dont ok.");
        assert_eq!(polish("wait... e.g. this", &all(), true), "Wait... e.g. this.");
        assert_eq!(polish("line one\nline two", &all(), false), "Line one\nLine two");
    }

    #[test]
    fn expanding_and_blocking() {
        let options = Options { expand: true, capitals: true, blocked: vec!["lol".into()], ..Options::default() };
        assert_eq!(polish("dont go. lol im here", &options, true), "Do not go. lol I am here");
        assert_eq!(polish("It's fine", &options, true), "It is fine");
    }

    #[test]
    fn every_setting_has_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).iter().all(|key| key == "after_send"), "{:?}", kit::form::missing(MANIFEST, SECTIONS));
    }
}
