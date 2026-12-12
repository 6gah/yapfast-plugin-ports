//! Show Roles In Chat: a person's highest role beside their name.
//!
//! Re-implemented from the behaviour of Equicord's ShowRolesInChat (GPL-3.0)
//! and BetterDiscord's TopRoleEverywhere; no code of either is used. The
//! badges go on the author line (a decoration's `author`) and on member list
//! rows. Who has which role is learnt from the open member list
//! (`people.members`, and each row `member.decorate` asks about) and, for
//! someone it hasn't sent, from their server profile (`people.profile`),
//! read a few at a time; a server's roles, their order and colours, from
//! `servers.details`. A decoration has 16 ms, so it answers only from what
//! is kept and asks for Yapfast to decorate again when an answer lands.

use std::collections::{HashMap, HashSet, VecDeque};

use kit::{AuthorBadge, Badge, Decorate, DecorateRequest, Decoration, Host, MemberBadge, MemberRequest, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

pub mod roles;
use roles::{Role, bare, hex};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const FRESH_MS: u64 = 10 * 60_000;
/// Profile reads in flight at once.
const IN_FLIGHT: usize = 2;
/// People remembered, the oldest forgotten first.
const KNOWN: usize = 4000;

/// What is known of one person in one server.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    /// Their roles by id, from the member list.
    pub ids: Vec<String>,
    /// Their roles by name, highest first, from their profile.
    pub names: Vec<String>,
    pub owner: bool,
    pub bot: bool,
}

/// A role kept in a list, with its name to show.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// How the badges are made, from the settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub which: String,
    pub name: bool,
    pub dot: bool,
    pub tone: String,
    pub owner: bool,
    pub everyone: bool,
    pub user_id: String,
    /// `hide` the listed roles, or show `only` them.
    pub mode: String,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            which: "top".into(),
            name: true,
            dot: true,
            tone: "muted".into(),
            owner: false,
            everyone: false,
            user_id: "off".into(),
            mode: "hide".into(),
        }
    }
}

/// One badge: its words, tone, the role's own colour for the words, and tooltip.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub text: String,
    pub tone: String,
    /// `#rrggbb`: the words in the role's colour, when Use Role Color is on.
    pub colour: Option<String>,
    pub tooltip: String,
}

/// The roles someone has, highest first, from what is known of them and the
/// server's roles: their ids when the member list said, else their names.
pub fn held(known: &Known, table: &[Role]) -> Vec<Role> {
    if !known.ids.is_empty() {
        return table.iter().filter(|role| known.ids.contains(&role.id)).cloned().collect();
    }
    known
        .names
        .iter()
        .map(|name| table.iter().find(|role| &role.name == name).cloned().unwrap_or_else(|| Role { name: name.clone(), ..Role::default() }))
        .collect()
}

