//! Asks the library every case of the hub's conformance suite.

mod suite;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;

use ltr8_datetime::{
    BuildError, Constraint, Date, DateFormat, DateTimeParserError, DateTimeReason, Duration,
    DurationFormat, EpochSecondsFormat, Limit, OffsetDateTime, OffsetDateTimeFormat, OffsetTime,
    OffsetTimeFormat, Period, PeriodFormat, RangeError, SpanParserError, SpanReason, ZReading,
};
use serde_json::{Map, Value, json};
use suite::{Answer, Asked, Case};

/// A value read, or made, as the suite states it: the fields as written.
#[derive(Debug, PartialEq, Clone)]
enum Item {
    Int(i64),
    Bool(bool),
    Text(String),
}

type Fields = BTreeMap<&'static str, Item>;

/// What a read answers, in the suite's terms.
#[derive(Debug, PartialEq)]
enum Said {
    Accepted(Fields),
    Reason(&'static str, usize),
    /// A refusal of the limit kind: the limit's name in the suite's terms, and its index.
    Limit(&'static str, usize),
    Constraint(&'static str),
}

/// A value of any of the six formats: a count of seconds is an `i64`.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Val {
    Date(Date),
    Time(OffsetTime),
    DateTime(OffsetDateTime),
    Duration(Duration),
    Period(Period),
    Seconds(i64),
}

impl From<Date> for Val {
    fn from(value: Date) -> Self {
        Val::Date(value)
    }
}
impl From<OffsetTime> for Val {
    fn from(value: OffsetTime) -> Self {
        Val::Time(value)
    }
}
impl From<OffsetDateTime> for Val {
    fn from(value: OffsetDateTime) -> Self {
        Val::DateTime(value)
    }
}
impl From<Duration> for Val {
    fn from(value: Duration) -> Self {
        Val::Duration(value)
    }
}
impl From<Period> for Val {
    fn from(value: Period) -> Self {
        Val::Period(value)
    }
}

/// A refusal of either kind.
#[derive(Debug, Clone, PartialEq)]
enum Refusal {
    DateTime(DateTimeParserError),
    Span(SpanParserError),
}

impl From<DateTimeParserError> for Refusal {
    fn from(error: DateTimeParserError) -> Self {
        Refusal::DateTime(error)
    }
}
impl From<SpanParserError> for Refusal {
    fn from(error: SpanParserError) -> Self {
        Refusal::Span(error)
    }
}

impl Val {
    /// The fields of the value as the library gives them, by its public surface.
    fn fields(&self) -> Fields {
        let int = |number: i64| Item::Int(number);
        let mut fields = Fields::new();
        match self {
            Val::Date(date) => date_fields(date, &mut fields),
            Val::Time(time) => time_fields(time, &mut fields),
            Val::DateTime(date_time) => {
                date_fields(&date_time.date(), &mut fields);
                time_fields(&date_time.time(), &mut fields);
            }
            Val::Duration(duration) => {
                fields.insert(
                    "nanoseconds",
                    Item::Text(duration.nanoseconds().to_string()),
                );
            }
            Val::Period(period) => {
                fields.insert("months", int(i64::from(period.months())));
            }
            Val::Seconds(seconds) => {
                // The count's text is the one its write writes, through a format that holds
                // every count back from no write.
                let mut text = String::new();
                if let Fmt::EpochSeconds(widest) = Fmt::permissive(self, ZReading::default()) {
                    widest
                        .write(&mut text, *seconds)
                        .expect("a count of the widest bounds");
                }
                fields.insert("seconds", int(*seconds));
                fields.insert("text", Item::Text(text));
            }
        }
        fields
    }
}

impl core::fmt::Display for Val {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Val::Date(value) => value.fmt(f),
            Val::Time(value) => value.fmt(f),
            Val::DateTime(value) => value.fmt(f),
            Val::Duration(value) => value.fmt(f),
            Val::Period(value) => value.fmt(f),
            Val::Seconds(value) => value.fmt(f),
        }
    }
}

fn date_fields(date: &Date, fields: &mut Fields) {
    fields.insert("year", Item::Int(i64::from(date.year())));
    fields.insert("month", Item::Int(i64::from(date.month())));
    fields.insert("day", Item::Int(i64::from(date.day())));
}

fn time_fields(time: &OffsetTime, fields: &mut Fields) {
    fields.insert("hour", Item::Int(i64::from(time.hour())));
    fields.insert("minute", Item::Int(i64::from(time.minute())));
    fields.insert("second", Item::Int(i64::from(time.second())));
    fields.insert("nanosecond", Item::Int(i64::from(time.nanosecond())));
    fields.insert(
        "offset_minutes",
        Item::Int(i64::from(time.offset_minutes())),
    );
    fields.insert("unknown_offset", Item::Bool(time.unknown_offset()));
}

/// The options of a case, as the suite states them.
#[derive(Debug, Default, Clone)]
struct Options {
    min_length: Option<u64>,
    max_length: Option<u64>,
    fraction_digits: Option<u64>,
    min: Option<String>,
    exclusive_min: Option<String>,
    max: Option<String>,
    exclusive_max: Option<String>,
    multiple_of: Option<String>,
    z_reading: Option<ZReading>,
    allow_leading_zeros: Option<bool>,
    max_digits: Option<u64>,
}

/// A format of any of the six.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fmt {
    Date(DateFormat),
    Time(OffsetTimeFormat),
    DateTime(OffsetDateTimeFormat),
    Duration(DurationFormat),
    Period(PeriodFormat),
    EpochSeconds(EpochSecondsFormat),
}

/// How a case's options come out.
#[allow(clippy::large_enum_variant)] // built once a case, and dropped
enum Made {
    Format(Fmt),
    Refused,
    /// An option that a `u64` holds no value for, below 0, so that no program can give it.
    Unspeakable,
}

#[derive(Debug)]
enum Asking {
    Asked,
    Unspeakable,
}

/// The cases run that state an option below 0, which no `u64` holds, so that they run as refusals
/// of the options.
const UNSPEAKABLE: usize = 10;

/// The families of the suite and the cases of each, as the hub's README states them.
const FAMILIES: [(&str, usize); 33] = [
    ("choice-duration-forms", 16),
    ("choice-fraction-length", 22),
    ("choice-leap-second", 11),
    ("choice-length-limit", 200),
    ("choice-span-range", 29),
    ("choice-writing", 46),
    ("choice-z-reading", 812),
    ("date-fields", 428),
    ("date-grammar", 122),
    ("date-time-grammar", 192),
    ("duration-grammar", 375),
    ("duration-values", 43),
    ("epoch-seconds-digits", 360),
    ("epoch-seconds-grammar", 394),
    ("epoch-seconds-leading-zeros", 75),
    ("epoch-seconds-length", 92),
    ("epoch-seconds-options", 357),
    ("epoch-seconds-range", 127),
    ("epoch-seconds-writing", 33),
    ("first-fault", 35),
    ("fractions", 108),
    ("host-patterns", 322),
    ("host-values", 328),
    ("module-tables", 98),
    ("octets", 457),
    ("offsets", 72),
    ("options", 513),
    ("period-grammar", 158),
    ("period-values", 22),
    ("rfc-examples", 9),
    ("sampled", 399),
    ("time-fields", 99),
    ("time-grammar", 461),
];

/// The formats and the cases of each.
const FORMATS: [(&str, usize); 6] = [
    ("date", 872),
    ("date-time", 1283),
    ("duration", 1061),
    ("epoch-seconds", 1451),
    ("period", 599),
    ("time", 1549),
];

/// The capabilities the port declares that it lacks, and the cases of each that it skips, where a
/// case marks more than one the first of these that [`marks`] gives. `octets`, `epoch_seconds` and
/// `max_digits` are not among them: the port reads octets, and has the format of a count of seconds
/// and its bound on the digits. `FRACTION` is the write of an instant with a fraction of a second,
/// which an `i64` of seconds cannot hold.
const DECLARED: [(&str, usize); 5] = [
    ("FRACTION", 15),
    ("MAGNITUDE", 4),
    ("MONTHS_RANGE", 2),
    ("YEAR", 8),
    ("lone_surrogates", 27),
];

/// The capabilities that a case marks, by its content.
fn marks(case: &Case) -> Vec<&'static str> {
    let mut marked = Vec::new();
    if case.format == "epoch-seconds" {
        marked.push("epoch_seconds");
    }
    if matches!(case.asked, Asked::Octets(_)) {
        marked.push("octets");
    }
    if case.lone_surrogates {
        marked.push("lone_surrogates");
    }
    if let (Asked::Value(_), Answer::Reason(reason, _)) = (&case.asked, &case.answer) {
        match reason.as_str() {
            "YEAR" => marked.push("YEAR"),
            "MAGNITUDE" => marked.push("MAGNITUDE"),
            "MONTHS_RANGE" => marked.push("MONTHS_RANGE"),
            "FRACTION" => marked.push("FRACTION"),
            // A reason that the writer does not refuse for is a fault, which `judge` reports.
            _ => {}
        }
    }
    if case.options.contains_key("max_digits") {
        marked.push("max_digits");
    }
    marked
}

