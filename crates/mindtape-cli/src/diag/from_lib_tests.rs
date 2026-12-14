//! Library errors as `Diag`s: a `ConditionError`, a `typst_cleanup::Error`, and the
//! filter, recurrence, reference and breach errors.

use mindtape::recur::dates::RecurError;
use mindtape::{
    ConditionError, DateOverrideError, ExprError, FilterError, Location, RefError, Severity,
    Unknown, Violation, ViolationKind,
};

use super::render::render;
use super::{Diag, Kind, filter, line};

fn plain(diag: &Diag) -> String {
    render(diag, false)
}

/// Each `(error, expected)` pair as the CLI prints it, asserting the kind.
/// Every library error below fails the same way, and the loop lives once.
fn assert_failures<T>(cases: Vec<(T, &str)>)
where
    Diag: From<T>,
{
    for (err, expected) in cases {
        let diag = Diag::from(err);
        assert_eq!(diag.kind(), Kind::Failed);
        assert_eq!(plain(&diag), expected);
    }
}

/// A hook whose `when` fails at run time names the array and the entry it sits
/// in, so a reader can find it in the config.
#[test]
fn a_hook_error_names_its_section_and_index() {
    let err = mindtape::config::hooks::HookError {
        section: "on.rm",
        index: 2,
        when: "no_such_field == 1".to_owned(),
        source: Box::new(FilterError::UnknownField("no_such_field".to_owned())),
    };
    let diag: Diag = err.into();
    assert_eq!(diag.kind(), Kind::Usage);
    assert!(plain(&diag).contains("on.rm[2].when"), "{}", plain(&diag));
}

#[test]
fn a_condition_error_is_a_failure_with_a_next_step() {
    let task_field: Diag = ConditionError::TaskField("priority".to_owned()).into();
    assert_eq!(task_field.kind(), Kind::Failed);
    assert_eq!(
        plain(&task_field),
        "error: a condition can't read a task field: 'priority'\n\
         hint: use on_branch(), tty(), env(), weekday(), now() or format()\n"
    );
    let invalid: Diag = ConditionError::Invalid("tty() takes no arguments".to_owned()).into();
    assert_eq!(
        plain(&invalid),
        "error: invalid condition: tty() takes no arguments\n"
    );
}

#[test]
fn every_condition_error_is_a_failure_in_one_shape() {
    let cases = [
        (
            ConditionError::Parse("a '(' is never closed".to_owned()),
            "error: can't parse condition: a '(' is never closed\n",
        ),
        (
            ConditionError::Unsupported("'+' isn't an operator".to_owned()),
            "error: unsupported in condition: '+' isn't an operator\n",
        ),
        (
            ConditionError::UnknownPredicate("ttyy".to_owned()),
            "error: unknown predicate in condition: 'ttyy'\n\
             hint: use on_branch, tty, env, weekday, now, format, nonempty, contested, named or blocked\n",
        ),
    ];
    assert_failures(cases.to_vec());
}

#[test]
fn an_unknown_dict_lists_the_dicts_on_a_hint() {
    let err = FilterError::UnknownDict {
        name: "verb".to_owned(),
        unknown: Unknown::among("verb", ["verbs", "tags"]),
    };
    assert_eq!(
        plain(&Diag::from(err)),
        "error: unknown dict: 'verb'\nhint: did you mean verbs?\nhint: use one of: verbs, tags\n"
    );
}

#[test]
fn an_unknown_path_set_says_how_to_declare_it() {
    let err = FilterError::UnknownPathSet {
        name: "verb".to_owned(),
        unknown: Unknown::among("verb", ["verbs"]),
    };
    assert_eq!(
        plain(&Diag::from(err)),
        "error: unknown path set: '@verb': declare it as [dicts.verb]\n\
         hint: did you mean verbs?\nhint: use one of: verbs\n"
    );
}

