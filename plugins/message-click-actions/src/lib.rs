//! Message Click Actions: click or double-click a message, with the keys you choose held, to reply, edit,
//! react, pin, delete, quote or copy something of it.
//!
//! Ports of Vencord's and Equicord's MessageClickActions (GPL-3.0-or-later, Ven, keircn, ZcraftElite, omaw)
//! and BetterDiscord's MessageUtilities (DevilBro). The originals patch the message row's click handler;
//! here `message_click` hands over the click with the keys held, and each action is one host call.
//! Not here: what Yapfast has (its keys on a focused message, Up to edit the last), triple clicks and held
//! Backspace/Delete (the event has neither), see port.json.

use std::collections::{HashMap, VecDeque};

use kit::message::MessageClick;
use kit::{Host, form, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Extra reaction emoji that fit: Yapfast lets a plugin send, edit, delete or react five times in ten seconds, so the
/// first emoji plus four more. (Equicord allows 8 extras; Discord's own limit is why it pauses between them.)
const MOST_EXTRA_EMOJI: usize = 4;
const REACT_GAP_MS: u64 = 300;

const INTRO: &str = "Yapfast already has keys for a message: Alt+Up steps onto one, then R replies, E edits, Delete deletes, C copies, F forwards, P pins, and Up in an empty message box edits your last. This adds the clicks. Bind a key for \"Clear the message box\" in Settings > Keybinds (BetterDiscord's Escape does it).";

const SECTIONS: &[(&str, &[&str])] = &[
    ("Double-click", &["double_click_action", "double_click_others_action", "double_click_modifier"]),
    (
        "Click with keys held",
        &["single_click_action", "single_click_modifier", "single_click_others_action", "single_click_others_modifier", "click_timeout"],
    ),
    ("More click actions", &["extra"]),
    ("React and quote", &["react_emoji", "add_additional_reacts", "additional_react_emojis", "quote_with_reply"]),
    ("Where and feedback", &["disable_in_dms", "toasts"]),
];

/// What a click does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Reply,
    Edit,
    EditReply,
    React,
    Pin,
    Delete,
    CopyText,
    CopyRaw,
    CopyLink,
    CopyId,
    CopyUserId,
    Quote,
}

impl Action {
    /// `None` for "none" and for anything this build doesn't know.
    pub fn parse(word: &str) -> Option<Action> {
        Some(match word {
            "reply" => Action::Reply,
            "edit" => Action::Edit,
            "edit_reply" => Action::EditReply,
            "react" => Action::React,
            "pin" => Action::Pin,
            "delete" => Action::Delete,
            "copy_text" => Action::CopyText,
            "copy_raw" => Action::CopyRaw,
            "copy_link" => Action::CopyLink,
            "copy_id" => Action::CopyId,
            "copy_user_id" => Action::CopyUserId,
            "quote" => Action::Quote,
            _ => return None,
        })
    }
}

/// The keys held: exactly these, and no others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

impl Keys {
    /// `"ctrl+shift"`, `"alt"`, `"none"`...
    pub fn parse(word: &str) -> Keys {
        let mut keys = Keys::default();
        for part in word.split('+') {
            match part.trim() {
                "ctrl" => keys.ctrl = true,
                "shift" => keys.shift = true,
                "alt" => keys.alt = true,
                "meta" => keys.meta = true,
                _ => {}
            }
        }
        keys
    }

    pub fn of(click: &MessageClick) -> Keys {
        Keys { ctrl: click.ctrl, shift: click.shift, alt: click.alt, meta: click.meta }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Any,
    Own,
    Others,
}

impl Whose {
    pub fn parse(word: &str) -> Whose {
        match word {
            "own" => Whose::Own,
            "others" => Whose::Others,
            _ => Whose::Any,
        }
    }

    pub fn fits(self, own: bool) -> bool {
        match self {
            Whose::Any => true,
            Whose::Own => own,
            Whose::Others => !own,
        }
    }
}

/// One mapping: a click (1 or 2), the keys, whose message, the action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub clicks: u8,
    pub keys: Keys,
    pub whose: Whose,
    pub action: Action,
}

