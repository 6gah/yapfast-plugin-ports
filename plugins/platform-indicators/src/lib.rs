//! Platform Indicators: where someone is signed in (desktop, mobile, web, console), as small badges.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's PlatformIndicators (GPL-3.0-or-later, kemo,
//! TheSun, Nuckyz, Vendicated, neoarz) and BetterDiscord's APlatformIndicators (Strencher); no code of them is
//! used. Yapfast tells a plugin where a person is signed in with `people.platforms` (host-r19), from the
//! presences the gateway already sent; the answer comes later, so a badge appears when it has arrived and the
//! plugin asks Yapfast to draw the row again. Surfaces: the member list (`member.decorate`), the author line
//! (`decorate`) and the friends page (`ui.mark_place` friend).

use std::collections::{BTreeMap, HashMap, HashSet};

use kit::look::BadgeLook;
use kit::ui::hex_colour;
use kit::rail::PlaceMark;
use kit::{AuthorBadge, Badge, Decorate, DecorateRequest, Decoration, Host, MemberBadge, MemberRequest};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// How long an answer is trusted before the next draw of that person asks again, and the least between two asks.
const FRESH_MS: u64 = 120_000;
const RETRY_MS: u64 = 5_000;
/// The most people kept.
const KEPT: usize = 2_000;

/// Where someone can be signed in, as `people.platforms` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Platform {
    Desktop,
    Mobile,
    Web,
    Console,
}

impl Platform {
    pub const ALL: [Platform; 4] = [Platform::Desktop, Platform::Mobile, Platform::Web, Platform::Console];

    pub fn key(self) -> &'static str {
        match self {
            Platform::Desktop => "desktop",
            Platform::Mobile => "mobile",
            Platform::Web => "web",
            Platform::Console => "embedded",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Platform::Desktop => "Desktop",
            Platform::Mobile => "Mobile",
            Platform::Web => "Web",
            Platform::Console => "Console",
        }
    }

    /// The short word on a member badge that names several.
    pub fn short(self) -> &'static str {
        match self {
            Platform::Desktop => "PC",
            Platform::Mobile => "Mob",
            Platform::Web => "Web",
            Platform::Console => "Con",
        }
    }

    /// The tooltip's name for it, as the original's tooltips say.
    pub fn long(self) -> &'static str {
        match self {
            Platform::Console => "Embedded (Console or Game)",
            other => other.word(),
        }
    }

    /// One of Yapfast's icons, where it has one.
    pub fn icon(self) -> Option<&'static str> {
        match self {
            Platform::Web => Some("globe"),
            Platform::Console => Some("gamepad"),
            _ => None,
        }
    }

    pub fn setting(self) -> &'static str {
        match self {
            Platform::Desktop => "show_desktop",
            Platform::Mobile => "show_mobile",
            Platform::Web => "show_web",
            Platform::Console => "show_console",
        }
    }
}

/// A client's status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Dnd,
    Idle,
    Online,
}

impl Status {
    pub fn parse(word: &str) -> Status {
        match word {
            "idle" => Status::Idle,
            "dnd" => Status::Dnd,
            _ => Status::Online,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Status::Online => "online",
            Status::Idle => "idle",
            Status::Dnd => "do not disturb",
        }
    }

    /// A tone a plugin may lend an author badge or a mark: green, yellow and, for do not disturb, the accent
    /// (red is Yapfast's own: do not disturb gets its colour setting's red instead, unless the theme's is wanted).
    pub fn tone(self) -> &'static str {
        match self {
            Status::Online => "success",
            Status::Idle => "warning",
            Status::Dnd => "accent",
        }
    }
}

/// What `people.platforms` said about one person, in a stable order.
pub type Where = BTreeMap<Platform, Status>;

/// Reads one answer entry: `{ id, platforms: { desktop?: "online", ... } }`.
pub fn read(entry: &Value) -> Option<(String, Where)> {
    let id = kit::text::person_id(entry["id"].as_str()?).to_owned();
    let mut seen = Where::new();
    for platform in Platform::ALL {
        if let Some(status) = entry["platforms"][platform.key()].as_str() {
            seen.insert(platform, Status::parse(status));
        }
    }
    Some((id, seen))
}

