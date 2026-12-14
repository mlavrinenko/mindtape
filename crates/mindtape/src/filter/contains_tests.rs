//! `contains`'s Typst spelling: `field.contains("substr")`, `text in text`,
//! the text-only fields (`body`, `note`, joined `tags`), and the default
//! haystack `[ls] contains-fields` names. Lives in its own module so `tests.rs`
//! stays under the line cop cap.
#![allow(clippy::unwrap_used)]

use super::{err, hit, hit_views, sample};
use crate::config::Config;
use crate::filter::FilterError;
use crate::filter::typst_source::quoted;
use crate::model::Task;
use crate::parse_config;
use crate::test_support::{noted_edge, set_kind};

/// `field` contains `needle`, folded the way the old `contains()` folded both
/// sides. A text-only field keeps the shape its record binding has: `tags` is
/// an array, so it joins first.
fn contains_field(field: &str, needle: &str) -> String {
    let needle = quoted(&needle.to_lowercase());
    match field {
        "tags" => format!("lower(tags.join(\" \")).contains({needle})"),
        _ => format!("lower({field}).contains({needle})"),
    }
}

/// One `or` per field: the `||` fold the old default haystack used.
fn any_contains(fields: &[&str], needle: &str) -> String {
    fields
        .iter()
        .map(|field| contains_field(field, needle))
        .collect::<Vec<_>>()
        .join(" or ")
}

/// The default haystack, read from `[ls] contains-fields` exactly as the
/// configured default reads it.
pub(super) fn default_contains(needle: &str, config: &Config) -> String {
    let fields = crate::filter::predicates::default_contains_fields(config);
    let refs: Vec<&str> = fields.iter().map(String::as_str).collect();
    any_contains(&refs, needle)
}

/// The task whose only text is the tombstone note in its body.
fn tombstone_task() -> Task {
    let mut task = sample();
    task.title = "Nothing".to_owned();
    task.id = "t1".to_owned();
    task.body = "the tombstone note".to_owned();
    task
}

/// `expr` fails on `sample()` with a Typst diagnostic naming `name`.
fn assert_unknown_name(expr: &str, name: &str) {
    let got = err(expr, &sample());
    assert!(
        matches!(&got, FilterError::Expr(err) if err.message.contains(name)),
        "{expr}: {got:?}"
    );
}

#[test]
fn body_only_match() {
    // The needle lives only in the prose body — neither title nor id.
    let mut task = sample();
    task.body = "left behind a tombstone entry".to_owned();
    assert!(hit(&contains_field("body", "tombstone"), &task));
    // The default haystack covers body too.
    assert!(hit(
        &default_contains("tombstone", &Config::default()),
        &task
    ));
}

#[test]
fn marker_head_text_does_not_leak_into_body() {
    // A value that lives only in a head field (here: a tag, part of the
    // `#show: task.with(...)` marker in the source file) must not surface
    // through `body` — `Task.body` is already marker-free, so a hit there
    // would mean the two got conflated.
    let mut task = sample();
    task.tags = vec!["quarantine".to_owned()];
    task.body = "unrelated prose".to_owned();
    assert!(!hit(&contains_field("body", "quarantine"), &task));
    assert!(!hit(
        &default_contains("quarantine", &Config::default()),
        &task
    ));
}

#[test]
fn explicit_single_field() {
    let task = sample(); // title "Add Auth", body ""
    assert!(hit(&contains_field("title", "auth"), &task));
    assert!(!hit(&contains_field("body", "auth"), &task));
    assert!(!hit(&contains_field("title", "xyz"), &task));
}

#[test]
fn explicit_several_fields() {
    let mut title_hit = sample();
    title_hit.body = "nothing here".to_owned();
    let both = any_contains(&["title", "body"], "auth");
    assert!(hit(&both, &title_hit)); // title "Add Auth"

    let mut body_hit = sample();
    body_hit.title = "Unrelated".to_owned();
    body_hit.body = "mentions auth in prose".to_owned();
    assert!(hit(&both, &body_hit));

    let mut neither = sample();
    neither.title = "Unrelated".to_owned();
    neither.body = "still nothing".to_owned();
    assert!(!hit(&both, &neither));
}

#[test]
fn default_haystack_is_title_id_and_body_only() {
    let task = sample(); // id "add-auth", title "Add Auth"
    assert!(hit(
        &default_contains("add-auth", &Config::default()),
        &task
    )); // id
    assert!(hit(&default_contains("Auth", &Config::default()), &task)); // title

    let body_only = tombstone_task();
    assert!(hit(
        &default_contains("tombstone", &Config::default()),
        &body_only
    ));

    // `x-kind` is a configured field, so the default haystack doesn't name it.
    // An explicit `.contains` does read it: Typst reads every string field.
    let cfg = parse_config("[tasks.fields.x-kind]\ntype = \"string\"\n").unwrap();
    let mut kind_only = sample();
    kind_only.title = "Nothing".to_owned();
    kind_only.id = "t1".to_owned();
    set_kind(&mut kind_only, Some("umbrella-thing"));
    assert!(!hit_views(
        &default_contains("umbrella", &cfg),
        &kind_only,
        &cfg
    ));
    assert!(hit_views("x-kind == \"umbrella-thing\"", &kind_only, &cfg));
    assert!(hit_views(
        &contains_field("x-kind", "umbrella"),
        &kind_only,
        &cfg
    ));
}

