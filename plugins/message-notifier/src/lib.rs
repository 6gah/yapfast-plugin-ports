//! Message Notifier: a toast when chosen people send a message.
//!
//! Re-implemented from the behaviour of Equicord's MessageNotifier; no code of
//! it is used.

use std::collections::BTreeSet;

use kit::{Host, people, settings, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

mod stack;
use stack::{Shown, Stack};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const KEEP_MS: u64 = 5500;

struct Notifier {
    host: Host,
    stack: Stack,
    open: String,
    waiting: Vec<MessageView>,
    /// The original's Users: picked by name with their avatars.
    users: people::Picker,
}

impl Default for Notifier {
    fn default() -> Self {
        Notifier {
            host: Host::default(),
            stack: Stack::default(),
            open: String::new(),
            waiting: Vec::new(),
            users: people::Picker::named("watched").fixed(true).labels(people::Labels {
                list: "Users".into(),
                empty_only: "Nobody yet. Add someone here or from their menu's Toast me when they message.".into(),
                ..people::Labels::default()
            }),
        }
    }
}

/// The ids in a comma separated setting.
pub fn ids(text: &str) -> BTreeSet<String> {
    text.split(',').map(|id| id.trim().to_owned()).filter(|id| !id.is_empty()).collect()
}

impl Notifier {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.open.clone()
    }

    /// The settings page: Users, then the port's own switch.
    fn page(&self) {
        let mut rows = self.users.rows("The people whose messages you get a toast for.");
        rows.push(ui::row([ui::settings_form(&["also_system"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// The typed Users of older versions, and the people picked from menus,
    /// moved into the list once.
    fn migrate(&mut self) {
        settings::migrate(&mut self.host, "users", "watched", |old| {
            let people: Vec<_> = ids(old.as_str()?).into_iter().map(|id| json!({ "id": id, "name": "" })).collect();
            Some(json!({ "allow": true, "people": people }))
        });
        self.users.load(&self.host);
        if let Some(picked) = self.host.get::<BTreeSet<String>>("picked") {
            for id in picked {
                self.users.add_from_menu(&mut self.host, &id, "");
            }
            self.host.remove("picked");
        }
    }

    fn show(&mut self, message: &MessageView) {
        // As the original words it: who sent a message, and where a click
        // takes you ("Server › #channel", a group's name, or their DMs).
        let who = message.author.display_name.as_deref().unwrap_or(&message.author.name);
        let room_name = self.stack.room_name(&message.room).cloned().filter(|name| !name.is_empty());
        let place = if kit::text::is_dm(&message.room) {
            room_name.unwrap_or_else(|| "their dms".to_owned())
        } else {
            match (self.stack.server_of(&message.room), room_name) {
                (Some((server, _)), Some(name)) => format!("{server} \u{203a} #{name}"),
                (None, Some(name)) => format!("#{name}"),
                (Some((server, _)), None) => server.clone(),
                (None, None) => "a channel".to_owned(),
            }
        };
        let title = format!("{who} sent a message");
        let line = format!("Click to jump to {place}");
        if self.host.boolean("also_system") {
            kit::post(method::NOTIFY_SEND, json!({ "text": format!("{title}\n{line}"), "room": message.room }));
        }
        let shown = Shown::card(message.author.avatar.as_deref(), &title, line);
        let now = kit::now_ms();
        self.stack.push(now, shown, &message.room, &message.id, 3);
        self.stack.draw(now, KEEP_MS);
    }

    fn arrived(&mut self, message: MessageView) {
        let name = message.author.display_name.clone().unwrap_or_else(|| message.author.name.clone());
        self.users.seen(&message.author.id, &name, message.author.avatar.as_deref().unwrap_or_default());
        if message.author.own || !self.users.listed(&message.author.id) {
            return;
        }
        // The original never toasts the channel on screen.
        if message.room == self.open_room() {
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

    fn pick(&mut self, person: &str) {
        let said = if self.users.remove(&mut self.host, person) {
            "No toasts for that person any more"
        } else {
            self.users.add_from_menu(&mut self.host, person, "");
            "You'll get a toast when they message"
        };
        ui::toast(said);
        self.page();
    }
}

impl Plugin for Notifier {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.migrate();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let mut redraw = false;
        for (tag, answer) in self.host.absorb(ctx).replies {
            if self.users.answered(&tag, &answer) {
                redraw = true;
            } else {
                self.reply(tag, answer);
            }
        }
        if redraw {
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
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "watch" => self.pick(&target),
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.users.refresh(&mut self.host);
                    self.page();
                } else if self.users.input(&mut self.host, &id, &value) || self.users.take_redraw() {
                    self.page();
                }
            }
            Input::Widget { id, .. } => {
                self.stack.open(&id);
            }
            Input::Dismissed { .. } => self.stack.clear(),
            _ => {}
        }
    }
}

yapfast_plugin!(Notifier);

#[cfg(test)]
mod tests {
    use super::ids;

    #[test]
    fn ids_are_split_and_trimmed() {
        assert_eq!(ids(" 1, 2,,1").len(), 2);
    }
}
