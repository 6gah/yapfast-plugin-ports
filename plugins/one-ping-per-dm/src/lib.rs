//! One Ping Per DM: only the first unread message of a DM conversation makes a sound and a pop-up.
//!
//! Follows Vencord's OnePingPerDM (GPL-3.0-or-later, ProffDea) and Equicord's version of it (people who always ping).
//! The original patches Discord's notification store and asks its read state whether a message is the oldest unread
//! one. Yapfast asks plugins before a message notification shows (`notification_pre_show`): a notification kept
//! back makes neither its pop-up nor its message sound (the sound is played only for a notification that is shown),
//! so this plugin keeps its own record of the conversations it let ping, and forgets one when it is opened.

use std::collections::BTreeMap;

use kit::{Host, form, people, ui};
use yapfast_pdk::discord::{message_id, person_id, snowflake_ms};
use yapfast_pdk::hook::NotificationPending;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The most conversations remembered; the oldest ping goes first.
const KEPT: usize = 300;

struct OnePing {
    host: Host,
    /// People whose messages always ping.
    always: people::Picker,
    /// The conversations that pinged and haven't been opened since, with the time (ms) of the message that did.
    pinged: BTreeMap<String, u64>,
    /// The conversation on screen.
    open: String,
    /// Whether the window has focus; a conversation on screen is only being read while it does.
    focused: bool,
}

impl Default for OnePing {
    fn default() -> Self {
        OnePing {
            host: Host::default(),
            always: people::Picker::named("always").fixed(true).labels(people::Labels {
                list: "Always ping for".into(),
                empty_only: "Nobody yet. Add someone here or from their menu's Always ping for this person.".into(),
                ..people::Labels::default()
            }),
            pinged: BTreeMap::new(),
            open: String::new(),
            focused: true,
        }
    }
}

/// The page's sections of the manifest's rows.
const SECTIONS: &[(&str, &[&str])] = &[
    ("Which DMs", &["channel_to_affect"]),
    ("Still ping for", &["allow_mentions", "allow_everyone"]),
    ("Starting over", &["forget_after"]),
];

/// What the settings say about a message.
struct Rules {
    which: String,
    mentions: bool,
    everyone: bool,
    /// Milliseconds after which a conversation pings again; 0 = only when opened.
    forget_ms: u64,
}

/// A group DM's notification is titled "Ann in <group>", a one-to-one DM's is only the author.
fn is_group(n: &NotificationPending) -> bool {
    n.title != n.author_name
}

/// A group DM message that mentions you by @everyone or @here, as its text says it.
fn says_everyone(body: &str) -> bool {
    body.contains("@everyone") || body.contains("@here")
}

/// Whether the message pings whatever came before it: a mention or @everyone the settings let through.
fn pings_anyway(rules: &Rules, n: &NotificationPending) -> bool {
    if !n.mention {
        return false;
    }
    if is_group(n) && says_everyone(&n.body) {
        return rules.everyone;
    }
    rules.mentions
}

/// Whether the plugin looks at this notification: a DM of the kind chosen.
fn affected(rules: &Rules, n: &NotificationPending) -> bool {
    if !n.direct {
        return false;
    }
    match rules.which.as_str() {
        "user_dm" => !is_group(n),
        "group_dm" => is_group(n),
        _ => true,
    }
}

impl OnePing {
    fn picker(&mut self) -> &mut people::Picker {
        &mut self.always
    }

    fn rules(&self) -> Rules {
        Rules {
            which: self.host.string("channel_to_affect"),
            mentions: self.host.boolean("allow_mentions"),
            everyone: self.host.boolean("allow_everyone"),
            forget_ms: self.host.integer("forget_after").max(0) as u64 * 60_000,
        }
    }

