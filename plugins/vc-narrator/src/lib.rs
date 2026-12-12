//! VC Narrator: speaks what happens in the call.
//!
//! Re-implemented from the behaviour of Vencord's VcNarrator (GPL-3.0); no
//! code of it is used. `voice_state` carries the whole call each time it
//! changes, so the plugin keeps the last one and says what differs. The call
//! names nobody, so each name is asked for with `people.get`, and the line is
//! spoken when it arrives.

use std::collections::{BTreeMap, HashMap};

use kit::text::fill;
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub muted: bool,
    pub deafened: bool,
    pub streaming: bool,
    pub video: bool,
    pub own: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    pub room: Option<String>,
    pub name: String,
    pub people: BTreeMap<String, Person>,
}

impl Call {
    pub fn read(value: &Value) -> Call {
        let mut people = BTreeMap::new();
        for person in value["people"].as_array().into_iter().flatten() {
            let Some(id) = person["id"].as_str() else { continue };
            people.insert(
                id.to_owned(),
                Person {
                    muted: person["muted"].as_bool().unwrap_or(false),
                    deafened: person["deafened"].as_bool().unwrap_or(false),
                    streaming: person["streaming"].as_bool().unwrap_or(false),
                    video: person["video"].as_bool().unwrap_or(false),
                    own: person["own"].as_bool().unwrap_or(false),
                },
            );
        }
        Call {
            room: value["room"].as_str().map(str::to_owned),
            name: value["name"].as_str().unwrap_or_default().to_owned(),
            people,
        }
    }
}

/// What happened between two states of the call: (setting, person).
pub fn changes(before: &Call, after: &Call) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if before.room != after.room {
        if after.room.is_some() {
            // From one channel straight to another is the original's move.
            out.push((if before.room.is_some() { "move" } else { "you_join" }, String::new()));
        }
        return out;
    }
    for (id, person) in &after.people {
        match before.people.get(id) {
            None => out.push(("join", id.clone())),
            Some(was) => {
                // As the original: mutes and deafens are said for you only
                // (the others' are commented out in its source, so nobody can spam them).
                if person.own {
                    if person.deafened != was.deafened {
                        out.push((if person.deafened { "deafen" } else { "undeafen" }, id.clone()));
                    } else if person.muted != was.muted {
                        out.push((if person.muted { "mute" } else { "unmute" }, id.clone()));
                    }
                }
                if person.streaming && !was.streaming {
                    out.push(("stream", id.clone()));
                }
                if person.video && !was.video {
                    out.push(("camera", id.clone()));
                }
            }
        }
    }
    for id in before.people.keys() {
        if !after.people.contains_key(id) {
            out.push(("leave", id.clone()));
        }
    }
    out
}

/// The original's placeholders: {{USER}}, {{CHANNEL}}, {{DISPLAY_NAME}} and
/// {{NICKNAME}} (the call carries one name per person, so both read it). The
/// port's earlier {user} and {channel} still work, for lines already saved.
pub fn expand(template: &str, user: &str, channel: &str) -> String {
    let line = template
        .replace("{{USER}}", user)
        .replace("{{CHANNEL}}", channel)
        .replace("{{DISPLAY_NAME}}", user)
        .replace("{{NICKNAME}}", user);
    fill(&line, &[("user", user), ("channel", channel)])
}

/// A name as the voice should say it.
pub fn sayable(name: &str, latin: bool) -> String {
    if !latin {
        return name.to_owned();
    }
    let kept: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').collect();
    kept.trim().to_owned()
}

#[derive(Default)]
struct Narrator {
    host: Host,
    call: Call,
    names: HashMap<String, String>,
    /// Lines waiting on a name: (setting, person).
    waiting: Vec<(&'static str, String)>,
}

impl Narrator {
    /// Says `line` in the voice, pace and loudness the settings ask for.
    fn speak(&self, line: &str) {
        let mut payload = json!({ "text": line });
        let voice = self.host.string("voice");
        if !voice.trim().is_empty() {
            payload["voice"] = json!(voice.trim());
        }
        payload["rate"] = json!(self.host.integer("rate").clamp(50, 200));
        payload["volume"] = json!(self.host.integer("volume").clamp(0, 100));
        kit::post(method::AUDIO_SPEAK, payload);
    }