/// A Typst query failure keeps Typst's own message, place and hint, under the
/// filter the user wrote.
#[test]
fn an_expr_error_carries_its_place_and_hint() {
    let diag = filter(
        FilterError::Expr(ExprError {
            message: "unknown variable: rate".to_owned(),
            hint: Some("did you mean radius?".to_owned()),
            line: 2,
            column: 7,
        }),
        Some("status == rate"),
    );
    assert_eq!(diag.kind(), Kind::Usage);
    assert_eq!(
        plain(&diag),
        "error: invalid filter: 'status == rate': line 2, column 7: unknown variable: rate\n\
         hint: did you mean radius?\n"
    );

    let bare = filter(
        FilterError::Expr(ExprError {
            message: "syntax error".to_owned(),
            hint: None,
            line: 1,
            column: 3,
        }),
        None,
    );
    assert_eq!(
        plain(&bare),
        "error: invalid filter: line 1, column 3: syntax error\n"
    );
}

#[test]
fn a_library_error_is_converted_with_its_own_words() {
    let err = DateOverrideError::InvalidNow("garbage".to_owned());
    assert_eq!(
        plain(&Diag::from(err)),
        "error: MINDTAPE_NOW is not a date: 'garbage'\n\
         hint: set it to YYYY-MM-DD or an RFC 3339 timestamp, or unset it\n"
    );
    assert_eq!(
        plain(&Diag::from(RefError::NoMatch {
            reference: "x".to_owned(),
            nearest: None,
        })),
        "error: no task: 'x'\nhint: run mt ls to see your tasks\n"
    );
}

#[test]
fn a_filter_error_is_a_usage_error_naming_the_filter() {
    let parse = filter(
        FilterError::Parse("Unmatched '('.".to_owned()),
        Some("foo("),
    );
    let field = filter(
        FilterError::UnknownField("wip".to_owned()),
        Some("status == wip"),
    );
    let bare = Diag::from(FilterError::UnknownField("wip".to_owned()));
    let git = filter(
        FilterError::Git {
            call: "changed",
            reason: "no repo".to_owned(),
        },
        Some("changed()"),
    );
    assert_eq!(parse.kind(), Kind::Usage);
    assert_eq!(
        plain(&parse),
        "error: can't parse filter: 'foo(': Unmatched '('\n"
    );
    assert_eq!(
        plain(&field),
        "error: unknown field: 'wip' in filter 'status == wip'\n\
         hint: to match text, quote it, as in status == \"wip\"\n"
    );
    assert_eq!(plain(&bare), "error: unknown field: 'wip'\n");
    assert_eq!(git.kind(), Kind::Failed);
    assert_eq!(plain(&git), "error: can't read git: changed(): no repo\n");
}

/// A removed field and a dictionary property refusal each name the next step.
/// That step is the property read that replaces `role`, the dictionary's
/// properties, or the `enum` reference a field needs to read one.
#[test]
fn a_removed_field_and_a_property_refusal_name_the_next_step() {
    let role = Diag::from(FilterError::UnknownField("role".to_owned()));
    assert_eq!(
        plain(&role),
        "error: unknown field: 'role'\n\
         hint: read the property through the field: has(x-assignee.roles, \"maintainer\")\n"
    );
    for (old, new) in [("assignee", "x-assignee"), ("difficulty", "x-difficulty")] {
        let removed = Diag::from(FilterError::UnknownField(old.to_owned()));
        assert_eq!(
            plain(&removed),
            format!(
                "error: unknown field: '{old}'\n\
                 hint: use {new} instead; declare it in [tasks.fields.{new}]\n"
            )
        );
    }
    let property = filter(
        FilterError::UnknownProperty {
            name: "x-assignee.nope".to_owned(),
            dictionary: "actors".to_owned(),
            property: "nope".to_owned(),
            known: vec!["kind".to_owned(), "roles".to_owned()],
        },
        Some("has(x-assignee.nope)"),
    );
    assert_eq!(
        plain(&property),
        "error: unknown field: 'x-assignee.nope' in filter 'has(x-assignee.nope)': \
         `actors` has no such property\n\
         hint: use one of: kind, roles\n"
    );
    let no_dictionary = filter(
        FilterError::NoDictionary {
            name: "x-machine.kind".to_owned(),
            root: "x-machine".to_owned(),
        },
        Some("has(x-machine.kind)"),
    );
    assert_eq!(
        plain(&no_dictionary),
        "error: unknown field: 'x-machine.kind' in filter 'has(x-machine.kind)'\n\
         hint: add `enum = [\"@dicts.<name>\"]` to [tasks.fields.x-machine]\n"
    );
}

