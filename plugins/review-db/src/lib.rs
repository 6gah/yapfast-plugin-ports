//! ReviewDB: reads people's reviews from ReviewDB.
//!
//! Re-implemented from the behaviour of Vencord's ReviewDB (GPL-3.0); no code
//! of it is used. Reading is ReviewDB's public `GET /users/<id>/reviews`.
//! Writing a review needs ReviewDB's sign-in, which goes through Discord's
//! OAuth with the Discord client; a plugin can't do that, so this one reads.
//! As the original: a profile that opens (`profile_open`) gets a "User
//! Reviews" card with its newest reviewers' avatars, which opens the reviews
//! in a dialog ("<name>'s Reviews (N Reviews)"), 50 to a page with a
//! paginator, as the person's menu's "View reviews" does.

use std::collections::{HashMap, HashSet};

use kit::{Host, people, settings, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const API: &str = "https://manti.vendicated.dev/api/reviewdb";
/// The original's page size.
pub const REVIEWS_PER_PAGE: usize = 50;
/// What a profile's card asks for: its avatars are the newest four.
const CARD_REVIEWS: usize = 4;
/// A comment longer than this is cut, with Read more.
const SHORT: usize = 200;

struct ReviewDb {
    host: Host,
    /// The dialog: whose reviews (Discord id), their name and the page (from 1).
    showing: Option<(String, String, usize)>,
    /// Whether the dialog shows a server's reviews.
    server: bool,
    /// The page the dialog shows, as ReviewDB answered it.
    answer: Option<Value>,
    /// Reviews whose whole comment is shown.
    expanded: HashSet<i64>,
    /// Profiles waiting for their reviews: Discord id, and the person as the
    /// event named them.
    waiting: HashMap<String, String>,
    /// Reviews already read for a profile, and when.
    seen: HashMap<String, (u64, Value)>,
    /// The people the account blocked on Discord.
    blocked_people: Vec<String>,
    /// Reviewers to hide, picked by name (their reviews' authors are offered).
    hidden: people::Picker,
}

impl Default for ReviewDb {
    fn default() -> Self {
        ReviewDb {
            host: Host::default(),
            showing: None,
            server: false,
            answer: None,
            expanded: HashSet::new(),
            waiting: HashMap::new(),
            seen: HashMap::new(),
            blocked_people: Vec::new(),
            hidden: people::Picker::named("hidden")
                .labels(people::Labels {
                    list: "Reviewers to hide".into(),
                    add: "Hide a reviewer".into(),
                    empty_except: "Nobody yet: every reviewer's reviews show.".into(),
                    nobody: "Your friends, the people in the open conversation and the reviewers of the reviews you open show up here.".into(),
                    ..people::Labels::default()
                })
                .fixed(false),
        }
    }
}

/// The settings page's links, as the original's buttons.
pub const LINKS: [(&str, &str); 3] = [
    ("support", "https://github.com/sponsors/mantikafasi"),
    ("website", "https://reviewdb.mantikafasi.dev"),
    ("server", "https://discord.gg/eWPBSbvznt"),
];

/// How long a profile's reviews are kept before the next open asks again.
const FRESH_MS: u64 = 300_000;

/// A reviewer's picture, as the original draws it: their ReviewDB photo when
/// it is on Discord's CDN, otherwise Discord's default avatar for their id.
pub fn avatar_src(sender: &Value) -> String {
    let photo = sender["profilePhoto"].as_str().unwrap_or_default();
    let lower = photo.to_ascii_lowercase();
    if (lower.starts_with("https://cdn.discordapp.com/") || lower.starts_with("https://media.discordapp.net/")) && photo.len() <= 2000 {
        let bare = photo.split(['?', '#']).next().unwrap_or(photo);
        return format!("{bare}?size=32");
    }
    let id: u64 = sender["discordID"].as_str().and_then(|id| id.parse().ok()).unwrap_or(0);
    format!("https://cdn.discordapp.com/embed/avatars/{}.png", (id >> 22) % 6)
}

fn is_system(review: &Value) -> bool {
    review["type"] == 3
}

/// The settings a page is drawn with.
#[derive(Clone, Copy, Default)]
pub struct Look {
    pub show_warning: bool,
    pub hide_timestamps: bool,
}

/// The reviews to show, the system ones first, as the original orders them.
pub fn visible<'a>(answer: &'a Value, look: Look, blocked: &[&str]) -> Vec<&'a Value> {
    let reviews: Vec<&Value> = answer["reviews"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|review| look.show_warning || !(is_system(review) && review["id"] == 0))
        .filter(|review| !blocked.iter().any(|id| review["sender"]["discordID"].as_str() == Some(id)))
        .collect();
    let (system, normal): (Vec<&Value>, Vec<&Value>) = reviews.into_iter().partition(|review| is_system(review));
    system.into_iter().chain(normal).collect()
}

