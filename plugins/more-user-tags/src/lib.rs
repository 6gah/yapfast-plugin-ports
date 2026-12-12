//! More User Tags: tags beside names in the member list and in chat.
//!
//! Re-implemented from the behaviour of Equicord's MoreUserTags (GPL-3.0) and
//! BetterDiscord's StaffTag; no code of either is used. Yapfast tells the
//! plugin whether a member owns the server and their permission bits, so
//! owners, admins, staff and the moderators are tagged as there, and roles
//! and people picked on the plugin's page too. A message's author line gets
//! the same tag once the member list has shown that member.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use kit::{AuthorBadge, Badge, Decorate, DecorateRequest, Decoration, Host, MemberRequest, people, roles, settings, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// MoreUserTags' tags in its order (the first that fits is shown), with the
/// permission bits each names.
pub const TAGS: [(&str, &str); 6] = [
    ("owner", "Owner Tag"),
    ("admin", "Admin Tag"),
    ("staff", "Staff Tag"),
    ("moderator", "Mod Tag"),
    ("vc_moderator", "VC Mod Tag"),
    ("chat_moderator", "Chat Mod Tag"),
];

/// The tones a tag may take, as the page's drop-downs name them.
pub const TONES: [(&str, &str); 6] =
    [("normal", "Plain"), ("muted", "Grey"), ("accent", "Accent"), ("success", "Green"), ("warning", "Yellow"), ("danger", "Red")];

/// The most members kept for chat's tags.
const MEMBERS: usize = 5000;

/// A role's or a person's tag: its words and tone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub tone: String,
}

/// What a member list row told about a member, kept for their messages.
#[derive(Clone, Debug, Default)]
pub struct Member {
    pub id: String,
    pub own: bool,
    pub bot: bool,
    pub owner: bool,
    pub bits: u64,
    pub roles: Vec<String>,
}

/// Which of the six tags fits, in MoreUserTags' order.
pub fn fitting(member: &Member) -> Vec<&'static str> {
    const ADMINISTRATOR: u64 = 1 << 3;
    const STAFF: u64 = (1 << 5) | (1 << 4) | (1 << 28); // manage server, channels, roles
    const MODERATOR: u64 = (1 << 13) | (1 << 1) | (1 << 2); // manage messages, kick, ban
    const VOICE_MODERATOR: u64 = (1 << 24) | (1 << 22) | (1 << 23); // move, mute, deafen members
    const CHAT_MODERATOR: u64 = 1 << 40; // time out members
    let bits = member.bits;
    [
        ("owner", member.owner),
        ("admin", bits & ADMINISTRATOR != 0),
        ("staff", bits & STAFF != 0),
        ("moderator", bits & MODERATOR != 0),
        ("vc_moderator", bits & VOICE_MODERATOR != 0),
        ("chat_moderator", bits & CHAT_MODERATOR != 0),
    ]
    .into_iter()
    .filter(|(_, fits)| *fits)
    .map(|(key, _)| key)
    .collect()
}

fn tone_value(label: &str) -> &'static str {
    TONES.iter().find(|(_, name)| *name == label).map_or("normal", |(value, _)| value)
}

fn tone_label(value: &str) -> &'static str {
    TONES.iter().find(|(tone, _)| *tone == value).map_or("Plain", |(_, label)| label)
}

/// A tag's badge: (words, tone), none for empty words.
fn tag(text: &str, tone: &str) -> Option<(String, String)> {
    let text = text.trim();
    (!text.is_empty()).then(|| (ui::clip(text, 16), if tone.is_empty() { "normal".to_owned() } else { tone.to_owned() }))
}

/// The server of a conversation id (`discord:<server>:<channel>`), none in a DM.
fn server_of(room: &str) -> Option<&str> {
    let mut parts = room.split(':');
    let (_, server) = (parts.next()?, parts.next()?);
    (!server.is_empty() && server != "@me" && parts.next().is_some()).then_some(server)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Members,
    Messages,
}

