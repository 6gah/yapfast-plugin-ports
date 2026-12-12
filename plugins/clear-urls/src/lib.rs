//! ClearURLs: takes tracking parameters out of the links you send.
//!
//! Re-implemented from the behaviour of Vencord's and Equicord's ClearURLs and
//! BetterDiscord's LinkCleaner (all GPL-3.0); no code of them is used. The rule
//! list is ClearURLs' own (`rules.json`, LGPL-3.0, github.com/ClearURLs/Rules).
//! Yapfast asks the plugin before a message goes out (`message_pre_send`) or is
//! edited (`message_pre_edit`); the plugin answers with the draft's links cleaned.
//! As the originals, the rule list is fetched when the plugin starts, from the
//! same address, and until it is in nothing is cleaned.

mod clean;

use clean::{Cleaner, Options, Param, clean_text};
use kit::scope::{self, Labels, Picker};
use kit::{Host, field, flag, ui};
use yapfast_pdk::prelude::*;

use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Where Vencord's ClearURLs fetches its rules from.
const CLEAR_URLS_JSON_URL: &str = "https://raw.githubusercontent.com/ClearURLs/Rules/master/data.min.json";
const CLEANING: &[(&str, &[&str])] = &[("Cleaning", &["edits", "skip_code", "notify", "whole_name"]), ("What counts as tracking", &["repair", "referral", "redirects"])];
const LISTS: &[(&str, &[&str])] = &[("Sites and parameters", &["skip_sites", "keep", "custom"])];

#[derive(Default)]
struct ClearUrls {
    host: Host,
    picker: Picker,
    cleaner: Cleaner,
    /// What the page's Try a link field holds.
    test: String,
    /// The rule list as fetched, kept to rebuild the cleaner when "Match whole
    /// names" changes.
    rules: String,
    /// Why the rule list isn't in, when it isn't.
    failed: Option<String>,
}

impl ClearUrls {
    fn params(&self, key: &str) -> Vec<Param> {
        self.host
            .rows(key)
            .iter()
            .filter(|row| flag(row, "on", true))
            .map(|row| Param { site: field(row, "site"), name: field(row, "param"), regex: flag(row, "regex", false) })
            .filter(|param| !param.name.trim().is_empty())
            .collect()
    }

    fn options(&self) -> Options {
        Options {
            referral: self.host.boolean("referral"),
            redirects: self.host.boolean("redirects"),
            repair: self.host.boolean("repair"),
            skip_sites: self
                .host
                .rows("skip_sites")
                .iter()
                .filter(|row| flag(row, "on", true))
                .map(|row| field(row, "site"))
                .filter(|site| !site.trim().is_empty())
                .collect(),
            keep: self.params("keep"),
            custom: self.params("custom"),
        }
    }

    fn labels() -> Labels {
        Labels {
            mode: "Clean links".into(),
            except: scope::EXCEPT.into(),
            only: scope::ONLY.into(),
            servers: "Servers".into(),
            channels: "Channels, DMs and people".into(),
            empty_except: "None yet, so links are cleaned everywhere.".into(),
            empty_only: "None yet, so links are cleaned nowhere.".into(),
        }
    }

