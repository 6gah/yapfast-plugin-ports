//! Show Connections: the accounts someone has linked to their Discord, as
//! their service's logo on their profile.
//!
//! Re-implemented from the behaviour of Vencord's ShowConnections (GPL-3.0),
//! with Equicord's GitHub organisations and BetterDiscord's choice of
//! services; no code of them is used. The accounts come from `people.profile`
//! (one request to Discord, kept for a while); a GitHub account's
//! organisations from GitHub's public API, unsigned. Yapfast's full profile
//! already lists connections itself (name, verified tick, link, member since),
//! so nothing is drawn there; this adds the service logos on cards and beside
//! a DM, where Yapfast draws no logos (nor anything beside a DM).

use std::cell::RefCell;
use std::collections::HashMap;

use kit::{Host, form, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::{HttpRequest, HttpResponse};
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Settings pages' sections.
const SECTIONS: &[(&str, &[&str])] = &[
    ("Where", &["section", "show_popout", "show_sidebar", "load", "cache_minutes"]),
    ("Look", &["layout", "icon_size", "icon_spacing", "max_shown", "order"]),
    ("Each account", &["tooltip_service", "show_verified", "click", "show_github_orgs"]),
    ("Services", &["service_mode", "services"]),
];

/// The services Yapfast has a logo for, with their names as Discord writes them.
pub const KNOWN: &[(&str, &str)] = &[
    ("battlenet", "Battle.net"),
    ("bluesky", "Bluesky"),
    ("bungie", "Bungie.net"),
    ("crunchyroll", "Crunchyroll"),
    ("ebay", "eBay"),
    ("epicgames", "Epic Games"),
    ("facebook", "Facebook"),
    ("github", "GitHub"),
    ("instagram", "Instagram"),
    ("leagueoflegends", "League of Legends"),
    ("paypal", "PayPal"),
    ("playstation", "PlayStation Network"),
    ("reddit", "Reddit"),
    ("riotgames", "Riot Games"),
    ("roblox", "Roblox"),
    ("spotify", "Spotify"),
    ("steam", "Steam"),
    ("tiktok", "TikTok"),
    ("twitch", "Twitch"),
    ("twitter", "X (Twitter)"),
    ("xbox", "Xbox"),
    ("youtube", "YouTube"),
];

/// Services with no logo of their own, named for the list setting.
const NAMED: &[(&str, &str)] = &[("amazon-music", "Amazon Music"), ("domain", "Website"), ("mastodon", "Mastodon"), ("skype", "Skype")];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Conn {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub url: Option<String>,
}

/// A connection's kind as the services list knows it: Discord's
/// `twitter_legacy` and `playstation-stg` are Twitter and PlayStation; a kind
/// the list has no name for is `other`.
pub fn service_key(kind: &str) -> String {
    let kind = kind.trim().to_lowercase();
    let kind = kind.strip_suffix("_legacy").or_else(|| kind.strip_suffix("-stg")).unwrap_or(&kind);
    if KNOWN.iter().chain(NAMED).any(|(key, _)| *key == kind) { kind.to_owned() } else { "other".to_owned() }
}

/// The service's name: Discord's for the ones it lists, else the kind, capitalised.
pub fn service_name(kind: &str) -> String {
    let key = service_key(kind);
    if let Some((_, name)) = KNOWN.iter().chain(NAMED).find(|(known, _)| *known == key) {
        return (*name).to_owned();
    }
    let mut chars = kind.trim().chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "Account".to_owned(),
    }
}

/// The logo variant for a theme: the light logos are for light themes, the
/// dark ones (also what an unknown answer gets) for dark.
pub fn variant(theme: &str) -> &'static str {
    if theme.eq_ignore_ascii_case("light") { "light" } else { "dark" }
}

/// The logo's asset for a service in a theme (a transparent picture of that
/// service's logo, light or dark): `None` for a service with no logo of its
/// own, which is drawn as Yapfast's chain glyph.
pub fn logo(kind: &str, theme: &str) -> Option<String> {
    let key = service_key(kind);
    KNOWN.iter().any(|(known, _)| *known == key).then(|| format!("asset:assets/services/{key}-{}.png", variant(theme)))
}

