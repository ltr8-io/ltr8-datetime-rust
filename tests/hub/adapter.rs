//! What ltr8-datetime states to the shared reader of case format version 3: its six formats, how
//! each is made from a case's options, every entry point of each, its values both ways, its
//! refusals, and the figures of a run of the hub's suite. This is the one file of the suite's
//! reader that names the library.

use std::str::FromStr;

use ltr8_datetime::{
    BuildError, Constraint, Date, DateFormat, DateTimeBound, DateTimeFormat, DateTimeParserError,
    DateTimeReason, Duration, DurationFormat, EpochSecondsFormat, Limit, OffsetDateTime,
    OffsetTime, Period, PeriodFormat, RangeError, SpanBound, SpanParserError, SpanReason,
    TimeFormat, ZReading,
};
use serde_json::{Value, json};

#[path = "counts.rs"]
mod counts;

use crate::asks;
use crate::reader::adapter::{
    Adapter, Handed, Kind, Listing, Made, MadeRefusal, Member, Options, Pin, PortError, Refusal,
    Said, Section, Unstated, WriteEntry, WriteText, any_shape, boolean_shape, integer_shape,
    text_shape,
};
use crate::reader::json::Json;
use crate::reader::judge::{Asks, Format};

// Each format's `STANDARD` is a `const` item, which these compile only where it is.
const _: DateFormat = DateFormat::STANDARD;
const _: TimeFormat = TimeFormat::STANDARD;
const _: DateTimeFormat = DateTimeFormat::STANDARD;
const _: DurationFormat = DurationFormat::STANDARD;
const _: PeriodFormat = PeriodFormat::STANDARD;
const _: EpochSecondsFormat = EpochSecondsFormat::STANDARD;

/// The adapter of the port.
pub fn adapter() -> Adapter {
    Adapter {
        hub: "ltr8-datetime",
        source: &["src"],
        crate_name: "ltr8_datetime",
        variable: "LTR8_HUB_DATETIME",
        pin: Pin {
            script: "scripts/fetch-references.sh",
            name: "HUB_PIN",
        },
        formats: vec![
            date(),
            time(),
            date_time(),
            duration(),
            period(),
            epoch_seconds(),
        ],
        declared: vec![
            (
                "lone_surrogates",
                "a Rust string is UTF-8, which holds no lone surrogate",
            ),
            ("YEAR", "its Date holds the years 0000 to 9999 alone"),
            (
                "MAGNITUDE",
                "its Duration is an i64 of nanoseconds, which holds no more than 2^63 - 1",
            ),
            ("MONTHS_RANGE", "its Period is an i32 of months"),
            (
                "FRACTION",
                "its count of seconds to be written is an i64, which holds no fraction",
            ),
        ],
        own: vec![
            ("epoch_seconds", |case| case.format == "epoch-seconds"),
            ("max_digits", |case| case.option("max_digits").is_some()),
        ],
        sections: vec![
            (
                "The formats",
                Section::Nothing(
                    "its table names the six formats and the fields of `accepted`, which the \
                     reader holds through the listing and each value it compares",
                ),
            ),
            (
                "A count of seconds",
                Section::Asked(&[
                    ("epoch-seconds: read again", 290),
                    (
                        "epoch-seconds: read(a range of a str within the hub's surroundings 1)",
                        1859,
                    ),
                ]),
            ),
            (
                "The reading of `Z`",
                Section::Nothing(
                    "its tables state how `Z` is read and written under each `z_reading`, which \
                     the cases of choice-z-reading state as their answers",
                ),
            ),
            (
                "The length of a text",
                Section::Nothing(
                    "its table states again the default of max_length that the table of the \
                     ceilings states, which the reader reads",
                ),
            ),
            (
                "The reasons a text is refused for",
                Section::Nothing(
                    "its tables are read as tables of names and held to the listing both ways; \
                     its order of judgement and its indexes are the cases' answers",
                ),
            ),
            (
                "The options",
                Section::Nothing(
                    "its table is read as a table of names and held to the listing both ways",
                ),
            ),
            (
                "The library's choices",
                Section::Nothing(
                    "it names the choice each family of choice- rests on, whose cases are judged \
                     as every case is",
                ),
            ),
            (
                "The choices",
                Section::Nothing(
                    "its table names the cases that rest on a choice outside the families of \
                     choice-, each judged by its stated answer as every case is",
                ),
            ),
            (
                "Disputed cases",
                Section::Nothing(
                    "it names the directory of the cases a port disputes, of which there are \
                     none, and which is no part of the suite",
                ),
            ),
            (
                "The tools",
                Section::Nothing("it states how the hub writes and checks its suite"),
            ),
        ],
        differences: vec![],
        counts: counts::COUNTS,
        untabled: vec![],
        uncased: vec![],
        set_aside: vec![],
        debug_by_hand: vec![],
        debug_in_macro: vec![],
        port_tests: vec![],
        value_members: vec![
            (
                "Date",
                &[
                    ("new", Member::Asked),
                    ("year", Member::Asked),
                    ("month", Member::Asked),
                    ("day", Member::Asked),
                ],
            ),
            (
                "OffsetTime",
                &[
                    ("new", Member::Asked),
                    ("hour", Member::Asked),
                    ("minute", Member::Asked),
                    ("second", Member::Asked),
                    ("nanosecond", Member::Asked),
                    ("offset_minutes", Member::Asked),
                    ("unknown_offset", Member::Asked),
                    (
                        "cmp_utc",
                        Member::Unasked(
                            "an order of two values, which no case states; tests/value.rs and \
                             tests/z_reading.rs hold it",
                        ),
                    ),
                ],
            ),
            (
                "OffsetDateTime",
                &[
                    ("new", Member::Asked),
                    ("date", Member::Asked),
                    ("time", Member::Asked),
                    ("from_epoch_seconds", Member::Asked),
                    (
                        "epoch_nanoseconds",
                        Member::Unasked(
                            "the instant as one count, which no case states; tests/value.rs and \
                             tests/epoch_seconds.rs hold it",
                        ),
                    ),
                    (
                        "cmp_instant",
                        Member::Unasked(
                            "an order of two values, which no case states; tests/value.rs holds it",
                        ),
                    ),
                ],
            ),
            (
                "Duration",
                &[
                    ("from_nanoseconds", Member::Asked),
                    ("nanoseconds", Member::Asked),
                ],
            ),
            (
                "Period",
                &[("from_months", Member::Asked), ("months", Member::Asked)],
            ),
        ],
    }
}

