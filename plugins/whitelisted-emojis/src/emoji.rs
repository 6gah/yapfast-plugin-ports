//! Finding the emoji a message says: custom ones as Discord writes them,
//! `<:name:id>` and `<a:name:id>`, and Unicode ones as typed, with their skin
//! tones, joiners, keycaps, flags and variation selectors kept together.

/// One emoji a message says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Custom { id: String, name: String },
    Unicode(String),
}

const VS16: char = '\u{FE0F}';
const ZWJ: char = '\u{200D}';
const KEYCAP: char = '\u{20E3}';

fn regional(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&c)
}

fn modifier(c: char) -> bool {
    ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)
}

fn tag(c: char) -> bool {
    ('\u{E0020}'..='\u{E007F}').contains(&c)
}

/// Pictures Discord draws whether or not a variation selector follows.
fn pictographic(c: char) -> bool {
    let n = c as u32;
    matches!(n,
        0x231A..=0x231B | 0x2328 | 0x23CF | 0x23E9..=0x23F3 | 0x23F8..=0x23FA
        | 0x2600..=0x2604 | 0x260E | 0x2611 | 0x2614..=0x2615 | 0x2618 | 0x261D | 0x2620
        | 0x2622..=0x2623 | 0x2626 | 0x262A | 0x262E..=0x262F | 0x2638..=0x263A | 0x2640 | 0x2642
        | 0x2648..=0x2653 | 0x265F..=0x2660 | 0x2663 | 0x2665..=0x2666 | 0x2668 | 0x267B
        | 0x267E..=0x267F | 0x2692..=0x2697 | 0x2699 | 0x269B..=0x269C | 0x26A0..=0x26A1 | 0x26A7
        | 0x26AA..=0x26AB | 0x26B0..=0x26B1 | 0x26BD..=0x26BE | 0x26C4..=0x26C5 | 0x26C8
        | 0x26CE..=0x26CF | 0x26D1 | 0x26D3..=0x26D4 | 0x26E9..=0x26EA | 0x26F0..=0x26F5
        | 0x26F7..=0x26FA | 0x26FD | 0x2702 | 0x2705 | 0x2708..=0x270D | 0x270F | 0x2712 | 0x2714
        | 0x2716 | 0x271D | 0x2721 | 0x2728 | 0x2733..=0x2734 | 0x2744 | 0x2747 | 0x274C | 0x274E
        | 0x2753..=0x2755 | 0x2757 | 0x2763..=0x2764 | 0x2795..=0x2797 | 0x27A1 | 0x27B0 | 0x27BF
        | 0x2B1B..=0x2B1C | 0x2B50 | 0x2B55
        | 0x1F004 | 0x1F0CF | 0x1F170..=0x1F171 | 0x1F17E..=0x1F17F | 0x1F18E | 0x1F191..=0x1F19A
        | 0x1F201..=0x1F202 | 0x1F21A | 0x1F22F | 0x1F232..=0x1F23A | 0x1F250..=0x1F251
        | 0x1F300..=0x1F3FA | 0x1F400..=0x1F64F | 0x1F680..=0x1F6FF | 0x1F7E0..=0x1F7FF
        | 0x1F900..=0x1F9FF | 0x1FA70..=0x1FAFF)
}

/// Symbols that are text unless a variation selector asks for the picture.
fn text_default(c: char) -> bool {
    let n = c as u32;
    matches!(n,
        0x00A9 | 0x00AE | 0x203C | 0x2049 | 0x2122 | 0x2139 | 0x2194..=0x2199 | 0x21A9..=0x21AA
        | 0x24C2 | 0x25AA..=0x25AB | 0x25B6 | 0x25C0 | 0x25FB..=0x25FE | 0x2934..=0x2935
        | 0x2B05..=0x2B07 | 0x3030 | 0x303D | 0x3297 | 0x3299)
}

/// The length in bytes of a custom emoji at the start of `text`, with its id
/// and name.
fn custom_at(text: &str) -> Option<(usize, String, String)> {
    let rest = text.strip_prefix('<')?;
    let rest = rest.strip_prefix("a:").or_else(|| rest.strip_prefix(':'))?;
    let name_end = rest.find(':')?;
    let name = &rest[..name_end];
    if name.is_empty() || name.len() > 64 || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'~') {
        return None;
    }
    let after = &rest[name_end + 1..];
    let id_end = after.find('>')?;
    let id = &after[..id_end];
    if id.is_empty() || id.len() > 21 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let length = text.len() - after.len() + id_end + 1;
    Some((length, id.to_owned(), name.split('~').next().unwrap_or(name).to_owned()))
}

