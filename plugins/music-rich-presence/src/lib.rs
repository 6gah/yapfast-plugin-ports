//! Music Rich Presence: the song you scrobble, as an activity on your profile.
//!
//! A port of Vencord and Equicord's MusicRichPresence (GPL-3.0-or-later; Rini,
//! Ven, angelcube, RuiNtD, blahajZip, archeruwu) and BetterDiscord's
//! LastFMRichPresence (dimden, dzshn, __snaake). It asks Last.fm's
//! `user.getrecenttracks`, or ListenBrainz's `playing-now` (then MusicBrainz and
//! the Cover Art Archive for the links and the cover, as Vencord's does), and
//! publishes the song with `activity.set`, after Yapfast's own game and song.
//!
//! Cost: one request every `refresh_seconds` (16 s, as Vencord's) while the
//! presence isn't hidden and nothing is wrong; none while Spotify or a game
//! hides it. A new song costs a few more (ListenBrainz: up to a MusicBrainz
//! search and two cover lookups; Last.fm: its page, with the YouTube button),
//! kept for 15 minutes. A failing service clears the presence at once, as Vencord's does; both are settings.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::HttpResponse;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Vencord's Discord application, whose assets hold the scrobblers' logos
/// (`lastfm-small`, `lastfm-large`, `listenbrainz-small`, `placeholder`).
const DISCORD_APP_ID: &str = "1108588077900898414";
const LASTFM_PLACEHOLDER_IMAGE_HASH: &str = "2a96cbd8b46e442fc41c2b86b821562f";
/// Vencord's shared Last.fm key (public information, no access to an account).
const LASTFM_API_KEY: &str = "790c37d90400163a5a5fe00d6ca32ef0";
/// What is kept of a ListenBrainz song's links and cover, as Vencord keeps it.
const KEEP_MS: u64 = 15 * 60 * 1000;
/// A request that never answers (a dialog nobody reads) frees the poll after this many timer ticks.
const STUCK_TICKS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    LastFm,
    ListenBrainz,
    Compatible,
}

impl Backend {
    pub fn parse(text: &str) -> Backend {
        match text {
            "listenbrainz" => Backend::ListenBrainz,
            "listenbrainz_compatible" => Backend::Compatible,
            _ => Backend::LastFm,
        }
    }

    /// The asset prefix of Vencord's application: `lastfm`, `listenbrainz`.
    pub fn id(self) -> &'static str {
        if self == Backend::LastFm { "lastfm" } else { "listenbrainz" }
    }

    pub fn name(self) -> &'static str {
        if self == Backend::LastFm { "Last.FM" } else { "ListenBrainz" }
    }
}

/// A song as the service tells it, and what was found of its links and cover.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub name: String,
    pub album: String,
    pub artist: String,
    pub track_url: String,
    pub image: String,
    pub service: String,
    pub youtube: String,
    pub soundcloud: String,
}

impl Track {
    /// Who and what the song is, for telling a new song from the same one.
    pub fn key(&self) -> String {
        format!("{}\u{1}{}\u{1}{}", self.name, self.artist, self.album)
    }
}

/// The MusicBrainz ids a ListenBrainz scrobble may carry (`additional_info`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub recording: String,
    pub release: String,
    pub release_group: String,
    pub artist: String,
    pub origin_url: String,
    pub isrc: String,
    pub release_name: String,
    /// The scrobble's own `release_name`, as sent (empty when it has none).
    pub release_raw: String,
}