#[test]
fn the_port_answers_every_case() {
    let suite = suite::read(&suite::directory("ltr8-datetime", "LTR8_HUB_DATETIME"));
    let mut failures = Vec::new();
    let mut skipped: BTreeMap<&str, usize> = BTreeMap::new();
    let mut marked: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut ran, mut unspeakable) = (0, 0);
    let mut families: BTreeMap<&str, usize> = BTreeMap::new();
    let mut formats: BTreeMap<&str, usize> = BTreeMap::new();
    for case in &suite.cases {
        let family = case.id.split('.').next().expect("a family");
        *families.entry(family).or_default() += 1;
        *formats.entry(case.format.as_str()).or_default() += 1;
        let capabilities = marks(case);
        for capability in &capabilities {
            *marked.entry(capability).or_default() += 1;
        }
        // The port declares that it lacks these, and skips what they mark.
        if let Some(lacked) = capabilities
            .iter()
            .find(|name| DECLARED.iter().any(|(declared, _)| declared == *name))
        {
            *skipped.entry(lacked).or_default() += 1;
            continue;
        }
        ran += 1;
        match judge(case) {
            Ok(Asking::Asked) => {}
            Ok(Asking::Unspeakable) => unspeakable += 1,
            Err(what) => failures.push(format!("{}: {what}", case.id)),
        }
    }
    let skips: usize = skipped.values().sum();
    println!(
        "{} files, {ran} cases run, {} passed, {skips} skipped ({skipped:?}), {} faults; \
         {unspeakable} of those run state an option that a u64 cannot hold",
        suite.files,
        ran - failures.len(),
        suite.faults.len()
    );
    assert!(suite.faults.is_empty(), "{:#?}", suite.faults);
    assert!(
        failures.is_empty(),
        "{} failed: {failures:#?}",
        failures.len()
    );
    // The counts are of the commit that the suite is pinned to, so that none goes unasked unseen.
    assert_eq!(families, BTreeMap::from(FAMILIES));
    assert_eq!(formats, BTreeMap::from(FORMATS));
    assert_eq!(
        (suite.files, suite.cases.len(), ran, skips),
        (33, 6815, 6759, 56)
    );
    // The README's table of capabilities is held to the cases that mark each: the table is what
    // the cases hold, a declaration that marks no case is a failure, and so is a skip that none
    // marks.
    let table: BTreeMap<&str, usize> = suite
        .capabilities
        .iter()
        .map(|(name, count)| (name.as_str(), *count))
        .collect();
    assert_eq!(table, marked, "the README's table is what the cases mark");
    assert_eq!(
        table,
        BTreeMap::from([
            ("FRACTION", 15),
            ("MAGNITUDE", 4),
            ("MONTHS_RANGE", 2),
            ("YEAR", 8),
            ("epoch_seconds", 1451),
            ("lone_surrogates", 27),
            ("max_digits", 360),
            ("octets", 511),
        ])
    );
    assert_eq!(skipped, BTreeMap::from(DECLARED), "each skip is marked");
    for (name, count) in DECLARED {
        assert!(count > 0, "{name} marks a case");
    }
    assert_eq!(marked["octets"], 511, "the cases of octets are counted");
    assert_eq!(
        unspeakable, UNSPEAKABLE,
        "the cases of an option below 0 are run, as refusals of the options"
    );
}

/// A suite of another version of the case format is refused, and the message names the one found.
#[test]
fn a_suite_of_another_version_is_refused_by_name() {
    let readme = |line: &str| format!("# The suite\n\n{line}\n\n## The version\n");
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 2 of the case format."
        )),
        Ok(())
    );
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 3 of the case format."
        )),
        Err("the suite is of version 3 of the case format, and this reader reads 2".into())
    );
    assert_eq!(
        suite::check_version("# The suite\n"),
        Err("the suite's README states no version of the case format".into())
    );
}

/// A suite that is not fetched fails the tests, and is never skipped.
#[test]
#[should_panic(expected = "run scripts/fetch-references.sh")]
fn a_suite_that_is_not_fetched_fails() {
    suite::cases_in(Path::new("/nonexistent/hub"));
}

fn text_case(format: &str, input: &str, answer: Answer, options: Value) -> Case {
    Case {
        id: "a-case".into(),
        format: format.into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Text(input.into()),
        answer,
        lone_surrogates: false,
    }
}

fn value_case(format: &str, fields: Value, answer: Answer) -> Case {
    Case {
        id: "a-case".into(),
        format: format.into(),
        options: Map::new(),
        asked: Asked::Value(fields.as_object().expect("an object").clone()),
        answer,
        lone_surrogates: false,
    }
}

fn accepted(value: Value, written: Option<&str>) -> Answer {
    Answer::Accepted(value, written.map(str::to_owned))
}

fn reason(reason: &str, index: usize) -> Answer {
    Answer::Reason(reason.into(), Some(index))
}

/// An option the reader passed over would leave a case that passes for another reason.
#[test]
fn a_case_of_an_option_not_known_fails() {
    let judged = |format: &str, options: Value| {
        judge(&Case {
            id: "a-case".into(),
            format: format.into(),
            options: options.as_object().expect("an object").clone(),
            asked: Asked::Options,
            answer: Answer::Options,
            lone_surrogates: false,
        })
        .map(|_| ())
    };
    assert_eq!(
        judged("duration", json!({ "max_length": 5, "min_length": 6 })),
        Ok(())
    );
    assert_eq!(judged("time", json!({ "fraction_digits": 10 })), Ok(()));
    let refusal =
        judged("duration", json!({ "max_length": 5, "allow_space": true })).expect_err("a fault");
    assert!(refusal.contains("does not know"), "{refusal}");
    let refusal = judged("duration", json!({ "max_length": "5" })).expect_err("a fault");
    assert!(refusal.contains("no whole number"), "{refusal}");
    let refusal = judged("duration", json!({ "min": 5 })).expect_err("a fault");
    assert!(refusal.contains("no text"), "{refusal}");
    // An option that the format does not list is a fault of the suite.
    for (format, option) in [
        ("date", "max_length"),
        ("date", "min_length"),
        ("date", "fraction_digits"),
        ("date", "multiple_of"),
        ("time", "max_length"),
        ("time", "multiple_of"),
        ("date-time", "min_length"),
        ("date-time", "multiple_of"),
        ("period", "fraction_digits"),
    ] {
        let value = if option.contains("length") || option == "fraction_digits" {
            json!(1)
        } else {
            json!("P1M")
        };
        let refusal = judged(format, json!({ option: value })).expect_err("a fault");
        assert!(
            refusal.contains("does not take"),
            "{format} {option}: {refusal}"
        );
    }
}

/// A member of an answer that the contract does not name is a fault, and not left unread.
#[test]
fn an_unknown_member_of_an_answer_fails() {
    let case = |format: &str, input: &str, answer: Value| {
        text_case(format, input, accepted(answer, Some(input)), json!({}))
    };
    let date = json!({ "day": 1, "month": 1, "year": 2026 });
    assert!(judge(&case("date", "2026-01-01", date)).is_ok());
    let extra = json!({ "day": 1, "extra": 1, "month": 1, "year": 2026 });
    let fault = judge(&case("date", "2026-01-01", extra)).expect_err("a fault");
    assert!(
        fault.contains("extra") && fault.contains("does not name"),
        "{fault}"
    );
    let missing = json!({ "month": 1, "year": 2026 });
    let fault = judge(&case("date", "2026-01-01", missing)).expect_err("a fault");
    assert!(fault.contains("states no day"), "{fault}");
    let text = json!({ "day": "1", "month": 1, "year": 2026 });
    let fault = judge(&case("date", "2026-01-01", text)).expect_err("a fault");
    assert!(fault.contains("no whole number"), "{fault}");
    let number = json!({ "nanoseconds": 0 });
    let fault = judge(&case("duration", "PT0S", number)).expect_err("a fault");
    assert!(fault.contains("no string"), "{fault}");
    let word = json!({ "hour": 1, "minute": 0, "nanosecond": 0, "offset_minutes": 0,
        "second": 0, "unknown_offset": 0 });
    let fault = judge(&case("time", "01:00:00Z", word)).expect_err("a fault");
    assert!(fault.contains("no boolean"), "{fault}");
}

