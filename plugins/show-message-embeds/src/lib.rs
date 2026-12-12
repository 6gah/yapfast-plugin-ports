//! Show Message Embeds: a message menu row that shows the embeds of a message's
//! links that have none, and one that hides a message's embeds.
//!
//! Re-implemented from the behaviour of Equicord's ShowMessageEmbeds
//! (GPL-3.0); no code of it is used. The embeds come from `discord.unfurl`
//! (what Discord's client asks before it sends a link) and are drawn as
//! Yapfast's own embed card under the message, for you alone. Remove embed
//! says `hide_embeds` for that message, as the original's local removal does.

use std::collections::{HashMap, HashSet, VecDeque};

use kit::message::{Embed, UnfurlAnswer, unfurl_answer};
use kit::{Decorate, DecorateRequest, Decoration, Host, text, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{self, Value};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Messages whose shown embeds are kept while Yapfast runs.
const KEPT: usize = 200;
/// Hosts a picture may come from: Discord's own CDN needs no permission, the
/// two proxies are in the manifest's `network`.
const PICTURE_HOSTS: [&str; 4] = ["cdn.discordapp.com", "media.discordapp.net", "images-ext-1.discordapp.net", "images-ext-2.discordapp.net"];

#[derive(Default)]
struct Show {
    host: Host,
    /// Embeds shown by message (its digits), in the order of the links.
    shown: HashMap<String, Vec<Embed>>,
    order: VecDeque<String>,
    /// Messages whose own embeds are hidden for this person.
    hidden: HashSet<String>,
    /// The links each unfurl asked about, by message.
    asked: HashMap<String, Vec<String>>,
}

/// A message id as kept: its digits, whatever prefix the surface gave it.
pub fn key(id: &str) -> String {
    text::discord_id(id).unwrap_or(id).to_owned()
}

/// The web links in a message's text, in order, each once. `<link>` (an embed
/// the author turned off) counts: showing it is the point.
pub fn links(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in body.split(char::is_whitespace) {
        let Some(start) = word.find("http://").or_else(|| word.find("https://")) else { continue };
        let mut link = &word[start..];
        if let Some(end) = link.find('>') {
            link = &link[..end];
        }
        link = link.trim_end_matches(['.', ',', ';', '!', '?', '"', '\'']);
        if link.ends_with(')') && !link.contains('(') {
            link = &link[..link.len() - 1];
        }
        if link.len() > "https://x".len() && link.len() <= 2048 && !out.iter().any(|known| known == link) {
            out.push(link.to_owned());
        }
    }
    out
}

fn is_id(word: &str) -> bool {
    word.len() == 11 && word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Seconds of a YouTube `t`/`start` value: `1h2m3s`, `90s` or `90`; none when
/// it is anything else.
fn start_seconds(value: &str) -> u64 {
    let mut total = 0u64;
    let mut number = String::new();
    for c in value.chars() {
        if c.is_ascii_digit() {
            number.push(c);
            continue;
        }
        let Ok(n) = number.parse::<u64>() else { return 0 };
        number.clear();
        total += match c {
            'h' => n * 3600,
            'm' => n * 60,
            's' => n,
            _ => return 0,
        };
    }
    if number.is_empty() { total } else { total + number.parse::<u64>().unwrap_or(0) }
}

fn query_value<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query.split('&').find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
}

/// A link as Discord's unfurl names it in the embed's `url` (the original's
/// `normaliseUrl`): YouTube as `www.youtube.com/watch?v=<id>` with `&start=`,
/// x.com as twitter.com, TikTok with `enable_tiktok_webview=true`.
pub fn normalise(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return url.to_owned() };
    let (host_path, query) = rest.split_once('?').map_or((rest, ""), |(a, b)| (a, b));
    let query = query.split('#').next().unwrap_or("");
    let (host, path) = host_path.split_once('/').map_or((host_path, ""), |(a, b)| (a, b));
    let path = path.split('#').next().unwrap_or("");
    let bare = host.strip_prefix("www.").or_else(|| host.strip_prefix("m.")).unwrap_or(host);
    match bare {
        "youtu.be" | "youtube.com" => {
            let mut parts = path.split('/');
            let id = if bare == "youtu.be" {
                parts.next().map(str::to_owned)
            } else {
                match parts.next() {
                    Some("embed" | "v" | "shorts") => parts.next().map(str::to_owned),
                    Some("watch") => query_value(query, "v").map(str::to_owned),
                    _ => None,
                }
            };
            let Some(id) = id.map(|id| id.chars().take(11).collect::<String>()).filter(|id| is_id(id)) else { return url.to_owned() };
            let start = query_value(query, "start").or_else(|| query_value(query, "t")).map_or(0, start_seconds);
            let tail = if start > 0 { format!("&start={start}") } else { String::new() };
            format!("https://www.youtube.com/watch?v={id}{tail}")
        }
        "x.com" => {
            let tail = if host_path.len() > host.len() { &host_path[host.len()..] } else { "" };
            let query = if query.is_empty() { String::new() } else { format!("?{query}") };
            format!("{scheme}://{}twitter.com{tail}{query}", &host[..host.len() - bare.len()])
        }
        "tiktok.com" if host == bare || host == format!("www.{bare}") => {
            if query_value(query, "enable_tiktok_webview").is_some() {
                return url.to_owned();
            }
            let base = url.split('?').next().unwrap_or(url);
            if query.is_empty() { format!("{base}?enable_tiktok_webview=true") } else { format!("{base}?{query}&enable_tiktok_webview=true") }
        }
        _ => url.to_owned(),
    }
}

