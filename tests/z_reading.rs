//! The reading of `Z`: what the suite does not state. The suite holds each text read and written
//! under each reading, and these tests hold the surface around it: the plain writers, the format's
//! option, which its reads and its writes follow, a value made from its fields, and a round trip.

use core::cmp::Ordering;

use ltr8_datetime::{
    DateTimeParserError, DateTimeReason, OffsetDateTime, OffsetDateTimeFormat, OffsetTime,
    OffsetTimeFormat, RangeError, ZReading,
};

const BOTH: [ZReading; 2] = [ZReading::Rfc9557, ZReading::Rfc3339];

fn time_format(z_reading: ZReading) -> OffsetTimeFormat {
    OffsetTimeFormat::builder()
        .z_reading(z_reading)
        .build()
        .unwrap()
}

fn date_time_format(z_reading: ZReading) -> OffsetDateTimeFormat {
    OffsetDateTimeFormat::builder()
        .z_reading(z_reading)
        .build()
        .unwrap()
}

/// The text that a format of the reading writes of a value.
trait Written {
    fn text(&self, z_reading: ZReading) -> String;
}

impl Written for OffsetTime {
    fn text(&self, z_reading: ZReading) -> String {
        let mut text = String::new();
        time_format(z_reading).write(&mut text, *self).unwrap();
        // A write of the parts is the same text.
        let mut parts = String::new();
        time_format(z_reading)
            .write_parts(
                &mut parts,
                self.hour(),
                self.minute(),
                self.second(),
                self.nanosecond(),
                self.offset_minutes(),
                self.unknown_offset(),
            )
            .unwrap();
        assert_eq!(parts, text);
        text
    }
}

impl Written for OffsetDateTime {
    fn text(&self, z_reading: ZReading) -> String {
        let mut octets = Vec::new();
        date_time_format(z_reading)
            .write(&mut octets, *self)
            .unwrap();
        String::from_utf8(octets).unwrap()
    }
}

/// Each text of an offset of 0, and whether each reading reads it as the unknown offset.
const ZEROS: [(&str, bool, bool); 4] = [
    // The text, unknown under `Rfc9557`, unknown under `Rfc3339`.
    ("Z", true, false),
    ("z", true, false),
    ("+00:00", false, false),
    ("-00:00", true, true),
];

#[test]
fn a_z_is_read_as_the_reading_says() {
    for (zero, under_9557, under_3339) in ZEROS {
        let text = format!("10:00:00{zero}");
        let date_time = format!("2026-12-15T{text}");
        for (reading, unknown) in [
            (ZReading::Rfc9557, under_9557),
            (ZReading::Rfc3339, under_3339),
        ] {
            let time = time_format(reading).read(&text).unwrap();
            assert_eq!(time.offset_minutes(), 0, "{text} under {reading:?}");
            assert_eq!(time.unknown_offset(), unknown, "{text} under {reading:?}");
            let moment = date_time_format(reading).read(&date_time).unwrap();
            assert_eq!(moment.time(), time, "{date_time} under {reading:?}");
        }
    }
}

#[test]
fn the_default_reading_is_rfc_9557s_and_a_plain_read_is_under_it() {
    assert_eq!(ZReading::default(), ZReading::Rfc9557);
    assert_eq!(OffsetTimeFormat::STANDARD, time_format(ZReading::Rfc9557));
    assert_eq!(
        OffsetDateTimeFormat::STANDARD,
        date_time_format(ZReading::Rfc9557)
    );
    assert_ne!(OffsetTimeFormat::STANDARD, time_format(ZReading::Rfc3339));
    assert_ne!(
        OffsetDateTimeFormat::STANDARD,
        date_time_format(ZReading::Rfc3339)
    );
    let z = OffsetTimeFormat::STANDARD.read("10:00:00Z").unwrap();
    assert!(z.unknown_offset());
    assert_eq!(z, "10:00:00Z".parse().unwrap());
    assert!(
        !OffsetTimeFormat::STANDARD
            .read("10:00:00+00:00")
            .unwrap()
            .unknown_offset()
    );
    assert!(
        OffsetDateTimeFormat::STANDARD
            .read("2026-12-15T10:00:00z")
            .unwrap()
            .time()
            .unknown_offset()
    );
    // A setter called twice keeps the second.
    let twice = OffsetTimeFormat::builder()
        .z_reading(ZReading::Rfc3339)
        .z_reading(ZReading::Rfc9557)
        .build();
    assert_eq!(twice, Ok(OffsetTimeFormat::STANDARD));
}

