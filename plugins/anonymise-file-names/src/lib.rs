//! Anonymise File Names: the files you upload go up under names that say
//! nothing about you.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's
//! AnonymiseFileNames and BetterDiscord's FileNameRandomization (all
//! GPL-3.0); no code of them is used. Yapfast asks the plugin what each file
//! should be called before it goes up (`attachment_pre_upload`, the
//! `uploads.intercept` capability); the plugin answers with a new `name` and
//! never touches the bytes.

use kit::scope::{self, Labels, Picker};
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::hook::{AttachmentPending, HookSubject};
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The settings page's forms: a caption over the manifest form of its keys.
const NAMING: &[(&str, &[&str])] = &[
    ("Anonymising", &["anonymise", "method", "random_length", "random_chars", "consistent_name", "date_format", "pattern", "date_format_pattern"]),
    ("The new name", &["prefix", "suffix", "case", "keep_original", "extension_case"]),
    ("Which files", &["extension_mode", "extensions"]),
];
const AFTER: &[(&str, &[&str])] = &[("Spoilers", &["spoiler"]), ("The button and the menu", &["show_button", "composer_menu", "toast"])];

const READABLE: &str = "0123456789bdfhjkmnpqrstvwxz";
const MIXED: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
const HEX: &str = "0123456789abcdef";
const SPOILER: &str = "SPOILER_";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Random,
    Consistent,
    Timestamp,
    Date,
    Pattern,
}

impl Method {
    pub fn parse(text: &str) -> Method {
        match text {
            "consistent" => Method::Consistent,
            "timestamp" => Method::Timestamp,
            "date" => Method::Date,
            "pattern" => Method::Pattern,
            _ => Method::Random,
        }
    }
}

/// Everything that decides what a new name looks like.
#[derive(Clone, Debug)]
pub struct Naming {
    pub method: Method,
    pub random_length: usize,
    pub chars: String,
    pub consistent: String,
    pub date_format: String,
    pub pattern: String,
    pub pattern_date: String,
    pub prefix: String,
    pub suffix: String,
    /// `keep`, `lower` or `upper`.
    pub case: String,
    pub keep_original: bool,
    pub lower_extension: bool,
}

impl Naming {
    fn read(host: &Host) -> Naming {
        let pool = match host.string("random_chars").as_str() {
            "mixed" => MIXED,
            "letters" => LETTERS,
            "digits" => DIGITS,
            "hex" => HEX,
            _ => READABLE,
        };
        Naming {
            method: Method::parse(&host.string("method")),
            random_length: host.integer("random_length").clamp(1, 64) as usize,
            chars: pool.to_owned(),
            consistent: host.string("consistent_name"),
            date_format: host.string("date_format"),
            pattern: host.string("pattern"),
            pattern_date: host.string("date_format_pattern"),
            prefix: host.string("prefix"),
            suffix: host.string("suffix"),
            case: host.string("case"),
            keep_original: host.boolean("keep_original"),
            lower_extension: host.string("extension_case") == "lower",
        }
    }
}

/// A small generator (splitmix64), seeded from the clock, the upload's number
/// and a count. A name has no secret in it: it only has to be unlike the last.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn seeded(now: u64, upload: u64, count: u64) -> Rng {
        Rng(now ^ upload.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ count.wrapping_mul(0xD1B5_4A32_D192_ED03))
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn string(&mut self, pool: &str, length: usize) -> String {
        let chars: Vec<char> = pool.chars().collect();
        (0..length).map(|_| chars[(self.next() % chars.len() as u64) as usize]).collect()
    }
}

/// Where a name's extension starts: `.tar.gz` and its kind count as one, as
/// Vencord's `/\.tar\.\w+$/` has it; a name with no dot has none.
pub fn extension_at(name: &str) -> Option<usize> {
    let lower = name.to_ascii_lowercase();
    if let Some(at) = lower.rfind(".tar.") {
        let tail = &lower[at + 5..];
        if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Some(at);
        }
    }
    name.rfind('.')
}

/// The name and its extension (with the dot).
pub fn split_name(name: &str) -> (&str, &str) {
    match extension_at(name) {
        Some(at) => name.split_at(at),
        None => (name, ""),
    }
}

