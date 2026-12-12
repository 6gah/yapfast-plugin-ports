//! Custom Sounds: replace Discord's sounds with ones you pick, nothing until you do.
//!
//! Re-implemented from the behaviour of Equicord's CustomSounds (GPL-3.0,
//! https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/customSounds):
//! each sound has an override that is off until it is switched on
//! (`makeEmptyOverride`: `enabled: false, selectedSound: "default"`,
//! `volume: 100`). Switched on, it plays the sound at its own volume, or a
//! file of the person's (Sound Source: Custom) from the files they uploaded.
//! `getCustomSoundURL` is what Yapfast's `sounds.replace` does here: the
//! plugin tells Yapfast, for each of its sounds, what to play while it runs,
//! and `sounds.clear` puts one back. Files are kept in the plugin's storage,
//! as the original keeps them in its DataStore, and handed over again as the
//! plugin starts (`preloadDataURIs`). Overrides are kept by Discord's sound
//! ids, so the original's Export file imports here and back.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::base64;

/// Each sound the app plays: its event, the name the original lists it by,
/// and Discord's id for it, in the original's order (by name).
pub const SOUNDS: [(&str, &str, &str); 12] = [
    ("deafen", "Deafen", "deafen"),
    ("mention", "Mention", "mention1"),
    ("message", "Message", "message1"),
    ("mute", "Mute", "mute"),
    ("stream_stop", "Stream Ended", "stream_ended"),
    ("stream_start", "Stream Started", "stream_started"),
    ("viewer_join", "Stream User Joined", "stream_user_joined"),
    ("viewer_leave", "Stream User Left", "stream_user_left"),
    ("undeafen", "Undeafen", "undeafen"),
    ("unmute", "Unmute", "unmute"),
    ("join", "User Join", "user_join"),
    ("leave", "User Leave", "user_leave"),
];

/// The largest file Yapfast takes inside one call: what a sound handed over
/// again at every start may be.
pub const MOST_BYTES: u64 = 761_856;

/// What one stored chunk of a file holds: a multiple of 3, so the chunks'
/// base64 joins into the whole file's.
const CHUNK: usize = 384 * 1024;

/// The most one `http.read` answers.
const PIECE: u64 = 512 * 1024;

/// One sound's override, as the original keeps it (`SoundOverride`).
#[derive(Clone, Debug, PartialEq)]
pub struct Override {
    pub enabled: bool,
    /// `default` or `custom`.
    pub selected: String,
    pub volume: u8,
    pub file: Option<String>,
}

impl Default for Override {
    /// `makeEmptyOverride`.
    fn default() -> Self {
        Override { enabled: false, selected: "default".into(), volume: 100, file: None }
    }
}

impl Override {
    pub fn read(value: &Value) -> Override {
        Override {
            enabled: value["enabled"] == true,
            selected: match value["selectedSound"].as_str() {
                Some("custom") => "custom".into(),
                _ => "default".into(),
            },
            volume: value["volume"].as_u64().map_or(100, |volume| volume.min(100) as u8),
            file: value["selectedFileId"].as_str().filter(|id| !id.is_empty()).map(str::to_owned),
        }
    }

    pub fn write(&self) -> Value {
        json!({ "enabled": self.enabled, "selectedSound": self.selected, "volume": self.volume, "selectedFileId": self.file })
    }
}

/// What `sounds.replace` is asked for an override, with the file's base64
/// when it plays one: `None` puts the sound back (`sounds.clear`), as the
/// original returns before touching a sound that is off, or a custom one
/// whose file is gone.
pub fn replacement(event: &str, over: &Override, file: Option<&str>) -> Option<Value> {
    if !over.enabled {
        return None;
    }
    if over.selected == "custom" {
        let file = file?;
        return Some(json!({ "event": event, "sound_base64": file, "volume": over.volume }));
    }
    Some(json!({ "event": event, "volume": over.volume }))
}

/// The sounds a search shows: by name or by id, any case.
pub fn matches(query: &str, name: &str, id: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty() || name.to_lowercase().contains(&query) || id.to_lowercase().contains(&query)
}

/// The settings an import file holds, by Discord's id: the original's
/// `{ overrides: [{ id, enabled, selectedSound, selectedFileId, volume }] }`.
pub fn imported(text: &str) -> Result<Vec<(String, Override)>, String> {
    let file: Value = json::from_str(text).map_err(|error| error.to_string())?;
    let Some(overrides) = file["overrides"].as_array() else {
        return Err("it has no overrides".into());
    };
    Ok(overrides
        .iter()
        .filter_map(|setting| Some((setting["id"].as_str()?.to_owned(), Override::read(setting))))
        .collect())
}

