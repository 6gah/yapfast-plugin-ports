//! Fast Delete Channels: a key shows a trash button on the channel list's rows; one press deletes the channel.
//!
//! A port of Equicord's FastDeleteChannels (GPL-3.0-or-later, thororen,
//! https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/fastDeleteChannels).
//! The original shows the icon while a key is held; a plugin hears a keybind once, so the key toggles the buttons.
//! The buttons are `ui.mark_row` buttons and the delete is `channels.delete` (`servers.manage`, on that press).

use kit::rows::{RowMark, RowPress};
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct FastDeleteChannels {
    host: Host,
    shown: bool,
    open_server: Option<String>,
    /// The room being deleted, for the note.
    deleting: String,
    asking: Option<String>,
}

impl FastDeleteChannels {
    fn draw(&mut self) {
        kit::rows::clear(None).call();
        if !self.shown {
            return;
        }
        let HostReturn::Ok(Value::Array(rooms)) = kit::Request::new(method::ROOMS_LIST, json!({})).call() else { return };
        let whole = self.host.boolean("whole_list");
        for r in rooms.iter().filter(|r| !r["dm"].as_bool().unwrap_or(false) && !r["group"].as_bool().unwrap_or(false)) {
            let (Some(id), server) = (r["id"].as_str(), r["server"].as_str()) else { continue };
            if !whole && server != self.open_server.as_deref() {
                continue;
            }
            RowMark::room(id).button("trash", "trash", "Delete channel").send();
        }
    }

    fn delete(&mut self, room: &str) {
        self.deleting = room.to_owned();
        if let Some(answer) = kit::Request::new(method::CHANNELS_DELETE, json!({ "room": room })).ask(&mut self.host, "delete") {
            self.deleted(&answer);
        }
    }

    fn deleted(&mut self, answer: &HostReturn) {
        if !self.host.boolean("report") {
            return;
        }
        match kit::request::refusal(answer) {
            None => ui::toast_icon("Channel deleted", "trash"),
            Some(why) => ui::toast_icon(&format!("Couldn't delete it: {why}"), "close"),
        }
    }
}

impl Plugin for FastDeleteChannels {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.shown = self.host.boolean("show_trash");
        if self.shown {
            self.draw();
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.settings.iter().any(|k| k == "show_trash" || k == "whole_list") {
            self.shown = self.host.boolean("show_trash");
            self.draw();
        }
        for (tag, answer) in answers.replies {
            if tag == "delete" {
                self.deleted(&answer);
                self.draw();
            }
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "room_selected" {
            let server = event.payload()["server"].as_str().map(str::to_owned);
            if server != self.open_server {
                self.open_server = server;
                if self.shown {
                    self.draw();
                }
            }
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Keybind { action } = &input
            && action == "toggle_trash"
        {
            if self.open_server.is_none()
                && let HostReturn::Ok(v) = kit::Request::new(method::ROOMS_SELECTED, json!({})).call()
            {
                self.open_server = v["server"].as_str().map(str::to_owned);
            }
            let now = !self.host.boolean("show_trash");
            self.host.set("show_trash", now);
            self.shown = now;
            self.draw();
            return;
        }
        if let Some(press) = RowPress::of(&input)
            && press.button == "trash"
        {
            if self.host.boolean("confirm") {
                self.asking = Some(press.room.clone());
                ui::dialog(ui::tree([
                    ui::row([ui::title("Delete channel?")]),
                    ui::row([ui::muted("This can't be undone.")]),
                    ui::dialog_buttons(Some(("keep", "Cancel")), ("delete_yes", "Delete channel"), "danger"),
                ]));
            } else {
                self.delete(&press.room);
            }
            return;
        }
        if let Input::Widget { slot, id, .. } = &input
            && slot == "dialog"
        {
            ui::clear_slot("dialog");
            if let Some(room) = self.asking.take()
                && id == "delete_yes"
            {
                self.delete(&room);
            }
        }
    }
}

yapfast_plugin!(FastDeleteChannels);

#[cfg(test)]
mod tests {
    #[test]
    fn manifest_has_the_key() {
        let m: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("JSON");
        assert_eq!(m["keybinds"][0]["action"], "toggle_trash");
    }
}
