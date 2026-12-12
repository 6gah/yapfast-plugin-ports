//! Split Large Messages: a draft over the limit goes as several messages.
//!
//! Re-implemented from the behaviour of Equicord's SplitLargeMessages (GPL-3.0)
//! and BetterDiscord's SplitLargeMessages; no code of either is used. The hook
//! sends the first part in place of the draft and keeps the rest; a timer sends
//! one more each time it goes off, paced by the setting.

use std::collections::VecDeque;

use kit::Host;
use yapfast_pdk::json::json;
use yapfast_pdk::wire::base64;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The settings page: captions over the manifest form, as the original groups them.
const SECTIONS: &[(&str, &[&str])] = &[("Splitting", &["limit", "split_at", "leave_gaps", "fences", "numbered"]), ("Sending", &["delay", "most", "over_most", "txt_after"])];


#[derive(Default)]
struct Split {
    host: Host,
    queue: VecDeque<(String, String)>,
}

/// How a draft is cut.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub limit: usize,
    pub lines: bool,
    pub words: bool,
    pub fences: bool,
    pub numbered: bool,
    /// BetterDiscord's Leave gaps: a part that starts or ends on an empty
    /// line keeps it, held open with `** **`.
    pub gaps: bool,
}

/// Where to cut `text` so the first piece has at most `room` characters.
fn cut_at(text: &str, room: usize, rules: Rules) -> usize {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    if chars.len() <= room {
        return text.len();
    }
    let hard = chars[room].0;
    let window = &text[..hard];
    if rules.lines {
        if let Some(at) = window.rfind('\n').filter(|at| *at > hard / 3) {
            return at + 1;
        }
    }
    if rules.lines || rules.words {
        if let Some(at) = window.rfind(char::is_whitespace).filter(|at| *at > hard / 3) {
            return at + 1;
        }
    }
    hard
}

/// The parts `text` is sent as, each at most `rules.limit` characters.
pub fn split(text: &str, rules: Rules) -> Vec<String> {
    if text.chars().count() <= rules.limit {
        return vec![text.to_owned()];
    }
    // Room for a numbering suffix and a fence opened and closed.
    let reserve = if rules.numbered { 10 } else { 0 } + if rules.fences { 24 } else { 0 } + if rules.gaps { 12 } else { 0 };
    let room = rules.limit.saturating_sub(reserve).max(1);
    let mut parts = Vec::new();
    let mut rest = text;
    let mut open_fence: Option<String> = None;
    while !rest.is_empty() {
        let at = cut_at(rest, room, rules);
        let (piece, after) = rest.split_at(at);
        let mut part = String::new();
        if let Some(fence) = &open_fence {
            part.push_str(fence);
            part.push('\n');
        }
        if rules.gaps && rules.lines && piece.starts_with('\n') {
            part.push_str("** **");
        }
        part.push_str(piece.trim_end_matches('\n'));
        if rules.gaps && rules.lines && piece.ends_with("\n\n") && !after.is_empty() {
            part.push_str("\n** **");
        }
        if rules.fences {
            // Which fence is still open at the end of this piece.
            let mut fence = open_fence.clone();
            for line in piece.lines() {
                let line = line.trim_start();
                if let Some(language) = line.strip_prefix("```") {
                    fence = match fence {
                        Some(_) => None,
                        None => Some(format!("```{}", language.trim())),
                    };
                }
            }
            if fence.is_some() && !after.is_empty() {
                part.push_str("\n```");
            }
            open_fence = fence;
        }
        parts.push(part);
        rest = after;
    }
    if rules.numbered {
        let total = parts.len();
        for (index, part) in parts.iter_mut().enumerate() {
            // A cut between words leaves the space on this part: one space before the number.
            part.truncate(part.trim_end_matches(' ').len());
            part.push_str(&format!(" ({}/{total})", index + 1));
        }
    }
    parts
}

impl Split {
    fn rules(&self) -> Rules {
        let at = self.host.string("split_at");
        Rules {
            limit: self.host.integer("limit").clamp(100, 4000) as usize,
            lines: at == "lines",
            words: at == "words",
            fences: self.host.boolean("fences"),
            numbered: self.host.boolean("numbered"),
            gaps: self.host.boolean("leave_gaps"),
        }
    }

    fn send_next(&mut self) {
        if let Some((room, body)) = self.queue.pop_front() {
            kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": body }));
        }
        if !self.queue.is_empty() {
            self.schedule();
        }
    }

