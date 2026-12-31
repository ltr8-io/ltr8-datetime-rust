# Changelog

What each version of `ltr8-datetime` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## 1.1.0 - YYYY-MM-DD

The parsers are replaced by formats, each one value that reads a type and writes it under the same
options (Refs ltr8-io/ltr8-io-standards#99). Each break below is against 1.0.0.

The tests read the hub's suite at version 3 of the case format, through the reader the Rust ports
share. The published crate is unchanged by it.

Removed:

- `DateParser`, `OffsetTimeParser`, `OffsetDateTimeParser`, `DurationParser` and `PeriodParser`,
  and their `...ParserBuilder`, with `ANY`, `builder()`, `parse`, `is_valid` and `violation`.
- `Date::parse` and `Date::is_valid`, and the same of `OffsetTime`, `OffsetDateTime`, `Duration`
  and `Period`. `FromStr` stays, as the read of each format's `STANDARD`.
- `OffsetTime::text`, `OffsetDateTime::text` and `Written`: a format's write is under its
  `z_reading`. `Display` stays, under `Rfc9557`.
- `DateTimeParserError::Constraint` and `SpanParserError::Constraint`, which are now `Length`,
  `Bound` and `FractionDigits`, and `Constraint::FractionDigits`, which no refusal names now.

Added:

- `DateFormat`, `TimeFormat`, `DateTimeFormat`, `DurationFormat` and `PeriodFormat`, each
  `Copy`, `Default` and `const`: `STANDARD`, the format of no option, and `builder()`, a
  `...FormatBuilder` with the options the parser of the type had, whose `build()` answers a
  `BuildError` for options that make no format. An accessor answers each option in force, the
  defaults included, and two formats are equal where those are. A format is named after the hub's
  name for what it reads, the same in every language: `TimeFormat` reads an `OffsetTime`, and
  `DateTimeFormat` an `OffsetDateTime`, whose names are unchanged.
- The reads `read`; `read_str`, the text as given and borrowed; `read_value`, the value's parts
  handed to a function; of a duration `read_i64`, its nanoseconds, and of a period `read_i32`, its
  months; `try_read`, `try_read_str`, `try_read_value`, `try_read_i64` and `try_read_i32`, which
  answer `None` and make no error; and `is_valid`. Each takes a `str` or octets, and a range is a
  slice.
- The writes `write`, of a value, `write_parts`, of its parts, and `write_str`, of a text as given,
  into a `String` or a `Vec<u8>`, and `is_writable`, `is_writable_parts` and `is_writable_str`.
  `Sink` is the sealed trait of the two sinks.
- `Length { constraint, count, bound }`, of a `SpanParserError`: which length, the length counted in
  code points, and the bound.
- `Bound { constraint, bound }`, of either error: which bound or step, and the format's own, in its
  type, a `DateTimeBound` or a `SpanBound`.
- `FractionDigits { bound }`, of either error: the format's `fraction_digits`.
- `Unwritable { reason }`, of either error, which a write of parts that make no value gives,
  with the `RangeError` of the value's constructor.
- `EpochSecondsFormat` and `EpochSecondsFormatBuilder`: a count of seconds from the epoch,
  `["-"] 1*DIGIT`, read as an `i64` and written from one, with the options `allow_leading_zeros`,
  `max_digits`, `min_length`, `max_length`, `min`, `exclusive_min`, `max` and `exclusive_max`. A
  side with no bound set holds the counts of the years 0000 to 9999 (Refs
  ltr8-io/ltr8-datetime#58).
- `OffsetDateTime::from_epoch_seconds`, the date-time of a count at the unknown offset.
- `Length { constraint, count, bound }` of a `DateTimeParserError`, which a count of seconds
  gives, and `DateTimeBound::EpochSeconds`, a count's bound.

Changed:

- `min_length`, `max_length` and `fraction_digits` take a `u64`, and were a `usize` and a `u8`.
- A write is held to the format's options, as a read is: to its bounds, its step, its
  `fraction_digits`, and of a duration and a period to `min_length` and `max_length` by the length
  of the text it would append. `DurationFormat::STANDARD` refuses no duration, since the longest
  text is 27 code points; a format of a `max_length` of 3 refuses to write `P1D`, whose text is
  `PT24H`. `Display` is held to no option.
- A format given its default `max_length`, or a `min_length` of 0, is equal to one given none.
- A refusal's message names the bound: "the text is 65 code points, longer than max_length, 64",
  "the value is before min, 2026-01-01".
- `read` of a text refused for its length counts the text's code points, for the error's count;
  `try_read` and `is_valid` count none.
- The suite is read at ltr8-io/ltr8-datetime's `53db188`, of 6,815 cases in 33 files, and 6,759
  are run. The port declares `FRACTION` lacking too, the write of an instant with a fraction of a
  second, since a count is an `i64`; the 56 skipped are its 15 and `lone_surrogates` 27, `YEAR` 8,
  `MAGNITUDE` 4 and `MONTHS_RANGE` 2, of the capabilities 1.0.0 declared.

## 1.0.0 - 2026-12-17

The first release. It implements the project's contract at its first version, and passes the
hub's conformance suite of 5,364 cases in 26 files, but for the cases of the four capabilities it
declares lacking: `lone_surrogates`, `YEAR`, `MAGNITUDE` and `MONTHS_RANGE`
([ltr8-io/ltr8-datetime#20](https://github.com/ltr8-io/ltr8-datetime/issues/20)).

- `Date`, `OffsetTime`, `OffsetDateTime`, `Duration` and `Period`, each read strictly from
  its text by `parse` and `FromStr`, judged by `is_valid`, and written by `Display`. A date, a time
  and a date-time are RFC 3339's; a duration is XML Schema 1.1 Part 2's `dayTimeDuration` with RFC
  3339 Appendix A's `dur-week`, and a period its `yearMonthDuration`. A text is a `str` or bytes,
  and an index counts bytes. `Date::new`, `OffsetTime::new` and `Duration::from_nanoseconds` refuse
  fields that make no value with a `RangeError`; `OffsetDateTime::new` and `Period::from_months`
  refuse nothing. `Date`, `Duration` and `Period` are `Ord`; a time's order is `cmp_utc` and a
  date-time's `cmp_instant`, and `epoch_nanoseconds` gives the instant.
- The reading of `Z`, `ZReading`, whose default `Rfc9557` reads `Z`, `z` and `-00:00` as the
  unknown offset and `+00:00` as a known 0, as RFC 9557 section 2.2 does, and whose `Rfc3339` reads
  `Z`, `z` and `+00:00` as a known 0 and `-00:00` as the unknown offset, as RFC 3339 first had it
  ([ltr8-io/ltr8-datetime#24](https://github.com/ltr8-io/ltr8-datetime/issues/24)). It is set by
  `z_reading` on the builders of `OffsetTimeParser` and `OffsetDateTimeParser`, and
  `OffsetTime::text(z_reading)` and `OffsetDateTime::text(z_reading)` write under it, as a
  `Written` that is `Display`. A value's own `Display` writes under `Rfc9557`: the unknown offset
  `Z`, a known 0 `+00:00`. No setting refuses a text or moves a bound.
- `DateParser`, `OffsetTimeParser`, `OffsetDateTimeParser`, `DurationParser` and
  `PeriodParser`, each made by a `const` builder whose `build` answers a `BuildError` for options
  that make no parser, and each with `ANY`, the parser of no option. The options are the bounds,
  `fraction_digits`, `multiple_of`, and a duration's and a period's `min_length` and `max_length`,
  in code points, 64 by default and 512 at most. `violation` names the option a value breaks.
- `DateTimeParserError` and `SpanParserError`, each `#[non_exhaustive]` with three kinds:
  `Syntax`, with a `DateTimeReason` or `SpanReason` and an index; `Constraint`, with a `Constraint`
  and `bound`, the length figure a text was held to; and `Limit`, with a `Limit`
  (`FractionLength`, `Magnitude` or `MonthsRange`), its `bound` and an index
  ([ltr8-io/ltr8-datetime#43](https://github.com/ltr8-io/ltr8-datetime/issues/43)). A refusal holds
  nothing of the text and names no character of it, so it is safe to log. A later minor version
  may add a kind, a reason, a constraint or a limit, so a `match` keeps an arm for the rest.

The crate depends on `ltr8-unicode-units` (`"1.0"`), the family's library for lengths in code
points, and on nothing else. A length counts code points: a character of any width is one, and so
is each maximal subpart of octets that are no UTF-8. The crate needs no standard library and uses
no `unsafe`. It allocates nothing itself, but the dependency's crate needs `alloc`, so a `no_std`
program that uses this library needs a global allocator.
