//! Message Translate: the messages you read, translated under each message as
//! they appear.
//!
//! Re-implemented from the behaviour of Equicord's MessageTranslate (GPL-3.0),
//! with BetterDiscord's AutoTranslate (which words are worth translating, what
//! is kept out of the request, a pause when the service says "slow down") and
//! DeepTranslate (the keyless DeepL service, people picked by their menu, a
//! gap between requests). No code of any of them is used.
//!
//! Yapfast cannot swap a message's words for the translation, so the
//! translation is drawn under the message. A decoration is answered at once
//! from what is kept; a row that has no translation yet joins a queue, and the
//! rows are asked about again when its translation comes back. At most one
//! request is out at a time, and no more than `per_minute` go out in a minute.

use std::collections::{HashMap, HashSet, VecDeque};

use kit::{Decorate, DecorateRequest, Decoration, Host, people, scope, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

pub mod languages;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Translations and decisions kept (as BetterDiscord's AutoTranslate).
const KEPT: usize = 1000;
/// How long the service's "slow down" pauses the queue.
const PAUSE_MS: u64 = 60_000;
/// The gap DeepTranslate leaves between requests to the keyless DeepL service.
const DEEPL_WEB_GAP_MS: u64 = 1500;
/// The most languages a dropdown offers at once (Yapfast draws 64).
const SHOWN: usize = 64;
const ADD_LANGUAGE: &str = "Add a language";

/// The settings page's captions over the manifest's keys.
const AUTO: &[(&str, &[&str])] = &[("Automatic translation", &["auto_translate", "skip_own", "skip_bots", "dms", "skip_junk"])];
const LIMITS: &[(&str, &[&str])] = &[("Limits", &["longest", "per_minute"]), ("Service", &["engine", "deepl_key", "confidence"])];
const SHOW: &[(&str, &[&str])] = &[("Under the message", &["show_indicator", "show_original"])];
/// Keys the page draws itself.
#[cfg(test)]
const OWN: &[&str] = &["target_language", "language_filter"];

// ---------------------------------------------------------------------------
// Text: what is worth translating, what to keep out of the request.

/// Slang BetterDiscord's AutoTranslate never sends.
const SLANG: &[&str] = &[
    "wdym", "wym", "wyd", "wyll", "wyp", "omw", "otw", "omfg", "uwu", "owo", "idgaf", "dgaf", "idek", "ime", "istg", "iykyk", "hmu", "ama", "til", "kys", "sus", "soz", "urw", "ynk", "zoomer", "gigachad", "nepo", "eta", "vid", "hru", "ezpz", "lmaoo",
    "lmaooo", "sussy", "sumthn", "ggez", "lul", "lulw", "imk", "iono", "icymi", "og", "smol", "ngmi", "copium", "hopium", "mald", "wojak", "omegalul", "monkaw", "kekw", "rekt", "fanum", "wonk", "bussin", "sadge", "baes", "imba", "defo", "presh",
    "yote", "yike", "finna", "wat", "probly", "okies", "okayy", "ahaha", "yaas", "mwah", "kbai", "kbye", "wildin", "simpin", "grindin", "daammn", "ymd", "brainrot", "lol", "lmao", "rofl", "smh", "ngl", "tbh", "btw", "fyi", "pog", "bruh",
];

const MARK: &str = "ZZZATMK";

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xac00..=0xd7af | 0x0e00..=0x0e7f | 0xf900..=0xfaff)
}

/// Whether a word is something a translation would only damage: a link, an
/// address, a mention, an `:emoji:`, a `<tag>`, a number-and-dots address.
fn is_noise_word(word: &str) -> bool {
    let bare = word.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | '.' | '!' | '?' | ';'));
    if bare.is_empty() {
        return false;
    }
    let lower = bare.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("www.") {
        return true;
    }
    if bare.starts_with('@') {
        return true;
    }
    if bare.starts_with('<') && bare.ends_with('>') {
        return true;
    }
    if bare.len() > 2 && bare.starts_with(':') && bare.ends_with(':') && bare[1..bare.len() - 1].chars().all(|c| c.is_alphanumeric() || c == '_') {
        return true;
    }
    if let Some((user, domain)) = bare.split_once('@')
        && !user.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
    {
        return true;
    }
    let parts: Vec<&str> = bare.split('.').collect();
    if parts.len() == 4 && parts.iter().all(|part| !part.is_empty() && part.len() <= 3 && part.chars().all(|c| c.is_ascii_digit())) {
        return true;
    }
    // A domain with a path: example.com/page
    if let Some((host, path)) = bare.split_once('/')
        && !path.is_empty()
        && host.contains('.')
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return true;
    }
    false
}

