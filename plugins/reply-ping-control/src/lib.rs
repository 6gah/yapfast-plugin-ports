//! Reply Ping Control: which of your replies ping the person you reply to.
//!
//! Re-implemented from the behaviour of Vencord's NoReplyMention (user and role
//! lists, "only ping these" / "never ping these") and Equicord's
//! ReplyPingControl (a whitelist and a blacklist of people), both GPL-3.0; no
//! code of them is used. Yapfast already has the global switch (Settings >
//! Messages > Mention people you reply to, and the reply bar's @), so this adds
//! only the lists. Yapfast asks the plugin before a reply goes out
//! (`message_pre_send`); the draft says whether it pings (`reply_ping`) and the
//! plugin answers with it turned on or off. A reply that arrives is looked at in
//! `notification_pre_show`: from someone on the "quiet" list, to you, it does not
//! pop up or sound. When a reply starts (`reply_start`) the reply bar's @ is set the same way
//! (`composer.reply_ping`), as Vencord's NoReplyMention does.

use kit::scope::{self, Picker as Places};
use kit::{Host, hooks, people, roles, ui};
use yapfast_pdk::actions;
use yapfast_pdk::discord::person_id;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::hook::NotificationPending;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const PAGE: &[(&str, &[&str])] = &[("Replies", &["others", "bots", "skip_own", "notify"])];

/// What a rule says about a reply's ping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Keep,
    Never,
    Always,
}

impl Choice {
    pub fn of(setting: &str) -> Choice {
        match setting {
            "never" => Choice::Never,
            "always" => Choice::Always,
            _ => Choice::Keep,
        }
    }

    fn ping(self) -> Option<bool> {
        match self {
            Choice::Keep => None,
            Choice::Never => Some(false),
            Choice::Always => Some(true),
        }
    }
}

/// What is known about the person replied to.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facts {
    pub own: bool,
    pub bot: bool,
    pub never_person: bool,
    pub always_person: bool,
    pub never_role: bool,
    pub always_role: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub others: Choice,
    pub bots: Choice,
    pub skip_own: bool,
}

/// Whether the reply should ping: `None` leaves the reply bar's choice.
/// Never beats always (a person's own entry beats their roles), then the
/// bot choice, then the choice for everyone else.
pub fn decide(facts: &Facts, rules: &Rules) -> Option<bool> {
    if facts.own && rules.skip_own {
        return None;
    }
    if facts.never_person {
        return Some(false);
    }
    if facts.always_person {
        return Some(true);
    }
    if facts.never_role {
        return Some(false);
    }
    if facts.always_role {
        return Some(true);
    }
    if facts.bot && rules.bots != Choice::Keep {
        return rules.bots.ping();
    }
    rules.others.ping()
}

struct ReplyPingControl {
    host: Host,
    never: people::Picker,
    always: people::Picker,
    quiet: people::Picker,
    never_roles: roles::Picker,
    always_roles: roles::Picker,
    places: Places,
    /// The account's own person id, for replies to you.
    me: Option<String>,
}

impl Default for ReplyPingControl {
    fn default() -> Self {
        let people_labels = |list: &str, empty: &str| people::Labels {
            list: list.into(),
            empty_only: empty.into(),
            ..people::Labels::default()
        };
        let role_labels = |list: &str, empty: &str| roles::Labels {
            list: list.into(),
            empty_only: empty.into(),
            ..roles::Labels::default()
        };
        ReplyPingControl {
            host: Host::default(),
            never: people::Picker::named("never").fixed(true).labels(people_labels("Never ping these people", "Nobody yet.")),
            always: people::Picker::named("always").fixed(true).labels(people_labels("Always ping these people", "Nobody yet.")),
            quiet: people::Picker::named("quiet_from").fixed(true).labels(people_labels("Don't notify me of their replies", "Nobody yet.")),
            never_roles: roles::Picker::named("never_roles").fixed(true).labels(role_labels("Never ping people with these roles", "No role yet.")),
            always_roles: roles::Picker::named("always_roles").fixed(true).labels(role_labels("Always ping people with these roles", "No role yet.")),
            places: Places::default().labels(scope::Labels {
                mode: "Where it works".into(),
                except: scope::EXCEPT.into(),
                only: scope::ONLY.into(),
                servers: "Servers".into(),
                channels: "Channels, DMs and people".into(),
                empty_except: "None yet, so the lists work everywhere.".into(),
                empty_only: "None yet, so the lists work nowhere.".into(),
            }),
            me: None,
        }
    }
}

impl ReplyPingControl {
    fn rules(&self) -> Rules {
        Rules {
            others: Choice::of(&self.host.string("others")),
            bots: Choice::of(&self.host.string("bots")),
            skip_own: self.host.boolean("skip_own"),
        }
    }