/// One review as the original's message-like block: the reviewer's avatar
/// with their name and the date beside it, the System tag, their badges and
/// the vote score at the header's end; then the comment under the name, in
/// the text's column (the avatar's 36 px and its 12 px gap: three indent
/// steps of 16), cut at 200 characters with Read more.
fn review_rows(review: &Value, look: Look, expanded: bool) -> Vec<Value> {
    let sender = &review["sender"];
    let name = sender["username"].as_str().unwrap_or("someone");
    let when = if look.hide_timestamps || is_system(review) { String::new() } else { review["timestamp"].as_i64().map(date).unwrap_or_default() };
    let mut marks = Vec::new();
    if is_system(review) {
        marks.push(ui::badge("System", "accent"));
    }
    for badge in sender["badges"].as_array().into_iter().flatten().take(4) {
        if let Some(badge) = badge["name"].as_str() {
            marks.push(ui::badge(badge, "muted"));
        }
    }
    if review["id"] != 0
        && let Some(score) = review["score"].as_i64()
    {
        // The original's vote column: the score in bold, green or red, none at 0.
        if score != 0 {
            let tone = if score > 0 { "success" } else { "danger" };
            marks.push(ui::tip(ui::toned(ui::text(&format!("**{score}**")), tone), "Score"));
        }
    }
    let comment = review["comment"].as_str().unwrap_or_default();
    let mut header = ui::list_row(&avatar_src(sender), name, &when, true, marks);
    header["width"] = json!(36);
    let under = |cell: Value| {
        let mut row = ui::row([cell]);
        row["indent"] = json!(3);
        row
    };
    let mut rows = vec![ui::row([header])];
    if comment.chars().count() > SHORT && !expanded {
        let cut: String = comment.chars().take(SHORT).collect();
        rows.push(under(ui::text(&format!("{cut}..."))));
        let id = review["id"].as_i64().unwrap_or_default();
        rows.push(under(ui::link(&format!("more.{id}"), "Read more")));
    } else {
        rows.push(under(ui::text(comment)));
    }
    rows
}

/// `M/D/YYYY` for seconds since the Unix epoch.
pub fn date(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    // As the original's toLocaleDateString writes it in English (US).
    format!("{month}/{day}/{year}")
}

/// The paginator under the reviews, as Discord's: Back, at most five page
/// numbers around this one (this one marked), Next.
fn paginator(page: usize, total: usize) -> Value {
    let pages = total.div_ceil(REVIEWS_PER_PAGE).max(1);
    let first = page.saturating_sub(2).max(1).min(pages.saturating_sub(4).max(1));
    let last = (first + 4).min(pages);
    // Discord's Paginator: centred, every button with a face, this page's in the accent.
    let mut cells = vec![ui::enabled(ui::secondary("newer", "Back"), page > 1)];
    for number in first..=last {
        let kind = if number == page { "primary" } else { "secondary" };
        cells.push(ui::button_kind(&format!("page.{number}"), &number.to_string(), kind));
    }
    cells.push(ui::enabled(ui::secondary("older", "Next"), page < pages));
    let mut row = ui::row(cells);
    row["center"] = json!(true);
    row
}

