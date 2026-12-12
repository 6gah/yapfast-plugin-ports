//! Image Utilities: View on a sticker's and Copy link, Open link, View and Save as on
//! a custom emoji's menu, and an Image details and gallery row on a picture's
//! that opens a window with the picture's details, a gallery through the
//! conversation's pictures and a zoom. Yapfast's own picture menu already has
//! Copy link, Open link and Save Image, and a click opens its own viewer, so
//! a picture's menu gets only that one row.
//!
//! Re-implemented from the behaviour of BetterDiscord's ImageUtilities
//! (DevilBro, GPL-3.0); no code of it is used. Its reverse image search is
//! the Reverse Image Search port, which already draws a Search row on the
//! same menus, and its avatar and server icon places are View Icons.

use std::collections::HashMap;

use kit::{Decorate, DecorateRequest, Host, form, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::base64;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The picture types the gallery filter names, as its settings do.
pub const IMAGE_TYPES: [&str; 6] = ["jpeg", "jpg", "png", "gif", "webp", "svg"];

/// The settings page, section by section.
const SECTIONS: &[(&str, &[&str])] = &[
    ("General", &["nsfw_mode", "toast"]),
    (
        "Context Menu Settings",
        &["show_view", "places_stickers", "places_emojis"],
    ),
    (
        "Image Viewer Settings",
        &[
            "details",
            "gallery_mode",
            "gallery_range",
            "zoom_mode",
            "zoom_level",
            "pixel_mode",
            "viewer_resize",
        ],
    ),
    (
        "Gallery Filter Settings",
        &[
            "filter_jpeg",
            "filter_jpg",
            "filter_png",
            "filter_gif",
            "filter_webp",
            "filter_svg",
        ],
    ),
    ("Saving", &["save_name_length", "fix_extension"]),
];

/// The address with the size and format Discord's media proxy was asked for
/// taken off (`width`, `height`, `size`, `format`), as the original's
/// Copy link does; any other part, such as a CDN link's signature, stays.
pub fn clean_link(url: &str) -> String {
    let (rest, fragment) = match url.split_once('#') {
        Some((rest, fragment)) => (rest, Some(fragment)),
        None => (url, None),
    };
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let kept: Vec<&str> = query
        .split('&')
        .filter(|part| !part.is_empty())
        .filter(|part| {
            let key = part.split('=').next().unwrap_or("");
            !matches!(key, "width" | "height" | "size" | "format")
        })
        .collect();
    let mut out = path.to_owned();
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    if let Some(fragment) = fragment {
        out.push('#');
        out.push_str(fragment);
    }
    out
}

/// The extension an address or a file name ends in, lowercase.
pub fn extension_of(name: &str) -> Option<String> {
    let bare = name.split(['?', '#']).next().unwrap_or(name);
    let last = bare.rsplit('/').next().unwrap_or(bare);
    let (stem, ext) = last.rsplit_once('.')?;
    (!stem.is_empty()
        && !ext.is_empty()
        && ext.len() <= 8
        && ext.bytes().all(|b| b.is_ascii_alphanumeric()))
    .then(|| ext.to_ascii_lowercase())
}

/// The file signatures the original knows (`None` matches any byte), in its
/// order. The original's 3gp one starts at byte 0, where the box type is at 4.
const SIGNS: &[(&str, &[&[Option<u8>]])] = &[
    (
        "3gp",
        &[&[
            None,
            None,
            None,
            None,
            Some(0x66),
            Some(0x74),
            Some(0x79),
            Some(0x70),
            Some(0x33),
            Some(0x67),
        ]],
    ),
    ("avi", &[&[Some(0x41), Some(0x56), Some(0x49), Some(0x20)]]),
    ("flv", &[&[Some(0x46), Some(0x4C), Some(0x56)]]),
    ("jpeg", &[&[Some(0xFF), Some(0xD8), Some(0xFF), Some(0xEE)]]),
    (
        "jpg",
        &[
            &[Some(0xFF), Some(0xD8), Some(0xFF), Some(0xDB)],
            &[Some(0xFF), Some(0xD8), Some(0xFF), Some(0xE0)],
            &[Some(0xFF), Some(0xD8), Some(0xFF), Some(0xE1)],
            &[Some(0xFF), Some(0xD8), Some(0xFF), Some(0xFE)],
        ],
    ),
    (
        "gif",
        &[
            &[
                Some(0x47),
                Some(0x49),
                Some(0x46),
                Some(0x38),
                Some(0x37),
                Some(0x61),
            ],
            &[
                Some(0x47),
                Some(0x49),
                Some(0x46),
                Some(0x38),
                Some(0x39),
                Some(0x61),
            ],
        ],
    ),
    (
        "mov",
        &[
            &[
                None,
                None,
                None,
                None,
                Some(0x6D),
                Some(0x6F),
                Some(0x6F),
                Some(0x76),
            ],
            &[
                None,
                None,
                None,
                None,
                Some(0x66),
                Some(0x74),
                Some(0x79),
                Some(0x70),
                Some(0x71),
                Some(0x74),
                Some(0x20),
                Some(0x20),
            ],
        ],
    ),
    (
        "mp4",
        &[&[
            None,
            None,
            None,
            None,
            Some(0x66),
            Some(0x74),
            Some(0x79),
            Some(0x70),
        ]],
    ),
    (
        "mpeg-1",
        &[&[Some(0x00), Some(0x00), Some(0x01), Some(0xBA)]],
    ),
    (
        "mpeg-2",
        &[&[Some(0x00), Some(0x00), Some(0x01), Some(0xB3)]],
    ),
    ("ogg", &[&[Some(0x4F), Some(0x67), Some(0x67), Some(0x53)]]),
    (
        "png",
        &[&[
            Some(0x89),
            Some(0x50),
            Some(0x4E),
            Some(0x47),
            Some(0x0D),
            Some(0x0A),
            Some(0x1A),
            Some(0x0A),
        ]],
    ),
    ("svg", &[&[Some(0x3C)]]),
    ("webm", &[&[Some(0x1A), Some(0x45), Some(0xDF), Some(0xA3)]]),
    (
        "webp",
        &[&[
            Some(0x52),
            Some(0x49),
            Some(0x46),
            Some(0x46),
            None,
            None,
            None,
            None,
            Some(0x57),
            Some(0x45),
            Some(0x42),
            Some(0x50),
        ]],
    ),
    (
        "wmv",
        &[
            &[
                Some(0x30),
                Some(0x26),
                Some(0xB2),
                Some(0x75),
                Some(0x8E),
                Some(0x66),
                Some(0xCF),
                Some(0x11),
            ],
            &[
                Some(0xA6),
                Some(0xD9),
                Some(0x00),
                Some(0xAA),
                Some(0x00),
                Some(0x62),
                Some(0xCE),
                Some(0x6C),
            ],
        ],
    ),
];

/// What a file is by its first bytes, as the original names a saved file.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    SIGNS.iter().find_map(|(name, signs)| {
        signs
            .iter()
            .any(|sign| {
                sign.len() <= bytes.len()
                    && sign
                        .iter()
                        .zip(bytes)
                        .all(|(want, got)| want.is_none_or(|want| want == *got))
            })
            .then_some(*name)
    })
}

