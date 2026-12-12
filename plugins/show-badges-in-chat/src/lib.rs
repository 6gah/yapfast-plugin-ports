//! Show Badges In Chat: a person's badges beside their name.
//!
//! Follows Equicord's ShowBadgesInChat (GPL-3.0, Inbestigator and KrystalSkull)
//! and BetterDiscord's ShowBadgesInChat (DevilBro): Discord's profile badges
//! (Nitro, HypeSquad, Early Supporter ...) and Vencord's and Equicord's donor
//! and contributor badges, drawn as pictures after the name in chat, in the
//! member list and in the DM list. Each kind of badge shows or hides and has a
//! position (Equicord's layout row); each of Discord's badges says where it
//! shows (BetterDiscord's chat, member list and DM list columns).
//!
//! Discord's badges come from `people.badges`, the same read Yapfast's own
//! profile card draws its badges from, as BetterDiscord's queue asks for
//! profiles: one person at a time, the next a second after the answer, a
//! request given up after thirty seconds, and each person kept for thirty
//! days. The people on screen in chat and the member list go first; the DM
//! list asks only for its first rows, as BetterDiscord asks only for the rows
//! it draws. Until a person's badges are known their row shows none, and no
//! room is kept for them. The donor lists are the two JSON files Vencord and
//! Equicord read, fetched once and then every six hours.

mod ids;

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use kit::{AuthorBadge, Badge, BadgeImage, Decorate, DecorateRequest, Decoration, Host, MemberBadge, MemberRequest, rows};
use yapfast_pdk::call::{self, HostReturn};
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Thirty days, as BetterDiscord keeps a person's badges.
const KEEP_MS: u64 = 30 * 24 * 3600 * 1000;
/// A person Discord wouldn't tell (a private profile, a bot, no answer) is
/// asked again after an hour.
const RETRY_MS: u64 = 3600 * 1000;
/// The donor lists are fetched again every six hours.
const LISTS_MS: u64 = 6 * 3600 * 1000;
/// How many people's badges are kept.
const KEPT: usize = 800;
/// BetterDiscord's queue: the next profile is asked a second after the last
/// one answered ...
const GAP_MS: u64 = 1000;
/// ... and one that never answered is given up after thirty seconds, so one
/// lost answer can't stop the queue.
const GIVE_UP_MS: u64 = 30_000;
/// The DM rows whose people are asked for: the first ones, the rows a DM list
/// shows. Further down a row shows what is kept from chat or the member list.
const DMS_ASKED: usize = 20;

const EQUICORD_FAVICON: &str = "https://equicord.org/assets/favicon.png";
const VENCORD_CONTRIBUTOR: &str = "https://cdn.discordapp.com/emojis/1092089799109775453.png";

/// The six kinds of badge, in the order the original draws them before its
/// positions are applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    EquicordDonor,
    EquicordContributor,
    VencordDonor,
    VencordContributor,
    DiscordProfile,
    DiscordNitro,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::EquicordDonor,
        Kind::EquicordContributor,
        Kind::VencordDonor,
        Kind::VencordContributor,
        Kind::DiscordProfile,
        Kind::DiscordNitro,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Kind::EquicordDonor => "equicord_donor",
            Kind::EquicordContributor => "equicord_contributor",
            Kind::VencordDonor => "vencord_donor",
            Kind::VencordContributor => "vencord_contributor",
            Kind::DiscordProfile => "discord_profile",
            Kind::DiscordNitro => "discord_nitro",
        }
    }
}

/// The three places badges are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chat,
    Members,
    Dms,
}

impl Place {
    fn setting(self) -> &'static str {
        match self {
            Place::Chat => "in_chat",
            Place::Members => "in_members",
            Place::Dms => "in_dms",
        }
    }
}

/// Whether a "where" choice (`all`, `chat`, `chat_members` ...) includes a place.
pub fn allows(choice: &str, place: Place) -> bool {
    match choice {
        "none" => false,
        "chat" => place == Place::Chat,
        "members" => place == Place::Members,
        "dms" => place == Place::Dms,
        "chat_members" => place != Place::Dms,
        "chat_dms" => place != Place::Members,
        "members_dms" => place != Place::Chat,
        _ => true,
    }
}

