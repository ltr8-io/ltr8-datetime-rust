//! Asks the library every case of the hub's conformance suite.

mod suite;

use std::collections::BTreeMap;
use std::path::Path;

use ltr8_datetime::{
    BuildError, Constraint, Date, DateParser, DateTimeParserError, DateTimeReason, Duration,
    DurationParser, Limit, OffsetDateTime, OffsetDateTimeParser, OffsetTime, OffsetTimeParser,
    Period, PeriodParser, SpanParserError, SpanReason, ZReading,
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

/// A value of any of the five types.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Val {
    Date(Date),
    Time(OffsetTime),
    DateTime(OffsetDateTime),
    Duration(Duration),
    Period(Period),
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
#[derive(Debug)]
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
        }
        fields
    }

    /// The text of the value under the reading of `Z` that a case's writer is given.
    fn text(&self, z_reading: ZReading) -> String {
        match self {
            Val::Date(value) => value.to_string(),
            Val::Time(value) => value.text(z_reading).to_string(),
            Val::DateTime(value) => value.text(z_reading).to_string(),
            Val::Duration(value) => value.to_string(),
            Val::Period(value) => value.to_string(),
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
    min_length: Option<usize>,
    max_length: Option<usize>,
    fraction_digits: Option<u8>,
    min: Option<String>,
    exclusive_min: Option<String>,
    max: Option<String>,
    exclusive_max: Option<String>,
    multiple_of: Option<String>,
    z_reading: Option<ZReading>,
}

/// A parser of any of the five types.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Parser {
    Date(DateParser),
    Time(OffsetTimeParser),
    DateTime(OffsetDateTimeParser),
    Duration(DurationParser),
    Period(PeriodParser),
}

/// How a case's options come out.
#[allow(clippy::large_enum_variant)] // built once a case, and dropped
enum Made {
    Parser(Parser),
    Refused,
    /// An option that a `usize` or a `u8` holds no value for, so that no program can give it.
    Unspeakable,
}

#[derive(Debug)]
enum Asking {
    Asked,
    Unspeakable,
}

