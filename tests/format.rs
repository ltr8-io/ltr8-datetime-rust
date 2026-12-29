//! What a format promises beyond the suite: its reads agree, its text as given is the caller's
//! own, its value function is called once, its writes go into text and octets alike and are held
//! to its options, a refused write appends nothing, the write rule holds over random values, a
//! caller's own error is made at the call, and a format is a plain value, built again from its
//! accessors and shared between threads.

mod random;

use ltr8_datetime::{
    Constraint, Date, DateFormat, DateTimeBound, DateTimeFormat, DateTimeParserError,
    DateTimeReason, Duration, DurationFormat, OffsetDateTime, OffsetTime, Period, PeriodFormat,
    RangeError, SpanBound, SpanParserError, SpanReason, TimeFormat, ZReading,
};
use random::Random;

/// That an answer is the refusal named, every field compared whole: a program cannot make a
/// variant of the library's errors, since each is `#[non_exhaustive]`.
macro_rules! refused {
    ($answer:expr, $error:ident :: $variant:ident { $($field:ident : $value:expr),* $(,)? }) => {
        // The figures are taken before the pattern binds the fields' names.
        let expected = ($($value,)*);
        match $answer {
            Err($error::$variant { $($field,)* .. }) => assert_eq!(($($field,)*), expected),
            other => panic!("{other:?} is not {}", stringify!($variant)),
        }
    };
}

fn date(text: &str) -> Date {
    DateFormat::STANDARD.read(text).unwrap()
}
fn time(text: &str) -> OffsetTime {
    TimeFormat::STANDARD.read(text).unwrap()
}
fn moment(text: &str) -> OffsetDateTime {
    DateTimeFormat::STANDARD.read(text).unwrap()
}
fn duration(text: &str) -> Duration {
    DurationFormat::STANDARD.read(text).unwrap()
}

/// A text, its octets and a slice of a larger text are read alike, and an index counts from the
/// slice's start.
#[test]
fn every_read_of_a_text_its_octets_and_a_slice_agree() {
    let larger = "xx2026-02-30yy";
    let slice = &larger[2..12];
    let refusal = DateFormat::STANDARD.read(slice);
    refused!(
        refusal,
        DateTimeParserError::Syntax {
            reason: DateTimeReason::Day,
            index: 8,
        }
    );
    let refusal = refusal.map(|_| ());
    let reads = [
        DateFormat::STANDARD.read(slice.as_bytes()).map(|_| ()),
        DateFormat::STANDARD
            .read(&larger.as_bytes()[2..12])
            .map(|_| ()),
        DateFormat::STANDARD.read(&slice.to_owned()).map(|_| ()),
        DateFormat::STANDARD.read_str(slice).map(|_| ()),
        DateFormat::STANDARD.read_value(slice, |_, _, _| ()),
    ];
    for read in reads {
        assert_eq!(read, refusal);
    }
    assert_eq!(DateFormat::STANDARD.try_read(slice), None);
    assert_eq!(DateFormat::STANDARD.try_read_str(slice), None);
    assert_eq!(
        DateFormat::STANDARD.try_read_value(slice, |_, _, _| ()),
        None
    );
    assert!(!DateFormat::STANDARD.is_valid(slice));
    let octets = b"PT1\xFFS";
    let refusal = DurationFormat::STANDARD.read(octets).map(|_| ());
    refused!(
        refusal,
        SpanParserError::Syntax {
            reason: SpanReason::Designator,
            index: 3,
        }
    );
    assert_eq!(
        DurationFormat::STANDARD.read_i64(octets).map(|_| ()),
        refusal
    );
    assert_eq!(
        DurationFormat::STANDARD.read_str(octets).map(|_| ()),
        refusal
    );
    assert_eq!(PeriodFormat::STANDARD.read_i32(b"P1Y"), Ok(12));
    assert_eq!(PeriodFormat::STANDARD.try_read_i32(b"P1D"), None);
    assert_eq!(
        DurationFormat::STANDARD.try_read_i64("PT1S"),
        Some(1_000_000_000)
    );
}

