//! GitHub Repos: the public repositories of the GitHub account linked on
//! someone's profile.
//!
//! Re-implemented from the behaviour of Equicord's GitHubRepos (GPL-3.0); no
//! code of it is used. The profile's connections come from `people.profile`;
//! the repositories from GitHub's public REST API, unsigned, as the original
//! asks it, so GitHub's limit of 60 lookups an hour for unsigned requests
//! applies and is shown.

use std::collections::{BTreeMap, HashMap};

use kit::{Host, ui};
use serde::{Deserialize, Serialize};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::{HttpRequest, HttpResponse};
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const API: &str = "https://api.github.com";
/// The most nodes a profile section or a dialog takes, less room for the
/// head and foot.
const BUDGET: usize = 236;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Repo {
    pub name: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub stargazers_count: u64,
    #[serde(default)]
    pub forks_count: u64,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub fork: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub pushed_at: Option<String>,
}

/// What the person chose to see of each repository.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub sort: String,
    pub count: usize,
    pub hide_forks: bool,
    pub stars: bool,
    pub language: bool,
    pub forks: bool,
    pub description: bool,
    pub updated: bool,
}

/// Repositories in the chosen order, forks left out if asked, at most `count`.
pub fn arrange(mut repos: Vec<Repo>, shown: &Shown) -> Vec<Repo> {
    if shown.hide_forks {
        repos.retain(|repo| !repo.fork);
    }
    match shown.sort.as_str() {
        "name" => repos.sort_by_key(|repo| repo.name.to_lowercase()),
        "pushed" => repos.sort_by(|a, b| b.pushed_at.cmp(&a.pushed_at)),
        "forks" => repos.sort_by(|a, b| b.forks_count.cmp(&a.forks_count).then(b.stargazers_count.cmp(&a.stargazers_count))),
        _ => repos.sort_by(|a, b| b.stargazers_count.cmp(&a.stargazers_count).then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))),
    }
    repos.truncate(shown.count.max(1));
    repos
}

/// One repository as the original's card: its name, its description under
/// it, its language and stars at the end; pressing it opens the repository
/// (`id`).
pub fn repo_row(repo: &Repo, shown: &Shown, id: &str) -> Value {
    let mut marks = Vec::new();
    if shown.language
        && let Some(language) = &repo.language
    {
        marks.push(ui::badge(language, "muted"));
    }
    if shown.stars {
        marks.push(ui::tip(ui::badge(&format!("⭐ {}", repo.stargazers_count), "muted"), "Stars"));
    }
    if shown.forks {
        marks.push(ui::tip(ui::badge(&format!("⑂ {}", repo.forks_count), "muted"), "Forks"));
    }
    if repo.fork {
        marks.push(ui::badge("fork", "muted"));
    }
    if repo.archived {
        marks.push(ui::badge("archived", "warning"));
    }
    let mut under = Vec::new();
    if shown.description
        && let Some(description) = repo.description.as_deref().map(str::trim).filter(|text| !text.is_empty())
    {
        under.push(ui::clip(description, 300));
    }
    if shown.updated
        && let Some(pushed) = repo.pushed_at.as_deref().and_then(|at| at.get(..10))
    {
        under.push(format!("Pushed {pushed}"));
    }
    let mut row = ui::list_row("", &repo.name, &under.join(" \u{b7} "), false, marks);
    if repo.html_url.starts_with("https://github.com/") {
        row["id"] = json!(id);
        row["tooltip"] = json!(ui::clip(&repo.html_url, 256));
    }
    ui::row([row])
}

/// How many rows and cells a tree's part takes, as Yapfast counts them.
pub fn nodes(value: &Value) -> usize {
    match value {
        Value::Object(map) => {
            let own = usize::from(map.contains_key("kind") || map.contains_key("cells"));
            let items = map.get("items").and_then(Value::as_array).map_or(0, Vec::len);
            let table = map.get("table").and_then(Value::as_array).map_or(0, |rows| rows.iter().map(|row| row.as_array().map_or(0, Vec::len)).sum());
            let tabs = map.get("tabs").and_then(Value::as_array).map_or(0, Vec::len);
            own + items + table + tabs
                + ["cells", "rows", "tabs"].iter().filter_map(|key| map.get(*key)).map(nodes).sum::<usize>()
        }
        Value::Array(values) => values.iter().map(nodes).sum(),
        _ => 0,
    }
}

