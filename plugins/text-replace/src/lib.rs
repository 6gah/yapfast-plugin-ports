//! Text Replace: find-and-replace rules on what the person sends.
//!
//! Re-implemented from the behaviour of Vencord's TextReplace (GPL-3.0); no code
//! of it is used. Rules are a list setting, applied top to bottom on the draft
//! in `message_pre_send` (and `message_pre_edit` when edits are on), with code
//! and links cut out first so they go as written.

use kit::{Host, field, flag, ui};
use regex_lite::{Regex, RegexBuilder};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct TextReplace {
    host: Host,
    /// What the page's Test rules field holds.
    test: String,
}

/// One rule, as the list setting holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    /// Vencord's optional name for the rule.
    pub name: String,
    pub find: String,
    pub replace: String,
    pub regex: bool,
    pub case: bool,
    pub word: bool,
    pub only_if: String,
    pub on: bool,
}

/// How a message is cut before the rules run.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub skip_code: bool,
    pub skip_links: bool,
}

impl Rule {
    fn pattern(&self) -> Option<Regex> {
        if self.find.is_empty() {
            return None;
        }
        let mut source = if self.regex {
            self.find.clone()
        } else {
            regex_lite::escape(&self.find)
        };
        if self.word {
            source = format!(r"\b(?:{source})\b");
        }
        RegexBuilder::new(&source).case_insensitive(!self.case).build().ok()
    }

    fn applies_to(&self, whole: &str) -> bool {
        if self.only_if.is_empty() {
            return true;
        }
        if self.case {
            whole.contains(&self.only_if)
        } else {
            whole.to_lowercase().contains(&self.only_if.to_lowercase())
        }
    }
}

/// The length of a mention, channel, emoji or timestamp token at the start of
/// `text`: Discord's raw `<@id>` `<#id>` `<:name:id>` `<t:..>`, a typed
/// `@Name` word, or a typed `:emoji:`. The host wires the typed ones to the raw
/// ones after the hook, so a rule must not change them.
/// `bare`: which typed words are left alone: `@word` and `:word:` unless the rule being applied itself
/// looks for an `@` / a `:` (a rule on "@everyone" must still apply); raw `<@id>` tokens always stay.
#[derive(Clone, Copy, Default)]
struct Loose {
    at: bool,
    colon: bool,
}

fn token(text: &str, loose: Loose) -> Option<usize> {
    let bytes = text.as_bytes();
    match bytes.first()? {
        b'<' => {
            let end = text.find('>')?;
            let inner = &text[1..end];
            let raw = inner.starts_with('@') || inner.starts_with('#') || inner.starts_with(':') || inner.starts_with("a:") || inner.starts_with("t:");
            (raw && !inner.contains(char::is_whitespace)).then_some(end + 1)
        }
        b'@' if !loose.at => {
            let end = text.find(char::is_whitespace).unwrap_or(text.len());
            (end > 1).then_some(end)
        }
        b':' if !loose.colon => {
            let end = 1 + text[1..].find(':')?;
            let name = &text[1..end];
            let fits = name.len() >= 2 && name.chars().all(|c| c.is_alphanumeric() || c == '_') && name.chars().any(char::is_alphabetic);
            fits.then_some(end + 1)
        }
        _ => None,
    }
}

/// The parts of a message the rules may touch, and the parts they may not.
fn pieces(text: &str, options: Options, loose: Loose) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let fence = options.skip_code.then(|| rest.find("```")).flatten();
        let tick = options.skip_code.then(|| rest.find('`')).flatten();
        let link = options
            .skip_links
            .then(|| {
                ["https://", "http://"]
                    .iter()
                    .filter_map(|scheme| rest.find(scheme))
                    .min()
            })
            .flatten();
        let tag = rest.char_indices().find_map(|(at, c)| matches!(c, '<' | '@' | ':').then(|| token(&rest[at..], loose).map(|len| (at, len))).flatten());
        let next = [fence, tick, link, tag.map(|(at, _)| at)].into_iter().flatten().min();
        let Some(at) = next else {
            out.push((true, rest));
            break;
        };
        if at > 0 {
            out.push((true, &rest[..at]));
        }
        let from = &rest[at..];
        let length = if Some(at) != fence && Some(at) != tick && Some(at) != link && tag.is_some_and(|(t, _)| t == at) {
            tag.map_or(1, |(_, len)| len)
        } else if Some(at) == fence {
            from[3..].find("```").map_or(from.len(), |end| end + 6)
        } else if Some(at) == tick {
            from[1..].find('`').map_or(from.len(), |end| end + 2)
        } else {
            from.find(char::is_whitespace).unwrap_or(from.len())
        };
        out.push((false, &from[..length]));
        rest = &from[length..];
    }
    out
}