/// `read_str` answers the very text it was given, borrowed, and copies nothing.
#[test]
fn the_text_as_given_is_the_callers_own() {
    let text = String::from("2026-12-15t09:30:00.50z");
    let read = DateTimeFormat::STANDARD.read_str(&text).unwrap();
    assert!(core::ptr::eq(read, text.as_str()));
    let octets = b"-P0001Y".to_vec();
    let read = PeriodFormat::STANDARD.try_read_str(&octets).unwrap();
    assert!(core::ptr::eq(read.as_bytes(), octets.as_slice()));
    // Judged by every option, as `read` judges it.
    let short = PeriodFormat::builder().max_length(3).build().unwrap();
    refused!(
        short.read_str(&octets),
        SpanParserError::Length {
            constraint: Constraint::MaxLength,
            count: 7,
            bound: 3,
        }
    );
}

/// The value function is handed the parts once, after the whole text is judged, and never for a
/// text refused, by the plain read and the quiet one.
#[test]
fn a_value_function_is_called_once_and_never_for_a_refused_text() {
    let mut calls = 0;
    let parts = DateTimeFormat::STANDARD
        .read_value(
            "2026-12-15T09:30:00.25-00:00",
            |y, mo, d, h, mi, s, n, o, u| {
                calls += 1;
                (y, mo, d, h, mi, s, n, o, u)
            },
        )
        .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(parts, (2026, 12, 15, 9, 30, 0, 250_000_000, 0, true));
    let refusal = TimeFormat::STANDARD.read_value("10:00:00+24:00", |_, _, _, _, _, _| {
        calls += 1;
    });
    assert_eq!(calls, 1);
    refused!(
        refusal,
        DateTimeParserError::Syntax {
            reason: DateTimeReason::OffsetHour,
            index: 9,
        }
    );
    let bounded = DurationFormat::builder()
        .max(duration("PT1S"))
        .build()
        .unwrap();
    assert_eq!(bounded.try_read_value("PT2S", |_| calls += 1), None);
    assert_eq!(
        bounded.try_read_value("PT1S", |count| count),
        Some(1_000_000_000)
    );
    assert_eq!(calls, 1);
    assert_eq!(
        DateFormat::STANDARD.try_read_value("0000-02-29", |y, m, d| (y, m, d)),
        Some((0, 2, 29))
    );
    assert_eq!(
        PeriodFormat::STANDARD.read_value("-P2Y1M", |months| months),
        Ok(-25)
    );
}

/// A write appends to what a `String` or a `Vec<u8>` held, the same text by value and by parts,
/// and `write_str` appends the text as given.
#[test]
fn a_write_appends_the_same_text_into_text_and_octets() {
    let mut text = String::from("at ");
    let mut octets = b"at ".to_vec();
    let value = moment("2026-12-15T09:30:00.500+10:00");
    DateTimeFormat::STANDARD.write(&mut text, value).unwrap();
    DateTimeFormat::STANDARD
        .write_parts(&mut octets, 2026, 12, 15, 9, 30, 0, 500_000_000, 600, false)
        .unwrap();
    assert_eq!(text, "at 2026-12-15T09:30:00.5+10:00");
    assert_eq!(octets, text.as_bytes());
    let mut text = String::new();
    TimeFormat::STANDARD
        .write_parts(&mut text, 23, 59, 59, 1, -1439, false)
        .unwrap();
    DateFormat::STANDARD
        .write_parts(&mut text, 0, 1, 1)
        .unwrap();
    DurationFormat::STANDARD.write_parts(&mut text, -1).unwrap();
    PeriodFormat::STANDARD
        .write_parts(&mut text, i32::MIN)
        .unwrap();
    assert_eq!(
        text,
        "23:59:59.000000001-23:590000-01-01-PT0.000000001S-P178956970Y8M"
    );
    // The text as given is appended as it is, its spelling kept.
    let mut text = String::new();
    PeriodFormat::STANDARD
        .write_str(&mut text, "P0012M")
        .unwrap();
    TimeFormat::STANDARD
        .write_str(&mut text, "10:00:00.50z")
        .unwrap();
    assert_eq!(text, "P0012M10:00:00.50z");
    assert!(PeriodFormat::STANDARD.is_writable_str("P0012M"));
    assert!(!PeriodFormat::STANDARD.is_writable_str("P12D"));
}

