# ltr8-datetime-rust

`ltr8-datetime` is a Rust library that reads and writes a date, a time with its offset, a date-time
with its offset, a duration, a period and a count of seconds from the epoch. The first three are
[RFC 3339](https://www.rfc-editor.org/rfc/rfc3339)'s. The duration is XML Schema 1.1 Part 2's
`dayTimeDuration`, with RFC 3339 appendix A's `dur-week` added, and the period is its
`yearMonthDuration`. The count is POSIX's Seconds Since the Epoch, signed as RFC 9651's Date is. A
format reads each strictly, refuses a text with a reason and a place, and
writes a value under the same options. It has one dependency, of the same family,
`ltr8-unicode-units`, which counts a length in code points. It needs no standard library, but it
needs `alloc`, for the `String` and the `Vec<u8>` it writes into, and so a `no_std` program needs a
global allocator. It uses no `unsafe`.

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
ltr8-datetime = "1.1"
```

## Use

```rust
use ltr8_datetime::{
    Constraint, Date, DateFormat, DateTimeParserError, DateTimeReason, DurationFormat,
    DateTimeFormat, PeriodFormat, SpanParserError, ZReading,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A date-time is read to its fields. The offset is kept as written, in minutes.
    let format = DateTimeFormat::STANDARD;
    let moment = format.read("2026-12-15T09:30:00.25+10:00")?;
    assert_eq!(moment.date(), Date::new(2026, 12, 15)?);
    assert_eq!(moment.time().nanosecond(), 250_000_000);
    assert_eq!(moment.time().offset_minutes(), 600);
    // A write appends the text in the fewest digits, and `Z` where the offset is not known.
    let mut text = String::new();
    format.write(&mut text, format.read("2026-12-15T09:30:00.250000000z")?)?;
    assert_eq!(text, "2026-12-15T09:30:00.25Z");
    // `Z` says that the time is known in UTC and the offset to local time is not (RFC 9557), as
    // `-00:00` does. `+00:00` is a known offset of 0, and a value of its own.
    let unknown = format.read("2026-12-15T09:30:00Z")?;
    assert!(unknown.time().unknown_offset());
    assert_eq!(unknown, format.read("2026-12-15T09:30:00-00:00")?);
    assert_ne!(unknown, format.read("2026-12-15T09:30:00+00:00")?);
    // RFC 3339 as first written reads `Z` as a known 0, and a format can be told to. Its write is
    // under the same reading, and gives back what the text said.
    let first = DateTimeFormat::builder().z_reading(ZReading::Rfc3339).build()?;
    let known = first.read("2026-12-15T09:30:00Z")?;
    assert!(!known.time().unknown_offset());
    let mut text = String::new();
    first.write(&mut text, known)?;
    assert_eq!(text, "2026-12-15T09:30:00Z");
    assert_eq!(known.to_string(), "2026-12-15T09:30:00+00:00");

    // Two values are equal where their fields are, so `Z` and `+00:00` are two values. Two instants
    // are compared by name.
    let a = format.read("2026-01-31T23:30:00-01:00")?;
    let b = format.read("2026-02-01T00:30:00Z")?;
    assert_ne!(a, b);
    assert_eq!(a.cmp_instant(&b), core::cmp::Ordering::Equal);
    assert_eq!(a.epoch_nanoseconds(), b.epoch_nanoseconds());

    // A duration is a signed count of nanoseconds, and a period a signed count of months.
    assert_eq!(DurationFormat::STANDARD.read_i64("P1DT30M")?, 88_200_000_000_000);
    assert_eq!("P3W".parse::<ltr8_datetime::Duration>()?.to_string(), "PT504H");
    assert_eq!(PeriodFormat::STANDARD.read_i32("P1Y6M")?, 18);
    let mut octets = Vec::new();
    PeriodFormat::STANDARD.write_parts(&mut octets, 18)?;
    assert_eq!(octets, b"P1Y6M");

    // A text that is refused has a reason and a byte index, and nothing of the text.
    let refused = DateFormat::STANDARD.read("2026-02-30").unwrap_err();
    assert!(matches!(
        refused,
        DateTimeParserError::Syntax { reason: DateTimeReason::Day, index: 8, .. }
    ));
    assert_eq!(refused.to_string(), "a day that the month does not have, at byte 8");

    // A format limits what it reads and what it writes: whole seconds, from zero to a day, and no
    // more than 32 code points.
    let day = DurationFormat::STANDARD.read("P1D")?;
    let spans = DurationFormat::builder()
        .max_length(32)
        .fraction_digits(0)
        .min(DurationFormat::STANDARD.read("PT0S")?)
        .max(day)
        .build()?;
    assert!(spans.is_valid("PT90M"));
    assert!(matches!(
        spans.read("P2D"),
        Err(SpanParserError::Bound { constraint: Constraint::Max, .. })
    ));
    assert!(matches!(
        spans.read("-P9D"),
        Err(SpanParserError::Bound { constraint: Constraint::Min, .. })
    ));
    assert!(!spans.is_writable_parts(-1));
    Ok(())
}
```

### The option a value breaks

A refusal by an option holds no value of the text, since a refusal holds nothing of it; it holds
the format's bound. A program that wants the value reads with no option and asks the format whether
it writes it, or which option its write breaks: what a format refuses to read, it refuses to write,
with the same error.

```rust
use ltr8_datetime::{Constraint, Date, DateFormat, DateTimeBound, DateTimeParserError};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start = Date::new(2026, 1, 1)?;
    let format = DateFormat::builder().min(start).build()?;
    let date = DateFormat::STANDARD.read("2025-12-31")?;
    assert!(!format.is_writable(date));
    assert!(matches!(
        format.write(&mut String::new(), date),
        Err(DateTimeParserError::Bound { constraint: Constraint::Min, bound: DateTimeBound::Date(bound), .. })
            if bound == start
    ));
    Ok(())
}
```

### A caller's own error

The library's error is the refusal. A caller that wants an error of its own, holding the text, makes
it at the call with `map_err`, or with `?` and a `From` of its own:

```rust
use ltr8_datetime::{DateTimeParserError, OffsetDateTime, DateTimeFormat};

