//! Show Me Your Name: one name made of a person's custom nickname, friend
//! nickname, server nickname, display name and username.
//!
//! Re-implemented from the behaviour of Vencord's, Equicord's and
//! BetterDiscord's ShowMeYourName (GPL-3.0); no code of any is used. Yapfast
//! asks the plugin once per (person, server) how someone looks, and the answer
//! is the composed name, which Yapfast draws wherever the settings say.

use std::collections::{BTreeMap, HashMap, HashSet};

use kit::{Host, Identify, IdentityRequest, Identity, Place, form, people, refresh_identity, text, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Equicord's default, and this port's.
pub const DEFAULT_TEMPLATE: &str = "{custom, friend, nick} [{display}] (@{user})";

/// The ready-made formats, as templates (`format`'s options).
pub fn preset(format: &str) -> Option<&'static str> {
    Some(match format {
        "everything" => DEFAULT_TEMPLATE,
        // Vencord's four modes; its friend-nickname switch is `friend_only_dms`.
        "user_nick" => "{user} ({custom, friend, nick, display})",
        "nick_user" => "{custom, friend, nick, display} ({user})",
        "user" => "{user}",
        "nick" => "{custom, friend, nick, display}",
        // BetterDiscord's: the name, then @username.
        "nick_at_user" => "{custom, friend, nick, display} (@{user})",
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Custom,
    Friend,
    Nick,
    Display,
    User,
}

impl Kind {
    fn parse(word: &str) -> Option<Kind> {
        Some(match word.trim().to_ascii_lowercase().as_str() {
            "custom" => Kind::Custom,
            "friend" => Kind::Friend,
            "nick" => Kind::Nick,
            "display" => Kind::Display,
            "user" => Kind::User,
            _ => return None,
        })
    }
}

/// One part of a template: the names to try, and the symbols around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub prefix: String,
    pub suffix: String,
    pub kinds: Vec<Kind>,
}

/// Up to three symbols or punctuation marks, as Equicord's `[\p{S}\p{P}]{1,3}`.
fn symbols(text: &str) -> bool {
    let count = text.chars().count();
    (1..=3).contains(&count) && text.chars().all(|c| !c.is_alphanumeric() && !c.is_whitespace() && !c.is_control())
}

/// Parses a template. The same rules as Equicord's: at most four parts split
/// at spaces (not inside braces), each with up to five names in braces and up
/// to three symbols before and after.
pub fn parse_template(template: &str) -> Result<Vec<Item>, String> {
    let mut tokens: Vec<String> = Vec::new();
    let (mut current, mut depth) = (String::new(), 0i32);
    for c in template.trim().chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if c.is_whitespace() && depth <= 0 {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    if tokens.is_empty() {
        return Err("The template is empty.".into());
    }
    if tokens.len() > 4 {
        return Err("A template has at most four parts.".into());
    }
    let mut items = Vec::new();
    for token in tokens {
        let (Some(open), Some(close)) = (token.find('{'), token.rfind('}')) else {
            return Err(format!("\"{token}\" has no name in braces, such as {{user}}."));
        };
        if close < open {
            return Err(format!("\"{token}\" has its braces the wrong way round."));
        }
        let (prefix, inner, suffix) = (&token[..open], &token[open + 1..close], &token[close + 1..]);
        if inner.contains('{') || inner.contains('}') {
            return Err(format!("\"{token}\" has braces inside braces."));
        }
        for (what, around) in [("before", prefix), ("after", suffix)] {
            if !around.is_empty() && !symbols(around) {
                return Err(format!("\"{token}\": only one to three symbols may stand {what} a name."));
            }
        }
        let mut kinds = Vec::new();
        for word in inner.split(',').map(str::trim).filter(|word| !word.is_empty()) {
            kinds.push(Kind::parse(word).ok_or_else(|| format!("\"{word}\" isn't a name: use custom, friend, nick, display or user."))?);
        }
        if kinds.is_empty() {
            return Err(format!("\"{token}\" has no name in its braces."));
        }
        if kinds.len() > 5 {
            return Err(format!("\"{token}\" has more than five names to fall back on."));
        }
        items.push(Item { prefix: prefix.to_owned(), suffix: suffix.to_owned(), kinds });
    }
    Ok(items)
}

/// The names one person has, each when they have it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    pub custom: Option<String>,
    pub friend: Option<String>,
    pub nick: Option<String>,
    pub display: Option<String>,
    pub user: Option<String>,
}

impl Names {
    fn get(&self, kind: Kind) -> Option<&str> {
        match kind {
            Kind::Custom => &self.custom,
            Kind::Friend => &self.friend,
            Kind::Nick => &self.nick,
            Kind::Display => &self.display,
            Kind::User => &self.user,
        }
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    }
}

/// What the name is made with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Make {
    pub remove_duplicates: bool,
    pub separator: String,
}

