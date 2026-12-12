//! GIF Provider Switcher: Tenor or Giphy in a tab of the picker.
//!
//! Re-implemented from the behaviour of Vencord's GifProviderSwitcher
//! (GPL-3.0); no code of it is used. A plugin can't swap the provider behind
//! Yapfast's own GIF picker, so this is a tab of its own. It asks the
//! providers with the original's own keys and sends a picked GIF at once.

use kit::text::url_encode;
use kit::{Host, body_text, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Clone, Debug, PartialEq)]
pub struct Gif {
    pub id: String,
    pub title: String,
    pub preview: String,
    pub link: String,
}

#[derive(Default)]
struct Gifs {
    host: Host,
    room: String,
    query: String,
    results: Vec<Gif>,
    /// Equicord's several providers: each one's GIFs while both are asked.
    each: Vec<(String, Vec<Gif>)>,
    /// Providers still to answer.
    waiting: usize,
    loading: bool,
    error: String,
    /// The provider chosen in the tab, over the setting.
    chosen: Option<String>,
    started: bool,
    /// The app's language, asked once.
    locale: String,
}

/// The original's own keys: Tenor's is taken from the GBoard app on iOS and
/// Giphy's from the giphy.com website (Vencord's `tenor.ts` and `giphy.ts`).
const TENOR_KEY: &str = "3Z0688EVWYKH";
const GIPHY_KEY: &str = "Gc7131jiJuvI7IdN0HZ1D7nh0ow5BU6g";

/// Tenor's `locale` as Vencord sends it: the app's, `-` for `_`, lower case.
pub fn tenor_locale(locale: &str) -> String {
    locale.replace('-', "_").to_lowercase()
}

/// Giphy's `lang` as Vencord sends it: two letters, or `zh-CN` / `zh-TW`.
pub fn giphy_lang(locale: &str) -> String {
    let locale = locale.to_lowercase();
    if locale.starts_with("zh") {
        return if locale.contains("tw") || locale.contains("hant") { "zh-TW" } else { "zh-CN" }.to_owned();
    }
    locale.split(['-', '_']).next().unwrap_or("en").to_owned()
}

/// The search address (Vencord's: Tenor's v1 API and Giphy's v1 API with the
/// keys above; no query asks for what is trending).
pub fn search_url(provider: &str, query: &str, count: usize, rating: &str, locale: &str) -> String {
    let query = url_encode(query.trim());
    if provider == "giphy" {
        let base = if query.is_empty() { "trending" } else { "search" };
        let q = if query.is_empty() { String::new() } else { format!("&q={query}") };
        let rating = if rating == "any" { String::new() } else { format!("&rating={rating}") };
        format!("https://api.giphy.com/v1/gifs/{base}?api_key={GIPHY_KEY}&lang={}{q}&limit={count}{rating}", giphy_lang(locale))
    } else {
        let filter = match rating {
            "g" => "&contentfilter=high",
            "pg" => "&contentfilter=medium",
            "pg-13" => "&contentfilter=low",
            "r" => "&contentfilter=off",
            _ => "",
        };
        let (base, q) = if query.is_empty() { ("trending", String::new()) } else { ("search", format!("&q={query}")) };
        format!("https://api.tenor.com/v1/{base}?key={TENOR_KEY}&locale={}{q}&limit={count}{filter}", tenor_locale(locale))
    }
}

/// Tenor's `registershare`, which the original asks when a GIF is picked.
pub fn share_url(id: &str, query: &str, locale: &str) -> String {
    format!("https://api.tenor.com/v1/registershare?key={TENOR_KEY}&locale={}&id={}&q={}", tenor_locale(locale), url_encode(id), url_encode(query.trim()))
}

