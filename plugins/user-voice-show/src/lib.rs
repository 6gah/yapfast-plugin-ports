//! User Voice Show: an indicator when someone is in a voice channel.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's UserVoiceShow
//! and BetterDiscord's VoiceActivity (GPL-3.0); no code of them is used.
//! Yapfast's `rooms.list` says who is in each voice channel and call as the
//! sidebar shows them, without joining, and `voice_state` says which one is
//! yours. That is read at start, when a call or a conversation changes and on
//! a timer (nothing tells a plugin that someone else joined). From it the
//! member list gets an icon beside the name, the author line of a message an
//! icon with a tooltip, and a profile a section naming the channel.
//!
//! Time in voice, from the owner's Yapfast PR #324 ("In voice for 12m"):
//! Discord sends no join time, so each read of the sidebar is compared with
//! the one before, and someone who is in a channel now and was not in it
//! then has joined, as of that read. People already there when the plugin
//! started have no time (the PR's rule), unless a setting counts them from
//! the first look.

use std::collections::{BTreeMap, HashMap};

use kit::scope::{self, Picker};
use kit::text::discord_id;
use kit::{AuthorBadge, Clock, BadgeLook, Badge, Decorate, DecorateRequest, Decoration, Host, MemberBadge, MemberRequest, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The most profiles whose section is kept up to date while open.
const OPENED: usize = 16;

/// Someone in a voice channel or a call, as the sidebar lists them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Voice {
    pub room: String,
    /// The channel's name (a DM call's is the conversation's).
    pub channel: String,
    pub server: Option<String>,
    pub dm: bool,
    pub muted: bool,
    pub deafened: bool,
    /// Muted or deafened by the server rather than by themselves.
    pub by_server: bool,
    pub streaming: bool,
    pub video: bool,
    /// The names of the others in the same channel.
    pub others: Vec<String>,
}

/// What `rooms.list` said, as the plugin keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sidebar {
    /// Who is in a voice channel, by Discord user id.
    pub voices: BTreeMap<String, Voice>,
    /// The channel the account itself is in, when the sidebar says so.
    pub mine: Option<String>,
}

/// Reads who is in which voice channel from `rooms.list`'s answer.
pub fn read_rooms(rooms: &Value) -> Sidebar {
    let mut sidebar = Sidebar::default();
    for room in rooms.as_array().into_iter().flatten() {
        let people = room["voice"].as_array().filter(|people| !people.is_empty());
        let (Some(people), Some(id)) = (people, room["id"].as_str()) else { continue };
        let dm = room["dm"] == true;
        let channel = room["name"].as_str().unwrap_or_default().to_owned();
        let server = room["server"].as_str().filter(|server| !server.is_empty() && !dm).map(str::to_owned);
        for person in people {
            let Some(who) = person["id"].as_str().map(|who| discord_id(who).unwrap_or(who).to_owned()) else { continue };
            if person["own"] == true {
                sidebar.mine = Some(id.to_owned());
            }
            let others: Vec<String> = people
                .iter()
                .filter(|other| other["id"] != person["id"])
                .filter_map(|other| other["name"].as_str().filter(|name| !name.is_empty()).map(str::to_owned))
                .collect();
            sidebar.voices.insert(
                who,
                Voice {
                    room: id.to_owned(),
                    channel: channel.clone(),
                    server: server.clone(),
                    dm,
                    muted: person["muted"] == true,
                    deafened: person["deafened"] == true,
                    by_server: person["server_muted"] == true,
                    streaming: person["streaming"] == true,
                    video: person["video"] == true,
                    others,
                },
            );
        }
    }
    sidebar
}

/// When someone was first seen in the channel they are in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub room: String,
    /// When they were seen to arrive; none for those already there at the
    /// first look (Discord sends no join time).
    pub since: Option<u64>,
    /// When they were first seen there at all.
    pub met: u64,
}

/// Who has been seen in which channel, read to read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Joins {
    pub seen: BTreeMap<String, Seen>,
    /// The first look is done: whoever shows up later has joined.
    pub based: bool,
    reads: u32,
}

