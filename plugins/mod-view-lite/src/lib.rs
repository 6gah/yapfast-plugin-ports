//! Mod View: a panel about one member of a server, for its moderators, beside
//! the channel, with the buttons to act on them.
//!
//! This is the owner's Yapfast pull request #345 ("open mod view on a server
//! member", `crates/yapfast-iced/src/mod_view.rs` and
//! `crates/yapfast-core/src/application/mod_view.rs`), which follows Discord's
//! own Mod View. Nothing of it is copied but the permission lists, Discord's
//! words and the layout. The panel is drawn in the host's `aside` slot (where a
//! thread or the member list shows); Kick, Ban and Time out ask first, in
//! Yapfast's own words for them, then call `discord.moderate`; the quick
//! timeouts, Remove timeout and a role's x or Add act at once, as the PR's do.
//! These are DESTRUCTIVE: they are the account's own actions in the server's
//! audit log. See `port.json` for what the host still lacks.
//!
//! A row, "Open in Mod View", is drawn on a person's menu (`menu.user`) only
//! while the open conversation is in a server where the account holds one of
//! the permissions Discord checks (a manifest row's `when.permission` names one
//! permission, not any of seven). The plugin keeps that decision up to date on
//! each `room_selected` (one `rooms.selected` and one `servers.list`, both
//! answered from what Yapfast already holds).

mod perms;


use std::collections::HashMap;

use kit::scope::Picker;
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::timers;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

// ---- Discord's permission bits the panel names ----

const KICK: u32 = 1;
const BAN: u32 = 2;
const ADMINISTRATOR: u32 = 3;
const MANAGE_SERVER: u32 = 5;
const MANAGE_NICKNAMES: u32 = 27;
const MANAGE_ROLES: u32 = 28;
const TIMEOUT: u32 = 40;

/// What lets an account open Mod View in Discord's client: Administrator,
/// Manage Server, Kick, Ban, Time Out Members, Manage Roles or Manage
/// Nicknames.
pub const OPENS: [u32; 7] = [ADMINISTRATOR, MANAGE_SERVER, KICK, BAN, TIMEOUT, MANAGE_ROLES, MANAGE_NICKNAMES];

/// The permissions Mod View lists as a moderator's, as Discord's client picks
/// them (the PR's `MOD_PERMISSIONS`): by bit.
pub const MOD_PERMISSIONS: [u32; 17] = [3, 1, 2, 5, 4, 28, 13, 30, 43, 33, 44, 40, 17, 53, 29, 34, 41];

/// The permissions Discord asks moderators to protect with two-factor
/// authentication, which Mod View marks "Elevated" and draws in red.
pub const ELEVATED: [u32; 11] = [1, 2, 3, 4, 5, 13, 28, 29, 30, 34, 41];

/// Discord's default role colour, for a role with none.
const GREY: u32 = 0x99aab5;

/// A Discord account made less than this long ago is "new" (default days).
const DAY_MS: u64 = 86_400_000;

/// The bare id inside a Yapfast id such as `discord:123`.
fn bare(id: &str) -> &str {
    kit::text::discord_id(id).unwrap_or_else(|| id.rsplit(':').next().unwrap_or(id))
}

/// Whether two ids (a server's, a role's, a person's) are the same one, in
/// whatever form each was written.
fn same(a: &str, b: &str) -> bool {
    a == b || bare(a) == bare(b)
}

/// Words for a markdown cell: the characters that would style them escaped.
pub fn plain(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    for c in words.chars() {
        if "\\`*_{}[]()#+-.!~<>|:@".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

// ---- Dates ----

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];

/// The calendar date of Unix milliseconds shifted by `offset_minutes`, as
/// `format` writes it (`dmy_long`, `mdy_long`, `dmy_short`, `iso`).
pub fn date(ms: u64, offset_minutes: i64, format: &str) -> String {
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
    let name = MONTHS[(month - 1) as usize];
    match format {
        "mdy_long" => format!("{name} {day}, {year}"),
        "dmy_short" => format!("{day} {} {year}", &name[..3]),
        "iso" => format!("{year}-{month:02}-{day:02}"),
        _ => format!("{day} {name} {year}"),
    }
}

/// When a Discord account was made, from its id, in Unix milliseconds.
pub fn created(id: &str) -> u64 {
    yapfast_pdk::discord::snowflake_ms(bare(id)).unwrap_or(0)
}

/// The time left of a timeout, as Discord counts it: `2h 3m 10s`.
pub fn left(seconds: u64) -> String {
    let parts = [(seconds / 86_400, "d"), (seconds / 3_600 % 24, "h"), (seconds / 60 % 60, "m"), (seconds % 60, "s")];
    let first = parts.iter().position(|(count, _)| *count > 0).unwrap_or(3);
    parts[first..].iter().map(|(count, unit)| format!("{count}{unit}")).collect::<Vec<_>>().join(" ")
}

/// How long ago, in the largest unit that fits: `3 days ago`.
pub fn ago(ms: u64) -> String {
    let seconds = ms / 1000;
    let (count, unit) = match seconds {
        0..=59 => return "just now".to_owned(),
        60..=3599 => (seconds / 60, "minute"),
        3600..=86_399 => (seconds / 3600, "hour"),
        _ => (seconds / 86_400, "day"),
    };
    format!("{count} {unit}{} ago", if count == 1 { "" } else { "s" })
}

// ---- Roles and permissions ----
/// A role of the server, as `servers.details` lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub colour: Option<u32>,
    pub position: i64,
    pub permissions: u64,
    /// An integration's or booster's role, which nobody gives or takes by hand.
    pub managed: bool,
}

/// What `servers.details` told: the roles, who owns the server and what the
/// account may do there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Server {
    pub roles: Vec<Role>,
    pub owner: Option<String>,
    /// The account's permissions there (every bit for the owner or an administrator).
    pub my_bits: u64,
}

