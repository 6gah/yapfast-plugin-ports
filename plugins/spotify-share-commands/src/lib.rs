//! Spotify Share Commands: /track, /album and /artist.
//!
//! Re-implemented from the behaviour of Vencord's SpotifyShareCommands
//! (GPL-3.0); no code of it is used. Yapfast's Spotify answer names the track
//! by its URI but gives no ID for the album or the artist, so those two share
//! a Spotify search link for their names.

use kit::Host;
use kit::text::url_encode;
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const SEARCH: &str = "https://open.spotify.com/search/";

#[derive(Default)]
struct Share {
    host: Host,
}

/// What a command shares, from `spotify.now`'s answer.
pub fn link(kind: &str, now: &Value) -> Result<String, String> {
    if now.is_null() || (now["track"].is_null() && now["uri"].is_null()) {
        return Err("You're not listening to any music.".to_owned());
    }
    let artists: Vec<&str> = now["artists"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    match kind {
        "track" => {
            let uri = now["uri"].as_str().unwrap_or_default();
            let id = uri.strip_prefix("spotify:track:").filter(|id| !id.is_empty());
            match id {
                Some(id) => Ok(format!("https://open.spotify.com/track/{id}")),
                None => Err("Failed to find the track on spotify.".to_owned()),
            }
        }
        "album" => {
            let album = now["album"].as_str().filter(|a| !a.is_empty()).ok_or("Failed to find the album on Spotify.")?;
            let query = match artists.first() {
                Some(artist) => format!("{album} {artist}"),
                None => album.to_owned(),
            };
            Ok(format!("{SEARCH}{}/albums", url_encode(&query)))
        }
        _ => {
            let artist = artists.first().ok_or("Failed to find the artist on Spotify.")?;
            Ok(format!("{SEARCH}{}/artists", url_encode(artist)))
        }
    }
}

impl Share {
    fn finish(&self, room: &str, kind: &str, message: &str, answer: HostReturn) -> Reply {
        let now = match answer {
            HostReturn::Ok(value) => value,
            HostReturn::Denied { reason } => return self.fail(reason),
            HostReturn::Error { message } => return self.fail(message),
            _ => return self.fail("Spotify didn't answer."),
        };
        match link(kind, &now) {
            Ok(url) => {
                let body = if message.trim().is_empty() { url } else { format!("{} {url}", message.trim()) };
                kit::post(method::MESSAGES_SEND, json!({ "room": room, "body": body }));
                Reply::None
            }
            Err(why) => self.fail(why),
        }
    }

    /// The original answers a failure with a line only you see in the chat
    /// (sendBotMessage); Yapfast has no such line, so it is a corner card.
    fn fail(&self, why: impl AsRef<str>) -> Reply {
        kit::ui::toast(why.as_ref());
        Reply::None
    }
}

impl Plugin for Share {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load("{}");
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        for (tag, answer) in self.host.absorb(ctx).replies {
            // tag: kind|room|message
            let mut parts = tag.splitn(3, '|');
            let (kind, room, message) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
            self.finish(room, kind, message, answer);
        }
    }

    fn command(&mut self, _ctx: &Context<'_>, command: Command) -> Result<Reply> {
        let room = command.room.clone().unwrap_or_default();
        if room.is_empty() {
            return Ok(self.fail("Open a conversation first."));
        }
        let message = command.string("message").unwrap_or_default().to_owned();
        let tag = format!("{}|{room}|{message}", command.name);
        Ok(match self.host.ask(method::SPOTIFY_NOW, json!({}), &tag) {
            Some(answer) => self.finish(&room, &command.name, &message, answer),
            None => Reply::None,
        })
    }
}

yapfast_plugin!(Share);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        let now = json!({ "playing": true, "track": "Song", "artists": ["A B", "C"], "album": "Al", "uri": "spotify:track:abc123" });
        assert_eq!(link("track", &now).unwrap(), "https://open.spotify.com/track/abc123");
        assert_eq!(link("album", &now).unwrap(), "https://open.spotify.com/search/Al%20A%20B/albums");
        assert_eq!(link("artist", &now).unwrap(), "https://open.spotify.com/search/A%20B/artists");
        assert!(link("track", &Value::Null).is_err());
        assert!(link("track", &json!({ "track": "Local", "uri": "spotify:local:x" })).is_err());
    }
}
