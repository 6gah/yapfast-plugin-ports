//! The original's rules, Equicord's UnitConverter `converter.ts`, as written there.
//!
//! Its rules are JavaScript regular expressions with look-ahead and look-behind, which `regex-lite` lacks, so
//! each one is built here from a few pieces matched the way JavaScript matches them (leftmost, greedy,
//! backing off when what follows fails). The arithmetic is the original's too, quirks included: its
//! constants, its `toFixed(2)`, the order its rules run in, and each rule working on what the one before wrote.

use std::rc::Rc;

/// One piece of a pattern.
#[derive(Clone)]
enum P {
    /// A character, either case.
    Ch(char),
    /// `\d`
    Digit,
    /// `\w`
    Word,
    /// `\s`
    Space,
    Seq(Vec<P>),
    Alt(Vec<P>),
    /// `x?`, `x*`, `x+`: greedy, from `min` times to `max` (none: no end).
    Rep(Box<P>, usize, Option<usize>),
    /// A capture group, numbered from 1 in the order the patterns say.
    Cap(usize, Box<P>),
    /// `(?!x)`
    NotAhead(Box<P>),
}

fn lit(text: &str) -> P {
    P::Seq(text.chars().map(P::Ch).collect())
}

fn opt(p: P) -> P {
    P::Rep(Box::new(p), 0, Some(1))
}

fn star(p: P) -> P {
    P::Rep(Box::new(p), 0, None)
}

fn plus(p: P) -> P {
    P::Rep(Box::new(p), 1, None)
}

fn cap(n: usize, p: P) -> P {
    P::Cap(n, Box::new(p))
}

fn seq<const N: usize>(parts: [P; N]) -> P {
    P::Seq(parts.into())
}

fn alt<const N: usize>(parts: [P; N]) -> P {
    P::Alt(parts.into())
}

/// `\d+(?:\.\d+)?`
fn number() -> P {
    seq([plus(P::Digit), opt(seq([P::Ch('.'), plus(P::Digit)]))])
}

/// `-?\d+(?:\.\d+)?`
fn signed() -> P {
    seq([opt(P::Ch('-')), number()])
}

type Caps = Vec<Option<(usize, usize)>>;

struct Matcher<'a> {
    text: &'a [char],
}

