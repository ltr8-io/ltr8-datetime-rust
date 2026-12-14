//! The length limits at their sizes: 64 octets of UTF-8 by default and 512 at the upper bound, for
//! a duration and a period, each and one more, through every read, and a text of any size. A date,
//! a time and a date-time have none. The suite holds these texts too.

use ltr8_datetime::{
    Constraint, Date, Duration, DurationParser, OffsetDateTime, OffsetTime, Period, PeriodParser,
    SpanError, SpanReason,
};

fn syntax(error: &SpanError) -> (SpanReason, usize) {
    match error {
        SpanError::Syntax { reason, index, .. } => (*reason, *index),
        other => panic!("{other:?} is no refusal of the syntax"),
    }
}

fn constraint(error: &SpanError) -> Constraint {
    match error {
        SpanError::Constraint { constraint, .. } => *constraint,
        other => panic!("{other:?} is no refusal of an option"),
    }
}

/// A duration of exactly this many octets, of leading zeros.
fn duration_of(length: usize) -> String {
    assert!(length >= 4);
    format!("PT{}5S", "0".repeat(length - 4))
}

fn period_of(length: usize) -> String {
    assert!(length >= 3);
    format!("P{}5M", "0".repeat(length - 3))
}

/// Every read the default has, answered for a text, as a duration.
fn durations(text: &[u8]) -> Vec<Result<Duration, SpanError>> {
    let mut larger = b"P;T".to_vec();
    larger.extend(text);
    larger.extend(b"\\;");
    let mut answers = vec![
        Duration::parse(text),
        Duration::parse(&larger[3..3 + text.len()]),
        DurationParser::ANY.parse(text),
    ];
    if let Ok(text) = std::str::from_utf8(text) {
        answers.push(Duration::parse(text));
        answers.push(Duration::parse(&text.to_owned()));
        answers.push(text.parse());
    }
    answers
}

fn periods(text: &[u8]) -> Vec<Result<Period, SpanError>> {
    let mut larger = b"P;T".to_vec();
    larger.extend(text);
    larger.extend(b"\\;");
    let mut answers = vec![
        Period::parse(text),
        Period::parse(&larger[3..3 + text.len()]),
        PeriodParser::ANY.parse(text),
    ];
    if let Ok(text) = std::str::from_utf8(text) {
        answers.push(Period::parse(text));
        answers.push(Period::parse(&text.to_owned()));
        answers.push(text.parse());
    }
    answers
}

#[test]
fn a_duration_or_a_period_of_64_octets_is_read_and_one_more_is_refused() {
    for answer in durations(duration_of(64).as_bytes()) {
        assert_eq!(answer.unwrap().nanoseconds(), 5_000_000_000);
    }
    for answer in durations(duration_of(65).as_bytes()) {
        assert_eq!(constraint(&answer.unwrap_err()), Constraint::MaxLength);
    }
    for answer in periods(period_of(64).as_bytes()) {
        assert_eq!(answer.unwrap().months(), 5);
    }
    for answer in periods(period_of(65).as_bytes()) {
        assert_eq!(constraint(&answer.unwrap_err()), Constraint::MaxLength);
    }
    assert!(Duration::is_valid(&duration_of(64)) && !Duration::is_valid(&duration_of(65)));
    assert!(Period::is_valid(&period_of(64)) && !Period::is_valid(&period_of(65)));
    // The sign counts, and so does every part of a text of several.
    let signed = format!("-PT{}5S", "0".repeat(59));
    assert_eq!(signed.len(), 64);
    assert_eq!(
        Duration::parse(&signed).unwrap().nanoseconds(),
        -5_000_000_000
    );
    assert_eq!(
        constraint(&Duration::parse(&format!("{signed}\u{0}")).unwrap_err()),
        Constraint::MaxLength
    );
    let parts = format!(
        "P{}1DT{}1H{}1M{}1S",
        "0".repeat(10),
        "0".repeat(10),
        "0".repeat(10),
        "0".repeat(10)
    );
    assert!(parts.len() < 64);
    assert!(Duration::is_valid(&parts));
}

