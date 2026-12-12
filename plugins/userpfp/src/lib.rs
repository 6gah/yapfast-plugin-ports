//! UserPFP: custom avatars from the shared UserPFP database and a list of the
//! person's own.
//!
//! Re-implemented from the behaviour of Equicord's UserPFP (GPL-3.0); no code
//! of it is used. The database is a JSON file of user id to picture address;
//! it is fetched now and then, kept in a compact form, and each person's
//! avatar is answered from it.

use std::collections::BTreeMap;

use kit::{Host, IdentityRequest, Identify, field, people, settings, text, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const DATABASE: &str = "https://userpfp.github.io/UserPFP/source/data.json";
const IMAGES: &str = "https://raw.githubusercontent.com/UserPFP/img/main/Avatars/";
/// The original's about buttons.
const SERVER: &str = "https://discord.gg/userpfp-1129784704267210844";
const SUPPORT: &str = "https://ko-fi.com/coolesding";

struct Pfp {
    host: Host,
    db: Option<BTreeMap<String, String>>,
    fetching: bool,
    /// The person the Custom Avatar window edits, and the address typed.
    editing: Option<(String, String)>,
    /// Their avatar as Discord has it, for the window's Original.
    original: String,
    /// Their name, for the preview's initials.
    who: String,
    /// The people with an avatar of your own, by name with their picture
    /// (the addresses are in storage `local`).
    avatars: people::Picker,
}

impl Default for Pfp {
    fn default() -> Self {
        Pfp {
            host: Host::default(),
            db: None,
            fetching: false,
            editing: None,
            original: String::new(),
            who: String::new(),
            avatars: people::Picker::named("avatars")
                .labels(people::Labels {
                    list: "Avatars of your own".into(),
                    add: "Set an avatar for".into(),
                    empty_except: "Nobody yet. Pick someone below, or choose Set avatar in a person's menu.".into(),
                    ..people::Labels::default()
                })
                .fixed(false),
        }
    }
}

/// An address as kept: just the extension for the database's usual shape.
pub fn pack(id: &str, url: &str) -> String {
    let usual = url.strip_prefix(IMAGES).and_then(|rest| rest.split_once('/')).and_then(|(first, rest)| {
        let name = rest.strip_prefix(id)?.strip_prefix('.')?;
        (id.starts_with(first) && !name.is_empty() && !name.contains('/') && !name.contains('?')).then(|| name.to_owned())
    });
    usual.unwrap_or_else(|| url.to_owned())
}

/// The address a packed entry stands for.
pub fn unpack(id: &str, packed: &str) -> String {
    if packed.starts_with("https://") {
        packed.to_owned()
    } else {
        format!("{IMAGES}{}/{id}.{packed}", &id[..1])
    }
}

/// The database's JSON, packed.
pub fn read_database(body: &[u8]) -> Option<BTreeMap<String, String>> {
    let value: Value = json::from_slice(body).ok()?;
    let avatars = value["avatars"].as_object()?;
    Some(
        avatars
            .iter()
            .filter(|(id, url)| text::is_snowflake(id) && url.as_str().is_some_and(|u| u.starts_with("https://")))
            .map(|(id, url)| (id.clone(), pack(id, url.as_str().unwrap_or_default())))
            .collect(),
    )
}

impl Pfp {
    fn db(&mut self) -> &BTreeMap<String, String> {
        if self.db.is_none() {
            self.db = Some(self.host.get("db").unwrap_or_default());
        }
        self.db.as_ref().expect("loaded above")
    }

    fn mine(&self, id: &str) -> Option<String> {
        let local: BTreeMap<String, String> = self.host.get("local").unwrap_or_default();
        if let Some(url) = local.get(id).filter(|url| url.starts_with("https://")) {
            return Some(url.clone());
        }
        // The old typed list, until its rows have moved into `local`.
        self.host
            .rows("mine")
            .iter()
            .find(|row| text::discord_id(&field(row, "person")) == Some(id))
            .map(|row| field(row, "url"))
            .filter(|url| url.starts_with("https://"))
    }

    fn maybe_fetch(&mut self) {
        if self.fetching || !self.host.boolean("database") {
            return;
        }
        let at: u64 = self.host.get("db_at").unwrap_or(0);
        let now = kit::now_ms();
        let every = self.host.integer("hours").max(1) as u64 * 3_600_000;
        if now == 0 || (at != 0 && now.saturating_sub(at) < every) {
            return;
        }
        self.fetching = true;
        let chosen = self.host.string("database_url");
        let url = if chosen.trim().starts_with("https://") { chosen.trim() } else { DATABASE };
        let request = yapfast_pdk::http::HttpRequest::get(url);
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, &request, "db") {
            self.arrived(answer);
        }
    }

    fn arrived(&mut self, answer: HostReturn) {
        self.fetching = false;
        let HostReturn::Ok(value) = answer else { return };
        let Ok(response) = json::from_value::<yapfast_pdk::http::HttpResponse>(value) else { return };
        if response.status != 200 {
            log::warn(format!("UserPFP: the database answered {}", response.status));
            return;
        }
        let body = match response.body() {
            Some(body) => body,
            None => match yapfast_pdk::http::body(&response) {
                Ok(body) => body,
                Err(error) => {
                    log::warn(format!("UserPFP: {error}"));
                    return;
                }
            },
        };
        let Some(db) = read_database(&body) else {
            log::warn("UserPFP: the database made no sense");
            return;
        };
        self.host.put("db", &db);
        self.host.put("db_at", &kit::now_ms());
        self.db = Some(db);
        kit::refresh_identity(None);
    }
}

