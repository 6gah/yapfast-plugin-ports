//! Silent Typing: hide that you are typing.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's SilentTyping
//! and BetterDiscord's InvisibleTyping (all GPL-3.0); no code of them is
//! used. Yapfast asks the plugin before it sends "is typing..." for a
//! conversation (`typing_pre_send`); the plugin answers `block` to keep it
//! back. Where that happens is a list of servers, channels and DMs picked by
//! name: typing is hidden everywhere except the list, or only in the list.

use std::collections::HashMap;

use kit::scope::{self, Labels, Named, Picker, Scope};
use kit::text::{is_dm, room_parts};
use kit::{Host, ui};
use yapfast_pdk::prelude::*;
use yapfast_pdk::timers;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The settings page's forms: a caption over the manifest form of its keys.
const BEFORE: &[(&str, &[&str])] = &[("Hiding my typing", &["hide"])];
const AFTER: &[(&str, &[&str])] = &[("Exceptions", &["after_servers", "after_dms", "in_voice"]), ("The button and the menu", &["show_button", "click", "composer_menu", "toast"])];

/// Where in the list a conversation is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    No,
    Channel,
    Server,
}

/// The server of a Discord room, none for a DM or a room Yapfast doesn't know.
pub fn server_of(room: &str) -> Option<&str> {
    room_parts(room).map(|(server, _)| server).filter(|server| *server != "@me")
}

/// Whether the list names the room itself, or its server.
pub fn listed(scope: &Scope, room: &str) -> Listed {
    if scope.channels.iter().any(|channel| channel.id == room) {
        Listed::Channel
    } else if server_of(room).is_some_and(|server| scope.servers.iter().any(|listed| listed.id == server)) {
        Listed::Server
    } else {
        Listed::No
    }
}

/// Why typing is hidden or shown in a conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The master switch is off.
    Off,
    /// Connected to this conversation's call.
    Voice,
    /// A message was sent here a moment ago.
    Recent,
    /// The list decides: on it, through its channel or its server, or not.
    List(Listed),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub hidden: bool,
    pub why: Why,
}

/// What decides one conversation.
pub struct Rules<'a> {
    pub hide: bool,
    pub scope: &'a Scope,
    pub in_voice: bool,
    pub voice_room: Option<&'a str>,
    pub after_servers: u64,
    pub after_dms: u64,
    /// When the person last sent a message here, in ms.
    pub last_sent: Option<u64>,
    pub now: u64,
}

pub fn decide(rules: &Rules, room: &str) -> Verdict {
    if !rules.hide {
        return Verdict { hidden: false, why: Why::Off };
    }
    if rules.in_voice && rules.voice_room == Some(room) {
        return Verdict { hidden: false, why: Why::Voice };
    }
    let window = if is_dm(room) { rules.after_dms } else { rules.after_servers };
    if window > 0 && rules.last_sent.is_some_and(|sent| rules.now < sent.saturating_add(window * 1000)) {
        return Verdict { hidden: false, why: Why::Recent };
    }
    Verdict { hidden: rules.scope.covers(room), why: Why::List(listed(rules.scope, room)) }
}

/// The button's tooltip, as Equicord's says it: what it does, and where from.
pub fn tooltip(verdict: Verdict) -> String {
    let place = |listed: Listed| match listed {
        Listed::Channel => "this channel",
        Listed::Server => "this server",
        Listed::No => "everywhere else",
    };
    match verdict.why {
        Why::Off => "Typing visible (hiding is off)".into(),
        Why::Voice => "Typing visible: you are in this call".into(),
        Why::Recent => "Typing visible for a moment: you just sent a message".into(),
        Why::List(listed) if verdict.hidden => format!("Typing hidden ({})", if listed == Listed::No { "here" } else { place(listed) }),
        Why::List(listed) => format!("Typing visible ({})", place(listed)),
    }
}