/// Where the people tagged from their menu are kept.
const MENU_TAGGED: &str = "menu_tagged";

struct Tags {
    host: Host,
    /// Roles with a tag of their own, by name.
    roles: roles::Picker,
    /// People with a tag of their own, by name with their avatars.
    people: people::Picker,
    /// Members the member list showed, by (server, member), for chat.
    members: HashMap<(String, String), Member>,
}

impl Default for Tags {
    fn default() -> Self {
        Tags {
            host: Host::default(),
            roles: roles::Picker::named("tag_roles")
                .labels(roles::Labels {
                    list: "Role Tags".into(),
                    add: "Tag a role".into(),
                    empty_except: "No role has a tag yet. The first listed role a member has gives the tag.".into(),
                    ..roles::Labels::default()
                })
                .fixed(false),
            people: people::Picker::named("tag_people")
                .labels(people::Labels {
                    list: "Tags for People".into(),
                    add: "Tag a person".into(),
                    empty_except: "Nobody has a tag yet.".into(),
                    ..people::Labels::default()
                })
                .fixed(false),
            members: HashMap::new(),
        }
    }
}

impl Tags {
    fn looks(&self, what: &str) -> BTreeMap<String, Look> {
        self.host.get(&format!("{what}_looks")).unwrap_or_default()
    }

    /// The tag a member gets in a place, in the order the port always took:
    /// a person's own tag, one picked from the menu, yours, the original's six
    /// (the member list already has the owner's crown, which stands for
    /// these there, and bots' APP tag, so bots get no tag of their own), then
    /// a role's.
    fn tag_for(&self, member: &Member, place: Place) -> Option<(String, String)> {
        let custom = place == Place::Members || self.host.boolean("custom_messages");
        if custom
            && self.people.listed(&member.id)
            && let Some(found) = self.looks("tag_people").get(&member.id).and_then(|look| tag(&look.tag, &look.tone))
        {
            return Some(found);
        }
        if custom && self.menu_tagged().contains(&member.id) {
            return tag(&self.host.string("picked"), "success");
        }
        if member.own
            && let Some(found) = tag(&self.host.string("you"), "accent")
        {
            return Some(found);
        }
        if member.bot && self.host.boolean("dont_show_for_bots") {
            return None;
        }
        // The owner's crown stands for every permission tag in the member list.
        let crowned = member.owner && place == Place::Members;
        if !crowned && !(member.own && self.host.boolean("ignore_myself")) {
            let suffix = if place == Place::Members { "members" } else { "messages" };
            if let Some(key) = fitting(member).into_iter().find(|key| self.host.boolean(&format!("{key}_{suffix}")))
                && let Some(found) = tag(&self.host.string(key), "accent")
            {
                return Some(found);
            }
        }
        if custom {
            let looks = self.looks("tag_roles");
            for role in &self.roles.roles.roles {
                if member.roles.contains(&role.id)
                    && let Some(found) = looks.get(&role.id).and_then(|look| tag(&look.tag, &look.tone))
                {
                    return Some(found);
                }
            }
        }
        None
    }

