//! Dates, times and the shorthand that becomes `<t:...>`.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's SendTimestamps
//! (the backticked `HH:MM`) and of BetterDiscord's ReplaceTimestamps (plain
//! times, dates and relative times, which it leaves alone inside code, links
//! and mentions, and which a backslash keeps as typed); no code of them is used.
//! Everything here is plain arithmetic on a fixed offset from UTC: a plugin
//! can't ask the system for its calendar, only for the offset it has now.

/// How the converted shorthand is shown (BetterDiscord's Timestamp Style).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Short,
    Long,
    Relative,
}

impl Style {
    pub fn parse(text: &str) -> Style {
        match text {
            "long" => Style::Long,
            "relative" => Style::Relative,
            _ => Style::Short,
        }
    }
}

/// What a piece of shorthand names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Time,
    Date,
    DateTime,
}

/// Everything the shorthand needs to know.
#[derive(Clone, Debug)]
pub struct Config {
    /// Minutes east of UTC, now.
    pub offset: i64,
    /// Now, in seconds since the epoch.
    pub now: i64,
    pub month_first: bool,
    pub style: Style,
    pub yearless: bool,
    /// A time with no date that has passed today means tomorrow.
    pub roll: bool,
    pub times: bool,
    pub dates: bool,
    pub relative: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            offset: 0,
            now: 0,
            month_first: false,
            style: Style::Short,
            yearless: true,
            roll: false,
            times: true,
            dates: true,
            relative: true,
        }
    }
}

/// A moment on the calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    /// 0 is Sunday.
    pub weekday: u32,
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month as u32, day as u32)
}

pub fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        _ => 28,
    }
}

pub fn valid_date(year: i64, month: i64, day: i64) -> bool {
    (1..=12).contains(&month) && day >= 1 && day <= i64::from(days_in_month(year, month as u32)) && (1..=9999).contains(&year)
}

/// The calendar at `unix` seconds, `offset` minutes east of UTC.
pub fn civil(unix: i64, offset: i64) -> Civil {
    let local = unix + offset * 60;
    let days = local.div_euclid(86_400);
    let secs = local.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    Civil {
        year,
        month,
        day,
        hour: (secs / 3600) as u32,
        minute: (secs % 3600 / 60) as u32,
        second: (secs % 60) as u32,
        weekday: (days + 4).rem_euclid(7) as u32,
    }
}

/// The moment of a local calendar time; an hour of 24 is the next day's 0.
pub fn at(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64, offset: i64) -> i64 {
    days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second - offset * 60
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// The format codes of Discord's timestamps, in the order Vencord's picker lists them.
pub const FORMATS: [&str; 9] = ["R", "t", "T", "d", "s", "S", "D", "f", "F"];

pub fn markdown(unix: i64, format: &str) -> String {
    if format.is_empty() {
        format!("<t:{unix}>")
    } else {
        format!("<t:{unix}:{format}>")
    }
}

/// A short name of what a format shows, for a tooltip.
pub fn format_name(format: &str) -> &'static str {
    match format {
        "R" => "Relative time",
        "t" => "Short time",
        "T" => "Long time",
        "d" => "Short date",
        "s" => "Short date and time",
        "S" => "Short date, long time",
        "D" => "Long date",
        "f" => "Long date, short time",
        "F" => "Full date and time",
        _ => "Timestamp",
    }
}

/// How one format reads, as Discord shows it in English: the chat draws the
/// real thing for each reader's own language and zone.
pub fn example(unix: i64, format: &str, offset: i64, now: i64, us: bool) -> String {
    let c = civil(unix, offset);
    let clock = |seconds: bool| {
        let s = if seconds { format!(":{:02}", c.second) } else { String::new() };
        if us {
            let hour = if c.hour % 12 == 0 { 12 } else { c.hour % 12 };
            format!("{hour}:{:02}{s} {}", c.minute, if c.hour < 12 { "AM" } else { "PM" })
        } else {
            format!("{:02}:{:02}{s}", c.hour, c.minute)
        }
    };
    let short_date = if us {
        format!("{:02}/{:02}/{}", c.month, c.day, c.year)
    } else {
        format!("{:02}/{:02}/{}", c.day, c.month, c.year)
    };
    let long_date = if us {
        format!("{} {}, {}", MONTHS[c.month as usize - 1], c.day, c.year)
    } else {
        format!("{} {} {}", c.day, MONTHS[c.month as usize - 1], c.year)
    };
    match format {
        "t" => clock(false),
        "T" => clock(true),
        "d" => short_date,
        "s" => format!("{short_date}, {}", clock(false)),
        "S" => format!("{short_date}, {}", clock(true)),
        "D" => long_date,
        "F" => format!("{}, {long_date} {}", DAYS[c.weekday as usize], clock(false)),
        "R" => relative(unix - now),
        _ => format!("{long_date} {}", clock(false)),
    }
}