/// The extensions a setting lists: lowercase, no dot, split on commas,
/// semicolons and spaces.
pub fn parse_extensions(text: &str) -> Vec<String> {
    text.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(|part| part.trim().trim_start_matches('.').to_lowercase())
        .filter(|part| !part.is_empty())
        .collect()
}

/// Whether a file's extension is one the list picks: `mode` is `all`, `only`
/// or `except`. A listed `tar.gz` matches a `.tar.gz`; a listed `gz` matches it
/// too.
pub fn extension_wanted(mode: &str, list: &[String], ext: &str) -> bool {
    if mode != "only" && mode != "except" {
        return true;
    }
    let full = ext.trim_start_matches('.').to_lowercase();
    let last = full.rsplit('.').next().unwrap_or_default().to_owned();
    let listed = !full.is_empty() && list.iter().any(|item| *item == full || *item == last);
    if mode == "only" { listed } else { !listed }
}

/// The date `ms` as the civil date and time in a zone `offset_minutes` from UTC:
/// (year, month, day, hour, minute, second, millisecond).
pub fn civil(ms: u64, offset_minutes: i64) -> (i64, i64, i64, i64, i64, i64, i64) {
    let local = ms as i64 + offset_minutes * 60_000;
    let (secs, millis) = (local.div_euclid(1000), local.rem_euclid(1000));
    let (days, seconds) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day, seconds / 3600, seconds % 3600 / 60, seconds % 60, millis)
}

/// `format` with YYYY, MM, DD, HH, mm, ss and SSS replaced (Equicord's Date
/// method), everything else as written.
pub fn format_date(format: &str, ms: u64, offset_minutes: i64) -> String {
    let (year, month, day, hour, minute, second, millis) = civil(ms, offset_minutes);
    let tokens: [(&str, String); 7] = [
        ("YYYY", year.to_string()),
        ("MM", format!("{month:02}")),
        ("DD", format!("{day:02}")),
        ("HH", format!("{hour:02}")),
        ("mm", format!("{minute:02}")),
        ("ss", format!("{second:02}")),
        ("SSS", format!("{millis:03}")),
    ];
    let mut out = String::new();
    let mut rest = format;
    'scan: while !rest.is_empty() {
        for (token, value) in &tokens {
            if let Some(after) = rest.strip_prefix(token) {
                out.push_str(value);
                rest = after;
                continue 'scan;
            }
        }
        let mut chars = rest.chars();
        out.extend(chars.next());
        rest = chars.as_str();
    }
    out
}

/// A name no file system or Discord would mind: the characters a path can't
/// hold become `_`.
pub fn clean(name: &str) -> String {
    name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect::<String>().trim().to_owned()
}

fn apply_case(text: String, case: &str) -> String {
    match case {
        "lower" => text.to_lowercase(),
        "upper" => text.to_uppercase(),
        _ => text,
    }
}

/// The new name for `original`.
pub fn anonymised(naming: &Naming, original: &str, rng: &mut Rng, now: u64, offset_minutes: i64) -> String {
    let (stem, ext) = split_name(original);
    let body = match naming.method {
        Method::Pattern => {
            let mut out = String::new();
            let mut rest = naming.pattern.as_str();
            while !rest.is_empty() {
                let Some(open) = rest.find('{') else {
                    out.push_str(rest);
                    break;
                };
                out.push_str(&rest[..open]);
                rest = &rest[open..];
                let Some(close) = rest.find('}') else {
                    out.push_str(rest);
                    break;
                };
                match &rest[1..close] {
                    "prefix" => out.push_str(&naming.prefix),
                    "suffix" => out.push_str(&naming.suffix),
                    "random" => out.push_str(&rng.string(&naming.chars, naming.random_length)),
                    "timestamp" => out.push_str(&stamp(now, rng)),
                    "date" => out.push_str(&format_date(&naming.pattern_date, now, offset_minutes)),
                    "original" => out.push_str(stem),
                    _ => out.push_str(&rest[..=close]),
                }
                rest = &rest[close + 1..];
            }
            out
        }
        method => {
            let core = match method {
                Method::Consistent => naming.consistent.clone(),
                Method::Timestamp => stamp(now, rng),
                Method::Date => format_date(&naming.date_format, now, offset_minutes),
                _ => rng.string(&naming.chars, naming.random_length),
            };
            let mut out = format!("{}{}{}", naming.prefix, core, naming.suffix);
            if naming.keep_original && !stem.is_empty() {
                out.push('_');
                out.push_str(stem);
            }
            out
        }
    };
    let mut body = clean(&apply_case(body, &naming.case));
    if body.is_empty() {
        // Equicord's Date method falls back to the timestamp: so does every empty name.
        body = stamp(now, rng);
    }
    let ext = if naming.lower_extension { ext.to_lowercase() } else { ext.to_owned() };
    format!("{body}{ext}")
}

