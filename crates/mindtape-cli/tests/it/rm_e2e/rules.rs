//! Delete-only plans still check rules on untouched survivors.
#![allow(clippy::unwrap_used)]

use super::{CONFIG, GONE, GONE_B, UNRELATED, scaffold_config, support};

const REQUIRES_GONE: &str = "\n[[tasks.rules]]\n\
    name = \"requires-gone\"\n\
    when = 'title == \"Unrelated\"'\n\
    assert = 'tasks.filter(t => t.title == \"Gone\").len() == 1'\n\
    severity = \"error\"\n";
const BREACH: &str = "rules.requires-gone";

#[test]
fn rm_refuses_a_new_breach_on_an_untouched_survivor() {
    let files = [("gone.typ", GONE), ("unrelated.typ", UNRELATED)];
    let dir = scaffold_config(&format!("{CONFIG}{REQUIRES_GONE}"), &files);
    let root = dir.path();
    support::check_ok(root);

    let (stdout, stderr) = support::refusal_parts(root, &["rm", "-y", "gone"]);
    assert!(stdout.is_empty(), "{stdout}");
    assert!(stderr.contains(BREACH), "{stderr}");
    assert_eq!(
        std::fs::read_to_string(root.join("tasks/gone.typ")).unwrap(),
        GONE
    );
    assert_eq!(
        std::fs::read_to_string(root.join("tasks/unrelated.typ")).unwrap(),
        UNRELATED
    );
    support::check_ok(root);
}

#[test]
fn rm_allows_a_breach_that_already_existed_on_a_survivor() {
    let dir = scaffold_config(
        &format!("{CONFIG}{REQUIRES_GONE}"),
        &[("gone-b.typ", GONE_B), ("unrelated.typ", UNRELATED)],
    );
    let root = dir.path();
    support::assert_check_fails(root, BREACH);

    support::run_ok(root, &["rm", "-y", "gone-b"]);

    assert!(!root.join("tasks/gone-b.typ").exists());
    support::assert_check_fails(root, BREACH);
}

#[test]
fn a_survivor_warning_reports_the_rule_without_blocking_deletion() {
    let config = format!("{CONFIG}{}", REQUIRES_GONE.replace("error", "warn"));
    let dir = scaffold_config(&config, &[("gone.typ", GONE), ("unrelated.typ", UNRELATED)]);
    let (code, diagnostic) = support::run_stderr(dir.path(), &["rm", "--yes", "gone"]);
    assert_eq!(code, Some(0), "{diagnostic}");
    assert!(diagnostic.contains(BREACH), "{diagnostic}");
    support::assert_exists(dir.path(), "tasks/unrelated.typ");
    assert!(
        !dir.path().join("tasks/gone.typ").exists(),
        "a warning must not block removal"
    );
}
