//! ServerListIndicators: the online friend count and the server count in the server list.
//!
//! A port of Vencord's ServerListIndicators (GPL-3.0-or-later, Rini; Equicord's copy is the
//! same). The original draws two lines of text above the server list ("12 online", "34 servers");
//! here each is one of the plugin's own rail buttons with the number in its pill and the words as
//! its label and tooltip (`ui.mark_place` on a `rail_item`). Friends who are online come from
//! `people.platforms` (each friend's sign-in clients and status, read per 200 friends on a timer),
//! the server count from `servers.list`.

use kit::{Host, MemberBadge, PlaceMark, rail};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const REFRESH: &str = "refresh";
const FRIENDS: &str = "friends";
const SERVERS: &str = "servers";
/// `people.platforms` takes this many people a call.
const CHUNK: usize = 200;

#[derive(Default)]
struct ServerListIndicators {
    host: Host,
    friends: Vec<String>,
    /// Friends counted online so far in this read, and the chunks still to answer.
    online: usize,
    waiting: usize,
    /// The count of the last finished read, if there was one.
    online_now: Option<usize>,
    servers: Option<usize>,
    shown: Vec<(&'static str, Value)>,
}

/// Whether one client status counts as online under the settings.
pub fn counts(status: &str, idle: bool, dnd: bool) -> bool {
    match status {
        "online" => true,
        "idle" => idle,
        "dnd" => dnd,
        _ => false,
    }
}

/// Whether a person's `platforms` object (`{ desktop: "online", mobile: "idle" }`) counts as online.
pub fn person_online(platforms: &Value, idle: bool, dnd: bool) -> bool {
    platforms.as_object().is_some_and(|clients| clients.values().filter_map(Value::as_str).any(|status| counts(status, idle, dnd)))
}

impl ServerListIndicators {
    fn wants(&self, which: &str) -> bool {
        match self.host.string("mode").as_str() {
            "both" => true,
            "server" => which == SERVERS,
            _ => which == FRIENDS,
        }
    }

    fn draw(&mut self) {
        let mut now: Vec<(&'static str, Value)> = Vec::new();
        for (which, count, noun, label) in [
            (FRIENDS, self.online_now, "online", "Friends online"),
            (SERVERS, self.servers, "servers", "Servers"),
        ] {
            let mark = if self.wants(which) {
                let words = count.map_or_else(|| label.to_owned(), |n| format!("{n} {noun}"));
                let mut mark = PlaceMark::rail_item(which).name(&words).tooltip(&words);
                if let Some(n) = count {
                    mark = mark.badge(MemberBadge::new(&n.to_string(), if which == FRIENDS { "success" } else { "accent" }));
                }
                mark
            } else {
                PlaceMark::rail_item(which).hidden(true)
            };
            now.push((which, mark.request().payload.clone()));
            if !self.shown.iter().any(|(w, p)| *w == which && *p == mark.request().payload) {
                mark.send();
            }
        }
        self.shown = now;
    }

    /// Starts a read: friends first, then their status in chunks, and the server count.
    fn read(&mut self) {
        if self.wants(SERVERS) {
            if let Some(answer) = self.host.ask("servers.list", json!({}), "servers") {
                self.reply("servers", &answer);
            }
        }
        if self.wants(FRIENDS) {
            if let Some(answer) = self.host.ask("people.friends", json!({}), "friends") {
                self.reply("friends", &answer);
            }
        }
        let _ = timers::after(u64::from(self.refresh()) * 1000, REFRESH);
    }

    fn refresh(&self) -> u32 {
        self.host.integer("refresh_seconds").clamp(15, 600) as u32
    }

    fn reply(&mut self, tag: &str, answer: &HostReturn) {
        let HostReturn::Ok(Value::Array(list)) = answer else { return };
        match tag {
            "servers" => {
                self.servers = Some(list.len());
                self.draw();
            }
            "friends" => {
                self.friends = list.iter().filter_map(|one| one["id"].as_str().map(str::to_owned)).collect();
                self.online = 0;
                self.waiting = 0;
                let chunks: Vec<Vec<String>> = self.friends.chunks(CHUNK).map(<[String]>::to_vec).collect();
                if chunks.is_empty() {
                    self.online_now = Some(0);
                    self.draw();
                }
                for (index, people) in chunks.into_iter().enumerate() {
                    self.waiting += 1;
                    if let Some(answer) = self.host.ask("people.platforms", json!({ "people": people }), &format!("platforms.{index}")) {
                        self.reply(&format!("platforms.{index}"), &answer);
                    }
                }
            }
            _ if tag.starts_with("platforms.") => {
                let (idle, dnd) = (self.host.boolean("count_idle"), self.host.boolean("count_dnd"));
                self.online += list.iter().filter(|one| person_online(&one["platforms"], idle, dnd)).count();
                self.waiting = self.waiting.saturating_sub(1);
                if self.waiting == 0 {
                    self.online_now = Some(self.online);
                    self.draw();
                }
            }
            _ => {}
        }
    }
}

impl Plugin for ServerListIndicators {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.draw();
        self.read();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            self.reply(tag, answer);
        }
        if answers.touched() {
            self.draw();
            self.read();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Menu { action, .. } = input
            && (action == FRIENDS || action == SERVERS)
        {
            // A press reads the count again at once.
            self.read();
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == REFRESH {
            self.read();
        }
        Ok(())
    }
}

yapfast_plugin!(ServerListIndicators);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert_eq!(manifest["rail_items"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_friend_counts_when_any_client_is_not_offline() {
        assert!(person_online(&json!({ "desktop": "online" }), true, true));
        assert!(person_online(&json!({ "mobile": "idle" }), true, true));
        assert!(!person_online(&json!({ "mobile": "idle" }), false, true));
        assert!(!person_online(&json!({ "web": "dnd" }), true, false));
        assert!(person_online(&json!({ "web": "dnd", "desktop": "online" }), false, false));
        assert!(!person_online(&json!({}), true, true));
        assert!(!person_online(&Value::Null, true, true));
    }
}
