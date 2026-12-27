//! A second reading of every format, written from the hub's contract and from RFC 3339 section
//! 5.6's ABNF and Appendix A's duration forms, and which knows no line of the library: a form is a
//! regular expression, judged by Brzozowski derivatives, where the library has a scan. A text is
//! refused where its prefix stops being the beginning of any text of the form, and the reason is
//! what the form expected there. The library is held to it over every short text of an alphabet,
//! over random texts, and over texts with several faults at once.

mod random;

use ltr8_datetime::{
    Date, DateFormat, DateTimeParserError, DateTimeReason, Duration, DurationFormat,
    OffsetDateTime, OffsetDateTimeFormat, OffsetTime, OffsetTimeFormat, Period, PeriodFormat,
    SpanParserError, SpanReason,
};
use random::Random;

// ---- Regular expressions over octets, by derivatives ----

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Class {
    Digit,
    One(u8),
    Two(u8, u8),
    Sign,
}

impl Class {
    fn holds(self, octet: u8) -> bool {
        match self {
            Class::Digit => octet.is_ascii_digit(),
            Class::One(one) => octet == one,
            Class::Two(a, b) => octet == a || octet == b,
            Class::Sign => octet == b'+' || octet == b'-',
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Re {
    Void,
    Empty,
    Class(Class),
    Seq(Box<Re>, Box<Re>),
    Alt(Box<Re>, Box<Re>),
    Star(Box<Re>),
}

fn seq(a: Re, b: Re) -> Re {
    match (a, b) {
        (Re::Void, _) | (_, Re::Void) => Re::Void,
        (Re::Empty, b) => b,
        (a, Re::Empty) => a,
        (a, b) => Re::Seq(Box::new(a), Box::new(b)),
    }
}

fn alt(a: Re, b: Re) -> Re {
    match (a, b) {
        (Re::Void, b) => b,
        (a, Re::Void) => a,
        (a, b) if a == b => a,
        (a, b) => Re::Alt(Box::new(a), Box::new(b)),
    }
}

impl Re {
    fn nullable(&self) -> bool {
        match self {
            Re::Void | Re::Class(_) => false,
            Re::Empty | Re::Star(_) => true,
            Re::Seq(a, b) => a.nullable() && b.nullable(),
            Re::Alt(a, b) => a.nullable() || b.nullable(),
        }
    }

    fn derive(&self, octet: u8) -> Re {
        match self {
            Re::Void | Re::Empty => Re::Void,
            Re::Class(class) => {
                if class.holds(octet) {
                    Re::Empty
                } else {
                    Re::Void
                }
            }
            Re::Seq(a, b) => {
                let first = seq(a.derive(octet), (**b).clone());
                if a.nullable() {
                    alt(first, b.derive(octet))
                } else {
                    first
                }
            }
            Re::Alt(a, b) => alt(a.derive(octet), b.derive(octet)),
            Re::Star(a) => seq(a.derive(octet), self.clone()),
        }
    }

    /// The octets that can come next.
    ///
    /// A state is derived once: the answer is kept by the state, so that a text that reaches the
    /// same state again does not derive the 256 octets again.
    fn expected(&self) -> Vec<u8> {
        use std::cell::RefCell;
        use std::collections::HashMap;
        thread_local! {
            static KEPT: RefCell<HashMap<Re, Vec<u8>>> = RefCell::new(HashMap::new());
        }
        if let Some(kept) = KEPT.with(|kept| kept.borrow().get(self).cloned()) {
            return kept;
        }
        let octets: Vec<u8> = (0..=255u8)
            .filter(|&octet| self.derive(octet) != Re::Void)
            .collect();
        KEPT.with(|kept| kept.borrow_mut().insert(self.clone(), octets.clone()));
        octets
    }
}

fn digit() -> Re {
    Re::Class(Class::Digit)
}
fn digits(count: usize) -> Re {
    (0..count).fold(Re::Empty, |all, _| seq(all, digit()))
}
fn plus(re: Re) -> Re {
    seq(re.clone(), Re::Star(Box::new(re)))
}
fn lit(octet: u8) -> Re {
    Re::Class(Class::One(octet))
}
fn either(a: u8, b: u8) -> Re {
    Re::Class(Class::Two(a, b))
}
fn opt(re: Re) -> Re {
    alt(Re::Empty, re)
}
fn chain(parts: Vec<Re>) -> Re {
    parts.into_iter().fold(Re::Empty, seq)
}

fn date_form() -> Re {
    chain(vec![digits(4), lit(b'-'), digits(2), lit(b'-'), digits(2)])
}

fn time_form() -> Re {
    let fraction = seq(lit(b'.'), plus(digit()));
    let numeric = chain(vec![
        Re::Class(Class::Sign),
        digits(2),
        lit(b':'),
        digits(2),
    ]);
    chain(vec![
        digits(2),
        lit(b':'),
        digits(2),
        lit(b':'),
        digits(2),
        opt(fraction),
        alt(either(b'Z', b'z'), numeric),
    ])
}

fn date_time_form() -> Re {
    chain(vec![date_form(), either(b'T', b't'), time_form()])
}

/// `-`? `P`, then a week alone, or a day and a time part, or a time part. RFC 3339 Appendix A's
/// `dur-week` and XML Schema's `dayTimeDuration`, joined by the sign, the fraction and the omitted
/// middle component that the library's duration admits (the hub's `choice-duration-forms`).
fn duration_form() -> Re {
    let second = chain(vec![
        plus(digit()),
        opt(seq(lit(b'.'), plus(digit()))),
        lit(b'S'),
    ]);
    let with = |unit: u8| seq(plus(digit()), lit(unit));
    // Hours, then minutes, then seconds, each after digits, and at least one.
    let time = seq(
        lit(b'T'),
        alt(
            chain(vec![with(b'H'), opt(with(b'M')), opt(second.clone())]),
            alt(seq(with(b'M'), opt(second.clone())), second),
        ),
    );
    chain(vec![
        opt(lit(b'-')),
        lit(b'P'),
        alt(with(b'W'), alt(seq(with(b'D'), opt(time.clone())), time)),
    ])
}

fn period_form() -> Re {
    let with = |unit: u8| seq(plus(digit()), lit(unit));
    chain(vec![
        opt(lit(b'-')),
        lit(b'P'),
        alt(seq(with(b'Y'), opt(with(b'M'))), with(b'M')),
    ])
}

// ---- The first place a text stops being the beginning of the form ----

enum Verdict {
    Matches,
    /// The index of the first octet that no text of the form has there, and what was expected.
    Stops(usize, Re),
}

fn judge_form(form: &Re, text: &[u8]) -> Verdict {
    let mut now = form.clone();
    for (index, &octet) in text.iter().enumerate() {
        let next = now.derive(octet);
        if next == Re::Void {
            return Verdict::Stops(index, now);
        }
        now = next;
    }
    if now.nullable() {
        Verdict::Matches
    } else {
        Verdict::Stops(text.len(), now)
    }
}

// ---- What a text reads to, by the contract ----

/// What the second reading answers: the fields as the suite states them, written in one line, the
/// text written, or a reason and an index.
#[derive(Debug, PartialEq)]
enum Reading {
    Accepted(String, String),
    Refused(&'static str, usize),
}

fn ascii_number(text: &[u8]) -> u64 {
    std::str::from_utf8(text)
        .expect("ASCII digits")
        .parse()
        .expect("digits")
}

/// Whether a year has 366 days, counted by the days between its first and the next year's.
fn days_before(year: u64) -> u64 {
    // The proleptic Gregorian calendar with the year 0000, whose first day is day 0.
    (0..year).map(|y| if is_leap(y) { 366 } else { 365 }).sum()
}

fn is_leap(year: u64) -> bool {
    year % 400 == 0 || (year % 4 == 0 && year % 100 != 0)
}

fn month_days(year: u64, month: u64) -> u64 {
    [
        31,
        if is_leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ][month as usize - 1]
}

fn date_time_reason(form: &Re, text: &[u8]) -> Option<(&'static str, usize)> {
    match judge_form(form, text) {
        Verdict::Matches => None,
        Verdict::Stops(index, before) => {
            if index == text.len() {
                return Some(("END", index));
            }
            let expected = before.expected();
            let digits: Vec<u8> = (b'0'..=b'9').collect();
            let reason = if expected.is_empty() {
                "TRAILING"
            } else if expected == digits {
                "DIGIT"
            } else if expected.contains(&b'Z') {
                "OFFSET"
            } else {
                "SEPARATOR"
            };
            Some((reason, index))
        }
    }
}

/// The date's fields from its ten octets: the faults of the month and the day.
fn date_fault(text: &[u8]) -> Option<(&'static str, usize)> {
    let month = ascii_number(&text[5..7]);
    if month == 0 || month > 12 {
        return Some(("MONTH", 5));
    }
    let day = ascii_number(&text[8..10]);
    if day == 0 || day > month_days(ascii_number(&text[0..4]), month) {
        return Some(("DAY", 8));
    }
    None
}

/// The time's faults, from its octets and where it starts.
fn time_fault(text: &[u8], at: usize) -> Option<(&'static str, usize)> {
    if ascii_number(&text[at..at + 2]) > 23 {
        return Some(("HOUR", at));
    }
    if ascii_number(&text[at + 3..at + 5]) > 59 {
        return Some(("MINUTE", at + 3));
    }
    match ascii_number(&text[at + 6..at + 8]) {
        60 => return Some(("LEAP_SECOND", at + 6)),
        61.. => return Some(("SECOND", at + 6)),
        _ => {}
    }
    let sign = text.iter().rposition(|&o| o == b'+' || o == b'-')?;
    // A sign that the offset holds is after the seconds; none before it is a sign of the time.
    if sign < at + 8 {
        return None;
    }
    if ascii_number(&text[sign + 1..sign + 3]) > 23 {
        return Some(("OFFSET_HOUR", sign + 1));
    }
    if ascii_number(&text[sign + 4..sign + 6]) > 59 {
        return Some(("OFFSET_MINUTE", sign + 4));
    }
    None
}

/// The digits of the fraction and the position of its tenth, where there is one.
fn fraction_fault(text: &[u8], at: usize) -> Option<(&'static str, usize)> {
    let dot = at + 8;
    if text.get(dot) != Some(&b'.') {
        return None;
    }
    let count = text[dot + 1..]
        .iter()
        .take_while(|o| o.is_ascii_digit())
        .count();
    (count > 9).then_some(("FRACTION_LENGTH", dot + 10))
}

/// The fields of a time that starts at `at`, written as a line.
fn time_line(text: &[u8], at: usize) -> String {
    let dot = at + 8;
    let (fraction, after) = if text.get(dot) == Some(&b'.') {
        let count = text[dot + 1..]
            .iter()
            .take_while(|o| o.is_ascii_digit())
            .count();
        let mut digits = String::from_utf8(text[dot + 1..dot + 1 + count].to_vec()).unwrap();
        digits.truncate(9);
        while digits.len() < 9 {
            digits.push('0');
        }
        (digits.parse::<u64>().unwrap(), dot + 1 + count)
    } else {
        (0, dot)
    };
    let (minutes, unknown) = match text[after] {
        // Under the default reading of `Z`, RFC 9557's, a `Z` is the unknown offset.
        b'Z' | b'z' => (0i64, true),
        sign => {
            let total = (ascii_number(&text[after + 1..after + 3]) * 60
                + ascii_number(&text[after + 4..after + 6])) as i64;
            (
                if sign == b'-' { -total } else { total },
                sign == b'-' && total == 0,
            )
        }
    };
    format!(
        "{} {} {} {fraction} {minutes} {unknown}",
        ascii_number(&text[at..at + 2]),
        ascii_number(&text[at + 3..at + 5]),
        ascii_number(&text[at + 6..at + 8]),
    )
}

fn read_date(text: &[u8]) -> Reading {
    if let Some((reason, index)) = date_time_reason(&date_form(), text) {
        return Reading::Refused(reason, index);
    }
    if let Some((reason, index)) = date_fault(text) {
        return Reading::Refused(reason, index);
    }
    let line = format!(
        "{} {} {}",
        ascii_number(&text[0..4]),
        ascii_number(&text[5..7]),
        ascii_number(&text[8..10])
    );
    Reading::Accepted(line, String::from_utf8(text.to_vec()).unwrap())
}

/// The text a time is written as, from its line, under the default reading of `Z`: the fewest
/// digits of a fraction, `Z` for the unknown offset and `+00:00` for a known zero.
fn write_time(
    hour: u64,
    minute: u64,
    second: u64,
    fraction: u64,
    minutes: i64,
    unknown: bool,
) -> String {
    let mut text = format!("{hour:02}:{minute:02}:{second:02}");
    if fraction > 0 {
        let digits = format!("{fraction:09}");
        text.push('.');
        text.push_str(digits.trim_end_matches('0'));
    }
    if minutes == 0 && unknown {
        text.push('Z');
    } else {
        let sign = if minutes < 0 { '-' } else { '+' };
        text.push_str(&format!(
            "{sign}{:02}:{:02}",
            minutes.abs() / 60,
            minutes.abs() % 60
        ));
    }
    text
}

fn written_time(line: &str) -> String {
    let parts: Vec<&str> = line.split(' ').collect();
    write_time(
        parts[0].parse().unwrap(),
        parts[1].parse().unwrap(),
        parts[2].parse().unwrap(),
        parts[3].parse().unwrap(),
        parts[4].parse().unwrap(),
        parts[5] == "true",
    )
}

fn read_time(text: &[u8]) -> Reading {
    if let Some((reason, index)) = date_time_reason(&time_form(), text) {
        return Reading::Refused(reason, index);
    }
    if let Some((reason, index)) = fraction_fault(text, 0) {
        return Reading::Refused(reason, index);
    }
    if let Some((reason, index)) = time_fault(text, 0) {
        return Reading::Refused(reason, index);
    }
    let line = time_line(text, 0);
    let written = written_time(&line);
    Reading::Accepted(line, written)
}

fn read_date_time(text: &[u8]) -> Reading {
    if let Some((reason, index)) = date_time_reason(&date_time_form(), text) {
        return Reading::Refused(reason, index);
    }
    if let Some((reason, index)) = fraction_fault(text, 11) {
        return Reading::Refused(reason, index);
    }
    if let Some((reason, index)) = date_fault(text) {
        return Reading::Refused(reason, index);
    }
    if let Some((reason, index)) = time_fault(text, 11) {
        return Reading::Refused(reason, index);
    }
    let line = format!(
        "{} {} {} {}",
        ascii_number(&text[0..4]),
        ascii_number(&text[5..7]),
        ascii_number(&text[8..10]),
        time_line(text, 11)
    );
    let written = format!(
        "{}T{}",
        std::str::from_utf8(&text[0..10]).unwrap(),
        written_time(&time_line(text, 11))
    );
    Reading::Accepted(line, written)
}

const WEEK: u128 = 7 * 86_400 * 1_000_000_000;
const DAY: u128 = 86_400 * 1_000_000_000;
const HOUR: u128 = 3_600 * 1_000_000_000;
const MINUTE: u128 = 60 * 1_000_000_000;
const SECOND: u128 = 1_000_000_000;

/// A run of digits as a number held at 10^20, which is past every limit: a longer run is the same
/// as that to a sum that is judged against 2^63.
fn held(digits: &[u8]) -> u128 {
    let trimmed: &[u8] = {
        let first = digits
            .iter()
            .position(|&o| o != b'0')
            .unwrap_or(digits.len());
        &digits[first..]
    };
    if trimmed.len() > 20 {
        return 100_000_000_000_000_000_000;
    }
    std::str::from_utf8(trimmed)
        .unwrap()
        .parse::<u128>()
        .unwrap_or(0)
        .min(100_000_000_000_000_000_000)
}

/// What each octet of a span's text is, to place the faults of a form that stops.
fn span_reason(form: &Re, text: &[u8], period: bool) -> Option<(&'static str, usize)> {
    let (index, before) = match judge_form(form, text) {
        Verdict::Matches => return None,
        Verdict::Stops(index, before) => (index, before),
    };
    let prefix = &text[..index];
    let ended = index == text.len();
    let c = text.get(index).copied();
    let last = prefix.last().copied();
    let unsigned = prefix.strip_prefix(b"-").unwrap_or(prefix);
    // `P`, `-P`, `PT` and `-PT` hold no component, and a text that stops there has none.
    if ended && (unsigned == b"P" || unsigned == b"PT") {
        return Some(("EMPTY", index));
    }
    if ended {
        return Some(("END", index));
    }
    let c = c.unwrap();
    // What the form expected is the form's own, and the reason is read from it where it can be.
    let _ = &before;
    let in_time = unsigned.contains(&b'T');
    // The reason is what the form expected at the place, and what stood there.
    let reason = match last {
        // A `T` where a period's component starts, which the period has none of.
        Some(b'P' | b'Y') if period && c == b'T' => "COMPONENT",
        None | Some(b'-') => "DESIGNATOR",
        Some(b'P') => "DIGIT",
        Some(b'T') => "DIGIT",
        Some(b'.') => "DIGIT",
        Some(o) if o.is_ascii_digit() => {
            let run_start = prefix
                .iter()
                .rposition(|p| !p.is_ascii_digit())
                .map_or(0, |at| at + 1);
            let fraction = run_start > 0 && prefix[run_start - 1] == b'.';
            if fraction {
                "DESIGNATOR"
            } else if period {
                match c {
                    b'W' | b'D' => "COMPONENT",
                    b'Y' | b'M' => "ORDER",
                    _ => "DESIGNATOR",
                }
            } else if in_time {
                match c {
                    b'H' | b'M' | b'S' => "ORDER",
                    _ => "DESIGNATOR",
                }
            } else {
                match c {
                    b'Y' | b'M' => "COMPONENT",
                    _ => "DESIGNATOR",
                }
            }
        }
        Some(b'D') if !period => "DESIGNATOR",
        // After a week, a duration's seconds and a period's months nothing may follow. After the
        // other designators of the time part, and a period's years, a digit is what belongs.
        Some(b'W') => "TRAILING",
        Some(b'S') if !period => "TRAILING",
        Some(b'M') if period => "TRAILING",
        Some(_) => "DIGIT",
    };
    Some((reason, index))
}

/// The pieces of a span that is of the form: its sign, and its components as `(digits, fraction
/// digits, designator, where the digits start)`.
/// A component: its digits, its fraction, its designator and where it starts.
type Component = (Vec<u8>, Vec<u8>, u8, usize);

fn components(text: &[u8]) -> (bool, Vec<Component>) {
    let negative = text[0] == b'-';
    let mut found = Vec::new();
    let mut at = usize::from(negative) + 1;
    while at < text.len() {
        if text[at] == b'T' {
            at += 1;
            continue;
        }
        let start = at;
        while text[at].is_ascii_digit() {
            at += 1;
        }
        let whole = text[start..at].to_vec();
        let mut fraction = Vec::new();
        if text[at] == b'.' {
            at += 1;
            let from = at;
            while text[at].is_ascii_digit() {
                at += 1;
            }
            fraction = text[from..at].to_vec();
        }
        found.push((whole, fraction, text[at], start));
        at += 1;
    }
    (negative, found)
}

/// The nanoseconds that a fraction's first nine digits write.
fn fraction_nanoseconds(fraction: &[u8]) -> u128 {
    let mut digits = fraction.to_vec();
    digits.truncate(9);
    while digits.len() < 9 {
        digits.push(b'0');
    }
    held(&digits)
}

fn read_duration(text: &[u8]) -> Reading {
    if let Some((reason, index)) = span_reason(&duration_form(), text, false) {
        return Reading::Refused(reason, index);
    }
    let (negative, parts) = components(text);
    // A fraction of ten digits or more is refused after the form, and before the magnitude.
    for (_, fraction, _, start) in &parts {
        if fraction.len() > 9 {
            let dot = start + parts.iter().find(|p| p.3 == *start).unwrap().0.len();
            return Reading::Refused("FRACTION_LENGTH", dot + 10);
        }
    }
    let limit: u128 = (1 << 63) - 1;
    let mut sum: u128 = 0;
    let mut past = None;
    for (whole, fraction, designator, start) in &parts {
        let unit = match designator {
            b'W' => WEEK,
            b'D' => DAY,
            b'H' => HOUR,
            b'M' => MINUTE,
            _ => SECOND,
        };
        let value = held(whole) * unit + fraction_nanoseconds(fraction);
        if past.is_none() && sum <= limit && sum + value > limit {
            past = Some(*start);
        }
        sum += value;
    }
    if let Some(start) = past {
        return Reading::Refused("MAGNITUDE", start);
    }
    let signed = if negative {
        -(sum as i128)
    } else {
        sum as i128
    };
    let written = write_duration(signed);
    Reading::Accepted(signed.to_string(), written)
}

/// A duration's text, from its count: hours, minutes and seconds, zero parts left out.
fn write_duration(count: i128) -> String {
    if count == 0 {
        return "PT0S".into();
    }
    let magnitude = count.unsigned_abs();
    let (whole, fraction) = (magnitude / SECOND, magnitude % SECOND);
    let mut text = format!("{}PT", if count < 0 { "-" } else { "" });
    if whole / 3600 > 0 {
        text.push_str(&format!("{}H", whole / 3600));
    }
    if whole / 60 % 60 > 0 {
        text.push_str(&format!("{}M", whole / 60 % 60));
    }
    if whole % 60 > 0 || fraction > 0 {
        text.push_str(&format!("{}", whole % 60));
        if fraction > 0 {
            text.push('.');
            text.push_str(format!("{fraction:09}").trim_end_matches('0'));
        }
        text.push('S');
    }
    text
}

fn read_period(text: &[u8]) -> Reading {
    if let Some((reason, index)) = span_reason(&period_form(), text, true) {
        return Reading::Refused(reason, index);
    }
    let (negative, parts) = components(text);
    // Past 2^31 - 1 months, or 2^31 where negative.
    let limit: u128 = if negative { 1 << 31 } else { (1 << 31) - 1 };
    let mut sum: u128 = 0;
    let mut past = None;
    for (whole, _, designator, start) in &parts {
        let value = held(whole) * if *designator == b'Y' { 12 } else { 1 };
        if past.is_none() && sum <= limit && sum + value > limit {
            past = Some(*start);
        }
        sum += value;
    }
    if let Some(start) = past {
        return Reading::Refused("MONTHS_RANGE", start);
    }
    let months = if negative {
        -(sum as i128)
    } else {
        sum as i128
    };
    let written = if months == 0 {
        "P0M".to_owned()
    } else {
        let (years, rest) = (months.unsigned_abs() / 12, months.unsigned_abs() % 12);
        format!(
            "{}P{}{}",
            if months < 0 { "-" } else { "" },
            if years > 0 {
                format!("{years}Y")
            } else {
                String::new()
            },
            if rest > 0 {
                format!("{rest}M")
            } else {
                String::new()
            }
        )
    };
    Reading::Accepted(months.to_string(), written)
}

// ---- What the library answers, in the same terms ----

fn reason_of(reason: DateTimeReason) -> &'static str {
    match reason {
        DateTimeReason::Digit => "DIGIT",
        DateTimeReason::Separator => "SEPARATOR",
        DateTimeReason::Offset => "OFFSET",
        DateTimeReason::End => "END",
        DateTimeReason::Trailing => "TRAILING",
        DateTimeReason::Month => "MONTH",
        DateTimeReason::Day => "DAY",
        DateTimeReason::Hour => "HOUR",
        DateTimeReason::Minute => "MINUTE",
        DateTimeReason::Second => "SECOND",
        DateTimeReason::LeapSecond => "LEAP_SECOND",
        DateTimeReason::OffsetHour => "OFFSET_HOUR",
        DateTimeReason::OffsetMinute => "OFFSET_MINUTE",
        other => panic!("{other:?}"),
    }
}

fn limit_of(limit: ltr8_datetime::Limit) -> &'static str {
    match limit {
        ltr8_datetime::Limit::FractionLength => "FRACTION_LENGTH",
        ltr8_datetime::Limit::Magnitude => "MAGNITUDE",
        ltr8_datetime::Limit::MonthsRange => "MONTHS_RANGE",
        other => panic!("{other:?}"),
    }
}

fn span_reason_of(reason: SpanReason) -> &'static str {
    match reason {
        SpanReason::Digit => "DIGIT",
        SpanReason::Designator => "DESIGNATOR",
        SpanReason::Component => "COMPONENT",
        SpanReason::Order => "ORDER",
        SpanReason::End => "END",
        SpanReason::Trailing => "TRAILING",
        SpanReason::Empty => "EMPTY",
        other => panic!("{other:?}"),
    }
}

fn time_line_of(time: &OffsetTime) -> String {
    format!(
        "{} {} {} {} {} {}",
        time.hour(),
        time.minute(),
        time.second(),
        time.nanosecond(),
        time.offset_minutes(),
        time.unknown_offset()
    )
}

fn library_date(text: &[u8]) -> Reading {
    match DateFormat::STANDARD.read(text) {
        Ok(date) => Reading::Accepted(
            format!("{} {} {}", date.year(), date.month(), date.day()),
            date.to_string(),
        ),
        Err(DateTimeParserError::Syntax { reason, index, .. }) => {
            Reading::Refused(reason_of(reason), index)
        }
        Err(DateTimeParserError::Limit { limit, index, .. }) => {
            Reading::Refused(limit_of(limit), index)
        }
        Err(other) => panic!("{other:?}"),
    }
}

fn library_time(text: &[u8]) -> Reading {
    match OffsetTimeFormat::STANDARD.read(text) {
        Ok(time) => Reading::Accepted(time_line_of(&time), time.to_string()),
        Err(DateTimeParserError::Syntax { reason, index, .. }) => {
            Reading::Refused(reason_of(reason), index)
        }
        Err(DateTimeParserError::Limit { limit, index, .. }) => {
            Reading::Refused(limit_of(limit), index)
        }
        Err(other) => panic!("{other:?}"),
    }
}

fn library_date_time(text: &[u8]) -> Reading {
    match OffsetDateTimeFormat::STANDARD.read(text) {
        Ok(value) => {
            let date = value.date();
            Reading::Accepted(
                format!(
                    "{} {} {} {}",
                    date.year(),
                    date.month(),
                    date.day(),
                    time_line_of(&value.time())
                ),
                value.to_string(),
            )
        }
        Err(DateTimeParserError::Syntax { reason, index, .. }) => {
            Reading::Refused(reason_of(reason), index)
        }
        Err(DateTimeParserError::Limit { limit, index, .. }) => {
            Reading::Refused(limit_of(limit), index)
        }
        Err(other) => panic!("{other:?}"),
    }
}

fn library_duration(text: &[u8]) -> Reading {
    // The length is the library's choice, and the form is the second reading's: a text past the
    // default is read with the upper bound.
    let format = ltr8_datetime::DurationFormat::builder()
        .max_length(512)
        .build()
        .unwrap();
    match format.read(text) {
        Ok(value) => Reading::Accepted(value.nanoseconds().to_string(), value.to_string()),
        Err(SpanParserError::Syntax { reason, index, .. }) => {
            Reading::Refused(span_reason_of(reason), index)
        }
        Err(SpanParserError::Limit { limit, index, .. }) => {
            Reading::Refused(limit_of(limit), index)
        }
        Err(other) => panic!("{other:?}"),
    }
}

fn library_period(text: &[u8]) -> Reading {
    let format = ltr8_datetime::PeriodFormat::builder()
        .max_length(512)
        .build()
        .unwrap();
    match format.read(text) {
        Ok(value) => Reading::Accepted(value.months().to_string(), value.to_string()),
        Err(SpanParserError::Syntax { reason, index, .. }) => {
            Reading::Refused(span_reason_of(reason), index)
        }
        Err(SpanParserError::Limit { limit, index, .. }) => {
            Reading::Refused(limit_of(limit), index)
        }
        Err(other) => panic!("{other:?}"),
    }
}

type Reader = fn(&[u8]) -> Reading;

/// Every format: its name, the second reading, and the library's.
const FORMATS: [(&str, Reader, Reader); 5] = [
    ("date", read_date, library_date),
    ("time", read_time, library_time),
    ("date-time", read_date_time, library_date_time),
    ("duration", read_duration, library_duration),
    ("period", read_period, library_period),
];

fn agree(name: &str, second: Reader, library: Reader, text: &[u8]) {
    let (second, library) = (second(text), library(text));
    assert_eq!(
        library,
        second,
        "{name} {:?}: the library answers {library:?}, the second reading {second:?}",
        String::from_utf8_lossy(text)
    );
}

// ---- The texts ----

/// Every text of at most `longest` octets over the alphabet.
fn every_text(alphabet: &[u8], longest: usize, mut each: impl FnMut(&[u8])) {
    let mut text: Vec<u8> = Vec::new();
    fn go(alphabet: &[u8], left: usize, text: &mut Vec<u8>, each: &mut impl FnMut(&[u8])) {
        each(text);
        if left == 0 {
            return;
        }
        for &octet in alphabet {
            text.push(octet);
            go(alphabet, left - 1, text, each);
            text.pop();
        }
    }
    go(alphabet, longest, &mut text, &mut each);
}

#[test]
fn every_short_text_is_read_as_the_second_reading_reads_it() {
    // An alphabet for each format: the characters of its form, a digit that is a fault in a field
    // and one that is not, a letter that is in no form, and an octet beyond ASCII.
    let alphabets: [(&str, &[u8], usize); 5] = [
        ("date", b"0129-x\xc3", 6),
        ("time", b"06:.Z-+x", 5),
        ("date-time", b"06-:Tt.Z+", 5),
        ("duration", b"0P-TDHMS.", 5),
        ("period", b"0P-YMDT.", 5),
    ];
    for ((name, alphabet, longest), (_, second, library)) in alphabets.into_iter().zip(FORMATS) {
        let mut count = 0usize;
        every_text(alphabet, longest, |text| {
            agree(name, second, library, text);
            count += 1;
        });
        assert!(count > 10_000, "{name}: {count}");
    }
    // The letters that those leave out, and an octet beyond ASCII, over shorter texts.
    let more: [(&str, &[u8], usize); 2] = [
        ("duration", b"01PTWYMS.\xc3", 4),
        ("period", b"01PTWYMS.\xc3", 4),
    ];
    for (name, alphabet, longest) in more {
        let (_, second, library) = FORMATS.iter().find(|f| f.0 == name).unwrap();
        every_text(alphabet, longest, |text| {
            agree(name, *second, *library, text)
        });
    }
}

/// Texts that are of the form to the last octet but a few, which are the ones that reach the
/// fields: every position of a valid shape put to every octet of a small set.
#[test]
fn every_octet_in_every_place_of_a_valid_text_is_read_as_the_second_reading_reads_it() {
    let valid: [(&str, &str); 5] = [
        ("date", "2026-12-31"),
        ("time", "23:59:59.123456789+23:59"),
        ("date-time", "2026-12-31T23:59:59.123456789-23:59"),
        ("duration", "-P1DT2H3M4.123456789S"),
        ("period", "-P1Y2M"),
    ];
    let octets: Vec<u8> = b"0123456789-:.TtZzPWDHMSY+x \x00\x7f\x80\xc2\xc3\xe3\xf0\xff".to_vec();
    for ((name, text), (_, second, library)) in valid.into_iter().zip(FORMATS) {
        let text = text.as_bytes();
        agree(name, second, library, text);
        for place in 0..=text.len() {
            for &octet in &octets {
                let mut replaced = text.to_vec();
                if place < text.len() {
                    replaced[place] = octet;
                    agree(name, second, library, &replaced);
                    let mut removed = text.to_vec();
                    removed.remove(place);
                    agree(name, second, library, &removed);
                }
                let mut inserted = text.to_vec();
                inserted.insert(place, octet);
                agree(name, second, library, &inserted);
                // Cut short, and with the octet after it.
                let mut cut = text[..place].to_vec();
                cut.push(octet);
                agree(name, second, library, &cut);
            }
        }
    }
}

fn random_valid(random: &mut Random, name: &str) -> String {
    let two = |random: &mut Random, most: usize| format!("{:02}", random.below(most + 1));
    let fraction = |random: &mut Random| match random.below(3) {
        0 => String::new(),
        _ => format!(
            ".{}",
            "0123456789".repeat(2)[..1 + random.below(11)].to_owned()
        ),
    };
    let offset = |random: &mut Random| match random.below(4) {
        0 => "Z".to_owned(),
        1 => "z".to_owned(),
        _ => format!(
            "{}{}:{}",
            random.one_of(&['+', '-']),
            two(random, 23),
            two(random, 59)
        ),
    };
    let date = |random: &mut Random| {
        format!(
            "{:04}-{:02}-{:02}",
            random.one_of(&[0, 1, 4, 100, 400, 1900, 2000, 2024, 2100, 9999]),
            1 + random.below(12),
            1 + random.below(31)
        )
    };
    let time = |random: &mut Random| {
        format!(
            "{}:{}:{}{}{}",
            two(random, 23),
            two(random, 59),
            two(random, 59),
            fraction(random),
            offset(random)
        )
    };
    match name {
        "date" => date(random),
        "time" => time(random),
        "date-time" => format!(
            "{}{}{}",
            date(random),
            random.one_of(&['T', 't']),
            time(random)
        ),
        "duration" => {
            let part = |random: &mut Random, unit: char| {
                format!(
                    "{}{unit}",
                    random.one_of(&[
                        "0",
                        "1",
                        "59",
                        "100000",
                        "9223372036",
                        "99999999999999999999"
                    ])
                )
            };
            let mut text = String::from(if random.below(2) == 0 { "P" } else { "-P" });
            if random.below(5) == 0 {
                text.push_str(&part(random, 'W'));
                return text;
            }
            if random.below(2) == 0 {
                text.push_str(&part(random, 'D'));
            }
            if random.below(4) != 0 {
                text.push('T');
                let mut any = false;
                for unit in ['H', 'M'] {
                    if random.below(2) == 0 {
                        text.push_str(&part(random, unit));
                        any = true;
                    }
                }
                if random.below(2) == 0 || !any {
                    let seconds = part(random, 'S');
                    text.push_str(&seconds[..seconds.len() - 1]);
                    text.push_str(&fraction(random));
                    text.push('S');
                }
            }
            text
        }
        _ => {
            let part = |random: &mut Random, unit: char| {
                format!(
                    "{}{unit}",
                    random.one_of(&["0", "1", "11", "178956970", "2147483647", "2147483648"])
                )
            };
            let mut text = String::from(if random.below(2) == 0 { "P" } else { "-P" });
            match random.below(3) {
                0 => text.push_str(&part(random, 'Y')),
                1 => text.push_str(&part(random, 'M')),
                _ => {
                    text.push_str(&part(random, 'Y'));
                    text.push_str(&part(random, 'M'));
                }
            }
            text
        }
    }
}

/// Texts of the form, and the same with one to three faults put in at once, read as the second
/// reading reads them.
#[test]
fn random_texts_are_read_as_the_second_reading_reads_them() {
    let mut random = Random(0x1234_5678_9ABC_DEF0);
    let pool: Vec<u8> = b"0123456789-:.TtZzPWDHMSY+x \xc3\xa9\xff".to_vec();
    for (name, second, library) in FORMATS {
        for turn in 0..40_000 {
            let mut text = random_valid(&mut random, name).into_bytes();
            agree(name, second, library, &text);
            for _ in 0..=random.below(3).min(turn % 4) {
                let place = random.below(text.len() + 1);
                match random.below(3) {
                    0 if place < text.len() => text[place] = random.one_of(&pool),
                    1 if place < text.len() => {
                        text.remove(place);
                    }
                    _ => text.insert(place, random.one_of(&pool)),
                }
                agree(name, second, library, &text);
            }
        }
    }
}

/// Texts whose digits are what the fields judge: every pair of digits of every field.
#[test]
fn every_value_of_every_field_is_judged_as_the_second_reading_judges_it() {
    let (_, second, library) = FORMATS[2];
    for pair in 0..100 {
        let two = format!("{pair:02}");
        for template in [
            "2026-{}-15T10:30:00Z",
            "2026-01-{}T10:30:00Z",
            "2026-01-15T{}:30:00Z",
            "2026-01-15T10:{}:00Z",
            "2026-01-15T10:30:{}Z",
            "2026-01-15T10:30:00+{}:00",
            "2026-01-15T10:30:00-00:{}",
            "2026-01-15T10:30:00.5-{}:{}",
        ] {
            let text = template.replace("{}", &two);
            agree("date-time", second, library, text.as_bytes());
        }
    }
}

/// Every day of the years at both ends, and about each leap century: a date that is real is read,
/// one that is not is refused for its day or its month, and the instants of consecutive days are a
/// day apart.
#[test]
fn every_day_about_the_ends_and_the_leap_centuries_is_read_as_the_calendar_has_it() {
    let years: Vec<u64> = (0..=8)
        .chain(396..=404)
        .chain(1596..=1604)
        .chain(1696..=1704)
        .chain(1796..=1804)
        .chain(1896..=1904)
        .chain(1996..=2004)
        .chain(2096..=2104)
        .chain(9990..=9999)
        .collect();
    for year in years {
        let days = days_before(year + 1) - days_before(year);
        assert_eq!(days == 366, is_leap(year));
        let mut real = 0;
        for month in 0..=13u64 {
            for day in 0..=32u64 {
                let text = format!("{year:04}-{month:02}-{day:02}");
                let exists =
                    (1..=12).contains(&month) && day >= 1 && day <= month_days(year, month);
                let (_, second, library) = FORMATS[0];
                agree("date", second, library, text.as_bytes());
                assert_eq!(DateFormat::STANDARD.is_valid(&text), exists, "{text}");
                if exists {
                    real += 1;
                    let date = DateFormat::STANDARD.read(&text).unwrap();
                    assert_eq!(Date::new(date.year(), date.month(), date.day()), Ok(date));
                } else {
                    assert!(
                        Date::new(year as u16, month as u8, day as u8).is_err(),
                        "{text}"
                    );
                }
                // The same day with a time of day, in a date-time.
                let both = format!("{text}T00:00:00Z");
                assert_eq!(
                    OffsetDateTimeFormat::STANDARD.is_valid(&both),
                    exists,
                    "{both}"
                );
            }
        }
        assert_eq!(real, days);
    }
}

/// The instant of every day from 0000-01-01 to 9999-12-31, walked a day at a time by a calendar of
/// this test's own: a day is 86,400 seconds from the one before, 1970-01-01 is 0, and no day wraps.
#[test]
fn the_instants_of_every_day_are_a_day_apart_from_year_0000_to_9999() {
    const DAY: i128 = 86_400 * 1_000_000_000;
    // The days from 0000-01-01 to 1970-01-01, counted year by year.
    let before_epoch = days_before(1970) as i128;
    assert_eq!(before_epoch, 719_528);
    let mut expected = -before_epoch * DAY;
    let mut checked = 0u64;
    for year in 0..=9999u64 {
        for month in 1..=12u64 {
            for day in 1..=month_days(year, month) {
                let date = Date::new(year as u16, month as u8, day as u8).unwrap();
                let value =
                    OffsetDateTime::new(date, OffsetTime::new(0, 0, 0, 0, 0, false).unwrap());
                assert_eq!(value.epoch_nanoseconds(), expected, "{date}");
                expected += DAY;
                checked += 1;
            }
        }
    }
    assert_eq!(checked as u128, days_before(10_000) as u128);
    assert_eq!(checked, 3_652_425);
    // The last day's instant is 2,932,896 days from the epoch, and the one after it is year 10000.
    assert_eq!(expected, (2_932_896 + 1) * DAY);
}

/// A duration's and a period's text up to the length limits is read as the second reading reads
/// it, at the magnitude's edge and the sum of several parts.
#[test]
fn the_edges_of_the_magnitude_are_read_as_the_second_reading_reads_them() {
    let edges = [
        "PT2562047H47M16.854775807S",
        "-PT2562047H47M16.854775807S",
        "PT2562047H47M16.854775808S",
        "-PT2562047H47M16.854775808S",
        "PT9223372036.854775807S",
        "PT9223372036.854775808S",
        "P106751DT23H47M16.854775807S",
        "P106751DT23H47M16.854775808S",
        "P15250W",
        "P15251W",
        "PT153722867M280.854775807S",
        "PT153722867M280.854775808S",
        "PT153722867M281S",
        "P106751DT23H47M16.8547758S",
        "PT0000000000000000000000000000000009223372036S",
        "PT99999999999999999999999999999999H1.0000000000S",
        "P1DT99999999999999999999999999999999H",
        "PT1.0000000000S",
        "PT1.000000000S",
        "PT.5S",
        "PT1.S",
        "P1DT",
        "P0D",
        "-P0D",
        "PT0S",
        "-PT0S",
        "P178956970Y7M",
        "P178956970Y8M",
        "-P178956970Y8M",
        "-P178956970Y9M",
        "P0Y",
        "-P0M",
        "P2147483647M",
        "P2147483648M",
        "-P2147483648M",
        "-P2147483649M",
    ];
    for text in edges {
        for (name, second, library) in &FORMATS[3..] {
            agree(name, *second, *library, text.as_bytes());
        }
    }
}

/// The values of every format that the library can write, written as the second reading writes
/// them and read back as the same value.
#[test]
fn every_value_is_written_as_the_second_reading_writes_it_and_reads_back() {
    let mut random = Random(42);
    for _ in 0..20_000 {
        let nanoseconds = match random.below(4) {
            0 => random.next() as i64,
            1 => (random.next() % 100_000_000_000_000) as i64 - 50_000_000_000_000,
            2 => i64::MAX - random.below(3) as i64,
            _ => -(i64::MAX - random.below(3) as i64),
        };
        let duration = Duration::from_nanoseconds(nanoseconds).unwrap();
        assert_eq!(
            duration.to_string(),
            write_duration(i128::from(nanoseconds))
        );
        assert_eq!(
            DurationFormat::STANDARD.read(&duration.to_string()),
            Ok(duration)
        );
        let months = match random.below(3) {
            0 => random.next() as i32,
            1 => i32::MAX - random.below(3) as i32,
            _ => i32::MIN + random.below(3) as i32,
        };
        let period = Period::from_months(months);
        let Reading::Accepted(_, written) = library_period(period.to_string().as_bytes()) else {
            panic!("{period}")
        };
        assert_eq!(period.to_string(), written);
        let Reading::Accepted(_, again) = read_period(period.to_string().as_bytes()) else {
            panic!("{period}")
        };
        assert_eq!(again, written);
        assert_eq!(PeriodFormat::STANDARD.read(&period.to_string()), Ok(period));
    }
    // The least duration that is no value, and that a writer is not given.
    assert!(Duration::from_nanoseconds(i64::MIN).is_err());
}
