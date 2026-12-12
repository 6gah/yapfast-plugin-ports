//! Message Colors: each colour code a message mentions, in its own colour.
//!
//! Re-implemented from the behaviour of Equicord's MessageColors (GPL-3.0); no
//! code of it is used. As the original's Render type says: the code's words in
//! the colour (a colour mark), the code on a ground of it with black or white
//! words, or (Block nearby) a row of read-only swatches under the message,
//! since a plugin can't set a block into the text.

use kit::{Decorate, DecorateRequest, Decoration, Host, Mark, ui};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Colors {
    host: Host,
}

fn hex(text: &str) -> Option<String> {
    let digits: Vec<char> = text.chars().collect();
    let valid = digits.iter().all(char::is_ascii_hexdigit);
    match (digits.len(), valid) {
        (3 | 4, true) => {
            let mut out = String::from("#");
            for c in &digits {
                out.push(*c);
                out.push(*c);
            }
            Some(out.to_lowercase())
        }
        (6 | 8, true) => Some(format!("#{}", text.to_lowercase())),
        _ => None,
    }
}

fn parts(inside: &str) -> Vec<f64> {
    inside
        .split([',', ' ', '/'])
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.trim_end_matches('%').trim_end_matches("deg").parse::<f64>().ok())
        .collect()
}

fn hsl(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let (s, l) = (s.clamp(0.0, 100.0) / 100.0, l.clamp(0.0, 100.0) / 100.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let h = h.rem_euclid(360.0) / 60.0;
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
    let to = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to(r), to(g), to(b))
}

/// Black or white words on a ground of `value` (`#rrggbb[aa]`), as the
/// original flips them: a ground whose relative lightness (0 to 255) is over
/// 115 takes dark words.
pub fn ink_on(value: &str) -> &'static str {
    // ytheme-ok words over a colour the person picked: contrast data, not a theme choice
    if lightness(value) > 115.0 { "#1e1f22" } else { "#ffffff" }
}

/// A colour's relative lightness, 0 to 255.
fn lightness(value: &str) -> f64 {
    let channel = |at: usize| {
        let v = value.get(at..at + 2).and_then(|hex| u8::from_str_radix(hex, 16).ok()).unwrap_or(0) as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    (0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)) * 255.0
}

/// Whether words in this colour would vanish on a dark or a light ground
/// (under 20% or over 85% lightness): those take the colour as a ground
/// instead, which reads on either theme.
pub fn vanishes(value: &str) -> bool {
    let byte = |at: usize| value.get(at..at + 2).and_then(|hex| u8::from_str_radix(hex, 16).ok()).unwrap_or(0) as f64 / 255.0;
    let (r, g, b) = (byte(1), byte(3), byte(5));
    let share = (r.max(g).max(b) + r.min(g).min(b)) / 2.0;
    !(0.2..=0.85).contains(&share)
}

/// The colour codes in `body`, as (what was written, `#rrggbb[aa]`), once each.
pub fn codes(body: &str, forms: &str, short: bool, most: usize) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut i = 0;
    let bytes = body.as_bytes();
    let (mut tick, mut fence) = (false, false);
    while i < bytes.len() && out.len() < most {
        let rest = &body[i..];
        if rest.starts_with("```") {
            fence = !fence;
            i += 3;
            continue;
        }
        if rest.starts_with('`') {
            tick = !tick;
            i += 1;
            continue;
        }
        if tick || fence {
            i += rest.chars().next().map_or(1, char::len_utf8);
            continue;
        }
        let before_ok = i == 0 || !body[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '/' || c == '&' || c == '#');
        let found = if rest.starts_with('#') && before_ok {
            let digits: String = rest[1..].chars().take_while(char::is_ascii_alphanumeric).collect();
            // #123 is an issue number far more often than a colour.
            let wanted = match forms {
                "long" => digits.len() >= 6,
                _ => digits.len() >= 6 || (short && !digits.bytes().all(|b| b.is_ascii_digit())),
            };
            hex(&digits).filter(|_| wanted).map(|value| (format!("#{digits}"), value, 1 + digits.len()))
        } else if forms == "all" && before_ok && (rest.starts_with("rgb(") || rest.starts_with("rgba(") || rest.starts_with("hsl(") || rest.starts_with("hsla(")) {
            rest.find(')').and_then(|end| {
                let open = rest.find('(')?;
                let numbers = parts(&rest[open + 1..end]);
                let (r, g, b) = if rest.starts_with("rgb") && numbers.len() >= 3 {
                    (numbers[0].clamp(0.0, 255.0) as u8, numbers[1].clamp(0.0, 255.0) as u8, numbers[2].clamp(0.0, 255.0) as u8)
                } else if rest.starts_with("hsl") && numbers.len() >= 3 {
                    hsl(numbers[0], numbers[1], numbers[2])
                } else {
                    return None;
                };
                Some((rest[..=end].to_owned(), format!("#{r:02x}{g:02x}{b:02x}"), end + 1))
            })
        } else {
            None
        };
        match found {
            Some((written, value, length)) => {
                if !out.iter().any(|(known, _)| *known == written) {
                    out.push((written, value));
                }
                i += length;
            }
            None => i += rest.chars().next().map_or(1, char::len_utf8),
        }
    }
    out
}

