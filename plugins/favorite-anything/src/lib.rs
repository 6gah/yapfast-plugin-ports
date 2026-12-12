//! Favorite Anything: favourites in a picker tab.
//!
//! Re-implemented from the behaviour of Equicord's FavoriteAnything and
//! GifCollections (GPL-3.0) and BetterDiscord's FavoriteMedia; no code of them
//! is used. Yapfast hands a plugin a message's text but not its files'
//! addresses, so a favourite is a message's links (a GIF from Tenor or Giphy,
//! a picture link) or its text, sent again as text: Discord shows the link's
//! picture as it always does.

use std::collections::BTreeMap;

use kit::{Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::base64;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The settings page: captions over the manifest form, as the original groups them.
const SECTIONS: &[(&str, &[&str])] = &[("Favouriting", &["click", "whole", "files", "folder", "prevent_duplicates"]), ("The tab", &["most", "newest", "folder_sort", "folder_order", "copy_button", "skip_confirm"])];


#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Favourite {
    pub text: String,
    pub folder: String,
    /// A file's `media` address, which `media.get` reads, for a favourited file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<String>,
}

/// The links in a message's text.
pub fn links(body: &str) -> Vec<String> {
    body.split(|c: char| c.is_whitespace() || c == '<' || c == '>')
        .filter(|word| word.starts_with("https://") || word.starts_with("http://"))
        .map(|word| word.trim_end_matches([')', '.', ',']).to_owned())
        .collect()
}

/// A favourite's label on its button.
pub fn label(text: &str) -> String {
    let shown = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
        .unwrap_or(text);
    let shown = shown.strip_prefix("www.").unwrap_or(shown);
    ui::clip(&shown.replace('\n', " "), 48)
}

#[derive(Default)]
struct Favourites {
    host: Host,
    room: String,
    /// What the tab's search field holds.
    query: String,
    /// What the open "Are you sure?" dialog confirms: `del.<index>`, `reset` or `import`.
    confirming: Option<String>,
    /// An imported file's body while it is read.
    reading: Option<u64>,
}

/// Folder names in the order the sort settings ask: by name, by when the
/// folder got its first favourite (creation) or its last one (modified).
pub fn sort_folders(mut folders: Vec<(String, Vec<(usize, Favourite)>)>, by: &str, descending: bool) -> Vec<(String, Vec<(usize, Favourite)>)> {
    let first = |items: &Vec<(usize, Favourite)>| items.iter().map(|(index, _)| *index).min().unwrap_or(0);
    let last = |items: &Vec<(usize, Favourite)>| items.iter().map(|(index, _)| *index).max().unwrap_or(0);
    match by {
        "created" => folders.sort_by_key(|(_, items)| first(items)),
        "modified" => folders.sort_by_key(|(_, items)| last(items)),
        _ => folders.sort_by_key(|(name, _)| name.to_lowercase()),
    }
    if descending {
        folders.reverse();
    }
    folders
}

/// Favourites read from an exported file: Export's own `{ "favourites": [...] }`
/// or a bare list.
pub fn read_export(text: &str) -> Option<Vec<Favourite>> {
    let value: Value = yapfast_pdk::json::from_str(text).ok()?;
    let list = value.get("favourites").cloned().unwrap_or(value);
    yapfast_pdk::json::from_value(list).ok()
}

impl Favourites {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn all(&self) -> Vec<Favourite> {
        self.host.get("all").unwrap_or_default()
    }

    fn add(&mut self, texts: Vec<String>, folder: &str) -> usize {
        self.add_items(texts.into_iter().map(|text| (text, None)).collect(), folder)
    }

    fn add_items(&mut self, items: Vec<(String, Option<String>)>, folder: &str) -> usize {
        let mut all = self.all();
        let mut added = 0;
        for (text, media) in items {
            let twice = self.host.boolean("prevent_duplicates") && all.iter().any(|kept| kept.text == text && kept.media == media);
            if text.trim().is_empty() || twice {
                continue;
            }
            all.push(Favourite { text, folder: folder.to_owned(), media });
            added += 1;
        }
        let most = self.host.integer("most").clamp(10, 2000) as usize;
        let over = all.len().saturating_sub(most);
        all.drain(..over);
        self.host.put("all", &all);
        self.draw();
        added
    }

