//! Sticker packs: LINE's, read from LINE's own product files, and the
//! MoreStickers file format, read and written so packs travel both ways.

use serde::{Deserialize, Serialize};
use yapfast_pdk::json::{self, Value, json};

pub const CDN: &str = "https://stickershop.line-scdn.net";

/// One sticker a pack holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sticker {
    pub id: String,
    pub title: String,
    /// The still picture, at its larger size.
    pub image: String,
    /// The moving one, when it has one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub anim: String,
    pub pack: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pack {
    pub id: String,
    pub title: String,
    pub author: String,
    pub logo: String,
    pub stickers: Vec<Sticker>,
}

/// What a LINE store link (or a bare id) names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Stickers(String),
    Emoji(String),
}

/// A LINE store link's pack: `store.line.me/stickershop/product/<id>/…` or
/// `…/emojishop/product/<id>/…`, or a bare id (digits for stickers, 24 hex
/// characters for emoji).
pub fn line_pack(text: &str) -> Option<Line> {
    let text = text.trim();
    let ok_id = |id: &str| !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_alphanumeric());
    for (shop, emoji) in [("/stickershop/product/", false), ("/emojishop/product/", true)] {
        if let Some(at) = text.find(shop) {
            let host_ok = text[..at].trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').ends_with("line.me");
            let id = text[at + shop.len()..].split(['/', '?', '#']).next().unwrap_or_default();
            if host_ok && ok_id(id) {
                return Some(if emoji { Line::Emoji(id.to_owned()) } else { Line::Stickers(id.to_owned()) });
            }
            return None;
        }
    }
    if !text.is_empty() && text.len() <= 12 && text.bytes().all(|b| b.is_ascii_digit()) {
        return Some(Line::Stickers(text.to_owned()));
    }
    if text.len() == 24 && text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(Line::Emoji(text.to_ascii_lowercase()));
    }
    None
}

/// The pack a LINE store page's HTML is about, for MoreStickers' "Add from
/// HTML" (a page pasted when the link itself won't load): the first sticker
/// or emoji shop product the page links to.
pub fn line_pack_in_html(html: &str) -> Option<Line> {
    if !html.contains("line.me") {
        return None;
    }
    let mut best: Option<(usize, Line)> = None;
    for (shop, emoji) in [("/stickershop/product/", false), ("/emojishop/product/", true)] {
        if let Some(at) = html.find(shop) {
            let id: String = html[at + shop.len()..].chars().take_while(char::is_ascii_alphanumeric).collect();
            if !id.is_empty() && id.len() <= 40 && best.as_ref().is_none_or(|(first, _)| at < *first) {
                best = Some((at, if emoji { Line::Emoji(id) } else { Line::Stickers(id) }));
            }
        }
    }
    best.map(|(_, line)| line)
}

/// Where LINE keeps a pack's list.
pub fn meta_url(line: &Line) -> String {
    match line {
        Line::Stickers(id) => format!("{CDN}/stickershop/v1/product/{id}/iphone/productInfo.meta"),
        Line::Emoji(id) => format!("{CDN}/sticonshop/v1/{id}/sticon/iphone/meta.json"),
    }
}

/// The store page, which names an emoji pack.
pub fn store_url(line: &Line, language: &str) -> String {
    let lang = match language {
        "zh_TW" => "zh-Hant",
        "zh_CN" => "zh-Hans",
        other => other,
    };
    match line {
        Line::Stickers(id) => format!("https://store.line.me/stickershop/product/{id}/{lang}"),
        Line::Emoji(id) => format!("https://store.line.me/emojishop/product/{id}/{lang}"),
    }
}

