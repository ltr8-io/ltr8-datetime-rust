//! The options of the parsers: what each admits at its bound and either side, in what order they
//! are judged, which make no parser, and what a parser is as a value. The suite holds the same
//! with its cases.

use ltr8_datetime::{
    BuildError, Constraint, Date, DateParser, DateTimeParserError, Duration, DurationParser,
    OffsetDateTime, OffsetDateTimeParser, OffsetTime, OffsetTimeParser, Period, PeriodParser,
    SpanParserError,
};

fn date(text: &str) -> Date {
    Date::parse(text).unwrap()
}
fn time(text: &str) -> OffsetTime {
    OffsetTime::parse(text).unwrap()
}
fn date_time(text: &str) -> OffsetDateTime {
    OffsetDateTime::parse(text).unwrap()
}
fn duration(text: &str) -> Duration {
    Duration::parse(text).unwrap()
}
fn period(text: &str) -> Period {
    Period::parse(text).unwrap()
}

fn broken<V>(answer: Result<V, DateTimeParserError>) -> Option<Constraint> {
    match answer {
        Ok(_) => None,
        Err(DateTimeParserError::Constraint { constraint, .. }) => Some(constraint),
        Err(other) => panic!("{other:?} is no refusal of an option"),
    }
}

fn broken_span<V>(answer: Result<V, SpanParserError>) -> Option<Constraint> {
    match answer {
        Ok(_) => None,
        Err(SpanParserError::Constraint { constraint, .. }) => Some(constraint),
        Err(other) => panic!("{other:?} is no refusal of an option"),
    }
}

/// Each bound admits the bound and what is on its side, and refuses what is on the other.
#[test]
fn each_bound_is_judged_at_the_bound_and_either_side() {
    let min = DateParser::builder()
        .min(date("2026-01-01"))
        .build()
        .unwrap();
    let exclusive_min = DateParser::builder()
        .exclusive_min(date("2026-01-01"))
        .build()
        .unwrap();
    let max = DateParser::builder()
        .max(date("2026-12-31"))
        .build()
        .unwrap();
    let exclusive_max = DateParser::builder()
        .exclusive_max(date("2026-12-31"))
        .build()
        .unwrap();
    for (text, answers) in [
        (
            "2025-12-31",
            [
                Some(Constraint::Min),
                Some(Constraint::ExclusiveMin),
                None,
                None,
            ],
        ),
        (
            "2026-01-01",
            [None, Some(Constraint::ExclusiveMin), None, None],
        ),
        ("2026-01-02", [None, None, None, None]),
        ("2026-12-30", [None, None, None, None]),
        (
            "2026-12-31",
            [None, None, None, Some(Constraint::ExclusiveMax)],
        ),
        (
            "2027-01-01",
            [
                None,
                None,
                Some(Constraint::Max),
                Some(Constraint::ExclusiveMax),
            ],
        ),
    ] {
        let found = [
            broken(min.parse(text)),
            broken(exclusive_min.parse(text)),
            broken(max.parse(text)),
            broken(exclusive_max.parse(text)),
        ];
        assert_eq!(found, answers, "{text}");
        assert_eq!(min.is_valid(text), answers[0].is_none());
        // The judgement of a value is the read's, and is of the value alone.
        let value = date(text);
        assert_eq!(min.violation(&value), answers[0], "{text}");
        assert_eq!(exclusive_min.violation(&value), answers[1], "{text}");
        assert_eq!(max.violation(&value), answers[2], "{text}");
        assert_eq!(exclusive_max.violation(&value), answers[3], "{text}");
    }
}

