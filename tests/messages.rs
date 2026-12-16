//! The messages of the refusals, whole, and what they hold of the text, which is nothing.

use ltr8_datetime::{
    Constraint, Date, DateParser, DateTimeParserError, DateTimeReason, Duration, DurationParser,
    Limit, OffsetDateTime, OffsetTime, Period, PeriodParser, RangeError, SpanParserError,
    SpanReason,
};

fn read_date_time(text: &str) -> DateTimeParserError {
    OffsetDateTime::parse(text).unwrap_err()
}

fn read_span(text: &str) -> SpanParserError {
    Duration::parse(text).unwrap_err()
}

#[test]
fn a_refusal_of_a_date_or_time_says_what_and_where() {
    let table = [
        (
            "2026-0x-01",
            DateTimeReason::Digit,
            "no digit where one belongs, at byte 6",
        ),
        (
            "2026x01-01",
            DateTimeReason::Separator,
            "not the separator that belongs here, at byte 4",
        ),
        (
            "2026-01-01T10:00:00x",
            DateTimeReason::Offset,
            "neither a fraction nor an offset where one belongs, at byte 19",
        ),
        (
            "2026-01-01T10:00",
            DateTimeReason::End,
            "the text ends where the form goes on, at byte 16",
        ),
        (
            "2026-01-01T10:00:00Zx",
            DateTimeReason::Trailing,
            "a character after the form is complete, at byte 20",
        ),
        (
            "2026-13-01T10:00:00Z",
            DateTimeReason::Month,
            "a month outside 01 to 12, at byte 5",
        ),
        (
            "2026-02-30T10:00:00Z",
            DateTimeReason::Day,
            "a day that the month does not have, at byte 8",
        ),
        (
            "2026-01-01T24:00:00Z",
            DateTimeReason::Hour,
            "an hour past 23, at byte 11",
        ),
        (
            "2026-01-01T10:60:00Z",
            DateTimeReason::Minute,
            "a minute past 59, at byte 14",
        ),
        (
            "2026-01-01T10:00:61Z",
            DateTimeReason::Second,
            "a second past 60, at byte 17",
        ),
        (
            "2026-01-01T10:00:60Z",
            DateTimeReason::LeapSecond,
            "a second of 60, which is refused, at byte 17",
        ),
        (
            "2026-01-01T10:00:00+24:00",
            DateTimeReason::OffsetHour,
            "an offset hour past 23, at byte 20",
        ),
        (
            "2026-01-01T10:00:00+10:60",
            DateTimeReason::OffsetMinute,
            "an offset minute past 59, at byte 23",
        ),
    ];
    for (text, reason, message) in table {
        let error = read_date_time(text);
        let DateTimeParserError::Syntax { reason: found, .. } = error else {
            panic!("{error:?}")
        };
        assert_eq!(found, reason, "{text}");
        assert_eq!(error.to_string(), message, "{text}");
        assert_eq!(format!("{error}"), message);
        // A debug form is of the reason and the index, and has no text of the read.
        let debug = format!("{error:?}");
        assert!(debug.starts_with("Syntax {"), "{debug}");
        assert!(!debug.contains(text), "{debug}");
    }
    assert_eq!(
        Date::parse("2026-01-01x").unwrap_err().to_string(),
        "a character after the form is complete, at byte 10"
    );
    assert_eq!(
        OffsetTime::parse("10:00:00x").unwrap_err().to_string(),
        "neither a fraction nor an offset where one belongs, at byte 8"
    );
}

