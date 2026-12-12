//! Dates: Discord's ISO timestamps (what Equicord's log files hold) and the
//! local `YYYY-MM-DD HH:MM` the log window shows.

/// A calendar date and clock time, UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub milli: u32,
}

/// Howard Hinnant's civil-from-days.
pub fn civil(ms: u64) -> Civil {
    let secs = ms / 1000;
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    Civil { year, month, day, hour: (rest / 3600) as u32, minute: (rest % 3600 / 60) as u32, second: (rest % 60) as u32, milli: (ms % 1000) as u32 }
}

/// Days since 1970-01-01 of a calendar date (Hinnant's days-from-civil).
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = i64::from(if month > 2 { month - 3 } else { month + 9 });
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `2026-01-01T00:00:00.000Z`, as JavaScript's `toISOString` writes it.
pub fn iso(ms: u64) -> String {
    let c = civil(ms);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z", c.year, c.month, c.day, c.hour, c.minute, c.second, c.milli)
}

/// Unix milliseconds of an ISO 8601 timestamp (`2026-01-01`, a date and a
/// time with or without fractions, `Z` or a `+hh:mm` offset), or of a
/// `YYYY/MM/DD` date. `None` for anything else or before 1970.
pub fn parse_iso(text: &str) -> Option<u64> {
    let text = text.trim();
    let (date, time) = match text.split_once(['T', ' ']) {
        Some((date, time)) => (date, Some(time)),
        None => (text, None),
    };
    let mut parts = date.split(['-', '/']);
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next().map_or(Some(1), |m| m.parse().ok())?;
    let day: u32 = parts.next().map_or(Some(1), |d| d.parse().ok())?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) || year < 1970 {
        return None;
    }
    let mut seconds = days_from_civil(year, month, day) * 86_400;
    let mut milli = 0;
    if let Some(time) = time {
        let (clock, offset) = match time.find(['Z', 'z', '+']).or_else(|| time.rfind('-')) {
            Some(at) => (&time[..at], &time[at..]),
            None => (time, ""),
        };
        let (clock, fraction) = clock.split_once('.').unwrap_or((clock, ""));
        let mut hms = clock.split(':');
        let hour: i64 = hms.next()?.parse().ok()?;
        let minute: i64 = hms.next().map_or(Some(0), |m| m.parse().ok())?;
        let second: i64 = hms.next().map_or(Some(0), |s| s.parse().ok())?;
        if hour > 24 || minute > 59 || second > 60 {
            return None;
        }
        seconds += hour * 3600 + minute * 60 + second;
        if !fraction.is_empty() {
            let digits: String = fraction.chars().take(3).collect();
            milli = digits.parse::<i64>().ok()? * 10_i64.pow(3 - digits.len() as u32);
        }
        if let Some(sign) = offset.chars().next().filter(|c| *c == '+' || *c == '-') {
            let (h, m) = offset[1..].split_once(':').unwrap_or((&offset[1..], "0"));
            let shift = h.parse::<i64>().ok()? * 3600 + m.parse::<i64>().ok()? * 60;
            seconds -= if sign == '+' { shift } else { -shift };
        }
    }
    u64::try_from(seconds * 1000 + milli).ok()
}

/// `YYYY-MM-DD HH:MM` at `offset_minutes` east of UTC.
pub fn local_text(ms: u64, offset_minutes: i64) -> String {
    let shifted = (ms as i64 + offset_minutes * 60_000).max(0) as u64;
    let c = civil(shifted);
    format!("{:04}-{:02}-{:02} {:02}:{:02}", c.year, c.month, c.day, c.hour, c.minute)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip() {
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(1_767_225_600_123), "2026-01-01T00:00:00.123Z");
        for ms in [0, 86_399_999, 1_767_225_600_000, 1_795_000_123_456] {
            assert_eq!(parse_iso(&iso(ms)), Some(ms), "{ms}");
        }
    }

    #[test]
    fn many_spellings_parse() {
        assert_eq!(parse_iso("2026-01-01"), Some(1_767_225_600_000));
        assert_eq!(parse_iso("2026/01/01"), Some(1_767_225_600_000));
        assert_eq!(parse_iso("2026-01-01T01:00:00+01:00"), Some(1_767_225_600_000));
        assert_eq!(parse_iso("2025-12-31T19:00:00-05:00"), Some(1_767_225_600_000));
        assert_eq!(parse_iso("2026-01-01T00:00:00.5Z"), Some(1_767_225_600_500));
        assert_eq!(parse_iso("2026-01-01 00:00"), Some(1_767_225_600_000));
        assert_eq!(parse_iso("tomorrow"), None);
        assert_eq!(parse_iso("2026-13-01"), None);
    }

    #[test]
    fn local_text_follows_the_offset() {
        assert_eq!(local_text(1_767_225_600_000, 0), "2026-01-01 00:00");
        assert_eq!(local_text(1_767_225_600_000, 90), "2026-01-01 01:30");
        assert_eq!(local_text(1_767_225_600_000, -60), "2025-12-31 23:00");
    }
}
