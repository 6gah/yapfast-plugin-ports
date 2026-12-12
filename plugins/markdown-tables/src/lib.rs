//! Markdown Tables: GitHub-style tables, drawn as tables.
//!
//! Re-implemented from the behaviour of Equicord's MarkdownTables (GPL-3.0,
//! parser.ts and index.tsx): the parser follows its rules line by line (fences
//! and indented code are skipped, separator cells are `:?---:?`, rows may wrap
//! onto prose lines, header-less rows with outer pipes count as a table).
//!
//! A decoration can't change how a message's text is laid out, but it can show
//! words as other words (`replace`), which does the rest: the table's own text
//! is taken away and a table widget goes under the message, or the table's
//! text is shown as aligned columns in a code block, where it stood. Raw shows
//! the text again, in a markdown code block, as the original's Raw toggle does.

use std::collections::HashSet;

use kit::{Decoration, Host, TextSwap, ui};
use serde::Deserialize;
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Tables {
    host: Host,
    /// Messages switched to Raw with the Table / Raw control.
    raw: HashSet<String>,
}

/// A row on screen. The kit's request leaves out `body_raw`, Discord's own
/// text, which is what a `replace` has to find its words in.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Row {
    message: String,
    body: String,
    body_raw: String,
    own: bool,
}

