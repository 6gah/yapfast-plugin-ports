//! Friends (host-apis-b): requests and friendships (`relationships.add`,
//! `relationships.remove`) and friend invites (`friends.invites`,
//! `friends.invite_create`, `friends.invites_revoke`), all with
//! `relationships.write`, answered later; every one but `friends.invites`
//! needs a click. A friend's row on the friends page is marked with
//! [`crate::rail::PlaceMark::friend`].
//!
//! ```ignore
//! kit::friends::add("42").ask(&mut host, "add");             // or add_username("ann")
//! kit::friends::remove("42").ask(&mut host, "remove");
//! kit::friends::create_invite().ask(&mut host, "invite");     // answer: Discord's invite, `code` among it
//! ```

use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::json;
use yapfast_pdk::wire::method;

use crate::request::Request;

/// A friend request to `person`, or accepting theirs.
pub fn add(person: &str) -> Request {
    Request::new(method::RELATIONSHIPS_ADD, json!({ "person": person }))
}

/// A friend request by username, as the Add Friend page sends.
pub fn add_username(username: &str) -> Request {
    Request::new(method::RELATIONSHIPS_ADD, json!({ "username": username.trim().trim_start_matches('@') }))
}

/// Ends a friendship, or ignores a request to the account, or cancels one it sent.
pub fn remove(person: &str) -> Request {
    Request::new(method::RELATIONSHIPS_REMOVE, json!({ "person": person }))
}

/// The account's friend invites, as Discord lists them (no click needed).
pub fn invites() -> Request {
    Request::new(method::FRIENDS_INVITES, json!({}))
}

pub fn create_invite() -> Request {
    Request::new(method::FRIENDS_INVITE_CREATE, json!({}))
}

/// Revokes every friend invite the account made.
pub fn revoke_invites() -> Request {
    Request::new(method::FRIENDS_INVITES_REVOKE, json!({}))
}

/// A friend invite's link from `friends.invite_create`'s answer.
pub fn invite_link(answer: &HostReturn) -> Option<String> {
    match answer {
        HostReturn::Ok(value) => value["code"].as_str().filter(|code| !code.is_empty()).map(|code| format!("https://discord.gg/{code}")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests() {
        assert_eq!(add("4").payload, json!({ "person": "4" }));
        assert_eq!(add_username(" @ann ").payload, json!({ "username": "ann" }));
        assert_eq!(remove("4").method, "relationships.remove");
        assert_eq!(invites().method, "friends.invites");
        assert_eq!(create_invite().method, "friends.invite_create");
        assert_eq!(revoke_invites().method, "friends.invites_revoke");
        assert_eq!(invite_link(&HostReturn::Ok(json!({ "code": "abc" }))).as_deref(), Some("https://discord.gg/abc"));
        assert_eq!(invite_link(&HostReturn::Ok(json!({}))), None);
    }
}
