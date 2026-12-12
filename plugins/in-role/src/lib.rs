//! In Role: who has a role, from its menu, a server's, a message's or /inrole.
//!
//! Re-implemented from the behaviour of Equicord's InRole and ClickableRoles
//! (GPL-3.0) and BetterDiscord's RoleMembers; no code of them is used. A
//! server's roles come from `servers.details`, which answers later; who has
//! one comes from the open conversation's member list (`people.members`),
//! which in a large server is the part Discord has sent, as the originals'
//! own lists were.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

pub mod roles;
use roles::{Role, bare, roles_of};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const FRESH_MS: u64 = 60_000;
/// Members on one page of the dialog.
const PAGE: usize = 20;
/// What the list can't see, said when nobody is found and as the title's tooltip.
const HELD: &str = "Only people in the member list Yapfast holds are listed. In a large server Discord sends it a part at a time, so people it hasn't sent, often those offline, are missing; friends always show.";
/// Roles a drop-down takes.
const MOST_OPTIONS: usize = 64;

/// One member of the open list, as far as this plugin needs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub bot: bool,
    pub offline: bool,
    pub roles: Vec<String>,
    /// Their avatar, when it is a picture a list row may draw.
    pub avatar: String,
}

impl Member {
    pub fn of(value: &Value) -> Option<Member> {
        let id = value["id"].as_str().or(value["person"].as_str())?;
        Some(Member {
            id: bare(id).to_owned(),
            name: value["name"].as_str().unwrap_or(id).to_owned(),
            bot: value["bot"].as_bool().unwrap_or(false),
            offline: value["presence"].as_str().is_some_and(|presence| presence == "offline"),
            roles: value["roles"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|id| bare(id).to_owned()).collect(),
            avatar: value["avatar"].as_str().filter(|avatar| avatar.starts_with("https://")).unwrap_or_default().to_owned(),
        })
    }

    pub fn has(&self, role: &str, server: &str) -> bool {
        role == server || self.roles.iter().any(|id| id == role)
    }
}

/// The role ids a message mentions, `<@&id>`, in order, once each.
pub fn mentioned_roles(body: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = body;
    while let Some(at) = rest.find("<@&") {
        rest = &rest[at + 3..];
        let Some(end) = rest.find('>') else { break };
        let id = &rest[..end];
        if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) && !found.iter().any(|f| f == id) {
            found.push(id.to_owned());
        }
        rest = &rest[end..];
    }
    found
}

/// The role a typed name, mention or ID means: the same ID, then the same
/// name, then a name it starts, then one it is in, ignoring case.
pub fn find_role<'a>(roles: &'a [Role], typed: &str) -> Option<&'a Role> {
    let typed = typed.trim();
    let typed = typed.strip_prefix("<@&").and_then(|t| t.strip_suffix('>')).unwrap_or(typed);
    let typed = typed.strip_prefix('@').unwrap_or(typed).trim();
    if typed.is_empty() {
        return None;
    }
    let lower = typed.to_lowercase();
    roles
        .iter()
        .find(|role| role.id == typed)
        .or_else(|| roles.iter().find(|role| role.name.to_lowercase() == lower))
        .or_else(|| roles.iter().find(|role| role.name.to_lowercase().starts_with(&lower)))
        .or_else(|| roles.iter().find(|role| role.name.to_lowercase().contains(&lower)))
}

/// Unique labels for a drop-down, in the roles' order: a second role of the
/// same name is told apart by a number.
pub fn labels(roles: &[(Role, Option<usize>)]) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    roles
        .iter()
        .map(|(role, count)| {
            let base = ui::clip(&role.name, 48);
            let times = seen.entry(base.clone()).or_insert(0);
            *times += 1;
            let mut label = if *times > 1 { format!("{base} ({times})") } else { base };
            if let Some(count) = count {
                label.push_str(&format!(" · {count}"));
            }
            label
        })
        .collect()
}