/// A write is refused where the format's read would refuse the value, with the same error, and a
/// refused write appends nothing; the parts that make no value are refused as `Unwritable`.
#[test]
fn a_refused_write_appends_nothing() {
    let mut text = String::from("kept");
    let mut octets = b"kept".to_vec();
    let thirds = TimeFormat::builder().fraction_digits(3).build().unwrap();
    let fine = time("10:00:00.0001Z");
    refused!(
        thirds.write(&mut text, fine),
        DateTimeParserError::FractionDigits { bound: 3 }
    );
    assert_eq!(
        thirds.write(&mut octets, fine),
        thirds.read("10:00:00.0001Z").map(|_| ())
    );
    let start = date("2026-01-01");
    let year = DateFormat::builder().min(start).build().unwrap();
    refused!(
        year.write(&mut text, date("2025-12-31")),
        DateTimeParserError::Bound {
            constraint: Constraint::Min,
            bound: DateTimeBound::Date(start),
        }
    );
    let minutes = DurationFormat::builder()
        .multiple_of(duration("PT1M"))
        .build()
        .unwrap();
    refused!(
        minutes.write(&mut octets, duration("-PT61S")),
        SpanParserError::Bound {
            constraint: Constraint::MultipleOf,
            bound: SpanBound::Duration(duration("PT1M")),
        }
    );
    // Each part that makes no value, in the order the constructor judges them.
    for ((y, m, d), reason) in [
        ((10_000, 1, 1), RangeError::Year),
        ((2026, 0, 1), RangeError::Month),
        ((2026, 13, 1), RangeError::Month),
        ((2026, 2, 29), RangeError::Day),
        ((2026, 4, 31), RangeError::Day),
    ] {
        refused!(
            DateFormat::STANDARD.write_parts(&mut text, y, m, d),
            DateTimeParserError::Unwritable { reason: reason }
        );
        assert!(!DateFormat::STANDARD.is_writable_parts(y, m, d));
    }
    for ((h, m, s, n, o, u), reason) in [
        ((24, 0, 0, 0, 0, false), RangeError::Hour),
        ((0, 60, 0, 0, 0, false), RangeError::Minute),
        ((0, 0, 60, 0, 0, false), RangeError::Second),
        ((0, 0, 0, 1_000_000_000, 0, false), RangeError::Nanosecond),
        ((0, 0, 0, 0, 1440, false), RangeError::OffsetMinutes),
        ((0, 0, 0, 0, 60, true), RangeError::UnknownOffset),
    ] {
        refused!(
            TimeFormat::STANDARD.write_parts(&mut octets, h, m, s, n, o, u),
            DateTimeParserError::Unwritable { reason: reason }
        );
        assert!(!TimeFormat::STANDARD.is_writable_parts(h, m, s, n, o, u));
        refused!(
            DateTimeFormat::STANDARD.write_parts(&mut text, 2026, 1, 1, h, m, s, n, o, u),
            DateTimeParserError::Unwritable { reason: reason }
        );
        assert!(!DateTimeFormat::STANDARD.is_writable_parts(2026, 1, 1, h, m, s, n, o, u));
    }
    // The date's parts are judged before the time's.
    refused!(
        DateTimeFormat::STANDARD.write_parts(&mut text, 2026, 2, 30, 24, 0, 0, 0, 0, false),
        DateTimeParserError::Unwritable {
            reason: RangeError::Day,
        }
    );
    refused!(
        DurationFormat::STANDARD.write_parts(&mut octets, i64::MIN),
        SpanParserError::Unwritable {
            reason: RangeError::Magnitude,
        }
    );
    assert!(!DurationFormat::STANDARD.is_writable_parts(i64::MIN));
    // Parts that make a value the options refuse are refused for the option.
    refused!(
        year.write_parts(&mut text, 2025, 2, 28),
        DateTimeParserError::Bound {
            constraint: Constraint::Min,
            bound: DateTimeBound::Date(start),
        }
    );
    let negative = PeriodFormat::builder()
        .exclusive_max(Period::from_months(0))
        .build()
        .unwrap();
    refused!(
        negative.write_parts(&mut octets, 0),
        SpanParserError::Bound {
            constraint: Constraint::ExclusiveMax,
            bound: SpanBound::Period(Period::from_months(0)),
        }
    );
    refused!(
        DurationFormat::STANDARD.write_str(&mut text, "PT1H1H"),
        SpanParserError::Syntax {
            reason: SpanReason::Order,
            index: 5,
        }
    );
    assert_eq!(text, "kept");
    assert_eq!(octets, b"kept");
}

