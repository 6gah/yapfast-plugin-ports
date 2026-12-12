//! Auto Jump To Message: a new message you'd be told about takes you there.
//!
//! Re-implemented from the behaviour of Equicord's AutoJumpToMessage
//! (GPL-3.0); no code of it is used. The original opens the channel of every
//! new message Discord would notify about, unless the channel or its server is
//! muted, and by default only while the window isn't focused. Yapfast lets a
//! plugin open a conversation only right after the person did something for
//! it, so a plugin can't move the window on its own: here each such message
//! puts up a toast that names its conversation, and one click on it opens the
//! conversation and shows the message.
//!
//! Yapfast already sends a desktop notification for DMs and mentions while it
//! isn't in front (Settings > Notifications; a click opens the conversation),
//! so this offers only while Yapfast is in front (unless asked), as a toast.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

mod tags;

use kit::scope;
use scope::Picker;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The offers kept for a click, the newest kept.
const KEPT: usize = 64;

/// What decides whether a message is offered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    /// `notify`: mentions of you and DMs; `all`: every message.
    pub which: String,
    /// Also offer while Yapfast isn't in front (its own notification covers that).
    pub when_away: bool,
    pub skip_muted: bool,
    pub skip_bots: bool,
    /// Seconds one conversation stays quiet after an offer.
    pub quiet_secs: u64,
}

/// What is known when a message comes.
#[derive(Clone, Debug, Default)]
pub struct Now {
    pub focused: bool,
    /// The conversation on screen.
    pub open: String,
    pub at: u64,
}

/// Muted servers, and muted channels by their Discord id.
#[derive(Clone, Debug, Default)]
pub struct Muted {
    pub servers: Vec<String>,
    pub channels: Vec<String>,
}

impl Muted {
    pub fn of(answer: &Value) -> Muted {
        let mut muted = Muted::default();
        for server in answer.as_array().into_iter().flatten() {
            let Some(id) = server["id"].as_str() else { continue };
            if server["muted"] == true {
                muted.servers.push(id.to_owned());
            }
            for channel in server["muted_channels"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                muted.channels.push(channel.to_owned());
            }
        }
        muted
    }

    pub fn holds(&self, room: &str) -> bool {
        let Some((server, channel)) = kit::text::room_parts(room) else { return false };
        self.servers.iter().any(|muted| muted == server) || self.channels.iter().any(|muted| muted == channel)
    }
}

/// Whether a message is offered, and why not when it isn't.
pub fn offered(message: &MessageView, rules: &Rules, now: &Now, muted: &Muted, last: Option<u64>) -> Result<(), &'static str> {
    if message.author.own {
        return Err("your own");
    }
    if rules.skip_bots && (message.author.bot || message.webhook) {
        return Err("a bot");
    }
    let dm = kit::text::is_dm(&message.room);
    if rules.which != "all" && !(dm || message.mentions_me) {
        return Err("nothing you'd be told about");
    }
    // Out of Yapfast's front, its own desktop notification tells the person.
    if !now.focused && !rules.when_away {
        return Err("Yapfast's own notification covers it");
    }
    if now.open == message.room {
        return Err("already open");
    }
    if rules.skip_muted && muted.holds(&message.room) {
        return Err("muted");
    }
    if let Some(last) = last
        && now.at.saturating_sub(last) < rules.quiet_secs * 1000
    {
        return Err("offered a moment ago");
    }
    Ok(())
}

/// The offer's words: who, where, and what they said when asked.
pub fn words(message: &MessageView, place: &str, preview: bool, names: &mut impl tags::Names) -> String {
    let name = message.author.display_name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| message.author.name.clone());
    let who = if place.is_empty() { name } else { format!("{name} in {place}") };
    let said: String = tags::readable(&message.body, names).split_whitespace().collect::<Vec<_>>().join(" ");
    if preview && !said.is_empty() {
        format!("{who}: {}", ui::clip(&said, 140))
    } else {
        format!("New message from {who}.")
    }
}

#[derive(Default)]
struct AutoJump {
    host: Host,
    picker: Picker,
    focused: bool,
    open: String,
    muted: Muted,
    /// Each offer by its id: the room and message a click goes to.
    offers: Vec<(String, String, String)>,
    /// When each conversation was last offered.
    last: HashMap<String, u64>,
    next: u64,
    /// Names by bare id, from the authors seen and `people.get`, to read a mention.
    names: HashMap<String, String>,
    /// Minutes the local clock is east of UTC, for a date in a message.
    offset: i64,
}

