//! What every port shares.
//!
//! The PDK writes the five exports every plugin has. A port that draws under
//! messages, says how people look, colours code or badges the member list
//! answers one of the four optional exports as well, which the PDK leaves to the
//! plugin; the macros here write those, against the same instance the PDK's
//! exports use. [`Host`] reads settings and storage when they're first wanted
//! (inside the call, hooks included), follows setting changes, and makes the
//! calls whose answers come later.

use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;
use yapfast_pdk::call::{self, HostReturn};
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::wire::method;

pub mod beside;
pub mod folders;
pub mod form;
pub mod friends;
pub mod hooks;
pub mod invite;
pub mod look;
pub mod media;
pub mod message;
pub mod moderate;
pub mod notify;
pub mod people;
pub mod picker;
pub mod rail;
pub mod request;
pub mod roles;
pub mod rows;
pub mod scope;
pub mod server;
pub mod settings;
pub mod text;
pub mod ui;
pub mod voice;

pub use yapfast_pdk::discord;
pub use look::{Annotation, BadgeLook, Identity, MemberBadge, Place, own_colour};
pub use rail::PlaceMark;
pub use request::Request;

/// A row on screen, as `yf_decorate` is asked about it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct DecorateRequest {
    pub room: String,
    pub message: String,
    /// The author's id, as every surface sends a person (the bare snowflake).
    pub author: String,
    /// The name the row shows for the author.
    pub author_name: String,
    /// Empty unless the plugin holds `messages.read`: what the row shows
    /// (names for mentions, `:name:` for a custom emoji).
    pub body: String,
    /// Empty unless the plugin holds `messages.read`: Discord's text of the
    /// message (`<@id>`, `<:name:id>`).
    pub body_raw: String,
    pub own: bool,
    /// Among its conversation's pinned messages.
    pub pinned: bool,
    /// The ids of the stickers it carries.
    pub stickers: Vec<String>,
    /// The row above this one and its author's id (host-r20); empty for the
    /// first row kept, under a notice, or from an older host.
    pub previous_message: String,
    pub previous_author: String,
    /// Whether the row starts a group of its author's rows (name and avatar
    /// shown) rather than following one within seven minutes (host-r20; an
    /// older host sends nothing, so `false`: see [`DecorateRequest::grouping_known`]).
    pub first_of_group: bool,
}

impl DecorateRequest {
    /// Whether the host said anything about the rows' grouping at all
    /// (host-r20 sends `previous_message` for every row but the first).
    pub fn grouping_known(&self) -> bool {
        self.first_of_group || !self.previous_message.is_empty()
    }
}

/// One (person, server), as `yf_identity` is asked about it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct IdentityRequest {
    pub person: String,
    pub server: Option<String>,
    pub name: String,
    pub username: Option<String>,
    pub own: bool,
}

/// One code block on screen, as `yf_code_block` is asked about it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CodeBlockRequest {
    pub block: String,
    pub language: Option<String>,
    pub text: String,
}

/// One member list row, as `yf_member_decorate` is asked about it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MemberRequest {
    pub server: String,
    pub room: String,
    pub member: String,
    pub name: String,
    pub own: bool,
    pub bot: bool,
    pub roles: Vec<String>,
    /// The roles' names, in `roles`' order.
    pub role_names: Vec<String>,
    /// Whether they own the server.
    pub owner: bool,
    /// Their server-wide permission bits, as Discord writes them.
    pub permissions: Value,
}

impl MemberRequest {
    /// The permission bits as a number.
    pub fn permission_bits(&self) -> u64 {
        match &self.permissions {
            Value::String(text) => text.parse().unwrap_or(0),
            Value::Number(number) => number.as_u64().unwrap_or(0),
            _ => 0,
        }
    }
}

/// The tones a plugin's line, author badge and mark may take.
pub const TONES: [&str; 5] = ["normal", "muted", "accent", "success", "warning"];

/// One of [`TONES`], or `fallback` for any other word (Yapfast keeps `danger`
/// for itself).
pub fn tone_or<'a>(tone: &'a str, fallback: &'a str) -> &'a str {
    if TONES.contains(&tone) { tone } else { fallback }
}

