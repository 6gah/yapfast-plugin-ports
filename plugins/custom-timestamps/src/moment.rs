//! A moment.js-style formatter for the preview on the plugin's page: the same
//! tokens Yapfast takes in `ui.time_options`, so what the page shows is what
//! the author line will show.

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Tokens, longest first at each spot.
const TOKENS: [&str; 21] = [
    "YYYY", "MMMM", "dddd", "MMM", "ddd", "YY", "MM", "Do", "DD", "HH", "hh", "mm", "ss", "M", "D", "H", "h", "m", "s", "A", "a",
];

/// Year, month (1-12), day (1-31), weekday (0 = Sunday) of a count of days since 1970-01-01.
fn civil(days: i64) -> (i64, usize, i64, usize) {
    let weekday = (days + 4).rem_euclid(7) as usize;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month as usize, day, weekday)
}

fn ordinal(day: i64) -> String {
    let suffix = match (day % 10, day % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{day}{suffix}")
}

/// `pattern` at `local_secs` (seconds since 1970 in the wall-clock of the zone shown).
pub fn format(local_secs: i64, pattern: &str) -> String {
    let (year, month, day, weekday) = civil(local_secs.div_euclid(86_400));
    let in_day = local_secs.rem_euclid(86_400);
    let (hour, minute, second) = (in_day / 3600, in_day % 3600 / 60, in_day % 60);
    let twelve = if hour % 12 == 0 { 12 } else { hour % 12 };
    let mut out = String::new();
    let mut rest = pattern;
    while !rest.is_empty() {
        if let Some(inner) = rest.strip_prefix('[') {
            // Words in brackets stay as written; a bracket never closed runs to the end.
            let end = inner.find(']').unwrap_or(inner.len());
            out.push_str(&inner[..end]);
            rest = inner.get(end + 1..).unwrap_or("");
            continue;
        }
        let Some(token) = TOKENS.iter().find(|token| rest.starts_with(**token)) else {
            let mut chars = rest.chars();
            out.extend(chars.next());
            rest = chars.as_str();
            continue;
        };
        match *token {
            "YYYY" => out.push_str(&format!("{year:04}")),
            "YY" => out.push_str(&format!("{:02}", year.rem_euclid(100))),
            "MMMM" => out.push_str(MONTHS[month - 1]),
            "MMM" => out.push_str(&MONTHS[month - 1][..3]),
            "MM" => out.push_str(&format!("{month:02}")),
            "M" => out.push_str(&month.to_string()),
            "Do" => out.push_str(&ordinal(day)),
            "DD" => out.push_str(&format!("{day:02}")),
            "D" => out.push_str(&day.to_string()),
            "dddd" => out.push_str(DAYS[weekday]),
            "ddd" => out.push_str(&DAYS[weekday][..3]),
            "HH" => out.push_str(&format!("{hour:02}")),
            "H" => out.push_str(&hour.to_string()),
            "hh" => out.push_str(&format!("{twelve:02}")),
            "h" => out.push_str(&twelve.to_string()),
            "mm" => out.push_str(&format!("{minute:02}")),
            "m" => out.push_str(&minute.to_string()),
            "ss" => out.push_str(&format!("{second:02}")),
            "s" => out.push_str(&second.to_string()),
            "A" => out.push_str(if hour < 12 { "AM" } else { "PM" }),
            _ => out.push_str(if hour < 12 { "am" } else { "pm" }),
        }
        rest = &rest[token.len()..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-29 14:05:09 (a Sunday).
    const AT: i64 = 1_795_961_109;

    #[test]
    fn tokens() {
        assert_eq!(format(AT, "YYYY-MM-DD HH:mm:ss"), "2026-11-29 14:05:09");
        assert_eq!(format(AT, "dddd, MMMM Do YYYY, h:mm A"), "Sunday, November 29th 2026, 2:05 PM");
        assert_eq!(format(AT, "ddd D MMM YY hh:mm a"), "Sun 29 Nov 26 02:05 pm");
        assert_eq!(format(AT, "[Today at] H:m:s"), "Today at 14:5:9");
        assert_eq!(format(AT, "M/D"), "11/29");
    }

    #[test]
    fn midnight_noon_and_odd_input() {
        assert_eq!(format(0, "h A"), "12 AM");
        assert_eq!(format(43_200, "h A"), "12 PM");
        assert_eq!(format(-1, "YYYY-MM-DD HH:mm:ss"), "1969-12-31 23:59:59");
        assert_eq!(format(AT, "[open"), "open");
        assert_eq!(format(AT, "- / : ."), "- / : .");
    }

    #[test]
    fn ordinals() {
        assert_eq!(ordinal(1), "1st");
        assert_eq!(ordinal(12), "12th");
        assert_eq!(ordinal(22), "22nd");
        assert_eq!(ordinal(23), "23rd");
    }
}
