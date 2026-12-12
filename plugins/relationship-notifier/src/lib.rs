//! Relationship Notifier: says when a friend or a request goes.
//!
//! Re-implemented from the behaviour of Vencord's RelationshipNotifier
//! (GPL-3.0); no code of it is used. Yapfast sends the friends list's changes
//! and the server and group lists', each with a name.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Notifier {
    host: Host,
    names: HashMap<String, String>,
    avatars: HashMap<String, String>,
    /// Who the toast on screen is about, which a click on it opens.
    shown: String,
    /// The lists as Yapfast answered them this time, for Offline Removals:
    /// `None` until answered.
    friends_now: Option<BTreeMap<String, Known>>,
    servers_now: Option<BTreeMap<String, Known>>,
    /// Whether this start's lists are compared with the kept ones yet.
    compared: bool,
    /// Minutes the local clock is ahead of UTC, for the log's times.
    offset: i64,
}

/// One change in the log: when, the words, and the picture told with it
/// (the person's avatar, round, or the server's or group's icon). Older
/// versions kept only when and the words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Logged {
    Pictured(u64, String, String, bool),
    Plain(u64, String),
}

impl Logged {
    pub fn parts(&self) -> (u64, &str, &str, bool) {
        match self {
            Logged::Pictured(at, words, picture, round) => (*at, words, picture, *round),
            Logged::Plain(at, words) => (*at, words, "", true),
        }
    }
}

/// `at` (milliseconds since 1970) as the local time of day, `HH:MM`.
pub fn time_of_day(at: u64, offset_minutes: i64) -> String {
    let minutes = ((at / 1000) as i64 / 60 + offset_minutes).rem_euclid(1440);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// A friend or a server as last seen: its name and picture.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Known {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
}

/// What Offline Removals keeps between starts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub friends: BTreeMap<String, Known>,
    pub servers: BTreeMap<String, Known>,
}

/// The most log entries /relationships shows.
const SHOWN: usize = 250;

/// Wait after starting before the lists are read: Yapfast loads them first.
const SETTLE_MS: u64 = 20_000;

/// `people.friends` or `servers.list` as id to name and picture.
pub fn known(answer: &HostReturn, picture: &str) -> Option<BTreeMap<String, Known>> {
    let HostReturn::Ok(Value::Array(items)) = answer else { return None };
    Some(
        items
            .iter()
            .filter_map(|item| {
                let id = item["id"].as_str()?;
                let name = item["display_name"].as_str().or(item["name"].as_str()).unwrap_or(id).to_owned();
                let picture = item[picture].as_str().filter(|p| p.starts_with("https://")).unwrap_or_default().to_owned();
                Some((id.to_owned(), Known { name, picture }))
            })
            .collect(),
    )
}

/// The ones in `before` and not in `now`, when `now` looks loaded: an empty
/// list after a full one is Yapfast not having it yet, not everyone gone.
pub fn gone<'a>(before: &'a BTreeMap<String, Known>, now: &BTreeMap<String, Known>) -> Vec<&'a Known> {
    if now.is_empty() {
        return Vec::new();
    }
    before.iter().filter(|(id, _)| !now.contains_key(*id)).map(|(_, known)| known).collect()
}

/// The setting and the words for one change, `{user}` to fill.
pub fn what(kind: &str, payload: &yapfast_pdk::json::Value) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        // The original's words.
        "relationship_remove" if payload["was"] == "friend" => ("friend_removed", "{user} removed you as a friend."),
        "relationship_remove" => ("request_gone", "A friend request from {user} has been removed."),
        "server_remove" => ("server_gone", "You were removed from the server {user}."),
        "group_dm_remove" => ("group_gone", "You were removed from the group {user}."),
        // The port's own, in the same voice.
        "relationship_add" => ("friend_added", "{user} is your friend now."),
        "relationship_request" if payload["incoming"] == true => ("request_in", "{user} sent you a friend request."),
        _ => return None,
    })
}

