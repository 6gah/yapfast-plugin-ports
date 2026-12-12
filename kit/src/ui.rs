//! Widget trees, as `interface.md` describes them, built as JSON.
//!
//! A tree is rows of cells. These builders write the shapes the window draws,
//! so a port says `row([text("hi"), button("go", "Go")])` and never spells
//! the JSON by hand.

use yapfast_pdk::json::{Value, json};
use yapfast_pdk::wire::method;

/// A whole tree.
pub fn tree(rows: impl IntoIterator<Item = Value>) -> Value {
    json!({ "rows": rows.into_iter().collect::<Vec<_>>() })
}

/// One row of cells, side by side while they fit.
pub fn row(cells: impl IntoIterator<Item = Value>) -> Value {
    json!({ "cells": cells.into_iter().collect::<Vec<_>>() })
}

fn cell(kind: &str, text: &str) -> Value {
    json!({ "kind": kind, "text": clip(text, 4000) })
}

/// Markdown text.
pub fn text(text: &str) -> Value {
    cell("text", text)
}

/// Quieter markdown text.
pub fn muted(text: &str) -> Value {
    cell("muted", text)
}

pub fn heading(text: &str) -> Value {
    cell("heading", text)
}

/// Monospaced text on the sunken ground.
pub fn code(text: &str) -> Value {
    cell("code", text)
}

/// A small mark: `normal`, `muted`, `accent`, `success`, `warning` or `danger`.
pub fn badge(text: &str, tone: &str) -> Value {
    json!({ "kind": "badge", "text": clip(text, 64), "tone": tone })
}

pub fn button(id: &str, text: &str) -> Value {
    json!({ "kind": "button", "id": id, "text": clip(text, 64) })
}

/// A button drawn as one of Yapfast's icons, its text the tooltip.
pub fn icon_button(id: &str, icon: &str, text: &str) -> Value {
    json!({ "kind": "button", "id": id, "icon": icon, "text": clip(text, 64), "tooltip": clip(text, 256) })
}

/// A button wearing a picture before its words, 16 px once it has come (a
/// service's logo; `src` an `https://` address or the plugin's own asset).
pub fn button_logo(id: &str, text: &str, src: &str) -> Value {
    let mut cell = button(id, text);
    cell["src"] = json!(src);
    cell
}

pub fn link(id: &str, text: &str) -> Value {
    json!({ "kind": "link", "id": id, "text": clip(text, 64) })
}

/// A picture: `asset:<path in the package>.png` (or jpg, gif, webp), or an
/// `https://` address on a listed host.
pub fn image(src: &str, alt: &str) -> Value {
    json!({ "kind": "image", "src": src, "text": clip(alt, 200) })
}

pub fn toggle(id: &str, text: &str, checked: bool) -> Value {
    json!({ "kind": "toggle", "id": id, "text": clip(text, 64), "checked": checked })
}

pub fn input(id: &str, placeholder: &str, value: &str) -> Value {
    json!({ "kind": "input", "id": id, "text": clip(placeholder, 64), "value": value })
}

pub fn textarea(id: &str, label: &str, value: &str) -> Value {
    json!({ "kind": "textarea", "id": id, "text": clip(label, 64), "value": value })
}

pub fn dropdown(id: &str, label: &str, options: &[&str], value: &str) -> Value {
    json!({ "kind": "dropdown", "id": id, "text": clip(label, 64), "options": options, "value": value })
}

/// A bar, its label over it. Yapfast reads a bar's `value` as text, so it is
/// written as one here.
pub fn progress(text: &str, value: f64, min: f64, max: f64, tone: &str) -> Value {
    json!({ "kind": "progress", "text": clip(text, 200), "value": number_text(value), "min": min, "max": max, "tone": tone })
}

/// The kit's slider, showing the plugin's own number.
pub fn slider(id: &str, text: &str, value: f64, min: f64, max: f64) -> Value {
    json!({ "kind": "slider", "id": id, "text": clip(text, 64), "value": number_text(value), "min": min, "max": max })
}

/// A number field with − and + beside it.
pub fn number(id: &str, text: &str, value: f64, min: f64, max: f64, step: f64) -> Value {
    json!({ "kind": "number", "id": id, "text": clip(text, 64), "value": number_text(value), "min": min, "max": max, "step": step })
}

/// Eight dots turning, beside its label.
pub fn spinner(text: &str) -> Value {
    json!({ "kind": "spinner", "text": clip(text, 200) })
}

/// The manifest's settings form, those keys (every shown one when empty):
/// drawn only as a top-level row of the plugin's own settings page.
pub fn settings_form(keys: &[&str]) -> Value {
    json!({ "kind": "settings_form", "options": keys })
}

