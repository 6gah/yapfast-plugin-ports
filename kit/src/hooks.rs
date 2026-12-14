//! The hooks host-apis-b added or widened: `notification_pre_show` (with
//! `notifications.intercept`), `activity_pre_publish` (with `presence.write`)
//! and `message_pre_send`'s `reply_ping`.
//!
//! ```ignore
//! if let Some(n) = hook.notification() {
//!     return Ok(kit::hooks::notification(n).title(&format!("{} (muted)", n.title)).keep_back());
//! }
//! if let Some(list) = hook.activities() {
//!     return Ok(kit::hooks::activities(list, |a| kit::hooks::activity_name(a) != "Spotify"));
//! }
//! if let Some(draft) = hook.draft() { return Ok(kit::hooks::reply_ping(draft, false)); }
//! ```

use yapfast_pdk::hook::{Draft, HookOutcome, NotificationPending};
use yapfast_pdk::json::Value;

/// A notification about to show, changed step by step; it becomes the hook's
/// answer through [`Notify::answer`] or the endings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notify(NotificationPending);

/// Starts from the notification the hook was given.
pub fn notification(pending: &NotificationPending) -> Notify {
    Notify(pending.clone())
}

impl Notify {
    pub fn title(mut self, title: &str) -> Self {
        self.0.title = title.to_owned();
        self
    }

    pub fn body(mut self, body: &str) -> Self {
        self.0.body = body.to_owned();
        self
    }

    /// Shown without its sound (`quiet`).
    pub fn quiet(mut self, quiet: bool) -> Self {
        self.0.quiet = quiet;
        self
    }

    /// How loud its sound plays, in percent of what the settings say
    /// (0 to 100, host-r19; 100 or more is as loud as they say).
    pub fn volume(mut self, percent: u8) -> Self {
        self.0.volume = Some(percent.min(100));
        self
    }

    /// Whether the author's picture shows on it (host-r20; an older host
    /// keeps the picture).
    pub fn avatar(mut self, avatar: bool) -> Self {
        self.0.avatar = avatar;
        self
    }

    /// Shown, as `changed` with `show: true`: through Do Not Disturb too.
    pub fn show(mut self) -> HookOutcome {
        self.0.show = true;
        HookOutcome::notification(self.0)
    }

    /// Kept from showing, with the changes kept for the next plugin in the chain.
    pub fn keep_back(mut self) -> HookOutcome {
        self.0.show = false;
        HookOutcome::notification(self.0)
    }

    /// The new words with `show` left exactly as received: what Yapfast chose
    /// (it sends `show: !dnd`), or what an earlier plugin in the chain made it,
    /// so a "show it through Do Not Disturb" from another plugin is not undone.
    pub fn answer(self) -> HookOutcome {
        HookOutcome::notification(self.0)
    }
}

/// An activity's Discord `type`: 0 playing, 1 streaming, 2 listening, 3
/// watching, 4 the custom status, 5 competing.
pub fn activity_type(activity: &Value) -> u64 {
    activity["type"].as_u64().unwrap_or(0)
}

/// An activity's `name` (a game's, `Spotify`, ...).
pub fn activity_name(activity: &Value) -> &str {
    activity["name"].as_str().unwrap_or_default()
}

/// Whether it is the custom status, which stays whatever the answer says.
pub fn is_custom_status(activity: &Value) -> bool {
    activity_type(activity) == 4
}

/// The most activities Yapfast publishes.
pub const ACTIVITIES: usize = 10;

/// `activity_pre_publish`'s answer: the activities `keep` keeps, in their
/// order; `unchanged` when it kept them all.
pub fn activities(given: &[Value], mut keep: impl FnMut(&Value) -> bool) -> HookOutcome {
    let kept: Vec<Value> = given.iter().filter(|activity| keep(activity)).cloned().collect();
    if kept.len() == given.len() {
        HookOutcome::Unchanged
    } else {
        HookOutcome::activities(kept)
    }
}

/// `activity_pre_publish`'s answer with each activity rewritten by `change`
/// (`None` leaves it out), the first ten kept; the custom status is passed
/// through untouched.
pub fn rewrite_activities(given: &[Value], mut change: impl FnMut(&Value) -> Option<Value>) -> HookOutcome {
    let changed: Vec<Value> = given
        .iter()
        .filter_map(|activity| if is_custom_status(activity) { Some(activity.clone()) } else { change(activity) })
        .take(ACTIVITIES)
        .collect();
    if changed == given {
        HookOutcome::Unchanged
    } else {
        HookOutcome::activities(changed)
    }
}