    /// The plugin's page: MoreUserTags' options and a card for each of its
    /// tags, the port's own tags, then the roles and people with a
    /// tag of their own.
    fn draw_page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = vec![form(&["dont_show_for_bots", "ignore_myself"])];
        // The original's example tags, all in one preview card (a caption
        // over custom rows and then a form would split into two cards).
        let examples: Vec<Value> = TAGS
            .iter()
            .map(|(key, title)| {
                let text = self.host.string(key);
                let text = if text.trim().is_empty() { "None".to_owned() } else { ui::clip(text.trim(), 16) };
                ui::tip(ui::badge(&text, "accent"), title)
            })
            .collect();
        rows.extend(ui::group("Preview", [ui::row(examples)]));
        // A section for each tag, as the original's cards: its text and
        // where it shows. (A manifest form is only drawn as a page's own row,
        // so not inside a card.)
        for (key, title) in TAGS {
            // The owner has Yapfast's crown in the member list: no switch for it there.
            let (messages, members) = (format!("{key}_messages"), format!("{key}_members"));
            let keys: &[&str] = if key == "owner" { &[key, &messages] } else { &[key, &messages, &members] };
            rows.extend(ui::group(title, [form(keys)]));
        }
        rows.extend(ui::group("More tags", [form(&["you", "picked", "custom_messages"])]));
        rows.extend(self.list_rows("tag_roles"));
        rows.extend(self.list_rows("tag_people"));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// A picker's list as rows of its own: each entry's picture and name,
    /// its tag's words and colour, and Remove; then the picker's pick and Add.
    fn list_rows(&self, what: &str) -> Vec<Value> {
        let looks = self.looks(what);
        let (caption, entries, picker_rows): (String, Vec<(String, String, String, String, bool)>, Vec<Value>) = if what == "tag_roles" {
            let list = &self.roles.roles.roles;
            (
                self.roles.labels.list.clone(),
                list.iter().map(|role| (role.id.clone(), role.icon.clone(), role.name.clone(), role.server_name.clone(), false)).collect(),
                self.roles.rows(""),
            )
        } else {
            let list = &self.people.people.people;
            (
                self.people.labels.list.clone(),
                list.iter()
                    .map(|person| {
                        let sub = if person.username.is_empty() { String::new() } else { format!("@{}", person.username) };
                        (person.id.clone(), person.avatar.clone(), person.name.clone(), sub, true)
                    })
                    .collect(),
                self.people.rows(""),
            )
        };
        let mut rows = Vec::new();
        let caption = if entries.is_empty() { caption } else { format!("{caption} \u{b7} {}", entries.len()) };
        rows.push(ui::row([ui::caption(&caption)]));
        let tone_names: Vec<&str> = TONES.iter().map(|(_, label)| *label).collect();
        for (index, (id, picture, name, sub, round)) in entries.iter().enumerate() {
            let look = looks.get(id).cloned().unwrap_or_default();
            rows.push(ui::row([ui::list_row(picture, name, sub, *round, [ui::ghost(&format!("{what}.remove.{index}"), "Remove")])]));
            rows.push(ui::row([
                ui::input(&format!("look.{what}.tag.{index}"), "Text on tag", &look.tag),
                ui::dropdown(&format!("look.{what}.tone.{index}"), "", &tone_names, tone_label(&look.tone)),
            ]));
        }
        // The picker's own rows after its caption and list (or its empty
        // line): the server, the pick and Add.
        rows.extend(picker_rows.into_iter().skip(1 + entries.len().max(1)));
        rows
    }

    /// A tag's words or colour typed on the page.
    fn set_look(&mut self, id: &str, value: &str) -> bool {
        let Some(rest) = id.strip_prefix("look.") else { return false };
        let mut parts = rest.splitn(3, '.');
        let (Some(what), Some(field), Some(index)) = (parts.next(), parts.next(), parts.next().and_then(|i| i.parse::<usize>().ok())) else {
            return false;
        };
        let entry = match what {
            "tag_roles" => self.roles.roles.roles.get(index).map(|role| role.id.clone()),
            "tag_people" => self.people.people.people.get(index).map(|person| person.id.clone()),
            _ => None,
        };
        let Some(entry) = entry else { return false };
        let mut looks = self.looks(what);
        let look = looks.entry(entry).or_insert_with(|| Look { tag: String::new(), tone: default_tone(what).to_owned() });
        match field {
            "tag" => look.tag = ui::clip(value, 16),
            "tone" => look.tone = tone_value(value).to_owned(),
            _ => return false,
        }
        self.host.put(&format!("{what}_looks"), &looks);
        true
    }

    /// People tagged from their menu. Its own key: the label setting is
    /// `picked`, and an ID set under that key was read as the label's store.
    fn menu_tagged(&self) -> BTreeSet<String> {
        self.host.get(MENU_TAGGED).unwrap_or_default()
    }

