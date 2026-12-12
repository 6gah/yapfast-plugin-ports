//! Spotify Controls: a Spotify player above the account panel.
//!
//! A port of Vencord's SpotifyControls (GPL-3.0-or-later; Ven, afn, KraXen72,
//! Av32000, nin0dev), its player laid out as `PlayerComponent.tsx` and
//! `spotifyStyles.css` lay theirs: the cover (90% of a 3em row, 3 px corners)
//! beside the song's title (14 px semibold) and its artists and album (12 px),
//! a 3 px seek bar with the time played and the song's length under it, and a
//! centred row of 32 px buttons, 24 px icons: shuffle, previous, play or
//! pause, next and repeat, shuffle and repeat on a light green wash while on,
//! repeat showing a 1 while it repeats the song. Yapfast makes the Spotify calls
//! with the link Discord already lends, so this plugin never sees a token;
//! control needs Spotify Premium, and Spotify's refusal is shown as it comes.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Vencord hides the player after five minutes paused.
const IDLE_MS: u64 = 5 * 60 * 1000;

/// A start can ask what plays before Discord has lent the Spotify link: the
/// question is asked again after 4, 8, 16 and 32 s, and a paused song (which
/// sends no change to hear) still shows.
const NOW_RETRIES: u32 = 4;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Playing {
    pub playing: bool,
    pub track: String,
    pub artists: Vec<String>,
    pub album: String,
    pub duration: u64,
    pub position: u64,
    pub shuffle: bool,
    pub repeat: String,
    pub volume: i64,
    pub art: String,
    /// `spotify:track:<id>`.
    pub uri: String,
}

impl Playing {
    pub fn read(value: &Value) -> Playing {
        let artists = match &value["artists"] {
            Value::Array(names) => names.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
            Value::String(name) if !name.is_empty() => vec![name.clone()],
            _ => Vec::new(),
        };
        Playing {
            playing: value["playing"].as_bool().unwrap_or(false),
            track: value["track"].as_str().unwrap_or_default().to_owned(),
            artists,
            album: value["album"].as_str().unwrap_or_default().to_owned(),
            duration: value["duration_ms"].as_u64().unwrap_or(0),
            position: value["position_ms"].as_u64().unwrap_or(0),
            shuffle: value["shuffle"].as_bool().unwrap_or(false),
            repeat: value["repeat"].as_str().unwrap_or("off").to_owned(),
            volume: value["volume"].as_i64().unwrap_or(-1),
            art: value["album_art"].as_str().unwrap_or_default().to_owned(),
            uri: value["uri"].as_str().unwrap_or_default().to_owned(),
        }
    }

    /// The song's page, or its `spotify:` URI when the setting asks for it.
    pub fn link(&self, uri: bool) -> Option<String> {
        let id = self.uri.strip_prefix("spotify:track:")?;
        Some(if uri { self.uri.clone() } else { format!("https://open.spotify.com/track/{id}") })
    }
}

/// `m:ss`, as Vencord's `formatDuration`.
pub fn clock(ms: u64) -> String {
    let seconds = ms / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// What the player shows, from the settings.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub art: bool,
    pub album: bool,
    pub seek: bool,
    pub shuffle: bool,
    pub repeat: bool,
    pub volume: bool,
    /// The volume bar under the buttons is open.
    pub volume_open: bool,
    /// "by" before the artists and "on" before the album (BD's addBy).
    pub add_by: bool,
    /// BD SpotifyControls' Share, Previous, Pause/Play and Next buttons.
    pub share: bool,
    pub previous: bool,
    pub play: bool,
    pub next: bool,
    /// BD's hideDisabled: no buttons that can't do anything.
    pub hide_disabled: bool,
}

impl Default for Shown {
    fn default() -> Self {
        Shown {
            art: true,
            album: true,
            seek: true,
            shuffle: true,
            repeat: true,
            volume: true,
            volume_open: false,
            add_by: false,
            share: false,
            previous: true,
            play: true,
            next: true,
            hide_disabled: false,
        }
    }
}

