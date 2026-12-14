# Changelog

What each version of `ltr8-datetime` changed. The versions are the project's, the same in every
port.

## Unreleased

The first implementation, which the hub's issue
[ltr8-io/ltr8-datetime#20](https://github.com/ltr8-io/ltr8-datetime/issues/20) asks for. It reads
and writes a date, a time with its offset, a date-time with its offset, a duration and a period,
strictly, and refuses a text with a reason and an index. A duration and a period take a parser with
options: their length (64 octets, and 512 at most), the fraction's places, bounds and a step. It
has no dependency, needs no allocator, and uses no `unsafe`.
