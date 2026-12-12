//! Save Favorite GIFs: your favourite GIFs, in a file you choose.
//!
//! Re-implemented from the behaviour of Equicord's SaveFavoriteGIFs
//! (GPL-3.0); no code of it is used. Yapfast reads the account's favourites
//! (`gifs.favourites`) and hands the file to the person's save dialog. The
//! working check asks each GIF's own site whether it is still there (`HEAD`,
//! then `GET` when a site refuses `HEAD`), and reads Discord's own files
//! through Yapfast (`media.get`), since a plugin never reaches Discord's hosts
//! itself.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// One file the save dialog takes, with room to spare under its 768 KiB.
const MOST_BYTES: usize = 760 << 10;
/// Checks in flight at once.
const AT_ONCE: usize = 6;
/// How long after the person's click a save still counts as theirs (Yapfast
/// gives five seconds).
const GESTURE_MS: u64 = 4_500;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gif {
    pub url: String,
    pub src: String,
    pub video: bool,
    pub width: u64,
    pub height: u64,
}

/// What a check found for one GIF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Waiting,
    Works,
    Broken,
    /// On a site this plugin doesn't reach.
    Unchecked,
}

/// How one GIF is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Its site, with `HEAD`.
    Site,
    /// Discord's own file, read through Yapfast.
    Discord,
    /// Not at all.
    None,
}

/// The favourites in `gifs.favourites`' answer; an entry without a link is left out.
pub fn parse(value: &Value) -> Vec<Gif> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|gif| {
            let url = gif["url"].as_str().unwrap_or_default().trim().to_owned();
            let src = gif["src"].as_str().unwrap_or_default().trim().to_owned();
            if url.is_empty() && src.is_empty() {
                return None;
            }
            Some(Gif {
                url: if url.is_empty() { src.clone() } else { url },
                src,
                video: gif["video"].as_bool().unwrap_or(false),
                width: gif["width"].as_u64().unwrap_or(0),
                height: gif["height"].as_u64().unwrap_or(0),
            })
        })
        .collect()
}

/// An address's host, lowercased.
pub fn host_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?.split(':').next()?;
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

fn under(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// How the address is checked: the sites the manifest lists over HTTPS, and
/// Discord's own through Yapfast when the person allows it.
pub fn way(url: &str, check_discord: bool) -> Way {
    let Some(host) = host_of(url) else { return Way::None };
    if matches!(host.as_str(), "cdn.discordapp.com" | "media.discordapp.net") && url.starts_with("https://") {
        return if check_discord { Way::Discord } else { Way::None };
    }
    if url.starts_with("https://") && ["tenor.com", "giphy.com", "imgur.com"].iter().any(|domain| under(&host, domain)) {
        return Way::Site;
    }
    Way::None
}

/// The address a check reads: the file when there is one, since that is what
/// plays; else the link.
pub fn checked_address(gif: &Gif) -> &str {
    if gif.src.is_empty() { &gif.url } else { &gif.src }
}

/// `YYYY-MM-DD` in UTC for Unix milliseconds.
pub fn date(ms: u64) -> String {
    let days = (ms / 86_400_000) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

pub fn extension(format: &str) -> &'static str {
    match format {
        "json" => "json",
        "csv" => "csv",
        "md" => "md",
        "html" => "html",
        _ => "txt",
    }
}

fn csv_field(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The addresses a line carries, as the setting says.
fn addresses<'a>(gif: &'a Gif, address: &str) -> Vec<&'a str> {
    match address {
        "file" if !gif.src.is_empty() => vec![&gif.src],
        "both" if !gif.src.is_empty() && gif.src != gif.url => vec![&gif.url, &gif.src],
        _ => vec![&gif.url],
    }
}

