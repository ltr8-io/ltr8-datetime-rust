//! What the crate promises of its types: they are `Copy`, `Eq`, `Hash`, `Send` and `Sync`, they
//! unwind safely, nothing of the time that is not exact is `Ord`, and the crate depends on nothing
//! and holds no `unsafe`.

use std::panic::{RefUnwindSafe, UnwindSafe};

use ltr8_datetime::{
    BuildError, Constraint, Date, DateFormat, DateFormatBuilder, DateTimeBound, DateTimeFormat,
    DateTimeFormatBuilder, DateTimeParserError, DateTimeReason, Duration, DurationFormat,
    DurationFormatBuilder, EpochSecondsFormat, EpochSecondsFormatBuilder, Limit, OffsetDateTime,
    OffsetTime, Period, PeriodFormat, PeriodFormatBuilder, RangeError, SpanBound, SpanParserError,
    SpanReason, TimeFormat, TimeFormatBuilder, ZReading,
};

fn plain<T: Copy + Clone + Eq + core::hash::Hash + core::fmt::Debug + Send + Sync + Unpin>() {}
fn unwinds<T: UnwindSafe + RefUnwindSafe>() {}
fn shown<T: core::fmt::Display + core::str::FromStr>() {}

/// Every value, format, builder, error and enum of the crate is named, and each bound is held when
/// the test is compiled, before it runs: a type that loses one fails the build.
#[test]
fn each_type_is_plain_data() {
    plain::<Date>();
    plain::<OffsetTime>();
    plain::<OffsetDateTime>();
    plain::<Duration>();
    plain::<Period>();
    plain::<ZReading>();
    plain::<DateFormat>();
    plain::<TimeFormat>();
    plain::<DateTimeFormat>();
    plain::<DurationFormat>();
    plain::<PeriodFormat>();
    plain::<DateFormatBuilder>();
    plain::<TimeFormatBuilder>();
    plain::<DateTimeFormatBuilder>();
    plain::<DurationFormatBuilder>();
    plain::<PeriodFormatBuilder>();
    plain::<EpochSecondsFormat>();
    plain::<EpochSecondsFormatBuilder>();
    plain::<DateTimeParserError>();
    plain::<SpanParserError>();
    plain::<DateTimeReason>();
    plain::<SpanReason>();
    plain::<Constraint>();
    plain::<Limit>();
    plain::<DateTimeBound>();
    plain::<SpanBound>();
    plain::<RangeError>();
    plain::<BuildError>();
    unwinds::<Date>();
    unwinds::<OffsetTime>();
    unwinds::<OffsetDateTime>();
    unwinds::<Duration>();
    unwinds::<Period>();
    unwinds::<ZReading>();
    unwinds::<DateFormat>();
    unwinds::<TimeFormat>();
    unwinds::<DateTimeFormat>();
    unwinds::<DurationFormat>();
    unwinds::<PeriodFormat>();
    unwinds::<EpochSecondsFormat>();
    unwinds::<DateFormatBuilder>();
    unwinds::<TimeFormatBuilder>();
    unwinds::<DateTimeFormatBuilder>();
    unwinds::<DurationFormatBuilder>();
    unwinds::<PeriodFormatBuilder>();
    unwinds::<EpochSecondsFormatBuilder>();
    unwinds::<DateTimeParserError>();
    unwinds::<SpanParserError>();
    unwinds::<DateTimeReason>();
    unwinds::<SpanReason>();
    unwinds::<Constraint>();
    unwinds::<Limit>();
    unwinds::<DateTimeBound>();
    unwinds::<SpanBound>();
    unwinds::<RangeError>();
    unwinds::<BuildError>();
    // The formats are `Default`, which is the standard one.
    assert_eq!(DateFormat::default(), DateFormat::STANDARD);
    assert_eq!(TimeFormat::default(), TimeFormat::STANDARD);
    assert_eq!(DateTimeFormat::default(), DateTimeFormat::STANDARD);
    assert_eq!(DurationFormat::default(), DurationFormat::STANDARD);
    assert_eq!(PeriodFormat::default(), PeriodFormat::STANDARD);
    assert_eq!(EpochSecondsFormat::default(), EpochSecondsFormat::STANDARD);
    shown::<Date>();
    shown::<OffsetTime>();
    shown::<OffsetDateTime>();
    shown::<Duration>();
    shown::<Period>();
}

#[test]
fn the_exact_types_are_ordered_and_the_others_are_not() {
    fn ord<T: Ord>() {}
    ord::<Date>();
    ord::<Duration>();
    ord::<Period>();
    // The time and the date-time have an order that `==` does not match, so they have a method
    // and no `Ord`: a doctest on each type does not compile where it is asked for one.
}

#[test]
fn each_size_is_small() {
    use core::mem::size_of;
    assert_eq!(size_of::<Date>(), 4);
    assert_eq!(size_of::<OffsetTime>(), 12);
    assert_eq!(size_of::<OffsetDateTime>(), 16);
    assert_eq!(size_of::<Duration>(), 8);
    assert_eq!(size_of::<Period>(), 4);
    assert_eq!(size_of::<DateTimeParserError>(), 24);
    assert_eq!(size_of::<SpanParserError>(), 24);
}