/// A character is its octets, and a text of ASCII's length is refused for its form and not its
/// length where it is as long as the limit.
#[test]
fn a_character_counts_the_octets_of_its_utf_8() {
    // 63 zeros and a character of two octets are 65 octets and 64 characters.
    let two = format!("PT{}\u{e9}", "0".repeat(61));
    assert_eq!(two.chars().count(), 64);
    assert_eq!(two.len(), 65);
    assert_eq!(
        constraint(&Duration::parse(&two).unwrap_err()),
        Constraint::MaxLength
    );
    // The same with 60 zeros is 64 octets, and is refused for its form where the character
    // stands.
    let two = format!("PT{}\u{e9}", "0".repeat(60));
    assert_eq!(two.len(), 64);
    assert_eq!(
        syntax(&Duration::parse(&two).unwrap_err()),
        (SpanReason::Designator, 62)
    );
    // A character of three octets and one of four, put where the text is 64 octets.
    for (character, octets) in [("\u{20ac}", 3), ("\u{1F600}", 4)] {
        let text = format!("PT{}{character}", "0".repeat(62 - octets));
        assert_eq!(text.len(), 64);
        assert_eq!(
            syntax(&Duration::parse(&text).unwrap_err()),
            (SpanReason::Designator, 64 - octets)
        );
        let more = format!("{text}0");
        assert_eq!(
            constraint(&Duration::parse(&more).unwrap_err()),
            Constraint::MaxLength
        );
    }
    // A lone octet that continues nothing is 64 octets with the 61 zeros.
    let octets = [b"PT".to_vec(), vec![b'0'; 61], vec![0x80]].concat();
    assert_eq!(octets.len(), 64);
    assert_eq!(
        syntax(&Duration::parse(&octets).unwrap_err()),
        (SpanReason::Designator, 63)
    );
    let more = [octets, vec![b'0']].concat();
    assert_eq!(
        constraint(&Duration::parse(&more).unwrap_err()),
        Constraint::MaxLength
    );
}

/// A parser at its upper bound reads the text of that length, and refuses one more.
#[test]
fn the_upper_bound_is_read_and_one_more_is_refused() {
    let duration = DurationParser::builder().max_length(512).build().unwrap();
    assert_eq!(
        duration.parse(&duration_of(512)).unwrap().nanoseconds(),
        5_000_000_000
    );
    assert_eq!(
        constraint(&duration.parse(&duration_of(513)).unwrap_err()),
        Constraint::MaxLength
    );
    assert!(!duration.is_valid(&duration_of(513)));
    assert!(
        !Duration::is_valid(&duration_of(512)),
        "the default refuses the first"
    );
    let period = PeriodParser::builder().max_length(512).build().unwrap();
    assert_eq!(period.parse(&period_of(512)).unwrap().months(), 5);
    assert_eq!(
        constraint(&period.parse(&period_of(513)).unwrap_err()),
        Constraint::MaxLength
    );
    // Between the two, a limit given is the one that holds.
    let middle = DurationParser::builder().max_length(100).build().unwrap();
    assert!(middle.is_valid(&duration_of(100)) && !middle.is_valid(&duration_of(101)));
    let small = PeriodParser::builder().max_length(3).build().unwrap();
    assert!(small.is_valid("P5M") && !small.is_valid("P05M"));
    // The longest value the library reads has a text of 27 octets, and a text of the limit is one
    // led by zeros: the largest, at the upper bound, is read in full.
    let largest = format!("PT{}9223372036.854775807S", "0".repeat(512 - 23));
    assert_eq!(largest.len(), 512);
    assert_eq!(duration.parse(&largest).unwrap().nanoseconds(), i64::MAX);
    let months = format!("P{}2147483647M", "0".repeat(512 - 12));
    assert_eq!(months.len(), 512);
    assert_eq!(period.parse(&months).unwrap().months(), i32::MAX);
}

