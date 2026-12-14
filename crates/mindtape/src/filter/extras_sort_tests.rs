//! A declared scalar slot's order, split out of `extras_tests.rs` for the
//! file-size gate.

#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use super::sample;
use crate::config::parse_config;
use crate::graph::ready::Readiness;
use crate::model::Task;
use crate::sort::{sort_by_specs, validate_sort_spec_with};

fn with_extra(name: &str, value: HVal) -> Task {
    let mut task = sample();
    task.extras.insert(name.to_owned(), value);
    task
}

#[test]
fn a_scalar_extra_sorts_with_missing_last() {
    let cfg = parse_config("[tasks.fields.x-machine]\ntype = \"string\"\n").unwrap();
    assert!(validate_sort_spec_with("x-machine:desc", &cfg).is_ok());
    let mut tasks = vec![
        with_extra("x-machine", HVal::Str("alpha".to_owned())),
        sample(),
        with_extra("x-machine", HVal::Str("gamma".to_owned())),
    ];
    for (index, task) in tasks.iter_mut().enumerate() {
        task.id = format!("t{index}");
    }
    sort_by_specs(
        &mut tasks,
        &["x-machine".to_owned()],
        &cfg,
        &Readiness::empty(),
    )
    .unwrap();
    let order: Vec<&str> = tasks.iter().map(|task| task.id.as_str()).collect();
    assert_eq!(order, ["t0", "t2", "t1"]);
}