    /// The set once shared the `picked` key with the label; whatever sits
    /// there that is not the label's text cannot be trusted, so it goes.
    fn drop_old_picked(&mut self) {
        if matches!(self.host.get::<Value>("picked"), Some(Value::Array(_) | Value::Object(_))) {
            self.host.remove("picked");
        }
        // The label's old default was PICKED; the new one is TAGGED. A typed value stays.
        if matches!(self.host.setting("picked"), Some(Value::String(label)) if label == "PICKED") {
            self.host.set("picked", "TAGGED");
        }
    }

    /// New entries get a tag to start from: a role its name, a person the
    /// picked-from-menu tag; entries gone lose theirs.
    fn settle_looks(&mut self) {
        for what in ["tag_roles", "tag_people"] {
            let mut looks = self.looks(what);
            let before = looks.clone();
            let entries: Vec<(String, String)> = if what == "tag_roles" {
                self.roles.roles.roles.iter().map(|role| (role.id.clone(), role.name.to_uppercase())).collect()
            } else {
                self.people.people.people.iter().map(|person| (person.id.clone(), self.host.string("picked"))).collect()
            };
            looks.retain(|id, _| entries.iter().any(|(entry, _)| entry == id));
            for (id, name) in entries {
                looks.entry(id).or_insert_with(|| Look { tag: ui::clip(&name, 16), tone: default_tone(what).to_owned() });
            }
            if looks != before {
                self.host.put(&format!("{what}_looks"), &looks);
            }
        }
    }

    /// Once: the old typed-ID lists move into the pickers and their tags.
    fn migrate(&mut self) {
        settings::migrate(&mut self.host, "roles", "roles_rows", Some);
        settings::migrate(&mut self.host, "people", "people_rows", Some);
        for (old, what) in [("roles_rows", "tag_roles"), ("people_rows", "tag_people")] {
            let Some(Value::Array(rows)) = self.host.get::<Value>(old) else { continue };
            let mut looks = self.looks(what);
            for row in &rows {
                let id = row[if what == "tag_roles" { "role" } else { "id" }].as_str().unwrap_or_default().trim().to_owned();
                if id.is_empty() {
                    continue;
                }
                let look = Look {
                    tag: row["tag"].as_str().unwrap_or_default().to_owned(),
                    tone: row["tone"].as_str().filter(|tone| !tone.is_empty()).unwrap_or(default_tone(what)).to_owned(),
                };
                if what == "tag_roles" {
                    if !self.roles.roles.roles.iter().any(|role| role.id == id) {
                        self.roles.roles.roles.push(roles::Role { id: id.clone(), name: format!("Role {id}"), ..Default::default() });
                    }
                } else if !self.people.listed(&id) {
                    self.people.people.people.push(people::Person { id: id.clone(), name: format!("User {id}"), ..Default::default() });
                }
                looks.insert(id, look);
            }
            self.host.put(&format!("{what}_looks"), &looks);
            if what == "tag_roles" {
                let list = self.roles.roles.clone();
                self.host.put(what, &list);
            } else {
                let list = self.people.people.clone();
                self.host.put(what, &list);
            }
            self.host.put(old, &Value::Null);
        }
    }

    fn refresh_page(&mut self) {
        self.roles.refresh(&mut self.host);
        self.people.refresh(&mut self.host);
        self.draw_page();
    }

    fn changed(&mut self) {
        self.settle_looks();
        kit::redecorate_members();
        kit::redecorate();
        self.draw_page();
    }
}

fn default_tone(what: &str) -> &'static str {
    if what == "tag_roles" { "warning" } else { "success" }
}

impl Badge for Tags {
    fn member(&mut self, request: MemberRequest) -> Option<Value> {
        let member = Member {
            id: kit::text::discord_id(&request.member).unwrap_or(&request.member).to_owned(),
            own: request.own,
            bot: request.bot,
            owner: request.owner,
            bits: request.permission_bits(),
            roles: request.roles.clone(),
        };
        if self.members.len() >= MEMBERS {
            self.members.clear();
        }
        self.members.insert((request.server.clone(), member.id.clone()), member.clone());
        let (text, tone) = self.tag_for(&member, Place::Members)?;
        Some(json!({ "text": text, "tone": tone }))
    }
}

