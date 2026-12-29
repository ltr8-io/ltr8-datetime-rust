//! The format of a count of seconds: its reads and writes, each refusal with its reason and
//! index or its bound, its options' checks at build, and the conversion of a count to a date-time.

mod random;

use ltr8_datetime::{
    Constraint, DateTimeBound, DateTimeFormat, DateTimeParserError, DateTimeReason,
    EpochSecondsFormat, OffsetDateTime, RangeError,
};
use random::Random;

/// That an answer is the refusal named, every field compared whole: a program cannot make a
/// variant of the library's errors, since each is `#[non_exhaustive]`.
macro_rules! refused {
    ($answer:expr, $variant:ident { $($field:ident : $value:expr),* $(,)? }) => {
        let expected = ($($value,)*);
        match $answer {
            Err(DateTimeParserError::$variant { $($field,)* .. }) => {
                assert_eq!(($($field,)*), expected)
            }
            other => panic!("{other:?} is not {}", stringify!($variant)),
        }
    };
}

fn built(builder: ltr8_datetime::EpochSecondsFormatBuilder) -> EpochSecondsFormat {
    builder.build().expect("options that make a format")
}

#[test]
fn a_count_is_read_from_its_text_its_octets_and_a_slice() {
    let format = EpochSecondsFormat::STANDARD;
    for (text, seconds) in [
        ("0", 0),
        ("-0", 0),
        ("1", 1),
        ("-1", -1),
        ("1798761600", 1_798_761_600),
        ("-62167219200", -62_167_219_200),
        ("253402300799", 253_402_300_799),
    ] {
        assert_eq!(format.read(text), Ok(seconds), "{text}");
        assert_eq!(format.read(text.as_bytes()), Ok(seconds));
        assert_eq!(format.read(&text.to_owned()), Ok(seconds));
        assert_eq!(format.try_read(text), Some(seconds));
        assert_eq!(format.read_value(text, |count| count * 2), Ok(seconds * 2));
        assert_eq!(format.try_read_value(text, |count| count), Some(seconds));
        assert!(format.is_valid(text));
        assert!(core::ptr::eq(format.read_str(text).unwrap(), text));
        assert_eq!(format.try_read_str(text), Some(text));
    }
    // A range is a slice, read as if it were all there is, its index from the slice's start.
    let larger = "5\u{1F600}12345x00";
    assert_eq!(format.read(&larger[5..10]), Ok(12345));
    refused!(
        format.read(&larger[5..11]),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 5,
        }
    );
    let mut calls = 0;
    assert_eq!(format.try_read_value("12x", |_| calls += 1), None);
    refused!(
        format.read_value("-", |_| calls += 1),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 1,
        }
    );
    assert_eq!(calls, 0);
}

#[test]
fn a_text_not_of_the_form_is_refused_at_the_first_character_no_count_holds_there() {
    let format = EpochSecondsFormat::STANDARD;
    for (text, index) in [
        ("", 0),
        ("-", 1),
        ("+1", 0),
        ("--1", 1),
        ("1.5", 1),
        ("1e3", 1),
        (" 1", 0),
        ("1 ", 1),
        ("01", 1),
        ("00", 1),
        ("-01", 2),
        ("-00", 2),
        ("0x", 1),
        ("\u{FF11}", 0),
        ("12\u{1F600}", 2),
    ] {
        refused!(
            format.read(text),
            Syntax {
                reason: DateTimeReason::Digit,
                index: index,
            }
        );
        assert!(!format.is_valid(text), "{text}");
    }
    refused!(
        format.read(b"12\xFF3"),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 2,
        }
    );
    // Leading zeros, where they are allowed.
    let zeros = built(EpochSecondsFormat::builder().allow_leading_zeros(true));
    assert_eq!(zeros.read("007"), Ok(7));
    assert_eq!(zeros.read("-00"), Ok(0));
    assert_eq!(zeros.read("-0001"), Ok(-1));
    assert_eq!(zeros.read_str("007"), Ok("007"));
}