#[test]
fn a_refusal_of_a_span_says_what_and_where() {
    let table = [
        (
            "PT1x",
            SpanReason::Designator,
            "no designator where one belongs, at byte 3",
        ),
        (
            "P-1D",
            SpanReason::Digit,
            "no digit where one belongs, at byte 1",
        ),
        (
            "PT1M1H",
            SpanReason::Order,
            "a designator out of order or repeated, at byte 5",
        ),
        ("PT", SpanReason::Empty, "no component, at byte 2"),
        (
            "P1",
            SpanReason::End,
            "the text ends where the form goes on, at byte 2",
        ),
        (
            "P1WX",
            SpanReason::Trailing,
            "a character after the form is complete, at byte 3",
        ),
    ];
    for (text, reason, message) in table {
        let error = read_span(text);
        let SpanParserError::Syntax { reason: found, .. } = error else {
            panic!("{error:?}")
        };
        assert_eq!(found, reason, "{text}");
        assert_eq!(error.to_string(), message, "{text}");
        let debug = format!("{error:?}");
        assert!(!debug.contains(text), "{debug}");
    }
    let months = Period::parse("P2147483648M").unwrap_err();
    assert!(matches!(
        months,
        SpanParserError::Limit {
            limit: Limit::MonthsRange,
            bound: 2_147_483_647,
            index: 1,
            ..
        }
    ));
    assert_eq!(
        months.to_string(),
        "a period past 32 bits of months, at byte 1"
    );
    let months = Period::parse("-P2147483649M").unwrap_err();
    assert!(matches!(
        months,
        SpanParserError::Limit {
            limit: Limit::MonthsRange,
            bound: -2_147_483_648,
            index: 2,
            ..
        }
    ));
    let magnitude = Duration::parse("PT9223372036.854775808S").unwrap_err();
    assert!(matches!(
        magnitude,
        SpanParserError::Limit {
            limit: Limit::Magnitude,
            bound: i64::MAX,
            index: 2,
            ..
        }
    ));
    assert_eq!(
        magnitude.to_string(),
        "a duration past 2^63 - 1 nanoseconds, at byte 2"
    );
    let fraction = Duration::parse("PT0.0123456789S").unwrap_err();
    assert!(matches!(
        fraction,
        SpanParserError::Limit {
            limit: Limit::FractionLength,
            bound: 9,
            index: 13,
            ..
        }
    ));
    assert_eq!(
        fraction.to_string(),
        "a fraction of more than nine digits, at byte 13"
    );
    let fraction = OffsetDateTime::parse("2026-01-01T10:00:00.0123456789Z").unwrap_err();
    assert!(matches!(
        fraction,
        DateTimeParserError::Limit {
            limit: Limit::FractionLength,
            bound: 9,
            index: 29,
            ..
        }
    ));
    assert_eq!(
        format!("{fraction:?}"),
        "Limit { limit: FractionLength, bound: 9, index: 29 }"
    );
    assert_eq!(
        Period::parse("P1D").unwrap_err().to_string(),
        "a component that the format does not hold, at byte 2"
    );
}

#[test]
fn a_refusal_of_an_option_names_it_and_holds_no_value() {
    let table = [
        (
            Constraint::MinLength,
            "the text is shorter than min_length, counted in code points",
        ),
        (
            Constraint::MaxLength,
            "the text is longer than max_length, counted in code points",
        ),
        (
            Constraint::FractionDigits,
            "the fraction has more places than fraction_digits",
        ),
        (Constraint::Min, "the value is before min"),
        (
            Constraint::ExclusiveMin,
            "the value is not after exclusive_min",
        ),
        (Constraint::Max, "the value is after max"),
        (
            Constraint::ExclusiveMax,
            "the value is not before exclusive_max",
        ),
        (
            Constraint::MultipleOf,
            "the value is no multiple of multiple_of",
        ),
    ];
    let one = Duration::from_nanoseconds(1_000_000_000).unwrap();
    let every = [
        DurationParser::builder()
            .min_length(20)
            .build()
            .unwrap()
            .parse("PT5S"),
        DurationParser::ANY.parse(&"0".repeat(65)),
        DurationParser::builder()
            .fraction_digits(0)
            .build()
            .unwrap()
            .parse("PT5.5S"),
        DurationParser::builder()
            .min(one)
            .build()
            .unwrap()
            .parse("PT0S"),
        DurationParser::builder()
            .exclusive_min(one)
            .build()
            .unwrap()
            .parse("PT1S"),
        DurationParser::builder()
            .max(one)
            .build()
            .unwrap()
            .parse("PT2S"),
        DurationParser::builder()
            .exclusive_max(one)
            .build()
            .unwrap()
            .parse("PT1S"),
        DurationParser::builder()
            .multiple_of(one)
            .build()
            .unwrap()
            .parse("PT1.5S"),
    ];
    for ((constraint, message), answer) in table.into_iter().zip(every) {
        let error = answer.unwrap_err();
        let SpanParserError::Constraint {
            constraint: found,
            bound,
            ..
        } = error
        else {
            panic!("{error:?}")
        };
        assert_eq!(found, constraint);
        assert_eq!(error.to_string(), message);
        assert_eq!(
            format!("{error:?}"),
            format!("Constraint {{ constraint: {constraint:?}, bound: {bound:?} }}")
        );
    }
    let date = DateParser::builder()
        .min(Date::new(2026, 1, 1).unwrap())
        .build()
        .unwrap();
    let error = date.parse("2025-01-01").unwrap_err();
    assert_eq!(error.to_string(), "the value is before min");
    assert_eq!(
        format!("{error:?}"),
        "Constraint { constraint: Min, bound: None }"
    );
    assert!(!format!("{error:?}{error}").contains("2025"));
}

