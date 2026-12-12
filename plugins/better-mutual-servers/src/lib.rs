//! Better Mutual Servers: the servers you share with someone, each with when
//! they joined it and their roles.
//!
//! Re-implemented from the behaviour of Equicord's BetterMutualServers
//! (GPL-3.0); no code of it is used. The original adds a line under each row
//! of Discord's Mutual Servers list. Yapfast already lists mutual servers on
//! a profile (icon, name, the person's nickname there; its "Mutual Servers"
//! tab) and isn't a plugin's to add lines to, so this draws no second list
//! on the profile. It adds only what that list lacks (join date, roles,
//! order) in a dialog from the person's menu: `people.profile` names the
//! mutual servers, and asking it again with each server gives that server's
//! join date and roles, one server at a time. Each row has its server's icon
//! so the rows can be told apart, a picture on Discord's CDN.

use std::collections::{HashMap, VecDeque};

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Servers on one page: what a section's 256 rows and cells hold with room.
const PAGE: usize = 18;

/// `3 Mar 2024` for Unix milliseconds, shifted by `offset_minutes`.
pub fn date(ms: u64, offset_minutes: i64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let days = (ms as i64 / 1000 + offset_minutes * 60).div_euclid(86_400);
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

/// One mutual server, and what its profile said once asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shared {
    pub id: String,
    pub name: String,
    /// Its icon's address on Discord's CDN, when it has one.
    pub icon: Option<String>,
    /// `None` until asked; then the join date and roles, or why not.
    pub member: Option<Result<(Option<u64>, Vec<String>), String>>,
}

/// What the person chose to see.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub max_roles: usize,
    pub joined: bool,
    pub dots: bool,
    pub icons: bool,
    pub offset_minutes: i64,
}

/// A server's icon, when it is a picture on Discord's CDN a list row may
/// draw: its address at 64 px.
pub fn icon_src(address: &str) -> Option<String> {
    let lower = address.to_ascii_lowercase();
    if !(lower.starts_with("https://cdn.discordapp.com/") || lower.starts_with("https://media.discordapp.net/")) || address.len() > 2000 {
        return None;
    }
    let bare = address.split(['?', '#']).next().unwrap_or(address);
    Some(format!("{bare}?size=64"))
}

/// One server's rows: a list row with the server's icon and name (Yapfast's
/// own Mutual Servers tab shows the nickname, so no nickname here), then one line under the name of "Joined <date>",
/// the first roles each after a round dot of its colour (a swatch; Yapfast's
/// own faint grey for a role without one), and +N (the rest in its tooltip).
pub fn server_rows(shared: &Shared, options: &Options, colours: Option<&HashMap<String, u32>>) -> Vec<Value> {
    let icon = if options.icons { shared.icon.as_deref().and_then(icon_src).unwrap_or_default() } else { String::new() };
    let mut server = ui::list_row(&icon, &shared.name, "", false, []);
    if options.icons {
        // A server without an icon keeps the box, with its initial, as
        // Discord's list draws it; one size for every row, so names line up.
        server["width"] = json!(32);
    }
    let mut rows = vec![ui::row([server])];
    let mut line = Vec::new();
    let mut role_line = Vec::new();
    match &shared.member {
        None => {}
        Some(Err(why)) => line.push(ui::tip(ui::muted("Couldn't be read"), why)),
        Some(Ok((joined, roles))) => {
            if options.joined
                && let Some(joined) = joined
            {
                line.push(ui::muted(&format!("Joined {}", date(*joined, options.offset_minutes))));
            }
            let shown = roles.len().min(options.max_roles);
            let hidden = &roles[shown..];
            for (index, role) in roles.iter().take(shown).enumerate() {
                let colour = colours.and_then(|colours| colours.get(role)).copied().filter(|colour| *colour != 0);
                // The rest are counted on the last role's own chip ("Mod +1"),
                // so the count never wraps to a line of its own.
                let last = index + 1 == shown && !hidden.is_empty();
                let label = if last { format!("{role} +{}", hidden.len()) } else { role.clone() };
                let cell = if options.dots {
                    // A role with no colour is left empty: Yapfast draws its own faint grey.
                    ui::swatch(&colour.map(|colour| format!("#{colour:06x}")).unwrap_or_default(), &label)
                } else {
                    ui::muted(&label)
                };
                role_line.push(if last { ui::tip(cell, &hidden.join(", ")) } else { cell });
            }
            if shown == 0 && !hidden.is_empty() {
                role_line.push(ui::tip(ui::muted(&format!("+{}", hidden.len())), &hidden.join(", ")));
            }
        }
    }
    // The date and two or more role chips don't fit one line of a profile
    // card (the last chip would wrap on its own): the chips get a line of
    // their own then, the same for every server that has that many.
    let lines = if role_line.len() >= 2 { vec![line, role_line] } else { line.extend(role_line); vec![line] };
    for line in lines.into_iter().filter(|line| !line.is_empty()) {
        // Under the name, after the icon (the widest step in a row; none when
        // there are no icons).
        let mut line = ui::row(line);
        if options.icons {
            line["indent"] = json!(3);
        }
        rows.push(line);
    }
    rows
}