/// A colour field as Yapfast draws one: its swatch, the `#rrggbb` code and a
/// row of colours to pick. It reports each keystroke (`#a`, `#ab`…) and a
/// picked swatch; read a value with [`hex_colour`], which takes only a whole
/// colour. A value it can't read starts empty.
pub fn color(id: &str, value: &str) -> Value {
    json!({ "kind": "color", "id": id, "value": hex_colour(value).unwrap_or_default() })
}

/// A setting's row with a colour field at its end: [`setting`] over [`color`].
pub fn color_setting(label: &str, description: &str, id: &str, value: &str) -> Value {
    setting(label, description, color(id, value))
}

/// `#rgb` or `#rrggbb` (either case, spaces round it) as `#rrggbb`; `None`
/// for anything else, as a half-typed code.
pub fn hex_colour(text: &str) -> Option<String> {
    let digits = text.trim().strip_prefix('#')?;
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    crate::text::colour(text).map(|rgb| format!("#{rgb:06x}"))
}

/// The same cell, greyed out and not pressable when `enabled` is false.
pub fn enabled(mut cell: Value, enabled: bool) -> Value {
    cell["enabled"] = Value::Bool(enabled);
    cell
}

/// A whole number without a trailing `.0`, anything else as written.
fn number_text(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 9e15 { format!("{}", value as i64) } else { value.to_string() }
}

pub fn list(items: impl IntoIterator<Item = String>, ordered: bool) -> Value {
    json!({ "kind": "list", "items": items.into_iter().collect::<Vec<_>>(), "ordered": ordered })
}

pub fn table(header: &[&str], rows: Vec<Vec<String>>) -> Value {
    json!({ "kind": "table", "header": header, "table": rows })
}

pub fn grid(columns: u8, cells: impl IntoIterator<Item = Value>) -> Value {
    json!({ "kind": "grid", "columns": columns.clamp(1, 8), "cells": cells.into_iter().collect::<Vec<_>>() })
}

pub fn section(id: &str, text: &str, collapsed: bool, rows: impl IntoIterator<Item = Value>) -> Value {
    json!({ "kind": "section", "id": id, "text": clip(text, 64), "collapsed": collapsed,
            "rows": rows.into_iter().collect::<Vec<_>>() })
}

pub fn divider() -> Value {
    json!({ "kind": "divider" })
}

pub fn spacer() -> Value {
    json!({ "kind": "spacer" })
}

/// The same cell with a tooltip.
pub fn tip(mut cell: Value, tooltip: &str) -> Value {
    cell["tooltip"] = Value::String(clip(tooltip, 256));
    cell
}

/// A colour shown, not chosen: a small square of `colour` with `text` beside
/// it, as a role's dot. A code that isn't a colour (`#rgb`, `#rrggbb`,
/// `#rrggbbaa`) is left out, as Yapfast leaves it, and the square goes empty.
pub fn swatch(colour: &str, text: &str) -> Value {
    json!({ "kind": "swatch", "colour": crate::own_colour(colour).unwrap_or_default(), "text": clip(text, 200) })
}

/// The same cell in a colour of its own in place of its tone's ink, on the
/// cells that draw words or a badge: `coloured(badge("Mod", "accent"),
/// "#eb7396")`, or `.colour("#eb7396")` with [`Colour`] in scope. A code that
/// isn't a colour changes nothing.
pub fn coloured(mut cell: Value, colour: &str) -> Value {
    if let Some(code) = crate::own_colour(colour) {
        cell["colour"] = Value::String(code);
    }
    cell
}

/// `.colour("#eb7396")` on any cell builder's answer: `ui::badge("Mod",
/// "accent").colour("#eb7396")` (`use kit::ui::Colour;`).
pub trait Colour {
    fn colour(self, colour: &str) -> Value;
}

impl Colour for Value {
    fn colour(self, colour: &str) -> Value {
        coloured(self, colour)
    }
}

// ---- Building blocks in Yapfast's own style (see STYLE.md in the ports'
// design notes). A port that builds its pages from these looks like
// Settings' own pages without thinking about sizes or order.

/// A button of a kind: `primary` (the screen's main action, one per view),
/// `secondary` (the neutral face), `danger` (destroys something), `ghost`
/// (no face until pointed at), `link` (the accent's words) or `success`.
pub fn button_kind(id: &str, text: &str, kind: &str) -> Value {
    json!({ "kind": "button", "id": id, "text": clip(text, 64), "variant": kind })
}

/// The screen's main action, in the accent.
pub fn primary(id: &str, text: &str) -> Value {
    button_kind(id, text, "primary")
}

/// The neutral button: Cancel, Edit, Copy.
pub fn secondary(id: &str, text: &str) -> Value {
    button_kind(id, text, "secondary")
}

