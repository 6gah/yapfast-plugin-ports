//! Clean Channel Name: emoji and decoration out of the names the sidebar shows.
//!
//! Re-implemented from the behaviour of Equicord's CleanChannelName (GPL-3.0-or-later, AutumnVN); no code of it is
//! used. The original replaces Discord's channel name with a cleaned one everywhere; Yapfast lets a plugin show another
//! name for a row in the channel list (`ui.mark_row` `name`, host-r19), and a category's by its id, so the room keeps
//! its real name in its header, mentions and the switcher.

use std::collections::HashSet;

use kit::rows::{self, RowMark};
use kit::scope::{self, Labels as ScopeLabels};
use kit::{Host, form, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SECTIONS: &[(&str, &[&str])] = &[("What to clean", &["emoji", "bars", "small_caps", "categories", "direct"])];

/// What the settings clean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub emoji: bool,
    pub bars: bool,
    pub small_caps: bool,
}

const SMALL_CAPS: &str = "ᴀʙᴄᴅᴇꜰɢʜɪᴊᴋʟᴍɴᴏᴘǫʀꜱᴛᴜᴠᴡxʏᴢ";

/// A letter or digit written in a fancy style, as plain ASCII (what NFKC does to them), else `None`.
fn plain(c: char) -> Option<char> {
    let n = c as u32;
    if let Some(at) = SMALL_CAPS.chars().position(|small| small == c) {
        return Some((b'a' + at as u8) as char);
    }
    match n {
        0xFF01..=0xFF5E => char::from_u32(n - 0xFF01 + 0x21),
        // Mathematical alphanumerics: 13 styles of 26 capitals then 26 small letters.
        0x1D400..=0x1D6A3 => {
            let at = (n - 0x1D400) % 52;
            Some(if at < 26 { (b'A' + at as u8) as char } else { (b'a' + (at - 26) as u8) as char })
        }
        0x1D7CE..=0x1D7FF => Some((b'0' + ((n - 0x1D7CE) % 10) as u8) as char),
        0x24B6..=0x24CF => Some((b'A' + (n - 0x24B6) as u8) as char),
        0x24D0..=0x24E9 => Some((b'a' + (n - 0x24D0) as u8) as char),
        _ => None,
    }
}

/// Emoji and pictures (an approximation of Unicode's Extended_Pictographic).
fn pictographic(c: char) -> bool {
    matches!(c as u32,
        0xA9 | 0xAE | 0x203C | 0x2049 | 0x2122 | 0x2139 | 0x2194..=0x21AA | 0x231A..=0x23FF | 0x24C2 | 0x25A0..=0x27BF
        | 0x2900..=0x2BFF | 0x3030 | 0x303D | 0x3297 | 0x3299 | 0x1F000..=0x1FAFF)
}

fn ascii_printable(c: char) -> bool {
    (' '..='~').contains(&c)
}

/// The name with its decoration taken off, or the name itself when nothing would be left of it.
pub fn clean(name: &str, voice: bool, rules: &Rules) -> String {
    let separator = if voice { ' ' } else { '-' };
    let mut chars: Vec<char> = name.chars().map(|c| if rules.small_caps { plain(c).unwrap_or(c) } else { c }).collect();
    if rules.emoji {
        // An emoji, and the one mark (a variation selector, a joiner) either side of it.
        let mut kept = Vec::with_capacity(chars.len());
        let mut at = 0;
        while at < chars.len() {
            let (c, previous) = (chars[at], kept.last().copied());
            if pictographic(c) {
                if previous.is_some_and(|p: char| !ascii_printable(p) && !p.is_alphanumeric()) {
                    kept.pop();
                }
                at += 1;
                if chars.get(at).is_some_and(|n| !ascii_printable(*n) && !n.is_alphanumeric() && !pictographic(*n)) {
                    at += 1;
                }
                continue;
            }
            kept.push(c);
            at += 1;
        }
        chars = kept;
    }
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let mark = rules.bars && (c == '|' || (!c.is_alphabetic() && !ascii_printable(c) && !c.is_alphanumeric()));
        if mark {
            if out.ends_with('-') {
                out.pop();
            }
            out.push(separator);
            if chars.get(at + 1) == Some(&'-') {
                at += 1;
            }
        } else {
            out.push(c);
        }
        at += 1;
    }
    let mut collapsed = String::new();
    for c in out.chars() {
        if c == '-' && collapsed.ends_with('-') {
            continue;
        }
        collapsed.push(c);
    }
    let cleaned = collapsed.trim_matches('-').trim();
    if cleaned.is_empty() { name.to_owned() } else { cleaned.to_owned() }
}

struct Clean {
    host: Host,
    scope: scope::Picker,
    /// The rows renamed now (a room id or a category id).
    marked: HashSet<String>,
}

impl Default for Clean {
    fn default() -> Self {
        Clean {
            host: Host::default(),
            scope: scope::Picker::default().labels(ScopeLabels {
                mode: "Where names are cleaned".into(),
                except: "Everywhere except these".into(),
                only: "Only in these".into(),
                ..ScopeLabels::default()
            }),
            marked: HashSet::new(),
        }
    }
}

impl Clean {
    fn rules(&self) -> Rules {
        Rules { emoji: self.host.boolean("emoji"), bars: self.host.boolean("bars"), small_caps: self.host.boolean("small_caps") }
    }

