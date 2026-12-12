//! The fake parent's answers for host-apis' calls (the round before host-apis-b):
//! the channel list's row marks, the panel beside the conversation, calls,
//! invites, moderation, the server list's folders and notifications with
//! buttons; and the events and inputs that go with them. Checked as the app's
//! bridge checks them (docs/plugins/abi.md); a gesture is NOT modelled here: a
//! call that needs a recent click is accepted whatever the test did before.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::{Fake, ok, pending};

/// What the fake keeps of those calls.
#[derive(Default)]
pub struct ApiState {
    /// Its row marks (`ui.mark_row`), by `room` or `room|person`.
    pub rows: BTreeMap<String, Value>,
    /// The conversation open, set by [`Fake::select_room`].
    pub open_room: Option<String>,
    /// What shows beside it (`ui.open_beside`).
    pub beside: Option<String>,
    /// The call this account is in (`voice.join`) and whether it has video.
    pub in_call: Option<(String, bool)>,
    /// Invites opened with `ui.open_invite`, by code.
    pub opened_invites: Vec<String>,
    /// Every moderation that was asked, as it was asked.
    pub moderated: Vec<Value>,
    /// The rail's server list, `servers.folders`' answer; `servers.arrange`
    /// replaces it.
    pub rail: Vec<Value>,
    /// Every notification sent (`notify.send`), as sent.
    pub notifications: Vec<Value>,
    /// Where `ui.focus_beside` last sent typing, the split's dot
    /// (`ui.mark_beside`), the panes asked folded (`ui.fold_panes`), and the
    /// pins asked (`ui.pin_pane`), in order.
    pub focus: Option<String>,
    pub beside_dot: bool,
    pub folds: Option<Value>,
    pub pins: Vec<(String, bool)>,
}

const ACTIONS: [&str; 13] = [
    "timeout", "end_timeout", "kick", "ban", "unban", "add_role", "remove_role", "mute", "unmute", "deafen", "undeafen",
    "move", "disconnect",
];

/// `ui.mark_row`'s payload as `session_more.rs` checks it.
pub fn row_fits(payload: &Value) -> Result<(), String> {
    if payload["room"].as_str().is_none_or(|room| room.trim().is_empty()) {
        return Err("a row mark needs its `room`".into());
    }
    if payload["badges"].as_array().is_some_and(|b| b.len() > 3) {
        return Err("a row takes at most 3 badges from one plugin".into());
    }
    if payload["buttons"].as_array().is_some_and(|b| b.len() > 3) {
        return Err("a row takes at most 3 buttons from one plugin".into());
    }
    for button in payload["buttons"].as_array().into_iter().flatten() {
        if button["id"].as_str().is_none_or(|id| id.trim().is_empty()) {
            return Err("a row button needs its `id`".into());
        }
    }
    let tooltip = payload["tooltip"].as_str().unwrap_or_default();
    if tooltip.chars().count() > 200 || tooltip.lines().count() > 4 {
        return Err("a tooltip is at most 200 characters on 4 lines".into());
    }
    Ok(())
}

/// `discord.moderate`'s payload as the bridge checks it.
pub fn moderation_fits(payload: &Value) -> Result<(), String> {
    let action = payload["action"].as_str().unwrap_or_default();
    if !ACTIONS.contains(&action) {
        return Err(format!("Yapfast cannot `{action}` a member"));
    }
    for key in ["server", "person"] {
        if payload[key].as_str().is_none_or(|v| v.trim().is_empty()) {
            return Err(format!("a moderation needs its `{key}`"));
        }
    }
    match action {
        "timeout" if !payload["minutes"].as_u64().is_some_and(|m| (1..=40_320).contains(&m)) => {
            Err("a timeout is 1 to 40,320 minutes".into())
        }
        "ban" if payload["delete_seconds"].as_u64().is_some_and(|s| s > 604_800) => {
            Err("a ban deletes up to 604,800 seconds of messages".into())
        }
        "add_role" | "remove_role" if payload["role"].as_str().is_none_or(str::is_empty) => Err("a role change needs its `role`".into()),
        "move" if payload["channel"].as_str().is_none_or(str::is_empty) => Err("a move needs its `channel`".into()),
        _ => Ok(()),
    }
}