#[derive(Debug)]
struct FieldError {
    field: &'static str,
    text: String,
    error: DateTimeParserError,
}

fn moment(field: &'static str, text: &str) -> Result<OffsetDateTime, FieldError> {
    DateTimeFormat::STANDARD
        .read(text)
        .map_err(|error| FieldError { field, text: text.to_owned(), error })
}

fn main() {
    let error = moment("created", "2026-13-01T00:00:00Z").unwrap_err();
    assert_eq!((error.field, error.text.as_str()), ("created", "2026-13-01T00:00:00Z"));
    assert_eq!(error.error.to_string(), "a month outside 01 to 12, at byte 5");
}
```

## The formats

`DateFormat`, `TimeFormat`, `DateTimeFormat`, `DurationFormat`, `PeriodFormat` and
`EpochSecondsFormat` each read one type and write it, under one set of options. A format is named
after the hub's name for what it reads, the same in every language: `TimeFormat` reads an
`OffsetTime`, and `DateTimeFormat` an `OffsetDateTime`. A format is a small `Copy` value of its
options, `STANDARD` is the one of no option and the `Default`, and `builder()` gives a builder whose
setters and `build()` are `const`, so a `static` holds a format of any options. Each accessor
answers the option in force, a default included: `max_length()` is 64 where none was given, and two
formats of the same options in force are equal.

| Call | What it does |
|---|---|
| `read(text)` | The value, or the error. A text is a `str`, a `String`, or octets, `T: AsRef<[u8]> + ?Sized`; a range of a larger text is a slice of it |
| `try_read(text)` | The value, or `None`, with no error made: a refusal for a length counts nothing |
| `read_str(text)`, `try_read_str(text)` | The caller's own text, borrowed, where `read` reads it, judged by every option |
| `read_value(text, f)`, `try_read_value(text, f)` | The value's parts handed to `f`, once, after the whole text is judged, and never for a text refused |
| `read_i64(text)`, `read_i32(text)` and their `try_` forms | Of a duration, its nanoseconds; of a period, its months |
| `is_valid(text)` | Whether `read` reads it, with no value and no error |
| `write(sink, value)` | Appends the value's text to a `String` or a `Vec<u8>`, held to the format's options |
| `write_parts(sink, ...)` | The same, of the parts `read_value` hands over; parts that make no value are refused as `Unwritable` |
| `write_str(sink, text)` | Appends the text as given, where `read_str` reads it |
| `is_writable(value)`, `is_writable_parts(...)`, `is_writable_str(text)` | Whether the write would succeed, with nothing written |

The parts are those of the value's accessors: a date's `(year: u16, month: u8, day: u8)`; a time's
`(hour: u8, minute: u8, second: u8, nanosecond: u32, offset_minutes: i16, unknown_offset: bool)`; a
date-time's date parts then its time parts; a duration's `nanoseconds: i64`; and a period's
`months: i32`. A count of seconds is an `i64`, which `read` answers and `write` takes: it has no
parts but itself, and so no `write_parts`.

**The write rule.** A value that a format reads, its write writes, to a text its read gives back as
an equal value; what it would refuse to read, it refuses to write, with the same error. A write
spells a value one way, and the README states each (What is read); a refused write appends nothing.
The one exception is a bound on the length of a duration's, a period's or a count's text, or on a
count's digits, since a read admits many spellings of one value and a write makes one: `P1D` reads
under a `max_length` of 3, and its write, `PT24H`, is refused as `Length` with the count 5. A time
and a date-time are written under the format's `z_reading`. `Display` is the one spelling of a value
under `Rfc9557`, held to no option, and `FromStr` is the read of `STANDARD`.

## The public surface

| Item | What it is |
|---|---|
| `Date` | A calendar date, year 0000 to 9999. `new(year, month, day)`, `year()`, `month()`, `day()`, `Ord` |
| `OffsetTime` | A time of day with its offset, in nanoseconds. `new(hour, minute, second, nanosecond, offset_minutes, unknown_offset)`, the fields by name, `cmp_utc(&other)` |
| `OffsetDateTime` | A `Date` and an `OffsetTime`. `new(date, time)`, `date()`, `time()`, `epoch_nanoseconds()`, `cmp_instant(&other)` |
| `ZReading` | How a `Z` is read and written: `Rfc9557`, the default, or `Rfc3339` |
| `Duration` | A signed length of time, to the nanosecond, up to 2^63 - 1 either way. `from_nanoseconds(n)`, `nanoseconds()`, `Ord` |
| `Period` | A signed number of months, a whole `i32`. `from_months(n)`, `months()`, `Ord` |
| `OffsetDateTime::from_epoch_seconds(seconds)` | The date-time of a count of seconds, at the unknown offset, in the years 0000 to 9999, or `RangeError::Year` |
| `FromStr`, `Display` | On each of the five: the read of the standard format, and the one text of a value |
| `DateFormat`, `TimeFormat`, `DateTimeFormat`, `DurationFormat`, `PeriodFormat`, each with `STANDARD`, `builder()` and a `...FormatBuilder` | A reader and writer with options: the bounds `min`, `exclusive_min`, `max`, `exclusive_max`; on a time, a date-time and a duration `fraction_digits`; on a time and a date-time `z_reading`; on a duration and a period `min_length`, `max_length` and `multiple_of`; and `build()` |
| `EpochSecondsFormat`, with `STANDARD`, `builder()` and an `EpochSecondsFormatBuilder` | A reader and writer of a count of seconds, an `i64`, with the options `allow_leading_zeros`, `max_digits`, `min_length`, `max_length` and the four bounds, each an `i64` |
| `Sink` | What a write appends to: `String` or `Vec<u8>`, and nothing else |
| `DateTimeParserError`, `SpanParserError`, `DateTimeReason`, `SpanReason`, `Constraint`, `DateTimeBound`, `SpanBound`, `Limit`, `RangeError`, `BuildError` | Why a text or a value is refused, which option is broken and its bound, which limit is passed, why a value cannot be made, and why options make no format |

An index counts bytes from the start of the text given, and stands before a character; a range of a
larger text is read from a slice of it, and an index then counts from the slice's start.

Every value is a type of this library's own, since the host has none that holds all of them
exactly: `std::time::Duration` has no negative, and none holds a period. `Duration` converts to and
from `core::time::Duration` by `TryFrom`, which refuses what the other cannot hold. A time and a
date-time are not `Ord`, since an order that agrees with `==` would put `Z` and `+00:00` apart and
two instants that are one apart too; `cmp_utc` and `cmp_instant` are the orders of the contract.
Every type is `Copy`, `Eq` and `Hash`, and every constructor, format and setter is `const`, so a
`static` holds a format that uses every option.

## From 1.0

The parsers and the values' reads are gone; each is a call on a format.

| 1.0 | Now |
|---|---|
| `Date::parse(text)`, and the same of `OffsetTime`, `OffsetDateTime`, `Duration` and `Period` | `DateFormat::STANDARD.read(text)`, and so on; `FromStr` stays, and is that read |
| `Date::is_valid(text)`, and the same of the four others | `DateFormat::STANDARD.is_valid(text)`, and so on |
| `DateParser`, `OffsetTimeParser`, `OffsetDateTimeParser`, `DurationParser`, `PeriodParser` and their `...ParserBuilder` | `DateFormat`, `TimeFormat`, `DateTimeFormat`, `DurationFormat`, `PeriodFormat` and their `...FormatBuilder` |
| `XParser::ANY` | `XFormat::STANDARD` |
| `parser.parse(text)`, `parser.is_valid(text)` | `format.read(text)`, `format.is_valid(text)` |
| `parser.violation(&value)` | `format.is_writable(value)`, and the error of `format.write(sink, value)`, which names the option |
| `time.text(z_reading)`, `date_time.text(z_reading)`, `Written<T>` | `format.write(sink, value)` of a format of that `z_reading`; `Display` stays, under `Rfc9557` |
| `.min_length(n)`, `.max_length(n)` of a `usize`, `.fraction_digits(n)` of a `u8` | the same of a `u64` |
| `Constraint { constraint: MinLength or MaxLength, bound: Some(n) }` | `Length { constraint, count, bound: n }` |
| `Constraint { constraint: Min, ExclusiveMin, Max, ExclusiveMax or MultipleOf, bound: None }` | `Bound { constraint, bound }`, the format's bound in its own type, a `DateTimeBound` or a `SpanBound` |
| `Constraint { constraint: FractionDigits, .. }`, and `Constraint::FractionDigits` | `FractionDigits { bound }`, the format's `fraction_digits` |
| `.ok()` of a read | `try_read`, which makes no error |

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
- **A count of seconds** is `["-"] 1*DIGIT`: an optional `-` and ASCII digits, a count of seconds
  from 1970-01-01T00:00:00Z with no leap second counted, each day of 86,400. A leading zero is
  refused unless `allow_leading_zeros` is set, and `-0` is 0. It has no `+`, no fraction and no
  exponent. Where no bound is set, a count is of the years 0000 to 9999, -62167219200 to
  253402300799; a bound set takes the place of its side's default, and may be at most
  999999999999999 either side of zero. A count past 64 bits is read, and refused for its bound. It
  is written as `-` before a negative count and its digits, no leading zero, and `0` for zero.
  `OffsetDateTime::from_epoch_seconds` makes the date-time of a count, at the unknown offset, so
  that it is written ending `Z`.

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
trailing `Z` has two meanings, so the reading is an option, `z_reading`, of the format of a time and
of a date-time, which its reads and its writes both follow. The default is the later text's,
`ZReading::Rfc9557`.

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

**The writer.** `to_string()` and `Display` write under `Rfc9557`. A format's write is under its
own `z_reading`. A value does not keep the reading it was read under, so a text read and written by
one format gives back the meaning of the text it was read from, and one read under one reading and
written under the other changes what the text says.

**Making a value.** `OffsetTime::new(..., offset_minutes, unknown_offset)` takes the choice as an
argument, so a 0 is known or unknown as the caller says. The standard library has no type for a
time with an offset, and so this library converts none from a host's value; a conversion added
later follows the family's rule, that a bare instant is the unknown offset, an offset other than 0
is known, and a 0 that the host's value cannot tell from the unknown offset is the caller's to say.

## What it refuses

A refusal is a `DateTimeParserError`, of a date, a time, a date-time and a count of seconds, or a
`SpanParserError`, of a duration and a period: what every read and write of a format answers when it
refuses. Its kinds are the refusals the hub's `docs/surface.md` lists under A refusal: a text that
is no value, a value or a length that the options refuse, a text past a limit, and a value that has
no text. The refusal by an option is three variants, by the figure it holds:

| Variant | What it is | Who gives it |
|---|---|---|
| `Syntax { reason, index }` | a text that is no value, or a count of more digits than `max_digits` | a read, and `write_str`; and a write of a count of too many digits, at the first digit past them in the text it would append |
| `Length { constraint, count, bound }` | a duration's, a period's or a count's text whose length the options refuse, in code points: `MinLength` or `MaxLength`, the length, and the bound in force | a read, `write_str`, and a write, whose count is of the text it would append |
| `Bound { constraint, bound }` | a value outside a bound or off the step: `Min`, `ExclusiveMin`, `Max`, `ExclusiveMax` or `MultipleOf`, and the format's bound in its own type, a `DateTimeBound` or a `SpanBound` | a read and every write |
| `FractionDigits { bound }` | a fraction of more places than `fraction_digits`, and its figure | a read and every write |
| `Limit { limit, bound, index }` | a text past a bound that no option moves, which a caller meets by storing the value another way or reading it with another reader | a read, and `write_str` |
| `Unwritable { reason }` | parts that make no value, so have no text: a month of 13, a duration of `i64::MIN` nanoseconds; the reason is the `RangeError` that the value's constructor gives | `write_parts` alone |

The length is judged first, then the form, then the options on the value. A date, a time or a
date-time has no length limit, so a refused one may be a text of any length, read to its end in time
that grows with it. The reasons of a date, time and date-time are `Digit`, `Separator`, `Offset`,
`End`, `Trailing`, `Month`, `Day`, `Hour`, `Minute`, `Second`, `LeapSecond`, `OffsetHour` and
`OffsetMinute`. Those of a duration and a period are `Digit`, `Designator`, `Component`, `Order`,
`End`, `Trailing` and `Empty`. A count of seconds has one, `Digit`: at the first character that no
count holds there, a digit after a leading zero and a digit past `max_digits` among them. The limits
are `FractionLength`, `Magnitude` and `MonthsRange`, and a `Limit`'s `bound` is the figure passed: 9
digits, `i64::MAX` nanoseconds, and `i32::MAX` or `i32::MIN` months, which is why it is an `i64`.
Their names and indexes are the same in every port, and the hub's cases hold them.

**A refusal holds nothing of the text or the value.** Its message, its `Debug` and its fields have
the reason, the index, the option and the option's own figure or bound, and never the text, so it is
safe to log. A refused write of a value hands no text: a caller who wants it spells the value with
`Display`. Every error, every variant and every reason is `#[non_exhaustive]`, and each is `Copy`. A
minor version may add a reason or a kind; a caller that matches every one keeps a default arm.

