//! Always Trust: a masked link opens at once.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's AlwaysTrust (GPL-3.0-or-later,
//! zt and Trwy); no code of them is used. The original patches Discord's `isTrustedDomain` so the
//! untrusted-domain popup never shows. Yapfast asks about a *masked* link only (plain links open at
//! once), and `ui.link_options { ask_masked: false }` (host-r19) takes that question away while the
//! plugin runs.

use kit::Host;
use yapfast_pdk::prelude::*;
use yapfast_pdk::ui;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct AlwaysTrust {
    host: Host,
}

impl AlwaysTrust {
    /// Says how links open now: masked ones without asking while the switch is on, as Yapfast has it
    /// otherwise (`{}` takes the ask back).
    fn apply(&self) {
        let ask = if self.host.boolean("domain") { Some(false) } else { None };
        if let Err(error) = ui::link_options(ask) {
            yapfast_pdk::log::warn(format!("link options not set: {error}"));
        }
    }
}

impl Plugin for AlwaysTrust {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.apply();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.apply();
        }
    }
}

yapfast_plugin!(AlwaysTrust);

#[cfg(test)]
mod tests {
    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
        assert_eq!(manifest["settings"][0]["key"], "domain");
    }
}