impl Notifier {
    /// Tells of a change as the original does: a notification with the
    /// person's avatar or the server's icon, which opens the person's profile
    /// when clicked, and a notice at the top as well when asked for.
    fn tell(&mut self, words: String, at: u64, picture: &str, person: &str) {
        let how = self.host.string("how");
        if how == "notify" || how == "both" {
            kit::post(method::NOTIFY_SEND, json!({ "text": words }));
        }
        let picture = if picture.starts_with("https://") { picture } else { "" };
        // A person's avatar is round; a server's or group's icon is not.
        let round = !person.is_empty();
        if how == "toast" || how == "both" {
            let mut row = if person.is_empty() {
                ui::list_row(picture, &words, "", false, [])
            } else {
                ui::list_choice("profile", picture, &words, "", true, false)
            };
            // As Yapfast's own lists: a 40 px picture, round for a person,
            // its box always there (the initial until it loads).
            row["width"] = json!(40);
            row["round"] = json!(round);
            self.shown = person.to_owned();
            ui::set_slot("toast", ui::tree([ui::row([row])]));
        }
        if self.host.boolean("notices") {
            ui::notice(&words);
        }
        let keep = self.host.integer("keep").clamp(0, 1000) as usize;
        if keep > 0 {
            let mut log: Vec<Logged> = self.host.get("log").unwrap_or_default();
            log.push(Logged::Pictured(at, words, picture.to_owned(), round));
            let over = log.len().saturating_sub(keep);
            log.drain(..over);
            self.host.put("log", &log);
        }
    }

    fn name(&self, person: &str) -> String {
        self.names.get(person).cloned().unwrap_or_else(|| format!("User {person}"))
    }
}

impl Notifier {
    /// A call whose answer may come now or in a later batch; either way it
    /// reaches [`Self::reply`].
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        let mut parts = tag.splitn(3, '|');
        let (Some(person), Some(words), Some(at)) = (parts.next(), parts.next(), parts.next()) else { return };
        if let HostReturn::Ok(value) = answer {
            if let Some(name) = value["display_name"].as_str().or(value["name"].as_str()) {
                self.names.insert(person.to_owned(), name.to_owned());
            }
            if let Some(avatar) = value["avatar"].as_str() {
                self.avatars.insert(person.to_owned(), avatar.to_owned());
            }
        }
        let line = words.replace("{user}", &self.name(person));
        let avatar = self.avatars.get(person).cloned().unwrap_or_default();
        self.tell(line, at.parse().unwrap_or(0), &avatar, person);
    }
}

