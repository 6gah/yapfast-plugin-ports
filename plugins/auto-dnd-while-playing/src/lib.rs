//! Auto DND While Playing: your status changes while a game runs.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's
//! AutoDNDWhilePlaying and BetterDiscord's AutoDNDOnGame and GameZen (GPL-3.0);
//! no code of them is used. Yapfast says when a game starts and stops
//! (`game_start`, `game_stop`); the plugin keeps which games are running, asks
//! `account.me` what the status is, sets another with `discord.set_status`,
//! and puts one back when the last game has been gone for the wait the
//! person chose. Nothing polls: only events and two one-shot timers.

use kit::{Host, form, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::timers;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Games remembered as seen, for the page's list; listed ones always stay.
const SEEN_MOST: usize = 60;
/// Games on the list.
const LISTED_MOST: usize = 256;
/// How long a restart waits for Yapfast to say which games are running.
/// BetterDiscord resets its count of automatic changes every ten minutes.
const WINDOW_MS: u64 = 10 * 60 * 1000;

/// A status as the person reads it.
pub fn status_name(status: &str) -> &'static str {
    match status {
        "online" => "Online",
        "idle" => "Idle",
        "dnd" => "Do Not Disturb",
        "invisible" => "Invisible",
        _ => "Online",
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim()) || a.trim().to_lowercase() == b.trim().to_lowercase()
}

pub fn on_list(list: &[String], name: &str) -> bool {
    list.iter().any(|listed| same(listed, name))
}

/// Whether a game counts, by the mode and the list.
pub fn counts(mode: &str, list: &[String], name: &str) -> bool {
    match mode {
        "allow" => on_list(list, name),
        "block" => !on_list(list, name),
        _ => true,
    }
}

/// Whether a game starting changes the status, given the one set now.
pub fn should_switch(current: &str, target: &str, skip_invisible: bool) -> bool {
    current != target && !(skip_invisible && current == "invisible")
}

/// The status to put back, if any: none when the person changed it
/// themselves meanwhile (it is neither the one this plugin set nor the one it
/// replaced) or when it already is what would come back.
pub fn put_back(current: &str, target: &str, saved: &str, after: &str, keep_manual: bool) -> Option<String> {
    if keep_manual && current != target && current != saved {
        return None;
    }
    let to = if after == "previous" { saved } else { after };
    (to != current).then(|| to.to_owned())
}

