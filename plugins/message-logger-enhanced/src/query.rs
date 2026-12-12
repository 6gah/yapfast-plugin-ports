//! The log window's Filter Messages: words that must appear, and Enhanced's
//! `key:value` filters (`user:`, `channel:`, `server:`, `has:`, `before:` ...),
//! each negated by a leading `!`.

use crate::model::Rec;
use crate::time;

/// The keys a filter may name, as Enhanced's `validIdSearchTypes`.
const KEYS: [&str; 13] = ["server", "guild", "channel", "in", "user", "from", "message", "has", "before", "after", "around", "near", "during"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub key: String,
    pub value: String,
    pub negate: bool,
}

/// One word of the query: a filter, or plain text.
pub fn parse_word(word: &str) -> Result<Filter, String> {
    let trimmed = word.trim();
    let (negate, rest) = match trimmed.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, trimmed),
    };
    if let Some((key, value)) = rest.split_once(':')
        && !value.is_empty()
        && KEYS.contains(&key)
    {
        return Ok(Filter { key: key.to_owned(), value: value.to_owned(), negate });
    }
    Err(word.to_owned())
}

/// The filters and the plain words of a whole query.
pub fn tokenize(query: &str) -> (Vec<Filter>, Vec<String>) {
    let mut filters = Vec::new();
    let mut words = Vec::new();
    for word in query.split(' ').filter(|word| !word.trim().is_empty()) {
        match parse_word(word) {
            Ok(filter) => filters.push(filter),
            Err(word) => words.push(word),
        }
    }
    (filters, words)
}

/// What the filters ask the window about a record's place.
pub trait Names {
    fn channel(&self, room: &str) -> Option<String>;
    fn server(&self, server: &str) -> Option<String>;
}

const LINK: &[&str] = &["http://", "https://", "www."];

fn contains_ci(haystack: &str, needle: &str) -> bool {
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

/// Enhanced's `doesMatch`.
pub fn does_match(filter: &Filter, rec: &Rec, names: &dyn Names) -> bool {
    let value = filter.value.as_str();
    match filter.key.as_str() {
        "in" | "channel" => match names.channel(&rec.room) {
            None => rec.channel() == value || rec.room == value,
            Some(name) => rec.channel() == value || rec.room == value || contains_ci(name.trim_start_matches('#'), value.trim_start_matches('#')),
        },
        "message" => rec.id == value || crate::model::bare_id(&rec.id) == value,
        "from" | "user" => rec.author == value || contains_ci(&rec.username, value) || contains_ci(&rec.name, value),
        "guild" | "server" => match rec.server() {
            None => false,
            Some(server) => match names.server(server) {
                None => server == value,
                Some(name) => server == value || contains_ci(&name, value),
            },
        },
        "before" => time::parse_iso(value).is_some_and(|at| rec.at < at),
        "after" => time::parse_iso(value).is_some_and(|at| rec.at > at),
        "around" | "near" | "during" => time::parse_iso(value).is_some_and(|at| rec.at.abs_diff(at) < 24 * 3_600_000),
        "has" => match value {
            "attachment" => !rec.files.is_empty(),
            "image" => rec.files.iter().any(|file| file.is_image()),
            "video" => rec.files.iter().any(|file| file.is_video()),
            // A message's embeds aren't kept: a link in it is what makes one.
            "embed" | "link" => LINK.iter().any(|link| rec.body.contains(link)),
            _ => false,
        },
        _ => false,
    }
}

/// Whether `rec` passes the whole query.
pub fn passes(query: &str, rec: &Rec, names: &dyn Names) -> bool {
    let (filters, words) = tokenize(query);
    filters.iter().all(|filter| does_match(filter, rec, names) != filter.negate)
        && words.iter().all(|word| contains_ci(&rec.body, word) || rec.edits.iter().any(|edit| contains_ci(&edit.body, word)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{FileRef, Rec};

    struct Known;
    impl Names for Known {
        fn channel(&self, room: &str) -> Option<String> {
            (room == "discord:10:20").then(|| "#general".to_owned())
        }
        fn server(&self, server: &str) -> Option<String> {
            (server == "10").then(|| "The Hangout".to_owned())
        }
    }

    fn rec() -> Rec {
        Rec {
            id: "d:900".into(),
            room: "discord:10:20".into(),
            author: "42".into(),
            name: "Ada".into(),
            username: "ada_l".into(),
            body: "look at https://example.com now".into(),
            at: 1_767_225_600_000,
            files: vec![FileRef { name: "cat.png".into(), ..FileRef::default() }],
            ..Rec::default()
        }
    }

    #[test]
    fn words_and_filters_are_told_apart() {
        let (filters, words) = tokenize("hello user:ada  !has:video world nonsense:x before:");
        assert_eq!(words, ["hello", "world", "nonsense:x", "before:"]);
        assert_eq!(filters, [
            Filter { key: "user".into(), value: "ada".into(), negate: false },
            Filter { key: "has".into(), value: "video".into(), negate: true },
        ]);
        // A value keeps its colons: a channel's room id, a time.
        assert_eq!(parse_word("channel:discord:10:20").unwrap().value, "discord:10:20");
    }

    #[test]
    fn each_filter_matches_what_enhanced_does() {
        let yes = |query: &str| passes(query, &rec(), &Known);
        assert!(yes("user:42") && yes("user:ADA") && yes("from:ada_l") && !yes("user:bob"));
        assert!(yes("channel:20") && yes("in:general") && yes("channel:discord:10:20") && !yes("channel:memes"));
        assert!(yes("server:10") && yes("guild:hangout") && !yes("server:other"));
        assert!(yes("message:900") && !yes("message:901"));
        assert!(yes("has:attachment") && yes("has:image") && !yes("has:video") && yes("has:link") && yes("has:embed") && !yes("has:sticker"));
        assert!(yes("before:2026-02-01") && !yes("before:2025-12-31") && yes("after:2025-12-31") && !yes("after:2026-02-01"));
        assert!(yes("around:2026-01-01T12:00:00Z") && !yes("near:2026-01-03"));
        assert!(yes("!user:bob") && !yes("!user:ada") && yes("!has:video"));
        assert!(yes("look EXAMPLE") && !yes("look missing") && yes("user:ada look has:image"));
    }

    #[test]
    fn earlier_versions_are_searched_too() {
        let mut edited = rec();
        edited.edits.push(crate::model::Edit { at: 1, body: "an older wording".into() });
        assert!(passes("older wording", &edited, &Known));
        assert!(!passes("older wording", &rec(), &Known));
    }
}
