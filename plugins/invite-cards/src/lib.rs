//! Invite Cards: a Discord invite link in a message gets a card under it with
//! the server's icon, name and member counts, and Join (or Joined, which opens
//! the server) beside Copy link.
//!
//! The owner's own feature (yapfast PR #342, "invite cards"); there is no
//! Vencord original. The cards follow that PR's behaviour: one card per
//! invite, ten at most per message; each invite is looked up once a session,
//! only when its message is on screen; an invite Discord doesn't know draws
//! Discord's invalid card; one that can't be looked up now draws nothing and
//! isn't remembered; Join is the person's own click and never the plugin's.

use std::collections::HashMap;

use kit::{Decorate, DecorateRequest, Decoration, Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::discord::Invite;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// The most invite cards a message shows, however many links it has.
pub const MESSAGE_CARDS: usize = 10;
/// The most rows and cells a drawing under a message takes, less a few spare.
const BUDGET: usize = 60;
/// The most invites remembered a session: a few hundred bytes each.
/// How long an invite that couldn't be looked up waits before it is asked again.
const RETRY_MS: u64 = 60_000;
const KEPT: usize = 600;
/// What the host says of an invite Discord doesn't know (10006, 50020).
const INVALID_WORDS: &str = "invalid or has expired";

/// The invite codes in a message's text: each once, in order, as a link that
/// ends at a space or at the brackets and quotes Markdown puts round it.
pub fn message_codes(content: &str) -> Vec<String> {
    let mut codes: Vec<String> = Vec::new();
    if !content.contains("discord") {
        return codes;
    }
    let ends = |c: char| c.is_whitespace() || "<>()[]\"'`|*,!".contains(c);
    for word in content.split(ends) {
        if let Some(code) = link_code(word)
            && !codes.contains(&code)
        {
            codes.push(code);
        }
        if codes.len() >= MESSAGE_CARDS {
            break;
        }
    }
    codes
}

/// The hosts whose `/invite/{code}` links Discord's client takes as invites,
/// besides discord.gg's `/{code}` (the host's and the PR's `link_code`).
const INVITE_HOSTS: [&str; 5] = ["discord.com", "discordapp.com", "canary.discord.com", "ptb.discord.com", "canary.discordapp.com"];

/// The code of one link: `discord.gg/x`, or `/invite/x` on discord.com and
/// discordapp.com (also canary./ptb.), over http or https, with or without
/// `www.`; a query or `#` is left off (the PR's `link_code`).
fn link_code(link: &str) -> Option<String> {
    let rest = link.strip_prefix("https://").or_else(|| link.strip_prefix("http://"))?;
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let (host, path) = rest.split_once('/')?;
    let path = if host.eq_ignore_ascii_case("discord.gg") {
        path
    } else if INVITE_HOSTS.iter().any(|known| host.eq_ignore_ascii_case(known)) {
        path.strip_prefix("invite/")?
    } else {
        return None;
    };
    let code = path.split(['?', '#']).next()?;
    // Discord's client allows one `/` or `.` after the code.
    let code = code.strip_suffix('/').or_else(|| code.strip_suffix('.')).unwrap_or(code);
    valid(code).then(|| code.to_owned())
}

/// Discord's invite codes and vanity codes: letters, digits and `-`, 1 to 64.
fn valid(code: &str) -> bool {
    !code.is_empty() && code.len() <= 64 && code.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// What is known of one invite.
#[derive(Clone, Debug, PartialEq)]
pub enum Card {
    /// Asked, not answered yet.
    Looking,
    /// Discord says there is no such invite (or it has expired).
    Invalid,
    Server(Invite),
}

/// Words with the counts, as the card's second line: `1,234 Online · 56,789 Members`.
pub fn counts_line(invite: &Invite, online: bool, members: bool) -> String {
    let mut parts = Vec::new();
    if online && let Some(count) = invite.online {
        parts.push(format!("{} Online", grouped(count)));
    }
    if members && let Some(count) = invite.members {
        parts.push(format!("{} {}", grouped(count), if count == 1 { "Member" } else { "Members" }));
    }
    parts.join(" \u{b7} ")
}

/// A number with its thousands separated by commas, as Discord writes counts.
pub fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// How many rows and cells a part of a tree takes.
fn nodes(value: &Value) -> usize {
    match value {
        Value::Object(map) => {
            usize::from(map.contains_key("kind") || map.contains_key("cells")) + ["cells", "rows"].iter().filter_map(|key| map.get(*key)).map(nodes).sum::<usize>()
        }
        Value::Array(values) => values.iter().map(nodes).sum(),
        _ => 0,
    }
}

/// What the person chose to see.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub header: bool,
    pub online: bool,
    pub members: bool,
    pub copy: bool,
}

/// One card, as Yapfast draws an embed: the line saying why it's there, the
/// server's icon, name and counts, and the buttons at the row's end.
pub fn card(code: &str, state: &Card, own: bool, sender: &str, look: Look, copied: bool) -> Value {
    let header = |sent: &str, got: &str| ui::muted(if own { sent } else { got });
    let mut cells = Vec::new();
    match state {
        Card::Looking => {
            if look.header {
                cells.push(ui::muted("Resolving invite"));
            }
            cells.push(ui::spinner("Looking up the invite\u{2026}"));
        }
        Card::Invalid => {
            if look.header {
                cells.push(header("You sent an invite, but", "You received an invite, but"));
            }
            cells.push(ui::toned(ui::heading("Invalid Invite"), "danger"));
            cells.push(ui::muted(&invalid_detail(own, sender)));
        }
        Card::Server(invite) => {
            if look.header {
                cells.push(header("You sent an invite to join a server", "You've been invited to join a server"));
            }
            let mut buttons = Vec::new();
            if look.copy {
                buttons.push(ui::icon_button(&format!("copy.{code}"), if copied { "check" } else { "copy" }, if copied { "Copied" } else { "Copy link" }));
            }
            let label = if invite.member { "Joined" } else { "Join" };
            let mut join = ui::button_kind(&format!("join.{code}"), label, if invite.member { "secondary" } else { "primary" });
            if invite.member {
                join = ui::tip(join, "Open the server");
            }
            buttons.push(join);
            let mut row = ui::list_row(invite.icon.as_deref().unwrap_or(""), &invite.name, &counts_line(invite, look.online, look.members), false, buttons);
            row["width"] = json!(50);
            cells.push(row);
        }
    }
    ui::embed("", cells)
}

/// The invalid card's detail line: who to ask for a new invite.
pub fn invalid_detail(own: bool, sender: &str) -> String {
    if own {
        "Try sending a new invite".to_owned()
    } else if sender.is_empty() {
        "Ask the sender for a new invite".to_owned()
    } else {
        format!("Ask {sender} for a new invite")
    }
}

/// The drawing for a message's invites, or none while none has anything to show.
pub fn drawing(cards: Vec<Value>) -> Option<Value> {
    let mut rows = Vec::new();
    let mut used = 0;
    for card in cards {
        let cost = nodes(&card);
        if used + cost > BUDGET {
            break;
        }
        used += cost;
        rows.push(card);
    }
    (!rows.is_empty()).then(|| ui::tree(rows))
}

#[derive(Default)]
struct InviteCards {
    host: Host,
    cards: HashMap<String, Card>,
    /// Oldest first, for the memory cap.
    order: Vec<String>,
    /// Invites that couldn't be looked up (Discord out of reach): drawn as
    /// nothing, and asked again after [`RETRY_MS`].
    failed: Vec<String>,
    /// The code whose Copy link was just pressed.
    copied: Option<String>,
}

impl InviteCards {
    fn look(&self) -> Look {
        Look {
            header: self.host.boolean("show_header"),
            online: self.host.boolean("show_online"),
            members: self.host.boolean("show_members"),
            copy: self.host.boolean("copy_button"),
        }
    }

    fn remember(&mut self, code: &str, card: Card) {
        if self.cards.insert(code.to_owned(), card).is_none() {
            self.order.push(code.to_owned());
            if self.order.len() > KEPT {
                let oldest = self.order.remove(0);
                self.cards.remove(&oldest);
            }
        }
    }

    fn forget(&mut self, code: &str) {
        self.cards.remove(code);
        self.order.retain(|kept| kept != code);
    }

    /// A lookup's answer: the card, Discord's invalid one, or nothing kept
    /// when Discord was out of reach.
    fn looked_up(&mut self, code: &str, answer: HostReturn) {
        match &answer {
            HostReturn::Error { message } if message.contains(INVALID_WORDS) => self.remember(code, Card::Invalid),
            _ => match kit::invite::answer(&answer) {
                Some(invite) => self.remember(code, Card::Server(invite)),
                None => {
                    // Not kept: no card now, asked again in a minute.
                    self.forget(code);
                    if self.failed.is_empty() {
                        kit::post(yapfast_pdk::wire::method::TIMERS_AFTER, json!({ "interval_ms": RETRY_MS, "tag": "retry" }));
                    }
                    if !self.failed.iter().any(|failed| failed == code) {
                        self.failed.push(code.to_owned());
                    }
                }
            },
        }
        kit::redecorate();
    }

    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Cards", [form(&["max_cards", "invalid_card", "own_messages"])]);
        rows.extend(ui::group("What a card shows", [form(&["show_header", "show_online", "show_members", "copy_button"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn ask(&mut self, code: &str) {
        self.remember(code, Card::Looking);
        if let Some(answer) = kit::invite::lookup(code).ask(&mut self.host, &format!("invite:{code}")) {
            self.looked_up(code, answer);
        }
    }
}

impl Decorate for InviteCards {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        // Discord's own text, so an invite inside a masked link counts; an older host sends only `body`.
        let text = if request.body_raw.is_empty() { &request.body } else { &request.body_raw };
        if text.is_empty() || (request.own && !self.host.boolean("own_messages")) {
            return None;
        }
        let max = (self.host.integer("max_cards").clamp(1, MESSAGE_CARDS as i64)) as usize;
        let mut codes = message_codes(text);
        codes.truncate(max);
        let (look, invalid) = (self.look(), self.host.boolean("invalid_card"));
        let mut cards = Vec::new();
        for code in codes {
            if self.failed.contains(&code) {
                continue;
            }
            if !self.cards.contains_key(&code) {
                self.ask(&code);
            }
            match self.cards.get(&code) {
                Some(Card::Invalid) if !invalid => {}
                Some(state) => {
                    let copied = self.copied.as_deref() == Some(code.as_str());
                    cards.push(card(&code, state, request.own, &request.author_name, look, copied));
                }
                None => {}
            }
        }
        drawing(cards).and_then(|tree| Decoration::card(tree).into_answer())
    }
}

impl Plugin for InviteCards {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            self.page();
            kit::redecorate();
        }
        for (tag, answer) in answers.replies {
            if let Some(code) = tag.strip_prefix("invite:") {
                self.looked_up(code, answer);
            }
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let kind = event.kind().to_string();
        if kind != "server_join" && kind != "server_remove" {
            return Ok(());
        }
        // A server joined (by a card's Join, or any way) or left: the cards
        // of its invites say Joined or Join again.
        let server = event.payload()["server"].as_str().unwrap_or_default().to_owned();
        let mut changed = false;
        for card in self.cards.values_mut() {
            if let Card::Server(invite) = card
                && invite.server == server
            {
                invite.member = kind == "server_join";
                changed = true;
            }
        }
        if changed {
            kit::redecorate();
        }
        Ok(())
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        if tag == "uncopy" && self.copied.take().is_some() {
            kit::redecorate();
        }
        if tag == "retry" && !self.failed.is_empty() {
            self.failed.clear();
            kit::redecorate();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, .. } if slot == "message" => {
                if let Some(code) = id.strip_prefix("join.") {
                    // The person's own click: the server opens when they are in
                    // it, else Join a Server shows the invite and they join there.
                    let _ = kit::invite::open(code).done();
                } else if let Some(code) = id.strip_prefix("copy.") {
                    if kit::Request::new(yapfast_pdk::wire::method::CLIPBOARD_WRITE, json!({ "text": format!("https://discord.gg/{code}") })).done() {
                        self.copied = Some(code.to_owned());
                        kit::post(yapfast_pdk::wire::method::TIMERS_AFTER, json!({ "interval_ms": 2000, "tag": "uncopy" }));
                        kit::redecorate();
                    }
                }
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                let _ = (id, value);
            }
            _ => {}
        }
    }
}

yapfast_plugin!(InviteCards);
kit::export!(decorate: InviteCards);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_invite_in_a_message_once() {
        assert_eq!(
            message_codes("join https://discord.gg/abc, or <https://discord.com/invite/xyz> [here](https://discord.gg/abc) https://discord.gg/abc."),
            ["abc", "xyz"]
        );
        assert!(message_codes("no links here").is_empty());
        assert!(message_codes("https://discord.com/channels/1/2").is_empty());
        assert!(message_codes("discord.gg/abc").is_empty());
        assert_eq!(message_codes("https://discord.gg/abc?event=1"), ["abc"]);
        assert!(message_codes("https://discordapp.com/invite/a-b_c").is_empty());
        assert_eq!(message_codes("https://discordapp.com/invite/a-b"), ["a-b"]);
        assert_eq!(message_codes("https://www.discord.gg/abc https://PTB.discord.com/invite/p1 https://canary.discordapp.com/invite/c1"), ["abc", "p1", "c1"]);
        assert_eq!(message_codes("http://discord.GG/up"), ["up"]);
        assert_eq!(message_codes("[join](https://discord.gg/masked)"), ["masked"]);
        assert!(message_codes(&format!("https://discord.gg/{}", "a".repeat(65))).is_empty());
    }

    #[test]
    fn the_invalid_card_names_the_sender() {
        assert_eq!(invalid_detail(false, "Ada"), "Ask Ada for a new invite");
        assert_eq!(invalid_detail(false, ""), "Ask the sender for a new invite");
        assert_eq!(invalid_detail(true, "Ada"), "Try sending a new invite");
    }

    #[test]
    fn at_most_ten() {
        let body: String = (0..14).map(|n| format!("https://discord.gg/code{n:02} ")).collect();
        assert_eq!(message_codes(&body).len(), MESSAGE_CARDS);
    }

    #[test]
    fn counts_are_written_as_discord_writes_them() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(1_234_567), "1,234,567");
        let invite = Invite { online: Some(1), members: Some(1), ..Invite::default() };
        assert_eq!(counts_line(&invite, true, true), "1 Online \u{b7} 1 Member");
        assert_eq!(counts_line(&invite, false, true), "1 Member");
        assert_eq!(counts_line(&Invite::default(), true, true), "");
    }
}