fn hex(name: &str) -> String {
    name.bytes().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<String> {
    if text.len() % 2 != 0 || !text.is_ascii() {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok()).collect();
    String::from_utf8(bytes?).ok()
}

/// A game's name as the list keeps it.
pub fn tidy(name: &str) -> String {
    name.trim().chars().take(100).collect()
}

fn status_of(answer: &HostReturn) -> Option<String> {
    match answer {
        HostReturn::Ok(me) => me["status"].as_str().map(str::to_owned),
        _ => None,
    }
}

#[derive(Default)]
struct Dnd {
    host: Host,
    /// Games running that count.
    playing: Vec<String>,
    /// Whether this plugin changed the status, and the one it replaced.
    switched: bool,
    saved: String,
    /// What is typed in the page's add field.
    draft: String,
    /// BetterDiscord's `statusChangeCount`: games that switched the status in this window, and when it began.
    changes: u32,
    window: u64,
}

impl Dnd {
    fn list(&self) -> Vec<String> {
        self.host.get("listed").unwrap_or_default()
    }

    fn seen(&self) -> Vec<String> {
        self.host.get("seen").unwrap_or_default()
    }

    fn keep_playing(&mut self) {
        let playing = self.playing.clone();
        self.host.put("playing", &playing);
    }

    fn keep_switched(&mut self) {
        if self.switched {
            self.host.put("switched", &true);
            let saved = self.saved.clone();
            self.host.put("saved", &saved);
        } else {
            self.host.remove("switched");
            self.host.remove("saved");
        }
    }

    /// BetterDiscord's `updateStatus` guard: with the limit reached, no change is made until the ten minutes are up.
    fn may_change(&mut self) -> bool {
        let now = kit::now_ms();
        if self.window == 0 || now.saturating_sub(self.window) >= WINDOW_MS {
            self.window = now;
            self.changes = 0;
        }
        let limit = self.host.integer("change_limit").clamp(0, 1000) as u32;
        limit == 0 || self.changes < limit
    }

    fn note(&self, words: &str, icon: &str) {
        if self.host.boolean("toast") {
            ui::toast_icon(words, icon);
        }
    }

    /// Remembers a game seen, newest first, for the page.
    fn remember(&mut self, name: &str) {
        let list = self.list();
        let mut seen = self.seen();
        seen.retain(|known| !same(known, name));
        seen.insert(0, name.to_owned());
        let mut kept = 0;
        seen.retain(|known| {
            if on_list(&list, known) {
                return true;
            }
            kept += 1;
            kept <= SEEN_MOST
        });
        self.host.put("seen", &seen);
    }

    /// Asks for the status now; the answer, if it came at once, is handled here.
    fn ask_status(&mut self, tag: &str) {
        if let Some(answer) = self.host.ask(method::ACCOUNT_ME, json!({}), tag) {
            self.reply(tag, answer);
        }
    }

    fn game_start(&mut self, name: &str) {
        let name = tidy(name);
        if name.is_empty() {
            return;
        }
        self.remember(&name);
        let list = self.list();
        if !counts(&self.host.string("games_mode"), &list, &name) {
            return;
        }
        if !on_list(&self.playing, &name) {
            self.playing.push(name);
            self.keep_playing();
        }
        // Back in a game before the status went back: it stays.
        let _ = timers::cancel("revert");
        if self.switched {
            return;
        }
        let wait = self.host.integer("start_delay").clamp(0, 300) as u64;
        if wait == 0 {
            let _ = timers::cancel("begin");
            self.ask_status("me:begin");
        } else {
            let _ = timers::after(wait * 1000, "begin");
        }
    }

    fn game_stop(&mut self, name: &str) {
        let before = self.playing.len();
        self.playing.retain(|playing| !same(playing, name));
        if self.playing.len() != before {
            self.keep_playing();
        }
        if !self.playing.is_empty() {
            return;
        }
        let _ = timers::cancel("begin");
        if !self.switched {
            return;
        }
        let wait = self.host.integer("stop_delay").clamp(0, 600) as u64;
        if wait == 0 {
            let _ = timers::cancel("revert");
            self.ask_status("me:revert");
        } else {
            let _ = timers::cancel("revert");
            let _ = timers::after(wait * 1000, "revert");
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let current = status_of(&answer);
        match tag {
            "me:begin" => {
                // The last game went while the answer was on its way.
                if self.playing.is_empty() || self.switched {
                    return;
                }
                let target = self.host.string("status");
                if !self.may_change() {
                    log::info("Auto DND While Playing: the limit of changes is reached; the status is left as it is");
                    return;
                }
                // A status that can't be read is taken as Online, as the
                // original's fallback is.
                let current = current.unwrap_or_else(|| "online".to_owned());
                if !should_switch(&current, &target, self.host.boolean("skip_invisible")) {
                    return;
                }
                self.switched = true;
                self.changes += 1;
                self.saved = current;
                self.keep_switched();
                kit::post(method::DISCORD_SET_STATUS, json!({ "status": target }));
                let game = self.playing.first().cloned().unwrap_or_default();
                self.note(&format!("{game} is running: status set to {}", status_name(&target)), "gamepad");
            }
            "me:revert" => {
                if !self.playing.is_empty() || !self.switched {
                    return;
                }
                let target = self.host.string("status");
                let current = current.unwrap_or_else(|| target.clone());
                let back = put_back(&current, &target, &self.saved, &self.host.string("after"), self.host.boolean("keep_manual"));
                self.switched = false;
                self.saved.clear();
                self.keep_switched();
                let allowed = self.may_change();
                if let Some(back) = back.filter(|_| allowed) {
                    kit::post(method::DISCORD_SET_STATUS, json!({ "status": back }));
                    self.note(&format!("No game is running: status back to {}", status_name(&back)), "check");
                }
            }
            "me:startup" => {
                // BetterDiscord's Set Online on Startup: not already online, then online.
                if current.is_some_and(|current| current != "online") && self.may_change() {
                    kit::post(method::DISCORD_SET_STATUS, json!({ "status": "online" }));
                    self.note("Status changed to online on startup", "check");
                }
            }
            _ => {}
        }
    }

    fn draw_page(&self) {
        let mode = self.host.string("games_mode");
        let list = self.list();
        let mut rows = vec![ui::row([ui::muted("Your status changes while a game runs, and goes back after. Which games count is up to the list below.")])];
        rows.extend(form::sections(&[
            ("While playing", &["status", "start_delay", "skip_invisible"]),
            ("After the game", &["after", "stop_delay", "keep_manual"]),
            ("Startup and limit", &["startup_online", "change_limit"]),
            ("Games", &["games_mode"]),
        ]));
        let about = match mode.as_str() {
            "allow" => "On the list: your status changes while it runs.",
            "block" => "On the list: your status stays as it is while it runs.",
            _ => "The list isn't used while every game counts.",
        };
        // The games seen playing, then any listed that haven't been.
        let mut names = self.seen();
        for listed in &list {
            if !on_list(&names, listed) {
                names.push(listed.clone());
            }
        }
        let mut games = Vec::new();
        for name in &names {
            let mut row = ui::switch(&format!("game.{}", hex(name)), name, about, on_list(&list, name));
            if mode == "all" {
                row = ui::enabled(row, false);
            }
            games.push(ui::row([row]));
        }
        if games.is_empty() {
            games.push(ui::row([ui::empty_state("gamepad", "No games yet", "Games show here once Yapfast sees you play them. Or add one by its name below.")]));
        }
        games.push(ui::row([ui::setting_with("Add a game by its name", "As the game's name shows on your profile, such as Minecraft.", [ui::input("add.name", "Game name", &self.draft), ui::secondary("add.go", "Add")])]));
        rows.extend(ui::group("Game list", games));
        rows.extend(form::sections(&[("Messages", &["toast"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn toggle_game(&mut self, name: &str, on: bool) {
        let mut list = self.list();
        list.retain(|listed| !same(listed, name));
        if on && list.len() < LISTED_MOST {
            list.push(name.to_owned());
        }
        self.host.put("listed", &list);
    }

    fn input_widget(&mut self, id: &str, value: &str) {
        match id {
            "#opened" => self.draw_page(),
            "add.name" => self.draft = value.to_owned(),
            "add.go" => {
                let name = tidy(&self.draft);
                if !name.is_empty() {
                    self.toggle_game(&name, true);
                    let mut seen = self.seen();
                    if !on_list(&seen, &name) {
                        seen.insert(0, name);
                        self.host.put("seen", &seen);
                    }
                }
                self.draft.clear();
                self.draw_page();
            }
            _ => {
                if let Some(name) = id.strip_prefix("game.").and_then(unhex) {
                    self.toggle_game(&name, value == "true");
                    self.draw_page();
                }
            }
        }
    }
}

impl Plugin for Dnd {
    fn activate(&mut self, _ctx: &Context<'_>, activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.switched = self.host.get::<bool>("switched").unwrap_or(false);
        self.saved = self.host.get("saved").unwrap_or_default();
        self.playing = self.host.get("playing").unwrap_or_default();
        // An instance woken again after being put to sleep carries what it
        // knew; a fresh start of Yapfast does not know which games still run.
        if activation.state.is_none() {
            self.playing.clear();
            self.keep_playing();
            // What a game switched before Yapfast closed is not put back; BetterDiscord's
            // Set Online on Startup is the way out.
            self.switched = false;
            self.keep_switched();
            if self.host.boolean("startup_online") {
                self.ask_status("me:startup");
            }
        }
        Ok(())
    }

    fn deactivate(&mut self, _ctx: &Context<'_>) -> Result<Option<String>> {
        Ok(Some("kept".to_owned()))
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        match tag {
            "begin" => {
                if !self.playing.is_empty() && !self.switched {
                    self.ask_status("me:begin");
                }
            }
            "revert" => {
                if self.playing.is_empty() && self.switched {
                    self.ask_status("me:revert");
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let payload: Value = event.payload().clone();
        let name = payload["name"].as_str().unwrap_or_default().to_owned();
        match event.kind().to_string().as_str() {
            "game_start" => self.game_start(&name),
            "game_stop" => self.game_stop(&name),
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, value, .. } = input
            && slot == "settings.page"
        {
            self.input_widget(&id, &value);
        }
    }
}

yapfast_plugin!(Dnd);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_games_count() {
        let list = vec!["Minecraft".to_owned()];
        assert!(counts("all", &list, "Anything"));
        assert!(counts("allow", &list, "minecraft"));
        assert!(!counts("allow", &list, "Valorant"));
        assert!(!counts("block", &list, " Minecraft "));
        assert!(counts("block", &list, "Valorant"));
        assert!(!counts("allow", &[], "Valorant"));
    }

    #[test]
    fn switching_on_a_game() {
        assert!(should_switch("online", "dnd", true));
        assert!(!should_switch("dnd", "dnd", true), "already there");
        assert!(!should_switch("invisible", "dnd", true), "left alone");
        assert!(should_switch("invisible", "dnd", false));
    }

    #[test]
    fn putting_back() {
        assert_eq!(put_back("dnd", "dnd", "idle", "previous", true).as_deref(), Some("idle"));
        assert_eq!(put_back("dnd", "dnd", "idle", "online", true).as_deref(), Some("online"));
        assert_eq!(put_back("online", "dnd", "idle", "previous", true), None, "the person changed it");
        assert_eq!(put_back("online", "dnd", "idle", "previous", false).as_deref(), Some("idle"));
        assert_eq!(put_back("idle", "dnd", "idle", "previous", true), None, "already what comes back");
    }

    #[test]
    fn names_round_trip_through_widget_ids() {
        for name in ["Minecraft", "League of Legends", "Ünïcode 🎮", "a@b"] {
            let id = hex(name);
            assert!(!id.contains('@'));
            assert_eq!(unhex(&id).as_deref(), Some(name));
        }
        assert_eq!(unhex("zz"), None);
        assert_eq!(unhex("abc"), None);
    }

    #[test]
    fn the_manifest_page_covers_every_setting() {
        let sections: &[(&str, &[&str])] = &[
            ("a", &["status", "start_delay", "skip_invisible"]),
            ("b", &["after", "stop_delay", "keep_manual"]),
            ("e", &["startup_online", "change_limit"]),
            ("c", &["games_mode"]),
            ("d", &["toast"]),
        ];
        assert!(form::missing(MANIFEST, sections).is_empty());
        assert_eq!(tidy("  x  "), "x");
        assert_eq!(status_name("dnd"), "Do Not Disturb");
    }
}
