use core::error::Error;
use core::fmt;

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

/// The option that a text or a value breaks.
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
///         Constraint::FractionDigits => {}
///         Constraint::Min => {}
///         Constraint::ExclusiveMin => {}
///         Constraint::Max => {}
///         Constraint::ExclusiveMax => {}
///         Constraint::MultipleOf => {}
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Constraint {
    /// A duration's or a period's text is shorter than `min_length`.
    MinLength,
    /// A duration's or a period's text is longer than `max_length`, which is 64 where it is not
    /// set.
    MaxLength,
    /// The fraction is not a whole number of 10^-n seconds, where n is `fraction_digits`.
    FractionDigits,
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

/// A text refused, or a text or a value that a parser's options refuse, of a date, a time or a
/// date-time.
///
/// A refusal holds nothing of the text, so it is safe to log, and a constraint's refusal holds no
/// value: the `violation` of a parser judges one that the caller holds.
///
/// Both variants are `#[non_exhaustive]`, so that a member can be added to either, if it is
/// `Copy`, as the type is, and a program cannot make one:
///
/// ```compile_fail,E0639
/// use ltr8_datetime::{DateTimeParserError, DateTimeReason};
/// let _ = DateTimeParserError::Syntax { reason: DateTimeReason::End, index: 0 };
/// ```
///
/// ```compile_fail,E0639
/// use ltr8_datetime::{Constraint, DateTimeParserError};
/// let _ = DateTimeParserError::Constraint { constraint: Constraint::Min, bound: None };
/// ```
///
/// A `match` that names every member is not complete, since a member can be added:
///
/// ```compile_fail,E0004
/// use ltr8_datetime::DateTimeParserError;
/// fn names(value: DateTimeParserError) {
///     match value {
///         DateTimeParserError::Syntax{..} => {}
///         DateTimeParserError::Constraint{..} => {}
///         DateTimeParserError::Limit{..} => {}
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DateTimeParserError {
    /// The text is no date, time or date-time.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: DateTimeReason,
        /// Where, in bytes from the start of what was read, which stands before a character.
        index: usize,
    },
    /// The text is a date, a time or a date-time that the parser's options refuse.
    #[non_exhaustive]
    Constraint {
        /// The option that is broken.
        constraint: Constraint,
        /// The figure the text's length was held to, in code points: `min_length` or
        /// `max_length`, `None` for every other option. It is the option's figure, and nothing of
        /// the text.
        bound: Option<usize>,
    },
    /// The text passes a limit that no option moves.
    #[non_exhaustive]
    Limit {
        /// Which limit.
        limit: Limit,
        /// The figure of the limit the text passed.
        bound: i64,
        /// Where, in bytes from the start of what was read, as the syntax refusal's index is.
        index: usize,
    },
}

/// A text refused, or a text or a value that a parser's options refuse, of a duration or a period.
///
/// A refusal holds nothing of the text, and a constraint's refusal holds no value. Both variants
/// are `#[non_exhaustive]`, as those of [`DateTimeParserError`] are.
///
/// ```compile_fail,E0639
/// use ltr8_datetime::{SpanParserError, SpanReason};
/// let _ = SpanParserError::Syntax { reason: SpanReason::End, index: 0 };
/// ```
///
/// ```compile_fail,E0639
/// use ltr8_datetime::{Constraint, SpanParserError};
/// let _ = SpanParserError::Constraint { constraint: Constraint::Min, bound: None };
/// ```
///
/// A `match` that names every member is not complete, since a member can be added:
///
/// ```compile_fail,E0004
/// use ltr8_datetime::SpanParserError;
/// fn names(value: SpanParserError) {
///     match value {
///         SpanParserError::Syntax{..} => {}
///         SpanParserError::Constraint{..} => {}
///         SpanParserError::Limit{..} => {}
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpanParserError {
    /// The text is no duration or period.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: SpanReason,
        /// Where, in bytes from the start of what was read, which stands before a character.
        index: usize,
    },
    /// The text is of a length that the parser's options refuse, whatever else is wrong with it,
    /// or it is a duration or a period that they refuse.
    #[non_exhaustive]
    Constraint {
        /// The option that is broken.
        constraint: Constraint,
        /// The figure the text's length was held to, in code points: `min_length` or
        /// `max_length`, `None` for every other option. It is the option's figure, and nothing of
        /// the text.
        bound: Option<usize>,
    },
    /// The text passes a limit that no option moves.
    #[non_exhaustive]
    Limit {
        /// Which limit.
        limit: Limit,
        /// The figure of the limit the text passed.
        bound: i64,
        /// Where, in bytes from the start of what was read, as the syntax refusal's index is.
        index: usize,
    },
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
            Self::Constraint { constraint, .. } => constraint_message(*constraint, f),
            Self::Limit { limit, index, .. } => limit_message(*limit, *index, f),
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
            Self::Constraint { constraint, .. } => constraint_message(*constraint, f),
            Self::Limit { limit, index, .. } => limit_message(*limit, *index, f),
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

fn constraint_message(constraint: Constraint, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match constraint {
        Constraint::MinLength => "the text is shorter than min_length, counted in code points",
        Constraint::MaxLength => "the text is longer than max_length, counted in code points",
        Constraint::FractionDigits => "the fraction has more places than fraction_digits",
        Constraint::Min => "the value is before min",
        Constraint::ExclusiveMin => "the value is not after exclusive_min",
        Constraint::Max => "the value is after max",
        Constraint::ExclusiveMax => "the value is not before exclusive_max",
        Constraint::MultipleOf => "the value is no multiple of multiple_of",
    })
}

impl Error for DateTimeParserError {}
impl Error for SpanParserError {}

/// A value that a field or a conversion cannot make: a field outside its range, or a duration
/// that the library's range does not hold.
///
/// It names the first field that is wrong, in the order the constructor takes them. It holds no
/// value.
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

/// Options that make no parser. Its message says why.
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