/// `servers.arrange`'s payload: every server named once, names one line of up
/// to 100 characters.
pub fn arrange_fits(payload: &Value) -> Result<(), String> {
    let entries = payload["entries"].as_array().ok_or("`entries` is a list")?;
    let mut seen = Vec::new();
    for entry in entries {
        for server in entry["servers"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let bare = server.strip_prefix("discord:").unwrap_or(server);
            if seen.contains(&bare) {
                return Err(format!("server {bare} is named twice"));
            }
            seen.push(bare);
        }
        if let Some(name) = entry["folder"]["name"].as_str()
            && (name.chars().count() > 100 || name.contains('\n'))
        {
            return Err("a folder's name is a line of up to 100 characters".into());
        }
    }
    Ok(())
}

/// `notify.send`'s payload: up to 3 buttons, each an id and up to 32 characters.
pub fn notification_fits(payload: &Value) -> Result<(), String> {
    if payload["text"].as_str().is_none_or(|t| t.trim().is_empty()) {
        return Err("a notification needs its `text`".into());
    }
    let buttons = payload["buttons"].as_array().cloned().unwrap_or_default();
    if buttons.len() > 3 {
        return Err("a notification takes at most 3 buttons".into());
    }
    for button in &buttons {
        if button["id"].as_str().is_none_or(str::is_empty) || button["label"].as_str().is_none_or(str::is_empty) {
            return Err("a notification's button needs an `id` and a `label`".into());
        }
        if button["label"].as_str().is_some_and(|l| l.chars().count() > 32) {
            return Err("a button's label is at most 32 characters".into());
        }
    }
    Ok(())
}

