//! Discord's raw tags in a live message's text, read as words: `<@id>` the
//! person's name, `<#id>` the channel's, `<:name:id>` `:name:`, `<t:unix:style>`
//! the date or time it names. A copy of this is in the auto-jump and toast ports.

/// What the text's tags are looked up in.
pub trait Names {
    /// The name of a person (bare snowflake), when it is known.
    fn user(&mut self, id: &str) -> Option<String>;
    /// The name of a channel (bare snowflake), when it is known.
    fn channel(&mut self, id: &str) -> Option<String>;
    /// Minutes the local clock is east of UTC.
    fn offset(&self) -> i64;
}

/// The names a plugin has learned (`users`, by bare snowflake, from the authors
/// it has seen and `people.get`), and the host to ask for the rest. A call that
/// is not answered at once leaves the tag as `@user` / `#channel` this time.
pub struct Lookup<'a> {
    pub host: &'a mut kit::Host,
    pub users: &'a mut std::collections::HashMap<String, String>,
    /// The server the message came from, bare, for a channel's room id.
    pub server: Option<String>,
    pub offset: i64,
}

/// The name in a `people.get` / `rooms.get` answer.
pub fn name_in(found: &yapfast_pdk::json::Value) -> Option<String> {
    ["display_name", "name"].iter().filter_map(|key| found[*key].as_str()).find(|name| !name.is_empty()).map(str::to_owned)
}

impl Names for Lookup<'_> {
    fn user(&mut self, id: &str) -> Option<String> {
        if let Some(name) = self.users.get(id) {
            return Some(name.clone());
        }
        let answer = self.host.ask(yapfast_pdk::wire::method::PEOPLE_GET, yapfast_pdk::json::json!({ "person": id }), &format!("person:{id}"));
        let name = match answer {
            Some(yapfast_pdk::call::HostReturn::Ok(found)) => name_in(&found)?,
            _ => return None,
        };
        if self.users.len() < 4000 {
            self.users.insert(id.to_owned(), name.clone());
        }
        Some(name)
    }
    fn channel(&mut self, id: &str) -> Option<String> {
        let room = format!("discord:{}:{id}", self.server.as_deref()?);
        match self.host.ask(yapfast_pdk::wire::method::ROOMS_GET, yapfast_pdk::json::json!({ "room": room }), "channel") {
            Some(yapfast_pdk::call::HostReturn::Ok(found)) => found["name"].as_str().filter(|name| !name.is_empty()).map(str::to_owned),
            _ => None,
        }
    }
    fn offset(&self) -> i64 {
        self.offset
    }
}

/// `unix` seconds in `style` (Discord's letter) as local words: "18:02", "28 Nov 2026" or "28 Nov 2026, 18:02".
pub fn stamp(unix: i64, style: &str, offset_minutes: i64) -> String {
    let seconds = unix + offset_minutes * 60;
    let (days, day) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Civil date from days since 1970 (Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let date = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let name = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(month - 1) as usize];
    let time = format!("{:02}:{:02}", day / 3600, day % 3600 / 60);
    let on = format!("{date} {name} {year}");
    match style {
        "t" | "T" => time,
        "d" | "D" => on,
        _ => format!("{on}, {time}"),
    }
}

/// `body` with each Discord tag as words; a person or channel not known reads `@user` / `#channel`.
pub fn readable(body: &str, names: &mut impl Names) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('>') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inner = &after[..close];
        let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        let words = if inner.strip_prefix("@&").is_some_and(digits) {
            Some("@role".to_owned())
        } else if let Some(id) = inner.strip_prefix("@!").or_else(|| inner.strip_prefix('@')).filter(|id| digits(id)) {
            Some(names.user(id).map_or_else(|| "@user".to_owned(), |name| format!("@{name}")))
        } else if let Some(id) = inner.strip_prefix('#').filter(|id| digits(id)) {
            Some(names.channel(id).map_or_else(|| "#channel".to_owned(), |name| format!("#{name}")))
        } else if let Some(time) = inner.strip_prefix("t:") {
            let mut parts = time.split(':');
            parts.next().and_then(|unix| unix.parse::<i64>().ok()).map(|unix| stamp(unix, parts.next().unwrap_or("f"), names.offset()))
        } else {
            inner
                .strip_prefix("a:")
                .or_else(|| inner.strip_prefix(':'))
                .and_then(|emoji| emoji.split_once(':'))
                .filter(|(name, id)| !name.is_empty() && digits(id))
                .map(|(name, _)| format!(":{name}:"))
        };
        match words {
            Some(words) => out.push_str(&words),
            None => out.push_str(&rest[open..open + close + 2]),
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Known;
    impl Names for Known {
        fn user(&mut self, id: &str) -> Option<String> {
            (id == "42").then(|| "Juno".to_owned())
        }
        fn channel(&mut self, id: &str) -> Option<String> {
            (id == "7").then(|| "general".to_owned())
        }
        fn offset(&self) -> i64 {
            120
        }
    }

    #[test]
    fn tags_read_as_words() {
        let text = "hey <@42> <@!43> in <#7> <#8> <@&5> <:blob:9> <a:party:10> at <t:1780000000:t> <t:1780000000> <t:1780000000:D> <b>";
        assert_eq!(
            readable(text, &mut Known),
            "hey @Juno @user in #general #channel @role :blob: :party: at 22:26 28 May 2026, 22:26 28 May 2026 <b>"
        );
    }
}