/// A file being read in with `http.read`: its kept body, its name, what it
/// is for, and the bytes so far.
struct Reading {
    body: u64,
    name: String,
    /// Discord's id of the sound it was uploaded for, or `import` for
    /// settings.
    target: String,
    bytes: Vec<u8>,
}

#[derive(Default)]
struct Sounds {
    host: Host,
    search: String,
    reading: Option<Reading>,
    /// Whether a refusal from Yapfast was said.
    said: bool,
}

impl Sounds {
    fn over(&self, id: &str) -> Override {
        self.host.get::<Value>(&format!("o.{id}")).map(|value| Override::read(&value)).unwrap_or_default()
    }

    fn put_over(&mut self, id: &str, over: &Override) {
        self.host.put(&format!("o.{id}"), &over.write());
    }

    /// The uploaded files: `(id, name, chunks)`.
    fn files(&self) -> Vec<(String, String, u64)> {
        self.host
            .get::<Value>("files")
            .and_then(|files| files.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|file| {
                Some((file["id"].as_str()?.to_owned(), file["name"].as_str().unwrap_or("sound").to_owned(), file["chunks"].as_u64().unwrap_or(1)))
            })
            .collect()
    }

    /// A file's bytes, base64, as they were uploaded.
    fn file(&self, id: &str) -> Option<String> {
        let (_, _, chunks) = self.files().into_iter().find(|(known, _, _)| known == id)?;
        let mut whole = String::new();
        for at in 0..chunks {
            whole.push_str(&self.host.get::<String>(&format!("file.{id}.{at}"))?);
        }
        Some(whole)
    }

    /// Tells Yapfast what one sound plays now.
    fn apply(&mut self, event: &str, id: &str) {
        let over = self.over(id);
        let file = over.file.as_deref().and_then(|file| self.file(file));
        let answer = match replacement(event, &over, file.as_deref()) {
            Some(payload) => self.host.ask(method::SOUNDS_REPLACE, payload, "replace"),
            None => self.host.ask(method::SOUNDS_CLEAR, json!({ "event": event }), "replace"),
        };
        if let Some(answer) = answer {
            self.reply("replace", answer);
        }
    }

    fn apply_all(&mut self) {
        for (event, _, id) in SOUNDS {
            self.apply(event, id);
        }
    }

    /// Preview, as `previewSound`: the sound as it is when the override is
    /// off or on Default, the file at its volume when on Custom.
    fn preview(&mut self, event: &str, id: &str) {
        let over = self.over(id);
        if over.enabled && over.selected == "custom" {
            match over.file.as_deref().and_then(|file| self.file(file)) {
                Some(file) => kit::post(method::AUDIO_PLAY, json!({ "sound_base64": file, "volume": over.volume })),
                None => ui::toast("No custom sound file available for preview"),
            }
            return;
        }
        kit::post(method::AUDIO_PLAY_BUILTIN, json!({ "sound": event }));
    }

