//! Message Latency: a badge on the author line of a message that reached the
//! person late, coloured as the original's signal icon: gold over the
//! threshold, red (the danger tone) at twice it, grey at two minutes or more.
//!
//! Re-implemented from the behaviour of Vencord's MessageLatency; no code of it
//! is used. A message's id says when Discord made it; the plugin notes when it
//! was told about it, and says so when the gap is over the threshold. Only
//! messages that arrive while Yapfast runs have a gap: history has none.

use std::collections::HashMap;

use kit::{Annotation, AuthorBadge, DecorateRequest, Decoration, Host};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
const REMEMBERED: usize = 600;
const DISCORD_EPOCH: u64 = 1_420_070_400_000;

#[derive(Default)]
struct Latency {
    host: Host,
    gaps: HashMap<String, u64>,
    order: Vec<String>,
}

/// When Discord made the message with this id, in Unix milliseconds.
pub fn made_at(id: &str) -> Option<u64> {
    let id = id.rsplit([':', '/']).next().unwrap_or(id);
    id.parse::<u64>().ok().map(|snowflake| (snowflake >> 22) + DISCORD_EPOCH)
}

/// The gap in words.
pub fn words(gap_ms: u64, millis: bool) -> String {
    if gap_ms < 1000 || millis && gap_ms < 60_000 {
        return if millis { format!("{gap_ms} ms") } else { "under a second".to_owned() };
    }
    let seconds = gap_ms / 1000;
    if seconds < 60 {
        return format!("{seconds} s");
    }
    if seconds < 3600 {
        return format!("{} min {} s", seconds / 60, seconds % 60);
    }
    format!("{} h {} min", seconds / 3600, seconds % 3600 / 60)
}

/// How loud a gap is, as the original's icon: `warning` for its gold,
/// `danger` at twice the threshold, and muted from two minutes on (most
/// likely a clock that's off, not the network).
pub fn tone(gap_ms: u64, threshold_s: f64) -> &'static str {
    let gap_s = gap_ms as f64 / 1000.0;
    if gap_s >= 120.0 {
        "muted"
    } else if gap_s >= 2.0 * threshold_s.max(0.0) && threshold_s > 0.0 {
        "danger"
    } else {
        "warning"
    }
}

fn bare(id: &str) -> &str {
    id.rsplit([':', '/']).next().unwrap_or(id)
}

impl Plugin for Latency {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Read now, in activate's 2 s, not one by one inside a 16 ms decoration or a 25 ms hook.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        // A changed setting (badge or line, milliseconds) redraws what is already on screen.
        if self.host.absorb(ctx).touched() {
            kit::redecorate();
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        let Event::MessageCreate(_) = &event else { return Ok(()) };
        let Some(message) = event.message() else { return Ok(()) };
        if message.author.own && !self.host.boolean("own") {
            return Ok(());
        }
        let (Some(made), now) = (made_at(&message.id), kit::now_ms()) else { return Ok(()) };
        if now == 0 || now < made {
            return Ok(());
        }
        let gap = now - made;
        if (gap as f64) / 1000.0 < self.host.number("threshold") {
            return Ok(());
        }
        let id = bare(&message.id).to_owned();
        if self.gaps.insert(id.clone(), gap).is_none() {
            self.order.push(id);
            if self.order.len() > REMEMBERED {
                let old = self.order.remove(0);
                self.gaps.remove(&old);
            }
        }
        kit::redecorate();
        Ok(())
    }
}

impl kit::Decorate for Latency {
    fn decorate(&mut self, request: DecorateRequest) -> Option<yapfast_pdk::json::Value> {
        let gap = *self.gaps.get(bare(&request.message))?;
        let said = words(gap, self.host.boolean("millis"));
        let tone = tone(gap, self.host.number("threshold"));
        let show = self.host.string("show");
        let mut decoration = Decoration::default();
        if show != "line" {
            let badge = AuthorBadge::new(&said, tone).icon("clock").tip(&format!("This message was sent with a delay of {said}."));
            decoration.author.push(badge);
        }
        if show == "line" || show == "both" {
            let line = Annotation::new(format!("Reached you {said} after it was sent"), tone);
            decoration.annotation = Some(line.into_value());
        }
        decoration.into_answer()
    }
}

yapfast_plugin!(Latency);
kit::export!(decorate: Latency);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snowflake_time_and_words() {
        assert_eq!(made_at("d:175928847299117063"), Some((175928847299117063u64 >> 22) + DISCORD_EPOCH));
        assert_eq!(made_at("nope"), None);
        assert_eq!(words(500, false), "under a second");
        assert_eq!(words(2500, false), "2 s");
        assert_eq!(words(2500, true), "2500 ms");
        assert_eq!(words(75_000, false), "1 min 15 s");
        assert_eq!(words(3_900_000, false), "1 h 5 min");
    }

    #[test]
    fn tones_follow_the_original_icon() {
        assert_eq!(tone(3_000, 2.0), "warning");
        assert_eq!(tone(4_000, 2.0), "danger");
        assert_eq!(tone(75_000, 2.0), "danger");
        assert_eq!(tone(130_000, 2.0), "muted");
        assert_eq!(tone(75_000, 60.0), "warning");
    }
}
