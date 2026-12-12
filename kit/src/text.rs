//! Small text helpers the ports share.

/// Percent-encodes a query value, as `encodeURIComponent` does.
pub fn url_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Fills `{name}` placeholders from `values`; an unknown one stays as written.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let name = &after[..close];
                match values.iter().find(|(key, _)| *key == name) {
                    Some((_, value)) => out.push_str(value),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Parses `#rgb` or `#rrggbb` into `0xRRGGBB`.
pub fn colour(text: &str) -> Option<u32> {
    let hex = text.trim().strip_prefix('#')?;
    let full = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => hex.to_owned(),
        _ => return None,
    };
    u32::from_str_radix(&full, 16).ok()
}

/// A Discord snowflake is digits only, 15 to 21 of them.
pub fn is_snowflake(text: &str) -> bool {
    (15..=21).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// The bare Discord id inside a Yapfast id such as `d:123/456` or `discord:789`:
/// the last run of digits.
pub fn discord_id(id: &str) -> Option<&str> {
    let tail = id.rsplit(|c: char| !c.is_ascii_digit()).find(|part| !part.is_empty())?;
    is_snowflake(tail).then_some(tail)
}

// Discord's ids and text, from the PDK: one id per kind on every surface (the
// host's docs/plugins/abi.md "Ids"), and the mentions and links Discord wants
// written from them.
pub use yapfast_pdk::discord::{
    channel_link, channel_mention, is_dm, message_id, message_link, person_id, role_mention,
    role_target, room_parts, server_id, user_mention,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_and_filling() {
        assert_eq!(url_encode("a b&ç"), "a%20b%26%C3%A7");
        assert_eq!(fill("{user} joined {channel}", &[("user", "Ada")]), "Ada joined {channel}");
        assert_eq!(colour("#f80"), Some(0xff8800));
        assert_eq!(discord_id("d:1234567890123456/9876543210987654"), Some("9876543210987654"));
        assert_eq!(discord_id("room-1"), None);
    }
}