    fn page(&self) {
        let state = match (&self.failed, self.rules.is_empty()) {
            (Some(why), _) => format!("The rule list could not be fetched ({why}), so nothing is cleaned until the plugin starts again with a connection."),
            (None, true) => "Fetching ClearURLs' rule list; nothing is cleaned until it is in.".to_owned(),
            (None, false) => format!("{} sites and {} parameter rules from ClearURLs, fetched when the plugin started.", self.cleaner.sites(), self.cleaner.parameter_rules()),
        };
        let mut rows = vec![ui::row([ui::muted(&format!(
            "Adds to Yapfast's own tracking removal (Settings > Messages): {state} utm_ tags, fbclid, gclid and the other common click ids are left to Yapfast."
        ))])];
        rows.extend(kit::form::sections(CLEANING));
        rows.push(ui::row([ui::caption("Where")]));
        rows.extend(self.picker.rows("Links are cleaned everywhere except what you list, or only in what you list."));
        rows.extend(kit::form::sections(LISTS));
        let mut test = vec![ui::row([ui::input("test", "Paste a link to see it cleaned", &self.test)])];
        if !self.test.trim().is_empty() {
            let outcome = self.cleaner.clean(self.test.trim(), &self.options());
            test.push(ui::row([ui::muted("Result")]));
            test.push(ui::row([ui::text(&outcome.url)]));
            if outcome.removed.is_empty() {
                test.push(ui::row([ui::muted("Nothing to remove.")]));
            } else {
                test.push(ui::row([ui::muted(&format!("Removed: {}", outcome.removed.join(", ")))]));
            }
        }
        rows.extend(ui::group("Try a link", test));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh_page(&mut self) {
        self.picker.refresh(&mut self.host);
        self.page();
    }
}

impl ClearUrls {
    /// Builds the cleaner from the rule list that came, or says why it didn't.
    fn arrived(&mut self, answer: HostReturn) {
        let body = match answer {
            HostReturn::Ok(value) => yapfast_pdk::json::from_value::<yapfast_pdk::http::HttpResponse>(value)
                .map_err(|error| error.to_string())
                .and_then(|response| match yapfast_pdk::http::body(&response) {
                    _ if !response.is_success() => Err(format!("answered {}", response.status)),
                    Ok(bytes) => String::from_utf8(bytes).map_err(|error| error.to_string()),
                    Err(error) => Err(error.to_string()),
                }),
            HostReturn::Denied { reason } | HostReturn::Error { message: reason } => Err(reason),
            _ => Err("no answer".to_owned()),
        };
        match body {
            Ok(text) => {
                self.rules = text;
                self.failed = None;
                self.rebuild();
            }
            Err(why) => {
                log::warn(format!("ClearURLs: the rule list was not fetched: {why}"));
                self.failed = Some(why);
            }
        }
    }

    /// The cleaner for the rules held and the matching the setting asks for.
    fn rebuild(&mut self) {
        if self.rules.is_empty() {
            return;
        }
        self.cleaner = Cleaner::new(&self.rules, self.host.boolean("whole_name"));
        // Compile what every link meets now: a send has 25 ms.
        self.cleaner.warm();
    }
}

impl Plugin for ClearUrls {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now: a send must find everything in this instance's fields.
        self.host.read_all();
        self.cleaner = Cleaner::default();
        self.rules.clear();
        self.failed = None;
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, HttpRequest::get(CLEAR_URLS_JSON_URL), "rules") {
            self.arrived(answer);
        }
        self.picker = Picker::default().labels(Self::labels());
        self.picker.load(&self.host);
        self.refresh_page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = answers.touched();
        for (tag, answer) in &answers.replies {
            if tag == "rules" {
                self.arrived(answer.clone());
                redraw = true;
            } else if self.picker.answered(tag, answer) {
                redraw = true;
            }
        }
        if answers.touched() && self.cleaner.whole() != self.host.boolean("whole_name") {
            self.rebuild();
        }
        if redraw {
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, value, .. } = input else { return };
        if slot != "settings.page" {
            return;
        }
        if id == "#opened" {
            self.refresh_page();
        } else if id == "test" {
            self.test = value;
            self.page();
        } else if self.picker.input(&mut self.host, &id, &value) || self.picker.take_redraw() {
            self.page();
        }
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let wanted = match hook.hook {
            HookKind::MessagePreSend => true,
            HookKind::MessagePreEdit => self.host.boolean("edits"),
            _ => false,
        };
        let Some(draft) = hook.draft().filter(|_| wanted) else {
            return Ok(HookOutcome::unchanged());
        };
        if !self.picker.scope.covers(&draft.room) {
            return Ok(HookOutcome::unchanged());
        }
        let (body, changed, _) = clean_text(&self.cleaner, &draft.body, &self.options(), self.host.boolean("skip_code"));
        if changed == 0 || body == draft.body {
            return Ok(HookOutcome::unchanged());
        }
        if self.host.boolean("notify") {
            ui::toast_icon(&if changed == 1 { "Cleaned a link".to_owned() } else { format!("Cleaned {changed} links") }, "chain");
        }
        Ok(HookOutcome::changed_draft(Draft { body, ..draft.clone() }))
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let url = command.required_string("url")?.trim().to_owned();
        let outcome = self.cleaner.clean(&url, &self.options());
        Ok(Reply::notice(if outcome.removed.is_empty() && outcome.url == url {
            format!("Nothing to remove: {url}")
        } else {
            format!("Would send: {}", outcome.url)
        }))
    }
}

yapfast_plugin!(ClearUrls);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_on_the_page() {
        assert!(kit::form::missing(MANIFEST, &[CLEANING, LISTS].concat()).is_empty());
    }
}