/// A year past 9999 is the writer's reason, judged before every option: a bound, a run of
/// fraction digits, or all of them (a date's and a date-time's formats take no length), as the
/// hub's `writing-options.writer-reason.3` and `.4` state. The suite cannot ask those two, since
/// the port declares `YEAR`, for a `Date` holds no year past 9999; the write by parts can, and is
/// held here.
#[test]
fn a_year_past_9999_is_refused_before_the_options_are_judged() {
    let day = date("2026-01-01");
    let dates = [
        DateFormat::builder().max(day).build().unwrap(),
        DateFormat::builder().exclusive_max(day).build().unwrap(),
        DateFormat::builder().min(day).build().unwrap(),
        DateFormat::builder().exclusive_min(day).build().unwrap(),
        DateFormat::builder()
            .exclusive_min(day)
            .max(date("2027-01-01"))
            .build()
            .unwrap(),
    ];
    for format in dates {
        let mut text = String::from("kept");
        refused!(
            format.write_parts(&mut text, 10_000, 1, 1),
            DateTimeParserError::Unwritable {
                reason: RangeError::Year,
            }
        );
        assert_eq!(text, "kept");
        assert!(!format.is_writable_parts(10_000, 1, 1), "{format:?}");
    }
    let instant = moment("2026-01-01T00:00:00Z");
    let date_times = [
        DateTimeFormat::builder().max(instant).build().unwrap(),
        DateTimeFormat::builder()
            .exclusive_max(instant)
            .build()
            .unwrap(),
        DateTimeFormat::builder().min(instant).build().unwrap(),
        DateTimeFormat::builder()
            .exclusive_min(instant)
            .build()
            .unwrap(),
        DateTimeFormat::builder()
            .fraction_digits(0)
            .build()
            .unwrap(),
        DateTimeFormat::builder()
            .exclusive_min(instant)
            .max(moment("2027-01-01T00:00:00Z"))
            .fraction_digits(0)
            .build()
            .unwrap(),
    ];
    for format in date_times {
        // The case's parts, and a nanosecond that a run of no fraction digits refuses.
        for nanosecond in [0, 1] {
            let mut octets = b"kept".to_vec();
            refused!(
                format.write_parts(&mut octets, 10_000, 1, 1, 0, 0, 0, nanosecond, 0, false),
                DateTimeParserError::Unwritable {
                    reason: RangeError::Year,
                }
            );
            assert_eq!(octets, b"kept");
            assert!(
                !format.is_writable_parts(10_000, 1, 1, 0, 0, 0, nanosecond, 0, false),
                "{format:?}"
            );
        }
    }
}

/// The magnitude of a duration is the writer's reason, judged before the lengths and every
/// option, as the hub's `writing-options.writer-reason.1` states of a count past 2^63 - 1
/// nanoseconds under a `max_length` of 5. An `i64` cannot hold that count, so the port declares
/// `MAGNITUDE`; it holds -2^63, which is past the range too, and the hub's contract asks a port's
/// own tests to write it: here, under a `max_length` its text would break, a `min_length` it would
/// not reach, and every option of the format.
#[test]
fn the_magnitude_is_judged_before_the_lengths() {
    for format in [
        DurationFormat::builder().max_length(5).build().unwrap(),
        DurationFormat::builder().min_length(30).build().unwrap(),
        DurationFormat::builder()
            .min_length(30)
            .max_length(40)
            .fraction_digits(0)
            .multiple_of(duration("PT1M"))
            .max(duration("PT0S"))
            .build()
            .unwrap(),
    ] {
        let mut text = String::from("kept");
        refused!(
            format.write_parts(&mut text, i64::MIN),
            SpanParserError::Unwritable {
                reason: RangeError::Magnitude,
            }
        );
        assert_eq!(text, "kept");
        assert!(!format.is_writable_parts(i64::MIN), "{format:?}");
    }
}

