//! User Voice Show in the helper: people in a voice channel get an icon in the
//! member list and after their name in chat, a section on their profile, and
//! every setting changes what is drawn.
use std::cell::RefCell;
use std::rc::Rc;

use ports_harness::{Fake, ok, pending, words};
use serde_json::{Value, json};

type Sidebar = Rc<RefCell<Value>>;

/// Ann (you) and Bo (muted, camera) in Lounge on server 1; Cy alone in a DM call; Di in a hidden-away channel of server 2.
fn rooms() -> Value {
    json!([
        { "id": "discord:1:2", "name": "Lounge", "network": "discord", "server": "1", "voice": [
            { "id": "100000000000000010", "name": "Ann", "own": true, "muted": false, "deafened": false, "speaking": false, "streaming": false, "video": false },
            { "id": "100000000000000011", "name": "Bo", "own": false, "muted": true, "deafened": false, "speaking": false, "streaming": false, "video": false },
            { "id": "100000000000000013", "name": "Ed", "own": false, "muted": false, "deafened": false, "speaking": false, "streaming": true, "video": false }] },
        { "id": "discord:@me:5", "name": "Cy", "network": "discord", "dm": true, "voice": [
            { "id": "100000000000000012", "name": "Cy", "own": false, "muted": false, "deafened": true, "speaking": false, "streaming": false, "video": false }] },
        { "id": "discord:2:3", "name": "Quiet", "network": "discord", "server": "2", "voice": [
            { "id": "100000000000000014", "name": "Di", "own": false, "muted": false, "deafened": false, "speaking": false, "streaming": false, "video": false }] },
        { "id": "discord:1:9", "name": "general", "network": "discord", "server": "1", "voice": [] }
    ])
}

fn start(settings: &[(&str, Value)]) -> (Fake, Sidebar) {
    let side: Sidebar = Rc::new(RefCell::new(rooms()));
    let again = side.clone();
    let mut builder = Fake::new("user-voice-show")
        .answer("rooms.list", move |_| ok(again.borrow().clone()))
        .answer("messages.get", |payload| {
            let author = payload["message"].as_str().unwrap_or_default().split('.').next().unwrap_or_default().to_owned();
            ok(json!({ "id": payload["message"], "author": { "id": author } }))
        })
        .answer("servers.list", |_| ok(json!([{ "id": "1", "name": "Fox Den", "muted": false }, { "id": "2", "name": "Memes", "muted": false }])));
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    (builder.start(), side)
}

fn badge(fake: &mut Fake, id: &str) -> Value {
    fake.member(id, "someone", false, &[])
}

fn author(fake: &mut Fake, room: &str, id: &str, own: bool) -> Value {
    // The host names an author by display name: the plugin reads the message once (`<id>.m`) for the id.
    let message = format!("{id}.m");
    fake.decorate(room, &message, id, "hi", own);
    fake.decorate(room, &message, id, "hi", own)
}

#[test]
fn start_is_quiet_and_asks_the_sidebar() {
    let (fake, _) = start(&[]);
    assert!(fake.has("servers.read") && fake.has("voice.read") && fake.has("people.read"));
    assert!(!fake.has("messages.send"), "it sends nothing (messages.read is for the author id of a row)");
    assert!(!fake.called_with("rooms.list").is_empty() && !fake.called_with("servers.list").is_empty());
    assert!(fake.toasts.is_empty() && fake.notices.is_empty());
    let page = fake.slots["settings.page"].to_string();
    for key in ["profile", "members", "messages", "private_calls", "own", "words", "status_icons", "live", "tone", "current_channel_colour", "tone_here", "badge_look", "profile_people", "ignore_menus", "refresh", "show_time", "time_profile", "time_messages", "time_members", "time_format", "time_unknown"] {
        assert!(page.contains(&format!("\"{key}\"")), "{key} isn't on the page");
    }
    assert!(page.contains("scope.mode"), "the servers and channels picker is there");
    fake.assert_clean();
}

