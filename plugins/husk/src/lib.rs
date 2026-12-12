//! Husk: a hover bar button that reacts with one emoji.
//!
//! Re-implemented from the behaviour of Equicord's Husk (GPL-3.0); no code of
//! it is used. With Find In Server on, the server's own emoji of the same
//! name is used first (`servers.details`), as the original does; the
//! plugin's page picks an emoji from your servers' emoji by its picture.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The most options a drop-down takes.
const OPTIONS: usize = 64;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Emoji {
    pub id: String,
    pub name: String,
    pub animated: bool,
}

impl Emoji {
    /// Its picture on Discord's CDN.
    pub fn picture(&self) -> String {
        format!("{}?size=48", yapfast_pdk::discord::emoji_url(&self.id, self.animated))
    }
}

#[derive(Default)]
struct Husk {
    host: Host,
    room: String,
    /// Each server's emoji, as `servers.details` said.
    emojis: HashMap<String, Vec<Emoji>>,
    /// Your servers, for the page's picker: id, name, icon.
    servers: Vec<(String, String, String)>,
    /// The page's chosen server (by name) and emoji (by name).
    server: String,
    chosen: String,
}

/// The emoji as Discord writes it in a reaction: `name:id` for a custom one,
/// the characters themselves otherwise.
pub fn emoji(name: &str, id: &str) -> String {
    let (name, id) = (name.trim().trim_matches(':'), id.trim());
    if id.is_empty() { name.to_owned() } else { yapfast_pdk::discord::Emoji::custom(name, id, false).key }
}

/// The emoji `servers.details` answered with.
pub fn emojis_of(details: &Value) -> Vec<Emoji> {
    details["emojis"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|emoji| emoji["available"] != false)
        .filter_map(|emoji| {
            Some(Emoji { id: emoji["id"].as_str()?.to_owned(), name: emoji["name"].as_str()?.to_owned(), animated: emoji["animated"] == true })
        })
        .collect()
}

impl Husk {
    fn draw(&self) {
        if self.host.boolean("button") {
            let label = self.host.string("label");
            let label = if label.trim().is_empty() { "Husk".to_owned() } else { label };
            ui::set_slot("message.actions", ui::tree([ui::row([ui::tip(ui::icon_button("react", "smile", &label), &label)])]));
        } else {
            ui::clear_slot("message.actions");
        }
    }

    /// The server's emoji, asking for them the first time.
    fn server_emojis(&mut self, server: &str) -> Option<&Vec<Emoji>> {
        if !self.emojis.contains_key(server)
            && let Some(HostReturn::Ok(details)) = self.host.ask(method::SERVERS_DETAILS, json!({ "server": server }), &format!("details:{server}"))
        {
            self.emojis.insert(server.to_owned(), emojis_of(&details));
        }
        self.emojis.get(server)
    }

