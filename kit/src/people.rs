//! Lists of people, picked by name with their avatars, never typed as ids.
//!
//! The candidates are the account itself (`account.me`), its friends
//! (`people.friends`), the open conversation's members (`people.members`,
//! the only member list Yapfast hands out) and the people the plugin saw
//! ([`Picker::seen`], from its own events), with a search over them. A list
//! is "everyone except these" or "only these" (a segmented row the person
//! picks, or one fixed mode: [`Picker::fixed`]); kept in storage under the
//! picker's name, which is also its widgets' id prefix and its answers' tag
//! prefix, so a port can hold two. A user menu's row adds a person with
//! [`Picker::add_from_menu`].
//!
//! The contract is [`crate::scope::Picker`]'s: `load` once, `refresh` when the
//! page opens (it asks), `answered` for a late answer (it only says to redraw,
//! never asks again), `input` for the page's widgets (stored when it says so),
//! `take_redraw` after an input that only changed the search or the pick.
//! The friends and members need the `people.read` capability, the list
//! `storage`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

use crate::{Host, ui};

/// One person on a list, with what they looked like when they were picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    /// Their avatar's `https://` address, when one was known.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub avatar: String,
    /// Their username, when it was known and isn't their name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub username: String,
}

/// A kept list and its mode.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct People {
    /// Only those listed; otherwise everyone except those listed.
    pub allow: bool,
    pub people: Vec<Person>,
}

impl People {
    /// Whether `person` is on the list, whatever the mode.
    pub fn listed(&self, person: &str) -> bool {
        self.people.iter().any(|listed| listed.id == person)
    }

    /// Whether the plugin counts `person`: listed in "only these", not
    /// listed in "everyone except these".
    pub fn covers(&self, person: &str) -> bool {
        self.listed(person) == self.allow
    }
}

/// The words a picker draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Labels {
    /// The mode row's label.
    pub mode: String,
    pub except: String,
    pub only: String,
    /// The list's caption ("Ignored users"); its count goes after it.
    pub list: String,
    /// The add row's label.
    pub add: String,
    /// The search field's placeholder.
    pub search: String,
    /// What an empty list says in each mode.
    pub empty_except: String,
    pub empty_only: String,
    /// What the add row says while there is nobody to offer.
    pub nobody: String,
}

impl Default for Labels {
    fn default() -> Self {
        Labels {
            mode: "Who it counts".into(),
            except: EXCEPT.into(),
            only: ONLY.into(),
            list: "People".into(),
            add: "Add a person".into(),
            search: "Search for a person".into(),
            empty_except: "Nobody yet, so it counts everyone.".into(),
            empty_only: "Nobody yet. It counts nobody until you add someone.".into(),
            nobody: "Your friends, the people in the open conversation and the people who write while it runs show up here."
                .into(),
        }
    }
}

/// The two modes, as the segmented row says them by default.
pub const EXCEPT: &str = "Everyone except these";
pub const ONLY: &str = "Only these";

/// The most options a drop-down takes.
const OPTIONS: usize = 64;
/// The most people [`Picker::seen`] remembers.
const SEEN: usize = 500;

/// Where a candidate came from, in the order the picker offers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    Me,
    Friend,
    Member,
    Seen,
}

#[derive(Clone, Debug)]
struct Candidate {
    person: Person,
    source: Source,
    /// The words its drop-down option shows: the name, told apart from
    /// another of the same name by the username.
    label: String,
}

/// What a widget's input did.
#[derive(Debug, PartialEq, Eq)]
enum Edit {
    /// Not this picker's.
    None,
    /// The search or the pick changed: draw again, nothing to store.
    Redraw,
    /// The list or its mode changed: store and draw again.
    Changed,
}

/// A list of people, what it offers and what is being chosen.
#[derive(Debug)]
pub struct Picker {
    name: String,
    pub labels: Labels,
    fixed: Option<bool>,
    default_allow: bool,
    pub people: People,
    known: Vec<Candidate>,
    choosing: String,
    finding: String,
    loaded: bool,
    redraw: bool,
}