fn be16(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes([
        *bytes.get(at)?,
        *bytes.get(at + 1)?,
    ])))
}

fn le16(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_le_bytes([
        *bytes.get(at)?,
        *bytes.get(at + 1)?,
    ])))
}

/// A picture's width and height in pixels from its header: PNG, GIF, JPEG
/// and WebP. SVG and anything else has none.
pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let found = match sniff(bytes)? {
        "png" => {
            let word = |at: usize| {
                Some(u32::from_be_bytes([
                    *bytes.get(at)?,
                    *bytes.get(at + 1)?,
                    *bytes.get(at + 2)?,
                    *bytes.get(at + 3)?,
                ]))
            };
            (word(16)?, word(20)?)
        }
        "gif" => (le16(bytes, 6)?, le16(bytes, 8)?),
        "jpg" | "jpeg" => {
            let mut at = 2;
            loop {
                while *bytes.get(at)? != 0xFF {
                    at += 1;
                }
                while *bytes.get(at)? == 0xFF {
                    at += 1;
                }
                let marker = *bytes.get(at)?;
                at += 1;
                if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                    break (be16(bytes, at + 5)?, be16(bytes, at + 3)?);
                }
                if marker == 0xD8 || marker == 0x01 || matches!(marker, 0xD0..=0xD7) {
                    continue;
                }
                at += be16(bytes, at)? as usize;
            }
        }
        "webp" => match bytes.get(12..16)? {
            b"VP8 " => (le16(bytes, 26)? & 0x3FFF, le16(bytes, 28)? & 0x3FFF),
            b"VP8L" => {
                let bits = u32::from_le_bytes([
                    *bytes.get(21)?,
                    *bytes.get(22)?,
                    *bytes.get(23)?,
                    *bytes.get(24)?,
                ]);
                ((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1)
            }
            b"VP8X" => {
                let three = |at: usize| {
                    Some(u32::from_le_bytes([
                        *bytes.get(at)?,
                        *bytes.get(at + 1)?,
                        *bytes.get(at + 2)?,
                        0,
                    ]))
                };
                (three(24)? + 1, three(27)? + 1)
            }
            _ => return None,
        },
        _ => return None,
    };
    (found.0 > 0 && found.1 > 0).then_some(found)
}

