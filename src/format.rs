//! The formats: each reads one type of value from text and writes it back, under one set of
//! options.

use core::convert::Infallible;
use core::fmt;
use core::str;

use ltr8_unicode_units::{
    code_point_length, is_longer_than_code_points_bytes, is_shorter_than_code_points_bytes,
};

use crate::error::{
    BuildError, Constraint, DateTimeBound, DateTimeParserError, DateTimeReason, RangeError,
    SpanBound, SpanParserError, SpanReason,
};
use crate::read;
use crate::sink::Sink;
use crate::value::{Date, Duration, OffsetDateTime, OffsetTime, Period, ZReading};
use crate::write::Text;

/// 64 code points, the longest text of a duration or a period that a format admits where no option
/// says otherwise.
const MAX_LENGTH: u64 = 64;
/// 512 code points, the most that `max_length` may be: eight times the default.
const UPPER_BOUND: u64 = 8 * MAX_LENGTH;

/// A bound or a step, with the place it has in the order of its type, so that no comparison is
/// made through a trait where a `const fn` builds a format.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Held<T> {
    value: T,
    key: i128,
}

impl<T: fmt::Debug> fmt::Debug for Held<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.fmt(f)
    }
}

/// Every option of every format. A format of a type that lacks one never sets it. A format of a
/// duration or a period holds its lengths in force, the defaults filled in, once it is built, so
/// that two formats of the same options in force are equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Options<T> {
    min: Option<Held<T>>,
    exclusive_min: Option<Held<T>>,
    max: Option<Held<T>>,
    exclusive_max: Option<Held<T>>,
    multiple_of: Option<Held<T>>,
    fraction_digits: Option<u64>,
    min_length: Option<u64>,
    max_length: Option<u64>,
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

    /// Why the options make no format, if they make none. A length is judged where `spans` is
    /// true.
    const fn check(&self, spans: bool) -> Result<(), BuildError> {
        if spans {
            let max = self.max_length_in_force();
            if max == 0 {
                return Err(BuildError("max_length is 0, which admits no text"));
            }
            if max > UPPER_BOUND {
                return Err(BuildError("max_length is above 512, the most there is"));
            }
            if self.min_length_in_force() > max {
                return Err(BuildError("min_length is above max_length"));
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

    const fn min_length_in_force(&self) -> u64 {
        match self.min_length {
            Some(min) => min,
            None => 0,
        }
    }

    const fn max_length_in_force(&self) -> u64 {
        match self.max_length {
            Some(max) => max,
            None => MAX_LENGTH,
        }
    }

    /// The bound of the length that a text read breaks, `min_length` first, and its figure,
    /// counted in code points: a character of any width is one, and so is each maximal subpart of
    /// octets that are no UTF-8. A text whose length in octets settles the answer is not read.
    fn length_broken(&self, text: &[u8]) -> Option<(Constraint, u64)> {
        let min = self.min_length_in_force();
        let max = self.max_length_in_force();
        if min > 0 && is_shorter_than_code_points_bytes(text, figure(min)) {
            Some((Constraint::MinLength, min))
        } else if is_longer_than_code_points_bytes(text, figure(max)) {
            Some((Constraint::MaxLength, max))
        } else {
            None
        }
    }

    /// The bound of the length that a written text of `count` code points breaks, `min_length`
    /// first, and its figure.
    const fn spelling_broken(&self, count: u64) -> Option<(Constraint, u64)> {
        let min = self.min_length_in_force();
        let max = self.max_length_in_force();
        if count < min {
            Some((Constraint::MinLength, min))
        } else if count > max {
            Some((Constraint::MaxLength, max))
        } else {
            None
        }
    }
}

/// A figure of the options as a count of code points to judge by. Every length a format holds is
/// at most 512, which every `usize` holds.
fn figure(figure: u64) -> usize {
    usize::try_from(figure).unwrap_or(usize::MAX)
}

/// The judged text as a `str`. Every text a format reads is ASCII, so it is never `None`.
fn judged_str(text: &[u8]) -> Option<&str> {
    str::from_utf8(text).ok()
}

/// Why a text or a value is refused, before its error is made, so that a quiet read and a check
/// make none. `L` is `()` for a type whose text is held to a length, and `Infallible` for one whose
/// is not, so that no such fault is made of it.
enum Fault<T: Value> {
    /// The length, which bound, and the bound's figure. The count is the spelling's, of a write,
    /// and none of a read, whose text is counted only when its error is made.
    Length(T::Lengths, Constraint, Option<u64>, u64),
    Scan(read::Fault<T::Reason>),
    FractionDigits(u64),
    Bound(Constraint, T),
}

/// What a format needs of the type it reads and writes.
trait Value: Copy {
    /// `()` where a text of the type is held to a length, and `Infallible` where it is not.
    type Lengths: Copy;
    type Reason;
    type Error;
    /// The witness that a text of the type is held to a length, or none.
    const LENGTHS: Option<Self::Lengths>;
    fn key(&self) -> i128;
    fn fraction(&self) -> u32;
    fn scan(text: &[u8], z_reading: ZReading) -> Result<Self, read::Fault<Self::Reason>>;
    fn spell(&self, text: &mut Text, z_reading: ZReading);
    /// The error of a fault, of the text given to a read or a write of a text, or of none.
    fn error(fault: Fault<Self>, text: &[u8]) -> Self::Error;
}

/// The length in code points of a text that a read refused for its length, counted only for its
/// error.
fn count(text: &[u8]) -> u64 {
    u64::try_from(code_point_length(text)).unwrap_or(u64::MAX)
}

/// The `Value` of a date, a time and a date-time, whose texts are held to no length.
macro_rules! date_time_value {
    ($value:ty, $wrap:path, $fraction:expr, $scan:expr, $spell:expr) => {
        impl Value for $value {
            type Lengths = Infallible;
            type Reason = DateTimeReason;
            type Error = DateTimeParserError;
            const LENGTHS: Option<Infallible> = None;
            fn key(&self) -> i128 {
                <$value>::key(self)
            }
            fn fraction(&self) -> u32 {
                $fraction(self)
            }
            fn scan(text: &[u8], z_reading: ZReading) -> Result<Self, read::Fault<DateTimeReason>> {
                $scan(text, z_reading)
            }
            fn spell(&self, text: &mut Text, z_reading: ZReading) {
                $spell(self, text, z_reading);
            }
            fn error(fault: Fault<Self>, _: &[u8]) -> DateTimeParserError {
                match fault {
                    Fault::Length(never, ..) => match never {},
                    Fault::Scan(read::Fault::Syntax(reason, index)) => {
                        DateTimeParserError::Syntax { reason, index }
                    }
                    Fault::Scan(read::Fault::Limit(limit, bound, index)) => {
                        DateTimeParserError::Limit {
                            limit,
                            bound,
                            index,
                        }
                    }
                    Fault::FractionDigits(bound) => DateTimeParserError::FractionDigits { bound },
                    Fault::Bound(constraint, bound) => DateTimeParserError::Bound {
                        constraint,
                        bound: $wrap(bound),
                    },
                }
            }
        }
    };
}

date_time_value!(
    Date,
    DateTimeBound::Date,
    |_: &Date| 0,
    |text, _| read::date(text),
    |date: &Date, text: &mut Text, _| text.date(date)
);
date_time_value!(
    OffsetTime,
    DateTimeBound::Time,
    |time: &OffsetTime| time.nanosecond(),
    read::time,
    |time: &OffsetTime, text: &mut Text, z_reading| text.time(time, z_reading)
);
date_time_value!(
    OffsetDateTime,
    DateTimeBound::DateTime,
    |date_time: &OffsetDateTime| date_time.time().nanosecond(),
    read::date_time,
    |date_time: &OffsetDateTime, text: &mut Text, z_reading| {
        text.date(&date_time.date());
        text.byte(b'T');
        text.time(&date_time.time(), z_reading);
    }
);

/// The `Value` of a duration and a period, whose texts are held to a length.
macro_rules! span_value {
    ($value:ty, $wrap:path, $fraction:expr, $scan:path, $spell:ident) => {
        impl Value for $value {
            type Lengths = ();
            type Reason = SpanReason;
            type Error = SpanParserError;
            const LENGTHS: Option<()> = Some(());
            fn key(&self) -> i128 {
                <$value>::key(self)
            }
            fn fraction(&self) -> u32 {
                $fraction(self)
            }
            fn scan(text: &[u8], _: ZReading) -> Result<Self, read::Fault<SpanReason>> {
                $scan(text)
            }
            fn spell(&self, text: &mut Text, _: ZReading) {
                text.$spell(self);
            }
            fn error(fault: Fault<Self>, text: &[u8]) -> SpanParserError {
                match fault {
                    Fault::Length((), constraint, spelt, bound) => SpanParserError::Length {
                        constraint,
                        count: match spelt {
                            Some(count) => count,
                            None => count(text),
                        },
                        bound,
                    },
                    Fault::Scan(read::Fault::Syntax(reason, index)) => {
                        SpanParserError::Syntax { reason, index }
                    }
                    Fault::Scan(read::Fault::Limit(limit, bound, index)) => {
                        SpanParserError::Limit {
                            limit,
                            bound,
                            index,
                        }
                    }
                    Fault::FractionDigits(bound) => SpanParserError::FractionDigits { bound },
                    Fault::Bound(constraint, bound) => SpanParserError::Bound {
                        constraint,
                        bound: $wrap(bound),
                    },
                }
            }
        }
    };
}

span_value!(
    Duration,
    SpanBound::Duration,
    Duration::fraction,
    read::duration,
    duration
);
span_value!(
    Period,
    SpanBound::Period,
    |_: &Period| 0,
    read::period,
    period
);

impl<T: Value> Options<T> {
    /// The first option that a value breaks, in the order of the format's table.
    fn broken(&self, value: T) -> Option<Fault<T>> {
        let key = value.key();
        if let Some(digits) = self.fraction_digits {
            // The build has held `digits` to at most 9.
            let places = 9 - u32::try_from(digits.min(9)).unwrap_or(9);
            if value.fraction() % 10u32.pow(places) != 0 {
                return Some(Fault::FractionDigits(digits));
            }
        }
        if let Some(bound) = self.min.filter(|bound| key < bound.key) {
            return Some(Fault::Bound(Constraint::Min, bound.value));
        }
        if let Some(bound) = self.exclusive_min.filter(|bound| key <= bound.key) {
            return Some(Fault::Bound(Constraint::ExclusiveMin, bound.value));
        }
        if let Some(bound) = self.max.filter(|bound| key > bound.key) {
            return Some(Fault::Bound(Constraint::Max, bound.value));
        }
        if let Some(bound) = self.exclusive_max.filter(|bound| key >= bound.key) {
            return Some(Fault::Bound(Constraint::ExclusiveMax, bound.value));
        }
        // The build has held the step above 0, so the remainder is of a divisor above 0.
        if let Some(step) = self
            .multiple_of
            .filter(|step| key.unsigned_abs() % step.key.unsigned_abs().max(1) != 0)
        {
            return Some(Fault::Bound(Constraint::MultipleOf, step.value));
        }
        None
    }

    /// The one judgement behind every read: the length, the form, then the options on the value.
    fn judged(&self, text: &[u8]) -> Result<T, Fault<T>> {
        if let Some(lengths) = T::LENGTHS {
            if let Some((constraint, bound)) = self.length_broken(text) {
                return Err(Fault::Length(lengths, constraint, None, bound));
            }
        }
        let value = T::scan(text, self.z_reading).map_err(Fault::Scan)?;
        match self.broken(value) {
            Some(fault) => Err(fault),
            None => Ok(value),
        }
    }

    /// The text that a write of the value appends, spelt on the stack, or why the write is
    /// refused: the length of the text first, then the options on the value.
    fn spelled(&self, value: T) -> Result<Text, Fault<T>> {
        let mut text = Text::new();
        value.spell(&mut text, self.z_reading);
        if let Some(lengths) = T::LENGTHS {
            // The text of a value is ASCII, so its length in code points is its length in bytes.
            let count = u64::try_from(text.as_str().len()).unwrap_or(u64::MAX);
            if let Some((constraint, bound)) = self.spelling_broken(count) {
                return Err(Fault::Length(lengths, constraint, Some(count), bound));
            }
        }
        match self.broken(value) {
            Some(fault) => Err(fault),
            None => Ok(text),
        }
    }

    fn read(&self, text: &[u8]) -> Result<T, T::Error> {
        self.judged(text).map_err(|fault| T::error(fault, text))
    }

    fn write<S: Sink>(&self, sink: &mut S, value: T) -> Result<(), T::Error> {
        let text = self.spelled(value).map_err(|fault| T::error(fault, &[]))?;
        let text = text.as_str();
        sink.reserve_bytes(text.len());
        sink.append(text);
        Ok(())
    }

    fn write_str<S: Sink>(&self, sink: &mut S, text: &str) -> Result<(), T::Error> {
        self.read(text.as_bytes())?;
        sink.reserve_bytes(text.len());
        sink.append(text);
        Ok(())
    }
}

/// The options that a format of any type has: the bounds.
macro_rules! bound_setters {
    ($value:ty, $noun:literal) => {
        #[doc = concat!("Admits ", $noun, " that is this one or after it.")]
        pub const fn min(mut self, value: $value) -> Self {
            self.options.min = Some(Held {
                value,
                key: value.key(),
            });
            self
        }

        #[doc = concat!("Admits ", $noun, " that is after this one.")]
        pub const fn exclusive_min(mut self, value: $value) -> Self {
            self.options.exclusive_min = Some(Held {
                value,
                key: value.key(),
            });
            self
        }

        #[doc = concat!("Admits ", $noun, " that is this one or before it.")]
        pub const fn max(mut self, value: $value) -> Self {
            self.options.max = Some(Held {
                value,
                key: value.key(),
            });
            self
        }

        #[doc = concat!("Admits ", $noun, " that is before this one.")]
        pub const fn exclusive_max(mut self, value: $value) -> Self {
            self.options.exclusive_max = Some(Held {
                value,
                key: value.key(),
            });
            self
        }
    };
}

macro_rules! fraction_digits_members {
    (format) => {
        /// The `n` of a fraction of a second that is a whole number of 10^-n seconds, or none where
        /// every fraction is admitted.
        #[must_use]
        pub const fn fraction_digits(&self) -> Option<u64> {
            self.options.fraction_digits
        }
    };
    (builder) => {
        /// Admits a fraction of a second that is a whole number of 10^-n seconds, where `n` is 0
        /// to 9. Another `n` makes no format.
        pub const fn fraction_digits(mut self, digits: u64) -> Self {
            self.options.fraction_digits = Some(digits);
            self
        }
    };
}

macro_rules! z_reading_members {
    (format) => {
        /// How `Z` is read, and how an offset of zero is written: [`ZReading::Rfc9557`] where it
        /// was not set.
        #[must_use]
        pub const fn z_reading(&self) -> ZReading {
            self.options.z_reading
        }
    };
    (builder) => {
        /// Reads `Z`, and writes an offset of zero, as the [`ZReading`] says. It admits both and
        /// refuses no text, and is `Rfc9557` until given.
        pub const fn z_reading(mut self, z_reading: ZReading) -> Self {
            self.options.z_reading = z_reading;
            self
        }
    };
}

macro_rules! span_members {
    (format, $value:ty) => {
        /// The least length of a text, in code points: 0 where none was given.
        #[must_use]
        pub const fn min_length(&self) -> u64 {
            self.options.min_length_in_force()
        }

        /// The greatest length of a text, in code points: the one given, or 64.
        #[must_use]
        pub const fn max_length(&self) -> u64 {
            self.options.max_length_in_force()
        }

        /// The step whose whole multiples are admitted, or none where every value is.
        #[must_use]
        pub const fn multiple_of(&self) -> Option<$value> {
            match self.options.multiple_of {
                Some(step) => Some(step.value),
                None => None,
            }
        }
    };
    (builder, $value:ty) => {
        /// Admits a text of at least this many code points.
        pub const fn min_length(mut self, code_points: u64) -> Self {
            self.options.min_length = Some(code_points);
            self
        }

        /// Admits a text of at most this many code points, which is 1 to 512.
        pub const fn max_length(mut self, code_points: u64) -> Self {
            self.options.max_length = Some(code_points);
            self
        }

        /// Admits a value whose magnitude is a whole multiple of this one, which is above zero.
        pub const fn multiple_of(mut self, step: $value) -> Self {
            self.options.multiple_of = Some(Held {
                value: step,
                key: step.key(),
            });
            self
        }
    };
}

/// A format and its builder of one type of value, and every read and write but those of its
/// parts. `$spans` is whether the type's text is held to a length.
macro_rules! a_format {
    (
        $(#[$format_doc:meta])*
        $format:ident, $builder:ident, $value:ty, $error:ty, $spans:literal, $noun:literal
    ) => {
        $(#[$format_doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $format {
            options: Options<$value>,
        }

        #[doc = concat!("The options of a [`", stringify!($format), "`], set one at a time, from")]
        #[doc = concat!("[`", stringify!($format), "::builder`]. A setter that is called twice")]
        /// keeps the second.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[must_use]
        pub struct $builder {
            options: Options<$value>,
        }

        impl $format {
            /// The format of no option: the standard's reading, and every value of the type.
            pub const STANDARD: Self = match Self::builder().build() {
                Ok(format) => format,
                Err(_) => panic!("no option makes a format"),
            };

            /// Begins a format whose options are set one at a time.
            pub const fn builder() -> $builder {
                $builder {
                    options: Options::NONE,
                }
            }

            #[doc = concat!("The least ", $noun, " admitted, or none.")]
            #[must_use]
            pub const fn min(&self) -> Option<$value> {
                match self.options.min {
                    Some(bound) => Some(bound.value),
                    None => None,
                }
            }

            #[doc = concat!("The ", $noun, " that every one admitted is after, or none.")]
            #[must_use]
            pub const fn exclusive_min(&self) -> Option<$value> {
                match self.options.exclusive_min {
                    Some(bound) => Some(bound.value),
                    None => None,
                }
            }

            #[doc = concat!("The greatest ", $noun, " admitted, or none.")]
            #[must_use]
            pub const fn max(&self) -> Option<$value> {
                match self.options.max {
                    Some(bound) => Some(bound.value),
                    None => None,
                }
            }

            #[doc = concat!("The ", $noun, " that every one admitted is before, or none.")]
            #[must_use]
            pub const fn exclusive_max(&self) -> Option<$value> {
                match self.options.exclusive_max {
                    Some(bound) => Some(bound.value),
                    None => None,
                }
            }

            #[doc = concat!("Reads the text to a ", $noun, ".")]
            ///
            /// A text is anything that gives its bytes: a `str`, or octets that may be no UTF-8,
            /// which are refused where the first that is no ASCII stands. A range of a larger text
            /// is read from a slice of it, with no copy, and an index counts bytes from the slice's
            /// start.
            ///
            /// # Errors
            ///
            /// The text is of a length that the options refuse, or it is not of the form, or it
            /// passes a limit, or its value is one that the options refuse. The length is judged
            /// first, then the form, then the options on the value in the order of the format's
            /// table, and the first fault is named.
            pub fn read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<$value, $error> {
                self.options.read(text.as_ref())
            }

            /// What [`read`](Self::read) answers, or `None` where it refuses: it makes no error.
            #[must_use]
            pub fn try_read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<$value> {
                self.options.judged(text.as_ref()).ok()
            }

            /// The caller's own text, borrowed, where [`read`](Self::read) reads it: judged by
            /// every option as `read` judges it, and refused where `read` refuses it, with the
            /// same error.
            ///
            /// # Errors
            ///
            /// Those of [`read`](Self::read).
            pub fn read_str<'t, T: AsRef<[u8]> + ?Sized>(
                &self,
                text: &'t T,
            ) -> Result<&'t str, $error> {
                let octets = text.as_ref();
                self.options.read(octets)?;
                Ok(judged_str(octets).unwrap_or_default())
            }

            /// The text that [`read_str`](Self::read_str) answers, or `None` where it refuses: it
            /// makes no error.
            #[must_use]
            pub fn try_read_str<'t, T: AsRef<[u8]> + ?Sized>(
                &self,
                text: &'t T,
            ) -> Option<&'t str> {
                let octets = text.as_ref();
                self.options.judged(octets).ok()?;
                judged_str(octets)
            }

            /// Whether [`read`](Self::read) reads the text. It makes no value and no error, and
            /// allocates nothing.
            #[must_use]
            pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
                self.options.judged(text.as_ref()).is_ok()
            }

            #[doc = concat!("Appends the text of the ", $noun, ", in the one spelling that the")]
            /// README states, which the format's [`read`](Self::read) gives back as an equal
            /// value. A `String` takes the text, and a `Vec<u8>` its octets, after what it held.
            ///
            /// # Errors
            ///
            /// The value is one that the format's options refuse, as its read would refuse it,
            /// with the same error, or the text it would append is of a length that they refuse,
            /// which is judged first and whose count is of that text. Nothing is appended.
            pub fn write<S: Sink>(&self, sink: &mut S, value: $value) -> Result<(), $error> {
                self.options.write(sink, value)
            }

            /// Appends the text as it is given, where [`read_str`](Self::read_str) reads it, so
            /// that a text read and written goes both ways unchanged under every option.
            ///
            /// # Errors
            ///
            /// Those of [`read`](Self::read) of the text, an index into it. Nothing is appended.
            pub fn write_str<S: Sink>(&self, sink: &mut S, text: &str) -> Result<(), $error> {
                self.options.write_str(sink, text)
            }

            /// Whether [`write`](Self::write) writes the value. It allocates nothing.
            #[must_use]
            pub fn is_writable(&self, value: $value) -> bool {
                self.options.spelled(value).is_ok()
            }

            /// Whether [`write_str`](Self::write_str) writes the text: where
            /// [`is_valid`](Self::is_valid) is true.
            #[must_use]
            pub fn is_writable_str(&self, text: &str) -> bool {
                self.is_valid(text)
            }
        }

        impl Default for $format {
            #[doc = concat!("[`", stringify!($format), "::STANDARD`].")]
            fn default() -> Self {
                Self::STANDARD
            }
        }

        impl $builder {
            /// Makes the format.
            ///
            /// # Errors
            ///
            /// The options make no format, in the cases that the format's documentation lists. The
            /// error says which, and names the first it finds.
            pub const fn build(self) -> Result<$format, BuildError> {
                if let Err(error) = self.options.check($spans) {
                    return Err(error);
                }
                let mut options = self.options;
                if $spans {
                    options.min_length = Some(options.min_length_in_force());
                    options.max_length = Some(options.max_length_in_force());
                }
                Ok($format { options })
            }
        }
    };
}

