#![allow(clippy::unwrap_used)]

use super::{default_order, default_order_with, sort_by_specs, status_index, validate_sort_spec};
use crate::config::{Config, parse_config};
use crate::model::{Status, Task};
use crate::test_support::{bare_task, dep_edge};

/// Status legend and the `priority` collector shared by every test in this
/// file and its `sort_compare_tests.rs` sibling (which imports them via
/// `use super::tests::{config, task}`).
pub(super) fn config() -> Config {
    parse_config(
        r#"
[[tasks.status]]
value = "proposed"
[[tasks.status]]
value = "wip"
[[tasks.status]]
value = "done"
terminal = true

[[tasks.collectors]]
name = "priority"
query = { formula = "impact", field = "x-priority" }
returns = { type = "integer", minimum = 0, maximum = 9 }

[tasks.fields.x-priority]
type = { type = "object", properties = { impact = "integer" } }

[tasks.fields.x-kind]
type = "string"

[tasks.fields.x-assignee]
type = "string"

[tasks.fields.x-due]
type = "date"
"#,
    )
    .unwrap()
}

/// A task with status and a `derived.priority` score, shared with the
/// `sort_compare_tests.rs` sibling.
pub(super) fn task(id: &str, status: &str, priority: f64) -> Task {
    let mut t = bare_task(id);
    t.status = Some(Status {
        name: status.to_owned(),
        date: None,
        note: None,
    });
    #[allow(clippy::cast_possible_truncation)]
    t.derived.insert(
        "priority".to_owned(),
        typst_harvest::HVal::Int(priority as i64),
    );
    t
}

#[test]
fn status_index_follows_legend_order() {
    let cfg = config();
    assert_eq!(status_index(&task("a", "proposed", 5.0), &cfg), 0);
    assert_eq!(status_index(&task("a", "wip", 5.0), &cfg), 1);
    assert_eq!(status_index(&task("a", "done", 5.0), &cfg), 2);
}

#[test]
fn default_order_sorts_priority_desc_then_status() {
    let cfg = config();
    let mut tasks = vec![
        task("low-wip", "wip", 2.0),
        task("high-wip", "wip", 8.0),
        task("any-proposed", "proposed", 1.0),
    ];
    default_order(&mut tasks, &cfg);
    let ids: Vec<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
    // Priority leads after readiness: 8, then 2, then 1 — the lower-priority
    // proposed task trails despite leading the lifecycle.
    assert_eq!(ids, vec!["high-wip", "low-wip", "any-proposed"]);
}

#[test]
fn default_order_breaks_priority_ties_by_status() {
    let cfg = config();
    // Equal priority: the lifecycle index breaks the tie (proposed before wip).
    let mut tasks = vec![
        task("the-wip", "wip", 5.0),
        task("the-proposed", "proposed", 5.0),
    ];
    default_order(&mut tasks, &cfg);
    let ids: Vec<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["the-proposed", "the-wip"]);
}

#[test]
fn default_order_breaks_priority_ties_by_id() {
    let cfg = config();
    let mut tasks = vec![
        task("c-third", "wip", 5.0),
        task("a-first", "wip", 5.0),
        task("b-second", "wip", 5.0),
    ];
    default_order(&mut tasks, &cfg);
    let ids: Vec<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["a-first", "b-second", "c-third"]);
}

#[test]
fn default_order_floats_ready_above_blocked() {
    use crate::graph::ready::Readiness;

    let cfg = config(); // proposed(0), wip(1), done(2)
    // A blocked task earlier in the lifecycle vs a ready task later in it: the
    // readiness band leads, so the ready task sorts first despite its status.
    let mut blocked = task("blocked-proposed", "proposed", 8.0);
    blocked.links = vec![dep_edge("missing.typ")];
    let ready = task("ready-wip", "wip", 1.0);

    let mut tasks = vec![blocked, ready];
    let readiness = Readiness::compute(&tasks, &cfg);
    default_order_with(&mut tasks, &cfg, &readiness);
    let ids: Vec<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["ready-wip", "blocked-proposed"]);
}

