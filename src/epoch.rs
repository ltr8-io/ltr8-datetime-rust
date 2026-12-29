//! The format of a count of seconds from the epoch.

use core::str;

use ltr8_unicode_units::{
    code_point_length, is_longer_than_code_points_bytes, is_shorter_than_code_points_bytes,
};

use crate::error::{BuildError, Constraint, DateTimeBound, DateTimeParserError, DateTimeReason};
use crate::sink::Sink;

/// 64 code points, the longest text of a count that a format admits where no option says
/// otherwise.
const MAX_LENGTH: u64 = 64;
/// 512 code points, the most that `max_length` and `max_digits` may be.
const UPPER_BOUND: u64 = 8 * MAX_LENGTH;
/// The widest a bound may be set, either side of zero: what RFC 9651's `sf-integer` of 15 digits
/// holds.
const WIDEST: i64 = 999_999_999_999_999;
/// The least count admitted where no lower bound is set: 0000-01-01T00:00:00Z.
const LEAST_DEFAULT: i64 = -62_167_219_200;
/// The greatest count admitted where no upper bound is set: 9999-12-31T23:59:59Z.
const GREATEST_DEFAULT: i64 = 253_402_300_799;
/// Past every bound, and far from overflow when one more digit is added to it: a count of more
/// digits is held here, so that it is refused for its bound whatever its digits.
const PAST: i64 = 10 * (WIDEST + 1);

/// Why a text is refused, before the error is made: a quiet read makes none.
#[derive(Clone, Copy)]
enum Fault {
    /// The bound broken, its figure, and the count of a text written, which a read counts only
    /// for its error.
    Length(Constraint, u64, Option<u64>),
    Digit(usize),
    Bound(Constraint, i64),
}

/// Reads a count of seconds from 1970-01-01T00:00:00Z, leap seconds not counted, as POSIX's
/// Seconds Since the Epoch and RFC 9651's Date count them, and writes one, under one set of
/// options. It is `Copy`, and its builder is `const`, so a `static` can hold one.
///
/// The text is `["-"] 1*DIGIT`: an optional `-`, then ASCII digits, with no leading zero unless
/// `allow_leading_zeros` is set. `-0` is 0. It has no `+`, no fraction and no exponent. A count is
/// an `i64`, which holds every count a format admits.
///
/// | Option | Admits |
/// |---|---|
/// | `allow_leading_zeros` | a count led by zeros, as `007` and `-00` |
/// | `max_digits` | a count of at most that many digits as written, leading zeros among them and the sign not, 1 to 512 |
/// | `min_length`, `max_length` | a text of at least, or at most, that many code points; at most 64 by default, and 512 at most |
/// | `min`, `exclusive_min` | a count that is the bound or above it, or above it |
/// | `max`, `exclusive_max` | a count that is the bound or below it, or below it |
///
/// A side with no bound set is held to the years 0000 to 9999: `min` -62167219200 and `max`
/// 253402300799. A bound set takes the place of its side's default, and is at most
/// 999999999999999 either side of zero.
///
/// A text is judged for its length first, then for its form and its digits, which are refused for
/// [`DateTimeReason::Digit`] at the first character no text holds there, a digit past
/// `max_digits` among them, and then for its bounds. Options make no format where `max_length` is
/// 0 or above 512, `min_length` is above the `max_length` in force, `max_digits` is 0 or above
/// 512, a bound is past 999999999999999 either side, both bounds of a side are set, or the lower
/// bound in force is above the upper, or at it where either is exclusive.
///
/// A write writes `-` before a negative count, then digits with no leading zero, and `0` for zero,
/// and is held to the same options: to its length and its digits by the text it would append.
///
/// ```
/// use ltr8_datetime::{Constraint, DateTimeParserError, EpochSecondsFormat, OffsetDateTime};
///
/// let format = EpochSecondsFormat::builder().allow_leading_zeros(true).max_digits(15).build()?;
/// assert_eq!(format.read("-0001")?, -1);
/// assert_eq!(format.read_str("0001")?, "0001");
/// assert!(matches!(
///     format.read("1000000000000000"),
///     Err(DateTimeParserError::Syntax { index: 15, .. }),
/// ));
/// assert!(matches!(
///     EpochSecondsFormat::STANDARD.read("253402300800"),
///     Err(DateTimeParserError::Bound { constraint: Constraint::Max, .. }),
/// ));
///
/// let mut text = String::new();
/// format.write(&mut text, 1_798_761_600)?;
/// assert_eq!(text, "1798761600");
/// let date_time = OffsetDateTime::from_epoch_seconds(1_798_761_600)?;
/// assert_eq!(date_time.to_string(), "2027-01-01T00:00:00Z");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EpochSecondsFormat {
    allow_leading_zeros: bool,
    min_length: u64,
    max_length: u64,
    max_digits: Option<u64>,
    min: Option<i64>,
    exclusive_min: Option<i64>,
    max: Option<i64>,
    exclusive_max: Option<i64>,
}

