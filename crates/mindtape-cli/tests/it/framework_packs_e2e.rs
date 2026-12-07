//! End-to-end tests for the four framework packs: `mindtape:rice`,
//! `mindtape:wsjf`, `mindtape:eisenhower` and `mindtape:moscow`. Each is one
//! `extends` line in a bare project. `mt add` fills the framework call and the
//! `x-priority` record from the pack's slots, and `mt check` accepts the task.
//! `mt ls` shows the band the score falls in. The record drives the score, so
//! setting its leaves moves the band.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;

/// One pack, the `--set` pairs that fill its framework slots, and the band the
/// pack's own `examples` entry scores into.
struct Pack {
    /// The pack's name under `mindtape:`.
    name: &'static str,
    /// The framework call's leaf slots, at the values the record's example
    /// carries.
    sets: &'static [&'static str],
    /// The label `mt ls` shows for the score.
    band: &'static str,
}

const PACKS: [Pack; 4] = [
    Pack {
        name: "rice",
        sets: &["reach=5", "impact=3", "confidence=0.8", "effort=5"],
        band: "🟢 low",
    },
    Pack {
        name: "wsjf",
        sets: &["cost_of_delay=8", "job_size=2"],
        band: "🟡 normal",
    },
    Pack {
        name: "eisenhower",
        sets: &["urgent=true", "important=true"],
        band: "🔥 do",
    },
    Pack {
        name: "moscow",
        sets: &["level=must"],
        band: "🔴 must",
    },
];

/// A bare project under `pack`'s one `extends` line.
fn project(pack: &Pack) -> tempfile::TempDir {
    support::scaffold_project(&format!(
        "extends = [\"mindtape:{}\"]\n[tasks]\nroots = [\"tasks\"]\n",
        pack.name
    ))
}

/// `mt add --name <name> --set title=T --set <set>…` in `dir`, returning the
/// file it wrote.
fn add(dir: &std::path::Path, name: &str, sets: &[&str]) -> String {
    let mut args = vec!["--set".to_owned(), "title=T".to_owned()];
    for set in sets {
        args.push("--set".to_owned());
        args.push((*set).to_owned());
    }
    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
    support::add_and_read(dir, name, &borrowed)
}

/// `dir` passes `mt check`, and `mt ls` shows `band` in the derived priority
/// column.
fn assert_band(dir: &std::path::Path, band: &str) {
    support::check_ok(dir);
    let shown = support::stdout(dir, &["ls", "--columns", "title,derived.priority"]);
    assert!(shown.contains(band), "{shown}");
}

#[test]
fn each_framework_pack_files_a_task_from_its_own_slots() {
    for pack in &PACKS {
        let dir = project(pack);
        let written = add(dir.path(), "scored", pack.sets);
        assert!(
            written.contains("x-priority: ("),
            "{}: {written}",
            pack.name
        );
        assert!(
            written.contains("priority: framework("),
            "{}: {written}",
            pack.name
        );
        assert!(
            written.contains(&format!("\"{}\"", pack.name)),
            "{}: {written}",
            pack.name
        );
        assert!(!written.contains("slot("), "{}: {written}", pack.name);
        assert_band(dir.path(), pack.band);
    }
}

#[test]
fn the_record_drives_the_score() {
    let dir = project(&PACKS[0]);
    let sets = [
        "reach=1",
        "impact=1",
        "confidence=0.1",
        "effort=10",
        "x-priority.reach=10",
        "x-priority.impact=5",
        "x-priority.confidence=1",
        "x-priority.effort=1",
    ];
    let written = add(dir.path(), "high", &sets);
    assert!(
        written.contains("x-priority: (confidence: 1.0, effort: 1, impact: 5, reach: 10)"),
        "{written}"
    );
    assert_band(dir.path(), "🔴 high");
}

/// The `MoSCoW` level leaf carries its `enum` into the spliced slot, so
/// `mt add --describe` offers the four values and `--set` writes one.
#[test]
fn the_moscow_level_leaf_is_a_choice() {
    let dir = project(&PACKS[3]);
    let described = support::stdout(dir.path(), &["add", "--describe"]);
    assert!(
        described.contains(
            "x-priority.level  choice  optional  one of: must, should, could, wont  = \"must\""
        ),
        "{described}"
    );
    let written = add(
        dir.path(),
        "should",
        &["level=should", "x-priority.level=should"],
    );
    assert!(
        written.contains("x-priority: (level: \"should\")"),
        "{written}"
    );
    assert_band(dir.path(), "🟠 should");
}