/// A time is compared by its time of day at UTC, modulo a day, and not by the fields written.
#[test]
fn a_time_is_bound_by_its_time_of_day_at_utc() {
    let min = OffsetTimeParser::builder()
        .min(time("23:00:00Z"))
        .build()
        .unwrap();
    // 23:30 at UTC from an offset that carries it to the next day, and 22:59:59 that does not.
    assert_eq!(broken(min.parse("00:30:00+01:00")), None);
    assert_eq!(broken(min.parse("23:00:00Z")), None);
    assert_eq!(broken(min.parse("01:00:00+02:00")), None);
    assert_eq!(
        broken(min.parse("22:59:59.999999999Z")),
        Some(Constraint::Min)
    );
    assert_eq!(broken(min.parse("00:30:00Z")), Some(Constraint::Min));
    assert_eq!(broken(min.parse("23:00:00.000000001-00:00")), None);
    // An unknown offset is the offset 0, as a bound as well as a text.
    let unknown = OffsetTimeParser::builder()
        .min(time("09:00:00-00:00"))
        .build()
        .unwrap();
    assert_eq!(broken(unknown.parse("09:00:00Z")), None);
    assert_eq!(broken(unknown.parse("08:59:59Z")), Some(Constraint::Min));
    let exclusive = OffsetTimeParser::builder()
        .exclusive_min(time("09:00:00-00:00"))
        .build()
        .unwrap();
    assert_eq!(
        broken(exclusive.parse("09:00:00+00:00")),
        Some(Constraint::ExclusiveMin)
    );
    assert_eq!(
        broken(exclusive.parse("10:00:00+01:00")),
        Some(Constraint::ExclusiveMin)
    );
    assert_eq!(broken(exclusive.parse("09:00:00.000000001Z")), None);
    // The bounds of a time of day at its first and last nanosecond.
    let last = OffsetTimeParser::builder()
        .exclusive_min(time("23:59:59.999999999Z"))
        .build()
        .unwrap();
    assert!(!last.is_valid("00:00:00Z"));
    assert!(!last.is_valid("23:59:59.999999999Z"));
    assert!(!last.is_valid("00:59:59.999999999+01:00"));
    let first = OffsetTimeParser::builder()
        .max(time("00:00:00Z"))
        .build()
        .unwrap();
    assert!(first.is_valid("00:00:00Z") && first.is_valid("01:00:00+01:00"));
    assert!(!first.is_valid("00:00:00.000000001Z"));
}

/// A date-time is compared by its instant, over more than 64 bits of nanoseconds.
#[test]
fn a_date_time_is_bound_by_its_instant() {
    let parser = OffsetDateTimeParser::builder()
        .min(date_time("2026-01-01T00:00:00Z"))
        .exclusive_max(date_time("2026-01-02T00:00:00+10:00"))
        .build()
        .unwrap();
    assert_eq!(broken(parser.parse("2025-12-31T23:00:00-01:00")), None);
    assert_eq!(broken(parser.parse("2026-01-01T10:00:00+10:00")), None);
    assert_eq!(
        broken(parser.parse("2026-01-01T09:59:59.999999999+10:00")),
        Some(Constraint::Min)
    );
    assert_eq!(broken(parser.parse("2026-01-01T09:59:59.999999999Z")), None);
    assert_eq!(
        broken(parser.parse("2026-01-01T14:00:00Z")),
        Some(Constraint::ExclusiveMax)
    );
    assert_eq!(broken(parser.parse("2026-01-01T00:00:00-00:00")), None);
    // The whole range of years in one parser, and the instants that the offsets carry past it.
    let wide = OffsetDateTimeParser::builder()
        .min(date_time("0000-01-01T00:00:00Z"))
        .max(date_time("9999-12-31T23:59:59.999999999Z"))
        .build()
        .unwrap();
    assert!(wide.is_valid("0000-01-01T00:00:00Z"));
    assert!(wide.is_valid("9999-12-31T23:59:59.999999999Z"));
    assert_eq!(
        broken(wide.parse("0000-01-01T00:00:00+00:01")),
        Some(Constraint::Min)
    );
    assert_eq!(
        broken(wide.parse("0000-01-01T00:00:00+23:59")),
        Some(Constraint::Min)
    );
    assert_eq!(
        broken(wide.parse("9999-12-31T23:59:59.999999999-00:01")),
        Some(Constraint::Max)
    );
    assert_eq!(
        broken(wide.parse("9999-12-31T23:59:59.999999999-23:59")),
        Some(Constraint::Max)
    );
    assert!(wide.is_valid("0000-01-01T23:59:59+23:59"));
    assert!(wide.is_valid("9999-12-31T00:00:00-23:59"));
    assert!(wide.is_valid("1500-06-15T12:00:00Z") && wide.is_valid("2500-06-15T12:00:00Z"));
    // A bound at one end admits all of the other, which a comparison in 64 bits would not.
    let from = OffsetDateTimeParser::builder()
        .exclusive_min(date_time("0000-01-01T00:00:00Z"))
        .build()
        .unwrap();
    assert!(from.is_valid("9999-12-31T23:59:59.999999999Z"));
    assert!(!from.is_valid("0000-01-01T00:00:00Z"));
    let until = OffsetDateTimeParser::builder()
        .exclusive_max(date_time("9999-12-31T23:59:59.999999999Z"))
        .build()
        .unwrap();
    assert!(until.is_valid("0000-01-01T00:00:00Z"));
    assert!(!until.is_valid("9999-12-31T23:59:59.999999999Z"));
}

