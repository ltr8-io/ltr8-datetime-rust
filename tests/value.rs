//! The values: their making, what they hold, their order and their hash, their conversions and the
//! text they are written as. The suite holds the reads, and the second reading holds them again.

mod random;

use core::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use ltr8_datetime::{
    Date, DateFormat, Duration, DurationFormat, OffsetDateTime, OffsetDateTimeFormat, OffsetTime,
    OffsetTimeFormat, Period, PeriodFormat, RangeError,
};
use random::Random;

fn hash_of<T: Hash>(value: &T) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn time(text: &str) -> OffsetTime {
    OffsetTimeFormat::STANDARD.read(text).unwrap()
}

fn date_time(text: &str) -> OffsetDateTime {
    OffsetDateTimeFormat::STANDARD.read(text).unwrap()
}

#[test]
fn a_date_that_does_not_exist_is_not_made() {
    assert_eq!(Date::new(2026, 2, 29), Err(RangeError::Day));
    assert_eq!(Date::new(2026, 4, 31), Err(RangeError::Day));
    assert_eq!(Date::new(2026, 1, 0), Err(RangeError::Day));
    assert_eq!(Date::new(2026, 1, 32), Err(RangeError::Day));
    assert_eq!(Date::new(2026, 0, 1), Err(RangeError::Month));
    assert_eq!(Date::new(2026, 13, 1), Err(RangeError::Month));
    assert_eq!(Date::new(10_000, 1, 1), Err(RangeError::Year));
    assert_eq!(Date::new(u16::MAX, 1, 1), Err(RangeError::Year));
    // The first of the three that is wrong is named: the year, then the month, then the day.
    assert_eq!(Date::new(10_000, 13, 32), Err(RangeError::Year));
    assert_eq!(Date::new(2026, 13, 32), Err(RangeError::Month));
    assert_eq!(Date::new(2026, 13, 0), Err(RangeError::Month));
    // The year 0000 is a leap year, and so is each year of a fourth, but not a century that is not
    // of four.
    for (year, leap) in [
        (0, true),
        (1, false),
        (4, true),
        (100, false),
        (400, true),
        (1900, false),
        (2000, true),
        (2024, true),
        (2100, false),
        (9996, true),
        (9999, false),
    ] {
        assert_eq!(Date::new(year, 2, 29).is_ok(), leap, "{year}");
        assert!(Date::new(year, 2, 28).is_ok());
        assert_eq!(
            DateFormat::STANDARD.is_valid(&format!("{year:04}-02-29")),
            leap,
            "{year}"
        );
    }
    let date = Date::new(9999, 12, 31).unwrap();
    assert_eq!((date.year(), date.month(), date.day()), (9999, 12, 31));
    assert_eq!(date.to_string(), "9999-12-31");
    assert_eq!(Date::new(0, 1, 1).unwrap().to_string(), "0000-01-01");
}