/// A group's tab: the repositories as rows, as many as `room` takes; each
/// pressable one's address is added to `urls`, its id its place there.
pub fn group_rows(repos: &[Repo], shown: &Shown, room: usize, urls: &mut Vec<String>) -> Vec<Value> {
    let mut rows = Vec::new();
    let mut used = 0;
    for (index, repo) in repos.iter().enumerate() {
        let row = repo_row(repo, shown, &format!("repo.{}", urls.len()));
        let cost = nodes(&row);
        if used + cost + 2 > room {
            rows.push(ui::row([ui::muted(&format!("{} more not shown here.", repos.len() - index))]));
            break;
        }
        used += cost;
        urls.push(repo.html_url.clone());
        rows.push(row);
    }
    if repos.is_empty() {
        rows.push(ui::row([ui::muted("No public repositories.")]));
    }
    rows
}

/// The original's profile card: "GitHub Repositories" and the first four
/// repositories' languages, the fourth "+N" when there are more; pressing it
/// opens the repositories.
pub fn card(repos: Option<&[Repo]>) -> Value {
    let mut marks = Vec::new();
    if let Some(repos) = repos {
        for (index, repo) in repos.iter().take(4).enumerate() {
            if index == 3 && repos.len() > 4 {
                marks.push(ui::muted(&format!("+{}", repos.len() - 4)));
                break;
            }
            marks.push(ui::badge(repo.language.as_deref().unwrap_or("GitHub"), "muted"));
        }
    }
    let mut row = ui::list_row("", "GitHub Repositories", "", false, marks);
    row["id"] = json!("show");
    ui::tree([ui::card([row])])
}

/// What GitHub's headers say of its limit, in words, given this computer's
/// offset from UTC in minutes.
pub fn rate_words(response: &HttpResponse, offset_minutes: i64) -> Option<String> {
    let remaining: u64 = response.header("x-ratelimit-remaining")?.trim().parse().ok()?;
    let limit: u64 = response.header("x-ratelimit-limit").and_then(|limit| limit.trim().parse().ok()).unwrap_or(60);
    let reset: i64 = response.header("x-ratelimit-reset").and_then(|reset| reset.trim().parse().ok()).unwrap_or(0);
    let local = (reset + offset_minutes * 60).rem_euclid(86_400);
    let at = format!("{:02}:{:02}", local / 3600, local % 3600 / 60);
    Some(if remaining == 0 {
        format!("GitHub's limit of {limit} unsigned lookups an hour is used up; it starts again at {at}.")
    } else {
        format!("{remaining} of GitHub's {limit} unsigned lookups an hour left (they start again at {at}).")
    })
}

