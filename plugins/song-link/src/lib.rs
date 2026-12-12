//! Song Link: other streaming services for a song link, through song.link.
//!
//! Re-implemented from the behaviour of Equicord's SongLink (GPL-3.0); no code
//! of it is used. A decoration is answered at once, so a link's lookup runs in
//! the background and the row is decorated again when it arrives.

use std::collections::{BTreeMap, HashMap, HashSet};

use kit::{Decorate, DecorateRequest, Decoration, Host, body_text, ui};
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const KEPT: usize = 150;

/// (song.link's key, what the button says).
const SERVICES: &[(&str, &str)] = &[
    ("spotify", "Spotify"), ("appleMusic", "Apple Music"), ("itunes", "iTunes"), ("youtubeMusic", "YouTube Music"),
    ("youtube", "YouTube"), ("tidal", "Tidal"), ("deezer", "Deezer"), ("soundcloud", "SoundCloud"),
    ("amazonMusic", "Amazon Music"), ("pandora", "Pandora"), ("bandcamp", "Bandcamp"), ("audius", "Audius"),
    // Equicord's other providers (Providers.ts), after the port's first twelve.
    ("google", "Google"), ("googleStore", "Google Music"), ("amazonStore", "Amazon Store"), ("napster", "Napster"),
    ("yandex", "Yandex"), ("spinrilla", "Spinrilla"), ("audiomack", "Audiomack"), ("anghami", "Anghami"),
    ("boomplay", "Boomplay"),
];

/// The services with their own "Open in desktop app" switch, as Equicord's
/// `native: true` providers.
const NATIVE: &[&str] = &["spotify", "itunes", "appleMusic"];

/// The setting that shows a service's button: `show_` and song.link's key in
/// snake case (`appleMusic` -> `show_apple_music`), since Yapfast's setting
/// keys are lowercase letters, digits and `_`.
fn setting(key: &str) -> String {
    with_prefix("show_", key)
}

/// A service's own "Open in desktop app" setting (`native_apple_music`).
fn native_setting(key: &str) -> String {
    with_prefix("native_", key)
}