fn none_if_blank(text: &str, most: usize) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| ui::clip(text, most))
}

/// A style over words the text already says (`marks`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Mark {
    pub text: String,
    /// `bold`, `italic`, `strike`, `highlight`, `spoiler`, `link`, `wiggle`,
    /// `rainbow`, or `colour` (only what `colour` and `background` say).
    pub style: String,
    /// A `link` mark's `http(s)` address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    /// The words' own colour, `#rrggbb`, with any style.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    /// A ground of its own behind the words, `#rrggbb`, with any style.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
}

impl Mark {
    /// The most marks one message takes, and the most characters one names.
    pub const MAX: usize = 16;
    pub const MAX_CHARS: usize = 200;

    pub fn new(text: impl Into<String>, style: &str) -> Self {
        Mark { text: text.into(), style: style.to_owned(), ..Mark::default() }
    }

    /// Words that open `url`, asking first as a masked link does.
    pub fn link(text: impl Into<String>, url: impl Into<String>) -> Self {
        Mark { url: Some(url.into()), ..Mark::new(text, "link") }
    }

    /// The same mark with a line on hover; a blank one is left out.
    pub fn tip(mut self, tooltip: &str) -> Self {
        self.tooltip = none_if_blank(tooltip, 280);
        self
    }

    /// Words in a colour of their own and nothing else (style `colour`):
    /// `Mark::coloured("hi", "#eb7396")`. A code that isn't a colour leaves the
    /// mark without one, and [`Decoration::into_answer`] drops it.
    pub fn coloured(text: impl Into<String>, colour: &str) -> Self {
        Mark::new(text, "colour").colour(colour)
    }

    /// The same mark with its words in `colour` (`#rgb`, `#rrggbb`,
    /// `#rrggbbaa`); a code that isn't one is left out, as Yapfast would
    /// refuse the whole decoration over it.
    pub fn colour(mut self, colour: &str) -> Self {
        self.colour = own_colour(colour);
        self
    }

    /// The same mark on a ground of `colour`; one that isn't is left out.
    pub fn background(mut self, colour: &str) -> Self {
        self.background = own_colour(colour);
        self
    }

    /// Whether Yapfast takes it: a `colour` mark names a colour or a ground.
    fn usable(&self) -> bool {
        self.style != "colour" || self.colour.is_some() || self.background.is_some()
    }
}

/// A badge on the author's line, after the name (`author`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct AuthorBadge {
    /// 1 to 24 characters, clipped here.
    pub text: String,
    pub tone: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    /// Its own colour, `#rrggbb`, in place of the tone's: the badge's ground
    /// and, unless `text_colour` says, its words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_colour: Option<String>,
    /// How it is drawn: `solid`, `tint` or `plain` ([`look::BadgeLook`]);
    /// empty lets the tone pick (round 13).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub look: String,
    /// One of Yapfast's icons ([`ui::ICONS`]) before its words, or alone
    /// when there are none (round 13).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// Pictures after the words, each with its own words on hover (host
    /// `sbic-host`: ShowBadgesInChat's profile badges). A badge of pictures
    /// alone has no words.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<BadgeImage>,
}

/// One picture on a badge: a Discord CDN address, or an `https://` address on
/// a host the manifest lists with `images.web`; `tooltip` is its words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct BadgeImage {
    pub src: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tooltip: String,
}

impl BadgeImage {
    /// The most pictures one badge holds.
    pub const MAX: usize = 24;

    pub fn new(src: &str, tooltip: &str) -> Self {
        BadgeImage { src: src.to_owned(), tooltip: ui::clip(tooltip.trim(), 120) }
    }
}

impl AuthorBadge {
    /// A badge of pictures alone (at most [`BadgeImage::MAX`]).
    pub fn pictures(images: Vec<BadgeImage>) -> Self {
        AuthorBadge { tone: "accent".to_owned(), images: images.into_iter().take(BadgeImage::MAX).collect(), ..AuthorBadge::default() }
    }

    /// The most badges one author line takes, and the most characters in one.
    pub const MAX: usize = 3;
    pub const MAX_CHARS: usize = 24;