/// The reviews dialog: "<name>'s Reviews (N Reviews)", the reviews, then the
/// footer: the review box (signed out, so it says so) and the paginator.
pub fn page(answer: &Value, name: &str, page_number: usize, look: Look, blocked: &[&str], expanded: &HashSet<i64>, server: bool) -> Value {
    let total = answer["reviewCount"].as_u64().unwrap_or(0) as usize;
    let title = if total > 0 { format!("{name}'s Reviews ({total} Reviews)") } else { format!("{name}'s Reviews") };
    let mut rows = vec![ui::row([ui::title(&title)])];
    let reviews = visible(answer, look, blocked);
    for (index, review) in reviews.iter().enumerate() {
        let id = review["id"].as_i64().unwrap_or_default();
        if index > 0 {
            // A gap between reviews larger than the one inside one, so a
            // comment reads as its reviewer's and not the next one's.
            rows.push(ui::row([ui::spacer()]));
        }
        rows.extend(review_rows(review, look, expanded.contains(&id)));
        if rows.len() > 220 {
            break;
        }
    }
    if reviews.is_empty() {
        let what = if server { "server" } else { "user" };
        rows.push(ui::row([ui::muted(&format!("***Looks like nobody reviewed this {what} yet. You could be the first!***"))]));
    }
    rows.push(ui::row([ui::enabled(ui::input("review", "You need to authorize to review users!", ""), false)]));
    if total > 0 {
        rows.push(paginator(page_number, total));
    }
    ui::tree(rows)
}

/// The system review the original shows when ReviewDB couldn't be read.
fn failure(message: &str) -> Value {
    json!({ "reviewCount": 0, "hasNextPage": false, "reviews": [{
        "id": 0, "type": 3, "comment": message, "timestamp": 0,
        "sender": { "discordID": "1134864775000629298", "username": "ReviewDB",
            "profilePhoto": "https://cdn.discordapp.com/avatars/1134864775000629298/3f87ad315b32ee464d84f1270c8d1b37.png", "badges": [] }
    }] })
}

/// What ReviewDB's answer says, or the original's words for a failure.
fn read_answer(answer: HostReturn) -> Value {
    match kit::body_text(answer) {
        Ok((200, body)) => yapfast_pdk::json::from_str::<Value>(&body)
            .unwrap_or_else(|_| failure("An Error occured while fetching reviews. Please try again later.")),
        Ok((429, _)) => failure("You are sending requests too fast. Wait a few seconds and try again."),
        _ => failure("An Error occured while fetching reviews. Please try again later."),
    }
}

impl ReviewDb {
    fn look(&self) -> Look {
        Look { show_warning: self.host.boolean("notices"), hide_timestamps: self.host.boolean("hide_timestamps") }
    }

    /// Reviewers hidden: the IDs listed, and with Hide Blocked Users the
    /// people blocked on Discord.
    fn blocked(&self) -> Vec<String> {
        let mut blocked: Vec<String> = self.hidden.people.people.iter().map(|person| person.id.clone()).collect();
        if self.host.boolean("hide_blocked") {
            blocked.extend(self.blocked_people.iter().cloned());
        }
        blocked
    }

    /// The name the dialog's title gives, as the original's (their username).
    fn name_of(&mut self, person: &str) -> String {
        match self.host.ask(method::PEOPLE_GET, json!({ "person": person }), "name") {
            Some(HostReturn::Ok(found)) if found.is_object() => found["username"]
                .as_str()
                .or(found["name"].as_str())
                .unwrap_or("Someone")
                .to_owned(),
            _ => "Someone".to_owned(),
        }
    }

    fn open(&mut self, person: &str) {
        let Some(id) = kit::text::discord_id(person).map(str::to_owned) else {
            ui::toast("ReviewDB only has reviews of Discord accounts");
            return;
        };
        let name = self.name_of(person);
        self.server = false;
        self.expanded.clear();
        self.fetch(id, name, 1);
    }

