//! A read, a refusal and a check allocate nothing, and a write allocates what its sink grows by and
//! nothing else.
//! This test counts the allocations of the process, so it stands alone in its own file, and it is
//! the one place that holds `unsafe`: the allocator of the standard library is wrapped to count.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use ltr8_datetime::{
    DateFormat, Duration, DurationFormat, EpochSecondsFormat, OffsetDateTimeFormat,
    OffsetTimeFormat, PeriodFormat,
};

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
    let times = OffsetTimeFormat::builder()
        .fraction_digits(3)
        .build()
        .unwrap();
    let (_, allocations) = count(|| {
        for text in texts {
            let _ = DateFormat::STANDARD.read(text);
            let _ = OffsetTimeFormat::STANDARD.read(text);
            let _ = OffsetDateTimeFormat::STANDARD.read(text);
            let _ = DurationFormat::STANDARD.read(text);
            let _ = PeriodFormat::STANDARD.read(text);
            let _ = DateFormat::STANDARD.is_valid(text);
            let _ = DateFormat::STANDARD.try_read(text);
            let _ = DateFormat::STANDARD.read_str(text);
            let _ = DateFormat::STANDARD.read_value(text, |year, _, _| year);
            let _ = OffsetDateTimeFormat::STANDARD.try_read_str(text);
            let _ = OffsetDateTimeFormat::STANDARD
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
    // A write that is refused, and every check of a write, allocate nothing, and a write into a
    // sink that has room allocates nothing either.
    let moment = OffsetDateTimeFormat::STANDARD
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
        OffsetDateTimeFormat::STANDARD
            .write(&mut text, moment)
            .unwrap();
        OffsetDateTimeFormat::STANDARD
            .write(&mut octets, moment)
            .unwrap();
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
    let (_, allocations) = count(|| {
        OffsetDateTimeFormat::STANDARD
            .write(&mut empty, moment)
            .unwrap()
    });
    assert_eq!(allocations, 1);
    assert_eq!(empty.capacity(), empty.len());
    // A value is written to a formatter that holds no allocation, for its own part.
    let value = OffsetDateTimeFormat::STANDARD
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