**A count of seconds** is refused as a date-time is, with `Length` beside: its bound is a
`DateTimeBound::EpochSeconds`. Its form is judged after its length and before its bounds, and the
digits that `max_digits` admits end where the text is refused, a digit or any other.

**A value that is made, and not read,** is refused by `RangeError` where a field is out of range: a
day the month does not have, an hour of 24, an offset past 23:59, an unknown offset that is not
zero, a second of 60, `i64::MIN` nanoseconds, which has no negative.

## The limits

A duration, a period or a count of seconds of more than 64 code points is refused, read or written,
and a caller can raise the limit, to 512 at most. A code point is a character of any width, and each
maximal subpart of octets that are no UTF-8 counts one. The limit is the library's, and no
standard's: a text of more is a case for a parser of one's own. A date, a time and a date-time have
a length of their form, and no limit to set. A text of more than four times the limit in octets, or
of fewer octets than a `min_length`, is judged from its length alone, so one of any size is refused
at once and a text of 1 GiB that a caller holds is never touched by `try_read` or `is_valid`. A text
between is read as far as the count needs. `read` counts the whole text only to make its `Length`
error.

| Option | Admits | Where it is not set |
|---|---|---|
| `min_length` | a duration's, a period's or a count's text of at least this many code points, 0 or more | any length |
| `max_length` | a text of at most this many code points, 1 to 512 | 64 |
| `fraction_digits` | a fraction of no more places than this, 0 to 9 | nine |
| `min` | a value at the bound or after it | any value |
| `exclusive_min` | a value after the bound | any value |
| `max` | a value at the bound or before it | any value |
| `exclusive_max` | a value before the bound | any value |
| `multiple_of` | a duration or a period that is a multiple of a positive step | any value |
| `z_reading` | no value: how a time's or a date-time's `Z` is read, `Rfc9557` or `Rfc3339` | `Rfc9557` |
| `allow_leading_zeros` | a count of seconds led by zeros, as `007` and `-00` | refused |
| `max_digits` | a count of at most this many digits as written, leading zeros among them and the sign not, 1 to 512 | any number |