a_format! {
    /// Reads a date, `YYYY-MM-DD`, of RFC 3339 section 5.6's `full-date`, and writes it, under one
    /// set of options. It is `Copy`, and its builder is `const`, so a `static` can hold one.
    ///
    /// | Option | Admits |
    /// |---|---|
    /// | `min`, `exclusive_min` | a date that is the bound or after it, or after it |
    /// | `max`, `exclusive_max` | a date that is the bound or before it, or before it |
    ///
    /// The options on the value are judged once the text is a date, in the order of the table, and
    /// the first that is broken is named. Options make no format where `min` and `exclusive_min`
    /// are both set, or `max` and `exclusive_max`, or where the lower bound is after the upper, or
    /// at it where either is exclusive.
    ///
    /// ```
    /// use ltr8_datetime::{Constraint, Date, DateFormat, DateTimeParserError};
    ///
    /// const START: Date = match Date::new(2026, 1, 1) {
    ///     Ok(date) => date,
    ///     Err(_) => panic!("a date that exists"),
    /// };
    /// const END: Date = match Date::new(2027, 1, 1) {
    ///     Ok(date) => date,
    ///     Err(_) => panic!("a date that exists"),
    /// };
    /// static THIS_YEAR: DateFormat = match DateFormat::builder()
    ///     .min(START)
    ///     .exclusive_max(END)
    ///     .build()
    /// {
    ///     Ok(format) => format,
    ///     Err(_) => panic!("options that admit something"),
    /// };
    ///
    /// assert!(THIS_YEAR.is_valid("2026-12-31"));
    /// assert!(matches!(
    ///     THIS_YEAR.read("2027-01-01"),
    ///     Err(DateTimeParserError::Bound { constraint: Constraint::ExclusiveMax, .. }),
    /// ));
    /// let mut text = String::new();
    /// THIS_YEAR.write_parts(&mut text, 2026, 2, 28)?;
    /// assert_eq!(text, "2026-02-28");
    /// assert!(!THIS_YEAR.is_writable_parts(2026, 2, 29));
    /// # Ok::<(), DateTimeParserError>(())
    /// ```
    DateFormat, DateFormatBuilder, Date, DateTimeParserError, false, "date"
}

