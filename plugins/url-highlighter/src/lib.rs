//! URL Highlighter: the links that match the person's patterns, pointed out.
//!
//! Re-implemented from the behaviour of Equicord's UrlHighlighter (GPL-3.0);
//! no code of it is used. The original recolours (or bolds) a matching link
//! itself, #eb7396 by default. Each matching link's words get a colour mark in
//! its pattern's colour, but Yapfast doesn't apply marks to links yet, so what
//! shows is a line over the link on hover (`tooltips`) and the matching links
//! named under the message, as a line in the first one's colour or a card with
//! each in its own; an address written without `http(s)://`, which nobody
//! makes a link, is plain words and is coloured as the original's link. Patterns live in a
//! `list` setting drawn by Yapfast's own form on the plugin's page; the
//! servers and channels it skips or keeps to are picked from the sidebar.

use std::collections::HashMap;

use kit::ui::Colour;
use kit::{Decorate, DecorateRequest, Decoration, Host, Mark, Tooltip, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

pub mod matching;
use matching::{Pattern, links, plain_addresses};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// A server or a channel on one of the lists, with the name it was picked by.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// The servers and channels listed, kept in storage.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scope {
    #[serde(default)]
    pub servers: Vec<Named>,
    #[serde(default)]
    pub channels: Vec<Named>,
}

impl Scope {
    /// Whether links in `room` are pointed out: in the block mode anywhere
    /// nothing listed holds, in the allow mode only where something does.
    pub fn covers(&self, room: &str, allow: bool, dms: bool) -> bool {
        let Some((server, _)) = kit::text::room_parts(room) else { return true };
        if server == "@me" {
            return dms;
        }
        let listed = self.servers.iter().any(|entry| kit::text::server_id(&entry.id) == server) || self.channels.iter().any(|entry| entry.id == room);
        listed == allow
    }

    fn list_mut(&mut self, list: &str) -> Option<&mut Vec<Named>> {
        match list {
            "servers" => Some(&mut self.servers),
            "channels" => Some(&mut self.channels),
            _ => None,
        }
    }
}

/// What one decoration says about the links that matched: `(url, pattern)`
/// for the links, `(words, pattern)` for addresses written as plain words.
pub fn answer(matched: &[(String, &Pattern)], words: &[(String, &Pattern)], tooltip: bool, list: &str, bold: bool) -> Option<Value> {
    if matched.is_empty() && words.is_empty() {
        return None;
    }
    let mut out = Decoration::default();
    let says = |pattern: &Pattern| clean(&format!("Matches “{}”", pattern.shown()));
    if tooltip {
        out.tooltips = matched.iter().map(|(url, pattern)| Tooltip::link(url.as_str(), &says(pattern))).collect();
    }
    // The link's (or plain address's) words in the pattern's colour, bold
    // with Bold URLs, as the original. Marks skip links in Yapfast today, so
    // for a link this waits on Yapfast; plain words show it now.
    let style = if bold { "bold" } else { "colour" };
    out.marks = words
        .iter()
        .chain(matched.iter())
        .filter(|(word, _)| (1..=Mark::MAX_CHARS).contains(&word.chars().count()))
        .map(|(word, pattern)| Mark::new(word.as_str(), style).colour(&pattern.colour).tip(&says(pattern)))
        .collect();
    let all: Vec<&(String, &Pattern)> = matched.iter().chain(words.iter()).collect();
    match list {
        "line" => {
            let named: Vec<String> = all.iter().map(|(url, pattern)| format!("{}: {}", pattern.shown(), short(url))).collect();
            let text = clean(&named.join(" · "));
            out.annotation = Decoration::annotation(text, "normal").annotation_colour(&all[0].1.colour).annotation;
        }
        "card" => {
            let rows: Vec<Value> = all
                .iter()
                .take(20)
                .map(|(url, pattern)| ui::row([ui::badge(&clean(&pattern.shown()), "normal").colour(&pattern.colour), ui::tip(ui::text(&escape(&short(url))), url)]))
                .collect();
            out.tree = Some(ui::tree(rows));
        }
        _ => {}
    }
    out.into_answer()
}