impl Joins {
    /// Takes what the sidebar says at `now` (Unix ms). The first look that
    /// finds anyone voice is the baseline (so is the third, should the
    /// sidebar still be empty: a client that is not yet connected lists no
    /// one); later reads add who is new or moved, and drop who left.
    pub fn update(&mut self, side: &Sidebar, now: u64) {
        if !self.based {
            self.reads += 1;
            if side.voices.is_empty() && self.reads < 3 {
                return;
            }
            self.based = true;
            self.seen = side.voices.iter().map(|(id, voice)| (id.clone(), Seen { room: voice.room.clone(), since: None, met: now })).collect();
            return;
        }
        self.seen.retain(|id, _| side.voices.contains_key(id));
        for (id, voice) in &side.voices {
            if self.seen.get(id).is_some_and(|seen| seen.room == voice.room) {
                continue;
            }
            self.seen.insert(id.clone(), Seen { room: voice.room.clone(), since: Some(now), met: now });
        }
    }

    /// How long `person` has been in their channel at `now`, and whether
    /// that is only "at least" (counted from the first look).
    pub fn elapsed(&self, person: &str, now: u64, count_existing: bool) -> Option<(u64, bool)> {
        let seen = self.seen.get(person)?;
        match seen.since {
            Some(since) => Some((now.saturating_sub(since), false)),
            None => count_existing.then(|| (now.saturating_sub(seen.met), true)),
        }
    }
}

/// A time as Yapfast words it ("<1m", "42m", "1h 05m", "2d 3h"), the way the
/// owner's PR does, or in words, or as a clock.
pub fn lasted(ms: u64, style: &str) -> String {
    let minutes = ms / 60_000;
    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    let plural = |n: u64, unit: &str| if n == 1 { format!("{n} {unit}") } else { format!("{n} {unit}s") };
    match style {
        "words" => match (days, hours, minutes) {
            (0, 0, 0) => "less than a minute".to_owned(),
            (0, 0, m) => plural(m, "minute"),
            (0, h, 0) => plural(h, "hour"),
            (0, h, m) => format!("{} {}", plural(h, "hour"), plural(m, "minute")),
            (d, 0, _) => plural(d, "day"),
            (d, h, _) => format!("{} {}", plural(d, "day"), plural(h, "hour")),
        },
        "clock" => match days {
            0 => format!("{hours}:{minutes:02}"),
            d => format!("{d}d {hours}:{minutes:02}"),
        },
        _ => match (days, hours, minutes) {
            (0, 0, 0) => "<1m".to_owned(),
            (0, 0, m) => format!("{m}m"),
            (0, h, m) => format!("{h}h {m:02}m"),
            (d, h, _) => format!("{d}d {h}h"),
        },
    }
}

/// The sentence the PR's tooltip says, "In voice for 12m"; "at least" when
/// the time counts from the first look rather than from the arrival.
pub fn in_voice(ms: u64, approx: bool, style: &str) -> String {
    format!("In voice for {}{}", if approx { "at least " } else { "" }, lasted(ms, style))
}

/// Settings that decide how an icon looks, read once per redraw.
#[derive(Clone, Debug, Default)]
pub struct Look {
    pub words: String,
    pub status_icons: bool,
    pub live: bool,
    pub tone: String,
    pub here_colour: bool,
    pub tone_here: String,
    pub style: String,
}

/// One drawn indicator: an icon, its words (maybe none), a tone and a look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub icon: &'static str,
    pub text: String,
    pub tone: String,
    pub look: Option<BadgeLook>,
    pub tooltip: String,
}

/// The state words, as the profile and the tooltip say them.
pub fn states(voice: &Voice) -> Vec<&'static str> {
    let mut words = Vec::new();
    if voice.deafened {
        words.push(if voice.by_server { "Deafened by the server" } else { "Deafened" });
    } else if voice.muted {
        words.push(if voice.by_server { "Muted by the server" } else { "Muted" });
    }
    if voice.video {
        words.push("Camera on");
    }
    if voice.streaming {
        words.push("Streaming");
    }
    words
}

