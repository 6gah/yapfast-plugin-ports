//! Google That: `/googlethat` sends a search link.
//!
//! Re-implemented from the behaviour of Equicord's GoogleThat; no code of it is
//! used.

use kit::{Host, text::url_encode};
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct GoogleThat {
    host: Host,
}

/// The address of a search for `query` on a named engine.
pub fn engine_address(name: &str) -> &'static str {
    match name {
        "Bing" => "https://www.bing.com/search?q=",
        "Yahoo" => "https://search.yahoo.com/search?p=",
        "DuckDuckGo" => "https://duckduckgo.com/?q=",
        "Baidu" => "https://www.baidu.com/s?wd=",
        "Yandex" => "https://yandex.com/search/?text=",
        "Ecosia" => "https://www.ecosia.org/search?q=",
        "Ask" => "https://www.ask.com/web?q=",
        "AOL" => "https://search.aol.com/aol/search?q=",
        "LetMeGoogleThatForYou" => "https://letmegooglethat.com/?q=",
        _ => "https://www.google.com/search?q=",
    }
}

/// The message for a query.
pub fn message(query: &str, engine: &str, custom: &str, hyperlink: bool, embed: bool) -> String {
    let base = if custom.trim().is_empty() { engine_address(engine) } else { custom.trim() };
    let url = format!("{base}{}", url_encode(query));
    match (hyperlink, embed) {
        (true, true) => format!("[{query}]({url})"),
        (true, false) => format!("[{query}](<{url}>)"),
        (false, true) => url,
        (false, false) => format!("<{url}>"),
    }
}

impl Plugin for GoogleThat {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let query = command.required_string("input")?.trim().to_owned();
        let Some(room) = command.room.clone() else {
            return Ok(Reply::failed("Open a conversation first."));
        };
        let body = message(
            &query,
            &self.host.string("engine"),
            &self.host.string("custom"),
            self.host.boolean("hyperlink"),
            self.host.boolean("embed"),
        );
        kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": body }));
        Ok(Reply::None)
    }
}

yapfast_plugin!(GoogleThat);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_shapes() {
        let url = "https://www.google.com/search?q=rust%20wasm";
        assert_eq!(message("rust wasm", "Google", "", false, true), url);
        assert_eq!(message("rust wasm", "Google", "", false, false), format!("<{url}>"));
        assert_eq!(message("rust wasm", "Google", "", true, true), format!("[rust wasm]({url})"));
        assert_eq!(message("rust wasm", "Google", "", true, false), format!("[rust wasm](<{url}>)"));
    }

    #[test]
    fn engines_and_a_custom_one() {
        assert!(message("a", "DuckDuckGo", "", false, true).starts_with("https://duckduckgo.com/?q="));
        assert_eq!(message("a b", "Google", "https://x.test/s?q=", false, true), "https://x.test/s?q=a%20b");
    }
}