/// The most a picture cell draws, a side of it in px (the host's own).
const LARGEST: f64 = 512.0;
/// What a picture cell draws with no size: 240 x 135.
const SMALL: (f64, f64) = (240.0, 135.0);

/// The box the window draws the picture in: Yapfast's small one, the
/// picture's own size, or the biggest a picture cell has, times `zoom`, and
/// never past 512 px a side. The box has the picture's shape (16 by 9 when
/// its size isn't known), so the picture fills it.
pub fn box_size(dims: Option<(u32, u32)>, resize: &str, zoom: f64) -> (u32, u32) {
    let (w, h) = dims.map_or((16.0, 9.0), |(w, h)| (f64::from(w), f64::from(h)));
    let contain = |limit: (f64, f64)| {
        (
            w * (limit.0 / w).min(limit.1 / h),
            h * (limit.0 / w).min(limit.1 / h),
        )
    };
    let base = match (resize, dims) {
        ("original", Some(_)) => (w, h),
        ("window", _) => contain((LARGEST, LARGEST)),
        _ => contain(SMALL),
    };
    let zoom = if zoom.is_finite() { zoom.max(1.0) } else { 1.0 };
    let (mut width, mut height) = (base.0 * zoom, base.1 * zoom);
    let over = (width / LARGEST).max(height / LARGEST);
    if over > 1.0 {
        width /= over;
        height /= over;
    }
    (
        width.round().clamp(8.0, LARGEST) as u32,
        height.round().clamp(8.0, LARGEST) as u32,
    )
}

/// 1.4 MB style sizes.
pub fn sized(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// The name a file is saved under: the original's name cut to `most`
/// characters before its extension, with the extension `ext` gives (the
/// file's own when `ext` is empty), and nothing a save dialog's name refuses.
pub fn saved_name(name: &str, most: usize, ext: &str) -> String {
    let (stem, own) = match name.rsplit_once('.') {
        Some((stem, own)) if !stem.is_empty() && own.len() <= 8 => (stem, own),
        _ => (name, ""),
    };
    let ext = if ext.is_empty() { own } else { ext };
    let clean: String = stem
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':') {
                '_'
            } else {
                c
            }
        })
        .skip_while(|c| *c == '.')
        .take(most.clamp(1, 100))
        .collect();
    let clean = if clean.trim().is_empty() {
        "unknown".to_owned()
    } else {
        clean
    };
    if ext.is_empty() {
        clean
    } else {
        format!("{clean}.{ext}")
    }
}

/// A custom emoji's picture from its reaction key (`name:id`, `a:name:id`),
/// its name for a saved file, and none for a standard emoji.
pub fn emoji_pic(key: &str) -> Option<Pic> {
    let emoji = yapfast_pdk::discord::Emoji::parse(key)?;
    let id = emoji.id.as_deref()?;
    let ext = if emoji.animated { "gif" } else { "png" };
    let name = Some(emoji.name.as_str())
        .filter(|n| !n.is_empty() && *n != id)
        .unwrap_or("emoji");
    Some(Pic {
        id: format!("emoji:{id}"),
        name: format!("{name}.{ext}"),
        bytes: 0,
        url: yapfast_pdk::discord::emoji_url(id, emoji.animated),
    })
}

/// A sticker's picture, as Discord's media proxy serves it.
pub fn sticker_pic(id: &str) -> Option<Pic> {
    let id = kit::text::discord_id(id).unwrap_or(id);
    kit::text::is_snowflake(id).then(|| Pic {
        id: format!("sticker:{id}"),
        name: format!("sticker-{id}.png"),
        bytes: 0,
        url: format!("https://media.discordapp.net/stickers/{id}.png?size=320"),
    })
}

/// A picture of a message, a custom emoji or a sticker.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pic {
    pub id: String,
    pub name: String,
    pub bytes: u64,
    pub url: String,
}

/// An attachment's subject, `d:<id>:<index>`, as the message and the index.
pub fn attachment_subject(subject: &str) -> Option<(String, usize)> {
    let (message, index) = subject.rsplit_once(':')?;
    let index = index.parse().ok()?;
    (!message.is_empty()).then(|| (message.to_owned(), index))
}