/// A button that destroys something: Delete, Remove all, Clear.
pub fn danger(id: &str, text: &str) -> Value {
    button_kind(id, text, "danger")
}

/// A quiet button with no face until it is pointed at: a row's Remove.
pub fn ghost(id: &str, text: &str) -> Value {
    button_kind(id, text, "ghost")
}

/// A button drawn as the accent's words.
pub fn link_button(id: &str, text: &str) -> Value {
    button_kind(id, text, "link")
}

/// The same button, 28 px tall with smaller text: in a row, a list, a toolbar.
pub fn small(mut cell: Value) -> Value {
    cell["small"] = Value::Bool(true);
    cell
}

/// The same cell, pushed to its row's end (with any other end cell after it).
pub fn at_end(mut cell: Value) -> Value {
    cell["end"] = Value::Bool(true);
    cell
}

/// A group's heading, as Settings' THEME or PROFILES: small bold capitals in
/// the muted ink. Write it in sentence case; Yapfast draws it in capitals.
pub fn caption(text: &str) -> Value {
    cell("caption", text)
}

/// A dialog's or page's title: larger and bold.
pub fn title(text: &str) -> Value {
    cell("title", text)
}

/// A setting's row: its label (15 px) with what it does under it (13 px,
/// muted) at the start, and `control` at the row's end.
pub fn setting(label: &str, description: &str, control: Value) -> Value {
    setting_with(label, description, [control])
}

/// [`setting`] with several controls at its end, in order.
pub fn setting_with(label: &str, description: &str, controls: impl IntoIterator<Item = Value>) -> Value {
    json!({ "kind": "setting", "text": clip(label, 200), "description": clip(description, 600),
            "cells": controls.into_iter().collect::<Vec<_>>() })
}

/// A switch as Settings draws one: the label, what it does under it, and the
/// toggle at the end; a click anywhere on the row flips it.
pub fn switch(id: &str, label: &str, description: &str, on: bool) -> Value {
    json!({ "kind": "toggle", "id": id, "text": clip(label, 200), "description": clip(description, 600), "checked": on })
}

/// A drop-down whose options each show a picture before their name (a
/// server's icon, a person's avatar): `options` are `(name, picture)`, the
/// picture an `https://` CDN address or `asset:` path, or empty for none.
pub fn picker_with_icons(id: &str, label: &str, options: &[(String, String)], value: &str) -> Value {
    let names: Vec<&str> = options.iter().map(|(name, _)| name.as_str()).collect();
    let icons: Vec<&str> = options.iter().map(|(_, icon)| icon.as_str()).collect();
    json!({ "kind": "dropdown", "id": id, "text": clip(label, 64), "options": names, "icons": icons, "value": value })
}

/// A row of a few choices, one chosen, as Settings' text size: for two to
/// four short options that are all worth seeing at once.
pub fn segmented(id: &str, options: &[&str], value: &str) -> Value {
    json!({ "kind": "segmented", "id": id, "options": options, "value": value })
}

/// One row of a list: a picture (an avatar, a server's icon; empty for
/// none), its name, a muted line under it (empty for none) and its actions at
/// the row's end. `round` draws the picture as a circle, as an avatar is.
pub fn list_row(picture: &str, name: &str, sub: &str, round: bool, actions: impl IntoIterator<Item = Value>) -> Value {
    let mut row = json!({ "kind": "item", "src": picture, "text": clip(name, 200), "description": clip(sub, 400),
                          "cells": actions.into_iter().collect::<Vec<_>>() });
    if round {
        row["round"] = Value::Bool(true);
    }
    row
}

/// [`list_row`] that is itself pressed (reporting `id`), with no actions.
pub fn list_choice(id: &str, picture: &str, name: &str, sub: &str, round: bool, selected: bool) -> Value {
    let mut row = list_row(picture, name, sub, round, []);
    row["id"] = json!(id);
    row["selected"] = Value::Bool(selected);
    row
}

/// What a list or page shows with nothing in it: one of Yapfast's icons (or
/// none), what isn't there, and what to do about it.
pub fn empty_state(icon: &str, title: &str, description: &str) -> Value {
    json!({ "kind": "empty", "icon": icon, "text": clip(title, 200), "description": clip(description, 600) })
}

/// Rows grouped under a caption: Settings' THEME and its rows.
pub fn group(caption_text: &str, rows: impl IntoIterator<Item = Value>) -> Vec<Value> {
    let mut all = vec![row([caption(caption_text)])];
    all.extend(rows);
    all
}

/// A card: its cells stacked on the raised ground.
pub fn card(cells: impl IntoIterator<Item = Value>) -> Value {
    json!({ "framed": true, "cells": [grid(1, cells)] })
}