    /// A server's reviews, from its menu, under its name.
    fn open_server(&mut self, target: &str) {
        let Some(id) = kit::text::discord_id(target).or_else(|| target.rsplit(':').next()).filter(|id| !id.is_empty()).map(str::to_owned) else {
            return;
        };
        let name = match self.host.ask(method::SERVERS_LIST, json!({}), "servers") {
            Some(HostReturn::Ok(Value::Array(servers))) => servers
                .iter()
                .find(|server| server["id"].as_str() == Some(id.as_str()))
                .and_then(|server| server["name"].as_str())
                .unwrap_or("This server")
                .to_owned(),
            _ => "This server".to_owned(),
        };
        self.server = true;
        self.expanded.clear();
        self.fetch(id, name, 1);
    }

    fn fetch(&mut self, id: String, name: String, page: usize) {
        let offset = (page - 1) * REVIEWS_PER_PAGE;
        let url = if offset > 0 {
            format!("{API}/users/{id}/reviews?offset={offset}&limit={REVIEWS_PER_PAGE}")
        } else {
            format!("{API}/users/{id}/reviews?limit={REVIEWS_PER_PAGE}")
        };
        ui::dialog(ui::tree([ui::row([ui::title(&format!("{name}'s Reviews"))]), ui::row([ui::spinner("Loading reviews")])]));
        self.showing = Some((id, name, page));
        self.ask(method::HTTP_FETCH, HttpRequest::get(url), "reviews");
    }

    fn draw_dialog(&self) {
        let (Some((_, name, page_number)), Some(answer)) = (&self.showing, &self.answer) else { return };
        let blocked = self.blocked();
        let blocked: Vec<&str> = blocked.iter().map(String::as_str).collect();
        ui::dialog(page(answer, name, *page_number, self.look(), &blocked, &self.expanded, self.server));
    }

    /// A profile opened: its card, from what was read lately or a request
    /// to ReviewDB (which answers later).
    fn profile(&mut self, person: &str) {
        let Some(id) = kit::text::discord_id(person).map(str::to_owned) else { return };
        if !self.host.boolean("section") {
            ui::clear_slot_for("profile.section", person);
            return;
        }
        let now = kit::now_ms();
        if let Some((at, answer)) = self.seen.get(&id).cloned()
            && now.saturating_sub(at) < FRESH_MS
        {
            self.draw_card(person, &answer);
            return;
        }
        self.waiting.insert(id.clone(), person.to_owned());
        let url = format!("{API}/users/{id}/reviews?limit={CARD_REVIEWS}");
        self.ask(method::HTTP_FETCH, HttpRequest::get(url), &format!("section:{id}"));
    }

    /// The original's profile card: "User Reviews" and the newest reviewers'
    /// avatars, the fourth "+N" when there are more; "No reviews yet" or
    /// "User opted out" otherwise. Pressing it opens the reviews.
    fn draw_card(&self, person: &str, answer: &Value) {
        let total = answer["reviewCount"].as_u64().unwrap_or(0);
        let opted_out = answer["hasOptedOut"] == true;
        let mut avatars = Vec::new();
        if total > 0 {
            let reviews: Vec<&Value> = answer["reviews"].as_array().into_iter().flatten().filter(|review| review["id"] != 0).take(CARD_REVIEWS).collect();
            for (index, review) in reviews.iter().enumerate() {
                if index == 3 && total > 4 {
                    avatars.push(ui::muted(&format!("+{}", total - 3)));
                    break;
                }
                let sender = &review["sender"];
                let mut picture = ui::image(&avatar_src(sender), sender["username"].as_str().unwrap_or("reviewer"));
                picture["width"] = json!(24);
                picture["height"] = json!(24);
                picture["round"] = json!(true);
                avatars.push(picture);
            }
        }
        let under = if total > 0 {
            ""
        } else if opted_out {
            "User opted out"
        } else {
            "No reviews yet"
        };
        let mut card = ui::list_row("", "User Reviews", under, false, avatars);
        if !opted_out {
            card["id"] = json!("open");
        }
        ui::set_slot_for("profile.section", person, ui::tree([ui::row([card])]));
    }