impl AutoJump {
    fn rules(&self) -> Rules {
        Rules {
            which: self.host.string("which"),
            when_away: self.host.boolean("when_away"),
            skip_muted: self.host.boolean("muted"),
            skip_bots: self.host.boolean("bots"),
            quiet_secs: self.host.integer("quiet").max(0) as u64,
        }
    }

    fn ask_muted(&mut self) {
        if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), scope::SERVERS_TAG) {
            self.servers(&answer);
        }
    }

    fn servers(&mut self, answer: &HostReturn) {
        if let HostReturn::Ok(list) = answer {
            self.muted = Muted::of(list);
        }
        self.picker.servers_answered(answer);
    }

    fn locale(&mut self, answer: &HostReturn) {
        if let HostReturn::Ok(value) = answer {
            self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
    }

    fn place(&mut self, room: &str) -> String {
        if kit::text::is_dm(room) {
            return String::new();
        }
        match self.host.ask(method::ROOMS_GET, json!({ "room": room }), "room") {
            Some(HostReturn::Ok(found)) if found["name"].is_string() => format!("#{}", found["name"].as_str().unwrap_or_default()),
            _ => String::new(),
        }
    }

    fn offer(&mut self, message: MessageView) {
        let now = Now { focused: self.focused, open: self.open.clone(), at: if message.at > 0 { message.at } else { kit::now_ms() } };
        if !self.picker.scope.covers(&message.room) {
            return;
        }
        if offered(&message, &self.rules(), &now, &self.muted, self.last.get(&message.room).copied()).is_err() {
            return;
        }
        self.last.insert(message.room.clone(), now.at);
        self.next += 1;
        let id = format!("jump-{}", self.next);
        let place = self.place(&message.room);
        let author = kit::text::discord_id(&message.author.id).unwrap_or(&message.author.id).to_owned();
        let shown_as = message.author.display_name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| message.author.name.clone());
        if !author.is_empty() && self.names.len() < 4000 {
            self.names.insert(author, shown_as);
        }
        let preview = self.host.boolean("preview");
        let mut lookup = tags::Lookup {
            host: &mut self.host,
            users: &mut self.names,
            server: kit::text::room_parts(&message.room).map(|(server, _)| server.to_owned()),
            offset: self.offset,
        };
        let text = words(&message, &place, preview, &mut lookup);
        ui::toast_full(&text, "message", Some(&message.room), &id);
        self.offers.push((id, message.room.clone(), message.id.clone()));
        if self.offers.len() > KEPT {
            self.offers.remove(0);
        }
    }

    /// The person clicked an offer: Yapfast has opened its conversation, and
    /// the click lets this plugin show the message.
    fn clicked(&mut self, id: &str) {
        let Some(at) = self.offers.iter().position(|(offer, ..)| offer == id) else { return };
        let (_, room, message) = self.offers.remove(at);
        self.open = room.clone();
        if self.host.boolean("jump") && !message.is_empty() {
            kit::post(method::MESSAGES_JUMP_TO, json!({ "room": room, "message": message }));
        }
    }

    fn page(&mut self) {
        let mut rows = vec![ui::row([ui::muted(
            "While you're in Yapfast, a new message you'd be told about in another conversation puts up a toast; one click on it opens the conversation and shows the message. Yapfast itself sends the desktop notification when you're away (Settings > Notifications). A plugin can open a conversation only right after you did something for it, so it can't jump there by itself.",
        )])];
        rows.extend(ui::group("Which messages", [ui::row([ui::settings_form(&["which", "muted", "bots", "quiet", "when_away"])])]));
        rows.extend(ui::group("The offer", [ui::row([ui::settings_form(&["preview", "jump"])])]));
        rows.extend(self.picker.rows("Offer messages from"));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh_page(&mut self) {
        self.picker.refresh(&mut self.host);
        self.page();
    }
}

