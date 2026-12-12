//! Trivia AI: an AI model's answer to a message, with the person's own key.
//!
//! Re-implemented from the behaviour of Equicord's TriviaAI; no code of it is
//! used. The request is an OpenAI-style chat completion to one of the services
//! the manifest lists (Yapfast lets a plugin reach only listed hosts, so the
//! original's free-form endpoint becomes a list). The text of the messages sent
//! leaves the computer for that service.

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

/// Where the system prompt is stored, and the page's text area that edits it.
const PROMPT: &str = "system_prompt";
/// The original's system prompt.
const PROMPT_DEFAULT: &str = "You are a helpful assistant who answers questions for the user in a concise and short way while using the least amount of words and punctuation.\nCurrent user: {current_user}\nCurrent time: {current_time}";
const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Trivia {
    host: Host,
    room: String,
    jobs: HashMap<String, Job>,
    next: u64,
}

struct Job {
    room: String,
    target: Option<MessageView>,
    before: Vec<MessageView>,
}

/// Where a service's chat completions are.
pub fn endpoint(provider: &str) -> &'static str {
    match provider {
        "openai" => "https://api.openai.com/v1/chat/completions",
        "groq" => "https://api.groq.com/openai/v1/chat/completions",
        "gemini" => "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
        "mistral" => "https://api.mistral.ai/v1/chat/completions",
        "deepseek" => "https://api.deepseek.com/chat/completions",
        "together" => "https://api.together.xyz/v1/chat/completions",
        _ => "https://openrouter.ai/api/v1/chat/completions",
    }
}

/// `YYYY-MM-DD HH:MM` in UTC for Unix milliseconds.
pub fn clock(ms: u64) -> String {
    let secs = ms / 1000;
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02} UTC", rest / 3600, rest % 3600 / 60)
}

/// The request body for a chat.
pub fn body(model: &str, max_tokens: i64, system: &str, turns: &[(String, String)]) -> Value {
    let mut messages = vec![json!({ "role": "system", "content": system })];
    messages.extend(turns.iter().map(|(role, text)| json!({ "role": role, "content": text })));
    json!({ "model": model, "max_tokens": max_tokens, "messages": messages })
}