    /// Sends a favourited file again: its bytes from Yapfast's picture store,
    /// attached to a message of its own.
    fn send_file(&mut self, room: &str, favourite: &Favourite) {
        let Some(media) = &favourite.media else { return };
        match self.host.ask(method::MEDIA_GET, json!({ "url": media }), "media") {
            Some(HostReturn::Ok(file)) if file["bytes_base64"].is_string() => {
                kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": "",
                    "attachments": [{ "name": favourite.text, "bytes_base64": file["bytes_base64"] }] }));
            }
            _ => ui::toast("Couldn't send the file: Yapfast doesn't hold it any more, so open its message and try again"),
        }
    }

    fn draw(&self) {
        let mut all: Vec<(usize, Favourite)> = self.all().into_iter().enumerate().collect();
        let stored = all.len();
        if self.host.boolean("newest") {
            all.reverse();
        }
        let query = self.query.trim().to_lowercase();
        let mut grouped: BTreeMap<String, Vec<(usize, Favourite)>> = BTreeMap::new();
        for (index, favourite) in all {
            if query.is_empty() || favourite.text.to_lowercase().contains(&query) {
                grouped.entry(favourite.folder.clone()).or_default().push((index, favourite));
            }
        }
        let folders = sort_folders(grouped.into_iter().collect(), &self.host.string("folder_sort"), self.host.string("folder_order") == "desc");
        // Equicord's Files tab: a search over the list, each favourite a row
        // with a Send button at its end.
        let mut rows = vec![ui::row([ui::input("search", "Search favourites", &self.query)])];
        if stored == 0 {
            rows.push(ui::row([ui::empty_state(
                "star",
                "Favorite files will show up here!",
                "Choose Add to favourites in a message's menu, or use /fav.",
            )]));
        } else if folders.is_empty() {
            rows.push(ui::row([ui::muted("No files match your search.")]));
        }
        let verb = if self.host.string("click") == "send" { "Send" } else { "Insert" };
        for (folder, items) in folders {
            let caption = format!("{folder} \u{b7} {}", items.len());
            let list = items.iter().take(60).map(|(index, favourite)| {
                let (sub, action) = if favourite.media.is_some() { ("File", "Send") } else { ("", verb) };
                let mut actions = vec![ui::small(ui::secondary(&format!("use.{index}"), action))];
                if self.host.boolean("copy_button") {
                    actions.push(ui::ghost(&format!("copy.{index}"), "Copy link"));
                }
                actions.push(ui::ghost(&format!("del.{index}"), "Remove"));
                ui::row([ui::tip(
                    ui::list_row("", &label(&favourite.text), sub, false, actions),
                    &ui::clip(&favourite.text, 256),
                )])
            });
            rows.extend(ui::group(&caption, list));
            if rows.len() > 40 {
                break;
            }
        }
        ui::set_slot("picker.tab", ui::tree(rows));
    }

    /// The settings page: the manifest's form, then GifCollections' Import,
    /// Export and Reset.
    fn page(&self) {
        let mut rows = kit::form::sections(SECTIONS);
        rows.extend(ui::group("Collections", [
            ui::row([ui::setting("Import collections", "Adds the favourites of a file made with Export. It replaces the ones you have.", ui::small(ui::secondary("import", "Import")))]),
            ui::row([ui::setting("Export collections", "Saves your favourites and their folders as a JSON file.", ui::small(ui::secondary("export", "Export")))]),
            ui::row([ui::setting("Reset collections", "Removes every favourite.", ui::small(ui::secondary("reset", "Reset")))]),
        ]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// GifCollections' alert: "Are you sure?", its words, Nevermind and the danger button.
    fn confirm(&mut self, what: &str, body: &str, button: &str) {
        self.confirming = Some(what.to_owned());
        ui::dialog(ui::tree([
            ui::row([ui::title("Are you sure?")]),
            ui::row([ui::text(body)]),
            ui::dialog_buttons(Some(("confirm.cancel", "Nevermind")), ("confirm.ok", button), "danger"),
        ]));
    }

    fn confirmed(&mut self) {
        let Some(what) = self.confirming.take() else { return };
        ui::clear_slot("dialog");
        if let Some(index) = what.strip_prefix("del.").and_then(|index| index.parse::<usize>().ok()) {
            self.remove(index);
        } else if what == "reset" {
            self.host.put("all", &Vec::<Favourite>::new());
            self.draw();
            ui::toast("Removed every favourite");
        } else if what == "import" {
            self.open_import();
        }
    }

    fn remove(&mut self, index: usize) {
        let mut all = self.all();
        if index < all.len() {
            all.remove(index);
            self.host.put("all", &all);
            self.draw();
        }
    }

    fn open_import(&mut self) {
        self.ask(method::FILES_OPEN, json!({ "title": "favourites to import", "extensions": ["json"] }), "open");
    }

    fn export(&mut self) {
        let text = json!({ "favourites": self.all() }).to_string();
        self.ask(method::FILES_SAVE, json!({ "name": "favourites.json", "text": text }), "save");
    }
}

impl Favourites {
    /// A call whose answer may come now or in a later batch; either way it
    /// reaches [`Self::reply`].
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        match (tag.as_str(), &answer) {
            ("open", HostReturn::Ok(opened)) => {
                let Some(body) = opened["body"].as_u64().filter(|_| opened["opened"] == true) else { return };
                let bytes = opened["bytes"].as_u64().unwrap_or(0);
                self.reading = Some(body);
                self.ask(method::HTTP_READ, json!({ "body": body, "offset": 0, "length": bytes.max(1) }), "read");
                return;
            }
            ("read", HostReturn::Ok(piece)) => {
                if let Some(body) = self.reading.take() {
                    kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                }
                let text = piece["data_base64"].as_str().and_then(base64::decode).and_then(|bytes| String::from_utf8(bytes).ok());
                match text.as_deref().and_then(read_export) {
                    Some(list) => {
                        let count = list.len();
                        self.host.put("all", &list);
                        self.draw();
                        ui::toast(&format!("Imported {count} favourites"));
                    }
                    None => ui::toast("Couldn't import: choose a file made with Export collections"),
                }
                return;
            }
            ("save", HostReturn::Ok(saved)) => {
                if saved["saved"] == true {
                    ui::toast("Exported your favourites");
                }
                return;
            }
            ("open" | "read" | "save", _) => {
                if let Some(body) = self.reading.take() {
                    kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                }
                ui::toast("Couldn't read or write the file");
                return;
            }
            _ => {}
        }
        if tag != "message" {
            return;
        }
        let HostReturn::Ok(message) = answer else {
            ui::toast("That message isn't on screen any more");
            return;
        };
        let body = message["body"].as_str().unwrap_or_default().to_owned();
        let found = links(&body);
        let mut items: Vec<(String, Option<String>)> = Vec::new();
        if self.host.boolean("files") {
            for file in message["attachments"].as_array().into_iter().flatten() {
                if let (Some(name), Some(media)) = (file["name"].as_str(), file["media"].as_str()) {
                    items.push((name.to_owned(), Some(media.to_owned())));
                }
            }
        }
        if self.host.string("whole") == "text" || (found.is_empty() && items.is_empty()) {
            if !body.trim().is_empty() {
                items.push((body, None));
            }
        } else {
            items.extend(found.into_iter().map(|link| (link, None)));
        }
        let folder = self.host.string("folder");
        let added = self.add_items(items, &folder);
        ui::toast(&if added == 0 { "Already in your favourites".to_owned() } else { format!("Added {added} to {folder}") });
    }
}

impl Plugin for Favourites {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw();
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
        let what = command.required_string("what")?.to_owned();
        let folder = command.string("folder").map(str::to_owned).unwrap_or_else(|| self.host.string("folder"));
        let added = self.add(vec![what], &folder);
        Ok(Reply::notice(if added == 0 { "Already in your favourites".to_owned() } else { format!("Added to {folder}") }))
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "favourite" => {
                let id = target.strip_prefix("e:").unwrap_or(&target).to_owned();
                let room = self.open_room();
                self.ask(method::MESSAGES_GET, json!({ "room": room, "message": id }), "message");
            }
            Input::Widget { slot, id, value, subject } if slot == "picker.tab" => {
                if id == "search" {
                    self.query = value;
                    self.draw();
                    return;
                }
                let Some((what, index)) = id.split_once('.') else { return };
                let Ok(index) = index.parse::<usize>() else { return };
                let mut all = self.all();
                let Some(favourite) = all.get(index).cloned() else { return };
                let room = if subject.is_empty() { self.open_room() } else { subject };
                match what {
                    "use" if favourite.media.is_some() => self.send_file(&room, &favourite),
                    "use" if self.host.string("click") == "send" => {
                        kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": favourite.text }));
                    }
                    "use" => kit::post(method::COMPOSER_INSERT, json!({ "room": room, "text": format!("{} ", favourite.text) })),
                    "copy" => kit::post(method::CLIPBOARD_WRITE, json!({ "text": favourite.text })),
                    "del" if self.host.boolean("skip_confirm") => {
                        all.remove(index);
                        self.host.put("all", &all);
                        self.draw();
                    }
                    "del" => self.confirm(&format!("del.{index}"), "This removes the favourite from its folder.", "Remove"),
                    _ => {}
                }
            }
            Input::Widget { slot, id, .. } if slot == "settings.page" => match id.as_str() {
                "#opened" => self.page(),
                "export" => self.export(),
                "import" if !self.all().is_empty() => {
                    self.confirm("import", "Importing collections will overwrite your current collections.", "Import");
                }
                "import" => self.open_import(),
                "reset" => self.confirm("reset", "Resetting collections will remove all your collections.", "Reset"),
                _ => {}
            },
            Input::Widget { slot, id, .. } if slot == "dialog" => match id.as_str() {
                "confirm.ok" => self.confirmed(),
                "confirm.cancel" => {
                    self.confirming = None;
                    ui::clear_slot("dialog");
                }
                _ => {}
            },
            Input::Dismissed { slot } if slot == "dialog" => self.confirming = None,
            _ => {}
        }
    }
}

