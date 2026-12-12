//! Pin Icon: a pin on pinned messages.
//!
//! Re-implemented from the behaviour of Equicord's PinIcon (GPL-3.0); no code
//! of it is used. The original draws a pin icon at the top right of every
//! pinned message. Yapfast tells a decoration whether its row is pinned, and
//! a plugin may put a small badge on the author's line, so the pin goes there
//! (or on a small card under the message, if you like), in the servers and
//! channels you choose. It needs no read of what messages say.

use kit::{AuthorBadge, Decorate, DecorateRequest, Decoration, Host, ui};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

use kit::scope;
use scope::Picker;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// How the pin is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub icon: String,
    /// `author` for the author line, `card` for a card under the message.
    pub place: String,
    pub tone: String,
    pub tooltip: String,
}

/// The badge's words: the icon chosen, or the person's own, at most 24
/// characters; the pin when that is empty. `pin` (or another name of
/// Yapfast's icons) draws as that icon, Yapfast's own pin glyph.
pub fn icon_text(icon: &str, custom: &str) -> String {
    let text = if icon == "custom" { custom.trim() } else { icon.trim() };
    let text = if text.is_empty() { "pin" } else { text };
    text.chars().take(24).collect()
}

/// What to answer for a row: nothing unless it is pinned.
pub fn answer(pinned: bool, look: &Look) -> Option<Value> {
    if !pinned {
        return None;
    }
    let tone = kit::tone_or(&look.tone, "muted");
    let tooltip = look.tooltip.trim();
    if look.place == "card" {
        let mut badge = if ui::is_icon(&look.icon) { ui::icon_badge(&look.icon, "", tone) } else { ui::badge(&look.icon, tone) };
        if !tooltip.is_empty() {
            badge = ui::tip(badge, tooltip);
        }
        let words = if tooltip.is_empty() { "Pinned" } else { tooltip };
        return Decoration::card(ui::tree([ui::row([badge, ui::muted(words)])])).into_answer();
    }
    let badge = AuthorBadge::icon_only(&look.icon, tooltip, tone).unwrap_or_else(|| AuthorBadge::new(&look.icon, tone).tip(tooltip));
    Decoration::author([badge]).into_answer()
}

#[derive(Default)]
struct PinIcon {
    host: Host,
    picker: Picker,
    look: Option<Look>,
}

impl PinIcon {
    fn look(&mut self) -> Look {
        if let Some(look) = &self.look {
            return look.clone();
        }
        let look = Look {
            icon: icon_text(&self.host.string("icon"), &self.host.string("custom_icon")),
            place: self.host.string("place"),
            tone: self.host.string("tone"),
            tooltip: self.host.string("tooltip"),
        };
        self.look = Some(look.clone());
        look
    }

    fn page(&mut self) {
        let look = self.look();
        let tone = kit::tone_or(&look.tone, "muted");
        let tooltip = look.tooltip.trim();
        let place = match look.place.as_str() {
            "card" => "A card under each pinned message",
            _ => "After the author's name on each pinned message",
        };
        let tip = if tooltip.is_empty() { String::new() } else { format!("Its tooltip says \u{201c}{tooltip}\u{201d}.") };
        let mut rows = vec![ui::row([ui::muted(
            "Pin Icon marks the messages that are pinned in their conversation, so you can tell them apart as you read.",
        )])];
        // The preview first: the scope picker's rows that follow would
        // otherwise join its card (a form is a card of its own).
        rows.extend(ui::group("Preview", [ui::row([ui::setting(place, &tip, if ui::is_icon(&look.icon) { ui::icon_badge(&look.icon, "", tone) } else { ui::badge(&look.icon, tone) })])]));
        rows.extend(ui::group("The pin", [ui::row([ui::settings_form(&["icon", "custom_icon", "place", "tone", "tooltip", "own"])])]));
        rows.extend(self.picker.rows("Show the pin"));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh_page(&mut self) {
        self.picker.refresh(&mut self.host);
        self.page();
    }

}

impl Decorate for PinIcon {
    fn decorate(&mut self, row: DecorateRequest) -> Option<Value> {
        if !row.pinned || (row.own && !self.host.boolean("own")) || !self.picker.scope.covers(&row.room) {
            return None;
        }
        let look = self.look();
        answer(true, &look)
    }
}

impl Plugin for PinIcon {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not inside a 16 ms decoration.
        self.host.read_all();
        self.picker.load(&self.host);
        self.look = None;
        self.refresh_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in &answers.replies {
            if tag == scope::SERVERS_TAG && self.picker.servers_answered(answer) {
                redraw = true;
            }
        }
        if answers.touched() {
            self.look = None;
            kit::redecorate();
            self.page();
        }
        if redraw {
            // Only drawn again: asking for the servers again from their
            // answer would ask for ever.
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, value, .. } = input else { return };
        if slot != "settings.page" {
            return;
        }
        if id == "#opened" {
            self.refresh_page();
        } else if self.picker.input(&mut self.host, &id, &value) {
            kit::redecorate();
            self.page();
        } else if self.picker.take_redraw() {
            self.page();
        }
    }
}

yapfast_plugin!(PinIcon);
kit::export!(decorate: PinIcon);

#[cfg(test)]
mod tests {
    use super::*;

    fn look(place: &str) -> Look {
        Look { icon: "pin".into(), place: place.into(), tone: "accent".into(), tooltip: "Pinned message".into() }
    }

    #[test]
    fn only_pinned_rows_get_a_pin() {
        assert!(answer(false, &look("author")).is_none());
        assert_eq!(answer(true, &look("author")).unwrap(), json!({ "author": [{ "text": "", "icon": "pin", "tone": "accent", "tooltip": "Pinned message" }] }));
        let card = answer(true, &look("card")).unwrap();
        assert_eq!(card["tree"]["rows"][0]["cells"][0]["icon"], "pin");
        assert_eq!(card["tree"]["rows"][0]["cells"][1]["text"], "Pinned message");
        let plain = answer(true, &Look { tone: "danger".into(), tooltip: " ".into(), ..look("author") }).unwrap();
        assert_eq!(plain, json!({ "author": [{ "text": "", "icon": "pin", "tone": "muted" }] }), "Yapfast's own tone isn't lent");
    }

    #[test]
    fn the_icon() {
        assert_eq!(icon_text("📍", ""), "📍");
        assert_eq!(icon_text("custom", "  PIN  "), "PIN");
        assert_eq!(icon_text("custom", ""), "pin");
        assert_eq!(icon_text("custom", &"x".repeat(40)).chars().count(), 24);
    }

}