    fn say(&self, setting: &str, person: &str) {
        let template = self.host.string(setting);
        if template.trim().is_empty() {
            return;
        }
        let own = person.is_empty() || self.call.people.get(person).is_some_and(|p| p.own);
        // The original's toggle events pass no name at all.
        let nameless = matches!(setting, "mute" | "unmute" | "deafen" | "undeafen");
        let latin = self.host.boolean("latin");
        let name = if own {
            // As the original: your own lines name you only with Say Own Name.
            if self.host.boolean("say_own_name") && !nameless {
                let id = self.call.people.iter().find(|(_, p)| p.own).map(|(id, _)| id.as_str()).unwrap_or(person);
                self.names.get(id).map(|name| sayable(name, latin)).unwrap_or_default()
            } else {
                String::new()
            }
        } else {
            self.names
                .get(person)
                .map(|name| sayable(name, latin))
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| self.host.string("unknown"))
        };
        let channel = sayable(&self.call.name, latin);
        let channel = if channel.is_empty() { "channel".to_owned() } else { channel };
        self.speak(&expand(&template, &name, &channel));
    }

    fn voice(&mut self, payload: &Value) {
        for person in payload["people"].as_array().into_iter().flatten() {
            if let (Some(id), Some(name)) = (person["id"].as_str(), person["name"].as_str())
                && !name.is_empty()
            {
                self.names.insert(id.to_owned(), name.to_owned());
            }
        }
        let after = Call::read(payload);
        let mut lines = changes(&self.call, &after);
        self.call = after;
        let narrate_self = self.host.boolean("self");
        lines.retain(|(what, id)| {
            id.is_empty()
                || narrate_self
                || matches!(*what, "mute" | "unmute" | "deafen" | "undeafen")
                || !self.call.people.get(id).is_some_and(|p| p.own)
        });
        let most = self.host.integer("most").clamp(1, 20) as usize;
        if lines.len() > most {
            let joined = lines.iter().filter(|(what, _)| *what == "join").count();
            let left = lines.iter().filter(|(what, _)| *what == "leave").count();
            let line = match (joined, left) {
                (0, 0) => format!("{} changes in the call", lines.len()),
                (j, 0) => format!("{j} people joined"),
                (0, l) => format!("{l} people left"),
                (j, l) => format!("{j} people joined and {l} left"),
            };
            self.speak(&line);
            return;
        }
        for (what, id) in lines {
            let own = self.call.people.get(&id).is_some_and(|p| p.own);
            if id.is_empty() || own || self.names.contains_key(&id) {
                self.say(what, &id);
            } else {
                self.waiting.push((what, id.clone()));
                self.ask(method::PEOPLE_GET, json!({ "person": id }), &format!("name:{id}"));
            }
        }
    }
}

impl Narrator {
    /// A call whose answer may come now or in a later batch; either way it
    /// reaches [`Self::reply`].
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        let Some(id) = tag.strip_prefix("name:") else { return };
        if let HostReturn::Ok(value) = answer {
            let name = value["display_name"].as_str().or(value["name"].as_str()).unwrap_or_default();
            if !name.is_empty() {
                self.names.insert(id.to_owned(), name.to_owned());
            }
        }
        let (ready, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiting).into_iter().partition(|(_, who)| who == id);
        self.waiting = rest;
        for (what, who) in ready {
            self.say(what, &who);
        }
    }
}

