//! Unindent: the indentation every line of a fenced code block shares is taken
//! off before the message is sent.
//!
//! Re-implemented from the behaviour of Vencord's Unindent (GPL-3.0); no code
//! of it is used. Inline code (a block on one line) is left alone.

use kit::Host;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Unindent {
    host: Host,
}

/// The lines of one block's body without their shared leading spaces.
pub fn unindent(body: &str, tabs: bool) -> String {
    let body = if tabs { body.replace('\t', "    ") } else { body.to_owned() };
    let shared = body
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0);
    if shared == 0 {
        return body;
    }
    body.split('\n')
        .map(|line| if line.len() >= shared && line[..shared].bytes().all(|b| b == b' ') { &line[shared..] } else { line.trim_start_matches(' ') })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `text` with every multi-line fenced block unindented; `None` if none changed.
pub fn apply(text: &str, tabs: bool, trim_blank: bool) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find("```") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 3..];
        let Some(close) = after.find("```") else {
            out.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let inner = &after[..close];
        match inner.split_once('\n') {
            Some((language, body)) => {
                let (body, tail) = match body.rsplit_once('\n') {
                    Some((head, last)) if last.trim().is_empty() => (head, "\n"),
                    _ => (body, ""),
                };
                let mut fixed = unindent(body, tabs);
                if trim_blank {
                    fixed = fixed.trim_matches(|c| c == '\n' || c == '\r').to_owned();
                }
                out.push_str("```");
                out.push_str(language);
                out.push('\n');
                out.push_str(&fixed);
                out.push_str(tail);
            }
            None => {
                out.push_str("```");
                out.push_str(inner);
            }
        }
        out.push_str("```");
        rest = &after[close + 3..];
    }
    out.push_str(rest);
    (out != text).then_some(out)
}

impl Plugin for Unindent {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A hook has 25 ms: the settings it reads are read now.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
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
        match apply(&draft.body, self.host.boolean("tabs"), self.host.boolean("trim_blank")) {
            Some(body) => Ok(HookOutcome::changed_draft(Draft { body, ..draft.clone() })),
            None => Ok(HookOutcome::unchanged()),
        }
    }
}

yapfast_plugin!(Unindent);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_lose_their_shared_indent_and_inline_code_is_left() {
        let text = "hi\n```rs\n    fn a() {\n        1\n    }\n```\nand `  x` ```  y```";
        assert_eq!(apply(text, true, false).as_deref(), Some("hi\n```rs\nfn a() {\n    1\n}\n```\nand `  x` ```  y```"));
        assert_eq!(apply("```\nfine\n```", true, false), None);
        assert_eq!(apply("```\n\tone\n\t\ttwo\n```", true, false).as_deref(), Some("```\none\n    two\n```"));
        assert_eq!(apply("```\n\n  a\n\n```", true, true).as_deref(), Some("```\na\n```"));
    }
}