/// A GitHub login is letters, digits and single hyphens.
pub fn valid_login(login: &str) -> bool {
    !login.is_empty() && login.len() <= 39 && login.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Kept {
    at: u64,
    avatar: String,
    public_repos: u64,
    repos: Vec<Repo>,
    orgs: Vec<(String, Vec<Repo>)>,
}

#[derive(Clone, Debug, Default)]
struct Lookup {
    person: String,
    name: String,
    in_dialog: bool,
    /// Opened by a profile opening, not a press: someone with no GitHub
    /// linked gets nothing drawn rather than a line saying so.
    auto: bool,
    /// Whether to ask GitHub again rather than use what was kept.
    fresh: bool,
    login: Option<String>,
    problem: Option<String>,
    avatar: String,
    public_repos: u64,
    repos: Option<Result<Vec<Repo>, String>>,
    orgs: Option<Vec<String>>,
    org_repos: BTreeMap<String, Vec<Repo>>,
    /// Requests still out.
    waiting: usize,
    /// Drawn as the profile card rather than the list.
    card: bool,
}

#[derive(Default)]
struct GithubRepos {
    host: Host,
    started: bool,
    lookup: Option<Lookup>,
    kept: HashMap<String, Kept>,
    /// The addresses of the repositories drawn, by their row's place.
    urls: std::cell::RefCell<Vec<String>>,
    /// The organisations' order the toggle chose: A-Z, or most
    /// repositories first.
    org_alpha: Option<bool>,
    rate: Option<String>,
    /// Whether GitHub's last answer said the hour's lookups are used up.
    rate_out: bool,
    offset_minutes: i64,
}

impl GithubRepos {
    fn shown(&self) -> Shown {
        Shown {
            sort: self.host.string("sort"),
            count: self.host.integer("count").clamp(1, 100) as usize,
            hide_forks: self.host.boolean("hide_forks"),
            stars: self.host.boolean("show_stars"),
            language: self.host.boolean("show_language"),
            forks: self.host.boolean("show_forks"),
            description: self.host.boolean("show_description"),
            updated: self.host.boolean("show_updated"),
        }
    }

    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.host.load(MANIFEST);
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
        self.draw_idle();
        self.draw_page();
    }

    /// What every profile says before its own is drawn: a button, in the
    /// button mode; otherwise nothing (each profile that opens is drawn for).
    fn draw_idle(&self) {
        if !self.host.boolean("section") || self.host.string("when") != "button" {
            ui::clear_slot("profile.section");
            return;
        }
        ui::set_slot("profile.section", card(None));
    }

    fn draw_page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Where", [form(&["section", "when"])]);
        rows.extend(ui::group("Which repositories", [form(&["sort", "count", "hide_forks", "orgs", "org_sort"])]));
        rows.extend(ui::group("What each shows", [form(&["show_stars", "show_language", "show_forks", "show_description", "show_updated"])]));
        let mut limit = vec![form(&["cache_minutes"])];
        // What GitHub last said of the limit; its rule is the setting's description.
        if let Some(rate) = self.rate.as_deref() {
            limit.push(ui::row([ui::muted(rate)]));
        }
        rows.extend(ui::group("GitHub's limit", limit));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    /// A profile opened: its repositories at once (a lookup is 3 requests to
    /// GitHub, which allows 60 an hour), on the full profile or on any as the
    /// setting says; otherwise a button for that person.
    fn profile_opened(&mut self, person: &str, large: bool) {
        if !self.host.boolean("section") {
            ui::clear_slot_for("profile.section", person);
            return;
        }
        // A card gets the original's card, a full profile the list its tab
        // shows; each lookup is GitHub's, so the setting says when.
        match self.host.string("when").as_str() {
            "always" => self.look_up(person, false, false, true, !large),
            "full" if large => self.look_up(person, false, false, true, false),
            "full" => ui::set_slot_for("profile.section", person, card(None)),
            _ => {}
        }
    }

    fn show(&mut self, person: &str, in_dialog: bool, fresh: bool) {
        self.look_up(person, in_dialog, fresh, false, false);
    }

    fn look_up(&mut self, person: &str, in_dialog: bool, fresh: bool, auto: bool, as_card: bool) {
        let name = match self.host.ask(method::PEOPLE_GET, json!({ "person": person }), "name") {
            Some(HostReturn::Ok(found)) => found["display_name"].as_str().or(found["name"].as_str()).unwrap_or("them").to_owned(),
            _ => "them".to_owned(),
        };
        self.lookup = Some(Lookup {
            person: person.to_owned(),
            name,
            in_dialog,
            auto,
            fresh,
            card: as_card,
            ..Lookup::default()
        });
        self.draw();
        let wanted = person.to_owned();
        if let Some(answer) = self.host.ask(method::PEOPLE_PROFILE, json!({ "person": person }), &format!("profile:{wanted}")) {
            self.reply(&format!("profile:{wanted}"), answer);
        }
    }

    fn fetch(&mut self, url: String, tag: String) {
        if let Some(lookup) = self.lookup.as_mut() {
            lookup.waiting += 1;
        }
        let request = HttpRequest::get(url).with_header("Accept", "application/vnd.github+json").with_header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, request, &tag) {
            self.reply(&tag, answer);
        }
    }

    /// An HTTP answer as JSON, keeping what it says of the limit.
    fn json_of(&mut self, answer: HostReturn) -> Result<Value, String> {
        let value = match answer {
            HostReturn::Ok(value) => value,
            HostReturn::Error { message } => return Err(message),
            HostReturn::Denied { reason } => return Err(reason),
            HostReturn::Unsupported => return Err("this Yapfast can't make the request".to_owned()),
            _ => return Err("Yapfast gave an answer this plugin didn't expect".to_owned()),
        };
        let response: HttpResponse = json::from_value(value).map_err(|error| format!("the answer made no sense: {error}"))?;
        if let Some(words) = rate_words(&response, self.offset_minutes) {
            self.rate = Some(words);
            self.rate_out = response.header("x-ratelimit-remaining").is_some_and(|left| left.trim() == "0");
        }
        let body = yapfast_pdk::http::body(&response).map_err(|error| error.to_string())?;
        match response.status {
            200 => json::from_slice(&body).map_err(|error| format!("GitHub's answer made no sense: {error}")),
            404 => Err("GitHub has no such account.".to_owned()),
            403 | 429 if response.header("x-ratelimit-remaining").is_some_and(|left| left.trim() == "0") => {
                Err(self.rate.clone().unwrap_or_else(|| "GitHub's hourly limit is used up.".to_owned()))
            }
            status => Err(format!("GitHub answered with error {status}.")),
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let Some((kind, rest)) = tag.split_once(':') else { return };
        let Some(lookup) = self.lookup.as_ref() else { return };
        match kind {
            "profile" => {
                if rest != lookup.person {
                    return;
                }
                let login = match answer {
                    HostReturn::Ok(profile) => {
                        let connection = profile["connections"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .find(|connection| connection["kind"].as_str().is_some_and(|kind| kind.eq_ignore_ascii_case("github")));
                        match connection.and_then(|connection| connection["name"].as_str()) {
                            Some(login) if valid_login(login) => Ok(login.to_owned()),
                            Some(_) => Err("The GitHub account on this profile has a name GitHub wouldn't give.".to_owned()),
                            None => Err(format!("{} hasn't linked a GitHub account on their profile.", lookup.name)),
                        }
                    }
                    HostReturn::Unsupported => Err("This Yapfast can't read profiles yet (people.profile).".to_owned()),
                    HostReturn::Error { message } => Err(format!("Their profile couldn't be read: {message}")),
                    HostReturn::Denied { reason } => Err(reason),
                    _ => Err("Yapfast gave an answer this plugin didn't expect.".to_owned()),
                };
                match login {
                    Ok(login) => self.load(login),
                    Err(problem) => {
                        if let Some(lookup) = self.lookup.as_mut() {
                            lookup.problem = Some(problem);
                        }
                        self.draw();
                    }
                }
            }
            "user" | "repos" | "orgs" | "org" => {
                let (login, org) = match rest.split_once(':') {
                    Some((login, org)) => (login.to_owned(), Some(org.to_owned())),
                    None => (rest.to_owned(), None),
                };
                if lookup.login.as_deref() != Some(login.as_str()) {
                    return;
                }
                let parsed = self.json_of(answer);
                let mut follow = Vec::new();
                {
                    let Some(lookup) = self.lookup.as_mut() else { return };
                    lookup.waiting = lookup.waiting.saturating_sub(1);
                    match (kind, parsed) {
                        ("user", Ok(user)) => {
                            lookup.avatar = user["avatar_url"].as_str().filter(|url| url.starts_with("https://avatars.githubusercontent.com/")).unwrap_or_default().to_owned();
                            lookup.public_repos = user["public_repos"].as_u64().unwrap_or(0);
                        }
                        ("repos", Ok(repos)) => lookup.repos = Some(json::from_value(repos).map_err(|error| format!("GitHub's list made no sense: {error}"))),
                        ("repos", Err(why)) => lookup.repos = Some(Err(why)),
                        ("orgs", Ok(orgs)) => {
                            let names: Vec<String> = orgs.as_array().into_iter().flatten().filter_map(|org| org["login"].as_str()).filter(|org| valid_login(org)).take(7).map(str::to_owned).collect();
                            follow = names.clone();
                            lookup.orgs = Some(names);
                        }
                        ("orgs", Err(_)) => lookup.orgs = Some(Vec::new()),
                        ("org", Ok(repos)) => {
                            if let (Some(org), Ok(repos)) = (org, json::from_value::<Vec<Repo>>(repos)) {
                                lookup.org_repos.insert(org, repos);
                            }
                        }
                        _ => {}
                    }
                }
                for org in follow {
                    self.fetch(format!("{API}/orgs/{org}/repos?per_page=100&type=public"), format!("org:{login}:{org}"));
                }
                if self.lookup.as_ref().is_some_and(|lookup| lookup.waiting == 0) {
                    self.keep();
                }
                self.draw();
            }
            _ => {}
        }
    }

    fn load(&mut self, login: String) {
        let minutes = self.host.integer("cache_minutes").max(0) as u64;
        let now = kit::now_ms();
        let kept = self.kept.get(&login).cloned().or_else(|| self.host.get::<Kept>(&format!("gh:{}", login.to_lowercase())));
        let Some(lookup) = self.lookup.as_mut() else { return };
        lookup.login = Some(login.clone());
        if !lookup.fresh
            && let Some(kept) = kept.filter(|kept| now.saturating_sub(kept.at) < minutes * 60_000)
        {
            lookup.avatar = kept.avatar;
            lookup.public_repos = kept.public_repos;
            lookup.repos = Some(Ok(kept.repos));
            lookup.orgs = Some(kept.orgs.iter().map(|(org, _)| org.clone()).collect());
            lookup.org_repos = kept.orgs.into_iter().collect();
            self.draw();
            return;
        }
        self.fetch(format!("{API}/users/{login}"), format!("user:{login}"));
        self.fetch(format!("{API}/users/{login}/repos?per_page=100&type=owner&sort=pushed"), format!("repos:{login}"));
        if self.host.boolean("orgs") {
            self.fetch(format!("{API}/users/{login}/orgs"), format!("orgs:{login}"));
        } else if let Some(lookup) = self.lookup.as_mut() {
            lookup.orgs = Some(Vec::new());
        }
        // The account is known: say it's loading (an automatic lookup drew nothing until now).
        self.draw();
    }

    /// Keeps a finished lookup, here and in storage.
    fn keep(&mut self) {
        let Some(lookup) = &self.lookup else { return };
        let (Some(login), Some(Ok(repos))) = (&lookup.login, &lookup.repos) else { return };
        let kept = Kept {
            at: kit::now_ms(),
            avatar: lookup.avatar.clone(),
            public_repos: lookup.public_repos,
            repos: repos.clone(),
            orgs: lookup.org_repos.iter().map(|(org, repos)| (org.clone(), repos.clone())).collect(),
        };
        let key = format!("gh:{}", login.to_lowercase());
        self.host.put(&key, &kept);
        self.kept.insert(login.clone(), kept);
        // The stored lookups: the newest 20.
        let mut order: Vec<String> = self.host.get("order").unwrap_or_default();
        order.retain(|old| *old != key);
        order.push(key);
        while order.len() > 20 {
            let old = order.remove(0);
            self.host.remove(&old);
        }
        self.host.put("order", &order);
    }

    fn draw(&self) {
        let Some(lookup) = &self.lookup else { return };
        let shown = self.shown();
        let mut urls = Vec::new();
        if lookup.card && !lookup.in_dialog {
            // The card of a profile that opened: drawn once the repositories
            // came, nothing before or without them, as the original.
            if let Some(Ok(repos)) = &lookup.repos
                && !repos.is_empty()
                && self.host.boolean("section")
            {
                ui::set_slot_for("profile.section", &lookup.person, card(Some(&arrange(repos.clone(), &shown))));
            }
            return;
        }
        let owner = lookup.login.clone().unwrap_or_else(|| lookup.name.clone());
        // The dialog has the original modal's title; a profile section is
        // already headed by Yapfast with the plugin's name, so it has none.
        let mut rows = Vec::new();
        if lookup.in_dialog {
            rows.push(ui::row([ui::title(&format!("{owner}'s GitHub Repositories"))]));
        }
        if let Some(problem) = &lookup.problem {
            rows.push(ui::row([if lookup.in_dialog { ui::empty_state("link", problem, "") } else { ui::muted(problem) }]));
        } else {
            match &lookup.repos {
                None => rows.push(ui::row([ui::spinner("Loading repositories...")])),
                Some(Err(why)) => rows.push(ui::row([ui::muted(&format!("Error: {why}"))])),
                Some(Ok(repos)) => {
                    let mut groups: Vec<(String, Vec<Repo>)> = vec![(lookup.login.clone().unwrap_or_default(), arrange(repos.clone(), &shown))];
                    let mut orgs: Vec<(String, Vec<Repo>)> = lookup
                        .org_repos
                        .iter()
                        .filter(|(_, repos)| !repos.is_empty())
                        .map(|(org, repos)| (org.clone(), arrange(repos.clone(), &shown)))
                        .collect();
                    let alpha = self.org_alpha.unwrap_or_else(|| self.host.string("org_sort") == "alpha");
                    if alpha {
                        orgs.sort_by_key(|(org, _)| org.to_lowercase());
                    } else {
                        orgs.sort_by_key(|(_, repos)| std::cmp::Reverse(repos.len()));
                    }
                    groups.extend(orgs);
                    groups.truncate(8);
                    if groups.len() > 2 {
                        // The original's sort toggle, beside the sub-tabs.
                        let (words, tip) = if alpha {
                            ("A-Z", "Sorted A-Z. Click to sort by repo count")
                        } else {
                            ("Most repos", "Sorted by repo count. Click to sort A-Z")
                        };
                        rows.push(ui::row([ui::at_end(ui::tip(ui::small(ui::ghost("sort", words)), tip))]));
                    }
                    if groups.len() == 1 {
                        rows.extend(group_rows(&groups[0].1, &shown, BUDGET, &mut urls));
                    } else {
                        let room = BUDGET / groups.len();
                        let tabs: Vec<Value> = groups
                            .iter()
                            .map(|(label, repos)| {
                                json!({ "label": ui::clip(&format!("{label} {}", repos.len()), 64), "rows": group_rows(repos, &shown, room, &mut urls) })
                            })
                            .collect();
                        rows.push(ui::row([json!({ "kind": "tabs", "id": "groups", "tabs": tabs })]));
                    }
                    if lookup.waiting > 0 {
                        rows.push(ui::row([ui::spinner("Loading organisations")]));
                    }
                }
            }
        }
        // A note on someone's profile only when it matters: the quota is out. Otherwise it is Refresh's tooltip.
        if self.rate_out && let Some(rate) = &self.rate {
            rows.push(ui::row([ui::muted(rate)]));
        }
        let refresh = || match &self.rate {
            Some(rate) => ui::tip(ui::small(ui::secondary("refresh", "Refresh")), rate),
            None => ui::small(ui::secondary("refresh", "Refresh")),
        };
        if lookup.in_dialog {
            let mut buttons = vec![refresh()];
            if lookup.login.is_some() {
                buttons.push(ui::at_end(ui::link_button("github", "View on GitHub")));
            }
            buttons.push(ui::at_end(ui::secondary("close", "Close")));
            rows.push(ui::row(buttons));
        } else {
            rows.push(ui::end_buttons([refresh()]));
        }
        *self.urls.borrow_mut() = urls;
        let tree = ui::tree(rows);
        if lookup.in_dialog {
            ui::dialog_about(&lookup.person, tree);
        } else if self.host.boolean("section") {
            if lookup.auto && lookup.login.is_none() {
                // Not known to have GitHub linked yet: nothing is drawn; when
                // nothing is linked (or readable) the profile stays as it is.
                if lookup.problem.is_some() {
                    ui::clear_slot_for("profile.section", &lookup.person);
                }
            } else {
                ui::set_slot_for("profile.section", &lookup.person, tree);
            }
        }
    }

    /// Opens a repository, or the account's repositories on GitHub, behind
    /// the press that asked.
    fn open_url(&self, url: &str) {
        if let Ok(HostReturn::Denied { reason } | HostReturn::Error { message: reason }) =
            yapfast_pdk::call::send(method::OPEN_URL, json!({ "url": url }))
        {
            ui::toast(&format!("Couldn't open the link: {reason}"));
        }
    }

    /// A press on a drawn repository, the sort toggle, View on GitHub or
    /// Close: whether it was one of them.
    fn pressed(&mut self, id: &str) -> bool {
        if let Some(index) = id.strip_prefix("repo.").and_then(|index| index.parse::<usize>().ok()) {
            let url = self.urls.borrow().get(index).cloned();
            if let Some(url) = url {
                self.open_url(&url);
            }
            return true;
        }
        match id {
            "sort" => {
                let alpha = self.org_alpha.unwrap_or_else(|| self.host.string("org_sort") == "alpha");
                self.org_alpha = Some(!alpha);
                self.draw();
            }
            "github" => {
                if let Some(login) = self.lookup.as_ref().and_then(|lookup| lookup.login.clone()) {
                    self.open_url(&format!("https://github.com/{login}?tab=repositories"));
                }
            }
            "close" => {
                ui::clear_slot("dialog");
                if self.lookup.as_ref().is_some_and(|lookup| lookup.in_dialog) {
                    self.lookup = None;
                }
            }
            _ => return false,
        }
        true
    }
}

impl Plugin for GithubRepos {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.start();
        Ok(())
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        self.start();
        if let Some(opened) = kit::ProfileOpen::of(&event) {
            self.profile_opened(&opened.person, opened.large);
        }
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.start();
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw_page();
            self.draw_idle();
            self.draw();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        self.start();
        match input {
            Input::Menu { action, target } if action == "repos" => self.show(&target, true, false),
            Input::Widget { slot, id, subject, .. } if slot == "profile.section" => match id.as_str() {
                // The card opens the repositories, as the original's opens its modal.
                "show" => self.show(&subject, true, false),
                other if self.pressed(other) => {}
                "refresh" => {
                    let person = self.lookup.as_ref().map_or(subject, |lookup| lookup.person.clone());
                    self.show(&person, false, true);
                }
                _ => {}
            },
            Input::Widget { slot, id, subject, .. } if slot == "dialog" && id == "refresh" => self.show(&subject, true, true),
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                self.pressed(&id);
            }
            Input::Dismissed { slot } if slot == "dialog" => {
                if self.lookup.as_ref().is_some_and(|lookup| lookup.in_dialog) {
                    self.lookup = None;
                }
            }
            Input::Widget { slot, id, .. } if slot == "settings.page" && id == "#opened" => self.draw_page(),
            _ => {}
        }
    }
}

