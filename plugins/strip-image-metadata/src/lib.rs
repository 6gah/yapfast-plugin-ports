//! Strip Image Metadata: the hidden data in a picture is taken out before it
//! goes up.
//!
//! Made for Yapfast: Vencord, Equicord and BetterDiscord have no plugin that
//! does this (the nearest, AnonymiseFileNames, only renames). Yapfast hands
//! the plugin each file before it uploads (`attachment_pre_upload`, the
//! `uploads.intercept` capability); the plugin holds it, reads it in pieces,
//! writes a copy without the hidden data and says that copy goes.

mod exif;
mod filter;
mod gif;
mod jpeg;
mod job;
mod png;
mod webp;
mod xmp;

use std::collections::VecDeque;

use kit::scope::{self, Labels, Picker};
use kit::{Host, ui};
use yapfast_pdk::prelude::*;
use yapfast_pdk::timers;
use yapfast_pdk::uploads::{self, Send};

use filter::{Bad, Found, Guess, Mode, Options};
use job::{Io, Job, Outcome, Step};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Pieces a step works through: one, so a step stays well inside the quarter
/// second a timer has even on a busy machine (the helper stops a tick that
/// runs past it).
const PIECES: usize = 1;

const BEFORE: &[(&str, &[&str])] = &[("Hidden data", &["enabled", "mode", "ask_dismiss"])];
const MIDDLE: &[(&str, &[&str])] = &[
    ("What stays and what goes", &["keep_orientation", "keep_icc", "trailing"]),
    ("Which pictures", &["do_jpeg", "do_png", "do_webp", "do_gif", "unreadable"]),
];
const AFTER: &[(&str, &[&str])] = &[("The button, the menu and the toast", &["show_button", "composer_menu", "toast", "toast_clean"])];

/// How the file is read and written: the host's `uploads` calls.
struct Held(u64);

impl Io for Held {
    fn read(&mut self, offset: u64, length: u32) -> Result<(Vec<u8>, u64, bool), Bad> {
        uploads::read(self.0, offset, length).map_err(|error| error.to_string())
    }

    fn write(&mut self, offset: u64, bytes: &[u8]) -> Result<(), Bad> {
        let written = uploads::write(self.0, offset, bytes).map_err(|error| error.to_string())?;
        if written != offset + bytes.len() as u64 {
            return Err(format!("the host kept {written} bytes of the copy, not {}", offset + bytes.len() as u64));
        }
        Ok(())
    }
}

/// What a pictures does to the person: the question, or the work.
enum Stage {
    /// Reading it to see what it holds, before asking.
    Look,
    Clean,
}

struct Item {
    name: String,
    stage: Stage,
    job: Job,
    /// The mode the clean pass uses.
    mode: Mode,
}

/// A picture waiting for the person to say what to do.
struct Question {
    upload: u64,
    name: String,
    found: Found,
}

#[derive(Default)]
struct Strip {
    host: Host,
    picker: Picker,
    room: String,
    work: VecDeque<Item>,
    questions: VecDeque<Question>,
    /// The picture the dialog on screen is about.
    asking: Option<u64>,
    /// Lines for toasts, said once the hook is over.
    said: Vec<(String, &'static str)>,
}

fn mode_of(text: &str) -> Mode {
    if text == "location" { Mode::Location } else { Mode::All }
}

impl Strip {
    fn options(&self, mode: Mode) -> Options {
        Options {
            mode,
            keep_orientation: self.host.boolean("keep_orientation"),
            keep_icc: self.host.boolean("keep_icc"),
            trailing: self.host.boolean("trailing"),
        }
    }

    fn kinds(&self) -> [bool; 4] {
        [self.host.boolean("do_jpeg"), self.host.boolean("do_png"), self.host.boolean("do_webp"), self.host.boolean("do_gif")]
    }

    fn here(&self, room: &str) -> bool {
        self.host.boolean("enabled") && self.picker.scope.covers(room)
    }

    fn say(&mut self, words: String, icon: &'static str) {
        self.said.push((words, icon));
        let _ = timers::after(10, "said");
    }

    fn wake(&self) {
        let _ = timers::after(2, "work");
    }