/// A dialog's buttons, at its end as Yapfast's own: the dismissing one first
/// (ghost: plain words, as Yapfast's own Cancel), then the confirming one (`kind`: primary or danger).
pub fn dialog_buttons(cancel: Option<(&str, &str)>, confirm: (&str, &str), kind: &str) -> Value {
    let mut cells = Vec::new();
    if let Some((id, text)) = cancel {
        cells.push(at_end(ghost(id, text)));
    }
    cells.push(at_end(button_kind(confirm.0, confirm.1, kind)));
    row(cells)
}

/// A row of buttons at the end of a dialog or card, in the order given.
pub fn end_buttons(buttons: impl IntoIterator<Item = Value>) -> Value {
    row(buttons.into_iter().map(at_end))
}

// ---- Round 13: Yapfast's own icons on more cells, badge faces, the embed
// card under a message, the link tone, full-width controls.

/// Every icon a cell, a badge, a toast, a menu row or a header button may
/// name (`ui::ICONS` at plugins-next3 round 13). A name not here is left out
/// by Yapfast (a button draws its words instead).
pub const ICONS: [&str; 70] = [
    "previous", "play", "shuffle", "repeat", "repeat-one", "pause", "next", "stop", "volume", "volume-off",
    "music", "star", "bell", "pin", "link", "download", "refresh", "search", "settings", "inbox", "users", "user",
    "message", "image", "clock", "eye", "eye-off", "shield", "file", "sticker", "gif", "trash", "copy", "pencil",
    "plus", "check", "close", "mic", "hash", "palette", "history", "ban", "at", "calendar", "globe", "smile",
    "forward", "bell-off", "pin-off", "folder", "headphones", "mic-off", "crown", "gamepad", "lock", "reply",
    "translate", "bold", "italic", "strikethrough", "code", "pencil-off", "text-case", "bot", "sparkles",
    "chevron-left", "chevron-right", "id", "external", "chain",
];

/// Whether Yapfast has an icon by that name.
pub fn is_icon(name: &str) -> bool {
    ICONS.contains(&name)
}

/// The same cell led by one of Yapfast's icons: a `text`, `muted` or
/// `heading` cell (16 px before its words, in their tone), a `badge` (before
/// its words), a `tile` with no `src`, a `button` (drawn as the icon, its words
/// the tooltip), an `empty` state. A name Yapfast doesn't have changes nothing.
pub fn with_icon(mut cell: Value, icon: &str) -> Value {
    if is_icon(icon) {
        cell["icon"] = Value::String(icon.to_owned());
    }
    cell
}

/// One of Yapfast's icons alone, 16 px in the secondary ink (`tone` other
/// than `normal`, or `.colour(..)`, for another): an `icon` cell with no `src`.
pub fn glyph(icon: &str, tone: &str) -> Value {
    with_icon(json!({ "kind": "icon", "text": "", "tone": cell_tone(tone) }), icon)
}

/// [`glyph`] at `size` px.
pub fn glyph_sized(icon: &str, tone: &str, size: u32) -> Value {
    let mut cell = glyph(icon, tone);
    cell["width"] = json!(size.clamp(8, 64));
    cell
}

/// Words led by an icon, as a row's label with its glyph: `icon_text("clock", "Voice time")`.
pub fn icon_text(icon: &str, words: &str) -> Value {
    with_icon(text(words), icon)
}

/// [`icon_text`] in the muted ink.
pub fn icon_muted(icon: &str, words: &str) -> Value {
    with_icon(muted(words), icon)
}

/// The same cell in another tone: `normal`, `muted`, `accent`, `success`,
/// `warning`, `danger` or `link` (a link's ink, as an embed's title). Any
/// other word becomes `normal`.
pub fn toned(mut cell: Value, tone: &str) -> Value {
    cell["tone"] = Value::String(cell_tone(tone).to_owned());
    cell
}

/// The tones a widget tree's cell takes (round 13 added `link`).
pub const CELL_TONES: [&str; 7] = ["normal", "muted", "accent", "success", "warning", "danger", "link"];

fn cell_tone(tone: &str) -> &str {
    if CELL_TONES.contains(&tone) { tone } else { "normal" }
}

/// A badge cell drawn as the APP tag (its tone's or colour's ground, white or
/// black words): what a coloured tone draws anyway, made sure of.
pub fn solid_badge(words: &str, tone: &str) -> Value {
    button_face(badge(words, tone), "primary")
}

/// A badge cell drawn as its words alone in its tone or colour, as the time
/// after a name.
pub fn plain_badge(words: &str, tone: &str) -> Value {
    button_face(badge(words, tone), "ghost")
}

