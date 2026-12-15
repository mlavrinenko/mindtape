#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use super::{Facet, LsConfig, LsRule, is_column, parse_import_view, validate_ls_rules};
use crate::Problem;
use crate::config::Config;
use crate::config::ls_columns::{ColumnConfig, validate_ls_columns};
use crate::config::tasks::TasksConfig;
use crate::config::views::ViewSpec;
use crate::parse_config;

fn view(filter: &str) -> ViewSpec {
    ViewSpec {
        filter: filter.to_owned(),
        ..ViewSpec::default()
    }
}

/// Validate a single rule against `views`, for a compact per-field test.
fn problems_with_views(rule: &LsRule, views: &BTreeMap<String, ViewSpec>) -> Vec<Problem> {
    validate_ls_rules(std::slice::from_ref(rule), views)
}

/// Validate a single rule with no declared views.
fn problems(rule: &LsRule) -> Vec<Problem> {
    problems_with_views(rule, &BTreeMap::new())
}

fn assert_has(problems: &[Problem], needle: &str) {
    assert!(problems.iter().any(|p| p.contains(needle)), "{problems:?}");
}

/// The far-miss shared assertion for every unknown-name suggestion test below
/// (view / column): the problem carries no nearest name. The negative check then
/// lives once rather than once per site.
fn assert_no_suggestion(problems: &[Problem]) {
    assert!(
        !problems
            .iter()
            .any(|p| p.unknown.as_ref().is_some_and(|u| u.nearest.is_some())),
        "{problems:?}"
    );
}

/// Some problem carries `name` as its nearest name: the near-miss counterpart
/// to [`assert_no_suggestion`].
fn assert_suggests(problems: &[Problem], name: &str) {
    assert!(
        problems.iter().any(|p| {
            p.unknown
                .as_ref()
                .is_some_and(|u| u.nearest.as_deref() == Some(name))
        }),
        "{problems:?}"
    );
}

/// Some problem lists `name` among the names to choose from.
fn assert_lists(problems: &[Problem], name: &str) {
    assert!(
        problems.iter().any(|p| {
            p.unknown
                .as_ref()
                .is_some_and(|u| u.names.iter().any(|known| known == name))
        }),
        "{problems:?}"
    );
}

#[test]
fn bare_name_selects_all_facets() {
    let parsed = parse_import_view("inbox").unwrap();
    assert_eq!(parsed.view, "inbox");
    assert_eq!(
        parsed.facets,
        vec![Facet::Filter, Facet::Sort, Facet::Columns]
    );
}

#[test]
fn parenthesised_subset_selects_named_facets() {
    let parsed = parse_import_view("release(sort, columns)").unwrap();
    assert_eq!(parsed.view, "release");
    assert_eq!(parsed.facets, vec![Facet::Sort, Facet::Columns]);
}

#[test]
fn single_facet_selector_parses() {
    let parsed = parse_import_view("release(sort)").unwrap();
    assert_eq!(parsed.facets, vec![Facet::Sort]);
}

#[test]
fn empty_parens_is_an_error() {
    assert!(parse_import_view("release()").is_err());
}

#[test]
fn empty_entry_is_an_error() {
    assert!(parse_import_view("").is_err());
    assert!(parse_import_view("   ").is_err());
}

#[test]
fn missing_view_name_is_an_error() {
    assert!(parse_import_view("(sort)").is_err());
}

#[test]
fn missing_closing_paren_is_an_error() {
    assert!(parse_import_view("release(sort").is_err());
}

#[test]
fn unknown_facet_is_an_error() {
    assert!(parse_import_view("release(bogus)").is_err());
}

#[test]
fn whitespace_around_facets_is_trimmed() {
    let parsed = parse_import_view(" release ( sort , columns ) ").unwrap();
    assert_eq!(parsed.view, "release");
    assert_eq!(parsed.facets, vec![Facet::Sort, Facet::Columns]);
}