fn with_prefix(prefix: &str, key: &str) -> String {
    let mut out = String::from(prefix);
    for c in key.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Found {
    pub title: String,
    pub artist: String,
    /// (service key, address, the desktop app's address).
    pub links: Vec<(String, String, String)>,
}

/// The music links in a message the plugin decorates: Spotify tracks, Apple
/// Music albums, YouTube Music videos and Tidal tracks.
pub fn music_links(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in body.split(|c: char| c.is_whitespace() || c == '<' || c == '>' || c == '|') {
        let word = word.trim_matches(|c| c == '(' || c == ')');
        let spotify = (word.starts_with("https://open.spotify.com/track/") || word.starts_with("https://play.spotify.com/track/")) && word.len() > 32;
        let apple = (word.starts_with("https://music.apple.com/") || word.starts_with("https://itunes.apple.com/")) && word.contains("/album/");
        let ytm = word.starts_with("https://music.youtube.com/watch?v=");
        let tidal = word.starts_with("https://tidal.com/track/") || word.starts_with("https://listen.tidal.com/track/");
        if (spotify || apple || ytm || tidal) && !out.contains(&word.to_owned()) {
            out.push(word.to_owned());
        }
    }
    out
}

/// What song.link answered.
pub fn parse(text: &str) -> Option<Found> {
    let value: Value = json::from_str(text).ok()?;
    let platforms = value["linksByPlatform"].as_object()?;
    let mut found = Found::default();
    if let Some(entities) = value["entitiesByUniqueId"].as_object()
        && let Some((_, entity)) = entities.iter().find(|(key, _)| !key.contains("YOUTUBE"))
    {
        found.title = entity["title"].as_str().unwrap_or_default().to_owned();
        found.artist = entity["artistName"].as_str().unwrap_or_default().to_owned();
    }
    for (key, data) in platforms {
        if let Some(url) = data["url"].as_str() {
            found.links.push((key.clone(), url.to_owned(), data["nativeAppUriDesktop"].as_str().unwrap_or_default().to_owned()));
        }
    }
    (!found.links.is_empty()).then_some(found)
}

fn service_name(key: &str) -> String {
    SERVICES.iter().find(|(k, _)| *k == key).map(|(_, n)| (*n).to_owned()).unwrap_or_else(|| key.to_owned())
}

#[derive(Default)]
struct SongLink {
    host: Host,
    cache: BTreeMap<String, Found>,
    order: Vec<String>,
    loaded: bool,
    asked: HashSet<String>,
    /// The track each decorated message shows.
    shown: HashMap<String, String>,
    /// Lookups the /songlink command is waiting on, with its room.
    waiting: HashSet<String>,
    dialog_for: String,
    blocked_until: u64,
}

impl SongLink {
    fn load(&mut self) {
        if !self.loaded {
            let saved: Vec<(String, Found)> = self.host.get("cache").unwrap_or_default();
            for (url, found) in saved {
                self.order.push(url.clone());
                self.cache.insert(url, found);
            }
            self.loaded = true;
        }
    }

    fn remember(&mut self, url: &str, found: Found) {
        if self.cache.insert(url.to_owned(), found).is_none() {
            self.order.push(url.to_owned());
            while self.order.len() > KEPT {
                let old = self.order.remove(0);
                self.cache.remove(&old);
            }
        }
        let all: Vec<(String, Found)> = self.order.iter().filter_map(|u| self.cache.get(u).map(|f| (u.clone(), f.clone()))).collect();
        self.host.put("cache", &all);
    }

    fn lookup(&mut self, url: &str) {
        if self.asked.contains(url) || kit::now_ms() < self.blocked_until {
            return;
        }
        self.asked.insert(url.to_owned());
        let country = self.host.string("country");
        let country = if country.len() == 2 { country.to_uppercase() } else { "US".to_owned() };
        let request = HttpRequest::get(format!(
            "https://api.song.link/v1-alpha.1/links?url={}&userCountry={country}",
            kit::text::url_encode(url)
        ));
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, &request, &format!("link:{url}")) {
            self.reply(&format!("link:{url}"), answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: yapfast_pdk::call::HostReturn) {
        let Some(url) = tag.strip_prefix("link:") else { return };
        match body_text(answer) {
            Ok((200, text)) => {
                if let Some(found) = parse(&text) {
                    self.remember(url, found);
                }
            }
            Ok((429, _)) => {
                // Too many lookups: song.link allows about ten a minute.
                self.blocked_until = kit::now_ms() + 60_000;
                self.asked.remove(url);
            }
            Ok((status, _)) => log::warn(format!("song.link answered {status} for a link")),
            Err(why) => log::warn(format!("song.link: {why}")),
        }
        if self.waiting.remove(url) {
            if self.cache.contains_key(url) {
                self.dialog(url);
            } else if kit::now_ms() < self.blocked_until {
                ui::notice("Failed to resolve music link: song.link is busy, try again in a minute");
            } else {
                ui::notice("No alternative platforms found for this link.");
            }
        }
        kit::redecorate();
    }

    fn visible(&self, found: &Found) -> Vec<(String, String, String)> {
        let mut out: Vec<_> = found
            .links
            .iter()
            .filter(|(key, _, _)| self.host.boolean(&setting(key)))
            .cloned()
            .collect();
        out.sort_by_key(|(key, _, _)| SERVICES.iter().position(|(k, _)| k == key).unwrap_or(99));
        out
    }

    /// As the original's card: the song's "Title - Artist" as its heading,
    /// then the services as secondary buttons packed in one row. The dialog
    /// (`dlg`, /songlink) draws the same card.
    fn card(&self, found: &Found, ids: &str) -> Value {
        let mut rows = Vec::new();
        if self.host.boolean("metadata") && !found.title.is_empty() {
            let head = if found.artist.is_empty() { found.title.clone() } else { format!("{} - {}", found.title, found.artist) };
            // The original has a headphones glyph before it: Yapfast's own, in the heading's ink.
            rows.push(ui::row([ui::with_icon(ui::heading(&head), "headphones")]));
        }
        let buttons: Vec<_> = self.visible(found).iter().map(|(key, _, _)| ui::secondary(&format!("{ids}.{key}"), &service_name(key))).collect();
        if !buttons.is_empty() {
            rows.push(ui::row(buttons));
        } else if ids == "dlg" {
            rows.push(ui::row([ui::text("No alternative platforms found for this link.")]));
        }
        ui::tree(rows)
    }

    fn dialog(&mut self, url: &str) {
        let Some(found) = self.cache.get(url).cloned() else { return };
        self.dialog_for = url.to_owned();
        let tree = self.card(&found, "dlg");
        ui::dialog(tree);
    }

    fn open(&self, found: &Found, key: &str) {
        let Some((_, web, native)) = found.links.iter().find(|(k, _, _)| k == key) else { return };
        let scheme_ok = native.split(':').next().is_some_and(|s| ["spotify", "itunes", "music", "tidal", "deezer", "soundcloud", "pandora"].contains(&s));
        let app = self.host.boolean("native") || (NATIVE.contains(&key) && self.host.boolean(&native_setting(key)));
        let target = if app && !native.is_empty() && scheme_ok { native } else { web };
        kit::post(method::OPEN_URL, json!({ "url": target }));
    }
}

impl SongLink {
    /// The page: Equicord's two lookup settings, then each service with its
    /// switches, as its Settings list draws them.
    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Lookup", [form(&["country", "metadata"])]);
        let services: Vec<String> = self.services_keys();
        let keys: Vec<&str> = services.iter().map(String::as_str).collect();
        rows.extend(ui::group("Services", [form(&keys)]));
        rows.extend(ui::group("Desktop app", [form(&["native"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// The services' settings in the manifest's order (Equicord's).
    fn services_keys(&self) -> Vec<String> {
        let manifest: Value = json::from_str(MANIFEST).unwrap_or_default();
        manifest["settings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s["key"].as_str())
            .filter(|k| k.starts_with("show_") || k.starts_with("native_"))
            .map(str::to_owned)
            .collect()
    }
}

impl Decorate for SongLink {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        self.load();
        let url = music_links(&request.body).into_iter().next()?;
        self.shown.insert(request.message.clone(), url.clone());
        match self.cache.get(&url).cloned() {
            Some(found) => {
                let card = self.card(&found, "go");
                if card["rows"].as_array().is_some_and(Vec::is_empty) { None } else { Decoration::card(card).into_answer() }
            }
            None => {
                self.lookup(&url);
                None
            }
        }
    }
}

impl Plugin for SongLink {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.load();
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(&tag, answer);
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.load();
        let Input::Widget { slot, id, subject, .. } = input else { return };
        if slot == "settings.page" {
            if id == "#opened" {
                self.page();
            }
            return;
        }
        let (url, key) = if let Some(key) = id.strip_prefix("go.") {
            (self.shown.get(&subject).cloned(), key.to_owned())
        } else if let Some(key) = id.strip_prefix("dlg.") {
            (Some(self.dialog_for.clone()), key.to_owned())
        } else {
            return;
        };
        if let Some(found) = url.and_then(|u| self.cache.get(&u).cloned()) {
            self.open(&found, &key);
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        self.load();
        let url = command.required_string("url")?.trim().to_owned();
        if !url.starts_with("https://") {
            return Ok(Reply::failed("Give it a link that starts with https://"));
        }
        if self.cache.contains_key(&url) {
            self.dialog(&url);
            return Ok(Reply::None);
        }
        self.asked.remove(&url);
        self.waiting.insert(url.clone());
        self.blocked_until = 0;
        self.lookup(&url);
        Ok(Reply::notice("This will take a moment…"))
    }
}

yapfast_plugin!(SongLink);
kit::export!(decorate: SongLink);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_service_has_a_declared_lowercase_setting() {
        let manifest = include_str!("../yapfast-plugin.json");
        assert_eq!(setting("appleMusic"), "show_apple_music");
        for (key, _) in SERVICES {
            let wanted = setting(key);
            assert!(
                manifest.contains(&format!("\"key\": \"{wanted}\"")),
                "{wanted} isn't declared"
            );
        }
        for key in NATIVE {
            let wanted = native_setting(key);
            assert!(manifest.contains(&format!("\"key\": \"{wanted}\"")), "{wanted} isn't declared");
        }
        assert_eq!(SERVICES.len(), 21, "Equicord's 21 providers");
    }

    #[test]
    fn finding_links() {
        let body = "listen https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=1 and https://example.com";
        assert_eq!(music_links(body).len(), 1);
        assert!(music_links("https://music.apple.com/us/album/x/123").len() == 1);
        assert!(music_links("https://open.spotify.com/artist/abc").is_empty());
    }

    #[test]
    fn the_answer() {
        let text = json!({
            "entitiesByUniqueId": { "SPOTIFY_SONG::1": { "title": "Song", "artistName": "Ada" } },
            "linksByPlatform": { "tidal": { "url": "https://tidal.com/track/1", "nativeAppUriDesktop": "tidal://track/1" }, "spotify": { "url": "https://open.spotify.com/track/1" } }
        })
        .to_string();
        let found = parse(&text).unwrap();
        assert_eq!((found.title.as_str(), found.artist.as_str(), found.links.len()), ("Song", "Ada", 2));
        assert!(parse("{}").is_none());
    }
}
