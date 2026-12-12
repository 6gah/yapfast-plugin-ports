//! Show Hidden Channels: what is known of the channels you can't see.
//!
//! A port of Vencord's ShowHiddenChannels (GPL-3.0-or-later, BigDuck, AverageReactEnjoyer, D3SOX, Ven, Nuckyz, Nickyux,
//! Rini; Equicord's copy adds the show modes),
//! https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/showHiddenChannels.
//! Yapfast already lists the channels you can't open, locked, when Settings > Discord > Show channels you can't access is on.
//! The plugin adds the original's other half: the eye or lock on the right of the row, and its lock screen's facts (the
//! channel's kind, who may see it, who is connected to a private voice channel) in a list opened from the server's menu or
//! from the row's own button.

use std::collections::BTreeMap;

use kit::{MemberBadge, Host, rows::RowMark, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Discord's View Channel permission bit.
const VIEW_CHANNEL: u64 = 1 << 10;

#[derive(Clone, Debug, Default, PartialEq)]
struct Hidden {
    room: String,
    name: String,
    kind: u64,
    parent: Option<String>,
    position: i64,
    voice: bool,
}

#[derive(Default)]
struct ShowHiddenChannels {
    host: Host,
    /// The server the sidebar shows, as `discord:<guild>`.
    server: String,
    /// Names of the account's servers by id, for the list's heading.
    servers: BTreeMap<String, String>,
    /// The channels of the server the list is about.
    listed: Vec<Hidden>,
    listed_server: String,
    /// The channels whose details are open, and what Discord said about their overwrites.
    open: Vec<String>,
    access: BTreeMap<String, Vec<(String, bool, u64, u64)>>,
    /// Role names by role id, for the server the list is about.
    roles: BTreeMap<String, String>,
}

/// What a channel type number is called.
fn kind_name(kind: u64) -> &'static str {
    match kind {
        2 => "voice",
        5 => "announcement",
        13 => "stage",
        15 => "forum",
        _ => "text",
    }
}

fn kind_icon(kind: u64) -> &'static str {
    match kind {
        2 | 13 => "volume",
        5 => "bell",
        15 => "message",
        _ => "hash",
    }
}

/// Who an overwrite list lets see the channel: role ids and a count of members. An allow of View Channel counts; the
/// server's own id is `@everyone`.
fn who_can_see(overwrites: &[(String, bool, u64, u64)]) -> (Vec<String>, usize) {
    let mut roles = Vec::new();
    let mut members = 0;
    for (id, member, allow, _) in overwrites {
        if allow & VIEW_CHANNEL == 0 {
            continue;
        }
        if *member {
            members += 1;
        } else {
            roles.push(id.clone());
        }
    }
    (roles, members)
}

fn guild_of(server: &str) -> &str {
    yapfast_pdk::discord::server_id(server)
}

fn server_of_room(room: &str) -> Option<String> {
    let (server, _) = yapfast_pdk::discord::room_parts(room)?;
    (server != "@me").then(|| format!("discord:{server}"))
}

impl ShowHiddenChannels {
    fn marking(&self) -> bool {
        self.host.string("show_mode") != "lock_icon" || self.host.boolean("info_button") || self.host.string("channel_style") == "muted"
    }

    fn mark(&self, hidden: &[Hidden]) {
        let mode = self.host.string("show_mode");
        let muted = self.host.string("channel_style") == "muted";
        for h in hidden {
            let mut mark = RowMark::room(&h.room).muted(muted);
            match mode.as_str() {
                "eye_right" => mark = mark.badge(MemberBadge::new("", "muted").icon("eye-off")).tooltip("Hidden channel"),
                "lock_right" => mark = mark.badge(MemberBadge::new("", "muted").icon("lock")).tooltip("Hidden channel"),
                _ => {}
            }
            if self.host.boolean("info_button") {
                mark = mark.button("info", "eye", "What is known of this channel");
            }
            mark.send();
        }
    }

