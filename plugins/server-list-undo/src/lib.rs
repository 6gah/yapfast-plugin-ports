//! Server List Undo: Undo for a while after the server list changes, a
//! folder's Folder settings (name and colour) and a colour for a new folder.
//!
//! Built from the owner's Yapfast pull request #347 (rail undo, folder
//! settings, a new folder's colour); it is the owner's own feature, not a
//! Vencord original. Everything is written with `servers.arrange`, which
//! sends the whole list back, everywhere the account is signed in.

// ytheme-ok-file Discord's own 21 folder colours are a fixed, user-chosen palette (the owner's PR #347 offers exactly these); the swatch size is the tile's width.
use kit::discord::RailEntry;
use kit::folders;
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const UNDO_MS: u64 = 6000;
const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The colours Folder settings offers, as Discord's: its default first,
/// then the role colours, light and dark.
pub const COLOURS: [(&str, &str); 21] = [
    ("#5865f2", "Blurple (default)"),
    ("#1abc9c", "Teal"),
    ("#2ecc71", "Green"),
    ("#3498db", "Blue"),
    ("#9b59b6", "Purple"),
    ("#e91e63", "Magenta"),
    ("#f1c40f", "Gold"),
    ("#e67e22", "Orange"),
    ("#e74c3c", "Red"),
    ("#95a5a6", "Light grey"),
    ("#607d8b", "Blue grey"),
    ("#11806a", "Dark teal"),
    ("#1f8b4c", "Dark green"),
    ("#206694", "Dark blue"),
    ("#71368a", "Dark purple"),
    ("#ad1457", "Dark magenta"),
    ("#c27c0e", "Dark gold"),
    ("#a84300", "Dark orange"),
    ("#992d22", "Dark red"),
    ("#979c9f", "Grey"),
    ("#546e7a", "Dark blue grey"),
];

/// A folder's settings while the dialog is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub folder: String,
    pub name: String,
    /// None is Discord's default colour.
    pub colour: Option<String>,
    /// The colour the folder had when it is none of the swatches (another
    /// client picked it): kept until a swatch is chosen.
    pub own: Option<String>,
}

#[derive(Default)]
struct ListUndo {
    host: Host,
    /// The list as last seen.
    known: Option<Vec<RailEntry>>,
    /// The list before the last change, while the line offers it.
    undo: Option<Vec<RailEntry>>,
    /// What this plugin wrote and has not yet heard back as a change.
    expect: Vec<Vec<RailEntry>>,
    /// Which drawing of the line the six-second timer belongs to.
    shown: u32,
    draft: Option<Draft>,
}

