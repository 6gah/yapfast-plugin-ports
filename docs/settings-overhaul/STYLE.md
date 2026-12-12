# Plugin UI style: looking like Yapfast and Discord

What a port draws must read as part of Yapfast's own Settings, dialogs and menus.
References: the Yapfast pages in `gallery/` and the sheets (Yapfast's own pages on the rich fixture, dark =
bonfire, light = catppuccin-latte) and the widget gallery `gallery/`.
Every rule names the kit builder (`kit::ui::…`, ports repo) and the host widget it
draws with (plugins-next3 round 8).

## The type scale (Yapfast's own, from `yapfast-iced-kit/src/form.rs`)

| Use | Size | Weight / ink | Builder |
| --- | --- | --- | --- |
| Page or dialog title | 20 (Settings' page title is 24) | bold, text | `ui::title` |
| Group caption ("THEME", "PROFILES") | 12, CAPITALS | bold, muted | `ui::caption` (write sentence case; host upper-cases) |
| Card or block heading | 15 | bold, text | `ui::heading` |
| Setting label, list row name | 15 | regular, text | `ui::setting`, `ui::switch`, `ui::list_row` |
| Body text | 14 | regular, text | `ui::text` |
| Description, under a label or a row | 13 | regular, muted | `description` of `setting` / `switch` / `list_row`; `ui::muted` on its own |
| Badge | 11 | bold, its tone | `ui::badge` |

Never fake hierarchy with emoji, ALL CAPS body text, `**bold**` labels or `·` chains
of plain text. One title per dialog. Captions are for groups of 2+ rows.

## Spacing scale

4 (label to its description) · 6 (between rows) · 8 (between cells in a row, between
buttons) · 12 (over a setting row, a described switch, a row of end buttons; card padding) ·
16 (over a caption; between Settings' groups) · 24 (empty state padding).
The host applies the 12/16 automatically (`room_above` in `plugin_tree.rs`): never add
`spacer` rows or empty `text("")` cells to make room, and never `grid(3, ["", "", x])` to
push a cell right.

## The settings row

Label (15, text) with the description under it (13, muted); the control at the row's
END, centred on the words. A click anywhere on a switch row flips it.

- On/off: `ui::switch(id, label, description, on)`. Not `toggle` with the label before it.
- A choice of 2 to 4 short options worth seeing at once: `ui::setting(label, desc, ui::segmented(...))`.
- A longer list of options, or options with pictures: `ui::setting(label, desc, ui::dropdown | ui::picker_with_icons)`.
- An action about the setting (Test, Clear, Reset): `ui::setting(label, desc, ui::small(ui::secondary(..)))`
  (buttons at a row's end are drawn small by the host anyway).
- A text field or text area: label over it (the field's own label), full width. Use a
  `description` line under it only when the placeholder can't say it.
- Settings that live in the manifest stay in the manifest: the host draws them with the
  same row (round 8 fixed the old toggle-under-the-label form). A custom page puts
  `ui::settings_form(&[])` where the manifest form belongs.

## When to use a select, a segmented control or a toggle

| What it is | Widget |
| --- | --- |
| Yes / no, on / off | switch (`ui::switch`) |
| 2 to 4 short exclusive modes, all worth seeing (Everywhere except / Only in; Small / Large) | segmented (`ui::segmented`) |
| 5+ options, long option names, or a server / channel / person | dropdown (`ui::dropdown`, `ui::picker_with_icons`) |
| Several independent on/off choices | one switch each, never a select of combinations |
| A number in a range people tune by feel | slider; a number people type: `number` |

Never draw radio buttons out of `●`/`○` text in buttons, or a "selected" state by
changing a button's words.

## Section headers

`ui::group("Servers", rows)` = a caption, then its rows. Caption text is sentence
case in code, short (1 to 4 words), no colon, no trailing count unless it's a list
("Servers · 2"). A `divider` goes between two groups on a long page, never under
every row.

## List rows

`ui::list_row(picture, name, sub, round, actions)`: picture (32 px with a sub line,
24 without; round for people, rounded square for servers; the name's initial while
it loads), the name (15), a muted line under it (13), and the actions at the END,
small. Row actions are `ui::ghost` ("Remove", "Edit"), at most two; a destructive
one is ghost too, the confirm dialog it opens is where `danger` appears. A row that
is itself chosen: `ui::list_choice(id, …, selected)`.

Pickers of servers, channels and people are list rows plus `ui::picker_with_icons`
(the server's icon / the person's avatar before each name), never a typed id and
never a bare text dropdown when a picture exists. `kit::scope::Picker` is the shared
"where it works" picker: segmented mode, captioned lists of rows with Remove, and an
"Add a server" setting row with the picker and Add.

## Cards

`ui::card(cells)`: a framed row = a light wash over the ground plus a hairline,
12 px in, radius 8; it shows on a page, in a dialog and on a toast. Use one for a
block that belongs together (a preview, a summary, one result). Do not card every
row, and do not put a card in a card.

## Empty states

`ui::empty_state(icon, title, description)`: centred icon (one of Yapfast's,
`inbox`, `users`, `image`, `search`…), what isn't there ("No reminders yet"), and
what to do about it, one sentence ("Add one from a message's menu."). Never a bare
"None." or "Nothing here." line in place of a list.

## Dialogs

The host frames a plugin dialog (its name and Dismiss on top). Inside:

1. `ui::title` (what the dialog is about: the role's name, "Translate message").
2. One muted line of context when needed.
3. The body: captioned groups, list rows, a card for a preview.
4. The buttons LAST, at the end: `ui::dialog_buttons(Some((cancel_id, "Cancel")), (ok_id, "Save"), "primary")`
   (or `"danger"` for Delete / Remove / Clear) or `ui::end_buttons([...])`.

Button order and kinds: dismissing one first (secondary), the confirming one last
(primary; danger when it destroys). One primary per dialog. Other actions
(Copy ID, Open profile) are secondary and also at the end, before the primary, or
`small` in the row they act on. Never a wall of six same-looking buttons: pick the
one main action, make the rest small secondary or link buttons. A dialog that only
shows something has no Cancel (the frame's Dismiss closes it).

Button kinds: `primary` (accent, the main action), `secondary` (neutral),
`danger` (red, destroys), `ghost` (row actions), `link` (accent words: "Learn more",
"Open in browser"), `success` (rare: Join / Accept as Discord's green).

## Toasts

The host names the plugin on every toast, so a toast never starts with the plugin's
name ("Translate: …"). One short sentence in sentence case, past tense for what
happened, no "!" and no trailing full stop: "Copied the role's ID",
"Couldn't translate: the service answered 429". Errors start with "Couldn't …" and
say why in plain words; never a Rust debug value (`{:?}`) or a raw status alone.
Name the thing ("Copied Moderator's mention"), not "Done" or "Success". A toast
that acts on a click says what the click does ("Select to open the message").

## Wording

Sentence case everywhere: titles, labels, buttons ("Edit role", not "Edit Role";
Discord's own permission names stay as Discord writes them). Plain words, second
person ("your messages"), no exclamation marks, no emoji in labels, no "Please". A
description says what turning it on does, not "Enables X". Units in words or ms
("30 seconds", not "30 s").

## Kit pieces for settings pages

Shared builders in `kit/` (branch `settings-kit`); use them rather than a port's own copy.
The pickers share one contract: `load(&host)` once in `activate`, `refresh(&mut host)` when
the page opens (`#opened`), `answered(tag, &answer)` for each late reply (it only says
"redraw", never asks again), `input(&mut host, id, value)` for the page's widgets, then
`take_redraw()`. Each is named (`Picker::named("ignored")`): the name is its storage key, its
widgets' id prefix and its answers' tag, so a page can hold several. `.labels(..)` sets the
captions and words, `.fixed(allow)` drops the mode row for a plain block or only-these list.

| Piece | Use it for |
| --- | --- |
| `kit::form::sections(&[("General", &["a","b"]), ("Advanced", &["c"])])` / `form::page(intro, ..)` / `form::show(intro, ..)` | A manifest-only port with 6+ settings: captions over subsets of the manifest form. Each caption heads its form's card; a key no section names is not drawn (`form::missing(MANIFEST, SECTIONS)` in a unit test catches one). |
| `ui::color_setting(label, description, id, value)` / `ui::color(id, value)` | Any colour (never a text field of hex). The field reports every keystroke: keep a value only when `ui::hex_colour(&value)` is `Some`, then `host.set(key, colour)` so it stays a real manifest setting. |
| `Host::set(key, value)` / `kit::settings::set` | A custom widget (colour, picker) that stores into a manifest key (`settings.set`; not a `list`). |
| `kit::settings::migrate(&mut host, old, new, convert)` | A renamed or retyped key, or typed ids moving into a picker's list (`settings::ids_in`). Once, marked in storage. A renamed *setting* stays declared, hidden by `when.show` (see `kit/src/settings.rs`). |
| `kit::people::Picker` | Any list of people (ignore, allow, notify for, highlight): picked by name with avatar from you, friends, the open conversation's members and people the plugin saw (`seen(id, name, avatar)`), searchable; `covers(id)`, `listed(id)`, `add_from_menu(&mut host, id, name)` and `remove` for a user menu's rows. |
| `kit::roles::Picker` | Any list of roles: a server picker, then its roles by name with icon (colour code on the line under), `covers(server, role)` / `covers_any(server, &roles)`. |
| `kit::scope::Picker` / `scope::Picker::named("always")` | Where it works (servers + channels). A second list (an "always here" list) is a named picker with its own labels, usually `.fixed(true)`. |
