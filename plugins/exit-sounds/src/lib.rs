//! Exit Sounds: a soundboard sound into the call as you leave it.
//!
//! Re-implemented from the behaviour of Equicord's ExitSounds (GPL-3.0). The
//! original patches `disconnect()` to await `SEND_SOUNDBOARD_SOUND` with the
//! sound named by a server and a sound ID first, so everyone still in the
//! call hears it. Here Yapfast asks the plugin before the call closes
//! (`voice_pre_leave`) and the plugin sends the sound with
//! `voice.soundboard_play`; Yapfast holds the leave until Discord took it.
//! Preview plays the sound's file from Discord's CDN at 50, as the original's
//! button does. Added: a person's own files (read once with `files.open` and
//! `http.read`, kept in the plugin's storage), which play on this computer,
//! and rules per server and per channel that pick another sound or silence.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The key of the soundboard sound the settings name.
pub const BOARD: &str = "s:board";

/// The call that plays a soundboard sound into the person's call.
const SOUNDBOARD_PLAY: &str = "voice.soundboard_play";

/// The most a file of the person's may be: what `audio.play` takes inside
/// one call, which also fits one stored value.
pub const MOST_BYTES: u64 = 761_856;

/// The most one `http.read` answers.
const PIECE: u64 = 512 * 1024;

/// A soundboard sound's file, as the soundboard downloads it.
pub fn sound_file(id: &str) -> String {
    format!("https://cdn.discordapp.com/soundboard-sounds/{id}")
}

/// A sound the person can pick: `a:<asset>` or `f:<n>` for a file they added.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub key: String,
    pub name: String,
}

/// A rule for a server or a channel: which sound, `pool` (the sounds that
/// are on), `silent`, or one sound's key.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub place: String,
    pub name: String,
    pub server: bool,
    pub sound: String,
}

impl Rule {
    fn read(value: &Value) -> Option<Rule> {
        Some(Rule {
            place: value["place"].as_str()?.to_owned(),
            name: value["name"].as_str().unwrap_or_default().to_owned(),
            server: value["server"] == true,
            sound: value["sound"].as_str().unwrap_or("pool").to_owned(),
        })
    }

    fn write(&self) -> Value {
        json!({ "place": self.place, "name": self.name, "server": self.server, "sound": self.sound })
    }
}

/// The call this account was in, as far as leaving it goes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    pub room: String,
    pub name: String,
    pub server: Option<String>,
    pub deafened: bool,
}

impl Call {
    pub fn read(value: &Value) -> Option<Call> {
        let room = value["room"].as_str()?.to_owned();
        Some(Call {
            server: value["server"].as_str().map(str::to_owned).or_else(|| server_of(&room)),
            name: value["name"].as_str().unwrap_or_default().to_owned(),
            deafened: value["deafened"] == true,
            room,
        })
    }

    pub fn dm(&self) -> bool {
        self.server.is_none()
    }
}

/// The server of a Discord channel's room id, `discord:<server>:<channel>`.
pub fn server_of(room: &str) -> Option<String> {
    let (server, _) = room.strip_prefix("discord:")?.split_once(':')?;
    (server != "@me").then(|| server.to_owned())
}

/// What leaving `call` plays: the channel's rule, else its server's, else the
/// sounds that are on. `None` for silence.
pub fn choice<'a>(call: &Call, rules: &'a [Rule]) -> &'a str {
    rules
        .iter()
        .find(|rule| !rule.server && rule.place == call.room)
        .or_else(|| rules.iter().find(|rule| rule.server && Some(&rule.place) == call.server.as_ref()))
        .map_or("pool", |rule| rule.sound.as_str())
}

/// One of the pool: at random from `seed`, or the next in turn.
pub fn pick(pool: &[String], turns: bool, turn: u64, seed: u64) -> Option<&String> {
    if pool.is_empty() {
        return None;
    }
    let at = if turns {
        turn as usize % pool.len()
    } else {
        // A little mixing so close clock readings land apart.
        let mut x = seed ^ 0x9e37_79b9_7f4a_7c15;
        x ^= x >> 33;
        x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
        x ^= x >> 33;
        (x % pool.len() as u64) as usize
    };
    pool.get(at)
}

