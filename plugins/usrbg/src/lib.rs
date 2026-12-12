//! USRBG: profile banners from the USRBG database.
//!
//! Re-implemented from the behaviour of Vencord's USRBG (GPL-3.0); no code of
//! it is used. Vencord downloads the whole list of people (six megabytes),
//! which is more than one answer carries in Yapfast, so each person's banner is
//! checked on its own with a `HEAD`, and the answer kept. An identity has to be
//! answered at once, so the first time someone is shown the banner isn't known
//! yet; Yapfast asks again after five minutes, and it is there.

use std::collections::BTreeMap;

use kit::{Host, IdentityRequest, Identify};
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const BANNERS: &str = "https://usrbg.is-hardly.online/usrbg/v2/";

/// What is known of one person: whether they have a banner, and since when.
type Known = BTreeMap<String, (bool, u64)>;

#[derive(Default)]
struct Usrbg {
    host: Host,
    now: u64,
}

impl Usrbg {
    fn known(&self) -> Known {
        self.host.get("known").unwrap_or_default()
    }
}

impl Identify for Usrbg {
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
        let stale = self.host.integer("hours").max(1) as u64 * 3_600_000;
        match self.known().get(&id) {
            Some((has, at)) if self.now.saturating_sub(*at) < stale || self.now == 0 => {
                return has.then(|| json!({ "banner": format!("{BANNERS}{id}") }));
            }
            _ => {}
        }
        let request = HttpRequest { method: "HEAD".into(), ..HttpRequest::get(format!("{BANNERS}{id}")) };
        self.host.ask(method::HTTP_FETCH, &request, &format!("head:{id}"));
        None
    }
}

impl Plugin for Usrbg {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        self.now = kit::now_ms();
        let mut known = self.known();
        let mut changed = false;
        for (tag, answer) in answers.replies {
            let Some(id) = tag.strip_prefix("head:") else { continue };
            match kit::status_of(answer) {
                Ok(status) if status == 200 || status == 404 => {
                    known.insert(id.to_owned(), (status == 200, self.now));
                    changed = true;
                    if status == 200 {
                        kit::refresh_identity(None);
                    }
                }
                Ok(status) => log::warn(format!("USRBG answered {status} for {id}")),
                Err(why) => log::warn(format!("USRBG: {why}")),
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

yapfast_plugin!(Usrbg);
kit::export!(identity: Usrbg);