#[test]
fn unknown_field_name_errors() {
    assert_unknown_name("title.contains(\"x\") or bogus.contains(\"x\")", "bogus");
}

#[test]
fn unknown_field_name_errors_even_after_an_earlier_field_already_matched() {
    // Typst compiles the whole source before it answers any of it, so an
    // unknown name after a matching field still fails the filter.
    assert_unknown_name(
        "title.contains(\"auth\") or bogus.contains(\"auth\")",
        "bogus",
    );
}

#[test]
fn a_wrong_pattern_type_is_a_typst_error() {
    // The old needle-first `contains(field, "substr")` order is gone; the
    // method's receiver is the field, so a wrong pattern type is the misuse
    // left to reject.
    let got = err("title.contains(topo)", &sample());
    assert!(matches!(&got, FilterError::Expr(_)), "{got:?}");
}

#[test]
fn search_is_an_unknown_variable_like_any_other() {
    assert_unknown_name("search(\"bug\") and true", "search");
}

// --- `[ls] contains-fields`: the configurable default haystack (see
// `filter::predicates::default_contains_fields`) ---

fn config_with_contains_fields(fields: &str) -> Config {
    parse_config(&format!("[ls]\ncontains-fields = [{fields}]\n")).unwrap()
}

#[test]
fn default_haystack_unchanged_when_contains_fields_unset() {
    // No `[ls] contains-fields` at all — same shipped `title`/`id`/`body`
    // sweep as `Config::default()`.
    let cfg = parse_config("").unwrap();
    let task = tombstone_task();
    assert!(hit_views(&default_contains("tombstone", &cfg), &task, &cfg));
}

#[test]
fn narrowed_default_excludes_id_and_body() {
    // A project narrowing `contains-fields` to `title` only.
    let cfg = config_with_contains_fields("\"title\"");
    let mut task = sample();
    task.title = "unrelated".to_owned();
    task.id = "matchable-id".to_owned();
    task.body = "matchable body text".to_owned();
    let narrowed = default_contains("matchable", &cfg);
    assert!(!hit_views(&narrowed, &task, &cfg));
    task.title = "matchable title".to_owned();
    assert!(hit_views(&narrowed, &task, &cfg));
}

#[test]
fn widened_default_includes_note_and_tags() {
    // A project widening `contains-fields` to add `note` and `tags`.
    let cfg = config_with_contains_fields("\"title\", \"id\", \"body\", \"note\", \"tags\"");
    let widened = default_contains("bug", &cfg);
    let mut task = sample();
    task.title = "unrelated".to_owned();
    task.id = "t1".to_owned();
    task.body = "nothing".to_owned();
    task.links = vec![noted_edge("other.typ", "related", "hunt the bug here")];
    assert!(hit_views(&widened, &task, &cfg));
    task.links.clear();
    task.tags = vec!["needs-bugfix".to_owned()];
    assert!(hit_views(&widened, &task, &cfg));
}

#[test]
fn explicit_field_overrides_a_narrowed_default() {
    // A narrowed default never searches notes; the explicit field still does.
    let cfg = config_with_contains_fields("\"title\"");
    let mut task = sample();
    task.title = "unrelated".to_owned();
    task.links = vec![noted_edge("other.typ", "related", "bug lurking here")];
    assert!(!hit_views(&default_contains("bug", &cfg), &task, &cfg));
    assert!(hit_views(&contains_field("note", "bug"), &task, &cfg));
}

#[test]
fn note_field_matches_a_link_note_invisible_to_the_shipped_default() {
    let mut task = sample();
    task.links = vec![noted_edge("other.typ", "related", "hunt the bug here")];
    // The shipped default (title/id/body) never sees a link note.
    assert!(!hit(&default_contains("bug", &Config::default()), &task));
    assert!(hit(&contains_field("note", "bug"), &task));
}

#[test]
fn note_field_joins_every_link_note() {
    let mut task = sample();
    task.links = vec![
        noted_edge("a.typ", "related", "first note"),
        noted_edge("b.typ", "depends-on", "second note mentions bug"),
    ];
    assert!(hit(&contains_field("note", "bug"), &task));
}

#[test]
fn tags_field_matches_authored_tags() {
    let mut task = sample();
    task.tags = vec!["needs-bugfix".to_owned()];
    task.derived_tags = Vec::new();
    assert!(hit(&contains_field("tags", "bugfix"), &task));
}

#[test]
fn tags_field_matches_derived_tags() {
    let mut task = sample();
    task.tags = Vec::new();
    task.derived_tags = vec!["needs-bugfix".to_owned()];
    assert!(hit(&contains_field("tags", "bugfix"), &task));
}
