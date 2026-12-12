//! Keep Current Channel: opens the channel you were in when Yapfast last closed.
//!
//! A port of Vencord's KeepCurrentChannel (GPL-3.0-or-later, Nuckyz,
//! https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/keepCurrentChannel),
//! also in Equicord. It saves each channel the person opens and opens the saved one once at
//! start (`startup.open`: one `discord.open_room` without a click, in the first minute).

use kit::Host;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const KEY: &str = "previous_room";

#[derive(Default)]
struct KeepCurrentChannel {
    host: Host,
    /// Restoring is done (or not wanted): from now on a channel opened is remembered. Until then the
    /// room Yapfast opens by itself must not overwrite the one kept, as the original's `didStart`.
    started: bool,
}

/// Whether a room is one the settings remember.
fn kept(room: &str, dm: bool, thread: bool, include_dms: bool, include_threads: bool) -> bool {
    room.starts_with("discord:") && (include_dms || !dm) && (include_threads || !thread)
}

impl KeepCurrentChannel {
    fn restore(&mut self) {
        if self.started {
            return;
        }
        let saved: Option<String> = self.host.get(KEY);
        let Some(room) = saved.filter(|r| !r.is_empty()) else {
            self.started = true;
            return;
        };
        if !self.host.boolean("restore") {
            self.started = true;
            return;
        }
        match kit::Request::new(method::DISCORD_OPEN_ROOM, json!({ "room": room })).call() {
            HostReturn::Ok(_) => self.started = true,
            // Not signed in yet: account_ready tries again. A room that is gone is forgotten.
            HostReturn::Error { message } if message.contains("can't see") || message.contains("no room") => {
                self.host.remove(KEY);
                self.started = true;
            }
            _ => {}
        }
    }

    fn remember(&mut self, room: &str, payload: &Value) {
        let dm = payload["dm"].as_bool().unwrap_or(false) || payload["group"].as_bool().unwrap_or(false);
        let thread = payload["thread"].as_bool().unwrap_or(false) || payload["parent"].is_string();
        if kept(room, dm, thread, self.host.boolean("include_dms"), self.host.boolean("include_threads")) {
            self.host.put(KEY, &room.to_owned());
        }
    }
}

impl Plugin for KeepCurrentChannel {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        // Turned on while running, or at start with the account signed in: as the original's `start()`.
        self.restore();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let _ = self.host.absorb(ctx);
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match event.kind().to_string().as_str() {
            "account_ready" => self.restore(),
            "room_selected" => {
                // The room that was open as the plugin started is not a choice of the person's.
                if event.payload()["start"].as_bool().unwrap_or(false) {
                    return Ok(());
                }
                if !self.started {
                    self.restore();
                }
                if self.started
                    && let Some(room) = event.room()
                {
                    let payload = event.payload().clone();
                    self.remember(room, &payload);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

yapfast_plugin!(KeepCurrentChannel);

#[cfg(test)]
mod tests {
    use super::kept;

    #[test]
    fn what_is_kept() {
        assert!(kept("discord:1:2", false, false, true, true));
        assert!(!kept("discord:1:2", true, false, false, true));
        assert!(kept("discord:1:2", true, false, true, true));
        assert!(!kept("discord:1:2", false, true, true, false));
        assert!(!kept("matrix:x", false, false, true, true));
    }
}