/// Where a channel is: `Server · channel`, or the conversation's name.
pub fn place(voice: &Voice, server: &str) -> String {
    match (&voice.server, server.is_empty()) {
        (Some(_), false) => format!("{server} \u{b7} {}", voice.channel),
        _ => voice.channel.clone(),
    }
}

/// A button's id for opening a room: widget ids can't hold `@`, so a DM's
/// `discord:@me:5` is `view.me:5`.
pub fn view_id(room: &str) -> String {
    format!("view.{}", room.strip_prefix("discord:").unwrap_or(room).replace('@', ""))
}

/// The room a [`view_id`] names.
pub fn view_room(id: &str) -> Option<String> {
    let rest = id.strip_prefix("view.")?;
    let (server, channel) = rest.split_once(':')?;
    let server = if server == "me" { "@me" } else { server };
    (!channel.is_empty()).then(|| format!("discord:{server}:{channel}"))
}

/// `Ann, Bo and 3 more`, the first `most` of them.
pub fn naming(names: &[String], most: usize) -> String {
    if most == 0 || names.is_empty() {
        return String::new();
    }
    let shown: Vec<&str> = names.iter().take(most).map(String::as_str).collect();
    let rest = names.len().saturating_sub(shown.len());
    match (shown.as_slice(), rest) {
        ([only], 0) => (*only).to_owned(),
        (_, 0) => format!("{} and {}", shown[..shown.len() - 1].join(", "), shown[shown.len() - 1]),
        _ => format!("{} and {rest} more", shown.join(", ")),
    }
}

/// The icon for what someone is doing: the speaker, a muted microphone, a
/// silenced speaker, or the eye for a camera (Yapfast has no camera icon).
pub fn icon_for(voice: &Voice, status_icons: bool) -> &'static str {
    if !status_icons {
        "volume"
    } else if voice.video {
        "eye"
    } else if voice.deafened {
        "volume-off"
    } else if voice.muted {
        "mic-off"
    } else {
        "volume"
    }
}

/// The indicator for someone, as the original's icon: colour for your own
/// channel, status icons, LIVE while streaming.
pub fn mark(voice: &Voice, here: bool, server: &str, look: &Look, time: Option<&str>) -> Mark {
    let streaming = voice.streaming && look.live;
    let mut tone = if here && look.here_colour { look.tone_here.clone() } else { look.tone.clone() };
    if look.status_icons && voice.by_server && (voice.muted || voice.deafened) {
        tone = "warning".to_owned();
    }
    let text = if streaming {
        "LIVE".to_owned()
    } else {
        match look.words.as_str() {
            "channel" => voice.channel.clone(),
            "server" => place(voice, server),
            _ => String::new(),
        }
    };
    let style = if streaming { Some(BadgeLook::Solid) } else { BadgeLook::parse(&look.style) };
    if streaming {
        // Discord's own LIVE pill is red, as VoiceActivity draws it.
        tone = "danger".to_owned();
    }
    let header = if voice.server.is_some() { "In a Voice Channel" } else { "In a Call" };
    let mut tooltip = format!("{header}: {}", place(voice, server));
    let state = states(voice);
    if !state.is_empty() {
        tooltip.push_str(&format!(" ({})", state.join(", ").to_lowercase()));
    }
    let with = naming(&voice.others, 4);
    if !with.is_empty() {
        tooltip.push_str(&format!(". With {with}"));
    }
    if let Some(time) = time {
        tooltip.push_str(&format!(". {time}"));
    }
    Mark { icon: if streaming { "" } else { icon_for(voice, look.status_icons) }, text, tone, look: style, tooltip }
}

#[derive(Default)]
struct Show {
    host: Host,
    picker: Picker,
    side: Sidebar,
    /// A `voice_state` event's call, which is the freshest word on your own.
    call: Option<Option<String>>,
    /// Server names by id, from `servers.list`.
    servers: HashMap<String, String>,
    /// Every channel the sidebar listed, by room id: its name.
    rooms: HashMap<String, String>,
    rooms_out: bool,
    /// Profiles whose section is drawn, named as `profile_open` named them.
    opened: Vec<String>,
    started: bool,
    armed: String,
    joins: Joins,
    clock: Clock,
    /// The minute the surfaces were last drawn again for a time.
    minute: u64,
}