/// The settings key of the family one of Discord's badges belongs to, and
/// whether it is the Nitro badge. BetterDiscord groups a badge by its id with
/// the level and tenure stripped; this is the same grouping, by Discord's ids.
pub fn family(id: &str) -> (&'static str, bool) {
    match id {
        "staff" => ("staff", false),
        "partner" => ("partner", false),
        "certified_moderator" => ("certified_moderator", false),
        "hypesquad" => ("hypesquad_events", false),
        "hypesquad_house_1" => ("hypesquad_bravery", false),
        "hypesquad_house_2" => ("hypesquad_brilliance", false),
        "hypesquad_house_3" => ("hypesquad_balance", false),
        "bug_hunter_level_1" | "bug_hunter_level_2" => ("bug_hunter", false),
        "verified_developer" => ("early_bot_developer", false),
        "early_supporter" => ("early_supporter", false),
        "active_developer" => ("active_developer", false),
        "legacy_username" => ("legacy_username", false),
        "bot_commands" => ("app_commands", false),
        id if id.starts_with("premium") => ("nitro", true),
        id if id.starts_with("guild_booster") => ("server_booster", false),
        id if id.contains("quest") => ("quest", false),
        _ => ("other", false),
    }
}

/// One picture and what it says on hover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub src: String,
    pub tip: String,
}

/// One of a person's Discord badges, as `people.badges` gave it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discord {
    pub id: String,
    pub description: String,
    pub icon: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cached {
    /// When it was asked, in ms.
    pub at: u64,
    /// Whether Discord answered (a person it wouldn't tell is asked again
    /// sooner).
    pub ok: bool,
    pub badges: Vec<Discord>,
}

/// One entry of a donor list.
#[derive(Clone, Debug, Deserialize)]
struct Donor {
    tooltip: String,
    badge: String,
}

type Donors = HashMap<String, Vec<Donor>>;

/// What the settings say, read once for a decoration.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    pub places: [bool; 3],
    /// Each kind: shown, position.
    pub kinds: [(bool, i64); 6],
    /// Each Discord family's "where".
    pub wheres: HashMap<&'static str, String>,
}

impl Rules {
    fn read(host: &Host) -> Rules {
        let mut rules = Rules::default();
        for (slot, place) in [Place::Chat, Place::Members, Place::Dms].into_iter().enumerate() {
            rules.places[slot] = host.boolean(place.setting());
        }
        for (slot, kind) in Kind::ALL.into_iter().enumerate() {
            rules.kinds[slot] = (host.boolean(&format!("show_{}", kind.key())), host.integer(&format!("pos_{}", kind.key())));
        }
        for key in FAMILIES {
            rules.wheres.insert(key, host.string(&format!("where_{key}")));
        }
        rules
    }

    fn place(&self, place: Place) -> bool {
        self.places[match place {
            Place::Chat => 0,
            Place::Members => 1,
            Place::Dms => 2,
        }]
    }

    /// Whether any Discord badge could show anywhere.
    fn wants_discord(&self) -> bool {
        (self.kinds[4].0 || self.kinds[5].0) && self.places.iter().any(|on| *on)
    }
}

/// Every key `where_<key>` the manifest declares.
const FAMILIES: [&str; 17] = [
    "staff",
    "partner",
    "certified_moderator",
    "hypesquad_events",
    "hypesquad_bravery",
    "hypesquad_brilliance",
    "hypesquad_balance",
    "bug_hunter",
    "early_bot_developer",
    "early_supporter",
    "active_developer",
    "server_booster",
    "quest",
    "legacy_username",
    "app_commands",
    "other",
    "nitro",
];

