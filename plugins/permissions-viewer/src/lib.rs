//! Permissions Viewer: what a member, a channel or a server's roles may do,
//! for anyone, not only those who manage roles.
//!
//! A port of Vencord's PermissionsViewer (Nuckyz, Ven; GPL-3.0-or-later) and
//! BetterDiscord's PermissionsViewer (Zerebos). View permissions is a row on a
//! member's, a channel's, a server's and a role's menu; it opens one window: a
//! drop-down of what to look at (the server's roles, a member's roles and
//! their effective permissions, a channel's overwrites), a search over the
//! permissions, and each permission allowed or denied, with the role that
//! gives it. A member's profile can carry a Permissions section too (Vencord's
//! button in the roles list, BetterDiscord's popout list).
//!
//! Yapfast's own Roles and Channel Permissions pages edit these for people who
//! manage roles; nothing in Yapfast shows them to anyone else.
//!
//! Reads: `servers.details` (roles, owner, the account's own permissions),
//! `people.member` (a member's role ids, from the open server's member list;
//! `people.profile` names their roles when the list hasn't got them),
//! `rooms.overwrites` (a channel's overwrites), `people.get` (names of members
//! with an overwrite), `rooms.get`, `servers.list`. Nothing is read on a timer.

mod perms;

use std::collections::HashMap;

use kit::scope::Picker;
use kit::server::Overwrite;
use kit::{Host, ui};
use perms::GROUPS;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Discord's Administrator bit.
const ADMINISTRATOR: u32 = 3;

/// The permissions Discord asks moderators to protect with two-factor
/// authentication (Mod View's "Elevated" ones).
pub const KEY: [u32; 11] = [1, 2, 3, 4, 5, 13, 28, 29, 30, 34, 41];

/// How long a server's roles are trusted before they are read again.
const FRESH_MS: u64 = 60_000;

/// The most elements a dialog or a profile section takes.
const MOST: usize = 250;

/// The drop-down's most options (Yapfast's).
const OPTIONS: usize = 64;

/// The most profiles whose section is kept drawn.
const PROFILES: usize = 32;

// ---- Ids ----

fn bare(id: &str) -> &str {
    kit::text::discord_id(id).unwrap_or_else(|| id.rsplit(':').next().unwrap_or(id))
}

fn same(a: &str, b: &str) -> bool {
    a == b || bare(a) == bare(b)
}

/// Every permission bit the viewer names.
pub fn every_bit() -> u64 {
    GROUPS.iter().flat_map(|(_, list)| list.iter()).fold(0, |all, (bit, _, _)| all | (1u64 << bit))
}

fn bits(text: &str) -> u64 {
    text.trim().parse().unwrap_or(0)
}

/// `#rrggbb` for a role's colour.
fn hex(colour: u32) -> String {
    format!("#{:06x}", colour & 0xff_ffff)
}

// ---- What the host tells ----

/// One role of a server, as `servers.details` lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub colour: Option<u32>,
    pub icon: String,
    pub position: i64,
    pub permissions: u64,
}

/// A server's roles, owner and the account's own permissions there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Details {
    /// Highest first, as the host gives them.
    pub roles: Vec<Role>,
    pub owner: Option<String>,
    pub mine: u64,
}

pub fn parse_details(details: &Value) -> Details {
    let roles = details["roles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|role| {
            Some(Role {
                id: role["id"].as_str()?.to_owned(),
                name: role["name"].as_str().unwrap_or_default().to_owned(),
                colour: role["colour"].as_u64().map(|colour| colour as u32).filter(|colour| *colour != 0),
                icon: role["icon"].as_str().unwrap_or_default().to_owned(),
                position: role["position"].as_i64().unwrap_or(0),
                permissions: bits(role["permissions"].as_str().unwrap_or("0")),
            })
        })
        .collect();
    Details {
        roles,
        owner: details["owner"].as_str().filter(|owner| !owner.is_empty()).map(str::to_owned),
        mine: bits(details["permissions"].as_str().unwrap_or("0")),
    }
}

/// A member of the server: who they are and which roles they hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub avatar: String,
    /// Role ids, when the member list has them.
    pub role_ids: Vec<String>,
    /// Role names, from their profile, when it doesn't.
    pub role_names: Vec<String>,
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
}

pub fn parse_member(member: &Value) -> Option<Member> {
    member["id"].as_str().map(|id| Member {
        id: id.to_owned(),
        name: member["name"].as_str().unwrap_or_default().to_owned(),
        avatar: member["avatar"].as_str().unwrap_or_default().to_owned(),
        role_ids: strings(&member["roles"]),
        role_names: Vec::new(),
    })
}

/// The roles a member holds, highest first, with @everyone (the server's own
/// id) last. By id when the member list gave them, else by name.
pub fn held<'a>(roles: &'a [Role], server: &str, member: &Member) -> Vec<&'a Role> {
    let mut found: Vec<&Role> = roles
        .iter()
        .filter(|role| !same(&role.id, server))
        .filter(|role| {
            if member.role_ids.is_empty() {
                member.role_names.iter().any(|name| *name == role.name)
            } else {
                member.role_ids.iter().any(|id| same(id, &role.id))
            }
        })
        .collect();
    found.sort_by_key(|role| std::cmp::Reverse(role.position));
    found.extend(roles.iter().filter(|role| same(&role.id, server)));
    found
}

/// True when the roles came from names (no ids) and a name fits two roles:
/// Discord allows that, so the member may be credited with a role they lack.
pub fn name_clash(roles: &[Role], server: &str, member: &Member) -> bool {
    member.role_ids.is_empty()
        && member
            .role_names
            .iter()
            .any(|name| roles.iter().filter(|role| !same(&role.id, server) && role.name == *name).count() > 1)
}