impl Show {
    fn look(&self) -> Look {
        Look {
            words: self.host.string("words"),
            status_icons: self.host.boolean("status_icons"),
            live: self.host.boolean("live"),
            tone: self.host.string("tone"),
            here_colour: self.host.boolean("current_channel_colour"),
            tone_here: self.host.string("tone_here"),
            style: self.host.string("badge_look"),
        }
    }

    /// How long they have been there, worded, when the settings and what is known allow.
    fn time_for(&self, person: &str, now: u64) -> Option<(String, bool)> {
        if !self.host.boolean("show_time") {
            return None;
        }
        let (ms, approx) = self.joins.elapsed(person, now, self.host.boolean("time_unknown"))?;
        Some((lasted(ms, &self.host.string("time_format")), approx))
    }

    fn time_sentence(&self, person: &str, now: u64) -> Option<String> {
        let (ms, approx) = self.joins.elapsed(person, now, self.host.boolean("time_unknown")).filter(|_| self.host.boolean("show_time"))?;
        Some(in_voice(ms, approx, &self.host.string("time_format")))
    }

    fn timed(&self) -> bool {
        self.host.boolean("show_time") && (self.host.boolean("time_profile") || self.host.boolean("time_messages") || self.host.boolean("time_members"))
    }

    fn mine(&self) -> Option<&str> {
        match &self.call {
            Some(call) => call.as_deref(),
            None => self.side.mine.as_deref(),
        }
    }

    fn server_name(&self, voice: &Voice) -> String {
        voice.server.as_ref().and_then(|server| self.servers.get(server)).cloned().unwrap_or_default()
    }

