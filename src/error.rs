use core::error::Error;
use core::fmt;

use crate::value::{Date, Duration, OffsetDateTime, OffsetTime, Period};

/// Why a text is refused as no date, time or date-time.
///
/// A reason and its index name the same place in every port of the project. Here the index counts
/// bytes. The form is judged from the left first, then each field from the left, and the order of
/// the variants is that order. A fraction of ten digits or more is a [`Limit`], and no reason.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm. A
/// `match` that names every member is not complete:
///
/// ```compile_fail,E0004
/// use ltr8_datetime::DateTimeReason;
/// fn names(value: DateTimeReason) {
///     match value {
///         DateTimeReason::Digit => {}
///         DateTimeReason::Separator => {}
///         DateTimeReason::Offset => {}
///         DateTimeReason::End => {}
///         DateTimeReason::Trailing => {}
///         DateTimeReason::Month => {}
///         DateTimeReason::Day => {}
///         DateTimeReason::Hour => {}
///         DateTimeReason::Minute => {}
///         DateTimeReason::Second => {}
///         DateTimeReason::LeapSecond => {}
///         DateTimeReason::OffsetHour => {}
///         DateTimeReason::OffsetMinute => {}
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DateTimeReason {
    /// No digit where one belongs, a fraction's first digit among them. The index is that
    /// character.
    Digit,
    /// Not the `-`, `:` or `T` that the form has there. The index is that character.
    Separator,
    /// After the seconds or the fraction, neither `.`, `Z`, `z`, `+` nor `-`. The index is that
    /// character.
    Offset,
    /// The text ends where the form goes on. The index is the length of the text.
    End,
    /// A character after the form is complete. The index is that character.
    Trailing,
    /// A month outside `01` to `12`. The index is its first digit.
    Month,
    /// A day outside `01` to the month's length. The index is its first digit.
    Day,
    /// An hour past `23`. The index is its first digit.
    Hour,
    /// A minute past `59`. The index is its first digit.
    Minute,
    /// A second past `60`. The index is its first digit.
    Second,
    /// A second of `60`, which the library refuses. The index is its first digit.
    LeapSecond,
    /// An offset's hour past `23`. The index is its first digit.
    OffsetHour,
    /// An offset's minute past `59`. The index is its first digit.
    OffsetMinute,
}

/// Why a text is refused as no duration or period.
///
/// The index counts bytes. The form is judged from the left first. A fraction of ten digits or
/// more, a duration past 2^63 - 1 nanoseconds and a period past 32 bits of months are each a
/// [`Limit`], and no reason.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm. A
/// `match` that names every member is not complete:
///
/// ```compile_fail,E0004
/// use ltr8_datetime::SpanReason;
/// fn names(value: SpanReason) {
///     match value {
///         SpanReason::Digit => {}
///         SpanReason::Designator => {}
///         SpanReason::Component => {}
///         SpanReason::Order => {}
///         SpanReason::End => {}
///         SpanReason::Trailing => {}
///         SpanReason::Empty => {}
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpanReason {
    /// No digit where one belongs: after `P` with no component, after `T`, after a component of the
    /// time part, after `.`. The index is that character.
    Digit,
    /// A character where a designator or the `P` belongs, a lower-case one among them, and in a
    /// duration, after a day, anything but `T`. The index is that character.
    Designator,
    /// A component the format does not hold: `Y` or `M` before a duration's `T`, or in a period a
    /// `W` or `D` after digits, or a `T` where a component begins (`P3T` is a `Designator`). The
    /// index is that character.
    Component,
    /// A designator out of order or repeated. The index is that designator.
    Order,
    /// The text ends where the form goes on. The index is the length of the text.
    End,
    /// A character after a week's `W`, a duration's `S` or a period's `M`. The index is that
    /// character.
    Trailing,
    /// No component: `P`, `-P` and `PT`. The index is the length of the text.
    Empty,
}

