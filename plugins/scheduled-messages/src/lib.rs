//! Scheduled Messages: a message sent later, as the person.
//!
//! Re-implemented from the behaviour of Equicord's ScheduledMessages; no code
//! of it is used. The queue is kept in storage and one timer is set for the
//! next due message, so nothing runs in between. Yapfast has to be running when
//! a message is due; one that came due while it was closed is sent on the next
//! start if it is not later than the grace period, and dropped otherwise.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::json;
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::method;
use serde::{Deserialize, Serialize};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The longest a timer is set for; a later message just sets another then.
const LONGEST_MS: u64 = 3_600_000;
/// Between two sends, well inside Discord's five in ten seconds.
const SPACING_MS: u64 = 2_000;
/// How long a message Discord or Yapfast refused waits before it is tried again.
const RETRY_MS: u64 = 30_000;
/// How many times a refused message is tried before it is given up on.
const TRIES: u32 = 3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub n: u64,
    pub room: String,
    pub text: String,
    pub at: u64,
    /// Times it was refused already.
    #[serde(default)]
    pub tries: u32,
}

#[derive(Default)]
struct Scheduled {
    host: Host,
    /// Messages sent whose answer comes later, by their tag.
    sending: HashMap<String, Item>,
    /// The minute (since 1970) and conversation of each message sent lately,
    /// for Equicord's most-per-channel-per-minute.
    fired: Vec<(u64, String)>,
    /// What the dialog on screen is, for its buttons.
    dialog: Dialog,
}

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    /// The queue, with a Remove on each.
    List,
    /// The composer button's form: the conversation, and what is typed.
    Form { room: String, specific: bool, when: String, text: String },
}

/// The first due message whose conversation hasn't sent `most` this minute.
pub fn next_allowed(queue: &[Item], fired: &[(u64, String)], now: u64, most: usize) -> Option<usize> {
    let minute = now / 60_000;
    queue.iter().position(|item| item.at <= now && fired.iter().filter(|(at, room)| *at == minute && *room == item.room).count() < most)
}

/// Days since 1970-01-01 for a civil date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// When a `when` says, in Unix milliseconds: a delay (`10m`, `1h30m`, `2d`,
/// `45s`), a time of day (`18:30`, the next one) or a date and time
/// (`2026-12-24 09:00`), both on the computer's clock: `offset_minutes` is how
/// far east of UTC it is, as the original's `new Date(datetime-local)` is local.
pub fn parse_when(text: &str, now: u64, offset_minutes: i64) -> Option<u64> {
    let shift = offset_minutes * 60_000;
    let text = text.trim().to_lowercase();
    if text.is_empty() {
        return None;
    }
    if let Some((date, time)) = text.split_once(' ').filter(|(date, _)| date.contains('-')) {
        let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
        let (y, m, day) = (d.next()??, d.next()??, d.next()??);
        let (h, min) = clock(time)?;
        if !(1..=12).contains(&m) || !(1..=31).contains(&day) {
            return None;
        }
        let secs = days_from_civil(y, m, day) * 86_400 + h * 3600 + min * 60;
        return u64::try_from(secs * 1000 - shift).ok();
    }
    if text.contains(':') {
        let (h, min) = clock(&text)?;
        // The day the computer's clock is on, in UTC milliseconds.
        let local_now = now as i64 + shift;
        let today = local_now.div_euclid(86_400_000) * 86_400_000;
        let mut at = today + (h * 3600 + min * 60) * 1000 - shift;
        if at <= now as i64 {
            at += 86_400_000;
        }
        return u64::try_from(at).ok();
    }
    let mut total = 0u64;
    let mut number = String::new();
    for c in text.chars() {
        if c.is_ascii_digit() {
            number.push(c);
        } else {
            let n: u64 = number.parse().ok()?;
            number.clear();
            total += n * match c {
                's' => 1,
                'm' => 60,
                'h' => 3600,
                'd' => 86_400,
                _ => return None,
            };
        }
    }
    if !number.is_empty() || total == 0 {
        return None;
    }
    Some(now + total * 1000)
}

