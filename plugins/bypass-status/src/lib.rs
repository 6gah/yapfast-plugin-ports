//! Bypass Status: chosen people, servers, channels and group chats still notify you in Do Not Disturb.
//!
//! Follows Equicord's BypassStatus (GPL-3.0-or-later, Inbestigator) and BetterDiscord's PriorityDM (Snues). Both
//! show their own notification when a message arrives from a listed source while the status is Do Not Disturb.
//! Yapfast asks plugins before a message notification shows (`notification_pre_show`, also in Do Not Disturb); an
//! answer of `show: true` shows it through Do Not Disturb with Yapfast's own pop-up and message sound.

use kit::scope::{self, Labels as ScopeLabels};
use kit::{Host, form, people, text, ui};
use yapfast_pdk::discord::person_id;
use yapfast_pdk::hook::NotificationPending;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const SECTIONS: &[(&str, &[&str])] = &[("What breaks through", &["status_to_use", "places_what", "people_in_servers", "respect_silent", "play_sound"])];

struct Bypass {
    host: Host,
    /// People whose DMs (and, if asked, mentions in servers) get through.
    people: people::Picker,
    /// Servers, channels and group chats that get through.
    places: scope::Picker,
}

impl Default for Bypass {
    fn default() -> Self {
        Bypass {
            host: Host::default(),
            people: people::Picker::named("people").fixed(true).labels(people::Labels {
                list: "People who break through".into(),
                empty_only: "Nobody yet. Add someone here or from their menu's Bypass Do Not Disturb.".into(),
                ..people::Labels::default()
            }),
            places: scope::Picker::named("places").fixed(true).labels(ScopeLabels {
                servers: "Servers that break through".into(),
                channels: "Channels and group chats that break through".into(),
                empty_only: "Nothing yet. Add one here or from its menu's Bypass Do Not Disturb.".into(),
                ..ScopeLabels::default()
            }),
        }
    }
}

/// What the settings say.
struct Rules {
    /// The status that holds notifications back: `dnd`, `idle`, `invisible` or `online`.
    status: String,
    /// A message sent @silent never breaks through.
    respect_silent: bool,
    /// A listed server or channel needs a mention of you to get through.
    places_need_mention: bool,
    /// A listed person's mention gets through in servers too.
    people_in_servers: bool,
}

/// Which of a notification's sources are on the lists.
struct Listed {
    person: bool,
    place: bool,
}

/// Whether the account is in the status the setting names: Do Not Disturb also by its own flag.
fn held(status: &str, n: &NotificationPending) -> bool {
    if status == "dnd" {
        n.dnd || n.status == "dnd"
    } else {
        n.status == status
    }
}

/// Whether a notification held back by Do Not Disturb is to be shown.
fn breaks_through(rules: &Rules, listed: &Listed, n: &NotificationPending) -> bool {
    if !held(&rules.status, n) || (rules.respect_silent && n.silent) {
        return false;
    }
    if n.direct {
        // A listed person's DM, or a listed group chat or DM, shows whatever it says.
        return listed.person || listed.place;
    }
    (listed.person && rules.people_in_servers && n.mention) || (listed.place && (n.mention || !rules.places_need_mention))
}

impl Bypass {
    fn rules(&self) -> Rules {
        Rules {
            status: self.host.string("status_to_use"),
            respect_silent: self.host.boolean("respect_silent"),
            places_need_mention: self.host.string("places_what") != "all", people_in_servers: self.host.boolean("people_in_servers"),
        }
    }

