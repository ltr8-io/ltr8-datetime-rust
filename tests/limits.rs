//! The length limits at their sizes: 64 code points by default and 512 at the upper bound, for
//! a duration and a period, each and one more, through every read, and a text of any size. A date,
//! a time and a date-time have none. The suite holds these texts too.

use ltr8_datetime::{
    Constraint, DateFormat, DateTimeFormat, Duration, DurationFormat, Period, PeriodFormat,
    SpanParserError, SpanReason, TimeFormat,
};

fn syntax(error: &SpanParserError) -> (SpanReason, usize) {
    match error {
        SpanParserError::Syntax { reason, index, .. } => (*reason, *index),
        other => panic!("{other:?} is no refusal of the syntax"),
    }
}

fn constraint(error: &SpanParserError) -> Constraint {
    match error {
        SpanParserError::Length { constraint, .. } => *constraint,
        other => panic!("{other:?} is no refusal of a length"),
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
fn durations(text: &[u8]) -> Vec<Result<Duration, SpanParserError>> {
    let mut larger = b"P;T".to_vec();
    larger.extend(text);
    larger.extend(b"\\;");
    let format = DurationFormat::STANDARD;
    let mut answers = vec![
        format.read(text),
        format.read(&larger[3..3 + text.len()]),
        format.read_value(text, |nanoseconds| {
            Duration::from_nanoseconds(nanoseconds).unwrap()
        }),
    ];
    assert_eq!(format.try_read(text), answers[0].ok());
    assert_eq!(format.is_valid(text), answers[0].is_ok());
    assert_eq!(
        format.read_str(text).map(str::as_bytes),
        answers[0].map(|_| text)
    );
    if let Ok(text) = std::str::from_utf8(text) {
        answers.push(DurationFormat::STANDARD.read(text));
        answers.push(DurationFormat::STANDARD.read(&text.to_owned()));
        answers.push(text.parse());
    }
    answers
}

fn periods(text: &[u8]) -> Vec<Result<Period, SpanParserError>> {
    let mut larger = b"P;T".to_vec();
    larger.extend(text);
    larger.extend(b"\\;");
    let format = PeriodFormat::STANDARD;
    let mut answers = vec![
        format.read(text),
        format.read(&larger[3..3 + text.len()]),
        format.read_value(text, Period::from_months),
    ];
    assert_eq!(format.try_read(text), answers[0].ok());
    assert_eq!(format.is_valid(text), answers[0].is_ok());
    assert_eq!(
        format.read_str(text).map(str::as_bytes),
        answers[0].map(|_| text)
    );
    if let Ok(text) = std::str::from_utf8(text) {
        answers.push(PeriodFormat::STANDARD.read(text));
        answers.push(PeriodFormat::STANDARD.read(&text.to_owned()));
        answers.push(text.parse());
    }
    answers
}

#[test]
fn a_duration_or_a_period_of_64_code_points_is_read_and_one_more_is_refused() {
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
    assert!(
        DurationFormat::STANDARD.is_valid(&duration_of(64))
            && !DurationFormat::STANDARD.is_valid(&duration_of(65))
    );
    assert!(
        PeriodFormat::STANDARD.is_valid(&period_of(64))
            && !PeriodFormat::STANDARD.is_valid(&period_of(65))
    );
    // The sign counts, and so does every part of a text of several.
    let signed = format!("-PT{}5S", "0".repeat(59));
    assert_eq!(signed.len(), 64);
    assert_eq!(
        DurationFormat::STANDARD
            .read(&signed)
            .unwrap()
            .nanoseconds(),
        -5_000_000_000
    );
    assert_eq!(
        constraint(
            &DurationFormat::STANDARD
                .read(&format!("{signed}\u{0}"))
                .unwrap_err()
        ),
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
    assert!(DurationFormat::STANDARD.is_valid(&parts));
}

/// A length is counted in code points: a character of one to four octets is one, and so is each
/// maximal subpart of octets that are no UTF-8. A text of 64 of them is refused for its form
/// where the first one stands, and one of 65 for its length. An index still counts octets.
#[test]
fn a_character_counts_one_code_point() {
    // (the character, its octets)
    for (character, octets) in [
        ("\u{e9}", 2),
        ("\u{20ac}", 3),
        ("\u{1F600}", 4),
        ("\u{10FFFF}", 4),
    ] {
        let text = format!("PT{}{character}", "0".repeat(61));
        assert_eq!(text.chars().count(), 64);
        assert_eq!(text.len(), 63 + octets);
        assert_eq!(
            syntax(&DurationFormat::STANDARD.read(&text).unwrap_err()),
            (SpanReason::Designator, 63),
            "{character}"
        );
        let over = format!("PT{}{character}", "0".repeat(62));
        assert_eq!(
            constraint(&DurationFormat::STANDARD.read(&over).unwrap_err()),
            Constraint::MaxLength,
            "{character}"
        );
        let period = format!("P{}{character}", "0".repeat(62));
        assert_eq!(
            syntax(&PeriodFormat::STANDARD.read(&period).unwrap_err()),
            (SpanReason::Designator, 63)
        );
        let over = format!("P{}{character}", "0".repeat(63));
        assert_eq!(
            constraint(&PeriodFormat::STANDARD.read(&over).unwrap_err()),
            Constraint::MaxLength
        );
        // Under the limit by one, and by the character alone: 63 of them are 63 code points.
        let many = character.repeat(63);
        assert_eq!(
            syntax(&DurationFormat::STANDARD.read(&many).unwrap_err()),
            (SpanReason::Designator, 0)
        );
        assert_eq!(
            syntax(
                &DurationFormat::STANDARD
                    .read(&character.repeat(64))
                    .unwrap_err()
            ),
            (SpanReason::Designator, 0)
        );
        assert_eq!(
            constraint(
                &DurationFormat::STANDARD
                    .read(&character.repeat(65))
                    .unwrap_err()
            ),
            Constraint::MaxLength
        );
    }
    // An octet that continues nothing is a code point.
    let lone = [b"PT".to_vec(), vec![b'0'; 61], vec![0x80]].concat();
    assert_eq!(lone.len(), 64);
    assert_eq!(
        syntax(&DurationFormat::STANDARD.read(&lone).unwrap_err()),
        (SpanReason::Designator, 63)
    );
    let more = [lone, vec![b'0']].concat();
    assert_eq!(
        constraint(&DurationFormat::STANDARD.read(&more).unwrap_err()),
        Constraint::MaxLength
    );
    // E2 82 is a truncated sequence, one maximal subpart: 64 with 61 zeros and "PT".
    let truncated = [b"PT".to_vec(), vec![b'0'; 61], vec![0xE2, 0x82]].concat();
    assert_eq!(truncated.len(), 65);
    assert_eq!(
        syntax(&DurationFormat::STANDARD.read(&truncated).unwrap_err()),
        (SpanReason::Designator, 63)
    );
    let more = [truncated, vec![b'0']].concat();
    assert_eq!(
        constraint(&DurationFormat::STANDARD.read(&more).unwrap_err()),
        Constraint::MaxLength
    );
    // ED A0 80, the octets of a surrogate, are three: 59 zeros make 64.
    let surrogate = [b"PT".to_vec(), vec![b'0'; 59], vec![0xED, 0xA0, 0x80]].concat();
    assert_eq!(
        syntax(&DurationFormat::STANDARD.read(&surrogate).unwrap_err()),
        (SpanReason::Designator, 61)
    );
    let more = [b"PT".to_vec(), vec![b'0'; 60], vec![0xED, 0xA0, 0x80]].concat();
    assert_eq!(
        constraint(&DurationFormat::STANDARD.read(&more).unwrap_err()),
        Constraint::MaxLength
    );
}

/// A format at its upper bound reads the text of that length, and refuses one more.
#[test]
fn the_upper_bound_is_read_and_one_more_is_refused() {
    let duration = DurationFormat::builder().max_length(512).build().unwrap();
    assert_eq!(
        duration.read(&duration_of(512)).unwrap().nanoseconds(),
        5_000_000_000
    );
    assert_eq!(
        constraint(&duration.read(&duration_of(513)).unwrap_err()),
        Constraint::MaxLength
    );
    assert!(!duration.is_valid(&duration_of(513)));
    assert!(
        !DurationFormat::STANDARD.is_valid(&duration_of(512)),
        "the default refuses the first"
    );
    let period = PeriodFormat::builder().max_length(512).build().unwrap();
    assert_eq!(period.read(&period_of(512)).unwrap().months(), 5);
    assert_eq!(
        constraint(&period.read(&period_of(513)).unwrap_err()),
        Constraint::MaxLength
    );
    // Between the two, a limit given is the one that holds.
    let middle = DurationFormat::builder().max_length(100).build().unwrap();
    assert!(middle.is_valid(&duration_of(100)) && !middle.is_valid(&duration_of(101)));
    let small = PeriodFormat::builder().max_length(3).build().unwrap();
    assert!(small.is_valid("P5M") && !small.is_valid("P05M"));
    // The longest value the library reads has a text of 27 octets, and a text of the limit is one
    // led by zeros: the largest, at the upper bound, is read in full.
    let largest = format!("PT{}9223372036.854775807S", "0".repeat(512 - 23));
    assert_eq!(largest.len(), 512);
    assert_eq!(duration.read(&largest).unwrap().nanoseconds(), i64::MAX);
    let months = format!("P{}2147483647M", "0".repeat(512 - 12));
    assert_eq!(months.len(), 512);
    assert_eq!(period.read(&months).unwrap().months(), i32::MAX);
}

/// A `min_length` admits a text of that length and refuses one of fewer code points.
#[test]
fn a_text_shorter_than_min_length_is_refused_and_one_as_long_is_read() {
    let format = DurationFormat::builder().min_length(5).build().unwrap();
    assert!(format.read("PT10S").is_ok() && format.is_valid("PT10S"));
    assert!(format.read("PT100S").is_ok());
    for short in ["PT1S", "P1D", "", "P", "PT"] {
        assert_eq!(
            constraint(&format.read(short).unwrap_err()),
            Constraint::MinLength,
            "{short:?}"
        );
        assert!(!format.is_valid(short));
    }
    // A character counts one: four of four octets are four, and refused for their length at five
    // where they are five.
    let short = DurationFormat::builder().min_length(5).build().unwrap();
    for character in ["\u{e9}", "\u{20ac}", "\u{1F600}"] {
        assert_eq!(
            constraint(&short.read(&character.repeat(4)).unwrap_err()),
            Constraint::MinLength
        );
        assert_eq!(
            syntax(&short.read(&character.repeat(5)).unwrap_err()),
            (SpanReason::Designator, 0)
        );
    }
    assert_eq!(
        constraint(&short.read(&[0xFF; 4]).unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(
        syntax(&short.read(&[0xFF; 5]).unwrap_err()),
        (SpanReason::Designator, 0)
    );
    let zero = DurationFormat::builder().min_length(0).build().unwrap();
    assert_eq!(syntax(&zero.read("").unwrap_err()), (SpanReason::End, 0));
    let period = PeriodFormat::builder().min_length(4).build().unwrap();
    assert_eq!(
        constraint(&period.read("P1M").unwrap_err()),
        Constraint::MinLength
    );
    assert!(period.read("P10M").is_ok());
}

/// The length is refused whatever else is wrong, so a text that is no span at all is refused for
/// its length first, and the first of `min_length` and `max_length` that is broken is named.
#[test]
fn the_length_is_refused_whatever_else_is_wrong() {
    let long = "*".repeat(65);
    assert_eq!(
        constraint(&DurationFormat::STANDARD.read(&long).unwrap_err()),
        Constraint::MaxLength
    );
    assert_eq!(
        constraint(&PeriodFormat::STANDARD.read(&long).unwrap_err()),
        Constraint::MaxLength
    );
    let format = DurationFormat::builder()
        .min_length(5)
        .max_length(8)
        .build()
        .unwrap();
    assert_eq!(
        constraint(&format.read("*").unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(
        constraint(&format.read("*********").unwrap_err()),
        Constraint::MaxLength
    );
    assert_eq!(
        constraint(&format.read(&"\u{1F600}".repeat(9)).unwrap_err()),
        Constraint::MaxLength
    );
    assert_eq!(
        syntax(&format.read(&"\u{1F600}".repeat(8)).unwrap_err()),
        (SpanReason::Designator, 0)
    );
    assert_eq!(
        constraint(&format.read(&[0xFF; 9]).unwrap_err()),
        Constraint::MaxLength
    );
    // Within the length, the syntax comes before the options on the value.
    let bounded = DurationFormat::builder()
        .max_length(8)
        .max(Duration::from_nanoseconds(1).unwrap())
        .build()
        .unwrap();
    assert_eq!(
        syntax(&bounded.read("PT1X").unwrap_err()),
        (SpanReason::Designator, 3)
    );
    assert!(matches!(
        bounded.read("PT1S"),
        Err(SpanParserError::Bound {
            constraint: Constraint::Max,
            ..
        })
    ));
}

/// A range of a larger text is held to its own length and not the larger one's.
#[test]
fn a_range_is_held_to_its_own_length() {
    let larger = format!("{}{}", "x".repeat(2000), duration_of(64));
    let range = &larger.as_bytes()[2000..];
    assert!(DurationFormat::STANDARD.read(range).is_ok());
    let range = &larger.as_bytes()[1999..];
    assert_eq!(
        constraint(&DurationFormat::STANDARD.read(range).unwrap_err()),
        Constraint::MaxLength
    );
    // An index counts from the range's start.
    let range = &b"zzzzzPT1\xFFS"[5..];
    assert_eq!(
        syntax(&DurationFormat::STANDARD.read(range).unwrap_err()),
        (SpanReason::Designator, 3)
    );
    let range = &b"zzzzzP1YM1"[5..9];
    assert_eq!(
        syntax(&PeriodFormat::STANDARD.read(range).unwrap_err()),
        (SpanReason::Digit, 3)
    );
    // What stands after the range is never read.
    let range = &b"P1Y\xFF\xFF"[..3];
    assert_eq!(PeriodFormat::STANDARD.read(range).unwrap().months(), 12);
}

/// A text of 1 GiB is refused for its size alone, by every read that makes no error: it is made of
/// zeros that no such read touches. That the text is not read in full is held by the time of the
/// refusal, the one place a test of this library reads a clock: the library's count of code points
/// runs about 0.3 ns an octet, so a read of the 1 GiB takes a tenth of a second at the least, and a
/// refusal from the length alone takes nanoseconds. The best of five refusals is held to 5 ms, a
/// margin of twenty over the count and of a million over the refusal, which no load of the machine
/// closes. A read that makes the error counts the text, for the error's count, and only then.
#[test]
fn a_text_of_any_size_is_refused_for_its_size_alone() {
    let text = vec![0u8; 1 << 30];
    let wide = DurationFormat::builder().max_length(512).build().unwrap();
    let periods = PeriodFormat::builder().max_length(512).build().unwrap();
    for refused in [
        (|text: &[u8]| DurationFormat::STANDARD.try_read(text).is_none()) as fn(&[u8]) -> bool,
        |text| !DurationFormat::STANDARD.is_valid(text),
        |text| DurationFormat::STANDARD.try_read_str(text).is_none(),
        |text| {
            DurationFormat::STANDARD
                .try_read_value(text, |_| ())
                .is_none()
        },
        |text| PeriodFormat::STANDARD.try_read(text).is_none(),
        |text| !PeriodFormat::STANDARD.is_valid(text),
        |text| {
            DurationFormat::builder()
                .max_length(512)
                .build()
                .unwrap()
                .try_read(text)
                .is_none()
        },
    ] {
        let best = (0..5)
            .map(|_| {
                let start = std::time::Instant::now();
                assert!(refused(&text));
                start.elapsed()
            })
            .min()
            .unwrap();
        assert!(
            best < std::time::Duration::from_millis(5),
            "a text of 1 GiB took {best:?} to refuse: it was read"
        );
    }
    for (error, bound) in [
        (DurationFormat::STANDARD.read(&text).unwrap_err(), 64),
        (PeriodFormat::STANDARD.read(&text).unwrap_err(), 64),
        (wide.read(&text).unwrap_err(), 512),
        (periods.read(&text).unwrap_err(), 512),
        (DurationFormat::STANDARD.read_str(&text).unwrap_err(), 64),
    ] {
        assert!(
            matches!(
                error,
                SpanParserError::Length {
                    constraint: Constraint::MaxLength,
                    count: 1_073_741_824,
                    bound: b,
                    ..
                } if b == bound
            ),
            "{error:?}"
        );
    }
}

/// A date, a time and a date-time have no length to judge: their form is shorter than any limit
/// and a longer text is refused for its form at the character past it.
#[test]
fn a_date_a_time_and_a_date_time_are_judged_by_their_form() {
    let long = format!("2026-01-01{}", "0".repeat(10_000));
    assert!(DateFormat::STANDARD.read(&long).is_err());
    assert!(DateTimeFormat::STANDARD.read(&long).is_err());
    assert!(TimeFormat::STANDARD.read(&long).is_err());
    let text = [
        b"2026-01-01T10:00:00.".to_vec(),
        vec![b'0'; 100_000],
        b"Z".to_vec(),
    ]
    .concat();
    assert!(DateTimeFormat::STANDARD.read(&text).is_err());
    let time = [b"10:00:00.".to_vec(), vec![b'0'; 100_000], b"Z".to_vec()].concat();
    match TimeFormat::STANDARD.read(&time) {
        Err(ltr8_datetime::DateTimeParserError::Limit {
            limit,
            bound,
            index,
            ..
        }) => {
            assert_eq!(
                (limit, bound, index),
                (ltr8_datetime::Limit::FractionLength, 9, 18)
            );
        }
        other => panic!("{other:?}"),
    }
}

/// A refusal's count and its index are compared in the hub's units exactly. The count of a length
/// is of code points: a character beyond U+FFFF is one, and so is each maximal subpart of octets
/// that are no UTF-8, `F0 9F 98` one and `ED A0 80` three. The index counts octets, from the start
/// of the text or range given; every character of the grammar is ASCII, so the first that is not
/// is where a text is refused, and the octets before it are as many as its code points.
#[test]
fn a_count_and_an_index_are_in_the_hubs_units() {
    fn length(error: SpanParserError) -> (Constraint, u64, u64) {
        match error {
            SpanParserError::Length {
                constraint,
                count,
                bound,
                ..
            } => (constraint, count, bound),
            other => panic!("{other:?} is no refusal of a length"),
        }
    }
    let five = DurationFormat::builder().max_length(5).build().unwrap();
    // P T 1, the character, F0 9F 98, FF, ED A0 80 and S: 3 + 1 + 1 + 1 + 3 + 1.
    let octets = b"PT1\xF0\x9F\x98\x80\xF0\x9F\x98\xFF\xED\xA0\x80S";
    let answer = (Constraint::MaxLength, 10, 5);
    assert_eq!(length(five.read(octets).unwrap_err()), answer);
    assert_eq!(length(five.read_str(octets).unwrap_err()), answer);
    assert_eq!(length(five.read_value(octets, |_| ()).unwrap_err()), answer);
    let text = "PT1\u{1F600}\u{10FFFF}S";
    assert_eq!(
        length(five.read(text).unwrap_err()),
        (Constraint::MaxLength, 6, 5)
    );
    let mut sink = String::from("kept");
    assert_eq!(
        length(five.write_str(&mut sink, text).unwrap_err()),
        (Constraint::MaxLength, 6, 5)
    );
    assert_eq!(sink, "kept");
    let long = PeriodFormat::builder().min_length(12).build().unwrap();
    assert_eq!(
        length(
            long.read(b"P\xF0\x9F\x98\x80\xFF\xED\xA0\x80M")
                .unwrap_err()
        ),
        (Constraint::MinLength, 7, 12)
    );
    // Within the bounds the text is refused for its form, where the first character beyond ASCII
    // stands: the octets before it are as many as its code points.
    let wide = DurationFormat::builder().max_length(512).build().unwrap();
    for (text, index) in [
        (&b"PT1\xF0\x9F\x98\x80S"[..], 3),
        (b"PT1\xFFS", 3),
        (b"PT1H\xED\xA0\x80", 4),
        (b"\xF0\x9F\x98PT1S", 0),
    ] {
        assert_eq!(syntax(&wide.read(text).unwrap_err()).1, index, "{text:?}");
        assert_eq!(syntax(&wide.read_str(text).unwrap_err()).1, index);
    }
    // In a range of a larger text, an index counts from the range's start, past characters beyond
    // U+FFFF and octets that are no UTF-8 before the range.
    let larger = b"\xF0\x9F\x98\x80\xFFPT1H\xF0\x9F\x98\x80";
    assert_eq!(
        syntax(&wide.read(&larger[5..]).unwrap_err()),
        (SpanReason::Digit, 4)
    );
}