impl Default for Make {
    fn default() -> Self {
        Make { remove_duplicates: true, separator: " ".into() }
    }
}

#[derive(Clone, Debug)]
struct Out {
    kind: Kind,
    name: String,
    prefix: String,
    suffix: String,
}

/// The name for these parts and names: the first part's name as it is, the
/// rest after the separator with their symbols, as the original draws them.
/// `None` when no part has a name.
pub fn compose(items: &[Item], names: &Names, make: &Make) -> Option<String> {
    let mut outs: Vec<Option<Out>> = items
        .iter()
        .filter_map(|item| {
            item.kinds.iter().find_map(|kind| {
                names.get(*kind).map(|name| Out { kind: *kind, name: name.to_owned(), prefix: item.prefix.clone(), suffix: item.suffix.clone() })
            })
        })
        .map(Some)
        .collect();
    if outs.is_empty() {
        return None;
    }
    if make.remove_duplicates {
        // Back to front, the earlier name stays, unless the later one is the
        // username and there is more than one different name: then the
        // username stays and the earlier one goes (Equicord's rule).
        let mut different = HashSet::new();
        for out in outs.iter().flatten() {
            different.insert(out.name.to_lowercase());
        }
        let prioritise_user = different.len() > 1;
        for later in (1..outs.len()).rev() {
            for earlier in (0..later).rev() {
                let (Some(a), Some(b)) = (&outs[earlier], &outs[later]) else { continue };
                if a.name.to_lowercase() != b.name.to_lowercase() {
                    continue;
                }
                if b.kind == Kind::User && prioritise_user {
                    outs[earlier] = None;
                } else {
                    outs[later] = None;
                }
            }
        }
    }
    let mut left = outs.into_iter().flatten();
    let mut text = left.next()?.name;
    for out in left {
        text.push_str(&make.separator);
        text.push_str(&out.prefix);
        text.push_str(&out.name);
        text.push_str(&out.suffix);
    }
    Some(text)
}

/// A name cut to its first letter, as streamer mode cuts it.
pub fn cut(name: &str) -> String {
    name.chars().next().map(|first| format!("{first}...")).unwrap_or_default()
}

/// What `streamer` cuts: `usernames` the username and any name that is the
/// username, `all` every name.
fn hide(names: &mut Names, how: &str) {
    if how == "off" {
        return;
    }
    let user = names.user.clone().map(|user| user.to_lowercase());
    let cutting = |name: &mut Option<String>, is_user: bool| {
        if let Some(text) = name {
            if how == "all" || is_user || user.as_deref() == Some(text.to_lowercase().as_str()) {
                *text = cut(text);
            }
        }
    };
    cutting(&mut names.custom, false);
    cutting(&mut names.friend, false);
    cutting(&mut names.nick, false);
    cutting(&mut names.display, false);
    // The username last, so the others were compared with the whole one.
    cutting(&mut names.user, true);
}

fn separator(host: &Host) -> String {
    match host.string("separator").as_str() {
        "none" => "",
        "dot" => " \u{b7} ",
        "dash" => " - ",
        "bar" => " | ",
        "slash" => " / ",
        "comma" => ", ",
        "custom" => return host.string("separator_text"),
        _ => " ",
    }
    .to_owned()
}

/// The template the settings name.
fn template_of(host: &Host) -> String {
    let format = host.string("format");
    match preset(&format) {
        Some(template) => template.to_owned(),
        None => host.string("template"),
    }
}

/// Normal ids: a person is `discord:<id>` or the bare id, whichever Yapfast
/// says, so both compare equal.
fn norm(id: &str) -> String {
    text::discord_id(id).unwrap_or(id).to_owned()
}