/// Byte ranges of what stays out of a request: code, spoilers, noise words.
fn noise_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let fenced = |open: &str| rest.strip_prefix(open).and_then(|after| after.find(open)).map(|end| open.len() * 2 + end);
        if let Some(len) = fenced("```").or_else(|| fenced("||")).or_else(|| fenced("`")) {
            spans.push((at, at + len));
            at += len;
            continue;
        }
        let c = rest.chars().next().unwrap_or(' ');
        let starts_word = at == 0 || text[..at].chars().next_back().is_some_and(char::is_whitespace);
        if starts_word && !c.is_whitespace() {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            if is_noise_word(&rest[..end]) {
                spans.push((at, at + end));
            }
            at += end.max(c.len_utf8());
            continue;
        }
        at += c.len_utf8();
    }
    spans
}

/// `text` without its noise, as BetterDiscord strips it before judging it.
pub fn stripped(text: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for (start, end) in noise_spans(text) {
        out.push_str(&text[last..start]);
        out.push(' ');
        last = end;
    }
    out.push_str(&text[last..]);
    out.trim().to_owned()
}

/// `text` with its noise swapped for `[ZZZATMK<n>]`, and the noise.
pub fn mask(text: &str) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut tokens = Vec::new();
    let mut last = 0;
    for (start, end) in noise_spans(text) {
        out.push_str(&text[last..start]);
        out.push_str(&format!("[{MARK}{}]", tokens.len()));
        tokens.push(text[start..end].to_owned());
        last = end;
    }
    out.push_str(&text[last..]);
    (out, tokens)
}

/// The noise back in a translation. The service may change the marker's case,
/// space it, or change its brackets; a marker it lost is not put back.
pub fn unmask(text: &str, tokens: &[String]) -> String {
    let lower = text.to_ascii_lowercase();
    let marker = MARK.to_ascii_lowercase();
    let mut out = String::new();
    let mut at = 0;
    while let Some(found) = lower[at..].find(&marker) {
        let start = at + found;
        let digits_from = start + marker.len();
        let digits: String = lower[digits_from..].chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            out.push_str(&text[at..digits_from]);
            at = digits_from;
            continue;
        }
        let mut end = digits_from + digits.len();
        // The brackets round it, and the spaces inside them.
        let after = &text[end..];
        let spaces = after.len() - after.trim_start().len();
        if let Some(close) = after[spaces..].chars().next().filter(|c| matches!(c, ']' | '】' | '］')) {
            end += spaces + close.len_utf8();
        }
        let before = &text[at..start];
        let kept = before.trim_end();
        let (kept, _) = match kept.chars().next_back().filter(|c| matches!(c, '[' | '【' | '［')) {
            Some(open) => (&kept[..kept.len() - open.len_utf8()], true),
            None => (before, false),
        };
        out.push_str(kept);
        out.push_str(digits.parse::<usize>().ok().and_then(|n| tokens.get(n)).map(String::as_str).unwrap_or(""));
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

/// Whether `text` (already stripped) is not worth a request: BetterDiscord's
/// `junk`.
pub fn junk(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    let word = lower.trim_end_matches(['!', '?', '.', ',']);
    if SLANG.contains(&word) {
        return true;
    }
    let consonants = |w: &str| (2..=6).contains(&w.chars().count()) && w.chars().all(|c| "bcdfghjklmnpqrstvwxz".contains(c));
    if consonants(word) {
        return true;
    }
    let words: Vec<&str> = lower.split_whitespace().collect();
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    if words.len() < 2 {
        let chars: Vec<char> = text.chars().collect();
        if chars.windows(4).any(|w| w.iter().all(|c| *c == w[0])) {
            return true;
        }
        let mut squeezed = chars.clone();
        squeezed.dedup();
        if text.chars().all(|c| (' '..='~').contains(&c)) && squeezed.len() < 3 {
            return true;
        }
    }
    if letters < 2 && !text.chars().any(is_cjk) {
        return true;
    }
    if text.len() >= 12 && text.chars().all(|c| c.is_ascii_hexdigit()) {
        return true;
    }
    if text.chars().all(|c| c.is_whitespace() || "-=*_~`>|[]()".contains(c)) {
        return true;
    }
    let total = text.chars().count();
    if total >= 8 && (letters as f64) / (total as f64) < 0.4 {
        return true;
    }
    // 2d6 and the like.
    if let Some((count, rest)) = lower.split_once('d')
        && !count.is_empty()
        && count.chars().all(|c| c.is_ascii_digit())
        && rest.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        return true;
    }
    words.len() >= 3 && words.iter().all(|w| *w == words[0])
}

