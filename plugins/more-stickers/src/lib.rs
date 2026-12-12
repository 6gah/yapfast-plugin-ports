//! More Stickers: sticker and emoji packs from LINE in a tab of the picker.
//!
//! Re-implemented from the behaviour of Equicord's MoreStickers (GPL-3.0); no
//! code of it is used. A pack is added by its LINE store link: its list comes
//! from LINE's own product file on its CDN, and its name from the product
//! file or the store page. The picker's own tab for this plugin shows the packs as tiles
//! (pictures from LINE's CDN, which the manifest lists for `images.web`), with
//! search, recently used and favourites; a pick fetches the sticker and sends
//! it as a picture with `messages.attach` (the fetched body handed over by its
//! id when it is large), or sends or inserts its link. Packs also come from,
//! and go to, MoreStickers' `.stickerpack` files.

pub mod packs;

use kit::{Host, body_text, ui};
use packs::{Line, Pack, Sticker, line_pack, reachable, small};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::base64;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Stickers drawn on one page of the tab.
const PER_PAGE: usize = 40;
/// Packs drawn as tiles across the tab's top.
const MOST_PACKS: usize = 24;
/// How long after a click a send still counts as the person's.
const GESTURE_MS: u64 = 4_500;
/// One save carries about this much once encoded.
const MOST_SAVED: usize = 740 << 10;

#[derive(Clone, Debug, PartialEq, Eq)]
enum View {
    Recent,
    Favourites,
    Pack(usize),
}

/// A pack being added: its link, and the product file once read.
#[derive(Clone, Debug)]
struct Adding {
    line: Line,
    meta: Option<Value>,
}

/// A send waiting: where, and the file once fetched.
#[derive(Clone, Debug)]
struct Sending {
    room: String,
    name: String,
    file: Option<Value>,
    body: Option<u64>,
}

/// A file name for a sticker: its title, or its id, and the picture's kind.
pub fn file_name(sticker: &Sticker, url: &str) -> String {
    let base = if sticker.title.trim().is_empty() { sticker.id.clone() } else { sticker.title.clone() };
    let base: String = base.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(60).collect();
    let ext = url.split(['?', ';', '#']).next().and_then(|path| path.rsplit_once('.')).map(|(_, ext)| ext.to_ascii_lowercase()).filter(|ext| matches!(ext.as_str(), "png" | "gif" | "jpg" | "jpeg" | "webp")).unwrap_or_else(|| "png".to_owned());
    format!("{}.{ext}", if base.is_empty() { "sticker".to_owned() } else { base })
}

/// The stickers a search finds: its words in a sticker's title or its pack's.
pub fn search<'a>(packs: &'a [Pack], query: &str) -> Vec<&'a Sticker> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    packs
        .iter()
        .flat_map(|pack| {
            let pack_hit = pack.title.to_lowercase().contains(&query);
            let query = query.clone();
            pack.stickers.iter().filter(move |sticker| pack_hit || sticker.title.to_lowercase().contains(&query))
        })
        .take(200)
        .collect()
}

/// A rail tile's name on one line: cut to `most` characters, its spaces
/// unbreakable so it never wraps to a second line (the tooltip has it all).
fn one_line(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.replace(' ', "\u{a0}");
    }
    let cut: String = text.chars().take(most.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end()).replace(' ', "\u{a0}")
}

/// A storage key for a pack.
pub fn pack_key(id: &str) -> String {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    format!("pack.{safe}")
}

#[derive(Default)]
struct More {
    host: Host,
    packs: Vec<Pack>,
    recent: Vec<Sticker>,
    favourites: Vec<Sticker>,
    view: Option<View>,
    query: String,
    searching: bool,
    page: usize,
    star_mode: bool,
    status: String,
    // The settings page.
    page_open: bool,
    link: String,
    /// The HTML pasted in "Add from HTML".
    html: String,
    page_status: String,
    adding: Option<Adding>,
    reading: Option<(u64, Vec<u8>)>,
    // Sending.
    sending: Option<Sending>,
    asked_at: u64,
}

