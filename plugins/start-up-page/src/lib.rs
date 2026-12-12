//! Start Up Page: opens the page you choose when Yapfast starts.
//!
//! A port of the BetterDiscord plugin StartUpPage by DevEvil (https://github.com/DevEvil99/StartUpPage-BetterDiscord-Plugin,
//! commit 36b79bce055fd3d60f81af1346a18b63a4809c10, version 1.3; the repository states no licence, so this is written from what
//! the plugin does and its settings, not from its code). The original goes to a path of Discord's web app once at start;
//! here the page is a conversation (`discord.open_room`) or one of Yapfast's own pages (`ui.open_page`, host-r20:
//! friends, requests, the DM home, favorites, a settings section), opened once with `startup.open` (one opening without a click in the first
//! minute after Yapfast starts).

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::timers;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// How long the opening is tried again (the account signs in and the sidebar fills a little after start).
const GIVE_UP_MS: u64 = 50_000;
const RETRY_MS: u64 = 2_000;

#[derive(Default)]
struct StartUpPage {
    host: Host,
    /// Done for this run: opened, or nothing to open (original `hasNavigated`).
    done: bool,
    /// When the tries began, in the plugin's own clock.
    began: u64,
    /// The sidebar's direct messages and groups: (room, name), for the page's drop-down.
    dms: Vec<(String, String)>,
}

/// What the startup page names, as the page it is: the place to open, or why there is none.
#[derive(Debug, PartialEq)]
enum Target {
    /// Yapfast's own start: nothing to open.
    Own,
    Room(String),
    /// One of Yapfast's own pages (`ui.open_page`, host-r20).
    Page(String),
    Missing(&'static str),
}

/// The settings sections `ui.open_page` knows (`settings/<section>`).
const SETTINGS_SECTIONS: &[&str] = &[
    "account", "voice", "messages", "accessibility", "notifications", "discord", "sounds", "advanced", "appearance", "themes", "games", "keybinds", "plugins", "about",
];

fn target(page: &str, dm: &str, server: &str, channel: &str, section: &str) -> Target {
    let some = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_owned());
    match page {
        "dm" => some(dm).map_or(Target::Missing("Pick a direct message or group in the plugin's settings"), Target::Room),
        "server" => some(server).map_or(Target::Missing("Pick a server in the plugin's settings"), Target::Room),
        "channel" => some(channel).map_or(Target::Missing("Pick a channel in the plugin's settings"), Target::Room),
        "friends" | "requests" | "dms" | "favorites" => Target::Page(page.to_owned()),
        "settings" => {
            let section = section.trim();
            if SETTINGS_SECTIONS.contains(&section) { Target::Page(format!("settings/{section}")) } else { Target::Page("settings".to_owned()) }
        }
        _ => Target::Own,
    }
}

fn page_name(page: &str) -> &'static str {
    match page {
        "dm" => "your direct message",
        "server" => "your server",
        "channel" => "your channel",
        "requests" => "Requests",
        "dms" => "Direct Messages",
        "favorites" => "Favorites",
        "settings" => "Settings",
        _ => "Friends",
    }
}

fn first_text(value: &Value) -> String {
    match value {
        Value::Array(list) => list.first().and_then(Value::as_str).unwrap_or_default().to_owned(),
        other => other.as_str().unwrap_or_default().to_owned(),
    }
}

impl StartUpPage {
    fn say(&self, words: &str, icon: &str) {
        if self.host.boolean("notify") {
            ui::toast_icon(words, icon);
        }
    }

    fn read_dms(&mut self) {
        if let HostReturn::Ok(Value::Array(rooms)) = kit::Request::new(method::ROOMS_LIST, json!({ "limit": 1000 })).call() {
            self.dms = rooms
                .iter()
                .filter(|r| r["dm"].as_bool().unwrap_or(false) || r["group"].as_bool().unwrap_or(false))
                .filter_map(|r| Some((r["id"].as_str()?.to_owned(), r["name"].as_str()?.to_owned())))
                .collect();
        }
    }