/// One of the player's 32 px icon buttons.
fn player_button(id: &str, icon: &str, label: &str) -> Value {
    let mut button = ui::icon_button(id, icon, label);
    button["width"] = json!(32);
    button
}

/// Shuffle or repeat, on a light green wash while on.
fn toggled(mut button: Value, on: bool) -> Value {
    if on {
        button["selected"] = json!(true);
        button["tone"] = json!("success");
    }
    button
}

/// The player's tree: its info row, seek bar and buttons.
pub fn player(now: &Playing, shown: Shown) -> Value {
    let mut rows = Vec::new();
    let mut lines = Vec::new();
    let (by, on) = if shown.add_by { ("by ", "on ") } else { ("", "") };
    if !now.artists.is_empty() {
        lines.push(format!("{by}{}", now.artists.join(", ")));
    }
    if shown.album && !now.album.is_empty() {
        lines.push(format!("{on}{}", now.album));
    }
    let art = if shown.art && now.art.starts_with("https://") { now.art.as_str() } else { "" };
    let mut info = ui::list_choice("song", art, &now.track, &lines.join("\n"), false, false);
    info["small"] = json!(true);
    info["width"] = json!(40);
    if !art.is_empty() {
        info["hover_src"] = json!(art);
    }
    info["tooltip"] = json!(ui::clip(&format!("Open {} in Spotify", now.track), 256));
    rows.push(ui::row([info]));
    if shown.seek && now.duration > 0 {
        let mut bar = ui::progress("", now.position.min(now.duration) as f64, 0.0, now.duration as f64, "normal");
        bar["id"] = json!("seek");
        bar["fill"] = json!(true);
        bar["small"] = json!(true);
        rows.push(ui::row([bar]));
        rows.push(ui::row([ui::muted(&clock(now.position.min(now.duration))), ui::at_end(ui::muted(&clock(now.duration)))]));
    }
    let mut buttons = Vec::new();
    // A song without a track id has no link to share; a device without a
    // volume can't be set (BD's hideDisabled hides both).
    let can_share = now.uri.starts_with("spotify:track:");
    if shown.share && (can_share || !shown.hide_disabled) {
        buttons.push(player_button("share", "link", "Share"));
    }
    if shown.shuffle {
        buttons.push(toggled(player_button("shuffle", "shuffle", if now.shuffle { "Disable shuffle" } else { "Enable shuffle" }), now.shuffle));
    }
    if shown.previous {
        buttons.push(player_button("previous", "previous", "Previous"));
    }
    if shown.play {
        buttons.push(if now.playing { player_button("toggle", "pause", "Pause") } else { player_button("toggle", "play", "Play") });
    }
    if shown.next {
        buttons.push(player_button("next", "next", "Next"));
    }
    if shown.repeat {
        let (icon, label, on) = match now.repeat.as_str() {
            "context" => ("repeat", "Repeat song", true),
            "track" => ("repeat-one", "Disable repeat", true),
            _ => ("repeat", "Enable repeat", false),
        };
        buttons.push(toggled(player_button("repeat", icon, label), on));
    }
    let volume = shown.volume && (now.volume >= 0 || !shown.hide_disabled);
    if volume {
        buttons.push(toggled(player_button("volume", if now.volume == 0 { "volume-off" } else { "volume" }, "Volume"), shown.volume_open));
    }
    let mut controls = ui::row(buttons);
    controls["center"] = json!(true);
    rows.push(controls);
    if volume && shown.volume_open {
        let mut bar = ui::progress("", now.volume.clamp(0, 100) as f64, 0.0, 100.0, "normal");
        bar["id"] = json!("volume.set");
        bar["fill"] = json!(true);
        bar["small"] = json!(true);
        bar["tooltip"] = json!(format!("Volume {}%", now.volume.clamp(0, 100)));
        rows.push(ui::row([bar]));
    }
    ui::tree(rows)
}

/// Previous, play or pause, and next: the voice panel's and the message box's.
fn transport(playing: bool) -> Vec<Value> {
    vec![
        ui::icon_button("previous", "previous", "Previous"),
        if playing { ui::icon_button("toggle", "pause", "Pause") } else { ui::icon_button("toggle", "play", "Play") },
        ui::icon_button("next", "next", "Next"),
    ]
}

