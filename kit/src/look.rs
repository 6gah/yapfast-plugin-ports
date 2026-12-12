//! A plugin's own colours and where an identity applies, as Yapfast takes
//! them since round 11: an annotation's, a member badge's and an identity's
//! answers typed, so a port never spells their JSON or a bad colour by hand.
//!
//! Every colour goes through [`own_colour`]: Yapfast refuses a whole
//! decoration or member badge over one colour that isn't, so a code a port
//! can't vouch for (a setting, a role's colour from the network) is left out
//! here and the tone draws instead.

use serde::Serialize;
use yapfast_pdk::json::{self, Value};

use crate::{TONES, tone_or, ui};

/// `#rgb`, `#rrggbb` or `#rrggbbaa` (either case, spaces round it) as the
/// `#rrggbb` Yapfast draws, the alpha left out as Yapfast leaves it; `None`
/// for anything else. The same codes `yapfast_plugin_api::text::colour` takes.
pub fn own_colour(code: &str) -> Option<String> {
    let hex = code.trim().strip_prefix('#')?;
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => hex.to_owned(),
        8 => hex[..6].to_owned(),
        _ => return None,
    };
    Some(format!("#{}", rgb.to_ascii_lowercase()))
}

/// The line under a message's text (`annotation`), typed.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Annotation {
    /// 1 to 280 characters, clipped here.
    pub text: String,
    pub tone: String,
    /// Its words' own colour, `#rrggbb`, in place of the tone's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
}

impl Annotation {
    /// A line in `tone`; a tone Yapfast doesn't lend plugins becomes `muted`.
    pub fn new(text: impl Into<String>, tone: &str) -> Self {
        Annotation {
            text: ui::clip(text.into().trim(), 280),
            tone: tone_or(tone, "muted").to_owned(),
            colour: None,
        }
    }

    /// The same line in `colour`: `Annotation::new("edited", "muted").colour("#eb7396")`.
    /// A code that isn't a colour is left out.
    pub fn colour(mut self, colour: &str) -> Self {
        self.colour = own_colour(colour);
        self
    }

    pub fn into_value(self) -> Value {
        json::to_value(self).unwrap_or(Value::Null)
    }
}

/// A member list row's badge (`yf_member_decorate`'s answer), typed.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct MemberBadge {
    /// 1 to 16 characters, clipped here.
    pub text: String,
    pub tone: String,
    /// Its own colour, `#rrggbb`, in place of the tone's: the chip's ground
    /// and, unless `text_colour` says, its words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_colour: Option<String>,
    /// `solid`, `tint` or `plain` ([`BadgeLook`]); empty lets the tone pick.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub look: String,
    /// One of Yapfast's icons before its words, or alone without them.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// Pictures after its words, each with its own words on hover.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<crate::BadgeImage>,
    /// Words on hover, before whose plugin it is (a clock icon that says the time).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tooltip: String,
}

/// How a badge on the author line or in the member list is drawn (round 13),
/// each one of Yapfast's own marks after a name: `Solid` the APP tag's face
/// (its colour's ground, white or black words), `Tint` a faint ground of its
/// colour with its words in it, `Plain` its words alone in its colour, as the
/// time after a name. Left out, a coloured tone or own colour is solid and
/// `normal`/`muted` plain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BadgeLook {
    Solid,
    Tint,
    Plain,
}

impl BadgeLook {
    pub fn name(self) -> &'static str {
        match self {
            BadgeLook::Solid => "solid",
            BadgeLook::Tint => "tint",
            BadgeLook::Plain => "plain",
        }
    }

    /// A setting's word (`solid`, `tint`, `plain`, any case) as a look.
    pub fn parse(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "solid" => Some(BadgeLook::Solid),
            "tint" => Some(BadgeLook::Tint),
            "plain" => Some(BadgeLook::Plain),
            _ => None,
        }
    }
}

impl MemberBadge {
    /// The most characters one takes.
    pub const MAX_CHARS: usize = 16;