/// The bound of a format that a text or a value breaks: a length, which [`Length`] names, or a
/// bound on the value or its step, which [`Bound`] names.
///
/// A minor version may add a constraint; a caller that matches every one keeps a default arm. A
/// `match` that names every member is not complete:
///
/// ```compile_fail,E0004
/// use ltr8_datetime::Constraint;
/// fn names(value: Constraint) {
///     match value {
///         Constraint::MinLength => {}
///         Constraint::MaxLength => {}
///         Constraint::Min => {}
///         Constraint::ExclusiveMin => {}
///         Constraint::Max => {}
///         Constraint::ExclusiveMax => {}
///         Constraint::MultipleOf => {}
///     }
/// }
/// ```
///
/// [`Length`]: SpanParserError::Length
/// [`Bound`]: SpanParserError::Bound
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Constraint {
    /// A duration's or a period's text is shorter than `min_length`.
    MinLength,
    /// A duration's or a period's text is longer than `max_length`, which is 64 where it is not
    /// set.
    MaxLength,
    /// The value is before `min`.
    Min,
    /// The value is not after `exclusive_min`.
    ExclusiveMin,
    /// The value is after `max`.
    Max,
    /// The value is not before `exclusive_max`.
    ExclusiveMax,
    /// The magnitude is no whole multiple of `multiple_of`.
    MultipleOf,
}

/// The limit that a text passes: a bound no option moves, so that its receiver must store the value
/// another way or use another reader.
///
/// A minor version may add a limit; a caller that matches every limit keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Limit {
    /// A fraction of a second of more than nine digits, in a time, a date-time or a duration. The
    /// bound is 9. The index is the tenth digit.
    FractionLength,
    /// A duration past 2^63 - 1 nanoseconds either side of zero. The bound is `i64::MAX`. The index
    /// is the first digit of the component that carries the sum past it.
    Magnitude,
    /// A period past 2^31 - 1 months, or past -2^31. The bound is the one it passed, `i32::MAX` or
    /// `i32::MIN`. The index is the first digit of the component that carries the sum past it.
    MonthsRange,
}

/// The bound or the step of a date's, a time's or a date-time's format that a value breaks, in its
/// own type: a [`DateFormat`](crate::DateFormat)'s is a `Date`, and so on.
///
/// A minor version may add a member; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DateTimeBound {
    /// A bound of a [`DateFormat`](crate::DateFormat).
    Date(Date),
    /// A bound of a [`TimeFormat`](crate::TimeFormat).
    Time(OffsetTime),
    /// A bound of a [`DateTimeFormat`](crate::DateTimeFormat).
    DateTime(OffsetDateTime),
    /// A bound of an [`EpochSecondsFormat`](crate::EpochSecondsFormat), a count of seconds.
    EpochSeconds(i64),
}

/// The bound or the step of a duration's or a period's format that a value breaks, in its own
/// type.
///
/// A minor version may add a member; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpanBound {
    /// A bound or the step of a [`DurationFormat`](crate::DurationFormat).
    Duration(Duration),
    /// A bound or the step of a [`PeriodFormat`](crate::PeriodFormat).
    Period(Period),
}

