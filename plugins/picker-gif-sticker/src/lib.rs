//! Picker: GIFs and Stickers: a picked GIF or sticker goes into the message
//! box as a link, and the GIF tab opens on the favourites.
//!
//! Re-implemented from the behaviour of Vencord's GifPaste, StickerPaste and
//! BetterGifPicker (GPL-3.0); no code of them is used. Yapfast has the
//! options itself (`ui.picker_options`): this plugin only says which ones the
//! person wants. A choice that is Yapfast's own way (send, trending) is left
//! unset, so it does not take the field from another plugin.

use kit::Host;
use kit::picker::{Pick, PickerOptions};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct PickerGifSticker {
    host: Host,
}

/// What the three settings ask of the picker; `{}` when Yapfast's ways stay.
pub fn options(gif_pick: &str, sticker_pick: &str, gif_tab: &str) -> PickerOptions {
    let mut options = PickerOptions::new();
    if gif_pick == "insert" {
        options = options.gif_pick(Pick::Insert);
    }
    if sticker_pick == "insert" {
        options = options.sticker_pick(Pick::Insert);
    }
    if gif_tab == "favourites" {
        options = options.gif_tab_favourites(true);
    }
    options
}

impl PickerGifSticker {
    fn apply(&self) {
        // A refused call is quiet: the picker simply stays as Yapfast has it.
        options(&self.host.string("gif_pick"), &self.host.string("sticker_pick"), &self.host.string("gif_tab")).send();
    }
}

impl Plugin for PickerGifSticker {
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

yapfast_plugin!(PickerGifSticker);

#[cfg(test)]
mod tests {
    use super::options;
    use yapfast_pdk::json::{self, Value, json};

    fn payload(gif: &str, sticker: &str, tab: &str) -> Value {
        json::to_value(options(gif, sticker, tab)).unwrap()
    }

    #[test]
    fn manifest_parses() {
        let manifest: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn each_choice_sets_its_own_field() {
        assert_eq!(payload("insert", "insert", "favourites"), json!({ "gif_pick": "insert", "sticker_pick": "insert", "gif_tab": "favourites" }));
        assert_eq!(payload("insert", "send", "trending"), json!({ "gif_pick": "insert" }));
        assert_eq!(payload("send", "insert", "trending"), json!({ "sticker_pick": "insert" }));
        assert_eq!(payload("send", "send", "favourites"), json!({ "gif_tab": "favourites" }));
    }

    #[test]
    fn yapfasts_own_ways_leave_every_field_unset() {
        assert_eq!(payload("send", "send", "trending"), json!({}));
        assert_eq!(payload("", "", ""), json!({}));
    }
}
