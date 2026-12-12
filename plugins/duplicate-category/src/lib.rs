//! Duplicate Category: a category's menu row makes a new category beside it, named as asked, with the same
//! permission overwrites (or the server's defaults).
//!
//! Follows Equicord's DuplicateCategory (GPL-3.0-or-later, lethied): a Create Category dialog with a name and a
//! Copy Permissions switch, then Discord's create-channel call with the source's overwrites. Here the row sits in the
//! category menu (`category`), `rooms.overwrites` reads the overwrites and `channels.create` makes the category.

use kit::server::{ChannelKind, NewChannel, Overwrite, created_room, overwrites, overwrites_answer};
use kit::{Host, form, ui};
use yapfast_pdk::discord::{self, room_parts, server_id};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SECTIONS: &[(&str, &[&str])] = &[("New category", &["copy_permissions", "default_name"])];
/// Discord's own limit for a channel's name.
const NAME_MOST: usize = 100;
const FALLBACK_NAME: &str = "New Category";

/// What reading the source's overwrites came to.
#[derive(Clone, Debug, PartialEq)]
enum Access {
    Reading,
    Read(Vec<Overwrite>),
    Failed,
}

/// The open Create Category dialog.
#[derive(Clone, Debug)]
struct Draft {
    server: String,
    name: String,
    copy: bool,
    access: Access,
    /// Create was chosen before the overwrites came: it goes on when they do.
    waiting: bool,
    /// The create call is out.
    saving: bool,
    /// What went wrong, shown in the dialog.
    error: String,
}

/// The overwrites the new category takes: the source's, or none (the server's defaults).
fn overwrites_for(draft: &Draft) -> Option<Vec<Overwrite>> {
    if !draft.copy {
        return Some(Vec::new());
    }
    match &draft.access {
        Access::Read(list) => Some(list.clone()),
        _ => None,
    }
}

/// The name asked for, cut to Discord's limit; none when it is blank.
fn clean_name(name: &str) -> Option<String> {
    let name: String = name.trim().chars().take(NAME_MOST).collect();
    (!name.is_empty()).then_some(name)
}

#[derive(Default)]
struct DuplicateCategory {
    host: Host,
    draft: Option<Draft>,
}

impl DuplicateCategory {
    fn page(&self) {
        ui::set_slot("settings.page", ui::tree(form::sections(SECTIONS)));
    }

    fn start_name(&self) -> String {
        let name = self.host.string("default_name");
        clean_name(&name).unwrap_or_else(|| FALLBACK_NAME.to_owned())
    }

    /// The dialog: a name, the Copy Permissions switch with what it does, Cancel and Create Category.
    fn dialog(&self) {
        let Some(draft) = &self.draft else { return };
        let mut rows = vec![ui::row([ui::title("Create Category")])];
        rows.extend(ui::group("Category Name", [ui::row([ui::input("name", FALLBACK_NAME, &draft.name)])]));
        rows.push(ui::row([ui::toggle("copy", "Copy Permissions", draft.copy)]));
        rows.push(ui::row([ui::muted("Copy the original category's permissions to the new category. Turn this off to use the server's default permissions.")]));
        if !draft.error.is_empty() {
            rows.push(ui::row([ui::badge(&draft.error, "danger")]));
        }
        rows.push(ui::dialog_buttons(Some(("cancel", "Cancel")), ("create", if draft.saving { "Creating..." } else { "Create Category" }), "primary"));
        ui::dialog(ui::tree(rows));
    }

    /// The row was chosen on a category: the dialog opens on its real name.
    fn open(&mut self, target: &str) {
        let Some((server, _)) = room_parts(target) else { return };
        let real = discord::room(target).ok().flatten().filter(|room| room.category).map(|room| room.name);
        let server = server_id(server).to_owned();
        self.draft = Some(Draft { server, name: real.as_deref().and_then(clean_name).unwrap_or_else(|| self.start_name()), copy: self.host.boolean("copy_permissions"), access: Access::Reading, waiting: false, saving: false, error: String::new() });
        if let Some(answer) = overwrites(target).ask(&mut self.host, &format!("access:{target}")) {
            self.access(&answer);
        }
        self.dialog();
    }

