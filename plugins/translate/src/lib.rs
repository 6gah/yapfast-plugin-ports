//! Translate: messages and drafts, through Google Translate or DeepL.
//!
//! Re-implemented from the behaviour of Vencord's Translate (GPL-3.0) and
//! BetterDiscord's Translator; no code of either is used. Google's is the
//! keyless `translate_a/single` endpoint Vencord uses; DeepL's is its v2 API
//! with the person's own key. A translation is kept by message, so the row's
//! decoration shows it once Yapfast asks about the row again.

use std::collections::BTreeMap;

use kit::{Decorate, DecorateRequest, Decoration, Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

pub mod languages;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The settings page: captions over the manifest form, as the original groups them.
const SECTIONS: &[(&str, &[&str])] = &[("Service", &["service", "deepl_key", "kagi_session", "backup"]), ("Received messages", &["show", "original", "hover_button"]), ("Your messages", &["button", "send_original", "spoiler_original", "exceptions", "prefixes"])];
/// The Languages section, between Service and Received messages: each a
/// language-code setting the page draws as a searchable dropdown (a manifest
/// select holds 32 options, and there are 133 languages). (key, label,
/// description, whether Detect language is offered.)
const LANGUAGE_KEYS: &[(&str, &str, &str, bool)] = &[
    ("from", "Language incoming messages are translated from", "", true),
    ("to", "Language incoming messages are translated to", "", false),
    ("draft_from", "Language your messages are translated from", "", true),
    ("draft_to", "Language your messages are translated to", "", false),
];
/// The most languages a dropdown offers at once (Yapfast draws 64).
const SHOWN: usize = 64;
/// What the source dropdowns call `auto`.
const DETECT: &str = "Detect language";

/// The languages a dropdown offers: those whose name or code holds `find`
/// (any case), in the original's order, the current one always among them
/// (first when the search left it out), at most [`SHOWN`]. (code, name).
pub fn language_options(auto: bool, find: &str, current: &str) -> Vec<(String, String)> {
    let find = find.trim().to_lowercase();
    let all = auto.then_some(("auto", DETECT)).into_iter().chain(languages::LANGUAGES.iter().copied());
    let mut shown: Vec<(String, String)> = all
        .filter(|(code, name)| find.is_empty() || name.to_lowercase().contains(&find) || code.to_lowercase() == find)
        .map(|(code, name)| (code.to_owned(), name.to_owned()))
        .collect();
    if !current.is_empty() && !shown.iter().any(|(code, _)| code.eq_ignore_ascii_case(current)) {
        let name = if current == "auto" { DETECT.to_owned() } else { languages::name(current) };
        shown.insert(0, (current.to_owned(), name));
    }
    shown.truncate(SHOWN);
    shown
}

/// The code of a dropdown's chosen name.
fn language_code(auto: bool, name: &str) -> Option<&'static str> {
    if auto && name == DETECT {
        return Some("auto");
    }
    languages::LANGUAGES.iter().find(|(_, known)| *known == name).map(|(code, _)| *code)
}

/// Translations kept for decorations.
const KEPT: usize = 500;

#[derive(Default)]
struct Translate {
    host: Host,
    room: String,
    /// The settings page's language search.
    find: String,
    /// What each request asked to translate, by its tag.
    sources: std::collections::HashMap<String, Asked>,
}

/// One request: what was written, what went to the service, and how.
#[derive(Clone, Debug, Default)]
struct Asked {
    /// The text as written (after a language prefix came off).
    original: String,
    /// The text sent, with excepted words as `{{n}}`.
    sent: String,
    excepts: Vec<String>,
    from: String,
    to: String,
    service: String,
}

/// What a translation is for, carried in the call's tag.
#[derive(Clone, Debug, PartialEq)]
pub enum Purpose {
    Message(String),
    Draft(String),
    Text,
}

impl Purpose {
    fn tag(&self) -> String {
        match self {
            Purpose::Message(id) => format!("message:{id}"),
            Purpose::Draft(room) => format!("draft:{room}"),
            Purpose::Text => "text".into(),
        }
    }

