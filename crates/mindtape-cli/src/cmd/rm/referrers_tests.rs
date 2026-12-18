#![allow(clippy::unwrap_used, clippy::indexing_slicing, unsafe_code)]
//! The inbound-reference scan `mt rm` runs before it touches git: which
//! survivors reference an eligible task, and which leave the plan alone.

use mindtape::test_support::tempdir_with_files;
use std::collections::BTreeSet;
use std::path::PathBuf;

use super::{ids, referrers, removal, survivor, task};

/// Assert `map` holds exactly one hit, on `live.typ`, naming `gone`.
fn assert_live_refers_to_gone(map: &std::collections::BTreeMap<PathBuf, BTreeSet<String>>) {
    assert_eq!(map.len(), 1);
    assert_eq!(
        map[&PathBuf::from("live.typ")],
        BTreeSet::from(["gone".to_owned()])
    );
}

/// The referrer map over the `gone` and `live` task pair for `files`.
fn gone_referrers(files: &[(&str, &str)]) -> std::collections::BTreeMap<PathBuf, BTreeSet<String>> {
    let dir = tempdir_with_files(files);
    let tasks = vec![
        task("gone", "gone.typ", Some("done")),
        task("live", "live.typ", None),
    ];
    referrers(&tasks, &ids(&["gone"]), dir.path()).unwrap()
}

#[test]
fn referrers_maps_files_to_hits_and_skips_eligible() {
    // `live` references `gone`; `unrelated` does not; `a` (also being removed)
    // does but its edge is not waiting for attention.
    let dir = tempdir_with_files(&[
        ("live.typ", &survivor("depends-on(\"gone.typ\")")),
        ("unrelated.typ", "no links\n"),
        ("a.typ", &survivor("related(\"gone.typ\")[why]")),
    ]);
    let root = dir.path();
    let tasks = vec![
        task("gone", "gone.typ", Some("done")),
        task("live", "live.typ", None),
        task("unrelated", "unrelated.typ", None),
        task("a", "a.typ", Some("done")),
    ];

    let map = referrers(&tasks, &ids(&["gone", "a"]), root).unwrap();

    assert_live_refers_to_gone(&map);
}

#[test]
fn referrers_find_a_custom_wrapper_inside_links() {
    let map = gone_referrers(&[("live.typ", &survivor("my-helper(\"gone.typ\")[why]"))]);
    assert_live_refers_to_gone(&map);
}

#[test]
fn referrers_ignore_a_helper_call_outside_links() {
    let source = "#show: task.with(\n  title: \"Live\",\n)\n\n== Body\n#depends-on(\"gone.typ\")\n";
    let map = gone_referrers(&[("live.typ", source)]);
    assert!(map.is_empty());
}

#[test]
fn a_batch_whose_only_referrer_is_also_removed_needs_no_rewrite() {
    // The batch case: a removed task's only referrer is also being removed, so
    // no survivor references anything — the plain-delete plan applies and no
    // git is needed.
    let dir = tempdir_with_files(&[
        ("gone.typ", "gone\n"),
        ("a.typ", &survivor("depends-on(\"gone.typ\")")),
    ]);
    let root = dir.path();
    let tasks = vec![
        task("gone", "gone.typ", Some("done")),
        task("a", "a.typ", Some("done")),
    ];

    let map = referrers(&tasks, &ids(&["gone", "a"]), root).unwrap();
    assert!(map.is_empty());

    let plan = removal(&tasks, &ids(&["gone", "a"]), root).unwrap();
    assert_eq!(plan.deletions.len(), 2);
    assert!(plan.rewrites.is_empty());
}
