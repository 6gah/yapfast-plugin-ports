//! Better Formatting: wrap your draft (or its last line or word) in markdown.
//!
//! Re-implemented from the behaviour of BetterDiscord's BetterFormattingRedux;
//! no code of it is used. The composer's cursor and selection are not known to
//! a plugin, so the part formatted is the draft, its last line or its last word.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The settings page: captions over the manifest form, as the original groups them.
const SECTIONS: &[(&str, &[&str])] = &[("Toolbar buttons", &["first", "second", "third", "button_style"]), ("Active formats", &["superscript_format", "smallcaps_format", "fullwidth_format", "upsidedown_format", "varied_format", "leet_format", "thicc_format", "firstcaps_format", "uppercase_format", "lowercase_format"]), ("Wrapper options", &["superscript_wrapper", "smallcaps_wrapper", "fullwidth_wrapper", "upsidedown_wrapper", "varied_wrapper", "leet_wrapper", "thicc_wrapper", "firstcaps_wrapper", "uppercase_wrapper", "lowercase_wrapper"]), ("Formatting options", &["fullwidth_style", "reorder_upsidedown", "start_caps"]), ("Functional options", &["chain_formats", "target", "toggle"])];


#[derive(Default)]
struct Formatting {
    host: Host,
    room: String,
}

/// BetterFormattingRedux's own formats, in its order (its `customWrappers`):
/// a toolbar button wraps text in the wrapper, and sending converts it.
pub const CUSTOM: [&str; 10] =
    ["superscript", "smallcaps", "fullwidth", "upsidedown", "varied", "leet", "thicc", "firstcaps", "uppercase", "lowercase"];

/// A format's icon-style glyph and its name (the text style and the tooltip).
fn label(format: &str) -> (&'static str, &'static str) {
    match format {
        "bold" => ("B", "Bold"),
        "italic" => ("I", "Italic"),
        "underline" => ("U", "Underline"),
        "strike" => ("S", "Strikethrough"),
        "code" => ("</>", "Inline code"),
        "spoiler" => ("▒", "Spoiler"),
        "quote" => ("❝", "Quote"),
        "codeblock" => ("{ }", "Code block"),
        "superscript" => ("x²", "Superscript"),
        "smallcaps" => ("Sᴄ", "Smallcaps"),
        "fullwidth" => ("Ｆ", "Full width"),
        "upsidedown" => ("ʇ", "Upsidedown"),
        "varied" => ("VaR", "Varied caps"),
        "leet" => ("1337", "Leet (1337)"),
        "thicc" => ("乇", "Extra thicc"),
        "firstcaps" => ("Aa", "First caps"),
        "uppercase" => ("AB", "Uppercase"),
        "lowercase" => ("ab", "Lowercase"),
        _ => ("", ""),
    }
}

fn marks(format: &str) -> Option<(&'static str, &'static str)> {
    Some(match format {
        "bold" => ("**", "**"),
        "italic" => ("*", "*"),
        "underline" => ("__", "__"),
        "strike" => ("~~", "~~"),
        "code" => ("`", "`"),
        "spoiler" => ("||", "||"),
        "codeblock" => ("```\n", "\n```"),
        _ => return None,
    })
}

/// `part` with the format on, or off again when `toggle` and it is there.
pub fn format_part(part: &str, format: &str, toggle: bool) -> String {
    format_part_with(part, format, toggle, None)
}

/// [`format_part`], with `wrapper` as the marks of one of BetterFormattingRedux's own formats.
pub fn format_part_with(part: &str, format: &str, toggle: bool, wrapper: Option<&str>) -> String {
    if format == "quote" {
        let all = part.lines().all(|line| line.starts_with("> "));
        return if toggle && all && !part.is_empty() {
            part.lines().map(|line| line.trim_start_matches("> ")).collect::<Vec<_>>().join("\n")
        } else {
            part.lines().map(|line| format!("> {line}")).collect::<Vec<_>>().join("\n")
        };
    }
    let Some((open, close)) = marks(format).or_else(|| wrapper.filter(|w| !w.is_empty()).map(|w| (w, w))) else {
        return part.to_owned();
    };
    let wrapped = part.len() > open.len() + close.len() && part.starts_with(open) && part.ends_with(close);
    // `*` inside `**` is not italic's own mark.
    let ambiguous = format == "italic" && part.starts_with("**") && part.ends_with("**") && !part.starts_with("***");
    if toggle && wrapped && !ambiguous {
        return part[open.len()..part.len() - close.len()].to_owned();
    }
    format!("{open}{part}{close}")
}