    fn page(&self) {
        let mut rows = form::sections(SECTIONS);
        rows.extend(self.people.rows("People whose DMs show through Do Not Disturb."));
        rows.extend(self.places.rows("Servers, channels, DMs and group chats that show through Do Not Disturb."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn notification(&mut self, n: &NotificationPending) -> HookOutcome {
        if !held(&self.host.string("status_to_use"), n) {
            return HookOutcome::unchanged();
        }
        let listed = Listed { person: self.people.listed(person_id(&n.author)), place: self.places.scope.covers(&n.room) };
        if breaks_through(&self.rules(), &listed, n) {
            return kit::hooks::notification(n).quiet(!self.host.boolean("play_sound")).show();
        }
        HookOutcome::unchanged()
    }

    /// Puts `id` on `list` of the places, or takes it off. Whether it is on now.
    fn flip_place(&mut self, list: &str, id: &str, fallback: &str) -> (String, bool) {
        let known = self.places.candidate(list, id);
        let name = known.as_ref().map(|named| named.name.clone()).unwrap_or_else(|| fallback.to_owned());
        let icon = known.map(|named| named.icon).unwrap_or_default();
        let entries = if list == "servers" { &mut self.places.scope.servers } else { &mut self.places.scope.channels };
        let on = if let Some(at) = entries.iter().position(|entry| entry.id == id) {
            entries.remove(at);
            false
        } else {
            entries.push(scope::Named { id: id.to_owned(), name: name.clone(), icon });
            true
        };
        self.host.put(self.places.name(), &self.places.scope);
        (name, on)
    }
}

impl Plugin for Bypass {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not inside a 25 ms hook.
        self.host.read_all();
        self.people.load(&self.host);
        self.places.load(&self.host);
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = answers.touched();
        for (tag, answer) in &answers.replies {
            if self.people.answered(tag, answer) || self.places.answered(tag, answer) {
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
            Input::Menu { action, target } => match action.as_str() {
                "person" => {
                    let Some(id) = text::discord_id(&target).map(str::to_owned) else { return };
                    let add = !self.people.listed(&id);
                    let changed = if add { self.people.add_from_menu(&mut self.host, &id, "") } else { self.people.remove(&mut self.host, &id) };
                    if changed {
                        let name = self.people.people.people.iter().find(|p| p.id == id && !p.name.is_empty()).map(|p| p.name.clone()).unwrap_or_else(|| format!("User {id}"));
                        ui::toast(&if add { format!("{name} can notify you in Do Not Disturb now") } else { format!("{name} no longer breaks through Do Not Disturb") });
                        self.page();
                    }
                }
                "place" | "server" => {
                    let list = if action == "server" { "servers" } else { "channels" };
                    let fallback = if action == "server" { "This server" } else { "This conversation" };
                    let (name, on) = self.flip_place(list, &target, fallback);
                    ui::toast(&if on { format!("{name} can notify you in Do Not Disturb now") } else { format!("{name} no longer breaks through Do Not Disturb") });
                    self.page();
                }
                _ => {}
            },
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.people.refresh(&mut self.host);
                    self.places.refresh(&mut self.host);
                    return self.page();
                }
                let changed = self.people.input(&mut self.host, &id, &value)
                    || self.places.input(&mut self.host, &id, &value)
                    || self.people.take_redraw()
                    | self.places.take_redraw();
                if changed {
                    self.page();
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Bypass);

#[cfg(test)]
mod tests {
    use super::*;

    fn pending(direct: bool, mention: bool, dnd: bool) -> NotificationPending {
        NotificationPending {
            room: "discord:5:6".into(),
            message: "d:7".into(),
            author: "8".into(),
            author_name: "Ann".into(),
            title: "Ann".into(),
            body: "hi".into(),
            mention,
            direct,
            dnd,
            show: !dnd,
            status: if dnd { "dnd".into() } else { "online".into() },
            ..NotificationPending::default()
        }
    }

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    fn rules() -> Rules {
        Rules { status: "dnd".into(), respect_silent: true, places_need_mention: true, people_in_servers: false }
    }

    #[test]
    fn rules_decide() {
        let strict = rules();
        let person = Listed { person: true, place: false };
        let place = Listed { person: false, place: true };
        let none = Listed { person: false, place: false };
        assert!(breaks_through(&strict, &person, &pending(true, false, true)), "a listed person's DM");
        assert!(!breaks_through(&strict, &person, &pending(false, true, true)), "their mention in a server stays held");
        assert!(breaks_through(&strict, &place, &pending(false, true, true)) && !breaks_through(&strict, &place, &pending(false, false, true)));
        assert!(breaks_through(&strict, &place, &pending(true, false, true)), "a listed group chat");
        assert!(!breaks_through(&strict, &none, &pending(true, true, true)));
        assert!(!breaks_through(&strict, &person, &pending(true, true, false)), "not in Do Not Disturb: nothing to do");
        let silent = NotificationPending { silent: true, ..pending(true, true, true) };
        assert!(!breaks_through(&strict, &person, &silent), "@silent is respected");
        assert!(breaks_through(&Rules { respect_silent: false, ..rules() }, &person, &silent));
        let idle = NotificationPending { dnd: false, status: "idle".into(), ..pending(true, true, false) };
        assert!(breaks_through(&Rules { status: "idle".into(), ..rules() }, &person, &idle));
        assert!(!breaks_through(&strict, &person, &idle), "Do Not Disturb is the status asked for");
        let loose = Rules { places_need_mention: false, people_in_servers: true, ..rules() };
        assert!(breaks_through(&loose, &place, &pending(false, false, true)));
        assert!(breaks_through(&loose, &person, &pending(false, true, true)) && !breaks_through(&loose, &person, &pending(false, false, true)));
    }
}