/// What the settings say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub desktop: bool,
    pub mobile: bool,
    pub web: bool,
    pub console: bool,
    pub by_status: bool,
    /// Do not disturb's own colour, `#rrggbb`: Discord's red, unless the theme's is wanted.
    pub dnd_colour: Option<String>,
    /// `both`, `words` or `icons`.
    pub style: Style,
    pub look: BadgeLook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Both,
    Words,
    Icons,
}

impl Rules {
    pub fn wants(&self, platform: Platform) -> bool {
        match platform {
            Platform::Desktop => self.desktop,
            Platform::Mobile => self.mobile,
            Platform::Web => self.web,
            Platform::Console => self.console,
        }
    }

    fn tone(&self, status: Status) -> &'static str {
        if self.by_status { status.tone() } else { "accent" }
    }

    /// The colour of do not disturb's badges when it has one of its own.
    fn colour(&self, status: Status) -> Option<&str> {
        self.dnd_colour.as_deref().filter(|_| self.by_status && status == Status::Dnd)
    }

    /// The platforms that show, with their status.
    pub fn shown(&self, seen: &Where) -> Vec<(Platform, Status)> {
        seen.iter().filter(|(platform, _)| self.wants(**platform)).map(|(p, s)| (*p, *s)).collect()
    }

    /// One author-line badge per platform.
    pub fn author_badges(&self, seen: &Where) -> Vec<AuthorBadge> {
        self.shown(seen)
            .into_iter()
            .take(AuthorBadge::MAX)
            .map(|(platform, status)| {
                let tip = format!("{} ({})", platform.long(), status.word());
                let tone = self.tone(status);
                let icon = platform.icon().filter(|_| self.style != Style::Words);
                let words = if icon.is_some() && self.style == Style::Icons { "" } else { platform.word() };
                let mut badge = AuthorBadge::new(words, tone).tip(&tip).look(self.look);
                if let Some(colour) = self.colour(status) {
                    badge = badge.colour(colour);
                }
                match icon {
                    Some(icon) => badge.icon(icon),
                    None => badge,
                }
            })
            .collect()
    }

    /// The member list's one badge for everything someone is on.
    pub fn member_mark(&self, seen: &Where) -> Option<MemberBadge> {
        let shown = self.shown(seen);
        let best = shown.iter().map(|(_, status)| *status).max()?;
        let tone = self.tone(best);
        let (text, icon) = if let [(platform, _)] = shown.as_slice() {
            let icon = platform.icon().filter(|_| self.style != Style::Words);
            let words = if icon.is_some() && self.style == Style::Icons { "" } else { platform.word() };
            (words.to_owned(), icon)
        } else {
            (shown.iter().map(|(platform, _)| platform.short()).collect::<Vec<_>>().join(" "), None)
        };
        let mut badge = MemberBadge::new(&text, tone).look(self.look);
        if let Some(colour) = self.colour(best) {
            badge = badge.colour(colour);
        }
        Some(match icon {
            Some(icon) => badge.icon(icon),
            None => badge,
        })
    }

    /// [`Rules::member_mark`] as the export writes it.
    pub fn member_badge(&self, seen: &Where) -> Option<Value> {
        self.member_mark(seen)?.into_answer()
    }

    /// The tooltip of the member list's and friends page's badge: one line per platform.
    pub fn tooltip(&self, seen: &Where) -> String {
        self.shown(seen).iter().map(|(platform, status)| format!("{} ({})", platform.long(), status.word())).collect::<Vec<_>>().join("\n")
    }
}

#[derive(Default)]
struct Indicators {
    host: Host,
    /// By person: when it was asked and what Yapfast said.
    seen: HashMap<String, (u64, Where)>,
    /// When each person was last asked, so a draw of a hundred rows asks once each.
    asked: HashMap<String, u64>,
    /// Friends marked on the friends page.
    friends: HashSet<String>,
    started: bool,
}