a_format! {
    /// Reads a time with its offset, `HH:MM:SS`, a fraction of a second and an offset, of RFC 3339
    /// section 5.6's `full-time`, and writes it, under one set of options.
    ///
    /// | Option | Admits |
    /// |---|---|
    /// | `fraction_digits` | a fraction that is a whole number of 10^-n seconds, n from 0 to 9 |
    /// | `min`, `exclusive_min` | a time of day at UTC at or after the bound, or after it |
    /// | `max`, `exclusive_max` | a time of day at UTC at or before the bound, or before it |
    /// | `z_reading` | no value: how `Z` is read and an offset of zero is written, [`ZReading::Rfc9557`] where it is not set |
    ///
    /// A time is compared by its time of day at UTC, the offset as written taken from it, modulo a
    /// day, which is [`OffsetTime::cmp_utc`]. The options on the value are judged once the text is
    /// a time, in the order of the table. Options make no format where `fraction_digits` is above
    /// 9, where `min` and `exclusive_min` are both set, or `max` and `exclusive_max`, or where the
    /// lower bound is after the upper, or at it where either is exclusive.
    ///
    /// ```
    /// use ltr8_datetime::{OffsetTimeFormat, ZReading};
    ///
    /// let rfc3339 = OffsetTimeFormat::builder().z_reading(ZReading::Rfc3339).build()?;
    /// let time = OffsetTimeFormat::STANDARD.read("10:00:00Z")?;
    /// let mut text = String::new();
    /// rfc3339.write(&mut text, time)?;
    /// assert_eq!(text, "10:00:00-00:00");
    /// # Ok::<(), Box<dyn core::error::Error>>(())
    /// ```
    OffsetTimeFormat, OffsetTimeFormatBuilder, OffsetTime, DateTimeParserError, false, "time"
}