/// The badges for someone: `server` and `person` bare ids, `held` their roles
/// highest first, `listed` the roles of the server's list.
pub fn badges(look: &Look, server: &str, person: &str, held: &[Role], owner: bool, listed: &[Named]) -> Vec<Shown> {
    let in_list = |role: &Role| listed.iter().any(|named| named.id == role.id || (named.id.is_empty() && named.name == role.name));
    let kept: Vec<&Role> = held.iter().filter(|role| if look.mode == "only" { in_list(role) } else { !in_list(role) }).collect();
    let chosen: Vec<&Role> = match look.which.as_str() {
        "all" => kept.iter().take(3).copied().collect(),
        "top_coloured" => kept.iter().find(|role| role.colour.is_some()).into_iter().copied().collect(),
        _ => kept.first().into_iter().copied().collect(),
    };
    let make = |name: &str, colour: Option<u32>, tooltip: String| -> Option<Shown> {
        let colour = colour.filter(|_| look.dot).map(hex);
        // The name alone, in the role's colour (a badge has no icon to colour);
        // with the name off, a dot in that colour is all there is.
        let text = if look.name || colour.is_none() { ui::clip(name, 24) } else { "\u{25cf}".to_owned() };
        // A style saved when "nearest the role's colour" was a choice is quiet.
        let tone = if look.tone == "colour" { "muted".to_owned() } else { look.tone.clone() };
        (!text.trim().is_empty()).then_some(Shown { text, tone, colour, tooltip })
    };
    let mut out: Vec<Shown> = Vec::new();
    if look.owner && owner {
        let colour = chosen.first().and_then(|role| role.colour);
        out.extend(make("Owner", colour, "Owns this server".to_owned()));
    }
    for role in &chosen {
        let tooltip = match role.colour {
            Some(colour) => format!("{} · role, {}", role.name, hex(colour)),
            None => format!("{} · role", role.name),
        };
        out.extend(make(&role.name, role.colour, tooltip));
    }
    if chosen.is_empty() && held.is_empty() && look.everyone && !(look.owner && owner) {
        out.extend(make("@everyone", None, "No role of their own".to_owned()));
    }
    let id = Shown { text: person.to_owned(), tone: "muted".to_owned(), colour: None, tooltip: "User ID".to_owned() };
    let id_fits = !person.is_empty() && person.chars().count() <= 24;
    match look.user_id.as_str() {
        "before" if id_fits => out.insert(0, id),
        "after" if id_fits => {
            out.truncate(2);
            out.push(id);
        }
        _ => {}
    }
    out.truncate(3);
    let _ = server;
    out
}

#[derive(Default)]
struct RolesInChat {
    host: Host,
    roles: HashMap<String, (u64, Vec<Role>)>,
    asked_roles: HashSet<String>,
    known: HashMap<(String, String), Known>,
    order: VecDeque<(String, String)>,
    /// Profiles to read, and those being read.
    queue: VecDeque<(String, String)>,
    reading: HashSet<(String, String)>,
    tried: HashSet<(String, String)>,
    servers: Vec<(String, String)>,
    /// The server list was asked for; a failed answer is not asked again until the next room opens.
    asked_servers: bool,
    /// Each server's icon, by id, from the same list.
    server_icons: HashMap<String, String>,
    /// The page's picks: a server, and a role of it.
    page_server: String,
    page_role: String,
    page_off: String,
    /// A role menu's toggle, waiting for its server's roles.
    toggling: Option<(String, String)>,
    /// The server of the open conversation, as `room_selected` said (none in a DM).
    open_server: Option<String>,
}

impl RolesInChat {
    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn look(&self) -> Look {
        Look {
            which: self.host.string("which"),
            name: self.host.boolean("name"),
            dot: self.host.boolean("dot"),
            tone: self.host.string("tone"),
            owner: self.host.boolean("owner"),
            everyone: self.host.boolean("everyone"),
            user_id: self.host.string("user_id"),
            mode: self.host.string("mode"),
        }
    }

    fn lists(&self) -> HashMap<String, Vec<Named>> {
        self.host.get("lists").unwrap_or_default()
    }

    fn off(&self) -> Vec<Named> {
        self.host.get("off").unwrap_or_default()
    }

    fn table(&self, server: &str) -> Option<&Vec<Role>> {
        self.roles.get(server).map(|(_, roles)| roles)
    }

    /// Asks for a server's roles unless they're fresh or being read.
    fn want_roles(&mut self, server: &str) {
        let now = kit::now_ms();
        let fresh = self.roles.get(server).is_some_and(|(at, _)| now == 0 || now.saturating_sub(*at) < FRESH_MS);
        if fresh || !self.asked_roles.insert(server.to_owned()) {
            return;
        }
        self.ask(method::SERVERS_DETAILS, json!({ "server": server }), &format!("details:{server}"));
    }