#[derive(Debug, Default)]
struct Want {
    server: String,
    role: Option<String>,
    typed: Option<String>,
    mentioned: Vec<String>,
}

#[derive(Clone, Debug, Default)]
struct View {
    server: String,
    role: String,
    search: String,
    find_role: String,
    page: usize,
    mentioned: Vec<String>,
    note: String,
    /// The labels drawn in the drop-down, with their role ids.
    labels: Vec<(String, String)>,
}

#[derive(Default)]
struct InRole {
    host: Host,
    roles: HashMap<String, (u64, Vec<Role>)>,
    want: Option<Want>,
    view: Option<View>,
}

impl InRole {
    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    /// The open conversation, and its server when it is in one.
    fn selected(&mut self) -> (Option<String>, Option<String>) {
        match self.host.ask(method::ROOMS_SELECTED, json!({}), "selected") {
            Some(HostReturn::Ok(room)) => (
                room["id"].as_str().map(str::to_owned),
                room["server"].as_str().filter(|server| !server.is_empty()).map(|server| bare(server).to_owned()),
            ),
            _ => (None, None),
        }
    }

    fn fresh(&self, server: &str) -> Option<Vec<Role>> {
        let now = kit::now_ms();
        self.roles.get(server).filter(|(at, _)| now == 0 || now.saturating_sub(*at) < FRESH_MS).map(|(_, roles)| roles.clone())
    }

    /// Opens the dialog for `want` once the server's roles are known.
    fn request(&mut self, want: Want) {
        let server = want.server.clone();
        if self.fresh(&server).is_some() {
            self.open(want);
            return;
        }
        self.want = Some(want);
        self.ask(method::SERVERS_DETAILS, json!({ "server": server }), &format!("details:{server}"));
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let Some(server) = tag.strip_prefix("details:") else { return };
        let roles = match &answer {
            HostReturn::Ok(details) => roles_of(details),
            _ => Vec::new(),
        };
        self.roles.insert(server.to_owned(), (kit::now_ms(), roles));
        if self.want.as_ref().is_some_and(|want| want.server == server) {
            let want = self.want.take().unwrap_or_default();
            self.open(want);
        }
    }

    fn open(&mut self, want: Want) {
        let roles = self.fresh(&want.server).unwrap_or_default();
        let mut note = String::new();
        let role = match (&want.role, &want.typed) {
            (Some(id), _) if id == &want.server || roles.iter().any(|role| &role.id == id) => id.clone(),
            (Some(_), _) => {
                note = "That role isn't in the open server; pick one of its roles below.".to_owned();
                roles.first().map(|role| role.id.clone()).unwrap_or_else(|| want.server.clone())
            }
            (None, Some(typed)) => match find_role(&roles, typed) {
                Some(role) => role.id.clone(),
                None if ["everyone", "@everyone"].contains(&typed.trim()) => want.server.clone(),
                None => {
                    note = format!("No role is called “{}” here; pick one below.", ui::clip(typed.trim(), 40));
                    roles.first().map(|role| role.id.clone()).unwrap_or_else(|| want.server.clone())
                }
            },
            (None, None) => roles.first().map(|role| role.id.clone()).unwrap_or_else(|| want.server.clone()),
        };
        self.view = Some(View { server: want.server, role, mentioned: want.mentioned, note, ..View::default() });
        self.draw();
    }

    /// The open member list, when it is `server`'s.
    fn members(&mut self, server: &str) -> Result<Vec<Member>, String> {
        let (_, open) = self.selected();
        if open.as_deref() != Some(server) {
            return Err("Open one of this server's channels: the member list Yapfast holds is the open conversation's.".to_owned());
        }
        match self.host.ask(method::PEOPLE_MEMBERS, json!({}), "members") {
            Some(HostReturn::Ok(Value::Array(members))) => Ok(members.iter().filter_map(Member::of).collect()),
            _ => Err("The member list isn't open: open the server's member list and try again.".to_owned()),
        }
    }