#[test]
fn a_time_that_does_not_exist_is_not_made() {
    let made = |hour, minute, second, nanosecond, offset, unknown| {
        OffsetTime::new(hour, minute, second, nanosecond, offset, unknown)
    };
    assert!(made(23, 59, 59, 999_999_999, 1439, false).is_ok());
    assert!(made(23, 59, 59, 999_999_999, -1439, false).is_ok());
    assert!(made(0, 0, 0, 0, 0, true).is_ok());
    assert_eq!(made(24, 0, 0, 0, 0, false), Err(RangeError::Hour));
    assert_eq!(made(0, 60, 0, 0, 0, false), Err(RangeError::Minute));
    // Second 60 is a leap second, which the library refuses to read and has no value of.
    assert_eq!(made(0, 0, 60, 0, 0, false), Err(RangeError::Second));
    assert_eq!(
        made(0, 0, 0, 1_000_000_000, 0, false),
        Err(RangeError::Nanosecond)
    );
    assert_eq!(
        made(0, 0, 0, u32::MAX, 0, false),
        Err(RangeError::Nanosecond)
    );
    assert_eq!(
        made(0, 0, 0, 0, 1440, false),
        Err(RangeError::OffsetMinutes)
    );
    assert_eq!(
        made(0, 0, 0, 0, -1440, false),
        Err(RangeError::OffsetMinutes)
    );
    assert_eq!(
        made(0, 0, 0, 0, i16::MIN, false),
        Err(RangeError::OffsetMinutes)
    );
    assert_eq!(
        made(0, 0, 0, 0, i16::MAX, false),
        Err(RangeError::OffsetMinutes)
    );
    // An unknown offset is of no minutes.
    assert_eq!(made(0, 0, 0, 0, 1, true), Err(RangeError::UnknownOffset));
    assert_eq!(made(0, 0, 0, 0, -1, true), Err(RangeError::UnknownOffset));
    // The first that is wrong is named, in the order of the arguments.
    assert_eq!(
        made(24, 60, 60, u32::MAX, i16::MAX, true),
        Err(RangeError::Hour)
    );
    assert_eq!(
        made(0, 60, 60, u32::MAX, i16::MAX, true),
        Err(RangeError::Minute)
    );
    assert_eq!(
        made(0, 0, 60, u32::MAX, i16::MAX, true),
        Err(RangeError::Second)
    );
    assert_eq!(
        made(0, 0, 0, u32::MAX, i16::MAX, true),
        Err(RangeError::Nanosecond)
    );
    assert_eq!(
        made(0, 0, 0, 0, i16::MAX, true),
        Err(RangeError::OffsetMinutes)
    );
}

/// A value made from fields holds them as they were given, and a read of its text gives it back.
#[test]
fn a_value_holds_the_fields_it_was_made_of_and_reads_back_from_its_text() {
    let mut random = Random(7);
    for _ in 0..20_000 {
        let year = random.below(10_000) as u16;
        let month = 1 + random.below(12) as u8;
        let day = 1 + random.below(28) as u8;
        let date = Date::new(year, month, day).unwrap();
        assert_eq!((date.year(), date.month(), date.day()), (year, month, day));
        assert_eq!(DateFormat::STANDARD.read(&date.to_string()), Ok(date));
        let offset = random.below(2879) as i16 - 1439;
        let unknown = offset == 0 && random.below(2) == 0;
        let nanosecond = match random.below(3) {
            0 => 0,
            1 => random.below(1_000_000_000) as u32,
            _ => random.below(1000) as u32 * 1_000_000,
        };
        let value = OffsetTime::new(
            random.below(24) as u8,
            random.below(60) as u8,
            random.below(60) as u8,
            nanosecond,
            offset,
            unknown,
        )
        .unwrap();
        assert_eq!(value.nanosecond(), nanosecond);
        assert_eq!(value.offset_minutes(), offset);
        assert_eq!(value.unknown_offset(), unknown);
        assert_eq!(
            OffsetTimeFormat::STANDARD.read(&value.to_string()),
            Ok(value)
        );
        let both = OffsetDateTime::new(date, value);
        assert_eq!((both.date(), both.time()), (date, value));
        assert_eq!(
            OffsetDateTimeFormat::STANDARD.read(&both.to_string()),
            Ok(both)
        );
        assert_eq!(both.to_string(), format!("{date}T{value}"));
    }
}

#[test]
fn a_read_holds_the_offset_as_written() {
    let at = |text: &str| {
        let value = time(text);
        (value.offset_minutes(), value.unknown_offset())
    };
    // Under the default reading of `Z`, RFC 9557's, a `Z` is the unknown offset.
    assert_eq!(at("10:00:00Z"), (0, true));
    assert_eq!(at("10:00:00z"), (0, true));
    assert_eq!(at("10:00:00+00:00"), (0, false));
    assert_eq!(at("10:00:00-00:00"), (0, true));
    assert_eq!(at("10:00:00+23:59"), (1439, false));
    assert_eq!(at("10:00:00-23:59"), (-1439, false));
    assert_eq!(at("10:00:00+19:00"), (1140, false));
    assert_eq!(at("10:00:00-00:01"), (-1, false));
    assert_eq!(at("10:00:00.5-00:00"), (0, true));
}