    fn learn(&mut self, server: &str, person: &str, edit: impl FnOnce(&mut Known)) -> bool {
        let key = (server.to_owned(), person.to_owned());
        let before = self.known.get(&key).cloned();
        if before.is_none() {
            self.order.push_back(key.clone());
            while self.order.len() > KNOWN {
                if let Some(old) = self.order.pop_front() {
                    self.known.remove(&old);
                }
            }
        }
        let entry = self.known.entry(key).or_default();
        edit(entry);
        before.as_ref() != Some(entry)
    }

    /// The open member list, read again: true when someone's roles changed.
    fn read_members(&mut self, server: &str) -> bool {
        let Some(HostReturn::Ok(Value::Array(members))) = self.host.ask(method::PEOPLE_MEMBERS, json!({}), "members") else {
            return false;
        };
        let mut changed = false;
        for member in &members {
            let Some(id) = member["id"].as_str().or(member["person"].as_str()) else { continue };
            let ids: Vec<String> = member["roles"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|id| bare(id).to_owned()).collect();
            let bot = member["bot"].as_bool().unwrap_or(false);
            changed |= self.learn(server, bare(id), |known| {
                known.ids = ids;
                known.bot = bot;
            });
        }
        changed
    }

    fn room_opened(&mut self, server: Option<String>) {
        let Some(server) = server else { return };
        self.want_roles(&server);
        if self.read_members(&server) {
            kit::redecorate();
        }
    }

