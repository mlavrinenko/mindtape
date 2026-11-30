#![allow(clippy::unwrap_used)]

//! The header algorithm reads the shortest unambiguous suffix of an `x-` key,
//! and keeps the fixed label of a built-in.
//!
//! The worked examples in the design are the table below, one row each. The
//! rest cover the built-in labels and the shapes the algorithm has to keep
//! working: an empty order, a mixed order, and a three-way collision.

use mindtape::Config;

use super::super::columns::ColumnId;
use super::headers;

/// The header vector for `order`. The algorithm doesn't read the config today.
/// The default stands in for a project's.
fn of(order: &[ColumnId]) -> Vec<String> {
    headers(order, &Config::default())
}

/// `keys` as `x-` columns, in order.
fn extras(keys: &[&str]) -> Vec<ColumnId> {
    keys.iter()
        .map(|key| ColumnId::Extra((*key).to_owned()))
        .collect()
}

/// The headers `keys` read together.
fn headers_of(keys: &[&str]) -> Vec<String> {
    of(&extras(keys))
}

/// The `x-` keys a table shows and the header each reads, one row per worked
/// example in the design. The shortest unambiguous suffix wins in every row.
const WORKED: [(&[&str], &[&str]); 6] = [
    (&["x-machine"], &["MACHINE"]),
    (&["x-goals.product.readable-tasks.effect"], &["EFFECT"]),
    (
        &["x-goals.product.effect", "x-goals.process.effect"],
        &["PRODUCT.EFFECT", "PROCESS.EFFECT"],
    ),
    (&["x-a.b.c", "x-a.b.d"], &["C", "D"]),
    (&["x-a.b.c", "x-d.b.c"], &["A.B.C", "D.B.C"]),
    (&["x-a.b.c", "x-b.c"], &["A.B.C", "X-B.C"]),
];

#[test]
fn the_worked_examples_read_their_shortest_unique_suffix() {
    for (keys, expected) in WORKED {
        assert_eq!(headers_of(keys), expected, "{keys:?}");
    }
}

#[test]
fn a_collision_with_a_built_in_brings_the_prefix_back() {
    let status = ColumnId::Status;
    assert_eq!(
        of(&[ColumnId::Extra("x-status".to_owned()), status.clone()]),
        ["X-STATUS", "STATUS"]
    );
    // The same collision, on a column with a segment left to lengthen into.
    assert_eq!(
        of(&[ColumnId::Extra("x-a.status".to_owned()), status]),
        ["A.STATUS", "STATUS"]
    );
}

#[test]
fn three_columns_sharing_a_leaf_all_lengthen() {
    assert_eq!(
        headers_of(&["x-a.z", "x-b.z", "x-c.z"]),
        ["A.Z", "B.Z", "C.Z"]
    );
}

#[test]
fn every_segment_uppercases() {
    assert_eq!(headers_of(&["x-a.b-c"]), ["B-C"]);
}

#[test]
fn every_built_in_keeps_its_fixed_header() {
    let expected = [
        (ColumnId::Project, "PROJECT"),
        (ColumnId::StemHash, "SLUG#"),
        (ColumnId::Status, "STATUS"),
        (ColumnId::Ready, "READY"),
        (ColumnId::Priority, "PRIORITY"),
        (ColumnId::Due, "DUE"),
        (ColumnId::Assignee, "ASSIGNEE"),
        (ColumnId::Title, "TITLE"),
        (ColumnId::Why, "WHY"),
        (ColumnId::Children, "CHILDREN"),
        (ColumnId::Progress, "PROGRESS"),
        (ColumnId::File, "FILE"),
    ];
    let order: Vec<ColumnId> = expected.iter().map(|(id, _)| id.clone()).collect();
    let headers: Vec<&str> = expected.iter().map(|(_, header)| *header).collect();
    assert_eq!(of(&order), headers);
}

#[test]
fn a_mixed_order_shortens_only_the_x_columns() {
    assert_eq!(
        of(&[
            ColumnId::StemHash,
            ColumnId::Extra("x-machine".to_owned()),
            ColumnId::Title,
        ]),
        ["SLUG#", "MACHINE", "TITLE"]
    );
}

#[test]
fn an_empty_order_has_no_headers() {
    assert!(of(&[]).is_empty());
}

// --- a label sets an `x-` column's header
// (`truth/tasks/2026-11/label-an-x-column.typ`) --

/// A config whose `[ls.columns]` entries carry one `label` each.
fn with_labels(labels: &[(&str, &str)]) -> Config {
    let mut config = Config::default();
    for (key, label) in labels {
        config.ls.columns.insert(
            (*key).to_owned(),
            mindtape::ColumnConfig {
                label: Some((*label).to_owned()),
                ..mindtape::ColumnConfig::default()
            },
        );
    }
    config
}

/// The headers `order` reads under `config`.
fn of_with(order: &[ColumnId], config: &Config) -> Vec<String> {
    headers(order, config)
}

/// A project's own word heads its own column, in place of the suffix its key
/// would give.
#[test]
fn a_label_sets_the_header() {
    let key = "x-goals.product.readable-tasks.effect";
    assert_eq!(
        of_with(&extras(&[key]), &with_labels(&[(key, "GOAL")])),
        ["GOAL"]
    );
}

/// The suffix rule still applies to a column with no label, so a label that
/// reads the same as an unlabelled column's suffix lengthens the unlabelled
/// one. Config load refuses two labels that collide, and a label against a
/// built-in header, so this is the one collision the algorithm resolves.
#[test]
fn a_label_beside_an_unlabelled_column_lengthens_the_other() {
    assert_eq!(
        of_with(
            &extras(&["x-a.effect", "x-b.effect"]),
            &with_labels(&[("x-a.effect", "EFFECT")])
        ),
        ["EFFECT", "B.EFFECT"]
    );
}

/// A label keeps its word beside a built-in, which keeps its own header. The
/// second row is the collision config load refuses, so it never reaches a
/// table. The algorithm still stops and prints both headers, which is what
/// keeps a hand-built config from hanging a render.
#[test]
fn a_label_beside_a_built_in_keeps_both_headers() {
    let order = [ColumnId::Extra("x-status".to_owned()), ColumnId::Status];
    for (label, expected) in [
        ("STATE", ["STATE", "STATUS"]),
        ("STATUS", ["STATUS", "STATUS"]),
    ] {
        assert_eq!(
            of_with(&order, &with_labels(&[("x-status", label)])),
            expected,
            "{label}"
        );
    }
}

/// A label on a column the order leaves out doesn't change anything.
#[test]
fn a_label_on_an_absent_column_changes_nothing() {
    assert_eq!(
        of_with(
            &extras(&["x-machine"]),
            &with_labels(&[("x-status", "STATE")])
        ),
        ["MACHINE"]
    );
}

/// Config load refuses a label that reads the same as a built-in header, so
/// this order never reaches a table. The algorithm still stops and prints both
/// headers, which is what keeps a hand-built config from hanging a render.
#[test]
fn a_label_that_matches_a_built_in_header_terminates() {
    assert_eq!(
        of_with(
            &[ColumnId::Extra("x-status".to_owned()), ColumnId::Status],
            &with_labels(&[("x-status", "STATUS")])
        ),
        ["STATUS", "STATUS"]
    );
}
