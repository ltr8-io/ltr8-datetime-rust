use core::fmt;

use ltr8_unicode_units::{is_longer_than_code_points_bytes, is_shorter_than_code_points_bytes};

use crate::error::{BuildError, Constraint, DateTimeParserError, SpanParserError};
use crate::read;
use crate::read::Fault;
use crate::value::{Date, Duration, OffsetDateTime, OffsetTime, Period, ZReading};

/// 64 code points, the longest text of a duration or a period that a read admits where no option
/// says otherwise.
const MAX_LENGTH: usize = 64;
/// 512 code points, the most that `max_length` may be: eight times the default.
const UPPER_BOUND: usize = 8 * MAX_LENGTH;

/// A bound or a step, with the place it has in the order of its type, so that no comparison is
/// made through a trait where a `const fn` builds a parser.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Bound<T> {
    value: T,
    key: i128,
}

impl<T: fmt::Debug> fmt::Debug for Bound<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.fmt(f)
    }
}

/// Every option of every parser. A parser of a type that lacks one never sets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Options<T> {
    min: Option<Bound<T>>,
    exclusive_min: Option<Bound<T>>,
    max: Option<Bound<T>>,
    exclusive_max: Option<Bound<T>>,
    multiple_of: Option<Bound<T>>,
    fraction_digits: Option<u8>,
    min_length: Option<usize>,
    max_length: Option<usize>,
    z_reading: ZReading,
}

impl<T> Options<T> {
    const NONE: Self = Self {
        min: None,
        exclusive_min: None,
        max: None,
        exclusive_max: None,
        multiple_of: None,
        fraction_digits: None,
        min_length: None,
        max_length: None,
        z_reading: ZReading::Rfc9557,
    };

    /// The options that make no parser, and why. A length is judged where `spans` is true.
    const fn check(&self, spans: bool) -> Result<(), BuildError> {
        if spans {
            let max = match self.max_length {
                Some(max) => max,
                None => MAX_LENGTH,
            };
            if max == 0 {
                return Err(BuildError("max_length is 0, which admits no text"));
            }
            if max > UPPER_BOUND {
                return Err(BuildError("max_length is above 512, the most there is"));
            }
            if let Some(min) = self.min_length {
                if min > max {
                    return Err(BuildError("min_length is above max_length"));
                }
            }
        }
        if self.min.is_some() && self.exclusive_min.is_some() {
            return Err(BuildError("min and exclusive_min are both set"));
        }
        if self.max.is_some() && self.exclusive_max.is_some() {
            return Err(BuildError("max and exclusive_max are both set"));
        }
        if let Some(digits) = self.fraction_digits {
            if digits > 9 {
                return Err(BuildError("fraction_digits is above 9"));
            }
        }
        if let Some(step) = &self.multiple_of {
            if step.key <= 0 {
                return Err(BuildError("multiple_of is zero or negative"));
            }
        }
        let lower = match (&self.min, &self.exclusive_min) {
            (Some(bound), _) | (None, Some(bound)) => Some(bound.key),
            (None, None) => None,
        };
        let upper = match (&self.max, &self.exclusive_max) {
            (Some(bound), _) | (None, Some(bound)) => Some(bound.key),
            (None, None) => None,
        };
        if let (Some(lower), Some(upper)) = (lower, upper) {
            let exclusive = self.exclusive_min.is_some() || self.exclusive_max.is_some();
            if lower > upper || (lower == upper && exclusive) {
                return Err(BuildError(
                    "the lower bound is after the upper, or at it where either is exclusive",
                ));
            }
        }
        Ok(())
    }

    /// The most code points a duration's or a period's text may hold.
    const fn max(&self) -> usize {
        match self.max_length {
            Some(max) => max,
            None => MAX_LENGTH,
        }
    }