a_format! {
    /// Reads a date-time with its offset, of RFC 3339 section 5.6's `date-time`, and writes it,
    /// under one set of options. The `T` may be `t`, and the `Z` `z`.
    ///
    /// | Option | Admits |
    /// |---|---|
    /// | `fraction_digits` | a fraction that is a whole number of 10^-n seconds, n from 0 to 9 |
    /// | `min`, `exclusive_min` | an instant that is the bound's or after it, or after it |
    /// | `max`, `exclusive_max` | an instant that is the bound's or before it, or before it |
    /// | `z_reading` | no value: how `Z` is read and an offset of zero is written, [`ZReading::Rfc9557`] where it is not set |
    ///
    /// A date-time is compared by its instant, which is [`OffsetDateTime::cmp_instant`]. The
    /// options on the value are judged once the text is a date-time, in the order of the table.
    /// Options make no format in the cases that [`OffsetTimeFormat`] lists.
    ///
    /// ```
    /// use ltr8_datetime::OffsetDateTimeFormat;
    ///
    /// let moment = OffsetDateTimeFormat::STANDARD.read("2026-12-15t09:30:00.50z")?;
    /// let mut text = String::new();
    /// OffsetDateTimeFormat::STANDARD.write(&mut text, moment)?;
    /// assert_eq!(text, "2026-12-15T09:30:00.5Z");
    /// # Ok::<(), ltr8_datetime::DateTimeParserError>(())
    /// ```
    OffsetDateTimeFormat, OffsetDateTimeFormatBuilder, OffsetDateTime, DateTimeParserError, false,
    "date-time"
}