/// The roles `servers.details` answered, highest first as it gives them.
pub fn parse_roles(details: &Value) -> Vec<Role> {
    details["roles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|role| {
            Some(Role {
                id: role["id"].as_str()?.to_owned(),
                name: role["name"].as_str().unwrap_or_default().to_owned(),
                colour: role["colour"].as_u64().map(|colour| colour as u32).filter(|colour| *colour != 0),
                position: role["position"].as_i64().unwrap_or(0),
                permissions: role["permissions"].as_str().and_then(|bits| bits.parse().ok()).unwrap_or(0),
                managed: role["managed"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

/// `servers.details`' answer as the panel reads it.
pub fn parse_server(details: &Value) -> Server {
    Server {
        roles: parse_roles(details),
        owner: details["owner"].as_str().filter(|owner| !owner.is_empty()).map(str::to_owned),
        my_bits: bits(details["permissions"].as_str().unwrap_or("0")),
    }
}

/// A permission field, Discord's bit field as a decimal string.
pub fn bits(text: &str) -> u64 {
    text.trim().parse().unwrap_or(0)
}

/// Whether a permission set may open Mod View.
pub fn may_open(permissions: u64) -> bool {
    OPENS.iter().any(|bit| permissions & (1u64 << bit) != 0)
}

/// The roles a member holds (by id; by name when the ids are not known),
/// without @everyone, highest first.
pub fn held<'a>(roles: &'a [Role], server: &str, ids: &[String], names: &[String]) -> Vec<&'a Role> {
    let mut found: Vec<&Role> = roles
        .iter()
        .filter(|role| !same(&role.id, server))
        .filter(|role| {
            if ids.is_empty() {
                names.iter().any(|name| *name == role.name)
            } else {
                ids.iter().any(|id| same(id, &role.id))
            }
        })
        .collect();
    found.sort_by_key(|role| std::cmp::Reverse(role.position));
    found
}

/// A permission a member holds, and the roles that give it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Granted {
    pub bit: u32,
    /// Highest role first, @everyone last.
    pub roles: Vec<String>,
    /// They own the server, which gives every permission.
    pub owner: bool,
}

/// The permissions the roles hold together, @everyone's included.
pub fn base_bits(roles: &[Role], server: &str, held: &[&Role]) -> u64 {
    let everyone = roles.iter().find(|role| same(&role.id, server)).map_or(0, |role| role.permissions);
    held.iter().fold(everyone, |base, role| base | role.permissions)
}

/// Every permission a member holding `held` has in `server`, in the order of
/// a role's Permissions tab, each with the roles that give it. Administrator
/// gives every permission, and so does owning the server (`owner`).
pub fn granted(roles: &[Role], server: &str, held: &[&Role], owner: bool) -> Vec<Granted> {
    let everyone = roles.iter().find(|role| same(&role.id, server));
    let mut chain: Vec<(&str, u64)> = held.iter().map(|role| (role.name.as_str(), role.permissions)).collect();
    chain.push(("@everyone", everyone.map_or(0, |role| role.permissions)));
    let base = chain.iter().fold(0, |base, (_, bits)| base | bits);
    let all = owner || base & (1u64 << ADMINISTRATOR) != 0;
    perms::GROUPS
        .iter()
        .flat_map(|(_, list)| list.iter())
        .filter(|(bit, _, _)| all || base & (1u64 << bit) != 0)
        .map(|(bit, _, _)| Granted {
            bit: *bit,
            roles: chain
                .iter()
                .filter(|(_, bits)| bits & (1u64 << ADMINISTRATOR) != 0 || bits & (1u64 << bit) != 0)
                .map(|(name, _)| (*name).to_owned())
                .collect(),
            owner,
        })
        .collect()
}

/// A permission's group, title and description, by its bit.
pub fn info(bit: u32) -> Option<(&'static str, &'static str, &'static str)> {
    perms::GROUPS.iter().find_map(|(group, list)| list.iter().find(|(b, _, _)| *b == bit).map(|(_, title, text)| (*group, *title, *text)))
}

// ---- Who may do what to whom ----

/// The highest role position among the roles with these ids (0 for none).
pub fn top(roles: &[Role], server: &str, ids: &[String], names: &[String]) -> i64 {
    held(roles, server, ids, names).first().map_or(0, |role| role.position)
}

/// Whether the account outranks the member, as Discord decides who may
/// moderate whom: the owner can't be moderated, the owner can moderate anyone,
/// else the account's highest role must be above theirs. `None` when the
/// account's own roles aren't known (Discord then decides when asked).
pub fn outranks(server: &Server, me: Option<&str>, my_top: Option<i64>, their_top: i64, person: &str) -> Option<bool> {
    let owner = server.owner.as_deref();
    if owner.is_some_and(|owner| same(owner, person)) {
        return Some(false);
    }
    if owner.zip(me).is_some_and(|(owner, me)| same(owner, me)) {
        return Some(true);
    }
    Some(my_top? > their_top)
}

/// What the account may do to the member.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Can {
    pub timeout: bool,
    pub kick: bool,
    pub ban: bool,
    pub roles: bool,
}

/// What the account's permissions and rank let it do to a member who isn't
/// itself. `ranks`: [`outranks`]; `target_admin`: they hold Administrator.
pub fn abilities(my_bits: u64, is_me: bool, ranks: Option<bool>, target_admin: bool) -> Can {
    let has = |bit: u32| my_bits & (1u64 << bit) != 0 || my_bits & (1u64 << ADMINISTRATOR) != 0;
    let may = |bit: u32| !is_me && has(bit) && ranks != Some(false);
    Can { timeout: may(TIMEOUT) && !target_admin, kick: may(KICK), ban: may(BAN), roles: !is_me && has(MANAGE_ROLES) && ranks != Some(false) }
}

/// Whether the account may give or take this role: Manage Roles, a role of
/// its own below the account's highest (the owner's is every one), nobody's
/// by hand when it is managed.
pub fn may_grant(role: &Role, server: &Server, me: Option<&str>, my_top: Option<i64>) -> bool {
    let has = server.my_bits & (1u64 << MANAGE_ROLES) != 0 || server.my_bits & (1u64 << ADMINISTRATOR) != 0;
    if !has || role.managed {
        return false;
    }
    if server.owner.as_deref().zip(me).is_some_and(|(owner, me)| same(owner, me)) {
        return true;
    }
    my_top.is_some_and(|top| role.position < top)
}

// ---- A channel's overwrites ----

/// What a member may do in a channel, as Discord works it out: Administrator
/// holds everything; else @everyone's overwrite, then their roles' together,
/// then their own. `ids` are their role ids, `server` the @everyone role's id.
pub fn effective(base: u64, server: &str, ids: &[String], person: &str, overwrites: &[kit::server::Overwrite]) -> u64 {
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

/// The permissions the channel changes for them: those it gives that their
/// roles don't, and those it takes away (by bit, with whether it allows).
pub fn channel_changes(base: u64, effective: u64) -> Vec<(u32, bool)> {
    perms::GROUPS
        .iter()
        .flat_map(|(_, list)| list.iter())
        .filter_map(|(bit, _, _)| {
            let (had, has) = (base & (1u64 << bit) != 0, effective & (1u64 << bit) != 0);
            (had != has).then_some((*bit, has))
        })
        .collect()
}

// ---- The confirmations, as Yapfast's own member menu words them ----

/// Timeouts the buttons and the dialog offer, in seconds (Discord's).
pub const TIMES: [u32; 6] = [60, 300, 600, 3600, 86_400, 604_800];

/// The quick timeouts' words.
pub const QUICK: [&str; 6] = ["60s", "5m", "10m", "1h", "1d", "1w"];

/// How far back a ban deletes their messages, in seconds (Discord's).
pub const BAN_HISTORY: [u32; 7] = [0, 3600, 6 * 3600, 12 * 3600, 24 * 3600, 3 * 86_400, 7 * 86_400];

/// A timeout's length in words: "60 seconds", "1 hour", "1 week".
pub fn span(seconds: u32) -> String {
    let (count, unit) = match seconds {
        s if s % (7 * 86_400) == 0 => (s / (7 * 86_400), "week"),
        s if s % 86_400 == 0 => (s / 86_400, "day"),
        s if s % 3600 == 0 => (s / 3600, "hour"),
        s if s % 60 == 0 && s > 60 => (s / 60, "minute"),
        s => (s, "second"),
    };
    format!("{count} {unit}{}", if count == 1 { "" } else { "s" })
}

/// A ban's message history in words, as Discord's client has it.
pub fn history(seconds: u32) -> String {
    match seconds / 3600 {
        0 => "Don't delete any".to_owned(),
        1 => "The last hour".to_owned(),
        hours if hours <= 24 => format!("The last {hours} hours"),
        hours => format!("The last {} days", hours / 24),
    }
}

/// What a member's dialog asks, with its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Timeout,
    Kick,
    Ban,
}

/// A dialog's words: title, text, heading over its choices, confirm button.
pub fn prompt(ask: Ask, name: &str) -> (String, String, &'static str, &'static str) {
    let who = plain(name);
    match ask {
        Ask::Timeout => (
            format!("Time out {name}"),
            format!("Until it ends, {who} can read the server but can't send messages, react, or join voice. The reason goes in the server's audit log."),
            "DURATION",
            "Time out",
        ),
        Ask::Kick => (
            format!("Kick {name}?"),
            format!("{who} can join again with a new invite. The reason goes in the server's audit log."),
            "",
            "Kick",
        ),
        Ask::Ban => (
            format!("Ban {name}?"),
            format!("{who} can't join again until unbanned. The reason goes in the server's audit log."),
            "DELETE THEIR MESSAGES FROM",
            "Ban",
        ),
    }
}

// ---- What the panel holds ----

/// A count asked of Discord's search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Count {
    Waiting,
    Total(u64),
    Indexing,
    Failed(String),
}