    /// A badge in `tone`, clipped to 24 characters; a tone Yapfast doesn't
    /// lend plugins becomes `accent`.
    pub fn new(text: &str, tone: &str) -> Self {
        AuthorBadge {
            text: ui::clip(text.trim(), Self::MAX_CHARS),
            tone: tone_or(tone, "accent").to_owned(),
            ..AuthorBadge::default()
        }
    }

    /// The same badge with a line on hover; a blank one is left out.
    pub fn tip(mut self, tooltip: &str) -> Self {
        self.tooltip = none_if_blank(tooltip, 280);
        self
    }

    /// The same badge on a ground of its own colour (`#rgb`, `#rrggbb`,
    /// `#rrggbbaa`), its words too unless [`AuthorBadge::text_colour`] says:
    /// `AuthorBadge::new("OWNER", "accent").colour("#eb7396")`. A code that
    /// isn't a colour is left out and the tone draws.
    pub fn colour(mut self, colour: &str) -> Self {
        self.colour = own_colour(colour);
        self
    }

    /// The same badge with its words in `colour`; one that isn't is left out.
    pub fn text_colour(mut self, colour: &str) -> Self {
        self.text_colour = own_colour(colour);
        self
    }

    /// The same badge drawn as `look`: `AuthorBadge::new("BOT", "accent").look(BadgeLook::Tint)`.
    pub fn look(mut self, look: look::BadgeLook) -> Self {
        self.look = look.name().to_owned();
        self
    }

    /// The same badge led by one of Yapfast's icons; a name it lacks is left out.
    pub fn icon(mut self, icon: &str) -> Self {
        if ui::is_icon(icon) {
            self.icon = icon.to_owned();
        }
        self
    }

    /// An icon alone on the author line, `tooltip` its words on hover, as a
    /// role's icon beside a name. `None` for an icon Yapfast lacks (a badge
    /// with neither words nor an icon is refused).
    pub fn icon_only(icon: &str, tooltip: &str, tone: &str) -> Option<Self> {
        ui::is_icon(icon).then(|| AuthorBadge {
            text: String::new(),
            tone: tone_or(tone, "accent").to_owned(),
            icon: icon.to_owned(),
            ..AuthorBadge::default()
        }
        .tip(tooltip))
    }

    /// Whether Yapfast takes it: 1 to 24 characters, or an icon alone.
    pub fn usable(&self) -> bool {
        !self.text.is_empty() || !self.icon.is_empty() || !self.images.is_empty()
    }
}

/// A small picture set into the text (`pictures`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Picture {
    /// A Discord CDN address, or `emoji:<id>`.
    pub src: String,
    /// The words it goes before (or after); or set `mention`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// A person's id, whose mentions it goes beside.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mention: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub after: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tooltip: String,
}

impl Picture {
    pub const MAX: usize = 16;

    /// A picture beside `words` of the text.
    pub fn at_text(src: impl Into<String>, words: impl Into<String>) -> Self {
        Picture { src: src.into(), text: words.into(), ..Picture::default() }
    }

    /// A picture beside a person's mentions.
    pub fn at_mention(src: impl Into<String>, person: impl Into<String>) -> Self {
        Picture { src: src.into(), mention: person.into(), ..Picture::default() }
    }

    pub fn after(mut self, after: bool) -> Self {
        self.after = after;
        self
    }

    pub fn round(mut self, round: bool) -> Self {
        self.round = round;
        self
    }

    pub fn tip(mut self, tooltip: &str) -> Self {
        self.tooltip = none_if_blank(tooltip, 280).unwrap_or_default();
        self
    }
}

/// A line over one of the message's links or a person's mentions (`tooltips`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Tooltip {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub link: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mention: String,
    /// 1 to 280 characters, clipped here.
    pub text: String,
}

impl Tooltip {
    pub const MAX: usize = 16;

    /// A line over a link, which must be the message's link exactly.
    pub fn link(link: impl Into<String>, text: &str) -> Self {
        Tooltip { link: link.into(), text: ui::clip(text.trim(), 280), ..Tooltip::default() }
    }

