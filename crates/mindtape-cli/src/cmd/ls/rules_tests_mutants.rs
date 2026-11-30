//! Regression tests for cargo-mutants survivors in `cmd/ls/rules.rs`, plus the
//! `--columns` suggestion wiring and the documented `@default` escape. They live
//! apart from `cmd/ls/rules_tests.rs` to keep both files under the size gate.
//! That file covers the cascade's own behaviour, and
//! `cmd/ls/rules_applied_ls_rules_tests_applied.rs` covers `Applied`'s footer.
//! Shares `cmd/ls/rules_tests.rs`'s `args`/`project` fixtures.
#![allow(clippy::unwrap_used)]

use mindtape::parse_config;

use crate::cmd::ls::rules::tests::{args, project, resolve, resolve_bare};

// Pins delete rule from Self in Applied::match_all.
//   PROVABLY EQUIVALENT: ..Self::default() already supplies rule: None.
//   No test needed.

#[test]
fn explicit_filter_sets_filter_value_in_applied() {
    // Kills mutant at delete filter_value from Applied in
    // apply_explicit_filter.
    // Real:   applied.filter_value == expr
    // Mutant: applied.filter_value == "priority > 1"  (the rule's, untouched)
    let (_dir, project) = project(
        r#"
[[ls.rules]]
filter = "priority > 1"
"#,
    );
    let (_bundle, applied) = resolve(&project, &args(Some("priority > 9"))).unwrap();
    assert_eq!(applied.filter_value, "priority > 9");
}

#[test]
fn import_sort_from_empty_sort_view_preserves_earlier_sort() {
    // Kills mutant at !view.sort.is_empty() → true.
    // Real: guard fails → no overwrite → sort stays ["due:asc"].
    // Mutant: guard always true → overwrites with [] → sort empty.
    let (_dir, project) = project(
        r#"
[views.a]
sort = ["due:asc"]

[views.b]
filter = "done"

[[ls.rules]]
import-views = ["a", "b(sort)"]
"#,
    );
    let (bundle, _applied) = resolve_bare(&project).unwrap();
    assert_eq!(bundle.sort, vec!["due:asc".to_owned()]);
}

#[test]
fn import_columns_from_empty_columns_view_preserves_earlier_columns() {
    // Kills mutant at !view.columns.is_empty() → true.
    // Real: guard fails → no overwrite → columns stay ["status", "title"].
    // Mutant: guard always true → overwrites with [] → columns empty.
    let (_dir, project) = project(
        r#"
[views.a]
columns = ["status", "title"]

[views.b]
filter = "done"

[[ls.rules]]
import-views = ["a", "b(columns)"]
"#,
    );
    let (bundle, _applied) = resolve_bare(&project).unwrap();
    assert_eq!(
        bundle.columns,
        vec!["status".to_owned(), "title".to_owned()]
    );
}

// --- view_bundle: a named view's Applied facets
// (`view_bundle` in `cmd/ls/rules.rs`).

#[test]
fn default_view_bundle_carries_the_views_filter_value() {
    // Kills mutant at delete filter_value from Applied in view_bundle.
    // Real:   applied.filter_value == the view's filter.
    // Mutant: Applied::default()'s empty value — the JSON envelope's
    //         filter.value comes back blank.
    let (_dir, project) = project("[views.default]\nfilter = \"terminal\"\n");
    let (_bundle, applied) = resolve_bare(&project).unwrap();
    assert_eq!(applied.filter_value, "terminal");
}

#[test]
fn default_view_bundle_attributes_columns_to_the_view() {
    // Kills mutant at delete columns_from from Applied in view_bundle.
    // Real:   columns_from names the view that set the columns.
    // Mutant: the empty default, losing the attribution.
    let (_dir, project) = project("[views.default]\ncolumns = [\"status\", \"title\"]\n");
    let (_bundle, applied) = resolve_bare(&project).unwrap();
    assert_eq!(applied.columns_from, "default");
}

#[test]
fn explicit_filter_keeps_the_default_views_columns_value() {
    // Kills mutant at delete columns_value from Applied in view_bundle.
    // Real:   bundle_of re-reads the view's columns, so they survive the filter.
    // Mutant: the empty default, so narrowing drops the presentation.
    let (_dir, project) = project("[views.default]\ncolumns = [\"status\", \"title\"]\n");
    let (bundle, applied) = resolve(&project, &args(Some("priority > 9"))).unwrap();
    assert_eq!(
        bundle.columns,
        vec!["status".to_owned(), "title".to_owned()]
    );
    assert_eq!(applied.columns_from, "default");
}

// --- suggest wiring for a `--columns` spec
// (`truth/tasks/2026-09/adopt-nearest-match-suggestions-at-the-remaining-unknown-name-errors.typ`) --

#[test]
fn resolve_columns_near_miss_offers_a_suggestion() {
    let config = parse_config("").unwrap();
    let err = super::resolve_columns("staatus", &config).unwrap_err();
    let msg = crate::diag::plain(&err);
    assert_eq!(
        msg,
        "error: unknown column: 'staatus'\nhint: did you mean status?\n"
    );
}

#[test]
fn resolve_columns_far_miss_omits_the_suggestion() {
    let config = parse_config("").unwrap();
    let err = super::resolve_columns("zzzzzzzz", &config).unwrap_err();
    let msg = crate::diag::plain(&err);
    assert!(
        msg.starts_with("error: unknown column: 'zzzzzzzz'\nhint: columns are "),
        "{msg}"
    );
    assert!(!msg.contains("did you mean"), "{msg}");
}