/// The Unicode emoji starting at `chars[at]`, as how many chars it takes.
fn unicode_at(chars: &[char], at: usize) -> usize {
    let c = chars[at];
    let next = chars.get(at + 1).copied();
    if regional(c) {
        return if next.is_some_and(regional) { 2 } else { 0 };
    }
    if c.is_ascii_digit() || c == '#' || c == '*' {
        return match (next, chars.get(at + 2).copied()) {
            (Some(KEYCAP), _) => 2,
            (Some(VS16), Some(KEYCAP)) => 3,
            _ => 0,
        };
    }
    if !(pictographic(c) || (text_default(c) && next == Some(VS16))) {
        return 0;
    }
    let mut end = at + 1;
    loop {
        match chars.get(end).copied() {
            Some(c) if c == VS16 || modifier(c) || tag(c) => end += 1,
            Some(ZWJ) if chars.get(end + 1).is_some_and(|&c| pictographic(c) || text_default(c)) => end += 2,
            _ => break,
        }
    }
    end - at
}

/// Every emoji `text` says, in order, each as often as it appears.
pub fn scan(text: &str) -> Vec<Found> {
    let mut found = Vec::new();
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let only: Vec<char> = chars.iter().map(|(_, c)| *c).collect();
    let mut index = 0;
    while index < chars.len() {
        let (byte, c) = chars[index];
        if c == '<'
            && let Some((length, id, name)) = custom_at(&text[byte..])
        {
            found.push(Found::Custom { id, name });
            let end = byte + length;
            while index < chars.len() && chars[index].0 < end {
                index += 1;
            }
            continue;
        }
        let taken = unicode_at(&only, index);
        if taken > 0 {
            found.push(Found::Unicode(only[index..index + taken].iter().collect()));
            index += taken;
        } else {
            index += 1;
        }
    }
    found
}

/// A Unicode emoji without its variation selectors and skin tones, which is
/// how two spellings of one emoji compare.
pub fn base(emoji: &str) -> String {
    emoji.chars().filter(|&c| c != VS16 && !modifier(c)).collect()
}

/// The Unicode emoji `text` says, each once, as typed.
pub fn unicode_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for found in scan(text) {
        if let Found::Unicode(emoji) = found
            && !out.contains(&emoji)
        {
            out.push(emoji);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unicode(text: &str) -> Vec<String> {
        scan(text).into_iter().filter_map(|f| if let Found::Unicode(e) = f { Some(e) } else { None }).collect()
    }

    #[test]
    fn custom_emoji() {
        assert_eq!(
            scan("hi <:kekw:123456789012345678> and <a:party_blob:22>!"),
            vec![Found::Custom { id: "123456789012345678".into(), name: "kekw".into() }, Found::Custom { id: "22".into(), name: "party_blob".into() }]
        );
        assert!(scan("<:bad name:1>").is_empty());
        assert!(scan("<:x:12a>").is_empty());
        assert!(scan("a < b > c").is_empty());
    }

    #[test]
    fn unicode_emoji() {
        assert_eq!(unicode("ok 👍🏽 and ❤️ and ❤"), vec!["👍🏽", "❤️", "❤"]);
        assert_eq!(unicode("👨\u{200D}👩\u{200D}👧 family"), vec!["👨\u{200D}👩\u{200D}👧"]);
        assert_eq!(unicode("flags 🇫🇷🇩🇪"), vec!["🇫🇷", "🇩🇪"]);
        assert_eq!(unicode("1️⃣ #⃣ 2"), vec!["1️⃣", "#⃣"]);
        assert_eq!(unicode("© 2026, ©️ yes, ✓ ★ → ™"), vec!["©️"]);
        assert_eq!(unicode("🏴\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}"), vec!["🏴\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}"]);
        assert_eq!(base("👍🏽"), "👍");
        assert_eq!(base("❤️"), "❤");
        assert_eq!(unicode_in("😂😂🔥"), vec!["😂", "🔥"]);
    }
}
