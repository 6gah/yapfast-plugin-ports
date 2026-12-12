//! Role Color Everywhere: names in their role colour.
//!
//! Re-implemented from the behaviour of Vencord's RoleColorEverywhere
//! (GPL-3.0) and BetterDiscord's MoreRoleColors; no code of either is used.
//! The colour is the member's own (`people.member`), answered as how the
//! person looks. Yapfast already colours the author line and the member list
//! with the role colour, so the answer leaves those two alone (it would only
//! repeat their colour, and drop a name style the person wears there) and
//! covers what Yapfast doesn't: mentions, the voice list, the typing strip and
//! the profile card. Lightening is a change to the colour Yapfast draws, so
//! with it on, the answer covers the author line and member list too.

use kit::{Host, IdentityRequest, Identify, Place};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct RoleColor {
    host: Host,
}

/// Where Yapfast draws a person without their role colour: a mention (Discord
/// shows it in the theme's mention colour), the voice list, the typing strip
/// and the profile card. The author line and member list already have it.
const YAPFAST_LACKS: [(Place, &str); 4] =
    [(Place::Mention, "mentions"), (Place::Voice, "voice"), (Place::Typing, "typing"), (Place::Profile, "profile")];

/// The places to colour: the ones switched on, and the author line and member
/// list as well when lightening takes over Yapfast's own colour. None when
/// every switch is off.
pub fn places(on: impl Fn(&str) -> bool, lighten_by: u32) -> Option<Vec<Place>> {
    let chosen: Vec<Place> = YAPFAST_LACKS.iter().filter(|(_, key)| on(key)).map(|(place, _)| *place).collect();
    if chosen.is_empty() {
        return None;
    }
    let takes_over = |place: Place| lighten_by > 0 && matches!(place, Place::Message | Place::MemberList);
    Some(Place::ALL.into_iter().filter(|place| chosen.contains(place) || takes_over(*place)).collect())
}

/// `colour` mixed `percent` toward white.
pub fn lighten(colour: u32, percent: u32) -> u32 {
    let mix = |channel: u32| channel + (255 - channel) * percent.min(100) / 100;
    (mix((colour >> 16) & 255) << 16) | (mix((colour >> 8) & 255) << 8) | mix(colour & 255)
}

impl Identify for RoleColor {
    fn identity(&mut self, request: IdentityRequest) -> Option<Value> {
        if request.own && !self.host.boolean("own") {
            return None;
        }
        let server = request.server.clone()?;
        let member = match self.host.ask(method::PEOPLE_MEMBER, json!({ "server": server, "person": request.person }), "member")? {
            HostReturn::Ok(member) => member,
            _ => return None,
        };
        let lighten_by = self.host.integer("lighten").clamp(0, 60) as u32;
        let places = places(|key| self.host.boolean(key), lighten_by)?;
        let colour = member["colour"].as_u64().filter(|colour| *colour != 0)? as u32;
        kit::Identity::default().name_colour(lighten(colour, lighten_by)).places(places).into_answer()
    }
}

impl Plugin for RoleColor {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            kit::refresh_identity(None);
        }
    }
}

yapfast_plugin!(RoleColor);
kit::export!(identity: RoleColor);

#[cfg(test)]
mod tests {
    #[test]
    fn lighten() {
        assert_eq!(super::lighten(0x000000, 50), 0x7f7f7f);
        assert_eq!(super::lighten(0x123456, 0), 0x123456);
    }
}
