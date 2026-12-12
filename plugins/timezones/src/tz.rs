//! Time zones without a time zone library: each IANA zone's POSIX TZ rule (the
//! one its tzdata file ends with, which is the rule in force now), worked out
//! for any moment, and dates and clock times written out.

use crate::zones::{RULES, ZONES};

/// When a summer time starts or ends, in a year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Day {
    /// `Jn`: day 1 to 365, February 29 never counted.
    Julian(u16),
    /// `n`: day 0 to 365, February 29 counted.
    Zero(u16),
    /// `Mm.w.d`: month, week 1 to 5 (5 the last), weekday 0 (Sunday) to 6.
    Month(u8, u8, u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Summer {
    name: String,
    /// Seconds east of UTC.
    offset: i32,
    start: (Day, i32),
    end: (Day, i32),
}

/// A zone's rule, read from its POSIX TZ string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    name: String,
    /// Seconds east of UTC.
    offset: i32,
    summer: Option<Summer>,
}

/// What a zone says at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    /// Seconds east of UTC.
    pub offset: i32,
    /// Its short name, such as `CET` or `UTC+3`.
    pub short: String,
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.peek() == Some(byte) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn name(&mut self) -> Option<String> {
        if self.eat(b'<') {
            let start = self.at;
            while self.peek()? != b'>' {
                self.at += 1;
            }
            let name = std::str::from_utf8(&self.text[start..self.at]).ok()?.to_owned();
            self.at += 1;
            return Some(name);
        }
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_alphabetic()) {
            self.at += 1;
        }
        (self.at - start >= 3).then(|| String::from_utf8_lossy(&self.text[start..self.at]).into_owned())
    }

    fn number(&mut self) -> Option<i32> {
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at]).ok()?.parse().ok()
    }

    /// `[+-]hh[:mm[:ss]]` as seconds, the sign as written.
    fn time(&mut self) -> Option<i32> {
        let sign = if self.eat(b'-') {
            -1
        } else {
            self.eat(b'+');
            1
        };
        let mut seconds = self.number()? * 3600;
        if self.eat(b':') {
            seconds += self.number()? * 60;
            if self.eat(b':') {
                seconds += self.number()?;
            }
        }
        Some(sign * seconds)
    }

    fn day(&mut self) -> Option<(Day, i32)> {
        let day = if self.eat(b'J') {
            Day::Julian(self.number()?.clamp(1, 365) as u16)
        } else if self.eat(b'M') {
            let month = self.number()?;
            self.eat(b'.').then_some(())?;
            let week = self.number()?;
            self.eat(b'.').then_some(())?;
            let weekday = self.number()?;
            Day::Month(month.clamp(1, 12) as u8, week.clamp(1, 5) as u8, weekday.clamp(0, 6) as u8)
        } else {
            Day::Zero(self.number()?.clamp(0, 365) as u16)
        };
        let time = if self.eat(b'/') { self.time()? } else { 7200 };
        Some((day, time))
    }
}

impl Rule {
    /// Reads a POSIX TZ string such as `CET-1CEST,M3.5.0,M10.5.0/3`.
    pub fn parse(text: &str) -> Option<Rule> {
        let mut reader = Reader { text: text.as_bytes(), at: 0 };
        let name = reader.name()?;
        // POSIX writes the offset west of UTC.
        let offset = -reader.time()?;
        if reader.peek().is_none() {
            return Some(Rule { name, offset, summer: None });
        }
        let summer_name = reader.name()?;
        let summer_offset = match reader.peek() {
            Some(b',') | None => offset + 3600,
            _ => -reader.time()?,
        };
        let (start, end) = if reader.eat(b',') {
            let start = reader.day()?;
            reader.eat(b',').then_some(())?;
            (start, reader.day()?)
        } else {
            // The US rule, POSIX's default.
            ((Day::Month(3, 2, 0), 7200), (Day::Month(11, 1, 0), 7200))
        };
        Some(Rule {
            name,
            offset,
            summer: Some(Summer {
                name: summer_name,
                offset: summer_offset,
                start,
                end,
            }),
        })
    }