    fn schedule(&self) {
        // Equicord's slider: half seconds from 0.5 to 10 (an older saved whole number up to 30 still counts).
        let seconds = self.host.number("delay").clamp(0.5, 30.0);
        kit::post(method::TIMERS_AFTER, json!({ "interval_ms": (seconds * 1000.0).round() as u64, "tag": "next-part" }));
    }
}

impl Plugin for Split {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        kit::form::show(None, SECTIONS);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "next-part" && !self.queue.is_empty() {
            self.send_next();
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(draft) = hook.draft().filter(|_| hook.hook == HookKind::MessagePreSend) else {
            return Ok(HookOutcome::unchanged());
        };
        let txt_after = self.host.integer("txt_after").max(0) as usize;
        if txt_after > 0 && draft.body.chars().count() > txt_after {
            // BetterDiscord's attachment limit: the whole text as a .txt file instead.
            kit::post(method::MESSAGES_SEND, json!({ "room": draft.room, "body": "",
                "attachments": [{ "name": "message.txt", "bytes_base64": base64::encode(draft.body.as_bytes()) }] }));
            return Ok(HookOutcome::block("Sent as a .txt file"));
        }
        // A leading `@silent` (Silent Message Toggle, or typed) is Yapfast's no-notification flag for ONE message:
        // every part needs it, or the later parts ping.
        let trimmed = draft.body.trim_start();
        let silent = trimmed.strip_prefix("@silent").filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace));
        let mut rules = self.rules();
        let text = match silent {
            Some(rest) => {
                rules.limit = rules.limit.saturating_sub("@silent ".len()).max(1);
                rest.trim_start()
            }
            None => draft.body.as_str(),
        };
        let mut parts = split(text, rules);
        if silent.is_some() {
            for part in &mut parts {
                *part = format!("@silent {part}");
            }
        }
        let most = self.host.integer("most").max(0) as usize;
        if parts.len() < 2 {
            return Ok(HookOutcome::unchanged());
        }
        if most > 0 && parts.len() > most {
            if self.host.string("over_most") != "drop" {
                return Ok(HookOutcome::unchanged());
            }
            parts.truncate(most);
        }
        let mut parts = parts.into_iter();
        let first = parts.next().unwrap_or_default();
        let was_empty = self.queue.is_empty();
        self.queue.extend(parts.map(|part| (draft.room.clone(), part)));
        if was_empty {
            self.schedule();
        }
        Ok(HookOutcome::changed_draft(Draft { body: first, ..draft.clone() }))
    }
}

yapfast_plugin!(Split);

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: Rules = Rules { limit: 100, lines: true, words: true, fences: true, numbered: false, gaps: false };

    #[test]
    fn short_text_is_one_part() {
        assert_eq!(split("hi", RULES), vec!["hi"]);
    }

    #[test]
    fn every_part_fits_and_nothing_is_lost() {
        let text = (0..60).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");
        let parts = split(&text, RULES);
        assert!(parts.len() > 3);
        assert!(parts.iter().all(|part| part.chars().count() <= 100), "{parts:?}");
        assert_eq!(parts.join("\n"), text);
    }

    #[test]
    fn a_code_block_is_fenced_in_each_part() {
        let code = (0..30).map(|n| format!("let x{n} = {n};")).collect::<Vec<_>>().join("\n");
        let text = format!("look:\n```rust\n{code}\n```\ndone");
        let parts = split(&text, RULES);
        assert!(parts.len() >= 2);
        for part in &parts[1..parts.len() - 1] {
            assert!(part.starts_with("```rust\n"), "{part}");
        }
        assert!(parts[0].ends_with("\n```"), "{}", parts[0]);
        assert!(parts.iter().all(|part| part.chars().count() <= 100));
    }

    #[test]
    fn gaps_are_kept_open() {
        let rules = Rules { gaps: true, limit: 42, fences: false, ..RULES };
        let text = format!("{}\n\n{}", "a".repeat(20), "b".repeat(30));
        let parts = split(&text, rules);
        assert_eq!(parts[0], format!("{}\n** **", "a".repeat(20)));
        assert_eq!(parts[1], "b".repeat(30));
    }

    #[test]
    fn numbering() {
        let rules = Rules { numbered: true, ..RULES };
        let parts = split(&"word ".repeat(60), rules);
        assert!(parts[0].ends_with(&format!("(1/{})", parts.len())));
    }

    #[test]
    fn every_setting_has_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).iter().all(|key| key == "after_send"), "{:?}", kit::form::missing(MANIFEST, SECTIONS));
    }
}
