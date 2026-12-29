use core::cmp::Ordering;
use core::fmt;
use core::str::FromStr;

use crate::error::{DateTimeParserError, RangeError, SpanParserError};
use crate::format::{DateFormat, DateTimeFormat, DurationFormat, PeriodFormat, TimeFormat};
use crate::read::month_length;
use crate::write::Text;

/// How a trailing `Z` is read and written, of a time and a date-time.
///
/// RFC 3339 section 4.3 as first written gives the unknown offset, a time known in UTC whose local
/// offset is not, to `-00:00`, and says that `Z` and `+00:00` imply that UTC is the preferred
/// reference. RFC 9557 section 2.2 revises it: `Z` says that UTC is known and the local offset is
/// not, and `+00:00` alone says that UTC is the preferred reference. So a `Z` has two meanings, and
/// the reading is an option of a format, of its reads and its writes. No setting refuses a text,
/// and the instant, every order and every bound are the same under both.
///
/// | Text | `Rfc9557` (the default) | `Rfc3339` |
/// |---|---|---|
/// | `Z`, `z` | the unknown offset | a known 0 |
/// | `+00:00` | a known 0 | a known 0 |
/// | `-00:00` | the unknown offset | the unknown offset |
///
/// | Value | `Rfc9557` (the default) | `Rfc3339` |
/// |---|---|---|
/// | the unknown offset | `Z` | `-00:00` |
/// | a known 0 | `+00:00` | `Z` |
///
/// Every other offset is read and written as `+hh:mm` or `-hh:mm` under both. A value does not keep
/// the reading, so a text read under one setting and written under the same gives back the meaning
/// of the text it was read from, and one read under one and written under the other changes what
/// the text says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ZReading {
    /// RFC 9557's: `Z`, `z` and `-00:00` are the unknown offset, and `+00:00` a known 0. The
    /// default.
    #[default]
    Rfc9557,
    /// RFC 3339's as first written: `Z`, `z` and `+00:00` are a known 0, and `-00:00` is the
    /// unknown offset.
    Rfc3339,
}

const NANOSECONDS_A_SECOND: i128 = 1_000_000_000;
const NANOSECONDS_A_MINUTE: i128 = 60 * NANOSECONDS_A_SECOND;
const NANOSECONDS_A_DAY: i128 = 86_400 * NANOSECONDS_A_SECOND;

/// A calendar date of the proleptic Gregorian calendar, in the years 0000 to 9999.
///
/// It holds the year, the month and the day as they were written, and does not change. The year
/// 0000 is a leap year. Two dates are equal when their fields are, and their order is that of the
/// calendar, so `Ord` agrees with `Eq`.
///
/// ```
/// use ltr8_datetime::{Date, DateFormat};
///
/// let date = DateFormat::STANDARD.read("2026-02-28")?;
/// assert_eq!((date.year(), date.month(), date.day()), (2026, 2, 28));
/// assert!(Date::new(2026, 2, 29).is_err());
/// assert_eq!(Date::new(2024, 2, 29).unwrap().to_string(), "2024-02-29");
/// # Ok::<(), ltr8_datetime::DateTimeParserError>(())
/// ```
///
/// A date is made by [`Date::new`] or a read alone. Its fields are private, so no caller makes one
/// of fields that are no date:
///
/// ```compile_fail,E0451
/// let date = ltr8_datetime::Date { year: 2026, month: 2, day: 30 };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    // The order of the fields is the order of the calendar, which the derived `Ord` follows.
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    /// Makes a date from its fields.
    ///
    /// # Errors
    ///
    /// The year is past 9999, the month is outside 1 to 12, or the day is outside 1 to the month's
    /// length. The first of them in that order is named.
    pub const fn new(year: u16, month: u8, day: u8) -> Result<Self, RangeError> {
        if year > 9999 {
            return Err(RangeError::Year);
        }
        if month < 1 || month > 12 {
            return Err(RangeError::Month);
        }
        if day < 1 || day > month_length(year, month) {
            return Err(RangeError::Day);
        }
        Ok(Self { year, month, day })
    }

    /// A date whose fields a read has judged.
    pub(crate) const fn make(year: u16, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// The year, 0 to 9999.
    #[must_use]
    pub const fn year(&self) -> u16 {
        self.year
    }

    /// The month, 1 to 12.
    #[must_use]
    pub const fn month(&self) -> u8 {
        self.month
    }

    /// The day, 1 to the month's length.
    #[must_use]
    pub const fn day(&self) -> u8 {
        self.day
    }

    /// The day number from the 1st of January 1970, which is 0.
    const fn epoch_day(&self) -> i64 {
        // Counted from the 1st of March, so that the leap day is the last of its year.
        let year = self.year as i64 - (self.month <= 2) as i64;
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let month = (self.month as i64 + 9) % 12;
        let day_of_year = (153 * month + 2) / 5 + self.day as i64 - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    /// The place of the date in the order of dates, as a format's bounds compare it.
    pub(crate) const fn key(&self) -> i128 {
        ((self.year as i128) << 16) | ((self.month as i128) << 8) | self.day as i128
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = Text::new();
        text.date(self);
        text.pad(f)
    }
}

/// The read of [`DateFormat::STANDARD`].
impl FromStr for Date {
    type Err = DateTimeParserError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        DateFormat::STANDARD.read(text)
    }
}

