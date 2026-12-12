//! Which links a message has, and which of the person's patterns each matches.

use regex_lite::{Regex, RegexBuilder};

/// One pattern from the `patterns` list, ready to test.
pub struct Pattern {
    pub kind: String,
    pub pattern: String,
    pub label: String,
    /// Its own colour, `#rrggbb` (the original's default #eb7396 for none).
    pub colour: String,
    regex: Option<Regex>,
}

/// The original's highlight colour, a pattern's when its row names none.
// ytheme-ok the original's default highlight colour, a value the person can change
pub const DEFAULT_COLOUR: &str = "#eb7396";

/// What a pattern's row said wrong, for the page.
pub type Refusal = String;

impl Pattern {
    /// A pattern as its row says it; `Err` with why for one that can't match.
    pub fn new(kind: &str, pattern: &str, label: &str, colour: &str, case: bool) -> Result<Pattern, Refusal> {
        let pattern = pattern.trim();
        if pattern.is_empty() {
            return Err("it's empty".to_owned());
        }
        let kind = match kind {
            "domain" | "contains" | "regex" => kind,
            _ => "glob",
        };
        let regex = if kind == "regex" {
            Some(RegexBuilder::new(pattern).case_insensitive(!case).size_limit(1 << 20).build().map_err(|error| first_line(&error.to_string()))?)
        } else {
            None
        };
        let colour = kit::own_colour(colour).unwrap_or_else(|| DEFAULT_COLOUR.to_owned());
        let (pattern, label) = (pattern.to_owned(), label.trim().to_owned());
        Ok(Pattern { kind: kind.to_owned(), pattern: if case || kind == "regex" { pattern } else { pattern.to_lowercase() }, label, colour, regex })
    }

    /// What a person reads for it: its label, or the pattern itself.
    pub fn name(&self) -> String {
        if self.label.is_empty() { self.pattern.clone() } else { self.label.clone() }
    }

    /// `name`, as a line or a tooltip says it: a glob with no label loses its
    /// wildcard characters (`*youtu*` reads `youtu`).
    pub fn shown(&self) -> String {
        if self.label.is_empty() && self.kind == "glob" {
            let bare: String = self.pattern.chars().filter(|c| !matches!(c, '*' | '?')).collect();
            let bare = bare.trim_matches(|c: char| c == '.' || c == '/' || c.is_whitespace()).to_owned();
            if !bare.is_empty() {
                return bare;
            }
        }
        self.name()
    }

    /// Whether `url` matches. `case` says whether the person asked patterns
    /// to match case; a lower-cased pattern meets a lower-cased address.
    pub fn matches(&self, url: &str, case: bool) -> bool {
        let folded;
        let url = if case || self.kind == "regex" {
            url
        } else {
            folded = url.to_lowercase();
            &folded
        };
        match self.kind.as_str() {
            "regex" => self.regex.as_ref().is_some_and(|regex| regex.is_match(url)),
            "contains" => url.contains(&self.pattern),
            "domain" => {
                let host = host(url);
                let domain = self.pattern.to_lowercase();
                let domain = domain.trim_start_matches("*.").trim_start_matches('.');
                host == domain || host.ends_with(&format!(".{domain}"))
            }
            // Wildcards anywhere in the address, as the original's are.
            _ => glob(&format!("*{}*", self.pattern), url),
        }
    }
}

fn first_line(text: &str) -> String {
    let line = text.lines().find(|line| !line.trim().is_empty()).unwrap_or(text).trim();
    kit::ui::clip(line, 120)
}

/// The host of a web address: `example.com` in `https://user@Example.com:8/a`.
pub fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = if authority.starts_with('[') {
        authority.split_inclusive(']').next().unwrap_or(authority)
    } else {
        authority.split(':').next().unwrap_or(authority)
    };
    host.trim_end_matches('.').to_lowercase()
}

