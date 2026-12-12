//! Picker: Emoji: hides emoji you can't use, can limit the `:` suggestions to
//! Unicode's or the open server's emoji, and puts your favourites first.
//!
//! Re-implemented from the behaviour of BetterDiscord's HideDisabledEmojis
//! (Zerebos), Vencord's NoServerEmojis (UlyssesZhan) and FavoriteEmojiFirst
//! (Aria, Ven); no code of them is used. Yapfast has the options itself
//! (`ui.picker_options`): this plugin only says which ones the person wants. A
//! choice that is Yapfast's own way is left unset, so it does not take the
//! field from another plugin.

use kit::Host;
use kit::picker::{PickerOptions, Suggest};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct PickerEmoji {
    host: Host,
}

/// What the three settings ask of the picker; `{}` when Yapfast's ways stay.
pub fn options(hide_unavailable: bool, shown_emojis: &str, favourites_first: bool) -> PickerOptions {
    let mut options = PickerOptions::new();
    if hide_unavailable {
        options = options.hide_unavailable(true);
    }
    match shown_emojis {
        "onlyUnicode" => options = options.suggest(Suggest::Unicode),
        "currentServer" => options = options.suggest(Suggest::Here),
        _ => {}
    }
    if favourites_first {
        options = options.favourites_first(true);
    }
    options
}

impl PickerEmoji {
    fn apply(&self) {
        // A refused call is quiet: the picker simply stays as Yapfast has it.
        options(
            self.host.boolean("hide_unavailable"),
            &self.host.string("shown_emojis"),
            self.host.boolean("favourites_first"),
        )
        .send();
    }
}

impl Plugin for PickerEmoji {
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

yapfast_plugin!(PickerEmoji);

#[cfg(test)]
mod tests {
    use super::options;
    use yapfast_pdk::json::{self, Value, json};

    fn payload(hide: bool, shown: &str, fav: bool) -> Value {
        json::to_value(options(hide, shown, fav)).unwrap()
    }

    #[test]
    fn manifest_parses() {
        let manifest: Value = json::from_str(super::MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
    }

    #[test]
    fn each_choice_sets_its_own_field() {
        assert_eq!(payload(true, "onlyUnicode", true), json!({ "hide_unavailable": true, "suggest": "unicode", "favourites_first": true }));
        assert_eq!(payload(false, "currentServer", false), json!({ "suggest": "here" }));
        assert_eq!(payload(true, "all", false), json!({ "hide_unavailable": true }));
        assert_eq!(payload(false, "all", true), json!({ "favourites_first": true }));
        assert_eq!(payload(false, "all", false), json!({}));
        assert_eq!(payload(false, "junk", false), json!({}));
    }
}
