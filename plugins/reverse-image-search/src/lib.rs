//! Reverse Image Search: a picture's menu row that looks the picture up on
//! reverse image search engines.
//!
//! Re-implemented from the behaviour of Vencord's ReverseImageSearch (GPL-3.0)
//! and the search part of BetterDiscord's ImageUtilities (DevilBro); no code
//! of either is used. Vencord's engines are on by default, ImageUtilities'
//! extra ones can be turned on, and you can add your own. The row opens a list
//! of the engines that are on, or goes straight to all of them or to one.

use kit::{Host, field, flag, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The built-in engines: (setting key, name, address with `{url}`).
pub const ENGINES: &[(&str, &str, &str)] = &[
    ("google_lens", "Google", "https://lens.google.com/uploadbyurl?url={url}"),
    ("yandex", "Yandex", "https://yandex.com/images/search?rpt=imageview&url={url}"),
    ("saucenao", "SauceNAO", "https://saucenao.com/search.php?url={url}"),
    ("iqdb", "IQDB", "https://iqdb.org/?url={url}"),
    ("bing", "Bing", "https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:{url}"),
    ("tineye", "TinEye", "https://tineye.com/search?url={url}"),
    ("imgops", "ImgOps", "https://imgops.com/start?url={url}"),
    ("google", "Google Images", "https://www.google.com/searchbyimage?sbisrc=cr_1&image_url={url}"),
    ("baidu", "Baidu", "https://image.baidu.com/pcdutu?queryImageUrl={url}"),
    ("sogou", "Sogou", "https://pic.sogou.com/ris?flag=1&drag=0&query={url}"),
    ("karmadecay", "KarmaDecay (Reddit)", "https://karmadecay.com/search?q={url}"),
    ("tracemoe", "trace.moe (anime scenes)", "https://trace.moe/?url={url}"),
    ("ascii2d", "ascii2d", "https://ascii2d.net/search/url/{url}"),
];

/// One engine to offer: its name and its address with `{url}` (or `{raw}`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Engine {
    pub name: String,
    pub address: String,
}

/// The address an engine opens for a picture: `{url}` becomes the picture's
/// address percent-encoded, `{raw}` the address as it is, and a template with
/// neither gets the encoded address on its end.
pub fn search_address(template: &str, picture: &str) -> Option<String> {
    let template = template.trim();
    if !(template.starts_with("https://") || template.starts_with("http://")) {
        return None;
    }
    let encoded = kit::text::url_encode(picture);
    Some(if template.contains("{url}") || template.contains("{raw}") {
        kit::text::fill(template, &[("url", &encoded), ("raw", picture)])
    } else {
        format!("{template}{encoded}")
    })
}

/// Where a menu's subject points: a picture of a message (`<message>:<index>`),
/// a sticker by id, or a server's icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    Attachment { message: String, index: usize, id: String },
    Sticker(String),
    Server(String),
    /// A person's avatar, by id.
    Avatar(String),
    /// A custom emoji, by its key (`name:id`) or its markup (`<a:name:id>`).
    Emoji(String),
}

/// A custom emoji's picture from its key (`name:id`, `<a:name:id>`), as
/// ImageUtilities' "Custom Emojis/Emotes" place; a standard emoji has none.
pub fn emoji_address(key: &str) -> Option<String> {
    let emoji = yapfast_pdk::discord::Emoji::parse(key)?;
    emoji.url.or_else(|| emoji.id.map(|id| yapfast_pdk::discord::emoji_url(&id, emoji.animated)))
}

/// An attachment's subject, `d:<id>:<index>`, as the message and the index.
pub fn attachment(subject: &str) -> Option<Wanted> {
    let (message, index) = subject.rsplit_once(':')?;
    let index = index.parse().ok()?;
    (!message.is_empty()).then(|| Wanted::Attachment { message: message.to_owned(), index, id: subject.to_owned() })
}