#[test]
fn validate_rules_accepts_well_formed_rules() {
    let views = BTreeMap::from([
        ("inbox".to_owned(), view("")),
        ("release".to_owned(), view("")),
    ]);
    let imports = LsRule {
        name: Some("release".to_owned()),
        condition: Some(r#"on_branch("release/*")"#.to_owned()),
        import_views: vec!["inbox".to_owned()],
        ..LsRule::default()
    };
    assert!(problems_with_views(&imports, &views).is_empty());

    let spliced = LsRule {
        sort: vec!["@release".to_owned()],
        columns: vec!["@release".to_owned()],
        ..LsRule::default()
    };
    assert!(problems_with_views(&spliced, &views).is_empty());
}

fn rule_condition(expr: &str) -> LsRule {
    LsRule {
        condition: Some(expr.to_owned()),
        ..LsRule::default()
    }
}

fn rule_filter(expr: &str) -> LsRule {
    LsRule {
        filter: Some(expr.to_owned()),
        ..LsRule::default()
    }
}

/// Build a rule from a list-valued field (`import-views` / `sort` /
/// `columns`): `build` places the owned entries on the right field.
fn rule_with_list(entries: &[&str], build: impl Fn(Vec<String>) -> LsRule) -> LsRule {
    build(entries.iter().map(|&s| s.to_owned()).collect())
}

/// Each case is one rule with exactly one bad field, plus a substring the
/// resulting problem must contain. The table covers every field
/// `validate_ls_rules` checks without repeating the same rule-then-assert
/// skeleton per field.
#[test]
fn validate_rules_reports_one_problem_per_bad_field() {
    let import_views = |v| LsRule {
        import_views: v,
        ..LsRule::default()
    };
    let sort = |v| LsRule {
        sort: v,
        ..LsRule::default()
    };
    let columns = |v| LsRule {
        columns: v,
        ..LsRule::default()
    };
    let cases: Vec<(LsRule, &str)> = vec![
        (rule_condition("priority > 5"), "ls.rules[0].condition"),
        (
            rule_with_list(&["ghost"], import_views),
            "unknown view: 'ghost'",
        ),
        (rule_with_list(&["broken("], import_views), "import-views"),
        (rule_filter("!!bad!!"), ".filter:"),
        (rule_filter("@ghost"), "unknown view: 'ghost'"),
        (rule_with_list(&["@ghost"], sort), ".sort:"),
        (rule_with_list(&["no_such_field"], sort), ".sort:"),
        (rule_with_list(&["bogus"], columns), ".columns:"),
    ];
    for (rule, needle) in cases {
        assert_has(&problems(&rule), needle);
    }
}

#[test]
fn validate_rules_prefixes_each_problem_by_index() {
    let rules = [
        LsRule::default(),
        LsRule {
            columns: vec!["bogus".to_owned()],
            ..LsRule::default()
        },
    ];
    let problems = validate_ls_rules(&rules, &BTreeMap::new());
    assert_has(&problems, "ls.rules[1]");
}

#[test]
fn contains_fields_defaults_to_empty_when_unset() {
    // Empty is the signal `filter::predicates::default_contains_fields` reads
    // to fall back to the shipped `title`/`id`/`body` sweep.
    assert!(Config::default().ls.contains_fields.is_empty());
    assert!(parse_config("").unwrap().ls.contains_fields.is_empty());
}

#[test]
fn contains_fields_accepts_the_full_vocabulary_including_note_and_tags() {
    let cfg =
        parse_config("[ls]\ncontains-fields = [\"title\", \"id\", \"body\", \"note\", \"tags\"]\n")
            .unwrap();
    assert_eq!(
        cfg.ls.contains_fields,
        vec!["title", "id", "body", "note", "tags"]
    );
}

#[test]
fn contains_fields_accepts_a_narrowed_list() {
    let cfg = parse_config("[ls]\ncontains-fields = [\"title\"]\n").unwrap();
    assert_eq!(cfg.ls.contains_fields, vec!["title"]);
}

// --- suggest wiring for `import-views` / `@view` references
// (`truth/tasks/2026-09/suggest-a-nearest-match-on-an-unknown-view-name.typ`)

/// Validate a single `import-views` entry against the one declared view
/// `release`, for the near-miss / far-miss pair below.
fn problems_for_import(entry: &str) -> Vec<Problem> {
    let views = BTreeMap::from([("release".to_owned(), view(""))]);
    let rule = rule_with_list(&[entry], |v| LsRule {
        import_views: v,
        ..LsRule::default()
    });
    problems_with_views(&rule, &views)
}

#[test]
fn unknown_import_view_near_miss_offers_a_suggestion() {
    let problems = problems_for_import("releasee");
    assert_suggests(&problems, "release");
    assert_lists(&problems, "release");
}

#[test]
fn unknown_import_view_far_miss_lists_known_views_without_a_suggestion() {
    let problems = problems_for_import("zzz");
    assert_lists(&problems, "release");
    assert_no_suggestion(&problems);
}

#[test]
fn unknown_import_view_with_no_declared_views_leaves_the_message_unchanged() {
    let rule = rule_with_list(&["ghost"], |v| LsRule {
        import_views: v,
        ..LsRule::default()
    });
    let problems = problems(&rule);
    assert_eq!(
        problems,
        vec![Problem::new(
            "ls.rules[0].import-views: unknown view: 'ghost'"
        )]
    );
}

#[test]
fn unknown_view_filter_reference_near_miss_offers_a_suggestion() {
    let views = BTreeMap::from([("release".to_owned(), view(""))]);
    let rule = rule_filter("@releasee");
    let problems = problems_with_views(&rule, &views);
    assert_suggests(&problems, "release");
}

#[test]
fn unknown_contains_field_is_rejected_at_load() {
    let err = parse_config("[ls]\ncontains-fields = [\"bogus\"]\n").unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("unknown field: 'bogus'"), "{msg}");
    // The valid set is listed, not just named as invalid.
    assert!(msg.contains("title"), "{msg}");
    assert!(msg.contains("note"), "{msg}");
    assert!(msg.contains("tags"), "{msg}");
}