impl More {
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn load(&mut self) {
        let ids: Vec<String> = self.host.get("packs").unwrap_or_default();
        self.packs = ids.iter().filter_map(|id| self.host.get::<Pack>(&pack_key(id))).collect();
        self.recent = self.host.get("recent").unwrap_or_default();
        self.favourites = self.host.get("favourites").unwrap_or_default();
        self.view = Some(if self.recent.is_empty() && !self.packs.is_empty() { View::Pack(0) } else { View::Recent });
    }

    fn keep_packs(&mut self) {
        let ids: Vec<String> = self.packs.iter().map(|pack| pack.id.clone()).collect();
        self.host.put("packs", &ids);
    }

    fn add_pack(&mut self, pack: Pack) {
        let key = pack_key(&pack.id);
        self.host.put(&key, &pack);
        match self.packs.iter().position(|known| known.id == pack.id) {
            Some(at) => self.packs[at] = pack,
            None => self.packs.push(pack),
        }
        self.keep_packs();
    }

    fn remove_pack(&mut self, index: usize) {
        if index >= self.packs.len() {
            return;
        }
        let pack = self.packs.remove(index);
        self.host.remove(&pack_key(&pack.id));
        self.recent.retain(|sticker| sticker.pack != pack.id);
        let recent = self.recent.clone();
        self.host.put("recent", &recent);
        self.keep_packs();
        self.view = Some(View::Recent);
        self.page = 0;
    }

    /// The stickers the tab shows now.
    fn shown(&self) -> (String, Vec<Sticker>) {
        if self.searching {
            let found = search(&self.packs, &self.query);
            return (format!("Stickers matching “{}”", self.query.trim()), found.into_iter().cloned().collect());
        }
        match self.view.clone().unwrap_or(View::Recent) {
            View::Recent => ("Recently used".to_owned(), self.recent.clone()),
            View::Favourites => ("Favourites".to_owned(), self.favourites.clone()),
            View::Pack(index) => match self.packs.get(index) {
                Some(pack) => (if pack.author.is_empty() { pack.title.clone() } else { format!("{} · {}", pack.title, pack.author) }, pack.stickers.clone()),
                None => ("Recently used".to_owned(), self.recent.clone()),
            },
        }
    }