impl Default for Picker {
    fn default() -> Self {
        Picker::named("people")
    }
}

impl Picker {
    /// A list kept in storage under `name` (letters, digits and `_`), its
    /// widgets' ids starting `<name>.`, in "everyone except these" until the
    /// person picks the other mode.
    pub fn named(name: &str) -> Picker {
        Picker {
            name: name.to_owned(),
            labels: Labels::default(),
            fixed: None,
            default_allow: false,
            people: People::default(),
            known: Vec::new(),
            choosing: String::new(),
            finding: String::new(),
            loaded: false,
            redraw: false,
        }
    }

    /// The same list with these words.
    pub fn labels(mut self, labels: Labels) -> Picker {
        self.labels = labels;
        self
    }

    /// The same list in one mode only, with no mode row: `false` for a block
    /// list ("Ignored users"), `true` for an only-these list ("Notify for").
    pub fn fixed(mut self, allow: bool) -> Picker {
        self.fixed = Some(allow);
        self.default_allow = allow;
        self.people.allow = allow;
        self
    }

    /// The same list starting in "only these" (still switchable).
    pub fn only_at_first(mut self) -> Picker {
        self.default_allow = true;
        self.people.allow = true;
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the plugin counts `person`, by the list and its mode.
    pub fn covers(&self, person: &str) -> bool {
        self.people.covers(person)
    }

    /// Whether `person` is on the list, whatever the mode.
    pub fn listed(&self, person: &str) -> bool {
        self.people.listed(person)
    }

    /// Reads the kept list once.
    pub fn load(&mut self, host: &Host) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.people = host.get(&self.name).unwrap_or(People { allow: self.default_allow, people: Vec::new() });
        if let Some(allow) = self.fixed {
            self.people.allow = allow;
        }
    }

    fn tag(&self, what: &str) -> String {
        format!("{}.{what}", self.name)
    }

    /// Asks for the candidates: the account, its friends and the open
    /// conversation's members. Call it when the page opens, never from an
    /// answer; answers that come later go to [`Picker::answered`].
    pub fn refresh(&mut self, host: &mut Host) {
        for (call, what) in [(method::ACCOUNT_ME, "me"), (method::PEOPLE_FRIENDS, "friends"), (method::PEOPLE_MEMBERS, "members")] {
            if let Some(answer) = host.ask(call, json!({}), &self.tag(what)) {
                self.take(what, &answer);
            }
        }
    }

    /// A late answer of [`Host::ask`]: whether it was this picker's, which
    /// then wants the page drawn again. Only drawn: asking again from here
    /// would ask for ever.
    pub fn answered(&mut self, tag: &str, answer: &HostReturn) -> bool {
        let Some(what) = tag.strip_prefix(self.name.as_str()).and_then(|rest| rest.strip_prefix('.')) else { return false };
        matches!(what, "me" | "friends" | "members") && self.take(what, answer)
    }

    /// Someone the plugin saw (a message's author, a voice channel's member),
    /// offered from now on. Whether they are new to the picker; it doesn't
    /// redraw by itself.
    pub fn seen(&mut self, id: &str, name: &str, avatar: &str) -> bool {
        let id = yapfast_pdk::discord::person_id(id);
        let fresh = !self.known.iter().any(|known| known.person.id == id);
        if fresh && self.known.iter().filter(|known| known.source == Source::Seen).count() >= SEEN {
            if let Some(at) = self.known.iter().position(|known| known.source == Source::Seen) {
                self.known.remove(at);
            }
        }
        self.offer(Person { id: id.to_owned(), name: name.to_owned(), avatar: avatar.to_owned(), username: String::new() }, Source::Seen);
        fresh
    }