/// Whether a file the person picked can be played: a sound, small enough.
pub fn playable(name: &str, kind: &str, bytes: u64) -> Result<(), String> {
    let lower = name.to_lowercase();
    let sound = kind.starts_with("audio/") || [".wav", ".ogg", ".mp3"].iter().any(|ext| lower.ends_with(ext));
    if !sound {
        return Err(format!("{name} isn't a WAV, Ogg or MP3 sound"));
    }
    if bytes > MOST_BYTES {
        return Err(format!(
            "{name} is {} KB: Yapfast plays a plugin's sound up to {} KB (and 10 seconds), so pick a shorter one",
            bytes.div_ceil(1024),
            MOST_BYTES / 1024
        ));
    }
    Ok(())
}

#[derive(Default)]
struct Exit {
    host: Host,
    call: Option<Call>,
    servers: Vec<(String, String)>,
    /// Server icons by id, from `servers.list`.
    icons: std::collections::HashMap<String, String>,
    choosing: std::collections::HashMap<String, String>,
    /// A file being read in: its body, its name, and the bytes so far.
    reading: Option<(u64, String, Vec<u8>)>,
    /// The call whose leaving `voice_pre_leave` already sounded, so the
    /// call ending doesn't play again.
    sounded: Option<String>,
}

impl Exit {
    fn sounds(&self) -> Vec<Sound> {
        let id = self.host.string("sound_id");
        let name = if id.trim().is_empty() { "Soundboard sound (set its ID)".to_owned() } else { format!("Soundboard sound {}", id.trim()) };
        let mut out: Vec<Sound> = vec![Sound { key: BOARD.to_owned(), name }];
        for file in self.host.get::<Value>("files").and_then(|v| v.as_array().cloned()).unwrap_or_default() {
            if let (Some(id), Some(name)) = (file["id"].as_u64(), file["name"].as_str()) {
                out.push(Sound { key: format!("f:{id}"), name: name.to_owned() });
            }
        }
        out
    }

    fn pool(&self) -> Vec<String> {
        let known: Vec<String> = self.sounds().into_iter().map(|sound| sound.key).collect();
        let pool: Vec<String> = match self.host.get::<Value>("pool") {
            Some(Value::Array(keys)) => keys.iter().filter_map(|key| key.as_str().map(str::to_owned)).collect(),
            _ => vec![BOARD.to_owned()],
        };
        pool.into_iter().filter(|key| known.contains(key)).collect()
    }

    fn rules(&self) -> Vec<Rule> {
        match self.host.get::<Value>("rules") {
            Some(Value::Array(rules)) => rules.iter().filter_map(Rule::read).collect(),
            _ => Vec::new(),
        }
    }

    fn put_rules(&mut self, rules: &[Rule]) {
        let value = Value::Array(rules.iter().map(Rule::write).collect());
        self.host.put("rules", &value);
    }

    /// Plays a sound: the soundboard sound into the call while it is still
    /// there (`into_call`), a file here.
    fn play(&mut self, key: &str, into_call: bool) {
        let volume = self.host.integer("volume").clamp(0, 100);
        if key == BOARD {
            if into_call {
                self.play_board();
            }
        } else if let Some(id) = key.strip_prefix("f:") {
            match self.host.get::<String>(&format!("file.{id}")) {
                Some(bytes) => kit::post(method::AUDIO_PLAY, json!({ "sound_base64": bytes, "volume": volume })),
                None => ui::toast("Couldn't play that sound: its file is gone, so add it again"),
            }
        }
    }

    /// The soundboard sound the settings name, sent into the call as the
    /// original sends it: by its ID and its server's.
    fn play_board(&mut self) {
        let id = self.host.string("sound_id").trim().to_owned();
        if id.is_empty() {
            return;
        }
        let guild = self.host.string("sound_guild");
        let guild = kit::text::server_id(guild.trim());
        let mut payload = json!({ "sound": id });
        if !guild.is_empty() {
            payload["server"] = json!(guild);
        }
        let answer = kit::Request::new(SOUNDBOARD_PLAY, payload).call();
        // The original's toast when Discord refuses it.
        if kit::request::refusal(&answer).is_some() {
            ui::toast("Oops! Something went wrong.");
        }
    }