#[test]
fn z_and_plus_zero_are_two_values_under_the_default() {
    let z = OffsetTimeFormat::STANDARD.read("10:00:00Z").unwrap();
    let plus = OffsetTimeFormat::STANDARD.read("10:00:00+00:00").unwrap();
    let minus = OffsetTimeFormat::STANDARD.read("10:00:00-00:00").unwrap();
    assert_ne!(z, plus);
    assert_eq!(z, minus);
    assert_eq!(z.cmp_utc(&plus), Ordering::Equal);
    let rfc3339 = time_format(ZReading::Rfc3339);
    assert_eq!(rfc3339.read("10:00:00Z").unwrap(), plus);
    assert_ne!(rfc3339.read("10:00:00Z").unwrap(), minus);
}

#[test]
fn the_plain_writer_writes_under_rfc_9557() {
    let table = [
        ("Z", "Z"),
        ("z", "Z"),
        ("+00:00", "+00:00"),
        ("-00:00", "Z"),
        ("+10:30", "+10:30"),
        ("-00:01", "-00:01"),
    ];
    for (read, written) in table {
        let time = OffsetTimeFormat::STANDARD
            .read(&format!("10:00:00.5{read}"))
            .unwrap();
        assert_eq!(time.to_string(), format!("10:00:00.5{written}"));
        assert_eq!(format!("{time}"), time.to_string());
        let moment = OffsetDateTimeFormat::STANDARD
            .read(&format!("2026-12-15T10:00:00{read}"))
            .unwrap();
        assert_eq!(moment.to_string(), format!("2026-12-15T10:00:00{written}"));
        // The plain writer is the writer under `Rfc9557`.
        assert_eq!(time.text(ZReading::Rfc9557).to_string(), time.to_string());
        assert_eq!(
            moment.text(ZReading::Rfc9557).to_string(),
            moment.to_string()
        );
    }
}

#[test]
fn a_writer_writes_under_either_reading() {
    // The unknown offset, then a known 0, and what each reading writes.
    let unknown = OffsetTime::new(10, 0, 0, 0, 0, true).unwrap();
    let known = OffsetTime::new(10, 0, 0, 0, 0, false).unwrap();
    assert_eq!(unknown.text(ZReading::Rfc9557).to_string(), "10:00:00Z");
    assert_eq!(
        unknown.text(ZReading::Rfc3339).to_string(),
        "10:00:00-00:00"
    );
    assert_eq!(known.text(ZReading::Rfc9557).to_string(), "10:00:00+00:00");
    assert_eq!(known.text(ZReading::Rfc3339).to_string(), "10:00:00Z");
    let date = OffsetDateTimeFormat::STANDARD
        .read("2026-12-15T00:00:00Z")
        .unwrap()
        .date();
    let unknown = OffsetDateTime::new(date, unknown);
    let known = OffsetDateTime::new(date, known);
    assert_eq!(
        unknown.text(ZReading::Rfc9557).to_string(),
        "2026-12-15T10:00:00Z"
    );
    assert_eq!(
        unknown.text(ZReading::Rfc3339).to_string(),
        "2026-12-15T10:00:00-00:00"
    );
    assert_eq!(
        known.text(ZReading::Rfc9557).to_string(),
        "2026-12-15T10:00:00+00:00"
    );
    assert_eq!(
        known.text(ZReading::Rfc3339).to_string(),
        "2026-12-15T10:00:00Z"
    );
    // Every other offset is written the same under both.
    for offset in [60, -60, 1, -1, 1439, -1439] {
        let time = OffsetTime::new(10, 0, 0, 0, offset, false).unwrap();
        assert_eq!(
            time.text(ZReading::Rfc9557).to_string(),
            time.text(ZReading::Rfc3339).to_string()
        );
    }
}

#[test]
fn a_displayed_value_pads_as_a_string_does() {
    let time = OffsetTime::new(1, 2, 3, 0, 0, true).unwrap();
    let text = time.text(ZReading::Rfc9557);
    assert_eq!(format!("{time:>20}"), format!("{text:>20}"));
    assert_eq!(format!("{time:.4}"), text[..4]);
    let moment = OffsetDateTime::new(
        OffsetDateTimeFormat::STANDARD
            .read("2026-12-15T00:00:00Z")
            .unwrap()
            .date(),
        time,
    );
    assert_eq!(
        format!("{moment:<30}|"),
        format!("{:<30}|", moment.text(ZReading::Rfc9557))
    );
}

