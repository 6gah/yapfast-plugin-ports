//! Signature: a line added to the end of what you send.
//!
//! Re-implemented from the behaviour of Equicord's Signature (GPL-3.0); no code
//! of it is used.

use kit::{Host, ui};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Signature {
    host: Host,
}

/// `body` with the signature on a line of its own, or `None` when it is empty,
/// is already signed, or the signature is empty.
pub fn signed(body: &str, name: &str, header: &str, skip_short: bool) -> Option<String> {
    let name = name.trim();
    if name.is_empty() || body.trim().is_empty() {
        return None;
    }
    if skip_short && body.split_whitespace().count() < 2 {
        return None;
    }
    let line = if header.trim().is_empty() { name.to_owned() } else { format!("{} {name}", header.trim()) };
    if body.trim_end().ends_with(&line) {
        return None;
    }
    Some(format!("{body}\n{line}"))
}

impl Signature {
    fn on(&self) -> bool {
        self.host.get("on").unwrap_or(self.host.boolean("start_on"))
    }

    fn draw(&self) {
        if !self.host.boolean("show_button") {
            ui::clear_slot("composer");
            return;
        }
        // The pen as the original's: off, plain; on, struck through in
        // red (`pencil-off`, selected so the danger ink applies).
        let button = if self.on() {
            let mut on = ui::icon_button("toggle", "pencil-off", "Disable Signature");
            on["selected"] = true.into();
            on["tone"] = "danger".into();
            on
        } else {
            ui::icon_button("toggle", "pencil", "Enable Signature")
        };
        ui::set_slot("composer", ui::tree([ui::row([button])]));
    }

    fn flip(&mut self) {
        let on = !self.on();
        self.host.put("on", &on);
        self.draw();
    }
}

impl Plugin for Signature {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.draw();
        }
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(draft) = hook.draft().filter(|_| hook.hook == HookKind::MessagePreSend) else {
            return Ok(HookOutcome::unchanged());
        };
        if !self.on() {
            return Ok(HookOutcome::unchanged());
        }
        let Some(body) = signed(&draft.body, &self.host.string("name"), &self.host.string("header"), self.host.boolean("skip_short")) else {
            return Ok(HookOutcome::unchanged());
        };
        Ok(HookOutcome::changed_draft(Draft { body, ..draft.clone() }))
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { id, .. } if id == "toggle" => self.flip(),
            Input::Menu { action, .. } if action == "toggle" => self.flip(),
            Input::Keybind { action } if action == "toggle" => self.flip(),
            _ => {}
        }
    }
}

yapfast_plugin!(Signature);

#[cfg(test)]
mod tests {
    use super::signed;

    #[test]
    fn signing() {
        assert_eq!(signed("hi", "me", ">", false).as_deref(), Some("hi\n> me"));
        assert_eq!(signed("hi", "me", "", false).as_deref(), Some("hi\nme"));
        assert_eq!(signed("hi\n> me", "me", ">", false), None);
        assert_eq!(signed("hi", "me", ">", true), None);
        assert_eq!(signed("  ", "me", ">", false), None);
    }
}
