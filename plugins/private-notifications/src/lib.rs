//! Private Notifications: what a notification says is kept off a screen
//! someone else can see.
//!
//! Made for Yapfast; no other mod has a plugin like it. Yapfast asks the
//! plugin before it shows a notification about a message
//! (`notification_pre_show`, the `notifications.intercept` capability); the
//! plugin answers with the title and words to show instead, or that it should
//! not show at all.

use kit::scope::{Labels, Named, Picker};
use kit::text::room_parts;
use kit::{Host, ui};
use yapfast_pdk::hook::{NotificationPending, ToastPending};
use yapfast_pdk::prelude::*;
use yapfast_pdk::timers;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const BEFORE: &[(&str, &[&str])] = &[("Private notifications", &["enabled", "level", "when", "sharing_level", "also_camera", "hide_avatar", "other_plugins"])];
const WORDS: &[(&str, &[&str])] = &[(
    "What they say instead",
    &["title_text", "body_text", "title_sender", "body_sender", "title_place", "body_place"],
)];
const AFTER: &[(&str, &[&str])] = &[("The button, the menus and the toast", &["show_button", "menus", "toast"])];

/// How much of a notification stays hidden, from nothing to all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Yapfast's own notification.
    Show,
    /// The message text is replaced.
    Text,
    /// The text and who sent it.
    Sender,
    /// The text, the sender, the server and the channel.
    Place,
    /// No notification at all.
    None,
}

pub const LEVELS: [Level; 5] = [Level::Show, Level::Text, Level::Sender, Level::Place, Level::None];

impl Level {
    pub fn parse(text: &str) -> Option<Level> {
        match text {
            "show" | "full" => Some(Level::Show),
            "text" => Some(Level::Text),
            "sender" => Some(Level::Sender),
            "place" => Some(Level::Place),
            "none" => Some(Level::None),
            _ => None,
        }
    }

    /// The name a list is stored under and the value a setting holds.
    pub fn key(self) -> &'static str {
        match self {
            Level::Show => "show",
            Level::Text => "text",
            Level::Sender => "sender",
            Level::Place => "place",
            Level::None => "none",
        }
    }

    /// The words for the segmented control over the lists.
    pub fn short(self) -> &'static str {
        match self {
            Level::Show => "Show all",
            Level::Text => "Hide text",
            Level::Sender => "Hide sender",
            Level::Place => "Hide all",
            Level::None => "Don't show",
        }
    }

    /// What was hidden, after "Hid".
    pub fn what(self) -> &'static str {
        match self {
            Level::Text => "the message of",
            Level::Sender => "the message and sender of",
            _ => "everything about",
        }
    }

    /// What the level does, in a sentence's middle.
    pub fn says(self) -> &'static str {
        match self {
            Level::Show => "show everything",
            Level::Text => "hide the message text",
            Level::Sender => "hide the text and who sent it",
            Level::Place => "hide everything, even the server and channel",
            Level::None => "not show the notification",
        }
    }

    fn list(self) -> String {
        format!("ov_{}", self.key())
    }
}

/// The server of a Discord room, none for a DM or a room Yapfast doesn't know.
pub fn server_of(room: &str) -> Option<&str> {
    room_parts(room).map(|(server, _)| server).filter(|server| *server != "@me")
}

/// Where a notification came from, as its title says it: Yapfast's title is
/// `Name in #channel (Server)`, `Name in Group` or only `Name` for a DM.
pub fn place_of(title: &str, sender: &str) -> String {
    if sender.is_empty() {
        return String::new();
    }
    title.strip_prefix(sender).and_then(|rest| rest.strip_prefix(" in ")).unwrap_or_default().trim().to_owned()
}