#[test]
fn a_digit_past_max_digits_is_refused_where_it_stands() {
    let fifteen = built(EpochSecondsFormat::builder().max_digits(15));
    refused!(
        fifteen.read("1000000000000000"),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 15,
        }
    );
    refused!(
        fifteen.read("-1000000000000000"),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 16,
        }
    );
    // Within the digits, the bounds judge the count.
    refused!(
        fifteen.read("100000000000000"),
        Bound {
            constraint: Constraint::Max,
            bound: DateTimeBound::EpochSeconds(253_402_300_799),
        }
    );
    // Leading zeros are counted, and the sign is not.
    let three = built(
        EpochSecondsFormat::builder()
            .max_digits(3)
            .allow_leading_zeros(true),
    );
    assert_eq!(three.read("007"), Ok(7));
    assert_eq!(three.read("-007"), Ok(-7));
    refused!(
        three.read("0007"),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 3,
        }
    );
    refused!(
        three.read("12x4"),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 2,
        }
    );
    // Without leading zeros, a digit after a leading 0 is refused at once.
    let one = built(EpochSecondsFormat::builder().max_digits(1));
    refused!(
        one.read("07"),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 1,
        }
    );
    refused!(
        one.read("17"),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 1,
        }
    );
    assert_eq!(one.read("-9"), Ok(-9));
    assert_eq!(one.max_digits(), Some(1));
    assert_eq!(EpochSecondsFormat::STANDARD.max_digits(), None);
}

#[test]
fn the_length_is_judged_first_in_code_points() {
    let format = EpochSecondsFormat::STANDARD;
    let long = "1".repeat(65);
    refused!(
        format.read(&long),
        Length {
            constraint: Constraint::MaxLength,
            count: 65,
            bound: 64,
        }
    );
    assert_eq!(format.try_read(&long), None);
    let emoji = "\u{1F600}".repeat(65);
    refused!(
        format.read(&emoji),
        Length {
            constraint: Constraint::MaxLength,
            count: 65,
            bound: 64,
        }
    );
    refused!(
        format.read(&"\u{1F600}".repeat(64)),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 0,
        }
    );
    // A count of 64 digits is read, and refused for its bound.
    refused!(
        format.read(&"1".repeat(64)),
        Bound {
            constraint: Constraint::Max,
            bound: DateTimeBound::EpochSeconds(253_402_300_799),
        }
    );
    let zeros = built(
        EpochSecondsFormat::builder()
            .allow_leading_zeros(true)
            .max_length(512)
            .min_length(3),
    );
    let mut padded = "0".repeat(511);
    padded.push('7');
    assert_eq!(zeros.read(&padded), Ok(7));
    padded.insert(0, '0');
    refused!(
        zeros.read(&padded),
        Length {
            constraint: Constraint::MaxLength,
            count: 513,
            bound: 512,
        }
    );
    refused!(
        zeros.read("07"),
        Length {
            constraint: Constraint::MinLength,
            count: 2,
            bound: 3,
        }
    );
    refused!(
        zeros.read(""),
        Length {
            constraint: Constraint::MinLength,
            count: 0,
            bound: 3,
        }
    );
}

