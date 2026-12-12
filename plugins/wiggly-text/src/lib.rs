//! Wiggly Text: a markdown of its own that makes words wiggle.
//!
//! Re-implemented from the behaviour of Equicord's WigglyText (GPL-3.0); no
//! code of it is used. The original reads `<~text~>` (left and right),
//! `^~text~^` (up and down) and `)~text~(` (in a circle) in messages and
//! animates the letters between them, for whoever has it on: nothing changes
//! what is sent. Here a decoration lays a `wiggle` (or `rainbow`) mark over
//! the words between each pair, and a `replace` shows each pair as just its
//! words (the delimiters are taken off the screen, not out of the message), as
//! the original draws it. Yapfast has one wiggle, so the three syntaxes can
//! each be given a style. When the words between a pair also appear elsewhere
//! in the message, the pair is left as typed and the whole span moves, since a
//! mark styles every place the text says its words.

use kit::{Decorate, DecorateRequest, Decoration, Host, Mark, TextSwap, ui};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The most marks Yapfast takes on one message.
const MAX_MARKS: usize = Mark::MAX;
/// The longest run of words one mark names.
const MAX_CHARS: usize = Mark::MAX_CHARS;
/// Markdown's own characters, which split a line into differently styled runs.
const MARKDOWN: &[char] = &['*', '_', '~', '|', '`'];

/// One syntax: what opens it, what closes it, and the style it is drawn in
/// (`wiggle`, `rainbow`, or `off`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Syntax {
    pub open: String,
    pub close: String,
    pub style: String,
}

/// The original's three, each with the style its setting gives it.
pub fn syntaxes(x: &str, y: &str, circle: &str) -> Vec<Syntax> {
    [("<~", "~>", x), ("^~", "~^", y), (")~", "~(", circle)]
        .into_iter()
        .map(|(open, close, style)| Syntax { open: open.into(), close: close.into(), style: style.into() })
        .collect()
}

/// One piece of text between a pair, with the pair's style and the whole
/// span as it was typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub inner: String,
    pub whole: String,
    pub style: String,
}

/// Every span between a pair of delimiters, leftmost first, as the original
/// reads them: the shortest text that isn't empty, and a close not followed
/// by `_`.
pub fn spans(body: &str, syntaxes: &[Syntax]) -> Vec<Found> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < body.len() {
        let rest = &body[at..];
        // The syntax that opens soonest here.
        let next = syntaxes
            .iter()
            .filter(|syntax| syntax.style != "off" && !syntax.open.is_empty() && !syntax.close.is_empty())
            .filter_map(|syntax| rest.find(&syntax.open).map(|start| (start, syntax)))
            .min_by_key(|(start, _)| *start);
        let Some((start, syntax)) = next else { break };
        let inner_from = start + syntax.open.len();
        let mut search = inner_from;
        let mut closed = None;
        while let Some(found) = rest[search..].find(&syntax.close) {
            let close = search + found;
            let after = &rest[close + syntax.close.len()..];
            if close > inner_from && !after.starts_with('_') {
                closed = Some(close);
                break;
            }
            // Past this close and on to the next one, a character at a time.
            search = close + rest[close..].chars().next().map_or(1, char::len_utf8);
        }
        match closed {
            Some(close) => {
                out.push(Found {
                    inner: rest[inner_from..close].to_owned(),
                    whole: rest[start..close + syntax.close.len()].to_owned(),
                    style: syntax.style.clone(),
                });
                at += close + syntax.close.len();
            }
            None => at += start + rest[start..].chars().next().map_or(1, char::len_utf8),
        }
    }
    out
}

/// The plain runs of some text as marks can name them: cut at line breaks
/// and markdown's characters, trimmed, 1 to 200 characters each.
fn runs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        for piece in line.split(MARKDOWN) {
            let chars: Vec<char> = piece.chars().collect();
            for chunk in chars.chunks(MAX_CHARS) {
                let chunk: String = chunk.iter().collect();
                let chunk = chunk.trim();
                if !chunk.is_empty() {
                    out.push(chunk.to_owned());
                }
            }
        }
    }
    out
}

/// Where code sits in some text (inline backtick spans and fences), as byte
/// ranges. A fence or span left open runs to the end of the text.
fn code_ranges(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != b'`' {
            at += 1;
            continue;
        }
        let mut run = 0;
        while at + run < bytes.len() && bytes[at + run] == b'`' {
            run += 1;
        }
        let ticks = "`".repeat(run);
        let from = at + run;
        match text[from..].find(&ticks) {
            Some(found) => {
                let mut end = from + found + run;
                while end < bytes.len() && bytes[end] == b'`' {
                    end += 1;
                }
                out.push((at, end));
                at = end;
            }
            None if run >= 3 => {
                out.push((at, bytes.len()));
                break;
            }
            None => at = from,
        }
    }
    out
}

/// Whether `whole` is also written inside code in `text`.
fn in_code(text: &str, whole: &str) -> bool {
    let code = code_ranges(text);
    text.match_indices(whole).any(|(start, found)| code.iter().any(|&(from, to)| start >= from && start + found.len() <= to))
}