/// A stated index that is past the end of its text is a fault of the suite, and not an index
/// that clamps.
#[test]
fn an_index_past_the_end_of_its_text_is_a_fault() {
    let case = |index| text_case("date", "2026-01-0", reason("END", index), json!({}));
    assert!(judge(&case(9)).is_ok());
    let fault = judge(&case(10)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
    // An index counts code points, and is held to the text's own length.
    let case = |index| text_case("date", "2026-\u{e9}", reason("MONTH", index), json!({}));
    let fault = judge(&case(7)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
}

/// A wrong answer in a case, of each kind, is found by the reader. `ltr8cases.py plant` does the
/// same to a copy of the whole suite, which `scripts/test-planted.sh` runs.
#[test]
fn a_wrong_answer_fails() {
    let none = || json!({});
    let constraint = |name: &str| Answer::Constraint(name.into());
    let date = |day: i64| json!({ "day": day, "month": 1, "year": 2026 });
    let time = |nanosecond: i64, offset: i64, unknown: bool| {
        json!({ "hour": 10, "minute": 0, "nanosecond": nanosecond, "offset_minutes": offset,
        "second": 0, "unknown_offset": unknown })
    };

    // The right answers, so that each wrong one below fails for what it plants.
    for right in [
        text_case(
            "date",
            "2026-01-01",
            accepted(date(1), Some("2026-01-01")),
            none(),
        ),
        text_case("date", "2026-01-x1", reason("DIGIT", 8), none()),
        text_case("date", "2026-01-32", reason("DAY", 8), none()),
        text_case(
            "time",
            "10:00:00.5-00:00",
            accepted(time(500_000_000, 0, true), Some("10:00:00.5Z")),
            none(),
        ),
        text_case(
            "time",
            "10:00:00.5-00:00",
            accepted(time(500_000_000, 0, true), Some("10:00:00.5-00:00")),
            json!({ "z_reading": "rfc3339" }),
        ),
        text_case(
            "time",
            "10:00:00.5Z",
            accepted(time(500_000_000, 0, false), Some("10:00:00.5Z")),
            json!({ "z_reading": "rfc3339" }),
        ),
        text_case(
            "time",
            "10:00:00.5-00:00",
            constraint("fraction_digits"),
            json!({ "fraction_digits": 0 }),
        ),
        text_case(
            "duration",
            "PT1H",
            accepted(json!({ "nanoseconds": "3600000000000" }), Some("PT1H")),
            none(),
        ),
        text_case(
            "duration",
            "PT1H",
            constraint("max"),
            json!({ "max": "PT59M" }),
        ),
        text_case(
            "duration",
            "PT1H",
            constraint("max_length"),
            json!({ "max_length": 3 }),
        ),
        text_case(
            "period",
            "P1Y",
            accepted(json!({ "months": 12 }), Some("P1Y")),
            none(),
        ),
        text_case("period", "P1Y", Answer::Options, json!({ "max_length": 0 })),
        value_case(
            "date",
            json!({ "day": 1, "month": 2, "year": 2026 }),
            Answer::Written("2026-02-01".into()),
        ),
        value_case(
            "duration",
            json!({ "nanoseconds": "1500000000" }),
            Answer::Written("PT1.5S".into()),
        ),
        text_case(
            "epoch-seconds",
            "007",
            accepted(
                json!({ "seconds": 7, "text": "7", "date_time": "1970-01-01T00:00:07Z" }),
                Some("7"),
            ),
            json!({ "allow_leading_zeros": true }),
        ),
        text_case("epoch-seconds", "007", reason("DIGIT", 1), none()),
        text_case(
            "epoch-seconds",
            "1234",
            reason("DIGIT", 3),
            json!({ "max_digits": 3 }),
        ),
        text_case(
            "epoch-seconds",
            "-1",
            constraint("min"),
            json!({ "min": 0 }),
        ),
        text_case(
            "epoch-seconds",
            "-1",
            constraint("min_length"),
            json!({ "min_length": 3 }),
        ),
        value_case(
            "epoch-seconds",
            json!({ "seconds": -2, "nanosecond": 0 }),
            Answer::Written("-2".into()),
        ),
    ] {
        assert_eq!(
            judge(&right).map(|_| ()),
            Ok(()),
            "{:?}",
            right.asked_text()
        );
    }

    // The reason, the index, the constraint, the value, the written text and the verdict.
    let wrong = [
        text_case("date", "2026-01-x1", reason("SEPARATOR", 8), none()),
        text_case("date", "2026-01-x1", reason("DIGIT", 7), none()),
        text_case("date", "2026-01-x1", reason("DIGIT", 9), none()),
        text_case("date", "2026-01-01", reason("DIGIT", 9), none()),
        text_case(
            "date",
            "2026-01-1",
            accepted(date(1), Some("2026-01-01")),
            none(),
        ),
        text_case(
            "date",
            "2026-01-01",
            accepted(date(2), Some("2026-01-01")),
            none(),
        ),
        text_case(
            "date",
            "2026-01-01",
            accepted(date(1), Some("2026-01-1")),
            none(),
        ),
        text_case("date", "2026-01-01", accepted(date(1), None), none()),
        text_case("date", "2026-01-01", Answer::Options, none()),
        text_case(
            "date",
            "2026-01-01",
            constraint("min"),
            json!({ "min": "2026-01-01" }),
        ),
        text_case(
            "date",
            "2026-01-01",
            Answer::Options,
            json!({ "min": "2026-01-01" }),
        ),
        text_case(
            "time",
            "10:00:00.5-00:00",
            accepted(time(500_000_000, 0, false), Some("10:00:00.5-00:00")),
            none(),
        ),
        text_case(
            "time",
            "10:00:00.5-00:00",
            accepted(time(500_000_001, 0, true), Some("10:00:00.5-00:00")),
            none(),
        ),
        text_case(
            "time",
            "10:00:00.5-00:00",
            accepted(time(500_000_000, 1, true), Some("10:00:00.5-00:00")),
            none(),
        ),
        text_case(
            "time",
            "10:00:00.5-00:00",
            accepted(time(500_000_000, 0, true), Some("10:00:00.5+00:00")),
            none(),
        ),
        text_case(
            "time",
            "10:00:00.5Z",
            accepted(time(500_000_000, 0, true), Some("10:00:00.5Z")),
            json!({ "z_reading": "rfc3339" }),
        ),
        text_case(
            "time",
            "10:00:00.5-00:00",
            constraint("min"),
            json!({ "fraction_digits": 0 }),
        ),
        text_case(
            "duration",
            "PT1H",
            accepted(json!({ "nanoseconds": "3600000000001" }), Some("PT1H")),
            none(),
        ),
        text_case(
            "duration",
            "PT1H",
            constraint("exclusive_max"),
            json!({ "max": "PT59M" }),
        ),
        text_case(
            "duration",
            "PT1H",
            constraint("min_length"),
            json!({ "max_length": 3 }),
        ),
        text_case(
            "period",
            "P1Y",
            accepted(json!({ "months": 11 }), Some("P1Y")),
            none(),
        ),
        text_case(
            "period",
            "P1Y",
            accepted(json!({ "months": 12 }), Some("P12M")),
            none(),
        ),
        text_case("period", "P1Y", Answer::Options, json!({ "max_length": 3 })),
        value_case(
            "date",
            json!({ "day": 1, "month": 2, "year": 2026 }),
            Answer::Written("2026-02-02".into()),
        ),
        value_case(
            "duration",
            json!({ "nanoseconds": "1500000000" }),
            Answer::Written("PT1.50S".into()),
        ),
        text_case(
            "epoch-seconds",
            "007",
            accepted(json!({ "seconds": 7, "text": "007" }), Some("7")),
            json!({ "allow_leading_zeros": true }),
        ),
        text_case(
            "epoch-seconds",
            "007",
            accepted(json!({ "seconds": 7, "text": "7" }), Some("007")),
            json!({ "allow_leading_zeros": true }),
        ),
        text_case(
            "epoch-seconds",
            "007",
            accepted(
                json!({ "seconds": 7, "text": "7", "date_time": "1970-01-01T00:00:08Z" }),
                Some("7"),
            ),
            json!({ "allow_leading_zeros": true }),
        ),
        text_case(
            "epoch-seconds",
            "007",
            accepted(json!({ "seconds": 8, "text": "8" }), Some("8")),
            json!({ "allow_leading_zeros": true }),
        ),
        text_case("epoch-seconds", "007", reason("DIGIT", 2), none()),
        text_case("epoch-seconds", "007", reason("END", 1), none()),
        text_case(
            "epoch-seconds",
            "1234",
            constraint("max"),
            json!({ "max_digits": 3 }),
        ),
        text_case(
            "epoch-seconds",
            "-1",
            constraint("exclusive_min"),
            json!({ "min": 0 }),
        ),
        text_case(
            "epoch-seconds",
            "-1",
            constraint("min_length"),
            json!({ "min_length": 2 }),
        ),
        value_case(
            "epoch-seconds",
            json!({ "seconds": -2, "nanosecond": 0 }),
            Answer::Written("-02".into()),
        ),
        // A refusal of the writer is a capability the port declares it lacks, and no case that is
        // run states one.
        value_case(
            "date",
            json!({ "day": 1, "month": 2, "year": 2026 }),
            Answer::Reason("YEAR".into(), None),
        ),
    ];
    for case in wrong {
        assert!(judge(&case).is_err(), "{:?} {:?}", case.format, case.asked);
    }
}

impl Case {
    fn asked_text(&self) -> String {
        match &self.asked {
            Asked::Text(text) => text.clone(),
            Asked::Value(fields) => format!("{fields:?}"),
            _ => unreachable!(),
        }
    }
}

fn judge(case: &Case) -> Result<Asking, String> {
    let format = case.format.as_str();
    if !matches!(
        format,
        "date" | "time" | "date-time" | "duration" | "period" | "epoch-seconds"
    ) {
        return Err(format!(
            "is of the format {format}, which this reader does not know"
        ));
    }
    let fmt = match (make(format, &case.options)?, &case.answer) {
        (Made::Format(_), Answer::Options) => return Err("the options are not refused".into()),
        (Made::Format(fmt), _) => fmt,
        (Made::Refused, Answer::Options) => return Ok(Asking::Asked),
        (Made::Unspeakable, Answer::Options) => return Ok(Asking::Unspeakable),
        _ => return Err("the options are refused".into()),
    };
    if let Asked::Value(fields) = &case.asked {
        return judge_value_written(format, fields, case);
    }
    let (text, units): (Vec<u8>, Option<&str>) = match &case.asked {
        Asked::Text(text) => (text.as_bytes().to_vec(), Some(text)),
        Asked::Octets(octets) => (octets.clone(), None),
        _ => return Err("asks nothing".into()),
    };
    let expected = match &case.answer {
        Answer::Accepted(value, _) => Said::Accepted(shape(format, &without_date_time(value))?),
        Answer::Reason(reason, index) => {
            let Some(index) = index else {
                return Err(format!("states {reason} with no index, which a read has"));
            };
            let index = byte_index(units, &text, *index)?;
            // A case refused for a listed limit passes only if the refusal is of the limit kind.
            match limits().contains(reason.as_str()) {
                true => Said::Limit(limit_named(reason)?, index),
                false => Said::Reason(reason_named(format, reason)?, index),
            }
        }
        Answer::Constraint(constraint) => Said::Constraint(constraint_named(format, constraint)?),
        Answer::Options | Answer::Written(_) => return Err("states no answer to a read".into()),
    };
    let accepted = matches!(expected, Said::Accepted(_));

    // The same text inside a larger one, read from a slice of it, as if it were all there is.
    // What stands before and after changes no answer, and an index counts from the slice. Each
    // ask puts every read of the format to the text and holds them to agree.
    let mut said = vec![("bytes", fmt.ask(&text)?)];
    for (before, after) in [
        ("", ""),
        ("A", "A"),
        ("0", "0"),
        ("-", "-"),
        ("T", "Z"),
        ("P", "S"),
        ("\u{e9}", "\u{e9}"),
        ("2026-01-01T", " "),
        ("5\u{1F600}", "00"),
    ] {
        let mut larger = before.as_bytes().to_vec();
        larger.extend(&text);
        larger.extend(after.as_bytes());
        let slice = &larger[before.len()..before.len() + text.len()];
        said.push(("a slice of bytes", fmt.ask(slice)?));
    }
    if let Some(text) = units {
        said.push(("text", fmt.ask(text)?));
        said.push(("owned text", fmt.ask(&text.to_owned())?));
    }
    // The standard format, its default and `FromStr`, of a case with no option.
    if case.options.is_empty() {
        let standard = Fmt::standard(format);
        if Fmt::built_with_no_option(format)? != standard {
            return Err("a format of no option is not the standard format".into());
        }
        if Fmt::default_of(format) != standard {
            return Err("the default format is not the standard format".into());
        }
        said.push(("the standard format", standard.ask(&text)?));
        // A count of seconds is an `i64`, whose `FromStr` is the host's and not this library's.
        if let (Some(text), false) = (units, format == "epoch-seconds") {
            said.push(("from_str", from_str(format, text)));
        }
    }
    for (entry, said) in said {
        let said = said_of(said);
        if said != expected {
            return Err(format!("{entry}: expected {expected:?}, answered {said:?}"));
        }
    }
    match (&case.answer, &expected) {
        (Answer::Accepted(stated, written), Said::Accepted(_)) => {
            let written = written.as_deref().ok_or("states no written text")?;
            let value = fmt
                .ask(&text)?
                .map_err(|error| format!("the read refuses an accepted text: {error:?}"))?;
            accepted_asks(&fmt, &value, written, z_reading_of(&case.options)?)?;
            if let Val::Seconds(seconds) = value {
                date_time_asks(seconds, stated)?;
            }
            if let Some(text) = units {
                write_str_asks(&fmt, text, true)?;
            }
        }
        (Answer::Constraint(_), Said::Constraint(_)) => {
            judge_constraint(format, &case.options, &fmt, &text)?;
        }
        _ => {}
    }
    // A text that is refused is refused by its write as given, with the read's error.
    if let (Some(text), false) = (units, accepted) {
        write_str_asks(&fmt, text, false)?;
    }
    Ok(Asking::Asked)
}

/// The accepted answer as `shape` judges it: a count's `date_time` is asked by [`date_time_asks`].
fn without_date_time(value: &Value) -> Value {
    let mut value = value.clone();
    if let Value::Object(members) = &mut value {
        members.remove("date_time");
    }
    value
}

/// The conversion of a count to a date-time of the unknown offset, where the case states one: the
/// date-time's text, as the date-time's writer writes it with no option, is the case's, and its
/// instant is the count's. A count past the years 0000 to 9999 converts to none.
fn date_time_asks(seconds: i64, stated: &Value) -> Result<(), String> {
    let converted = OffsetDateTime::from_epoch_seconds(seconds);
    let in_range = (-62_167_219_200..=253_402_300_799).contains(&seconds);
    match (&converted, in_range) {
        (Ok(date_time), true) => {
            if date_time.epoch_nanoseconds() != i128::from(seconds) * 1_000_000_000
                || !date_time.time().unknown_offset()
            {
                return Err(format!("the count {seconds} converts to {date_time:?}"));
            }
        }
        (Err(RangeError::Year), false) => {}
        _ => return Err(format!("the count {seconds} converts to {converted:?}")),
    }
    match stated.get("date_time") {
        None => Ok(()),
        Some(Value::String(text)) => {
            let date_time = converted.map_err(|error| format!("no date-time: {error:?}"))?;
            let mut written = String::new();
            OffsetDateTimeFormat::STANDARD
                .write(&mut written, date_time)
                .map_err(|error| format!("the date-time is not written: {error:?}"))?;
            if written == *text {
                Ok(())
            } else {
                Err(format!(
                    "expected the date-time {text}, converted to {written}"
                ))
            }
        }
        Some(other) => Err(format!("date_time is {other}, no string")),
    }
}

/// The questions that every accepted case asks of its value's write.
fn accepted_asks(fmt: &Fmt, value: &Val, written: &str, z_reading: ZReading) -> Result<(), String> {
    // The case's own format writes the value as the case states, but where a length judges the
    // spelling: a text read under a `max_length` may spell a value that writes longer.
    match fmt.write(value)? {
        Ok(text) if text == written => {}
        Ok(text) => return Err(format!("expected the text {written}, wrote {text}")),
        Err(
            Refusal::Span(SpanParserError::Length { count, .. })
            | Refusal::DateTime(DateTimeParserError::Length { count, .. }),
        ) => {
            let held = fmt.ask(written.as_bytes())?;
            if !is_length(&held) || usize::try_from(count) != Ok(written.len()) {
                return Err(format!(
                    "the write is refused for its length, {count}, and the text {written} is not"
                ));
            }
        }
        Err(error) => return Err(format!("the write of a value read refuses it: {error:?}")),
    }
    // The format of the greatest length writes it as the case states, every way.
    let permissive = Fmt::permissive(value, z_reading);
    match permissive.write(value)? {
        Ok(text) if text == written => {}
        other => return Err(format!("expected the text {written}, wrote {other:?}")),
    }
    // `Display` is the write of the default reading of `Z`.
    let shown = value.to_string();
    let standard = Fmt::permissive(value, ZReading::default())
        .write(value)?
        .map_err(|error| format!("the standard write refuses a value read: {error:?}"))?;
    if shown != standard {
        return Err(format!(
            "Display wrote {shown}, and the standard write {standard}"
        ));
    }
    // The text written reads as the same value, whatever the case's options, and is written the
    // same.
    let again = permissive
        .ask(written.as_bytes())?
        .map_err(|error| format!("the text written does not read: {error:?}"))?;
    if again != *value {
        return Err("the text written reads as another value".into());
    }
    Ok(())
}

/// Whether a read is refused for its length.
fn is_length(read: &Read) -> bool {
    matches!(
        read,
        Err(Refusal::Span(SpanParserError::Length { .. })
            | Refusal::DateTime(DateTimeParserError::Length { .. }))
    )
}

/// A write of the text as given: appended as it is where the read reads it, and refused with the
/// read's error where it does not, with nothing appended.
fn write_str_asks(fmt: &Fmt, text: &str, accepted: bool) -> Result<(), String> {
    let read = fmt.ask(text.as_bytes())?;
    let written = fmt.write_str(text)?;
    match (read, written) {
        (Ok(_), Ok(appended)) if accepted && appended == text => Ok(()),
        (Err(read), Err(write)) if !accepted && read == write => Ok(()),
        (read, write) => Err(format!(
            "the write of the text as given answered {write:?}, and its read {read:?}"
        )),
    }
}

/// A value of a case that writes: made from its fields, written as the case says, by value and by
/// its parts, through the format of the greatest bound, since a write is held to its format's
/// bounds and the case states none.
fn judge_value_written(
    format: &str,
    fields: &Map<String, Value>,
    case: &Case,
) -> Result<Asking, String> {
    let Answer::Written(written) = &case.answer else {
        return Err("is a value that the writer refuses, a capability the port lacks".into());
    };
    // A write takes the reading of `Z` and no other option.
    if case.options.keys().any(|name| name != "z_reading") {
        return Err("is a value with options, which a write takes none of but `z_reading`".into());
    }
    let z_reading = z_reading_of(&case.options)?;
    let value = make_value(format, fields)?;
    let permissive = Fmt::permissive(&value, z_reading);
    // A count is written by no format past the widest bounds a format may have. The writer of the
    // integer held to no bound is the host's, `i64`'s `Display`, which writes the same text; the
    // format of the widest bounds refuses the count for its bound.
    if let Val::Seconds(seconds) = value {
        if seconds.to_string() != *written {
            return Err(format!(
                "expected the text {written}, Display wrote {seconds}"
            ));
        }
        if !(-999_999_999_999_999..=999_999_999_999_999).contains(&seconds) {
            return match permissive.write(&value)? {
                Err(Refusal::DateTime(DateTimeParserError::Bound { .. })) => Ok(Asking::Asked),
                other => Err(format!(
                    "a count past the widest bounds is written: {other:?}"
                )),
            };
        }
    }
    match permissive.write(&value)? {
        Ok(text) if text == *written => {}
        other => return Err(format!("expected the text {written}, wrote {other:?}")),
    }
    let again = permissive
        .ask(written.as_bytes())?
        .map_err(|error| format!("the text written does not read: {error:?}"))?;
    // A value made from fields as the library holds them is one a read gives, the mark of the
    // unknown offset among them, since it is read under the reading that wrote it.
    if again != value {
        return Err("the text written reads as another value".into());
    }
    Ok(Asking::Asked)
}

/// The value that the fields make, as a caller who holds them would make it.
fn make_value(format: &str, fields: &Map<String, Value>) -> Result<Val, String> {
    if format == "epoch-seconds" {
        // A value to be written is whole seconds and a fraction after them. One with a fraction
        // is the capability `FRACTION`, which the port lacks and skips; a count is its seconds.
        if let Some(unknown) = fields
            .keys()
            .find(|key| !matches!(key.as_str(), "seconds" | "nanosecond"))
        {
            return Err(format!(
                "states the member {unknown}, which the contract does not name"
            ));
        }
        let whole = |name: &str| {
            fields
                .get(name)
                .and_then(Value::as_i64)
                .ok_or(format!("{name} is no whole number"))
        };
        if whole("nanosecond")? != 0 {
            return Err("a value with a fraction of a second, which an i64 cannot hold".into());
        }
        return Ok(Val::Seconds(whole("seconds")?));
    }
    let shaped = shape(format, &Value::Object(fields.clone()))?;
    let int = |name: &str| match shaped.get(name) {
        Some(Item::Int(number)) => Ok(*number),
        other => Err(format!("{name} is {other:?}")),
    };
    let date = || -> Result<Date, String> {
        Date::new(
            u16::try_from(int("year")?).map_err(|e| e.to_string())?,
            u8::try_from(int("month")?).map_err(|e| e.to_string())?,
            u8::try_from(int("day")?).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    };
    let time = || -> Result<OffsetTime, String> {
        let unknown = matches!(shaped.get("unknown_offset"), Some(Item::Bool(true)));
        OffsetTime::new(
            u8::try_from(int("hour")?).map_err(|e| e.to_string())?,
            u8::try_from(int("minute")?).map_err(|e| e.to_string())?,
            u8::try_from(int("second")?).map_err(|e| e.to_string())?,
            u32::try_from(int("nanosecond")?).map_err(|e| e.to_string())?,
            i16::try_from(int("offset_minutes")?).map_err(|e| e.to_string())?,
            unknown,
        )
        .map_err(|e| e.to_string())
    };
    Ok(match format {
        "date" => Val::Date(date()?),
        "time" => Val::Time(time()?),
        "date-time" => Val::DateTime(OffsetDateTime::new(date()?, time()?)),
        "duration" => {
            let Some(Item::Text(count)) = shaped.get("nanoseconds") else {
                return Err("states no nanoseconds".into());
            };
            let count: i64 = count.parse().map_err(|_| format!("{count} is no i64"))?;
            Val::Duration(Duration::from_nanoseconds(count).map_err(|e| e.to_string())?)
        }
        _ => Val::Period(Period::from_months(
            i32::try_from(int("months")?).map_err(|e| e.to_string())?,
        )),
    })
}

/// The reading of `Z` that a case's options name, or the default.
fn z_reading_of(options: &Map<String, Value>) -> Result<ZReading, String> {
    match options.get("z_reading") {
        None => Ok(ZReading::default()),
        Some(Value::String(name)) if name == "rfc9557" => Ok(ZReading::Rfc9557),
        Some(Value::String(name)) if name == "rfc3339" => Ok(ZReading::Rfc3339),
        Some(other) => Err(format!("z_reading is {other}, which is none of the two")),
    }
}

/// What a format refuses to read, it refuses to write, with the same error: the text is read with
/// the options on the text alone, and its value written by a format of the case's options on the
/// value and the greatest length, whose refusal is the case's read's. A constraint on the text,
/// `min_length` or `max_length`, is of no value.
fn judge_constraint(
    format: &str,
    options: &Map<String, Value>,
    fmt: &Fmt,
    text: &[u8],
) -> Result<(), String> {
    let read = fmt.ask(text)?;
    if is_length(&read) {
        return Ok(());
    }
    let keep = |on_the_text: bool| -> Map<String, Value> {
        options
            .iter()
            .filter(|(option, _)| {
                let of_the_text = matches!(
                    option.as_str(),
                    "min_length"
                        | "max_length"
                        | "z_reading"
                        | "allow_leading_zeros"
                        | "max_digits"
                );
                of_the_text == on_the_text || option.as_str() == "z_reading"
            })
            .map(|(option, value)| (option.clone(), value.clone()))
            .collect()
    };
    let mut on_the_text = keep(true);
    if format == "epoch-seconds" {
        // A count is read again under the widest bounds, since the default range would refuse it
        // again; one past them is given by no read, and no judgement is asked.
        on_the_text.insert("min".into(), json!(-999_999_999_999_999_i64));
        on_the_text.insert("max".into(), json!(999_999_999_999_999_i64));
    }
    let Made::Format(reader) = make(format, &on_the_text)? else {
        return Err("the options on the text make no format".into());
    };
    let value = match reader.ask(text)? {
        Ok(value) => value,
        Err(Refusal::DateTime(DateTimeParserError::Bound { .. })) if format == "epoch-seconds" => {
            return Ok(());
        }
        Err(error) => {
            return Err(format!(
                "the text does not read without the value's options: {error:?}"
            ));
        }
    };
    let mut on_the_value = keep(false);
    if matches!(format, "duration" | "period" | "epoch-seconds") {
        on_the_value.insert("max_length".into(), json!(512));
    }
    let Made::Format(writer) = make(format, &on_the_value)? else {
        return Err("the options on the value make no format".into());
    };
    match (writer.write(&value)?, read) {
        (Err(write), Err(read)) if write == read => Ok(()),
        (write, read) => Err(format!(
            "the write of the value answered {write:?}, and the read of its text {read:?}"
        )),
    }
}

/// The suite counts code points, and the library counts the bytes of a text, which is the same
/// text as UTF-8 or the octets of a case that states some.
fn byte_index(text: Option<&str>, octets: &[u8], index: usize) -> Result<usize, String> {
    match text {
        Some(text) => {
            if index > text.chars().count() {
                return Err(format!(
                    "states the index {index}, past the end of its text"
                ));
            }
            Ok(text.chars().take(index).map(char::len_utf8).sum())
        }
        None if index > octets.len() => Err(format!(
            "states the index {index}, past the end of its octets"
        )),
        None => Ok(index),
    }
}

fn make(format: &str, options: &Map<String, Value>) -> Result<Made, String> {
    let mut made = Options::default();
    let mut unspeakable = false;
    let takes = |name: &str| -> bool {
        match name {
            "min" | "exclusive_min" | "max" | "exclusive_max" => true,
            "min_length" | "max_length" => {
                matches!(format, "duration" | "period" | "epoch-seconds")
            }
            "multiple_of" => matches!(format, "duration" | "period"),
            "allow_leading_zeros" | "max_digits" => format == "epoch-seconds",
            "fraction_digits" => matches!(format, "time" | "date-time" | "duration"),
            "z_reading" => matches!(format, "time" | "date-time"),
            _ => false,
        }
    };
    for (name, value) in options {
        let known = matches!(
            name.as_str(),
            "min_length"
                | "max_length"
                | "fraction_digits"
                | "min"
                | "exclusive_min"
                | "max"
                | "exclusive_max"
                | "multiple_of"
                | "z_reading"
                | "allow_leading_zeros"
                | "max_digits"
        );
        if !known {
            return Err(format!(
                "has the option {name}, which this reader does not know"
            ));
        }
        if !takes(name) {
            return Err(format!(
                "has the option {name}, which {format} does not take"
            ));
        }
        match name.as_str() {
            "allow_leading_zeros" => {
                let flag = value.as_bool().ok_or(format!("{name} is no boolean"))?;
                made.allow_leading_zeros = Some(flag);
            }
            "min_length" | "max_length" | "fraction_digits" | "max_digits" => {
                let number = value.as_i64().ok_or(format!("{name} is no whole number"))?;
                // A number below 0, which no `u64` holds, cannot be given: the port is not asked
                // it, and so refuses it.
                let Ok(number) = u64::try_from(number) else {
                    unspeakable = true;
                    continue;
                };
                match name.as_str() {
                    "min_length" => made.min_length = Some(number),
                    "max_length" => made.max_length = Some(number),
                    "max_digits" => made.max_digits = Some(number),
                    _ => made.fraction_digits = Some(number),
                }
            }
            "z_reading" => made.z_reading = Some(z_reading_of(options)?),
            bound => {
                // A count's bound is a whole number, held as its text here; another's is a text
                // of its format.
                let text = match (format, value) {
                    ("epoch-seconds", Value::Number(number)) if number.is_i64() => {
                        Some(number.to_string())
                    }
                    ("epoch-seconds", _) => return Err(format!("{name} is no whole number")),
                    (_, Value::String(text)) => Some(text.clone()),
                    _ => return Err(format!("{name} is no text of the format")),
                };
                match bound {
                    "min" => made.min = text,
                    "exclusive_min" => made.exclusive_min = text,
                    "max" => made.max = text,
                    "exclusive_max" => made.exclusive_max = text,
                    _ => made.multiple_of = text,
                }
            }
        }
    }
    if unspeakable {
        return Ok(Made::Unspeakable);
    }
    Ok(match format_of(format, &made)? {
        Ok(fmt) => Made::Format(fmt),
        Err(_) => Made::Refused,
    })
}

/// The bound that a text states, read with the greatest `max_length` since a bound is of the
/// format and no text of a length.
fn bound(format: &str, text: &str) -> Result<Val, String> {
    let permissive = match format {
        "date" => Fmt::Date(DateFormat::STANDARD),
        "time" => Fmt::Time(OffsetTimeFormat::STANDARD),
        "date-time" => Fmt::DateTime(OffsetDateTimeFormat::STANDARD),
        "duration" => Fmt::Duration(
            DurationFormat::builder()
                .max_length(512)
                .build()
                .map_err(|e| e.to_string())?,
        ),
        _ => Fmt::Period(
            PeriodFormat::builder()
                .max_length(512)
                .build()
                .map_err(|e| e.to_string())?,
        ),
    };
    permissive
        .ask(text.as_bytes())?
        .map_err(|error| format!("the bound {text} does not read: {error:?}"))
}

/// The format that the options make, or the options' refusal. A bound that is no text of the
/// format is a fault of the suite.
fn format_of(format: &str, options: &Options) -> Result<Result<Fmt, BuildError>, String> {
    macro_rules! build {
        ($builder:expr, $take:path) => {{
            let mut builder = $builder;
            if let Some(text) = &options.min {
                builder = builder.min(take!($take, bound(format, text)?));
            }
            if let Some(text) = &options.exclusive_min {
                builder = builder.exclusive_min(take!($take, bound(format, text)?));
            }
            if let Some(text) = &options.max {
                builder = builder.max(take!($take, bound(format, text)?));
            }
            if let Some(text) = &options.exclusive_max {
                builder = builder.exclusive_max(take!($take, bound(format, text)?));
            }
            builder
        }};
    }
    macro_rules! take {
        ($variant:path, $val:expr) => {
            match $val {
                $variant(value) => value,
                other => return Err(format!("a bound of another type: {other:?}")),
            }
        };
    }
    macro_rules! digits {
        ($builder:ident) => {
            if let Some(digits) = options.fraction_digits {
                $builder = $builder.fraction_digits(digits);
            }
        };
    }
    macro_rules! z {
        ($builder:ident) => {
            if let Some(z_reading) = options.z_reading {
                $builder = $builder.z_reading(z_reading);
            }
        };
    }
    macro_rules! spans {
        ($builder:ident, $variant:path) => {
            if let Some(min) = options.min_length {
                $builder = $builder.min_length(min);
            }
            if let Some(max) = options.max_length {
                $builder = $builder.max_length(max);
            }
            if let Some(text) = &options.multiple_of {
                $builder = $builder.multiple_of(take!($variant, bound(format, text)?));
            }
        };
    }
    Ok(match format {
        "date" => {
            let builder = build!(DateFormat::builder(), Val::Date);
            builder.build().map(Fmt::Date)
        }
        "time" => {
            let mut builder = build!(OffsetTimeFormat::builder(), Val::Time);
            digits!(builder);
            z!(builder);
            builder.build().map(Fmt::Time)
        }
        "date-time" => {
            let mut builder = build!(OffsetDateTimeFormat::builder(), Val::DateTime);
            digits!(builder);
            z!(builder);
            builder.build().map(Fmt::DateTime)
        }
        "duration" => {
            let mut builder = build!(DurationFormat::builder(), Val::Duration);
            digits!(builder);
            spans!(builder, Val::Duration);
            builder.build().map(Fmt::Duration)
        }
        "epoch-seconds" => {
            let count = |text: &String| -> Result<i64, String> {
                text.parse()
                    .map_err(|_| format!("the bound {text} is no i64"))
            };
            let mut builder = EpochSecondsFormat::builder();
            if let Some(allow) = options.allow_leading_zeros {
                builder = builder.allow_leading_zeros(allow);
            }
            if let Some(digits) = options.max_digits {
                builder = builder.max_digits(digits);
            }
            if let Some(min) = options.min_length {
                builder = builder.min_length(min);
            }
            if let Some(max) = options.max_length {
                builder = builder.max_length(max);
            }
            if let Some(text) = &options.min {
                builder = builder.min(count(text)?);
            }
            if let Some(text) = &options.exclusive_min {
                builder = builder.exclusive_min(count(text)?);
            }
            if let Some(text) = &options.max {
                builder = builder.max(count(text)?);
            }
            if let Some(text) = &options.exclusive_max {
                builder = builder.exclusive_max(count(text)?);
            }
            builder.build().map(Fmt::EpochSeconds)
        }
        _ => {
            let mut builder = build!(PeriodFormat::builder(), Val::Period);
            spans!(builder, Val::Period);
            builder.build().map(Fmt::Period)
        }
    })
}

/// Each read of a format, and the read's errors.
type Read = Result<Val, Refusal>;

impl Fmt {
    fn standard(format: &str) -> Fmt {
        match format {
            "date" => Fmt::Date(DateFormat::STANDARD),
            "time" => Fmt::Time(OffsetTimeFormat::STANDARD),
            "date-time" => Fmt::DateTime(OffsetDateTimeFormat::STANDARD),
            "duration" => Fmt::Duration(DurationFormat::STANDARD),
            "epoch-seconds" => Fmt::EpochSeconds(EpochSecondsFormat::STANDARD),
            _ => Fmt::Period(PeriodFormat::STANDARD),
        }
    }

    fn default_of(format: &str) -> Fmt {
        match format {
            "date" => Fmt::Date(DateFormat::default()),
            "time" => Fmt::Time(OffsetTimeFormat::default()),
            "date-time" => Fmt::DateTime(OffsetDateTimeFormat::default()),
            "duration" => Fmt::Duration(DurationFormat::default()),
            "epoch-seconds" => Fmt::EpochSeconds(EpochSecondsFormat::default()),
            _ => Fmt::Period(PeriodFormat::default()),
        }
    }

    fn built_with_no_option(format: &str) -> Result<Fmt, String> {
        let built = format_of(format, &Options::default())?;
        built.map_err(|error| error.to_string())
    }

    /// A format that admits the text of any value that it can write, for the text written to be
    /// read back: of the reading of `Z` given and the greatest length.
    fn permissive(value: &Val, z_reading: ZReading) -> Fmt {
        match value {
            Val::Date(_) => Fmt::Date(DateFormat::STANDARD),
            Val::Time(_) => Fmt::Time(
                OffsetTimeFormat::builder()
                    .z_reading(z_reading)
                    .build()
                    .expect("a format of one option"),
            ),
            Val::DateTime(_) => Fmt::DateTime(
                OffsetDateTimeFormat::builder()
                    .z_reading(z_reading)
                    .build()
                    .expect("a format of one option"),
            ),
            Val::Duration(_) => Fmt::Duration(
                DurationFormat::builder()
                    .max_length(512)
                    .build()
                    .expect("a format of one option"),
            ),
            Val::Period(_) => Fmt::Period(
                PeriodFormat::builder()
                    .max_length(512)
                    .build()
                    .expect("a format of one option"),
            ),
            Val::Seconds(_) => Fmt::EpochSeconds(
                EpochSecondsFormat::builder()
                    .max_length(512)
                    .min(-999_999_999_999_999)
                    .max(999_999_999_999_999)
                    .build()
                    .expect("a format of the widest bounds"),
            ),
        }
    }

    /// Every read of the format, held to agree: `read`, `try_read`, `read_str`, `try_read_str`,
    /// `read_value`, `try_read_value`, the narrower read of a duration and a period and its quiet
    /// form, and `is_valid`. The answer is `read`'s; a disagreement is the failure.
    fn ask<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<Read, String> {
        let calls = Cell::new(0usize);
        let count = || calls.set(calls.get() + 1);
        macro_rules! reads {
            ($format:expr, $wrap:path, $of:expr) => {{
                let format = $format;
                let of = $of;
                (
                    format.read(text).map($wrap).map_err(Refusal::from),
                    format.try_read(text).map($wrap),
                    format.is_valid(text),
                    format
                        .read_str(text)
                        .map(str::as_bytes)
                        .map_err(Refusal::from),
                    format.try_read_str(text).map(str::as_bytes),
                    format.read_value(text, of).map_err(Refusal::from),
                    format.try_read_value(text, of),
                )
            }};
        }
        let mut narrow: Option<(Read, Option<Val>)> = None;
        let (read, quiet, valid, as_given, quiet_given, by_value, quiet_value) = match *self {
            Fmt::Date(format) => reads!(format, Val::Date, |year, month, day| {
                count();
                Val::Date(Date::new(year, month, day).unwrap())
            }),
            Fmt::Time(format) => reads!(format, Val::Time, |h, m, s, n, o, u| {
                count();
                Val::Time(OffsetTime::new(h, m, s, n, o, u).unwrap())
            }),
            Fmt::DateTime(format) => {
                reads!(format, Val::DateTime, |y, mo, d, h, mi, s, n, o, u| {
                    count();
                    Val::DateTime(OffsetDateTime::new(
                        Date::new(y, mo, d).unwrap(),
                        OffsetTime::new(h, mi, s, n, o, u).unwrap(),
                    ))
                })
            }
            Fmt::Duration(format) => {
                let of = |count: i64| Val::Duration(Duration::from_nanoseconds(count).unwrap());
                narrow = Some((
                    format.read_i64(text).map(of).map_err(Refusal::from),
                    format.try_read_i64(text).map(of),
                ));
                reads!(format, Val::Duration, |nanoseconds| {
                    count();
                    of(nanoseconds)
                })
            }
            Fmt::Period(format) => {
                let of = |months: i32| Val::Period(Period::from_months(months));
                narrow = Some((
                    format.read_i32(text).map(of).map_err(Refusal::from),
                    format.try_read_i32(text).map(of),
                ));
                reads!(format, Val::Period, |months| {
                    count();
                    of(months)
                })
            }
            Fmt::EpochSeconds(format) => reads!(format, Val::Seconds, |seconds| {
                count();
                Val::Seconds(seconds)
            }),
        };
        let fault = |what: &str| {
            Err(format!(
                "{what} disagrees with read, which answered {read:?}"
            ))
        };
        if quiet != read.clone().ok() {
            return fault("try_read");
        }
        if valid != read.is_ok() {
            return fault("is_valid");
        }
        // `read_str` answers the very text given, borrowed.
        match (&as_given, &read) {
            (Ok(given), Ok(_)) if core::ptr::eq(*given, text.as_ref()) => {}
            (Err(given), Err(error)) if given == error => {}
            _ => return fault("read_str"),
        }
        if quiet_given != as_given.clone().ok() {
            return fault("try_read_str");
        }
        if by_value != read || quiet_value != read.clone().ok() {
            return fault("read_value");
        }
        // The function is called once by each of the two reads of a value, after the text is
        // judged, and never for a text refused.
        if calls.get() != 2 * usize::from(read.is_ok()) {
            return Err(format!(
                "read_value called its function {} times",
                calls.get()
            ));
        }
        if let Some((narrow, quiet_narrow)) = narrow {
            if narrow != read || quiet_narrow != read.clone().ok() {
                return fault("the narrower read");
            }
        }
        Ok(read)
    }

    /// The write of a value, by value and by its parts, into a `String` and a `Vec<u8>` that each
    /// hold a text already, held to agree with each other and with `is_writable` and
    /// `is_writable_parts`. A refused write appends nothing.
    fn write(&self, value: &Val) -> Result<Result<String, Refusal>, String> {
        let mut answers: Vec<(Result<(), Refusal>, String)> = Vec::new();
        let mut checks = Vec::new();
        macro_rules! into_both {
            ($write:expr) => {{
                let mut text = String::from("before ");
                let answer = $write(&mut text).map_err(Refusal::from);
                answers.push((answer, text));
                let mut octets = b"before ".to_vec();
                let answer = $write(&mut octets).map_err(Refusal::from);
                answers.push((answer, String::from_utf8(octets).expect("UTF-8")));
            }};
        }
        match (*self, *value) {
            (Fmt::Date(format), Val::Date(date)) => {
                into_both!(|sink| format.write(sink, date));
                into_both!(|sink| format.write_parts(sink, date.year(), date.month(), date.day()));
                checks.push(format.is_writable(date));
                checks.push(format.is_writable_parts(date.year(), date.month(), date.day()));
            }
            (Fmt::Time(format), Val::Time(time)) => {
                let (h, m, s, n, o, u) = time_parts(time);
                into_both!(|sink| format.write(sink, time));
                into_both!(|sink| format.write_parts(sink, h, m, s, n, o, u));
                checks.push(format.is_writable(time));
                checks.push(format.is_writable_parts(h, m, s, n, o, u));
            }
            (Fmt::DateTime(format), Val::DateTime(date_time)) => {
                let date = date_time.date();
                let (y, mo, d) = (date.year(), date.month(), date.day());
                let (h, mi, s, n, o, u) = time_parts(date_time.time());
                into_both!(|sink| format.write(sink, date_time));
                into_both!(|sink| format.write_parts(sink, y, mo, d, h, mi, s, n, o, u));
                checks.push(format.is_writable(date_time));
                checks.push(format.is_writable_parts(y, mo, d, h, mi, s, n, o, u));
            }
            (Fmt::Duration(format), Val::Duration(duration)) => {
                into_both!(|sink| format.write(sink, duration));
                into_both!(|sink| format.write_parts(sink, duration.nanoseconds()));
                checks.push(format.is_writable(duration));
                checks.push(format.is_writable_parts(duration.nanoseconds()));
            }
            (Fmt::Period(format), Val::Period(period)) => {
                into_both!(|sink| format.write(sink, period));
                into_both!(|sink| format.write_parts(sink, period.months()));
                checks.push(format.is_writable(period));
                checks.push(format.is_writable_parts(period.months()));
            }
            // A count's parts are the count: its one write is of the `i64`.
            (Fmt::EpochSeconds(format), Val::Seconds(seconds)) => {
                into_both!(|sink| format.write(sink, seconds));
                checks.push(format.is_writable(seconds));
            }
            _ => return Err("a value of another type".into()),
        }
        let (first, text) = &answers[0];
        for (answer, other) in &answers {
            if answer != first || other != text {
                return Err(format!("the writes disagree: {answers:?}"));
            }
        }
        if checks.iter().any(|check| *check != first.is_ok()) {
            return Err(format!(
                "a check of the write disagrees with it: {checks:?}"
            ));
        }
        let appended = text.strip_prefix("before ").expect("the text held before");
        Ok(match first {
            Ok(()) => Ok(appended.to_owned()),
            Err(_) if !appended.is_empty() => {
                return Err(format!("a refused write appended {appended}"));
            }
            Err(error) => Err(error.clone()),
        })
    }

    /// The write of a text as given, into a `String` and a `Vec<u8>`, held to agree with each other
    /// and with `is_writable_str`.
    fn write_str(&self, text: &str) -> Result<Result<String, Refusal>, String> {
        macro_rules! both {
            ($format:expr) => {{
                let format = $format;
                let mut sink = String::from("before ");
                let answer = format.write_str(&mut sink, text).map_err(Refusal::from);
                let mut octets = b"before ".to_vec();
                let octet_answer = format.write_str(&mut octets, text).map_err(Refusal::from);
                if answer != octet_answer || sink.as_bytes() != octets {
                    return Err("write_str into text and into octets disagree".into());
                }
                if format.is_writable_str(text) != answer.is_ok() {
                    return Err("is_writable_str disagrees with write_str".into());
                }
                let appended = sink.strip_prefix("before ").expect("the text held before");
                match answer {
                    Ok(()) => Ok(appended.to_owned()),
                    Err(_) if !appended.is_empty() => {
                        return Err(format!("a refused write appended {appended}"));
                    }
                    Err(error) => Err(error),
                }
            }};
        }
        Ok(match *self {
            Fmt::Date(format) => both!(format),
            Fmt::Time(format) => both!(format),
            Fmt::DateTime(format) => both!(format),
            Fmt::Duration(format) => both!(format),
            Fmt::Period(format) => both!(format),
            Fmt::EpochSeconds(format) => both!(format),
        })
    }
}

fn time_parts(time: OffsetTime) -> (u8, u8, u8, u32, i16, bool) {
    (
        time.hour(),
        time.minute(),
        time.second(),
        time.nanosecond(),
        time.offset_minutes(),
        time.unknown_offset(),
    )
}

fn from_str(format: &str, text: &str) -> Read {
    Ok(match format {
        "date" => text.parse::<Date>()?.into(),
        "time" => text.parse::<OffsetTime>()?.into(),
        "date-time" => text.parse::<OffsetDateTime>()?.into(),
        "duration" => text.parse::<Duration>()?.into(),
        _ => text.parse::<Period>()?.into(),
    })
}

fn said_of(answer: Read) -> Said {
    match answer {
        Ok(value) => Said::Accepted(value.fields()),
        Err(Refusal::DateTime(DateTimeParserError::Syntax { reason, index, .. })) => {
            Said::Reason(date_time_reason(reason), index)
        }
        Err(Refusal::Span(SpanParserError::Syntax { reason, index, .. })) => {
            Said::Reason(span_reason(reason), index)
        }
        Err(Refusal::DateTime(DateTimeParserError::Limit { limit, index, .. }))
        | Err(Refusal::Span(SpanParserError::Limit { limit, index, .. })) => {
            Said::Limit(limit_name(limit), index)
        }
        Err(Refusal::DateTime(DateTimeParserError::Bound { constraint, .. }))
        | Err(Refusal::DateTime(DateTimeParserError::Length { constraint, .. }))
        | Err(Refusal::Span(SpanParserError::Bound { constraint, .. }))
        | Err(Refusal::Span(SpanParserError::Length { constraint, .. })) => {
            Said::Constraint(constraint_name(constraint))
        }
        Err(Refusal::DateTime(DateTimeParserError::FractionDigits { .. }))
        | Err(Refusal::Span(SpanParserError::FractionDigits { .. })) => {
            Said::Constraint("fraction_digits")
        }
        Err(Refusal::DateTime(other)) => panic!("{other:?} is no refusal of a read"),
        Err(Refusal::Span(other)) => panic!("{other:?} is no refusal of a read"),
    }
}

/// The limits that the hub's README lists, which is read once.
fn limits() -> &'static std::collections::BTreeSet<String> {
    static LIMITS: std::sync::OnceLock<std::collections::BTreeSet<String>> =
        std::sync::OnceLock::new();
    LIMITS.get_or_init(|| {
        let directory = suite::directory("ltr8-datetime", "LTR8_HUB_DATETIME");
        let contract = std::fs::read_to_string(directory.join("README.md")).expect("a README");
        suite::limits_of(&contract)
    })
}

fn limit_name(limit: Limit) -> &'static str {
    match limit {
        Limit::FractionLength => "FRACTION_LENGTH",
        Limit::Magnitude => "MAGNITUDE",
        Limit::MonthsRange => "MONTHS_RANGE",
        other => panic!("{other:?} is no limit of the suite"),
    }
}

fn limit_named(name: &str) -> Result<&'static str, String> {
    ["FRACTION_LENGTH", "MAGNITUDE", "MONTHS_RANGE"]
        .into_iter()
        .find(|known| *known == name)
        .ok_or_else(|| format!("{name} is no limit this reader knows"))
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
        other => panic!("{other:?} is no reason of the suite"),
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
        other => panic!("{other:?} is no reason of the suite"),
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
        other => panic!("{other:?} is no option of the suite"),
    }
}