/// Where a press on an account goes: its own address, or for an Xbox account
/// with none, its page on xbox.com (as Equicord does).
pub fn open_target(kind: &str, name: &str, url: Option<&str>) -> Option<String> {
    match url {
        Some(url) => Some(url.to_owned()),
        None if service_key(kind) == "xbox" => Some(format!("https://www.xbox.com/en-US/play/user/{}", kit::text::url_encode(name))),
        None => None,
    }
}

/// The most GitHub accounts whose organisations are kept.
const MAX_KEPT_ORGS: usize = 64;

/// Keeps `orgs` for `login` in the one kept map, dropping the oldest accounts
/// beyond [`MAX_KEPT_ORGS`].
pub fn keep_orgs(kept: &mut HashMap<String, KeptOrgs>, login: &str, entry: KeptOrgs) {
    kept.insert(login.to_lowercase(), entry);
    while kept.len() > MAX_KEPT_ORGS {
        let Some(oldest) = kept.iter().min_by_key(|(_, entry)| entry.at).map(|(login, _)| login.clone()) else { break };
        kept.remove(&oldest);
    }
}

/// What the person chose of the services: all, only the listed, or all but them.
pub fn allowed(mode: &str, listed: &[String], kind: &str) -> bool {
    let key = service_key(kind);
    match mode {
        "only" => listed.contains(&key),
        "hide" => !listed.contains(&key),
        _ => true,
    }
}

/// Accounts in the chosen order: as the profile lists them, by service name
/// or by the account's own name (each stable).
pub fn arrange(mut conns: Vec<Conn>, order: &str) -> Vec<Conn> {
    match order {
        "service" => conns.sort_by_key(|conn| service_name(&conn.kind).to_lowercase()),
        "name" => conns.sort_by_key(|conn| conn.name.to_lowercase()),
        _ => {}
    }
    conns
}