/// What a message's decoration holds: the marks (from the rendered `body`),
/// and (when `hide` is on) the swaps that show each pair as only its words.
/// A mark styles every place the text says its words, so when the words also
/// appear outside a pair the mark names the whole span, delimiters too, and
/// that pair is left as typed. The swaps are built from `raw`, Discord's own
/// text (what the host matches `from` against), so a pair holding a mention
/// or custom emoji still loses its delimiters; a pair also written inside
/// code is left alone, since the host swaps every appearance. An empty `raw`
/// (an older host) is read as the rendered body.
pub fn plan(body: &str, raw: &str, syntaxes: &[Syntax], hide: bool) -> (Vec<Mark>, Vec<TextSwap>) {
    let found = spans(body, syntaxes);
    let mut marks: Vec<Mark> = Vec::new();
    let push = |text: &str, style: &str, out: &mut Vec<Mark>| {
        let mark = Mark::new(text, style);
        if out.len() < MAX_MARKS && !out.contains(&mark) {
            out.push(mark);
        }
    };
    // Which of the body's pairs keep their delimiters (the whole span is marked).
    let mut kept = Vec::with_capacity(found.len());
    for span in &found {
        let pieces = runs(&span.inner);
        let plain = pieces.len() == 1 && pieces[0] == span.inner.trim();
        if plain && span.whole.chars().count() <= MAX_CHARS {
            let inner = &pieces[0];
            let inside: usize = found.iter().filter(|other| other.inner.contains(inner.as_str())).map(|other| other.inner.matches(inner.as_str()).count()).sum();
            if body.matches(inner.as_str()).count() > inside {
                push(&span.whole, &span.style, &mut marks);
                kept.push(true);
                continue;
            }
        }
        for piece in pieces {
            push(&piece, &span.style, &mut marks);
        }
        kept.push(false);
    }
    let mut swaps: Vec<TextSwap> = Vec::new();
    if hide {
        let raw = if raw.is_empty() { body } else { raw };
        let raw_found = spans(raw, syntaxes);
        for (index, span) in raw_found.iter().enumerate() {
            // The raw pair that is the body's pair of the same place; when the
            // two read differently, only a pair that is the same text in both.
            let same = if raw_found.len() == found.len() { Some(index) } else { found.iter().position(|other| other.whole == span.whole) };
            let Some(same) = same else { continue };
            if kept[same] || span.inner.trim().is_empty() || in_code(raw, &span.whole) {
                continue;
            }
            let swap = TextSwap::new(span.whole.as_str(), span.inner.as_str());
            if swaps.len() < TextSwap::MAX && !swaps.contains(&swap) {
                swaps.push(swap);
            }
        }
    }
    (marks, swaps)
}

/// The marks alone: each span's words in its style.
pub fn marks(body: &str, syntaxes: &[Syntax]) -> Vec<Mark> {
    plan(body, "", syntaxes, false).0
}

#[derive(Default)]
struct Wiggly {
    host: Host,
    syntaxes: Vec<Syntax>,
}

impl Wiggly {
    fn rebuild(&mut self) {
        let mut all = syntaxes(&self.host.string("x_style"), &self.host.string("y_style"), &self.host.string("circle_style"));
        let (open, close) = (self.host.string("custom_open"), self.host.string("custom_close"));
        if !open.trim().is_empty() && !close.trim().is_empty() {
            all.push(Syntax { open: open.trim().to_owned(), close: close.trim().to_owned(), style: self.host.string("custom_style") });
        }
        self.syntaxes = all;
    }
}

impl Decorate for Wiggly {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if request.body.is_empty() || (request.own && !self.host.boolean("own")) {
            return None;
        }
        let (marks, replace) = plan(&request.body, &request.body_raw, &self.syntaxes, self.host.boolean("hide_delimiters"));
        Decoration { marks, replace, ..Decoration::default() }.into_answer()
    }
}

/// What `/wiggle` writes for a way of moving.
pub fn wrap(text: &str, way: &str) -> String {
    let (open, close) = match way {
        "up-down" => ("^~", "~^"),
        "circle" => (")~", "~("),
        _ => ("<~", "~>"),
    };
    format!("{open}{text}{close}")
}

/// The settings page: the original's line about the syntaxes over a style
/// per syntax, then your own pair.
fn draw_page() {
    let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
    let mut rows = vec![ui::row([ui::muted("You can make text wiggle with the following syntaxes.")])];
    rows.extend(ui::group("Syntaxes", [form(&["x_style", "y_style", "circle_style", "hide_delimiters", "own"])]));
    rows.extend(ui::group("Your own pair", [form(&["custom_open", "custom_close", "custom_style"])]));
    ui::set_slot("settings.page", ui::tree(rows));
}

