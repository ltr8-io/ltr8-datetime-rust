//! A read, a refusal and a check allocate nothing, and a write allocates what its sink grows by and
//! nothing else.
//! This test counts the allocations of the process, so it stands alone in its own file, and it is
//! the one place that holds `unsafe`: the allocator of the standard library is wrapped to count.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use ltr8_datetime::{
    Date, DateFormat, DateTimeFormat, Duration, DurationFormat, EpochSecondsFormat, OffsetDateTime,
    OffsetTime, Period, PeriodFormat, TimeFormat,
};
use random::Random;

struct Counting;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is passed on to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

mod random;

#[global_allocator]
static COUNTING: Counting = Counting;

fn count<R>(work: impl FnOnce() -> R) -> (R, usize) {
    let before = ALLOCATIONS.load(Ordering::SeqCst);
    let result = work();
    (result, ALLOCATIONS.load(Ordering::SeqCst) - before)
}

#[test]
fn a_read_a_refusal_and_a_check_allocate_nothing_and_a_write_its_sink_alone() {
    // One test alone: the test harness runs others at once, and they would be counted.
    let long = [b'0'; 1000];
    let texts: [&[u8]; 14] = [
        b"2026-01-01",
        b"2026-02-30",
        b"10:00:00.123456789+10:30",
        b"10:00:60Z",
        b"2026-01-01T10:00:00Z",
        b"2026-01-01T10:00:00.0123456789Z",
        b"PT1H30M",
        b"P1W",
        b"P1Y2M",
        b"-PT2562047H47M16.854775807S",
        b"PT9223372036.854775808S",
        b"\xFF\xFE",
        b"",
        &long,
    ];
    let min = Duration::from_nanoseconds(1).unwrap();
    let format = DurationFormat::builder()
        .max_length(512)
        .min(min)
        .build()
        .unwrap();
    let times = TimeFormat::builder().fraction_digits(3).build().unwrap();
    let (_, allocations) = count(|| {
        for text in texts {
            let _ = DateFormat::STANDARD.read(text);
            let _ = TimeFormat::STANDARD.read(text);
            let _ = DateTimeFormat::STANDARD.read(text);
            let _ = DurationFormat::STANDARD.read(text);
            let _ = PeriodFormat::STANDARD.read(text);
            let _ = DateFormat::STANDARD.is_valid(text);
            let _ = DateFormat::STANDARD.try_read(text);
            let _ = DateFormat::STANDARD.read_str(text);
            let _ = DateFormat::STANDARD.read_value(text, |year, _, _| year);
            let _ = DateTimeFormat::STANDARD.try_read_str(text);
            let _ = DateTimeFormat::STANDARD
                .try_read_value(text, |_, _, _, _, _, _, _, _, unknown| unknown);
            let _ = DurationFormat::STANDARD.read_i64(text);
            let _ = DurationFormat::STANDARD.try_read_value(text, |count| count);
            let _ = PeriodFormat::STANDARD.read_i32(text);
            let _ = PeriodFormat::STANDARD.try_read(text);
            let _ = format.read(text);
            let _ = format.is_valid(text);
            let _ = format.try_read(text);
            let _ = times.read(text);
            let _ = times.try_read(text);
            let _ = EpochSecondsFormat::STANDARD.read(text);
            let _ = EpochSecondsFormat::STANDARD.try_read_str(text);
            let _ = EpochSecondsFormat::STANDARD.read_value(text, |seconds| seconds);
            let _ = EpochSecondsFormat::STANDARD.is_valid(text);
        }
        for text in [
            "1798761600",
            "-0",
            "007",
            "253402300800",
            "1234567890123456789012",
        ] {
            let _ = EpochSecondsFormat::STANDARD.read(text);
            let _ = EpochSecondsFormat::STANDARD.read_str(text);
        }
    });
    assert_eq!(allocations, 0);
    // Every check, of generated values, parts and texts under generated options, allocates
    // nothing, and nor does a write that is refused; what is checked is made before the count.
    let generated = generated();
    let counts = EpochSecondsFormat::builder()
        .max_digits(10)
        .min(-1_000_000_000)
        .build()
        .unwrap();
    let ((checked, admitted), allocations) = count(|| {
        let (mut checked, mut admitted) = (0usize, 0usize);
        let mut nowhere = String::new();
        for (dates, times, moments, spans, periods, d, t, s, p, text) in &generated {
            let (dt, months) = (OffsetDateTime::new(*d, *t), p.months());
            let answers = [
                dates.is_writable(*d),
                dates.is_writable_parts(d.year(), d.month(), d.day()),
                dates.is_writable_parts(d.year() + 5000, d.month(), d.day()),
                times.is_writable(*t),
                times.is_writable_parts(t.hour(), 0, 60, t.nanosecond(), 0, false),
                moments.is_writable(dt),
                moments.is_writable_parts(d.year(), d.month(), 31, 1, 2, 3, 4, 5, false),
                spans.is_writable(*s),
                spans.is_writable_parts(s.nanoseconds()),
                spans.is_writable_parts(i64::MIN),
                periods.is_writable(*p),
                periods.is_writable_parts(months),
                spans.is_writable_str(text),
                periods.is_writable_str(text),
                moments.is_writable_str(text),
                spans.is_valid(text),
                periods.try_read(text).is_some(),
                dates.try_read_str(text).is_some(),
                times.try_read_value(text, |_, _, _, _, _, _| ()).is_some(),
                counts.is_writable(s.nanoseconds() / 1_000_000_000),
                counts.is_writable_str(text),
                counts.is_valid(text),
                counts.try_read(text).is_some(),
            ];
            checked += answers.len();
            admitted += answers.iter().filter(|answer| **answer).count();
            // A refused write appends nothing, so the empty sink never grows.
            if !spans.is_writable(*s) {
                assert!(spans.write(&mut nowhere, *s).is_err());
            }
            if !moments.is_writable(dt) {
                assert!(moments.write(&mut nowhere, dt).is_err());
            }
            if !counts.is_writable(s.nanoseconds()) {
                assert!(counts.write(&mut nowhere, s.nanoseconds()).is_err());
            }
            if !periods.is_writable_str(text) {
                assert!(periods.write_str(&mut nowhere, text).is_err());
            }
        }
        assert!(nowhere.is_empty());
        (checked, admitted)
    });
    assert_eq!(allocations, 0);
    assert_eq!(checked, 23 * 2000);
    // Some of each answer: the figures are those of the generator's seed.
    println!("{checked} checks, {admitted} admitted");
    assert!(
        admitted > checked / 10 && admitted < checked * 9 / 10,
        "{admitted}"
    );
    // A write that is refused, and every check of a write, allocate nothing, and a write into a
    // sink that has room allocates nothing either.
    let moment = DateTimeFormat::STANDARD
        .read("2026-01-01T10:00:00.123456789+10:30")
        .unwrap();
    let day = DurationFormat::STANDARD.read("P1D").unwrap();
    let mut text = String::with_capacity(256);
    let mut octets: Vec<u8> = Vec::with_capacity(256);
    let (_, allocations) = count(|| {
        let _ = times.write(&mut text, moment.time());
        let _ = format.write(&mut text, Duration::from_nanoseconds(0).unwrap());
        let _ = format.write_parts(&mut text, i64::MIN);
        let _ = DateFormat::STANDARD.write_parts(&mut text, 2026, 2, 30);
        let _ = DurationFormat::builder()
            .max_length(3)
            .build()
            .unwrap()
            .write(&mut octets, day);
        let _ = DurationFormat::STANDARD.write_str(&mut text, "PT");
        let _ = times.is_writable(moment.time());
        let _ = format.is_writable_parts(5);
        let _ = DurationFormat::STANDARD.is_writable_str("P1D");
        let _ = EpochSecondsFormat::STANDARD.write(&mut text, i64::MAX);
        let _ = EpochSecondsFormat::STANDARD.is_writable(-1);
        assert!(text.is_empty() && octets.is_empty());
        EpochSecondsFormat::STANDARD
            .write(&mut octets, -1_798_761_600)
            .unwrap();
        DateTimeFormat::STANDARD.write(&mut text, moment).unwrap();
        DateTimeFormat::STANDARD.write(&mut octets, moment).unwrap();
        DurationFormat::STANDARD.write(&mut text, day).unwrap();
        PeriodFormat::STANDARD
            .write_parts(&mut octets, -14)
            .unwrap();
        DateFormat::STANDARD
            .write_str(&mut text, "2026-01-01")
            .unwrap();
    });
    assert_eq!(allocations, 0);
    assert_eq!(text, "2026-01-01T10:00:00.123456789+10:30PT24H2026-01-01");
    assert_eq!(
        octets,
        b"-17987616002026-01-01T10:00:00.123456789+10:30-P1Y2M"
    );
    // A write into a sink with no room allocates what it grows by: once.
    let mut empty = String::new();
    let (_, allocations) = count(|| DateTimeFormat::STANDARD.write(&mut empty, moment).unwrap());
    assert_eq!(allocations, 1);
    assert_eq!(empty.capacity(), empty.len());
    // A value is written to a formatter that holds no allocation, for its own part.
    let value = DateTimeFormat::STANDARD
        .read("2026-01-01T10:00:00.5Z")
        .unwrap();
    let (_, allocations) = count(|| {
        use std::fmt::Write;
        struct Sink(usize);
        impl Write for Sink {
            fn write_str(&mut self, text: &str) -> std::fmt::Result {
                self.0 += text.len();
                Ok(())
            }
        }
        let mut sink = Sink(0);
        write!(sink, "{value}").unwrap();
        write!(sink, "{:>40}", value).unwrap();
        sink.0
    });
    assert_eq!(allocations, 0);
    let counted = count(|| DateFormat::STANDARD.read("2026-01-01").unwrap().to_string());
    assert_eq!(counted.0, "2026-01-01");
    assert!(
        counted.1 >= 1,
        "a `String` is made by the caller, and counted"
    );
}