    fn read(tag: &str) -> Option<Purpose> {
        if let Some(id) = tag.strip_prefix("message:") {
            return Some(Purpose::Message(id.into()));
        }
        if let Some(room) = tag.strip_prefix("draft:") {
            return Some(Purpose::Draft(room.into()));
        }
        (tag == "text").then_some(Purpose::Text)
    }
}

/// Google's request for `text`.
pub fn google(text: &str, from: &str, to: &str) -> HttpRequest {
    HttpRequest::get(format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl={}&tl={}&dt=t&dj=1&source=input&q={}",
        kit::text::url_encode(from),
        kit::text::url_encode(to),
        kit::text::url_encode(text)
    ))
}

/// DeepL's request for `text`; a key ending in `:fx` is the free API's.
pub fn deepl(text: &str, from: &str, to: &str, key: &str) -> HttpRequest {
    deepl_at(text, from, to, key, if key.trim().ends_with(":fx") { "api-free.deepl.com" } else { "api.deepl.com" })
}

/// DeepL's request at `host`: Pro's api.deepl.com or Free's api-free.deepl.com.
pub fn deepl_at(text: &str, from: &str, to: &str, key: &str, host: &str) -> HttpRequest {
    let mut body = format!("text={}&target_lang={}", kit::text::url_encode(text), kit::text::url_encode(&to.to_uppercase()));
    if from != "auto" && !from.is_empty() {
        body.push_str(&format!("&source_lang={}", kit::text::url_encode(&from.to_uppercase())));
    }
    HttpRequest::post(format!("https://{host}/v2/translate"))
        .with_header("Authorization", format!("DeepL-Auth-Key {}", key.trim()))
        .with_header("Content-Type", "application/x-www-form-urlencoded")
        .with_body(body)
}

/// Kagi Translate's request, with the person's session token as Vencord sends it.
pub fn kagi(text: &str, from: &str, to: &str, session: &str) -> HttpRequest {
    let from = if from.is_empty() { "auto" } else { from };
    HttpRequest::post("https://translate.kagi.com/api/translate")
        .with_header("Content-Type", "application/json")
        .with_header("Cookie", format!("kagi_session={}", session.trim()))
        .with_body(json!({ "text": text, "from": from, "to": to, "model": "standard" }).to_string())
}

/// Words starting with one of `prefixes` swapped for `{{n}}`, so the service
/// leaves them alone (BetterDiscord Translator's exceptions).
pub fn protect(text: &str, prefixes: &[String]) -> (String, Vec<String>) {
    let mut excepts = Vec::new();
    if prefixes.is_empty() {
        return (text.to_owned(), excepts);
    }
    let words: Vec<String> = text
        .split(' ')
        .map(|word| {
            if prefixes.iter().any(|prefix| !word.is_empty() && word.starts_with(prefix.as_str())) {
                excepts.push(word.to_owned());
                format!("{{{{{}}}}}", excepts.len() - 1)
            } else {
                word.to_owned()
            }
        })
        .collect();
    (words.join(" "), excepts)
}

/// The excepted words back in a translation, each without its prefix.
pub fn restore(text: &str, excepts: &[String], prefixes: &[String]) -> String {
    let mut out = text.to_owned();
    for (n, word) in excepts.iter().enumerate() {
        let bare = prefixes.iter().find_map(|prefix| word.strip_prefix(prefix.as_str())).unwrap_or(word);
        let mark = format!("{{{{{n}}}}}");
        // Services sometimes put spaces inside the braces or use fullwidth ones.
        let found = [mark.clone(), format!("{{{{ {n} }}}}"), format!("｛｛{n}｝｝")].into_iter().find(|m| out.contains(m.as_str()));
        match found {
            Some(m) => out = out.replacen(&m, bare, 1),
            None => {
                out.push(' ');
                out.push_str(bare);
            }
        }
    }
    out
}

