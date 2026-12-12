//! Better Blocked Users: search, look at and unblock the people you blocked.
//!
//! A port of Equicord's BetterBlockedUsers (GPL-3.0-or-later, TheArmagan,
//! https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/betterBlockedUsers).
//! The original adds a search box to Discord's Blocked list in Settings, a Show User Profile button on each row (the
//! profile opens with no question about it being blocked) and text that can be selected. Yapfast's own Blocked
//! accounts list has Unblock only, so the plugin's page draws the list with the search, the profile button and a copy button.
//! The original also groups a run of blocked messages into one line: here a blocked person's message that follows
//! another blocked person's row is hidden whole (a decoration sees the row above it, host-r20), so a run shows as
//! Yapfast's one "blocked message" line, with how many more hide said under it.

use std::collections::HashMap;

use kit::{Decorate, DecorateRequest, Decoration, Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Clone, Debug, Default, PartialEq)]
struct Blocked {
    id: String,
    name: String,
    username: String,
    avatar: String,
}

#[derive(Default)]
struct BetterBlockedUsers {
    host: Host,
    people: Vec<Blocked>,
    loaded: bool,
    search: String,
    shown: usize,
    /// The list's last answer is being waited for.
    asking: bool,
    /// A hidden blocked row -> the first row of its run (by bare message id), and each run's hidden count.
    runs: HashMap<String, String>,
    counts: HashMap<String, usize>,
    /// A run grew since the last redraw.
    regroup: bool,
}

/// A timer runs a second at the least: the count comes one redraw later.
const REGROUP_MS: u64 = 1000;

fn bare(id: &str) -> &str {
    id.rsplit(':').next().unwrap_or(id)
}

/// "and 1 more blocked message" / "and 3 more blocked messages".
fn more_line(n: usize) -> String {
    if n == 1 { "and 1 more blocked message".to_owned() } else { format!("and {n} more blocked messages") }
}

impl BetterBlockedUsers {
    fn is_blocked(&self, person: &str) -> bool {
        let person = yapfast_pdk::discord::person_id(person);
        !person.is_empty() && self.people.iter().any(|p| yapfast_pdk::discord::person_id(&p.id) == person)
    }
}

impl Decorate for BetterBlockedUsers {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if !self.host.boolean("group_messages") || request.own || !self.is_blocked(&request.author) {
            return None;
        }
        let message = bare(&request.message).to_owned();
        if !request.previous_author.is_empty() && self.is_blocked(&request.previous_author) {
            // Follows a blocked row: part of its run, hidden whole; the run's first row carries the count.
            let previous = bare(&request.previous_message).to_owned();
            let head = self.runs.get(&previous).cloned().unwrap_or(previous);
            if self.runs.insert(message, head.clone()).is_none() {
                *self.counts.entry(head).or_insert(0) += 1;
                if !self.regroup {
                    self.regroup = true;
                    let _ = timers::after(REGROUP_MS, "regroup");
                }
            }
            return Decoration { hide: true, ..Decoration::default() }.into_answer();
        }
        self.runs.insert(message.clone(), message.clone());
        match self.counts.get(&message).copied().unwrap_or(0) {
            0 => None,
            n => Decoration::annotation(more_line(n), "muted").into_answer(),
        }
    }
}

/// Which fields a search looks in.
#[derive(Clone, Copy)]
struct Fields {
    names: bool,
    usernames: bool,
    ids: bool,
}

/// The original's `getFilteredUsers`: the whole ID, or the words anywhere in a name or username (any case).
fn matches(person: &Blocked, search: &str, fields: Fields) -> bool {
    let search = search.trim().to_lowercase();
    if search.is_empty() {
        return true;
    }
    (fields.ids && yapfast_pdk::discord::person_id(&person.id) == yapfast_pdk::discord::person_id(&search))
        || (fields.names && person.name.to_lowercase().contains(&search))
        || (fields.usernames && person.username.to_lowercase().contains(&search))
}

fn read(list: &[Value]) -> Vec<Blocked> {
    list.iter()
        .filter_map(|p| {
            Some(Blocked {
                id: p["id"].as_str()?.to_owned(),
                name: p["name"].as_str().unwrap_or_default().to_owned(),
                username: p["username"].as_str().unwrap_or_default().to_owned(),
                avatar: p["avatar"].as_str().filter(|a| a.starts_with("https://")).unwrap_or_default().to_owned(),
            })
        })
        .collect()
}