    fn page(&self) {
        let mut rows = form::sections(SECTIONS);
        rows.extend(self.scope.rows("A channel on the second list keeps its name as it is. Right-click a channel and choose Keep original name to add it."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// Renames every channel and category of the sidebar whose cleaned name differs, and puts back the rest.
    fn apply(&mut self) {
        let HostReturn::Ok(Value::Array(list)) = kit::request::Request::new(method::ROOMS_LIST, json!({})).call() else { return };
        let rules = self.rules();
        let (categories, direct) = (self.host.boolean("categories"), self.host.boolean("direct"));
        let mut wanted: Vec<(String, String)> = Vec::new();
        for room in &list {
            let (Some(id), Some(name)) = (room["id"].as_str(), room["name"].as_str()) else { continue };
            let one_to_one = room["dm"].as_bool().unwrap_or(false) && !room["group"].as_bool().unwrap_or(false);
            if one_to_one || (room["dm"].as_bool().unwrap_or(false) && !direct) || !self.scope.scope.covers(id) {
                continue;
            }
            let cleaned = clean(name, room["voice"].as_bool().unwrap_or(false), &rules);
            if cleaned != name {
                wanted.push((id.to_owned(), cleaned));
            }
            if categories && let (Some(category), Some(label)) = (room["category_id"].as_str(), room["category_name"].as_str()) {
                let cleaned = clean(label, false, &rules);
                if cleaned != label && !wanted.iter().any(|(id, _)| id == category) {
                    wanted.push((category.to_owned(), cleaned));
                }
            }
        }
        let keep: HashSet<&str> = wanted.iter().map(|(id, _)| id.as_str()).collect();
        for id in std::mem::take(&mut self.marked) {
            if !keep.contains(id.as_str()) {
                rows::clear(Some(&id)).done();
            }
        }
        for (id, name) in &wanted {
            RowMark::room(id).name(name).send();
            self.marked.insert(id.clone());
        }
    }

    /// Keeps `room`'s name as it is, or cleans it again.
    fn toggle(&mut self, room: &str) {
        let cleaned = self.scope.scope.covers(room);
        let allow = self.scope.scope.allow;
        let channels = &mut self.scope.scope.channels;
        let listed = channels.iter().any(|channel| channel.id == room);
        // Except-mode: listed means kept. Only-mode: listed means cleaned.
        if cleaned == allow {
            channels.retain(|channel| channel.id != room);
        } else if !listed {
            channels.push(scope::Named { id: room.to_owned(), name: room.rsplit(':').next().unwrap_or(room).to_owned(), icon: String::new() });
        }
        self.host.put(self.scope.name(), &self.scope.scope);
        ui::toast(if cleaned { "Keeping this channel's name as it is" } else { "Cleaning this channel's name again" });
        self.apply();
        self.page();
    }
}

impl Plugin for Clean {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.scope.load(&self.host);
        self.apply();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = answers.touched();
        for (tag, answer) in &answers.replies {
            redraw |= self.scope.answered(tag, answer);
        }
        if redraw {
            self.apply();
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, _event: Event) -> Result<()> {
        // The sidebar lists another server's channels: name those too.
        self.apply();
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "keep" => self.toggle(&target),
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.scope.refresh(&mut self.host);
                    return self.page();
                }
                if self.scope.input(&mut self.host, &id, &value) | self.scope.take_redraw() {
                    self.apply();
                    self.page();
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Clean);

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Rules {
        Rules { emoji: true, bars: true, small_caps: true }
    }

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn emoji_and_bars_come_off() {
        assert_eq!(clean("🔥┃general-chat", false, &all()), "general-chat");
        assert_eq!(clean("general-chat・✨", false, &all()), "general-chat");
        assert_eq!(clean("📢｜announcements", false, &all()), "announcements");
        assert_eq!(clean("🎮 | game night", true, &all()), "game night");
        assert_eq!(clean("a|b", false, &all()), "a-b");
    }

    #[test]
    fn fancy_letters_are_plain_again() {
        assert_eq!(clean("ɢᴇɴᴇʀᴀʟ", false, &all()), "general");
        assert_eq!(clean("𝐜𝐡𝐚𝐭", false, &all()), "chat");
        assert_eq!(clean("ｃｈａｔ", false, &all()), "chat");
    }

    #[test]
    fn a_plain_name_and_one_with_nothing_left_stay() {
        assert_eq!(clean("general", false, &all()), "general");
        assert_eq!(clean("🔥🔥", false, &all()), "🔥🔥");
        assert_eq!(clean("日本語-chat", false, &all()), "日本語-chat", "letters of any script stay");
    }

    #[test]
    fn each_switch_only_does_its_own_cleaning() {
        let none = Rules { emoji: false, bars: false, small_caps: false };
        assert_eq!(clean("🔥┃chat", false, &none), "🔥┃chat");
        assert_eq!(clean("🔥┃chat", false, &Rules { emoji: true, ..none }), "chat", "the original takes one mark beside an emoji with it");
        assert_eq!(clean("a┃chat", false, &Rules { emoji: true, ..none }), "a┃chat");
        assert_eq!(clean("ᴄʜᴀᴛ", false, &Rules { small_caps: true, ..none }), "chat");
    }
}