    /// The original's getEmojiIdThatShouldBeUsed: with Find In Server, an
    /// emoji of the same name in the conversation's server, else the ID set.
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) {
    }

    fn emoji_id(&mut self) -> String {
        let id = self.host.string("emoji_id");
        let name = self.host.string("emoji_name").trim().trim_matches(':').to_owned();
        if !self.host.boolean("find_in_server") || id.trim().is_empty() {
            return id;
        }
        let Some((server, _)) = kit::text::room_parts(&self.room).filter(|(server, _)| *server != "@me") else { return id };
        let server = server.to_owned();
        match self.server_emojis(&server).and_then(|all| all.iter().rev().find(|emoji| emoji.name == name)) {
            Some(found) => found.id.clone(),
            None => id,
        }
    }

    fn react(&mut self, message: &str) {
        self.open_room();
        let id = self.emoji_id();
        let emoji = emoji(&self.host.string("emoji_name"), &id);
        if emoji.is_empty() || message.is_empty() {
            return;
        }
        kit::post(method::MESSAGES_REACT, json!({ "room": self.room, "message": message, "emoji": emoji, "add": true }));
    }

    fn chosen_server(&self) -> Option<String> {
        self.servers.iter().find(|(_, name, _)| *name == self.server).or(self.servers.first()).map(|(id, _, _)| id.clone())
    }

    /// The settings page: the original's three rows, an emoji picked from
    /// your servers by its picture (which fills Emoji Name and Emoji ID),
    /// then the port's own rows.
    fn page(&self) {
        let mut rows = vec![ui::row([ui::settings_form(&["find_in_server", "emoji_name", "emoji_id"])])];
        let mut pick = Vec::new();
        if self.servers.is_empty() {
            pick.push(ui::row([ui::muted("Your servers load here.")]));
        } else {
            let options: Vec<(String, String)> = self.servers.iter().map(|(_, name, icon)| (name.clone(), icon.clone())).collect();
            let server_name = if self.servers.iter().any(|(_, name, _)| *name == self.server) { self.server.clone() } else { options[0].0.clone() };
            pick.push(ui::row([ui::setting("Server", "", ui::picker_with_icons("server", "", &options, &server_name))]));
            match self.chosen_server().and_then(|server| self.emojis.get(&server)) {
                None => pick.push(ui::row([ui::muted("Its emoji load here.")])),
                Some(list) if list.is_empty() => pick.push(ui::row([ui::muted("This server has no custom emoji.")])),
                Some(list) => {
                    let options: Vec<(String, String)> = list.iter().take(OPTIONS).map(|emoji| (format!(":{}:", emoji.name), emoji.picture())).collect();
                    let chosen = options.iter().find(|(name, _)| *name == self.chosen).map(|(name, _)| name.clone()).unwrap_or_else(|| options[0].0.clone());
                    pick.push(ui::row([ui::setting_with("Emoji", "Fills Emoji Name and Emoji ID.", [
                        ui::picker_with_icons("emoji", "", &options, &chosen),
                        ui::small(ui::secondary("use", "Use")),
                    ])]));
                    if list.len() > OPTIONS {
                        pick.push(ui::row([ui::muted(&format!("{} more not shown: type the name and ID for those.", list.len() - OPTIONS))]));
                    }
                }
            }
        }
        rows.extend(ui::group("Pick from your servers", pick));
        rows.push(ui::row([ui::settings_form(&["label", "button"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn servers_answered(&mut self, answer: &HostReturn) {
        let HostReturn::Ok(Value::Array(servers)) = answer else { return };
        self.servers = servers
            .iter()
            .filter_map(|server| {
                let icon = server["icon"].as_str().filter(|icon| icon.starts_with("https://")).unwrap_or_default();
                Some((server["id"].as_str()?.to_owned(), server["name"].as_str()?.to_owned(), icon.to_owned()))
            })
            .collect();
        self.servers.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        self.ask_chosen();
    }

    /// Asks for the chosen server's emoji, when not known yet.
    fn ask_chosen(&mut self) {
        if let Some(server) = self.chosen_server() {
            self.server_emojis(&server);
        }
    }

    fn use_chosen(&mut self) {
        let Some(server) = self.chosen_server() else { return };
        let Some(list) = self.emojis.get(&server) else { return };
        let found = list.iter().find(|emoji| format!(":{}:", emoji.name) == self.chosen).or(list.first()).cloned();
        let Some(found) = found else { return };
        let _ = self.host.ask(method::SETTINGS_SET, json!({ "key": "emoji_name", "value": found.name }), "set");
        let _ = self.host.ask(method::SETTINGS_SET, json!({ "key": "emoji_id", "value": found.id }), "set");
        ui::toast(&format!("Husk reacts with :{}: now", found.name));
    }
}

impl Plugin for Husk {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.draw();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in &answers.replies {
            if tag == "servers" {
                self.servers_answered(answer);
                redraw = true;
            } else if let (Some(server), HostReturn::Ok(details)) = (tag.strip_prefix("details:"), answer) {
                self.emojis.insert(server.to_owned(), emojis_of(details));
                redraw = true;
            }
        }
        if answers.touched() {
            self.draw();
            redraw = true;
        }
        if redraw {
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
            // Find In Server's emoji are read now, so a click finds them kept.
            if self.host.boolean("find_in_server")
                && let Some((server, _)) = kit::text::room_parts(&self.room).filter(|(server, _)| *server != "@me")
            {
                let server = server.to_owned();
                self.server_emojis(&server);
            }
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { id, subject, .. } if id == "react" => self.react(&subject),
            Input::Menu { action, target } if action == "husk" => self.react(&target),
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                match id.as_str() {
                    "#opened" => {
                        if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), "servers") {
                            self.servers_answered(&answer);
                        }
                    }
                    "server" => {
                        self.server = value;
                        self.chosen.clear();
                        self.ask_chosen();
                    }
                    "emoji" => {
                        self.chosen = value;
                        return;
                    }
                    "use" => self.use_chosen(),
                    _ => return,
                }
                self.page();
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Husk);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_emoji_as_discord_writes_it() {
        assert_eq!(emoji("husk", "123"), "husk:123");
        assert_eq!(emoji(":husk:", " 123 "), "husk:123");
        assert_eq!(emoji("🗿", ""), "🗿");
    }

    #[test]
    fn a_servers_emoji() {
        let list = emojis_of(&json!({ "emojis": [
            { "id": "1", "name": "husk", "animated": false, "url": "x", "available": true },
            { "id": "2", "name": "gone", "animated": true, "url": "x", "available": false }
        ] }));
        assert_eq!(list, vec![Emoji { id: "1".into(), name: "husk".into(), animated: false }]);
        assert_eq!(list[0].picture(), "https://cdn.discordapp.com/emojis/1.png?size=48");
    }
}
