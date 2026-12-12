//! The cleaning itself: ClearURLs' rule list applied to one link, and to the
//! links in a message.
//!
//! The rule list is ClearURLs' `data.min.json` (github.com/ClearURLs/Rules,
//! LGPL-3.0), the same file Vencord's and Equicord's ClearURLs fetch at start
//! (`CLEAR_URLS_JSON_URL`, in lib.rs); `rules.json` is a snapshot of it that only
//! the tests read, nothing is carried in the plugin. The way it
//! is applied follows Vencord's ClearURLs (GPL-3.0) and BetterDiscord's
//! LinkCleaner (GPL-3.0): a provider whose `urlPattern` matches and none of
//! whose `exceptions` do loses the query parameters its `rules` name, then its
//! `rawRules` are cut out of the link. No code of them is used.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use regex_lite::{Regex, RegexBuilder};
use serde::Deserialize;

/// A snapshot of the rule list, for the tests.
#[cfg(test)]
pub const RULES: &str = include_str!("../rules.json");

#[derive(Deserialize, Default)]
struct Data {
    providers: BTreeMap<String, Provider>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Provider {
    url_pattern: String,
    rules: Vec<String>,
    raw_rules: Vec<String>,
    referral_marketing: Vec<String>,
    exceptions: Vec<String>,
    redirections: Vec<String>,
}

/// A parameter named by the person: on one site (or every site, when `site`
/// is empty), by its name or as a regular expression.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Param {
    pub site: String,
    pub name: String,
    pub regex: bool,
}

/// What the person's settings say about cleaning.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Also remove the referral and affiliate tags ClearURLs lists apart.
    pub referral: bool,
    /// Open redirect links (`google.com/url?q=...`) to where they lead.
    pub redirects: bool,
    /// Mend `?a?b` and `youtu.be/x&t=1` before cleaning, as LinkCleaner does.
    pub repair: bool,
    /// Sites left as they are.
    pub skip_sites: Vec<String>,
    /// Parameters never removed.
    pub keep: Vec<Param>,
    /// Parameters always removed.
    pub custom: Vec<Param>,
}

/// One link, cleaned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub url: String,
    /// The names of the parameters taken out, and the redirect that was opened.
    pub removed: Vec<String>,
}

impl Outcome {
    pub fn changed(&self, original: &str) -> bool {
        self.url != original
    }
}

/// A rule's regular expression, case-insensitive; none when `regex-lite` can't read it.
fn compile(source: &str) -> Option<Regex> {
    RegexBuilder::new(source).case_insensitive(true).build().ok()
}

/// Several patterns tried as one: a single alternation when it reads, else each
/// on its own (a pattern that can't be read is left out).
#[derive(Default)]
struct Many(Vec<Regex>);

impl Many {
    fn new(sources: &[String]) -> Many {
        if sources.is_empty() {
            return Many::default();
        }
        let joined = sources.iter().map(|source| format!("(?:{source})")).collect::<Vec<_>>().join("|");
        match compile(&joined) {
            Some(one) => Many(vec![one]),
            None => Many(sources.iter().filter_map(|source| compile(source)).collect()),
        }
    }

    fn is_match(&self, text: &str) -> bool {
        self.0.iter().any(|regex| regex.is_match(text))
    }
}

/// Parameter names a provider takes out: plain names looked up, the rest as
/// one anchored alternation, so a whole link costs one pass over its names.
#[derive(Default)]
struct Names {
    literals: HashSet<String>,
    patterns: Many,
}