// --- suggest wiring for unknown `[ls]` column names
// (`truth/tasks/2026-09/adopt-nearest-match-suggestions-at-the-remaining-unknown-name-errors.typ`) --

/// Validate a single `[[ls.rules]]` `columns` entry, for the near-miss /
/// far-miss pair below.
fn problems_for_rule_column(entry: &str) -> Vec<Problem> {
    let rule = rule_with_list(&[entry], |v| LsRule {
        columns: v,
        ..LsRule::default()
    });
    problems(&rule)
}

#[test]
fn unknown_rule_column_near_miss_offers_a_suggestion() {
    let problems = problems_for_rule_column("staatus");
    assert_lists(&problems, "status");
    assert_suggests(&problems, "status");
}

#[test]
fn unknown_rule_column_far_miss_omits_the_suggestion() {
    let problems = problems_for_rule_column("zzzzzzzz");
    assert_lists(&problems, "status");
    assert_no_suggestion(&problems);
}

/// The problems one `[ls.columns.<name>]` key draws, with no `[tasks.fields]`
/// declared.
fn problems_for_column_key(name: &str) -> Vec<Problem> {
    let ls = LsConfig {
        columns: BTreeMap::from([(name.to_owned(), ColumnConfig::default())]),
        ..LsConfig::default()
    };
    validate_ls_columns(&ls, &TasksConfig::default())
}

/// The problems one `[ls] columns-order` entry draws, with no `[tasks.fields]`
/// declared.
fn problems_for_columns_order(name: &str) -> Vec<Problem> {
    let mut ls = LsConfig::default();
    ls.columns_order.push(name.to_owned());
    validate_ls_columns(&ls, &TasksConfig::default())
}

/// A `[ls.columns]` key and a `columns-order` entry take one vocabulary. Both
/// report the same way: a near miss points at the built-in, and a far miss
/// lists every name to pick from.
#[test]
fn an_unknown_ls_column_lists_the_names_to_pick_from() {
    let near = problems_for_column_key("staatus");
    assert_has(&near, "ls.columns.staatus: unknown column: 'staatus'");
    assert_suggests(&near, "status");
    let far = problems_for_columns_order("zzzzzzzz");
    assert_has(&far, "ls.columns-order: unknown column: 'zzzzzzzz'");
    assert_no_suggestion(&far);
}

