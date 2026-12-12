//! Rich Magnet Links: a magnet link shown as the file it names.
//!
//! Re-implemented from the behaviour of Equicord's RichMagnetLinks (GPL-3.0);
//! no code of it is used. The original swaps a magnet link's text for a
//! mention-style pill with a magnet icon and the file's name. Here a
//! decoration's `replace` shows the link as the file's name (on this screen
//! only; copy and reply take the real text), and what it names (size, hash,
//! trackers) is drawn under the message with Copy and Open. A link too long
//! for `replace` (500 characters) keeps its words, highlighted, with the name
//! on hover, as before. Open goes through
//! `open.url`, whose `magnet` scheme the manifest lists, and Yapfast asks first.

use std::collections::{HashMap, VecDeque};

use kit::{Decorate, DecorateRequest, Decoration, Host, Mark, TextSwap, Tooltip, ui};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Messages whose buttons are remembered.
const HELD: usize = 400;
/// A decoration's tree takes 64 rows and cells together.
const BUDGET: usize = 60;

/// What a magnet link says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Magnet {
    /// The link as the message says it.
    pub link: String,
    /// `dn`, the display name.
    pub name: Option<String>,
    /// `xl`, the exact length in bytes.
    pub size: Option<u64>,
    /// The hash of `xt`, without its `urn:btih:` or `urn:btmh:`.
    pub hash: Option<String>,
    /// `tr`, the trackers.
    pub trackers: Vec<String>,
    /// `ws`, web seeds.
    pub seeds: Vec<String>,
}

impl Magnet {
    pub fn title(&self) -> String {
        self.name.clone().unwrap_or_else(|| "Unnamed torrent".to_owned())
    }

    /// One line about it: the name, the size, the trackers.
    pub fn summary(&self) -> String {
        let mut parts = vec![self.title()];
        if let Some(size) = self.size {
            parts.push(human_size(size));
        }
        if !self.trackers.is_empty() {
            parts.push(plural(self.trackers.len(), "tracker"));
        }
        parts.join(" · ")
    }

    /// The link's words for its highlight.
    pub fn mark_words(&self) -> Vec<String> {
        // A mark names at most 200 characters, so a long link is marked in
        // pieces that follow each other and highlight it whole.
        let chars: Vec<char> = self.link.chars().collect();
        chars.chunks(200).map(|piece| piece.iter().collect()).collect()
    }
}

fn plural(count: usize, word: &str) -> String {
    if count == 1 { format!("1 {word}") } else { format!("{count} {word}s") }
}

/// Bytes as a person reads them: `1.4 GB`.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 { format!("{value:.0} {}", UNITS[unit]) } else { format!("{value:.1} {}", UNITS[unit]) }
}

/// `%XX` decoded, and `+` as a space when `plus` says so; bytes that aren't
/// UTF-8 become U+FFFD rather than failing.
pub fn decode(text: &str, plus: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'%'
            && at + 2 < bytes.len()
            && let Some(value) = std::str::from_utf8(&bytes[at + 1..at + 3]).ok().and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            out.push(value);
            at += 3;
            continue;
        }
        out.push(if plus && byte == b'+' { b' ' } else { byte });
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Strips what a name shouldn't carry into a line: control and direction
/// characters, and runs of space.
fn clean(text: &str) -> String {
    let kept: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'))
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads one magnet link.
pub fn parse(link: &str) -> Magnet {
    let mut magnet = Magnet { link: link.to_owned(), ..Magnet::default() };
    let query = link.split_once('?').map_or("", |(_, query)| query);
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = decode(value, true);
        // `xt.1`, `tr.2`: numbered copies of a parameter.
        let key = key.split('.').next().unwrap_or(key).to_ascii_lowercase();
        match key.as_str() {
            "dn" if magnet.name.is_none() => {
                let name = clean(&value);
                if !name.is_empty() {
                    magnet.name = Some(name);
                }
            }
            "xl" => magnet.size = value.trim().parse().ok().or(magnet.size),
            "xt" if magnet.hash.is_none() => {
                let lower = value.to_ascii_lowercase();
                let hash = ["urn:btih:", "urn:btmh:", "urn:sha1:", "urn:md5:"]
                    .iter()
                    .find(|prefix| lower.starts_with(*prefix))
                    .map_or(value.as_str(), |prefix| &value[prefix.len()..]);
                let hash = clean(hash);
                if !hash.is_empty() {
                    magnet.hash = Some(hash);
                }
            }
            "tr" => {
                let tracker = clean(&value);
                if !tracker.is_empty() && !magnet.trackers.contains(&tracker) {
                    magnet.trackers.push(tracker);
                }
            }
            "ws" => {
                let seed = clean(&value);
                if !seed.is_empty() && !magnet.seeds.contains(&seed) {
                    magnet.seeds.push(seed);
                }
            }
            _ => {}
        }
    }
    magnet
}