    /// One answer's people, added to the candidates.
    fn take(&mut self, what: &str, answer: &HostReturn) -> bool {
        let HostReturn::Ok(value) = answer else { return false };
        let (source, list) = match (what, value) {
            ("me", Value::Object(_)) => (Source::Me, vec![value.clone()]),
            ("friends", Value::Array(all)) => (Source::Friend, all.clone()),
            ("members", Value::Array(all)) => (Source::Member, all.clone()),
            _ => return false,
        };
        for person in &list {
            let Some(id) = person["id"].as_str().filter(|id| !id.is_empty()) else { continue };
            let name = person["display_name"].as_str().or(person["name"].as_str()).unwrap_or(id);
            self.offer(
                Person {
                    id: id.to_owned(),
                    name: name.to_owned(),
                    avatar: person["avatar"].as_str().unwrap_or_default().to_owned(),
                    // A member's `name` is their username when a display
                    // name is given beside it.
                    username: person["username"]
                        .as_str()
                        .or(person["display_name"].as_str().and(person["name"].as_str()))
                        .unwrap_or_default()
                        .to_owned(),
                },
                source,
            );
        }
        true
    }

    /// Adds or freshens one candidate: the better source wins, a name or a
    /// picture newly known fills in.
    fn offer(&mut self, mut person: Person, source: Source) {
        if person.id.is_empty() {
            return;
        }
        // One shape for every person, the bare snowflake; a kept list may
        // hold an older shape.
        person.id = yapfast_pdk::discord::person_id(&person.id).to_owned();
        if !person.avatar.starts_with("https://") {
            person.avatar.clear();
        }
        if person.name.trim().is_empty() {
            person.name = format!("User {}", person.id);
        }
        if person.username == person.name {
            person.username.clear();
        }
        match self.known.iter_mut().find(|known| known.person.id == person.id) {
            Some(known) => {
                if source < known.source {
                    known.source = source;
                    known.person.name = person.name;
                }
                if !person.avatar.is_empty() {
                    known.person.avatar = person.avatar;
                }
                if !person.username.is_empty() {
                    known.person.username = person.username;
                }
            }
            None => self.known.push(Candidate { label: person.name.clone(), person, source }),
        }
        self.sort();
    }

    /// The candidates in offering order, each with a label no other has.
    fn sort(&mut self) {
        self.known.sort_by(|a, b| a.source.cmp(&b.source).then_with(|| a.person.name.to_lowercase().cmp(&b.person.name.to_lowercase())));
        let mut count: HashMap<String, usize> = HashMap::new();
        for known in &self.known {
            *count.entry(known.person.name.clone()).or_default() += 1;
        }
        let mut used: HashMap<String, usize> = HashMap::new();
        for known in &mut self.known {
            let name = &known.person.name;
            known.label = if count[name] < 2 {
                name.clone()
            } else if !known.person.username.is_empty() {
                format!("{name} (@{})", known.person.username)
            } else {
                let n = used.entry(name.clone()).or_default();
                *n += 1;
                format!("{name} ({n})")
            };
        }
    }

    /// What the picker offers: candidates not listed yet that the search
    /// matches, at most a drop-down's worth, and how many more match.
    fn offered(&self) -> (Vec<&Candidate>, usize) {
        let find = self.finding.trim().to_lowercase();
        let matching: Vec<&Candidate> = self
            .known
            .iter()
            .filter(|known| !self.people.listed(&known.person.id))
            .filter(|known| {
                find.is_empty()
                    || known.person.name.to_lowercase().contains(&find)
                    || known.person.username.to_lowercase().contains(&find)
            })
            .collect();
        let more = matching.len().saturating_sub(OPTIONS);
        (matching.into_iter().take(OPTIONS).collect(), more)
    }