/// Pictures and videos together, the way Discord's media tab counts them.
pub fn media(images: &Count, videos: &Count) -> Count {
    match (images, videos) {
        (Count::Total(a), Count::Total(b)) => Count::Total(a + b),
        (Count::Failed(why), _) | (_, Count::Failed(why)) => Count::Failed(why.clone()),
        (Count::Indexing, _) | (_, Count::Indexing) => Count::Indexing,
        _ => Count::Waiting,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct MemberInfo {
    name: String,
    avatar: Option<String>,
    role_ids: Vec<String>,
    timed_out_until: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ProfileInfo {
    name: String,
    username: String,
    created_ms: u64,
    joined_ms: Option<u64>,
    role_names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Loaded<T> {
    Waiting,
    Done(T),
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    Info,
    Permissions,
}

/// The queries of the activity counts, in the order they are asked.
const SEARCHES: [&str; 4] = ["", " has:link", " has:image", " has:video"];

/// The open conversation: its id, server and name.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Room {
    id: String,
    server: String,
    name: String,
}

struct View {
    serial: u64,
    server: String,
    person: String,
    member: Loaded<MemberInfo>,
    profile: Loaded<ProfileInfo>,
    details: Loaded<Server>,
    counts: [Count; 4],
    /// Links and Media were asked for (the Count button was pressed).
    counted: bool,
    /// The searches still to ask, by index in [`SEARCHES`]; one at a time.
    queue: Vec<usize>,
    asking: Option<usize>,
    panel: Panel,
    /// The account's own role ids and names there, to tell who outranks whom.
    my_role_ids: Vec<String>,
    my_role_names: Vec<String>,
    my_roles_known: bool,
    /// What this panel changed itself, shown at once: a timeout's end (inner
    /// `None` is "ended"), and roles given or taken by id.
    timeout: Option<Option<u64>>,
    given: Vec<String>,
    taken: Vec<String>,
    /// The channel's overwrites, read when All Granted Permissions opens.
    access: Option<Loaded<Vec<kit::server::Overwrite>>>,
    access_room: Option<Room>,
}

/// A confirmation open over the panel.
struct Dialog {
    ask: Ask,
    reason: String,
    choice: String,
}

/// A moderation asked and not yet answered, by tag.
struct Pending {
    done: String,
    person: String,
    close: bool,
    until: Option<Option<u64>>,
    role: Option<(String, bool)>,
}

#[derive(Default)]
struct ModViewLite {
    host: Host,
    picker: Picker,
    started: bool,
    offset_minutes: i64,
    /// The account's own id.
    me: Option<String>,
    /// The open conversation, as `room_selected` said: its id, server and name (none in a DM).
    room: Option<Room>,
    /// The account's permissions in a server, by server id, as read.
    account: HashMap<String, u64>,
    /// Whether the person-menu row is drawn now.
    row_shown: bool,
    view: Option<View>,
    dialog: Option<Dialog>,
    pending: HashMap<u64, Pending>,
    serial: u64,
    ticking: bool,
}

impl ModViewLite {
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        self.host.read_all();
        self.picker.load(&self.host);
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
        self.picker.refresh(&mut self.host);
        self.page();
        self.check_row();
    }

    /// Asks, and handles an answer that came at once.
    fn call(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    // -- The menu row --

    /// Works out whether the open conversation's server shows the row.
    fn check_row(&mut self) {
        if !self.host.boolean("menu_row") {
            self.set_row(false);
            return;
        }
        if self.room.is_some() {
            // Read again each time: a role may have been given or taken.
            self.call(method::SERVERS_LIST, json!({}), "perms");
        } else {
            self.set_row(false);
        }
    }

    fn set_row(&mut self, shown: bool) {
        if shown {
            ui::set_slot("menu.user", ui::tree([ui::row([ui::menu_button("open", "Open in Mod View", "shield")])]));
        } else if self.row_shown {
            ui::clear_slot("menu.user");
        }
        self.row_shown = shown;
    }

    /// The row's decision for the server `room` is in, from the account's
    /// permissions there.
    fn decide(&mut self) {
        let Some(room) = self.room.clone() else {
            self.set_row(false);
            return;
        };
        let permissions = self.account.get(bare(&room.server)).copied();
        let allowed = self.picker.scope.covers(&room.id);
        let may = !self.host.boolean("only_mods") || permissions.is_some_and(may_open);
        self.set_row(allowed && may);
    }

    // -- Opening the panel --

    fn open(&mut self, person: &str) {
        self.serial += 1;
        self.view = None;
        self.dialog = None;
        ui::clear_slot("dialog");
        self.begin(self.serial, person);
    }

    /// The conversation is known: opens the panel on `person` in its server.
    fn begin(&mut self, serial: u64, person: &str) {
        let Some(room) = self.room.clone() else {
            ui::toast_icon("Open a channel of a server first", "shield");
            return;
        };
        let server = room.server.clone();
        if self.host.boolean("only_mods") && self.account.get(bare(&server)).is_some_and(|bits| !may_open(*bits)) {
            ui::toast_icon("Mod View needs a moderation permission in this server", "shield");
            return;
        }
        self.view = Some(View {
            serial,
            server: server.clone(),
            person: person.to_owned(),
            member: Loaded::Waiting,
            profile: Loaded::Waiting,
            details: Loaded::Waiting,
            counts: [Count::Waiting, Count::Waiting, Count::Waiting, Count::Waiting],
            counted: false,
            queue: Vec::new(),
            asking: None,
            panel: Panel::Info,
            my_role_ids: Vec::new(),
            my_role_names: Vec::new(),
            my_roles_known: false,
            timeout: None,
            given: Vec::new(),
            taken: Vec::new(),
            access: None,
            access_room: None,
        });
        self.draw();
        self.call(method::PEOPLE_MEMBER, json!({ "server": server, "person": person }), &format!("member:{serial}"));
        self.call(method::PEOPLE_PROFILE, json!({ "person": person, "server": server }), &format!("profile:{serial}"));
        self.call(method::SERVERS_DETAILS, json!({ "server": server }), &format!("details:{serial}"));
        if self.me.is_none() {
            self.call(method::ACCOUNT_ME, json!({}), "me");
        }
        if let Some(me) = self.me.clone() {
            self.call(method::PEOPLE_MEMBER, json!({ "server": server, "person": me }), &format!("mine:{serial}"));
        }
        if self.host.boolean("activity") {
            if let Some(view) = self.view.as_mut() {
                // Only Messages on open; Links and Media wait for the Count button.
                view.queue = vec![0];
            }
            self.next_search();
        }
    }

    /// Asks the next count of the panel, when none is out.
    fn next_search(&mut self) {
        loop {
            let Some(view) = self.view.as_mut() else { return };
            if view.asking.is_some() {
                return;
            }
            let Some(index) = view.queue.pop() else { return };
            view.asking = Some(index);
            let (serial, place, who) = (view.serial, bare(&view.server).to_owned(), bare(&view.person).to_owned());
            let tag = format!("search:{serial}:{index}");
            let payload = json!({ "place": place, "query": format!("from:{who}{}", SEARCHES[index]), "offset": 0 });
            match self.host.ask(method::MESSAGES_SEARCH, payload, &tag) {
                Some(answer) => self.reply(&tag, answer),
                None => return,
            }
        }
    }

    fn refresh(&mut self) {
        let Some(view) = &self.view else { return };
        let person = view.person.clone();
        self.open(&person);
    }

    // -- Answers --

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let words = |answer: &HostReturn| match answer {
            HostReturn::Unsupported => "This Yapfast can't do that yet.".to_owned(),
            HostReturn::Error { message } => message.clone(),
            HostReturn::Denied { reason } => reason.clone(),
            other => format!("{other:?}"),
        };
        if tag == "locale" {
            if let HostReturn::Ok(locale) = &answer {
                self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
            }
            return;
        }
        if tag == "me" {
            if let HostReturn::Ok(me) = &answer {
                self.me = me["id"].as_str().filter(|id| !id.is_empty()).map(str::to_owned);
                if let (Some(me), Some(view)) = (self.me.clone(), self.view.as_ref()) {
                    let (server, serial) = (view.server.clone(), view.serial);
                    self.call(method::PEOPLE_MEMBER, json!({ "server": server, "person": me }), &format!("mine:{serial}"));
                }
            }
            return;
        }
        if tag == "perms" {
            if let HostReturn::Ok(Value::Array(servers)) = &answer {
                for server in servers {
                    if let Some(id) = server["id"].as_str() {
                        self.account.insert(bare(id).to_owned(), bits(server["permissions"].as_str().unwrap_or("0")));
                    }
                }
            }
            self.decide();
            return;
        }
        if tag == kit::scope::SERVERS_TAG {
            if self.picker.servers_answered(&answer) {
                self.page();
            }
            return;
        }
        if let Some(rest) = tag.strip_prefix("mod:") {
            if let Ok(number) = rest.parse::<u64>() {
                self.moderated(number, &answer);
            }
            return;
        }
        let Some((kind, rest)) = tag.split_once(':') else { return };
        let (serial, extra) = match rest.split_once(':') {
            Some((serial, extra)) => (serial, Some(extra)),
            None => (rest, None),
        };
        let Ok(serial) = serial.parse::<u64>() else { return };
        let Some(view) = self.view.as_mut().filter(|view| view.serial == serial) else { return };
        match kind {
            "member" => {
                view.member = match &answer {
                    HostReturn::Ok(member) if member.is_object() => Loaded::Done(MemberInfo {
                        name: member["display_name"].as_str().or(member["name"].as_str()).unwrap_or_default().to_owned(),
                        avatar: member["avatar"].as_str().filter(|avatar| !avatar.is_empty()).map(str::to_owned),
                        role_ids: member["roles"].as_array().into_iter().flatten().filter_map(|role| role.as_str().map(str::to_owned)).collect(),
                        timed_out_until: member["timed_out_until"].as_u64(),
                    }),
                    HostReturn::Ok(_) => Loaded::Failed("They are not in the member list Yapfast holds.".to_owned()),
                    other => Loaded::Failed(words(other)),
                };
            }
            "mine" => {
                // The account's own roles; its profile names them when it isn't in the member list.
                match &answer {
                    HostReturn::Ok(member) if member.is_object() => {
                        view.my_role_ids = member["roles"].as_array().into_iter().flatten().filter_map(|role| role.as_str().map(str::to_owned)).collect();
                        view.my_roles_known = true;
                    }
                    _ => {
                        if let Some(me) = self.me.clone() {
                            let server = view.server.clone();
                            self.call(method::PEOPLE_PROFILE, json!({ "person": me, "server": server }), &format!("myprofile:{serial}"));
                        }
                        return;
                    }
                }
            }
            "myprofile" => {
                if let HostReturn::Ok(profile) = &answer {
                    view.my_role_names = profile["role_names"].as_array().into_iter().flatten().filter_map(|role| role.as_str().map(str::to_owned)).collect();
                    view.my_roles_known = true;
                }
            }
            "profile" => {
                view.profile = match &answer {
                    HostReturn::Ok(profile) => Loaded::Done(ProfileInfo {
                        name: profile["name"].as_str().unwrap_or_default().to_owned(),
                        username: profile["username"].as_str().unwrap_or_default().to_owned(),
                        created_ms: profile["created_ms"].as_u64().unwrap_or(0),
                        joined_ms: profile["joined_ms"].as_u64().filter(|joined| *joined != 0),
                        role_names: profile["role_names"].as_array().into_iter().flatten().filter_map(|role| role.as_str().map(str::to_owned)).collect(),
                    }),
                    other => Loaded::Failed(words(other)),
                };
            }
            "details" => {
                view.details = match &answer {
                    HostReturn::Ok(details) => Loaded::Done(parse_server(details)),
                    other => Loaded::Failed(words(other)),
                };
            }
            "access" => {
                view.access = Some(match kit::server::overwrites_answer(&answer) {
                    Some(access) => Loaded::Done(access.overwrites),
                    None => Loaded::Failed(words(&answer)),
                });
            }
            "search" => {
                let Some(index) = extra.and_then(|index| index.parse::<usize>().ok()).filter(|index| *index < SEARCHES.len()) else { return };
                if view.asking == Some(index) {
                    view.asking = None;
                }
                view.counts[index] = match &answer {
                    HostReturn::Ok(page) if page["indexing"].as_bool().unwrap_or(false) && page["total"].as_u64().unwrap_or(0) == 0 => Count::Indexing,
                    HostReturn::Ok(page) => Count::Total(page["total"].as_u64().unwrap_or(0)),
                    other => Count::Failed(words(other)),
                };
            }
            _ => return,
        }
        self.sync_timer();
        self.draw();
        if kind == "search" {
            self.next_search();
        }
    }

    // -- Moderating --

    /// Asks Discord to moderate the member; `done` is what a success says.
    fn moderate(&mut self, request: kit::Request, pending: Pending) {
        self.serial += 1;
        let number = self.serial;
        self.pending.insert(number, pending);
        if let Some(answer) = request.ask(&mut self.host, &format!("mod:{number}")) {
            self.moderated(number, &answer);
        }
    }

    /// Discord answered a moderation: its own sentence when it refused.
    fn moderated(&mut self, number: u64, answer: &HostReturn) {
        let Some(pending) = self.pending.remove(&number) else { return };
        if let Some(why) = kit::request::refusal(answer) {
            let why = if why.trim().is_empty() { "Discord refused.".to_owned() } else { why };
            ui::toast_icon(&why, "shield");
            return;
        }
        ui::toast_icon(&pending.done, "check");
        if pending.close {
            // Only their own panel closes: the moderator may have opened someone else meanwhile.
            if self.view.as_ref().is_some_and(|view| same(&view.person, &pending.person)) {
                self.close();
                ui::clear_slot("aside");
            }
            return;
        }
        if let Some(view) = self.view.as_mut() {
            if let Some(until) = pending.until {
                view.timeout = Some(until);
            }
            if let Some((role, add)) = pending.role {
                view.given.retain(|id| *id != role);
                view.taken.retain(|id| *id != role);
                if add { view.given.push(role) } else { view.taken.push(role) }
            }
        }
        self.sync_timer();
        self.draw();
    }

    /// The confirmed dialog: the call it makes.
    fn confirm(&mut self) {
        let Some(dialog) = self.dialog.take() else { return };
        ui::clear_slot("dialog");
        let Some(view) = &self.view else { return };
        let (server, person) = (view.server.clone(), view.person.clone());
        let name = self.who_name();
        match dialog.ask {
            Ask::Kick => {
                let request = kit::moderate::kick(&server, &person).reason(&dialog.reason).request();
                self.moderate(request, Pending { person: person.clone(), done: format!("Kicked {name}"), close: true, until: None, role: None });
            }
            Ask::Ban => {
                let at = history_index(&dialog.choice);
                let request = kit::moderate::ban(&server, &person).delete_seconds(BAN_HISTORY[at]).reason(&dialog.reason).request();
                self.moderate(request, Pending { person: person.clone(), done: format!("Banned {name}"), close: true, until: None, role: None });
            }
            Ask::Timeout => {
                let seconds = TIMES[time_index(&dialog.choice)];
                self.timeout(seconds, &dialog.reason);
            }
        }
    }

    /// Times them out for `seconds` (Discord counts minutes).
    fn timeout(&mut self, seconds: u32, reason: &str) {
        let Some(view) = &self.view else { return };
        let (server, person) = (view.server.clone(), view.person.clone());
        let name = self.who_name();
        let request = kit::moderate::timeout(&server, &person, seconds.div_ceil(60)).reason(reason).request();
        let until = kit::now_ms() + u64::from(seconds) * 1000;
        self.moderate(request, Pending { person: person.clone(), done: format!("Timed out {name} for {}", span(seconds)), close: false, until: Some(Some(until)), role: None });
    }

    fn end_timeout(&mut self) {
        let Some(view) = &self.view else { return };
        let (server, person) = (view.server.clone(), view.person.clone());
        let name = self.who_name();
        let request = kit::moderate::end_timeout(&server, &person).request();
        self.moderate(request, Pending { person: person.clone(), done: format!("Removed {name}'s timeout"), close: false, until: Some(None), role: None });
    }

    fn role(&mut self, role: &str, add: bool) {
        let Some(view) = &self.view else { return };
        let (server, person) = (view.server.clone(), view.person.clone());
        let name = self.who_name();
        let words = match &view.details {
            Loaded::Done(details) => details.roles.iter().find(|r| same(&r.id, role)).map(|r| r.name.clone()).unwrap_or_else(|| "the role".to_owned()),
            _ => "the role".to_owned(),
        };
        let request = kit::moderate::role(&server, &person, role, add).request();
        let done = if add { format!("Gave {name} {words}") } else { format!("Took {words} from {name}") };
        self.moderate(request, Pending { person: person.clone(), done, close: false, until: None, role: Some((role.to_owned(), add)) });
    }

    fn who_name(&self) -> String {
        match &self.view {
            Some(view) => self.who(view).0,
            None => String::new(),
        }
    }

    // -- The timeout's countdown --

    /// The member's timeout end, while it is still ahead.
    fn timed_out(&self, now: u64) -> Option<u64> {
        let view = self.view.as_ref()?;
        if let Some(until) = view.timeout {
            return until.filter(|until| *until > now);
        }
        match &view.member {
            Loaded::Done(member) => member.timed_out_until.filter(|until| *until > now),
            _ => None,
        }
    }

    /// Starts or stops the one-second timer: only while the panel is open on
    /// a timed-out member and the person chose to count down.
    fn sync_timer(&mut self) {
        let wants = self.host.boolean("timeout") && self.host.boolean("live_timeout") && self.timed_out(kit::now_ms()).is_some();
        if wants && !self.ticking {
            let _ = timers::every(1000, "tick");
            self.ticking = true;
        } else if !wants && self.ticking {
            let _ = timers::cancel("tick");
            self.ticking = false;
        }
    }

    fn close(&mut self) {
        self.view = None;
        self.dialog = None;
        ui::clear_slot("dialog");
        self.sync_timer();
    }

    // -- Drawing --

    fn draw(&self) {
        let Some(view) = &self.view else { return };
        let tree = match view.panel {
            Panel::Info => self.info(view),
            Panel::Permissions => self.permissions(view),
        };
        ui::set_slot(kit::beside::ASIDE, tree);
    }

    /// Who the member is: the name Yapfast shows, their username, their avatar.
    fn who(&self, view: &View) -> (String, String, Option<String>) {
        let (mut name, mut avatar) = (String::new(), None);
        if let Loaded::Done(member) = &view.member {
            name = member.name.clone();
            avatar = member.avatar.clone();
        }
        let (mut username, mut profile_name) = (String::new(), String::new());
        if let Loaded::Done(profile) = &view.profile {
            username = profile.username.clone();
            profile_name = profile.name.clone();
        }
        if name.is_empty() {
            name = if profile_name.is_empty() { bare(&view.person).to_owned() } else { profile_name };
        }
        (name, username, avatar)
    }

    /// Their role ids and names, from the member list and the profile, with
    /// what this panel gave or took since.
    fn their_roles(&self, view: &View) -> (Vec<String>, Vec<String>) {
        let mut ids = match &view.member {
            Loaded::Done(member) => member.role_ids.clone(),
            _ => Vec::new(),
        };
        let names = match &view.profile {
            Loaded::Done(profile) => profile.role_names.clone(),
            _ => Vec::new(),
        };
        if !view.given.is_empty() || !view.taken.is_empty() {
            if ids.is_empty() {
                // By names only: the ids are in the server's roles.
                if let Loaded::Done(details) = &view.details {
                    ids = held(&details.roles, &view.server, &[], &names).iter().map(|role| role.id.clone()).collect();
                }
            }
            ids.retain(|id| !view.taken.iter().any(|taken| same(taken, id)));
            for role in &view.given {
                if !ids.iter().any(|id| same(id, role)) {
                    ids.push(role.clone());
                }
            }
        }
        (ids, names)
    }

    /// Their roles, highest first, from the server's roles.
    fn held_roles<'a>(&self, view: &View, roles: &'a [Role]) -> Vec<&'a Role> {
        let (ids, names) = self.their_roles(view);
        held(roles, &view.server, &ids, &names)
    }

    /// What the account may do to them, from the server's roles and owner.
    fn can(&self, view: &View) -> (Can, Option<i64>) {
        let Loaded::Done(server) = &view.details else { return (Can::default(), None) };
        let held = self.held_roles(view, &server.roles);
        let is_me = self.me.as_deref().is_some_and(|me| same(me, &view.person));
        let their_top = held.first().map_or(0, |role| role.position);
        let my_top = self.my_top(view, server);
        let ranks = outranks(server, self.me.as_deref(), my_top, their_top, &view.person);
        let admin = held.iter().any(|role| role.permissions & (1u64 << ADMINISTRATOR) != 0);
        (abilities(server.my_bits, is_me, ranks, admin), my_top)
    }

    /// The account's highest role position, when its roles are known.
    fn my_top(&self, view: &View, server: &Server) -> Option<i64> {
        if !view.my_roles_known {
            return None;
        }
        Some(top(&server.roles, &view.server, &view.my_role_ids, &view.my_role_names))
    }

    fn info(&self, view: &View) -> Value {
        let now = kit::now_ms();
        let format = self.host.string("date_format");
        let (name, username, avatar) = self.who(view);
        let created_ms = match &view.profile {
            Loaded::Done(profile) if profile.created_ms != 0 => profile.created_ms,
            _ => created(&view.person),
        };
        let (can, my_top) = self.can(view);
        let acting = self.host.boolean("actions");
        let mut rows = vec![ui::row([ui::title("Mod View")])];

        // The member: avatar, name, username.
        let mut face = ui::image(avatar.as_deref().unwrap_or(""), &name);
        face["round"] = json!(true);
        face["width"] = json!(80);
        face["height"] = json!(80);
        let centre = |cells: Vec<Value>| {
            let mut row = ui::row(cells);
            row["center"] = json!(true);
            row
        };
        rows.push(centre(vec![face]));
        rows.push(centre(vec![ui::title(&name)]));
        if !username.is_empty() {
            rows.push(centre(vec![ui::muted(&plain(&username))]));
        }
        // What may be done to them, as Discord's row of buttons: Message
        // (their profile, which has it), Kick, Ban.
        let mut buttons = vec![ui::secondary("profile", "Profile")];
        if acting && can.kick {
            buttons.push(ui::danger("kick", "Kick"));
        }
        if acting && can.ban {
            buttons.push(ui::danger("ban", "Ban"));
        }
        rows.push(centre(buttons));
        rows.push(centre(vec![
            ui::icon_button("copy_id", "id", "Copy ID"),
            ui::icon_button("copy_mention", "copy", "Copy mention"),
            ui::icon_button("refresh", "refresh", "Refresh"),
        ]));

        // Timed out, how long is left and Remove; otherwise Timeout and the
        // one-click times.
        let timed = self.timed_out(now);
        if self.host.boolean("timeout")
            && let Some(until) = timed
        {
            let seconds = until.saturating_sub(now) / 1000;
            let words = if seconds == 0 { "Timed Out · ending".to_owned() } else { format!("Timed Out · {} left", left(seconds)) };
            let mut cells = vec![ui::toned(ui::icon_text("clock", &words), "danger")];
            if acting && can.timeout {
                cells.push(ui::at_end(ui::secondary("end_timeout", "Remove")));
            }
            rows.push(ui::row(cells));
        } else if self.host.boolean("timeout")
            && let Loaded::Failed(why) = &view.member
        {
            rows.push(ui::row([ui::tip(ui::icon_muted("clock", "Their timeout couldn't be read"), why)]));
        }
        if acting && can.timeout && timed.is_none() {
            rows.push(ui::row([ui::secondary("timeout", "Timeout")]));
            if self.host.boolean("quick_timeouts") {
                rows.push(ui::row([ui::muted("Time out for")]));
                let cells: Vec<Value> = QUICK
                    .iter()
                    .enumerate()
                    .map(|(at, words)| ui::tip(ui::small(ui::secondary(&format!("quick:{at}"), words)), &format!("Time out for {} at once", span(TIMES[at]))))
                    .collect();
                rows.push(ui::row([ui::grid(3, cells)]));
            }
        }

        // Signals: Discord's unusual DM activity needs a call the host lacks;
        // Yapfast's own new-account mark is here.
        let days = self.host.integer("new_account_days").clamp(0, 90) as u64;
        let mut signals = Vec::new();
        if self.host.boolean("signals") && days > 0 && created_ms != 0 && now.saturating_sub(created_ms) < days * DAY_MS {
            signals.push(line("calendar", "New account", ui::muted(&ago(now.saturating_sub(created_ms))), Some("warning")));
        }
        if !signals.is_empty() {
            rows.push(ui::row([ui::caption("Signals")]));
            rows.extend(signals);
        }

        // Server activity.
        if self.host.boolean("activity") {
            rows.push(ui::row([ui::caption("Server activity")]));
            rows.push(line("message", "Messages", count_cell(&view.counts[0]), None));
            if view.counted {
                rows.push(line("chain", "Links", count_cell(&view.counts[1]), None));
                rows.push(line("image", "Media", ui::tip(count_cell(&media(&view.counts[2], &view.counts[3])), "Pictures and videos (a message with both counts twice)"), None));
            } else {
                // Three more searches: only on request, so opening members quickly stays cheap.
                rows.push(line("chain", "Links", ui::small(ui::secondary("count", "Count")), None));
                rows.push(line("image", "Media", ui::small(ui::secondary("count", "Count")), None));
            }
        }

        // Moderation permissions and roles come from the server's roles.
        let server: Option<&Server> = match &view.details {
            Loaded::Done(server) => Some(server),
            _ => None,
        };
        let held = server.map(|server| self.held_roles(view, &server.roles)).unwrap_or_default();
        let owner = server.is_some_and(|server| server.owner.as_deref().is_some_and(|owner| same(owner, &view.person)));
        if self.host.boolean("mod_permissions") {
            rows.push(ui::row([ui::caption("Mod permissions")]));
            match server {
                None => {
                    let words = match &view.details {
                        Loaded::Failed(why) => return_cell("Their permissions couldn't be read", why),
                        _ => ui::spinner("Reading the server's roles"),
                    };
                    rows.push(ui::row([words]));
                }
                Some(server) => {
                    let all = granted(&server.roles, &view.server, &held, owner);
                    let mods: Vec<&Granted> = all.iter().filter(|granted| MOD_PERMISSIONS.contains(&granted.bit) && info(granted.bit).is_some()).collect();
                    if owner {
                        rows.push(ui::row([ui::tip(ui::icon_text("crown", "Server Owner"), "They own the server, which gives every permission.")]));
                    }
                    if mods.is_empty() {
                        rows.push(ui::row([ui::muted("No Mod Permissions")]));
                    } else {
                        let chips: Vec<Value> = mods
                            .iter()
                            .filter_map(|granted| {
                                let (_, title, text) = info(granted.bit)?;
                                let chip = ui::tip(ui::icon_text("shield", title), text);
                                Some(if ELEVATED.contains(&granted.bit) { ui::toned(chip, "danger") } else { chip })
                            })
                            .collect();
                        rows.push(ui::row(chips));
                    }
                    if self.host.boolean("all_permissions") {
                        rows.push(ui::row([
                            ui::icon_text("shield", "All Granted Permissions"),
                            ui::at_end(ui::icon_button("perms", "chevron-right", "Every permission they hold")),
                            ui::at_end(ui::muted(&all.len().to_string())),
                        ]));
                    }
                }
            }
        }

        // Roles, highest first, each in its colour's dot, with an x while the
        // account may take it away, and the roles it may give.
        if self.host.boolean("roles") {
            rows.push(ui::row([ui::caption("Roles")]));
            let editing = acting && self.host.boolean("role_edits") && can.roles;
            match server {
                Some(server) => {
                    for role in &held {
                        let chip = ui::swatch(&format!("#{:06x}", role.colour.unwrap_or(GREY)), &role.name);
                        if editing && may_grant(role, server, self.me.as_deref(), my_top) {
                            rows.push(ui::row([chip, ui::at_end(ui::tip(ui::icon_button(&format!("rm:{}", role.id), "close", &format!("Remove {}", role.name)), &format!("Take {} from them", role.name)))]));
                        } else {
                            rows.push(ui::row([chip]));
                        }
                    }
                    if held.is_empty() {
                        let waiting = matches!(view.profile, Loaded::Waiting);
                        rows.push(ui::row([if waiting { ui::spinner("Reading their roles") } else { ui::muted("No Roles") }]));
                    }
                    if editing {
                        // The 256-element cap of a side panel: the rest is left off, the first shown are the highest.
                        for role in server.roles.iter().filter(|role| !same(&role.id, &view.server) && !held.iter().any(|h| h.id == role.id) && may_grant(role, server, self.me.as_deref(), my_top)).take(60) {
                            rows.push(ui::row([ui::with_icon(ui::ghost(&format!("add:{}", role.id), &format!("Add {}", role.name)), "plus")]));
                        }
                    }
                }
                None => {
                    let chips: Vec<Value> = match &view.profile {
                        Loaded::Done(profile) => profile.role_names.iter().map(|name| ui::swatch(&format!("#{GREY:06x}"), name)).collect(),
                        _ => Vec::new(),
                    };
                    if chips.is_empty() {
                        let waiting = matches!(view.details, Loaded::Waiting) && matches!(view.profile, Loaded::Waiting);
                        rows.push(ui::row([if waiting { ui::spinner("Reading their roles") } else { ui::muted("No Roles") }]));
                    } else {
                        rows.extend(chips.into_iter().map(|chip| ui::row([chip])));
                    }
                }
            }
        }

        // When they made their account and when they joined.
        if self.host.boolean("account") {
            rows.push(ui::row([ui::caption("Account")]));
            if created_ms != 0 {
                rows.push(line("user", "Discord Join Date", ui::muted(&date(created_ms, self.offset_minutes, &format)), None));
            }
            let joined = match &view.profile {
                Loaded::Done(profile) => match profile.joined_ms {
                    Some(joined) => ui::muted(&date(joined, self.offset_minutes, &format)),
                    None => ui::muted("Unknown"),
                },
                Loaded::Failed(why) => ui::tip(ui::muted("Unknown"), why),
                Loaded::Waiting => ui::spinner(""),
            };
            rows.push(line("users", "Server Join Date", joined, None));
        }
        ui::tree(rows)
    }

    /// All Granted Permissions: each permission they hold, what it allows and
    /// the roles that give it; first what this channel's overwrites change.
    fn permissions(&self, view: &View) -> Value {
        let (name, _, _) = self.who(view);
        let mut rows = vec![ui::row([ui::title("All Granted Permissions")])];
        rows.push(ui::row([ui::icon_button("back", "chevron-left", "Back"), ui::muted(&format!("Mod View · {}", plain(&name)))]));
        let Loaded::Done(server) = &view.details else {
            rows.push(ui::row([ui::muted("The server's roles haven't been read.")]));
            return ui::tree(rows);
        };
        let held = self.held_roles(view, &server.roles);
        let owner = server.owner.as_deref().is_some_and(|owner| same(owner, &view.person));
        let all = granted(&server.roles, &view.server, &held, owner);
        if all.is_empty() {
            rows.push(ui::row([ui::empty_state("shield", "No permissions", "They hold none in this server.")]));
        }
        // What the open channel's overwrites change for them.
        if let (Some(room), Some(access)) = (&view.access_room, &view.access) {
            let heading = if room.name.is_empty() { "In this channel".to_owned() } else { format!("In #{}", room.name) };
            rows.push(ui::row([ui::caption(&heading)]));
            match access {
                Loaded::Done(_) if owner => {
                    rows.push(ui::row([ui::muted("They own the server: no overwrite applies to them.")]));
                }
                Loaded::Done(overwrites) => {
                    let (ids, _) = self.their_roles(view);
                    let ids: Vec<String> = if ids.is_empty() { held.iter().map(|role| role.id.clone()).collect() } else { ids };
                    let base = base_bits(&server.roles, &view.server, &held);
                    let now = effective(base, &view.server, &ids, &view.person, overwrites);
                    let changes = if now == u64::MAX { Vec::new() } else { channel_changes(base, now) };
                    if changes.is_empty() {
                        rows.push(ui::row([ui::muted("Its overwrites change nothing for them.")]));
                    }
                    for (bit, allowed) in changes {
                        let Some((_, title, text)) = info(bit) else { continue };
                        let end = if allowed { ui::toned(ui::muted("Allowed here"), "success") } else { ui::toned(ui::muted("Denied here"), "danger") };
                        rows.push(ui::row([ui::tip(ui::icon_text(if allowed { "check" } else { "ban" }, title), text), ui::at_end(end)]));
                    }
                }
                Loaded::Failed(why) => rows.push(ui::row([return_cell("This channel's overwrites couldn't be read", why)])),
                Loaded::Waiting => rows.push(ui::row([ui::spinner("Reading this channel's overwrites")])),
            }
            rows.push(ui::row([ui::caption("In the server")]));
        }
        for granted in &all {
            let Some((group, title, text)) = info(granted.bit) else { continue };
            let mut marks = group.to_owned();
            if ELEVATED.contains(&granted.bit) {
                marks.push_str(" · Elevated");
            }
            if MOD_PERMISSIONS.contains(&granted.bit) {
                marks.push_str(" · Moderator");
            }
            let mut who: Vec<String> = granted.roles.clone();
            if granted.owner {
                who.insert(0, "Server Owner".to_owned());
            }
            let sub = format!("{marks}\n{text}\n{}", who.join(", "));
            let count = format!("{} Role{}", who.len(), if who.len() == 1 { "" } else { "s" });
            rows.push(ui::row([ui::list_row("", title, &sub, false, [ui::muted(&count)])]));
        }
        ui::tree(rows)
    }

    /// The Kick, Ban or Time out dialog, as Yapfast's own member menu words it.
    fn open_dialog(&mut self, ask: Ask) {
        let name = self.who_name();
        let (title, text, heading, confirm) = prompt(ask, &name);
        let choices: Vec<String> = match ask {
            Ask::Timeout => TIMES.iter().map(|seconds| span(*seconds)).collect(),
            Ask::Ban => BAN_HISTORY.iter().map(|seconds| history(*seconds)).collect(),
            Ask::Kick => Vec::new(),
        };
        let choice = choices.first().cloned().unwrap_or_default();
        let mut rows = vec![ui::row([ui::title(&title)]), ui::row([ui::muted(&text)])];
        if !choices.is_empty() {
            rows.push(ui::row([ui::caption(heading)]));
            let options: Vec<&str> = choices.iter().map(String::as_str).collect();
            rows.push(ui::row([ui::dropdown("choice", heading, &options, &choice)]));
        }
        rows.push(ui::row([ui::input("reason", "Reason (optional)", "")]));
        rows.push(ui::dialog_buttons(Some(("cancel", "Cancel")), ("confirm", confirm), "danger"));
        let person = self.view.as_ref().map(|view| view.person.clone()).unwrap_or_default();
        self.dialog = Some(Dialog { ask, reason: String::new(), choice });
        ui::dialog_about(&person, ui::tree(rows));
    }

    fn page(&self) {
        let mut rows = vec![ui::row([ui::muted(
            "Moderation, in one panel beside the channel: it acts on a member as their menu does. Kick, Ban and Time out ask first, as Yapfast's own menu does, and the one-click times and role changes act at once, so each is the account's own action, in the server's audit log. It reads what Yapfast already knows, their profile from Discord and, with Server activity on, one search of messages when it opens (three more when you press Count).",
        )])];
        rows.extend(kit::form::sections(&SECTIONS));
        rows.push(ui::row([ui::caption("Servers")]));
        rows.extend(self.picker.rows("Where the Open in Mod View row shows. A server counts for all its channels."));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

/// The settings page's sections.
pub const SECTIONS: [(&str, &[&str]); 4] = [
    ("Where it shows", &["menu_row", "only_mods"]),
    ("Moderating", &["actions", "quick_timeouts", "role_edits"]),
    ("What the panel shows", &["signals", "new_account_days", "timeout", "live_timeout", "activity", "mod_permissions", "all_permissions", "channel_access", "roles", "account"]),
    ("Dates", &["date_format"]),
];

/// Which of the timeout dialog's choices `words` is.
fn time_index(words: &str) -> usize {
    TIMES.iter().position(|seconds| span(*seconds) == words).unwrap_or(0)
}

/// Which of the ban dialog's choices `words` is.
fn history_index(words: &str) -> usize {
    BAN_HISTORY.iter().position(|seconds| history(*seconds) == words).unwrap_or(0)
}

/// A line of the panel: its icon and words, and what it says at its end.
fn line(icon: &str, words: &str, value: Value, tone: Option<&str>) -> Value {
    let label = ui::icon_text(icon, words);
    ui::row([if let Some(tone) = tone { ui::toned(label, tone) } else { label }, ui::at_end(value)])
}

fn return_cell(words: &str, why: &str) -> Value {
    ui::tip(ui::muted(words), why)
}

/// How a count reads at the end of its line.
pub fn count_cell(count: &Count) -> Value {
    match count {
        Count::Waiting => ui::muted("…"),
        Count::Total(total) => ui::muted(&total.to_string()),
        Count::Indexing => ui::tip(ui::muted("Indexing"), "Discord is still indexing this server's messages. Refresh in a while."),
        Count::Failed(why) => ui::tip(ui::muted("?"), why),
    }
}

impl Plugin for ModViewLite {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.check_row();
            self.sync_timer();
            self.draw();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.start();
        if let Event::RoomSelected(_) = &event {
            // The panel is about a server: another one's channel takes it away.
            let room = event.room().unwrap_or_default().to_owned();
            // The open conversation: a channel of a server, or none (a DM).
            self.room = event.room_view().and_then(|view| match (view.dm, view.server) {
                (false, Some(server)) => Some(Room { id: view.id, server, name: view.name }),
                _ => None,
            });
            if let Some(view) = &self.view
                && !kit::text::room_parts(&room).is_some_and(|(server, _)| same(server, &view.server))
            {
                self.close();
                ui::clear_slot(kit::beside::ASIDE);
            }
            self.check_row();
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "tick" {
            self.sync_timer();
            if self.view.is_some() {
                self.draw();
            }
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        match input {
            Input::Widget { slot, id, subject, .. } if slot == "menu.user" && id == "open" => self.open(&subject),
            Input::Widget { slot, id, value, .. } if slot == "dialog" => match id.as_str() {
                "reason" => {
                    if let Some(dialog) = self.dialog.as_mut() {
                        dialog.reason = value;
                    }
                }
                "choice" => {
                    if let Some(dialog) = self.dialog.as_mut() {
                        dialog.choice = value;
                    }
                }
                "confirm" => self.confirm(),
                "cancel" => {
                    self.dialog = None;
                    ui::clear_slot("dialog");
                }
                _ => {}
            },
            Input::Widget { slot, id, .. } if slot == kit::beside::ASIDE => {
                let Some(view) = &self.view else { return };
                let (person, server) = (view.person.clone(), view.server.clone());
                match id.as_str() {
                    "profile" => {
                        // The profile opens over the window; the panel stays beside the channel.
                        let _ = ui::open_profile(&person, Some(&server));
                    }
                    "copy_id" => {
                        kit::post(method::CLIPBOARD_WRITE, json!({ "text": bare(&person) }));
                        ui::toast_icon("Copied their ID", "check");
                    }
                    "copy_mention" => {
                        kit::post(method::CLIPBOARD_WRITE, json!({ "text": kit::text::user_mention(&person).unwrap_or_else(|| format!("<@{}>", bare(&person))) }));
                        ui::toast_icon("Copied their mention", "check");
                    }
                    "refresh" => self.refresh(),
                    "kick" => self.open_dialog(Ask::Kick),
                    "ban" => self.open_dialog(Ask::Ban),
                    "timeout" => self.open_dialog(Ask::Timeout),
                    "end_timeout" => self.end_timeout(),
                    "count" => {
                        if let Some(view) = self.view.as_mut()
                            && !view.counted
                        {
                            view.counted = true;
                            view.queue = (1..SEARCHES.len()).rev().collect();
                        }
                        self.draw();
                        self.next_search();
                    }
                    "perms" => {
                        let room = self.room.clone();
                        let channel = self.host.boolean("channel_access");
                        let mut ask = None;
                        if let Some(view) = self.view.as_mut() {
                            view.panel = Panel::Permissions;
                            if channel && let Some(room) = room {
                                // Local data: one read of the open channel's overwrites.
                                ask = Some((room.id.clone(), view.serial));
                                view.access = Some(Loaded::Waiting);
                                view.access_room = Some(room);
                            } else {
                                view.access = None;
                                view.access_room = None;
                            }
                        }
                        self.draw();
                        if let Some((room, serial)) = ask {
                            let tag = format!("access:{serial}");
                            if let Some(answer) = kit::server::overwrites(&room).ask(&mut self.host, &tag) {
                                self.reply(&tag, answer);
                            }
                        }
                    }
                    "back" => {
                        if let Some(view) = self.view.as_mut() {
                            view.panel = Panel::Info;
                        }
                        self.draw();
                    }
                    other => {
                        if let Some(index) = other.strip_prefix("quick:").and_then(|index| index.parse::<usize>().ok()).filter(|index| *index < TIMES.len()) {
                            // A Yapfast addition to Discord's panel: no dialog, a one-click time.
                            self.timeout(TIMES[index], "");
                        } else if let Some(role) = other.strip_prefix("rm:") {
                            self.role(role, false);
                        } else if let Some(role) = other.strip_prefix("add:") {
                            self.role(role, true);
                        }
                    }
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.picker.refresh(&mut self.host);
                    self.page();
                } else if self.picker.input(&mut self.host, &id, &value) || self.picker.take_redraw() {
                    self.page();
                    self.check_row();
                }
            }
            Input::Dismissed { slot } if slot == kit::beside::ASIDE => self.close(),
            Input::Dismissed { slot } if slot == "dialog" => self.dialog = None,
            _ => {}
        }
    }
}

yapfast_plugin!(ModViewLite);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_in_a_section() {
        assert!(kit::form::missing(MANIFEST, &SECTIONS).is_empty());
    }

    #[test]
    fn dates_in_each_format() {
        // 2025-07-30 12:00 UTC.
        let at = 1_753_876_800_000;
        assert_eq!(date(at, 0, "dmy_long"), "30 July 2025");
        assert_eq!(date(at, 0, "mdy_long"), "July 30, 2025");
        assert_eq!(date(at, 0, "dmy_short"), "30 Jul 2025");
        assert_eq!(date(at, 0, "iso"), "2025-07-30");
        assert_eq!(date(at, 13 * 60, "iso"), "2025-07-31");
        assert_eq!(date(at, -13 * 60, "dmy_long"), "29 July 2025");
    }

    #[test]
    fn an_account_is_as_old_as_its_id() {
        // Discord's first snowflake epoch is 2015-01-01.
        assert_eq!(created("discord:0"), 1_420_070_400_000);
        assert_eq!(created("discord:175928847299117063"), (175_928_847_299_117_063u64 >> 22) + 1_420_070_400_000);
        assert_eq!(created("nobody"), 0);
    }

    #[test]
    fn a_timeout_counts_as_discord_does() {
        assert_eq!(left(3), "3s");
        assert_eq!(left(60), "1m 0s");
        assert_eq!(left(2 * 3600 + 3 * 60 + 10), "2h 3m 10s");
        assert_eq!(left(86_400 + 5), "1d 0h 0m 5s");
        assert_eq!(left(0), "0s");
    }

    #[test]
    fn how_long_ago() {
        assert_eq!(ago(5_000), "just now");
        assert_eq!(ago(60_000), "1 minute ago");
        assert_eq!(ago(3 * 3_600_000), "3 hours ago");
        assert_eq!(ago(DAY_MS), "1 day ago");
        assert_eq!(ago(3 * DAY_MS + 5), "3 days ago");
    }

    fn roles() -> Vec<Role> {
        let role = |id: &str, name: &str, position: i64, permissions: u64| Role {
            id: id.into(),
            name: name.into(),
            colour: None,
            position,
            permissions,
            managed: false,
        };
        vec![
            role("50", "Admin", 3, 1 << ADMINISTRATOR),
            role("40", "Mods", 2, (1 << KICK) | (1 << BAN) | (1 << MANAGE_ROLES)),
            role("30", "Helpers", 1, 1 << MANAGE_NICKNAMES),
            role("10", "@everyone", 0, (1 << 10) | (1 << 11)),
        ]
    }

    #[test]
    fn a_members_roles_are_highest_first_and_never_everyone() {
        let roles = roles();
        let by_id = held(&roles, "10", &["30".into(), "40".into(), "10".into()], &[]);
        assert_eq!(by_id.iter().map(|role| role.name.as_str()).collect::<Vec<_>>(), ["Mods", "Helpers"]);
        let by_name = held(&roles, "10", &[], &["Helpers".into(), "Admin".into()]);
        assert_eq!(by_name.iter().map(|role| role.name.as_str()).collect::<Vec<_>>(), ["Admin", "Helpers"]);
        assert!(held(&roles, "discord:10", &[], &[]).is_empty());
    }

    #[test]
    fn granted_permissions_name_the_roles_that_give_them() {
        let roles = roles();
        let mods = held(&roles, "10", &["40".into(), "30".into()], &[]);
        let all = granted(&roles, "10", &mods, false);
        let bits: Vec<u32> = all.iter().map(|granted| granted.bit).collect();
        // In the order of a role's Permissions tab: View Channels first.
        assert_eq!(bits.first(), Some(&10));
        assert!(bits.contains(&KICK) && bits.contains(&BAN) && bits.contains(&MANAGE_ROLES) && bits.contains(&MANAGE_NICKNAMES) && bits.contains(&11));
        assert!(!bits.contains(&ADMINISTRATOR) && !bits.contains(&MANAGE_SERVER));
        let view = all.iter().find(|granted| granted.bit == 10).unwrap();
        assert_eq!(view.roles, ["@everyone"]);
        let kick = all.iter().find(|granted| granted.bit == KICK).unwrap();
        assert_eq!(kick.roles, ["Mods"]);
        // Administrator gives every permission, and every role holding it is named.
        let admin = held(&roles, "10", &["50".into(), "40".into()], &[]);
        let everything = granted(&roles, "10", &admin, false);
        assert_eq!(everything.len(), perms::GROUPS.iter().map(|(_, list)| list.len()).sum::<usize>());
        let timeout = everything.iter().find(|granted| granted.bit == TIMEOUT).unwrap();
        assert_eq!(timeout.roles, ["Admin"]);
        // No roles at all: what @everyone gives.
        let nothing = granted(&roles, "10", &[], false);
        assert_eq!(nothing.iter().map(|granted| granted.bit).collect::<Vec<_>>(), [10, 11]);
    }

    #[test]
    fn the_row_needs_a_moderation_permission() {
        assert!(!may_open(0));
        assert!(!may_open(1 << 11));
        for bit in OPENS {
            assert!(may_open(1u64 << bit), "{bit}");
        }
        assert_eq!(bits("8"), 8);
        assert_eq!(bits("nonsense"), 0);
    }

    #[test]
    fn roles_read_as_servers_details_gives_them() {
        let roles = parse_roles(&json!({ "roles": [
            { "id": "5", "name": "Lead", "colour": 15158332, "position": 4, "permissions": "8", "mentionable": false, "managed": false },
            { "id": "6", "name": "Plain", "colour": 0, "position": 1, "permissions": "1024" }] }));
        assert_eq!(roles[0].colour, Some(15_158_332));
        assert_eq!(roles[0].permissions, 8);
        assert_eq!(roles[1].colour, None);
    }

    #[test]
    fn pictures_and_videos_make_the_media_count() {
        assert_eq!(media(&Count::Total(3), &Count::Total(4)), Count::Total(7));
        assert_eq!(media(&Count::Total(3), &Count::Waiting), Count::Waiting);
        assert_eq!(media(&Count::Indexing, &Count::Total(1)), Count::Indexing);
        assert_eq!(media(&Count::Total(1), &Count::Failed("x".into())), Count::Failed("x".into()));
    }

    #[test]
    fn markdown_in_a_name_is_escaped() {
        assert_eq!(plain("a_b*c"), "a\\_b\\*c");
        assert_eq!(plain("Ada"), "Ada");
    }

    #[test]
    fn every_listed_mod_permission_with_a_description_is_known() {
        for bit in MOD_PERMISSIONS {
            // 53 and 41 aren't on a role's Permissions tab; the rest are.
            if ![53, 41].contains(&bit) {
                assert!(info(bit).is_some(), "{bit}");
            }
        }
        assert_eq!(info(KICK).unwrap().1, "Kick, Approve, and Reject Members");
        assert_eq!(perms::GROUPS.iter().map(|(_, list)| list.len()).sum::<usize>(), 51);
    }

    fn server() -> Server {
        Server { roles: roles(), owner: Some("1".into()), my_bits: (1 << KICK) | (1 << BAN) | (1 << MANAGE_ROLES) | (1 << TIMEOUT) }
    }

    #[test]
    fn the_owner_has_every_permission_and_cannot_be_moderated() {
        let roles = roles();
        let all = granted(&roles, "10", &[], true);
        assert_eq!(all.len(), 51);
        assert!(all.iter().all(|granted| granted.owner));
        let server = server();
        assert_eq!(outranks(&server, Some("2"), Some(9), 0, "1"), Some(false), "the owner outranks no one's rank");
        assert_eq!(outranks(&server, Some("1"), None, 99, "2"), Some(true), "the owner moderates anyone");
        assert_eq!(outranks(&server, Some("2"), Some(3), 2, "3"), Some(true));
        assert_eq!(outranks(&server, Some("2"), Some(2), 2, "3"), Some(false), "equal rank doesn't");
        assert_eq!(outranks(&server, Some("2"), None, 2, "3"), None, "the account's roles unknown");
    }

    #[test]
    fn what_the_account_may_do_follows_its_permissions_and_rank() {
        let may = (1 << KICK) | (1 << BAN) | (1 << TIMEOUT) | (1 << MANAGE_ROLES);
        assert_eq!(abilities(may, false, Some(true), false), Can { timeout: true, kick: true, ban: true, roles: true });
        assert_eq!(abilities(may, true, Some(true), false), Can::default(), "never to itself");
        assert_eq!(abilities(may, false, Some(false), false), Can::default(), "not above their rank");
        assert_eq!(abilities(may, false, None, false), Can { timeout: true, kick: true, ban: true, roles: true }, "rank unknown: Discord decides");
        assert!(!abilities(may, false, Some(true), true).timeout, "an administrator can't be timed out");
        assert!(abilities(1 << KICK, false, Some(true), false).kick && !abilities(1 << KICK, false, Some(true), false).ban);
        assert!(abilities(1 << ADMINISTRATOR, false, Some(true), false).ban);
    }

    #[test]
    fn roles_may_be_given_below_the_accounts_own_and_never_managed_ones() {
        let server = server();
        let roles = roles();
        let helpers = &roles[2];
        assert!(may_grant(helpers, &server, Some("2"), Some(2)));
        assert!(!may_grant(&roles[1], &server, Some("2"), Some(2)), "its own level is not below it");
        assert!(!may_grant(helpers, &server, Some("2"), None), "rank unknown");
        let mut managed = helpers.clone();
        managed.managed = true;
        assert!(!may_grant(&managed, &server, Some("2"), Some(9)));
        assert!(may_grant(&roles[0], &server, Some("1"), None), "the owner gives any");
        let weak = Server { my_bits: 1 << KICK, ..server };
        assert!(!may_grant(helpers, &weak, Some("2"), Some(9)), "no Manage Roles");
    }

    #[test]
    fn a_channels_overwrites_work_as_discord_orders_them() {
        use kit::server::Overwrite;
        let o = |id: &str, kind: &str, allow: u64, deny: u64| Overwrite { id: id.into(), kind: kind.into(), allow: allow.to_string(), deny: deny.to_string() };
        let base = (1 << 10) | (1 << 11);
        let ids = vec!["30".to_string()];
        // @everyone loses Send; Helpers get it back; Ada's own overwrite denies View.
        let ows = vec![o("10", "role", 0, 1 << 11), o("30", "role", 1 << 11, 0)];
        assert_eq!(effective(base, "10", &ids, "5", &ows), base);
        let ows = vec![o("10", "role", 0, 1 << 11)];
        assert_eq!(effective(base, "10", &ids, "5", &ows), 1 << 10);
        let ows = vec![o("10", "role", 0, 1 << 11), o("5", "member", 1 << 11, 1 << 10)];
        assert_eq!(effective(base, "10", &ids, "5", &ows), 1 << 11);
        assert_eq!(effective(1 << ADMINISTRATOR, "10", &ids, "5", &ows), u64::MAX);
        assert_eq!(channel_changes(base, 1 << 11), vec![(10, false)]);
        assert_eq!(channel_changes(1 << 10, (1 << 10) | (1 << 11)), vec![(11, true)]);
        assert!(channel_changes(base, base).is_empty());
    }

    #[test]
    fn the_dialogs_say_what_yapfasts_own_say() {
        let (title, text, heading, confirm) = prompt(Ask::Kick, "Ada");
        assert_eq!((title.as_str(), confirm, heading), ("Kick Ada?", "Kick", ""));
        assert_eq!(text, "Ada can join again with a new invite. The reason goes in the server's audit log.");
        let (title, text, heading, confirm) = prompt(Ask::Ban, "Ada");
        assert_eq!((title.as_str(), confirm, heading), ("Ban Ada?", "Ban", "DELETE THEIR MESSAGES FROM"));
        assert_eq!(text, "Ada can't join again until unbanned. The reason goes in the server's audit log.");
        let (title, text, heading, confirm) = prompt(Ask::Timeout, "Ada");
        assert_eq!((title.as_str(), confirm, heading), ("Time out Ada", "Time out", "DURATION"));
        assert!(text.starts_with("Until it ends, Ada can read the server but can't send messages, react, or join voice."));
        assert_eq!(TIMES.map(span), ["60 seconds", "5 minutes", "10 minutes", "1 hour", "1 day", "1 week"]);
        assert_eq!(BAN_HISTORY.map(history), ["Don't delete any", "The last hour", "The last 6 hours", "The last 12 hours", "The last 24 hours", "The last 3 days", "The last 7 days"]);
        assert_eq!(time_index("1 day"), 4);
        assert_eq!(history_index("The last 3 days"), 5);
        assert_eq!(QUICK.len(), TIMES.len());
    }
}
