//! What a caller hands a format is not trusted, and nothing of the caller's is changed but by the
//! append of a write. Each type's parts are written at their edges and past them; a write goes
//! into a sink that holds text of its own and spare room, and changes nothing of it; and each check
//! answers as the work it stands for, over generated texts, values, parts and options.

mod random;

use ltr8_datetime::{
    Date, DateFormat, DateTimeFormat, DateTimeParserError, Duration, DurationFormat,
    OffsetDateTime, OffsetTime, Period, PeriodFormat, RangeError, SpanParserError, SpanReason,
    TimeFormat, ZReading,
};
use random::Random;

/// What a `String` sink holds before a write: a character beyond U+FFFF among it.
const PRIOR: &str = "kept \u{1F600} ";
/// What a `Vec<u8>` sink holds before a write: octets that are no UTF-8, which a write leaves.
const PRIOR_OCTETS: &[u8] = b"kept \xF0\x9F\x98 \xFF";

/// Runs a write into a `String` and into a `Vec<u8>`, each holding text of its own and spare room,
/// and holds that both answer alike, that neither sink's own text changed, that both appended the
/// same text, and that a refused write appended nothing and took no room. Answers the write's
/// answer and the text it appended.
macro_rules! sunk {
    (|$sink:ident| $write:expr) => {{
        let mut text = String::with_capacity(PRIOR.len() + 64);
        text.push_str(PRIOR);
        let room = text.capacity();
        let answer = {
            let $sink = &mut text;
            $write
        };
        let mut octets = Vec::with_capacity(PRIOR_OCTETS.len() + 64);
        octets.extend_from_slice(PRIOR_OCTETS);
        let octet_room = octets.capacity();
        let octet_answer = {
            let $sink = &mut octets;
            $write
        };
        assert_eq!(answer, octet_answer);
        assert!(text.starts_with(PRIOR), "{text:?}");
        assert!(octets.starts_with(PRIOR_OCTETS), "{octets:?}");
        let appended = text[PRIOR.len()..].to_owned();
        assert_eq!(&octets[PRIOR_OCTETS.len()..], appended.as_bytes());
        if answer.is_err() {
            assert_eq!(appended, "");
            assert_eq!(text.capacity(), room);
            assert_eq!(octets.capacity(), octet_room);
        }
        (answer, appended)
    }};
}