    /// The option that the length of a text breaks, `min_length` first, counted in code points: a
    /// character of any width is one, and so is each maximal subpart of octets that are no UTF-8.
    /// A text whose length in octets settles the answer is not read.
    fn length_violation(&self, text: &[u8]) -> Option<Constraint> {
        let max = self.max();
        if self
            .min_length
            .is_some_and(|min| is_shorter_than_code_points_bytes(text, min))
        {
            Some(Constraint::MinLength)
        } else if is_longer_than_code_points_bytes(text, max) {
            Some(Constraint::MaxLength)
        } else {
            None
        }
    }

    /// The first option that a value breaks, in the order of the contract's table. `key` is the
    /// value's place in the order of its type, and `fraction` the nanoseconds of its fraction.
    fn violation(&self, key: i128, fraction: u32) -> Option<Constraint> {
        if let Some(digits) = self.fraction_digits {
            // Checked at the build: `digits` is at most 9.
            if fraction % 10u32.pow(9 - u32::from(digits).min(9)) != 0 {
                return Some(Constraint::FractionDigits);
            }
        }
        if self.min.as_ref().is_some_and(|bound| key < bound.key) {
            return Some(Constraint::Min);
        }
        if self
            .exclusive_min
            .as_ref()
            .is_some_and(|bound| key <= bound.key)
        {
            return Some(Constraint::ExclusiveMin);
        }
        if self.max.as_ref().is_some_and(|bound| key > bound.key) {
            return Some(Constraint::Max);
        }
        if self
            .exclusive_max
            .as_ref()
            .is_some_and(|bound| key >= bound.key)
        {
            return Some(Constraint::ExclusiveMax);
        }
        if let Some(step) = &self.multiple_of {
            // The step is above 0, which the build has checked.
            if step.key > 0 && key.unsigned_abs() % step.key.unsigned_abs() != 0 {
                return Some(Constraint::MultipleOf);
            }
        }
        None
    }
}

/// The options that a parser of any type has: the bounds.
macro_rules! bound_setters {
    ($value:ty) => {
        /// Admits a value that is this one or after it.
        pub const fn min(mut self, value: $value) -> Self {
            self.options.min = Some(Bound {
                value,
                key: value.key(),
            });
            self
        }

        /// Admits a value that is after this one.
        pub const fn exclusive_min(mut self, value: $value) -> Self {
            self.options.exclusive_min = Some(Bound {
                value,
                key: value.key(),
            });
            self
        }

        /// Admits a value that is this one or before it.
        pub const fn max(mut self, value: $value) -> Self {
            self.options.max = Some(Bound {
                value,
                key: value.key(),
            });
            self
        }

        /// Admits a value that is before this one.
        pub const fn exclusive_max(mut self, value: $value) -> Self {
            self.options.exclusive_max = Some(Bound {
                value,
                key: value.key(),
            });
            self
        }
    };
}

macro_rules! fraction_digits_setter {
    () => {
        /// Admits a fraction of a second that is a whole number of 10^-n seconds, where `n` is 0
        /// to 9. Another `n` makes no parser.
        pub const fn fraction_digits(mut self, digits: u8) -> Self {
            self.options.fraction_digits = Some(digits);
            self
        }
    };
}

macro_rules! z_reading_setter {
    () => {
        /// Reads and judges `Z` as the [`ZReading`] says. It admits both and refuses no text, and
        /// is `Rfc9557` until given. A parser that is not given it reads `Z` as RFC 9557 does.
        pub const fn z_reading(mut self, z_reading: ZReading) -> Self {
            self.options.z_reading = z_reading;
            self
        }
    };
}

macro_rules! span_setters {
    ($value:ty) => {
        /// Admits a text of at least this many code points.
        pub const fn min_length(mut self, code_points: usize) -> Self {
            self.options.min_length = Some(code_points);
            self
        }

        /// Admits a text of at most this many code points, which is 1 to 512.
        pub const fn max_length(mut self, code_points: usize) -> Self {
            self.options.max_length = Some(code_points);
            self
        }

        /// Admits a value whose magnitude is a whole multiple of this one, which is above zero.
        pub const fn multiple_of(mut self, step: $value) -> Self {
            self.options.multiple_of = Some(Bound {
                value: step,
                key: step.key(),
            });
            self
        }
    };
}