#[test]
fn the_member_list_gets_an_icon_by_what_they_are_doing() {
    let (mut fake, _) = start(&[]);
    // Ann is in the channel, so the others there are in your channel: green.
    let bo = badge(&mut fake, "discord:100000000000000011");
    assert_eq!((bo["icon"].as_str(), bo["tone"].as_str(), bo["look"].as_str()), (Some("mic-off"), Some("success"), Some("plain")), "{bo}");
    assert!(bo.get("text").is_none_or(|text| text == ""), "icon alone");
    let cy = badge(&mut fake, "100000000000000012");
    assert_eq!((cy["icon"].as_str(), cy["tone"].as_str()), (Some("volume-off"), Some("muted")), "a DM call isn't your channel: {cy}");
    let ed = badge(&mut fake, "100000000000000013");
    assert_eq!((ed["text"].as_str(), ed["tone"].as_str(), ed["look"].as_str()), (Some("LIVE"), Some("danger"), Some("solid")), "{ed}");
    assert!(badge(&mut fake, "100000000000000099").is_null(), "nobody in voice");
    assert!(badge(&mut fake, "discord:100000000000000015").is_null());
    fake.assert_clean();
}

#[test]
fn author_line_icon_has_a_tooltip() {
    let (mut fake, _) = start(&[]);
    let bo = author(&mut fake, "discord:1:9", "100000000000000011", false);
    let one = &bo["author"][0];
    assert_eq!((one["icon"].as_str(), one["tone"].as_str()), (Some("mic-off"), Some("success")), "{bo}");
    let tip = one["tooltip"].as_str().unwrap();
    assert!(tip.contains("In a Voice Channel: Fox Den \u{b7} Lounge") && tip.contains("muted") && tip.contains("With Ann and Ed"), "{tip}");
    let cy = author(&mut fake, "discord:1:9", "100000000000000012", false);
    assert!(cy["author"][0]["tooltip"].as_str().unwrap().starts_with("In a Call: Cy"), "{cy}");
    assert!(author(&mut fake, "discord:1:9", "100000000000000099", false).is_null());
    // Yourself: shown unless the setting says not.
    assert!(author(&mut fake, "discord:1:9", "100000000000000010", true).get("author").is_some());
    fake.change(json!({ "own": false }));
    assert!(author(&mut fake, "discord:1:9", "100000000000000010", true).is_null(), "your own icon is off");
    assert!(author(&mut fake, "discord:1:9", "100000000000000011", false).get("author").is_some(), "others still show");
    fake.assert_clean();
}

#[test]
fn where_to_show_switches() {
    let (mut fake, _) = start(&[]);
    fake.change(json!({ "members": false }));
    assert!(badge(&mut fake, "100000000000000011").is_null(), "member list off");
    assert!(author(&mut fake, "discord:1:9", "100000000000000011", false).get("author").is_some(), "messages still on");
    fake.change(json!({ "members": true, "messages": false }));
    assert!(author(&mut fake, "discord:1:9", "100000000000000011", false).is_null(), "messages off");
    assert!(!badge(&mut fake, "100000000000000011").is_null());
    fake.change(json!({ "private_calls": false }));
    assert!(badge(&mut fake, "100000000000000012").is_null() && author(&mut fake, "discord:1:9", "100000000000000012", false).is_null(), "DM and group calls off");
    assert!(!badge(&mut fake, "100000000000000011").is_null(), "a server's channel stays");
    fake.assert_clean();
}

#[test]
fn look_settings() {
    let (mut fake, _) = start(&[]);
    fake.change(json!({ "status_icons": false }));
    assert_eq!(badge(&mut fake, "100000000000000011")["icon"], "volume", "no status icons: the speaker");
    fake.change(json!({ "status_icons": true, "live": false }));
    let ed = badge(&mut fake, "100000000000000013");
    assert_eq!(ed["icon"], "volume");
    assert_ne!(ed["text"], "LIVE");
    fake.change(json!({ "live": true, "tone": "accent", "current_channel_colour": false }));
    assert_eq!(badge(&mut fake, "100000000000000011")["tone"], "accent", "no colour for your own channel: the plain tone");
    fake.change(json!({ "current_channel_colour": true, "tone_here": "warning" }));
    assert_eq!(badge(&mut fake, "100000000000000011")["tone"], "warning");
    fake.change(json!({ "tone_here": "success", "badge_look": "tint" }));
    assert_eq!(badge(&mut fake, "100000000000000011")["look"], "tint");
    fake.change(json!({ "badge_look": "solid", "words": "channel" }));
    let bo = badge(&mut fake, "100000000000000011");
    assert_eq!((bo["look"].as_str(), bo["text"].as_str()), (Some("solid"), Some("Lounge")), "{bo}");
    fake.change(json!({ "words": "server" }));
    assert_eq!(badge(&mut fake, "100000000000000011")["text"], "Fox Den \u{b7} Lounge".chars().take(16).collect::<String>());
    let author_badge = author(&mut fake, "discord:1:9", "100000000000000011", false);
    assert_eq!(author_badge["author"][0]["text"], "Fox Den \u{b7} Lounge", "{author_badge}");
    fake.assert_clean();
}

