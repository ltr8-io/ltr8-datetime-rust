//! A read, a refusal and a judgement allocate nothing, and the library does not need an allocator.
//! This test counts the allocations of the process, so it stands alone in its own file, and it is
//! the one place that holds `unsafe`: the allocator of the standard library is wrapped to count.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use ltr8_datetime::{
    Date, DateParser, Duration, DurationParser, OffsetDateTime, OffsetTime, OffsetTimeParser,
    Period, PeriodParser,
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
fn a_read_a_refusal_and_a_judgement_allocate_nothing() {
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
    let parser = DurationParser::builder()
        .max_length(512)
        .min(min)
        .build()
        .unwrap();
    let times = OffsetTimeParser::builder()
        .fraction_digits(3)
        .build()
        .unwrap();
    let (_, allocations) = count(|| {
        for text in texts {
            let _ = Date::parse(text);
            let _ = OffsetTime::parse(text);
            let _ = OffsetDateTime::parse(text);
            let _ = Duration::parse(text);
            let _ = Period::parse(text);
            let _ = Date::is_valid(text);
            let _ = DateParser::ANY.parse(text);
            let _ = DurationParser::ANY.parse(text);
            let _ = PeriodParser::ANY.parse(text);
            let _ = parser.parse(text);
            let _ = parser.is_valid(text);
            let _ = times.parse(text);
        }
    });
    assert_eq!(allocations, 0);
    // A value is written to a formatter that holds no allocation, for its own part.
    let value = OffsetDateTime::parse("2026-01-01T10:00:00.5Z").unwrap();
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
    let counted = count(|| Date::parse("2026-01-01").unwrap().to_string());
    assert_eq!(counted.0, "2026-01-01");
    assert!(
        counted.1 >= 1,
        "a `String` is made by the caller, and counted"
    );
}