/// A translation of your message with the original under it, as
/// BetterDiscord's Translator sends it: an italic quote, or a spoiler.
pub fn with_original(translation: &str, original: &str, spoiler: bool) -> String {
    if spoiler {
        format!("{translation}\n\n||{original}||")
    } else {
        let quoted = format!("\n\n> *{}*", original.split('\n').collect::<Vec<_>>().join("*\n> *"));
        format!("{translation}{}", quoted.replace("> **\n", "> \n"))
    }
}

/// `draft` with a language prefix ($fr) taken off, and that language.
pub fn language_prefix(draft: &str, prefixes: &[(String, String)]) -> Option<(String, String)> {
    let trimmed = draft.trim();
    prefixes
        .iter()
        .filter(|(prefix, language)| !prefix.is_empty() && !language.is_empty())
        .find(|(prefix, _)| trimmed.starts_with(prefix.as_str()))
        .map(|(prefix, language)| (trimmed[prefix.len()..].trim().to_owned(), language.clone()))
}

/// The translation and the language it was from, out of any service's answer.
pub fn read_answer(body: &str) -> Option<(String, String)> {
    let value: Value = yapfast_pdk::json::from_str(body).ok()?;
    if let Some(text) = value["translation"].as_str() {
        let from = value["detected_language"]["iso"].as_str().or(value["detected_language"]["label"].as_str()).unwrap_or("?");
        return Some((text.to_owned(), from.to_owned()));
    }
    if let Some(sentences) = value["sentences"].as_array() {
        let text: String = sentences.iter().filter_map(|s| s["trans"].as_str()).collect();
        return Some((text, value["src"].as_str().unwrap_or("?").to_owned()));
    }
    let first = &value["translations"][0];
    Some((first["text"].as_str()?.to_owned(), first["detected_source_language"].as_str().unwrap_or("?").to_lowercase()))
}

impl Translate {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    /// The exception prefixes (words starting with them aren't translated).
    fn exceptions(&self) -> Vec<String> {
        self.host.rows("exceptions").iter().map(|row| kit::field(row, "prefix")).filter(|prefix| !prefix.is_empty()).collect()
    }

    fn request(&mut self, text: &str, to: &str, purpose: Purpose) {
        let from = match purpose {
            Purpose::Draft(_) => self.host.string("draft_from"),
            _ => self.host.string("from"),
        };
        let (sent, excepts) = protect(text, &self.exceptions());
        let asked = Asked { original: text.to_owned(), sent, excepts, from, to: languages::code(to), service: self.host.string("service") };
        self.send(asked, purpose);
    }

    /// Sends `asked` to its service; `false` when that service can't be asked.
    fn send(&mut self, asked: Asked, purpose: Purpose) -> bool {
        if asked.original.trim().is_empty() {
            return false;
        }
        let from = languages::code(&asked.from);
        let request = match asked.service.as_str() {
            "deepl" | "deepl_pro" => {
                let key = self.host.string("deepl_key");
                if key.trim().is_empty() {
                    ui::toast("Add your DeepL API key in the plugin's settings to translate");
                    return false;
                }
                if asked.service == "deepl_pro" {
                    deepl_at(&asked.sent, &from, &asked.to, &key, "api.deepl.com")
                } else {
                    deepl(&asked.sent, &from, &asked.to, &key)
                }
            }
            "kagi" => {
                let session = self.host.string("kagi_session");
                if session.trim().is_empty() {
                    ui::toast("Add your Kagi session token in the plugin's settings to translate");
                    return false;
                }
                kagi(&asked.sent, &from, &asked.to, &session)
            }
            _ => google(&asked.sent, &from, &asked.to),
        };
        let tag = purpose.tag();
        self.sources.insert(tag.clone(), asked);
        self.ask(method::HTTP_FETCH, &request, &tag);
        true
    }

    /// After a failed translation: the backup service, once. `true` when it was asked.
    fn try_backup(&mut self, tag: &str, purpose: &Purpose) -> bool {
        let backup = self.host.string("backup");
        let Some(mut again) = self.sources.get(tag).cloned() else { return false };
        if backup.is_empty() || backup == "none" || backup == again.service {
            return false;
        }
        again.service = backup;
        self.send(again, purpose.clone())
    }