/// `==` compares the fields, and a hash agrees with it.
#[test]
fn two_values_are_equal_where_what_was_written_is() {
    let equal = [
        (time("10:00:00Z"), time("10:00:00z")),
        (time("10:00:00Z"), time("10:00:00-00:00")),
        (time("10:00:00.5Z"), time("10:00:00.500000000Z")),
    ];
    for (a, b) in equal {
        assert_eq!(a, b);
        assert_eq!(hash_of(&a), hash_of(&b));
        assert_eq!(a.cmp_utc(&b), Ordering::Equal);
    }
    let level = [
        (time("10:00:00Z"), time("11:00:00+01:00")),
        (time("10:00:00Z"), time("10:00:00+00:00")),
    ];
    for (a, b) in &level {
        assert_ne!(a, b, "{a} and {b} are two values");
        assert_eq!(
            a.cmp_utc(b),
            Ordering::Equal,
            "{a} and {b} are one time of day"
        );
    }
    // A date-time, likewise: one instant, two values.
    let a = date_time("2026-01-01T00:00:00Z");
    let b = date_time("2025-12-31T23:00:00-01:00");
    let c = date_time("2026-01-01T00:00:00+00:00");
    assert_ne!(a, b);
    assert_ne!(a, c);
    assert_eq!(a.cmp_instant(&b), Ordering::Equal);
    assert_eq!(a.cmp_instant(&c), Ordering::Equal);
    assert_eq!(a.epoch_nanoseconds(), b.epoch_nanoseconds());
    // A duration is its count, and a period its months.
    assert_eq!(
        DurationFormat::STANDARD.read("PT60M"),
        DurationFormat::STANDARD.read("PT1H")
    );
    assert_eq!(
        DurationFormat::STANDARD.read("P1D"),
        DurationFormat::STANDARD.read("PT24H")
    );
    assert_eq!(
        DurationFormat::STANDARD.read("PT1.5S"),
        DurationFormat::STANDARD.read("PT0H0M1.500S")
    );
    assert_eq!(
        DurationFormat::STANDARD.read("-PT0S"),
        DurationFormat::STANDARD.read("PT0S")
    );
    assert_eq!(
        PeriodFormat::STANDARD.read("P1Y"),
        PeriodFormat::STANDARD.read("P12M")
    );
    assert_eq!(
        PeriodFormat::STANDARD.read("-P0M"),
        PeriodFormat::STANDARD.read("P0Y")
    );
    assert_eq!(
        hash_of(&DurationFormat::STANDARD.read("PT60M").unwrap()),
        hash_of(&DurationFormat::STANDARD.read("PT1H").unwrap())
    );
    assert_eq!(
        hash_of(&PeriodFormat::STANDARD.read("P1Y").unwrap()),
        hash_of(&PeriodFormat::STANDARD.read("P12M").unwrap())
    );
}

/// Two values that differ in a field have two hashes for any one of the fields.
#[test]
fn a_hash_follows_every_field() {
    let base = date_time("2026-05-06T07:08:09.123456789+10:30");
    for other in [
        "2027-05-06T07:08:09.123456789+10:30",
        "2026-06-06T07:08:09.123456789+10:30",
        "2026-05-07T07:08:09.123456789+10:30",
        "2026-05-06T08:08:09.123456789+10:30",
        "2026-05-06T07:09:09.123456789+10:30",
        "2026-05-06T07:08:10.123456789+10:30",
        "2026-05-06T07:08:09.123456780+10:30",
        "2026-05-06T07:08:09.123456789+10:31",
        "2026-05-06T07:08:09.123456789-10:30",
    ] {
        let other = date_time(other);
        assert_ne!(base, other);
        assert_ne!(hash_of(&base), hash_of(&other), "{other}");
    }
    assert_ne!(
        hash_of(&time("10:00:00Z")),
        hash_of(&time("10:00:00+00:00")),
        "an unknown offset is a field"
    );
}