    /// What the zone says at `utc`, in Unix seconds.
    pub fn at(&self, utc: i64) -> Local {
        let (offset, name) = match &self.summer {
            Some(summer) if summer.covers(self.offset, utc) => (summer.offset, summer.name.as_str()),
            _ => (self.offset, self.name.as_str()),
        };
        Local {
            offset,
            short: short_name(name, offset),
        }
    }
}

impl Summer {
    fn covers(&self, standard: i32, utc: i64) -> bool {
        let year = civil(utc + i64::from(standard)).0;
        let start = day_of(year, self.start.0) * 86_400 + i64::from(self.start.1) - i64::from(standard);
        let end = day_of(year, self.end.0) * 86_400 + i64::from(self.end.1) - i64::from(self.offset);
        if start < end {
            start <= utc && utc < end
        } else {
            !(end <= utc && utc < start)
        }
    }
}

/// `+03` or `-0330` as `UTC+3` or `UTC-3:30`; a real name stays.
fn short_name(name: &str, offset: i32) -> String {
    if name.starts_with(['+', '-']) || name.bytes().all(|byte| byte.is_ascii_digit()) {
        return utc_offset(offset);
    }
    name.to_owned()
}

/// An offset as `UTC`, `UTC+1` or `UTC-9:30`.
pub fn utc_offset(seconds: i32) -> String {
    if seconds == 0 {
        return "UTC".to_owned();
    }
    let sign = if seconds < 0 { '-' } else { '+' };
    let minutes = seconds.abs() / 60;
    if minutes % 60 == 0 {
        format!("UTC{sign}{}", minutes / 60)
    } else {
        format!("UTC{sign}{}:{:02}", minutes / 60, minutes % 60)
    }
}

fn leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn month_days(year: i64, month: u32) -> u32 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days since 1970-01-01 of a date (Howard Hinnant's days-from-civil).
pub fn days_from(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (i64::from(month) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The day a rule names in `year`, as days since 1970-01-01.
fn day_of(year: i64, day: Day) -> i64 {
    let first = days_from(year, 1, 1);
    match day {
        Day::Julian(n) => first + i64::from(n) - 1 + i64::from(leap(year) && n >= 60),
        Day::Zero(n) => first + i64::from(n),
        Day::Month(month, week, weekday) => {
            let start = days_from(year, u32::from(month), 1);
            let first_weekday = (start + 4).rem_euclid(7);
            let mut date = 1 + (i64::from(weekday) - first_weekday).rem_euclid(7) + (i64::from(week) - 1) * 7;
            let last = i64::from(month_days(year, u32::from(month)));
            while date > last {
                date -= 7;
            }
            start + date - 1
        }
    }
}

/// A moment in Unix seconds as its date and time: year, month, day, hour,
/// minute, second and weekday (0 is Sunday).
pub fn civil(seconds: i64) -> (i64, u32, u32, u32, u32, u32, u32) {
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    let weekday = (days + 4).rem_euclid(7) as u32;
    (year, month, day, (rest / 3600) as u32, (rest % 3600 / 60) as u32, (rest % 60) as u32, weekday)
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December",
];
const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// How a clock time is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub twenty_four: bool,
    pub seconds: bool,
}

/// `14:03`, `2:03 PM`, with seconds when asked.
pub fn clock(seconds: i64, style: Style) -> String {
    let (_, _, _, hour, minute, second, _) = civil(seconds);
    let tail = if style.seconds { format!(":{second:02}") } else { String::new() };
    if style.twenty_four {
        format!("{hour:02}:{minute:02}{tail}")
    } else {
        let half = if hour < 12 { "AM" } else { "PM" };
        let twelve = match hour % 12 {
            0 => 12,
            other => other,
        };
        format!("{twelve}:{minute:02}{tail} {half}")
    }
}

/// `Tuesday 3 March 2026, 14:03`.
pub fn long(seconds: i64, style: Style) -> String {
    let (year, month, day, _, _, _, weekday) = civil(seconds);
    format!(
        "{} {day} {} {year}, {}",
        WEEKDAYS[weekday as usize],
        MONTHS[month as usize - 1],
        clock(seconds, style)
    )
}

/// A zone's index in [`ZONES`], by its exact name.
pub fn find(name: &str) -> Option<usize> {
    ZONES.binary_search_by(|(zone, _, _)| zone.cmp(&name)).ok()
}

/// The zone at an index, by name.
pub fn name(index: usize) -> &'static str {
    ZONES.get(index).map_or("UTC", |(name, _, _)| name)
}

/// What a zone says at a moment, by its index.
pub fn at(index: usize, utc: i64) -> Local {
    let rule = ZONES.get(index).and_then(|(_, rule, _)| RULES.get(usize::from(*rule)));
    match rule.and_then(|text| Rule::parse(text)) {
        Some(rule) => rule.at(utc),
        None => Local { offset: 0, short: "UTC".to_owned() },
    }
}

/// The picker's name for a zone: `Berlin`, `Argentina/Buenos Aires`, or for
/// `Etc/GMT+5` (which is five hours *behind* UTC) `UTC-5`.
pub fn city(index: usize) -> String {
    let name = name(index);
    if let Some(hours) = name.strip_prefix("Etc/GMT") {
        let hours: i32 = hours.parse().unwrap_or(0);
        return utc_offset(-hours * 3600);
    }
    match name.split_once('/') {
        Some((_, city)) => city.replace('_', " "),
        None => name.replace('_', " "),
    }
}

/// A picker region: its label and the zones in it, by index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub label: String,
    pub zones: Vec<usize>,
}