    /// A file asked for: held and queued, or let go.
    fn take(&mut self, file: &yapfast_pdk::hook::AttachmentPending) -> HookOutcome {
        if !self.here(&file.room) {
            return HookOutcome::unchanged();
        }
        match filter::guess(&file.name, file.content_type.as_deref().unwrap_or_default()) {
            Guess::Other => HookOutcome::unchanged(),
            Guess::Unsupported => match self.host.string("unreadable").as_str() {
                "block" => HookOutcome::block(format!("{} can't be cleaned of its hidden data, and you asked not to send those.", file.name)),
                "warn" => {
                    self.say(format!("{} still has its hidden data: this can't clean that kind of picture", file.name), "shield");
                    HookOutcome::unchanged()
                }
                _ => HookOutcome::unchanged(),
            },
            Guess::Handled => {
                let mode = self.host.string("mode");
                let (stage, job_mode, dry) = match mode.as_str() {
                    "ask" => (Stage::Look, Mode::All, true),
                    other => (Stage::Clean, mode_of(other), false),
                };
                let job = Job::new(file.upload, self.options(job_mode), self.kinds(), dry);
                self.work.push_back(Item { name: file.name.clone(), stage, job, mode: job_mode });
                self.wake();
                HookOutcome::hold(file)
            }
        }
    }

    /// What goes with a picture this could not clean: as the person chose.
    fn unreadable(&mut self, upload: u64, name: &str, why: &str) {
        match self.host.string("unreadable").as_str() {
            "block" => {
                let _ = uploads::finish(upload, Send::Nothing, None, None);
                self.say(format!("{name} wasn't sent: it can't be cleaned ({why})"), "shield");
            }
            "warn" => {
                let _ = uploads::finish(upload, Send::Original, None, None);
                self.say(format!("{name} still has its hidden data: it can't be cleaned ({why})"), "shield");
            }
            _ => {
                let _ = uploads::finish(upload, Send::Original, None, None);
            }
        }
    }

    fn work_step(&mut self) {
        let Some(item) = self.work.front_mut() else { return };
        let upload = item.job.upload;
        let result = item.job.step(&mut Held(upload), PIECES);
        match result {
            Ok(Step::More) => self.wake(),
            Ok(Step::Done(outcome)) => {
                if let Some(item) = self.work.pop_front() {
                    self.done(upload, item, outcome);
                }
            }
            Err(why) => {
                if let Some(item) = self.work.pop_front() {
                    self.unreadable(upload, &item.name, &why);
                }
            }
        }
        if !self.work.is_empty() {
            self.wake();
        }
    }

    fn done(&mut self, upload: u64, item: Item, outcome: Outcome) {
        let Item { name, stage, mode, .. } = item;
        match (stage, outcome) {
            (Stage::Look, Outcome::Cleaned { found, .. }) => {
                self.questions.push_back(Question { upload, name, found });
                self.ask();
            }
            (Stage::Clean, Outcome::Cleaned { found, before, after, .. }) => {
                if uploads::finish(upload, Send::Replacement, None, None).is_err() {
                    return;
                }
                self.count(before.saturating_sub(after));
                let removed = if mode == Mode::Location { "location".to_owned() } else { found.words() };
                self.say(format!("Removed {removed} from {name}"), "shield");
            }
            (_, Outcome::Nothing(_)) => {
                let _ = uploads::finish(upload, Send::Original, None, None);
                if self.host.boolean("toast_clean") {
                    self.say(format!("{name} had nothing to remove"), "shield");
                }
            }
            (_, Outcome::Skipped(_)) => {
                let _ = uploads::finish(upload, Send::Original, None, None);
            }
            (_, Outcome::Unknown) => self.unreadable(upload, &name, "it isn't a JPEG, PNG, WebP or GIF"),
        }
    }

    fn count(&mut self, bytes: u64) {
        let mut stats: Stats = self.host.get("stats").unwrap_or_default();
        stats.pictures += 1;
        stats.bytes += bytes;
        self.host.put("stats", &stats);
    }

    /// The question on screen, if one is due.
    fn ask(&mut self) {
        if self.asking.is_some() {
            return;
        }
        let Some(question) = self.questions.front() else {
            ui::clear_slot("dialog");
            return;
        };
        self.asking = Some(question.upload);
        let found = &question.found;
        let mut rows = vec![
            ui::row([ui::heading("Remove hidden data from this picture?")]),
            ui::row([ui::text(&question.name)]),
            ui::row([ui::muted(&format!("It carries {}. Your original file isn't touched.", found.words()))]),
        ];
        if self.questions.len() > 1 {
            rows.push(ui::row([ui::muted(&format!("{} more pictures wait after this one.", self.questions.len() - 1))]));
        }
        let mut buttons = vec![ui::ghost("ask.skip", "Don't send"), ui::secondary("ask.keep", "Send as it is")];
        if found.location && found.any_other() {
            buttons.push(ui::secondary("ask.location", "Remove only the location"));
        }
        buttons.push(ui::button_kind("ask.all", "Remove all", "primary"));
        rows.push(ui::end_buttons(buttons));
        ui::dialog(ui::tree(rows));
    }