    /// One try at opening the page, now.
    fn open(&mut self) {
        if self.done {
            return;
        }
        let page = self.host.string("startup_page");
        let wanted = target(
            &page,
            &self.host.string("dm_room"),
            &first_text(&self.host.setting("server").unwrap_or_default()),
            &first_text(&self.host.setting("channel").unwrap_or_default()),
            &self.host.string("settings_page"),
        );
        let opened = match wanted {
            Target::Own => {
                self.done = true;
                return;
            }
            Target::Missing(why) => {
                self.done = true;
                self.say(why, "close");
                return;
            }
            Target::Page(page) => kit::Request::new(method::UI_OPEN_PAGE, json!({ "page": page })).call(),
            Target::Room(room) => kit::Request::new(method::DISCORD_OPEN_ROOM, json!({ "room": room })).call(),
        };
        match opened {
                HostReturn::Ok(_) => {
                    self.done = true;
                    self.say(&format!("Opened {}", page_name(&page)), "check");
                }
                _ => {
                    // Not signed in yet or not listed yet: again shortly, until the first minute is nearly over.
                    if kit::now_ms().saturating_sub(self.began) < GIVE_UP_MS {
                        let _ = timers::after(RETRY_MS, "retry");
                    } else {
                        self.done = true;
                        self.say("Couldn't open the startup page", "close");
                    }
                }
        }
    }

    fn page(&mut self) {
        self.read_dms();
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Startup page", [form(&["startup_page"])]);
        match self.host.string("startup_page").as_str() {
            "dm" => {
                let options: Vec<(String, String)> = self.dms.iter().map(|(_, name)| (name.clone(), String::new())).collect();
                let current = self.host.string("dm_room");
                let value = self.dms.iter().find(|(room, _)| *room == current).map(|(_, name)| name.as_str()).unwrap_or_default();
                rows.push(ui::row([ui::setting(
                    "Direct message or group",
                    "Opens it when Yapfast starts. Only used when the startup page is Direct message or group.",
                    ui::picker_with_icons("dm", "Direct message or group", &options, value),
                )]));
            }
            "server" => rows.push(form(&["server"])),
            "channel" => rows.push(form(&["channel"])),
            "settings" => rows.push(form(&["settings_page"])),
            _ => {}
        }
        rows.extend(ui::group("Notices", [form(&["notify"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for StartUpPage {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.began = kit::now_ms();
        self.page();
        // Turned on, or started with the account signed in: as the original's `start()`.
        self.open();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "account_ready" {
            self.open();
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "retry" {
            self.open();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, value, .. } = input
            && slot == "settings.page"
        {
            if id == "dm" {
                if let Some((room, _)) = self.dms.iter().find(|(_, name)| *name == value) {
                    let room = room.clone();
                    self.host.set("dm_room", room);
                }
            }
            self.page();
        }
    }
}

yapfast_plugin!(StartUpPage);

#[cfg(test)]
mod tests {
    use super::{Target, target};

    #[test]
    fn the_page_names_a_place() {
        assert_eq!(target("own", "", "", "", ""), Target::Own);
        assert_eq!(target("friends", "", "", "", ""), Target::Page("friends".into()));
        assert_eq!(target("dm", "discord:@me:7", "", "", ""), Target::Room("discord:@me:7".into()));
        assert_eq!(target("server", "", "discord:5", "", ""), Target::Room("discord:5".into()));
        assert_eq!(target("channel", "", "", "discord:5:6", ""), Target::Room("discord:5:6".into()));
        assert!(matches!(target("channel", "", "", " ", ""), Target::Missing(_)));
        assert_eq!(target("settings", "", "", "", "appearance"), Target::Page("settings/appearance".into()));
        assert_eq!(target("settings", "", "", "", "profiles"), Target::Page("settings".into()), "a section Yapfast has none of opens Settings itself");
        assert_eq!(target("favorites", "", "", "", ""), Target::Page("favorites".into()));
    }

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["settings"].as_array().map(Vec::len), Some(6));
    }
}
