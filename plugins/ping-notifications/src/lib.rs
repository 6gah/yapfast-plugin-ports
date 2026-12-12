//! Ping Notifications: the original's in-app card for DMs and mentions (the
//! author's avatar, "<name> in <channel>" and the message), with the mentions
//! in the text made readable.
//!
//! Yapfast already sends a desktop notification for DMs and mentions while it
//! isn't in front (Settings > Notifications), so this draws no system
//! notification and, unless asked, no card while Yapfast is out of front.
//!
//! Re-implemented from the behaviour of Equicord's PingNotifications (GPL-3.0);
//! no code of it is used.

use std::collections::{HashMap, HashSet};

use kit::{Host, text};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

mod stack;
use stack::{Shown, Stack};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// How long a card stays, as Vencord's notifications (5 s).
const KEEP_MS: u64 = 5500;

#[derive(Default)]
struct Ping {
    host: Host,
    /// The in-app cards on screen.
    stack: Stack,
    room: String,
    /// Whether Yapfast is in front (until it says otherwise, it is).
    focused: bool,
    names: HashMap<String, String>,
    /// Your friends (Friends), and the muted servers and channels (Ignore
    /// Muted), as Yapfast last said.
    friends: HashSet<String>,
    muted_servers: HashSet<String>,
    muted_channels: HashSet<String>,
    /// When they were last asked for.
    asked_at: u64,
}

/// A person's Discord id, however Yapfast wrote it.
fn plain(id: &str) -> String {
    text::discord_id(id).unwrap_or(id).to_owned()
}

impl Ping {
    /// Asks for your friends and the muted servers and channels, at most once a minute.
    fn refresh(&mut self) {
        let now = kit::now_ms();
        if self.asked_at != 0 && now.saturating_sub(self.asked_at) < 60_000 {
            return;
        }
        self.asked_at = now.max(1);
        if self.host.boolean("friends")
            && let Some(answer) = self.host.ask(method::PEOPLE_FRIENDS, json!({}), "friends")
        {
            self.answer("friends", &answer);
        }
        if self.host.boolean("ignore_muted")
            && let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), "servers")
        {
            self.answer("servers", &answer);
        }
    }

    fn answer(&mut self, tag: &str, answer: &HostReturn) {
        let HostReturn::Ok(Value::Array(items)) = answer else { return };
        match tag {
            "friends" => self.friends = items.iter().filter_map(|person| person["id"].as_str()).map(plain).collect(),
            "servers" => {
                self.muted_servers = items.iter().filter(|server| server["muted"] == true).filter_map(|server| server["id"].as_str()).map(str::to_owned).collect();
                self.muted_channels = items
                    .iter()
                    .flat_map(|server| server["muted_channels"].as_array().cloned().unwrap_or_default())
                    .filter_map(|channel| channel.as_str().map(str::to_owned))
                    .collect();
            }
            _ => {}
        }
    }

    /// Ignore Muted: the room's server or the channel itself is muted.
    fn muted(&self, room: &str) -> bool {
        let Some((server, channel)) = text::room_parts(room) else { return false };
        self.muted_servers.contains(server) || self.muted_channels.contains(channel)
    }
}