/// The families of the suite and the cases of each, as the hub's README states them.
const FAMILIES: [(&str, usize); 26] = [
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
    ("first-fault", 35),
    ("fractions", 108),
    ("host-patterns", 322),
    ("host-values", 328),
    ("module-tables", 98),
    ("octets", 444),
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
const FORMATS: [(&str, usize); 5] = [
    ("date", 872),
    ("date-time", 1283),
    ("duration", 1061),
    ("period", 599),
    ("time", 1549),
];

/// The capabilities the port declares that it lacks, and the cases of each that the README's table
/// says the suite holds. `octets` is not among them: the port reads octets.
const DECLARED: [(&str, usize); 4] = [
    ("MAGNITUDE", 4),
    ("MONTHS_RANGE", 2),
    ("YEAR", 8),
    ("lone_surrogates", 20),
];

/// The capabilities that a case marks, by its content.
fn marks(case: &Case) -> Vec<&'static str> {
    let mut marked = Vec::new();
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
            // A reason that the writer does not refuse for is a fault, which `judge` reports.
            _ => {}
        }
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
        if let Some(lacked) = capabilities.iter().find(|name| **name != "octets") {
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
         {unspeakable} of those run state an option that a usize or a u8 cannot hold",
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
        (26, 5364, 5330, 34)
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
            ("MAGNITUDE", 4),
            ("MONTHS_RANGE", 2),
            ("YEAR", 8),
            ("lone_surrogates", 20),
            ("octets", 488),
        ])
    );
    assert_eq!(skipped, BTreeMap::from(DECLARED), "each skip is marked");
    for (name, count) in DECLARED {
        assert!(count > 0, "{name} marks a case");
    }
    assert_eq!(
        marked["octets"], 488,
        "the cases of octets are run, and none is skipped"
    );
    assert_eq!(
        unspeakable, 7,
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
        "date" | "time" | "date-time" | "duration" | "period"
    ) {
        return Err(format!(
            "is of the format {format}, which this reader does not know"
        ));
    }
    let parser = match (make(format, &case.options)?, &case.answer) {
        (Made::Parser(_), Answer::Options) => return Err("the options are not refused".into()),
        (Made::Parser(parser), _) => parser,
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
        Answer::Accepted(value, _) => Said::Accepted(shape(format, value)?),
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
    // What stands before and after changes no answer, and an index counts from the slice.
    let mut said = vec![("bytes", parser.parse(&text))];
    for (before, after) in [
        ("", ""),
        ("A", "A"),
        ("0", "0"),
        ("-", "-"),
        ("T", "Z"),
        ("P", "S"),
        ("\u{e9}", "\u{e9}"),
        ("2026-01-01T", " "),
    ] {
        let mut larger = before.as_bytes().to_vec();
        larger.extend(&text);
        larger.extend(after.as_bytes());
        let slice = &larger[before.len()..before.len() + text.len()];
        said.push(("a slice of bytes", parser.parse(slice)));
    }
    if let Some(text) = units {
        said.push(("text", parser.parse(text)));
        said.push(("owned text", parser.parse(&text.to_owned())));
    }
    // A plain read of a case with no option.
    if case.options.is_empty() {
        said.push(("the plain read of bytes", plain(format, &text)));
        if let Some(text) = units {
            said.push(("the plain read of a text", plain_text(format, text)));
            said.push(("from_str", from_str(format, text)));
        }
        let built = Parser::built_with_no_option(format)?;
        said.push(("a parser built with no option", built.parse(&text)));
        if built != Parser::any(format) {
            return Err("a parser of no option is not the parser of the plain reads".into());
        }
        if plain_is_valid(format, &text) != accepted {
            return Err(format!("the plain is_valid answered {}", !accepted));
        }
    }
    for (entry, said) in said {
        let said = said_of(said);
        if said != expected {
            return Err(format!("{entry}: expected {expected:?}, answered {said:?}"));
        }
    }
    if parser.is_valid(&text) != accepted {
        return Err(format!("is_valid answered {}", !accepted));
    }
    match (&case.answer, &expected) {
        (Answer::Accepted(_, written), Said::Accepted(_)) => {
            let written = written.as_deref().ok_or("states no written text")?;
            let value = parser
                .parse(&text)
                .map_err(|error| format!("the read refuses an accepted text: {error:?}"))?;
            accepted_asks(&parser, &value, written, z_reading_of(&case.options)?)?;
        }
        (Answer::Constraint(_), Said::Constraint(name)) => {
            judge_constraint(format, &case.options, &text, name)?;
        }
        _ => {}
    }
    Ok(Asking::Asked)
}

/// The questions that every accepted case asks.
fn accepted_asks(
    parser: &Parser,
    value: &Val,
    written: &str,
    z_reading: ZReading,
) -> Result<(), String> {
    if value.text(z_reading) != written {
        return Err(format!(
            "expected the text {written}, wrote {}",
            value.text(z_reading)
        ));
    }
    // The plain writer writes under RFC 9557's reading, whatever the parser's.
    if let Val::Time(time) = value {
        if time.to_string() != time.text(ZReading::Rfc9557).to_string() {
            return Err("the plain writer of a time is not RFC 9557's".into());
        }
    }
    if let Val::DateTime(date_time) = value {
        if date_time.to_string() != date_time.text(ZReading::Rfc9557).to_string() {
            return Err("the plain writer of a date-time is not RFC 9557's".into());
        }
    }
    if let Some(constraint) = parser.violation(value) {
        return Err(format!(
            "the judgement of the value read names {constraint:?}"
        ));
    }
    // The text written reads as the same value, whatever the case's options, and is written the
    // same. It is read with the greatest `max_length`, since the case's own is of the text read.
    let again = Parser::permissive(value, z_reading)
        .parse(written.as_bytes())
        .map_err(|error| format!("the text written does not read: {error:?}"))?;
    if again != *value || again.text(z_reading) != written {
        return Err("the text written reads as another value, or is written otherwise".into());
    }
    Ok(())
}