/// A write is held to the length of the one text it would append, which a read of another
/// spelling of the value need not be: the write rule's exception.
#[test]
fn a_write_is_held_to_the_length_of_its_own_spelling() {
    let three = DurationFormat::builder().max_length(3).build().unwrap();
    let day = three.read("P1D").unwrap();
    let mut text = String::new();
    refused!(
        three.write(&mut text, day),
        SpanParserError::Length {
            constraint: Constraint::MaxLength,
            count: 5,
            bound: 3,
        }
    );
    assert!(!three.is_writable(day));
    assert!(!three.is_writable_parts(day.nanoseconds()));
    // The length is judged before the options on the value, as a read judges it first.
    let bounded = DurationFormat::builder()
        .max_length(3)
        .max(duration("PT0S"))
        .fraction_digits(0)
        .build()
        .unwrap();
    refused!(
        bounded.write(&mut text, day),
        SpanParserError::Length {
            constraint: Constraint::MaxLength,
            count: 5,
            bound: 3,
        }
    );
    refused!(
        bounded.write(&mut text, duration("PT1S")),
        SpanParserError::Length {
            constraint: Constraint::MaxLength,
            count: 4,
            bound: 3,
        }
    );
    refused!(
        DurationFormat::builder()
            .max_length(4)
            .max(duration("PT0S"))
            .build()
            .unwrap()
            .write(&mut text, duration("PT1S")),
        SpanParserError::Bound {
            constraint: Constraint::Max,
            bound: SpanBound::Duration(duration("PT0S")),
        }
    );
    // The text as given is written, as it is read.
    three.write_str(&mut text, "P1D").unwrap();
    assert_eq!(text, "P1D");
    // A `min_length` is judged first, and of the spelling too.
    let long = PeriodFormat::builder()
        .min_length(5)
        .max_length(5)
        .build()
        .unwrap();
    let year = long.read("P012M").unwrap();
    refused!(
        long.write(&mut text, year),
        SpanParserError::Length {
            constraint: Constraint::MinLength,
            count: 3,
            bound: 5,
        }
    );
    assert!(long.is_writable(Period::from_months(18)));
    assert_eq!(text, "P1D");
}

/// The write rule: a value that a format reads, it writes, to a text that its read gives back as
/// an equal value; and a value that it refuses, its write refuses with the same error. It holds
/// over random values and random options, the length of a span apart.
#[test]
fn a_value_read_is_written_and_read_back_as_the_same_value() {
    let mut random = Random(0x5EED_DA7E);
    let mut written = 0;
    for _ in 0..20_000 {
        let reading = random.one_of(&[ZReading::Rfc9557, ZReading::Rfc3339]);
        let digits = random.below(11) as u64;
        // A time and a date-time of random fields, under random options.
        let any = random.below(1_000_000_000) as u32;
        let fraction = random.one_of(&[0, 500_000_000, 123_000_000, 1, any]);
        let t = OffsetTime::new(
            random.below(24) as u8,
            random.below(60) as u8,
            random.below(60) as u8,
            fraction,
            random.below(2879) as i16 - 1439,
            false,
        )
        .unwrap();
        let t = if t.offset_minutes() == 0 && random.below(2) == 0 {
            OffsetTime::new(t.hour(), t.minute(), t.second(), t.nanosecond(), 0, true).unwrap()
        } else {
            t
        };
        let d = loop {
            let day = Date::new(
                random.below(10_000) as u16,
                random.below(12) as u8 + 1,
                random.below(31) as u8 + 1,
            );
            if let Ok(day) = day {
                break day;
            }
        };
        let dt = OffsetDateTime::new(d, t);
        let bound = OffsetDateTime::new(
            Date::new(5000, 6, 15).unwrap(),
            OffsetTime::new(12, 0, 0, 0, 0, false).unwrap(),
        );
        let mut times = TimeFormat::builder().z_reading(reading);
        let mut moments = DateTimeFormat::builder().z_reading(reading);
        if digits <= 9 {
            times = times.fraction_digits(digits);
            moments = moments.fraction_digits(digits);
        }
        if random.below(2) == 0 {
            moments = moments.max(bound);
            times = times.min(bound.time());
        }
        let (times, moments) = (times.build().unwrap(), moments.build().unwrap());
        let plain_times = TimeFormat::builder().z_reading(reading).build().unwrap();
        let plain_moments = DateTimeFormat::builder()
            .z_reading(reading)
            .build()
            .unwrap();
        written += usize::from(rule(
            times,
            t,
            TimeFormat::read,
            TimeFormat::write,
            plain_times,
        ));
        written += usize::from(rule(
            moments,
            dt,
            DateTimeFormat::read,
            DateTimeFormat::write,
            plain_moments,
        ));
        let dates = DateFormat::builder()
            .exclusive_max(bound.date())
            .build()
            .unwrap();
        written += usize::from(rule(
            dates,
            d,
            DateFormat::read,
            DateFormat::write,
            DateFormat::STANDARD,
        ));
        // A duration and a period of random counts, held to the greatest length so that the
        // spelling is never refused for it.
        let count = match random.below(3) {
            0 => random.next() as i64,
            1 => (random.next() % 100_000_000_000) as i64 - 50_000_000_000,
            _ => (random.below(1000) as i64 - 500) * 1_000_000_000,
        };
        let Ok(span) = Duration::from_nanoseconds(count) else {
            continue;
        };
        let mut spans = DurationFormat::builder().max_length(512);
        if digits <= 9 {
            spans = spans.fraction_digits(digits);
        }
        if random.below(2) == 0 {
            spans = spans.multiple_of(duration("PT1M"));
        }
        let spans = spans.build().unwrap();
        let wide = DurationFormat::builder().max_length(512).build().unwrap();
        written += usize::from(rule(
            spans,
            span,
            DurationFormat::read,
            DurationFormat::write,
            wide,
        ));
        let months = Period::from_months(random.next() as i32);
        let periods = PeriodFormat::builder()
            .max_length(512)
            .min(Period::from_months(-1_000_000))
            .build()
            .unwrap();
        written += usize::from(rule(
            periods,
            months,
            PeriodFormat::read,
            PeriodFormat::write,
            PeriodFormat::STANDARD,
        ));
    }
    // Some of each kind were written and some refused.
    assert!(written > 40_000 && written < 100_000, "{written}");
}