const DATE_TIME_REASONS: [&str; 13] = [
    "DIGIT",
    "SEPARATOR",
    "OFFSET",
    "END",
    "TRAILING",
    "MONTH",
    "DAY",
    "HOUR",
    "MINUTE",
    "SECOND",
    "LEAP_SECOND",
    "OFFSET_HOUR",
    "OFFSET_MINUTE",
];

const SPAN_REASONS: [&str; 7] = [
    "DIGIT",
    "DESIGNATOR",
    "COMPONENT",
    "ORDER",
    "END",
    "TRAILING",
    "EMPTY",
];

fn reason_named(format: &str, name: &str) -> Result<&'static str, String> {
    let known: &[&'static str] = match format {
        "duration" | "period" => &SPAN_REASONS,
        // A count has one reason of the form.
        "epoch-seconds" => &DATE_TIME_REASONS[..1],
        _ => &DATE_TIME_REASONS,
    };
    known
        .iter()
        .copied()
        .find(|known| *known == name)
        .ok_or(format!(
            "has the reason {name}, which this reader does not know of {format}"
        ))
}

fn constraint_named(format: &str, name: &str) -> Result<&'static str, String> {
    let known = [
        "min_length",
        "max_length",
        "fraction_digits",
        "min",
        "exclusive_min",
        "max",
        "exclusive_max",
        "multiple_of",
    ];
    let found = known
        .into_iter()
        .find(|known| *known == name)
        .ok_or(format!(
            "has the constraint {name}, which this reader does not know"
        ))?;
    let fits = match found {
        "min_length" | "max_length" => matches!(format, "duration" | "period" | "epoch-seconds"),
        "multiple_of" => matches!(format, "duration" | "period"),
        "fraction_digits" => matches!(format, "time" | "date-time" | "duration"),
        _ => true,
    };
    if fits {
        Ok(found)
    } else {
        Err(format!(
            "has the constraint {found}, which {format} does not have"
        ))
    }
}