/// "in 2 hours", "3 days ago": how far `seconds` is from now.
pub fn relative(seconds: i64) -> String {
    let future = seconds > 0;
    let s = seconds.abs();
    let (n, unit) = if s < 45 {
        return if future { "in a few seconds".into() } else { "a few seconds ago".into() };
    } else if s < 90 {
        (1, "minute")
    } else if s < 45 * 60 {
        ((s + 30) / 60, "minute")
    } else if s < 90 * 60 {
        (1, "hour")
    } else if s < 22 * 3600 {
        ((s + 1800) / 3600, "hour")
    } else if s < 36 * 3600 {
        (1, "day")
    } else if s < 26 * 86_400 {
        ((s + 43_200) / 86_400, "day")
    } else if s < 45 * 86_400 {
        (1, "month")
    } else if s < 320 * 86_400 {
        ((s + 15 * 86_400) / (30 * 86_400), "month")
    } else {
        ((s + 182 * 86_400) / (365 * 86_400), "year")
    };
    let words = if n == 1 {
        match unit {
            "hour" => "an hour".to_owned(),
            other => format!("a {other}"),
        }
    } else {
        format!("{n} {unit}s")
    };
    if future { format!("in {words}") } else { format!("{words} ago") }
}

// ---- Reading what a person typed.

fn ws(c: char) -> bool {
    c == ' ' || c == '\t'
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn at_char(s: &[char], i: usize) -> Option<char> {
    s.get(i).copied()
}

fn digit(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_digit())
}

/// Up to `max` digits from `i`, at least `min`: how many.
fn digits(s: &[char], i: usize, min: usize, max: usize) -> Option<usize> {
    let mut n = 0;
    while n < max && digit(at_char(s, i + n)) {
        n += 1;
    }
    (n >= min).then_some(n)
}

fn number(s: &[char], i: usize, n: usize) -> i64 {
    s[i..i + n].iter().collect::<String>().parse().unwrap_or(0)
}

/// A time of day as written.
#[derive(Clone, Copy, Debug)]
struct Clock {
    hours: i64,
    minutes: i64,
    /// `Some(true)` for PM.
    meridiem: Option<bool>,
}

/// BetterDiscord's time: `5:30`, `5 pm`, `5:30pm`; not `17` alone, not inside a word.
fn time_at(s: &[char], i: usize, prev: Option<char>) -> Option<(usize, Clock)> {
    if prev.is_some_and(|p| word(p) || p == '.' || p == ':') {
        return None;
    }
    let h = digits(s, i, 1, 2)?;
    let hours = number(s, i, h);
    let mut k = i + h;
    let mut minutes = None;
    if at_char(s, k) == Some(':') && digits(s, k + 1, 2, 2).is_some() {
        let after = at_char(s, k + 3);
        let seconds_follow = after == Some(':') && digit(at_char(s, k + 4));
        if !digit(after) && !seconds_follow {
            minutes = Some(number(s, k + 1, 2));
            k += 3;
        }
    }
    let mut meridiem = None;
    let mut end = k;
    let mut q = k;
    let spaced = at_char(s, q).is_some_and(ws);
    if spaced {
        q += 1;
    }
    if let (Some(a), Some(m)) = (at_char(s, q), at_char(s, q + 1))
        && matches!(a, 'a' | 'A' | 'p' | 'P')
        && matches!(m, 'm' | 'M')
        && !at_char(s, q + 2).is_some_and(word)
    {
        // "5 am Mike" is a greeting, not a time.
        let mut r = q + 2;
        let greeting = spaced && a == 'a' && m == 'm' && at_char(s, r).is_some_and(ws) && {
            while at_char(s, r).is_some_and(ws) {
                r += 1;
            }
            at_char(s, r).is_some_and(|c| c.is_ascii_uppercase() || matches!(c, '\u{c4}' | '\u{d6}' | '\u{dc}'))
        };
        if !greeting {
            meridiem = Some(matches!(a, 'p' | 'P'));
            end = q + 2;
        }
    }
    if minutes.is_none() && meridiem.is_none() {
        return None;
    }
    Some((end, Clock { hours, minutes: minutes.unwrap_or(0), meridiem }))
}

/// A date as written: its parts and how many characters.
#[derive(Clone, Debug)]
struct Written {
    first: String,
    second: String,
    third: Option<String>,
}

fn sep(c: Option<char>) -> bool {
    matches!(c, Some('.') | Some('/') | Some('-'))
}

