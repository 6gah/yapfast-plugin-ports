//! Steam Workshop Embed: a card under a message for each Steam Workshop item
//! it links to.
//!
//! Re-implemented from the behaviour of doggybootsy's BetterDiscord plugin
//! SteamWorkshopEmbedder; no code of it is used. As the original, each item a
//! message links to is asked of the author's web service (its address is a
//! setting, `%c` standing for the item's number), which answers a Discord
//! embed; here that embed is drawn as Yapfast's own embed card under the
//! message, for you alone, since a plugin can't add to a message's embeds.

use std::collections::{HashMap, HashSet};

use kit::{Decorate, DecorateRequest, Decoration, Host, ui};
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Items whose page is kept.
const HELD: usize = 300;
/// Pages asked for at once; the rest wait for the next pass.
const IN_FLIGHT: usize = 6;
/// A failed request is not made again for this long (the original forgets it after a second).
const RETRY_MS: u64 = 1_000;
/// Where Steam keeps the pictures a card may draw (the manifest's second host).
const PICTURE_HOST: &str = "images.steamusercontent.com";
/// The original's service address.
const SERVICE_URL: &str = "https://doggybootsy.com/api/v1/plugins/SteamWorkshopEmbedder/%c";

/// The embed the service answers for an item (a Discord embed object).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub title: String,
    pub url: String,
    pub author: String,
    /// `#rrggbb`, or none.
    pub colour: String,
    pub description: String,
    /// (name, value, inline)
    pub fields: Vec<(String, String, bool)>,
    pub picture: Option<String>,
    pub footer: String,
}

// ----- finding the items in a message -----

/// The item an address names: a `steamcommunity.com/sharedfiles/filedetails/?id=` page,
/// or (when `steam` is on) a `steam://url/CommunityFilePage/<id>` link.
pub fn item_of(url: &str, steam: bool) -> Option<String> {
    let all_digits = |id: &str| !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit());
    if let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) {
        let (host, path) = rest.split_once('/')?;
        let host = host.to_ascii_lowercase();
        if host != "steamcommunity.com" && host != "www.steamcommunity.com" {
            return None;
        }
        let (path, query) = path.split_once('?')?;
        if path.trim_end_matches('/') != "sharedfiles/filedetails" {
            return None;
        }
        let query = query.split('#').next().unwrap_or("");
        let id = query.split('&').find_map(|pair| pair.strip_prefix("id="))?;
        return all_digits(id).then(|| id.to_owned());
    }
    if steam && let Some(rest) = url.strip_prefix("steam://url/CommunityFilePage/") {
        let id = rest.split(['/', '?', '#']).next().unwrap_or("");
        return all_digits(id).then(|| id.to_owned());
    }
    None
}

/// The item ids a message's text links to, in order, once each. Links in code
/// and inline code are not read, a link in `<angle brackets>` is the author's
/// "no preview" and is left alone, and `<steam://...>` is read as the original
/// means to.
pub fn items(body: &str, steam: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut plain = String::new();
    let (mut inline, mut block) = (false, false);
    let chars: Vec<char> = body.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        if chars[at..].starts_with(&['`', '`', '`']) && !inline {
            block = !block;
            plain.push('\n');
            at += 3;
            continue;
        }
        if chars[at] == '`' && !block {
            inline = !inline;
            plain.push('\n');
            at += 1;
            continue;
        }
        if !inline && !block {
            plain.push(chars[at]);
        }
        at += 1;
    }
    let text: Vec<char> = plain.chars().collect();
    let mut at = 0;
    while at < text.len() {
        let rest: String = text[at..].iter().take(12).collect();
        let web = rest.starts_with("http://") || rest.starts_with("https://");
        let angle_steam = steam && text[at] == '<' && rest[1..].starts_with("steam://");
        if !web && !angle_steam {
            at += 1;
            continue;
        }
        let start = if angle_steam { at + 1 } else { at };
        // A web link directly after `<` is an author's suppressed link.
        let suppressed = web && at > 0 && text[at - 1] == '<';
        let mut end = start;
        while end < text.len() && !text[end].is_whitespace() && !matches!(text[end], '<' | '>' | '(' | ')') {
            end += 1;
        }
        let link: String = text[start..end].iter().collect();
        if !suppressed
            && let Some(id) = item_of(&link, steam)
            && !out.contains(&id)
        {
            out.push(id);
        }
        at = end.max(at + 1);
    }
    out
}

