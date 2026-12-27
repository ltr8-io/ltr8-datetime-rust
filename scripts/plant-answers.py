"""Plants one wrong answer of each kind the reader compares, or a fault of layout, in a copy of the
hub's suite, and prints the id of each case it changed, or the name of the file, one a line.

Each wrong answer is planted in a case that the reader runs and that nothing else would refuse: the
answer is changed in one place, and a case that holds an option or a second thing is taken only
where the member is of that thing. A line may be followed by a tab and the words that the reader's
failure has to hold.

usage: plant-answers.py answers|layout HUB_CASES_DIR OUT_DIR [LTR8CASES_PY]
"""

import json
import shutil
import sys
from pathlib import Path

FORMATS = ["date", "time", "date-time", "duration", "period", "epoch-seconds"]

FIELDS = {
    "date": ["year", "month", "day"],
    "time": ["hour", "minute", "second", "nanosecond", "offset_minutes", "unknown_offset"],
    "date-time": [
        "year", "month", "day", "hour", "minute", "second", "nanosecond", "offset_minutes",
        "unknown_offset",
    ],
    "duration": ["nanoseconds"],
    "period": ["months"],
    "epoch-seconds": ["seconds", "text"],
}  # fmt: skip

ANY_VALUE = {
    "date": {"year": 2026, "month": 1, "day": 1},
    "time": {"hour": 1, "minute": 2, "second": 3, "nanosecond": 0, "offset_minutes": 0,
             "unknown_offset": False},
    "date-time": {"year": 2026, "month": 1, "day": 1, "hour": 1, "minute": 2, "second": 3,
                  "nanosecond": 0, "offset_minutes": 0, "unknown_offset": False},
    "duration": {"nanoseconds": "1"},
    "period": {"months": 1},
    "epoch-seconds": {"seconds": 1, "text": "1"},
}  # fmt: skip
ANY_TEXT = {
    "date": "2026-01-01",
    "time": "01:02:03Z",
    "date-time": "2026-01-01T01:02:03Z",
    "duration": "PT0.000000001S",
    "period": "P1M",
    "epoch-seconds": "1",
}

DATE_TIME_REASONS = ["DIGIT", "SEPARATOR", "OFFSET", "END", "TRAILING", "MONTH", "DAY"]
SPAN_REASONS = ["DIGIT", "DESIGNATOR", "COMPONENT", "ORDER", "END", "TRAILING", "EMPTY"]

CONSTRAINTS = [
    "min_length", "max_length", "fraction_digits", "min", "exclusive_min", "max", "exclusive_max",
    "multiple_of",
]  # fmt: skip
LENGTHS = ["min_length", "max_length"]

# The writer's reasons, whose capabilities the port declares it lacks.
WRITER_REASONS = ["YEAR", "MAGNITUDE", "MONTHS_RANGE", "FRACTION"]


def load(directory: Path):
    return [(p, json.loads(p.read_text(encoding="ascii"))) for p in sorted(directory.glob("*.json"))]


def has_array(value) -> bool:
    if isinstance(value, list):
        return True
    if isinstance(value, dict):
        return any(has_array(v) for v in value.values())
    return False


def runs(case) -> bool:
    """Whether the reader runs the case: it is none that the port declares it lacks."""
    if case.get("format") not in FORMATS:
        return False
    if has_array(case):
        return False
    if "value" in case and case.get("refused", {}).get("reason") in WRITER_REASONS:
        return False
    return not ("value" in case and case["value"].get("nanosecond", 0) != 0)


def next_constraint(name: str) -> str:
    """Another constraint of the same kind: a length for a length, whose refusal holds a count, and
    another option for another, whose refusal holds none."""
    group = LENGTHS if name in LENGTHS else [c for c in CONSTRAINTS if c not in LENGTHS]
    return group[(group.index(name) + 1) % len(group)]


