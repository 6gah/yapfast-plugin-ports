//! Tone Indicators: what `/srs`, `/j` and friends mean, on hover over each
//! one in the text, as the original's tooltip; a line under the message is an
//! option.
//!
//! Re-implemented from the behaviour of Equicord's ToneIndicators (GPL-3.0);
//! no code of it is used. The built-in list is the community's usual set.

use kit::{Decorate, DecorateRequest, Decoration, Host, Mark, field};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const BUILT_IN: &[(&str, &str)] = &[
    ("j", "joking"), ("hj", "half joking"), ("s", "sarcastic"), ("sarc", "sarcastic"), ("srs", "serious"),
    ("g", "genuine"), ("gen", "genuine"), ("lh", "light hearted"), ("lhh", "light hearted"), ("t", "teasing"),
    ("nm", "not mad"), ("nbh", "nobody here"), ("nay", "not angry at you"), ("ly", "lyrics"), ("ip", "inside joke"),
    ("rt", "rhetorical question"), ("pl", "platonic"), ("r", "romantic"), ("c", "copypasta"), ("cb", "clickbait"),
    ("f", "fake"), ("th", "threat"), ("hyp", "hyperbole"), ("m", "metaphorical"), ("li", "literal"), ("lu", "a little upset"),
    ("nf", "not forced"), ("nsb", "not subtweeting"), ("sx", "sexual intent"), ("nsx", "not sexual intent"), ("q", "quote"),
    ("a", "alterous"), ("cj", "clueless joke"), ("jk", "just kidding"), ("neg", "negative connotation"), ("pos", "positive connotation"),
    ("p", "platonic"), ("ay", "at you"), ("ns", "non sarcastic"), ("ex", "exaggeration"), ("tm", "trying to be mean"),
    ("fyi", "for your information"), ("wk", "weak"), ("sk", "serious kidding"),
];

#[derive(Default)]
struct Tone {
    host: Host,
}

/// The indicators in `body`, in order, each as written (without the prefix)
/// with its meaning, once each whatever its case.
pub fn found(body: &str, prefix: &str, custom: &[(String, String)]) -> Vec<(String, String)> {
    if prefix.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(String, String)> = Vec::new();
    let mut rest = body;
    let mut at = 0;
    while let Some(i) = rest.find(prefix) {
        let abs = at + i;
        let before_ok = abs == 0 || body[..abs].chars().next_back().is_none_or(char::is_whitespace);
        let after = &body[abs + prefix.len()..];
        let word: String = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let next = after[word.len()..].chars().next();
        // `s/a/b/` is sed, not a tone.
        let tail_ok = next.is_none_or(|c| c.is_whitespace() || (!c.is_alphanumeric() && c != '/'));
        if before_ok && tail_ok && !word.is_empty() {
            let lower = word.to_lowercase();
            let meaning = custom
                .iter()
                .find(|(short, _)| short.to_lowercase() == lower)
                .map(|(_, m)| m.clone())
                .or_else(|| BUILT_IN.iter().find(|(short, _)| *short == lower).map(|(_, m)| (*m).to_owned()));
            if let Some(meaning) = meaning
                && !out.iter().any(|(known, _)| known.to_lowercase() == lower)
            {
                out.push((word, meaning));
            }
        }
        let step = i + prefix.len();
        at += step;
        rest = &rest[step..];
    }
    out
}

impl Decorate for Tone {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if request.body.is_empty() || (request.own && !self.host.boolean("mine")) {
            return None;
        }
        let prefix = self.host.string("prefix");
        let custom: Vec<(String, String)> = self
            .host
            .rows("custom")
            .iter()
            .map(|row| (field(row, "short").trim().to_owned(), field(row, "meaning").trim().to_owned()))
            .filter(|(short, meaning)| !short.is_empty() && !meaning.is_empty())
            .collect();
        let tones = found(&request.body, &prefix, &custom);
        if tones.is_empty() {
            return None;
        }
        let mut answer = Decoration::default();
        let look = self.host.string("look");
        if look != "none" {
            let style = if matches!(look.as_str(), "bold" | "highlight") { look.as_str() } else { "italic" };
            // The longest first: where `/s` and `/srs` both start at one
            // place, the mark that names more wins.
            let mut marks: Vec<Mark> = tones
                .iter()
                .map(|(short, meaning)| Mark::new(format!("{prefix}{short}"), style).tip(&capital(meaning)))
                .collect();
            marks.sort_by_key(|mark| std::cmp::Reverse(mark.text.chars().count()));
            answer.marks = marks;
        }
        if look == "none" || self.host.boolean("line") {
            let line: Vec<String> = tones.iter().map(|(short, meaning)| format!("{prefix}{} = {meaning}", short.to_lowercase())).collect();
            answer.annotation = Decoration::annotation(line.join(" · "), "muted").annotation;
        }
        answer.into_answer()
    }
}

/// "half joking" as the original's tooltip says it: "Half joking".
fn capital(meaning: &str) -> String {
    let mut chars = meaning.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl Plugin for Tone {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A decoration has 16 ms: what it reads is read now, in activate's two seconds.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            kit::redecorate();
        }
    }
}

yapfast_plugin!(Tone);
kit::export!(decorate: Tone);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indicators_are_found_once_in_order() {
        let found = found("fine /srs and also /J, /srs again", "/", &[]);
        assert_eq!(found, vec![("srs".into(), "serious".into()), ("J".into(), "joking".into())]);
        assert_eq!(capital("half joking"), "Half joking");
    }

    #[test]
    fn paths_sed_and_unknowns_are_not_tones() {
        assert!(found("see a/b/c and s/x/y/ and /zzz and http://x/s", "/", &[]).is_empty());
        assert!(found("a/srs", "/", &[]).is_empty());
        assert_eq!(found("hello /mine", "/", &[("mine".into(), "my own".into())]), vec![("mine".into(), "my own".into())]);
        assert_eq!(found("ok //srs", "//", &[]), vec![("srs".into(), "serious".into())]);
    }
}