/// What the rules make of `text`.
pub fn apply(text: &str, rules: &[Rule], options: Options) -> String {
    let mut current = text.to_owned();
    for rule in rules.iter().filter(|rule| rule.on) {
        if !rule.applies_to(&current) {
            continue;
        }
        let Some(pattern) = rule.pattern() else {
            continue;
        };
        let mut next = String::with_capacity(current.len());
        let loose = Loose { at: rule.find.contains('@'), colon: rule.find.contains(':') };
        for (open, piece) in pieces(&current, options, loose) {
            if open {
                next.push_str(&pattern.replace_all(piece, rule.replace.as_str()));
            } else {
                next.push_str(piece);
            }
        }
        current = next;
    }
    current
}

impl TextReplace {
    fn rules(&self) -> Vec<Rule> {
        self.host
            .rows("rules")
            .iter()
            .map(|row| Rule {
                name: field(row, "name"),
                find: field(row, "find"),
                replace: field(row, "replace"),
                regex: flag(row, "regex", false),
                case: flag(row, "case", false),
                word: flag(row, "word", false),
                only_if: field(row, "only_if"),
                on: flag(row, "on", true),
            })
            .collect()
    }

    fn options(&self) -> Options {
        Options {
            skip_code: self.host.boolean("skip_code"),
            skip_links: self.host.boolean("skip_links"),
        }
    }
}

/// The rules as Equicord's Export JSON writes them: `stringRules` and
/// `regexRules`, each rule's `name`, `find`, `replace` and `onlyIfIncludes`,
/// with this port's own switches beside them.
pub fn export(rules: &[Rule]) -> String {
    let one = |rule: &Rule| json!({ "name": rule.name, "find": rule.find, "replace": rule.replace, "onlyIfIncludes": rule.only_if,
        "matchCase": rule.case, "wholeWords": rule.word, "enabled": rule.on });
    let plain: Vec<Value> = rules.iter().filter(|rule| !rule.regex).map(one).collect();
    let regex: Vec<Value> = rules.iter().filter(|rule| rule.regex).map(one).collect();
    yapfast_pdk::json::to_string_pretty(&json!({ "stringRules": plain, "regexRules": regex })).unwrap_or_default()
}

