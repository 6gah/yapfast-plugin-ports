//! Better Activities: what people are doing as an icon in the member list.
//!
//! Re-implemented from the behaviour of Equicord's BetterActivities (GPL-3.0,
//! once Vencord's MemberListActivities) and BetterDiscord's ActivityIcons; no
//! code of either is used. The member list's badge is a few characters, so an
//! activity is a mark (a gamepad, music, an eye…), read from the line Yapfast's member list
//! shows (`people.members`). Yapfast already draws every activity of someone
//! on their profile (a card on the profile, all of them in its Activity tab),
//! its own icon and the activity's name under each member's name, and "+N"
//! for more, so this plugin draws none of that: it adds the per-kind mark
//! beside the name and the filters (kinds, people, activities) the host lacks.

use std::collections::{BTreeSet, HashMap};

use kit::{Badge, BadgeLook, Host, MemberBadge, MemberRequest, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// How long a read of the member list is trusted for.
const FRESH_MS: u64 = 3000;

/// What an activity is, as the member list's line names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Playing,
    Spotify,
    Listening,
    Streaming,
    Watching,
    Competing,
    Hang,
}

impl Kind {
    pub fn of(kind: &str, name: &str) -> Kind {
        match kind {
            "listening" if name == "Spotify" => Kind::Spotify,
            "listening" => Kind::Listening,
            "streaming" => Kind::Streaming,
            "watching" => Kind::Watching,
            "competing" => Kind::Competing,
            "hang" => Kind::Hang,
            _ => Kind::Playing,
        }
    }

    pub fn mark(self) -> &'static str {
        match self {
            Kind::Playing => "🎮",
            Kind::Spotify => "🎵",
            Kind::Listening => "🎧",
            Kind::Streaming => "📡",
            Kind::Watching => "📺",
            Kind::Competing => "🏆",
            Kind::Hang => "💬",
        }
    }

    /// Yapfast's own icon for this kind, drawn bare in the member list as its native activity icon.
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Playing => "gamepad",
            Kind::Spotify => "music",
            Kind::Listening => "headphones",
            Kind::Streaming => "globe",
            Kind::Watching => "eye",
            Kind::Competing => "crown",
            Kind::Hang => "message",
        }
    }

    /// The setting that turns this kind's icons on.
    pub fn setting(self) -> &'static str {
        match self {
            Kind::Playing => "playing",
            Kind::Spotify => "spotify",
            Kind::Listening => "listening",
            Kind::Streaming => "streaming",
            Kind::Watching => "watching",
            Kind::Competing => "competing",
            Kind::Hang => "hang",
        }
    }

    fn special(self) -> bool {
        matches!(self, Kind::Spotify | Kind::Streaming)
    }
}

/// The member list's line, `Playing Factorio` or `Listening to Spotify`, as
/// what it is and its name; a custom status is no activity.
pub fn read_line(line: &str) -> Option<(Kind, String)> {
    let prefixes = [
        ("Listening to ", "listening"),
        ("Playing ", "playing"),
        ("Streaming ", "streaming"),
        ("Watching ", "watching"),
        ("Competing in ", "competing"),
    ];
    let (rest, kind) = prefixes.iter().find_map(|(prefix, kind)| Some((line.strip_prefix(prefix)?, *kind)))?;
    let name = rest.trim();
    (!name.is_empty()).then(|| (Kind::of(kind, name), name.to_owned()))
}

/// The badge: each activity's mark, the special ones first if asked, and the
/// first one's name too when asked, within 16 characters.
pub fn badge(activities: &[(Kind, String)], special_first: bool, names: bool) -> Option<String> {
    let mut sorted: Vec<&(Kind, String)> = activities.iter().collect();
    if special_first {
        sorted.sort_by_key(|(kind, _)| !kind.special());
    }
    let first = sorted.first()?;
    let mut marks: Vec<&str> = Vec::new();
    for (kind, _) in &sorted {
        if !marks.contains(&kind.mark()) {
            marks.push(kind.mark());
        }
    }
    let text = if names && marks.len() == 1 { format!("{} {}", first.0.mark(), first.1) } else { marks.concat() };
    Some(ui::clip(&text, 16))
}