#[test]
fn a_channel_that_is_not_yours_is_not_green() {
    let (mut fake, side) = start(&[]);
    // Ann leaves; Bo isn't in your channel any more.
    *side.borrow_mut() = {
        let mut now = rooms();
        now[0]["voice"].as_array_mut().unwrap().remove(0);
        now
    };
    fake.tick("poll");
    assert_eq!(badge(&mut fake, "100000000000000011")["tone"], "muted");
    // A call event names your channel: green again, with no new read needed to know.
    fake.event("voice_state", None, None, true, json!({ "room": "discord:1:2", "name": "Lounge", "phase": "connected", "people": [] }));
    assert_eq!(badge(&mut fake, "100000000000000011")["tone"], "success");
    fake.event("voice_state", None, None, true, json!({ "room": null, "people": [] }));
    assert_eq!(badge(&mut fake, "100000000000000011")["tone"], "muted", "the call ended");
    fake.assert_clean();
}

#[test]
fn a_mute_in_your_call_does_not_redraw_everything() {
    let (mut fake, _) = start(&[]);
    // Joining a call changes which channel is yours: everything is drawn again.
    fake.clear();
    fake.event("voice_state", None, None, true, json!({ "room": "discord:1:2", "name": "Lounge", "phase": "connected", "people": [] }));
    assert!(!fake.called_with("ui.redecorate").is_empty() && !fake.called_with("ui.redecorate_members").is_empty(), "the call changed");
    // A mute, a camera or someone arriving in the same call: the sidebar is the same, nothing is redrawn.
    fake.clear();
    fake.event("voice_state", None, None, true, json!({ "room": "discord:1:2", "name": "Lounge", "phase": "connected", "people": [{ "id": "x", "muted": true }] }));
    fake.event("voice_state", None, None, true, json!({ "room": "discord:1:2", "name": "Lounge", "phase": "connected", "people": [{ "id": "x", "video": true }] }));
    assert!(fake.called_with("ui.redecorate").is_empty() && fake.called_with("ui.redecorate_members").is_empty(), "nothing moved: {:?}", fake.methods());
    assert!(fake.called_with("rooms.list").iter().all(|call| call == &json!({})), "no limit sent: {:?}", fake.called_with("rooms.list"));
    // Leaving it is a change again.
    fake.event("voice_state", None, None, true, json!({ "room": null, "people": [] }));
    assert!(!fake.called_with("ui.redecorate_members").is_empty(), "the call ended");
    fake.assert_clean();
}

#[test]
fn a_change_in_who_is_where_asks_again() {
    let (mut fake, side) = start(&[]);
    fake.clear();
    fake.tick("poll");
    assert!(fake.called_with("ui.redecorate").is_empty() && fake.called_with("ui.redecorate_members").is_empty(), "nothing changed, nothing redrawn");
    *side.borrow_mut() = json!([{ "id": "discord:1:2", "name": "Lounge", "server": "1", "voice": [{ "id": "100000000000000077", "name": "Zed" }] }]);
    fake.tick("poll");
    assert!(!fake.called_with("ui.redecorate").is_empty() && !fake.called_with("ui.redecorate_members").is_empty());
    assert!(!badge(&mut fake, "100000000000000077").is_null());
    assert!(badge(&mut fake, "100000000000000011").is_null(), "Bo left");
    fake.assert_clean();
}

#[test]
fn a_late_or_failed_read_is_quiet() {
    let mut fake = Fake::new("user-voice-show").answer("rooms.list", |_| pending("later")).answer("servers.list", |_| ports_harness::denied("no")).start();
    assert!(badge(&mut fake, "100000000000000011").is_null());
    fake.finish("rooms.list", ok(rooms()));
    assert!(!badge(&mut fake, "100000000000000011").is_null(), "the late answer arrived");
    fake.tick("poll");
    assert!(fake.toasts.is_empty() && fake.notices.is_empty());
    // A broken answer changes nothing.
    fake.finish("rooms.list", ok(json!("nonsense")));
    assert!(badge(&mut fake, "100000000000000011").is_null(), "an answer with no rooms means nobody is in voice");
    fake.assert_clean();
}

