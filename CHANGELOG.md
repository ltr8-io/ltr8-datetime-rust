# Changelog

What each version of `ltr8-datetime` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## Unreleased

The first release. It implements the project's contract at its first version, and passes the
hub's conformance suite of 5,364 cases in 26 files, but for the cases of the four capabilities it
declares lacking: `lone_surrogates`, `YEAR`, `MAGNITUDE` and `MONTHS_RANGE`
([ltr8-io/ltr8-datetime#20](https://github.com/ltr8-io/ltr8-datetime/issues/20)).

- Added: `Date`, `OffsetTime`, `OffsetDateTime`, `Duration` and `Period`, each read strictly from
  its text by `parse` and `FromStr`, judged by `is_valid`, and written by `Display`. A date, a time
  and a date-time are RFC 3339's; a duration is XML Schema 1.1 Part 2's `dayTimeDuration` with RFC
  3339 Appendix A's `dur-week`, and a period its `yearMonthDuration`. A text is a `str` or bytes,
  and an index counts bytes. `Date::new`, `OffsetTime::new` and `Duration::from_nanoseconds` refuse
  fields that make no value with a `RangeError`; `OffsetDateTime::new` and `Period::from_months`
  refuse nothing. `Date`, `Duration` and `Period` are `Ord`; a time's order is `cmp_utc` and a
  date-time's `cmp_instant`, and `epoch_nanoseconds` gives the instant.
- Added: the reading of `Z`, `ZReading`, whose default `Rfc9557` reads `Z`, `z` and `-00:00` as the
  unknown offset and `+00:00` as a known 0, as RFC 9557 section 2.2 does, and whose `Rfc3339` reads
  `Z`, `z` and `+00:00` as a known 0 and `-00:00` as the unknown offset, as RFC 3339 first had it
  ([ltr8-io/ltr8-datetime#24](https://github.com/ltr8-io/ltr8-datetime/issues/24)). It is set by
  `z_reading` on the builders of `OffsetTimeParser` and `OffsetDateTimeParser`, and
  `OffsetTime::text(z_reading)` and `OffsetDateTime::text(z_reading)` write under it, as a
  `Written` that is `Display`. A value's own `Display` writes under `Rfc9557`: the unknown offset
  `Z`, a known 0 `+00:00`. No setting refuses a text or moves a bound.
- Added: `DateParser`, `OffsetTimeParser`, `OffsetDateTimeParser`, `DurationParser` and
  `PeriodParser`, each made by a `const` builder whose `build` answers a `BuildError` for options
  that make no parser, and each with `ANY`, the parser of no option. The options are the bounds,
  `fraction_digits`, `multiple_of`, and a duration's and a period's `min_length` and `max_length`,
  in code points, 64 by default and 512 at most. `violation` names the option a value breaks.
- Added: `DateTimeParserError` and `SpanParserError`, each `#[non_exhaustive]` with three kinds:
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
