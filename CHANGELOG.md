# Changelog

What each version of `ltr8-datetime` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## Unreleased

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