/// What a member may do in a channel, as Discord works it out: Administrator
/// holds everything; else @everyone's overwrite, then their roles' together,
/// then their own.
pub fn effective(base: u64, server: &str, ids: &[String], person: &str, overwrites: &[Overwrite]) -> u64 {
    if base & (1u64 << ADMINISTRATOR) != 0 {
        return u64::MAX;
    }
    let mut bits = base;
    if let Some(everyone) = overwrites.iter().find(|o| o.is_role() && same(&o.id, server)) {
        bits = (bits & !everyone.deny_bits()) | everyone.allow_bits();
    }
    let (mut allow, mut deny) = (0, 0);
    for overwrite in overwrites.iter().filter(|o| o.is_role() && !same(&o.id, server) && ids.iter().any(|id| same(id, &o.id))) {
        allow |= overwrite.allow_bits();
        deny |= overwrite.deny_bits();
    }
    bits = (bits & !deny) | allow;
    if let Some(own) = overwrites.iter().find(|o| !o.is_role() && same(&o.id, person)) {
        bits = (bits & !own.deny_bits()) | own.allow_bits();
    }
    bits
}

// ---- What the window looks at ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// What the account itself may do.
    Mine,
    /// A member's permissions from all their roles together.
    Effective,
    /// A member's permissions in the open channel.
    Here,
    Owner,
    Role,
    Member,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Mine => "Your account",
            Kind::Effective => "Combined",
            Kind::Here => "In this channel",
            Kind::Owner => "Server owner",
            Kind::Role => "Role",
            Kind::Member => "Member",
        }
    }
}

/// A role that gives a member permissions, for "granted by".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Giver {
    pub name: String,
    pub permissions: u64,
    pub colour: Option<u32>,
}

/// One thing to look at: its allowed and denied bits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entity {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub colour: Option<u32>,
    pub picture: String,
    pub allow: u64,
    pub deny: u64,
    /// The roles behind a member's combined permissions, in the order the
    /// sort setting gives the credit.
    pub by: Vec<Giver>,
    /// They own the server.
    pub owner: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Allowed,
    Denied,
    Neutral,
}

impl Entity {
    fn new(id: &str, name: &str, kind: Kind) -> Entity {
        Entity { id: id.to_owned(), name: name.to_owned(), kind, colour: None, picture: String::new(), allow: 0, deny: 0, by: Vec::new(), owner: false }
    }

    pub fn state(&self, bit: u32) -> State {
        let flag = 1u64 << bit;
        if self.allow & flag != 0 {
            State::Allowed
        } else if self.deny & flag != 0 {
            State::Denied
        } else {
            State::Neutral
        }
    }

    /// The roles (or the owner) that give a member `bit`, in order.
    pub fn granted_by(&self, bit: u32) -> Vec<String> {
        if self.owner {
            return vec!["Server owner".to_owned()];
        }
        let flag = 1u64 << bit;
        self.by.iter().filter(|giver| giver.permissions & flag != 0 || giver.permissions & (1u64 << ADMINISTRATOR) != 0).map(|giver| giver.name.clone()).collect()
    }
}

/// A set of bits as allowed (and everything else denied), as Discord's
/// effective permissions read.
fn all_or_none(entity: &mut Entity, held: u64) {
    entity.allow = held & every_bit();
    entity.deny = every_bit() & !held;
}

/// Roles by position, highest first, @everyone last.
fn role_entities(roles: &[Role], server: &str) -> Vec<Entity> {
    let mut list: Vec<&Role> = roles.iter().filter(|role| !same(&role.id, server)).collect();
    list.sort_by_key(|role| std::cmp::Reverse(role.position));
    list.extend(roles.iter().filter(|role| same(&role.id, server)));
    list.into_iter().map(|role| role_entity(role, server)).collect()
}

fn role_entity(role: &Role, server: &str) -> Entity {
    let name = if same(&role.id, server) { "@everyone" } else { role.name.as_str() };
    let mut entity = Entity::new(&role.id, name, Kind::Role);
    entity.colour = role.colour;
    entity.picture = role.icon.clone();
    entity.allow = role.permissions;
    entity
}

/// Everything a server's window can look at: what the account may do, then
/// each role.
pub fn server_entities(details: &Details, server: &str) -> Vec<Entity> {
    let mut all = Vec::new();
    let mut mine = Entity::new("mine", "You", Kind::Mine);
    all_or_none(&mut mine, details.mine);
    all.push(mine);
    all.extend(role_entities(&details.roles, server));
    all
}

/// A member's window: their combined permissions, the owner's, in the open
/// channel, then each role they hold.
pub fn user_entities(details: &Details, server: &str, member: &Member, here: Option<(&str, &[Overwrite])>, highest_first: bool) -> Vec<Entity> {
    let roles = held(&details.roles, server, member);
    let base = roles.iter().fold(0, |all, role| all | role.permissions);
    let owner = details.owner.as_deref().is_some_and(|owner| same(owner, &member.id));
    let mut credit: Vec<&Role> = roles.clone();
    if !highest_first {
        credit.reverse();
    }
    let by: Vec<Giver> = credit.iter().map(|role| Giver { name: if same(&role.id, server) { "@everyone".to_owned() } else { role.name.clone() }, permissions: role.permissions, colour: role.colour }).collect();
    let all_of_it = owner || base & (1u64 << ADMINISTRATOR) != 0;
    let mut combined = Entity::new("combined", "Effective permissions", Kind::Effective);
    all_or_none(&mut combined, if all_of_it { u64::MAX } else { base });
    combined.by = by;
    combined.owner = owner;
    let mut all = vec![combined];
    if let Some((name, overwrites)) = here
        && !owner
    {
        let ids: Vec<String> = roles.iter().map(|role| role.id.clone()).collect();
        let mut channel = Entity::new("here", &format!("In #{name}"), Kind::Here);
        all_or_none(&mut channel, effective(base, server, &ids, &member.id, overwrites));
        all.push(channel);
    }
    if owner {
        let mut crown = Entity::new("owner", "Server owner", Kind::Owner);
        all_or_none(&mut crown, u64::MAX);
        crown.owner = true;
        all.push(crown);
    }
    all.extend(roles.iter().map(|role| role_entity(role, server)));
    all
}