#[test]
fn a_duration_is_bound_by_its_signed_length_and_a_period_by_its_signed_months() {
    let parser = DurationParser::builder()
        .min(duration("-PT1H"))
        .exclusive_max(duration("PT1H"))
        .build()
        .unwrap();
    assert_eq!(broken_span(parser.parse("-PT1H")), None);
    assert_eq!(
        broken_span(parser.parse("-PT1H0.000000001S")),
        Some(Constraint::Min)
    );
    assert_eq!(broken_span(parser.parse("PT59M59.999999999S")), None);
    assert_eq!(
        broken_span(parser.parse("PT60M")),
        Some(Constraint::ExclusiveMax)
    );
    assert_eq!(
        broken_span(parser.parse("P1D")),
        Some(Constraint::ExclusiveMax)
    );
    assert_eq!(broken_span(parser.parse("-P1D")), Some(Constraint::Min));
    // At the edges of the range, either side of zero.
    let edge = DurationParser::builder()
        .exclusive_min(duration("-PT2562047H47M16.854775807S"))
        .exclusive_max(duration("PT2562047H47M16.854775807S"))
        .build()
        .unwrap();
    assert!(edge.is_valid("PT2562047H47M16.854775806S"));
    assert!(edge.is_valid("-PT2562047H47M16.854775806S"));
    assert_eq!(
        broken_span(edge.parse("PT2562047H47M16.854775807S")),
        Some(Constraint::ExclusiveMax)
    );
    assert_eq!(
        broken_span(edge.parse("-PT2562047H47M16.854775807S")),
        Some(Constraint::ExclusiveMin)
    );
    let months = PeriodParser::builder()
        .min(period("-P1Y"))
        .max(period("P1Y"))
        .build()
        .unwrap();
    assert_eq!(broken_span(months.parse("P12M")), None);
    assert_eq!(broken_span(months.parse("-P12M")), None);
    assert_eq!(broken_span(months.parse("P1Y1M")), Some(Constraint::Max));
    assert_eq!(broken_span(months.parse("-P1Y1M")), Some(Constraint::Min));
    let edge = PeriodParser::builder()
        .exclusive_max(period("P2147483647M"))
        .build()
        .unwrap();
    assert!(edge.is_valid("P2147483646M"));
    assert!(!edge.is_valid("P2147483647M"));
    let edge = PeriodParser::builder()
        .exclusive_min(period("-P2147483648M"))
        .build()
        .unwrap();
    assert!(edge.is_valid("-P2147483647M"));
    assert!(!edge.is_valid("-P2147483648M"));
}

