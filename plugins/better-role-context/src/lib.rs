//! Better Role Context: a role's menu that copies its colour, opens its icon
//! and shows its details.
//!
//! Re-implemented from the behaviour of Vencord's BetterRoleContext
//! (GPL-3.0); no code of it is used. A role's menu (right-click a role on a
//! profile) names the role as `<server>:<role>`, so its roles are read with
//! `servers.details`, which answers later; a role named by id alone (outside
//! a server) is looked for in the open conversation's server, then in every
//! server the account is in. Edit role opens the role in its server's
//! settings (`ui.open_role_settings`), when the account may manage roles.

use std::collections::{HashMap, HashSet, VecDeque};

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

pub mod roles;
use roles::{Role, bare, hex, permission_names, roles_of};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// How long a server's roles are trusted before they're read again.
const FRESH_MS: u64 = 60_000;
/// People listed in View role members before "and N more".
const NAMES_SHOWN: usize = 40;
/// Administrator and Manage Roles, in the permission bits Discord writes.
const ADMINISTRATOR: u64 = 1 << 3;
const MANAGE_ROLES: u64 = 1 << 28;

/// Whether a server's permission bits (a decimal string) let the account edit
/// roles; none when they're missing, which doesn't mean it may not.
pub fn may_manage_roles(permissions: &str) -> Option<bool> {
    let bits: u64 = permissions.trim().parse().ok()?;
    Some(bits & (ADMINISTRATOR | MANAGE_ROLES) != 0)
}

/// The role a menu row is about, while its server is looked for.
#[derive(Debug, Default)]
struct Search {
    role: String,
    action: String,
    queue: VecDeque<String>,
    tried: HashSet<String>,
    listed: bool,
    /// The menu named the role's server: no other is looked in.
    named: bool,
    /// The server whose roles are being read now.
    waiting: Option<String>,
}

#[derive(Default)]
struct RoleContext {
    host: Host,
    /// Each server's roles, and when they were read.
    roles: HashMap<String, (u64, Vec<Role>)>,
    names: HashMap<String, String>,
    /// What the account may do in each server, as `servers.details` said.
    permissions: HashMap<String, String>,
    search: Option<Search>,
    /// The role the open details dialog shows, and its server.
    shown: Option<(String, Role)>,
}

/// A colour in the format the person chose.
pub fn colour_text(colour: u32, format: &str) -> String {
    let (r, g, b) = ((colour >> 16) & 255, (colour >> 8) & 255, colour & 255);
    match format {
        "bare" => format!("{:06x}", colour & 0xff_ffff),
        "rgb" => format!("rgb({r}, {g}, {b})"),
        "number" => (colour & 0xff_ffff).to_string(),
        _ => hex(colour),
    }
}

/// A role icon's address in the format and size chosen: the CDN takes the
/// extension and `size` as asked.
pub fn icon_address(icon: &str, format: &str, size: &str) -> String {
    let base = icon.split(['?', '#']).next().unwrap_or(icon);
    let stem = match base.rsplit_once('.') {
        Some((stem, kind)) if !kind.contains('/') => stem,
        _ => base,
    };
    let format = match format {
        "webp" | "jpg" => format,
        _ => "png",
    };
    match size.parse::<u32>() {
        Ok(size) if size > 0 => format!("{stem}.{format}?size={size}"),
        _ => format!("{stem}.{format}"),
    }
}

impl RoleContext {
    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    /// The open conversation's server, when it is in one.
    fn selected_server(&mut self) -> Option<String> {
        match self.host.ask(method::ROOMS_SELECTED, json!({}), "selected")? {
            HostReturn::Ok(room) => room["server"].as_str().filter(|server| !server.is_empty()).map(|server| bare(server).to_owned()),
            _ => None,
        }
    }

    fn fresh(&self, server: &str) -> Option<&Vec<Role>> {
        let now = kit::now_ms();
        self.roles.get(server).filter(|(at, _)| now.saturating_sub(*at) < FRESH_MS || now == 0).map(|(_, roles)| roles)
    }

    fn start(&mut self, action: &str, target: &str) {
        let (named, role) = kit::text::role_target(target);
        let role = bare(role).to_owned();
        if action == "edit" {
            // Opening the settings needs the server and the click, not the
            // roles' details: do it before anything is waited for.
            match named.map(|server| bare(server).to_owned()) {
                Some(server) => self.edit(&server, &role),
                None => ui::toast("Open the role from a server's profile to edit it"),
            }
            return;
        }
        let mut search = Search { role, action: action.to_owned(), ..Search::default() };
        match named {
            Some(server) => {
                search.queue.push_back(bare(server).to_owned());
                search.named = true;
                search.listed = true;
            }
            None => {
                if let Some(server) = self.selected_server() {
                    search.queue.push_back(server);
                }
            }
        }
        self.search = Some(search);
        self.advance();
    }