#[test]
fn validate_sort_spec_accepts_every_registry_field_and_ready() {
    // The registry is the one field vocabulary: a field or property wired
    // into `crate::model::fields` is sortable by construction, and `ready` is the
    // one computed rank with no registry entry behind it.
    for def in crate::model::fields::FIELDS {
        assert!(
            validate_sort_spec(def.name).is_ok(),
            "expected {} to be valid",
            def.name
        );
        assert!(validate_sort_spec(&format!("{}:asc", def.name)).is_ok());
        assert!(validate_sort_spec(&format!("{}:desc", def.name)).is_ok());
    }
    assert!(validate_sort_spec("ready").is_ok());
}

#[test]
fn validate_sort_spec_rejects_the_removed_role_field() {
    // `role` left the filter language, so it is no sort field either.
    assert!(validate_sort_spec("role").is_err());
}

#[test]
fn validate_sort_spec_rejects_unknown_field() {
    assert!(validate_sort_spec("no_such_field").is_err());
    assert!(validate_sort_spec("no_such_field:desc").is_err());
}

#[test]
fn validate_sort_spec_rejects_an_unknown_direction() {
    // Only `asc` and `desc` name a direction; anything else — including a
    // trailing colon with nothing after it — is a typo, not ascending.
    assert!(validate_sort_spec("id:wtf").is_err());
    assert!(validate_sort_spec("id:").is_err());
    assert!(validate_sort_spec("id:ASC").is_err());
    assert!(validate_sort_spec("id").is_ok());
    assert!(validate_sort_spec("id:asc").is_ok());
    assert!(validate_sort_spec("id:desc").is_ok());
}

#[test]
fn sort_by_specs_rejects_an_unknown_direction() {
    let mut tasks = vec![task("a", "wip", 5.0)];
    let err = sort_by_specs(
        &mut tasks,
        &["id:wtf".to_owned()],
        &config(),
        &crate::graph::ready::Readiness::empty(),
    )
    .unwrap_err();
    assert!(err.contains("asc") && err.contains("desc"), "{err}");
}

/// `--sort file` is the same trap the filter field was: the column carries the
/// name `file`, the sort key is `path`. `file` is not a sort field at all, and
/// both the pre-flight validator and `sort_by_specs`' own guard fail it as any
/// other unknown field. A saved `[ls] default-sort` reaches one, and a
/// `--sort` flag the other.
#[test]
fn the_file_sort_field_is_an_unknown_field() {
    let spec = validate_sort_spec("file").unwrap_err();
    assert!(spec.contains("file"), "{spec}");
    assert!(!spec.contains("path"), "{spec}");

    let applied = sort_by_specs(
        &mut [task("a", "wip", 5.0)],
        &["file:desc".to_owned()],
        &config(),
        &crate::graph::ready::Readiness::empty(),
    )
    .unwrap_err();
    assert!(applied.contains("file"), "{applied}");
}

#[test]
fn sort_by_specs_orders_by_id_ascending() {
    let cfg = config();
    let mut tasks = vec![task("z-task", "wip", 5.0), task("a-task", "wip", 5.0)];
    sort_by_specs(
        &mut tasks,
        &["id".to_owned()],
        &cfg,
        &crate::graph::ready::Readiness::empty(),
    )
    .unwrap();
    assert_eq!(tasks.first().unwrap().id, "a-task");
}

#[test]
fn sort_by_specs_rejects_unknown_field() {
    let cfg = config();
    let mut tasks = vec![task("a", "wip", 5.0)];
    assert!(
        sort_by_specs(
            &mut tasks,
            &["bogus".to_owned()],
            &cfg,
            &crate::graph::ready::Readiness::empty()
        )
        .is_err()
    );
}

#[test]
fn default_order_with_honours_config_default_sort() {
    let cfg = parse_config(
        r#"
[[tasks.status]]
value = "proposed"
[[tasks.status]]
value = "wip"
[[tasks.status]]
value = "done"
terminal = true

[ls]
default-sort = ["id"]
"#,
    )
    .unwrap();
    // When default_sort = ["id"], tasks sort by id ascending — overriding the
    // built-in score-first chain.
    let mut tasks = vec![task("z-task", "wip", 9.0), task("a-task", "wip", 1.0)];
    default_order_with(&mut tasks, &cfg, &crate::graph::ready::Readiness::empty());
    assert_eq!(tasks.first().unwrap().id, "a-task");
}

// --- Graph-derived sort keys (`topo`, `blocks`) ---

/// A task carrying the graph ranks the loader derives (`crate::graph::dep_rank`),
/// plus a score, the shape the tiebreak tests need.
fn ranked(id: &str, topo: u32, blocks: u32, priority: f64) -> Task {
    let mut t = task(id, "wip", priority);
    t.topo = topo;
    t.blocks = blocks;
    t
}

