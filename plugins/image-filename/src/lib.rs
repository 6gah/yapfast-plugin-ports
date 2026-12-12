//! Image Filename: the names of a message's pictures, under it.
//!
//! Re-implemented from the behaviour of Vencord's ImageFilename; no code of it
//! is used. A plugin can't put a tooltip on a picture, so the names are a line
//! under the message instead. Names come from the messages Yapfast has told the
//! plugin about: the conversation's last 100 when it is opened, and every new or
//! edited one.

use std::collections::HashMap;

use kit::{DecorateRequest, Decoration, Host};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::event::MessageView;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const REMEMBERED: usize = 800;

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub name: String,
    /// Its address, when Yapfast has one that is a web address.
    pub url: String,
    pub bytes: u64,
    pub media: bool,
}

#[derive(Default)]
struct Names {
    host: Host,
    files: HashMap<String, Vec<File>>,
    order: Vec<String>,
}

fn bare(id: &str) -> &str {
    id.rsplit([':', '/']).next().unwrap_or(id)
}

/// Whether an attachment is a picture, GIF or video, by its type or its name.
pub fn is_media(name: &str, content_type: Option<&str>) -> bool {
    if let Some(kind) = content_type {
        return kind.starts_with("image/") || kind.starts_with("video/");
    }
    let lower = name.to_lowercase();
    ["png", "jpg", "jpeg", "gif", "webp", "avif", "bmp", "apng", "mp4", "webm", "mov"]
        .iter()
        .any(|extension| lower.ends_with(&format!(".{extension}")))
}

fn size(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{} KB", bytes / 1024),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// What a file is called on the line: its name, or its whole address when
/// `full` asks for it, and always for a GIF, whose name rarely says anything
/// (as the original).
fn called(file: &File, full: bool) -> &str {
    let gif = file.name.to_lowercase().ends_with(".gif");
    if (full || gif) && !file.url.is_empty() { &file.url } else { &file.name }
}

/// The line for some files.
pub fn line(files: &[File], all: bool, sizes: bool, full: bool) -> Option<String> {
    let shown: Vec<String> = files
        .iter()
        .filter(|file| all || file.media)
        .map(|file| if sizes { format!("{} ({})", called(file, full), size(file.bytes)) } else { called(file, full).to_owned() })
        .collect();
    (!shown.is_empty()).then(|| shown.join(", "))
}

impl Names {
    fn note(&mut self, message: &MessageView) {
        let id = bare(&message.id).to_owned();
        if message.attachments.is_empty() {
            self.files.remove(&id);
            return;
        }
        let files = message
            .attachments
            .iter()
            .map(|a| File {
                name: a.name.clone(),
                url: if a.media.starts_with("https://") || a.media.starts_with("http://") { a.media.clone() } else { String::new() },
                bytes: a.bytes,
                media: is_media(&a.name, a.content_type.as_deref()),
            })
            .collect();
        if self.files.insert(id.clone(), files).is_none() {
            self.order.push(id);
            if self.order.len() > REMEMBERED {
                let old = self.order.remove(0);
                self.files.remove(&old);
            }
        }
    }

    fn history(&mut self, value: Value) {
        let list = value.get("messages").cloned().unwrap_or(value);
        for message in yapfast_pdk::json::from_value::<Vec<MessageView>>(list).unwrap_or_default() {
            self.note(&message);
        }
        kit::redecorate();
    }
}

impl Plugin for Names {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        if answers.touched() {
            // A changed setting changes every line already drawn.
            kit::redecorate();
        }
        for (tag, answer) in answers.replies {
            if let (true, HostReturn::Ok(value)) = (tag == "history", answer) {
                self.history(value);
            }
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => {
                let room = event.room().unwrap_or_default().to_owned();
                if let Some(HostReturn::Ok(value)) = self.host.ask(method::MESSAGES_HISTORY, json!({ "room": room, "limit": 100 }), "history") {
                    self.history(value);
                }
            }
            Event::MessageCreate(_) | Event::MessageUpdate(_) => {
                if let Some(message) = event.message() {
                    self.note(&message);
                    kit::redecorate();
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl kit::Decorate for Names {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        let files = self.files.get(bare(&request.message))?;
        let counted = files.iter().filter(|f| self.host.boolean("all_files") || f.media).count();
        if counted < self.host.integer("min").max(1) as usize {
            return None;
        }
        let text = line(files, self.host.boolean("all_files"), self.host.boolean("sizes"), self.host.boolean("show_full_url"))?;
        Decoration::annotation(text, "muted").into_answer()
    }
}

yapfast_plugin!(Names);
kit::export!(decorate: Names);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_and_lines() {
        assert!(is_media("a.PNG", None));
        assert!(is_media("x", Some("image/gif")));
        assert!(!is_media("notes.txt", Some("text/plain")));
        let files = vec![
            File { name: "cat.png".into(), url: "https://cdn.test/1/cat.png".into(), bytes: 2048, media: true },
            File { name: "notes.txt".into(), url: String::new(), bytes: 5, media: false },
            File { name: "x.gif".into(), url: "https://cdn.test/2/x.gif".into(), bytes: 9, media: true },
        ];
        assert_eq!(line(&files[..2], false, false, false).as_deref(), Some("cat.png"));
        assert_eq!(line(&files[..2], true, true, false).as_deref(), Some("cat.png (2 KB), notes.txt (5 B)"));
        assert_eq!(line(&files[1..2], false, false, false), None);
        assert_eq!(line(&files, true, false, true).as_deref(), Some("https://cdn.test/1/cat.png, notes.txt, https://cdn.test/2/x.gif"), "no address: its name");
        assert_eq!(line(&files[2..], false, false, false).as_deref(), Some("https://cdn.test/2/x.gif"), "a GIF always");
    }
}