/// A channel's window: what the account may do there, then each overwrite,
/// roles highest first, then members.
pub fn channel_entities(details: &Details, server: &str, mine: u64, overwrites: &[Overwrite], people: &HashMap<String, (String, String)>) -> Vec<Entity> {
    let mut all = Vec::new();
    let mut you = Entity::new("mine", "You here", Kind::Mine);
    all_or_none(&mut you, mine);
    all.push(you);
    let mut roles: Vec<(&Overwrite, Option<&Role>)> =
        overwrites.iter().filter(|o| o.is_role()).map(|o| (o, details.roles.iter().find(|role| same(&role.id, &o.id)))).collect();
    roles.sort_by_key(|(o, role)| (same(&o.id, server), std::cmp::Reverse(role.map_or(0, |role| role.position))));
    for (overwrite, role) in roles {
        let name = if same(&overwrite.id, server) { "@everyone".to_owned() } else { role.map_or_else(|| "Unknown role".to_owned(), |role| role.name.clone()) };
        let mut entity = Entity::new(&overwrite.id, &name, Kind::Role);
        entity.colour = role.and_then(|role| role.colour);
        entity.picture = role.map(|role| role.icon.clone()).unwrap_or_default();
        entity.allow = overwrite.allow_bits();
        entity.deny = overwrite.deny_bits();
        all.push(entity);
    }
    for overwrite in overwrites.iter().filter(|o| !o.is_role()) {
        let (name, avatar) = people.get(bare(&overwrite.id)).cloned().unwrap_or_else(|| ("Unknown member".to_owned(), String::new()));
        let mut entity = Entity::new(&overwrite.id, &name, Kind::Member);
        entity.picture = avatar;
        entity.allow = overwrite.allow_bits();
        entity.deny = overwrite.deny_bits();
        all.push(entity);
    }
    all
}

/// Whether a channel's overwrites change anything: none, or only an empty
/// one for @everyone, is "no permission overrides" to BetterDiscord.
pub fn has_overwrites(overwrites: &[Overwrite], server: &str) -> bool {
    overwrites.iter().any(|o| !(o.is_role() && same(&o.id, server)) || o.allow_bits() != 0 || o.deny_bits() != 0)
}

/// The dropdown's option for each entity, told apart when two share a name.
pub fn labels(entities: &[&Entity]) -> Vec<String> {
    entities
        .iter()
        .map(|entity| {
            let twins = entities.iter().filter(|other| other.name == entity.name).count();
            if twins > 1 { format!("{} ({})", entity.name, bare(&entity.id)) } else { entity.name.clone() }
        })
        .collect()
}

// ---- Drawing ----

/// How many cells and rows a tree holds, as Yapfast counts toward its limit.
pub fn count(tree: &Value) -> usize {
    match tree {
        Value::Object(map) => usize::from(map.contains_key("kind") || map.contains_key("cells")) + map.values().map(count).sum::<usize>(),
        Value::Array(list) => list.iter().map(count).sum(),
        _ => 0,
    }
}

/// The rows of one entity's permissions, by Discord's groups. `by` puts the
/// role that gives a permission at the row's end. Neutral rows show only
/// when `neutral` is on; `find` narrows by title.
pub fn permission_rows(entity: &Entity, find: &str, neutral: bool, by: bool) -> Vec<Value> {
    let find = find.trim().to_lowercase();
    let mut rows = Vec::new();
    for (group, list) in GROUPS {
        let mut lines = Vec::new();
        for (bit, title, text) in *list {
            if !find.is_empty() && !title.to_lowercase().contains(&find) {
                continue;
            }
            match entity.state(*bit) {
                State::Allowed | State::Denied => {
                    let allowed = entity.state(*bit) == State::Allowed;
                    let mut cells = vec![ui::glyph(if allowed { "check" } else { "close" }, if allowed { "success" } else { "danger" }), ui::tip(ui::text(title), text)];
                    if by && allowed {
                        let givers = entity.granted_by(*bit);
                        if let Some(first) = givers.first() {
                            cells.push(ui::at_end(ui::tip(ui::muted(first), &format!("Granted by {}", givers.join(", ")))));
                        }
                    }
                    lines.push(ui::row(cells));
                }
                State::Neutral if neutral => lines.push(ui::row([ui::tip(ui::muted(title), &format!("{text} Not set here."))])),
                State::Neutral => {}
            }
        }
        if !lines.is_empty() {
            rows.push(ui::row([ui::caption(group)]));
            rows.extend(lines);
        }
    }
    rows
}

// ---- Plugin ----

/// A value a call may not have answered yet.
#[derive(Clone, Debug, Default)]
enum Loaded<T> {
    #[default]
    Waiting,
    Done(T),
    Failed(String),
}

impl<T> Loaded<T> {
    fn done(&self) -> Option<&T> {
        match self {
            Loaded::Done(value) => Some(value),
            _ => None,
        }
    }

    fn failed(&self) -> Option<&str> {
        match self {
            Loaded::Failed(why) => Some(why),
            _ => None,
        }
    }
}