/// A badge cell of one icon alone, `tooltip` on hover, as a role's icon
/// beside a name.
pub fn icon_badge(icon: &str, tooltip: &str, tone: &str) -> Value {
    let cell = with_icon(json!({ "kind": "badge", "text": "", "tone": cell_tone(tone) }), icon);
    if tooltip.trim().is_empty() { cell } else { tip(cell, tooltip) }
}

fn button_face(mut cell: Value, variant: &str) -> Value {
    cell["variant"] = Value::String(variant.to_owned());
    cell
}

/// A picker's choice drawn as one of Yapfast's icons over its label, in a
/// tile `width` px wide (96 when 0), lit while `selected`; pressed, it reports `id`.
pub fn icon_tile(id: &str, icon: &str, label: &str, width: u32, selected: bool) -> Value {
    let mut cell = with_icon(json!({ "kind": "tile", "id": id, "text": clip(label, 64), "selected": selected }), icon);
    if width > 0 {
        cell["width"] = json!(width);
    }
    cell
}

/// The same drop-down or slider (or progress bar) as wide as its row, on a
/// line of its own; 200 px otherwise.
pub fn fill(mut cell: Value) -> Value {
    cell["fill"] = Value::Bool(true);
    cell
}

/// Yapfast's own embed card under a message (a link's or a bot's embed):
/// its cells stacked, the bar at its left in `colour` (`#rgb`/`#rrggbb`; the
/// card's own grey when it isn't one), at most 432 px wide. Elsewhere it is
/// a framed row, as [`card`] is. Lead with [`embed_title`] for the link-ink title.
pub fn embed(colour: &str, cells: impl IntoIterator<Item = Value>) -> Value {
    let mut row = card(cells);
    if let Some(code) = crate::own_colour(colour) {
        row["colour"] = Value::String(code);
    }
    row
}

/// An embed's title in a link's ink: a heading, `link` tone.
pub fn embed_title(words: &str) -> Value {
    toned(heading(words), "link")
}

/// A row of a `menu.message` / `menu.user` slot drawing: `label` with the
/// icon beside it (the Plugins glyph when `icon` is empty or unknown).
pub fn menu_button(id: &str, label: &str, icon: &str) -> Value {
    with_icon(button(id, label), icon)
}

/// A menu slot's danger row (Delete, Remove), in the danger ink.
pub fn menu_danger(id: &str, label: &str, icon: &str) -> Value {
    with_icon(danger(id, label), icon)
}

/// A menu slot's check row (round 13): its label with a checkbox at its
/// end; choosing it reports the new state as a toggle does.
pub fn menu_toggle(id: &str, label: &str, checked: bool) -> Value {
    toggle(id, label, checked)
}

/// [`toast`] led by one of Yapfast's icons in place of the notice mark.
pub fn toast_icon(words: &str, icon: &str) {
    toast_full(words, icon, None, "");
}

/// [`toast_with`] led by an icon: a click opens `room` (when given) and hands
/// the plugin `{ "kind": "clicked", "from": "toast", "id": id }`. Empty
/// `icon`/`id` and `None` leave those out.
pub fn toast_full(words: &str, icon: &str, room: Option<&str>, id: &str) {
    crate::post(method::UI_TOAST, toast_payload(words, icon, room, id));
}

fn toast_payload(words: &str, icon: &str, room: Option<&str>, id: &str) -> Value {
    let mut payload = json!({ "text": clip(words, 400) });
    if is_icon(icon) {
        payload["icon"] = json!(icon);
    }
    if !id.is_empty() {
        payload["id"] = json!(id);
    }
    if let Some(room) = room.filter(|room| !room.is_empty()) {
        payload["room"] = json!(room);
    }
    payload
}

/// [`notice`] led by one of Yapfast's icons in place of the notice mark.
pub fn notice_icon(markdown: &str, icon: &str) {
    crate::post(method::UI_NOTICE, notice_payload(markdown, icon));
}

fn notice_payload(markdown: &str, icon: &str) -> Value {
    let mut payload = json!({ "text": clip(markdown, 2000) });
    if is_icon(icon) {
        payload["icon"] = json!(icon);
    }
    payload
}

