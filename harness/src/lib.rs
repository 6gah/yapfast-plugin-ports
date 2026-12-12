//! The ports' test harness: each port runs in Yapfast's own plugin helper,
//! `yapfast-plugins run`, the binary the app starts, over the same framed pipe.
//! This crate stands where the app would: it says hello, activates the plugin
//! from its folder, sends it events, hooks, commands, clicks and the four
//! optional questions, and answers every host call the plugin makes, the way a
//! parent does — storage and settings in memory, slots recorded, everything
//! else `true` unless a test says otherwise.
//!
//! The helper binary is `$YAPFAST_PLUGINS`; `scripts/test.sh` builds it from a
//! Yapfast checkout and points this at it.
//!
//! It speaks the frames itself, with JSON only, so it builds without Yapfast's
//! crates: a 13-byte header (u32 length, u8 kind, u64 id, little-endian) and a
//! JSON payload tagged by `t`.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

/// The id and text shapes the real host hands plugins: build test data with these.
pub mod host_apis;
pub mod real;

const HELLO: u8 = 1;
const REQUEST: u8 = 2;
const REPLY: u8 = 3;

/// How long one step may take before the test says what the helper did.
const BUDGET: Duration = Duration::from_secs(20);
/// How long the pipe must stay silent for a step with no answer to be over.
const QUIET: Duration = Duration::from_millis(400);

/// What a test answers one host call with: the `HostReturn` JSON.
pub type Answer = Box<dyn FnMut(&Value) -> Value>;

pub fn ok(value: Value) -> Value {
    json!({ "ok": value })
}

pub fn pending(tag: &str) -> Value {
    json!({ "pending": { "tag": tag } })
}

pub fn denied(reason: &str) -> Value {
    json!({ "denied": { "reason": reason } })
}

/// An HTTP answer with a text body.
/// A person as events and calls name them, with their avatar.
pub fn person(id: &str, name: &str, avatar: Option<&str>) -> Value {
    let mut view = json!({ "id": id, "name": name });
    if let Some(avatar) = avatar {
        view["avatar"] = json!(avatar);
    }
    view
}

/// A message as an event or `messages.get` carries it: `body` the way the
/// timeline reads it (mentions as `@Name`) and `body_raw` as Discord holds it
/// (`<@id>`, `<@&role>`, `<#channel>`).
pub fn message(room: &str, id: &str, author: Value, body: &str, body_raw: &str) -> Value {
    json!({ "id": id, "room": room, "author": author, "body": body, "body_raw": body_raw, "at": 1_767_225_600_000u64 })
}

pub fn http_text(status: u16, body: &str) -> Value {
    ok(json!({
        "status": status,
        "headers": [["content-type", "application/json"]],
        "url": "https://example.test/",
        "bytes": body.len(),
        "body_base64": base64(body.as_bytes()),
    }))
}

/// The repository's root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// A plugin's folder under `plugins/`.
pub fn folder(name: &str) -> PathBuf {
    root().join("plugins").join(name)
}

/// A call the plugin made, and what it asked.
#[derive(Clone, Debug)]
pub struct Called {
    pub method: String,
    pub payload: Value,
}

/// A call answered `pending`, waiting for the test to finish it.
#[derive(Clone, Debug)]
struct Waiting {
    call: u64,
    method: String,
    payload: Value,
}

/// Starts one plugin: `Fake::new("text-replace").setting("rules", …).start()`.
pub struct Builder {
    open: Option<String>,
    running: bool,
    dir: PathBuf,
    settings: Map<String, Value>,
    storage: Map<String, Value>,
    answers: HashMap<String, Answer>,
}

impl Builder {
    pub fn setting(mut self, key: &str, value: Value) -> Self {
        self.settings.insert(key.to_owned(), value);
        self
    }

    pub fn stored(mut self, key: &str, value: Value) -> Self {
        self.storage.insert(key.to_owned(), value);
        self
    }

    /// Answers every call of `method` with what `answer` returns.
    pub fn answer(mut self, method: &str, answer: impl FnMut(&Value) -> Value + 'static) -> Self {
        self.answers.insert(method.to_owned(), Box::new(answer));
        self
    }

    /// `voice.person_volume` answers `percent` and `muted` (100 and not muted
    /// unless a test says).
    pub fn person_volume(self, percent: u16, muted: bool) -> Self {
        self.answer("voice.person_volume", move |_| ok(json!({ "percent": percent, "muted": muted })))
    }

    /// `servers.details` answers `details` (the whole object: roles, emojis,
    /// stickers, permissions and host-apis-b's owner, created_ms, member_count,
    /// boosts, ...); missing lists are filled in empty.
    pub fn server_details(self, details: Value) -> Self {
        self.answer("servers.details", move |_| {
            let mut answer = details.clone();
            for list in ["roles", "emojis", "stickers"] {
                if answer.get(list).is_none() {
                    answer[list] = json!([]);
                }
            }
            if answer.get("permissions").is_none() {
                answer["permissions"] = json!("0");
            }
            ok(answer)
        })
    }

    /// `discord.reaction_users` answers these people (`person()` values).
    pub fn reactors(self, people: Vec<Value>) -> Self {
        self.answer("discord.reaction_users", move |_| ok(json!(people)))
    }

    /// `discord.unfurl` answers `{ links: [{ url, embeds }] }`, each link asked
    /// given `embeds(url)`.
    pub fn unfurls(self, mut embeds: impl FnMut(&str) -> Vec<Value> + 'static) -> Self {
        self.answer("discord.unfurl", move |asked| {
            let links: Vec<Value> = asked["urls"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|url| json!({ "url": url, "embeds": embeds(url) }))
                .collect();
            ok(json!({ "links": links, "other": [] }))
        })
    }

    /// `rooms.overwrites` answers these overwrites (`{ id, kind, allow, deny }`).
    pub fn room_overwrites(self, overwrites: Vec<Value>, permissions: &str, hidden: bool) -> Self {
        let permissions = permissions.to_owned();
        self.answer("rooms.overwrites", move |_| ok(json!({ "overwrites": overwrites, "permissions": permissions, "hidden": hidden })))
    }

    /// `rooms.hidden` answers these rooms (`{ room, name, kind, parent?, position, voice }`).
    pub fn hidden_rooms(self, rooms: Vec<Value>) -> Self {
        self.answer("rooms.hidden", move |_| ok(json!(rooms)))
    }

    /// `invites.get` answers `info`, its `code` the one asked.
    pub fn invite_info(self, info: Value) -> Self {
        self.answer("invites.get", move |asked| {
            let mut answer = info.clone();
            answer["code"] = asked["code"].clone();
            ok(answer)
        })
    }

    /// `invites.create` answers `{ code, url }`.
    pub fn new_invite(self, code: &str) -> Self {
        let code = code.to_owned();
        self.answer("invites.create", move |_| ok(json!({ "code": code, "url": format!("https://discord.gg/{code}") })))
    }

    /// `channels.create` answers `{ room }`.
    pub fn created_channel(self, room: &str) -> Self {
        let room = room.to_owned();
        self.answer("channels.create", move |_| ok(json!({ "room": room })))
    }

    /// Every one of Discord's later calls in `methods` answers `true` at once
    /// (pins, suppressing embeds, friend requests, deleting a channel, ...).
    pub fn later_true(mut self, methods: &[&str]) -> Self {
        for method in methods {
            self = self.answer(method, |_| ok(json!(true)));
        }
        self
    }

    /// A conversation is open as the plugin starts: the host sends it a
    /// `room_selected` with `start: true` first (to a plugin that listens for
    /// the event and holds `servers.read`), so it never has to ask which room.
    pub fn room_open(mut self, room: &str) -> Self {
        self.open = Some(room.to_owned());
        self
    }

    /// Events carry this computer's time, a second and a quarter apart, and
    /// `app.now` follows: for what shows times to a person.
    pub fn running_clock(mut self) -> Self {
        self.running = true;
        self
    }

    pub fn start(self) -> Fake {
        Fake::start(self)
    }
}

/// The helper with one plugin in it, and everything it has done.
/// One file the fake parent holds for the upload hook.
#[derive(Clone, Debug, Default)]
pub struct Upload {
    pub name: String,
    /// The person's file.
    pub bytes: Vec<u8>,
    /// The plugin answered `hold`.
    pub held: bool,
    /// What it wrote in its place, in order.
    pub written: Vec<u8>,
    /// `uploads.finish`'s payload, once it came.
    pub finished: Option<Value>,
}

impl Upload {
    /// The file that goes, as `uploads.finish` said: the person's, the
    /// plugin's, or none.
    pub fn sent(&self) -> Option<&[u8]> {
        match self.finished.as_ref()?["send"].as_str() {
            Some("original") => Some(&self.bytes),
            Some("replacement") => Some(&self.written),
            _ => None,
        }
    }
}

