//! The messages of the refusals, whole, and what they hold of the text, which is nothing.

use ltr8_datetime::{
    Date, DateFormat, DateTimeFormat, DateTimeParserError, DateTimeReason, Duration,
    DurationFormat, Limit, Period, PeriodFormat, RangeError, SpanParserError, SpanReason,
    TimeFormat,
};

fn read_date_time(text: &str) -> DateTimeParserError {
    DateTimeFormat::STANDARD.read(text).unwrap_err()
}

fn read_span(text: &str) -> SpanParserError {
    DurationFormat::STANDARD.read(text).unwrap_err()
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
        DateFormat::STANDARD
            .read("2026-01-01x")
            .unwrap_err()
            .to_string(),
        "a character after the form is complete, at byte 10"
    );
    assert_eq!(
        TimeFormat::STANDARD
            .read("10:00:00x")
            .unwrap_err()
            .to_string(),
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
    let months = PeriodFormat::STANDARD.read("P2147483648M").unwrap_err();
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
    let months = PeriodFormat::STANDARD.read("-P2147483649M").unwrap_err();
    assert!(matches!(
        months,
        SpanParserError::Limit {
            limit: Limit::MonthsRange,
            bound: -2_147_483_648,
            index: 2,
            ..
        }
    ));
    let magnitude = DurationFormat::STANDARD
        .read("PT9223372036.854775808S")
        .unwrap_err();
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
    let fraction = DurationFormat::STANDARD
        .read("PT0.0123456789S")
        .unwrap_err();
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
    let fraction = DateTimeFormat::STANDARD
        .read("2026-01-01T10:00:00.0123456789Z")
        .unwrap_err();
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
        PeriodFormat::STANDARD.read("P1D").unwrap_err().to_string(),
        "a component that the format does not hold, at byte 2"
    );
}