/// What was learnt about a person that the identity question doesn't carry.
#[derive(Clone, Debug, Default)]
struct Known {
    username: Option<String>,
    friend: Option<String>,
}

/// A profile's names: the display name, and the nickname in the server asked.
type Profile = (Option<String>, Option<String>);

struct Smyn {
    host: Host,
    /// Custom nicknames by person, kept in storage `names`.
    names: BTreeMap<String, String>,
    /// People with a custom nickname, by name and picture.
    named: people::Picker,
    known: HashMap<String, Known>,
    /// People whose username isn't known yet, by id as Yapfast says it.
    wanted: HashMap<String, String>,
    /// People `people.get` was asked about.
    tried: HashSet<String>,
    profiles: HashMap<(String, String), Profile>,
    profiling: HashSet<(String, String)>,
    /// Identity questions answered, and the count when the member list was
    /// last asked for.
    asked: u64,
    members_at: Option<u64>,
    members_out: bool,
    /// Whom the open dialog gives a nickname, and what it holds so far.
    editing: Option<(String, String)>,
    /// That person's name and picture, as `people.get` answered.
    who: Option<(String, String)>,
}

impl Default for Smyn {
    fn default() -> Self {
        Smyn {
            host: Host::default(),
            names: BTreeMap::new(),
            named: people::Picker::named("named")
                .labels(people::Labels {
                    list: "Custom nicknames".into(),
                    add: "Give someone a nickname".into(),
                    empty_except: "Nobody yet. Pick someone below, or choose Set SMYN nickname in a person's menu.".into(),
                    ..people::Labels::default()
                })
                .fixed(false),
            known: HashMap::new(),
            wanted: HashMap::new(),
            tried: HashSet::new(),
            profiles: HashMap::new(),
            profiling: HashSet::new(),
            asked: 0,
            members_at: None,
            members_out: false,
            editing: None,
            who: None,
        }
    }
}

/// The most a cache keeps before it starts again.
const MOST: usize = 2000;
/// Identity questions between two asks for the member list.
const MEMBERS_EVERY: u64 = 25;
/// The longest custom nickname, as the original's field.
const NICKNAME: usize = 32;

impl Smyn {
    fn places(&self) -> Vec<Place> {
        [
            ("messages", Place::Message),
            ("mentions", Place::Mention),
            ("member_list", Place::MemberList),
            ("voice", Place::Voice),
            ("typing", Place::Typing),
            ("profiles", Place::Profile),
        ]
        .into_iter()
        .filter(|(key, _)| self.host.boolean(key))
        .map(|(_, place)| place)
        .collect()
    }