// ----- reading the service's answer -----

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// The item of the service's `{"embed": {...}}` answer, or none when it carries no embed.
pub fn parse(body: &Value) -> Option<Item> {
    let embed = body.get("embed").filter(|e| e.is_object())?;
    let colour = embed["color"].as_u64().filter(|c| *c <= 0xff_ffff).map(|c| format!("#{c:06x}")).unwrap_or_default();
    let mut footer = text(&embed["footer"]["text"]);
    if let Some(when) = embed["timestamp"].as_str().and_then(|t| t.get(..10)) {
        footer = if footer.is_empty() { when.to_owned() } else { format!("{footer} \u{2022} {when}") };
    }
    let fields = embed["fields"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| (text(&f["name"]), text(&f["value"]), f["inline"].as_bool().unwrap_or(false)))
        .filter(|(name, value, _)| !name.is_empty() || !value.is_empty())
        .take(25)
        .collect();
    let item = Item {
        title: text(&embed["title"]),
        url: text(&embed["url"]),
        author: text(&embed["author"]["name"]),
        colour,
        description: text(&embed["description"]).replace('\r', ""),
        fields,
        picture: ["url", "proxy_url"].into_iter().find_map(|k| embed["thumbnail"][k].as_str()).map(str::to_owned),
        footer,
    };
    (!item.title.is_empty() || !item.description.is_empty()).then_some(item)
}

fn clip_words(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let cut: String = text.chars().take(most).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    format!("{}…", cut.trim_end_matches([',', ';', ':', '-', ' ']))
}

/// An item's page on Steam's site.
fn page_url(id: &str) -> String {
    format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}")
}

// ----- the plugin -----

enum Held {
    Item(Item, u64),
    Failed(u64),
}

#[derive(Default)]
struct Workshop {
    host: Host,
    held: HashMap<String, Held>,
    order: Vec<String>,
    asked: HashSet<String>,
}

impl Workshop {
    fn remember(&mut self, id: &str, held: Held) {
        if self.held.insert(id.to_owned(), held).is_none() {
            self.order.push(id.to_owned());
            while self.order.len() > HELD {
                let old = self.order.remove(0);
                self.held.remove(&old);
            }
        }
    }

    fn ttl_ms(&self) -> u64 {
        (self.host.integer("cache_minutes").clamp(1, 1440) as u64) * 60_000
    }