/// The write rule for one value: a write of it appends the text that a format of no option on the
/// value writes, and that text reads back as it, or the write is refused with the error that this
/// format's read of that text gives.
fn rule<F, V, E>(
    format: F,
    value: V,
    read: fn(&F, &str) -> Result<V, E>,
    write: fn(&F, &mut String, V) -> Result<(), E>,
    plain: F,
) -> bool
where
    V: Copy + PartialEq + core::fmt::Debug,
    E: PartialEq + core::fmt::Debug,
{
    let mut spelt = String::new();
    write(&plain, &mut spelt, value).unwrap();
    let mut text = String::new();
    match write(&format, &mut text, value) {
        Ok(()) => {
            assert_eq!(text, spelt);
            assert_eq!(read(&format, &text), Ok(value), "{text}");
            true
        }
        Err(error) => {
            assert_eq!(text, "");
            assert_eq!(read(&format, &spelt), Err(error), "{spelt}");
            false
        }
    }
}

/// What a format refuses to read, it refuses to write, with the same error: each refusal of an
/// option, by a read of a text and a write of its value.
#[test]
fn a_write_is_refused_with_the_error_of_the_read() {
    let thirds = DateTimeFormat::builder()
        .fraction_digits(3)
        .z_reading(ZReading::Rfc3339)
        .exclusive_min(moment("2026-01-01T00:00:00Z"))
        .build()
        .unwrap();
    let rfc3339 = DateTimeFormat::builder()
        .z_reading(ZReading::Rfc3339)
        .build()
        .unwrap();
    for text in [
        "2026-01-01T00:00:00.0001Z",
        "2026-01-01T00:00:00Z",
        "2026-01-01T10:00:00+10:00",
        "2025-12-31T23:59:59.999-00:00",
        "2026-01-01T00:00:00.001Z",
    ] {
        let value = rfc3339.read(text).unwrap();
        let mut sink = String::new();
        assert_eq!(
            thirds.write(&mut sink, value),
            thirds.read(text).map(|_| ()),
            "{text}"
        );
    }
    let spans = DurationFormat::builder()
        .min(duration("-PT1H"))
        .exclusive_max(duration("PT1H"))
        .fraction_digits(0)
        .multiple_of(duration("PT15M"))
        .build()
        .unwrap();
    for text in ["-PT1H0.5S", "-PT2H", "PT1H", "PT14M", "PT45M", "-PT0S"] {
        let value = DurationFormat::STANDARD.read(text).unwrap();
        let mut sink = String::new();
        assert_eq!(
            spans.write(&mut sink, value),
            spans.read(text).map(|_| ()),
            "{text}"
        );
    }
}

