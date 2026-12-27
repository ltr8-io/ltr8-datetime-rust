//! Measures reads and writes: `measure <what>`, where `what` is one of the names below. Run it in
//! release mode, under `/usr/bin/time -l` on macOS or `-v` on Linux for the peak memory.
//!
//! - `date`, `time`, `date-time`: the longest text of each, `2026-12-31`,
//!   `23:59:59.999999999+23:59` and the two joined, and `date-time-short`: `2026-01-01T00:00:00Z`.
//! - `duration`, `period`: a text of 64 octets, the default limit, of components that carry the
//!   most work: leading zeros that every digit of which is added, so that no digit is skipped.
//! - `duration-512`, `period-512`: the same at the upper bound, 512 octets.
//! - `duration-nines-512`, `period-nines-512`: 509 nines, refused for their magnitude;
//!   `duration-mixed-512`: a text of 412 octets, 100 zeros before each of four parts.
//! - `duration-parts`: `P1DT2H3M4.567890123S`, a text of every part, and `duration-large`:
//!   `PT2562047H47M16.854775807S`, the greatest.
//! - `fault-date-time`, `fault-duration-512`, `fault-period-512`: a fault at the last octet.
//! - `refuse-length`: a text of 1 GiB of zero bytes, refused for its size alone by the quiet read,
//!   never touched.
//! - `refuse-length-band`: a text of 256 octets of `0`, which is past the limit of 64 and not more
//!   than four times it, so that the count of code points reads it, as far as the answer needs.
//!   `refuse-length-band-wide`: the dearest of them, 63 characters of four octets and `xyz`.
//! - `write-date-time`, `write-duration`, `write-period`: the text of a value, by the standard
//!   format's write, to a `String` that has room for it.
//! - `instant`: the nanoseconds since the epoch of a date-time.
//! - `epoch-seconds`, `write-epoch-seconds`: the count `-62167219200`, the longest the standard
//!   format admits, read and written; `epoch-seconds-zeros-512`: 511 zeros and a `7`, read with
//!   leading zeros allowed at the upper bound; `epoch-date-time`: the date-time of a count.

use std::env;
use std::hint::black_box;
use std::time::Instant;

use ltr8_datetime::{
    DateFormat, DurationFormat, EpochSecondsFormat, OffsetDateTime, OffsetDateTimeFormat,
    OffsetTimeFormat, PeriodFormat,
};