/// The links of `body` that no embed of the message has yet.
pub fn without_embed(body: &str, embeds: &[String]) -> Vec<String> {
    links(body)
        .into_iter()
        .filter(|link| {
            let wanted = normalise(link);
            !embeds.iter().any(|url| *url == wanted || url == link)
        })
        .collect()
}

fn host_of(url: &str) -> &str {
    url.strip_prefix("https://").and_then(|rest| rest.split(['/', '?', '#']).next()).unwrap_or("")
}

/// An embed's picture (or its video's still) as an address Yapfast may draw.
fn picture(embed: &Embed) -> Option<String> {
    [&embed.image, &embed.thumbnail, &embed.video].into_iter().find_map(|field| {
        ["proxy_url", "url"].into_iter().find_map(|name| {
            let src = field.get(name)?.as_str()?;
            PICTURE_HOSTS.contains(&host_of(src)).then(|| src.to_owned())
        })
    })
}

/// One embed as Yapfast's own embed card: provider, author, title, words, picture, footer.
pub fn card(embed: &Embed, pictures: bool) -> Value {
    let mut cells = Vec::new();
    let site = embed.provider_name();
    if !site.is_empty() {
        cells.push(ui::row([ui::small(ui::muted(&site))]));
    }
    let author = embed.author_name();
    if !author.is_empty() {
        cells.push(ui::row([ui::small(ui::text(&author))]));
    }
    if !embed.title.is_empty() {
        cells.push(ui::row([ui::embed_title(&ui::clip(&embed.title, 256))]));
    }
    if !embed.description.is_empty() {
        cells.push(ui::row([ui::text(&ui::clip(&embed.description, 600))]));
    }
    if pictures && let Some(src) = picture(embed) {
        cells.push(ui::row([ui::image(&src, if embed.title.is_empty() { &embed.url } else { &embed.title })]));
    }
    let footer = kit::message::words_of(&embed.footer);
    if !footer.is_empty() {
        cells.push(ui::row([ui::small(ui::muted(&footer))]));
    }
    if cells.is_empty() {
        cells.push(ui::row([ui::muted(&embed.url)]));
    }
    ui::embed(&embed.colour_code().unwrap_or_default(), cells.into_iter().map(|row| row["cells"][0].clone()))
}

impl Show {
    fn say(&self, words: &str) {
        if self.host.boolean("failure_toast") {
            ui::toast(words);
        }
    }

