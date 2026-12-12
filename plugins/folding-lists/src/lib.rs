//! Folding Lists: the channel list and the member list fold out of the way
//! until the pointer is on them.
//!
//! Built from the behaviour of the folding panels in Yapfast's own pull
//! request #119 (an owner feature, written for the Slint client). Yapfast's
//! `ui.fold_panes` does the folding itself (the sliver, the hover, the
//! delays, the slide, the shadow and the pin); this plugin asks for it with
//! the person's settings, keeps the pins across restarts (`pane_fold`), and
//! pins the channel list with Ctrl+Shift+B.

use kit::Host;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The settings page, as the pull request's Side panels group lists them.
const SECTIONS: &[(&str, &[&str])] = &[
    ("Side panels", &["fold_channels", "fold_members"]),
    ("Timing", &["unroll_delay", "fold_delay"]),
    ("Folded", &["folded_unread", "folded_voice", "folded_server"]),
    ("Unrolled", &["unrolled_shadow", "pin_button"]),
    ("Motion", &["animations"]),
];
/// Where the pins are kept, as the pull request's `pin_channels` and
/// `pin_members` in layout.json.
const PIN_CHANNELS: &str = "pin_channels";
const PIN_MEMBERS: &str = "pin_members";
/// The slide with Extra animations on, as the pull request's.
const SLIDE_MS: u32 = 250;

#[derive(Default)]
struct Folding {
    host: Host,
    /// The channel list is pinned now, as `pane_fold` last said.
    channels_pinned: bool,
}

/// One pane's fold as the settings say it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ask {
    pub on: bool,
    pub open_ms: u32,
    pub close_ms: u32,
    pub shadow: bool,
    pub pin_button: bool,
    pub animate: bool,
    pub pinned: bool,
    /// The channel list's sliver marks: unread, voice, the server's icon.
    pub sliver: Option<(bool, bool, bool)>,
}

/// What `ui.fold_panes` is asked for one pane: `None` when it doesn't fold.
pub fn fold(ask: Ask) -> Option<Value> {
    if !ask.on {
        return None;
    }
    let mut fold = json!({
        "open_ms": ask.open_ms.min(1000),
        "close_ms": ask.close_ms.min(1500),
        "shadow": ask.shadow,
        "pin_button": ask.pin_button,
        "animate_ms": if ask.animate { SLIDE_MS } else { 0 },
        "pinned": ask.pinned,
    });
    if let Some((unread, voice, server_icon)) = ask.sliver {
        fold["sliver"] = json!({ "unread": unread, "voice": voice, "server_icon": server_icon });
    }
    Some(fold)
}

impl Folding {
    fn flag(&self, key: &str) -> bool {
        self.host.boolean(key)
    }

    fn millis(&self, key: &str) -> u32 {
        self.host.integer(key).clamp(0, 1500) as u32
    }

    fn pinned(&self, key: &str) -> bool {
        self.host.get::<bool>(key).unwrap_or(false)
    }

    /// Asks Yapfast to fold the panes as the settings say, with the pins kept.
    fn apply(&mut self) {
        let common = |this: &Self, on: &str, pin: &str, sliver: Option<(bool, bool, bool)>| {
            fold(Ask {
                on: this.flag(on),
                open_ms: this.millis("unroll_delay"),
                close_ms: this.millis("fold_delay"),
                shadow: this.flag("unrolled_shadow"),
                pin_button: this.flag("pin_button"),
                animate: this.flag("animations"),
                pinned: this.pinned(pin),
                sliver,
            })
        };
        let sidebar = common(
            self,
            "fold_channels",
            PIN_CHANNELS,
            Some((self.flag("folded_unread"), self.flag("folded_voice"), self.flag("folded_server"))),
        );
        let members = common(self, "fold_members", PIN_MEMBERS, None);
        self.channels_pinned = sidebar.is_some() && self.pinned(PIN_CHANNELS);
        let answer = yapfast_pdk::call::send(method::UI_FOLD_PANES, json!({ "sidebar": sidebar, "members": members }));
        // A theme that keeps a pane as it is says so; the other folds.
        if let Ok(yapfast_pdk::call::HostReturn::Ok(answered)) = answer
            && let Some(refused) = answered.get("refused")
        {
            yapfast_pdk::log::info(format!("the theme keeps these panes from folding: {refused}"));
        }
    }

    /// The person unrolled, folded, pinned or unpinned a pane: the pin is kept
    /// for the next start.
    fn pane_folded(&mut self, payload: &Value) {
        let pinned = payload["pinned"].as_bool().unwrap_or(false);
        let key = match payload["pane"].as_str() {
            Some("sidebar") => {
                self.channels_pinned = pinned;
                PIN_CHANNELS
            }
            Some("members") => PIN_MEMBERS,
            _ => return,
        };
        if self.pinned(key) != pinned {
            self.host.put(key, &pinned);
        }
    }

    /// Ctrl+Shift+B: pins or unpins the channel list while it folds.
    fn toggle_channels(&mut self) {
        if !self.flag("fold_channels") {
            return;
        }
        let pinned = !self.channels_pinned;
        let _ = yapfast_pdk::ui::pin_pane("sidebar", pinned);
    }
}

impl Plugin for Folding {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        kit::form::show(None, SECTIONS);
        self.apply();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.apply();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if matches!(event.kind(), EventKind::Other(name) if name == "pane_fold") {
            self.pane_folded(event.payload());
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Keybind { action } = input
            && action == "pin_channels"
        {
            self.toggle_channels();
        }
    }
}

yapfast_plugin!(Folding);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pane_off_isnt_asked_and_one_on_carries_the_settings() {
        assert_eq!(fold(Ask { on: false, ..Ask::default() }), None);
        let asked = fold(Ask {
            on: true,
            open_ms: 120,
            close_ms: 300,
            shadow: false,
            pin_button: true,
            animate: false,
            pinned: true,
            sliver: Some((true, false, true)),
        })
        .unwrap();
        assert_eq!(asked["open_ms"], 120);
        assert_eq!(asked["close_ms"], 300);
        assert_eq!(asked["shadow"], false);
        assert_eq!(asked["animate_ms"], 0, "Extra animations off snaps");
        assert_eq!(asked["pinned"], true);
        assert_eq!(asked["sliver"], json!({ "unread": true, "voice": false, "server_icon": true }));
        let long = fold(Ask { on: true, open_ms: 5000, close_ms: 9000, ..Ask::default() }).unwrap();
        assert_eq!((long["open_ms"].clone(), long["close_ms"].clone()), (json!(1000), json!(1500)));
    }

    #[test]
    fn every_setting_has_a_section() {
        assert!(kit::form::missing(MANIFEST, SECTIONS).is_empty(), "{:?}", kit::form::missing(MANIFEST, SECTIONS));
    }
}