    fn translated(&mut self, purpose: Purpose, text: String, from: String) {
        let asked = self.sources.get(&purpose.tag()).cloned().unwrap_or_default();
        let text = restore(&text, &asked.excepts, &self.exceptions());
        match purpose {
            Purpose::Draft(room) => {
                let body = if self.host.boolean("send_original") {
                    with_original(&text, &asked.original, self.host.boolean("spoiler_original"))
                } else {
                    text
                };
                kit::post(method::COMPOSER_SET_DRAFT, json!({ "room": room, "body": body }));
            }
            Purpose::Message(id) => {
                let mut kept: BTreeMap<String, (String, String)> = self.host.get("kept").unwrap_or_default();
                kept.insert(id.clone(), (text.clone(), from.clone()));
                while kept.len() > KEPT {
                    let first = kept.keys().next().cloned();
                    if let Some(first) = first {
                        kept.remove(&first);
                    }
                }
                self.host.put("kept", &kept);
                // The row shows it now, not when it is next asked about.
                kit::redecorate();
                if self.host.string("show") != "line" {
                    self.dialog(&text, &from, &asked.to, &asked.original);
                }
            }
            Purpose::Text => {
                self.dialog(&text, &from, &asked.to, &asked.original);
            }
        }
    }

    /// `to` is the language that was asked for (a command's `to` can differ from the setting).
    fn dialog(&self, text: &str, from: &str, to: &str, original: &str) {
        let mut rows = vec![
            ui::row([ui::title("Translation")]),
            ui::row([ui::muted(&format!("Translated from {} into {}", languages::name(from), languages::name(to)))]),
            ui::card([ui::text(text)]),
        ];
        if self.host.boolean("original") && !original.is_empty() {
            rows.extend(ui::group("Original", [ui::row([ui::muted(original)])]));
        }
        ui::dialog(ui::tree(rows));
    }

