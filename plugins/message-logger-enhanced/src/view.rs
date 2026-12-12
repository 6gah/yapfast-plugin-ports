//! The log window, as MessageLoggerEnhanced's `LogsModal`: the Deleted, Edited
//! and Ghost Pinged tabs, Filter Messages, the messages with where each was
//! from, Load more, and Sort and the two Clear buttons under them.
//!
//! One tab is drawn at a time (the plugin hears which is chosen), so the whole
//! window's 256 rows and cells go to its messages.

use kit::ui;
use yapfast_pdk::json::{Value, json};

use crate::model::{Rec, Status, bare_id, plain_words};
use crate::query::{self, Names};
use crate::time;

pub const TABS: [&str; 3] = ["Deleted", "Edited", "Ghost Pinged"];

/// What the window shows besides the log.
pub struct View<'a> {
    pub tab: Status,
    pub filter: &'a str,
    pub newest: bool,
    /// How many matching messages are passed over, and drawn from there.
    pub offset: usize,
    pub page: usize,
    /// The message whose actions are open.
    pub selected: Option<&'a str>,
    pub where_from: bool,
    pub offset_minutes: i64,
    pub names: &'a dyn Names,
    /// Where a message was, as "From #general in The Hangout".
    pub place: &'a dyn Fn(&Rec) -> String,
    /// Whether a person's avatar is known (the log's own is used first).
    pub avatar: &'a dyn Fn(&str) -> String,
}

/// What was drawn, for the inputs that come back by position.
#[derive(Debug, Default)]
pub struct Drawn {
    pub tree: Value,
    /// The ids of the messages drawn, in order: `row.<n>` is `ids[n]`.
    pub ids: Vec<String>,
    /// How many messages the filter matches in this tab, and in all tabs.
    pub matching: usize,
    pub visible_all_tabs: usize,
}

/// Rows and cells a tree's part counts for, as Yapfast caps them.
pub fn nodes(value: &Value) -> usize {
    match value {
        Value::Object(map) => {
            let own = usize::from(map.contains_key("kind") || map.contains_key("cells"));
            own + map.values().map(nodes).sum::<usize>()
        }
        Value::Array(items) => items.iter().map(nodes).sum(),
        _ => 0,
    }
}

/// What the window's own rows (tabs, filter, pager, footer) leave for messages.
const BUDGET: usize = 232;

/// The records of `tab` that pass the filter, in the order shown.
pub fn matching<'a>(log: &'a [Rec], tab: Status, filter: &str, newest: bool, names: &dyn Names) -> Vec<&'a Rec> {
    let mut found: Vec<&Rec> = log.iter().filter(|rec| rec.status == tab && (filter.trim().is_empty() || query::passes(filter, rec, names))).collect();
    found.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
    if newest {
        found.reverse();
    }
    found
}

fn entry(rec: &Rec, index: usize, view: &View<'_>, selected: bool, kept_files: bool) -> Vec<Value> {
    let mut rows = Vec::new();
    let avatar = if rec.avatar.is_empty() { (view.avatar)(&rec.author) } else { rec.avatar.clone() };
    let when = time::local_text(rec.at, view.offset_minutes);
    rows.push(ui::row([ui::list_choice(&format!("row.{index}"), &avatar, &rec.name, &when, true, selected)]));
    if view.tab == Status::Edited {
        for edit in &rec.edits {
            rows.push(ui::row([ui::muted(&format!("{} ({})", if edit.body.is_empty() { "(no text)".to_owned() } else { plain_words(&edit.body) }, time::local_text(edit.at, view.offset_minutes)))]));
        }
    }
    rows.push(ui::row([if rec.body.is_empty() { ui::muted("(no text)") } else { ui::text(&plain_words(&rec.body)) }]));
    if view.tab != Status::Edited && !rec.edits.is_empty() {
        rows.push(ui::row([ui::muted(&format!("Edited {} time{} before it went", rec.edits.len(), if rec.edits.len() == 1 { "" } else { "s" }))]));
    }
    if view.where_from {
        let place = (view.place)(rec);
        if !place.is_empty() {
            rows.push(ui::row([if rec.status == Status::Edited { ui::muted(&place) } else { ui::toned(ui::text(&place), "danger") }]));
        }
    }
    if !rec.files.is_empty() {
        if selected && kept_files {
            for (n, file) in rec.files.iter().enumerate() {
                let sub = if file.kept.is_some() { "Saved" } else { "Not saved" };
                let save: Vec<Value> = if file.kept.is_some() { vec![ui::ghost(&format!("save.{index}.{n}"), "Save")] } else { Vec::new() };
                rows.push(ui::row([ui::list_row("", &file.name, sub, false, save)]));
            }
        } else {
            let names: Vec<&str> = rec.files.iter().map(|file| file.name.as_str()).collect();
            rows.push(ui::row([ui::icon_muted("file", &names.join(", "))]));
        }
    }
    if selected {
        rows.push(ui::row([
            ui::small(ui::secondary(&format!("act.jump.{index}"), "Jump to message")),
            ui::small(ui::secondary(&format!("act.profile.{index}"), "Open user profile")),
            ui::dropdown(&format!("act.copy.{index}"), "", &["Copy", "Content", "User ID", "Message ID", "Channel ID", "Server ID"], "Copy"),
            ui::small(ui::danger(&format!("act.delete.{index}"), "Delete log")),
        ]));
    }
    rows
}