    /// Reads the next profiles in the queue, a few at a time.
    fn pump(&mut self) {
        while self.reading.len() < IN_FLIGHT {
            let Some((server, person)) = self.queue.pop_front() else { return };
            self.reading.insert((server.clone(), person.clone()));
            self.ask(method::PEOPLE_PROFILE, json!({ "person": person, "server": server }), &format!("profile:{server}:{person}"));
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if let Some(server) = tag.strip_prefix("details:") {
            self.asked_roles.remove(server);
            let roles = match &answer {
                HostReturn::Ok(details) => roles::roles_of(details),
                _ => Vec::new(),
            };
            self.roles.insert(server.to_owned(), (kit::now_ms(), roles));
            kit::redecorate();
            if self.page_server == server {
                self.draw_page();
            }
            if let Some((waiting, role)) = self.toggling.clone()
                && waiting == server
            {
                self.toggling = None;
                self.toggle(server, &role);
            }
            return;
        }
        if let Some(rest) = tag.strip_prefix("profile:") {
            let Some((server, person)) = rest.split_once(':') else { return };
            let key = (server.to_owned(), person.to_owned());
            self.reading.remove(&key);
            if let HostReturn::Ok(profile) = &answer {
                let names: Vec<String> = profile["role_names"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
                if self.learn(server, person, |known| {
                    if known.ids.is_empty() {
                        known.names = names;
                    }
                }) {
                    kit::redecorate();
                }
            }
            self.pump();
            return;
        }
        if tag == "servers" {
            if let HostReturn::Ok(Value::Array(servers)) = &answer {
                for server in servers {
                    if let (Some(id), Some(icon)) = (server["id"].as_str(), server["icon"].as_str().filter(|icon| icon.starts_with("https://"))) {
                        self.server_icons.insert(bare(id).to_owned(), icon.to_owned());
                    }
                }
                self.servers = servers
                    .iter()
                    .filter_map(|server| Some((bare(server["id"].as_str()?).to_owned(), server["name"].as_str()?.to_owned())))
                    .collect();
            }
            self.draw_page();
        }
    }

    fn server_name(&self, server: &str) -> String {
        self.servers.iter().find(|(id, _)| id == server).map(|(_, name)| name.clone()).unwrap_or_else(|| format!("Server {server}"))
    }

    /// Lists or takes a role off its server's list, from its menu.
    fn toggle(&mut self, server: &str, role: &str) {
        let name = self.table(server).and_then(|roles| roles.iter().find(|r| r.id == role)).map(|r| r.name.clone());
        let Some(name) = name else {
            ui::toast("Couldn't find the role: it isn't in its server any more");
            return;
        };
        let mut lists = self.lists();
        let list = lists.entry(server.to_owned()).or_default();
        let listed = if let Some(at) = list.iter().position(|named| named.id == role) {
            list.remove(at);
            false
        } else {
            list.push(Named { id: role.to_owned(), name: name.clone() });
            true
        };
        lists.retain(|_, list| !list.is_empty());
        self.host.put("lists", &lists);
        let only = self.host.string("mode") == "only";
        let shown = listed == only;
        ui::toast(&format!("{name} is {} in chat now", if shown { "shown" } else { "hidden" }));
        kit::redecorate();
        self.draw_page();
    }

    /// The server of the open conversation, as `room_selected` said.
    fn selected_server(&self) -> Option<String> {
        self.open_server.clone()
    }

    fn draw_page(&mut self) {
        if self.servers.is_empty() && !self.asked_servers {
            self.asked_servers = true;
            self.ask(method::SERVERS_LIST, json!({}), "servers");
        }
        let only = self.host.string("mode") == "only";
        let lists = self.lists();
        let mut listed: Vec<(String, usize, Named)> = Vec::new();
        for (server, list) in &lists {
            for (index, named) in list.iter().enumerate() {
                listed.push((server.clone(), index, named.clone()));
            }
        }
        listed.sort_by(|a, b| (self.server_name(&a.0), &a.2.name).cmp(&(self.server_name(&b.0), &b.2.name)));
        let title = if only { "Roles shown" } else { "Roles hidden" };
        let caption = if listed.is_empty() { title.to_owned() } else { format!("{title} \u{b7} {}", listed.len()) };
        let mut roles_rows = vec![ui::row([ui::muted(if only {
            "Only these roles are shown, per server; a server with none listed shows none."
        } else {
            "These roles are never shown. Right-click a role on a profile to hide or show it."
        })])];
        if listed.is_empty() {
            roles_rows.push(ui::row([ui::empty_state("inbox", "No roles listed yet", "Pick a server and one of its roles below.")]));
        } else {
            for (server, index, named) in listed.iter().take(60) {
                let icon = self.server_icons.get(server).cloned().unwrap_or_default();
                roles_rows.push(ui::row([ui::list_row(&icon, &named.name, &self.server_name(server), false, [ui::ghost(&format!("remove.{server}.{index}"), "Remove")])]));
            }
        }
        let server_options: Vec<(String, String)> = self
            .servers
            .iter()
            .take(64)
            .map(|(id, name)| (ui::clip(name, 60), self.server_icons.get(id).cloned().unwrap_or_default()))
            .collect();
        let server_labels: Vec<String> = server_options.iter().map(|(name, _)| name.clone()).collect();
        if server_labels.is_empty() {
            roles_rows.push(ui::row([ui::muted("Your servers appear here once Yapfast has listed them.")]));
        } else {
            if self.page_server.is_empty()
                && let Some((id, _)) = self.servers.first()
            {
                self.page_server = id.clone();
            }
            let chosen_server = ui::clip(&self.server_name(&self.page_server), 60);
            roles_rows.push(ui::row([ui::setting("Add a role from", "", ui::picker_with_icons("pick-server", "", &server_options, &chosen_server))]));
            let server = self.page_server.clone();
            match self.table(&server).cloned() {
                Some(roles) if !roles.is_empty() => {
                    let names: Vec<String> = roles.iter().take(64).map(|role| ui::clip(&role.name, 60)).collect();
                    if !names.contains(&self.page_role) {
                        self.page_role = names[0].clone();
                    }
                    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
                    roles_rows.push(ui::row([ui::setting_with("Role", "", [
                        ui::dropdown("pick-role", "", &refs, &self.page_role),
                        ui::small(ui::secondary("add-role", "Add")),
                    ])]));
                }
                Some(_) => roles_rows.push(ui::row([ui::muted("This server has no roles of its own.")])),
                None => {
                    self.want_roles(&server);
                    roles_rows.push(ui::row([ui::spinner("Reading its roles")]));
                }
            }
        }

        let off = self.off();
        let off_caption = if off.is_empty() { "Servers it stays off in".to_owned() } else { format!("Servers it stays off in \u{b7} {}", off.len()) };
        let mut off_rows = vec![ui::row([ui::muted("No roles are shown in these servers at all.")])];
        for (index, named) in off.iter().enumerate() {
            let icon = self.server_icons.get(&named.id).cloned().unwrap_or_default();
            off_rows.push(ui::row([ui::list_row(&icon, &named.name, "", false, [ui::ghost(&format!("remove-off.{index}"), "Remove")])]));
        }
        if !server_labels.is_empty() {
            let chosen = if server_labels.contains(&self.page_off) { self.page_off.clone() } else { server_labels[0].clone() };
            off_rows.push(ui::row([ui::setting_with("Add a server", "", [
                ui::picker_with_icons("pick-off", "", &server_options, &chosen),
                ui::small(ui::secondary("add-off", "Add")),
            ])]));
        }

        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = vec![
            ui::row([ui::muted("Puts a person's roles beside their name in chat and in the member list. Who has which role comes from the member list and, for people it hasn't sent, their server profile.")]),
        ];
        // In sections; the original's two (Show Bots, Use Role Color) keep
        // their order and lead their sections.
        rows.extend(ui::group("Where", [form(&["chat", "member_list"])]));
        rows.extend(ui::group("Which roles", [form(&["bots", "which", "owner", "everyone", "lookup"])]));
        rows.extend(ui::group("How it looks", [form(&["dot", "name", "tone", "user_id"])]));
        // The manifest's mode select as a segmented control, in the same card
        // as the list it governs.
        let modes = ["Hidden", "The only ones shown"];
        roles_rows.insert(0, ui::row([ui::setting("The roles listed on this page are", "", ui::segmented("seg.mode", &modes, modes[usize::from(only)]))]));
        rows.extend(ui::group(&caption, roles_rows));
        rows.extend(ui::group(&off_caption, off_rows));
        let tree = ui::tree(rows);
        ui::set_slot("settings.page", tree);
    }

    fn page_input(&mut self, id: &str, value: &str) {
        match id {
            "#opened" => {}
            "pick-server" => {
                if let Some((server, _)) = self.servers.iter().find(|(_, name)| ui::clip(name, 60) == value) {
                    self.page_server = server.clone();
                    self.page_role.clear();
                }
            }
            "pick-role" => self.page_role = value.to_owned(),
            "seg.mode" => {
                self.host.set("mode", if value == "Hidden" { "hide" } else { "only" });
                kit::redecorate();
            }
            "pick-off" => self.page_off = value.to_owned(),
            "add-role" => {
                let server = self.page_server.clone();
                let role = self.table(&server).and_then(|roles| roles.iter().find(|role| ui::clip(&role.name, 60) == self.page_role).cloned());
                if let Some(role) = role {
                    let mut lists = self.lists();
                    let list = lists.entry(server).or_default();
                    if !list.iter().any(|named| named.id == role.id) {
                        list.push(Named { id: role.id, name: role.name });
                    }
                    self.host.put("lists", &lists);
                    kit::redecorate();
                }
            }
            "add-off" => {
                let label = if self.page_off.is_empty() { self.servers.first().map(|(_, name)| ui::clip(name, 60)).unwrap_or_default() } else { self.page_off.clone() };
                if let Some((server, name)) = self.servers.iter().find(|(_, name)| ui::clip(name, 60) == label).cloned() {
                    let mut off = self.off();
                    if !off.iter().any(|named| named.id == server) {
                        off.push(Named { id: server, name });
                    }
                    self.host.put("off", &off);
                    kit::redecorate();
                }
            }
            _ => {
                if let Some(rest) = id.strip_prefix("remove-off.") {
                    let mut off = self.off();
                    if let Ok(index) = rest.parse::<usize>()
                        && index < off.len()
                    {
                        off.remove(index);
                        self.host.put("off", &off);
                        kit::redecorate();
                    }
                } else if let Some(rest) = id.strip_prefix("remove.") {
                    let Some((server, index)) = rest.rsplit_once('.') else { return };
                    let mut lists = self.lists();
                    if let (Some(list), Ok(index)) = (lists.get_mut(server), index.parse::<usize>())
                        && index < list.len()
                    {
                        list.remove(index);
                        lists.retain(|_, list| !list.is_empty());
                        self.host.put("lists", &lists);
                        kit::redecorate();
                    }
                } else {
                    return;
                }
            }
        }
        self.draw_page();
    }
}

impl Decorate for RolesInChat {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if !self.host.boolean("chat") {
            return None;
        }
        let (server, _) = kit::text::room_parts(&request.room)?;
        if server == "@me" {
            return None;
        }
        let server = bare(server).to_owned();
        if self.off().iter().any(|named| named.id == server) {
            return None;
        }
        let person = bare(&request.author).to_owned();
        self.want_roles(&server);
        let key = (server.clone(), person.clone());
        let Some(known) = self.known.get(&key).cloned() else {
            if self.host.boolean("lookup") && self.tried.insert(key.clone()) {
                self.queue.push_back(key);
                self.pump();
            }
            return None;
        };
        if known.bot && !self.host.boolean("bots") {
            return None;
        }
        let table = self.table(&server).cloned().unwrap_or_default();
        let held = held(&known, &table);
        let listed = self.lists().remove(&server).unwrap_or_default();
        let shown = badges(&self.look(), &server, &person, &held, known.owner, &listed);
        if shown.is_empty() {
            return None;
        }
        Decoration::author(shown.iter().map(|badge| {
            let made = AuthorBadge::new(&badge.text, &badge.tone).tip(&badge.tooltip);
            match &badge.colour {
                Some(colour) => made.text_colour(colour),
                None => made,
            }
        }))
        .into_answer()
    }
}

impl Badge for RolesInChat {
    fn member(&mut self, request: MemberRequest) -> Option<Value> {
        let server = bare(&request.server).to_owned();
        let person = bare(&request.member).to_owned();
        let ids: Vec<String> = request.roles.iter().map(|id| bare(id).to_owned()).collect();
        let changed = self.learn(&server, &person, |known| {
            known.ids = ids;
            known.owner = request.owner;
            known.bot = request.bot;
        });
        if changed {
            kit::redecorate();
        }
        if !self.host.boolean("member_list") || (request.bot && !self.host.boolean("bots")) || self.off().iter().any(|named| named.id == server) {
            return None;
        }
        self.want_roles(&server);
        let table = self.table(&server).cloned().unwrap_or_default();
        let known = self.known.get(&(server.clone(), person.clone())).cloned().unwrap_or_default();
        let mut held = held(&known, &table);
        if held.is_empty() && table.is_empty() {
            // The roles' order isn't known yet: the names as the row gave them.
            held = request.role_names.iter().map(|name| Role { name: name.clone(), ..Role::default() }).collect();
        }
        let listed = self.lists().remove(&server).unwrap_or_default();
        let mut look = self.look();
        look.user_id = "off".into();
        let first = badges(&look, &server, &person, &held, request.owner, &listed).into_iter().next()?;
        let tone = if first.tone == "normal" { "muted".to_owned() } else { first.tone };
        let made = MemberBadge::new(&first.text, &tone);
        match &first.colour {
            Some(colour) => made.text_colour(colour),
            None => made,
        }
        .into_answer()
    }
}

impl Plugin for RolesInChat {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        let _ = self.lists();
        let _ = self.off();
        self.draw_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            kit::redecorate();
            self.draw_page();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                let server = event.room_view().and_then(|room| room.server).filter(|server| !server.is_empty()).map(|server| bare(&server).to_owned());
                self.open_server = server.clone();
                self.asked_servers = false;
                self.room_opened(server);
            }
            Event::Other(_) => {
                if let Some(server) = self.selected_server()
                    && self.read_members(&server)
                {
                    kit::redecorate();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "toggle-role" => {
                // The subject is `<server>:<role>`: the role's own server, not
                // the open one; a bare role id falls back to the open one.
                let (named, role) = kit::text::role_target(&target);
                let role = bare(role).to_owned();
                let Some(server) = named.map(|server| bare(server).to_owned()).or_else(|| self.selected_server()) else {
                    ui::toast("Open one of the role's server's channels first");
                    return;
                };
                if self.table(&server).is_some() {
                    self.toggle(&server, &role);
                } else {
                    self.toggling = Some((server.clone(), role));
                    self.want_roles(&server);
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => self.page_input(&id, &value),
            _ => {}
        }
    }
}

yapfast_plugin!(RolesInChat);
kit::export!(decorate: RolesInChat);
kit::export!(member_decorate: RolesInChat);

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: &str, name: &str, colour: Option<u32>) -> Role {
        Role { id: id.into(), name: name.into(), colour, ..Role::default() }
    }