#[test]
fn a_fraction_is_a_whole_number_of_the_places_given() {
    for places in 0..=9usize {
        let time_parser = OffsetTimeParser::builder()
            .fraction_digits(places as u8)
            .build()
            .unwrap();
        let date_time_parser = OffsetDateTimeParser::builder()
            .fraction_digits(places as u8)
            .build()
            .unwrap();
        let duration_parser = DurationParser::builder()
            .fraction_digits(places as u8)
            .build()
            .unwrap();
        // A fraction that needs `used` places, which is no more than the places given or is.
        for used in 0..=9usize {
            let digits = if used == 0 {
                "0".repeat(9)
            } else {
                format!("{}7{}", "0".repeat(used - 1), "0".repeat(9 - used))
            };
            let expected = if used <= places {
                None
            } else {
                Some(Constraint::FractionDigits)
            };
            let t = format!("10:00:00.{digits}Z");
            assert_eq!(broken(time_parser.parse(&t)), expected, "{t} at {places}");
            let dt = format!("2026-01-01T{t}");
            assert_eq!(
                broken(date_time_parser.parse(&dt)),
                expected,
                "{dt} at {places}"
            );
            let d = format!("PT5.{digits}S");
            assert_eq!(
                broken_span(duration_parser.parse(&d)),
                expected,
                "{d} at {places}"
            );
            let negative = format!("-PT5.{digits}S");
            assert_eq!(
                broken_span(duration_parser.parse(&negative)),
                expected,
                "{negative}"
            );
        }
    }
    // A time with no fraction is a whole number of any places, and so is a duration of whole
    // minutes.
    let none = OffsetTimeParser::builder()
        .fraction_digits(0)
        .build()
        .unwrap();
    assert!(none.is_valid("10:00:00Z") && !none.is_valid("10:00:00.000000001Z"));
    assert!(none.is_valid("10:00:00.000Z"));
    let nanos = DurationParser::builder()
        .fraction_digits(0)
        .build()
        .unwrap();
    assert!(nanos.is_valid("PT90M") && nanos.is_valid("-P3W") && !nanos.is_valid("PT0.5S"));
    assert!(!nanos.is_valid("-PT0.000000001S"));
    let nine = DurationParser::builder()
        .fraction_digits(9)
        .build()
        .unwrap();
    assert!(nine.is_valid("-PT0.000000001S"));
}

#[test]
fn a_duration_is_a_multiple_by_its_magnitude() {
    let five = DurationParser::builder()
        .multiple_of(duration("PT5S"))
        .build()
        .unwrap();
    for text in [
        "PT0S",
        "PT5S",
        "-PT5S",
        "PT10S",
        "-PT10S",
        "PT1M",
        "-PT1H",
        "PT1M5S",
        "PT5.000000000S",
    ] {
        assert_eq!(broken_span(five.parse(text)), None, "{text}");
    }
    for text in [
        "PT1S",
        "-PT1S",
        "PT6S",
        "-PT6S",
        "PT4.999999999S",
        "PT5.000000001S",
        "-PT0.000000001S",
    ] {
        assert_eq!(
            broken_span(five.parse(text)),
            Some(Constraint::MultipleOf),
            "{text}"
        );
    }
    // Of the most there is, and of one that is the whole of it.
    let most = duration("PT2562047H47M16.854775807S");
    let whole = DurationParser::builder().multiple_of(most).build().unwrap();
    assert!(whole.is_valid("PT0S") && whole.is_valid("-PT2562047H47M16.854775807S"));
    assert!(whole.is_valid("PT2562047H47M16.854775807S"));
    assert!(!whole.is_valid("PT2562047H47M16.854775806S"));
    let one = DurationParser::builder()
        .multiple_of(duration("PT0.000000001S"))
        .build()
        .unwrap();
    assert!(
        one.is_valid("PT2562047H47M16.854775807S") && one.is_valid("-PT2562047H47M16.854775807S")
    );
    let months = PeriodParser::builder()
        .multiple_of(period("P3M"))
        .build()
        .unwrap();
    for (text, fits) in [
        ("P0M", true),
        ("P3M", true),
        ("-P6M", true),
        ("P1Y", true),
        ("P4M", false),
        ("-P1M", false),
        ("P1Y1M", false),
    ] {
        assert_eq!(months.is_valid(text), fits, "{text}");
    }
    let all = PeriodParser::builder()
        .multiple_of(period("P2147483647M"))
        .build()
        .unwrap();
    assert!(all.is_valid("P2147483647M") && all.is_valid("-P2147483647M"));
    assert!(!all.is_valid("-P2147483648M"));
}