#[test]
fn each_bound_is_judged_at_its_figure_and_either_side() {
    let format = EpochSecondsFormat::STANDARD;
    assert_eq!(format.min(), Some(-62_167_219_200));
    assert_eq!(format.max(), Some(253_402_300_799));
    assert_eq!(format.exclusive_min(), None);
    assert_eq!(format.exclusive_max(), None);
    refused!(
        format.read("-62167219201"),
        Bound {
            constraint: Constraint::Min,
            bound: DateTimeBound::EpochSeconds(-62_167_219_200),
        }
    );
    refused!(
        format.read("253402300800"),
        Bound {
            constraint: Constraint::Max,
            bound: DateTimeBound::EpochSeconds(253_402_300_799),
        }
    );
    // Past 64 bits, the count is held past every bound.
    refused!(
        format.read("99999999999999999999999999"),
        Bound {
            constraint: Constraint::Max,
            bound: DateTimeBound::EpochSeconds(253_402_300_799),
        }
    );
    refused!(
        format.read("-99999999999999999999999999"),
        Bound {
            constraint: Constraint::Min,
            bound: DateTimeBound::EpochSeconds(-62_167_219_200),
        }
    );
    let open = built(
        EpochSecondsFormat::builder()
            .exclusive_min(0)
            .exclusive_max(100),
    );
    assert_eq!((open.min(), open.max()), (None, None));
    assert_eq!(
        (open.exclusive_min(), open.exclusive_max()),
        (Some(0), Some(100))
    );
    assert_eq!(open.read("1"), Ok(1));
    assert_eq!(open.read("99"), Ok(99));
    refused!(
        open.read("0"),
        Bound {
            constraint: Constraint::ExclusiveMin,
            bound: DateTimeBound::EpochSeconds(0),
        }
    );
    refused!(
        open.read("100"),
        Bound {
            constraint: Constraint::ExclusiveMax,
            bound: DateTimeBound::EpochSeconds(100),
        }
    );
    // A bound set takes the place of its side's default; the other side keeps its own.
    let wide = built(EpochSecondsFormat::builder().max(999_999_999_999_999));
    assert_eq!(wide.read("999999999999999"), Ok(999_999_999_999_999));
    refused!(
        wide.read("-62167219201"),
        Bound {
            constraint: Constraint::Min,
            bound: DateTimeBound::EpochSeconds(-62_167_219_200),
        }
    );
    let widest = built(
        EpochSecondsFormat::builder()
            .min(-999_999_999_999_999)
            .max(999_999_999_999_999),
    );
    refused!(
        widest.read("1000000000000000"),
        Bound {
            constraint: Constraint::Max,
            bound: DateTimeBound::EpochSeconds(999_999_999_999_999),
        }
    );
    assert_eq!(widest.read("-999999999999999"), Ok(-999_999_999_999_999));
}

#[test]
fn options_that_are_not_allowed_make_no_format() {
    let b = EpochSecondsFormat::builder;
    for (builder, message) in [
        (b().max_length(0), "max_length is 0, which admits no text"),
        (
            b().max_length(513),
            "max_length is above 512, the most there is",
        ),
        (b().min_length(65), "min_length is above max_length"),
        (b().max_digits(0), "max_digits is not 1 to 512"),
        (b().max_digits(513), "max_digits is not 1 to 512"),
        (
            b().min(-1_000_000_000_000_000),
            "a bound is past 999999999999999 seconds either side of zero",
        ),
        (
            b().exclusive_max(1_000_000_000_000_000),
            "a bound is past 999999999999999 seconds either side of zero",
        ),
        (
            b().min(0).exclusive_min(0),
            "min and exclusive_min are both set",
        ),
        (
            b().max(0).exclusive_max(1),
            "max and exclusive_max are both set",
        ),
        (
            b().min(10).max(9),
            "the lower bound is after the upper, or at it where either is exclusive",
        ),
        (
            b().exclusive_min(9).max(9),
            "the lower bound is after the upper, or at it where either is exclusive",
        ),
        // A bound set is held to the other side's default.
        (
            b().min(253_402_300_800),
            "the lower bound is after the upper, or at it where either is exclusive",
        ),
        (
            b().exclusive_max(-62_167_219_200),
            "the lower bound is after the upper, or at it where either is exclusive",
        ),
    ] {
        assert_eq!(
            builder.build().map_err(|e| e.to_string()),
            Err(message.to_owned())
        );
    }
    // These admit something, or nothing, and make a format.
    assert!(b().min(9).max(9).build().is_ok());
    assert!(b().max_digits(512).max_length(64).build().is_ok());
    assert!(b().min_length(512).max_length(512).build().is_ok());
    assert!(
        b().min(999_999_999_999_999)
            .max(999_999_999_999_999)
            .build()
            .is_ok()
    );
}