    /// A line over a person's mentions.
    pub fn mention(person: impl Into<String>, text: &str) -> Self {
        Tooltip { mention: person.into(), text: ui::clip(text.trim(), 280), ..Tooltip::default() }
    }
}

/// An emoji hidden from the text, or shown as something else (`emoji`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct EmojiSwap {
    /// A custom emoji's id or `:name:`, or a typed emoji.
    pub emoji: String,
    /// Up to 32 characters in its place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with: Option<String>,
    /// Another custom emoji's picture in its place, by id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with_emoji: Option<String>,
}

impl EmojiSwap {
    pub const MAX: usize = 64;

    /// Hidden.
    pub fn hide(emoji: impl Into<String>) -> Self {
        EmojiSwap { emoji: emoji.into(), ..EmojiSwap::default() }
    }

    /// Shown as up to 32 characters of text, clipped here.
    pub fn text(emoji: impl Into<String>, with: &str) -> Self {
        EmojiSwap { emoji: emoji.into(), with: Some(ui::clip(with, 32)), with_emoji: None }
    }

    /// Shown as another custom emoji's picture.
    pub fn picture(emoji: impl Into<String>, with_emoji: impl Into<String>) -> Self {
        EmojiSwap { emoji: emoji.into(), with: None, with_emoji: Some(with_emoji.into()) }
    }
}

/// What a decoration answer carries; every part is optional. Each list is
/// cut to what Yapfast takes when it's answered, so a port can't lose a whole
/// row to one item too many.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Decoration {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tree: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annotation: Option<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    /// Badges on the author's line.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub author: Vec<AuthorBadge>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Picture>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tooltips: Vec<Tooltip>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub emoji: Vec<EmojiSwap>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide_media: bool,
    /// Cover its pictures until clicked (`messages.filter`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub blur_media: bool,
    /// What the cover says in place of "SPOILER" ("NSFW", "Sensitive"), 24
    /// characters at most, with `blur_media` (host-next).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub blur_label: String,
    /// With `hide`: leave a muted "blocked message" line with Show Message in
    /// the row's place, as Discord does for a blocked person (host-next).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub collapse: bool,
    /// Hide its link previews and bots' embeds for this person alone
    /// (`messages.filter`, host-apis-b); `kit::message::suppress_embeds`
    /// hides them for everyone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide_embeds: bool,
    /// Words of the text shown as other words, on this screen only
    /// (`messages.read` + `messages.filter`); see [`TextSwap`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub replace: Vec<TextSwap>,
    /// Pictures and words on the message's reaction chips (host-r20); see
    /// [`ReactionChip`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<ReactionChip>,
}

/// What a decoration adds to one reaction chip (host-r20): `key` is the
/// reaction as the message's reactions name it (the emoji, or `name:id` for
/// a custom one), `avatars` Discord CDN addresses or `emoji:<id>` drawn 16 px
/// round after the count, `text` after them, `tooltip` one line on hover. A
/// chip whose key no reaction has draws nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ReactionChip {
    pub key: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub avatars: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tooltip: String,
}

impl ReactionChip {
    /// The most chips a decoration holds, avatars a chip takes, characters its
    /// words take.
    pub const MAX: usize = 20;
    pub const AVATARS: usize = 8;
    pub const TEXT_CHARS: usize = 24;

    pub fn new(key: impl Into<String>) -> Self {
        ReactionChip { key: key.into(), ..Self::default() }
    }

    /// A Discord CDN address or `emoji:<id>`; a ninth is left out.
    pub fn avatar(mut self, address: &str) -> Self {
        let address = address.trim();
        if self.avatars.len() < Self::AVATARS
            && (address.starts_with("https://cdn.discordapp.com/")
                || address.starts_with("https://media.discordapp.net/")
                || address.starts_with("emoji:"))
        {
            self.avatars.push(address.to_owned());
        }
        self
    }

    pub fn text(mut self, text: &str) -> Self {
        self.text = ui::clip(text.trim(), Self::TEXT_CHARS);
        self
    }

    pub fn tooltip(mut self, tooltip: &str) -> Self {
        self.tooltip = tooltip.lines().next().unwrap_or_default().trim().to_owned();
        self
    }