/// A parser and its builder of one type of value. `$spans` is whether the type is read under a
/// length.
macro_rules! parser {
    (
        $(#[$parser_doc:meta])*
        $parser:ident, $builder:ident, $value:ty, $error:ident, $scan:expr, $spans:literal
    ) => {
        $(#[$parser_doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $parser {
            options: Options<$value>,
        }

        /// The options of a parser, set one at a time. A setter that is called twice keeps the
        /// second.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[must_use]
        pub struct $builder {
            options: Options<$value>,
        }

        impl $parser {
            /// The parser with no option set. It is what the plain reads of the value use.
            pub const ANY: Self = Self {
                options: Options::NONE,
            };

            /// Begins a parser whose options are set one at a time.
            pub const fn builder() -> $builder {
                $builder {
                    options: Options::NONE,
                }
            }

            /// Reads the text to a value.
            ///
            /// A text is anything that gives its bytes, a `str` or octets that may be no UTF-8. A
            /// range of a larger text is read from a slice of it, and an index counts from the
            /// slice's start.
            ///
            /// # Errors
            ///
            /// The text is of a length that the options refuse, or it is no value of the type, or
            /// it is one that the options refuse. A length is judged first, then the text, then
            /// the options on the value.
            pub fn parse<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<$value, $error> {
                self.check(text.as_ref())
            }

            /// Whether the text is one that [`parse`](Self::parse) reads.
            #[must_use]
            pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
                self.check(text.as_ref()).is_ok()
            }

            /// The option that a value breaks, or none. It judges the options on a value and not
            /// the length, which is a text's. A value that [`parse`](Self::parse) of this parser
            /// reads breaks none.
            #[must_use]
            pub fn violation(&self, value: &$value) -> Option<Constraint> {
                self.options.violation(value.key(), value.fraction())
            }

            fn check(&self, text: &[u8]) -> Result<$value, $error> {
                if $spans {
                    if let Some(constraint) = self.options.length_violation(text) {
                        let bound = match constraint {
                            Constraint::MinLength => self.options.min_length,
                            _ => Some(self.options.max()),
                        };
                        return Err($error::Constraint { constraint, bound });
                    }
                }
                let value = $scan(text, self.options.z_reading).map_err(|fault| match fault {
                    Fault::Syntax(reason, index) => $error::Syntax { reason, index },
                    Fault::Limit(limit, bound, index) => $error::Limit {
                        limit,
                        bound,
                        index,
                    },
                })?;
                match self.violation(&value) {
                    Some(constraint) => Err($error::Constraint {
                        constraint,
                        bound: None,
                    }),
                    None => Ok(value),
                }
            }
        }

        impl $builder {
            /// Makes the parser.
            ///
            /// # Errors
            ///
            /// Options make no parser in the cases that the parser's documentation lists. The
            /// error says which, and names the first it finds.
            pub const fn build(self) -> Result<$parser, BuildError> {
                match self.options.check($spans) {
                    Ok(()) => Ok($parser {
                        options: self.options,
                    }),
                    Err(error) => Err(error),
                }
            }
        }
    };
}