/// The answer's text out of a chat completion.
pub fn answer_of(body: &str) -> Option<String> {
    let value: Value = yapfast_pdk::json::from_str(body).ok()?;
    let text = value["choices"][0]["message"]["content"].as_str()?.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

impl Trivia {
    /// The open conversation: the last one selected (a plugin that starts with one
    /// open hears of it first, with `start: true`).
    fn open_room(&mut self) -> String {
        self.room.clone()
    }

    fn start(&mut self, target: &str) {
        if self.open_room().is_empty() {
            return;
        }
        if self.host.string("api_key").trim().is_empty() {
            ui::toast("TriviaAI: API settings are incomplete.");
            return;
        }
        self.next += 1;
        let job = format!("{}", self.next);
        self.jobs.insert(job.clone(), Job { room: self.room.clone(), target: None, before: Vec::new() });
        let room = self.room.clone();
        self.ask(method::MESSAGES_GET, json!({ "room": room, "message": target }), &format!("get:{job}"));
    }

    fn ask(&mut self, method: &str, payload: impl serde::Serialize, tag: &str) {
        if let Some(answer) = self.host.ask(method, payload, tag) {
            self.reply(tag.to_owned(), answer);
        }
    }

    fn reply(&mut self, tag: String, answer: HostReturn) {
        let Some((step, job)) = tag.split_once(':') else { return };
        let job = job.to_owned();
        match (step, answer) {
            ("get", HostReturn::Ok(value)) => {
                let Ok(message) = yapfast_pdk::json::from_value::<MessageView>(value) else { return };
                let context = self.host.integer("context").clamp(0, 100);
                let room = message.room.clone();
                let id = message.id.clone();
                if let Some(found) = self.jobs.get_mut(&job) {
                    found.target = Some(message);
                }
                if context > 0 {
                    self.ask(method::MESSAGES_HISTORY, json!({ "room": room, "before": id, "limit": context }), &format!("history:{job}"));
                } else {
                    self.send(&job);
                }
            }
            ("history", HostReturn::Ok(value)) => {
                let list = value.get("messages").cloned().unwrap_or(value);
                let mut before: Vec<MessageView> = yapfast_pdk::json::from_value(list).unwrap_or_default();
                before.sort_by_key(|message| message.at);
                if let Some(found) = self.jobs.get_mut(&job) {
                    found.before = before;
                }
                self.send(&job);
            }
            ("ai", answer) => self.answered(&job, answer),
            ("out", HostReturn::Ok(_)) => {}
            ("out", _) => show(&job),
            (_, _) => {
                self.jobs.remove(&job);
                ui::toast("Error getting response from AI model");
            }
        }
    }

    fn send(&mut self, job: &str) {
        let Some(found) = self.jobs.get(job) else { return };
        let Some(target) = found.target.clone() else { return };
        let (names, mine) = (self.host.boolean("names"), self.host.boolean("self_assistant"));
        let mut turns: Vec<(String, String)> = Vec::new();
        for message in found.before.iter().chain(std::iter::once(&target)) {
            if message.body.trim().is_empty() {
                continue;
            }
            let assistant = message.author.own && mine && message.id != target.id;
            let who = message.author.display_name.as_deref().unwrap_or(&message.author.name);
            let text = if names && !message.author.own { format!("{who}: {}", message.body) } else { message.body.clone() };
            turns.push((if assistant { "assistant" } else { "user" }.to_owned(), text));
        }
        if turns.is_empty() {
            self.jobs.remove(job);
            ui::toast("Couldn't answer: that message has no text");
            return;
        }
        let me = match yapfast_pdk::call::send(method::ACCOUNT_ME, json!({})) {
            Ok(HostReturn::Ok(value)) => value["name"].as_str().unwrap_or("the user").to_owned(),
            _ => "the user".to_owned(),
        };
        let system = self.prompt().replace("{current_user}", &me).replace("{current_time}", &clock(kit::now_ms()));
        let payload = body(&self.host.string("model"), self.host.integer("max_tokens").max(1), &system, &turns);
        let request = HttpRequest::post(endpoint(&self.host.string("provider")))
            .with_header("Authorization", format!("Bearer {}", self.host.string("api_key").trim()))
            .with_header("Content-Type", "application/json")
            .with_body(payload.to_string());
        self.ask(method::HTTP_FETCH, &request, &format!("ai:{job}"));
    }

    fn answered(&mut self, job: &str, answer: HostReturn) {
        let Some(found) = self.jobs.remove(job) else { return };
        let text = match kit::body_text(answer) {
            Ok((status, body)) if (200..300).contains(&status) => answer_of(&body),
            Ok((status, body)) => {
                // As TriviaAI: the service's own error message, else what it sent, else the status.
                let said = yapfast_pdk::json::from_str::<Value>(&body).ok().and_then(|value| value["error"]["message"].as_str().map(str::to_owned));
                let said = said.unwrap_or_else(|| if body.trim().is_empty() { String::new() } else { ui::clip(body.trim(), 160) });
                ui::toast(&if said.is_empty() { format!("Status {status}") } else { format!("Status {status}: {said}") });
                return;
            }
            Err(why) => {
                ui::toast(&format!("Error getting response from AI model: {why}"));
                return;
            }
        };
        let Some(text) = text else {
            ui::toast("No response from AI model");
            return;
        };
        let room = found.room;
        match self.host.string("mode").as_str() {
            "dialog" => show(&text),
            "reply" => {
                let answer = self.host.ask(method::MESSAGES_SEND, json!({ "room": room, "body": text }), &format!("out:{text}"));
                self.delivered(answer, &text);
            }
            _ => {
                let answer = self.host.ask(method::COMPOSER_SET_DRAFT, json!({ "room": room, "body": text }), &format!("out:{text}"));
                self.delivered(answer, &text);
            }
        }
    }

    /// A send or a draft that Yapfast refused (most often because the click
    /// that asked is more than a few seconds old by the time a slow service
    /// answers): the answer is shown instead of being lost.
    fn delivered(&mut self, answer: Option<HostReturn>, text: &str) {
        match answer {
            Some(HostReturn::Ok(_)) | None => {}
            Some(_) => show(text),
        }
    }
}

fn show(text: &str) {
    ui::dialog(ui::tree([ui::row([ui::title("Answer with AI")]), ui::row([ui::text(text)])]));
}

impl Trivia {
    /// The system prompt: the page's text area keeps it in storage (a
    /// manifest string is one line, and the prompt has several).
    fn prompt(&self) -> String {
        self.host.get::<String>(PROMPT).unwrap_or_else(|| PROMPT_DEFAULT.to_owned())
    }

    /// The settings page in the original's order, its System Prompt as the
    /// text area the original draws.
    fn draw_page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Model", [
            form(&["api_key", "model"]),
            ui::row([ui::textarea(PROMPT, "System Prompt", &self.prompt())]),
            ui::row([ui::muted("System Prompt for the AI. Placeholders: {current_user}, {current_time} (UTC)")]),
            form(&["max_tokens", "provider"]),
        ]);
        rows.extend(ui::group("Messages", [form(&["context", "names", "self_assistant", "mode"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for Trivia {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // The original's robot button on a message's hover bar; the robot icon.
        // It runs the same answer as the menu row.
        ui::set_slot("message.actions", ui::tree([ui::row([ui::icon_button("answer", "bot", "Answer with AI")])]));
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            self.reply(tag, answer);
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        if let Event::RoomSelected(_) = &event {
            self.room = event.room().unwrap_or_default().to_owned();
        }
        Ok(())
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, subject, .. } = &input
            && slot == "message.actions"
            && id == "answer"
        {
            self.start(subject);
            return;
        }
        if let Input::Widget { slot, id, value, .. } = &input
            && slot == "settings.page"
        {
            if id == "#opened" {
                self.draw_page();
            } else if id == PROMPT {
                self.host.put(PROMPT, value);
            }
            return;
        }
        if let Input::Menu { action, target } = input {
            if action == "answer" {
                self.start(&target);
            }
        }
    }
}

yapfast_plugin!(Trivia);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_and_answers() {
        let turns = vec![("user".to_owned(), "Ada: capital of France?".to_owned())];
        let sent = body("m", 50, "be brief", &turns);
        assert_eq!(sent["messages"][0]["role"], "system");
        assert_eq!(sent["messages"][1]["content"], "Ada: capital of France?");
        assert_eq!(answer_of(r#"{"choices":[{"message":{"content":" Paris "}}]}"#).as_deref(), Some("Paris"));
        assert_eq!(answer_of("{}"), None);
        assert_eq!(clock(1_767_225_600_000 + 3_660_000), "2026-01-01 01:01 UTC");
        assert!(endpoint("groq").starts_with("https://api.groq.com/"));
    }
}