fn clock(text: &str) -> Option<(i64, i64)> {
    let (h, m) = text.trim().split_once(':')?;
    let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some((h, m))
}

/// Where a message goes, for its card: a plugin has no read of a channel's
/// name without `servers.read`, so it says what kind of conversation.
fn room_words(room: &str) -> &'static str {
    if kit::text::is_dm(room) { "In a direct message" } else { "In a channel" }
}

/// `n` and the unit, the unit plural unless it is one.
fn plural(n: u64, unit: &str) -> String {
    if n == 1 { format!("1 {unit}") } else { format!("{n} {unit}s") }
}

fn when_words(at: u64, now: u64) -> String {
    let secs = at.saturating_sub(now) / 1000;
    match secs {
        0..=59 => format!("in {}", plural(secs, "second")),
        60..=3599 => format!("in {}", plural(secs / 60, "minute")),
        3600..=86_399 => format!("in {} {}", plural(secs / 3600, "hour"), plural(secs % 3600 / 60, "minute")),
        _ => format!("in {} {}", plural(secs / 86_400, "day"), plural(secs % 86_400 / 3600, "hour")),
    }
}

impl Scheduled {
    fn queue(&self) -> Vec<Item> {
        self.host.get("queue").unwrap_or_default()
    }

    fn keep(&mut self, mut queue: Vec<Item>) {
        queue.sort_by_key(|item| (item.at, item.n));
        self.host.put("queue", &queue);
        self.arm(&queue);
    }

    /// One timer, for the next message to come due.
    fn arm(&self, queue: &[Item]) {
        let Some(first) = queue.first() else {
            kit::post(method::TIMERS_CANCEL, json!({ "tag": "due" }));
            return;
        };
        let wait = first.at.saturating_sub(kit::now_ms()).clamp(1000, LONGEST_MS);
        kit::post(method::TIMERS_AFTER, json!({ "interval_ms": wait, "tag": "due" }));
    }

    /// Sends the first message that is due; drops the ones too late to send.
    fn send_due(&mut self) {
        let now = kit::now_ms();
        let grace = self.host.integer("grace").max(0) as u64 * 60_000;
        let mut queue = self.queue();
        let mut dropped = 0;
        queue.retain(|item| {
            let late = item.at + grace < now;
            dropped += usize::from(late);
            !late
        });
        if dropped > 0 {
            ui::toast(&format!("{dropped} scheduled message{} came due while Yapfast was closed and {} dropped", if dropped == 1 { "" } else { "s" }, if dropped == 1 { "was" } else { "were" }));
        }
        let most = self.host.integer("per_minute").clamp(1, 5) as usize;
        let minute = now / 60_000;
        self.fired.retain(|(at, _)| *at == minute);
        let allowed = next_allowed(&queue, &self.fired, now, most);
        if allowed.is_none() && queue.first().is_some_and(|item| item.at <= now) {
            // Every due one is in a conversation that sent its most this minute: wait for the next.
            self.host.put("queue", &queue);
            kit::post(method::TIMERS_AFTER, json!({ "interval_ms": 60_000 - now % 60_000 + 50, "tag": "due" }));
            return;
        }
        if let Some(index) = allowed {
            let item = queue.remove(index);
            self.fired.push((minute, item.room.clone()));
            self.host.put("queue", &queue);
            let tag = format!("sent:{}", item.n);
            match self.host.ask(method::MESSAGES_SEND, json!({ "room": item.room, "body": item.text }), &tag) {
                Some(answer) => self.sent(item, answer),
                None => {
                    self.sending.insert(tag, item);
                }
            }
            let queue = self.queue();
            // The next one due now waits its turn, so a burst stays inside the rate limit.
            match queue.first() {
                Some(next) if next.at <= now => kit::post(method::TIMERS_AFTER, json!({ "interval_ms": SPACING_MS, "tag": "due" })),
                _ if queue.iter().any(|item| item.at <= now) => kit::post(method::TIMERS_AFTER, json!({ "interval_ms": SPACING_MS, "tag": "due" })),
                _ => self.arm(&queue),
            }
        } else {
            self.keep(queue);
        }
    }
}

