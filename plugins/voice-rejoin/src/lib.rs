//! Voice Rejoin: offers to rejoin the call you were in when Yapfast closed.
//!
//! A port of Equicord's VoiceRejoin (GPL-3.0-or-later, omaw and keircn,
//! https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/voiceRejoin).
//! The call you are in is kept (with the time and whether you were in it when Yapfast closed); after signing in the
//! original joins it by itself. Yapfast lets a plugin join a call only on a click, so a toast with a Join button offers it.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::timers;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const LAST: &str = "last_call";
const SESSION: &str = "in_call";

#[derive(Default)]
struct VoiceRejoin {
    host: Host,
    /// This run has been in a call, so a call that ends is the person leaving.
    was_in: bool,
    offered: bool,
}

/// Whether the saved call is still worth an offer: the timing, the mode and who is in it.
fn wanted(age_ms: u64, timeout_s: f64, dm: bool, only_dms: bool, prevent: &str, others: usize) -> bool {
    if age_ms as f64 > timeout_s * 1000.0 {
        return false;
    }
    if only_dms && !dm {
        return false;
    }
    let prevented = prevent == "both" || (prevent == "dms" && dm) || (prevent == "servers" && !dm);
    !(prevented && others == 0)
}

impl VoiceRejoin {
    fn me(&self) -> String {
        match kit::Request::new(method::ACCOUNT_ME, json!({})).call() {
            HostReturn::Ok(v) => v["id"].as_str().map(|s| yapfast_pdk::discord::person_id(s).to_owned()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    fn state(&mut self, payload: &Value, at: u64) {
        match payload["room"].as_str() {
            Some(room) if !room.is_empty() => {
                self.was_in = true;
                self.host.put(LAST, &json!({ "room": room, "at": at }));
                self.host.put(SESSION, &true);
            }
            _ => {
                // The call ended while Yapfast ran: the person left it, so nothing is offered next time.
                if self.was_in {
                    self.was_in = false;
                    self.host.put(SESSION, &false);
                }
            }
        }
    }

    /// After signing in, once: offer the saved call, if the settings and the call allow it.
    fn offer(&mut self, now: u64) {
        if self.offered {
            return;
        }
        self.offered = true;
        let in_call: Option<bool> = self.host.get(SESSION);
        if in_call == Some(false) {
            self.host.remove(LAST);
            return;
        }
        let Some(saved) = self.host.get::<Value>(LAST) else { return };
        let (Some(room), at) = (saved["room"].as_str(), saved["at"].as_u64().unwrap_or(0)) else { return };
        let HostReturn::Ok(view) = kit::Request::new(method::ROOMS_GET, json!({ "room": room })).call() else {
            self.host.put(SESSION, &false);
            return;
        };
        // Already in a call: nothing to offer.
        if matches!(kit::Request::new(method::VOICE_STATE, json!({})).call(), HostReturn::Ok(v) if !v.is_null()) {
            self.host.put(SESSION, &false);
            return;
        }
        let dm = view["dm"].as_bool().unwrap_or(false) || view["group"].as_bool().unwrap_or(false);
        let me = self.me();
        let others = view["voice"].as_array().map(|a| a.iter().filter(|p| p["id"].as_str().map(yapfast_pdk::discord::person_id) != Some(me.as_str())).count()).unwrap_or(0);
        let age = now.saturating_sub(at);
        if !wanted(age, self.host.number("rejoin_timeout"), dm, self.host.boolean("apply_only_to_dms"), &self.host.string("prevent_reconnect_if_call_ended"), others) {
            self.host.put(SESSION, &false);
            return;
        }
        let name = view["name"].as_str().unwrap_or("your call").to_owned();
        ui::set_slot(
            "toast",
            ui::tree([ui::row([ui::list_row(
                "",
                &ui::clip(&format!("Rejoin {name}?"), 80),
                "You were in this call when Yapfast closed",
                false,
                [ui::small(ui::primary(&format!("join:{room}"), "Join"))],
            )])]),
        );
    }
}

impl Plugin for VoiceRejoin {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let _ = self.host.absorb(ctx);
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match event.kind().to_string().as_str() {
            "voice_state" => self.state(event.payload(), event.at()),
            "account_ready" => {
                let ms = (self.host.number("rejoin_delay") * 1000.0).round().max(500.0) as u64;
                self.offered = false;
                let _ = timers::after(ms, "offer");
            }
            _ => {}
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "offer" {
            self.offer(kit::now_ms());
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, .. } = input
            && slot == "toast"
            && let Some(room) = id.strip_prefix("join:")
        {
            ui::clear_slot("toast");
            if let Some(why) = kit::request::refusal(&kit::voice::join(room, false).call()) {
                ui::toast_icon(&format!("Couldn't rejoin: {why}"), "close");
            }
        }
    }
}

yapfast_plugin!(VoiceRejoin);

#[cfg(test)]
mod tests {
    use super::wanted;

    #[test]
    fn timeout_modes_and_empty_calls() {
        assert!(wanted(10_000, 30.0, true, false, "both", 1));
        assert!(!wanted(31_000, 30.0, true, false, "both", 1));
        assert!(!wanted(1_000, 30.0, false, true, "none", 3));
        assert!(!wanted(1_000, 30.0, true, false, "both", 0));
        assert!(wanted(1_000, 30.0, false, false, "dms", 0));
        assert!(!wanted(1_000, 30.0, false, false, "servers", 0));
        assert!(wanted(1_000, 30.0, true, false, "none", 0));
    }
}
