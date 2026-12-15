# Changelog

What each version of `ltr8-datetime` changed. The versions are the project's, the same in every
port.

## Unreleased

The first implementation, which the hub's issue
[ltr8-io/ltr8-datetime#20](https://github.com/ltr8-io/ltr8-datetime/issues/20) asks for. It reads
and writes a date, a time with its offset, a date-time with its offset, a duration and a period,
strictly, and refuses a text with a reason and an index. A duration and a period take a parser with
options: their length (64 code points, and 512 at most), the fraction's places, bounds and a step. It
has one dependency, `ltr8-unicode-units`, which needs `alloc`, and uses no `unsafe`.

The crate depends on `ltr8-unicode-units` (`"1.0"`), the family's library for lengths in code
points, and has no other dependency. The length limits of a duration's and a period's text,
`min_length` and `max_length`, count code points and no longer octets: a character of any width is
one, and so is each maximal subpart of octets that are no UTF-8. The defaults (64) and the upper
bound (512) are the same. A text of more than four times the limit in octets, or of fewer octets
than `min_length`, is judged by its length alone; one between is read as far as the count needs.
A refusal holds nothing of the text and names no character of it, as before, and a test now holds
that for a length and for octets that are no UTF-8. The crate allocates nothing, and the
dependency's functions that it calls allocate nothing, but the dependency's crate needs `alloc`, so a
`no_std` program that uses this library has a global allocator.