    /// The role in its server's settings, unless the account is known not to
    /// manage roles there.
    fn edit(&mut self, server: &str, role: &str) {
        if self.permissions.get(server).and_then(|bits| may_manage_roles(bits)) == Some(false) {
            ui::toast("Couldn't open the role: editing it needs Manage Roles in that server");
            return;
        }
        match ui::open_role_settings(server, role) {
            HostReturn::Denied { reason } => ui::toast(&format!("Couldn't open the role's settings: {reason}")),
            HostReturn::Error { message } => ui::toast(&format!("Couldn't open the role's settings: {message}")),
            _ => {}
        }
    }

    /// Looks in the next server, until the role is found or none is left.
    fn advance(&mut self) {
        loop {
            let Some(search) = self.search.as_mut() else { return };
            if search.waiting.is_some() {
                return;
            }
            let role_id = search.role.clone();
            if let Some(server) = search.queue.pop_front() {
                if !search.tried.insert(server.clone()) {
                    continue;
                }
                let found = if role_id == server {
                    Some(Some(Role::everyone(&server)))
                } else {
                    self.fresh(&server).map(|roles| roles.iter().find(|role| role.id == role_id).cloned())
                };
                match found {
                    Some(Some(role)) => {
                        let action = self.search.take().map(|search| search.action).unwrap_or_default();
                        self.act(&action, &server, role);
                        return;
                    }
                    Some(None) => continue,
                    None => {
                        if let Some(search) = self.search.as_mut() {
                            search.waiting = Some(server.clone());
                        }
                        self.ask(method::SERVERS_DETAILS, json!({ "server": server }), &format!("details:{server}"));
                        return;
                    }
                }
            }
            if !search.listed {
                search.listed = true;
                search.waiting = Some(String::new());
                self.ask(method::SERVERS_LIST, json!({}), "list");
                return;
            }
            let named = search.named;
            self.search = None;
            ui::toast(if named {
                "Couldn't find the role: it isn't in its server any more"
            } else {
                "Couldn't find the role: it isn't in any server Yapfast holds"
            });
            return;
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if let Some(server) = tag.strip_prefix("details:") {
            let roles = match &answer {
                HostReturn::Ok(details) => {
                    if let Some(bits) = details["permissions"].as_str().filter(|bits| !bits.is_empty()) {
                        self.permissions.insert(server.to_owned(), bits.to_owned());
                    }
                    roles_of(details)
                }
                _ => Vec::new(),
            };
            self.roles.insert(server.to_owned(), (kit::now_ms(), roles));
            if let Some(search) = self.search.as_mut()
                && search.waiting.as_deref() == Some(server)
            {
                search.waiting = None;
                search.tried.remove(server);
                search.queue.push_front(server.to_owned());
                self.advance();
            }
            return;
        }
        if tag == "list" {
            if let HostReturn::Ok(Value::Array(servers)) = &answer {
                for server in servers {
                    if let (Some(id), Some(name)) = (server["id"].as_str(), server["name"].as_str()) {
                        self.names.insert(bare(id).to_owned(), name.to_owned());
                    }
                }
                if let Some(search) = self.search.as_mut() {
                    for server in servers.iter().filter_map(|server| server["id"].as_str()) {
                        search.queue.push_back(bare(server).to_owned());
                    }
                }
            }
            if let Some(search) = self.search.as_mut() {
                search.waiting = None;
            }
            self.advance();
        }
    }

    /// Copies `text`; true when Yapfast took it. Finding the role's server can
    /// take longer than the few seconds a click lets a plugin write the
    /// clipboard, and then the caller offers the details dialog, whose
    /// buttons are a click of their own.
    fn copy(&mut self, text: &str, what: &str) -> bool {
        match self.host.ask(method::CLIPBOARD_WRITE, json!({ "text": text }), "copy") {
            Some(HostReturn::Denied { .. }) => false,
            Some(HostReturn::Error { message }) => {
                ui::toast(&format!("Couldn't copy: {message}"));
                true
            }
            _ => {
                if self.host.boolean("toast") {
                    ui::toast(&format!("Copied {what}: {text}"));
                }
                true
            }
        }
    }

    fn act(&mut self, action: &str, server: &str, role: Role) {
        let done = match action {
            "copy-colour" => match role.colour {
                Some(colour) => self.copy(&colour_text(colour, &self.host.string("colour_format")), &format!("{}'s colour", role.name)),
                None => {
                    ui::toast(&format!("{} has no colour", role.name));
                    true
                }
            },
            "copy-id" => self.copy(&role.id, &format!("{}'s ID", role.name)),
            "copy-mention" => {
                let mention = if role.id == server { "@everyone".to_owned() } else { kit::text::role_mention(&role.id).unwrap_or_else(|| format!("<@&{}>", role.id)) };
                self.copy(&mention, &format!("{}'s mention", role.name))
            }
            "edit" => {
                self.edit(server, &role.id);
                true
            }
            "view-icon" | "copy-icon" | "open-icon" => match &role.icon {
                Some(icon) => {
                    let address = icon_address(icon, &self.host.string("icon_format"), &self.host.string("icon_size"));
                    match action {
                        "copy-icon" => self.copy(&address, &format!("{}'s icon address", role.name)),
                        "open-icon" => !matches!(self.host.ask(method::OPEN_URL, json!({ "url": address }), "open"), Some(HostReturn::Denied { .. })),
                        _ => {
                            // As the original's image modal: the icon at
                            // 128 px, with Open in browser under it.
                            let mut picture = ui::image(&icon_address(icon, &self.host.string("icon_format"), "128"), &format!("{}'s icon", role.name));
                            // ylint-ok the role icon viewer, like the original's image modal: a picture shown to be looked at
                            picture["width"] = json!(128);
                            // ylint-ok same viewer picture
                            picture["height"] = json!(128);
                            self.shown = Some((server.to_owned(), role.clone()));
                            ui::dialog(ui::tree([ui::row([picture]), ui::row([ui::link_button("open-icon", "Open in browser")])]));
                            true
                        }
                    }
                }
                None => {
                    ui::toast(&format!("{} has no icon", role.name));
                    true
                }
            },
            "members" => {
                self.members(server, role.clone());
                true
            }
            _ if action.starts_with("open.") => {
                if let HostReturn::Denied { reason } | HostReturn::Error { message: reason } = ui::open_profile(&action["open.".len()..], Some(server)) {
                    ui::toast(&format!("Couldn't open the profile: {reason}"));
                }
                true
            }
            _ => false,
        };
        if !done {
            self.details(server, role);
        }
    }

    /// Who in the open member list has the role, when that list is this
    /// server's: `(name and avatar of each, how many)`, or why it can't say.
    fn holders(&mut self, server: &str, role: &Role) -> Result<(Vec<(String, String, String)>, usize), String> {
        if self.selected_server().as_deref() != Some(server) {
            return Err("Open one of this server's channels to see who has it.".to_owned());
        }
        let members = match self.host.ask(method::PEOPLE_MEMBERS, json!({}), "members") {
            Some(HostReturn::Ok(Value::Array(members))) => members,
            _ => return Err("The member list isn't open.".to_owned()),
        };
        let everyone = role.id == server;
        let names: Vec<(String, String, String)> = members
            .iter()
            .filter(|member| everyone || member["roles"].as_array().is_some_and(|roles| roles.iter().any(|id| id.as_str().map(bare) == Some(role.id.as_str()))))
            .filter_map(|member| {
                let name = member["name"].as_str()?.to_owned();
                let avatar = member["avatar"].as_str().filter(|avatar| avatar.starts_with("https://")).unwrap_or_default().to_owned();
                let id = member["id"].as_str().map(bare).unwrap_or_default().to_owned();
                Some((id, name, avatar))
            })
            .collect();
        let count = names.len();
        Ok((names, count))
    }

    /// The role's dialog, as Yapfast's own: its name, one line of context,
    /// its colour and icon as rows with their actions, its permissions and
    /// holders under captions, and the buttons at the end.
    fn details(&mut self, server: &str, role: Role) {
        // The first row is a lone title, which the window promotes to the dialog's title; the
        // icon (when the role has one) leads the context line under it.
        let mut picture_cell = None;
        if let Some(icon) = &role.icon {
            // The icon itself: a picture on Discord's CDN, which an image cell draws.
            let mut picture = ui::image(&icon_address(icon, "png", "64"), &format!("{}'s icon", role.name));
            picture["width"] = json!(32);
            picture["height"] = json!(32);
            picture_cell = Some(picture);
        }
        let mut rows = vec![ui::row([ui::title(&role.name)])];
        let mut context = Vec::new();
        if let Some(name) = self.names.get(server) {
            context.push(format!("In {name}"));
        }
        if role.id != server {
            context.push(format!("Position {}", role.position));
        }
        if role.mentionable {
            context.push("Mentionable".to_owned());
        }
        if role.managed {
            context.push("Managed by a bot or an integration".to_owned());
        }
        if !context.is_empty() {
            rows.push(ui::row(picture_cell.take().into_iter().chain([ui::muted(&context.join(" \u{b7} "))])));
        }
        if let Some(picture) = picture_cell {
            rows.push(ui::row([picture]));
        }
        rows.push(ui::row([match role.colour {
            Some(colour) => ui::setting_with("Colour", "", [ui::swatch(&hex(colour), &hex(colour)), ui::small(ui::secondary("copy-colour", "Copy"))]),
            None => ui::setting("Colour", "", ui::badge("No colour", "muted")),
        }]));
        if role.icon.is_some() {
            rows.push(ui::row([ui::setting_with("Icon", "", [
                ui::small(ui::secondary("view-icon", "View icon")),
                ui::small(ui::secondary("copy-icon", "Copy address")),
            ])]));
        }
        let granted = permission_names(role.bits());
        rows.extend(ui::group("Permissions", [ui::row([if role.id == server && granted.is_empty() {
            ui::muted("Discord doesn't tell Yapfast what @everyone may do here.")
        } else if granted.is_empty() {
            ui::muted("None of its own: it grants nothing beyond @everyone.")
        } else {
            ui::text(&granted.join(", "))
        }])]));
        let mut buttons = vec![ui::small(ui::secondary("copy-id", "Copy ID")), ui::small(ui::secondary("copy-mention", "Copy mention"))];
        if role.id != server && self.permissions.get(server).and_then(|bits| may_manage_roles(bits)) != Some(false) {
            buttons.push(ui::tip(ui::primary("edit", "Edit role"), "Opens it in the server's settings"));
        }
        rows.push(ui::end_buttons(buttons));
        self.shown = Some((server.to_owned(), role));
        ui::dialog(ui::tree(rows));
    }

    /// View role members: Discord's role member popout, as a dialog: the
    /// role's name and count, then who has it, each with their avatar, a
    /// click opening their profile.
    fn members(&mut self, server: &str, role: Role) {
        let mut rows = Vec::new();
        match self.holders(server, &role) {
            Ok((people, count)) => {
                rows.push(ui::row([ui::title(&format!("{}: {count}", role.name))]));
                if people.is_empty() {
                    rows.push(ui::row([ui::muted("Nobody the member list holds has it.")]));
                }
                for (id, name, avatar) in people.iter().take(NAMES_SHOWN) {
                    rows.push(ui::row([ui::list_choice(&format!("open.{id}"), avatar, name, "", true, false)]));
                }
                if count > NAMES_SHOWN {
                    rows.push(ui::row([ui::muted(&format!("And {} more", count - NAMES_SHOWN))]));
                }
                rows.push(ui::row([ui::muted("In a large server Discord sends the member list a part at a time, so people it hasn't sent (often those offline) aren't counted.")]));
            }
            Err(why) => {
                rows.push(ui::row([ui::title(&role.name)]));
                rows.push(ui::row([ui::muted(&why)]));
            }
        }
        self.shown = Some((server.to_owned(), role));
        ui::dialog(ui::tree(rows));
    }
}

impl Plugin for RoleContext {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => self.start(&action, &target),
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                if let Some((server, role)) = self.shown.clone() {
                    self.act(&id, &server, role);
                }
            }
            Input::Dismissed { slot } if slot == "dialog" => self.shown = None,
            _ => {}
        }
    }
}