impl Scheduled {
    /// The composer's calendar button.
    fn draw(&self) {
        if self.host.boolean("button") {
            ui::set_slot("composer", ui::tree([ui::row([ui::icon_button("schedule", "calendar", "Schedule a message")])]));
        } else {
            ui::clear_slot("composer");
        }
    }

    /// How far east of UTC the computer's clock is now (`app.locale`, as
    /// Custom Timestamps reads it); UTC when the application doesn't say.
    fn offset_minutes(&mut self) -> i64 {
        match self.host.ask(method::APP_LOCALE, json!({}), "locale") {
            Some(HostReturn::Ok(locale)) => locale["utc_offset_minutes"].as_i64().unwrap_or(0),
            _ => 0,
        }
    }

    /// Adds a message to the queue; the words to answer with when it can't.
    fn add(&mut self, room: String, when: &str, text: String) -> Result<String, String> {
        let now = kit::now_ms();
        let Some(at) = parse_when(when, now, self.offset_minutes()) else {
            return Err("I couldn't read that time. Try 10m, 1h30m, 18:30 or 2026-12-24 09:00.".to_owned());
        };
        if at <= now {
            return Err("That time has passed.".to_owned());
        }
        let mut queue = self.queue();
        let n = queue.iter().map(|item| item.n).max().unwrap_or(0) + 1;
        queue.push(Item { n, room, text, at, tries: 0 });
        self.keep(queue);
        Ok(format!("Scheduled {}.", when_words(at, now)))
    }

    /// Equicord's "Scheduled Messages" modal: a card for each message with
    /// its Remove, Clear all, and what shows with none.
    fn show_list(&mut self) {
        let now = kit::now_ms();
        let queue = self.queue();
        let mut rows = vec![ui::row([ui::title("Scheduled Messages")])];
        if queue.is_empty() {
            rows.push(ui::row([ui::empty_state("calendar", "No scheduled messages", "Schedule one with /schedule or the calendar button beside the message box.")]));
        }
        for item in &queue {
            let sub = format!("{} \u{b7} {}", room_words(&item.room), when_words(item.at, now));
            rows.push(ui::row([ui::list_row("", &ui::clip(&item.text, 80), &sub, false, [ui::small(ui::danger(&format!("cancel.{}", item.n), "Remove"))])]));
        }
        let mut buttons = Vec::new();
        if !queue.is_empty() {
            buttons.push(ui::danger("clear", "Clear all"));
        }
        buttons.push(ui::primary("close", "Close"));
        rows.push(ui::end_buttons(buttons));
        self.dialog = Dialog::List;
        ui::dialog(ui::tree(rows));
    }

    /// Equicord's "Schedule Message" modal: who it is for, the schedule
    /// type (a delay in minutes or a specific time), its field, an error row
    /// when it can't be read, Cancel and Schedule.
    fn show_form(&mut self, room: String) {
        let (specific, when, text) = match std::mem::take(&mut self.dialog) {
            Dialog::Form { specific, when, text, .. } => (specific, when, text),
            _ => (false, String::new(), String::new()),
        };
        self.draw_form(room, specific, when, text, String::new());
    }