/// The draft with its chosen part formatted; `None` for an empty one.
pub fn apply(draft: &str, format: &str, target: &str, toggle: bool) -> Option<String> {
    apply_with(draft, format, target, toggle, None)
}

/// [`apply`], with the wrapper of one of BetterFormattingRedux's own formats.
pub fn apply_with(draft: &str, format: &str, target: &str, toggle: bool, wrapper: Option<&str>) -> Option<String> {
    if draft.trim().is_empty() {
        return None;
    }
    let split = match target {
        "line" => draft.rfind('\n').map(|i| i + 1),
        "word" => draft.trim_end().rfind(char::is_whitespace).map(|i| i + draft[i..].chars().next().map_or(1, char::len_utf8)),
        _ => None,
    }
    .unwrap_or(0);
    let (head, part) = draft.split_at(split);
    let trailing = part.len() - part.trim_end().len();
    let (core, space) = part.split_at(part.len() - trailing);
    Some(format!("{head}{}{space}", format_part_with(core, format, toggle, wrapper)))
}

const REPLACE_LIST: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}";
const SMALL_CAPS_LIST: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`ᴀʙᴄᴅᴇꜰɢʜɪᴊᴋʟᴍɴᴏᴘǫʀꜱᴛᴜᴠᴡxʏᴢ{|}";
const SUPERSCRIPT_LIST: &str = " !\"#$%&'⁽⁾*⁺,⁻./⁰¹²³⁴⁵⁶⁷⁸⁹:;<⁼>?@ᴬᴮᶜᴰᴱᶠᴳᴴᴵᴶᴷᴸᴹᴺᴼᴾQᴿˢᵀᵁνᵂˣʸᶻ[\\]^_`ᵃᵇᶜᵈᵉᶠᵍʰᶦʲᵏˡᵐⁿᵒᵖᑫʳˢᵗᵘᵛʷˣʸᶻ{|}";
const UPSIDE_DOWN_LIST: &str = " ¡\"#$%℘,)(*+'-˙/0Ɩ↊Ɛ߈ϛ9ㄥ86:;>=<¿@∀ᗺƆᗡƎℲꓨHIՐꓘꓶWNOԀꝹꓤSꓕꓵΛMX⅄Z]\\[^‾,ɐqɔpǝɟᵷɥᴉɾʞꞁɯuodbɹsʇnʌʍxʎz}|{";
const FULLWIDTH_LIST: &str = "　！＂＃＄％＆＇（）＊＋，－．／０１２３４５６７８９：；＜＝＞？＠ＡＢＣＤＥＦＧＨＩＪＫＬＭＮＯＰＱＲＳＴＵＶＷＸＹＺ［＼］＾＿｀ａｂｃｄｅｆｇｈｉｊｋｌｍｎｏｐｑｒｓｔｕｖｗｘｙｚ｛｜｝";
const LEET_LIST: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@48CD3FG#IJK1MN0PQЯ57UVWXY2[\\]^_`48cd3fg#ijk1mn0pqЯ57uvwxy2{|}";
const THICC_LIST: &str = "　!\"#$%&'()*+,-./0123456789:;<=>?@卂乃匚刀乇下厶卄工丁长乚从ん口尸㔿尺丂丅凵リ山乂丫乙[\\]^_`卂乃匚刀乇下厶卄工丁长乚从ん口尸㔿尺丂丅凵リ山乂丫乙{|}";