impl Notifier {
    /// The settings page: Vencord's rows in its order, then the port's own.
    fn page(&self) {
        let mut rows = ui::group("General", [ui::row([ui::settings_form(&["notices", "offline_removals", "how", "keep"])])]);
        rows.extend(ui::group("Removed", [ui::row([ui::settings_form(&["friend_removed", "request_gone", "server_gone", "group_gone"])])]));
        rows.extend(ui::group("Added", [ui::row([ui::settings_form(&["friend_added", "request_in"])])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// Reads the friends and servers lists, for Offline Removals.
    fn read_lists(&mut self) {
        self.friends_now = None;
        self.servers_now = None;
        for (method, tag) in [(method::PEOPLE_FRIENDS, "snap.friends"), (method::SERVERS_LIST, "snap.servers")] {
            if let Some(answer) = self.host.ask(method, json!({}), tag) {
                self.listed(tag, &answer);
            }
        }
    }

    /// One list answered; with both, the first time this start, what went
    /// while Yapfast was closed is told, and the lists are kept.
    fn listed(&mut self, tag: &str, answer: &HostReturn) {
        match tag {
            "snap.friends" => self.friends_now = Some(known(answer, "avatar").unwrap_or_default()),
            "snap.servers" => self.servers_now = Some(known(answer, "icon").unwrap_or_default()),
            _ => return,
        }
        let (Some(friends), Some(servers)) = (self.friends_now.clone(), self.servers_now.clone()) else { return };
        let before: Snapshot = self.host.get("snapshot").unwrap_or_default();
        if !self.compared {
            self.compared = true;
            if self.host.boolean("offline_removals") {
                if self.host.boolean("friend_removed") {
                    for friend in gone(&before.friends, &friends) {
                        self.tell(format!("You are no longer friends with {}.", friend.name), kit::now_ms(), &friend.picture, "");
                    }
                }
                if self.host.boolean("server_gone") {
                    for server in gone(&before.servers, &servers) {
                        self.tell(format!("You are no longer in the server {}.", server.name), kit::now_ms(), &server.picture, "");
                    }
                }
            }
        }
        // A list Yapfast hadn't loaded keeps what was kept.
        let friends = if friends.is_empty() { before.friends } else { friends };
        let servers = if servers.is_empty() { before.servers } else { servers };
        self.host.put("snapshot", &Snapshot { friends, servers });
    }
}

impl Plugin for Notifier {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.page();
        if let Some(HostReturn::Ok(value)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
        kit::post(method::TIMERS_AFTER, json!({ "interval_ms": SETTLE_MS, "tag": "offline" }));
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "offline" {
            self.read_lists();
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            if tag.starts_with("snap.") {
                self.listed(&tag, &answer);
            } else if tag == "locale" {
                if let HostReturn::Ok(value) = &answer {
                    self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
                }
            } else {
                self.reply(tag, answer);
            }
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        // What changed now is told now: the kept lists follow, so the next
        // start doesn't tell it again.
        if self.compared {
            self.read_lists();
        }
        let Some((setting, words)) = what(&event.kind().to_string(), event.payload()) else {
            return Ok(());
        };
        if !self.host.boolean(setting) {
            return Ok(());
        }
        let payload = event.payload();
        let person = payload["person"].as_str().unwrap_or_default().to_owned();
        if let Some(picture) = payload["avatar"].as_str().filter(|_| !person.is_empty()) {
            self.avatars.insert(person.clone(), picture.to_owned());
        }
        // Yapfast names the person, the server or the group in the event.
        if let Some(name) = payload["name"].as_str().filter(|name| !name.is_empty()) {
            if !person.is_empty() {
                self.names.insert(person.clone(), name.to_owned());
            }
            let picture = payload["icon"].as_str().map(str::to_owned).or_else(|| self.avatars.get(&person).cloned()).unwrap_or_default();
            let line = words.replace("{user}", name);
            self.tell(line, event.at(), &picture, &person);
            return Ok(());
        }
        if self.names.contains_key(&person) {
            let line = words.replace("{user}", &self.name(&person));
            let avatar = self.avatars.get(&person).cloned().unwrap_or_default();
            self.tell(line, event.at(), &avatar, &person);
        } else {
            let tag = format!("{person}|{words}|{}", event.at());
            self.ask(method::PEOPLE_GET, json!({ "person": person }), &tag);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, .. } = &input
            && slot == "settings.page"
        {
            if id == "#opened" {
                self.page();
            }
            return;
        }
        if let Input::Widget { id, .. } = input
            && id == "profile"
            && !self.shown.is_empty()
        {
            let _ = ui::open_profile(&self.shown, None);
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        if command.name == "relationships-clear" {
            self.host.remove("log");
            return Ok(Reply::notice("Cleared the log"));
        }
        let log: Vec<Logged> = self.host.get("log").unwrap_or_default();
        let mut rows = vec![ui::row([ui::title("Friends and servers lately")])];
        if log.is_empty() {
            rows.push(ui::row([ui::empty_state(
                "users",
                "Nothing has happened yet",
                "Friends, requests, servers and groups you lose show up here.",
            )]));
        } else {
            // All that is kept (Log entries kept), up to a long dialog's worth.
            let said = if log.len() > SHOWN {
                format!("The newest {SHOWN} of {}, newest first. /relationships-clear forgets them.", log.len())
            } else {
                "The newest first. /relationships-clear forgets them.".to_owned()
            };
            rows.push(ui::row([ui::muted(&said)]));
            // Each as the toast was: its picture (the initial when there is
            // none), the words, and the time it happened under them.
            rows.extend(log.iter().rev().take(SHOWN).map(|entry| {
                let (at, words, picture, round) = entry.parts();
                let mut row = ui::list_row(picture, words, &time_of_day(at, self.offset), round, []);
                row["width"] = json!(32);
                ui::row([row])
            }));
        }
        ui::dialog(ui::tree(rows));
        Ok(Reply::None)
    }
}

yapfast_plugin!(Notifier);

#[cfg(test)]
mod offline_tests {
    use super::*;

    fn list(ids: &[&str]) -> BTreeMap<String, Known> {
        ids.iter().map(|id| (id.to_string(), Known { name: format!("n{id}"), picture: String::new() })).collect()
    }

    #[test]
    fn what_went_while_closed() {
        let gone_now: Vec<String> = gone(&list(&["1", "2"]), &list(&["2", "3"])).iter().map(|k| k.name.clone()).collect();
        assert_eq!(gone_now, vec!["n1"]);
        assert!(gone(&list(&["1"]), &list(&[])).is_empty(), "an empty list isn't everyone gone");
        let read = known(&HostReturn::Ok(json!([{ "id": "5", "name": "ada", "avatar": "https://cdn.discordapp.com/a.png" }])), "avatar").unwrap();
        assert_eq!(read["5"], Known { name: "ada".into(), picture: "https://cdn.discordapp.com/a.png".into() });
    }

    #[test]
    fn older_logs_still_read_and_times_are_local() {
        let old: Vec<Logged> = yapfast_pdk::json::from_value(json!([[5, "cy left."], [6, "bo left.", "https://x/a.png", true]])).unwrap();
        assert_eq!(old[0].parts(), (5, "cy left.", "", true));
        assert_eq!(old[1].parts(), (6, "bo left.", "https://x/a.png", true));
        assert_eq!(time_of_day(3_723_000, 60), "02:02");
        assert_eq!(time_of_day(0, -30), "23:30");
    }
}