/// A template with `{title}`, `{sender}` and `{place}` put in. A value is
/// never searched for placeholders again, so a name that looks like one stays
/// as it is. With no place, a " in " or " from " just before `{place}` goes
/// too, so "New message in {place}" reads "New message".
pub fn fill(template: &str, title: &str, sender: &str, place: &str) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let (value, len) = if tail.starts_with("{title}") {
            (Some(title), 7)
        } else if tail.starts_with("{sender}") {
            (Some(sender), 8)
        } else if tail.starts_with("{place}") {
            (Some(place), 7)
        } else {
            (None, 1)
        };
        match value {
            Some(value) => {
                if value.is_empty() && tail.starts_with("{place}") {
                    for joiner in [" in ", " from ", " at ", " of "] {
                        if out.ends_with(joiner) {
                            out.truncate(out.len() - joiner.len());
                            break;
                        }
                    }
                }
                out.push_str(value);
            }
            None => out.push('{'),
        }
        rest = &rest[at + len..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}

/// What a level puts in a notification: the templates it reads.
#[derive(Clone, Debug)]
pub struct Words {
    pub title: String,
    pub body: String,
}

/// The title and words a level shows instead, or `None` when the level shows
/// Yapfast's own (or nothing). A template that comes out empty shows a blank
/// line (host-r20 shows an empty title or body as given).
pub fn rewritten(level: Level, words: &Words, title: &str, sender: &str, place: &str) -> Option<(String, String)> {
    if matches!(level, Level::Show | Level::None) {
        return None;
    }
    Some((fill(&words.title, title, sender, place), fill(&words.body, title, sender, place)))
}

/// Whether a level leaves the sender's picture out: the picture gives the sender away.
pub fn drops_avatar(level: Level, hide_avatar: bool) -> bool {
    hide_avatar && level >= Level::Sender
}

fn default_words(level: Level) -> Words {
    match level {
        Level::Text => Words { title: "{title}".into(), body: "New message from {sender}".into() },
        Level::Sender => Words { title: "New message in {place}".into(), body: "Open Yapfast to read it".into() },
        _ => Words { title: "New message".into(), body: "Open Yapfast to read it".into() },
    }
}

/// What decides how one notification is shown.
pub struct Rules {
    pub enabled: bool,
    pub level: Level,
    /// Only while sharing.
    pub only_sharing: bool,
    pub sharing_level: Option<Level>,
    pub sharing: bool,
}

/// The level for a notification, given the place's own level if it has one.
/// `None`: Yapfast's notification stays as it is.
pub fn decide(rules: &Rules, own: Option<Level>) -> Option<Level> {
    if !rules.enabled || (rules.only_sharing && !rules.sharing) {
        return None;
    }
    let level = match own {
        Some(level) => level,
        None => match rules.sharing_level.filter(|_| rules.sharing) {
            Some(shared) => rules.level.max(shared),
            None => rules.level,
        },
    };
    (level != Level::Show).then_some(level)
}

#[derive(Default)]
struct Private {
    host: Host,
    /// One list of places for each level: `ov_show`, `ov_text`, ...
    lists: Vec<Picker>,
    /// Which list the page shows.
    view: usize,
    /// The open conversation.
    room: String,
    streaming: bool,
    video: bool,
    /// What was hidden, for the toast, said once the hook is over.
    said: Vec<String>,
}

impl Private {
    fn sharing(&self) -> bool {
        self.streaming || (self.host.boolean("also_camera") && self.video)
    }

    fn rules(&self) -> Rules {
        Rules {
            enabled: self.host.boolean("enabled"),
            level: Level::parse(&self.host.string("level")).unwrap_or(Level::Text),
            only_sharing: self.host.string("when") == "sharing",
            sharing_level: Level::parse(&self.host.string("sharing_level")),
            sharing: self.sharing(),
        }
    }

    /// The level the person gave this place: the room itself first, then its
    /// server.
    fn own_level(&self, room: &str) -> Option<Level> {
        let server = server_of(room);
        let by_room = LEVELS.iter().zip(&self.lists).find(|(_, list)| list.scope.channels.iter().any(|channel| channel.id == room));
        if let Some((level, _)) = by_room {
            return Some(*level);
        }
        let server = server?;
        LEVELS.iter().zip(&self.lists).find(|(_, list)| list.scope.servers.iter().any(|listed| listed.id == server)).map(|(level, _)| *level)
    }