/// How the formats convert on send: the settings of the original's Active
/// formats, Wrapper options, Formatting options and Format chaining.
#[derive(Clone, Debug)]
pub struct Convert {
    /// The enabled formats with their wrappers, in the original's order.
    pub wrappers: Vec<(&'static str, String)>,
    /// `ｔｈｉｓ` when true, `T H I S` when false.
    pub fullwidth_wide: bool,
    pub reorder_upsidedown: bool,
    pub start_caps: bool,
    /// Outer: inner wrappers convert first, then the outer one over them.
    pub chain_outer: bool,
}

fn mapped(list: &str, c: char) -> Option<char> {
    let index = REPLACE_LIST.chars().position(|r| r == c)?;
    list.chars().nth(index)
}

/// Which characters of `chars` the host wires to something after the send
/// hook, and a format must leave as written: `<...>` tokens (`<@id>`,
/// `<:name:id>`, `<t:..>`), a picked mention as typed (`@Name`, one word) and a
/// custom emoji as typed (`:name:`).
fn protected_mask(chars: &[char]) -> Vec<bool> {
    let mut mask = vec![false; chars.len()];
    let mut at = 0;
    while at < chars.len() {
        let end = match chars[at] {
            '<' => chars[at..]
                .iter()
                .position(|c| *c == '>')
                .filter(|close| !chars[at..at + close].iter().any(|c| c.is_whitespace()))
                .map(|close| at + close + 1),
            '@' if at == 0 || chars[at - 1].is_whitespace() => {
                let word = chars[at + 1..].iter().take_while(|c| !c.is_whitespace()).count();
                (word > 0).then_some(at + 1 + word)
            }
            ':' => {
                let name = chars[at + 1..].iter().take_while(|c| c.is_alphanumeric() || **c == '_').count();
                (name >= 2 && chars.get(at + 1 + name) == Some(&':') && chars[at + 1..at + 1 + name].iter().any(|c| !c.is_ascii_digit()))
                    .then_some(at + name + 2)
            }
            _ => None,
        };
        match end {
            Some(end) => {
                mask[at..end].iter_mut().for_each(|m| *m = true);
                at = end;
            }
            None => at += 1,
        }
    }
    mask
}

/// One format applied to `middle`, as the original's `doFormat` does it, except
/// that what the host wires after the send is left as written.
pub fn transform(format: &str, middle: &str, convert: &Convert) -> String {
    let chars: Vec<char> = middle.chars().collect();
    let keep = protected_mask(&chars);
    let table = match format {
        "superscript" => Some(SUPERSCRIPT_LIST),
        "smallcaps" => Some(SMALL_CAPS_LIST),
        "upsidedown" => Some(UPSIDE_DOWN_LIST),
        "leet" => Some(LEET_LIST),
        "thicc" => Some(THICC_LIST),
        "fullwidth" if convert.fullwidth_wide => Some(FULLWIDTH_LIST),
        _ => None,
    };
    // Each output character with whether it is a kept one.
    let mut out: Vec<(char, bool)> = Vec::new();
    let mut letter = 0usize;
    for (at, &c) in chars.iter().enumerate() {
        if keep[at] {
            out.push((c, true));
            continue;
        }
        letter += 1;
        let known = REPLACE_LIST.contains(c);
        if let Some(table) = table {
            out.push((mapped(table, c).unwrap_or(c), false));
            continue;
        }
        let mut put = |text: Vec<char>| out.extend(text.into_iter().map(|c| (c, false)));
        match format {
            "fullwidth" => {
                put(if known { c.to_uppercase().collect() } else { vec![c] });
                if known && at + 1 != chars.len() {
                    put(vec![' ']);
                }
            }
            "varied" => {
                let cased = c.to_lowercase().ne(c.to_uppercase());
                if !cased {
                    letter -= 1;
                }
                if !known {
                    put(vec![c]);
                } else if letter % 2 == usize::from(convert.start_caps) {
                    put(c.to_uppercase().collect());
                } else {
                    put(c.to_lowercase().collect());
                }
            }
            "firstcaps" if at == 0 || chars[at - 1] == ' ' => put(c.to_uppercase().collect()),
            "uppercase" => put(c.to_uppercase().collect()),
            "lowercase" => put(c.to_lowercase().collect()),
            _ => put(vec![c]),
        }
    }
    if format == "upsidedown" && convert.reorder_upsidedown {
        // The text runs back to front; a kept token stays whole and readable.
        let mut runs: Vec<Vec<(char, bool)>> = Vec::new();
        for item in out {
            match runs.last_mut() {
                Some(run) if run[0].1 == item.1 => run.push(item),
                _ => runs.push(vec![item]),
            }
        }
        out = runs
            .into_iter()
            .rev()
            .flat_map(|run| if run[0].1 { run } else { run.into_iter().rev().collect() })
            .collect();
    }
    out.into_iter().map(|(c, _)| c).collect()
}

/// A message with every enabled wrapper converted, as it is sent. Code, an
/// escaped wrapper (`\^^`) and `<...>` tokens (mentions, emoji) are left as written.
pub fn convert(text: &str, convert: &Convert) -> String {
    let mut out = String::new();
    let mut rest = text;
    'scan: while let Some(c) = rest.chars().next() {
        if c == '`' {
            let fence = if rest.starts_with("```") { "```" } else { "`" };
            if let Some(close) = rest[fence.len()..].find(fence) {
                let end = fence.len() + close + fence.len();
                out.push_str(&rest[..end]);
                rest = &rest[end..];
                continue;
            }
        }
        if c == '<'
            && let Some(close) = rest.find('>')
            && !rest[..close].contains(char::is_whitespace)
        {
            out.push_str(&rest[..=close]);
            rest = &rest[close + 1..];
            continue;
        }
        if c == '\\' {
            let next = rest[1..].chars().next().map_or(0, char::len_utf8);
            out.push_str(&rest[..1 + next]);
            rest = &rest[1 + next..];
            continue;
        }
        for (format, wrapper) in &convert.wrappers {
            if wrapper.is_empty() || !rest.starts_with(wrapper.as_str()) {
                continue;
            }
            let Some(close) = rest[wrapper.len()..].find(wrapper.as_str()) else { continue };
            let middle = &rest[wrapper.len()..wrapper.len() + close];
            if middle.is_empty() {
                continue;
            }
            let done = if convert.chain_outer {
                transform(format, &self::convert(middle, convert), convert)
            } else {
                self::convert(&transform(format, middle, convert), convert)
            };
            out.push_str(&done);
            rest = &rest[wrapper.len() + close + wrapper.len()..];
            continue 'scan;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

impl Formatting {
    fn draw(&self) {
        let cells: Vec<Value> = ["first", "second", "third"]
            .iter()
            .map(|key| self.host.string(key))
            .filter(|format| !label(format).0.is_empty())
            .map(|format| {
                let (glyph, name) = label(&format);
                let icon = match format.as_str() {
                    "bold" => "bold",
                    "italic" => "italic",
                    "strike" => "strikethrough",
                    "code" => "code",
                    _ => "",
                };
                let id = format!("fmt-{format}");
                let text_style = self.host.string("button_style") == "text";
                // Yapfast has icons for the four the original draws as icons; the rest keep their glyph.
                let button = if !text_style && !icon.is_empty() {
                    ui::icon_button(&id, icon, name)
                } else {
                    ui::button(&id, if text_style { name } else { glyph })
                };
                ui::tip(button, name)
            })
            .collect();
        if cells.is_empty() {
            ui::clear_slot("composer");
        } else {
            ui::set_slot("composer", ui::tree([ui::row(cells)]));
        }
    }

    fn run(&mut self, format: &str, room: &str) {
        let room = if room.is_empty() { self.room.clone() } else { room.to_owned() };
        let room = room.as_str();
        let answer = self.host.ask(method::COMPOSER_GET_DRAFT, json!({ "room": room }), &format!("{format}:{room}"));
        if let Some(answer) = answer {
            self.finish(format, room, answer);
        }
    }

    fn finish(&mut self, format: &str, room: &str, answer: HostReturn) {
        let HostReturn::Ok(Value::String(draft)) = answer else { return };
        let wrapper = CUSTOM.contains(&format).then(|| self.host.string(&format!("{format}_wrapper")));
        match apply_with(&draft, format, &self.host.string("target"), self.host.boolean("toggle"), wrapper.as_deref()) {
            Some(body) => kit::post(method::COMPOSER_SET_DRAFT, json!({ "room": room, "body": body })),
            None => ui::toast("Write something first"),
        }
    }
}

impl Formatting {
    fn convert_settings(&self) -> Convert {
        Convert {
            wrappers: CUSTOM
                .iter()
                .filter(|format| self.host.boolean(&format!("{format}_format")))
                .map(|format| (*format, self.host.string(&format!("{format}_wrapper"))))
                .collect(),
            fullwidth_wide: self.host.string("fullwidth_style") != "spaced",
            reorder_upsidedown: self.host.boolean("reorder_upsidedown"),
            start_caps: self.host.boolean("start_caps"),
            chain_outer: self.host.string("chain_formats") != "inner",
        }
    }
}

impl Plugin for Formatting {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        kit::form::show(Some("The composer takes three plugin buttons; each wraps your draft (or its last line or word) in its format. Every format also has a key binding in Settings > Keybinds."), SECTIONS);
        // Read now, in activate's 2 s, not one by one inside a 25 ms send hook.
        self.host.read_all();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw();
        }
        for (tag, answer) in answers.replies {
            if let Some((format, room)) = tag.split_once(':') {
                self.finish(format, room, answer);
            }
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        Ok(self.hook_send(&hook))
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { id, subject, .. } => {
                if let Some(format) = id.strip_prefix("fmt-") {
                    let room = if subject.is_empty() { self.room.clone() } else { subject };
                    self.run(format, &room);
                }
            }
            Input::Keybind { action } => {
                let room = self.room.clone();
                self.run(&action, &room);
            }
            _ => {}
        }
    }
}

impl Formatting {
    fn hook_send(&self, hook: &HookRequest) -> HookOutcome {
        let Some(draft) = hook.draft().filter(|_| matches!(hook.hook, HookKind::MessagePreSend)) else {
            return HookOutcome::unchanged();
        };
        let settings = self.convert_settings();
        if settings.wrappers.is_empty() {
            return HookOutcome::unchanged();
        }
        let body = convert(&draft.body, &settings);
        if body == draft.body {
            return HookOutcome::unchanged();
        }
        HookOutcome::changed_draft(Draft { body, ..draft.clone() })
    }
}

yapfast_plugin!(Formatting);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_toggle() {
        assert_eq!(apply("hello", "bold", "draft", true).as_deref(), Some("**hello**"));
        assert_eq!(apply("**hello**", "bold", "draft", true).as_deref(), Some("hello"));
        assert_eq!(apply("**hello**", "italic", "draft", true).as_deref(), Some("***hello***"));
        assert_eq!(apply("**hello**", "bold", "draft", false).as_deref(), Some("****hello****"));
        assert_eq!(apply("a\nb", "quote", "draft", true).as_deref(), Some("> a\n> b"));
        assert_eq!(apply("> a\n> b", "quote", "draft", true).as_deref(), Some("a\nb"));
        assert_eq!(apply("x", "codeblock", "draft", true).as_deref(), Some("```\nx\n```"));
        assert_eq!(apply("  ", "bold", "draft", true), None);
    }