/// Percent-encoding as JavaScript's `encodeURIComponent` does it.
pub fn enc(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Vencord's MusicBrainz query: the encoded text with a backslash (as %5C)
/// before each of `! ( ) * - ~`, which Lucene would read as syntax.
pub fn mb_query(artist: &str, track: &str, release: &str) -> String {
    let release = if release.is_empty() { String::new() } else { format!(" AND release:\"{release}\"") };
    escape_lucene(&enc(&format!("artist:\"{artist}\" AND recording:\"{track}\"{release}")))
}

fn escape_lucene(encoded: &str) -> String {
    let mut out = String::new();
    for c in encoded.chars() {
        if "!()*-~".contains(c) {
            out.push_str("%5C");
        }
        out.push(c);
    }
    out
}

/// Vencord's YouTube fallback for a cover: the video's thumbnail.
pub fn youtube_thumbnail(url: &str) -> String {
    let rest = url.trim().trim_start_matches("https:").trim_start_matches("http:").trim_start_matches("//");
    let rest = rest.strip_prefix("www.").or_else(|| rest.strip_prefix("m.")).unwrap_or(rest);
    let id = if let Some(short) = rest.strip_prefix("youtu.be/") {
        short
    } else if let Some(path) = rest.strip_prefix("youtube.com/").or_else(|| rest.strip_prefix("youtube-nocookie.com/")) {
        if let Some(at) = path.find("v=") {
            &path[at + 2..]
        } else if let Some(embed) = ["embed/", "live/", "v/"].iter().find_map(|p| path.strip_prefix(p)) {
            embed
        } else {
            return String::new();
        }
    } else {
        return String::new();
    };
    let id: String = id.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
    if id.is_empty() { String::new() } else { format!("https://i.ytimg.com/vi/{id}/maxresdefault.jpg") }
}

fn https(url: &str) -> String {
    match url.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_owned(),
    }
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// What Last.fm's `user.getrecenttracks` says is playing: `Ok(None)` for
/// nothing. A scrobble that carries no now-playing mark counts when it is at
/// most `recent_minutes` old (BetterDiscord's fix for Deezer).
pub fn parse_lastfm(body: &Value, now_ms: u64, recent_minutes: u64) -> Result<Option<Track>, String> {
    if let Some(code) = body.get("error") {
        return Err(format!("Last.fm: {}", body["message"].as_str().unwrap_or(&code.to_string())));
    }
    let first = match &body["recenttracks"]["track"] {
        Value::Array(tracks) => tracks.first(),
        one @ Value::Object(_) => Some(one),
        _ => None,
    };
    let Some(track) = first else { return Ok(None) };
    let marked = track["@attr"]["nowplaying"].as_str().is_some_and(|v| v == "true") || track["@attr"]["nowplaying"] == Value::Bool(true);
    if !marked {
        let played: u64 = track["date"]["uts"].as_str().and_then(|uts| uts.parse().ok()).unwrap_or(0);
        let age = now_ms.saturating_sub(played * 1000);
        if recent_minutes == 0 || played == 0 || age > recent_minutes * 60_000 {
            return Ok(None);
        }
    }
    let image = track["image"]
        .as_array()
        .and_then(|sizes| sizes.iter().find(|size| size["size"] == "large"))
        .map(|size| text_of(&size["#text"]))
        .unwrap_or_default();
    let name = text_of(&track["name"]);
    let artist = text_of(&track["artist"]["#text"]);
    Ok(Some(Track {
        name: if name.is_empty() { "Unknown".into() } else { name },
        artist: if artist.is_empty() { "Unknown".into() } else { artist },
        album: text_of(&track["album"]["#text"]),
        track_url: text_of(&track["url"]),
        image: https(&image),
        ..Track::default()
    }))
}

/// What ListenBrainz's `playing-now` says: the song and its MusicBrainz ids.
pub fn parse_listenbrainz(body: &Value) -> Option<(Track, Info)> {
    let listen = body["payload"]["listens"].as_array()?.first()?;
    if listen["playing_now"] != Value::Bool(true) || !listen["track_metadata"].is_object() {
        return None;
    }
    let meta = &listen["track_metadata"];
    let extra = &meta["additional_info"];
    let name = text_of(&meta["track_name"]);
    let service = [&extra["music_service_name"], &extra["submission_client"]]
        .iter()
        .map(|v| text_of(v))
        .find(|v| !v.is_empty())
        .unwrap_or_default();
    let track = Track {
        name: if name.is_empty() { "Unknown".into() } else { name },
        artist: text_of(&meta["artist_name"]),
        // As the original: "Unknown" when the scrobble has no album.
        album: if text_of(&meta["release_name"]).is_empty() { "Unknown".into() } else { text_of(&meta["release_name"]) },
        service,
        ..Track::default()
    };
    let info = Info {
        recording: text_of(&extra["recording_mbid"]),
        release: text_of(&extra["release_mbid"]),
        release_group: text_of(&extra["release_group_mbid"]),
        artist: extra["artist_mbids"].as_array().and_then(|ids| ids.first()).map(text_of).unwrap_or_default(),
        origin_url: text_of(&extra["origin_url"]),
        isrc: text_of(&extra["isrc"]),
        release_name: text_of(&extra["release_name"]),
        release_raw: text_of(&meta["release_name"]),
    };
    Some((track, info))
}

/// The song's own address from a Last.fm page: its YouTube link.
pub fn youtube_link(page: &str) -> Option<String> {
    let start = page.find("data-youtube-url=\"")? + "data-youtube-url=\"".len();
    let end = page[start..].find('"')?;
    let link = page[start..start + end].replace("&amp;", "&");
    (link.starts_with("https://") || link.starts_with("http://")).then_some(link)
}

/// BetterDiscord's SoundCloud lookup: the first result, if its title holds the song's name.
pub fn soundcloud_link(body: &Value, name: &str) -> Option<String> {
    let first = body["collection"].as_array()?.first()?;
    match first["kind"].as_str()? {
        "track" => first["title"].as_str()?.contains(name).then(|| text_of(&first["permalink_url"])),
        "playlist" => first["tracks"]
            .as_array()?
            .iter()
            .find(|t| t["title"].as_str().is_some_and(|title| title.contains(name)))
            .map(|t| text_of(&t["permalink_url"])),
        _ => None,
    }
    .filter(|link| !link.is_empty())
}

fn fill(template: &str, track: &Track) -> String {
    template.replace("{artist}", &track.artist).replace("{album}", &track.album).replace("{title}", &track.name)
}

/// The activity's name, by Vencord's `nameFormat`.
pub fn status_name(format: &str, custom: &str, track: &Track) -> String {
    let custom = || fill(custom, track);
    let name = match format {
        "artist_first" => format!("{} - {}", track.artist, track.name),
        "song_first" => format!("{} - {}", track.name, track.artist),
        "artist" => track.artist.clone(),
        "song" => track.name.clone(),
        "album" if !track.album.is_empty() => track.album.clone(),
        "service_name" if !track.service.is_empty() => track.service.clone(),
        _ => custom(),
    };
    let name: String = name.trim().chars().take(128).collect();
    if name.is_empty() { "Music".to_owned() } else { name }
}

/// The large picture's key or address, if the song has one worth showing.
pub fn large_image(track: &Track, show_cover: bool, missing: &str) -> Option<String> {
    if show_cover && !track.image.is_empty() && !track.image.contains(LASTFM_PLACEHOLDER_IMAGE_HASH) {
        return Some(track.image.clone());
    }
    (missing == "placeholder").then(|| "placeholder".to_owned())
}

fn clip(text: &str, most: usize) -> String {
    text.trim().chars().take(most).collect()
}

/// Where a user's page on the service is.
pub fn user_url(backend: Backend, username: &str, instance: &str) -> String {
    match backend {
        Backend::LastFm => format!("https://www.last.fm/user/{username}"),
        Backend::ListenBrainz => format!("https://listenbrainz.org/user/{username}"),
        Backend::Compatible => format!("{}/user/{username}", instance.trim_end_matches('/')),
    }
}

/// The `activity.set` payload for this song and these settings.
pub fn activity(get: &dyn Fn(&str) -> String, track: &Track, started: u64) -> Value {
    let backend = Backend::parse(&get("backend"));
    let flag = |key: &str| get(key) == "true";
    let mut out = json::Map::new();
    out.insert("application_id".into(), json!(DISCORD_APP_ID));
    out.insert("name".into(), json!(status_name(&get("name_format"), &get("status_name"), track)));
    out.insert("kind".into(), json!(if flag("use_listening") { "listening" } else { "playing" }));
    out.insert("details".into(), json!(clip(&track.name, 128)));
    let state = match get("state_format").as_str() {
        "artist_album" if !track.album.is_empty() && !track.artist.is_empty() => format!("{} - {}", track.artist, track.album),
        "album" if !track.album.is_empty() => track.album.clone(),
        _ => track.artist.clone(),
    };
    if !state.trim().is_empty() {
        out.insert("state".into(), json!(clip(&state, 128)));
    }
    if !track.album.is_empty() {
        out.insert("large_text".into(), json!(clip(&track.album, 128)));
    }
    match large_image(track, flag("show_album_cover"), &get("missing_art")) {
        Some(image) => {
            out.insert("large_image".into(), json!(image));
            if flag("show_logo") {
                out.insert("small_image".into(), json!(format!("{}-small", backend.id())));
                out.insert("small_text".into(), json!(backend.id()));
            }
        }
        None => {
            out.insert("large_image".into(), json!(format!("{}-large", backend.id())));
        }
    }
    if flag("show_elapsed") && started > 0 {
        out.insert("start_ms".into(), json!(started));
    }
    let mut buttons: Vec<Value> = Vec::new();
    let name = backend.name();
    if flag("share_username") && !get("username").is_empty() {
        buttons.push(json!({ "label": format!("{name} Profile"), "url": user_url(backend, &get("username"), &get("instance_url")) }));
    }
    // The host refuses the whole activity for a button that isn't `https://`.
    let secure = |url: &str| url.starts_with("http").then(|| https(url)).filter(|url| url.starts_with("https://"));
    if flag("track_button") && let Some(url) = secure(&track.track_url) {
        buttons.push(json!({ "label": format!("Open on {name}"), "url": url }));
    }
    if flag("youtube_button") && let Some(url) = secure(&track.youtube) {
        buttons.push(json!({ "label": "Listen on YouTube", "url": url }));
    }
    if !get("soundcloud_key").is_empty() && let Some(url) = secure(&track.soundcloud) {
        // ylint-ok Soundcloud is the service's own button text (Vencord's too)
        buttons.push(json!({ "label": "Listen on Soundcloud", "url": url }));
    }
    buttons.truncate(2);
    if !buttons.is_empty() {
        out.insert("buttons".into(), Value::Array(buttons));
    }
    Value::Object(out)
}

/// Where a request is in the chain of lookups for the song now playing.
#[derive(Debug, Default)]
struct Job {
    track: Track,
    info: Info,
    queries: Vec<String>,
    covers: Vec<String>,
}

#[derive(Default)]
struct Music {
    host: Host,
    /// The song now playing, once its lookups are done.
    track: Option<Track>,
    /// What the page says when nothing is shown: a problem, or why it's hidden.
    problem: Option<String>,
    /// When the song was first seen, for the time played.
    started: u64,
    shown: Option<Value>,
    spotify: bool,
    games: Vec<String>,
    /// A poll is out; `generation` tells its answers from older ones.
    busy: bool,
    stuck: u32,
    generation: u64,
    job: Job,
    /// Ticks to leave alone after a failure, and failures in a row.
    skip: u32,
    failures: u32,
    /// Finished songs and covers, kept 15 minutes: (when, what).
    done: HashMap<String, (u64, Track)>,
    covers: HashMap<String, (u64, Option<String>)>,
    /// The key of the song `track` is, and the (still unfinished) one being looked up.
    playing_key: String,
}

fn http_of(answer: HostReturn) -> Result<(HttpResponse, Value), String> {
    let value = match answer {
        HostReturn::Ok(value) => value,
        HostReturn::Error { message } => return Err(message),
        HostReturn::Denied { reason } => return Err(reason),
        HostReturn::Unsupported => return Err("this Yapfast can't make the request".to_owned()),
        _ => return Err("an answer this plugin didn't expect".to_owned()),
    };
    let response: HttpResponse = json::from_value(value).map_err(|error| format!("the answer made no sense: {error}"))?;
    let body = yapfast_pdk::http::body(&response).map_err(|error| error.to_string())?;
    let parsed = json::from_slice(&body).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&body).into_owned()));
    Ok((response, parsed))
}