    fn draw_tab(&self) {
        let mut rows = vec![ui::row([
            // Each keystroke searches, as Vencord's box does: no Search button.
            ui::input("q", "Search stickers", &self.query),
            ui::tip(ui::toggle("star", "Pick favourites", self.star_mode), "While on, a click stars a sticker or takes its star away instead of sending it"),
        ])];
        let view = self.view.clone().unwrap_or(View::Recent);
        // Recent and Favourites are tiles like the packs', so the row lines
        // up and the one shown is ringed the same way.
        let mut nav = vec![
            json!({ "kind": "tile", "id": "view.recent", "text": "Recent", "icon": "clock", "width": 64, "height": 48, "selected": view == View::Recent && !self.searching }),
            json!({ "kind": "tile", "id": "view.favs", "text": "Starred", "icon": "star", "width": 64, "height": 48, "tooltip": "Favourites", "selected": view == View::Favourites && !self.searching }),
        ];
        for (index, pack) in self.packs.iter().enumerate().take(MOST_PACKS) {
            let mut tile = json!({ "kind": "tile", "id": format!("view.p{index}"), "text": one_line(&pack.title, 6), "width": 64, "height": 48, "tooltip": ui::clip(&pack.title, 200) });
            if reachable(&pack.logo) {
                tile["src"] = json!(pack.logo);
            }
            if view == View::Pack(index) && !self.searching {
                tile["selected"] = json!(true);
            }
            nav.push(tile);
        }
        rows.push(ui::row([ui::grid(8, nav)]));
        if !self.status.is_empty() {
            rows.push(ui::row([ui::muted(&self.status)]));
        }
        let (title, stickers) = self.shown();
        rows.push(ui::row([ui::caption(&title)]));
        if self.packs.is_empty() {
            rows.push(ui::row([ui::empty_state("sticker", "No packs yet", "Add LINE sticker and emoji packs by their store link on this plugin's settings page.")]));
        } else if stickers.is_empty() {
            let (icon, what, how) = if self.searching {
                ("search", "No stickers match", "Try other words.")
            } else if view == View::Favourites {
                ("star", "No favourites yet", "Turn on Pick favourites and click stickers to star them.")
            } else {
                ("history", "No recent stickers", "Stickers you send show here.")
            };
            rows.push(ui::row([ui::empty_state(icon, what, how)]));
        }
        let pages = stickers.len().div_ceil(PER_PAGE).max(1);
        let page = self.page.min(pages - 1);
        let columns = self.host.integer("columns").clamp(2, 8) as u8;
        let cells: Vec<Value> = stickers
            .iter()
            .enumerate()
            .skip(page * PER_PAGE)
            .take(PER_PAGE)
            .map(|(index, sticker)| {
                let starred = self.favourites.iter().any(|fav| fav.id == sticker.id && fav.pack == sticker.pack);
                // LINE stickers are titled by their number: the pack names them.
                let named = if sticker.title.trim().is_empty() || sticker.title.bytes().all(|b| b.is_ascii_digit()) {
                    self.packs.iter().find(|pack| pack.id == sticker.pack).map_or_else(|| "Sticker".to_owned(), |pack| pack.title.clone())
                } else {
                    sticker.title.clone()
                };
                let mut tile = json!({ "kind": "tile", "id": format!("s.{index}"), "text": ui::clip(&named, 12), "width": 72,
                                       "tooltip": ui::clip(&format!("{}{named}", if starred { "⭐ " } else { "" }), 200) });
                if reachable(&sticker.image) {
                    tile["src"] = json!(small(&sticker.image));
                }
                if self.star_mode && starred {
                    tile["selected"] = json!(true);
                }
                tile
            })
            .collect();
        if !cells.is_empty() {
            rows.push(ui::row([ui::grid(columns, cells)]));
        }
        if pages > 1 {
            rows.push(ui::row([
                ui::small(ui::secondary("page.prev", "Back")),
                ui::muted(&format!("Page {} of {pages}", page + 1)),
                ui::small(ui::secondary("page.next", "More")),
            ]));
        }
        ui::set_slot("picker.tab", ui::tree(rows));
    }

    fn draw_page(&self) {
        if !self.page_open {
            return;
        }
        // MoreStickers' settings: Prompt To Upload (the manifest's form), then
        // its Packs panel: tabs to add packs, a divider, and Stickers
        // Management, the packs as 96 px tiles each with its delete button.
        let tab = |label: &str, rows: Vec<Value>| json!({ "label": label, "rows": rows });
        let add_url = vec![
            ui::row([ui::heading("Add sticker pack from URL")]),
            ui::row([ui::muted("Currently LINE stickers/emojis supported only.")]),
            ui::row([ui::input("link", "Sticker Pack URL", &self.link), ui::small(ui::primary("add", "Insert"))]),
        ];
        let add_html = vec![
            ui::row([ui::heading("Add sticker pack from HTML")]),
            ui::row([ui::muted("When encountering errors while adding a sticker pack, you can try to add it using the HTML source code of the sticker pack page. This applies to stickers which are region locked / OS locked / etc.")]),
            ui::row([ui::textarea("html", "Paste HTML here", &self.html), ui::small(ui::primary("add.html", "Insert from HTML"))]),
        ];
        let add_file = vec![
            ui::row([ui::heading("Add sticker pack from file")]),
            ui::row([ui::muted("MoreStickers' .stickerpack and .stickerpacks files, such as MoreStickersConverter's Telegram packs.")]),
            ui::row([ui::small(ui::primary("import", "Open sticker pack file"))]),
        ];
        let misc = vec![ui::row([ui::heading("Misc tools")]), ui::row([ui::small(ui::primary("export", "Export sticker packs"))])];
        let mut rows = ui::group("Stickers", [ui::row([ui::settings_form(&[])])]);
        rows.extend(ui::group("Packs", [
            ui::row([json!({ "kind": "tabs", "id": "packs.tab", "tabs": [tab("Add from URL", add_url), tab("Add from HTML", add_html), tab("Add from File", add_file), tab("Misc", misc)] })]),
        ]));
        if !self.page_status.is_empty() {
            rows.push(ui::row([ui::muted(&self.page_status)]));
        }
        rows.push(ui::row([ui::caption("Stickers management")]));
        if self.packs.is_empty() {
            rows.push(ui::row([ui::empty_state("sticker", "No sticker packs yet", "Add one from a LINE store link, its page's HTML or a file above.")]));
        } else {
            let tiles: Vec<Value> = self
                .packs
                .iter()
                .enumerate()
                .map(|(index, pack)| {
                    let mut tile = json!({ "kind": "tile", "text": ui::clip(&pack.title, 24), "width": 96,
                                           "tooltip": format!("{} stickers{}", pack.stickers.len(), if pack.author.is_empty() { String::new() } else { format!(" · {}", pack.author) }) });
                    if reachable(&pack.logo) {
                        tile["src"] = json!(pack.logo);
                    }
                    ui::grid(1, [tile, ui::small(ui::ghost(&format!("remove.{index}"), "Remove"))])
                })
                .collect();
            rows.push(ui::row([ui::grid(6, tiles)]));
        }
        let tree = ui::tree(rows);
        ui::set_slot("settings.page", tree);
    }