/// An avatar's address at the biggest size, as a still PNG unless it is
/// animated: the CDN takes the format and `size` as asked, and a search engine
/// wants the picture itself, not Yapfast's small copy.
pub fn avatar_address(avatar: &str) -> Option<String> {
    let lower = avatar.to_ascii_lowercase();
    if !(lower.starts_with("https://cdn.discordapp.com/") || lower.starts_with("https://media.discordapp.net/")) {
        return None;
    }
    let bare = avatar.split(['?', '#']).next().unwrap_or(avatar);
    let bare = match bare.strip_suffix(".webp") {
        Some(stem) => format!("{stem}.png"),
        None => bare.to_owned(),
    };
    Some(format!("{bare}?size=1024"))
}

/// A sticker's picture, as Discord's media proxy serves it.
pub fn sticker_address(id: &str) -> Option<String> {
    let id = kit::text::discord_id(id).unwrap_or(id);
    kit::text::is_snowflake(id).then(|| format!("https://media.discordapp.net/stickers/{id}.png?size=320"))
}

#[derive(Default)]
struct Search {
    host: Host,
    room: String,
    /// The picture the open dialog is about, and what it offers.
    picture: String,
    offered: Vec<Engine>,
}

impl Search {
    /// The engines that are on: the built-in ones in order, then your own.
    fn engines(&self) -> Vec<Engine> {
        let mut out: Vec<Engine> = ENGINES
            .iter()
            .filter(|(key, _, _)| self.host.boolean(key))
            .map(|(_, name, address)| Engine { name: (*name).to_owned(), address: (*address).to_owned() })
            .collect();
        for row in self.host.rows("custom") {
            let name = field(&row, "name");
            let address = field(&row, "url");
            if flag(&row, "on", true) && !address.trim().is_empty() {
                let name = if name.trim().is_empty() { address.clone() } else { name };
                out.push(Engine { name, address });
            }
        }
        out
    }

    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn start(&mut self, wanted: Wanted) {
        match wanted {
            Wanted::Attachment { message, index, id } => {
                let tag = format!("message:{index}:{id}");
                let room = self.open_room();
                if let Some(answer) = self.host.ask(method::MESSAGES_GET, json!({ "room": room, "message": message }), &tag) {
                    self.reply(&tag, answer);
                }
            }
            Wanted::Emoji(key) => match emoji_address(&key) {
                Some(address) => self.found(&address, "this emoji"),
                None => ui::toast("That emoji has no picture to search"),
            },
            Wanted::Sticker(id) => match sticker_address(&id) {
                Some(address) => self.found(&address, "this sticker"),
                None => ui::toast("That sticker has no picture to search"),
            },
            Wanted::Avatar(person) => {
                let tag = format!("avatar:{person}");
                if let Some(answer) = self.host.ask(method::PEOPLE_GET, json!({ "person": person }), &tag) {
                    self.reply(&tag, answer);
                }
            }
            Wanted::Server(server) => {
                let tag = format!("servers:{server}");
                if let Some(answer) = self.host.ask(method::SERVERS_LIST, json!({}), &tag) {
                    self.reply(&tag, answer);
                }
            }
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let value = match answer {
            HostReturn::Ok(value) => value,
            HostReturn::Error { message } | HostReturn::Denied { reason: message } => {
                ui::toast(&format!("Couldn't find the picture: {message}"));
                return;
            }
            _ => return,
        };
        if let Some(rest) = tag.strip_prefix("message:") {
            let (index, id) = rest.split_once(':').unwrap_or((rest, ""));
            let index: usize = index.parse().unwrap_or(usize::MAX);
            let files = value["attachments"].as_array().cloned().unwrap_or_default();
            // By the attachment's own id first, which is the menu's subject.
            let file = files
                .iter()
                .find(|file| file["id"].as_str() == Some(id))
                .or_else(|| files.get(index));
            match file.and_then(|file| Some((file["media"].as_str()?.to_owned(), file["name"].as_str().unwrap_or("this picture").to_owned()))) {
                Some((address, name)) if address.starts_with("https://") => self.found(&address, &name),
                _ => ui::toast("That picture has no address a search engine could open"),
            }
        } else if tag.starts_with("avatar:") {
            let name = value["display_name"].as_str().or(value["name"].as_str()).unwrap_or("this person");
            match value["avatar"].as_str().and_then(avatar_address) {
                Some(address) => self.found(&address, &format!("{name}'s avatar")),
                None => ui::toast(&format!("Yapfast has no picture of {name}'s avatar to search")),
            }
        } else if let Some(server) = tag.strip_prefix("servers:") {
            let bare = kit::text::discord_id(server).unwrap_or(server);
            let icon = value.as_array().into_iter().flatten().find_map(|one| {
                let id = one["id"].as_str()?;
                (kit::text::discord_id(id).unwrap_or(id) == bare).then(|| (one["icon"].as_str().map(str::to_owned), one["name"].as_str().unwrap_or("this server").to_owned()))
            });
            match icon {
                Some((Some(address), name)) => {
                    let sized = if address.contains('?') { address } else { format!("{address}?size=1024") };
                    self.found(&sized, &format!("{name}'s icon"))
                }
                Some((None, _)) => ui::toast("That server has no icon"),
                None => ui::toast("Yapfast doesn't know that server"),
            }
        }
    }

    /// The picture is known: open the engines, or offer them.
    fn found(&mut self, picture: &str, what: &str) {
        let engines = self.engines();
        if engines.is_empty() {
            ui::toast("No search engine is on: turn some on in the plugin's settings");
            return;
        }
        let row = self.host.string("row");
        match row.as_str() {
            "all" => self.open_all(picture, what, &engines),
            "pick" => self.offer(picture, what, engines),
            key => match ENGINES.iter().find(|(k, _, _)| *k == key) {
                Some((_, name, address)) => {
                    if !self.open(picture, &Engine { name: (*name).to_owned(), address: (*address).to_owned() }) {
                        self.offer(picture, what, engines);
                    }
                }
                None => self.offer(picture, what, engines),
            },
        }
    }

    /// Vencord's Search Image submenu as a dialog: each engine a row, then All.
    fn offer(&mut self, picture: &str, what: &str, engines: Vec<Engine>) {
        let mut rows = vec![
            ui::row([ui::title("Search Image")]),
            ui::row([ui::muted(&ui::clip(what, 120))]),
        ];
        rows.extend(engines.iter().enumerate().map(|(index, engine)| {
            ui::row([ui::glyph("search", "muted"), ui::list_choice(&format!("engine.{index}"), "", &engine.name, "", false, false)])
        }));
        if self.host.boolean("all_row") && engines.len() > 1 {
            rows.push(ui::row([ui::glyph("globe", "muted"), ui::tip(ui::list_choice("engine.all", "", "All", "", false, false), "Open every engine that is on, each in its own tab")]));
        }
        self.picture = picture.to_owned();
        self.offered = engines;
        ui::dialog(ui::tree(rows));
    }

    /// Opens one engine; false when Yapfast refused because the click is too
    /// old by now (the server list answered late), which the list then asks
    /// again.
    fn open(&mut self, picture: &str, engine: &Engine) -> bool {
        match search_address(&engine.address, picture) {
            Some(url) => !matches!(self.host.ask(method::OPEN_URL, json!({ "url": url }), "opened"), Some(HostReturn::Denied { .. })),
            None => {
                ui::toast(&format!("{}'s address doesn't start with https://", engine.name));
                true
            }
        }
    }

    fn open_all(&mut self, picture: &str, what: &str, engines: &[Engine]) {
        for engine in engines {
            if !self.open(picture, engine) {
                return self.offer(picture, what, engines.to_vec());
            }
        }
    }

    fn page(&self) {
        let builtin: Vec<&str> = ENGINES.iter().map(|(key, _, _)| *key).collect();
        // The notes go in one intro line: a muted row between a caption and
        // its form would split the group into two cards.
        let mut rows = vec![ui::row([ui::muted(
            "A picture's, a sticker's, a reaction's (custom emoji), a server's and a person's menu get a Search row. Each engine is sent the picture's address, never the picture or anything else.",
        )])];
        rows.extend(ui::group("The menu row", [ui::row([ui::settings_form(&["row", "all_row"])])]));
        rows.extend(ui::group("Reverse Image Search Engines", [ui::row([ui::settings_form(&builtin)])]));
        rows.extend(ui::group("Your own engines", [ui::row([ui::settings_form(&["custom"])])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for Search {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.page();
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

    fn input(&mut self, ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => {
                let wanted = match action.as_str() {
                    "image" => attachment(&target),
                    "sticker" => Some(Wanted::Sticker(target)),
                    "server" => Some(Wanted::Server(target)),
                    "avatar" => Some(Wanted::Avatar(target)),
                    // The menu input carries the emoji with its picture's address and whether it moves.
                    "emoji" => Some(Wanted::Emoji(ctx.emoji().map_or(target, |emoji| emoji.markup()))),
                    _ => None,
                };
                match wanted {
                    Some(wanted) => self.start(wanted),
                    None => ui::toast("That isn't a picture this plugin can search"),
                }
            }
            Input::Widget { slot, id, .. } if slot == "settings.page" && id == "#opened" => self.page(),
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                let picture = self.picture.clone();
                if id == "engine.all" {
                    let engines = self.offered.clone();
                    self.open_all(&picture, "This picture", &engines);
                } else if let Some(engine) = id.strip_prefix("engine.").and_then(|n| n.parse::<usize>().ok()).and_then(|n| self.offered.get(n)).cloned() {
                    self.open(&picture, &engine);
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Search);

#[cfg(test)]
mod tests {
    #[test]
    fn a_custom_emojis_picture() {
        assert_eq!(super::emoji_address("kekw:123456789012345678").as_deref(), Some("https://cdn.discordapp.com/emojis/123456789012345678.png"));
        assert_eq!(super::emoji_address("<a:dance:123456789012345678>").as_deref(), Some("https://cdn.discordapp.com/emojis/123456789012345678.gif"));
        assert_eq!(super::emoji_address("\u{2764}"), None);
    }

    use super::*;

    #[test]
    fn addresses() {
        let picture = "https://cdn.discordapp.com/attachments/1/2/cat.png?ex=a&hm=b";
        assert_eq!(
            search_address("https://lens.google.com/uploadbyurl?url={url}", picture).unwrap(),
            "https://lens.google.com/uploadbyurl?url=https%3A%2F%2Fcdn.discordapp.com%2Fattachments%2F1%2F2%2Fcat.png%3Fex%3Da%26hm%3Db"
        );
        assert_eq!(search_address("https://x.test/s/{raw}", picture).unwrap(), format!("https://x.test/s/{picture}"));
        assert_eq!(search_address("https://x.test/?q=", "a b").unwrap(), "https://x.test/?q=a%20b");
        assert_eq!(search_address("javascript:alert(1)", picture), None);
        for (_, _, address) in ENGINES {
            assert!(address.starts_with("https://") && address.contains("{url}"));
        }
    }

    #[test]
    fn subjects() {
        assert_eq!(attachment("d:123:2"), Some(Wanted::Attachment { message: "d:123".into(), index: 2, id: "d:123:2".into() }));
        assert_eq!(attachment("nothing"), None);
        assert_eq!(sticker_address("749054660769218631").unwrap(), "https://media.discordapp.net/stickers/749054660769218631.png?size=320");
        assert_eq!(sticker_address("x"), None);
        assert_eq!(
            avatar_address("https://cdn.discordapp.com/avatars/1/abc.webp?size=128").as_deref(),
            Some("https://cdn.discordapp.com/avatars/1/abc.png?size=1024")
        );
        assert_eq!(avatar_address("https://cdn.discordapp.com/avatars/1/a_abc.gif").as_deref(), Some("https://cdn.discordapp.com/avatars/1/a_abc.gif?size=1024"));
        assert_eq!(avatar_address("https://example.com/a.png"), None);
    }
}