/// Orders the servers as asked: Discord's order, by name, by join date (the
/// earliest first, the unknown last), or by how many roles.
pub fn order(servers: &mut [Shared], how: &str) {
    match how {
        "name" => servers.sort_by_key(|shared| shared.name.to_lowercase()),
        "joined" => servers.sort_by_key(|shared| match &shared.member {
            Some(Ok((Some(joined), _))) => *joined,
            _ => u64::MAX,
        }),
        "roles" => servers.sort_by_key(|shared| match &shared.member {
            Some(Ok((_, roles))) => usize::MAX - roles.len(),
            _ => usize::MAX,
        }),
        _ => {}
    }
}

#[derive(Clone, Debug, Default)]
struct Look {
    person: String,
    name: String,
    problem: Option<String>,
    servers: Option<Vec<Shared>>,
    page: usize,
    /// Servers still to ask about, by id; one is asked at a time.
    queue: VecDeque<String>,
    asking: bool,
}

#[derive(Default)]
struct MutualServers {
    host: Host,
    started: bool,
    look: Option<Look>,
    server_names: HashMap<String, String>,
    server_icons: HashMap<String, String>,
    /// Each server's roles' colours, by role name.
    colours: HashMap<String, HashMap<String, u32>>,
    offset_minutes: i64,
}