/// The GIFs in an answer.
pub fn parse(provider: &str, text: &str) -> Vec<Gif> {
    let Ok(value) = json::from_str::<Value>(text) else { return Vec::new() };
    if provider == "giphy" {
        value["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| {
                Some(Gif {
                    id: g["id"].as_str().unwrap_or_default().to_owned(),
                    title: g["title"].as_str().unwrap_or_default().to_owned(),
                    // The original shows `fixed_height_still` as the preview. The tab draws a picture's
                    // first frame only, so the still (a few KB) is what loads; the animated
                    // renditions can be over the 752 KiB a picture may be.
                    preview: g["images"]["fixed_height_small_still"]["url"].as_str().or(g["images"]["fixed_height_still"]["url"].as_str()).or(g["images"]["fixed_height_small"]["url"].as_str()).or(g["images"]["original"]["url"].as_str())?.to_owned(),
                    link: g["url"].as_str()?.to_owned(),
                })
            })
            .collect()
    } else {
        value["results"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| {
                let media = &g["media"][0];
                Some(Gif {
                    id: g["id"].as_str().unwrap_or_default().to_owned(),
                    title: g["title"].as_str().filter(|t| !t.is_empty()).or(g["h1_title"].as_str()).unwrap_or_default().to_owned(),
                    // The original's `preview` is the still Tenor gives with each rendition; see Giphy's.
                    preview: media["tinygif"]["preview"].as_str().filter(|p| !p.is_empty()).or(media["tinygif"]["url"].as_str()).or(media["gif"]["url"].as_str())?.to_owned(),
                    link: g["itemurl"].as_str()?.to_owned(),
                })
            })
            .collect()
    }
}

/// Several providers' GIFs, one of each in turn, Tenor's first.
pub fn merge(mut each: Vec<(String, Vec<Gif>)>) -> Vec<Gif> {
    each.sort_by_key(|(provider, _)| provider != "tenor");
    let longest = each.iter().map(|(_, gifs)| gifs.len()).max().unwrap_or(0);
    let mut out = Vec::new();
    for i in 0..longest {
        for (_, gifs) in &each {
            if let Some(gif) = gifs.get(i) {
                out.push(gif.clone());
            }
        }
    }
    out
}

impl Gifs {
    fn provider(&self) -> String {
        self.chosen.clone().unwrap_or_else(|| self.host.string("provider"))
    }

    /// The providers a search asks: the chosen one, and with Equicord's
    /// "several providers" switch both Tenor and Giphy.
    fn providers(&self) -> Vec<String> {
        let provider = self.provider();
        if provider != "klipy" && self.host.boolean("both") {
            vec!["tenor".to_owned(), "giphy".to_owned()]
        } else {
            vec![provider]
        }
    }

    fn draw(&self) {
        const PROVIDERS: [&str; 3] = ["Tenor", "Giphy", "Klipy"];
        let provider = self.provider();
        let shown = match provider.as_str() {
            "giphy" => PROVIDERS[1],
            "klipy" => PROVIDERS[2],
            _ => PROVIDERS[0],
        };
        let searching = if self.providers().len() > 1 { "Search Tenor and Giphy".to_owned() } else { format!("Search {shown}") };
        let mut rows = vec![
            // Vencord's header: Discord's search field, its placeholder naming
            // the provider, and the Provider select beside it.
            ui::row([
                ui::input("q", &searching, &self.query),
                ui::icon_button("search", "search", "Search"),
                // Vencord's select has no caption over it: its tooltip names it.
                ui::tip(ui::dropdown("provider", "", &PROVIDERS, shown), "Provider"),
            ]),
        ];
        if provider == "klipy" {
            // Vencord's Klipy is Discord's own picker, left alone.
            rows.push(ui::row([ui::empty_state("gif", "Klipy is Discord's own GIF search", "Yapfast's own GIF tab searches it. Pick Tenor or Giphy above to search here.")]));
            ui::set_slot("picker.tab", ui::tree(rows));
            return;
        }
        if self.loading {
            rows.push(ui::row([ui::spinner("Looking for GIFs")]));
        } else if !self.error.is_empty() {
            rows.push(ui::row([ui::empty_state("search", &self.error, "")]));
        } else if self.results.is_empty() && self.started {
            rows.push(ui::row([ui::empty_state("gif", "No GIFs found", "Try other words.")]));
        }
        // The results as a grid of pictures, each one the button that uses
        // it, as the picker's own GIF tab lays them out.
        let cells: Vec<Value> = self
            .results
            .iter()
            .enumerate()
            .take(24)
            .map(|(i, gif)| {
                let mut cell = ui::image(&gif.preview, &gif.title);
                cell["id"] = json!(format!("g{i}"));
                ui::tip(cell, &gif.title)
            })
            .collect();
        if !cells.is_empty() {
            rows.push(ui::row([ui::grid(2, cells)]));
        }
        ui::set_slot("picker.tab", ui::tree(rows));
    }

