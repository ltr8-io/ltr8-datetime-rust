//! Reads and writes the dates and times of RFC 3339, the durations and periods of XML Schema 1.1
//! Part 2 (`dayTimeDuration`, with RFC 3339 Appendix A's `dur-week` added, and
//! `yearMonthDuration`), and a count of seconds from the epoch.
//!
//! - [`Date`], [`OffsetTime`] and [`OffsetDateTime`] are a calendar date, a time of day with its
//!   offset, and a date-time with its offset, as RFC 3339 section 5.6 writes them.
//! - [`Duration`] is an exact length of time, a signed count of nanoseconds, and [`Period`] a
//!   number of calendar months. [`TryFrom`] converts a `Duration` to and from
//!   `core::time::Duration`.
//! - A count of seconds from 1970-01-01T00:00:00Z, POSIX's Seconds Since the Epoch, is an `i64`,
//!   read and written by [`EpochSecondsFormat`]; [`OffsetDateTime::from_epoch_seconds`] makes its
//!   date-time.
//! - Each is read and written by a format ([`DateFormat`], [`TimeFormat`], [`DateTimeFormat`],
//!   [`DurationFormat`], [`PeriodFormat`]), whose options bound the text and what is admitted,
//!   and which writes into a [`Sink`]: a `String` or a `Vec<u8>`. A format is named after the
//!   hub's name for what it reads, the same in every language, so a `TimeFormat` reads an
//!   `OffsetTime`. A write is held to the options of its format, as a read is. `FromStr` is the
//!   read of a format's `STANDARD`, and `Display` the one spelling of a value, held to no option.
//! - [`DateTimeParserError`] and [`SpanParserError`] say why a text or a value is refused, and
//!   where: by a reason and an index, by the bound or the length that an option sets, by the
//!   [`Limit`] that a text passes, or, of a write of parts, by the part that makes no value.
//!   [`RangeError`] says why a value cannot be made, and [`BuildError`] why options make no format.
//!
//! A text is anything that gives its bytes, a `str` or octets that may be no UTF-8, and an index
//! counts bytes. A read allocates nothing, and a write only what its sink grows by. Its one
//! dependency is `ltr8-unicode-units`, which counts the length of a duration's, a period's and a
//! count's text in code points. The library needs `alloc`: a `no_std` program that uses it needs a
//! global allocator.
//!
//! ```
//! use ltr8_datetime::{DateTimeFormat, DurationFormat};
//!
//! let moment = DateTimeFormat::STANDARD.read("2026-12-15T09:30:00.25+10:00")?;
//! assert_eq!(moment.time().nanosecond(), 250_000_000);
//! assert_eq!(moment.to_string(), "2026-12-15T09:30:00.25+10:00");
//!
//! let mut text = String::new();
//! DurationFormat::STANDARD.write(&mut text, DurationFormat::STANDARD.read("P1DT30M")?)?;
//! assert_eq!(text, "PT24H30M");
//! # Ok::<(), Box<dyn core::error::Error>>(())
//! ```

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

// The unit tests use what the standard library has.
#[cfg(test)]
extern crate std;

mod epoch;
mod error;
mod format;
mod read;
mod sink;
mod value;
mod write;

pub use epoch::{EpochSecondsFormat, EpochSecondsFormatBuilder};
pub use error::{
    BuildError, Constraint, DateTimeBound, DateTimeParserError, DateTimeReason, Limit, RangeError,
    SpanBound, SpanParserError, SpanReason,
};
pub use format::{
    DateFormat, DateFormatBuilder, DateTimeFormat, DateTimeFormatBuilder, DurationFormat,
    DurationFormatBuilder, PeriodFormat, PeriodFormatBuilder, TimeFormat, TimeFormatBuilder,
};
pub use sink::Sink;
pub use value::{Date, Duration, OffsetDateTime, OffsetTime, Period, ZReading};

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