/// A caller's own error is made at the call, from the library's error and the text it holds.
#[test]
fn a_callers_own_error_holds_its_own_text() {
    #[derive(Debug, PartialEq)]
    struct FieldError {
        field: &'static str,
        text: String,
        error: SpanParserError,
    }
    impl core::fmt::Display for FieldError {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            write!(
                f,
                "{}: {:?} is refused: {}",
                self.field, self.text, self.error
            )
        }
    }
    static TIMEOUT: DurationFormat = match DurationFormat::builder().max_length(8).build() {
        Ok(format) => format,
        Err(_) => panic!("options that admit something"),
    };
    let read = |field: &'static str, text: &str| {
        TIMEOUT.read(text).map_err(|error| FieldError {
            field,
            text: text.to_owned(),
            error,
        })
    };
    let error = read("timeout", "PT0000001S").unwrap_err();
    assert_eq!(
        error.to_string(),
        "timeout: \"PT0000001S\" is refused: the text is 10 code points, longer than max_length, 8"
    );
    assert_eq!(read("timeout", "PT5M"), Ok(duration("PT5M")));
}

/// A format is a plain value: built again from its accessors, it is equal; the standard one is the
/// default; a `static` holds one and threads share it.
#[test]
fn a_format_is_built_again_from_its_accessors_and_shared() {
    let spans = DurationFormat::builder()
        .min_length(2)
        .fraction_digits(3)
        .min(duration("-PT1H"))
        .exclusive_max(duration("PT1H"))
        .multiple_of(duration("PT0.5S"))
        .build()
        .unwrap();
    assert_eq!(spans.min_length(), 2);
    assert_eq!(spans.max_length(), 64);
    assert_eq!(spans.fraction_digits(), Some(3));
    assert_eq!(spans.multiple_of(), Some(duration("PT0.5S")));
    assert_eq!(spans.exclusive_min(), None);
    let mut again = DurationFormat::builder()
        .min_length(spans.min_length())
        .max_length(spans.max_length());
    if let Some(digits) = spans.fraction_digits() {
        again = again.fraction_digits(digits);
    }
    if let Some(min) = spans.min() {
        again = again.min(min);
    }
    if let Some(max) = spans.exclusive_max() {
        again = again.exclusive_max(max);
    }
    if let Some(step) = spans.multiple_of() {
        again = again.multiple_of(step);
    }
    assert_eq!(again.build(), Ok(spans));
    let times = TimeFormat::builder()
        .z_reading(ZReading::Rfc3339)
        .max(time("12:00:00Z"))
        .build()
        .unwrap();
    assert_eq!(times.z_reading(), ZReading::Rfc3339);
    assert_eq!(times.max(), Some(time("12:00:00Z")));
    assert_eq!(times.fraction_digits(), None);
    let rebuilt = TimeFormat::builder()
        .z_reading(times.z_reading())
        .max(times.max().unwrap())
        .build();
    assert_eq!(rebuilt, Ok(times));
    assert_eq!(TimeFormat::STANDARD.z_reading(), ZReading::Rfc9557);
    assert_eq!(PeriodFormat::STANDARD.max_length(), 64);
    assert_eq!(PeriodFormat::STANDARD.min_length(), 0);
    assert_eq!(PeriodFormat::STANDARD.multiple_of(), None);
    assert_eq!(DateFormat::STANDARD.min(), None);
    // A format is shared between threads as it is.
    static SHARED: PeriodFormat = match PeriodFormat::builder().max_length(10).build() {
        Ok(format) => format,
        Err(_) => panic!("options that admit something"),
    };
    let answers: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = ["P1Y", "P12345678901M", "-P2M", "P"]
            .into_iter()
            .map(|text| scope.spawn(move || SHARED.try_read_i32(text)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(answers, [Some(12), None, Some(-2), None]);
}