    fn skipped(&self, person: &str) -> bool {
        let id = norm(person);
        match self.host.setting("skip_people") {
            Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).any(|skipped| norm(skipped) == id),
            Some(Value::String(one)) => !one.is_empty() && norm(&one) == id,
            _ => false,
        }
    }

    fn make(&self) -> Make {
        Make { remove_duplicates: self.host.boolean("remove_duplicates"), separator: separator(&self.host) }
    }

    /// Needs a username that the question didn't carry: asks for it, at a
    /// price of one member-list read per 25 questions and one `people.get`
    /// per person (both in this app's memory, no network).
    fn want(&mut self, person: &str) {
        let id = norm(person);
        if self.wanted.contains_key(&id) {
            return;
        }
        if self.wanted.len() > MOST {
            self.wanted.clear();
        }
        self.wanted.insert(id, person.to_owned());
        self.ask_members();
    }

    fn ask_members(&mut self) {
        if self.members_out || self.members_at.is_some_and(|at| self.asked < at + MEMBERS_EVERY) {
            return;
        }
        self.members_at = Some(self.asked);
        if let Some(answer) = self.host.ask(method::PEOPLE_MEMBERS, json!({}), "members") {
            self.members_answered(&answer);
        } else {
            self.members_out = true;
        }
    }

    /// The open conversation's members: for each, the username
    /// (`display_name` there), which the question lacks for an author.
    fn members_answered(&mut self, answer: &HostReturn) {
        self.members_out = false;
        let HostReturn::Ok(Value::Array(list)) = answer else { return };
        if self.known.len() > MOST {
            self.known.clear();
        }
        let mut learnt = false;
        for member in list {
            let Some(id) = member["id"].as_str() else { continue };
            let id = norm(id);
            if let Some(user) = member["display_name"].as_str().filter(|user| !user.is_empty()) {
                self.known.entry(id.clone()).or_default().username = Some(user.to_owned());
            }
            learnt |= self.wanted.remove(&id).is_some();
        }
        // Whoever the list lacks may be a friend or the account itself: one
        // `people.get` each.
        let left: Vec<(String, String)> = self.wanted.iter().map(|(id, person)| (id.clone(), person.clone())).collect();
        for (id, person) in left {
            if self.tried.insert(id.clone()) {
                if let Some(answer) = self.host.ask(method::PEOPLE_GET, json!({ "person": person }), &format!("get {person}")) {
                    self.get_answered(&person, &answer);
                }
            }
        }
        if learnt {
            refresh_identity(None);
        }
    }

    /// `people.get` for someone outside the member list: the account's own
    /// answer has the username in `display_name`; a friend's has the
    /// nickname.
    fn get_answered(&mut self, person: &str, answer: &HostReturn) {
        let HostReturn::Ok(found) = answer else { return };
        let Some(shown) = found["display_name"].as_str().filter(|shown| !shown.is_empty()) else { return };
        let id = norm(person);
        let known = self.known.entry(id.clone()).or_default();
        if found["own"].as_bool().unwrap_or(false) {
            known.username = Some(shown.to_owned());
        } else {
            known.friend = Some(shown.to_owned());
        }
        self.wanted.remove(&id);
        refresh_identity(Some(person));
    }

    fn profile_wanted(&mut self, person: &str, server: &str) {
        let key = (norm(person), norm(server));
        if self.profiles.contains_key(&key) || !self.profiling.insert(key) {
            return;
        }
        if let Some(answer) = self.host.ask(method::PEOPLE_PROFILE, json!({ "person": person, "server": server }), &format!("profile {server} {person}")) {
            self.profile_answered(person, server, &answer);
        }
    }

    fn profile_answered(&mut self, person: &str, server: &str, answer: &HostReturn) {
        let key = (norm(person), norm(server));
        self.profiling.remove(&key);
        let HostReturn::Ok(profile) = answer else { return };
        if !profile.is_object() {
            return;
        }
        let name = profile["name"].as_str().filter(|name| !name.is_empty()).map(str::to_owned);
        let nick = profile["mutual_servers"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|entry| entry["id"].as_str().is_some_and(|id| norm(id) == norm(server)))
            .and_then(|entry| entry["nick"].as_str())
            .filter(|nick| !nick.is_empty())
            .map(str::to_owned);
        if self.profiles.len() > MOST {
            self.profiles.clear();
        }
        self.profiles.insert(key, (name, nick));
        refresh_identity(Some(person));
    }

    /// The names of one question.
    fn names_of(&mut self, request: &IdentityRequest) -> Names {
        let id = norm(&request.person);
        let in_guild = request.server.is_some();
        let shown = Some(request.name.trim().to_owned()).filter(|name| !name.is_empty());
        let mut user = request.username.clone().filter(|user| !user.is_empty()).or_else(|| self.known.get(&id).and_then(|known| known.username.clone()));
        if user.is_none() {
            self.want(&request.person);
            // An answer that came at once is used now.
            user = self.known.get(&id).and_then(|known| known.username.clone());
        }
        let (mut display, mut nick) = (shown.clone(), if in_guild { shown } else { None });
        if self.host.boolean("split_names")
            && let Some(server) = &request.server
        {
            if !self.profiles.contains_key(&(id.clone(), norm(server))) {
                self.profile_wanted(&request.person, server);
            }
            if let Some((name, server_nick)) = self.profiles.get(&(id.clone(), norm(server))).cloned() {
                display = name.or(display);
                nick = server_nick;
            }
        }
        let friend = self.known.get(&id).and_then(|known| known.friend.clone()).filter(|_| !(in_guild && self.host.boolean("friend_only_dms")));
        let custom = self.names.get(&id).cloned().filter(|_| !(in_guild && self.host.boolean("custom_only_dms")));
        Names { custom, friend, nick, display, user }
    }
}