/// A dotted path the declared type does not carry prints the message a stored
/// filter prints, without the config location, and the type the root declares.
#[test]
fn a_path_the_declared_type_lacks_names_the_type() {
    let diag = filter(
        FilterError::UnknownPath {
            name: "x-reviewed.when".to_owned(),
            root: "x-reviewed".to_owned(),
            declared: "{ type = \"object\", properties = { at = \"date\" } }".to_owned(),
        },
        Some("x-reviewed.when < now()"),
    );
    assert_eq!(diag.kind(), Kind::Usage);
    assert_eq!(
        plain(&diag),
        "error: `x-reviewed.when` is not a field of `x-reviewed`\n\
         hint: `x-reviewed` is declared `type = { type = \"object\", properties = { at = \"date\" } }`\n"
    );
}

/// The quoting hint quotes the unknown name only where the user's own
/// expression compares it with a field, and never inside a string.
#[test]
fn an_unknown_name_compared_with_a_field_gets_the_quoted_form() {
    let hint = |expr: &str, name: &str| {
        let diag = filter(FilterError::UnknownField(name.to_owned()), Some(expr));
        plain(&diag).lines().nth(1).map(str::to_owned)
    };
    assert_eq!(
        hint("wip != status && title == \"wip\"", "wip").as_deref(),
        Some("hint: to match text, quote it, as in \"wip\" != status && title == \"wip\"")
    );
    assert_eq!(
        hint("priority>high", "high").as_deref(),
        Some("hint: to match text, quote it, as in priority>\"high\"")
    );
    assert_eq!(
        hint("titel == \"x\"", "titel"),
        None,
        "a string on the other side"
    );
    assert_eq!(hint("has(wipe) && wip", "wip"), None, "no comparison");
}

#[test]
fn a_recurrence_error_fails_with_its_own_words() {
    let cases = [
        (
            RecurError::DateOverflow,
            "error: date arithmetic overflowed\n",
        ),
        (
            RecurError::NoMatchingWeekday,
            "error: no weekday in the on: set was reachable within a period\n",
        ),
        (
            RecurError::CatchUpExhausted("2020-01-01".to_owned()),
            "error: recurrence did not reach today from: '2020-01-01'\n",
        ),
        (
            RecurError::RruleExpansion("bad rule".to_owned()),
            "error: can't expand rrule: bad rule\n",
        ),
    ];
    assert_failures(cases.to_vec());
}

#[test]
fn a_reference_error_names_the_reference() {
    let ambiguous = RefError::Ambiguous {
        reference: "ab".to_owned(),
        candidates: vec![
            ("abc".to_owned(), "abacus".to_owned()),
            ("abd".to_owned(), "alpha".to_owned()),
        ],
    };
    assert_eq!(
        plain(&Diag::from(ambiguous)),
        "error: stem hash names several tasks: 'ab'\n\
         hint: pass a longer hash or the stem\n\
         note: candidate: abc abacus\n\
         note: candidate: abd alpha\n"
    );
    let shared = RefError::SharedStem {
        reference: "gamma".to_owned(),
        paths: vec!["../cli/gamma.typ".into(), "../web/gamma.typ".into()],
    };
    assert_eq!(
        plain(&Diag::from(shared)),
        shown(
            "error: stem names several tasks: 'gamma'\n\
         hint: pass the path of the one you mean\n\
         note: candidate: ../cli/gamma.typ\n\
         note: candidate: ../web/gamma.typ\n"
        )
    );
    let near = RefError::NoMatch {
        reference: "alpah".to_owned(),
        nearest: Some("alpha".to_owned()),
    };
    assert_eq!(
        plain(&Diag::from(near)),
        "error: no task: 'alpah'\nhint: did you mean alpha?\n"
    );
    assert_eq!(
        plain(&Diag::from(RefError::NoTaskAt("tasks/x.typ".into()))),
        shown("error: no task at: 'tasks/x.typ'\n")
    );
    assert_eq!(
        plain(&Diag::from(RefError::Empty)),
        "error: empty task reference\n\
         hint: run mt ls to see your tasks\n"
    );
    let path = RefError::Path {
        path: "nope/x.typ".into(),
        source: std::io::Error::new(std::io::ErrorKind::NotFound, "not found"),
    };
    assert_eq!(
        plain(&Diag::from(path)),
        crate::test_util::native_in(
            "error: can't resolve path: 'nope/x.typ': not found\n",
            &["nope/x.typ"]
        )
    );
}