    fn draw_form(&mut self, room: String, specific: bool, when: String, text: String, error: String) {
        let place = if kit::text::is_dm(&room) { "a direct message" } else { "this channel" };
        let mut rows = vec![
            ui::row([ui::title("Schedule Message")]),
            ui::card([ui::text(&format!("Scheduling for: **{place}**"))]),
            ui::row([ui::caption("Schedule type")]),
            ui::row([ui::segmented("mode", &["Delay", "Specific Time"], if specific { "Specific Time" } else { "Delay" })]),
            ui::row([ui::caption(if specific { "Time" } else { "Delay (minutes)" })]),
            ui::row([ui::input("when", if specific { "18:30 or 2026-12-24 09:00" } else { "5" }, &when)]),
            ui::row([ui::caption("Message")]),
            ui::row([ui::input("text", "What to send", &text)]),
        ];
        if !error.is_empty() {
            rows.push(ui::row([ui::toned(ui::text(&error), "danger")]));
        }
        rows.push(ui::end_buttons([ui::secondary("cancel", "Cancel"), ui::primary("schedule", "Schedule")]));
        ui::dialog(ui::tree(rows));
        self.dialog = Dialog::Form { room, specific, when, text };
    }

    /// A press or a typed value in the dialog.
    fn dialog_input(&mut self, id: &str, value: String) {
        match &mut self.dialog {
            Dialog::Form { room, specific, when, text, .. } => match id {
                "when" => *when = value,
                "text" => *text = value,
                "mode" => {
                    let (room, text) = (room.clone(), text.clone());
                    self.draw_form(room, value == "Specific Time", String::new(), text, String::new());
                }
                "schedule" => {
                    let (room, specific, when, text) = (room.clone(), *specific, when.clone(), text.clone());
                    // A delay is typed in minutes, as the original's field.
                    let said = if !specific && when.trim().chars().all(|c| c.is_ascii_digit()) && !when.trim().is_empty() {
                        format!("{}m", when.trim())
                    } else {
                        when.clone()
                    };
                    let error = if text.trim().is_empty() {
                        Some("Please type the message to schedule.".to_owned())
                    } else {
                        match self.add(room.clone(), &said, text.clone()) {
                            Ok(done) => {
                                self.dialog = Dialog::None;
                                ui::clear_slot("dialog");
                                ui::toast(&done);
                                None
                            }
                            Err(why) if specific => Some(why),
                            Err(_) => Some("Please enter a valid delay (minimum 1 minute).".to_owned()),
                        }
                    };
                    if let Some(error) = error {
                        self.draw_form(room, specific, when, text, error);
                    }
                }
                "cancel" => {
                    self.dialog = Dialog::None;
                    ui::clear_slot("dialog");
                }
                _ => {}
            },
            Dialog::List => {
                let mut queue = self.queue();
                if id == "close" {
                    self.dialog = Dialog::None;
                    ui::clear_slot("dialog");
                    return;
                }
                if id == "clear" {
                    queue.clear();
                } else if let Some(n) = id.strip_prefix("cancel.").and_then(|n| n.parse::<u64>().ok()) {
                    queue.retain(|item| item.n != n);
                } else {
                    return;
                }
                self.keep(queue);
                self.show_list();
            }
            Dialog::None => {}
        }
    }

    /// What became of a send: a toast if wanted, and a refused one tried again
    /// later, a few times, so it isn't lost to a moment's rate limit.
    fn sent(&mut self, mut item: Item, answer: HostReturn) {
        let why = match answer {
            HostReturn::Ok(_) => {
                if self.host.boolean("toast") {
                    ui::toast(&format!("Sent a scheduled message: {}", ui::clip(&item.text, 60)));
                }
                return;
            }
            HostReturn::Denied { reason } => reason,
            HostReturn::Error { message } => message,
            HostReturn::Unsupported => "this Yapfast can't send for plugins".to_owned(),
            HostReturn::Pending { .. } => return,
        };
        item.tries += 1;
        if item.tries >= TRIES {
            ui::toast(&format!("Failed to send scheduled message \u{201c}{}\u{201d} after {TRIES} tries: {why}", ui::clip(&item.text, 120)));
            return;
        }
        ui::toast(&format!("Failed to send scheduled message, trying again in 30 seconds: {why}"));
        item.at = kit::now_ms() + RETRY_MS;
        let mut queue = self.queue();
        queue.push(item);
        self.keep(queue);
    }
}

