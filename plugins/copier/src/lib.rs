//! Copier: a Copy… row that lists what a menu's subject can give you.
//!
//! Re-implemented from the behaviour of BetterDiscord's Copier; no code of it
//! is used. Names and a message's text are asked for after the list opens and
//! join it when they arrive.
//!
//! Yapfast's own menus already copy a message's text, link and ID, a server's
//! and channel's link and ID, and a person's ID, so the list leaves those out
//! (links appear only for canary/ptb, which Yapfast doesn't give).

use kit::text::{discord_id, room_parts};
use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Copier {
    host: Host,
    room: String,
    /// What the open list offers: (label, what it copies).
    options: Vec<(String, String)>,
    title: String,
    /// The open subject's Custom Format setting and its replacements.
    template: String,
    vars: Vec<(String, String)>,
    /// Minutes east of UTC, for dates.
    offset_minutes: i64,
    /// A message the hover bar's Copy button waits on.
    raw_for: String,
}

/// Copier's replacements in a Custom Format, longest name first so
/// `$authorId` isn't read as `$author` + `Id`.
pub fn format(template: &str, vars: &[(String, String)]) -> String {
    let mut sorted: Vec<&(String, String)> = vars.iter().collect();
    sorted.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    let mut out = template.replace("\\n", "\n");
    for (name, value) in sorted {
        out = out.replace(&format!("${name}"), value);
    }
    out
}

/// A message's text with `> ` before each line.
pub fn quote(text: &str) -> String {
    text.lines().map(|line| format!("> {line}")).collect::<Vec<_>>().join("\n")
}

/// A date as Copier's `Intl.DateTimeFormat` with `dateStyle: "full"`,
/// `timeStyle: "short"` in English: "Friday, 28 November 2026 at 21:05".
pub fn full_date(ms: u64, offset_minutes: i64) -> String {
    let local = ms as i64 / 1000 + offset_minutes * 60;
    let (days, seconds) = (local.div_euclid(86_400), local.rem_euclid(86_400));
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
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    const DAYS: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
    format!(
        "{}, {day} {} {year} at {:02}:{:02}",
        DAYS[days.rem_euclid(7) as usize],
        MONTHS[(month - 1) as usize],
        seconds / 3600,
        seconds % 3600 / 60
    )
}

/// When a Discord id was made.
pub fn snowflake_ms(id: &str) -> Option<u64> {
    yapfast_pdk::discord::snowflake_ms(id)
}

fn bare(id: &str) -> String {
    discord_id(id).unwrap_or(id).to_owned()
}

impl Copier {
    fn site(&self) -> String {
        let site = self.host.string("site");
        if site.is_empty() { "discord.com".to_owned() } else { site }
    }

    /// Whether the links are canary's or ptb's: Yapfast's own Copy link rows
    /// always give discord.com, so only these are worth a row here.
    fn other_site(&self) -> bool {
        self.site() != "discord.com"
    }

    /// The open subject's Custom Format, filled with what is known so far.
    fn custom(&self) -> Option<String> {
        let template = self.host.string(&self.template);
        (!self.template.is_empty() && !template.trim().is_empty()).then(|| format(&template, &self.vars))
    }