#[derive(Default)]
struct Controls {
    host: Host,
    now: Playing,
    /// When the song's position was last read (the app's clock).
    read_at: u64,
    /// When it was paused, for hiding the player five minutes later.
    paused_at: Option<u64>,
    /// The tick's interval while one runs.
    ticking: Option<u64>,
    volume_open: bool,
    /// How many times what plays was asked again after Spotify said no.
    now_retries: u32,
}

impl Controls {
    fn shown(&self) -> Shown {
        Shown {
            art: self.host.boolean("art"),
            album: self.host.boolean("album"),
            seek: self.host.boolean("seek"),
            shuffle: self.host.boolean("shuffle"),
            repeat: self.host.boolean("repeat"),
            volume: self.host.boolean("volume"),
            volume_open: self.volume_open,
            add_by: self.host.boolean("add_by"),
            share: self.host.boolean("share"),
            previous: self.host.boolean("previous_button"),
            play: self.host.boolean("play_button"),
            next: self.host.boolean("next_button"),
            hide_disabled: self.host.boolean("hide_disabled"),
        }
    }

    /// Asks what plays; an answer that comes at once is taken now.
    fn ask_now(&mut self) {
        if let Some(answer) = self.host.ask(method::SPOTIFY_NOW, json!({}), "now") {
            self.took_now(answer);
            self.draw();
        }
    }

    /// What `spotify.now` answered. A refusal here is no control the person
    /// asked for, so it isn't toasted: the question goes again a little later
    /// (the link may not have been lent yet), a few times.
    fn took_now(&mut self, answer: HostReturn) {
        match answer {
            HostReturn::Ok(value) => {
                self.now_retries = 0;
                self.took(Playing::read(&value));
            }
            _ if self.now_retries < NOW_RETRIES => {
                self.now_retries += 1;
                let wait = 2000u64 << self.now_retries;
                kit::post(method::TIMERS_AFTER, json!({ "interval_ms": wait, "tag": "now" }));
            }
            _ => {}
        }
    }

    /// Took in a new state: the position counts on from now.
    fn took(&mut self, now: Playing) {
        let at = kit::now_ms();
        if now.playing {
            self.paused_at = None;
        } else if self.now.playing || self.paused_at.is_none() {
            self.paused_at = Some(at);
        }
        self.now = now;
        self.read_at = at;
    }

    /// The position now, counted on from the last read while it plays.
    fn position(&self, at: u64) -> u64 {
        if self.now.playing { self.now.position + at.saturating_sub(self.read_at) } else { self.now.position }
    }

    fn draw(&mut self) {
        let at = kit::now_ms();
        let mut now = self.now.clone();
        now.position = self.position(at).min(now.duration.max(now.position));
        let idle = self.paused_at.is_some_and(|paused| at.saturating_sub(paused) >= IDLE_MS);
        if now.track.is_empty() || idle {
            ui::clear_slot("account.panel");
        } else {
            ui::set_slot("account.panel", player(&now, self.shown()));
        }
        if self.host.boolean("panel") && !now.track.is_empty() {
            ui::set_slot("voice.panel", ui::tree([ui::row(transport(now.playing))]));
        } else {
            ui::clear_slot("voice.panel");
        }
        if self.host.boolean("composer") && !now.track.is_empty() {
            let buttons = transport(now.playing).into_iter().skip(1).collect::<Vec<_>>();
            ui::set_slot("composer", ui::tree([ui::row(buttons)]));
        } else {
            ui::clear_slot("composer");
        }
        if self.host.boolean("title") && now.playing && !now.track.is_empty() {
            kit::post("window.set_title", json!({ "suffix": ui::clip(&format!("♪ {}", now.track), 32) }));
        } else {
            kit::post("window.set_title", json!({}));
        }
        // The time played counts on each second while it plays, as Vencord's
        // does; a paused player ticks once a minute to go after five.
        let tick = !now.track.is_empty() && (now.playing || !idle);
        let every = if now.playing && self.host.boolean("seek") { 1000 } else { 60_000 };
        let wanted = tick.then_some(every);
        if wanted != self.ticking {
            if self.ticking.is_some() {
                kit::post(method::TIMERS_CANCEL, json!({ "tag": "tick" }));
            }
            if let Some(every) = wanted {
                kit::post(method::TIMERS_EVERY, json!({ "interval_ms": every, "tag": "tick" }));
            }
            self.ticking = wanted;
        }
    }