    /// A badge in `tone` (a member badge may be `danger` too); any other word
    /// becomes `normal`.
    pub fn new(text: &str, tone: &str) -> Self {
        let tone = if TONES.contains(&tone) || tone == "danger" { tone } else { "normal" };
        MemberBadge {
            text: ui::clip(text.trim(), Self::MAX_CHARS),
            tone: tone.to_owned(),
            ..MemberBadge::default()
        }
    }

    /// The same badge on a ground of its own colour: `MemberBadge::new("Mod",
    /// "accent").colour("#eb7396")`. A code that isn't a colour is left out.
    pub fn colour(mut self, colour: &str) -> Self {
        self.colour = own_colour(colour);
        self
    }

    /// The same badge with its words in `colour`; one that isn't is left out.
    pub fn text_colour(mut self, colour: &str) -> Self {
        self.text_colour = own_colour(colour);
        self
    }

    /// The same badge drawn as `look`.
    pub fn look(mut self, look: BadgeLook) -> Self {
        self.look = look.name().to_owned();
        self
    }

    /// The same badge led by one of Yapfast's icons (alone when it has no
    /// words); a name Yapfast lacks is left out.
    pub fn icon(mut self, icon: &str) -> Self {
        if ui::is_icon(icon) {
            self.icon = icon.to_owned();
        }
        self
    }

    /// The same badge with words on hover (one line, clipped to 120 characters).
    pub fn tooltip(mut self, words: &str) -> Self {
        self.tooltip = ui::clip(words.lines().next().unwrap_or_default().trim(), 120);
        self
    }

    /// A badge of pictures alone (at most [`crate::BadgeImage::MAX`]).
    pub fn pictures(images: Vec<crate::BadgeImage>) -> Self {
        MemberBadge { tone: "normal".to_owned(), images: images.into_iter().take(crate::BadgeImage::MAX).collect(), ..MemberBadge::default() }
    }

    /// The answer as the export writes it: `None` for a badge with neither
    /// words nor an icon.
    pub fn into_answer(self) -> Option<Value> {
        if self.text.is_empty() && self.icon.is_empty() && self.images.is_empty() { None } else { json::to_value(self).ok() }
    }
}

/// Where Yapfast draws a person, for an [`Identity`] that applies in some
/// places and not others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// A message's author line, and the badges beside it.
    Message,
    /// Someone mentioned in a message's text.
    Mention,
    /// The member list.
    MemberList,
    /// The people in a call, in the voice list.
    Voice,
    /// Who's typing, above the composer.
    Typing,
    /// Their profile card and full profile.
    Profile,
}

impl Place {
    pub const ALL: [Place; 6] =
        [Place::Message, Place::Mention, Place::MemberList, Place::Voice, Place::Typing, Place::Profile];

    /// The wire's word for it, as a select setting's option can hold.
    pub fn name(self) -> &'static str {
        match self {
            Place::Message => "message",
            Place::Mention => "mention",
            Place::MemberList => "member_list",
            Place::Voice => "voice",
            Place::Typing => "typing",
            Place::Profile => "profile",
        }
    }

    /// The place a word names; `None` for any other.
    pub fn parse(word: &str) -> Option<Place> {
        Place::ALL.into_iter().find(|place| place.name() == word.trim())
    }
}

/// How one person should look (`yf_identity`'s answer), typed. Every field is
/// optional; `places` says where the answer applies (empty for everywhere),
/// and `name_places`, `colour_places` and `avatar_places` each say it for one
/// field in place of `places`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Identity {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// `0xRRGGBB`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_colour: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decoration: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pronouns: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub badges: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<Place>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub name_places: Vec<Place>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colour_places: Vec<Place>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub avatar_places: Vec<Place>,
}

/// Each place once, in the order given.
fn places(list: impl IntoIterator<Item = Place>) -> Vec<Place> {
    let mut out = Vec::new();
    for place in list {
        if !out.contains(&place) {
            out.push(place);
        }
    }
    out
}

impl Identity {
    /// The name to show in place of theirs; a blank one is left out.
    pub fn name(mut self, name: &str) -> Self {
        let name = name.trim();
        self.display_name = (!name.is_empty()).then(|| name.to_owned());
        self
    }