/// A message's id without the `e:` a click's subject may carry.
fn bare(id: &str) -> &str {
    id.strip_prefix("e:").unwrap_or(id)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

/// One table: its header (empty for a header-less one), alignments, rows, and
/// the lines of the text it came from.
#[derive(Debug, PartialEq)]
pub struct Table {
    pub header: Vec<String>,
    pub aligns: Vec<Align>,
    pub rows: Vec<Vec<String>>,
    pub first: usize,
    pub last: usize,
}

fn escaped_at(chars: &[char], index: usize) -> bool {
    chars[..index].iter().rev().take_while(|c| **c == '\\').count() % 2 == 1
}

fn has_unescaped_pipe(line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    (0..chars.len()).any(|i| chars[i] == '|' && !escaped_at(&chars, i))
}

fn has_pipe(line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    has_unescaped_pipe(line) || (0..chars.len()).filter(|i| chars[*i] == '|' && escaped_at(&chars, *i)).count() >= 2
}

fn fence_open(line: &str) -> Option<(char, usize)> {
    let rest = line.trim_start_matches(' ');
    if line.len() - rest.len() > 3 {
        return None;
    }
    let c = rest.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = rest.chars().take_while(|x| *x == c).count();
    (n >= 3).then_some((c, n))
}

fn indented_code(line: &str) -> bool {
    line.starts_with("    ") || line.starts_with('\t')
}

fn table_line(line: &str) -> bool {
    !line.trim().is_empty() && !indented_code(line) && fence_open(line).is_none() && has_pipe(line)
}

fn strip_outer(line: &str) -> Vec<char> {
    let chars: Vec<char> = line.trim().chars().collect();
    let start = usize::from(chars.first() == Some(&'|'));
    let mut end = chars.len();
    if end > start && chars[end - 1] == '|' && !escaped_at(&chars, end - 1) {
        end -= 1;
    }
    chars[start..end].to_vec()
}

fn outer_pipes(line: &str) -> bool {
    let t = line.trim();
    (t.starts_with('|') || t.starts_with("\\|")) && (t.ends_with('|') || t.ends_with("\\|"))
}

/// A line's cells, split on pipes that are not escaped.
pub fn cells(line: &str) -> Vec<String> {
    let source = if has_unescaped_pipe(line) { line.to_owned() } else { line.replace("\\|", "|") };
    let row = strip_outer(&source);
    let mut out = Vec::new();
    let mut current = String::new();
    let mut i = 0;
    while i < row.len() {
        let c = row[i];
        if c == '\\' && row.get(i + 1) == Some(&'|') && !escaped_at(&row, i) {
            current.push('|');
            i += 2;
            continue;
        }
        if c == '|' && !escaped_at(&row, i) {
            out.push(std::mem::take(&mut current).trim().to_owned());
        } else {
            current.push(c);
        }
        i += 1;
    }
    out.push(current.trim().to_owned());
    out
}

fn alignment(cell: &str) -> Option<Align> {
    let c = cell.trim();
    let inner = c.strip_prefix(':').unwrap_or(c);
    let inner = inner.strip_suffix(':').unwrap_or(inner);
    if inner.len() < 3 || !inner.chars().all(|x| x == '-') {
        return None;
    }
    Some(match (c.starts_with(':'), c.ends_with(':')) {
        (true, true) => Align::Center,
        (true, false) => Align::Left,
        (false, true) => Align::Right,
        _ => Align::None,
    })
}

fn separator(line: &str) -> Option<Vec<Align>> {
    if !table_line(line) {
        return None;
    }
    let found = cells(line);
    if found.len() < 2 {
        return None;
    }
    found.iter().map(|c| alignment(c)).collect()
}

fn fit(mut cells: Vec<String>, width: usize) -> Vec<String> {
    cells.resize(width, String::new());
    cells
}

fn next_content(lines: &[&str], from: usize, fenced: &[bool]) -> Option<usize> {
    for (i, line) in lines.iter().enumerate().skip(from) {
        if fenced[i] {
            return None;
        }
        if !line.trim().is_empty() {
            return Some(i);
        }
    }
    None
}

fn can_continue(lines: &[&str], at: Option<usize>, fenced: &[bool]) -> bool {
    let Some(i) = at else { return false };
    if fenced[i] || !table_line(lines[i]) || separator(lines[i]).is_some() {
        return false;
    }
    i + 1 >= lines.len() || fenced[i + 1] || separator(lines[i + 1]).is_none()
}

fn fence_mask(lines: &[&str]) -> Vec<bool> {
    let mut mask = vec![false; lines.len()];
    let mut open: Option<(char, usize)> = None;
    for (i, line) in lines.iter().enumerate() {
        match open {
            None => {
                if let Some(fence) = fence_open(line) {
                    open = Some(fence);
                    mask[i] = true;
                }
            }
            Some((c, n)) => {
                mask[i] = true;
                let t = line.trim_start();
                let run = t.chars().take_while(|x| *x == c).count();
                if run >= n && t[run * c.len_utf8()..].trim().is_empty() {
                    open = None;
                }
            }
        }
    }
    mask
}

fn table_at(lines: &[&str], at: usize, fenced: &[bool]) -> Option<(Table, usize)> {
    if at + 1 >= lines.len() || fenced[at] || fenced[at + 1] || !table_line(lines[at]) || !table_line(lines[at + 1]) {
        return None;
    }
    let header = cells(lines[at]);
    if header.len() < 2 {
        return None;
    }
    let aligns = separator(lines[at + 1])?;
    let width = aligns.len();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cursor = at + 2;
    while cursor < lines.len() && !fenced[cursor] {
        let line = lines[cursor];
        if table_line(line) {
            rows.push(fit(cells(line), width));
            cursor += 1;
            continue;
        }
        if !rows.is_empty() {
            let next = next_content(lines, cursor + 1, fenced);
            if line.trim().is_empty() {
                if can_continue(lines, next, fenced) {
                    cursor = next.unwrap_or(cursor);
                    continue;
                }
            } else if can_continue(lines, next, fenced) {
                // Prose between table-looking rows is wrapped cell text.
                let last = rows.last_mut().expect("rows is not empty");
                let cell = &mut last[width - 1];
                *cell = format!("{cell}\n{}", line.trim()).trim().to_owned();
                cursor += 1;
                continue;
            }
        }
        break;
    }
    while cursor > at + 2 && lines[cursor - 1].trim().is_empty() {
        cursor -= 1;
    }
    if rows.is_empty() {
        return None;
    }
    Some((Table { header: fit(header, width), aligns, rows, first: at, last: cursor - 1 }, cursor))
}

fn loose_at(lines: &[&str], at: usize, fenced: &[bool]) -> Option<(Table, usize)> {
    if fenced[at] || !table_line(lines[at]) || !outer_pipes(lines[at]) {
        return None;
    }
    let width = cells(lines[at]).len();
    if width < 3 {
        return None;
    }
    let mut rows = Vec::new();
    let mut cursor = at;
    while cursor < lines.len() && !fenced[cursor] && table_line(lines[cursor]) && outer_pipes(lines[cursor]) {
        let row = cells(lines[cursor]);
        if row.len() < 3 {
            break;
        }
        rows.push(fit(row, width));
        cursor += 1;
    }
    (rows.len() >= 2).then(|| (Table { header: Vec::new(), aligns: vec![Align::None; width], rows, first: at, last: cursor - 1 }, cursor))
}

/// The tables in `body`, outside code blocks, in order.
pub fn tables(body: &str) -> Vec<Table> {
    let lines: Vec<&str> = body.split('\n').collect();
    let fenced = fence_mask(&lines);
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < lines.len() {
        if let Some((table, next)) = table_at(&lines, i, &fenced).or_else(|| loose_at(&lines, i, &fenced)) {
            out.push(table);
            i = next;
        } else {
            i += 1;
        }
    }
    out
}

/// The words a `replace` takes away: the table's lines, in pieces of at most
/// 500 characters. `None` when a line is longer than that. The last piece
/// takes the line break after the table too (or the first the one before it),
/// so no empty line is left.
fn pieces(lines: &[&str], table: &Table, whole: bool) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for line in &lines[table.first..=table.last] {
        let n = line.chars().count();
        if n > TextSwap::FROM_CHARS {
            return None;
        }
        match out.last_mut() {
            Some(piece) if piece.chars().count() + 1 + n <= TextSwap::FROM_CHARS => {
                piece.push('\n');
                piece.push_str(line);
            }
            _ => out.push((*line).to_owned()),
        }
    }
    if whole {
        if table.last + 1 < lines.len() {
            let last = out.last_mut()?;
            if last.chars().count() < TextSwap::FROM_CHARS {
                last.push('\n');
            }
        } else if table.first > 0 {
            let first = out.first_mut()?;
            if first.chars().count() < TextSwap::FROM_CHARS {
                first.insert(0, '\n');
            }
        }
    }
    Some(out)
}