/// The pictures to show for one person in one place, in the order the layout
/// puts them: by position, ties in the order the kinds are listed.
pub fn layout(rules: &Rules, place: Place, equicord: &[Donor2], vencord: &[Donor2], contributor: (bool, bool), discord: &[Discord]) -> Vec<Item> {
    let mut groups: Vec<(i64, usize, Vec<Item>)> = Vec::new();
    if !rules.place(place) {
        return Vec::new();
    }
    for (slot, kind) in Kind::ALL.into_iter().enumerate() {
        let (shown, position) = rules.kinds[slot];
        if !shown {
            continue;
        }
        let items: Vec<Item> = match kind {
            Kind::EquicordDonor => equicord.iter().map(|d| Item { src: d.1.clone(), tip: d.0.clone() }).collect(),
            Kind::VencordDonor => vencord.iter().map(|d| Item { src: d.1.clone(), tip: d.0.clone() }).collect(),
            Kind::EquicordContributor if contributor.0 => vec![Item { src: EQUICORD_FAVICON.to_owned(), tip: "Equicord Contributor".to_owned() }],
            Kind::VencordContributor if contributor.1 => vec![Item { src: VENCORD_CONTRIBUTOR.to_owned(), tip: "Vencord Contributor".to_owned() }],
            Kind::DiscordProfile | Kind::DiscordNitro => discord
                .iter()
                .filter(|badge| {
                    let (family, nitro) = family(&badge.id);
                    nitro == (kind == Kind::DiscordNitro) && !badge.icon.is_empty() && allows(rules.wheres.get(family).map_or("all", String::as_str), place)
                })
                .map(|badge| Item { src: badge.icon.clone(), tip: badge.description.clone() })
                .collect(),
            _ => Vec::new(),
        };
        if !items.is_empty() {
            groups.push((position, slot, items));
        }
    }
    groups.sort_by_key(|(position, slot, _)| (*position, *slot));
    groups.into_iter().flat_map(|(_, _, items)| items).collect()
}

/// A donor entry as (tooltip, picture).
pub type Donor2 = (String, String);

#[derive(Default)]
struct ShowBadges {
    host: Host,
    rules: Rules,
    equicord: HashMap<String, Vec<Donor2>>,
    vencord: HashMap<String, Vec<Donor2>>,
    lists_at: u64,
    discord: HashMap<String, Cached>,
    queue: VecDeque<String>,
    queued: HashSet<String>,
    /// The person being asked for, and when.
    asking: Option<(String, u64)>,
    /// When the next person may be asked.
    next_at: u64,
    timer_set: bool,
    dirty: bool,
    /// The DM rows marked, room -> the pictures they carry, so only a change is sent again.
    marked: HashMap<String, Vec<Item>>,
    clock: kit::Clock,
}

impl ShowBadges {
    /// The time as last read: a decoration or a member badge has 16 ms and asks
    /// the app nothing for it (`kit::Clock`).
    fn now(&self) -> u64 {
        self.clock.last()
    }

    fn load(&mut self) {
        self.host.read_all();
        self.rules = Rules::read(&self.host);
        if self.discord.is_empty()
            && let Some(kept) = self.host.get::<HashMap<String, Cached>>("badges")
        {
            let now = self.now();
            self.discord = kept.into_iter().filter(|(_, cached)| now.saturating_sub(cached.at) < KEEP_MS).collect();
        }
    }

    fn donors_of(map: &HashMap<String, Vec<Donor2>>, person: &str) -> Vec<Donor2> {
        map.get(person).cloned().unwrap_or_default()
    }

    fn items(&self, person: &str, place: Place) -> Vec<Item> {
        let id: u64 = person.parse().unwrap_or(0);
        let contributor = (ids::EQUICORD_DEVS.binary_search(&id).is_ok(), ids::VENCORD_DEVS.binary_search(&id).is_ok());
        let discord = self.discord.get(person).map(|cached| cached.badges.as_slice()).unwrap_or(&[]);
        layout(&self.rules, place, &Self::donors_of(&self.equicord, person), &Self::donors_of(&self.vencord, person), contributor, discord)
    }

    /// Asks Discord for a person's badges when they aren't kept (or the keeping is over).
    /// Someone on screen in chat or the member list (`first`) goes to the front of the
    /// queue, ahead of the DM list's people.
    fn need(&mut self, person: &str, first: bool) {
        if person.is_empty() || !self.rules.wants_discord() {
            return;
        }
        if self.asking.as_ref().is_some_and(|(asked, _)| asked == person) {
            return;
        }
        let now = self.now();
        let fresh = self.discord.get(person).is_some_and(|cached| now.saturating_sub(cached.at) < if cached.ok { KEEP_MS } else { RETRY_MS });
        if fresh {
            return;
        }
        if self.queued.contains(person) {
            if first && self.queue.front().is_none_or(|front| front != person) {
                self.queue.retain(|queued| queued != person);
                self.queue.push_front(person.to_owned());
            }
            return;
        }
        self.queued.insert(person.to_owned());
        if first {
            self.queue.push_front(person.to_owned());
        } else {
            self.queue.push_back(person.to_owned());
        }
        self.pump();
    }