impl Fake {
    /// The call or later-answered work these methods need; `None` when the
    /// method is someone else's.
    pub(crate) fn answer_host_apis(&mut self, call: u64, method: &str, payload: &Value) -> Option<Value> {
        let refuse = |this: &mut Fake, why: String| Some(this.refused_with(method, why));
        Some(match method {
            "ui.mark_row" => match row_fits(payload) {
                Ok(()) => {
                    let key = match payload["person"].as_str() {
                        Some(person) => format!("{}|{person}", payload["room"].as_str().unwrap_or_default()),
                        None => payload["room"].as_str().unwrap_or_default().to_owned(),
                    };
                    let empty = ["badges", "buttons"].iter().all(|k| payload[*k].as_array().is_none_or(Vec::is_empty))
                        && payload["tooltip"].as_str().is_none_or(str::is_empty)
                        && !payload["hidden"].as_bool().unwrap_or(false);
                    if empty {
                        self.api.rows.remove(&key);
                    } else {
                        self.api.rows.insert(key, payload.clone());
                    }
                    ok(json!({ "drawn": true }))
                }
                Err(why) => return refuse(self, why),
            },
            "ui.clear_rows" => {
                match payload["room"].as_str() {
                    Some(room) => self.api.rows.retain(|key, _| key.split('|').next() != Some(room)),
                    None => self.api.rows.clear(),
                }
                ok(json!({ "drawn": true }))
            }
            "ui.open_beside" => {
                let room = payload["room"].as_str().unwrap_or_default().to_owned();
                match &self.api.open_room {
                    None => return refuse(self, "nothing is open to show a room beside".into()),
                    Some(open) if *open == room => return refuse(self, "that room is the open one".into()),
                    _ => {}
                }
                self.api.beside = Some(room);
                ok(json!(true))
            }
            "ui.close_beside" => ok(json!(self.api.beside.take().is_some())),
            // pane-apis, checked as more_calls.rs and the application do.
            "ui.focus_beside" => {
                let to = payload["to"].as_str().unwrap_or_default();
                if !["beside", "main", "other"].contains(&to) {
                    return refuse(self, format!("typing goes `beside`, to `main` or to the `other` side, not `{to}`"));
                }
                if self.api.beside.is_none() {
                    return refuse(self, "no room shows in split view".into());
                }
                self.api.focus = Some(to.to_owned());
                ok(json!(true))
            }
            "ui.mark_beside" => {
                self.api.beside_dot = payload["dot"].as_bool().unwrap_or(false);
                ok(json!(true))
            }
            "ui.fold_panes" => {
                for pane in ["sidebar", "members"] {
                    let fold = &payload[pane];
                    if fold.is_null() {
                        continue;
                    }
                    if fold["width"].as_u64().is_some_and(|width| !(24..=96).contains(&width)) {
                        return refuse(self, format!("{pane}'s width is 24 to 96 px"));
                    }
                    for (name, most) in [("open_ms", 1000), ("close_ms", 1500), ("animate_ms", 1000)] {
                        if fold[name].as_u64().is_some_and(|value| value > most) {
                            return refuse(self, format!("{pane}'s {name} is 0 to {most}"));
                        }
                    }
                }
                let folded = ["sidebar", "members"].iter().any(|pane| !payload[*pane].is_null());
                self.api.folds = folded.then(|| payload.clone());
                ok(json!(true))
            }
            "ui.pin_pane" => {
                let pane = payload["pane"].as_str().unwrap_or_default();
                if !matches!(pane, "sidebar" | "members") {
                    return refuse(self, format!("the panes are `sidebar` and `members`, not `{pane}`"));
                }
                if self.api.folds.as_ref().is_none_or(|folds| folds[pane].is_null()) {
                    return refuse(self, format!("no plugin folds `{pane}`"));
                }
                self.api.pins.push((pane.to_owned(), payload["pinned"].as_bool().unwrap_or(false)));
                ok(json!(true))
            }
            "ui.swap_beside" => match (self.api.open_room.take(), self.api.beside.take()) {
                (Some(open), Some(beside)) => {
                    self.api.open_room = Some(beside);
                    self.api.beside = Some(open);
                    ok(json!(true))
                }
                (open, beside) => {
                    self.api.open_room = open;
                    self.api.beside = beside;
                    return refuse(self, "nothing shows beside the conversation".into());
                }
            },
            "voice.join" => {
                let room = payload["room"].as_str().unwrap_or_default();
                if room.is_empty() {
                    return refuse(self, "a call needs its `room`".into());
                }
                self.api.in_call = Some((room.to_owned(), payload["video"].as_bool().unwrap_or(false)));
                ok(json!(true))
            }
            "voice.leave" => ok(json!(self.api.in_call.take().is_some())),
            "ui.open_invite" => {
                let code = payload["code"].as_str().unwrap_or_default();
                if code.is_empty() {
                    return refuse(self, "an invite needs its `code`".into());
                }
                self.api.opened_invites.push(code.to_owned());
                ok(json!(true))
            }
            "discord.invite" => {
                if payload["code"].as_str().is_none_or(str::is_empty) {
                    return refuse(self, "an invite needs its `code`".into());
                }
                pending(&call.to_string())
            }
            "discord.moderate" => match moderation_fits(payload) {
                Ok(()) => {
                    self.api.moderated.push(payload.clone());
                    pending(&call.to_string())
                }
                Err(why) => return refuse(self, why),
            },
            "servers.folders" => ok(json!(self.api.rail)),
            "servers.arrange" => match arrange_fits(payload) {
                Ok(()) => {
                    self.api.rail = payload["entries"].as_array().cloned().unwrap_or_default();
                    pending(&call.to_string())
                }
                Err(why) => return refuse(self, why),
            },
            "notify.send" => match notification_fits(payload) {
                Ok(()) => {
                    self.api.notifications.push(payload.clone());
                    ok(json!(true))
                }
                Err(why) => return refuse(self, why),
            },
            _ => return None,
        })
    }

    /// The conversation the person has open (`rooms.selected`, `room_selected`).
    pub fn select_room(&mut self, room: &str) {
        self.api.open_room = Some(room.to_owned());
        self.event("room_selected", Some(room), None, false, json!({ "room": room }));
    }

