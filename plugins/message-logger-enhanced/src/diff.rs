//! Equicord's Show Edit Diffs: what changed between two versions of a
//! message, by character (a custom emoji or a mention counts as one).

use kit::ui;
use yapfast_pdk::json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Same,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub kind: Kind,
    pub text: String,
}

/// The most characters either side may have before the diff gives up and
/// calls the whole text changed.
const MOST: usize = 700;

/// `text` as the characters the diff compares: a custom emoji `<:a:1>`,
/// `<a:a:1>` or a mention `<@1>`, `<@!1>`, `<@&1>`, `<#1>` is one.
fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let special = rest.starts_with("<:") || rest.starts_with("<a:") || rest.starts_with("<@") || rest.starts_with("<#");
        if special && let Some(end) = rest.find('>') {
            out.push(&rest[..=end]);
            at += end + 1;
            continue;
        }
        let len = rest.chars().next().map_or(1, char::len_utf8);
        out.push(&rest[..len]);
        at += len;
    }
    out
}

fn push(parts: &mut Vec<Part>, kind: Kind, text: &str) {
    if text.is_empty() {
        return;
    }
    match parts.last_mut() {
        Some(last) if last.kind == kind => last.text.push_str(text),
        _ => parts.push(Part { kind, text: text.to_owned() }),
    }
}

/// The parts from `old` to `new`, runs of one kind joined.
pub fn diff(old: &str, new: &str) -> Vec<Part> {
    let (old, new) = (tokens(old), tokens(new));
    let mut parts = Vec::new();
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let suffix = old[prefix..].iter().rev().zip(new[prefix..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (old_mid, new_mid) = (&old[prefix..old.len() - suffix], &new[prefix..new.len() - suffix]);
    push(&mut parts, Kind::Same, &old[..prefix].concat());
    if old_mid.len() > MOST || new_mid.len() > MOST {
        push(&mut parts, Kind::Removed, &old_mid.concat());
        push(&mut parts, Kind::Added, &new_mid.concat());
    } else {
        let (n, m) = (old_mid.len(), new_mid.len());
        let mut table = vec![0u16; (n + 1) * (m + 1)];
        let at = |i: usize, j: usize| i * (m + 1) + j;
        for i in 1..=n {
            for j in 1..=m {
                table[at(i, j)] = if old_mid[i - 1] == new_mid[j - 1] { table[at(i - 1, j - 1)] + 1 } else { table[at(i - 1, j)].max(table[at(i, j - 1)]) };
            }
        }
        let (mut i, mut j) = (n, m);
        let mut back: Vec<(Kind, &str)> = Vec::new();
        while i > 0 || j > 0 {
            if i > 0 && j > 0 && old_mid[i - 1] == new_mid[j - 1] {
                back.push((Kind::Same, old_mid[i - 1]));
                i -= 1;
                j -= 1;
            } else if j > 0 && (i == 0 || table[at(i, j - 1)] > table[at(i - 1, j)]) {
                back.push((Kind::Added, new_mid[j - 1]));
                j -= 1;
            } else {
                back.push((Kind::Removed, old_mid[i - 1]));
                i -= 1;
            }
        }
        for (kind, token) in back.into_iter().rev() {
            push(&mut parts, kind, token);
        }
    }
    push(&mut parts, Kind::Same, &old[old.len() - suffix..].concat());
    parts
}

/// Which side of a diff a line shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Both: what went struck in red, what came in green.
    Both,
    /// The earlier text, with what went marked.
    Original,
    /// The later text, with what came marked.
    Updated,
}

/// The most cells one line of a diff takes (a decoration holds 64).
const CELLS: usize = 40;

/// One row of cells for `parts` as `view` shows them: unchanged words in the
/// normal ink, removals struck in the danger tone, additions in the success
/// tone. Too many runs draw as plain text.
pub fn row(parts: &[Part], view: View) -> Value {
    let shown: Vec<&Part> = parts.iter().filter(|part| !(view == View::Original && part.kind == Kind::Added) && !(view == View::Updated && part.kind == Kind::Removed)).collect();
    if shown.len() > CELLS {
        let plain: String = shown.iter().map(|part| part.text.as_str()).collect();
        return ui::row([ui::text(&plain)]);
    }
    ui::row(shown.iter().map(|part| match part.kind {
        Kind::Same => ui::text(&part.text),
        Kind::Added => ui::toned(ui::text(&part.text), "success"),
        Kind::Removed => ui::toned(ui::text(&format!("~~{}~~", part.text.trim_end())), "danger"),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(parts: &[Part]) -> Vec<(Kind, &str)> {
        parts.iter().map(|part| (part.kind, part.text.as_str())).collect()
    }

    #[test]
    fn an_appended_word_and_a_cut_one() {
        assert_eq!(kinds(&diff("watch", "watch this")), [(Kind::Same, "watch"), (Kind::Added, " this")]);
        assert_eq!(kinds(&diff("prefix watch", "watch")), [(Kind::Removed, "prefix "), (Kind::Same, "watch")]);
        assert_eq!(kinds(&diff("same", "same")), [(Kind::Same, "same")]);
        assert!(diff("", "").is_empty());
    }

    #[test]
    fn a_change_in_the_middle() {
        let parts = diff("the cat sat", "the dog sat");
        let joined_old: String = parts.iter().filter(|p| p.kind != Kind::Added).map(|p| p.text.as_str()).collect();
        let joined_new: String = parts.iter().filter(|p| p.kind != Kind::Removed).map(|p| p.text.as_str()).collect();
        assert_eq!((joined_old.as_str(), joined_new.as_str()), ("the cat sat", "the dog sat"));
        assert!(parts.iter().any(|p| p.kind == Kind::Added) && parts.iter().any(|p| p.kind == Kind::Removed));
    }

    #[test]
    fn emoji_and_mentions_stay_whole() {
        let parts = diff("hi <@123> <:wave:456>", "hi <@124> <:wave:456>");
        assert!(parts.iter().any(|p| p.kind == Kind::Removed && p.text == "<@123>"), "{parts:?}");
        assert!(parts.iter().any(|p| p.kind == Kind::Added && p.text == "<@124>"), "{parts:?}");
    }

    #[test]
    fn huge_texts_are_one_change() {
        let (a, b) = ("x".repeat(800) + "a", "y".repeat(800) + "a");
        let parts = diff(&a, &b);
        assert_eq!(parts.iter().filter(|p| p.kind != Kind::Same).count(), 2);
    }

    #[test]
    fn rows_colour_by_tone_and_strike_the_removed() {
        let parts = diff("the cat sat", "the dog sat");
        let both = row(&parts, View::Both).to_string();
        assert!(both.contains("\"tone\":\"danger\"") && both.contains("\"tone\":\"success\"") && both.contains("~~"), "{both}");
        let original = row(&parts, View::Original).to_string();
        assert!(!original.contains("success"), "{original}");
        let updated = row(&parts, View::Updated).to_string();
        assert!(!updated.contains("danger") && !updated.contains("~~"), "{updated}");
    }
}