    /// The person is leaving `room`, which is still open: the sound goes
    /// now, into the call for the soundboard's.
    fn leaving(&mut self, room: &str) {
        let call = match &self.call {
            Some(call) if call.room == room => call.clone(),
            _ => Call { room: room.to_owned(), server: server_of(room), ..Call::default() },
        };
        self.sounded = Some(call.room.clone());
        self.left_as(&call, true);
    }

    /// The call ended, or moved on from `left`, without a leave that
    /// sounded already.
    fn left(&mut self, left: &Call) {
        if self.sounded.take().is_some_and(|room| room == left.room) {
            return;
        }
        self.left_as(left, false);
    }

    fn left_as(&mut self, left: &Call, into_call: bool) {
        if left.deafened && !self.host.boolean("deafened") {
            return;
        }
        if left.dm() && !self.host.boolean("dm_calls") {
            return;
        }
        let rules = self.rules();
        let known: Vec<String> = self.sounds().into_iter().map(|sound| sound.key).collect();
        let key = match choice(left, &rules) {
            "silent" => return,
            "pool" => {
                let pool = self.pool();
                let turns = self.host.string("order") == "turns";
                let turn = self.host.get::<u64>("turn").unwrap_or(0);
                let Some(key) = pick(&pool, turns, turn, kit::now_ms()).cloned() else { return };
                if turns {
                    self.host.put("turn", &(turn + 1));
                }
                key
            }
            key if known.iter().any(|sound| sound == key) => key.to_owned(),
            // A sound that is gone (a file removed): what is on plays instead.
            _ => {
                let pool = self.pool();
                let Some(key) = pool.first().cloned() else { return };
                key
            }
        };
        self.play(&key, into_call);
    }

    fn voice(&mut self, payload: &Value) {
        let now = Call::read(payload);
        if let Some(call) = &now
            && !call.dm()
        {
            self.remember(call);
        }
        let before = std::mem::replace(&mut self.call, now.clone());
        if let Some(call) = &now {
            if before.as_ref().map(|was| (&was.room, was.deafened)) != Some((&call.room, call.deafened)) {
                let kept = json!({ "room": call.room, "name": call.name, "server": call.server, "deafened": call.deafened });
                self.host.put("call", &kept);
            }
        } else if before.is_some() {
            self.host.remove("call");
        }
        match (before, now) {
            (Some(was), None) => self.left(&was),
            (Some(was), Some(now)) if was.room != now.room && self.host.boolean("move") => self.left(&was),
            _ => {}
        }
    }

    /// Calls this account has been in, for the channel picker.
    fn remember(&mut self, call: &Call) {
        let mut calls = self.host.get::<Value>("calls").and_then(|v| v.as_array().cloned()).unwrap_or_default();
        if calls.iter().any(|known| known["id"] == call.room.as_str()) {
            return;
        }
        calls.push(json!({ "id": call.room, "name": call.name, "server": call.server }));
        if calls.len() > 100 {
            calls.remove(0);
        }
        self.host.put("calls", &Value::Array(calls));
    }

    fn icon(&self, server: &str) -> String {
        self.icons.get(server).cloned().unwrap_or_default()
    }

    fn server_name(&self, id: &str) -> Option<String> {
        self.servers.iter().find(|(known, _)| known == id).map(|(_, name)| name.clone())
    }

    fn candidates(&self, kind: &str) -> Vec<(String, String)> {
        let taken: Vec<String> = self.rules().into_iter().map(|rule| rule.place).collect();
        let pool: Vec<(String, String)> = if kind == "server" {
            self.servers.clone()
        } else {
            self.host
                .get::<Value>("calls")
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(|call| {
                    let id = call["id"].as_str()?.to_owned();
                    let name = call["name"].as_str().unwrap_or_default();
                    let label = match call["server"].as_str().and_then(|server| self.server_name(server)) {
                        Some(server) => format!("{name} · {server}"),
                        None => name.to_owned(),
                    };
                    Some((id, label))
                })
                .collect()
        };
        let mut out: Vec<(String, String)> = Vec::new();
        for (id, label) in pool.into_iter().filter(|(id, _)| !taken.contains(id)) {
            let label = if out.iter().any(|(_, l)| *l == label) { format!("{label} ({id})") } else { label };
            out.push((id, label));
        }
        out.truncate(100);
        out
    }