#[test]
fn the_order_of_dates_is_the_calendar() {
    let dates = [
        "0000-01-01",
        "0000-12-31",
        "0001-01-01",
        "1999-12-31",
        "2000-01-01",
        "2000-02-29",
        "2000-03-01",
        "2026-01-31",
        "2026-02-01",
        "9999-12-31",
    ];
    for (i, a) in dates.iter().enumerate() {
        for (j, b) in dates.iter().enumerate() {
            let (a, b) = (
                DateFormat::STANDARD.read(a).unwrap(),
                DateFormat::STANDARD.read(b).unwrap(),
            );
            assert_eq!(a.cmp(&b), i.cmp(&j));
            assert_eq!(a.partial_cmp(&b), Some(i.cmp(&j)));
            assert_eq!(a == b, i == j);
        }
    }
}

/// A time is ordered by its time of day at UTC, modulo a day, so `01:00:00+02:00` is `23:00:00Z`.
#[test]
fn the_order_of_times_is_the_time_of_day_at_utc() {
    let in_order = [
        "00:00:00Z",
        "00:00:00.000000001Z",
        "10:00:00-00:00",
        "10:00:00.000000001Z",
        "12:00:00Z",
        "22:30:00Z",
        "01:00:00+02:00",
        "23:59:59.999999999Z",
    ];
    for (i, a) in in_order.iter().enumerate() {
        for (j, b) in in_order.iter().enumerate() {
            let (a, b) = (time(a), time(b));
            assert_eq!(a.cmp_utc(&b), i.cmp(&j), "{a} and {b}");
        }
    }
    // The offset carries a time into the day before or after, and the day is not counted.
    assert_eq!(
        time("00:30:00+01:00").cmp_utc(&time("23:30:00Z")),
        Ordering::Equal
    );
    assert_eq!(
        time("23:30:00-01:00").cmp_utc(&time("00:30:00Z")),
        Ordering::Equal
    );
    assert_eq!(
        time("00:00:00+23:59").cmp_utc(&time("00:01:00Z")),
        Ordering::Equal
    );
    assert_eq!(
        time("23:59:59.999999999-23:59").cmp_utc(&time("23:58:59.999999999Z")),
        Ordering::Equal
    );
    assert_eq!(
        time("00:00:00+00:01").cmp_utc(&time("23:59:00Z")),
        Ordering::Equal
    );
    // A time that the offset takes before midnight is late in the day, where it was early.
    assert_eq!(
        time("00:00:00+01:00").cmp_utc(&time("22:00:00Z")),
        Ordering::Greater
    );
    // An unknown offset is zero.
    assert_eq!(
        time("10:00:00-00:00").cmp_utc(&time("10:00:00Z")),
        Ordering::Equal
    );
}