fn plain(cell: &str) -> String {
    cell.replace(['*', '_', '`', '~'], "").replace('\n', " ")
}

fn cut(cell: &str, most: usize) -> String {
    if cell.chars().count() > most { format!("{}…", cell.chars().take(most.saturating_sub(1)).collect::<String>()) } else { cell.to_owned() }
}

fn pad(cell: &str, width: usize, align: Align) -> String {
    let gap = width.saturating_sub(cell.chars().count());
    match align {
        Align::Right => format!("{}{cell}", " ".repeat(gap)),
        Align::Center => format!("{}{cell}{}", " ".repeat(gap / 2), " ".repeat(gap - gap / 2)),
        _ => format!("{cell}{}", " ".repeat(gap)),
    }
}

/// The table as aligned columns in a code block, honouring the alignments.
/// Rows are left out (and counted) to stay inside what one swap can show.
fn aligned(table: &Table, rows: usize, most: usize) -> String {
    let all: Vec<&Vec<String>> = if table.header.is_empty() { table.rows.iter().collect() } else { std::iter::once(&table.header).chain(table.rows.iter()).collect() };
    let width = table.aligns.len();
    let shown_rows = (rows + usize::from(!table.header.is_empty())).min(all.len());
    let text = |row: &Vec<String>| row.iter().map(|c| cut(&plain(c), most)).collect::<Vec<_>>();
    let grid: Vec<Vec<String>> = all.iter().take(shown_rows).map(|r| text(r)).collect();
    let widths: Vec<usize> = (0..width).map(|c| grid.iter().map(|r| r[c].chars().count()).max().unwrap_or(0).max(3)).collect();
    let line = |row: &Vec<String>| {
        let cells: Vec<String> = row.iter().enumerate().map(|(c, v)| pad(v, widths[c], if table.header.is_empty() { Align::None } else { table.aligns[c] })).collect();
        format!("| {} |", cells.join(" | "))
    };
    let mut out = Vec::new();
    for (n, row) in grid.iter().enumerate() {
        out.push(line(row));
        if n == 0 && !table.header.is_empty() {
            let rule: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
            out.push(format!("|-{}-|", rule.join("-|-")));
        }
    }
    if shown_rows < all.len() {
        out.push(format!("… {} more rows", all.len() - shown_rows));
    }
    let mut block = format!("```\n{}\n```", out.join("\n"));
    // One swap shows 4,000 characters: drop rows from the end until it fits.
    while block.chars().count() > TextSwap::TO_CHARS && out.len() > 3 {
        out.remove(out.len().saturating_sub(2));
        block = format!("```\n{}\n```", out.join("\n"));
    }
    block
}