/// Every magnet link a message's text holds, in order, once each.
pub fn magnets(body: &str) -> Vec<String> {
    let lower = body.to_ascii_lowercase();
    let mut found: Vec<String> = Vec::new();
    for (start, _) in lower.match_indices("magnet:?") {
        if body[..start].chars().next_back().is_some_and(char::is_alphanumeric) {
            continue;
        }
        let rest = &body[start..];
        let length = rest.find(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '`')).unwrap_or(rest.len());
        let mut link = &rest[..length];
        // A sentence's punctuation, or the bracket a link was written in.
        while let Some(last) = link.chars().next_back() {
            let unbalanced = |open: char, close: char| last == close && link.matches(open).count() < link.matches(close).count();
            if matches!(last, '.' | ',' | ';' | '!' | '?' | '\'' | '*' | '~' | '|') || unbalanced('(', ')') || unbalanced('[', ']') {
                link = &link[..link.len() - last.len_utf8()];
            } else {
                break;
            }
        }
        if link.len() > "magnet:?".len() && !found.iter().any(|known| known == link) {
            found.push(link.to_owned());
        }
    }
    found
}

/// Whether the link also stands between backticks (an odd number of them before it), where
/// a swap would show its asterisks.
pub fn in_code(body: &str, link: &str) -> bool {
    body.match_indices(link).any(|(at, _)| body[..at].matches('`').count() % 2 == 1)
}

/// Escapes what Markdown would read as formatting, for a name in a text cell.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '*' | '_' | '~' | '`' | '|' | '[' | ']' | '<' | '>' | '#') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[derive(Default)]
struct Magnets {
    host: Host,
    /// Each decorated message's links, for its buttons.
    links: HashMap<String, Vec<String>>,
    order: VecDeque<String>,
}

impl Magnets {
    fn remember(&mut self, message: &str, links: Vec<String>) {
        if self.links.insert(message.to_owned(), links).is_none() {
            self.order.push_back(message.to_owned());
            while self.order.len() > HELD {
                if let Some(old) = self.order.pop_front() {
                    self.links.remove(&old);
                }
            }
        }
    }

    fn card(&self, found: &[Magnet], replaced: &[bool]) -> Option<Value> {
        let hash = self.host.boolean("hash");
        let trackers = self.host.boolean("trackers");
        let open = self.host.boolean("open");
        let copy = self.host.boolean("copy");
        let mut rows = Vec::new();
        let mut used = 0;
        for (index, magnet) in found.iter().enumerate() {
            let mut part = Vec::new();
            let mut cost = 0;
            if index > 0 {
                part.push(ui::row([ui::divider()]));
                cost += 2;
            }
            // A link shown as its name already says it in the text.
            if !replaced[index] {
                part.push(ui::row([ui::tip(ui::heading(&escape(&magnet.title())), &magnet.title())]));
                cost += 2;
            }
            // One muted line under the title, as a native embed's footer.
            let mut facts = Vec::new();
            if let Some(size) = magnet.size {
                facts.push(human_size(size));
            }
            if !trackers || magnet.trackers.is_empty() {
                facts.push(plural(magnet.trackers.len(), "tracker"));
            }
            if !magnet.seeds.is_empty() {
                facts.push(plural(magnet.seeds.len(), "web seed"));
            }
            if !facts.is_empty() {
                cost += 2;
                part.push(ui::row([ui::muted(&facts.join(" · "))]));
            }
            if hash && let Some(value) = &magnet.hash {
                part.push(ui::row([ui::code(value)]));
                cost += 2;
            }
            let mut buttons = Vec::new();
            if open {
                buttons.push(ui::small(ui::secondary(&format!("open.{index}"), "Open in torrent app")));
            }
            if copy {
                buttons.push(ui::small(ui::secondary(&format!("copy.{index}"), "Copy magnet link")));
            }
            let button_cost = if buttons.is_empty() { 0 } else { 1 + buttons.len() };
            if trackers && !magnet.trackers.is_empty() {
                // What's left after this part and its buttons, for the list.
                let room = BUDGET.saturating_sub(used + cost + button_cost + 2);
                if room > 0 {
                    let mut items: Vec<String> = magnet.trackers.iter().take(room).map(|t| format!("`{}`", t.replace('`', "'"))).collect();
                    if magnet.trackers.len() > items.len() {
                        items.pop();
                        items.push(format!("and {} more", magnet.trackers.len() - items.len()));
                    }
                    cost += 2 + items.len();
                    part.push(ui::row([ui::list(items, false)]));
                }
            }
            if !buttons.is_empty() {
                part.push(ui::end_buttons(buttons));
                cost += button_cost;
            }
            if used + cost > BUDGET {
                break;
            }
            // Nothing but the divider: nothing to say about this link.
            if part.len() <= usize::from(index > 0) {
                continue;
            }
            used += cost;
            rows.extend(part);
        }
        (!rows.is_empty()).then(|| ui::tree(rows))
    }
}

