//! Random Voice: a button near mute that joins a random voice channel.
//!
//! A port of Equicord's RandomVoice (GPL-3.0-or-later, xijexo, omaw and thororen,
//! https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/randomVoice).
//! The button sits over the account at the sidebar's foot (as the original's user-area button sits by mute), with a second
//! button for the original's right-click menu, which opens as a dialog. The keybind is Yapfast's own keybind for the plugin.

use std::collections::BTreeMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::timers;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const SLOT: &str = "account.panel";
/// The original waits 100 ms a try, 40 tries, for the call to be joined; a Yapfast join takes a moment longer.
const AFTER_MS: u64 = 400;
const AFTER_TRIES: u32 = 30;

/// Someone in a voice channel, as the sidebar lists them.
#[derive(Clone, Debug, Default, PartialEq)]
struct Who {
    id: String,
    own: bool,
    muted: bool,
    deafened: bool,
    streaming: bool,
    video: bool,
}

/// A voice channel with people in it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Channel {
    room: String,
    /// The server's bare id and the channel's.
    server: String,
    channel: String,
    people: Vec<Who>,
    /// Its user limit (host-r20); none when it has none, or the host sends none.
    user_limit: Option<usize>,
    /// A stage channel (host-r20 `kind`).
    stage: bool,
}

/// The limit the original reckons with when a channel has none.
const NO_LIMIT: usize = 99;

/// Every setting the search reads.
#[derive(Clone, Debug, PartialEq)]
struct Rules {
    mode: String,
    servers: Vec<String>,
    op: String,
    amount: usize,
    friends_first: bool,
    avoid_afk: bool,
    video: bool,
    stream: bool,
    mute: bool,
    deafen: bool,
    include: bool,
    avoid: bool,
    /// Spaces left (the limit less the people in it) and the channel's own limit, each with its comparison.
    spaces_op: String,
    spaces: usize,
    limit_op: String,
    limit: usize,
    avoid_stages: bool,
}

fn bare(id: &str) -> &str {
    yapfast_pdk::discord::server_id(id)
}

/// The original's `matchesOperation`: `more` is the channel having more people than the amount.
fn compares(op: &str, people: usize, amount: usize) -> bool {
    match op {
        "equal" => people == amount,
        "less" => people < amount,
        _ => people > amount,
    }
}

/// The original's `matchesStateFilters`: every state switched on is the person's.
fn state_matches(who: &Who, rules: &Rules) -> bool {
    !(rules.mute && !who.muted || rules.deafen && !who.deafened || rules.video && !who.video || rules.stream && !who.streaming)
}

fn has_state_filters(rules: &Rules) -> bool {
    rules.mute || rules.deafen || rules.video || rules.stream
}

/// Whether a channel passes the user count and the state filters (`matchesChannelFilters`).
fn passes(channel: &Channel, rules: &Rules) -> bool {
    let limit = channel.user_limit.unwrap_or(NO_LIMIT);
    if !compares(&rules.spaces_op, limit.saturating_sub(channel.people.len()), rules.spaces)
        || !compares(&rules.op, channel.people.len(), rules.amount)
        || !compares(&rules.limit_op, limit, rules.limit)
    {
        return false;
    }
    if rules.avoid_stages && channel.stage {
        return false;
    }
    if !has_state_filters(rules) {
        return true;
    }
    let any = channel.people.iter().any(|who| state_matches(who, rules));
    !(rules.include && !any) && !(rules.avoid && any)
}

fn in_scope(server: &str, rules: &Rules) -> bool {
    match rules.mode.as_str() {
        "only" => rules.servers.iter().any(|s| bare(s) == server),
        "except" => !rules.servers.iter().any(|s| bare(s) == server),
        _ => true,
    }
}