/// The options of an [`EpochSecondsFormat`], each unset until given. A setter given twice keeps
/// the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct EpochSecondsFormatBuilder {
    allow_leading_zeros: bool,
    min_length: Option<u64>,
    max_length: Option<u64>,
    max_digits: Option<u64>,
    min: Option<i64>,
    exclusive_min: Option<i64>,
    max: Option<i64>,
    exclusive_max: Option<i64>,
}

impl EpochSecondsFormat {
    /// The format of no option: leading zeros refused, at most 64 code points, no bound on the
    /// digits, and the counts of the years 0000 to 9999.
    pub const STANDARD: Self = match Self::builder().build() {
        Ok(format) => format,
        Err(_) => panic!("the standard options make a format"),
    };

    /// A builder of no option.
    pub const fn builder() -> EpochSecondsFormatBuilder {
        EpochSecondsFormatBuilder {
            allow_leading_zeros: false,
            min_length: None,
            max_length: None,
            max_digits: None,
            min: None,
            exclusive_min: None,
            max: None,
            exclusive_max: None,
        }
    }

    /// Whether a count led by zeros is admitted.
    #[must_use]
    pub const fn allow_leading_zeros(&self) -> bool {
        self.allow_leading_zeros
    }

    /// The least length of a text, in code points, 0 where it is unset.
    #[must_use]
    pub const fn min_length(&self) -> u64 {
        self.min_length
    }

    /// The greatest length of a text, in code points, the default of 64 where it is unset.
    #[must_use]
    pub const fn max_length(&self) -> u64 {
        self.max_length
    }

    /// The most digits a count is written with, or none.
    #[must_use]
    pub const fn max_digits(&self) -> Option<u64> {
        self.max_digits
    }

    /// The least count admitted, where the lower bound is inclusive: the default's where no lower
    /// bound is set.
    #[must_use]
    pub const fn min(&self) -> Option<i64> {
        self.min
    }

    /// The count every count admitted is above, where the lower bound is exclusive.
    #[must_use]
    pub const fn exclusive_min(&self) -> Option<i64> {
        self.exclusive_min
    }

    /// The greatest count admitted, where the upper bound is inclusive: the default's where no
    /// upper bound is set.
    #[must_use]
    pub const fn max(&self) -> Option<i64> {
        self.max
    }

    /// The count every count admitted is below, where the upper bound is exclusive.
    #[must_use]
    pub const fn exclusive_max(&self) -> Option<i64> {
        self.exclusive_max
    }

    /// Reads a count of seconds from a text, its octets or a slice of a larger text, whose index
    /// counts from the slice's start.
    ///
    /// # Errors
    ///
    /// The text is of a length that the options refuse, it is no count of the form or of more
    /// digits than `max_digits`, or its count is one that the bounds refuse.
    pub fn read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<i64, DateTimeParserError> {
        let text = text.as_ref();
        self.judged(text).map_err(|fault| Self::error(fault, text))
    }

    /// The count that [`read`](Self::read) reads, or `None` where it refuses the text. It makes no
    /// error.
    #[must_use]
    pub fn try_read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<i64> {
        self.judged(text.as_ref()).ok()
    }

