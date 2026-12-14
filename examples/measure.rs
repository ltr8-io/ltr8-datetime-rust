//! Measures reads and writes: `measure <what>`, where `what` is one of the names below. Run it in
//! release mode, under `/usr/bin/time -l` on macOS or `-v` on Linux for the peak memory.
//!
//! - `date`, `time`, `date-time`: the longest text of each, `2026-12-31`,
//!   `23:59:59.999999999+23:59` and the two joined, and `date-time-short`: `2026-01-01T00:00:00Z`.
//! - `duration`, `period`: a text of 64 octets, the default limit, of components that carry the
//!   most work: leading zeros that every digit of which is added, so that no digit is skipped.
//! - `duration-512`, `period-512`: the same at the upper bound, 512 octets.
//! - `duration-nines-512`, `period-nines-512`: 509 nines, refused for their magnitude;
//!   `duration-mixed-512`: zeros before each of four parts.
//! - `duration-parts`: `P1DT2H3M4.567890123S`, a text of every part, and `duration-large`:
//!   `PT2562047H47M16.854775807S`, the greatest.
//! - `fault-date-time`, `fault-duration-512`, `fault-period-512`: a fault at the last octet.
//! - `refuse-length`: a text of 1 GiB of zero bytes, refused for its size alone, never touched.
//! - `write-date-time`, `write-duration`, `write-period`: the text of a value, to a sink that holds
//!   nothing.
//! - `instant`: the nanoseconds since the epoch of a date-time.

use std::env;
use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;

use ltr8_datetime::{
    Date, Duration, DurationParser, OffsetDateTime, OffsetTime, Period, PeriodParser,
};

fn main() {
    let args: Vec<String> = env::args().collect();
    let [_, what] = &args[..] else {
        panic!("measure <what>")
    };
    let duration_512 = DurationParser::builder().max_length(512).build().unwrap();
    let period_512 = PeriodParser::builder().max_length(512).build().unwrap();
    let zeros = |length: usize, head: &str, tail: &str| {
        format!(
            "{head}{}{tail}",
            "0".repeat(length - head.len() - tail.len())
        )
    };
    let (answer, nanos) = match what.as_str() {
        "date" => {
            let text = "2026-12-31";
            run(2_000_000, || Date::parse(text), |a| format!("{a:?}"))
        }
        "time" => {
            let text = "23:59:59.999999999+23:59";
            run(2_000_000, || OffsetTime::parse(text), |a| format!("{a:?}"))
        }
        "date-time" => {
            let text = "2026-12-31T23:59:59.999999999+23:59";
            run(
                2_000_000,
                || OffsetDateTime::parse(text),
                |a| format!("{a:?}"),
            )
        }
        "date-time-short" => {
            let text = "2026-01-01T00:00:00Z";
            run(
                2_000_000,
                || OffsetDateTime::parse(text),
                |a| format!("{a:?}"),
            )
        }
        "duration" => {
            let text = zeros(64, "PT", "5S");
            run(200_000, || Duration::parse(&text), |a| format!("{a:?}"))
        }
        "period" => {
            let text = zeros(64, "P", "5M");
            run(200_000, || Period::parse(&text), |a| format!("{a:?}"))
        }
        "duration-512" => {
            let text = zeros(512, "PT", "5S");
            run(100_000, || duration_512.parse(&text), |a| format!("{a:?}"))
        }
        "period-512" => {
            let text = zeros(512, "P", "5M");
            run(100_000, || period_512.parse(&text), |a| format!("{a:?}"))
        }
        "duration-nines-512" => {
            // The sum passes its limit at the first digit, and the component is read to its end.
            let text = format!("PT{}S", "9".repeat(509));
            run(100_000, || duration_512.parse(&text), |a| format!("{a:?}"))
        }
        "period-nines-512" => {
            let text = format!("P{}M", "9".repeat(510));
            run(100_000, || period_512.parse(&text), |a| format!("{a:?}"))
        }
        "duration-mixed-512" => {
            // Zeros then a value at the greatest, in every part that takes digits.
            let text = format!(
                "P{}1DT{}2H{}3M{}4.5S",
                "0".repeat(100),
                "0".repeat(100),
                "0".repeat(100),
                "0".repeat(100)
            );
            run(100_000, || duration_512.parse(&text), |a| format!("{a:?}"))
        }
        "duration-parts" => {
            let text = "P1DT2H3M4.567890123S";
            run(2_000_000, || Duration::parse(text), |a| format!("{a:?}"))
        }
        "duration-large" => {
            let text = "PT2562047H47M16.854775807S";
            run(2_000_000, || Duration::parse(text), |a| format!("{a:?}"))
        }
        "fault-date-time" => {
            let text = "2026-12-31T23:59:59.999999999+23:5x";
            run(
                2_000_000,
                || OffsetDateTime::parse(text),
                |a| format!("{a:?}"),
            )
        }
        "fault-duration-512" => {
            let text = zeros(512, "PT", "5x");
            run(100_000, || duration_512.parse(&text), |a| format!("{a:?}"))
        }
        "fault-period-512" => {
            let text = zeros(512, "P", "5x");
            run(100_000, || period_512.parse(&text), |a| format!("{a:?}"))
        }
        "refuse-length" => {
            let text = vec![0u8; 1 << 30];
            run(2_000_000, || Duration::parse(&text), |a| format!("{a:?}"))
        }
        "write-date-time" => {
            let value = OffsetDateTime::parse("2026-12-31T23:59:59.999999999+23:59").unwrap();
            run(2_000_000, || sink(&value), |a| format!("{a} octets"))
        }
        "write-duration" => {
            let value = Duration::parse("-PT2562047H47M16.854775807S").unwrap();
            run(2_000_000, || sink(&value), |a| format!("{a} octets"))
        }
        "write-period" => {
            let value = Period::parse("-P178956970Y8M").unwrap();
            run(2_000_000, || sink(&value), |a| format!("{a} octets"))
        }
        "instant" => {
            let value = OffsetDateTime::parse("2026-12-31T23:59:59.999999999+23:59").unwrap();
            run(2_000_000, || value.epoch_nanoseconds(), |a| format!("{a}"))
        }
        other => panic!("{other} is no measure"),
    };
    println!("{what}: {answer}, {nanos:.1} ns");
}

/// A writer that holds nothing and counts, so that the clock holds the formatting alone.
fn sink(value: &impl std::fmt::Display) -> usize {
    struct Count(usize);
    impl Write for Count {
        fn write_str(&mut self, text: &str) -> std::fmt::Result {
            self.0 += text.len();
            Ok(())
        }
    }
    let mut count = Count(0);
    write!(count, "{value}").unwrap();
    count.0
}

/// The time of one call, the best of five runs of `turns` calls each. The answer is shown after
/// the clock has stopped, and is of the last call, and the caller's closure is checked before it.
fn run<T>(turns: u32, mut call: impl FnMut() -> T, show: impl Fn(&T) -> String) -> (String, f64) {
    let mut best = f64::MAX;
    let mut last = None;
    let answer = show(&call());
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