fn date_time_reason(reason: DateTimeReason) -> &'static str {
    match reason {
        DateTimeReason::Digit => "DIGIT",
        DateTimeReason::Separator => "SEPARATOR",
        DateTimeReason::Offset => "OFFSET",
        DateTimeReason::End => "END",
        DateTimeReason::Trailing => "TRAILING",
        DateTimeReason::Month => "MONTH",
        DateTimeReason::Day => "DAY",
        DateTimeReason::Hour => "HOUR",
        DateTimeReason::Minute => "MINUTE",
        DateTimeReason::Second => "SECOND",
        DateTimeReason::LeapSecond => "LEAP_SECOND",
        DateTimeReason::OffsetHour => "OFFSET_HOUR",
        DateTimeReason::OffsetMinute => "OFFSET_MINUTE",
        _ => "a reason this adapter does not know",
    }
}

fn span_reason(reason: SpanReason) -> &'static str {
    match reason {
        SpanReason::Digit => "DIGIT",
        SpanReason::Designator => "DESIGNATOR",
        SpanReason::Component => "COMPONENT",
        SpanReason::Order => "ORDER",
        SpanReason::End => "END",
        SpanReason::Trailing => "TRAILING",
        SpanReason::Empty => "EMPTY",
        _ => "a reason this adapter does not know",
    }
}

fn constraint_name(constraint: Constraint) -> &'static str {
    match constraint {
        Constraint::MinLength => "min_length",
        Constraint::MaxLength => "max_length",
        Constraint::Min => "min",
        Constraint::ExclusiveMin => "exclusive_min",
        Constraint::Max => "max",
        Constraint::ExclusiveMax => "exclusive_max",
        Constraint::MultipleOf => "multiple_of",
        _ => "a constraint this adapter does not know",
    }
}

fn limit_name(limit: Limit) -> &'static str {
    match limit {
        Limit::FractionLength => "FRACTION_LENGTH",
        Limit::Magnitude => "MAGNITUDE",
        Limit::MonthsRange => "MONTHS_RANGE",
        _ => "a limit this adapter does not know",
    }
}

fn range_name(reason: RangeError) -> &'static str {
    match reason {
        RangeError::Year => "YEAR",
        RangeError::Month => "MONTH",
        RangeError::Day => "DAY",
        RangeError::Hour => "HOUR",
        RangeError::Minute => "MINUTE",
        RangeError::Second => "SECOND",
        RangeError::Nanosecond => "NANOSECOND",
        RangeError::OffsetMinutes => "OFFSET_MINUTES",
        RangeError::UnknownOffset => "UNKNOWN_OFFSET",
        RangeError::Magnitude => "MAGNITUDE",
        RangeError::Negative => "NEGATIVE",
        _ => "a reason this adapter does not know",
    }
}

/// A text of a value as the hub states a bound: the format's own spelling, of no option.
fn spelt(write: impl FnOnce(&mut String) -> bool) -> Json {
    let mut text = String::new();
    if write(&mut text) {
        Value::String(text)
    } else {
        Value::String("a bound no format of no option writes".into())
    }
}

fn date_time_bound(bound: DateTimeBound) -> Json {
    match bound {
        DateTimeBound::Date(v) => spelt(|s| DateFormat::STANDARD.write(s, v).is_ok()),
        DateTimeBound::Time(v) => spelt(|s| TimeFormat::STANDARD.write(s, v).is_ok()),
        DateTimeBound::DateTime(v) => spelt(|s| DateTimeFormat::STANDARD.write(s, v).is_ok()),
        DateTimeBound::EpochSeconds(v) => json!(v),
        _ => Value::Null,
    }
}

fn span_bound(bound: SpanBound) -> Json {
    match bound {
        SpanBound::Duration(v) => spelt(|s| widest_duration().write(s, v).is_ok()),
        SpanBound::Period(v) => spelt(|s| widest_period().write(s, v).is_ok()),
        _ => Value::Null,
    }
}

impl PortError for DateTimeParserError {
    fn said(&self) -> Said {
        match *self {
            DateTimeParserError::Syntax { reason, index, .. } => {
                Said::new(Kind::Syntax, date_time_reason(reason)).index(index)
            }
            DateTimeParserError::Length {
                constraint,
                count,
                bound,
                ..
            } => Said::new(Kind::Constraint, constraint_name(constraint))
                .count(Some(count))
                .bound(json!(bound)),
            DateTimeParserError::Bound {
                constraint, bound, ..
            } => Said::new(Kind::Constraint, constraint_name(constraint))
                .bound(date_time_bound(bound)),
            DateTimeParserError::FractionDigits { bound, .. } => {
                Said::new(Kind::Constraint, "fraction_digits").bound(json!(bound))
            }
            DateTimeParserError::Limit {
                limit,
                bound,
                index,
                ..
            } => Said::new(Kind::Limit, limit_name(limit))
                .index(index)
                .bound(json!(bound)),
            DateTimeParserError::Unwritable { reason, .. } => {
                Said::new(Kind::Unwritable, range_name(reason))
            }
            _ => Said::new(Kind::Syntax, "a refusal this adapter does not know"),
        }
    }
}

impl PortError for SpanParserError {
    fn said(&self) -> Said {
        match *self {
            SpanParserError::Syntax { reason, index, .. } => {
                Said::new(Kind::Syntax, span_reason(reason)).index(index)
            }
            SpanParserError::Length {
                constraint,
                count,
                bound,
                ..
            } => Said::new(Kind::Constraint, constraint_name(constraint))
                .count(Some(count))
                .bound(json!(bound)),
            SpanParserError::Bound {
                constraint, bound, ..
            } => {
                let said = Said::new(Kind::Constraint, constraint_name(constraint))
                    .bound(span_bound(bound));
                // The bound as the refusal's Debug holds it, a figure of the refusal's own.
                match bound {
                    SpanBound::Duration(v) => said.spelling("nanoseconds", json!(v.nanoseconds())),
                    SpanBound::Period(v) => said.spelling("months", json!(v.months())),
                    _ => said,
                }
            }
            SpanParserError::FractionDigits { bound, .. } => {
                Said::new(Kind::Constraint, "fraction_digits").bound(json!(bound))
            }
            SpanParserError::Limit {
                limit,
                bound,
                index,
                ..
            } => Said::new(Kind::Limit, limit_name(limit))
                .index(index)
                .bound(json!(bound)),
            SpanParserError::Unwritable { reason, .. } => {
                Said::new(Kind::Unwritable, range_name(reason))
            }
            _ => Said::new(Kind::Syntax, "a refusal this adapter does not know"),
        }
    }
}

