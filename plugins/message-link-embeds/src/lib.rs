//! Message Link Embeds: a preview of a linked message under its link.
//!
//! Re-implemented from the behaviour of Vencord's MessageLinkEmbeds (GPL-3.0);
//! no code of it is used. A decoration is answered at once, so the linked
//! message has to be one this plugin already holds: the messages of the
//! conversation it saw arrive or read with `messages.history`. One it doesn't
//! hold is asked for, and shows when Yapfast asks about the row again.

use std::collections::{HashMap, VecDeque};

use kit::form;
use kit::{Decorate, DecorateRequest, Decoration, Host, people, scope, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const HELD: usize = 2000;

/// A message link: the Yapfast room and the message.
pub fn links(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for word in body.split(|c: char| c.is_whitespace() || c == '<' || c == '>' || c == '(' || c == ')') {
        let Some(rest) = ["https://discord.com/channels/", "https://canary.discord.com/channels/", "https://ptb.discord.com/channels/", "https://discordapp.com/channels/"]
            .iter()
            .find_map(|prefix| word.strip_prefix(prefix))
        else {
            continue;
        };
        let parts: Vec<&str> = rest.split(['/', '?', '#']).collect();
        if parts.len() >= 3 && kit::text::is_snowflake(parts[1]) && kit::text::is_snowflake(parts[2]) {
            out.push((format!("discord:{}:{}", parts[0], parts[1]), parts[2].to_owned()));
        }
    }
    out.dedup();
    out
}

/// The manifest's settings, in sections.
pub const SECTIONS: &[(&str, &[&str])] = &[("Previews", &["automod_embeds", "most", "length", "author", "jump", "own"])];
/// The manifest's List mode select, drawn on the page as a segmented control.
const LIST_MODES: [(&str, &str); 2] = [("blacklist", "Blacklist"), ("whitelist", "Whitelist")];

#[derive(Default)]
struct Embeds {
    host: Host,
    /// The original's ID list, as pickers: the linked message's server or
    /// channel, and who posted the link.
    places: scope::Picker,
    people: people::Picker,
    held: HashMap<String, MessageView>,
    order: VecDeque<String>,
    /// Which link each decorated message's Jump button goes to.
    jumps: HashMap<String, (String, String)>,
    asked: Vec<String>,
    /// Channel names by room id, from `rooms.list`, for the embed's top line.
    channels: HashMap<String, String>,
    /// Server icons by id, from `servers.list`.
    icons: HashMap<String, String>,
    /// Minutes the local clock is ahead of UTC, for the message's time.
    offset: i64,
    /// Names of authors seen, by snowflake, to read a mention of them.
    names: HashMap<String, String>,
}

/// `at` (ms since 1970) as local "28 Nov 2026, 18:02", for the linked message's header.
pub fn stamp(at: u64, offset_minutes: i64) -> String {
    let seconds = (at / 1000) as i64 + offset_minutes * 60;
    let (days, day) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Civil date from days since 1970 (Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let date = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let name = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(month - 1) as usize];
    format!("{date} {name} {year}, {:02}:{:02}", day / 3600, day % 3600 / 60)
}

/// A message's text as a person reads it. A message another channel gave us
/// is Discord's own text (`<@id>`, `<@&id>`, `<#id>`, `<:name:id>`,
/// `<t:unix:style>`); the open channel's is already readable. Mentions of
/// someone whose name was seen read as that name, else `@user`.
pub fn readable(text: &str, names: &HashMap<String, String>, time: impl Fn(i64) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('>').filter(|close| *close <= 64) else {
            out.push('<');
            rest = after;
            continue;
        };
        let inside = &after[..close];
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let replaced = if let Some(id) = inside.strip_prefix("@&").filter(|id| digits(id)) {
            let _ = id;
            Some("@role".to_owned())
        } else if let Some(id) = inside.strip_prefix('@').map(|id| id.strip_prefix('!').unwrap_or(id)).filter(|id| digits(id)) {
            Some(names.get(id).map_or_else(|| "@user".to_owned(), |name| format!("@{name}")))
        } else if inside.strip_prefix('#').is_some_and(digits) {
            Some("#channel".to_owned())
        } else if let Some(emoji) = inside.strip_prefix("a:").or_else(|| inside.strip_prefix(':')) {
            emoji.split_once(':').filter(|(name, id)| !name.is_empty() && digits(id)).map(|(name, _)| format!(":{name}:"))
        } else if let Some(stamp) = inside.strip_prefix("t:") {
            stamp.split(':').next().and_then(|unix| unix.parse::<i64>().ok()).map(&time)
        } else {
            None
        };
        match replaced {
            Some(words) => out.push_str(&words),
            None => {
                out.push('<');
                out.push_str(inside);
                out.push('>');
            }
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

impl Embeds {
    fn hold(&mut self, message: MessageView) {
        // A link carries the bare snowflake, the host names a message `d:<snowflake>`.
        let Some(id) = kit::text::message_id(&message.id).map(str::to_owned) else { return };
        let author = kit::text::person_id(&message.author.id);
        if !author.is_empty() {
            let name = message.author.display_name.clone().filter(|name| !name.trim().is_empty()).unwrap_or(message.author.name.clone());
            if !name.is_empty() && self.names.len() < 4000 {
                self.names.insert(author.to_owned(), name);
            }
        }
        if self.held.insert(id.clone(), message).is_none() {
            self.order.push_back(id);
            while self.order.len() > HELD {
                if let Some(old) = self.order.pop_front() {
                    self.held.remove(&old);
                }
            }
        }
    }
}

impl Decorate for Embeds {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if request.own && !self.host.boolean("own") {
            return None;
        }
        let found = links(&request.body);
        if found.is_empty() {
            return None;
        }
        let most = self.host.integer("most").clamp(1, 5) as usize;
        let length = self.host.integer("length").clamp(40, 2000) as usize;
        // As the original's automod embed: no avatar row, the name before the words.
        let automod = self.host.string("automod_embeds") != "never";
        let whitelist = self.host.string("list_mode") == "whitelist";
        let poster_listed = self.people.people.listed(&request.author);
        let mut rows = Vec::new();
        let found: Vec<(String, String)> = found.into_iter().filter(|(room, _)| (poster_listed || self.places.scope.covers(room)) == whitelist).take(most).collect();
        for (room, message) in found {
            if !self.held.contains_key(&message) && !self.asked.contains(&message) {
                // The open conversation's answer comes at once; another's later.
                self.asked.push(message.clone());
                self.ask(method::MESSAGES_GET, json!({ "room": room, "message": message }), &format!("get:{message}"));
            }
            match self.held.get(&message) {
                Some(linked) => {
                    if !rows.is_empty() {
                        rows.push(ui::row([ui::divider()]));
                    }
                    // As Vencord's embed: "Server - #channel" (or "Direct
                    // Message") over the message drawn as the chat draws one.
                    // The channel line small and muted, as the original's
                    // xs medium author line, with the server's icon when known.
                    let (label, icon) = self.place(&room);
                    rows.push(if icon.is_empty() {
                        ui::row([ui::muted(&label)])
                    } else {
                        ui::row([json!({ "kind": "image", "src": icon, "text": label, "width": 16, "height": 16, "round": true }), ui::muted(&label)])
                    });
                    let mut actions = Vec::new();
                    if self.host.boolean("jump") {
                        self.jumps.insert(request.message.clone(), (room.clone(), message.clone()));
                        actions.push(ui::ghost("jump", "Jump to message"));
                    }
                    let name = linked.author.display_name.clone().unwrap_or(linked.author.name.clone());
                    let when = if linked.at > 0 { stamp(linked.at, self.offset) } else { String::new() };
                    if self.host.boolean("author") && !automod {
                        // The name in the heavier weight beside the avatar; with
                        // no avatar known, no empty box is kept for one.
                        let avatar = linked.author.avatar.clone().filter(|src| src.starts_with("https://")).unwrap_or_default();
                        let mut author = ui::small(ui::list_row(&avatar, &name, &when, true, actions));
                        if !avatar.is_empty() {
                            author["width"] = json!(24);
                        }
                        rows.push(ui::row([author]));
                    } else if !actions.is_empty() {
                        rows.push(ui::end_buttons(actions));
                    }
                    let offset = self.offset;
                    let readable = readable(&linked.body, &self.names, |unix| stamp(unix.max(0) as u64 * 1000, offset));
                    let words = ui::clip(&readable, length);
                    let words = if automod && self.host.boolean("author") { format!("**{name}**: {words}") } else { words };
                    rows.push(ui::row([ui::text(&words)]));
                }
                None => {}
            }
        }
        if rows.is_empty() {
            return None;
        }
        Decoration::card(ui::tree(rows)).into_answer()
    }
}

impl Embeds {
    /// The embed's top line, as Vencord's `getChannelLabelAndIconUrl` names
    /// it: "Server - #channel" with the server's icon, or "Direct Message".
    fn place(&self, room: &str) -> (String, String) {
        let channel = self.channels.get(room).map(|name| format!("#{name}"));
        match kit::text::room_parts(room) {
            Some(("@me", _)) => (channel.map_or_else(|| "Direct Message".to_owned(), |name| format!("Direct Message - {}", name.trim_start_matches('#'))), String::new()),
            Some((server, _)) => {
                let icon = self.icons.get(server).cloned().unwrap_or_default();
                (channel.map_or_else(|| "Server".to_owned(), |name| format!("Server - {name}")), icon)
            }
            None => ("Server".to_owned(), String::new()),
        }
    }

    /// A call whose answer may come now or in a later batch; either way it
    /// reaches [`Self::reply`].
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        let HostReturn::Ok(value) = answer else { return };
        if tag == "rooms" {
            for room in value.as_array().into_iter().flatten() {
                if let (Some(id), Some(name)) = (room["id"].as_str(), room["name"].as_str()) {
                    self.channels.insert(id.to_owned(), name.to_owned());
                }
            }
        } else if tag == "locale" {
            self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
        } else if tag == "servers" {
            for server in value.as_array().into_iter().flatten() {
                if let (Some(id), Some(icon)) = (server["id"].as_str(), server["icon"].as_str().filter(|icon| icon.starts_with("https://"))) {
                    self.icons.insert(id.to_owned(), icon.to_owned());
                }
            }
        } else if tag == "history" {
            for message in value.as_array().cloned().unwrap_or_default() {
                if let Ok(message) = yapfast_pdk::json::from_value::<MessageView>(message) {
                    self.hold(message);
                }
            }
        } else if tag.starts_with("get:")
            && let Ok(message) = yapfast_pdk::json::from_value::<MessageView>(value)
        {
            self.hold(message);
        }
    }
}

impl Embeds {
    /// The settings page: the manifest's form in sections, then the lists and
    /// the cache.
    fn page(&mut self) {
        let empty = if self.host.string("list_mode") == "whitelist" {
            "None yet. With a whitelist, links are previewed only when something here is listed."
        } else {
            "None yet, so no links are left out."
        };
        self.places.labels.empty_only = empty.into();
        self.people.labels.empty_only = empty.into();
        let mut rows = form::sections(SECTIONS);
        let words: Vec<&str> = LIST_MODES.iter().map(|(_, words)| *words).collect();
        let mode = self.host.string("list_mode");
        let chosen = LIST_MODES.iter().find(|(value, _)| *value == mode).unwrap_or(&LIST_MODES[0]).1;
        rows.extend(ui::group("Lists", [ui::row([ui::setting("List mode", "", ui::segmented("seg.list_mode", &words, chosen))])]));
        rows.extend(self.places.rows(""));
        rows.extend(self.people.rows("Who posted the link."));
        rows.extend(ui::group("Cache", [ui::row([ui::setting(
            "Clear the linked message cache",
            "Linked messages are kept while Yapfast runs; cleared, each is read again.",
            ui::small(ui::secondary("clear", "Clear")),
        )])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh_page(&mut self) {
        self.places.refresh(&mut self.host);
        self.people.refresh(&mut self.host);
        self.page();
    }
}

fn place_labels() -> scope::Labels {
    scope::Labels {
        servers: "Servers".into(),
        channels: "Channels and DMs".into(),
        ..scope::Labels::default()
    }
}

fn people_labels() -> people::Labels {
    people::Labels { list: "Users".into(), add: "Add a user".into(), search: "Search for a user".into(), ..people::Labels::default() }
}

impl Plugin for Embeds {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Listed or not is the question; Blacklist or Whitelist is List mode's.
        self.places = scope::Picker::default().labels(place_labels()).fixed(true);
        self.people = people::Picker::default().labels(people_labels()).fixed(true);
        self.places.load(&self.host);
        self.people.load(&self.host);
        self.refresh_page();
        self.ask(method::ROOMS_LIST, json!({ "limit": 1000 }), "rooms");
        self.ask(method::SERVERS_LIST, json!({}), "servers");
        self.ask(method::APP_LOCALE, json!({}), "locale");
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        // Names and icons only matter once something is drawn with them.
        let late = answers.replies.iter().any(|(tag, answer)| {
            tag.starts_with("get:") || (matches!(tag.as_str(), "rooms" | "servers") && matches!(answer, HostReturn::Ok(Value::Array(list)) if !list.is_empty()))
        });
        let mut redraw = answers.touched();
        for (tag, answer) in &answers.replies {
            redraw |= self.places.answered(tag, answer) | self.people.answered(tag, answer);
        }
        if answers.touched() {
            kit::redecorate();
        }
        for (tag, answer) in answers.replies {
            self.reply(tag, answer);
        }
        if redraw {
            self.page();
        }
        // A linked message that came later, from another channel: draw it now.
        if late {
            kit::redecorate();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                let room = event.room().unwrap_or_default().to_owned();
                self.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 200 }), "history");
            }
            Event::MessageCreate(_) => {
                if let Some(message) = event.message() {
                    let author = &message.author;
                    let name = author.display_name.clone().unwrap_or_else(|| author.name.clone());
                    self.people.seen(&author.id, &name, author.avatar.as_deref().unwrap_or_default());
                    self.hold(message);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, value, .. } = &input
            && slot == "settings.page"
        {
            if id == "#opened" {
                self.refresh_page();
            } else if id == "seg.list_mode" {
                if let Some((mode, _)) = LIST_MODES.iter().find(|(_, words)| *words == value.as_str()) {
                    self.host.set("list_mode", mode);
                    kit::redecorate();
                }
                self.page();
            } else if id == "clear" {
                self.held.clear();
                self.order.clear();
                self.asked.clear();
                self.jumps.clear();
                kit::redecorate();
                ui::toast("Cleared the linked message cache");
            } else {
                let changed = self.places.input(&mut self.host, id, value) || self.people.input(&mut self.host, id, value);
                if changed {
                    kit::redecorate();
                }
                if changed | self.places.take_redraw() | self.people.take_redraw() {
                    self.page();
                }
            }
            return;
        }
        if let Input::Widget { id, subject, .. } = input
            && id == "jump"
            && let Some((room, message)) = self.jumps.get(subject.strip_prefix("e:").unwrap_or(&subject))
        {
            kit::post(method::MESSAGES_JUMP_TO, json!({ "room": room, "message": message }));
        }
    }
}

yapfast_plugin!(Embeds);
kit::export!(decorate: Embeds);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_in_a_section() {
        assert_eq!(form::missing(MANIFEST, SECTIONS), ["list_mode"], "List mode is the page's segmented control");
    }

    #[test]
    fn the_linked_messages_time() {
        assert_eq!(stamp(0, 0), "1 Jan 1970, 00:00");
        assert_eq!(stamp(1_764_352_920_000, 60), "28 Nov 2025, 19:02");
    }

    #[test]
    fn finds_links() {
        let body = "see https://discord.com/channels/111111111111111111/222222222222222222/333333333333333333 and <https://ptb.discord.com/channels/@me/444444444444444444/555555555555555555>";
        assert_eq!(links(body), vec![
            ("discord:111111111111111111:222222222222222222".into(), "333333333333333333".into()),
            ("discord:@me:444444444444444444".into(), "555555555555555555".into()),
        ]);
        assert!(links("https://discord.com/channels/1/2").is_empty());
    }
}