    /// An empty key, or a chip with nothing on it, refuses or wastes the answer.
    pub fn usable(&self) -> bool {
        !self.key.is_empty() && !(self.avatars.is_empty() && self.text.is_empty())
    }
}

/// One `replace` of a decoration: every `from` in the text as Discord holds
/// it is shown as `to` (markdown of its own, may be empty) before the text is
/// laid out. The message stays as sent for everyone; a copy, reply or edit
/// takes the real text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TextSwap {
    pub from: String,
    pub to: String,
}

impl TextSwap {
    /// The most a decoration holds, the longest `from`, the longest `to`.
    pub const MAX: usize = 32;
    pub const FROM_CHARS: usize = 500;
    pub const TO_CHARS: usize = 4_000;

    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        TextSwap { from: from.into(), to: to.into() }
    }

    /// An empty `from` finds nothing and a too long one refuses the answer.
    pub fn usable(&self) -> bool {
        !self.from.is_empty() && self.from.chars().count() <= Self::FROM_CHARS
    }
}

impl Decoration {
    /// The most characters a cover's words can have.
    pub const BLUR_LABEL_CHARS: usize = 24;

    /// Cover the row's pictures under a cover that says `label` (24
    /// characters at most) in place of "SPOILER": `Decoration::blurred("NSFW")`.
    pub fn blurred(label: &str) -> Self {
        Decoration { blur_media: true, blur_label: label.to_owned(), ..Decoration::default() }
    }

    /// Hide the row and leave Discord's muted "blocked message" line with
    /// Show Message in its place (`messages.filter`).
    pub fn hidden_with_placeholder() -> Self {
        Decoration { hide: true, collapse: true, ..Decoration::default() }
    }

    /// One line under the text, in one of the tones Yapfast lends plugins.
    pub fn annotation(text: impl Into<String>, tone: &str) -> Self {
        Decoration {
            annotation: Some(json!({ "text": ui::clip(&text.into(), 280), "tone": tone })),
            ..Decoration::default()
        }
    }

    /// One line under the text with a colour of its own, or anything else an
    /// [`Annotation`] says: `Decoration::annotated(Annotation::new("edited",
    /// "muted").colour("#eb7396"))`.
    pub fn annotated(annotation: Annotation) -> Self {
        Decoration { annotation: Some(annotation.into_value()), ..Decoration::default() }
    }

    /// The same answer with its line's words in `colour` in place of the
    /// tone's; a code that isn't a colour, or no line, changes nothing.
    pub fn annotation_colour(mut self, colour: &str) -> Self {
        if let (Some(line), Some(code)) = (self.annotation.as_mut(), own_colour(colour)) {
            line["colour"] = Value::String(code);
        }
        self
    }

    /// A card under the message.
    pub fn card(tree: Value) -> Self {
        Decoration {
            tree: Some(tree),
            ..Decoration::default()
        }
    }

    /// Badges on the author's line alone.
    pub fn author(badges: impl IntoIterator<Item = AuthorBadge>) -> Self {
        Decoration { author: badges.into_iter().collect(), ..Decoration::default() }
    }

    /// Whether the answer says anything at all.
    pub fn is_empty(&self) -> bool {
        self.tree.is_none()
            && self.annotation.is_none()
            && self.marks.is_empty()
            && self.author.is_empty()
            && self.pictures.is_empty()
            && self.tooltips.is_empty()
            && self.emoji.is_empty()
            && !self.hide
            && !self.hide_media
            && !self.blur_media
            && !self.collapse
            && !self.hide_embeds
            && self.replace.is_empty()
            && self.reactions.is_empty()
    }