pub struct Fake {
    /// What host-apis' calls left (`host_apis.rs`).
    pub api: host_apis::ApiState,
    child: Child,
    stdin: ChildStdin,
    frames: Receiver<(u8, u64, Vec<u8>)>,
    next: u64,
    _cache: tempfile::TempDir,
    pub id: String,
    pub manifest: Value,
    pub settings: Map<String, Value>,
    pub storage: Map<String, Value>,
    answers: HashMap<String, Answer>,
    waiting: Vec<Waiting>,
    watch: Option<u64>,
    /// Every host call, in order.
    pub calls: Vec<Called>,
    /// What the plugin drew, by slot; `dialog` included.
    pub slots: BTreeMap<String, Value>,
    /// What it drew in a profile slot for one person (`ui.set_slot`'s
    /// `person`), by slot and then person; `slots` holds only its drawing for
    /// everyone else.
    pub person_slots: BTreeMap<String, BTreeMap<String, Value>>,
    pub toasts: Vec<String>,
    /// Every `ui.toast` payload whole (host-next's cards: `title`, `from`,
    /// `avatar`, `person`, `icon`, `room`, `message`, `id`, `timeout_ms`,
    /// `sticky`, `key`), in order; `toasts` holds only their words.
    pub toast_cards: Vec<Value>,
    pub notices: Vec<String>,
    /// The files on their way up (`Fake::upload_file`), by their number, and
    /// what the plugin did with each (`uploads.read`, `.write`, `.finish`).
    pub uploads: BTreeMap<u64, Upload>,
    /// Decorations it answered, by message.
    pub decorations: BTreeMap<String, Value>,
    /// Code blocks it coloured, identities and member badges it answered.
    pub answers_kept: Vec<Value>,
    pub logs: Vec<String>,
    pub faults: Vec<Value>,
    /// Calls refused for a capability the manifest doesn't declare.
    pub refusals: Vec<String>,
    /// Its marks on the rail and the friends page (`ui.mark_place`), by
    /// `place:id` (`home:` for the home); a mark of nothing removes one.
    pub places: BTreeMap<String, Value>,
    /// What it last asked of the picker (`ui.picker_options`), the viewer and
    /// players (`ui.media_options`) and message times (`ui.time_options`);
    /// `None` once taken back with `{}`.
    pub picker_options: Option<Value>,
    pub media_options: Option<Value>,
    pub time_options: Option<Value>,
    /// Its own `:` suggestions (`ui.set_suggestions`), the last list.
    pub suggestions: Vec<Value>,
    /// The time events carry and `app.now` answers: 2026-01-01 00:00 UTC,
    /// fixed, unless the test asked for a running clock.
    pub clock_ms: u64,
    /// A running clock: this computer's time at the start, a second and a
    /// quarter later at each event (`Builder::running_clock`).
    running: bool,
}

impl Fake {
    pub fn new(name: &str) -> Builder {
        Builder {
            open: None,
            running: false,
            dir: folder(name),
            settings: Map::new(),
            storage: Map::new(),
            answers: HashMap::new(),
        }
    }