/// A GitHub login is letters, digits and single hyphens.
pub fn valid_login(login: &str) -> bool {
    !login.is_empty() && login.len() <= 39 && login.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// The hover words of an account.
pub fn tooltip(conn: &Conn, service: bool, verified: bool, copies: bool) -> String {
    let mut words = if service { format!("{}: {}", service_name(&conn.kind), conn.name) } else { conn.name.clone() };
    if verified && conn.verified {
        words.push_str(" (verified)");
    }
    words.push_str(if copies { " \u{b7} Click to copy" } else { " \u{b7} Click to open" });
    words
}

/// Whether the profile's surface is one the person wants it on. Never the
/// full profile (`large`): Yapfast lists connections there itself.
pub fn surface_on(large: bool, beside_dm: bool, popout: bool, sidebar: bool) -> bool {
    if large {
        false
    } else if beside_dm {
        sidebar
    } else {
        popout
    }
}

/// The spacer cells between two logos for a spacing choice.
pub fn spacers(spacing: &str) -> usize {
    match spacing {
        "compact" => 0,
        "roomy" => 2,
        _ => 1,
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct KeptOrgs {
    at: u64,
    orgs: Vec<String>,
}

#[derive(Clone, Debug, Default)]
struct Loaded {
    at: u64,
    conns: Vec<Conn>,
    orgs: Vec<String>,
    beside_dm: bool,
    server: Option<String>,
    /// Pressed for by hand: nothing found says so, rather than drawing nothing.
    manual: bool,
    /// The profile couldn't be read.
    problem: Option<String>,
}

/// What a pressed logo does.
#[derive(Clone, Debug)]
struct Target {
    url: Option<String>,
    name: String,
}

#[derive(Default)]
struct ShowConnections {
    host: Host,
    started: bool,
    /// `light` or `dark`, as `app.theme_mode` last said.
    theme: String,
    loaded: HashMap<String, Loaded>,
    /// What each person's drawn logos do, by place.
    targets: RefCell<HashMap<String, Vec<Target>>>,
}

impl ShowConnections {
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        ui::clear_slot("profile.section");
        form::show(None, SECTIONS);
        self.read_theme();
    }

    /// Asks the application for its theme (a read of what it knows, answered
    /// at once, no capability needed): at start and on each profile opened.
    fn read_theme(&mut self) {
        if let Some(HostReturn::Ok(value)) = self.host.ask(method::APP_THEME_MODE, json!({}), "theme:now") {
            self.set_theme(&value);
        }
    }

    fn set_theme(&mut self, value: &Value) {
        if let Some(mode) = value["theme_mode"].as_str().or_else(|| value.as_str()) {
            self.theme = variant(mode).to_owned();
        }
    }

    fn listed(&self) -> Vec<String> {
        self.host.rows("services").iter().map(|row| kit::field(row, "service")).filter(|key| !key.is_empty()).collect()
    }

    /// A profile opened: read their accounts as the setting says, or leave a
    /// button for that person.
    fn profile_opened(&mut self, person: &str, server: Option<String>, large: bool, beside_dm: bool) {
        self.read_theme();
        let on = self.host.boolean("section")
            && surface_on(large, beside_dm, self.host.boolean("show_popout"), self.host.boolean("show_sidebar"));
        if !on {
            ui::clear_slot_for("profile.section", person);
            self.loaded.remove(person);
            return;
        }
        let entry = Loaded { beside_dm, server, ..Loaded::default() };
        let go = self.host.string("load") != "button";
        if go {
            self.read(person, entry);
        } else {
            self.loaded.insert(person.to_owned(), entry);
            ui::set_slot_for("profile.section", person, button_tree());
        }
    }

    /// Reads the accounts: kept ones if recent, else `people.profile`.
    fn read(&mut self, person: &str, mut entry: Loaded) {
        let minutes = self.host.integer("cache_minutes").max(0) as u64;
        let now = kit::now_ms();
        if let Some(kept) = self.loaded.get(person).filter(|kept| kept.problem.is_none() && kept.at != 0 && now.saturating_sub(kept.at) < minutes * 60_000) {
            entry.at = kept.at;
            entry.conns = kept.conns.clone();
            entry.orgs = kept.orgs.clone();
            self.loaded.insert(person.to_owned(), entry);
            self.finish(person);
            return;
        }
        if self.loaded.len() > 64 {
            self.loaded.clear();
        }
        let mut payload = json!({ "person": person });
        if let Some(server) = entry.server.as_deref() {
            payload["server"] = json!(server);
        }
        self.loaded.insert(person.to_owned(), entry);
        let tag = format!("profile:{person}");
        if let Some(answer) = self.host.ask(method::PEOPLE_PROFILE, payload, &tag) {
            self.reply(&tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let Some((kind, rest)) = tag.split_once(':') else { return };
        match kind {
            "theme" => {
                if let HostReturn::Ok(value) = answer {
                    self.set_theme(&value);
                }
            }
            "profile" => {
                let person = rest.to_owned();
                let Some(entry) = self.loaded.get_mut(&person) else { return };
                match answer {
                    HostReturn::Ok(profile) => {
                        entry.conns = profile["connections"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|c| {
                                let name = c["name"].as_str()?.trim();
                                (!name.is_empty()).then(|| Conn {
                                    kind: c["kind"].as_str().unwrap_or("").to_owned(),
                                    name: name.to_owned(),
                                    verified: c["verified"].as_bool().unwrap_or(false),
                                    url: c["url"].as_str().filter(|url| url.starts_with("http")).map(str::to_owned),
                                })
                            })
                            .collect();
                        entry.at = kit::now_ms();
                    }
                    HostReturn::Unsupported => entry.problem = Some("This Yapfast can't read profiles yet.".to_owned()),
                    HostReturn::Error { message } => entry.problem = Some(format!("Their profile couldn't be read: {message}")),
                    HostReturn::Denied { reason } => entry.problem = Some(reason),
                    _ => entry.problem = Some("Yapfast gave an answer this plugin didn't expect.".to_owned()),
                }
                self.finish(&person);
            }
            "orgs" => {
                // tag: orgs:<person>|<login>
                let Some((person, login)) = rest.split_once('|') else { return };
                let orgs = self.orgs_of(answer);
                if let Some(orgs) = orgs {
                    let mut kept: HashMap<String, KeptOrgs> = self.host.get("orgs").unwrap_or_default();
                    keep_orgs(&mut kept, login, KeptOrgs { at: kit::now_ms(), orgs: orgs.clone() });
                    self.host.put("orgs", &kept);
                    if let Some(entry) = self.loaded.get_mut(person) {
                        entry.orgs = orgs;
                    }
                    self.draw(person);
                }
            }
            _ => {}
        }
    }

    /// The organisations of a GitHub answer; nothing when it failed (quietly).
    fn orgs_of(&self, answer: HostReturn) -> Option<Vec<String>> {
        let HostReturn::Ok(value) = answer else { return None };
        let response: HttpResponse = json::from_value(value).ok()?;
        if response.status != 200 {
            return None;
        }
        let body = yapfast_pdk::http::body(&response).ok()?;
        let list: Vec<Value> = json::from_slice(&body).ok()?;
        Some(list.iter().filter_map(|org| org["login"].as_str()).filter(|login| valid_login(login)).map(str::to_owned).collect())
    }

    /// Accounts are known: ask for the organisations if wanted, then draw.
    fn finish(&mut self, person: &str) {
        self.draw(person);
        if !self.host.boolean("show_github_orgs") {
            return;
        }
        let Some(entry) = self.loaded.get(person) else { return };
        if !entry.orgs.is_empty() {
            return;
        }
        let listed = self.listed();
        let mode = self.host.string("service_mode");
        let Some(login) = entry
            .conns
            .iter()
            .find(|conn| service_key(&conn.kind) == "github" && allowed(&mode, &listed, &conn.kind))
            .map(|conn| conn.name.clone())
            .filter(|login| valid_login(login))
        else {
            return;
        };
        let minutes = self.host.integer("cache_minutes").max(0) as u64;
        let now = kit::now_ms();
        let kept = self.host.get::<HashMap<String, KeptOrgs>>("orgs").and_then(|mut all| all.remove(&login.to_lowercase()));
        if let Some(kept) = kept.filter(|kept| now.saturating_sub(kept.at) < minutes * 60_000) {
            if let Some(entry) = self.loaded.get_mut(person) {
                entry.orgs = kept.orgs;
            }
            self.draw(person);
            return;
        }
        let request = HttpRequest::get(format!("https://api.github.com/users/{login}/orgs")).with_header("Accept", "application/vnd.github+json");
        let tag = format!("orgs:{person}|{login}");
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, request, &tag) {
            self.reply(&tag, answer);
        }
    }

    /// Draws a person's section from what is loaded.
    fn draw(&self, person: &str) {
        let Some(entry) = self.loaded.get(person) else { return };
        if let Some(problem) = &entry.problem {
            if entry.manual {
                ui::set_slot_for("profile.section", person, ui::tree([ui::row([ui::heading("Connections")]), ui::row([ui::muted(problem)])]));
            } else {
                ui::clear_slot_for("profile.section", person);
            }
            return;
        }
        let listed = self.listed();
        let mode = self.host.string("service_mode");
        let shown: Vec<Conn> = arrange(
            entry.conns.iter().filter(|conn| allowed(&mode, &listed, &conn.kind)).cloned().collect(),
            &self.host.string("order"),
        );
        if shown.is_empty() {
            if entry.manual {
                let words = if entry.conns.is_empty() { "No linked accounts." } else { "None of their linked accounts are shown by your service choice." };
                ui::set_slot_for("profile.section", person, ui::tree([ui::row([ui::heading("Connections")]), ui::row([ui::muted(words)])]));
            } else {
                ui::clear_slot_for("profile.section", person);
            }
            return;
        }
        let orgs: &[String] = if self.host.boolean("show_github_orgs") { &entry.orgs } else { &[] };
        let (tree, targets) = self.tree(&shown, orgs);
        self.targets.borrow_mut().insert(person.to_owned(), targets);
        ui::set_slot_for("profile.section", person, tree);
    }

    fn tree(&self, shown: &[Conn], orgs: &[String]) -> (Value, Vec<Target>) {
        let verified = self.host.boolean("show_verified");
        let service = self.host.boolean("tooltip_service");
        let copy_all = self.host.string("click") == "copy";
        let max = self.host.integer("max_shown").max(0) as usize;
        let (visible, rest) = if max > 0 && shown.len() > max { shown.split_at(max) } else { (shown, &[][..]) };
        let mut targets: Vec<Target> = Vec::new();
        let mut rows = vec![ui::row([ui::heading("Connections")])];
        let theme = self.theme.as_str();
        if self.host.string("layout") == "list" {
            for conn in visible {
                let copies = copy_all || open_target(&conn.kind, &conn.name, conn.url.as_deref()).is_none();
                let sub = service_name(&conn.kind);
                let mut actions = Vec::new();
                if verified && conn.verified {
                    actions.push(ui::icon_badge("check", "Verified", "success"));
                }
                actions.push(ui::icon_button(&format!("copy.{}", targets.len()), "copy", "Copy name"));
                if conn.url.is_some() {
                    actions.push(ui::icon_button(&format!("link.{}", targets.len()), "chain", "Copy link"));
                }
                let mut row = ui::list_row(&logo(&conn.kind, theme).unwrap_or_default(), &conn.name, &sub, false, actions);
                row["id"] = json!(format!("c.{}", targets.len()));
                row["width"] = json!(32);
                row["tooltip"] = json!(ui::clip(&tooltip(conn, false, false, copies), 256));
                targets.push(Target { url: open_target(&conn.kind, &conn.name, conn.url.as_deref()), name: conn.name.clone() });
                rows.push(ui::row([row]));
            }
            for org in orgs {
                let mut row = ui::list_row(&logo("github", theme).unwrap_or_default(), org, "GitHub organisation", false, []);
                row["id"] = json!(format!("c.{}", targets.len()));
                row["width"] = json!(32);
                targets.push(Target { url: Some(format!("https://github.com/{org}")), name: org.clone() });
                rows.push(ui::row([row]));
            }
            if !rest.is_empty() {
                rows.push(ui::row([ui::tip(ui::muted(&format!("+{} more", rest.len())), &names_of(rest))]));
            }
        } else {
            let size = self.host.integer("icon_size").clamp(8, 128);
            let between = spacers(&self.host.string("icon_spacing"));
            let mut cells: Vec<Value> = Vec::new();
            let logo_cell = |src: Option<String>, alt: &str, id: String, hover: String, ring: bool| {
                // A service with no logo of its own is Yapfast's chain glyph, still pressed.
                let mut cell = match src {
                    Some(src) => {
                        let mut image = ui::tip(ui::image(&src, alt), &hover);
                        image["width"] = json!(size);
                        image["height"] = json!(size);
                        image
                    }
                    None => ui::tip(ui::icon_button(&id, "chain", alt), &hover),
                };
                cell["id"] = json!(id);
                if ring {
                    cell["selected"] = json!(true);
                }
                cell
            };
            for conn in visible {
                let copies = copy_all || open_target(&conn.kind, &conn.name, conn.url.as_deref()).is_none();
                let hover = tooltip(conn, service, verified, copies);
                cells.push(logo_cell(logo(&conn.kind, theme), &conn.name, format!("c.{}", targets.len()), hover, verified && conn.verified));
                targets.push(Target { url: open_target(&conn.kind, &conn.name, conn.url.as_deref()), name: conn.name.clone() });
            }
            for org in orgs {
                cells.push(logo_cell(logo("github", theme), org, format!("c.{}", targets.len()), format!("GitHub organisation: {org}"), false));
                targets.push(Target { url: Some(format!("https://github.com/{org}")), name: org.clone() });
            }
            // One row of every logo: the host wraps it to the card's own width.
            let mut row = Vec::new();
            for (index, cell) in cells.iter().enumerate() {
                if index > 0 {
                    row.extend((0..between).map(|_| ui::spacer()));
                }
                row.push(cell.clone());
            }
            if !row.is_empty() {
                rows.push(ui::row(row));
            }
            if !rest.is_empty() {
                rows.push(ui::row([ui::tip(ui::muted(&format!("+{} more", rest.len())), &names_of(rest))]));
            }
        }
        (ui::tree(rows), targets)
    }

    fn open_url(&self, url: &str) {
        if let Ok(HostReturn::Denied { reason } | HostReturn::Error { message: reason }) = yapfast_pdk::call::send(method::OPEN_URL, json!({ "url": url })) {
            ui::toast(&format!("Couldn't open the link: {reason}"));
        }
    }

    fn copy(&self, text: &str, what: &str) {
        match yapfast_pdk::clipboard::write(text) {
            Ok(()) => ui::toast_icon(&format!("Copied {what}"), "check"),
            Err(error) => ui::toast(&format!("Couldn't copy {what}: {error}")),
        }
    }

    fn pressed(&mut self, person: &str, id: &str) {
        if id == "show" {
            let entry = self.loaded.get(person).cloned().unwrap_or_default();
            self.read(person, Loaded { manual: true, ..entry });
            return;
        }
        let Some((kind, index)) = id.split_once('.') else { return };
        let Ok(index) = index.parse::<usize>() else { return };
        let target = self.targets.borrow().get(person).and_then(|list| list.get(index)).cloned();
        let Some(target) = target else { return };
        match kind {
            "copy" => self.copy(&target.name, &target.name),
            "link" => {
                if let Some(url) = &target.url {
                    self.copy(url, "the link");
                }
            }
            _ => match &target.url {
                Some(url) if self.host.string("click") != "copy" => self.open_url(url),
                _ => self.copy(&target.name, &target.name),
            },
        }
    }

    /// A setting changed: every drawn profile is drawn again from what it holds.
    fn redraw_all(&mut self) {
        let people: Vec<String> = self.loaded.keys().cloned().collect();
        for person in people {
            let on = self.host.boolean("section")
                && self
                    .loaded
                    .get(&person)
                    .is_some_and(|e| surface_on(false, e.beside_dm, self.host.boolean("show_popout"), self.host.boolean("show_sidebar")));
            if !on {
                ui::clear_slot_for("profile.section", &person);
                continue;
            }
            if self.loaded.get(&person).is_some_and(|e| e.at != 0 || e.problem.is_some()) {
                self.finish(&person);
            }
        }
    }
}

fn names_of(rest: &[Conn]) -> String {
    rest.iter().map(|conn| format!("{}: {}", service_name(&conn.kind), conn.name)).collect::<Vec<_>>().join(", ")
}

/// What a profile that isn't read yet shows: the section's title and a button.
fn button_tree() -> Value {
    ui::tree([ui::row([ui::heading("Connections")]), ui::row([ui::small(ui::secondary("show", "Show connections"))])])
}

impl Plugin for ShowConnections {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.start();
        if let Some(opened) = kit::ProfileOpen::of(&event) {
            self.profile_opened(&opened.person, opened.server, opened.large, opened.beside_dm);
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
        if touched {
            self.redraw_all();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        if let Input::Widget { slot, id, subject, .. } = input
            && slot == "profile.section"
        {
            self.pressed(&subject, &id);
        }
    }
}

yapfast_plugin!(ShowConnections);

#[cfg(test)]
mod tests {
    use super::*;

    fn conn(kind: &str, name: &str) -> Conn {
        Conn { kind: kind.into(), name: name.into(), ..Conn::default() }
    }

    #[test]
    fn kinds_map_to_services() {
        assert_eq!(service_key("Twitter_legacy"), "twitter");
        assert_eq!(service_key("playstation-stg"), "playstation");
        assert_eq!(service_key("domain"), "domain");
        assert_eq!(service_key("something-new"), "other");
        assert_eq!(service_name("twitter"), "X (Twitter)");
        assert_eq!(service_name("something-new"), "Something-new");
        assert_eq!(logo("steam", "dark").as_deref(), Some("asset:assets/services/steam-dark.png"));
        assert_eq!(logo("Twitter_legacy", "light").as_deref(), Some("asset:assets/services/twitter-light.png"));
        // A service with no logo of its own is the chain glyph, not a picture.
        assert_eq!(logo("domain", "dark"), None);
        assert_eq!(logo("mastodon", "light"), None);
    }

    #[test]
    fn the_theme_picks_the_variant() {
        assert_eq!(variant("light"), "light");
        assert_eq!(variant("dark"), "dark");
        assert_eq!(variant(""), "dark");
        assert_eq!(variant("something"), "dark");
    }

    #[test]
    fn xbox_without_an_address_opens_its_page() {
        assert_eq!(open_target("xbox", "ada l", None).as_deref(), Some("https://www.xbox.com/en-US/play/user/ada%20l"));
        assert_eq!(open_target("xbox", "ada", Some("https://x.example/a")).as_deref(), Some("https://x.example/a"));
        assert_eq!(open_target("steam", "ada", None), None);
    }

    #[test]
    fn kept_organisations_stay_in_one_capped_map() {
        let mut kept = HashMap::new();
        for index in 0..70u64 {
            keep_orgs(&mut kept, &format!("User{index}"), KeptOrgs { at: index + 1, orgs: vec![] });
        }
        assert_eq!(kept.len(), 64);
        // The oldest were dropped; logins are kept lower-cased.
        assert!(!kept.contains_key("user0") && !kept.contains_key("user5"));
        assert!(kept.contains_key("user6") && kept.contains_key("user69"));
    }

    #[test]
    fn the_service_choice_filters() {
        let list = vec!["steam".to_owned(), "other".to_owned()];
        assert!(allowed("all", &list, "github"));
        assert!(allowed("only", &list, "steam") && !allowed("only", &list, "github"));
        assert!(!allowed("hide", &list, "steam") && allowed("hide", &list, "github"));
        assert!(allowed("only", &list, "weird") && !allowed("hide", &list, "weird"));
    }

    #[test]
    fn order_and_layout_maths() {
        let all = vec![conn("steam", "zed"), conn("github", "amy"), conn("reddit", "bob")];
        let by_name: Vec<_> = arrange(all.clone(), "name").into_iter().map(|c| c.name).collect();
        assert_eq!(by_name, ["amy", "bob", "zed"]);
        let by_service: Vec<_> = arrange(all.clone(), "service").into_iter().map(|c| c.kind).collect();
        assert_eq!(by_service, ["github", "reddit", "steam"]);
        assert_eq!(arrange(all.clone(), "profile"), all);
        assert_eq!(spacers("compact"), 0);
        assert_eq!(spacers("roomy"), 2);
    }

    #[test]
    fn hover_words_and_surfaces() {
        let mut c = conn("steam", "ada");
        c.verified = true;
        assert_eq!(tooltip(&c, true, true, false), "Steam: ada (verified) \u{b7} Click to open");
        assert_eq!(tooltip(&c, false, false, true), "ada \u{b7} Click to copy");
        assert!(!surface_on(true, false, true, true), "never the full profile: Yapfast lists connections there");
        assert!(surface_on(false, true, false, true));
        assert!(!surface_on(false, false, false, true));
        assert!(surface_on(false, false, true, false));
        assert!(valid_login("ada-l") && !valid_login("a/b") && !valid_login(""));
    }

    #[test]
    fn settings_sections_name_every_key() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty());
    }
}