impl Rule {
    pub fn fits(&self, click: &MessageClick) -> bool {
        self.clicks == click.clicks.min(2) && self.keys == Keys::of(click) && self.whose.fits(click.own)
    }
}

/// The settings as the rules they stand for, in the order they win: the "More click actions" rows first, then
/// the double-click settings, then the held-key click settings.
pub fn rules(host: &Host) -> Vec<Rule> {
    let mut out = Vec::new();
    for row in host.rows("extra") {
        if !kit::flag(&row, "on", true) {
            continue;
        }
        if let Some(action) = Action::parse(&kit::field(&row, "action")) {
            out.push(Rule {
                clicks: if kit::field(&row, "clicks") == "single" { 1 } else { 2 },
                keys: Keys::parse(&kit::field(&row, "keys")),
                whose: Whose::parse(&kit::field(&row, "whose")),
                action,
            });
        }
    }
    let both = |out: &mut Vec<Rule>, clicks: u8, own: &str, others: &str, own_keys: &str, others_keys: &str| {
        for (action, keys, whose) in [(own, own_keys, Whose::Own), (others, others_keys, Whose::Others)] {
            if let Some(action) = Action::parse(&host.string(action)) {
                out.push(Rule { clicks, keys: Keys::parse(&host.string(keys)), whose, action });
            }
        }
    };
    both(&mut out, 2, "double_click_action", "double_click_others_action", "double_click_modifier", "double_click_modifier");
    both(&mut out, 1, "single_click_action", "single_click_others_action", "single_click_modifier", "single_click_others_modifier");
    out
}

/// What a click does: the first rule that fits.
pub fn pick(rules: &[Rule], click: &MessageClick) -> Option<Action> {
    rules.iter().find(|rule| rule.fits(click)).map(|rule| rule.action)
}

/// A single click that a double-click rule with the same keys could be the start of: it waits for the second.
pub fn waits(rules: &[Rule], click: &MessageClick) -> bool {
    click.clicks < 2 && rules.iter().any(|rule| rule.clicks == 2 && rule.keys == Keys::of(click) && rule.whose.fits(click.own))
}

/// Whether `click` is the second of two plain clicks on one message with the same keys, `window` ms apart at most.
pub fn second_of_two(last: Option<&(String, u64, Keys)>, click: &MessageClick, now: u64, window: u64) -> bool {
    last.is_some_and(|(message, at, keys)| *message == click.message && *keys == Keys::of(click) && now.saturating_sub(*at) <= window)
}

/// The id Discord knows a message by.
pub fn bare(message: &str) -> &str {
    message.strip_prefix("d:").unwrap_or(message)
}

/// `discord:<guild>:<channel>` as the web address Discord copies.
pub fn link(room: &str, message: &str) -> Option<String> {
    let rest = room.strip_prefix("discord:")?;
    let (guild, channel) = rest.split_once(':')?;
    if guild.is_empty() || channel.is_empty() {
        return None;
    }
    Some(format!("https://discord.com/channels/{guild}/{channel}/{}", bare(message)))
}

pub fn is_dm(room: &str) -> bool {
    room.starts_with("discord:@me:")
}

/// An emoji as `messages.react` takes it: a character stays, `<:name:id>`, `<a:name:id>` and `:name:id` become `name:id`.
pub fn emoji(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let inner = text.trim_start_matches('<').trim_end_matches('>');
    let inner = inner.strip_prefix(':').unwrap_or(inner);
    let inner = match inner.strip_prefix("a:") {
        Some(rest) if rest.contains(':') => rest,
        _ => inner,
    };
    if let Some((name, id)) = inner.split_once(':')
        && !name.is_empty()
        && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
        && !id.is_empty()
        && id.chars().all(|c| c.is_ascii_digit())
    {
        return Some(format!("{name}:{id}"));
    }
    Some(text.to_owned())
}