/// A time of day with its offset, `HH:MM:SS`, a fraction of a second and an offset, as RFC 3339
/// section 5.6's `full-time` writes it.
///
/// It holds its fields as they were written, `10:00:00+19:00` among them, and does not change. The
/// offset is in minutes, east positive, to `-23:59` and `+23:59`. An offset of 0 is a known 0 or
/// the unknown offset, which has [`unknown_offset`](Self::unknown_offset) true: under the default
/// [`ZReading`], RFC 9557's, `Z`, `z` and `-00:00` are the unknown offset and `+00:00` is a known
/// 0.
///
/// `==` compares the fields, so `Z` and `+00:00` are two values under the default reading, `Z` and
/// `-00:00` are one, and `.5` and `.50` are one. `10:00:00Z` and `11:00:00+01:00` are one time of
/// day at UTC and two values. So the type is not `Ord`, since its order is level for
/// two that are not equal. [`cmp_utc`](Self::cmp_utc) is the order, and says that such a pair is
/// level.
///
/// ```
/// use core::cmp::Ordering;
/// use ltr8_datetime::OffsetTime;
///
/// let a: OffsetTime = "10:00:00Z".parse()?;
/// let b: OffsetTime = "11:00:00+01:00".parse()?;
/// assert_ne!(a, b);
/// assert_eq!(a.cmp_utc(&b), Ordering::Equal);
/// # Ok::<(), ltr8_datetime::DateTimeParserError>(())
/// ```
///
/// A time and a date-time have no total order that agrees with `==`:
///
/// ```compile_fail
/// fn needs_ord<T: Ord>() {}
/// needs_ord::<ltr8_datetime::OffsetTime>();
/// ```
///
/// A time is made by [`OffsetTime::new`] or a read alone. Its fields are private, so no caller
/// makes one of fields that are no time:
///
/// ```compile_fail,E0451
/// let time = ltr8_datetime::OffsetTime {
///     hour: 24, minute: 0, second: 0, nanosecond: 0, offset_minutes: 60, unknown_offset: true,
/// };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OffsetTime {
    hour: u8,
    minute: u8,
    second: u8,
    nanosecond: u32,
    offset_minutes: i16,
    unknown_offset: bool,
}

impl OffsetTime {
    /// Makes a time from its fields.
    ///
    /// # Errors
    ///
    /// The hour is past 23, the minute or the second is past 59 (a second of 60 is none of the
    /// library's), the nanosecond is 10^9 or more, the offset is outside -1439 to 1439 minutes, or
    /// `unknown_offset` is true and the offset is not 0. The first, in that order, is named.
    pub const fn new(
        hour: u8,
        minute: u8,
        second: u8,
        nanosecond: u32,
        offset_minutes: i16,
        unknown_offset: bool,
    ) -> Result<Self, RangeError> {
        if hour > 23 {
            return Err(RangeError::Hour);
        }
        if minute > 59 {
            return Err(RangeError::Minute);
        }
        if second > 59 {
            return Err(RangeError::Second);
        }
        if nanosecond > 999_999_999 {
            return Err(RangeError::Nanosecond);
        }
        if offset_minutes < -1439 || offset_minutes > 1439 {
            return Err(RangeError::OffsetMinutes);
        }
        if unknown_offset && offset_minutes != 0 {
            return Err(RangeError::UnknownOffset);
        }
        Ok(Self {
            hour,
            minute,
            second,
            nanosecond,
            offset_minutes,
            unknown_offset,
        })
    }

    /// A time whose fields a read has judged.
    pub(crate) const fn make(
        hour: u8,
        minute: u8,
        second: u8,
        nanosecond: u32,
        offset_minutes: i16,
        unknown_offset: bool,
    ) -> Self {
        Self {
            hour,
            minute,
            second,
            nanosecond,
            offset_minutes,
            unknown_offset,
        }
    }