impl Plugin for Wiggly {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not inside a 16 ms decoration.
        self.host.read_all();
        self.rebuild();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.rebuild();
            kit::redecorate();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, .. } = input
            && slot == "settings.page"
            && id == "#opened"
        {
            draw_page();
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let text = command.string("text").unwrap_or_default().trim().to_owned();
        if text.is_empty() {
            return Ok(Reply::failed("Write the words to make wiggly."));
        }
        let Some(room) = command.room.clone() else {
            return Ok(Reply::failed("Open a conversation first."));
        };
        let way = command.string("way").unwrap_or("left-right").to_owned();
        kit::post(method::COMPOSER_INSERT, json!({ "room": room, "text": wrap(&text, &way) }));
        Ok(Reply::None)
    }
}

yapfast_plugin!(Wiggly);
kit::export!(decorate: Wiggly);

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Syntax> {
        syntaxes("wiggle", "wiggle", "rainbow")
    }

    #[test]
    fn the_three_syntaxes() {
        let found = spans("a <~left right~> b ^~up~^ c )~round~( d", &all());
        let inner: Vec<&str> = found.iter().map(|f| f.inner.as_str()).collect();
        assert_eq!(inner, vec!["left right", "up", "round"]);
        assert_eq!(found[2].style, "rainbow");
        assert_eq!(found[0].whole, "<~left right~>");
        assert!(spans("<~~> and <~ never closed", &all()).is_empty());
        assert!(spans("<~x~>_", &all()).is_empty(), "a close followed by _ isn't one");
        assert_eq!(spans("<~a~>_b~>", &all())[0].inner, "a~>_b");
        assert!(spans("<~x~>", &syntaxes("off", "wiggle", "wiggle")).is_empty());
    }

    #[test]
    fn marks_name_the_words() {
        let mark = Mark::new;
        assert_eq!(marks("hi <~there~>", &all()), vec![mark("there", "wiggle")]);
        // The words appear outside the pair too: the whole span is marked.
        assert_eq!(marks("there <~there~>", &all()), vec![mark("<~there~>", "wiggle")]);
        // Markdown inside is split into its runs.
        assert_eq!(marks("<~so **very** wiggly~>", &all()), vec![mark("so", "wiggle"), mark("very", "wiggle"), mark("wiggly", "wiggle")]);
        assert_eq!(marks(")~yay~(", &all()), vec![mark("yay", "rainbow")]);
        let custom = vec![Syntax { open: "{{".into(), close: "}}".into(), style: "rainbow".into() }];
        assert_eq!(marks("{{gay}}", &custom), vec![mark("gay", "rainbow")]);
        let many: String = (0..40).map(|n| format!("<~w{n}~> ")).collect();
        assert_eq!(marks(&many, &all()).len(), 16);
    }

    #[test]
    fn a_pair_shows_as_its_words() {
        let (marks, swaps) = plan("hi <~there~> and )~x **y**~(", "", &all(), true);
        assert_eq!(marks, vec![Mark::new("there", "wiggle"), Mark::new("x", "rainbow"), Mark::new("y", "rainbow")]);
        assert_eq!(swaps, vec![TextSwap::new("<~there~>", "there"), TextSwap::new(")~x **y**~(", "x **y**")]);
        // Words said outside the pair too: the pair stays as typed, whole span marked.
        let (marks, swaps) = plan("there <~there~>", "", &all(), true);
        assert_eq!(marks, vec![Mark::new("<~there~>", "wiggle")]);
        assert!(swaps.is_empty());
        assert!(plan("<~a~>", "", &all(), false).1.is_empty());
    }

    #[test]
    fn a_pair_with_a_mention_loses_its_delimiters_from_the_raw_text() {
        let (marks, swaps) = plan("hi <~@Bob ok~>", "hi <~<@123> ok~>", &all(), true);
        assert!(!marks.is_empty());
        assert_eq!(swaps, vec![TextSwap::new("<~<@123> ok~>", "<@123> ok")]);
        let (_, swaps) = plan("<~:wave:~>", "<~<:wave:99>~>", &all(), true);
        assert_eq!(swaps, vec![TextSwap::new("<~<:wave:99>~>", "<:wave:99>")]);
    }

    #[test]
    fn a_pair_also_written_in_code_is_left_alone() {
        for text in ["<~hi~> and `<~hi~>`", "<~hi~>\n```\n<~hi~>\n```", "<~hi~> ``a <~hi~> b``", "<~hi~> ```<~hi~>"] {
            let (_, swaps) = plan(text, text, &all(), true);
            assert!(swaps.is_empty(), "{text}");
        }
        // A different pair outside code still goes; code alone is not a reason.
        let text = "<~yo~> and `<~hi~>`";
        assert_eq!(plan(text, text, &all(), true).1, vec![TextSwap::new("<~yo~>", "yo")]);
        assert_eq!(code_ranges("a `b` ``c`d``"), vec![(2, 5), (6, 13)]);
    }

    #[test]
    fn the_command_writes_the_syntax() {
        assert_eq!(wrap("hi", "left-right"), "<~hi~>");
        assert_eq!(wrap("hi", "up-down"), "^~hi~^");
        assert_eq!(wrap("hi", "circle"), ")~hi~(");
    }
}