/// Whether a translation says what the message did (BetterDiscord's
/// `shouldSkip`): every word of one is in the other.
pub fn same_words(raw: &str, translated: &str) -> bool {
    let words = |text: &str| -> Vec<String> { text.to_lowercase().split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(str::to_owned).collect() };
    let (raw_words, trans_words) = (words(raw), words(translated));
    if raw_words.is_empty() {
        return false;
    }
    let (raw_lower, trans_lower) = (raw.to_lowercase(), translated.to_lowercase());
    let in_trans = |w: &String| if w.chars().count() >= 3 { trans_lower.contains(w.as_str()) } else { trans_words.contains(w) };
    let in_raw = |w: &String| if w.chars().count() >= 3 { raw_lower.contains(w.as_str()) } else { raw_words.contains(w) };
    if raw_words.iter().all(in_trans) || trans_words.iter().all(in_raw) {
        return true;
    }
    let removed: Vec<&String> = raw_words.iter().filter(|w| !trans_words.contains(w)).collect();
    !removed.is_empty() && removed.iter().all(|w| SLANG.contains(&w.as_str()) || (2..=6).contains(&w.chars().count()) && w.chars().all(|c| "bcdfghjklmnpqrstvwxz".contains(c)))
}

// ---------------------------------------------------------------------------
// The services.

/// Google's `translate_a/single`, as Equicord asks it, with the text in the
/// body so a long message fits.
pub fn google(text: &str, to: &str) -> HttpRequest {
    HttpRequest::post(format!("https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&dt=t&dj=1", kit::text::url_encode(to)))
        .with_header("Content-Type", "application/x-www-form-urlencoded")
        .with_body(format!("q={}", kit::text::url_encode(text)))
}

/// DeepL's keyless service, as DeepTranslate asks it (the one the DeepL phone
/// app uses).
pub fn deepl_web(text: &str, to: &str) -> HttpRequest {
    HttpRequest::post("https://oneshot-free.www.deepl.com/v1/translate")
        .with_header("Content-Type", "application/json")
        .with_header("Authorization", "None")
        .with_header("User-Agent", "DeepL/26.42 CFNetwork/3826.600.41 Darwin/25.0.0")
        .with_body(
            json!({ "text": [text], "target_lang": to.to_uppercase(), "usage_type": "translate",
                    "app_information": { "os": "iOS", "os_version": "26.0", "app_version": "26.42", "app_build": "5443737", "instance_id": "00000000-0000-4000-8000-000000000000" } })
            .to_string(),
        )
}

/// DeepL's API with the person's own key; a key ending in `:fx` is the free one's.
pub fn deepl_api(text: &str, to: &str, key: &str) -> HttpRequest {
    let host = if key.trim().ends_with(":fx") { "api-free.deepl.com" } else { "api.deepl.com" };
    HttpRequest::post(format!("https://{host}/v2/translate"))
        .with_header("Authorization", format!("DeepL-Auth-Key {}", key.trim()))
        .with_header("Content-Type", "application/x-www-form-urlencoded")
        .with_body(format!("text={}&target_lang={}", kit::text::url_encode(text), kit::text::url_encode(&to.to_uppercase())))
}

/// What a service answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub text: String,
    /// The language it detected, lower case.
    pub from: String,
    /// Google's confidence, 0 to 1; none from DeepL.
    pub confidence: Option<f64>,
}

pub fn read_answer(body: &str) -> Option<Answer> {
    let value: Value = yapfast_pdk::json::from_str(body).ok()?;
    if let Some(sentences) = value["sentences"].as_array() {
        let text: String = sentences.iter().filter_map(|s| s["trans"].as_str()).collect();
        return Some(Answer { text, from: value["src"].as_str().unwrap_or("?").trim().to_lowercase(), confidence: value["confidence"].as_f64() });
    }
    let first = &value["translations"][0];
    Some(Answer { text: first["text"].as_str()?.to_owned(), from: first["detected_source_language"].as_str().unwrap_or("?").to_lowercase(), confidence: None })
}

/// Whether `from` is on the list: `zh` matches `zh-cn`, `zh-cn` only itself.
pub fn listed(list: &[String], from: &str) -> bool {
    let from = from.to_lowercase();
    list.iter().any(|code| {
        let code = code.to_lowercase();
        code == from || (!code.contains('-') && from.split('-').next() == Some(code.as_str()))
    })
}

// ---------------------------------------------------------------------------
// The plugin.

/// One translation kept for a message.
#[derive(Clone, Debug)]
struct Kept {
    original: String,
    translated: String,
    from: String,
}