    fn draw_page(&self) {
        let sounds = self.sounds();
        let pool = self.pool();
        let mut rows = vec![
            ui::row([ui::muted("Plays a soundboard sound into the call when you disconnect from voice, so everyone there hears it. Files you add play on this computer only.")]),
            ui::row([ui::settings_form(&["sound_guild", "sound_id"])]),
            ui::row([ui::caption("Sounds")]),
            ui::row([ui::muted("The ones switched on play when you leave anywhere without a rule below.")]),
        ];
        for sound in &sounds {
            let id = sound.key.replace(':', "_");
            let mut cells = vec![ui::icon_button(&format!("play.{id}"), "play", &format!("Play {}", sound.name))];
            if sound.key.starts_with("f:") {
                cells.push(ui::small(ui::ghost(&format!("drop.{id}"), "Remove")));
            }
            cells.push(ui::toggle(&format!("pool.{id}"), "", pool.contains(&sound.key)));
            let description = if sound.key.starts_with("f:") { "Your file" } else { "" };
            rows.push(ui::row([ui::setting_with(&sound.name, description, cells)]));
        }
        if pool.is_empty() {
            rows.push(ui::row([ui::muted("None is on, so leaving is silent except where a rule below picks a sound.")]));
        }
        rows.push(ui::row([ui::setting(
            "Add a sound file",
            "WAV, Ogg or MP3, up to 744 KB and 10 seconds. Kept in the plugin's storage.",
            ui::small(ui::secondary("import", "Choose a file…")),
        )]));

        let rules = self.rules();
        let caption = if rules.is_empty() { "Servers and channels".to_owned() } else { format!("Servers and channels \u{b7} {}", rules.len()) };
        rows.push(ui::row([ui::caption(&caption)]));
        let mut options: Vec<String> = vec!["The sounds that are on".to_owned(), "Silence".to_owned()];
        options.extend(sounds.iter().map(|sound| sound.name.clone()));
        let labels: Vec<&str> = options.iter().map(String::as_str).collect();
        if rules.is_empty() {
            rules_empty(&mut rows);
        }
        for (index, rule) in rules.iter().enumerate().take(30) {
            let chosen = match rule.sound.as_str() {
                "pool" => options[0].clone(),
                "silent" => options[1].clone(),
                key => sounds.iter().find(|sound| sound.key == key).map_or_else(|| options[0].clone(), |sound| sound.name.clone()),
            };
            let server = if rule.server { Some(rule.place.clone()) } else { server_of(&rule.place) };
            rows.push(ui::row([ui::list_row(
                &server.map(|server| self.icon(&server)).unwrap_or_default(),
                shown(&rule.name),
                if rule.server { "Server" } else { "Voice channel" },
                false,
                [ui::dropdown(&format!("rule.{index}"), "", &labels, &chosen), ui::ghost(&format!("unrule.{index}"), "Remove")],
            )]));
        }
        for (kind, singular, empty) in [
            ("server", "a server", "Reading your servers…"),
            ("channel", "a voice channel", "Voice channels show up here once you've been in them while the plugin runs."),
        ] {
            let candidates = self.candidates(kind);
            if candidates.is_empty() {
                rows.push(ui::row([ui::muted(empty)]));
                continue;
            }
            let options: Vec<(String, String)> = candidates
                .iter()
                .map(|(id, label)| {
                    let server = if kind == "server" { Some(id.clone()) } else { server_of(id) };
                    (label.clone(), server.map(|server| self.icon(&server)).unwrap_or_default())
                })
                .collect();
            let labels: Vec<&str> = candidates.iter().map(|(_, label)| label.as_str()).collect();
            let chosen = self.choosing.get(kind).filter(|c| labels.contains(&c.as_str())).cloned().unwrap_or_else(|| labels[0].to_owned());
            let description = if kind == "channel" { "A channel's rule comes before its server's." } else { "" };
            rows.push(ui::row([ui::setting_with(&format!("Add {singular}"), description, [
                ui::picker_with_icons(&format!("pick.{kind}"), "", &options, &chosen),
                ui::small(ui::secondary(&format!("add.{kind}"), "Add")),
            ])]));
        }
        rows.push(ui::row([ui::caption("When and how loud")]));
        rows.push(ui::row([ui::settings_form(&["volume", "order", "deafened", "move", "dm_calls"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn page_input(&mut self, id: &str, value: &str) {
        let key_of = |rest: &str| rest.replacen('_', ":", 1);
        if id == "#opened" {
            if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), "servers") {
                self.reply("servers", answer);
            }
            self.draw_page();
            return;
        }
        if id == "import" {
            if let Some(answer) = self.host.ask(
                method::FILES_OPEN,
                json!({ "title": "a sound to play when you leave voice", "extensions": ["wav", "ogg", "mp3"] }),
                "open",
            ) {
                self.reply("open", answer);
            }
            return;
        }
        if let Some(rest) = id.strip_prefix("play.") {
            let key = key_of(rest);
            if key == BOARD {
                self.preview_board();
            } else {
                self.play(&key, false);
            }
            return;
        }
        if let Some(rest) = id.strip_prefix("pool.") {
            let key = key_of(rest);
            let mut pool = self.pool();
            pool.retain(|known| *known != key);
            if value == "true" {
                pool.push(key);
            }
            self.host.put("pool", &pool);
        } else if let Some(rest) = id.strip_prefix("drop.") {
            let key = key_of(rest);
            if let Some(n) = key.strip_prefix("f:") {
                let mut files = self.host.get::<Value>("files").and_then(|v| v.as_array().cloned()).unwrap_or_default();
                files.retain(|file| file["id"].as_u64().map(|id| id.to_string()).as_deref() != Some(n));
                self.host.put("files", &Value::Array(files));
                self.host.remove(&format!("file.{n}"));
                let mut rules = self.rules();
                for rule in rules.iter_mut().filter(|rule| rule.sound == key) {
                    rule.sound = "pool".to_owned();
                }
                self.put_rules(&rules);
            }
        } else if let Some(kind) = id.strip_prefix("pick.") {
            self.choosing.insert(kind.to_owned(), value.to_owned());
            return;
        } else if let Some(kind) = id.strip_prefix("add.") {
            let candidates = self.candidates(kind);
            let chosen = self.choosing.remove(kind);
            if let Some((place, label)) = candidates.iter().find(|(_, label)| Some(label) == chosen.as_ref()).or(candidates.first()) {
                let mut rules = self.rules();
                rules.push(Rule { place: place.clone(), name: label.clone(), server: kind == "server", sound: "silent".to_owned() });
                self.put_rules(&rules);
            }
        } else if let Some(index) = id.strip_prefix("unrule.").and_then(|n| n.parse::<usize>().ok()) {
            let mut rules = self.rules();
            if index < rules.len() {
                rules.remove(index);
                self.put_rules(&rules);
            }
        } else if let Some(index) = id.strip_prefix("rule.").and_then(|n| n.parse::<usize>().ok()) {
            let sounds = self.sounds();
            let sound = match value {
                "The sounds that are on" => "pool".to_owned(),
                "Silence" => "silent".to_owned(),
                name => match sounds.iter().find(|sound| sound.name == name) {
                    Some(sound) => sound.key.clone(),
                    None => return,
                },
            };
            let mut rules = self.rules();
            if let Some(rule) = rules.get_mut(index) {
                rule.sound = sound;
                self.put_rules(&rules);
            }
        } else {
            return;
        }
        self.draw_page();
    }

    /// Preview, as the original's play button: the sound's file from
    /// Discord's CDN, at 50, here only.
    fn preview_board(&mut self) {
        let id = self.host.string("sound_id").trim().to_owned();
        if id.is_empty() {
            return;
        }
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, yapfast_pdk::http::HttpRequest::get(&sound_file(&id)), "preview") {
            self.reply("preview", answer);
        }
    }

    fn read_on(&mut self) {
        let Some((body, _, bytes)) = &self.reading else { return };
        let payload = json!({ "body": body, "offset": bytes.len(), "length": PIECE });
        if let Some(answer) = self.host.ask(method::HTTP_READ, payload, "read") {
            self.reply("read", answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        match (tag, answer) {
            ("preview", HostReturn::Ok(response)) => {
                let played = match (response["body_base64"].as_str(), response["body_id"].as_u64()) {
                    _ if !(200..300).contains(&response["status"].as_u64().unwrap_or(0)) => None,
                    (Some(bytes), _) => Some(json!({ "sound_base64": bytes, "volume": 50 })),
                    (None, Some(body)) => Some(json!({ "body": body, "volume": 50 })),
                    _ => None,
                };
                match played {
                    Some(payload) => kit::post(method::AUDIO_PLAY, payload),
                    None => ui::toast("Couldn't download that soundboard sound: check its ID"),
                }
            }
            ("preview", HostReturn::Denied { reason } | HostReturn::Error { message: reason }) => {
                ui::toast(&format!("Couldn't download that soundboard sound: {reason}"));
            }
            ("servers", HostReturn::Ok(Value::Array(servers))) => {
                for server in &servers {
                    if let (Some(id), Some(icon)) = (server["id"].as_str(), server["icon"].as_str().filter(|icon| icon.starts_with("https://"))) {
                        self.icons.insert(kit::text::server_id(id).to_owned(), icon.to_owned());
                    }
                }
                self.servers = servers
                    .iter()
                    .filter_map(|server| {
                        let id = server["id"].as_str()?;
                        Some((kit::text::server_id(id).to_owned(), server["name"].as_str().unwrap_or(id).to_owned()))
                    })
                    .collect();
                self.servers.sort_by_key(|(_, name)| name.to_lowercase());
                self.draw_page();
            }
            ("open", HostReturn::Ok(opened)) => {
                if opened["opened"] != true {
                    return;
                }
                let (Some(body), name) = (opened["body"].as_u64(), opened["name"].as_str().unwrap_or("sound").to_owned()) else { return };
                let bytes = opened["bytes"].as_u64().unwrap_or(0);
                if let Err(why) = playable(&name, opened["type"].as_str().unwrap_or_default(), bytes) {
                    kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                    ui::toast(&format!("Couldn't add the sound: {why}"));
                    return;
                }
                self.reading = Some((body, name, Vec::new()));
                self.read_on();
            }
            ("read", HostReturn::Ok(piece)) => {
                let Some((body, name, mut got)) = self.reading.take() else { return };
                if let Some(data) = piece["data_base64"].as_str().and_then(yapfast_pdk::wire::base64::decode) {
                    got.extend_from_slice(&data);
                }
                if piece["eof"] == false && (got.len() as u64) <= MOST_BYTES {
                    self.reading = Some((body, name, got));
                    self.read_on();
                    return;
                }
                kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                if got.is_empty() {
                    ui::toast("Couldn't add the sound: the file came back empty");
                    return;
                }
                if got.len() as u64 > MOST_BYTES {
                    ui::toast(&format!("Couldn't add the sound: the file is larger than {} KB", MOST_BYTES / 1024));
                    return;
                }
                let data = yapfast_pdk::wire::base64::encode(&got);
                let mut files = self.host.get::<Value>("files").and_then(|v| v.as_array().cloned()).unwrap_or_default();
                let id = files.iter().filter_map(|file| file["id"].as_u64()).max().map_or(1, |n| n + 1);
                self.host.put(&format!("file.{id}"), &data);
                let shown = name.rsplit_once('.').map_or(name.as_str(), |(stem, _)| stem).to_owned();
                files.push(json!({ "id": id, "name": ui::clip(&shown, 40) }));
                self.host.put("files", &Value::Array(files));
                let mut pool = self.pool();
                pool.push(format!("f:{id}"));
                self.host.put("pool", &pool);
                ui::toast(&format!("Added {shown} and switched it on"));
                self.draw_page();
            }
            ("open" | "read", HostReturn::Denied { reason } | HostReturn::Error { message: reason }) => {
                if let Some((body, ..)) = self.reading.take() {
                    kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                }
                ui::toast(&format!("Couldn't open the sound file: {reason}"));
            }
            _ => {}
        }
    }
}

/// A rule's place as shown: one kept with the speaker sign older versions
/// put before a channel loses it, since its server's icon stands there.
fn shown(name: &str) -> &str {
    name.strip_prefix("🔊 ").unwrap_or(name)
}

fn rules_empty(rows: &mut Vec<Value>) {
    rows.push(ui::row([ui::muted("None yet, so every call plays the sounds that are on. Add a server or a channel to give it its own sound or silence.")]));
}

impl Plugin for Exit {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        if let Some(HostReturn::Ok(call)) = self.host.ask(method::VOICE_STATE, json!({}), "call") {
            self.call = Call::read(&call);
        }
        // An instance Yapfast let go while idle is started again by the call
        // ending, when the call is already gone: the one kept says what it was.
        if self.call.is_none() {
            self.call = self.host.get::<Value>("call").as_ref().and_then(Call::read);
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            if tag == "call" {
                if let HostReturn::Ok(call) = answer
                    && self.call.is_none()
                {
                    self.call = Call::read(&call);
                }
                continue;
            }
            self.reply(&tag, answer);
        }
    }

    /// `voice_pre_leave`: the person is leaving, and the call is still open.
    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        if let Some(leaving) = hook.voice_leave() {
            let room = leaving.room.clone();
            self.leaving(&room);
        }
        Ok(HookOutcome::Unchanged)
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "voice_state" {
            let payload = event.payload().clone();
            self.voice(&payload);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, value, .. } = input
            && slot == "settings.page"
        {
            self.page_input(&id, &value);
        }
    }
}

yapfast_plugin!(Exit);

#[cfg(test)]
mod tests {
    use super::*;

    fn call(room: &str) -> Call {
        Call { room: room.into(), server: server_of(room), ..Call::default() }
    }

    #[test]
    fn a_channel_rule_beats_its_server() {
        let rules = vec![
            Rule { place: "1".into(), name: "Book Club".into(), server: true, sound: "silent".into() },
            Rule { place: "discord:1:9".into(), name: "Lounge".into(), server: false, sound: "s:board".into() },
        ];
        assert_eq!(choice(&call("discord:1:9"), &rules), "s:board");
        assert_eq!(choice(&call("discord:1:8"), &rules), "silent");
        assert_eq!(choice(&call("discord:2:8"), &rules), "pool");
        assert_eq!(choice(&call("discord:@me:5"), &rules), "pool");
        assert!(call("discord:@me:5").dm());
    }

    #[test]
    fn turns_go_round_and_random_stays_inside() {
        let pool: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        assert_eq!(pick(&pool, true, 4, 0).unwrap(), "b");
        for seed in 0..50 {
            assert!(pool.contains(pick(&pool, false, 0, seed).unwrap()));
        }
        assert!(pick(&[], false, 0, 1).is_none());
    }

    #[test]
    fn only_small_sounds_are_kept() {
        assert!(playable("bye.mp3", "audio/mpeg", 1000).is_ok());
        assert!(playable("bye.WAV", "application/octet-stream", 1000).is_ok());
        assert!(playable("cat.png", "image/png", 10).is_err());
        assert!(playable("long.ogg", "audio/ogg", MOST_BYTES + 1).unwrap_err().contains("745 KB"));
    }

    #[test]
    fn a_call_reads_its_server() {
        let call = Call::read(&json!({ "room": "discord:5:6", "name": "Games", "deafened": true })).unwrap();
        assert_eq!(call.server.as_deref(), Some("5"));
        assert!(call.deafened);
        assert!(Call::read(&json!({ "room": null })).is_none());
    }
}
