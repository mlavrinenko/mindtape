//! Direct unit tests of the comparator helpers `compare_field` delegates to:
//! `priority_value` reading a task's `derived.priority` score, and the
//! `cmp_field_value` missing-last and tie-fallback rules.
//! Split out of `sort_compare_tests.rs` (file-size gate), which keeps the
//! end-to-end `sort_by_specs` dispatch arms.

#![allow(clippy::unwrap_used)]

use super::tests::{config, task};
use super::{cmp_field_value, priority_value};
use crate::model::fields::FieldValue;

#[test]
fn priority_value_reads_the_derived_score() {
    let cfg = config();
    let item = task("a", "wip", 7.0);
    assert_eq!(priority_value(&item, &cfg), Some(7.0));
}

/// A project with no `priority` collector has no score to rank by. The
/// built-in order leaves the key missing rather than inventing one.
#[test]
fn priority_value_is_missing_without_a_collector() {
    let cfg = crate::config::Config::default();
    let item = task("a", "wip", 7.0);
    assert_eq!(priority_value(&item, &cfg), None);
}

#[test]
fn cmp_field_value_orders_missing_after_present() {
    use std::cmp::Ordering;
    // Missing-missing ties; a missing value sorts after any present one — the
    // same missing-last rule `cmp_opt_asc` uses.
    assert_eq!(
        cmp_field_value(&FieldValue::Missing, &FieldValue::Missing),
        Ordering::Equal
    );
    assert_eq!(
        cmp_field_value(&FieldValue::Missing, &FieldValue::Num(1.0)),
        Ordering::Greater
    );
    assert_eq!(
        cmp_field_value(&FieldValue::Str("a".to_owned()), &FieldValue::Missing),
        Ordering::Less
    );
}

#[test]
fn cmp_field_value_compares_numbers_numerically() {
    use std::cmp::Ordering;
    assert_eq!(
        cmp_field_value(&FieldValue::Num(2.0), &FieldValue::Num(8.0)),
        Ordering::Less
    );
    assert_eq!(
        cmp_field_value(&FieldValue::Num(8.0), &FieldValue::Num(2.0)),
        Ordering::Greater
    );
    // `partial_cmp` yields None for NaN; the fallback ties rather than panics.
    assert_eq!(
        cmp_field_value(&FieldValue::Num(f64::NAN), &FieldValue::Num(1.0)),
        Ordering::Equal
    );
}

#[test]
fn cmp_field_value_ties_mismatched_variants() {
    use std::cmp::Ordering;
    // A Num vs Str pair can't come from `--sort` (both sides resolve from the
    // same field), so the fallback ties rather than panics.
    assert_eq!(
        cmp_field_value(&FieldValue::Num(1.0), &FieldValue::Str("a".to_owned())),
        Ordering::Equal
    );
    assert_eq!(
        cmp_field_value(&FieldValue::Str("a".to_owned()), &FieldValue::Num(1.0)),
        Ordering::Equal
    );
}

#[test]
fn cmp_field_value_orders_a_list_by_its_joined_text() {
    use std::cmp::Ordering;
    let list = |items: &[FieldValue]| FieldValue::List(items.to_vec());
    // A list joins its elements with a space, and a number renders canonically.
    assert_eq!(
        cmp_field_value(&list(&[FieldValue::Str("alpha".to_owned())]), &list(&[])),
        Ordering::Greater
    );
    assert_eq!(
        cmp_field_value(
            &list(&[FieldValue::Num(2.0)]),
            &list(&[FieldValue::Num(3.0)])
        ),
        Ordering::Less
    );
    // A list against a scalar compares the two texts.
    assert_eq!(
        cmp_field_value(
            &list(&[FieldValue::Str("a".to_owned())]),
            &FieldValue::Str("b".to_owned())
        ),
        Ordering::Less
    );
    // A record has no text, so it reads as the empty string.
    assert_eq!(
        cmp_field_value(
            &list(&[FieldValue::Str("a".to_owned())]),
            &FieldValue::Record(Vec::new())
        ),
        Ordering::Greater
    );
}

/// A boolean field orders false before true, so `--sort x-shipped` puts the
/// false ones first and `:desc` puts the true ones first.
#[test]
fn cmp_field_value_orders_false_before_true() {
    use std::cmp::Ordering;
    assert_eq!(
        cmp_field_value(&FieldValue::Bool(false), &FieldValue::Bool(true)),
        Ordering::Less
    );
    assert_eq!(
        cmp_field_value(&FieldValue::Bool(true), &FieldValue::Bool(false)),
        Ordering::Greater
    );
    assert_eq!(
        cmp_field_value(&FieldValue::Bool(true), &FieldValue::Bool(true)),
        Ordering::Equal
    );
}

/// A list of booleans sorts by its joined text, the word each entry spells.
#[test]
fn cmp_field_value_joins_a_list_of_booleans_by_its_words() {
    use std::cmp::Ordering;
    let (on, off) = (
        FieldValue::List(vec![FieldValue::Bool(true)]),
        FieldValue::List(vec![FieldValue::Bool(false)]),
    );
    assert_eq!(cmp_field_value(&off, &on), Ordering::Less);
    assert_eq!(cmp_field_value(&on, &on), Ordering::Equal);
}