    fn search(&mut self) {
        let providers = self.providers();
        if providers == ["klipy"] {
            self.results.clear();
            self.draw();
            return;
        }
        let count = self.host.integer("count").clamp(3, 24) as usize;
        // Several providers share the count, as Equicord's merged pages.
        let each_count = if providers.len() > 1 { count.div_ceil(providers.len()) } else { count };
        if self.locale.is_empty()
            && let Some(HostReturn::Ok(app)) = self.host.ask(method::APP_LOCALE, json!({}), "locale")
        {
            self.locale = app["locale"].as_str().unwrap_or("en-US").to_owned();
        }
        let rating = self.host.string("rating");
        let urls: Vec<(String, String)> = providers.iter().map(|provider| (provider.clone(), search_url(provider, &self.query, each_count, &rating, &self.locale))).collect();
        self.error.clear();
        self.loading = true;
        self.started = true;
        self.each.clear();
        self.waiting = urls.len();
        for (provider, url) in urls {
            let tag = format!("gifs:{provider}");
            if let Some(answer) = self.host.ask(method::HTTP_FETCH, &HttpRequest::get(url), &tag) {
                self.reply(&tag, answer);
            }
        }
        if self.loading {
            self.draw();
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let Some(provider) = tag.strip_prefix("gifs:") else { return };
        if self.waiting > 1 {
            // One of several: keep its GIFs, and draw when the last answers.
            self.waiting -= 1;
            if let Ok((200, text)) = body_text(answer) {
                self.each.push((provider.to_owned(), parse(provider, &text)));
            }
            return;
        }
        self.waiting = 0;
        self.loading = false;
        if !self.each.is_empty() {
            if let Ok((200, text)) = body_text(answer) {
                self.each.push((provider.to_owned(), parse(provider, &text)));
            }
            self.results = merge(std::mem::take(&mut self.each));
            self.draw();
            return;
        }
        match body_text(answer) {
            Ok((200, text)) => self.results = parse(provider, &text),
            Ok((401 | 403, _)) => {
                self.results.clear();
                self.error = "Couldn't search: the provider refused the request".to_owned();
            }
            Ok((status, _)) => {
                self.results.clear();
                self.error = format!("Couldn't search: the provider answered {status}");
            }
            Err(why) => {
                self.results.clear();
                self.error = format!("Couldn't search: {why}");
            }
        }
        self.draw();
    }

    /// The page: Vencord's Provider first, then the keys and the picker.
    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Provider", [form(&["provider", "both"])]);
        rows.extend(ui::group("Picker", [form(&["when_picked", "count", "rating"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn pick(&mut self, index: usize, room: &str) {
        let Some(gif) = self.results.get(index).cloned() else { return };
        let room = if room.is_empty() { self.room.clone() } else { room.to_owned() };
        // The original sends the GIF at once (Discord's picker does); a Tenor
        // pick also tells Tenor which search it came from, as `registershare`.
        if self.host.string("when_picked") == "insert" {
            kit::post(method::COMPOSER_INSERT, json!({ "room": room, "text": format!("{} ", gif.link) }));
        } else {
            kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": gif.link }));
        }
        if gif.link.contains("tenor.com") && !gif.id.is_empty() {
            self.host.ask(method::HTTP_FETCH, HttpRequest::get(share_url(&gif.id, &self.query, &self.locale)), "share");
        }
    }
}

impl Plugin for Gifs {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.draw();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw();
            self.page();
        }
        for (tag, answer) in answers.replies {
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
        let Input::Widget { slot, id, value, subject } = input else { return };
        if slot == "settings.page" && id == "#opened" {
            self.page();
        }
        if slot != "picker.tab" {
            return;
        }
        match id.as_str() {
            "q" => self.query = value,
            "provider" => {
                // The select says Tenor or Giphy; the setting's values are lower case.
                self.chosen = Some(value.to_lowercase());
                self.results.clear();
                self.search();
            }
            "search" => self.search(),
            other => {
                if let Some(index) = other.strip_prefix('g').and_then(|n| n.parse::<usize>().ok()) {
                    self.pick(index, &subject);
                }
            }
        }
    }
}

yapfast_plugin!(Gifs);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let tenor = search_url("tenor", "a cat", 12, "any", "en-US");
        assert_eq!(tenor, "https://api.tenor.com/v1/search?key=3Z0688EVWYKH&locale=en_us&q=a%20cat&limit=12");
        assert!(search_url("tenor", "", 5, "r", "en-US").starts_with("https://api.tenor.com/v1/trending?"));
        assert!(search_url("tenor", "x", 5, "pg", "en-US").ends_with("&contentfilter=medium"));
        assert!(search_url("giphy", "", 5, "any", "en-US").starts_with("https://api.giphy.com/v1/gifs/trending?api_key=Gc7131jiJuvI7IdN0HZ1D7nh0ow5BU6g&lang=en"));
        let giphy = search_url("giphy", "dog", 5, "g", "zh-Hant");
        assert!(giphy.contains("/gifs/search?") && giphy.contains("rating=g") && giphy.contains("lang=zh-TW"), "{giphy}");
        assert_eq!(share_url("7", "a b", "pt-BR"), "https://api.tenor.com/v1/registershare?key=3Z0688EVWYKH&locale=pt_br&id=7&q=a%20b");
    }

    #[test]
    fn answers() {
        let tenor = json!({ "results": [{ "id": "9", "title": "a cat", "itemurl": "https://tenor.com/view/x", "media": [{ "tinygif": { "url": "https://media.tenor.com/t.gif" } }] }, { "title": "no media" }] }).to_string();
        assert_eq!(parse("tenor", &tenor), vec![Gif { id: "9".into(), title: "a cat".into(), preview: "https://media.tenor.com/t.gif".into(), link: "https://tenor.com/view/x".into() }]);
        let giphy = json!({ "data": [{ "title": "dog", "url": "https://giphy.com/gifs/d", "images": { "fixed_height_small": { "url": "https://media2.giphy.com/d/100.gif" } } }] }).to_string();
        assert_eq!(parse("giphy", &giphy)[0].link, "https://giphy.com/gifs/d");
        assert!(parse("giphy", "oops").is_empty());
        // Real answers carry a still beside each animated rendition: the still is drawn.
        let tenor = json!({ "results": [{ "id": "1", "itemurl": "https://tenor.com/view/y", "media": [{ "tinygif": { "url": "https://media.tenor.com/a/M.gif", "preview": "https://media.tenor.com/a/N.png", "size": 219809 } }] }] }).to_string();
        assert_eq!(parse("tenor", &tenor)[0].preview, "https://media.tenor.com/a/N.png");
        let giphy = json!({ "data": [{ "url": "https://giphy.com/gifs/e", "images": { "fixed_height_small": { "url": "https://media1.giphy.com/e/100.gif", "size": "900000" }, "fixed_height_small_still": { "url": "https://media1.giphy.com/e/100_s.gif" } } }] }).to_string();
        assert_eq!(parse("giphy", &giphy)[0].preview, "https://media1.giphy.com/e/100_s.gif");
        let gif = |link: &str| Gif { id: String::new(), title: String::new(), preview: String::new(), link: link.into() };
        let merged = merge(vec![("giphy".into(), vec![gif("g1"), gif("g2")]), ("tenor".into(), vec![gif("t1")])]);
        assert_eq!(merged.iter().map(|g| g.link.as_str()).collect::<Vec<_>>(), ["t1", "g1", "g2"]);
    }
}