    /// The panel beside the conversation changed (`beside_change`).
    pub fn beside_change(&mut self, room: Option<&str>, split: bool) {
        self.assert_may_see("beside_change", "servers.read");
        self.api.beside = room.map(str::to_owned);
        let open = self.api.open_room.clone();
        self.event("beside_change", open.as_deref(), None, false, json!({ "room": room, "split": split, "open": open }));
    }

    /// Typing moved into the composer of the room in split view, or out of it
    /// (`beside_focus`).
    pub fn beside_focus(&mut self, beside: bool) {
        self.assert_may_see("beside_focus", "servers.read");
        let room = self.api.beside.clone();
        self.event("beside_focus", room.as_deref(), None, false, json!({ "beside": beside, "room": room }));
    }

    /// A pane the plugin folds unrolled, folded, was pinned or unpinned
    /// (`pane_fold`).
    pub fn pane_fold(&mut self, pane: &str, open: bool, pinned: bool) {
        self.assert_may_see("pane_fold", "servers.read");
        self.event("pane_fold", None, None, false, json!({ "pane": pane, "open": open, "pinned": pinned }));
    }

    /// A sidebar row dragged onto a drop zone the manifest's `row_drags` names
    /// and let go there (`row_drop`).
    pub fn row_drop(&mut self, room: &str, zone: &str) {
        assert!(self.has("channels.decorate"), "`row_drop` only reaches a plugin with `channels.decorate`");
        let named = self.manifest["row_drags"].as_array().is_some_and(|z| z.iter().any(|z| z == zone));
        assert!(named, "the manifest's `row_drags` doesn't name `{zone}`");
        self.input(json!({ "kind": "row_drop", "room": room, "zone": zone }));
    }

    /// Someone came into a call the sidebar lists (`voice_join`).
    pub fn voice_join(&mut self, room: &str, person: &str, name: &str) {
        self.assert_may_see("voice_join", "voice.read");
        self.event("voice_join", Some(room), Some(person), false, json!({ "person": person, "name": name, "room": room }));
    }

    /// Someone left one (`voice_leave`).
    pub fn voice_leave(&mut self, room: &str, person: &str) {
        self.assert_may_see("voice_leave", "voice.read");
        self.event("voice_leave", Some(room), Some(person), false, json!({ "person": person, "room": room }));
    }

    /// The rail's list changed (`folders_change`); `servers.folders` answers it from now.
    pub fn folders_change(&mut self, entries: Vec<Value>) {
        self.assert_may_see("folders_change", "servers.read");
        self.api.rail = entries.clone();
        self.event("folders_change", None, None, false, json!({ "entries": entries }));
    }

    /// A sidebar row taken by the manifest's `row_clicks` (`ctrl`, `shift`,
    /// `alt`, `ctrl+shift`, `middle`).
    pub fn row_click(&mut self, room: &str, click: &str) {
        assert!(self.has("channels.decorate"), "`row_click` only reaches a plugin with `channels.decorate`");
        let named = self.manifest["row_clicks"].as_array().is_some_and(|c| c.iter().any(|c| c == click));
        assert!(named, "the manifest's `row_clicks` doesn't name `{click}`");
        self.input(json!({ "kind": "row_click", "room": room, "click": click }));
    }

    /// A press on a row button the plugin put on a channel row (`person` for
    /// someone's row under a voice channel).
    pub fn row_button(&mut self, button: &str, room: &str, person: Option<&str>) {
        self.input(json!({ "kind": "widget", "slot": "channel.rows", "id": button, "value": person.unwrap_or_default(), "subject": room }));
    }

    /// A click on a notification the plugin sent (`id` empty for a room-only one)
    /// or on one of its buttons.
    pub fn notification_click(&mut self, id: &str) {
        self.input(json!({ "kind": "clicked", "from": "notification", "id": id }));
    }

    /// A click on a toast the plugin sent (`id` is the one it gave): the
    /// person's gesture, which opens its room and closes that toast.
    pub fn toast_click(&mut self, id: &str) {
        self.input(json!({ "kind": "clicked", "from": "toast", "id": id }));
    }

    /// The person closed the plugin's last toast (or let it go): it hears `dismissed`.
    pub fn toast_dismissed(&mut self) {
        self.input(json!({ "kind": "dismissed", "slot": "toast" }));
    }