/// BetterDiscord's four date shapes, each tried in turn.
fn date_at(s: &[char], i: usize, prev: Option<char>) -> Option<(usize, Written)> {
    if prev.is_some_and(|p| word(p) || p == '.') {
        return None;
    }
    // (min, max) of each digit group; a trailing separator marks `17.11.`.
    const SHAPES: [(&[(usize, usize)], bool); 4] = [
        (&[(4, 4), (1, 2), (1, 2)], false),
        (&[(1, 2), (1, 2), (4, 4)], false),
        (&[(2, 2), (2, 2), (2, 2)], false),
        (&[(2, 2), (2, 2)], true),
    ];
    for (groups, trailing_dot) in SHAPES {
        let mut at = i;
        let mut parts: Vec<String> = Vec::new();
        let mut ok = true;
        for (index, (min, max)) in groups.iter().enumerate() {
            if index > 0 {
                let want_dot = trailing_dot;
                let c = at_char(s, at);
                if !(if want_dot { c == Some('.') } else { sep(c) }) {
                    ok = false;
                    break;
                }
                at += 1;
            }
            // Greedy, one shorter if the tail fails.
            let Some(n) = digits(s, at, *min, *max) else {
                ok = false;
                break;
            };
            parts.push(s[at..at + n].iter().collect());
            at += n;
        }
        if !ok {
            continue;
        }
        if trailing_dot {
            if at_char(s, at) != Some('.') {
                continue;
            }
            at += 1;
        }
        let next = at_char(s, at);
        if next.is_some_and(word) || (sep(next) && next != Some('-') && digit(at_char(s, at + 1))) {
            continue;
        }
        let third = parts.get(2).cloned();
        return Some((at, Written { first: parts[0].clone(), second: parts[1].clone(), third }));
    }
    None
}

const WORDS: &[(&str, Unit)] = &[
    ("seconds", Unit::Second), ("second", Unit::Second), ("secs", Unit::Second), ("sec", Unit::Second),
    ("minutes", Unit::Minute), ("minute", Unit::Minute), ("mins", Unit::Minute), ("min", Unit::Minute),
    ("hours", Unit::Hour), ("hour", Unit::Hour), ("hrs", Unit::Hour), ("hr", Unit::Hour),
    ("days", Unit::Day), ("day", Unit::Day),
    ("weeks", Unit::Week), ("week", Unit::Week), ("wks", Unit::Week), ("wk", Unit::Week),
    ("months", Unit::Month), ("month", Unit::Month), ("mos", Unit::Month), ("mo", Unit::Month),
    ("years", Unit::Year), ("year", Unit::Year), ("yrs", Unit::Year), ("yr", Unit::Year),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

fn matches_word(s: &[char], i: usize, word_text: &str) -> bool {
    let w: Vec<char> = word_text.chars().collect();
    !w.is_empty()
        && s.len() >= i + w.len()
        && s[i..i + w.len()].iter().zip(&w).all(|(a, b)| a.to_ascii_lowercase() == *b)
}

/// One part of a length of time: `5 min`, `2h`, `3 days`.
fn part_at(s: &[char], i: usize) -> Option<(usize, i64, Unit)> {
    let n = digits(s, i, 1, 12)?;
    let amount = number(s, i, n);
    let mut k = i + n;
    let mut spaces = k;
    while at_char(s, spaces).is_some_and(ws) {
        spaces += 1;
    }
    // The table lists each unit's longest word first, so "minutes" beats "min".
    for &(w, unit) in WORDS {
        if matches_word(s, spaces, w) && !at_char(s, spaces + w.len()).is_some_and(word) {
            return Some((spaces + w.len(), amount, unit));
        }
    }
    let unit = match at_char(s, k) {
        Some('s') => Unit::Second,
        Some('m') => Unit::Minute,
        Some('h') => Unit::Hour,
        Some('d') => Unit::Day,
        Some('w') => Unit::Week,
        Some('y') => Unit::Year,
        _ => return None,
    };
    k += 1;
    (!at_char(s, k).is_some_and(word)).then_some((k, amount, unit))
}

/// What may sit between two parts: a comma, "and", or spaces.
fn between(s: &[char], i: usize) -> Option<usize> {
    let mut k = i;
    while at_char(s, k).is_some_and(ws) {
        k += 1;
    }
    if at_char(s, k) == Some(',') {
        k += 1;
        while at_char(s, k).is_some_and(ws) {
            k += 1;
        }
        return Some(k);
    }
    if k > i {
        let mut a = k;
        if matches_word(s, a, "and") && at_char(s, a + 3).is_some_and(ws) {
            a += 3;
            while at_char(s, a).is_some_and(ws) {
                a += 1;
            }
            return Some(a);
        }
        return Some(k);
    }
    None
}

fn duration_at(s: &[char], i: usize) -> Option<(usize, Vec<(i64, Unit)>)> {
    let (mut end, amount, unit) = part_at(s, i)?;
    let mut parts = vec![(amount, unit)];
    while let Some(next) = between(s, end) {
        let Some((after, amount, unit)) = part_at(s, next) else { break };
        parts.push((amount, unit));
        end = after;
    }
    Some((end, parts))
}

fn ago_at(s: &[char], i: usize) -> Option<usize> {
    let mut k = i;
    if !at_char(s, k).is_some_and(ws) {
        return None;
    }
    while at_char(s, k).is_some_and(ws) {
        k += 1;
    }
    (matches_word(s, k, "ago") && !at_char(s, k + 3).is_some_and(word)).then_some(k + 3)
}

fn add_parts(now: i64, offset: i64, parts: &[(i64, Unit)], sign: i64) -> i64 {
    let mut unix = now;
    for (amount, unit) in parts {
        let amount = amount * sign;
        match unit {
            Unit::Second => unix += amount,
            Unit::Minute => unix += amount * 60,
            Unit::Hour => unix += amount * 3600,
            Unit::Day => unix += amount * 86_400,
            Unit::Week => unix += amount * 7 * 86_400,
            Unit::Month | Unit::Year => {
                let c = civil(unix, offset);
                let months = c.year * 12 + i64::from(c.month) - 1 + amount * if *unit == Unit::Year { 12 } else { 1 };
                let (year, month) = (months.div_euclid(12), months.rem_euclid(12) as u32 + 1);
                // January 31 plus a month is the last day of February.
                let day = c.day.min(days_in_month(year, month));
                unix = at(year, i64::from(month), i64::from(day), i64::from(c.hour), i64::from(c.minute), i64::from(c.second), offset);
            }
        }
    }
    unix
}

fn code(config: &Config, kind: Kind) -> &'static str {
    match (config.style, kind) {
        (Style::Short, Kind::Time) => "t",
        (Style::Short, Kind::Date) => "d",
        (Style::Short, Kind::DateTime) => "s",
        (Style::Long, Kind::Time) => "T",
        (Style::Long, Kind::Date) => "D",
        (Style::Long, Kind::DateTime) => "F",
        (Style::Relative, _) => "R",
    }
}