impl Identify for Smyn {
    fn identity(&mut self, request: IdentityRequest) -> Option<Value> {
        self.asked += 1;
        self.named.seen(&norm(&request.person), request.name.trim(), "");
        if (request.own && !self.host.boolean("own")) || self.skipped(&request.person) {
            return None;
        }
        let places = self.places();
        if places.is_empty() {
            return None;
        }
        let items = parse_template(&template_of(&self.host)).or_else(|_| parse_template(DEFAULT_TEMPLATE)).ok()?;
        let mut names = self.names_of(&request);
        hide(&mut names, &self.host.string("streamer"));
        let name = compose(&items, &names, &self.make())?;
        if name == request.name {
            return None;
        }
        Identity::default().name(&ui::clip(&name, 64)).places(places).into_answer()
    }
}

impl Smyn {
    /// The sample the page previews the format on.
    fn preview(&self) -> Vec<Value> {
        let template = template_of(&self.host);
        let sample = Names {
            custom: None,
            friend: None,
            nick: Some("Ada".into()),
            display: Some("Ada Lovelace".into()),
            user: Some("ada_l".into()),
        };
        let mut rows = vec![ui::row([ui::caption("Preview")])];
        match parse_template(&template) {
            Ok(items) => {
                let shown = compose(&items, &sample, &self.make()).unwrap_or_default();
                rows.push(ui::row([ui::text(&shown)]));
                rows.push(ui::row([ui::muted("For someone with the nickname Ada, the display name Ada Lovelace, and the username ada_l.")]));
            }
            Err(why) => {
                rows.push(ui::row([ui::toned(ui::icon_text("bell", &format!("{why} The default template is used.")), "warning")]));
            }
        }
        rows
    }