/// A message waiting, or out, for a translation.
#[derive(Clone, Debug)]
struct Job {
    id: String,
    text: String,
    /// Asked for from the menu: shown whatever the filters say.
    forced: bool,
}

#[derive(Default)]
struct MessageTranslate {
    host: Host,
    places: scope::Picker,
    people: people::Picker,
    room: String,
    /// Translations by message, oldest first in `order`.
    kept: HashMap<String, Kept>,
    order: VecDeque<String>,
    /// Messages not translated, with the words they had.
    left: HashMap<String, String>,
    left_order: VecDeque<String>,
    queue: VecDeque<Job>,
    /// Queued or out, by message.
    pending: HashSet<String>,
    out: Option<(Job, Vec<String>)>,
    /// When the requests of the last minute went out.
    sent: VecDeque<u64>,
    last_sent: u64,
    paused_until: u64,
    timer_armed: bool,
    /// Whether an author is a bot or a webhook, by id.
    bots: HashMap<String, bool>,
    probing: HashSet<String>,
    /// The page's language search and what it last said went wrong.
    find: String,
    problem: String,
    excluded: Option<Vec<String>>,
}

fn remember<V>(map: &mut HashMap<String, V>, order: &mut VecDeque<String>, id: String, value: V) {
    if map.insert(id.clone(), value).is_none() {
        order.push_back(id);
        while order.len() > KEPT {
            if let Some(old) = order.pop_front() {
                map.remove(&old);
            }
        }
    }
}

impl MessageTranslate {
    fn target(&self) -> String {
        languages::code(self.host.string("target_language").trim()).to_lowercase()
    }

    fn excluded(&mut self) -> Vec<String> {
        if self.excluded.is_none() {
            // Equicord's default list is English alone.
            self.excluded = Some(self.host.get("excluded").unwrap_or_else(|| vec!["en".to_owned()]));
        }
        self.excluded.clone().unwrap_or_default()
    }

    fn set_excluded(&mut self, list: Vec<String>) {
        self.host.put("excluded", &list);
        self.excluded = Some(list);
    }

    fn forget_all(&mut self) {
        self.kept.clear();
        self.order.clear();
        self.left.clear();
        self.left_order.clear();
    }

    /// Remembers whether a message's author is a bot, by their id.
    fn note_bot(&mut self, message: &yapfast_pdk::event::MessageView) {
        let bot = message.author.bot || message.webhook;
        let id = message.author.id.clone();
        if !id.is_empty() {
            self.probing.remove(&id);
            self.bots.insert(id, bot);
        }
    }

    fn eligible(&mut self, request: &DecorateRequest) -> bool {
        let text = request.body.trim();
        if !self.host.boolean("auto_translate") || text.is_empty() {
            return false;
        }
        if self.left.get(&request.message).is_some_and(|words| *words == request.body) || self.pending.contains(&request.message) {
            return false;
        }
        if request.own && self.host.boolean("skip_own") {
            return false;
        }
        let author = kit::text::person_id(&request.author);
        if !self.people.covers(author) || !self.places.scope.covers(&request.room) {
            return false;
        }
        if kit::text::is_dm(&request.room) && !self.host.boolean("dms") {
            return false;
        }
        if text.chars().count() > self.host.integer("longest").clamp(20, 4000) as usize {
            return false;
        }
        if self.host.boolean("skip_junk") && junk(&stripped(text)) {
            return false;
        }
        if self.host.boolean("skip_bots") {
            match self.bots.get(author) {
                Some(true) => return false,
                Some(false) => {}
                None => {
                    // Who wrote it: asked once for each author, then drawn again.
                    if self.probing.insert(author.to_owned()) {
                        let id = request.message.strip_prefix("e:").unwrap_or(&request.message).to_owned();
                        self.ask(method::MESSAGES_GET, json!({ "room": request.room, "message": id }), &format!("get:{}", request.message));
                    }
                    return false;
                }
            }
        }
        true
    }

    fn enqueue(&mut self, job: Job) {
        if self.pending.insert(job.id.clone()) {
            if job.forced {
                self.queue.push_front(job);
            } else {
                self.queue.push_back(job);
            }
        }
        self.arm(50);
    }

    fn arm(&mut self, after_ms: u64) {
        if !self.timer_armed {
            self.timer_armed = true;
            kit::post(method::TIMERS_AFTER, json!({ "interval_ms": after_ms.max(10), "tag": "drain" }));
        }
    }