parser! {
    /// A reader of dates, whose options bound what is admitted.
    ///
    /// Each option is unset until it is given. A parser is `Copy` and its builder is `const`, so a
    /// `static` can hold one.
    ///
    /// | Option | Admits |
    /// |---|---|
    /// | `min`, `exclusive_min` | a date that is the bound and after, or after it |
    /// | `max`, `exclusive_max` | a date that is the bound and before, or before it |
    ///
    /// The options on the value are judged once the text is a date, in the order of the table, and
    /// the first that is broken is named. Options make no parser where `min` and `exclusive_min`
    /// are both set, or `max` and `exclusive_max`, or where the lower bound is after the upper, or
    /// at it where either is exclusive.
    ///
    /// ```
    /// use ltr8_datetime::{Constraint, Date, DateParser, DateTimeParserError};
    ///
    /// const START: Date = match Date::new(2026, 1, 1) {
    ///     Ok(date) => date,
    ///     Err(_) => panic!("a date that exists"),
    /// };
    /// const END: Date = match Date::new(2027, 1, 1) {
    ///     Ok(date) => date,
    ///     Err(_) => panic!("a date that exists"),
    /// };
    /// static THIS_YEAR: DateParser = match DateParser::builder()
    ///     .min(START)
    ///     .exclusive_max(END)
    ///     .build()
    /// {
    ///     Ok(parser) => parser,
    ///     Err(_) => panic!("options that admit something"),
    /// };
    ///
    /// assert!(THIS_YEAR.is_valid("2026-12-31"));
    /// assert!(matches!(
    ///     THIS_YEAR.parse("2027-01-01"),
    ///     Err(DateTimeParserError::Constraint { constraint: Constraint::ExclusiveMax, .. }),
    /// ));
    /// ```
    DateParser, DateParserBuilder, Date, DateTimeParserError, |text: &[u8], _: ZReading| read::date(text), false
}

parser! {
    /// A reader of times with an offset, whose options bound what is admitted.
    ///
    /// | Option | Admits |
    /// |---|---|
    /// | `fraction_digits` | a fraction that is a whole number of 10^-n seconds, n from 0 to 9 |
    /// | `min`, `exclusive_min` | a time of day at UTC at or after the bound, or after it |
    /// | `max`, `exclusive_max` | a time of day at UTC at or before the bound, or before it |
    /// | `z_reading` | no value: how `Z` is read, [`ZReading::Rfc9557`] where it is not set |
    ///
    /// A time is compared by its time of day at UTC, the offset as written taken from it, modulo a
    /// day, which is [`OffsetTime::cmp_utc`]. The options on the value are judged once the text is
    /// a time, in the order of the table. Options make no parser where `fraction_digits` is above
    /// 9, where `min` and `exclusive_min` are both set, or `max` and `exclusive_max`, or where the
    /// lower bound is after the upper, or at it where either is exclusive.
    OffsetTimeParser, OffsetTimeParserBuilder, OffsetTime, DateTimeParserError, read::time, false
}

parser! {
    /// A reader of date-times, whose options bound what is admitted.
    ///
    /// | Option | Admits |
    /// |---|---|
    /// | `fraction_digits` | a fraction that is a whole number of 10^-n seconds, n from 0 to 9 |
    /// | `min`, `exclusive_min` | an instant that is the bound's and after, or after it |
    /// | `max`, `exclusive_max` | an instant that is the bound's and before, or before it |
    /// | `z_reading` | no value: how `Z` is read, [`ZReading::Rfc9557`] where it is not set |
    ///
    /// A date-time is compared by its instant, which is [`OffsetDateTime::cmp_instant`]. The
    /// options on the value are judged once the text is a date-time, in the order of the table.
    /// Options make no parser in the cases that [`OffsetTimeParser`] lists.
    OffsetDateTimeParser, OffsetDateTimeParserBuilder, OffsetDateTime, DateTimeParserError,
    read::date_time, false
}

parser! {
    /// A reader of durations, whose options bound the text and what is admitted.
    ///
    /// | Option | Admits | Where it is not set |
    /// |---|---|---|
    /// | `min_length` | a text of at least this many code points, 0 or more | any length |
    /// | `max_length` | a text of at most this many code points, 1 to 512 | 64 |
    /// | `fraction_digits` | a fraction of a whole number of 10^-n seconds, n of 0 to 9 | any |
    /// | `min`, `exclusive_min` | a duration at or above the bound, or above it | any |
    /// | `max`, `exclusive_max` | a duration at or below the bound, or below it | any |
    /// | `multiple_of` | a duration whose magnitude is a whole multiple of the step | any |
    ///
    /// The length is judged first, in code points: a text of more than four times `max_length` in
    /// octets, or of fewer octets than `min_length`, is refused unread, and one between is counted.
    /// A text of a length the options refuse is refused for that, whatever else is wrong with it.
    /// The options on the value are judged once the text is a duration, in the order of the
    /// table. A duration is compared by its signed length. Options make no parser where
    /// `max_length` is 0 or above 512, where `min_length` is above `max_length`, set or by default,
    /// where `fraction_digits` is above 9, where `multiple_of` is zero or negative, where `min` and
    /// `exclusive_min` are both set, or `max` and `exclusive_max`, or where the lower bound is
    /// after the upper, or at it where either is exclusive.
    DurationParser, DurationParserBuilder, Duration, SpanParserError, |text: &[u8], _: ZReading| read::duration(text), true
}

