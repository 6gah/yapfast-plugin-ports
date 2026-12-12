//! Silent Message Toggle: a composer switch that sends messages as `@silent`.
//!
//! Re-implemented from the behaviour of Vencord's SilentMessageToggle
//! (GPL-3.0); no code of it is used. Yapfast already turns a leading
//! `@silent` into Discord's no-notification flag, so the hook only adds it.

use std::collections::BTreeSet;

use kit::{Host, ui};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The settings page: captions over the manifest form, as the original groups them.
const SECTIONS: &[(&str, &[&str])] = &[("The switch", &["persist", "per_channel", "auto_disable", "start_on"]), ("Looks", &["show_button", "toast"])];


#[derive(Default)]
struct Silent {
    host: Host,
    /// On everywhere, when not per conversation.
    on: bool,
    /// The conversations it is on in, when per conversation.
    rooms: BTreeSet<String>,
    room: String,
}

/// The draft with `@silent` in front, unless it is there already.
pub fn silenced(body: &str) -> Option<String> {
    let trimmed = body.trim_start();
    let already = trimmed
        .strip_prefix("@silent")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace));
    if already || body.trim().is_empty() {
        return None;
    }
    Some(format!("@silent {body}"))
}

impl Silent {
    fn is_on(&self, room: &str) -> bool {
        if self.host.boolean("per_channel") {
            self.rooms.contains(room)
        } else {
            self.on
        }
    }

    fn set(&mut self, room: &str, on: bool) {
        if self.host.boolean("per_channel") {
            if on {
                self.rooms.insert(room.to_owned());
            } else {
                self.rooms.remove(room);
            }
            let rooms = self.rooms.clone();
            self.host.put("rooms", &rooms);
        } else {
            self.on = on;
            self.host.put("on", &on);
        }
        if self.host.boolean("toast") {
            ui::toast(if on { "Silent sending is on" } else { "Silent sending is off" });
        }
        self.draw();
    }

    fn draw(&self) {
        if !self.host.boolean("show_button") {
            ui::clear_slot("composer");
            return;
        }
        let on = self.is_on(&self.room);
        // As the original: off, the bell struck through in the danger tone
        // (tooltip "Enable Silent Message"); on, the plain bell ("Disable
        // Silent Message"). No wash on either, as no composer icon has one.
        let button = if on {
            ui::icon_button("toggle", "bell", "Disable Silent Message")
        } else {
            let mut off = ui::icon_button("toggle", "bell-off", "Enable Silent Message");
            off["tone"] = "danger".into();
            off["selected"] = true.into();
            off
        };
        ui::set_slot("composer", ui::tree([ui::row([button])]));
    }
}

impl Plugin for Silent {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        kit::form::show(None, SECTIONS);
        // The old "After a silent message" select is now Vencord's switch.
        kit::settings::migrate(&mut self.host, "after_send", "auto_disable", |old| Some(Value::Bool(old.as_str() != Some("stay"))));
        // Equicord's "Persist between channels and restarts" keeps the switch
        // over a restart; the other two start from the start setting.
        let kept = if self.host.string("persist") == "restarts" { self.host.get("on") } else { None };
        self.on = kept.unwrap_or(self.host.boolean("start_on"));
        self.rooms = self.host.get("rooms").unwrap_or_default();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            let room = event.room().unwrap_or_default().to_owned();
            // "Don't persist": a new channel starts with the switch off, as Vencord's default.
            if room != self.room && !self.room.is_empty() && self.host.string("persist") == "none" && !self.host.boolean("per_channel") {
                self.on = false;
                self.host.put("on", &false);
            }
            self.room = room;
            self.draw();
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(draft) = hook.draft().filter(|_| hook.hook == HookKind::MessagePreSend) else {
            return Ok(HookOutcome::unchanged());
        };
        if !self.is_on(&draft.room) {
            return Ok(HookOutcome::unchanged());
        }
        let Some(body) = silenced(&draft.body) else {
            return Ok(HookOutcome::unchanged());
        };
        let draft = Draft { body, ..draft.clone() };
        if self.host.boolean("auto_disable") {
            let room = draft.room.clone();
            self.set(&room, false);
        }
        Ok(HookOutcome::changed_draft(draft))
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let room = match &input {
            Input::Widget { id, subject, .. } if id == "toggle" => if subject.is_empty() { self.room.clone() } else { subject.clone() },
            Input::Keybind { action } if action == "toggle" => self.room.clone(),
            _ => return,
        };
        let on = !self.is_on(&room);
        self.set(&room, on);
    }
}

yapfast_plugin!(Silent);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_is_added_once() {
        assert_eq!(silenced("hi").as_deref(), Some("@silent hi"));
        assert_eq!(silenced("@silent hi"), None);
        assert_eq!(silenced("   "), None);
        assert_eq!(silenced("@silently").as_deref(), Some("@silent @silently"));
    }

    #[test]
    fn every_setting_has_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).iter().all(|key| key == "after_send"), "{:?}", kit::form::missing(MANIFEST, SECTIONS));
    }
}
