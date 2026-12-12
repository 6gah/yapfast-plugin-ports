//! Kit Demo: a test-only plugin that puts every settings piece of the kit on
//! one page, so harness/tests/kit_demo.rs can drive them in Yapfast's real
//! plugin helper. Not a port.

use kit::form;
use kit::{Host, people, roles, scope, settings, ui};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The manifest's settings, in sections.
pub const SECTIONS: &[(&str, &[&str])] = &[("General", &["first", "style"]), ("Advanced", &["delay"])];

struct Demo {
    host: Host,
    ignored: people::Picker,
    notify: people::Picker,
    roles: roles::Picker,
    always: scope::Picker,
}

impl Default for Demo {
    fn default() -> Self {
        Demo {
            host: Host::default(),
            ignored: people::Picker::named("ignored")
                .labels(people::Labels { list: "Ignored users".into(), ..people::Labels::default() })
                .fixed(false),
            notify: people::Picker::named("notify").only_at_first(),
            roles: roles::Picker::default(),
            always: scope::Picker::named("always")
                .labels(scope::Labels { servers: "Always in these servers".into(), channels: "Always in these channels".into(), ..scope::Labels::default() })
                .fixed(true),
        }
    }
}

impl Demo {
    fn page(&self) {
        let mut rows = vec![ui::row([ui::muted("Every settings piece of the kit, on one page.")])];
        rows.extend(form::sections(SECTIONS));
        rows.extend(ui::group("Look", [ui::row([ui::color_setting("Name colour", "The colour names are drawn in.", "tint", &self.host.string("tint"))])]));
        rows.push(ui::row([ui::divider()]));
        rows.extend(self.ignored.rows("Their messages are hidden."));
        rows.push(ui::row([ui::divider()]));
        rows.extend(self.notify.rows("Whose messages notify you."));
        rows.push(ui::row([ui::divider()]));
        rows.extend(self.roles.rows("Which roles count."));
        rows.push(ui::row([ui::divider()]));
        rows.extend(self.always.rows(""));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh(&mut self) {
        self.ignored.refresh(&mut self.host);
        self.notify.refresh(&mut self.host);
        self.roles.refresh(&mut self.host);
        self.always.refresh(&mut self.host);
        self.page();
    }
}

impl Plugin for Demo {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A colour kept under an old key, moved once.
        settings::migrate(&mut self.host, "old_tint", "tint", |old| old.as_str().and_then(ui::hex_colour).map(Value::String));
        // Typed ids an older version kept in storage, moved into the picker's list.
        settings::migrate(&mut self.host, "ignored_ids", "ignored", |old| {
            let ids = settings::ids_in(old.as_str()?);
            let people: Vec<Value> = ids.iter().map(|id| json!({ "id": id, "name": format!("User {id}") })).collect();
            Some(json!({ "allow": false, "people": people }))
        });
        self.ignored.load(&self.host);
        self.notify.load(&self.host);
        self.roles.load(&self.host);
        self.always.load(&self.host);
        self.refresh();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = answers.touched();
        for (tag, answer) in &answers.replies {
            // Only drawn again: asking from an answer would ask for ever.
            redraw |= self.ignored.answered(tag, answer)
                | self.notify.answered(tag, answer)
                | self.roles.answered(tag, answer)
                | self.always.answered(tag, answer);
        }
        if redraw {
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Some(message) = event.message() {
            let author = &message.author;
            let name = author.display_name.clone().unwrap_or_else(|| author.name.clone());
            let avatar = author.avatar.clone().unwrap_or_default();
            self.ignored.seen(&author.id, &name, &avatar);
            self.notify.seen(&author.id, &name, &avatar);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "ignore" => {
                if self.ignored.add_from_menu(&mut self.host, &target, "") {
                    self.page();
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.refresh();
                    return;
                }
                if id == "tint" {
                    // Each keystroke comes; only a whole colour is kept.
                    if let Some(colour) = ui::hex_colour(&value) {
                        self.host.set("tint", colour);
                        self.page();
                    }
                    return;
                }
                let changed = self.ignored.input(&mut self.host, &id, &value)
                    || self.notify.input(&mut self.host, &id, &value)
                    || self.roles.input(&mut self.host, &id, &value)
                    || self.always.input(&mut self.host, &id, &value);
                let redraw = self.ignored.take_redraw() | self.notify.take_redraw() | self.roles.take_redraw() | self.always.take_redraw();
                if changed || redraw {
                    self.page();
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Demo);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shown_setting_is_in_a_section() {
        // tint is drawn as a colour row, old_tint is the hidden old key.
        assert_eq!(form::missing(MANIFEST, SECTIONS), ["tint", "old_tint"]);
    }
}