    fn act(&mut self, what: &str, value: &str) {
        let step = self.host.integer("step").clamp(1, 50);
        let at = kit::now_ms();
        let (call, payload) = match what {
            "toggle" if self.now.playing => (method::SPOTIFY_PAUSE, json!({})),
            "toggle" => (method::SPOTIFY_PLAY, json!({})),
            "next" => (method::SPOTIFY_NEXT, json!({})),
            "previous" if self.host.boolean("previous_button_restarts_track") && self.position(at) > 3000 => {
                self.now.position = 0;
                self.read_at = at;
                (method::SPOTIFY_SEEK, json!({ "position_ms": 0 }))
            }
            "previous" => (method::SPOTIFY_PREVIOUS, json!({})),
            "shuffle" => (method::SPOTIFY_SHUFFLE, json!({ "on": !self.now.shuffle })),
            "repeat" => {
                let next = match self.now.repeat.as_str() {
                    "off" => "context",
                    "context" => "track",
                    _ => "off",
                };
                self.now.repeat = next.to_owned();
                (method::SPOTIFY_REPEAT, json!({ "mode": next }))
            }
            "seek" => {
                let Ok(position) = value.parse::<f64>() else { return };
                self.now.position = position.max(0.0) as u64;
                self.read_at = at;
                (method::SPOTIFY_SEEK, json!({ "position_ms": self.now.position }))
            }
            "volume" => {
                self.volume_open = !self.volume_open;
                self.draw();
                return;
            }
            "volume.set" | "louder" | "quieter" => {
                let base = if self.now.volume < 0 { 50 } else { self.now.volume };
                let percent = match what {
                    "louder" => base + step,
                    "quieter" => base - step,
                    _ => value.parse::<f64>().map_or(base, |v| v.round() as i64),
                }
                .clamp(0, 100);
                self.now.volume = percent;
                (method::SPOTIFY_VOLUME, json!({ "percent": percent }))
            }
            "share" => {
                // BD's Share: the song's page on the clipboard.
                match self.now.link(false) {
                    Some(link) => {
                        kit::post(method::CLIPBOARD_WRITE, json!({ "text": link }));
                        ui::toast("Song URL was copied to clipboard");
                    }
                    None => ui::toast("Song URL could not be copied to clipboard"),
                }
                return;
            }
            "song" => {
                if let Some(link) = self.now.link(self.host.boolean("use_spotify_uris")) {
                    self.host.ask(method::OPEN_URL, json!({ "url": link }), "open");
                }
                return;
            }
            _ => return,
        };
        if what == "toggle" {
            self.now.position = self.position(at);
            self.read_at = at;
            self.now.playing = !self.now.playing;
        }
        if what == "shuffle" {
            self.now.shuffle = !self.now.shuffle;
        }
        self.host.ask(call, payload, "control");
        self.draw();
    }
}

