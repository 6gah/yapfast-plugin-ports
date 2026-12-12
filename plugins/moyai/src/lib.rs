//! Moyai: a boom for every 🗿.
//!
//! Re-implemented from the behaviour of Equicord's Moyai (GPL-3.0, Megu and
//! Nuckyz), which plays `Equibored/main/sounds/moyai/moyai.mp3`, or
//! `moyai.wav` for HD, fetched when it plays. So does this, from
//! `raw.githubusercontent.com` (where the `github.com/.../raw/main/` address
//! leads), and plays one boom per moyai in a message, up to 10, 300 ms apart.
//! The HD recording (776,686 bytes) is more than one answer carries, so
//! Yapfast keeps it and `audio.play` plays it from that kept body.
//! The original also plays it for a moyai voice effect, which Yapfast doesn't
//! tell plugins about.

use std::collections::{HashMap, HashSet};

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::{HttpRequest, HttpResponse};
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const URL: &str = "https://raw.githubusercontent.com/Equicord/Equibored/main/sounds/moyai/moyai.mp3";
const URL_HD: &str = "https://raw.githubusercontent.com/Equicord/Equibored/main/sounds/moyai/moyai.wav";

/// The gap between booms of one message, and the most of them.
const GAP_MS: u64 = 300;
const MOST_BOOMS: usize = 10;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Moyai {
    host: Host,
    open: String,
    last: u64,
    /// Whether the window has lost focus, as `app_focus` last said.
    away: bool,
    /// The people you blocked, for Ignore Blocked.
    blocked: HashSet<String>,
    /// Each downloaded recording, by address.
    sounds: HashMap<String, Kept>,
    /// Addresses asked for and not answered yet.
    asked: Vec<String>,
    /// Booms still to play for the messages seen, one every 300 ms.
    queued: Vec<usize>,
    waiting: bool,
}

/// A downloaded recording: base64 when it came inside the answer, or the
/// body Yapfast kept it in when it was too large to.
#[derive(Clone, Debug, PartialEq)]
enum Kept {
    Bytes(String),
    Body(u64),
}

/// How many booms a text asks for, as the original counts them: each 🗿, and
/// each custom emoji whose name has `moyai` or `moai` in it (`/<a?:\w*moy?ai\w*:\d{17,20}>/gi`),
/// at most 10.
pub fn count_moyai(text: &str) -> usize {
    let mut count = text.matches('🗿').count();
    let mut rest = text;
    while let Some(start) = rest.find(':') {
        let after = &rest[start + 1..];
        let Some(end) = after.find(':') else { break };
        let name = &after[..end];
        if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') && is_moyai_name(name) {
            count += 1;
            rest = &after[end + 1..];
        } else {
            rest = after;
        }
    }
    count.min(MOST_BOOMS)
}

/// Whether an emoji's name is a moyai: the emoji, or `moyai` or `moai` in it.
pub fn is_moyai_name(name: &str) -> bool {
    let name = name.to_lowercase();
    name == "🗿" || name.contains("moyai") || name.contains("moai")
}

impl Moyai {
    /// Plays the recording for the chosen quality, downloading it first when
    /// it isn't here: the original sets an audio element's source each time.
    fn boom(&mut self) {
        if self.away && !self.host.boolean("unfocused") {
            return;
        }
        let now = kit::now_ms();
        let gap = self.host.integer("cooldown").max(0) as u64 * 1000;
        if self.last != 0 && now.saturating_sub(self.last) < gap {
            return;
        }
        self.last = now;
        self.play();
    }

    /// One message's booms: one now, and the rest 300 ms apart, each message on its own.
    fn booms(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        self.boom();
        if count > 1 {
            self.queued.push(count - 1);
            if !self.waiting {
                self.waiting = true;
                let _ = yapfast_pdk::timers::after(GAP_MS, "boom");
            }
        }
    }