/// A name in the language asked for, from LINE's `{ "en": …, "ja": … }`.
pub fn localized(names: &Value, language: &str) -> String {
    let keys: Vec<&str> = match language {
        "zh_TW" => vec!["zh_TW", "zh-Hant"],
        "zh_CN" => vec!["zh_CN", "zh-Hans"],
        "id" => vec!["id", "in"],
        other => vec![other],
    };
    for key in keys.into_iter().chain(["en"]) {
        if let Some(name) = names[key].as_str().filter(|name| !name.is_empty()) {
            return name.to_owned();
        }
    }
    names.as_object().and_then(|all| all.values().find_map(Value::as_str)).unwrap_or_default().to_owned()
}

/// A sticker pack from LINE's `productInfo.meta`.
pub fn sticker_pack(id: &str, meta: &Value, language: &str) -> Option<Pack> {
    let stickers = meta["stickers"].as_array()?;
    let kind = meta["stickerResourceType"].as_str().unwrap_or("STATIC");
    let moving = meta["hasAnimation"] == true || kind.contains("ANIMATION") || kind.contains("POPUP");
    let pack = format!("line:{id}");
    let list = stickers
        .iter()
        .filter_map(|sticker| {
            let sid = match &sticker["id"] {
                Value::Number(n) => n.to_string(),
                Value::String(s) => s.clone(),
                _ => return None,
            };
            let base = format!("{CDN}/stickershop/v1/sticker/{sid}/iPhone");
            let anim = if kind.contains("POPUP") {
                format!("{base}/sticker_popup.png")
            } else if moving {
                format!("{base}/sticker_animation@2x.png")
            } else {
                String::new()
            };
            Some(Sticker { id: sid.clone(), title: sid, image: format!("{base}/sticker@2x.png"), anim, pack: pack.clone() })
        })
        .collect::<Vec<_>>();
    Some(Pack {
        id: pack,
        title: localized(&meta["title"], language),
        author: localized(&meta["author"], language),
        logo: format!("{CDN}/stickershop/v1/product/{id}/LINEStorePC/main.png"),
        stickers: list,
    })
}

/// An emoji pack from LINE's `meta.json`, named from its store page.
pub fn emoji_pack(id: &str, meta: &Value, title: &str) -> Option<Pack> {
    let orders = meta["orders"].as_array()?;
    let pack = format!("line-emoji:{id}");
    let stickers = orders
        .iter()
        .filter_map(Value::as_str)
        .map(|order| Sticker {
            id: format!("{id}:{order}"),
            title: meta["altTexts"][order].as_str().unwrap_or(order).to_owned(),
            image: format!("{CDN}/sticonshop/v1/sticon/{id}/iPhone/{order}.png"),
            anim: String::new(),
            pack: pack.clone(),
        })
        .collect();
    Some(Pack {
        id: pack,
        title: if title.is_empty() { format!("LINE emoji {id}") } else { title.to_owned() },
        author: String::new(),
        logo: format!("{CDN}/sticonshop/v1/sticon/{id}/iPhone/tab_on.png"),
        stickers,
    })
}