impl Controls {
    /// The page: the manifest's settings in groups, Vencord's own three
    /// first, then the player, its buttons (BD's list) and the other places.
    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Controls", [form(&["use_spotify_uris", "previous_button_restarts_track", "step"])]);
        rows.extend(ui::group("Player", [form(&["art", "album", "add_by", "seek"])]));
        rows.extend(ui::group("Buttons", [form(&["share", "shuffle", "previous_button", "play_button", "next_button", "repeat", "volume", "hide_disabled"])]));
        rows.extend(ui::group("Elsewhere", [form(&["panel", "composer", "title"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for Controls {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.page();
        self.ask_now();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = answers.touched();
        for (tag, answer) in answers.replies {
            match (tag.as_str(), answer) {
                ("now", answer) => {
                    self.took_now(answer);
                    redraw = true;
                }
                ("control" | "open", HostReturn::Ok(_)) => {}
                (_, HostReturn::Error { message }) | (_, HostReturn::Denied { reason: message }) => {
                    ui::toast(&format!("Couldn't control Spotify: {message}"));
                }
                _ => {}
            }
        }
        if redraw {
            self.draw();
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "tick" {
            self.draw();
        } else if tag == "now" {
            self.ask_now();
        }
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "spotify_state" {
            let heard = Playing::read(event.payload());
            if heard.track.is_empty() && !self.now.track.is_empty() {
                // The session's activity goes when Spotify pauses; Vencord's
                // store keeps the track and device, so the player stays,
                // frozen, and the player's own state is asked for what it is.
                let mut paused = self.now.clone();
                paused.position = self.position(kit::now_ms()).min(paused.duration.max(paused.position));
                paused.playing = false;
                self.took(paused);
                self.draw();
                self.ask_now();
            } else {
                self.took(heard);
                self.draw();
            }
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.page();
                }
            }
            Input::Widget { id, value, .. } => self.act(&id, &value),
            Input::Keybind { action } => self.act(&action, ""),
            _ => {}
        }
    }
}

yapfast_plugin!(Controls);

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Playing {
        Playing::read(&json!({ "playing": true, "track": "Song", "artists": ["A", "B"], "album": "LP",
            "duration_ms": 125000, "position_ms": 61000, "shuffle": true, "repeat": "track",
            "album_art": "https://i.scdn.co/image/x", "uri": "spotify:track:abc" }))
    }

    #[test]
    fn the_player_is_vencords() {
        let tree = player(&song(), Shown { add_by: true, ..Shown::default() });
        let text = tree.to_string();
        let info = &tree["rows"][0]["cells"][0];
        assert_eq!((info["kind"].as_str(), info["text"].as_str()), (Some("item"), Some("Song")));
        assert_eq!(info["description"], "by A, B\non LP");
        assert_eq!(info["src"], "https://i.scdn.co/image/x");
        assert!(text.contains("\"1:01\"") && text.contains("\"2:05\""), "{text}");
        let buttons = &tree["rows"][3];
        assert_eq!(buttons["center"], true);
        let icons: Vec<&str> = buttons["cells"].as_array().unwrap().iter().map(|b| b["icon"].as_str().unwrap()).collect();
        assert_eq!(icons, ["shuffle", "previous", "pause", "next", "repeat-one", "volume"]);
        assert_eq!(buttons["cells"][0]["selected"], true, "shuffle is on");
        assert_eq!(buttons["cells"][4]["selected"], true, "repeat is on");
    }

    #[test]
    fn bds_buttons_and_words_can_go() {
        let shown = Shown { share: true, previous: false, next: false, ..Shown::default() };
        let tree = player(&song(), shown);
        assert_eq!(tree["rows"][0]["cells"][0]["description"], "A, B\nLP");
        let icons: Vec<&str> = tree["rows"][3]["cells"].as_array().unwrap().iter().map(|b| b["icon"].as_str().unwrap()).collect();
        assert_eq!(icons, ["link", "shuffle", "pause", "repeat-one", "volume"]);
        // A device with no volume: Hide disabled buttons drops Volume.
        let mut quiet = song();
        quiet.volume = -1;
        quiet.uri.clear();
        let tree = player(&quiet, Shown { hide_disabled: true, share: true, ..Shown::default() });
        let icons: Vec<&str> = tree["rows"][3]["cells"].as_array().unwrap().iter().map(|b| b["icon"].as_str().unwrap()).collect();
        assert_eq!(icons, ["shuffle", "previous", "pause", "next", "repeat-one"]);
    }

    #[test]
    fn links_open_the_song() {
        assert_eq!(song().link(false).as_deref(), Some("https://open.spotify.com/track/abc"));
        assert_eq!(song().link(true).as_deref(), Some("spotify:track:abc"));
    }
}
