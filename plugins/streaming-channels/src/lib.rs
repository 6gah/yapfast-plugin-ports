//! StreamingChannels: marked channels and categories hide while you stream.
//!
//! A port of BetterDiscord's StreamingChannels (Kaan). The original puts a "hidden" screen over
//! a marked channel and blurs a hidden category's rows while you share your screen or have
//! streamer mode on. Here a marked channel's row leaves the channel list (`ui.mark_row` hidden)
//! and its messages are folded away (a decoration with `hide` and a Show Message line) while the
//! trigger holds: Go Live, or the camera, or any call, or always. Marks are kept in storage and
//! made from the channel's and the category's right-click menus.

use kit::rows::RowMark;
use kit::{Decorate, DecorateRequest, Decoration, Host, rows, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Most marks of each kind.
const MOST: usize = 500;

#[derive(Default)]
struct StreamingChannels {
    host: Host,
    channels: Vec<String>,
    categories: Vec<String>,
    /// (room, name, category id, category name) of every room Yapfast listed.
    rooms: Vec<(String, String, String, String)>,
    streaming: bool,
    video: bool,
    in_call: bool,
    /// The rooms whose row is hidden now, to take the mark back.
    hidden: Vec<String>,
}

/// A room's bare channel id.
fn bare(id: &str) -> &str {
    id.rsplit(':').next().unwrap_or(id)
}

/// Whether two ids name one room (`discord:1:2` and `2` and `discord:1:2`).
fn same(a: &str, b: &str) -> bool {
    bare(a) == bare(b)
}

/// Whether the trigger holds.
pub fn active(trigger: &str, streaming: bool, video: bool, in_call: bool) -> bool {
    match trigger {
        "always" => true,
        "call" => in_call,
        "video" => streaming || video,
        _ => streaming,
    }
}

impl StreamingChannels {
    fn now(&self) -> bool {
        active(&self.host.string("trigger"), self.streaming, self.video, self.in_call)
    }

    fn marked_room(&self, room: &str) -> bool {
        self.channels.iter().any(|one| same(one, room))
            || self.rooms.iter().any(|(r, _, category, _)| same(r, room) && !category.is_empty() && self.categories.iter().any(|one| same(one, category)))
    }

    fn name_of(&self, id: &str) -> String {
        for (room, name, category, category_name) in &self.rooms {
            if same(room, id) && !name.is_empty() {
                return format!("#{name}");
            }
            if same(category, id) && !category_name.is_empty() {
                return category_name.clone();
            }
        }
        id.to_owned()
    }

    fn save(&mut self) {
        let (channels, categories) = (self.channels.clone(), self.categories.clone());
        self.host.put("channels", &channels);
        self.host.put("categories", &categories);
    }

    /// Marks the rows that hide now and takes the mark off the rest.
    fn rows(&mut self) {
        let hide = self.now() && self.host.boolean("hide_rows");
        let mut now: Vec<String> = Vec::new();
        if hide {
            let mut every: Vec<String> = self.channels.clone();
            for (room, _, category, _) in &self.rooms {
                if !category.is_empty() && self.categories.iter().any(|one| same(one, category)) {
                    every.push(room.clone());
                }
            }
            every.sort();
            every.dedup();
            for room in every {
                if !self.hidden.contains(&room) {
                    RowMark::room(&room).hidden(true).send();
                }
                now.push(room);
            }
        }
        for room in &self.hidden {
            if !now.contains(room) {
                rows::clear(Some(room)).done();
            }
        }
        self.hidden = now;
    }

    fn refresh(&mut self) {
        self.rows();
        kit::redecorate();
        self.page();
    }

    fn read_rooms(&mut self, answer: &HostReturn) {
        let HostReturn::Ok(Value::Array(list)) = answer else { return };
        self.rooms = list
            .iter()
            .filter_map(|one| {
                let room = one["room"].as_str().or_else(|| one["id"].as_str())?;
                let text = |key: &str| one[key].as_str().unwrap_or_default().to_owned();
                Some((room.to_owned(), text("name"), text("category_id"), text("category_name")))
            })
            .collect();
    }

    fn read_voice(&mut self, value: &Value) {
        self.streaming = value["streaming"].as_bool().unwrap_or(false);
        self.video = value["video"].as_bool().unwrap_or(false);
        self.in_call = value.is_object();
    }

    fn toggle(list: &mut Vec<String>, id: &str) -> bool {
        match list.iter().position(|one| same(one, id)) {
            Some(at) => {
                list.remove(at);
                false
            }
            None if list.len() < MOST => {
                list.push(id.to_owned());
                true
            }
            None => false,
        }
    }

    fn page(&self) {
        let mut rows = vec![
            ui::row([ui::muted("Marked channels and categories hide while the trigger below holds. Mark one from its right-click menu. Messages already on your screen are folded away; a hidden channel you have open stays open.")]),
            ui::row([ui::settings_form(&[])]),
            ui::row([ui::caption("Streaming channels")]),
        ];
        if self.channels.is_empty() {
            rows.push(ui::row([ui::empty_state("eye-off", "No channel is marked", "Right-click a channel and choose Streaming channel.")]));
        }
        for (index, id) in self.channels.iter().enumerate() {
            rows.push(ui::row([ui::list_row("", &self.name_of(id), "", false, [ui::ghost(&format!("channel.{index}"), "Unmark")])]));
        }
        rows.push(ui::row([ui::caption("Streaming categories")]));
        if self.categories.is_empty() {
            rows.push(ui::row([ui::muted("No category is marked. Right-click a category and choose Streaming category.")]));
        }
        for (index, id) in self.categories.iter().enumerate() {
            rows.push(ui::row([ui::list_row("", &self.name_of(id), "", false, [ui::ghost(&format!("category.{index}"), "Unmark")])]));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn mark(&mut self, category: bool, target: &str) {
        let list = if category { &mut self.categories } else { &mut self.channels };
        let on = Self::toggle(list, target);
        self.save();
        if self.host.boolean("toast") {
            let noun = if category { "category" } else { "channel" };
            ui::toast_icon(&format!("{} {noun} {}", if on { "Marked" } else { "Unmarked" }, self.name_of(target)), "eye-off");
        }
        self.refresh();
    }
}

impl Decorate for StreamingChannels {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if !self.now() || !self.host.boolean("hide_messages") || !self.marked_room(&request.room) {
            return None;
        }
        if self.host.boolean("placeholder") {
            Decoration::hidden_with_placeholder().into_answer()
        } else {
            Decoration { hide: true, ..Decoration::default() }.into_answer()
        }
    }
}

impl Plugin for StreamingChannels {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.channels = self.host.get("channels").unwrap_or_default();
        self.categories = self.host.get("categories").unwrap_or_default();
        if let Some(answer) = self.host.ask("rooms.list", json!({}), "rooms") {
            self.read_rooms(&answer);
        }
        if let Some(HostReturn::Ok(value)) = self.host.ask("voice.state", json!({}), "voice") {
            self.read_voice(&value);
        }
        self.refresh();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            match (tag.as_str(), answer) {
                ("rooms", answer) => self.read_rooms(answer),
                ("voice", HostReturn::Ok(value)) => self.read_voice(value),
                _ => {}
            }
        }
        if answers.touched() || !answers.replies.is_empty() {
            self.refresh();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match event.kind().as_str() {
            "voice_state" => {
                let before = (self.streaming, self.video, self.in_call);
                self.read_voice(&event.payload());
                if before != (self.streaming, self.video, self.in_call) {
                    self.refresh();
                }
            }
            "room_selected" => {
                if let Some(answer) = self.host.ask("rooms.list", json!({}), "rooms") {
                    self.read_rooms(&answer);
                    self.refresh();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "mark_channel" => self.mark(false, &target),
            Input::Menu { action, target } if action == "mark_category" => self.mark(true, &target),
            Input::Widget { slot, id, .. } if slot == "settings.page" => {
                let Some((list, index)) = id.split_once('.') else { return };
                let Ok(index) = index.parse::<usize>() else { return };
                match list {
                    "channel" if index < self.channels.len() => {
                        self.channels.remove(index);
                    }
                    "category" if index < self.categories.len() => {
                        self.categories.remove(index);
                    }
                    _ => return,
                }
                self.save();
                self.refresh();
            }
            _ => {}
        }
    }
}

yapfast_plugin!(StreamingChannels);
kit::export!(decorate: StreamingChannels);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["menus"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn the_trigger_decides() {
        assert!(active("streaming", true, false, true) && !active("streaming", false, true, true));
        assert!(active("video", false, true, true) && !active("video", false, false, true));
        assert!(active("call", false, false, true) && !active("call", true, true, false));
        assert!(active("always", false, false, false));
    }

    #[test]
    fn toggling_marks_and_unmarks() {
        let mut list = Vec::new();
        assert!(StreamingChannels::toggle(&mut list, "discord:1:2"));
        assert!(!StreamingChannels::toggle(&mut list, "2"));
        assert!(list.is_empty());
        assert!(same("discord:1:2", "2"));
    }
}
