//! Invites: `discord.invite` looks one up before joining (`servers.read`,
//! answered later) and `ui.open_invite` opens it as a click on its link does
//! (no capability, a recent click). The person joins, never the plugin.
//!
//! ```ignore
//! kit::invite::lookup("https://discord.gg/abc").ask(&mut host, "invite");     // later
//! if let Some(card) = kit::invite::answer(&reply) { if !card.member { /* offer "Join" */ } }
//! kit::invite::open("abc").call();                                           // from a click
//! ```
//!
//! `kit::server::invite` is the older `invites.get` (inviter, expiry,
//! features); this one is what an invite card shows (members, online, whether
//! the account is in already, the room joining lands in).

use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::json;
use yapfast_pdk::wire::method;

use crate::request::{Request, answer as read};

pub use yapfast_pdk::discord::Invite;

/// `discord.invite`: a code, a link or words holding one.
pub fn lookup(code_or_link: &str) -> Request {
    Request::new(method::DISCORD_INVITE, json!({ "code": crate::server::invite_code(code_or_link) }))
}

/// Its answer.
pub fn answer(answer_: &HostReturn) -> Option<Invite> {
    read(answer_)
}

/// `ui.open_invite`.
pub fn open(code_or_link: &str) -> Request {
    Request::new(method::UI_OPEN_INVITE, json!({ "code": crate::server::invite_code(code_or_link) }))
}

/// The codes in some text: `discord.gg/x`, `discord.com/invite/x`,
/// `discordapp.com/invite/x`, without the rest of the words.
pub fn codes_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let word = word.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | ',' | '.' | '!' | '?'));
        let word = word.trim_start_matches("https://").trim_start_matches("http://");
        let rest = ["discord.gg/", "discord.com/invite/", "discordapp.com/invite/"].iter().find_map(|p| word.strip_prefix(p));
        if let Some(code) = rest {
            let code: String = code.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
            if !code.is_empty() && !out.contains(&code) {
                out.push(code);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_take_a_link_or_a_code() {
        assert_eq!(lookup("https://discord.gg/abc/").payload, json!({ "code": "abc" }));
        assert_eq!(lookup("abc").method, "discord.invite");
        assert_eq!(open("discord.gg/xyz?event=1").payload, json!({ "code": "xyz" }));
        assert_eq!(open("x").method, "ui.open_invite");
    }

    #[test]
    fn the_answer() {
        let reply = HostReturn::Ok(json!({
            "code": "abc", "server": "1", "name": "Cats", "room": "discord:1:2", "channel": "general",
            "voice": false, "members": 10, "online": 3, "member": true
        }));
        let card = answer(&reply).unwrap();
        assert!(card.member && !card.voice);
        assert_eq!((card.members, card.online), (Some(10), Some(3)));
        assert_eq!(answer(&HostReturn::Denied { reason: "no".into() }), None);
    }

    #[test]
    fn codes_in_words() {
        let found = codes_in("join <https://discord.gg/abc>, or discord.com/invite/d-e. also discord.gg/abc");
        assert_eq!(found, ["abc", "d-e"]);
        assert!(codes_in("nothing here").is_empty());
    }
}
