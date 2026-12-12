//! Copy Profile Colors: a person's menu row that copies their profile's theme
//! colours, the two colours of its gradient.
//!
//! Re-implemented from the behaviour of Equicord's CopyProfileColors
//! (GPL-3.0); no code of it is used. The colours come from `people.profile`:
//! `theme_colours`, and `accent` (the banner's colour) for a profile without a
//! theme. In a server, a second row copies their server profile's colours.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// A colour's hex, `#rrggbb`.
pub fn hex(colour: u32, upper: bool) -> String {
    let text = format!("#{:06x}", colour & 0xFF_FFFF);
    if upper { text.to_uppercase() } else { text }
}

fn rgb_parts(colour: u32) -> (u8, u8, u8) {
    ((colour >> 16) as u8, (colour >> 8) as u8, colour as u8)
}

pub fn rgb(colour: u32) -> String {
    let (r, g, b) = rgb_parts(colour);
    format!("rgb({r}, {g}, {b})")
}

pub fn hsl(colour: u32) -> String {
    let (r, g, b) = rgb_parts(colour);
    let (r, g, b) = (f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let light = (max + min) / 2.0;
    let delta = max - min;
    let (hue, saturation) = if delta == 0.0 {
        (0.0, 0.0)
    } else {
        let saturation = delta / (1.0 - (2.0 * light - 1.0).abs());
        let hue = if max == r {
            60.0 * (((g - b) / delta).rem_euclid(6.0))
        } else if max == g {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        (hue, saturation)
    };
    format!("hsl({}, {}%, {}%)", hue.round() as i64 % 360, (saturation * 100.0).round() as i64, (light * 100.0).round() as i64)
}

/// The colours as the format says: `equicord` is the original's line.
pub fn formatted(colours: &[u32], format: &str, upper: bool) -> String {
    let hexes: Vec<String> = colours.iter().map(|c| hex(*c, upper)).collect();
    match (format, colours) {
        ("equicord", [primary, secondary]) => format!("Primary-color {}, Secondary-Color {}", hex(*primary, upper), hex(*secondary, upper)),
        ("equicord", [only]) => format!("Banner-color {}", hex(*only, upper)),
        ("hex_lines", _) => hexes.join("\n"),
        ("rgb", _) => colours.iter().map(|c| rgb(*c)).collect::<Vec<_>>().join(", "),
        ("hsl", _) => colours.iter().map(|c| hsl(*c)).collect::<Vec<_>>().join(", "),
        ("css", [primary, secondary]) => format!("linear-gradient({}, {})", hex(*primary, upper), hex(*secondary, upper)),
        ("decimal", _) => colours.iter().map(|c| (c & 0xFF_FFFF).to_string()).collect::<Vec<_>>().join(", "),
        ("json", _) => format!("[{}]", hexes.iter().map(|h| format!("\"{h}\"")).collect::<Vec<_>>().join(", ")),
        _ => hexes.join(", "),
    }
}

/// A profile's colours: its theme's two, or its banner's one when allowed.
pub fn colours_of(profile: &Value, accent: bool) -> Option<(Vec<u32>, bool)> {
    let theme: Vec<u32> = profile["theme_colours"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c.as_u64().map(|c| c as u32))
        .collect();
    if theme.len() >= 2 {
        return Some((theme[..2].to_vec(), true));
    }
    if accent && let Some(colour) = profile["accent"].as_u64() {
        return Some((vec![colour as u32], false));
    }
    None
}

#[derive(Default)]
struct CopyColours {
    host: Host,
    room: String,
    /// What the open dialog offers to copy.
    offered: Vec<String>,
    /// What each offered form is, for the toast its Copy shows.
    offered_names: Vec<String>,
}

impl CopyColours {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn server(&mut self) -> Option<String> {
        kit::text::room_parts(&self.room).map(|(server, _)| server.to_owned()).filter(|server| server != "@me")
    }

    fn start(&mut self, person: &str, in_server: bool) {
        let server = if in_server { self.server() } else { None };
        if in_server && server.is_none() {
            ui::toast("This is a DM, so it copies their main profile's colours");
        }
        let tag = if server.is_some() { "server" } else { "main" };
        let payload = match &server {
            Some(server) => json!({ "person": person, "server": server }),
            None => json!({ "person": person }),
        };
        if let Some(answer) = self.host.ask(method::PEOPLE_PROFILE, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "selected" {
            return;
        }
        if tag == "copy" {
            if let HostReturn::Denied { reason } | HostReturn::Error { message: reason } = answer {
                ui::toast(&format!("Error copying profile colors! {reason}"));
            }
            return;
        }
        let profile = match answer {
            HostReturn::Ok(profile) => profile,
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                ui::toast(&format!("Couldn't read their profile: {reason}"));
                return;
            }
            _ => return,
        };
        let name = profile["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("They").to_owned();
        let Some((colours, theme)) = colours_of(&profile, self.host.boolean("accent")) else {
            let place = if tag == "server" { "server profile" } else { "profile" };
            ui::toast(&format!("No profile colors found! {name} hasn't given their {place} a theme"));
            return;
        };
        let format = self.host.string("format");
        let upper = self.host.boolean("upper");
        if format == "pick" {
            self.offer(&name, &colours, theme, upper);
            return;
        }
        let text = formatted(&colours, &format, upper);
        let (what, said) = if theme { ("profile colors", "Profile colors copied to clipboard!") } else { ("banner color (no theme)", "Banner color copied to clipboard!") };
        self.copy(&text, &format!("{name}'s {what}"), said);
    }

    /// Copies `text` (`what` it is), and says `said` as the original's toast.
    fn copy(&mut self, text: &str, what: &str, said: &str) {
        match self.host.ask(method::CLIPBOARD_WRITE, json!({ "text": text }), "copy") {
            Some(HostReturn::Denied { .. }) => {
                // The profile came after the click's few seconds: one more click copies.
                self.offered = vec![text.to_owned()];
                self.offered_names = vec![what.to_owned()];
                ui::dialog(ui::tree([
                    ui::row([ui::title(what)]),
                    ui::row([ui::muted("The profile came after the click could copy. Copy it from here.")]),
                    ui::row([ui::code(text)]),
                    ui::end_buttons([ui::primary("copy.0", "Copy")]),
                ]));
            }
            Some(HostReturn::Error { message }) => ui::toast(&format!("Error copying profile colors! {message}")),
            _ => {
                if self.host.boolean("toast") {
                    ui::toast(said);
                }
            }
        }
    }

    /// Every form of every colour, each with Copy.
    fn offer(&mut self, name: &str, colours: &[u32], theme: bool, upper: bool) {
        let mut rows = vec![ui::row([ui::title(&format!("{name}'s {}", if theme { "profile colors" } else { "banner color" }))])];
        let mut offered = Vec::new();
        let mut names = Vec::new();
        let labels: &[&str] = if theme { &["Primary", "Secondary"] } else { &["Banner"] };
        for (colour, label) in colours.iter().zip(labels) {
            // A window about colours shows them: the colour's square before its group's heading.
            if rows.len() > 1 {
                rows.push(ui::row([ui::divider()]));
            }
            rows.push(ui::row([ui::swatch(&hex(*colour, upper), ""), ui::caption(label)]));
            for (kind, form) in [("Hex", hex(*colour, upper)), ("RGB", rgb(*colour)), ("HSL", hsl(*colour)), ("Discord's number", (colour & 0xFF_FFFF).to_string())] {
                rows.push(ui::row([ui::setting(&form, kind, ui::small(ui::secondary(&format!("copy.{}", offered.len()), "Copy")))]));
                names.push(format!("the {} colour's {}", label.to_lowercase(), if kind == "Discord's number" { "number".to_owned() } else { kind.to_owned() }));
                offered.push(form);
            }
        }
        if colours.len() == 2 {
            let both = formatted(colours, "equicord", upper);
            let css = formatted(colours, "css", upper);
            rows.push(ui::row([ui::divider()]));
            rows.push(ui::row([ui::swatch(&hex(colours[0], upper), ""), ui::swatch(&hex(colours[1], upper), ""), ui::caption("Both")]));
            for (kind, form, what) in [("As the original copies them", both, "both colours"), ("CSS gradient", css, "the CSS gradient")] {
                rows.push(ui::row([ui::setting(&form, kind, ui::small(ui::secondary(&format!("copy.{}", offered.len()), "Copy")))]));
                names.push(what.to_owned());
                offered.push(form);
            }
        }
        self.offered = offered;
        self.offered_names = names;
        ui::dialog(ui::tree(rows));
    }
}

impl Plugin for CopyColours {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => match action.as_str() {
                "main" => self.start(&target, false),
                "server" => self.start(&target, true),
                _ => {}
            },
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                let index = id.strip_prefix("copy.").and_then(|n| n.parse::<usize>().ok());
                if let Some(text) = index.and_then(|n| self.offered.get(n).cloned()) {
                    let what = index.and_then(|n| self.offered_names.get(n).cloned()).unwrap_or_else(|| "the colour".to_owned());
                    self.copy(&text, &what, "Copied to clipboard!");
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(CopyColours);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        let colours = [1_052_945, 6_631_526];
        assert_eq!(formatted(&colours, "equicord", false), "Primary-color #101111, Secondary-Color #653066");
        assert_eq!(formatted(&colours, "hex", true), "#101111, #653066");
        assert_eq!(formatted(&colours, "hex_lines", false), "#101111\n#653066");
        assert_eq!(formatted(&colours, "rgb", false), "rgb(16, 17, 17), rgb(101, 48, 102)");
        assert_eq!(formatted(&colours, "css", false), "linear-gradient(#101111, #653066)");
        assert_eq!(formatted(&colours, "decimal", false), "1052945, 6631526");
        assert_eq!(formatted(&colours, "json", false), "[\"#101111\", \"#653066\"]");
        assert_eq!(hsl(0xff0000), "hsl(0, 100%, 50%)");
        assert_eq!(hsl(0x808080), "hsl(0, 0%, 50%)");
        assert_eq!(hsl(0x00ff80), "hsl(150, 100%, 50%)");
        assert_eq!(formatted(&[0x5865f2], "equicord", false), "Banner-color #5865f2");
    }

    #[test]
    fn profiles() {
        assert_eq!(colours_of(&json!({ "theme_colours": [1, 2], "accent": 3 }), true), Some((vec![1, 2], true)));
        assert_eq!(colours_of(&json!({ "accent": 3 }), true), Some((vec![3], false)));
        assert_eq!(colours_of(&json!({ "accent": 3 }), false), None);
        assert_eq!(colours_of(&json!({}), true), None);
    }
}
