//! What the engine promises, in the order the task asked for it.

#![allow(clippy::unwrap_used)]

use typst::foundations::Value;

use crate::expr::{Compiled, ExprError, byte_offset, line_column};

/// The error `source` raises when a caller asks its function with no
/// arguments.
fn error_of(source: &str) -> ExprError {
    let mut query = Compiled::new(source, &[]).unwrap();
    query.call(&[]).unwrap_err()
}

/// A module prelude without a trailing newline gets one before the wrapper's
/// function, so the two do not share a line.
#[test]
fn a_module_prelude_without_a_newline_still_compiles() {
    let mut query = Compiled::with_preludes("base * 2", &["base"], "let factor = 2", "").unwrap();
    assert_eq!(query.call(&[Value::Int(21)]).unwrap(), Value::Int(42));
}

/// One compile answers two different arguments. The test calls the function
/// value that compile kept twice, and parses the source once.
#[test]
fn one_compile_answers_two_calls() {
    let mut query = Compiled::new("rate * 2", &["rate"]).unwrap();
    assert_eq!(query.call(&[Value::Int(7)]).unwrap(), Value::Int(14));
    assert_eq!(query.call(&[Value::Int(21)]).unwrap(), Value::Int(42));
}

/// A query without parameters is one constant value, callable as often as a
/// caller likes.
#[test]
fn a_query_without_parameters_is_a_constant() {
    let mut query = Compiled::new("40 + 2", &[]).unwrap();
    assert_eq!(query.call(&[]).unwrap(), Value::Int(42));
    assert_eq!(query.call(&[]).unwrap(), Value::Int(42));
}

/// Parameters bind by position, and a name the author spelled right reads the
/// argument that its position carries.
#[test]
fn parameters_bind_by_position() {
    let mut query = Compiled::new("first * second", &["first", "second"]).unwrap();
    assert_eq!(
        query.call(&[Value::Int(6), Value::Int(7)]).unwrap(),
        Value::Int(42)
    );
}

/// An unknown name on line 3 of a three-line body reports line 3, at the
/// character that spells it. The wrapper's own line never reaches the author.
#[test]
fn an_unknown_name_reports_the_authors_line() {
    let err = error_of("let base = 2\nlet factor = 3\nbase * mispelt");
    assert_eq!(err.line, 3);
    assert_eq!(err.column, 8);
    assert_eq!(err.message, "unknown variable: mispelt");
    assert_eq!(err.hint, None);
}

/// A division by zero answers Typst's message rather than panicking the
/// process that asked, placed on the line that divides.
#[test]
fn a_division_by_zero_answers_an_error() {
    let err = error_of("let base = 1\nbase / 0");
    assert_eq!(err.message, "cannot divide by zero");
    assert_eq!((err.line, err.column), (2, 1));
}

/// Typst's own hint reaches the author, as the `hint:` line under the message.
#[test]
fn a_hint_reaches_the_error() {
    let err = error_of("x-kind");
    assert_eq!(err.message, "unknown variable: x-kind");
    assert!(
        err.hint
            .as_deref()
            .is_some_and(|hint| hint.contains("subtraction"))
    );
}

/// A source that does not parse fails the compile, placed in the author's own
/// line and carrying Typst's hint.
#[test]
fn a_syntax_error_fails_the_compile_on_its_line() {
    let Err(err) = Compiled::new("let good = 1\n#let bad = 2", &[]) else {
        panic!("a syntax error compiled");
    };
    assert_eq!(err.message, "the character `#` is not valid in code");
    assert_eq!((err.line, err.column), (2, 1));
    assert_eq!(err.hint.as_deref(), Some("you are already in code mode"));
}

/// A prelude runs before the source in the same body. The source can then read
/// every name the prelude binds.
#[test]
fn a_prelude_binds_a_name_for_the_source() {
    let mut query = Compiled::with_prelude("base + 2", &[], "let base = 40\n").unwrap();
    assert_eq!(query.call(&[]).unwrap(), Value::Int(42));
}

/// A three-line prelude leaves every reported line alone. An unknown name on
/// the source's own first line reports line 1, not line 4.
#[test]
fn a_prelude_does_not_shift_the_authors_line() {
    let prelude = "let base = 1\nlet factor = 2\nlet total = base * factor\n";
    let mut query = Compiled::with_prelude("base * mispelt", &[], prelude).unwrap();
    let err = query.call(&[]).unwrap_err();
    assert_eq!(err.message, "unknown variable: mispelt");
    assert_eq!((err.line, err.column), (1, 8));
}

/// A syntax error inside the prelude reports the prelude's own place, which is
/// the wrapper's: the author's source never lands there.
#[test]
fn a_prelude_that_does_not_parse_fails_the_compile() {
    let Err(err) = Compiled::with_prelude("1", &[], "let = 2\n") else {
        panic!("a broken prelude compiled");
    };
    assert_eq!((err.line, err.column), (1, 1));
}

/// An error with no place in the author's text, when the wrapper around it is
/// all there is.
#[test]
fn a_message_with_no_place_reports_the_first_character() {
    let err = ExprError::at_start("the query failed".to_owned());
    assert_eq!(err.message, "the query failed");
    assert_eq!(err.hint, None);
    assert_eq!((err.line, err.column), (1, 1));
}

/// An argument count that does not match the parameters has no place in the
/// author's text. The error reports the first character rather than a wrapper
/// span.
#[test]
fn an_unplaced_diagnostic_reports_the_first_character() {
    let mut query = Compiled::new("1", &[]).unwrap();
    let err = query.call(&[Value::Int(1)]).unwrap_err();
    assert_eq!((err.line, err.column), (1, 1));
}

/// Every character position round-trips through [`line_column`] and
/// [`byte_offset`], including a newline and the end of the source.
#[test]
fn a_place_round_trips_through_its_byte_offset() {
    let source = "aé\nbc";
    for offset in (0..=source.len()).filter(|offset| source.is_char_boundary(*offset)) {
        let (line, column) = line_column(source, offset).unwrap();
        assert_eq!(byte_offset(source, line, column), Some(offset), "{offset}");
    }
    assert_eq!(byte_offset(source, 3, 1), None);
    assert_eq!(
        byte_offset(source, 1, 9),
        None,
        "a column past the line's newline is outside the source"
    );
}

/// The validator reads the names Typst binds globally, and standard functions
/// and types work without a hand-kept list.
#[test]
fn the_global_names_include_standard_typst_functions() {
    let names = super::global_names();
    for name in ["lower", "upper", "regex", "datetime", "str", "int", "float"] {
        assert!(names.iter().any(|known| known == name), "missing {name}");
    }
}

/// The pinned world forwards every world method and answers `today` from the
/// clock [`crate::date`] owns.
#[test]
fn the_pinned_world_forwards_every_world_method_and_pins_today() {
    use typst::World as _;
    let world = super::synthetic_world("1".to_owned()).unwrap();
    let main = world.main();
    assert!(world.source(main).is_ok());
    let _ = world.file(main);
    let _ = world.book();
    let _ = world.font(0);
    let today = world.today(None).unwrap();
    let (year, month, day) = crate::date::today_ymd();
    assert_eq!(
        (today.year(), today.month(), today.day()),
        (Some(year), Some(month), Some(day))
    );
}
