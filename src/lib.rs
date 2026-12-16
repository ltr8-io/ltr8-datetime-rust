//! Reads and writes the dates and times of RFC 3339, and the durations and periods of XML Schema
//! 1.1 Part 2 (`dayTimeDuration`, with RFC 3339 Appendix A's `dur-week` added, and
//! `yearMonthDuration`).
//!
//! - [`Date`], [`OffsetTime`] and [`OffsetDateTime`] are a calendar date, a time of day with its
//!   offset, and a date-time with its offset, as RFC 3339 section 5.6 writes them.
//! - [`Duration`] is an exact length of time, a signed count of nanoseconds, and [`Period`] a
//!   number of calendar months. [`TryFrom`] converts a `Duration` to and from
//!   `core::time::Duration`.
//! - Each is read by its own `parse`, or by a parser ([`DateParser`], [`OffsetTimeParser`],
//!   [`OffsetDateTimeParser`], [`DurationParser`], [`PeriodParser`]) whose options bound the text
//!   and what is admitted, and each is written by `Display`.
//! - [`DateTimeParserError`] and [`SpanParserError`] say why a text is refused, and where, by a
//!   reason and an index, by the [`Constraint`] that an option makes, or by the [`Limit`] that it
//!   passes. [`RangeError`] says why a value cannot be made, and [`BuildError`] why options make no
//!   parser.
//!
//! A text is anything that gives its bytes, a `str` or octets that may be no UTF-8, and an index
//! counts bytes. The library allocates nothing: a value is written into a buffer on the stack,
//! and `to_string` is the caller's. Its one dependency is `ltr8-unicode-units`, which counts the
//! length of a duration's and a period's text in code points, and which needs `alloc`: a `no_std`
//! program that uses this library needs a global allocator.
//!
//! ```
//! use ltr8_datetime::{Duration, OffsetDateTime};
//!
//! let moment = OffsetDateTime::parse("2026-12-15T09:30:00.25+10:00")?;
//! assert_eq!(moment.time().nanosecond(), 250_000_000);
//! assert_eq!(moment.to_string(), "2026-12-15T09:30:00.25+10:00");
//! assert_eq!(Duration::parse("P1DT30M")?.to_string(), "PT24H30M");
//! # Ok::<(), Box<dyn core::error::Error>>(())
//! ```

#![no_std]
#![forbid(unsafe_code)]

// The unit tests use what the standard library has.
#[cfg(test)]
extern crate std;

mod error;
mod parser;
mod read;
mod value;
mod write;

pub use error::{
    BuildError, Constraint, DateTimeParserError, DateTimeReason, Limit, RangeError,
    SpanParserError, SpanReason,
};
pub use parser::{
    DateParser, DateParserBuilder, DurationParser, DurationParserBuilder, OffsetDateTimeParser,
    OffsetDateTimeParserBuilder, OffsetTimeParser, OffsetTimeParserBuilder, PeriodParser,
    PeriodParserBuilder,
};
pub use value::{Date, Duration, OffsetDateTime, OffsetTime, Period, Written, ZReading};

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