#[test]
fn a_refusal_of_an_option_names_it_and_holds_no_value() {
    let one = Duration::from_nanoseconds(1_000_000_000).unwrap();
    let every = [
        (
            DurationFormat::builder()
                .min_length(20)
                .build()
                .unwrap()
                .read("PT5S")
                .err(),
            "the text is 4 code points, shorter than min_length, 20",
            "Length { constraint: MinLength, count: 4, bound: 20 }",
        ),
        (
            // A count of one is in the singular.
            PeriodFormat::builder()
                .min_length(2)
                .build()
                .unwrap()
                .read("P")
                .err(),
            "the text is 1 code point, shorter than min_length, 2",
            "Length { constraint: MinLength, count: 1, bound: 2 }",
        ),
        (
            DurationFormat::STANDARD.read(&"0".repeat(65)).err(),
            "the text is 65 code points, longer than max_length, 64",
            "Length { constraint: MaxLength, count: 65, bound: 64 }",
        ),
        (
            DurationFormat::builder()
                .fraction_digits(0)
                .build()
                .unwrap()
                .read("PT5.5S")
                .err(),
            "the fraction has more places than fraction_digits, 0",
            "FractionDigits { bound: 0 }",
        ),
        (
            DurationFormat::builder()
                .min(one)
                .build()
                .unwrap()
                .read("PT0S")
                .err(),
            "the value is before min, PT1S",
            "Bound { constraint: Min, bound: Duration(Duration { nanoseconds: 1000000000 }) }",
        ),
        (
            DurationFormat::builder()
                .exclusive_min(one)
                .build()
                .unwrap()
                .read("PT1S")
                .err(),
            "the value is not after exclusive_min, PT1S",
            "Bound { constraint: ExclusiveMin, bound: Duration(Duration { nanoseconds: 1000000000 }) }",
        ),
        (
            DurationFormat::builder()
                .max(one)
                .build()
                .unwrap()
                .read("PT2S")
                .err(),
            "the value is after max, PT1S",
            "Bound { constraint: Max, bound: Duration(Duration { nanoseconds: 1000000000 }) }",
        ),
        (
            DurationFormat::builder()
                .exclusive_max(one)
                .build()
                .unwrap()
                .read("PT1S")
                .err(),
            "the value is not before exclusive_max, PT1S",
            "Bound { constraint: ExclusiveMax, bound: Duration(Duration { nanoseconds: 1000000000 }) }",
        ),
        (
            DurationFormat::builder()
                .multiple_of(one)
                .build()
                .unwrap()
                .read("PT1.5S")
                .err(),
            "the value is no multiple of multiple_of, PT1S",
            "Bound { constraint: MultipleOf, bound: Duration(Duration { nanoseconds: 1000000000 }) }",
        ),
        (
            PeriodFormat::builder()
                .max(Period::from_months(12))
                .build()
                .unwrap()
                .read("P2Y")
                .err(),
            "the value is after max, P1Y",
            "Bound { constraint: Max, bound: Period(Period { months: 12 }) }",
        ),
        (
            DurationFormat::STANDARD
                .write_parts(&mut String::new(), i64::MIN)
                .err(),
            "parts that make no value, and have no text: a duration past 2^63 - 1 nanoseconds",
            "Unwritable { reason: Magnitude }",
        ),
    ];
    for (answer, message, debug) in every {
        let error = answer.unwrap();
        assert_eq!(error.to_string(), message);
        assert_eq!(format!("{error:?}"), debug);
    }
    let date = DateFormat::builder()
        .min(Date::new(2026, 1, 1).unwrap())
        .build()
        .unwrap();
    let error = date.read("2025-01-01").unwrap_err();
    assert_eq!(error.to_string(), "the value is before min, 2026-01-01");
    assert_eq!(
        format!("{error:?}"),
        "Bound { constraint: Min, bound: Date(Date { year: 2026, month: 1, day: 1 }) }"
    );
    assert!(!format!("{error:?}{error}").contains("2025"));
    let time = TimeFormat::builder().fraction_digits(3).build().unwrap();
    let error = time.read("10:00:00.0001Z").unwrap_err();
    assert_eq!(
        error.to_string(),
        "the fraction has more places than fraction_digits, 3"
    );
    let error = DateFormat::STANDARD
        .write_parts(&mut String::new(), 2026, 2, 29)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "parts that make no value, and have no text: a day that the month does not have"
    );
    assert_eq!(format!("{error:?}"), "Unwritable { reason: Day }");
    let error = DateTimeFormat::builder()
        .max(
            DateTimeFormat::STANDARD
                .read("2026-01-01T00:00:00Z")
                .unwrap(),
        )
        .build()
        .unwrap()
        .read("2026-06-01T00:00:00+10:00")
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "the value is after max, 2026-01-01T00:00:00Z"
    );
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
        let error = DateTimeFormat::STANDARD.read(&text).unwrap_err();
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
        let error = DurationFormat::STANDARD.read(&text).unwrap_err();
        let shown = format!("{error} {error:?}");
        assert!(!shown.contains("S3CR3T"), "{shown}");
    }
    // A range that starts past 0 is counted from where it starts.
    let larger = "xxxxx2026-0\u{e9}-01";
    let error = DateFormat::STANDARD.read(&larger[5..]).unwrap_err();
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
    let limited = DurationFormat::builder()
        .min_length(40)
        .max_length(50)
        .build()
        .unwrap();
    let period = PeriodFormat::builder().min_length(3).build().unwrap();
    let mut shown = Vec::new();
    for text in octets {
        shown.push(format!(
            "{0} {0:?}",
            DurationFormat::STANDARD.read(text).unwrap_err()
        ));
        shown.push(format!(
            "{0} {0:?}",
            PeriodFormat::STANDARD.read(text).unwrap_err()
        ));
        shown.push(format!("{0} {0:?}", limited.read(text).unwrap_err()));
        shown.push(format!("{0} {0:?}", period.read(text).unwrap_err()));
        shown.push(format!(
            "{0} {0:?}",
            DateFormat::STANDARD.read(text).unwrap_err()
        ));
        shown.push(format!(
            "{0} {0:?}",
            TimeFormat::STANDARD.read(text).unwrap_err()
        ));
        shown.push(format!(
            "{0} {0:?}",
            DateTimeFormat::STANDARD.read(text).unwrap_err()
        ));
    }
    shown.push(format!(
        "{0} {0:?}",
        DurationFormat::STANDARD.read("\u{e9}").unwrap_err()
    ));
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
        DateFormat::builder()
            .min(Date::new(2026, 1, 1).unwrap())
            .exclusive_min(Date::new(2026, 1, 1).unwrap())
            .build()
            .unwrap_err(),
    );
}