    /// Asks the service for an item's embed unless it is fresh, being asked for or lately failed.
    fn ask(&mut self, id: &str) {
        let now = kit::now_ms();
        let fresh = match self.held.get(id) {
            Some(Held::Item(_, at)) => now < at + self.ttl_ms(),
            Some(Held::Failed(at)) => now < at + RETRY_MS,
            None => false,
        };
        if fresh || self.asked.contains(id) || self.asked.len() >= IN_FLIGHT {
            return;
        }
        self.asked.insert(id.to_owned());
        // The original's own: its setting's address with %c replaced by the item's number.
        let mut address = self.host.string("url");
        if !address.contains("%c") {
            address = SERVICE_URL.to_owned();
        }
        let request = HttpRequest::get(address.replace("%c", id));
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, request, &format!("page:{id}")) {
            self.arrived(id, answer);
        }
    }

    fn arrived(&mut self, id: &str, answer: yapfast_pdk::call::HostReturn) {
        self.asked.remove(id);
        let now = kit::now_ms();
        let held = match kit::body_text(answer) {
            Ok((200, body)) => match yapfast_pdk::json::from_str::<Value>(&body).ok().and_then(|json| parse(&json)) {
                Some(item) => Held::Item(item, now),
                None => Held::Failed(now),
            },
            Ok((status, _)) => {
                log::warn(format!("The service answered {status} for an item"));
                Held::Failed(now)
            }
            Err(why) => {
                log::warn(format!("Steam Workshop Embed: {why}"));
                Held::Failed(now)
            }
        };
        // A failure leaves an earlier embed showing, so the screen needs no redraw.
        if matches!(held, Held::Failed(_)) {
            if let Some(Held::Item(old, _)) = self.held.get(id) {
                let old = old.clone();
                self.remember(id, Held::Item(old, now.saturating_sub(self.ttl_ms()) + RETRY_MS));
            } else {
                self.remember(id, held);
            }
            return;
        }
        self.remember(id, held);
        kit::redecorate();
    }

    fn card(&self, id: &str, item: &Item) -> Value {
        let h = &self.host;
        let mut cells = Vec::new();
        if h.boolean("show_author") && !item.author.is_empty() {
            cells.push(ui::small(ui::text(&item.author)));
        }
        if !item.title.is_empty() {
            // The embed's title is a link to the item.
            cells.push(ui::link(&format!("web.{id}"), &ui::clip(&item.title, 256)));
        }
        let length = h.integer("description_length").clamp(40, 4096) as usize;
        if h.boolean("description") && !item.description.is_empty() {
            cells.push(ui::text(&clip_words(&item.description, length)));
        }
        if h.boolean("show_fields") {
            let mut inline = Vec::new();
            for (name, value, flag) in &item.fields {
                if *flag {
                    inline.push((name, value));
                    continue;
                }
                self.flush(&mut cells, &mut inline);
                cells.push(ui::small(ui::muted(name)));
                cells.push(ui::text(value));
            }
            self.flush(&mut cells, &mut inline);
        }
        if h.boolean("picture")
            && let Some(src) = item.picture.as_deref().filter(|src| src.strip_prefix("https://").and_then(|r| r.split(['/', '?']).next()) == Some(PICTURE_HOST))
        {
            cells.push(ui::image(src, &item.title));
        }
        if h.boolean("show_footer") && !item.footer.is_empty() {
            cells.push(ui::small(ui::muted(&item.footer)));
        }
        if h.boolean("button_steam") {
            cells.push(ui::end_buttons([ui::small(ui::secondary(&format!("steam.{id}"), "Open in Steam"))]));
        }
        ui::embed(&item.colour, cells)
    }

    /// Inline fields side by side, three to a line as Discord lays them out: names over values.
    fn flush(&self, cells: &mut Vec<Value>, inline: &mut Vec<(&String, &String)>) {
        for line in inline.chunks(3) {
            let names = line.iter().map(|(name, _)| ui::small(ui::muted(name)));
            let values = line.iter().map(|(_, value)| ui::text(value));
            cells.push(ui::grid(line.len() as u8, names.chain(values).collect::<Vec<_>>()));
        }
        inline.clear();
    }

    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Service", [form(&["url", "cache_minutes"])]);
        rows.extend(ui::group("Which links", [form(&["most", "own", "steam_links", "hide_discord"])]));
        let mut what = vec!["picture", "description"];
        if self.host.boolean("description") {
            what.push("description_length");
        }
        what.extend(["show_author", "show_fields", "show_footer", "button_steam"]);
        rows.extend(ui::group("What a card shows", [form(&what)]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Decorate for Workshop {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if request.own && !self.host.boolean("own") {
            return None;
        }
        let text = if request.body_raw.is_empty() { &request.body } else { &request.body_raw };
        if !text.contains("steam") {
            return None;
        }
        let most = self.host.integer("most").clamp(1, 10) as usize;
        let ids: Vec<String> = items(text, self.host.boolean("steam_links")).into_iter().take(most).collect();
        let mut cards = Vec::new();
        for id in &ids {
            self.ask(id);
            if let Some(Held::Item(item, _)) = self.held.get(id) {
                cards.push(self.card(id, item));
            }
        }
        if cards.is_empty() {
            return None;
        }
        Decoration { tree: Some(ui::tree(cards)), hide_embeds: self.host.boolean("hide_discord"), ..Decoration::default() }.into_answer()
    }
}

impl Plugin for Workshop {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A decoration has 16 ms: what it reads is read now.
        self.host.read_all();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            kit::redecorate();
            self.page();
        }
        for (tag, answer) in answers.replies {
            if let Some(id) = tag.strip_prefix("page:") {
                self.arrived(id, answer);
            }
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, .. } = input else { return };
        if slot != "message" {
            return;
        }
        let Some((what, item)) = id.split_once('.') else { return };
        if item.is_empty() || !item.bytes().all(|b| b.is_ascii_digit()) {
            return;
        }
        match what {
            "web" => kit::post(method::OPEN_URL, json!({ "url": page_url(item) })),
            "steam" => kit::post(method::OPEN_URL, json!({ "url": format!("steam://url/CommunityFilePage/{item}") })),
            _ => {}
        }
    }
}

