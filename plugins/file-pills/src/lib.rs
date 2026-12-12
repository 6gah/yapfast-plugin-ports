//! File Pills: a bare link to a file sent on Discord is shown as the file's
//! name instead of its long CDN address.
//!
//! Follows the behaviour of the owner's Yapfast PR #342 (`links::attachment_name`
//! and its pill): the address on `cdn.discordapp.com` or `media.discordapp.net`
//! under `/attachments/<id>/<id>/<name>`, bare in the message, shows its name;
//! a masked link keeps its words.

use std::collections::BTreeMap;

use kit::{Decoration, Decorate, DecorateRequest, Host, TextSwap};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const STARTS: [&str; 2] = ["https://cdn.discordapp.com/attachments/", "https://media.discordapp.net/attachments/"];

#[derive(Default)]
struct Pills {
    host: Host,
}

/// The file name a link to a file sent in a Discord message shows as: for an
/// address on Discord's CDN or media proxy under `/attachments/`, with two
/// numeric ids before the name; none for any other.
pub fn attachment_name(address: &str) -> Option<&str> {
    let path = STARTS.into_iter().find_map(|start| address.strip_prefix(start))?;
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let mut parts = path.split('/');
    let ids = [parts.next()?, parts.next()?];
    let name = parts.next()?;
    (ids.iter().all(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())) && !name.is_empty() && parts.next().is_none()).then_some(name)
}

/// `%20` and the like as the characters they spell; text that isn't valid
/// UTF-8 once decoded stays as it was.
fn percent_decode(name: &str) -> String {
    let bytes = name.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[at] == b'%' && at + 2 < bytes.len() && let (Some(high), Some(low)) = (hex(bytes[at + 1]), hex(bytes[at + 2])) {
            out.push((high * 16 + low) as u8);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| name.to_owned())
}

/// Markdown characters in a name, backslashed so the name shows as it is.
fn escaped(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if "\\`*_[]<>|~".contains(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// How each address in `text` stands: how many times it is bare (after
/// whitespace or at the start, before whitespace, the end or a sentence's
/// punctuation) and how many times in `<...>`.
fn addresses(text: &str) -> BTreeMap<String, (usize, usize)> {
    let mut found: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for start in STARTS {
        for (at, _) in text.match_indices(start) {
            let tail = &text[at..];
            let end = tail.find(|c: char| c.is_whitespace() || c == '<' || c == '>').unwrap_or(tail.len());
            let raw = &tail[..end];
            let address = raw.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '\'', '"', '*', '_', '~', '|']);
            if attachment_name(address).is_none() {
                continue;
            }
            let before = text[..at].chars().next_back();
            let after = text[at + address.len()..].chars().next();
            let entry = found.entry(address.to_owned()).or_default();
            let tail_clean = address.len() == raw.len() || !raw[address.len()..].contains(['*', '_', '~', '|', ']']);
            match (before, after) {
                (None, _) | (Some(' ' | '\n' | '\t' | '\r'), _) if tail_clean && after != Some('>') => entry.0 += 1,
                (Some('<'), Some('>')) => entry.1 += 1,
                _ => {}
            }
        }
    }
    found
}

/// The replacements for a message's text: each address whose every
/// appearance is bare (or each in angle brackets) as a link under its file's
/// name. An address that also appears in a masked link, a code span or a
/// spoiler is left alone, so such a link keeps its words.
pub fn swaps(text: &str, decode: bool) -> Vec<TextSwap> {
    if !text.contains("/attachments/") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (address, (bare, bracketed)) in addresses(text) {
        let total = text.matches(address.as_str()).count();
        let from = match (bare, bracketed) {
            (n, 0) if n == total => address.clone(),
            (0, n) if n == total => format!("<{address}>"),
            _ => continue,
        };
        let Some(name) = attachment_name(&address) else { continue };
        let name = if decode { percent_decode(name) } else { name.to_owned() };
        let target = address.replace('(', "%28").replace(')', "%29");
        out.push(TextSwap::new(from, format!("[{}]({target})", escaped(&name))));
    }
    out
}

impl Decorate for Pills {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        let replace = swaps(&request.body, self.host.boolean("decode"));
        Decoration { replace, ..Decoration::default() }.into_answer()
    }
}

impl Plugin for Pills {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            kit::redecorate();
        }
    }
}

yapfast_plugin!(Pills);
kit::export!(decorate: Pills);

#[cfg(test)]
mod tests {
    use super::*;

    fn only(text: &str) -> Vec<(String, String)> {
        swaps(text, false).into_iter().map(|s| (s.from, s.to)).collect()
    }

    #[test]
    fn a_link_to_a_file_sent_on_discord_names_its_file() {
        let url = "https://media.discordapp.net/attachments/152634/156836/ZUo_Txc.mp4?ex=1&is=2";
        assert_eq!(attachment_name(url), Some("ZUo_Txc.mp4"));
        assert_eq!(attachment_name("https://cdn.discordapp.com/attachments/1/2/a.png"), Some("a.png"));
        assert_eq!(attachment_name("https://cdn.discordapp.com/avatars/1/2.png"), None);
        assert_eq!(attachment_name("https://cdn.discordapp.com/attachments/1/x/a.png"), None);
        assert_eq!(attachment_name("https://example.com/attachments/1/2/a.png"), None);
    }

    #[test]
    fn a_bare_link_becomes_a_link_under_its_name() {
        let url = "https://cdn.discordapp.com/attachments/1/2/my_file.png?ex=1&hm=a";
        assert_eq!(only(&format!("look {url} ok")), vec![(url.to_owned(), format!("[my\\_file.png]({url})"))]);
        assert_eq!(only(&format!("{url}.")).len(), 1, "a full stop after it isn't part of it");
        assert_eq!(only(&format!("{url}.")), vec![(url.to_owned(), format!("[my\\_file.png]({url})"))]);
    }

    #[test]
    fn a_link_in_brackets_is_replaced_with_its_brackets() {
        let url = "https://cdn.discordapp.com/attachments/1/2/a.png";
        assert_eq!(only(&format!("<{url}>")), vec![(format!("<{url}>"), format!("[a.png]({url})"))]);
    }

    #[test]
    fn masked_code_and_other_links_keep_their_words() {
        let url = "https://cdn.discordapp.com/attachments/1/2/a.png";
        assert!(only(&format!("[here]({url})")).is_empty());
        assert!(only(&format!("`{url}`")).is_empty());
        assert!(only(&format!("||{url}||")).is_empty());
        assert!(only(&format!("{url} and [here]({url})")).is_empty(), "one address, two shapes: left alone");
        assert!(only("https://cdn.discordapp.com/avatars/1/a.png and https://example.com/attachments/1/2/a.png").is_empty());
        assert!(only("no links").is_empty());
    }

    #[test]
    fn a_name_that_is_a_prefix_of_another_is_left_alone() {
        let short = "https://cdn.discordapp.com/attachments/1/2/a.png";
        let long = "https://cdn.discordapp.com/attachments/1/2/a.png?ex=1";
        let got = only(&format!("{short} {long}"));
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, long);
    }

    #[test]
    fn the_switches() {
        let url = "https://cdn.discordapp.com/attachments/1/2/my%20pic.png";
        assert_eq!(swaps(url, true)[0].to, format!("[my pic.png]({url})"));
        assert_eq!(swaps(url, false)[0].to, format!("[my%20pic.png]({url})"));
        assert_eq!(percent_decode("%zz%2"), "%zz%2");
    }
}