fn ids(tasks: &[Task]) -> Vec<&str> {
    tasks.iter().map(|t| t.id.as_str()).collect()
}

fn sorted(mut tasks: Vec<Task>, specs: &[&str]) -> Vec<Task> {
    let specs: Vec<String> = specs.iter().map(|s| (*s).to_owned()).collect();
    sort_by_specs(
        &mut tasks,
        &specs,
        &config(),
        &crate::graph::ready::Readiness::empty(),
    )
    .unwrap();
    tasks
}

#[test]
fn sort_topo_puts_dependencies_before_dependents() {
    let tasks = sorted(
        vec![
            ranked("dependent", 2, 0, 5.0),
            ranked("root", 0, 2, 5.0),
            ranked("middle", 1, 1, 5.0),
        ],
        &["topo"],
    );
    assert_eq!(ids(&tasks), vec!["root", "middle", "dependent"]);
}

#[test]
fn sort_topo_leaves_a_tie_for_the_next_spec_to_break() {
    // The declared tiebreak: `topo` is a level, not a linear position, so
    // independent tasks tie and the following spec decides — which is what
    // makes `--sort topo --sort derived.priority:desc` read as "graph order,
    // the score within a layer".
    let tasks = sorted(
        vec![
            ranked("cheap", 0, 0, 1.0),
            ranked("late", 1, 0, 9.0),
            ranked("valuable", 0, 0, 9.0),
        ],
        &["topo", "derived.priority:desc"],
    );
    assert_eq!(ids(&tasks), vec!["valuable", "cheap", "late"]);
}

#[test]
fn sort_blocks_desc_floats_the_highest_leverage_task() {
    // The inversion the feature exists to fix: `hub` scores lowest on the
    // score and highest on leverage, and `blocks:desc` is what surfaces it.
    let tasks = sorted(
        vec![
            ranked("isolated", 0, 0, 9.0),
            ranked("hub", 0, 5, 1.0),
            ranked("small", 0, 1, 7.0),
        ],
        &["blocks:desc"],
    );
    assert_eq!(ids(&tasks), vec!["hub", "small", "isolated"]);
}

#[test]
fn sort_blocks_breaks_ties_on_the_next_spec() {
    let tasks = sorted(
        vec![
            ranked("low", 0, 3, 2.0),
            ranked("high", 0, 3, 8.0),
            ranked("lonely", 0, 0, 9.0),
        ],
        &["blocks:desc", "derived.priority:desc"],
    );
    assert_eq!(ids(&tasks), vec!["high", "low", "lonely"]);
}

#[test]
fn topo_and_blocks_are_accepted_sort_specs() {
    assert!(validate_sort_spec("topo").is_ok());
    assert!(validate_sort_spec("blocks:desc").is_ok());
}

/// A derived field sorts only when its declared type is a scalar: a list and a
/// record have no order, and a record path reads its leaf's type.
#[test]
fn a_derived_field_sorts_only_when_its_type_is_scalar() {
    use crate::config::{Atom, CollectorQuery, CollectorSpec, RegexQuery, SectionSpec, Shape};
    let query = || {
        CollectorQuery::Regex(RegexQuery {
            section: SectionSpec::Name("Changes".to_owned()),
            pattern: "x".to_owned(),
            group: None,
        })
    };
    let collectors = [
        CollectorSpec::new("score", None, query(), Shape::atom(Atom::Number)),
        CollectorSpec::new(
            "changes",
            None,
            query(),
            Shape::list(Shape::atom(Atom::Path)),
        ),
        CollectorSpec::new(
            "summary",
            None,
            query(),
            Shape::record(std::collections::BTreeMap::from([(
                "count".to_owned(),
                Shape::atom(Atom::Number),
            )])),
        ),
    ];
    let mut cfg = crate::config::Config::default();
    cfg.tasks.collectors = collectors.to_vec();
    assert!(super::is_sort_field_with("derived.score", &cfg));
    assert!(super::is_sort_field_with("derived.summary.count", &cfg));
    assert!(!super::is_sort_field_with("derived.changes", &cfg));
    assert!(!super::is_sort_field_with("derived.summary", &cfg));
    assert!(!super::is_sort_field_with("derived.ghost", &cfg));
}

