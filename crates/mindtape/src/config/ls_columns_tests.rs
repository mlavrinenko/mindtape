#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use super::{ColumnConfig, column_names, validate_ls_columns};
use crate::Problem;
use crate::config::ls::LsConfig;
use crate::config::tasks::FieldConfig;
use crate::parse_config;

/// An `[ls]` config carrying one column with the given `when`.
fn ls_with_when(column: &str, when: &str) -> LsConfig {
    LsConfig {
        columns: BTreeMap::from([(
            column.to_owned(),
            ColumnConfig {
                when: Some(when.to_owned()),
                ..ColumnConfig::default()
            },
        )]),
        ..LsConfig::default()
    }
}

/// The single problem `problems` must carry. Every case below asserts the count
/// as part of the claim, so a second, unrelated message is a failure rather
/// than something the assertion reads past.
fn only(problems: &[Problem]) -> &str {
    assert_eq!(problems.len(), 1, "{problems:?}");
    &problems.first().unwrap().text
}

/// The problems `ls` draws with no `[tasks.fields]` declared.
fn problems_of(ls: &LsConfig) -> Vec<Problem> {
    validate_ls_columns(ls, &BTreeMap::new())
}

/// The single problem a column `name` with `when` draws, as its message.
fn only_message(name: &str, when: &str) -> String {
    let problems = problems_of(&ls_with_when(name, when));
    only(&problems).to_owned()
}

