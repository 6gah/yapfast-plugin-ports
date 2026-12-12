//! Block Keywords: hides messages that say something you listed.
//!
//! Re-implemented from the behaviour of Equicord's BlockKeywords (GPL-3.0) and
//! BetterDiscord's ChatFilter; no code of either is used. A decoration answers
//! `hide` for the row, and the plugin's settings page carries the tester.

use kit::{Decorate, DecorateRequest, Decoration, Host, ui};
use regex_lite::{Regex, RegexBuilder};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The list split on commas, except commas inside `[...]` and `{...}`.
pub fn split(list: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth_square = 0;
    let mut depth_curly = 0;
    let mut escaped = false;
    for c in list.chars() {
        if escaped {
            current.push(c);
            escaped = false;
            continue;
        }
        match c {
            '\\' => {
                escaped = true;
                current.push(c);
            }
            '[' => {
                depth_square += 1;
                current.push(c);
            }
            ']' => {
                depth_square = (depth_square - 1).max(0);
                current.push(c);
            }
            '{' => {
                depth_curly += 1;
                current.push(c);
            }
            '}' => {
                depth_curly = (depth_curly - 1).max(0);
                current.push(c);
            }
            ',' if depth_square == 0 && depth_curly == 0 => {
                out.push(std::mem::take(&mut current));
            }
            _ => current.push(c),
        }
    }
    out.push(current);
    out.into_iter().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect()
}

/// One value compiled: a pattern as it is, or a word as a whole word
/// (`exact`, ChatFilter's Exact) or anywhere inside longer words.
pub fn compile(value: &str, regex: bool, case: bool, exact: bool) -> Result<Regex, String> {
    let source = if regex {
        value.to_owned()
    } else if exact {
        format!(r"\b{}\b", regex_lite::escape(value))
    } else {
        regex_lite::escape(value)
    };
    RegexBuilder::new(&source).case_insensitive(!case).build().map_err(|why| why.to_string())
}

#[derive(Default)]
struct Block {
    host: Host,
    /// The patterns that compiled, and the key they were compiled from.
    patterns: Vec<Regex>,
    key: Option<String>,
    probe: String,
}

impl Block {
    fn rebuild(&mut self) {
        let key = format!("{}|{}|{}|{}", self.host.string("words"), self.host.boolean("regex"), self.host.boolean("case"), self.host.boolean("exact"));
        if self.key.as_deref() == Some(key.as_str()) {
            return;
        }
        self.patterns = split(&self.host.string("words"))
            .iter()
            .filter_map(|word| compile(word, self.host.boolean("regex"), self.host.boolean("case"), self.host.boolean("exact")).ok())
            .collect();
        self.key = Some(key);
    }

    /// The settings in the original's order, with its Regex Helper card
    /// between Use Regex and Case Sensitive while Use Regex is on.
    fn page(&self) {
        let regex = self.host.boolean("regex");
        let case = self.host.boolean("case");
        let mut rows = vec![ui::row([ui::settings_form(&["words", "regex"])])];
        if regex {
            rows.push(ui::row([ui::heading("Regex Helper")]));
            rows.push(ui::row([ui::input("probe", "Input to test...", &self.probe)]));
            let words = split(&self.host.string("words"));
            if words.is_empty() {
                rows.push(ui::row([ui::code("No patterns configured"), ui::at_end(ui::badge("Warning", "warning"))]));
            }
            for word in words {
                let (state, tone) = match compile(&word, regex, case, self.host.boolean("exact")) {
                    Ok(re) if re.is_match(&self.probe) => ("Matches".to_owned(), "success"),
                    Ok(_) => ("No match".to_owned(), "muted"),
                    Err(why) => (ui::clip(&why, 60), "danger"),
                };
                rows.push(ui::row([ui::code(&word), ui::at_end(ui::badge(&state, tone))]));
            }
        }
        rows.push(ui::row([ui::settings_form(&["case", "exact", "own"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Decorate for Block {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if request.own && !self.host.boolean("own") {
            return None;
        }
        self.rebuild();
        if request.body.is_empty() || !self.patterns.iter().any(|re| re.is_match(&request.body)) {
            return None;
        }
        Decoration { hide: true, ..Decoration::default() }.into_answer()
    }
}

impl Plugin for Block {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.page();
            kit::redecorate();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, value, .. } = input
            && slot == "settings.page"
            && id == "probe"
        {
            self.probe = value;
            self.page();
        }
    }
}

yapfast_plugin!(Block);
kit::export!(decorate: Block);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_and_matching() {
        assert_eq!(split("spam, [a,b]c, x{1,2}, ,eggs"), vec!["spam", "[a,b]c", "x{1,2}", "eggs"]);
        assert!(compile("cat", false, false, true).unwrap().is_match("A Cat sat"));
        assert!(!compile("cat", false, false, true).unwrap().is_match("concatenate"));
        assert!(compile("cat", false, false, false).unwrap().is_match("concatenate"), "not exact: inside words too");
        assert!(!compile("cat", false, true, true).unwrap().is_match("A Cat sat"));
        assert!(compile("c.t", true, false, true).unwrap().is_match("concatenate"));
        assert!(compile("(", true, false, true).is_err());
    }
}