/// Whether `text` matches the whole wildcard `pattern`: `*` any run, `?` one character.
pub fn glob(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, t));
            p += 1;
        } else if let Some((sp, st)) = star {
            p = sp + 1;
            t = st + 1;
            star = Some((sp, st + 1));
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

/// A link a message's text has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The address as written, which a tooltip names.
    pub url: String,
    /// It is a masked link's: words in brackets that link here.
    pub masked: bool,
}

/// The masked links of a text, `[words](address)` or `[words](<address>)`:
/// where each sits, its words and its address.
fn masked_links(text: &str) -> Vec<(std::ops::Range<usize>, &str, &str)> {
    let mut found = Vec::new();
    for (middle, _) in text.match_indices("](") {
        let Some(open) = text[..middle].rfind('[') else { continue };
        if text[open + 1..middle].contains(']') {
            continue;
        }
        let after = &text[middle + 2..];
        let (dest, length) = if let Some(inner) = after.strip_prefix('<') {
            match inner.find(">)") {
                Some(close) => (&inner[..close], close + 3),
                None => continue,
            }
        } else {
            match after.find(|c: char| c == ')' || c.is_whitespace()) {
                Some(close) if after[close..].starts_with(')') => (&after[..close], close + 1),
                _ => continue,
            }
        };
        let lower = dest.to_ascii_lowercase();
        if lower.starts_with("https://") || lower.starts_with("http://") {
            found.push((open..middle + 2 + length, &text[open + 1..middle], dest));
        }
    }
    found
}