    fn draw_page(&self) {
        let mut rows = form::sections(&[("Format", &["format", "template", "separator", "separator_text", "remove_duplicates", "split_names"])]);
        rows.extend(self.preview());
        rows.extend(form::sections(&[
            ("Where it shows", &["messages", "mentions", "member_list", "voice", "typing", "profiles"]),
            ("Whose names", &["own", "friend_only_dms", "custom_only_dms", "skip_people"]),
            ("Streamer mode", &["streamer"]),
        ]));
        let listed = &self.named.people.people;
        let caption = if listed.is_empty() { "Custom nicknames".to_owned() } else { format!("Custom nicknames \u{b7} {}", listed.len()) };
        rows.push(ui::row([ui::caption(&caption)]));
        if listed.is_empty() {
            rows.push(ui::row([ui::muted(&self.named.labels.empty_except)]));
        }
        for (index, person) in listed.iter().enumerate() {
            let nickname = self.names.get(&norm(&person.id)).cloned().unwrap_or_default();
            rows.push(ui::row([ui::list_row(&person.avatar, &person.name, &nickname, true, [
                ui::ghost(&format!("open.{index}"), "Edit"),
                ui::ghost(&format!("named.remove.{index}"), "Remove"),
            ])]));
        }
        // The picker's own rows after its list: the search, the pick and Add.
        let skip = 1 + listed.len().max(1);
        rows.extend(self.named.rows("").into_iter().skip(skip));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// Keeps the list of named people and the nicknames the same people.
    fn settle(&mut self) {
        self.names = self.host.get("names").unwrap_or_default();
        let names = &self.names;
        self.named.people.people.retain(|person| names.contains_key(&norm(&person.id)));
        for id in self.names.keys() {
            if !self.named.listed(id) {
                self.named.people.people.push(people::Person { id: id.clone(), name: format!("User {id}"), ..Default::default() });
            }
        }
        let list = self.named.people.clone();
        self.host.put("named", &list);
    }

    /// The nickname window for `person`.
    fn open(&mut self, person: String) {
        let current = self.names.get(&norm(&person)).cloned().unwrap_or_default();
        self.who = None;
        if let Some(answer) = self.host.ask(method::PEOPLE_GET, json!({ "person": person }), "who") {
            self.who_answered(&answer);
        }
        self.editing = Some((person, current));
        self.draw_dialog();
    }

    fn who_answered(&mut self, answer: &HostReturn) {
        let HostReturn::Ok(found) = answer else { return };
        let name = found["name"].as_str().filter(|name| !name.is_empty()).or(found["display_name"].as_str()).unwrap_or_default();
        if name.is_empty() {
            return;
        }
        let avatar = found["avatar"].as_str().filter(|avatar| avatar.starts_with("https://")).unwrap_or_default();
        self.who = Some((name.to_owned(), avatar.to_owned()));
    }

    /// The original's window: its title, what the nickname is for, the field
    /// with their name in it, Reset and Save.
    fn draw_dialog(&self) {
        let Some((person, value)) = &self.editing else { return };
        let placeholder = self.who.as_ref().map(|(name, _)| name.clone()).unwrap_or_else(|| format!("User {}", norm(person)));
        let mut rows = vec![ui::row([ui::title("SMYN Nickname")])];
        rows.push(ui::row([ui::muted("A nickname only you see. Show it with {custom} in the template.")]));
        rows.extend(ui::group("SMYN Nickname", [ui::row([ui::input("name", &ui::clip(&placeholder, 64), value)])]));
        rows.push(ui::end_buttons([ui::danger("reset", "Reset SMYN nickname"), ui::primary("save", "Save")]));
        ui::dialog(ui::tree(rows));
    }

    /// Saved or reset: stores, lists or unlists the person, and asks again.
    fn finish(&mut self, save: bool) {
        let Some((person, value)) = self.editing.take() else { return };
        let id = norm(&person);
        let value = value.trim().chars().take(NICKNAME).collect::<String>();
        let saved = save && !value.is_empty();
        if saved {
            self.names.insert(id.clone(), value);
        } else {
            self.names.remove(&id);
        }
        self.host.put("names", &self.names);
        let who = self.who.take();
        if saved {
            let (name, avatar) = who.clone().unwrap_or_default();
            match self.named.people.people.iter_mut().find(|listed| norm(&listed.id) == id) {
                Some(listed) => {
                    if !name.is_empty() {
                        listed.name = name;
                    }
                    if !avatar.is_empty() {
                        listed.avatar = avatar;
                    }
                }
                None => self.named.people.people.push(people::Person { id: id.clone(), name: if name.is_empty() { format!("User {id}") } else { name }, avatar, ..Default::default() }),
            }
            let list = self.named.people.clone();
            self.host.put("named", &list);
        } else {
            self.named.remove(&mut self.host, &id);
        }
        ui::clear_slot("dialog");
        refresh_identity(Some(&person));
        self.draw_page();
        let name = who.map(|(name, _)| name).unwrap_or_else(|| "them".to_owned());
        if saved {
            ui::toast_icon(&format!("Saved your nickname for {name}"), "check");
        } else {
            ui::toast_icon(&format!("Reset your nickname for {name}"), "id");
        }
    }
}

impl Plugin for Smyn {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms identity.
        self.host.read_all();
        self.named.load(&self.host);
        self.settle();
        self.draw_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            refresh_identity(None);
            self.draw_page();
        }
        for (tag, answer) in &answers.replies {
            if self.named.answered(tag, answer) {
                self.draw_page();
            } else if tag == "members" {
                self.members_answered(answer);
            } else if tag == "who" {
                self.who_answered(answer);
                if self.editing.is_some() {
                    self.draw_dialog();
                }
            } else if let Some(person) = tag.strip_prefix("get ") {
                self.get_answered(person, answer);
            } else if let Some(rest) = tag.strip_prefix("profile ")
                && let Some((server, person)) = rest.split_once(' ')
            {
                self.profile_answered(person, server, answer);
            }
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "nickname" => self.open(target),
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.named.refresh(&mut self.host);
                    self.draw_page();
                } else if let Some(index) = id.strip_prefix("open.").and_then(|index| index.parse::<usize>().ok()) {
                    if let Some(person) = self.named.people.people.get(index).map(|person| person.id.clone()) {
                        self.open(person);
                    }
                } else {
                    let before: Vec<String> = self.named.people.people.iter().map(|person| person.id.clone()).collect();
                    if self.named.input(&mut self.host, &id, &value) {
                        let now: Vec<String> = self.named.people.people.iter().map(|person| person.id.clone()).collect();
                        if let Some(added) = now.iter().find(|id| !before.contains(id)).cloned() {
                            // Listed once saved: the window opens for them.
                            self.named.remove(&mut self.host, &added);
                            self.open(added);
                        } else {
                            let keep: HashSet<String> = now.iter().map(|id| norm(id)).collect();
                            let before = self.names.len();
                            self.names.retain(|person, _| keep.contains(person));
                            if self.names.len() != before {
                                self.host.put("names", &self.names);
                                refresh_identity(None);
                            }
                            self.draw_page();
                        }
                    } else if self.named.take_redraw() {
                        self.draw_page();
                    }
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "dialog" => match id.as_str() {
                "name" => {
                    if let Some((_, current)) = self.editing.as_mut() {
                        *current = value;
                    }
                }
                "save" => self.finish(true),
                "reset" => self.finish(false),
                _ => {}
            },
            Input::Dismissed { slot } if slot == "dialog" => {
                self.editing = None;
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Smyn);
kit::export!(identity: Smyn);

#[cfg(test)]
mod tests {
    use super::*;

    fn names(custom: Option<&str>, friend: Option<&str>, nick: Option<&str>, display: Option<&str>, user: Option<&str>) -> Names {
        let own = |name: Option<&str>| name.map(str::to_owned);
        Names { custom: own(custom), friend: own(friend), nick: own(nick), display: own(display), user: own(user) }
    }

    fn made(template: &str, names: &Names) -> Option<String> {
        compose(&parse_template(template).unwrap(), names, &Make::default())
    }

    #[test]
    fn the_default_template_is_equicords() {
        let all = names(None, None, Some("Ada"), Some("Ada Lovelace"), Some("ada_l"));
        assert_eq!(made(DEFAULT_TEMPLATE, &all).unwrap(), "Ada [Ada Lovelace] (@ada_l)");
        // The first part's name has no symbols; a later one has.
        let no_nick = names(None, None, None, Some("Ada Lovelace"), Some("ada"));
        assert_eq!(made(DEFAULT_TEMPLATE, &no_nick).unwrap(), "Ada Lovelace (@ada)");
        // Custom, then friend, then nick: the first that exists.
        let custom = names(Some("Boss"), Some("Addie"), Some("Ada"), None, Some("ada"));
        assert_eq!(made(DEFAULT_TEMPLATE, &custom).unwrap(), "Boss (@ada)");
        let friend = names(None, Some("Addie"), Some("Ada"), None, Some("ada"));
        assert_eq!(made(DEFAULT_TEMPLATE, &friend).unwrap(), "Addie (@ada)");
    }

    #[test]
    fn repeated_names_are_left_out() {
        let same = names(None, None, Some("Ada"), Some("ada"), Some("Ada"));
        assert_eq!(made(DEFAULT_TEMPLATE, &same).unwrap(), "Ada");
        // The username wins over an earlier equal name when others differ.
        let user_wins = names(None, None, Some("Ada"), Some("Ada Lovelace"), Some("ada"));
        assert_eq!(made("{nick} {display} (@{user})", &user_wins).unwrap(), "Ada Lovelace (@ada)", "the nickname is the username in other case");
        let off = Make { remove_duplicates: false, ..Make::default() };
        let items = parse_template("{nick} [{display}]").unwrap();
        assert_eq!(compose(&items, &names(None, None, Some("Ada"), Some("Ada"), None), &off).unwrap(), "Ada [Ada]");
        assert_eq!(compose(&items, &names(None, None, Some("Ada"), Some("Ada"), None), &Make::default()).unwrap(), "Ada");
    }

    #[test]
    fn the_ready_made_formats() {
        let all = names(None, None, Some("Ada"), Some("Ada Lovelace"), Some("ada_l"));
        let show = |key: &str| made(preset(key).unwrap(), &all).unwrap();
        assert_eq!(show("user_nick"), "ada_l (Ada)");
        assert_eq!(show("nick_user"), "Ada (ada_l)");
        assert_eq!(show("nick_at_user"), "Ada (@ada_l)");
        assert_eq!(show("user"), "ada_l");
        assert_eq!(show("nick"), "Ada");
        assert_eq!(preset("custom"), None);
        // Vencord: a person whose nick is their username shows once.
        let plain = names(None, None, Some("ada"), None, Some("ada"));
        assert_eq!(made(preset("nick_user").unwrap(), &plain).unwrap(), "ada");
    }

    #[test]
    fn the_separator_goes_between_names() {
        let all = names(None, None, Some("Ada"), Some("Ada Lovelace"), Some("ada_l"));
        let items = parse_template("{nick} {display} {user}").unwrap();
        let dot = Make { separator: " \u{b7} ".into(), ..Make::default() };
        assert_eq!(compose(&items, &all, &dot).unwrap(), "Ada \u{b7} Ada Lovelace \u{b7} ada_l");
        let none = Make { separator: String::new(), ..Make::default() };
        assert_eq!(compose(&parse_template("{nick} ({user})").unwrap(), &all, &none).unwrap(), "Ada(ada_l)");
    }

    #[test]
    fn nothing_to_show_is_none() {
        assert_eq!(made("{custom}", &Names::default()), None);
        assert_eq!(made("{custom} {friend}", &names(None, None, Some("x"), None, None)), None);
        assert_eq!(made("{user}", &names(None, None, None, None, Some("  "))), None);
    }

    #[test]
    fn templates_are_checked_as_equicords() {
        assert!(parse_template("{custom, friend, nick} [{display}] (@{user})").is_ok());
        assert!(parse_template("{USER}").is_ok(), "names in any case");
        assert!(parse_template("{user} {user} {user} {user}").is_ok());
        assert!(parse_template("{user} {user} {user} {user} {user}").is_err(), "five parts");
        assert!(parse_template("").is_err());
        assert!(parse_template("user").is_err(), "no braces");
        assert!(parse_template("{boss}").is_err(), "unknown name");
        assert!(parse_template("{}").is_err());
        assert!(parse_template("abc{user}").is_err(), "letters aren't symbols");
        assert!(parse_template("((((]{user}").is_err(), "four symbols");
        assert!(parse_template("{custom,friend,nick,display,user}").is_ok());
        assert!(parse_template("{custom,friend,nick,display,user,user}").is_err(), "six names");
        let items = parse_template("[{display}] (@{user})").unwrap();
        assert_eq!(items[0], Item { prefix: "[".into(), suffix: "]".into(), kinds: vec![Kind::Display] });
        assert_eq!(items[1], Item { prefix: "(@".into(), suffix: ")".into(), kinds: vec![Kind::User] });
    }

    #[test]
    fn streamer_mode_cuts_names() {
        let mut all = names(Some("Boss"), None, Some("Ada"), Some("ada"), Some("ada"));
        hide(&mut all, "usernames");
        assert_eq!(all.user.as_deref(), Some("a..."));
        assert_eq!(all.display.as_deref(), Some("a..."), "a name that is the username");
        assert_eq!(all.nick.as_deref(), Some("A..."), "a nickname equal to it, in other case");
        assert_eq!(all.custom.as_deref(), Some("Boss"));
        let mut every = names(Some("Boss"), Some("Addie"), Some("Ada"), Some("Ada Lovelace"), Some("ada"));
        hide(&mut every, "all");
        assert_eq!(every.custom.as_deref(), Some("B..."));
        assert_eq!(every.display.as_deref(), Some("A..."));
        let mut off = names(Some("Boss"), None, None, None, Some("ada"));
        hide(&mut off, "off");
        assert_eq!(off.user.as_deref(), Some("ada"));
        assert_eq!(cut(""), "");
    }

    #[test]
    fn every_setting_is_on_the_page() {
        let sections: &[(&str, &[&str])] = &[
            ("Format", &["format", "template", "separator", "separator_text", "remove_duplicates", "split_names"]),
            ("Where", &["messages", "mentions", "member_list", "voice", "typing", "profiles"]),
            ("Whose", &["own", "friend_only_dms", "custom_only_dms", "skip_people"]),
            ("Streamer", &["streamer"]),
        ];
        assert_eq!(form::missing(MANIFEST, sections), Vec::<String>::new());
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).unwrap();
        for format in manifest["settings"][0]["options"].as_array().unwrap() {
            let value = format["value"].as_str().unwrap();
            if value != "custom" {
                assert!(parse_template(preset(value).unwrap()).is_ok(), "{value}");
            }
        }
        assert!(parse_template(manifest["settings"][1]["default"].as_str().unwrap()).is_ok());
    }
}