#[test]
fn the_profile_names_the_channel() {
    let (mut fake, side) = start(&[]);
    fake.profile_open("discord:100000000000000011", Some("1"));
    let section = fake.person_slot("profile.section", "discord:100000000000000011").expect("a section for Bo").clone();
    let text = words(&section);
    for want in ["In a Voice Channel", "Lounge", "Fox Den", "Muted", "With Ann and Ed", "View Channel"] {
        assert!(text.contains(want), "{want} missing: {text}");
    }
    assert!(section.to_string().contains("mic-off"), "the status icon leads the channel");
    assert!(!text.contains("#Lounge"), "a voice channel has no hash: {text}");
    // Nobody in voice: no section.
    fake.profile_open("discord:100000000000000099", None);
    assert!(fake.person_slot("profile.section", "discord:100000000000000099").is_none());
    assert!(fake.slots.get("profile.section").is_none(), "never drawn for everyone");
    // The DM call.
    fake.profile_open("100000000000000012", None);
    let dm = words(fake.person_slot("profile.section", "100000000000000012").unwrap());
    assert!(dm.contains("In a Call") && dm.contains("View Call") && dm.contains("Deafened"), "{dm}");
    // The button opens the channel.
    fake.click("profile.section", "view.1:2", "discord:100000000000000011");
    assert_eq!(fake.last("discord.open_room"), json!({ "room": "discord:1:2" }));
    // Bo leaves while the card is open: the section goes.
    *side.borrow_mut() = json!([]);
    fake.tick("poll");
    assert!(fake.person_slot("profile.section", "discord:100000000000000011").is_none(), "Bo left");
    fake.assert_clean();
}

#[test]
fn profile_settings() {
    let (mut fake, _) = start(&[]);
    fake.change(json!({ "profile_people": 1 }));
    fake.profile_open("discord:100000000000000011", Some("1"));
    assert!(words(fake.person_slot("profile.section", "discord:100000000000000011").unwrap()).contains("With Ann and 1 more"));
    fake.change(json!({ "profile_people": 0 }));
    assert!(!words(fake.person_slot("profile.section", "discord:100000000000000011").unwrap()).contains("With "), "no names");
    fake.change(json!({ "profile": false }));
    assert!(fake.person_slot("profile.section", "discord:100000000000000011").is_none(), "the section is off");
    fake.profile_open("discord:100000000000000011", Some("1"));
    assert!(fake.person_slot("profile.section", "discord:100000000000000011").is_none());
    fake.assert_clean();
}

#[test]
fn the_menu_goes_to_their_channel() {
    let (mut fake, _) = start(&[]);
    fake.menu("goto", "discord:100000000000000011");
    assert_eq!(fake.last("discord.open_room"), json!({ "room": "discord:1:2" }));
    fake.clear();
    fake.menu("goto", "100000000000000099");
    assert!(fake.called_with("discord.open_room").is_empty());
    assert_eq!(fake.toasts.last().map(String::as_str), Some("They aren't in a voice channel"));
    fake.assert_clean();
}

#[test]
fn ignoring_channels_and_servers() {
    let (mut fake, _) = start(&[]);
    // The channel's menu adds it to the list: nobody there shows now.
    fake.menu("ignore_channel", "discord:1:2");
    assert_eq!(fake.storage["scope"]["channels"][0]["id"], "discord:1:2");
    assert!(badge(&mut fake, "100000000000000011").is_null() && author(&mut fake, "discord:1:9", "100000000000000011", false).is_null());
    assert!(!badge(&mut fake, "100000000000000014").is_null(), "other channels stay");
    assert!(fake.toasts.last().unwrap().contains("ignored"), "{:?}", fake.toasts);
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("#Lounge"), "the list names it: {page}");
    // Again takes it off.
    fake.menu("ignore_channel", "discord:1:2");
    assert!(!badge(&mut fake, "100000000000000011").is_null());
    assert!(fake.toasts.last().unwrap().contains("shows"));
    // A whole server.
    fake.menu("ignore_server", "2");
    assert_eq!(fake.storage["scope"]["servers"][0], json!({ "id": "2", "name": "Memes" }));
    assert!(badge(&mut fake, "100000000000000014").is_null() && !badge(&mut fake, "100000000000000011").is_null());
    // Only in listed places.
    fake.set_widget("settings.page", "scope.mode", "Only in these", "");
    assert!(badge(&mut fake, "100000000000000011").is_null(), "an only-list with nothing else covers nothing");
    assert!(!badge(&mut fake, "100000000000000014").is_null(), "server 2 is the one listed");
    fake.assert_clean();
}