/// Each part at its edges, and past them where its type reaches past them, is written or refused
/// for the part it names; no part a caller can hand makes a panic or a text the format would not
/// read back.
#[test]
fn each_part_is_written_at_its_edges_and_refused_past_them() {
    let wide = DurationFormat::builder().max_length(512).build().unwrap();
    for ((y, m, d), written) in [
        ((0, 1, 1), Ok("0000-01-01")),
        ((9999, 12, 31), Ok("9999-12-31")),
        ((2024, 2, 29), Ok("2024-02-29")),
        ((10_000, 1, 1), Err(RangeError::Year)),
        ((u16::MAX, 1, 1), Err(RangeError::Year)),
        ((0, u8::MAX, 1), Err(RangeError::Month)),
        ((0, 1, 0), Err(RangeError::Day)),
        ((0, 1, u8::MAX), Err(RangeError::Day)),
        ((1900, 2, 29), Err(RangeError::Day)),
    ] {
        let (answer, appended) = sunk!(|sink| DateFormat::STANDARD.write_parts(sink, y, m, d));
        assert_eq!(
            DateFormat::STANDARD.is_writable_parts(y, m, d),
            answer.is_ok()
        );
        match written {
            Ok(text) => {
                assert_eq!(appended, text);
                assert_eq!(
                    DateFormat::STANDARD.read(text),
                    Ok(Date::new(y, m, d).unwrap())
                );
            }
            Err(part) => assert!(unwritable(answer, part), "{answer:?}"),
        }
    }
    for ((h, m, s, n, o, u), written) in [
        ((0, 0, 0, 0, 0, false), Ok("00:00:00+00:00")),
        ((0, 0, 0, 0, 0, true), Ok("00:00:00Z")),
        (
            (23, 59, 59, 999_999_999, 1439, false),
            Ok("23:59:59.999999999+23:59"),
        ),
        ((23, 59, 59, 0, -1439, false), Ok("23:59:59-23:59")),
        ((u8::MAX, 0, 0, 0, 0, false), Err(RangeError::Hour)),
        ((0, u8::MAX, 0, 0, 0, false), Err(RangeError::Minute)),
        ((0, 0, u8::MAX, 0, 0, false), Err(RangeError::Second)),
        ((0, 0, 0, u32::MAX, 0, false), Err(RangeError::Nanosecond)),
        (
            (0, 0, 0, 0, i16::MAX, false),
            Err(RangeError::OffsetMinutes),
        ),
        (
            (0, 0, 0, 0, i16::MIN, false),
            Err(RangeError::OffsetMinutes),
        ),
        ((0, 0, 0, 0, -1440, false), Err(RangeError::OffsetMinutes)),
        ((0, 0, 0, 0, -1, true), Err(RangeError::UnknownOffset)),
        ((0, 0, 0, 0, i16::MIN, true), Err(RangeError::OffsetMinutes)),
    ] {
        let (answer, appended) =
            sunk!(|sink| TimeFormat::STANDARD.write_parts(sink, h, m, s, n, o, u));
        assert_eq!(
            TimeFormat::STANDARD.is_writable_parts(h, m, s, n, o, u),
            answer.is_ok()
        );
        let date_time = sunk!(|sink| {
            DateTimeFormat::STANDARD.write_parts(sink, 9999, 12, 31, h, m, s, n, o, u)
        });
        assert_eq!(date_time.0, answer);
        match written {
            Ok(text) => {
                assert_eq!(appended, text);
                assert_eq!(date_time.1, format!("9999-12-31T{text}"));
                let time = OffsetTime::new(h, m, s, n, o, u).unwrap();
                assert_eq!(TimeFormat::STANDARD.read(text), Ok(time));
            }
            Err(part) => assert!(unwritable(answer, part), "{answer:?}"),
        }
    }
    for (nanoseconds, written) in [
        (0, Some("PT0S")),
        (i64::MAX, Some("PT2562047H47M16.854775807S")),
        (i64::MIN + 1, Some("-PT2562047H47M16.854775807S")),
        (i64::MIN, None),
    ] {
        let (answer, appended) = sunk!(|sink| wide.write_parts(sink, nanoseconds));
        assert_eq!(wide.is_writable_parts(nanoseconds), answer.is_ok());
        match written {
            Some(text) => {
                assert_eq!(appended, text);
                assert_eq!(wide.read_i64(text), Ok(nanoseconds));
            }
            None => assert!(
                matches!(
                    answer,
                    Err(SpanParserError::Unwritable {
                        reason: RangeError::Magnitude,
                        ..
                    })
                ),
                "{answer:?}"
            ),
        }
    }
    for (months, text) in [
        (0, "P0M"),
        (i32::MAX, "P178956970Y7M"),
        (i32::MIN, "-P178956970Y8M"),
    ] {
        let (answer, appended) = sunk!(|sink| PeriodFormat::STANDARD.write_parts(sink, months));
        assert_eq!(answer, Ok(()));
        assert_eq!(appended, text);
        assert_eq!(PeriodFormat::STANDARD.read_i32(text), Ok(months));
    }
}

