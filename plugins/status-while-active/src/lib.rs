//! Status While Active: your status changes for as long as you are in a call.
//!
//! Re-implemented from the behaviour of Equicord's StatusWhileActive
//! (GPL-3.0); no code of it is used. The status you had is kept in storage, so
//! it survives the plugin being put to sleep during a long call.

use kit::Host;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Active {
    host: Host,
}

/// What to do for a call being on or off, given what was saved and what is
/// set now: the status to put on, if any.
pub fn next(in_call: bool, saved: Option<&str>, current: &str, wanted: &str) -> Option<String> {
    if in_call {
        // Already on it, or already changed for this call.
        (saved.is_none() && current != wanted).then(|| wanted.to_owned())
    } else {
        let _ = current;
        saved.filter(|saved| *saved != wanted).map(str::to_owned)
    }
}

impl Active {
    fn current(&mut self) -> String {
        match self.host.ask(method::ACCOUNT_ME, json!({}), "me") {
            Some(HostReturn::Ok(me)) => me["status"].as_str().unwrap_or("online").to_owned(),
            _ => "online".to_owned(),
        }
    }
}

impl Plugin for Active {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if event.kind().to_string() != "voice_state" {
            return Ok(());
        }
        let in_call = event.payload()["room"].is_string();
        let saved: Option<String> = self.host.get("saved");
        let wanted = self.host.string("status");
        let current = self.current();
        if let Some(status) = next(in_call, saved.as_deref(), &current, &wanted) {
            if in_call {
                self.host.put("saved", &current);
            } else {
                self.host.remove("saved");
            }
            kit::post(method::DISCORD_SET_STATUS, json!({ "status": status }));
        } else if !in_call && saved.is_some() {
            self.host.remove("saved");
        }
        Ok(())
    }
}

yapfast_plugin!(Active);

#[cfg(test)]
mod tests {
    use super::next;

    #[test]
    fn going_and_coming() {
        assert_eq!(next(true, None, "online", "dnd").as_deref(), Some("dnd"));
        assert_eq!(next(true, None, "dnd", "dnd"), None);
        assert_eq!(next(true, Some("online"), "dnd", "dnd"), None, "already changed");
        assert_eq!(next(false, Some("online"), "dnd", "dnd").as_deref(), Some("online"));
        assert_eq!(next(false, None, "dnd", "dnd"), None);
        assert_eq!(next(false, Some("dnd"), "dnd", "dnd"), None, "the status you had was already the one for calls");
    }
}