    fn words(&self, level: Level) -> Words {
        let (title, body) = match level {
            Level::Text => ("title_text", "body_text"),
            Level::Sender => ("title_sender", "body_sender"),
            _ => ("title_place", "body_place"),
        };
        Words { title: self.host.string(title), body: self.host.string(body) }
    }

    /// The notification as it should show, or none for "leave it".
    fn answer(&mut self, n: &NotificationPending) -> Option<NotificationPending> {
        let level = decide(&self.rules(), self.own_level(&n.room))?;
        if level == Level::None {
            if self.host.boolean("toast") {
                self.said.push(format!("Held back a notification from {}", n.author_name));
            }
            return Some(NotificationPending { show: false, ..n.clone() });
        }
        let place = place_of(&n.title, &n.author_name);
        let (title, body) = rewritten(level, &self.words(level), &n.title, &n.author_name, &place)?;
        if self.host.boolean("toast") {
            self.said.push(format!("Hid {} a notification from {}", level.what(), n.author_name));
        }
        let avatar = n.avatar && !drops_avatar(level, self.host.boolean("hide_avatar"));
        Some(NotificationPending { title, body, avatar, ..n.clone() })
    }

    /// Another plugin's toast or notification as it should show (`toast_pre_show`, host-r20), or none for "leave it".
    fn answer_toast(&mut self, t: &ToastPending) -> Option<ToastPending> {
        if !self.host.boolean("other_plugins") {
            return None;
        }
        let own = (!t.room.is_empty()).then(|| self.own_level(&t.room)).flatten();
        let level = decide(&self.rules(), own)?;
        let poster = t.plugin.rsplit('.').next().unwrap_or(&t.plugin).to_owned();
        if level == Level::None {
            if self.host.boolean("toast") {
                self.said.push(format!("Held back a toast from {poster}"));
            }
            return Some(ToastPending { show: false, ..t.clone() });
        }
        // A toast's title is who or what it is about, its small line where from.
        let (title, text) = rewritten(level, &self.words(level), &t.title, &t.title, &t.from)?;
        if self.host.boolean("toast") {
            self.said.push(format!("Hid {} a toast from {poster}", level.what()));
        }
        let mut changed = ToastPending { text, ..t.clone() };
        if level >= Level::Sender {
            changed.title = title;
            if drops_avatar(level, self.host.boolean("hide_avatar")) {
                changed.avatar = String::new();
            }
        }
        if level >= Level::Place {
            changed.from = String::new();
        }
        Some(changed)
    }

    fn picker(&mut self, level: Level) -> &mut Picker {
        let at = LEVELS.iter().position(|l| *l == level).unwrap_or(0);
        &mut self.lists[at]
    }

    fn labels(_level: Level) -> Labels {
        Labels {
            servers: "Servers".into(),
            channels: "Channels, DMs and people".into(),
            empty_except: "None yet.".into(),
            empty_only: "None yet.".into(),
            ..Labels::default()
        }
    }

    fn new_lists(&mut self) {
        self.lists = LEVELS
            .iter()
            .map(|level| {
                let mut picker = Picker::named(&level.list()).labels(Self::labels(*level)).fixed(true);
                picker.load(&self.host);
                picker
            })
            .collect();
    }

    fn save(&mut self, level: Level) {
        let picker = self.picker(level);
        let (name, scope) = (picker.name().to_owned(), picker.scope.clone());
        self.host.put(&name, &scope);
    }