    fn pump(&mut self) {
        let now = self.now();
        if let Some((person, at)) = self.asking.clone()
            && now.saturating_sub(at) >= GIVE_UP_MS
        {
            // Given up, as BetterDiscord's queue does: asked again when they show next.
            self.asking = None;
            self.queued.remove(&person);
            self.next_at = now;
        }
        if self.asking.is_none()
            && now >= self.next_at
            && let Some(person) = self.queue.pop_front()
        {
            self.asking = Some((person.clone(), now));
            if let Some(answer) = self.host.ask(method::PEOPLE_BADGES, json!({ "person": person }), &format!("b:{person}")) {
                self.keep(&person, answer);
            }
        }
        // The next ask, a give-up, or an answer that came inside the ask (a decoration's
        // own) is seen on the next beat.
        if (!self.queue.is_empty() || self.asking.is_some() || self.dirty) && !self.timer_set {
            // Waiting on an answer, the beat only looks for a give-up.
            let wait = if self.asking.is_some() { GAP_MS } else { self.next_at.saturating_sub(self.now()).clamp(50, GAP_MS) };
            if yapfast_pdk::timers::after(wait, "pump").is_ok() {
                self.timer_set = true;
            }
        }
    }

    fn keep(&mut self, person: &str, answer: HostReturn) {
        if self.asking.as_ref().is_some_and(|(asked, _)| asked == person) {
            self.asking = None;
            self.next_at = self.now() + GAP_MS;
        }
        self.queued.remove(person);
        let cached = match answer {
            HostReturn::Ok(Value::Array(list)) => Cached {
                at: self.now(),
                ok: true,
                badges: list
                    .iter()
                    .filter_map(|badge| {
                        Some(Discord {
                            id: badge["id"].as_str()?.to_owned(),
                            description: badge["description"].as_str().unwrap_or_default().to_owned(),
                            icon: badge["icon"].as_str().unwrap_or_default().to_owned(),
                        })
                    })
                    .collect(),
            },
            _ => Cached { at: self.now(), ok: false, badges: Vec::new() },
        };
        self.discord.insert(person.to_owned(), cached);
        if self.discord.len() > KEPT {
            let mut by_age: Vec<(u64, String)> = self.discord.iter().map(|(id, cached)| (cached.at, id.clone())).collect();
            by_age.sort();
            for (_, id) in by_age.into_iter().take(self.discord.len() - KEPT) {
                self.discord.remove(&id);
            }
        }
        self.dirty = true;
    }

    fn fetch_lists(&mut self) {
        let now = self.now();
        if self.lists_at != 0 && now.saturating_sub(self.lists_at) < LISTS_MS {
            return;
        }
        self.lists_at = now;
        for (tag, url) in [("list:vencord", "https://badges.vencord.dev/badges.json"), ("list:equicord", "https://badge.equicord.org/badges.json")] {
            if let Some(answer) = self.host.ask(method::HTTP_FETCH, yapfast_pdk::http::HttpRequest::get(url), tag) {
                self.take_list(tag, answer);
            }
        }
    }

    fn take_list(&mut self, tag: &str, answer: HostReturn) {
        let Ok(value) = call::value(method::HTTP_FETCH, answer) else { return };
        let Ok(response) = json::from_value::<yapfast_pdk::http::HttpResponse>(value) else { return };
        if !response.is_success() {
            return;
        }
        let Ok(body) = yapfast_pdk::http::body(&response) else { return };
        let Ok(parsed) = json::from_slice::<Donors>(&body) else { return };
        let map: HashMap<String, Vec<Donor2>> = parsed
            .into_iter()
            .map(|(person, list)| (person, list.into_iter().filter(|donor| donor.badge.starts_with("https://")).map(|donor| (donor.tooltip, donor.badge)).collect()))
            .collect();
        if tag == "list:vencord" {
            self.vencord = map;
        } else {
            self.equicord = map;
        }
        self.dirty = true;
    }

    /// What changed shows: chat asks again, the member list too, and the DM rows are marked.
    fn redraw(&mut self) {
        if std::mem::take(&mut self.dirty) {
            self.save();
        }
        kit::redecorate();
        kit::redecorate_members();
        self.mark_dms();
    }

    fn save(&mut self) {
        self.host.put("badges", &self.discord);
    }