/// The channels of `rooms` (what `rooms.list` answers) a join may pick, before the AFK test.
fn candidates(rooms: &[Value], rules: &Rules, current: Option<&str>) -> Vec<Channel> {
    rooms
        .iter()
        .filter_map(|r| {
            let room = r["room"].as_str().or_else(|| r["id"].as_str())?;
            let (server, channel) = yapfast_pdk::discord::room_parts(room)?;
            if server == "@me" || r["dm"].as_bool().unwrap_or(false) || r["group"].as_bool().unwrap_or(false) {
                return None;
            }
            let people: Vec<Who> = r["voice"]
                .as_array()?
                .iter()
                .filter_map(|p| {
                    Some(Who {
                        id: p["id"].as_str()?.to_owned(),
                        own: p["own"].as_bool().unwrap_or(false),
                        muted: p["muted"].as_bool().unwrap_or(false),
                        deafened: p["deafened"].as_bool().unwrap_or(false),
                        streaming: p["streaming"].as_bool().unwrap_or(false),
                        video: p["video"].as_bool().unwrap_or(false),
                    })
                })
                .collect();
            // Channels nobody is in are not found (the original reads the voice states), and neither is the one this
            // account is in.
            if people.is_empty() || people.iter().any(|p| p.own) || current == Some(room) {
                return None;
            }
            Some(Channel {
                room: room.to_owned(),
                server: server.to_owned(),
                channel: channel.to_owned(),
                people,
                user_limit: r["user_limit"].as_u64().map(|n| n as usize).filter(|n| *n > 0),
                stage: r["kind"].as_str() == Some("stage"),
            })
        })
        .filter(|c| in_scope(&c.server, rules))
        .filter(|c| passes(c, rules))
        .collect()
}

/// The pool a random pick is made from: channels with friends first, when that is wanted and there are some.
fn pool<'a>(found: &'a [Channel], rules: &Rules, friends: &[String]) -> Vec<&'a Channel> {
    if rules.friends_first {
        let with: Vec<&Channel> = found.iter().filter(|c| c.people.iter().any(|p| friends.iter().any(|f| f == yapfast_pdk::discord::person_id(&p.id)))).collect();
        if !with.is_empty() {
            return with;
        }
    }
    found.iter().collect()
}

#[derive(Default)]
struct RandomVoice {
    host: Host,
    friends: Vec<String>,
    /// The account's servers: (bare id, name).
    servers: Vec<(String, String)>,
    /// A server's AFK channel (bare id), once asked; `None` for none.
    afk: BTreeMap<String, Option<String>>,
    /// A search waiting for AFK channels: what it found, and the servers still to answer.
    waiting: Option<(Vec<Channel>, Vec<String>)>,
    /// A joined channel's follow-ups, and how many times they were looked for.
    after: Option<(String, u32)>,
    /// How many others were in the call this account is in, to tell when it emptied.
    others: usize,
    seed: u64,
}

impl RandomVoice {
    fn rules(&self) -> Rules {
        let servers = match self.host.setting("servers") {
            Some(Value::Array(list)) => list.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
            _ => Vec::new(),
        };
        Rules {
            mode: self.host.string("servers_mode"),
            servers,
            op: self.host.string("user_amount_operation"),
            amount: self.host.number("user_amount").max(0.0) as usize,
            friends_first: self.host.boolean("prioritize_friends"),
            avoid_afk: self.host.boolean("avoid_afk"),
            video: self.host.boolean("video"),
            stream: self.host.boolean("stream"),
            mute: self.host.boolean("mute"),
            deafen: self.host.boolean("deafen"),
            include: self.host.boolean("include_states"),
            avoid: self.host.boolean("avoid_states"),
            spaces_op: self.host.string("spaces_left_operation"),
            spaces: self.host.number("spaces_left").max(0.0) as usize,
            limit_op: self.host.string("vc_limit_operation"),
            limit: self.host.number("vc_limit").max(0.0) as usize,
            avoid_stages: self.host.boolean("avoid_stages"),
        }
    }