/// A text refused, or a text or a value that a format's options refuse, of a date, a time, a
/// date-time or a count of seconds: what every read and write of a
/// [`DateFormat`](crate::DateFormat), a [`TimeFormat`](crate::TimeFormat), a
/// [`DateTimeFormat`](crate::DateTimeFormat) and an
/// [`EpochSecondsFormat`](crate::EpochSecondsFormat) answers when it refuses.
///
/// It holds nothing of the text or of the value read or written, so it is safe to log: a reason
/// and an index, a limit and its figure, or which option was broken and the option's own figure or
/// bound. A caller that wants an error of its own makes it from this one at the call, with
/// `map_err` or a `From` of its own, where it holds the text and the format.
///
/// Every variant is `#[non_exhaustive]`, so that a member can be added to it, and a program cannot
/// make one:
///
/// ```compile_fail,E0639
/// use ltr8_datetime::{DateTimeParserError, DateTimeReason};
/// let _ = DateTimeParserError::Syntax { reason: DateTimeReason::End, index: 0 };
/// ```
///
/// ```compile_fail,E0639
/// use ltr8_datetime::DateTimeParserError;
/// let _ = DateTimeParserError::FractionDigits { bound: 3 };
/// ```
///
/// A `match` that names every member is not complete, since a member can be added:
///
/// ```compile_fail,E0004
/// use ltr8_datetime::DateTimeParserError;
/// fn names(value: DateTimeParserError) {
///     match value {
///         DateTimeParserError::Syntax { .. } => {}
///         DateTimeParserError::Length { .. } => {}
///         DateTimeParserError::Bound { .. } => {}
///         DateTimeParserError::FractionDigits { .. } => {}
///         DateTimeParserError::Limit { .. } => {}
///         DateTimeParserError::Unwritable { .. } => {}
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DateTimeParserError {
    /// The text is no date, time, date-time or count of seconds.
    ///
    /// A read gives it, and a write of a text (`write_str`), which judges the text as a read does.
    /// A write of a value or of its parts never gives it, but a write of a count of more digits
    /// than its format's `max_digits`, at the first digit past them in the text it would append.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: DateTimeReason,
        /// Where, in bytes from the start of the text given, which stands before a character.
        index: usize,
    },
    /// The text, or the text a write would append, is shorter than the format's `min_length` or
    /// longer than its `max_length`, counted in code points. Only a count of seconds has a length
    /// to judge.
    #[non_exhaustive]
    Length {
        /// Which bound: `MinLength` or `MaxLength`.
        constraint: Constraint,
        /// The length of the text in code points: of the text read, or of the text a write would
        /// append. A read that makes no error counts none.
        count: u64,
        /// The format's bound, in code points.
        bound: u64,
    },
    /// The value read, or the value to be written, is outside a bound of the format: `min`,
    /// `exclusive_min`, `max` or `exclusive_max`.
    #[non_exhaustive]
    Bound {
        /// Which bound: `Min`, `ExclusiveMin`, `Max` or `ExclusiveMax`.
        constraint: Constraint,
        /// The format's bound, in its own type: the format's figure, and nothing of the text.
        bound: DateTimeBound,
    },
    /// The fraction of a second of the value read, or to be written, is no whole number of
    /// 10^-`bound` seconds: it has more places than the format's `fraction_digits`.
    #[non_exhaustive]
    FractionDigits {
        /// The format's `fraction_digits`, 0 to 9.
        bound: u64,
    },
    /// The text passes a limit that no option moves. A read gives it, and a write of a text.
    #[non_exhaustive]
    Limit {
        /// Which limit.
        limit: Limit,
        /// The figure of the limit the text passed.
        bound: i64,
        /// Where, in bytes from the start of the text given, as the syntax refusal's index is.
        index: usize,
    },
    /// Parts given to a write that make no value of the library, and so have no text: a month of
    /// 13, a year past 9999. Only a write of parts gives it; no read does, and no write of a value.
    #[non_exhaustive]
    Unwritable {
        /// The first part that is wrong, as the value's constructor names it.
        reason: RangeError,
    },
}

/// A text refused, or a text or a value that a format's options refuse, of a duration or a period:
/// what every read and write of a [`DurationFormat`](crate::DurationFormat) and a
/// [`PeriodFormat`](crate::PeriodFormat) answers when it refuses.
///
/// It holds nothing of the text or of the value, as [`DateTimeParserError`] holds none. Every
/// variant is `#[non_exhaustive]`, as those of [`DateTimeParserError`] are.
///
/// ```compile_fail,E0639
/// use ltr8_datetime::{SpanParserError, SpanReason};
/// let _ = SpanParserError::Syntax { reason: SpanReason::End, index: 0 };
/// ```
///
/// ```compile_fail,E0639
/// use ltr8_datetime::{Constraint, SpanParserError};
/// let _ = SpanParserError::Length { constraint: Constraint::MaxLength, count: 65, bound: 64 };
/// ```
///
/// A `match` that names every member is not complete, since a member can be added:
///
/// ```compile_fail,E0004
/// use ltr8_datetime::SpanParserError;
/// fn names(value: SpanParserError) {
///     match value {
///         SpanParserError::Syntax { .. } => {}
///         SpanParserError::Length { .. } => {}
///         SpanParserError::Bound { .. } => {}
///         SpanParserError::FractionDigits { .. } => {}
///         SpanParserError::Limit { .. } => {}
///         SpanParserError::Unwritable { .. } => {}
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpanParserError {
    /// The text is no duration or period. A read gives it, and a write of a text.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: SpanReason,
        /// Where, in bytes from the start of the text given, which stands before a character.
        index: usize,
    },
    /// The text read, or the text a write would append, is of a length that the format's options
    /// refuse, whatever else is wrong with it.
    #[non_exhaustive]
    Length {
        /// Which bound is broken: `MinLength` or `MaxLength`.
        constraint: Constraint,
        /// The length, in code points: of the text a read was given, counted only for this error,
        /// or of the text a write would have appended.
        count: u64,
        /// The bound in force, in code points: the format's `min_length` or `max_length`.
        bound: u64,
    },
    /// The value read, or the value to be written, is outside a bound of the format, or off its
    /// step: `min`, `exclusive_min`, `max`, `exclusive_max` or `multiple_of`.
    #[non_exhaustive]
    Bound {
        /// Which bound: `Min`, `ExclusiveMin`, `Max`, `ExclusiveMax` or `MultipleOf`.
        constraint: Constraint,
        /// The format's bound or step, in its own type.
        bound: SpanBound,
    },
    /// The fraction of a second of a duration is no whole number of 10^-`bound` seconds. A period
    /// has no fraction, and never gives it.
    #[non_exhaustive]
    FractionDigits {
        /// The format's `fraction_digits`, 0 to 9.
        bound: u64,
    },
    /// The text passes a limit that no option moves. A read gives it, and a write of a text.
    #[non_exhaustive]
    Limit {
        /// Which limit.
        limit: Limit,
        /// The figure of the limit the text passed.
        bound: i64,
        /// Where, in bytes from the start of the text given, as the syntax refusal's index is.
        index: usize,
    },
    /// Parts given to a write that make no value: a duration of `i64::MIN` nanoseconds, which is
    /// past the range. Only a duration's write of parts gives it.
    #[non_exhaustive]
    Unwritable {
        /// What is wrong, as the value's constructor names it.
        reason: RangeError,
    },
}