/// The same servers, however arranged.
pub fn same_servers(a: &[RailEntry], b: &[RailEntry]) -> bool {
    let mut a: Vec<&str> = folders::servers(a);
    let mut b: Vec<&str> = folders::servers(b);
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

fn folder_ids(list: &[RailEntry]) -> Vec<&str> {
    list.iter().filter_map(|e| e.folder.as_ref()?.id.as_deref()).collect()
}

/// The colour as a swatch index: the default (or none) is 0.
pub fn swatch_of(colour: Option<&str>) -> Option<usize> {
    match colour {
        None => Some(0),
        Some(colour) => COLOURS.iter().position(|(hex, _)| hex.eq_ignore_ascii_case(colour)),
    }
}

/// A colour to send: none for Discord's default.
pub fn sent_colour(colour: Option<&str>) -> Option<String> {
    colour.and_then(kit::own_colour).filter(|c| c != COLOURS[0].0)
}

/// The list with one folder's name and colour set; none when there is no such
/// folder or nothing changes (a blank name is none, the default colour is none).
pub fn with_settings(list: &[RailEntry], folder: &str, name: &str, colour: Option<&str>) -> Option<Vec<RailEntry>> {
    let name = Some(name.trim().to_owned()).filter(|n| !n.is_empty());
    let colour = sent_colour(colour);
    let mut list = list.to_vec();
    let found = list.iter_mut().filter_map(|e| e.folder.as_mut()).find(|f| f.id.as_deref() == Some(folder))?;
    let now = (found.name.clone(), found.colour.as_deref().and_then(kit::own_colour).filter(|c| c != COLOURS[0].0));
    if now == (name.clone(), colour.clone()) {
        return None;
    }
    found.name = name;
    found.colour = colour;
    Some(list)
}

/// Folders this change made: ids that weren't there, with no colour.
pub fn new_plain_folders(before: &[RailEntry], after: &[RailEntry]) -> Vec<String> {
    let old = folder_ids(before);
    after
        .iter()
        .filter_map(|e| e.folder.as_ref())
        .filter(|f| f.colour.is_none())
        .filter_map(|f| f.id.clone())
        .filter(|id| !old.contains(&id.as_str()))
        .collect()
}

impl ListUndo {
    fn read(&mut self) -> Option<Vec<RailEntry>> {
        match folders::folders().call() {
            r @ HostReturn::Ok(_) => folders::read(&r),
            _ => None,
        }
    }

    fn write(&mut self, list: Vec<RailEntry>, tag: &str) {
        self.expect.push(list.clone());
        self.expect.truncate(4);
        if let Some(answer) = folders::arrange(&list).ask(&mut self.host, tag) {
            self.reply(tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if matches!(answer, HostReturn::Ok(_)) {
            return;
        }
        // Discord refused: nothing changed, so nothing is waited for.
        self.expect.clear();
        ui::toast(match tag {
            "undo" => "Couldn't put your server list back",
            _ => "Couldn't change the server list",
        });
    }

    fn banner(&self) -> Value {
        ui::tree([ui::row([
            ui::icon_text("folder", "Your server list changed."),
            ui::at_end(ui::small(ui::ghost("undo", "Undo"))),
            ui::small(ui::ghost("dismiss", "Dismiss")),
        ])])
    }

    /// Draws the line over the conversation for six seconds (a later drawing
    /// restarts the time; the earlier timer is ignored).
    fn show_undo(&mut self) {
        self.shown = self.shown.wrapping_add(1);
        ui::set_slot("banner", self.banner());
        kit::post(
            yapfast_pdk::wire::method::TIMERS_AFTER,
            json!({ "interval_ms": UNDO_MS, "tag": format!("undo_gone.{}", self.shown) }),
        );
    }

    /// The list changed here or on another client.
    fn changed(&mut self, list: Vec<RailEntry>) {
        if let Some(at) = self.expect.iter().position(|w| *w == list) {
            // What this plugin wrote came back: nothing to offer.
            self.expect.drain(..=at);
            self.known = Some(list);
            return;
        }
        let Some(before) = self.known.replace(list.clone()) else { return };
        if before == list {
            return;
        }
        if !same_servers(&before, &list) {
            // Joining or leaving a server isn't an arrangement to undo.
            self.drop_undo();
            return;
        }
        if self.host.boolean("undo") {
            // A burst of drops keeps the list before the first the line still offers.
            if self.undo.is_none() {
                self.undo = Some(before.clone());
            }
            self.show_undo();
        }
        if self.host.boolean("colour_new")
            && let Some(colour) = kit::own_colour(&self.host.string("new_colour"))
        {
            let fresh = new_plain_folders(&before, &list);
            if !fresh.is_empty() {
                // Another client may have changed the list since this event:
                // colour only what is there now, and only folders still plain.
                let Some(mut coloured) = self.read() else { return };
                let current = coloured.clone();
                for folder in coloured.iter_mut().filter(|e| e.folder.as_ref().is_some_and(|f| f.colour.is_none())).filter_map(|e| e.folder.as_mut()) {
                    if folder.id.as_ref().is_some_and(|id| fresh.contains(id)) {
                        folder.colour = sent_colour(Some(&colour));
                    }
                }
                if coloured != current {
                    self.write(coloured, "colour");
                }
            }
        }
    }

    fn drop_undo(&mut self) {
        if self.undo.take().is_some() {
            ui::clear_slot("banner");
        }
    }

    fn undo_now(&mut self) {
        let Some(list) = self.undo.take() else { return };
        ui::clear_slot("banner");
        let Some(now) = self.read() else {
            ui::toast("Couldn't put your server list back");
            return;
        };
        // Servers joined or left since can't be put back.
        if !same_servers(&now, &list) {
            ui::toast("Couldn't undo: a server was joined or left since");
            return;
        }
        // The list isn't the one remembered (another client changed folders
        // since): putting the old one back would undo that too.
        let remembered = self.known.as_ref() == Some(&now) || self.expect.contains(&now);
        if !remembered {
            ui::toast("Couldn't undo: your server list changed again");
            return;
        }
        self.write(list, "undo");
    }

    fn open_settings(&mut self, target: &str) {
        let Some(id) = folders::folder_of_target(target) else { return };
        let Some(list) = self.read() else { return };
        self.known = Some(list.clone());
        let Some(folder) = folders::find(&list, id).and_then(|e| e.folder.clone()) else { return };
        let colour = folder.colour.as_deref().and_then(kit::own_colour);
        let own = colour.clone().filter(|c| swatch_of(Some(c)).is_none());
        self.draft = Some(Draft {
            folder: id.to_owned(),
            name: folder.name.unwrap_or_default(),
            colour: colour.filter(|c| c != COLOURS[0].0),
            own,
        });
        self.show();
    }

    fn show(&self) {
        if let Some(draft) = &self.draft {
            ui::dialog(dialog(draft));
        }
    }

    fn widget(&mut self, id: &str, value: &str) {
        let Some(draft) = self.draft.as_mut() else { return };
        match id {
            "name" => draft.name = value.to_owned(),
            "cancel" => {
                self.draft = None;
                ui::clear_slot("dialog");
            }
            "save" => self.save(),
            _ => {
                if let Some(index) = id.strip_prefix("c.").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < COLOURS.len()) {
                    draft.colour = (index > 0).then(|| COLOURS[index].0.to_owned());
                    draft.own = None;
                    self.show();
                }
            }
        }
    }

    fn save(&mut self) {
        let Some(draft) = self.draft.take() else { return };
        ui::clear_slot("dialog");
        let Some(list) = self.read() else { return };
        let colour = draft.colour.clone().or(draft.own.clone());
        if let Some(entries) = with_settings(&list, &draft.folder, &draft.name, colour.as_deref()) {
            self.write(entries, "settings");
        }
    }
}

/// Folder settings, as Discord's: the folder's name (blank names it by its
/// servers) and one of its colours, the first its default; Done sends both.
pub fn dialog(draft: &Draft) -> Value {
    let chosen = swatch_of(draft.colour.as_deref()).filter(|_| draft.own.is_none());
    let tiles: Vec<Value> = COLOURS
        .iter()
        .enumerate()
        .map(|(i, (_, name))| {
            let tile = json!({ "kind": "tile", "id": format!("c.{i}"), "text": "", "src": format!("asset:assets/swatch-{i:02}.png"),
                "width": 40, "selected": chosen == Some(i), "tooltip": name });
            tile
        })
        .collect();
    let mut rows = vec![
        ui::row([ui::title("Folder settings")]),
        ui::row([ui::caption("Folder name")]),
        ui::row([ui::input("name", "", &draft.name)]),
        ui::row([ui::caption("Folder colour")]),
        ui::row([ui::grid(7, tiles)]),
    ];
    if let Some(own) = &draft.own {
        rows.push(ui::row([ui::swatch(own, &format!("Its colour now, set elsewhere: {own}"))]));
    }
    rows.push(ui::dialog_buttons(Some(("cancel", "Cancel")), ("save", "Done"), "primary"));
    ui::tree(rows)
}

impl Plugin for ListUndo {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // The first list after start says nothing: read it for the baseline.
        self.known = self.read();
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag.strip_prefix("undo_gone.").and_then(|n| n.parse::<u32>().ok()) == Some(self.shown) {
            self.drop_undo();
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "folders_change"
            && let Some(list) = folders::changed(event.payload())
        {
            self.changed(list);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "settings" => self.open_settings(&target),
            Input::Widget { slot, id, .. } if slot == "banner" && id == "undo" => self.undo_now(),
            Input::Widget { slot, id, .. } if slot == "banner" && id == "dismiss" => self.drop_undo(),
            Input::Widget { slot, id, value, .. } if slot == "dialog" => self.widget(&id, &value),
            Input::Dismissed { slot } if slot == "banner" => self.undo = None,
            Input::Dismissed { slot } if slot == "dialog" => self.draft = None,
            _ => {}
        }
    }
}

yapfast_plugin!(ListUndo);

#[cfg(test)]
mod tests {
    use super::*;
    use kit::discord::Folder;

    fn folder(id: &str, name: Option<&str>, colour: Option<&str>, servers: &[&str]) -> RailEntry {
        RailEntry {
            folder: Some(Folder { id: Some(id.into()), name: name.map(Into::into), colour: colour.map(Into::into), open: None }),
            servers: servers.iter().map(|s| s.to_string()).collect(),
        }
    }
    fn lone(id: &str) -> RailEntry {
        RailEntry { folder: None, servers: vec![id.into()] }
    }

    #[test]
    fn settings_trim_the_name_and_drop_the_default_colour() {
        let list = vec![lone("1"), folder("7", Some("Games"), None, &["2"])];
        let saved = with_settings(&list, "7", "  Raids ", Some("#e91e63")).unwrap();
        let f = saved[1].folder.as_ref().unwrap();
        assert_eq!((f.name.as_deref(), f.colour.as_deref()), (Some("Raids"), Some("#e91e63")));
        let blank = with_settings(&list, "7", " ", None).unwrap();
        assert_eq!(blank[1].folder.as_ref().unwrap().name, None);
        assert!(with_settings(&list, "7", "Games", None).is_none(), "unchanged sends nothing");
        assert!(with_settings(&list, "7", "Games", Some("#5865F2")).is_none(), "the default colour is none");
        assert!(with_settings(&list, "9", "x", None).is_none(), "no such folder");
    }

    #[test]
    fn a_new_folder_is_one_with_an_id_that_was_not_there() {
        let before = vec![lone("1"), lone("2"), folder("7", None, None, &["3"])];
        let after = vec![folder("8", None, None, &["1", "2"]), folder("7", None, None, &["3"])];
        assert_eq!(new_plain_folders(&before, &after), ["8"]);
        let coloured = vec![folder("8", None, Some("#fff"), &["1", "2"])];
        assert!(new_plain_folders(&before, &coloured).is_empty());
        assert!(same_servers(&before, &after));
        assert!(!same_servers(&before, &[lone("1")]));
    }

    #[test]
    fn swatches() {
        assert_eq!(swatch_of(None), Some(0));
        assert_eq!(swatch_of(Some("#E91E63")), Some(5));
        assert_eq!(swatch_of(Some("#123456")), None);
        assert_eq!(COLOURS.len(), 21);
    }
}
