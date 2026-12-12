//! Silence Users: no pop-up and no sound for chosen people's messages, without blocking them.
//!
//! Follows Equicord's SilenceUsers (GPL-3.0-or-later, dka), which drops Discord's NOTIFICATION_CREATE for the
//! listed ids. Yapfast asks plugins before a message notification shows (`notification_pre_show`): one kept back
//! makes neither its pop-up nor its message sound. Equicord's other half (stripping the mentions from the message so
//! the server badge doesn't count them) can't be done here: unread counts are Discord's.

use kit::scope::{self, Labels as ScopeLabels};
use kit::{Host, form, people, text, ui};
use yapfast_pdk::discord::person_id;
use yapfast_pdk::hook::NotificationPending;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const SECTIONS: &[(&str, &[&str])] = &[("What stays quiet", &["what", "in_dms"])];

struct Silence {
    host: Host,
    /// The silenced people.
    silenced: people::Picker,
    /// Where it works.
    scope: scope::Picker,
}

impl Default for Silence {
    fn default() -> Self {
        Silence {
            host: Host::default(),
            silenced: people::Picker::named("silenced").fixed(true).labels(people::Labels {
                list: "Silenced people".into(),
                empty_only: "Nobody yet. Add someone here or from their menu's Silence or unsilence this person.".into(),
                ..people::Labels::default()
            }),
            scope: scope::Picker::default().labels(ScopeLabels { mode: "Where they are silenced".into(), ..ScopeLabels::default() }),
        }
    }
}

/// What the settings say.
struct Rules {
    only_mentions: bool,
    dms: bool,
}

/// Whether a notification of a silenced person is to be kept back.
fn silences(rules: &Rules, n: &NotificationPending) -> bool {
    if n.direct && !rules.dms {
        return false;
    }
    !rules.only_mentions || n.mention
}

impl Silence {
    fn rules(&self) -> Rules {
        Rules { only_mentions: self.host.string("what") == "mentions", dms: self.host.boolean("in_dms") }
    }

    fn page(&self) {
        let mut rows = form::sections(SECTIONS);
        rows.extend(self.silenced.rows("People whose notifications are kept back. They are not blocked: you still see their messages."));
        rows.extend(self.scope.rows("Where their notifications are kept back."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn notification(&mut self, n: &NotificationPending) -> HookOutcome {
        if !n.show || !self.silenced.listed(person_id(&n.author)) || !self.scope.scope.covers(&n.room) {
            return HookOutcome::unchanged();
        }
        if silences(&self.rules(), n) {
            return kit::hooks::notification(n).keep_back();
        }
        HookOutcome::unchanged()
    }
}

impl Plugin for Silence {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not inside a 25 ms hook.
        self.host.read_all();
        self.silenced.load(&self.host);
        self.scope.load(&self.host);
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = answers.touched();
        for (tag, answer) in &answers.replies {
            if self.silenced.answered(tag, answer) || self.scope.answered(tag, answer) {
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
        match input {
            Input::Menu { action, target } if action == "toggle" => {
                let Some(id) = text::discord_id(&target).map(str::to_owned) else { return };
                let before = self.silenced.people.people.iter().find(|p| p.id == id && !p.name.is_empty()).map(|p| p.name.clone());
                let silence = !self.silenced.listed(&id);
                let changed = if silence { self.silenced.add_from_menu(&mut self.host, &id, "") } else { self.silenced.remove(&mut self.host, &id) };
                if changed {
                    let name = self.silenced.people.people.iter().find(|p| p.id == id && !p.name.is_empty()).map(|p| p.name.clone()).or(before).unwrap_or_else(|| format!("User {id}"));
                    ui::toast(&if silence { format!("{name} is silenced now") } else { format!("{name} can notify you again") });
                    self.page();
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.silenced.refresh(&mut self.host);
                    self.scope.refresh(&mut self.host);
                    return self.page();
                }
                let changed = self.silenced.input(&mut self.host, &id, &value)
                    || self.scope.input(&mut self.host, &id, &value)
                    || self.silenced.take_redraw()
                    | self.scope.take_redraw();
                if changed {
                    self.page();
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Silence);

#[cfg(test)]
mod tests {
    use super::*;

    fn pending(direct: bool, mention: bool) -> NotificationPending {
        NotificationPending {
            room: "discord:5:6".into(),
            message: "d:7".into(),
            author: "8".into(),
            author_name: "Ann".into(),
            title: "Ann".into(),
            body: "hi".into(),
            mention,
            direct,
            dnd: false,
            show: true,
            ..NotificationPending::default()
        }
    }

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn rules() {
        let all = Rules { only_mentions: false, dms: true };
        assert!(silences(&all, &pending(false, false)) && silences(&all, &pending(true, false)));
        let mentions = Rules { only_mentions: true, dms: true };
        assert!(!silences(&mentions, &pending(false, false)) && silences(&mentions, &pending(false, true)));
        let no_dms = Rules { only_mentions: false, dms: false };
        assert!(!silences(&no_dms, &pending(true, true)) && silences(&no_dms, &pending(false, false)));
    }
}