    /// A place is on one list at a time: the level just chosen takes it off
    /// the others.
    fn only_here(&mut self, keep: Level) {
        let (servers, channels): (Vec<String>, Vec<String>) = {
            let list = self.picker(keep);
            (list.scope.servers.iter().map(|n| n.id.clone()).collect(), list.scope.channels.iter().map(|n| n.id.clone()).collect())
        };
        for level in LEVELS.into_iter().filter(|level| *level != keep) {
            let list = self.picker(level);
            let before = (list.scope.servers.len(), list.scope.channels.len());
            list.scope.servers.retain(|n| !servers.contains(&n.id));
            list.scope.channels.retain(|n| !channels.contains(&n.id));
            if before != (list.scope.servers.len(), list.scope.channels.len()) {
                self.save(level);
            }
        }
    }

    /// The name a place is listed under, when any list has loaded it.
    fn named(&self, kind: &str, id: &str, fallback: &str) -> Named {
        for list in &self.lists {
            if let Some(named) = list.candidate(kind, id) {
                return named;
            }
        }
        let name = if kind == "servers" { self.lists.iter().find_map(|l| l.server_names.get(id).cloned()) } else { None };
        let icon = if kind == "servers" { self.lists.iter().find_map(|l| l.server_icons.get(id).cloned()).unwrap_or_default() } else { String::new() };
        Named { id: id.to_owned(), name: name.unwrap_or_else(|| fallback.to_owned()), icon }
    }

    /// Gives a place its next level: none, then show, hide the text, ... and
    /// back to none. What was said.
    fn cycle(&mut self, kind: &str, id: &str) -> String {
        let listed = |level: Level, this: &Private| {
            let list = &this.lists[LEVELS.iter().position(|l| *l == level).unwrap_or(0)];
            let entries = if kind == "servers" { &list.scope.servers } else { &list.scope.channels };
            entries.iter().any(|n| n.id == id)
        };
        let now = LEVELS.iter().copied().find(|level| listed(*level, self));
        let next = match now {
            None => Some(Level::Show),
            Some(level) => LEVELS.iter().copied().find(|next| *next > level),
        };
        let fallback = if kind == "servers" { "this server" } else { "this conversation" };
        let named = self.named(kind, id, fallback);
        let name = named.name.clone();
        if let Some(level) = now {
            let list = self.picker(level);
            if kind == "servers" {
                list.scope.servers.retain(|n| n.id != id);
            } else {
                list.scope.channels.retain(|n| n.id != id);
            }
            self.save(level);
        }
        match next {
            Some(level) => {
                let list = self.picker(level);
                if kind == "servers" {
                    list.scope.servers.push(named);
                } else {
                    list.scope.channels.push(named);
                }
                self.save(level);
                format!("Notifications from {name} will {}", level.says())
            }
            None => format!("Notifications from {name} use the level in settings again"),
        }
    }

    fn say(&self, words: &str, icon: &str) {
        ui::toast_icon(words, icon);
    }

    /// The level a place with none of its own has right now, or none while
    /// notifications show as Yapfast has them.
    fn effective(&self) -> Option<Level> {
        decide(&self.rules(), None)
    }

    fn draw(&self) {
        if !self.host.boolean("show_button") {
            ui::clear_slot("composer");
            return;
        }
        let rules = self.rules();
        let effective = self.effective();
        let words = if !rules.enabled {
            "Notifications show everything (private notifications are off)".to_owned()
        } else if rules.only_sharing && !rules.sharing {
            "Notifications show everything until you share your screen".to_owned()
        } else {
            format!("Notifications will {}", effective.unwrap_or(Level::Show).says())
        };
        let mut button = ui::icon_button("toggle", "shield", &words);
        if effective.is_none() {
            button["tone"] = "danger".into();
            button["selected"] = true.into(); // the composer draws a tone only while selected
        }
        ui::set_slot("composer", ui::tree([ui::row([button])]));
    }