impl Plugin for AutoJump {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.picker.load(&self.host);
        // Until Yapfast says otherwise, the person is taken to be there.
        self.focused = true;
        self.ask_muted();
        if let Some(answer) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.locale(&answer);
        }
        // Mutes change while it runs: read them again now and then.
        kit::post(method::TIMERS_EVERY, json!({ "interval_ms": 300_000, "tag": "mutes" }));
        self.refresh_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            if tag == "locale" {
                self.locale(answer);
            } else if let Some(id) = tag.strip_prefix("person:") {
                if let HostReturn::Ok(found) = answer {
                    if let Some(name) = tags::name_in(found) {
                        self.names.insert(id.to_owned(), name);
                    }
                }
            } else if tag == scope::SERVERS_TAG {
                // Redraw only: asking again here would be answered later
                // too, and so on without end.
                self.servers(answer);
                self.page();
            }
        }
        if answers.touched() {
            self.page();
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "mutes" {
            self.ask_muted();
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::MessageCreate(_) => {
                if let Some(message) = event.message() {
                    self.offer(message);
                }
            }
            Event::RoomSelected(_) => self.open = event.room().unwrap_or_default().to_owned(),
            _ => match event.kind().to_string().as_str() {
                "app_focus" => self.focused = event.payload()["focused"].as_bool().unwrap_or(true),
                "server_join" | "server_remove" => self.ask_muted(),
                _ => {}
            },
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Clicked { id, .. } => self.clicked(&id),
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.refresh_page();
                } else if self.picker.input(&mut self.host, &id, &value) || self.picker.take_redraw() {
                    self.page();
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(AutoJump);

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::event::PersonView;

    fn message(room: &str, mentions_me: bool) -> MessageView {
        MessageView {
            id: "d:9".into(),
            room: room.into(),
            author: PersonView { id: "7".into(), name: "ada".into(), display_name: Some("Ada".into()), own: false, bot: false, avatar: None },
            body: "hey  you\nthere".into(),
            body_raw: "hey  you\nthere".into(),
            at: 100_000,
            edited: false,
            deleted: false,
            attachments: vec![],
            reply_to: None,
            mentions_me,
            webhook: false,
            flags: 0,
            embeds: vec![],
        }
    }

    fn rules() -> Rules {
        Rules { which: "notify".into(), when_away: false, skip_muted: true, skip_bots: false, quiet_secs: 15 }
    }

    #[test]
    fn what_is_offered() {
        let away = Now { focused: true, open: "discord:9:9".into(), at: 100_000 };
        let none = Muted::default();
        assert!(offered(&message("discord:1:2", true), &rules(), &away, &none, None).is_ok());
        assert!(offered(&message("discord:@me:5", false), &rules(), &away, &none, None).is_ok(), "a DM");
        assert_eq!(offered(&message("discord:1:2", false), &rules(), &away, &none, None), Err("nothing you'd be told about"));
        assert!(offered(&message("discord:1:2", false), &Rules { which: "all".into(), ..rules() }, &away, &none, None).is_ok());
        let gone = Now { focused: false, ..away.clone() };
        assert_eq!(offered(&message("discord:1:3", true), &rules(), &gone, &none, None), Err("Yapfast's own notification covers it"));
        assert!(offered(&message("discord:1:3", true), &rules(), &away, &none, None).is_ok());
        let asked = Rules { when_away: true, ..rules() };
        assert!(offered(&message("discord:1:3", true), &asked, &gone, &none, None).is_ok());
        let open = Now { open: "discord:1:2".into(), ..away.clone() };
        assert_eq!(offered(&message("discord:1:2", true), &rules(), &open, &none, None), Err("already open"));
        let muted = Muted::of(&json!([{ "id": "1", "name": "S", "muted": false, "muted_channels": ["2"] }, { "id": "8", "muted": true }]));
        assert_eq!(offered(&message("discord:1:2", true), &rules(), &away, &muted, None), Err("muted"));
        assert_eq!(offered(&message("discord:8:1", true), &rules(), &away, &muted, None), Err("muted"));
        assert!(offered(&message("discord:1:3", true), &rules(), &away, &muted, None).is_ok());
        assert_eq!(offered(&message("discord:1:2", true), &rules(), &away, &none, Some(95_000)), Err("offered a moment ago"));
        assert!(offered(&message("discord:1:2", true), &rules(), &away, &none, Some(80_000)).is_ok());
        let mut own = message("discord:1:2", true);
        own.author.own = true;
        assert!(offered(&own, &rules(), &away, &none, None).is_err());
    }

    #[test]
    fn the_words() {
        let shown = message("discord:1:2", true);
        struct None_;
        impl tags::Names for None_ {
            fn user(&mut self, _: &str) -> Option<String> { None }
            fn channel(&mut self, _: &str) -> Option<String> { None }
            fn offset(&self) -> i64 { 0 }
        }
        assert_eq!(words(&shown, "#general", true, &mut None_), "Ada in #general: hey you there");
        assert_eq!(words(&shown, "", false, &mut None_), "New message from Ada.");
    }
}