yapfast_plugin!(Favourites);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_labels() {
        assert_eq!(links("look <https://tenor.com/view/cat-123> and https://x.example/a.gif."), vec!["https://tenor.com/view/cat-123", "https://x.example/a.gif"]);
        assert_eq!(label("https://www.example.com/a"), "example.com/a");
    }

    fn fav(text: &str, folder: &str) -> Favourite {
        Favourite { text: text.into(), folder: folder.into(), media: None }
    }

    #[test]
    fn folders_sort_by_name_creation_or_change() {
        let folders = vec![
            ("b".to_owned(), vec![(0, fav("x", "b")), (3, fav("y", "b"))]),
            ("a".to_owned(), vec![(1, fav("z", "a"))]),
        ];
        let names = |list: Vec<(String, Vec<(usize, Favourite)>)>| list.into_iter().map(|(name, _)| name).collect::<Vec<_>>();
        assert_eq!(names(sort_folders(folders.clone(), "name", false)), ["a", "b"]);
        assert_eq!(names(sort_folders(folders.clone(), "name", true)), ["b", "a"]);
        assert_eq!(names(sort_folders(folders.clone(), "created", false)), ["b", "a"]);
        assert_eq!(names(sort_folders(folders, "modified", false)), ["a", "b"]);
    }

    #[test]
    fn exports_read_back() {
        let text = json!({ "favourites": [fav("https://a", "F")] }).to_string();
        assert_eq!(read_export(&text), Some(vec![fav("https://a", "F")]));
        assert_eq!(read_export("[]"), Some(vec![]));
        assert_eq!(read_export("nope"), None);
    }

    #[test]
    fn every_setting_has_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).iter().all(|key| key == "after_send"), "{:?}", kit::form::missing(MANIFEST, SECTIONS));
    }
}
