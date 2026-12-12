//! Notification Title: a desktop notification's title says who wrote, who they replied to and where.
//!
//! Follows Equicord's NotificationTitle (GPL-3.0-or-later, Kyuuhachi), which rewrites Discord's notification title to
//! `Name` (or `Name replied to Other`) with `(#channel, Server)` under it. Yapfast asks plugins before a message
//! notification shows (`notification_pre_show`) and gives the title it would use, `Name in #channel (Server)`, which
//! this plugin takes apart and puts together again; a reply's other author is `reply_author_name` in the same subject.

use kit::scope::{self, Labels as ScopeLabels};
use kit::{Host, form, ui};
use yapfast_pdk::hook::NotificationPending;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const SECTIONS: &[(&str, &[&str])] = &[("Title", &["layout", "show_place", "show_server", "show_reply"])];

/// What the settings say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub two_lines: bool,
    pub place: bool,
    pub server: bool,
}

/// Where a notification was sent, as the title Yapfast made names it: the channel (or group) and the server.
fn place_of(title: &str, name: &str) -> Option<(String, Option<String>)> {
    let rest = title.strip_prefix(name)?.strip_prefix(" in ")?.trim();
    if rest.is_empty() {
        return None;
    }
    // A channel's name has no spaces, so the first " (" after `#name` opens the server (whose own name may hold brackets);
    // a group's name may, and a group has no server, so only the last bracket pair can be one.
    let split = |inner: &str| if rest.starts_with('#') { inner.find(" (") } else { inner.rfind(" (") };
    if let Some(open) = rest.strip_suffix(')').and_then(split) {
        let channel = rest[..open].trim();
        let server = rest[open + 2..rest.len() - 1].trim();
        if !channel.is_empty() && !server.is_empty() {
            return Some((channel.to_owned(), Some(server.to_owned())));
        }
    }
    Some((rest.to_owned(), None))
}

/// The new title, or `None` when the title Yapfast made isn't one this knows how to take apart.
/// `replied_to` is the name of the author a reply answers.
pub fn retitle(rules: &Rules, title: &str, name: &str, replied_to: Option<&str>) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    let head = match replied_to {
        Some(other) => format!("{name} replied to {other}"),
        None => name.to_owned(),
    };
    if title == name {
        // A direct message: no place.
        return (head != title).then_some(head);
    }
    let (channel, server) = place_of(title, name)?;
    if !rules.place {
        return Some(head);
    }
    let place = match server.filter(|_| rules.server) {
        Some(server) => format!("{channel}, {server}"),
        None => channel,
    };
    Some(if rules.two_lines { format!("{head}\n({place})") } else { format!("{head} ({place})") })
}

struct NotificationTitle {
    host: Host,
    /// Where it works.
    scope: scope::Picker,
}

impl Default for NotificationTitle {
    fn default() -> Self {
        NotificationTitle {
            host: Host::default(),
            scope: scope::Picker::default().labels(ScopeLabels { mode: "Where titles are changed".into(), ..ScopeLabels::default() }),
        }
    }
}

impl NotificationTitle {
    fn rules(&self) -> Rules {
        Rules { two_lines: self.host.string("layout") != "one_line", place: self.host.boolean("show_place"), server: self.host.boolean("show_server") }
    }

    fn page(&self) {
        let mut rows = form::sections(SECTIONS);
        rows.extend(self.scope.rows("Notifications from other servers, channels and direct messages keep Yapfast's own title."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn notification(&mut self, n: &NotificationPending) -> HookOutcome {
        if !self.scope.scope.covers(&n.room) {
            return HookOutcome::unchanged();
        }
        // The notification's own subject names who the message replies to, in every conversation.
        let replied = Some(n.reply_author_name.as_str()).filter(|name| self.host.boolean("show_reply") && !name.is_empty());
        match retitle(&self.rules(), &n.title, &n.author_name, replied) {
            Some(title) => kit::hooks::notification(n).title(&title).answer(),
            None => HookOutcome::unchanged(),
        }
    }
}

impl Plugin for NotificationTitle {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not inside a 25 ms hook.
        self.host.read_all();
        self.scope.load(&self.host);
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = answers.touched();
        for (tag, answer) in &answers.replies {
            if self.scope.answered(tag, answer) {
                redraw = true;
            }
        }
        if redraw {
            self.page();
        }
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        match hook.notification().filter(|_| hook.hook == HookKind::NotificationPreShow) {
            Some(n) => Ok(self.notification(n)),
            None => Ok(HookOutcome::unchanged()),
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, value, .. } = input
            && slot == "settings.page"
        {
            if id == "#opened" {
                self.scope.refresh(&mut self.host);
                return self.page();
            }
            if self.scope.input(&mut self.host, &id, &value) | self.scope.take_redraw() {
                self.page();
            }
        }
    }
}

yapfast_plugin!(NotificationTitle);

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Rules = Rules { two_lines: true, place: true, server: true };

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn takes_the_place_apart() {
        assert_eq!(place_of("Ann in #general (Friends)", "Ann"), Some(("#general".into(), Some("Friends".into()))));
        assert_eq!(place_of("Ann in Study group", "Ann"), Some(("Study group".into(), None)));
        assert_eq!(place_of("Ann in #general (Foo (EU))", "Ann"), Some(("#general".into(), Some("Foo (EU)".into()))));
        assert_eq!(place_of("Ann in Book club (2024) (Friends)", "Ann"), Some(("Book club (2024)".into(), Some("Friends".into()))));
        assert_eq!(place_of("Someone else", "Ann"), None);
    }

    #[test]
    fn puts_the_title_together() {
        assert_eq!(retitle(&ALL, "Ann in #general (Friends)", "Ann", None).as_deref(), Some("Ann\n(#general, Friends)"));
        let one = Rules { two_lines: false, ..ALL };
        assert_eq!(retitle(&one, "Ann in #general (Friends)", "Ann", None).as_deref(), Some("Ann (#general, Friends)"));
        let no_server = Rules { server: false, ..ALL };
        assert_eq!(retitle(&no_server, "Ann in #general (Friends)", "Ann", None).as_deref(), Some("Ann\n(#general)"));
        let no_place = Rules { place: false, ..ALL };
        assert_eq!(retitle(&no_place, "Ann in #general (Friends)", "Ann", None).as_deref(), Some("Ann"));
        assert_eq!(retitle(&ALL, "Ann in #general (Friends)", "Ann", Some("Bob")).as_deref(), Some("Ann replied to Bob\n(#general, Friends)"));
        assert_eq!(retitle(&ALL, "Ann", "Ann", None), None, "a DM with nothing to add stays as it is");
        assert_eq!(retitle(&ALL, "Ann", "Ann", Some("Bob")).as_deref(), Some("Ann replied to Bob"));
        assert_eq!(retitle(&ALL, "Weird title", "Ann", None), None);
    }
}