#[derive(Default)]
struct Typing {
    host: Host,
    picker: Picker,
    /// The open conversation, and its name as the sidebar shows it.
    room: String,
    room_name: String,
    /// The call the account is in.
    voice_room: Option<String>,
    /// When the person last sent in each conversation, while a window is set.
    sent: HashMap<String, u64>,
    /// Conversations sent in whose time is the hook's best guess and gets read
    /// properly by the "stamp" timer, outside the 25 ms hook.
    unstamped: Vec<String>,
    /// The time as last read. The two hooks take it from here and ask the app
    /// nothing: a late answer from the typing hook lets "is typing..." out.
    clock: kit::Clock,
}

impl Typing {
    fn verdict(&self, room: &str, now: u64) -> Verdict {
        let rules = Rules {
            hide: self.host.boolean("hide"),
            scope: &self.picker.scope,
            in_voice: self.host.boolean("in_voice"),
            voice_room: self.voice_room.as_deref(),
            after_servers: self.host.integer("after_servers").max(0) as u64,
            after_dms: self.host.integer("after_dms").max(0) as u64,
            last_sent: self.sent.get(room).copied(),
            now,
        };
        decide(&rules, room)
    }

    fn save(&mut self) {
        let scope = self.picker.scope.clone();
        self.host.put(self.picker.name(), &scope);
    }

    /// How long typing shows after a send in a conversation, in ms.
    fn window_ms(&self, room: &str) -> u64 {
        let seconds = if is_dm(room) { self.host.integer("after_dms") } else { self.host.integer("after_servers") };
        seconds.max(0) as u64 * 1000
    }

    /// One timer for the next window to end, so the button follows and the
    /// clock is read again just then: the hooks use the last one read. A timer
    /// of the same tag replaces the one before, so it is set for the earliest
    /// end and set again when that fires.
    fn arm_window(&self, now: u64) {
        let next = self.sent.iter().map(|(room, at)| at.saturating_add(self.window_ms(room))).filter(|end| *end > now).min();
        if let Some(end) = next {
            let _ = timers::after(end - now + 25, "window");
        }
    }

    /// The button beside the composer for the open conversation.
    fn draw(&self) {
        if !self.host.boolean("show_button") || self.room.is_empty() {
            ui::clear_slot("composer");
            return;
        }
        let verdict = self.verdict(&self.room, self.clock.read());
        let button = if verdict.hidden {
            // The original's struck icon is red while typing is hidden.
            let mut struck = ui::icon_button("toggle", "pencil-off", &tooltip(verdict));
            struck["tone"] = "danger".into();
            // A composer button draws its tone only while it is selected.
            struck["selected"] = true.into();
            struck
        } else {
            ui::icon_button("toggle", "pencil", &tooltip(verdict))
        };
        ui::set_slot("composer", ui::tree([ui::row([button])]));
    }

    fn say(&self, words: &str, icon: &str) {
        if self.host.boolean("toast") {
            ui::toast_icon(words, icon);
        }
    }

    /// What the conversation is called in words: `#general`, or the person's name.
    fn called(&self, room: &str) -> String {
        let name = if room == self.room && !self.room_name.is_empty() {
            self.room_name.clone()
        } else {
            match self.picker.candidate("channels", room) {
                Some(named) => named.name.split(" \u{b7} ").next().unwrap_or_default().to_owned(),
                None => return "this conversation".into(),
            }
        };
        if is_dm(room) || name.starts_with('#') { name } else { format!("#{name}") }
    }

    /// Hides or shows typing everywhere: the master switch.
    fn flip_global(&mut self) -> String {
        let hide = !self.host.boolean("hide");
        self.host.set("hide", hide);
        if hide { "Your typing is hidden".into() } else { "Your typing is shown everywhere".into() }
    }

    /// Flips what the list says about one channel or DM.
    fn flip_channel(&mut self, room: &str) -> String {
        let here = self.called(room);
        match listed(&self.picker.scope, room) {
            Listed::Server => return "Its server is on the list: change it from the server instead.".into(),
            Listed::Channel => self.picker.scope.channels.retain(|channel| channel.id != room),
            Listed::No => {
                let named = self.picker.candidate("channels", room).unwrap_or_else(|| Named { id: room.to_owned(), name: here.clone(), icon: String::new() });
                self.picker.scope.channels.push(named);
            }
        }
        self.save();
        self.report(room, &here)
    }