/// Where a refusal is made of a text that is a range of a larger one, its message holds the index
/// from the range's start and nothing of either.
#[test]
fn a_refusal_holds_nothing_of_a_text_whatever_it_is() {
    let secret = "S3CR3T-\u{e9}\u{20ac}";
    for text in [
        format!("2026-01-01T10:00:00Z{secret}"),
        format!("{secret}2026-01-01"),
        format!("2026-01-01T10:00:00.{secret}Z"),
    ] {
        let error = OffsetDateTime::parse(&text).unwrap_err();
        let shown = format!("{error} {error:?}");
        assert!(
            !shown.contains("S3CR3T") && !shown.contains('\u{e9}'),
            "{shown}"
        );
        assert!(!shown.contains("2026"), "{shown}");
    }
    for text in [
        format!("P1Y{secret}"),
        format!("PT{secret}"),
        format!("-{secret}"),
    ] {
        let error = Duration::parse(&text).unwrap_err();
        let shown = format!("{error} {error:?}");
        assert!(!shown.contains("S3CR3T"), "{shown}");
    }
    // A range that starts past 0 is counted from where it starts.
    let larger = "xxxxx2026-0\u{e9}-01";
    let error = Date::parse(&larger[5..]).unwrap_err();
    assert_eq!(error.to_string(), "no digit where one belongs, at byte 6");
}

/// A refusal of a length, of a character beyond ASCII and of octets that are no UTF-8 holds no
/// character of the text, and names none by its code point: its message and its debug form are
/// ASCII, and say the reason, an index or an option, and no `U+`.
#[test]
fn a_refusal_for_a_length_or_a_character_holds_no_character_and_names_none() {
    let wide = "\u{e9}\u{20ac}\u{1F600}".repeat(30);
    let octets: Vec<&[u8]> = vec![
        wide.as_bytes(),
        b"PT\xff\xfe",
        b"PT\xe2\x82",
        b"P\xed\xa0\x80",
        &[0xff; 70],
    ];
    let limited = DurationParser::builder()
        .min_length(40)
        .max_length(50)
        .build()
        .unwrap();
    let period = PeriodParser::builder().min_length(3).build().unwrap();
    let mut shown = Vec::new();
    for text in octets {
        shown.push(format!("{0} {0:?}", Duration::parse(text).unwrap_err()));
        shown.push(format!("{0} {0:?}", Period::parse(text).unwrap_err()));
        shown.push(format!("{0} {0:?}", limited.parse(text).unwrap_err()));
        shown.push(format!("{0} {0:?}", period.parse(text).unwrap_err()));
        shown.push(format!("{0} {0:?}", Date::parse(text).unwrap_err()));
        shown.push(format!("{0} {0:?}", OffsetTime::parse(text).unwrap_err()));
        shown.push(format!(
            "{0} {0:?}",
            OffsetDateTime::parse(text).unwrap_err()
        ));
    }
    shown.push(format!("{0} {0:?}", Duration::parse("\u{e9}").unwrap_err()));
    assert!(shown.len() > 30);
    for text in shown {
        assert!(text.is_ascii(), "{text}");
        assert!(
            !text.contains("U+") && !text.contains("\\x") && !text.contains("\\u"),
            "{text}"
        );
        // No octet of the text, written as hexadecimal, stands as a word of its own.
        for word in text.split(|c: char| !c.is_ascii_alphanumeric()) {
            assert!(
                ![
                    "ff", "FF", "fe", "FE", "e2", "E2", "82", "ed", "ED", "a0", "A0", "80"
                ]
                .contains(&word),
                "{text}"
            );
        }
    }
}

#[test]
fn a_value_out_of_range_says_which_field() {
    let table = [
        (RangeError::Year, "a year past 9999"),
        (RangeError::Month, "a month outside 1 to 12"),
        (RangeError::Day, "a day that the month does not have"),
        (RangeError::Hour, "an hour past 23"),
        (RangeError::Minute, "a minute past 59"),
        (RangeError::Second, "a second past 59"),
        (
            RangeError::Nanosecond,
            "a fraction of a second of a second or more",
        ),
        (
            RangeError::OffsetMinutes,
            "an offset past 23:59 either side of zero",
        ),
        (
            RangeError::UnknownOffset,
            "an unknown offset that is not zero",
        ),
        (
            RangeError::Magnitude,
            "a duration past 2^63 - 1 nanoseconds",
        ),
        (RangeError::Negative, "a negative duration"),
    ];
    for (error, message) in table {
        assert_eq!(error.to_string(), message);
        assert_eq!(format!("{error:?}"), format!("{error:?}"));
    }
    assert_eq!(format!("{:?}", RangeError::OffsetMinutes), "OffsetMinutes");
}

/// An error is an `Error`, with no cause and no source, that a `Box<dyn Error>` holds.
#[test]
fn each_error_is_an_error_without_a_source() {
    use std::error::Error;
    fn check<E: Error + Send + Sync + 'static>(error: E) {
        assert!(error.source().is_none());
        let boxed: Box<dyn Error + Send + Sync> = Box::new(error);
        assert!(!boxed.to_string().is_empty());
    }
    check(read_date_time("x"));
    check(read_span("x"));
    check(RangeError::Year);
    check(
        DateParser::builder()
            .min(Date::new(2026, 1, 1).unwrap())
            .exclusive_min(Date::new(2026, 1, 1).unwrap())
            .build()
            .unwrap_err(),
    );
}
