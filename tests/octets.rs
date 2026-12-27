//! Octets that are no UTF-8, and every octet in every place of a text of each format. A reader
//! holds the suite's `octets` cases; these ask what they cannot: each of the 256 octets, alone, as
//! a range of a larger text and with a fault before it.

use ltr8_datetime::{
    DateFormat, DateTimeParserError, DateTimeReason, DurationFormat, OffsetDateTimeFormat,
    OffsetTimeFormat, PeriodFormat, SpanParserError, SpanReason,
};

/// The reason and the index of a refusal of any of the five, by their names.
fn refusal<T, E: Into<Any>>(answer: Result<T, E>) -> Option<(&'static str, usize)> {
    match answer {
        Ok(_) => None,
        Err(error) => match error.into() {
            Any::DateTime(DateTimeParserError::Syntax { reason, index, .. }) => {
                Some((date_time_name(reason), index))
            }
            Any::Span(SpanParserError::Syntax { reason, index, .. }) => {
                Some((span_name(reason), index))
            }
            other => panic!("{other:?}"),
        },
    }
}

#[derive(Debug)]
enum Any {
    DateTime(DateTimeParserError),
    Span(SpanParserError),
}
impl From<DateTimeParserError> for Any {
    fn from(error: DateTimeParserError) -> Self {
        Any::DateTime(error)
    }
}
impl From<SpanParserError> for Any {
    fn from(error: SpanParserError) -> Self {
        Any::Span(error)
    }
}

fn date_time_name(reason: DateTimeReason) -> &'static str {
    match reason {
        DateTimeReason::Digit => "DIGIT",
        DateTimeReason::Separator => "SEPARATOR",
        DateTimeReason::Offset => "OFFSET",
        DateTimeReason::End => "END",
        DateTimeReason::Trailing => "TRAILING",
        // The reasons of a field that does not exist, which a digit that is out of its range has.
        _ => "FIELD",
    }
}

fn span_name(reason: SpanReason) -> &'static str {
    match reason {
        SpanReason::Digit => "DIGIT",
        SpanReason::Designator => "DESIGNATOR",
        SpanReason::Trailing => "TRAILING",
        SpanReason::End => "END",
        _ => "FIELD",
    }
}

/// The octets that any text of a format holds.
const FORM: &[u8] = b"0123456789-:.TtZzPWDHMSY+";

