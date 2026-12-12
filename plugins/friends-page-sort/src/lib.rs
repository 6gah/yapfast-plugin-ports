//! Friends Page Sort: orders the friends page and adds to each friend's row.
//!
//! Re-implemented from the behaviour of BetterDiscord's BetterFriendList
//! (DevilBro), Vencord's SortFriendRequests (Megu) and Equicord's SortFriends
//! (Megu, CallMeGii); no code of them is used. Yapfast's friends page already
//! has the Online and All tabs, a search and Pending; this adds what it lacks:
//! a sort (name, status, friends since, mutual servers), favorites on top,
//! hidden friends, and since when each friendship has lasted and the mutual
//! servers after each name. All of it is one `ui.mark_place` mark per friend
//! (`order`, `hidden`, badges, tooltip); the friends list gives each date
//! (`people.friends`' `since`), a friend's profile gives their mutual servers.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use kit::rail::{self, PlaceMark, Spot};
use kit::{Host, MemberBadge, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const DAY_MS: f64 = 86_400_000.0;
/// Wait after a presence change before the rows are ordered again, so a burst
/// of friends coming online is one reorder.
const SETTLE_MS: u64 = 1500;

/// What a mutual-servers lookup kept about one friend.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mutual {
    pub servers: Vec<String>,
    pub friends: u64,
}

/// One friend, as the sort sees them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub since: Option<u64>,
    /// 0 online, 1 idle, 2 do not disturb, 3 offline or not heard of yet.
    pub status: u8,
    pub mutual: Option<usize>,
    pub favorite: bool,
}

/// The friends' ids in the order the settings ask for; `None` leaves Yapfast's
/// own order. A friend the key can't tell apart (no date, no lookup yet)
/// sorts after the rest, whichever way it goes; ties are by name.
pub fn order(entries: &[Entry], sort: &str, reverse: bool, favorites_first: bool) -> Vec<String> {
    let mut list: Vec<&Entry> = entries.iter().collect();
    let by_name = |a: &Entry, b: &Entry| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id));
    list.sort_by(|a, b| {
        let favorites = if favorites_first { b.favorite.cmp(&a.favorite) } else { std::cmp::Ordering::Equal };
        let key = match sort {
            "name" => {
                let order = by_name(a, b);
                if reverse { order.reverse() } else { order }
            }
            "status" => {
                let order = a.status.cmp(&b.status);
                (if reverse { order.reverse() } else { order }).then_with(|| by_name(a, b))
            }
            "since" => unknown_last(a.since, b.since, reverse).then_with(|| by_name(a, b)),
            "mutual_servers" => unknown_last(a.mutual, b.mutual, reverse).then_with(|| by_name(a, b)),
            _ => std::cmp::Ordering::Equal,
        };
        favorites.then(key)
    });
    list.into_iter().map(|entry| entry.id.clone()).collect()
}

