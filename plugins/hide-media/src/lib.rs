//! Hide Media: a hover bar button that hides one message's pictures and files.
//!
//! Re-implemented from the behaviour of Vencord's HideMedia (HideAttachments,
//! GPL-3.0); no code of it is used. A hidden message is a decoration that says
//! `hide_media`, so the pictures never draw, and a line with a Show button
//! stands where they were.

use kit::{Decorate, DecorateRequest, Decoration, Host, text, ui};
use yapfast_pdk::json::Value;
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct Hide {
    host: Host,
    ids: Option<Vec<String>>,
}

/// A message id as kept: the digits, whatever prefix the surface gave it.
pub fn key(id: &str) -> String {
    text::discord_id(id).unwrap_or(id).to_owned()
}

impl Hide {
    fn ids(&mut self) -> &mut Vec<String> {
        if self.ids.is_none() {
            self.ids = Some(self.host.get("ids").unwrap_or_default());
        }
        self.ids.as_mut().expect("loaded above")
    }

    fn toggle(&mut self, id: &str) {
        let id = key(id);
        let most = self.host.integer("most").max(50) as usize;
        let ids = self.ids();
        if let Some(at) = ids.iter().position(|known| *known == id) {
            ids.remove(at);
        } else {
            ids.push(id);
            let over = ids.len().saturating_sub(most);
            ids.drain(..over);
        }
        self.save();
    }

    fn save(&mut self) {
        let ids = self.ids().clone();
        self.host.put("ids", &ids);
        kit::redecorate();
    }

    fn draw(&self) {
        if self.host.boolean("button") {
            ui::set_slot("message.actions", ui::tree([ui::row([ui::tip(ui::icon_button("toggle", "image", "Hide media / show media"), "Hide media / show media")])]));
        } else {
            ui::clear_slot("message.actions");
        }
    }
}

impl Decorate for Hide {
    fn decorate(&mut self, request: DecorateRequest) -> Option<Value> {
        let id = key(&request.message);
        if !self.ids().contains(&id) {
            return None;
        }
        let mut answer = Decoration { hide_media: true, ..Decoration::default() };
        if self.host.boolean("placeholder") {
            answer.tree = Some(ui::tree([ui::row([ui::muted("Media Hidden"), ui::link("toggle", "Show Media")])]));
        }
        answer.into_answer()
    }
}

impl Plugin for Hide {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A decoration has 16 ms: what it reads is read now, in activate's two seconds.
        self.host.read_all();
        self.ids();
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        if self.host.absorb(ctx).touched() {
            self.draw();
            kit::redecorate();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { id, subject, .. } = input
            && id == "toggle"
        {
            self.toggle(&subject);
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, _command: Command) -> Result<Reply> {
        let count = self.ids().len();
        self.ids().clear();
        self.save();
        Ok(Reply::notice(format!("Showing the media of {count} messages again")))
    }
}

yapfast_plugin!(Hide);
kit::export!(decorate: Hide);

#[cfg(test)]
mod tests {
    use super::key;

    #[test]
    fn ids_are_kept_by_their_digits() {
        assert_eq!(key("d:123456789012345678"), "123456789012345678");
        assert_eq!(key("e:123456789012345678"), "123456789012345678");
        assert_eq!(key("local-1"), "local-1");
    }
}