/// The instants of date-times are further apart than 64 bits of nanoseconds hold, and the order
/// is exact at each end of the years.
#[test]
fn the_order_of_date_times_is_the_instant_over_more_than_64_bits() {
    let first = date_time("0000-01-01T00:00:00Z");
    let last = date_time("9999-12-31T23:59:59.999999999Z");
    assert_eq!(first.cmp_instant(&last), Ordering::Less);
    assert_eq!(last.cmp_instant(&first), Ordering::Greater);
    assert_eq!(first.cmp_instant(&first), Ordering::Equal);
    let apart = last.epoch_nanoseconds() - first.epoch_nanoseconds();
    assert!(apart > i128::from(i64::MAX) * 30, "{apart}");
    assert_eq!(apart, 315_569_519_999_999_999_999);
    // The two ends, and the instants the offsets carry past them.
    assert_eq!(first.epoch_nanoseconds(), -62_167_219_200_000_000_000);
    assert_eq!(last.epoch_nanoseconds(), 253_402_300_799_999_999_999);
    assert_eq!(date_time("1970-01-01T00:00:00Z").epoch_nanoseconds(), 0);
    assert_eq!(
        date_time("1970-01-01T00:00:00-00:00").epoch_nanoseconds(),
        0
    );
    assert_eq!(
        date_time("1970-01-01T00:00:00.000000001Z").epoch_nanoseconds(),
        1
    );
    assert_eq!(
        date_time("1969-12-31T23:59:59.999999999Z").epoch_nanoseconds(),
        -1
    );
    // 0000-01-01T00:00:00+23:59 is in year -1, and 9999-12-31T23:59:59-23:59 in year 10000.
    let before = date_time("0000-01-01T00:00:00+23:59");
    assert_eq!(
        before.epoch_nanoseconds(),
        -62_167_219_200_000_000_000 - 1439 * 60_000_000_000
    );
    assert_eq!(before.cmp_instant(&first), Ordering::Less);
    let after = date_time("9999-12-31T23:59:59.999999999-23:59");
    assert_eq!(
        after.epoch_nanoseconds(),
        253_402_300_799_999_999_999 + 1439 * 60_000_000_000
    );
    assert_eq!(after.cmp_instant(&last), Ordering::Greater);
    assert_eq!(
        date_time("0000-01-01T00:00:00+23:59").cmp_instant(&date_time("0000-01-01T00:00:00+23:58")),
        Ordering::Less
    );
    // Two a nanosecond apart, a day apart and 64 bits apart, each way round.
    let a = date_time("2026-01-01T00:00:00Z");
    let b = date_time("2026-01-01T00:00:00.000000001Z");
    assert_eq!(a.cmp_instant(&b), Ordering::Less);
    assert_eq!(b.cmp_instant(&a), Ordering::Greater);
    let wide = date_time("1600-01-01T00:00:00Z");
    let far = date_time("2400-01-01T00:00:00Z");
    assert!(far.epoch_nanoseconds() - wide.epoch_nanoseconds() > i128::from(u64::MAX));
    assert_eq!(wide.cmp_instant(&far), Ordering::Less);
    // A comparison in 64 bits wraps outside 1678 to 2262, so these two would be the wrong way
    // round there.
    let early = date_time("1500-01-01T00:00:00Z");
    let late = date_time("2500-01-01T00:00:00Z");
    assert_eq!(early.cmp_instant(&late), Ordering::Less);
}

#[test]
fn a_duration_is_made_within_2_to_the_63_less_one_either_side_of_zero() {
    assert_eq!(
        Duration::from_nanoseconds(i64::MIN),
        Err(RangeError::Magnitude)
    );
    assert_eq!(
        Duration::from_nanoseconds(i64::MIN + 1)
            .unwrap()
            .nanoseconds(),
        -i64::MAX
    );
    assert_eq!(
        Duration::from_nanoseconds(i64::MAX).unwrap().nanoseconds(),
        i64::MAX
    );
    assert_eq!(Duration::from_nanoseconds(0).unwrap().to_string(), "PT0S");
    // Each is the negative of the other, which is in range.
    let most = Duration::from_nanoseconds(i64::MAX).unwrap();
    let least = Duration::from_nanoseconds(-i64::MAX).unwrap();
    assert_eq!(most.to_string(), "PT2562047H47M16.854775807S");
    assert_eq!(least.to_string(), "-PT2562047H47M16.854775807S");
    assert_eq!(most.nanoseconds(), -least.nanoseconds());
    assert!(least < most);
    assert_eq!(DurationFormat::STANDARD.read(&most.to_string()), Ok(most));
    assert_eq!(DurationFormat::STANDARD.read(&least.to_string()), Ok(least));
    // The order is the signed length.
    let mut all = [
        DurationFormat::STANDARD.read("PT1S").unwrap(),
        DurationFormat::STANDARD.read("-PT1S").unwrap(),
        DurationFormat::STANDARD.read("PT0S").unwrap(),
        most,
        least,
        DurationFormat::STANDARD.read("-PT0.000000001S").unwrap(),
    ];
    all.sort();
    let sorted: Vec<i64> = all.iter().map(Duration::nanoseconds).collect();
    assert_eq!(
        sorted,
        [-i64::MAX, -1_000_000_000, -1, 0, 1_000_000_000, i64::MAX]
    );
}