    /// The answer as the export writes it: `None` for nothing.
    pub fn into_answer(mut self) -> Option<Value> {
        self.marks.retain(Mark::usable);
        self.marks.truncate(Mark::MAX);
        // One badge with neither words nor an icon would refuse the whole answer.
        self.author.retain(AuthorBadge::usable);
        self.author.truncate(AuthorBadge::MAX);
        self.pictures.truncate(Picture::MAX);
        self.tooltips.truncate(Tooltip::MAX);
        self.emoji.truncate(EmojiSwap::MAX);
        // The cover's words ride with a cover only.
        self.blur_label = if self.blur_media { ui::clip(self.blur_label.trim(), Self::BLUR_LABEL_CHARS) } else { String::new() };
        // A placeholder is for a hidden row.
        self.collapse &= self.hide;
        self.replace.retain(TextSwap::usable);
        self.replace.truncate(TextSwap::MAX);
        for swap in &mut self.replace {
            swap.to = ui::clip(&swap.to, TextSwap::TO_CHARS);
        }
        self.reactions.retain(ReactionChip::usable);
        self.reactions.truncate(ReactionChip::MAX);
        if self.is_empty() {
            None
        } else {
            json::to_value(self).ok()
        }
    }
}

/// A `profile_open` event: whose profile opened, as a card or full, and in
/// which server. A plugin draws `profile.badges` and `profile.section` for
/// that person with `ui::set_slot_for`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileOpen {
    pub person: String,
    /// The server the card shows them in; none for a DM's.
    pub server: Option<String>,
    /// The full profile, not the small card.
    pub large: bool,
    /// The profile beside a DM.
    pub beside_dm: bool,
}

impl ProfileOpen {
    /// The event as one, when it is a `profile_open`.
    pub fn of(event: &yapfast_pdk::event::Event) -> Option<ProfileOpen> {
        if event.kind().to_string() != "profile_open" {
            return None;
        }
        let payload = event.payload();
        Some(ProfileOpen {
            person: payload["person"].as_str().filter(|person| !person.is_empty())?.to_owned(),
            server: payload["server"].as_str().filter(|server| !server.is_empty()).map(str::to_owned),
            large: payload["large"].as_bool().unwrap_or(false),
            beside_dm: payload["beside_dm"].as_bool().unwrap_or(false),
        })
    }
}

/// A plugin that draws under messages: `"activation": { "on": ["decorate"] }`.
pub trait Decorate {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value>;
}

/// A plugin that says how people look: the `identity` trigger and `people.read`.
pub trait Identify {
    fn identity(&mut self, request: IdentityRequest) -> Option<Value>;
}

/// A plugin that colours code blocks: the `code` trigger and `messages.read`.
pub trait Colour {
    fn code_block(&mut self, request: CodeBlockRequest) -> Option<Value>;
}

/// A plugin that badges member list rows: the `member.decorate` trigger.
pub trait Badge {
    fn member(&mut self, request: MemberRequest) -> Option<Value>;
}

/// Runs one optional export: decodes its question, asks the plugin, writes the
/// answer. A question this kit can't read answers nothing rather than trapping,
/// because a trap throws the instance away over a row it could have left alone.
#[doc(hidden)]
pub fn __answer<R: DeserializeOwned>(input: &str, ask: impl FnOnce(R) -> Option<Value>) -> String {
    match json::from_str::<R>(input) {
        Ok(request) => match ask(request) {
            Some(value) => json::to_string(&value).unwrap_or_else(|_| "null".to_owned()),
            None => "null".to_owned(),
        },
        Err(error) => {
            yapfast_pdk::log::warn(format!("a question this plugin can't read: {error}"));
            "null".to_owned()
        }
    }
}

/// Writes one optional export for the type `yapfast_plugin!` was given, after
/// that macro, in the crate's root: `kit::export!(decorate: Translate);`.
#[macro_export]
macro_rules! export {
    (decorate: $plugin:ty) => {
        $crate::export!(@one __kit_decorate, yf_decorate, $plugin, $crate::DecorateRequest, |p: &mut $plugin, r| <$plugin as $crate::Decorate>::decorate(p, r));
    };
    (identity: $plugin:ty) => {
        $crate::export!(@one __kit_identity, yf_identity, $plugin, $crate::IdentityRequest, |p: &mut $plugin, r| <$plugin as $crate::Identify>::identity(p, r));
    };
    (code_block: $plugin:ty) => {
        $crate::export!(@one __kit_code_block, yf_code_block, $plugin, $crate::CodeBlockRequest, |p: &mut $plugin, r| <$plugin as $crate::Colour>::code_block(p, r));
    };
    (member_decorate: $plugin:ty) => {
        $crate::export!(@one __kit_member, yf_member_decorate, $plugin, $crate::MemberRequest, |p: &mut $plugin, r| <$plugin as $crate::Badge>::member(p, r));
    };
    (@one $module:ident, $name:ident, $plugin:ty, $request:ty, $ask:expr) => {
        mod $module {
            #[allow(unused_imports)]
            use super::*;
            use ::yapfast_pdk::extism_pdk;

            #[::yapfast_pdk::extism_pdk::plugin_fn]
            pub fn $name(input: String) -> extism_pdk::FnResult<String> {
                Ok(YAPFAST_PLUGIN.with(|plugin| {
                    let mut plugin = plugin.borrow_mut();
                    $crate::__answer::<$request>(&input, |request| ($ask)(&mut *plugin, request))
                }))
            }
        }
    };
}