yapfast_plugin!(Workshop);
kit::export!(decorate: Workshop);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_found_in_links() {
        let body = "a https://steamcommunity.com/sharedfiles/filedetails/?id=463939057 b <steam://url/CommunityFilePage/111> \
                    https://steamcommunity.com/sharedfiles/filedetails/?l=english&id=222&x=1 \
                    https://steamcommunity.com/sharedfiles/filedetails/?id=463939057 \
                    https://steamcommunity.com/app/10 https://example.com/sharedfiles/filedetails/?id=9 \
                    https://steamcommunity.com/sharedfiles/filedetails/?id=abc";
        assert_eq!(items(body, true), ["463939057", "111", "222"]);
        assert_eq!(items(body, false), ["463939057", "222"]);
    }

    #[test]
    fn code_and_suppressed_links_are_left_alone() {
        let link = "https://steamcommunity.com/sharedfiles/filedetails/?id=5";
        assert!(items(&format!("see `{link}` and ```\n{link}\n```"), true).is_empty());
        assert!(items(&format!("see <{link}>"), true).is_empty());
        assert_eq!(items(&format!("`x` {link}"), true), ["5"]);
        assert_eq!(items(&format!("({link})"), true), ["5"]);
        assert!(items("a bare steam://url/CommunityFilePage/9", true).is_empty());
    }

    const ANSWER: &str = r##"{"embed":{"title":"ace","author":{"name":"acemod","url":"https://steamcommunity.com/id/acemod/"},"color":10743164,
        "description":"# Advanced Combat Environment 3\r\nA mod.","fields":[{"name":"Subscriptions","value":"1475499","inline":true},{"name":"Tags","value":"Mod, x64","inline":false}],
        "thumbnail":{"url":"https://images.steamusercontent.com/ugc/9/F7/"},"footer":{"text":"Last Updated"},"timestamp":"2026-11-28T09:11:44.000Z","type":"rich","url":"https://steamcommunity.com/sharedfiles/filedetails/?id=463939057"}}"##;

    #[test]
    fn the_services_embed_is_read() {
        let item = parse(&yapfast_pdk::json::from_str(ANSWER).unwrap()).unwrap();
        assert_eq!((item.title.as_str(), item.author.as_str(), item.colour.as_str()), ("ace", "acemod", "#a3ed7c"));
        assert_eq!(item.description, "# Advanced Combat Environment 3\nA mod.");
        assert_eq!(item.fields, [("Subscriptions".to_owned(), "1475499".to_owned(), true), ("Tags".to_owned(), "Mod, x64".to_owned(), false)]);
        assert_eq!(item.picture.as_deref(), Some("https://images.steamusercontent.com/ugc/9/F7/"));
        assert_eq!(item.footer, "Last Updated \u{2022} 2026-11-28");
    }

    #[test]
    fn an_answer_without_an_embed_is_none() {
        assert_eq!(parse(&json!({ "error": "not found" })), None);
    }

    #[test]
    fn words_are_clipped_at_a_word() {
        assert_eq!(clip_words("one two three four", 9), "one two…");
        assert_eq!(clip_words("short", 9), "short");
    }
}