/// The options are judged in the order of the contract, and the first that is broken is named.
#[test]
fn the_first_option_that_is_broken_is_named() {
    let parser = DurationParser::builder()
        .fraction_digits(0)
        .min(duration("PT10S"))
        .max(duration("PT20S"))
        .multiple_of(duration("PT7S"))
        .build()
        .unwrap();
    assert_eq!(
        broken_span(parser.parse("PT5.5S")),
        Some(Constraint::FractionDigits)
    );
    assert_eq!(broken_span(parser.parse("PT5S")), Some(Constraint::Min));
    assert_eq!(broken_span(parser.parse("PT25S")), Some(Constraint::Max));
    assert_eq!(
        broken_span(parser.parse("PT15S")),
        Some(Constraint::MultipleOf)
    );
    assert_eq!(broken_span(parser.parse("PT14S")), None);
    let both = DurationParser::builder()
        .exclusive_min(duration("PT10S"))
        .exclusive_max(duration("PT20S"))
        .build()
        .unwrap();
    assert_eq!(
        broken_span(both.parse("PT10S")),
        Some(Constraint::ExclusiveMin)
    );
    assert_eq!(
        broken_span(both.parse("PT20S")),
        Some(Constraint::ExclusiveMax)
    );
    // A text that is not of the form is refused for that, before any option, and the length is
    // judged before either.
    let short = DurationParser::builder()
        .min(duration("PT10S"))
        .max_length(3)
        .build()
        .unwrap();
    assert!(matches!(
        short.parse("x"),
        Err(SpanParserError::Syntax { .. })
    ));
    assert_eq!(
        broken_span(short.parse("PT1S")),
        Some(Constraint::MaxLength)
    );
    assert!(matches!(
        short.parse(""),
        Err(SpanParserError::Syntax { .. })
    ));
}

/// Options that admit nothing make a parser that refuses every text, and not a refusal to build.
#[test]
fn options_that_admit_nothing_make_a_parser() {
    let none = PeriodParser::builder()
        .min(period("P1M"))
        .max(period("P2M"))
        .multiple_of(period("P3M"))
        .build()
        .unwrap();
    for text in ["P0M", "P1M", "P2M", "P3M", "P6M", "-P3M"] {
        assert!(!none.is_valid(text), "{text}");
    }
    let last = OffsetTimeParser::builder()
        .exclusive_min(time("23:59:59.999999999Z"))
        .build()
        .unwrap();
    for text in ["00:00:00Z", "12:00:00Z", "23:59:59.999999999Z", "23:59:59Z"] {
        assert!(!last.is_valid(text), "{text}");
    }
    let one = DateParser::builder()
        .min(date("2026-01-01"))
        .max(date("2026-01-01"))
        .build()
        .unwrap();
    assert!(
        one.is_valid("2026-01-01") && !one.is_valid("2026-01-02") && !one.is_valid("2025-12-31")
    );
}