a_format! {
    /// Reads a duration and writes it, under one set of options: an optional `-`, `P`, then a week
    /// alone, or a day and a time part, or a time part.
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
    /// table. A duration is compared by its signed length. A write is held to the length of the
    /// text it would append, which is the one spelling of the duration: `P1D` reads under a
    /// `max_length` of 3, and its write, `PT24H`, is refused.
    ///
    /// Options make no format where `max_length` is 0 or above 512, where `min_length` is above
    /// `max_length`, set or by default, where `fraction_digits` is above 9, where `multiple_of` is
    /// zero or negative, where `min` and `exclusive_min` are both set, or `max` and
    /// `exclusive_max`, or where the lower bound is after the upper, or at it where either is
    /// exclusive.
    ///
    /// ```
    /// use ltr8_datetime::{Constraint, DurationFormat, SpanParserError};
    ///
    /// let short = DurationFormat::builder().max_length(3).build()?;
    /// let day = short.read("P1D")?;
    /// assert_eq!(short.read_i64("P1D")?, 86_400_000_000_000);
    /// let mut text = String::new();
    /// assert!(matches!(
    ///     short.write(&mut text, day),
    ///     Err(SpanParserError::Length { constraint: Constraint::MaxLength, count: 5, bound: 3, .. }),
    /// ));
    /// assert_eq!(text, "");
    /// # Ok::<(), Box<dyn core::error::Error>>(())
    /// ```
    DurationFormat, DurationFormatBuilder, Duration, SpanParserError, true, "duration"
}