/// The picture one attachment of a message answer is, when it has an address.
fn pic_of(file: &Value) -> Option<Pic> {
    let url = file["media"]
        .as_str()
        .filter(|url| url.starts_with("https://"))?;
    Some(Pic {
        id: file["id"].as_str().unwrap_or(url).to_owned(),
        name: file["name"]
            .as_str()
            .filter(|name| !name.is_empty())
            .unwrap_or("image")
            .to_owned(),
        bytes: file["bytes"].as_u64().unwrap_or(0),
        url: url.to_owned(),
    })
}

/// The gallery of a conversation's messages: every picture of a type the
/// filter keeps, oldest first.
pub fn gallery_of(messages: &Value, keeps: impl Fn(&str) -> bool) -> Vec<Pic> {
    let mut rows: Vec<(u64, Vec<Pic>)> = messages
        .as_array()
        .into_iter()
        .flatten()
        .map(|message| {
            let pics = message["attachments"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(pic_of)
                .filter(|pic| extension_of(&pic.name).is_some_and(|ext| keeps(&ext)))
                .collect();
            (message["at"].as_u64().unwrap_or(0), pics)
        })
        .collect();
    rows.sort_by_key(|(at, _)| *at);
    rows.into_iter().flat_map(|(_, pics)| pics).collect()
}

/// What the window is showing.
#[derive(Clone, Debug, Default)]
struct Viewer {
    gallery: Vec<Pic>,
    index: usize,
    dims: Option<(u32, u32)>,
    zoom: f64,
}

#[derive(Default)]
struct ImageUtilities {
    host: Host,
    room: String,
    nsfw: HashMap<String, bool>,
    viewer: Option<Viewer>,
    /// The picture a save is reading the bytes of.
    saving: Option<Pic>,
    /// A file ready to be handed over, for when the click that asked for it
    /// is too old by the time its bytes are here.
    held: Option<(String, String)>,
}

impl ImageUtilities {
    fn say(&self, text: &str) {
        if self.host.boolean("toast") {
            ui::toast(text);
        }
    }

    fn say_done(&self, text: &str) {
        if self.host.boolean("toast") {
            ui::toast_icon(text, "check");
        }
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn is_nsfw(&mut self, room: &str) -> bool {
        if kit::text::is_dm(room) {
            return false;
        }
        if let Some(known) = self.nsfw.get(room) {
            return *known;
        }
        let answer = match self
            .host
            .ask(method::ROOMS_GET, json!({ "room": room }), "room")
        {
            Some(HostReturn::Ok(room)) => room["nsfw"].as_bool(),
            _ => None,
        };
        // An answer that didn't come in time is asked again next row.
        if let Some(nsfw) = answer {
            self.nsfw.insert(room.to_owned(), nsfw);
        }
        answer.unwrap_or(false)
    }

    // ---- The menu rows.

    fn start(&mut self, action: &str, target: &str) {
        let Some((kind, verb)) = action.split_once('.') else {
            return;
        };
        let pic = match kind {
            "sticker" => sticker_pic(target),
            "emoji" => emoji_pic(target),
            "image" => {
                let Some((message, _)) = attachment_subject(target) else {
                    return self.say("That isn't a picture this plugin can read");
                };
                let room = self.open_room();
                return self.ask(
                    method::MESSAGES_GET,
                    json!({ "room": room, "message": message }),
                    &format!("get|{verb}|{target}"),
                );
            }
            _ => return,
        };
        match pic {
            Some(pic) => self.run(verb, pic, false),
            None => self.say("That one has no picture"),
        }
    }

    fn run(&mut self, verb: &str, pic: Pic, gallery: bool) {
        match verb {
            "copy_link" => {
                let link = clean_link(&pic.url);
                self.copy(&link);
            }
            "open_link" => self.open(&clean_link(&pic.url)),
            "view" => self.view(pic, gallery),
            "save" => self.save(pic),
            _ => {}
        }
    }

    fn copy(&mut self, text: &str) {
        match self
            .host
            .ask(method::CLIPBOARD_WRITE, json!({ "text": text }), "copy")
        {
            Some(HostReturn::Denied { .. } | HostReturn::Error { .. }) => {
                self.say("Yapfast couldn't copy the link")
            }
            _ => self.say_done("Link copied"),
        }
    }

    fn open(&mut self, url: &str) {
        if let Some(HostReturn::Denied { .. } | HostReturn::Error { .. }) =
            self.host
                .ask(method::OPEN_URL, json!({ "url": url }), "opened")
        {
            self.say("Yapfast couldn't open the link; use Copy link");
        }
    }

    // ---- The window.

    fn view(&mut self, pic: Pic, gallery: bool) {
        self.viewer = Some(Viewer {
            gallery: vec![pic.clone()],
            index: 0,
            dims: None,
            zoom: 1.0,
        });
        self.draw();
        self.read_dims(&pic);
        if gallery && self.host.boolean("gallery_mode") {
            let room = self.open_room();
            let range: u64 = self.host.string("gallery_range").parse().unwrap_or(100);
            self.ask(
                method::MESSAGES_HISTORY,
                json!({ "room": room, "limit": range.clamp(1, 500) }),
                &format!("history|{}", pic.id),
            );
        }
    }

    /// The picture's size in pixels, from its first bytes, when Yapfast holds it.
    fn read_dims(&mut self, pic: &Pic) {
        self.ask(
            method::MEDIA_GET,
            json!({ "url": pic.url }),
            &format!("dims|{}", pic.id),
        );
    }

    fn current(&self) -> Option<Pic> {
        let viewer = self.viewer.as_ref()?;
        viewer.gallery.get(viewer.index).cloned()
    }

    fn draw(&self) {
        let (Some(viewer), Some(pic)) = (self.viewer.as_ref(), self.current()) else {
            return;
        };
        let mut rows = vec![ui::row([ui::title(&pic.name)])];
        let (width, height) =
            box_size(viewer.dims, &self.host.string("viewer_resize"), viewer.zoom);
        let mut picture = ui::image(&pic.url, &pic.name);
        picture["width"] = json!(width);
        picture["height"] = json!(height);
        if self.host.boolean("pixel_mode") {
            picture["pixelated"] = json!(true);
        }
        rows.push(ui::row([picture]));
        let many = viewer.gallery.len() > 1;
        if many && self.host.boolean("gallery_mode") {
            let mut cells = vec![
                ui::enabled(
                    ui::icon_button("prev", "chevron-left", "Previous image"),
                    viewer.index > 0,
                ),
                ui::enabled(
                    ui::icon_button("next", "chevron-right", "Next image"),
                    viewer.index + 1 < viewer.gallery.len(),
                ),
            ];
            if self.host.boolean("details") {
                cells.push(ui::muted(&format!(
                    "Image {} of {}",
                    viewer.index + 1,
                    viewer.gallery.len()
                )));
            }
            rows.push(ui::row(cells));
        }
        let most = self.host.number("zoom_level");
        if self.host.boolean("zoom_mode") && most > 1.0 {
            rows.push(ui::row([ui::fill(ui::slider(
                "zoom",
                "Zoom",
                viewer.zoom,
                1.0,
                most,
            ))]));
        }
        if self.host.boolean("details") {
            let size = match (viewer.dims, pic.bytes) {
                (Some((w, h)), 0) => format!("{w} \u{d7} {h} px"),
                (Some((w, h)), bytes) => format!("{w} \u{d7} {h} px \u{b7} {}", sized(bytes)),
                (None, 0) => "not known".to_owned(),
                (None, bytes) => sized(bytes),
            };
            rows.push(ui::row([ui::muted(&format!(
                "**Source:** {}",
                ui::clip(&clean_link(&pic.url), 110)
            ))]));
            rows.push(ui::row([ui::muted(&format!("**Size:** {size}"))]));
        }
        rows.push(ui::end_buttons([
            ui::with_icon(ui::secondary("copy", "Copy link"), "chain"),
            ui::with_icon(ui::secondary("open", "Open link"), "external"),
            ui::with_icon(ui::primary("save", "Save as"), "download"),
        ]));
        ui::dialog(ui::tree(rows));
    }

    fn step(&mut self, offset: isize) {
        let Some(viewer) = self.viewer.as_mut() else {
            return;
        };
        let next = viewer
            .index
            .checked_add_signed(offset)
            .filter(|next| *next < viewer.gallery.len());
        let Some(next) = next else { return };
        viewer.index = next;
        viewer.dims = None;
        let pic = viewer.gallery[next].clone();
        self.draw();
        self.read_dims(&pic);
    }

    // ---- Saving.

    fn save(&mut self, pic: Pic) {
        self.saving = Some(pic.clone());
        self.ask(method::MEDIA_GET, json!({ "url": pic.url }), "bytes");
    }

    /// Hands the file to Yapfast's save dialog. A click that is too old by
    /// now (the bytes came late) keeps the file and asks for a new one.
    fn hand_over(&mut self, name: &str, encoded: String) {
        let payload = json!({ "name": name, "bytes_base64": encoded });
        match self
            .host
            .ask(method::FILES_SAVE, payload, &format!("saved|{name}"))
        {
            Some(HostReturn::Denied { .. }) => self.offer_held(),
            Some(HostReturn::Error { message }) => {
                self.held = None;
                self.say(&format!("Couldn't save the image: {message}"));
            }
            _ => {}
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let (kind, rest) = tag.split_once('|').unwrap_or((tag, ""));
        let value = match answer {
            HostReturn::Ok(value) => value,
            // A save refused for want of a fresh click: the window asks for one.
            HostReturn::Denied { .. } if kind == "saved" && self.held.is_some() => {
                return self.offer_held();
            }
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                match kind {
                    "bytes" => {
                        self.saving = None;
                        self.say(&format!("Couldn't save the image: {reason}"));
                    }
                    "saved" => {
                        self.held = None;
                        self.say(&format!("Couldn't save the image: {reason}"));
                    }
                    "get" | "history" => self.say(&format!("Couldn't read the picture: {reason}")),
                    // No size: the window shows the file's bytes only.
                    _ => {}
                }
                return;
            }
            _ => return,
        };
        match kind {
            "get" => {
                let (verb, target) = rest.split_once('|').unwrap_or((rest, ""));
                let files = value["attachments"].as_array().cloned().unwrap_or_default();
                let index = attachment_subject(target).map_or(usize::MAX, |(_, index)| index);
                let file = files
                    .iter()
                    .find(|file| file["id"].as_str() == Some(target))
                    .or_else(|| files.get(index));
                match file.and_then(pic_of) {
                    Some(pic) => self.run(verb, pic, true),
                    None => self.say("That picture has no address to work with"),
                }
            }
            "dims" => {
                if self.current().is_none_or(|pic| pic.id != rest) {
                    return;
                }
                let bytes = value["bytes_base64"]
                    .as_str()
                    .and_then(base64::decode)
                    .unwrap_or_default();
                if let Some(viewer) = self.viewer.as_mut() {
                    viewer.dims = dimensions(&bytes);
                }
                self.draw();
            }
            "history" => {
                let Some(current) = self.current().filter(|pic| pic.id == rest) else {
                    return;
                };
                let keeps = |ext: &str| {
                    let key = format!("filter_{ext}");
                    IMAGE_TYPES.contains(&ext) && self.host.boolean(&key)
                };
                let gallery = gallery_of(&value, keeps);
                if let Some(viewer) = self.viewer.as_mut()
                    && let Some(index) = gallery.iter().position(|pic| pic.id == current.id)
                {
                    viewer.gallery = gallery;
                    viewer.index = index;
                }
                self.draw();
            }
            "bytes" => {
                let Some(pic) = self.saving.take() else {
                    return;
                };
                let encoded = value["bytes_base64"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                let bytes = base64::decode(&encoded).unwrap_or_default();
                let ext = if self.host.boolean("fix_extension") {
                    sniff(&bytes).unwrap_or("")
                } else {
                    ""
                };
                let name = saved_name(
                    &pic.name,
                    self.host.integer("save_name_length").max(1) as usize,
                    ext,
                );
                self.held = Some((name.clone(), encoded.clone()));
                self.hand_over(&name, encoded);
            }
            "saved" => {
                self.held = None;
                if value["saved"].as_bool() == Some(true) {
                    let name = value["name"].as_str().unwrap_or(rest);
                    self.say_done(&format!("Image saved as {name}"));
                }
            }
            _ => {}
        }
    }

    fn offer_held(&self) {
        if let Some((name, _)) = &self.held {
            ui::dialog(ui::tree([
                ui::row([ui::title("Save Image As")]),
                ui::row([ui::muted(&format!(
                    "{name} is ready: Yapfast wants a fresh click before it asks where to put it."
                ))]),
                ui::end_buttons([ui::with_icon(
                    ui::primary("save_held", "Save as"),
                    "download",
                )]),
            ]));
        }
    }
}

impl Decorate for ImageUtilities {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        (self.host.boolean("nsfw_mode") && self.is_nsfw(&request.room))
            .then(|| json!({ "blur_media": true }))
    }
}

impl Plugin for ImageUtilities {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        form::show(
            Some(
                "Details and a gallery for a picture, View sticker for a sticker, and Copy link, Open link, View and Save as for a custom emoji. Yapfast's own picture menu already copies, opens and saves a picture. Reverse image search is the Reverse Image Search plugin's Search row, and an avatar or a server icon is View Icons'.",
            ),
            SECTIONS,
        );
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in &answers.replies {
            self.reply(tag, answer.clone());
        }
        if answers.settings.iter().any(|key| key == "nsfw_mode") {
            kit::redecorate();
        }
        if answers.touched() && self.viewer.is_some() {
            self.draw();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(envelope) = &event {
            let room = event.room().unwrap_or_default().to_owned();
            if let Some(nsfw) = envelope.payload["nsfw"].as_bool() {
                self.nsfw.insert(room.clone(), nsfw);
            }
            self.room = room;
        }
        Ok(())
    }

    fn input(&mut self, ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => {
                // An emoji's menu input carries the emoji, with whether it moves.
                let target = match ctx.emoji() {
                    Some(emoji) if action.starts_with("emoji.") => emoji.markup(),
                    _ => target,
                };
                self.start(&action, &target)
            }
            Input::Dismissed { slot } if slot == "dialog" => {
                self.viewer = None;
                self.held = None;
            }
            Input::Widget {
                slot, id, value, ..
            } if slot == "dialog" => match id.as_str() {
                "prev" => self.step(-1),
                "next" => self.step(1),
                "zoom" => {
                    if let Some(viewer) = self.viewer.as_mut() {
                        viewer.zoom = value.parse().unwrap_or(1.0);
                    }
                    self.draw();
                }
                "copy" => {
                    if let Some(pic) = self.current() {
                        self.copy(&clean_link(&pic.url));
                    }
                }
                "open" => {
                    if let Some(pic) = self.current() {
                        self.open(&clean_link(&pic.url));
                    }
                }
                "save" => {
                    if let Some(pic) = self.current() {
                        self.save(pic);
                    }
                }
                "save_held" => {
                    if let Some((name, encoded)) = self.held.clone() {
                        self.hand_over(&name, encoded);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

yapfast_plugin!(ImageUtilities);
kit::export!(decorate: ImageUtilities);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_lose_their_size_and_format() {
        assert_eq!(
            clean_link(
                "https://media.discordapp.net/attachments/1/2/cat.png?ex=a&is=b&hm=c&width=400&height=300&format=webp"
            ),
            "https://media.discordapp.net/attachments/1/2/cat.png?ex=a&is=b&hm=c"
        );
        assert_eq!(
            clean_link("https://cdn.discordapp.com/emojis/1.png?size=96"),
            "https://cdn.discordapp.com/emojis/1.png"
        );
        assert_eq!(
            clean_link("https://x.test/a.png?keep=1#frag"),
            "https://x.test/a.png?keep=1#frag"
        );
        assert_eq!(
            extension_of("https://x.test/a/Cat.PNG?size=4"),
            Some("png".into())
        );
        assert_eq!(extension_of("https://x.test/a/avatar"), None);
        assert_eq!(extension_of(".hidden"), None);
    }

    #[test]
    fn files_are_known_by_their_first_bytes() {
        assert_eq!(
            sniff(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0]),
            Some("png")
        );
        assert_eq!(sniff(b"GIF89a\x01\x00\x01\x00"), Some("gif"));
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE1, 0, 0]), Some("jpg"));
        assert_eq!(sniff(b"RIFF\x10\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(sniff(b"\0\0\0\x18ftypmp42"), Some("mp4"));
        assert_eq!(sniff(b"\0\0\0\x14ftypqt  "), Some("mov"));
        assert_eq!(sniff(b"<svg xmlns"), Some("svg"));
        assert_eq!(sniff(b"hello"), None);
        assert_eq!(sniff(&[0x89]), None, "too short for a signature");
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = vec![
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
        ];
        out.extend(w.to_be_bytes());
        out.extend(h.to_be_bytes());
        out
    }

    #[test]
    fn sizes_come_from_the_header() {
        assert_eq!(dimensions(&png(1024, 768)), Some((1024, 768)));
        assert_eq!(dimensions(b"GIF89a\x40\x01\xf0\x00"), Some((320, 240)));
        // A JPEG with an APP0 segment before its frame header.
        let mut jpg = vec![
            0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC0, 0, 17, 8, 0x01, 0x2C, 0x02, 0x58,
        ];
        jpg.extend([3, 1, 0x22, 0]);
        assert_eq!(dimensions(&jpg), Some((600, 300)));
        let mut lossy =
            b"RIFF\x00\x00\x00\x00WEBPVP8 \x00\x00\x00\x00\x00\x00\x00\x9d\x01\x2a".to_vec();
        lossy.extend([0x20, 0x01, 0x58, 0x02]);
        assert_eq!(dimensions(&lossy), Some((288, 600)));
        let mut lossless = b"RIFF\x00\x00\x00\x00WEBPVP8L\x00\x00\x00\x00\x2f".to_vec();
        let bits: u32 = 99 | (49 << 14);
        lossless.extend(bits.to_le_bytes());
        assert_eq!(dimensions(&lossless), Some((100, 50)));
        let mut extended = b"RIFF\x00\x00\x00\x00WEBPVP8X\x0a\0\0\0\0\0\0\0".to_vec();
        extended.extend([0xE7, 0x03, 0, 0xF3, 0x01, 0]);
        assert_eq!(dimensions(&extended), Some((1000, 500)));
        assert_eq!(dimensions(b"<svg/>"), None);
        assert_eq!(dimensions(&png(0, 5)), None);
        assert_eq!(dimensions(&[0x89, 0x50]), None, "cut short");
    }

    #[test]
    fn the_picture_box_follows_resize_and_zoom() {
        assert_eq!(box_size(None, "none", 1.0), (240, 135));
        assert_eq!(box_size(Some((1000, 1000)), "none", 1.0), (135, 135));
        assert_eq!(box_size(Some((100, 50)), "original", 1.0), (100, 50));
        assert_eq!(box_size(Some((3000, 2000)), "original", 1.0), (512, 341));
        assert_eq!(box_size(Some((100, 100)), "window", 1.0), (512, 512));
        assert_eq!(box_size(None, "none", 1.5), (360, 203));
        assert_eq!(box_size(None, "none", 20.0), (512, 288));
        assert_eq!(box_size(None, "none", f64::NAN), (240, 135));
    }

    #[test]
    fn saved_names_are_cut_and_corrected() {
        assert_eq!(saved_name("cat.webp", 35, "png"), "cat.png");
        assert_eq!(saved_name("cat.webp", 35, ""), "cat.webp");
        assert_eq!(
            saved_name("a-very-long-name-for-a-picture-indeed.png", 10, "png"),
            "a-very-lon.png"
        );
        assert_eq!(saved_name("a/b\\c:d.png", 35, ""), "a_b_c_d.png");
        assert_eq!(saved_name("..hidden.png", 35, ""), "hidden.png");
        assert_eq!(saved_name("", 35, "png"), "unknown.png");
        assert_eq!(saved_name("noext", 35, "gif"), "noext.gif");
    }

    #[test]
    fn emojis_and_stickers_have_pictures() {
        let emoji = emoji_pic("kekw:123456789012345678").unwrap();
        assert_eq!(
            (emoji.name.as_str(), emoji.url.as_str()),
            (
                "kekw.png",
                "https://cdn.discordapp.com/emojis/123456789012345678.png"
            )
        );
        let moving = emoji_pic("<a:dance:123456789012345678>").unwrap();
        assert_eq!(
            (moving.name.as_str(), moving.url.as_str()),
            (
                "dance.gif",
                "https://cdn.discordapp.com/emojis/123456789012345678.gif"
            )
        );
        assert_eq!(emoji_pic("\u{2764}"), None);
        assert_eq!(
            sticker_pic("749054660769218631").unwrap().url,
            "https://media.discordapp.net/stickers/749054660769218631.png?size=320"
        );
        assert_eq!(sticker_pic("x"), None);
        assert_eq!(attachment_subject("d:123:2"), Some(("d:123".into(), 2)));
        assert_eq!(attachment_subject("nothing"), None);
    }

    #[test]
    fn a_gallery_is_the_pictures_of_the_wanted_types_oldest_first() {
        let history = json!([
            { "id": "d:3", "at": 30, "attachments": [{ "id": "d:3:0", "name": "c.png", "bytes": 3, "media": "https://cdn.discordapp.com/c.png" }] },
            { "id": "d:2", "at": 20, "attachments": [
                { "id": "d:2:0", "name": "b.gif", "bytes": 2, "media": "https://cdn.discordapp.com/b.gif" },
                { "id": "d:2:1", "name": "notes.txt", "bytes": 2, "media": "https://cdn.discordapp.com/notes.txt" },
                { "id": "d:2:2", "name": "d.webp", "bytes": 2, "media": "discord://nothing" }
            ] },
            { "id": "d:1", "at": 10, "attachments": [{ "id": "d:1:0", "name": "a.jpg", "bytes": 1, "media": "https://cdn.discordapp.com/a.jpg" }] }
        ]);
        let all = gallery_of(&history, |ext| IMAGE_TYPES.contains(&ext));
        assert_eq!(
            all.iter().map(|pic| pic.id.as_str()).collect::<Vec<_>>(),
            ["d:1:0", "d:2:0", "d:3:0"]
        );
        let no_gifs = gallery_of(&history, |ext| IMAGE_TYPES.contains(&ext) && ext != "gif");
        assert_eq!(no_gifs.len(), 2);
    }

    #[test]
    fn every_setting_is_on_the_page() {
        assert!(
            form::missing(MANIFEST, SECTIONS).is_empty(),
            "{:?}",
            form::missing(MANIFEST, SECTIONS)
        );
    }
}