/// The far-miss hint lists the same columns `--columns` accepts: the built-ins,
/// then the project's declared `x-` fields. A declared record root and a list
/// of records fail that check, and neither appears.
#[test]
fn the_column_hint_lists_every_column() {
    let config = parse_config(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = \"string\" } }\n\
         [tasks.fields.x-records]\ntype = { type = \"array\", items = { type = \"object\", properties = { a = \"string\" } } }\n\
         [tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n",
    )
    .unwrap();
    assert_eq!(
        super::column_hint(&config),
        format!("columns are {}, x-machine", mindtape::LS_COLUMNS.join(", "))
    );
}

// --- a declared `x-` field as a `--columns` name
// (`truth/tasks/2026-11/accept-an-x-field-as-a-column-name.typ`) --

/// The refusal `--columns` gives `spec` over the config `toml` declares, as the
/// CLI prints it.
fn column_refusal(spec: &str, toml: &str) -> String {
    let config = parse_config(toml).unwrap();
    let err = super::resolve_columns(spec, &config).unwrap_err();
    crate::diag::plain(&err)
}

#[test]
fn resolve_columns_accepts_a_declared_x_field() {
    let config = parse_config(
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n",
    )
    .unwrap();
    assert_eq!(
        super::resolve_columns("slug#,x-machine", &config).unwrap(),
        vec!["slug#".to_owned(), "x-machine".to_owned()]
    );
}

#[test]
fn resolve_columns_accepts_a_dotted_path_into_a_declared_record() {
    let config =
        parse_config("[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = { type = \"object\", properties = { effect = \"string\" } } } }\n")
            .unwrap();
    assert_eq!(
        super::resolve_columns("x-goals.product.effect", &config).unwrap(),
        vec!["x-goals.product.effect".to_owned()]
    );
}

/// A near miss on a declared field points at it, not at the built-ins.
#[test]
fn resolve_columns_suggests_a_declared_x_field() {
    assert_eq!(
        column_refusal(
            "x-machin",
            "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n"
        ),
        "error: unknown column: 'x-machin'\nhint: did you mean x-machine?\n"
    );
}

/// A dotted path whose root the config does not declare names the table to
/// declare, rather than offering a nearest built-in.
#[test]
fn resolve_columns_names_the_table_to_declare() {
    assert_eq!(
        column_refusal("x-goals.product.effect", ""),
        "error: unknown column: 'x-goals.product.effect'\n\
         hint: declare [tasks.fields.x-goals] first\n"
    );
}

/// `--columns x-goals` would print an empty column. The refusal offers a leaf
/// instead.
#[test]
fn resolve_columns_names_a_leaf_for_a_record_root() {
    assert_eq!(
        column_refusal(
            "x-goals",
            "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = \"string\" } }\n"
        ),
        "error: unknown column: 'x-goals'\nhint: name a leaf, such as x-goals.product\n"
    );
}

/// A path a declared scalar does not carry names the type it holds.
#[test]
fn resolve_columns_names_the_declared_type_for_a_miss() {
    assert_eq!(
        column_refusal(
            "x-machine.foo",
            "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n"
        ),
        "error: unknown column: 'x-machine.foo'\n\
         hint: `x-machine` is declared `type = { type = \"string\", enum = [\"alpha\"] }`\n"
    );
}

/// A list of records makes the same empty column as a record root, and
/// `Shape::field` does not descend into a list, so a leaf of it is no
/// column either. The refusal says so instead of naming a second refusal.
#[test]
fn resolve_columns_says_a_list_of_records_has_no_column() {
    for name in ["x-records", "x-records.a"] {
        assert_eq!(
            column_refusal(
                name,
                "[tasks.fields.x-records]\ntype = { type = \"array\", items = { type = \"object\", properties = { a = \"string\" } } }\n"
            ),
            format!(
                "error: unknown column: '{name}'\n\
                 hint: a list of records has no column; read a leaf in a filter or a sort\n"
            )
        );
    }
}

/// `[tasks.fields.kind]` configures a core field, and the `x-` cell renderer
/// reads `task.extras`, which never holds one. The name is no column. The
/// refusal offers the column vocabulary rather than a next step that would
/// print a blank column.
#[test]
fn resolve_columns_refuses_a_declared_core_field() {
    assert_eq!(
        column_refusal(
            "slug#,kind",
            "[tasks.fields.kind]\ntype = { type = \"string\", enum = [\"feat\"] }\n"
        ),
        format!(
            "error: unknown column: 'kind'\nhint: columns are {}\n",
            mindtape::LS_COLUMNS.join(", ")
        )
    );
}

// --- the escape hatch the CLI docs promise
// (`truth/tasks/2026-09/ls-rules-lose-their-sort-and-columns-facets-under-an-explicit-filter.typ`) --

#[test]
fn splicing_the_default_view_over_both_facets_drops_a_rules_presentation() {
    // `mt ls '<filter>' --columns @default --sort @default` is what the CLI
    // page tells a caller to type to read a narrowed listing in the project's
    // ordinary table. It works because the shipped `[views.default]` declares
    // neither facet and an empty facet IS the built-in — so a default view
    // that grows a `sort` or `columns` would quietly change what the
    // documented command means.
    let (_dir, project) = project(
        r#"
[[ls.rules]]
name = "release"
sort = ["due:asc"]
columns = ["due", "title"]
"#,
    );
    let mut cli_args = args(Some("priority > 1"));
    cli_args.flags.sort = vec!["@default".to_owned()];
    cli_args.flags.columns = Some("@default".to_owned());
    let (bundle, applied) = resolve(&project, &cli_args).unwrap();
    assert!(bundle.sort.is_empty(), "{:?}", bundle.sort);
    assert!(bundle.columns.is_empty(), "{:?}", bundle.columns);
    assert!(applied.rule_superseded);
}