/// The emoji a React does, the first toggled and the rest added.
pub fn reactions(primary: &str, more: bool, extra: &str) -> Vec<String> {
    let extra = if more { extra } else { "" };
    let mut out: Vec<String> = Vec::new();
    for one in std::iter::once(primary).chain(extra.split(|c: char| c.is_whitespace() || c == ',')) {
        if let Some(one) = emoji(one)
            && !out.contains(&one)
            && out.len() <= MOST_EXTRA_EMOJI
        {
            out.push(one);
        }
    }
    out
}

/// A message as a quote, each line led by `> `.
pub fn quote(body: &str) -> String {
    body.lines().map(|line| format!("> {line}\n")).collect()
}

/// `text` as it must be written after `draft`: a quote starts its own line.
pub fn after_draft(draft: &str, text: &str) -> String {
    if draft.is_empty() || draft.ends_with('\n') { text.to_owned() } else { format!("\n{text}") }
}

/// What a call's answer does when it comes.
enum Job {
    /// Nothing, however it goes: a failed call is quiet.
    Quiet,
    /// A toast (words, icon) when it worked.
    Say(&'static str, &'static str),
    /// The message wanted before the action can finish.
    Get { room: String, message: String, action: Action, own: bool },
    /// The draft, to start a quote on its own line.
    Draft { room: String, text: String },
}

#[derive(Default)]
struct MessageClickActions {
    host: Host,
    room: String,
    jobs: HashMap<String, Job>,
    count: u64,
    /// A click waiting to see whether a second follows: its id, room, click and action.
    waiting: Option<(u64, String, MessageClick, Action)>,
    /// The message last double-clicked and when, so the single release after it is not a click of its own.
    doubled: Option<(String, u64)>,
    /// The last plain click: its message, when and keys. Builds before the double-click fix never send a double
    /// click on a message's text (its text takes the press), only two clicks, so two on one message close together
    /// with a double-click rule for them count as one.
    last_click: Option<(String, u64, Keys)>,
    /// Reactions still to add, one every [`REACT_GAP_MS`].
    reacting: VecDeque<(String, String, String)>,
}