/// The moment a time of day names today (or tomorrow when `roll`), or None if
/// it isn't a real time.
fn time_unix(clock: Clock, config: &Config, date: Option<(i64, i64, i64)>, roll: bool) -> Option<i64> {
    let mut hours = clock.hours;
    if let Some(pm) = clock.meridiem {
        if !(1..=12).contains(&hours) {
            return None;
        }
        hours = hours % 12 + if pm { 12 } else { 0 };
    } else if hours > 24 || (hours == 24 && clock.minutes > 0) {
        return None;
    }
    if clock.minutes > 59 {
        return None;
    }
    let (y, m, d) = match date {
        Some(date) => date,
        None => {
            let c = civil(config.now, config.offset);
            (c.year, i64::from(c.month), i64::from(c.day))
        }
    };
    let mut unix = at(y, m, d, hours, clock.minutes, 0, config.offset);
    if roll && date.is_none() && unix < config.now {
        unix += 86_400;
    }
    Some(unix)
}

/// The day a written date names, or None when it isn't a real one or the
/// person turned yearless dates off.
fn date_ymd(written: &Written, config: &Config) -> Option<(i64, i64, i64)> {
    let this_year = civil(config.now, config.offset).year;
    let (a, b) = (written.first.parse::<i64>().ok()?, written.second.parse::<i64>().ok()?);
    let Some(third) = &written.third else {
        if !config.yearless {
            return None;
        }
        let (day, month) = if config.month_first { (b, a) } else { (a, b) };
        return valid_date(this_year, month, day).then_some((this_year, month, day));
    };
    let c = third.parse::<i64>().ok()?;
    let (year, month, day) = if written.first.len() == 4 {
        (a, b, c)
    } else {
        let (day, month) = if config.month_first { (b, a) } else { (a, b) };
        let year = if third.len() == 2 { c + if c + 2000 > this_year + 20 { 1900 } else { 2000 } } else { c };
        (year, month, day)
    };
    valid_date(year, month, day).then_some((year, month, day))
}

// ---- The two passes.

/// Vencord's: a time in backticks, `18:30` or `6:30 pm`, becomes a timestamp.
pub fn backticked(text: &str, config: &Config) -> String {
    let s: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == '`'
            && let Some((end, replacement)) = backtick_at(&s, i, config)
        {
            out.push_str(&replacement);
            i = end;
            continue;
        }
        out.push(s[i]);
        i += 1;
    }
    out
}

fn backtick_at(s: &[char], i: usize, config: &Config) -> Option<(usize, String)> {
    let h = digits(s, i + 1, 1, 2)?;
    let mut k = i + 1 + h;
    if at_char(s, k) != Some(':') || digits(s, k + 1, 2, 2).is_none() {
        return None;
    }
    let hours = number(s, i + 1, h);
    let minutes = number(s, k + 1, 2);
    k += 3;
    if at_char(s, k) == Some(' ') {
        k += 1;
    }
    let mut meridiem = None;
    if let (Some(a), Some('m' | 'M')) = (at_char(s, k), at_char(s, k + 1))
        && matches!(a, 'a' | 'A' | 'p' | 'P')
    {
        meridiem = Some(matches!(a, 'p' | 'P'));
        k += 2;
    }
    if at_char(s, k) != Some('`') {
        return None;
    }
    let end = k + 1;
    let clock = Clock { hours, minutes, meridiem };
    // Not a real time: the backticks stay as typed.
    let unix = time_unix(clock, config, None, config.roll)?;
    Some((end, markdown(unix, code(config, Kind::Time))))
}