    /// Sends the next message waiting, when the limits allow it; otherwise
    /// wakes again when they will.
    fn pump(&mut self) {
        if self.out.is_some() || self.queue.is_empty() {
            return;
        }
        let now = kit::now_ms();
        let forced = self.queue.front().is_some_and(|job| job.forced);
        if now < self.paused_until && !forced {
            return self.arm(self.paused_until - now + 50);
        }
        let engine = self.host.string("engine");
        let gap = if engine == "deepl_web" { DEEPL_WEB_GAP_MS } else { 0 };
        if !forced && self.last_sent != 0 && now < self.last_sent + gap {
            return self.arm(self.last_sent + gap - now);
        }
        while self.sent.front().is_some_and(|at| now.saturating_sub(*at) >= 60_000) {
            self.sent.pop_front();
        }
        let most = self.host.integer("per_minute").clamp(1, 120) as usize;
        if !forced && self.sent.len() >= most {
            let wake = self.sent.front().map(|at| at + 60_000 - now).unwrap_or(1000);
            return self.arm(wake + 50);
        }
        let Some(job) = self.queue.pop_front() else { return };
        let (masked, tokens) = mask(&job.text);
        let to = self.target();
        let request = match engine.as_str() {
            "deepl_web" => deepl_web(&masked, &to),
            "deepl_api" => {
                let key = self.host.string("deepl_key");
                if key.trim().is_empty() {
                    self.fail(&job, "no DeepL API key is set");
                    return self.pump();
                }
                deepl_api(&masked, &to, &key)
            }
            _ => google(&masked, &to),
        };
        self.sent.push_back(now);
        self.last_sent = now;
        let tag = format!("t:{}", job.id);
        self.out = Some((job, tokens));
        self.ask(method::HTTP_FETCH, &request, &tag);
    }

    /// A message that got no translation, and why (for the page, and a toast
    /// when the person asked for it).
    fn fail(&mut self, job: &Job, why: &str) {
        self.pending.remove(&job.id);
        self.problem = why.to_owned();
        remember(&mut self.left, &mut self.left_order, job.id.clone(), job.text.clone());
        if job.forced {
            ui::toast(&format!("Couldn't translate: {why}"));
        }
    }

    fn finished(&mut self, tag: &str, answer: HostReturn) {
        let id = tag.strip_prefix("t:").unwrap_or(tag);
        let Some((job, tokens)) = self.out.take().filter(|(job, _)| job.id == id) else { return };
        let confidence = f64::from(self.host.number("confidence").clamp(0.0, 100.0) as f32) / 100.0;
        match kit::body_text(answer) {
            Ok((200, body)) => match read_answer(&body) {
                Some(found) if !found.text.trim().is_empty() => {
                    self.problem.clear();
                    self.took(job, tokens, found, confidence);
                }
                _ => self.fail(&job, "the service's answer couldn't be read"),
            },
            Ok((429 | 503, _)) => {
                // Slow down: the message waits, and the queue rests a minute.
                self.paused_until = kit::now_ms() + PAUSE_MS;
                self.problem = "the service asked for a pause; waiting a minute".to_owned();
                self.queue.push_front(job);
                self.arm(PAUSE_MS + 50);
                return;
            }
            Ok((403 | 401, _)) if self.host.string("engine") == "deepl_api" => self.fail(&job, "DeepL refused the API key"),
            Ok((status, _)) => self.fail(&job, &format!("the service answered {status}")),
            Err(why) => self.fail(&job, &why),
        }
        self.pump();
    }

    fn took(&mut self, job: Job, tokens: Vec<String>, found: Answer, confidence: f64) {
        self.pending.remove(&job.id);
        let translated = unmask(&found.text, &tokens);
        let target = self.target();
        if !job.forced {
            let too_unsure = self.host.string("engine") == "google" && found.confidence.is_some_and(|sure| sure < confidence);
            let list = self.excluded();
            let language_out = if self.host.string("language_filter") == "only" { !list.is_empty() && !listed(&list, &found.from) } else { listed(&list, &found.from) };
            let same = found.from == target || translated.trim() == job.text.trim() || same_words(&job.text, &translated);
            if too_unsure || language_out || same {
                remember(&mut self.left, &mut self.left_order, job.id, job.text);
                return;
            }
        }
        remember(&mut self.kept, &mut self.order, job.id, Kept { original: job.text, translated, from: found.from });
        kit::redecorate();
    }

