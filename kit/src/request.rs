//! A host call as a value: its method and payload, built by the typed helpers
//! (`kit::server::create_channel(..)`, `kit::voice::go_live(..)`, ...) and then
//! made one of three ways:
//!
//! - [`Request::ask`]: through [`Host::ask`], for a call Yapfast answers later
//!   (Discord's own calls): `None` now, the answer in `Host::absorb` under the
//!   tag. Parse it with the helper's `*_answer` function.
//! - [`Request::call`]: a call answered at once (`ui.*`, `voice.*`).
//! - [`Request::post`]: a call whose effect is the point; nothing comes back.
//!
//! Building one makes no call, so a port's tests (and the kit's) can look at
//! what it would send.

use serde::Serialize;
use serde::de::DeserializeOwned;
use yapfast_pdk::call::{self, HostReturn};
use yapfast_pdk::json::{self, Value};

use crate::Host;

/// One call, not made yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub method: &'static str,
    pub payload: Value,
}

impl Request {
    pub fn new(method: &'static str, payload: impl Serialize) -> Self {
        Request { method, payload: json::to_value(payload).unwrap_or(Value::Null) }
    }

    /// Made through [`Host::ask`]: an answer at once comes back, a later one
    /// arrives in [`Host::absorb`] under `tag`.
    pub fn ask(self, host: &mut Host, tag: &str) -> Option<HostReturn> {
        host.ask(self.method, self.payload, tag)
    }

    /// Made now, its answer handed back (`Error` when the call couldn't be
    /// made at all).
    pub fn call(self) -> HostReturn {
        call::send(self.method, self.payload).unwrap_or_else(|error| HostReturn::Error { message: error.to_string() })
    }

    /// Made now; whether Yapfast said yes (`ok`, any value but `false`).
    pub fn done(self) -> bool {
        matches!(self.call(), HostReturn::Ok(value) if value != Value::Bool(false))
    }

    /// Made without waiting for an answer.
    pub fn post(self) {
        crate::post(self.method, self.payload);
    }
}

/// An `ok` answer read as `T`; anything else (an error, a refusal, a shape
/// it isn't) is `None`.
pub fn answer<T: DeserializeOwned>(answer: &HostReturn) -> Option<T> {
    match answer {
        HostReturn::Ok(value) => json::from_value(value.clone()).ok(),
        _ => None,
    }
}

/// Why an answer isn't `ok`, as Yapfast said it; `None` for an `ok`.
pub fn refusal(answer: &HostReturn) -> Option<String> {
    match answer {
        HostReturn::Ok(_) => None,
        HostReturn::Error { message } => Some(message.clone()),
        HostReturn::Denied { reason } => Some(reason.clone()),
        other => Some(format!("{other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yapfast_pdk::json::json;

    #[test]
    fn answers_read_as_their_type() {
        let ok = HostReturn::Ok(json!({ "code": "abc", "url": "https://discord.gg/abc" }));
        let invite: Option<crate::server::NewInvite> = answer(&ok);
        assert_eq!(invite.unwrap().code, "abc");
        assert_eq!(refusal(&ok), None);
        let denied = HostReturn::Denied { reason: "needs servers.manage".into() };
        assert_eq!(answer::<crate::server::NewInvite>(&denied), None);
        assert_eq!(refusal(&denied).as_deref(), Some("needs servers.manage"));
    }
}