/// The file's text.
pub fn render(gifs: &[Gif], format: &str, address: &str, title: &str) -> String {
    match format {
        "json" => {
            let list: Vec<Value> = gifs
                .iter()
                .map(|gif| json!({ "url": gif.url, "src": gif.src, "video": gif.video, "width": gif.width, "height": gif.height }))
                .collect();
            json::to_string_pretty(&json!({ "gifs": list })).unwrap_or_default()
        }
        "csv" => {
            let mut out = String::from("url,src,video,width,height\n");
            for gif in gifs {
                out.push_str(&format!("{},{},{},{},{}\n", csv_field(&gif.url), csv_field(&gif.src), gif.video, gif.width, gif.height));
            }
            out
        }
        "md" => {
            let mut out = format!("# {title}\n\n");
            for (index, gif) in gifs.iter().enumerate() {
                let links: Vec<String> = addresses(gif, address).iter().map(|url| format!("<{url}>")).collect();
                out.push_str(&format!("{}. {}\n", index + 1, links.join(" · ")));
            }
            out
        }
        "html" => {
            let mut out = format!(
                "<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{0}</title>\n<style>body{{font-family:sans-serif;background:#1e1f22;color:#dbdee1}}main{{display:flex;flex-wrap:wrap;gap:8px}}a{{color:#00a8fc}}figure{{margin:0;width:200px}}img,video{{width:200px;border-radius:6px}}</style></head>\n<body><h1>{0}</h1><p>{1} GIFs</p><main>\n",
                html_escape(title),
                gifs.len()
            );
            for gif in gifs {
                let shown = if gif.src.is_empty() { &gif.url } else { &gif.src };
                let picture = if gif.video {
                    format!("<video src=\"{}\" autoplay loop muted playsinline></video>", html_escape(shown))
                } else {
                    format!("<img src=\"{}\" loading=\"lazy\" alt=\"\">", html_escape(shown))
                };
                out.push_str(&format!("<figure>{picture}<figcaption><a href=\"{0}\">{0}</a></figcaption></figure>\n", html_escape(&gif.url)));
            }
            out.push_str("</main></body></html>\n");
            out
        }
        _ => {
            let mut out = String::new();
            for gif in gifs {
                out.push_str(&addresses(gif, address).join(" "));
                out.push('\n');
            }
            out
        }
    }
}

/// A text cut into files the save dialog takes, at line ends: one when it
/// fits, else numbered parts.
pub fn parts(name: &str, text: &str, most: usize) -> Vec<(String, String)> {
    if text.len() <= most {
        return vec![(name.to_owned(), text.to_owned())];
    }
    let mut pieces: Vec<String> = Vec::new();
    let mut piece = String::new();
    for line in text.split_inclusive('\n') {
        if !piece.is_empty() && piece.len() + line.len() > most {
            pieces.push(std::mem::take(&mut piece));
        }
        piece.push_str(line);
    }
    if !piece.is_empty() {
        pieces.push(piece);
    }
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "txt"));
    let count = pieces.len();
    pieces
        .into_iter()
        .enumerate()
        .map(|(index, text)| (format!("{stem}-part{}of{count}.{ext}", index + 1), text))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Want {
    All,
    Working,
}

#[derive(Default)]
struct Saver {
    host: Host,
    /// What to do when the favourites arrive.
    want: Option<Want>,
    /// When the person last asked for something, for the save's gesture.
    asked_at: u64,
    gifs: Vec<Gif>,
    found: Vec<Found>,
    next: usize,
    out: usize,
    checking: bool,
    /// Files waiting for the person's click, and whether a dialog is open.
    queue: Vec<(String, String)>,
    dialog: bool,
    status: String,
}

impl Saver {
    fn toast(&self, text: &str) {
        if self.host.boolean("toasts") {
            ui::toast(text);
        }
    }

    fn start(&mut self, want: Want) {
        if self.checking || self.want.is_some() {
            self.toast("Already saving your GIFs");
            return;
        }
        self.asked_at = kit::now_ms();
        self.want = Some(want);
        self.status = "Reading your favourite GIFs…".to_owned();
        self.draw();
        if let Some(answer) = self.host.ask("gifs.favourites", json!({}), "favourites") {
            self.reply("favourites", answer);
        }
    }

    fn file_name(&self, stem: &str) -> String {
        let format = self.host.string("format");
        let mut name = stem.to_owned();
        if self.host.boolean("dated") {
            let now = kit::now_ms();
            if now > 0 {
                name.push('-');
                name.push_str(&date(now));
            }
        }
        format!("{name}.{}", extension(&format))
    }