    fn var(&mut self, name: &str, value: impl Into<String>) {
        let value = value.into();
        match self.vars.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = value,
            None => self.vars.push((name.to_owned(), value)),
        }
    }

    fn date(&self, ms: u64) -> String {
        full_date(ms, self.offset_minutes)
    }

    fn show(&self) {
        // Copier's Copy submenu as a dialog: one plain row per thing, pressed
        // to copy it, with what it copies under its name; Custom Format last.
        let mut rows = vec![ui::row([ui::title(&self.title)])];
        for (i, (label, text)) in self.options.iter().enumerate() {
            rows.push(ui::row([ui::list_choice(&format!("c{i}"), "", label, &ui::clip(&text.replace('\n', " "), 100), false, false)]));
        }
        if let Some(custom) = self.custom() {
            rows.push(ui::row([ui::list_choice("custom", "", "Custom Format", &ui::clip(&custom.replace('\n', " "), 100), false, false)]));
        }
        ui::dialog(ui::tree(rows));
    }

    /// The hover bar's Copy button (Copier's Toolbar Button).
    fn draw_button(&self) {
        if self.host.boolean("show_button") {
            ui::set_slot("message.actions", ui::tree([ui::row([ui::tip(ui::icon_button("raw", "copy", "Copy raw message"), "Copy raw message")])]));
        } else {
            ui::clear_slot("message.actions");
        }
    }

    /// The page: the switch, then each Custom Format with its replacements.
    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Custom formats", [form(&["user_custom", "message_custom", "guild_custom", "channel_custom", "voice_custom", "role_custom"])]);
        rows.extend(ui::group("Links and text", [form(&["show_button", "site"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn open(&mut self, kind: &str, target: &str) {
        self.options.clear();
        self.vars.clear();
        self.template = format!("{}_custom", if kind == "server" { "guild" } else { kind });
        let site = self.site();
        match kind {
            "message" => {
                self.title = "Copy from this message".into();
                let id = bare(target);
                self.var("id", id.clone());
                if let Some(at) = snowflake_ms(&id) {
                    let date = self.date(at);
                    self.var("timestamp", date);
                }
                if let Some((_, channel)) = room_parts(&self.room) {
                    if self.other_site()
                        && let Some(link) = kit::text::message_link(&self.room, target)
                    {
                        self.options.push(("Message link".into(), link.replacen("https://discord.com/", &format!("https://{site}/"), 1)));
                    }
                    let (channel, mention) = (channel.to_owned(), kit::text::channel_mention(&self.room).unwrap_or_default());
                    self.var("channelId", channel);
                    self.var("channelMention", mention);
                }
                let room = self.room.clone();
                self.ask(method::MESSAGES_GET, json!({ "room": room, "message": target }), &format!("message:{target}"));
            }
            "user" => {
                self.title = "Copy from this person".into();
                let id = bare(target);
                self.var("id", id.clone());
                if let Some(at) = snowflake_ms(&id) {
                    let date = self.date(at);
                    self.var("creation", date);
                }
                self.var("discriminator", "0");
                self.options.push(("Mention".into(), kit::text::user_mention(&id).unwrap_or_else(|| format!("<@{id}>"))));
                self.options.push(("Profile link".into(), format!("https://{site}/users/{id}")));
                self.ask(method::PEOPLE_GET, json!({ "person": id }), &format!("person:{id}"));
            }
            "channel" => {
                self.title = "Copy from this conversation".into();
                if let Some((server, channel)) = room_parts(target) {
                    let (id, mention) = (channel.to_owned(), kit::text::channel_mention(target).unwrap_or_default());
                    self.var("id", id);
                    self.var("channelMention", mention);
                    self.var("type", "Text");
                    if server != "@me" {
                        self.var("serverId", server.to_owned());
                    }
                    if let Some(at) = snowflake_ms(channel) {
                        let date = self.date(at);
                        self.var("creation", date);
                    }
                    self.options.push(("Mention".into(), kit::text::channel_mention(target).unwrap_or_default()));
                    if self.other_site()
                        && let Some(link) = kit::text::channel_link(target)
                    {
                        self.options.push(("Channel link".into(), link.replacen("https://discord.com/", &format!("https://{site}/"), 1)));
                    }
                }
                self.ask(method::ROOMS_GET, json!({ "room": target }), &format!("room:{target}"));
                if let Some((server, _)) = room_parts(target).filter(|(server, _)| *server != "@me") {
                    let server = server.to_owned();
                    self.ask(method::SERVERS_LIST, json!({}), &format!("servers:{server}"));
                }
            }
            "server" => {
                self.title = "Copy from this server".into();
                let id = bare(target);
                self.var("id", id.clone());
                if let Some(at) = snowflake_ms(&id) {
                    let date = self.date(at);
                    self.var("creation", date);
                }
                if self.other_site() {
                    self.options.push(("Server link".into(), format!("https://{site}/channels/{id}")));
                }
                self.ask(method::SERVERS_LIST, json!({}), &format!("server:{id}"));
            }
            _ => {
                self.title = "Copy from this role".into();
                // A role's subject is `<server>:<role>` inside a server.
                let (server, role) = kit::text::role_target(target);
                let id = bare(role);
                self.var("id", id.clone());
                self.options.push(("Role ID".into(), id.clone()));
                self.options.push(("Mention".into(), format!("<@&{id}>")));
                if let Some(server) = server {
                    let server = bare(server);
                    self.ask(method::SERVERS_DETAILS, json!({ "server": server }), &format!("roles:{id}"));
                }
            }
        }
        self.show();
    }

    fn ask(&mut self, method: &str, payload: Value, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let HostReturn::Ok(value) = answer else { return };
        if tag == "locale" {
            self.offset_minutes = value["utc_offset_minutes"].as_i64().unwrap_or(0);
            return;
        }
        if tag.starts_with("raw:") {
            if let Some(body) = value["body_raw"].as_str().or(value["body"].as_str()) {
                kit::post(method::CLIPBOARD_WRITE, json!({ "text": body }));
                ui::toast("Copied raw message content");
            }
            return;
        }
        if let Some(_id) = tag.strip_prefix("person:") {
            if let Some(name) = value["name"].as_str() {
                self.options.push(("Username".into(), name.to_owned()));
                self.var("tag", name.to_owned());
                self.var("name", name.to_owned());
            }
            if let Some(display) = value["display_name"].as_str().filter(|d| !d.is_empty()) {
                self.options.push(("Display name".into(), display.to_owned()));
                self.var("name", display.to_owned());
            }
            if let Some(avatar) = value["avatar"].as_str() {
                self.var("avatar", avatar.to_owned());
            }
        } else if tag.starts_with("room:") {
            if let Some(name) = value["name"].as_str() {
                self.options.push(("Name".into(), name.to_owned()));
                self.var("name", name.to_owned());
            }
            // A voice channel's answer says who is in it.
            if let Some(people) = value["voice"].as_array() {
                self.template = "voice_custom".into();
                self.var("type", "Voice");
                self.var("usersConnected", people.len().to_string());
            }
        } else if let Some(server) = tag.strip_prefix("servers:").or(tag.strip_prefix("server:")) {
            let Some(found) = value.as_array().and_then(|all| all.iter().find(|s| s["id"].as_str() == Some(server))) else { return };
            let name = found["name"].as_str().unwrap_or_default().to_owned();
            if tag.starts_with("servers:") {
                self.var("server", name);
            } else {
                self.options.push(("Name".into(), name.clone()));
                self.var("name", name);
                if let Some(icon) = found["icon"].as_str() {
                    self.var("icon", icon.to_owned());
                }
            }
        } else if let Some(role) = tag.strip_prefix("roles:") {
            let Some(found) = value["roles"].as_array().and_then(|all| all.iter().find(|r| r["id"].as_str() == Some(role))) else { return };
            self.var("name", found["name"].as_str().unwrap_or_default().to_owned());
            self.var("position", found["position"].as_i64().unwrap_or(0).to_string());
            let colour = found["colour"].as_str().and_then(kit::text::colour).or(found["colour"].as_u64().map(|c| c as u32)).unwrap_or(0);
            self.var("colorHEX", format!("#{colour:06x}"));
            self.var("colorRGB", format!("rgb({}, {}, {})", colour >> 16 & 0xff, colour >> 8 & 0xff, colour & 0xff));
            self.var("colorINT", colour.to_string());
        } else if tag.starts_with("message:") {
            // The original quotes `message.content`, Discord's own text with its
            // `<@id>` mentions: that is `body_raw`, not the rendered `@Name`.
            if let Some(body) = value["body_raw"].as_str().or(value["body"].as_str()).filter(|b| !b.is_empty()) {
                // Yapfast's own Copy text gives the plain text; this is the quote.
                self.options.push(("Text as a quote".into(), quote(body)));
                self.var("message", body.to_owned());
            }
            if let Some(author) = value["author"]["id"].as_str() {
                let mention = kit::text::user_mention(author).unwrap_or_else(|| author.to_owned());
                self.options.push(("Author's ID".into(), author.to_owned()));
                self.options.push(("Author's mention".into(), mention.clone()));
                self.var("authorId", author.to_owned());
                self.var("authorMention", mention);
            }
            let name = value["author"]["name"].as_str().unwrap_or_default().to_owned();
            let shown = value["author"]["display_name"].as_str().filter(|d| !d.is_empty()).map(str::to_owned).unwrap_or_else(|| name.clone());
            self.var("authorTag", name);
            self.var("author", shown);
            if let Some(at) = value["at"].as_u64().filter(|at| *at > 0) {
                let date = self.date(at);
                self.var("timestamp", date);
            }
        } else {
            return;
        }
        self.show();
    }
}

impl Plugin for Copier {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        if let Some(HostReturn::Ok(locale)) = self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            self.offset_minutes = locale["utc_offset_minutes"].as_i64().unwrap_or(0);
        }
        self.draw_button();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw_button();
            self.page();
            if !self.options.is_empty() {
                self.show();
            }
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } => self.open(&action, &target),
            Input::Widget { slot, id, .. } if slot == "settings.page" => {
                if id == "#opened" {
                    self.page();
                }
            }
            Input::Widget { slot, id, subject, .. } if slot == "message.actions" && id == "raw" => {
                let message = bare(&subject);
                self.raw_for = message.clone();
                let room = self.room.clone();
                self.ask(method::MESSAGES_GET, json!({ "room": room, "message": subject }), &format!("raw:{message}"));
            }
            Input::Widget { id, .. } if id == "custom" => {
                if let Some(custom) = self.custom() {
                    kit::post(method::CLIPBOARD_WRITE, json!({ "text": custom }));
                    ui::toast("Copied with custom format");
                }
            }
            Input::Widget { id, .. } => {
                if let Some(index) = id.strip_prefix('c').and_then(|n| n.parse::<usize>().ok())
                    && let Some((label, text)) = self.options.get(index)
                {
                    kit::post(method::CLIPBOARD_WRITE, json!({ "text": text }));
                    ui::toast(&format!("Copied the {}", label.to_lowercase()));
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Copier);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_formats() {
        let vars = vec![("author".to_owned(), "Ada".to_owned()), ("authorId".to_owned(), "5".to_owned()), ("message".to_owned(), "hi".to_owned())];
        assert_eq!(format("`$author` ($authorId)\\n> $message", &vars), "`Ada` (5)\n> hi");
        assert_eq!(full_date(0, 0), "Thursday, 1 January 1970 at 00:00");
        assert_eq!(full_date(1_795_896_300_000, 60), "Saturday, 28 November 2026 at 21:05");
        assert_eq!(quote("a\nb"), "> a\n> b");
        assert_eq!(snowflake_ms("175928847299117063"), Some(1_462_015_105_796));
    }
}