/// The picker's regions: each area of the zones it offers, a large one cut
/// into parts named by their first and last cities so no drop-down passes
/// 64 options, and UTC offsets on their own.
pub fn regions() -> Vec<Region> {
    let mut areas: Vec<(String, Vec<usize>)> = Vec::new();
    for (index, (name, _, offered)) in ZONES.iter().enumerate() {
        if !offered {
            continue;
        }
        let area = match name.split_once('/') {
            Some(("Etc", _)) | None => "UTC offsets".to_owned(),
            Some((area, _)) => area.to_owned(),
        };
        match areas.iter_mut().find(|(name, _)| *name == area) {
            Some((_, zones)) => zones.push(index),
            None => areas.push((area, vec![index])),
        }
    }
    let mut regions = Vec::new();
    for (area, mut zones) in areas {
        if area == "UTC offsets" {
            // From UTC-12 to UTC+14, UTC in its place.
            zones.sort_by_key(|index| at(*index, 0).offset);
            regions.push(Region { label: area, zones });
            continue;
        }
        zones.sort_by_key(|index| city(*index));
        let parts = zones.len().div_ceil(50);
        if parts <= 1 {
            regions.push(Region { label: area, zones });
            continue;
        }
        let size = zones.len().div_ceil(parts);
        for chunk in zones.chunks(size) {
            let first = city(chunk[0]);
            let last = city(chunk[chunk.len() - 1]);
            regions.push(Region {
                label: format!("{area} ({}–{})", initial(&first), initial(&last)),
                zones: chunk.to_vec(),
            });
        }
    }
    regions
}

fn initial(city: &str) -> String {
    city.chars().take(3).collect()
}