    /// The settings page: the original's settings and buttons, then the
    /// port's own.
    fn draw_page(&self) {
        let mut rows = vec![
            ui::row([ui::settings_form(&["notices", "hide_timestamps", "hide_blocked", "section"])]),
            ui::end_buttons([
                ui::link_button("website", "ReviewDB website"),
                ui::link_button("server", "ReviewDB support server"),
                ui::button_kind("support", "Support ReviewDB development", "success"),
            ]),
            ui::row([ui::muted(
                "Authorize with ReviewDB, Notify about new reviews and Manage Blocked Users need ReviewDB's sign-in, which a Yapfast plugin can't do: reading only.",
            )]),
        ];
        rows.extend(self.hidden.rows("Their reviews are left out, as Hide Blocked Users leaves out the people you blocked."));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// A call whose answer may come now or in a later batch; either way it
    /// reaches [`Self::reply`].
    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        if self.hidden.answered(&tag, &answer) {
            self.draw_page();
            return;
        }
        if tag == "blocked" {
            if let HostReturn::Ok(Value::Array(people)) = answer {
                self.blocked_people =
                    people.iter().filter_map(|person| person["id"].as_str()).filter_map(kit::text::discord_id).map(str::to_owned).collect();
            }
            return;
        }
        if let Some(id) = tag.strip_prefix("section:") {
            let Some(person) = self.waiting.remove(id) else { return };
            if let Ok((200, body)) = kit::body_text(answer)
                && let Ok(answer) = yapfast_pdk::json::from_str::<Value>(&body)
            {
                self.seen.insert(id.to_owned(), (kit::now_ms(), answer.clone()));
                self.draw_card(&person, &answer);
            }
            return;
        }
        if tag == "name" {
            // `people.get` answered after the dialog opened: its title names them.
            if let HostReturn::Ok(found) = &answer
                && let Some(name) = found["username"].as_str().or(found["name"].as_str()).filter(|name| !name.is_empty())
                && let Some((_, shown, _)) = self.showing.as_mut()
                && !self.server
            {
                *shown = name.to_owned();
                self.draw_dialog();
            }
            return;
        }
        if tag != "reviews" {
            return;
        }
        let answer = read_answer(answer);
        if answer["reviews"][0]["sender"]["username"] == "ReviewDB" && answer["reviewCount"] == 0 {
            ui::toast(answer["reviews"][0]["comment"].as_str().unwrap_or_default());
        }
        for review in answer["reviews"].as_array().into_iter().flatten() {
            let sender = &review["sender"];
            if let Some(id) = sender["discordID"].as_str().filter(|id| *id != "1134864775000629298") {
                self.hidden.seen(id, sender["username"].as_str().unwrap_or_default(), &avatar_src(sender));
            }
        }
        self.answer = Some(answer);
        self.draw_dialog();
    }
}