    /// The DM list: one-to-one DMs get their person's badges.
    fn mark_dms(&mut self) {
        let want = self.rules.place(Place::Dms);
        let mut now: HashMap<String, String> = HashMap::new();
        let mut list_order: Vec<String> = Vec::new();
        if want && let HostReturn::Ok(Value::Array(list)) = kit::request::Request::new(method::ROOMS_LIST, json!({})).call() {
            for room in &list {
                if !room["dm"].as_bool().unwrap_or(false) || room["group"].as_bool().unwrap_or(false) {
                    continue;
                }
                let (Some(id), Some(person)) = (room["id"].as_str(), room["members"].as_array().and_then(|members| members.first()).and_then(Value::as_str)) else { continue };
                now.insert(id.to_owned(), kit::text::person_id(person).to_owned());
                list_order.push(id.to_owned());
            }
        }
        // The first rows, in the list's order, ask for their people; the rest show
        // what chat and the member list brought.
        let mut asked: Vec<&String> = list_order.iter().filter_map(|room| now.get(room)).collect();
        asked.truncate(DMS_ASKED);
        for person in asked.into_iter().cloned().collect::<Vec<_>>() {
            self.need(&person, false);
        }
        let mut shown: HashMap<String, Vec<Item>> = HashMap::new();
        for (room, person) in &now {
            let items = self.items(person, Place::Dms);
            if items.is_empty() {
                if self.marked.contains_key(room) {
                    rows::clear(Some(room)).done();
                }
                continue;
            }
            if self.marked.get(room) != Some(&items) {
                let images: Vec<BadgeImage> = items.iter().map(|item| BadgeImage::new(&item.src, &item.tip)).collect();
                rows::RowMark::room(room).badge(MemberBadge::pictures(images)).send();
            }
            shown.insert(room.clone(), items);
        }
        for room in self.marked.keys() {
            if !now.contains_key(room) {
                rows::clear(Some(room)).done();
            }
        }
        self.marked = shown;
    }
}

impl Badge for ShowBadges {
    fn member(&mut self, request: MemberRequest) -> Option<Value> {
        if !self.rules.place(Place::Members) {
            return None;
        }
        let person = kit::text::person_id(&request.member).to_owned();
        self.need(&person, true);
        let images: Vec<BadgeImage> = self.items(&person, Place::Members).into_iter().map(|item| BadgeImage::new(&item.src, &item.tip)).collect();
        if images.is_empty() {
            return None;
        }
        MemberBadge::pictures(images).into_answer()
    }
}

impl Decorate for ShowBadges {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if !self.rules.place(Place::Chat) {
            return None;
        }
        let author = kit::text::person_id(&request.author).to_owned();
        self.need(&author, true);
        let images: Vec<BadgeImage> = self.items(&author, Place::Chat).into_iter().map(|item| BadgeImage::new(&item.src, &item.tip)).collect();
        if images.is_empty() {
            return None;
        }
        Decoration::author([AuthorBadge::pictures(images)]).into_answer()
    }
}

impl Plugin for ShowBadges {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.clock.read();
        self.load();
        self.fetch_lists();
        self.mark_dms();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        self.clock.read();
        let mut changed = false;
        if answers.touched() {
            self.rules = Rules::read(&self.host);
            if answers.settings.iter().any(|key| key == "reset_cache") && self.host.boolean("reset_cache") {
                self.discord.clear();
                self.queue.clear();
                self.queued.clear();
                self.asking = None;
                self.host.remove("badges");
                self.host.set("reset_cache", false);
            }
            changed = true;
        }
        for (tag, answer) in answers.replies {
            if let Some(person) = tag.strip_prefix("b:") {
                self.keep(person, answer);
                changed = true;
            } else if tag.starts_with("list:") {
                self.take_list(&tag, answer);
                changed = true;
            }
        }
        if changed || self.dirty {
            self.redraw();
        }
        self.pump();
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "pump" {
            self.clock.read();
            self.timer_set = false;
            self.pump();
            if self.dirty {
                self.redraw();
            }
        }
        Ok(())
    }
}