/// A write of a range of a larger text is refused at the index the read of that range gives,
/// counted from the range's start, and appends nothing.
#[test]
fn a_write_of_a_range_refuses_at_the_index_of_its_read() {
    let larger = "\u{1F600}-PT1H1H\u{1F600}";
    let range = &larger[4..11];
    let (answer, _) = sunk!(|sink| DurationFormat::STANDARD.write_str(sink, range));
    assert!(
        matches!(
            answer,
            Err(SpanParserError::Syntax {
                reason: SpanReason::Order,
                index: 6,
                ..
            })
        ),
        "{answer:?}"
    );
    assert_eq!(answer, DurationFormat::STANDARD.read(range).map(|_| ()));
    assert_eq!(
        answer,
        DurationFormat::STANDARD
            .read(&larger.as_bytes()[4..11])
            .map(|_| ())
    );
    let (answer, appended) = sunk!(|sink| DurationFormat::STANDARD.write_str(sink, &range[..5]));
    assert_eq!((answer, appended.as_str()), (Ok(()), "-PT1H"));
    let larger = "x2026-13-01x";
    let (answer, _) = sunk!(|sink| DateFormat::STANDARD.write_str(sink, &larger[1..11]));
    assert_eq!(
        answer,
        DateFormat::STANDARD.read(&larger[1..11]).map(|_| ())
    );
    assert!(
        matches!(answer, Err(DateTimeParserError::Syntax { index: 5, .. })),
        "{answer:?}"
    );
}

fn a_date(random: &mut Random) -> Date {
    loop {
        let date = Date::new(
            random.below(10_000) as u16,
            random.below(12) as u8 + 1,
            random.below(31) as u8 + 1,
        );
        if let Ok(date) = date {
            return date;
        }
    }
}

fn a_time(random: &mut Random) -> OffsetTime {
    let any = random.below(1_000_000_000) as u32;
    let offset = random.below(2879) as i16 - 1439;
    let offset = random.one_of(&[0, offset, 600, -1439]);
    OffsetTime::new(
        random.below(24) as u8,
        random.below(60) as u8,
        random.below(60) as u8,
        random.one_of(&[0, 500_000_000, 123_000_000, 1, any]),
        offset,
        offset == 0 && random.below(2) == 0,
    )
    .unwrap()
}

fn a_duration(random: &mut Random) -> Duration {
    loop {
        let count = match random.below(4) {
            0 => random.next() as i64,
            1 => (random.next() % 100_000_000_000) as i64 - 50_000_000_000,
            2 => (random.below(2000) as i64 - 1000) * 1_000_000_000,
            _ => (random.below(200) as i64 - 100) * 60_000_000_000,
        };
        if let Ok(duration) = Duration::from_nanoseconds(count) {
            return duration;
        }
    }
}

fn a_period(random: &mut Random) -> Period {
    Period::from_months(match random.below(3) {
        0 => random.next() as i32,
        1 => random.below(2000) as i32 - 1000,
        _ => (random.below(40) as i32 - 20) * 12,
    })
}

/// Each option of the type, set or not at random, its figures at random; a set of options that
/// admits nothing is the standard format instead.
macro_rules! some_format {
    ($random:ident, $format:ty, $value:expr) => {{
        let mut builder = <$format>::builder();
        if $random.below(3) == 0 {
            builder = builder.min($value);
        }
        if $random.below(4) == 0 {
            builder = builder.exclusive_min($value);
        }
        if $random.below(3) == 0 {
            builder = builder.max($value);
        }
        if $random.below(4) == 0 {
            builder = builder.exclusive_max($value);
        }
        builder
    }};
}

fn a_date_format(random: &mut Random) -> DateFormat {
    some_format!(random, DateFormat, a_date(random))
        .build()
        .unwrap_or_default()
}

fn a_reading(random: &mut Random) -> ZReading {
    random.one_of(&[ZReading::Rfc9557, ZReading::Rfc3339])
}

fn a_time_format(random: &mut Random) -> TimeFormat {
    let mut builder = some_format!(random, TimeFormat, a_time(random)).z_reading(a_reading(random));
    if random.below(2) == 0 {
        builder = builder.fraction_digits(random.below(11) as u64);
    }
    builder.build().unwrap_or_default()
}

