//! Open In App: offers to open store and music links in their apps.
//!
//! Re-implemented from the behaviour of Vencord's OpenInApp (GPL-3.0); no code
//! of it is used. Yapfast asks a plugin about a link on one of its
//! `link-hosts` when the person clicks it, and shows the plugin's offer beside
//! Visit site in the leaving dialog.

use kit::{Host, ui};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

#[derive(Default)]
struct OpenInApp {
    host: Host,
}

/// The setting, the button's words and the app's address for a link.
pub fn app_link(url: &str) -> Option<(&'static str, &'static str, String)> {
    let (path, _) = url.split_once(['?', '#']).unwrap_or((url, ""));
    let parts = |rest: &str| rest.split('/').filter(|part| !part.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    if let Some(rest) = path.strip_prefix("https://open.spotify.com/") {
        let mut parts = parts(rest);
        if parts.first().is_some_and(|first| first.starts_with("intl-")) {
            parts.remove(0);
        }
        let kinds = ["track", "album", "artist", "playlist", "user", "episode", "show", "prerelease"];
        if parts.len() >= 2 && kinds.contains(&parts[0].as_str()) && parts[1].bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Some(("spotify", "Open in Spotify", format!("spotify:{}:{}", parts[0], parts[1])));
        }
        return None;
    }
    for host in ["https://steamcommunity.com/", "https://store.steampowered.com/", "https://help.steampowered.com/"] {
        if path.starts_with(host) && path.len() > host.len() {
            return Some(("steam", "Open in Steam", format!("steam://openurl/{url}")));
        }
    }
    if let Some(rest) = path.strip_prefix("https://store.epicgames.com/") {
        return (!rest.is_empty()).then(|| ("epic", "Open in Epic Games", format!("com.epicgames.launcher://store/{rest}")));
    }
    for host in ["https://tidal.com/", "https://listen.tidal.com/"] {
        if let Some(rest) = path.strip_prefix(host) {
            let mut parts = parts(rest);
            if parts.first().is_some_and(|first| first == "browse") {
                parts.remove(0);
            }
            let kinds = ["track", "album", "artist", "playlist", "user", "video", "mix"];
            if parts.len() >= 2 && kinds.contains(&parts[0].as_str()) {
                return Some(("tidal", "Open in Tidal", format!("tidal://{}/{}", parts[0], parts[1])));
            }
        }
    }
    for host in ["https://music.apple.com/", "https://geo.music.apple.com/"] {
        if let Some(rest) = path.strip_prefix(host) {
            let mut parts = parts(rest);
            if parts.first().is_some_and(|first| first.len() == 2) {
                parts.remove(0);
            }
            let kinds = ["album", "artist", "playlist", "song", "curator"];
            if parts.len() >= 2 && kinds.contains(&parts[0].as_str()) {
                return Some(("apple", "Open in Apple Music", format!("itunes://music.apple.com/us/{}", parts.join("/"))));
            }
        }
    }
    for host in ["https://www.roblox.com/games/", "https://roblox.com/games/"] {
        if let Some(rest) = path.strip_prefix(host) {
            let id = rest.split('/').next().unwrap_or_default();
            if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
                return Some(("roblox", "Play in Roblox", format!("roblox://placeId={id}")));
            }
        }
    }
    // Equicord's two: VRChat pages in VRCX, Telegram names in Telegram.
    if let Some(rest) = path.strip_prefix("https://vrchat.com/home/") {
        let (kind, id) = rest.split_once('/').unwrap_or((rest, ""));
        if ["user", "avatar", "world", "group"].contains(&kind) && !id.is_empty() {
            return Some(("vrcx", "Open in VRCX", format!("vrcx://{kind}/{id}")));
        }
    }
    if let Some(name) = url.strip_prefix("https://t.me/") {
        if !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Some(("telegram", "Open in Telegram", format!("tg://resolve?domain={name}")));
        }
    }
    None
}

/// The settings page: the manifest's switches, grouped.
fn page() {
    let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
    let mut rows = ui::group("Music", [form(&["spotify", "tidal", "apple"])]);
    rows.extend(ui::group("Games", [form(&["steam", "epic", "roblox"])]));
    rows.extend(ui::group("Other apps", [form(&["vrcx", "telegram"])]));
    ui::set_slot("settings.page", ui::tree(rows));
}

impl Plugin for OpenInApp {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(link) = hook.link() else {
            return Ok(HookOutcome::unchanged());
        };
        Ok(match app_link(&link.url) {
            Some((setting, label, uri)) if self.host.boolean(setting) => HookOutcome::offer(link, label, uri),
            _ => HookOutcome::unchanged(),
        })
    }
}

yapfast_plugin!(OpenInApp);

#[cfg(test)]
mod tests {
    use super::app_link;

    fn uri(url: &str) -> Option<String> {
        app_link(url).map(|(_, _, uri)| uri)
    }

    #[test]
    fn links() {
        assert_eq!(uri("https://open.spotify.com/intl-de/track/4uLU6hMCjMI75M1A2tKUQC?si=x").unwrap(), "spotify:track:4uLU6hMCjMI75M1A2tKUQC");
        assert_eq!(uri("https://store.steampowered.com/app/620/").unwrap(), "steam://openurl/https://store.steampowered.com/app/620/");
        assert_eq!(uri("https://store.epicgames.com/en-US/p/fortnite").unwrap(), "com.epicgames.launcher://store/en-US/p/fortnite");
        assert_eq!(uri("https://listen.tidal.com/album/12345").unwrap(), "tidal://album/12345");
        assert_eq!(uri("https://music.apple.com/gb/album/name/123?i=4").unwrap(), "itunes://music.apple.com/us/album/name/123");
        assert_eq!(uri("https://www.roblox.com/games/920587237/Adopt-Me").unwrap(), "roblox://placeId=920587237");
        assert_eq!(uri("https://vrchat.com/home/world/wrld_1234-ab").unwrap(), "vrcx://world/wrld_1234-ab");
        assert_eq!(uri("https://t.me/durov").unwrap(), "tg://resolve?domain=durov");
        assert_eq!(uri("https://t.me/durov/12"), None);
        assert_eq!(uri("https://vrchat.com/home/launch"), None);
        assert_eq!(uri("https://open.spotify.com/"), None);
        assert_eq!(uri("https://example.com/track/1"), None);
    }
}