yapfast_plugin!(ShowBadges);
kit::export!(decorate: ShowBadges);
kit::export!(member_decorate: ShowBadges);

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        let mut rules = Rules { places: [true; 3], kinds: [(true, 0), (true, 1), (true, 4), (true, 5), (true, 6), (true, 7)], ..Rules::default() };
        for key in FAMILIES {
            rules.wheres.insert(key, "all".to_owned());
        }
        rules
    }

    fn badge(id: &str, text: &str) -> Discord {
        Discord { id: id.to_owned(), description: text.to_owned(), icon: format!("https://cdn.discordapp.com/badge-icons/{id}.png") }
    }

    #[test]
    fn families_group_as_betterdiscord_does() {
        assert_eq!(family("hypesquad_house_2"), ("hypesquad_brilliance", false));
        assert_eq!(family("premium_tenure_24_month_v2"), ("nitro", true));
        assert_eq!(family("guild_booster_lvl3"), ("server_booster", false));
        assert_eq!(family("something_new"), ("other", false));
        for id in ["staff", "partner", "bug_hunter_level_2", "active_developer", "legacy_username", "quest_completed", "bot_commands"] {
            assert!(FAMILIES.contains(&family(id).0), "{id}");
        }
    }

    #[test]
    fn where_choices() {
        assert!(allows("all", Place::Dms));
        assert!(allows("chat_members", Place::Members) && !allows("chat_members", Place::Dms));
        assert!(!allows("none", Place::Chat));
        assert!(allows("dms", Place::Dms) && !allows("dms", Place::Chat));
    }

    #[test]
    fn the_layout_follows_the_positions_and_the_kinds() {
        let rules = rules();
        let discord = [badge("premium", "Nitro"), badge("hypesquad_house_1", "HypeSquad Bravery"), badge("early_supporter", "Early Supporter")];
        let items = layout(&rules, Place::Chat, &[], &[], (true, true), &discord);
        let tips: Vec<&str> = items.iter().map(|item| item.tip.as_str()).collect();
        // Equicord contributor (1), Vencord contributor (5), Discord profile (6), Nitro (7).
        assert_eq!(tips, ["Equicord Contributor", "Vencord Contributor", "HypeSquad Bravery", "Early Supporter", "Nitro"]);
        let mut moved = rules.clone();
        moved.kinds[5].1 = 0;
        let items = layout(&moved, Place::Chat, &[], &[], (false, false), &discord);
        assert_eq!(items[0].tip, "Nitro");
    }

    #[test]
    fn a_hidden_kind_and_a_hidden_place_show_nothing() {
        let mut rules = rules();
        let discord = [badge("staff", "Discord Staff")];
        rules.kinds[4].0 = false;
        assert!(layout(&rules, Place::Chat, &[], &[], (false, false), &discord).is_empty());
        rules.kinds[4].0 = true;
        rules.places[0] = false;
        assert!(layout(&rules, Place::Chat, &[], &[], (false, false), &discord).is_empty());
        assert_eq!(layout(&rules, Place::Members, &[], &[], (false, false), &discord).len(), 1);
    }

    #[test]
    fn one_badge_family_can_stay_out_of_chat() {
        let mut rules = rules();
        rules.wheres.insert("staff", "members_dms".to_owned());
        let discord = [badge("staff", "Discord Staff"), badge("partner", "Partnered Server Owner")];
        let chat = layout(&rules, Place::Chat, &[], &[], (false, false), &discord);
        assert_eq!(chat.len(), 1);
        assert_eq!(chat[0].tip, "Partnered Server Owner");
        assert_eq!(layout(&rules, Place::Dms, &[], &[], (false, false), &discord).len(), 2);
    }

    #[test]
    fn donor_lists_come_first_at_their_positions() {
        let rules = rules();
        let equicord = [("Equicord Donor".to_owned(), "https://badge.equicord.org/a.webp".to_owned())];
        let vencord = [("read if cute".to_owned(), "https://badges.vencord.dev/b.gif".to_owned())];
        let items = layout(&rules, Place::Chat, &equicord, &vencord, (false, false), &[badge("staff", "Discord Staff")]);
        let tips: Vec<&str> = items.iter().map(|item| item.tip.as_str()).collect();
        assert_eq!(tips, ["Equicord Donor", "read if cute", "Discord Staff"]);
    }

    #[test]
    fn contributor_lists_hold_ids_in_order() {
        assert!(ids::VENCORD_DEVS.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(ids::EQUICORD_DEVS.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(ids::VENCORD_DEVS.len() > 100 && ids::EQUICORD_DEVS.len() > 100);
    }
}
