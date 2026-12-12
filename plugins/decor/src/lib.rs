//! Decor: avatar decorations from the Decor library.
//!
//! Re-implemented from the behaviour of Vencord's Decor (GPL-3.0); no code of
//! it is used. People are looked up in batches through Decor's public
//! `/api/users` and the answers kept; an identity answers from what is kept,
//! so someone shown for the first time gets their decoration when Yapfast asks
//! again. Choosing your own decoration needs Decor's sign-in, which goes
//! through Discord's OAuth, and isn't here.

use std::collections::BTreeMap;

use kit::{Host, IdentityRequest, Identify};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const API: &str = "https://decor.fieryflames.dev/api/users?ids=";
const CDN: &str = "https://ugc.decor.fieryflames.dev/";

/// Each person's decoration asset (`a_` first when animated), or empty for none, and when it was read.
type Known = BTreeMap<String, (String, u64)>;

/// The picture address for an asset.
pub fn picture(asset: &str, animate: bool) -> String {
    let asset = if animate { asset } else { asset.strip_prefix("a_").unwrap_or(asset) };
    format!("{CDN}{asset}.png")
}

#[derive(Default)]
struct Decor {
    host: Host,
    now: u64,
    asked: Vec<String>,
}

impl Identify for Decor {
    fn identity(&mut self, request: IdentityRequest) -> Option<Value> {
        // An identity has 16 ms: the time as answers and events last left it,
        // asked of the app only the first time (app.now is a round trip).
        if self.now == 0 {
            self.now = kit::now_ms();
        }
        if request.own && !self.host.boolean("own") {
            return None;
        }
        let id = kit::text::discord_id(&request.person)?.to_owned();
        let known: Known = self.host.get("known").unwrap_or_default();
        let stale = self.host.integer("hours").max(1) as u64 * 3_600_000;
        if let Some((asset, at)) = known.get(&id)
            && (self.now == 0 || self.now.saturating_sub(*at) < stale)
        {
            return (!asset.is_empty()).then(|| json!({ "decoration": picture(asset, self.host.boolean("animate")) }));
        }
        if !self.asked.contains(&id) {
            self.asked.push(id.clone());
            let ids = json!([id]).to_string();
            let url = format!("{API}{}", kit::text::url_encode(&ids));
            self.host.ask(method::HTTP_FETCH, yapfast_pdk::http::HttpRequest::get(url), &format!("users:{id}"));
        }
        None
    }
}

impl Plugin for Decor {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        self.now = kit::now_ms();
        let mut known: Known = self.host.get("known").unwrap_or_default();
        let mut changed = false;
        for (tag, answer) in answers.replies {
            let Some(id) = tag.strip_prefix("users:") else { continue };
            self.asked.retain(|asked| asked != id);
            match kit::body_text(answer) {
                Ok((200, body)) => {
                    let found: BTreeMap<String, String> = yapfast_pdk::json::from_str(&body).unwrap_or_default();
                    let asset = found.get(id).cloned().unwrap_or_default();
                    if !asset.is_empty() {
                        kit::refresh_identity(None);
                    }
                    known.insert(id.to_owned(), (asset, self.now));
                    changed = true;
                }
                Ok((status, _)) => log::warn(format!("Decor answered {status}")),
                Err(why) => log::warn(format!("Decor: {why}")),
            }
        }
        if changed {
            self.host.put("known", &known);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.now = event.at();
        Ok(())
    }
}

yapfast_plugin!(Decor);
kit::export!(identity: Decor);

#[cfg(test)]
mod tests {
    use super::picture;

    #[test]
    fn pictures() {
        assert_eq!(picture("a_abc", true), "https://ugc.decor.fieryflames.dev/a_abc.png");
        assert_eq!(picture("a_abc", false), "https://ugc.decor.fieryflames.dev/abc.png");
    }
}