#[test]
fn a_valid_when_reports_nothing() {
    let ls = ls_with_when("file", r#"named() || (!tty() && format() == "table")"#);
    assert!(problems_of(&ls).is_empty());
}

#[test]
fn an_unparseable_when_names_the_column() {
    let msg = only_message("file", "ttty()");
    assert!(msg.contains("ls.columns.file.when"), "{msg}");
    assert!(msg.contains("ttty"), "{msg}");
}

/// A task field carried over from filter syntax is the mistake the condition
/// grammar's bare-identifier rejection exists for. It has to fail at load,
/// where it references the column, not at render, where a missing column and a
/// never-true `when` look identical.
#[test]
fn a_task_field_in_a_when_fails_at_load() {
    let ls = ls_with_when("assignee", r#"status == "wip""#);
    let problems = validate_ls_columns(&ls, &BTreeMap::new());
    let msg = only(&problems);
    assert!(msg.contains("ls.columns.assignee.when"), "{msg}");
}

/// `Condition` reads an empty expression as the always-matching one. A blank
/// `when` would then render the column always, while an absent `when` renders
/// it never: two spellings of "nothing written here" with opposite answers.
/// The validator refuses it instead, and the message says what to write.
#[test]
fn a_blank_when_is_refused_rather_than_read_as_always() {
    for blank in ["", "   "] {
        let msg = only_message("due", blank);
        assert!(msg.contains("ls.columns.due.when"), "{msg}");
        assert!(msg.contains("empty expression"), "{msg}");
    }
}

/// A column with no `when` at all is legal config. It is how a project drops a
/// column the floor provides, so it must not report.
#[test]
fn an_absent_when_reports_nothing() {
    let ls = LsConfig {
        columns: BTreeMap::from([("file".to_owned(), ColumnConfig::default())]),
        ..LsConfig::default()
    };
    assert!(problems_of(&ls).is_empty());
}

/// An unknown column name still reports, and reports only once. The validator
/// does not also check the `when` of a column that does not exist, which would
/// bury the real problem under derived noise.
#[test]
fn an_unknown_column_with_a_when_reports_only_the_unknown_name() {
    let msg = only_message("fiel", "ttty()");
    assert!(msg.contains("unknown column: 'fiel'"), "{msg}");
}

#[test]
fn a_when_round_trips_through_toml() {
    let config = parse_config("[ls.columns.file]\nwhen = '!tty()'\n").unwrap();
    let column = config.ls.columns.get("file").unwrap();
    assert_eq!(column.when.as_deref(), Some("!tty()"));
}

/// A scalar replaces wholesale across config layers. A project can then turn a
/// floored column off with one line and no opt-out convention.
#[test]
fn a_project_when_replaces_the_floor_s() {
    let config = parse_config("[ls.columns.file]\nwhen = 'false'\n").unwrap();
    let file = config.ls.columns.get("file").unwrap();
    assert_eq!(file.when.as_deref(), Some("false"));
}

/// The floor is the complete statement of what `mt ls` shows. Every column in
/// the vocabulary carries a `when` there, so the render layer never falls back
/// to a built-in default.
///
/// The test reads it through [`crate::test_support::floor_config`], the fixture
/// the CLI's render tests build on, so the two cannot come to mean different
/// things. It also asserts against [`Config::default`] in the same breath,
/// because that is the whole distinction the helper exists to draw. An
/// unfloored config describes no column, and so renders none.
#[test]
fn the_floor_gives_every_column_a_when() {
    let config = crate::test_support::floor_config();
    for column in crate::config::ls::LS_COLUMNS {
        let entry = config
            .ls
            .columns
            .get(column)
            .unwrap_or_else(|| panic!("the floor must describe `{column}`"));
        assert!(
            entry.when.is_some(),
            "the floor's `{column}` must carry a when"
        );
    }
    assert!(config.validate().is_ok());
    assert!(
        crate::Config::default().ls.columns.is_empty(),
        "Config::default() bypasses the floor, so it describes no column"
    );
}

// --- a declared `x-` field is a column, and each refusal names its next step
// (`truth/tasks/2026-11/accept-an-x-field-as-a-column-name.typ`) --

/// The `[tasks.fields]` table `toml` declares.
fn fields(toml: &str) -> BTreeMap<String, FieldConfig> {
    crate::parse_config(toml).unwrap().tasks.fields
}

/// The single problem `column` draws over the `[tasks.fields]` table `toml`
/// declares.
fn column_refusal(column: &str, toml: &str) -> Problem {
    let ls = ls_with_when(column, "nonempty()");
    let problems = validate_ls_columns(&ls, &fields(toml));
    assert_eq!(problems.len(), 1, "{problems:?}");
    problems.into_iter().next().unwrap()
}

#[test]
fn a_declared_x_column_passes() {
    let ls = ls_with_when("x-machine", "nonempty()");
    let fields =
        fields("[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n");
    assert!(validate_ls_columns(&ls, &fields).is_empty());
}

/// A dotted key needs quoting in TOML, or it nests tables instead of naming
/// one column.
#[test]
fn a_quoted_dotted_column_key_passes() {
    let config = crate::parse_config(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = { type = \"object\", properties = { effect = \"string\" } } } }\n\
         [ls.columns.\"x-goals.product.effect\"]\nwhen = 'nonempty()'\n",
    )
    .unwrap();
    assert!(config.validate().is_ok());
}

#[test]
fn a_declared_x_column_in_columns_order_passes() {
    let ls = LsConfig {
        columns_order: vec!["x-machine".to_owned(), "title".to_owned()],
        ..LsConfig::default()
    };
    let fields =
        fields("[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n");
    assert!(validate_ls_columns(&ls, &fields).is_empty());
}

/// The refusal lists the built-ins and the project's declared `x-` fields. A
/// near miss then points at the field the project wrote.
#[test]
fn an_undeclared_x_column_lists_the_declared_ones() {
    let problem = column_refusal(
        "x-machin",
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n",
    );
    assert!(
        problem.text.contains("unknown column: 'x-machin'"),
        "{problem}"
    );
    let unknown = problem.unknown.as_ref().unwrap();
    assert_eq!(unknown.nearest.as_deref(), Some("x-machine"));
    assert_eq!(unknown.names.last().map(String::as_str), Some("x-machine"));
}

#[test]
fn a_dotted_column_with_an_undeclared_root_names_the_table_to_declare() {
    assert_eq!(
        column_refusal("x-goals.product.effect", "").hint.as_deref(),
        Some("declare [tasks.fields.x-goals] first")
    );
}

/// A bare `x-` name no `[tasks.fields]` entry declares names the table too,
/// unless it is close enough to a declared one for a did-you-mean.
#[test]
fn a_bare_undeclared_x_column_names_the_table_to_declare() {
    assert_eq!(
        column_refusal("x-team", "").hint.as_deref(),
        Some("declare [tasks.fields.x-team] first")
    );
}

/// `[tasks.fields]` takes `x-<ns>` names alone, so a dotted path on any other
/// root has no table to declare. `estimate` lives in
/// `[tasks.estimate]`, and `[tasks.fields.estimate]` draws a refusal that
/// points there. The refusal offers the column vocabulary rather than a fix
/// that would earn a second refusal.
#[test]
fn a_dotted_path_on_a_root_tasks_fields_cannot_declare_gets_the_vocabulary() {
    for name in ["estimate.foo", "foo.bar"] {
        let problem = column_refusal(name, "");
        assert!(
            problem.text.contains(&format!("unknown column: '{name}'")),
            "{problem}"
        );
        assert_eq!(problem.hint, None, "{name}");
        let unknown = problem.unknown.as_ref().unwrap();
        assert_eq!(unknown.nearest, None, "{name}");
        assert_eq!(unknown.names, crate::config::ls::LS_COLUMNS, "{name}");
    }
}

/// `--columns x-goals` would print an empty column. The refusal offers a leaf
/// instead.
#[test]
fn a_declared_record_root_names_a_leaf() {
    let toml = "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = \"string\" } }\n";
    assert_eq!(
        column_refusal("x-goals", toml).hint.as_deref(),
        Some("name a leaf, such as x-goals.product")
    );
}

#[test]
fn a_record_root_with_no_leaves_says_so() {
    assert_eq!(
        column_refusal(
            "x-goals",
            "[tasks.fields.x-goals]\ntype = { type = \"object\" }\n"
        )
        .hint
        .as_deref(),
        Some("`x-goals` is a record with no leaves")
    );
}

/// A list of records has no column spelling at all: `Shape::field` does not
/// descend into a list, and `x-records.a` fails beside `x-records`. The refusal
/// says so rather than naming a leaf that would earn a second refusal.
#[test]
fn a_declared_list_of_records_says_it_has_no_column() {
    let toml = "[tasks.fields.x-records]\ntype = { type = \"array\", items = { type = \"object\", properties = { a = \"string\" } } }\n";
    for name in ["x-records", "x-records.a"] {
        assert_eq!(
            column_refusal(name, toml).hint.as_deref(),
            Some("a list of records has no column; read a leaf in a filter or a sort"),
            "{name}"
        );
    }
}

/// A record root's leaf is a column only when the path resolves to a scalar. A
/// leaf that is itself a record has no cell. The hint walks past it to the
/// scalar below rather than naming a second refusal.
#[test]
fn a_nested_record_root_names_the_leaf_that_is_a_column() {
    let toml = "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = { type = \"object\", properties = { effect = \"string\" } } } }\n";
    assert_eq!(
        column_refusal("x-goals", toml).hint.as_deref(),
        Some("name a leaf, such as x-goals.product.effect")
    );
}

/// A record whose only leaf is a list of records has no column anywhere in it.
/// The hint states the type instead of a leaf that would earn a refusal.
#[test]
fn a_record_root_with_no_column_leaf_names_the_type() {
    let toml = "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { items = { type = \"array\", items = { type = \"object\", properties = { a = \"string\" } } } } }\n";
    assert_eq!(
        column_refusal("x-goals", toml).hint.as_deref(),
        Some(
            "`x-goals` is declared `type = { type = \"object\", properties = { items = { type = \"array\", items = { type = \"object\", properties = { a = \"string\" } } } } }`"
        )
    );
}

/// `[tasks.fields.x-kind]` configures a field the config declares, and the
/// cell renderer reads `task.extras`, which holds it. The name is a column.
#[test]
fn a_declared_x_kind_is_a_column() {
    let fields = fields("[tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feat\"] }\n");
    assert!(crate::config::ls::is_column("x-kind", &fields));
    let ls = ls_with_when("x-kind", "nonempty()");
    assert!(validate_ls_columns(&ls, &fields).is_empty());
}

#[test]
fn a_path_a_declared_type_lacks_names_the_type() {
    let toml = "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n";
    assert_eq!(
        column_refusal("x-machine.foo", toml).hint.as_deref(),
        Some("`x-machine` is declared `type = { type = \"string\", enum = [\"alpha\"] }`")
    );
}

/// The enumeration is the built-ins, then the declared `x-` fields
/// [`super::is_column`] accepts, in name order. A declared record root and a
/// list of records fail that check, and neither appears: picking one from the
/// `use one of:` list would earn a second refusal.
#[test]
fn column_names_lists_the_builtins_then_the_accepted_fields() {
    let fields = fields(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = \"string\" } }\n\
         [tasks.fields.x-records]\ntype = { type = \"array\", items = { type = \"object\", properties = { a = \"string\" } } }\n\
         [tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n",
    );
    let names = column_names(&fields);
    let (builtins, declared) = names.split_at(crate::config::ls::LS_COLUMNS.len());
    assert_eq!(builtins, crate::config::ls::LS_COLUMNS);
    assert_eq!(declared, ["x-machine"]);
}

/// The enumeration offers a declared `x-kind` beside the other `x-<ns>`
/// fields.
#[test]
fn column_names_lists_a_declared_x_kind() {
    let fields = fields("[tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feat\"] }\n");
    let names = column_names(&fields);
    let (builtins, declared) = names.split_at(crate::config::ls::LS_COLUMNS.len());
    assert_eq!(builtins, crate::config::ls::LS_COLUMNS);
    assert_eq!(declared, ["x-kind"]);
}

// --- a label sets an `x-` column's header
// (`truth/tasks/2026-11/label-an-x-column.typ`) --

/// An `[ls]` config carrying one column with the given `label`.
fn ls_with_label(column: &str, label: &str) -> LsConfig {
    LsConfig {
        columns: BTreeMap::from([(
            column.to_owned(),
            ColumnConfig {
                label: Some(label.to_owned()),
                ..ColumnConfig::default()
            },
        )]),
        ..LsConfig::default()
    }
}

/// The single problem `ls` draws over the `[tasks.fields]` table `toml`
/// declares.
fn only_problem(ls: &LsConfig, toml: &str) -> Problem {
    let problems = validate_ls_columns(ls, &fields(toml));
    assert_eq!(problems.len(), 1, "{problems:?}");
    problems.into_iter().next().unwrap()
}

/// The `[tasks.fields]` table that declares `x-machine` and `x-status`.
const TWO_FIELDS: &str = "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n[tasks.fields.x-status]\ntype = { type = \"string\", enum = [\"beta\"] }\n";

#[test]
fn a_label_that_matches_no_header_passes() {
    let ls = ls_with_label("x-machine", "MACHINE");
    assert!(validate_ls_columns(&ls, &fields(TWO_FIELDS)).is_empty());
}

/// A built-in header never changes. A label there would do nothing, and the
/// refusal says so rather than leave a config line that looks like it works.
#[test]
fn a_label_on_a_built_in_column_is_refused() {
    let problem = only_problem(&ls_with_label("status", "STATE"), "");
    assert!(
        problem
            .text
            .contains("ls.columns.status.label: a built-in column keeps its header"),
        "{problem}"
    );
    assert_eq!(problem.hint.as_deref(), Some("drop the label"));
}

/// The header a built-in prints is its key in upper case, so a label that
/// reads the same word would print one header twice.
#[test]
fn a_label_that_matches_a_built_in_header_is_refused() {
    let problem = only_problem(&ls_with_label("x-status", "STATUS"), TWO_FIELDS);
    assert!(
        problem
            .text
            .contains("ls.columns.x-status.label: 'STATUS' collides with the header of 'status'"),
        "{problem}"
    );
    assert_eq!(problem.hint.as_deref(), Some("pick another word"));
}

/// The comparison ignores case, because the table prints one header per column
/// and a reader cannot tell two columns apart by case alone.
#[test]
fn a_label_that_matches_a_built_in_header_in_another_case_is_refused() {
    let problem = only_problem(&ls_with_label("x-status", "status"), TWO_FIELDS);
    assert!(
        problem
            .text
            .contains("'status' collides with the header of 'status'"),
        "{problem}"
    );
}

/// Two labels that read the same word print one header twice, and the suffix
/// rule cannot lengthen either of them apart. The refusal carries both
/// columns.
#[test]
fn a_label_that_matches_another_label_is_refused() {
    let ls = LsConfig {
        columns: BTreeMap::from([
            (
                "x-machine".to_owned(),
                ColumnConfig {
                    label: Some("GOAL".to_owned()),
                    ..ColumnConfig::default()
                },
            ),
            (
                "x-status".to_owned(),
                ColumnConfig {
                    label: Some("goal".to_owned()),
                    ..ColumnConfig::default()
                },
            ),
        ]),
        ..LsConfig::default()
    };
    let problem = only_problem(&ls, TWO_FIELDS);
    assert!(
        problem
            .text
            .contains("ls.columns.x-machine.label: 'GOAL' collides with the label of 'x-status'"),
        "{problem}"
    );
}

/// A column the vocabulary refuses draws its own problem. The label check
/// skips it, so one mistake stays one message.
#[test]
fn a_label_on_an_unknown_column_reports_only_the_unknown_name() {
    let problems = problems_of(&ls_with_label("x-machin", "STATUS"));
    let msg = only(&problems);
    assert!(msg.contains("unknown column: 'x-machin'"), "{msg}");
}

#[test]
fn a_label_round_trips_through_toml() {
    let config =
        parse_config("[ls.columns.\"x-goals.product.effect\"]\nlabel = \"GOAL\"\n").unwrap();
    assert_eq!(
        config.ls.columns.get("x-goals.product.effect"),
        Some(&ColumnConfig {
            label: Some("GOAL".to_owned()),
            ..ColumnConfig::default()
        })
    );
}