    fn start(builder: Builder) -> Fake {
        let manifest: Value = serde_json::from_slice(
            &std::fs::read(builder.dir.join("yapfast-plugin.json")).expect("the plugin's manifest"),
        )
        .expect("the manifest is JSON");
        let id = manifest["id"].as_str().expect("an id").to_owned();
        // Unset settings read as their defaults, as Yapfast fills them in.
        let mut settings = Map::new();
        for setting in manifest["settings"].as_array().into_iter().flatten() {
            let key = setting["key"].as_str().unwrap_or_default().to_owned();
            let default = match setting.get("default") {
                Some(value) => value.clone(),
                None => match setting["type"].as_str() {
                    Some("bool") => json!(false),
                    Some("list") => json!([]),
                    Some("string") => json!(""),
                    Some("select") => setting["options"][0]
                        .get("value")
                        .cloned()
                        .unwrap_or_else(|| setting["options"][0].clone()),
                    Some("slider" | "number" | "integer") => setting.get("min").cloned().unwrap_or(json!(0)),
                    _ => Value::Null,
                },
            };
            settings.insert(key, default);
        }
        settings.extend(builder.settings);

        let helper = std::env::var_os("YAPFAST_PLUGINS")
            .map(PathBuf::from)
            .expect("YAPFAST_PLUGINS names the `yapfast-plugins` helper; scripts/test.sh sets it");
        let cache = tempfile::tempdir().expect("a cache folder");
        let mut child = Command::new(&helper)
            .arg("run")
            .arg("--cache")
            .arg(cache.path())
            .arg("--store")
            .arg(builder.dir.canonicalize().expect("the plugin folder"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap_or_else(|error| panic!("{} didn't start: {error}", helper.display()));
        let stdin = child.stdin.take().expect("stdin");
        let stdout = child.stdout.take().expect("stdout");
        let (sender, frames) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut header = [0u8; 13];
                if reader.read_exact(&mut header).is_err() {
                    return;
                }
                let length = u32::from_le_bytes(header[0..4].try_into().unwrap()) as usize;
                let kind = header[4];
                let id = u64::from_le_bytes(header[5..13].try_into().unwrap());
                let mut payload = vec![0; length];
                if reader.read_exact(&mut payload).is_err() || sender.send((kind, id, payload)).is_err() {
                    return;
                }
            }
        });
        let mut fake = Fake {
            api: host_apis::ApiState::default(),
            child,
            stdin,
            frames,
            next: 1,
            _cache: cache,
            id,
            manifest,
            settings,
            storage: builder.storage,
            answers: builder.answers,
            waiting: Vec::new(),
            watch: None,
            calls: Vec::new(),
            slots: BTreeMap::new(),
            person_slots: BTreeMap::new(),
            toasts: Vec::new(),
            toast_cards: Vec::new(),
            notices: Vec::new(),
            uploads: BTreeMap::new(),
            decorations: BTreeMap::new(),
            answers_kept: Vec::new(),
            logs: Vec::new(),
            faults: Vec::new(),
            refusals: Vec::new(),
            places: BTreeMap::new(),
            picker_options: None,
            media_options: None,
            time_options: None,
            suggestions: Vec::new(),
            clock_ms: if builder.running {
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
            } else {
                1_767_225_600_000
            },
            running: builder.running,
        };
        fake.write(HELLO, 1, &json!({ "t": "hello", "api": 1 }));
        fake.until("ready", |message| message["t"] == "ready");
        let wasm = builder
            .dir
            .join(fake.manifest["wasm"].as_str().unwrap_or("plugin.wasm"))
            .canonicalize()
            .expect("the plugin's module is built: run scripts/build.sh");
        fake.send_kept();
        let pages = fake.manifest["limits"]["memory_pages"].as_u64().unwrap_or(256);
        let wasi = fake.manifest["wasi"].as_bool().unwrap_or(false);
        fake.request(json!({
            "t": "activate",
            "plugin": fake.id,
            "load": { "wasm": wasm, "memory_pages": pages, "wasi": wasi },
        }));
        fake.until("activated", |message| message["t"] == "activated");
        fake.settle();
        // A conversation open as the plugin starts: the host sends a plugin that
        // listens for `room_selected` and holds `servers.read` the room first.
        // `room_open` names it; a test's `rooms.selected` answer is the same room.
        let listens = fake.manifest["activation"]["on"].as_array().is_some_and(|on| on.iter().any(|one| one == "event:room_selected"));
        let mut view = None;
        if let Some(room) = builder.open {
            assert!(fake.has("servers.read") && listens, "the host sends a start-up `room_selected` only to a plugin that holds `servers.read` and names `event:room_selected`");
            let name = room.rsplit(':').next().unwrap_or("room").to_owned();
            view = Some(real::room_view(&room, &name));
        } else if listens
            && fake.has("servers.read")
            && let Some(answer) = fake.answers.get_mut("rooms.selected")
            && let Some(open) = answer(&json!({}))["ok"].as_object().cloned()
            && open.get("id").is_some_and(Value::is_string)
        {
            view = Some(Value::Object(open));
        }
        if let Some(mut view) = view {
            view["start"] = json!(true);
            let room = view["id"].as_str().unwrap_or_default().to_owned();
            fake.event("room_selected", Some(&room), None, false, view);
        }
        fake
    }

    fn write(&mut self, kind: u8, id: u64, message: &Value) {
        let payload = serde_json::to_vec(message).expect("JSON");
        let mut frame = Vec::with_capacity(13 + payload.len());
        frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        frame.push(kind);
        frame.extend_from_slice(&id.to_le_bytes());
        frame.extend_from_slice(&payload);
        self.stdin.write_all(&frame).expect("the helper's pipe");
        self.stdin.flush().expect("the helper's pipe");
    }

    fn request(&mut self, message: Value) {
        self.next += 1;
        let id = self.next;
        self.write(REQUEST, id, &message);
    }

    /// Reads frames, answering calls, until one matches; `None` when the pipe
    /// stays quiet for `quiet` (only when `quiet` is given).
    fn read(&mut self, what: &str, quiet: Option<Duration>, mut wanted: impl FnMut(&Value) -> bool) -> Option<Value> {
        let deadline = Instant::now() + BUDGET;
        loop {
            let wait = match quiet {
                Some(quiet) => quiet,
                None => deadline.saturating_duration_since(Instant::now()),
            };
            let (_, frame_id, payload) = match self.frames.recv_timeout(wait) {
                Ok(frame) => frame,
                Err(RecvTimeoutError::Timeout) if quiet.is_some() => return None,
                Err(error) => panic!(
                    "waiting for {what}: {error:?}; logs {:?}, faults {:?}, calls {:?}",
                    self.logs,
                    self.faults,
                    self.calls.iter().map(|call| &call.method).collect::<Vec<_>>()
                ),
            };
            if Instant::now() > deadline {
                panic!("waiting for {what}, the helper kept talking past the budget");
            }
            let message: Value = serde_json::from_slice(&payload).expect("a frame is JSON");
            if std::env::var_os("PORTS_DEBUG").is_some() {
                eprintln!("FRAME {}", String::from_utf8_lossy(&payload).chars().take(300).collect::<String>());
            }
            match message["t"].as_str() {
                Some("call") => self.called(frame_id, &message),
                Some("log") => self.logs.push(format!(
                    "{}: {}",
                    message["record"]["level"].as_str().unwrap_or("?"),
                    message["record"]["message"].as_str().unwrap_or("")
                )),
                Some("fault") => self.faults.push(message["fault"].clone()),
                _ => {}
            }
            if wanted(&message) {
                return Some(message);
            }
        }
    }

    fn until(&mut self, what: &str, wanted: impl FnMut(&Value) -> bool) -> Value {
        self.read(what, None, wanted).expect("an answer")
    }

    /// Answers calls until the pipe is quiet.
    pub fn settle(&mut self) {
        let _ = self.read("quiet", Some(QUIET), |_| false);
    }

    fn called(&mut self, frame: u64, message: &Value) {
        let call = message["call"].as_u64().expect("a call id");
        let method = message["request"]["method"].as_str().unwrap_or_default().to_owned();
        let payload = message["request"]["payload"].clone();
        if std::env::var_os("PORTS_DEBUG").is_some() { eprintln!("CALLED {method} (have {})", self.calls.len()); }
        self.calls.push(Called {
            method: method.clone(),
            payload: payload.clone(),
        });
        let answer = self.answer_for(call, &method, &payload);
        if answer.get("pending").is_some() {
            // The helper already told the guest `pending`; the parent answers
            // such a call once, later, with what it is. That is `finish`.
            self.waiting.push(Waiting {
                call,
                method: method.clone(),
                payload,
            });
            return;
        }
        let reply = json!({ "t": "return", "plugin": self.id, "call": call, "answer": answer });
        self.write(REPLY, frame, &reply);
    }

    /// The capability the app's bridge checks before it answers `method`
    /// (`yapfast-plugins/src/bridge/session_answer.rs`, and the calls the
    /// permissions page lists), refused here as there.
    fn needs(method: &str) -> Option<&'static str> {
        Some(match method {
            m if m.starts_with("storage.") => "storage",
            "rooms.selected" | "rooms.get" | "rooms.list" | "servers.list" | "servers.details" => "servers.read",
            "messages.get" | "messages.history" | "discord.reactors" => "messages.read",
            "people.get" | "people.member" | "people.members" | "people.profile" | "people.friends"
            | "people.blocked" | "people.badges" => "people.read",
            "media.get" | "gifs.favourites" => "media.read",
            "voice.state" | "voice.settings" => "voice.read",
            "voice.set" => "voice.control",
            m if m.starts_with("uploads.") => "uploads.intercept",
            "microphone.start" | "microphone.stop" | "microphone.read" | "microphone.play" => "microphone",
            "messages.voice" => "messages.send",
            "messages.attach" => "messages.attach",
            "messages.retain_style" => "messages.retain",
            "messages.search" => "messages.search",
            "drafts.list" => "drafts.read",
            "account.sessions" => "account.sessions",
            "profile.set" => "profile.write",
            "overlay.set" | "overlay.clear" | "overlay.picture" => "overlay",
            "oauth.login" | "oauth.token" | "oauth.logout" => "oauth.login",
            "relationships.affinities" => "relationships.read",
            // http.read and http.release read and let go of a body the plugin
            // already holds, which the bridge answers without a capability.
            "window.set_title" => "window.title",
            "messages.send" | "messages.edit" | "messages.delete" | "messages.react" => "messages.send",
            "discord.add_emoji" | "discord.add_sticker" | "discord.pause_invites" => "servers.manage",
            "notify.send" => "notifications",
            "clipboard.write" => "clipboard.write",
            "open.url" => "open.app",
            "audio.play" | "audio.play_builtin" => "audio.play",
            "sounds.replace" | "sounds.clear" => "sounds.replace",
            "voice.soundboard_play" => "voice.soundboard",
            "audio.speak" => "audio.speak",
            "files.save" => "files.save",
            "files.open" => "files.open",
            "activity.set" | "activity.clear" => "activity.set",
            "spotify.set_overrides" => "spotify.overrides",
            m if m.starts_with("spotify.") => "spotify.control",
            "discord.set_status" | "discord.set_custom_status" | "discord.set_activity" | "discord.clear_activity" => "presence.write",
            "discord.mark_read" | "discord.set_mute" => "notifications.manage",
            "http.fetch" => "network",
            // host-apis-b (more_calls.rs `MoreCall::capability`, session_answer.rs).
            "ui.picker_options" | "ui.media_options" | "ui.time_options" => "ui.modify",
            "messages.suppress_embeds" | "messages.pin" => "messages.send",
            "discord.unfurl" | "discord.reaction_users" => "messages.read",
            "voice.set_person_volume" | "voice.set_camera" | "voice.go_live" | "voice.stop_live" => "voice.control",
            "voice.person_volume" => "voice.read",
            "rooms.overwrites" | "rooms.hidden" | "invites.get" => "servers.read",
            "relationships.add" | "relationships.remove" | "friends.invites" | "friends.invite_create"
            | "friends.invites_revoke" => "relationships.write",
            "channels.create" | "channels.delete" | "invites.create" | "servers.set_invites_disabled" => "servers.manage",
            // host-apis (session_answer.rs, more_calls.rs).
            "ui.mark_row" | "ui.clear_rows" => "channels.decorate",
            "voice.join" | "voice.leave" => "voice.control",
            "discord.invite" | "servers.folders" => "servers.read",
            "discord.moderate" => "servers.manage",
            "servers.arrange" => "servers.arrange",
            // pane-apis (more_calls.rs): the split's dot, folding panes.
            "ui.mark_beside" => "channels.decorate",
            "ui.fold_panes" | "ui.pin_pane" => "ui.modify",
            _ => return None,
        })
    }

    /// Whether the manifest declares `capability`.
    pub fn has(&self, capability: &str) -> bool {
        self.manifest["permissions"]["capabilities"]
            .as_array()
            .is_some_and(|all| all.iter().any(|one| one == capability))
    }

    /// An error answer for a call whose payload Yapfast refuses, kept in `refusals`.
    fn refused_with(&mut self, method: &str, why: String) -> Value {
        let refusal = format!("`{method}`: {why}");
        self.refusals.push(refusal.clone());
        json!({ "error": { "message": refusal } })
    }

    /// `ui.mark_place`, checked as `session_more.rs` `place_mark` checks it.
    fn mark_place(&mut self, payload: &Value) -> Result<(), String> {
        let place = payload["place"].as_str().unwrap_or_default();
        if !["server", "folder", "home", "rail_item", "friend"].contains(&place) {
            return Err(format!("Yapfast has no place called `{place}`"));
        }
        let id = payload["id"].as_str().unwrap_or_default().trim().to_owned();
        if place == "home" && !id.is_empty() {
            return Err("the DM home is one place: `home` takes no `id`".into());
        }
        if place != "home" && (id.is_empty() || id.len() > 512) {
            return Err(format!("a `{place}` place needs its `id`, at most 512 bytes"));
        }
        if place == "rail_item"
            && !self.manifest["rail_items"].as_array().is_some_and(|items| items.iter().any(|item| item["action"] == id.as_str()))
        {
            return Err(format!("`{id}` isn't one of this plugin's `rail_items`"));
        }
        let badges = payload["badges"].as_array().cloned().unwrap_or_default();
        if badges.len() > 3 {
            return Err("a place takes at most 3 badges from one plugin".into());
        }
        let tooltip = payload["tooltip"].as_str().unwrap_or_default().trim();
        if tooltip.chars().count() > 200 || tooltip.lines().count() > 4 {
            return Err("a tooltip is at most 200 characters on 4 lines".into());
        }
        if payload["name"].as_str().is_some_and(|name| name.trim().chars().count() > 100) {
            return Err("a name is at most 100 characters".into());
        }
        if let Some(icon) = payload["icon"].as_str().map(str::trim).filter(|icon| !icon.is_empty())
            && !(icon.starts_with("https://") || !icon.contains(['/', ':', '.']))
        {
            return Err(format!("`{icon}` is neither an https:// picture nor one of Yapfast's icons"));
        }
        let changes_the_list = payload["hidden"].as_bool().unwrap_or(false)
            || payload["name"].as_str().is_some_and(|name| !name.trim().is_empty())
            || payload["icon"].as_str().is_some_and(|icon| !icon.trim().is_empty())
            || ["unread", "colour", "order"].iter().any(|key| payload.get(*key).is_some_and(|value| !value.is_null()));
        if changes_the_list && !self.has("ui.modify") {
            return Err("hiding, renaming, a picture, the unread dot, a colour or an order changes Yapfast's own list, which needs `ui.modify`".into());
        }
        let key = format!("{place}:{id}");
        let empty = badges.is_empty() && tooltip.is_empty() && !changes_the_list;
        if empty {
            self.places.remove(&key);
        } else {
            self.places.insert(key, payload.clone());
        }
        Ok(())
    }

    /// Its mark on one place, as `ui.mark_place` last gave it (`id` empty for the home).
    pub fn place(&self, place: &str, id: &str) -> Option<&Value> {
        self.places.get(&format!("{place}:{id}"))
    }

    fn answer_for(&mut self, call: u64, method: &str, payload: &Value) -> Value {
        if let Some(needed) = Self::needs(method)
            && !self.has(needed)
            && !(needed == "network" && self.has("net.any"))
            && !(needed == "network" && self.has("voice.soundboard") && soundboard_file(payload["url"].as_str().unwrap_or_default()))
        {
            let refusal = format!("`{method}` needs the `{needed}` capability");
            self.refusals.push(refusal.clone());
            return denied(&refusal);
        }
        // The parent refuses a copy over 1 MiB whole (yapfast-plugin-api
        // limits::MAX_CLIPBOARD_BYTES).
        if method == "clipboard.write" && payload["text"].as_str().map_or(0, str::len) > 1 << 20 {
            let refusal = "`clipboard.write` takes at most 1048576 bytes of text".to_owned();
            self.refusals.push(refusal.clone());
            return json!({ "error": { "message": refusal } });
        }
        if let Some(answer) = self.answers.get_mut(method) {
            return answer(payload);
        }
        if let Some(answer) = self.answer_host_apis(call, method, payload) {
            return answer;
        }
        let key = payload["key"].as_str().unwrap_or_default().to_owned();
        match method {
            "storage.get" => ok(self.storage.get(&key).cloned().unwrap_or(Value::Null)),
            "storage.set" => {
                self.storage.insert(key, payload["value"].clone());
                ok(json!(true))
            }
            "storage.delete" => {
                self.storage.remove(&key);
                ok(json!(true))
            }
            "storage.list" => {
                let prefix = payload["prefix"].as_str().unwrap_or_default();
                ok(json!(self.storage.keys().filter(|k| k.starts_with(prefix)).collect::<Vec<_>>()))
            }
            "storage.clear" => {
                self.storage.clear();
                ok(json!(true))
            }
            "uploads.read" => {
                let id = payload["upload"].as_u64().unwrap_or_default();
                let replacement = payload["replacement"].as_bool().unwrap_or(false);
                let Some(file) = self.uploads.get(&id) else { return json!({ "error": { "message": format!("no file is held as upload {id}") } }) };
                let all = if replacement { &file.written } else { &file.bytes };
                let offset = payload["offset"].as_u64().unwrap_or(0) as usize;
                let length = payload["length"].as_u64().unwrap_or(524_288).min(524_288) as usize;
                if offset > all.len() {
                    return json!({ "error": { "message": format!("the file is {} bytes, not {offset}", all.len()) } });
                }
                let end = (offset + length).min(all.len());
                ok(json!({ "data_base64": base64(&all[offset..end]), "offset": offset, "bytes": all.len(), "eof": end >= all.len() }))
            }
            "uploads.write" => {
                let id = payload["upload"].as_u64().unwrap_or_default();
                let offset = payload["offset"].as_u64().unwrap_or(0) as usize;
                let data = unbase64(payload["data_base64"].as_str().unwrap_or_default());
                match self.uploads.get_mut(&id) {
                    None => json!({ "error": { "message": format!("no file is held as upload {id}") } }),
                    Some(file) if !file.held => json!({ "error": { "message": "only a plugin that answered `hold` writes a file in its place".to_owned() } }),
                    Some(file) if offset != file.written.len() => {
                        json!({ "error": { "message": format!("the next piece starts at {}, where the last ended, not {offset}", file.written.len()) } })
                    }
                    Some(file) => {
                        file.written.extend_from_slice(&data);
                        ok(json!({ "written": file.written.len() }))
                    }
                }
            }
            "uploads.finish" => {
                let id = payload["upload"].as_u64().unwrap_or_default();
                match self.uploads.get_mut(&id) {
                    None => json!({ "error": { "message": format!("no file is held as upload {id}") } }),
                    Some(file) if !file.held => json!({ "error": { "message": "a file is finished by the plugin that answered `hold`".to_owned() } }),
                    Some(file) if payload["send"] == "replacement" && file.written.is_empty() => {
                        json!({ "error": { "message": "nothing was written for this upload, so nothing can replace it".to_owned() } })
                    }
                    Some(file) => {
                        file.finished = Some(payload.clone());
                        file.held = false;
                        ok(json!(true))
                    }
                }
            }
            "settings.get" => ok(self.settings.get(&key).cloned().unwrap_or(Value::Null)),
            "settings.on_change" => {
                self.watch = Some(call);
                pending(&call.to_string())
            }
            "ui.set_slot" | "ui.open_dialog" if let Err(why) = tree_fits(&payload["tree"]) => {
                let refusal = format!("`{method}`: the tree isn't one Yapfast reads: {why}");
                self.refusals.push(refusal.clone());
                ok(json!({ "drawn": false, "reason": refusal }))
            }
            "ui.set_slot" | "ui.open_dialog" if !ids_fit(&payload["tree"]) => {
                let refusal = format!("`{method}`: an interactive cell's id isn't plain (letters, digits, -, _, . and :, up to 64)");
                self.refusals.push(refusal.clone());
                ok(json!({ "drawn": false, "reason": refusal }))
            }
            "ui.set_slot" | "ui.clear_slot" if payload.get("person").is_some_and(|person| !person.is_null())
                && !matches!(payload["slot"].as_str(), Some("profile.badges" | "profile.section")) =>
            {
                // Only the profile slots keep a drawing per person; anywhere
                // else the app ignores `person` and the drawing goes to all.
                let refusal = format!("`{method}`: `person` is for profile.badges and profile.section, not `{}`", payload["slot"]);
                self.refusals.push(refusal.clone());
                ok(json!({ "drawn": false, "reason": refusal }))
            }
            "ui.set_slot" if let Some(person) = payload["person"].as_str() => {
                let slot = payload["slot"].as_str().unwrap_or_default().to_owned();
                let drawings = self.person_slots.entry(slot).or_default();
                // Each plugin keeps the last 32 people's drawings in a slot.
                drawings.remove(person);
                drawings.insert(person.to_owned(), payload["tree"].clone());
                while drawings.len() > 32 {
                    let first = drawings.keys().next().cloned().unwrap_or_default();
                    drawings.remove(&first);
                }
                ok(json!({ "drawn": true }))
            }
            "ui.set_slot" => {
                let slot = payload["slot"].as_str().unwrap_or_default().to_owned();
                self.slots.insert(slot, payload["tree"].clone());
                ok(json!({ "drawn": true }))
            }
            // Round 21: the tab strip and the column by the rail are kept as the
            // slots `tabs` and `rail.column`, their payloads as given.
            "ui.set_tabs" => {
                self.slots.insert("tabs".into(), payload.clone());
                ok(json!(true))
            }
            "ui.clear_tabs" => {
                self.slots.remove("tabs");
                ok(json!(true))
            }
            "ui.set_column" => {
                self.slots.insert("rail.column".into(), payload.clone());
                ok(json!(true))
            }
            "ui.clear_column" => {
                self.slots.remove("rail.column");
                ok(json!(true))
            }
            "ui.open_dialog" => {
                self.slots.insert("dialog".into(), payload["tree"].clone());
                ok(json!({ "drawn": true }))
            }
            "ui.clear_slot" if let Some(person) = payload["person"].as_str() => {
                if let Some(drawings) = self.person_slots.get_mut(payload["slot"].as_str().unwrap_or_default()) {
                    drawings.remove(person);
                }
                ok(json!({ "drawn": true }))
            }
            "ui.clear_slot" => {
                let slot = payload["slot"].as_str().unwrap_or_default();
                self.slots.remove(slot);
                self.person_slots.remove(slot);
                ok(json!({ "drawn": true }))
            }
            "ui.mark_place" => match self.mark_place(payload) {
                Ok(()) => ok(json!(true)),
                Err(why) => self.refused_with(method, why),
            },
            "ui.clear_places" => {
                let place = payload["place"].as_str().map(str::to_owned);
                let id = payload["id"].as_str().map(str::to_owned);
                self.places.retain(|key, _| {
                    let (at, of) = key.split_once(':').unwrap_or((key, ""));
                    !(place.as_deref().is_none_or(|place| place == at) && id.as_deref().is_none_or(|id| id == of))
                });
                ok(json!(true))
            }
            "ui.picker_options" | "ui.media_options" | "ui.time_options" => match options_fit(method, payload) {
                Ok(kept) => {
                    let slot = match method {
                        "ui.picker_options" => &mut self.picker_options,
                        "ui.media_options" => &mut self.media_options,
                        _ => &mut self.time_options,
                    };
                    *slot = kept;
                    ok(json!(true))
                }
                Err(why) => self.refused_with(method, why),
            },
            "ui.set_suggestions" => match suggestions_fit(payload) {
                Ok(items) => {
                    self.suggestions = items;
                    ok(json!(true))
                }
                Err(why) => self.refused_with(method, why),
            },
            "discord.unfurl" if let Err(why) = unfurl_fits(payload) => self.refused_with(method, why),
            "voice.set_person_volume" if payload["percent"].as_u64().is_none_or(|percent| percent > 400) => {
                self.refused_with(method, "a person's volume is 0 to 400 percent, as Yapfast's slider goes".into())
            }
            "voice.person_volume" => ok(json!({ "percent": 100, "muted": false })),
            // Discord answers these later, as the bridge does: the test finishes
            // them (`finish`) or answers them up front (`Builder::answer` and the
            // named helpers).
            "messages.suppress_embeds" | "discord.unfurl" | "messages.pin" | "discord.reaction_users"
            | "rooms.overwrites" | "rooms.hidden" | "relationships.add" | "relationships.remove"
            | "friends.invites" | "friends.invite_create" | "friends.invites_revoke" | "channels.create"
            | "channels.delete" | "invites.create" | "invites.get" | "servers.set_invites_disabled" => pending(&call.to_string()),
            "ui.toast" if let Err(why) = toast_fits(payload) => self.refused_with(method, why),
            "ui.toast" => {
                self.toasts.push(payload["text"].as_str().unwrap_or_default().to_owned());
                self.toast_cards.push(payload.clone());
                ok(json!({ "drawn": true }))
            }
            "ui.notice" if payload.as_object().is_some_and(|fields| fields.keys().any(|key| !["text", "icon"].contains(&key.as_str()))) => {
                self.refused_with(
                    method,
                    "a notice takes only text and icon; room, id, title, from, avatar, person, message, timeout_ms, sticky and key are a toast's (ui.toast)".into(),
                )
            }
            "ui.notice" => {
                self.notices.push(payload["text"].as_str().unwrap_or_default().to_owned());
                ok(json!({ "drawn": true }))
            }
            // A request waits for the test to answer it, as one waits for the network.
            "http.fetch" | "files.save" | "files.open" | "activity.set" | "activity.clear" | "profile.set" | "messages.attach"
            | "messages.search" | "drafts.list" | "account.sessions" | "oauth.login" | "oauth.token"
            | "microphone.start" | "messages.voice" | "relationships.affinities" => pending(&call.to_string()),
            "app.now" => ok(json!(self.clock_ms)),
            "app.version" => ok(json!({ "version": "0.0.0-ports", "major": 0, "minor": 0, "patch": 0 })),
            "app.locale" => ok(json!({ "locale": "en-GB", "utc_offset_minutes": local_offset_minutes() })),
            "composer.get_draft" => ok(json!("")),
            _ => ok(json!(true)),
        }
    }

    /// The calls of one method, in order.
    pub fn called_with(&self, method: &str) -> Vec<Value> {
        self.calls
            .iter()
            .filter(|call| call.method == method)
            .map(|call| call.payload.clone())
            .collect()
    }

    /// The last call of one method, which must have been made.
    pub fn last(&self, method: &str) -> Value {
        self.called_with(method)
            .pop()
            .unwrap_or_else(|| panic!("no `{method}` call; the calls were {:?}", self.methods()))
    }

    pub fn methods(&self) -> Vec<String> {
        self.calls.iter().map(|call| call.method.clone()).collect()
    }

    /// Forgets the calls so far, so the next step's are easy to read.
    pub fn clear(&mut self) {
        self.calls.clear();
    }

    /// The calls of `method` still waiting for an answer.
    pub fn waiting(&self, method: &str) -> Vec<Value> {
        self.waiting
            .iter()
            .filter(|waiting| waiting.method == method)
            .map(|waiting| waiting.payload.clone())
            .collect()
    }

    /// Finishes the oldest waiting call of `method` with `answer`, and lets the
    /// plugin handle it.
    pub fn finish(&mut self, method: &str, answer: Value) -> Value {
        let at = self
            .waiting
            .iter()
            .position(|waiting| waiting.method == method)
            .unwrap_or_else(|| panic!("no `{method}` call is waiting; the calls were {:?}", self.methods()));
        let waiting = self.waiting.remove(at);
        self.deliver(waiting.call, answer);
        waiting.payload
    }

    fn deliver(&mut self, call: u64, answer: Value) {
        let reply = json!({ "t": "return", "plugin": self.id, "call": call, "answer": answer });
        self.next += 1;
        let id = self.next;
        self.write(REPLY, id, &reply);
        // The helper hands the answer to the guest in a batch of its own.
        self.settle();
    }

    /// The timer tagged `tag` going off.
    pub fn tick(&mut self, tag: &str) {
        let id = self.id.clone();
        self.request(json!({ "t": "kick", "plugin": id, "timer": tag }));
        self.settle();
    }

    /// Changes settings the way the page does: stored, and told to a plugin
    /// that watches.
    /// Hands the helper the plugin's settings and storage, as the app does
    /// before a module and on every change of a setting (a `Kept` frame), so
    /// the helper answers reads of them itself. `PORTS_OLD_HELPER=1` leaves it
    /// out for a helper built before that frame (plugins-next3 cf0200514).
    fn send_kept(&mut self) {
        if std::env::var_os("PORTS_OLD_HELPER").is_some() {
            return;
        }
        let storage = self.has("storage").then(|| Value::Object(self.storage.clone()));
        let id = self.id.clone();
        let mut kept = json!({ "t": "kept", "plugin": id, "settings": self.settings.clone() });
        if let Some(storage) = storage {
            kept["storage"] = storage;
        }
        self.request(kept);
    }

    pub fn change(&mut self, changed: Value) {
        let changed = changed.as_object().cloned().unwrap_or_default();
        self.settings.extend(changed.clone());
        self.send_kept();
        if let Some(call) = self.watch {
            self.deliver(call, ok(json!({ "changed": changed })));
        }
    }

    /// One event.
    pub fn event(&mut self, kind: &str, room: Option<&str>, author: Option<&str>, own: bool, payload: Value) {
        if self.running {
            self.clock_ms += 1_250;
        }
        self.events(vec![json!({
            "kind": kind, "network": "discord", "at": self.clock_ms,
            "room": room, "author": author, "own": own, "payload": payload,
        })]);
    }

    /// A profile opened, as the card does: whose, and in which server (none
    /// for a DM's). The plugin must hold `people.read` and name the event.
    pub fn profile_open(&mut self, person: &str, server: Option<&str>) {
        self.profile_opened(person, server, false);
    }

    /// The full profile opened (a card is `profile_open`).
    pub fn profile_open_full(&mut self, person: &str, server: Option<&str>) {
        self.profile_opened(person, server, true);
    }

    fn profile_opened(&mut self, person: &str, server: Option<&str>, large: bool) {
        assert!(self.has("people.read"), "`profile_open` is only sent to a plugin with `people.read`");
        let named = self.manifest["activation"]["on"].as_array().is_some_and(|on| on.iter().any(|one| one == "event:profile_open"));
        assert!(named, "the manifest doesn't name `event:profile_open`, so no profile would wake it");
        let room = server.map(|server| format!("discord:{server}:1"));
        self.event("profile_open", room.as_deref(), None, false, json!({
            "person": person, "server": server, "large": large, "beside_dm": false }));
    }

    /// What it drew in a profile slot for `person`, if anything.
    pub fn person_slot(&self, slot: &str, person: &str) -> Option<&Value> {
        self.person_slots.get(slot).and_then(|drawings| drawings.get(person))
    }

    /// A batch of events, answered with `event_done`.
    pub fn events(&mut self, events: Vec<Value>) {
        let id = self.id.clone();
        self.request(json!({ "t": "event", "plugin": id, "events": events }));
        self.until("event_done", |message| message["t"] == "event_done");
        self.settle();
    }

    /// One hook with this plugin as the chain; the outcome.
    pub fn hook(&mut self, hook: &str, subject: Value) -> Value {
        let id = self.id.clone();
        self.request(json!({ "t": "hook", "chain": [id], "request": { "hook": hook, "subject": subject } }));
        let done = self.until("hook_done", |message| message["t"] == "hook_done");
        // What the hook posted (an edit, a delete) comes on the helper's other
        // writer and may land after `hook_done`: read it before the test looks.
        self.settle();
        assert!(
            done["failures"].as_array().is_none_or(Vec::is_empty),
            "the hook failed: {}",
            done["failures"]
        );
        done["outcome"].clone()
    }

    /// A draft about to be sent; the outcome.
    pub fn send(&mut self, room: &str, body: &str) -> Value {
        self.hook(
            "message_pre_send",
            json!({ "draft": { "room": room, "body": body, "attachments": [] } }),
        )
    }

    /// A reply about to be sent, `ping` as the reply bar's switch has it; the outcome.
    pub fn send_reply(&mut self, room: &str, body: &str, reply_to: &str, ping: bool) -> Value {
        self.hook(
            "message_pre_send",
            json!({ "draft": { "room": room, "body": body, "attachments": [], "reply_to": reply_to, "reply_ping": ping } }),
        )
    }

    /// A notification about to show (`notification_pre_show`); the outcome.
    /// `subject` is the notification's fields over the defaults here (a
    /// message in a server, not a mention, Do Not Disturb off, shown).
    pub fn notification(&mut self, subject: Value) -> Value {
        assert!(self.has("notifications.intercept"), "`notification_pre_show` only asks plugins with `notifications.intercept`");
        let mut notification = json!({
            "room": "discord:1:2", "message": "d:3", "author": "4", "author_name": "Ann",
            "title": "Ann in #general (Server)", "body": "hi", "mention": false, "direct": false,
            "dnd": false, "show": true });
        for (key, value) in subject.as_object().cloned().unwrap_or_default() {
            notification[key] = value;
        }
        self.hook("notification_pre_show", json!({ "notification": notification }))
    }

    /// The account's activities about to be published (`activity_pre_publish`,
    /// Discord's activity objects); the outcome.
    pub fn activity_pre_publish(&mut self, activities: Value) -> Value {
        assert!(self.has("presence.write"), "`activity_pre_publish` only asks plugins with `presence.write`");
        self.hook("activity_pre_publish", json!({ "activity": activities }))
    }

    fn assert_may_see(&self, kind: &str, capability: &str) {
        assert!(self.has(capability), "`{kind}` is only sent to a plugin with `{capability}` (permissions.rs event_capability)");
    }

    /// A click on a message's row (`message_click`): `clicks` 1 or 2, the keys
    /// held as any of `ctrl`, `shift`, `alt`, `meta`.
    pub fn message_click(&mut self, room: &str, message: &str, clicks: u8, own: bool, keys: &[&str]) {
        self.assert_may_see("message_click", "messages.read");
        let held = |key: &str| keys.contains(&key);
        self.event("message_click", Some(room), None, own, json!({
            "message": message, "clicks": clicks, "own": own,
            "ctrl": held("ctrl"), "shift": held("shift"), "alt": held("alt"), "meta": held("meta") }));
    }

    /// An emoji, sticker or GIF picked (`expression_pick`): `kind` `emoji`,
    /// `sticker` or `gif`; `inserted` when it went into the composer.
    pub fn expression_pick(&mut self, room: &str, kind: &str, id: &str, name: &str, url: Option<&str>, inserted: bool) {
        self.assert_may_see("expression_pick", "drafts.read");
        let mut payload = json!({ "kind": kind, "id": id, "name": name, "inserted": inserted });
        if let Some(url) = url {
            payload["url"] = json!(url);
        }
        self.event("expression_pick", Some(room), None, true, payload);
    }

    /// A picture opened or a video, sound file or voice message started
    /// (`media_open`): `kind` `image`, `video`, `audio` or `voice`.
    pub fn media_open(&mut self, room: &str, kind: &str, message: &str, index: u32, url: &str) {
        self.assert_may_see("media_open", "media.read");
        self.event("media_open", Some(room), None, false, json!({
            "kind": kind, "message": message, "index": index, "url": url, "name": url.rsplit('/').next().unwrap_or_default() }));
    }

    /// Someone reacted (`added`) or took theirs back: `reaction_add` /
    /// `reaction_remove` with `{ message, key, emoji, person }`, `person` also
    /// the event's author.
    pub fn reaction(&mut self, room: &str, message: &str, emoji: &str, person: &str, added: bool) {
        self.assert_may_see("reaction_add", "messages.read");
        let kind = if added { "reaction_add" } else { "reaction_remove" };
        self.event(kind, Some(room), Some(person), false, json!({ "message": message, "key": emoji, "emoji": emoji, "person": person }));
    }

    /// A command the person typed; its outcome.
    pub fn command(&mut self, name: &str, options: Value) -> Value {
        self.command_in(name, options, "discord:1:2")
    }

    /// A command typed in `room`; its outcome.
    pub fn command_in(&mut self, name: &str, options: Value, room: &str) -> Value {
        let id = self.id.clone();
        self.request(json!({ "t": "command", "plugin": id, "command": { "name": name, "options": options, "room": room } }));
        let done = self.until("command_done", |message| message["t"] == "command_done");
        self.settle();
        done["outcome"].clone()
    }

    /// Something the person did with what the plugin drew.
    pub fn input(&mut self, input: Value) {
        let id = self.id.clone();
        self.request(json!({ "t": "input", "plugin": id, "input": input }));
        self.settle();
    }

    /// A click on a widget the plugin drew in `slot`.
    pub fn click(&mut self, slot: &str, widget: &str, subject: &str) {
        self.input(json!({ "kind": "widget", "slot": slot, "id": widget, "value": "", "subject": subject }));
    }

    /// A widget's value changed.
    pub fn set_widget(&mut self, slot: &str, widget: &str, value: &str, subject: &str) {
        self.input(json!({ "kind": "widget", "slot": slot, "id": widget, "value": value, "subject": subject }));
    }

    /// A menu row of the manifest chosen.
    pub fn menu(&mut self, action: &str, target: &str) {
        self.input(json!({ "kind": "menu", "action": action, "target": target }));
    }

    /// A menu row chosen as the real host sends it: the input names the open
    /// `room` and, for an emoji's menu, the `emoji` (`real::menu_emoji_input`).
    pub fn menu_with(&mut self, action: &str, target: &str, room: Option<&str>, emoji: Option<Value>) {
        let mut input = json!({ "kind": "menu", "action": action, "target": target });
        if let Some(room) = room {
            input["room"] = json!(room);
        }
        if let Some(emoji) = emoji {
            input["emoji"] = emoji;
        }
        self.input(input);
    }

    /// A row on screen; the decoration, or null for none.
    pub fn decorate(&mut self, room: &str, message: &str, author: &str, body: &str, own: bool) -> Value {
        self.decorate_row(room, message, author, body, own, false, &[])
    }

    /// A row on screen that's pinned, or carries stickers; the decoration, or
    /// null for none.
    #[allow(clippy::too_many_arguments)]
    pub fn decorate_row(&mut self, room: &str, message: &str, author: &str, body: &str, own: bool, pinned: bool, stickers: &[&str]) -> Value {
        self.decorate_request(json!({
            "room": room, "message": message, "author": author, "author_name": author, "body": body, "body_raw": body,
            "own": own, "pinned": pinned, "stickers": stickers }))
    }

    /// A row on screen as the host sends it (`real::decorate_request`): `author`
    /// the author's id, `author_name` their name, `body_raw` Discord's text.
    pub fn decorate_request(&mut self, request: Value) -> Value {
        let id = self.id.clone();
        let message = request["message"].as_str().unwrap_or_default().to_owned();
        let message = message.as_str();
        let body = request["body"].as_str().unwrap_or_default().to_owned();
        let body = body.as_str();
        self.request(json!({ "t": "decorate", "plugin": id, "request": request }));
        let done = self.until("decorated", |answer| answer["t"] == "decorated");
        // Calls the decoration posted (a redecorate, a read for next time) are
        // answered before the test looks.
        self.settle();
        let mut decoration = done.clone();
        if let Some(object) = decoration.as_object_mut() {
            object.remove("t");
            object.remove("plugin");
            object.remove("message");
        }
        if let Some(tree) = decoration.get("tree")
            && let Err(why) = tree_fits(tree)
        {
            self.refusals.push(format!("a decoration's tree isn't one Yapfast reads: {why}"));
        }
        if decoration.as_object().is_some_and(Map::is_empty) {
            self.decorations.remove(message);
            return Value::Null;
        }
        // The screenshot run lays the decoration on a row saying this body;
        // the test gets the answer alone.
        let mut kept = decoration.clone();
        if let Some(object) = kept.as_object_mut() {
            object.insert("body".to_owned(), json!(body));
        }
        self.decorations.insert(message.to_owned(), kept);
        decoration
    }

    /// How one (person, server) looks; the identity, or null.
    pub fn identity(&mut self, person: &str, server: Option<&str>, name: &str) -> Value {
        let id = self.id.clone();
        self.request(json!({ "t": "identity", "plugin": id, "request": {
            "person": person, "server": server, "name": name, "username": name, "own": false } }));
        let identity = self.until("identity", |answer| answer["t"] == "identity")["identity"].clone();
        self.settle();
        if !identity.is_null() {
            self.answers_kept.push(json!({ "identity": identity, "person": person }));
        }
        identity
    }

    /// A file on its way up, numbered `upload`; the outcome.
    pub fn upload(&mut self, room: &str, name: &str, bytes: u64, upload: u64) -> Value {
        self.hook(
            "attachment_pre_upload",
            json!({ "attachment": { "room": room, "name": name, "bytes": bytes, "upload": upload } }),
        )
    }


    /// A real file on its way up: the fake holds its bytes for `uploads.read`
    /// and `.write`, and asks the hook as Yapfast would. The hook's outcome;
    /// `self.uploads[&upload]` says what became of the file.
    pub fn upload_file(&mut self, room: &str, name: &str, content_type: &str, bytes: Vec<u8>, upload: u64) -> Value {
        let size = bytes.len();
        self.uploads.insert(upload, Upload { name: name.to_owned(), bytes, ..Upload::default() });
        let outcome = self.hook(
            "attachment_pre_upload",
            json!({ "attachment": { "room": room, "name": name, "bytes": size, "content_type": content_type, "upload": upload } }),
        );
        if outcome["changed"]["attachment"]["hold"] == true {
            if let Some(file) = self.uploads.get_mut(&upload) {
                file.held = true;
            }
        }
        outcome
    }

    /// One code block; its spans, or null.
    pub fn code_block(&mut self, language: Option<&str>, text: &str) -> Value {
        let id = self.id.clone();
        self.request(json!({ "t": "code_block", "plugin": id, "request": {
            "block": "b1", "language": language, "text": text } }));
        let spans = self.until("code_block", |answer| answer["t"] == "code_block")["spans"].clone();
        self.settle();
        if !spans.is_null() {
            self.answers_kept.push(json!({ "code": text, "language": language, "spans": spans }));
        }
        spans
    }

    /// One member list row; its badge, or null.
    pub fn member(&mut self, member: &str, name: &str, bot: bool, roles: &[&str]) -> Value {
        self.member_with(member, name, bot, roles, &[], false, "0")
    }

    /// A member list row with its roles' names, ownership and permissions.
    #[allow(clippy::too_many_arguments)]
    pub fn member_with(&mut self, member: &str, name: &str, bot: bool, roles: &[&str], role_names: &[&str], owner: bool, permissions: &str) -> Value {
        self.member_in("s1", member, name, bot, roles, role_names, owner, permissions)
    }

    /// The same, in `server` (a bare guild id).
    #[allow(clippy::too_many_arguments)]
    pub fn member_in(&mut self, server: &str, member: &str, name: &str, bot: bool, roles: &[&str], role_names: &[&str], owner: bool, permissions: &str) -> Value {
        let id = self.id.clone();
        self.request(json!({ "t": "decorate_member", "plugin": id, "request": {
            "server": server, "room": format!("discord:{server}:1"), "member": member, "name": name,
            "own": false, "bot": bot, "roles": roles, "role_names": role_names, "owner": owner,
            "permissions": permissions } }));
        let badge = self.until("member_decorated", |answer| answer["t"] == "member_decorated")["badge"].clone();
        self.settle();
        if !badge.is_null() {
            self.answers_kept.push(json!({ "badge": badge, "member": member, "name": name }));
        }
        badge
    }

    /// Writes what the plugin drew to `harness/out/<name>.json`, for the
    /// screenshot run, which draws those trees in Yapfast's window.
    pub fn keep_drawings(&self, name: &str) {
        let out = root().join("harness/out");
        std::fs::create_dir_all(&out).expect("harness/out");
        // The screenshot run has one profile card: a slot the plugin drew only
        // for people shows the last person's drawing.
        let mut slots = self.slots.clone();
        for (slot, drawings) in &self.person_slots {
            if let Some(tree) = drawings.values().next_back() {
                slots.entry(slot.clone()).or_insert_with(|| tree.clone());
            }
        }
        let drawn = json!({
            "plugin": self.id,
            "slots": slots,
            "person_slots": self.person_slots,
            "decorations": self.decorations,
            "answers": self.answers_kept,
            "toasts": self.toasts,
            "notices": self.notices,
        });
        std::fs::write(out.join(format!("{name}.json")), serde_json::to_vec_pretty(&drawn).unwrap())
            .expect("written");
    }

    /// No faults so far, and no error lines.
    pub fn assert_clean(&self) {
        assert!(self.refusals.is_empty(), "refused: {:?}", self.refusals);
        assert!(self.faults.is_empty(), "faults: {:?}; logs {:?}", self.faults, self.logs);
        let errors: Vec<_> = self.logs.iter().filter(|line| line.starts_with("error")).collect();
        assert!(errors.is_empty(), "error lines: {errors:?}");
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// This computer's offset from UTC now, in minutes east, as `date +%z` says.
/// `ui.picker_options`, `ui.media_options` and `ui.time_options` checked as
/// `session_more.rs` checks them: the options kept, `None` for `{}`.
fn options_fit(method: &str, payload: &Value) -> Result<Option<Value>, String> {
    let fields = payload.as_object().cloned().unwrap_or_default();
    let word = |key: &str, allowed: &[&str]| -> Result<(), String> {
        match fields.get(key) {
            None | Some(Value::Null) => Ok(()),
            Some(Value::String(value)) if allowed.contains(&value.as_str()) => Ok(()),
            Some(other) => Err(format!("`{key}` is {}, not {other}", allowed.join(" or "))),
        }
    };
    let within = |key: &str, low: f64, high: f64| -> Result<(), String> {
        match fields.get(key).and_then(Value::as_f64) {
            Some(value) if !(low..=high).contains(&value) => Err(format!("`{key}` is from {low} to {high}")),
            _ => Ok(()),
        }
    };
    match method {
        "ui.picker_options" => {
            word("gif_pick", &["send", "insert"])?;
            word("sticker_pick", &["send", "insert"])?;
            word("suggest", &["all", "unicode", "here"])?;
            word("gif_tab", &["trending", "favourites"])?;
            if fields.get("hide_servers").and_then(Value::as_array).is_some_and(|servers| servers.len() > 512) {
                return Err("`hide_servers` names at most 512 servers by their ids".into());
            }
        }
        "ui.media_options" => {
            within("zoom_speed", 0.1, 5.0)?;
            within("max_zoom", 1.0, 50.0)?;
            within("voice_speed", 0.5, 2.0)?;
        }
        _ => {
            for (key, value) in &fields {
                if value.as_str().is_some_and(|pattern| pattern.chars().count() > 64 || pattern.contains('\n')) {
                    return Err(format!("`{key}` is at most 64 characters on one line"));
                }
            }
        }
    }
    let kept: Map<String, Value> = fields
        .into_iter()
        .filter(|(_, value)| !value.is_null() && value.as_str().is_none_or(|words| !words.trim().is_empty()))
        .filter(|(_, value)| value.as_array().is_none_or(|list| !list.is_empty()))
        .collect();
    Ok((!kept.is_empty()).then_some(Value::Object(kept)))
}

/// `ui.set_suggestions` checked as `session_more.rs` `suggestions` does.
fn suggestions_fit(payload: &Value) -> Result<Vec<Value>, String> {
    let items = payload["items"].as_array().cloned().unwrap_or_default();
    if items.len() > 512 {
        return Err("a plugin offers at most 512 suggestions".into());
    }
    for item in &items {
        let name = item["name"].as_str().unwrap_or_default().trim().trim_matches(':');
        if name.chars().count() < 2 || name.chars().count() > 32 || !name.chars().all(|c| c.is_ascii_alphanumeric() || "_+-".contains(c)) {
            return Err(format!("`{name}` isn't a suggestion's name: 2 to 32 letters, digits, `_`, `-` or `+`"));
        }
        let insert = item["insert"].as_str().unwrap_or_default();
        if insert.is_empty() || insert.chars().count() > 2000 {
            return Err(format!("`{name}` writes 1 to 2000 characters"));
        }
        if item["detail"].as_str().unwrap_or_default().trim().chars().count() > 64 {
            return Err(format!("`{name}`'s detail is at most 64 characters"));
        }
    }
    Ok(items)
}

/// `discord.unfurl` checked as `more_calls.rs` checks it.
fn unfurl_fits(payload: &Value) -> Result<(), String> {
    let urls: Vec<&str> = payload["urls"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if urls.is_empty() || urls.len() > 10 {
        return Err("`discord.unfurl` takes 1 to 10 links".into());
    }
    match urls.iter().find(|url| !(url.starts_with("https://") || url.starts_with("http://")) || url.len() > 2048) {
        Some(url) => Err(format!("`{url}` isn't a web link")),
        None => Ok(()),
    }
}

pub fn local_offset_minutes() -> i64 {
    let output = Command::new("date").arg("+%z").output().ok();
    let text = output.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'-') => (-1, &text[1..]),
        Some(b'+') => (1, &text[1..]),
        _ => return 0,
    };
    let hours: i64 = digits.get(0..2).and_then(|h| h.parse().ok()).unwrap_or(0);
    let minutes: i64 = digits.get(2..4).and_then(|m| m.parse().ok()).unwrap_or(0);
    sign * (hours * 60 + minutes)
}