/// The member list's mark as Yapfast draws it: the first activity's icon, with its name when asked
/// (one kind only, within 16 characters) or `+N` for the other kinds.
pub fn badge_parts(activities: &[(Kind, String)], special_first: bool, names: bool) -> Option<(&'static str, String)> {
    let mut sorted: Vec<&(Kind, String)> = activities.iter().collect();
    if special_first {
        sorted.sort_by_key(|(kind, _)| !kind.special());
    }
    let first = sorted.first()?;
    let mut kinds: Vec<Kind> = Vec::new();
    for (kind, _) in &sorted {
        if !kinds.iter().any(|seen| seen.mark() == kind.mark()) {
            kinds.push(*kind);
        }
    }
    let text = if kinds.len() > 1 {
        format!("+{}", kinds.len() - 1)
    } else if names {
        ui::clip(&first.1, 16)
    } else {
        String::new()
    };
    Some((first.0.icon(), text))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    /// Their avatar's address, for the pickers' pictures; empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub avatar: String,
}

#[derive(Default)]
struct Activities {
    host: Host,
    started: bool,
    /// The member list's lines by person.
    lines: HashMap<String, String>,
    names: HashMap<String, String>,
    avatars: HashMap<String, String>,
    /// Read within the last FRESH_MS: the timer read_members starts says when
    /// it isn't, so a member badge never asks the app for the time.
    fresh: bool,
    unsupported: bool,
    /// Activity names seen, for the ignore picker.
    seen: BTreeSet<String>,
    ignored_people: Vec<Person>,
    ignored_activities: Vec<String>,
    friends: Vec<Person>,
    pick_person: String,
    pick_activity: String,
}