/// An `error` breach of `rules.one-wip` at `tasks/x.typ:2`, with nothing to
/// suggest.
pub(super) fn breach() -> Violation {
    Violation {
        task_id: "x".to_owned(),
        field: "rules.one-wip".to_owned(),
        message: "finish the task in progress".to_owned(),
        location: Location::at("tasks/x.typ", 2),
        severity: Severity::Error,
        kind: ViolationKind::default(),
        reads: None,
        unknown: None,
        detail: None,
        dict_miss: None,
        hint: None,
    }
}

#[test]
fn a_breach_renders_its_place_rule_and_message() {
    let mut violation = breach();
    let refused = Diag::from(&violation);
    assert_eq!(refused.kind(), Kind::Refused);
    assert_eq!(
        line(&refused),
        shown("error: tasks/x.typ:2: rules.one-wip: finish the task in progress")
    );
    violation.severity = Severity::Warn;
    violation.location = Location::Pack {
        pack: "mindtape:tasks".to_owned(),
        line: 3,
    };
    let warned = Diag::from(&violation);
    assert_eq!(warned.kind(), Kind::Warning);
    assert_eq!(
        line(&warned),
        "warning: pack mindtape:tasks:3: rules.one-wip: finish the task in progress"
    );
    for (template, place) in [
        (Some("task"), "<new task from template 'task'>:2"),
        (None, "<new task>:2"),
    ] {
        violation.location = Location::Filled {
            line: 2,
            template: template.map(str::to_owned),
        };
        let shown = line(&Diag::from(&violation));
        assert_eq!(
            shown,
            format!("warning: {place}: rules.one-wip: finish the task in progress")
        );
    }
}

#[test]
fn the_other_filter_errors_keep_their_reason_and_kind() {
    let expr = Some("x");
    let cases = [
        (
            FilterError::Unsupported("Const".to_owned()),
            "error: unsupported in filter: 'x': Const\n",
        ),
        (
            FilterError::Invalid("bare field".to_owned()),
            "error: invalid filter: 'x': bare field\n",
        ),
        (
            FilterError::UnknownView("v".to_owned()),
            "error: unknown view: 'v' in filter 'x'\n",
        ),
        (
            FilterError::UnknownDict {
                name: "d".to_owned(),
                unknown: Unknown::among("d", ["a"]),
            },
            "error: unknown dict: 'd' in filter 'x'\nhint: use one of: a\n",
        ),
        (
            FilterError::Call {
                problem: "has() takes a field".to_owned(),
                example: "has(due)",
            },
            "error: invalid filter: 'x': has() takes a field\nhint: for example: has(due)\n",
        ),
        (
            FilterError::UnknownFunction {
                name: "hass".to_owned(),
                nearest: Some("has".to_owned()),
            },
            "error: unknown function: 'hass' in filter 'x'\nhint: did you mean has()?\n",
        ),
        (
            FilterError::UnknownStatus {
                value: "wpi".to_owned(),
                unknown: Unknown::among("wpi", ["todo", "wip"]),
            },
            "error: unknown status: 'wpi' in filter 'x'\nhint: did you mean wip?\nhint: use one of: todo, wip\n",
        ),
        (
            FilterError::UnknownStatus {
                value: "zzz".to_owned(),
                unknown: Unknown::among("zzz", ["todo", "wip"]),
            },
            "error: unknown status: 'zzz' in filter 'x'\nhint: use one of: todo, wip\n",
        ),
    ];
    for (err, expected) in cases {
        let diag = filter(err, expr);
        assert_eq!(diag.kind(), Kind::Usage);
        assert_eq!(plain(&diag), expected);
    }
}

/// An expected message, each path in it in the separator `mt` shows.
pub(super) fn shown(text: &str) -> String {
    let paths = [
        "tasks/x.typ",
        "../cli/gamma.typ",
        "../web/gamma.typ",
        ".mindtape/config.toml",
    ];
    crate::test_util::native_in(text, &paths)
}