a_format! {
    /// Reads a period and writes it, under one set of options: an optional `-`, `P`, then years
    /// and months.
    ///
    /// | Option | Admits | Where it is not set |
    /// |---|---|---|
    /// | `min_length` | a text of at least this many code points, 0 or more | any length |
    /// | `max_length` | a text of at most this many code points, 1 to 512 | 64 |
    /// | `min`, `exclusive_min` | a period that is the bound or more, or more than it | any |
    /// | `max`, `exclusive_max` | a period that is the bound or fewer, or fewer than it | any |
    /// | `multiple_of` | a period whose months are a whole multiple of the step's | any |
    ///
    /// A period is compared by its signed months. A write is held to the length of its one
    /// spelling, as a duration's is. Options make no format in the cases that [`DurationFormat`]
    /// lists, but for `fraction_digits`, which a period has not.
    ///
    /// ```
    /// use ltr8_datetime::PeriodFormat;
    ///
    /// let period = PeriodFormat::STANDARD.read("P18M")?;
    /// let mut octets = Vec::new();
    /// PeriodFormat::STANDARD.write(&mut octets, period)?;
    /// assert_eq!(octets, b"P1Y6M");
    /// # Ok::<(), ltr8_datetime::SpanParserError>(())
    /// ```
    PeriodFormat, PeriodFormatBuilder, Period, SpanParserError, true, "period"
}

impl DateFormat {
    /// Reads the text, and hands the date's parts to `value`: the year, 0 to 9999, the month and
    /// the day. `value` is called once, after the whole text is judged, and never for a text
    /// refused.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_value<T, V, F>(&self, text: &T, value: F) -> Result<V, DateTimeParserError>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(u16, u8, u8) -> V,
    {
        let date = self.read(text)?;
        Ok(value(date.year(), date.month(), date.day()))
    }

    /// What [`read_value`](Self::read_value) answers, or `None` where it refuses: it makes no
    /// error, and calls `value` only for a text it reads.
    pub fn try_read_value<T, V, F>(&self, text: &T, value: F) -> Option<V>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(u16, u8, u8) -> V,
    {
        let date = self.try_read(text)?;
        Some(value(date.year(), date.month(), date.day()))
    }

    /// Appends the text of the date of these parts, as [`write`](Self::write) appends a date.
    ///
    /// # Errors
    ///
    /// The parts make no date, which is `Unwritable` with the first part that is wrong, as
    /// [`Date::new`] names it, or the date is one that the options refuse. Nothing is appended.
    pub fn write_parts<S: Sink>(
        &self,
        sink: &mut S,
        year: u16,
        month: u8,
        day: u8,
    ) -> Result<(), DateTimeParserError> {
        let date = Date::new(year, month, day).map_err(unwritable_date_time)?;
        self.write(sink, date)
    }

    /// Whether [`write_parts`](Self::write_parts) writes the parts. It allocates nothing.
    #[must_use]
    pub fn is_writable_parts(&self, year: u16, month: u8, day: u8) -> bool {
        Date::new(year, month, day).is_ok_and(|date| self.is_writable(date))
    }
}

impl DateFormatBuilder {
    bound_setters!(Date, "a date");
}

impl OffsetTimeFormat {
    fraction_digits_members!(format);
    z_reading_members!(format);

    /// Reads the text, and hands the time's parts to `value`: the hour, the minute, the second,
    /// the nanosecond of the second, the offset in minutes east, and whether the offset is the
    /// unknown offset, as [`OffsetTime`]'s accessors answer them. `value` is called once, after
    /// the whole text is judged, and never for a text refused.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_value<T, V, F>(&self, text: &T, value: F) -> Result<V, DateTimeParserError>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(u8, u8, u8, u32, i16, bool) -> V,
    {
        let time = self.read(text)?;
        Ok(time_parts(time, value))
    }

    /// What [`read_value`](Self::read_value) answers, or `None` where it refuses: it makes no
    /// error, and calls `value` only for a text it reads.
    pub fn try_read_value<T, V, F>(&self, text: &T, value: F) -> Option<V>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(u8, u8, u8, u32, i16, bool) -> V,
    {
        let time = self.try_read(text)?;
        Some(time_parts(time, value))
    }