impl Activities {
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        self.host.read_all();
        self.ignored_people = self.host.get("ignored_people").unwrap_or_default();
        self.ignored_activities = self.host.get("ignored_activities").unwrap_or_default();
        self.draw_page();
    }

    fn read_members(&mut self) {
        if self.unsupported || self.fresh {
            return;
        }
        self.fresh = true;
        let _ = yapfast_pdk::timers::after(FRESH_MS, "stale");
        match self.host.ask(method::PEOPLE_MEMBERS, json!({}), "members") {
            Some(HostReturn::Ok(Value::Array(members))) => {
                self.lines.clear();
                for member in members {
                    let Some(id) = member["id"].as_str() else { continue };
                    let id = kit::text::discord_id(id).unwrap_or(id).to_owned();
                    if let Some(name) = member["display_name"].as_str().or(member["name"].as_str()) {
                        self.names.insert(id.clone(), name.to_owned());
                    }
                    if let Some(avatar) = member["avatar"].as_str().filter(|avatar| !avatar.is_empty()) {
                        self.avatars.insert(id.clone(), avatar.to_owned());
                    }
                    if let Some(line) = member["activity"].as_str() {
                        if let Some((_, name)) = read_line(line)
                            && self.seen.len() < 64
                        {
                            self.seen.insert(name);
                        }
                        self.lines.insert(id, line.to_owned());
                    }
                }
            }
            Some(HostReturn::Unsupported) => self.unsupported = true,
            _ => {}
        }
    }

    fn ignored(&self, person: &str) -> bool {
        self.ignored_people.iter().any(|ignored| kit::text::discord_id(&ignored.id).unwrap_or(&ignored.id) == person)
    }

    fn wanted(&self, kind: Kind, name: &str) -> bool {
        self.host.boolean(kind.setting()) && !self.ignored_activities.iter().any(|ignored| ignored.eq_ignore_ascii_case(name))
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "friends"
            && let HostReturn::Ok(Value::Array(friends)) = answer
        {
            self.friends = friends
                .iter()
                .filter_map(|friend| {
                    Some(Person {
                        id: friend["id"].as_str()?.to_owned(),
                        name: friend["name"].as_str()?.to_owned(),
                        avatar: friend["avatar"].as_str().unwrap_or_default().to_owned(),
                    })
                })
                .collect();
            self.draw_page();
        }
    }

    /// The plugin's page: its settings in two cards (the member list, which
    /// activities get a mark), then who and what is left out, as
    /// list rows with Remove, each with a picker to add to it.
    fn draw_page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        // Equicord's order, its divider as the break between the member list
        // and the profile; ActivityIcons' per-kind switches in their own group.
        let mut rows = ui::group("Member list", [form(&["member_list", "names", "special_first", "bots"])]);
        rows.extend(ui::group("Which activities get an icon", [form(&["playing", "spotify", "listening", "streaming", "watching", "competing", "hang"])]));
        let people: Vec<Value> = self
            .ignored_people
            .iter()
            .enumerate()
            .map(|(index, person)| ui::row([ui::list_row(&person.avatar, &person.name, "", true, [ui::ghost(&format!("remove.people.{index}"), "Remove")])]))
            .collect();
        if people.is_empty() {
            rows.extend(ui::group("People left out", [ui::row([ui::empty_state("users", "Nobody is left out", "Everyone's activities show. Pick someone below, or right-click them: Hide their activity icons.")])]));
        } else {
            rows.extend(ui::group(&format!("People left out · {}", people.len()), people));
        }
        let candidates = self.person_candidates();
        if candidates.is_empty() {
            rows.push(ui::row([ui::muted("Your friends and the open member list appear here to pick from.")]));
        } else {
            let options: Vec<(String, String)> = candidates.iter().map(|person| (person.name.clone(), person.avatar.clone())).collect();
            let chosen = if candidates.iter().any(|person| person.name == self.pick_person) { self.pick_person.as_str() } else { options[0].0.as_str() };
            rows.push(ui::row([ui::setting_with("Leave someone out", "", [
                ui::picker_with_icons("pick.people", "", &options, chosen),
                ui::small(ui::secondary("add.people", "Add")),
            ])]));
        }
        let activities: Vec<Value> = self
            .ignored_activities
            .iter()
            .enumerate()
            .map(|(index, name)| ui::row([ui::list_row("", name, "", false, [ui::ghost(&format!("remove.activities.{index}"), "Remove")])]))
            .collect();
        if activities.is_empty() {
            rows.extend(ui::group("Activities left out", [ui::row([ui::empty_state("inbox", "No activities are left out", "Every activity shows. Pick one below to hide it everywhere.")])]));
        } else {
            rows.extend(ui::group(&format!("Activities left out · {}", activities.len()), activities));
        }
        let seen: Vec<&str> = self.seen.iter().filter(|name| !self.ignored_activities.contains(*name)).map(String::as_str).collect();
        if seen.is_empty() {
            rows.push(ui::row([ui::muted("Activities appear here to pick from once someone in the member list is doing one.")]));
        } else {
            let chosen = if seen.contains(&self.pick_activity.as_str()) { self.pick_activity.as_str() } else { seen[0] };
            rows.push(ui::row([ui::setting_with("Leave an activity out", "", [
                ui::dropdown("pick.activities", "", &seen, chosen),
                ui::small(ui::secondary("add.activities", "Add")),
            ])]));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn person_candidates(&self) -> Vec<Person> {
        let mut all: Vec<Person> = self.friends.clone();
        for (id, name) in &self.names {
            if !all.iter().any(|person| kit::text::discord_id(&person.id).unwrap_or(&person.id) == id) {
                all.push(Person { id: format!("discord:{id}"), name: name.clone(), avatar: self.avatars.get(id).cloned().unwrap_or_default() });
            }
        }
        all.retain(|person| !self.ignored(kit::text::discord_id(&person.id).unwrap_or(&person.id)));
        all.sort_by_key(|person| person.name.to_lowercase());
        all.truncate(64);
        all
    }

    fn save_lists(&mut self) {
        self.host.put("ignored_people", &self.ignored_people);
        self.host.put("ignored_activities", &self.ignored_activities);
        self.draw_page();
    }

    fn page_input(&mut self, id: &str, value: &str) {
        match id {
            "#opened" => {
                self.read_members();
                if let Some(answer) = self.host.ask(method::PEOPLE_FRIENDS, json!({}), "friends") {
                    self.reply("friends", answer);
                }
                self.draw_page();
            }
            "pick.people" => self.pick_person = value.to_owned(),
            "pick.activities" => self.pick_activity = value.to_owned(),
            "add.people" => {
                let candidates = self.person_candidates();
                if let Some(person) = candidates.iter().find(|person| person.name == self.pick_person).or(candidates.first()) {
                    self.ignored_people.push(person.clone());
                    self.save_lists();
                }
            }
            "add.activities" => {
                let seen: Vec<String> = self.seen.iter().filter(|name| !self.ignored_activities.contains(*name)).cloned().collect();
                if let Some(name) = seen.iter().find(|name| **name == self.pick_activity).or(seen.first()) {
                    self.ignored_activities.push(name.clone());
                    self.save_lists();
                }
            }
            other => {
                if let Some(index) = other.strip_prefix("remove.people.").and_then(|index| index.parse::<usize>().ok()) {
                    if index < self.ignored_people.len() {
                        self.ignored_people.remove(index);
                        self.save_lists();
                    }
                } else if let Some(index) = other.strip_prefix("remove.activities.").and_then(|index| index.parse::<usize>().ok())
                    && index < self.ignored_activities.len()
                {
                    self.ignored_activities.remove(index);
                    self.save_lists();
                }
            }
        }
    }
}

