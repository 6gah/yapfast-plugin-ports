//! I Remember You: a local list of the people and places you talk with.
//!
//! Re-implemented from the behaviour of Equicord's IRememberYou (GPL-3.0); no
//! code of it is used. Yapfast has no read of a server's member list or of
//! your server list, so the plugin remembers what it sees: people who write in
//! the conversations you open or receive, and the conversations themselves.

use std::collections::BTreeMap;

use kit::text::{is_dm, room_parts};
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SHOWN: usize = 30;
/// People drawn in the groups, so the page stays inside its 256 cells.
const GROUPED: usize = 150;

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Person {
    pub name: String,
    pub display: String,
    pub bot: bool,
    pub first: u64,
    pub last: u64,
    pub count: u64,
    /// The last conversation they were seen in.
    pub room: String,
    /// Their avatar's address, when Yapfast gave one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub avatar: String,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Place {
    pub name: String,
    pub dm: bool,
    pub last: u64,
    pub count: u64,
}

#[derive(Default)]
struct Remember {
    host: Host,
    people: BTreeMap<String, Person>,
    places: BTreeMap<String, Place>,
    loaded: bool,
    dirty: bool,
    search: String,
    /// Forget everything was clicked once and waits for the second click.
    confirming: bool,
    /// Server names by id, from `servers.list`, for the groups' headings.
    servers: BTreeMap<String, String>,
}

/// `YYYY-MM-DD` from Unix milliseconds.
pub fn day(ms: u64) -> String {
    let days = (ms / 86_400_000) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let date = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", year + i64::from(month <= 2), month, date)
}

impl Remember {
    fn load(&mut self) {
        if !self.loaded {
            self.people = self.host.get("people").unwrap_or_default();
            self.places = self.host.get("places").unwrap_or_default();
            self.loaded = true;
        }
    }

    fn save(&mut self) {
        if self.dirty {
            self.host.put("people", &self.people);
            self.host.put("places", &self.places);
            self.dirty = false;
        }
        self.page();
    }

    fn see(&mut self, room: &str, at: u64, who: Option<(String, String, String, bool, String)>, room_name: &str) {
        self.load();
        let dm = is_dm(room);
        if self.host.boolean("dms_only") && !dm {
            return;
        }
        if let Some((id, name, display, bot, avatar)) = who
            && (!bot || self.host.boolean("bots"))
        {
            let person = self.people.entry(id).or_default();
            if person.first == 0 {
                person.first = at;
            }
            person.name = name;
            person.display = display;
            person.bot = bot;
            person.last = at;
            person.count += 1;
            person.room = room.to_owned();
            if !avatar.is_empty() {
                person.avatar = avatar;
            }
        }
        if self.host.boolean("places") && !room.is_empty() {
            let place = self.places.entry(room.to_owned()).or_default();
            if !room_name.is_empty() {
                place.name = room_name.to_owned();
            }
            place.dm = dm;
            place.last = at;
            place.count += 1;
        }
        let most = self.host.integer("most").max(100) as usize;
        while self.people.len() > most {
            let oldest = self.people.iter().min_by_key(|(_, p)| p.last).map(|(id, _)| id.clone());
            match oldest {
                Some(id) => self.people.remove(&id),
                None => break,
            };
        }
        if !self.dirty {
            self.dirty = true;
            let _ = timers::after(20_000, "save");
        }
    }

    fn matching(&self) -> Vec<(&String, &Person)> {
        let search = self.search.trim().to_lowercase();
        let mut found: Vec<_> = self
            .people
            .iter()
            .filter(|(id, p)| {
                search.is_empty() || id.contains(&search) || p.name.to_lowercase().contains(&search) || p.display.to_lowercase().contains(&search)
            })
            .collect();
        found.sort_by(|a, b| b.1.last.cmp(&a.1.last));
        found
    }

    /// One remembered person as the original's user row: the avatar, their
    /// tag with "username, updated at" as its tooltip, and the ID under it.
    /// A click copies the ID, as a click on the original's ID does; the
    /// profile button at the end is its View profile.
    fn person_row(&self, id: &str, p: &Person) -> Value {
        let mut row = ui::list_row(&p.avatar, &p.name, id, true, [ui::small(ui::icon_button(&format!("profile.{id}"), "user", "View profile"))]);
        row["id"] = json!(format!("copy-user.{id}"));
        let username = if p.display.is_empty() { p.name.as_str() } else { p.display.as_str() };
        ui::tip(row, &format!("{username}, updated at {}", day(p.last)))
    }