    fn redraw(&self) {
        self.draw_tab();
        self.draw_page();
    }

    fn start_add(&mut self) {
        let Some(line) = line_pack(&self.link) else {
            self.page_status = "That isn't a LINE store link of a sticker or emoji pack.".to_owned();
            return self.draw_page();
        };
        self.page_status = "Reading the pack from LINE…".to_owned();
        self.adding = Some(Adding { line: line.clone(), meta: None });
        self.draw_page();
        self.ask(method::HTTP_FETCH, &HttpRequest::get(packs::meta_url(&line)), "meta");
    }

    fn added(&mut self, pack: Pack) {
        let title = pack.title.clone();
        let count = pack.stickers.len();
        let index = self.packs.iter().position(|known| known.id == pack.id);
        self.add_pack(pack);
        self.page_status = format!("Added {title}, {count} stickers.");
        self.link.clear();
        self.adding = None;
        self.view = Some(View::Pack(index.unwrap_or(self.packs.len() - 1)));
        self.searching = false;
        self.page = 0;
        ui::toast("Sticker Pack added");
        self.redraw();
    }

    fn pick(&mut self, index: usize, room: &str) {
        let (_, stickers) = self.shown();
        let Some(sticker) = stickers.get(index).cloned() else { return };
        if self.star_mode {
            match self.favourites.iter().position(|fav| fav.id == sticker.id && fav.pack == sticker.pack) {
                Some(at) => {
                    self.favourites.remove(at);
                }
                None => self.favourites.push(sticker),
            }
            let favourites = self.favourites.clone();
            self.host.put("favourites", &favourites);
            return self.draw_tab();
        }
        let most = self.host.integer("recent").clamp(0, 48) as usize;
        self.recent.retain(|known| !(known.id == sticker.id && known.pack == sticker.pack));
        self.recent.insert(0, sticker.clone());
        self.recent.truncate(most);
        let recent = self.recent.clone();
        self.host.put("recent", &recent);

        let url = if self.host.boolean("animated") && !sticker.anim.is_empty() { sticker.anim.clone() } else { sticker.image.clone() };
        let url = if self.host.string("size") == "small" { small(&url) } else { url };
        let mut how = self.host.string("when_picked");
        if how == "send" && !reachable(&url) {
            self.status = "That sticker's picture is on a site this plugin doesn't reach, so its link was sent.".to_owned();
            how = "link".to_owned();
        }
        match how.as_str() {
            "insert" => kit::post(method::COMPOSER_INSERT, json!({ "room": room, "text": format!("{url} ") })),
            "link" => kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": url })),
            _ => {
                self.asked_at = kit::now_ms();
                self.status = format!("Sending {}…", sticker.title);
                self.sending = Some(Sending { room: room.to_owned(), name: packs_file(&sticker, &url), file: None, body: None });
                self.ask(method::HTTP_FETCH, &HttpRequest::get(url), "sticker");
            }
        }
        self.draw_tab();
    }