/// At most `most` characters, cut on a character boundary with an ellipsis.
pub fn clip(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(most.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

// Drawing is posted: nothing a port does waits on its answer, and the
// parent checks the tree and shows a refusal on the plugin's page.

/// Draws `tree` in `slot`.
pub fn set_slot(slot: &str, tree: Value) {
    crate::post(method::UI_SET_SLOT, json!({ "slot": slot, "tree": tree }));
}

/// Draws `tree` in `slot` as one of the manifest's named parts.
pub fn set_part(slot: &str, part: &str, tree: Value) {
    crate::post(method::UI_SET_SLOT, json!({ "slot": slot, "part": part, "tree": tree }));
}

pub fn clear_slot(slot: &str) {
    crate::post(method::UI_CLEAR_SLOT, json!({ "slot": slot }));
}

/// Draws `tree` in a profile slot (`profile.badges` or `profile.section`) for
/// `person` alone, as a `profile_open` event named them. Each person keeps
/// their own drawing (the last 32), beside the one for everyone else.
pub fn set_slot_for(slot: &str, person: &str, tree: Value) {
    crate::post(method::UI_SET_SLOT, json!({ "slot": slot, "person": person, "tree": tree }));
}

/// Takes `person`'s drawing out of a profile slot.
pub fn clear_slot_for(slot: &str, person: &str) {
    crate::post(method::UI_CLEAR_SLOT, json!({ "slot": slot, "person": person }));
}

/// A person's full profile, as a click on their name opens it, optionally in
/// a server. Behind a click only: the answer is `Denied` otherwise.
pub fn open_profile(person: &str, server: Option<&str>) -> yapfast_pdk::call::HostReturn {
    let mut payload = json!({ "person": person });
    if let Some(server) = server.filter(|server| !server.is_empty()) {
        payload["server"] = json!(server);
    }
    answer(method::UI_OPEN_PROFILE, payload)
}

/// A role in its server's settings. Behind a click only.
pub fn open_role_settings(server: &str, role: &str) -> yapfast_pdk::call::HostReturn {
    answer(method::UI_OPEN_ROLE_SETTINGS, json!({ "server": server, "role": role }))
}

/// A modal over the window, with Dismiss.
pub fn dialog(tree: Value) {
    crate::post(method::UI_OPEN_DIALOG, json!({ "tree": tree }));
}

/// A modal about `subject` (the message or person a menu row asked about),
/// which its widgets' inputs name.
pub fn dialog_about(subject: &str, tree: Value) {
    crate::post(method::UI_OPEN_DIALOG, json!({ "tree": tree, "subject": subject }));
}

/// A short line at the bottom right, gone after a few seconds.
pub fn toast(text: &str) {
    crate::post(method::UI_TOAST, json!({ "text": clip(text, 400) }));
}

/// A toast a click acts on: it opens `room` (when given) and hands the plugin
/// `{ "kind": "clicked", "from": "toast", "id": id }`, the person's gesture.
pub fn toast_with(text: &str, room: Option<&str>, id: &str) {
    let mut payload = json!({ "text": clip(text, 400), "id": id });
    if let Some(room) = room {
        payload["room"] = json!(room);
    }
    crate::post(method::UI_TOAST, payload);
}

/// A toast as host-next draws one: a card of its own floating in a corner of
/// the window, several stacking, each going on its own after the person's
/// chosen time. `Toast::new("words").title("Ann").from("Server > #chat")
/// .person(id).room(room).message(msg).id("open").show()`.
///
/// `title` is bold over the words, `from` small and muted between (a toast
/// that names a `room` and has no `from` says where that is), `avatar` (an
/// `https://` address or the plugin's own asset) or `person` (an id: their
/// avatar and, with no title, their name) the round picture, `icon` one of
/// Yapfast's icons in its place. A click (with a `room` or an `id`) opens
/// `room` at `message` and hands the plugin
/// `{ "kind": "clicked", "from": "toast", "id": id }`. A `key` of a toast
/// still showing changes that one in place; `sticky` stays until closed;
/// `timeout_ms` (at most a minute) replaces the person's time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Toast {
    text: String,
    title: String,
    from: String,
    avatar: String,
    person: String,
    icon: String,
    room: String,
    message: String,
    id: String,
    key: String,
    timeout_ms: Option<u64>,
    sticky: bool,
}

impl Toast {
    /// The most a toast's own `timeout_ms` may be: a minute.
    pub const LONGEST_MS: u64 = 60_000;

    pub fn new(text: &str) -> Self {
        Toast { text: text.to_owned(), ..Toast::default() }
    }

    pub fn title(mut self, title: &str) -> Self {
        self.title = title.to_owned();
        self
    }

    pub fn from(mut self, from: &str) -> Self {
        self.from = from.to_owned();
        self
    }

    pub fn avatar(mut self, avatar: &str) -> Self {
        self.avatar = avatar.to_owned();
        self
    }

    pub fn person(mut self, person: &str) -> Self {
        self.person = person.to_owned();
        self
    }

    /// One of Yapfast's icons; an unknown name is left out.
    pub fn icon(mut self, icon: &str) -> Self {
        self.icon = icon.to_owned();
        self
    }

    pub fn room(mut self, room: &str) -> Self {
        self.room = room.to_owned();
        self
    }

    /// The message in the `room` a click jumps to (ignored without a room).
    pub fn message(mut self, message: &str) -> Self {
        self.message = message.to_owned();
        self
    }

    /// What the plugin's `clicked` input carries.
    pub fn id(mut self, id: &str) -> Self {
        self.id = id.to_owned();
        self
    }

    /// The toast's own name: a toast with the key of one still showing
    /// changes that one rather than adding another.
    pub fn key(mut self, key: &str) -> Self {
        self.key = key.to_owned();
        self
    }

    /// How long it shows, in milliseconds, in place of the person's choice;
    /// clipped to a minute.
    pub fn timeout_ms(mut self, ms: u64) -> Self {
        self.timeout_ms = Some(ms.min(Self::LONGEST_MS));
        self
    }

    /// Stays until the person closes it (or `clear_slot("toast")`).
    pub fn sticky(mut self) -> Self {
        self.sticky = true;
        self
    }

    /// The `ui.toast` payload, every empty part left out.
    pub fn payload(&self) -> Value {
        let mut payload = json!({ "text": clip(&self.text, 400) });
        for (name, value, most) in [
            ("title", &self.title, 120),
            ("from", &self.from, 160),
            ("avatar", &self.avatar, 2048),
            ("person", &self.person, 64),
            ("room", &self.room, 200),
            ("id", &self.id, 200),
            ("key", &self.key, 128),
        ] {
            if !value.trim().is_empty() {
                payload[name] = json!(clip(value, most));
            }
        }
        if is_icon(&self.icon) {
            payload["icon"] = json!(self.icon);
        }
        if !self.message.is_empty() && !self.room.is_empty() {
            payload["message"] = json!(self.message);
        }
        if let Some(ms) = self.timeout_ms {
            payload["timeout_ms"] = json!(ms);
        }
        if self.sticky {
            payload["sticky"] = json!(true);
        }
        payload
    }

    /// Show it (posted: nothing waits on the answer).
    pub fn show(&self) {
        crate::post(method::UI_TOAST, self.payload());
    }
}

/// A markdown line in the conversation's banner.
pub fn notice(text: &str) {
    crate::post(method::UI_NOTICE, json!({ "text": clip(text, 2000) }));
}

/// A call whose answer matters (a gesture-only one may be refused).
fn answer(method: &str, payload: Value) -> yapfast_pdk::call::HostReturn {
    match yapfast_pdk::call::send(method, payload) {
        Ok(answer) => answer,
        Err(error) => yapfast_pdk::call::HostReturn::Error { message: error.to_string() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_whole_codes() {
        assert_eq!(hex_colour(" #ABC "), Some("#aabbcc".into()));
        assert_eq!(hex_colour("#5865F2"), Some("#5865f2".into()));
        for half in ["", "#", "#ab", "#abcd", "5865f2", "#zzzzzz", "red", "#+12345"] {
            assert_eq!(hex_colour(half), None, "{half}");
        }
        assert_eq!(color("tint", "#F00"), json!({ "kind": "color", "id": "tint", "value": "#ff0000" }));
        assert_eq!(color("tint", "red")["value"], "", "Yapfast starts one it can't read empty");
        let row = color_setting("Colour", "The name's colour", "tint", "#123456");
        assert_eq!(row["kind"], "setting");
        assert_eq!(row["cells"][0], json!({ "kind": "color", "id": "tint", "value": "#123456" }));
    }

    #[test]
    fn cells_take_their_own_colour_and_swatches_show_one() {
        assert_eq!(swatch("#EB7396", "Moderator"), json!({ "kind": "swatch", "colour": "#eb7396", "text": "Moderator" }));
        assert_eq!(swatch("#abcdef80", "")["colour"], "#abcdef");
        assert_eq!(swatch("pink", "Mod")["colour"], "", "Yapfast leaves a cell's bad colour out");
        assert_eq!(
            badge("Mod", "accent").colour("#fff"),
            json!({ "kind": "badge", "text": "Mod", "tone": "accent", "colour": "#ffffff" })
        );
        assert_eq!(text("hi").colour("nope"), text("hi"));
        assert_eq!(coloured(muted("x"), "#123")["colour"], "#112233");
    }

    #[test]
    fn round_13_icons_badge_faces_and_embeds() {
        assert_eq!(ICONS.len(), 70);
        assert!(is_icon("sparkles") && is_icon("chain") && !is_icon("rocket"));
        assert_eq!(icon_text("clock", "Voice time"), json!({ "kind": "text", "text": "Voice time", "icon": "clock" }));
        assert_eq!(with_icon(text("x"), "rocket"), text("x"), "an icon Yapfast lacks is left out");
        assert_eq!(glyph("crown", "warning"), json!({ "kind": "icon", "text": "", "tone": "warning", "icon": "crown" }));
        assert_eq!(glyph_sized("crown", "nope", 500)["width"], 64);
        assert_eq!(glyph("crown", "nope")["tone"], "normal");
        assert_eq!(toned(heading("T"), "link")["tone"], "link");
        assert_eq!(embed_title("T"), json!({ "kind": "heading", "text": "T", "tone": "link" }));
        assert_eq!(solid_badge("BOT", "accent")["variant"], "primary");
        assert_eq!(plain_badge("12:00", "muted")["variant"], "ghost");
        let only = icon_badge("shield", "Moderator", "accent");
        assert_eq!(only["text"], "");
        assert_eq!(only["icon"], "shield");
        assert_eq!(only["tooltip"], "Moderator");
        assert!(icon_badge("shield", " ", "accent").get("tooltip").is_none());
        let tile = icon_tile("pick.a", "gamepad", "Games", 80, true);
        assert_eq!(tile, json!({ "kind": "tile", "id": "pick.a", "text": "Games", "selected": true, "icon": "gamepad", "width": 80 }));
        assert!(icon_tile("x", "gamepad", "G", 0, false).get("width").is_none());
        assert_eq!(fill(dropdown("d", "D", &["a"], "a"))["fill"], true);
        let card = embed("#5865F2", [embed_title("Song"), muted("Artist")]);
        assert_eq!(card["framed"], true);
        assert_eq!(card["colour"], "#5865f2");
        assert!(embed("blurple", [text("x")]).get("colour").is_none(), "Yapfast clears a bad colour; the kit leaves it out");
    }

    #[test]
    fn a_dialogs_cancel_is_plain_words_and_its_confirm_is_the_kind_asked_for() {
        let buttons = dialog_buttons(Some(("no", "Cancel")), ("yes", "Delete"), "danger");
        let cells = buttons["cells"].as_array().unwrap();
        assert_eq!((cells[0]["id"].as_str(), cells[0]["variant"].as_str(), cells[0]["end"].as_bool()), (Some("no"), Some("ghost"), Some(true)));
        assert_eq!((cells[1]["id"].as_str(), cells[1]["variant"].as_str()), (Some("yes"), Some("danger")));
        assert_eq!(dialog_buttons(None, ("yes", "OK"), "primary")["cells"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn menu_slot_rows() {
        assert_eq!(menu_button("copy", "Copy as Markdown", "copy"), json!({ "kind": "button", "id": "copy", "text": "Copy as Markdown", "icon": "copy" }));
        assert!(menu_button("x", "X", "").get("icon").is_none());
        assert_eq!(menu_danger("del", "Delete log", "trash")["variant"], "danger");
        assert_eq!(menu_toggle("on", "Logging", true), json!({ "kind": "toggle", "id": "on", "text": "Logging", "checked": true }));
    }

    #[test]
    fn toasts_and_notices_take_an_icon() {
        assert_eq!(toast_payload("Saved", "check", None, ""), json!({ "text": "Saved", "icon": "check" }));
        assert_eq!(
            toast_payload("New message", "message", Some("room:1"), "open.1"),
            json!({ "text": "New message", "icon": "message", "id": "open.1", "room": "room:1" })
        );
        assert_eq!(toast_payload("x", "rocket", Some(""), ""), json!({ "text": "x" }));
        assert_eq!(notice_payload("**Hi**", "bell"), json!({ "text": "**Hi**", "icon": "bell" }));
        assert_eq!(notice_payload("Hi", ""), json!({ "text": "Hi" }));
    }

    #[test]
    fn a_button_can_wear_a_logo() {
        assert_eq!(
            button_logo("go", "Open", "https://a.test/logo.png"),
            json!({ "kind": "button", "id": "go", "text": "Open", "src": "https://a.test/logo.png" })
        );
    }

    #[test]
    fn a_toast_card_writes_only_what_it_was_given() {
        assert_eq!(Toast::new("hi").payload(), json!({ "text": "hi" }));
        let card = Toast::new("see you")
            .title("Ann")
            .from("Server > #chat")
            .avatar("https://cdn.test/a.png")
            .room("discord:1:2")
            .message("d:9")
            .id("open.9")
            .key("ann")
            .icon("rocket")
            .timeout_ms(90_000)
            .payload();
        assert_eq!(
            card,
            json!({
                "text": "see you", "title": "Ann", "from": "Server > #chat", "avatar": "https://cdn.test/a.png",
                "room": "discord:1:2", "message": "d:9", "id": "open.9", "key": "ann", "timeout_ms": 60_000,
            }),
            "an unknown icon is left out and the time is a minute at most"
        );
        let stuck = Toast::new("").title("Bob").person("123").message("d:1").icon("bell").sticky().payload();
        assert_eq!(stuck, json!({ "text": "", "title": "Bob", "person": "123", "icon": "bell", "sticky": true }), "no room, no message");
    }
}