    /// Flips what the list says about the room's server.
    fn flip_server(&mut self, room: &str) -> String {
        let Some(server) = server_of(room).map(str::to_owned) else {
            return "Direct messages have no server.".into();
        };
        let name = self.picker.server_names.get(&server).cloned().unwrap_or_else(|| "this server".into());
        if self.picker.scope.servers.iter().any(|listed| listed.id == server) {
            self.picker.scope.servers.retain(|listed| listed.id != server);
        } else {
            let icon = self.picker.server_icons.get(&server).cloned().unwrap_or_default();
            self.picker.scope.servers.push(Named { id: server, name: name.clone(), icon });
        }
        self.save();
        self.report(room, &name)
    }

    /// What a flip did, in words, for the place it was about.
    fn report(&self, room: &str, place: &str) -> String {
        let verdict = self.verdict(room, 0);
        let hidden = self.picker.scope.covers(room);
        let words = if hidden { "hidden" } else { "shown" };
        if verdict.why == Why::Off {
            return format!("Your typing will be {words} in {place}, once hiding is on");
        }
        format!("Your typing is {words} in {place}")
    }

    /// Does one of the three flips; the words to say.
    fn flip(&mut self, kind: &str, room: &str) -> String {
        match kind {
            "global" => self.flip_global(),
            "server" => self.flip_server(room),
            _ => self.flip_channel(room),
        }
    }

    fn act(&mut self, kind: &str, room: &str) {
        let words = self.flip(kind, room);
        self.say(&words, if kind == "global" { "pencil-off" } else { "pencil" });
        kit::redecorate();
        self.page();
        self.draw();
    }