#[test]
fn a_duration_converts_to_and_from_the_standard_librarys() {
    use core::time::Duration as Std;
    let std = |nanoseconds: u128| {
        Std::new(
            (nanoseconds / 1_000_000_000) as u64,
            (nanoseconds % 1_000_000_000) as u32,
        )
    };
    let to = |nanoseconds: u128| Duration::try_from(std(nanoseconds));
    assert_eq!(to(0).unwrap().nanoseconds(), 0);
    assert_eq!(to(1_000_000_500).unwrap().nanoseconds(), 1_000_000_500);
    assert_eq!(to(i64::MAX as u128).unwrap().nanoseconds(), i64::MAX);
    assert_eq!(to(i64::MAX as u128 + 1), Err(RangeError::Magnitude));
    assert_eq!(to(u64::MAX as u128), Err(RangeError::Magnitude));
    assert_eq!(Duration::try_from(Std::MAX), Err(RangeError::Magnitude));
    assert_eq!(to(1u128 << 64), Err(RangeError::Magnitude));
    assert_eq!(to((1u128 << 63) - 1).unwrap().nanoseconds(), i64::MAX);
    let from = |nanoseconds: i64| Std::try_from(Duration::from_nanoseconds(nanoseconds).unwrap());
    assert_eq!(from(0), Ok(Std::ZERO));
    assert_eq!(from(1), Ok(Std::from_nanos(1)));
    assert_eq!(from(1_000_000_500), Ok(Std::new(1, 500)));
    assert_eq!(from(i64::MAX), Ok(Std::from_nanos(i64::MAX as u64)));
    assert_eq!(from(-1), Err(RangeError::Negative));
    assert_eq!(from(-i64::MAX), Err(RangeError::Negative));
    // The conversions agree with each other for what both hold.
    let mut random = Random(11);
    for _ in 0..10_000 {
        let count = (random.next() >> 1) as i64;
        let duration = Duration::from_nanoseconds(count).unwrap();
        let std = Std::try_from(duration).unwrap();
        assert_eq!(std.as_nanos(), count as u128);
        assert_eq!(Duration::try_from(std), Ok(duration));
    }
}

#[test]
fn a_period_holds_any_i32_of_months() {
    for months in [0, 1, -1, 11, 12, 13, -12, i32::MAX, i32::MIN, i32::MIN + 1] {
        let period = Period::from_months(months);
        assert_eq!(period.months(), months);
        assert_eq!(
            PeriodFormat::STANDARD.read(&period.to_string()),
            Ok(period),
            "{months}"
        );
    }
    assert_eq!(Period::from_months(i32::MAX).to_string(), "P178956970Y7M");
    assert_eq!(Period::from_months(i32::MIN).to_string(), "-P178956970Y8M");
    assert_eq!(Period::from_months(0).to_string(), "P0M");
    assert_eq!(Period::from_months(12).to_string(), "P1Y");
    assert_eq!(Period::from_months(-13).to_string(), "-P1Y1M");
    assert!(Period::from_months(i32::MIN) < Period::from_months(i32::MAX));
    assert_eq!(
        Period::from_months(5).cmp(&Period::from_months(5)),
        Ordering::Equal
    );
}

/// The text of a value is as the contract writes it, a fraction in the fewest digits.
#[test]
fn a_value_is_written_as_the_contract_writes_it() {
    let table = [
        ("10:15:30.25+05:30", "10:15:30.25+05:30"),
        ("10:15:30.250000000+05:30", "10:15:30.25+05:30"),
        ("10:15:30.000000000Z", "10:15:30Z"),
        ("10:15:30.100000001z", "10:15:30.100000001Z"),
        ("10:15:30+00:00", "10:15:30+00:00"),
        ("10:15:30-00:00", "10:15:30Z"),
        ("10:15:30-00:01", "10:15:30-00:01"),
        ("10:15:30+23:59", "10:15:30+23:59"),
        ("10:15:30.0000005-18:00", "10:15:30.0000005-18:00"),
    ];
    for (text, written) in table {
        assert_eq!(time(text).to_string(), written);
        assert_eq!(
            date_time(&format!("0000-02-29t{text}")).to_string(),
            format!("0000-02-29T{written}")
        );
    }
    let durations = [
        ("PT0S", "PT0S"),
        ("P0D", "PT0S"),
        ("P3W", "PT504H"),
        ("P1DT1H", "PT25H"),
        ("PT90M", "PT1H30M"),
        ("PT3600S", "PT1H"),
        ("PT0.5S", "PT0.5S"),
        ("PT1H0.5S", "PT1H0.5S"),
        ("-PT1.5S", "-PT1.5S"),
        ("PT100H0.000000001S", "PT100H0.000000001S"),
        ("PT1H0M0S", "PT1H"),
    ];
    for (text, written) in durations {
        assert_eq!(
            DurationFormat::STANDARD.read(text).unwrap().to_string(),
            written,
            "{text}"
        );
    }
    let periods = [
        ("P0Y", "P0M"),
        ("P12M", "P1Y"),
        ("P18M", "P1Y6M"),
        ("-P0Y6M", "-P6M"),
    ];
    for (text, written) in periods {
        assert_eq!(
            PeriodFormat::STANDARD.read(text).unwrap().to_string(),
            written,
            "{text}"
        );
    }
    // The longest of each, and no more than the buffer that holds it.
    assert_eq!(
        date_time("9999-12-31T23:59:59.123456789-23:59")
            .to_string()
            .len(),
        35
    );
    assert_eq!(
        Duration::from_nanoseconds(-i64::MAX)
            .unwrap()
            .to_string()
            .len(),
        27
    );
    assert_eq!(Period::from_months(i32::MIN).to_string().len(), 14);
}