/// Zones whose name or city has every word of `query` in it, offered ones
/// first, at most `most`.
pub fn search(query: &str, most: usize) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(|word| word.to_lowercase().replace(' ', "_")).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(bool, usize)> = ZONES
        .iter()
        .enumerate()
        .filter(|(index, (name, _, _))| {
            let name = name.to_lowercase();
            let city = city(*index).to_lowercase();
            words.iter().all(|word| name.contains(word.as_str()) || city.contains(&word.replace('_', " ")))
        })
        .map(|(index, (_, _, offered))| (!offered, index))
        .collect();
    found.sort();
    found.into_iter().take(most).map(|(_, index)| index).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offset(zone: &str, utc: i64) -> i32 {
        at(find(zone).unwrap(), utc).offset / 60
    }

    #[test]
    fn rules_are_read() {
        let rule = Rule::parse("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
        assert_eq!(rule.offset, 3600);
        assert_eq!(rule.summer.as_ref().unwrap().offset, 7200);
        assert_eq!(Rule::parse("<+0530>-5:30").unwrap().offset, 5 * 3600 + 1800);
        assert_eq!(Rule::parse("<-02>2<-01>,M3.5.0/-1,M10.5.0/0").unwrap().summer.unwrap().start.1, -3600);
        assert!(Rule::parse("").is_none());
        assert!(Rule::parse("<+03").is_none());
    }

    #[test]
    fn summer_time_starts_and_ends_at_the_right_second() {
        // 2026-03-29 01:00 UTC Europe goes to summer time.
        let europe = days_from(2026, 3, 29) * 86_400 + 3600;
        assert_eq!(offset("Europe/Berlin", europe - 1), 60);
        assert_eq!(offset("Europe/Berlin", europe), 120);
        assert_eq!(offset("Europe/London", europe), 60);
        // 2026-03-08 07:00 UTC, 02:00 in New York.
        let us = days_from(2026, 3, 8) * 86_400 + 7 * 3600;
        assert_eq!(offset("America/New_York", us - 1), -300);
        assert_eq!(offset("America/New_York", us), -240);
        // Sydney is on summer time in January and not in July.
        assert_eq!(offset("Australia/Sydney", days_from(2026, 1, 15) * 86_400), 660);
        assert_eq!(offset("Australia/Sydney", days_from(2026, 7, 15) * 86_400), 600);
        assert_eq!(offset("Asia/Kolkata", 0), 330);
        assert_eq!(offset("Etc/GMT+5", 0), -300);
        assert_eq!(at(find("Asia/Dubai").unwrap(), 0).short, "UTC+4");
        assert_eq!(at(find("Europe/Berlin").unwrap(), europe).short, "CEST");
    }

    #[test]
    fn dates_and_clocks() {
        let moment = days_from(2026, 3, 3) * 86_400 + 14 * 3600 + 3 * 60 + 9;
        assert_eq!(civil(moment), (2026, 3, 3, 14, 3, 9, 2));
        assert_eq!(clock(moment, Style { twenty_four: true, seconds: false }), "14:03");
        assert_eq!(clock(moment, Style { twenty_four: false, seconds: true }), "2:03:09 PM");
        assert_eq!(clock(days_from(2026, 1, 1) * 86_400, Style::default()), "12:00 AM");
        assert_eq!(long(moment, Style { twenty_four: true, seconds: false }), "Tuesday 3 March 2026, 14:03");
    }

    #[test]
    fn the_picker_has_no_drop_down_past_64() {
        let regions = regions();
        assert!(regions.iter().all(|region| region.zones.len() <= 64 && region.label.chars().count() <= 64));
        assert!(regions.iter().any(|region| region.label.starts_with("America (")));
        let offsets = regions.iter().find(|region| region.label == "UTC offsets").unwrap();
        assert_eq!(city(offsets.zones[0]), "UTC-12");
        assert_eq!(city(find("America/Argentina/Buenos_Aires").unwrap()), "Argentina/Buenos Aires");
        let berlin = search("berlin", 8);
        assert_eq!(name(berlin[0]), "Europe/Berlin");
        assert!(search("new york", 8).iter().any(|index| name(*index) == "America/New_York"));
        assert!(search("  ", 8).is_empty());
    }
}