/// A `min_length` admits a text of that length and refuses one of fewer octets.
#[test]
fn a_text_shorter_than_min_length_is_refused_and_one_as_long_is_read() {
    let parser = DurationParser::builder().min_length(5).build().unwrap();
    assert!(parser.parse("PT10S").is_ok() && parser.is_valid("PT10S"));
    assert!(parser.parse("PT100S").is_ok());
    for short in ["PT1S", "P1D", "", "P", "PT"] {
        assert_eq!(
            constraint(&parser.parse(short).unwrap_err()),
            Constraint::MinLength,
            "{short:?}"
        );
        assert!(!parser.is_valid(short));
    }
    // A character counts its octets: two of two are four, and refused for what they are at five.
    let short = DurationParser::builder().min_length(5).build().unwrap();
    assert_eq!(
        constraint(&short.parse("\u{e9}\u{e9}").unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(
        syntax(&short.parse("\u{e9}\u{e9}x").unwrap_err()),
        (SpanReason::Designator, 0)
    );
    let zero = DurationParser::builder().min_length(0).build().unwrap();
    assert_eq!(syntax(&zero.parse("").unwrap_err()), (SpanReason::End, 0));
    let period = PeriodParser::builder().min_length(4).build().unwrap();
    assert_eq!(
        constraint(&period.parse("P1M").unwrap_err()),
        Constraint::MinLength
    );
    assert!(period.parse("P10M").is_ok());
}

/// The length is refused whatever else is wrong, so a text that is no span at all is refused for
/// its length first, and the first of `min_length` and `max_length` that is broken is named.
#[test]
fn the_length_is_refused_whatever_else_is_wrong() {
    let long = "*".repeat(65);
    assert_eq!(
        constraint(&Duration::parse(&long).unwrap_err()),
        Constraint::MaxLength
    );
    assert_eq!(
        constraint(&Period::parse(&long).unwrap_err()),
        Constraint::MaxLength
    );
    let parser = DurationParser::builder()
        .min_length(5)
        .max_length(8)
        .build()
        .unwrap();
    assert_eq!(
        constraint(&parser.parse("*").unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(
        constraint(&parser.parse("*********").unwrap_err()),
        Constraint::MaxLength
    );
    assert_eq!(
        constraint(&parser.parse("\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}").unwrap_err()),
        Constraint::MaxLength
    );
    assert_eq!(
        constraint(&parser.parse(&[0xFF; 9]).unwrap_err()),
        Constraint::MaxLength
    );
    // Within the length, the syntax comes before the options on the value.
    let bounded = DurationParser::builder()
        .max_length(8)
        .max(Duration::from_nanoseconds(1).unwrap())
        .build()
        .unwrap();
    assert_eq!(
        syntax(&bounded.parse("PT1X").unwrap_err()),
        (SpanReason::Designator, 3)
    );
    assert_eq!(
        constraint(&bounded.parse("PT1S").unwrap_err()),
        Constraint::Max
    );
}

/// A range of a larger text is held to its own length and not the larger one's.
#[test]
fn a_range_is_held_to_its_own_length() {
    let larger = format!("{}{}", "x".repeat(2000), duration_of(64));
    let range = &larger.as_bytes()[2000..];
    assert!(Duration::parse(range).is_ok());
    let range = &larger.as_bytes()[1999..];
    assert_eq!(
        constraint(&Duration::parse(range).unwrap_err()),
        Constraint::MaxLength
    );
    // An index counts from the range's start.
    let range = &b"zzzzzPT1\xFFS"[5..];
    assert_eq!(
        syntax(&Duration::parse(range).unwrap_err()),
        (SpanReason::Designator, 3)
    );
    let range = &b"zzzzzP1YM1"[5..9];
    assert_eq!(
        syntax(&Period::parse(range).unwrap_err()),
        (SpanReason::Digit, 3)
    );
    // What stands after the range is never read.
    let range = &b"P1Y\xFF\xFF"[..3];
    assert_eq!(Period::parse(range).unwrap().months(), 12);
}

/// A text of 1 GiB is refused for its size alone: it is made of zeros that no read touches, and
/// the refusal is the one a 65 octet text gets.
#[test]
fn a_text_of_any_size_is_refused_for_its_size_alone() {
    let text = vec![0u8; 1 << 30];
    assert_eq!(
        constraint(&Duration::parse(&text).unwrap_err()),
        Constraint::MaxLength
    );
    assert_eq!(
        constraint(&Period::parse(&text).unwrap_err()),
        Constraint::MaxLength
    );
    assert!(!Duration::is_valid(&text) && !Period::is_valid(&text));
    let parser = DurationParser::builder().max_length(512).build().unwrap();
    assert_eq!(
        constraint(&parser.parse(&text).unwrap_err()),
        Constraint::MaxLength
    );
    let parser = PeriodParser::builder().max_length(512).build().unwrap();
    assert_eq!(
        constraint(&parser.parse(&text).unwrap_err()),
        Constraint::MaxLength
    );
}

/// A date, a time and a date-time have no length to judge: their form is shorter than any limit
/// and a longer text is refused for its form at the character past it.
#[test]
fn a_date_a_time_and_a_date_time_are_judged_by_their_form() {
    let long = format!("2026-01-01{}", "0".repeat(10_000));
    assert!(Date::parse(&long).is_err());
    assert!(OffsetDateTime::parse(&long).is_err());
    assert!(OffsetTime::parse(&long).is_err());
    let text = [
        b"2026-01-01T10:00:00.".to_vec(),
        vec![b'0'; 100_000],
        b"Z".to_vec(),
    ]
    .concat();
    assert!(OffsetDateTime::parse(&text).is_err());
    let time = [b"10:00:00.".to_vec(), vec![b'0'; 100_000], b"Z".to_vec()].concat();
    match OffsetTime::parse(&time) {
        Err(ltr8_datetime::DateTimeError::Syntax { reason, index, .. }) => {
            assert_eq!(
                (reason, index),
                (ltr8_datetime::DateTimeReason::FractionLength, 18)
            );
        }
        other => panic!("{other:?}"),
    }
}