impl TextReplace {
    /// The page: the manifest's form, Vencord's Test Rules, and Equicord's Export.
    fn page(&self) {
        let mut rows = vec![ui::row([ui::settings_form(&[])])];
        let result = if self.test.is_empty() { String::new() } else { apply(&self.test, &self.rules(), self.options()) };
        let mut test = vec![ui::row([ui::input("test", "Type a message to test rules on", &self.test)])];
        if !result.is_empty() {
            test.push(ui::row([ui::muted("Result")]));
            test.push(ui::row([ui::text(&result)]));
        }
        rows.extend(ui::group("Test rules", test));
        // Export only: an import would write the Rules list whole, which a
        // plugin can't (settings.set refuses a list).
        rows.push(ui::row([ui::setting(
            "Export JSON",
            "Export your rules as a JSON file, in Equicord's TextReplace format.",
            ui::small(ui::secondary("export", "Export JSON")),
        )]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for TextReplace {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A send must find the rules in this instance's fields.
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.page();
        }
        for (tag, answer) in answers.replies {
            if tag == "save" {
                match answer {
                    HostReturn::Ok(saved) if saved["saved"] == true => ui::toast("Exported your rules"),
                    HostReturn::Ok(_) => {}
                    _ => ui::toast("Couldn't save the file"),
                }
            }
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, value, .. } = input else { return };
        if slot != "settings.page" {
            return;
        }
        match id.as_str() {
            "#opened" => self.page(),
            "test" => {
                self.test = value;
                self.page();
            }
            "export" => {
                let text = export(&self.rules());
                if let Some(HostReturn::Ok(saved)) = self.host.ask(method::FILES_SAVE, json!({ "name": "textreplace-rules.json", "text": text }), "save")
                    && saved["saved"] == true
                {
                    ui::toast("Exported your rules");
                }
            }
            _ => {}
        }
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let wanted = match hook.hook {
            HookKind::MessagePreSend => true,
            HookKind::MessagePreEdit => self.host.boolean("edits"),
            _ => false,
        };
        let Some(draft) = hook.draft().filter(|_| wanted) else {
            return Ok(HookOutcome::unchanged());
        };
        if self.host.boolean("skip_dms") && kit::text::is_dm(&draft.room) {
            return Ok(HookOutcome::unchanged());
        }
        let replaced = apply(&draft.body, &self.rules(), self.options());
        if replaced == draft.body {
            return Ok(HookOutcome::unchanged());
        }
        Ok(HookOutcome::changed_draft(Draft {
            body: replaced,
            ..draft.clone()
        }))
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let text = command.required_string("text")?;
        let replaced = apply(text, &self.rules(), self.options());
        Ok(Reply::notice(if replaced == text {
            format!("No rule changes that: {text}")
        } else {
            format!("Would send: {replaced}")
        }))
    }
}

yapfast_plugin!(TextReplace);

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(find: &str, replace: &str) -> Rule {
        Rule {
            find: find.into(),
            replace: replace.into(),
            on: true,
            ..Rule::default()
        }
    }

    const ALL: Options = Options {
        skip_code: true,
        skip_links: true,
    };

    #[test]
    fn plain_rules_ignore_case_unless_asked() {
        assert_eq!(apply("I said Teh thing", &[rule("teh", "the")], ALL), "I said the thing");
        let exact = Rule { case: true, ..rule("teh", "the") };
        assert_eq!(apply("Teh teh", &[exact], ALL), "Teh the");
    }

    #[test]
    fn whole_words_regex_and_only_if() {
        let word = Rule { word: true, ..rule("cat", "dog") };
        assert_eq!(apply("cat category", &[word], ALL), "dog category");
        let regex = Rule { regex: true, ..rule(r"(\d+)c", "${1}°C") };
        assert_eq!(apply("it is 20c", &[regex], ALL), "it is 20°C");
        let only = Rule { only_if: "!shout".into(), ..rule("!shout", "📢") };
        assert_eq!(apply("hi", &[only.clone()], ALL), "hi");
        assert_eq!(apply("hi !shout", &[only], ALL), "hi 📢");
    }

    #[test]
    fn a_rule_that_looks_for_an_at_still_applies() {
        let r = [rule("@everyone", "@here")];
        assert_eq!(apply("hi @everyone", &r, ALL), "hi @here");
        assert_eq!(apply("hi <@123> @Marcus", &[rule("a", "4")], ALL), "hi <@123> @Marcus");
        assert_eq!(apply("hi @everyone", &[rule("every", "x")], ALL), "hi @everyone");
    }

    #[test]
    fn code_and_links_go_as_written() {
        let r = [rule("a", "4")];
        assert_eq!(apply("a `a` a", &r, ALL), "4 `a` 4");
        assert_eq!(apply("a ```\na\n``` a", &r, ALL), "4 ```\na\n``` 4");
        assert_eq!(apply("a https://a.example/a a", &r, ALL), "4 https://a.example/a 4");
        let off = Options { skip_code: false, skip_links: false };
        assert_eq!(apply("`a`", &r, off), "`4`");
    }

    #[test]
    fn export_is_equicords_two_lists() {
        let regex = Rule { regex: true, name: "temp".into(), ..rule(r"(\d+)c", "$1°C") };
        let text = export(&[rule("brb", "be right back"), regex]);
        let value: Value = yapfast_pdk::json::from_str(&text).unwrap();
        assert_eq!(value["stringRules"][0]["find"], "brb");
        assert_eq!(value["regexRules"][0]["name"], "temp");
        assert_eq!(value["regexRules"][0]["onlyIfIncludes"], "");
    }

    #[test]
    fn rules_chain_and_off_rules_are_skipped() {
        let off = Rule { on: false, ..rule("b", "c") };
        assert_eq!(apply("a", &[rule("a", "b"), rule("b", "c")], ALL), "c");
        assert_eq!(apply("a", &[rule("a", "b"), off], ALL), "b");
        assert_eq!(apply("a", &[rule("", "x"), Rule { regex: true, ..rule("(", "x") }], ALL), "a");
    }
}