    /// The text as given, borrowed, where [`read`](Self::read) reads it.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_str<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<&'t str, DateTimeParserError> {
        let octets = text.as_ref();
        self.read(octets)?;
        Ok(str::from_utf8(octets).unwrap_or_default())
    }

    /// The text as given, borrowed, where [`read`](Self::read) reads it, or `None`. It makes no
    /// error.
    #[must_use]
    pub fn try_read_str<'t, T: AsRef<[u8]> + ?Sized>(&self, text: &'t T) -> Option<&'t str> {
        let octets = text.as_ref();
        self.judged(octets).ok()?;
        str::from_utf8(octets).ok()
    }

    /// Hands the count that [`read`](Self::read) reads to `value`, once the whole text is judged,
    /// and answers what it makes. It is not called for a text refused.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_value<T, V, F>(&self, text: &T, value: F) -> Result<V, DateTimeParserError>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(i64) -> V,
    {
        self.read(text).map(value)
    }

    /// Hands the count that [`read`](Self::read) reads to `value`, or answers `None` where it
    /// refuses the text. It makes no error.
    pub fn try_read_value<T, V, F>(&self, text: &T, value: F) -> Option<V>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(i64) -> V,
    {
        self.try_read(text).map(value)
    }

    /// Whether [`read`](Self::read) reads the text.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.judged(text.as_ref()).is_ok()
    }

    /// Appends the text of the count: `-` before a negative count, then its digits with no leading
    /// zero, and `0` for zero.
    ///
    /// # Errors
    ///
    /// The text is of a length that the options refuse, with its count; it has more digits than
    /// `max_digits`, refused at the first digit past it; or the count is one the bounds refuse.
    /// Nothing is appended.
    pub fn write<S: Sink>(&self, sink: &mut S, seconds: i64) -> Result<(), DateTimeParserError> {
        let mut digits = [0u8; 20];
        let text = spelled(seconds, &mut digits);
        if let Some(fault) = self.spelling_broken(seconds, text) {
            return Err(Self::error(fault, &[]));
        }
        let text = str::from_utf8(text).unwrap_or_default();
        sink.reserve_bytes(text.len());
        sink.append(text);
        Ok(())
    }

    /// Appends the text as given, where [`read`](Self::read) reads it.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read) of the text, an index into it. Nothing is appended.
    pub fn write_str<S: Sink>(&self, sink: &mut S, text: &str) -> Result<(), DateTimeParserError> {
        self.read(text)?;
        sink.reserve_bytes(text.len());
        sink.append(text);
        Ok(())
    }

    /// Whether [`write`](Self::write) writes the count.
    #[must_use]
    pub fn is_writable(&self, seconds: i64) -> bool {
        let mut digits = [0u8; 20];
        let text = spelled(seconds, &mut digits);
        self.spelling_broken(seconds, text).is_none()
    }

    /// Whether [`write_str`](Self::write_str) writes the text.
    #[must_use]
    pub fn is_writable_str(&self, text: &str) -> bool {
        self.is_valid(text)
    }

    /// The one judgement behind every read: the length, the form and the digits, then the bounds.
    fn judged(&self, text: &[u8]) -> Result<i64, Fault> {
        let min = figure(self.min_length);
        if self.min_length > 0 && is_shorter_than_code_points_bytes(text, min) {
            return Err(Fault::Length(Constraint::MinLength, self.min_length, None));
        }
        if is_longer_than_code_points_bytes(text, figure(self.max_length)) {
            return Err(Fault::Length(Constraint::MaxLength, self.max_length, None));
        }
        let seconds = self.scan(text).map_err(Fault::Digit)?;
        match self.bound_broken(seconds) {
            Some((constraint, bound)) => Err(Fault::Bound(constraint, bound)),
            None => Ok(seconds),
        }
    }

    /// The count of a text of the form, held at `PAST` either side, or the index of the first
    /// character that no text of the form holds there.
    fn scan(&self, text: &[u8]) -> Result<i64, usize> {
        let negative = text.first() == Some(&b'-');
        let start = usize::from(negative);
        match text.get(start) {
            Some(b'0'..=b'9') => {}
            _ => return Err(start),
        }
        if !self.allow_leading_zeros && text[start] == b'0' {
            // 0 alone is a count; whatever follows it, a digit among them, is refused there.
            return if text.len() > start + 1 {
                Err(start + 1)
            } else {
                Ok(0)
            };
        }
        // The digits that `max_digits` admits end here; a character after them is refused there.
        let most = self.max_digits.map_or(usize::MAX, figure);
        let end = text.len().min(start.saturating_add(most));
        let mut count: i64 = 0;
        for (index, &octet) in text.iter().enumerate().take(end).skip(start) {
            if !octet.is_ascii_digit() {
                return Err(index);
            }
            count = (count * 10 + i64::from(octet - b'0')).min(PAST);
        }
        if end < text.len() {
            return Err(end);
        }
        Ok(if negative { -count } else { count })
    }

    /// The bound in force that a count breaks, and its figure.
    const fn bound_broken(&self, seconds: i64) -> Option<(Constraint, i64)> {
        if let Some(min) = self.min {
            if seconds < min {
                return Some((Constraint::Min, min));
            }
        }
        if let Some(bound) = self.exclusive_min {
            if seconds <= bound {
                return Some((Constraint::ExclusiveMin, bound));
            }
        }
        if let Some(max) = self.max {
            if seconds > max {
                return Some((Constraint::Max, max));
            }
        }
        if let Some(bound) = self.exclusive_max {
            if seconds >= bound {
                return Some((Constraint::ExclusiveMax, bound));
            }
        }
        None
    }

    /// Why a write of the count is refused: the length of its text, then its digits, then the
    /// bounds.
    fn spelling_broken(&self, seconds: i64, text: &[u8]) -> Option<Fault> {
        // The text of a count is ASCII, so its length in code points is its length in bytes.
        let length = u64::try_from(text.len()).unwrap_or(u64::MAX);
        if length < self.min_length {
            return Some(Fault::Length(
                Constraint::MinLength,
                self.min_length,
                Some(length),
            ));
        }
        if length > self.max_length {
            return Some(Fault::Length(
                Constraint::MaxLength,
                self.max_length,
                Some(length),
            ));
        }
        let sign = usize::from(seconds < 0);
        if let Some(most) = self.max_digits {
            if u64::try_from(text.len() - sign).unwrap_or(u64::MAX) > most {
                return Some(Fault::Digit(sign + figure(most)));
            }
        }
        self.bound_broken(seconds)
            .map(|(constraint, bound)| Fault::Bound(constraint, bound))
    }

    /// The error of a fault; `text` is the text read, whose code points a `Length` of a read
    /// counts, and a write's fault holds the count of its own text.
    fn error(fault: Fault, text: &[u8]) -> DateTimeParserError {
        match fault {
            Fault::Length(constraint, bound, written) => DateTimeParserError::Length {
                constraint,
                count: match written {
                    Some(count) => count,
                    None => u64::try_from(code_point_length(text)).unwrap_or(u64::MAX),
                },
                bound,
            },
            Fault::Digit(index) => DateTimeParserError::Syntax {
                reason: DateTimeReason::Digit,
                index,
            },
            Fault::Bound(constraint, bound) => DateTimeParserError::Bound {
                constraint,
                bound: DateTimeBound::EpochSeconds(bound),
            },
        }
    }
}