fn why(answer: &HostReturn) -> String {
    match answer {
        HostReturn::Error { message } => message.clone(),
        HostReturn::Denied { reason } => reason.clone(),
        _ => "no answer".to_owned(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Target {
    User(String),
    Channel(String),
    Server,
}

struct View {
    serial: u64,
    server: String,
    target: Target,
    /// What the window looks at now: an entity's id.
    pick: Option<String>,
    find: String,
    pfind: String,
    header: String,
    details: Loaded<Details>,
    member: Loaded<Member>,
    access: Loaded<kit::server::RoomAccess>,
    here: Loaded<kit::server::RoomAccess>,
    here_name: String,
    /// Members with an overwrite: bare id to name and avatar.
    people: HashMap<String, (String, String)>,
}

/// One profile's section.
struct Profile {
    person: String,
    server: String,
    member: Loaded<Member>,
}

#[derive(Default)]
struct PermissionsViewer {
    host: Host,
    picker: Picker,
    started: bool,
    /// The open conversation: its id, name and server.
    room: Option<(String, String, String)>,
    serial: u64,
    view: Option<View>,
    /// Servers' roles and when they were read.
    cache: HashMap<String, (u64, Details)>,
    /// Server names and icons.
    servers: HashMap<String, (String, String)>,
    profiles: Vec<Profile>,
}

impl PermissionsViewer {
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        self.host.read_all();
        self.picker.load(&self.host);
        self.picker.refresh(&mut self.host);
        self.page();
    }

    fn call(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    /// A server's roles: from the last read when a minute has not passed.
    fn want_details(&mut self, server: &str) {
        let now = kit::now_ms();
        if let Some((at, details)) = self.cache.get(server)
            && now.saturating_sub(*at) < FRESH_MS
        {
            let details = details.clone();
            self.have_details(server, details);
            return;
        }
        self.call(method::SERVERS_DETAILS, json!({ "server": server }), &format!("d:{server}"));
    }

    fn have_details(&mut self, server: &str, details: Details) {
        if let Some(view) = self.view.as_mut()
            && view.server == server
        {
            view.details = Loaded::Done(details.clone());
        }
        let _ = details;
        self.draw();
        self.draw_profiles(server);
    }

    // ---- The window ----

    fn open(&mut self, target: Target, server: &str, pick: Option<String>) {
        self.serial += 1;
        let serial = self.serial;
        let server = bare(server).to_owned();
        let header = match &target {
            Target::Server => self.servers.get(&server).map(|(name, _)| name.clone()).unwrap_or_default(),
            _ => String::new(),
        };
        self.view = Some(View {
            serial,
            server: server.clone(),
            target: target.clone(),
            pick,
            find: String::new(),
            pfind: String::new(),
            header,
            details: Loaded::Waiting,
            member: Loaded::Waiting,
            access: Loaded::Waiting,
            here: Loaded::Waiting,
            here_name: String::new(),
            people: HashMap::new(),
        });
        self.draw_open();
        match &target {
            Target::Server => {
                if self.servers.is_empty() {
                    self.call(method::SERVERS_LIST, json!({}), "servers");
                }
            }
            Target::Channel(room) => {
                self.call(method::ROOMS_GET, json!({ "room": room }), &format!("r:{serial}"));
                self.call(method::ROOMS_OVERWRITES, json!({ "room": room }), &format!("a:{serial}"));
            }
            Target::User(person) => {
                self.call(method::PEOPLE_MEMBER, json!({ "server": server, "person": person }), &format!("m:{serial}"));
                if self.host.boolean("channel_effective")
                    && let Some((room, name, room_server)) = self.room.clone()
                    && same(&room_server, &server)
                {
                    if let Some(view) = self.view.as_mut() {
                        view.here_name = name;
                    }
                    self.call(method::ROOMS_OVERWRITES, json!({ "room": room }), &format!("h:{serial}"));
                }
            }
        }
        self.want_details(&server);
    }

    /// The window's entities, or what it is waiting for or couldn't read.
    fn entities(&self, view: &View) -> Result<Vec<Entity>, String> {
        let details = match &view.details {
            Loaded::Done(details) => details,
            Loaded::Failed(why) => return Err(format!("The server's roles couldn't be read: {why}")),
            Loaded::Waiting => return Err(String::new()),
        };
        Ok(match &view.target {
            Target::Server => server_entities(details, &view.server),
            Target::Channel(_) => match &view.access {
                Loaded::Done(access) => channel_entities(details, &view.server, bits(&access.permissions), &access.overwrites, &view.people),
                Loaded::Failed(why) => return Err(format!("The channel's overwrites couldn't be read: {why}")),
                Loaded::Waiting => return Err(String::new()),
            },
            Target::User(_) => {
                let Loaded::Done(member) = &view.member else {
                    return Err(view.member.failed().map(|why| format!("Their roles couldn't be read: {why}")).unwrap_or_default());
                };
                let here = view.here.done().map(|access| (view.here_name.as_str(), access.overwrites.as_slice()));
                user_entities(details, &view.server, member, here, self.host.string("permissions_sort_order") != "lowest")
            }
        })
    }

    fn title(&self, view: &View) -> String {
        let name = match &view.target {
            Target::User(_) => view.member.done().map(|member| member.name.clone()).unwrap_or_default(),
            _ => view.header.clone(),
        };
        if name.is_empty() { "Permissions".to_owned() } else { format!("{name} permissions") }
    }

    fn view_tree(&self, view: &View) -> Value {
        let mut rows = vec![ui::row([ui::title(&self.title(view))])];
        let subtitle = match &view.target {
            Target::Server => "What each role of the server allows. Pick one to see its permissions.",
            Target::Channel(_) => "What the channel's overwrites allow or deny each role and member, over what their roles give.",
            Target::User(_) => "What their roles let them do, and which role gives each permission.",
        };
        rows.push(ui::row([ui::muted(subtitle)]));
        if let (Target::User(_), Some(member), Some(details)) = (&view.target, view.member.done(), view.details.done())
            && name_clash(&details.roles, &view.server, member)
        {
            rows.push(ui::row([ui::muted("Roles matched by name; two roles share a name.")]));
        }
        let entities = match self.entities(view) {
            Ok(entities) => entities,
            Err(why) if why.is_empty() => {
                rows.push(ui::row([ui::spinner("Reading the roles")]));
                return ui::tree(rows);
            }
            Err(why) => {
                rows.push(ui::row([ui::empty_state("shield", "Couldn't read the permissions", &why)]));
                return ui::tree(rows);
            }
        };
        if entities.is_empty() {
            rows.push(ui::row([ui::empty_state("shield", "No permissions to display", "Nothing here allows or denies anything.")]));
            return ui::tree(rows);
        }
        let find = view.find.trim().to_lowercase();
        let shown: Vec<&Entity> = entities.iter().filter(|entity| find.is_empty() || entity.name.to_lowercase().contains(&find)).collect();
        let chosen = view
            .pick
            .as_ref()
            .and_then(|pick| shown.iter().find(|entity| same(&entity.id, pick)).copied())
            .or_else(|| shown.first().copied());
        if entities.len() > 8 || !find.is_empty() {
            rows.push(ui::row([ui::input("find", "Search roles and members", &view.find)]));
        }
        let Some(chosen) = chosen else {
            rows.push(ui::row([ui::empty_state("search", "Nothing matches", "Try another name.")]));
            return ui::tree(rows);
        };
        let names = labels(&shown);
        let picked = shown.iter().position(|entity| std::ptr::eq(*entity, chosen)).unwrap_or(0);
        let options: Vec<(String, String)> = shown.iter().zip(&names).take(OPTIONS).map(|(entity, name)| (name.clone(), entity.picture.clone())).collect();
        let mut value = names[picked].clone();
        if picked >= OPTIONS {
            value = options.first().map(|(name, _)| name.clone()).unwrap_or_default();
        }
        rows.push(ui::row([ui::fill(ui::picker_with_icons("pick", "Looking at", &options, &value))]));
        if shown.len() > OPTIONS {
            rows.push(ui::row([ui::muted(&format!("{} more: search to narrow the list.", shown.len() - OPTIONS))]));
        }
        // Who it is.
        let head = match chosen.kind {
            Kind::Role | Kind::Owner if chosen.colour.is_some() => ui::swatch(&hex(chosen.colour.unwrap_or(0)), &chosen.name),
            Kind::Role => ui::icon_text("shield", &chosen.name),
            Kind::Owner => ui::icon_text("crown", &chosen.name),
            Kind::Member => ui::text(&chosen.name),
            _ => ui::icon_text("shield", &chosen.name),
        };
        let mut head_row = vec![head, ui::at_end(ui::plain_badge(chosen.kind.word(), "muted"))];
        if matches!(chosen.kind, Kind::Role | Kind::Member) {
            head_row.push(ui::at_end(ui::small(ui::secondary("copy", "Copy ID"))));
        }
        rows.push(ui::row(head_row));
        rows.push(ui::row([ui::input("pfind", "Search permissions", &view.pfind), ui::switch("neutral", "Show neutral permissions", "", self.host.boolean("show_neutral"))]));
        let neutral = self.host.boolean("show_neutral");
        let mut lines = permission_rows(chosen, &view.pfind, neutral, true);
        let mut tree = ui::tree(rows.iter().cloned().chain(lines.iter().cloned()));
        if count(&tree) > MOST {
            lines = permission_rows(chosen, &view.pfind, neutral, false);
            tree = ui::tree(rows.iter().cloned().chain(lines.iter().cloned()));
        }
        if lines.is_empty() {
            rows.push(ui::row([ui::empty_state("search", "No permissions to display", if neutral { "No permission matches." } else { "Nothing is allowed or denied here. Show neutral permissions lists the rest." })]));
            return ui::tree(rows);
        }
        if count(&tree) > MOST {
            lines.truncate(lines.len().saturating_sub(count(&tree) - MOST).max(1));
            rows.extend(lines);
            rows.push(ui::row([ui::muted("More permissions match: search to narrow the list.")]));
            return ui::tree(rows);
        }
        tree
    }

    fn draw_open(&self) {
        if let Some(view) = &self.view {
            ui::dialog_about(&view.server, self.view_tree(view));
        }
    }

    fn draw(&self) {
        if let Some(view) = &self.view {
            ui::set_slot("dialog", self.view_tree(view));
        }
    }

    // ---- Profiles ----

    /// A profile opened: its section, once the server's roles and their
    /// membership are known.
    fn profile_opened(&mut self, opened: kit::ProfileOpen) {
        let Some(server) = opened.server.as_deref().map(|server| bare(server).to_owned()) else {
            ui::clear_slot_for("profile.section", &opened.person);
            return;
        };
        let covered = self.picker.scope.covers(&format!("discord:{server}:0"));
        if !self.host.boolean("popouts") || !covered || (self.host.string("popout_where") == "full" && !opened.large) {
            ui::clear_slot_for("profile.section", &opened.person);
            return;
        }
        self.profiles.retain(|profile| !same(&profile.person, &opened.person));
        self.profiles.push(Profile { person: opened.person.clone(), server: server.clone(), member: Loaded::Waiting });
        if self.profiles.len() > PROFILES {
            let gone = self.profiles.remove(0);
            ui::clear_slot_for("profile.section", &gone.person);
        }
        let tag = format!("pm:{}", opened.person);
        self.call(method::PEOPLE_MEMBER, json!({ "server": server, "person": opened.person }), &tag);
        self.want_details(&server);
    }

    fn profile_tree(&self, profile: &Profile) -> Option<Value> {
        let details = &self.cache.get(&profile.server)?.1;
        let member = profile.member.done()?;
        let roles = held(&details.roles, &profile.server, member);
        let owner = details.owner.as_deref().is_some_and(|owner| same(owner, &member.id));
        let highest = self.host.string("permissions_sort_order") != "lowest";
        let mut credit = roles.clone();
        if !highest {
            credit.reverse();
        }
        let key_only = self.host.string("popout_which") == "key";
        // Each permission with the first role in the sort order that has it.
        let mut chips: Vec<(i64, Value)> = Vec::new();
        for (_, list) in GROUPS {
            for (bit, title, _) in *list {
                if key_only && !KEY.contains(bit) {
                    continue;
                }
                let Some(role) = credit.iter().find(|role| role.permissions & (1u64 << bit) != 0) else { continue };
                let name = if same(&role.id, &profile.server) { "@everyone" } else { role.name.as_str() };
                let swatch = ui::tip(ui::swatch(&role.colour.map(hex).unwrap_or_default(), title), &format!("Granted by {name}"));
                chips.push((role.position, swatch));
            }
        }
        chips.sort_by_key(|(position, _)| std::cmp::Reverse(*position));
        let mut cells: Vec<Value> = Vec::new();
        if owner {
            cells.push(ui::tip(ui::with_icon(ui::badge("Server owner", "warning"), "crown"), "Owns the server, which gives every permission"));
        }
        cells.extend(chips.into_iter().map(|(_, chip)| chip));
        if cells.is_empty() {
            return None;
        }
        cells.truncate(MOST - 10);
        Some(ui::tree([ui::row([ui::caption("Permissions")]), ui::row(cells), ui::row([ui::small(ui::secondary("details", "Details"))])]))
    }

    fn draw_profile(&self, profile: &Profile) {
        match self.profile_tree(profile) {
            Some(tree) => ui::set_slot_for("profile.section", &profile.person, tree),
            None => ui::clear_slot_for("profile.section", &profile.person),
        }
    }

    fn draw_profiles(&self, server: &str) {
        for profile in self.profiles.iter().filter(|profile| profile.server == server) {
            self.draw_profile(profile);
        }
    }

    fn redraw_profiles(&self) {
        for profile in &self.profiles {
            self.draw_profile(profile);
        }
    }

    // ---- Answers ----

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if self.picker.answered(tag, &answer) {
            self.page();
            return;
        }
        if tag == "servers" {
            if let HostReturn::Ok(list) = &answer {
                for server in list.as_array().into_iter().flatten() {
                    if let Some(id) = server["id"].as_str() {
                        self.servers.insert(bare(id).to_owned(), (server["name"].as_str().unwrap_or_default().to_owned(), server["icon"].as_str().unwrap_or_default().to_owned()));
                    }
                }
                if let Some(view) = self.view.as_mut()
                    && view.target == Target::Server
                    && let Some((name, _)) = self.servers.get(&view.server)
                {
                    view.header = name.clone();
                }
                self.draw();
            }
            return;
        }
        if let Some(server) = tag.strip_prefix("d:") {
            match &answer {
                HostReturn::Ok(value) => {
                    let details = parse_details(value);
                    self.cache.insert(server.to_owned(), (kit::now_ms(), details.clone()));
                    self.have_details(server, details);
                }
                _ => {
                    if let Some(view) = self.view.as_mut()
                        && view.server == server
                    {
                        view.details = Loaded::Failed(why(&answer));
                    }
                    self.draw();
                }
            }
            return;
        }
        if let Some(person) = tag.strip_prefix("pm:") {
            let member = match &answer {
                HostReturn::Ok(value) => parse_member(value),
                _ => None,
            };
            match member {
                Some(member) => {
                    if let Some(profile) = self.profiles.iter_mut().find(|profile| profile.person == person) {
                        profile.member = Loaded::Done(member);
                    }
                    self.redraw_profiles();
                }
                None => {
                    // The member list hasn't got them: their profile names their roles.
                    let server = self.profiles.iter().find(|profile| profile.person == person).map(|profile| profile.server.clone());
                    if let Some(server) = server {
                        self.call(method::PEOPLE_PROFILE, json!({ "person": person, "server": server }), &format!("pp:{person}"));
                    }
                }
            }
            return;
        }
        if let Some(person) = tag.strip_prefix("pp:") {
            if let HostReturn::Ok(value) = &answer {
                let member = Member { id: person.to_owned(), name: value["name"].as_str().unwrap_or_default().to_owned(), avatar: String::new(), role_ids: Vec::new(), role_names: strings(&value["role_names"]) };
                if let Some(profile) = self.profiles.iter_mut().find(|profile| profile.person == person) {
                    profile.member = Loaded::Done(member);
                }
                self.redraw_profiles();
            }
            return;
        }
        let Some((kind, rest)) = tag.split_once(':') else { return };
        let (serial, id) = rest.split_once(':').map_or((rest, ""), |(serial, id)| (serial, id));
        if serial.parse::<u64>().ok() != self.view.as_ref().map(|view| view.serial) {
            return;
        }
        let server = self.view.as_ref().map(|view| view.server.clone()).unwrap_or_default();
        match kind {
            "m" => {
                let member = match &answer {
                    HostReturn::Ok(value) => parse_member(value),
                    _ => None,
                };
                match member {
                    Some(member) => {
                        if let Some(view) = self.view.as_mut() {
                            view.member = Loaded::Done(member);
                        }
                    }
                    None => {
                        let person = match self.view.as_ref().map(|view| view.target.clone()) {
                            Some(Target::User(person)) => person,
                            _ => return,
                        };
                        self.call(method::PEOPLE_PROFILE, json!({ "person": person, "server": server }), &format!("f:{serial}"));
                        return;
                    }
                }
            }
            "f" => {
                if let Some(view) = self.view.as_mut() {
                    view.member = match &answer {
                        HostReturn::Ok(value) => {
                            let person = match &view.target {
                                Target::User(person) => person.clone(),
                                _ => String::new(),
                            };
                            Loaded::Done(Member { id: person, name: value["name"].as_str().unwrap_or_default().to_owned(), avatar: String::new(), role_ids: Vec::new(), role_names: strings(&value["role_names"]) })
                        }
                        _ => Loaded::Failed("they are not in the member list Yapfast has".to_owned()),
                    };
                }
            }
            "r" => {
                if let HostReturn::Ok(room) = &answer
                    && let Some(view) = self.view.as_mut()
                {
                    view.header = format!("#{}", room["name"].as_str().unwrap_or_default());
                }
            }
            "a" => {
                let access = kit::server::overwrites_answer(&answer);
                let people: Vec<String> = access.iter().flat_map(|access| access.overwrites.iter().filter(|o| !o.is_role()).map(|o| o.id.clone())).collect();
                if let Some(access) = &access
                    && !has_overwrites(&access.overwrites, &server)
                {
                    // BetterDiscord: a channel with nothing overwritten says so instead of opening.
                    let name = self.view.as_ref().map(|view| view.header.clone()).unwrap_or_default();
                    self.view = None;
                    ui::clear_slot("dialog");
                    ui::toast_icon(&format!("{} has no permission overrides", if name.is_empty() { "The channel" } else { &name }), "shield");
                    return;
                }
                if let Some(view) = self.view.as_mut() {
                    view.access = match access {
                        Some(access) => Loaded::Done(access),
                        None => Loaded::Failed(why(&answer)),
                    };
                }
                let serial_number = serial.to_owned();
                for person in people {
                    self.call(method::PEOPLE_GET, json!({ "person": person }), &format!("w:{serial_number}:{}", bare(&person)));
                }
            }
            "h" => {
                if let Some(view) = self.view.as_mut() {
                    view.here = match kit::server::overwrites_answer(&answer) {
                        Some(access) => Loaded::Done(access),
                        None => Loaded::Failed(why(&answer)),
                    };
                }
            }
            "w" => {
                if let HostReturn::Ok(person) = &answer
                    && let Some(view) = self.view.as_mut()
                {
                    view.people.insert(id.to_owned(), (person["name"].as_str().unwrap_or_default().to_owned(), person["avatar"].as_str().unwrap_or_default().to_owned()));
                }
            }
            _ => return,
        }
        self.draw();
    }

    // ---- Menu rows ----

    fn menu(&mut self, action: &str, target: &str) {
        match action {
            "user" => {
                let Some((_, _, server)) = self.room.clone() else {
                    ui::toast_icon("Open a server's channel first", "shield");
                    return;
                };
                self.open(Target::User(bare(target).to_owned()), &server, None);
            }
            "channel" => {
                let Some((server, _)) = kit::text::room_parts(target) else { return };
                let server = server.to_owned();
                // BetterDiscord: a channel with nothing overwritten says so instead of opening.
                self.open(Target::Channel(target.to_owned()), &server, None);
            }
            "server" => self.open(Target::Server, bare(target), None),
            "role" => {
                let (server, role) = match target.rsplit_once(':') {
                    Some((server, role)) if !server.is_empty() => (bare(server).to_owned(), bare(role).to_owned()),
                    _ => match &self.room {
                        Some((_, _, server)) => (server.clone(), bare(target).to_owned()),
                        None => {
                            ui::toast_icon("Open a server's channel first", "shield");
                            return;
                        }
                    },
                };
                self.open(Target::Server, &server, Some(role));
            }
            _ => {}
        }
    }

    fn close(&mut self) {
        self.view = None;
    }

    // ---- The window's widgets ----

    fn dialog_input(&mut self, id: &str, value: &str) {
        let Some(view) = self.view.as_mut() else { return };
        match id {
            "find" => view.find = value.to_owned(),
            "pfind" => view.pfind = value.to_owned(),
            "neutral" => {
                let on = value == "true";
                self.host.set("show_neutral", on);
            }
            "pick" => {
                let picked = self.picked(value);
                if let Some(view) = self.view.as_mut() {
                    view.pick = picked;
                    view.pfind = String::new();
                }
            }
            "copy" => {
                let pick = self.view.as_ref().and_then(|view| view.pick.clone().or_else(|| self.first_id(view)));
                if let Some(pick) = pick {
                    let id = bare(&pick).to_owned();
                    match self.host.ask(method::CLIPBOARD_WRITE, json!({ "text": id }), "copy") {
                        Some(HostReturn::Ok(_)) => ui::toast_icon(&format!("Copied the ID {id}"), "copy"),
                        Some(answer) => ui::toast(&format!("Couldn't copy: {}", why(&answer))),
                        None => {}
                    }
                }
                return;
            }
            _ => return,
        }
        self.draw();
    }

    /// The first entity of the window, which shows when none was picked.
    fn first_id(&self, view: &View) -> Option<String> {
        let entities = self.entities(view).ok()?;
        let find = view.find.trim().to_lowercase();
        entities.iter().find(|entity| find.is_empty() || entity.name.to_lowercase().contains(&find)).map(|entity| entity.id.clone())
    }

    /// The entity a drop-down option names.
    fn picked(&self, option: &str) -> Option<String> {
        let view = self.view.as_ref()?;
        let entities = self.entities(view).ok()?;
        let find = view.find.trim().to_lowercase();
        let shown: Vec<&Entity> = entities.iter().filter(|entity| find.is_empty() || entity.name.to_lowercase().contains(&find)).collect();
        let names = labels(&shown);
        names.iter().position(|name| name == option).map(|at| shown[at].id.clone())
    }

    // ---- The settings page ----

    fn page(&self) {
        let mut rows = vec![ui::row([ui::muted("See what a member, a channel or a server's roles may do. View permissions is on their menus; a member's profile can list it too. It reads what Yapfast already holds of the server, once when you open it.")])];
        rows.extend(kit::form::sections(&SECTIONS));
        rows.push(ui::row([ui::caption("Servers")]));
        rows.extend(self.picker.rows("Where profiles show permissions. A server counts for all its channels."));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

/// The settings page's sections.
pub const SECTIONS: [(&str, &[&str]); 3] = [
    ("Where it shows", &["context_menus", "popouts", "popout_where", "popout_which"]),
    ("In the window", &["permissions_sort_order", "show_neutral"]),
    ("Members", &["channel_effective"]),
];

impl Plugin for PermissionsViewer {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.page();
            self.draw();
            self.redraw_profiles();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.start();
        if let Event::RoomSelected(_) = &event {
            self.room = event.room_view().and_then(|view| match (view.dm, view.server) {
                (false, Some(server)) => Some((view.id, view.name, bare(&server).to_owned())),
                _ => None,
            });
        }
        if let Some(opened) = kit::ProfileOpen::of(&event) {
            self.profile_opened(opened);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        match input {
            Input::Menu { action, target } => self.menu(&action, &target),
            Input::Widget { slot, id, value, subject } => match slot.as_str() {
                "dialog" => self.dialog_input(&id, &value),
                "profile.section" if id == "details" => {
                    if let Some(server) = self.profiles.iter().find(|profile| same(&profile.person, &subject)).map(|profile| profile.server.clone()) {
                        self.open(Target::User(bare(&subject).to_owned()), &server, None);
                    }
                }
                "settings.page" => {
                    if id == "#opened" {
                        self.picker.refresh(&mut self.host);
                        self.page();
                    } else if self.picker.input(&mut self.host, &id, &value) || self.picker.take_redraw() {
                        self.page();
                        self.redraw_profiles();
                    }
                }
                _ => {}
            },
            Input::Dismissed { slot } if slot == "dialog" => self.close(),
            _ => {}
        }
    }
}

yapfast_plugin!(PermissionsViewer);

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: &str, name: &str, position: i64, permissions: u64) -> Role {
        Role { id: id.to_owned(), name: name.to_owned(), position, permissions, ..Role::default() }
    }

    fn roles() -> Vec<Role> {
        vec![role("30", "Admins", 3, 1 << ADMINISTRATOR), role("20", "Mods", 2, (1 << 1) | (1 << 2)), role("10", "everyone", 0, (1 << 10) | (1 << 11))]
    }

    fn member(ids: &[&str]) -> Member {
        Member { id: "7".to_owned(), role_ids: ids.iter().map(|id| (*id).to_owned()).collect(), ..Member::default() }
    }

    fn overwrite(id: &str, kind: &str, allow: u64, deny: u64) -> Overwrite {
        Overwrite { id: id.to_owned(), kind: kind.to_owned(), allow: allow.to_string(), deny: deny.to_string() }
    }

    #[test]
    fn every_setting_is_in_a_section() {
        assert!(kit::form::missing(MANIFEST, &SECTIONS).is_empty());
    }

    #[test]
    fn the_manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn a_shared_role_name_is_flagged_only_when_matched_by_name() {
        let mut list = roles();
        list.push(role("9", "Mods", 1, 0));
        let by_name = Member { role_names: vec!["Mods".to_owned()], ..Member::default() };
        assert!(name_clash(&list, "1", &by_name));
        let by_id = Member { role_ids: vec!["9".to_owned()], role_names: vec!["Mods".to_owned()], ..Member::default() };
        assert!(!name_clash(&list, "1", &by_id));
    }

    #[test]
    fn a_members_roles_are_highest_first_and_everyone_last() {
        let all = roles();
        let names: Vec<&str> = held(&all, "10", &member(&["20", "30"])).iter().map(|role| role.name.as_str()).collect();
        assert_eq!(names, ["Admins", "Mods", "everyone"]);
        // By name when the member list had no ids.
        let by_name = Member { role_names: vec!["Mods".to_owned()], ..Member::default() };
        let names: Vec<&str> = held(&all, "10", &by_name).iter().map(|role| role.name.as_str()).collect();
        assert_eq!(names, ["Mods", "everyone"]);
    }

    #[test]
    fn the_effective_permissions_follow_discords_order() {
        let base = (1 << 10) | (1 << 11) | (1 << 2);
        // @everyone denies Send, a role allows it back, the member's own overwrite denies Ban.
        let overwrites = vec![overwrite("10", "role", 0, 1 << 11), overwrite("20", "role", 1 << 11, 0), overwrite("7", "member", 0, 1 << 2)];
        let ids = vec!["20".to_owned()];
        let bits = effective(base, "10", &ids, "7", &overwrites);
        assert!(bits & (1 << 11) != 0 && bits & (1 << 2) == 0 && bits & (1 << 10) != 0);
        // Administrator holds everything whatever is denied.
        assert_eq!(effective(1 << ADMINISTRATOR, "10", &ids, "7", &overwrites), u64::MAX);
    }

    #[test]
    fn a_members_permissions_name_the_role_that_gives_each() {
        let details = Details { roles: roles(), owner: None, mine: 0 };
        let all = user_entities(&details, "10", &member(&["20"]), None, true);
        let combined = &all[0];
        assert_eq!(combined.state(2), State::Allowed);
        assert_eq!(combined.granted_by(2), ["Mods"]);
        assert_eq!(combined.state(5), State::Denied);
        assert_eq!(combined.granted_by(10), ["@everyone"]);
        // Lowest first: @everyone is credited with what both give.
        let lowest = user_entities(&Details { roles: vec![role("20", "Mods", 2, 1 << 10), role("10", "everyone", 0, 1 << 10)], ..Details::default() }, "10", &member(&["20"]), None, false);
        assert_eq!(lowest[0].granted_by(10), ["@everyone", "Mods"]);
        let highest = user_entities(&Details { roles: vec![role("20", "Mods", 2, 1 << 10), role("10", "everyone", 0, 1 << 10)], ..Details::default() }, "10", &member(&["20"]), None, true);
        assert_eq!(highest[0].granted_by(10), ["Mods", "@everyone"]);
    }

    #[test]
    fn the_owner_holds_every_permission() {
        let details = Details { roles: roles(), owner: Some("7".to_owned()), mine: 0 };
        let all = user_entities(&details, "10", &member(&[]), Some(("general", &[overwrite("10", "role", 0, 1 << 11)])), true);
        assert!(all.iter().any(|entity| entity.kind == Kind::Owner));
        assert!(!all.iter().any(|entity| entity.kind == Kind::Here), "no overwrite applies to the owner");
        assert_eq!(all[0].state(5), State::Allowed);
        assert_eq!(all[0].granted_by(5), ["Server owner"]);
    }

    #[test]
    fn a_roles_entity_lists_only_what_it_gives() {
        let details = Details { roles: roles(), owner: None, mine: (1 << 10) as u64 };
        let all = server_entities(&details, "10");
        assert_eq!(all[0].kind, Kind::Mine);
        let mods = all.iter().find(|entity| entity.name == "Mods").unwrap();
        assert_eq!((mods.state(2), mods.state(10)), (State::Allowed, State::Neutral));
        assert_eq!(all.last().unwrap().name, "@everyone");
    }

    #[test]
    fn overwrites_allow_deny_or_leave_alone() {
        let details = Details { roles: roles(), ..Details::default() };
        let mut people = HashMap::new();
        people.insert("7".to_owned(), ("Dee".to_owned(), String::new()));
        let all = channel_entities(&details, "10", 0, &[overwrite("7", "member", 1 << 14, 0), overwrite("10", "role", 0, 1 << 11), overwrite("20", "role", 1 << 11, 0)], &people);
        let names: Vec<&str> = all.iter().map(|entity| entity.name.as_str()).collect();
        assert_eq!(names, ["You here", "Mods", "@everyone", "Dee"]);
        assert_eq!(all[2].state(11), State::Denied);
        assert_eq!(all[3].state(14), State::Allowed);
        assert_eq!(all[3].state(11), State::Neutral);
    }

    #[test]
    fn an_empty_everyone_overwrite_is_no_overwrite() {
        assert!(!has_overwrites(&[overwrite("10", "role", 0, 0)], "10"));
        assert!(has_overwrites(&[overwrite("10", "role", 0, 1)], "10"));
        assert!(has_overwrites(&[overwrite("7", "member", 0, 0)], "10"));
        assert!(!has_overwrites(&[], "10"));
    }

    #[test]
    fn two_entities_with_one_name_are_told_apart() {
        let (a, b, c) = (Entity::new("1", "Mods", Kind::Role), Entity::new("2", "Mods", Kind::Role), Entity::new("3", "Admins", Kind::Role));
        assert_eq!(labels(&[&a, &b, &c]), ["Mods (1)", "Mods (2)", "Admins"]);
    }

    #[test]
    fn a_full_list_fits_the_tree() {
        let mut everything = Entity::new("1", "Admins", Kind::Role);
        everything.allow = every_bit();
        everything.by = vec![Giver { name: "Admins".to_owned(), permissions: every_bit(), colour: None }];
        let rows = permission_rows(&everything, "", true, true);
        assert!(count(&Value::Array(rows)) + 20 < MOST, "every permission with its giver fits");
    }

    #[test]
    fn the_search_narrows_by_title() {
        let mut role = Entity::new("1", "Mods", Kind::Role);
        role.allow = every_bit();
        let rows = permission_rows(&role, "ban", false, false);
        assert_eq!(rows.len(), 2, "a caption and Ban Members");
    }

    #[test]
    fn colours_are_written_as_css() {
        assert_eq!(hex(0x2ecc71), "#2ecc71");
        assert_eq!(hex(0x0000ff), "#0000ff");
    }
}