/// Whether every interactive cell, tab set and section has a plain id, as
/// Yapfast's tree check wants.
pub fn ids_fit(tree: &Value) -> bool {
    match tree {
        Value::Object(map) => {
            let interactive = matches!(map.get("kind").and_then(Value::as_str),
                Some("button" | "link" | "toggle" | "select" | "dropdown" | "input" | "textarea" | "number" | "color" | "slider" | "tabs" | "section"));
            if interactive {
                let id = map.get("id").and_then(Value::as_str).unwrap_or_default();
                let plain = !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'));
                if !plain {
                    return false;
                }
            }
            map.values().all(ids_fit)
        }
        Value::Array(items) => items.iter().all(ids_fit),
        _ => true,
    }
}

/// Whether a `ui.toast` payload is one host-next takes: only the fields of
/// `Line` (the host would ignore others; the harness refuses them so a typo
/// shows), each of its type, and words or a title/person to say.
pub fn toast_fits(payload: &Value) -> Result<(), String> {
    let Some(fields) = payload.as_object() else { return Err("a toast is an object".into()) };
    for (key, value) in fields {
        let ok = match key.as_str() {
            "text" | "title" | "from" | "avatar" | "person" | "icon" | "room" | "message" | "id" | "key" => value.is_string(),
            "timeout_ms" => value.is_u64(),
            "sticky" => value.is_boolean(),
            other => return Err(format!("a toast has no field `{other}`")),
        };
        if !ok {
            return Err(format!("the toast's `{key}` is the wrong type"));
        }
    }
    let said = |key: &str| fields.get(key).and_then(Value::as_str).is_some_and(|words| !words.trim().is_empty());
    if !said("text") && !said("title") && !said("person") {
        return Err("the toast says nothing: give it text or a title".into());
    }
    Ok(())
}

