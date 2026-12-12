//! PetPet: /petpet makes the head-pat GIF from a picture and sends it.
//!
//! Ported from Vencord's petpet (GPL-3.0), which Equicord carries unchanged
//! but for a name. The frames of the hand are Vencord's petpet repository's
//! (see `frames/LICENSE-petpet-frames.txt`); the picture is squashed under
//! them by the same numbers (`pet::pose`). Yapfast has no canvas and no GIF
//! encoder for a plugin, so `pet` decodes, draws, picks 255 colours and writes
//! the GIF in the module, a step at a time so no call runs long.
//!
//! Where the picture comes from: a person's avatar (`people.get`, then
//! `media.get`), the account's own, a link (`http.fetch`, or `media.get` for
//! Discord's own hosts), a picture in a message (the menu row, `messages.get`),
//! or the last picture in the chat (`messages.history`).

pub mod pet;

use kit::{Host, ui};
use pet::{Maker, Options, Shape};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::base64;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The most one send carries: a frame holds 1 MiB, base64 makes it a third
/// bigger, and the call's own JSON takes some.
pub const MOST_BYTES: usize = 740 * 1024;
/// The least and most a GIF's side may be.
pub const LEAST_SIDE: usize = 16;
pub const MOST_SIDE: usize = 1024;
/// The largest file read from a link.
const MOST_FETCHED: usize = 8 << 20;
/// How soon the next step runs.
const STEP_MS: u64 = 5;

/// Where the picture is to come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The account's own avatar.
    Me,
    /// A person's avatar, by id.
    Person(String),
    /// A link.
    Url(String),
    /// A picture in a message, by the menu's subject (`d:<id>:<index>`).
    Attachment(String),
    /// The latest picture in the chat.
    Last,
}

/// Where a link's picture is read from: Discord's hosts only through
/// Yapfast's picture store (`media.get`), the rest by `http.fetch`.
pub fn discord_host(url: &str) -> bool {
    let rest = url.strip_prefix("https://").unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").split('@').next_back().unwrap_or("").split(':').next().unwrap_or("").to_ascii_lowercase();
    ["discord.com", "discordapp.com", "discordapp.net", "discord.gg", "discord.media"].iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

/// An attachment's menu subject, `d:<id>:<index>`, as the message and the index.
pub fn attachment_subject(subject: &str) -> Option<(String, usize)> {
    let (message, index) = subject.rsplit_once(':')?;
    let index = index.parse().ok()?;
    (!message.is_empty()).then(|| (message.to_owned(), index))
}

/// Whether a file of a message is a picture this plugin can read.
pub fn is_picture(file: &Value) -> bool {
    let kind = file["type"].as_str().or(file["content_type"].as_str()).unwrap_or("").to_ascii_lowercase();
    if kind.starts_with("image/") {
        return !kind.contains("svg");
    }
    let name = file["name"].as_str().unwrap_or("").to_ascii_lowercase();
    ["png", "jpg", "jpeg", "gif", "webp"].iter().any(|ext| name.ends_with(&format!(".{ext}")))
}

/// The newest picture among a page of messages, by their time. A message's
/// first picture wins.
pub fn last_picture(history: &Value) -> Option<String> {
    let mut best: Option<(u64, String)> = None;
    for (order, message) in history.as_array()?.iter().enumerate() {
        let at = message["at"].as_u64().unwrap_or(order as u64);
        let Some(media) = message["attachments"].as_array().and_then(|files| files.iter().find(|file| is_picture(file) && file["media"].is_string())).and_then(|file| file["media"].as_str()) else {
            continue;
        };
        if best.as_ref().is_none_or(|(when, _)| at >= *when) {
            best = Some((at, media.to_owned()));
        }
    }
    best.map(|(_, media)| media)
}

/// `#rrggbb` (or `#rgb`) as bytes.
pub fn hex(code: &str) -> Option<[u8; 3]> {
    let code = code.trim().trim_start_matches('#');
    let digits: Vec<u8> = code.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
    match digits.len() {
        3 => Some([digits[0] * 17, digits[1] * 17, digits[2] * 17]),
        6 | 8 => Some([digits[0] * 16 + digits[1], digits[2] * 16 + digits[3], digits[4] * 16 + digits[5]]),
        _ => None,
    }
}

/// The GIF's side after a send was too big: the picture's area scales with the
/// size over the limit, a little under to land inside it.
pub fn smaller_side(side: usize, bytes: usize) -> usize {
    let scaled = side as f64 * (MOST_BYTES as f64 / bytes as f64).sqrt() * 0.92;
    (scaled as usize / 2 * 2).clamp(LEAST_SIDE, side.saturating_sub(2).max(LEAST_SIDE))
}

/// Padded base64 decoded with a table: the SDK's own searches the alphabet for
/// every character, which is too slow for the megabytes a picture is, and a
/// call has a quarter of a second.
pub fn decode64(text: &str) -> Option<Vec<u8>> {
    const BAD: u8 = 255;
    let mut table = [BAD; 256];
    for (i, c) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().enumerate() {
        table[usize::from(*c)] = i as u8;
    }
    let bytes = text.as_bytes();
    if bytes.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    let last = bytes.len().saturating_sub(4);
    for (at, chunk) in bytes.chunks_exact(4).enumerate() {
        let padding = if at * 4 == last { chunk.iter().rev().take_while(|c| **c == b'=').count() } else { 0 };
        if padding > 2 {
            return None;
        }
        let mut packed = 0u32;
        for (index, byte) in chunk.iter().enumerate() {
            let sextet = if index >= 4 - padding { 0 } else { table[usize::from(*byte)] };
            if sextet == BAD {
                return None;
            }
            packed = (packed << 6) | u32::from(sextet);
        }
        out.push((packed >> 16) as u8);
        if padding < 2 {
            out.push((packed >> 8) as u8);
        }
        if padding < 1 {
            out.push(packed as u8);
        }
    }
    Some(out)
}

/// A file name that is a name and no path.
pub fn clean_name(name: &str) -> String {
    let cleaned: String = name.trim().chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '\0') && !c.is_control()).collect();
    let cleaned = cleaned.trim_start_matches('.').to_owned();
    let cleaned = if cleaned.is_empty() { "petpet.gif".to_owned() } else { cleaned };
    if cleaned.to_ascii_lowercase().ends_with(".gif") { cleaned } else { format!("{cleaned}.gif") }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Finding the picture's bytes.
    Finding,
    /// Waiting for the timer to decode them.
    Decode,
    /// Making the GIF a step at a time.
    Make,
    /// Handed over, waiting for the answer.
    Handing,
}