/// An address without its scheme, shortened for a line.
fn short(url: &str) -> String {
    let bare = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or(url);
    ui::clip(bare.trim_end_matches('/'), 60)
}

/// Escapes what Markdown would read as formatting or a link.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '*' | '_' | '~' | '`' | '|' | '[' | ']' | '<' | '>' | '#' | ':') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Text as one line a tooltip or a line may carry: no breaks, control
/// characters or characters that hide or turn text.
pub fn clean(text: &str) -> String {
    let out: String = text
        .chars()
        .map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c })
        .filter(|&c| {
            !matches!(c, '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180E}'
                | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}'
                | '\u{3164}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E007F}')
        })
        .collect();
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Default)]
struct Highlighter {
    host: Host,
    patterns: Vec<Pattern>,
    /// Rows that can't match, by their place in the list, and why.
    refused: Vec<(usize, String, String)>,
    scope: Scope,
    /// The sidebar's rooms, `rooms.list`'s answer.
    rooms: Vec<Value>,
    /// Servers' names, from `servers.list`.
    server_names: HashMap<String, String>,
    /// Servers' icons, from the same answer.
    server_icons: HashMap<String, String>,
    /// What each picker shows chosen, by its id.
    choosing: HashMap<String, String>,
    /// What each list's picker offers, label to entry, as last drawn.
    candidates: HashMap<String, Vec<(String, Named)>>,
    /// What each list's search holds, and how many candidates it had before
    /// a drop-down's 64 were kept.
    finding: HashMap<String, String>,
    found: HashMap<String, usize>,
    probe: String,
}

impl Highlighter {
    fn rebuild(&mut self) {
        let case = self.host.boolean("case");
        self.patterns.clear();
        self.refused.clear();
        for (index, row) in self.host.rows("patterns").iter().enumerate() {
            if !kit::flag(row, "on", true) {
                continue;
            }
            let pattern = kit::field(row, "pattern");
            if pattern.trim().is_empty() {
                continue;
            }
            match Pattern::new(&kit::field(row, "kind"), &pattern, &kit::field(row, "label"), &kit::field(row, "colour"), case) {
                Ok(pattern) => self.patterns.push(pattern),
                Err(why) => self.refused.push((index + 1, pattern, why)),
            }
        }
    }