    /// The hour, 0 to 23.
    #[must_use]
    pub const fn hour(&self) -> u8 {
        self.hour
    }

    /// The minute, 0 to 59.
    #[must_use]
    pub const fn minute(&self) -> u8 {
        self.minute
    }

    /// The second, 0 to 59.
    #[must_use]
    pub const fn second(&self) -> u8 {
        self.second
    }

    /// The fraction of the second, in nanoseconds, 0 to 999,999,999.
    #[must_use]
    pub const fn nanosecond(&self) -> u32 {
        self.nanosecond
    }

    /// The offset as written, in minutes, east positive, -1439 to 1439.
    #[must_use]
    pub const fn offset_minutes(&self) -> i16 {
        self.offset_minutes
    }

    /// Whether the offset is the unknown offset: the time is known in UTC and the offset to local
    /// time is not. It is true of an offset of 0 alone. The default [`ZReading`] reads `Z`, `z` and
    /// `-00:00` so, and `Rfc3339` reads `-00:00` alone so.
    #[must_use]
    pub const fn unknown_offset(&self) -> bool {
        self.unknown_offset
    }

    /// The nanoseconds from midnight, as written.
    const fn local_nanoseconds(&self) -> i128 {
        (self.hour as i128 * 3600 + self.minute as i128 * 60 + self.second as i128)
            * NANOSECONDS_A_SECOND
            + self.nanosecond as i128
    }

    /// The time of day at UTC in nanoseconds, the offset as written taken from it, modulo a day.
    pub(crate) const fn key(&self) -> i128 {
        (self.local_nanoseconds() - self.offset_minutes as i128 * NANOSECONDS_A_MINUTE)
            .rem_euclid(NANOSECONDS_A_DAY)
    }

    /// The order of two times by their time of day at UTC, the offset as written taken from it,
    /// modulo a day. `01:00:00+02:00` is `23:00:00Z`, which is after `22:30:00Z`. Two times are
    /// level where they are one time of day, whatever they were written as.
    #[must_use]
    pub const fn cmp_utc(&self, other: &Self) -> Ordering {
        cmp_key(self.key(), other.key())
    }
}

impl fmt::Display for OffsetTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = Text::new();
        text.time(self, ZReading::Rfc9557);
        text.pad(f)
    }
}

/// The read of [`TimeFormat::STANDARD`].
impl FromStr for OffsetTime {
    type Err = DateTimeParserError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        TimeFormat::STANDARD.read(text)
    }
}

/// A date-time with its offset, a date, `T` and a time, as RFC 3339 section 5.6's `date-time`
/// writes it.
///
/// It is a [`Date`] and an [`OffsetTime`], and does not change. `==` compares the fields, so two
/// date-times of one instant may be two values, and the type is not `Ord`.
/// [`cmp_instant`](Self::cmp_instant) is the order, by instant.
///
/// ```
/// use core::cmp::Ordering;
/// use ltr8_datetime::DateTimeFormat;
///
/// let a = DateTimeFormat::STANDARD.read("2026-01-31T23:30:00-01:00")?;
/// let b = DateTimeFormat::STANDARD.read("2026-02-01T00:30:00Z")?;
/// assert_ne!(a, b);
/// assert_eq!(a.cmp_instant(&b), Ordering::Equal);
/// assert_eq!(a.date().to_string(), "2026-01-31");
/// # Ok::<(), ltr8_datetime::DateTimeParserError>(())
/// ```
///
/// It has no order of its own, as a time has none:
///
/// ```compile_fail
/// fn needs_ord<T: PartialOrd>() {}
/// needs_ord::<ltr8_datetime::OffsetDateTime>();
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OffsetDateTime {
    date: Date,
    time: OffsetTime,
}