    fn page(&mut self) {
        let mut rows = vec![ui::row([ui::muted(
            "Yapfast stops saying that you're typing, in the places below. Nothing else about your messages changes.",
        )])];
        rows.extend(kit::form::sections(BEFORE));
        rows.push(ui::row([ui::caption("Where")]));
        rows.extend(self.picker.rows("Hidden everywhere except what you list, or only in what you list."));
        rows.push(ui::row([ui::setting_with("Start over", "Takes every server, channel and DM off the list.", [ui::secondary("reset", "Clear the list")])]));
        rows.extend(kit::form::sections(AFTER));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh_page(&mut self) {
        self.picker.refresh(&mut self.host);
        self.page();
    }

    fn labels() -> Labels {
        Labels {
            mode: "Hide my typing".into(),
            except: scope::EXCEPT.into(),
            only: scope::ONLY.into(),
            servers: "Servers".into(),
            channels: "Channels, DMs and people".into(),
            empty_except: "None yet, so your typing is hidden everywhere.".into(),
            empty_only: "None yet, so your typing shows everywhere.".into(),
        }
    }

    /// One command: what it did, as the notice says it.
    fn run(&mut self, command: &Command) -> Result<Reply> {
        let room = command.room.clone().unwrap_or_else(|| self.room.clone());
        if command.name == "silenttype" {
            let hide = command.boolean("value").unwrap_or(!self.host.boolean("hide"));
            self.host.set("hide", hide);
            self.draw();
            return Ok(Reply::notice(if hide { "Silent typing enabled!" } else { "Silent typing disabled!" }));
        }
        let mut said = Vec::new();
        if let Some(kind) = command.string("toggle") {
            said.push(self.flip(kind, &room));
        }
        if let Some(by_default) = command.boolean("hidden_by_default") {
            self.picker.scope.allow = !by_default;
            self.save();
            said.push(if by_default { "Your typing is hidden everywhere except the list".into() } else { "Your typing is hidden only where the list says".into() });
        }
        if let Some(button) = command.boolean("button") {
            self.host.set("show_button", button);
            said.push(if button { "The button is shown".into() } else { "The button is hidden".into() });
        }
        if let Some(menu) = command.boolean("menu") {
            self.host.set("composer_menu", menu);
            said.push(if menu { "The composer's menu rows are shown".into() } else { "The composer's menu rows are hidden".into() });
        }
        if said.is_empty() {
            let verdict = self.verdict(&room, self.clock.read());
            said.push(tooltip(verdict));
        }
        self.page();
        self.draw();
        Ok(Reply::notice(said.join(". ")))
    }
}

impl Plugin for Typing {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now: the typing hook has 10 ms and asks nothing.
        self.host.read_all();
        self.picker = Picker::default().labels(Self::labels());
        self.picker.load(&self.host);
        self.refresh_page();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        self.clock.read();
        let mut redraw = false;
        for (tag, answer) in &answers.replies {
            if self.picker.answered(tag, answer) {
                redraw = true;
            }
        }
        if answers.touched() {
            self.page();
            self.draw();
        }
        if redraw {
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.clock.see(event.at());
        match &event {
            Event::RoomSelected(_) => {
                self.clock.read();
                self.room = event.room().unwrap_or_default().to_owned();
                let payload = event.payload();
                self.room_name = payload["name"].as_str().or(payload["room_name"].as_str()).unwrap_or_default().to_owned();
                self.draw();
            }
            Event::Other(envelope) if envelope.kind.to_string() == "voice_state" => {
                self.voice_room = envelope.payload["room"].as_str().map(str::to_owned);
                if self.host.boolean("in_voice") {
                    self.draw();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        match hook.hook {
            HookKind::TypingPreSend => {
                let Some(typing) = hook.typing() else { return Ok(HookOutcome::unchanged()) };
                // Nothing is asked of the app here (the hook has 25 ms): the
                // settings were read at activate and the clock is kept, and it
                // matters only where a message was sent a moment ago.
                let now = if self.sent.contains_key(&typing.room) { self.clock.last() } else { 0 };
                if self.verdict(&typing.room, now).hidden {
                    return Ok(HookOutcome::block("Hiding that you are typing"));
                }
                Ok(HookOutcome::unchanged())
            }
            HookKind::MessagePreSend => {
                // A message going out opens the window where typing shows.
                if let Some(draft) = hook.draft() {
                    let window = if is_dm(&draft.room) { self.host.integer("after_dms") } else { self.host.integer("after_servers") };
                    if window > 0 {
                        // No call to the app in the hook: the time is the last one
                        // read, and the "stamp" timer sets it right a moment later.
                        self.sent.insert(draft.room.clone(), self.clock.last());
                        self.unstamped.push(draft.room.clone());
                        let _ = timers::after(50, "stamp");
                    }
                }
                Ok(HookOutcome::unchanged())
            }
            _ => Ok(HookOutcome::unchanged()),
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "stamp" {
            let now = self.clock.read();
            for room in std::mem::take(&mut self.unstamped) {
                if let Some(at) = self.sent.get_mut(&room) {
                    *at = now;
                }
            }
            self.arm_window(now);
            self.draw();
        } else if tag == "window" {
            let now = self.clock.read();
            self.sent.retain(|_, at| now < at.saturating_add(3_600_000));
            self.arm_window(now);
            self.draw();
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        self.run(&command)
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, value, subject } => match slot.as_str() {
                "composer" if id == "toggle" => {
                    let kind = self.host.string("click");
                    let room = if subject.is_empty() { self.room.clone() } else { subject };
                    self.act(&kind, &room);
                }
                "settings.page" => {
                    if id == "#opened" {
                        self.refresh_page();
                    } else if id == "reset" {
                        self.picker.scope.servers.clear();
                        self.picker.scope.channels.clear();
                        self.save();
                        self.page();
                        self.draw();
                    } else if self.picker.input(&mut self.host, &id, &value) {
                        self.page();
                        self.draw();
                    } else if self.picker.take_redraw() {
                        self.page();
                    }
                }
                _ => {}
            },
            Input::Menu { action, target } => {
                let room = if target.is_empty() { self.room.clone() } else { target.clone() };
                match action.as_str() {
                    "global" => self.act("global", &room),
                    "composer_channel" | "channel" => self.act("channel", &room),
                    "composer_server" => self.act("server", &room),
                    // A server's own menu names the server, not a room.
                    "server" => self.act_server_id(&target),
                    _ => {}
                }
            }
            Input::Keybind { action } => match action.as_str() {
                "toggle" => self.act("global", &self.room.clone()),
                "toggle_channel" => self.act("channel", &self.room.clone()),
                "toggle_server" => self.act("server", &self.room.clone()),
                _ => {}
            },
            _ => {}
        }
    }
}

impl Typing {
    /// A server's menu: its subject is the server's id. A room of it stands
    /// in, since a room names its server.
    fn act_server_id(&mut self, server: &str) {
        self.act("server", &format!("discord:{server}:0"));
    }
}

yapfast_plugin!(Typing);

#[cfg(test)]
mod tests {
    use super::*;

    fn named(id: &str) -> Named {
        Named { id: id.into(), name: id.into(), icon: String::new() }
    }

    fn rules(scope: &Scope) -> Rules<'_> {
        Rules { hide: true, scope, in_voice: false, voice_room: None, after_servers: 0, after_dms: 0, last_sent: None, now: 100_000 }
    }

    #[test]
    fn hidden_everywhere_until_the_list_says_otherwise() {
        let none = Scope::default();
        assert!(decide(&rules(&none), "discord:1:2").hidden);
        let shown = Scope { servers: vec![named("1")], channels: vec![named("discord:3:4")], ..Scope::default() };
        assert_eq!(decide(&rules(&shown), "discord:1:2"), Verdict { hidden: false, why: Why::List(Listed::Server) });
        assert_eq!(decide(&rules(&shown), "discord:3:4"), Verdict { hidden: false, why: Why::List(Listed::Channel) });
        assert_eq!(decide(&rules(&shown), "discord:3:5"), Verdict { hidden: true, why: Why::List(Listed::No) });
        let only = Scope { allow: true, ..shown };
        assert!(decide(&rules(&only), "discord:1:2").hidden);
        assert!(!decide(&rules(&only), "discord:3:5").hidden, "a DM or channel off the list shows in an only-list");
        assert!(!decide(&rules(&only), "discord:@me:9").hidden);
    }

    #[test]
    fn the_master_switch_the_call_and_the_window_show_it() {
        let scope = Scope::default();
        let off = Rules { hide: false, ..rules(&scope) };
        assert_eq!(decide(&off, "discord:1:2").why, Why::Off);
        let call = Rules { in_voice: true, voice_room: Some("discord:1:2"), ..rules(&scope) };
        assert_eq!(decide(&call, "discord:1:2"), Verdict { hidden: false, why: Why::Voice });
        assert!(decide(&call, "discord:1:3").hidden, "another channel's chat");
        let off_call = Rules { in_voice: false, voice_room: Some("discord:1:2"), ..rules(&scope) };
        assert!(decide(&off_call, "discord:1:2").hidden, "the switch for it is off");
        let sent = Rules { after_servers: 10, after_dms: 0, last_sent: Some(95_000), ..rules(&scope) };
        assert_eq!(decide(&sent, "discord:1:2").why, Why::Recent);
        assert!(decide(&Rules { now: 106_000, ..sent }, "discord:1:2").hidden, "ten seconds are over");
        let dm = Rules { after_servers: 10, after_dms: 0, last_sent: Some(99_000), ..rules(&scope) };
        assert!(decide(&dm, "discord:@me:5").hidden, "DMs have their own window");
        assert_eq!(decide(&Rules { after_dms: 5, ..dm }, "discord:@me:5").why, Why::Recent);
    }

    #[test]
    fn tooltips_say_why() {
        assert_eq!(tooltip(Verdict { hidden: true, why: Why::List(Listed::No) }), "Typing hidden (here)");
        assert_eq!(tooltip(Verdict { hidden: false, why: Why::List(Listed::Server) }), "Typing visible (this server)");
        assert_eq!(tooltip(Verdict { hidden: false, why: Why::Off }), "Typing visible (hiding is off)");
    }

    #[test]
    fn rooms_have_servers() {
        assert_eq!(server_of("discord:12:34"), Some("12"));
        assert_eq!(server_of("discord:@me:34"), None);
        assert_eq!(server_of("matrix:x"), None);
    }
}