impl Default for EpochSecondsFormat {
    /// [`EpochSecondsFormat::STANDARD`].
    fn default() -> Self {
        Self::STANDARD
    }
}

impl EpochSecondsFormatBuilder {
    /// Admits a count led by zeros, as `007` and `-00`, where it is `true`.
    pub const fn allow_leading_zeros(mut self, allow: bool) -> Self {
        self.allow_leading_zeros = allow;
        self
    }

    /// Refuses a text of fewer code points.
    pub const fn min_length(mut self, code_points: u64) -> Self {
        self.min_length = Some(code_points);
        self
    }

    /// Refuses a text of more code points: 64 by default, and 512 at most.
    pub const fn max_length(mut self, code_points: u64) -> Self {
        self.max_length = Some(code_points);
        self
    }

    /// Refuses a count of more digits as written, leading zeros among them and the sign not, at
    /// the first digit past them: 1 to 512.
    pub const fn max_digits(mut self, digits: u64) -> Self {
        self.max_digits = Some(digits);
        self
    }

    /// Refuses a count below this one. It takes the place of the default lower bound.
    pub const fn min(mut self, seconds: i64) -> Self {
        self.min = Some(seconds);
        self
    }

    /// Refuses a count that is this one or below it. It takes the place of the default lower
    /// bound.
    pub const fn exclusive_min(mut self, seconds: i64) -> Self {
        self.exclusive_min = Some(seconds);
        self
    }