    /// The recording to play: the chosen quality's.
    fn url(&self) -> &'static str {
        if self.host.string("quality") == "HD" { URL_HD } else { URL }
    }

    fn play(&mut self) {
        let url = self.url();
        let Some(sound) = self.sounds.get(url).cloned() else {
            self.fetch(url);
            return;
        };
        let volume = self.host.integer("volume").clamp(0, 100);
        match sound {
            Kept::Bytes(sound) => kit::post(method::AUDIO_PLAY, json!({ "sound_base64": sound, "volume": volume })),
            // A kept body goes after ten minutes unread: one that is gone is
            // downloaded again, and played then.
            Kept::Body(body) => {
                if let Some(answer) = self.host.ask(method::AUDIO_PLAY, json!({ "body": body, "volume": volume }), "played") {
                    self.reply("played", answer);
                }
            }
        }
    }

    fn fetch(&mut self, url: &str) {
        if self.asked.iter().any(|asked| asked == url) {
            return;
        }
        self.asked.push(url.to_owned());
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, HttpRequest::get(url), url) {
            self.reply(url, answer);
        }
    }

    /// Whether `person` is one you blocked and Ignore Blocked is on.
    fn ignored(&self, person: Option<&str>) -> bool {
        self.host.boolean("ignore_blocked") && person.is_some_and(|person| self.blocked.contains(person))
    }

    fn read_blocked(&mut self) {
        if !self.host.boolean("ignore_blocked") {
            return;
        }
        if let Some(answer) = self.host.ask(method::PEOPLE_BLOCKED, json!({}), "blocked") {
            self.reply("blocked", answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "played" {
            if matches!(answer, HostReturn::Error { .. }) && self.sounds.remove(URL_HD).is_some() {
                self.fetch(URL_HD);
            }
            return;
        }
        if tag == "blocked" {
            if let HostReturn::Ok(Value::Array(people)) = answer {
                self.blocked = people.iter().filter_map(|person| person["id"].as_str().map(str::to_owned)).collect();
            }
            return;
        }
        // A recording: kept, and played now when that is what was waited for.
        self.asked.retain(|asked| asked != tag);
        let kept = match answer {
            HostReturn::Ok(value) => json::from_value::<HttpResponse>(value)
                .ok()
                .filter(|response| response.is_success() && response.bytes > 0)
                .and_then(|response| match (response.body_base64, response.body_id) {
                    // As the answer carries it, base64, so it isn't copied again.
                    (Some(encoded), _) => Some(Kept::Bytes(encoded)),
                    // Too large to come back in one answer: Yapfast keeps it,
                    // and plays it from there.
                    (None, Some(body)) => Some(Kept::Body(body)),
                    _ => None,
                }),
            _ => None,
        };
        match kept {
            Some(kept) => {
                self.sounds.insert(tag.to_owned(), kept);
                self.play();
            }
            None => ui::toast("Moyai couldn't download its sound from GitHub"),
        }
    }

    /// The settings page: the original's settings, then the port's own.
    fn draw_page() {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Moyai", [form(&["volume", "unfocused", "ignore_bots", "ignore_blocked"])]);
        rows.extend(ui::group("Added in this port", [form(&["messages", "reactions", "own", "open_only", "cooldown"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// Whether `room` is the open conversation (when Only In The Open One is on).
    fn here(&mut self, room: Option<&str>) -> bool {
        if !self.host.boolean("open_only") {
            return true;
        }
        room.is_some_and(|room| room == self.open)
    }
}

impl Plugin for Moyai {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.read_blocked();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
        if answers.settings.iter().any(|key| key == "ignore_blocked") {
            self.read_blocked();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, .. } = input
            && slot == "settings.page"
            && id == "#opened"
        {
            Self::draw_page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if *event.kind() == EventKind::AppFocus {
            self.away = event.payload()["focused"].as_bool() == Some(false);
            return Ok(());
        }
        match &event {
            Event::RoomSelected(_) => self.open = event.room().unwrap_or_default().to_owned(),
            Event::MessageCreate(_) => {
                let Some(message) = event.message() else { return Ok(()) };
                if !self.host.boolean("messages")
                    || !self.here(event.room())
                    || (message.author.own && !self.host.boolean("own"))
                    || (message.author.bot && self.host.boolean("ignore_bots"))
                    || self.ignored(Some(message.author.id.as_str()))
                {
                    return Ok(());
                }
                let count = count_moyai(if message.body_raw.is_empty() { &message.body } else { &message.body_raw });
                self.booms(count);
            }
            Event::ReactionAdd(_) => {
                if !self.host.boolean("reactions")
                    || !self.here(event.room())
                    || (event.is_own() && !self.host.boolean("own"))
                    || self.ignored(event.author())
                {
                    return Ok(());
                }
                let payload = event.payload();
                let said = |key: &str| payload[key].as_str().is_some_and(|name| is_moyai_name(name.trim_matches(':')));
                if said("emoji") || said("key") {
                    self.boom();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag != "boom" {
            return Ok(());
        }
        for left in &mut self.queued {
            *left -= 1;
        }
        let booming = self.queued.len();
        self.queued.retain(|left| *left > 0);
        for _ in 0..booming {
            self.boom();
        }
        if self.queued.is_empty() {
            self.waiting = false;
        } else {
            let _ = yapfast_pdk::timers::after(GAP_MS, "boom");
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, _command: Command) -> Result<Reply> {
        self.play();
        Ok(Reply::None)
    }
}

yapfast_plugin!(Moyai);

#[cfg(test)]
mod tests {
    use super::{count_moyai, is_moyai_name};

    #[test]
    fn counts_the_moyai_as_the_original_does() {
        assert_eq!(count_moyai("nice 🗿"), 1);
        assert_eq!(count_moyai("🗿🗿 and <:moyai:150000000000000001> and :BigMoai:"), 4);
        assert_eq!(count_moyai("a :b: c :moy: d"), 0);
        assert_eq!(count_moyai(&"🗿".repeat(30)), 10);
        assert_eq!(count_moyai("nothing"), 0);
    }

    #[test]
    fn reaction_names() {
        assert!(is_moyai_name("🗿") && is_moyai_name("MoYai") && is_moyai_name("big_moai"));
        assert!(!is_moyai_name("👍"));
    }
}