    /// Who the view lists: with the role, as the settings and search say.
    fn listed(&self, view: &View, members: &[Member]) -> Vec<Member> {
        let bots = self.host.boolean("bots");
        let offline = self.host.boolean("offline");
        let search = view.search.trim().to_lowercase();
        let mut listed: Vec<Member> = members
            .iter()
            .filter(|member| member.has(&view.role, &view.server))
            .filter(|member| bots || !member.bot)
            .filter(|member| offline || !member.offline)
            .filter(|member| search.is_empty() || member.name.to_lowercase().contains(&search) || member.id == search)
            .cloned()
            .collect();
        if self.host.string("sort") == "name" {
            listed.sort_by_key(|member| member.name.to_lowercase());
        }
        listed
    }

    fn draw(&mut self) {
        let Some(mut view) = self.view.clone() else { return };
        let roles = self.fresh(&view.server).unwrap_or_default();
        let role = if view.role == view.server {
            Role::everyone(&view.server)
        } else {
            roles.iter().find(|role| role.id == view.role).cloned().unwrap_or_else(|| Role { id: view.role.clone(), name: "Unknown role".to_owned(), ..Role::default() })
        };
        let members = self.members(&view.server);
        let counts = self.host.boolean("counts");
        let server = view.server.clone();
        let count_of = |role: &Role| members.as_ref().ok().map(|members| members.iter().filter(|member| member.has(&role.id, &server)).count());

        // The roles to pick from: those the message mentions first, then the
        // rest; past what a drop-down takes, those the search finds.
        let mut choices: Vec<Role> = Vec::new();
        for id in &view.mentioned {
            if let Some(role) = roles.iter().find(|role| &role.id == id) {
                choices.push(role.clone());
            }
        }
        for role in &roles {
            if !choices.iter().any(|chosen| chosen.id == role.id) {
                choices.push(role.clone());
            }
        }
        choices.push(Role::everyone(&view.server));
        let finding = view.find_role.trim().to_lowercase();
        if !finding.is_empty() {
            choices.retain(|choice| choice.name.to_lowercase().contains(&finding) || choice.id == role.id);
        }
        if choices.len() > MOST_OPTIONS {
            let mut kept: Vec<Role> = choices.iter().take(MOST_OPTIONS - 1).cloned().collect();
            if !kept.iter().any(|choice| choice.id == role.id) {
                kept.push(role.clone());
            } else {
                kept.extend(choices.get(MOST_OPTIONS - 1).cloned());
            }
            choices = kept;
        }
        let with_counts: Vec<(Role, Option<usize>)> = choices.iter().map(|choice| (choice.clone(), if counts { count_of(choice) } else { None })).collect();
        let shown = labels(&with_counts);
        view.labels = shown.iter().cloned().zip(choices.iter().map(|choice| choice.id.clone())).collect();
        let chosen = view.labels.iter().find(|(_, id)| id == &role.id).map(|(label, _)| label.clone()).unwrap_or_default();

        let mut rows = Vec::new();
        let listed_count = members.as_ref().map(|members| self.listed(&view, members).len()).ok();
        // One lone title row, which the window promotes to the dialog's own title: "Members of
        // role @Moderator (1)" (the original's three cells, in one title: Yapfast draws a title
        // in one colour).
        let mut title = format!("Members of role @{}", role.name);
        if let Some(count) = listed_count {
            title.push_str(&format!(" ({count})"));
        }
        rows.push(ui::row([ui::tip(ui::title(&title), HELD)]));
        if !view.note.is_empty() {
            rows.push(ui::row([ui::muted(&view.note)]));
        }
        let labels_ref: Vec<&str> = shown.iter().map(String::as_str).collect();
        rows.push(ui::row([ui::setting("Role", "", ui::dropdown("pick", "", &labels_ref, &chosen))]));
        if roles.len() + 1 > MOST_OPTIONS || !view.find_role.is_empty() {
            rows.push(ui::row([ui::input("find-role", "Find a role", &view.find_role)]));
        }
        match &members {
            Err(why) => rows.push(ui::row([ui::muted(why)])),
            Ok(members) => {
                let listed = self.listed(&view, members);
                let pages = listed.len().div_ceil(PAGE).max(1);
                view.page = view.page.min(pages - 1);
                rows.push(ui::row([ui::input("search", "Find a member", &view.search)]));
                if listed.is_empty() {
                    // The caveat is said where it matters: when nobody was found.
                    rows.push(ui::row([ui::empty_state("users", "Looks like no online cached members with that role were found", &format!("Try scrolling down on your member list to cache more users! {HELD}"))]));
                } else {
                    // One person a line, with their avatar (the original's rows
                    // are mentions, and ClickableRoles shows avatars); a click
                    // opens that person's profile.
                    for member in listed.iter().skip(view.page * PAGE).take(PAGE) {
                        let mut person = ui::list_choice(&format!("open.{}", member.id), &member.avatar, &member.name, "", true, false);
                        person["tooltip"] = json!("Open their profile");
                        // A box with their initial while the avatar isn't there.
                        person["width"] = json!(24);
                        rows.push(ui::row([person]));
                    }
                    if pages > 1 {
                        rows.push(ui::row([
                            ui::muted(&format!("Page {} of {pages}", view.page + 1)),
                            ui::at_end(ui::enabled(ui::small(ui::secondary("prev", "Previous")), view.page > 0)),
                            ui::at_end(ui::enabled(ui::small(ui::secondary("next", "Next")), view.page + 1 < pages)),
                        ]));
                    }
                }
                if !listed.is_empty() {
                    // The copies quiet, so the one main action is the only
                    // filled button, in the accent, under them (four in a row squeeze its words).
                    rows.push(ui::end_buttons([
                        ui::small(ui::ghost("copy-names", "Copy names")),
                        ui::small(ui::ghost("copy-mentions", "Copy mentions")),
                        ui::small(ui::ghost("copy-ids", "Copy IDs")),
                    ]));
                    rows.push(ui::end_buttons([ui::primary("insert", "Mention them")]));
                }
            }
        }
        self.view = Some(view);
        ui::dialog(ui::tree(rows));
    }