/// One /petpet being made.
struct Job {
    room: String,
    source: Source,
    side: usize,
    options: Options,
    /// What a send is called, what words go with it.
    name: String,
    words: String,
    spoiler: bool,
    save: bool,
    bytes: Vec<u8>,
    phase: Phase,
    /// A read of a big file by body id: (id, size).
    reading: Option<(u64, usize)>,
    /// What the GIF came to, ready to hand over.
    gif: Option<Vec<u8>>,
    /// The side it was asked at, when smaller than that was made.
    shrunk_from: Option<usize>,
    tries: u8,
}

#[derive(Default)]
struct Petpet {
    host: Host,
    job: Option<Job>,
    maker: Option<Maker>,
}

impl Petpet {
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    /// The command's or the settings' choice, as options for a GIF.
    fn options(&self, command: &Command) -> Result<(usize, Options), String> {
        let side = command.integer("resolution").unwrap_or_else(|| self.host.integer("resolution")).max(0) as usize;
        if side < LEAST_SIDE {
            return Err(format!("Resolution must be at least {LEAST_SIDE}."));
        }
        if side > MOST_SIDE {
            return Err(format!("Resolution is at most {MOST_SIDE}: a bigger GIF is more than Yapfast's memory for a plugin, and more than one send carries."));
        }
        let delay = command.integer("delay").unwrap_or_else(|| self.host.integer("delay"));
        // Frame delays under 20 ms don't play right in browsers and Discord.
        if delay < 20 {
            return Err("Delay must be at least 20.".to_owned());
        }
        let size = command.integer("size").unwrap_or_else(|| self.host.integer("size")).clamp(50, 100);
        let squish = command.integer("squish").unwrap_or_else(|| self.host.integer("squish")).clamp(0, 200);
        let shape = Shape::parse(command.string("shape").unwrap_or(&self.host.string("shape")));
        let background = (self.host.string("background") == "colour").then(|| hex(&self.host.string("background_colour")).unwrap_or([0x2b, 0x2d, 0x31]));
        let options = Options {
            resolution: side,
            delay_cs: ((delay + 5) / 10).clamp(2, u16::MAX as i64) as u16,
            size: size as f32 / 100.0,
            squish: squish as f32 / 100.0,
            shape,
            background,
            loops: self.host.integer("loops").clamp(0, 100) as u16,
            mirror: self.host.boolean("mirror"),
        };
        Ok((side, options))
    }