yapfast_plugin!(GithubRepos);

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str, stars: u64, fork: bool) -> Repo {
        Repo { name: name.into(), html_url: format!("https://github.com/a/{name}"), stargazers_count: stars, fork, language: Some("Rust".into()), ..Repo::default() }
    }

    fn shown() -> Shown {
        Shown { sort: "stars".into(), count: 30, stars: true, language: true, description: true, ..Shown::default() }
    }

    #[test]
    fn repositories_are_ordered_and_trimmed() {
        let repos = vec![repo("b", 1, false), repo("a", 9, true), repo("c", 5, false)];
        let names = |repos: Vec<Repo>| repos.into_iter().map(|repo| repo.name).collect::<Vec<_>>();
        assert_eq!(names(arrange(repos.clone(), &shown())), ["a", "c", "b"]);
        assert_eq!(names(arrange(repos.clone(), &Shown { hide_forks: true, ..shown() })), ["c", "b"]);
        assert_eq!(names(arrange(repos.clone(), &Shown { sort: "name".into(), count: 2, ..shown() })), ["a", "b"]);
    }

    #[test]
    fn a_repository_reads_well_and_fits() {
        let row = repo_row(&Repo { description: Some("A *thing*".into()), ..repo("my_repo", 3, true) }, &shown(), "repo.0");
        let text = json::to_string(&row).unwrap();
        assert!(text.contains("\"text\":\"my_repo\"") && text.contains("\"id\":\"repo.0\"") && text.contains("A *thing*"), "{text}");
        assert!(text.contains("⭐ 3") && text.contains("fork") && text.contains("Rust"));
        let many: Vec<Repo> = (0..100).map(|n| repo(&format!("r{n}"), n, false)).collect();
        let mut urls = Vec::new();
        let rows = group_rows(&many, &shown(), 100, &mut urls);
        assert!(nodes(&Value::Array(rows.clone())) <= 100);
        assert!(json::to_string(&rows).unwrap().contains("more not shown"));
        assert_eq!(urls[0], "https://github.com/a/r0");
        assert_eq!(nodes(&ui::tree([ui::row([ui::text("a"), ui::text("b")])])), 3);
        let card = json::to_string(&card(Some(&many))).unwrap();
        assert!(card.contains("GitHub Repositories") && card.contains("+96"), "{card}");
    }

    #[test]
    fn the_limit_in_words() {
        let response: HttpResponse = json::from_value(json!({
            "status": 403, "url": "https://api.github.com/users/a", "bytes": 0,
            "headers": [["x-ratelimit-remaining", "0"], ["x-ratelimit-limit", "60"], ["x-ratelimit-reset", "3600"]],
        }))
        .unwrap();
        assert_eq!(rate_words(&response, 60).unwrap(), "GitHub's limit of 60 unsigned lookups an hour is used up; it starts again at 02:00.");
        assert!(valid_login("octo-cat") && !valid_login("a/b") && !valid_login(""));
    }
}
