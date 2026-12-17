# ltr8-datetime — RFC 3339 dates, times, durations and periods

A Rust library that reads and writes a date, a time with its offset, a date-time with its offset, a
duration and a period, strictly.

`src/read.rs` judges a text in one pass over its octets, `src/value.rs` holds the five values,
`src/write.rs` their text, `src/parser.rs` the parsers, their options and the judging of a length,
`src/error.rs` the refusals, and `src/lib.rs` the exports. `examples/measure.rs` measures time.

`README.md` is the account a consumer reads.

This repository is the Rust port of the ltr8-datetime project, one library in several languages,
managed from its hub, `../ltr8-datetime` ([ltr8-io/ltr8-datetime](https://github.com/ltr8-io/ltr8-datetime)).
The hub holds what every port shares:

- the issues, for every port: this repository takes none and keeps no list of outstanding work;
- `conformance/` — the suite that says the ports agree;
- `docs/surface.md` — each question's name in each language;
- `docs/differences.md` — the differences that are deliberate;
- `docs/releasing.md` — the rules every release keeps.

Five rules are the project's:

- **No port is the reference.** The standards are. Where two ports differ is settled by reading
  RFC 3339, and never by what another port answers. What the hub does not answer is asked there.
- **The value's type is the library's own**, since Rust has no type that holds each of the five
  exactly. A text is anything that gives its bytes, and the library judges every octet itself.
- **A read refuses with a typed error** that carries a stable reason and an index, or the option
  broken. They are the contract between ports; the message is this port's own. No read panics.
- **A change starts from an issue at the hub**, which a commit and a pull request name as
  `Refs ltr8-io/ltr8-datetime#N` and never close. No issue is opened here, and no pull request is
  taken from outside the project (`CONTRIBUTING.md`).
- **The ports agree on `MAJOR.MINOR`, and the patch is this port's own.** `Cargo.toml` holds the
  version last agreed for release; publishing is the owner's act (Releasing).

## Build

**This list is the CI job, in order** (`.github/workflows/ci.yml`).

```bash
./scripts/fetch-references.sh    # the hub's suite, at its pinned commit
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi    # a target with no standard library
./scripts/test-lowest.sh    # the tests, on the oldest serde_json that Cargo.toml admits
./scripts/test-planted.sh   # the suite's reader fails on wrong answers planted in a copy
```

CI runs the job on Rust 1.85, the oldest `Cargo.toml` admits, and on the newest released. A
toolchain is named on the command line to run another than the default: `cargo +1.85 test`. The
test of `tests/limits.rs` that refuses a text of 1 GiB makes it of zero bytes, which no read
touches. `tests/second_reading.rs` takes about a minute in a debug build.

The suite is pinned by its commit in `scripts/fetch-references.sh`, and moving it is a change like
any other. **A suite that is not fetched fails the tests**, and is never skipped.
`LTR8_HUB_DATETIME` names another checkout of the hub, so that the port is tested on a change to the
suite before the pin moves. `scripts/test-planted.sh` copies the suite with wrong answers in it
three times, and fails unless the reader fails and names each one: the hub's four
(`conformance/tools/ltr8cases.py plant`), one wrong answer of each member the reader compares, in
each field of each value (`scripts/plant-answers.py`), and a fault of layout in two files. The
reader's own tests are in `tests/hub/main.rs`.
**Time is measured, and one test alone holds a clock** (a text of 1 GiB is refused in under 5 ms).
`cargo build --release --example measure`, then `measure <what>`; the names are in the example. The
README's figures are from it, and the dearest text is the duration of 512 octets led by zeros. Run
it again before the figures are changed.

`Cargo.lock` is committed, so that a dependency's new version breaks no build here.

## A change

All work goes through a pull request: a branch off `main`, a pull request against `main`, and
nothing committed to `main` directly. A pull request of code is reviewed by someone who did not
write it. Whoever writes a change does not merge it.

Before a pull request, run these and report the results:

1. **The CI job, every step and in its order** (Build), on both versions of Rust. Count the tests
   that ran, and the suite's cases.
2. **A fix's test fails without the fix.** Undo the change in a copy, run the new test, watch it
   fail.
3. **Comments in every edited file say why, never what** (Conventions).
4. **`README.md` and `CHANGELOG.md` say what the library now does**, where a caller can see the
   change.
5. **Each invariant below still names the test that holds it**, and each is broken once, in a copy,
   to see that test fail.
6. **A change to the surface** is a change to the hub's `docs/surface.md` too.

A commit ends with `Refs ltr8-io/ltr8-datetime#N`, where the hub has an issue, then the co-author
line. CI is matched to the head commit: `gh run list --commit "$(git rev-parse HEAD)"`.

## Releasing

A release waits for the owner's word, and publishing is the owner's own act. A published version is
permanent: crates.io makes a version public at once and holds nothing for a review, and a yank
stops new dependents and deletes nothing. So the owner approves before it is published. A minor or
major version is the project's, released in every port together under the hub's
`docs/releasing.md`; a patch is this port's own, released here alone by the same steps.

1. A pull request sets the version, in `Cargo.toml` and in `Cargo.lock` alike, and removes
   `publish = false`. It gives `CHANGELOG.md`'s `## Unreleased` section its version and day, and
   gives the README its install line in place of "Nothing is released yet". It sets nothing else.
2. That pull request is merged, and CI is green for its merge commit on `main`, matched by SHA
   (`gh run list --commit <sha>`). That commit is tagged `v<version>`, on the owner's word.
3. The owner reviews `cargo package --list`, which names the files of the archive, and the archive
   itself in `target/package/`, which `cargo package --locked` writes.
4. From the tagged merge commit, the owner runs `cargo publish --locked` by hand with a token of
   their own. crates.io has no pending publisher, so the first version cannot be published by a
   workflow, and nothing but publishing takes the name.
5. Trusted publishing and `release.yml`, on a pushed tag `v*`, follow for the second version, as
   `docs/port-setup.md` of ltr8-io-standards lists under Rust, Release.

## Conventions

- One runtime dependency, `ltr8-unicode-units` (`"1.0"`), of the ltr8 family, and `serde_json` the
  only dev-dependency, at 1.0.30, the oldest that is tested (`scripts/test-lowest.sh`).
  `#![no_std]`, and `alloc` only through that dependency, which this crate takes with its default
  `alloc` feature and which declares `extern crate alloc`, and no unsafe code in the library, which
  `src/lib.rs` forbids by a line a test requires
  (`the_crate_depends_on_the_family_alone_and_holds_no_unsafe`). `Cargo.toml` denies it elsewhere,
  and `tests/allocations.rs` alone allows it, for an allocator that counts.
- **A comment says why, never what.** Present tense, current contract: no dates, no "used to", no
  "no longer". An edit deletes the comments it makes untrue. The public surface is the one place a
  comment says what.
- A behaviour is pinned by a test that asserts results exactly: the whole answer, not that it
  contains or is shorter than.
- No literal control, BOM, NEL, LS or PS character in source or tests: an escape.
- Prose wraps at 100 columns, tables and URLs apart, in `CLAUDE.md`, `NOTICE` and the workflow too.
  `rustfmt` wraps no comment, so the length of one is checked by hand.
- Every public type has `Debug`, which `Cargo.toml`'s lint holds.
- No octet is judged by a function of the host that reads more than the standard: ASCII's own
  functions only.
- **Every sum on a date, a duration or an offset is checked**: it saturates or is held in a wider
  type, so that no build panics in debug or wraps in release.

## Invariants

Each is easy to break silently; the test that holds it is named.

- **Every case of the hub's suite runs and passes, but the 20 of `lone_surrogates` and the 14 of the
  writer's `YEAR`, `MAGNITUDE` and `MONTHS_RANGE`**, which the port declares it lacks: no `str` of
  Rust's holds a lone surrogate, and no value of this library has a year past 9999, a duration past
  its range or a period past it. The 488 of `octets` run, since a read takes bytes that are no
  UTF-8 (`tests/hub`). The counts are asserted by family and in all, and so is the README's table of
  capabilities. The 7 cases that state an option below 0 run as refusals of the options, since a
  `usize` cannot hold one (`the_port_answers_every_case`). A case of an option that the reader does
  not know fails (`a_case_of_an_option_not_known_fails`), a wrong answer is found
  (`a_wrong_answer_fails`, `scripts/test-planted.sh`), an index past the end of its text is a fault
  of the suite (`an_index_past_the_end_of_its_text_is_a_fault`), a suite not fetched fails
  (`a_suite_that_is_not_fetched_fails`), and one of another version is refused by name
  (`a_suite_of_another_version_is_refused_by_name`).
- **The length is judged first, in code points**, and from the length of the text in octets alone
  where that settles it: a text of more than four times the maximum, or of fewer octets than the
  least, is refused unread, and one between is counted
  (`the_length_is_refused_whatever_else_is_wrong`, `the_length_is_counted_in_code_points`, a unit
  test of `src/parser.rs`). That a text of 1 GiB is not read in full is held by the time of its
  refusal, the one clock in a test (`a_text_of_any_size_is_refused_for_its_size_alone`).
- **The default maximum is 64 code points and the upper bound 512**, each read at its size and one
  more, through every read
  (`a_duration_or_a_period_of_64_code_points_is_read_and_one_more_is_refused`,
  `the_upper_bound_is_read_and_one_more_is_refused`), a character, and a maximal subpart of
  ill-formed octets, counted as one (`a_character_counts_one_code_point`), a range of a larger text
  held to its own length (`a_range_is_held_to_its_own_length`), and a `min_length` read the same way
  (`a_text_shorter_than_min_length_is_refused_and_one_as_long_is_read`).
- **Options that are not allowed make no parser, with the message that says which, and options that
  admit nothing do** (`options_that_are_not_allowed_make_no_parser`,
  `a_length_that_admits_no_text_makes_no_parser`, `options_that_admit_nothing_make_a_parser`). A
  setter called twice keeps the second (`an_option_given_twice_keeps_the_second`).
- **The options are judged in the order of the contract**
  (`the_first_option_that_is_broken_is_named`), and each bound at and either side of the bound
  (`each_bound_is_judged_at_the_bound_and_either_side`), a time by its time of day at UTC
  (`a_time_is_bound_by_its_time_of_day_at_utc`), a date-time by its instant, over more than 64 bits
  (`a_date_time_is_bound_by_its_instant`), a duration and a period by their signed value
  (`a_duration_is_bound_by_its_signed_length_and_a_period_by_its_signed_months`), the fraction by
  its places (`a_fraction_is_a_whole_number_of_the_places_given`) and a step by magnitude
  (`a_duration_is_a_multiple_by_its_magnitude`).
- **Every read agrees with a second reading**, which knows no line of the library: a derivative of
  regular expressions for the forms, a rule of the last character for the reasons, and arithmetic
  held in 128 bits, over every short text, every octet in every place and random texts with faults
  at once (`tests/second_reading.rs`, all its tests), over every day of years 0000 to 9999
  (`every_day_about_the_ends_and_the_leap_centuries_is_read_as_the_calendar_has_it`,
  `the_instants_of_every_day_are_a_day_apart_from_year_0000_to_9999`) and at the edges of the
  magnitude (`the_edges_of_the_magnitude_are_read_as_the_second_reading_reads_them`).
- **Every octet is judged alone, in every place**, and a character beyond ASCII is refused at its
  first octet whatever follows (`every_octet_in_every_place_is_judged_alone_and_where_it_stands`,
  `a_character_beyond_ascii_is_refused_where_it_stands_whatever_follows`,
  `octets_that_are_no_utf_8_are_refused_by_every_entry_point_where_they_stand`,
  `an_index_counts_bytes`).
- **A value that does not exist is not made** (`a_date_that_does_not_exist_is_not_made`,
  `a_time_that_does_not_exist_is_not_made`,
  `a_duration_is_made_within_2_to_the_63_less_one_either_side_of_zero`,
  `a_period_holds_any_i32_of_months`), and a value made from fields holds them and reads back from
  its text (`a_value_holds_the_fields_it_was_made_of_and_reads_back_from_its_text`).
- **Two values are equal where their fields are**, with one hash
  (`two_values_are_equal_where_what_was_written_is`, `a_hash_follows_every_field`), and the orders
  are the contract's: a time's by time of day at UTC, a date-time's by instant
  (`the_order_of_times_is_the_time_of_day_at_utc`,
  `the_order_of_date_times_is_the_instant_over_more_than_64_bits`,
  `the_order_of_dates_is_the_calendar`). Neither of the two is `Ord`, which a `compile_fail`
  doctest on each holds.
- **A value is written as the contract writes it**: the fewest fraction digits, an offset of 0 as
  the reading of `Z` says (`Z` for the unknown offset and `+00:00` for a known 0 under the default,
  RFC 9557's; `-00:00` and `Z` under RFC 3339's, `ZReading` and `text(z_reading)`), a duration in
  hours, `PT0S` and `P0M` for zero (`a_value_is_written_as_the_contract_writes_it`,
  `every_value_is_written_as_the_second_reading_writes_it_and_reads_back`), padded as a `String` is
  (`a_value_is_padded_as_a_string_is`).
- **A `Z` is read as `ZReading` says**, RFC 9557's by default: the unknown offset, where RFC 3339's
  first text has a known 0. No setting refuses a text or moves a bound, the plain writer writes
  under the default, and a value made from fields takes the caller's choice of a 0
  (`tests/z_reading.rs`).
- **A duration converts to and from `core::time::Duration`** and refuses what the other cannot hold
  (`a_duration_converts_to_and_from_the_standard_librarys`).
- **A refusal says what it says, and holds nothing of the text**: each message and each `Debug` is
  compared whole (`a_refusal_of_a_date_or_time_says_what_and_where`,
  `a_refusal_of_a_span_says_what_and_where`, `a_refusal_of_an_option_names_it_and_holds_no_value`,
  `a_refusal_holds_nothing_of_a_text_whatever_it_is`, `a_value_out_of_range_says_which_field`).
  No message, `Debug`, field or source holds a character of the text or names one by its code
  point, for a length, a character beyond ASCII and octets that are no UTF-8
  (`a_refusal_for_a_length_or_a_character_holds_no_character_and_names_none`).
- **The errors, the reasons and `Constraint` and `RangeError` are `#[non_exhaustive]`**, which a
  `compile_fail,E0004` doctest on each holds: a `match` that names every member is refused. So are
  the variants of both errors, which a `compile_fail,E0639` doctest on each holds: a program cannot
  make one. `BuildError`'s field is private, held by a `compile_fail` doctest.
- **Every setter, `build` and every constructor is `const`**, so a `static` holds a parser that uses
  every option (`a_parser_and_a_builder_can_be_constants`, `values_are_constants`).
- **Every public type is `Copy`, `Eq`, `Hash`, `Send`, `Sync`, `UnwindSafe` and `RefUnwindSafe`**
  (`each_type_is_plain_data`), and an error has no source
  (`each_error_is_an_error_without_a_source`).
- **The library has one dependency, of the family, and allocates nothing itself**, though a
  `no_std` program needs a global allocator for the dependency's crate
  (`the_crate_depends_on_the_family_alone_and_holds_no_unsafe`): CI builds for `thumbv7m-none-eabi`,
  and a read, a refusal, a judgement and a write make no allocation
  (`a_read_a_refusal_and_a_judgement_allocate_nothing`, `tests/allocations.rs`).
- **The suite's reader refuses what the contract says it must fail**: an option it does not know and
  an unknown member of an answer (`a_case_of_an_option_not_known_fails`,
  `an_unknown_member_of_an_answer_fails`).