    fn begin(&mut self, room: String, source: Source, side: usize, options: Options) {
        let save = self.host.string("deliver") == "save";
        self.job = Some(Job {
            room,
            source: source.clone(),
            side,
            options,
            name: clean_name(&self.host.string("file_name")),
            words: self.host.string("message"),
            spoiler: self.host.boolean("spoiler"),
            save,
            bytes: Vec::new(),
            phase: Phase::Finding,
            reading: None,
            gif: None,
            shrunk_from: None,
            tries: 0,
        });
        self.maker = None;
        if self.host.boolean("progress") {
            ui::toast_icon("Making your petpet…", "sparkles");
        }
        match source {
            Source::Me => self.ask(method::ACCOUNT_ME, json!({}), "avatar"),
            Source::Person(person) => self.ask(method::PEOPLE_GET, json!({ "person": kit::text::person_id(&person) }), "avatar"),
            Source::Url(url) => self.find_link(&url),
            Source::Attachment(subject) => match attachment_subject(&subject) {
                Some((message, _)) => {
                    let room = self.job.as_ref().map(|job| job.room.clone()).unwrap_or_default();
                    self.ask(method::MESSAGES_GET, json!({ "room": room, "message": message }), "message");
                }
                None => self.fail("that isn't a picture in a message"),
            },
            Source::Last => {
                let room = self.job.as_ref().map(|job| job.room.clone()).unwrap_or_default();
                self.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 100 }), "history");
            }
        }
    }

    fn find_link(&mut self, url: &str) {
        let url = url.trim();
        if discord_host(url) {
            self.ask(method::MEDIA_GET, json!({ "url": url }), "media");
        } else if url.to_ascii_lowercase().starts_with("https://") {
            self.ask(method::HTTP_FETCH, &HttpRequest::get(url), "net");
        } else {
            self.fail("only https:// links work");
        }
    }

    fn fail(&mut self, why: &str) {
        self.job = None;
        self.maker = None;
        ui::toast_icon(&format!("Couldn't make the petpet: {why}"), "close");
    }

    fn got(&mut self, bytes: Vec<u8>) {
        let Some(job) = self.job.as_mut() else { return };
        job.bytes = bytes;
        job.phase = Phase::Decode;
        let _ = yapfast_pdk::timers::after(STEP_MS, "step");
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if self.job.is_none() && tag != "saved" {
            return;
        }
        let value = match answer {
            HostReturn::Ok(value) => value,
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => return self.refused(tag, &reason),
            HostReturn::Unsupported => return self.fail("this Yapfast can't do that yet"),
            HostReturn::Pending { .. } => return,
        };
        match tag {
            "avatar" => match value["avatar"].as_str().filter(|a| !a.is_empty()) {
                Some(avatar) => {
                    let avatar = avatar.to_owned();
                    self.ask(method::MEDIA_GET, json!({ "url": avatar }), "media");
                }
                None => {
                    let name = value["display_name"].as_str().or(value["name"].as_str()).unwrap_or("that person").to_owned();
                    self.fail(&format!("Yapfast has no avatar picture for {name}"));
                }
            },
            "message" => {
                let subject = match self.job.as_ref().map(|job| job.source.clone()) {
                    Some(Source::Attachment(subject)) => subject,
                    _ => return,
                };
                let (_, index) = attachment_subject(&subject).unwrap_or_default();
                let files = value["attachments"].as_array().cloned().unwrap_or_default();
                let file = files.get(index);
                match file.filter(|file| is_picture(file)).and_then(|file| file["media"].as_str()) {
                    Some(media) => {
                        let media = media.to_owned();
                        self.ask(method::MEDIA_GET, json!({ "url": media }), "media");
                    }
                    None => self.fail("that isn't a picture"),
                }
            }
            "history" => match last_picture(&value) {
                Some(media) => self.ask(method::MEDIA_GET, json!({ "url": media }), "media"),
                None => self.fail("there is no picture among the last 100 messages here"),
            },
            "media" => match value["bytes_base64"].as_str().and_then(decode64) {
                Some(bytes) => self.got(bytes),
                None => self.fail("Yapfast gave no bytes for that picture"),
            },
            "net" => {
                let status = value["status"].as_u64().unwrap_or(0);
                if !(200..300).contains(&status) {
                    return self.fail(&format!("the link answered {status}"));
                }
                if let Some(text) = value["body_base64"].as_str() {
                    match decode64(text) {
                        Some(bytes) => self.got(bytes),
                        None => self.fail("the link's answer wasn't readable"),
                    }
                } else if let Some(body) = value["body_id"].as_u64() {
                    let size = value["bytes"].as_u64().unwrap_or(0) as usize;
                    if size > MOST_FETCHED {
                        kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                        return self.fail(&format!("that file is {} MB, more than the {} MB this plugin reads", size >> 20, MOST_FETCHED >> 20));
                    }
                    if let Some(job) = self.job.as_mut() {
                        job.reading = Some((body, size));
                        job.bytes.clear();
                    }
                    // One piece a call: each is up to 256 KB to decode.
                    let _ = yapfast_pdk::timers::after(STEP_MS, "read");
                } else {
                    self.fail("the link sent nothing");
                }
            }
            "read" => {
                let Some(chunk) = value["data_base64"].as_str().and_then(decode64) else {
                    return self.fail("couldn't read the link's file");
                };
                let Some(job) = self.job.as_mut() else { return };
                job.bytes.extend_from_slice(&chunk);
                let (body, size) = job.reading.unwrap_or((0, 0));
                if value["eof"] == true || job.bytes.len() >= size || chunk.is_empty() {
                    job.reading = None;
                    let bytes = std::mem::take(&mut job.bytes);
                    kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                    self.got(bytes);
                } else {
                    let _ = yapfast_pdk::timers::after(STEP_MS, "read");
                }
            }
            "attached" => {
                let note = self.job.as_ref().and_then(|job| job.shrunk_from.map(|from| (from, job.options.resolution)));
                self.job = None;
                if let Some((from, now)) = note {
                    ui::toast_icon(&format!("Sent at {now} × {now} instead of {from} × {from}: a bigger GIF is more than one send carries."), "check");
                }
            }
            "saved" => {
                let note = self.job.as_ref().and_then(|job| job.shrunk_from.map(|from| (from, job.options.resolution)));
                self.job = None;
                if value["saved"] == true {
                    match note {
                        Some((from, now)) => ui::toast_icon(&format!("Saved at {now} × {now} instead of {from} × {from}: a bigger GIF is more than one save carries."), "check"),
                        None => ui::toast_icon("Saved the petpet", "check"),
                    }
                }
            }
            _ => {}
        }
    }

    /// A call was refused or failed.
    fn refused(&mut self, tag: &str, reason: &str) {
        match tag {
            "attached" | "saved" if reason.contains("gesture") || reason.contains("click") || reason.contains("background") => {
                // Sticky: the default six seconds are gone before anyone looks up from the chat,
                // and the GIF would be lost with the toast.
                let id = if tag == "saved" { "save" } else { "send" };
                kit::post(method::UI_TOAST, json!({ "text": format!("Your petpet is ready: click here to {id} it"), "id": id, "sticky": true }));
            }
            "media" => {
                let hint = match self.job.as_ref().map(|job| job.source.clone()) {
                    Some(Source::Person(_) | Source::Me) => " (an avatar has to have been on screen: open a conversation or a member list with them)",
                    _ => "",
                };
                self.fail(&format!("Yapfast doesn't hold that picture to hand over{hint}: {reason}"));
            }
            "net" => self.fail(&format!("couldn't fetch that link: {reason}")),
            "attached" => self.fail(&format!("couldn't send it: {reason}")),
            "saved" => self.fail(&format!("couldn't save it: {reason}")),
            _ => self.fail(reason),
        }
    }

    fn read_more(&mut self) {
        let Some((body, _)) = self.job.as_ref().and_then(|job| job.reading) else { return };
        let offset = self.job.as_ref().map(|job| job.bytes.len()).unwrap_or(0);
        self.ask(method::HTTP_READ, json!({ "body": body, "offset": offset, "length": 256 * 1024 }), "read");
    }

    /// One step of the work: decode, then each step of the GIF.
    fn step(&mut self) {
        let Some(job) = self.job.as_mut() else { return };
        match job.phase {
            Phase::Decode => {
                let bytes = std::mem::take(&mut job.bytes);
                match pet::decode(&bytes) {
                    Ok(picture) => {
                        drop(bytes);
                        self.maker = Some(Maker::new(picture, job.options.clone()));
                        job.phase = Phase::Make;
                        let _ = yapfast_pdk::timers::after(STEP_MS, "step");
                    }
                    Err(why) => self.fail(&why),
                }
            }
            Phase::Make => {
                let Some(maker) = self.maker.as_mut() else { return };
                match maker.step() {
                    Ok(None) => {
                        let _ = yapfast_pdk::timers::after(STEP_MS, "step");
                    }
                    Ok(Some(gif)) => self.made(gif),
                    Err(why) => self.fail(&why),
                }
            }
            _ => {}
        }
    }

    /// The GIF is made: too big for one send, it is made again smaller.
    fn made(&mut self, gif: Vec<u8>) {
        let Some(job) = self.job.as_mut() else { return };
        if gif.len() > MOST_BYTES {
            let side = smaller_side(job.options.resolution, gif.len());
            if job.tries >= 4 || side >= job.options.resolution {
                let size = gif.len() / 1024;
                return self.fail(&format!("the GIF came to {size} KB, more than one send carries (about {} KB)", MOST_BYTES / 1024));
            }
            job.tries += 1;
            job.shrunk_from.get_or_insert(job.side);
            job.options.resolution = side;
            if let Some(maker) = self.maker.take() {
                self.maker = Some(maker.restart(job.options.clone()));
                job.phase = Phase::Make;
                let _ = yapfast_pdk::timers::after(STEP_MS, "step");
            }
            return;
        }
        self.maker = None;
        job.phase = Phase::Handing;
        job.gif = Some(gif);
        self.hand_over();
    }

    fn hand_over(&mut self) {
        let Some(job) = self.job.as_ref() else { return };
        let Some(gif) = job.gif.as_ref() else { return };
        let encoded = base64::encode(gif);
        if job.save {
            let payload = json!({ "name": job.name, "bytes_base64": encoded });
            self.ask(method::FILES_SAVE, payload, "saved");
        } else {
            let mut file = json!({ "name": job.name, "bytes_base64": encoded });
            if job.spoiler {
                file["spoiler"] = json!(true);
            }
            let payload = json!({ "room": job.room, "body": job.words, "attachments": [file] });
            self.ask(method::MESSAGES_ATTACH, payload, "attached");
        }
    }

    /// A menu row's pick: `room` is the conversation open when it was chosen
    /// (the menu's input names it).
    fn start_menu(&mut self, source: Source, room: Option<&str>) {
        if self.job.is_some() {
            return ui::toast_icon("Still making the last petpet", "clock");
        }
        let Some(room) = room.filter(|room| !room.is_empty()).map(str::to_owned) else {
            return ui::toast_icon("Open the conversation first", "close");
        };
        let command = Command { name: "petpet".into(), options: Default::default(), room: Some(room.clone()) };
        match self.options(&command) {
            Ok((side, options)) => self.begin(room, source, side, options),
            Err(why) => ui::toast_icon(&why, "close"),
        }
    }
}