def answers(loaded, tools):
    taken: set[str] = set()
    past_the_end: list[str] = []
    touched: set[Path] = set()
    planted: list[str] = []

    def plant(label, fits, mutate):
        for path, data in loaded:
            for case in data["cases"]:
                if case["id"] not in taken and runs(case) and fits(case):
                    mutate(case)
                    taken.add(case["id"])
                    touched.add(path)
                    planted.append(case["id"])
                    return case
        raise SystemExit(f"no case to plant: {label}")

    plain = lambda c: not c.get("options")
    octets = lambda c: "octets" in c
    accepted = lambda c: isinstance(c.get("accepted"), dict)
    refusal = lambda c: isinstance(c.get("refused"), dict)

    # Each field of each value that a case states.
    for fmt in FORMATS:
        for field in FIELDS[fmt]:
            def change(case, field=field):
                value = case["accepted"][field]
                if isinstance(value, bool):
                    case["accepted"][field] = not value
                elif isinstance(value, int):
                    case["accepted"][field] = value + 1
                else:
                    case["accepted"][field] = value[:-1] + ("1" if value[-1] == "0" else "0")

            plant(
                f"{fmt} {field}",
                lambda c, fmt=fmt, field=field: c["format"] == fmt and plain(c) and accepted(c)
                and not octets(c) and field in c["accepted"],
                change,
            )
    # A value whose last field is the one that is wrong, and a time of each unknown offset.
    plant(
        "an unknown offset that is not stated",
        lambda c: c["format"] == "time" and plain(c) and accepted(c)
        and c["accepted"]["unknown_offset"] is True,
        lambda c: c["accepted"].update(unknown_offset=False),
    )
    plant(
        "an offset of one minute more",
        lambda c: c["format"] == "date-time" and plain(c) and accepted(c)
        and c["accepted"]["offset_minutes"] < 0,
        lambda c: c["accepted"].update(offset_minutes=c["accepted"]["offset_minutes"] - 1),
    )
    # A count's date-time, which its conversion is held to.
    plant(
        "an epoch-seconds date-time a second later",
        lambda c: c["format"] == "epoch-seconds" and accepted(c) and "date_time" in c["accepted"]
        and c["accepted"]["date_time"][-2] in "012345678",
        lambda c: c["accepted"].update(
            date_time=c["accepted"]["date_time"][:-2] + chr(ord(c["accepted"]["date_time"][-2]) + 1) + "Z"
        ),
    )
    # The written text of every format, of a read and of a value.
    for fmt in FORMATS:
        plant(
            f"{fmt} written",
            lambda c, fmt=fmt: c["format"] == fmt and plain(c) and accepted(c) and "input" in c,
            lambda c: c.update(written=c["written"] + "x"),
        )
        plant(
            f"{fmt} written of a value",
            lambda c, fmt=fmt: c["format"] == fmt and "value" in c and "written" in c,
            lambda c: c.update(written=c["written"] + "x"),
        )
        plant(
            f"{fmt} written, shorter",
            lambda c, fmt=fmt: c["format"] == fmt and plain(c) and accepted(c) and "input" in c
            and len(c["written"]) > 1,
            lambda c: c.update(written=c["written"][:-1]),
        )
    # A verdict: an accepted text that is said to be refused, and a refused one that is said to
    # be accepted with a value.
    for fmt in FORMATS:
        def refused_instead(case):
            del case["accepted"]
            del case["written"]
            case["refused"] = {"reason": "DIGIT", "index": 0}

        plant(
            f"{fmt} accepted said to be refused",
            lambda c, fmt=fmt: c["format"] == fmt and plain(c) and accepted(c) and "input" in c,
            refused_instead,
        )
    for fmt in FORMATS:
        def accepted_instead(case, fmt=fmt):
            del case["refused"]
            case["accepted"] = ANY_VALUE[fmt]
            case["written"] = ANY_TEXT[fmt]

        plant(
            f"{fmt} refused said to be accepted",
            lambda c, fmt=fmt: c["format"] == fmt and plain(c) and refusal(c) and "input" in c,
            accepted_instead,
        )
    # A reason, with its index, of each format and of octets.
    for fmt in FORMATS:
        reasons = SPAN_REASONS if fmt in ("duration", "period") else DATE_TIME_REASONS

        def other(case, reasons=reasons):
            now = case["refused"]["reason"]
            case["refused"]["reason"] = next(r for r in reasons if r != now)

        plant(
            f"{fmt} reason",
            lambda c, fmt=fmt: c["format"] == fmt and plain(c) and refusal(c) and "reason" in c["refused"]
            and "input" in c,
            other,
        )
        plant(
            f"{fmt} reason of octets",
            lambda c, fmt=fmt: c["format"] == fmt and octets(c) and refusal(c) and "reason" in c["refused"],
            other,
        )
    # An index: of a text, one that is past the end, one at a character beyond ASCII, one of
    # octets, one of octets past the end, one before.
    for fmt in FORMATS:
        plant(
            f"{fmt} index",
            lambda c, fmt=fmt: c["format"] == fmt and plain(c) and refusal(c) and "index" in c["refused"]
            and "input" in c,
            lambda c: c["refused"].update(index=c["refused"]["index"] + 1),
        )
        plant(
            f"{fmt} index of octets",
            lambda c, fmt=fmt: c["format"] == fmt and octets(c) and refusal(c) and "index" in c["refused"]
            and c["refused"]["index"] > 0,
            lambda c: c["refused"].update(index=c["refused"]["index"] - 1),
        )
    plant(
        "index past the end",
        lambda c: c["format"] == "date" and plain(c) and refusal(c) and "index" in c["refused"]
        and "input" in c and c["refused"]["index"] == len(c["input"]),
        lambda c: c["refused"].update(index=len(c["input"]) + 1),
    )
    past_the_end.append(planted[-1])
    plant(
        "index of octets past the end",
        lambda c: octets(c) and refusal(c) and "index" in c["refused"],
        lambda c: c["refused"].update(index=len(c["octets"]) // 2 + 1),
    )
    past_the_end.append(planted[-1])
    plant(
        "index at a character beyond ASCII",
        lambda c: plain(c) and refusal(c) and "index" in c["refused"] and isinstance(c.get("input"), str)
        and c["refused"]["index"] < len(c["input"]) and ord(c["input"][c["refused"]["index"]]) > 127,
        lambda c: c["refused"].update(index=c["refused"]["index"] + 1),
    )
    # A constraint, of each option the suite names.
    for name in CONSTRAINTS:
        plant(
            f"constraint {name}",
            lambda c, name=name: refusal(c) and c["refused"].get("constraint") == name,
            lambda c: c["refused"].update(constraint=next_constraint(c["refused"]["constraint"])),
        )
    # Version 3's: the count of a refusal for a length, of a read and of a write; a value written
    # under options, and refused; and a spelling out of bounds.
    for name in LENGTHS:
        plant(
            f"count of {name}",
            lambda c, name=name: refusal(c) and c["refused"].get("constraint") == name
            and "input" in c,
            lambda c: c["refused"].update(count=c["refused"]["count"] + 1),
        )
        plant(
            f"count of {name} of a write",
            lambda c, name=name: refusal(c) and c["refused"].get("constraint") == name
            and "value" in c,
            lambda c: c["refused"].update(count=c["refused"]["count"] - 1),
        )
    plant(
        "a value written under options",
        lambda c: "value" in c and "written" in c and c.get("options", {}).keys() - {"z_reading"},
        lambda c: c.update(written=c["written"] + "x"),
    )
    plant(
        "a value written, said to be refused",
        lambda c: "value" in c and "written" in c and c.get("options", {}).keys() - {"z_reading"},
        lambda c: (c.pop("written"), c.__setitem__("refused", {"constraint": "min"})),
    )
    plant(
        "a value refused for a bound, said to be written",
        lambda c: "value" in c and c.get("refused", {}).get("constraint") in ("min", "max"),
        lambda c: (c.pop("refused"), c.__setitem__("written", "0")),
    )
    plant(
        "a value refused for a reason, said to be refused for a bound",
        lambda c: "value" in c and c.get("refused", {}).get("reason") == "DIGIT",
        lambda c: c.__setitem__("refused", {"constraint": "max"}),
    )
    plant(
        "a value refused for a bound, said to be refused for a reason",
        lambda c: "value" in c and c.get("refused", {}).get("constraint") == "max",
        lambda c: c.__setitem__("refused", {"reason": "DIGIT"}),
    )
    plant(
        "a spelling out of bounds, written otherwise",
        lambda c: accepted(c) and "max_length" in c.get("options", {}) and "input" in c
        and len(c["written"]) > c["options"]["max_length"],
        lambda c: c.update(written=c["written"] + "0"),
    )
    # The options: refused where they are not, and a case that is refused which is not.
    for fmt in FORMATS:
        def mend_options(case):
            case["options"] = {}

        plant(
            f"{fmt} options",
            lambda c, fmt=fmt: c["format"] == fmt and refusal(c) and c["refused"].get("options") is True
            and "input" not in c and "octets" not in c,
            mend_options,
        )
    plant(
        "options that make a format, said to make none",
        lambda c: accepted(c) and c.get("options") and "input" in c,
        lambda c: (c.pop("accepted"), c.pop("written"), c.pop("input"), c.__setitem__("refused", {"options": True})),
    )
    # A constraint said to be a reason, and a reason said to be a constraint.
    plant(
        "constraint said to be a reason",
        lambda c: refusal(c) and "constraint" in c["refused"] and "input" in c,
        lambda c: c.__setitem__("refused", {"reason": "DIGIT", "index": 0}),
    )
    plant(
        "reason said to be a constraint",
        lambda c: c["format"] in ("date", "time", "date-time") and plain(c) and refusal(c)
        and "reason" in c["refused"] and "input" in c,
        lambda c: c.__setitem__("refused", {"constraint": "min"}),
    )

    for path, data in loaded:
        if path in touched:
            path.write_text(tools.dump_family(data["family"], data["about"], data["cases"]), encoding="ascii")
    return [f"{id}\tpast the end" if id in past_the_end else id for id in planted]


def layout(files):
    notes = []
    one, two = files[0], files[1]
    lines = one.read_text(encoding="ascii").split("\n")
    first = json.loads(lines[1].rstrip(","))
    second = json.loads(lines[2].rstrip(","))
    second["id"] = first["id"]
    lines[2] = json.dumps(second) + ("," if lines[2].endswith(",") else "")
    one.write_text("\n".join(lines), encoding="ascii")
    notes.append(f"{one.name}: {first['id']} appears twice")
    raw = two.read_bytes()
    two.write_bytes(raw.replace(b'"about": "', b'"about": "\xc3\xa9', 1))
    notes.append(f"{two.name}: neither printable ASCII nor a line feed")
    return notes


def main():
    kind, source, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(source, out)
    if kind == "layout":
        notes = layout(sorted(out.glob("*.json")))
    else:
        import importlib.util

        spec = importlib.util.spec_from_file_location("ltr8cases", sys.argv[4])
        tools = importlib.util.module_from_spec(spec)
        sys.modules["ltr8cases"] = tools
        spec.loader.exec_module(tools)
        notes = answers(load(out), tools)
    print("\n".join(notes))


main()