impl fmt::Display for DateTimeBound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Date(date) => date.fmt(f),
            Self::Time(time) => time.fmt(f),
            Self::DateTime(date_time) => date_time.fmt(f),
            Self::EpochSeconds(seconds) => seconds.fmt(f),
        }
    }
}

impl fmt::Display for SpanBound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Duration(duration) => duration.fmt(f),
            Self::Period(period) => period.fmt(f),
        }
    }
}

impl fmt::Display for DateTimeParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { reason, index } => {
                f.write_str(match reason {
                    DateTimeReason::Digit => "no digit where one belongs",
                    DateTimeReason::Separator => "not the separator that belongs here",
                    DateTimeReason::Offset => "neither a fraction nor an offset where one belongs",
                    DateTimeReason::End => "the text ends where the form goes on",
                    DateTimeReason::Trailing => "a character after the form is complete",
                    DateTimeReason::Month => "a month outside 01 to 12",
                    DateTimeReason::Day => "a day that the month does not have",
                    DateTimeReason::Hour => "an hour past 23",
                    DateTimeReason::Minute => "a minute past 59",
                    DateTimeReason::Second => "a second past 60",
                    DateTimeReason::LeapSecond => "a second of 60, which is refused",
                    DateTimeReason::OffsetHour => "an offset hour past 23",
                    DateTimeReason::OffsetMinute => "an offset minute past 59",
                })?;
                write!(f, ", at byte {index}")
            }
            Self::Length {
                constraint,
                count,
                bound,
            } => length_message(*constraint, *count, *bound, f),
            Self::Bound { constraint, bound } => bound_message(*constraint, bound, f),
            Self::FractionDigits { bound } => fraction_message(*bound, f),
            Self::Limit { limit, index, .. } => limit_message(*limit, *index, f),
            Self::Unwritable { reason } => unwritable_message(*reason, f),
        }
    }
}

impl fmt::Display for SpanParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { reason, index } => {
                f.write_str(match reason {
                    SpanReason::Digit => "no digit where one belongs",
                    SpanReason::Designator => "no designator where one belongs",
                    SpanReason::Component => "a component that the format does not hold",
                    SpanReason::Order => "a designator out of order or repeated",
                    SpanReason::End => "the text ends where the form goes on",
                    SpanReason::Trailing => "a character after the form is complete",
                    SpanReason::Empty => "no component",
                })?;
                write!(f, ", at byte {index}")
            }
            Self::Length {
                constraint,
                count,
                bound,
            } => length_message(*constraint, *count, *bound, f),
            Self::Bound { constraint, bound } => bound_message(*constraint, bound, f),
            Self::FractionDigits { bound } => fraction_message(*bound, f),
            Self::Limit { limit, index, .. } => limit_message(*limit, *index, f),
            Self::Unwritable { reason } => unwritable_message(*reason, f),
        }
    }
}