/// Whether a reply's draft pings the person it replies to; `None` for a
/// draft that isn't a reply (or a parent from before host-apis-b).
pub fn pings(draft: &Draft) -> Option<bool> {
    draft.reply_to.as_ref().and(draft.reply_ping)
}

/// `message_pre_send`'s answer setting a reply's ping (the reply bar's
/// switch); `unchanged` when it is already so or the draft isn't a reply.
pub fn reply_ping(draft: &Draft, ping: bool) -> HookOutcome {
    if draft.reply_to.is_none() || draft.reply_ping == Some(ping) {
        return HookOutcome::Unchanged;
    }
    HookOutcome::changed_draft(Draft { reply_ping: Some(ping), ..draft.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::hook::HookSubject;
    use yapfast_pdk::json::json;

    fn pending(dnd: bool) -> NotificationPending {
        NotificationPending {
            room: "d:1/2".into(),
            title: "Ann in #general".into(),
            body: "hi".into(),
            dnd,
            show: !dnd,
            ..NotificationPending::default()
        }
    }

    #[test]
    fn notifications_change_and_keep_back() {
        let HookOutcome::Changed(HookSubject::Notification(shown)) = notification(&pending(true)).title("Ann").show() else { panic!() };
        assert!(shown.show && shown.title == "Ann" && !shown.quiet);
        let HookOutcome::Changed(HookSubject::Notification(hushed)) = notification(&pending(true)).quiet(true).show() else { panic!() };
        assert!(hushed.quiet);
        let HookOutcome::Changed(HookSubject::Notification(held)) = notification(&pending(false)).keep_back() else { panic!() };
        assert!(!held.show);
        let HookOutcome::Changed(HookSubject::Notification(as_yapfast)) = notification(&pending(true)).body("…").answer() else { panic!() };
        assert!(!as_yapfast.show && as_yapfast.body == "…");
        let HookOutcome::Changed(HookSubject::Notification(shown_through)) =
            notification(&NotificationPending { show: true, ..pending(true) }).title("Ann").answer()
        else { panic!() };
        assert!(shown_through.dnd && shown_through.show, "an earlier plugin's show-through is kept");
        let HookOutcome::Changed(HookSubject::Notification(normal)) = notification(&pending(false)).title("Ann").answer() else { panic!() };
        assert!(normal.show);
    }

    #[test]
    fn a_sound_can_play_softer() {
        let HookOutcome::Changed(HookSubject::Notification(soft)) = notification(&pending(false)).volume(30).answer() else { panic!() };
        assert_eq!(soft.volume, Some(30));
        let HookOutcome::Changed(HookSubject::Notification(capped)) = notification(&pending(false)).volume(250).answer() else { panic!() };
        assert_eq!(capped.volume, Some(100));
    }

    #[test]
    fn activities_filter_and_rewrite() {
        let given = vec![
            json!({ "type": 0, "name": "Minecraft" }),
            json!({ "type": 2, "name": "Spotify", "details": "Song" }),
            json!({ "type": 4, "name": "Custom Status", "state": "hi" }),
        ];
        assert_eq!(activities(&given, |_| true), HookOutcome::Unchanged);
        let HookOutcome::Changed(HookSubject::Activity(Value::Array(kept))) = activities(&given, |a| activity_name(a) != "Minecraft") else { panic!() };
        assert_eq!(kept.len(), 2);
        let HookOutcome::Changed(HookSubject::Activity(Value::Array(rewritten))) =
            rewrite_activities(&given, |a| (activity_type(a) != 0).then(|| { let mut a = a.clone(); a["name"] = json!("Music"); a }))
        else { panic!() };
        assert_eq!(rewritten.len(), 2);
        assert_eq!(rewritten[0]["name"], "Music");
        assert_eq!(rewritten[1]["state"], "hi", "the custom status passes through");
    }

    #[test]
    fn reply_pings() {
        let draft = Draft { room: "r".into(), body: "b".into(), reply_to: Some("d:5".into()), attachments: vec![], reply_ping: Some(true), ..Draft::default() };
        assert_eq!(pings(&draft), Some(true));
        let HookOutcome::Changed(HookSubject::Draft(quiet)) = reply_ping(&draft, false) else { panic!() };
        assert_eq!(quiet.reply_ping, Some(false));
        assert_eq!(reply_ping(&draft, true), HookOutcome::Unchanged);
        let plain = Draft { reply_to: None, reply_ping: None, ..draft };
        assert_eq!(reply_ping(&plain, false), HookOutcome::Unchanged);
        assert_eq!(pings(&plain), None);
    }
}