    /// A call whose answer may come now or in a later batch; either way it
    /// reaches [`Self::reply`].
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        if tag.starts_with("t:") {
            return self.finished(&tag, answer);
        }
        let HostReturn::Ok(value) = answer else {
            if let Some(id) = tag.strip_prefix("menu:") {
                let _ = id;
                ui::toast("Couldn't translate: the message isn't on screen any more");
            }
            return;
        };
        if tag.starts_with("get:") {
            if let Ok(message) = yapfast_pdk::json::from_value::<yapfast_pdk::event::MessageView>(value) {
                self.note_bot(&message);
                kit::redecorate();
            }
        } else if let Some(id) = tag.strip_prefix("menu:")
            && let Some(body) = value["body"].as_str().filter(|body| !body.trim().is_empty())
        {
            self.left.remove(id);
            self.enqueue(Job { id: id.to_owned(), text: body.to_owned(), forced: true });
        }
    }

    // -- the page ---------------------------------------------------------

    fn page(&mut self) {
        let mut rows = vec![ui::row([ui::toned(ui::icon_text("lock", "Every message you read is sent to the translation service you pick. Turn Automatic translation off to translate only from a message's menu."), "warning")])];
        rows.extend(kit::form::sections(AUTO));
        rows.extend(kit::form::sections(LIMITS));
        rows.extend(self.language_rows());
        rows.extend(kit::form::sections(SHOW));
        rows.extend(self.places.rows("Where to translate."));
        rows.extend(self.people.rows("Whose messages to translate."));
        let minute = {
            let now = kit::now_ms();
            self.sent.iter().filter(|at| now.saturating_sub(**at) < 60_000).count()
        };
        let mut status = vec![ui::row([ui::muted(&format!("{} translations kept, {} waiting, {} requests in the last minute", self.kept.len(), self.queue.len(), minute))])];
        if !self.problem.is_empty() {
            status.push(ui::row([ui::toned(ui::icon_text("close", &format!("Last problem: {}", self.problem)), "warning")]));
        }
        status.push(ui::row([ui::setting("Forget translations", "They are kept in memory only, and are asked for again when a message is drawn.", ui::small(ui::secondary("clear", "Forget")))]));
        rows.extend(ui::group("Status", status));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn language_rows(&mut self) -> Vec<Value> {
        let current = self.target();
        let options = options(&self.find, &current);
        let names: Vec<&str> = options.iter().map(|(_, name)| name.as_str()).collect();
        let chosen = options.iter().find(|(code, _)| code.eq_ignore_ascii_case(&current)).map(|(_, name)| name.as_str()).unwrap_or_default();
        let mut rows = ui::group(
            "Languages",
            [
                ui::row([ui::input("lang.find", "Search languages", &self.find)]),
                ui::row([ui::setting("Language to translate into", "", ui::dropdown("lang.target", "", &names, chosen))]),
            ],
        );
        rows.push(ui::row([ui::settings_form(&["language_filter"])]));
        let mut listed_rows = Vec::new();
        for code in self.excluded() {
            let name = languages::name(&code);
            listed_rows.push(ui::row([ui::grid(2, [ui::text(&name), ui::small(ui::secondary(&format!("rm.{code}"), "Remove"))])]));
        }
        if listed_rows.is_empty() {
            listed_rows.push(ui::row([ui::muted(if self.host.string("language_filter") == "only" { "None yet, so every language is translated." } else { "None yet, so no language is left out." })]));
        }
        let mut add: Vec<&str> = vec![ADD_LANGUAGE];
        add.extend(options.iter().take(SHOWN - 1).map(|(_, name)| name.as_str()));
        listed_rows.push(ui::row([ui::setting("Add a language", "Search above to narrow the list.", ui::dropdown("lang.add", "", &add, ADD_LANGUAGE))]));
        rows.extend(ui::group("Languages listed", listed_rows));
        rows
    }

    fn page_input(&mut self, id: &str, value: &str) {
        if id == "#opened" {
            self.places.refresh(&mut self.host);
            self.people.refresh(&mut self.host);
        } else if id == "lang.find" {
            self.find = value.to_owned();
        } else if id == "lang.target" {
            let Some(code) = code_of(value) else { return };
            self.host.set("target_language", code);
            self.forget_all();
            kit::redecorate();
        } else if id == "lang.add" {
            let Some(code) = code_of(value) else { return };
            let mut list = self.excluded();
            if !list.iter().any(|known| known.eq_ignore_ascii_case(code)) {
                list.push(code.to_owned());
                self.set_excluded(list);
                self.left.clear();
                self.left_order.clear();
                kit::redecorate();
            }
        } else if let Some(code) = id.strip_prefix("rm.") {
            let mut list = self.excluded();
            list.retain(|known| known != code);
            self.set_excluded(list);
            self.left.clear();
            self.left_order.clear();
            kit::redecorate();
        } else if id == "clear" {
            self.forget_all();
            self.queue.clear();
            self.pending.clear();
            kit::redecorate();
            ui::toast("Forgot the translations");
        } else {
            let changed = self.places.input(&mut self.host, id, value) || self.people.input(&mut self.host, id, value);
            if changed {
                kit::redecorate();
            }
            if !(changed | self.places.take_redraw() | self.people.take_redraw()) {
                return;
            }
        }
        self.page();
    }
}