    /// Who may be shown: the original's checks, in its order.
    fn shown(&self, person: &str, own: bool) -> Option<&Voice> {
        let voice = self.side.voices.get(person)?;
        if (own && !self.host.boolean("own")) || (voice.dm && !self.host.boolean("private_calls")) || !self.picker.scope.covers(&voice.room) {
            return None;
        }
        Some(voice)
    }

    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        // Read now: a decoration is asked under a 16 ms deadline.
        self.host.read_all();
        self.picker.load(&self.host);
        // Nothing for everyone: each profile that opens gets its own section.
        ui::clear_slot("profile.section");
        if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), "servers") {
            self.reply("servers", &answer);
        }
        self.arm();
        self.look_again();
        self.page();
    }

    fn arm(&mut self) {
        let every = self.host.string("refresh");
        if every == self.armed {
            return;
        }
        let seconds: u64 = every.parse().unwrap_or(20).clamp(5, 600);
        let _ = yapfast_pdk::timers::cancel("poll");
        let _ = yapfast_pdk::timers::every(seconds * 1000, "poll");
        self.armed = every;
    }

    /// Reads the sidebar's voice lists again.
    fn look_again(&mut self) {
        if self.rooms_out {
            return;
        }
        match self.host.ask(method::ROOMS_LIST, json!({}), "rooms") {
            Some(answer) => self.reply("rooms", &answer),
            None => self.rooms_out = true,
        }
    }

    fn reply(&mut self, tag: &str, answer: &HostReturn) {
        let HostReturn::Ok(value) = answer else {
            if tag == "rooms" {
                self.rooms_out = false;
            }
            return;
        };
        match tag {
            "rooms" => {
                self.rooms_out = false;
                self.rooms = value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|room| Some((room["id"].as_str()?.to_owned(), room["name"].as_str()?.to_owned())))
                    .collect();
                let side = read_rooms(value);
                let now = self.clock.read();
                self.joins.update(&side, now);
                // A time is drawn again as each minute turns, not on every read.
                let minute = now / 60_000;
                let turned = self.timed() && minute != self.minute && !self.joins.seen.is_empty();
                let changed = side != self.side;
                self.side = side;
                if changed || turned {
                    self.minute = minute;
                    self.redraw_all();
                }
            }
            "servers" => {
                for server in value.as_array().into_iter().flatten() {
                    if let (Some(id), Some(name)) = (server["id"].as_str(), server["name"].as_str()) {
                        self.servers.insert(id.to_owned(), name.to_owned());
                    }
                }
                self.redraw_all();
            }
            _ => {}
        }
    }

    /// Everything drawn is asked for again.
    fn redraw_all(&mut self) {
        if self.host.boolean("members") {
            kit::redecorate_members();
        }
        if self.host.boolean("messages") {
            kit::redecorate();
        }
        for person in self.opened.clone() {
            self.profile(&person);
        }
    }

    /// A profile's section: the channel, the server, what they are doing and
    /// who else is there, with a button that opens the channel.
    fn profile(&mut self, person: &str) {
        let id = discord_id(person).unwrap_or(person).to_owned();
        let drawn = if self.host.boolean("profile") { self.shown(&id, false).cloned() } else { None };
        let Some(voice) = drawn else {
            ui::clear_slot_for("profile.section", person);
            return;
        };
        let look = self.look();
        let server = self.server_name(&voice);
        let here = self.mine() == Some(voice.room.as_str());
        let header = if voice.server.is_some() { "In a Voice Channel" } else { "In a Call" };
        let tone = if here && look.here_colour { look.tone_here.as_str() } else { "normal" };
        let mut rows = vec![ui::row([ui::heading(header)])];
        // A voice channel has no "#", and the state icon leads the line.
        rows.push(ui::row([ui::toned(ui::icon_text(icon_for(&voice, look.status_icons), &voice.channel), tone)]));
        if voice.server.is_some() && !server.is_empty() {
            rows.push(ui::row([ui::muted(&server)]));
        }
        let state = states(&voice);
        if look.status_icons && !state.is_empty() {
            rows.push(ui::row([ui::muted(&state.join(" \u{b7} "))]));
        }
        if self.host.boolean("time_profile") {
            let now = self.clock.read();
            if let Some(sentence) = self.time_sentence(&id, now) {
                rows.push(ui::row([ui::toned(ui::icon_text("clock", &sentence), "muted")]));
            }
        }
        let with = naming(&voice.others, self.host.integer("profile_people").clamp(0, 20) as usize);
        if !with.is_empty() {
            rows.push(ui::row([ui::muted(&format!("With {with}"))]));
        }
        let label = if voice.server.is_some() { "View Channel" } else { "View Call" };
        rows.push(ui::row([ui::small(ui::secondary(&view_id(&voice.room), label))]));
        ui::set_slot_for("profile.section", person, ui::tree(rows));
        if !self.opened.iter().any(|known| known == person) {
            if self.opened.len() >= OPENED {
                self.opened.remove(0);
            }
            self.opened.push(person.to_owned());
        }
    }

    fn page(&mut self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = Vec::new();
        rows.extend(ui::group("Where to show it", [form(&["profile", "members", "messages", "private_calls", "own"])]));
        rows.extend(ui::group("How it looks", [form(&["words", "status_icons", "live", "tone", "current_channel_colour", "tone_here", "badge_look"])]));
        rows.extend(ui::group("Time in voice", [form(&["show_time", "time_profile", "time_messages", "time_members", "time_format", "time_unknown"])]));
        rows.extend(ui::group("Profile", [form(&["profile_people"])]));
        rows.extend(ui::group("Looking", [form(&["ignore_menus", "refresh"])]));
        rows.extend(self.picker.rows("Show the voice icon"));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh_page(&mut self) {
        self.picker.refresh(&mut self.host);
        self.page();
    }

    /// Adds a channel or a server to the scope's list, or takes it off.
    fn ignore(&mut self, what: &str, target: &str) {
        let (id, name) = if what == "server" {
            let id = discord_id(target).unwrap_or(target).to_owned();
            let name = self.servers.get(&id).cloned().unwrap_or_else(|| format!("Server {id}"));
            (id, name)
        } else {
            let name = self.rooms.get(target).map(|channel| format!("#{channel}")).unwrap_or_else(|| target.to_owned());
            (target.to_owned(), name)
        };
        let scope = &mut self.picker.scope;
        let list = if what == "server" { &mut scope.servers } else { &mut scope.channels };
        match list.iter().position(|named| named.id == id) {
            Some(at) => {
                list.remove(at);
            }
            None => list.push(scope::Named { id, name, icon: String::new() }),
        }
        let kept = self.picker.scope.clone();
        self.host.put(self.picker.name(), &kept);
        let room = if what == "server" { format!("discord:{}:", discord_id(target).unwrap_or(target)) } else { target.to_owned() };
        let shown = if what == "server" { self.picker.scope.covers(&format!("{room}x")) } else { self.picker.scope.covers(&room) };
        let where_ = if what == "server" { "this server" } else { "this channel" };
        ui::toast_icon(&if shown { format!("The voice icon shows for {where_}") } else { format!("The voice icon is ignored for {where_}") }, if shown { "eye" } else { "eye-off" });
        self.redraw_all();
        self.page();
    }
}