impl Tables {
    fn answer(&mut self, row: Row) -> Option<Value> {
        let raw_text = if row.body_raw.is_empty() { row.body.as_str() } else { row.body_raw.as_str() };
        if raw_text.is_empty() || !raw_text.contains('|') || (row.own && !self.host.boolean("mine")) {
            return None;
        }
        let found = tables(raw_text);
        if found.is_empty() {
            return None;
        }
        let lines: Vec<&str> = raw_text.split('\n').collect();
        let most = self.host.integer("most").max(1) as usize;
        let allowed_rows = self.host.integer("rows").max(1) as usize;
        let in_place = self.host.string("style") == "text";
        let hide_source = !in_place && self.host.boolean("hide_source");
        let plain_cells = !self.host.boolean("markdown");
        let max_cell = self.host.integer("max_cell").max(8) as usize;
        let toggle = !self.host.boolean("hide_toggle");
        let raw = toggle && self.raw.contains(bare(&row.message));

        let mut tree_rows = Vec::new();
        let mut swaps: Vec<TextSwap> = Vec::new();
        // A card takes 64 rows and cells in all; a table counts its cells.
        let mut budget = 60usize;
        if toggle {
            tree_rows.push(ui::row([ui::segmented("view", &["Table", "Raw"], if raw { "Raw" } else { "Table" })]));
            budget -= 2;
        }
        for table in found.iter().take(most) {
            // A line over 500 characters can't be found, so that table's text stays.
            let parts = pieces(&lines, table, hide_source && !raw).filter(|parts| swaps.len() + parts.len() <= TextSwap::MAX).unwrap_or_default();
            let source = lines[table.first..=table.last].join("\n");
            let replacement = if raw {
                // The original's Raw: the table's own text, as markdown code.
                (source.chars().count() + 12 <= TextSwap::TO_CHARS).then(|| format!("```markdown\n{source}\n```"))
            } else if in_place {
                Some(aligned(table, allowed_rows, max_cell))
            } else if hide_source {
                Some(String::new())
            } else {
                None
            };
            if let Some(first) = replacement.filter(|_| !parts.is_empty()) {
                for (n, piece) in parts.iter().enumerate() {
                    swaps.push(TextSwap::new(piece.clone(), if n == 0 { first.clone() } else { String::new() }));
                }
            }
            if raw || in_place {
                continue;
            }
            let width = table.aligns.len().min(8);
            let fits = (budget / width).saturating_sub(1).max(1);
            let shown = table.rows.len().min(allowed_rows).min(fits);
            let strip = |cell: &String| if plain_cells { plain(cell) } else { cell.replace('\n', " ") };
            let mut header: Vec<String> = table.header.iter().take(width).map(strip).collect();
            let mut body: Vec<Vec<String>> = table.rows.iter().take(shown).map(|r| r.iter().take(width).map(strip).collect()).collect();
            // The original's header is bold in the text's own ink; the table
            // widget's header is small muted capitals, so with Markdown on it
            // goes in as the first row, in bold.
            if !plain_cells && !header.is_empty() {
                let bold = header.drain(..).map(|name| if name.trim().is_empty() || name.contains('*') { name } else { format!("**{}**", name.trim()) }).collect();
                body.insert(0, bold);
            }
            let refs: Vec<&str> = header.iter().map(String::as_str).collect();
            budget = budget.saturating_sub(width * (shown + 1));
            tree_rows.push(ui::row([ui::table(&refs, body)]));
            if shown < table.rows.len() {
                tree_rows.push(ui::row([ui::muted(&format!("{} more rows not drawn", table.rows.len() - shown))]));
            }
            if budget < 4 {
                break;
            }
        }
        // A toggle with nothing to toggle is left out.
        let has_tree = tree_rows.len() > usize::from(toggle);
        let tree = (has_tree || (toggle && (raw || in_place))).then(|| ui::tree(tree_rows));
        Decoration { tree, replace: swaps, ..Decoration::default() }.into_answer()
    }
}