// --- the column vocabulary: a built-in, a declared `x-` field, or a dotted
// path into a declared record
// (`truth/tasks/2026-11/accept-an-x-field-as-a-column-name.typ`) --

/// The `[tasks]` block `toml` declares: its fields and its collectors.
pub(super) fn tasks(toml: &str) -> TasksConfig {
    parse_config(toml).unwrap().tasks
}

#[test]
fn every_builtin_name_is_a_column() {
    for name in super::LS_COLUMNS {
        assert!(is_column(name, &TasksConfig::default()), "{name}");
    }
}

#[test]
fn a_declared_x_field_is_a_column() {
    let tasks =
        tasks("[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n");
    assert!(is_column("x-machine", &tasks));
}

#[test]
fn a_dotted_path_into_a_declared_record_is_a_column() {
    let tasks = tasks(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = { type = \"object\", properties = { effect = \"string\" } } } }\n",
    );
    assert!(is_column("x-goals.product.effect", &tasks));
}

#[test]
fn an_undeclared_x_field_is_not_a_column() {
    assert!(!is_column("x-machine", &TasksConfig::default()));
}

#[test]
fn a_dotted_path_with_an_undeclared_root_is_not_a_column() {
    assert!(!is_column(
        "x-goals.product.effect",
        &TasksConfig::default()
    ));
}

/// `--columns x-goals` would print an empty column, so a record root is no
/// column even though `[tasks.fields]` declares it.
#[test]
fn a_declared_record_root_is_not_a_column() {
    let tasks = tasks(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = \"string\" } }\n",
    );
    assert!(!is_column("x-goals", &tasks));
}

/// A list of records is the same empty column as a record root: the `x-` cell
/// renderer maps each record to blank, so `--columns x-records` would print a
/// column of nothing.
#[test]
fn a_declared_list_of_records_is_not_a_column() {
    let tasks = tasks(
        "[tasks.fields.x-records]\ntype = { type = \"array\", items = { type = \"object\", properties = { a = \"string\" } } }\n",
    );
    assert!(!is_column("x-records", &tasks));
}

#[test]
fn a_path_a_declared_scalar_does_not_carry_is_not_a_column() {
    let tasks = tasks("[tasks.fields.x-machine]\ntype = \"string\"\n");
    assert!(!is_column("x-machine.foo", &tasks));
}

#[test]
fn a_path_a_declared_record_does_not_carry_is_not_a_column() {
    let tasks = tasks(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = \"string\" } }\n",
    );
    assert!(!is_column("x-goals.nope", &tasks));
}

/// A declared list is a column: its cell is the joined text, not a record.
#[test]
fn a_declared_list_field_is_a_column() {
    let tasks = tasks("[tasks.fields.x-owners]\ntype = { type = \"array\", items = \"string\" }\n");
    assert!(is_column("x-owners", &tasks));
}

#[test]
fn a_rule_filter_compiles_against_the_views_passed_with_it() {
    let rule = LsRule {
        filter: Some("in_view(\"v\")".to_owned()),
        ..LsRule::default()
    };
    let config = parse_config("").unwrap();
    let mut views = BTreeMap::new();
    views.insert("v".to_owned(), view("title != none"));
    let problems = super::validate_ls_rules_with(std::slice::from_ref(&rule), &config, &views);
    assert!(problems.is_empty(), "{problems:?}");
}

/// A `[[ls.rules]]` `columns` entry takes the same vocabulary as `--columns`.
#[test]
fn a_rule_accepts_a_declared_x_column() {
    let rule = LsRule {
        columns: vec!["x-machine".to_owned()],
        ..LsRule::default()
    };
    let config = parse_config(
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n",
    )
    .unwrap();
    let problems =
        super::validate_ls_rules_with(std::slice::from_ref(&rule), &config, &BTreeMap::new());
    assert!(problems.is_empty(), "{problems:?}");
}
