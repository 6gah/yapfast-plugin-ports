//! Read All Notifications Button: one button that marks every server read.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's
//! ReadAllNotificationsButton and BetterDiscord's ReadAllNotificationsButton
//! (GPL-3.0); no code of them is used. `discord.mark_read` marks a server's
//! unread channels read as its menu does, and a server with none is left
//! alone, so the plugin asks it once per server of `servers.list`.

use kit::{Host, ui};
use yapfast_pdk::call::{self, HostReturn};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The tags `servers.list` and `rooms.list` answer later under.
const SERVERS: &str = "read.servers";
const ROOMS: &str = "read.rooms";

/// A server as `servers.list` names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub id: String,
    pub muted: bool,
}

/// What a press marks, as the settings (or the command) say.
#[derive(Clone, Debug, Default)]
struct Plan {
    servers: bool,
    muted: bool,
    dms: bool,
    mode: String,
    off: Vec<String>,
    only: Vec<String>,
    report: bool,
}

/// A press waiting for the lists it asked for.
#[derive(Default)]
struct Run {
    plan: Plan,
    servers: Option<Vec<Server>>,
    rooms: Option<Vec<String>>,
}

#[derive(Default)]
struct ReadAll {
    host: Host,
    run: Option<Run>,
    /// A plan held back while the confirmation dialog is open.
    asking: Option<Plan>,
}

/// The servers to mark, in the list's order.
pub fn pick(servers: &[Server], plan_mode: &str, off: &[String], only: &[String], muted: bool) -> Vec<String> {
    servers
        .iter()
        .filter(|server| muted || !server.muted)
        .filter(|server| match plan_mode {
            "leave_out" => !off.contains(&server.id),
            "only" => only.contains(&server.id),
            _ => true,
        })
        .map(|server| server.id.clone())
        .collect()
}

/// A picker's ids (`discord:<server>`) as plain server ids.
pub fn server_ids(value: Option<Value>) -> Vec<String> {
    let all: Vec<String> = match value {
        Some(Value::Array(items)) => items.iter().filter_map(|item| item.as_str().map(str::to_owned)).collect(),
        Some(Value::String(one)) if !one.is_empty() => vec![one],
        _ => Vec::new(),
    };
    all.iter().map(|id| kit::text::server_id(id).to_owned()).collect()
}

fn servers_of(answer: &HostReturn) -> Option<Vec<Server>> {
    let HostReturn::Ok(Value::Array(servers)) = answer else { return None };
    Some(
        servers
            .iter()
            .filter_map(|server| Some(Server { id: server["id"].as_str()?.to_owned(), muted: server["muted"].as_bool().unwrap_or(false) }))
            .collect(),
    )
}

/// The direct messages and group chats of `rooms.list`.
fn direct_messages(answer: &HostReturn) -> Option<Vec<String>> {
    let HostReturn::Ok(Value::Array(rooms)) = answer else { return None };
    Some(rooms.iter().filter(|room| room["dm"] == true).filter_map(|room| room["id"].as_str().map(str::to_owned)).collect())
}

/// `1 server`, `3 servers`.
fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

impl ReadAll {
    fn plan(&self, what: &str) -> Plan {
        let (servers, dms) = match what.trim().to_lowercase().as_str() {
            "servers" | "server" => (true, false),
            "dms" | "dm" => (false, true),
            "all" | "both" => (true, true),
            _ => (self.host.boolean("servers"), self.host.boolean("dms")),
        };
        Plan {
            servers,
            dms,
            muted: self.host.boolean("muted") || what.trim().eq_ignore_ascii_case("all"),
            mode: self.host.string("scope_mode"),
            off: server_ids(self.host.setting("servers_off")),
            only: server_ids(self.host.setting("servers_only")),
            report: self.host.boolean("report"),
        }
    }

    /// A press: the confirmation first when asked for.
    fn press(&mut self, what: &str) {
        let plan = self.plan(what);
        if self.host.boolean("confirm") {
            self.asking = Some(plan);
            ui::dialog(ui::tree([
                ui::row([ui::title("Mark everything read?")]),
                ui::row([ui::text("Servers and conversations with unread messages lose their unread marks.")]),
                ui::dialog_buttons(Some(("ask.cancel", "Cancel")), ("ask.ok", "Mark read"), "primary"),
            ]));
        } else {
            self.start(plan);
        }
    }

