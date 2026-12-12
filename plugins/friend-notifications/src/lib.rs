//! Friend Notifications: says when chosen people's status changes.
//!
//! Re-implemented from the behaviour of BetterDiscord's FriendNotifications;
//! no code of it is used. Yapfast sends `presence` for the people of the
//! conversation's member list and for friends wherever they are, named.

use std::collections::{BTreeMap, HashMap};

use kit::text::fill;
use kit::{Host, field, flag, form, people, settings, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

struct Friends {
    host: Host,
    /// The people told about, picked by name with their avatars.
    people: people::Picker,
    names: HashMap<String, String>,
    /// Avatars (`https://` addresses) by person, as presence and `people.get` name them.
    avatars: HashMap<String, String>,
    last: HashMap<String, u64>,
    /// The last changes told: when, who, and the words.
    recent: Vec<(u64, String, String)>,
    /// Minutes the local clock is ahead of UTC, for the timelog.
    offset: i64,
}

/// The page's sections of the manifest's rows.
const SECTIONS: &[(&str, &[&str])] = &[
    ("Who", &["friends_anywhere", "everyone"]),
    ("Statuses", &["online", "idle", "dnd", "offline"]),
    ("Notification", &["how", "words", "show_timestamp", "quiet", "toast_seconds"]),
    ("Message per status", &["words_online", "words_idle", "words_dnd", "words_offline"]),
];

impl Default for Friends {
    fn default() -> Self {
        Friends {
            host: Host::default(),
            people: people::Picker::named("observed").fixed(true).labels(people::Labels {
                list: "People".into(),
                empty_only: "Nobody yet. Add someone here or from their menu's Notify me of their status.".into(),
                ..people::Labels::default()
            }),
            names: HashMap::new(),
            avatars: HashMap::new(),
            last: HashMap::new(),
            recent: Vec::new(),
            offset: 0,
        }
    }
}

/// The notification's words: BetterDiscord's `$user` and `$status`, and the
/// older `{user}` and `{status}`. As the original's, a quote either side of
/// a placeholder goes with it ("changed status to '$status'" says "changed
/// status to idle").
pub fn words_for(template: &str, user: &str, status: &str) -> String {
    let mut words = template.to_owned();
    for (name, value) in [("$user", user), ("$status", status)] {
        for quoted in [format!("'{name}'"), format!("'{name}"), format!("{name}'")] {
            words = words.replace(&quoted, name);
        }
        words = words.replace(name, value);
    }
    fill(&words, &[("user", user), ("status", status)])
}

/// `at` (milliseconds since 1970) as the local time of day, `[HH:MM:SS]`.
pub fn clock(at: u64, offset_minutes: i64) -> String {
    format!("[{}]", time_of_day(at, offset_minutes))
}

/// `at` as the local time of day, `HH:MM:SS`.
pub fn time_of_day(at: u64, offset_minutes: i64) -> String {
    let seconds = (at / 1000) as i64 + offset_minutes * 60;
    let day = seconds.rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", day / 3600, day % 3600 / 60, day % 60)
}

/// The words a status is said with.
pub fn status_words(status: &str) -> &str {
    match status {
        "online" => "online",
        "idle" => "idle",
        "dnd" => "do not disturb",
        "offline" => "offline",
        other => other,
    }
}

impl Friends {
    fn remember_avatar(&mut self, person: &str, value: &yapfast_pdk::json::Value) {
        if let Some(avatar) = value["avatar"].as_str().filter(|avatar| avatar.starts_with("https://")) {
            if self.avatars.len() > 400 {
                self.avatars.clear();
            }
            self.avatars.insert(person.to_owned(), avatar.to_owned());
        }
    }

    /// The people listed, with the name each was given.
    fn listed(&self) -> BTreeMap<String, String> {
        self.people.people.people.iter().map(|person| (person.id.clone(), person.name.clone())).collect()
    }

    /// Older versions' People rows (on ones) and menu picks, moved into the
    /// list once.
    fn migrate(&mut self) {
        settings::migrate(&mut self.host, "people", "observed", |old| {
            let rows = old.as_array()?;
            let people: Vec<_> = rows
                .iter()
                .filter_map(|row| row.as_object())
                .filter(|row| flag(row, "on", true) && !field(row, "id").is_empty())
                .map(|row| json!({ "id": field(row, "id"), "name": field(row, "name") }))
                .collect();
            Some(json!({ "allow": true, "people": people }))
        });
        self.people.load(&self.host);
        if let Some(picked) = self.host.get::<BTreeMap<String, String>>("picked") {
            for (id, name) in picked {
                self.people.add_from_menu(&mut self.host, &id, &name);
            }
            self.host.remove("picked");
        }
    }

    fn page(&self) {
        let mut rows = self.people.rows("Whose status changes you're told about.");
        rows.extend(form::sections(SECTIONS));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn tell(&mut self, person: &str, status: &str, at: u64) {
        let name = self
            .listed()
            .get(person)
            .filter(|name| !name.is_empty())
            .cloned()
            .or_else(|| self.names.get(person).cloned())
            .unwrap_or_else(|| format!("User {person}"));
        // The status's own message, as the original has one per status; else Message.
        let own = self.host.string(&format!("words_{status}"));
        let template = if own.trim().is_empty() { self.host.string("words") } else { own };
        let bare = words_for(&template, &name, status_words(status));
        let stamped = self.host.boolean("show_timestamp");
        let words = if stamped { format!("{} {bare}", clock(at, self.offset)) } else { bare.clone() };
        let how = self.host.string("how");
        if how != "toast" {
            kit::post(method::NOTIFY_SEND, json!({ "text": words }));
        }
        if how != "notify" {
            // As the original's toast: their avatar before the line, gone after
            // Toast time; the clock goes small under the line when stamped.
            let avatar = self.avatars.get(person).cloned().unwrap_or_default();
            let seconds = self.host.integer("toast_seconds").clamp(1, 60) as u64;
            let mut toast = ui::Toast::new(&bare).timeout_ms(seconds * 1000);
            if stamped {
                toast = toast.from(&time_of_day(at, self.offset));
            }
            if avatar.is_empty() {
                toast = toast.person(person);
            } else {
                toast = toast.avatar(&avatar);
            }
            toast.show();
        }
        self.recent.push((at, person.to_owned(), bare));
        if self.recent.len() > 20 {
            self.recent.remove(0);
        }
        self.last.insert(person.to_owned(), at);
    }
}

impl Friends {
    /// A call whose answer may come now or in a later batch; either way it
    /// reaches [`Self::reply`].
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        if tag == "locale" {
            if let HostReturn::Ok(value) = answer {
                self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
            }
            return;
        }
        let Some(rest) = tag.strip_prefix("name:") else { return };
        let (person, status_at) = rest.split_once('|').unwrap_or((rest, "online|0"));
        let (status, at) = status_at.split_once('|').unwrap_or((status_at, "0"));
        if let HostReturn::Ok(value) = answer {
            self.remember_avatar(person, &value);
            if let Some(name) = value["display_name"].as_str().or(value["name"].as_str()) {
                self.names.insert(person.to_owned(), name.to_owned());
            }
        }
        self.tell(person, status, at.parse().unwrap_or(0));
    }
}

impl Plugin for Friends {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.migrate();
        self.page();
        self.ask(method::APP_LOCALE, json!({}), "locale");
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in answers.replies {
            if self.people.answered(&tag, &answer) {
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
        if event.kind().to_string() != "presence" {
            return Ok(());
        }
        let payload = event.payload();
        let (Some(person), Some(status)) = (payload["person"].as_str(), payload["presence"].as_str()) else {
            return Ok(());
        };
        if let Some(name) = payload["name"].as_str().filter(|name| !name.is_empty()) {
            self.names.insert(person.to_owned(), name.to_owned());
        }
        self.remember_avatar(person, payload);
        let name = self.names.get(person).cloned().unwrap_or_default();
        if !name.is_empty() {
            let avatar = self.avatars.get(person).cloned().unwrap_or_default();
            self.people.seen(person, &name, &avatar);
        }
        if payload["friend"] == true && !self.host.boolean("friends_anywhere") && event.room().is_none() {
            return Ok(());
        }
        let listed = self.listed();
        if !self.host.boolean("everyone") && !listed.contains_key(person) {
            return Ok(());
        }
        if !self.host.boolean(status) {
            return Ok(());
        }
        let quiet = self.host.integer("quiet").max(0) as u64 * 1000;
        if self.last.get(person).is_some_and(|last| event.at().saturating_sub(*last) < quiet) {
            return Ok(());
        }
        let named = listed.get(person).is_some_and(|name| !name.is_empty()) || self.names.contains_key(person);
        if named {
            self.tell(person, status, event.at());
        } else {
            let tag = format!("name:{person}|{status}|{}", event.at());
            self.ask(method::PEOPLE_GET, json!({ "person": person }), &tag);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "watch" => {
                if self.people.remove(&mut self.host, &target) {
                    ui::toast("You won't be told about their status any more");
                } else {
                    let name = self.names.get(&target).cloned().unwrap_or_default();
                    self.people.add_from_menu(&mut self.host, &target, &name);
                    ui::toast("You'll be told when their status changes");
                }
                self.page();
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.people.refresh(&mut self.host);
                    self.page();
                } else if self.people.input(&mut self.host, &id, &value) || self.people.take_redraw() {
                    self.page();
                }
            }
            _ => {}
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, _command: Command) -> Result<Reply> {
        // The original's timelog first: when, who (their avatar) and what.
        let mut rows = vec![ui::row([ui::title("Status timelog")])];
        if self.recent.is_empty() {
            rows.push(ui::row([ui::empty_state("users", "Nothing yet", "Status changes you're told about are listed here.")]));
        } else {
            rows.extend(self.recent.iter().rev().map(|(at, person, words)| {
                let avatar = self.avatars.get(person).map(String::as_str).unwrap_or_default();
                // The avatar's box stays (their initial) when there is none.
                let mut row = ui::list_row(avatar, words, &time_of_day(*at, self.offset), true, []);
                row["width"] = json!(32);
                ui::row([row])
            }));
        }
        let listed = self.listed();
        if !listed.is_empty() {
            rows.push(ui::row([ui::divider()]));
            let people = listed.iter().map(|(id, name)| {
                let name = if name.is_empty() { self.names.get(id).cloned().unwrap_or_default() } else { name.clone() };
                let avatar = self.avatars.get(id).map(String::as_str).unwrap_or_default();
                let name = if name.is_empty() { format!("User {id}") } else { name };
                let mut row = ui::list_row(avatar, &name, "", true, []);
                row["width"] = json!(32);
                ui::row([row])
            });
            rows.extend(ui::group(&format!("Observed \u{b7} {}", listed.len()), people));
        }
        ui::dialog(ui::tree(rows));
        Ok(Reply::None)
    }
}

yapfast_plugin!(Friends);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_in_a_section() {
        let hidden = ["people"];
        assert!(form::missing(MANIFEST, SECTIONS).iter().all(|key| hidden.contains(&key.as_str())), "{:?}", form::missing(MANIFEST, SECTIONS));
        assert_eq!(words_for("$user changed status to '$status'", "Ada", "idle"), "Ada changed status to idle");
        assert_eq!(words_for("'$user' is '$status", "Ada", "idle"), "Ada is idle");
        assert_eq!(words_for("{user} is {status}", "Ada", "idle"), "Ada is idle");
    }

    #[test]
    fn the_timelog_clock_is_local() {
        assert_eq!(clock(0, 0), "[00:00:00]");
        assert_eq!(clock(3_723_000, 60), "[02:02:03]");
        assert_eq!(clock(0, -30), "[23:30:00]");
    }
}