    fn settings() -> Convert {
        Convert {
            wrappers: vec![("superscript", "^^".into()), ("smallcaps", "%%".into()), ("fullwidth", "##".into()), ("upsidedown", "&&".into()), ("varied", "==".into())],
            fullwidth_wide: true,
            reorder_upsidedown: true,
            start_caps: true,
            chain_outer: true,
        }
    }

    #[test]
    fn wrappers_convert_on_send() {
        let s = settings();
        assert_eq!(convert("say ^^hi^^ now", &s), "say ʰᶦ now");
        assert_eq!(convert("%%small%%", &s), "ꜱᴍᴀʟʟ");
        assert_eq!(convert("##ab##", &s), "ａｂ");
        assert_eq!(convert("&&ab&&", &s), "qɐ");
        assert_eq!(convert("==hello==", &s), "HeLlO");
        assert_eq!(convert("`^^code^^` and \\^^no^^", &s), "`^^code^^` and \\^^no^^");
        assert_eq!(convert("^^open", &s), "^^open");
        let spaced = Convert { fullwidth_wide: false, reorder_upsidedown: false, start_caps: false, ..settings() };
        assert_eq!(convert("##ab##", &spaced), "A B");
        assert_eq!(convert("&&ab&&", &spaced), "ɐq");
        assert_eq!(convert("==hello==", &spaced), "hElLo");
    }

