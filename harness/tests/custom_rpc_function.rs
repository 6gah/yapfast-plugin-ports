//! Custom RPC: what reaches `activity.set` must be something the real host accepts, or the
//! person's activity silently never shows ("Couldn't show your activity"). The rules below
//! are the host's `ActivitySet::problems` (yapfast-plugin-api/src/account.rs).
use ports_harness::{Fake, ok};
use serde_json::{Value, json};

fn host_problem(set: &Value) -> Option<String> {
    let known = ["kind", "name", "details", "state", "start_ms", "end_ms", "application_id", "large_image", "large_text", "small_image", "small_text", "buttons", "url", "party"];
    for key in set.as_object()?.keys() {
        if !known.contains(&key.as_str()) {
            return Some(format!("unknown field {key}"));
        }
    }
    let kind = set["kind"].as_str().unwrap_or("playing");
    let url = set["url"].as_str();
    let streams = |u: &str| ["https://twitch.tv/", "https://www.twitch.tv/", "https://youtube.com/", "https://www.youtube.com/"].iter().any(|s| u.starts_with(s));
    match (url, kind) {
        (Some(u), "streaming") if !streams(u) => return Some("streaming url must be Twitch or YouTube".into()),
        (None, "streaming") => return Some("streaming needs url".into()),
        (Some(_), k) if k != "streaming" => return Some("url is for streaming".into()),
        _ => {}
    }
    if let Some(party) = set.get("party") {
        let size = party["size"].as_array()?;
        let (now, most) = (size[0].as_u64()?, size[1].as_u64()?);
        if now > most || most == 0 {
            return Some("party size".into());
        }
    }
    if set["name"].as_str().is_none_or(|n| n.trim().is_empty() || n.chars().count() > 128) {
        return Some("name".into());
    }
    if let Some(id) = set["application_id"].as_str()
        && !(id.len() <= 20 && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
    {
        return Some("application_id is a number".into());
    }
    if (set.get("large_image").is_some() || set.get("small_image").is_some()) && set.get("application_id").is_none() {
        return Some("pictures need an application_id".into());
    }
    for image in [&set["large_image"], &set["small_image"]] {
        if let Some(image) = image.as_str()
            && (image.len() > 2048 || image.starts_with("http://"))
        {
            return Some("picture must be https or an asset key".into());
        }
    }
    if let Some(buttons) = set["buttons"].as_array() {
        if buttons.len() > 2 {
            return Some("two buttons at most".into());
        }
        for b in buttons {
            if b["label"].as_str().is_none_or(|l| l.trim().is_empty()) || !b["url"].as_str().unwrap_or("").starts_with("https://") {
                return Some("a button opens an https address".into());
            }
        }
    }
    if let (Some(s), Some(e)) = (set["start_ms"].as_u64(), set["end_ms"].as_u64())
        && e < s
    {
        return Some("end before start".into());
    }
    None
}

fn sent(settings: &[(&str, Value)]) -> Value {
    let mut builder = Fake::new("custom-rpc").setting("name", json!("Roblox Studio"));
    for (key, value) in settings {
        builder = builder.setting(key, value.clone());
    }
    let mut fake = builder.start();
    fake.finish("activity.set", ok(json!(true)))
}

#[test]
fn the_plain_activity_is_accepted_by_the_host() {
    let set = sent(&[("details", json!("Building")), ("state", json!("Pets")), ("timer", json!("custom")), ("start", json!(1_700_000_000)), ("end", json!(1_700_003_600)),
        ("button1", json!("Play")), ("url1", json!("https://roblox.com"))]);
    assert_eq!(host_problem(&set), None, "{set}");
    assert_eq!(set["start_ms"], 1_700_000_000_000u64);
}

#[test]
fn pictures_without_an_application_id_do_not_sink_the_whole_activity() {
    let set = sent(&[("large_image", json!("https://i.imgur.com/x.png")), ("small_image", json!("mykey"))]);
    assert_eq!(host_problem(&set), None, "host refuses pictures with no application id; the rest must still show: {set}");
    let set = sent(&[("app_id", json!("1100000000000000009")), ("large_image", json!("https://i.imgur.com/x.png"))]);
    assert_eq!(host_problem(&set), None, "{set}");
    assert_eq!(set["large_image"], "https://i.imgur.com/x.png");
    assert_eq!(set["application_id"], "1100000000000000009");
}

#[test]
fn http_pictures_and_http_buttons_do_not_sink_the_activity() {
    let set = sent(&[("app_id", json!("1100000000000000009")), ("large_image", json!("http://insecure.example/x.png")), ("button1", json!("Site")), ("url1", json!("http://insecure.example"))]);
    assert_eq!(host_problem(&set), None, "{set}");
}

#[test]
fn a_streaming_activity_needs_a_twitch_or_youtube_address_else_it_is_playing() {
    let set = sent(&[("kind", json!("streaming")), ("stream_url", json!("https://twitch.tv/someone"))]);
    assert_eq!((host_problem(&set), set["kind"].as_str()), (None, Some("streaming")));
    let set = sent(&[("kind", json!("streaming")), ("stream_url", json!("https://example.com/live"))]);
    assert_eq!(host_problem(&set), None, "{set}");
    let set = sent(&[("kind", json!("streaming")), ("stream_url", json!("https://m.twitch.tv/someone"))]);
    assert_eq!(host_problem(&set), None, "{set}");
}

#[test]
fn a_bad_application_id_or_a_backwards_time_is_dropped_not_sent() {
    let set = sent(&[("app_id", json!("not-a-number"))]);
    assert_eq!(host_problem(&set), None, "{set}");
    let set = sent(&[("timer", json!("custom")), ("start", json!(2000)), ("end", json!(1000))]);
    assert_eq!(host_problem(&set), None, "{set}");
}

#[test]
fn the_switch_and_the_command_clear_and_set() {
    let mut fake = Fake::new("custom-rpc").setting("name", json!("Clock")).start();
    fake.finish("activity.set", ok(json!(true)));
    fake.change(json!({ "on": false }));
    assert_eq!(fake.waiting("activity.clear").len(), 1);
    fake.change(json!({ "on": true }));
    assert_eq!(fake.waiting("activity.set").len(), 1);
}