    /// Whether an input changed only the search or the pick, so the page
    /// wants drawing again though the list didn't change.
    pub fn take_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraw)
    }

    /// The page's rows: the mode (unless fixed), the list under its caption
    /// (each person's avatar, name, username and Remove), then a search
    /// (with more than 12 to offer), the picker and Add.
    pub fn rows(&self, what: &str) -> Vec<Value> {
        let labels = &self.labels;
        let name = &self.name;
        let mut rows = Vec::new();
        if self.fixed.is_none() {
            let mode = if self.people.allow { &labels.only } else { &labels.except };
            rows.push(ui::row([ui::setting(
                &labels.mode,
                what,
                ui::segmented(&format!("{name}.mode"), &[labels.except.as_str(), labels.only.as_str()], mode),
            )]));
        }
        let listed = &self.people.people;
        let caption = if listed.is_empty() { labels.list.clone() } else { format!("{} \u{b7} {}", labels.list, listed.len()) };
        rows.push(ui::row([ui::caption(&caption)]));
        if self.fixed.is_some() && !what.is_empty() {
            rows.push(ui::row([ui::muted(what)]));
        }
        if listed.is_empty() {
            rows.push(ui::row([ui::muted(if self.people.allow { &labels.empty_only } else { &labels.empty_except })]));
        }
        for (index, person) in listed.iter().enumerate() {
            let known = self.known.iter().find(|known| known.person.id == person.id).map(|known| &known.person);
            let avatar = known.map(|known| known.avatar.as_str()).filter(|avatar| !avatar.is_empty()).unwrap_or(&person.avatar);
            let username = if person.username.is_empty() { known.map(|known| known.username.as_str()).unwrap_or_default() } else { &person.username };
            let sub = if username.is_empty() { String::new() } else { format!("@{username}") };
            // A name never learnt (an id from an older list) shows as the id.
            let shown = Some(person.name.as_str()).filter(|name| !name.trim().is_empty()).or(known.map(|known| known.name.as_str()).filter(|name| !name.trim().is_empty()));
            let shown = shown.map_or_else(|| format!("User {}", person.id), str::to_owned);
            rows.push(ui::row([ui::list_row(avatar, &shown, &sub, true, [ui::ghost(&format!("{name}.remove.{index}"), "Remove")])]));
        }
        let (free, more) = self.offered();
        if self.known.len() > 12 {
            rows.push(ui::row([ui::input(&format!("{name}.find"), &labels.search, &self.finding)]));
        }
        if free.is_empty() {
            let line = if !self.finding.trim().is_empty() {
                "Nobody matches the search."
            } else if self.known.is_empty() {
                &labels.nobody
            } else {
                "Nobody more to add."
            };
            rows.push(ui::row([ui::muted(line)]));
        } else {
            let options: Vec<(String, String)> = free.iter().map(|c| (c.label.clone(), c.person.avatar.clone())).collect();
            let chosen = free.iter().find(|c| c.label == self.choosing).unwrap_or(&free[0]).label.clone();
            rows.push(ui::row([ui::setting_with(&labels.add, "", [
                ui::picker_with_icons(&format!("{name}.pick"), "", &options, &chosen),
                ui::small(ui::secondary(&format!("{name}.add"), "Add")),
            ])]));
            if more > 0 {
                rows.push(ui::row([ui::muted(&format!("{more} more: search to find them."))]));
            }
        }
        rows
    }

    /// A widget of the picker's rows was used: whether the list changed,
    /// which it has then stored. After `false`, [`Picker::take_redraw`] says
    /// whether to draw again.
    pub fn input(&mut self, host: &mut Host, id: &str, value: &str) -> bool {
        match self.edit(id, value) {
            Edit::Changed => {
                host.put(&self.name, &self.people);
                true
            }
            Edit::Redraw => {
                self.redraw = true;
                false
            }
            Edit::None => false,
        }
    }

    fn edit(&mut self, id: &str, value: &str) -> Edit {
        let Some(rest) = id.strip_prefix(self.name.as_str()).and_then(|rest| rest.strip_prefix('.')) else { return Edit::None };
        match rest {
            "mode" if self.fixed.is_none() => {
                let allow = value == self.labels.only;
                if allow == self.people.allow {
                    return Edit::None;
                }
                self.people.allow = allow;
            }
            "pick" => {
                self.choosing = value.to_owned();
                return Edit::None;
            }
            "find" => {
                self.finding = value.to_owned();
                return Edit::Redraw;
            }
            "add" => {
                let (free, _) = self.offered();
                let Some(pick) = free.iter().find(|c| c.label == self.choosing).or(free.first()).map(|c| c.person.clone()) else {
                    return Edit::None;
                };
                self.people.people.push(pick);
                self.choosing.clear();
            }
            _ => {
                let Some(index) = rest.strip_prefix("remove.").and_then(|index| index.parse::<usize>().ok()) else { return Edit::None };
                if index >= self.people.people.len() {
                    return Edit::None;
                }
                self.people.people.remove(index);
            }
        }
        Edit::Changed
    }

    /// Adds `id` from a user menu's row (its target): with the name given, or
    /// the one the candidates know, or `people.get`'s. Whether it was added
    /// (and stored); `false` when it was listed already.
    pub fn add_from_menu(&mut self, host: &mut Host, id: &str, name: &str) -> bool {
        if id.is_empty() || self.people.listed(id) {
            return false;
        }
        let mut person = self.person_for(id, name);
        if person.name.is_empty()
            && let Some(HostReturn::Ok(found)) = host.ask(method::PEOPLE_GET, json!({ "person": id }), &self.tag("person"))
            && found.is_object()
        {
            person.name = found["display_name"].as_str().or(found["name"].as_str()).unwrap_or_default().to_owned();
            if person.avatar.is_empty() {
                person.avatar = found["avatar"].as_str().filter(|a| a.starts_with("https://")).unwrap_or_default().to_owned();
            }
        }
        self.list(person);
        host.put(&self.name, &self.people);
        true
    }

    /// Takes `id` off the list (a user menu's "remove" row). Whether it was on it.
    pub fn remove(&mut self, host: &mut Host, id: &str) -> bool {
        let before = self.people.people.len();
        self.people.people.retain(|person| person.id != id);
        if self.people.people.len() == before {
            return false;
        }
        host.put(&self.name, &self.people);
        true
    }

    /// The person to list for `id`: the candidates' knowledge, `name` first.
    fn person_for(&self, id: &str, name: &str) -> Person {
        let known = self.known.iter().find(|known| known.person.id == id).map(|known| known.person.clone());
        let mut person = known.unwrap_or_else(|| Person { id: id.to_owned(), ..Person::default() });
        if !name.trim().is_empty() {
            person.name = name.trim().to_owned();
        }
        person
    }

    fn list(&mut self, mut person: Person) {
        if person.name.is_empty() {
            person.name = format!("User {}", person.id);
        }
        self.people.people.push(person);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOB: &str = "https://cdn.discordapp.com/avatars/2/b.png";

    fn picker() -> Picker {
        let mut picker = Picker::named("ignored");
        picker.take("me", &HostReturn::Ok(json!({ "id": "1", "name": "Me", "username": "me", "avatar": "discord://avatar/1", "trusted": true })));
        picker.take("friends", &HostReturn::Ok(json!([{ "id": "2", "name": "Bob", "username": "bob", "avatar": BOB }, { "id": "3", "name": "Ann", "username": "ann1" }])));
        picker.take("members", &HostReturn::Ok(json!([
            { "id": "4", "name": "ann2", "display_name": "Ann", "avatar": "https://cdn.discordapp.com/avatars/4/a.png" },
            { "id": "2", "name": "bob", "display_name": "Bobby" }
        ])));
        picker
    }

    #[test]
    fn the_account_is_a_person_and_ids_come_out_bare() {
        let mut picker = Picker::named("ids");
        picker.take("me", &HostReturn::Ok(json!({ "id": "1206166457415639042", "name": "Me" })));
        assert_eq!(picker.known[0].person.id, "1206166457415639042", "the account's id is its snowflake");
        picker.seen("discord:1206166457415639041", "Ada", "");
        assert_eq!(picker.known[1].person.id, "1206166457415639041");
        assert!(!picker.seen("1206166457415639041", "Ada", ""), "the bare and prefixed id are one person");
    }

    #[test]
    fn candidates_merge_by_person() {
        let mut picker = picker();
        let labels: Vec<&str> = picker.known.iter().map(|c| c.label.as_str()).collect();
        // You, then friends, then members; two Anns told apart.
        assert_eq!(labels, ["Me", "Ann (@ann1)", "Bob", "Ann (@ann2)"]);
        let bob = &picker.known.iter().find(|c| c.person.id == "2").unwrap().person;
        assert_eq!((bob.name.as_str(), bob.avatar.as_str(), bob.username.as_str()), ("Bob", BOB, "bob"), "the friend's name wins");
        assert!(picker.known[0].person.avatar.is_empty(), "only https avatars are drawn");
        assert!(picker.seen("5", "Cat", "https://cdn.discordapp.com/avatars/5/c.png"));
        assert!(!picker.seen("2", "Bob", ""), "known already");
        assert_eq!(picker.known.last().unwrap().person.name, "Cat");
        assert!(!picker.take("friends", &HostReturn::Pending { tag: "1".into() }));
        assert!(!picker.answered("people.friends", &HostReturn::Ok(json!([]))), "another picker's tag");
        assert!(picker.answered("ignored.friends", &HostReturn::Ok(json!([{ "id": "6", "name": "Dee" }]))));
    }

    #[test]
    fn picking_adding_and_removing() {
        let mut picker = picker();
        assert!(picker.covers("2"), "nobody listed: everyone counts");
        assert_eq!(picker.edit("ignored.pick", "Bob"), Edit::None);
        assert_eq!(picker.edit("ignored.add", ""), Edit::Changed);
        assert_eq!(picker.people.people, [Person { id: "2".into(), name: "Bob".into(), avatar: BOB.into(), username: "bob".into() }]);
        assert!(!picker.covers("2") && picker.covers("3"));
        let page = json!(picker.rows("Who is left out")).to_string();
        assert!(page.contains("People · 1") && page.contains("@bob") && page.contains("ignored.remove.0") && page.contains(BOB), "{page}");
        assert!(!picker.offered().0.iter().any(|c| c.person.id == "2"), "Bob isn't offered again");
        assert_eq!(picker.edit("ignored.mode", ONLY), Edit::Changed);
        assert!(picker.covers("2") && !picker.covers("3"));
        assert_eq!(picker.edit("ignored.mode", ONLY), Edit::None, "no change");
        assert_eq!(picker.edit("ignored.remove.0", ""), Edit::Changed);
        assert_eq!(picker.edit("ignored.remove.0", ""), Edit::None);
        assert_eq!(picker.edit("scope.add.servers", ""), Edit::None, "another picker's widget");
        assert_eq!(picker.edit("ignored_more.add", ""), Edit::None, "a name that only starts the same");
    }

    #[test]
    fn a_nameless_row_is_named() {
        let mut picker = picker();
        picker.people.people = vec![Person { id: "2".into(), ..Person::default() }, Person { id: "77".into(), ..Person::default() }];
        let page = json!(picker.rows("")).to_string();
        assert!(page.contains("\"Bob\"") && page.contains("User 77"), "a name it knows, else the id: {page}");
    }

    #[test]
    fn a_long_list_is_searched() {
        let mut picker = Picker::named("people").fixed(true);
        for n in 0..100 {
            picker.seen(&n.to_string(), &format!("person{n:02}"), "");
        }
        let page = json!(picker.rows("")).to_string();
        assert!(page.contains("people.find") && page.contains("36 more") && !page.contains("people.mode"), "{page}");
        assert_eq!(picker.edit("people.find", "SON9"), Edit::Redraw);
        let (offered, more) = picker.offered();
        assert_eq!((offered.len(), more), (10, 0));
        assert_eq!(picker.edit("people.mode", EXCEPT), Edit::None, "a fixed mode stays");
        assert!(picker.people.allow);
        assert_eq!(picker.edit("people.find", "nobody"), Edit::Redraw);
        assert!(json!(picker.rows("")).to_string().contains("Nobody matches the search."));
    }

    #[test]
    fn a_menu_names_whom_it_adds() {
        let mut picker = picker();
        assert_eq!(picker.person_for("2", "").name, "Bob");
        assert_eq!(picker.person_for("9", " Zed ").name, "Zed");
        picker.list(picker.person_for("9", ""));
        assert_eq!(picker.people.people[0].name, "User 9", "nobody knew the name");
        let kept: People = yapfast_pdk::json::from_value(json!({ "people": [{ "id": "2", "name": "Bob" }] })).unwrap();
        assert!(!kept.allow && kept.listed("2"), "an older list without its mode reads");
    }
}