    /// The person answered (or closed) the question on screen.
    fn answer(&mut self, choice: &str) {
        let Some(question) = self.questions.pop_front() else { return };
        self.asking = None;
        let Question { upload, name, .. } = question;
        match choice {
            "keep" => {
                let _ = uploads::finish(upload, Send::Original, None, None);
            }
            "skip" => {
                let _ = uploads::finish(upload, Send::Nothing, None, None);
                self.say(format!("{name} wasn't sent"), "shield");
            }
            other => {
                let mode = if other == "location" { Mode::Location } else { Mode::All };
                let job = Job::new(upload, self.options(mode), self.kinds(), false);
                self.work.push_back(Item { name, stage: Stage::Clean, job, mode });
                self.wake();
            }
        }
        self.ask();
    }

    fn dismissed(&mut self) {
        if self.asking.is_none() {
            return;
        }
        let choice = self.host.string("ask_dismiss");
        self.answer(if choice.is_empty() { "all" } else { &choice });
    }

    fn draw(&self) {
        if !self.host.boolean("show_button") || self.room.is_empty() {
            ui::clear_slot("composer");
            return;
        }
        let on = self.here(&self.room);
        let words = if !self.host.boolean("enabled") {
            "Pictures go up with their hidden data (removing it is off)".to_owned()
        } else if !self.picker.scope.covers(&self.room) {
            "Pictures go up with their hidden data (not in this place)".to_owned()
        } else {
            match self.host.string("mode").as_str() {
                "ask" => "You are asked about each picture's hidden data".to_owned(),
                "location" => "Pictures lose the place they were taken".to_owned(),
                _ => "Pictures lose their hidden data before they go up".to_owned(),
            }
        };
        let mut button = ui::icon_button("toggle", "shield", &words);
        if !on {
            button["tone"] = "danger".into();
            button["selected"] = true.into(); // the composer draws a tone only while selected
        }
        ui::set_slot("composer", ui::tree([ui::row([button])]));
    }

    fn labels() -> Labels {
        Labels {
            mode: "Remove hidden data".into(),
            except: scope::EXCEPT.into(),
            only: scope::ONLY.into(),
            servers: "Servers".into(),
            channels: "Channels, DMs and people".into(),
            empty_except: "None yet, so pictures are cleaned everywhere.".into(),
            empty_only: "None yet, so no picture is cleaned until you add one.".into(),
        }
    }

    fn save(&mut self) {
        let scope = self.picker.scope.clone();
        self.host.put(self.picker.name(), &scope);
    }