    fn render(&self, gifs: &[Gif], title: &str) -> String {
        render(gifs, &self.host.string("format"), &self.host.string("address"), title)
    }

    fn favourites(&mut self, gifs: Vec<Gif>) {
        let want = self.want.take();
        if gifs.is_empty() {
            self.status = "You have no favourite GIFs.".to_owned();
            self.toast(if want == Some(Want::Working) { "No favorite GIFs found?" } else { "No favorite GIFs found..?" });
            self.draw();
            return;
        }
        match want {
            Some(Want::All) => {
                let text = self.render(&gifs, "Favourite GIFs");
                let name = self.file_name("favorite-gifs");
                self.status = format!("{} favourite GIFs.", gifs.len());
                self.offer(parts(&name, &text, MOST_BYTES));
            }
            Some(Want::Working) => {
                self.found = vec![Found::Waiting; gifs.len()];
                self.gifs = gifs;
                self.next = 0;
                self.out = 0;
                self.checking = true;
                self.toast(&format!("Testing {} GIFs.. This may take a moment...", self.gifs.len()));
                self.pump();
            }
            None => {}
        }
        self.draw();
    }

    /// Starts checks until `AT_ONCE` are out, and finishes when all came back.
    fn pump(&mut self) {
        let discord = self.host.boolean("check_discord");
        while self.checking && self.out < AT_ONCE && self.next < self.gifs.len() {
            let index = self.next;
            self.next += 1;
            let address = checked_address(&self.gifs[index]).to_owned();
            match way(&address, discord) {
                Way::None => self.found[index] = Found::Unchecked,
                Way::Site => {
                    self.out += 1;
                    let tag = format!("head:{index}");
                    let request = HttpRequest { method: "HEAD".to_owned(), ..HttpRequest::get(address) };
                    if let Some(answer) = self.host.ask(method::HTTP_FETCH, &request, &tag) {
                        self.reply(&tag, answer);
                    }
                }
                Way::Discord => {
                    self.out += 1;
                    let tag = format!("media:{index}");
                    if let Some(answer) = self.host.ask(method::MEDIA_GET, json!({ "url": address }), &tag) {
                        self.reply(&tag, answer);
                    }
                }
            }
        }
        if self.checking && self.out == 0 && self.next >= self.gifs.len() {
            self.checked();
        }
    }

    fn checked(&mut self) {
        self.checking = false;
        let keep_unchecked = self.host.boolean("keep_unchecked");
        let count = |wanted: Found| self.found.iter().filter(|found| **found == wanted).count();
        let (works, broken, unchecked) = (count(Found::Works), count(Found::Broken), count(Found::Unchecked));
        let kept: Vec<Gif> = self
            .gifs
            .iter()
            .zip(&self.found)
            .filter(|(_, found)| **found == Found::Works || (keep_unchecked && **found == Found::Unchecked))
            .map(|(gif, _)| gif.clone())
            .collect();
        self.status = format!("{works} work, {broken} look broken, {unchecked} couldn't be checked.");
        if kept.is_empty() {
            self.toast("None of your saved GIFs appear to be working.");
            self.draw();
            return;
        }
        let text = self.render(&kept, "Working favourite GIFs");
        let name = self.file_name("working-gifs");
        self.toast(&format!("Filtered {broken} possibly broken GIFs. Saved {} working GIFs.", kept.len()));
        self.offer(parts(&name, &text, MOST_BYTES));
        self.draw();
    }

    /// Queues files to save: the first goes at once while the person's click
    /// is fresh, and each after it waits for a click on a toast.
    fn offer(&mut self, files: Vec<(String, String)>) {
        self.queue = files;
        if !self.dialog && kit::now_ms().saturating_sub(self.asked_at) <= GESTURE_MS {
            self.save_next();
        } else {
            self.ask_click();
        }
    }

    fn ask_click(&self) {
        let Some((name, _)) = self.queue.first() else { return };
        ui::toast_with(&format!("Click here to save {name}"), None, "save");
    }