fn main() {
    let args: Vec<String> = env::args().collect();
    let [_, what] = &args[..] else {
        panic!("measure <what>")
    };
    let duration_512 = DurationFormat::builder().max_length(512).build().unwrap();
    let period_512 = PeriodFormat::builder().max_length(512).build().unwrap();
    let zeros = |length: usize, head: &str, tail: &str| {
        format!(
            "{head}{}{tail}",
            "0".repeat(length - head.len() - tail.len())
        )
    };
    let expected = expected(what);
    let mut out = String::with_capacity(64);
    let (answer, nanos) = match what.as_str() {
        "date" => {
            let text = "2026-12-31";
            run(
                expected,
                2_000_000,
                || DateFormat::STANDARD.read(text),
                |a| format!("{a:?}"),
            )
        }
        "time" => {
            let text = "23:59:59.999999999+23:59";
            run(
                expected,
                2_000_000,
                || OffsetTimeFormat::STANDARD.read(text),
                |a| format!("{a:?}"),
            )
        }
        "date-time" => {
            let text = "2026-12-31T23:59:59.999999999+23:59";
            run(
                expected,
                2_000_000,
                || OffsetDateTimeFormat::STANDARD.read(text),
                |a| format!("{a:?}"),
            )
        }
        "date-time-short" => {
            let text = "2026-01-01T00:00:00Z";
            run(
                expected,
                2_000_000,
                || OffsetDateTimeFormat::STANDARD.read(text),
                |a| format!("{a:?}"),
            )
        }
        "duration" => {
            let text = zeros(64, "PT", "5S");
            run(
                expected,
                200_000,
                || DurationFormat::STANDARD.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "period" => {
            let text = zeros(64, "P", "5M");
            run(
                expected,
                200_000,
                || PeriodFormat::STANDARD.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "duration-512" => {
            let text = zeros(512, "PT", "5S");
            run(
                expected,
                100_000,
                || duration_512.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "period-512" => {
            let text = zeros(512, "P", "5M");
            run(
                expected,
                100_000,
                || period_512.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "duration-nines-512" => {
            // The sum passes its limit at the first digit, and the component is read to its end.
            let text = format!("PT{}S", "9".repeat(509));
            run(
                expected,
                100_000,
                || duration_512.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "period-nines-512" => {
            let text = format!("P{}M", "9".repeat(510));
            run(
                expected,
                100_000,
                || period_512.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "duration-mixed-512" => {
            // A hundred zeros before each of four parts, which is 412 octets.
            let text = format!(
                "P{}1DT{}2H{}3M{}4.5S",
                "0".repeat(100),
                "0".repeat(100),
                "0".repeat(100),
                "0".repeat(100)
            );
            run(
                expected,
                100_000,
                || duration_512.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "duration-parts" => {
            let text = "P1DT2H3M4.567890123S";
            run(
                expected,
                2_000_000,
                || DurationFormat::STANDARD.read(text),
                |a| format!("{a:?}"),
            )
        }
        "duration-large" => {
            let text = "PT2562047H47M16.854775807S";
            run(
                expected,
                2_000_000,
                || DurationFormat::STANDARD.read(text),
                |a| format!("{a:?}"),
            )
        }
        "fault-date-time" => {
            let text = "2026-12-31T23:59:59.999999999+23:5x";
            run(
                expected,
                2_000_000,
                || OffsetDateTimeFormat::STANDARD.read(text),
                |a| format!("{a:?}"),
            )
        }
        "fault-duration-512" => {
            let text = zeros(512, "PT", "5x");
            run(
                expected,
                100_000,
                || duration_512.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "fault-period-512" => {
            let text = zeros(512, "P", "5x");
            run(
                expected,
                100_000,
                || period_512.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "refuse-length" => {
            let text = vec![0u8; 1 << 30];
            run(
                expected,
                2_000_000,
                || DurationFormat::STANDARD.try_read(&text),
                |a| format!("{a:?}"),
            )
        }
        "refuse-length-band" => {
            let text = "0".repeat(256);
            run(
                expected,
                2_000_000,
                || DurationFormat::STANDARD.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "refuse-length-band-wide" => {
            let text = format!("{}xyz", "\u{1F600}".repeat(63));
            run(
                expected,
                2_000_000,
                || DurationFormat::STANDARD.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "write-date-time" => {
            let value = OffsetDateTimeFormat::STANDARD
                .read("2026-12-31T23:59:59.999999999+23:59")
                .unwrap();
            run(
                expected,
                2_000_000,
                || {
                    out.clear();
                    OffsetDateTimeFormat::STANDARD
                        .write(&mut out, value)
                        .unwrap();
                    out.len()
                },
                |a| format!("{a} octets"),
            )
        }
        "write-duration" => {
            let value = DurationFormat::STANDARD
                .read("-PT2562047H47M16.854775807S")
                .unwrap();
            run(
                expected,
                2_000_000,
                || {
                    out.clear();
                    DurationFormat::STANDARD.write(&mut out, value).unwrap();
                    out.len()
                },
                |a| format!("{a} octets"),
            )
        }
        "write-period" => {
            let value = PeriodFormat::STANDARD.read("-P178956970Y8M").unwrap();
            run(
                expected,
                2_000_000,
                || {
                    out.clear();
                    PeriodFormat::STANDARD.write(&mut out, value).unwrap();
                    out.len()
                },
                |a| format!("{a} octets"),
            )
        }
        "instant" => {
            let value = OffsetDateTimeFormat::STANDARD
                .read("2026-12-31T23:59:59.999999999+23:59")
                .unwrap();
            run(
                expected,
                2_000_000,
                || value.epoch_nanoseconds(),
                |a| format!("{a}"),
            )
        }
        "epoch-seconds" => run(
            expected,
            2_000_000,
            || EpochSecondsFormat::STANDARD.read("-62167219200"),
            |a| format!("{a:?}"),
        ),
        "epoch-seconds-zeros-512" => {
            let zeros = EpochSecondsFormat::builder()
                .allow_leading_zeros(true)
                .max_length(512)
                .build()
                .unwrap();
            let text = format!("{}7", "0".repeat(511));
            run(
                expected,
                100_000,
                || zeros.read(&text),
                |a| format!("{a:?}"),
            )
        }
        "write-epoch-seconds" => run(
            expected,
            2_000_000,
            || {
                out.clear();
                EpochSecondsFormat::STANDARD
                    .write(&mut out, -62_167_219_200)
                    .unwrap();
                out.len()
            },
            |a| format!("{a} octets"),
        ),
        "epoch-date-time" => run(
            expected,
            2_000_000,
            || OffsetDateTime::from_epoch_seconds(black_box(253_402_300_799)),
            |a| format!("{}", a.unwrap()),
        ),
        other => panic!("{other} is no measure"),
    };
    println!("{what}: {answer}, {nanos:.1} ns");
}

/// The time of one call, the best of five runs of `turns` calls each. The answer is shown after
/// the clock has stopped, and is of the last call. The first answer is compared with the one
/// that is expected before the clock starts.
fn run<T>(
    expected: &str,
    turns: u32,
    mut call: impl FnMut() -> T,
    show: impl Fn(&T) -> String,
) -> (String, f64) {
    let mut best = f64::MAX;
    let mut last = None;
    let answer = show(&call());
    assert_eq!(
        answer, expected,
        "the answer is not the one that was asked for"
    );
    for _ in 0..5 {
        last = None;
        let start = Instant::now();
        for turn in 0..turns {
            let answer = black_box(call());
            if turn + 1 == turns {
                last = Some(answer);
            }
        }
        best = best.min(start.elapsed().as_nanos() as f64 / f64::from(turns));
    }
    assert_eq!(show(&last.expect("a call")), answer, "the answer changed");
    let shown = if answer.len() > 90 {
        format!("{}...", &answer[..90])
    } else {
        answer
    };
    (shown, best)
}

/// What each measure's call answers, written out and not taken from the call.
fn expected(what: &str) -> &'static str {
    match what {
        "date" => "Ok(Date { year: 2026, month: 12, day: 31 })",
        "time" => {
            "Ok(OffsetTime { hour: 23, minute: 59, second: 59, nanosecond: 999999999, \
             offset_minutes: 1439, unknown_offset: false })"
        }
        "date-time" => {
            "Ok(OffsetDateTime { date: Date { year: 2026, month: 12, day: 31 }, time: OffsetTime { \
             hour: 23, minute: 59, second: 59, nanosecond: 999999999, offset_minutes: 1439, \
             unknown_offset: false } })"
        }
        "date-time-short" => {
            "Ok(OffsetDateTime { date: Date { year: 2026, month: 1, day: 1 }, time: OffsetTime { \
             hour: 0, minute: 0, second: 0, nanosecond: 0, offset_minutes: 0, \
             unknown_offset: true } })"
        }
        "duration" | "duration-512" => "Ok(Duration { nanoseconds: 5000000000 })",
        "period" | "period-512" => "Ok(Period { months: 5 })",
        "duration-nines-512" => {
            "Err(Limit { limit: Magnitude, bound: 9223372036854775807, index: 2 })"
        }
        "period-nines-512" => "Err(Limit { limit: MonthsRange, bound: 2147483647, index: 1 })",
        "duration-mixed-512" => "Ok(Duration { nanoseconds: 93784500000000 })",
        "duration-parts" => "Ok(Duration { nanoseconds: 93784567890123 })",
        "duration-large" => "Ok(Duration { nanoseconds: 9223372036854775807 })",
        "fault-date-time" => "Err(Syntax { reason: Digit, index: 34 })",
        "fault-duration-512" | "fault-period-512" => {
            "Err(Syntax { reason: Designator, index: 511 })"
        }
        "refuse-length" => "None",
        "refuse-length-band" => "Err(Length { constraint: MaxLength, count: 256, bound: 64 })",
        "refuse-length-band-wide" => "Err(Length { constraint: MaxLength, count: 66, bound: 64 })",
        "write-date-time" => "35 octets",
        "write-duration" => "27 octets",
        "write-period" => "14 octets",
        "instant" => "1798675259999999999",
        "epoch-seconds" => "Ok(-62167219200)",
        "epoch-seconds-zeros-512" => "Ok(7)",
        "write-epoch-seconds" => "12 octets",
        "epoch-date-time" => "9999-12-31T23:59:59Z",
        other => panic!("{other} is no measure"),
    }
}