mod host;
pub use host::{Answers, Host, field, flag};

/// An HTTP answer's body as text, or why there is none.
pub fn body_text(answer: HostReturn) -> Result<(u16, String), String> {
    let value = call::value(method::HTTP_FETCH, answer).map_err(|error| error.to_string())?;
    let response: yapfast_pdk::http::HttpResponse =
        json::from_value(value).map_err(|error| format!("the answer made no sense: {error}"))?;
    let status = response.status;
    match response.text() {
        Some(text) => Ok((status, text)),
        None if response.bytes > 0 => Err(format!(
            "the answer was {} bytes, more than one answer carries",
            response.bytes
        )),
        None => Ok((status, String::new())),
    }
}

/// An HTTP answer's status alone, for a `HEAD`.
pub fn status_of(answer: HostReturn) -> Result<u16, String> {
    let value = call::value(method::HTTP_FETCH, answer).map_err(|error| error.to_string())?;
    value["status"]
        .as_u64()
        .map(|status| status as u16)
        .ok_or_else(|| "no status in the answer".to_owned())
}

/// Asks Yapfast to decorate the rows on screen again: what this plugin drew
/// under messages is forgotten and asked for anew.
pub fn redecorate() {
    post(method::UI_REDECORATE, json!({}));
}

/// Asks the member list's badges again: what `member.decorate` answered stays
/// drawn until the plugin answers anew.
pub fn redecorate_members() {
    post(method::UI_REDECORATE_MEMBERS, json!({}));
}

/// Asks the surfaces showing `person` (or everyone) to ask how they look again.
pub fn refresh_identity(person: Option<&str>) {
    post(method::IDENTITY_REFRESH, json!({ "person": person }));
}

/// The time, in Unix milliseconds; 0 if Yapfast didn't answer in time.
///
/// `app.now` is a call to the app and back. In a decoration, an identity or a
/// member badge (16 ms each) use a [`Clock`] read outside them instead.
pub fn now_ms() -> u64 {
    yapfast_pdk::app::now_ms().unwrap_or(0)
}

/// The time as last read, for the calls with 16 ms to answer in: read it
/// (`Clock::read`) in events, timers and answers, where there's time to ask
/// the app, and take `Clock::last` in a decoration, an identity or a member
/// badge, which asks nothing once it has been read once.
#[derive(Debug, Default)]
pub struct Clock {
    at: std::cell::Cell<u64>,
}

impl Clock {
    /// Asks the app for the time, and keeps it.
    pub fn read(&self) -> u64 {
        let now = now_ms();
        if now > 0 {
            self.at.set(now);
        }
        self.at.get()
    }

    /// A time an event or a message carried, kept when it is later.
    pub fn see(&self, at: u64) {
        if at > self.at.get() {
            self.at.set(at);
        }
    }

    /// The time last read or seen; read now only if it never was.
    pub fn last(&self) -> u64 {
        match self.at.get() {
            0 => self.read(),
            at => at,
        }
    }
}