impl Matcher<'_> {
    /// Matches `p` at `at`, then asks `then` with where it ended; false backs off to the next way of matching `p`.
    fn go(&self, p: &P, at: usize, caps: &mut Caps, then: &mut dyn FnMut(usize, &mut Caps) -> bool) -> bool {
        match p {
            P::Ch(c) => at < self.text.len() && self.text[at].to_lowercase().eq(c.to_lowercase()) && then(at + 1, caps),
            P::Digit => at < self.text.len() && self.text[at].is_ascii_digit() && then(at + 1, caps),
            P::Word => at < self.text.len() && (self.text[at].is_ascii_alphanumeric() || self.text[at] == '_') && then(at + 1, caps),
            P::Space => at < self.text.len() && self.text[at].is_whitespace() && then(at + 1, caps),
            P::Seq(parts) => self.seq(parts, at, caps, then),
            P::Alt(parts) => parts.iter().any(|part| self.go(part, at, caps, then)),
            P::Rep(inner, min, max) => self.rep(inner, *min, *max, 0, at, caps, then),
            P::Cap(n, inner) => {
                let n = *n;
                let saved = caps[n];
                let found = self.go(inner, at, caps, &mut |end, caps| {
                    let before = caps[n];
                    caps[n] = Some((at, end));
                    if then(end, caps) {
                        return true;
                    }
                    caps[n] = before;
                    false
                });
                if !found {
                    caps[n] = saved;
                }
                found
            }
            P::NotAhead(inner) => {
                let mut scratch = caps.clone();
                !self.go(inner, at, &mut scratch, &mut |_, _| true) && then(at, caps)
            }
        }
    }

    fn seq(&self, parts: &[P], at: usize, caps: &mut Caps, then: &mut dyn FnMut(usize, &mut Caps) -> bool) -> bool {
        match parts.split_first() {
            None => then(at, caps),
            Some((first, rest)) => self.go(first, at, caps, &mut |end, caps| self.seq(rest, end, caps, then)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn rep(&self, inner: &P, min: usize, max: Option<usize>, done: usize, at: usize, caps: &mut Caps, then: &mut dyn FnMut(usize, &mut Caps) -> bool) -> bool {
        // Greedy: one more first, and only then what has been matched so far.
        if max.is_none_or(|max| done < max) {
            let more = self.go(inner, at, caps, &mut |end, caps| end != at && self.rep(inner, min, max, done + 1, end, caps, then));
            if more {
                return true;
            }
        }
        done >= min && then(at, caps)
    }
}

/// One rule: a pattern, an optional look-behind (`(?<!x)`: the text before the match must not end with it), and
/// what to write for a match, from the original's `groups` (index 0 is the whole match).
struct Rule {
    pattern: P,
    not_behind: Option<P>,
    caps: usize,
    convert: fn(&[String], usize) -> String,
}

impl Rule {
    fn new(pattern: P, caps: usize, convert: fn(&[String], usize) -> String) -> Rule {
        Rule { pattern, not_behind: None, caps, convert }
    }

    fn behind(mut self, pattern: P) -> Rule {
        self.not_behind = Some(pattern);
        self
    }

    /// Whether `not_behind` matches some stretch of text ending exactly at `end`.
    fn blocked(&self, text: &[char], end: usize) -> bool {
        let Some(pattern) = &self.not_behind else { return false };
        let matcher = Matcher { text };
        (0..=end).any(|start| {
            let mut caps = vec![None; self.caps + 1];
            matcher.go(pattern, start, &mut caps, &mut |at, _| at == end)
        })
    }

    /// `text.replaceAll(regex, convert)`.
    fn replace_all(&self, text: &str, digits: usize) -> String {
        let chars: Vec<char> = text.chars().collect();
        let matcher = Matcher { text: &chars };
        let mut out = String::new();
        let mut at = 0;
        let mut copied = 0;
        while at <= chars.len() {
            let mut caps: Caps = vec![None; self.caps + 1];
            let mut end = None;
            if !self.blocked(&chars, at) {
                matcher.go(&self.pattern, at, &mut caps, &mut |stop, _| {
                    end = Some(stop);
                    true
                });
            }
            let Some(end) = end else {
                at += 1;
                continue;
            };
            let groups: Vec<String> = std::iter::once(Some((at, end)))
                .chain(caps.iter().skip(1).copied())
                .map(|range| range.map(|(from, to)| chars[from..to].iter().collect()).unwrap_or_default())
                .collect();
            out.extend(&chars[copied..at]);
            out.push_str(&(self.convert)(&groups, digits));
            copied = end;
            at = if end == at { end + 1 } else { end };
        }
        out.extend(&chars[copied.min(chars.len())..]);
        out
    }
}

/// JavaScript's `parseFloat`: the number a text starts with, else NaN.
fn float(text: &str) -> f64 {
    let t = text.trim_start();
    let mut end = 0;
    let bytes = t.as_bytes();
    if end < bytes.len() && (bytes[end] == b'-' || bytes[end] == b'+') {
        end += 1;
    }
    let digits = end;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end < bytes.len() && bytes[end] == b'.' {
        let dot = end;
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if end == dot + 1 && dot == digits {
            return f64::NAN;
        }
    }
    if end == digits {
        return f64::NAN;
    }
    t[..end].parse().unwrap_or(f64::NAN)
}

/// JavaScript's `parseInt` (base 10).
fn int(text: &str) -> f64 {
    let t = text.trim_start();
    let mut end = 0;
    let bytes = t.as_bytes();
    if end < bytes.len() && (bytes[end] == b'-' || bytes[end] == b'+') {
        end += 1;
    }
    let digits = end;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == digits {
        return f64::NAN;
    }
    t[..end].parse().unwrap_or(f64::NAN)
}

/// JavaScript's `Number.prototype.toFixed`: the exact value rounded to `digits` places, a tie going up.
pub fn to_fixed(x: f64, digits: usize) -> String {
    if x.is_nan() {
        return "NaN".to_owned();
    }
    if x.is_infinite() {
        return if x < 0.0 { "-Infinity" } else { "Infinity" }.to_owned();
    }
    let negative = x < 0.0;
    let exact = format!("{:.*}", digits + 40, x.abs());
    let (whole, fraction) = exact.split_once('.').unwrap_or((&exact, ""));
    let kept: Vec<u8> = whole.bytes().chain(fraction.bytes().take(digits)).map(|b| b - b'0').collect();
    let round_up = fraction.as_bytes().get(digits).is_some_and(|b| *b >= b'5');
    let mut kept = kept;
    if round_up {
        let mut i = kept.len();
        loop {
            if i == 0 {
                kept.insert(0, 1);
                break;
            }
            i -= 1;
            if kept[i] == 9 {
                kept[i] = 0;
            } else {
                kept[i] += 1;
                break;
            }
        }
    }
    let whole_len = kept.len() - digits;
    let mut text: String = kept[..whole_len].iter().map(|d| (d + b'0') as char).collect();
    if digits > 0 {
        text.push('.');
        text.extend(kept[whole_len..].iter().map(|d| (d + b'0') as char));
    }
    let zero = text.bytes().all(|b| b == b'0' || b == b'.');
    if negative && !zero { format!("-{text}") } else { text }
}

fn fixed(x: f64, digits: usize, unit: &str) -> String {
    format!("{}{unit}", to_fixed(x, digits))
}

// ---- imperial to metric ----

fn fahrenheit() -> Rule {
    Rule::new(seq([cap(1, signed()), opt(P::Ch('°')), cap(2, P::Ch('f')), P::NotAhead(Box::new(P::Word))]), 2, |g, d| {
        fixed((float(&g[1]) - 32.0) * (5.0 / 9.0), d, "°C")
    })
}

fn feet_inches_mark() -> Rule {
    Rule::new(
        seq([cap(1, plus(P::Digit)), cap(2, P::Ch('\'')), opt(P::Ch(' ')), cap(3, number()), cap(4, opt(alt([P::Ch('"'), lit("''")])))]),
        4,
        |g, d| fixed(float(&g[1]) / 3.281 + float(&g[3]) / 39.37, d, "m"),
    )
}

fn feet_word() -> Rule {
    let ft = seq([P::Ch('f'), opt(cap(3, lit("ee"))), P::Ch('t')]);
    Rule::new(seq([cap(1, number()), star(P::Ch(' ')), cap(2, ft), P::NotAhead(Box::new(seq([star(P::Ch(' ')), P::Digit])))]), 3, |g, d| {
        fixed(float(&g[1]) / 3.281, d, "m")
    })
}

/// `in(?:ches?)?`: after `in`, optionally `che` and then an optional `s`.
fn inches() -> P {
    seq([lit("in"), opt(seq([lit("che"), opt(P::Ch('s'))]))])
}

fn inches_word() -> Rule {
    let feet = seq([plus(P::Digit), star(P::Ch(' ')), seq([P::Ch('f'), opt(alt([lit("ee"), lit("oo")])), P::Ch('t')]), star(P::Ch(' '))]);
    Rule::new(seq([cap(1, number()), star(P::Ch(' ')), cap(2, inches())]), 2, |g, d| fixed(float(&g[1]) / 2.54, d, "cm")).behind(feet)
}

fn feet_inches_word() -> Rule {
    let foot = seq([P::Ch('f'), opt(alt([lit("ee"), lit("oo")])), P::Ch('t')]);
    Rule::new(
        seq([cap(1, plus(P::Digit)), star(P::Ch(' ')), cap(2, foot), star(P::Ch(' ')), cap(3, number()), star(P::Ch(' ')), cap(4, inches())]),
        4,
        |g, d| fixed(float(&g[1]) / 3.281 + float(&g[3]) / 39.37, d, "m"),
    )
}

fn pound() -> P {
    alt([seq([lit("lb"), opt(P::Ch('s'))]), seq([lit("pound"), opt(P::Ch('s'))])])
}

fn pound_word() -> Rule {
    Rule::new(
        seq([cap(1, number()), star(P::Ch(' ')), cap(2, pound()), P::NotAhead(Box::new(seq([opt(P::Ch(' ')), P::Digit])))]),
        2,
        |g, d| fixed(float(&g[1]) / 2.205, d, "kg"),
    )
}

fn pound_ounce_word() -> Rule {
    let ounce = alt([seq([lit("oz"), opt(P::Ch('s'))]), seq([lit("ounce"), opt(P::Ch('s'))])]);
    Rule::new(
        seq([cap(1, number()), star(P::Ch(' ')), cap(2, pound()), star(P::Ch(' ')), cap(3, number()), star(P::Ch(' ')), cap(4, ounce)]),
        4,
        // The original adds `parseFloat(groups[2])`, which is the pound's own word ("lb"): NaN, so it writes NaNkg.
        |g, d| fixed(int(&g[1]) / 2.205 + float(&g[2]) / 35.274, d, "kg"),
    )
}

fn ounce_word() -> Rule {
    Rule::new(
        seq([cap(1, number()), opt(P::Ch(' ')), cap(2, alt([seq([lit("ounce"), opt(P::Ch('s'))]), lit("oz")]))]),
        2,
        |g, d| fixed(float(&g[1]) * 28.35, d, "g"),
    )
}

fn miles_per_hour() -> Rule {
    Rule::new(seq([cap(1, number()), opt(P::Ch(' ')), cap(2, seq([P::Ch('m'), alt([P::Ch('p'), P::Ch('/')]), P::Ch('h')]))]), 2, |g, d| {
        fixed(float(&g[1]) * 1.609, d, "km/h")
    })
}

// ---- metric to imperial ----

fn celsius() -> Rule {
    Rule::new(
        seq([cap(1, signed()), opt(P::Space), opt(P::Ch('°')), P::Ch('c'), P::NotAhead(Box::new(P::Word))]),
        1,
        |g, d| fixed((float(&g[1]) * (9.0 / 5.0)) + 32.0, d, "°F"),
    )
}

fn centimeters() -> Rule {
    Rule::new(
        seq([cap(1, number()), opt(P::Ch(' ')), cap(2, alt([lit("cm"), seq([lit("centimeter"), opt(P::Ch('s'))])])), P::NotAhead(Box::new(P::Word))]),
        2,
        |g, d| fixed(float(&g[1]) / 2.54, d, "in"),
    )
}

fn meters() -> Rule {
    Rule::new(
        seq([cap(1, number()), opt(P::Ch(' ')), cap(2, alt([lit("m"), seq([lit("meter"), opt(P::Ch('s'))])])), P::NotAhead(Box::new(P::Word))]),
        2,
        |g, d| {
            let m: f64 = to_fixed(float(&g[1]) * 3.821, 2).parse().unwrap_or(f64::NAN);
            if m.fract() == 0.0 {
                return format!("{}ft", js_number(m));
            }
            format!("{}ft{}in", to_fixed(m, 0), to_fixed((m % 1.0) * 12.0, d))
        },
    )
}

fn kilometers() -> Rule {
    Rule::new(
        seq([
            cap(1, number()),
            opt(P::Ch(' ')),
            cap(2, alt([lit("km"), seq([lit("kilometer"), opt(P::Ch('s'))]), seq([lit("km"), opt(P::Ch('s'))])])),
            P::NotAhead(Box::new(P::Word)),
        ]),
        2,
        |g, d| fixed(float(&g[1]) / 1.609, d, "mi"),
    )
}

fn grams() -> Rule {
    Rule::new(seq([cap(1, number()), opt(P::Ch(' ')), cap(2, alt([seq([lit("gram"), opt(P::Ch('s'))]), P::Ch('g')]))]), 2, |g, d| {
        fixed(float(&g[1]) / 28.35, d, "oz(s)")
    })
}

fn kilograms() -> Rule {
    let kilo = seq([lit("kilo"), opt(lit("gram")), opt(P::Ch('s'))]);
    Rule::new(seq([cap(1, number()), opt(P::Ch(' ')), cap(2, alt([lit("kg"), kilo]))]), 2, |g, d| fixed(float(&g[1]) * 2.205, d, "lb(s)"))
}

fn kilometers_per_hour() -> Rule {
    let long = seq([lit("kilometer"), opt(P::Ch('s')), opt(P::Ch('/')), P::Ch('h')]);
    Rule::new(seq([cap(1, number()), opt(P::Ch(' ')), cap(2, alt([lit("km/h"), lit("kmph"), lit("kph"), long]))]), 2, |g, d| {
        fixed(float(&g[1]) / 1.609, d, "mph")
    })
}

/// A whole number as JavaScript writes it.
fn js_number(x: f64) -> String {
    if x.is_nan() {
        "NaN".to_owned()
    } else if x.abs() < 1e21 {
        format!("{x:.0}")
    } else {
        format!("{x}")
    }
}

/// What a rule is about, so a person can turn a kind off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Length,
    Weight,
    Temperature,
    Speed,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Length, Kind::Weight, Kind::Temperature, Kind::Speed];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Length => "length",
            Kind::Weight => "weight",
            Kind::Temperature => "temperature",
            Kind::Speed => "speed",
        }
    }
}