    /// The server (or `dm`) a person was last seen in.
    fn group_of(&self, p: &Person) -> String {
        match room_parts(&p.room) {
            Some((server, _)) if server != "@me" => server.to_owned(),
            _ => "dm".to_owned(),
        }
    }

    /// Every group, the biggest first: its name ("Direct Messages", or the
    /// server's with its ID), then its people two to a row, newest first, up
    /// to `room` people in all.
    fn grouped(&self, people: Vec<(&String, &Person)>, mut room: usize) -> Vec<Value> {
        let mut groups: BTreeMap<String, Vec<(&String, &Person)>> = BTreeMap::new();
        for (id, p) in people {
            groups.entry(self.group_of(p)).or_default().push((id, p));
        }
        let mut groups: Vec<(String, Vec<(&String, &Person)>)> = groups.into_iter().collect();
        groups.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
        let mut tree = Vec::new();
        for (group, mut people) in groups {
            if room == 0 {
                tree.push(ui::row([ui::muted("More are kept than this shows: search for them, or export them all.")]));
                break;
            }
            people.sort_by(|a, b| b.1.last.cmp(&a.1.last));
            if group == "dm" {
                tree.push(ui::row([ui::heading("Direct Messages")]));
            } else {
                let name = self.servers.get(&group).cloned().unwrap_or_else(|| format!("Server {group}"));
                // The "(id)" copies the server's ID, as the original's does.
                tree.push(ui::row([ui::heading(&name), ui::link(&format!("copy-server.{group}"), &format!("({group})"))]));
            }
            let cells: Vec<Value> = people.iter().take(room).map(|(id, p)| self.person_row(id, p)).collect();
            room -= cells.len();
            tree.push(ui::row([ui::grid(2, cells)]));
        }
        tree
    }

    fn page(&self) {
        let mut tree = vec![
            ui::row([ui::text("Provides a list of users who wrote in the conversations you opened or received, grouped by the server they were last seen in")]),
            ui::row([ui::input("search", "Filter by tag, username", &self.search)]),
        ];
        // Search results under the field while something is typed.
        if !self.search.trim().is_empty() {
            let found = self.matching();
            let cells: Vec<Value> = found.iter().take(SHOWN).map(|(id, p)| self.person_row(id, p)).collect();
            if !cells.is_empty() {
                tree.push(ui::row([ui::grid(2, cells)]));
            }
            if found.len() > SHOWN {
                tree.push(ui::row([ui::muted(&format!("{} more: type more to narrow it down.", found.len() - SHOWN))]));
            }
        }
        let people: Vec<(&String, &Person)> = self.people.iter().collect();
        if people.is_empty() {
            tree.push(ui::row([ui::text("It's empty right now")]));
        }
        tree.extend(self.grouped(people, GROUPED));
        // The port's own: export, forget and its settings.
        let mut data = vec![ui::row([ui::setting("Export", "Saves everyone and every conversation to a JSON file.", ui::small(ui::secondary("export", "Export to a file")))])];
        if self.confirming {
            data.push(ui::row([ui::setting_with("Forget everyone and every conversation?", "This can't be undone.", [
                ui::small(ui::secondary("keep", "Keep them")),
                ui::small(ui::danger("forget", "Forget everything")),
            ])]));
        } else {
            data.push(ui::row([ui::setting("Forget everything", "Clears every person and conversation kept here.", ui::small(ui::secondary("forget", "Forget")))]));
        }
        tree.extend(ui::group("Your data", data));
        tree.push(ui::row([ui::settings_form(&[])]));
        ui::set_slot("settings.page", ui::tree(tree));
    }

    /// `servers.list`'s answer: the groups' names.
    fn servers_answered(&mut self, answer: &HostReturn) -> bool {
        let HostReturn::Ok(Value::Array(servers)) = answer else { return false };
        for server in servers {
            if let (Some(id), Some(name)) = (server["id"].as_str(), server["name"].as_str()) {
                self.servers.insert(id.to_owned(), name.to_owned());
            }
        }
        true
    }

    fn export(&self) {
        let people: Vec<_> = self
            .people
            .iter()
            .map(|(id, p)| json!({ "id": id, "name": p.name, "display_name": p.display, "bot": p.bot, "first_seen": p.first, "last_seen": p.last, "messages_seen": p.count, "last_conversation": p.room }))
            .collect();
        let places: Vec<_> = self.places.iter().map(|(id, p)| json!({ "id": id, "name": p.name, "dm": p.dm, "last_seen": p.last, "messages_seen": p.count })).collect();
        let text = yapfast_pdk::json::to_string_pretty(&json!({ "people": people, "conversations": places })).unwrap_or_default();
        kit::post("files.save", json!({ "name": "i-remember-you.json", "text": text }));
    }

