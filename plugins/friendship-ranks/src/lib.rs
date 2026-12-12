//! Friendship Ranks: a badge for how long you've been friends with someone.
//!
//! Re-implemented from the behaviour of Equicord's FriendshipRanks (GPL-3.0);
//! no code of it is used. The ranks, their days and their words are a list
//! the person edits. When each friendship began is in the friends list
//! (`people.friends`' `since`), read all at once and kept; a friend the list
//! has no date for is looked up in `people.profile` (`friend_since_ms`), one
//! at a time. A profile that opens (`profile_open`) gets its badge for that
//! person alone.

use std::collections::{HashMap, VecDeque};

use kit::{AuthorBadge, Badge, Decorate, DecorateRequest, Decoration, Host, MemberRequest, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const DAY_MS: f64 = 86_400_000.0;
/// The time between two lookups, so a long friends list doesn't become a
/// burst of requests to Discord.
const SPACING_MS: u64 = 1500;

/// One rank: from how many days, and what it's called.
#[derive(Clone, Debug, PartialEq)]
pub struct Rank {
    pub name: String,
    pub days: f64,
    pub description: String,
    pub mark: String,
}

/// The ranks a list setting's rows name, lowest first; a row without a name
/// is left out.
pub fn ranks(rows: &[yapfast_pdk::json::Map<String, Value>]) -> Vec<Rank> {
    let mut ranks: Vec<Rank> = rows
        .iter()
        .filter_map(|row| {
            let name = kit::field(row, "name").trim().to_owned();
            if name.is_empty() {
                return None;
            }
            let days = row.get("days").and_then(|days| days.as_f64().or_else(|| days.as_str()?.trim().parse().ok())).unwrap_or(0.0).max(0.0);
            Some(Rank { name, days, description: kit::field(row, "description"), mark: kit::field(row, "mark").trim().to_owned() })
        })
        .collect();
    ranks.sort_by(|a, b| a.days.total_cmp(&b.days));
    ranks
}

/// The rank of a friendship `days` long: the highest whose days it reached.
pub fn rank_of(ranks: &[Rank], days: f64) -> Option<&Rank> {
    ranks.iter().rev().find(|rank| days >= rank.days)
}

/// `12 days`, `3 months`, `1 year and 2 months`.
pub fn length(days: f64) -> String {
    let days = days.max(0.0).floor() as u64;
    let plural = |n: u64, word: &str| if n == 1 { format!("1 {word}") } else { format!("{n} {word}s") };
    if days < 31 {
        return plural(days, "day");
    }
    let months = ((days + 1) as f64 / 30.4375).floor() as u64;
    if months < 12 {
        return plural(months, "month");
    }
    let (years, months) = (months / 12, months % 12);
    if months == 0 {
        plural(years, "year")
    } else {
        format!("{} and {}", plural(years, "year"), plural(months, "month"))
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

/// The original's picture of a rank with one of its names, packed with the
/// plugin (`assets/ranks`).
pub fn picture(rank: &Rank) -> Option<String> {
    let name = rank.name.trim().to_lowercase();
    ["sprout", "blooming", "burning", "fighter", "star", "royal", "besties"]
        .contains(&name.as_str())
        .then(|| format!("asset:assets/ranks/{name}.png"))
}

/// The original's rank dialog: the rank's picture and name, then its words.
pub fn rank_dialog(rank: &Rank, tip: &str) -> Vec<Value> {
    // The first row is a lone title, so the window promotes it to the dialog's own title.
    let (title, picture) = match picture(rank) {
        Some(src) => (rank.name.clone(), Some(src)),
        None => (label(rank, "mark_name"), None),
    };
    let words = if rank.description.is_empty() { tip } else { rank.description.as_str() };
    let mut body = Vec::new();
    if let Some(src) = picture {
        let mut icon = ui::image(&src, "rank icon");
        icon["width"] = json!(22);
        icon["height"] = json!(22);
        body.push(icon);
    }
    // Left-aligned like Yapfast's own dialogs (a centred row's wrapped text starts at the left edge).
    body.push(ui::text(words));
    vec![ui::row([ui::title(&title)]), ui::row(body)]
}

/// A rank as a badge says it: the mark, the name, or both.
pub fn label(rank: &Rank, style: &str) -> String {
    match style {
        "mark" if !rank.mark.is_empty() => rank.mark.clone(),
        "name" => rank.name.clone(),
        _ if rank.mark.is_empty() => rank.name.clone(),
        _ => format!("{} {}", rank.mark, rank.name),
    }
}

#[derive(Default)]
struct Ranks {
    host: Host,
    started: bool,
    /// Friends, by bare id, and their names.
    friends: HashMap<String, String>,
    friends_at: u64,
    /// The time, read outside the 16 ms calls (decorations, member badges).
    clock: kit::Clock,
    /// When each friendship began, by bare id.
    since: HashMap<String, u64>,
    queue: VecDeque<String>,
    asking: Option<String>,
    resting: bool,
    /// The people whose profiles opened lately (a badge is drawn for each):
    /// the bare id, and the person as the event named them.
    shown: Vec<(String, String)>,
}

fn bare(person: &str) -> String {
    kit::text::person_id(person).to_owned()
}

impl Ranks {
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        self.host.read_all();
        self.clock.read();
        // A decoration reads the clock as last read; this keeps it current.
        let _ = yapfast_pdk::timers::every(60_000, "clock");
        self.since = self.host.get("since").unwrap_or_default();
        self.refresh_friends();
        // Nothing for everyone: each profile that opens gets its own badge.
        ui::clear_slot("profile.badges");
        self.draw_page();
    }

    fn ranks(&self) -> Vec<Rank> {
        ranks(&self.host.rows("ranks"))
    }

    fn refresh_friends(&mut self) {
        self.friends_at = self.clock.last();
        if let Some(answer) = self.host.ask(method::PEOPLE_FRIENDS, json!({}), "friends") {
            self.reply("friends", answer);
        }
    }

    /// The friendship's days and rank, when it's known.
    fn standing(&self, person: &str) -> Option<(f64, Rank, u64)> {
        let since = *self.since.get(person)?;
        let days = self.clock.last().saturating_sub(since) as f64 / DAY_MS;
        let ranks = self.ranks();
        Some((days, rank_of(&ranks, days)?.clone(), since))
    }

    fn words(&self, person: &str) -> Option<(Rank, String)> {
        let (days, rank, since) = self.standing(person)?;
        let mut tip = format!("{}: friends for {} (since {})", rank.name, length(days), date(since));
        if !rank.description.is_empty() {
            tip.push_str(&format!(". {}", rank.description));
        }
        Some((rank, tip))
    }

    /// Asks when a friendship began, unless it's known or already asked.
    fn want(&mut self, person: &str) {
        if self.since.contains_key(person) || self.asking.as_deref() == Some(person) || self.queue.iter().any(|queued| queued == person) {
            return;
        }
        self.queue.push_back(person.to_owned());
        self.pump();
    }

    fn pump(&mut self) {
        if self.asking.is_some() || self.resting {
            return;
        }
        let Some(person) = self.queue.pop_front() else { return };
        self.asking = Some(person.clone());
        let tag = format!("since:{person}");
        if let Some(answer) = self.host.ask(method::PEOPLE_PROFILE, json!({ "person": person }), &tag) {
            self.reply(&tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "friends" {
            match answer {
                HostReturn::Ok(Value::Array(friends)) => {
                    self.friends = friends
                        .iter()
                        .filter_map(|friend| Some((bare(friend["id"].as_str()?), friend["name"].as_str().unwrap_or("").to_owned())))
                        .collect();
                    // The friends list says when each friendship began (`since`),
                    // all at once; only a friend it has none for is looked up.
                    let mut learned = false;
                    for friend in &friends {
                        if let (Some(id), Some(since)) = (friend["id"].as_str(), friend["since"].as_u64())
                            && self.since.insert(bare(id), since) != Some(since)
                        {
                            learned = true;
                        }
                    }
                    if learned {
                        self.host.put("since", &self.since);
                    }
                    // Friendships that ended don't keep a rank.
                    let before = self.since.len();
                    self.since.retain(|person, _| self.friends.contains_key(person));
                    if self.since.len() != before {
                        self.host.put("since", &self.since);
                    }
                    if self.host.boolean("lookup_all") {
                        let mut all: Vec<String> = self.friends.keys().cloned().collect();
                        all.sort();
                        for person in all {
                            self.want(&person);
                        }
                    }
                    kit::redecorate();
                }
                other => yapfast_pdk::log::warn(format!("the friends list didn't come: {other:?}")),
            }
            self.draw_page();
            return;
        }
        let Some(person) = tag.strip_prefix("since:") else { return };
        if self.asking.as_deref() == Some(person) {
            self.asking = None;
        }
        match answer {
            HostReturn::Ok(profile) => {
                if let Some(since) = profile["friend_since_ms"].as_u64() {
                    self.since.insert(person.to_owned(), since);
                    self.host.put("since", &self.since);
                    kit::redecorate();
                    if self.shown.iter().any(|(shown, _)| shown == person) {
                        self.draw_badges();
                    }
                }
            }
            HostReturn::Unsupported => {
                // This Yapfast can't read profiles: nothing more to ask.
                self.queue.clear();
                yapfast_pdk::log::warn("people.profile is unsupported here; ranks need it");
                return;
            }
            other => yapfast_pdk::log::warn(format!("couldn't read when a friendship began: {other:?}")),
        }
        if !self.queue.is_empty() {
            self.resting = true;
            kit::post(method::TIMERS_AFTER, json!({ "interval_ms": SPACING_MS, "tag": "next" }));
        }
        self.draw_page();
    }

    /// The badge of each profile that opened lately, drawn for that person
    /// alone: their rank and how long you've been friends; nothing for
    /// anyone who isn't a friend.
    fn draw_badges(&self) {
        if !self.host.boolean("profile") {
            ui::clear_slot("profile.badges");
            return;
        }
        for (person, named) in &self.shown {
            if !self.friends.contains_key(person) {
                ui::clear_slot_for("profile.badges", named);
                continue;
            }
            let name = self.friends.get(person).filter(|name| !name.is_empty()).cloned().unwrap_or_else(|| "them".to_owned());
            let row = match self.words(person) {
                // The original's profile badge: the rank's picture, its name
                // on hover, and the rank's dialog on a click.
                Some((rank, _)) => match picture(&rank) {
                    Some(src) => {
                        let mut icon = ui::tip(ui::image(&src, &rank.name), &rank.name);
                        icon["id"] = json!("rank");
                        icon["width"] = json!(22);
                        icon["height"] = json!(22);
                        icon["round"] = json!(true);
                        ui::row([icon])
                    }
                    None => ui::row([ui::tip(ui::badge(&label(&rank, "mark_name"), "accent"), &rank.name)]),
                },
                None => ui::row([ui::spinner(&format!("Asking when you and {name} became friends"))]),
            };
            ui::set_slot_for("profile.badges", named, ui::tree([row]));
        }
    }

    /// A profile opened: its badge is drawn for that person, and when the
    /// friendship began is looked up if the friends list didn't say.
    fn profile_opened(&mut self, named: &str) {
        let person = bare(named);
        self.shown.retain(|(shown, _)| *shown != person);
        self.shown.push((person.clone(), named.to_owned()));
        if self.shown.len() > 4 {
            self.shown.remove(0);
        }
        if self.known_friend(&person) {
            self.want(&person);
        }
        self.draw_badges();
    }

    fn draw_page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let ranks = self.ranks();
        let mut counts: Vec<usize> = vec![0; ranks.len()];
        let now = self.clock.read();
        for since in self.since.values() {
            let days = now.saturating_sub(*since) as f64 / DAY_MS;
            if let Some(index) = ranks.iter().rposition(|rank| days >= rank.days) {
                counts[index] += 1;
            }
        }
        let unknown = self.friends.keys().filter(|person| !self.since.contains_key(*person)).count();
        let mut rows = vec![
            ui::row([ui::muted("A badge on your friends for how long you've been friends: after their name on messages, in the member list and on their profile.")]),
            ui::row([ui::caption("Where it shows")]),
            form(&["chat", "members", "members_style", "profile", "style"]),
            form(&["ranks"]),
            ui::row([ui::caption(&format!("Your friends \u{b7} {}", self.friends.len()))]),
            ui::row([ui::muted(&format!("{} friends, {} of them with a date.", self.friends.len(), self.friends.len() - unknown))]),
        ];
        for (rank, count) in ranks.iter().zip(&counts) {
            let from = if rank.days <= 0.0 { "From the first day".to_owned() } else { format!("From {}", length(rank.days)) };
            let friends = if *count == 1 { "1 friend".to_owned() } else { format!("{count} friends") };
            rows.push(ui::row([ui::list_row("", &label(rank, "mark_name"), &from, false, [ui::badge(&friends, "muted")])]));
        }
        if unknown > 0 {
            rows.push(ui::row([ui::setting(
                &format!("{unknown} friends with no date"),
                &format!(
                    "The friends list gives most dates. A friend it has none for is looked up when they first show on screen, one every {:.1} seconds, and kept.",
                    SPACING_MS as f64 / 1000.0
                ),
                ui::small(ui::secondary("all", "Look up now")),
            )]));
        }
        rows.extend(ui::group("Looking up", [form(&["lookup_all"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn known_friend(&mut self, person: &str) -> bool {
        if self.friends.contains_key(person) {
            return true;
        }
        // Someone new on screen may be a new friend: ask again now and then.
        if self.clock.last().saturating_sub(self.friends_at) > 600_000 {
            self.refresh_friends();
        }
        self.friends.contains_key(person)
    }
}

impl Decorate for Ranks {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        self.start();
        let chat = self.host.string("chat");
        if chat == "off" || request.own {
            return None;
        }
        let person = bare(&request.author);
        if !self.known_friend(&person) {
            return None;
        }
        if chat == "friend" {
            return Decoration::author([AuthorBadge::new("Friend", "success").tip("Friend")]).into_answer();
        }
        match self.words(&person) {
            Some((rank, tip)) => Decoration::author([AuthorBadge::new(&label(&rank, &self.host.string("style")), "accent").tip(&tip)]).into_answer(),
            None => {
                self.want(&person);
                None
            }
        }
    }
}

impl Badge for Ranks {
    fn member(&mut self, request: MemberRequest) -> Option<Value> {
        self.start();
        if !self.host.boolean("members") || request.own {
            return None;
        }
        let person = bare(&request.member);
        if !self.known_friend(&person) {
            return None;
        }
        match self.words(&person) {
            Some((rank, _)) => Some(json!({ "text": ui::clip(&label(&rank, &self.host.string("members_style")), 16), "tone": "accent" })),
            None => {
                self.want(&person);
                None
            }
        }
    }
}

impl Plugin for Ranks {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        self.clock.read();
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            kit::redecorate();
            self.draw_badges();
            self.draw_page();
            if answers.settings.iter().any(|key| key == "lookup_all") && self.host.boolean("lookup_all") {
                self.refresh_friends();
            }
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.start();
        if let Some(opened) = kit::ProfileOpen::of(&event) {
            self.profile_opened(&opened.person);
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        self.start();
        self.clock.read();
        if tag == "next" {
            self.resting = false;
            self.pump();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        match input {
            Input::Menu { action, target } if action == "rank" => {
                let person = bare(&target);
                let name = self.friends.get(&person).filter(|name| !name.is_empty()).cloned().unwrap_or_else(|| "They".to_owned());
                let rows = match self.words(&person) {
                    Some((rank, tip)) => rank_dialog(&rank, &tip),
                    None if !self.known_friend(&person) => vec![
                        ui::row([ui::title("Friendship rank")]),
                        ui::row([ui::empty_state("users", &if name == "They" { "They aren't on your friends list".to_owned() } else { format!("{name} isn't on your friends list") }, "Ranks show for your friends only.")]),
                    ],
                    None => {
                        self.want(&person);
                        vec![ui::row([ui::title("Friendship rank")]), ui::row([ui::spinner("Asking Discord when your friendship began. Try again in a moment.")])]
                    }
                };
                ui::dialog_about(&target, ui::tree(rows));
            }
            Input::Widget { slot, id, subject, .. } if slot == "profile.badges" && id == "rank" => {
                if let Some((rank, tip)) = self.words(&bare(&subject)) {
                    ui::dialog_about(&subject, ui::tree(rank_dialog(&rank, &tip)));
                }
            }
            Input::Widget { slot, id, .. } if slot == "settings.page" => match id.as_str() {
                "#opened" => self.draw_page(),
                "all" => {
                    let mut all: Vec<String> = self.friends.keys().cloned().collect();
                    all.sort();
                    for person in all {
                        self.want(&person);
                    }
                    self.draw_page();
                }
                _ => {}
            },
            _ => {}
        }
    }
}

yapfast_plugin!(Ranks);
kit::export!(decorate: Ranks);
kit::export!(member_decorate: Ranks);

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::json::Map;

    fn row(name: &str, days: Value, mark: &str) -> Map<String, Value> {
        json!({ "name": name, "days": days, "description": "", "mark": mark }).as_object().unwrap().clone()
    }

    #[test]
    fn ranks_from_the_list() {
        let ranks = ranks(&[row("Star", json!(365), "⭐"), row("Sprout", json!(0), "🌱"), row("", json!(5), ""), row("Fighter", json!("182.5"), "")]);
        assert_eq!(ranks.iter().map(|rank| rank.name.as_str()).collect::<Vec<_>>(), ["Sprout", "Fighter", "Star"]);
        assert_eq!(rank_of(&ranks, 0.0).unwrap().name, "Sprout");
        assert_eq!(rank_of(&ranks, 200.0).unwrap().name, "Fighter");
        assert_eq!(rank_of(&ranks, 4000.0).unwrap().name, "Star");
        assert!(rank_of(&ranks[1..], 3.0).is_none());
        assert_eq!(label(&ranks[0], "mark_name"), "🌱 Sprout");
        assert_eq!(label(&ranks[0], "mark"), "🌱");
        assert_eq!(label(&ranks[1], "mark"), "Fighter");
    }

    #[test]
    fn lengths_and_dates() {
        assert_eq!(length(1.5), "1 day");
        assert_eq!(length(95.0), "3 months");
        assert_eq!(length(365.0), "1 year");
        assert_eq!(length(800.0), "2 years and 2 months");
        assert_eq!(date(1_709_424_000_000), "3 Mar 2024");
    }
}