/// The refusals of a format of either error type, each variant with its kind.
fn refusals(type_name: &'static str) -> Vec<Refusal> {
    let row = |kind, variant| Refusal {
        kind,
        type_name,
        variant,
        names: &[],
        stands: false,
    };
    vec![
        row(Kind::Syntax, "Syntax"),
        row(Kind::Constraint, "Length"),
        row(Kind::Constraint, "Bound"),
        row(Kind::Constraint, "FractionDigits"),
        row(Kind::Limit, "Limit"),
        row(Kind::Unwritable, "Unwritable"),
    ]
}

/// The options of a case as the library takes them.
#[derive(Debug, Default, Clone)]
struct Opts {
    min_length: Option<u64>,
    max_length: Option<u64>,
    fraction_digits: Option<u64>,
    max_digits: Option<u64>,
    allow_leading_zeros: Option<bool>,
    z_reading: Option<ZReading>,
    min: Option<Json>,
    exclusive_min: Option<Json>,
    max: Option<Json>,
    exclusive_max: Option<Json>,
    multiple_of: Option<Json>,
}

const UNSTATED: Unstated = Unstated::BelowZero { ty: "u64" };

/// The options read, or none where one is below 0, which no `u64` of the library's holds.
fn opts(options: Option<&Options>) -> Option<Opts> {
    let mut out = Opts::default();
    for (name, value) in options.into_iter().flatten() {
        let count = || -> Option<Option<u64>> {
            let n = value
                .as_i64()
                .unwrap_or_else(|| panic!("{name} is {value}, no integer"));
            u64::try_from(n).ok().map(Some)
        };
        match name.as_str() {
            "min_length" => out.min_length = count()?,
            "max_length" => out.max_length = count()?,
            "fraction_digits" => out.fraction_digits = count()?,
            "max_digits" => out.max_digits = count()?,
            "allow_leading_zeros" => out.allow_leading_zeros = value.as_bool(),
            "z_reading" => {
                out.z_reading = Some(match value.as_str() {
                    Some("rfc9557") => ZReading::Rfc9557,
                    Some("rfc3339") => ZReading::Rfc3339,
                    _ => panic!("z_reading is {value}, which is none of the two"),
                })
            }
            "min" => out.min = Some(value.clone()),
            "exclusive_min" => out.exclusive_min = Some(value.clone()),
            "max" => out.max = Some(value.clone()),
            "exclusive_max" => out.exclusive_max = Some(value.clone()),
            "multiple_of" => out.multiple_of = Some(value.clone()),
            other => panic!("the option {other} is none this adapter knows"),
        }
    }
    Some(out)
}

fn made<F>(built: Result<F, BuildError>) -> Made<F> {
    match built {
        Ok(format) => Made::Format(format),
        Err(error) => Made::Refused(MadeRefusal::of(&error)),
    }
}

/// A bound of a text option, read by the format of no option and the widest length.
fn bound_text<V>(value: &Json, read: impl FnOnce(&str) -> Option<V>) -> V {
    let text = value
        .as_str()
        .unwrap_or_else(|| panic!("the bound {value} is no text"));
    read(text).unwrap_or_else(|| panic!("the bound {text} is no text of the format"))
}

fn widest_duration() -> DurationFormat {
    DurationFormat::builder()
        .max_length(512)
        .build()
        .expect("a format of one option")
}

fn widest_period() -> PeriodFormat {
    PeriodFormat::builder()
        .max_length(512)
        .build()
        .expect("a format of one option")
}

fn widest_count() -> EpochSecondsFormat {
    EpochSecondsFormat::builder()
        .max_length(512)
        .min(-999_999_999_999_999)
        .max(999_999_999_999_999)
        .build()
        .expect("a format of the widest bounds")
}

/// The bound of a text option, as a refusal of the format states it: read and spelt again by the
/// format of no option.
fn date_figure(_: &str, value: &Json) -> Option<Json> {
    let v = DateFormat::STANDARD.try_read(value.as_str()?)?;
    Some(date_time_bound(DateTimeBound::Date(v)))
}

fn time_figure(_: &str, value: &Json) -> Option<Json> {
    let v = TimeFormat::STANDARD.try_read(value.as_str()?)?;
    Some(date_time_bound(DateTimeBound::Time(v)))
}

fn date_time_figure(_: &str, value: &Json) -> Option<Json> {
    let v = DateTimeFormat::STANDARD.try_read(value.as_str()?)?;
    Some(date_time_bound(DateTimeBound::DateTime(v)))
}

fn duration_figure(_: &str, value: &Json) -> Option<Json> {
    let v = widest_duration().try_read(value.as_str()?)?;
    Some(span_bound(SpanBound::Duration(v)))
}

fn period_figure(_: &str, value: &Json) -> Option<Json> {
    let v = widest_period().try_read(value.as_str()?)?;
    Some(span_bound(SpanBound::Period(v)))
}

fn make_date(options: Option<&Options>) -> Made<DateFormat> {
    let Some(o) = opts(options) else {
        return Made::Unstated(UNSTATED);
    };
    let read = |v: &Json| bound_text(v, |t| DateFormat::STANDARD.try_read(t));
    let mut b = DateFormat::builder();
    if let Some(v) = &o.min {
        b = b.min(read(v));
    }
    if let Some(v) = &o.exclusive_min {
        b = b.exclusive_min(read(v));
    }
    if let Some(v) = &o.max {
        b = b.max(read(v));
    }
    if let Some(v) = &o.exclusive_max {
        b = b.exclusive_max(read(v));
    }
    made(b.build())
}

fn make_time(options: Option<&Options>) -> Made<TimeFormat> {
    let Some(o) = opts(options) else {
        return Made::Unstated(UNSTATED);
    };
    let read = |v: &Json| bound_text(v, |t| TimeFormat::STANDARD.try_read(t));
    let mut b = TimeFormat::builder();
    if let Some(v) = &o.min {
        b = b.min(read(v));
    }
    if let Some(v) = &o.exclusive_min {
        b = b.exclusive_min(read(v));
    }
    if let Some(v) = &o.max {
        b = b.max(read(v));
    }
    if let Some(v) = &o.exclusive_max {
        b = b.exclusive_max(read(v));
    }
    if let Some(n) = o.fraction_digits {
        b = b.fraction_digits(n);
    }
    if let Some(z) = o.z_reading {
        b = b.z_reading(z);
    }
    made(b.build())
}