    /// Refuses a count above this one. It takes the place of the default upper bound.
    pub const fn max(mut self, seconds: i64) -> Self {
        self.max = Some(seconds);
        self
    }

    /// Refuses a count that is this one or above it. It takes the place of the default upper
    /// bound.
    pub const fn exclusive_max(mut self, seconds: i64) -> Self {
        self.exclusive_max = Some(seconds);
        self
    }

    /// Makes the format.
    ///
    /// # Errors
    ///
    /// The options make no format, in the cases that the format's documentation lists. The error
    /// says which, and names the first it finds.
    pub const fn build(self) -> Result<EpochSecondsFormat, BuildError> {
        let max_length = match self.max_length {
            Some(max) => max,
            None => MAX_LENGTH,
        };
        let min_length = match self.min_length {
            Some(min) => min,
            None => 0,
        };
        if max_length == 0 {
            return Err(BuildError("max_length is 0, which admits no text"));
        }
        if max_length > UPPER_BOUND {
            return Err(BuildError("max_length is above 512, the most there is"));
        }
        if min_length > max_length {
            return Err(BuildError("min_length is above max_length"));
        }
        if let Some(digits) = self.max_digits {
            if digits == 0 || digits > UPPER_BOUND {
                return Err(BuildError("max_digits is not 1 to 512"));
            }
        }
        let bounds = [self.min, self.exclusive_min, self.max, self.exclusive_max];
        let mut i = 0;
        while i < bounds.len() {
            if let Some(bound) = bounds[i] {
                if bound < -WIDEST || bound > WIDEST {
                    return Err(BuildError(
                        "a bound is past 999999999999999 seconds either side of zero",
                    ));
                }
            }
            i += 1;
        }
        if self.min.is_some() && self.exclusive_min.is_some() {
            return Err(BuildError("min and exclusive_min are both set"));
        }
        if self.max.is_some() && self.exclusive_max.is_some() {
            return Err(BuildError("max and exclusive_max are both set"));
        }
        // A side left unset is the years 0000 to 9999, and is held to the other side as a bound
        // set is.
        let min = match (self.min, self.exclusive_min) {
            (None, None) => Some(LEAST_DEFAULT),
            (min, _) => min,
        };
        let max = match (self.max, self.exclusive_max) {
            (None, None) => Some(GREATEST_DEFAULT),
            (max, _) => max,
        };
        let lower = match (min, self.exclusive_min) {
            (Some(bound), _) | (None, Some(bound)) => bound,
            (None, None) => LEAST_DEFAULT,
        };
        let upper = match (max, self.exclusive_max) {
            (Some(bound), _) | (None, Some(bound)) => bound,
            (None, None) => GREATEST_DEFAULT,
        };
        let exclusive = self.exclusive_min.is_some() || self.exclusive_max.is_some();
        if lower > upper || (lower == upper && exclusive) {
            return Err(BuildError(
                "the lower bound is after the upper, or at it where either is exclusive",
            ));
        }
        Ok(EpochSecondsFormat {
            allow_leading_zeros: self.allow_leading_zeros,
            min_length,
            max_length,
            max_digits: self.max_digits,
            min,
            exclusive_min: self.exclusive_min,
            max,
            exclusive_max: self.exclusive_max,
        })
    }
}

/// A figure of the options as a count to judge by. Every figure a format holds is at most 512.
fn figure(figure: u64) -> usize {
    usize::try_from(figure).unwrap_or(usize::MAX)
}

/// The text of a count, written into `digits` from the end: `-` before a negative count, its
/// digits with no leading zero, and `0` for zero.
fn spelled(seconds: i64, digits: &mut [u8; 20]) -> &[u8] {
    let mut at = digits.len();
    let mut rest = seconds.unsigned_abs();
    loop {
        at -= 1;
        digits[at] = b'0' + (rest % 10) as u8;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    if seconds < 0 {
        at -= 1;
        digits[at] = b'-';
    }
    &digits[at..]
}