/// The Unix time in milliseconds, or 13 digits if the clock didn't answer.
fn stamp(now: u64, rng: &mut Rng) -> String {
    if now == 0 { rng.string(DIGITS, 13) } else { now.to_string() }
}

/// Why a file is left alone, or renamed, in one conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Off,
    NotHere,
    Yes,
}

pub fn tooltip(why: Why, method: &str) -> String {
    match why {
        Why::Off => "File names stay as they are (anonymising is off)".into(),
        Why::NotHere => "File names stay as they are (not in this place)".into(),
        Why::Yes => format!("File names are anonymised ({method})"),
    }
}

pub fn method_name(method: Method) -> &'static str {
    match method {
        Method::Random => "random characters",
        Method::Consistent => "one name for every file",
        Method::Timestamp => "timestamp",
        Method::Date => "date",
        Method::Pattern => "your pattern",
    }
}

#[derive(Default)]
struct Anonymise {
    host: Host,
    picker: Picker,
    room: String,
    /// The zone's distance from UTC, from `app.locale`, for dates.
    offset: i64,
    /// Uploads seen, to tell two names made in one millisecond apart.
    count: u64,
    /// The last timestamp used and the last time seen, so names stay unique.
    last_stamp: u64,
    last_now: u64,
}

impl Anonymise {
    fn why(&self, room: &str) -> Why {
        if !self.host.boolean("anonymise") {
            Why::Off
        } else if !self.picker.scope.covers(room) {
            Why::NotHere
        } else {
            Why::Yes
        }
    }

    /// The new name for a file, or `None` if it stays.
    fn rename(&mut self, room: &str, name: &str, upload: u64) -> Option<String> {
        let mut now = kit::now_ms();
        if now == 0 {
            now = self.last_now;
        } else {
            self.last_now = now;
        }
        self.count = self.count.wrapping_add(1);
        let (_, ext) = split_name(name);
        let list = parse_extensions(&self.host.string("extensions"));
        let wanted = extension_wanted(&self.host.string("extension_mode"), &list, ext);
        let mut out = if self.why(room) == Why::Yes && wanted {
            // Two names in one millisecond differ by one: timestamps stay unique.
            if now > 0 && now <= self.last_stamp {
                now = self.last_stamp + 1;
            }
            self.last_stamp = now;
            let mut rng = Rng::seeded(now, upload, self.count);
            anonymised(&Naming::read(&self.host), name, &mut rng, now, self.offset)
        } else {
            name.to_owned()
        };
        if self.host.boolean("spoiler") && !out.to_uppercase().starts_with(SPOILER) {
            out = format!("{SPOILER}{out}");
        }
        (out != name).then_some(out)
    }

    fn draw(&self) {
        if !self.host.boolean("show_button") || self.room.is_empty() {
            ui::clear_slot("composer");
            return;
        }
        let why = self.why(&self.room);
        let words = tooltip(why, method_name(Method::parse(&self.host.string("method"))));
        let mut button = ui::icon_button("toggle", "shield", &words);
        if why != Why::Yes {
            button["tone"] = "danger".into();
            button["selected"] = true.into(); // the composer draws a tone only while selected
        }
        ui::set_slot("composer", ui::tree([ui::row([button])]));
    }

