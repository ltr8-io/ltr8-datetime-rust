//! A caller that binds a field's type to one read and one write of a configured format, as a
//! schema's serializer does: the facets of a type make one format, and each type the field may be
//! is bound to a read of the shape `(&str) -> Result<V, E>` and a write of the shape
//! `(&mut String, &V) -> Result<(), E>`, found by the type and by no name. A caller's own type is
//! bound through the read of a value function and the write of parts. It uses the public surface
//! alone.

use ltr8_datetime::{
    BuildError, Date, DateFormat, DateTimeParserError, Duration, DurationFormat,
    EpochSecondsFormat, OffsetDateTime, OffsetDateTimeFormat, OffsetTime, OffsetTimeFormat, Period,
    PeriodFormat, SpanParserError, ZReading,
};

/// The facets a schema gives a type of this library, as a serializer holds them.
#[derive(Clone, Copy, Default)]
struct Facets {
    rfc3339: bool,
    fraction_digits: Option<u64>,
    max_length: Option<u64>,
}

/// A caller's error, made at the call from the library's and the text the caller gave.
#[derive(Debug, PartialEq)]
struct FieldError {
    text: Option<String>,
    error: Refused,
}

#[derive(Debug, PartialEq)]
enum Refused {
    DateTime(DateTimeParserError),
    Span(SpanParserError),
}

impl From<DateTimeParserError> for Refused {
    fn from(error: DateTimeParserError) -> Self {
        Refused::DateTime(error)
    }
}

impl From<SpanParserError> for Refused {
    fn from(error: SpanParserError) -> Self {
        Refused::Span(error)
    }
}

type Read<V> = Box<dyn Fn(&str) -> Result<V, FieldError>>;
type Write<V> = Box<dyn Fn(&mut String, &V) -> Result<(), FieldError>>;

/// A field's read and write of one type.
struct Binding<V> {
    read: Read<V>,
    write: Write<V>,
}

/// The read and the write of a format, bound with the caller's error: the read's holds the text.
fn bind<V: 'static, E: Into<Refused> + 'static>(
    read: impl Fn(&str) -> Result<V, E> + 'static,
    write: impl Fn(&mut String, &V) -> Result<(), E> + 'static,
) -> Binding<V> {
    Binding {
        read: Box::new(move |text| {
            read(text).map_err(|error| FieldError {
                text: Some(text.to_owned()),
                error: error.into(),
            })
        }),
        write: Box::new(move |sink, value| {
            write(sink, value).map_err(|error| FieldError {
                text: None,
                error: error.into(),
            })
        }),
    }
}

/// What a field's type is bound by: the one read and the one write of a format for that type.
trait Bound: Sized + 'static {
    fn bind(facets: Facets) -> Result<Binding<Self>, BuildError>;
}

fn reading(facets: Facets) -> ZReading {
    if facets.rfc3339 {
        ZReading::Rfc3339
    } else {
        ZReading::Rfc9557
    }
}

impl Bound for Date {
    fn bind(_: Facets) -> Result<Binding<Self>, BuildError> {
        let format = DateFormat::builder().build()?;
        Ok(bind(
            move |text| format.read(text),
            move |sink, value| format.write(sink, *value),
        ))
    }
}

impl Bound for OffsetTime {
    fn bind(facets: Facets) -> Result<Binding<Self>, BuildError> {
        let mut builder = OffsetTimeFormat::builder().z_reading(reading(facets));
        if let Some(digits) = facets.fraction_digits {
            builder = builder.fraction_digits(digits);
        }
        let format = builder.build()?;
        Ok(bind(
            move |text| format.read(text),
            move |sink, value| format.write(sink, *value),
        ))
    }
}

impl Bound for OffsetDateTime {
    fn bind(facets: Facets) -> Result<Binding<Self>, BuildError> {
        let mut builder = OffsetDateTimeFormat::builder().z_reading(reading(facets));
        if let Some(digits) = facets.fraction_digits {
            builder = builder.fraction_digits(digits);
        }
        let format = builder.build()?;
        Ok(bind(
            move |text| format.read(text),
            move |sink, value| format.write(sink, *value),
        ))
    }
}

fn durations(facets: Facets) -> Result<DurationFormat, BuildError> {
    let mut builder = DurationFormat::builder();
    if let Some(digits) = facets.fraction_digits {
        builder = builder.fraction_digits(digits);
    }
    if let Some(max) = facets.max_length {
        builder = builder.max_length(max);
    }
    builder.build()
}

impl Bound for Duration {
    fn bind(facets: Facets) -> Result<Binding<Self>, BuildError> {
        let format = durations(facets)?;
        Ok(bind(
            move |text| format.read(text),
            move |sink, value| format.write(sink, *value),
        ))
    }
}

/// A duration held as the host's count of nanoseconds: the narrower read, and the write of parts.
impl Bound for i64 {
    fn bind(facets: Facets) -> Result<Binding<Self>, BuildError> {
        let format = durations(facets)?;
        Ok(bind(
            move |text| format.read_i64(text),
            move |sink, count| format.write_parts(sink, *count),
        ))
    }
}

impl Bound for Period {
    fn bind(facets: Facets) -> Result<Binding<Self>, BuildError> {
        let mut builder = PeriodFormat::builder();
        if let Some(max) = facets.max_length {
            builder = builder.max_length(max);
        }
        let format = builder.build()?;
        Ok(bind(
            move |text| format.read(text),
            move |sink, value| format.write(sink, *value),
        ))
    }
}

