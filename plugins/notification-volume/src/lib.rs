//! Notification Volume: message notifications play their sound at a volume of their own.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's NotificationVolume (GPL-3.0-or-later,
//! philipbry); no code of them is used. The original patches Discord's sound player so notification and
//! in-app sounds are scaled by one slider. Yapfast asks plugins before a message notification shows
//! (`notification_pre_show`), and the answer may set `volume`, 0 to 100, the percent of the loudness the
//! Sounds page says (host-r19). The plugin answers with the percent its settings name for that message.

use kit::scope::{self, Labels as ScopeLabels};
use kit::{Host, form, ui};
use yapfast_pdk::hook::NotificationPending;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const SECTIONS: &[(&str, &[&str])] = &[
    ("Volume", &["notification_volume"]),
    ("Different volumes", &["per_kind", "dm_volume", "mention_volume", "server_volume"]),
];

/// What the settings say, as percents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub all: u8,
    pub per_kind: bool,
    pub direct: u8,
    pub mention: u8,
    pub server: u8,
}

/// The percent to play `n`'s sound at; `None` leaves the sound as the settings have it (100).
pub fn volume_for(rules: &Rules, n: &NotificationPending) -> Option<u8> {
    let percent = if !rules.per_kind {
        rules.all
    } else if n.mention {
        rules.mention
    } else if n.direct {
        rules.direct
    } else {
        rules.server
    };
    (percent < 100).then_some(percent)
}

struct NotificationVolume {
    host: Host,
    scope: scope::Picker,
}

impl Default for NotificationVolume {
    fn default() -> Self {
        NotificationVolume {
            host: Host::default(),
            scope: scope::Picker::default().labels(ScopeLabels { mode: "Where the volume is changed".into(), ..ScopeLabels::default() }),
        }
    }
}

impl NotificationVolume {
    fn percent(&self, key: &str) -> u8 {
        self.host.integer(key).clamp(0, 100) as u8
    }

    fn rules(&self) -> Rules {
        Rules {
            all: self.percent("notification_volume"),
            per_kind: self.host.boolean("per_kind"),
            direct: self.percent("dm_volume"),
            mention: self.percent("mention_volume"),
            server: self.percent("server_volume"),
        }
    }

    fn page(&self) {
        let mut rows = form::sections(SECTIONS);
        rows.extend(self.scope.rows("Notifications from other servers, channels and direct messages keep the volume Settings > Sounds gives them."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn notification(&self, n: &NotificationPending) -> HookOutcome {
        if !n.show || n.quiet || !self.scope.scope.covers(&n.room) {
            return HookOutcome::unchanged();
        }
        match volume_for(&self.rules(), n) {
            Some(percent) => kit::hooks::notification(n).volume(percent).answer(),
            None => HookOutcome::unchanged(),
        }
    }
}

impl Plugin for NotificationVolume {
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

yapfast_plugin!(NotificationVolume);

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        Rules { all: 40, per_kind: false, direct: 10, mention: 90, server: 25 }
    }

    fn pending(direct: bool, mention: bool) -> NotificationPending {
        NotificationPending { room: "discord:1:2".into(), direct, mention, show: true, ..NotificationPending::default() }
    }

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn one_slider_covers_every_message() {
        assert_eq!(volume_for(&rules(), &pending(true, false)), Some(40));
        assert_eq!(volume_for(&rules(), &pending(false, true)), Some(40));
        assert_eq!(volume_for(&Rules { all: 100, ..rules() }, &pending(false, false)), None, "100 is as the settings have it");
    }

    #[test]
    fn each_kind_has_its_own_volume() {
        let rules = Rules { per_kind: true, ..rules() };
        assert_eq!(volume_for(&rules, &pending(true, false)), Some(10));
        assert_eq!(volume_for(&rules, &pending(false, false)), Some(25));
        assert_eq!(volume_for(&rules, &pending(true, true)), Some(90), "a mention in a DM is a mention");
        assert_eq!(volume_for(&rules, &pending(false, true)), Some(90));
    }

    #[test]
    fn zero_mutes_the_sound() {
        assert_eq!(volume_for(&Rules { all: 0, ..rules() }, &pending(true, false)), Some(0));
    }
}