    fn page(&mut self) {
        let mut rows = form::sections(SECTIONS);
        let picker = self.picker();
        rows.extend(picker.rows("People whose messages always ping, even in a conversation that has pinged already."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn keep(&mut self) {
        while self.pinged.len() > KEPT {
            let Some(oldest) = self.pinged.iter().min_by_key(|(_, at)| **at).map(|(room, _)| room.clone()) else { break };
            self.pinged.remove(&oldest);
        }
        self.host.put("pinged", &self.pinged);
    }

    /// A message notification that would show: the first of a conversation pings, the rest stay quiet.
    fn notification(&mut self, n: &NotificationPending) -> HookOutcome {
        let rules = self.rules();
        if !affected(&rules, n) || !n.show {
            return HookOutcome::unchanged();
        }
        // A conversation you have open is read as its messages come, but only while the window has focus: a DM left
        // open in a background window is not being read, so it falls through to the normal path.
        if n.room == self.open && self.focused {
            if self.pinged.remove(&n.room).is_some() {
                self.keep();
            }
            return HookOutcome::unchanged();
        }
        let at = message_id(&n.message).and_then(snowflake_ms).unwrap_or(0);
        let last = self.pinged.get(&n.room).copied().filter(|last| !(rules.forget_ms > 0 && at.saturating_sub(*last) > rules.forget_ms));
        let exempt = self.always.listed(person_id(&n.author)) || pings_anyway(&rules, n);
        if let Some(_) = last.filter(|_| !exempt) {
            return kit::hooks::notification(n).keep_back();
        }
        // The first unread message, or one that pings anyway in a conversation that hasn't pinged: it pings and the room is marked.
        if last.is_none() {
            self.pinged.insert(n.room.clone(), at);
            self.keep();
        }
        HookOutcome::unchanged()
    }
}

impl Plugin for OnePing {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.pinged = self.host.get("pinged").unwrap_or_default();
        self.always.load(&self.host);
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = answers.touched();
        for (tag, answer) in &answers.replies {
            if self.picker().answered(tag, answer) {
                redraw = true;
            }
        }
        if redraw {
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            let room = event.room().unwrap_or_default().to_owned();
            if self.pinged.remove(&room).is_some() {
                self.keep();
            }
            self.open = room;
        }
        if event.kind().to_string() == "app_focus" {
            self.focused = event.payload()["focused"].as_bool().unwrap_or(true);
            // Coming back to the window reads the conversation on screen.
            if self.focused && self.pinged.remove(&self.open).is_some() {
                self.keep();
            }
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        match hook.notification().filter(|_| hook.hook == HookKind::NotificationPreShow) {
            Some(n) => Ok(self.notification(n)),
            None => Ok(HookOutcome::unchanged()),
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "always" => {
                let id = person_id(&target).to_owned();
                let mut host = std::mem::take(&mut self.host);
                let removed = self.picker().remove(&mut host, &id);
                if removed {
                    ui::toast("Their messages ping like anyone's again");
                } else {
                    self.picker().add_from_menu(&mut host, &id, "");
                    ui::toast("Their messages always ping");
                }
                self.host = host;
                self.page();
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                let mut host = std::mem::take(&mut self.host);
                let picker = self.picker();
                if id == "#opened" {
                    picker.refresh(&mut host);
                    self.host = host;
                    self.page();
                    return;
                }
                let changed = picker.input(&mut host, &id, &value) || picker.take_redraw();
                self.host = host;
                if changed {
                    self.page();
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(OnePing);

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(which: &str) -> Rules {
        Rules { which: which.into(), mentions: false, everyone: false, forget_ms: 0 }
    }

    fn pending(title: &str, direct: bool, mention: bool, body: &str) -> NotificationPending {
        NotificationPending {
            room: "discord:@me:5".into(),
            message: "d:6".into(),
            author: "7".into(),
            author_name: "Ann".into(),
            title: title.into(),
            body: body.into(),
            mention,
            direct,
            dnd: false,
            show: true,
            ..NotificationPending::default()
        }
    }

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn kinds_of_dm_are_told_apart_by_the_title() {
        let user = pending("Ann", true, false, "hi");
        let group = pending("Ann in Friends", true, false, "hi");
        let server = pending("Ann in #general (S)", false, false, "hi");
        assert!(affected(&rules("both_dms"), &user) && affected(&rules("both_dms"), &group));
        assert!(affected(&rules("user_dm"), &user) && !affected(&rules("user_dm"), &group));
        assert!(!affected(&rules("group_dm"), &user) && affected(&rules("group_dm"), &group));
        assert!(!affected(&rules("both_dms"), &server));
    }

    #[test]
    fn mentions_and_everyone_follow_their_settings() {
        let mut r = rules("both_dms");
        let mention = pending("Ann", true, true, "hey you");
        let everyone = pending("Ann in Friends", true, true, "@everyone look");
        let plain = pending("Ann", true, false, "hey");
        assert!(!pings_anyway(&r, &mention) && !pings_anyway(&r, &everyone));
        r.mentions = true;
        assert!(pings_anyway(&r, &mention) && !pings_anyway(&r, &everyone) && !pings_anyway(&r, &plain));
        r.mentions = false;
        r.everyone = true;
        assert!(!pings_anyway(&r, &mention) && pings_anyway(&r, &everyone));
    }
}