impl Badge for Show {
    fn member(&mut self, request: MemberRequest) -> Option<Value> {
        if !self.host.boolean("members") {
            return None;
        }
        let id = discord_id(&request.member).unwrap_or(&request.member);
        let voice = self.shown(id, request.own)?.clone();
        let look = self.look();
        let here = self.mine() == Some(voice.room.as_str());
        let mark = mark(&voice, here, &self.server_name(&voice), &look, None);
        let mut text = mark.text.clone();
        if self.host.boolean("time_members") && text != "LIVE" {
            let now = self.clock.last();
            if let Some((time, approx)) = self.time_for(id, now) {
                let time = if approx { format!("{time}+") } else { time };
                text = if text.is_empty() { time } else { format!("{text} \u{b7} {time}") };
            }
        }
        let mut badge = MemberBadge::new(&text, &mark.tone).icon(mark.icon);
        if let Some(style) = mark.look {
            badge = badge.look(style);
        }
        badge.into_answer()
    }
}

impl Decorate for Show {
    fn decorate(&mut self, row: DecorateRequest) -> Option<Value> {
        if !self.host.boolean("messages") {
            return None;
        }
        let id = kit::text::person_id(&row.author);
        let voice = self.shown(id, row.own)?.clone();
        let look = self.look();
        let here = self.mine() == Some(voice.room.as_str());
        let time = if self.host.boolean("time_messages") { self.time_sentence(id, self.clock.last()) } else { None };
        let mark = mark(&voice, here, &self.server_name(&voice), &look, time.as_deref());
        let mut badge = AuthorBadge::new(&mark.text, &mark.tone).icon(mark.icon).tip(&mark.tooltip);
        if let Some(style) = mark.look {
            badge = badge.look(style);
        }
        Decoration::author([badge]).into_answer()
    }
}