/// Smaller first (earlier friendships, fewer servers), or larger when
/// reversed; a missing value is last either way.
fn unknown_last<T: Ord>(a: Option<T>, b: Option<T>, reverse: bool) -> std::cmp::Ordering {
    match (a, b) {
        (Some(a), Some(b)) => {
            let order = a.cmp(&b);
            if reverse { order.reverse() } else { order }
        }
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

/// `3 Mar 2024`.
pub fn date(ms: u64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let days = (ms / 86_400_000) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{day} {} {year}", MONTHS[(month - 1) as usize])
}

/// `5 days`, `3 months`, `2 years`: the biggest whole unit.
pub fn length(days: f64) -> String {
    let days = days.max(0.0).floor() as u64;
    let plural = |n: u64, word: &str| if n == 1 { format!("1 {word}") } else { format!("{n} {word}s") };
    if days < 31 {
        return plural(days, "day");
    }
    let months = ((days + 1) as f64 / 30.4375).floor() as u64;
    if months < 12 { plural(months, "month") } else { plural(months / 12, "year") }
}

fn bare(person: &str) -> String {
    kit::text::person_id(person).to_owned()
}

fn status_rank(word: &str) -> u8 {
    match word {
        "online" => 0,
        "idle" => 1,
        "dnd" => 2,
        _ => 3,
    }
}

#[derive(Default)]
struct Friends {
    host: Host,
    started: bool,
    clock: kit::Clock,
    /// Friends by bare id: name and since when.
    names: BTreeMap<String, String>,
    since: HashMap<String, u64>,
    status: HashMap<String, u8>,
    servers: HashMap<String, String>,
    mutual: HashMap<String, Mutual>,
    favorites: Vec<String>,
    hidden: Vec<String>,
    /// The mark last given for each friend, so only what changed is sent.
    sent: HashMap<String, Value>,
    queue: VecDeque<String>,
    asking: Option<String>,
    resting: bool,
    /// Lookup answers not yet written to storage (written every 10 and when the queue empties).
    answers_unsaved: u32,
    settling: bool,
}

impl Friends {
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        self.host.read_all();
        self.clock.read();
        self.mutual = self.host.get("mutual").unwrap_or_default();
        self.favorites = self.host.get("favorites").unwrap_or_default();
        self.hidden = self.host.get("hidden").unwrap_or_default();
        self.ask_lists();
        self.page();
    }

    fn ask_lists(&mut self) {
        for (method, tag) in [(method::PEOPLE_FRIENDS, "friends"), (method::SERVERS_LIST, "servers"), (method::PEOPLE_MEMBERS, "members")] {
            if let Some(answer) = self.host.ask(method, json!({}), tag) {
                self.reply(tag, answer);
            }
        }
    }

    fn entries(&self) -> Vec<Entry> {
        self.names
            .iter()
            .map(|(id, name)| Entry {
                id: id.clone(),
                name: name.clone(),
                since: self.since.get(id).copied(),
                status: self.status.get(id).copied().unwrap_or(3),
                mutual: self.mutual.get(id).map(|mutual| mutual.servers.len()),
                favorite: self.favorites.contains(id) && self.host.boolean("add_favorized_category"),
            })
            .collect()
    }

    /// Gives every friend's row its mark; a friend whose mark didn't change is not sent again.
    fn draw(&mut self) {
        let sort = self.host.string("sort_by");
        let favorites_first = self.host.boolean("add_favorized_category");
        let entries = self.entries();
        let ranked = order(&entries, &sort, self.host.boolean("sort_reverse"), favorites_first);
        let positions: HashMap<&str, i32> = ranked.iter().enumerate().map(|(at, id)| (id.as_str(), at as i32)).collect();
        // With Yapfast's own order only the favorites are ordered, ahead of the rest.
        let ordered_all = sort != "yapfast";
        let now = self.clock.last();
        let mut seen = HashSet::new();
        for entry in &entries {
            seen.insert(entry.id.clone());
            let mut mark = PlaceMark::friend(&entry.id);
            if ordered_all || entry.favorite {
                if let Some(at) = positions.get(entry.id.as_str()) {
                    mark = mark.order(*at);
                }
            }
            if self.host.boolean("add_hidden_category") && self.hidden.contains(&entry.id) {
                mark = mark.hidden(true);
            }
            if entry.favorite && self.host.boolean("favorite_badge") {
                mark = mark.badge(MemberBadge::new("", "warning").icon("star"));
            }
            let mut lines = Vec::new();
            if self.host.boolean("add_relationship_date")
                && let Some(since) = entry.since
            {
                let days = now.saturating_sub(since) as f64 / DAY_MS;
                let text = if self.host.string("date_style") == "length" { length(days) } else { date(since) };
                mark = mark.badge(MemberBadge::new(&text, "muted"));
                lines.push(format!("Friends since {} ({})", date(since), length(days)));
            }
            if self.host.boolean("add_mutual_guild")
                && let Some(mutual) = self.mutual.get(&entry.id)
            {
                let count = mutual.servers.len();
                mark = mark.badge(MemberBadge::new(&if count == 1 { "1 server".to_owned() } else { format!("{count} servers") }, "muted"));
                let names: Vec<&str> = mutual.servers.iter().filter_map(|id| self.servers.get(id).map(String::as_str)).collect();
                if !names.is_empty() {
                    lines.push(format!("Mutual servers: {}", names.join(", ")));
                }
                if mutual.friends > 0 {
                    lines.push(format!("{} mutual friends", mutual.friends));
                }
            }
            if !lines.is_empty() {
                mark = mark.tooltip(&lines.join("\n"));
            }
            let request = mark.request().payload;
            if self.sent.get(&entry.id) == Some(&request) {
                continue;
            }
            if mark.is_empty() {
                if self.sent.remove(&entry.id).is_some() {
                    rail::clear(Spot::Friend, &entry.id).done();
                }
                continue;
            }
            mark.send();
            self.sent.insert(entry.id.clone(), request);
        }
        // Someone who stopped being a friend loses their mark.
        let gone: Vec<String> = self.sent.keys().filter(|id| !seen.contains(*id)).cloned().collect();
        for id in gone {
            rail::clear(Spot::Friend, &id).done();
            self.sent.remove(&id);
        }
    }

    fn wants_mutual(&self) -> bool {
        self.host.boolean("add_mutual_guild")
    }

    fn fill_queue(&mut self) {
        if !self.wants_mutual() {
            self.queue.clear();
            return;
        }
        let todo: Vec<String> = self.names.keys().filter(|id| !self.mutual.contains_key(*id) && !self.queue.contains(id) && self.asking.as_ref() != Some(*id)).cloned().collect();
        self.queue.extend(todo);
        self.pump();
    }

    fn pump(&mut self) {
        if self.asking.is_some() || self.resting {
            return;
        }
        let Some(person) = self.queue.pop_front() else { return };
        self.asking = Some(person.clone());
        let tag = format!("profile:{person}");
        if let Some(answer) = self.host.ask(method::PEOPLE_PROFILE, json!({ "person": person }), &tag) {
            self.reply(&tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        match tag {
            "friends" => {
                if let HostReturn::Ok(Value::Array(friends)) = answer {
                    self.names.clear();
                    for friend in &friends {
                        let Some(id) = friend["id"].as_str() else { continue };
                        let id = bare(id);
                        let name = friend["display_name"].as_str().or(friend["name"].as_str()).unwrap_or(&id).to_owned();
                        if let Some(since) = friend["since"].as_u64() {
                            self.since.insert(id.clone(), since);
                        }
                        self.names.insert(id, name);
                    }
                    self.draw();
                    self.fill_queue();
                    self.page();
                } else {
                    yapfast_pdk::log::warn("the friends list didn't come");
                }
            }
            "members" => {
                // The only presence the host hands over at once: the open conversation's members.
                // A status heard as an event is newer, so it is never overwritten.
                if let HostReturn::Ok(Value::Array(members)) = answer {
                    for member in &members {
                        if let (Some(person), Some(word)) = (member["person"].as_str(), member["presence"].as_str()) {
                            self.status.entry(bare(person)).or_insert_with(|| status_rank(word));
                        }
                    }
                    self.draw();
                    self.page();
                }
            }
            "servers" => {
                if let HostReturn::Ok(Value::Array(servers)) = answer {
                    self.servers = servers.iter().filter_map(|server| Some((bare(server["id"].as_str()?), server["name"].as_str()?.to_owned()))).collect();
                    self.draw();
                }
            }
            _ => {
                let Some(person) = tag.strip_prefix("profile:") else { return };
                if self.asking.as_deref() == Some(person) {
                    self.asking = None;
                }
                match answer {
                    HostReturn::Ok(profile) => {
                        let servers: Vec<String> = profile["mutual_servers"].as_array().map(|list| list.iter().filter_map(|server| server["id"].as_str().map(bare)).collect()).unwrap_or_default();
                        self.mutual.insert(person.to_owned(), Mutual { servers, friends: profile["mutual_friends"].as_u64().unwrap_or(0) });
                        if let Some(since) = profile["friend_since_ms"].as_u64() {
                            self.since.entry(person.to_owned()).or_insert(since);
                        }
                        self.answers_unsaved += 1;
                        if self.answers_unsaved >= 10 || self.queue.is_empty() {
                            self.answers_unsaved = 0;
                            self.host.put("mutual", &self.mutual);
                        }
                        self.draw();
                    }
                    HostReturn::Unsupported => {
                        self.queue.clear();
                        yapfast_pdk::log::warn("people.profile is unsupported here; mutual servers need it");
                        return;
                    }
                    other => {
                        // A failed lookup is quiet and kept as nothing, so it is tried again at the next start.
                        yapfast_pdk::log::warn(format!("couldn't read a profile: {other:?}"));
                    }
                }
                if !self.queue.is_empty() {
                    self.resting = true;
                    let gap = (self.host.number("lookup_seconds").max(1.0) * 1000.0) as u64;
                    let _ = yapfast_pdk::timers::after(gap, "next");
                }
                self.page();
            }
        }
    }

    fn toggle(&mut self, action: &str, target: &str) {
        let person = bare(target);
        let Some(name) = self.names.get(&person).cloned() else {
            ui::toast("They aren't on your friends list.");
            return;
        };
        if action == "favorite" {
            let was = self.favorites.contains(&person);
            self.favorites.retain(|id| *id != person);
            if !was {
                self.favorites.push(person.clone());
                // A favorite is never hidden.
                self.hidden.retain(|id| *id != person);
            }
            ui::toast(&if was { format!("{name} is not a favorite any more.") } else { format!("{name} is a favorite now.") });
        } else {
            let was = self.hidden.contains(&person);
            self.hidden.retain(|id| *id != person);
            if !was {
                self.hidden.push(person.clone());
                self.favorites.retain(|id| *id != person);
            }
            ui::toast(&if was { format!("{name} is back on your friends list.") } else { format!("{name} is hidden from your friends list. Show them again in the plugin's settings.") });
        }
        self.save();
        self.draw();
        self.page();
    }

    fn save(&mut self) {
        self.host.put("favorites", &self.favorites);
        self.host.put("hidden", &self.hidden);
    }

    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = vec![
            ui::row([ui::muted("Orders the friends page and adds to each friend's row. Online, All, Pending and the search are Yapfast's own.")]),
            ui::row([ui::caption("Sorting")]),
            form(&["sort_by", "sort_reverse", "add_favorized_category", "favorite_badge", "add_hidden_category"]),
            ui::row([ui::caption("On each friend")]),
            form(&["add_relationship_date", "date_style", "add_mutual_guild", "lookup_seconds"]),
        ];
        let friends = self.names.len();
        let shown_hidden: Vec<&String> = self.hidden.iter().filter(|id| self.names.contains_key(*id)).collect();
        let shown_favorites: Vec<&String> = self.favorites.iter().filter(|id| self.names.contains_key(*id)).collect();
        rows.push(ui::row([ui::caption(&format!("Your friends \u{b7} {friends}"))]));
        let online = self.status.iter().filter(|(id, status)| **status < 3 && self.names.contains_key(*id)).count();
        rows.push(ui::row([ui::muted(&format!("{online} around now, {} favorites, {} hidden.", shown_favorites.len(), shown_hidden.len()))]));
        if self.wants_mutual() {
            let done = self.names.keys().filter(|id| self.mutual.contains_key(*id)).count();
            rows.push(ui::row([ui::setting(
                &format!("Mutual servers: {done} of {friends} friends looked up"),
                "Asked one friend at a time and kept. Look up again to read every friend's servers anew.",
                ui::small(ui::secondary("relookup", "Look up again")),
            )]));
        }
        if !shown_favorites.is_empty() {
            let items = shown_favorites.iter().map(|id| ui::row([ui::list_row("", &self.names[*id], "", true, [ui::small(ui::secondary(&format!("unfavorite:{id}"), "Remove"))])]));
            rows.extend(ui::group("Favorites", items));
        }
        if !shown_hidden.is_empty() {
            let items = shown_hidden.iter().map(|id| ui::row([ui::list_row("", &self.names[*id], "", true, [ui::small(ui::secondary(&format!("show:{id}"), "Show"))])]));
            rows.extend(ui::group("Hidden friends", items));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for Friends {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        self.clock.read();
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            // A date's length reads from the time as of now.
            self.sent.clear();
            self.draw();
            self.fill_queue();
            self.page();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.start();
        match event.kind().to_string().as_str() {
            "presence" => {
                let payload = event.payload();
                let (Some(person), Some(word)) = (payload["person"].as_str(), payload["presence"].as_str()) else { return Ok(()) };
                let person = bare(person);
                let rank = status_rank(word);
                if self.status.insert(person.clone(), rank) != Some(rank) && self.names.contains_key(&person) && self.host.string("sort_by") == "status" && !self.settling {
                    self.settling = true;
                    let _ = yapfast_pdk::timers::after(SETTLE_MS, "settle");
                }
            }
            "relationship_add" | "relationship_remove" => self.ask_lists(),
            _ => {}
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        self.start();
        self.clock.read();
        match tag {
            "next" => {
                self.resting = false;
                self.pump();
            }
            "settle" => {
                self.settling = false;
                self.draw();
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        match input {
            Input::Menu { action, target } if action == "favorite" || action == "hide" => self.toggle(&action, &target),
            Input::Widget { slot, id, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.page();
                } else if id == "relookup" {
                    self.mutual.clear();
                    self.host.put("mutual", &self.mutual);
                    self.sent.clear();
                    self.draw();
                    self.fill_queue();
                    self.page();
                } else if let Some(person) = id.strip_prefix("show:") {
                    self.hidden.retain(|hidden| hidden != person);
                    self.save();
                    self.draw();
                    self.page();
                } else if let Some(person) = id.strip_prefix("unfavorite:") {
                    self.favorites.retain(|favorite| favorite != person);
                    self.save();
                    self.draw();
                    self.page();
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Friends);

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, name: &str, since: Option<u64>, status: u8, mutual: Option<usize>, favorite: bool) -> Entry {
        Entry { id: id.into(), name: name.into(), since, status, mutual, favorite }
    }

    fn sample() -> Vec<Entry> {
        vec![
            entry("1", "bob", Some(300), 3, Some(2), false),
            entry("2", "Ada", Some(100), 0, Some(5), false),
            entry("3", "cy", None, 1, None, true),
            entry("4", "Dee", Some(200), 2, Some(2), false),
        ]
    }

    #[test]
    fn name_ignores_case_and_reverses() {
        assert_eq!(order(&sample(), "name", false, false), ["2", "1", "3", "4"]);
        assert_eq!(order(&sample(), "name", true, false), ["4", "3", "1", "2"]);
    }

    #[test]
    fn status_puts_online_first_then_names() {
        assert_eq!(order(&sample(), "status", false, false), ["2", "3", "4", "1"]);
        assert_eq!(order(&sample(), "status", true, false), ["1", "4", "3", "2"]);
    }

    #[test]
    fn since_is_oldest_first_and_unknown_last_either_way() {
        assert_eq!(order(&sample(), "since", false, false), ["2", "4", "1", "3"]);
        assert_eq!(order(&sample(), "since", true, false), ["1", "4", "2", "3"]);
    }

    #[test]
    fn mutual_servers_count_with_ties_by_name() {
        assert_eq!(order(&sample(), "mutual_servers", false, false), ["1", "4", "2", "3"]);
        assert_eq!(order(&sample(), "mutual_servers", true, false), ["2", "1", "4", "3"]);
    }

    #[test]
    fn favorites_come_first_in_any_sort() {
        assert_eq!(order(&sample(), "name", false, true)[0], "3");
        assert_eq!(order(&sample(), "since", false, true), ["3", "2", "4", "1"]);
    }

    #[test]
    fn dates_and_lengths_read_plainly() {
        assert_eq!(date(1_709_424_000_000), "3 Mar 2024");
        assert_eq!(length(0.0), "0 days");
        assert_eq!(length(12.0), "12 days");
        assert_eq!(length(100.0), "3 months");
        assert_eq!(length(800.0), "2 years");
        assert_eq!(length(366.0), "1 year");
    }

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }
}