    fn ask_hidden(&mut self, server: &str, tag: &str) {
        let tag = format!("{tag}:{server}");
        if let Some(answer) = self.host.ask(method::ROOMS_HIDDEN, json!({ "server": server }), &tag) {
            self.reply(&tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let (what, rest) = tag.split_once(':').unwrap_or((tag, ""));
        match what {
            "mark" => {
                // The sidebar has moved on to another server meanwhile: nothing to mark.
                if rest == self.server
                    && let HostReturn::Ok(Value::Array(list)) = answer
                {
                    self.mark(&read(&list));
                }
            }
            "list" => {
                if let HostReturn::Ok(Value::Array(list)) = answer {
                    self.listed = read(&list);
                    self.listed_server = rest.to_owned();
                    self.dialog();
                }
            }
            "overwrites" => {
                if let HostReturn::Ok(access) = answer {
                    let list = access["overwrites"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|o| {
                                    Some((
                                        o["id"].as_str()?.to_owned(),
                                        o["kind"].as_str() == Some("member"),
                                        o["allow"].as_str().and_then(|n| n.parse().ok()).unwrap_or(0),
                                        o["deny"].as_str().and_then(|n| n.parse().ok()).unwrap_or(0),
                                    ))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    self.access.insert(rest.to_owned(), list);
                    self.dialog();
                }
            }
            "roles" => {
                if let HostReturn::Ok(details) = answer {
                    self.roles = details["roles"]
                        .as_array()
                        .map(|r| r.iter().filter_map(|r| Some((r["id"].as_str()?.to_owned(), r["name"].as_str()?.to_owned()))).collect())
                        .unwrap_or_default();
                    self.dialog();
                }
            }
            "servers" => {
                if let HostReturn::Ok(Value::Array(list)) = answer {
                    self.servers = list.iter().filter_map(|s| Some((guild_of(s["id"].as_str()?).to_owned(), s["name"].as_str()?.to_owned()))).collect();
                }
            }
            _ => {}
        }
    }

    /// Opens the list for a server (`discord:<guild>` or the bare id).
    fn show(&mut self, server: &str) {
        let server = format!("discord:{}", guild_of(server));
        self.open.clear();
        self.access.clear();
        self.listed.clear();
        self.listed_server = server.clone();
        self.ask_hidden(&server, "list");
        if self.host.boolean("show_access")
            && let Some(answer) = self.host.ask(method::SERVERS_DETAILS, json!({ "server": server }), "roles:")
        {
            self.reply("roles:", answer);
        }
        self.dialog();
    }

    /// Opens one channel's details in the list, from its row's button.
    fn show_room(&mut self, room: &str) {
        let Some(server) = server_of_room(room) else { return };
        self.show(&server);
        self.toggle(room);
    }

    fn toggle(&mut self, room: &str) {
        if let Some(at) = self.open.iter().position(|r| r == room) {
            self.open.remove(at);
        } else {
            self.open.push(room.to_owned());
            if self.host.boolean("show_access") && !self.access.contains_key(room) {
                let tag = format!("overwrites:{room}");
                if let Some(answer) = self.host.ask(method::ROOMS_OVERWRITES, json!({ "room": room }), &tag) {
                    self.reply(&tag, answer);
                }
            }
        }
        self.dialog();
    }

    fn category_name(&self, hidden: &Hidden) -> String {
        let Some(parent) = &hidden.parent else { return "No category".to_owned() };
        let guild = guild_of(&self.listed_server);
        match kit::Request::new(method::ROOMS_GET, json!({ "room": format!("discord:{guild}:{parent}") })).call() {
            HostReturn::Ok(v) => v["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("Category").to_owned(),
            _ => "Category".to_owned(),
        }
    }

    fn connected(&self, room: &str) -> Vec<String> {
        match kit::Request::new(method::ROOMS_GET, json!({ "room": room })).call() {
            HostReturn::Ok(v) => v["voice"].as_array().map(|a| a.iter().filter_map(|p| p["name"].as_str().map(str::to_owned)).collect()).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    fn details(&self, h: &Hidden) -> Vec<Value> {
        let kind = kind_name(h.kind);
        let mut rows = vec![ui::row([ui::muted(&format!("This is a hidden {kind} channel."))])];
        if !h.voice {
            let what = if h.kind == 15 { "posts" } else { "messages" };
            rows.push(ui::row([ui::muted(&format!("You can not see the name or {what} of this channel."))]));
        }
        if self.host.boolean("show_connected") && h.voice {
            let people = self.connected(&h.room);
            rows.push(ui::row([ui::muted(&if people.is_empty() {
                "Nobody is connected, as far as Yapfast knows.".to_owned()
            } else {
                format!("Connected: {}", people.join(", "))
            })]));
        }
        if self.host.boolean("show_access") {
            let guild = guild_of(&self.listed_server);
            let line = match self.access.get(&h.room) {
                None => "Looking up who can see it...".to_owned(),
                Some(list) => {
                    let (roles, members) = who_can_see(list);
                    let mut names: Vec<String> = roles
                        .iter()
                        .map(|id| if id == guild { "@everyone".to_owned() } else { self.roles.get(id).cloned().unwrap_or_else(|| "a role".to_owned()) })
                        .collect();
                    if members > 0 {
                        names.push(if members == 1 { "1 person".to_owned() } else { format!("{members} people") });
                    }
                    if names.is_empty() { "Discord doesn't say who can see it.".to_owned() } else { format!("Can be seen by {}", names.join(", ")) }
                }
            };
            rows.push(ui::row([ui::muted(&line)]));
        }
        rows
    }

    fn dialog(&mut self) {
        let name = self.servers.get(guild_of(&self.listed_server)).cloned().unwrap_or_else(|| "this server".to_owned());
        let mut rows = vec![ui::row([ui::title("Hidden channels")])];
        let count = self.listed.len();
        rows.push(ui::row([ui::muted(&match count {
            0 => format!("No channel of {name} is hidden from you."),
            1 => format!("1 channel of {name} is hidden from you."),
            n => format!("{n} channels of {name} are hidden from you."),
        })]));
        if count > 0 {
            rows.push(ui::row([ui::muted("Discord only says that these channels exist: their names, topics and messages are not sent to you.")]));
        }
        let mut listed = self.listed.clone();
        listed.sort_by_key(|h| (h.parent.clone(), h.voice, h.position));
        let mut last: Option<Option<String>> = None;
        for h in &listed {
            if self.host.boolean("group_by_category") && last.as_ref() != Some(&h.parent) {
                rows.push(ui::row([ui::caption(&self.category_name(h))]));
            }
            last = Some(h.parent.clone());
            let open = self.open.contains(&h.room);
            let shown = if h.name.trim().is_empty() { "No Access".to_owned() } else { h.name.clone() };
            rows.push(ui::row([
                ui::glyph(kind_icon(h.kind), "muted"),
                ui::text(&ui::clip(&shown, 80)),
                ui::at_end(ui::small(ui::ghost(&format!("toggle:{}", h.room), if open { "Hide details" } else { "Details" }))),
            ]));
            if open {
                rows.extend(self.details(h));
            }
        }
        ui::set_slot("dialog", ui::tree(rows));
    }

    fn room_selected(&mut self, room: &str) {
        let Some(server) = server_of_room(room) else { return };
        if server == self.server {
            return;
        }
        self.server = server.clone();
        if self.marking() {
            self.ask_hidden(&server, "mark");
        }
    }
}

fn read(list: &[Value]) -> Vec<Hidden> {
    list.iter()
        .filter_map(|r| {
            Some(Hidden {
                room: r["room"].as_str()?.to_owned(),
                name: r["name"].as_str().unwrap_or_default().to_owned(),
                kind: r["kind"].as_u64().unwrap_or(0),
                parent: r["parent"].as_str().map(str::to_owned),
                position: r["position"].as_i64().unwrap_or(0),
                voice: r["voice"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

impl Plugin for ShowHiddenChannels {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), "servers:") {
            self.reply("servers:", answer);
        }
        if let HostReturn::Ok(room) = kit::Request::new(method::ROOMS_SELECTED, json!({})).call()
            && let Some(id) = room["id"].as_str()
        {
            self.room_selected(id);
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
        if touched {
            // A setting changed: the marks are drawn again for the open server.
            kit::rows::clear(None).post();
            if self.marking() && !self.server.is_empty() {
                let server = self.server.clone();
                self.ask_hidden(&server, "mark");
            }
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "room_selected"
            && let Some(room) = event.room()
        {
            let room = room.to_owned();
            self.room_selected(&room);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "list" => self.show(&target),
            Input::Widget { slot, id, subject, .. } if slot == kit::rows::SLOT && id == "info" => self.show_room(&subject),
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                if let Some(room) = id.strip_prefix("toggle:") {
                    self.toggle(room);
                }
            }
            Input::Dismissed { slot } if slot == "dialog" => {
                self.open.clear();
            }
            _ => {}
        }
    }
}

yapfast_plugin!(ShowHiddenChannels);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_have_names() {
        assert_eq!(kind_name(2), "voice");
        assert_eq!(kind_name(13), "stage");
        assert_eq!(kind_name(0), "text");
        assert_eq!(kind_icon(2), "volume");
    }

    #[test]
    fn view_channel_allows_count() {
        let overwrites = vec![
            ("10".to_owned(), false, VIEW_CHANNEL, 0),
            ("11".to_owned(), false, 0, VIEW_CHANNEL),
            ("42".to_owned(), true, VIEW_CHANNEL | 1, 0),
            ("43".to_owned(), true, 0, 0),
        ];
        let (roles, members) = who_can_see(&overwrites);
        assert_eq!(roles, vec!["10".to_owned()]);
        assert_eq!(members, 1);
    }

    #[test]
    fn rooms_name_their_server() {
        assert_eq!(server_of_room("discord:5:6").as_deref(), Some("discord:5"));
        assert_eq!(server_of_room("discord:@me:6"), None);
    }

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["menus"].as_array().map(Vec::len), Some(2));
    }
}