    fn action(&mut self, id: &str, value: &str) {
        let Some(mut view) = self.view.clone() else { return };
        match id {
            "pick" => {
                if let Some((_, role)) = view.labels.iter().find(|(label, _)| label == value) {
                    view.role = role.clone();
                    view.page = 0;
                    view.note.clear();
                }
            }
            "find-role" => view.find_role = value.to_owned(),
            _ if id.starts_with("open.") => {
                let person = &id["open.".len()..];
                if let HostReturn::Denied { reason } = ui::open_profile(person, Some(&view.server)) {
                    ui::toast(&format!("Couldn't open the profile: {reason}"));
                }
                return;
            }
            "search" => {
                view.search = value.to_owned();
                view.page = 0;
            }
            "prev" => view.page = view.page.saturating_sub(1),
            "next" => view.page += 1,
            "copy-names" | "copy-mentions" | "copy-ids" | "insert" => {
                let Ok(members) = self.members(&view.server) else { return };
                let listed = self.listed(&view, &members);
                let text = match id {
                    "copy-names" => listed.iter().map(|member| member.name.as_str()).collect::<Vec<_>>().join(", "),
                    "copy-ids" => listed.iter().map(|member| member.id.as_str()).collect::<Vec<_>>().join("\n"),
                    _ => listed.iter().map(|member| kit::text::user_mention(&member.id).unwrap_or_else(|| format!("<@{}>", member.id))).collect::<Vec<_>>().join(" "),
                };
                if text.is_empty() {
                    return;
                }
                if id == "insert" {
                    let (room, _) = self.selected();
                    if let Some(room) = room {
                        kit::post(method::COMPOSER_INSERT, json!({ "room": room, "text": format!("{text} ") }));
                    }
                } else {
                    kit::post(method::CLIPBOARD_WRITE, json!({ "text": text }));
                    ui::toast(&format!("Copied {} {}", listed.len(), if listed.len() == 1 { "person" } else { "people" }));
                }
                return;
            }
            _ => return,
        }
        self.view = Some(view);
        self.draw();
    }
}