/// An `x-<ns>` path sorts only while `[tasks.fields]` declares its root and
/// the declared type carries the path. An undeclared root sorts nothing, and a
/// path the type lacks points at the type instead of a core field.
#[test]
fn a_sort_path_the_declared_type_lacks_is_refused() {
    let cfg = parse_config("[tasks.fields.x-machine]\ntype = \"string\"\n").unwrap();
    assert!(super::is_sort_field_with("x-machine", &cfg));
    assert!(!super::is_sort_field_with("x-machine.leaf", &cfg));
    assert!(!super::is_sort_field_with("x-undeclared.leaf", &cfg));
    assert!(super::validate_sort_spec_with("x-machine.leaf", &cfg).is_err());
    assert!(super::validate_sort_spec_with("x-undeclared.leaf", &cfg).is_err());
    let problem = super::unknown_sort_field_with("x-machine.leaf", &cfg);
    assert_eq!(
        problem.hint.as_deref(),
        Some("`x-machine` is declared `type = \"string\"`")
    );
}

/// A record root has no order, so a sort on it would order by nothing and the
/// listing would look sorted. The predicate refuses it, and the hint offers a
/// leaf that sorts. A scalar leaf still sorts, and a list root sorts by its
/// joined text.
#[test]
fn a_record_root_is_refused_and_its_leaf_sorts() {
    let cfg = parse_config(
        "[tasks.fields.x-reviewed]\n\
         type = { type = \"object\", properties = { at = \"date\", note = \"string\" } }\n\
         [tasks.fields.x-tags]\n\
         type = { type = \"array\", items = \"string\" }\n",
    )
    .unwrap();
    assert!(!super::is_sort_field_with("x-reviewed", &cfg));
    assert!(super::is_sort_field_with("x-reviewed.at", &cfg));
    assert!(super::is_sort_field_with("x-tags", &cfg));
    assert!(super::validate_sort_spec_with("x-reviewed", &cfg).is_err());
    assert_eq!(super::sort_leaf_hint("x-reviewed.at", &cfg), None);
    assert_eq!(super::sort_leaf_hint("x-tags", &cfg), None);
    let problem = super::unknown_sort_field_with("x-reviewed", &cfg);
    assert_eq!(problem.text, "unknown sort field: 'x-reviewed'");
    assert_eq!(
        problem.hint.as_deref(),
        Some("name a leaf, such as x-reviewed.at")
    );
}

/// A collection of records doesn't hold text to join, and a sort on one states
/// what the field holds rather than reading the name as a misspelling. A
/// collection of text joins, and sorts.
#[test]
fn a_record_collection_has_no_order_and_a_text_one_sorts() {
    assert!(super::is_sort_field("tags"));
    assert!(!super::is_sort_field("links"));
    assert_eq!(super::no_order("tags"), None);
    let problem = super::validate_sort_spec("links").expect_err("a record list has no order");
    assert_eq!(
        problem.text,
        "sort field 'links' is a list of edge records; it has no order"
    );
    assert_eq!(problem.hint, None);
}

/// The core dropped `assignee`. A sort on it points at the declared replacement
/// instead of the core-field list.
#[test]
fn an_assignee_sort_points_at_the_declared_x_replacement() {
    let problem = super::unknown_sort_field_with("assignee", &config());
    assert!(problem.text.contains("assignee"), "{}", problem.text);
    assert_eq!(problem.hint.as_deref(), Some("use x-assignee instead"));
}

/// The core dropped `priority`. A sort on it points at the collector that
/// scores it instead of the core-field list.
#[test]
fn a_priority_sort_points_at_the_derived_collector() {
    let problem = super::unknown_sort_field_with("priority", &config());
    assert!(problem.text.contains("priority"), "{}", problem.text);
    assert_eq!(
        problem.hint.as_deref(),
        Some("use derived.priority instead")
    );
}

/// The core dropped `difficulty`. A sort on it points at the declared
/// replacement instead of the core-field list.
#[test]
fn a_difficulty_sort_points_at_the_declared_x_replacement() {
    let cfg = parse_config("[tasks.fields.x-difficulty]\ntype = \"integer\"\n").unwrap();
    let problem = super::unknown_sort_field_with("difficulty", &cfg);
    assert!(problem.text.contains("difficulty"), "{}", problem.text);
    assert_eq!(problem.hint.as_deref(), Some("use x-difficulty instead"));
}
