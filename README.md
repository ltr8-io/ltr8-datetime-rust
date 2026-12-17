# ltr8-datetime-rust

`ltr8-datetime` is a Rust library that reads and writes a date, a time with its offset, a date-time
with its offset, a duration and a period. The first three are
[RFC 3339](https://www.rfc-editor.org/rfc/rfc3339)'s. The duration is XML Schema 1.1 Part 2's
`dayTimeDuration`, with RFC 3339 appendix A's `dur-week` added, and the period is its
`yearMonthDuration`. It reads a text strictly and refuses it with a reason and a place. It has one
dependency, of the same family, `ltr8-unicode-units`, which counts a length in code points. It needs
no standard library, but it needs `alloc` through that dependency, and so a `no_std` program needs
a global allocator. It uses no `unsafe`.

It is the Rust port of the ltr8-datetime project, one library in several languages, whose hub is
[ltr8-io/ltr8-datetime](https://github.com/ltr8-io/ltr8-datetime). The documentation of the ltr8
libraries is published at https://ltr8.io.

## Install

```sh
cargo add ltr8-datetime
```

Or in `Cargo.toml`:

```toml
[dependencies]
ltr8-datetime = "1.0"
```

## Use

```rust
use ltr8_datetime::{
    Constraint, Date, DateTimeParserError, DateTimeReason, Duration, DurationParser, OffsetDateTime,
    OffsetDateTimeParser, Period, SpanParserError, ZReading,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A date-time is read to its fields. The offset is kept as written, in minutes.
    let moment = OffsetDateTime::parse("2026-12-15T09:30:00.25+10:00")?;
    assert_eq!(moment.date(), Date::new(2026, 12, 15)?);
    assert_eq!(moment.time().nanosecond(), 250_000_000);
    assert_eq!(moment.time().offset_minutes(), 600);
    // The text is written in the fewest digits, and `Z` where the offset is not known.
    assert_eq!(OffsetDateTime::parse("2026-12-15T09:30:00.250000000z")?.to_string(),
               "2026-12-15T09:30:00.25Z");
    // `Z` says that the time is known in UTC and the offset to local time is not (RFC 9557), as
    // `-00:00` does. `+00:00` is a known offset of 0, and a value of its own.
    let unknown = OffsetDateTime::parse("2026-12-15T09:30:00Z")?;
    assert!(unknown.time().unknown_offset());
    assert_eq!(unknown, OffsetDateTime::parse("2026-12-15T09:30:00-00:00")?);
    assert_ne!(unknown, OffsetDateTime::parse("2026-12-15T09:30:00+00:00")?);
    // RFC 3339 as first written reads `Z` as a known 0, and a parser can be told to. The text is
    // written under the same reading to give back what it said.
    let first = OffsetDateTimeParser::builder().z_reading(ZReading::Rfc3339).build()?;
    let known = first.parse("2026-12-15T09:30:00Z")?;
    assert!(!known.time().unknown_offset());
    assert_eq!(known.text(ZReading::Rfc3339).to_string(), "2026-12-15T09:30:00Z");
    assert_eq!(known.to_string(), "2026-12-15T09:30:00+00:00");

    // Two values are equal where their fields are, so `Z` and `+00:00` are two values. Two instants
    // are compared by name.
    let a = OffsetDateTime::parse("2026-01-31T23:30:00-01:00")?;
    let b = OffsetDateTime::parse("2026-02-01T00:30:00Z")?;
    assert_ne!(a, b);
    assert_eq!(a.cmp_instant(&b), core::cmp::Ordering::Equal);
    assert_eq!(a.epoch_nanoseconds(), b.epoch_nanoseconds());

    // A duration is a signed count of nanoseconds, and a period a signed count of months.
    assert_eq!(Duration::parse("P1DT30M")?.nanoseconds(), 88_200_000_000_000);
    assert_eq!(Duration::parse("P3W")?.to_string(), "PT504H");
    assert_eq!(Period::parse("P1Y6M")?.months(), 18);
    assert_eq!(Period::parse("P18M")?.to_string(), "P1Y6M");

    // A text that is refused has a reason and a byte index, and nothing of the text.
    let refused = Date::parse("2026-02-30").unwrap_err();
    assert!(matches!(
        refused,
        DateTimeParserError::Syntax { reason: DateTimeReason::Day, index: 8, .. }
    ));
    assert_eq!(refused.to_string(), "a day that the month does not have, at byte 8");

    // A parser limits what it reads: whole seconds, from zero to a day, and no more than 32 code
    // points.
    let parser = DurationParser::builder()
        .max_length(32)
        .fraction_digits(0)
        .min(Duration::parse("PT0S")?)
        .max(Duration::parse("P1D")?)
        .build()?;
    assert!(parser.is_valid("PT90M"));
    assert!(matches!(
        parser.parse("P2D"),
        Err(SpanParserError::Constraint { constraint: Constraint::Max, .. })
    ));
    assert!(matches!(
        parser.parse("-P9D"),
        Err(SpanParserError::Constraint { constraint: Constraint::Min, .. })
    ));
    Ok(())
}
```

### The option a value breaks

A refusal by an option holds no value, since a refusal holds nothing of the text. A program that
wants the value reads with no option and asks the parser which option it breaks:

```rust
use ltr8_datetime::{Constraint, Date, DateParser};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let parser = DateParser::builder().min(Date::new(2026, 1, 1)?).build()?;
    let date = Date::parse("2025-12-31")?;
    assert_eq!(parser.violation(&date), Some(Constraint::Min));
    Ok(())
}
```

## The public surface

| Item | What it is |
|---|---|
| `Date` | A calendar date, year 0000 to 9999. `new(year, month, day)`, `year()`, `month()`, `day()`, `Ord` |
| `OffsetTime` | A time of day with its offset, in nanoseconds. `new(hour, minute, second, nanosecond, offset_minutes, unknown_offset)`, the fields by name, `cmp_utc(&other)`, `text(z_reading)` |
| `OffsetDateTime` | A `Date` and an `OffsetTime`. `new(date, time)`, `date()`, `time()`, `epoch_nanoseconds()`, `cmp_instant(&other)`, `text(z_reading)` |
| `ZReading` | How a `Z` is read and written: `Rfc9557`, the default, or `Rfc3339`. `Written<T>` is what `text` gives, which `Display` writes |
| `Duration` | A signed length of time, to the nanosecond, up to 2^63 - 1 either way. `from_nanoseconds(n)`, `nanoseconds()`, `Ord` |
| `Period` | A signed number of months, a whole `i32`. `from_months(n)`, `months()`, `Ord` |
| `T::parse(text)`, `T::is_valid(text)`, `FromStr`, `Display` | On each of the five: the read with the default options, whether a text is one, and the text of a value |
| `DateParser`, `OffsetTimeParser`, `OffsetDateTimeParser`, `DurationParser`, `PeriodParser`, each with `ANY`, `builder()` and a `...Builder` | A reader with options: the bounds `min`, `exclusive_min`, `max`, `exclusive_max`; on a time, a date-time and a duration `fraction_digits`; on a time and a date-time `z_reading`; on a duration and a period `min_length`, `max_length` and `multiple_of`; and `build()` |
| `parser.parse(text)`, `parser.is_valid(text)`, `parser.violation(&value)` | The read, whether, and the option that a value breaks, or none |
| `DateTimeParserError`, `DateTimeReason`, `SpanParserError`, `SpanReason`, `Constraint`, `Limit`, `RangeError`, `BuildError` | Why a text is refused, which option is broken, which limit is passed, why a value cannot be made, and why options make no parser |

A text is anything that gives its bytes, `T: AsRef<[u8]> + ?Sized`: a `str`, a `String`, or octets
that are no UTF-8. An index counts bytes and stands before a character; a range of a larger text is
read from a slice of it, and an index then counts from the slice's start. A read that answers
nothing where it refuses is `parse(text).ok()`.

Every value is a type of this library's own, since the host has none that holds all of them
exactly: `std::time::Duration` has no negative, and none holds a period. `Duration` converts to and
from `core::time::Duration` by `TryFrom`, which refuses what the other cannot hold. A time and a
date-time are not `Ord`, since an order that agrees with `==` would put `Z` and `+00:00` apart and
two instants that are one apart too; `cmp_utc` and `cmp_instant` are the orders of the contract.
Every type is `Copy`, `Eq` and `Hash`, and every constructor, parser and setter is `const`, so a
`static` holds a parser that uses every option.

## What is read

- **A date** is `YYYY-MM-DD` of the proleptic Gregorian calendar, the year 0000 a leap year.
- **A time** is `hh:mm:ss`, a fraction of one to nine digits, and an offset: `Z` or `z`, or a sign
  and `hh:mm`, to 23:59 either side. An offset of 0 is a known 0 or the unknown offset, as the
  reading of `Z` says (below). A second of 60, a leap second, is refused (`LeapSecond`), and a
  fraction of ten digits or more passes the limit `FractionLength` at its tenth digit.
- **A date-time** is a date, `T` or `t`, and a time. A space or a text of a date alone is refused.
- **A duration** is `[-]P` and either a week alone (`nW`) or an optional `nD` and an optional `T`
  with `nH`, `nM` and `nS` in that order, in whole numbers but for the fraction of the seconds,
  which is of up to nine digits. Weeks and days count as 7 and 24 hours. It is written in hours,
  with the weeks and the days carried: `P3W` is `PT504H`, and zero is `PT0S`. Its value is a number
  of nanoseconds from -(2^63 - 1) to 2^63 - 1, and a text past it passes the limit `Magnitude` at
  the first digit of the component that passes it.
- **A period** is `[-]P` and `nY`, `nM`, in that order, in whole numbers. Its value is a number of
  months, from -2^31 to 2^31 - 1, and a text past it passes the limit `MonthsRange`. It is written
  as years and months, and zero is `P0M`.

The fields are judged left to right, and the first fault is the one given: the form, then a
fraction of too many digits, then the month, the day, the hour, the minute, the second, the offset's
hour and its minute. The library judges every octet itself and calls no function of the host that
reads more than the standard does.

**Where the library parts from RFC 3339.** It refuses two things that the RFC admits: a leap second,
whose example `1990-12-31T23:59:60Z` is the RFC's own (section 5.8), and a fraction of ten digits or
more, which `time-secfrac` admits. Its duration and period are not the RFC's appendix A forms: that
appendix's `duration` has no sign, no fraction and no `PT1H1S`, and its `period` is an interval
between two points. A duration here is the exact one, of time, and a period is of calendar months: a
duration with a year or a month in it is no duration, and is a `Component` refusal. The order of two
times is by time of day at UTC, modulo a day, and of two date-times by instant, which the offset can
carry before year 0000 or past year 9999: `epoch_nanoseconds` is an `i128` for that.

## The reading of `Z`

An offset is a known number of minutes, 0 included, or the unknown offset: the time is known in
UTC, and the offset to local time is not. RFC 3339 section 4.3, as first written, gives `-00:00` to
the unknown offset, and says that `Z` and `+00:00` imply that UTC is the preferred reference.
[RFC 9557](https://www.rfc-editor.org/rfc/rfc9557) section 2.2 revises it: `Z` says that UTC is
known and the local offset is not, and `+00:00` alone says that UTC is the preferred reference. A
trailing `Z` has two meanings, so the reading is a setting, `z_reading`, of the parser of a time and
of a date-time, and of the writer. The default is the later text's, `ZReading::Rfc9557`.

| Text | `Rfc9557` (the default) | `Rfc3339` |
|---|---|---|
| `Z`, `z` | the unknown offset | a known 0 |
| `+00:00` | a known 0 | a known 0 |
| `-00:00` | the unknown offset | the unknown offset |

| Value | `Rfc9557` (the default) | `Rfc3339` |
|---|---|---|
| the unknown offset | `Z` | `-00:00` |
| a known 0 | `+00:00` | `Z` |

Every other offset is read and written as `+hh:mm` or `-hh:mm` under both. No setting refuses a
text, and the reason and the index of every refusal are the same under both. The instant, every
order and every bound are the same whichever the offset is.

**What follows.** Under the default `Z` and `+00:00` are two values, and `==` tells them apart,
while `Z` and `-00:00` are one. Almost every date-time in use ends in `Z`, so almost every value
that is read holds the unknown offset. A caller who needs RFC 3339's reading sets
`z_reading(ZReading::Rfc3339)`, and then `Z` and `+00:00` are one value.

**The writer.** `to_string()` and `Display` write under `Rfc9557`. `time.text(z_reading)` and
`date_time.text(z_reading)` write under either: they give a `Written`, which `Display` writes. A
value does not keep the reading it was read under, so a text read under one setting and written
under the same gives back the meaning of the text it was read from, and one read under one and
written under the other changes what the text says. A caller passes the parser's setting to the
writer.

**Making a value.** `OffsetTime::new(..., offset_minutes, unknown_offset)` takes the choice as an
argument, so a 0 is known or unknown as the caller says. The standard library has no type for a
time with an offset, and so this library converts none from a host's value; a conversion added
later follows the family's rule, that a bare instant is the unknown offset, an offset other than 0
is known, and a 0 that the host's value cannot tell from the unknown offset is the caller's to say.

## What it refuses

A refusal is a `DateTimeParserError` or a `SpanParserError`, the base of every refusal of a parse,
and one of three kinds: `Syntax { reason, index }`, a text that is no value; `Constraint {
constraint, bound }`, an option that refuses it; or `Limit { limit, bound, index }`, a text past a
bound that no option moves, which a caller meets by storing the value another way or reading it with
another reader. A date, a time or a date-time has no length limit, so a refused one may be a text of
any length, read to its end in time that grows with it. The reasons of a date, time and date-time
are `Digit`, `Separator`, `Offset`, `End`, `Trailing`, `Month`, `Day`, `Hour`, `Minute`, `Second`,
`LeapSecond`, `OffsetHour` and `OffsetMinute`. Those of a duration and a period are `Digit`,
`Designator`, `Component`, `Order`, `End`, `Trailing` and `Empty`. The limits are `FractionLength`,
`Magnitude` and `MonthsRange`, and a `Limit`'s `bound` is the figure passed: 9 digits, `i64::MAX`
nanoseconds, and `i32::MAX` or `i32::MIN` months. A `bound` of a `Constraint` is the length figure
held to, `min_length` or `max_length`, in code points, and `None` for every other option. Their
names and indexes are the same in every port, and the hub's cases hold them. A caller keeps a
default arm, since a later version may add a kind, as it may a reason.

**A refusal holds nothing of the text.** Its message, its `Debug` and its fields have the reason,
the index and the option, and never the text, so it is safe to log. A refusal of an option holds no
value; `violation` judges one that a caller has. `DateTimeParserError`, `SpanParserError` and each
reason are `#[non_exhaustive]`, and each is `Copy`. A minor version may add a reason or a
constraint; a caller that matches every one keeps a default arm.

**A value that is made, and not read,** is refused by `RangeError` where a field is out of range: a
day the month does not have, an hour of 24, an offset past 23:59, an unknown offset that is not
zero, a second of 60, `i64::MIN` nanoseconds, which has no negative.

## The limits

A duration or a period of more than 64 code points is refused, and a caller can raise the limit, to
512 at most. A code point is a character of any width, and each maximal subpart of octets that are
no UTF-8 counts one. The limit is the library's, and no standard's: a
text of more is a case for a parser of one's own. A date, a time and a date-time have a length of
their form, and no limit to set. A text of more than four times the limit in octets, or of fewer
octets than a `min_length`, is judged from its length alone, so one of any size is refused at once
and a text of 1 GiB that a caller holds is never touched. A text between is read as far as the count
needs.

| Option | Admits | Where it is not set |
|---|---|---|
| `min_length` | a duration or period text of at least this many code points, 0 or more | any length |
| `max_length` | a text of at most this many code points, 1 to 512 | 64 |
| `fraction_digits` | a fraction of no more places than this, 0 to 9 | nine |
| `min` | a value at the bound or after it | any value |
| `exclusive_min` | a value after the bound | any value |
| `max` | a value at the bound or before it | any value |
| `exclusive_max` | a value before the bound | any value |
| `multiple_of` | a duration or a period that is a multiple of a positive step | any value |
| `z_reading` | no value: how a time's or a date-time's `Z` is read, `Rfc9557` or `Rfc3339` | `Rfc9557` |

The options are judged in that order, a length before a fraction and a fraction before a bound, and
a bound before a step, and a text that is no duration or period is refused for that after its length
and before any option on its value. A time is bound by its time of day at UTC, a date-time by its
instant, a duration by its signed length and a period by its signed months. A multiple compares the
magnitude, so `-PT10S` is a multiple of `PT5S`.

Options make no parser where both `min` and `exclusive_min` or both `max` and `exclusive_max` are
set, where the lower bound is above the upper or is level with it where either is exclusive, where
`fraction_digits` is above 9, where `max_length` is 0 or above 512, where `min_length` is above
`max_length`, set or by default, or where `multiple_of` is not above zero. `build()` then gives a
`BuildError` that says which. Options that admit nothing make a parser. A `usize` cannot be below 0,
so the options of a negative length that other ports refuse cannot be written.

```rust
use ltr8_datetime::PeriodParser;

fn main() -> Result<(), ltr8_datetime::BuildError> {
    // A period of at most 512 code points, past the default of 64.
    let parser = PeriodParser::builder().max_length(512).build()?;
    assert!(parser.is_valid("P1Y"));
    Ok(())
}
```

## How much it costs

Measured with `examples/measure.rs`, in release mode, on an Apple M-series laptop, over many calls,
the best of five runs, with the answer checked before the clock starts and only the call timed.

| Call | Text | Time |
|---|---|---|
| a read | a date, `2026-12-31` | 7 ns |
| a read | a date-time, `2026-12-31T23:59:59.999999999+23:59` | 24 ns |
| a read | a duration of every part, `P1DT2H3M4.567890123S` | 26 ns |
| a read | the greatest duration, `PT2562047H47M16.854775807S` | 30 ns |
| a read | a duration or a period of 64 code points, led by zeros | 126 ns |
| a read, the dearest | a duration or a period of 512 code points, led by zeros | 1.1 µs |
| a refusal | a date-time, the fault at its last octet | 11 ns |
| a refusal | a duration of 512 code points, the fault at the last | 0.19 µs |
| a refusal | 509 nines, for their magnitude | 1.1 µs |
| a refusal for the length | a text of 1 GiB | 2.5 ns |
| a refusal for the length | a text of 256 octets of ASCII, counted | 56 ns |
| a refusal for the length | the dearest counted: 63 characters of four octets and `xyz`, 255 octets | 207 ns |
| a write | a date-time, a duration, a period | 53, 30, 21 ns |

The dearest text is a number of leading zeros: every digit is added to a sum that cannot overflow,
at about 2 ns an octet, and a text of the limit costs a microsecond. A fault found before the
number's end costs less, since a digit is added only once its component is known to be whole.

**Memory.** None. A read, a refusal and a judgement make no allocation, which a test counts, and a
value is 4 to 16 bytes: a date 4, a period 4, a duration 8, a time 12, a date-time 16. A
text is written to a buffer on the stack of 40 octets.

## Requirements

Rust 1.85 or later, edition 2024. The crate is `#![no_std]` and has one dependency,
`ltr8-unicode-units`, of the same family, which a test checks. It needs `alloc` through that
dependency, which this crate takes with its default `alloc` feature and which declares `extern crate
alloc`, so a `no_std` program needs a global allocator. The crate allocates nothing, and the
dependency's functions that it calls allocate nothing.

## Building

```sh
./scripts/fetch-references.sh    # the conformance suite the tests read, from the hub
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi
./scripts/test-lowest.sh    # the tests, on the oldest serde_json that Cargo.toml admits
./scripts/test-planted.sh   # the suite's reader fails on wrong answers planted in a copy
```

The build for `thumbv7m-none-eabi` needs `rustup target add thumbv7m-none-eabi`. The tests make a
text of 1 GiB of zero bytes, which is never touched. The suite is read from the hub at the commit
the script pins.

## Issues and contributions

Every port of the project answers the same questions. The ports agree on `MAJOR.MINOR`, and the
patch is each port's own, so every port at `1.0.x` gives the answers of the suite at `1.0`, but for
the [differences the hub
lists](https://github.com/ltr8-io/ltr8-datetime/blob/main/docs/differences.md).

A problem with this library, or with the project, is reported at the hub's
[issues](https://github.com/ltr8-io/ltr8-datetime/issues), whichever port it concerns. Pull
requests are not accepted here: the ports must answer alike, so a change is made by the project
across every port at once, from an issue at the hub, which a pull request to one port cannot do. The
hub's [CONTRIBUTING.md](https://github.com/ltr8-io/ltr8-datetime/blob/main/CONTRIBUTING.md) gives
the policy in full.

## Origin

`ltr8-datetime` is written for [TSON](https://tson.io) (Typed Schema Object Notation), whose values
include dates, times and durations. It knows nothing of TSON and is useful without it. This port
was written from the hub's documents and its conformance suite, and its answers were then checked
against RFC 3339.

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see [LICENSE](https://github.com/ltr8-io/ltr8-datetime-rust/blob/main/LICENSE).