type Generated = (
    DateFormat,
    TimeFormat,
    DateTimeFormat,
    DurationFormat,
    PeriodFormat,
    Date,
    OffsetTime,
    Duration,
    Period,
    String,
);

/// Formats of options at random, values at random, and a text that is a value's or near one.
fn generated() -> Vec<Generated> {
    let mut random = Random(0xA110_CA7E);
    let mut all = Vec::new();
    while all.len() < 2000 {
        let Ok(d) = Date::new(
            random.below(10_000) as u16 % 5000,
            random.below(12) as u8 + 1,
            random.below(31) as u8 + 1,
        ) else {
            continue;
        };
        let t = OffsetTime::new(
            random.below(24) as u8,
            random.below(60) as u8,
            random.below(60) as u8,
            random.below(1_000_000_000) as u32,
            random.below(2879) as i16 - 1439,
            false,
        )
        .unwrap();
        let Ok(s) = Duration::from_nanoseconds(random.next() as i64 >> random.below(64)) else {
            continue;
        };
        let p = Period::from_months(random.next() as i32 >> random.below(32));
        let digits = random.below(10) as u64;
        let dates = DateFormat::builder().max(d).build().unwrap();
        let times = TimeFormat::builder()
            .fraction_digits(digits)
            .build()
            .unwrap();
        let moments = DateTimeFormat::builder()
            .fraction_digits(digits)
            .min(OffsetDateTime::new(d, t))
            .build()
            .unwrap();
        let spans = DurationFormat::builder()
            .max_length(random.below(30) as u64 + 1)
            .multiple_of(Duration::from_nanoseconds(1_000_000).unwrap())
            .build()
            .unwrap();
        let periods = PeriodFormat::builder()
            .min_length(random.below(8) as u64)
            .max_length(random.below(12) as u64 + 2)
            .build()
            .unwrap_or_default();
        let mut text = String::new();
        match random.below(3) {
            0 => DurationFormat::builder()
                .max_length(512)
                .build()
                .unwrap()
                .write(&mut text, s)
                .unwrap(),
            1 => PeriodFormat::STANDARD.write(&mut text, p).unwrap(),
            _ => {
                DateTimeFormat::STANDARD
                    .write(&mut text, OffsetDateTime::new(d, t))
                    .unwrap();
                text.insert(random.below(text.len()), '\u{1F600}');
            }
        }
        all.push((dates, times, moments, spans, periods, d, t, s, p, text));
    }
    all
}