#[test]
fn a_format_is_a_plain_value_built_again_from_its_accessors() {
    static ZEROS: EpochSecondsFormat = match EpochSecondsFormat::builder()
        .allow_leading_zeros(true)
        .build()
    {
        Ok(format) => format,
        Err(_) => panic!("options that make a format"),
    };
    assert!(ZEROS.allow_leading_zeros());
    assert_eq!(EpochSecondsFormat::default(), EpochSecondsFormat::STANDARD);
    assert_eq!(
        built(EpochSecondsFormat::builder()),
        EpochSecondsFormat::STANDARD
    );
    // The defaults in force are the format's: a format given them equals the standard one.
    assert_eq!(
        built(
            EpochSecondsFormat::builder()
                .min_length(0)
                .max_length(64)
                .min(-62_167_219_200)
                .max(253_402_300_799)
        ),
        EpochSecondsFormat::STANDARD
    );
    let format = built(
        EpochSecondsFormat::builder()
            .allow_leading_zeros(true)
            .min_length(2)
            .max_length(20)
            .max_digits(15)
            .exclusive_min(-5)
            .max(5),
    );
    let mut again = EpochSecondsFormat::builder()
        .allow_leading_zeros(format.allow_leading_zeros())
        .min_length(format.min_length())
        .max_length(format.max_length());
    if let Some(digits) = format.max_digits() {
        again = again.max_digits(digits);
    }
    if let Some(bound) = format.min() {
        again = again.min(bound);
    }
    if let Some(bound) = format.exclusive_min() {
        again = again.exclusive_min(bound);
    }
    if let Some(bound) = format.max() {
        again = again.max(bound);
    }
    if let Some(bound) = format.exclusive_max() {
        again = again.exclusive_max(bound);
    }
    assert_eq!(again.build(), Ok(format));
    // A setter given twice keeps the second.
    assert_eq!(
        built(
            EpochSecondsFormat::builder()
                .max(1)
                .max(5)
                .max_digits(3)
                .max_digits(15)
                .exclusive_min(-5)
                .allow_leading_zeros(false)
                .allow_leading_zeros(true)
                .min_length(2)
                .max_length(20)
        ),
        format
    );
}

#[test]
fn a_count_is_written_with_no_leading_zero_and_held_to_the_options() {
    let mut text = String::from("at ");
    let format = EpochSecondsFormat::STANDARD;
    format.write(&mut text, 1_798_761_600).unwrap();
    format.write(&mut text, 0).unwrap();
    format.write(&mut text, -1).unwrap();
    assert_eq!(text, "at 17987616000-1");
    let mut octets = Vec::new();
    format.write(&mut octets, -62_167_219_200).unwrap();
    assert_eq!(octets, b"-62167219200");
    // A refused write appends nothing.
    let mut text = String::new();
    refused!(
        format.write(&mut text, 253_402_300_800),
        Bound {
            constraint: Constraint::Max,
            bound: DateTimeBound::EpochSeconds(253_402_300_799),
        }
    );
    refused!(
        format.write(&mut text, i64::MIN),
        Bound {
            constraint: Constraint::Min,
            bound: DateTimeBound::EpochSeconds(-62_167_219_200),
        }
    );
    assert!(!format.is_writable(i64::MAX));
    assert!(format.is_writable(-62_167_219_200));
    // The length and the digits of the text written, as a read judges them.
    let short = built(EpochSecondsFormat::builder().min_length(2).max_length(3));
    refused!(
        short.write(&mut text, 7),
        Length {
            constraint: Constraint::MinLength,
            count: 1,
            bound: 2,
        }
    );
    refused!(
        short.write(&mut text, -1000),
        Length {
            constraint: Constraint::MaxLength,
            count: 5,
            bound: 3,
        }
    );
    assert!(short.is_writable(-10));
    let three = built(EpochSecondsFormat::builder().max_digits(3));
    refused!(
        three.write(&mut text, -1000),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 4,
        }
    );
    refused!(
        three.write(&mut text, 1000),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 3,
        }
    );
    assert!(three.is_writable(-999));
    assert_eq!(text, "");
    // A text as given is written as it is, where it reads.
    let zeros = built(EpochSecondsFormat::builder().allow_leading_zeros(true));
    zeros.write_str(&mut text, "-007").unwrap();
    assert_eq!(text, "-007");
    refused!(
        format.write_str(&mut text, "-007"),
        Syntax {
            reason: DateTimeReason::Digit,
            index: 2,
        }
    );
    assert!(zeros.is_writable_str("-007"));
    assert!(!format.is_writable_str("-007"));
    assert_eq!(text, "-007");
}