#[test]
fn the_menu_rows_follow_their_setting_and_the_pace_is_kept() {
    let (mut fake, _) = start(&[("refresh", json!("60"))]);
    let menus = fake.manifest["menus"].as_array().unwrap().clone();
    assert_eq!(menus.iter().filter(|row| row["when"]["setting"]["setting"] == "ignore_menus").count(), 2);
    assert!(fake.called_with("timers.every").iter().any(|call| call.to_string().contains("60000")), "{:?}", fake.methods());
    fake.change(json!({ "refresh": "10" }));
    assert!(fake.called_with("timers.every").iter().any(|call| call.to_string().contains("10000")), "re-armed at the new pace");
    fake.assert_clean();
}

/// Zed arrives in Lounge a minute and a half after the first look.
fn zed_joins(fake: &mut Fake, side: &Sidebar) {
    let mut now = rooms();
    now[0]["voice"].as_array_mut().unwrap().push(json!({ "id": "100000000000000077", "name": "Zed", "own": false, "muted": false, "deafened": false, "speaking": false, "streaming": false, "video": false }));
    *side.borrow_mut() = now;
    fake.clock_ms += 20_000;
    fake.tick("poll");
}

const ZED: &str = "discord:100000000000000077";
const BO: &str = "discord:100000000000000011";

#[test]
fn time_in_voice_is_told_for_arrivals_only() {
    let (mut fake, side) = start(&[]);
    zed_joins(&mut fake, &side);
    fake.clock_ms += 12 * 60_000;
    fake.tick("poll");
    let tip = author(&mut fake, "discord:1:9", "100000000000000077", false)["author"][0]["tooltip"].as_str().unwrap().to_owned();
    assert!(tip.starts_with("In a Voice Channel: Fox Den \u{b7} Lounge") && tip.ends_with(". In voice for 12m"), "{tip}");
    // Bo was there at the first look: no time, as in the PR.
    let bo = author(&mut fake, "discord:1:9", "100000000000000011", false)["author"][0]["tooltip"].as_str().unwrap().to_owned();
    assert!(!bo.contains("In voice for"), "{bo}");
    fake.profile_open(ZED, Some("1"));
    let text = words(fake.person_slot("profile.section", ZED).unwrap());
    assert!(text.contains("In voice for 12m"), "{text}");
    assert!(fake.person_slot("profile.section", ZED).unwrap().to_string().contains("clock"), "native clock icon");
    fake.profile_open(BO, Some("1"));
    assert!(!words(fake.person_slot("profile.section", BO).unwrap()).contains("In voice for"));
    // The member list says nothing of it unless asked.
    assert!(badge(&mut fake, "100000000000000077").get("text").is_none_or(|t| t == ""));
    fake.assert_clean();
}

#[test]
fn time_settings_change_what_is_drawn() {
    let (mut fake, side) = start(&[]);
    zed_joins(&mut fake, &side);
    fake.clock_ms += 65 * 60_000;
    fake.tick("poll");
    fake.change(json!({ "time_members": true }));
    assert_eq!(badge(&mut fake, "100000000000000077")["text"], "1h 05m");
    fake.change(json!({ "time_format": "words" }));
    assert_eq!(badge(&mut fake, "100000000000000077")["text"], "1 hour 5 minutes");
    fake.change(json!({ "time_format": "clock", "words": "channel" }));
    assert_eq!(badge(&mut fake, "100000000000000077")["text"], "Lounge \u{b7} 1:05");
    fake.profile_open(ZED, Some("1"));
    assert!(words(fake.person_slot("profile.section", ZED).unwrap()).contains("In voice for 1:05"));
    // LIVE keeps its word.
    assert_eq!(badge(&mut fake, "100000000000000013")["text"], "LIVE");
    // Each surface has its own switch.
    fake.change(json!({ "time_members": false, "time_messages": false, "time_format": "yapfast" }));
    assert!(!author(&mut fake, "discord:1:9", "100000000000000077", false)["author"][0]["tooltip"].as_str().unwrap().contains("In voice for"));
    fake.change(json!({ "time_profile": false }));
    fake.profile_open(ZED, Some("1"));
    assert!(!words(fake.person_slot("profile.section", ZED).unwrap()).contains("In voice for"));
    // The master switch.
    fake.change(json!({ "time_profile": true, "time_messages": true, "show_time": false }));
    assert!(!author(&mut fake, "discord:1:9", "100000000000000077", false)["author"][0]["tooltip"].as_str().unwrap().contains("In voice for"));
    fake.assert_clean();
}