/// A piece of the text that is left as typed: code, a link, a URL, a mention.
fn skipped(s: &[char], i: usize) -> Option<usize> {
    let c = s[i];
    let find = |from: usize, stop: &dyn Fn(char) -> bool, want: char| -> Option<usize> {
        let mut k = from;
        while k < s.len() {
            if s[k] == want {
                return Some(k);
            }
            if stop(s[k]) {
                return None;
            }
            k += 1;
        }
        None
    };
    match c {
        '`' => {
            if s.get(i + 1) == Some(&'`') && s.get(i + 2) == Some(&'`') {
                let mut k = i + 3;
                while k + 2 < s.len() {
                    if s[k] == '`' && s[k + 1] == '`' && s[k + 2] == '`' {
                        return Some(k + 3);
                    }
                    k += 1;
                }
            }
            find(i + 1, &|c| c == '\n', '`').map(|k| k + 1)
        }
        '[' => {
            let close = find(i + 1, &|c| c == '\n', ']')?;
            if s.get(close + 1) != Some(&'(') {
                return None;
            }
            let mut k = close + 2;
            while k < s.len() && s[k] != ')' && !s[k].is_whitespace() {
                k += 1;
            }
            (s.get(k) == Some(&')')).then_some(k + 1)
        }
        '<' => {
            let mut k = i + 1;
            while k < s.len() && !s[k].is_whitespace() && s[k] != '<' && s[k] != '>' {
                k += 1;
            }
            (k > i + 1 && s.get(k) == Some(&'>')).then_some(k + 1)
        }
        'h' | 'H' => {
            let rest: String = s[i..s.len().min(i + 8)].iter().collect::<String>().to_lowercase();
            if rest.starts_with("http://") || rest.starts_with("https://") {
                let mut k = i;
                while k < s.len() && !s[k].is_whitespace() {
                    k += 1;
                }
                Some(k)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// The shorthand that starts at `i`, as the length it takes and what it becomes.
/// `None` leaves the text alone.
fn shorthand_at(s: &[char], i: usize, prev: Option<char>, config: &Config) -> Option<(usize, String)> {
    let combos = config.times && config.dates;
    if combos {
        if let Some((t_end, clock)) = time_at(s, i, prev)
            && at_char(s, t_end).is_some_and(ws)
        {
            let mut d = t_end;
            while at_char(s, d).is_some_and(ws) {
                d += 1;
            }
            if let Some((end, written)) = date_at(s, d, Some(' ')) {
                return Some((end - i, convert_both(clock, &written, config, s, i, end)));
            }
        }
        if let Some((d_end, written)) = date_at(s, i, prev)
            && at_char(s, d_end).is_some_and(ws)
        {
            let mut t = d_end;
            while at_char(s, t).is_some_and(ws) {
                t += 1;
            }
            if let Some((end, clock)) = time_at(s, t, Some(' ')) {
                return Some((end - i, convert_both(clock, &written, config, s, i, end)));
            }
        }
    }
    if config.times
        && let Some((end, clock)) = time_at(s, i, prev)
    {
        let text: String = s[i..end].iter().collect();
        let replaced = time_unix(clock, config, None, config.roll)
            .map(|unix| markdown(unix, code(config, Kind::Time)))
            .unwrap_or(text);
        return Some((end - i, replaced));
    }
    if config.dates
        && let Some((end, written)) = date_at(s, i, prev)
    {
        let text: String = s[i..end].iter().collect();
        let replaced = date_ymd(&written, config)
            .map(|(y, m, d)| markdown(at(y, m, d, 0, 0, 0, config.offset), code(config, Kind::Date)))
            .unwrap_or(text);
        return Some((end - i, replaced));
    }
    if config.relative && !prev.is_some_and(word) {
        if matches_word(s, i, "in") && at_char(s, i + 2).is_some_and(ws) {
            let mut k = i + 2;
            while at_char(s, k).is_some_and(ws) {
                k += 1;
            }
            if let Some((end, parts)) = duration_at(s, k) {
                if ago_at(s, end).is_some() {
                    // "in 5 min ago" is nobody's timestamp: leave all of it.
                    let stop = ago_at(s, end).unwrap_or(end);
                    return Some((stop - i, s[i..stop].iter().collect()));
                }
                let unix = add_parts(config.now, config.offset, &parts, 1);
                return Some((end - i, markdown(unix, "R")));
            }
        } else if digit(at_char(s, i))
            && let Some((end, parts)) = duration_at(s, i)
            && let Some(stop) = ago_at(s, end)
        {
            let unix = add_parts(config.now, config.offset, &parts, -1);
            return Some((stop - i, markdown(unix, "R")));
        }
    }
    None
}

fn convert_both(clock: Clock, written: &Written, config: &Config, s: &[char], from: usize, to: usize) -> String {
    let text: String = s[from..to].iter().collect();
    let Some(day) = date_ymd(written, config) else { return text };
    match time_unix(clock, config, Some(day), false) {
        Some(unix) => markdown(unix, code(config, Kind::DateTime)),
        None => text,
    }
}

/// BetterDiscord's: times, dates and relative times typed plainly. Code, links,
/// URLs and mentions go as written, and a backslash in front of a time keeps it.
pub fn plain(text: &str, config: &Config) -> String {
    let s: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < s.len() {
        if let Some(end) = skipped(&s, i) {
            out.extend(&s[i..end]);
            i = end;
            continue;
        }
        if s[i] == '\\'
            && let Some((len, _)) = shorthand_at(&s, i + 1, Some('\\'), config)
        {
            out.extend(&s[i + 1..i + 1 + len]);
            i += 1 + len;
            continue;
        }
        let prev = if i == 0 { None } else { Some(s[i - 1]) };
        if let Some((len, replacement)) = shorthand_at(&s, i, prev, config) {
            out.push_str(&replacement);
            i += len.max(1);
            continue;
        }
        out.push(s[i]);
        i += 1;
    }
    out
}

/// A message with each `<t:N:F>` in it spelled out as Discord would show it.
pub fn spelled_out(text: &str, offset: i64, now: i64, us: bool) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("<t:") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 3..];
        let Some(close) = after.find('>') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let (number, format) = after[..close].split_once(':').unwrap_or((&after[..close], "f"));
        match number.parse::<i64>() {
            Ok(unix) => out.push_str(&example(unix, format, offset, now, us)),
            Err(_) => out.push_str(&rest[start..start + 3 + close + 1]),
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

// ---- The picker's two fields.

/// A time as the picker's field takes it: `18:30`, `18:30:15`, `6:30 pm`, `6pm`.
pub fn parse_clock(text: &str) -> Option<(i64, i64, i64)> {
    let s: Vec<char> = text.trim().chars().collect();
    let h = digits(&s, 0, 1, 2)?;
    let hours = number(&s, 0, h);
    let mut k = h;
    let (mut minutes, mut seconds) = (0, 0);
    let has_minutes = at_char(&s, k) == Some(':');
    if has_minutes {
        digits(&s, k + 1, 2, 2)?;
        minutes = number(&s, k + 1, 2);
        k += 3;
        if at_char(&s, k) == Some(':') {
            digits(&s, k + 1, 2, 2)?;
            seconds = number(&s, k + 1, 2);
            k += 3;
        }
    }
    while at_char(&s, k).is_some_and(ws) {
        k += 1;
    }
    let rest: String = s[k..].iter().collect::<String>().to_lowercase();
    let pm = match rest.as_str() {
        "" => None,
        "am" => Some(false),
        "pm" => Some(true),
        _ => return None,
    };
    if minutes > 59 || seconds > 59 {
        return None;
    }
    let hours = match pm {
        Some(pm) => {
            if !(1..=12).contains(&hours) {
                return None;
            }
            hours % 12 + if pm { 12 } else { 0 }
        }
        None if !has_minutes || hours > 23 => return None,
        None => hours,
    };
    Some((hours, minutes, seconds))
}

/// A date as the picker's field takes it: `2026-12-24`, or day first / month first by the setting.
pub fn parse_day(text: &str, month_first: bool) -> Option<(i64, i64, i64)> {
    let s: Vec<char> = text.trim().chars().collect();
    let (end, written) = date_at(&s, 0, None)?;
    if end != s.len() {
        return None;
    }
    let third = written.third.as_ref()?;
    let (a, b, c) = (written.first.parse::<i64>().ok()?, written.second.parse::<i64>().ok()?, third.parse::<i64>().ok()?);
    let (year, month, day) = if written.first.len() == 4 {
        (a, b, c)
    } else if month_first {
        (c, a, b)
    } else {
        (c, b, a)
    };
    let year = if third.len() == 2 && written.first.len() != 4 { year + 2000 } else { year };
    valid_date(year, month, day).then_some((year, month, day))
}

pub fn day_text(c: &Civil) -> String {
    format!("{:04}-{:02}-{:02}", c.year, c.month, c.day)
}

pub fn clock_text(c: &Civil) -> String {
    format!("{:02}:{:02}", c.hour, c.minute)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-01-01 00:00 UTC, as a computer an hour east of it.
    fn config() -> Config {
        Config { offset: 60, now: 1_767_225_600, ..Config::default() }
    }

    fn t(text: &str) -> String {
        plain(text, &config())
    }

    #[test]
    fn the_calendar_round_trips() {
        let c = civil(1_767_225_600, 60);
        assert_eq!((c.year, c.month, c.day, c.hour, c.minute, c.weekday), (2026, 1, 1, 1, 0, 4));
        assert_eq!(at(2026, 1, 1, 1, 0, 0, 60), 1_767_225_600);
        assert_eq!(civil(at(2024, 2, 29, 23, 59, 59, -300), -300).day, 29);
        assert_eq!(at(2026, 1, 1, 24, 0, 0, 0), at(2026, 1, 2, 0, 0, 0, 0));
    }

    #[test]
    fn vencords_backticks() {
        let cfg = config();
        // 18:30 an hour east of UTC: 17:30 UTC on 2026-01-01.
        assert_eq!(backticked("see you `18:30`!", &cfg), "see you <t:1767288600:t>!");
        assert_eq!(backticked("`6:30 PM` `6:30pm`", &cfg), "<t:1767288600:t> <t:1767288600:t>");
        assert_eq!(backticked("`12:00 AM`", &cfg), format!("<t:{}:t>", at(2026, 1, 1, 0, 0, 0, 60)));
        assert_eq!(backticked("`24:00`", &cfg), format!("<t:{}:t>", at(2026, 1, 2, 0, 0, 0, 60)));
        // Not times: left with their backticks.
        for kept in ["`0:13PM`", "`25:00`", "`24:30`", "`12:60`", "`1:2`", "12:00"] {
            assert_eq!(backticked(kept, &cfg), kept);
        }
    }

    #[test]
    fn a_passed_time_rolls_to_tomorrow_only_when_asked() {
        let mut cfg = Config { offset: 0, now: at(2026, 1, 1, 12, 0, 0, 0), ..Config::default() };
        assert_eq!(backticked("`09:00`", &cfg), format!("<t:{}:t>", at(2026, 1, 1, 9, 0, 0, 0)));
        cfg.roll = true;
        assert_eq!(backticked("`09:00`", &cfg), format!("<t:{}:t>", at(2026, 1, 2, 9, 0, 0, 0)));
        assert_eq!(backticked("`15:00`", &cfg), format!("<t:{}:t>", at(2026, 1, 1, 15, 0, 0, 0)));
    }

    #[test]
    fn plain_times() {
        let hour = |h: i64, m: i64| at(2026, 1, 1, h, m, 0, 60);
        assert_eq!(t("meet at 17:30 ok"), format!("meet at <t:{}:t> ok", hour(17, 30)));
        assert_eq!(t("at 5pm"), format!("at <t:{}:t>", hour(17, 0)));
        assert_eq!(t("at 5 PM."), format!("at <t:{}:t>.", hour(17, 0)));
        assert_eq!(t("5:30 pm"), format!("<t:{}:t>", hour(17, 30)));
        assert_eq!(t("12am"), format!("<t:{}:t>", hour(0, 0)));
        // Left alone: no minutes or meridiem, in a word, seconds, impossible.
        for kept in ["17", "I have 5 cats", "v1.17:30", "17:30:45", "25:00", "13pm", "0am", "5 am Mike"] {
            assert_eq!(t(kept), kept, "{kept}");
        }
    }

    #[test]
    fn plain_dates() {
        let day = |y, m, d| at(y, m, d, 0, 0, 0, 60);
        assert_eq!(t("on 2003-11-17."), format!("on <t:{}:d>.", day(2003, 11, 17)));
        assert_eq!(t("17.11.2003"), format!("<t:{}:d>", day(2003, 11, 17)));
        assert_eq!(t("17/11/03"), format!("<t:{}:d>", day(2003, 11, 17)));
        assert_eq!(t("17.11."), format!("<t:{}:d>", day(2026, 11, 17)));
        for kept in ["31.02.2003", "v1.2.3", "2003-13-01", "1.2.3.4", "2003-11-171"] {
            assert_eq!(t(kept), kept, "{kept}");
        }
        let month_first = Config { month_first: true, ..config() };
        assert_eq!(plain("11/17/2003", &month_first), format!("<t:{}:d>", day(2003, 11, 17)));
        let no_year = Config { yearless: false, ..config() };
        assert_eq!(plain("17.11.", &no_year), "17.11.");
    }

    #[test]
    fn a_date_and_a_time_together() {
        let moment = at(2003, 11, 17, 17, 30, 0, 60);
        assert_eq!(t("2003-11-17 17:30"), format!("<t:{moment}:s>"));
        assert_eq!(t("17:30 17.11.2003"), format!("<t:{moment}:s>"));
        assert_eq!(t("17.11.2003 5:30pm"), format!("<t:{moment}:s>"));
        let long = Config { style: Style::Long, ..config() };
        assert_eq!(plain("2003-11-17 17:30", &long), format!("<t:{moment}:F>"));
        assert_eq!(plain("17:30", &long), format!("<t:{}:T>", at(2026, 1, 1, 17, 30, 0, 60)));
        let relative = Config { style: Style::Relative, ..config() };
        assert_eq!(plain("17:30", &relative), format!("<t:{}:R>", at(2026, 1, 1, 17, 30, 0, 60)));
    }

    #[test]
    fn relative_times() {
        let now = config().now;
        assert_eq!(t("in 5 min"), format!("<t:{}:R>", now + 300));
        assert_eq!(t("in 2h"), format!("<t:{}:R>", now + 7200));
        assert_eq!(t("in 1h 30m."), format!("<t:{}:R>.", now + 5400));
        assert_eq!(t("in 1 hour and 30 minutes"), format!("<t:{}:R>", now + 5400));
        assert_eq!(t("3 days ago"), format!("<t:{}:R>", now - 3 * 86_400));
        assert_eq!(t("2 days, 3 hours ago"), format!("<t:{}:R>", now - 2 * 86_400 - 3 * 3600));
        assert_eq!(t("in 2 WEEKS"), format!("<t:{}:R>", now + 14 * 86_400));
        assert_eq!(t("in 5 min ago"), "in 5 min ago");
        for kept in ["5 minutes", "in a bit", "in 5 minutesx", "he went in 5th"] {
            assert_eq!(t(kept), kept, "{kept}");
        }
        // A month from January 31st is the last day of February.
        let jan31 = Config { now: at(2026, 1, 31, 12, 0, 0, 60), ..config() };
        assert_eq!(plain("in 1 month", &jan31), format!("<t:{}:R>", at(2026, 2, 28, 12, 0, 0, 60)));
    }

    #[test]
    fn code_links_mentions_and_backslashes_are_left() {
        let moment = at(2026, 1, 1, 17, 30, 0, 60);
        assert_eq!(t("`17:30` and 17:30"), format!("`17:30` and <t:{moment}:t>"));
        assert_eq!(t("```\n17:30\n```"), "```\n17:30\n```");
        assert_eq!(t("[17:30](https://x.y/17:30) https://x.y/a?t=17:30"), "[17:30](https://x.y/17:30) https://x.y/a?t=17:30");
        assert_eq!(t("<@123> <t:17:30>"), "<@123> <t:17:30>");
        assert_eq!(t("\\17:30 vs 17:30"), format!("17:30 vs <t:{moment}:t>"));
        assert_eq!(t("a \\word"), "a \\word");
    }

    #[test]
    fn the_pickers_fields() {
        assert_eq!(parse_clock("18:30"), Some((18, 30, 0)));
        assert_eq!(parse_clock(" 6:30 pm "), Some((18, 30, 0)));
        assert_eq!(parse_clock("6pm"), Some((18, 0, 0)));
        assert_eq!(parse_clock("12:00:15 AM"), Some((0, 0, 15)));
        for bad in ["", "18", "25:00", "13:00 pm", "12:61", "noon"] {
            assert_eq!(parse_clock(bad), None, "{bad}");
        }
        assert_eq!(parse_day("2026-12-24", false), Some((2026, 12, 24)));
        assert_eq!(parse_day("24.12.2026", false), Some((2026, 12, 24)));
        assert_eq!(parse_day("12/24/2026", true), Some((2026, 12, 24)));
        assert_eq!(parse_day("2026-02-30", false), None);
        assert_eq!(parse_day("tomorrow", false), None);
    }

    #[test]
    fn formats_read_like_discords() {
        let unix = at(2026, 11, 29, 14, 5, 9, 0);
        assert_eq!(example(unix, "t", 0, unix, false), "14:05");
        assert_eq!(example(unix, "T", 0, unix, false), "14:05:09");
        assert_eq!(example(unix, "d", 0, unix, false), "29/11/2026");
        assert_eq!(example(unix, "D", 0, unix, true), "November 29, 2026");
        assert_eq!(example(unix, "f", 0, unix, false), "29 November 2026 14:05");
        assert_eq!(example(unix, "F", 0, unix, true), "Sunday, November 29, 2026 2:05 PM");
        assert_eq!(example(unix, "s", 0, unix, false), "29/11/2026, 14:05");
        assert_eq!(example(unix, "S", 0, unix, true), "11/29/2026, 2:05:09 PM");
        assert_eq!(example(unix + 7200, "R", 0, unix, false), "in 2 hours");
        assert_eq!(example(unix - 3 * 86_400, "R", 0, unix, false), "3 days ago");
        assert_eq!(markdown(5, "f"), "<t:5:f>");
        assert_eq!(spelled_out(&format!("at <t:{unix}:t>, <t:{unix}:D>"), 0, unix, false), "at 14:05, 29 November 2026");
        assert_eq!(spelled_out("<t:x:t> <t:1", 0, 0, false), "<t:x:t> <t:1");
    }
}