yapfast_plugin!(RoleContext);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_may_edit_roles() {
        assert_eq!(may_manage_roles("268435456"), Some(true));
        assert_eq!(may_manage_roles("8"), Some(true), "administrators may");
        assert_eq!(may_manage_roles("1024"), Some(false));
        assert_eq!(may_manage_roles(""), None);
    }

    #[test]
    fn colours_and_icons() {
        assert_eq!(colour_text(0x5865f2, "hex"), "#5865f2");
        assert_eq!(colour_text(0x5865f2, "bare"), "5865f2");
        assert_eq!(colour_text(0x5865f2, "rgb"), "rgb(88, 101, 242)");
        assert_eq!(colour_text(0x5865f2, "number"), "5793266");
        let icon = "https://cdn.discordapp.com/role-icons/1/abc.png?size=64";
        assert_eq!(icon_address(icon, "webp", "full"), "https://cdn.discordapp.com/role-icons/1/abc.webp");
        assert_eq!(icon_address(icon, "png", "256"), "https://cdn.discordapp.com/role-icons/1/abc.png?size=256");
        assert_eq!(icon_address("https://cdn.discordapp.com/role-icons/1/abc", "jpg", "64"), "https://cdn.discordapp.com/role-icons/1/abc.jpg?size=64");
    }
}