    /// The settings page: the manifest form in sections, with the Languages
    /// section's searchable dropdowns after Service.
    fn page(&self) {
        let mut rows = kit::form::sections(&SECTIONS[..1]);
        let mut languages = vec![ui::row([ui::input("lang.find", "Search languages", &self.find)])];
        for (key, label, description, auto) in LANGUAGE_KEYS {
            let current = self.host.string(key);
            let options = language_options(*auto, &self.find, &current);
            let names: Vec<&str> = options.iter().map(|(_, name)| name.as_str()).collect();
            let chosen = options.iter().find(|(code, _)| code.eq_ignore_ascii_case(&current)).map(|(_, name)| name.as_str()).unwrap_or_default();
            languages.push(ui::row([ui::setting(label, description, ui::dropdown(&format!("lang.{key}"), "", &names, chosen))]));
        }
        rows.extend(ui::group("Languages", languages));
        rows.extend(kit::form::sections(&SECTIONS[1..]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// A widget of the settings page was used.
    fn page_input(&mut self, id: &str, value: &str) {
        if id == "lang.find" {
            self.find = value.to_owned();
        } else if let Some(key) = id.strip_prefix("lang.")
            && let Some((key, _, _, auto)) = LANGUAGE_KEYS.iter().find(|(known, ..)| *known == key)
        {
            let Some(code) = language_code(*auto, value) else { return };
            self.host.set(key, code);
            self.draw();
        } else if id != "#opened" {
            return;
        }
        self.page();
    }

    fn draw(&self) {
        if self.host.boolean("button") {
            let to = languages::name(&self.host.string("draft_to"));
            ui::set_slot("composer", ui::tree([ui::row([ui::icon_button("draft", "translate", &format!("Translate my draft into {to}"))])]));
        } else {
            ui::clear_slot("composer");
        }
        if self.host.boolean("hover_button") {
            ui::set_slot("message.actions", ui::tree([ui::row([ui::icon_button("translate", "translate", "Translate")])]));
        } else {
            ui::clear_slot("message.actions");
        }
    }
}

impl Decorate for Translate {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if self.host.string("show") == "dialog" {
            return None;
        }
        let kept: BTreeMap<String, (String, String)> = self.host.get("kept").unwrap_or_default();
        let (text, from) = kept.get(&request.message)?;
        // As Vencord's accessory under the message: the text, then where it came from.
        Decoration::annotation(format!("{text} (translated from {})", languages::name(from)), "muted").into_answer()
    }
}

impl Translate {
    /// A call whose answer may come now or in a later batch; either way it
    /// reaches [`Self::reply`].
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        if let Some(id) = tag.strip_prefix("get:") {
            if let HostReturn::Ok(message) = answer
                && message["body"].as_str().is_some_and(|body| !body.trim().is_empty())
            {
                let body = message["body"].as_str().unwrap_or_default().to_owned();
                let to = self.host.string("to");
                self.request(&body, &to, Purpose::Message(id.to_owned()));
            } else {
                ui::toast("Couldn't translate: the message isn't on screen any more");
            }
            return;
        }
        if let Some(room) = tag.strip_prefix("draftget:") {
            if let HostReturn::Ok(Value::String(draft)) = answer {
                let prefixes: Vec<(String, String)> =
                    self.host.rows("prefixes").iter().map(|row| (kit::field(row, "prefix"), kit::field(row, "language"))).collect();
                let (draft, to) = language_prefix(&draft, &prefixes).unwrap_or_else(|| (draft, self.host.string("draft_to")));
                self.request(&draft, &to, Purpose::Draft(room.to_owned()));
            }
            return;
        }
        let Some(purpose) = Purpose::read(&tag) else { return };
        let failed = match kit::body_text(answer) {
            Ok((200, body)) => match read_answer(&body) {
                Some((text, from)) => {
                    self.translated(purpose, text, from);
                    return;
                }
                None => "the service's answer couldn't be read".to_owned(),
            },
            Ok((401, _)) if self.sources.get(&tag).is_some_and(|asked| asked.service == "kagi") => {
                "invalid or expired Kagi session token".to_owned()
            }
            Ok((403, _)) if self.sources.get(&tag).is_some_and(|asked| asked.service.starts_with("deepl")) => {
                "invalid DeepL API key or version".to_owned()
            }
            Ok((status, _)) => format!("the service answered {status}"),
            Err(why) => why.to_string(),
        };
        let backup = self.host.string("backup");
        let first = self.sources.get(&tag).is_some_and(|asked| asked.service != backup);
        if first && self.try_backup(&tag, &purpose) {
            return;
        }
        ui::toast(&format!("Couldn't translate: {failed}"));
    }
}

impl Plugin for Translate {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.page();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw();
            self.page();
        }
        for (tag, answer) in answers.replies {
            self.reply(tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let text = command.required_string("text")?.to_owned();
        let to = command.string("to").map(str::to_owned).unwrap_or_else(|| self.host.string("to"));
        self.request(&text, &to, Purpose::Text);
        Ok(Reply::None)
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "translate" => {
                let id = target.strip_prefix("e:").unwrap_or(&target).to_owned();
                let room = self.open_room();
                self.ask(method::MESSAGES_GET, json!({ "room": room, "message": id }), &format!("get:{id}"));
            }
            Input::Widget { slot, id, subject, .. } if slot == "message.actions" && id == "translate" => {
                let id = subject.strip_prefix("e:").unwrap_or(&subject).to_owned();
                let room = self.open_room();
                self.ask(method::MESSAGES_GET, json!({ "room": room, "message": id }), &format!("get:{id}"));
            }
            Input::Widget { slot, id, subject, .. } if slot == "composer" && id == "draft" => {
                self.ask(method::COMPOSER_GET_DRAFT, json!({ "room": subject }), &format!("draftget:{subject}"));
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => self.page_input(&id, &value),
            Input::Keybind { action } if action == "draft" => {
                let room = self.open_room();
                self.ask(method::COMPOSER_GET_DRAFT, json!({ "room": room }), &format!("draftget:{room}"));
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Translate);
kit::export!(decorate: Translate);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_and_answers() {
        let request = google("bonjour le monde", "auto", "en");
        assert!(request.url.ends_with("&q=bonjour%20le%20monde"));
        let request = deepl("hallo", "auto", "en", "k:fx");
        assert_eq!(request.url, "https://api-free.deepl.com/v2/translate");
        assert_eq!(String::from_utf8(request.body().unwrap()).unwrap(), "text=hallo&target_lang=EN");
        assert_eq!(read_answer(r#"{"sentences":[{"trans":"hello ","orig":"bonjour "},{"trans":"world"}],"src":"fr"}"#), Some(("hello world".into(), "fr".into())));
        assert_eq!(read_answer(r#"{"translations":[{"detected_source_language":"DE","text":"hello"}]}"#), Some(("hello".into(), "de".into())));
        assert_eq!(read_answer(r#"{"translation":"hi","detected_language":{"iso":"fr","label":"French"}}"#), Some(("hi".into(), "fr".into())));
        assert_eq!(deepl_at("x", "auto", "en", "k", "api.deepl.com").url, "https://api.deepl.com/v2/translate");
        assert!(format!("{:?}", kagi("x", "", "de", "tok").headers).contains("kagi_session=tok"));
    }

    #[test]
    fn exceptions_prefixes_and_the_original() {
        let bang = vec!["!".to_owned()];
        assert_eq!(protect("hi !bob and !x", &bang), ("hi {{0}} and {{1}}".into(), vec!["!bob".into(), "!x".into()]));
        assert_eq!(restore("salut {{0}} et { {1} }", &["!bob".into(), "!x".into()], &bang), "salut bob et { {1} } x");
        assert_eq!(restore("salut ｛｛0｝｝", &["!bob".into()], &bang), "salut bob");
        let prefixes = vec![("$fr".to_owned(), "fr".to_owned())];
        assert_eq!(language_prefix(" $fr hello", &prefixes), Some(("hello".into(), "fr".into())));
        assert_eq!(language_prefix("hello", &prefixes), None);
        assert_eq!(with_original("hola", "hi\nthere", false), "hola\n\n> *hi*\n> *there*");
        assert_eq!(with_original("hola", "hi", true), "hola\n\n||hi||");
    }

    #[test]
    fn every_setting_has_a_section() {
        let drawn = |key: &String| key == "after_send" || LANGUAGE_KEYS.iter().any(|(language, ..)| language == key);
        assert!(kit::form::missing(MANIFEST, SECTIONS).iter().all(drawn), "{:?}", kit::form::missing(MANIFEST, SECTIONS));
    }

    #[test]
    fn the_language_dropdowns_are_searched() {
        assert_eq!(language_options(true, "", "auto").len(), SHOWN, "at most what Yapfast draws");
        assert_eq!(language_options(true, "", "auto")[0].1, DETECT);
        let spanish = language_options(false, "span", "en");
        assert_eq!(spanish[0], ("en".to_owned(), "English".to_owned()), "the current one stays first");
        assert!(spanish.iter().any(|(code, _)| code == "es"));
        assert_eq!(language_options(false, "zh-tw", "zh-TW").len(), 1, "a code finds its language");
        assert_eq!(language_code(true, DETECT), Some("auto"));
        assert_eq!(language_code(false, DETECT), None);
        assert_eq!(language_code(false, "French"), Some("fr"));
        let codes = code_pattern();
        assert!(languages::LANGUAGES.iter().all(|(code, _)| codes(code)), "every code passes the setting's pattern");
    }

    /// The manifest's language-code pattern (`[A-Za-z]{2,3}(-[A-Za-z]{2,4})?`)
    /// by hand: 2 or 3 letters, then maybe a dash and 2 to 4 letters.
    fn code_pattern() -> impl Fn(&str) -> bool {
        |code: &str| {
            let (main, rest) = code.split_once('-').map_or((code, None), |(main, rest)| (main, Some(rest)));
            let letters = |part: &str, low: usize, high: usize| (low..=high).contains(&part.len()) && part.chars().all(|c| c.is_ascii_alphabetic());
            letters(main, 2, 3) && rest.is_none_or(|rest| letters(rest, 2, 4))
        }
    }
}
