//! ignore-calls in the helper. the real action (menus, call_incoming, the Ignore toast) runs in plugins/ignore-calls/yplug.yml
use ports_harness::Fake;
#[allow(unused_imports)]
use serde_json::json;

#[test]
fn starts_clean() {
    let fake = Fake::new("ignore-calls").start();
    fake.assert_clean();
}

#[test]
#[ignore = "TODO(port-kit): menu ignore-calls-temp"]
fn menu_user_ignore_calls_temp() {
    let mut fake = Fake::new("ignore-calls").start();
    fake.menu("ignore-calls-temp", "7");
    // TODO: assert what it does
    fake.assert_clean();
}

#[test]
#[ignore = "TODO(port-kit): menu ignore-calls-perm"]
fn menu_user_ignore_calls_perm() {
    let mut fake = Fake::new("ignore-calls").start();
    fake.menu("ignore-calls-perm", "7");
    // TODO: assert what it does
    fake.assert_clean();
}

#[test]
#[ignore = "TODO(port-kit): menu ignore-calls-temp"]
fn menu_group_dm_ignore_calls_temp() {
    let mut fake = Fake::new("ignore-calls").start();
    fake.menu("ignore-calls-temp", "discord:1:2");
    // TODO: assert what it does
    fake.assert_clean();
}

#[test]
#[ignore = "TODO(port-kit): menu ignore-calls-perm"]
fn menu_group_dm_ignore_calls_perm() {
    let mut fake = Fake::new("ignore-calls").start();
    fake.menu("ignore-calls-perm", "discord:1:2");
    // TODO: assert what it does
    fake.assert_clean();
}
