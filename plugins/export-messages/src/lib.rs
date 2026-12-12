//! Export messages: saves messages to a file the person picks the place of.
//!
//! Re-implemented from the behaviour of Equicord's ExportMessages; no code of
//! it is used. Yapfast hands the file to the person's save dialog, so the
//! plugin never chooses where it goes.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Export {
    host: Host,
    room: String,
    /// The message the menu was opened on, as the menu named it.
    target: String,
    /// The file being saved, and how many messages it holds, for the toast.
    saving: (String, usize),
    /// Export Contacts: the friends and the blocked, as they come.
    contacts: (Option<Vec<String>>, Option<Vec<String>>),
}

/// `YYYY-MM-DD HH:MM:SS` in UTC for Unix milliseconds.
pub fn stamp(ms: u64) -> String {
    let secs = ms / 1000;
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Days since 1970-01-01 to a civil date.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

fn author(message: &MessageView) -> &str {
    message.author.display_name.as_deref().unwrap_or(&message.author.name)
}

/// Discord's own id for a message row (`d:<snowflake>`), without the prefix.
fn message_id(id: &str) -> Option<&str> {
    yapfast_pdk::discord::message_id(id)
}

/// The author's Discord id.
fn author_id(message: &MessageView) -> &str {
    yapfast_pdk::discord::person_id(&message.author.id)
}

/// The messages as the file's text, oldest first.
pub fn render(messages: &[MessageView], format: &str, ids: bool, attachments: bool) -> String {
    if format == "json" {
        let items: Vec<Value> = messages
            .iter()
            .map(|m| {
                let mut item = json!({ "time": stamp(m.at), "author": author(m), "content": m.body });
                if ids {
                    if let Some(id) = message_id(&m.id) {
                        item["id"] = json!(id);
                    }
                    item["author_id"] = json!(author_id(m));
                }
                if attachments && !m.attachments.is_empty() {
                    item["attachments"] = json!(m.attachments.iter().map(|a| &a.name).collect::<Vec<_>>());
                }
                if m.edited {
                    item["edited"] = json!(true);
                }
                item
            })
            .collect();
        return yapfast_pdk::json::to_string_pretty(&items).unwrap_or_default();
    }
    let mut out = String::new();
    for m in messages {
        let who = author(m);
        let tag = match (ids, message_id(&m.id)) {
            (false, _) => String::new(),
            (true, Some(id)) => format!(" [{} / {}]", author_id(m), id),
            (true, None) => format!(" [{}]", author_id(m)),
        };
        if format == "markdown" {
            out.push_str(&format!("**{who}** · {}{tag}\n\n{}\n", stamp(m.at), m.body));
        } else {
            out.push_str(&format!("[{}] {who}{tag}: {}\n", stamp(m.at), m.body));
        }
        if attachments {
            for a in &m.attachments {
                out.push_str(&if format == "markdown" { format!("\n- attachment: {}\n", a.name) } else { format!("    attachment: {}\n", a.name) });
            }
        }
        if format == "markdown" {
            out.push_str("\n---\n\n");
        }
    }
    out
}

fn extension(format: &str) -> &'static str {
    match format {
        "markdown" => "md",
        "json" => "json",
        _ => "txt",
    }
}

/// Usernames from `people.friends` or `people.blocked`.
fn usernames(answer: &HostReturn) -> Vec<String> {
    let HostReturn::Ok(Value::Array(people)) = answer else { return Vec::new() };
    people.iter().filter_map(|person| person["name"].as_str().map(str::to_owned)).collect()
}

/// The original's contact list, as JSON.
pub fn contacts_json(friends: &[String], blocked: &[String]) -> String {
    yapfast_pdk::json::to_string_pretty(&json!({
        "friendsAdded": friends,
        "blockedUsers": blocked,
        "incomingFriendRequests": [],
        "outgoingFriendRequests": [],
    }))
    .unwrap_or_default()
}