    fn say(&self, words: &str, icon: &str) {
        if self.host.boolean("toast") {
            ui::toast_icon(words, icon);
        }
    }

    fn save(&mut self) {
        let scope = self.picker.scope.clone();
        self.host.put(self.picker.name(), &scope);
    }

    fn labels() -> Labels {
        Labels {
            mode: "Anonymise file names".into(),
            except: scope::EXCEPT.into(),
            only: scope::ONLY.into(),
            servers: "Servers".into(),
            channels: "Channels, DMs and people".into(),
            empty_except: "None yet, so file names are anonymised everywhere.".into(),
            empty_only: "None yet, so no file name is anonymised until you add one.".into(),
        }
    }

    /// A made-up file, named as the settings would name it now.
    fn example(&mut self) -> String {
        let now = kit::now_ms().max(self.last_now);
        self.count = self.count.wrapping_add(1);
        let mut rng = Rng::seeded(now, 0, self.count);
        anonymised(&Naming::read(&self.host), "holiday photo.JPG", &mut rng, now, self.offset)
    }

    fn page(&mut self) {
        let mut rows = vec![ui::row([ui::muted(
            "Yapfast renames each file as it goes up. Only the name changes: the file, and what you write with it, go as they were.",
        )])];
        rows.extend(kit::form::sections(NAMING));
        rows.push(ui::row([ui::caption("Where")]));
        rows.extend(self.picker.rows("File names are anonymised everywhere except what you list, or only in what you list."));
        rows.push(ui::row([ui::setting_with("Start over", "Takes every server, channel and DM off the list.", [ui::secondary("reset", "Clear the list")])]));
        rows.extend(kit::form::sections(AFTER));
        let example = self.example();
        rows.push(ui::row([ui::caption("Try it")]));
        rows.push(ui::row([ui::setting_with(
            &format!("holiday photo.JPG becomes {example}"),
            "As the settings above name a file now, ignoring the list and the extensions.",
            [ui::secondary("roll", "Try again")],
        )]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh_page(&mut self) {
        self.picker.refresh(&mut self.host);
        self.page();
    }

    fn flip(&mut self, key: &str) -> String {
        let value = !self.host.boolean(key);
        self.host.set(key, value);
        match (key, value) {
            ("spoiler", true) => "Your files go up as spoilers".into(),
            ("spoiler", false) => "Your files no longer go up as spoilers".into(),
            (_, true) => "File names are anonymised".into(),
            (_, false) => "File names stay as they are".into(),
        }
    }

    fn act(&mut self, key: &str) {
        let words = self.flip(key);
        self.say(&words, if key == "spoiler" { "eye-off" } else { "shield" });
        self.page();
        self.draw();
    }

    fn locale(&mut self, answer: &HostReturn) {
        if let HostReturn::Ok(value) = answer {
            self.offset = value["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
    }
}

impl Plugin for Anonymise {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A hook has 50 ms: the settings it reads are read now.
        self.host.read_all();
        self.picker = Picker::default().labels(Self::labels());
        self.picker.load(&self.host);
        if let Some(answer) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.locale(&answer);
        }
        self.refresh_page();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in &answers.replies {
            if tag == "locale" {
                self.locale(answer);
            } else if self.picker.answered(tag, answer) {
                redraw = true;
            }
        }
        if answers.touched() {
            self.page();
            self.draw();
        } else if redraw {
            self.page();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
            self.draw();
        }
        Ok(())
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(file) = hook.attachment().filter(|_| hook.hook == HookKind::AttachmentPreUpload) else {
            return Ok(HookOutcome::unchanged());
        };
        match self.rename(&file.room, &file.name, file.upload) {
            Some(name) => Ok(HookOutcome::changed(HookSubject::Attachment(AttachmentPending { name, ..file.clone() }))),
            None => Ok(HookOutcome::unchanged()),
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let (key, on, off) = if command.name == "spoiler" {
            ("spoiler", "Spoiler enabled!", "Spoiler disabled!")
        } else {
            ("anonymise", "Anonymising file names enabled!", "Anonymising file names disabled!")
        };
        let value = command.boolean("value").unwrap_or(!self.host.boolean(key));
        self.host.set(key, value);
        self.page();
        self.draw();
        Ok(Reply::notice(if value { on } else { off }))
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, value, .. } => match slot.as_str() {
                "composer" if id == "toggle" => self.act("anonymise"),
                "settings.page" => {
                    if id == "#opened" {
                        self.refresh_page();
                    } else if id == "roll" {
                        self.page();
                    } else if id == "reset" {
                        self.picker.scope.servers.clear();
                        self.picker.scope.channels.clear();
                        self.save();
                        self.page();
                        self.draw();
                    } else if self.picker.input(&mut self.host, &id, &value) {
                        self.page();
                        self.draw();
                    } else if self.picker.take_redraw() {
                        self.page();
                    }
                }
                _ => {}
            },
            Input::Menu { action, .. } => match action.as_str() {
                "toggle" => self.act("anonymise"),
                "toggle_spoiler" => self.act("spoiler"),
                _ => {}
            },
            Input::Keybind { action } => match action.as_str() {
                "toggle" => self.act("anonymise"),
                "toggle_spoiler" => self.act("spoiler"),
                _ => {}
            },
            _ => {}
        }
    }
}

yapfast_plugin!(Anonymise);

#[cfg(test)]
mod tests {
    use super::*;

    fn naming(method: Method) -> Naming {
        Naming {
            method,
            random_length: 7,
            chars: READABLE.into(),
            consistent: "image".into(),
            date_format: "YYYY-MM-DD_HH-mm-ss-SSS".into(),
            pattern: "{prefix}{random}{suffix}".into(),
            pattern_date: "YYYY-MM-DD".into(),
            prefix: String::new(),
            suffix: String::new(),
            case: "keep".into(),
            keep_original: false,
            lower_extension: false,
        }
    }

    fn rng() -> Rng {
        Rng::seeded(1, 2, 3)
    }

    // 2026-11-29 13:05:09.042 UTC.
    const AT: u64 = 1_795_957_509_042;

    #[test]
    fn extensions_split_as_vencord_does() {
        assert_eq!(split_name("photo.png"), ("photo", ".png"));
        assert_eq!(split_name("a.b.c.jpg"), ("a.b.c", ".jpg"));
        assert_eq!(split_name("backup.tar.gz"), ("backup", ".tar.gz"));
        assert_eq!(split_name("Backup.TAR.XZ"), ("Backup", ".TAR.XZ"));
        assert_eq!(split_name("noext"), ("noext", ""));
        assert_eq!(split_name("x.tar."), ("x.tar", "."));
        assert_eq!(split_name(".bashrc"), ("", ".bashrc"));
    }

    #[test]
    fn random_names_keep_the_extension_and_use_the_pool() {
        let name = anonymised(&naming(Method::Random), "me at home.JPG", &mut rng(), AT, 0);
        let (stem, ext) = split_name(&name);
        assert_eq!(ext, ".JPG");
        assert_eq!(stem.len(), 7);
        assert!(stem.chars().all(|c| READABLE.contains(c)), "{name}");
        let other = anonymised(&naming(Method::Random), "me at home.JPG", &mut Rng::seeded(9, 9, 9), AT, 0);
        assert_ne!(name, other);
        let long = Naming { random_length: 30, chars: HEX.into(), ..naming(Method::Random) };
        assert_eq!(anonymised(&long, "a.txt", &mut rng(), AT, 0).len(), 34);
    }

    #[test]
    fn consistent_timestamp_and_date() {
        assert_eq!(anonymised(&naming(Method::Consistent), "x.tar.gz", &mut rng(), AT, 0), "image.tar.gz");
        assert_eq!(anonymised(&naming(Method::Timestamp), "x.png", &mut rng(), AT, 0), format!("{AT}.png"));
        assert_eq!(anonymised(&naming(Method::Date), "x.png", &mut rng(), AT, 0), "2026-11-29_13-05-09-042.png");
        assert_eq!(anonymised(&naming(Method::Date), "x.png", &mut rng(), AT, 120), "2026-11-29_15-05-09-042.png", "the zone");
        assert_eq!(anonymised(&naming(Method::Date), "x.png", &mut rng(), AT, -14 * 60), "2026-11-28_23-05-09-042.png", "the day before");
        let empty = Naming { date_format: String::new(), ..naming(Method::Date) };
        assert_eq!(anonymised(&empty, "x.png", &mut rng(), AT, 0), format!("{AT}.png"), "an empty format is the timestamp");
    }

    #[test]
    fn the_pattern_places_its_pieces() {
        let n = Naming { pattern: "{prefix}-{original}-{date}_{timestamp}-{random}{suffix}{other}{".into(), prefix: "p".into(), suffix: "s".into(), random_length: 3, ..naming(Method::Pattern) };
        let name = anonymised(&n, "my cat.PNG", &mut rng(), AT, 0);
        assert!(name.starts_with("p-my cat-2026-11-29_1795957509042-") && name.ends_with("s{other}{.PNG"), "{name}");
        // A value that looks like a placeholder is left as it is.
        let tricky = Naming { prefix: "{random}".into(), pattern: "{prefix}".into(), ..naming(Method::Pattern) };
        assert_eq!(anonymised(&tricky, "a.png", &mut rng(), AT, 0), "{random}.png");
    }

    #[test]
    fn prefix_suffix_case_and_original_apply_to_every_method() {
        let n = Naming { prefix: "Img_".into(), suffix: "_X".into(), ..naming(Method::Consistent) };
        assert_eq!(anonymised(&n, "a.png", &mut rng(), AT, 0), "Img_image_X.png");
        let upper = Naming { case: "upper".into(), lower_extension: true, ..naming(Method::Consistent) };
        assert_eq!(anonymised(&upper, "a.PNG", &mut rng(), AT, 0), "IMAGE.png");
        let lower = Naming { case: "lower".into(), consistent: "MiXed".into(), ..naming(Method::Consistent) };
        assert_eq!(anonymised(&lower, "a.PNG", &mut rng(), AT, 0), "mixed.PNG", "the extension is its own setting");
        let keep = Naming { keep_original: true, ..naming(Method::Timestamp) };
        assert_eq!(anonymised(&keep, "my cat.png", &mut rng(), AT, 0), format!("{AT}_my cat.png"));
    }

    #[test]
    fn unsafe_characters_and_empty_names_are_mended() {
        let n = Naming { consistent: "a/b:c*?".into(), ..naming(Method::Consistent) };
        assert_eq!(anonymised(&n, "x.png", &mut rng(), AT, 0), "a_b_c__.png");
        let empty = Naming { consistent: "  ".into(), ..naming(Method::Consistent) };
        assert_eq!(anonymised(&empty, "x.png", &mut rng(), AT, 0), format!("{AT}.png"));
        let no_clock = anonymised(&empty, "x.png", &mut rng(), 0, 0);
        assert!(no_clock.ends_with(".png") && no_clock.len() == 17, "{no_clock}");
    }

    #[test]
    fn extension_lists() {
        let list = parse_extensions(" .PNG, jpg;gif  tar.gz ,, ");
        assert_eq!(list, ["png", "jpg", "gif", "tar.gz"]);
        assert!(extension_wanted("all", &list, ".mp4"));
        assert!(extension_wanted("only", &list, ".PNG"));
        assert!(!extension_wanted("only", &list, ".mp4"));
        assert!(!extension_wanted("only", &list, ""), "no extension is never listed");
        assert!(extension_wanted("except", &list, ".mp4"));
        assert!(!extension_wanted("except", &list, ".jpg"));
        assert!(extension_wanted("except", &list, ""));
        assert!(extension_wanted("only", &list, ".tar.gz"));
        assert!(extension_wanted("only", &["gz".into()], ".tar.gz"));
    }

    #[test]
    fn dates_are_civil() {
        assert_eq!(civil(0, 0), (1970, 1, 1, 0, 0, 0, 0));
        assert_eq!(civil(951_782_400_000, 0), (2000, 2, 29, 0, 0, 0, 0));
        assert_eq!(format_date("YYYY/MM/DD HH:mm:ss.SSS Y M", AT, 0), "2026/11/29 13:05:09.042 Y M");
    }
}