    /// Appends the text of the time of these parts, as [`write`](Self::write) appends a time.
    ///
    /// # Errors
    ///
    /// The parts make no time, which is `Unwritable` with the first part that is wrong, as
    /// [`OffsetTime::new`] names it, or the time is one that the options refuse. Nothing is
    /// appended.
    #[allow(
        clippy::too_many_arguments,
        reason = "a write of parts takes the parts that the value function is handed"
    )]
    pub fn write_parts<S: Sink>(
        &self,
        sink: &mut S,
        hour: u8,
        minute: u8,
        second: u8,
        nanosecond: u32,
        offset_minutes: i16,
        unknown_offset: bool,
    ) -> Result<(), DateTimeParserError> {
        let time = OffsetTime::new(
            hour,
            minute,
            second,
            nanosecond,
            offset_minutes,
            unknown_offset,
        )
        .map_err(unwritable_date_time)?;
        self.write(sink, time)
    }

    /// Whether [`write_parts`](Self::write_parts) writes the parts. It allocates nothing.
    #[must_use]
    pub fn is_writable_parts(
        &self,
        hour: u8,
        minute: u8,
        second: u8,
        nanosecond: u32,
        offset_minutes: i16,
        unknown_offset: bool,
    ) -> bool {
        OffsetTime::new(
            hour,
            minute,
            second,
            nanosecond,
            offset_minutes,
            unknown_offset,
        )
        .is_ok_and(|time| self.is_writable(time))
    }
}

impl OffsetTimeFormatBuilder {
    bound_setters!(OffsetTime, "a time");
    fraction_digits_members!(builder);
    z_reading_members!(builder);
}

impl OffsetDateTimeFormat {
    fraction_digits_members!(format);
    z_reading_members!(format);

    /// Reads the text, and hands the date-time's parts to `value`: the date's year, month and day,
    /// then the time's parts, as [`OffsetTimeFormat::read_value`] hands them. `value` is called
    /// once, after the whole text is judged, and never for a text refused.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_value<T, V, F>(&self, text: &T, value: F) -> Result<V, DateTimeParserError>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(u16, u8, u8, u8, u8, u8, u32, i16, bool) -> V,
    {
        let date_time = self.read(text)?;
        Ok(date_time_parts(date_time, value))
    }

    /// What [`read_value`](Self::read_value) answers, or `None` where it refuses: it makes no
    /// error, and calls `value` only for a text it reads.
    pub fn try_read_value<T, V, F>(&self, text: &T, value: F) -> Option<V>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(u16, u8, u8, u8, u8, u8, u32, i16, bool) -> V,
    {
        let date_time = self.try_read(text)?;
        Some(date_time_parts(date_time, value))
    }

    /// Appends the text of the date-time of these parts, as [`write`](Self::write) appends a
    /// date-time.
    ///
    /// # Errors
    ///
    /// The parts make no date-time, which is `Unwritable` with the first part that is wrong, the
    /// date's before the time's, or the date-time is one that the options refuse. Nothing is
    /// appended.
    #[allow(
        clippy::too_many_arguments,
        reason = "a write of parts takes the parts that the value function is handed"
    )]
    pub fn write_parts<S: Sink>(
        &self,
        sink: &mut S,
        year: u16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
        nanosecond: u32,
        offset_minutes: i16,
        unknown_offset: bool,
    ) -> Result<(), DateTimeParserError> {
        let date_time = date_time_of(
            year,
            month,
            day,
            hour,
            minute,
            second,
            nanosecond,
            offset_minutes,
            unknown_offset,
        )
        .map_err(unwritable_date_time)?;
        self.write(sink, date_time)
    }

    /// Whether [`write_parts`](Self::write_parts) writes the parts. It allocates nothing.
    #[allow(
        clippy::too_many_arguments,
        reason = "a check of parts takes the parts that the value function is handed"
    )]
    #[must_use]
    pub fn is_writable_parts(
        &self,
        year: u16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
        nanosecond: u32,
        offset_minutes: i16,
        unknown_offset: bool,
    ) -> bool {
        date_time_of(
            year,
            month,
            day,
            hour,
            minute,
            second,
            nanosecond,
            offset_minutes,
            unknown_offset,
        )
        .is_ok_and(|date_time| self.is_writable(date_time))
    }
}

impl OffsetDateTimeFormatBuilder {
    bound_setters!(OffsetDateTime, "a date-time");
    fraction_digits_members!(builder);
    z_reading_members!(builder);
}

impl DurationFormat {
    fraction_digits_members!(format);
    span_members!(format, Duration);

    /// Reads the text to the duration's count of nanoseconds, from -(2^63 - 1) to 2^63 - 1, as
    /// [`read`](Self::read) reads it.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_i64<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<i64, SpanParserError> {
        self.read(text).map(|duration| duration.nanoseconds())
    }

    /// What [`read_i64`](Self::read_i64) answers, or `None` where it refuses: it makes no error.
    #[must_use]
    pub fn try_read_i64<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<i64> {
        self.try_read(text).map(|duration| duration.nanoseconds())
    }

    /// Reads the text, and hands the duration's count of nanoseconds to `value`. `value` is
    /// called once, after the whole text is judged, and never for a text refused.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_value<T, V, F>(&self, text: &T, value: F) -> Result<V, SpanParserError>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(i64) -> V,
    {
        self.read_i64(text).map(value)
    }

    /// What [`read_value`](Self::read_value) answers, or `None` where it refuses: it makes no
    /// error, and calls `value` only for a text it reads.
    pub fn try_read_value<T, V, F>(&self, text: &T, value: F) -> Option<V>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(i64) -> V,
    {
        self.try_read_i64(text).map(value)
    }

    /// Appends the text of the duration of this count of nanoseconds, as [`write`](Self::write)
    /// appends a duration.
    ///
    /// # Errors
    ///
    /// The count is `i64::MIN`, which is no duration, and is `Unwritable` with
    /// [`RangeError::Magnitude`], or the duration is one that the options refuse. Nothing is
    /// appended.
    pub fn write_parts<S: Sink>(
        &self,
        sink: &mut S,
        nanoseconds: i64,
    ) -> Result<(), SpanParserError> {
        let duration = Duration::from_nanoseconds(nanoseconds)
            .map_err(|reason| SpanParserError::Unwritable { reason })?;
        self.write(sink, duration)
    }

    /// Whether [`write_parts`](Self::write_parts) writes the count. It allocates nothing.
    #[must_use]
    pub fn is_writable_parts(&self, nanoseconds: i64) -> bool {
        Duration::from_nanoseconds(nanoseconds).is_ok_and(|duration| self.is_writable(duration))
    }
}