    fn page(&mut self) {
        let mut rows = vec![ui::row([ui::muted(
            "Yapfast asks this plugin before it shows a notification about a message. It changes the words the notification shows; the message itself is never touched, and clicking a notification opens the same conversation.",
        )])];
        rows.extend(kit::form::sections(BEFORE));
        rows.extend(kit::form::sections(WORDS));
        rows.push(ui::row([ui::caption("Preview")]));
        for level in [Level::Text, Level::Sender, Level::Place] {
            let words = self.words(level);
            if let Some((title, body)) = rewritten(level, &words, "Bob in #general (Friends)", "Bob", "#general (Friends)") {
                rows.push(ui::row([ui::list_row("", &title, &body, false, [])]));
            }
        }
        rows.push(ui::row([ui::divider()]));
        rows.push(ui::row([ui::caption("Places with their own level")]));
        rows.push(ui::row([ui::muted(
            "A server, channel or DM below uses its level whatever the level above says. A channel's own level beats its server's. \"When it hides\" still applies.",
        )]));
        let names: Vec<&str> = LEVELS.iter().map(|level| level.short()).collect();
        rows.push(ui::row([ui::setting("Show", "Pick the level whose list you want to edit.", ui::segmented("ov.view", &names, LEVELS[self.view].short()))]));
        for (at, level) in LEVELS.iter().enumerate() {
            if at != self.view {
                let list = &self.lists[at];
                let (s, c) = (list.scope.servers.len(), list.scope.channels.len());
                if s + c > 0 {
                    let count = |n: usize, one: &str, many: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };
                    rows.push(ui::row([ui::muted(&format!("{}: {}, {}", level.short(), count(s, "server", "servers"), count(c, "channel or DM", "channels and DMs")))]));
                }
            }
        }
        let level = LEVELS[self.view];
        rows.extend(self.lists[self.view].rows(&format!("Notifications from the places below will {}.", level.says())));
        rows.push(ui::row([ui::setting_with("Start over", "Takes every server, channel and DM off every list.", [ui::secondary("reset", "Clear the lists")])]));
        rows.extend(kit::form::sections(AFTER));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh_page(&mut self) {
        let view = self.view;
        let host = &mut self.host;
        self.lists[view].refresh(host);
        self.page();
    }

    /// One command: what it did.
    fn run(&mut self, command: &Command) -> Result<Reply> {
        let mut said = Vec::new();
        if let Some(value) = command.boolean("value") {
            self.host.set("enabled", value);
            said.push(if value { "Private notifications are on".to_owned() } else { "Private notifications are off".to_owned() });
        }
        if let Some(level) = command.string("level").and_then(Level::parse) {
            self.host.set("level", level.key());
            said.push(format!("Notifications will {}", level.says()));
        }
        if said.is_empty() {
            let on = !self.host.boolean("enabled");
            self.host.set("enabled", on);
            said.push(if on { "Private notifications are on".to_owned() } else { "Private notifications are off".to_owned() });
        }
        self.page();
        self.draw();
        Ok(Reply::notice(said.join(". ")))
    }

    fn toggle(&mut self) {
        let on = !self.host.boolean("enabled");
        self.host.set("enabled", on);
        self.say(if on { "Private notifications are on" } else { "Private notifications are off" }, "bell-off");
        self.page();
        self.draw();
    }

    /// `voice.state`'s object, or a `voice_state` event's payload.
    fn voice(&mut self, state: &yapfast_pdk::json::Value) {
        self.streaming = state["streaming"].as_bool().unwrap_or(false);
        self.video = state["video"].as_bool().unwrap_or(false);
    }
}