/// Discord's default avatar for an ID, as its clients draw a person without one.
pub fn default_avatar(person: &str) -> String {
    let id: u64 = person.parse().unwrap_or(0);
    format!("https://cdn.discordapp.com/embed/avatars/{}.png", (id >> 22) % 6)
}

impl Pfp {
    /// The original's Custom Avatar window: Original → Local, the address
    /// under "Enter PNG/GIF URL", and Delete (when one is set) and Save.
    fn draw_dialog(&self) {
        let Some((id, url)) = &self.editing else { return };
        let set = self.host.get::<BTreeMap<String, String>>("local").unwrap_or_default().contains_key(id);
        // Yapfast shows pictures from Discord's CDN without asking; another
        // host's picture is shown on the profile once saved.
        let cdn = |src: &str| ["https://cdn.discordapp.com/", "https://media.discordapp.net/"].iter().any(|cdn| src.starts_with(cdn));
        let local = self.mine(id).unwrap_or_default();
        let local = if cdn(&local) { local } else if local.is_empty() { self.original.clone() } else { String::new() };
        // Their avatar, or Discord's default one for their ID until (or
        // unless) Yapfast knows it.
        let original = if self.original.is_empty() { default_avatar(id) } else { self.original.clone() };
        let local = if local.is_empty() && self.mine(id).is_none() { original.clone() } else { local };
        // The original's preview: two 80 px round avatars side by side, an
        // arrow between, each labelled in capitals under it, Local ringed.
        // A tile's initial comes from its text, so that is the person's name (Ada -> "A"), as in
        // every other avatar; ORIGINAL and LOCAL are captions under the pair.
        let who = if self.who.is_empty() { id.as_str() } else { self.who.as_str() };
        let preview = |src: &str, ringed: bool| {
            // ylint-ok before/after preview tiles of the picture itself, about Discord's profile-editor avatar preview size
            json!({ "kind": "tile", "src": src, "text": who, "round": true, "width": 96, "height": 80, "selected": ringed })
        };
        let mut pair = ui::row([preview(&original, false), ui::heading("→"), preview(&local, true)]);
        pair["center"] = json!(true);
        let mut labels = ui::row([ui::caption("ORIGINAL"), ui::caption("→"), ui::caption("LOCAL")]);
        labels["center"] = json!(true);
        let mut rows = vec![ui::row([ui::title("Custom Avatar")]), pair, labels];
        rows.push(ui::row([ui::caption("Enter PNG/GIF URL")]));
        rows.push(ui::row([ui::input("url", "https://example.com/image.png", url)]));
        let mut buttons = Vec::new();
        if set {
            buttons.push(ui::danger("delete", "Delete"));
        }
        buttons.push(ui::primary("save", "Save"));
        rows.push(ui::end_buttons(buttons));
        ui::dialog(ui::tree(rows));
    }