impl Plugin for Petpet {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(&tag, answer);
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        match tag {
            "step" => self.step(),
            "read" => self.read_more(),
            _ => {}
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        if command.name != "petpet" {
            return Ok(Reply::None);
        }
        if self.job.is_some() {
            return Ok(Reply::notice("Still making the last petpet."));
        }
        let (side, options) = match self.options(&command) {
            Ok(made) => made,
            Err(why) => return Ok(Reply::failed(why)),
        };
        let Some(room) = command.room.clone().filter(|room| !room.is_empty()) else {
            return Ok(Reply::failed("Open a conversation first."));
        };
        // The first of the options that names a picture, as Vencord's loop does.
        let source = if let Some(url) = command.string("url").map(str::trim).filter(|url| !url.is_empty()) {
            Source::Url(url.to_owned())
        } else if let Some(person) = command.string("user").filter(|person| !person.is_empty()) {
            Source::Person(person.to_owned())
        } else if command.boolean("last") == Some(true) {
            Source::Last
        } else {
            match self.host.string("no_picture").as_str() {
                "me" => Source::Me,
                "last" => Source::Last,
                _ => return Ok(Reply::failed("No Image specified! Give a user or a url, or turn on the last picture.")),
            }
        };
        self.begin(room, source, side, options);
        Ok(Reply::None)
    }