    /// Copies an ID with the original's toast, or says why it couldn't.
    fn copy(&mut self, id: &str, said: &str) {
        match self.host.ask(method::CLIPBOARD_WRITE, json!({ "text": id }), "copy") {
            Some(HostReturn::Denied { reason }) => ui::toast(&format!("Couldn't copy: {reason}")),
            Some(HostReturn::Error { message }) => ui::toast(&format!("Couldn't copy: {message}")),
            _ => ui::toast(said),
        }
    }

    fn forget(&mut self) {
        self.people.clear();
        self.places.clear();
        self.host.remove("people");
        self.host.remove("places");
        self.dirty = false;
        self.confirming = false;
        self.page();
    }
}

impl Plugin for Remember {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.load();
        if let Some(answer) = self.host.ask("servers.list", json!({}), "servers") {
            self.servers_answered(&answer);
        }
        self.page();
        Ok(())
    }

    fn deactivate(&mut self, _ctx: &Context<'_>) -> Result<Option<String>> {
        self.save();
        Ok(None)
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            if tag == "servers" && self.servers_answered(answer) {
                self.page();
            }
            if tag == "copy"
                && let HostReturn::Denied { reason: why } | HostReturn::Error { message: why } = answer
            {
                ui::toast(&format!("Couldn't copy: {why}"));
            }
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "save" {
            self.save();
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::MessageCreate(_) => {
                let Some(message) = event.message() else { return Ok(()) };
                let who = (!message.author.own).then(|| {
                    (
                        message.author.id.clone(),
                        message.author.name.clone(),
                        message.author.display_name.clone().unwrap_or_default(),
                        message.author.bot,
                        message.author.avatar.clone().filter(|avatar| avatar.starts_with("https://")).unwrap_or_default(),
                    )
                });
                self.see(&message.room, event.at(), who, "");
            }
            Event::RoomSelected(_) => {
                if let (Some(room), Some(view)) = (event.room(), event.room_view())
                    && room_parts(room).is_some()
                {
                    self.load();
                    if self.host.boolean("places") && (!self.host.boolean("dms_only") || is_dm(room)) {
                        let place = self.places.entry(room.to_owned()).or_default();
                        place.name = view.name;
                        place.dm = is_dm(room);
                        place.last = event.at();
                        self.dirty = true;
                        let _ = timers::after(20_000, "save");
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.load();
        if let Input::Widget { slot, id, value, .. } = input {
            match id.as_str() {
                "search" if slot == "settings.page" => {
                    self.search = value;
                    self.page();
                }
                "export" => self.export(),
                _ if id.starts_with("profile.") => {
                    let _ = ui::open_profile(id.trim_start_matches("profile."), None);
                }
                _ if id.starts_with("copy-user.") => self.copy(id.trim_start_matches("copy-user."), "User ID copied to clipboard"),
                _ if id.starts_with("copy-server.") => self.copy(id.trim_start_matches("copy-server."), "Server ID copied to clipboard"),
                // The button asks first; the second click forgets.
                "forget" if !self.confirming => {
                    self.confirming = true;
                    self.page();
                }
                "forget" => self.forget(),
                "keep" => {
                    self.confirming = false;
                    self.page();
                }
                _ => {}
            }
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        self.load();
        if command.name == "remember-forget" {
            self.forget();
            return Ok(Reply::notice("Forgot everyone and every conversation"));
        }
        self.search = command.string("search").unwrap_or_default().to_owned();
        self.page();
        let found = self.matching();
        let mut rows = vec![ui::row([ui::title("I Remember You")])];
        if found.is_empty() {
            rows.push(ui::row([ui::text("It's empty right now")]));
        } else {
            // Grouped as the page is: Direct Messages, then each server.
            rows.extend(self.grouped(found, 15));
        }
        ui::dialog(ui::tree(rows));
        Ok(Reply::None)
    }
}

yapfast_plugin!(Remember);

#[cfg(test)]
mod tests {
    #[test]
    fn days() {
        assert_eq!(super::day(0), "1970-01-01");
        assert_eq!(super::day(1_767_225_600_000), "2026-01-01");
        assert_eq!(super::day(951_782_400_000), "2000-02-29");
    }
}