    fn person_answered(&mut self, answer: &HostReturn) {
        if let HostReturn::Ok(person) = answer {
            self.who = person["display_name"].as_str().or_else(|| person["name"].as_str()).unwrap_or_default().to_owned();
            self.original = person["avatar"].as_str().filter(|avatar| avatar.starts_with("https://")).unwrap_or_default().to_owned();
        }
    }
}

impl Pfp {
    /// The plugin's page: the original's about notice and buttons, the
    /// settings, then the people with avatars of your own.
    fn draw_page(&self) {
        let mut rows = vec![
            ui::row([ui::muted("Using the set avatar feature is local only meaning only you see it change.")]),
            ui::end_buttons([ui::link_button("join", "Join UserPFP server"), ui::secondary("support", "Support UserPFP here")]),
        ];
        rows.extend(ui::group("Database", [ui::row([ui::settings_form(&["database", "hours", "own"])])]));
        rows.extend(self.avatars.rows("Used before the database. Pick a person to give them an avatar; Remove takes it away."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// Once: the old typed-ID list's rows join your avatars; then the
    /// picker lists exactly the people who have one.
    fn settle_avatars(&mut self) {
        settings::migrate(&mut self.host, "mine", "mine_rows", Some);
        let mut local: BTreeMap<String, String> = self.host.get("local").unwrap_or_default();
        let mut changed = false;
        if let Some(Value::Array(rows)) = self.host.get::<Value>("mine_rows") {
            for row in &rows {
                let person = row["person"].as_str().unwrap_or_default();
                let url = row["url"].as_str().unwrap_or_default().trim();
                if let Some(id) = text::discord_id(person.trim())
                    && url.starts_with("https://")
                {
                    local.entry(id.to_owned()).or_insert_with(|| url.to_owned());
                }
            }
            self.host.put("local", &local);
            self.host.put("mine_rows", &Value::Null);
            changed = true;
        }
        let before = self.avatars.people.people.len();
        self.avatars.people.people.retain(|person| local.contains_key(&person.id));
        for id in local.keys() {
            if !self.avatars.listed(id) {
                self.avatars.people.people.push(people::Person { id: id.clone(), name: format!("User {id}"), ..Default::default() });
                changed = true;
            }
        }
        if changed || before != self.avatars.people.people.len() {
            let list = self.avatars.people.clone();
            self.host.put("avatars", &list);
        }
    }

    /// The Custom Avatar window for `id`.
    fn edit(&mut self, id: String) {
        self.original.clear();
        self.who.clear();
        if let Some(answer) = self.host.ask(method::PEOPLE_GET, json!({ "person": id }), "person") {
            self.person_answered(&answer);
        }
        let local: BTreeMap<String, String> = self.host.get("local").unwrap_or_default();
        let url = local.get(&id).cloned().unwrap_or_default();
        self.editing = Some((id, url));
        self.draw_dialog();
    }
}

impl Identify for Pfp {
    fn identity(&mut self, request: IdentityRequest) -> Option<Value> {
        let id = text::discord_id(&request.person)?.to_owned();
        if let Some(url) = self.mine(&id) {
            return Some(json!({ "avatar": url }));
        }
        if !self.host.boolean("database") || (request.own && !self.host.boolean("own")) {
            return None;
        }
        self.maybe_fetch();
        let packed = self.db().get(&id)?.clone();
        Some(json!({ "avatar": unpack(&id, &packed) }))
    }
}

impl Plugin for Pfp {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // An identity answer is asked under a short deadline: what it reads is read now.
        self.host.read_all();
        self.db();
        self.avatars.load(&self.host);
        self.settle_avatars();
        self.draw_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            kit::refresh_identity(None);
        }
        for (tag, answer) in answers.replies {
            if tag == "db" {
                self.arrived(answer);
            } else if self.avatars.answered(&tag, &answer) {
                self.draw_page();
            } else if tag == "person" && self.editing.is_some() {
                self.person_answered(&answer);
                self.draw_dialog();
            }
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "set" => {
                let id = text::discord_id(&target).unwrap_or(&target).to_owned();
                self.edit(id);
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => match id.as_str() {
                "#opened" => {
                    self.avatars.refresh(&mut self.host);
                    self.draw_page();
                }
                "join" | "support" => {
                    let url = if id == "join" { SERVER } else { SUPPORT };
                    self.host.ask(method::OPEN_URL, json!({ "url": url }), "open");
                }
                _ => {
                    let before: Vec<String> = self.avatars.people.people.iter().map(|person| person.id.clone()).collect();
                    if self.avatars.input(&mut self.host, &id, &value) {
                        let now: Vec<String> = self.avatars.people.people.iter().map(|person| person.id.clone()).collect();
                        if let Some(added) = now.iter().find(|id| !before.contains(id)).cloned() {
                            // Listed once saved: the window asks for the address.
                            self.avatars.remove(&mut self.host, &added);
                            self.edit(added);
                        } else {
                            let mut local: BTreeMap<String, String> = self.host.get("local").unwrap_or_default();
                            local.retain(|person, _| now.contains(person));
                            self.host.put("local", &local);
                            kit::refresh_identity(None);
                        }
                        self.draw_page();
                    } else if self.avatars.take_redraw() {
                        self.draw_page();
                    }
                }
            },
            Input::Widget { slot, id, value, .. } if slot == "dialog" => {
                let Some((person, url)) = self.editing.as_mut() else { return };
                match id.as_str() {
                    "url" => *url = value.trim().to_owned(),
                    "save" | "delete" => {
                        let person = person.clone();
                        let url = url.clone();
                        let mut local: BTreeMap<String, String> = self.host.get("local").unwrap_or_default();
                        if id == "save" && !url.is_empty() {
                            if !url.starts_with("https://") {
                                ui::toast("Couldn't save: the address must start with https://");
                                return;
                            }
                            local.insert(person.clone(), url);
                            self.avatars.add_from_menu(&mut self.host, &person, "");
                        } else {
                            local.remove(&person);
                            self.avatars.remove(&mut self.host, &person);
                        }
                        self.host.put("local", &local);
                        self.editing = None;
                        ui::clear_slot("dialog");
                        kit::refresh_identity(None);
                        self.draw_page();
                    }
                    _ => {}
                }
            }
            Input::Dismissed { slot } if slot == "dialog" => self.editing = None,
            _ => {}
        }
    }
}

yapfast_plugin!(Pfp);
kit::export!(identity: Pfp);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_pack_and_unpack() {
        let id = "559426966151757824";
        let url = format!("{IMAGES}5/{id}.gif");
        assert_eq!(pack(id, &url), "gif");
        assert_eq!(unpack(id, "gif"), url);
        let odd = "https://example.test/a.png";
        assert_eq!(pack(id, odd), odd);
        assert_eq!(unpack(id, odd), odd);
    }

    #[test]
    fn the_database_is_read_and_junk_dropped() {
        let body = br#"{"avatars":{"559426966151757824":"https://raw.githubusercontent.com/UserPFP/img/main/Avatars/5/559426966151757824.png","12":"https://x/y.png","659426966151757824":"http://insecure/x.png"}}"#;
        let db = read_database(body).unwrap();
        assert_eq!(db.len(), 1);
        assert_eq!(db["559426966151757824"], "png");
        assert!(read_database(b"[]").is_none());
    }
}