impl Export {
    /// The settings page: the manifest's rows, then Export Contacts' button
    /// while it is on.
    fn page(&self) {
        let mut rows = vec![ui::row([ui::settings_form(&[])])];
        if self.host.boolean("export_contacts") {
            rows.push(ui::row([ui::setting("Contacts", "Your friends and the people you blocked, as a JSON file.", ui::primary("contacts", "Export"))]));
        }
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn export_contacts(&mut self) {
        self.contacts = (None, None);
        for (method, tag) in [(method::PEOPLE_FRIENDS, "contacts.friends"), (method::PEOPLE_BLOCKED, "contacts.blocked")] {
            if let Some(answer) = self.host.ask(method, json!({}), tag) {
                self.reply(tag.to_owned(), answer);
            }
        }
    }

    fn contacts_ready(&mut self) {
        let (Some(friends), Some(blocked)) = &self.contacts else { return };
        if friends.is_empty() && blocked.is_empty() {
            self.contacts = (None, None);
            return ui::toast("Couldn't export contacts: Yapfast hasn't loaded your friends list");
        }
        let text = contacts_json(friends, blocked);
        self.contacts = (None, None);
        if let Some(answer) = self.host.ask("files.save", json!({ "name": "contacts.json", "text": text }), "contacts.saved") {
            self.reply("contacts.saved".to_owned(), answer);
        }
    }

    fn save(&mut self, messages: Vec<MessageView>, name: &str) {
        if messages.is_empty() {
            kit::ui::toast("Failed to export message");
            return;
        }
        let format = self.host.string("format");
        let text = render(&messages, &format, self.host.boolean("ids"), self.host.boolean("attachments"));
        let file = format!("{name}.{}", extension(&format));
        self.saving = (file.clone(), messages.len());
        if let Some(answer) = self.host.ask("files.save", json!({ "name": file, "text": text }), "saved") {
            self.reply("saved".to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        match (tag.as_str(), answer) {
            ("selected", _) => {}
            ("contacts.friends", answer) => {
                self.contacts.0 = Some(usernames(&answer));
                self.contacts_ready();
            }
            ("contacts.blocked", answer) => {
                self.contacts.1 = Some(usernames(&answer));
                self.contacts_ready();
            }
            ("contacts.saved", HostReturn::Ok(value)) => {
                if value["saved"].as_bool().unwrap_or(true) {
                    ui::toast("Contacts exported successfully as contacts.json");
                }
            }
            ("contacts.saved", HostReturn::Error { message: why } | HostReturn::Denied { reason: why }) => ui::toast(&format!("Couldn't export contacts: {why}")),
            ("saved", HostReturn::Ok(value)) => {
                let saved = value["saved"].as_bool().unwrap_or(true);
                if saved {
                    let (file, count) = &self.saving;
                    let what = if *count == 1 { "Message" } else { "Messages" };
                    kit::ui::toast(&format!("{what} exported successfully as {file}"));
                }
            }
            ("saved", HostReturn::Error { .. } | HostReturn::Denied { .. }) => kit::ui::toast("Failed to export message"),
            ("get", HostReturn::Ok(value)) => {
                if let Ok(message) = yapfast_pdk::json::from_value::<MessageView>(value) {
                    // The original's message-<id>-<date>: the day it's
                    // exported, or the message's own if the app has no time.
                    let now = kit::now_ms();
                    let day = stamp(if now > 0 { now } else { message.at });
                    // The menu's own item (`d:<snowflake>`), without the colon a file name can't hold.
                    let id = message_id(&self.target).or_else(|| message_id(&message.id)).unwrap_or("export");
                    let name = format!("message-{id}-{}", &day[..10]);
                    self.save(vec![message], &name);
                }
            }
            ("history", HostReturn::Ok(value)) => {
                let list = value.get("messages").cloned().unwrap_or(value);
                let mut messages: Vec<MessageView> = yapfast_pdk::json::from_value(list).unwrap_or_default();
                messages.sort_by_key(|m| m.at);
                self.save(messages, "messages");
            }
            (tag, other) => log::warn(format!("{tag}: {other:?}")),
        }
    }
}

impl Plugin for Export {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            self.reply(tag, answer);
        }
        if touched {
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, .. } = &input
            && slot == "settings.page"
        {
            match id.as_str() {
                "contacts" => self.export_contacts(),
                "#opened" => self.page(),
                _ => {}
            }
            return;
        }
        let Input::Menu { action, target } = input else { return };
        if action != "export" {
            return;
        }
        if self.room.is_empty() {
            return;
        }
        self.target = target.clone();
        let room = self.room.clone();
        if let Some(answer) = self.host.ask(method::MESSAGES_GET, json!({ "room": room, "message": target }), "get") {
            self.reply("get".to_owned(), answer);
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let room = command.room.clone().unwrap_or_else(|| self.room.clone());
        if room.is_empty() {
            return Ok(Reply::failed("Open a conversation first."));
        }
        let count = command.integer("count").unwrap_or(100).clamp(1, 500);
        if let Some(answer) = self.host.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": count }), "history") {
            self.reply("history".to_owned(), answer);
        }
        Ok(Reply::None)
    }
}

yapfast_plugin!(Export);

#[cfg(test)]
mod tests {
    use super::*;

    fn message() -> MessageView {
        yapfast_pdk::json::from_value(json!({
            "id": "9", "room": "r", "body": "hello\nthere", "at": 1_767_225_600_000u64,
            "author": { "id": "42", "name": "ada", "display_name": "Ada" },
            "attachments": [{ "id": "1", "name": "a.png", "bytes": 3, "media": "discord://x" }]
        }))
        .unwrap()
    }

    #[test]
    fn dates() {
        assert_eq!(stamp(0), "1970-01-01 00:00:00");
        assert_eq!(stamp(1_767_225_600_000), "2026-01-01 00:00:00");
        assert_eq!(stamp(951_782_400_000 + 86_400_000 + 3_661_000), "2000-03-01 01:01:01");
    }

    #[test]
    fn formats() {
        let all = [message()];
        assert_eq!(render(&all, "text", false, true), "[2026-01-01 00:00:00] Ada: hello\nthere\n    attachment: a.png\n");
        assert!(render(&all, "markdown", true, false).starts_with("**Ada** · 2026-01-01 00:00:00 [42 / 9]"));
        let json: Value = yapfast_pdk::json::from_str(&render(&all, "json", true, true)).unwrap();
        assert_eq!(json[0]["author_id"], "42");
        assert_eq!(json[0]["attachments"][0], "a.png");
    }
}