impl OffsetDateTime {
    /// The date-time of a count of seconds from 1970-01-01T00:00:00Z, leap seconds not counted, at
    /// the unknown offset, which `Z` writes under RFC 9557: the conversion of a count that an
    /// [`EpochSecondsFormat`](crate::EpochSecondsFormat) reads. Every count in the years 0000 to
    /// 9999 has one, and a count of each day has 86,400 seconds.
    ///
    /// ```
    /// use ltr8_datetime::OffsetDateTime;
    ///
    /// let date_time = OffsetDateTime::from_epoch_seconds(1_798_761_600)?;
    /// assert_eq!(date_time.to_string(), "2027-01-01T00:00:00Z");
    /// assert!(date_time.time().unknown_offset());
    /// # Ok::<(), ltr8_datetime::RangeError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`RangeError::Year`] where the count is of an instant before 0000-01-01T00:00:00Z or after
    /// 9999-12-31T23:59:59Z.
    pub const fn from_epoch_seconds(seconds: i64) -> Result<Self, RangeError> {
        let day = seconds.div_euclid(86_400);
        let second = seconds.rem_euclid(86_400);
        // Counted in eras of 400 years from 0000-03-01, so that the leap day is the last of its
        // year: the inverse of the count of a date's day.
        let shifted = day + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month = (5 * day_of_year + 2) / 153;
        let day_of_month = day_of_year - (153 * month + 2) / 5 + 1;
        let month = if month < 10 { month + 3 } else { month - 9 };
        let year = era * 400 + year_of_era + (month <= 2) as i64;
        if year < 0 || year > 9999 {
            return Err(RangeError::Year);
        }
        let date = match Date::new(year as u16, month as u8, day_of_month as u8) {
            Ok(date) => date,
            Err(error) => return Err(error),
        };
        let hour = (second / 3600) as u8;
        let minute = (second / 60 % 60) as u8;
        let time = match OffsetTime::new(hour, minute, (second % 60) as u8, 0, 0, true) {
            Ok(time) => time,
            Err(error) => return Err(error),
        };
        Ok(Self::new(date, time))
    }

    /// Makes a date-time from its two parts. Each was made right, so this cannot fail.
    #[must_use]
    pub const fn new(date: Date, time: OffsetTime) -> Self {
        Self { date, time }
    }

    pub(crate) const fn make(date: Date, time: OffsetTime) -> Self {
        Self { date, time }
    }

    /// The date as written, in the offset as written.
    #[must_use]
    pub const fn date(&self) -> Date {
        self.date
    }

    /// The time as written, with its offset.
    #[must_use]
    pub const fn time(&self) -> OffsetTime {
        self.time
    }

    /// The instant in nanoseconds from 1970-01-01T00:00:00Z, which is 0.
    ///
    /// Years 0000 to 9999 are 3.2 x 10^20 nanoseconds, which no 64 bits hold, so the count is an
    /// `i128`. The instant of a date-time may be before year 0000 or after year 9999, as
    /// `0000-01-01T00:00:00+01:00` and `9999-12-31T23:59:59-00:01` are, and the count holds
    /// those too.
    #[must_use]
    pub const fn epoch_nanoseconds(&self) -> i128 {
        self.date.epoch_day() as i128 * NANOSECONDS_A_DAY + self.time.key_unwrapped()
    }

    /// The order of two date-times by their instant. Two are level where they are one instant,
    /// whatever they were written as.
    #[must_use]
    pub const fn cmp_instant(&self, other: &Self) -> Ordering {
        cmp_key(self.epoch_nanoseconds(), other.epoch_nanoseconds())
    }

    pub(crate) const fn key(&self) -> i128 {
        self.epoch_nanoseconds()
    }
}

impl OffsetTime {
    /// The nanoseconds from midnight as written, less the offset, not taken modulo a day.
    const fn key_unwrapped(&self) -> i128 {
        self.local_nanoseconds() - self.offset_minutes as i128 * NANOSECONDS_A_MINUTE
    }
}

impl fmt::Display for OffsetDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = Text::new();
        text.date(&self.date);
        text.byte(b'T');
        text.time(&self.time, ZReading::Rfc9557);
        text.pad(f)
    }
}

/// The read of [`DateTimeFormat::STANDARD`].
impl FromStr for OffsetDateTime {
    type Err = DateTimeParserError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        DateTimeFormat::STANDARD.read(text)
    }
}

/// An exact length of time, a signed count of nanoseconds, to 2^63 - 1 either side of zero.
///
/// It is the duration of XML Schema 1.1 Part 2's `dayTimeDuration`, which has the sign and the
/// fraction already, with a week added, alone, as RFC 3339 Appendix A's `dur-week` has it. `PT60M`
/// and `PT1H` are one value. Its text is in hours, minutes and seconds, the hours carrying every
/// day and week, so `P3W` is written `PT504H`. A day is no unit of the library's: a calendar-aware
/// reader adds a `D` as a wall-clock day, which across a change of daylight saving time is not 24
/// hours.
///
/// `i64::MIN` is no duration, so a duration and its negative are both in range.
/// `core::time::Duration` has no negative, and [`TryFrom`] converts each way.
///
/// ```
/// use core::time::Duration as Std;
/// use ltr8_datetime::{Duration, DurationFormat};
///
/// let duration = DurationFormat::STANDARD.read("-PT1.5S")?;
/// assert_eq!(duration.nanoseconds(), -1_500_000_000);
/// assert_eq!("P3W".parse::<Duration>()?.to_string(), "PT504H");
/// assert!(Std::try_from(duration).is_err());
/// assert_eq!(Duration::try_from(Std::from_millis(1500))?.to_string(), "PT1.5S");
/// # Ok::<(), Box<dyn core::error::Error>>(())
/// ```
///
/// A duration is made by [`Duration::from_nanoseconds`], a conversion or a read alone. Its count
/// is private, so no caller makes one of `i64::MIN`:
///
/// ```compile_fail,E0451
/// let duration = ltr8_datetime::Duration { nanoseconds: i64::MIN };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Duration {
    nanoseconds: i64,
}