/// The window.
pub fn draw(log: &[Rec], view: &View<'_>) -> Drawn {
    let found = matching(log, view.tab, view.filter, view.newest, view.names);
    let visible_all_tabs = log.iter().filter(|rec| view.filter.trim().is_empty() || query::passes(view.filter, rec, view.names)).count();
    let tab_words = view.tab.tab();
    let mut rows = vec![
        ui::row([ui::segmented("tab", &TABS, tab_words)]),
        ui::row([ui::input("filter", "Filter Messages", view.filter)]),
    ];
    let mut ids = Vec::new();
    let mut budget = BUDGET;
    if log.is_empty() {
        rows.push(ui::row([ui::empty_state("inbox", "Empty eh", "Deleted and edited messages show up here as they happen.")]));
        if view.filter.trim().is_empty() {
            rows.push(ui::row([ui::secondary("import", "Import logs")]));
        }
    } else if found.is_empty() {
        let others: Vec<&str> = TABS.iter().copied().filter(|tab| *tab != tab_words).collect();
        rows.push(ui::row([ui::empty_state("search", &format!("No results in {tab_words}."), &format!("Maybe try {} or {}", others[0], others[1]))]));
    }
    let start = view.offset.min(found.len());
    let mut drawn = 0;
    for rec in found.iter().skip(start).take(view.page.max(1)) {
        let index = ids.len();
        let selected = view.selected == Some(rec.id.as_str());
        let part = entry(rec, index, view, selected, true);
        let cost: usize = part.iter().map(nodes).sum();
        if cost > budget {
            break;
        }
        budget -= cost;
        rows.extend(part);
        ids.push(rec.id.clone());
        drawn += 1;
    }
    let end = start + drawn;
    if start > 0 || end < found.len() {
        let mut pager = vec![ui::muted(&format!("Showing {}\u{2013}{} of {}", start + 1, end, found.len()))];
        if start > 0 {
            pager.push(ui::at_end(ui::small(ui::secondary("previous", "Previous"))));
        }
        if end < found.len() {
            pager.push(ui::at_end(ui::small(ui::secondary("more", "Load more"))));
        }
        rows.push(ui::row(pager));
    }
    // Enhanced's footer: Sort, Clear visible logs, Clear all logs.
    rows.push(ui::row([
        ui::small(ui::secondary("sort", if view.newest { "Sort Oldest First" } else { "Sort Newest First" })),
        ui::at_end(ui::enabled(ui::small(ui::danger("clear.visible", "Clear visible logs")), !ids.is_empty())),
        ui::at_end(ui::small(ui::danger("clear.all", "Clear all logs"))),
    ]));
    Drawn { tree: ui::tree(rows), ids, matching: found.len(), visible_all_tabs }
}

/// A message's edit history, as Vencord's Message edit history window: a tab
/// for each version, oldest first, the message as it is now last.
pub fn history(rec_versions: &[String], now: Option<&str>) -> Value {
    let mut versions: Vec<String> = rec_versions.to_vec();
    if let Some(now) = now {
        versions.push(now.to_owned());
    }
    let last = versions.len();
    let first = last.saturating_sub(8);
    let panes: Vec<Value> = versions
        .iter()
        .enumerate()
        .skip(first)
        .map(|(index, body)| {
            let label = if index + 1 == last && now.is_some() { "Current".to_owned() } else { format!("Version {}", index + 1) };
            json!({ "label": label, "rows": [ui::row([ui::text(&plain_words(body))])] })
        })
        .collect();
    let mut rows = vec![ui::row([ui::title("Message edit history")])];
    if panes.len() < 2 {
        rows.push(ui::row([ui::muted("No earlier versions of this message were logged.")]));
        rows.extend(versions.iter().map(|body| ui::row([ui::text(&plain_words(body))])));
    } else {
        rows.push(ui::row([json!({ "kind": "tabs", "id": "versions", "tabs": panes })]));
    }
    ui::tree(rows)
}

/// The Clear logs alert, before anything is cleared.
pub fn confirm(body: &str) -> Value {
    ui::tree([
        ui::row([ui::title("Clear logs")]),
        ui::row([ui::text(body)]),
        ui::dialog_buttons(Some(("clear.cancel", "Cancel")), ("clear.confirm", "Clear"), "danger"),
    ])
}

/// A record's message id as Discord writes it, for the copy actions.
pub fn message_id(rec: &Rec) -> &str {
    bare_id(&rec.id)
}