/// A value of a case that writes: made from its fields, written as the case says.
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
    if value.text(z_reading) != *written {
        return Err(format!(
            "expected the text {written}, wrote {}",
            value.text(z_reading)
        ));
    }
    let again = Parser::permissive(&value, z_reading)
        .parse(written.as_bytes())
        .map_err(|error| format!("the text written does not read: {error:?}"))?;
    // A value made from fields as the library holds them is one a read gives, but for the offset
    // of a time that was not written as read, which is within ±18:00 here and equal as made. It is
    // read under the reading that wrote it, so the mark comes back.
    if again != value {
        return Err("the text written reads as another value".into());
    }
    Ok(Asking::Asked)
}

/// The value that the fields make, as a caller who holds them would make it.
fn make_value(format: &str, fields: &Map<String, Value>) -> Result<Val, String> {
    let shaped = shape(format, &Value::Object(fields.clone()))?;
    let int = |name: &str| match shaped.get(name) {
        Some(Item::Int(number)) => Ok(*number),
        other => Err(format!("{name} is {other:?}")),
    };
    let small = |name: &str| -> Result<i64, String> { int(name) };
    let date = || -> Result<Date, String> {
        Date::new(
            u16::try_from(small("year")?).map_err(|e| e.to_string())?,
            u8::try_from(small("month")?).map_err(|e| e.to_string())?,
            u8::try_from(small("day")?).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    };
    let time = || -> Result<OffsetTime, String> {
        let unknown = matches!(shaped.get("unknown_offset"), Some(Item::Bool(true)));
        OffsetTime::new(
            u8::try_from(small("hour")?).map_err(|e| e.to_string())?,
            u8::try_from(small("minute")?).map_err(|e| e.to_string())?,
            u8::try_from(small("second")?).map_err(|e| e.to_string())?,
            u32::try_from(small("nanosecond")?).map_err(|e| e.to_string())?,
            i16::try_from(small("offset_minutes")?).map_err(|e| e.to_string())?,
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
            i32::try_from(small("months")?).map_err(|e| e.to_string())?,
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

/// The judgement of the value that the text reads to, by the case's options: it names the option
/// that a read of the text names. A constraint on the text, `min_length` or `max_length`, is
/// judged of no value.
fn judge_constraint(
    format: &str,
    options: &Map<String, Value>,
    text: &[u8],
    name: &str,
) -> Result<(), String> {
    if matches!(name, "min_length" | "max_length") {
        return Ok(());
    }
    // The text read with every option that names a constraint on the value taken away.
    let on_the_text: Map<String, Value> = options
        .iter()
        .filter(|(option, _)| matches!(option.as_str(), "min_length" | "max_length" | "z_reading"))
        .map(|(option, value)| (option.clone(), value.clone()))
        .collect();
    let Made::Parser(reader) = make(format, &on_the_text)? else {
        return Err("the options on the text make no parser".into());
    };
    let value = reader.parse(text).map_err(|error| {
        format!("the text does not read without the value's options: {error:?}")
    })?;
    let Made::Parser(judge) = make(format, options)? else {
        return Err("the options make no parser".into());
    };
    match judge.violation(&value).map(constraint_name) {
        Some(found) if found == name => Ok(()),
        other => Err(format!(
            "violation of the value named {other:?}, not {name}"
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
            "min_length" | "max_length" | "multiple_of" => {
                matches!(format, "duration" | "period")
            }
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
            "min_length" | "max_length" | "fraction_digits" => {
                let number = value.as_i64().ok_or(format!("{name} is no whole number"))?;
                // A number that no `usize` or `u8` holds cannot be given: the port is not asked
                // it, and so refuses it.
                match name.as_str() {
                    "min_length" => match usize::try_from(number) {
                        Ok(number) => made.min_length = Some(number),
                        Err(_) => unspeakable = true,
                    },
                    "max_length" => match usize::try_from(number) {
                        Ok(number) => made.max_length = Some(number),
                        Err(_) => unspeakable = true,
                    },
                    _ => match u8::try_from(number) {
                        Ok(number) => made.fraction_digits = Some(number),
                        Err(_) => unspeakable = true,
                    },
                }
            }
            "z_reading" => made.z_reading = Some(z_reading_of(options)?),
            bound => {
                let Value::String(text) = value else {
                    return Err(format!("{name} is no text of the format"));
                };
                let text = Some(text.clone());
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
    Ok(match parser_of(format, &made)? {
        Ok(parser) => Made::Parser(parser),
        Err(_) => Made::Refused,
    })
}

/// The bound that a text states, read with the greatest `max_length` since a bound is of the
/// format and no text of a length.
fn bound(format: &str, text: &str) -> Result<Val, String> {
    let permissive = match format {
        "date" => Parser::Date(DateParser::ANY),
        "time" => Parser::Time(OffsetTimeParser::ANY),
        "date-time" => Parser::DateTime(OffsetDateTimeParser::ANY),
        "duration" => Parser::Duration(
            DurationParser::builder()
                .max_length(512)
                .build()
                .map_err(|e| e.to_string())?,
        ),
        _ => Parser::Period(
            PeriodParser::builder()
                .max_length(512)
                .build()
                .map_err(|e| e.to_string())?,
        ),
    };
    permissive
        .parse(text.as_bytes())
        .map_err(|error| format!("the bound {text} does not read: {error:?}"))
}

/// The parser that the options make, or the options' refusal. A bound that is no text of the
/// format is a fault of the suite.
fn parser_of(format: &str, options: &Options) -> Result<Result<Parser, BuildError>, String> {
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
            let builder = build!(DateParser::builder(), Val::Date);
            builder.build().map(Parser::Date)
        }
        "time" => {
            let mut builder = build!(OffsetTimeParser::builder(), Val::Time);
            digits!(builder);
            z!(builder);
            builder.build().map(Parser::Time)
        }
        "date-time" => {
            let mut builder = build!(OffsetDateTimeParser::builder(), Val::DateTime);
            digits!(builder);
            z!(builder);
            builder.build().map(Parser::DateTime)
        }
        "duration" => {
            let mut builder = build!(DurationParser::builder(), Val::Duration);
            digits!(builder);
            spans!(builder, Val::Duration);
            builder.build().map(Parser::Duration)
        }
        _ => {
            let mut builder = build!(PeriodParser::builder(), Val::Period);
            spans!(builder, Val::Period);
            builder.build().map(Parser::Period)
        }
    })
}

impl Parser {
    fn any(format: &str) -> Parser {
        match format {
            "date" => Parser::Date(DateParser::ANY),
            "time" => Parser::Time(OffsetTimeParser::ANY),
            "date-time" => Parser::DateTime(OffsetDateTimeParser::ANY),
            "duration" => Parser::Duration(DurationParser::ANY),
            _ => Parser::Period(PeriodParser::ANY),
        }
    }

    fn built_with_no_option(format: &str) -> Result<Parser, String> {
        let built = parser_of(format, &Options::default())?;
        built.map_err(|error| error.to_string())
    }

    /// A parser that admits the text of any value that it can write, for the text written to be
    /// read back.
    fn permissive(value: &Val, z_reading: ZReading) -> Parser {
        match value {
            Val::Date(_) => Parser::Date(DateParser::ANY),
            Val::Time(_) => Parser::Time(
                OffsetTimeParser::builder()
                    .z_reading(z_reading)
                    .build()
                    .expect("a parser of one option"),
            ),
            Val::DateTime(_) => Parser::DateTime(
                OffsetDateTimeParser::builder()
                    .z_reading(z_reading)
                    .build()
                    .expect("a parser of one option"),
            ),
            Val::Duration(_) => Parser::Duration(DurationParser::ANY),
            Val::Period(_) => Parser::Period(PeriodParser::ANY),
        }
    }

    fn parse<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<Val, Refusal> {
        Ok(match self {
            Parser::Date(parser) => parser.parse(text)?.into(),
            Parser::Time(parser) => parser.parse(text)?.into(),
            Parser::DateTime(parser) => parser.parse(text)?.into(),
            Parser::Duration(parser) => parser.parse(text)?.into(),
            Parser::Period(parser) => parser.parse(text)?.into(),
        })
    }

    fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        match self {
            Parser::Date(parser) => parser.is_valid(text),
            Parser::Time(parser) => parser.is_valid(text),
            Parser::DateTime(parser) => parser.is_valid(text),
            Parser::Duration(parser) => parser.is_valid(text),
            Parser::Period(parser) => parser.is_valid(text),
        }
    }

    fn violation(&self, value: &Val) -> Option<Constraint> {
        match (self, value) {
            (Parser::Date(parser), Val::Date(value)) => parser.violation(value),
            (Parser::Time(parser), Val::Time(value)) => parser.violation(value),
            (Parser::DateTime(parser), Val::DateTime(value)) => parser.violation(value),
            (Parser::Duration(parser), Val::Duration(value)) => parser.violation(value),
            (Parser::Period(parser), Val::Period(value)) => parser.violation(value),
            _ => panic!("a value of another type"),
        }
    }
}

fn plain(format: &str, text: &[u8]) -> Result<Val, Refusal> {
    Ok(match format {
        "date" => Date::parse(text)?.into(),
        "time" => OffsetTime::parse(text)?.into(),
        "date-time" => OffsetDateTime::parse(text)?.into(),
        "duration" => Duration::parse(text)?.into(),
        _ => Period::parse(text)?.into(),
    })
}

fn plain_text(format: &str, text: &str) -> Result<Val, Refusal> {
    Ok(match format {
        "date" => Date::parse(text)?.into(),
        "time" => OffsetTime::parse(text)?.into(),
        "date-time" => OffsetDateTime::parse(text)?.into(),
        "duration" => Duration::parse(text)?.into(),
        _ => Period::parse(text)?.into(),
    })
}

fn from_str(format: &str, text: &str) -> Result<Val, Refusal> {
    Ok(match format {
        "date" => text.parse::<Date>()?.into(),
        "time" => text.parse::<OffsetTime>()?.into(),
        "date-time" => text.parse::<OffsetDateTime>()?.into(),
        "duration" => text.parse::<Duration>()?.into(),
        _ => text.parse::<Period>()?.into(),
    })
}

fn plain_is_valid(format: &str, text: &[u8]) -> bool {
    match format {
        "date" => Date::is_valid(text),
        "time" => OffsetTime::is_valid(text),
        "date-time" => OffsetDateTime::is_valid(text),
        "duration" => Duration::is_valid(text),
        _ => Period::is_valid(text),
    }
}

fn said_of(answer: Result<Val, Refusal>) -> Said {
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
        Err(Refusal::DateTime(DateTimeParserError::Constraint { constraint, .. }))
        | Err(Refusal::Span(SpanParserError::Constraint { constraint, .. })) => {
            Said::Constraint(constraint_name(constraint))
        }
        Err(Refusal::DateTime(other)) => panic!("{other:?} is no refusal of the suite"),
        Err(Refusal::Span(other)) => panic!("{other:?} is no refusal of the suite"),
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
        Constraint::FractionDigits => "fraction_digits",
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
    let known: &[&'static str] = if matches!(format, "duration" | "period") {
        &SPAN_REASONS
    } else {
        &DATE_TIME_REASONS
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
        "min_length" | "max_length" | "multiple_of" => matches!(format, "duration" | "period"),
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
