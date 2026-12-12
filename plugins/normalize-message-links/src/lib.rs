//! Normalize Message Links: nothing left to do here.
//!
//! The original (Equicord's NormalizeMessageLinks, GPL-3.0) changes the host of the link Discord's
//! Copy Message Link puts on the clipboard, taking `canary.` and `ptb.` out of it. Yapfast builds
//! that link itself, from a room's id, and always on `discord.com` (`network_link` in
//! yapfast-core's rooms.rs), so the original's whole job is already how Yapfast works. An earlier
//! version rewrote links in the messages you sent, which the original never does; that is removed.

use yapfast_pdk::prelude::*;

#[derive(Default)]
struct Normalize;

impl Plugin for Normalize {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        Ok(())
    }
}

yapfast_plugin!(Normalize);