    fn send_now(&mut self) {
        let Some(sending) = &self.sending else { return };
        let Some(file) = sending.file.clone() else { return };
        let payload = json!({ "room": sending.room, "body": "", "attachments": [file] });
        self.ask(method::MESSAGES_ATTACH, payload, "attached");
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        match tag {
            "meta" => {
                let Some(adding) = self.adding.clone() else { return };
                let meta = match body_text(answer) {
                    Ok((200, text)) => json::from_str::<Value>(&text).ok(),
                    Ok((404 | 403, _)) => {
                        self.page_status = "LINE has no pack at that link (or it isn't sold in any region).".to_owned();
                        self.adding = None;
                        return self.draw_page();
                    }
                    Ok((status, _)) => {
                        self.page_status = format!("LINE answered {status}.");
                        self.adding = None;
                        return self.draw_page();
                    }
                    Err(why) => {
                        self.page_status = format!("Couldn't reach LINE: {why}");
                        self.adding = None;
                        return self.draw_page();
                    }
                };
                let Some(meta) = meta else {
                    self.page_status = "LINE's answer wasn't a pack list.".to_owned();
                    self.adding = None;
                    return self.draw_page();
                };
                match &adding.line {
                    Line::Stickers(id) => match packs::sticker_pack(id, &meta, &self.host.string("language")) {
                        Some(pack) => self.added(pack),
                        None => {
                            self.page_status = "LINE's pack list had no stickers.".to_owned();
                            self.adding = None;
                            self.draw_page();
                        }
                    },
                    Line::Emoji(_) => {
                        // Emoji packs' files have no name: the store page has it.
                        self.adding = Some(Adding { meta: Some(meta), ..adding.clone() });
                        let url = packs::store_url(&adding.line, &self.host.string("language"));
                        self.ask(method::HTTP_FETCH, &HttpRequest::get(url), "title");
                    }
                }
            }
            "title" => {
                let Some(Adding { line: Line::Emoji(id), meta: Some(meta) }) = self.adding.clone() else { return };
                let title = match body_text(answer) {
                    Ok((200, html)) => packs::page_title(&html),
                    _ => String::new(),
                };
                match packs::emoji_pack(&id, &meta, &title) {
                    Some(pack) => self.added(pack),
                    None => {
                        self.page_status = "LINE's emoji list was empty.".to_owned();
                        self.adding = None;
                        self.draw_page();
                    }
                }
            }
            "sticker" => {
                let Some(sending) = self.sending.as_mut() else { return };
                let value = match answer {
                    HostReturn::Ok(value) if (200..300).contains(&value["status"].as_u64().unwrap_or(0)) => value,
                    HostReturn::Ok(value) => {
                        self.status = format!("LINE answered {} for that sticker.", value["status"]);
                        self.sending = None;
                        return self.draw_tab();
                    }
                    HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                        self.status = format!("Couldn't fetch the sticker: {reason}");
                        self.sending = None;
                        return self.draw_tab();
                    }
                    _ => return,
                };
                let name = sending.name.clone();
                if let Some(encoded) = value["body_base64"].as_str() {
                    sending.file = Some(json!({ "name": name, "bytes_base64": encoded }));
                } else if let Some(body) = value["body_id"].as_u64() {
                    sending.file = Some(json!({ "name": name, "body": body }));
                    sending.body = Some(body);
                } else {
                    self.status = "LINE sent an empty sticker.".to_owned();
                    self.sending = None;
                    return self.draw_tab();
                }
                if kit::now_ms().saturating_sub(self.asked_at) <= GESTURE_MS {
                    self.send_now();
                } else {
                    self.ask_click();
                }
            }
            "attached" => match answer {
                HostReturn::Ok(_) => {
                    if let Some(body) = self.sending.take().and_then(|sending| sending.body) {
                        kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                    }
                    self.status.clear();
                    self.draw_tab();
                }
                HostReturn::Denied { reason } if reason.contains("gesture") || reason.contains("click") || reason.contains("background") => self.ask_click(),
                HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                    if let Some(body) = self.sending.take().and_then(|sending| sending.body) {
                        kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                    }
                    self.status = format!("Couldn't send the sticker: {reason}");
                    ui::toast(&self.status);
                    self.draw_tab();
                }
                _ => {}
            },
            "opened" | "read" => self.import_reply(tag, answer),
            "saved" => match answer {
                HostReturn::Ok(value) if value["saved"] == true => ui::toast("Sticker Packs exported"),
                HostReturn::Denied { reason } | HostReturn::Error { message: reason } => ui::toast(&format!("Couldn't export: {reason}")),
                _ => {}
            },
            _ => {}
        }
    }

    /// The fetch took longer than a click lasts: a toast to click sends it.
    fn ask_click(&mut self) {
        let name = self.sending.as_ref().map(|sending| sending.name.clone()).unwrap_or_default();
        self.status = format!("{name} is ready: click the toast to send it.");
        ui::toast_with(&format!("Click here to send {name}"), None, "send");
        self.draw_tab();
    }

    fn import_reply(&mut self, tag: &str, answer: HostReturn) {
        let value = match answer {
            HostReturn::Ok(value) => value,
            HostReturn::Unsupported => {
                self.page_status = "This Yapfast can't open files for plugins yet.".to_owned();
                return self.draw_page();
            }
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                self.page_status = format!("Couldn't import: {reason}");
                self.reading = None;
                return self.draw_page();
            }
            HostReturn::Pending { .. } => return,
        };
        if tag == "opened" {
            if value["opened"] != true {
                return;
            }
            let Some(body) = value["body"].as_u64() else { return };
            self.reading = Some((body, Vec::new()));
            return self.read_more();
        }
        let Some((body, mut bytes)) = self.reading.take() else { return };
        let piece = value["data_base64"].as_str().and_then(base64::decode).unwrap_or_default();
        bytes.extend_from_slice(&piece);
        if value["eof"] == true || piece.is_empty() {
            kit::post(method::HTTP_RELEASE, json!({ "body": body }));
            match packs::import(&String::from_utf8_lossy(&bytes)) {
                Ok(list) => {
                    let count = list.len();
                    for pack in list {
                        self.add_pack(pack);
                    }
                    self.page_status = format!("Imported {count} pack{}.", if count == 1 { "" } else { "s" });
                    ui::toast("Sticker Packs added");
                }
                Err(why) => self.page_status = format!("Couldn't import: {why}"),
            }
            return self.redraw();
        }
        self.reading = Some((body, bytes));
        self.read_more();
    }

    fn read_more(&mut self) {
        let Some((body, bytes)) = &self.reading else { return };
        let payload = json!({ "body": body, "offset": bytes.len(), "length": 512 * 1024 });
        self.ask(method::HTTP_READ, payload, "read");
    }

    fn tab_input(&mut self, id: &str, value: &str, subject: &str) {
        match id {
            "q" => {
                self.query = value.to_owned();
                // Each keystroke searches; an empty box goes back to the packs.
                self.searching = !self.query.trim().is_empty();
                self.page = 0;
            }
            "search" => {
                self.searching = !self.query.trim().is_empty();
                self.page = 0;
            }
            "star" => self.star_mode = !self.star_mode,
            "view.recent" => self.set_view(View::Recent),
            "view.favs" => self.set_view(View::Favourites),
            "page.prev" => self.page = self.page.saturating_sub(1),
            "page.next" => {
                let (_, stickers) = self.shown();
                if (self.page + 1) * PER_PAGE < stickers.len() {
                    self.page += 1;
                }
            }
            _ => {
                if let Some(index) = id.strip_prefix("view.p").and_then(|n| n.parse::<usize>().ok()) {
                    self.set_view(View::Pack(index));
                } else if let Some(index) = id.strip_prefix("s.").and_then(|n| n.parse::<usize>().ok()) {
                    return self.pick(index, subject);
                } else {
                    return;
                }
            }
        }
        self.draw_tab();
    }

    fn set_view(&mut self, view: View) {
        self.view = Some(view);
        self.searching = false;
        self.query.clear();
        self.page = 0;
    }

    fn page_input(&mut self, id: &str, value: &str) {
        match id {
            "#opened" => {
                self.page_open = true;
                self.draw_page();
            }
            "link" => self.link = value.to_owned(),
            "add" => self.start_add(),
            "html" => self.html = value.to_owned(),
            "add.html" => match packs::line_pack_in_html(&self.html) {
                Some(line) => {
                    self.html.clear();
                    self.link = match line {
                        packs::Line::Stickers(id) => format!("https://store.line.me/stickershop/product/{id}/en"),
                        packs::Line::Emoji(id) => format!("https://store.line.me/emojishop/product/{id}/en"),
                    };
                    self.start_add();
                }
                None => {
                    self.page_status = "That HTML isn't a LINE sticker or emoji pack's page.".to_owned();
                    self.draw_page();
                }
            },
            "import" => self.ask(method::FILES_OPEN, json!({ "title": "Add sticker packs from a MoreStickers file", "extensions": ["stickerpack", "stickerpacks", "json"] }), "opened"),
            "export" => {
                let text = packs::export(&self.packs);
                if text.len() > MOST_SAVED {
                    self.page_status = format!("The packs come to {} KB, more than one save carries (about 740 KB).", text.len() / 1024);
                    return self.draw_page();
                }
                self.ask(method::FILES_SAVE, json!({ "name": "MoreStickers.stickerpacks", "text": text }), "saved");
            }
            _ => {
                if let Some(index) = id.strip_prefix("remove.").and_then(|n| n.parse::<usize>().ok()) {
                    self.remove_pack(index);
                    ui::toast("Sticker Pack deleted");
                    self.redraw();
                }
            }
        }
    }
}