parser! {
    /// A reader of periods, whose options bound the text and what is admitted.
    ///
    /// | Option | Admits | Where it is not set |
    /// |---|---|---|
    /// | `min_length` | a text of at least this many code points, 0 or more | any length |
    /// | `max_length` | a text of at most this many code points, 1 to 512 | 64 |
    /// | `min`, `exclusive_min` | a period that is the bound and more, or more than it | any |
    /// | `max`, `exclusive_max` | a period that is the bound and fewer, or fewer than it | any |
    /// | `multiple_of` | a period whose months are a whole multiple of the step's | any |
    ///
    /// A period is compared by its signed months. Options make no parser in the cases that
    /// [`DurationParser`] lists, but for `fraction_digits`, which a period has not.
    PeriodParser, PeriodParserBuilder, Period, SpanParserError, |text: &[u8], _: ZReading| read::period(text), true
}

impl DateParserBuilder {
    bound_setters!(Date);
}

impl OffsetTimeParserBuilder {
    bound_setters!(OffsetTime);
    fraction_digits_setter!();
    z_reading_setter!();
}

impl OffsetDateTimeParserBuilder {
    bound_setters!(OffsetDateTime);
    fraction_digits_setter!();
    z_reading_setter!();
}

impl DurationParserBuilder {
    bound_setters!(Duration);
    fraction_digits_setter!();
    span_setters!(Duration);
}

impl PeriodParserBuilder {
    bound_setters!(Period);
    span_setters!(Period);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The length is counted in code points: a character of any width is one, and so is each
    /// maximal subpart of octets that are no UTF-8. A text whose length in octets settles the
    /// answer is not read, so one of any size costs the same.
    #[test]
    fn the_length_is_counted_in_code_points() {
        let options = Options::<Duration> {
            min_length: Some(3),
            max_length: Some(10),
            ..Options::NONE
        };
        let ten = "\u{1F600}".repeat(10);
        let eleven = "\u{1F600}".repeat(11);
        let table: [(&Options<Duration>, &[u8], Option<Constraint>); 11] = [
            (&options, b"ab", Some(Constraint::MinLength)),
            (&options, b"abc", None),
            (&options, b"abcdefghij", None),
            (&options, b"abcdefghijk", Some(Constraint::MaxLength)),
            // One to four octets a code point.
            (
                &options,
                "\u{e9}\u{e9}".as_bytes(),
                Some(Constraint::MinLength),
            ),
            (&options, ten.as_bytes(), None),
            (&options, eleven.as_bytes(), Some(Constraint::MaxLength)),
            // Each maximal subpart of ill-formed octets is one: E2 82 is one, and ED A0 80 is
            // three.
            (&options, b"\xe2\x82\xe2\x82\xe2\x82", None),
            (
                &options,
                b"\xed\xa0\x80\xed\xa0\x80\xed\xa0\x80\xed\xa0\x80",
                Some(Constraint::MaxLength),
            ),
            (&Options::NONE, &[b'0'; 64], None),
            (&Options::NONE, &[b'0'; 65], Some(Constraint::MaxLength)),
        ];
        for (options, text, expected) in table {
            assert_eq!(options.length_violation(text), expected, "{text:?}");
        }
    }
}