impl Plugin for Scheduled {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.draw();
        // Whatever came due while Yapfast was closed is dealt with as it starts.
        self.send_due();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.draw();
        }
        for (tag, answer) in answers.replies {
            if let Some(item) = self.sending.remove(&tag) {
                self.sent(item, answer);
            }
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, subject, .. } if slot == "composer" && id == "schedule" => {
                if subject.is_empty() {
                    ui::toast("Open a conversation first.");
                } else {
                    self.show_form(subject);
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "dialog" => self.dialog_input(&id, value),
            Input::Dismissed { slot } if slot == "dialog" => self.dialog = Dialog::None,
            _ => {}
        }
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "due" {
            self.send_due();
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        match command.name.as_str() {
            "schedule" => {
                let text = command.required_string("text")?.to_owned();
                let Some(room) = command.room.clone() else {
                    return Ok(Reply::failed("Open a conversation first."));
                };
                let when = command.required_string("when")?.to_owned();
                Ok(match self.add(room, &when, text) {
                    Ok(done) => Reply::notice(done),
                    Err(why) => Reply::failed(why),
                })
            }
            "scheduled" => {
                self.show_list();
                Ok(Reply::None)
            }
            "unschedule" => {
                let mut queue = self.queue();
                let number = command.integer("number").unwrap_or(0);
                if number < 1 || number as usize > queue.len() {
                    return Ok(Reply::failed("There is no message with that number in /scheduled."));
                }
                queue.remove(number as usize - 1);
                self.keep(queue);
                Ok(Reply::notice("Cancelled."))
            }
            _ => Ok(Reply::None),
        }
    }
}

yapfast_plugin!(Scheduled);

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_767_225_600_000 + 3_600_000 * 10;

    #[test]
    fn a_conversation_sends_at_most_its_share_a_minute() {
        let item = |n: u64, room: &str| Item { n, room: room.into(), text: "x".into(), at: 0, tries: 0 };
        let queue = vec![item(1, "a"), item(2, "a"), item(3, "b")];
        let now = 120_000;
        let fired = vec![(2, "a".to_owned())];
        assert_eq!(next_allowed(&queue, &fired, now, 2), Some(0));
        assert_eq!(next_allowed(&queue, &fired, now, 1), Some(2), "a sent its one this minute");
        assert_eq!(next_allowed(&queue, &[(1, "a".to_owned())], now, 1), Some(0), "last minute doesn't count");
        assert_eq!(next_allowed(&queue[..2], &fired, now, 1), None);
    }

    #[test]
    fn delays_clock_times_and_dates() {
        assert_eq!(parse_when("10m", NOW, 0), Some(NOW + 600_000));
        assert_eq!(parse_when("1h30m", NOW, 0), Some(NOW + 5_400_000));
        assert_eq!(parse_when("2d", NOW, 0), Some(NOW + 172_800_000));
        assert_eq!(parse_when("18:30", NOW, 0), Some(1_767_225_600_000 + 18 * 3_600_000 + 30 * 60_000));
        assert_eq!(parse_when("09:00", NOW, 0), Some(1_767_225_600_000 + 86_400_000 + 9 * 3_600_000), "tomorrow, as 9:00 has passed");
        assert_eq!(parse_when("2026-01-02 00:00", NOW, 0), Some(1_767_225_600_000 + 86_400_000));
        assert_eq!(parse_when("soon", NOW, 0), None);
        assert_eq!(parse_when("10", NOW, 0), None);
        assert_eq!(parse_when("25:00", NOW, 0), None);
        // On a clock three hours east of UTC, 18:30 is 15:30 UTC, and a date is read the same way.
        assert_eq!(parse_when("18:30", NOW, 180), Some(1_767_225_600_000 + 15 * 3_600_000 + 30 * 60_000));
        assert_eq!(parse_when("2026-01-02 00:00", NOW, 180), Some(1_767_225_600_000 + 86_400_000 - 3 * 3_600_000));
        assert_eq!(parse_when("18:30", NOW, -300), Some(1_767_225_600_000 + 23 * 3_600_000 + 30 * 60_000));
    }
}