The options are judged in that order, a length before a fraction and a fraction before a bound, and
a bound before a step, and a text that is no duration or period is refused for that after its length
and before any option on its value. A time is bound by its time of day at UTC, a date-time by its
instant, a duration by its signed length and a period by its signed months. A multiple compares the
magnitude, so `-PT10S` is a multiple of `PT5S`.

Options make no format where both `min` and `exclusive_min` or both `max` and `exclusive_max` are
set, where the lower bound is above the upper or is level with it where either is exclusive (of a
count of seconds, the bound in force, a side's default included), where a count's bound is past
999999999999999 either side, where `max_digits` is 0 or above 512, where `fraction_digits` is above
9, where `max_length` is 0 or above 512, where `min_length` is above
`max_length`, set or by default, or where `multiple_of` is not above zero. `build()` then gives a
`BuildError` that says which. Options that admit nothing make a format. A `u64` cannot be below 0,
so the options of a negative length or `fraction_digits` that other ports refuse cannot be
written.

```rust
use ltr8_datetime::PeriodFormat;

fn main() -> Result<(), ltr8_datetime::BuildError> {
    // A period of at most 512 code points, past the default of 64.
    let format = PeriodFormat::builder().max_length(512).build()?;
    assert!(format.is_valid("P1Y"));
    assert_eq!(format.max_length(), 512);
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
| a quiet refusal for the length | a text of 1 GiB, by `try_read` | 2.5 ns |
| a refusal for the length | a text of 256 octets of ASCII, counted for the error | 164 ns |
| a refusal for the length | the dearest counted: 63 characters of four octets and `xyz`, 255 octets | 308 ns |
| a write | a date-time, a duration, a period, into a `String` that has room | 51, 43, 35 ns |
| a read | a count of seconds, `-62167219200` | 23 ns |
| a read | a count of 512 code points, led by zeros, with `allow_leading_zeros` | 1.4 µs |
| a write | a count of seconds, `-62167219200` | 23 ns |
| a conversion | the date-time of a count, `OffsetDateTime::from_epoch_seconds` | 10 ns |

The dearest text is a number of leading zeros: every digit is added to a sum that cannot overflow,
at about 2 ns an octet, and a text of the limit costs a microsecond. A fault found before the
number's end costs less, since a digit is added only once its component is known to be whole.

**Memory.** A read, a refusal and a check make no allocation, and a write only what its sink grows
by, none where it has room, which a test counts. A value is 4 to 16 bytes: a date 4, a period 4, a
duration 8, a time 12, a date-time 16, and a format holds its options' values. A text is spelt on
the stack, in 40 octets, judged, and only then appended.

## Requirements

Rust 1.85 or later, edition 2024. The crate is `#![no_std]` and has one dependency,
`ltr8-unicode-units`, of the same family, which a test checks. It needs `alloc`, for the sinks it
writes into, so a `no_std` program needs a global allocator. A read allocates nothing, and the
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
```

The build for `thumbv7m-none-eabi` needs `rustup target add thumbv7m-none-eabi`. The tests make a
text of 1 GiB of zero bytes, which is never touched. The suite is read from the hub at the commit
the script pins, by the reader of case format version 3 that the Rust ports share
(`tests/reader/`), which needs git, and Python 3.13 or later for the hub's tool: `python3`, or the
one `LTR8_HUB_TOOLS_PYTHON` names.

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
include dates, times and durations. It knows nothing of TSON and is useful without it.

This port was written from the documents of the hub,
[ltr8-io/ltr8-datetime](https://github.com/ltr8-io/ltr8-datetime): its
[`docs/surface.md`](https://github.com/ltr8-io/ltr8-datetime/blob/main/docs/surface.md), the
surface every port shares, and its
[`docs/differences.md`](https://github.com/ltr8-io/ltr8-datetime/blob/main/docs/differences.md),
where the ports differ on purpose. Its answers are held to the hub's conformance suite,
[`conformance/cases/`](https://github.com/ltr8-io/ltr8-datetime/tree/main/conformance/cases), and
to that suite's contract, its `README.md`. The standards it answers to are
[RFC 3339](https://www.rfc-editor.org/rfc/rfc3339) for the dates and times,
[XML Schema 1.1 Part 2](https://www.w3.org/TR/xmlschema11-2/) for the durations and periods, and
POSIX's Seconds Since the Epoch (POSIX.1-2024, XBD section 4.19) for a count of seconds, in the
form [ltr8-io/ltr8-datetime#58](https://github.com/ltr8-io/ltr8-datetime/issues/58) rules.

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see [LICENSE](https://github.com/ltr8-io/ltr8-datetime-rust/blob/main/LICENSE).