fn unescape(text: &str) -> String {
    text.replace("&quot;", "\"").replace("&#39;", "'").replace("&#x27;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// A pack's name from its store page's `og:title`, without " – LINE …".
pub fn page_title(html: &str) -> String {
    let Some(at) = html.find("property=\"og:title\"") else { return String::new() };
    let tag_start = html[..at].rfind('<').unwrap_or(0);
    let tag_end = html[at..].find('>').map(|end| at + end).unwrap_or(html.len());
    let tag = &html[tag_start..tag_end];
    let Some(content) = tag.find("content=\"") else { return String::new() };
    let value = &tag[content + 9..];
    let value = value.split('"').next().unwrap_or_default();
    let title = unescape(value);
    let title = title.split(" – LINE").next().unwrap_or(&title);
    title.split(" - LINE").next().unwrap_or(title).trim().to_owned()
}

/// The smaller picture LINE keeps beside the larger.
pub fn small(url: &str) -> String {
    url.replace("@2x.", ".")
}

/// Whether a picture can be shown and fetched: on a host the manifest lists.
pub fn reachable(url: &str) -> bool {
    url.starts_with("https://stickershop.line-scdn.net/") || url.starts_with("https://store.line.me/")
}

/// Packs from a MoreStickers file (`.stickerpack`, `.stickerpacks`): one
/// pack or a list, each `{ id, title, author?, logo, stickers: [{ id, image,
/// title, isAnimated? }] }`; this plugin's own export reads the same way.
pub fn import(text: &str) -> Result<Vec<Pack>, String> {
    let value: Value = json::from_str(text).map_err(|error| format!("it isn't JSON: {error}"))?;
    let list = match value {
        Value::Array(list) => list,
        one @ Value::Object(_) => vec![one],
        _ => return Err("it holds no sticker pack".to_owned()),
    };
    let mut packs = Vec::new();
    for item in list {
        let id = item["id"].as_str().unwrap_or_default().to_owned();
        let stickers: Vec<Sticker> = item["stickers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|sticker| {
                let image = sticker["image"].as_str().filter(|image| image.starts_with("https://"))?.to_owned();
                let moving = sticker["isAnimated"] == true;
                Some(Sticker {
                    id: sticker["id"].as_str().unwrap_or(&image).to_owned(),
                    title: sticker["title"].as_str().unwrap_or_default().to_owned(),
                    anim: if moving { image.clone() } else { String::new() },
                    image,
                    pack: id.clone(),
                })
            })
            .collect();
        if id.is_empty() || stickers.is_empty() {
            continue;
        }
        let author = match &item["author"] {
            Value::String(name) => name.clone(),
            other => other["name"].as_str().unwrap_or_default().to_owned(),
        };
        let logo = item["logo"]["image"].as_str().or(item["logo"].as_str()).map(str::to_owned).unwrap_or_else(|| stickers[0].image.clone());
        packs.push(Pack { title: item["title"].as_str().filter(|t| *t != "null").unwrap_or(&id).to_owned(), id, author, logo, stickers });
    }
    if packs.is_empty() {
        return Err("it holds no sticker pack with pictures".to_owned());
    }
    Ok(packs)
}

/// Packs in the MoreStickers file format.
pub fn export(packs: &[Pack]) -> String {
    let as_sticker = |sticker: &Sticker| {
        let moving = !sticker.anim.is_empty();
        json!({ "id": sticker.id, "image": if moving { &sticker.anim } else { &sticker.image }, "title": sticker.title,
                "stickerPackId": sticker.pack, "isAnimated": moving })
    };
    let list: Vec<Value> = packs
        .iter()
        .map(|pack| {
            json!({ "id": pack.id, "title": pack.title, "author": { "name": pack.author },
                    "logo": { "id": format!("{}:logo", pack.id), "image": pack.logo, "title": pack.title, "stickerPackId": pack.id },
                    "stickers": pack.stickers.iter().map(as_sticker).collect::<Vec<_>>() })
        })
        .collect();
    json::to_string(&list).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_pages() {
        let page = r#"<html><link rel="canonical" href="https://store.line.me/stickershop/product/8525/en"><div data-test="sticker-name-title">Cats</div></html>"#;
        assert_eq!(line_pack_in_html(page), Some(Line::Stickers("8525".into())));
        let emoji = r#"<a href="https://store.line.me/emojishop/product/5ac1bfd5040ab15980c9b435/en">x</a>"#;
        assert_eq!(line_pack_in_html(emoji), Some(Line::Emoji("5ac1bfd5040ab15980c9b435".into())));
        assert_eq!(line_pack_in_html("<html>nothing</html>"), None);
    }

    #[test]
    fn links() {
        assert_eq!(line_pack("https://store.line.me/stickershop/product/11537/en"), Some(Line::Stickers("11537".into())));
        assert_eq!(line_pack("https://store.line.me/emojishop/product/5ac1bfd5040ab15980c9b435/ja?from=x"), Some(Line::Emoji("5ac1bfd5040ab15980c9b435".into())));
        assert_eq!(line_pack("line.me/S/sticker/1"), None);
        assert_eq!(line_pack("https://evil.example/stickershop/product/1/en"), None);
        assert_eq!(line_pack("  42 "), Some(Line::Stickers("42".into())));
        assert_eq!(line_pack("5AC1BFD5040AB15980C9B435"), Some(Line::Emoji("5ac1bfd5040ab15980c9b435".into())));
        assert_eq!(meta_url(&Line::Stickers("1".into())), "https://stickershop.line-scdn.net/stickershop/v1/product/1/iphone/productInfo.meta");
        assert_eq!(store_url(&Line::Emoji("ab".into()), "zh_TW"), "https://store.line.me/emojishop/product/ab/zh-Hant");
    }

    #[test]
    fn line_packs() {
        let meta = json!({ "packageId": 11537, "title": { "en": "Brown", "zh-Hant": "熊大" }, "author": { "en": "LINE" },
            "hasAnimation": true, "stickerResourceType": "ANIMATION", "stickers": [{ "id": 52002734, "width": 1, "height": 1 }] });
        let pack = sticker_pack("11537", &meta, "zh_TW").unwrap();
        assert_eq!(pack.title, "熊大");
        assert_eq!(pack.stickers[0].image, "https://stickershop.line-scdn.net/stickershop/v1/sticker/52002734/iPhone/sticker@2x.png");
        assert_eq!(pack.stickers[0].anim, "https://stickershop.line-scdn.net/stickershop/v1/sticker/52002734/iPhone/sticker_animation@2x.png");
        assert_eq!(small(&pack.stickers[0].anim), "https://stickershop.line-scdn.net/stickershop/v1/sticker/52002734/iPhone/sticker_animation.png");
        assert_eq!(sticker_pack("1", &json!({ "title": { "ja": "ムーン" }, "stickers": [{ "id": 4 }] }), "ko").unwrap().title, "ムーン");
        let emoji = emoji_pack("abc", &json!({ "orders": ["001"], "altTexts": { "001": "moon heart eyes" } }), "Moon").unwrap();
        assert_eq!(emoji.stickers[0].title, "moon heart eyes");
        assert_eq!(emoji.stickers[0].image, "https://stickershop.line-scdn.net/sticonshop/v1/sticon/abc/iPhone/001.png");
        assert_eq!(page_title("<meta property=\"og:title\" content=\"Face Body &amp; Emotion – LINE Emoji | LINE STORE\" />"), "Face Body & Emotion");
        assert!(sticker_pack("1", &json!({}), "en").is_none());
    }

    #[test]
    fn files_travel_both_ways() {
        let pack = Pack { id: "p".into(), title: "P".into(), author: "A".into(), logo: "https://x.example/l.png".into(),
            stickers: vec![Sticker { id: "1".into(), title: "one".into(), image: "https://x.example/1.png".into(), anim: String::new(), pack: "p".into() }] };
        assert_eq!(import(&export(std::slice::from_ref(&pack))).unwrap(), vec![pack]);
        let original = r#"{"id":"MoreStickers:Line:Pack:1","title":"null","logo":{"image":"https://stickershop.line-scdn.net/a.png"},
            "stickers":[{"id":"s","image":"https://stickershop.line-scdn.net/s.png","title":"s","isAnimated":true},{"id":"bad","image":"file:///x"}]}"#;
        let read = import(original).unwrap();
        assert_eq!(read[0].title, "MoreStickers:Line:Pack:1");
        assert_eq!(read[0].stickers.len(), 1);
        assert_eq!(read[0].stickers[0].anim, "https://stickershop.line-scdn.net/s.png");
        assert!(import("[]").is_err() && import("nope").is_err());
        assert!(reachable("https://stickershop.line-scdn.net/x.png") && !reachable("https://example.com/x.png"));
    }
}