/// Each way that options make no parser, and the message that says which.
#[test]
fn options_that_are_not_allowed_make_no_parser() {
    let d = date("2026-01-01");
    let later = date("2026-01-02");
    let message = |built: Result<DateParser, BuildError>| built.unwrap_err().to_string();
    assert_eq!(
        message(DateParser::builder().min(d).exclusive_min(d).build()),
        "min and exclusive_min are both set"
    );
    assert_eq!(
        message(DateParser::builder().max(d).exclusive_max(d).build()),
        "max and exclusive_max are both set"
    );
    let upper = "the lower bound is after the upper, or at it where either is exclusive";
    assert_eq!(
        message(DateParser::builder().min(later).max(d).build()),
        upper
    );
    assert_eq!(
        message(DateParser::builder().exclusive_min(later).max(d).build()),
        upper
    );
    assert_eq!(
        message(DateParser::builder().min(d).exclusive_max(d).build()),
        upper
    );
    assert_eq!(
        message(DateParser::builder().exclusive_min(d).max(d).build()),
        upper
    );
    assert_eq!(
        message(
            DateParser::builder()
                .exclusive_min(d)
                .exclusive_max(d)
                .build()
        ),
        upper
    );
    assert!(DateParser::builder().min(d).max(d).build().is_ok());
    assert!(
        DateParser::builder()
            .min(d)
            .exclusive_max(later)
            .build()
            .is_ok()
    );
    assert!(
        DateParser::builder()
            .exclusive_min(d)
            .max(later)
            .build()
            .is_ok()
    );
    // A time's bounds are of its time of day, so a later hour at the west of it can be earlier.
    let early = time("10:00:00+10:00");
    let late = time("10:00:00Z");
    assert!(
        OffsetTimeParser::builder()
            .min(early)
            .max(late)
            .build()
            .is_ok()
    );
    assert!(
        OffsetTimeParser::builder()
            .min(late)
            .max(early)
            .build()
            .is_err()
    );
    let level = OffsetTimeParser::builder()
        .min(time("10:00:00Z"))
        .max(time("11:00:00+01:00"));
    assert!(level.build().is_ok());
    let level = OffsetTimeParser::builder()
        .exclusive_min(time("10:00:00Z"))
        .max(time("11:00:00+01:00"));
    assert_eq!(level.build().unwrap_err().to_string(), upper);
    // A date-time's, of its instant.
    let a = date_time("2026-01-01T00:00:00Z");
    let b = date_time("2025-12-31T23:00:00-01:00");
    assert!(
        OffsetDateTimeParser::builder()
            .min(a)
            .max(b)
            .build()
            .is_ok()
    );
    assert_eq!(
        OffsetDateTimeParser::builder()
            .min(a)
            .exclusive_max(b)
            .build()
            .unwrap_err()
            .to_string(),
        upper
    );
    assert!(
        OffsetDateTimeParser::builder()
            .fraction_digits(9)
            .build()
            .is_ok()
    );
    assert_eq!(
        OffsetDateTimeParser::builder()
            .fraction_digits(10)
            .build()
            .unwrap_err()
            .to_string(),
        "fraction_digits is above 9"
    );
    assert_eq!(
        OffsetTimeParser::builder()
            .fraction_digits(255)
            .build()
            .unwrap_err()
            .to_string(),
        "fraction_digits is above 9"
    );
    assert_eq!(
        DurationParser::builder()
            .fraction_digits(10)
            .build()
            .unwrap_err()
            .to_string(),
        "fraction_digits is above 9"
    );
    for places in 0..=9 {
        assert!(
            OffsetTimeParser::builder()
                .fraction_digits(places)
                .build()
                .is_ok()
        );
    }
    // A step is above zero.
    let zero = "multiple_of is zero or negative";
    assert_eq!(
        DurationParser::builder()
            .multiple_of(duration("PT0S"))
            .build()
            .unwrap_err()
            .to_string(),
        zero
    );
    assert_eq!(
        DurationParser::builder()
            .multiple_of(duration("-PT1S"))
            .build()
            .unwrap_err()
            .to_string(),
        zero
    );
    assert_eq!(
        PeriodParser::builder()
            .multiple_of(period("P0M"))
            .build()
            .unwrap_err()
            .to_string(),
        zero
    );
    assert_eq!(
        PeriodParser::builder()
            .multiple_of(period("-P1M"))
            .build()
            .unwrap_err()
            .to_string(),
        zero
    );
    assert!(
        PeriodParser::builder()
            .multiple_of(period("P1M"))
            .build()
            .is_ok()
    );
    // The bounds of a span.
    assert_eq!(
        DurationParser::builder()
            .min(duration("PT2S"))
            .max(duration("PT1S"))
            .build()
            .unwrap_err()
            .to_string(),
        upper
    );
    assert_eq!(
        PeriodParser::builder()
            .min(period("P2M"))
            .max(period("P1M"))
            .build()
            .unwrap_err()
            .to_string(),
        upper
    );
}

