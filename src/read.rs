//! The judging of a text, in one pass over its octets. Nothing here is given a length to judge by:
//! the length of a duration's or a period's text is judged by the parser, before any octet is read
//! here, and counted in code points where its length in octets does not settle it.
//!
//! A character beyond ASCII is never decoded. Each of its octets is beyond ASCII, so none matches
//! anything the form holds, and the first is refused where the character stands.

use crate::error::{DateTimeReason, Limit, SpanReason};
use crate::value::{Date, Duration, OffsetDateTime, OffsetTime, Period, ZReading};

/// What a scan refuses: a text that is no value, by a reason and an index, or a text that passes a
/// limit, by the limit, its figure and an index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault<R> {
    Syntax(R, usize),
    Limit(Limit, i64, usize),
}

pub(crate) type DateTimeFault = Fault<DateTimeReason>;
pub(crate) type SpanFault = Fault<SpanReason>;

/// The most nanoseconds a duration holds, either side of zero.
const LONGEST: u128 = i64::MAX as u128;
const NANOSECONDS: u128 = 1_000_000_000;

fn is_digit(octet: u8) -> bool {
    octet.is_ascii_digit()
}

/// The octet at `at`, or none where the text has ended.
fn at(text: &[u8], at: usize) -> Option<u8> {
    text.get(at).copied()
}

/// The number that `count` digits from `start` write. The form has judged them to be digits.
fn number(text: &[u8], start: usize, count: usize) -> u32 {
    text[start..start + count]
        .iter()
        .fold(0, |sum, &digit| sum * 10 + u32::from(digit - b'0'))
}

/// Matches the pattern from `start`: `d` is a digit and any other octet is itself. The first
/// octet that does not match is where the text is refused.
fn form(text: &[u8], start: usize, pattern: &[u8]) -> Result<usize, Fault<DateTimeReason>> {
    for (step, &wanted) in pattern.iter().enumerate() {
        let place = start + step;
        match at(text, place) {
            None => return Err(Fault::Syntax(DateTimeReason::End, place)),
            Some(octet) if wanted == b'd' => {
                if !is_digit(octet) {
                    return Err(Fault::Syntax(DateTimeReason::Digit, place));
                }
            }
            Some(octet) => {
                if octet != wanted {
                    return Err(Fault::Syntax(DateTimeReason::Separator, place));
                }
            }
        }
    }
    Ok(start + pattern.len())
}