/// How many rows and cells a tree has, as Yapfast counts them against a slot's
/// limit (`Tree::checked_within`: 64 for the small slots such as the account
/// panel, 256 for pages): a row, a cell, a list's item, a table's cell and the
/// contents of containers each count one.
pub fn tree_nodes(tree: &Value) -> usize {
    fn rows(value: &Value) -> usize {
        value.as_array().map_or(0, |rows| {
            rows.iter().map(|row| 1 + row["cells"].as_array().map_or(0, |cells| cells.iter().map(cell).sum())).sum()
        })
    }
    fn cell(value: &Value) -> usize {
        let len = |key: &str| value[key].as_array().map_or(0, Vec::len);
        let tabs: usize = value["tabs"].as_array().map_or(0, |tabs| tabs.iter().map(|pane| 1 + rows(&pane["rows"])).sum());
        let table: usize = value["table"].as_array().map_or(0, |table| table.iter().map(|row| row.as_array().map_or(0, Vec::len)).sum());
        let inner: usize = value["cells"].as_array().map_or(0, |cells| cells.iter().map(cell).sum());
        1 + rows(&value["rows"]) + inner + tabs + len("items") + len("header") + table
    }
    rows(tree.get("rows").unwrap_or(tree))
}

/// Whether a widget tree reads as Yapfast's `Tree` does
/// (`yapfast-plugins/src/ui.rs`): every object only the fields it knows
/// (`deny_unknown_fields`), each of its type, kinds and tones it has. A bare
/// row list is a tree too.
pub fn tree_fits(tree: &Value) -> Result<(), String> {
    const KINDS: &[&str] = &[
        "text", "heading", "muted", "code", "badge", "icon", "image", "button", "link", "toggle", "select", "input",
        "slider", "progress", "divider", "spacer", "dropdown", "number", "textarea", "color", "spinner", "list",
        "table", "tabs", "section", "grid", "tile", "settings_form", "segmented", "setting", "item", "empty",
        "caption", "title", "swatch",
    ];
    const VARIANTS: &[&str] = &["primary", "secondary", "danger", "ghost", "link", "success"];
    const TONES: &[&str] = &["normal", "muted", "accent", "success", "warning", "danger", "link"];
    fn keys(map: &Map<String, Value>, known: &[&str], what: &str) -> Result<(), String> {
        match map.keys().find(|key| !known.contains(&key.as_str())) {
            Some(key) => Err(format!("{what} has a field `{key}` it doesn't know")),
            None => Ok(()),
        }
    }
    fn strings(value: &Value, what: &str) -> Result<(), String> {
        match value.as_array() {
            Some(items) if items.iter().all(Value::is_string) => Ok(()),
            _ => Err(format!("`{what}` is a list of strings")),
        }
    }
    fn rows(value: &Value, at: &str) -> Result<(), String> {
        let rows = value.as_array().ok_or(format!("{at}: `rows` is a list"))?;
        for (n, row) in rows.iter().enumerate() {
            let at = format!("{at} row {n}");
            let map = row.as_object().ok_or(format!("{at} is an object"))?;
            keys(map, &["framed", "indent", "center", "colour", "cells"], &at)?;
            if let Some(colour) = map.get("colour") && !colour.is_string() {
                return Err(format!("{at}: `colour` is a `#rrggbb` string"));
            }
            if let Some(framed) = map.get("framed") && !framed.is_boolean() {
                return Err(format!("{at}: `framed` is true or false"));
            }
            if let Some(indent) = map.get("indent") && indent.as_u64().is_none_or(|n| n > 255) {
                return Err(format!("{at}: `indent` is a small whole number"));
            }
            if let Some(cells_of) = map.get("cells") {
                cells(cells_of, &at)?;
            }
        }
        Ok(())
    }
    fn cells(value: &Value, at: &str) -> Result<(), String> {
        let list = value.as_array().ok_or(format!("{at}: `cells` is a list"))?;
        for (n, cell) in list.iter().enumerate() {
            let at = format!("{at} cell {n}");
            let map = cell.as_object().ok_or(format!("{at} is an object"))?;
            keys(map, &[
                "kind", "id", "text", "tone", "value", "checked", "enabled", "src", "options", "min", "max", "step",
                "tooltip", "icon", "rows", "cells", "columns", "tabs", "items", "ordered", "header", "table",
                "collapsed", "crop", "pixelated", "width", "height", "selected", "hover_src", "hover_crop",
                "description", "end", "variant", "small", "icons", "round", "fill", "colour",
            ], &at)?;
            for (key, field) in map {
                let fine = match key.as_str() {
                    "kind" => field.as_str().is_some_and(|kind| KINDS.contains(&kind)),
                    "tone" => field.as_str().is_some_and(|tone| TONES.contains(&tone)),
                    "id" | "text" | "value" | "src" | "tooltip" | "icon" | "hover_src" | "description" | "colour" => field.is_string(),
                    "checked" | "enabled" | "ordered" | "collapsed" | "pixelated" | "selected" | "end" | "small" | "round" | "fill" => {
                        field.is_boolean()
                    }
                    "variant" => field.as_str().is_some_and(|variant| VARIANTS.contains(&variant)),
                    "min" | "max" | "step" => field.is_number(),
                    "width" | "height" => field.is_number() || field.is_null(),
                    "columns" => field.as_u64().is_some_and(|n| n <= 255),
                    "options" | "items" | "header" | "icons" => {
                        strings(field, key).map_err(|why| format!("{at}: {why}"))?;
                        true
                    }
                    "table" => field.as_array().is_some_and(|rows| rows.iter().all(|row| strings(row, key).is_ok())),
                    "crop" | "hover_crop" => field.is_null()
                        || field.as_array().is_some_and(|four| four.len() == 4 && four.iter().all(|n| n.as_u64().is_some_and(|n| n <= u64::from(u32::MAX)))),
                    "rows" => {
                        rows(field, &at)?;
                        true
                    }
                    "cells" => {
                        cells(field, &at)?;
                        true
                    }
                    "tabs" => {
                        let panes = field.as_array().ok_or(format!("{at}: `tabs` is a list"))?;
                        for pane in panes {
                            let pane = pane.as_object().ok_or(format!("{at}: a tab is an object"))?;
                            keys(pane, &["label", "rows"], &format!("{at} tab"))?;
                            if !pane.get("label").is_some_and(Value::is_string) {
                                return Err(format!("{at}: a tab has a `label`"));
                            }
                            if let Some(rows_of) = pane.get("rows") {
                                rows(rows_of, &format!("{at} tab"))?;
                            }
                        }
                        true
                    }
                    _ => true,
                };
                if !fine {
                    return Err(format!("{at}: `{key}` is {field}, which isn't what Yapfast reads there"));
                }
            }
        }
        Ok(())
    }
    match tree {
        Value::Array(_) => rows(tree, "the tree"),
        Value::Object(map) => {
            keys(map, &["rows"], "the tree")?;
            map.get("rows").map_or(Ok(()), |value| rows(value, "the tree"))
        }
        _ => Err("a tree is an object of rows".to_owned()),
    }
}