/// A length of text is held to 1 to 512 and a least that is not above it.
#[test]
fn a_length_that_admits_no_text_makes_no_parser() {
    let zero = "max_length is 0, which admits no text";
    let above = "max_length is above 512, the most there is";
    let least = "min_length is above max_length";
    let duration = |builder: ltr8_datetime::DurationParserBuilder| builder.build();
    let period = |builder: ltr8_datetime::PeriodParserBuilder| builder.build();
    assert_eq!(
        duration(DurationParser::builder().max_length(0))
            .unwrap_err()
            .to_string(),
        zero
    );
    assert_eq!(
        period(PeriodParser::builder().max_length(0))
            .unwrap_err()
            .to_string(),
        zero
    );
    assert_eq!(
        duration(DurationParser::builder().max_length(513))
            .unwrap_err()
            .to_string(),
        above
    );
    assert_eq!(
        period(PeriodParser::builder().max_length(usize::MAX))
            .unwrap_err()
            .to_string(),
        above
    );
    assert_eq!(
        duration(DurationParser::builder().min_length(65))
            .unwrap_err()
            .to_string(),
        least
    );
    assert_eq!(
        period(PeriodParser::builder().min_length(usize::MAX))
            .unwrap_err()
            .to_string(),
        least
    );
    assert_eq!(
        duration(DurationParser::builder().min_length(5).max_length(4))
            .unwrap_err()
            .to_string(),
        least
    );
    // A length at its bounds, and `min_length` of 0, are parsers.
    for builder in [
        DurationParser::builder().max_length(1),
        DurationParser::builder().max_length(512),
        DurationParser::builder().min_length(0),
        DurationParser::builder().min_length(64),
        DurationParser::builder().min_length(512).max_length(512),
        DurationParser::builder().min_length(5).max_length(5),
    ] {
        assert!(builder.build().is_ok());
    }
    // `max_length` is judged before `min_length`, and both before the bounds.
    assert_eq!(
        DurationParser::builder()
            .max_length(0)
            .min_length(1)
            .build()
            .unwrap_err()
            .to_string(),
        zero
    );
    assert_eq!(
        DurationParser::builder()
            .max_length(0)
            .multiple_of(Duration::from_nanoseconds(0).unwrap())
            .build()
            .unwrap_err()
            .to_string(),
        zero
    );
    // A date, a time and a date-time have no length to set, and no setter for one.
}

/// A setter that is called twice keeps the second, and a parser is equal to one of the same
/// options.
#[test]
fn an_option_given_twice_keeps_the_second() {
    let parser = DateParser::builder()
        .min(date("2020-01-01"))
        .min(date("2026-01-01"))
        .max(date("2030-01-01"))
        .max(date("2026-12-31"))
        .build()
        .unwrap();
    assert!(!parser.is_valid("2025-12-31") && !parser.is_valid("2027-01-01"));
    assert!(parser.is_valid("2026-01-01") && parser.is_valid("2026-12-31"));
    assert_eq!(
        parser,
        DateParser::builder()
            .min(date("2026-01-01"))
            .max(date("2026-12-31"))
            .build()
            .unwrap()
    );
    let steps = DurationParser::builder()
        .multiple_of(duration("PT7S"))
        .multiple_of(duration("PT3S"))
        .fraction_digits(2)
        .fraction_digits(0)
        .min_length(70)
        .min_length(2)
        .max_length(1)
        .max_length(20)
        .build()
        .unwrap();
    assert!(steps.is_valid("PT3S") && !steps.is_valid("PT7S") && !steps.is_valid("PT3.5S"));
    assert_eq!(
        broken_span(steps.parse("PT3.5S")),
        Some(Constraint::FractionDigits)
    );
    assert!(steps.is_valid("PT3S"));
    assert!(!steps.is_valid("PT2562047H47M16S"));
    // Two parsers are equal where they were made of the same options. A bound that is written
    // another way and is the same value is the same option, and a maximum given as the default is
    // not an unset one.
    assert_eq!(
        OffsetTimeParser::builder().min(time("10:00:00Z")).build(),
        OffsetTimeParser::builder()
            .min(time("10:00:00-00:00"))
            .build()
    );
    // A known 0 is another value than the unknown offset, so another bound.
    assert_ne!(
        OffsetTimeParser::builder().min(time("10:00:00Z")).build(),
        OffsetTimeParser::builder()
            .min(time("10:00:00+00:00"))
            .build()
    );
    assert_ne!(
        OffsetTimeParser::builder().min(time("10:00:00Z")).build(),
        OffsetTimeParser::builder()
            .min(time("11:00:00+01:00"))
            .build()
    );
    assert_eq!(DurationParser::builder().build(), Ok(DurationParser::ANY));
    assert_ne!(
        DurationParser::builder().max_length(64).build().unwrap(),
        DurationParser::ANY
    );
    assert_ne!(
        OffsetTimeParser::builder()
            .min(time("10:00:00Z"))
            .build()
            .unwrap(),
        OffsetTimeParser::builder()
            .exclusive_min(time("10:00:00Z"))
            .build()
            .unwrap()
    );
}

