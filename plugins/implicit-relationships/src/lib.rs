//! Implicit Relationships: the people Discord ranks you closest to.
//!
//! Re-implemented from the behaviour of Vencord's ImplicitRelationships
//! (GPL-3.0); no code of it is used. Discord's own affinity scores are read
//! with `relationships.affinities` (its detailed list), read-only.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// One person on the list: their id, shown name, username and avatar.
#[derive(Clone, Default)]
struct Person {
    id: String,
    name: String,
    username: String,
    avatar: String,
}

#[derive(Default)]
struct Implicit {
    host: Host,
    /// Everyone on the list, in its order.
    people: Vec<Person>,
    /// What the search field holds.
    search: String,
    /// The ids of the rows drawn, by their place.
    shown: Vec<String>,
}

/// The key a sort reads, and the probability's label.
fn sort_key(sort: &str) -> &'static str {
    match sort {
        "dm" => "dm_probability",
        "vc" => "vc_probability",
        "server" => "server_message_probability",
        _ => "communication_probability",
    }
}

/// The people to show, sorted, each `(person, score)`.
pub fn ranked(users: &[Value], sort: &str, friends: bool, most: usize) -> Vec<(String, f64)> {
    let key = sort_key(sort);
    let mut out: Vec<(String, f64)> = users
        .iter()
        .filter(|user| friends || user["is_friend"] != true)
        .filter_map(|user| {
            let person = user["person"].as_str()?.to_owned();
            let score = user[key].as_f64().or_else(|| user["affinity"].as_f64()).unwrap_or(0.0);
            Some((person, score))
        })
        .collect();
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    out.truncate(most);
    out
}

/// Discord's default avatar for an ID, as its clients draw a person without one.
pub fn default_avatar(person: &str) -> String {
    let id: u64 = person.parse().unwrap_or(0);
    format!("https://cdn.discordapp.com/embed/avatars/{}.png", (id >> 22) % 6)
}

/// A person from `people.get`'s answer.
fn known(person: &str, found: &Value) -> Person {
    let name = found["display_name"].as_str().filter(|name| !name.is_empty()).or(found["name"].as_str()).unwrap_or("Unknown user");
    let avatar = found["avatar"].as_str().filter(|avatar| avatar.starts_with("https://")).map_or_else(|| default_avatar(person), str::to_owned);
    Person {
        id: person.to_owned(),
        name: name.to_owned(),
        username: found["username"].as_str().or(found["name"].as_str()).filter(|username| *username != name).unwrap_or_default().to_owned(),
        avatar,
    }
}

impl Implicit {
    fn open(&mut self) {
        self.search.clear();
        ui::dialog(ui::tree([ui::row([ui::spinner("Asking Discord")])]));
        if let Some(answer) = self.host.ask(method::RELATIONSHIPS_AFFINITIES, json!({ "of": "users", "detailed": true }), "affinities") {
            self.show(answer);
        }
    }

    /// A person as Yapfast knows them; anyone it doesn't (yet) as an unknown
    /// user with Discord's default avatar for their ID, filled in when
    /// `people.get` answers later.
    fn person(&mut self, person: &str) -> Person {
        match self.host.ask(method::PEOPLE_GET, json!({ "person": person }), &format!("name:{person}")) {
            Some(HostReturn::Ok(found)) if !found.is_null() => known(person, &found),
            _ => Person { id: person.to_owned(), name: "Unknown user".to_owned(), avatar: default_avatar(person), ..Person::default() },
        }
    }

    fn show(&mut self, answer: HostReturn) {
        let users = match answer {
            HostReturn::Ok(value) => value["users"].as_array().cloned().unwrap_or_default(),
            HostReturn::Error { message } | HostReturn::Denied { reason: message } => {
                ui::dialog(ui::tree([ui::row([ui::empty_state("users", "Couldn't ask Discord", &message)])]));
                return;
            }
            _ => return,
        };
        let ranked = ranked(&users, &self.host.string("sort"), self.host.boolean("friends"), self.host.integer("most").clamp(5, 100) as usize);
        self.people = ranked.iter().map(|(person, _)| self.person(person)).collect();
        if !self.host.boolean("sort_by_affinity") {
            // As the friends list sorts: by name.
            self.people.sort_by_key(|person| person.name.to_lowercase());
        }
        self.draw();
    }

