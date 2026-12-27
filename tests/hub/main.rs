//! Asks the library every case of the hub's conformance suite.

mod suite;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;

use ltr8_datetime::{
    BuildError, Constraint, Date, DateFormat, DateTimeBound, DateTimeFormat, DateTimeParserError,
    DateTimeReason, Duration, DurationFormat, EpochSecondsFormat, Limit, OffsetDateTime,
    OffsetTime, Period, PeriodFormat, RangeError, SpanBound, SpanParserError, SpanReason,
    TimeFormat, ZReading,
};
use serde_json::{Map, Value, json};
use suite::{Answer, Asked, Case};

/// A wrong answer that a test of the reader puts in place of the port's, at one of the reader's
/// checks that is no comparison of the contract's list, so that turning the check off is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plant {
    None,
    /// The value read back from the text a value case writes is another.
    ValueReadBack,
    /// The value read back from the text an accepted case's value writes is another.
    AcceptedReadBack,
    /// `Display` of a case of no option writes another text.
    Display,
    /// A count converts to a date-time of another instant.
    Conversion,
    /// The write of a text as given appends another text.
    TextWrite,
}

thread_local! {
    static PLANT: Cell<Plant> = const { Cell::new(Plant::None) };
}

fn planted(at: Plant) -> bool {
    PLANT.with(|plant| plant.get() == at)
}

/// The value a plant puts in place of one read back: a count one more. Only a count is planted.
fn another(value: Val) -> Val {
    match value {
        Val::Seconds(seconds) => Val::Seconds(seconds + 1),
        other => panic!("{other:?} is planted only as a count"),
    }
}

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
    Refused(Refused),
}

/// The kinds of refusal that the contract tells apart.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Syntax,
    Limit,
    Constraint,
    /// A value that the form cannot spell, for a writer's reason.
    Unwritable,
}

/// A refusal's figure: a number, or a bound in its format's own type.
#[derive(Debug, Clone, PartialEq)]
enum Figure {
    Number(i128),
    Value(Val),
}

/// A refusal in the suite's terms: its kind, its reason or constraint, its index where it names
/// one, and its count and bound where it carries them.
#[derive(Debug, Clone, PartialEq)]
struct Refused {
    kind: Kind,
    name: &'static str,
    index: Option<usize>,
    count: Option<u64>,
    bound: Option<Figure>,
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
                // The text answer is the count's canonical text, which its write writes. The
                // format of the widest bounds writes every count that a read gives.
                let mut text = String::new();
                widest()
                    .write(&mut text, *seconds)
                    .expect("a count of the widest bounds");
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
    Time(TimeFormat),
    DateTime(DateTimeFormat),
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
    /// An accepted case whose `written` breaks a bound on the spelling that its text keeps.
    OutOfBounds,
}

/// The cases run that state an option below 0, which no `u64` holds, so that they run as refusals
/// of the options.
const UNSPEAKABLE: usize = 10;

/// The accepted cases whose `written` breaks a bound on the spelling that their text keeps, which
/// the README's The length of a text lists.
const OUT_OF_BOUNDS: usize = 14;

/// The families of the suite and the cases of each, as the hub's README states them.
const FAMILIES: [(&str, usize); 34] = [
    ("choice-duration-forms", 16),
    ("choice-fraction-length", 22),
    ("choice-leap-second", 11),
    ("choice-length-limit", 200),
    ("choice-span-range", 29),
    ("choice-writing", 50),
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
    ("epoch-seconds-writing", 63),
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
    ("writing-options", 83),
];

/// The formats and the cases of each.
const FORMATS: [(&str, usize); 6] = [
    ("date", 885),
    ("date-time", 1297),
    ("duration", 1089),
    ("epoch-seconds", 1481),
    ("period", 618),
    ("time", 1562),
];

/// The capabilities the port declares that it lacks, and the cases of each that it skips, where a
/// case marks more than one the first of these that [`marks`] gives. `octets`, `epoch_seconds` and
/// `max_digits` are not among them: the port reads octets, and has the format of a count of seconds
/// and its bound on the digits. `FRACTION` is the write of an instant with a fraction of a second,
/// which an `i64` of seconds cannot hold. Nor are `write_options`, `write_reasons` and `count`: a
/// write takes every option, and its refusal carries its reason or constraint and a length's count.
const DECLARED: [(&str, usize); 5] = [
    ("FRACTION", 17),
    ("MAGNITUDE", 5),
    ("MONTHS_RANGE", 3),
    ("YEAR", 11),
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
    if let Asked::Value(_) = &case.asked {
        if case.options.keys().any(|name| name != "z_reading") {
            marked.push("write_options");
        }
        if !matches!(case.answer, Answer::Written(_)) {
            marked.push("write_reasons");
        }
    }
    if matches!(case.answer, Answer::Constraint(_, Some(_))) {
        marked.push("count");
    }
    marked
}

#[test]
fn the_port_answers_every_case() {
    let suite = suite::read(&suite::directory("ltr8-datetime", "LTR8_HUB_DATETIME"));
    let mut failures = Vec::new();
    let mut skipped: BTreeMap<&str, usize> = BTreeMap::new();
    let mut marked: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut ran, mut unspeakable, mut out_of_bounds) = (0, 0, 0);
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
            Ok(Asking::OutOfBounds) => out_of_bounds += 1,
            Err(what) => failures.push(format!("{}: {what}", case.id)),
        }
    }
    let skips: usize = skipped.values().sum();
    println!(
        "{} files, {ran} cases run, {} passed, {skips} skipped ({skipped:?}), {} faults; \
         {unspeakable} of those run state an option that a u64 cannot hold, and \
         {out_of_bounds} a spelling out of bounds",
        suite.files,
        ran - failures.len(),
        suite.faults.len()
    );
    // Every fault, every failure and every count that differs is reported at once, so that a
    // suite with several wrong things in it names each.
    let mut wrong: Vec<String> = suite.faults.clone();
    wrong.extend(failures);
    let mut held = |what: &str, same: bool, found: String| {
        if !same {
            wrong.push(format!("{what}: {found}"));
        }
    };
    // The counts are of the commit that the suite is pinned to, so that none goes unasked unseen.
    held(
        "the families",
        families == BTreeMap::from(FAMILIES),
        format!("{families:?}"),
    );
    held(
        "the formats",
        formats == BTreeMap::from(FORMATS),
        format!("{formats:?}"),
    );
    let counts = (suite.files, suite.cases.len(), ran, skips);
    held(
        "files, cases, run and skipped",
        counts == (34, 6932, 6869, 63),
        format!("{counts:?}"),
    );
    // The README's table of capabilities is held to the cases that mark each: the table is what
    // the cases hold, a declaration that marks no case is a failure, and so is a skip that none
    // marks.
    let table: BTreeMap<&str, usize> = suite
        .capabilities
        .iter()
        .map(|(name, count)| (name.as_str(), *count))
        .collect();
    held(
        "README.md: the table of capabilities is what the cases mark",
        table == marked,
        format!("{table:?} against {marked:?}"),
    );
    let pinned = BTreeMap::from([
        ("FRACTION", 17),
        ("MAGNITUDE", 5),
        ("MONTHS_RANGE", 3),
        ("YEAR", 11),
        ("count", 178),
        ("epoch_seconds", 1481),
        ("lone_surrogates", 27),
        ("max_digits", 368),
        ("octets", 511),
        ("write_options", 117),
        ("write_reasons", 114),
    ]);
    held("the capabilities", table == pinned, format!("{table:?}"));
    // The writer's reasons that the README lists are those this reader gives `Unwritable`.
    let reasons: Vec<&str> = suite.writer_reasons.iter().map(String::as_str).collect();
    held(
        "README.md: the writer's reasons",
        reasons == WRITER_REASONS,
        format!("{reasons:?}"),
    );
    held(
        "each skip is marked",
        skipped == BTreeMap::from(DECLARED),
        format!("{skipped:?}"),
    );
    held(
        "the cases of an option below 0 are run, as refusals of the options",
        unspeakable == UNSPEAKABLE,
        format!("{unspeakable}"),
    );
    held(
        "the spellings out of bounds that the README lists are each refused",
        out_of_bounds == OUT_OF_BOUNDS,
        format!("{out_of_bounds}"),
    );
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

