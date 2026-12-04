//! A config that fails a check, as the CLI prints it: the place of the first
//! problem, and one `error:` line per problem with the hints that belong to
//! it.

use mindtape::config::ConfigError;
use mindtape::{Problem, Unknown};

use super::from_lib_tests::shown;
use super::{Diag, plain};

/// A problem that carries both a nearest name and a next step cannot print
/// three hints. The next step yields to the two the unknown name fills.
#[test]
fn a_config_error_lists_its_known_names_on_a_hint() {
    let problem = || {
        Problem::new("views.a.columns: unknown column: 'fiel'")
            .with(Unknown::among("fiel", ["file", "title"]))
    };
    let shown = "error: views.a.columns: unknown column: 'fiel'\n\
                 hint: did you mean file?\n\
                 hint: use one of: file, title\n";
    assert_eq!(
        plain(&super::from_lib::config(&ConfigError::invalid(problem()))),
        shown
    );
    assert_eq!(
        plain(&super::from_lib::config(&ConfigError::invalid(
            problem().hint("declare [tasks.fields.x-goals] first")
        ))),
        shown
    );
}

#[test]
fn a_list_alone_is_one_hint() {
    let err = ConfigError::Invalid {
        problems: vec![
            Problem::new("extends: unknown pack: 'x'").with(Unknown::among("x", ["a", "b"])),
        ],
        places: vec![None],
    };
    assert_eq!(
        plain(&super::from_lib::config(&err)),
        "error: extends: unknown pack: 'x'\nhint: use one of: a, b\n"
    );
}

#[test]
fn a_config_errors_next_step_is_a_hint() {
    let err = ConfigError::invalid("extends: packs 'a' and 'b' set different values for: 'k'")
        .with_hint("set the key yourself");
    assert_eq!(
        plain(&super::from_lib::config(&err)),
        "error: extends: packs 'a' and 'b' set different values for: 'k'\n\
         hint: set the key yourself\n"
    );
}

fn toml_error(source: &str) -> toml::de::Error {
    toml::from_str::<toml::Value>(source).unwrap_err()
}

/// The config error `problems` make, the first at line `line` of the project
/// config.
fn invalid_at(problems: Vec<Problem>, line: usize) -> ConfigError {
    let mut places = vec![None; problems.len()];
    if let Some(first) = places.first_mut() {
        *first = Some(mindtape::config::ConfigPlace {
            file: ".mindtape/config.toml".into(),
            line,
        });
    }
    ConfigError::Invalid { problems, places }
}

#[test]
fn a_config_error_is_one_line_with_its_place() {
    let parse_in = ConfigError::ParseIn {
        origin: "pack.toml".to_owned(),
        error: toml_error("oops =\n"),
    };
    assert_eq!(
        plain(&Diag::from(parse_in)),
        "error: pack.toml:1:7: can't parse config: invalid string, expected `\"`, `'`\n"
    );
    assert_eq!(
        plain(&Diag::from(ConfigError::Parse(toml_error("oops =\n")))),
        "error: can't parse config: line 1, column 7: invalid string, expected `\"`, `'`\n"
    );
    assert_eq!(
        plain(&Diag::from(ConfigError::invalid("ls.sort: bad"))),
        "error: ls.sort: bad\n"
    );
    let io = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied");
    assert_eq!(
        plain(&Diag::from(ConfigError::Io(io))),
        "error: can't read config: denied\n"
    );
}

#[test]
fn an_invalid_config_names_its_line_and_turns_a_near_match_into_a_hint() {
    let err = invalid_at(
        vec![
            Problem::new("extends: unknown pack: 'x'").with(Unknown {
                nearest: Some("y".to_owned()),
                names: vec!["y".to_owned(), "z".to_owned()],
            }),
            Problem::new("ls.sort: bad"),
        ],
        3,
    );
    assert_eq!(
        plain(&Diag::from(err)),
        shown(
            "error: .mindtape/config.toml:3: extends: unknown pack: 'x'\n\
         hint: did you mean y?\nhint: use one of: y, z\n\
         error: ls.sort: bad\n"
        )
    );
}

/// Every problem carries its own place, so a config that fails twice at two
/// lines locates both, in the problems' order rather than the file's.
#[test]
fn each_problem_prints_its_own_place() {
    let problems = vec![
        Problem::new("unknown key: `taskz`").with(Unknown::near("taskz", &["tasks"])),
        Problem::new("unknown key: `x`")
            .hint("the config schema has no `x`; declare a dictionary as `[dicts.x]`"),
    ];
    let places = vec![
        Some(mindtape::config::ConfigPlace {
            file: ".mindtape/config.toml".into(),
            line: 7,
        }),
        Some(mindtape::config::ConfigPlace {
            file: ".mindtape/config.toml".into(),
            line: 4,
        }),
    ];
    assert_eq!(
        plain(&Diag::from(ConfigError::Invalid { problems, places })),
        shown(
            "error: .mindtape/config.toml:7: unknown key: `taskz`\n\
             hint: did you mean tasks?\n\
             error: .mindtape/config.toml:4: unknown key: `x`\n\
             hint: the config schema has no `x`; declare a dictionary as `[dicts.x]`\n"
        )
    );
}

/// Each problem of a config that fails twice is its own `error:` line, with
/// the hints that belong to it. The second problem's next step reaches the
/// reader (`truth/tasks/2026-11/keep-every-joined-problems-hint.typ`).
#[test]
fn a_config_with_two_problems_prints_each_hint_under_its_problem() {
    let err = invalid_at(
        vec![
            Problem::new("ls.columns-order: unknown column: 'x-machin'")
                .with(Unknown::among("x-machin", ["x-machine", "x-points"])),
            Problem::new("views.bad.filter: `x-points.nope` is not a field of `x-points`")
                .hint("`x-points` is declared `type = number`"),
        ],
        2,
    );
    assert_eq!(
        plain(&Diag::from(err)),
        shown(
            "error: .mindtape/config.toml:2: ls.columns-order: unknown column: 'x-machin'\n\
             hint: did you mean x-machine?\nhint: use one of: x-machine, x-points\n\
             error: views.bad.filter: `x-points.nope` is not a field of `x-points`\n\
             hint: `x-points` is declared `type = number`\n"
        )
    );
}

/// A problem whose text runs past one line keeps the rest as notes under its
/// own `error:` line, as a joined message did.
#[test]
fn a_multi_line_problem_keeps_its_further_lines_as_notes() {
    let err = ConfigError::invalid("tasks.rules[0].check: no module\nand no function");

    assert_eq!(
        plain(&super::from_lib::config(&err)),
        "error: tasks.rules[0].check: no module\nnote: and no function\n"
    );
}