/// The fields that `accepted` states for a format, each of its kind, and none other.
fn shape(format: &str, value: &Value) -> Result<Fields, String> {
    #[derive(Clone, Copy)]
    enum Kind {
        Int,
        Bool,
        Text,
    }
    let names: &[(&'static str, Kind)] = match format {
        "date" => &[
            ("year", Kind::Int),
            ("month", Kind::Int),
            ("day", Kind::Int),
        ],
        "time" => &[
            ("hour", Kind::Int),
            ("minute", Kind::Int),
            ("second", Kind::Int),
            ("nanosecond", Kind::Int),
            ("offset_minutes", Kind::Int),
            ("unknown_offset", Kind::Bool),
        ],
        "date-time" => &[
            ("year", Kind::Int),
            ("month", Kind::Int),
            ("day", Kind::Int),
            ("hour", Kind::Int),
            ("minute", Kind::Int),
            ("second", Kind::Int),
            ("nanosecond", Kind::Int),
            ("offset_minutes", Kind::Int),
            ("unknown_offset", Kind::Bool),
        ],
        "duration" => &[("nanoseconds", Kind::Text)],
        "epoch-seconds" => &[("seconds", Kind::Int), ("text", Kind::Text)],
        _ => &[("months", Kind::Int)],
    };
    let Value::Object(members) = value else {
        return Err(format!("{value} is no {format}"));
    };
    if let Some(unknown) = members
        .keys()
        .find(|key| !names.iter().any(|(name, _)| name == key))
    {
        return Err(format!(
            "states the member {unknown}, which the contract does not name"
        ));
    }
    let mut fields = Fields::new();
    for (name, kind) in names {
        let Some(member) = members.get(*name) else {
            return Err(format!("states no {name}"));
        };
        let item = match (kind, member) {
            (Kind::Int, member) => Item::Int(
                member
                    .as_i64()
                    .ok_or(format!("{name} is {member}, no whole number"))?,
            ),
            (Kind::Bool, Value::Bool(flag)) => Item::Bool(*flag),
            (Kind::Text, Value::String(text)) => Item::Text(text.clone()),
            (Kind::Bool, other) => return Err(format!("{name} is {other}, no boolean")),
            (Kind::Text, other) => return Err(format!("{name} is {other}, no string")),
        };
        fields.insert(name, item);
    }
    Ok(fields)
}