    fn first_match(&self, url: &str) -> Option<&Pattern> {
        let case = self.host.boolean("case");
        self.patterns.iter().find(|pattern| pattern.matches(url, case))
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let HostReturn::Ok(value) = answer else { return };
        match tag {
            "rooms" => self.rooms = value.as_array().cloned().unwrap_or_default(),
            "servers" => {
                for server in value.as_array().into_iter().flatten() {
                    if let (Some(id), Some(name)) = (server["id"].as_str(), server["name"].as_str()) {
                        self.server_names.insert(id.to_owned(), name.to_owned());
                        if let Some(icon) = server["icon"].as_str().filter(|icon| icon.starts_with("https://")) {
                            self.server_icons.insert(id.to_owned(), icon.to_owned());
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn server_name(&self, server: &str) -> String {
        if let Some(name) = self.server_names.get(server) {
            return name.clone();
        }
        let channels: Vec<&str> = self.rooms.iter().filter(|room| room["server"] == server).filter_map(|room| room["name"].as_str()).take(2).collect();
        if channels.is_empty() { format!("Server {server}") } else { format!("Server with #{}", channels.join(", #")) }
    }

    fn save_scope(&mut self) {
        let scope = self.scope.clone();
        self.host.put("scope", &scope);
        kit::redecorate();
    }

    /// Adds an entry to a list, or takes it away.
    fn scope_edit(&mut self, list: &str, entry: Named, add: bool) {
        if let Some(items) = self.scope.list_mut(list) {
            items.retain(|item| item.id != entry.id);
            if add {
                items.push(entry);
            }
        }
        self.save_scope();
    }

    /// What the pickers offer: the servers, and the chosen server's channels.
    fn refresh_candidates(&mut self) {
        let mut servers: Vec<(String, Named)> = Vec::new();
        for room in &self.rooms {
            if room["dm"] == true {
                continue;
            }
            let Some(server) = room["server"].as_str() else { continue };
            if !servers.iter().any(|(_, entry)| entry.id == server) {
                let name = self.server_name(server);
                servers.push((name.clone(), Named { id: server.to_owned(), name }));
            }
        }
        for (id, name) in &self.server_names {
            if !servers.iter().any(|(_, entry)| &entry.id == id) {
                servers.push((name.clone(), Named { id: id.clone(), name: name.clone() }));
            }
        }
        servers.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        unique_labels(&mut servers);
        narrow(&mut servers, self.finding.get("servers"));
        self.found.insert("servers".to_owned(), servers.len());
        servers.truncate(64);
        let chosen_server = self
            .choosing
            .get("pick.channel_server")
            .and_then(|label| servers.iter().find(|(l, _)| l == label))
            .or_else(|| servers.first())
            .map(|(_, entry)| entry.id.clone())
            .unwrap_or_default();
        let mut channels: Vec<(String, Named)> = self
            .rooms
            .iter()
            .filter(|room| room["server"] == chosen_server.as_str() && room["dm"] != true)
            .filter_map(|room| {
                let id = room["id"].as_str()?.to_owned();
                let label = format!("#{}", room["name"].as_str().unwrap_or("channel"));
                let server = self.server_name(&chosen_server);
                Some((label.clone(), Named { id, name: format!("{label} in {server}") }))
            })
            .collect();
        unique_labels(&mut channels);
        narrow(&mut channels, self.finding.get("channels"));
        self.found.insert("channels".to_owned(), channels.len());
        channels.truncate(64);
        self.candidates = HashMap::from([("servers".to_owned(), servers.clone()), ("channel_server".to_owned(), servers), ("channels".to_owned(), channels)]);
    }

    /// The icon of a server, or of a channel's server, when it has one.
    fn icon_of(&self, list: &str, id: &str) -> String {
        let server = if list == "servers" {
            Some(id)
        } else {
            kit::text::room_parts(id).map(|(server, _)| server)
        };
        server.and_then(|server| self.server_icons.get(server)).cloned().unwrap_or_default()
    }

    fn draw_page(&mut self) {
        self.refresh_candidates();
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = vec![ui::row([ui::muted(
            "URL Highlighter points out the links in messages that match your patterns. The first pattern a link matches names it, in that pattern's colour. The link itself is recoloured in its pattern's colour (bold with Bold URLs), as the original does, and a line over it on hover says which pattern it matched. Addresses written without http(s):// are coloured the same way. A line or card under the message naming them is there if you want it.",
        )])];

        let mut patterns = vec![form(&["patterns", "case"])];
        for (row, pattern, why) in &self.refused {
            patterns.push(ui::row([ui::list_row(
                "",
                &format!("Row {row}: {}", ui::clip(pattern, 80)),
                why,
                false,
                [ui::badge("Never matches", "danger")],
            )]));
        }
        rows.extend(ui::group("URL Patterns", patterns));
        let mut probe_rows = vec![ui::row([ui::input("probe", "Try an address, such as https://docs.example.com/a", &self.probe)])];
        let probe = self.probe.trim().to_owned();
        if !probe.is_empty() {
            let url = if probe.contains("://") { probe.clone() } else { format!("https://{probe}") };
            match self.first_match(&url) {
                Some(pattern) => probe_rows.push(ui::row([ui::muted("It matches"), ui::badge(&clean(&pattern.shown()), "normal").colour(&pattern.colour)])),
                None => probe_rows.push(ui::row([ui::muted("No pattern matches it.")])),
            }
        }
        rows.extend(ui::group("Try a link", probe_rows));

        rows.extend(ui::group("How matches show", [form(&["tooltip", "list", "masked", "plain", "bold", "own"])]));

        let allow = self.host.string("scope") == "allow";
        let modes = [kit::scope::EXCEPT, kit::scope::ONLY];
        rows.extend(ui::group("Where it works", [
            ui::row([ui::setting("Where", "", ui::segmented("where", &modes, modes[usize::from(allow)]))]),
            // The manifest's switch drawn here, so the group stays one card
            // (a form after custom rows starts a card of its own).
            ui::row([ui::switch("where.dms", "In DMs and group DMs", "", self.host.boolean("dms"))]),
        ]));
        for (list, title, singular) in [("servers", "Servers", "a server"), ("channels", "Channels", "a channel")] {
            let entries = if list == "servers" { self.scope.servers.clone() } else { self.scope.channels.clone() };
            let caption = if entries.is_empty() { title.to_owned() } else { format!("{title} \u{b7} {}", entries.len()) };
            rows.push(ui::row([ui::caption(&caption)]));
            if entries.is_empty() {
                rows.push(ui::row([ui::muted(if allow {
                    "None yet. Links are pointed out nowhere until you add one."
                } else {
                    "None yet, so links are pointed out in all of them."
                })]));
            }
            for (index, entry) in entries.iter().enumerate() {
                rows.push(ui::row([ui::tip(
                    ui::list_row(&self.icon_of(list, &entry.id), &entry.name, "", false, [ui::ghost(&format!("remove.{list}.{index}"), "Remove")]),
                    // Discord's own id: a channel's bare snowflake, not Yapfast's room id.
                    if list == "channels" { kit::text::room_parts(&entry.id).map_or(entry.id.as_str(), |(_, channel)| channel) } else { &entry.id },
                )]));
            }
            if list == "channels" {
                let servers: Vec<(String, String)> = self
                    .candidates
                    .get("channel_server")
                    .map(|all| all.iter().map(|(label, entry)| (label.clone(), self.icon_of("servers", &entry.id))).collect())
                    .unwrap_or_default();
                if !servers.is_empty() {
                    let chosen = self.choosing.get("pick.channel_server").cloned().unwrap_or_else(|| servers[0].0.clone());
                    rows.push(ui::row([ui::setting("From the server", "", ui::picker_with_icons("pick.channel_server", "", &servers, &chosen))]));
                }
            }
            let finding = self.finding.get(list).cloned().unwrap_or_default();
            let found = self.found.get(list).copied().unwrap_or(0);
            if found > 64 || !finding.is_empty() {
                rows.push(ui::row([ui::input(&format!("find.{list}"), &format!("Search for {singular}"), &finding)]));
            }
            if found > 64 {
                rows.push(ui::row([ui::muted(&format!("{} more: search to find them.", found - 64))]));
            }
            let options: Vec<(String, String)> = self
                .candidates
                .get(list)
                .map(|all| all.iter().map(|(label, entry)| (label.clone(), self.icon_of(list, &entry.id))).collect())
                .unwrap_or_default();
            if options.is_empty() && !finding.is_empty() {
                rows.push(ui::row([ui::muted("Nothing matches the search.")]));
            } else if options.is_empty() {
                rows.push(ui::row([ui::muted("Nothing to add yet: the sidebar hasn't listed any.")]));
            } else {
                let key = format!("pick.{list}");
                let chosen = self
                    .choosing
                    .get(&key)
                    .filter(|label| options.iter().any(|(option, _)| option == *label))
                    .cloned()
                    .unwrap_or_else(|| options[0].0.clone());
                rows.push(ui::row([ui::setting_with(&format!("Add {singular}"), "", [
                    ui::picker_with_icons(&key, "", &options, &chosen),
                    ui::small(ui::secondary(&format!("add.{list}"), "Add")),
                ])]));
            }
        }
        rows.push(ui::row([ui::muted("Right-click a server or a channel for Highlight URLs here or Don't highlight URLs here.")]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn page_input(&mut self, id: &str, value: &str) {
        match id {
            "#opened" => {}
            "probe" => self.probe = value.to_owned(),
            // The manifest's Where select, as the segmented control kit::scope draws.
            "where" => self.host.set("scope", if value == kit::scope::ONLY { "allow" } else { "block" }),
            "where.dms" => self.host.set("dms", value == "true"),
            _ if id.starts_with("find.") => {
                self.finding.insert(id["find.".len()..].to_owned(), value.to_owned());
            }
            _ if id.starts_with("pick.") => {
                self.choosing.insert(id.to_owned(), value.to_owned());
                if id != "pick.channel_server" {
                    return;
                }
                self.choosing.remove("pick.channels");
            }
            _ if id.starts_with("add.") => {
                let list = &id["add.".len()..];
                let Some(candidates) = self.candidates.get(list).cloned() else { return };
                let label = self.choosing.get(&format!("pick.{list}")).cloned();
                let entry = candidates.iter().find(|(l, _)| Some(l) == label.as_ref()).or_else(|| candidates.first()).map(|(_, entry)| entry.clone());
                if let Some(entry) = entry {
                    self.scope_edit(list, entry, true);
                }
            }
            _ if id.starts_with("remove.") => {
                let Some((list, index)) = id["remove.".len()..].split_once('.') else { return };
                let Ok(index) = index.parse::<usize>() else { return };
                if let Some(items) = self.scope.list_mut(list)
                    && index < items.len()
                {
                    items.remove(index);
                    self.save_scope();
                }
            }
            _ => return,
        }
        self.draw_page();
    }

    /// A context menu's row on a server or a channel.
    fn menu(&mut self, action: &str, target: &str) {
        let (highlight, list) = match action {
            "allow-server" => (true, "servers"),
            "block-server" => (false, "servers"),
            "allow-channel" => (true, "channels"),
            "block-channel" => (false, "channels"),
            _ => return,
        };
        if self.rooms.is_empty() {
            self.ask(method::ROOMS_LIST, json!({ "limit": 1000 }), "rooms");
        }
        // A server's menu hands `discord:<guild>`; rooms and the page use the bare guild.
        let target = if list == "servers" { kit::text::server_id(target) } else { target };
        let name = if list == "servers" {
            self.server_name(target)
        } else {
            let room = self.rooms.iter().find(|room| room["id"] == target);
            let channel = room.and_then(|room| room["name"].as_str()).map_or_else(|| "a channel".to_owned(), |name| format!("#{name}"));
            match room.and_then(|room| room["server"].as_str()) {
                Some(server) => format!("{channel} in {}", self.server_name(server)),
                None => channel,
            }
        };
        // Listing means "skip" in the block mode and "keep to" in the allow mode.
        let allow = self.host.string("scope") == "allow";
        self.scope_edit(list, Named { id: target.to_owned(), name: name.clone() }, highlight == allow);
        ui::toast(&if highlight { format!("Links in {name} are pointed out now") } else { format!("Links in {name} are left alone now") });
        self.draw_page();
    }
}

/// Keeps the entries whose label holds the search, ignoring case.
fn narrow(entries: &mut Vec<(String, Named)>, find: Option<&String>) {
    let find = find.map(|find| find.trim().to_lowercase()).unwrap_or_default();
    if !find.is_empty() {
        entries.retain(|(label, _)| label.to_lowercase().contains(&find));
    }
}

/// Labels a picker can tell apart: a second "general" becomes "general (2)".
fn unique_labels(entries: &mut [(String, Named)]) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (label, _) in entries.iter_mut() {
        let count = seen.entry(label.clone()).or_insert(0);
        *count += 1;
        if *count > 1 {
            *label = format!("{label} ({count})");
        }
    }
}

impl Decorate for Highlighter {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if self.patterns.is_empty() || request.body.is_empty() {
            return None;
        }
        if request.own && !self.host.boolean("own") {
            return None;
        }
        if !self.scope.covers(&request.room, self.host.string("scope") == "allow", self.host.boolean("dms")) {
            return None;
        }
        let masked = self.host.boolean("masked");
        let matched: Vec<(String, &Pattern)> = links(&request.body)
            .into_iter()
            .filter(|found| masked || !found.masked)
            .filter_map(|found| self.first_match(&found.url).map(|pattern| (found.url, pattern)))
            .take(16)
            .collect();
        let words: Vec<(String, &Pattern)> = if self.host.boolean("plain") {
            plain_addresses(&request.body)
                .into_iter()
                .filter_map(|word| self.first_match(&format!("https://{word}")).map(|pattern| (word, pattern)))
                .take(16)
                .collect()
        } else {
            Vec::new()
        };
        answer(&matched, &words, self.host.boolean("tooltip"), &self.host.string("list"), self.host.boolean("bold"))
    }
}

impl Plugin for Highlighter {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not inside a 16 ms decoration.
        self.host.read_all();
        self.scope = self.host.get("scope").unwrap_or_default();
        self.rebuild();
        self.ask(method::ROOMS_LIST, json!({ "limit": 1000 }), "rooms");
        self.ask(method::SERVERS_LIST, json!({}), "servers");
        self.draw_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        let mut redraw = false;
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
            redraw = true;
        }
        if touched {
            self.rebuild();
            kit::redecorate();
            redraw = true;
        }
        if redraw {
            self.draw_page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.ask(method::ROOMS_LIST, json!({ "limit": 1000 }), "rooms");
                }
                self.page_input(&id, &value);
            }
            Input::Menu { action, target } => self.menu(&action, &target),
            _ => {}
        }
    }
}

yapfast_plugin!(Highlighter);
kit::export!(decorate: Highlighter);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_modes() {
        let scope = Scope { servers: vec![Named { id: "1".into(), name: "A".into() }], channels: vec![Named { id: "discord:2:3".into(), name: "#b".into() }] };
        assert!(!scope.covers("discord:1:9", false, true));
        assert!(!scope.covers("discord:2:3", false, true));
        assert!(scope.covers("discord:2:4", false, true));
        assert!(scope.covers("discord:1:9", true, true));
        assert!(!scope.covers("discord:2:4", true, true));
        assert!(scope.covers("discord:@me:5", true, true) && !scope.covers("discord:@me:5", false, false));
    }

    #[test]
    fn answers_name_the_pattern() {
        let work = Pattern::new("domain", "example.com", "Work", "#22c55e", false).unwrap();
        let matched = vec![("https://docs.example.com/a".to_owned(), &work)];
        let line = answer(&matched, &[], true, "line", false).unwrap();
        assert_eq!(line["tooltips"][0], json!({ "link": "https://docs.example.com/a", "text": "Matches “Work”" }));
        assert_eq!(line["annotation"], json!({ "text": "Work: docs.example.com/a", "tone": "normal", "colour": "#22c55e" }));
        assert_eq!(line["marks"][0], json!({ "text": "https://docs.example.com/a", "style": "colour", "colour": "#22c55e", "tooltip": "Matches “Work”" }));
        let card = answer(&matched, &[("example.com".to_owned(), &work)], false, "card", true).unwrap();
        assert!(card.get("tooltips").is_none());
        assert_eq!(card["marks"][0]["style"], "bold");
        assert_eq!(card["tree"]["rows"].as_array().unwrap().len(), 2);
        assert!(answer(&[], &[], true, "line", false).is_none());
        let quiet = answer(&matched, &[], false, "none", false).unwrap();
        assert_eq!(quiet.as_object().unwrap().keys().collect::<Vec<_>>(), ["marks"], "only the link's own colour: {quiet}");
        assert_eq!(clean("a\u{202E}b\nc"), "ab c");
    }
}