#[test]
fn a_text_read_and_written_under_one_reading_keeps_its_meaning() {
    for reading in BOTH {
        for (zero, ..) in ZEROS {
            for text in [
                format!("23:59:59.25{zero}"),
                format!("2026-12-15T00:00:00{zero}"),
            ] {
                if text.contains('T') {
                    let format = date_time_format(reading);
                    let value = format.read(&text).unwrap();
                    let written = value.text(reading).to_string();
                    assert_eq!(format.read(&written), Ok(value), "{text} under {reading:?}");
                    // Written again, it is the same text.
                    let again = format.read(&written).unwrap();
                    assert_eq!(again.text(reading).to_string(), written);
                } else {
                    let format = time_format(reading);
                    let value = format.read(&text).unwrap();
                    let written = value.text(reading).to_string();
                    assert_eq!(format.read(&written), Ok(value), "{text} under {reading:?}");
                    let again = format.read(&written).unwrap();
                    assert_eq!(again.text(reading).to_string(), written);
                }
            }
        }
    }
    // A text read under one reading and written under the other says another thing.
    let value = time_format(ZReading::Rfc3339).read("10:00:00Z").unwrap();
    assert_eq!(value.text(ZReading::Rfc9557).to_string(), "10:00:00+00:00");
    let value = time_format(ZReading::Rfc9557).read("10:00:00Z").unwrap();
    assert_eq!(value.text(ZReading::Rfc3339).to_string(), "10:00:00-00:00");
}

/// A value made from its fields holds the caller's choice of the 0, which no default settles.
#[test]
fn a_value_made_from_fields_holds_the_callers_choice_of_the_zero() {
    let known = OffsetTime::new(10, 0, 0, 0, 0, false).unwrap();
    let unknown = OffsetTime::new(10, 0, 0, 0, 0, true).unwrap();
    assert!(!known.unknown_offset());
    assert!(unknown.unknown_offset());
    assert_ne!(known, unknown);
    assert_eq!(
        known,
        OffsetTimeFormat::STANDARD.read("10:00:00+00:00").unwrap()
    );
    assert_eq!(
        unknown,
        OffsetTimeFormat::STANDARD.read("10:00:00Z").unwrap()
    );
    // An offset other than 0 is known, and cannot be the unknown offset.
    assert_eq!(
        OffsetTime::new(10, 0, 0, 0, 60, true),
        Err(RangeError::UnknownOffset)
    );
    assert!(
        !OffsetTime::new(10, 0, 0, 0, 60, false)
            .unwrap()
            .unknown_offset()
    );
}

#[test]
fn no_reading_changes_a_refusal_or_a_bound() {
    for text in [
        "10:00:00",
        "10:00:00Zx",
        "10:00:60Z",
        "25:00:00Z",
        "10:00:00+24:00",
        "10:00:00-00:60",
        "10:00:00.1234567890Z",
        "",
    ] {
        assert_eq!(
            time_format(ZReading::Rfc9557).read(text),
            time_format(ZReading::Rfc3339).read(text),
            "{text:?}"
        );
        assert!(
            time_format(ZReading::Rfc9557).read(text).is_err(),
            "{text:?}"
        );
    }
    assert!(matches!(
        date_time_format(ZReading::Rfc3339).read("2026-12-15T10:00:00"),
        Err(DateTimeParserError::Syntax {
            reason: DateTimeReason::End,
            index: 19,
            ..
        })
    ));
    // The bounds are of the instant and the time of day, whichever the offset is.
    let bound = OffsetTimeFormat::STANDARD.read("10:00:00+00:00").unwrap();
    for reading in BOTH {
        let format = OffsetTimeFormat::builder()
            .z_reading(reading)
            .min(bound)
            .max(bound)
            .build()
            .unwrap();
        for text in [
            "10:00:00Z",
            "10:00:00+00:00",
            "10:00:00-00:00",
            "11:00:00+01:00",
        ] {
            assert!(format.is_valid(text), "{text} under {reading:?}");
        }
        assert!(!format.is_valid("10:00:01Z"));
    }
    // A set of options that make no format makes none under either reading.
    for reading in BOTH {
        assert_eq!(
            OffsetTimeFormat::builder()
                .z_reading(reading)
                .fraction_digits(10)
                .build()
                .unwrap_err()
                .to_string(),
            "fraction_digits is above 9"
        );
    }
}

#[test]
fn a_format_with_a_reading_is_a_static() {
    static FIRST: OffsetDateTimeFormat = match OffsetDateTimeFormat::builder()
        .z_reading(ZReading::Rfc3339)
        .build()
    {
        Ok(format) => format,
        Err(_) => panic!("a format of one option"),
    };
    assert!(
        !FIRST
            .read("2026-12-15T10:00:00Z")
            .unwrap()
            .time()
            .unknown_offset()
    );
}