fn make_date_time(options: Option<&Options>) -> Made<DateTimeFormat> {
    let Some(o) = opts(options) else {
        return Made::Unstated(UNSTATED);
    };
    let read = |v: &Json| bound_text(v, |t| DateTimeFormat::STANDARD.try_read(t));
    let mut b = DateTimeFormat::builder();
    if let Some(v) = &o.min {
        b = b.min(read(v));
    }
    if let Some(v) = &o.exclusive_min {
        b = b.exclusive_min(read(v));
    }
    if let Some(v) = &o.max {
        b = b.max(read(v));
    }
    if let Some(v) = &o.exclusive_max {
        b = b.exclusive_max(read(v));
    }
    if let Some(n) = o.fraction_digits {
        b = b.fraction_digits(n);
    }
    if let Some(z) = o.z_reading {
        b = b.z_reading(z);
    }
    made(b.build())
}

fn make_duration(options: Option<&Options>) -> Made<DurationFormat> {
    let Some(o) = opts(options) else {
        return Made::Unstated(UNSTATED);
    };
    let read = |v: &Json| bound_text(v, |t| widest_duration().try_read(t));
    let mut b = DurationFormat::builder();
    if let Some(v) = &o.min {
        b = b.min(read(v));
    }
    if let Some(v) = &o.exclusive_min {
        b = b.exclusive_min(read(v));
    }
    if let Some(v) = &o.max {
        b = b.max(read(v));
    }
    if let Some(v) = &o.exclusive_max {
        b = b.exclusive_max(read(v));
    }
    if let Some(v) = &o.multiple_of {
        b = b.multiple_of(read(v));
    }
    if let Some(n) = o.fraction_digits {
        b = b.fraction_digits(n);
    }
    if let Some(n) = o.min_length {
        b = b.min_length(n);
    }
    if let Some(n) = o.max_length {
        b = b.max_length(n);
    }
    made(b.build())
}

fn make_period(options: Option<&Options>) -> Made<PeriodFormat> {
    let Some(o) = opts(options) else {
        return Made::Unstated(UNSTATED);
    };
    let read = |v: &Json| bound_text(v, |t| widest_period().try_read(t));
    let mut b = PeriodFormat::builder();
    if let Some(v) = &o.min {
        b = b.min(read(v));
    }
    if let Some(v) = &o.exclusive_min {
        b = b.exclusive_min(read(v));
    }
    if let Some(v) = &o.max {
        b = b.max(read(v));
    }
    if let Some(v) = &o.exclusive_max {
        b = b.exclusive_max(read(v));
    }
    if let Some(v) = &o.multiple_of {
        b = b.multiple_of(read(v));
    }
    if let Some(n) = o.min_length {
        b = b.min_length(n);
    }
    if let Some(n) = o.max_length {
        b = b.max_length(n);
    }
    made(b.build())
}

fn make_epoch_seconds(options: Option<&Options>) -> Made<EpochSecondsFormat> {
    let Some(o) = opts(options) else {
        return Made::Unstated(UNSTATED);
    };
    let count = |v: &Json| {
        v.as_i64()
            .unwrap_or_else(|| panic!("the bound {v} is no i64"))
    };
    let mut b = EpochSecondsFormat::builder();
    if let Some(v) = &o.min {
        b = b.min(count(v));
    }
    if let Some(v) = &o.exclusive_min {
        b = b.exclusive_min(count(v));
    }
    if let Some(v) = &o.max {
        b = b.max(count(v));
    }
    if let Some(v) = &o.exclusive_max {
        b = b.exclusive_max(count(v));
    }
    if let Some(allow) = o.allow_leading_zeros {
        b = b.allow_leading_zeros(allow);
    }
    if let Some(n) = o.max_digits {
        b = b.max_digits(n);
    }
    if let Some(n) = o.min_length {
        b = b.min_length(n);
    }
    if let Some(n) = o.max_length {
        b = b.max_length(n);
    }
    made(b.build())
}

/// A field of a value as the hub states it, of a whole number.
fn int(value: &Json, name: &str) -> Result<i64, &'static str> {
    value
        .get(name)
        .and_then(Json::as_i64)
        .ok_or("a field of the value is missing or no integer")
}

fn date_of(value: &Json) -> Result<Date, &'static str> {
    let part = |name| int(value, name);
    let year = u16::try_from(part("year")?).map_err(|_| "a year no u16 holds")?;
    let month = u8::try_from(part("month")?).map_err(|_| "a month no u8 holds")?;
    let day = u8::try_from(part("day")?).map_err(|_| "a day no u8 holds")?;
    Date::new(year, month, day).map_err(|_| "parts that make no Date")
}

fn time_of(value: &Json) -> Result<OffsetTime, &'static str> {
    let part = |name| int(value, name);
    let unknown = value
        .get("unknown_offset")
        .and_then(Json::as_bool)
        .ok_or("unknown_offset is missing or no boolean")?;
    OffsetTime::new(
        u8::try_from(part("hour")?).map_err(|_| "an hour no u8 holds")?,
        u8::try_from(part("minute")?).map_err(|_| "a minute no u8 holds")?,
        u8::try_from(part("second")?).map_err(|_| "a second no u8 holds")?,
        u32::try_from(part("nanosecond")?).map_err(|_| "a nanosecond no u32 holds")?,
        i16::try_from(part("offset_minutes")?).map_err(|_| "an offset no i16 holds")?,
        unknown,
    )
    .map_err(|_| "parts that make no OffsetTime")
}

fn date_fields(v: &Date) -> Json {
    json!({"year": v.year(), "month": v.month(), "day": v.day()})
}

fn time_fields(v: &OffsetTime) -> Json {
    json!({
        "hour": v.hour(),
        "minute": v.minute(),
        "second": v.second(),
        "nanosecond": v.nanosecond(),
        "offset_minutes": v.offset_minutes(),
        "unknown_offset": v.unknown_offset(),
    })
}

fn date_time_fields(v: &OffsetDateTime) -> Json {
    let mut fields = date_fields(&v.date());
    if let (Some(map), Value::Object(time)) = (fields.as_object_mut(), time_fields(&v.time())) {
        map.extend(time);
    }
    fields
}

fn duration_fields(v: &Duration) -> Json {
    json!({"nanoseconds": v.nanoseconds().to_string()})
}

fn period_fields(v: &Period) -> Json {
    json!({"months": v.months()})
}

/// A count as the hub states it: its seconds, its text as the widest format writes it, and its
/// date-time of the unknown offset, written by the date-time format of no option, where it has
/// one.
fn count_fields(seconds: &i64) -> Json {
    let mut text = String::new();
    let _ = widest_count().write(&mut text, *seconds);
    let mut fields = json!({"seconds": seconds, "text": text});
    if let Ok(date_time) = OffsetDateTime::from_epoch_seconds(*seconds) {
        let mut written = String::new();
        if DateTimeFormat::STANDARD
            .write(&mut written, date_time)
            .is_ok()
        {
            fields["date_time"] = Value::String(written);
        }
    }
    fields
}

