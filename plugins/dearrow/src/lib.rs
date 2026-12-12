//! DeArrow: the crowd-sourced title and thumbnail of a YouTube video, under
//! the message that links to it.
//!
//! Re-implemented from the behaviour of Vencord's Dearrow (GPL-3.0); no code of
//! it is used. DeArrow answers `branding?videoID=` with the titles and
//! thumbnails people voted for; the top one is used when its votes aren't
//! negative, and a thumbnail only when it isn't just the original.

use std::collections::{BTreeMap, HashSet};

use kit::{Decorate, DecorateRequest, Decoration, Host, ui};
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const KEPT: usize = 400;

/// What DeArrow says of one video: a title and a thumbnail time, either maybe.
type Branding = (Option<String>, Option<f64>);

#[derive(Default)]
struct Dearrow {
    host: Host,
    kept: Option<BTreeMap<String, Branding>>,
    asked: HashSet<String>,
    /// Videos whose Dearrow button was clicked: they show the other way from
    /// Dearrow By Default until Yapfast restarts, as Vencord's embeds do.
    flipped: HashSet<String>,
}

fn is_id(text: &str) -> bool {
    text.len() == 11 && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The YouTube video ids a text links to, in order, once each.
pub fn videos(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in body.split(|c: char| c.is_whitespace() || c == '<' || c == '>') {
        let Some(rest) = word.strip_prefix("https://").or_else(|| word.strip_prefix("http://")) else { continue };
        let rest = rest.strip_prefix("www.").or_else(|| rest.strip_prefix("m.")).or_else(|| rest.strip_prefix("music.")).unwrap_or(rest);
        let id = if let Some(tail) = rest.strip_prefix("youtu.be/") {
            tail.get(..11)
        } else if let Some(tail) = rest.strip_prefix("youtube.com/") {
            if let Some(shorts) = tail.strip_prefix("shorts/").or_else(|| tail.strip_prefix("embed/")).or_else(|| tail.strip_prefix("live/")) {
                shorts.get(..11)
            } else if tail.starts_with("watch") {
                tail.split(['?', '&']).find_map(|part| part.strip_prefix("v=")).and_then(|v| v.get(..11))
            } else {
                None
            }
        } else {
            None
        };
        if let Some(id) = id.filter(|id| is_id(id))
            && !out.iter().any(|known| known == id)
        {
            out.push(id.to_owned());
        }
    }
    out
}

/// A title as DeArrow means it: its `>` markers (leave this word alone) gone.
pub fn clean(title: &str) -> String {
    title
        .split(' ')
        .map(|word| word.strip_prefix('>').filter(|rest| !rest.is_empty()).unwrap_or(word))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The title and thumbnail time out of DeArrow's answer.
pub fn read_branding(body: &str) -> Branding {
    let Ok(value) = json::from_str::<Value>(body) else { return (None, None) };
    let title = value["titles"][0]["votes"]
        .as_i64()
        .filter(|votes| *votes >= 0)
        .and_then(|_| value["titles"][0]["title"].as_str())
        .map(clean)
        .filter(|title| !title.trim().is_empty());
    let first = &value["thumbnails"][0];
    let thumb = first["votes"]
        .as_i64()
        .filter(|votes| *votes >= 0 && first["original"] != true)
        .and_then(|_| first["timestamp"].as_f64());
    (title, thumb)
}

impl Dearrow {
    fn kept(&mut self) -> &mut BTreeMap<String, Branding> {
        if self.kept.is_none() {
            self.kept = Some(self.host.get("kept").unwrap_or_default());
        }
        self.kept.as_mut().expect("loaded above")
    }

    fn arrived(&mut self, id: &str, answer: yapfast_pdk::call::HostReturn) {
        self.asked.remove(id);
        let branding = match kit::body_text(answer) {
            Ok((200, body)) => read_branding(&body),
            Ok((404, _)) => (None, None),
            _ => return,
        };
        let kept = self.kept();
        kept.insert(id.to_owned(), branding);
        while kept.len() > KEPT {
            let first = kept.keys().next().cloned();
            if let Some(first) = first {
                kept.remove(&first);
            }
        }
        let snapshot = kept.clone();
        self.host.put("kept", &snapshot);
        kit::redecorate();
    }
}

impl Decorate for Dearrow {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        if request.body.is_empty() || !request.body.contains("yout") || (request.own && !self.host.boolean("mine")) {
            return None;
        }
        // Vencord's Replace Elements: everything, titles only or thumbnails only.
        let replace = self.host.string("replace_elements");
        let (titles, thumbs) = (replace != "thumbnails", replace != "titles");
        let (by_default, button) = (self.host.boolean("dearrow_by_default"), !self.host.boolean("hide_button"));
        // A card takes 64 rows and cells; a video is at most four rows (a divider,
        // the provider line, the title, the thumbnail) of two cells.
        let most = (self.host.integer("most").max(1) as usize).min(16);
        let mut rows = Vec::new();
        for id in videos(&request.body).into_iter().take(most) {
            let known = self.kept().get(&id).cloned();
            let Some((title, thumb)) = known else {
                if self.asked.insert(id.clone()) {
                    let url = format!("https://sponsor.ajay.app/api/branding?videoID={id}");
                    if let Some(answer) = self.host.ask(method::HTTP_FETCH, HttpRequest::get(url), &format!("branding:{id}")) {
                        self.arrived(&id, answer);
                    }
                }
                continue;
            };
            let title = title.filter(|_| titles);
            let thumb = thumb.filter(|_| thumbs);
            if title.is_none() && thumb.is_none() {
                continue;
            }
            let on = by_default != self.flipped.contains(&id);
            if !on && !button {
                continue;
            }
            if !rows.is_empty() {
                rows.push(ui::row([ui::divider()]));
            }
            // Discord's embed: the provider line, Vencord's 24 px logo button
            // at its top right (grey when off), the title in the link colour,
            // and the thumbnail under it, as wide as an embed's.
            let mut head = vec![ui::muted("YouTube")];
            if button {
                let mut logo = ui::image(if on { "asset:assets/logo.png" } else { "asset:assets/logo-off.png" }, "Dearrow");
                logo["id"] = json!(format!("dearrow.{id}"));
                logo["width"] = json!(24);
                logo["height"] = json!(24);
                head.push(ui::at_end(ui::tip(logo, if on { "This embed has been dearrowed, click to restore" } else { "Click to dearrow" })));
            }
            rows.push(ui::row(head));
            if !on {
                continue;
            }
            if let Some(title) = &title {
                let mut heading = ui::heading(title);
                heading["tone"] = json!("accent");
                rows.push(ui::row([heading]));
            }
            if let Some(time) = thumb {
                let src = format!("https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID={id}&time={time}");
                let mut picture = ui::image(&src, title.as_deref().unwrap_or("DeArrow thumbnail"));
                picture["width"] = json!(400);
                picture["height"] = json!(225);
                rows.push(ui::row([picture]));
            }
        }
        if rows.is_empty() {
            return None;
        }
        Decoration::card(ui::tree(rows)).into_answer()
    }
}

impl Plugin for Dearrow {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A decoration has 16 ms: what it reads is read now, in activate's two seconds.
        self.host.read_all();
        self.kept();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            kit::redecorate();
        }
        for (tag, answer) in answers.replies {
            if let Some(id) = tag.strip_prefix("branding:") {
                self.arrived(id, answer);
            }
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { id, .. } = input {
            self.clicked(&id);
        }
    }
}