    fn draw(&self) {
        let mut rows = vec![
            ui::row([ui::end_buttons([
                ui::small(ui::primary("import", "Import")),
                ui::small(ui::secondary("export", "Export")),
                ui::small(ui::danger("reset", "Reset all")),
                ui::small(ui::ghost("debug", "Debug")),
            ])]),
            ui::row([ui::caption("Search Sounds")]),
            ui::row([ui::input("search", "Search by name or ID", &self.search)]),
        ];
        let files = self.files();
        for (_, name, id) in SOUNDS {
            if !matches(&self.search, name, id) {
                continue;
            }
            let over = self.over(id);
            rows.push(ui::row([ui::switch(&format!("on.{id}"), name, "", over.enabled)]));
            if !over.enabled {
                continue;
            }
            rows.push(ui::end_buttons([ui::small(ui::primary(&format!("preview.{id}"), "Preview"))]));
            rows.push(ui::row([ui::slider(&format!("volume.{id}"), "Volume", f64::from(over.volume), 0.0, 100.0)]));
            let source = if over.selected == "custom" { "Custom" } else { "Default" };
            rows.push(ui::row([ui::setting("Sound source", "", ui::dropdown(&format!("source.{id}"), "", &["Default", "Custom"], source))]));
            if over.selected != "custom" {
                continue;
            }
            let mut names: Vec<&str> = vec!["Select a file..."];
            names.extend(files.iter().map(|(_, name, _)| name.as_str()));
            let chosen = over
                .file
                .as_ref()
                .and_then(|file| files.iter().find(|(known, _, _)| known == file))
                .map_or("Select a file...", |(_, name, _)| name.as_str());
            rows.push(ui::row([ui::setting("Custom file", "", ui::dropdown(&format!("file.{id}"), "", &names, chosen))]));
            let mut buttons = vec![ui::small(ui::secondary(&format!("upload.{id}"), "Upload new"))];
            if over.file.as_ref().is_some_and(|file| files.iter().any(|(known, _, _)| known == file)) {
                buttons.push(ui::small(ui::danger(&format!("delete.{id}"), "Delete selected file")));
            }
            rows.push(ui::end_buttons(buttons));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn page_input(&mut self, id: &str, value: &str) {
        let sound = |rest: &str| SOUNDS.into_iter().find(|(_, _, known)| *known == rest);
        if id == "#opened" {
            self.draw();
            return;
        }
        if id == "search" {
            self.search = value.to_owned();
        } else if id == "import" {
            self.open("import", "settings to import", &["json"]);
            return;
        } else if id == "export" {
            self.export();
            return;
        } else if id == "reset" {
            for (_, _, id) in SOUNDS {
                self.put_over(id, &Override::default());
            }
            self.apply_all();
            ui::toast("All overrides reset successfully!");
        } else if id == "debug" {
            self.debug();
            return;
        } else if let Some((event, _, sound)) = id.strip_prefix("on.").and_then(sound) {
            let mut over = self.over(sound);
            over.enabled = value == "true";
            self.put_over(sound, &over);
            self.apply(event, sound);
        } else if let Some((event, _, sound)) = id.strip_prefix("preview.").and_then(sound) {
            self.preview(event, sound);
            return;
        } else if let Some((event, _, sound)) = id.strip_prefix("volume.").and_then(sound) {
            let Ok(volume) = value.parse::<f64>() else { return };
            let mut over = self.over(sound);
            over.volume = volume.round().clamp(0.0, 100.0) as u8;
            self.put_over(sound, &over);
            self.apply(event, sound);
            return;
        } else if let Some((event, _, sound)) = id.strip_prefix("source.").and_then(sound) {
            let mut over = self.over(sound);
            over.selected = if value == "Custom" { "custom".into() } else { "default".into() };
            self.put_over(sound, &over);
            self.apply(event, sound);
        } else if let Some((event, _, sound)) = id.strip_prefix("file.").and_then(sound) {
            let mut over = self.over(sound);
            over.file = self.files().into_iter().find(|(_, name, _)| name == value).map(|(id, _, _)| id);
            self.put_over(sound, &over);
            self.apply(event, sound);
        } else if let Some((_, name, sound)) = id.strip_prefix("upload.").and_then(sound) {
            self.open(sound, &format!("a sound for {name}"), &["wav", "ogg", "mp3"]);
            return;
        } else if let Some((event, _, sound)) = id.strip_prefix("delete.").and_then(sound) {
            let mut over = self.over(sound);
            if let Some(file) = over.file.take() {
                self.drop_file(&file);
                over.selected = "default".into();
                self.put_over(sound, &over);
                self.apply(event, sound);
                ui::toast("File deleted successfully");
            }
        } else {
            return;
        }
        self.draw();
    }

    fn open(&mut self, target: &str, title: &str, extensions: &[&str]) {
        if self.reading.is_some() {
            return;
        }
        if let Some(answer) = self.host.ask(method::FILES_OPEN, json!({ "title": title, "extensions": extensions }), &format!("open.{target}")) {
            self.reply(&format!("open.{target}"), answer);
        }
    }

    fn drop_file(&mut self, id: &str) {
        let mut files = self.host.get::<Value>("files").and_then(|v| v.as_array().cloned()).unwrap_or_default();
        let chunks = self.files().into_iter().find(|(known, _, _)| known == id).map_or(0, |(_, _, chunks)| chunks);
        files.retain(|file| file["id"].as_str() != Some(id));
        self.host.put("files", &Value::Array(files));
        for at in 0..chunks {
            self.host.remove(&format!("file.{id}.{at}"));
        }
    }

    /// Keeps an uploaded file, in chunks one call carries.
    fn keep_file(&mut self, name: &str, bytes: &[u8]) -> String {
        let mut files = self.host.get::<Value>("files").and_then(|v| v.as_array().cloned()).unwrap_or_default();
        let id = files.iter().filter_map(|file| file["id"].as_str()?.parse::<u64>().ok()).max().map_or(1, |n| n + 1).to_string();
        let chunks: Vec<&[u8]> = bytes.chunks(CHUNK).collect();
        for (at, chunk) in chunks.iter().enumerate() {
            self.host.put(&format!("file.{id}.{at}"), &base64::encode(chunk));
        }
        files.push(json!({ "id": id, "name": ui::clip(name, 60), "chunks": chunks.len() }));
        self.host.put("files", &Value::Array(files));
        id
    }

    fn export(&mut self) {
        let overrides: Vec<Value> = SOUNDS
            .iter()
            .filter_map(|(_, _, id)| {
                let over = self.over(id);
                (over.enabled || over.selected != "default").then(|| {
                    json!({ "id": id, "enabled": over.enabled, "selectedSound": over.selected, "selectedFileId": over.file, "volume": over.volume })
                })
            })
            .collect();
        let count = overrides.len();
        let payload = json!({
            "overrides": overrides,
            "__note": "Audio files are not included in exports and will need to be re-uploaded after import",
        });
        let text = json::to_string_pretty(&payload).unwrap_or_default();
        if let Some(answer) = self.host.ask(method::FILES_SAVE, json!({ "name": "customSounds-settings.json", "text": text }), &format!("export.{count}")) {
            self.reply(&format!("export.{count}"), answer);
        }
    }

    fn debug(&self) {
        let files = self.files();
        yapfast_pdk::log::info(format!("[CustomSounds] Stored files: {}", files.len()));
        for (id, name, chunks) in &files {
            yapfast_pdk::log::info(format!("[CustomSounds] File {id}: {name}, {chunks} chunk(s)"));
        }
        let mut enabled = 0;
        for (_, name, id) in SOUNDS {
            let over = self.over(id);
            enabled += usize::from(over.enabled);
            yapfast_pdk::log::info(format!(
                "[CustomSounds] {id} ({name}): enabled {}, selectedSound {}, selectedFileId {:?}, volume {}",
                over.enabled, over.selected, over.file, over.volume
            ));
        }
        yapfast_pdk::log::info(format!("[CustomSounds] Total enabled overrides: {enabled}"));
    }

    /// The next piece of the file being read, or what to do with it whole.
    fn read_on(&mut self) {
        let Some(reading) = &self.reading else { return };
        let payload = json!({ "body": reading.body, "offset": reading.bytes.len(), "length": PIECE });
        if let Some(answer) = self.host.ask(method::HTTP_READ, payload, "read") {
            self.reply("read", answer);
        }
    }

    fn read_whole(&mut self, reading: Reading) {
        kit::post(method::HTTP_RELEASE, json!({ "body": reading.body }));
        if reading.target == "import" {
            match imported(&String::from_utf8_lossy(&reading.bytes)) {
                Ok(overrides) => {
                    for (_, _, id) in SOUNDS {
                        self.put_over(id, &Override::default());
                    }
                    for (id, over) in overrides {
                        if SOUNDS.iter().any(|(_, _, known)| *known == id) {
                            self.put_over(&id, &over);
                        }
                    }
                    self.apply_all();
                    ui::toast("Settings imported successfully!");
                }
                Err(_) => ui::toast("Error importing settings. Check console for details."),
            }
            self.draw();
            return;
        }
        let Some((event, _, sound)) = SOUNDS.into_iter().find(|(_, _, id)| *id == reading.target) else { return };
        let id = self.keep_file(&reading.name, &reading.bytes);
        let mut over = self.over(sound);
        over.file = Some(id);
        over.selected = "custom".into();
        self.put_over(sound, &over);
        self.apply(event, sound);
        ui::toast(&format!("File uploaded successfully: {}", reading.name));
        self.draw();
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "replace" {
            if let HostReturn::Denied { reason } | HostReturn::Error { message: reason } = answer
                && !self.said
            {
                self.said = true;
                ui::toast(&format!("Couldn't change the sound: {reason}"));
            }
            return;
        }
        if let Some(count) = tag.strip_prefix("export.") {
            match answer {
                HostReturn::Ok(saved) if saved["saved"] == true => {
                    ui::toast(&format!("Exported {count} settings (audio files not included)"));
                }
                HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                    ui::toast(&format!("Couldn't export: {reason}"));
                }
                _ => {}
            }
            return;
        }
        if let Some(target) = tag.strip_prefix("open.") {
            let opened = match answer {
                HostReturn::Ok(opened) => opened,
                HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                    ui::toast(&format!("Error uploading file: {reason}"));
                    return;
                }
                _ => return,
            };
            let Some(body) = opened["body"].as_u64().filter(|_| opened["opened"] == true) else { return };
            let name = opened["name"].as_str().unwrap_or("sound").to_owned();
            let bytes = opened["bytes"].as_u64().unwrap_or(0);
            let limit = if target == "import" { 1 << 20 } else { MOST_BYTES };
            if bytes > limit {
                kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                ui::toast(&format!(
                    "{name} is {} KB: Yapfast takes a sound up to {} KB, and plays its first 10 seconds",
                    bytes.div_ceil(1024),
                    MOST_BYTES / 1024
                ));
                return;
            }
            if target != "import" {
                ui::toast("Uploading file...");
            }
            self.reading = Some(Reading { body, name, target: target.to_owned(), bytes: Vec::new() });
            self.read_on();
            return;
        }
        if tag == "read" {
            let Some(mut reading) = self.reading.take() else { return };
            let piece = match answer {
                HostReturn::Ok(piece) => piece,
                HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                    kit::post(method::HTTP_RELEASE, json!({ "body": reading.body }));
                    ui::toast(&format!("Error uploading file: {reason}"));
                    return;
                }
                _ => return,
            };
            if let Some(data) = piece["data_base64"].as_str().and_then(base64::decode) {
                reading.bytes.extend_from_slice(&data);
            }
            if piece["eof"] == true || reading.bytes.len() as u64 >= MOST_BYTES.max(1 << 20) {
                self.read_whole(reading);
            } else {
                self.reading = Some(reading);
                self.read_on();
            }
        }
    }
}