fn count_of(value: &Json) -> Result<i64, &'static str> {
    if int(value, "nanosecond")? != 0 {
        return Err("a fraction of a second, which an i64 of seconds holds not");
    }
    int(value, "seconds")
}

fn listing(
    options: &[(&'static str, crate::reader::adapter::Shape)],
    reasons: &[&'static str],
    constraints: &[&'static str],
) -> Listing {
    Listing {
        options: options.to_vec(),
        reasons: reasons.iter().map(|r| (*r, true)).collect(),
        constraints: constraints.to_vec(),
        value: Some(any_shape),
        writes: true,
        writes_value: true,
        reads_text: true,
        ..Listing::default()
    }
}

const BOUNDS: [&str; 4] = ["min", "exclusive_min", "max", "exclusive_max"];

/// The reads every format has, of a text and of octets, each with its quiet read and its check.
macro_rules! reads {
    ($fields:expr) => {
        vec![
            asks!(read_str, $fields => |f, t| f.read(t)),
            asks!(read_octets, $fields => |f, t| f.read(t)),
            asks!(quiet_str, $fields => |f, t| f.try_read(t)),
            asks!(quiet_octets, $fields => |f, t| f.try_read(t)),
            asks!(check_str => |f, t| f.is_valid(t)),
            asks!(check_octets => |f, t| f.is_valid(t)),
            asks!(borrowed_str => |f, t| f.read_str(t)),
            asks!(borrowed_octets => |f, t| f.read_str(t).map(str::as_bytes)),
            asks!(quiet_borrowed_str => |f, t| f.try_read_str(t)),
            asks!(quiet_borrowed_octets => |f, t| f.try_read_str(t).map(str::as_bytes)),
        ]
    };
}

/// The accessors and the builder of a format, which make and rebuilt ask, and no entry point.
const MADE_BY: &str = "made by the builder, and read back by rebuilt from its accessors";

fn date() -> Box<dyn Asks> {
    let text = [
        ("min", text_shape as crate::reader::adapter::Shape),
        ("exclusive_min", text_shape),
        ("max", text_shape),
        ("exclusive_max", text_shape),
    ];
    let mut l = listing(
        &text,
        &["DIGIT", "SEPARATOR", "END", "TRAILING", "MONTH", "DAY"],
        &BOUNDS,
    );
    l.writer_reasons = vec!["YEAR"];
    let mut f = Format::new("date", l, make_date, date_of, date_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", DateFormat::STANDARD));
    f.rebuilt = Some(|f| {
        let mut b = DateFormat::builder();
        if let Some(v) = f.min() {
            b = b.min(v);
        }
        if let Some(v) = f.exclusive_min() {
            b = b.exclusive_min(v);
        }
        if let Some(v) = f.max() {
            b = b.max(v);
        }
        if let Some(v) = f.exclusive_max() {
            b = b.exclusive_max(v);
        }
        b.build().expect("the options of a format make it again")
    });
    f.reads = reads!(date_fields);
    f.reads.push(
        asks!(by_value_str(Handed::ValueAlone) => |f, t, k| f.read_value(t, |year, month, day| {
            k(json!({"year": year, "month": month, "day": day}))
        })),
    );
    f.reads.push(
        asks!(by_value_octets(Handed::ValueAlone) => |f, t, k| f.read_value(t, |year, month, day| {
            k(json!({"year": year, "month": month, "day": day}))
        })),
    );
    f.reads.push(
        asks!(quiet_by_value_str(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, |year, month, day| {
            k(json!({"year": year, "month": month, "day": day}))
        }))
        ,
    );
    f.reads.push(
        asks!(quiet_by_value_octets(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, |year, month, day| {
            k(json!({"year": year, "month": month, "day": day}))
        }))
        ,
    );
    f.reads
        .push(asks!(read_str, date_fields => |f, t| Date::from_str(t)).standard_only());
    let write: WriteEntry<DateFormat, Date> = asks!(write | f, v, s | f.write(s, *v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(*v)));
    let parts: fn(&Date) -> Option<(u16, u8, u8)> = |v| Some((v.year(), v.month(), v.day()));
    let write: WriteEntry<DateFormat, Date> =
        asks!(parts parts => |f, p, s| f.write_parts(s, p.0, p.1, p.2));
    f.writes
        .push(asks!(check write, parts parts => |f, p| f.is_writable_parts(p.0, p.1, p.2)));
    f.writes.push(asks!(shown => |v| v.to_string()));
    let text: WriteText<DateFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals("DateTimeParserError");
    f.option_figure = date_figure;
    f.unasked = made_members(&["builder", "min", "exclusive_min", "max", "exclusive_max"]);
    f.reaches = vec![
        "DateFormatBuilder",
        "Date",
        "BuildError",
        "Sink",
        "DateTimeReason",
    ];
    Box::new(f)
}

fn made_members(names: &[&'static str]) -> Vec<(&'static str, &'static str)> {
    names.iter().map(|m| (*m, MADE_BY)).collect()
}

fn time() -> Box<dyn Asks> {
    let options = [
        ("min", text_shape as crate::reader::adapter::Shape),
        ("exclusive_min", text_shape),
        ("max", text_shape),
        ("exclusive_max", text_shape),
        ("fraction_digits", integer_shape),
        ("z_reading", text_shape),
    ];
    let mut constraints = BOUNDS.to_vec();
    constraints.push("fraction_digits");
    let mut l = listing(
        &options,
        &[
            "DIGIT",
            "SEPARATOR",
            "OFFSET",
            "END",
            "TRAILING",
            "FRACTION_LENGTH",
            "HOUR",
            "MINUTE",
            "SECOND",
            "LEAP_SECOND",
            "OFFSET_HOUR",
            "OFFSET_MINUTE",
        ],
        &constraints,
    );
    l.writer_options = vec!["z_reading"];
    l.limits = vec!["FRACTION_LENGTH"];
    let mut f = Format::new("time", l, make_time, time_of, time_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", TimeFormat::STANDARD));
    f.rebuilt = Some(|f| {
        let mut b = TimeFormat::builder().z_reading(f.z_reading());
        if let Some(v) = f.min() {
            b = b.min(v);
        }
        if let Some(v) = f.exclusive_min() {
            b = b.exclusive_min(v);
        }
        if let Some(v) = f.max() {
            b = b.max(v);
        }
        if let Some(v) = f.exclusive_max() {
            b = b.exclusive_max(v);
        }
        if let Some(n) = f.fraction_digits() {
            b = b.fraction_digits(n);
        }
        b.build().expect("the options of a format make it again")
    });
    f.reads = reads!(time_fields);
    macro_rules! parts {
        ($k:ident) => {
            |h, m, s, n, o, u| {
                $k(json!({
                    "hour": h, "minute": m, "second": s, "nanosecond": n,
                    "offset_minutes": o, "unknown_offset": u,
                }))
            }
        };
    }
    f.reads
        .push(asks!(by_value_str(Handed::ValueAlone) => |f, t, k| f.read_value(t, parts!(k))));
    f.reads
        .push(asks!(by_value_octets(Handed::ValueAlone) => |f, t, k| f.read_value(t, parts!(k))));
    f.reads.push(
        asks!(quiet_by_value_str(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, parts!(k))),
    );
    f.reads.push(
        asks!(quiet_by_value_octets(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, parts!(k)))
            ,
    );
    f.reads
        .push(asks!(read_str, time_fields => |f, t| OffsetTime::from_str(t)).standard_only());
    let write: WriteEntry<TimeFormat, OffsetTime> = asks!(write | f, v, s | f.write(s, *v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(*v)));
    type Parts = (u8, u8, u8, u32, i16, bool);
    let parts: fn(&OffsetTime) -> Option<Parts> = |v| {
        Some((
            v.hour(),
            v.minute(),
            v.second(),
            v.nanosecond(),
            v.offset_minutes(),
            v.unknown_offset(),
        ))
    };
    let write: WriteEntry<TimeFormat, OffsetTime> =
        asks!(parts parts => |f, p, s| f.write_parts(s, p.0, p.1, p.2, p.3, p.4, p.5));
    f.writes.push(
        asks!(check write, parts parts => |f, p| f.is_writable_parts(p.0, p.1, p.2, p.3, p.4, p.5)),
    );
    f.writes.push(asks!(shown => |v| v.to_string()));
    let text: WriteText<TimeFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals("DateTimeParserError");
    f.option_figure = time_figure;
    f.unasked = made_members(&[
        "builder",
        "min",
        "exclusive_min",
        "max",
        "exclusive_max",
        "fraction_digits",
        "z_reading",
    ]);
    f.reaches = vec![
        "TimeFormatBuilder",
        "OffsetTime",
        "BuildError",
        "Sink",
        "ZReading",
        "DateTimeBound",
        "Limit",
        "Constraint",
    ];
    Box::new(f)
}

fn date_time() -> Box<dyn Asks> {
    let options = [
        ("min", text_shape as crate::reader::adapter::Shape),
        ("exclusive_min", text_shape),
        ("max", text_shape),
        ("exclusive_max", text_shape),
        ("fraction_digits", integer_shape),
        ("z_reading", text_shape),
    ];
    let mut constraints = BOUNDS.to_vec();
    constraints.push("fraction_digits");
    let mut l = listing(
        &options,
        &[
            "DIGIT",
            "SEPARATOR",
            "OFFSET",
            "END",
            "TRAILING",
            "FRACTION_LENGTH",
            "MONTH",
            "DAY",
            "HOUR",
            "MINUTE",
            "SECOND",
            "LEAP_SECOND",
            "OFFSET_HOUR",
            "OFFSET_MINUTE",
        ],
        &constraints,
    );
    l.writer_reasons = vec!["YEAR"];
    l.writer_options = vec!["z_reading"];
    l.limits = vec!["FRACTION_LENGTH"];
    let mut f = Format::new(
        "date-time",
        l,
        make_date_time,
        |v| Ok(OffsetDateTime::new(date_of(v)?, time_of(v)?)),
        date_time_fields,
    );
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", DateTimeFormat::STANDARD));
    f.rebuilt = Some(|f| {
        let mut b = DateTimeFormat::builder().z_reading(f.z_reading());
        if let Some(v) = f.min() {
            b = b.min(v);
        }
        if let Some(v) = f.exclusive_min() {
            b = b.exclusive_min(v);
        }
        if let Some(v) = f.max() {
            b = b.max(v);
        }
        if let Some(v) = f.exclusive_max() {
            b = b.exclusive_max(v);
        }
        if let Some(n) = f.fraction_digits() {
            b = b.fraction_digits(n);
        }
        b.build().expect("the options of a format make it again")
    });
    f.reads = reads!(date_time_fields);
    macro_rules! parts {
        ($k:ident) => {
            |y, mo, d, h, mi, s, n, o, u| {
                $k(json!({
                    "year": y, "month": mo, "day": d,
                    "hour": h, "minute": mi, "second": s, "nanosecond": n,
                    "offset_minutes": o, "unknown_offset": u,
                }))
            }
        };
    }
    f.reads
        .push(asks!(by_value_str(Handed::ValueAlone) => |f, t, k| f.read_value(t, parts!(k))));
    f.reads
        .push(asks!(by_value_octets(Handed::ValueAlone) => |f, t, k| f.read_value(t, parts!(k))));
    f.reads.push(
        asks!(quiet_by_value_str(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, parts!(k))),
    );
    f.reads.push(
        asks!(quiet_by_value_octets(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, parts!(k)))
            ,
    );
    f.reads.push(
        asks!(read_str, date_time_fields => |f, t| OffsetDateTime::from_str(t)).standard_only(),
    );
    let write: WriteEntry<DateTimeFormat, OffsetDateTime> = asks!(write | f, v, s | f.write(s, *v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(*v)));
    type Parts = (u16, u8, u8, u8, u8, u8, u32, i16, bool);
    let parts: fn(&OffsetDateTime) -> Option<Parts> = |v| {
        let (d, t) = (v.date(), v.time());
        Some((
            d.year(),
            d.month(),
            d.day(),
            t.hour(),
            t.minute(),
            t.second(),
            t.nanosecond(),
            t.offset_minutes(),
            t.unknown_offset(),
        ))
    };
    type Write = WriteEntry<DateTimeFormat, OffsetDateTime>;
    let write: Write = asks!(parts parts => |f, p, s| f.write_parts(
        s, p.0, p.1, p.2, p.3, p.4, p.5, p.6, p.7, p.8
    ));
    f.writes.push(
        asks!(check write, parts parts => |f, p| f.is_writable_parts(
            p.0, p.1, p.2, p.3, p.4, p.5, p.6, p.7, p.8
        )),
    );
    f.writes.push(asks!(shown => |v| v.to_string()));
    let text: WriteText<DateTimeFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals("DateTimeParserError");
    f.option_figure = date_time_figure;
    f.unasked = made_members(&[
        "builder",
        "min",
        "exclusive_min",
        "max",
        "exclusive_max",
        "fraction_digits",
        "z_reading",
    ]);
    f.reaches = vec![
        "DateTimeFormatBuilder",
        "OffsetDateTime",
        "BuildError",
        "Sink",
        "RangeError",
    ];
    Box::new(f)
}

fn duration() -> Box<dyn Asks> {
    let options = [
        ("min", text_shape as crate::reader::adapter::Shape),
        ("exclusive_min", text_shape),
        ("max", text_shape),
        ("exclusive_max", text_shape),
        ("multiple_of", text_shape),
        ("fraction_digits", integer_shape),
        ("min_length", integer_shape),
        ("max_length", integer_shape),
    ];
    let mut constraints = BOUNDS.to_vec();
    constraints.extend(["multiple_of", "fraction_digits", "min_length", "max_length"]);
    let mut l = listing(
        &options,
        &[
            "DIGIT",
            "DESIGNATOR",
            "COMPONENT",
            "ORDER",
            "END",
            "TRAILING",
            "EMPTY",
            "FRACTION_LENGTH",
            "MAGNITUDE",
        ],
        &constraints,
    );
    l.defaults = vec!["max_length"];
    l.writer_reasons = vec!["MAGNITUDE"];
    l.limits = vec!["MAGNITUDE", "FRACTION_LENGTH"];
    let mut f = Format::new(
        "duration",
        l,
        make_duration,
        |v| {
            let n: i64 = v
                .get("nanoseconds")
                .and_then(Json::as_str)
                .ok_or("nanoseconds is missing or no text")?
                .parse()
                .map_err(|_| "a count of nanoseconds no i64 holds")?;
            Duration::from_nanoseconds(n).map_err(|_| "nanoseconds that make no Duration")
        },
        duration_fields,
    );
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", DurationFormat::STANDARD));
    f.rebuilt = Some(|f| {
        let mut b = DurationFormat::builder()
            .min_length(f.min_length())
            .max_length(f.max_length());
        if let Some(v) = f.min() {
            b = b.min(v);
        }
        if let Some(v) = f.exclusive_min() {
            b = b.exclusive_min(v);
        }
        if let Some(v) = f.max() {
            b = b.max(v);
        }
        if let Some(v) = f.exclusive_max() {
            b = b.exclusive_max(v);
        }
        if let Some(v) = f.multiple_of() {
            b = b.multiple_of(v);
        }
        if let Some(n) = f.fraction_digits() {
            b = b.fraction_digits(n);
        }
        b.build().expect("the options of a format make it again")
    });
    f.reads = reads!(duration_fields);
    let nanoseconds = |n: &i64| json!({"nanoseconds": n.to_string()});
    f.reads
        .push(asks!(narrower_str, nanoseconds => |f, t| f.read_i64(t)));
    f.reads
        .push(asks!(narrower_octets, nanoseconds => |f, t| f.read_i64(t)));
    f.reads
        .push(asks!(quiet_str, nanoseconds => |f, t| f.try_read_i64(t)));
    f.reads
        .push(asks!(quiet_octets, nanoseconds => |f, t| f.try_read_i64(t)));
    f.reads.push(
        asks!(by_value_str(Handed::ValueAlone) => |f, t, k| f.read_value(t, |n| {
            k(json!({"nanoseconds": n.to_string()}))
        })),
    );
    f.reads.push(
        asks!(by_value_octets(Handed::ValueAlone) => |f, t, k| f.read_value(t, |n| {
            k(json!({"nanoseconds": n.to_string()}))
        })),
    );
    f.reads.push(
        asks!(quiet_by_value_str(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, |n| {
            k(json!({"nanoseconds": n.to_string()}))
        })),
    );
    f.reads.push(
        asks!(quiet_by_value_octets(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, |n| {
            k(json!({"nanoseconds": n.to_string()}))
        })),
    );
    f.reads
        .push(asks!(read_str, duration_fields => |f, t| Duration::from_str(t)).standard_only());
    let write: WriteEntry<DurationFormat, Duration> = asks!(write | f, v, s | f.write(s, *v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(*v)));
    let parts: fn(&Duration) -> Option<i64> = |v| Some(v.nanoseconds());
    let write: WriteEntry<DurationFormat, Duration> =
        asks!(parts parts => |f, p, s| f.write_parts(s, *p));
    f.writes
        .push(asks!(check write, parts parts => |f, p| f.is_writable_parts(*p)));
    f.writes.push(asks!(shown => |v| v.to_string()));
    let text: WriteText<DurationFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals("SpanParserError");
    f.option_figure = duration_figure;
    f.unasked = made_members(&[
        "builder",
        "min",
        "exclusive_min",
        "max",
        "exclusive_max",
        "multiple_of",
        "fraction_digits",
        "min_length",
        "max_length",
    ]);
    f.reaches = vec![
        "DurationFormatBuilder",
        "Duration",
        "BuildError",
        "Sink",
        "SpanReason",
        "SpanBound",
    ];
    Box::new(f)
}

fn period() -> Box<dyn Asks> {
    let options = [
        ("min", text_shape as crate::reader::adapter::Shape),
        ("exclusive_min", text_shape),
        ("max", text_shape),
        ("exclusive_max", text_shape),
        ("multiple_of", text_shape),
        ("min_length", integer_shape),
        ("max_length", integer_shape),
    ];
    let mut constraints = BOUNDS.to_vec();
    constraints.extend(["multiple_of", "min_length", "max_length"]);
    let mut l = listing(
        &options,
        &[
            "DIGIT",
            "DESIGNATOR",
            "COMPONENT",
            "ORDER",
            "END",
            "TRAILING",
            "EMPTY",
            "MONTHS_RANGE",
        ],
        &constraints,
    );
    l.defaults = vec!["max_length"];
    l.writer_reasons = vec!["MONTHS_RANGE"];
    l.limits = vec!["MONTHS_RANGE"];
    let mut f = Format::new(
        "period",
        l,
        make_period,
        |v| {
            let months = i32::try_from(int(v, "months")?).map_err(|_| "months no i32 holds")?;
            Ok(Period::from_months(months))
        },
        period_fields,
    );
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", PeriodFormat::STANDARD));
    f.rebuilt = Some(|f| {
        let mut b = PeriodFormat::builder()
            .min_length(f.min_length())
            .max_length(f.max_length());
        if let Some(v) = f.min() {
            b = b.min(v);
        }
        if let Some(v) = f.exclusive_min() {
            b = b.exclusive_min(v);
        }
        if let Some(v) = f.max() {
            b = b.max(v);
        }
        if let Some(v) = f.exclusive_max() {
            b = b.exclusive_max(v);
        }
        if let Some(v) = f.multiple_of() {
            b = b.multiple_of(v);
        }
        b.build().expect("the options of a format make it again")
    });
    f.reads = reads!(period_fields);
    let months = |n: &i32| json!({ "months": n });
    f.reads
        .push(asks!(narrower_str, months => |f, t| f.read_i32(t)));
    f.reads
        .push(asks!(narrower_octets, months => |f, t| f.read_i32(t)));
    f.reads
        .push(asks!(quiet_str, months => |f, t| f.try_read_i32(t)));
    f.reads
        .push(asks!(quiet_octets, months => |f, t| f.try_read_i32(t)));
    f.reads.push(
        asks!(by_value_str(Handed::ValueAlone) => |f, t, k| f.read_value(t, |n| k(json!({ "months": n }))))
            ,
    );
    f.reads.push(
        asks!(by_value_octets(Handed::ValueAlone) => |f, t, k| f.read_value(t, |n| k(json!({ "months": n }))))
            ,
    );
    f.reads.push(
        asks!(quiet_by_value_str(Handed::ValueAlone) => |f, t, k| f.try_read_value(
            t, |n| k(json!({ "months": n }))
        )),
    );
    f.reads.push(
        asks!(quiet_by_value_octets(Handed::ValueAlone) => |f, t, k| f.try_read_value(
            t, |n| k(json!({ "months": n }))
        )),
    );
    f.reads
        .push(asks!(read_str, period_fields => |f, t| Period::from_str(t)).standard_only());
    let write: WriteEntry<PeriodFormat, Period> = asks!(write | f, v, s | f.write(s, *v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(*v)));
    let parts: fn(&Period) -> Option<i32> = |v| Some(v.months());
    let write: WriteEntry<PeriodFormat, Period> =
        asks!(parts parts => |f, p, s| f.write_parts(s, *p));
    f.writes
        .push(asks!(check write, parts parts => |f, p| f.is_writable_parts(*p)));
    f.writes.push(asks!(shown => |v| v.to_string()));
    let text: WriteText<PeriodFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals("SpanParserError");
    f.option_figure = period_figure;
    // The README states MONTHS_RANGE as a range of two ends, -2^31 to 2^31 - 1, and the sign of
    // the text says which end a period past it passed: the bound is i32::MIN of a negative text
    // and i32::MAX of any other. The library has no constant of the range but the i32 a Period
    // holds, whose ends are the ones its refusal carries.
    f.limit_bound = Some(|limit, case| {
        let negative = case.input_str().is_some_and(|t| t.starts_with('-'))
            || case
                .octets
                .as_ref()
                .is_some_and(|o| o.first() == Some(&b'-'));
        (limit == "MONTHS_RANGE").then(|| json!(if negative { i32::MIN } else { i32::MAX }))
    });
    f.unasked = made_members(&[
        "builder",
        "min",
        "exclusive_min",
        "max",
        "exclusive_max",
        "multiple_of",
        "min_length",
        "max_length",
    ]);
    f.reaches = vec!["PeriodFormatBuilder", "Period", "BuildError", "Sink"];
    Box::new(f)
}

fn epoch_seconds() -> Box<dyn Asks> {
    let options = [
        ("min", integer_shape as crate::reader::adapter::Shape),
        ("exclusive_min", integer_shape),
        ("max", integer_shape),
        ("exclusive_max", integer_shape),
        ("allow_leading_zeros", boolean_shape),
        ("max_digits", integer_shape),
        ("min_length", integer_shape),
        ("max_length", integer_shape),
    ];
    let mut constraints = BOUNDS.to_vec();
    constraints.extend(["min_length", "max_length"]);
    let mut l = listing(&options, &["DIGIT"], &constraints);
    l.defaults = vec!["max_length", "min", "max"];
    l.writer_reasons = vec!["FRACTION"];
    l.digit_bounds = vec![("max_digits", "DIGIT")];
    let mut f = Format::new(
        "epoch-seconds",
        l,
        make_epoch_seconds,
        count_of,
        count_fields,
    );
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", EpochSecondsFormat::STANDARD));
    f.rebuilt = Some(|f| {
        let mut b = EpochSecondsFormat::builder()
            .allow_leading_zeros(f.allow_leading_zeros())
            .min_length(f.min_length())
            .max_length(f.max_length());
        if let Some(n) = f.max_digits() {
            b = b.max_digits(n);
        }
        if let Some(v) = f.min() {
            b = b.min(v);
        }
        if let Some(v) = f.exclusive_min() {
            b = b.exclusive_min(v);
        }
        if let Some(v) = f.max() {
            b = b.max(v);
        }
        if let Some(v) = f.exclusive_max() {
            b = b.exclusive_max(v);
        }
        b.build().expect("the options of a format make it again")
    });
    f.reads = reads!(count_fields);
    f.reads.push(
        asks!(by_value_str(Handed::ValueAlone) => |f, t, k| f.read_value(t, |n| k(count_fields(&n))))
            ,
    );
    f.reads.push(
        asks!(by_value_octets(Handed::ValueAlone) => |f, t, k| f.read_value(t, |n| k(count_fields(&n))))
            ,
    );
    f.reads.push(
        asks!(quiet_by_value_str(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, |n| {
            k(count_fields(&n))
        })),
    );
    f.reads.push(
        asks!(quiet_by_value_octets(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, |n| {
            k(count_fields(&n))
        })),
    );
    let write: WriteEntry<EpochSecondsFormat, i64> = asks!(write | f, v, s | f.write(s, *v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(*v)));
    let text: WriteText<EpochSecondsFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals("DateTimeParserError");
    f.default_figures = vec![
        ("min", json!(-62_167_219_200_i64)),
        ("max", json!(253_402_300_799_i64)),
    ];
    f.read_again = |mut options| {
        for bound in BOUNDS {
            options.remove(bound);
        }
        options.insert("min".into(), json!(-999_999_999_999_999_i64));
        options.insert("max".into(), json!(999_999_999_999_999_i64));
        options
    };
    f.digit_run = Some(|option, written| {
        (option == "max_digits").then(|| written.trim_start_matches('-').len() as u64)
    });
    f.around = vec![("5\u{1F600}", "00")];
    f.partial = vec!["date_time"];
    f.unasked = made_members(&[
        "builder",
        "min",
        "exclusive_min",
        "max",
        "exclusive_max",
        "allow_leading_zeros",
        "max_digits",
        "min_length",
        "max_length",
    ]);
    f.reaches = vec!["EpochSecondsFormatBuilder", "BuildError", "Sink"];
    Box::new(f)
}