impl Duration {
    /// Makes a duration of a count of nanoseconds.
    ///
    /// # Errors
    ///
    /// The count is `i64::MIN`, which is one past the range that the library holds either side of
    /// zero.
    pub const fn from_nanoseconds(nanoseconds: i64) -> Result<Self, RangeError> {
        if nanoseconds == i64::MIN {
            return Err(RangeError::Magnitude);
        }
        Ok(Self { nanoseconds })
    }

    /// A duration whose count a read has judged.
    pub(crate) const fn make(nanoseconds: i64) -> Self {
        Self { nanoseconds }
    }

    /// The count of nanoseconds, from -(2^63 - 1) to 2^63 - 1.
    #[must_use]
    pub const fn nanoseconds(&self) -> i64 {
        self.nanoseconds
    }

    pub(crate) const fn key(&self) -> i128 {
        self.nanoseconds as i128
    }

    /// The nanoseconds past the last whole second, of either sign.
    pub(crate) const fn fraction(&self) -> u32 {
        (self.nanoseconds.unsigned_abs() % 1_000_000_000) as u32
    }
}

impl fmt::Display for Duration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = Text::new();
        text.duration(self);
        text.pad(f)
    }
}

/// The read of [`DurationFormat::STANDARD`].
impl FromStr for Duration {
    type Err = SpanParserError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        DurationFormat::STANDARD.read(text)
    }
}

impl TryFrom<core::time::Duration> for Duration {
    type Error = RangeError;

    /// Converts exactly, and refuses one past 2^63 - 1 nanoseconds with [`RangeError::Magnitude`].
    fn try_from(duration: core::time::Duration) -> Result<Self, Self::Error> {
        match i64::try_from(duration.as_nanos()) {
            Ok(nanoseconds) => Ok(Self { nanoseconds }),
            Err(_) => Err(RangeError::Magnitude),
        }
    }
}

impl TryFrom<Duration> for core::time::Duration {
    type Error = RangeError;

    /// Converts exactly, and refuses a negative duration with [`RangeError::Negative`].
    fn try_from(duration: Duration) -> Result<Self, Self::Error> {
        match u64::try_from(duration.nanoseconds) {
            Ok(nanoseconds) => Ok(Self::from_nanos(nanoseconds)),
            Err(_) => Err(RangeError::Negative),
        }
    }
}

/// A number of calendar months, a signed count to -2^31 and 2^31 - 1, a year being twelve.
///
/// It is the `yearMonthDuration` of XML Schema 1.1 Part 2. `P1Y` and `P12M` are one value. Its text
/// is in years and months, the years carrying every twelve months, and `P0M` for none.
///
/// ```
/// use ltr8_datetime::{Period, PeriodFormat};
///
/// let period = PeriodFormat::STANDARD.read("P1Y6M")?;
/// assert_eq!(period.months(), 18);
/// assert_eq!(Period::from_months(-3).to_string(), "-P3M");
/// # Ok::<(), ltr8_datetime::SpanParserError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Period {
    months: i32,
}

impl Period {
    /// Makes a period of a count of months. Every `i32` is one.
    #[must_use]
    pub const fn from_months(months: i32) -> Self {
        Self { months }
    }

    /// The count of months.
    #[must_use]
    pub const fn months(&self) -> i32 {
        self.months
    }

    pub(crate) const fn key(&self) -> i128 {
        self.months as i128
    }
}

impl fmt::Display for Period {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = Text::new();
        text.period(self);
        text.pad(f)
    }
}

/// The read of [`PeriodFormat::STANDARD`].
impl FromStr for Period {
    type Err = SpanParserError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        PeriodFormat::STANDARD.read(text)
    }
}

/// The order of two places, as a constant function.
const fn cmp_key(a: i128, b: i128) -> Ordering {
    if a < b {
        Ordering::Less
    } else if a > b {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}