/// The write rule: every count read is written to a text that reads back as it, and every count
/// refused for a bound is refused by a write with the same error.
#[test]
fn a_count_read_is_written_and_read_back() {
    let format = built(
        EpochSecondsFormat::builder()
            .min(-1_000_000)
            .exclusive_max(1_000_000),
    );
    let mut state: u64 = 0x5EED;
    for _ in 0..20_000 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let seconds = (state >> 20) as i64 % 2_000_000 - 1_000_000;
        let mut text = String::new();
        match format.write(&mut text, seconds) {
            Ok(()) => assert_eq!(format.read(&text), Ok(seconds)),
            Err(error) => {
                assert_eq!(text, "");
                assert_eq!(format.read(&seconds.to_string()), Err(error));
            }
        }
    }
}

#[test]
fn a_count_converts_to_a_date_time_of_the_unknown_offset() {
    for (seconds, text) in [
        (0, "1970-01-01T00:00:00Z"),
        (-1, "1969-12-31T23:59:59Z"),
        (1_798_761_600, "2027-01-01T00:00:00Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (-62_167_219_200, "0000-01-01T00:00:00Z"),
        (253_402_300_799, "9999-12-31T23:59:59Z"),
        (1_483_228_799, "2016-12-31T23:59:59Z"),
        (1_483_228_800, "2017-01-01T00:00:00Z"),
    ] {
        let date_time = OffsetDateTime::from_epoch_seconds(seconds).unwrap();
        assert!(date_time.time().unknown_offset());
        assert_eq!(
            date_time.epoch_nanoseconds(),
            i128::from(seconds) * 1_000_000_000
        );
        let mut written = String::new();
        DateTimeFormat::STANDARD
            .write(&mut written, date_time)
            .unwrap();
        assert_eq!(written, text);
    }
    for seconds in [-62_167_219_201, 253_402_300_800, i64::MIN, i64::MAX] {
        assert_eq!(
            OffsetDateTime::from_epoch_seconds(seconds),
            Err(RangeError::Year)
        );
    }
    // Every day of the years 0000 to 9999 converts to the date-time a read of its text gives.
    let mut seconds = -62_167_219_200 + 43_200;
    while seconds < 253_402_300_799 {
        let date_time = OffsetDateTime::from_epoch_seconds(seconds).unwrap();
        assert_eq!(
            date_time.epoch_nanoseconds(),
            i128::from(seconds) * 1_000_000_000
        );
        seconds += 86_400;
    }
}

/// A refusal says what and where, and holds nothing of the text or the count: each message and
/// each `Debug` is compared whole.
#[test]
fn a_refusal_of_a_count_says_what_and_holds_nothing_of_it() {
    let short = built(EpochSecondsFormat::builder().max_length(4).min(-5));
    let digits = built(EpochSecondsFormat::builder().max_digits(2));
    for (error, message, debug) in [
        (
            EpochSecondsFormat::STANDARD.read("12x"),
            "no digit where one belongs, at byte 2",
            "Syntax { reason: Digit, index: 2 }",
        ),
        (
            short.read("123456"),
            "the text is 6 code points, longer than max_length, 4",
            "Length { constraint: MaxLength, count: 6, bound: 4 }",
        ),
        (
            short.read("-6"),
            "the value is before min, -5",
            "Bound { constraint: Min, bound: EpochSeconds(-5) }",
        ),
        (
            EpochSecondsFormat::STANDARD.read("253402300800"),
            "the value is after max, 253402300799",
            "Bound { constraint: Max, bound: EpochSeconds(253402300799) }",
        ),
        (
            digits.read("-100"),
            "no digit where one belongs, at byte 3",
            "Syntax { reason: Digit, index: 3 }",
        ),
    ] {
        let error = error.unwrap_err();
        assert_eq!(error.to_string(), message);
        assert_eq!(format!("{error:?}"), debug);
    }
    let mut sink = String::new();
    let error = short.write(&mut sink, -12_345).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the text is 6 code points, longer than max_length, 4"
    );
}