    fn page(&mut self) {
        let mut rows = vec![ui::row([ui::muted(
            "Yapfast hands each picture to this plugin before it goes up. It makes a copy without the hidden data and uploads that. The picture's pixels are never changed or compressed again, and your own file isn't touched.",
        )])];
        rows.extend(kit::form::sections(BEFORE));
        rows.extend(kit::form::sections(MIDDLE));
        rows.push(ui::row([ui::caption("Where")]));
        rows.extend(self.picker.rows("Pictures are cleaned everywhere except what you list, or only in what you list."));
        rows.push(ui::row([ui::setting_with("Start over", "Takes every server, channel and DM off the list.", [ui::secondary("reset", "Clear the list")])]));
        rows.extend(kit::form::sections(AFTER));
        rows.push(ui::row([ui::caption("What goes")]));
        for line in [
            "JPEG: EXIF (location, camera, date, thumbnail), XMP, IPTC, comments, extra data after the picture. Rotation and colour profile stay if you keep them.",
            "PNG: text chunks, time stamps, EXIF, XMP and private chunks. Everything that is the picture goes through byte for byte.",
            "WebP: EXIF, XMP and unknown chunks. GIF: comments and extensions that aren't how it plays.",
            "Only the location: GPS and place names are blanked where they are, everything else stays as it was.",
        ] {
            rows.push(ui::row([ui::muted(line)]));
        }
        let stats: Stats = self.host.get("stats").unwrap_or_default();
        rows.push(ui::row([ui::setting_with(
            &format!("{} pictures cleaned, {} removed", stats.pictures, bytes_words(stats.bytes)),
            "Since the plugin was installed, or the count last started over.",
            [ui::secondary("reset_stats", "Start over")],
        )]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn refresh_page(&mut self) {
        self.picker.refresh(&mut self.host);
        self.page();
    }

    fn flip(&mut self) -> String {
        let on = !self.host.boolean("enabled");
        self.host.set("enabled", on);
        if on { "Pictures lose their hidden data before they go up".into() } else { "Pictures go up as they are".into() }
    }

    fn next_mode(&mut self) -> String {
        let next = match self.host.string("mode").as_str() {
            "all" => "location",
            "location" => "ask",
            _ => "all",
        };
        self.host.set("mode", next);
        mode_words(next).into()
    }

    fn refresh_all(&mut self) {
        self.page();
        self.draw();
    }
}

fn mode_words(mode: &str) -> &'static str {
    match mode {
        "ask" => "You are asked about each picture",
        "location" => "Only where a picture was taken is removed",
        _ => "All hidden data is removed",
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Stats {
    pictures: u64,
    bytes: u64,
}

fn bytes_words(bytes: u64) -> String {
    if bytes >= 1 << 20 {
        format!("{:.1} MB", bytes as f64 / (1 << 20) as f64)
    } else if bytes >= 1 << 10 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} bytes")
    }
}

impl Found {
    /// Something other than the place.
    fn any_other(&self) -> bool {
        Found { location: false, ..self.clone() }.any()
    }
}

impl Plugin for Strip {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A hook has 50 ms: the settings are read now.
        self.host.read_all();
        self.picker = Picker::default().labels(Self::labels());
        self.picker.load(&self.host);
        self.refresh_page();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let mut redraw = false;
        for (tag, answer) in &answers.replies {
            if self.picker.answered(tag, answer) {
                redraw = true;
            }
        }
        if answers.touched() {
            self.refresh_all();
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
        let file = file.clone();
        Ok(self.take(&file))
    }

    fn timer(&mut self, _ctx: &Context<'_>, tag: &str) -> Result<()> {
        match tag {
            "work" => self.work_step(),
            "said" => {
                if self.host.boolean("toast") || !self.said.is_empty() {
                    for (words, icon) in std::mem::take(&mut self.said) {
                        // A warning is always said; the removed line is the setting's.
                        if self.host.boolean("toast") || words.contains("still has") || words.contains("wasn't sent") {
                            ui::toast_icon(&words, icon);
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let mut said = Vec::new();
        if let Some(value) = command.boolean("value") {
            self.host.set("enabled", value);
            said.push(if value { "Removing hidden data from pictures is on".to_owned() } else { "Removing hidden data from pictures is off".to_owned() });
        }
        if let Some(mode) = command.string("mode").filter(|mode| matches!(*mode, "all" | "ask" | "location")) {
            self.host.set("mode", mode);
            said.push(mode_words(mode).to_owned());
        }
        if said.is_empty() {
            said.push(self.flip());
        }
        self.refresh_all();
        Ok(Reply::notice(said.join(". ")))
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Widget { slot, id, value, .. } => match slot.as_str() {
                "composer" if id == "toggle" => {
                    let words = self.flip();
                    self.say(words, "shield");
                    self.refresh_all();
                }
                "dialog" => {
                    if let Some(choice) = id.strip_prefix("ask.") {
                        let choice = choice.to_owned();
                        self.answer(&choice);
                    }
                }
                "settings.page" => {
                    if id == "#opened" {
                        self.refresh_page();
                    } else if id == "reset" {
                        self.picker.scope.servers.clear();
                        self.picker.scope.channels.clear();
                        self.save();
                        self.refresh_all();
                    } else if id == "reset_stats" {
                        self.host.put("stats", &Stats::default());
                        self.page();
                    } else if self.picker.input(&mut self.host, &id, &value) {
                        self.refresh_all();
                    } else if self.picker.take_redraw() {
                        self.page();
                    }
                }
                _ => {}
            },
            Input::Dismissed { slot } if slot == "dialog" => self.dismissed(),
            Input::Menu { action, .. } | Input::Keybind { action } => {
                let words = match action.as_str() {
                    "toggle" => self.flip(),
                    "next_mode" => self.next_mode(),
                    _ => return,
                };
                self.say(words, "shield");
                self.refresh_all();
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Strip);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_on_the_page() {
        let parts: Vec<(&str, &[&str])> = BEFORE.iter().chain(MIDDLE).chain(AFTER).copied().collect();
        assert_eq!(kit::form::missing(MANIFEST, &parts), Vec::<String>::new());
    }

    #[test]
    fn sizes_have_words() {
        assert_eq!(bytes_words(12), "12 bytes");
        assert_eq!(bytes_words(2048), "2.0 KB");
        assert_eq!(bytes_words(3 << 20), "3.0 MB");
    }

    #[test]
    fn modes_are_told_apart() {
        assert_eq!(mode_of("location"), Mode::Location);
        assert_eq!(mode_of("all"), Mode::All);
        assert_eq!(mode_of("whatever"), Mode::All);
        assert_ne!(mode_words("ask"), mode_words("all"));
    }

    #[test]
    fn only_a_place_is_not_other() {
        assert!(!Found { location: true, ..Found::default() }.any_other());
        assert!(Found { location: true, xmp: true, ..Found::default() }.any_other());
    }

}