impl Decorate for Magnets {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if request.own && !self.host.boolean("own") {
            return None;
        }
        if !request.body.to_ascii_lowercase().contains("magnet:?") {
            return None;
        }
        let most = self.host.integer("most").clamp(1, 8) as usize;
        let found: Vec<Magnet> = magnets(&request.body).iter().take(most).map(|link| parse(link)).collect();
        if found.is_empty() {
            return None;
        }
        // A link written in <angle brackets> is a link, where a tooltip goes;
        // a bare one is text, where a mark goes.
        // A link shown as its name (`replace`): as Discord holds the text,
        // `<link>` first, so the brackets go with it. A link over `from`'s
        // 500 characters can't be found, and keeps its words.
        let swap = self.host.boolean("replace");
        let mut swaps: Vec<TextSwap> = Vec::new();
        let mut replaced = vec![false; found.len()];
        for (index, magnet) in found.iter().enumerate() {
            if !swap || magnet.link.chars().count() > TextSwap::FROM_CHARS || in_code(&request.body, &magnet.link) {
                continue;
            }
            let to = format!("**{}**", escape(&magnet.title()));
            let bracketed = format!("<{}>", magnet.link);
            if swaps.len() + 2 > TextSwap::MAX {
                break;
            }
            if request.body.contains(&bracketed) {
                swaps.push(TextSwap::new(bracketed, to.as_str()));
            }
            swaps.push(TextSwap::new(magnet.link.as_str(), to));
            replaced[index] = true;
        }
        let mut answer = Decoration {
            tooltips: found.iter().zip(&replaced).filter(|(_, done)| !**done).map(|(m, _)| Tooltip::link(m.link.as_str(), &m.summary())).collect(),
            replace: swaps,
            ..Decoration::default()
        };
        let show = self.host.string("show");
        if self.host.boolean("highlight") {
            answer.marks = found
                .iter()
                .zip(&replaced)
                .filter(|(_, done)| !**done)
                .map(|(m, _)| m)
                .flat_map(|m| m.mark_words().into_iter().map(|words| Mark::new(words, "highlight").tip(&m.summary())))
                .collect();
        }
        // A link shown as its name has no tooltip or words of its own: the name is marked and
        // carries what the link says.
        if self.host.boolean("highlight") || show == "mark" {
            for (magnet, _) in found.iter().zip(&replaced).filter(|(_, done)| **done) {
                let name: String = magnet.title().chars().take(200).collect();
                answer.marks.push(Mark::new(name, "highlight").tip(&magnet.summary()));
            }
        }
        match show.as_str() {
            "line" => {
                let line = found.iter().map(|m| m.summary()).collect::<Vec<_>>().join("  |  ");
                answer.annotation = Decoration::annotation(line, "accent").annotation;
            }
            "mark" => {}
            _ => {
                answer.tree = self.card(&found, &replaced);
                self.remember(&request.message, found.iter().map(|m| m.link.clone()).collect());
            }
        }
        answer.into_answer()
    }
}