    /// Their name's colour, `0xRRGGBB`.
    pub fn name_colour(mut self, rgb: u32) -> Self {
        self.name_colour = Some(rgb & 0xff_ffff);
        self
    }

    /// Their name's colour from a code (`#rgb`, `#rrggbb`, `#rrggbbaa`); one
    /// that isn't a colour is left out.
    pub fn name_colour_code(mut self, code: &str) -> Self {
        self.name_colour = own_colour(code).and_then(|code| u32::from_str_radix(&code[1..], 16).ok());
        self
    }

    pub fn avatar(mut self, url: &str) -> Self {
        self.avatar = Some(url.to_owned());
        self
    }

    /// Where the whole answer applies: `Identity::default().name("Ada").places([Place::Message, Place::Mention])`.
    pub fn places(mut self, list: impl IntoIterator<Item = Place>) -> Self {
        self.places = places(list);
        self
    }

    /// Where the name applies, in place of `places`.
    pub fn name_places(mut self, list: impl IntoIterator<Item = Place>) -> Self {
        self.name_places = places(list);
        self
    }

    /// Where the name's colour applies, in place of `places`.
    pub fn colour_places(mut self, list: impl IntoIterator<Item = Place>) -> Self {
        self.colour_places = places(list);
        self
    }

    /// Where the avatar applies, in place of `places`.
    pub fn avatar_places(mut self, list: impl IntoIterator<Item = Place>) -> Self {
        self.avatar_places = places(list);
        self
    }

    /// Nothing here changes how the person looks (places alone say nothing).
    pub fn is_empty(&self) -> bool {
        self.display_name.is_none()
            && self.name_colour.is_none()
            && self.avatar.is_none()
            && self.banner.is_none()
            && self.decoration.is_none()
            && self.pronouns.is_none()
            && self.badges.is_empty()
    }

