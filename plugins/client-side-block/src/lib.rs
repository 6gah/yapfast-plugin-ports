//! Client Side Block: hide what chosen people write, on this screen only.
//!
//! Re-implemented from the behaviour of Equicord's ClientSideBlock (GPL-3.0);
//! no code of it is used. A row is hidden by answering its decoration with
//! `hide`, which needs `messages.filter`.

mod servers;

use std::collections::BTreeMap;

use kit::{Decorate, DecorateRequest, Decoration, Host, people, settings, text, ui};
use servers::Servers;
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

struct Block {
    host: Host,
    /// The original's Users To Block, picked by name with their avatars;
    /// a person's menu adds and removes too.
    users: people::Picker,
    /// Guild Black List and Guild White List, as lists picked by name.
    off: Vec<String>,
    only: Vec<String>,
    servers: Servers,
}

impl Default for Block {
    fn default() -> Self {
        Block {
            host: Host::default(),
            users: people::Picker::named("blocked").fixed(false).labels(people::Labels {
                list: "Users To Block".into(),
                empty_except: "Nobody yet. Add someone here or from their menu's Hide this person.".into(),
                ..people::Labels::default()
            }),
            off: Vec::new(),
            only: Vec::new(),
            servers: Servers::default(),
        }
    }
}

/// Snowflakes in a typed list, in whatever separates them.
pub fn ids(list: &str) -> Vec<String> {
    list.split(|c: char| !c.is_ascii_digit())
        .filter(|part| text::is_snowflake(part))
        .map(str::to_owned)
        .collect()
}

impl Block {
    /// Older versions' typed Users To Block and the people hidden from
    /// their menu, moved into the list once.
    fn migrate(&mut self) {
        settings::migrate(&mut self.host, "users", "blocked", |old| {
            let people: Vec<_> = ids(old.as_str()?).into_iter().map(|id| yapfast_pdk::json::json!({ "id": id, "name": "" })).collect();
            Some(yapfast_pdk::json::json!({ "allow": false, "people": people }))
        });
        self.users.load(&self.host);
        if let Some(menu) = self.host.get::<BTreeMap<String, String>>("hidden") {
            for id in menu.keys() {
                self.users.add_from_menu(&mut self.host, id, "");
            }
            self.host.remove("hidden");
        }
    }

    fn hidden(&mut self, person: &str) -> bool {
        let Some(id) = text::discord_id(person) else { return false };
        self.users.listed(id)
    }

    fn here(&self, room: &str) -> bool {
        match text::room_parts(room) {
            Some(("@me", _)) => self.host.boolean("dms"),
            Some((server, _)) => !self.off.iter().any(|id| id == server) && (self.only.is_empty() || self.only.iter().any(|id| id == server)),
            None => true,
        }
    }

    fn read_lists(&mut self) {
        self.off = ids(&self.host.string("servers_off"));
        self.only = ids(&self.host.string("servers_only"));
    }

    /// The settings page: the original's rows in its order, the guild lists
    /// picked by name with their icons, then the port's DM switch.
    fn page(&self) {
        let mut rows = self.users.rows("Their messages are hidden, on this screen only.");
        rows.extend(self.servers.rows("off", "Guild Black List", "Guilds to disable functionality in.", "None yet.", &self.off));
        rows.extend(self.servers.rows("only", "Guild White List", "Guilds to enable functionality in. Empty works in every server.", "None yet, so it works in every server.", &self.only));
        rows.push(ui::row([ui::settings_form(&["dms"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }


}

impl Decorate for Block {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if request.own || !self.hidden(&request.author) || !self.here(&request.room) {
            return None;
        }
        Decoration { hide: true, ..Decoration::default() }.into_answer()
    }
}

impl Plugin for Block {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A decoration has 16 ms: what it reads is read now, in activate's two seconds.
        self.host.read_all();
        self.migrate();
        self.read_lists();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in &answers.replies {
            redraw |= self.users.answered(tag, answer);
            if tag == servers::SERVERS_TAG && self.servers.servers_answered(answer) {
                redraw = true;
            }
        }
        if answers.touched() {
            self.read_lists();
            kit::redecorate();
            redraw = true;
        }
        if redraw {
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.users.refresh(&mut self.host);
                    self.servers.refresh(&mut self.host);
                    return self.page();
                }
                if self.users.input(&mut self.host, &id, &value) {
                    kit::redecorate();
                    return self.page();
                }
                if self.users.take_redraw() {
                    return self.page();
                }
                for (list, key) in [("off", "servers_off"), ("only", "servers_only")] {
                    let taken = if list == "off" { self.off.clone() } else { self.only.clone() };
                    if let Some(changed) = self.servers.input(list, &id, &value, &taken) {
                        servers::store(&mut self.host, key, &changed);
                        if list == "off" { self.off = changed } else { self.only = changed }
                        kit::redecorate();
                        return self.page();
                    }
                }
                if self.servers.take_redraw() {
                    self.page();
                }
            }
            Input::Menu { action, target } => {
                let Some(id) = text::discord_id(&target).map(str::to_owned) else { return };
                // One "Hide or show this person" row: hides someone shown,
                // shows someone hidden ("hide"/"show" are the older rows).
                let hide = match action.as_str() {
                    "toggle" => !self.users.people.listed(&id),
                    "hide" => true,
                    "show" => false,
                    _ => return,
                };
                let known = |people: &people::People| people.people.iter().find(|person| person.id == id && !person.name.is_empty()).map(|person| person.name.clone());
                let before = known(&self.users.people);
                let changed = if hide { self.users.add_from_menu(&mut self.host, &id, "") } else { self.users.remove(&mut self.host, &id) };
                if changed && action == "toggle" {
                    let name = known(&self.users.people).or(before).unwrap_or_else(|| format!("User {id}"));
                    ui::toast(&if hide { format!("{name} is hidden now") } else { format!("{name} shows again") });
                }
                if changed {
                    kit::redecorate();
                    self.page();
                }
            }
            _ => {}
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, _command: Command) -> Result<Reply> {
        let people = &self.users.people.people;
        if people.is_empty() {
            return Ok(Reply::notice("Nobody is hidden"));
        }
        let names: Vec<String> = people.iter().map(|person| if person.name.is_empty() { person.id.clone() } else { person.name.clone() }).collect();
        Ok(Reply::notice(format!("Hidden: {}", names.join(", "))))
    }
}

yapfast_plugin!(Block);
kit::export!(decorate: Block);

#[cfg(test)]
mod tests {
    use super::ids;

    #[test]
    fn ids_come_out_of_any_list() {
        assert_eq!(ids("123456789012345678, 223456789012345678\n323456789012345678; x 5"), vec!["123456789012345678", "223456789012345678", "323456789012345678"]);
        assert!(ids("").is_empty());
    }
}