impl Plugin for Show {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut page = false;
        for (tag, answer) in &answers.replies {
            if self.picker.answered(tag, answer) {
                page = true;
            }
            self.reply(tag, answer);
        }
        if answers.settings.iter().any(|key| key == "refresh") {
            self.arm();
        }
        if !answers.settings.is_empty() {
            self.redraw_all();
            page = true;
        }
        if page {
            self.page();
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "poll" {
            self.look_again();
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match event.kind().to_string().as_str() {
            "voice_state" => {
                // Every mute, deafen, camera or arrival in the call comes here:
                // everything is drawn again only when the call itself changed
                // (your own channel's colour). `look_again` redraws on its own
                // when the sidebar says someone moved.
                let before = self.call.clone();
                self.call = Some(event.payload()["room"].as_str().map(str::to_owned));
                self.look_again();
                if self.call != before {
                    self.redraw_all();
                }
            }
            "room_selected" => self.look_again(),
            _ => {
                if let Some(opened) = kit::ProfileOpen::of(&event) {
                    self.profile(&opened.person);
                }
            }
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => match action.as_str() {
                "goto" => {
                    let id = discord_id(&target).unwrap_or(&target).to_owned();
                    match self.side.voices.get(&id) {
                        Some(voice) => kit::post(method::DISCORD_OPEN_ROOM, json!({ "room": voice.room })),
                        None => ui::toast_icon("They aren't in a voice channel", "volume-off"),
                    }
                }
                "ignore_channel" => self.ignore("channel", &target),
                "ignore_server" => self.ignore("server", &target),
                _ => {}
            },
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.refresh_page();
                } else if self.picker.input(&mut self.host, &id, &value) {
                    self.redraw_all();
                    self.page();
                } else if self.picker.take_redraw() {
                    self.page();
                }
            }
            Input::Widget { slot, id, .. } if slot == "profile.section" => {
                if let Some(room) = view_room(&id) {
                    kit::post(method::DISCORD_OPEN_ROOM, json!({ "room": room }));
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Show);
kit::export!(decorate: Show);
kit::export!(member_decorate: Show);

#[cfg(test)]
mod tests {
    use super::*;

    fn voice() -> Voice {
        Voice { room: "discord:1:2".into(), channel: "Lounge".into(), server: Some("1".into()), ..Voice::default() }
    }

    fn look() -> Look {
        Look { words: "icon".into(), status_icons: true, live: true, tone: "muted".into(), here_colour: true, tone_here: "success".into(), style: "plain".into() }
    }

    #[test]
    fn who_is_where() {
        let rooms = json!([
            { "id": "discord:1:2", "name": "Lounge", "server": "1", "voice": [
                { "id": "10", "name": "Ann", "own": true, "muted": false },
                { "id": "11", "name": "Bo", "muted": true, "streaming": true }] },
            { "id": "discord:@me:5", "name": "Cy", "dm": true, "voice": [{ "id": "12", "name": "Cy", "deafened": true }] },
            { "id": "discord:1:3", "name": "text", "server": "1", "voice": [] }
        ]);
        let side = read_rooms(&rooms);
        assert_eq!(side.voices.len(), 3);
        assert_eq!(side.mine.as_deref(), Some("discord:1:2"));
        assert_eq!(side.voices["11"].others, vec!["Ann"]);
        assert!(side.voices["11"].muted && side.voices["11"].streaming);
        assert!(side.voices["12"].dm && side.voices["12"].server.is_none());
    }

    #[test]
    fn icons_follow_the_status() {
        let mut v = voice();
        assert_eq!(icon_for(&v, true), "volume");
        v.muted = true;
        assert_eq!(icon_for(&v, true), "mic-off");
        v.deafened = true;
        assert_eq!(icon_for(&v, true), "volume-off");
        v.video = true;
        assert_eq!(icon_for(&v, true), "eye");
        assert_eq!(icon_for(&v, false), "volume");
    }

    #[test]
    fn marks() {
        let mut v = voice();
        let plain = mark(&v, false, "Den", &look(), None);
        assert_eq!((plain.icon, plain.text.as_str(), plain.tone.as_str()), ("volume", "", "muted"));
        assert_eq!(plain.tooltip, "In a Voice Channel: Den \u{b7} Lounge");
        assert_eq!(mark(&v, true, "Den", &look(), None).tone, "success");
        assert_eq!(mark(&v, true, "Den", &Look { here_colour: false, ..look() }, None).tone, "muted");
        v.streaming = true;
        let live = mark(&v, false, "Den", &look(), None);
        assert_eq!((live.text.as_str(), live.icon, live.tone.as_str(), live.look), ("LIVE", "", "danger", Some(BadgeLook::Solid)));
        assert_ne!(mark(&v, false, "Den", &Look { live: false, ..look() }, None).text, "LIVE");
        v.streaming = false;
        v.muted = true;
        v.by_server = true;
        assert_eq!(mark(&v, false, "Den", &look(), None).tone, "warning");
        assert_eq!(mark(&v, false, "Den", &Look { words: "server".into(), ..look() }, None).text, "Den \u{b7} Lounge");
        assert_eq!(mark(&v, false, "Den", &Look { words: "channel".into(), ..look() }, None).text, "Lounge");
    }

    #[test]
    fn view_ids_are_plain() {
        assert_eq!(view_id("discord:@me:5"), "view.me:5");
        assert_eq!(view_id("discord:12:34"), "view.12:34");
        for room in ["discord:@me:5", "discord:12:34"] {
            assert_eq!(view_room(&view_id(room)).as_deref(), Some(room));
        }
        assert_eq!(view_room("other"), None);
    }

    #[test]
    fn naming_others() {
        let names: Vec<String> = ["Ann", "Bo", "Cy", "Di"].iter().map(|n| n.to_string()).collect();
        assert_eq!(naming(&names, 0), "");
        assert_eq!(naming(&names[..1], 5), "Ann");
        assert_eq!(naming(&names[..3], 5), "Ann, Bo and Cy");
        assert_eq!(naming(&names, 2), "Ann, Bo and 2 more");
    }

    fn side_of(people: &[(&str, &str)]) -> Sidebar {
        let mut side = Sidebar::default();
        for (id, room) in people {
            side.voices.insert((*id).to_owned(), Voice { room: (*room).to_owned(), ..Voice::default() });
        }
        side
    }

    #[test]
    fn arrivals_are_told_from_the_first_look() {
        let mut joins = Joins::default();
        joins.update(&side_of(&[("1", "a"), ("2", "a")]), 1_000);
        assert_eq!(joins.elapsed("1", 61_000, false), None, "already there: no time, as in the PR");
        assert_eq!(joins.elapsed("1", 61_000, true), Some((60_000, true)), "counted from the first look");
        joins.update(&side_of(&[("1", "a"), ("2", "b"), ("3", "a")]), 100_000);
        assert_eq!(joins.elapsed("3", 160_000, false), Some((60_000, false)), "arrived");
        assert_eq!(joins.elapsed("2", 160_000, false), Some((60_000, false)), "moved: starts again");
        assert_eq!(joins.elapsed("1", 160_000, false), None, "still unknown");
        joins.update(&side_of(&[("1", "a")]), 200_000);
        assert_eq!(joins.elapsed("3", 200_000, false), None, "left");
        joins.update(&side_of(&[("1", "a"), ("3", "a")]), 300_000);
        assert_eq!(joins.elapsed("3", 330_000, false), Some((30_000, false)), "back: a new time");
    }

    #[test]
    fn an_empty_start_waits_for_the_first_list() {
        let mut joins = Joins::default();
        joins.update(&Sidebar::default(), 0);
        assert!(!joins.based, "not connected yet: nobody listed");
        joins.update(&side_of(&[("1", "a")]), 5_000);
        assert!(joins.based);
        assert_eq!(joins.elapsed("1", 9_000, false), None, "the first list is the baseline");
        let mut quiet = Joins::default();
        for _ in 0..3 {
            quiet.update(&Sidebar::default(), 0);
        }
        assert!(quiet.based, "three empty reads: it really is quiet");
    }

    #[test]
    fn times_are_worded_three_ways() {
        let min = 60_000;
        for (ms, yapfast, words, clock) in [
            (30_000, "<1m", "less than a minute", "0:00"),
            (min, "1m", "1 minute", "0:01"),
            (42 * min, "42m", "42 minutes", "0:42"),
            (65 * min, "1h 05m", "1 hour 5 minutes", "1:05"),
            (120 * min, "2h 00m", "2 hours", "2:00"),
            ((2 * 1440 + 3 * 60 + 7) * min, "2d 3h", "2 days 3 hours", "2d 3:07"),
        ] {
            assert_eq!(lasted(ms, "yapfast"), yapfast);
            assert_eq!(lasted(ms, "words"), words);
            assert_eq!(lasted(ms, "clock"), clock);
        }
        assert_eq!(in_voice(12 * min, false, "yapfast"), "In voice for 12m");
        assert_eq!(in_voice(12 * min, true, "yapfast"), "In voice for at least 12m");
    }
}