/// Turns `<@id>`, `<@!id>`, `<@&id>`, `<#id>` and `<:name:id>` into words.
pub fn readable(body: &str, name_of: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('>') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inner = &after[..close];
        let words = if let Some(id) = inner.strip_prefix("@&") {
            text::is_snowflake(id).then(|| "@role".to_owned())
        } else if let Some(id) = inner.strip_prefix("@!").or_else(|| inner.strip_prefix('@')) {
            text::is_snowflake(id).then(|| format!("@{}", name_of(id).unwrap_or_else(|| "someone".into())))
        } else if let Some(stamp) = inner.strip_prefix("t:") {
            stamp.split(':').next().is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit() || b == b'-')).then(|| "a date".to_owned())
        } else if let Some(id) = inner.strip_prefix('#') {
            text::is_snowflake(id).then(|| "#channel".to_owned())
        } else {
            let emoji = inner.strip_prefix("a:").or_else(|| inner.strip_prefix(':'));
            emoji.and_then(|e| e.split_once(':')).filter(|(_, id)| text::is_snowflake(id)).map(|(name, _)| format!(":{name}:"))
        };
        match words {
            Some(words) => out.push_str(&words),
            None => out.push_str(&rest[open..open + close + 2]),
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

impl Plugin for Ping {
    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        // A click on a card opens its message, as the original's.
        match input {
            Input::Widget { id, .. } => {
                self.stack.open(&id);
            }
            Input::Dismissed { .. } => self.stack.clear(),
            _ => {}
        }
    }

    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.focused = true;
        self.refresh();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            self.answer(tag, answer);
        }
        if answers.settings.iter().any(|key| key == "friends" || key == "ignore_muted") {
            self.asked_at = 0;
            self.refresh();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                self.room = event.room().unwrap_or_default().to_owned();
                self.refresh();
            }
            Event::MessageCreate(_) => {
                let Some(message) = event.message() else { return Ok(()) };
                // Mentions read as the original's: @username.
                self.names.insert(message.author.id.clone(), message.author.name.clone());
                if message.author.own || event.is_own() {
                    return Ok(());
                }
                // Out of front, Yapfast's own desktop notification tells the person.
                if !self.focused && !self.host.boolean("when_away") {
                    return Ok(());
                }
                let direct = text::is_dm(&message.room);
                if self.host.boolean("ignore_muted") && self.muted(&message.room) {
                    return Ok(());
                }
                let friend = !direct && self.host.boolean("friends") && self.friends.contains(&plain(&message.author.id));
                let wanted = (message.mentions_me && self.host.boolean("mentions")) || friend || (direct && self.host.boolean("dms"));
                if !wanted || (message.room == self.room && !self.host.boolean("show_in_active")) {
                    return Ok(());
                }
                let place = match self.host.ask(method::ROOMS_GET, json!({ "room": message.room }), "room") {
                    Some(yapfast_pdk::call::HostReturn::Ok(room)) => room["name"].as_str().map(str::to_owned),
                    _ => None,
                };
                // As the original titles it: their username in the channel's
                // name, or "DM" (a one-to-one DM, named after them here, has
                // no name of its own there).
                let theirs = |name: &String| {
                    *name == message.author.name || message.author.display_name.as_deref() == Some(name.as_str())
                };
                let place = place.filter(|name| !name.is_empty() && !(direct && theirs(name))).unwrap_or_else(|| "DM".to_owned());
                let names = &self.names;
                let body = readable(&message.body, &|id| names.get(id).cloned());
                let most = self.host.integer("length").max(20) as usize;
                let shown = kit::ui::clip(&body, most);
                let shown = if shown.is_empty() && !message.attachments.is_empty() { "sent an attachment".to_owned() } else { shown };
                // The original's card: the author's avatar, the title and
                // the message under it; a click opens the message.
                let title = format!("{} in {place}", message.author.display_name.as_deref().unwrap_or(&message.author.name));
                let card = Shown::card(message.author.avatar.as_deref(), &title, shown);
                let now = kit::now_ms();
                self.stack.push(now, card, &message.room, &message.id, 3);
                self.stack.draw(now, KEEP_MS);
            }
            _ if event.kind().to_string() == "app_focus" => self.focused = event.payload()["focused"].as_bool().unwrap_or(true),
            _ => {}
        }
        Ok(())
    }
}

yapfast_plugin!(Ping);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_channels_roles_and_emoji_become_words() {
        let names = |id: &str| (id == "123456789012345678").then(|| "Ada".to_owned());
        assert_eq!(
            readable("hi <@123456789012345678> and <@!223456789012345678> in <#323456789012345678> <@&423456789012345678> <:cat:523456789012345678> <a:go:623456789012345678> <b> <t:1767225600:R>", &names),
            "hi @Ada and @someone in #channel @role :cat: :go: <b> a date"
        );
        assert_eq!(readable("1 < 2", &names), "1 < 2");
    }
}