impl DurationFormatBuilder {
    bound_setters!(Duration, "a duration");
    fraction_digits_members!(builder);
    span_members!(builder, Duration);
}

impl PeriodFormat {
    span_members!(format, Period);

    /// Reads the text to the period's count of months, as [`read`](Self::read) reads it.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_i32<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<i32, SpanParserError> {
        self.read(text).map(|period| period.months())
    }

    /// What [`read_i32`](Self::read_i32) answers, or `None` where it refuses: it makes no error.
    #[must_use]
    pub fn try_read_i32<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<i32> {
        self.try_read(text).map(|period| period.months())
    }

    /// Reads the text, and hands the period's count of months to `value`. `value` is called
    /// once, after the whole text is judged, and never for a text refused.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_value<T, V, F>(&self, text: &T, value: F) -> Result<V, SpanParserError>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(i32) -> V,
    {
        self.read_i32(text).map(value)
    }

    /// What [`read_value`](Self::read_value) answers, or `None` where it refuses: it makes no
    /// error, and calls `value` only for a text it reads.
    pub fn try_read_value<T, V, F>(&self, text: &T, value: F) -> Option<V>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(i32) -> V,
    {
        self.try_read_i32(text).map(value)
    }

    /// Appends the text of the period of this count of months, as [`write`](Self::write) appends
    /// a period. Every `i32` is a period.
    ///
    /// # Errors
    ///
    /// The period is one that the options refuse. Nothing is appended.
    pub fn write_parts<S: Sink>(&self, sink: &mut S, months: i32) -> Result<(), SpanParserError> {
        self.write(sink, Period::from_months(months))
    }

    /// Whether [`write_parts`](Self::write_parts) writes the count. It allocates nothing.
    #[must_use]
    pub fn is_writable_parts(&self, months: i32) -> bool {
        self.is_writable(Period::from_months(months))
    }
}

impl PeriodFormatBuilder {
    bound_setters!(Period, "a period");
    span_members!(builder, Period);
}

fn unwritable_date_time(reason: RangeError) -> DateTimeParserError {
    DateTimeParserError::Unwritable { reason }
}

fn time_parts<V>(time: OffsetTime, value: impl FnOnce(u8, u8, u8, u32, i16, bool) -> V) -> V {
    value(
        time.hour(),
        time.minute(),
        time.second(),
        time.nanosecond(),
        time.offset_minutes(),
        time.unknown_offset(),
    )
}

fn date_time_parts<V>(
    date_time: OffsetDateTime,
    value: impl FnOnce(u16, u8, u8, u8, u8, u8, u32, i16, bool) -> V,
) -> V {
    let (date, time) = (date_time.date(), date_time.time());
    value(
        date.year(),
        date.month(),
        date.day(),
        time.hour(),
        time.minute(),
        time.second(),
        time.nanosecond(),
        time.offset_minutes(),
        time.unknown_offset(),
    )
}

#[allow(
    clippy::too_many_arguments,
    reason = "the parts of a date-time, as a write of them takes them"
)]
fn date_time_of(
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    nanosecond: u32,
    offset_minutes: i16,
    unknown_offset: bool,
) -> Result<OffsetDateTime, RangeError> {
    let date = Date::new(year, month, day)?;
    let time = OffsetTime::new(
        hour,
        minute,
        second,
        nanosecond,
        offset_minutes,
        unknown_offset,
    )?;
    Ok(OffsetDateTime::new(date, time))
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
        let min = Some((Constraint::MinLength, 3));
        let max = Some((Constraint::MaxLength, 10));
        type Row<'t> = (&'t Options<Duration>, &'t [u8], Option<(Constraint, u64)>);
        let table: [Row<'_>; 11] = [
            (&options, b"ab", min),
            (&options, b"abc", None),
            (&options, b"abcdefghij", None),
            (&options, b"abcdefghijk", max),
            // One to four octets a code point.
            (&options, "\u{e9}\u{e9}".as_bytes(), min),
            (&options, ten.as_bytes(), None),
            (&options, eleven.as_bytes(), max),
            // Each maximal subpart of ill-formed octets is one: E2 82 is one, and ED A0 80 is
            // three.
            (&options, b"\xe2\x82\xe2\x82\xe2\x82", None),
            (
                &options,
                b"\xed\xa0\x80\xed\xa0\x80\xed\xa0\x80\xed\xa0\x80",
                max,
            ),
            (&Options::NONE, &[b'0'; 64], None),
            (
                &Options::NONE,
                &[b'0'; 65],
                Some((Constraint::MaxLength, 64)),
            ),
        ];
        for (options, text, expected) in table {
            assert_eq!(options.length_broken(text), expected, "{text:?}");
        }
    }

    /// A write's length is the spelling's, `min_length` judged first.
    #[test]
    fn a_spelling_is_held_to_both_lengths() {
        let options = Options::<Period> {
            min_length: Some(3),
            max_length: Some(4),
            ..Options::NONE
        };
        assert_eq!(options.spelling_broken(2), Some((Constraint::MinLength, 3)));
        assert_eq!(options.spelling_broken(3), None);
        assert_eq!(options.spelling_broken(4), None);
        assert_eq!(options.spelling_broken(5), Some((Constraint::MaxLength, 4)));
    }
}