/// A date-time held as its text: the read of the text as given, and its write.
impl Bound for String {
    fn bind(facets: Facets) -> Result<Binding<Self>, BuildError> {
        let format = OffsetDateTimeFormat::builder()
            .z_reading(reading(facets))
            .build()?;
        Ok(bind(
            move |text| format.read_str(text).map(str::to_owned),
            move |sink, text: &String| format.write_str(sink, text),
        ))
    }
}

/// A caller's own type of a civil date, bound by the parts.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Civil {
    year: u16,
    month: u8,
    day: u8,
}

impl Bound for Civil {
    fn bind(_: Facets) -> Result<Binding<Self>, BuildError> {
        let format = DateFormat::STANDARD;
        Ok(bind(
            move |text| format.read_value(text, |year, month, day| Civil { year, month, day }),
            move |sink, civil: &Civil| format.write_parts(sink, civil.year, civil.month, civil.day),
        ))
    }
}

/// A caller's own type of an instant, a count of seconds, bound by the value function.
#[derive(Debug, Clone, Copy, PartialEq)]
struct UnixTime(i64);

impl Bound for UnixTime {
    fn bind(facets: Facets) -> Result<Binding<Self>, BuildError> {
        let mut builder = EpochSecondsFormat::builder();
        if let Some(max) = facets.max_length {
            builder = builder.max_length(max);
        }
        let format = builder.build()?;
        Ok(bind(
            move |text| format.read_value(text, UnixTime),
            move |sink, time: &UnixTime| format.write(sink, time.0),
        ))
    }
}

/// Reads the text by the type's binding, writes the value back by it, and answers both.
fn round<V: Bound>(facets: Facets, text: &str) -> Result<(V, String), FieldError> {
    let binding = V::bind(facets).expect("facets that make a format");
    let value = (binding.read)(text)?;
    let mut written = String::new();
    (binding.write)(&mut written, &value)?;
    Ok((value, written))
}

#[test]
fn each_type_is_bound_by_its_one_read_and_write() {
    let plain = Facets::default();
    let first = Facets {
        rfc3339: true,
        ..Facets::default()
    };
    assert_eq!(
        round::<Date>(plain, "2026-02-28").map(|(_, text)| text),
        Ok("2026-02-28".to_owned())
    );
    assert_eq!(
        round::<OffsetTime>(first, "10:00:00.50z").map(|(_, text)| text),
        Ok("10:00:00.5Z".to_owned())
    );
    assert_eq!(
        round::<OffsetDateTime>(plain, "2026-12-15T09:30:00-00:00").map(|(_, text)| text),
        Ok("2026-12-15T09:30:00Z".to_owned())
    );
    assert_eq!(
        round::<Duration>(plain, "P1DT30M").map(|(_, text)| text),
        Ok("PT24H30M".to_owned())
    );
    assert_eq!(
        round::<i64>(plain, "-PT1.5S"),
        Ok((-1_500_000_000, "-PT1.5S".to_owned()))
    );
    assert_eq!(
        round::<Period>(plain, "P18M").map(|(_, text)| text),
        Ok("P1Y6M".to_owned())
    );
    assert_eq!(
        round::<String>(first, "2026-12-15t09:30:00.50z"),
        Ok((
            "2026-12-15t09:30:00.50z".to_owned(),
            "2026-12-15t09:30:00.50z".to_owned()
        ))
    );
    assert_eq!(
        round::<UnixTime>(plain, "-0"),
        Ok((UnixTime(0), "0".to_owned()))
    );
    assert_eq!(
        round::<Civil>(plain, "0000-02-29"),
        Ok((
            Civil {
                year: 0,
                month: 2,
                day: 29
            },
            "0000-02-29".to_owned()
        ))
    );
}

#[test]
fn a_refusal_is_the_callers_own_error_holding_its_text() {
    let whole = Facets {
        fraction_digits: Some(0),
        ..Facets::default()
    };
    let refused = round::<OffsetTime>(whole, "10:00:00.5Z").unwrap_err();
    assert_eq!(refused.text.as_deref(), Some("10:00:00.5Z"));
    assert!(matches!(
        refused.error,
        Refused::DateTime(DateTimeParserError::FractionDigits { bound: 0, .. })
    ));
    // A write is held to the same facets, and its error holds no text.
    let short = Facets {
        max_length: Some(3),
        ..Facets::default()
    };
    let refused = round::<i64>(short, "P1D").unwrap_err();
    assert_eq!(refused.text, None);
    assert!(matches!(
        refused.error,
        Refused::Span(SpanParserError::Length {
            count: 5,
            bound: 3,
            ..
        })
    ));
    let binding = Civil::bind(Facets::default()).unwrap();
    let mut sink = String::new();
    let refused = (binding.write)(
        &mut sink,
        &Civil {
            year: 2026,
            month: 2,
            day: 30,
        },
    )
    .unwrap_err();
    assert!(matches!(
        refused.error,
        Refused::DateTime(DateTimeParserError::Unwritable { .. })
    ));
    assert_eq!(sink, "");
    let refused = round::<UnixTime>(short, "1798761600").unwrap_err();
    assert_eq!(refused.text.as_deref(), Some("1798761600"));
    assert!(matches!(
        refused.error,
        Refused::DateTime(DateTimeParserError::Length {
            count: 10,
            bound: 3,
            ..
        })
    ));
    // Facets that make no format are the caller's to report.
    let none = Facets {
        fraction_digits: Some(10),
        ..Facets::default()
    };
    assert!(OffsetTime::bind(none).is_err());
}