/// A suite of another version of the case format is refused, and the message names the one found.
#[test]
fn a_suite_of_another_version_is_refused_by_name() {
    let readme = |line: &str| format!("# The suite\n\n{line}\n\n## The version\n");
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 3 of the case format."
        )),
        Ok(())
    );
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 2 of the case format."
        )),
        Err("the suite is of version 2 of the case format, and this reader reads 3".into())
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
    value_case_with(format, fields, json!({}), answer)
}

fn value_case_with(format: &str, fields: Value, options: Value, answer: Answer) -> Case {
    Case {
        id: "a-case".into(),
        format: format.into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Value(fields.as_object().expect("an object").clone()),
        answer,
        lone_surrogates: false,
    }
}

/// What a format of these options reads of the text, in the suite's terms.
fn read_with(format: &str, options: Value, text: &str) -> Said {
    let Ok(Made::Format(fmt)) = make(format, options.as_object().expect("an object")) else {
        panic!("options that make no format");
    };
    said_of(&fmt.ask(text).expect("reads that agree"))
}

fn refusal(said: Said) -> Refused {
    match said {
        Said::Refused(refused) => refused,
        other => panic!("{other:?} is no refusal"),
    }
}

/// A reader's own tests: each comparison that the reader makes of a read fails a wrong answer put
/// in place of the port's, one part of it at a time, and passes the right one. A comparison that
/// no wrong answer fails would compare nothing, and the suite passing could not show it.
#[test]
fn each_comparison_of_a_read_fails_a_wrong_answer_in_place_of_the_ports() {
    let fails = |expected: &Said, wrong: Said, what: &str| {
        assert!(
            read_differs(expected, &wrong).is_some(),
            "{what}: {wrong:?}"
        );
    };
    // A refusal for a length: its kind, its constraint, its count and its bound.
    let length = Said::Refused(Refused {
        kind: Kind::Constraint,
        name: "max_length",
        index: None,
        count: Some(5),
        bound: Some(Figure::Number(3)),
    });
    let answered = read_with("duration", json!({ "max_length": 3 }), "PT24H");
    assert_eq!(read_differs(&length, &answered), None);
    let answered = refusal(answered);
    for (what, wrong) in [
        (
            "another kind",
            Refused {
                kind: Kind::Limit,
                ..answered.clone()
            },
        ),
        (
            "another constraint",
            Refused {
                name: "min_length",
                ..answered.clone()
            },
        ),
        (
            "another count",
            Refused {
                count: Some(6),
                ..answered.clone()
            },
        ),
        (
            "no count",
            Refused {
                count: None,
                ..answered.clone()
            },
        ),
        (
            "another bound",
            Refused {
                bound: Some(Figure::Number(4)),
                ..answered.clone()
            },
        ),
        (
            "no bound",
            Refused {
                bound: None,
                ..answered.clone()
            },
        ),
    ] {
        fails(&length, Said::Refused(wrong), what);
    }
    // The same wrong answers as the port gives them for other texts and options.
    fails(
        &length,
        read_with("duration", json!({ "max_length": 3 }), "PT240H"),
        "a count",
    );
    fails(
        &length,
        read_with("duration", json!({ "max_length": 4 }), "PT24H"),
        "a bound",
    );
    fails(
        &length,
        read_with("duration", json!({ "min_length": 6 }), "PT24H"),
        "a length",
    );
    fails(
        &length,
        read_with("duration", json!({}), "PT24H"),
        "a verdict",
    );

    // A refusal for a reason: its kind, its reason and its index.
    let reason = Said::Refused(Refused {
        kind: Kind::Syntax,
        name: "DESIGNATOR",
        index: Some(3),
        count: None,
        bound: None,
    });
    let answered = read_with("duration", json!({}), "P1Dx");
    assert_eq!(read_differs(&reason, &answered), None);
    let answered = refusal(answered);
    for (what, wrong) in [
        (
            "another kind",
            Refused {
                kind: Kind::Constraint,
                ..answered.clone()
            },
        ),
        (
            "another reason",
            Refused {
                name: "TRAILING",
                ..answered.clone()
            },
        ),
        (
            "another index",
            Refused {
                index: Some(4),
                ..answered.clone()
            },
        ),
    ] {
        fails(&reason, Said::Refused(wrong), what);
    }
    fails(
        &reason,
        read_with("duration", json!({}), "P10Dx"),
        "an index",
    );
    fails(
        &reason,
        read_with("duration", json!({}), "P1Wx"),
        "a reason",
    );

    // A bound on the value, in its own type, and the constraint it names.
    let max = Said::Refused(Refused {
        kind: Kind::Constraint,
        name: "max",
        index: None,
        count: None,
        bound: Some(
            bound_by_rule(
                "duration",
                json!({ "max": "PT59M" }).as_object().unwrap(),
                "max",
            )
            .unwrap(),
        ),
    });
    assert_eq!(
        read_differs(
            &max,
            &read_with("duration", json!({ "max": "PT59M" }), "PT1H")
        ),
        None
    );
    fails(
        &max,
        read_with("duration", json!({ "max": "PT58M" }), "PT1H"),
        "a bound",
    );
    fails(
        &max,
        read_with("duration", json!({ "exclusive_max": "PT59M" }), "PT1H"),
        "a bound's name",
    );
    // A count's bound by default.
    let count = Said::Refused(Refused {
        kind: Kind::Constraint,
        name: "max",
        index: None,
        count: None,
        bound: Some(Figure::Number(253_402_300_799)),
    });
    assert_eq!(
        read_differs(
            &count,
            &read_with("epoch-seconds", json!({}), "253402300800")
        ),
        None
    );
    fails(
        &count,
        read_with("epoch-seconds", json!({ "max": 1 }), "253402300800"),
        "a bound",
    );

    // A limit, and the figure it carries.
    let limit = Said::Refused(Refused {
        kind: Kind::Limit,
        name: "MONTHS_RANGE",
        index: Some(1),
        count: None,
        bound: Some(limit_bound("MONTHS_RANGE", false)),
    });
    let answered = read_with("period", json!({}), "P2147483648M");
    assert_eq!(read_differs(&limit, &answered), None);
    let answered = refusal(answered);
    for (what, wrong) in [
        (
            "another kind",
            Refused {
                kind: Kind::Syntax,
                ..answered.clone()
            },
        ),
        (
            "another bound",
            Refused {
                bound: Some(limit_bound("MONTHS_RANGE", true)),
                ..answered.clone()
            },
        ),
    ] {
        fails(&limit, Said::Refused(wrong), what);
    }

    // The value read, and the verdict either way.
    let date =
        Said::Accepted(shape("date", &json!({ "day": 1, "month": 1, "year": 2026 })).unwrap());
    assert_eq!(
        read_differs(&date, &read_with("date", json!({}), "2026-01-01")),
        None
    );
    fails(
        &date,
        read_with("date", json!({}), "2026-01-02"),
        "another value read",
    );
    fails(
        &date,
        read_with("date", json!({}), "2026-01-32"),
        "a refusal of a text read",
    );
    let refused = Said::Refused(Refused {
        kind: Kind::Syntax,
        name: "DAY",
        index: Some(8),
        count: None,
        bound: None,
    });
    assert_eq!(
        read_differs(&refused, &read_with("date", json!({}), "2026-01-32")),
        None
    );
    fails(
        &refused,
        read_with("date", json!({}), "2026-01-01"),
        "a value read of a text refused",
    );
}