    fn save_next(&mut self) {
        if self.dialog || self.queue.is_empty() {
            return;
        }
        let (name, text) = self.queue.remove(0);
        self.dialog = true;
        if let Some(answer) = self.host.ask(method::FILES_SAVE, json!({ "name": name, "text": text }), "saved") {
            self.reply("saved", answer);
        }
    }

    fn check_done(&mut self, index: usize, found: Found) {
        if let Some(slot) = self.found.get_mut(index) {
            *slot = found;
        }
        self.out = self.out.saturating_sub(1);
        self.status = format!("Checked {} of {}…", self.found.iter().filter(|found| **found != Found::Waiting).count(), self.found.len());
        self.pump();
        self.draw();
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "favourites" {
            match answer {
                HostReturn::Ok(value) => self.favourites(parse(&value)),
                HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                    self.want = None;
                    self.status = format!("Couldn't read your favourite GIFs: {reason}");
                    ui::toast(&self.status);
                    self.draw();
                }
                _ => {
                    self.want = None;
                    self.status = "This Yapfast can't read favourite GIFs.".to_owned();
                    self.draw();
                }
            }
            return;
        }
        if tag == "saved" {
            self.dialog = false;
            match answer {
                HostReturn::Ok(value) if value["saved"].as_bool().unwrap_or(false) => {
                    let name = value["name"].as_str().unwrap_or("the file").to_owned();
                    self.toast(&format!("Saved GIFs successfully as {name}"));
                }
                HostReturn::Ok(_) => self.toast("Didn't save the GIFs"),
                HostReturn::Denied { reason } | HostReturn::Error { message: reason } => {
                    ui::toast(&format!("Failed to save GIFs: {reason}"));
                }
                _ => {}
            }
            self.ask_click();
            return;
        }
        let Some((kind, index)) = tag.split_once(':') else { return };
        let Ok(index) = index.parse::<usize>() else { return };
        match kind {
            "head" | "get" => {
                let value = match answer {
                    HostReturn::Ok(value) => value,
                    _ => Value::Null,
                };
                if let Some(body) = value["body_id"].as_u64() {
                    kit::post(method::HTTP_RELEASE, json!({ "body": body }));
                }
                let status = value["status"].as_u64().unwrap_or(0);
                if (200..300).contains(&status) {
                    self.check_done(index, Found::Works);
                } else if kind == "head" && !matches!(status, 404 | 410) {
                    // A site that doesn't answer HEAD, or failed: ask again with GET.
                    let tag = format!("get:{index}");
                    let address = self.gifs.get(index).map(|gif| checked_address(gif).to_owned()).unwrap_or_default();
                    if let Some(answer) = self.host.ask(method::HTTP_FETCH, &HttpRequest::get(address), &tag) {
                        self.reply(&tag, answer);
                    }
                } else {
                    self.check_done(index, Found::Broken);
                }
            }
            "media" => {
                let found = match answer {
                    HostReturn::Ok(_) => Found::Works,
                    // Over what one answer carries: it is there.
                    HostReturn::Denied { reason } if reason.contains("bytes") => Found::Works,
                    HostReturn::Unsupported => Found::Unchecked,
                    _ => Found::Broken,
                };
                self.check_done(index, found);
            }
            _ => {}
        }
    }

    fn draw(&self) {
        let busy = self.checking || self.want.is_some();
        let mut rows = vec![
            ui::row([ui::setting("Save favorite GIFs", "Save all favorite GIF URLs to a file", ui::small(ui::secondary("all", "Save")))]),
            ui::row([ui::setting(
                "Save only working GIFs",
                "Test all favorite GIFs and only save the ones that are still working",
                ui::small(ui::secondary("working", "Save")),
            )]),
        ];
        if busy {
            rows.push(ui::row([ui::spinner(&self.status)]));
        } else if !self.status.is_empty() {
            rows.push(ui::row([ui::muted(&self.status)]));
        }
        if !self.queue.is_empty() {
            let left = self.queue.len();
            let files = if left == 1 { "1 file is left to save".to_owned() } else { format!("{left} files are left to save") };
            rows.push(ui::row([ui::setting(&files, "Yapfast saves one at a time, each on a click.", ui::small(ui::primary("next", "Save the next one")))]));
        }
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        rows.extend(ui::group("The file", [form(&["format", "address", "dated"])]));
        rows.extend(ui::group("Working check", [form(&["check_discord", "keep_unchecked", "toasts"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for Saver {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(&tag, answer);
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        match command.name.as_str() {
            "savegifs" => self.start(Want::All),
            "saveworkinggifs" => self.start(Want::Working),
            _ => {}
        }
        Ok(Reply::None)
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Clicked { id, .. } if id == "save" => {
                self.asked_at = kit::now_ms();
                self.save_next();
            }
            Input::Widget { slot, id, .. } if slot == "settings.page" => match id.as_str() {
                "all" => self.start(Want::All),
                "working" => self.start(Want::Working),
                "next" => {
                    self.asked_at = kit::now_ms();
                    self.save_next();
                }
                _ => self.draw(),
            },
            _ => {}
        }
    }
}

yapfast_plugin!(Saver);

#[cfg(test)]
mod tests {
    use super::*;

    fn gifs() -> Vec<Gif> {
        parse(&json!([
            { "url": "https://tenor.com/view/cat-123", "src": "https://media.tenor.com/x/cat.mp4", "video": true, "width": 498, "height": 280 },
            { "url": "https://media.discordapp.net/attachments/1/2/a,b.gif", "src": "", "video": false, "width": 0, "height": 0 },
            { "url": "", "src": "" }
        ]))
    }

    #[test]
    fn favourites_and_ways() {
        let all = gifs();
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].url, "https://media.discordapp.net/attachments/1/2/a,b.gif");
        assert_eq!(way(checked_address(&all[0]), true), Way::Site);
        assert_eq!(way(checked_address(&all[1]), true), Way::Discord);
        assert_eq!(way(checked_address(&all[1]), false), Way::None);
        assert_eq!(way("https://example.com/a.gif", true), Way::None);
        assert_eq!(way("http://media.tenor.com/a.gif", true), Way::None);
        assert_eq!(way("https://evil-tenor.com/a.gif", true), Way::None);
        assert_eq!(host_of("https://I.Giphy.com:443/x"), Some("i.giphy.com".into()));
        assert_eq!(way("https://i.giphy.com/x.gif", true), Way::Site);
    }

    #[test]
    fn formats() {
        let all = gifs();
        assert_eq!(render(&all, "txt", "link", "t"), "https://tenor.com/view/cat-123\nhttps://media.discordapp.net/attachments/1/2/a,b.gif\n");
        assert_eq!(render(&all, "txt", "file", "t").lines().next(), Some("https://media.tenor.com/x/cat.mp4"));
        assert_eq!(render(&all, "txt", "both", "t").lines().next(), Some("https://tenor.com/view/cat-123 https://media.tenor.com/x/cat.mp4"));
        let csv = render(&all, "csv", "link", "t");
        assert!(csv.contains("\"https://media.discordapp.net/attachments/1/2/a,b.gif\",,false,0,0"), "{csv}");
        let parsed: Value = json::from_str(&render(&all, "json", "link", "t")).unwrap();
        assert_eq!(parsed["gifs"][0]["width"], 498);
        assert!(render(&all, "md", "link", "Mine").starts_with("# Mine\n\n1. <https://tenor.com/view/cat-123>"));
        let html = render(&all, "html", "link", "A <b>");
        assert!(html.contains("<title>A &lt;b&gt;</title>") && html.contains("<video src=\"https://media.tenor.com/x/cat.mp4\""));
    }

    #[test]
    fn dates_and_parts() {
        assert_eq!(date(1_767_225_600_000), "2026-01-01");
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(parts("a.txt", "x\n", 10), vec![("a.txt".to_owned(), "x\n".to_owned())]);
        let cut = parts("a.txt", "1234\n5678\n9\n", 6);
        assert_eq!(cut, vec![("a-part1of3.txt".into(), "1234\n".into()), ("a-part2of3.txt".into(), "5678\n".into()), ("a-part3of3.txt".into(), "9\n".into())]);
    }
}