impl BetterBlockedUsers {
    fn fields(&self) -> Fields {
        Fields { names: self.host.boolean("search_names"), usernames: self.host.boolean("search_usernames"), ids: self.host.boolean("search_ids") }
    }

    fn ask(&mut self) {
        self.asking = true;
        if let Some(answer) = self.host.ask(method::PEOPLE_BLOCKED, json!({}), "blocked") {
            self.reply("blocked", answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if let Some(person) = tag.strip_prefix("unblock:") {
            return self.unblocked(person, &answer);
        }
        if tag == "blocked" {
            self.asking = false;
            if let HostReturn::Ok(Value::Array(list)) = answer {
                self.people = read(&list);
                self.loaded = true;
                // The rows on screen were decorated before the list came: the runs are told again.
                if self.host.boolean("group_messages") {
                    self.runs.clear();
                    self.counts.clear();
                    kit::redecorate();
                }
            }
            self.page();
        }
    }

    fn visible(&self) -> Vec<&Blocked> {
        let mut found: Vec<&Blocked> = self.people.iter().filter(|p| matches(p, &self.search, self.fields())).collect();
        match self.host.string("sort").as_str() {
            "name" => found.sort_by_key(|p| p.name.to_lowercase()),
            "username" => found.sort_by_key(|p| p.username.to_lowercase()),
            _ => {}
        }
        found
    }

    fn row(&self, p: &Blocked) -> Value {
        let mut actions = Vec::new();
        if self.host.boolean("show_profile_button") {
            actions.push(ui::small(ui::secondary(&format!("profile:{}", p.id), "Show profile")));
        }
        if self.host.boolean("show_copy_button") {
            actions.push(ui::small(ui::tip(ui::icon_button(&format!("copy:{}", p.id), "copy", "Copy"), &format!("Copy {}", copy_label(&self.host.string("copy_what"))))));
        }
        if self.host.boolean("show_unblock_button") {
            actions.push(ui::small(ui::ghost(&format!("unblock:{}", p.id), "Unblock")));
        }
        let name = if p.name.is_empty() { p.username.clone() } else { p.name.clone() };
        let mut sub = p.username.clone();
        if self.host.boolean("show_ids") {
            let id = yapfast_pdk::discord::person_id(&p.id);
            sub = if sub.is_empty() { id.to_owned() } else { format!("{sub} \u{b7} {id}") };
        }
        ui::list_row(&p.avatar, &name, &sub, true, actions)
    }

    fn page(&mut self) {
        let mut rows = vec![ui::row([ui::caption("Blocked users")])];
        let found = self.visible();
        let total = self.people.len();
        let summary = if !self.loaded {
            "Loading...".to_owned()
        } else if self.search.trim().is_empty() {
            format!("{total} blocked")
        } else {
            format!("{} of {total} blocked", found.len())
        };
        rows.push(ui::row([ui::muted(&summary)]));
        rows.push(ui::row([ui::input("search", "Search users...", &self.search)]));
        if self.loaded && found.is_empty() {
            rows.push(if total == 0 {
                ui::row([ui::empty_state("ban", "No one is blocked", "People you block show up here.")])
            } else {
                ui::row([ui::empty_state("search", "No one found", "Nobody blocked matches that search.")])
            });
        }
        let most = self.shown.max(1);
        for p in found.iter().take(most) {
            rows.push(ui::row([self.row(p)]));
        }
        if found.len() > most {
            rows.push(ui::row([ui::small(ui::ghost("more", &format!("See {} more", found.len() - most)))]));
        }
        rows.extend(ui::group("Settings", [ui::row([ui::settings_form(&["search_names", "search_usernames", "search_ids", "remember_search", "sort", "page_size", "show_profile_button", "show_copy_button", "copy_what", "show_unblock_button", "show_ids"])])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn person(&self, id: &str) -> Option<&Blocked> {
        self.people.iter().find(|p| p.id == id)
    }

    fn act(&mut self, id: &str, value: &str) {
        if id == "search" {
            self.search = value.to_owned();
            self.shown = self.page_size();
            if self.host.boolean("remember_search") {
                self.host.put("last_search", &self.search);
            }
            return self.page();
        }
        if id == "more" {
            self.shown += self.page_size();
            return self.page();
        }
        if let Some(person) = id.strip_prefix("profile:") {
            kit::Request::new(method::UI_OPEN_PROFILE, json!({ "person": person })).post();
        } else if let Some(person) = id.strip_prefix("copy:") {
            let Some(p) = self.person(person).cloned() else { return };
            let text = match self.host.string("copy_what").as_str() {
                "id" => yapfast_pdk::discord::person_id(&p.id).to_owned(),
                "name" => p.name.clone(),
                _ => p.username.clone(),
            };
            match kit::request::refusal(&kit::Request::new(method::CLIPBOARD_WRITE, json!({ "text": text })).call()) {
                None => ui::toast_icon(&format!("Copied {}", ui::clip(&text, 60)), "copy"),
                Some(why) => ui::toast_icon(&format!("Couldn't copy: {why}"), "close"),
            }
        } else if let Some(person) = id.strip_prefix("unblock:") {
            // Answered later: the row goes when Discord has said so.
            if let Some(answer) = kit::friends::remove(person).ask(&mut self.host, &format!("unblock:{person}")) {
                self.unblocked(person, &answer);
            }
        }
    }

    fn unblocked(&mut self, person: &str, answer: &HostReturn) {
        let name = self.person(person).map(|p| p.name.clone()).unwrap_or_default();
        match kit::request::refusal(answer) {
            None => {
                ui::toast_icon(&format!("Unblocked {name}"), "check");
                self.people.retain(|p| p.id != person);
                self.page();
                self.ask();
            }
            Some(why) => ui::toast_icon(&format!("Couldn't unblock {name}: {why}"), "close"),
        }
    }

    fn page_size(&self) -> usize {
        self.host.number("page_size").max(1.0) as usize
    }
}

fn copy_label(what: &str) -> &'static str {
    match what {
        "id" => "user ID",
        "name" => "display name",
        _ => "username",
    }
}

impl Plugin for BetterBlockedUsers {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.shown = self.page_size();
        if self.host.boolean("remember_search") {
            self.search = self.host.get::<String>("last_search").unwrap_or_default();
        }
        self.page();
        self.ask();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
        if touched {
            self.shown = self.page_size();
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, value, .. } = input
            && slot == "settings.page"
        {
            if id == "#opened" {
                self.ask();
            } else {
                self.act(&id, &value);
            }
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "regroup" && self.regroup {
            // The first row of a grown run says how many more hide.
            self.regroup = false;
            kit::redecorate();
        }
        Ok(())
    }
}

yapfast_plugin!(BetterBlockedUsers);
kit::export!(decorate: BetterBlockedUsers);

#[cfg(test)]
mod tests {
    #[test]
    fn the_more_line_counts() {
        assert_eq!(super::more_line(1), "and 1 more blocked message");
        assert_eq!(super::more_line(4), "and 4 more blocked messages");
    }

    use super::*;

    fn person(id: &str, name: &str, username: &str) -> Blocked {
        Blocked { id: id.into(), name: name.into(), username: username.into(), avatar: String::new() }
    }

    const ALL: Fields = Fields { names: true, usernames: true, ids: true };

    #[test]
    fn a_search_looks_in_names_usernames_and_whole_ids() {
        let ann = person("discord:1400000000000000042", "Ann Lee", "annlee");
        assert!(matches(&ann, "", ALL));
        assert!(matches(&ann, "  LEE ", ALL));
        assert!(matches(&ann, "nnle", ALL));
        assert!(matches(&ann, "1400000000000000042", ALL));
        assert!(!matches(&ann, "14000000000000", ALL), "an ID must be whole");
        assert!(!matches(&ann, "bob", ALL));
        let names_only = Fields { names: true, usernames: false, ids: false };
        assert!(!matches(&ann, "annlee", names_only));
        assert!(!matches(&ann, "1400000000000000042", names_only));
    }

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["settings"].as_array().map(Vec::len), Some(12));
    }
}