impl Magnets {
    /// The settings page: the manifest's form in groups; the card's own
    /// switches only while the card is chosen.
    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("How links show", [form(&["show", "replace", "highlight", "most", "own"])]);
        if self.host.string("show") == "card" {
            rows.extend(ui::group("The card", [form(&["hash", "trackers", "open", "copy"])]));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for Magnets {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            kit::redecorate();
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, subject, .. } = input else { return };
        if slot != "message" {
            return;
        }
        let Some((what, index)) = id.split_once('.') else { return };
        let Ok(index) = index.parse::<usize>() else { return };
        let message = subject.strip_prefix("e:").unwrap_or(&subject);
        let Some(link) = self.links.get(message).or_else(|| self.links.get(&subject)).and_then(|links| links.get(index)).cloned() else {
            return;
        };
        match what {
            "open" => kit::post(method::OPEN_URL, json!({ "url": link })),
            "copy" => {
                kit::post(method::CLIPBOARD_WRITE, json!({ "text": link }));
                ui::toast("Copied the magnet link");
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Magnets);
kit::export!(decorate: Magnets);

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: &str = "magnet:?xt=urn:btih:c9e15763f722f23e98a29decdfae341b98d53056&dn=Cosmos+Laundromat%20(2015).mp4&xl=1572864000&tr=udp%3A%2F%2Fexplodie.org%3A6969&tr=wss%3A%2F%2Ftracker.btorrent.xyz&ws=https%3A%2F%2Fwebtorrent.io%2Ftorrents%2F";

    #[test]
    fn reads_what_a_link_says() {
        let magnet = parse(LINK);
        assert_eq!(magnet.name.as_deref(), Some("Cosmos Laundromat (2015).mp4"));
        assert_eq!(magnet.size, Some(1_572_864_000));
        assert_eq!(magnet.hash.as_deref(), Some("c9e15763f722f23e98a29decdfae341b98d53056"));
        assert_eq!(magnet.trackers, vec!["udp://explodie.org:6969", "wss://tracker.btorrent.xyz"]);
        assert_eq!(magnet.seeds, vec!["https://webtorrent.io/torrents/"]);
        assert_eq!(magnet.summary(), "Cosmos Laundromat (2015).mp4 · 1.5 GB · 2 trackers");
        assert_eq!(magnet.mark_words().concat(), magnet.link, "the whole link, in pieces of at most 200");
        assert!(magnet.mark_words().iter().all(|piece| piece.chars().count() <= 200));
        let bare = parse("magnet:?xt=urn:btih:abc");
        assert_eq!(bare.title(), "Unnamed torrent");
        assert_eq!(bare.summary(), "Unnamed torrent");
        assert_eq!(parse("magnet:?dn=%E2%80%AEevil%00x%zz").name.as_deref(), Some("evil x%zz"));
    }

    #[test]
    fn finds_links_in_text() {
        let body = format!("grab <{LINK}> or magnet:?xt=urn:btih:abc. also (magnet:?xt=urn:btih:def) xmagnet:?no");
        let found = magnets(&body);
        assert_eq!(found, vec![LINK.to_owned(), "magnet:?xt=urn:btih:abc".into(), "magnet:?xt=urn:btih:def".into()]);
        assert!(magnets("magnet:? and nothing").is_empty());
        assert!(magnets("no links").is_empty());
    }

    #[test]
    fn a_link_in_code_is_found() {
        assert!(in_code("see `magnet:?xt=urn:btih:abc` ok", "magnet:?xt=urn:btih:abc"));
        assert!(!in_code("see magnet:?xt=urn:btih:abc ok `x`", "magnet:?xt=urn:btih:abc"));
        assert!(in_code("magnet:?xt=urn:btih:abc and `magnet:?xt=urn:btih:abc`", "magnet:?xt=urn:btih:abc"));
    }

    #[test]
    fn sizes_and_decoding() {
        assert_eq!(human_size(512), "512 bytes");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(734_003_200), "700 MB");
        assert_eq!(decode("a+b%2", true), "a b%2");
        assert_eq!(decode("%F0%9F%A7%B2", false), "🧲");
    }
}