impl Names {
    fn new(rules: &[String], whole: bool) -> Names {
        if !whole {
            // As Vencord's: each rule is a case-insensitive RegExp tested on the name
            // anywhere in it, not on the whole of it.
            return Names { literals: HashSet::new(), patterns: Many::new(rules) };
        }
        let (plain, patterns): (Vec<&String>, Vec<&String>) =
            rules.iter().partition(|rule| rule.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
        let anchored: Vec<String> = patterns.iter().map(|rule| format!("^(?:{rule})$")).collect();
        Names { literals: plain.iter().map(|rule| rule.to_lowercase()).collect(), patterns: Many::new(&anchored) }
    }

    fn hits(&self, name: &str) -> bool {
        self.literals.contains(&name.to_lowercase()) || self.patterns.is_match(name)
    }
}

/// What one provider's patterns compile to, each when first needed.
#[derive(Default)]
struct Built {
    url: OnceCell<Option<Regex>>,
    exceptions: OnceCell<Many>,
    rules: OnceCell<Names>,
    referral: OnceCell<Names>,
    raw: OnceCell<Vec<Regex>>,
    redirections: OnceCell<Vec<Regex>>,
}

pub struct Cleaner {
    providers: Vec<Provider>,
    built: Vec<Built>,
    /// The person's own regular-expression parameters, compiled once.
    cache: RefCell<HashMap<String, Option<Rc<Regex>>>>,
    links: Regex,
    /// A rule must match the whole name of a parameter (ClearURLs' own way), not
    /// anywhere in it as in Vencord.
    whole: bool,
}

impl Default for Cleaner {
    fn default() -> Self {
        Cleaner::new("{}", false)
    }
}

/// A link cut at its `?` and `#`.
struct Link {
    /// Scheme, host and path.
    base: String,
    query: Option<Vec<String>>,
    fragment: Option<String>,
    /// The fragment holds `a=b&c=d` rather than a route.
    fragment_params: Option<Vec<String>>,
}

impl Link {
    fn parse(url: &str) -> Option<Link> {
        let (rest, fragment) = match url.split_once('#') {
            Some((rest, fragment)) => (rest, Some(fragment.to_owned())),
            None => (url, None),
        };
        let (base, query) = match rest.split_once('?') {
            Some((base, query)) => (base, Some(query.split('&').filter(|part| !part.is_empty()).map(str::to_owned).collect())),
            None => (rest, None),
        };
        if !(base.starts_with("http://") || base.starts_with("https://")) || host_of(base).is_empty() {
            return None;
        }
        let fragment_params = fragment
            .as_deref()
            .filter(|fragment| fragment.contains('=') && !fragment.contains('/'))
            .map(|fragment| fragment.split('&').filter(|part| !part.is_empty()).map(str::to_owned).collect());
        Some(Link { base: base.to_owned(), query, fragment, fragment_params })
    }

    fn render(&self) -> String {
        let mut out = self.base.clone();
        if let Some(query) = self.query.as_ref().filter(|query| !query.is_empty()) {
            out.push('?');
            out.push_str(&query.join("&"));
        }
        if let Some(params) = &self.fragment_params {
            if !params.is_empty() {
                out.push('#');
                out.push_str(&params.join("&"));
            }
        } else if let Some(fragment) = &self.fragment {
            out.push('#');
            out.push_str(fragment);
        }
        out
    }