    fn input(&mut self, ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => match action.as_str() {
                "image" => self.start_menu(Source::Attachment(target), ctx.room()),
                "user" => self.start_menu(Source::Person(target), ctx.room()),
                _ => {}
            },
            Input::Clicked { id, .. } if id == "send" || id == "save" => self.hand_over(),
            _ => {}
        }
    }
}

yapfast_plugin!(Petpet);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discord_links_go_through_the_picture_store() {
        assert!(discord_host("https://cdn.discordapp.com/avatars/1/a.png?size=128"));
        assert!(discord_host("https://media.discordapp.net/attachments/1/2/c.png"));
        assert!(!discord_host("https://i.imgur.com/a.png"));
        assert!(!discord_host("https://notdiscordapp.com/a.png"));
        assert!(!discord_host("https://evil.example/?u=cdn.discordapp.com"));
    }

    #[test]
    fn menu_subjects_split_into_message_and_index() {
        assert_eq!(attachment_subject("d:123:2"), Some(("d:123".to_owned(), 2)));
        assert_eq!(attachment_subject("123"), None);
        assert_eq!(attachment_subject("d:123:x"), None);
    }

    #[test]
    fn the_last_picture_is_the_newest() {
        let history = json!([
            { "id": "1", "at": 10, "attachments": [{ "name": "a.png", "type": "image/png", "media": "m1" }] },
            { "id": "3", "at": 30, "attachments": [{ "name": "doc.pdf", "type": "application/pdf", "media": "m3" }] },
            { "id": "2", "at": 20, "attachments": [{ "name": "b.jpg", "media": "m2" }, { "name": "c.png", "media": "m2b" }] },
            { "id": "4", "at": 40, "attachments": [{ "name": "v.svg", "type": "image/svg+xml", "media": "m4" }] }
        ]);
        assert_eq!(last_picture(&history).as_deref(), Some("m2"));
        assert_eq!(last_picture(&json!([{ "at": 1 }])), None);
        assert_eq!(last_picture(&json!({})), None);
    }

    #[test]
    fn base64_reads_what_the_sdk_writes() {
        for len in 0..40usize {
            let data: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            assert_eq!(decode64(&base64::encode(&data)).as_deref(), Some(&data[..]), "{len}");
        }
        assert_eq!(decode64("YQ=="), Some(b"a".to_vec()));
        assert_eq!(decode64("YQ="), None);
        assert_eq!(decode64("Y!=="), None);
        assert_eq!(decode64("=AAA"), None);
        assert_eq!(decode64("YQ==YQ=="), None);
    }

    #[test]
    fn colours_names_and_sizes() {
        assert_eq!(hex("#2b2d31"), Some([0x2b, 0x2d, 0x31]));
        assert_eq!(hex("fff"), Some([255, 255, 255]));
        assert_eq!(hex("#12"), None);
        assert_eq!(hex("zzzzzz"), None);
        assert_eq!(clean_name("../my pet"), "my pet.gif");
        assert_eq!(clean_name("a/b\\c:d.gif"), "abcd.gif");
        assert_eq!(clean_name("  "), "petpet.gif");
        assert_eq!(clean_name(".hidden.GIF"), "hidden.GIF");
        // 4x the bytes at the same side wants about half the side.
        let side = smaller_side(512, MOST_BYTES * 4);
        assert!((220..=260).contains(&side) && side % 2 == 0, "{side}");
        assert_eq!(smaller_side(16, MOST_BYTES * 9), 16);
        assert!(smaller_side(300, MOST_BYTES + 1) < 300);
    }
}