/// The original's rules in the order it runs them: imperial into metric, and metric into imperial.
fn rules(to_imperial: bool) -> Vec<(Kind, Rule)> {
    if to_imperial {
        vec![
            (Kind::Temperature, celsius()),
            (Kind::Length, centimeters()),
            (Kind::Length, meters()),
            (Kind::Length, kilometers()),
            (Kind::Weight, grams()),
            (Kind::Weight, kilograms()),
            (Kind::Speed, kilometers_per_hour()),
        ]
    } else {
        vec![
            (Kind::Temperature, fahrenheit()),
            (Kind::Length, feet_inches_mark()),
            (Kind::Length, feet_word()),
            (Kind::Length, inches_word()),
            (Kind::Length, feet_inches_word()),
            (Kind::Weight, pound_word()),
            (Kind::Weight, pound_ounce_word()),
            (Kind::Weight, ounce_word()),
            (Kind::Speed, miles_per_hour()),
        ]
    }
}

thread_local! {
    static IMPERIAL: Rc<Vec<(Kind, Rule)>> = Rc::new(rules(true));
    static METRIC: Rc<Vec<(Kind, Rule)>> = Rc::new(rules(false));
}

/// The original's `convert(message)`: every rule of the direction `to` names (`imperial`: metric units become
/// imperial; `metric`: the other way) run over the whole text, one after another,
/// with `digits` places where the original writes 2.
pub fn convert(text: &str, to: &str, kinds: &[Kind], digits: usize) -> String {
    let run = |set: Rc<Vec<(Kind, Rule)>>, text: String| set.iter().filter(|(kind, _)| kinds.contains(kind)).fold(text, |text, (_, rule)| rule.replace_all(&text, digits));
    let imperial = || IMPERIAL.with(Rc::clone);
    let metric = || METRIC.with(Rc::clone);
    match to {
        "metric" => run(metric(), text.to_owned()),
        _ => run(imperial(), text.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(text: &str, to: &str) -> String {
        convert(text, to, &Kind::ALL, 2)
    }

    #[test]
    fn to_fixed_is_javascripts() {
        assert_eq!(to_fixed(2.5, 0), "3");
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(6.2137, 2), "6.21");
        assert_eq!(to_fixed(-1.005, 2), "-1.00");
        assert_eq!(to_fixed(99.999, 2), "100.00");
        assert_eq!(to_fixed(0.0, 2), "0.00");
    }

    #[test]
    fn metric_into_imperial_as_the_original_writes_it() {
        assert_eq!(all("ran 10 km today", "imperial"), "ran 6.22mi today");
        assert_eq!(all("it was 30°C", "imperial"), "it was 86.00°F");
        assert_eq!(all("5 kg and 200 g", "imperial"), "11.03lb(s) and 7.05oz(s)");
        assert_eq!(all("12 cm", "imperial"), "4.72in");
        // 2 m is 2 * 3.821 = 7.642 (the original's constant), not an integer: 8ft then the rest of the foot in inches.
        assert_eq!(all("2 m", "imperial"), "8ft7.68in");
        assert_eq!(all("3 apples and 12 friends", "imperial"), "3 apples and 12 friends");
    }

    #[test]
    fn imperial_into_metric_as_the_original_writes_it() {
        assert_eq!(all("100°F", "metric"), "37.78°C");
        assert_eq!(all("6 ft", "metric"), "1.83m");
        assert_eq!(all("6' 2\"", "metric"), "1.88m");
        assert_eq!(all("5 ft 3 in", "metric"), "1.60m");
        assert_eq!(all("10 in", "metric"), "3.94cm");
        assert_eq!(all("12 lb", "metric"), "5.44kg");
        assert_eq!(all("8 oz", "metric"), "226.80g");
        assert_eq!(all("60 mph", "metric"), "96.54km/h");
    }

    #[test]
    fn its_quirks_are_kept() {
        // km/h meets the kilometres rule first.
        assert_eq!(all("100 km/h", "imperial"), "62.15mi/h");
        // "inch" is not matched whole: the pattern's tail is "che" then an optional s.
        assert_eq!(all("5 inch", "metric"), "1.97cmch");
        // The pounds-and-ounces rule adds the pound's word as a number.
        assert_eq!(all("5 lb 3 oz", "metric"), "NaNkg");
        // A pound followed by a number backs off to "lb".
        assert_eq!(all("5 lbs 3", "metric"), "2.27kgs 3");
    }

    #[test]
    fn kinds_and_digits() {
        assert_eq!(convert("10 km and 30°C", "imperial", &[Kind::Length], 1), "6.2mi and 30°C");
    }
}