impl Plugin for Tables {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A decoration has 16 ms: what it reads is read now, in activate's two seconds.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            kit::redecorate();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, value, subject } = input else { return };
        if slot != "message" || id != "view" {
            return;
        }
        let message = bare(&subject).to_owned();
        if value == "Raw" {
            self.raw.insert(message);
        } else {
            self.raw.remove(&message);
        }
        kit::redecorate();
    }
}

yapfast_plugin!(Tables);
kit::export!(@one __kit_decorate, yf_decorate, Tables, Row, |plugin: &mut Tables, row: Row| plugin.answer(row));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_is_read_with_ragged_rows_and_escaped_pipes() {
        let found = tables("intro\n| Name | Qty |\n|:--|--:|\n| a \\| b | 1 |\n| c |\n\nafter not table");
        // `:--` is two dashes: not a separator, as the original's `:?-{3,}:?`.
        assert!(found.is_empty());
        let found = tables("intro\n| Name | Qty |\n|:---|---:|\n| a \\| b | 1 |\n| c |\n\nafter not table");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].header, vec!["Name", "Qty"]);
        assert_eq!(found[0].aligns, vec![Align::Left, Align::Right]);
        assert_eq!(found[0].rows, vec![vec!["a | b".to_owned(), "1".into()], vec!["c".into(), String::new()]]);
        assert_eq!((found[0].first, found[0].last), (1, 4));
    }

    #[test]
    fn code_blocks_and_lookalikes_are_not_tables() {
        assert!(tables("```\n| a | b |\n|---|---|\n| 1 | 2 |\n```").is_empty());
        assert!(tables("    | a | b |\n    |---|---|\n    | 1 | 2 |").is_empty());
        assert!(tables("a | b\nnot a separator").is_empty());
        assert!(tables("| a | b |\n|---|").is_empty());
        assert_eq!(tables("a | b\n---|---\n1 | 2").len(), 1);
    }

    #[test]
    fn rows_without_a_header_need_three_columns_and_two_rows() {
        let found = tables("| a | b | c |\n| 1 | 2 | 3 |");
        assert_eq!(found.len(), 1);
        assert!(found[0].header.is_empty());
        assert!(tables("| a | b |\n| 1 | 2 |").is_empty());
    }

    #[test]
    fn prose_between_rows_wraps_into_the_last_cell() {
        let found = tables("| a | b |\n|---|---|\n| 1 | 2 |\nmore words\n| 3 | 4 |");
        assert_eq!(found[0].rows[0][1], "2\nmore words");
        assert_eq!(found[0].rows.len(), 2);
    }

    #[test]
    fn long_tables_are_taken_away_in_pieces_of_500() {
        let lines: Vec<String> = (0..40).map(|n| format!("| row {n} | {} |", "x".repeat(30))).collect();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let table = Table { header: vec![], aligns: vec![], rows: vec![], first: 0, last: 39 };
        let parts = pieces(&refs, &table, false).unwrap();
        assert!(parts.iter().all(|p| p.chars().count() <= 500));
        assert_eq!(parts.join("\n"), lines.join("\n"));
    }

    #[test]
    fn aligned_text_pads_by_alignment() {
        let t = &tables("| Name | Qty |\n|:---|---:|\n| apples | 3 |")[0];
        assert_eq!(aligned(t, 10, 40), "```\n| Name   | Qty |\n|--------|-----|\n| apples |   3 |\n```");
    }
}