impl Decorate for Tags {
    fn decorate(&mut self, row: DecorateRequest) -> Option<Value> {
        let id = kit::text::person_id(&row.author).to_owned();
        let member = server_of(&row.room)
            .and_then(|server| self.members.get(&(server.to_owned(), id.clone())).cloned())
            .unwrap_or(Member { id, own: row.own, ..Member::default() });
        let (text, tone) = self.tag_for(&member, Place::Messages)?;
        Decoration::author([AuthorBadge::new(&text, kit::tone_or(&tone, "normal"))]).into_answer()
    }
}

impl Plugin for Tags {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now: a member row and a decoration are asked under a short deadline.
        self.host.read_all();
        self.roles.load(&self.host);
        self.people.load(&self.host);
        self.drop_old_picked();
        self.migrate();
        self.settle_looks();
        self.draw_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        if answers.touched() {
            kit::redecorate_members();
            kit::redecorate();
            redraw = true;
        }
        for (tag, answer) in &answers.replies {
            redraw |= self.roles.answered(tag, answer) | self.people.answered(tag, answer);
        }
        if redraw {
            self.draw_page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "tag" => {
                let id = kit::text::discord_id(&target).unwrap_or(&target).to_owned();
                let mut picked = self.menu_tagged();
                let tagged = !picked.remove(&id);
                if tagged {
                    picked.insert(id);
                }
                self.host.put(MENU_TAGGED, &picked);
                kit::redecorate_members();
                kit::redecorate();
                ui::toast(if tagged { "Tagged" } else { "Tag removed" });
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.refresh_page();
                } else if self.set_look(&id, &value) {
                    kit::redecorate_members();
                    kit::redecorate();
                } else if self.roles.input(&mut self.host, &id, &value) | self.people.input(&mut self.host, &id, &value) {
                    self.changed();
                } else if self.roles.take_redraw() | self.people.take_redraw() {
                    self.draw_page();
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Tags);
kit::export!(member_decorate: Tags);
kit::export!(decorate: Tags);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_fitting_tag_in_the_original_order() {
        let owner = Member { owner: true, bits: 8, ..Member::default() };
        assert_eq!(fitting(&owner), ["owner", "admin"]);
        assert_eq!(fitting(&Member { bits: 1 << 40, ..Member::default() }), ["chat_moderator"]);
        assert!(fitting(&Member { bits: 1024, ..Member::default() }).is_empty());
    }

    #[test]
    fn the_menu_set_has_its_own_key() {
        // The label setting is `picked`; the set must never live under it.
        assert_ne!(MENU_TAGGED, "picked");
        assert!(MANIFEST.contains("\"key\": \"picked\""));
        assert!(!MANIFEST.contains("\"key\": \"menu_tagged\""));
    }

    #[test]
    fn a_server_comes_from_a_channel_not_a_dm() {
        assert_eq!(server_of("discord:10:11"), Some("10"));
        assert_eq!(server_of("discord:@me:9"), None);
        assert_eq!(server_of("discord:9"), None);
    }

    #[test]
    fn every_setting_is_on_the_page_once() {
        // The six tags' keys are drawn on their cards; the two old lists are hidden.
        let mut drawn: Vec<String> = ["dont_show_for_bots", "ignore_myself", "you", "picked", "custom_messages"].map(str::to_owned).to_vec();
        for (key, _) in TAGS {
            drawn.extend([key.to_owned(), format!("{key}_messages")]);
            if key != "owner" {
                drawn.push(format!("{key}_members"));
            }
        }
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).unwrap();
        let mut keys: Vec<String> = manifest["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap().to_owned()).collect();
        keys.retain(|key| key != "roles" && key != "people");
        keys.sort();
        drawn.sort();
        assert_eq!(keys, drawn);
    }
}