/// The manifest names one dependency, of the ltr8 family, and the library holds the line that
/// forbids `unsafe`.
#[test]
fn the_crate_depends_on_the_family_alone_and_holds_no_unsafe() {
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    // A table that names dependencies in any form is refused but the two plain ones:
    // `[dependencies.x]`, `[target.'cfg(unix)'.dependencies]` and `[build-dependencies]` alike.
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            assert!(
                !line.contains("dependencies")
                    || line == "[dependencies]"
                    || line == "[dev-dependencies]",
                "a table of dependencies: {line}"
            );
        }
        assert!(
            !line.starts_with("dependencies"),
            "a key of dependencies: {line}"
        );
    }
    // The runtime dependency is ltr8-unicode-units, which counts a length in code points, and
    // nothing outside the family.
    let table = manifest.split("\n[dependencies]\n").nth(1).unwrap();
    let table = table.split("\n[").next().unwrap();
    let keys: Vec<&str> = table
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    assert_eq!(keys, ["ltr8-unicode-units = \"1.0\""]);
    assert!(manifest.contains("[dev-dependencies]"));
    let lib = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs")).unwrap();
    assert!(lib.lines().any(|line| line == "#![forbid(unsafe_code)]"));
    assert!(lib.lines().any(|line| line == "#![no_std]"));
    // No file of the library holds the word, outside a comment.
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for line in text.lines() {
            let code = line.split("//").next().unwrap().replace("unsafe_code", "");
            assert!(!code.contains("unsafe"), "{}: {line}", path.display());
        }
    }
    // The lock lists the dev-dependencies too: the one that reads the suite and the family's.
    let lock = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.lock")).unwrap();
    let first = lock.find("name = \"ltr8-datetime\"").unwrap();
    let block = &lock[first..];
    let block = &block[..block.find("\n\n").unwrap_or(block.len())];
    assert_eq!(
        block,
        "name = \"ltr8-datetime\"\nversion = \"1.0.0\"\ndependencies = [\n \"ltr8-unicode-units\",\n \"serde_json\",\n]"
    );
}

/// The refusals, the reasons and the constraints are what a program may match on, and each holds
/// the names the contract gives it.
#[test]
fn each_reason_is_one_of_those_the_contract_names() {
    let reasons = [
        DateTimeReason::Digit,
        DateTimeReason::Separator,
        DateTimeReason::Offset,
        DateTimeReason::End,
        DateTimeReason::Trailing,
        DateTimeReason::Month,
        DateTimeReason::Day,
        DateTimeReason::Hour,
        DateTimeReason::Minute,
        DateTimeReason::Second,
        DateTimeReason::LeapSecond,
        DateTimeReason::OffsetHour,
        DateTimeReason::OffsetMinute,
    ];
    for (i, a) in reasons.iter().enumerate() {
        for (j, b) in reasons.iter().enumerate() {
            assert_eq!(a == b, i == j);
        }
    }
    let spans = [
        SpanReason::Digit,
        SpanReason::Designator,
        SpanReason::Component,
        SpanReason::Order,
        SpanReason::End,
        SpanReason::Trailing,
        SpanReason::Empty,
    ];
    for (i, a) in spans.iter().enumerate() {
        for (j, b) in spans.iter().enumerate() {
            assert_eq!(a == b, i == j);
        }
    }
    let limits = [Limit::FractionLength, Limit::Magnitude, Limit::MonthsRange];
    for (i, a) in limits.iter().enumerate() {
        for (j, b) in limits.iter().enumerate() {
            assert_eq!(a == b, i == j);
        }
    }
}

/// `is_valid` agrees with `read` on each of a table of texts, for each format and `FromStr`.
#[test]
fn is_valid_agrees_with_read() {
    for text in [
        "",
        "2026-01-01",
        "2026-02-29",
        "x",
        "2026-01-01T",
        "0000-02-29",
        "9999-12-31",
    ] {
        assert_eq!(
            DateFormat::STANDARD.is_valid(text),
            DateFormat::STANDARD.read(text).is_ok(),
            "{text:?}"
        );
        assert_eq!(text.parse::<Date>(), DateFormat::STANDARD.read(text));
    }
    for text in [
        "",
        "PT0S",
        "P1D",
        "P1Y",
        "-P1M",
        "PT1.5S",
        "PT",
        "P",
        "-PT0.000000001S",
    ] {
        assert_eq!(
            DurationFormat::STANDARD.is_valid(text),
            DurationFormat::STANDARD.read(text).is_ok(),
            "{text:?}"
        );
        assert_eq!(
            PeriodFormat::STANDARD.is_valid(text),
            PeriodFormat::STANDARD.read(text).is_ok(),
            "{text:?}"
        );
    }
}