impl MessageClickActions {
    fn page(&self) {
        let mut rows = Vec::new();
        if rules(&self.host).iter().any(|rule| rule.action == Action::Delete) {
            rows.push(ui::row([ui::toned(
                ui::icon_text("trash", "A click is set to Delete: the message goes at once, with no question and no undo."),
                "warning",
            )]));
        }
        rows.push(ui::row([ui::muted(INTRO)]));
        rows.extend(form::sections(SECTIONS));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn tag(&mut self) -> String {
        self.count += 1;
        format!("job:{}", self.count)
    }

    /// A call whose answer may come now or in a later batch; either way it reaches [`Self::reply`].
    fn call(&mut self, method: &str, payload: Value, job: Job) {
        let tag = self.tag();
        self.jobs.insert(tag.clone(), job);
        if let Some(answer) = self.host.ask(method, payload, &tag) {
            self.reply(&tag, answer);
        }
    }

    fn say(&self, words: &str, icon: &str) {
        if self.host.boolean("toasts") {
            ui::toast_icon(words, icon);
        }
    }

    fn copy(&mut self, text: String, words: &'static str) {
        self.call(method::CLIPBOARD_WRITE, json!({ "text": text }), Job::Say(words, "copy"));
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let Some(job) = self.jobs.remove(tag) else { return };
        match (job, answer) {
            (Job::Say(words, icon), HostReturn::Ok(_)) => self.say(words, icon),
            (Job::Get { room, message, action, own }, HostReturn::Ok(found)) => self.with_message(&room, &message, action, own, &found),
            (Job::Draft { room, text }, answer) => {
                let draft = match answer {
                    HostReturn::Ok(Value::String(draft)) => draft,
                    _ => String::new(),
                };
                kit::post(method::COMPOSER_INSERT, json!({ "room": room, "text": after_draft(&draft, &text) }));
            }
            _ => {}
        }
    }

    fn click(&mut self, event: &Event) {
        let Some(click) = MessageClick::read(event.payload()) else { return };
        let Some(room) = event.room().filter(|room| !room.is_empty()).map(str::to_owned) else { return };
        if self.host.boolean("disable_in_dms") && is_dm(&room) {
            return;
        }
        let rules = rules(&self.host);
        let now = event.at();
        let window = self.host.integer("click_timeout").max(100) as u64 + 200;
        if click.double() {
            self.waiting = None;
            self.last_click = None;
            self.doubled = Some((click.message.clone(), now));
            if let Some(action) = pick(&rules, &click) {
                self.run(&room, &click, action);
            }
            return;
        }
        // A double-click also sends its second release as a single click (1, 2, 1): that one is not a click.
        if self.doubled.as_ref().is_some_and(|(message, at)| *message == click.message && now.saturating_sub(*at) < window) {
            return;
        }
        // Two plain clicks on the message's text with no double-click told between them are a double-click.
        let second = second_of_two(self.last_click.as_ref(), &click, now, window);
        self.last_click = (!second).then(|| (click.message.clone(), now, Keys::of(&click)));
        if second {
            let twice = MessageClick { clicks: 2, ..click.clone() };
            if let Some(action) = pick(&rules, &twice) {
                self.waiting = None;
                self.doubled = Some((click.message.clone(), now));
                self.run(&room, &twice, action);
                return;
            }
            self.last_click = Some((click.message.clone(), now, Keys::of(&click)));
        }
        let Some(action) = pick(&rules, &click) else { return };
        if waits(&rules, &click) {
            self.count += 1;
            let id = self.count;
            self.waiting = Some((id, room, click, action));
            let _ = timers::after(self.host.integer("click_timeout").clamp(100, 1000) as u64, &format!("click:{id}"));
        } else {
            self.run(&room, &click, action);
        }
    }

    fn run(&mut self, room: &str, click: &MessageClick, action: Action) {
        let message = click.message.as_str();
        match action {
            Action::Reply => kit::post(method::DISCORD_START_REPLY, json!({ "room": room, "message": message })),
            Action::Edit => {
                if click.own {
                    kit::post(method::DISCORD_START_EDIT, json!({ "room": room, "message": message }));
                }
            }
            Action::EditReply => {
                let method = if click.own { method::DISCORD_START_EDIT } else { method::DISCORD_START_REPLY };
                kit::post(method, json!({ "room": room, "message": message }));
            }
            Action::React => self.react(room, message),
            Action::Delete => self.call(method::MESSAGES_DELETE, json!({ "room": room, "message": message }), Job::Say("Message deleted", "trash")),
            Action::CopyLink => {
                if let Some(link) = link(room, message) {
                    self.copy(link, "Link copied");
                }
            }
            Action::CopyId => self.copy(bare(message).to_owned(), "Message ID copied"),
            Action::Pin | Action::CopyText | Action::CopyRaw | Action::CopyUserId | Action::Quote => {
                let job = Job::Get { room: room.to_owned(), message: message.to_owned(), action, own: click.own };
                self.call(method::MESSAGES_GET, json!({ "room": room, "message": message }), job);
            }
        }
    }

    fn react(&mut self, room: &str, message: &str) {
        let list = reactions(&self.host.string("react_emoji"), self.host.boolean("add_additional_reacts"), &self.host.string("additional_react_emojis"));
        let mut list = list.into_iter();
        let Some(first) = list.next() else { return };
        // The first toggles, as a click on the chip does; the rest only add, a pause apart.
        kit::post(method::MESSAGES_REACT, json!({ "room": room, "message": message, "emoji": first }));
        let had = self.reacting.is_empty();
        for more in list {
            self.reacting.push_back((room.to_owned(), message.to_owned(), more));
        }
        if had && !self.reacting.is_empty() {
            let _ = timers::after(REACT_GAP_MS, "react");
        }
    }

    /// The action that needed the message, now that it is here.
    fn with_message(&mut self, room: &str, message: &str, action: Action, _own: bool, found: &Value) {
        let text = |key: &str| found[key].as_str().unwrap_or_default().to_owned();
        match action {
            Action::Pin => {
                let pinned = found["pinned"].as_bool().unwrap_or(false);
                let (words, icon) = if pinned { ("Message unpinned", "pin-off") } else { ("Message pinned", "pin") };
                self.call(method::MESSAGES_PIN, json!({ "room": room, "message": message, "pinned": !pinned }), Job::Say(words, icon));
            }
            Action::CopyText => {
                let body = text("body");
                if !body.is_empty() {
                    self.copy(body, "Text copied");
                }
            }
            Action::CopyRaw => {
                let raw = text("body_raw");
                let raw = if raw.is_empty() { text("body") } else { raw };
                if !raw.is_empty() {
                    self.copy(raw, "Raw text copied");
                }
            }
            Action::CopyUserId => {
                let id = found["author"]["id"].as_str().unwrap_or_default();
                // The person's id is the bare Discord snowflake, whatever shape the window keeps it in.
                let id = id.rsplit(':').next().unwrap_or(id).to_owned();
                if !id.is_empty() {
                    self.copy(id, "User ID copied");
                }
            }
            Action::Quote => {
                let body = text("body");
                let quoted = quote(&body);
                if quoted.is_empty() {
                    return;
                }
                if self.host.boolean("quote_with_reply") {
                    kit::post(method::DISCORD_START_REPLY, json!({ "room": room, "message": message }));
                }
                self.call(method::COMPOSER_GET_DRAFT, json!({ "room": room }), Job::Draft { room: room.to_owned(), text: quoted });
            }
            _ => {}
        }
    }
}

impl Plugin for MessageClickActions {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, so a click finds the settings kept.
        self.host.read_all();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.page();
        }
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match event.kind().as_str() {
            "message_click" => self.click(&event),
            "room_selected" => self.room = event.room().unwrap_or_default().to_owned(),
            _ => {}
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "react" {
            if let Some((room, message, emoji)) = self.reacting.pop_front() {
                kit::post(method::MESSAGES_REACT, json!({ "room": room, "message": message, "emoji": emoji, "add": true }));
            }
            if !self.reacting.is_empty() {
                let _ = timers::after(REACT_GAP_MS, "react");
            }
        } else if let Some(id) = tag.strip_prefix("click:").and_then(|id| id.parse::<u64>().ok())
            && self.waiting.as_ref().is_some_and(|(waiting, ..)| *waiting == id)
            && let Some((_, room, click, action)) = self.waiting.take()
        {
            self.run(&room, &click, action);
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Keybind { action } if action == "clear_draft" && !self.room.is_empty() => {
                kit::post(method::COMPOSER_SET_DRAFT, json!({ "room": self.room, "body": "" }));
            }
            _ => {}
        }
    }
}

