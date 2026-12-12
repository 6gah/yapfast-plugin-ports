//! File Pills in the helper: a bare link to a Discord file is answered with a
//! replacement under its name; masked ones, other links and plain text aren't.
use ports_harness::Fake;
use serde_json::json;

const URL: &str = "https://cdn.discordapp.com/attachments/1/2/cat_pic.png?ex=a&hm=b";

#[test]
fn a_bare_file_link_is_replaced_by_its_name() {
    let mut fake = Fake::new("file-pills").start();
    let answer = fake.decorate("discord:1:2", "d:1", "5", &format!("look {URL}"), false);
    assert_eq!(answer, json!({ "replace": [{ "from": URL, "to": format!("[cat\\_pic.png]({URL})") }] }));
    let own = fake.decorate("discord:1:2", "d:2", "5", &format!("{URL}"), true);
    assert_eq!(own["replace"][0]["from"], URL, "your own too");
    let media = "https://media.discordapp.net/attachments/1/2/clip.mp4?ex=1";
    let both = fake.decorate("discord:1:2", "d:3", "5", &format!("{URL} {media}"), false);
    assert_eq!(both["replace"].as_array().unwrap().len(), 2);
    fake.assert_clean();
}

#[test]
fn what_isnt_a_bare_file_link_is_left_alone() {
    let mut fake = Fake::new("file-pills").start();
    for body in [
        "hello".to_owned(),
        String::new(),
        format!("[words]({URL})"),
        format!("`{URL}`"),
        "https://cdn.discordapp.com/avatars/1/a.png and https://example.com/attachments/1/2/a.png".to_owned(),
    ] {
        assert_eq!(fake.decorate("discord:1:2", "d:1", "5", &body, false), json!(null), "{body}");
    }
    fake.assert_clean();
}

#[test]
fn the_switches_change_the_words() {
    let url = "https://cdn.discordapp.com/attachments/1/2/my%20pic.png";
    let mut fake = Fake::new("file-pills").setting("decode", json!(true)).start();
    let answer = fake.decorate("discord:1:2", "d:1", "5", url, false);
    assert_eq!(answer["replace"][0]["to"], format!("[my pic.png]({url})"));
    fake.change(json!({ "decode": false }));
    let answer = fake.decorate("discord:1:2", "d:2", "5", url, false);
    assert_eq!(answer["replace"][0]["to"], format!("[my%20pic.png]({url})"));
    fake.assert_clean();
}