    /// A menu row chosen with the open conversation and, for an emoji's menu,
    /// the emoji (`{ key, id?, name, animated, url? }`).
    pub fn menu_in(&mut self, action: &str, target: &str, room: Option<&str>, emoji: Option<Value>) {
        let mut input = json!({ "kind": "menu", "action": action, "target": target });
        if let Some(room) = room {
            input["room"] = json!(room);
        }
        if let Some(emoji) = emoji {
            input["emoji"] = emoji;
        }
        self.input(input);
    }

    /// Its mark on a row (`person` for someone's row under a voice channel).
    pub fn row(&self, room: &str, person: Option<&str>) -> Option<&Value> {
        let key = match person {
            Some(person) => format!("{room}|{person}"),
            None => room.to_owned(),
        };
        self.api.rows.get(&key)
    }
}

impl crate::Builder {
    /// `discord.invite` answers this invite card (`code` the one asked).
    pub fn invite_card(self, card: Value) -> Self {
        self.answer("discord.invite", move |asked| {
            let mut answer = card.clone();
            answer["code"] = asked["code"].clone();
            ok(answer)
        })
    }

    /// `discord.moderate` answers `true`.
    pub fn moderation_ok(self) -> Self {
        self.later_true(&["discord.moderate", "servers.arrange"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_checked() {
        assert!(row_fits(&json!({ "room": "r", "badges": [], "tooltip": "a\nb" })).is_ok());
        assert!(row_fits(&json!({ "badges": [] })).is_err());
        assert!(row_fits(&json!({ "room": "r", "buttons": [{ "id": "a" }, { "id": "b" }, { "id": "c" }, { "id": "d" }] })).is_err());
        assert!(row_fits(&json!({ "room": "r", "buttons": [{ "icon": "eye" }] })).is_err());
        assert!(row_fits(&json!({ "room": "r", "tooltip": "1\n2\n3\n4\n5" })).is_err());
        assert!(row_fits(&json!({ "room": "r", "badges": [1, 2, 3, 4] })).is_err());
    }

    #[test]
    fn moderation_is_checked() {
        let base = |extra: Value| {
            let mut v = json!({ "server": "1", "person": "2" });
            v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            v
        };
        assert!(moderation_fits(&base(json!({ "action": "kick" }))).is_ok());
        assert!(moderation_fits(&base(json!({ "action": "timeout", "minutes": 10 }))).is_ok());
        assert!(moderation_fits(&base(json!({ "action": "timeout", "minutes": 0 }))).is_err());
        assert!(moderation_fits(&base(json!({ "action": "ban", "delete_seconds": 700_000 }))).is_err());
        assert!(moderation_fits(&base(json!({ "action": "add_role" }))).is_err());
        assert!(moderation_fits(&base(json!({ "action": "move" }))).is_err());
        assert!(moderation_fits(&base(json!({ "action": "bonk" }))).is_err());
        assert!(moderation_fits(&json!({ "action": "kick", "server": "1" })).is_err());
    }

    #[test]
    fn arrange_and_notifications_are_checked() {
        assert!(arrange_fits(&json!({ "entries": [{ "servers": ["1"] }, { "folder": { "name": "F" }, "servers": ["2", "3"] }] })).is_ok());
        assert!(arrange_fits(&json!({ "entries": [{ "servers": ["1"] }, { "servers": ["discord:1"] }] })).is_err());
        assert!(arrange_fits(&json!({ "entries": [{ "folder": { "name": "a\nb" }, "servers": [] }] })).is_err());
        assert!(arrange_fits(&json!({})).is_err());
        assert!(notification_fits(&json!({ "text": "t", "buttons": [{ "id": "a", "label": "A" }] })).is_ok());
        assert!(notification_fits(&json!({ "text": "t", "buttons": [{ "id": "a" }] })).is_err());
        assert!(notification_fits(&json!({ "text": "" })).is_err());
        assert!(notification_fits(&json!({ "text": "t", "buttons": [{ "id": "a", "label": "x".repeat(33) }] })).is_err());
    }
}