    fn keep(&mut self, id: &str, embeds: Vec<Embed>) {
        if self.shown.insert(id.to_owned(), embeds).is_none() {
            self.order.push_back(id.to_owned());
            while self.order.len() > KEPT {
                if let Some(old) = self.order.pop_front() {
                    self.shown.remove(&old);
                }
            }
        }
    }

    /// Show embed was chosen on a message: read it, then ask for its links.
    fn show(&mut self, target: &str, room: Option<&str>) {
        let Some(room) = room else { return };
        let id = key(target);
        self.hidden.remove(&id);
        self.ask(method::MESSAGES_GET, yapfast_pdk::json::json!({ "room": room, "message": target }), &format!("get:{id}"));
        kit::redecorate();
    }

    fn remove(&mut self, target: &str, room: Option<&str>) {
        let id = key(target);
        let had_shown = self.shown.remove(&id).is_some();
        self.order.retain(|known| *known != id);
        self.hidden.insert(id.clone());
        // Nothing of ours was shown: check the message has embeds to remove.
        if !had_shown && let Some(room) = room {
            self.ask(method::MESSAGES_GET, yapfast_pdk::json::json!({ "room": room, "message": target }), &format!("rm:{id}"));
        }
        kit::redecorate();
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        if let Some(id) = tag.strip_prefix("rm:") {
            let HostReturn::Ok(value) = answer else { return };
            let Ok(message) = json::from_value::<MessageView>(value) else { return };
            if message.embeds.is_empty() {
                self.hidden.remove(id);
                self.say("This message has no embeds");
                kit::redecorate();
            }
        } else if let Some(id) = tag.strip_prefix("get:") {
            let id = id.to_owned();
            let HostReturn::Ok(value) = answer else {
                self.say("Failed to get embed");
                return;
            };
            let Ok(message) = json::from_value::<MessageView>(value) else {
                self.say("Failed to get embed");
                return;
            };
            let embeds: Vec<String> = message.embeds.iter().filter_map(|embed| embed["url"].as_str().map(str::to_owned)).collect();
            let text = if message.body_raw.is_empty() { &message.body } else { &message.body_raw };
            let most = self.host.integer("max_links").clamp(1, 10) as usize;
            let wanted: Vec<String> = without_embed(text, &embeds).into_iter().take(most).collect();
            if wanted.is_empty() {
                self.say(if links(text).is_empty() { "No links in this message" } else { "Every link already has an embed" });
                return;
            }
            self.asked.insert(id.clone(), wanted.clone());
            self.ask(method::DISCORD_UNFURL, yapfast_pdk::json::json!({ "urls": wanted }), &format!("unfurl:{id}"));
        } else if let Some(id) = tag.strip_prefix("unfurl:") {
            let id = id.to_owned();
            let wanted = self.asked.remove(&id).unwrap_or_default();
            let Some(UnfurlAnswer { links, other }) = unfurl_answer(&answer) else {
                self.say("Failed to get embed");
                return;
            };
            let mut found = Vec::new();
            for url in &wanted {
                if let Some(link) = links.iter().find(|link| link.url == *url) {
                    found.extend(link.embeds.iter().cloned());
                }
            }
            found.extend(other);
            if found.is_empty() {
                self.say("No embeds found");
                return;
            }
            self.keep(&id, found);
            kit::redecorate();
        }
    }
}

impl Decorate for Show {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        let id = key(&request.message);
        let hidden = self.hidden.contains(&id);
        let shown = self.shown.get(&id);
        if !hidden && shown.is_none() {
            return None;
        }
        let pictures = self.host.boolean("pictures");
        let mut answer = Decoration { hide_embeds: hidden, ..Decoration::default() };
        if let Some(embeds) = shown {
            answer.tree = Some(ui::tree(embeds.iter().map(|embed| card(embed, pictures))));
        }
        answer.into_answer()
    }
}

