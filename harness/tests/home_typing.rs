//! home-typing in the helper: a DM's typing event marks the home button (icon, badge, tooltip), a message or the
//! hold time takes it back, and every setting changes what is drawn.
use ports_harness::Fake;
use serde_json::{Value, json};

const DM: &str = "discord:@me:900";
const GROUP: &str = "discord:@me:901";
const SERVER: &str = "discord:1:9";
const ADA: &str = "1400000000000000012";
const BO: &str = "1400000000000000013";

fn fake() -> Fake {
    Fake::new("home-typing").start()
}

fn typing(fake: &mut Fake, room: &str, person: &str, name: &str) {
    fake.event("typing", Some(room), Some(person), false, json!({ "name": name }));
}

fn home(fake: &Fake) -> Option<Value> {
    fake.place("home", "").cloned()
}

fn tooltip(fake: &Fake) -> String {
    home(fake).map(|mark| mark["tooltip"].as_str().unwrap_or_default().to_owned()).unwrap_or_default()
}

#[test]
fn starts_with_nothing_drawn() {
    let fake = fake();
    assert!(home(&fake).is_none());
    fake.assert_clean();
}

#[test]
fn a_dm_typing_swaps_the_home_icon_and_names_who() {
    let mut fake = fake();
    typing(&mut fake, DM, ADA, "Ada");
    let mark = home(&fake).expect("the home is marked");
    assert_eq!(mark["icon"], "message");
    assert_eq!(mark["tooltip"], "Ada is typing");
    assert!(mark["badges"].as_array().is_none_or(|badges| badges.is_empty()), "{mark}");
    typing(&mut fake, GROUP, BO, "Bo");
    assert_eq!(tooltip(&fake), "Ada and Bo are typing");
    fake.assert_clean();
}

#[test]
fn servers_and_the_account_itself_do_not_count() {
    let mut fake = fake();
    typing(&mut fake, SERVER, ADA, "Ada");
    fake.event("typing", Some(DM), Some(ADA), true, json!({ "name": "Me" }));
    assert!(home(&fake).is_none());
    fake.assert_clean();
}

#[test]
fn the_mark_goes_when_the_hold_time_runs_out() {
    let mut fake = Fake::new("home-typing").setting("hold_seconds", json!(3)).start();
    typing(&mut fake, DM, ADA, "Ada");
    fake.tick("sweep");
    fake.tick("sweep");
    assert!(home(&fake).is_some());
    fake.tick("sweep");
    assert!(home(&fake).is_none());
    fake.assert_clean();
}

#[test]
fn typing_again_restarts_the_hold() {
    let mut fake = Fake::new("home-typing").setting("hold_seconds", json!(3)).start();
    typing(&mut fake, DM, ADA, "Ada");
    fake.tick("sweep");
    fake.tick("sweep");
    typing(&mut fake, DM, ADA, "Ada");
    fake.tick("sweep");
    fake.tick("sweep");
    assert!(home(&fake).is_some());
    fake.tick("sweep");
    assert!(home(&fake).is_none());
}

#[test]
fn their_message_ends_it_at_once_and_only_theirs() {
    let mut fake = fake();
    typing(&mut fake, DM, ADA, "Ada");
    typing(&mut fake, DM, BO, "Bo");
    fake.event("message_create", Some(DM), Some(ADA), false, json!({ "body": "hi" }));
    assert_eq!(tooltip(&fake), "Bo is typing");
    fake.event("message_create", Some(DM), Some(BO), false, json!({ "body": "hi" }));
    assert!(home(&fake).is_none());
    fake.assert_clean();
}

#[test]
fn settings_choose_the_icon_badge_and_tooltip() {
    let mut fake = Fake::new("home-typing")
        .setting("icon", json!("pencil"))
        .setting("badge", json!(true))
        .setting("tooltip", json!(false))
        .start();
    typing(&mut fake, DM, ADA, "Ada");
    typing(&mut fake, GROUP, BO, "Bo");
    let mark = home(&fake).unwrap();
    assert_eq!(mark["icon"], "pencil");
    assert_eq!(mark["badges"][0]["text"], "2");
    assert!(mark["tooltip"].as_str().unwrap_or_default().is_empty(), "{mark}");
    fake.change(json!({ "icon": "logo", "tooltip": true }));
    let mark = home(&fake).unwrap();
    assert!(mark["icon"].as_str().unwrap_or_default().is_empty(), "{mark}");
    assert_eq!(mark["tooltip"], "Ada and Bo are typing");
    fake.assert_clean();
}

#[test]
fn ignored_people_never_mark_the_home() {
    let mut fake = Fake::new("home-typing").setting("ignored_people", json!([ADA])).start();
    typing(&mut fake, DM, ADA, "Ada");
    assert!(home(&fake).is_none());
    typing(&mut fake, DM, BO, "Bo");
    assert_eq!(tooltip(&fake), "Bo is typing");
    fake.assert_clean();
}
