//! More Commands: small fun and useful slash commands.
//!
//! Re-implemented from the behaviour of Equicord's MoreCommands (GPL-3.0); no
//! code of it is used. An answer is sent to the conversation, or shown only to
//! the person when the setting says so.

use kit::Host;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct More {
    host: Host,
    state: u64,
    /// When the last picture was asked for: a send more than five seconds
    /// after the command no longer counts as the person's, so it is shown.
    asked: u64,
}

/// Mixed-case "spongebob" text.
pub fn spongebob(text: &str) -> String {
    let mut upper = false;
    text.chars()
        .map(|c| {
            if c.is_alphabetic() {
                upper = !upper;
                if upper { c.to_lowercase().next().unwrap_or(c) } else { c.to_uppercase().next().unwrap_or(c) }
            } else {
                c
            }
        })
        .collect()
}

/// Letters in the flowing bold script of Unicode's mathematical letters.
pub fn freaky(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'a'..='z' => char::from_u32(0x1D4EA + (c as u32 - 'a' as u32)).unwrap_or(c),
            'A'..='Z' => char::from_u32(0x1D4D0 + (c as u32 - 'A' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// International Morse code, letters and digits.
const MORSE: [(char, &str); 36] = [
    ('a', ".-"), ('b', "-..."), ('c', "-.-."), ('d', "-.."), ('e', "."), ('f', "..-."), ('g', "--."), ('h', "...."),
    ('i', ".."), ('j', ".---"), ('k', "-.-"), ('l', ".-.."), ('m', "--"), ('n', "-."), ('o', "---"), ('p', ".--."),
    ('q', "--.-"), ('r', ".-."), ('s', "..."), ('t', "-"), ('u', "..-"), ('v', "...-"), ('w', ".--"), ('x', "-..-"),
    ('y', "-.--"), ('z', "--.."), ('0', "-----"), ('1', ".----"), ('2', "..---"), ('3', "...--"), ('4', "....-"),
    ('5', "....."), ('6', "-...."), ('7', "--..."), ('8', "---.."), ('9', "----."),
];

/// Text to Morse, or Morse (dots, dashes, spaces and `/`) back to text.
pub fn morse(text: &str) -> String {
    let is_code = text.chars().all(|c| matches!(c, '.' | '-' | ' ' | '/'));
    if is_code && text.contains(['.', '-']) {
        text.split('/')
            .map(|word| {
                word.split_whitespace()
                    .map(|code| MORSE.iter().find(|(_, known)| *known == code).map_or('?', |(c, _)| *c))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .to_owned()
    } else {
        text.split_whitespace()
            .map(|word| {
                word.chars()
                    .filter_map(|c| MORSE.iter().find(|(known, _)| *known == c.to_ascii_lowercase()).map(|(_, code)| *code))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" / ")
    }
}

/// Text said the uwu way: r and l as w, n before a vowel as ny, links and
/// mentions left alone, and a face at the end.
pub fn uwuify(text: &str, face: &str) -> String {
    let words: Vec<String> = text
        .split(' ')
        .map(|word| {
            if word.starts_with("http") || word.starts_with('<') || word.starts_with(':') || word.starts_with('@') {
                return word.to_owned();
            }
            let chars: Vec<char> = word.chars().collect();
            let mut out = String::new();
            for (at, c) in chars.iter().enumerate() {
                match c {
                    'r' | 'l' => out.push('w'),
                    'R' | 'L' => out.push('W'),
                    'n' | 'N' if chars.get(at + 1).is_some_and(|next| "aeoAEO".contains(*next)) => {
                        out.push(*c);
                        out.push(if c.is_uppercase() { 'Y' } else { 'y' });
                    }
                    _ => out.push(*c),
                }
            }
            out
        })
        .collect();
    let said = words.join(" ");
    if said.trim().is_empty() { said } else { format!("{said} {face}") }
}

/// The faces of `/face`, by name.
pub const FACES: [(&str, &str); 24] = [
    ("dissatisfaction", "＞﹏＜"), ("smug", "ಠ_ಠ"), ("happy", "ヽ(´▽`)/"), ("crying", "ಥ_ಥ"),
    ("angry", "ヽ(｀Д´)ﾉ"), ("anger", "ヽ(ｏ`皿′ｏ)ﾉ"), ("joy", "<(￣︶￣)>"), ("blush", "૮ ˶ᵔ ᵕ ᵔ˶ ა"),
    ("confused", "(•ิ_•ิ)?"), ("sleeping", "(ᴗ_ᴗ)"), ("laughing", "o(≧▽≦)o"), ("giving", "(ﾉ◕ヮ◕)ﾉ*:･ﾟ✧"),
    ("peace", "✌(◕‿-)✌"), ("ending", "Ꮺ ָ࣪ ۰ ͙⊹"), ("uwu", "(>⩊<)"), ("comfy", "(─‿‿─)♡"),
    ("lovehappy", "(*≧ω≦*)"), ("loveee", "(⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)"), ("give", "(ノ= ⩊ = )ノ"), ("lovegive", "ღゝ◡╹)ノ♡"),
    ("music", "(￣▽￣)/♫•¨•.¸¸♪"), ("stars", ".𖥔 ݁ ˖๋ ࣭ ⭑"), ("lovegiving", "⸜(｡˃ ᵕ ˂ )⸝♡"), ("lenny", "( ͡° ͜ʖ ͡°)"),
];

/// Options split at commas, trimmed, empty ones dropped.
pub fn options(list: &str) -> Vec<String> {
    list.split(',').map(|part| part.trim().to_owned()).filter(|part| !part.is_empty()).collect()
}

/// `HH:MM UTC±h` for a Unix time in milliseconds.
pub fn time(ms: u64, offset: i64) -> String {
    let secs = (ms / 1000) as i64 + offset * 3600;
    let day = secs.rem_euclid(86_400);
    let zone = if offset == 0 { "UTC".to_owned() } else { format!("UTC{offset:+}") };
    format!("{:02}:{:02}:{:02} {zone}", day / 3600, day % 3600 / 60, day % 60)
}

impl More {
    /// One of the faces an uwu line ends with.
    fn face(&mut self) -> &'static str {
        const ENDINGS: [&str; 6] = ["uwu", "owo", ":3", "(>⩊<)", "x3", "rawr"];
        ENDINGS[self.random(ENDINGS.len() as u64) as usize]
    }

    fn random(&mut self, below: u64) -> u64 {
        if self.state == 0 {
            self.state = kit::now_ms() | 1;
        }
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state % below.max(1)
    }

    fn answer(&self, room: &str, text: String) -> Reply {
        if self.host.boolean("send") && !room.is_empty() {
            kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": text }));
            Reply::None
        } else {
            Reply::notice(text)
        }
    }
}

impl Plugin for More {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A hook has 25 ms: the settings it reads are read now.
        self.host.read_all();
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(draft) = hook.draft().filter(|_| hook.hook == HookKind::MessagePreSend && self.host.boolean("uwu_every")) else {
            return Ok(HookOutcome::unchanged());
        };
        if draft.body.trim().is_empty() || draft.body.contains("```") {
            return Ok(HookOutcome::unchanged());
        }
        let face = self.face();
        Ok(HookOutcome::changed_draft(Draft { body: uwuify(&draft.body, face), ..draft.clone() }))
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            let Some(room) = tag.strip_prefix("animal:") else { continue };
            let found = match kit::body_text(answer) {
                Ok((200, body)) => yapfast_pdk::json::from_str::<yapfast_pdk::json::Value>(&body)
                    .ok()
                    .and_then(|v| v[0]["url"].as_str().map(str::to_owned)),
                _ => None,
            };
            match found {
                Some(url) if kit::now_ms().saturating_sub(self.asked) > 4_500 => {
                    kit::ui::notice(&format!("The picture came too late to send for you; here it is to paste: {url}"));
                }
                Some(url) => {
                    let reply = self.answer(room, url);
                    if let Reply::Notice(text) = reply {
                        kit::ui::notice(&text);
                    }
                }
                None => kit::ui::toast("Couldn't get a picture: the service didn't answer"),
            }
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let room = command.room.clone().unwrap_or_default();
        let text = match command.name.as_str() {
            "choose" => {
                let choices = options(command.required_string("choices")?);
                if choices.len() < 2 {
                    return Ok(Reply::failed("Give at least two options, separated by commas"));
                }
                let pick = self.random(choices.len() as u64) as usize;
                format!("I choose: {}", choices[pick])
            }
            "rolldice" => {
                let sides = command.integer("sides").unwrap_or(6).clamp(2, 1_000_000) as u64;
                // More rolls than a 2000-character message holds can't be sent.
                let count = (command.integer("count").unwrap_or(1).max(1) as usize).min(400);
                let rolls: Vec<u64> = (0..count).map(|_| self.random(sides) + 1).collect();
                if count == 1 {
                    format!("🎲 Rolled a d{sides}: {}", rolls[0])
                } else {
                    format!("🎲 Rolled {count}d{sides}: {} (total {})", rolls.iter().map(u64::to_string).collect::<Vec<_>>().join(", "), rolls.iter().sum::<u64>())
                }
            }
            "flipcoin" => (if self.random(2) == 0 { "🪙 Heads" } else { "🪙 Tails" }).to_owned(),
            "ask" => {
                let question = command.required_string("question")?.to_owned();
                let answers: Vec<String> = self.host.rows("ball").iter().map(|row| kit::field(row, "answer").trim().to_owned()).filter(|a| !a.is_empty()).collect();
                if answers.is_empty() {
                    return Ok(Reply::failed("There are no answers in the settings"));
                }
                let pick = self.random(answers.len() as u64) as usize;
                format!("🎱 {question}\n{}", answers[pick])
            }
            "randomnumber" => {
                let (a, b) = (command.integer("min").unwrap_or(0), command.integer("max").unwrap_or(100));
                let (low, high) = (a.min(b), a.max(b));
                let span = (high - low + 1) as u64;
                format!("🔢 {}", low + self.random(span) as i64)
            }
            "transform" => {
                let text = command.required_string("text")?;
                let one = match command.string("how").unwrap_or("same") {
                    "lowercase" => text.to_lowercase(),
                    "uppercase" => text.to_uppercase(),
                    "reverse" => text.chars().rev().collect(),
                    "spongebob" => spongebob(text),
                    _ => text.to_owned(),
                };
                let times = (command.integer("repeat").unwrap_or(1).max(1) as usize).min(2000);
                let mut out = vec![one.as_str(); times].join(" ");
                if out.chars().count() > 1900 {
                    out = out.chars().take(1900).collect();
                }
                out
            }
            "ping" => return Ok(Reply::notice("Pong!")),
            "echo" => return Ok(Reply::notice(command.string("message").unwrap_or_default().to_owned())),
            "lenny" => format!("{} ( ͡° ͜ʖ ͡°)", command.string("message").unwrap_or_default()).trim().to_owned(),
            "mock" => spongebob(command.required_string("message")?),
            "slap" => format!("*slaps {} around a bit with a large trout*", command.required_string("victim")?),
            "freaky" => {
                let said = command.string("message").map(str::trim).filter(|m| !m.is_empty()).unwrap_or("freaky");
                let mut out = freaky(said);
                if self.host.boolean("freaky_ending") {
                    out.push_str(if self.random(4) == 0 { " 👅" } else { " ❤️" });
                }
                out
            }
            "morse" => {
                let out = morse(command.required_string("text")?);
                if out.is_empty() {
                    return Ok(Reply::failed("Nothing in that has a Morse code"));
                }
                out
            }
            "uwuify" => {
                let face = self.face();
                uwuify(command.required_string("message")?, face)
            }
            "face" => {
                let name = command.string("face").unwrap_or("happy");
                let face = FACES.iter().find(|(known, _)| *known == name).map_or("ヽ(´▽`)/", |(_, face)| *face);
                format!("{} {face}", command.string("message").unwrap_or_default()).trim().to_owned()
            }
            "wordcount" => {
                let text = command.required_string("text")?;
                format!("{} words, {} letters", text.split_whitespace().count(), text.chars().filter(|c| c.is_alphanumeric()).count())
            }
            "gettime" => time(kit::now_ms(), command.integer("hours").unwrap_or(0).clamp(-12, 14)),
            "randomanimal" => {
                let host = if command.string("animal") == Some("dog") { "api.thedogapi.com" } else { "api.thecatapi.com" };
                let request = HttpRequest::get(format!("https://{host}/v1/images/search"));
                self.asked = kit::now_ms();
                if let Some(answer) = self.host.ask(method::HTTP_FETCH, &request, &format!("animal:{room}")) {
                    self.answered_now(&format!("animal:{room}"), answer);
                }
                return Ok(Reply::None);
            }
            other => return Ok(Reply::failed(format!("Unknown command {other}"))),
        };
        Ok(self.answer(&room, text))
    }
}

impl More {
    fn answered_now(&mut self, tag: &str, answer: HostReturn) {
        let Some(room) = tag.strip_prefix("animal:") else { return };
        if let Ok((200, body)) = kit::body_text(answer)
            && let Some(url) = yapfast_pdk::json::from_str::<yapfast_pdk::json::Value>(&body).ok().and_then(|v| v[0]["url"].as_str().map(str::to_owned))
            && let Reply::Notice(text) = self.answer(room, url)
        {
            kit::ui::notice(&text);
        }
    }
}

yapfast_plugin!(More);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_helpers() {
        assert_eq!(spongebob("hello world"), "hElLo WoRlD");
        assert_eq!(options(" a, b ,, c "), vec!["a", "b", "c"]);
        assert_eq!(time(1_767_225_600_000 + 3_725_000, 0), "01:02:05 UTC");
        assert_eq!(time(1_767_225_600_000, -5), "19:00:00 UTC-5");
        assert_eq!(freaky("Hi!"), "𝓗𝓲!");
        assert_eq!(morse("SOS hi"), "... --- ... / .... ..");
        assert_eq!(morse("... --- ... / .... .."), "sos hi");
        assert_eq!(uwuify("hello really no https://x.test/rl", "uwu"), "hewwo weawwy nyo https://x.test/rl uwu");
        assert_eq!(FACES.len(), 24);
    }
}