yapfast_plugin!(MessageClickActions);

#[cfg(test)]
mod tests {
    use super::*;

    fn click(clicks: u8, own: bool, keys: &str) -> MessageClick {
        let held = Keys::parse(keys);
        MessageClick { message: "d:1".into(), clicks, own, ctrl: held.ctrl, shift: held.shift, alt: held.alt, meta: held.meta }
    }

    fn rule(clicks: u8, keys: &str, whose: Whose, action: Action) -> Rule {
        Rule { clicks, keys: Keys::parse(keys), whose, action }
    }

    #[test]
    fn manifest_parses_and_the_page_shows_every_setting() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(manifest["settings"].is_array());
        assert!(form::missing(MANIFEST, SECTIONS).is_empty(), "{:?}", form::missing(MANIFEST, SECTIONS));
    }

    #[test]
    fn every_action_in_the_manifest_is_known() {
        let manifest: Value = yapfast_pdk::json::from_str(MANIFEST).unwrap();
        let setting = manifest["settings"].as_array().unwrap().iter().find(|s| s["key"] == "double_click_action").unwrap();
        for option in setting["options"].as_array().unwrap() {
            let value = option["value"].as_str().unwrap();
            assert!(value == "none" || Action::parse(value).is_some(), "{value}");
        }
        assert!(Action::parse("none").is_none() && Action::parse("fly").is_none());
    }

    #[test]
    fn keys_are_exact() {
        assert_eq!(Keys::parse("ctrl+shift"), Keys { ctrl: true, shift: true, alt: false, meta: false });
        assert_eq!(Keys::parse("none"), Keys::default());
        let rules = [rule(2, "none", Whose::Own, Action::Edit)];
        assert_eq!(pick(&rules, &click(2, true, "")), Some(Action::Edit));
        assert_eq!(pick(&rules, &click(2, true, "shift")), None);
        assert_eq!(pick(&rules, &click(2, false, "")), None);
        assert_eq!(pick(&rules, &click(1, true, "")), None);
    }

    #[test]
    fn the_first_rule_wins() {
        let rules = [rule(2, "alt", Whose::Any, Action::Pin), rule(2, "alt", Whose::Own, Action::Delete)];
        assert_eq!(pick(&rules, &click(2, true, "alt")), Some(Action::Pin));
    }

    #[test]
    fn a_click_waits_only_for_a_double_click_on_the_same_keys() {
        let rules = [rule(1, "alt", Whose::Any, Action::Pin), rule(2, "alt", Whose::Any, Action::Reply), rule(1, "shift", Whose::Any, Action::Pin)];
        assert!(waits(&rules, &click(1, false, "alt")));
        assert!(!waits(&rules, &click(1, false, "shift")));
        assert!(!waits(&rules, &click(2, false, "alt")));
    }

    #[test]
    fn two_clicks_close_together_on_one_message_are_a_pair() {
        let first = ("d:1".to_owned(), 1000, Keys::default());
        assert!(second_of_two(Some(&first), &click(1, false, ""), 1400, 500));
        assert!(!second_of_two(None, &click(1, false, ""), 1400, 500));
        assert!(!second_of_two(Some(&first), &click(1, false, ""), 1600, 500), "too late");
        assert!(!second_of_two(Some(&first), &click(1, false, "alt"), 1400, 500), "other keys");
        let other = ("d:2".to_owned(), 1000, Keys::default());
        assert!(!second_of_two(Some(&other), &click(1, false, ""), 1400, 500), "another message");
    }

    #[test]
    fn links_and_ids() {
        assert_eq!(link("discord:11:22", "d:33").as_deref(), Some("https://discord.com/channels/11/22/33"));
        assert_eq!(link("discord:@me:22", "d:33").as_deref(), Some("https://discord.com/channels/@me/22/33"));
        assert_eq!(link("!matrix:server", "e:1"), None);
        assert_eq!(bare("d:33"), "33");
        assert!(is_dm("discord:@me:5") && !is_dm("discord:1:5"));
    }

    #[test]
    fn emoji_shapes() {
        assert_eq!(emoji(" 💀 ").as_deref(), Some("💀"));
        assert_eq!(emoji("<:pog:123>").as_deref(), Some("pog:123"));
        assert_eq!(emoji("<a:dance:9>").as_deref(), Some("dance:9"));
        assert_eq!(emoji(":pog:123").as_deref(), Some("pog:123"));
        assert_eq!(emoji("pog:123").as_deref(), Some("pog:123"));
        assert_eq!(emoji("  "), None);
    }

    #[test]
    fn reactions_are_distinct_and_capped() {
        assert_eq!(reactions("💀", false, "👍"), ["💀"]);
        assert_eq!(reactions("💀", true, "👍, 💀 <:a:1>\n👍"), ["💀", "👍", "a:1"]);
        let many = (0..30).map(|n| format!("e{n}:{n}")).collect::<Vec<_>>().join(" ");
        assert_eq!(reactions("💀", true, &many).len(), MOST_EXTRA_EMOJI + 1);
        assert!(reactions("", false, "").is_empty());
    }

    #[test]
    fn quotes_lead_each_line_and_start_their_own_line() {
        assert_eq!(quote("a\nb"), "> a\n> b\n");
        assert_eq!(quote(""), "");
        assert_eq!(after_draft("hi", "> a\n"), "\n> a\n");
        assert_eq!(after_draft("", "> a\n"), "> a\n");
        assert_eq!(after_draft("hi\n", "> a\n"), "> a\n");
    }

    #[test]
    fn whose_fits() {
        assert!(Whose::Any.fits(true) && Whose::Any.fits(false));
        assert!(Whose::Own.fits(true) && !Whose::Own.fits(false));
        assert!(Whose::Others.fits(false) && !Whose::Others.fits(true));
    }
}