type Read = fn(&[u8]) -> Option<(&'static str, usize)>;

fn read_date(text: &[u8]) -> Option<(&'static str, usize)> {
    refusal(DateFormat::STANDARD.read(text))
}
fn read_time(text: &[u8]) -> Option<(&'static str, usize)> {
    refusal(OffsetTimeFormat::STANDARD.read(text))
}
fn read_date_time(text: &[u8]) -> Option<(&'static str, usize)> {
    refusal(OffsetDateTimeFormat::STANDARD.read(text))
}
fn read_duration(text: &[u8]) -> Option<(&'static str, usize)> {
    refusal(DurationFormat::STANDARD.read(text))
}
fn read_period(text: &[u8]) -> Option<(&'static str, usize)> {
    refusal(PeriodFormat::STANDARD.read(text))
}

/// A valid text, and for each of its places what stands there: a digit that any digit may replace,
/// or a fixed octet and the reason that another is refused for.
struct Shape {
    read: Read,
    text: &'static [u8],
    /// For each octet of the text: `d` is a digit that any digit replaces, `x` a digit that another
    /// may make a field that does not exist, `o` a letter or a sign that another of the form may
    /// replace by beginning another text of the form, and any other is the octet itself.
    places: &'static str,
}

const SHAPES: [Shape; 5] = [
    Shape {
        read: read_date,
        text: b"2026-01-01",
        places: "dddd-xx-xx",
    },
    Shape {
        read: read_time,
        text: b"10:20:30.5+01:02",
        places: "xx:xx:xxodoxx:xx",
    },
    Shape {
        read: read_date_time,
        text: b"2026-01-01T10:20:30.5Z",
        places: "dddd-xx-xxoxx:xx:xxodo",
    },
    Shape {
        read: read_duration,
        text: b"P1DT2H3M4.5S",
        places: "odoTdodododo",
    },
    Shape {
        read: read_period,
        text: b"P1Y2M",
        places: "ododo",
    },
];

/// Each of the 256 octets put in each place: where a digit goes, a digit is read and no other
/// octet is, and it is refused where it stands; where a fixed octet goes, that octet is read and no
/// other. A duration's and a period's places are each judged.
#[test]
fn every_octet_in_every_place_is_judged_alone_and_where_it_stands() {
    for shape in &SHAPES {
        assert_eq!((shape.read)(shape.text), None);
        for (place, kind) in shape.places.bytes().enumerate() {
            for octet in 0..=255u8 {
                let mut text = shape.text.to_vec();
                text[place] = octet;
                let answer = (shape.read)(&text);
                if octet.is_ascii_digit() && matches!(kind, b'd' | b'x') {
                    // A digit is read in a place of digits, and a field may refuse it.
                    assert!(kind == b'x' || answer.is_none(), "{text:?}");
                } else if octet == shape.text[place] {
                    assert_eq!(answer, None);
                } else if FORM.contains(&octet) {
                    // Another octet of the form may begin another text of the form, which is
                    // refused further on, or read.
                    if let Some((_, index)) = answer {
                        assert!(index >= place, "{text:?}");
                    }
                } else {
                    let (_, index) = answer.unwrap_or_else(|| panic!("{text:?} is read"));
                    assert_eq!(index, place, "{:?}", String::from_utf8_lossy(&text));
                    // Beside a character beyond ASCII the same, and as a range of a larger text.
                    let mut larger = b"\xE3\x81\x82".to_vec();
                    larger.extend(&text);
                    larger.extend(b"\xE3");
                    assert_eq!((shape.read)(&larger[3..3 + text.len()]), answer);
                }
            }
        }
    }
}

/// A character of every length of UTF-8 is refused at its first octet, whatever follows.
#[test]
fn a_character_beyond_ascii_is_refused_where_it_stands_whatever_follows() {
    let characters = [
        "\u{e9}",
        "\u{20ac}",
        "\u{1F600}",
        "\u{ff11}",
        "\u{660}",
        "\u{3042}",
    ];
    for shape in &SHAPES {
        for (place, kind) in shape.places.bytes().enumerate() {
            for character in characters {
                let mut text = shape.text[..place].to_vec();
                text.extend(character.as_bytes());
                text.extend(&shape.text[place + 1..]);
                let answer = (shape.read)(&text);
                if matches!(kind, b'd' | b'x') || kind != shape.text[place] {
                    let (_, index) = answer.expect("a fault");
                    assert_eq!(index, place, "{character:?} at {place}");
                }
            }
        }
    }
}

/// An octet that no UTF-8 holds, at the last place of a text that is whole before it, and alone.
#[test]
fn octets_that_are_no_utf_8_are_refused_by_every_entry_point_where_they_stand() {
    for shape in &SHAPES {
        for octet in [
            0x80u8, 0xBF, 0xC0, 0xC1, 0xC3, 0xE3, 0xED, 0xF0, 0xF4, 0xF5, 0xFF,
        ] {
            // Alone, at the start.
            let alone = [octet];
            let (_, index) = (shape.read)(&alone).expect("refused");
            assert_eq!(index, 0);
            // After the whole text, which is then refused as it has trailing octets.
            let mut after = shape.text.to_vec();
            after.push(octet);
            let answer = (shape.read)(&after);
            let (_, index) = answer.expect("refused");
            assert_eq!(index, shape.text.len(), "{octet:#x}");
            // In the middle of a text that is cut there, and as a range of a larger one.
            for cut in 1..shape.text.len() {
                let mut text = shape.text[..cut].to_vec();
                text.push(octet);
                let (_, index) = (shape.read)(&text).expect("refused");
                assert_eq!(index, cut);
                let mut larger = vec![b'0'; 7];
                larger.extend(&text);
                larger.extend(b"zz");
                assert_eq!(
                    (shape.read)(&larger[7..7 + text.len()]),
                    Some(((shape.read)(&text).unwrap().0, cut))
                );
            }
        }
    }
}

/// The reads of a `str`, of a `String`, of bytes and of a `Vec` answer alike, and an index is of
/// bytes where a character before it has several.
#[test]
fn an_index_counts_bytes() {
    // A character beyond ASCII is refused where it stands, so the index is its first byte, which
    // follows ASCII alone.
    let error = DateFormat::STANDARD.read("2026-0\u{e9}-01").unwrap_err();
    assert!(matches!(
        error,
        DateTimeParserError::Syntax {
            index: 6,
            reason: DateTimeReason::Digit,
            ..
        }
    ));
    let error = DurationFormat::STANDARD.read("PT1\u{20ac}").unwrap_err();
    assert!(matches!(
        error,
        SpanParserError::Syntax {
            index: 3,
            reason: SpanReason::Designator,
            ..
        }
    ));
    let text = String::from("2026-01-01");
    let bytes = text.clone().into_bytes();
    assert_eq!(
        DateFormat::STANDARD.read(&text),
        DateFormat::STANDARD.read(&bytes)
    );
    assert_eq!(
        DateFormat::STANDARD.read(&text),
        DateFormat::STANDARD.read(text.as_str())
    );
    assert_eq!(
        DateFormat::STANDARD.read(&text),
        DateFormat::STANDARD.read(&bytes[..])
    );
    assert_eq!(
        DateFormat::STANDARD.read(&text),
        DateFormat::STANDARD.read(b"2026-01-01")
    );
    assert_eq!(
        DateFormat::STANDARD.read(&text),
        DateFormat::STANDARD.read(&b"2026-01-01"[..])
    );
}