/// Base64 with padding, the wire's.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// What [`base64`] makes, back to bytes.
pub fn unbase64(text: &str) -> Vec<u8> {
    let value = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a') as u32 + 26),
            b'0'..=b'9' => Some((c - b'0') as u32 + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::new();
    let mut bits = 0u32;
    let mut count = 0;
    for c in text.bytes() {
        if let Some(v) = value(c) {
            bits = (bits << 6) | v;
            count += 1;
            if count == 4 {
                out.extend_from_slice(&[(bits >> 16) as u8, (bits >> 8) as u8, bits as u8]);
                bits = 0;
                count = 0;
            }
        }
    }
    match count {
        2 => out.push((bits >> 4) as u8),
        3 => out.extend_from_slice(&[(bits >> 10) as u8, (bits >> 2) as u8]),
        _ => {}
    }
    out
}

/// The text of every cell in a tree, joined, for a test to search.
pub fn words(tree: &Value) -> String {
    let mut out = String::new();
    fn walk(value: &Value, out: &mut String) {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    if matches!(key.as_str(), "text" | "value" | "items" | "table" | "header" | "label") {
                        collect(value, out);
                    } else {
                        walk(value, out);
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, out)),
            _ => {}
        }
    }
    fn collect(value: &Value, out: &mut String) {
        match value {
            Value::String(text) => {
                out.push_str(text);
                out.push('\n');
            }
            Value::Array(items) => items.iter().for_each(|item| collect(item, out)),
            other => walk(other, out),
        }
    }
    walk(tree, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_checked_and_kept_as_the_bridge_does() {
        assert_eq!(options_fit("ui.picker_options", &json!({})).unwrap(), None);
        assert_eq!(
            options_fit("ui.picker_options", &json!({ "gif_pick": "insert", "hide_servers": [] })).unwrap(),
            Some(json!({ "gif_pick": "insert" }))
        );
        assert!(options_fit("ui.picker_options", &json!({ "suggest": "some" })).is_err());
        assert!(options_fit("ui.media_options", &json!({ "zoom_speed": 6.0 })).is_err());
        assert!(options_fit("ui.media_options", &json!({ "voice_speed": 1.5, "viewer_zoom": true })).unwrap().is_some());
        assert!(options_fit("ui.time_options", &json!({ "same_day": "HH:mm\nss" })).is_err());
        assert_eq!(options_fit("ui.time_options", &json!({ "same_day": " " })).unwrap(), None);
    }

    #[test]
    fn toast_cards_are_checked() {
        assert!(toast_fits(&json!({ "text": "hi" })).is_ok());
        assert!(toast_fits(&json!({ "text": "", "title": "Ann", "avatar": "https://a.test/a.png", "timeout_ms": 5000, "sticky": true, "key": "k" })).is_ok());
        assert!(toast_fits(&json!({ "text": " ", "person": "1" })).is_ok());
        assert!(toast_fits(&json!({ "text": " " })).is_err(), "says nothing");
        assert!(toast_fits(&json!({ "text": "x", "timeout_ms": "5" })).is_err());
        assert!(toast_fits(&json!({ "text": "x", "colour": "red" })).is_err());
    }

    #[test]
    fn suggestions_and_unfurls_are_checked() {
        assert!(suggestions_fit(&json!({ "items": [{ "name": "shrug", "insert": "x" }] })).is_ok());
        assert!(suggestions_fit(&json!({ "items": [{ "name": "a", "insert": "x" }] })).is_err());
        assert!(suggestions_fit(&json!({ "items": [{ "name": "has space", "insert": "x" }] })).is_err());
        assert!(suggestions_fit(&json!({ "items": [{ "name": "ok", "insert": "" }] })).is_err());
        assert!(unfurl_fits(&json!({ "urls": ["https://a.test"] })).is_ok());
        assert!(unfurl_fits(&json!({ "urls": [] })).is_err());
        assert!(unfurl_fits(&json!({ "urls": ["ftp://a"] })).is_err());
    }
}

/// A soundboard sound's file on Discord's CDN, the one Discord address
/// `voice.soundboard` reaches (`yapfast-plugins/src/network.rs`
/// `is_soundboard_sound`).
fn soundboard_file(url: &str) -> bool {
    url.strip_prefix("https://cdn.discordapp.com/soundboard-sounds/")
        .is_some_and(|id| (1..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit()))
}