    /// The message a draft replies to, from the timeline Yapfast holds (it
    /// answers at once there; a message it has to fetch is left alone).
    fn replied_to(&mut self, room: &str, message: &str) -> Option<MessageView> {
        match self.host.ask(method::MESSAGES_GET, json!({ "room": room, "message": message }), "replied")? {
            HostReturn::Ok(value) => yapfast_pdk::json::from_value(value).ok(),
            _ => None,
        }
    }

    /// The role ids the person has in the server, when a role list needs them.
    fn roles_of(&mut self, room: &str, person: &str) -> Vec<String> {
        let wanted = !self.never_roles.roles.roles.is_empty() || !self.always_roles.roles.roles.is_empty();
        let Some((server, _)) = kit::text::room_parts(room).filter(|(server, _)| wanted && *server != "@me") else {
            return Vec::new();
        };
        match self.host.ask(method::PEOPLE_MEMBER, json!({ "server": server, "person": person }), "member") {
            Some(HostReturn::Ok(member)) => member["roles"]
                .as_array()
                .map(|roles| roles.iter().filter_map(|role| role.as_str().map(str::to_owned)).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The account's own person id (`account.me`, answered at once).
    fn me(&mut self) -> Option<String> {
        if self.me.is_none()
            && let Some(HostReturn::Ok(me)) = self.host.ask(method::ACCOUNT_ME, json!({}), "me")
        {
            self.me = me["id"].as_str().map(str::to_owned);
        }
        self.me.clone()
    }

    /// Whether a notification is a reply to the account from a person on the quiet list: the notification itself
    /// says who its message replies to.
    fn quiet_reply(&mut self, n: &NotificationPending) -> bool {
        if !n.show || n.reply_author.is_empty() || !self.quiet.listed(person_id(&n.author)) || !self.places.scope.covers(&n.room) {
            return false;
        }
        self.me().is_some_and(|me| person_id(&n.reply_author) == me)
    }

    /// What the lists say about replying to `author` in `room`: the ping to set, if any.
    fn decision(&mut self, room: &str, author: &str, own: bool, bot: bool) -> Option<bool> {
        let person = kit::text::discord_id(author).unwrap_or(author).to_owned();
        let roles = self.roles_of(room, &person);
        let server = kit::text::room_parts(room).map(|(server, _)| server.to_owned()).unwrap_or_default();
        let facts = Facts {
            own,
            bot,
            never_person: self.never.listed(&person),
            always_person: self.always.listed(&person),
            never_role: self.never_roles.covers_any(&server, &roles),
            always_role: self.always_roles.covers_any(&server, &roles),
        };
        decide(&facts, &self.rules())
    }

    /// A reply was started: the reply bar's @ starts as the lists say, as Vencord's NoReplyMention does.
    fn reply_start(&mut self, event: &Event) {
        let start = event.payload();
        let (Some(room), Some(message), Some(author)) = (start["room"].as_str(), start["message"].as_str(), start["author"].as_str()) else { return };
        if !self.places.scope.covers(room) {
            return;
        }
        let bot = self.rules().bots != Choice::Keep && self.replied_to(room, message).is_some_and(|original| original.author.bot);
        let Some(ping) = self.decision(room, author, start["own"].as_bool().unwrap_or(false), bot) else { return };
        if start["ping"].as_bool() == Some(ping) || !actions::reply_ping(room, ping).unwrap_or(false) {
            return;
        }
        if self.host.boolean("notify") {
            let name = start["author_name"].as_str().filter(|name| !name.is_empty()).unwrap_or("them");
            ui::toast_icon(&if ping { format!("Pinging {name}") } else { format!("Not pinging {name}") }, "at");
        }
    }

    fn page(&self) {
        let mut rows = vec![ui::row([ui::muted(
            "Yapfast's own switch (Settings > Messages > Mention people you reply to) and the reply bar's @ set the choice when nobody is listed. \
             A listed person's rule wins over the reply bar's @ for that reply, decided when you send. A person's entry wins over their roles, Never wins over Always.",
        )])];
        rows.extend(kit::form::sections(PAGE));
        rows.extend(self.never.rows("A reply to them goes out without the @."));
        rows.extend(self.always.rows("A reply to them goes out with the @."));
        rows.extend(self.never_roles.rows("Roles in the server the reply is sent in."));
        rows.extend(self.always_roles.rows("Roles in the server the reply is sent in."));
        rows.push(ui::row([ui::caption("Incoming replies")]));
        rows.extend(self.quiet.rows("Their replies to you show no pop-up and make no sound. The badge count stays Discord's."));
        rows.push(ui::row([ui::caption("Where")]));
        rows.extend(self.places.rows("The lists work everywhere except what you list, or only in what you list."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh_page(&mut self) {
        self.never.refresh(&mut self.host);
        self.always.refresh(&mut self.host);
        self.quiet.refresh(&mut self.host);
        self.never_roles.refresh(&mut self.host);
        self.always_roles.refresh(&mut self.host);
        self.places.refresh(&mut self.host);
        self.page();
    }
}

impl Plugin for ReplyPingControl {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A send has 25 ms: everything it reads is read now.
        self.host.read_all();
        self.never.load(&self.host);
        self.always.load(&self.host);
        self.quiet.load(&self.host);
        self.never_roles.load(&self.host);
        self.always_roles.load(&self.host);
        self.places.load(&self.host);
        self.refresh_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = answers.touched();
        for (tag, answer) in &answers.replies {
            redraw |= self.never.answered(tag, answer);
            redraw |= self.always.answered(tag, answer);
            redraw |= self.quiet.answered(tag, answer);
            redraw |= self.never_roles.answered(tag, answer);
            redraw |= self.always_roles.answered(tag, answer);
            redraw |= self.places.answered(tag, answer);
        }
        if redraw {
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, value, .. } = input else { return };
        if slot != "settings.page" {
            return;
        }
        if id == "#opened" {
            return self.refresh_page();
        }
        let host = &mut self.host;
        let changed = self.never.input(host, &id, &value)
            || self.always.input(host, &id, &value)
            || self.quiet.input(host, &id, &value)
            || self.never_roles.input(host, &id, &value)
            || self.always_roles.input(host, &id, &value)
            || self.places.input(host, &id, &value);
        if changed || self.never.take_redraw() || self.always.take_redraw() || self.quiet.take_redraw() || self.never_roles.take_redraw() || self.always_roles.take_redraw() || self.places.take_redraw() {
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().as_str() == "reply_start" {
            self.reply_start(&event);
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        if let Some(n) = hook.notification().filter(|_| hook.hook == HookKind::NotificationPreShow) {
            return Ok(if self.quiet_reply(n) { hooks::notification(n).keep_back() } else { HookOutcome::unchanged() });
        }
        let Some(draft) = hook.draft().filter(|draft| hook.hook == HookKind::MessagePreSend && draft.reply_to.is_some()) else {
            return Ok(HookOutcome::unchanged());
        };
        if !self.places.scope.covers(&draft.room) {
            return Ok(HookOutcome::unchanged());
        }
        let Some(message) = draft.reply_to.as_deref().and_then(|id| self.replied_to(&draft.room, id)) else {
            return Ok(HookOutcome::unchanged());
        };
        let Some(ping) = self.decision(&draft.room, &message.author.id, message.author.own, message.author.bot) else {
            return Ok(HookOutcome::unchanged());
        };
        let outcome = hooks::reply_ping(draft, ping);
        if self.host.boolean("notify") && !matches!(outcome, HookOutcome::Unchanged) {
            let name = message.author.display_name.clone().unwrap_or_else(|| message.author.name.clone());
            ui::toast_icon(&if ping { format!("Pinging {name}") } else { format!("Not pinging {name}") }, "at");
        }
        Ok(outcome)
    }
}

yapfast_plugin!(ReplyPingControl);

#[cfg(test)]
mod tests {
    use super::*;

    const KEEP: Rules = Rules { others: Choice::Keep, bots: Choice::Keep, skip_own: true };

    #[test]
    fn every_setting_is_on_the_page() {
        assert!(kit::form::missing(MANIFEST, PAGE).is_empty());
    }

    #[test]
    fn nothing_listed_changes_nothing() {
        assert_eq!(decide(&Facts::default(), &KEEP), None);
    }

    #[test]
    fn lists_and_defaults_in_order() {
        let never = Facts { never_person: true, always_role: true, ..Facts::default() };
        assert_eq!(decide(&never, &KEEP), Some(false));
        let always = Facts { always_person: true, never_role: true, ..Facts::default() };
        assert_eq!(decide(&always, &KEEP), Some(true), "a person's own entry beats their roles");
        let rules = Rules { others: Choice::Never, bots: Choice::Always, skip_own: true };
        assert_eq!(decide(&Facts::default(), &rules), Some(false));
        assert_eq!(decide(&Facts { bot: true, ..Facts::default() }, &rules), Some(true));
        assert_eq!(decide(&Facts { bot: true, always_person: true, ..Facts::default() }, &Rules { bots: Choice::Never, ..rules }), Some(true));
    }

    #[test]
    fn own_messages() {
        let own = Facts { own: true, never_person: true, ..Facts::default() };
        assert_eq!(decide(&own, &KEEP), None);
        assert_eq!(decide(&own, &Rules { skip_own: false, ..KEEP }), Some(false));
    }
}