impl Music {
    fn backend(&self) -> Backend {
        Backend::parse(&self.host.string("backend"))
    }

    fn get(&self) -> impl Fn(&str) -> String + '_ {
        move |key| match self.host.setting(key) {
            Some(Value::String(text)) => text,
            Some(Value::Bool(flag)) => flag.to_string(),
            Some(Value::Null) | None => String::new(),
            Some(other) => other.to_string(),
        }
    }

    /// The ListenBrainz addresses: (instance, API).
    fn bases(&self) -> (String, String) {
        if self.backend() == Backend::Compatible {
            (self.host.string("instance_url").trim_end_matches('/').to_owned(), self.host.string("instance_api_url").trim_end_matches('/').to_owned())
        } else {
            ("https://listenbrainz.org".to_owned(), "https://api.listenbrainz.org".to_owned())
        }
    }

    /// Why nothing is asked now: no username, or a self-hosted server with no addresses.
    fn unready(&self) -> Option<&'static str> {
        if self.host.string("username").trim().is_empty() {
            return Some("Enter your username to start.");
        }
        if self.backend() == Backend::Compatible && (self.host.string("instance_url").is_empty() || self.host.string("instance_api_url").is_empty()) {
            return Some("Provide both the API Base URL and the Instance Base URL for your custom ListenBrainz instance, or switch back to ListenBrainz or Last.FM.");
        }
        None
    }

    /// Why the presence is hidden, if it is.
    fn hidden(&self) -> Option<&'static str> {
        if self.host.boolean("hide_with_spotify") && self.spotify {
            return Some("Hidden while Spotify is playing.");
        }
        if self.host.boolean("hide_with_activity") && !self.games.is_empty() {
            return Some("Hidden while you're playing a game.");
        }
        None
    }

    fn interval_ms(&self) -> u64 {
        (self.host.integer("refresh_seconds").clamp(15, 300) as u64) * 1000
    }

    fn restart_timer(&self) {
        let _ = yapfast_pdk::timers::cancel("poll");
        let _ = yapfast_pdk::timers::every(self.interval_ms(), "poll");
    }

    /// The timer: ask what plays, unless it's pointless or the service needs a rest.
    fn tick(&mut self) {
        if self.busy {
            self.stuck += 1;
            if self.stuck < STUCK_TICKS {
                return;
            }
            self.busy = false;
        }
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        self.poll();
    }

    fn poll(&mut self) {
        if self.unready().is_some() || self.hidden().is_some() {
            return;
        }
        self.generation += 1;
        self.busy = true;
        self.stuck = 0;
        let user = enc(self.host.string("username").trim());
        let request = match self.backend() {
            Backend::LastFm => {
                let key = self.host.string("api_key");
                let key = if key.trim().is_empty() { LASTFM_API_KEY.to_owned() } else { key.trim().to_owned() };
                HttpRequest::get(format!(
                    "https://ws.audioscrobbler.com/2.0/?method=user.getrecenttracks&api_key={}&user={user}&limit=1&format=json",
                    enc(&key)
                ))
            }
            _ => HttpRequest::get(format!("{}/1/user/{user}/playing-now", self.bases().1)),
        };
        self.fetch(request, "now", 0);
    }

    fn fetch(&mut self, request: HttpRequest, kind: &str, index: usize) {
        let tag = format!("{kind}:{}:{index}", self.generation);
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, request, &tag) {
            self.reply(&tag, answer);
        }
    }

    /// An answer to one of the requests above.
    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let mut parts = tag.splitn(3, ':');
        let (kind, generation, index) = (parts.next().unwrap_or(""), parts.next().and_then(|g| g.parse::<u64>().ok()), parts.next().and_then(|i| i.parse::<usize>().ok()).unwrap_or(0));
        if generation != Some(self.generation) || !self.busy {
            return;
        }
        match kind {
            "now" => match self.parse_now(answer) {
                Ok(Some((track, info))) => self.found(track, info),
                Ok(None) => self.finish(None),
                Err(problem) => self.fail(&problem),
            },
            "mb" => self.mb_answer(index, answer),
            "cover" => self.cover_answer(index, answer),
            "youtube" => {
                if let Ok((response, page)) = http_of(answer)
                    && response.is_success()
                    && let Value::String(page) = page
                {
                    self.job.track.youtube = youtube_link(&page).unwrap_or_default();
                }
                self.after_lastfm_page();
            }
            "soundcloud" => {
                if let Ok((response, body)) = http_of(answer)
                    && response.is_success()
                {
                    self.job.track.soundcloud = soundcloud_link(&body, &self.job.track.name).unwrap_or_default();
                }
                self.finish_job();
            }
            _ => {}
        }
    }

    fn parse_now(&mut self, answer: HostReturn) -> Result<Option<(Track, Info)>, String> {
        let (response, body) = http_of(answer)?;
        let now = kit::now_ms();
        if self.backend() == Backend::LastFm {
            if !response.is_success() && body.get("error").is_none() {
                return Err(format!("Last.fm answered with error {}.", response.status));
            }
            let recent = self.host.integer("recent_minutes").max(0) as u64;
            return parse_lastfm(&body, now, recent).map(|found| found.map(|track| (track, Info::default())));
        }
        if response.status == 204 {
            return Ok(None);
        }
        if !response.is_success() {
            return Err(format!("{} answered with error {}.", self.backend().name(), response.status));
        }
        Ok(parse_listenbrainz(&body))
    }

    /// The service named a song: reuse what is known of it, or look it up.
    fn found(&mut self, track: Track, info: Info) {
        let key = format!("{}\u{1}{}", track.key(), info.recording);
        let now = kit::now_ms();
        if let Some((at, kept)) = self.done.get(&key)
            && now.saturating_sub(*at) < KEEP_MS
        {
            let kept = kept.clone();
            self.finish(Some(kept));
            return;
        }
        self.job = Job { track, info, ..Job::default() };
        if self.backend() == Backend::LastFm {
            return self.lastfm_lookups();
        }
        self.listenbrainz_lookups();
    }

    fn lastfm_lookups(&mut self) {
        let url = self.job.track.track_url.clone();
        if self.host.boolean("youtube_button") && url.starts_with("https://") {
            return self.fetch(HttpRequest::get(url), "youtube", 0);
        }
        self.after_lastfm_page();
    }

    fn after_lastfm_page(&mut self) {
        let key = self.host.string("soundcloud_key");
        if !key.trim().is_empty() && !self.job.track.name.is_empty() {
            let t = &self.job.track;
            let q = if t.album.is_empty() { t.artist.clone() } else { format!("{} - {}", t.artist, t.album) };
            let url = format!(
                "https://api-v2.soundcloud.com/search?q={}&facet=model&limit=1&offset=0&linked_partitioning=1&app_version=1657010671&app_locale=en",
                enc(&format!("{q} - {}", t.name))
            );
            let token = key.trim();
            let token = if token.starts_with("OAuth ") { token.to_owned() } else { format!("OAuth {token}") };
            return self.fetch(HttpRequest::get(url).with_header("Authorization", token), "soundcloud", 0);
        }
        self.finish_job();
    }

    /// Vencord's `getUrls`: with the recording's id the links are known and
    /// only a cover is looked for; without, MusicBrainz is searched (by ISRC,
    /// then by name).
    fn listenbrainz_lookups(&mut self) {
        let (instance, _) = self.bases();
        let info = self.job.info.clone();
        if !info.recording.is_empty() {
            let t = &mut self.job.track;
            t.track_url = format!("{instance}/track/{}", info.recording);
            self.job.covers = [("release", &info.release), ("release-group", &info.release_group)]
                .iter()
                .filter(|(_, id)| !id.is_empty())
                .map(|(kind, id)| format!("/{kind}/{id}"))
                .collect();
            return self.cover(0);
        }
        let t = &self.job.track;
        let name = mb_query(&t.artist, &t.name, &info.release_raw);
        self.job.queries = if info.isrc.is_empty() { vec![name] } else { vec![escape_lucene(&enc(&format!("isrc:{}", info.isrc))), name] };
        self.mb(0);
    }

    fn mb(&mut self, index: usize) {
        let Some(query) = self.job.queries.get(index) else {
            // Nothing found: only the video's thumbnail, if the scrobble names a video.
            self.job.track.image = youtube_thumbnail(&self.job.info.origin_url);
            return self.finish_job();
        };
        let url = format!("https://musicbrainz.org/ws/2/recording/?fmt=json&limit=1&query={query}");
        self.fetch(HttpRequest::get(url), "mb", index);
    }

    fn mb_answer(&mut self, index: usize, answer: HostReturn) {
        let recording = match http_of(answer) {
            Ok((response, body)) if response.is_success() => body["recordings"].as_array().and_then(|r| r.first()).cloned(),
            _ => None,
        };
        let Some(recording) = recording else { return self.mb(index + 1) };
        let (instance, _) = self.bases();
        let release_name = self.job.info.release_raw.clone();
        let release = recording["releases"]
            .as_array()
            .and_then(|all| all.iter().find(|r| r["title"].as_str() == Some(&release_name)).or_else(|| all.first()))
            .cloned()
            .unwrap_or(Value::Null);
        let id = text_of(&recording["id"]);
        let t = &mut self.job.track;
        if !id.is_empty() {
            t.track_url = format!("{instance}/track/{id}/");
        }
        // As the original: the scrobble's additional_info release name, else the found release's title.
        t.album = if !self.job.info.release_name.is_empty() {
            self.job.info.release_name.clone()
        } else if !text_of(&release["title"]).is_empty() {
            text_of(&release["title"])
        } else {
            "Unknown".to_owned()
        };
        let release_id = text_of(&release["id"]);
        let group_id = text_of(&release["release-group"]["id"]);
        self.job.covers = [("release", release_id), ("release-group", group_id)]
            .iter()
            .filter(|(_, id)| !id.is_empty())
            .map(|(kind, id)| format!("/{kind}/{id}"))
            .collect();
        self.cover(0);
    }

    fn cover(&mut self, index: usize) {
        let Some(path) = self.job.covers.get(index).cloned() else {
            // No cover in the archive: the scrobble's own video, if it has one.
            self.job.track.image = youtube_thumbnail(&self.job.info.origin_url);
            return self.finish_job();
        };
        let now = kit::now_ms();
        if let Some((at, kept)) = self.covers.get(&path)
            && now.saturating_sub(*at) < KEEP_MS
        {
            return match kept.clone() {
                Some(image) => {
                    self.job.track.image = image;
                    self.finish_job();
                }
                None => self.cover(index + 1),
            };
        }
        self.fetch(HttpRequest::get(format!("https://coverartarchive.org{path}")), "cover", index);
    }

    fn cover_answer(&mut self, index: usize, answer: HostReturn) {
        let path = self.job.covers.get(index).cloned().unwrap_or_default();
        let image = match http_of(answer) {
            Ok((response, body)) if response.is_success() => body["images"][0]["thumbnails"]["large"].as_str().map(https),
            _ => None,
        };
        if self.covers.len() > 64 {
            self.covers.clear();
        }
        self.covers.insert(path, (kit::now_ms(), image.clone()));
        match image {
            Some(image) => {
                self.job.track.image = image;
                self.finish_job();
            }
            None => self.cover(index + 1),
        }
    }

    fn finish_job(&mut self) {
        let track = std::mem::take(&mut self.job.track);
        let key = format!("{}\u{1}{}", track.key(), self.job.info.recording);
        if self.done.len() > 64 {
            self.done.clear();
        }
        self.done.insert(key, (kit::now_ms(), track.clone()));
        self.finish(Some(track));
    }

    /// A poll came to an end: nothing is playing, or this is.
    fn finish(&mut self, track: Option<Track>) {
        self.busy = false;
        self.failures = 0;
        self.skip = 0;
        self.problem = None;
        if let Some(track) = &track {
            let key = track.key();
            if key != self.playing_key {
                self.started = kit::now_ms();
                self.playing_key = key;
            }
        } else {
            self.playing_key.clear();
        }
        self.track = track;
        self.apply();
        self.page();
    }

    /// A poll failed: quiet, asked less and less often, cleared after a few.
    fn fail(&mut self, problem: &str) {
        self.busy = false;
        self.failures += 1;
        // As the original there is no backing off; "Ask less often after a failure" adds it.
        self.skip = if self.host.boolean("back_off") { ((1u32 << self.failures.min(4)) - 1).min(15) } else { 0 };
        self.problem = Some(problem.to_owned());
        if self.failures >= self.host.integer("clear_after").clamp(1, 10) as u32 {
            self.track = None;
            self.playing_key.clear();
            self.apply();
        }
        self.page();
    }

    /// Makes the activity what the settings and the song say.
    fn apply(&mut self) {
        let wanted = match (&self.track, self.hidden(), self.unready()) {
            (Some(track), None, None) => Some(activity(&self.get(), track, self.started)),
            _ => None,
        };
        if wanted == self.shown {
            return;
        }
        match &wanted {
            Some(payload) => {
                self.host.ask(method::ACTIVITY_SET, payload.clone(), "set");
            }
            None => {
                self.host.ask(method::ACTIVITY_CLEAR, json!({}), "clear");
            }
        }
        self.shown = wanted;
    }

    /// A setting that changes what is asked: forget what's known and ask now.
    fn refresh(&mut self) {
        self.done.clear();
        self.covers.clear();
        self.generation += 1;
        self.busy = false;
        self.skip = 0;
        self.failures = 0;
        self.problem = None;
        self.track = None;
        self.playing_key.clear();
        self.apply();
        self.poll();
        self.page();
    }

    fn page(&self) {
        let mut rows = Vec::new();
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let now = match (self.unready(), self.hidden(), &self.track, &self.problem) {
            (Some(why), ..) => ui::empty_state("music", "No song yet", why),
            (None, Some(why), ..) => ui::empty_state("eye-off", "Not shown", why),
            (None, None, Some(track), _) => {
                let sub = [track.artist.as_str(), track.album.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" - ");
                let picture = if track.image.starts_with("https://") && !track.image.contains(LASTFM_PLACEHOLDER_IMAGE_HASH) { track.image.clone() } else { String::new() };
                ui::list_row(&picture, &track.name, &sub, false, Vec::<Value>::new())
            }
            (None, None, None, Some(problem)) => ui::empty_state("alert", "Couldn't ask", problem),
            _ => ui::empty_state("music", "Nothing is playing", &format!("{} says nothing is playing now.", self.backend().name())),
        };
        rows.extend(ui::group("Now playing", [ui::row([now])]));
        if self.backend() == Backend::LastFm {
            rows.extend(ui::group(
                "Last.FM",
                [
                    ui::row([ui::muted("How to create an API key: set Application name and Application description to anything and leave the rest blank.")]),
                    ui::row([ui::small(ui::secondary("open.apikey", "Create API key"))]),
                ],
            ));
        }
        rows.extend(ui::group("Service", [form(&["backend", "username", "api_key", "instance_url", "instance_api_url", "soundcloud_key", "refresh_seconds", "clear_after", "back_off", "recent_minutes"])]));
        rows.extend(ui::group("Status", [form(&["name_format", "status_name", "use_listening", "state_format", "show_elapsed"])]));
        rows.extend(ui::group("Pictures", [form(&["show_album_cover", "missing_art", "show_logo"])]));
        rows.extend(ui::group("Buttons", [form(&["share_username", "track_button", "youtube_button"])]));
        rows.extend(ui::group("Hiding", [form(&["hide_with_spotify", "hide_with_activity"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn listen_to(&mut self, event: &Event) {
        let payload = event.payload();
        match event.kind().to_string().as_str() {
            "spotify_state" => self.spotify = payload["playing"] == Value::Bool(true),
            "game_start" => {
                let name = text_of(&payload["name"]);
                if !self.games.contains(&name) {
                    self.games.push(name);
                }
            }
            "game_stop" => {
                let name = text_of(&payload["name"]);
                self.games.retain(|game| *game != name);
            }
            _ => return,
        }
        // Showing again asks at once; hiding clears.
        if self.hidden().is_none() && self.shown.is_none() {
            self.poll();
        }
        self.apply();
        self.page();
    }
}

/// A setting whose change changes what the service is asked.
const ASKING: &[&str] = &["backend", "username", "api_key", "instance_url", "instance_api_url", "soundcloud_key", "youtube_button", "recent_minutes"];

impl Plugin for Music {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.page();
        self.restart_timer();
        if let Some(HostReturn::Ok(now)) = self.host.ask(method::SPOTIFY_NOW, json!({}), "spotify") {
            self.spotify = now["playing"] == Value::Bool(true);
        }
        self.poll();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let changed = answers.settings.clone();
        for (tag, answer) in answers.replies {
            match tag.as_str() {
                "spotify" => {
                    if let HostReturn::Ok(now) = answer {
                        self.spotify = now["playing"] == Value::Bool(true);
                        self.apply();
                        self.page();
                    }
                }
                "set" | "clear" => {
                    // A refused activity is shown again with the next change.
                    if matches!(answer, HostReturn::Error { .. } | HostReturn::Denied { .. }) {
                        self.shown = None;
                    }
                }
                _ => self.reply(&tag, answer),
            }
        }
        if changed.iter().any(|key| ASKING.contains(&key.as_str())) {
            self.refresh();
        } else if !changed.is_empty() {
            if changed.iter().any(|key| key == "refresh_seconds") {
                self.restart_timer();
            }
            self.apply();
            self.page();
            if changed.iter().any(|key| key.starts_with("hide_with")) && self.hidden().is_none() && self.track.is_none() && !self.busy {
                self.poll();
            }
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "poll" {
            self.tick();
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.listen_to(&event);
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, .. } = input
            && slot == "settings.page"
        {
            match id.as_str() {
                "#opened" => self.page(),
                "open.apikey" => kit::post(method::OPEN_URL, json!({ "url": "https://www.last.fm/api/account/create" })),
                _ => {}
            }
        }
    }
}

yapfast_plugin!(Music);

#[cfg(test)]
mod tests {
    use super::*;

    fn lastfm(playing: bool) -> Value {
        let attr = if playing { json!({ "nowplaying": "true" }) } else { json!({}) };
        json!({ "recenttracks": { "track": [{
            "name": "Hey Jude", "url": "https://www.last.fm/music/The+Beatles/_/Hey+Jude",
            "artist": { "#text": "The Beatles" }, "album": { "#text": "1" },
            "image": [{ "size": "small", "#text": "s" }, { "size": "large", "#text": "http://lastfm.freetls.fastly.net/i/u/174s/abc.png" }],
            "@attr": attr, "date": { "uts": "1767225000" } }] } })
    }

    #[test]
    fn last_fm_says_what_is_playing() {
        let track = parse_lastfm(&lastfm(true), 1_767_225_600_000, 0).unwrap().unwrap();
        assert_eq!((track.name.as_str(), track.artist.as_str(), track.album.as_str()), ("Hey Jude", "The Beatles", "1"));
        assert_eq!(track.image, "https://lastfm.freetls.fastly.net/i/u/174s/abc.png");
        assert_eq!(parse_lastfm(&lastfm(false), 1_767_225_600_000, 0).unwrap(), None);
        // BetterDiscord's Deezer fix: a scrobble ten minutes old counts for fifteen, not for seven.
        assert!(parse_lastfm(&lastfm(false), 1_767_225_600_000, 15).unwrap().is_some());
        assert_eq!(parse_lastfm(&lastfm(false), 1_767_225_600_000, 7).unwrap(), None);
        assert_eq!(parse_lastfm(&json!({ "error": 6, "message": "User not found" }), 0, 0), Err("Last.fm: User not found".into()));
    }

    #[test]
    fn listenbrainz_says_what_is_playing() {
        let body = json!({ "payload": { "listens": [{ "playing_now": true, "track_metadata": {
            "track_name": "Song", "artist_name": "Band", "release_name": "LP",
            "additional_info": { "recording_mbid": "r1", "release_mbid": "e1", "release_group_mbid": "g1",
                "artist_mbids": ["a1"], "music_service_name": "tidal.com", "submission_client": "x" } } }] } });
        let (track, info) = parse_listenbrainz(&body).unwrap();
        assert_eq!((track.name.as_str(), track.artist.as_str(), track.album.as_str(), track.service.as_str()), ("Song", "Band", "LP", "tidal.com"));
        assert_eq!((info.recording.as_str(), info.release.as_str(), info.artist.as_str()), ("r1", "e1", "a1"));
        assert!(parse_listenbrainz(&json!({ "payload": { "listens": [] } })).is_none());
        assert!(parse_listenbrainz(&json!({ "payload": { "listens": [{ "playing_now": false, "track_metadata": {} }] } })).is_none());
    }

    #[test]
    fn queries_and_links() {
        assert_eq!(enc("a b&c-d"), "a%20b%26c-d");
        assert_eq!(mb_query("A-B", "Song", ""), "artist%3A%22A%5C-B%22%20AND%20recording%3A%22Song%22");
        assert!(mb_query("A", "S", "LP").ends_with("%20AND%20release%3A%22LP%22"));
        assert_eq!(youtube_thumbnail("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1"), "https://i.ytimg.com/vi/dQw4w9WgXcQ/maxresdefault.jpg");
        assert_eq!(youtube_thumbnail("https://youtu.be/abc_DEF-123"), "https://i.ytimg.com/vi/abc_DEF-123/maxresdefault.jpg");
        assert_eq!(youtube_thumbnail("https://example.org/x"), "");
        assert_eq!(youtube_link("<a data-youtube-url=\"https://www.youtube.com/watch?v=x&amp;y=1\">"), Some("https://www.youtube.com/watch?v=x&y=1".into()));
        assert_eq!(youtube_link("<a>"), None);
        let found = json!({ "collection": [{ "kind": "track", "title": "Hey Jude (Remastered)", "permalink_url": "https://soundcloud.com/x/y" }] });
        assert_eq!(soundcloud_link(&found, "Hey Jude"), Some("https://soundcloud.com/x/y".into()));
        assert_eq!(soundcloud_link(&found, "Other"), None);
    }

    fn song() -> Track {
        Track { name: "Hey Jude".into(), artist: "The Beatles".into(), album: "1".into(), service: "tidal.com".into(), image: "https://img/x.png".into(), track_url: "https://www.last.fm/t".into(), ..Track::default() }
    }

    #[test]
    fn status_names_follow_vencord() {
        let t = song();
        assert_eq!(status_name("status_name", "{artist} | {title} ({album})", &t), "The Beatles | Hey Jude (1)");
        assert_eq!(status_name("artist_first", "x", &t), "The Beatles - Hey Jude");
        assert_eq!(status_name("song_first", "x", &t), "Hey Jude - The Beatles");
        assert_eq!(status_name("artist", "x", &t), "The Beatles");
        assert_eq!(status_name("song", "x", &t), "Hey Jude");
        assert_eq!(status_name("album", "x", &t), "1");
        assert_eq!(status_name("album", "some music", &Track { album: String::new(), ..t.clone() }), "some music");
        assert_eq!(status_name("service_name", "x", &t), "tidal.com");
        assert_eq!(status_name("service_name", "x", &Track { service: String::new(), ..t }), "x");
        assert_eq!(status_name("status_name", "  ", &song()), "Music");
    }

    #[test]
    fn pictures() {
        let t = song();
        assert_eq!(large_image(&t, true, "logo"), Some("https://img/x.png".into()));
        assert_eq!(large_image(&t, false, "logo"), None);
        assert_eq!(large_image(&t, false, "placeholder"), Some("placeholder".into()));
        let blank = Track { image: format!("https://x/{LASTFM_PLACEHOLDER_IMAGE_HASH}.png"), ..t };
        assert_eq!(large_image(&blank, true, "logo"), None);
    }

    #[test]
    fn the_payload() {
        let settings = |key: &str| match key {
            "backend" => "lastfm", "username" => "me", "name_format" => "status_name", "status_name" => "some music",
            "state_format" => "artist", "show_album_cover" | "show_logo" | "share_username" | "track_button" | "youtube_button" => "true",
            "missing_art" => "logo", "show_elapsed" => "true", "use_listening" => "true",
            _ => "",
        }
        .to_owned();
        let mut t = song();
        t.youtube = "https://youtu.be/x".into();
        let set = activity(&settings, &t, 5000);
        assert_eq!(set["name"], "some music");
        assert_eq!(set["kind"], "listening");
        assert_eq!((set["details"].as_str(), set["state"].as_str()), (Some("Hey Jude"), Some("The Beatles")));
        assert_eq!(set["large_image"], "https://img/x.png");
        assert_eq!((set["small_image"].as_str(), set["small_text"].as_str()), (Some("lastfm-small"), Some("lastfm")));
        assert_eq!(set["application_id"], DISCORD_APP_ID);
        assert_eq!(set["start_ms"], 5000);
        // Three buttons wanted, two fit: the profile and the song.
        assert_eq!(set["buttons"], json!([{ "label": "Last.FM Profile", "url": "https://www.last.fm/user/me" }, { "label": "Open on Last.FM", "url": "https://www.last.fm/t" }]));
        // No cover: the service's own large logo and no small one.
        let none = activity(&settings, &Track { image: String::new(), ..t }, 0);
        assert_eq!(none["large_image"], "lastfm-large");
        assert!(none.get("small_image").is_none() && none.get("start_ms").is_none());
    }
}