impl Decorate for Colors {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if request.body.is_empty() || (request.own && !self.host.boolean("mine")) {
            return None;
        }
        // A message takes 16 marks; a card row the same few swatches.
        let most = (self.host.integer("most").max(1) as usize).min(Mark::MAX);
        let found = codes(&request.body, &self.host.string("forms"), self.host.boolean("short_hex"), most);
        if found.is_empty() {
            return None;
        }
        match self.host.string("render").as_str() {
            "block" => {
                let cells = found.iter().map(|(written, value)| ui::swatch(value, &ui::clip(written, 40)));
                Decoration::card(ui::tree([ui::row(cells)])).into_answer()
            }
            "background" => Decoration {
                marks: found
                    .iter()
                    .map(|(written, value)| Mark::new(written.clone(), "colour").background(value).colour(ink_on(value)))
                    .collect(),
                ..Decoration::default()
            }
            .into_answer(),
            _ => Decoration {
                marks: found
                    .iter()
                    .map(|(written, value)| {
                        if vanishes(value) {
                            Mark::new(written.clone(), "colour").background(value).colour(ink_on(value))
                        } else {
                            Mark::coloured(written.clone(), value)
                        }
                    })
                    .collect(),
                ..Decoration::default()
            }
            .into_answer(),
        }
    }
}

impl Plugin for Colors {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A decoration has 16 ms: what it reads is read now, in activate's two seconds.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            kit::redecorate();
        }
    }
}

yapfast_plugin!(Colors);
kit::export!(decorate: Colors);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_of_every_form() {
        let found = codes("a #FF0042 b #0f8 c rgb(255, 0, 66) d hsl(120, 100%, 50%) e #FF0042", "all", true, 9);
        let values: Vec<&str> = found.iter().map(|(_, v)| v.as_str()).collect();
        // Once per way it's written: each is coloured where it stands.
        assert_eq!(values, vec!["#ff0042", "#00ff88", "#ff0042", "#00ff00"]);
    }

    #[test]
    fn code_links_words_and_forms_are_left() {
        assert!(codes("`#ff0000` ```\n#00ff00\n``` https://x.test/#abcdef issue#123456 &#ff0000;", "all", true, 9).is_empty());
        assert_eq!(codes("#abc #aabbcc", "long", true, 9).len(), 1);
        assert!(codes("rgb(1,2,3)", "hex", true, 9).is_empty());
        assert!(codes("#ghijkl #12345 #fffff", "all", true, 9).is_empty());
        assert_eq!(codes("#111111 #222222 #333333", "all", true, 2).len(), 2);
        assert_eq!(codes("#0f8 #aabbcc", "all", false, 9).len(), 1, "short hex codes off");
        assert_eq!(codes("#0f8 #aabbcc", "hex", true, 9).len(), 2, "short hex codes count with only # codes");
        assert_eq!(codes("#0f8 #aabbcc", "long", true, 9).len(), 1, "but not with only long ones");
    }

    #[test]
    fn words_on_a_ground_flip_by_lightness() {
        assert_eq!(ink_on("#ffcc00"), "#1e1f22");
        assert_eq!(ink_on("#0080ff"), "#ffffff");
        assert_eq!(ink_on("#ff0042"), "#ffffff");
        assert_eq!(ink_on("#2eb761"), "#ffffff", "hsl(140 60% 45%) keeps light words, as the original");
        assert_eq!(ink_on("#ffffffaa"), "#1e1f22");
    }

    #[test]
    fn colours_that_vanish_take_a_ground() {
        assert!(vanishes("#1e1e2eaa") && vanishes("#000000") && vanishes("#fafafa"));
        assert!(!vanishes("#ff0042") && !vanishes("#0000ff") && !vanishes("#2eb761"));
    }
}