fn a_date_time_format(random: &mut Random) -> DateTimeFormat {
    let mut builder =
        some_format!(random, DateTimeFormat, a_date_time(random)).z_reading(a_reading(random));
    if random.below(2) == 0 {
        builder = builder.fraction_digits(random.below(11) as u64);
    }
    builder.build().unwrap_or_default()
}

fn a_date_time(random: &mut Random) -> OffsetDateTime {
    OffsetDateTime::new(a_date(random), a_time(random))
}

fn a_length(random: &mut Random) -> u64 {
    random.one_of(&[0, 1, 3, 5, 8, 12, 20, 64, 513])
}

fn a_duration_format(random: &mut Random) -> DurationFormat {
    let mut builder = some_format!(random, DurationFormat, a_duration(random));
    if random.below(3) == 0 {
        builder = builder.min_length(a_length(random));
    }
    if random.below(2) == 0 {
        builder = builder.max_length(a_length(random));
    }
    if random.below(2) == 0 {
        builder = builder.fraction_digits(random.below(11) as u64);
    }
    if random.below(3) == 0 {
        let step = random.one_of(&[1, 1_000_000, 500_000_000, 1_000_000_000, 60_000_000_000]);
        builder = builder.multiple_of(Duration::from_nanoseconds(step).unwrap());
    }
    builder.build().unwrap_or_default()
}

fn a_period_format(random: &mut Random) -> PeriodFormat {
    let mut builder = some_format!(random, PeriodFormat, a_period(random));
    if random.below(3) == 0 {
        builder = builder.min_length(a_length(random));
    }
    if random.below(2) == 0 {
        builder = builder.max_length(a_length(random));
    }
    if random.below(3) == 0 {
        builder = builder.multiple_of(Period::from_months(random.one_of(&[1, 3, 12])));
    }
    builder.build().unwrap_or_default()
}

/// A text near one the format reads: as written, or with an octet changed, dropped, doubled or
/// put in, cut short, or with a character beyond U+FFFF or an ill-formed octet in it.
fn a_text_near(random: &mut Random, written: &str) -> Vec<u8> {
    let mut text = written.as_bytes().to_vec();
    let at = random.below(text.len() + 1);
    match random.below(8) {
        0 => {}
        1 if at < text.len() => text[at] = random.one_of(b"0123456789-:+.,TtZzPYMWDHS \xFF"),
        2 if at < text.len() => {
            text.remove(at);
        }
        3 if at < text.len() => text.insert(at, text[at]),
        4 => text.insert(at, random.one_of(b"0123456789-:+.TZPYMDHS")),
        5 => text.truncate(at),
        6 => {
            let character = random.one_of(&["\u{1F600}", "\u{e9}", "\u{10FFFF}"]);
            text = [&text[..at], character.as_bytes(), &text[at..]].concat();
        }
        _ => {
            let part = random.one_of(&[&b"\xFF"[..], b"\xF0\x9F\x98", b"\xED\xA0\x80"]);
            text = [&text[..at], part, &text[at..]].concat();
        }
    }
    text
}

