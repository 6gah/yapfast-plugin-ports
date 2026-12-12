//! Blur NSFW: pictures in age-restricted channels stay covered until clicked.
//!
//! Re-implemented from the behaviour of Vencord's BlurNSFW (GPL-3.0) and
//! BetterDiscord's BlurNSFW; no code of either is used. A decoration answer of
//! `blur_media` covers a row's pictures under Yapfast's spoiler cover until the
//! person clicks one; a room says whether it is age-restricted.

mod channels;

use std::collections::HashMap;

use channels::{Channels, channel_of, ids};
use kit::{Decorate, DecorateRequest, Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Blur {
    host: Host,
    nsfw: HashMap<String, bool>,
    /// The two id settings, as lists: Ignored Channels and Also these channels.
    ignored: Vec<String>,
    listed: Vec<String>,
    channels: Channels,
}

impl Blur {
    fn is_nsfw(&mut self, room: &str) -> bool {
        if let Some(known) = self.nsfw.get(room) {
            return *known;
        }
        let answer = match self.host.ask(method::ROOMS_GET, json!({ "room": room }), "room") {
            Some(HostReturn::Ok(room)) => room["nsfw"].as_bool(),
            _ => None,
        };
        // An answer that didn't come in time is asked again next row.
        if let Some(nsfw) = answer {
            self.nsfw.insert(room.to_owned(), nsfw);
        }
        answer.unwrap_or(false)
    }

    /// Whether this row's pictures are covered.
    fn covers(&mut self, room: &str, own: bool) -> bool {
        if own && !self.host.boolean("own") {
            return false;
        }
        if kit::text::is_dm(room) {
            return self.host.boolean("dms");
        }
        // The original's ignored channels: never covered, whatever else says.
        let channel = channel_of(room);
        if self.ignored.iter().any(|id| id == channel) {
            return false;
        }
        match self.host.string("where").as_str() {
            "all" => true,
            "listed" => self.listed.iter().any(|id| id == channel) || self.is_nsfw(room),
            _ => self.is_nsfw(room),
        }
    }

    /// The id settings read again, after a change or at start.
    fn read_lists(&mut self) {
        self.ignored = ids(&self.host.string("ignored"));
        self.listed = ids(&self.host.string("channels"));
    }

    /// BetterDiscord's "Blur Media" on a channel's menu: a covered channel
    /// stops being covered, an uncovered one starts. It comes off the list
    /// that covered it (or goes on Ignored Channels), or goes on Also these
    /// channels (with the choice widened to listed ones, which still covers
    /// every age-restricted channel).
    fn toggle_channel(&mut self, room: &str) {
        let channel = channel_of(room).to_owned();
        if channel.is_empty() {
            return;
        }
        let covered = self.covers(room, false);
        if covered {
            if self.listed.contains(&channel) {
                self.listed.retain(|id| *id != channel);
                channels::store(&mut self.host, "channels", &self.listed);
            }
            if self.covers(room, false) {
                self.ignored.push(channel);
                channels::store(&mut self.host, "ignored", &self.ignored);
            }
            ui::toast("Media here shows without a cover now");
        } else {
            if self.ignored.contains(&channel) {
                self.ignored.retain(|id| *id != channel);
                channels::store(&mut self.host, "ignored", &self.ignored);
            }
            if !self.covers(room, false) {
                if self.host.string("where") == "nsfw" {
                    self.host.set("where", "listed");
                }
                self.listed.push(channel);
                channels::store(&mut self.host, "channels", &self.listed);
            }
            ui::toast("Media here is blurred now");
        }
        kit::redecorate();
        self.page();
    }

    /// The settings page: the manifest's rows, with the channel lists picked
    /// by name (and their servers' icons) where the original types ids.
    fn page(&self) {
        let mut rows = vec![ui::row([ui::settings_form(&["where"])])];
        if self.host.string("where") == "listed" {
            rows.extend(self.channels.rows("channels", "Also these channels", "", "None yet: only age-restricted channels are covered.", &self.listed));
        }
        rows.push(ui::row([ui::settings_form(&["dms", "own"])]));
        rows.extend(self.channels.rows(
            "ignored",
            "Ignored Channels",
            "Channels to not blur attachments in, whatever else says.",
            "None yet.",
            &self.ignored,
        ));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Decorate for Blur {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        self.covers(&request.room, request.own).then(|| json!({ "blur_media": true }))
    }
}

impl Plugin for Blur {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.host.read_all();
        self.read_lists();
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in &answers.replies {
            if tag == channels::SERVERS_TAG && self.channels.servers_answered(answer) {
                redraw = true;
            }
        }
        if answers.touched() {
            self.read_lists();
            kit::redecorate();
            redraw = true;
        }
        if redraw {
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Menu { action, target } = &input {
            if action == "channel" {
                self.toggle_channel(target);
            }
            return;
        }
        let Input::Widget { slot, id, value, .. } = input else { return };
        if slot != "settings.page" {
            return;
        }
        if id == "#opened" {
            self.channels.refresh(&mut self.host);
            self.page();
            return;
        }
        for (list, key) in [("ignored", "ignored"), ("channels", "channels")] {
            let taken = if list == "ignored" { self.ignored.clone() } else { self.listed.clone() };
            if let Some(changed) = self.channels.input(list, &id, &value, &taken) {
                channels::store(&mut self.host, key, &changed);
                if list == "ignored" { self.ignored = changed } else { self.listed = changed }
                kit::redecorate();
                self.page();
                return;
            }
        }
        if self.channels.take_redraw() {
            self.page();
        }
    }
}

yapfast_plugin!(Blur);
kit::export!(decorate: Blur);