fn packs_file(sticker: &Sticker, url: &str) -> String {
    file_name(sticker, url)
}

impl Plugin for More {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.load();
        self.draw_tab();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw_tab();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, value, subject } if slot == "picker.tab" => self.tab_input(&id, &value, &subject),
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => self.page_input(&id, &value),
            Input::Clicked { id, .. } if id == "send" => {
                self.asked_at = kit::now_ms();
                self.send_now();
            }
            _ => {}
        }
    }
}

yapfast_plugin!(More);

#[cfg(test)]
mod tests {
    use super::*;

    fn sticker(id: &str, title: &str, pack: &str) -> Sticker {
        Sticker { id: id.into(), title: title.into(), image: format!("https://stickershop.line-scdn.net/{id}@2x.png"), anim: String::new(), pack: pack.into() }
    }

    #[test]
    fn names_and_searches() {
        assert_eq!(file_name(&sticker("9", "moon heart eyes", "p"), "https://x/a/sticker_animation@2x.png"), "moon_heart_eyes.png");
        assert_eq!(file_name(&sticker("9", "", "p"), "https://x/a.gif?x=1"), "9.gif");
        assert_eq!(file_name(&sticker("9", "a", "p"), "https://x/a.png;compress=true"), "a.png");
        let packs = vec![
            Pack { id: "a".into(), title: "Brown & Cony".into(), stickers: vec![sticker("1", "1", "a"), sticker("2", "2", "a")], ..Pack::default() },
            Pack { id: "b".into(), title: "Moon".into(), stickers: vec![sticker("3", "moon laugh", "b"), sticker("4", "moon cry", "b")], ..Pack::default() },
        ];
        assert_eq!(search(&packs, "brown").len(), 2);
        assert_eq!(search(&packs, "LAUGH").iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["3"]);
        assert!(search(&packs, " ").is_empty());
        assert_eq!(pack_key("line-emoji:5ac1"), "pack.line-emoji_5ac1");
    }
}
