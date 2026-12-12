//! Copy Status URLs: a person's menu row that copies the links of what
//! they're doing.
//!
//! Re-implemented from the behaviour of Equicord's CopyStatusUrls (GPL-3.0);
//! no code of it is used. The original copies an activity button's address,
//! which Discord hands its own client from an activity's metadata; Yapfast
//! gives plugins no button addresses (Discord sends other people's buttons as
//! labels), so this copies the addresses it does have: a stream's, the links
//! written in their custom status and in what they're doing, and, when asked,
//! their connected accounts' pages and the links in their bio.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// One link and where it was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub url: String,
    pub from: String,
}

/// The web links written in a text: `https://`, `http://` and `www.` words,
/// without the punctuation a sentence puts after them.
pub fn links_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`' | '|')) {
        let start = ["https://", "http://", "www."].iter().filter_map(|p| word.find(p)).min();
        let Some(start) = start else { continue };
        let mut link = &word[start..];
        loop {
            let before = link;
            link = link.trim_end_matches(['.', ',', ';', ':', '!', '?', '*', '_', '~', '\'']);
            // A closing bracket the link didn't open belongs to the sentence.
            for (open, close) in [('(', ')'), ('[', ']'), ('{', '}')] {
                if link.ends_with(close) && link.matches(close).count() > link.matches(open).count() {
                    link = &link[..link.len() - 1];
                }
            }
            if link == before {
                break;
            }
        }
        let host = link.trim_start_matches("https://").trim_start_matches("http://");
        if host.len() < 3 || !host.contains('.') {
            continue;
        }
        let url = if link.starts_with("www.") { format!("https://{link}") } else { link.to_owned() };
        if !out.contains(&url) {
            out.push(url);
        }
    }
    out
}

/// What to look in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sources {
    pub streams: bool,
    pub status: bool,
    pub connections: bool,
    pub bio: bool,
}

/// The links of a person: their activities' (from the profile), their custom
/// status' (from the member list), their connections' and their bio's.
pub fn gather(profile: &Value, status: Option<&str>, sources: Sources) -> Vec<Link> {
    let mut out: Vec<Link> = Vec::new();
    let mut add = |url: String, from: String| {
        if !out.iter().any(|link| link.url == url) {
            out.push(Link { url, from });
        }
    };
    if sources.status
        && let Some(status) = status
    {
        for url in links_in(status) {
            add(url, "Custom status".to_owned());
        }
    }
    for activity in profile["activities"].as_array().into_iter().flatten() {
        let name = activity["name"].as_str().unwrap_or("Activity").to_owned();
        if sources.streams
            && let Some(url) = activity["url"].as_str().filter(|url| url.starts_with("https://") || url.starts_with("http://"))
        {
            add(url.to_owned(), format!("{name} stream"));
        }
        if sources.status {
            for key in ["details", "state"] {
                for url in links_in(activity[key].as_str().unwrap_or_default()) {
                    add(url, name.clone());
                }
            }
        }
    }
    if sources.connections {
        for connection in profile["connections"].as_array().into_iter().flatten() {
            if let Some(url) = connection["url"].as_str().filter(|url| url.starts_with("https://") || url.starts_with("http://")) {
                add(url.to_owned(), service(connection["kind"].as_str().unwrap_or("")));
            }
        }
    }
    if sources.bio {
        for url in links_in(profile["bio"].as_str().unwrap_or_default()) {
            add(url, "Bio link".to_owned());
        }
    }
    out
}

/// A connection's service as Discord writes it ("GitHub"), for a row's sub-line.
pub fn service(kind: &str) -> String {
    match kind.to_ascii_lowercase().as_str() {
        "" => "Connected account".to_owned(),
        "github" => "GitHub".to_owned(),
        "youtube" => "YouTube".to_owned(),
        "twitch" => "Twitch".to_owned(),
        "tiktok" => "TikTok".to_owned(),
        "xbox" => "Xbox".to_owned(),
        "playstation" | "playstation-stg" => "PlayStation".to_owned(),
        "leagueoflegends" => "League of Legends".to_owned(),
        other => {
            let mut letters = other.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
        }
    }
}

#[derive(Default)]
struct CopyLinks {
    host: Host,
    /// The person asked about, and their custom status from the member list.
    person: String,
    status: Option<String>,
    offered: Vec<Link>,
}

impl CopyLinks {
    /// The page: the manifest's settings in groups.
    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("What to copy", [form(&["streams", "status_text", "connections", "bio"])]);
        rows.extend(ui::group("Copying", [form(&["one_copy", "toast"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn sources(&self) -> Sources {
        Sources {
            streams: self.host.boolean("streams"),
            status: self.host.boolean("status_text"),
            connections: self.host.boolean("connections"),
            bio: self.host.boolean("bio"),
        }
    }

    fn start(&mut self, person: &str) {
        self.person = person.to_owned();
        self.status = None;
        // Their custom status is on the member list, answered at once.
        if let Some(answer) = self.host.ask(method::PEOPLE_MEMBERS, json!({}), "members") {
            self.reply("members", answer);
        }
        if let Some(answer) = self.host.ask(method::PEOPLE_PROFILE, json!({ "person": person }), "profile") {
            self.reply("profile", answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        match tag {
            "members" => {
                let wanted = kit::text::discord_id(&self.person).unwrap_or(&self.person).to_owned();
                if let HostReturn::Ok(Value::Array(members)) = answer {
                    self.status = members.iter().find_map(|member| {
                        let id = member["id"].as_str().or_else(|| member["person"].as_str())?;
                        (kit::text::discord_id(id).unwrap_or(id) == wanted).then(|| member["activity"].as_str().map(str::to_owned))?
                    });
                }
            }
            "profile" => {
                let profile = match answer {
                    HostReturn::Ok(profile) => profile,
                    // No profile (a webhook, a failed read): the member list's status still counts.
                    _ => Value::Null,
                };
                let name = profile["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("They").to_owned();
                let links = gather(&profile, self.status.as_deref(), self.sources());
                self.found(&name, links);
            }
            "copy" => {
                if let HostReturn::Denied { reason } | HostReturn::Error { message: reason } = answer {
                    ui::toast(&format!("Error copying URL: {reason}"));
                }
            }
            _ => {}
        }
    }

    fn found(&mut self, name: &str, links: Vec<Link>) {
        match links.len() {
            0 => ui::toast(&format!("{name} has no links in their status")),
            1 if self.host.boolean("one_copy") => {
                let link = links[0].clone();
                if !self.copy(&link.url, &link.from) {
                    self.offer(name, links);
                }
            }
            _ => self.offer(name, links),
        }
    }

    /// Copies; false when the copy was refused, as it is once the click is
    /// a few seconds old.
    fn copy(&mut self, text: &str, what: &str) -> bool {
        match self.host.ask(method::CLIPBOARD_WRITE, json!({ "text": text }), "copy") {
            Some(HostReturn::Denied { .. }) => false,
            Some(HostReturn::Error { message }) => {
                ui::toast(&format!("Error copying URL: {message}"));
                true
            }
            _ => {
                if self.host.boolean("toast") {
                    // The original's words; several at once say how many.
                    ui::toast(&if what.ends_with(" links") { format!("Copied {}", what.replace(" links", " URLs")) } else { "Copied URL".to_owned() });
                }
                true
            }
        }
    }

    fn offer(&mut self, name: &str, links: Vec<Link>) {
        let mut rows = vec![ui::row([ui::title(&format!("{name}'s links"))])];
        for (index, link) in links.iter().enumerate() {
            // The address is the row's name, where it came from under it.
            rows.push(ui::row([ui::list_row("", &ui::clip(&link.url, 200), &ui::clip(&link.from, 64), false, [ui::ghost(&format!("copy.{index}"), "Copy")])]));
        }
        if links.len() > 1 {
            rows.push(ui::end_buttons([ui::primary("copy.all", "Copy all")]));
        }
        self.offered = links;
        ui::dialog(ui::tree(rows));
    }
}

impl Plugin for CopyLinks {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(&tag, answer);
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.page();
                }
            }
            Input::Menu { action, target } if action == "copy" => self.start(&target),
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                if id == "copy.all" {
                    let all: Vec<String> = self.offered.iter().map(|link| link.url.clone()).collect();
                    let count = all.len();
                    self.copy(&all.join("\n"), &format!("{count} links"));
                } else if let Some(link) = id.strip_prefix("copy.").and_then(|n| n.parse::<usize>().ok()).and_then(|n| self.offered.get(n).cloned()) {
                    self.copy(&link.url, &link.from);
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(CopyLinks);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert_eq!(
            links_in("live at https://twitch.tv/ada! (see https://en.wikipedia.org/wiki/Rust_(language)) and www.example.com."),
            vec!["https://twitch.tv/ada", "https://en.wikipedia.org/wiki/Rust_(language)", "https://www.example.com"]
        );
        assert_eq!(links_in("<https://a.test/x>, https://a.test/x"), vec!["https://a.test/x"]);
        assert!(links_in("no links, http:// nope, www.").is_empty());
    }

    #[test]
    fn gathering() {
        let profile = json!({
            "bio": "my site: https://ada.dev",
            "activities": [
                { "kind": "streaming", "name": "Twitch", "url": "https://twitch.tv/ada", "details": "coding https://github.com/ada/x" },
                { "kind": "playing", "name": "Factorio", "state": "nothing" }
            ],
            "connections": [{ "kind": "github", "name": "ada", "verified": true, "url": "https://github.com/ada" }, { "kind": "steam", "name": "a", "verified": false }]
        });
        let all = Sources { streams: true, status: true, connections: true, bio: true };
        let urls: Vec<String> = gather(&profile, Some("join https://discord.gg/abc"), all).into_iter().map(|l| l.url).collect();
        assert_eq!(urls, vec!["https://discord.gg/abc", "https://twitch.tv/ada", "https://github.com/ada/x", "https://github.com/ada", "https://ada.dev"]);
        let some = Sources { streams: true, ..Sources::default() };
        assert_eq!(gather(&profile, Some("https://x.test"), some).len(), 1);
        assert!(gather(&Value::Null, None, all).is_empty());
    }
}