fn limit_message(limit: Limit, index: usize, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match limit {
        Limit::FractionLength => "a fraction of more than nine digits",
        Limit::Magnitude => "a duration past 2^63 - 1 nanoseconds",
        Limit::MonthsRange => "a period past 32 bits of months",
    })?;
    write!(f, ", at byte {index}")
}

fn length_message(
    constraint: Constraint,
    count: u64,
    bound: u64,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    let than = match constraint {
        Constraint::MinLength => "shorter than min_length",
        _ => "longer than max_length",
    };
    let points = if count == 1 {
        "code point"
    } else {
        "code points"
    };
    write!(f, "the text is {count} {points}, {than}, {bound}")
}

fn bound_message(
    constraint: Constraint,
    bound: &dyn fmt::Display,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    let what = match constraint {
        Constraint::Min => "before min",
        Constraint::ExclusiveMin => "not after exclusive_min",
        Constraint::Max => "after max",
        Constraint::ExclusiveMax => "not before exclusive_max",
        _ => "no multiple of multiple_of",
    };
    write!(f, "the value is {what}, {bound}")
}

fn fraction_message(bound: u64, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(
        f,
        "the fraction has more places than fraction_digits, {bound}"
    )
}

fn unwritable_message(reason: RangeError, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "parts that make no value, and have no text: {reason}")
}

impl Error for DateTimeParserError {}
impl Error for SpanParserError {}

/// A value that a field or a conversion cannot make: a field outside its range, or a duration
/// that the library's range does not hold.
///
/// It names the first field that is wrong, in the order the constructor takes them. It holds no
/// value. A write of parts that make no value refuses them with it, as the `Unwritable` of the
/// format's error.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm. A
/// `match` that names every member is not complete:
///
/// ```compile_fail,E0004
/// use ltr8_datetime::RangeError;
/// fn names(value: RangeError) {
///     match value {
///         RangeError::Year => {}
///         RangeError::Month => {}
///         RangeError::Day => {}
///         RangeError::Hour => {}
///         RangeError::Minute => {}
///         RangeError::Second => {}
///         RangeError::Nanosecond => {}
///         RangeError::OffsetMinutes => {}
///         RangeError::UnknownOffset => {}
///         RangeError::Magnitude => {}
///         RangeError::Negative => {}
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RangeError {
    /// A year past 9999.
    Year,
    /// A month outside 1 to 12.
    Month,
    /// A day outside 1 to the month's length.
    Day,
    /// An hour past 23.
    Hour,
    /// A minute past 59.
    Minute,
    /// A second past 59. A second of 60 is no value of the library.
    Second,
    /// A fraction of a second of 10^9 nanoseconds or more.
    Nanosecond,
    /// An offset outside -1439 to 1439 minutes, which are `-23:59` and `+23:59`.
    OffsetMinutes,
    /// The unknown offset, which is of 0 minutes, given with an offset that is not.
    UnknownOffset,
    /// A count of nanoseconds past 2^63 - 1 either side of zero, which `i64::MIN` is, or a
    /// `core::time::Duration` past 2^63 - 1 nanoseconds.
    Magnitude,
    /// A negative duration, which `core::time::Duration` cannot hold.
    Negative,
}

impl fmt::Display for RangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Year => "a year past 9999",
            Self::Month => "a month outside 1 to 12",
            Self::Day => "a day that the month does not have",
            Self::Hour => "an hour past 23",
            Self::Minute => "a minute past 59",
            Self::Second => "a second past 59",
            Self::Nanosecond => "a fraction of a second of a second or more",
            Self::OffsetMinutes => "an offset past 23:59 either side of zero",
            Self::UnknownOffset => "an unknown offset that is not zero",
            Self::Magnitude => "a duration past 2^63 - 1 nanoseconds",
            Self::Negative => "a negative duration",
        })
    }
}

impl Error for RangeError {}

/// Options that make no format. Its message says why.
///
/// Its field is private, so that a program cannot make one, and a reason can be added:
///
/// ```compile_fail,E0423
/// let _ = ltr8_datetime::BuildError("no reason");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BuildError(pub(crate) &'static str);

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Error for BuildError {}
