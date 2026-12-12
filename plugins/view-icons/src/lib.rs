//! View icons: rows on a person's and a server's menu that show a picture of
//! their avatar, server avatar, banner or icon, with the file at full size.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's ViewIcons and
//! BetterDiscord's ViewProfilePicture (GPL-3.0); no code of them is used. The
//! addresses come from `people.get`, `people.member`, `people.profile` and
//! `servers.list`; the file's type and size are rewritten in the address as
//! the originals do.

use kit::{Host, form, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The most a picture cell shows: 512 px a side (the host takes 8 to 512).
const PICTURE_SIDE: u32 = 512;
/// A banner is shown at Discord's 5:2 ratio at that width.
const BANNER_HEIGHT: u32 = 205;

/// Whether a Discord CDN address is a moving picture: an `a_` hash, a GIF, or
/// the `animated=true` the originals look for.
pub fn is_animated(url: &str) -> bool {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let file = path.rsplit('/').next().unwrap_or("");
    file.starts_with("a_") || file.ends_with(".gif") || query.split('&').any(|part| part == "animated=true")
}

/// The address as a file of `format` (`animated_format` for a moving picture)
/// `size` pixels wide, the way the originals rewrite it: the extension is
/// replaced, `size` set, and every other query part kept.
pub fn restyled(url: &str, format: &str, animated_format: &str, size: &str) -> String {
    let animated = is_animated(url);
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let wanted = if animated { animated_format } else { format };
    let path = match path.rsplit_once('.') {
        Some((stem, ext)) if !ext.contains('/') && matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "gif") => format!("{stem}.{wanted}"),
        _ => path.to_owned(),
    };
    let mut parts: Vec<&str> = query.split('&').filter(|part| !part.is_empty() && !part.starts_with("size=")).collect();
    let size = format!("size={size}");
    parts.push(&size);
    format!("{path}?{}", parts.join("&"))
}

/// The file type and size an address names, for a line under the picture.
pub fn describe(url: &str) -> String {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let kind = path.rsplit('.').next().unwrap_or("").to_uppercase();
    let size = query.split('&').find_map(|part| part.strip_prefix("size="));
    match size {
        Some(size) => format!("{kind}, {size} px"),
        None => kind,
    }
}

pub fn hex(colour: u32) -> String {
    format!("#{:06x}", colour & 0xFF_FFFF)
}

/// What a row opens: the picture as Yapfast has it, its words, and its colour.
#[derive(Clone, Default)]
struct View {
    title: String,
    /// The address Yapfast shows in the window (empty for a colour alone).
    shown: String,
    /// The address the buttons open and copy.
    full: String,
    colour: Option<u32>,
    /// A banner is wide: the window shows it at 512 x 205, not square.
    banner: bool,
}

#[derive(Default)]
struct ViewIcons {
    host: Host,
    room: String,
    view: View,
    /// The person's own avatar and name, while their server avatar is asked.
    base: (String, String),
}

fn name_of(value: &Value) -> String {
    value["display_name"].as_str().filter(|n| !n.is_empty()).or(value["name"].as_str()).unwrap_or("They").to_owned()
}

impl ViewIcons {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn server(&mut self) -> Option<String> {
        self.open_room();
        kit::text::room_parts(&self.room).map(|(server, _)| server.to_owned()).filter(|server| server != "@me")
    }

    fn full_of(&self, url: &str) -> String {
        let size = if self.host.boolean("full_size") { "4096".to_owned() } else { self.host.string("size") };
        restyled(url, &self.host.string("format"), &self.host.string("animated_format"), &size)
    }