/// A reader's own tests of a write: the text written, the verdict, the refusal part by part, a
/// refused write that appends to its sink, and the check of a write, each wrong in place of the
/// port's answer, fail; the right ones pass, and an index of a write is not compared.
#[test]
fn each_comparison_of_a_write_fails_a_wrong_answer_in_place_of_the_ports() {
    let writes = |answer: Result<(), Refused>, appended: &str, check: bool| Writes {
        answers: vec![("a write", answer, format!("{BEFORE}{appended}"))],
        checks: vec![("a check", check)],
    };
    let length = Refused {
        kind: Kind::Constraint,
        name: "max_length",
        index: None,
        count: Some(5),
        bound: Some(Figure::Number(3)),
    };

    // A value written.
    let written = Wanted::Written("PT24H".into());
    assert_eq!(
        writes_differ(&written, &writes(Ok(()), "PT24H", true)),
        None
    );
    for (what, wrong) in [
        ("another text", writes(Ok(()), "P1D", true)),
        (
            "a refusal of a value written",
            writes(Err(length.clone()), "", false),
        ),
        // The same, of a check that answers as the case does, so that the verdict alone fails it.
        (
            "a refusal of a value written, checked as writable",
            writes(Err(length.clone()), "", true),
        ),
        ("a check that answers false", writes(Ok(()), "PT24H", false)),
    ] {
        assert!(writes_differ(&written, &wrong).is_some(), "{what}");
    }
    let over = Writes {
        answers: vec![("a write", Ok(()), "PT24H".into())],
        checks: Vec::new(),
    };
    assert!(
        writes_differ(&written, &over).is_some(),
        "a sink written over"
    );

    // A value refused.
    let refused = Wanted::Refused(length.clone());
    assert_eq!(
        writes_differ(&refused, &writes(Err(length.clone()), "", false)),
        None
    );
    let at = Refused {
        index: Some(4),
        ..length.clone()
    };
    assert_eq!(
        writes_differ(&refused, &writes(Err(at), "", false)),
        None,
        "an index of a write is not compared"
    );
    for (what, wrong) in [
        (
            "a text written for a refusal",
            writes(Ok(()), "PT24H", false),
        ),
        (
            "a refused write that appends",
            writes(Err(length.clone()), "P", false),
        ),
        (
            "a check that answers true",
            writes(Err(length.clone()), "", true),
        ),
        (
            "another kind",
            writes(
                Err(Refused {
                    kind: Kind::Syntax,
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
        (
            "another constraint",
            writes(
                Err(Refused {
                    name: "min_length",
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
        (
            "another count",
            writes(
                Err(Refused {
                    count: Some(6),
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
        (
            "another bound",
            writes(
                Err(Refused {
                    bound: Some(Figure::Number(4)),
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
    ] {
        assert!(writes_differ(&refused, &wrong).is_some(), "{what}");
    }
    // A writer's reason, given with the refusal of a value that cannot be written.
    let year = Refused {
        kind: Kind::Unwritable,
        name: "YEAR",
        index: None,
        count: None,
        bound: None,
    };
    let unwritable = Wanted::Refused(year.clone());
    assert_eq!(
        writes_differ(&unwritable, &writes(Err(year.clone()), "", false)),
        None
    );
    let magnitude = Refused {
        name: "MAGNITUDE",
        ..year.clone()
    };
    assert!(writes_differ(&unwritable, &writes(Err(magnitude), "", false)).is_some());
    let syntax = Refused {
        kind: Kind::Syntax,
        ..year
    };
    assert!(writes_differ(&unwritable, &writes(Err(syntax), "", false)).is_some());

    // The port's own writes, through the same comparison.
    let Ok(Made::Format(fmt)) = make("duration", json!({ "max_length": 3 }).as_object().unwrap())
    else {
        panic!("a format");
    };
    let day = Val::Duration(Duration::from_nanoseconds(86_400_000_000_000).unwrap());
    assert_eq!(writes_differ(&refused, &fmt.writes(&day).unwrap()), None);
    let hour = Val::Duration(Duration::from_nanoseconds(3_600_000_000_000).unwrap());
    assert!(
        writes_differ(&refused, &fmt.writes(&hour).unwrap()).is_some(),
        "a count of 4"
    );
}

/// Each of the reader's checks that is no comparison of the contract's list fails a wrong answer
/// put in place of the port's, and passes the right one: the value read back from a value case's
/// text and from an accepted case's, `Display` of a case of no option, a count's conversion to a
/// date-time, and the write of a text as given, the question the contract names.
#[test]
fn each_check_of_the_reader_fails_a_wrong_answer_in_place_of_the_ports() {
    let seven = json!({ "seconds": 7, "text": "7", "date_time": "1970-01-01T00:00:07Z" });
    let day = json!({ "day": 1, "month": 1, "year": 2026 });
    for (plant, case) in [
        (
            Plant::ValueReadBack,
            value_case(
                "epoch-seconds",
                json!({ "seconds": 7, "nanosecond": 0 }),
                Answer::Written("7".into()),
            ),
        ),
        (
            Plant::AcceptedReadBack,
            text_case(
                "epoch-seconds",
                "7",
                accepted(seven.clone(), Some("7")),
                json!({}),
            ),
        ),
        (
            Plant::Display,
            text_case(
                "date",
                "2026-01-01",
                accepted(day.clone(), Some("2026-01-01")),
                json!({}),
            ),
        ),
        // A count whose case states no date-time, so that the instant alone is compared.
        (
            Plant::Conversion,
            text_case(
                "epoch-seconds",
                "7",
                accepted(json!({ "seconds": 7, "text": "7" }), Some("7")),
                json!({}),
            ),
        ),
        (
            Plant::TextWrite,
            text_case(
                "date",
                "2026-01-01",
                accepted(day.clone(), Some("2026-01-01")),
                json!({}),
            ),
        ),
        (
            Plant::TextWrite,
            text_case(
                "epoch-seconds",
                "7",
                accepted(seven.clone(), Some("7")),
                json!({}),
            ),
        ),
    ] {
        assert!(judge(&case).is_ok(), "{plant:?}: {:?}", judge(&case));
        PLANT.with(|at| at.set(plant));
        let answered = judge(&case);
        PLANT.with(|at| at.set(Plant::None));
        assert!(answered.is_err(), "{plant:?} is not seen");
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

/// A count stands beside a refusal for a length and beside no other, and a value is refused at no
/// index: each other is a fault of the suite.
#[test]
fn a_count_or_an_index_out_of_its_place_is_a_fault() {
    let case = |members: Value| suite::read_case("f", members).map(|_| ());
    let refused = |refused: Value| {
        case(json!({ "id": "f.1", "format": "duration", "input": "PT1H", "refused": refused }))
    };
    assert_eq!(
        refused(json!({ "constraint": "max_length", "count": 4 })),
        Ok(())
    );
    assert_eq!(refused(json!({ "constraint": "max" })), Ok(()));
    let fault = refused(json!({ "constraint": "max_length" })).expect_err("a fault");
    assert!(fault.contains("no `count`"), "{fault}");
    let fault = refused(json!({ "constraint": "max", "count": 4 })).expect_err("a fault");
    assert!(fault.contains("bounds no length"), "{fault}");
    let fault = refused(json!({ "reason": "DIGIT", "index": 0, "count": 4 })).expect_err("a fault");
    assert!(fault.contains("count"), "{fault}");
    let value = |refused: Value| {
        case(json!({ "id": "f.1", "format": "duration",
            "value": { "nanoseconds": "1" }, "refused": refused }))
    };
    assert_eq!(value(json!({ "reason": "MAGNITUDE" })), Ok(()));
    let fault = value(json!({ "reason": "MAGNITUDE", "index": 0 })).expect_err("a fault");
    assert!(fault.contains("at an index"), "{fault}");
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
    let constraint = |name: &str| Answer::Constraint(name.into(), None);
    let length = |name: &str, count: u64| Answer::Constraint(name.into(), Some(count));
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
            length("max_length", 4),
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
            length("min_length", 2),
            json!({ "min_length": 3 }),
        ),
        value_case(
            "epoch-seconds",
            json!({ "seconds": -2, "nanosecond": 0 }),
            Answer::Written("-2".into()),
        ),
        // Version 3's: a value written under its own options, and refused for a length with
        // its count, for a bound by default and for a run of digits; and a spelling out of
        // bounds, whose write is refused for the length that its text keeps.
        value_case_with(
            "duration",
            json!({ "nanoseconds": "3600000000000" }),
            json!({ "max_length": 3 }),
            length("max_length", 4),
        ),
        value_case_with(
            "duration",
            json!({ "nanoseconds": "3600000000000" }),
            json!({ "max_length": 4, "min": "PT1H" }),
            Answer::Written("PT1H".into()),
        ),
        value_case(
            "epoch-seconds",
            json!({ "seconds": 253_402_300_800_i64, "nanosecond": 0 }),
            constraint("max"),
        ),
        value_case_with(
            "epoch-seconds",
            json!({ "seconds": 1000, "nanosecond": 0 }),
            json!({ "max_digits": 3 }),
            Answer::Reason("DIGIT".into(), None),
        ),
        text_case(
            "duration",
            "P1D",
            accepted(json!({ "nanoseconds": "86400000000000" }), Some("PT24H")),
            json!({ "max_length": 3 }),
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
            length("min_length", 4),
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
            length("min_length", 2),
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
        // Version 3's, each wrong in one part.
        value_case_with(
            "duration",
            json!({ "nanoseconds": "3600000000000" }),
            json!({ "max_length": 3 }),
            length("max_length", 5),
        ),
        value_case_with(
            "duration",
            json!({ "nanoseconds": "3600000000000" }),
            json!({ "max_length": 3 }),
            Answer::Written("PT1H".into()),
        ),
        value_case_with(
            "duration",
            json!({ "nanoseconds": "3600000000000" }),
            json!({ "max_length": 4, "min": "PT1H" }),
            constraint("min"),
        ),
        value_case(
            "epoch-seconds",
            json!({ "seconds": 253_402_300_800_i64, "nanosecond": 0 }),
            constraint("min"),
        ),
        value_case(
            "epoch-seconds",
            json!({ "seconds": 253_402_300_800_i64, "nanosecond": 0 }),
            Answer::Written("253402300800".into()),
        ),
        value_case_with(
            "epoch-seconds",
            json!({ "seconds": 1000, "nanosecond": 0 }),
            json!({ "max_digits": 3 }),
            constraint("max"),
        ),
        text_case(
            "duration",
            "P1D",
            accepted(json!({ "nanoseconds": "86400000000000" }), Some("PT25H")),
            json!({ "max_length": 3 }),
        ),
        text_case(
            "duration",
            "PT1H",
            length("max_length", 5),
            json!({ "max_length": 3 }),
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
        return judge_value(case, &fmt, fields);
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
            // A case refused for a listed limit passes only if the refusal is of the limit kind,
            // whose bound is the figure the README lists.
            Said::Refused(match limits().contains(reason.as_str()) {
                true => Refused {
                    kind: Kind::Limit,
                    name: limit_named(reason)?,
                    index: Some(index),
                    count: None,
                    bound: Some(limit_bound(reason, text.first() == Some(&b'-'))),
                },
                false => Refused {
                    kind: Kind::Syntax,
                    name: reason_named(format, reason)?,
                    index: Some(index),
                    count: None,
                    bound: None,
                },
            })
        }
        Answer::Constraint(constraint, count) => Said::Refused(Refused {
            kind: Kind::Constraint,
            name: constraint_named(format, constraint)?,
            index: None,
            count: *count,
            bound: Some(bound_by_rule(format, &case.options, constraint)?),
        }),
        Answer::Options | Answer::Written(_) => return Err("states no answer to a read".into()),
    };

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
    for (entry, said) in &said {
        if let Some(difference) = read_differs(&expected, &said_of(said)) {
            return Err(format!("{entry}: {difference}"));
        }
    }
    let mut asking = Asking::Asked;
    match (&case.answer, &expected) {
        (Answer::Accepted(stated, written), Said::Accepted(_)) => {
            let written = written.as_deref().ok_or("states no written text")?;
            let value = fmt
                .ask(&text)?
                .map_err(|error| format!("the read refuses an accepted text: {error:?}"))?;
            if accepted_asks(case, &fmt, &value, written)? {
                asking = Asking::OutOfBounds;
            }
            if let Val::Seconds(seconds) = value {
                date_time_asks(seconds, stated)?;
            }
        }
        (Answer::Constraint(..), Said::Refused(refused)) => {
            judge_constraint(case, &fmt, &text, refused)?;
        }
        _ => {}
    }
    // A text is written as given where it is read, and refused with the read's refusal where it
    // is not.
    if let Some(given) = units {
        let wanted = match &expected {
            Said::Accepted(_) => Wanted::Written(given.to_owned()),
            Said::Refused(refused) => Wanted::Refused(refused.clone()),
        };
        let mut answered = fmt.write_str(given);
        if planted(Plant::TextWrite) {
            for (_, _, sink) in &mut answered.answers {
                sink.push('x');
            }
        }
        if let Some(difference) = writes_differ(&wanted, &answered) {
            return Err(format!("the write of the text as given: {difference}"));
        }
    }
    Ok(asking)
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
    let converted = OffsetDateTime::from_epoch_seconds(if planted(Plant::Conversion) {
        seconds + 1
    } else {
        seconds
    });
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
            DateTimeFormat::STANDARD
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

/// The questions that every accepted case asks of the write of its value read: every write of the
/// case's format writes `written`, and reads it back as the value; but where `written` breaks a
/// bound on the spelling that the text read keeps, each refuses for that bound, and where the
/// case sets the bound the format made without it writes `written`. A case of no option is
/// written by `Display` too. Answers whether the case is a spelling out of bounds.
fn accepted_asks(case: &Case, fmt: &Fmt, value: &Val, written: &str) -> Result<bool, String> {
    let out_of_bounds = spelling_out_of_bounds(fmt, written);
    let writer = match &out_of_bounds {
        None => {
            let wanted = Wanted::Written(written.to_owned());
            if let Some(difference) = writes_differ(&wanted, &fmt.writes(value)?) {
                return Err(difference);
            }
            Some(*fmt)
        }
        Some((refused, option)) => {
            let wanted = Wanted::Refused(refused.clone());
            if let Some(difference) = writes_differ(&wanted, &fmt.writes(value)?) {
                return Err(format!("a spelling out of bounds: {difference}"));
            }
            // A bound that the case sets is lifted, and the format without it writes the text.
            // One of the default has no figure to lift it to, and the refused write is all.
            if case.options.contains_key(*option) {
                let mut others = case.options.clone();
                others.remove(*option);
                let Made::Format(without) = make(&case.format, &others)? else {
                    return Err(format!("the options but {option} make no format"));
                };
                let wanted = Wanted::Written(written.to_owned());
                if let Some(difference) = writes_differ(&wanted, &without.writes(value)?) {
                    return Err(format!("the format without {option}: {difference}"));
                }
                Some(without)
            } else {
                None
            }
        }
    };
    // The text written reads back as the same value, through the format that wrote it.
    if let Some(writer) = writer {
        let again = writer
            .ask(written.as_bytes())?
            .map_err(|error| format!("the text written does not read: {error:?}"))?;
        let again = if planted(Plant::AcceptedReadBack) {
            another(again)
        } else {
            again
        };
        if again != *value {
            return Err("the text written reads as another value".into());
        }
    }
    plain_write_asks(case, value, written)?;
    Ok(out_of_bounds.is_some())
}

/// `Display`, the plain write, of a case of no option: held to no option, it writes `written`.
/// A count's `Display` is `i64`'s, the host's and not this library's, and is not asked.
fn plain_write_asks(case: &Case, value: &Val, written: &str) -> Result<(), String> {
    if !case.options.is_empty() || matches!(value, Val::Seconds(_)) {
        return Ok(());
    }
    let mut shown = value.to_string();
    if planted(Plant::Display) {
        shown.push('x');
    }
    if shown == written {
        Ok(())
    } else {
        Err(format!("Display wrote {shown}, and the case {written}"))
    }
}

/// The refusal that a write of a value whose text is `written` gives, where `written` breaks a
/// bound on the spelling held by the format, and the option of that bound: a length, judged first,
/// with the code points of `written` as its count, or a count's run of digits, for `DIGIT`.
fn spelling_out_of_bounds(fmt: &Fmt, written: &str) -> Option<(Refused, &'static str)> {
    let (min_length, max_length, max_digits) = match fmt {
        Fmt::Duration(format) => (format.min_length(), format.max_length(), None),
        Fmt::Period(format) => (format.min_length(), format.max_length(), None),
        Fmt::EpochSeconds(format) => (
            format.min_length(),
            format.max_length(),
            format.max_digits(),
        ),
        _ => return None,
    };
    let count = u64::try_from(written.chars().count()).expect("a count");
    let length = |name: &'static str, bound: u64| {
        let refused = Refused {
            kind: Kind::Constraint,
            name,
            index: None,
            count: Some(count),
            bound: Some(Figure::Number(i128::from(bound))),
        };
        Some((refused, name))
    };
    if count < min_length {
        return length("min_length", min_length);
    }
    if count > max_length {
        return length("max_length", max_length);
    }
    let digits = u64::try_from(written.trim_start_matches('-').len()).expect("a count");
    match max_digits {
        Some(bound) if digits > bound => Some((
            Refused {
                kind: Kind::Syntax,
                name: "DIGIT",
                index: None,
                count: None,
                bound: None,
            },
            "max_digits",
        )),
        _ => None,
    }
}

/// A value of a case that writes: made from its fields, and written through every write of the
/// case's format, by value and by its parts, into a `String` and a `Vec<u8>`, and its checks.
/// Each writes `written` and reads it back as the value, or each refuses as the case says.
fn judge_value(case: &Case, fmt: &Fmt, fields: &Map<String, Value>) -> Result<Asking, String> {
    let format = case.format.as_str();
    let value = make_value(format, fields)?;
    let wanted = match &case.answer {
        Answer::Written(written) => Wanted::Written(written.clone()),
        Answer::Reason(reason, _) => {
            // A writer's reason is given with the refusal of a value that cannot be written; a
            // reason of a read, with the read's kind of refusal; and no index is compared.
            let (kind, name) = match WRITER_REASONS.iter().find(|known| **known == reason) {
                Some(known) => (Kind::Unwritable, *known),
                None if limits().contains(reason.as_str()) => (Kind::Limit, limit_named(reason)?),
                None => (Kind::Syntax, reason_named(format, reason)?),
            };
            Wanted::Refused(Refused {
                kind,
                name,
                index: None,
                count: None,
                bound: None,
            })
        }
        Answer::Constraint(constraint, count) => Wanted::Refused(Refused {
            kind: Kind::Constraint,
            name: constraint_named(format, constraint)?,
            index: None,
            count: *count,
            bound: Some(bound_by_rule(format, &case.options, constraint)?),
        }),
        _ => return Err("states no answer to a write".into()),
    };
    if let Some(difference) = writes_differ(&wanted, &fmt.writes(&value)?) {
        return Err(difference);
    }
    if let Answer::Written(written) = &case.answer {
        // A value made from fields as the library holds them is one a read gives, the mark of the
        // unknown offset among them, since it is read under the reading that wrote it.
        let again = fmt
            .ask(written.as_bytes())?
            .map_err(|error| format!("the text written does not read: {error:?}"))?;
        let again = if planted(Plant::ValueReadBack) {
            another(again)
        } else {
            again
        };
        if again != value {
            return Err("the text written reads as another value".into());
        }
        plain_write_asks(case, &value, written)?;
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

/// What a format refuses to read, it refuses to write: the text is read again under the case's
/// options on the text alone, and its value written through every write of the case's format,
/// which refuses for the case's constraint, or for a length that the case sets and that the text
/// the write would write breaks, whose count is not compared. A constraint on the text,
/// `min_length` or `max_length`, is of no value, and asks no write.
fn judge_constraint(case: &Case, fmt: &Fmt, text: &[u8], refused: &Refused) -> Result<(), String> {
    let format = case.format.as_str();
    if matches!(refused.name, "min_length" | "max_length") {
        return Ok(());
    }
    let on_the_text: Map<String, Value> = case
        .options
        .iter()
        .filter(|(option, _)| {
            matches!(
                option.as_str(),
                "min_length" | "max_length" | "z_reading" | "allow_leading_zeros" | "max_digits"
            )
        })
        .map(|(option, value)| (option.clone(), value.clone()))
        .collect();
    let mut on_the_text = on_the_text;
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
    let writes = fmt.writes(&value)?;
    let mut wanted = Refused {
        index: None,
        ..refused.clone()
    };
    // The text a write chooses may break a length that the case sets where the text read did
    // not: the write is refused for that length, judged first, and the case states no count.
    if let Some((_, Err(answered), _)) = writes.answers.first() {
        if answered.kind == Kind::Constraint
            && matches!(answered.name, "min_length" | "max_length")
            && case.options.contains_key(answered.name)
        {
            wanted = Refused {
                kind: Kind::Constraint,
                name: answered.name,
                index: None,
                count: None,
                bound: Some(bound_by_rule(format, &case.options, answered.name)?),
            };
        }
    }
    match writes_differ(&Wanted::Refused(wanted), &writes) {
        Some(difference) => Err(format!("the value read again: {difference}")),
        None => Ok(()),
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
    let reader = match format {
        "date" => Fmt::Date(DateFormat::STANDARD),
        "time" => Fmt::Time(TimeFormat::STANDARD),
        "date-time" => Fmt::DateTime(DateTimeFormat::STANDARD),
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
    reader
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
            let mut builder = build!(TimeFormat::builder(), Val::Time);
            digits!(builder);
            z!(builder);
            builder.build().map(Fmt::Time)
        }
        "date-time" => {
            let mut builder = build!(DateTimeFormat::builder(), Val::DateTime);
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
            "time" => Fmt::Time(TimeFormat::STANDARD),
            "date-time" => Fmt::DateTime(DateTimeFormat::STANDARD),
            "duration" => Fmt::Duration(DurationFormat::STANDARD),
            "epoch-seconds" => Fmt::EpochSeconds(EpochSecondsFormat::STANDARD),
            _ => Fmt::Period(PeriodFormat::STANDARD),
        }
    }

    fn default_of(format: &str) -> Fmt {
        match format {
            "date" => Fmt::Date(DateFormat::default()),
            "time" => Fmt::Time(TimeFormat::default()),
            "date-time" => Fmt::DateTime(DateTimeFormat::default()),
            "duration" => Fmt::Duration(DurationFormat::default()),
            "epoch-seconds" => Fmt::EpochSeconds(EpochSecondsFormat::default()),
            _ => Fmt::Period(PeriodFormat::default()),
        }
    }

    fn built_with_no_option(format: &str) -> Result<Fmt, String> {
        let built = format_of(format, &Options::default())?;
        built.map_err(|error| error.to_string())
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

    /// Every write of a value, by value and by its parts, into a `String` and a `Vec<u8>` that each
    /// hold [`BEFORE`] already, and `is_writable` and `is_writable_parts`.
    fn writes(&self, value: &Val) -> Result<Writes, String> {
        let mut writes = Writes::default();
        macro_rules! into_both {
            ($entry:literal, $write:expr) => {{
                let mut text = String::from(BEFORE);
                let answer = $write(&mut text).map_err(|e| refused_of(&Refusal::from(e)));
                writes
                    .answers
                    .push((concat!($entry, " into text"), answer, text));
                let mut octets = BEFORE.as_bytes().to_vec();
                let answer = $write(&mut octets).map_err(|e| refused_of(&Refusal::from(e)));
                let octets = String::from_utf8(octets).expect("UTF-8");
                writes
                    .answers
                    .push((concat!($entry, " into octets"), answer, octets));
            }};
        }
        match (*self, *value) {
            (Fmt::Date(format), Val::Date(date)) => {
                let (y, m, d) = (date.year(), date.month(), date.day());
                into_both!("write", |sink| format.write(sink, date));
                into_both!("write_parts", |sink| format.write_parts(sink, y, m, d));
                writes
                    .checks
                    .push(("is_writable", format.is_writable(date)));
                let check = format.is_writable_parts(y, m, d);
                writes.checks.push(("is_writable_parts", check));
            }
            (Fmt::Time(format), Val::Time(time)) => {
                let (h, m, s, n, o, u) = time_parts(time);
                into_both!("write", |sink| format.write(sink, time));
                into_both!("write_parts", |sink| format
                    .write_parts(sink, h, m, s, n, o, u));
                writes
                    .checks
                    .push(("is_writable", format.is_writable(time)));
                let check = format.is_writable_parts(h, m, s, n, o, u);
                writes.checks.push(("is_writable_parts", check));
            }
            (Fmt::DateTime(format), Val::DateTime(date_time)) => {
                let date = date_time.date();
                let (y, mo, d) = (date.year(), date.month(), date.day());
                let (h, mi, s, n, o, u) = time_parts(date_time.time());
                into_both!("write", |sink| format.write(sink, date_time));
                into_both!("write_parts", |sink| format
                    .write_parts(sink, y, mo, d, h, mi, s, n, o, u));
                writes
                    .checks
                    .push(("is_writable", format.is_writable(date_time)));
                let check = format.is_writable_parts(y, mo, d, h, mi, s, n, o, u);
                writes.checks.push(("is_writable_parts", check));
            }
            (Fmt::Duration(format), Val::Duration(duration)) => {
                let nanoseconds = duration.nanoseconds();
                into_both!("write", |sink| format.write(sink, duration));
                into_both!("write_parts", |sink| format.write_parts(sink, nanoseconds));
                writes
                    .checks
                    .push(("is_writable", format.is_writable(duration)));
                let check = format.is_writable_parts(nanoseconds);
                writes.checks.push(("is_writable_parts", check));
            }
            (Fmt::Period(format), Val::Period(period)) => {
                let months = period.months();
                into_both!("write", |sink| format.write(sink, period));
                into_both!("write_parts", |sink| format.write_parts(sink, months));
                writes
                    .checks
                    .push(("is_writable", format.is_writable(period)));
                let check = format.is_writable_parts(months);
                writes.checks.push(("is_writable_parts", check));
            }
            // A count's parts are the count: its one write is of the `i64`.
            (Fmt::EpochSeconds(format), Val::Seconds(seconds)) => {
                into_both!("write", |sink| format.write(sink, seconds));
                writes
                    .checks
                    .push(("is_writable", format.is_writable(seconds)));
            }
            _ => return Err("a value of another type".into()),
        }
        Ok(writes)
    }

    /// The write of a text as given, into a `String` and a `Vec<u8>` that each hold [`BEFORE`]
    /// already, and `is_writable_str`.
    fn write_str(&self, text: &str) -> Writes {
        let mut writes = Writes::default();
        macro_rules! both {
            ($format:expr) => {{
                let format = $format;
                let mut sink = String::from(BEFORE);
                let answer = format.write_str(&mut sink, text);
                let answer = answer.map_err(|e| refused_of(&Refusal::from(e)));
                writes.answers.push(("write_str into text", answer, sink));
                let mut octets = BEFORE.as_bytes().to_vec();
                let answer = format.write_str(&mut octets, text);
                let answer = answer.map_err(|e| refused_of(&Refusal::from(e)));
                let octets = String::from_utf8(octets).expect("UTF-8");
                writes
                    .answers
                    .push(("write_str into octets", answer, octets));
                writes
                    .checks
                    .push(("is_writable_str", format.is_writable_str(text)));
            }};
        }
        match *self {
            Fmt::Date(format) => both!(format),
            Fmt::Time(format) => both!(format),
            Fmt::DateTime(format) => both!(format),
            Fmt::Duration(format) => both!(format),
            Fmt::Period(format) => both!(format),
            Fmt::EpochSeconds(format) => both!(format),
        }
        writes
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

/// The writer's reasons that the README lists: a write gives each with the refusal of a value it
/// cannot write, `Unwritable`.
const WRITER_REASONS: [&str; 4] = ["FRACTION", "MAGNITUDE", "MONTHS_RANGE", "YEAR"];

/// The format of the widest bounds of a count, which reads and writes every count a format can.
fn widest() -> EpochSecondsFormat {
    EpochSecondsFormat::builder()
        .max_length(512)
        .min(-999_999_999_999_999)
        .max(999_999_999_999_999)
        .build()
        .expect("a format of the widest bounds")
}

/// What a write is to answer: a text, or a refusal.
#[derive(Debug)]
enum Wanted {
    Written(String),
    Refused(Refused),
}

/// What sinks held before a write, so that what a write appended is told from it.
const BEFORE: &str = "before ";

/// What each write of a value or a text answered, with the sink after it, which held [`BEFORE`];
/// and what each check of the write answered.
#[derive(Debug, Default)]
struct Writes {
    answers: Vec<(&'static str, Result<(), Refused>, String)>,
    checks: Vec<(&'static str, bool)>,
}

/// Where a refusal answered differs from the one expected, each part compared alone: its kind, its
/// reason or constraint, its index where one is expected, its count where one is expected, and its
/// bound.
fn refusal_differs(expected: &Refused, answered: &Refused) -> Option<String> {
    let what = format!("refused {answered:?}, where the case refuses {expected:?}");
    if answered.kind != expected.kind {
        return Some(format!("the kind: {what}"));
    }
    if answered.name != expected.name {
        return Some(format!("the reason or constraint: {what}"));
    }
    if expected.index.is_some() && answered.index != expected.index {
        return Some(format!("the index: {what}"));
    }
    if expected.count.is_some() && answered.count != expected.count {
        return Some(format!("the count: {what}"));
    }
    if answered.bound != expected.bound {
        return Some(format!("the bound: {what}"));
    }
    None
}

/// Where a read's answer differs from the case's: the verdict, the value read, or the refusal.
fn read_differs(expected: &Said, answered: &Said) -> Option<String> {
    match (expected, answered) {
        (Said::Accepted(expected), Said::Accepted(answered)) => (answered != expected)
            .then(|| format!("the value read: {answered:?}, where the case reads {expected:?}")),
        (Said::Refused(expected), Said::Refused(answered)) => refusal_differs(expected, answered),
        (Said::Accepted(expected), Said::Refused(answered)) => Some(format!(
            "the verdict: refused {answered:?}, where the case reads {expected:?}"
        )),
        (Said::Refused(expected), Said::Accepted(answered)) => Some(format!(
            "the verdict: read {answered:?}, where the case refuses {expected:?}"
        )),
    }
}

/// Where the writes differ from what is wanted: the verdict, the text written, the refusal, a
/// refused write that appended to its sink, and the check of a write.
fn writes_differ(wanted: &Wanted, writes: &Writes) -> Option<String> {
    for (entry, answer, sink) in &writes.answers {
        let Some(appended) = sink.strip_prefix(BEFORE) else {
            return Some(format!("{entry} changed what its sink held: {sink}"));
        };
        match (wanted, answer) {
            (Wanted::Written(text), Ok(())) if appended == text => {}
            (Wanted::Written(text), Ok(())) => {
                return Some(format!(
                    "the text written: {entry} wrote {appended}, not {text}"
                ));
            }
            (Wanted::Written(text), Err(answered)) => {
                return Some(format!(
                    "the verdict: {entry} refused {answered:?}, where the case writes {text}"
                ));
            }
            (Wanted::Refused(expected), Ok(())) => {
                return Some(format!(
                    "the verdict: {entry} wrote {appended}, where the case refuses {expected:?}"
                ));
            }
            (Wanted::Refused(expected), Err(answered)) => {
                if !appended.is_empty() {
                    return Some(format!("{entry} refused, and appended {appended}"));
                }
                if let Some(difference) = refusal_differs(expected, answered) {
                    return Some(format!("{entry}: {difference}"));
                }
            }
        }
    }
    let written = matches!(wanted, Wanted::Written(_));
    for (entry, check) in &writes.checks {
        if *check != written {
            return Some(format!(
                "the check of a write: {entry} answered {check}, where the case {}",
                if written { "writes" } else { "refuses" }
            ));
        }
    }
    None
}

/// The bound that a refusal for an option carries, by the contract's rule: a length's is the
/// option as the case sets it, or its default; a bound on the value is the option as the case sets
/// it, or a count's default range where no bound of the side is set; `fraction_digits` is the
/// option.
fn bound_by_rule(
    format: &str,
    options: &Map<String, Value>,
    constraint: &str,
) -> Result<Figure, String> {
    let figure = |name: &str| options.get(name).and_then(Value::as_i64).map(i128::from);
    Ok(match constraint {
        "min_length" => Figure::Number(figure("min_length").unwrap_or(0)),
        "max_length" => Figure::Number(figure("max_length").unwrap_or(64)),
        "fraction_digits" => {
            Figure::Number(figure("fraction_digits").ok_or("states no fraction_digits")?)
        }
        bound if format == "epoch-seconds" => Figure::Number(match (bound, figure(bound)) {
            (_, Some(set)) => set,
            ("min", None) => -62_167_219_200,
            ("max", None) => 253_402_300_799,
            _ => return Err(format!("is refused for {bound}, which it does not set")),
        }),
        bound => match options.get(bound) {
            Some(Value::String(text)) => Figure::Value(self::bound(format, text)?),
            _ => return Err(format!("is refused for {bound}, which it does not set")),
        },
    })
}

/// The figure of a limit that the README lists. A period's months pass one end of a signed 32-bit
/// count or the other, and the bound is the end passed.
fn limit_bound(name: &str, negative: bool) -> Figure {
    Figure::Number(match (name, negative) {
        ("FRACTION_LENGTH", _) => 9,
        ("MONTHS_RANGE", true) => i128::from(i32::MIN),
        ("MONTHS_RANGE", false) => i128::from(i32::MAX),
        _ => i128::from(i64::MAX),
    })
}

/// A read's answer in the suite's terms.
fn said_of(answer: &Read) -> Said {
    match answer {
        Ok(value) => Said::Accepted(value.fields()),
        Err(refusal) => Said::Refused(refused_of(refusal)),
    }
}

/// A refusal of the library in the suite's terms, of every kind that a read or a write gives.
fn refused_of(refusal: &Refusal) -> Refused {
    let refused = |kind, name, index, count, bound| Refused {
        kind,
        name,
        index,
        count,
        bound,
    };
    let number = |figure: u64| Some(Figure::Number(i128::from(figure)));
    match *refusal {
        Refusal::DateTime(DateTimeParserError::Syntax { reason, index, .. }) => refused(
            Kind::Syntax,
            date_time_reason(reason),
            Some(index),
            None,
            None,
        ),
        Refusal::Span(SpanParserError::Syntax { reason, index, .. }) => {
            refused(Kind::Syntax, span_reason(reason), Some(index), None, None)
        }
        Refusal::DateTime(DateTimeParserError::Limit {
            limit,
            bound,
            index,
            ..
        })
        | Refusal::Span(SpanParserError::Limit {
            limit,
            bound,
            index,
            ..
        }) => refused(
            Kind::Limit,
            limit_name(limit),
            Some(index),
            None,
            Some(Figure::Number(i128::from(bound))),
        ),
        Refusal::DateTime(DateTimeParserError::Length {
            constraint,
            count,
            bound,
            ..
        })
        | Refusal::Span(SpanParserError::Length {
            constraint,
            count,
            bound,
            ..
        }) => refused(
            Kind::Constraint,
            constraint_name(constraint),
            None,
            Some(count),
            number(bound),
        ),
        Refusal::DateTime(DateTimeParserError::Bound {
            constraint, bound, ..
        }) => {
            let figure = match bound {
                DateTimeBound::Date(date) => Figure::Value(Val::Date(date)),
                DateTimeBound::Time(time) => Figure::Value(Val::Time(time)),
                DateTimeBound::DateTime(date_time) => Figure::Value(Val::DateTime(date_time)),
                DateTimeBound::EpochSeconds(seconds) => Figure::Number(i128::from(seconds)),
                other => panic!("{other:?} is no bound this reader knows"),
            };
            refused(
                Kind::Constraint,
                constraint_name(constraint),
                None,
                None,
                Some(figure),
            )
        }
        Refusal::Span(SpanParserError::Bound {
            constraint, bound, ..
        }) => {
            let figure = match bound {
                SpanBound::Duration(duration) => Figure::Value(Val::Duration(duration)),
                SpanBound::Period(period) => Figure::Value(Val::Period(period)),
                other => panic!("{other:?} is no bound this reader knows"),
            };
            refused(
                Kind::Constraint,
                constraint_name(constraint),
                None,
                None,
                Some(figure),
            )
        }
        Refusal::DateTime(DateTimeParserError::FractionDigits { bound, .. })
        | Refusal::Span(SpanParserError::FractionDigits { bound, .. }) => refused(
            Kind::Constraint,
            "fraction_digits",
            None,
            None,
            number(bound),
        ),
        Refusal::DateTime(DateTimeParserError::Unwritable { reason, .. })
        | Refusal::Span(SpanParserError::Unwritable { reason, .. }) => {
            refused(Kind::Unwritable, range_name(reason), None, None, None)
        }
        Refusal::DateTime(other) => panic!("{other:?} is no refusal this reader knows"),
        Refusal::Span(other) => panic!("{other:?} is no refusal this reader knows"),
    }
}

/// A writer's reason by the part that makes no value: a year past 9999 is `YEAR`, and a duration
/// past the library's range `MAGNITUDE`. Another part is no reason of the suite.
fn range_name(reason: RangeError) -> &'static str {
    match reason {
        RangeError::Year => "YEAR",
        RangeError::Magnitude => "MAGNITUDE",
        _ => "a part that makes no value",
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