    /// Asks for the lists the plan needs; marks once they are in.
    fn start(&mut self, plan: Plan) {
        if !plan.servers && !plan.dms {
            if plan.report {
                ui::toast_icon("Nothing to mark: turn on Servers or Direct messages", "bell-off");
            }
            return;
        }
        let (want_servers, want_rooms) = (plan.servers, plan.dms);
        self.run = Some(Run { plan, servers: None, rooms: None });
        if want_servers
            && let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), SERVERS)
        {
            self.listed(SERVERS, &answer);
        }
        if want_rooms
            && let Some(answer) = self.host.ask(method::ROOMS_LIST, json!({}), ROOMS)
        {
            self.listed(ROOMS, &answer);
        }
    }

    /// A list arrived (at once or later); marks when every one is here.
    fn listed(&mut self, tag: &str, answer: &HostReturn) {
        let Some(run) = self.run.as_mut() else { return };
        match tag {
            SERVERS => match servers_of(answer) {
                Some(list) => run.servers = Some(list),
                None => return self.failed(answer),
            },
            _ => match direct_messages(answer) {
                Some(list) => run.rooms = Some(list),
                None => return self.failed(answer),
            },
        }
        if (run.plan.servers && run.servers.is_none()) || (run.plan.dms && run.rooms.is_none()) {
            return;
        }
        let Some(run) = self.run.take() else { return };
        let ids = run.servers.map(|list| pick(&list, &run.plan.mode, &run.plan.off, &run.plan.only, run.plan.muted)).unwrap_or_default();
        let rooms = run.rooms.unwrap_or_default();
        let (servers, chats) = (mark(&ids), mark(&rooms));
        if !run.plan.report {
            return;
        }
        match (servers, chats) {
            (Err(reason), _) | (_, Err(reason)) => ui::toast_icon(&format!("Couldn't mark everything read: {reason}"), "bell-off"),
            (Ok(0), Ok(0)) => ui::toast_icon("Nothing to mark", "check"),
            (Ok(s), Ok(0)) => ui::toast_icon(&format!("Marked {} read", count(s, "server", "servers")), "check"),
            (Ok(0), Ok(c)) => ui::toast_icon(&format!("Marked {} read", count(c, "conversation", "conversations")), "check"),
            (Ok(s), Ok(c)) => ui::toast_icon(&format!("Marked {} and {} read", count(s, "server", "servers"), count(c, "conversation", "conversations")), "check"),
        }
    }

    fn failed(&mut self, answer: &HostReturn) {
        let reason = match answer {
            HostReturn::Error { message } | HostReturn::Denied { reason: message } => message.clone(),
            _ => "Yapfast didn't answer".to_owned(),
        };
        if let Some(run) = self.run.take()
            && run.plan.report
        {
            ui::toast_icon(&format!("Couldn't mark everything read: {reason}"), "bell-off");
        }
    }
}

/// Marks each room read; how many were asked, or why the first refusal came.
fn mark(rooms: &[String]) -> Result<usize, String> {
    let mut done = 0;
    for room in rooms {
        match call::send(method::DISCORD_MARK_READ, json!({ "room": room })) {
            Ok(HostReturn::Denied { reason }) => return Err(reason),
            Ok(HostReturn::Error { message }) => return Err(message),
            // Anything else (the room had nothing unread, or one of the
            // servers has gone) leaves the others to go on.
            _ => done += 1,
        }
    }
    Ok(done)
}

impl Plugin for ReadAll {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            if tag == SERVERS || tag == ROOMS {
                self.listed(&tag, &answer);
            }
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let what = command.string("what").unwrap_or_default().to_owned();
        self.press(&what);
        Ok(Reply::None)
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, .. } if action == "read_all" => self.press(""),
            Input::Widget { slot, id, .. } if slot == "dialog" => match id.as_str() {
                // The dialog's buttons close it: the window leaves a plugin's dialog up until it goes.
                "ask.ok" => {
                    ui::clear_slot("dialog");
                    if let Some(plan) = self.asking.take() {
                        self.start(plan);
                    }
                }
                "ask.cancel" => {
                    ui::clear_slot("dialog");
                    self.asking = None;
                }
                _ => {}
            },
            _ => {}
        }
    }
}

yapfast_plugin!(ReadAll);

#[cfg(test)]
mod tests {
    use super::*;

    fn s(id: &str, muted: bool) -> Server {
        Server { id: id.into(), muted }
    }

    #[test]
    fn muted_servers_wait_unless_asked_for() {
        let all = [s("1", false), s("2", true), s("3", false)];
        assert_eq!(pick(&all, "everywhere", &[], &[], false), ["1", "3"]);
        assert_eq!(pick(&all, "everywhere", &[], &[], true), ["1", "2", "3"]);
    }

    #[test]
    fn the_list_leaves_servers_out_or_lets_only_them_in() {
        let all = [s("1", false), s("2", false), s("3", false)];
        let list = vec!["2".to_owned()];
        assert_eq!(pick(&all, "leave_out", &list, &[], false), ["1", "3"]);
        assert_eq!(pick(&all, "only", &[], &list, false), ["2"]);
        assert!(pick(&all, "only", &[], &[], false).is_empty());
    }

    #[test]
    fn picker_values_lose_their_network() {
        assert_eq!(server_ids(Some(json!(["discord:5", "6"]))), ["5", "6"]);
        assert!(server_ids(None).is_empty());
    }

    #[test]
    fn counts_read_plainly() {
        assert_eq!(count(1, "server", "servers"), "1 server");
        assert_eq!(count(3, "server", "servers"), "3 servers");
    }
}