impl MutualServers {
    fn options(&self) -> Options {
        Options {
            max_roles: self.host.integer("max_roles").clamp(0, 250) as usize,
            joined: self.host.boolean("joined"),
            dots: self.host.boolean("dots"),
            icons: self.host.boolean("icons"),
            offset_minutes: self.offset_minutes,
        }
    }

    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
        draw_page();
    }

    fn show(&mut self, person: &str) {
        let name = match self.host.ask(method::PEOPLE_GET, json!({ "person": person }), "name") {
            Some(HostReturn::Ok(found)) => found["display_name"].as_str().or(found["name"].as_str()).unwrap_or("them").to_owned(),
            _ => "them".to_owned(),
        };
        self.look = Some(Look { person: person.to_owned(), name, ..Look::default() });
        if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), "servers") {
            self.reply("servers", answer);
        }
        self.draw();
        let tag = format!("profile:{person}");
        if let Some(answer) = self.host.ask(method::PEOPLE_PROFILE, json!({ "person": person }), &tag) {
            self.reply(&tag, answer);
        }
    }

    /// Asks about the next server of the page shown, one at a time.
    fn next(&mut self) {
        let Some(look) = self.look.as_mut() else { return };
        if look.asking {
            return;
        }
        let Some(server) = look.queue.pop_front() else { return };
        look.asking = true;
        let tag = format!("member:{}:{server}", look.person);
        let payload = json!({ "person": look.person, "server": server });
        if self.host.boolean("dots") && !self.colours.contains_key(&server) {
            let details = format!("details:{server}");
            if let Some(answer) = self.host.ask(method::SERVERS_DETAILS, json!({ "server": server }), &details) {
                self.reply(&details, answer);
            }
        }
        if let Some(answer) = self.host.ask(method::PEOPLE_PROFILE, payload, &tag) {
            self.reply(&tag, answer);
        }
    }

    /// Queues the servers of the page shown that weren't asked about yet.
    fn queue_page(&mut self) {
        let order_by = self.host.string("sort");
        let Some(look) = self.look.as_mut() else { return };
        let Some(servers) = look.servers.as_mut() else { return };
        order(servers, &order_by);
        look.queue = servers.iter().skip(look.page * PAGE).take(PAGE).filter(|shared| shared.member.is_none()).map(|shared| shared.id.clone()).collect();
        self.next();
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let words = |answer: &HostReturn| match answer {
            HostReturn::Unsupported => "This Yapfast can't read profiles yet (people.profile).".to_owned(),
            HostReturn::Error { message } => message.clone(),
            HostReturn::Denied { reason } => reason.clone(),
            other => format!("{other:?}"),
        };
        if tag == "servers" {
            if let HostReturn::Ok(Value::Array(servers)) = answer {
                for server in servers {
                    if let (Some(id), Some(name)) = (server["id"].as_str(), server["name"].as_str()) {
                        self.server_names.insert(id.to_owned(), name.to_owned());
                        if let Some(icon) = server["icon"].as_str().filter(|icon| !icon.is_empty()) {
                            self.server_icons.insert(id.to_owned(), icon.to_owned());
                        }
                    }
                }
            }
            // A list that came after their profile names the servers already
            // drawn: redraw, never ask again.
            let mut renamed = false;
            if let Some(servers) = self.look.as_mut().and_then(|look| look.servers.as_mut()) {
                for shared in servers.iter_mut() {
                    if let Some(name) = self.server_names.get(&shared.id)
                        && *name != shared.name
                    {
                        shared.name = name.clone();
                        renamed = true;
                    }
                    if shared.icon.is_none() && self.server_icons.contains_key(&shared.id) {
                        shared.icon = self.server_icons.get(&shared.id).cloned();
                        renamed = true;
                    }
                }
            }
            if renamed {
                self.draw();
            }
            return;
        }
        if let Some(server) = tag.strip_prefix("details:") {
            let mut colours = HashMap::new();
            if let HostReturn::Ok(details) = &answer {
                for role in details["roles"].as_array().into_iter().flatten() {
                    if let (Some(name), Some(colour)) = (role["name"].as_str(), role["colour"].as_u64()) {
                        colours.entry(name.to_owned()).or_insert(colour as u32);
                    }
                }
            }
            self.colours.insert(server.to_owned(), colours);
            self.draw();
            return;
        }
        let Some(look) = self.look.as_mut() else { return };
        if let Some(person) = tag.strip_prefix("profile:") {
            if person != look.person {
                return;
            }
            match answer {
                HostReturn::Ok(profile) => {
                    let servers: Vec<Shared> = profile["mutual_servers"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|server| {
                            let id = server["id"].as_str()?.to_owned();
                            Some(Shared {
                                name: self.server_names.get(&id).cloned().unwrap_or_else(|| format!("Server {id}")),
                                icon: self.server_icons.get(&id).cloned(),
                                id,
                                member: None,
                            })
                        })
                        .collect();
                    look.servers = Some(servers);
                    self.queue_page();
                }
                other => look.problem = Some(words(&other)),
            }
            self.draw();
            return;
        }
        if let Some(rest) = tag.strip_prefix("member:")
            && let Some((person, server)) = rest.rsplit_once(':')
        {
            if person != look.person {
                return;
            }
            look.asking = false;
            let member = match answer {
                HostReturn::Ok(profile) => Ok((profile["joined_ms"].as_u64(), profile["role_names"].as_array().into_iter().flatten().filter_map(|role| role.as_str().map(str::to_owned)).collect())),
                other => Err(words(&other)),
            };
            if let Some(shared) = look.servers.iter_mut().flatten().find(|shared| shared.id == server) {
                shared.member = Some(member);
            }
            self.next();
            self.draw();
        }
    }

    fn draw(&self) {
        let Some(look) = &self.look else { return };
        let options = self.options();
        let mut rows = vec![ui::row([ui::title(&format!("Mutual Servers with {}", look.name))])];
        if let Some(problem) = &look.problem {
            rows.push(ui::row([ui::muted(problem)]));
        } else {
            match &look.servers {
                None => rows.push(ui::row([json!({ "kind": "spinner", "text": "Reading their profile" })])),
                Some(servers) if servers.is_empty() => {
                    rows.push(ui::row([ui::empty_state("users", "No servers in common", "You and they aren't in any of the same servers.")]))
                }
                Some(servers) => {
                    // In the order asked, which changes as join dates arrive.
                    let mut servers = servers.clone();
                    order(&mut servers, &self.host.string("sort"));
                    let pages = servers.len().div_ceil(PAGE);
                    let page = look.page.min(pages - 1);
                    for shared in servers.iter().skip(page * PAGE).take(PAGE) {
                        rows.extend(server_rows(shared, &options, self.colours.get(&shared.id)));
                    }
                    let done = servers.iter().filter(|shared| shared.member.is_some()).count();
                    let mut foot = vec![ui::muted(&format!("{} servers", servers.len()))];
                    if !look.queue.is_empty() || look.asking {
                        foot.push(json!({ "kind": "spinner", "text": format!("Asking Discord, {done} read") }));
                    }
                    if page > 0 {
                        foot.push(ui::at_end(ui::small(ui::secondary("previous", "Previous"))));
                    }
                    if page + 1 < pages {
                        foot.push(ui::at_end(ui::small(ui::secondary("more", &format!("Next {}", (servers.len() - (page + 1) * PAGE).min(PAGE))))));
                    }
                    if !foot.is_empty() {
                        rows.push(ui::row(foot));
                    }
                }
            }
        }
        ui::dialog_about(&look.person, ui::tree(rows));
    }

    fn turn(&mut self, by: isize) {
        if let Some(look) = self.look.as_mut() {
            look.page = look.page.saturating_add_signed(by);
        }
        self.queue_page();
        self.draw();
    }
}

