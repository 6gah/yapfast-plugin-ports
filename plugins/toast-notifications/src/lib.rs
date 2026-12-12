//! Toast Notifications: toasts for new messages in places the person picks.
//!
//! Re-implemented from the behaviour of Equicord's ToastNotifications; no code
//! of it is used. Yapfast draws a plugin's toast bottom right with a button
//! that opens the message, so the original's position, opacity and timeout
//! have no place here.
//!
//! Yapfast already sends a desktop notification for DMs and mentions while it
//! isn't in front (Settings > Notifications), so this sends no system
//! notification and, unless asked, no toast while Yapfast is out of front.

use std::collections::{HashMap, HashSet};

use kit::{Host, people, settings, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

mod channels;
mod stack;
mod tags;
use channels::Channels;
use stack::{Shown, Stack};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// How long a toast stays in the drawing, as Yapfast takes it away after about this.
const KEEP_MS: u64 = 5500;

struct Toasts {
    host: Host,
    stack: Stack,
    open: String,
    /// Whether Yapfast is in front (until it says otherwise, it is).
    focused: bool,
    waiting: Vec<MessageView>,
    /// Notify For, as a list picked by name.
    notify_for: Vec<String>,
    channels: Channels,
    /// Your friends, for Friend Server Notifications.
    friends: HashSet<String>,
    /// The original's Ignore Users, picked by name with their avatars.
    ignored: people::Picker,
    /// Names by bare id, from the authors seen and `people.get`, to read a mention.
    names: HashMap<String, String>,
    /// Minutes the local clock is east of UTC, for a date in a message.
    offset: i64,
}

impl Default for Toasts {
    fn default() -> Self {
        Toasts {
            host: Host::default(),
            stack: Stack::default(),
            open: String::new(),
            focused: true,
            waiting: Vec::new(),
            notify_for: Vec::new(),
            channels: Channels::default(),
            friends: HashSet::new(),
            names: HashMap::new(),
            offset: 0,
            ignored: people::Picker::named("ignored_users").fixed(false).labels(people::Labels {
                list: "Ignore Users".into(),
                empty_except: "Nobody yet.".into(),
                ..people::Labels::default()
            }),
        }
    }
}

/// The ids in a comma separated setting.
pub fn ids(text: &str) -> HashSet<String> {
    text.split(',').map(|id| id.trim().to_owned()).filter(|id| !id.is_empty()).collect()
}

/// The channel id of a room (`discord:<server>:<channel>`).
pub fn channel_of(room: &str) -> &str {
    room.rsplit(':').next().unwrap_or(room)
}

impl Toasts {
    /// A person's Discord id, however Yapfast wrote it.
    fn plain(id: &str) -> String {
        kit::text::discord_id(id).unwrap_or(id).to_owned()
    }

    fn ask_friends(&mut self) {
        if self.host.boolean("friends")
            && let Some(answer) = self.host.ask(method::PEOPLE_FRIENDS, json!({}), "friends")
        {
            self.reply("friends".to_owned(), answer);
        }
    }

    /// The settings page: the manifest's rows, Notify For as channels picked
    /// by name, then the original's Show Example Notification.
    fn page(&self) {
        let mut rows = vec![ui::row([ui::settings_form(&["max", "dms", "mentions", "friends"])])];
        rows.extend(self.ignored.rows("People to ignore displaying notifications for."));
        rows.extend(self.channels.rows(
            "channels",
            "Notify For",
            "Channels to always receive notifications from.",
            "None yet.",
            &self.notify_for,
        ));
        rows.push(ui::row([ui::settings_form(&["when_away"])]));
        rows.push(ui::row([ui::setting("Example Button", "Show an example toast notification.", ui::small(ui::secondary("example", "Show example")))]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// The open room: the last one selected, or asked for when this instance never heard one.
    fn open_room(&mut self) {
    }

    fn wanted(&self, message: &MessageView) -> bool {
        if message.author.own || self.ignored.listed(&message.author.id) {
            return false;
        }
        // The original never toasts the channel on screen.
        if message.room == self.open {
            return false;
        }
        // Out of front, Yapfast's own desktop notification tells the person.
        if !self.focused && !self.host.boolean("when_away") {
            return false;
        }
        let direct = kit::text::is_dm(&message.room);
        (self.host.boolean("dms") && direct)
            || (self.host.boolean("mentions") && message.mentions_me)
            || (!direct && self.host.boolean("friends") && self.friends.contains(&Self::plain(&message.author.id)))
            || self.notify_for.iter().any(|id| id == channel_of(&message.room))
    }

    fn show(&mut self, message: &MessageView) {
        let who = message.author.display_name.as_deref().unwrap_or(&message.author.name);
        let room_name = self.stack.room_name(&message.room).cloned().filter(|_| !kit::text::is_dm(&message.room));
        let body = if !message.body.is_empty() {
            let mut lookup = tags::Lookup {
                host: &mut self.host,
                users: &mut self.names,
                server: kit::text::room_parts(&message.room).map(|(server, _)| server.to_owned()),
                offset: self.offset,
            };
            ui::clip(&tags::readable(&message.body, &mut lookup).replace('\n', " "), 500)
        } else if !message.attachments.is_empty() {
            "Sent a file".to_owned()
        } else {
            String::new()
        };
        // As the original's card: a server's message has a header of the
        // server's icon and "Server › #channel", then the message itself.
        let header = match (self.stack.server_of(&message.room), &room_name) {
            (Some((server, icon)), Some(name)) => {
                Some((icon.clone(), format!("{} \u{203a} #{}", ui::clip(server, 32), ui::clip(name, 40))))
            }
            (None, Some(name)) => Some((String::new(), format!("#{}", ui::clip(name, 60)))),
            _ => None,
        };
        let shown = Shown { header, ..Shown::new(message.author.avatar.as_deref(), who, body) };
        let most = self.host.integer("max").clamp(1, 5) as usize;
        let now = kit::now_ms();
        self.stack.push(now, shown, &message.room, &message.id, most);
        self.stack.draw(now, KEEP_MS);
    }

    fn arrived(&mut self, message: MessageView) {
        let name = message.author.display_name.clone().unwrap_or_else(|| message.author.name.clone());
        // Someone new to pick: the page's picker offers them now, as its help line says.
        if self.ignored.seen(&message.author.id, &name, message.author.avatar.as_deref().unwrap_or_default()) {
            self.page();
        }
        if self.names.len() < 4000 && !message.author.id.is_empty() {
            self.names.insert(Self::plain(&message.author.id), name.clone());
        }
        self.open_room();
        if !self.wanted(&message) {
            return;
        }
        self.place(message);
    }

    /// Shows `message` once the names of its server and channel are known,
    /// asking for them first.
    fn place(&mut self, message: MessageView) {
        if !kit::text::is_dm(&message.room) && !self.stack.servers_answered {
            self.waiting.push(message);
            if !self.stack.servers_asked {
                self.stack.servers_asked = true;
                if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), "servers") {
                    self.reply("servers".to_owned(), answer);
                }
            }
            return;
        }
        if kit::text::is_dm(&message.room) || self.stack.room_name(&message.room).is_some() {
            self.show(&message);
            return;
        }
        let room = message.room.clone();
        self.waiting.push(message);
        if let Some(answer) = self.host.ask(method::ROOMS_GET, json!({ "room": room }), &format!("room:{room}")) {
            self.reply(format!("room:{room}"), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        if let Some(id) = tag.strip_prefix("person:") {
            if let Some(name) = if let HostReturn::Ok(found) = &answer { tags::name_in(found) } else { None } {
                self.names.insert(id.to_owned(), name);
            }
            return;
        }
        if tag == "locale" {
            if let HostReturn::Ok(value) = &answer {
                self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
            }
            return;
        }
        if tag == "friends" {
            if let HostReturn::Ok(yapfast_pdk::json::Value::Array(people)) = &answer {
                self.friends = people.iter().filter_map(|person| person["id"].as_str()).map(Self::plain).collect();
            }
            return;
        }
        if tag == channels::SERVERS_TAG {
            if self.channels.servers_answered(&answer) {
                self.page();
            }
            return;
        }
        if tag == "servers" {
            if let HostReturn::Ok(value) = &answer {
                self.stack.remember_servers(value);
            }
            self.stack.servers_answered = true;
            for message in std::mem::take(&mut self.waiting) {
                self.place(message);
            }
            return;
        }
        let Some(room) = tag.strip_prefix("room:") else { return };
        if let HostReturn::Ok(value) = answer {
            if let Some(name) = value["name"].as_str() {
                self.stack.remember_room(room, name);
            }
        }
        let (ready, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiting).into_iter().partition(|m| m.room == room);
        self.waiting = rest;
        for message in ready {
            self.show(&message);
        }
    }
}

impl Toasts {
    /// The original's example: the account's avatar, a title and a line.
    fn example(&mut self) {
        let avatar = match self.host.ask(method::ACCOUNT_ME, json!({}), "me") {
            Some(HostReturn::Ok(me)) => me["avatar"].as_str().map(str::to_owned),
            _ => None,
        };
        // The original's system toast: a 4rem picture, its title and line.
        let shown = Shown::new(avatar.as_deref(), "Example Notification", "This is an example toast notification!".to_owned());
        let most = self.host.integer("max").clamp(1, 5) as usize;
        let now = kit::now_ms();
        self.stack.push(now, shown, "", "", most);
        self.stack.draw(now, KEEP_MS);
    }
}

impl Plugin for Toasts {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.notify_for = channels::ids(&self.host.string("channels"));
        settings::migrate(&mut self.host, "ignored", "ignored_users", |old| {
            let people: Vec<_> = ids(old.as_str()?).into_iter().map(|id| json!({ "id": id, "name": "" })).collect();
            Some(json!({ "allow": false, "people": people }))
        });
        self.ignored.load(&self.host);
        self.ask_friends();
        if let Some(answer) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.reply("locale".to_owned(), answer);
        }
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        let friends_changed = answers.settings.iter().any(|key| key == "friends");
        let mut redraw = false;
        for (tag, answer) in answers.replies {
            if self.ignored.answered(&tag, &answer) {
                redraw = true;
            } else {
                self.reply(tag, answer);
            }
        }
        if redraw && !touched {
            self.page();
        }
        if touched {
            self.notify_for = channels::ids(&self.host.string("channels"));
            if friends_changed {
                self.ask_friends();
            }
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => self.open = event.room().unwrap_or_default().to_owned(),
            Event::MessageCreate(_) => {
                if let Some(message) = event.message() {
                    self.arrived(message);
                }
            }
            _ if event.kind().to_string() == "app_focus" => self.focused = event.payload()["focused"].as_bool().unwrap_or(true),
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => match id.as_str() {
                "#opened" => {
                    self.ignored.refresh(&mut self.host);
                    self.channels.refresh(&mut self.host);
                    self.ask_friends();
                    self.page();
                }
                "example" => self.example(),
                _ if self.ignored.input(&mut self.host, &id, &value) || self.ignored.take_redraw() => self.page(),
                _ => {
                    let taken = self.notify_for.clone();
                    if let Some(changed) = self.channels.input("channels", &id, &value, &taken) {
                        channels::store(&mut self.host, "channels", &changed);
                        self.notify_for = changed;
                        self.page();
                    } else if self.channels.take_redraw() {
                        self.page();
                    }
                }
            },
            Input::Widget { id, .. } => {
                self.stack.open(&id);
            }
            Input::Dismissed { .. } => self.stack.clear(),
            _ => {}
        }
    }
}

yapfast_plugin!(Toasts);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_channels() {
        assert_eq!(ids("1, 2,,3 ").len(), 3);
        assert_eq!(channel_of("discord:10:20"), "20");
    }
}