/// Each check of a read and of a write answers as the work it stands for, and each write leaves
/// the sink's own text: over generated texts, values, parts and formats of every option. A read's
/// checks agree with its read; `write` agrees with `is_writable`, `write_parts` with
/// `is_writable_parts` and with `write` of the value the parts make, or else refuses for the part
/// that makes none; `write_str` agrees with `is_writable_str` and with the read; and a write by
/// the write rule answers as the format's read of the text a format of no option writes.
#[test]
fn each_check_answers_as_the_work_it_stands_for() {
    let mut random = Random(0xC4EC_C0DE);
    let (mut read, mut written, mut refused) = (0usize, 0usize, 0usize);
    let wide = DurationFormat::builder().max_length(512).build().unwrap();
    let plain_periods = PeriodFormat::builder().max_length(512).build().unwrap();
    for _ in 0..4000 {
        macro_rules! judged {
            (
                $format:expr,
                $value:expr,
                $plain:expr,
                $parts:expr,
                |$sink:ident, $p:pat_param| $write_parts:expr,
                $check_parts:expr
            ) => {{
                let (format, value, plain) = ($format, $value, $plain);
                let mut spelt = String::new();
                plain.write(&mut spelt, value).unwrap();
                // A write, its check, and the write rule.
                let (answer, appended) = sunk!(|sink| format.write(sink, value));
                assert_eq!(
                    format.is_writable(value),
                    answer.is_ok(),
                    "{format:?} {spelt}"
                );
                assert_eq!(
                    answer,
                    format.read(&spelt).map(|_| ()),
                    "{format:?} {spelt}"
                );
                if answer.is_ok() {
                    assert_eq!(appended, spelt);
                    assert_eq!(format.read(&appended), Ok(value));
                    written += 1;
                } else {
                    refused += 1;
                }
                // A write of the value's parts, and of generated parts.
                let $p = $parts(value);
                let by_parts = sunk!(|$sink| $write_parts);
                assert_eq!(by_parts, (answer, appended), "{format:?}");
                assert_eq!($check_parts, answer.is_ok());
                // The reads of texts near the one written.
                for _ in 0..4 {
                    let text = a_text_near(&mut random, &spelt);
                    let answer = format.read(&text);
                    read += 1;
                    assert_eq!(format.try_read(&text), answer.ok(), "{format:?} {text:?}");
                    assert_eq!(
                        format.is_valid(&text),
                        answer.is_ok(),
                        "{format:?} {text:?}"
                    );
                    assert_eq!(
                        format.read_str(&text).map(str::as_bytes),
                        answer.map(|_| &text[..]),
                    );
                    assert_eq!(
                        format.try_read_str(&text).map(str::as_bytes),
                        answer.ok().map(|_| &text[..])
                    );
                    if let Ok(text) = core::str::from_utf8(&text) {
                        let (wrote, appended) = sunk!(|sink| format.write_str(sink, text));
                        assert_eq!(wrote, answer.map(|_| ()));
                        assert_eq!(format.is_writable_str(text), wrote.is_ok());
                        if wrote.is_ok() {
                            assert_eq!(appended, text);
                        }
                    }
                }
            }};
        }
        let format = a_date_format(&mut random);
        judged!(
            format,
            a_date(&mut random),
            DateFormat::STANDARD,
            |d: Date| (d.year(), d.month(), d.day()),
            |sink, (y, m, d)| format.write_parts(sink, y, m, d),
            format.is_writable_parts(y, m, d)
        );
        let format = a_time_format(&mut random);
        judged!(
            format,
            a_time(&mut random),
            TimeFormat::builder()
                .z_reading(format.z_reading())
                .build()
                .unwrap(),
            |t: OffsetTime| (
                t.hour(),
                t.minute(),
                t.second(),
                t.nanosecond(),
                t.offset_minutes(),
                t.unknown_offset()
            ),
            |sink, (h, m, s, n, o, u)| format.write_parts(sink, h, m, s, n, o, u),
            format.is_writable_parts(h, m, s, n, o, u)
        );
        let format = a_date_time_format(&mut random);
        judged!(
            format,
            a_date_time(&mut random),
            DateTimeFormat::builder()
                .z_reading(format.z_reading())
                .build()
                .unwrap(),
            |v: OffsetDateTime| {
                let (d, t) = (v.date(), v.time());
                (
                    d.year(),
                    d.month(),
                    d.day(),
                    t.hour(),
                    t.minute(),
                    t.second(),
                    t.nanosecond(),
                    t.offset_minutes(),
                    t.unknown_offset(),
                )
            },
            |sink, (y, mo, d, h, mi, s, n, o, u)| format
                .write_parts(sink, y, mo, d, h, mi, s, n, o, u),
            format.is_writable_parts(y, mo, d, h, mi, s, n, o, u)
        );
        let format = a_duration_format(&mut random);
        judged!(
            format,
            a_duration(&mut random),
            wide,
            |d: Duration| d.nanoseconds(),
            |sink, n| format.write_parts(sink, n),
            format.is_writable_parts(n)
        );
        let format = a_period_format(&mut random);
        judged!(
            format,
            a_period(&mut random),
            plain_periods,
            |p: Period| p.months(),
            |sink, n| format.write_parts(sink, n),
            format.is_writable_parts(n)
        );
        // Parts at random, many of which make no value: each such is refused for the first part
        // that makes none, and the parts of a value are written as the value; a check answers as
        // the write.
        let year = random.below(10_000) as u16;
        let (y, m, d) = (
            random.one_of(&[0, 9999, 10_000, u16::MAX, year]),
            random.below(15) as u8,
            random.below(33) as u8,
        );
        let format = a_date_format(&mut random);
        let (answer, _) = sunk!(|sink| format.write_parts(sink, y, m, d));
        assert_eq!(format.is_writable_parts(y, m, d), answer.is_ok());
        match Date::new(y, m, d) {
            Ok(date) => assert_eq!(answer, format.write(&mut String::new(), date)),
            Err(part) => assert!(unwritable(answer, part), "{answer:?}"),
        }
        let (any, offset) = (random.next() as u32, random.next() as i16);
        let (h, mi, s, n, o, u) = (
            random.below(26) as u8,
            random.below(62) as u8,
            random.below(62) as u8,
            random.one_of(&[0, 999_999_999, 1_000_000_000, u32::MAX, any]),
            random.one_of(&[0, 1439, 1440, -1440, i16::MIN, offset]),
            random.below(2) == 0,
        );
        let format = a_date_time_format(&mut random);
        let (answer, _) = sunk!(|sink| format.write_parts(sink, y, m, d, h, mi, s, n, o, u));
        assert_eq!(
            format.is_writable_parts(y, m, d, h, mi, s, n, o, u),
            answer.is_ok()
        );
        match Date::new(y, m, d).and_then(|date| {
            Ok(OffsetDateTime::new(
                date,
                OffsetTime::new(h, mi, s, n, o, u)?,
            ))
        }) {
            Ok(value) => assert_eq!(answer, format.write(&mut String::new(), value)),
            Err(part) => assert!(unwritable(answer, part), "{answer:?}"),
        }
        let format = a_time_format(&mut random);
        let (answer, _) = sunk!(|sink| format.write_parts(sink, h, mi, s, n, o, u));
        assert_eq!(format.is_writable_parts(h, mi, s, n, o, u), answer.is_ok());
        match OffsetTime::new(h, mi, s, n, o, u) {
            Ok(value) => assert_eq!(answer, format.write(&mut String::new(), value)),
            Err(part) => assert!(unwritable(answer, part), "{answer:?}"),
        }
        let any = random.next() as i64;
        let count = random.one_of(&[i64::MIN, i64::MIN + 1, i64::MAX, any]);
        let format = a_duration_format(&mut random);
        let (answer, _) = sunk!(|sink| format.write_parts(sink, count));
        assert_eq!(format.is_writable_parts(count), answer.is_ok());
        match Duration::from_nanoseconds(count) {
            Ok(value) => assert_eq!(answer, format.write(&mut String::new(), value)),
            Err(part) => assert!(span_unwritable(answer, part), "{answer:?}"),
        }
    }
    // Every kind of answer was asked many times.
    println!("{read} texts read, {written} values written and {refused} refused");
    assert!(
        read == 4000 * 5 * 4 && written > 2000 && refused > 2000,
        "{written} {refused}"
    );
}

/// That a write by parts was refused for this part.
fn unwritable(answer: Result<(), DateTimeParserError>, part: RangeError) -> bool {
    matches!(answer, Err(DateTimeParserError::Unwritable { reason, .. }) if reason == part)
}

/// That a write of a span by parts was refused for this part.
fn span_unwritable(answer: Result<(), SpanParserError>, part: RangeError) -> bool {
    matches!(answer, Err(SpanParserError::Unwritable { reason, .. }) if reason == part)
}
