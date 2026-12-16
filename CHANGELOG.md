# Changelog

What each version of `ltr8-datetime` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## Unreleased

Refs ltr8-io/ltr8-datetime#24. A `Z` is now the unknown offset by default, and `Z` and `+00:00` are
two values. This changes what a caller sees. RFC 9557 section 2.2 updates RFC 3339 section 4.3:
`Z` says that the time is known in UTC and the offset to local time is not, and `+00:00` alone says
that UTC is the preferred reference. The library read `Z` as RFC 3339 first wrote it, as a known 0,
and now reads it as RFC 9557 does, so a time or a date-time read from `Z`, `z` or `-00:00` has
`unknown_offset()` true, and one read from `+00:00` has it false. A text read and written back keeps
its meaning, but a `+00:00` is no longer written `Z`, and a `-00:00` is written `Z`.

`ZReading`, `Rfc9557` (the default) or `Rfc3339`, is a new option of `OffsetTimeParser` and
`OffsetDateTimeParser`, set by `z_reading` on their builders. Under `Rfc3339` `Z`, `z` and `+00:00`
are a known 0 and `-00:00` is the unknown offset, as before. `OffsetTime::text(z_reading)` and
`OffsetDateTime::text(z_reading)` write under either reading and give a `Written`, which `Display`
writes. `Display` and `to_string()` write under `Rfc9557`: the unknown offset `Z`, a known 0
`+00:00`. No setting refuses a text or changes a refusal's reason or index, and the instant, every
order and every bound are the same under both. A caller who read under `Rfc3339` and wrote with
`to_string()` now writes `+00:00` for the `Z` it read, and passes `text(ZReading::Rfc3339)` to get
`Z` back. The library converts no host value, so it states the rule for a value made from one in
its README and has no constructor for it: `OffsetTime::new` takes `unknown_offset` as an argument.
The conformance suite is pinned to ltr8-io/ltr8-datetime at
`fdc663a01f1837a0263eefcf6a1eae39aab326a1`, 5,364 cases in 26 files.

Refs ltr8-io/ltr8-datetime#43. A refusal of a read has three kinds, and a text past a limit is its
own. `DateTimeError` and `SpanError` are renamed `DateTimeParserError` and `SpanParserError`, the
base of each family, and gain a `Limit { limit, bound, index }` variant. `Limit` is new, with
`FractionLength`, `Magnitude` and `MonthsRange`, which leave `DateTimeReason` and `SpanReason`, so
that a reader that matched them as syntax matches the limit. `Constraint` carries
`bound: Option<usize>`, the length figure held to. What a writer refuses with `RangeError` is
unchanged.

The first implementation, which the hub's issue
[ltr8-io/ltr8-datetime#20](https://github.com/ltr8-io/ltr8-datetime/issues/20) asks for. It reads
and writes a date, a time with its offset, a date-time with its offset, a duration and a period,
strictly, and refuses a text with a reason and an index. A duration and a period take a parser with
options: their length (64 code points, and 512 at most), the fraction's places, bounds and a step.
It uses no `unsafe`.

The crate depends on `ltr8-unicode-units` (`"1.0"`), the family's library for lengths in code
points, and on nothing else. The length limits of a duration's and a period's text, `min_length` and
`max_length`, count code points: a character of any width is one, and so is each maximal subpart of
octets that are no UTF-8. The defaults (64) and the upper bound (512) are the same. A text of more
than four times the limit in octets, or of fewer octets than `min_length`, is judged by its length
alone; one between is read as far as the count needs. A refusal holds nothing of the text and names
no character of it, and a test holds that for a length and for octets that are no UTF-8. The message
of a length refusal says that the length is counted in code points. The crate allocates nothing, and
the dependency's functions that it calls allocate nothing, but the dependency's crate needs `alloc`,
so a `no_std` program that uses this library needs a global allocator.