/// A width and a precision act on the text as on a `String`.
#[test]
fn a_value_is_padded_as_a_string_is() {
    let date = Date::new(2026, 1, 2).unwrap();
    assert_eq!(format!("{date:>12}"), "  2026-01-02");
    assert_eq!(format!("{date:<12}|"), "2026-01-02  |");
    assert_eq!(format!("{date:^12}|"), " 2026-01-02 |");
    assert_eq!(format!("{date:*>12}"), "**2026-01-02");
    assert_eq!(format!("{date:.4}"), "2026");
    assert_eq!(format!("{date:8.4}|"), "2026    |");
    let value = time("10:00:00Z");
    assert_eq!(format!("{value:>12}"), "   10:00:00Z");
    assert_eq!(format!("{:.5}", date_time("2026-01-02T10:00:00Z")), "2026-");
    let duration = DurationFormat::STANDARD.read("PT1H").unwrap();
    assert_eq!(format!("{duration:>6}|{duration:<6}|"), "  PT1H|PT1H  |");
    let period = Period::from_months(1);
    assert_eq!(format!("{period:03}"), "P1M");
    assert_eq!(format!("{period:>5}"), "  P1M");
}

/// A value of every type is a constant.
#[test]
fn values_are_constants() {
    const DATE: Date = match Date::new(2026, 12, 15) {
        Ok(date) => date,
        Err(_) => panic!("a date that exists"),
    };
    const TIME: OffsetTime = match OffsetTime::new(9, 30, 0, 0, 600, false) {
        Ok(time) => time,
        Err(_) => panic!("a time that exists"),
    };
    const MOMENT: OffsetDateTime = OffsetDateTime::new(DATE, TIME);
    const DURATION: Duration = match Duration::from_nanoseconds(1) {
        Ok(duration) => duration,
        Err(_) => panic!("a duration in range"),
    };
    const PERIOD: Period = Period::from_months(3);
    const ORDER: Ordering = TIME.cmp_utc(&TIME);
    const INSTANT: i128 = MOMENT.epoch_nanoseconds();
    assert_eq!(MOMENT.to_string(), "2026-12-15T09:30:00+10:00");
    assert_eq!(DURATION.nanoseconds(), 1);
    assert_eq!(PERIOD.months(), 3);
    assert_eq!(ORDER, Ordering::Equal);
    assert_eq!(INSTANT, 1_797_291_000_000_000_000);
    assert_eq!(MOMENT.cmp_instant(&MOMENT), Ordering::Equal);
}

/// A value is `Copy`, and a copy is the same value: nothing changes it.
#[test]
fn a_value_is_copied_and_never_changes() {
    let a = date_time("2026-01-01T00:00:00Z");
    let b = a;
    assert_eq!(a, b);
    let t = a.time();
    assert_eq!(t, time("00:00:00Z"));
    assert_eq!(a.date(), Date::new(2026, 1, 1).unwrap());
}
