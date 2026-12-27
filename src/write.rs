//! The text of a value, written into a buffer on the stack. No value is longer than 35 octets, the
//! date-time with nine places of a fraction and an offset, and a duration's text is 27 at most.

use core::fmt;

use crate::value::{Date, Duration, OffsetTime, Period, ZReading};

const CAPACITY: usize = 40;

pub(crate) struct Text {
    octets: [u8; CAPACITY],
    length: usize,
}

impl Text {
    pub(crate) const fn new() -> Self {
        Self {
            octets: [0; CAPACITY],
            length: 0,
        }
    }

    pub(crate) fn byte(&mut self, octet: u8) {
        // No value writes more than the buffer holds, and a byte past it is dropped and not
        // written over another place.
        if let Some(place) = self.octets.get_mut(self.length) {
            *place = octet;
            self.length += 1;
        }
    }

    /// The number in at least `width` digits.
    fn number(&mut self, number: u64, width: usize) {
        let mut digits = [b'0'; 20];
        let mut rest = number;
        let mut count = 0;
        while rest > 0 {
            digits[count] = b'0' + (rest % 10) as u8;
            rest /= 10;
            count += 1;
        }
        for place in (0..count.max(width)).rev() {
            self.byte(digits[place]);
        }
    }

    /// A fraction of a second in the fewest digits that state it, and none for zero.
    fn fraction(&mut self, nanoseconds: u32) {
        if nanoseconds == 0 {
            return;
        }
        self.byte(b'.');
        let mut digits = [b'0'; 9];
        let mut rest = nanoseconds;
        for place in (0..9).rev() {
            digits[place] = b'0' + (rest % 10) as u8;
            rest /= 10;
        }
        let mut count = 9;
        while digits[count - 1] == b'0' {
            count -= 1;
        }
        for &digit in &digits[..count] {
            self.byte(digit);
        }
    }

    pub(crate) fn date(&mut self, date: &Date) {
        self.number(u64::from(date.year()), 4);
        self.byte(b'-');
        self.number(u64::from(date.month()), 2);
        self.byte(b'-');
        self.number(u64::from(date.day()), 2);
    }

    pub(crate) fn time(&mut self, time: &OffsetTime, z_reading: ZReading) {
        self.number(u64::from(time.hour()), 2);
        self.byte(b':');
        self.number(u64::from(time.minute()), 2);
        self.byte(b':');
        self.number(u64::from(time.second()), 2);
        self.fraction(time.nanosecond());
        let minutes = time.offset_minutes();
        if minutes == 0 {
            // The unknown offset is `Z` under RFC 9557's reading and `-00:00` under RFC 3339's,
            // and a known 0 is `+00:00` under RFC 9557's and `Z` under RFC 3339's.
            match (time.unknown_offset(), z_reading) {
                (true, ZReading::Rfc9557) | (false, ZReading::Rfc3339) => {
                    self.byte(b'Z');
                    return;
                }
                _ => {}
            }
        }
        // The unknown offset here is `-00:00`, which is 0 and not negative.
        self.byte(if minutes < 0 || time.unknown_offset() {
            b'-'
        } else {
            b'+'
        });
        let magnitude = u64::from(minutes.unsigned_abs());
        self.number(magnitude / 60, 2);
        self.byte(b':');
        self.number(magnitude % 60, 2);
    }

    pub(crate) fn duration(&mut self, duration: &Duration) {
        let count = duration.nanoseconds();
        if count == 0 {
            for &octet in b"PT0S" {
                self.byte(octet);
            }
            return;
        }
        if count < 0 {
            self.byte(b'-');
        }
        self.byte(b'P');
        self.byte(b'T');
        let magnitude = count.unsigned_abs();
        let whole = magnitude / 1_000_000_000;
        let (hours, minutes, seconds) = (whole / 3600, whole / 60 % 60, whole % 60);
        // A fraction is below 10^9, so it fits what holds it.
        let nanoseconds = (magnitude % 1_000_000_000) as u32;
        if hours > 0 {
            self.number(hours, 1);
            self.byte(b'H');
        }
        if minutes > 0 {
            self.number(minutes, 1);
            self.byte(b'M');
        }
        if seconds > 0 || nanoseconds > 0 {
            self.number(seconds, 1);
            self.fraction(nanoseconds);
            self.byte(b'S');
        }
    }

    pub(crate) fn period(&mut self, period: &Period) {
        let months = period.months();
        if months == 0 {
            for &octet in b"P0M" {
                self.byte(octet);
            }
            return;
        }
        if months < 0 {
            self.byte(b'-');
        }
        self.byte(b'P');
        let magnitude = u64::from(months.unsigned_abs());
        if magnitude / 12 > 0 {
            self.number(magnitude / 12, 1);
            self.byte(b'Y');
        }
        if magnitude % 12 > 0 {
            self.number(magnitude % 12, 1);
            self.byte(b'M');
        }
    }

    /// The text written.
    pub(crate) fn as_str(&self) -> &str {
        // Every byte written is ASCII.
        core::str::from_utf8(&self.octets[..self.length]).unwrap_or_default()
    }

    /// Writes the text as a `str` is, so that a width and a precision act on it.
    pub(crate) fn pad(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}
