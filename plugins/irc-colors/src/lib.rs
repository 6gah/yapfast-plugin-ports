//! IRC Colors: each person's name gets a colour made from their ID.
//!
//! Re-implemented from the behaviour of Vencord's IrcColors (GPL-3.0); no code
//! of it is used. The colour is a hue taken from the XXH64 hash of the ID and
//! the seed, as the original takes it, so people get the same colours as in
//! Vencord, at the lightness and saturation you choose.

use kit::{Host, Identify, IdentityRequest, redecorate, refresh_identity, ui};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

const P1: u64 = 0x9E37_79B1_85EB_CA87;
const P2: u64 = 0xC2B2_AE3D_27D4_EB4F;
const P3: u64 = 0x1656_67B1_9E37_79F9;
const P4: u64 = 0x85EB_CA77_C2B2_AE63;
const P5: u64 = 0x27D4_EB2F_1656_67C5;

fn round(acc: u64, lane: u64) -> u64 {
    acc.wrapping_add(lane.wrapping_mul(P2)).rotate_left(31).wrapping_mul(P1)
}

fn merge(acc: u64, lane: u64) -> u64 {
    (acc ^ round(0, lane)).wrapping_mul(P1).wrapping_add(P4)
}

/// XXH64 with seed 0, written from the algorithm's specification: the hash
/// Vencord's IrcColors takes of the ID followed by the seed, so a person gets
/// the same colour here as there.
pub fn xxh64(input: &[u8]) -> u64 {
    let word = |at: usize| u64::from_le_bytes(input[at..at + 8].try_into().unwrap());
    let half = |at: usize| u64::from(u32::from_le_bytes(input[at..at + 4].try_into().unwrap()));
    let length = input.len();
    let mut at = 0;
    let mut h = if length >= 32 {
        let mut v = [P1.wrapping_add(P2), P2, 0, 0u64.wrapping_sub(P1)];
        while at + 32 <= length {
            for (i, lane) in v.iter_mut().enumerate() {
                *lane = round(*lane, word(at + i * 8));
            }
            at += 32;
        }
        let mut h = v[0].rotate_left(1).wrapping_add(v[1].rotate_left(7)).wrapping_add(v[2].rotate_left(12)).wrapping_add(v[3].rotate_left(18));
        for lane in v {
            h = merge(h, lane);
        }
        h
    } else {
        P5
    };
    h = h.wrapping_add(length as u64);
    while at + 8 <= length {
        h = (h ^ round(0, word(at))).rotate_left(27).wrapping_mul(P1).wrapping_add(P4);
        at += 8;
    }
    if at + 4 <= length {
        h = (h ^ half(at).wrapping_mul(P1)).rotate_left(23).wrapping_mul(P2).wrapping_add(P3);
        at += 4;
    }
    while at < length {
        h = (h ^ u64::from(input[at]).wrapping_mul(P5)).rotate_left(11).wrapping_mul(P1);
        at += 1;
    }
    h ^= h >> 33;
    h = h.wrapping_mul(P2);
    h ^= h >> 29;
    h = h.wrapping_mul(P3);
    h ^ (h >> 32)
}

fn hash(id: &str, seed: &str) -> u64 {
    xxh64(format!("{id}{seed}").as_bytes())
}

/// `0xRRGGBB` from hue (degrees), saturation and lightness (percent).
pub fn hsl(hue: f64, saturation: f64, lightness: f64) -> u32 {
    let (s, l) = (saturation.clamp(0.0, 100.0) / 100.0, lightness.clamp(0.0, 100.0) / 100.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let h = (hue.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let byte = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    (byte(r) << 16) | (byte(g) << 8) | byte(b)
}

/// A person's colour.
pub fn colour_of(id: &str, seed: &str, saturation: f64, lightness: f64) -> u32 {
    hsl((hash(id, seed) % 360) as f64, saturation, lightness)
}

#[derive(Default)]
struct Irc {
    host: Host,
}

impl Identify for Irc {
    fn identity(&mut self, request: IdentityRequest) -> Option<Value> {
        if request.own && !self.host.boolean("own") {
            return None;
        }
        if self.host.boolean("only_dms") && request.server.is_some() {
            return None;
        }
        if self.host.boolean("only_uncoloured")
            && let Some(server) = &request.server
            && let Some(yapfast_pdk::call::HostReturn::Ok(member)) =
                self.host.ask(method::PEOPLE_MEMBER, json!({ "server": server, "person": request.person }), "member")
            && member["colour"].as_u64().is_some_and(|c| c != 0)
        {
            return None;
        }
        let id = kit::text::discord_id(&request.person).unwrap_or(&request.person);
        let colour = colour_of(id, &self.host.string("seed"), self.host.number("saturation"), self.host.number("lightness"));
        Some(json!({ "name_colour": colour }))
    }
}

/// The settings page: the manifest's form in two groups.
fn page() {
    let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
    let mut rows = ui::group("Colors", [form(&["lightness", "saturation", "seed"])]);
    rows.extend(ui::group("Who gets one", [form(&["only_uncoloured", "only_dms", "own"])]));
    ui::set_slot("settings.page", ui::tree(rows));
}

impl Plugin for Irc {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            refresh_identity(None);
            redecorate();
        }
    }
}

yapfast_plugin!(Irc);
kit::export!(identity: Irc);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert_eq!(hsl(0.0, 100.0, 50.0), 0xff0000);
        assert_eq!(hsl(120.0, 100.0, 50.0), 0x00ff00);
        assert_eq!(hsl(240.0, 100.0, 50.0), 0x0000ff);
        assert_eq!(hsl(0.0, 0.0, 100.0), 0xffffff);
        // XXH64's published values, short and over 32 bytes.
        assert_eq!(xxh64(b""), 0xEF46_DB37_51D8_E999);
        assert_eq!(xxh64(b"a"), 0xD24E_C4F1_A98C_6E5B);
        assert_eq!(xxh64(b"abc"), 0x44BC_2CF5_AD77_0999);
        assert_eq!(xxh64(b"Nobody inspects the spammish repetition"), 0xFBCE_A83C_8A37_8BF1);
        assert_eq!(colour_of("123456789012345678", "", 100.0, 70.0), colour_of("123456789012345678", "", 100.0, 70.0));
        assert_ne!(colour_of("123456789012345678", "", 100.0, 70.0), colour_of("123456789012345678", "x", 100.0, 70.0));
    }
}