impl Plugin for ReviewDb {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // The typed IDs of "Reviewers to hide" move into the picker's list once.
        settings::migrate(&mut self.host, "blocked", "hidden", |old| {
            let people: Vec<Value> =
                settings::ids_in(old.as_str()?).iter().map(|id| json!({ "id": id, "name": format!("User {id}") })).collect();
            (!people.is_empty()).then(|| json!({ "allow": false, "people": people }))
        });
        self.hidden.load(&self.host);
        // Nothing for everyone: each profile that opens gets its own card.
        ui::clear_slot("profile.section");
        self.ask(method::PEOPLE_BLOCKED, json!({}), "blocked");
        self.draw_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.seen.clear();
            self.draw_dialog();
        }
        for (tag, answer) in answers.replies {
            self.reply(tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Some(opened) = kit::ProfileOpen::of(&event) {
            self.profile(&opened.person);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "reviews" => self.open(&target),
            Input::Menu { action, target } if action == "server_reviews" => self.open_server(&target),
            Input::Widget { slot, id, subject, .. } if slot == "profile.section" && id == "open" => self.open(&subject),
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                let Some((person, name, page)) = self.showing.clone() else { return };
                let pages = self.answer.as_ref().map_or(1, |answer| (answer["reviewCount"].as_u64().unwrap_or(0) as usize).div_ceil(REVIEWS_PER_PAGE).max(1));
                match id.as_str() {
                    "older" if page < pages => self.fetch(person, name, page + 1),
                    "newer" if page > 1 => self.fetch(person, name, page - 1),
                    other => {
                        if let Some(number) = other.strip_prefix("page.").and_then(|number| number.parse::<usize>().ok()) {
                            if number != page && (1..=pages).contains(&number) {
                                self.fetch(person, name, number);
                            }
                        } else if let Some(review) = other.strip_prefix("more.").and_then(|review| review.parse::<i64>().ok()) {
                            self.expanded.insert(review);
                            self.draw_dialog();
                        }
                    }
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.hidden.refresh(&mut self.host);
                    self.draw_page();
                } else if let Some((_, url)) = LINKS.iter().find(|(link, _)| *link == id) {
                    self.host.ask(method::OPEN_URL, json!({ "url": url }), "open");
                } else if self.hidden.input(&mut self.host, &id, &value) {
                    self.seen.clear();
                    self.draw_dialog();
                    self.draw_page();
                } else if self.hidden.take_redraw() {
                    self.draw_page();
                }
            }
            Input::Dismissed { slot } if slot == "dialog" => {
                self.showing = None;
                self.answer = None;
            }
            _ => {}
        }
    }
}

yapfast_plugin!(ReviewDb);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_pages() {
        assert_eq!(date(0), "1/1/1970");
        assert_eq!(date(1_795_016_792), "11/18/2026");
        let answer = json!({ "reviewCount": 120, "hasNextPage": true, "reviews": [
            { "id": 5, "type": 0, "sender": { "discordID": "2", "username": "ada", "badges": [{ "name": "Donor" }] }, "comment": "nice", "timestamp": 0, "score": 3 },
            { "id": 0, "type": 3, "sender": { "discordID": "1", "username": "Warning" }, "comment": "rules", "timestamp": 0 }
        ] });
        let shown = Look { show_warning: true, hide_timestamps: false };
        let text = page(&answer, "bo", 1, shown, &[], &HashSet::new(), false).to_string();
        assert!(text.contains("bo's Reviews (120 Reviews)") && text.contains("Donor") && text.contains("older") && text.contains("page.3"));
        assert!(text.find("rules").unwrap() < text.find("nice").unwrap(), "system reviews first");
        let hidden = Look { show_warning: false, ..shown };
        assert!(!page(&answer, "bo", 1, hidden, &[], &HashSet::new(), false).to_string().contains("rules"));
        assert!(!page(&answer, "bo", 1, shown, &["2"], &HashSet::new(), false).to_string().contains("nice"));
        assert_eq!(avatar_src(&json!({ "discordID": "4194304", "profilePhoto": "https://elsewhere.test/a.png" })), "https://cdn.discordapp.com/embed/avatars/1.png");
    }

    #[test]
    fn long_comments_are_cut() {
        let long = "x".repeat(300);
        let review = json!({ "id": 9, "type": 0, "sender": { "username": "a" }, "comment": long, "timestamp": 0 });
        let cut = json!(review_rows(&review, Look::default(), false)).to_string();
        assert!(cut.contains("more.9") && !cut.contains(&"x".repeat(201)));
        assert!(json!(review_rows(&review, Look::default(), true)).to_string().contains(&"x".repeat(300)));
    }
}