impl Plugin for Private {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A hook has 50 ms: the settings are read now and nothing is asked in it.
        self.host.read_all();
        self.new_lists();
        if let Some(yapfast_pdk::call::HostReturn::Ok(state)) = self.host.ask(method::VOICE_STATE, json!({}), "voice") {
            self.voice(&state);
        }
        // The first list's names are loaded now, for the menu rows.
        self.refresh_page();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in &answers.replies {
            if tag == "voice" {
                if let yapfast_pdk::call::HostReturn::Ok(state) = answer {
                    self.voice(state);
                    redraw = true;
                }
                continue;
            }
            for list in &mut self.lists {
                if list.answered(tag, answer) {
                    redraw = true;
                }
            }
        }
        if answers.touched() {
            self.page();
            self.draw();
        } else if redraw {
            self.page();
            self.draw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => self.room = event.room().unwrap_or_default().to_owned(),
            Event::Other(envelope) if envelope.kind.to_string() == "voice_state" => {
                let before = self.sharing();
                let payload = envelope.payload.clone();
                self.voice(&payload);
                if before != self.sharing() {
                    self.draw();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let outcome = match hook.hook {
            HookKind::NotificationPreShow => hook.notification().and_then(|n| self.answer(n)).map(HookOutcome::notification),
            HookKind::ToastPreShow => hook.toast().and_then(|t| self.answer_toast(t)).map(HookOutcome::toast),
            _ => None,
        };
        if !self.said.is_empty() {
            let _ = timers::after(20, "said");
        }
        Ok(outcome.unwrap_or_else(HookOutcome::unchanged))
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "said" {
            for words in std::mem::take(&mut self.said) {
                ui::toast_icon(&words, "bell-off");
            }
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        self.run(&command)
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, value, .. } => match slot.as_str() {
                "composer" if id == "toggle" => self.toggle(),
                "settings.page" => {
                    if id == "#opened" {
                        self.refresh_page();
                    } else if id == "ov.view" {
                        if let Some(at) = LEVELS.iter().position(|level| level.short() == value) {
                            self.view = at;
                            self.refresh_page();
                        }
                    } else if id == "reset" {
                        for level in LEVELS {
                            let list = self.picker(level);
                            list.scope.servers.clear();
                            list.scope.channels.clear();
                            self.save(level);
                        }
                        self.page();
                    } else {
                        let level = LEVELS[self.view];
                        let (host, list) = (&mut self.host, &mut self.lists[self.view]);
                        if list.input(host, &id, &value) {
                            self.only_here(level);
                            self.page();
                        } else if self.lists[self.view].take_redraw() {
                            self.page();
                        }
                    }
                }
                _ => {}
            },
            Input::Menu { action, target } => match action.as_str() {
                "toggle" => self.toggle(),
                "server" => {
                    let words = self.cycle("servers", &target);
                    self.say(&words, "bell-off");
                    self.page();
                }
                "room" => {
                    let id = if target.is_empty() { self.room.clone() } else { target };
                    let words = self.cycle("channels", &id);
                    self.say(&words, "bell-off");
                    self.page();
                }
                _ => {}
            },
            Input::Keybind { action } if action == "toggle" => self.toggle(),
            _ => {}
        }
    }
}

yapfast_plugin!(Private);

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        Rules { enabled: true, level: Level::Text, only_sharing: false, sharing_level: None, sharing: false }
    }

    #[test]
    fn placeholders_are_put_in_once() {
        assert_eq!(fill("New message from {sender}", "t", "Bob", "p"), "New message from Bob");
        assert_eq!(fill("{title}", "Bob in #general (Friends)", "Bob", "#general (Friends)"), "Bob in #general (Friends)");
        // A name that looks like a placeholder is not put in again.
        assert_eq!(fill("{sender}!", "t", "{place}", "p"), "{place}!");
        assert_eq!(fill("{other} {", "t", "s", "p"), "{other} {");
    }

    #[test]
    fn an_empty_place_takes_its_in_with_it() {
        assert_eq!(fill("New message in {place}", "t", "Bob", "#general (Friends)"), "New message in #general (Friends)");
        assert_eq!(fill("New message in {place}", "t", "Bob", ""), "New message");
        assert_eq!(fill("From {sender} at {place}", "t", "Bob", ""), "From Bob");
    }

    #[test]
    fn the_place_comes_from_the_title() {
        assert_eq!(place_of("Bob in #general (Friends)", "Bob"), "#general (Friends)");
        assert_eq!(place_of("Bob in Book club", "Bob"), "Book club");
        assert_eq!(place_of("Bob", "Bob"), "");
        assert_eq!(place_of("Something else", "Bob"), "");
        assert_eq!(place_of("Bob in x", ""), "");
    }

    #[test]
    fn levels_hide_more_and_more() {
        let title = "Bob in #general (Friends)";
        let at = |level| rewritten(level, &default_words(level), title, "Bob", "#general (Friends)");
        assert_eq!(at(Level::Show), None);
        assert_eq!(at(Level::None), None);
        assert_eq!(at(Level::Text), Some((title.into(), "New message from Bob".into())));
        assert_eq!(at(Level::Sender), Some(("New message in #general (Friends)".into(), "Open Yapfast to read it".into())));
        assert_eq!(at(Level::Place), Some(("New message".into(), "Open Yapfast to read it".into())));
        // A DM has no place.
        let dm = rewritten(Level::Sender, &default_words(Level::Sender), "Bob", "Bob", "");
        assert_eq!(dm, Some(("New message".into(), "Open Yapfast to read it".into())));
    }

    #[test]
    fn an_empty_template_shows_blank() {
        let blank = Words { title: "  ".into(), body: String::new() };
        let made = rewritten(Level::Text, &blank, "Bob", "Bob", "").unwrap();
        assert_eq!(made, (String::new(), String::new()), "host-r20 shows an empty title or body blank");
        assert!(drops_avatar(Level::Sender, true) && drops_avatar(Level::Place, true));
        assert!(!drops_avatar(Level::Text, true) && !drops_avatar(Level::Place, false));
    }

    #[test]
    fn the_switch_the_sharing_gate_and_the_places_decide() {
        assert_eq!(decide(&rules(), None), Some(Level::Text));
        assert_eq!(decide(&Rules { enabled: false, ..rules() }, Some(Level::Place)), None);
        let gated = Rules { only_sharing: true, ..rules() };
        assert_eq!(decide(&gated, None), None, "not sharing");
        assert_eq!(decide(&gated, Some(Level::Place)), None, "the gate holds for places too");
        assert_eq!(decide(&Rules { sharing: true, ..gated }, None), Some(Level::Text));
        // A place's own level wins; Show lets one place through.
        assert_eq!(decide(&rules(), Some(Level::Show)), None);
        assert_eq!(decide(&rules(), Some(Level::Place)), Some(Level::Place));
        assert_eq!(decide(&Rules { level: Level::Show, ..rules() }, None), None);
    }

    #[test]
    fn sharing_takes_the_stricter_level_for_places_with_none() {
        let sharing = Rules { sharing_level: Some(Level::Place), sharing: true, ..rules() };
        assert_eq!(decide(&sharing, None), Some(Level::Place));
        assert_eq!(decide(&sharing, Some(Level::Text)), Some(Level::Text), "a place's own level is its own");
        let mild = Rules { sharing_level: Some(Level::Text), level: Level::Sender, sharing: true, ..rules() };
        assert_eq!(decide(&mild, None), Some(Level::Sender), "never less than the level above");
        let off_air = Rules { sharing_level: Some(Level::Place), sharing: false, ..rules() };
        assert_eq!(decide(&off_air, None), Some(Level::Text));
    }

    #[test]
    fn every_setting_is_on_the_page() {
        let parts: Vec<(&str, &[&str])> = BEFORE.iter().chain(WORDS).chain(AFTER).copied().collect();
        assert_eq!(kit::form::missing(MANIFEST, &parts), Vec::<String>::new());
    }

    #[test]
    fn levels_round_trip() {
        for level in LEVELS {
            assert_eq!(Level::parse(level.key()), Some(level));
        }
        assert_eq!(Level::parse("full"), Some(Level::Show));
        assert_eq!(Level::parse("x"), None);
    }

    #[test]
    fn rooms_have_servers() {
        assert_eq!(server_of("discord:12:34"), Some("12"));
        assert_eq!(server_of("discord:@me:34"), None);
    }
}