    fn say(&self, text: &str) {
        if self.host.boolean("toast") {
            ui::toast(text);
        }
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn start(&mut self, action: &str, target: &str) {
        match action {
            "avatar" | "server_avatar" => {
                self.ask(method::PEOPLE_GET, json!({ "person": target }), &format!("{action}:{target}"));
            }
            "banner" => {
                let payload = json!({ "person": target });
                self.ask(method::PEOPLE_PROFILE, payload, "banner");
            }
            // A server's menu hands `discord:<guild>`; servers.list ids are the bare guild.
            "icon" => self.ask(method::SERVERS_LIST, json!({}), &format!("icon:{}", kit::text::server_id(target))),
            _ => {}
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let value = match answer {
            HostReturn::Ok(value) => value,
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                if tag == "open" || tag == "copy" {
                    self.say(&format!("Couldn't do that: {reason}"));
                } else {
                    self.say(&format!("Couldn't read the picture: {reason}"));
                }
                return;
            }
            _ => return,
        };
        if tag == "open" || tag == "copy" || tag == "colour" {
            return;
        }
        let (kind, subject) = tag.split_once(':').unwrap_or((tag, ""));
        match kind {
            "avatar" => {
                let name = name_of(&value);
                match value["avatar"].as_str().filter(|a| !a.is_empty()) {
                    Some(url) => self.offer(format!("{name}'s avatar"), url, None),
                    None => self.say(&format!("{name} has no avatar to show")),
                }
            }
            "server_avatar" => {
                // Their main avatar first, then the server's view of them.
                self.base = (value["avatar"].as_str().unwrap_or_default().to_owned(), name_of(&value));
                match self.server() {
                    Some(server) => self.ask(method::PEOPLE_MEMBER, json!({ "server": server, "person": subject }), "member"),
                    None => self.say("This isn't a server, so there is no server avatar"),
                }
            }
            "member" => {
                let (base, name) = self.base.clone();
                match value["avatar"].as_str().filter(|a| !a.is_empty() && **a != *base) {
                    Some(url) => self.offer(format!("{name}'s server avatar"), url, None),
                    None => self.say(&format!("{name} has no server avatar here")),
                }
            }
            "banner" => {
                let name = name_of(&value);
                let url = value["banner"].as_str().filter(|b| !b.is_empty());
                let colour = value["accent"].as_u64().map(|c| c as u32);
                let colour = match self.host.string("banner_colour").as_str() {
                    "always" => colour,
                    "never" => None,
                    _ if url.is_none() => colour,
                    _ => None,
                };
                match (url, colour) {
                    (Some(url), colour) => {
                        self.offer(format!("{name}'s banner"), url, colour);
                    }
                    (None, Some(colour)) => self.offer_colour(format!("{name}'s banner colour"), colour),
                    (None, None) => self.say(&format!("{name} has no banner to show")),
                }
            }
            "icon" => {
                let found = value.as_array().and_then(|all| all.iter().find(|s| s["id"].as_str() == Some(subject)));
                let name = found.and_then(|s| s["name"].as_str()).unwrap_or("This server").to_owned();
                match found.and_then(|s| s["icon"].as_str()).filter(|i| !i.is_empty()) {
                    Some(url) => self.offer(format!("{name}'s icon"), url, None),
                    None => self.say(&format!("{name} has no icon to show")),
                }
            }
            _ => {}
        }
    }

    fn offer(&mut self, title: String, url: &str, colour: Option<u32>) {
        let banner = title.ends_with("'s banner");
        self.view = View { title, shown: url.to_owned(), full: self.full_of(url), colour, banner };
        self.act();
    }

    fn offer_colour(&mut self, title: String, colour: u32) {
        self.view = View { title, shown: String::new(), full: String::new(), colour: Some(colour), banner: false };
        self.act();
    }

    /// What the chosen row does by the "A row opens" setting.
    fn act(&mut self) {
        match self.host.string("click").as_str() {
            "browser" if !self.view.full.is_empty() => {
                if !self.open_full() {
                    self.window();
                }
            }
            "copy" => {
                let text = if self.view.full.is_empty() { self.view.colour.map(hex).unwrap_or_default() } else { self.view.full.clone() };
                if !self.copy(&text) {
                    self.window();
                }
            }
            _ => self.window(),
        }
    }

    /// Opens the full-size file. `false` when Yapfast turned the call down.
    fn open_full(&mut self) -> bool {
        let url = self.view.full.clone();
        !matches!(self.host.ask(method::OPEN_URL, json!({ "url": url }), "open"), Some(HostReturn::Denied { .. } | HostReturn::Error { .. }))
    }

    fn copy(&mut self, text: &str) -> bool {
        match self.host.ask(method::CLIPBOARD_WRITE, json!({ "text": text }), "copy") {
            Some(HostReturn::Denied { .. } | HostReturn::Error { .. }) => false,
            _ => {
                self.say("Copied to clipboard");
                true
            }
        }
    }

    fn window(&self) {
        let view = &self.view;
        let mut rows = vec![ui::row([ui::title(&view.title)])];
        if !view.shown.is_empty() {
            // The picture's cell takes up to 512 px a side (the default box is
            // 240 x 135), so the window asks for the file at that size too.
            let mut picture = ui::image(&restyled(&view.shown, &self.host.string("format"), &self.host.string("animated_format"), "512"), &view.title);
            picture["width"] = json!(PICTURE_SIDE);
            picture["height"] = json!(if view.banner { BANNER_HEIGHT } else { PICTURE_SIDE });
            rows.push(ui::row([picture]));
            if self.host.boolean("details") {
                rows.push(ui::row([ui::muted(&format!("Opens as {}", describe(&view.full)))]));
            }
        }
        if let Some(colour) = view.colour {
            rows.push(ui::row([ui::swatch(&hex(colour), ""), ui::code(&hex(colour)), ui::small(ui::secondary("copy_colour", "Copy colour"))]));
        }
        let mut buttons = Vec::new();
        if !view.full.is_empty() {
            buttons.push(ui::secondary("copy", "Copy link"));
            buttons.push(ui::primary("open", "Open full size"));
        }
        if !buttons.is_empty() {
            rows.push(ui::end_buttons(buttons));
        }
        ui::dialog(ui::tree(rows));
    }
}

impl Plugin for ViewIcons {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        form::show(
            Some("Rows on a person's and a server's menu that show their avatar, banner or icon."),
            &[
                ("Picture", &["format", "animated_format", "full_size", "size"]),
                ("When you choose a row", &["click", "details", "toast"]),
                ("Rows", &["show_avatar", "show_server_avatar", "show_banner", "show_icon", "banner_colour"]),
            ],
        );
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => self.start(&action, &target),
            Input::Widget { slot, id, .. } if slot == "dialog" => match id.as_str() {
                "open" => {
                    if !self.open_full() {
                        self.say("Yapfast couldn't open the link; use Copy link");
                    }
                }
                "copy" => {
                    let text = self.view.full.clone();
                    if !self.copy(&text) {
                        self.say("Yapfast couldn't copy the link");
                    }
                }
                "copy_colour" => {
                    let text = self.view.colour.map(hex).unwrap_or_default();
                    if !self.copy(&text) {
                        self.say("Yapfast couldn't copy the colour");
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

yapfast_plugin!(ViewIcons);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let png = "https://cdn.discordapp.com/avatars/1/abc.png?size=128";
        assert_eq!(restyled(png, "webp", "webp", "1024"), "https://cdn.discordapp.com/avatars/1/abc.webp?size=1024");
        assert_eq!(restyled(png, "jpg", "webp", "4096"), "https://cdn.discordapp.com/avatars/1/abc.jpg?size=4096");
        let moving = "https://cdn.discordapp.com/avatars/1/a_abc.webp?size=80&animated=true";
        assert_eq!(restyled(moving, "png", "gif", "512"), "https://cdn.discordapp.com/avatars/1/a_abc.gif?animated=true&size=512");
        assert_eq!(restyled("https://cdn.discordapp.com/icons/2/x.webp", "png", "webp", "256"), "https://cdn.discordapp.com/icons/2/x.png?size=256");
        assert_eq!(restyled("https://cdn.discordapp.com/embed/avatars/0", "png", "webp", "256"), "https://cdn.discordapp.com/embed/avatars/0?size=256");
        assert!(is_animated("https://x/avatars/1/a_b.png") && is_animated("https://x/b.gif?size=1") && !is_animated("https://x/b.png"));
        assert_eq!(describe("https://x/b.webp?size=4096"), "WEBP, 4096 px");
        assert_eq!(hex(0x5865f2), "#5865f2");
    }
}
