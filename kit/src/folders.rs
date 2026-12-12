//! The rail's server list and its folders: `servers.folders` (`servers.read`,
//! at once), `servers.arrange` (`servers.arrange`, answered later), the
//! `folders_change` event (`servers.read`) and the `folder` menu target.
//!
//! ```ignore
//! let list = kit::folders::read(&kit::folders::folders().call()).unwrap_or_default();
//! let mut mine = list.clone();
//! kit::folders::move_to_folder(&mut mine, "123", "f1");            // server 123 into folder f1
//! kit::folders::arrange(&mine).ask(&mut host, "arrange");          // writes the WHOLE list back
//! kit::folders::new_folder(["1", "2"]).named("Games").colour("#5865f2");
//! // a manifest menu row on `"folder"`: the target is `discord-folder:<id>`
//! let id = kit::folders::folder_of_target(&target);
//! ```
//!
//! `servers.arrange` writes the whole list, everywhere the account is signed
//! in: each server one it is in, named once (the builder helpers keep that
//! true); one left out keeps a place of its own at the end. A folder without
//! an `id` is made. Names are one line of up to 100 characters.

use yapfast_pdk::call::HostReturn;
use yapfast_pdk::discord::{Folder, RailEntry};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

use crate::request::{Request, answer};

pub use yapfast_pdk::discord::{Folder as FolderInfo, RailEntry as Entry};

/// The longest a folder's name goes.
pub const NAME_CHARS: usize = 100;

/// `servers.folders`'s request.
pub fn folders() -> Request {
    Request::new(method::SERVERS_FOLDERS, json!({}))
}

/// Its answer, or a `folders_change` event's payload (`{ entries }`), as the
/// list.
pub fn read(answer_: &HostReturn) -> Option<Vec<RailEntry>> {
    answer(answer_)
}

/// A `folders_change` event's payload.
pub fn changed(payload: &Value) -> Option<Vec<RailEntry>> {
    crate::request::answer(&HostReturn::Ok(payload.get("entries")?.clone()))
}

/// `servers.arrange`: the whole list written back.
pub fn arrange(entries: &[RailEntry]) -> Request {
    let entries: Vec<RailEntry> = entries.iter().map(clean).collect();
    Request::new(method::SERVERS_ARRANGE, json!({ "entries": entries }))
}

fn clean(entry: &RailEntry) -> RailEntry {
    let mut entry = entry.clone();
    if let Some(folder) = entry.folder.as_mut() {
        folder.name = folder.name.take().map(|n| crate::ui::clip(n.lines().next().unwrap_or_default().trim(), NAME_CHARS)).filter(|n| !n.is_empty());
        folder.colour = folder.colour.take().and_then(|c| crate::own_colour(&c));
    }
    entry
}

/// A folder to make (no id) holding `servers`.
pub fn new_folder<'a>(servers: impl IntoIterator<Item = &'a str>) -> RailEntry {
    RailEntry { folder: Some(Folder::default()), servers: servers.into_iter().map(str::to_owned).collect() }
}

/// Builders on an entry.
pub trait EntryExt: Sized {
    fn named(self, name: &str) -> Self;
    fn colour(self, colour: &str) -> Self;
}

impl EntryExt for RailEntry {
    fn named(mut self, name: &str) -> Self {
        if let Some(folder) = self.folder.as_mut() {
            folder.name = Some(name.to_owned());
        }
        self
    }

    fn colour(mut self, colour: &str) -> Self {
        if let Some(folder) = self.folder.as_mut() {
            folder.colour = Some(colour.to_owned());
        }
        self
    }
}

/// Every server in the list, in order.
pub fn servers(list: &[RailEntry]) -> Vec<&str> {
    list.iter().flat_map(|e| e.servers.iter().map(String::as_str)).collect()
}

/// A folder's entry, by its id.
pub fn find<'a>(list: &'a [RailEntry], id: &str) -> Option<&'a RailEntry> {
    list.iter().find(|e| e.folder.as_ref().and_then(|f| f.id.as_deref()) == Some(id))
}

/// Takes `server` out of wherever it is (a folder left empty goes) and puts
/// it at the end of folder `id`; false when there is no such folder or server.
pub fn move_to_folder(list: &mut Vec<RailEntry>, server: &str, id: &str) -> bool {
    let server = yapfast_pdk::discord::server_id(server);
    if find(list, id).is_none() || !servers(list).contains(&server) {
        return false;
    }
    for entry in list.iter_mut() {
        entry.servers.retain(|s| s != server);
    }
    if let Some(entry) = list.iter_mut().find(|e| e.folder.as_ref().and_then(|f| f.id.as_deref()) == Some(id)) {
        entry.servers.push(server.to_owned());
    }
    list.retain(|e| e.folder.is_some() || !e.servers.is_empty());
    true
}

/// The folder a `folder` menu row's target names: `discord-folder:<id>`.
pub fn folder_of_target(target: &str) -> Option<&str> {
    target.trim().strip_prefix("discord-folder:").filter(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Vec<RailEntry> {
        let folder = |id: &str, servers: &[&str]| RailEntry {
            folder: Some(Folder { id: Some(id.into()), name: Some("F".into()), colour: None, open: None }),
            servers: servers.iter().map(|s| s.to_string()).collect(),
        };
        vec![folder("f1", &["1", "2"]), RailEntry { folder: None, servers: vec!["3".into()] }]
    }

    #[test]
    fn the_list_reads() {
        let reply = HostReturn::Ok(json!([{ "folder": { "id": "f1", "name": "Games" }, "servers": ["1", "2"] }, { "servers": ["3"] }]));
        let read = read(&reply).unwrap();
        assert_eq!(servers(&read), ["1", "2", "3"]);
        assert_eq!(find(&read, "f1").unwrap().servers.len(), 2);
        assert!(find(&read, "nope").is_none());
        let event = changed(&json!({ "entries": [{ "servers": ["3"] }] })).unwrap();
        assert_eq!(event.len(), 1);
        assert!(changed(&json!({})).is_none());
        assert_eq!(folders().method, "servers.folders");
    }

    #[test]
    fn moving_keeps_every_server_once() {
        let mut mine = list();
        assert!(move_to_folder(&mut mine, "discord:3", "f1"));
        assert_eq!(servers(&mine), ["1", "2", "3"]);
        assert_eq!(mine.len(), 1, "the lone entry that emptied went");
        assert!(!move_to_folder(&mut mine, "9", "f1"));
        assert!(!move_to_folder(&mut mine, "1", "zz"));
    }

    #[test]
    fn arranging_cleans_names_and_colours() {
        let made = new_folder(["1", "2"]).named("  Games\nsecond line ").colour("#5865F2");
        let request = arrange(&[made, new_folder(["3"]).named(&"x".repeat(300)).colour("red!")]);
        assert_eq!(request.method, "servers.arrange");
        let entries = &request.payload["entries"];
        assert_eq!(entries[0]["folder"]["name"], "Games");
        assert!(entries[0]["folder"].get("id").is_none());
        assert_eq!(entries[1]["folder"]["name"].as_str().unwrap().chars().count(), NAME_CHARS);
        assert!(entries[1]["folder"].get("colour").is_none());
    }

    #[test]
    fn a_folder_menu_target() {
        assert_eq!(folder_of_target("discord-folder:77"), Some("77"));
        assert_eq!(folder_of_target("discord-folder:"), None);
        assert_eq!(folder_of_target("123"), None);
    }
}