#[test]
fn people_already_there_can_be_counted_from_the_first_look() {
    let (mut fake, _) = start(&[("time_unknown", json!(true))]);
    fake.clock_ms += 5 * 60_000;
    fake.tick("poll");
    let tip = author(&mut fake, "discord:1:9", "100000000000000011", false)["author"][0]["tooltip"].as_str().unwrap().to_owned();
    assert!(tip.ends_with(". In voice for at least 5m"), "{tip}");
    fake.change(json!({ "time_members": true }));
    assert_eq!(badge(&mut fake, "100000000000000011")["text"], "5m+");
    fake.assert_clean();
}

#[test]
fn a_move_or_a_return_starts_the_time_again_and_a_leave_ends_it() {
    let (mut fake, side) = start(&[]);
    zed_joins(&mut fake, &side);
    fake.clock_ms += 10 * 60_000;
    // Zed moves to Quiet.
    let mut now = rooms();
    now[2]["voice"].as_array_mut().unwrap().push(json!({ "id": "100000000000000077", "name": "Zed" }));
    *side.borrow_mut() = now;
    fake.tick("poll");
    assert!(author(&mut fake, "discord:1:9", "100000000000000077", false)["author"][0]["tooltip"].as_str().unwrap().ends_with("In voice for <1m"));
    // Zed leaves.
    *side.borrow_mut() = rooms();
    fake.tick("poll");
    assert!(author(&mut fake, "discord:1:9", "100000000000000077", false).is_null());
    fake.assert_clean();
}

#[test]
fn a_time_is_drawn_again_each_minute_and_not_each_read() {
    let (mut fake, side) = start(&[]);
    zed_joins(&mut fake, &side);
    fake.clear();
    fake.tick("poll");
    assert!(fake.called_with("ui.redecorate").is_empty(), "same minute, same sidebar: nothing drawn");
    fake.clock_ms += 61_000;
    fake.tick("poll");
    assert!(!fake.called_with("ui.redecorate").is_empty(), "a minute on");
    fake.change(json!({ "show_time": false }));
    fake.clear();
    fake.clock_ms += 120_000;
    fake.tick("poll");
    assert!(fake.called_with("ui.redecorate").is_empty(), "no time shown: no timed redraw");
    fake.assert_clean();
}

/// One run that draws everything for the review's pictures: the member list's
/// icons, the author line's, a profile section and the settings page.
#[test]
fn drawings_for_the_review() {
    let (mut fake, side) = start(&[("words", json!("channel"))]);
    for id in ["100000000000000011", "100000000000000012", "100000000000000013"] {
        assert!(!badge(&mut fake, id).is_null());
    }
    assert!(author(&mut fake, "discord:1:9", "100000000000000011", false).get("author").is_some());
    fake.profile_open("discord:100000000000000011", Some("1"));
    assert!(fake.person_slot("profile.section", "discord:100000000000000011").is_some());
    zed_joins(&mut fake, &side);
    fake.clock_ms += 12 * 60_000;
    fake.tick("poll");
    fake.change(json!({ "time_members": true }));
    assert!(!badge(&mut fake, "100000000000000077").is_null());
    fake.profile_open(ZED, Some("1"));
    fake.keep_drawings("user-voice-show");
    fake.assert_clean();
}

#[test]
fn live_after_a_name_in_chat_is_sent_as_accent() {
    let (mut fake, _) = start(&[]);
    // The member list's LIVE is danger; an author badge can't take it, so the tone drawn is accent.
    let live = author(&mut fake, "discord:1:9", "100000000000000013", false);
    assert_eq!(live["author"][0]["text"], "LIVE", "{live}");
    assert_eq!(live["author"][0]["tone"], "accent", "{live}");
    fake.assert_clean();
}