    #[test]
    fn chaining_decides_which_wrapper_goes_first() {
        // Outer: the inner smallcaps first, then superscript over its result.
        assert_eq!(convert("^^a %%b%%^^", &settings()), "ᵃ ʙ");
        let inner = Convert { chain_outer: false, ..settings() };
        assert_eq!(convert("^^a %%b%%^^", &inner), "ᵃ ᵇ");
        let leet = Convert { wrappers: vec![("leet", "++".into()), ("firstcaps", "--".into()), ("uppercase", ">>".into())], ..settings() };
        assert_eq!(convert("++leet++ --two words-- >>up>>", &leet), "1337 Two Words UP");
    }

    #[test]
    fn custom_buttons_insert_the_wrapper() {
        assert_eq!(apply_with("hi", "superscript", "draft", true, Some("^^")).as_deref(), Some("^^hi^^"));
        assert_eq!(apply_with("^^hi^^", "superscript", "draft", true, Some("^^")).as_deref(), Some("hi"));
    }

    #[test]
    fn last_line_and_last_word() {
        assert_eq!(apply("one\ntwo three", "bold", "line", true).as_deref(), Some("one\n**two three**"));
        assert_eq!(apply("one two three ", "italic", "word", true).as_deref(), Some("one two *three* "));
        assert_eq!(apply("single", "bold", "word", true).as_deref(), Some("**single**"));
    }

    #[test]
    fn every_setting_has_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).iter().all(|key| key == "after_send"), "{:?}", kit::form::missing(MANIFEST, SECTIONS));
    }
}