/// The parsers are values that a `static` holds, each with every option it has.
#[test]
fn a_parser_and_a_builder_can_be_constants() {
    const START: Date = match Date::new(2026, 1, 1) {
        Ok(date) => date,
        Err(_) => panic!("a date"),
    };
    const NOON: OffsetTime = match OffsetTime::new(12, 0, 0, 0, 0, false) {
        Ok(time) => time,
        Err(_) => panic!("a time"),
    };
    const NOON_AND_A_SECOND: OffsetTime = match OffsetTime::new(12, 0, 1, 0, 0, false) {
        Ok(time) => time,
        Err(_) => panic!("a time"),
    };
    const MOMENT: OffsetDateTime = OffsetDateTime::new(START, NOON);
    const STEP: Duration = match Duration::from_nanoseconds(1_000_000_000) {
        Ok(duration) => duration,
        Err(_) => panic!("a duration"),
    };
    const YEAR: Period = Period::from_months(12);
    const YEAR_AND_A_DAY: Period = Period::from_months(25);
    const END: Date = match Date::new(2027, 1, 1) {
        Ok(date) => date,
        Err(_) => panic!("a date"),
    };
    static DATES: DateParser = match DateParser::builder().min(START).exclusive_max(END).build() {
        Ok(parser) => parser,
        Err(_) => panic!("options that admit something"),
    };
    static TIMES: OffsetTimeParser = match OffsetTimeParser::builder()
        .min(NOON)
        .exclusive_max(NOON_AND_A_SECOND)
        .fraction_digits(3)
        .build()
    {
        Ok(parser) => parser,
        Err(_) => panic!("options that admit something"),
    };
    static MOMENTS: OffsetDateTimeParser = match OffsetDateTimeParser::builder()
        .exclusive_min(MOMENT)
        .fraction_digits(6)
        .build()
    {
        Ok(parser) => parser,
        Err(_) => panic!("options that admit something"),
    };
    static DURATIONS: DurationParser = match DurationParser::builder()
        .min_length(1)
        .max_length(512)
        .fraction_digits(9)
        .min(STEP)
        .max(STEP)
        .multiple_of(STEP)
        .build()
    {
        Ok(parser) => parser,
        Err(_) => panic!("options that admit something"),
    };
    static PERIODS: PeriodParser = match PeriodParser::builder()
        .min_length(1)
        .max_length(512)
        .exclusive_min(YEAR)
        .exclusive_max(YEAR_AND_A_DAY)
        .multiple_of(YEAR)
        .build()
    {
        Ok(parser) => parser,
        Err(_) => panic!("options that admit something"),
    };
    const BUILDER: ltr8_datetime::DurationParserBuilder = DurationParser::builder().max_length(8);
    // Each static took each option that it was given.
    assert!(DATES.is_valid("2026-01-01") && DATES.is_valid("2026-12-31"));
    assert!(!DATES.is_valid("2025-12-31") && !DATES.is_valid("2027-01-01"));
    assert!(TIMES.is_valid("12:00:00Z") && TIMES.is_valid("12:00:00.123Z"));
    assert!(!TIMES.is_valid("12:00:00.1234Z") && !TIMES.is_valid("12:00:01Z"));
    assert!(!TIMES.is_valid("11:59:59.999Z"));
    assert!(MOMENTS.is_valid("2026-01-01T12:00:00.000001Z"));
    assert!(
        !MOMENTS.is_valid("2026-01-01T12:00:00Z")
            && !MOMENTS.is_valid("2026-01-01T12:00:00.0000001Z")
    );
    assert!(DURATIONS.is_valid("PT1S") && !DURATIONS.is_valid("PT2S"));
    assert!(PERIODS.is_valid("P24M") && !PERIODS.is_valid("P12M") && !PERIODS.is_valid("P25M"));
    assert!(BUILDER.build().unwrap().is_valid("PT1S"));
    assert!(BUILDER.build().unwrap().is_valid("PT100S"));
    assert!(!BUILDER.build().unwrap().is_valid("PT100000S"));
}