/// The languages a dropdown offers: those whose name or code holds `find`, the
/// current one first when the search left it out, at most [`SHOWN`].
pub fn options(find: &str, current: &str) -> Vec<(String, String)> {
    let find = find.trim().to_lowercase();
    let mut shown: Vec<(String, String)> = languages::LANGUAGES
        .iter()
        .filter(|(code, name)| find.is_empty() || name.to_lowercase().contains(&find) || code.to_lowercase() == find)
        .map(|(code, name)| ((*code).to_owned(), (*name).to_owned()))
        .collect();
    if !current.is_empty() && !shown.iter().any(|(code, _)| code.eq_ignore_ascii_case(current)) {
        shown.insert(0, (current.to_owned(), languages::name(current)));
    }
    shown.truncate(SHOWN);
    shown
}

fn code_of(name: &str) -> Option<&'static str> {
    languages::LANGUAGES.iter().find(|(_, known)| *known == name).map(|(code, _)| *code)
}

impl Decorate for MessageTranslate {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if let Some(kept) = self.kept.get(&request.message) {
            if kept.original == request.body {
                let mut rows = vec![ui::row([ui::icon_muted("translate", &kept.translated)])];
                if self.host.string("show_original") == "both" {
                    rows.push(ui::row([ui::small(ui::muted(&request.body))]));
                }
                if self.host.boolean("show_indicator") {
                    rows.push(ui::row([ui::small(ui::muted(&format!("translated from {}", languages::name(&kept.from))))]));
                }
                return Decoration::card(ui::tree(rows)).into_answer();
            }
            // Edited: the translation is of words it no longer has.
            self.kept.remove(&request.message);
            self.order.retain(|id| *id != request.message);
        }
        if self.eligible(&request) {
            self.enqueue(Job { id: request.message, text: request.body, forced: false });
        }
        None
    }
}