/// A call whose effect is the point, posted: nothing comes back, and nothing
/// wakes the plugin for it.
pub fn post(method: &str, payload: Value) {
    if let Err(error) = call::post(method, payload) {
        yapfast_pdk::log::warn(format!("{method}: {error}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decoration_can_replace_words() {
        let mut swaps: Vec<TextSwap> = (0..40).map(|n| TextSwap::new(format!("w{n}"), "x")).collect();
        swaps.insert(0, TextSwap::new("", "dropped"));
        swaps.insert(1, TextSwap::new("y".repeat(501), "dropped"));
        swaps.insert(2, TextSwap::new("teh", ""));
        let answer = Decoration { replace: swaps, ..Decoration::default() }.into_answer().unwrap();
        let list = answer["replace"].as_array().unwrap();
        assert_eq!(list.len(), TextSwap::MAX);
        assert_eq!(list[0], json!({ "from": "teh", "to": "" }));
        let long = Decoration { replace: vec![TextSwap::new("a", "z".repeat(5_000))], ..Decoration::default() }.into_answer().unwrap();
        assert_eq!(long["replace"][0]["to"].as_str().unwrap().chars().count(), TextSwap::TO_CHARS);
        assert!(Decoration { replace: vec![TextSwap::new("", "x")], ..Decoration::default() }.into_answer().is_none());
    }

    #[test]
    fn a_row_says_pinned_and_its_stickers() {
        let row: DecorateRequest = json::from_str(
            r#"{"room":"discord:1:2","message":"d:3","author":"4","body":"hi","own":false,"pinned":true,"stickers":["9"]}"#,
        )
        .unwrap();
        assert!(row.pinned);
        assert_eq!(row.stickers, ["9"]);
        // An older parent's row, without either, still reads.
        let old: DecorateRequest = json::from_str(r#"{"room":"r","message":"m","author":"a","own":true}"#).unwrap();
        assert!(!old.pinned && old.stickers.is_empty());
    }

    #[test]
    fn decorations_write_the_wire_shapes() {
        let answer = Decoration {
            author: vec![AuthorBadge::new("a very long badge that goes on", "danger").tip("on hover")],
            pictures: vec![Picture::at_mention("emoji:1", "7").round(true).after(true)],
            tooltips: vec![Tooltip::link("https://a.test/", "goes to a")],
            emoji: vec![EmojiSwap::hide("12"), EmojiSwap::text(":kekw:", "lol")],
            marks: vec![Mark::new("word", "spoiler").tip(" ")],
            blur_media: true,
            ..Decoration::default()
        }
        .into_answer()
        .unwrap();
        assert_eq!(
            answer,
            json!({
                "author": [{ "text": "a very long badge that …", "tone": "accent", "tooltip": "on hover" }],
                "pictures": [{ "src": "emoji:1", "mention": "7", "after": true, "round": true }],
                "tooltips": [{ "link": "https://a.test/", "text": "goes to a" }],
                "emoji": [{ "emoji": "12" }, { "emoji": ":kekw:", "with": "lol" }],
                "marks": [{ "text": "word", "style": "spoiler" }],
                "blur_media": true,
            })
        );
        assert_eq!(answer["author"][0]["text"].as_str().unwrap().chars().count(), 24);
        let many = Decoration { marks: (0..20).map(|n| Mark::new(n.to_string(), "bold")).collect(), ..Decoration::default() };
        assert_eq!(many.into_answer().unwrap()["marks"].as_array().unwrap().len(), Mark::MAX);
        assert!(Decoration::default().into_answer().is_none());
    }

    #[test]
    fn a_cover_says_its_word_and_a_hidden_row_leaves_a_line() {
        let answer = Decoration::blurred("  NSFW content that goes on past twenty four ").into_answer().unwrap();
        assert_eq!(answer, json!({ "blur_media": true, "blur_label": "NSFW content that goes …" }));
        // A word without a cover, and a placeholder without a hidden row, are dropped.
        let alone = Decoration { blur_label: "NSFW".into(), hide_embeds: true, collapse: true, ..Decoration::default() };
        assert_eq!(alone.into_answer().unwrap(), json!({ "hide_embeds": true }));
        assert_eq!(Decoration::hidden_with_placeholder().into_answer().unwrap(), json!({ "hide": true, "collapse": true }));
        assert!(Decoration { collapse: true, ..Decoration::default() }.into_answer().is_none());
    }
}