impl Plugin for Sounds {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        // `preloadDataURIs`: every override that is on is handed over again;
        // the others are Yapfast's own already, since a plugin's
        // replacements go when it stops.
        for (event, _, id) in SOUNDS {
            if self.over(id).enabled {
                self.apply(event, id);
            }
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, value, .. } = input
            && slot == "settings.page"
        {
            self.page_input(&id, &value);
        }
    }
}

yapfast_plugin!(Sounds);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_override_is_off_until_switched_on() {
        let over = Override::default();
        assert!(!over.enabled);
        assert_eq!(over.selected, "default");
        assert_eq!(over.volume, 100);
        assert_eq!(replacement("message", &over, None), None);
    }

    #[test]
    fn on_it_plays_the_sound_at_its_volume_or_the_file() {
        let on = Override { enabled: true, volume: 40, ..Override::default() };
        assert_eq!(replacement("message", &on, None), Some(json!({ "event": "message", "volume": 40 })));
        let custom = Override { selected: "custom".into(), file: Some("1".into()), ..on.clone() };
        assert_eq!(
            replacement("join", &custom, Some("UklGRg==")),
            Some(json!({ "event": "join", "sound_base64": "UklGRg==", "volume": 40 }))
        );
        // A custom sound whose file is gone plays the sound as it is.
        assert_eq!(replacement("join", &custom, None), None);
    }

    #[test]
    fn the_originals_export_reads_back() {
        let text = r#"{"overrides":[{"id":"message1","enabled":true,"selectedSound":"custom","selectedFileId":"abc","volume":30},
            {"id":"user_join","enabled":false,"selectedSound":"default","volume":100}],"__note":"x"}"#;
        let read = imported(text).unwrap();
        assert_eq!(read[0].0, "message1");
        assert_eq!(read[0].1, Override { enabled: true, selected: "custom".into(), volume: 30, file: Some("abc".into()) });
        assert!(imported("{}").is_err());
        assert!(imported("nope").is_err());
    }

    #[test]
    fn a_search_finds_by_name_or_id() {
        assert!(matches("strEAM", "Stream Started", "stream_started"));
        assert!(matches("mention1", "Mention", "mention1"));
        assert!(!matches("join", "Mute", "mute"));
        assert!(matches("  ", "Mute", "mute"));
    }

    #[test]
    fn chunks_join_into_the_whole_file() {
        let bytes: Vec<u8> = (0..(CHUNK * 2 + 17)).map(|at| at as u8).collect();
        let joined: String = bytes.chunks(CHUNK).map(base64::encode).collect();
        assert_eq!(joined, base64::encode(&bytes));
    }
}