/// The web addresses a text holds, cut where Yapfast cuts them when it makes
/// them links: at a space or `<>"`, without a sentence's punctuation or a
/// bracket it was written in, and a masked link's address, `[words](address)`,
/// which says whether its words aren't the address.
pub fn links(text: &str) -> Vec<Found> {
    let masked = masked_links(text);
    let mut found: Vec<(usize, Found)> = masked.iter().map(|(range, words, dest)| (range.start, Found { url: (*dest).to_owned(), masked: !shows(words, dest) })).collect();
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    while let Some(offset) = lower[from..].find("http") {
        let start = from + offset;
        let scheme = ["https://", "http://"].into_iter().find(|scheme| lower[start..].starts_with(scheme));
        let in_word = text[..start].chars().next_back().is_some_and(char::is_alphanumeric);
        let Some(scheme) = scheme.filter(|_| !in_word) else {
            from = start + 4;
            continue;
        };
        if let Some((range, _, _)) = masked.iter().find(|(range, _, _)| range.contains(&start)) {
            from = range.end;
            continue;
        }
        let length = text[start..].find(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"')).unwrap_or(text.len() - start);
        let mut end = start + length;
        while let Some(last) = text[start..end].chars().next_back() {
            let slice = &text[start..end];
            if matches!(last, '.' | ',' | ':' | ';' | '!' | '?' | '\'' | '*' | '~' | '|')
                || (last == ')' && slice.matches('(').count() < slice.matches(')').count())
                || (last == ']' && slice.matches('[').count() < slice.matches(']').count())
            {
                end -= last.len_utf8();
            } else {
                break;
            }
        }
        if end > start + scheme.len() {
            found.push((start, Found { url: text[start..end].to_owned(), masked: false }));
        }
        from = end.max(start + scheme.len());
    }
    found.sort_by_key(|(at, _)| *at);
    let mut out: Vec<Found> = Vec::new();
    for (_, link) in found {
        if !out.iter().any(|known| known.url == link.url) {
            out.push(link);
        }
    }
    out
}

/// Whether a link's words are its address, with or without the scheme or a
/// trailing slash: then it isn't masked.
fn shows(words: &str, url: &str) -> bool {
    let bare = |link: &str| {
        let link = link.trim().trim_end_matches('/').to_ascii_lowercase();
        link.strip_prefix("https://").or_else(|| link.strip_prefix("http://")).map(str::to_owned).unwrap_or(link)
    };
    bare(words) == bare(url)
}

/// Addresses written without `http(s)://` that neither Discord nor Yapfast
/// makes a link, such as `example.com/page` or `www.example.org`: words a mark
/// can highlight. Not inside a web address, not an e-mail address.
pub fn plain_addresses(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '(' | ')' | '[' | ']' | '`' | '*' | '|' | '~')) {
        let word = word.trim_end_matches(['.', ',', ':', ';', '!', '?', '\'']).trim_start_matches('\'');
        if word.len() < 4 || word.len() > 200 || word.contains("://") || word.contains('@') || word.starts_with('.') {
            continue;
        }
        let host = word.split(['/', '?', '#']).next().unwrap_or(word);
        let host = host.split(':').next().unwrap_or(host);
        let labels: Vec<&str> = host.split('.').collect();
        if labels.len() < 2 || labels.iter().any(|label| label.is_empty() || label.len() > 63 || !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
            continue;
        }
        let tld = labels[labels.len() - 1];
        if tld.len() < 2 || !tld.chars().all(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        // "file.txt", "v1.2": a few common words aren't sites.
        if ["txt", "png", "jpg", "jpeg", "gif", "mp4", "mp3", "exe", "zip", "rs", "js", "ts", "py", "md", "json", "toml", "lock", "webp", "pdf"].contains(&tld.to_ascii_lowercase().as_str())
            && !host.to_ascii_lowercase().starts_with("www.")
        {
            continue;
        }
        if !found.iter().any(|known| known == word) {
            found.push(word.to_owned());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcards_domains_text_and_expressions() {
        let glob_ = Pattern::new("glob", "*.Example.com", "", "#EB7396", false).unwrap();
        assert!(glob_.matches("https://docs.example.com/a", false));
        assert!(!glob_.matches("https://example.org", false));
        let domain = Pattern::new("domain", "example.com", "Ex", "#123", false).unwrap();
        assert!(domain.matches("https://example.com", false) && domain.matches("http://a.b.EXAMPLE.com:8/x", false));
        assert!(!domain.matches("https://notexample.com", false));
        let contains = Pattern::new("contains", "utm_", "", "x", false).unwrap();
        assert_eq!(contains.colour, "#eb7396", "no colour: the original's");
        assert_eq!(domain.colour, "#112233");
        assert!(contains.matches("https://a.b/?UTM_source=1", false));
        assert!(!Pattern::new("contains", "UTM_", "", "x", true).unwrap().matches("https://a.b/?utm_source=1", true));
        let regex = Pattern::new("regex", r"youtu\.?be", "Videos", "#22c55e", false).unwrap();
        assert!(regex.matches("https://YOUTUBE.com/watch", false));
        assert!(Pattern::new("regex", "(", "", "", false).is_err());
        assert!(Pattern::new("glob", "  ", "", "", false).is_err());
        assert_eq!(domain.name(), "Ex");
        assert_eq!(glob_.name(), "*.example.com");
        assert_eq!(glob_.shown(), "example.com");
        assert_eq!(Pattern::new("glob", "*youtu*", "", "#eb7396", false).unwrap().shown(), "youtu");
        assert_eq!(domain.shown(), "Ex");
    }

    #[test]
    fn globs() {
        assert!(glob("a*c", "abbbc") && glob("a?c", "abc") && glob("*", "") && !glob("a?c", "ac") && glob("*b*", "abc"));
        assert!(!glob("abc", "abcd"));
    }

    #[test]
    fn finds_links_and_masked_ones() {
        let body = "go https://a.example/x. or [docs](https://b.example/y) or [https://c.example](https://c.example/) and <https://d.example>";
        let found = links(body);
        assert_eq!(found.iter().map(|f| f.url.as_str()).collect::<Vec<_>>(), vec!["https://a.example/x", "https://b.example/y", "https://c.example/", "https://d.example"]);
        assert_eq!(found.iter().map(|f| f.masked).collect::<Vec<_>>(), vec![false, true, false, false]);
        assert_eq!(host("https://user@Example.com:8/a"), "example.com");
    }

    #[test]
    fn plain_addresses_are_words() {
        assert_eq!(plain_addresses("see example.com/page, www.test.org and https://x.example/y or me@mail.com, file.txt v1.2"), vec!["example.com/page", "www.test.org"]);
    }
}