    /// The list as the Friends tab's Implicit section draws it: the search,
    /// the count, then each person with their buttons at the row's end.
    fn draw(&mut self) {
        let find = self.search.trim().to_lowercase();
        let matching: Vec<Person> = self
            .people
            .iter()
            .filter(|person| find.is_empty() || person.name.to_lowercase().contains(&find) || person.username.to_lowercase().contains(&find))
            .cloned()
            .collect();
        let mut rows = vec![ui::row([ui::title("Implicit Relationships")]), ui::row([ui::input("search", "Search", &self.search)])];
        if self.people.is_empty() {
            rows.push(ui::row([ui::empty_state("users", "No one's around to play with Wumpus.", "")]));
        } else if matching.is_empty() {
            rows.push(ui::row([ui::empty_state("search", "Wumpus looked, but couldn't find anyone with that name.", "")]));
        } else {
            rows.push(ui::row([ui::caption(&format!("Implicit: {}", matching.len()))]));
        }
        self.shown.clear();
        for (index, person) in matching.iter().enumerate() {
            if index > 0 {
                // The friends list's hairline between people.
                rows.push(ui::row([ui::divider()]));
            }
            self.shown.push(person.id.clone());
            let mut item = ui::list_row(
                &person.avatar,
                &person.name,
                &person.username,
                true,
                [
                    ui::icon_button(&format!("profile.{index}"), "user", "Profile"),
                    ui::icon_button(&format!("copy.{index}"), "copy", "Copy user ID"),
                ],
            );
            // Every row the friends list's 32 px avatar, with or without a username under the name.
            item["width"] = json!(32);
            rows.push(ui::row([item]));
        }
        ui::dialog(ui::tree(rows));
    }
}

impl Plugin for Implicit {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            if tag == "affinities" {
                self.show(answer);
            } else if let Some(person) = tag.strip_prefix("name:")
                && let HostReturn::Ok(found) = &answer
                && !found.is_null()
                && let Some(place) = self.people.iter().position(|listed| listed.id == person)
            {
                self.people[place] = known(person, found);
                self.draw();
            }
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, _command: Command) -> Result<Reply> {
        self.open();
        Ok(Reply::None)
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, .. } if action == "open" => self.open(),
            Input::Widget { slot, id, value, .. } if slot == "dialog" => {
                if id == "search" {
                    self.search = value;
                    self.draw();
                    return;
                }
                if let Some(person) = id.strip_prefix("profile.").and_then(|index| index.parse::<usize>().ok()).and_then(|index| self.shown.get(index)) {
                    if let HostReturn::Denied { reason } = ui::open_profile(person, None) {
                        ui::toast(&format!("Couldn't open the profile: {reason}"));
                    }
                    return;
                }
                if let Some(person) = id.strip_prefix("copy.").and_then(|index| index.parse::<usize>().ok()).and_then(|index| self.shown.get(index)) {
                    kit::post(method::CLIPBOARD_WRITE, json!({ "text": person }));
                    ui::toast("Copied the user ID");
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Implicit);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranking() {
        let users = vec![
            json!({ "person": "1", "affinity": 0.2, "is_friend": true, "communication_probability": 0.9 }),
            json!({ "person": "2", "affinity": 0.5, "communication_probability": 0.4, "dm_probability": 0.1 }),
            json!({ "person": "3", "affinity": 0.1, "communication_probability": 0.6, "dm_probability": 0.7 }),
        ];
        assert_eq!(ranked(&users, "overall", false, 10).iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["3", "2"]);
        assert_eq!(ranked(&users, "dm", false, 10)[0].0, "3");
        assert_eq!(ranked(&users, "overall", true, 1)[0].0, "1");
    }
}