impl Badge for Activities {
    fn member(&mut self, request: MemberRequest) -> Option<Value> {
        self.start();
        if !self.host.boolean("member_list") || (request.bot && self.host.boolean("bots")) {
            return None;
        }
        let person = kit::text::discord_id(&request.member).unwrap_or(&request.member).to_owned();
        if self.ignored(&person) {
            return None;
        }
        self.read_members();
        let (kind, name) = read_line(self.lines.get(&person)?)?;
        if !self.wanted(kind, &name) {
            return None;
        }
        let (icon, text) = badge_parts(&[(kind, name)], self.host.boolean("special_first"), self.host.boolean("names"))?;
        // The native activity icon is a bare green vector icon: the same, in the theme's success green.
        MemberBadge::new(&text, "success").icon(icon).look(BadgeLook::Plain).into_answer()
    }
}

impl Plugin for Activities {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "stale" {
            self.fresh = false;
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw_page();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        match input {
            Input::Menu { action, target } if action == "hide" => {
                let id = kit::text::discord_id(&target).unwrap_or(&target).to_owned();
                if let Some(index) = self.ignored_people.iter().position(|person| kit::text::discord_id(&person.id).unwrap_or(&person.id) == id) {
                    self.ignored_people.remove(index);
                    ui::toast("Their activity icons show again once the member list redraws");
                } else {
                    self.read_members();
                    let name = self.names.get(&id).cloned().unwrap_or_else(|| "Someone".to_owned());
                    ui::toast(&format!("Hid {name}'s activity icons, once the member list redraws"));
                    let avatar = self.avatars.get(&id).cloned().unwrap_or_default();
                    self.ignored_people.push(Person { id: target.clone(), name, avatar });
                }
                self.save_lists();
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => self.page_input(&id, &value),
            _ => {}
        }
    }
}

yapfast_plugin!(Activities);
kit::export!(member_decorate: Activities);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_list_lines() {
        assert_eq!(read_line("Playing Factorio"), Some((Kind::Playing, "Factorio".into())));
        assert_eq!(read_line("Listening to Spotify"), Some((Kind::Spotify, "Spotify".into())));
        assert_eq!(read_line("Listening to Podcasts"), Some((Kind::Listening, "Podcasts".into())));
        assert_eq!(read_line("Competing in Chess"), Some((Kind::Competing, "Chess".into())));
        assert_eq!(read_line("feeling great"), None);
        assert_eq!(read_line("Playing "), None);
    }

    #[test]
    fn badges() {
        let both = [(Kind::Playing, "Factorio".to_owned()), (Kind::Spotify, "Spotify".to_owned())];
        assert_eq!(badge(&both, true, false).unwrap(), "🎵🎮");
        assert_eq!(badge(&both, false, false).unwrap(), "🎮🎵");
        assert_eq!(badge(&both[..1], true, true).unwrap(), "🎮 Factorio");
        assert_eq!(badge(&[(Kind::Playing, "A very long game name indeed".into())], true, true).unwrap().chars().count(), 16);
        assert!(badge(&[], true, true).is_none());
    }

    #[test]
    fn member_marks() {
        let both = [(Kind::Playing, "Factorio".to_owned()), (Kind::Spotify, "Spotify".to_owned())];
        assert_eq!(badge_parts(&both, true, false).unwrap(), ("music", "+1".to_owned()));
        assert_eq!(badge_parts(&both[..1], false, true).unwrap(), ("gamepad", "Factorio".to_owned()));
        assert_eq!(badge_parts(&both[..1], false, false).unwrap(), ("gamepad", String::new()));
        assert!(badge_parts(&[], true, true).is_none());
    }
}