    fn random(&mut self, below: usize) -> usize {
        // xorshift, seeded from the clock: the host has no random call.
        if self.seed == 0 {
            self.seed = kit::now_ms() | 1;
        }
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % below.max(1) as u64) as usize
    }

    fn panel(&self) {
        ui::set_slot(
            SLOT,
            ui::tree([ui::row([
                ui::at_end(ui::icon_button("random", "shuffle", "Random Voice")),
                ui::at_end(ui::icon_button("filters", "settings", "Random Voice filters")),
            ])]),
        );
    }

    /// The button: look for a channel and join it.
    fn join_random(&mut self) {
        let rules = self.rules();
        let current = match kit::Request::new(method::VOICE_STATE, json!({})).call() {
            HostReturn::Ok(v) if !v.is_null() => v["room"].as_str().map(str::to_owned),
            _ => None,
        };
        let rooms = match kit::Request::new(method::ROOMS_LIST, json!({ "limit": 2000 })).call() {
            HostReturn::Ok(Value::Array(rooms)) => rooms,
            _ => Vec::new(),
        };
        let found = candidates(&rooms, &rules, current.as_deref());
        if rules.avoid_afk {
            let missing: Vec<String> = found.iter().map(|c| c.server.clone()).filter(|s| !self.afk.contains_key(s)).fold(Vec::new(), |mut all, s| {
                if !all.contains(&s) {
                    all.push(s);
                }
                all
            });
            if !missing.is_empty() {
                for server in &missing {
                    if let Some(answer) = self.host.ask(method::SERVERS_DETAILS, json!({ "server": server }), &format!("afk:{server}")) {
                        self.afk_known(server, &answer);
                    }
                }
                if missing.iter().any(|s| !self.afk.contains_key(s)) {
                    self.waiting = Some((found, missing));
                    return;
                }
            }
        }
        self.pick(found, &rules);
    }

    fn afk_known(&mut self, server: &str, answer: &HostReturn) {
        let afk = match answer {
            HostReturn::Ok(details) => details["afk_channel"].as_str().map(|c| c.rsplit(':').next().unwrap_or(c).to_owned()),
            _ => None,
        };
        self.afk.insert(server.to_owned(), afk);
        if let Some((found, servers)) = self.waiting.take() {
            if servers.iter().all(|s| self.afk.contains_key(s)) {
                let rules = self.rules();
                self.pick(found, &rules);
            } else {
                self.waiting = Some((found, servers));
            }
        }
    }

    fn pick(&mut self, found: Vec<Channel>, rules: &Rules) {
        let found: Vec<Channel> = found
            .into_iter()
            .filter(|c| !(rules.avoid_afk && self.afk.get(&c.server).and_then(Option::as_deref) == Some(c.channel.as_str())))
            .collect();
        let friends = self.friends.clone();
        let chosen = {
            let pool = pool(&found, rules, &friends);
            if pool.is_empty() {
                None
            } else {
                let at = self.random(pool.len());
                Some(pool[at].clone())
            }
        };
        let Some(channel) = chosen else {
            ui::toast_icon("Failed to find a voice channel.", "close");
            return;
        };
        // The window answers a join, sometimes a frame or two later: then it is finished in `reply`.
        if let Some(answer) = kit::voice::join(&channel.room, false).ask(&mut self.host, &format!("join:{}", channel.room)) {
            self.joined(&channel.room, &answer);
        }
    }

    /// Yapfast's answer to the join, at once or later.
    fn joined(&mut self, room: &str, answer: &HostReturn) {
        match kit::request::refusal(answer) {
            Some(why) => ui::toast_icon(&format!("Couldn't join: {why}"), "close"),
            None => {
                // The original's Auto mute and Auto deafen (voice.set, host-r20): deafening mutes as well.
                if self.host.boolean("self_deafen") {
                    let _ = yapfast_pdk::voice::set_deafened(true);
                } else if self.host.boolean("self_mute") {
                    let _ = yapfast_pdk::voice::set_muted(true);
                }
                if self.host.boolean("notify_join") {
                    ui::toast_icon("Joining a random voice channel", "shuffle");
                }
                if self.host.boolean("auto_navigate") {
                    kit::Request::new(method::DISCORD_OPEN_ROOM, json!({ "room": room })).post();
                }
                if self.host.boolean("auto_camera") || self.host.boolean("auto_stream") {
                    self.after = Some((room.to_owned(), 0));
                    let _ = timers::after(AFTER_MS, "after");
                }
            }
        }
    }

    /// The camera and the share, once the call is joined (the original's `runAfterVoiceJoin`).
    fn follow_up(&mut self) {
        let Some((room, tries)) = self.after.clone() else { return };
        let joined = matches!(
            kit::Request::new(method::VOICE_STATE, json!({})).call(),
            HostReturn::Ok(v) if v["room"].as_str() == Some(room.as_str()) && v["phase"].as_str() == Some("connected")
        );
        if !joined {
            if tries < AFTER_TRIES {
                self.after = Some((room, tries + 1));
                let _ = timers::after(AFTER_MS, "after");
            } else {
                self.after = None;
            }
            return;
        }
        self.after = None;
        // Both may be answered later: the first camera and the first share ask the person.
        if self.host.boolean("auto_camera")
            && let Some(answer) = kit::voice::set_camera(true).ask(&mut self.host, "camera")
        {
            self.followed("camera", &answer);
        }
        if self.host.boolean("auto_stream")
            && let Some(answer) = kit::voice::go_live(None, None).ask(&mut self.host, "golive")
        {
            self.followed("golive", &answer);
        }
    }

    /// The camera's or the share's answer: a refusal says why.
    fn followed(&self, tag: &str, answer: &HostReturn) {
        if let Some(why) = kit::request::refusal(answer) {
            let what = if tag == "camera" { "turn the camera on" } else { "go live" };
            ui::toast_icon(&format!("Couldn't {what}: {why}"), "close");
        }
    }

    fn voice_state(&mut self, payload: &Value) {
        let people = payload["people"].as_array().cloned().unwrap_or_default();
        let others = people.iter().filter(|p| !p["own"].as_bool().unwrap_or(false)).count();
        let in_call = payload["room"].as_str().is_some_and(|r| !r.is_empty());
        let emptied = in_call && self.others > 0 && others == 0;
        self.others = if in_call { others } else { 0 };
        if emptied && self.host.boolean("leave_empty") {
            ui::set_slot(
                "toast",
                ui::tree([ui::row([ui::list_row("", "Everyone left", "Find another voice channel?", false, [ui::small(ui::primary("again", "Find one"))])])]),
            );
        }
    }

    /// The original's right-click menu, as a dialog.
    fn dialog(&self) {
        let rules = self.rules();
        let mut rows = vec![ui::row([ui::title("Random Voice")])];
        rows.push(ui::row([ui::caption("Servers")]));
        let modes = ["All servers", "Only these", "All but these"];
        let mode = match rules.mode.as_str() {
            "only" => modes[1],
            "except" => modes[2],
            _ => modes[0],
        };
        rows.push(ui::row([ui::segmented("mode", &modes, mode)]));
        if rules.mode != "all" {
            for (id, name) in &self.servers {
                let on = rules.servers.iter().any(|s| bare(s) == id);
                rows.push(ui::row([ui::toggle(&format!("srv:{id}"), &ui::clip(name, 60), on)]));
            }
        }
        rows.push(ui::row([ui::caption("State filters")]));
        for (key, label) in [("mute", "Muted"), ("deafen", "Deafened"), ("video", "Camera"), ("stream", "Stream")] {
            rows.push(ui::row([ui::toggle(&format!("t:{key}"), label, self.host.boolean(key))]));
        }
        rows.push(ui::row([ui::toggle("t:include_states", "Include filters", rules.include)]));
        rows.push(ui::row([ui::toggle("t:avoid_states", "Avoid filters", rules.avoid)]));
        rows.push(ui::row([ui::caption("User amount")]));
        rows.push(ui::row([ui::slider("amount", &format!("{} user{}", rules.amount, if rules.amount == 1 { "" } else { "s" }), rules.amount as f64, 0.0, 15.0)]));
        let ops = ["More than", "Less than", "Equal to"];
        let pick = |op: &str| match op {
            "less" => ops[1],
            "equal" => ops[2],
            _ => ops[0],
        };
        rows.push(ui::row([ui::segmented("op", &ops, pick(&rules.op))]));
        rows.push(ui::row([ui::caption("Spaces left")]));
        rows.push(ui::row([ui::slider("spaces", &format!("{} space{}", rules.spaces, if rules.spaces == 1 { "" } else { "s" }), rules.spaces as f64, 0.0, 15.0)]));
        rows.push(ui::row([ui::segmented("spaces_op", &ops, pick(&rules.spaces_op))]));
        rows.push(ui::row([ui::caption("Voice limit")]));
        rows.push(ui::row([ui::slider("limit", &format!("limit of {}", rules.limit), rules.limit as f64, 1.0, 15.0)]));
        rows.push(ui::row([ui::segmented("limit_op", &ops, pick(&rules.limit_op))]));
        rows.push(ui::row([ui::caption("Join settings")]));
        for (key, label) in [
            ("auto_camera", "Auto camera"),
            ("auto_stream", "Auto stream"),
            ("self_mute", "Auto mute"),
            ("self_deafen", "Auto deafen"),
            ("leave_empty", "Leave when empty"),
            ("auto_navigate", "Auto navigate"),
            ("prioritize_friends", "Prioritize friends"),
            ("avoid_stages", "Avoid stage"),
            ("avoid_afk", "Avoid AFK"),
        ] {
            rows.push(ui::row([ui::toggle(&format!("t:{key}"), label, self.host.boolean(key))]));
        }
        ui::set_slot("dialog", ui::tree(rows));
    }

    fn dialog_input(&mut self, id: &str, value: &str) {
        if let Some(key) = id.strip_prefix("t:") {
            self.host.set(key, value == "true");
        } else if let Some(server) = id.strip_prefix("srv:") {
            let mut list: Vec<String> = self.rules().servers.iter().map(|s| format!("discord:{}", bare(s))).collect();
            let full = format!("discord:{server}");
            if value == "true" {
                if !list.contains(&full) {
                    list.push(full);
                }
            } else {
                list.retain(|s| *s != full);
            }
            self.host.set("servers", list);
        } else if id == "mode" {
            let mode = match value {
                "Only these" => "only",
                "All but these" => "except",
                _ => "all",
            };
            self.host.set("servers_mode", mode);
        } else if let Some(key) = match id {
            "op" => Some("user_amount_operation"),
            "spaces_op" => Some("spaces_left_operation"),
            "limit_op" => Some("vc_limit_operation"),
            _ => None,
        } {
            let op = match value {
                "Less than" => "less",
                "Equal to" => "equal",
                _ => "more",
            };
            self.host.set(key, op);
        } else if let Some(key) = match id {
            "amount" => Some("user_amount"),
            "spaces" => Some("spaces_left"),
            "limit" => Some("vc_limit"),
            _ => None,
        } {
            self.host.set(key, value.parse::<f64>().unwrap_or(0.0).round());
        }
        self.dialog();
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if let Some(server) = tag.strip_prefix("afk:") {
            return self.afk_known(server, &answer);
        }
        if let Some(room) = tag.strip_prefix("join:") {
            return self.joined(room, &answer);
        }
        if tag == "camera" || tag == "golive" {
            return self.followed(tag, &answer);
        }
        match (tag, answer) {
            ("friends", HostReturn::Ok(Value::Array(list))) => {
                self.friends = list.iter().filter_map(|f| f["id"].as_str()).map(|id| yapfast_pdk::discord::person_id(id).to_owned()).collect();
            }
            ("servers", HostReturn::Ok(Value::Array(list))) => {
                self.servers = list.iter().filter_map(|s| Some((bare(s["id"].as_str()?).to_owned(), s["name"].as_str()?.to_owned()))).collect();
                self.servers.sort_by_key(|(_, n)| n.to_lowercase());
            }
            _ => {}
        }
    }
}