/// The plugin's page: its settings in sections.
pub const SECTIONS: &[(&str, &[&str])] = &[
    ("The list", &["sort", "icons"]),
    ("Join dates and roles", &["joined", "dots", "max_roles"]),
];

fn draw_page() {
    kit::form::show(None, SECTIONS);
}

impl Plugin for MutualServers {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            // The settings changed: the dialog that is open is drawn again.
            self.draw();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        match input {
            Input::Menu { action, target } if action == "mutual" => {
                // `people.get` finds a bare id only; a timeline id is `discord:<id>`.
                let person = kit::text::discord_id(&target).unwrap_or(&target).to_owned();
                self.show(&person);
            }
            Input::Widget { slot, id, .. } if slot == "dialog" => match id.as_str() {
                "more" => self.turn(1),
                "previous" => self.turn(-1),
                _ => {}
            },
            Input::Widget { slot, id, .. } if slot == "settings.page" && id == "#opened" => draw_page(),
            Input::Dismissed { slot } if slot == "dialog" => self.look = None,
            _ => {}
        }
    }
}

yapfast_plugin!(MutualServers);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_in_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty());
    }

    #[test]
    fn dates() {
        assert_eq!(date(1_709_424_000_000, 0), "3 Mar 2024");
        assert_eq!(date(1_709_424_000_000, -60), "2 Mar 2024");
    }

    #[test]
    fn a_server_with_its_roles() {
        let shared = Shared {
            id: "1".into(),
            name: "Rust".into(),
            icon: Some("https://cdn.discordapp.com/icons/1/abc.png?size=128".into()),
            member: Some(Ok((Some(1_709_424_000_000), vec!["Admin".into(), "Mod".into(), "Helper".into(), "Bot".into()]))),
        };
        let options = Options { max_roles: 2, joined: true, dots: true, icons: true, offset_minutes: 0 };
        let colours = HashMap::from([("Admin".to_owned(), 0xe74c3c)]);
        let text = yapfast_pdk::json::to_string(&server_rows(&shared, &options, Some(&colours))).unwrap();
        assert!(text.contains("\"Rust\"") && !text.contains("ada") && text.contains("Joined 3 Mar 2024"), "{text}");
        assert!(text.contains("https://cdn.discordapp.com/icons/1/abc.png?size=64"), "{text}");
        assert!(icon_src("https://example.com/a.png").is_none());
        let plain = yapfast_pdk::json::to_string(&server_rows(&shared, &Options { icons: false, ..options.clone() }, None)).unwrap();
        assert!(!plain.contains("discordapp"), "{plain}");
        assert!(text.contains("\"swatch\"") && text.contains("#e74c3c") && text.contains("\"Admin\"") && text.contains("\"Mod +2\"") && !text.contains("🔴") && text.contains("+2") && text.contains("Helper, Bot"), "{text}");
        assert!(text.contains("\"colour\":\"\""), "a role with no colour passes none, so the host draws its own grey: {text}");
        let none = server_rows(&Shared { member: Some(Ok((None, vec![]))), ..shared.clone() }, &Options { max_roles: 0, ..options }, None);
        assert_eq!(none.len(), 1);
    }

    #[test]
    fn servers_sort() {
        let mut servers = vec![
            Shared { id: "1".into(), name: "b".into(), member: Some(Ok((Some(5), vec![]))), ..Shared::default() },
            Shared { id: "2".into(), name: "A".into(), member: None, ..Shared::default() },
            Shared { id: "3".into(), name: "c".into(), member: Some(Ok((Some(1), vec!["x".into()]))), ..Shared::default() },
        ];
        order(&mut servers, "joined");
        assert_eq!(servers.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["3", "1", "2"]);
        order(&mut servers, "name");
        assert_eq!(servers[0].id, "2");
        order(&mut servers, "roles");
        assert_eq!(servers[0].id, "3");
    }
}