/// A count near an edge: of the default range, of the widest, of 64 bits, of a run of digits, or
/// of none.
fn a_count(random: &mut Random) -> i64 {
    let edge = random.one_of(&[
        0,
        -62_167_219_200,
        253_402_300_799,
        999_999_999_999_999,
        -999_999_999_999_999,
        i64::MAX,
        i64::MIN,
        99_999,
        -100_000,
    ]);
    match random.below(4) {
        0 => edge,
        1 => edge.saturating_add(random.below(5) as i64 - 2),
        2 => random.next() as i64 >> random.below(64),
        _ => random.below(2_000_000) as i64 - 1_000_000,
    }
}

/// A format of each option at random; one that admits nothing is the standard one instead.
fn a_count_format(random: &mut Random) -> EpochSecondsFormat {
    let mut builder = EpochSecondsFormat::builder();
    if random.below(2) == 0 {
        builder = builder.allow_leading_zeros(true);
    }
    if random.below(3) == 0 {
        builder = builder.min_length(random.one_of(&[1, 2, 5, 12]));
    }
    if random.below(3) == 0 {
        builder = builder.max_length(random.one_of(&[1, 3, 8, 16, 20, 512]));
    }
    if random.below(3) == 0 {
        builder = builder.max_digits(random.one_of(&[1, 4, 10, 15, 512]));
    }
    if random.below(3) == 0 {
        builder = builder.min(a_count(random));
    }
    if random.below(4) == 0 {
        builder = builder.exclusive_min(a_count(random));
    }
    if random.below(3) == 0 {
        builder = builder.max(a_count(random));
    }
    if random.below(4) == 0 {
        builder = builder.exclusive_max(a_count(random));
    }
    builder.build().unwrap_or_default()
}