/// The days of a month, the year 0000 being a leap year as the proleptic Gregorian calendar has
/// it.
pub(crate) const fn month_length(year: u16, month: u8) -> u8 {
    match month {
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Where a time's offset starts, once the form of the time from `start` is judged.
fn time_form(text: &[u8], start: usize) -> Result<usize, Fault<DateTimeReason>> {
    let mut place = form(text, start, b"dd:dd:dd")?;
    if at(text, place) == Some(b'.') {
        place += 1;
        match at(text, place) {
            None => return Err(Fault::Syntax(DateTimeReason::End, place)),
            Some(octet) if !is_digit(octet) => {
                return Err(Fault::Syntax(DateTimeReason::Digit, place));
            }
            Some(_) => {}
        }
        while at(text, place).is_some_and(is_digit) {
            place += 1;
        }
    }
    let offset = place;
    place = match at(text, place) {
        None => return Err(Fault::Syntax(DateTimeReason::End, place)),
        Some(b'Z' | b'z') => place + 1,
        Some(b'+' | b'-') => form(text, place + 1, b"dd:dd")?,
        Some(_) => return Err(Fault::Syntax(DateTimeReason::Offset, place)),
    };
    if place < text.len() {
        return Err(Fault::Syntax(DateTimeReason::Trailing, place));
    }
    Ok(offset)
}

/// The refusal of a fraction of ten digits or more, which is judged after the form.
fn fraction_length(start: usize, offset: usize) -> Result<(), DateTimeFault> {
    // The fraction's digits are those between the `.` at `start + 8` and the offset.
    if offset > start + 8 && offset - (start + 9) > 9 {
        return Err(Fault::Limit(Limit::FractionLength, 9, start + 18));
    }
    Ok(())
}

fn date_value(text: &[u8], start: usize) -> Result<Date, Fault<DateTimeReason>> {
    let month = number(text, start + 5, 2);
    if !(1..=12).contains(&month) {
        return Err(Fault::Syntax(DateTimeReason::Month, start + 5));
    }
    let year = number(text, start, 4);
    let day = number(text, start + 8, 2);
    // The checks above hold the fields to what a `u16` and a `u8` hold.
    let (year, month) = (year as u16, month as u8);
    if day < 1 || day > u32::from(month_length(year, month)) {
        return Err(Fault::Syntax(DateTimeReason::Day, start + 8));
    }
    Ok(Date::make(year, month, day as u8))
}

fn time_value(
    text: &[u8],
    start: usize,
    offset: usize,
    z_reading: ZReading,
) -> Result<OffsetTime, Fault<DateTimeReason>> {
    let hour = number(text, start, 2);
    if hour > 23 {
        return Err(Fault::Syntax(DateTimeReason::Hour, start));
    }
    let minute = number(text, start + 3, 2);
    if minute > 59 {
        return Err(Fault::Syntax(DateTimeReason::Minute, start + 3));
    }
    let second = number(text, start + 6, 2);
    if second == 60 {
        return Err(Fault::Syntax(DateTimeReason::LeapSecond, start + 6));
    }
    if second > 60 {
        return Err(Fault::Syntax(DateTimeReason::Second, start + 6));
    }
    let sign = text[offset];
    let mut minutes = 0;
    if sign == b'+' || sign == b'-' {
        if number(text, offset + 1, 2) > 23 {
            return Err(Fault::Syntax(DateTimeReason::OffsetHour, offset + 1));
        }
        if number(text, offset + 4, 2) > 59 {
            return Err(Fault::Syntax(DateTimeReason::OffsetMinute, offset + 4));
        }
        minutes = (number(text, offset + 1, 2) * 60 + number(text, offset + 4, 2)) as i16;
    }
    // The fraction's first nine digits, padded with zeros.
    let mut nanosecond = 0;
    let mut place = start + 9;
    for _ in 0..9 {
        nanosecond *= 10;
        if place < offset {
            nanosecond += u32::from(text[place] - b'0');
            place += 1;
        }
    }
    // `-00:00` is the unknown offset under both readings. `Z` is, under RFC 9557's and not under
    // RFC 3339's, and `+00:00` is a known 0 under both.
    let unknown = match sign {
        b'-' => minutes == 0,
        b'+' => false,
        _ => matches!(z_reading, ZReading::Rfc9557),
    };
    let offset_minutes = if sign == b'-' { -minutes } else { minutes };
    Ok(OffsetTime::make(
        hour as u8,
        minute as u8,
        second as u8,
        nanosecond,
        offset_minutes,
        unknown,
    ))
}

pub(crate) fn date(text: &[u8]) -> Result<Date, DateTimeFault> {
    let end = form(text, 0, b"dddd-dd-dd")?;
    if end < text.len() {
        return Err(Fault::Syntax(DateTimeReason::Trailing, end));
    }
    date_value(text, 0)
}

pub(crate) fn time(text: &[u8], z_reading: ZReading) -> Result<OffsetTime, DateTimeFault> {
    let offset = time_form(text, 0)?;
    fraction_length(0, offset)?;
    time_value(text, 0, offset, z_reading)
}

pub(crate) fn date_time(text: &[u8], z_reading: ZReading) -> Result<OffsetDateTime, DateTimeFault> {
    let separator = form(text, 0, b"dddd-dd-dd")?;
    match at(text, separator) {
        None => return Err(Fault::Syntax(DateTimeReason::End, separator)),
        Some(b'T' | b't') => {}
        Some(_) => return Err(Fault::Syntax(DateTimeReason::Separator, separator)),
    }
    let offset = time_form(text, 11)?;
    fraction_length(11, offset)?;
    let date = date_value(text, 0)?;
    let time = time_value(text, 11, offset, z_reading)?;
    Ok(OffsetDateTime::make(date, time))
}

/// The digits from `place`, as far as they go.
fn digits_end(text: &[u8], mut place: usize) -> usize {
    while at(text, place).is_some_and(is_digit) {
        place += 1;
    }
    place
}

/// What a component's digits write, held at 2^64: anything past that is past every range, and a
/// text of 512 octets of digits cannot overflow what holds it.
fn component(text: &[u8], start: usize, end: usize) -> u128 {
    const CAP: u128 = 1 << 64;
    text[start..end].iter().fold(0, |sum, &digit| {
        sum.saturating_mul(10)
            .saturating_add(u128::from(digit - b'0'))
            .min(CAP)
    })
}

/// The nanoseconds that a fraction's first nine digits write, padded with zeros.
fn fraction(text: &[u8], start: usize, end: usize) -> u128 {
    let mut nanoseconds = 0;
    for step in 0..9 {
        nanoseconds *= 10;
        if start + step < end {
            nanoseconds += u128::from(text[start + step] - b'0');
        }
    }
    nanoseconds
}

/// A running sum that remembers the first component to carry it past a limit.
struct Sum {
    total: u128,
    past: Option<usize>,
}

impl Sum {
    fn add(&mut self, value: u128, limit: u128, start: usize) {
        // Once the total is past the limit it stays past, so the first crossing is the only one.
        if self.total <= limit && self.total.saturating_add(value) > limit {
            self.past = Some(start);
        }
        self.total = self.total.saturating_add(value);
    }
}

pub(crate) fn duration(text: &[u8]) -> Result<Duration, SpanFault> {
    let end = text.len();
    let negative = at(text, 0) == Some(b'-');
    let mut place = usize::from(negative);
    match at(text, place) {
        None => return Err(Fault::Syntax(SpanReason::End, place)),
        Some(b'P') => place += 1,
        Some(_) => return Err(Fault::Syntax(SpanReason::Designator, place)),
    }
    let mut sum = Sum {
        total: 0,
        past: None,
    };
    let mut any = false;
    let mut fraction_at = None;
    // The date part: a week alone, or a day, or neither.
    if at(text, place).is_some_and(is_digit) {
        let start = place;
        place = digits_end(text, place);
        let unit = match at(text, place) {
            None => return Err(Fault::Syntax(SpanReason::End, place)),
            Some(b'W') => 7 * 86_400 * NANOSECONDS,
            Some(b'D') => 86_400 * NANOSECONDS,
            Some(b'Y' | b'M') => return Err(Fault::Syntax(SpanReason::Component, place)),
            Some(_) => return Err(Fault::Syntax(SpanReason::Designator, place)),
        };
        let week = text[place] == b'W';
        sum.add(
            component(text, start, place).saturating_mul(unit),
            LONGEST,
            start,
        );
        any = true;
        place += 1;
        if week && place < end {
            return Err(Fault::Syntax(SpanReason::Trailing, place));
        }
    }
    // The time part: `T`, then hours, minutes and seconds, each once and in that order.
    if place < end {
        if text[place] != b'T' {
            return Err(Fault::Syntax(
                if any {
                    SpanReason::Designator
                } else {
                    SpanReason::Digit
                },
                place,
            ));
        }
        place += 1;
        if place == end && any {
            return Err(Fault::Syntax(SpanReason::End, place));
        }
        let mut passed = 0;
        while place < end {
            if !is_digit(text[place]) {
                return Err(Fault::Syntax(SpanReason::Digit, place));
            }
            let start = place;
            place = digits_end(text, place);
            let Some(mut designator) = at(text, place) else {
                return Err(Fault::Syntax(SpanReason::End, place));
            };
            let mut part = 0;
            let whole_end = place;
            if designator == b'.' {
                place += 1;
                match at(text, place) {
                    None => return Err(Fault::Syntax(SpanReason::End, place)),
                    Some(octet) if !is_digit(octet) => {
                        return Err(Fault::Syntax(SpanReason::Digit, place));
                    }
                    Some(_) => {}
                }
                fraction_at = Some(place);
                let fraction_end = digits_end(text, place);
                match at(text, fraction_end) {
                    None => return Err(Fault::Syntax(SpanReason::End, fraction_end)),
                    Some(b'S') => {}
                    Some(_) => return Err(Fault::Syntax(SpanReason::Designator, fraction_end)),
                }
                part = fraction(text, place, fraction_end);
                place = fraction_end;
                designator = b'S';
            }
            let (rank, unit) = match designator {
                b'H' => (1, 3600 * NANOSECONDS),
                b'M' => (2, 60 * NANOSECONDS),
                b'S' => (3, NANOSECONDS),
                _ => return Err(Fault::Syntax(SpanReason::Designator, place)),
            };
            if rank <= passed {
                return Err(Fault::Syntax(SpanReason::Order, place));
            }
            sum.add(
                component(text, start, whole_end)
                    .saturating_mul(unit)
                    .saturating_add(part),
                LONGEST,
                start,
            );
            any = true;
            passed = rank;
            place += 1;
            if rank == 3 {
                break;
            }
        }
        if place < end {
            return Err(Fault::Syntax(SpanReason::Trailing, place));
        }
    }
    if !any {
        return Err(Fault::Syntax(SpanReason::Empty, end));
    }
    // The fraction is judged after the form, and before the magnitude.
    if let Some(first) = fraction_at {
        if at(text, first + 9).is_some_and(is_digit) {
            return Err(Fault::Limit(Limit::FractionLength, 9, first + 9));
        }
    }
    match i64::try_from(sum.total) {
        // `LONGEST` is `i64::MAX`, so what a duration holds is exactly what converts, and either
        // sign of it is in range.
        Ok(nanoseconds) => Ok(Duration::make(if negative {
            -nanoseconds
        } else {
            nanoseconds
        })),
        Err(_) => Err(Fault::Limit(
            Limit::Magnitude,
            i64::MAX,
            sum.past.unwrap_or(0),
        )),
    }
}

pub(crate) fn period(text: &[u8]) -> Result<Period, SpanFault> {
    let end = text.len();
    let negative = at(text, 0) == Some(b'-');
    let mut place = usize::from(negative);
    match at(text, place) {
        None => return Err(Fault::Syntax(SpanReason::End, place)),
        Some(b'P') => place += 1,
        Some(_) => return Err(Fault::Syntax(SpanReason::Designator, place)),
    }
    // A period may reach -2^31, which is one past what it reaches the other way.
    let limit: u128 = if negative { 1 << 31 } else { (1 << 31) - 1 };
    let mut sum = Sum {
        total: 0,
        past: None,
    };
    let mut passed = 0;
    while place < end {
        if text[place] == b'T' {
            return Err(Fault::Syntax(SpanReason::Component, place));
        }
        if !is_digit(text[place]) {
            return Err(Fault::Syntax(SpanReason::Digit, place));
        }
        let start = place;
        place = digits_end(text, place);
        let Some(designator) = at(text, place) else {
            return Err(Fault::Syntax(SpanReason::End, place));
        };
        let (rank, months) = match designator {
            b'Y' => (1, 12),
            b'M' => (2, 1),
            b'W' | b'D' => return Err(Fault::Syntax(SpanReason::Component, place)),
            _ => return Err(Fault::Syntax(SpanReason::Designator, place)),
        };
        if rank <= passed {
            return Err(Fault::Syntax(SpanReason::Order, place));
        }
        sum.add(
            component(text, start, place).saturating_mul(months),
            limit,
            start,
        );
        passed = rank;
        place += 1;
        if rank == 2 {
            break;
        }
    }
    if place < end {
        return Err(Fault::Syntax(SpanReason::Trailing, place));
    }
    if passed == 0 {
        return Err(Fault::Syntax(SpanReason::Empty, end));
    }
    let signed = i64::try_from(sum.total)
        .ok()
        .map(|months| if negative { -months } else { months })
        .and_then(|months| i32::try_from(months).ok());
    match signed {
        Some(months) => Ok(Period::from_months(months)),
        None => Err(Fault::Limit(
            Limit::MonthsRange,
            i64::from(if negative { i32::MIN } else { i32::MAX }),
            sum.past.unwrap_or(0),
        )),
    }
}

// The readers of the types that have no reading of `Z`, in the shape a parser of every type takes.
pub(crate) fn date_of(text: &[u8], _: ZReading) -> Result<Date, DateTimeFault> {
    date(text)
}

pub(crate) fn duration_of(text: &[u8], _: ZReading) -> Result<Duration, SpanFault> {
    duration(text)
}

pub(crate) fn period_of(text: &[u8], _: ZReading) -> Result<Period, SpanFault> {
    period(text)
}