impl Plugin for Show {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A decoration has 16 ms: what it reads is read now.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            kit::redecorate();
        }
        for (tag, answer) in answers.replies {
            self.reply(tag, answer);
        }
    }

    fn input(&mut self, ctx: &Context<'_>, input: Input) {
        if let Input::Menu { action, target } = input {
            match action.as_str() {
                "sme-show" => self.show(&target, ctx.room()),
                "sme-remove" => self.remove(&target, ctx.room()),
                _ => {}
            }
        }
    }
}

yapfast_plugin!(Show);
kit::export!(decorate: Show);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_found_once_in_order() {
        let found = links("see https://a.com/x, and <https://b.com/y> or (https://a.com/x). http://c.org/z?q=1.");
        assert_eq!(found, ["https://a.com/x", "https://b.com/y", "http://c.org/z?q=1"]);
    }

    #[test]
    fn a_wiki_link_keeps_its_bracket() {
        assert_eq!(links("https://en.wikipedia.org/wiki/Rust_(language)"), ["https://en.wikipedia.org/wiki/Rust_(language)"]);
    }

    #[test]
    fn youtube_links_become_the_watch_form_with_a_start() {
        let watch = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
        assert_eq!(normalise("https://youtu.be/dQw4w9WgXcQ"), watch);
        assert_eq!(normalise("https://m.youtube.com/shorts/dQw4w9WgXcQ"), watch);
        assert_eq!(normalise("https://youtube.com/embed/dQw4w9WgXcQ?x=1"), watch);
        assert_eq!(normalise("https://youtu.be/dQw4w9WgXcQ?t=1m30s"), format!("{watch}&start=90"));
        assert_eq!(normalise("https://www.youtube.com/watch?feature=x&v=dQw4w9WgXcQ&start=7"), format!("{watch}&start=7"));
        assert_eq!(normalise("https://youtu.be/dQw4w9WgXcQ?t=95"), format!("{watch}&start=95"));
    }

    #[test]
    fn x_and_tiktok_links_are_named_as_discord_names_them() {
        assert_eq!(normalise("https://x.com/a/status/1"), "https://twitter.com/a/status/1");
        assert_eq!(normalise("https://www.x.com/a?s=1"), "https://www.twitter.com/a?s=1");
        assert_eq!(normalise("https://www.tiktok.com/@a/video/1"), "https://www.tiktok.com/@a/video/1?enable_tiktok_webview=true");
        assert_eq!(normalise("https://tiktok.com/v?a=1"), "https://tiktok.com/v?a=1&enable_tiktok_webview=true");
        assert_eq!(normalise("https://tiktok.com/v?enable_tiktok_webview=true"), "https://tiktok.com/v?enable_tiktok_webview=true");
        assert_eq!(normalise("https://example.com/a"), "https://example.com/a");
    }

    #[test]
    fn a_link_with_an_embed_is_left_out() {
        let body = "https://youtu.be/dQw4w9WgXcQ https://x.com/a https://plain.org/";
        let embeds = vec!["https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_owned()];
        assert_eq!(without_embed(body, &embeds), ["https://x.com/a", "https://plain.org/"]);
    }

    #[test]
    fn start_times_read_as_the_original_reads_them() {
        assert_eq!(start_seconds("1h2m3s"), 3723);
        assert_eq!(start_seconds("45"), 45);
        assert_eq!(start_seconds("soon"), 0);
    }

    #[test]
    fn pictures_only_from_hosts_yapfast_may_draw() {
        let mut embed = Embed { image: json::json!({ "url": "https://evil.example/a.png", "proxy_url": "https://images-ext-1.discordapp.net/a.png" }), ..Embed::default() };
        assert_eq!(picture(&embed).as_deref(), Some("https://images-ext-1.discordapp.net/a.png"));
        embed.image = json::json!({ "url": "https://evil.example/a.png" });
        assert_eq!(picture(&embed), None);
    }

    #[test]
    fn ids_are_kept_by_their_digits() {
        assert_eq!(key("d:123456789012345678"), "123456789012345678");
    }
}