impl Indicators {
    fn rules(&self) -> Rules {
        Rules {
            desktop: self.host.boolean("show_desktop"),
            mobile: self.host.boolean("show_mobile"),
            web: self.host.boolean("show_web"),
            console: self.host.boolean("show_console"),
            by_status: self.host.boolean("by_status"),
            dnd_colour: (!self.host.boolean("dnd_follow_theme")).then(|| hex_colour(&self.host.string("dnd_colour"))).flatten(),
            style: match self.host.string("style").as_str() {
                "words" => Style::Words,
                "icons" => Style::Icons,
                _ => Style::Both,
            },
            look: BadgeLook::parse(&self.host.string("look")).unwrap_or(BadgeLook::Tint),
        }
    }

    /// Asks where `people` are signed in, unless they were asked a moment ago.
    fn ask(&mut self, people: &[String], tag: &str) {
        let now = kit::now_ms();
        let wanted: Vec<&str> = people
            .iter()
            .filter(|id| self.asked.get(*id).is_none_or(|at| now.saturating_sub(*at) >= RETRY_MS))
            .map(String::as_str)
            .take(200)
            .collect();
        if wanted.is_empty() {
            return;
        }
        for id in &wanted {
            self.asked.insert((*id).to_owned(), now);
        }
        if self.asked.len() > KEPT * 2 {
            self.asked.clear();
        }
        if let Some(answer) = self.host.ask(method::PEOPLE_PLATFORMS, json!({ "people": wanted }), tag) {
            self.arrived(&answer);
        }
    }

    /// Keeps an answer; whether anything changed that a surface shows.
    fn arrived(&mut self, answer: &HostReturn) -> bool {
        let HostReturn::Ok(Value::Array(list)) = answer else { return false };
        let now = kit::now_ms();
        let mut changed = false;
        for entry in list {
            let Some((id, seen)) = read(entry) else { continue };
            if self.seen.len() >= KEPT {
                self.seen.clear();
            }
            changed |= self.seen.insert(id, (now, seen.clone())).is_none_or(|(_, before)| before != seen);
        }
        changed
    }

    /// Where `id` is signed in, asking again when it is stale.
    fn lookup(&mut self, id: &str) -> Option<Where> {
        let now = kit::now_ms();
        let stale = self.seen.get(id).is_none_or(|(at, _)| now.saturating_sub(*at) >= FRESH_MS);
        if stale {
            self.ask(&[id.to_owned()], "platforms");
        }
        self.seen.get(id).map(|(_, seen)| seen.clone())
    }

    /// The friends page's marks: every friend with a client shown gets a badge, the others lose theirs.
    fn mark_friends(&mut self) {
        let rules = self.rules();
        let on = self.host.boolean("friends");
        for id in self.friends.clone() {
            let seen = self.seen.get(&id).map(|(_, seen)| seen.clone()).unwrap_or_default();
            match rules.member_mark(&seen).filter(|_| on) {
                Some(badge) => {
                    PlaceMark::friend(&id).badge(badge).tooltip(&rules.tooltip(&seen)).send();
                }
                None => {
                    kit::rail::clear(kit::rail::Spot::Friend, &id).done();
                }
            }
        }
    }

    fn load_friends(&mut self) {
        if self.host.boolean("friends") {
            self.host.ask(method::PEOPLE_FRIENDS, json!({}), "friends");
        } else {
            self.mark_friends();
        }
    }

    fn redraw(&self) {
        kit::redecorate();
        kit::redecorate_members();
    }
}

impl Badge for Indicators {
    fn member(&mut self, request: MemberRequest) -> Option<Value> {
        if !self.host.boolean("list") || (request.bot && !self.host.boolean("show_bots")) {
            return None;
        }
        let id = kit::text::person_id(&request.member).to_owned();
        let seen = self.lookup(&id)?;
        self.rules().member_badge(&seen)
    }
}

impl Decorate for Indicators {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if !self.host.boolean("messages") {
            return None;
        }
        let id = kit::text::person_id(&request.author).to_owned();
        let seen = self.lookup(&id)?;
        Decoration::author(self.rules().author_badges(&seen)).into_answer()
    }
}

