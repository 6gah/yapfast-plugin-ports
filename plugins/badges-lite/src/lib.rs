//! Badges (lite): a person's menu row that opens a window with their badges.
//!
//! The behaviour is Yapfast's own badge window from pull request #350 (a
//! badge on a profile opens its person's badge window), by the same owner;
//! this is the part today's plugin API can reach. The window has the title
//! "<Name>'s Badges" ("Your Badges" for this account, "Badges" when no name is
//! known), one row for each badge with its picture and what it says, a muted
//! "Loading the badges..." line while they come, and the reason when Discord
//! says no. The badges are `people.badges`, the ones their profile carries.
//! A bot's badge keeps its link, as in the pull request.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// One badge as `people.badges` gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Badge {
    pub description: String,
    pub icon: String,
    pub link: Option<String>,
}

/// The badges of an answer, in the order Discord gave them.
pub fn badges_of(answer: &Value) -> Vec<Badge> {
    answer
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|badge| {
            let description = badge["description"].as_str()?.trim();
            (!description.is_empty()).then(|| Badge {
                description: description.to_owned(),
                icon: badge["icon"].as_str().unwrap_or_default().to_owned(),
                link: badge["link"].as_str().filter(|link| link.starts_with("https://")).map(str::to_owned),
            })
        })
        .collect()
}

/// The window's title: "Your Badges", "<Name>'s Badges", or "Badges".
pub fn title(name: &str, own: bool) -> String {
    if own {
        "Your Badges".to_owned()
    } else if name.is_empty() {
        "Badges".to_owned()
    } else {
        format!("{name}'s Badges")
    }
}

#[derive(Default)]
struct Window {
    host: Host,
    /// Whose window it is: a late answer for anyone else is ignored.
    person: String,
    name: String,
    own: bool,
    /// None while they come.
    badges: Option<Vec<Badge>>,
    error: Option<String>,
    /// The links of the drawn rows, by their button.
    links: Vec<String>,
    /// The tree last drawn, so the same one isn't drawn twice.
    drawn: Option<Value>,
}

impl Window {
    fn start(&mut self, person: &str) {
        *self = Window { host: std::mem::take(&mut self.host), person: person.to_owned(), ..Window::default() };
        let (who, badges) = (format!("who:{person}"), format!("badges:{person}"));
        if let Some(answer) = self.host.ask(method::PEOPLE_GET, json!({ "person": person }), &who) {
            self.reply(&who, answer);
        }
        if let Some(answer) = self.host.ask(method::PEOPLE_BADGES, json!({ "person": person }), &badges) {
            self.reply(&badges, answer);
        }
        self.draw();
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        // Tags are `who:<person>` / `badges:<person>`; an answer for someone
        // whose window was replaced meanwhile is let go.
        let Some((kind, person)) = tag.split_once(':') else { return };
        if person != self.person {
            return;
        }
        match (kind, answer) {
            ("who", HostReturn::Ok(who)) => {
                self.name = who["display_name"].as_str().or(who["name"].as_str()).unwrap_or_default().to_owned();
                self.own = who["own"].as_bool().unwrap_or(false);
            }
            ("badges", HostReturn::Ok(answer)) => self.badges = Some(badges_of(&answer)),
            ("badges", HostReturn::Denied { reason } | HostReturn::Error { message: reason }) => {
                self.error = Some(if reason.is_empty() { "Couldn't read their badges.".to_owned() } else { reason });
            }
            _ => {}
        }
    }

    /// The window: the title, then the badges, loading line or the reason.
    fn draw(&mut self) {
        self.links.clear();
        let mut rows = vec![ui::row([ui::title(&title(&self.name, self.own))])];
        match (&self.badges, &self.error) {
            (_, Some(error)) => rows.push(ui::row([ui::muted(error)])),
            (None, None) => rows.push(ui::row([ui::muted("Loading the badges...")])),
            (Some(badges), None) if badges.is_empty() => rows.push(ui::row([ui::muted("No badges.")])),
            (Some(badges), None) => {
                for badge in badges {
                    let actions: Vec<Value> = match &badge.link {
                        Some(link) => {
                            self.links.push(link.clone());
                            vec![ui::small(ui::secondary(&format!("open.{}", self.links.len() - 1), "Open"))]
                        }
                        None => vec![],
                    };
                    rows.push(ui::row([ui::list_row(&badge.icon, &badge.description, "", false, actions)]));
                }
            }
        }
        let tree = ui::tree(rows);
        if self.drawn.as_ref() != Some(&tree) {
            self.drawn = Some(tree.clone());
            ui::dialog(tree);
        }
    }
}

impl Plugin for Window {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let replies = self.host.absorb(ctx).replies;
        let any = !replies.is_empty();
        for (tag, answer) in replies {
            self.reply(&tag, answer);
        }
        if any {
            self.draw();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::Menu { action, target } if action == "badges" => {
                let person = kit::text::discord_id(&target).unwrap_or(&target).to_owned();
                self.start(&person);
            }
            Input::Widget { slot, id, .. } if slot == "dialog" => {
                let link = id.strip_prefix("open.").and_then(|n| n.parse::<usize>().ok()).and_then(|n| self.links.get(n).cloned());
                if let Some(link) = link
                    && let Ok(HostReturn::Denied { reason } | HostReturn::Error { message: reason }) =
                        yapfast_pdk::call::send(method::OPEN_URL, json!({ "url": link }))
                {
                    ui::toast(&format!("Couldn't open the link: {reason}"));
                }
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Window);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_keep_their_order_and_links() {
        let answer = json!([
            { "id": "a", "description": "Active Developer", "icon": "https://cdn.discordapp.com/a.png" },
            { "id": "b", "description": " ", "icon": "x" },
            { "id": "c", "description": "Verified Bot", "icon": "https://cdn.discordapp.com/c.png", "link": "https://discord.com/bots" },
            { "id": "d", "description": "Odd", "icon": "", "link": "javascript:1" }
        ]);
        let badges = badges_of(&answer);
        assert_eq!(badges.len(), 3);
        assert_eq!(badges[0].description, "Active Developer");
        assert_eq!(badges[1].link.as_deref(), Some("https://discord.com/bots"));
        assert_eq!(badges[2].link, None);
        assert!(badges_of(&json!({})).is_empty());
    }

    #[test]
    fn titles() {
        assert_eq!(title("Ada", false), "Ada's Badges");
        assert_eq!(title("Ada", true), "Your Badges");
        assert_eq!(title("", false), "Badges");
    }
}