    #[test]
    fn which_roles_show() {
        let held = [role("1", "Helpers", None), role("2", "Mods", Some(0x3498db)), role("3", "Art", Some(0x2ecc71)), role("4", "Fans", None)];
        let look = Look::default();
        assert_eq!(badges(&look, "s", "9", &held, false, &[])[0].text, "Helpers");
        let coloured = Look { which: "top_coloured".into(), ..Look::default() };
        let mods = &badges(&coloured, "s", "9", &held, false, &[])[0];
        assert_eq!((mods.text.as_str(), mods.colour.as_deref()), ("Mods", Some("#3498db")));
        let hidden = [Named { id: "1".into(), name: "Helpers".into() }];
        assert_eq!(badges(&look, "s", "9", &held, false, &hidden)[0].text, "Mods");
        let only = Look { mode: "only".into(), ..Look::default() };
        assert_eq!(badges(&only, "s", "9", &held, false, &hidden)[0].text, "Helpers");
        let all = Look { which: "all".into(), user_id: "after".into(), dot: false, ..Look::default() };
        let shown = badges(&all, "s", "123456789012345678", &held, false, &[]);
        assert_eq!(shown.iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["Helpers", "Mods", "123456789012345678"]);
        assert!(shown[1].colour.is_none());
        let nameless = Look { name: false, ..Look::default() };
        assert_eq!(badges(&nameless, "s", "9", &held[1..2], false, &[])[0].text, "\u{25cf}");
        let owner = Look { owner: true, ..Look::default() };
        assert_eq!(badges(&owner, "s", "9", &held, true, &[]).iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["Owner", "Helpers"]);
        let everyone = Look { everyone: true, ..Look::default() };
        assert_eq!(badges(&everyone, "s", "9", &[], false, &[])[0].text, "@everyone");
        assert!(badges(&look, "s", "9", &[], false, &[]).is_empty());
        let long = [role("5", "An extremely long role name indeed", Some(0xff0000))];
        assert!(badges(&look, "s", "9", &long, false, &[])[0].text.chars().count() <= 24);
    }

    #[test]
    fn names_from_a_profile_meet_the_table() {
        let table = [role("2", "Mods", Some(1)), role("1", "Helpers", None)];
        let known = Known { names: vec!["Mods".into(), "Gone".into()], ..Known::default() };
        let roles = held(&known, &table);
        assert_eq!(roles[0].id, "2");
        assert_eq!(roles[1].name, "Gone");
        let by_id = Known { ids: vec!["1".into(), "2".into()], ..Known::default() };
        assert_eq!(held(&by_id, &table).iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Mods", "Helpers"]);
    }
}
