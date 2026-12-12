//! Ignore Calls: calls from chosen people or group chats don't ring.
//!
//! A port of Equicord's IgnoreCalls (GPL-3.0-or-later, TheArmagan, thororen,
//! https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/ignoreCalls).
//! The original takes the ringing away for a DM or group chat on its list (for now, or for good) and puts an Ignore
//! button on an incoming call. Here `voice.ignore_call` (host-r20) keeps a room's calls from ringing or notifying
//! while Yapfast runs (the room still shows the call, so it can be joined), the menu rows and the page keep the two
//! lists, and `call_incoming` brings a toast with an Ignore button for a call from anyone else.

use std::collections::BTreeSet;

use kit::{Host, Request, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::timers;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Storage: the rooms ignored for good.
const ROOMS: &str = "rooms";
/// The toast about a ringing call: one at a time, the newest replaces it.
const RING_TOAST: &str = "toast";

/// A DM or group chat the sidebar lists.
#[derive(Clone, Debug, Default, PartialEq)]
struct Dm {
    id: String,
    name: String,
    group: bool,
}

#[derive(Default)]
struct IgnoreCalls {
    host: Host,
    /// Ignored until Yapfast closes (the original's temporary set).
    temporary: BTreeSet<String>,
    dms: Vec<Dm>,
    /// The room the ringing toast is about.
    ringing: Option<String>,
}

/// The rooms ignored for good, from storage.
fn stored(host: &Host) -> Vec<String> {
    host.get::<Vec<String>>(ROOMS).unwrap_or_default()
}

/// A room id as a widget id may carry it (an id takes no `@`): its channel number.
fn short(room: &str) -> &str {
    room.rsplit(':').next().unwrap_or(room)
}

fn ignore(room: &str, ignore: bool) {
    Request::new(method::VOICE_IGNORE_CALL, json!({ "room": room, "ignore": ignore })).post();
}

impl IgnoreCalls {
    fn permanent(&self) -> Vec<String> {
        stored(&self.host)
    }

    fn is_ignored(&self, room: &str) -> bool {
        self.temporary.contains(room) || self.permanent().iter().any(|r| r == room)
    }

    fn name_of(&self, room: &str) -> String {
        self.dms.iter().find(|dm| dm.id == room).map(|dm| dm.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "this conversation".to_owned())
    }

    fn list_dms(&mut self) {
        if let HostReturn::Ok(Value::Array(list)) = Request::new(method::ROOMS_LIST, json!({})).call() {
            self.dms = list
                .iter()
                .filter(|room| room["dm"].as_bool().unwrap_or(false))
                .filter_map(|room| {
                    Some(Dm {
                        id: room["id"].as_str()?.to_owned(),
                        name: room["name"].as_str().unwrap_or_default().to_owned(),
                        group: room["group"].as_bool().unwrap_or(false),
                    })
                })
                .collect();
        }
    }

    /// Ignored for now, or not any more.
    fn toggle_temporary(&mut self, room: &str) {
        let name = self.name_of(room);
        if self.temporary.remove(room) {
            if !self.permanent().iter().any(|r| r == room) {
                ignore(room, false);
            }
            ui::toast_icon(&format!("Calls from {name} ring again"), "phone");
        } else {
            self.temporary.insert(room.to_owned());
            ignore(room, true);
            ui::toast_icon(&format!("Calls from {name} are ignored until Yapfast closes"), "bell-off");
        }
        self.page();
    }

    /// Ignored for good, or not any more.
    fn toggle_permanent(&mut self, room: &str) {
        let name = self.name_of(room);
        let mut rooms = self.permanent();
        if let Some(at) = rooms.iter().position(|r| r == room) {
            rooms.remove(at);
            if !self.temporary.contains(room) {
                ignore(room, false);
            }
            ui::toast_icon(&format!("Calls from {name} ring again"), "phone");
        } else {
            rooms.push(room.to_owned());
            ignore(room, true);
            ui::toast_icon(&format!("Calls from {name} are always ignored"), "bell-off");
        }
        self.host.put(ROOMS, &rooms);
        self.page();
    }

    /// A call started ringing: ignored rooms say so (and are declined when asked); any other gets the Ignore button.
    fn incoming(&mut self, room: &str, caller_name: &str, group: bool) {
        let name = if group { self.name_of(room) } else if caller_name.is_empty() { self.name_of(room) } else { caller_name.to_owned() };
        if self.is_ignored(room) {
            if self.host.boolean("decline") {
                Request::new(method::VOICE_DECLINE, json!({ "room": room })).post();
            }
            if self.host.boolean("say") {
                ui::toast_icon(&format!("Ignored a call from {name}"), "bell-off");
            }
            return;
        }
        if !self.host.boolean("ignore_button") {
            return;
        }
        self.ringing = Some(room.to_owned());
        ui::set_slot(
            RING_TOAST,
            ui::tree([ui::row([ui::list_row(
                "",
                &ui::clip(&format!("{name} is calling"), 80),
                "Ignore keeps this call quiet",
                false,
                [ui::small(ui::secondary("ignore", "Ignore"))],
            )])]),
        );
    }

    /// The Ignore button: the room's calls go quiet for a while, then ring again.
    fn ignore_now(&mut self) {
        let Some(room) = self.ringing.take() else { return };
        ui::clear_slot(RING_TOAST);
        ignore(&room, true);
        let seconds = self.host.integer("ignore_seconds").clamp(10, 600) as u64;
        let _ = timers::after(seconds * 1000, &format!("ring:{room}"));
        if self.host.boolean("say") {
            ui::toast_icon(&format!("Ignoring {} for {seconds} seconds", self.name_of(&room)), "bell-off");
        }
    }

    /// The page: the two lists with Remove buttons, and a picker to add a DM or group for good.
    fn page(&mut self) {
        self.list_dms();
        let permanent = self.permanent();
        let mut rows = vec![ui::row([ui::muted("Right-click a DM or group chat and choose Ignore calls for now or Always ignore calls; calls from it then neither ring nor notify, and the conversation still shows the call so you can join it.")])];
        rows.extend(kit::form::sections(&[("An incoming call", &["ignore_button", "ignore_seconds", "decline", "say"])]));
        rows.push(ui::row([ui::caption(&if permanent.is_empty() { "Always ignored".to_owned() } else { format!("Always ignored \u{b7} {}", permanent.len()) })]));
        if permanent.is_empty() {
            rows.push(ui::row([ui::empty_state("bell-off", "Nobody yet", "Pick a DM or group chat below, or use its menu.")]));
        }
        for room in &permanent {
            let dm = self.dms.iter().find(|dm| dm.id == *room);
            let name = dm.map(|dm| dm.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "A conversation Yapfast no longer lists".to_owned());
            let sub = if dm.is_some_and(|dm| dm.group) { "Group chat" } else { "Direct message" };
            rows.push(ui::row([ui::list_row("", &name, sub, false, [ui::small(ui::danger(&format!("remove:{}", short(room)), "Remove"))])]));
        }
        let options: Vec<(String, String)> = self.dms.iter().filter(|dm| !permanent.contains(&dm.id)).map(|dm| (dm.name.clone(), String::new())).collect();
        if !options.is_empty() {
            rows.push(ui::row([ui::picker_with_icons("add", "Add a DM or group chat", &options, ""), ui::primary("add_go", "Always ignore")]));
        }
        if !self.temporary.is_empty() {
            rows.push(ui::row([ui::caption("Ignored until Yapfast closes")]));
            for room in self.temporary.clone() {
                let name = self.name_of(&room);
                rows.push(ui::row([ui::list_row("", &name, "For now", false, [ui::small(ui::ghost(&format!("untemp:{}", short(&room)), "Ring again"))])]));
            }
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for IgnoreCalls {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        for room in self.permanent() {
            ignore(&room, true);
        }
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "call_incoming" {
            let payload = event.payload();
            let room = payload["room"].as_str().unwrap_or_default().to_owned();
            let caller = payload["caller_name"].as_str().unwrap_or_default().to_owned();
            let group = payload["group"].as_bool().unwrap_or(false);
            if !room.is_empty() {
                self.list_dms();
                self.incoming(&room, &caller, group);
            }
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if let Some(room) = tag.strip_prefix("ring:")
            && !self.is_ignored(room)
        {
            ignore(room, false);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "ignore-calls-temp" => {
                self.list_dms();
                self.toggle_temporary(&target);
            }
            Input::Menu { action, target } if action == "ignore-calls-perm" => {
                self.list_dms();
                self.toggle_permanent(&target);
            }
            Input::Widget { slot, id, .. } if slot == RING_TOAST && id == "ignore" => self.ignore_now(),
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if let Some(number) = id.strip_prefix("remove:") {
                    if let Some(room) = self.permanent().into_iter().find(|room| short(room) == number) {
                        self.toggle_permanent(&room);
                    }
                } else if let Some(number) = id.strip_prefix("untemp:") {
                    if let Some(room) = self.temporary.iter().find(|room| short(room) == number).cloned() {
                        self.toggle_temporary(&room);
                    }
                } else if id == "add" {
                    self.host.put("picked", &value);
                } else if id == "add_go" {
                    let picked = self.host.get::<String>("picked").unwrap_or_default();
                    if let Some(dm) = self.dms.iter().find(|dm| dm.name == picked).cloned() {
                        self.toggle_permanent(&dm.id);
                    } else {
                        ui::toast_icon("Pick a DM or group chat first", "close");
                    }
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(IgnoreCalls);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["settings"].as_array().map(Vec::len), Some(4));
        assert_eq!(manifest["menus"].as_array().map(Vec::len), Some(2));
        assert!(manifest["activation"]["on"].as_array().unwrap().iter().any(|v| v == "event:call_incoming"));
    }

    #[test]
    fn names_come_from_the_sidebar() {
        let mut plugin = IgnoreCalls::default();
        plugin.dms.push(Dm { id: "discord:@me:2".into(), name: "Ann".into(), group: false });
        assert_eq!(plugin.name_of("discord:@me:2"), "Ann");
        assert_eq!(plugin.name_of("discord:@me:9"), "this conversation");
        assert_eq!(short("discord:@me:9"), "9");
    }
}