impl Plugin for InRole {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
        if touched && self.view.is_some() {
            self.draw();
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let room = command.room.clone().unwrap_or_default();
        let server = match kit::text::room_parts(&room) {
            Some((server, _)) if server != "@me" => server.to_owned(),
            _ => match self.selected() {
                (_, Some(server)) if command.room.is_none() => server,
                _ => return Ok(Reply::notice("Make sure that you are in a server.")),
            },
        };
        let typed = command.string("role").map(str::to_owned).filter(|typed| !typed.trim().is_empty());
        self.request(Want { server, typed, ..Want::default() });
        Ok(Reply::None)
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => match action.as_str() {
                "members" => {
                    // The subject is `<server>:<role>`: the server is the role's,
                    // whichever one is open; a bare role id falls back to the open one.
                    let (named, role) = kit::text::role_target(&target);
                    let server = match named {
                        Some(server) => Some(bare(server).to_owned()),
                        None => self.selected().1,
                    };
                    match server {
                        Some(server) => self.request(Want { server, role: Some(bare(role).to_owned()), ..Want::default() }),
                        None => ui::toast("Open one of the role's server's channels first"),
                    }
                }
                "server" => self.request(Want { server: bare(&target).to_owned(), ..Want::default() }),
                "message" => {
                    let (room, server) = self.selected();
                    let (Some(room), Some(server)) = (room, server) else {
                        ui::toast("That message isn't in a server");
                        return;
                    };
                    // `body_raw` is the text as Discord holds it, `<@&id>` for each role;
                    // `body` reads the role's name in the open conversation.
                    let body = match self.host.ask(method::MESSAGES_GET, json!({ "room": room, "message": target }), "message") {
                        Some(HostReturn::Ok(message)) => message["body_raw"]
                            .as_str()
                            .filter(|raw| !raw.is_empty())
                            .or(message["body"].as_str())
                            .unwrap_or_default()
                            .to_owned(),
                        _ => String::new(),
                    };
                    let mentioned = mentioned_roles(&body);
                    if mentioned.is_empty() {
                        ui::toast("That message mentions no role");
                        return;
                    }
                    self.request(Want { server, role: mentioned.first().cloned(), mentioned, ..Want::default() });
                }
                _ => {}
            },
            Input::Widget { slot, id, value, .. } if slot == "dialog" => self.action(&id, &value),
            Input::Dismissed { slot } if slot == "dialog" => self.view = None,
            _ => {}
        }
    }
}

yapfast_plugin!(InRole);

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: &str, name: &str) -> Role {
        Role { id: id.into(), name: name.into(), ..Role::default() }
    }

    #[test]
    fn mentions_and_names() {
        assert_eq!(mentioned_roles("hey <@&123> and <@&45> <@&123> <@!9> <@&x>"), ["123", "45"]);
        let roles = [role("1", "Moderators"), role("2", "Mods"), role("3", "Art club")];
        assert_eq!(find_role(&roles, "<@&3>").unwrap().name, "Art club");
        assert_eq!(find_role(&roles, "@mods").unwrap().id, "2");
        assert_eq!(find_role(&roles, "mod").unwrap().id, "1");
        assert_eq!(find_role(&roles, "club").unwrap().id, "3");
        assert!(find_role(&roles, "nobody").is_none());
        let shown = labels(&[(role("1", "A"), Some(2)), (role("2", "A"), None)]);
        assert_eq!(shown, ["A · 2", "A (2)"]);
    }
}