    /// The answer as the export writes it: `None` for nothing.
    pub fn into_answer(self) -> Option<Value> {
        if self.is_empty() { None } else { json::to_value(self).ok() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AuthorBadge, Decoration, Mark};
    use yapfast_pdk::json::json;

    #[test]
    fn own_colours_are_the_codes_yapfast_takes() {
        assert_eq!(own_colour("#5865F2").as_deref(), Some("#5865f2"));
        assert_eq!(own_colour(" #abc ").as_deref(), Some("#aabbcc"));
        assert_eq!(own_colour("#11223344").as_deref(), Some("#112233"), "the alpha left out");
        for bad in ["", "#", "5865f2", "#12345", "#gggggg", "red", "#1234567", "#+12"] {
            assert_eq!(own_colour(bad), None, "{bad}");
        }
    }

    #[test]
    fn marks_and_author_badges_carry_their_own_colours() {
        let answer = Decoration {
            marks: vec![
                Mark::coloured("hi", "#EB7396"),
                Mark::new("there", "bold").colour("#fff").background("#000000ff"),
                Mark::coloured("dropped", "not a colour"),
            ],
            author: vec![
                AuthorBadge::new("OWNER", "accent").colour("#eb7396").text_colour("#ffffff"),
                AuthorBadge::new("plain", "muted").colour("nope"),
            ],
            ..Decoration::default()
        }
        .into_answer()
        .unwrap();
        assert_eq!(
            answer,
            json!({
                "marks": [
                    { "text": "hi", "style": "colour", "colour": "#eb7396" },
                    { "text": "there", "style": "bold", "colour": "#ffffff", "background": "#000000" },
                ],
                "author": [
                    { "text": "OWNER", "tone": "accent", "colour": "#eb7396", "text_colour": "#ffffff" },
                    { "text": "plain", "tone": "muted" },
                ],
            })
        );
        // A colour mark with no colour left would refuse the whole row: only it goes.
        let lone = Decoration { marks: vec![Mark::coloured("x", "bad")], ..Decoration::default() };
        assert!(lone.into_answer().is_none());
    }

    #[test]
    fn annotations_take_a_colour() {
        let typed = Decoration::annotated(Annotation::new(" edited ", "loud").colour("#eb7396"));
        assert_eq!(
            typed.into_answer().unwrap(),
            json!({ "annotation": { "text": "edited", "tone": "muted", "colour": "#eb7396" } })
        );
        let old = Decoration::annotation("hi", "accent").annotation_colour("#123");
        assert_eq!(old.annotation.unwrap(), json!({ "text": "hi", "tone": "accent", "colour": "#112233" }));
        let kept = Decoration::annotation("hi", "accent").annotation_colour("red");
        assert_eq!(kept.annotation.unwrap(), json!({ "text": "hi", "tone": "accent" }));
        assert!(Decoration::default().annotation_colour("#fff").annotation.is_none());
    }

    #[test]
    fn member_badges_write_the_wire_shape() {
        assert_eq!(
            MemberBadge::new("a moderator of this place", "danger").colour("#EB7396").text_colour("#000").into_answer(),
            Some(json!({ "text": "a moderator of …", "tone": "danger", "colour": "#eb7396", "text_colour": "#000000" }))
        );
        assert_eq!(MemberBadge::new("Mod", "loud").into_answer(), Some(json!({ "text": "Mod", "tone": "normal" })));
        assert_eq!(MemberBadge::new("  ", "accent").into_answer(), None);
        assert_eq!(
            MemberBadge::new("a moderator of this place", "accent").text.chars().count(),
            MemberBadge::MAX_CHARS
        );
    }

    #[test]
    fn identities_say_where_they_apply() {
        let answer = Identity::default()
            .name("Ada")
            .name_colour_code("#b0b0ff")
            .places([Place::Message, Place::Profile, Place::Message])
            .colour_places([Place::Message, Place::Mention])
            .into_answer()
            .unwrap();
        assert_eq!(
            answer,
            json!({
                "display_name": "Ada", "name_colour": 0xb0b0ff,
                "places": ["message", "profile"],
                "colour_places": ["message", "mention"],
            })
        );
        let all = Identity::default().avatar("https://cdn.discordapp.com/a.png").avatar_places(Place::ALL);
        assert_eq!(
            all.into_answer().unwrap()["avatar_places"],
            json!(["message", "mention", "member_list", "voice", "typing", "profile"])
        );
        assert_eq!(Identity::default().places([Place::Voice]).into_answer(), None, "places alone say nothing");
        assert_eq!(Identity::default().name("  ").name_colour_code("red").into_answer(), None);
        assert_eq!(Place::parse("member_list"), Some(Place::MemberList));
        assert_eq!(Place::parse("chat"), None);
    }

    #[test]
    fn badges_take_a_look_and_an_icon() {
        assert_eq!(BadgeLook::parse(" Tint "), Some(BadgeLook::Tint));
        assert_eq!(BadgeLook::parse("glow"), None);
        let answer = Decoration::author([
            AuthorBadge::new("BOT", "accent").look(BadgeLook::Tint).icon("bot"),
            AuthorBadge::icon_only("crown", "Server owner", "warning").unwrap(),
            AuthorBadge::new("  ", "accent").icon("rocket"),
        ])
        .into_answer()
        .unwrap();
        assert_eq!(
            answer["author"],
            json!([
                { "text": "BOT", "tone": "accent", "look": "tint", "icon": "bot" },
                { "text": "", "tone": "warning", "tooltip": "Server owner", "icon": "crown" },
            ]),
            "a badge with neither words nor a known icon is dropped, not sent"
        );
        assert!(AuthorBadge::icon_only("rocket", "", "accent").is_none());
        assert_eq!(
            MemberBadge::new("Mod", "accent").look(BadgeLook::Plain).icon("shield").into_answer(),
            Some(json!({ "text": "Mod", "tone": "accent", "look": "plain", "icon": "shield" }))
        );
        assert_eq!(
            MemberBadge::new("", "warning").icon("crown").into_answer(),
            Some(json!({ "text": "", "tone": "warning", "icon": "crown" })),
            "an icon alone is a member badge too"
        );
        assert_eq!(MemberBadge::new("", "warning").icon("rocket").into_answer(), None);
    }
}