/// Each check of a count answers as the work it stands for, and a write leaves the sink's own
/// text, over generated counts, texts and formats of every option: `write` agrees with
/// `is_writable` and with the read of the count's one text, by the write rule; the reads and
/// `is_valid` agree; `write_str` agrees with `is_writable_str` and the read. A sink holds text of
/// its own, a character beyond U+FFFF in a `String` and octets that are no UTF-8 in a `Vec<u8>`,
/// and a refused write leaves it as it was, its room too.
#[test]
fn each_check_of_a_count_answers_as_the_work_it_stands_for() {
    let mut random = Random(0xC0_0E7C);
    let (mut written, mut refused, mut read) = (0usize, 0usize, 0usize);
    for _ in 0..20_000 {
        let format = a_count_format(&mut random);
        let seconds = a_count(&mut random);
        let spelt = seconds.to_string();
        let mut text = String::with_capacity(64);
        text.push_str("kept \u{1F600} ");
        let mut octets = Vec::with_capacity(64);
        octets.extend_from_slice(b"kept \xFF ");
        let (room, octet_room) = (text.capacity(), octets.capacity());
        let answer = format.write(&mut text, seconds);
        assert_eq!(format.write(&mut octets, seconds), answer);
        assert_eq!(format.is_writable(seconds), answer.is_ok());
        assert_eq!(
            answer,
            format.read(&spelt).map(|_| ()),
            "{format:?} {spelt}"
        );
        assert!(text.starts_with("kept \u{1F600} ") && octets.starts_with(b"kept \xFF "));
        let appended = &text["kept \u{1F600} ".len()..];
        assert_eq!(&octets[b"kept \xFF ".len()..], appended.as_bytes());
        if answer.is_ok() {
            assert_eq!(appended, spelt);
            written += 1;
        } else {
            assert_eq!(appended, "");
            assert_eq!((text.capacity(), octets.capacity()), (room, octet_room));
            refused += 1;
        }
        // Texts near the count's: led by zeros, signed, cut, or with another character in them.
        for _ in 0..4 {
            let mut near = spelt.clone().into_bytes();
            let at = random.below(near.len() + 1);
            match random.below(6) {
                0 => {}
                1 => near.insert(usize::from(near.first() == Some(&b'-')), b'0'),
                2 => near.truncate(at),
                3 => near.insert(at, random.one_of(b"0123456789-+. eE")),
                4 => near = [&near[..at], "\u{1F600}".as_bytes(), &near[at..]].concat(),
                _ => near = [&near[..at], &b"\xF0\x9F\x98"[..], &near[at..]].concat(),
            }
            let answer = format.read(&near);
            read += 1;
            assert_eq!(format.try_read(&near), answer.ok());
            assert_eq!(format.is_valid(&near), answer.is_ok());
            assert_eq!(
                format.read_str(&near).map(str::as_bytes),
                answer.map(|_| &near[..])
            );
            assert_eq!(
                format.try_read_str(&near).map(str::as_bytes),
                answer.ok().map(|_| &near[..])
            );
            assert_eq!(format.read_value(&near, |count| count), answer);
            assert_eq!(format.try_read_value(&near, |count| count), answer.ok());
            if let Ok(near) = core::str::from_utf8(&near) {
                let mut sink = String::from("kept");
                let wrote = format.write_str(&mut sink, near);
                assert_eq!(wrote, answer.map(|_| ()));
                assert_eq!(format.is_writable_str(near), wrote.is_ok());
                assert_eq!(
                    sink,
                    if wrote.is_ok() {
                        format!("kept{near}")
                    } else {
                        "kept".into()
                    }
                );
            }
        }
    }
    println!("{read} texts read, {written} counts written and {refused} refused");
    assert!(
        read == 80_000 && written > 2000 && refused > 2000,
        "{written} {refused}"
    );
}

/// A count's refusal is in the hub's units: the count of a length in code points, a character
/// beyond U+FFFF one and each maximal subpart of octets that are no UTF-8 one, and an index in
/// octets, from the start of the text or the range given, at the first character that is not ASCII.
#[test]
fn a_count_of_seconds_is_refused_in_the_hubs_units() {
    let five = built(EpochSecondsFormat::builder().max_length(5));
    refused!(
        five.read(b"12\xF0\x9F\x98\x80\xF0\x9F\x98\xFF\xED\xA0\x803"),
        Length {
            constraint: Constraint::MaxLength,
            count: 9,
            bound: 5,
        }
    );
    refused!(
        five.read_str("-1\u{1F600}\u{10FFFF}12"),
        Length {
            constraint: Constraint::MaxLength,
            count: 6,
            bound: 5,
        }
    );
    for (text, index) in [
        (&b"12\xF0\x9F\x98\x80"[..], 2),
        (b"-\xFF1", 1),
        (b"\xED\xA0\x80", 0),
    ] {
        match EpochSecondsFormat::STANDARD.read(text) {
            Err(DateTimeParserError::Syntax { index: at, .. }) => assert_eq!(at, index, "{text:?}"),
            other => panic!("{other:?}"),
        }
    }
    let larger = b"\xF0\x9F\x98\x80\xFF12\xFF";
    match EpochSecondsFormat::STANDARD.read(&larger[5..]) {
        Err(DateTimeParserError::Syntax { index, .. }) => assert_eq!(index, 2),
        other => panic!("{other:?}"),
    }
}