    fn access(&mut self, answer: &HostReturn) {
        let Some(draft) = self.draft.as_mut() else { return };
        draft.access = match overwrites_answer(answer) {
            Some(read) => Access::Read(read.overwrites),
            None => Access::Failed,
        };
        if draft.waiting {
            draft.waiting = false;
            draft.saving = false;
            self.create();
        }
    }

    /// Create Category was chosen (a click, which `channels.create` needs).
    fn create(&mut self) {
        let Some(draft) = self.draft.as_mut() else { return };
        if draft.saving {
            return;
        }
        let Some(name) = clean_name(&draft.name) else {
            draft.error = "Give the category a name.".into();
            return self.dialog();
        };
        let Some(list) = overwrites_for(draft) else {
            if draft.access == Access::Failed {
                draft.error = "Its permissions could not be read. Turn off Copy Permissions to go on.".into();
                self.dialog();
            } else {
                draft.waiting = true;
                draft.saving = true;
                self.dialog();
            }
            return;
        };
        draft.error.clear();
        draft.saving = true;
        let request = NewChannel::new(&draft.server, &name).kind(ChannelKind::Category).overwrites(list).request();
        let sent = request.ask(&mut self.host, "create");
        if let Some(answer) = sent {
            self.created(&answer);
        } else {
            self.dialog();
        }
    }

    fn created(&mut self, answer: &HostReturn) {
        if created_room(answer).is_some() {
            self.draft = None;
            ui::clear_slot("dialog");
            ui::toast("Category created.");
        } else if let Some(draft) = self.draft.as_mut() {
            draft.saving = false;
            draft.error = "Could not create the category. Check your permissions and try again.".into();
            self.dialog();
        }
    }
}

impl Plugin for DuplicateCategory {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            if tag.starts_with("access:") {
                self.access(answer);
            } else if tag == "create" {
                self.created(answer);
            }
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "duplicate" => self.open(&target),
            Input::Widget { slot, id, value, .. } if slot == "dialog" => {
                let Some(draft) = self.draft.as_mut() else { return };
                match id.as_str() {
                    "name" => draft.name = value.chars().take(NAME_MOST).collect(),
                    "copy" => {
                        draft.copy = !draft.copy;
                        draft.error.clear();
                        self.dialog();
                    }
                    "create" => self.create(),
                    "cancel" => {
                        self.draft = None;
                        ui::clear_slot("dialog");
                    }
                    _ => {}
                }
            }
            Input::Dismissed { slot } if slot == "dialog" => self.draft = None,
            _ => {}
        }
    }
}

yapfast_plugin!(DuplicateCategory);

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(copy: bool, access: Access) -> Draft {
        Draft { server: "1".into(), name: "x".into(), copy, access, waiting: false, saving: false, error: String::new() }
    }

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn overwrites_follow_the_switch() {
        let one = Overwrite { id: "1".into(), kind: "role".into(), allow: "1024".into(), deny: "0".into() };
        assert_eq!(overwrites_for(&draft(false, Access::Reading)), Some(vec![]));
        assert_eq!(overwrites_for(&draft(true, Access::Reading)), None);
        assert_eq!(overwrites_for(&draft(true, Access::Failed)), None);
        assert_eq!(overwrites_for(&draft(true, Access::Read(vec![one.clone()]))), Some(vec![one]));
    }

    #[test]
    fn names_are_trimmed_and_cut() {
        assert_eq!(clean_name("  Voice  ").as_deref(), Some("Voice"));
        assert_eq!(clean_name("   "), None);
        assert_eq!(clean_name(&"a".repeat(150)).map(|n| n.len()), Some(100));
    }
}