impl Plugin for Indicators {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        if !self.started {
            self.started = true;
            self.load_friends();
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut changed = answers.touched();
        for (tag, answer) in &answers.replies {
            match tag.as_str() {
                "friends" => {
                    if let HostReturn::Ok(Value::Array(list)) = answer {
                        let ids: Vec<String> = list.iter().filter_map(|friend| friend["id"].as_str()).map(|id| kit::text::person_id(id).to_owned()).take(200).collect();
                        self.friends = ids.iter().cloned().collect();
                        self.ask(&ids, "platforms");
                        changed = true;
                    }
                }
                _ => changed |= self.arrived(answer),
            }
        }
        if answers.settings.iter().any(|key| key == "friends") {
            self.load_friends();
        }
        if changed {
            self.mark_friends();
            self.redraw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "presence"
            && let Some(person) = event.payload()["person"].as_str()
        {
            // Someone's presence moved: ask again, past the retry gap, and keep what is known meanwhile.
            let person = kit::text::person_id(person).to_owned();
            if self.seen.contains_key(&person) || self.friends.contains(&person) {
                self.asked.remove(&person);
                self.ask(&[person], "platforms");
            }
        }
        Ok(())
    }
}

yapfast_plugin!(Indicators);
kit::export!(decorate: Indicators);
kit::export!(member_decorate: Indicators);

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        Rules { desktop: true, mobile: true, web: true, console: true, by_status: true, dnd_colour: None, style: Style::Both, look: BadgeLook::Tint }
    }

    fn seen(list: &[(Platform, Status)]) -> Where {
        list.iter().copied().collect()
    }

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn an_answer_is_read_by_platform() {
        let (id, found) = read(&json!({ "id": "discord:42", "platforms": { "mobile": "idle", "web": "online", "embedded": "dnd" } })).unwrap();
        assert_eq!(id, "42");
        assert_eq!(found, seen(&[(Platform::Mobile, Status::Idle), (Platform::Web, Status::Online), (Platform::Console, Status::Dnd)]));
        assert!(read(&json!({ "id": "7", "platforms": {} })).unwrap().1.is_empty());
    }

    #[test]
    fn every_platform_gets_its_own_author_badge_in_its_status_tone() {
        let badges = rules().author_badges(&seen(&[(Platform::Desktop, Status::Online), (Platform::Mobile, Status::Idle)]));
        assert_eq!(badges.len(), 2);
        let first = yapfast_pdk::json::to_value(&badges[0]).unwrap();
        assert_eq!(first["text"], "Desktop");
        assert_eq!(first["tone"], "success");
        assert!(first["tooltip"].as_str().unwrap().contains("Desktop (online)"));
        assert_eq!(yapfast_pdk::json::to_value(&badges[1]).unwrap()["tone"], "warning");
    }

    #[test]
    fn a_platform_switched_off_shows_nothing() {
        let off = Rules { mobile: false, ..rules() };
        assert!(off.author_badges(&seen(&[(Platform::Mobile, Status::Online)])).is_empty());
        assert_eq!(off.member_badge(&seen(&[(Platform::Mobile, Status::Online)])), None);
    }

    #[test]
    fn icons_style_is_an_icon_alone_where_yapfast_has_one() {
        let icons = Rules { style: Style::Icons, ..rules() };
        let web = yapfast_pdk::json::to_value(&icons.author_badges(&seen(&[(Platform::Web, Status::Online)]))[0]).unwrap();
        assert_eq!(web["icon"], "globe");
        assert!(web["text"].as_str().is_none_or(str::is_empty));
        let desktop = yapfast_pdk::json::to_value(&icons.author_badges(&seen(&[(Platform::Desktop, Status::Online)]))[0]).unwrap();
        assert_eq!(desktop["text"], "Desktop", "no desktop icon, so its word");
    }

    #[test]
    fn the_member_list_badge_joins_platforms_and_takes_the_best_status() {
        let badge = rules().member_badge(&seen(&[(Platform::Desktop, Status::Idle), (Platform::Mobile, Status::Online)])).unwrap();
        assert_eq!(badge["text"], "PC Mob");
        assert_eq!(badge["tone"], "success");
        let single = rules().member_badge(&seen(&[(Platform::Web, Status::Dnd)])).unwrap();
        assert_eq!(single["icon"], "globe");
        assert_eq!(single["text"], "Web");
    }

    #[test]
    fn status_colour_can_be_off() {
        let flat = Rules { by_status: false, ..rules() };
        assert_eq!(flat.member_badge(&seen(&[(Platform::Web, Status::Idle)])).unwrap()["tone"], "accent");
    }
}