impl Plugin for RandomVoice {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.panel();
        for (method, tag) in [(method::PEOPLE_FRIENDS, "friends"), (method::SERVERS_LIST, "servers")] {
            if let Some(answer) = self.host.ask(method, json!({}), tag) {
                self.reply(tag, answer);
            }
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() == "voice_state" {
            let payload = event.payload().clone();
            self.voice_state(&payload);
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "after" {
            self.follow_up();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Keybind { action } if action == "random" => self.join_random(),
            Input::Widget { slot, id, value, .. } => match (slot.as_str(), id.as_str()) {
                (SLOT, "random") => self.join_random(),
                (SLOT, "filters") => self.dialog(),
                ("toast", "again") => {
                    ui::clear_slot("toast");
                    self.join_random();
                }
                ("dialog", _) => self.dialog_input(&id, &value),
                _ => {}
            },
            _ => {}
        }
    }
}

yapfast_plugin!(RandomVoice);

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        Rules {
            mode: "all".into(),
            servers: vec![],
            op: "more".into(),
            amount: 3,
            friends_first: false,
            avoid_afk: false,
            video: false,
            stream: false,
            mute: false,
            deafen: false,
            include: false,
            avoid: false,
            spaces_op: "more".into(),
            spaces: 3,
            limit_op: "more".into(),
            limit: 5,
            avoid_stages: false,
        }
    }

    fn room(id: &str, people: usize) -> Value {
        json!({ "id": id, "name": "Lounge", "voice": (0..people).map(|i| json!({ "id": (100 + i).to_string(), "name": "x", "own": false, "muted": i == 0, "deafened": false, "streaming": false, "video": i == 1 })).collect::<Vec<_>>() })
    }

    #[test]
    fn the_operations_read_as_the_original_labels_them() {
        assert!(compares("more", 4, 3));
        assert!(!compares("more", 3, 3));
        assert!(compares("less", 2, 3));
        assert!(compares("equal", 3, 3));
    }

    #[test]
    fn channels_are_filtered_by_count_scope_and_states() {
        let rooms = vec![room("discord:1:10", 4), room("discord:1:11", 2), room("discord:2:12", 5), room("discord:@me:13", 6), room("discord:1:14", 0), room("discord:1:15", 1)];
        let all = candidates(&rooms, &rules(), None);
        assert_eq!(all.iter().map(|c| c.channel.as_str()).collect::<Vec<_>>(), ["10", "12"], "more than 3, no DM call, no empty channel");
        assert_eq!(candidates(&rooms, &rules(), Some("discord:1:10")).len(), 1, "not the call you are in");
        let only = Rules { mode: "only".into(), servers: vec!["discord:2".into()], ..rules() };
        assert_eq!(candidates(&rooms, &only, None).len(), 1);
        let except = Rules { mode: "except".into(), servers: vec!["discord:2".into()], ..rules() };
        assert_eq!(candidates(&rooms, &except, None)[0].channel, "10");
        let camera = Rules { video: true, include: true, op: "less".into(), amount: 9, ..rules() };
        assert_eq!(candidates(&rooms, &camera, None).len(), 3, "someone with their camera on is in 10, 11 and 12, not alone in 15");
        let avoid = Rules { video: true, avoid: true, op: "less".into(), amount: 9, ..rules() };
        assert_eq!(candidates(&rooms, &avoid, None).iter().map(|c| c.channel.as_str()).collect::<Vec<_>>(), ["15"], "only the channel nobody has a camera on in");
    }

    #[test]
    fn limits_and_stages_are_told_apart() {
        let mut full = room("discord:1:10", 4);
        full["user_limit"] = json!(5);
        let mut stage = room("discord:1:11", 6);
        stage["kind"] = json!("stage");
        let rooms = vec![full, stage, room("discord:1:12", 6)];
        assert_eq!(candidates(&rooms, &rules(), None).len(), 2, "one space left in 10 fails Spaces left > 3, and its limit of 5 fails > 5");
        let roomy = Rules { spaces: 0, limit: 4, ..rules() };
        assert_eq!(candidates(&rooms, &roomy, None).len(), 3);
        let no_stages = Rules { spaces: 0, limit: 4, avoid_stages: true, ..rules() };
        assert_eq!(candidates(&rooms, &no_stages, None).iter().map(|c| c.channel.as_str()).collect::<Vec<_>>(), ["10", "12"]);
        let exact = Rules { spaces: 0, limit_op: "equal".into(), limit: 5, ..rules() };
        assert_eq!(candidates(&rooms, &exact, None).len(), 1, "a channel with no limit counts as 99");
    }

    #[test]
    fn friends_come_first_when_there_are_any() {
        let found = candidates(&[room("discord:1:10", 4), room("discord:1:11", 5)], &rules(), None);
        let on = Rules { friends_first: true, ..rules() };
        assert_eq!(pool(&found, &on, &["102".to_owned()]).len(), 2, "both have a friend of id 102");
        let mut one = found.clone();
        one[0].people[0].id = "999".into();
        one[0].people.truncate(4);
        let friends = vec!["999".to_owned()];
        assert_eq!(pool(&one, &on, &friends).len(), 1);
        assert_eq!(pool(&one, &on, &["nobody".to_owned()]).len(), 2, "no friend anywhere: every channel");
        assert_eq!(pool(&one, &rules(), &friends).len(), 2);
    }

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
        assert_eq!(manifest["keybinds"][0]["action"], "random");
    }
}