impl Plugin for MessageTranslate {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.places = scope::Picker::default().labels(scope::Labels { mode: "Where it translates".into(), ..scope::Labels::default() });
        self.people = people::Picker::default().labels(people::Labels { mode: "Whose messages".into(), list: "People".into(), ..people::Labels::default() });
        self.places.load(&self.host);
        self.people.load(&self.host);
        self.excluded();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = answers.touched();
        for (tag, answer) in &answers.replies {
            redraw |= self.places.answered(tag, answer) | self.people.answered(tag, answer);
        }
        if answers.touched() {
            // A changed setting changes what is worth translating.
            self.left.clear();
            self.left_order.clear();
            kit::redecorate();
        }
        for (tag, answer) in answers.replies {
            self.reply(tag, answer);
        }
        if redraw {
            self.page();
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "drain" {
            self.timer_armed = false;
            self.pump();
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => self.room = event.room().unwrap_or_default().to_owned(),
            Event::MessageCreate(_) => {
                if let Some(message) = event.message() {
                    self.note_bot(&message);
                    let name = message.author.display_name.clone().unwrap_or_else(|| message.author.name.clone());
                    self.people.seen(&message.author.id, &name, message.author.avatar.as_deref().unwrap_or_default());
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => match action.as_str() {
                "translate" => {
                    let id = target.strip_prefix("e:").unwrap_or(&target).to_owned();
                    let room = self.room.clone();
                    self.ask(method::MESSAGES_GET, json!({ "room": room, "message": id }), &format!("menu:{target}"));
                }
                "forget" => {
                    self.kept.remove(&target);
                    self.order.retain(|id| *id != target);
                    // Not translated again by itself.
                    remember(&mut self.left, &mut self.left_order, target, String::from("\u{0}"));
                    kit::redecorate();
                }
                "person" => {
                    let id = kit::text::discord_id(&target).unwrap_or(&target).to_owned();
                    let name = self.people.people.people.iter().find(|person| person.id == id).map(|person| person.name.clone()).filter(|name| !name.is_empty());
                    let added = self.people.add_from_menu(&mut self.host, &id, "");
                    if !added {
                        self.people.remove(&mut self.host, &id);
                    }
                    let name = name.or_else(|| self.people.people.people.iter().find(|person| person.id == id).map(|person| person.name.clone()).filter(|name| !name.is_empty())).unwrap_or_else(|| "They are".to_owned());
                    let only = self.people.people.allow;
                    ui::toast(&match (added, only) {
                        (true, true) => format!("{name}: messages are translated now"),
                        (true, false) => format!("{name}: messages are left as written now"),
                        (false, true) => format!("{name}: messages are left as written now"),
                        (false, false) => format!("{name}: messages are translated now"),
                    });
                    self.left.clear();
                    self.left_order.clear();
                    kit::redecorate();
                    self.page();
                }
                "place" => {
                    let before = self.places.scope.covers(&target);
                    let name = self.places.candidate("channels", &target).map(|named| named.name).unwrap_or_else(|| "this conversation".to_owned());
                    // The channel goes on or off the list, which flips it in either mode.
                    let channels = &mut self.places.scope.channels;
                    if channels.iter().any(|channel| channel.id == target) {
                        channels.retain(|channel| channel.id != target);
                    } else {
                        channels.push(scope::Named { id: target.clone(), name, icon: String::new() });
                    }
                    self.host.put(self.places.name(), &self.places.scope);
                    if self.places.scope.covers(&target) == before {
                        ui::toast("Its server is on the list, which decides this one: change it in the plugin's settings");
                    } else if before {
                        ui::toast("Messages here are left as written now");
                    } else {
                        ui::toast("Messages here are translated now");
                    }
                    self.left.clear();
                    self.left_order.clear();
                    kit::redecorate();
                    self.page();
                }
                _ => {}
            },
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => self.page_input(&id, &value),
            _ => {}
        }
    }
}

yapfast_plugin!(MessageTranslate);
kit::export!(decorate: MessageTranslate);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_masked_and_comes_back() {
        let text = "hola https://a.b/c `code here` @bob :joy: ||secret|| adios";
        let (masked, tokens) = mask(text);
        assert_eq!(masked, "hola [ZZZATMK0] [ZZZATMK1] [ZZZATMK2] [ZZZATMK3] [ZZZATMK4] adios");
        assert_eq!(unmask(&masked, &tokens), text);
        // A service that spaced, re-cased and re-bracketed the markers.
        assert_eq!(unmask("hello [ zzzatmk0 ] and 【ZZZATMK1】 end", &["X".into(), "Y".into()]), "hello X and Y end");
        assert_eq!(stripped("look https://a.b now"), "look   now");
    }

    #[test]
    fn junk_is_not_sent() {
        for text in ["lol", "tbh!", "hmmm", "aaaaa", "x", "1d6", "deadbeefcafe0123", "---", "ab ab ab", "😀😀"] {
            assert!(junk(text), "{text}");
        }
        for text in ["bonjour le monde", "你好", "ich habe Hunger"] {
            assert!(!junk(text), "{text}");
        }
    }

    #[test]
    fn a_translation_that_says_the_same_is_left_out() {
        assert!(same_words("hello world", "hello world!"));
        assert!(same_words("ok hello", "hello"));
        assert!(!same_words("bonjour le monde", "hello the world"));
    }

    #[test]
    fn requests_and_answers() {
        assert!(google("a b", "fr").url.contains("tl=fr"));
        assert_eq!(deepl_api("x", "en", "k:fx").url, "https://api-free.deepl.com/v2/translate");
        assert_eq!(deepl_api("x", "en", "k").url, "https://api.deepl.com/v2/translate");
        assert_eq!(deepl_web("x", "de").url, "https://oneshot-free.www.deepl.com/v1/translate");
        let answer = read_answer(r#"{"sentences":[{"trans":"hello "},{"trans":"world"}],"src":"FR","confidence":0.9}"#).unwrap();
        assert_eq!(answer, Answer { text: "hello world".into(), from: "fr".into(), confidence: Some(0.9) });
        assert_eq!(read_answer(r#"{"translations":[{"detected_source_language":"DE","text":"hi"}]}"#).unwrap().from, "de");
        assert!(read_answer("nope").is_none());
    }

    #[test]
    fn languages_match_their_family() {
        let list = vec!["en".to_owned(), "zh-CN".to_owned()];
        assert!(listed(&list, "en-GB") && listed(&list, "zh-cn") && !listed(&list, "zh-tw") && !listed(&list, "fr"));
    }

    #[test]
    fn the_dropdown_is_searched() {
        assert_eq!(options("", "en").len(), SHOWN);
        let found = options("span", "en");
        assert_eq!(found[0].0, "en");
        assert!(found.iter().any(|(code, _)| code == "es"));
        assert_eq!(code_of("French"), Some("fr"));
    }

    #[test]
    fn every_setting_has_a_section() {
        let all: Vec<(&str, &[&str])> = AUTO.iter().chain(LIMITS).chain(SHOW).copied().collect();
        let missing = kit::form::missing(MANIFEST, &all);
        assert!(missing.iter().all(|key| OWN.contains(&key.as_str())), "{missing:?}");
    }
}