    fn host(&self) -> String {
        host_of(&self.base)
    }
}

/// The lower-case host of a link's base, without user, port or `www.`.
pub fn host_of(base: &str) -> String {
    let rest = base.split_once("://").map_or(base, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default().to_lowercase();
    host.strip_prefix("www.").map(str::to_owned).unwrap_or(host)
}

/// Whether `site` (a domain the person typed, empty for any) covers `host`:
/// the domain itself or any subdomain of it.
pub fn site_covers(site: &str, host: &str) -> bool {
    let site = site.trim().to_lowercase();
    let site = site.trim_start_matches("https://").trim_start_matches("http://");
    let site = site.split('/').next().unwrap_or_default();
    let site = site.trim_start_matches("*.").trim_start_matches("www.");
    site.is_empty() || host == site || host.ends_with(&format!(".{site}"))
}

/// Percent-decoding as a query parameter's name or a redirect target needs.
pub fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'%' if at + 2 < bytes.len() && bytes[at + 1].is_ascii_hexdigit() && bytes[at + 2].is_ascii_hexdigit() => {
                let pair = std::str::from_utf8(&bytes[at + 1..at + 3]).unwrap_or("00");
                out.push(u8::from_str_radix(pair, 16).unwrap_or(b'%'));
                at += 3;
            }
            byte => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn param_name(part: &str) -> &str {
    part.split_once('=').map_or(part, |(name, _)| name)
}

/// Mends the two ways a pasted link goes wrong, as LinkCleaner does.
pub fn repair(url: &str) -> String {
    let mut out = url.to_owned();
    if let Some(first) = out.find('?')
        && let Some(second) = out[first + 1..].find('?')
        && !out[..first].contains('#')
    {
        out.replace_range(first + 1 + second..first + 2 + second, "&");
    }
    if !out.contains('?') && !out.contains('#') {
        if let Some(at) = out.find('&').filter(|at| out[*at..].contains('=')) {
            out.replace_range(at..at + 1, "?");
        }
    }
    // youtu.be/<id>&t=1 : the first & after the video id begins the query.
    if let Some(start) = out.find("youtu.be/") {
        let after = start + "youtu.be/".len();
        if let Some(at) = out[after..].find(['?', '&']).map(|at| at + after)
            && out.as_bytes()[at] == b'&'
        {
            out.replace_range(at..at + 1, "?");
        }
    }
    out
}

impl Cleaner {
    pub fn new(rules: &str, whole: bool) -> Cleaner {
        let data: Data = yapfast_pdk::json::from_str(rules).unwrap_or_default();
        let providers: Vec<Provider> = data.providers.into_values().collect();
        let built = providers.iter().map(|_| Built::default()).collect();
        // Vencord's pattern: a link runs to the next space or `<`, and does not end on punctuation
        // (a backtick ends it too, so code fences around a link are not eaten).
        let links = Regex::new(r#"https?://[^\s<`]+[^<`.,:;"'>)|\]\s]"#).expect("the link pattern is valid");
        Cleaner { providers, built, cache: RefCell::default(), links, whole }
    }

    /// Compiles every provider's link pattern, and the rules every link meets
    /// (the `.*` provider's), so the first send is as quick as the rest.
    pub fn warm(&self) {
        for index in 0..self.providers.len() {
            self.url_regex(index);
            if self.providers[index].url_pattern == ".*" {
                self.exceptions(index);
                self.rules(index);
                self.referral(index);
            }
        }
    }

    pub fn whole(&self) -> bool {
        self.whole
    }

    /// How many sites the rule list knows.
    pub fn sites(&self) -> usize {
        self.providers.iter().filter(|provider| provider.url_pattern != ".*").count()
    }

    /// How many parameter rules there are in all.
    pub fn parameter_rules(&self) -> usize {
        self.providers.iter().map(|provider| provider.rules.len()).sum()
    }

    fn url_regex(&self, index: usize) -> Option<&Regex> {
        self.built[index].url.get_or_init(|| compile(&self.providers[index].url_pattern)).as_ref()
    }

    fn exceptions(&self, index: usize) -> &Many {
        self.built[index].exceptions.get_or_init(|| Many::new(&self.providers[index].exceptions))
    }

    fn rules(&self, index: usize) -> &Names {
        self.built[index].rules.get_or_init(|| Names::new(&self.providers[index].rules, self.whole))
    }

    fn referral(&self, index: usize) -> &Names {
        self.built[index].referral.get_or_init(|| Names::new(&self.providers[index].referral_marketing, self.whole))
    }

    fn raw(&self, index: usize) -> &[Regex] {
        self.built[index].raw.get_or_init(|| self.providers[index].raw_rules.iter().filter_map(|rule| compile(rule)).collect())
    }

    fn redirections(&self, index: usize) -> &[Regex] {
        self.built[index].redirections.get_or_init(|| self.providers[index].redirections.iter().filter_map(|rule| compile(rule)).collect())
    }

    /// The person's own regular expression for a parameter name, compiled once.
    fn regex(&self, source: &str) -> Option<Rc<Regex>> {
        if let Some(found) = self.cache.borrow().get(source) {
            return found.clone();
        }
        let built = compile(&format!("^(?:{source})$")).map(Rc::new);
        self.cache.borrow_mut().insert(source.to_owned(), built.clone());
        built
    }

    fn param_hits(&self, param: &Param, host: &str, name: &str) -> bool {
        if param.name.trim().is_empty() || !site_covers(&param.site, host) {
            return false;
        }
        let name = name.trim();
        if param.regex {
            self.regex(param.name.trim()).is_some_and(|regex| regex.is_match(name))
        } else {
            param.name.trim().eq_ignore_ascii_case(name)
        }
    }

    /// Takes the parameters `drop` says yes to out of `params`.
    fn strip(&self, params: &mut Vec<String>, removed: &mut Vec<String>, keep: &[Param], host: &str, drop: impl Fn(&str, &str) -> bool) {
        params.retain(|part| {
            let raw = param_name(part);
            let decoded = decode(&raw.replace('+', " "));
            if keep.iter().any(|param| self.param_hits(param, host, &decoded)) {
                return true;
            }
            if drop(raw, &decoded) {
                removed.push(decoded);
                return false;
            }
            true
        });
    }

    /// One link, cleaned. A link the rules don't know, or that isn't one, comes
    /// back as it was.
    pub fn clean(&self, url: &str, options: &Options) -> Outcome {
        let mut current = if options.repair { repair(url) } else { url.to_owned() };
        let mut removed = Vec::new();
        for _ in 0..4 {
            let Some(link) = Link::parse(&current) else { break };
            if options.skip_sites.iter().any(|site| site_covers(site, &link.host()) && !site.trim().is_empty()) {
                return Outcome { url: url.to_owned(), removed: Vec::new() };
            }
            let Some(target) = self.redirect(&link, options) else { break };
            removed.push(format!("redirect to {target}"));
            current = target;
        }
        let Some(mut link) = Link::parse(&current) else {
            return Outcome { url: url.to_owned(), removed };
        };
        let host = link.host();
        for index in 0..self.providers.len() {
            if !self.matches(index, &link.render()) {
                continue;
            }
            let (rules, referral) = (self.rules(index), options.referral.then(|| self.referral(index)));
            let drop = |raw: &str, decoded: &str| {
                rules.hits(raw) || rules.hits(decoded) || referral.is_some_and(|names| names.hits(raw) || names.hits(decoded))
            };
            if let Some(query) = link.query.as_mut() {
                self.strip(query, &mut removed, &options.keep, &host, &drop);
            }
            if let Some(params) = link.fragment_params.as_mut() {
                self.strip(params, &mut removed, &options.keep, &host, &drop);
            }
            // rawRules cut text out of the whole link.
            if !self.providers[index].raw_rules.is_empty() {
                let mut text = link.render();
                for (regex, source) in self.raw(index).iter().zip(&self.providers[index].raw_rules) {
                    let cut = regex.replace_all(&text, "").into_owned();
                    if cut != text {
                        removed.push(source.clone());
                        text = cut;
                    }
                }
                match Link::parse(&text) {
                    Some(next) => link = next,
                    None => break,
                }
            }
        }
        // The person's own parameters, last.
        let own = |raw: &str, decoded: &str| options.custom.iter().any(|param| self.param_hits(param, &host, raw) || self.param_hits(param, &host, decoded));
        if let Some(query) = link.query.as_mut() {
            self.strip(query, &mut removed, &options.keep, &host, &own);
        }
        if let Some(params) = link.fragment_params.as_mut() {
            self.strip(params, &mut removed, &options.keep, &host, &own);
        }
        let cleaned = link.render();
        if removed.is_empty() && !options.repair {
            return Outcome { url: url.to_owned(), removed };
        }
        Outcome { url: cleaned, removed }
    }

    /// Whether the provider covers this link: its pattern matches and no
    /// exception does.
    fn matches(&self, index: usize, url: &str) -> bool {
        self.url_regex(index).is_some_and(|regex| regex.is_match(url)) && !self.exceptions(index).is_match(url)
    }

    /// Where a redirect link leads, when the person wants it opened.
    fn redirect(&self, link: &Link, options: &Options) -> Option<String> {
        if !options.redirects {
            return None;
        }
        let url = link.render();
        for index in 0..self.providers.len() {
            if self.providers[index].redirections.is_empty() || !self.matches(index, &url) {
                continue;
            }
            for regex in self.redirections(index) {
                let Some(target) = regex.captures(&url).and_then(|caps| caps.get(1)).map(|found| decode(found.as_str())) else { continue };
                if target.starts_with("http://") || target.starts_with("https://") {
                    return Some(target);
                }
            }
        }
        None
    }
}

/// The parts of a message that are code, which are left as written.
fn pieces(text: &str, skip_code: bool) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let fence = skip_code.then(|| rest.find("```")).flatten();
        let tick = skip_code.then(|| rest.find('`')).flatten();
        let Some(at) = [fence, tick].into_iter().flatten().min() else {
            out.push((true, rest));
            break;
        };
        if at > 0 {
            out.push((true, &rest[..at]));
        }
        let from = &rest[at..];
        let length = if Some(at) == fence {
            from[3..].find("```").map_or(from.len(), |end| end + 6)
        } else {
            from[1..].find('`').map_or(from.len(), |end| end + 2)
        };
        out.push((false, &from[..length]));
        rest = &from[length..];
    }
    out
}

/// How many links of one message are cleaned: Yapfast waits 25 ms for a
/// message hook, and a link costs about a millisecond. The rest go as written.
pub const MOST_LINKS: usize = 20;

/// A message with every link in it cleaned; how many links changed, and what
/// was removed.
pub fn clean_text(cleaner: &Cleaner, text: &str, options: &Options, skip_code: bool) -> (String, usize, Vec<String>) {
    if !text.contains("http") {
        return (text.to_owned(), 0, Vec::new());
    }
    let pattern = &cleaner.links;
    let mut out = String::with_capacity(text.len());
    let mut changed = 0;
    let mut removed = Vec::new();
    let mut seen = 0;
    for (open, piece) in pieces(text, skip_code) {
        if !open {
            out.push_str(piece);
            continue;
        }
        let mut last = 0;
        for found in pattern.find_iter(piece) {
            out.push_str(&piece[last..found.start()]);
            seen += 1;
            if seen > MOST_LINKS {
                out.push_str(found.as_str());
                last = found.end();
                continue;
            }
            let outcome = cleaner.clean(found.as_str(), options);
            if outcome.changed(found.as_str()) {
                changed += 1;
                removed.extend(outcome.removed);
            }
            out.push_str(&outcome.url);
            last = found.end();
        }
        out.push_str(&piece[last..]);
    }
    (out, changed, removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Options {
        Options { repair: true, ..Options::default() }
    }

    #[test]
    fn the_rule_list_is_all_here_and_every_pattern_reads() {
        let cleaner = Cleaner::new(RULES, false);
        assert!(cleaner.sites() > 150, "{}", cleaner.sites());
        assert!(cleaner.parameter_rules() > 500);
        // A pattern regex-lite couldn't read would be skipped quietly: none today.
        let mut bad = Vec::new();
        for provider in &cleaner.providers {
            let sources = std::iter::once(&provider.url_pattern).chain(&provider.exceptions).chain(&provider.raw_rules).chain(&provider.redirections);
            bad.extend(sources.filter(|source| compile(source).is_none()).cloned());
            bad.extend(provider.rules.iter().chain(&provider.referral_marketing).filter(|rule| compile(&format!("^(?:{rule})$")).is_none()).cloned());
        }
        assert!(bad.is_empty(), "{bad:?}");
        cleaner.warm();
    }

    #[test]
    fn tracking_goes_and_the_rest_stays() {
        let cleaner = Cleaner::new(RULES, false);
        let out = cleaner.clean("https://example.com/page?id=7&ga_source=x&srsltid=abc&ga_medium=y", &options());
        assert_eq!(out.url, "https://example.com/page?id=7");
        assert_eq!(out.removed, ["ga_source", "srsltid", "ga_medium"]);
        assert_eq!(cleaner.clean("https://example.com/page?id=7", &options()).url, "https://example.com/page?id=7");
        assert_eq!(cleaner.clean("https://example.com/?ga_source=x", &options()).url, "https://example.com/");
    }

    #[test]
    fn names_match_anywhere_as_vencords_unless_the_setting_says_whole() {
        let link = "https://www.google.com/search?q=cats&height=3&ei=XYZ&oq=cats";
        // Vencord's unanchored test takes `ei` out of `height` too.
        let out = Cleaner::new(RULES, false).clean(link, &options());
        assert_eq!(out.url, "https://www.google.com/search?q=cats");
        let out = Cleaner::new(RULES, true).clean(link, &options());
        assert_eq!(out.url, "https://www.google.com/search?q=cats&height=3");
    }

    #[test]
    fn exceptions_leave_a_link_alone() {
        let cleaner = Cleaner::new(RULES, false);
        // Google's exceptions: the accounts pages.
        let kept = "https://accounts.google.com/signin/oauth?ved=1&source=x";
        assert_eq!(cleaner.clean(kept, &options()).url, kept);
    }

    #[test]
    fn amazon_raw_rules_cut_the_path() {
        let cleaner = Cleaner::new(RULES, false);
        let out = cleaner.clean("https://www.amazon.com/dp/B000/ref=sr_1_1?keywords=x&qid=1&th=1", &options());
        assert_eq!(out.url, "https://www.amazon.com/dp/B000");
    }

    #[test]
    fn referral_tags_follow_their_switch() {
        let cleaner = Cleaner::new(RULES, false);
        let link = "https://www.amazon.com/dp/B000?tag=friend-20&qid=1";
        assert_eq!(cleaner.clean(link, &options()).url, "https://www.amazon.com/dp/B000?tag=friend-20");
        let on = Options { referral: true, ..options() };
        assert_eq!(cleaner.clean(link, &on).url, "https://www.amazon.com/dp/B000");
    }

    #[test]
    fn redirects_open_when_asked() {
        let cleaner = Cleaner::new(RULES, false);
        let link = "https://www.google.com/url?q=https%3A%2F%2Fexample.org%2Fa%3Fga_source%3Dx&sa=D";
        assert_eq!(cleaner.clean(link, &options()).url.starts_with("https://www.google.com/url"), true);
        let on = Options { redirects: true, ..options() };
        assert_eq!(cleaner.clean(link, &on).url, "https://example.org/a");
    }

    #[test]
    fn broken_queries_are_mended() {
        assert_eq!(repair("https://a.com/x?a=1?b=2"), "https://a.com/x?a=1&b=2");
        assert_eq!(repair("https://a.com/x&b=2"), "https://a.com/x?b=2");
        assert_eq!(repair("https://youtu.be/abc&t=5"), "https://youtu.be/abc?t=5");
        assert_eq!(repair("https://a.com/x?a=1"), "https://a.com/x?a=1");
        let cleaner = Cleaner::new(RULES, false);
        assert_eq!(cleaner.clean("https://youtu.be/abc&t=5&si=zzz", &options()).url, "https://youtu.be/abc?t=5");
        let off = Options { repair: false, ..Options::default() };
        assert_eq!(cleaner.clean("https://a.com/x?a=1?b=2", &off).url, "https://a.com/x?a=1?b=2");
    }

    #[test]
    fn the_person_decides_sites_and_parameters() {
        let cleaner = Cleaner::new(RULES, false);
        let link = "https://shop.example.com/p?color=red&ga_source=x&session=9";
        let skip = Options { skip_sites: vec!["example.com".into()], ..options() };
        assert_eq!(cleaner.clean(link, &skip).url, link, "a subdomain of a skipped site");
        let keep = Options { keep: vec![Param { site: String::new(), name: "ga_source".into(), regex: false }], ..options() };
        assert_eq!(cleaner.clean(link, &keep).url, "https://shop.example.com/p?color=red&ga_source=x&session=9");
        let custom = Options { custom: vec![Param { site: "example.com".into(), name: "sess.*".into(), regex: true }, Param { site: "other.org".into(), name: "color".into(), regex: false }], ..options() };
        assert_eq!(cleaner.clean(link, &custom).url, "https://shop.example.com/p?color=red");
        assert_eq!(cleaner.clean("https://other.org/p?color=red", &custom).url, "https://other.org/p");
        assert_eq!(cleaner.clean("https://notexample.com/p?session=9", &custom).url, "https://notexample.com/p?session=9");
    }

    #[test]
    fn sites_cover_their_subdomains_only() {
        assert!(site_covers("example.com", "example.com"));
        assert!(site_covers("https://www.example.com/", "a.example.com"));
        assert!(!site_covers("example.com", "myexample.com"));
        assert!(site_covers("", "anything.net"));
        assert_eq!(host_of("https://User@WWW.Example.com:8080/x"), "example.com");
    }

    #[test]
    fn messages_keep_their_words_and_code() {
        let cleaner = Cleaner::new(RULES, false);
        let (out, changed, _) = clean_text(&cleaner, "look https://a.com/p?ga_source=x. and <https://b.com/?srsltid=1> and (https://c.com/?_gl=2) `https://d.com/?ga_x=1`", &options(), true);
        assert_eq!(out, "look https://a.com/p. and <https://b.com/> and (https://c.com/) `https://d.com/?ga_x=1`");
        assert_eq!(changed, 3);
        let (all, _, _) = clean_text(&cleaner, "`https://d.com/?ga_x=1`", &options(), false);
        assert_eq!(all, "`https://d.com/`");
        assert_eq!(clean_text(&cleaner, "no links here", &options(), true).1, 0);
    }

    #[test]
    fn fragments_that_are_parameters_are_cleaned_and_routes_are_not() {
        let cleaner = Cleaner::new(RULES, false);
        assert_eq!(cleaner.clean("https://a.com/p#ga_source=x&sec=2", &options()).url, "https://a.com/p#sec=2");
        assert_eq!(cleaner.clean("https://a.com/app#/ga_source=x", &options()).url, "https://a.com/app#/ga_source=x");
    }

    #[test]
    fn a_message_is_cleaned_up_to_its_limit() {
        let cleaner = Cleaner::new(RULES, false);
        let text = vec!["https://a.com/?ga_source=x"; MOST_LINKS + 3].join(" ");
        let (out, changed, _) = clean_text(&cleaner, &text, &options(), true);
        assert_eq!(changed, MOST_LINKS);
        assert_eq!(out.matches("ga_source").count(), 3);
    }

    #[test]
    fn percent_decoding() {
        assert_eq!(decode("a%20b%3Fc%zz%"), "a b?c%zz%");
    }
}