impl Dearrow {
    fn clicked(&mut self, id: &str) {
        if let Some(video) = id.strip_prefix("dearrow.") {
            if !self.flipped.remove(video) {
                self.flipped.insert(video.to_owned());
            }
            kit::redecorate();
        }
    }
}

yapfast_plugin!(Dearrow);
kit::export!(decorate: Dearrow);


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn videos_in_every_link_shape() {
        let body = "a https://youtu.be/dQw4w9WgXcQ?t=3 b <https://www.youtube.com/watch?feature=x&v=aaaaaaaaaaa> https://youtube.com/shorts/bbbbbbbbbbb https://youtu.be/dQw4w9WgXcQ https://example.com/watch?v=ccccccccccc";
        assert_eq!(videos(body), vec!["dQw4w9WgXcQ", "aaaaaaaaaaa", "bbbbbbbbbbb"]);
    }

    #[test]
    fn branding_follows_votes_and_originals() {
        let good = r#"{"titles":[{"title":">Real title >now","votes":1,"original":false}],"thumbnails":[{"timestamp":3.5,"original":false,"votes":0}]}"#;
        assert_eq!(read_branding(good), (Some("Real title now".into()), Some(3.5)));
        let bad = r#"{"titles":[{"title":"x","votes":-2}],"thumbnails":[{"timestamp":null,"original":true,"votes":9}]}"#;
        assert_eq!(read_branding(bad), (None, None));
        assert_eq!(read_branding("nope"), (None, None));
    }
}