impl Plugin for Narrator {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            self.reply(tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "voice_state" {
            let payload = event.payload().clone();
            self.voice(&payload);
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, _command: Command) -> Result<Reply> {
        let line = expand(&self.host.string("join"), "Ada", "General");
        self.speak(&line);
        ui::toast(&format!("Said \u{201c}{line}\u{201d}"));
        Ok(Reply::None)
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, .. } = input else { return };
        if slot != "settings.page" {
            return;
        }
        if id == "#opened" {
            draw_page();
        } else if let Some(key) = id.strip_prefix("sample.")
            && let Some((key, _)) = SAMPLES.iter().find(|(k, _)| *k == key)
        {
            // As the original's example buttons: the line with your own name
            // in a channel called general.
            let own = self.call.people.iter().find(|(_, p)| p.own).and_then(|(id, _)| self.names.get(id)).cloned();
            let line = expand(&self.host.string(key), own.as_deref().unwrap_or("you"), "general");
            if !line.trim().is_empty() {
                self.speak(&line);
            }
        }
    }
}

/// The lines the page's example buttons say, by setting, with their buttons'
/// words.
const SAMPLES: [(&str, &str); 10] = [
    ("join", "Join"),
    ("leave", "Leave"),
    ("move", "Move"),
    ("you_join", "You join"),
    ("mute", "Mute"),
    ("unmute", "Unmute"),
    ("deafen", "Deafen"),
    ("undeafen", "Undeafen"),
    ("stream", "Stream"),
    ("camera", "Camera"),
];

/// The settings page as the original's: its note on the messages (one muted
/// line), Play example sounds with a small button per message, then the
/// settings, the original's in its order and the port's own after them.
fn draw_page() {
    let buttons = SAMPLES.iter().map(|(key, label)| ui::small(ui::secondary(&format!("sample.{key}"), label)));
    let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
    let mut rows = vec![ui::row([ui::muted(
        "You can customise the spoken messages below. You can disable specific messages by setting them to nothing. The special placeholders {{USER}}, {{DISPLAY_NAME}}, {{NICKNAME}} and {{CHANNEL}} will be replaced with the user's name (nothing if it's yourself), the user's display name, the user's nickname and the channel's name respectively.",
    )])];
    rows.extend(ui::group("Play example sounds", [ui::row([ui::grid(5, buttons)])]));
    rows.extend(ui::group("Voice", [form(&["voice", "volume", "rate"])]));
    rows.extend(ui::group("Messages", [form(&[
        "say_own_name", "latin", "join", "leave", "move", "mute", "unmute", "deafen", "undeafen",
    ])]));
    rows.extend(ui::group("Added in this port", [form(&["you_join", "stream", "camera", "self", "unknown", "most"])]));
    ui::set_slot("settings.page", ui::tree(rows));
}

yapfast_plugin!(Narrator);

#[cfg(test)]
mod tests {
    use super::*;

    fn call(people: &[(&str, bool)]) -> Call {
        Call::read(&json!({ "room": "r", "name": "Lounge", "people":
            people.iter().map(|(id, muted)| json!({ "id": id, "muted": muted })).collect::<Vec<_>>() }))
    }

    #[test]
    fn joins_leaves_and_mutes() {
        let a = call(&[("1", false), ("2", false)]);
        let b = call(&[("1", true), ("3", false)]);
        let mut got = changes(&a, &b);
        got.sort();
        assert_eq!(got, vec![("join", "3".into()), ("leave", "2".into())], "others' mutes are not said");
        let mut mine = b.clone();
        mine.people.get_mut("1").unwrap().own = true;
        let mut was = a.clone();
        was.people.get_mut("1").unwrap().own = true;
        assert_eq!(changes(&was, &mine).into_iter().filter(|(w, _)| *w == "mute").count(), 1, "your own is");
        assert_eq!(changes(&Call::default(), &a), vec![("you_join", String::new())]);
        let mut elsewhere = a.clone();
        elsewhere.room = Some("r2".into());
        assert_eq!(changes(&a, &elsewhere), vec![("move", String::new())], "straight to another channel");
        assert_eq!(sayable("Ädä 🎉 x", true), "d  x");
    }
}
