//! The `[[on.add]]` field vocabulary a project's own `x-` fields extend: the
//! `set`, `append`, `derive` and `dir` checks against a declared field, and the
//! hand-edit refusal a record field earns.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::config::add_hooks::validate_add_hooks;
use crate::config::parse_config;
use crate::test_support::{tempdir, write_file};

/// One unnamed hook with `when` and one action.
fn hook(when: &str, action: &str) -> String {
    format!("[[on.add]]\nwhen = '{when}'\nbefore = [{action}]\n")
}

/// A declared `x-` field is a field an action may `set`, `append` or `derive`.
/// A record field earns the hand-edit hint instead.
#[test]
fn an_action_reaches_a_declared_x_field() {
    let dir = tempdir();
    let root = dir.path().to_path_buf();
    write_file(&root, "add.typ", "#let classify(draft) = \"alpha\"\n");
    let fields = "[tasks.fields.x-machine]\ntype = \"string\"\n\n\
                  [tasks.fields.x-owners]\ntype = { type = \"array\", items = \"string\" }\n\n\
                  [tasks.fields.x-goals]\ntype = { type = \"object\", properties = { impact = \"number\" } }\n";
    let check = |action: &str| {
        let config = parse_config(&format!("{fields}{}", hook("", action))).unwrap();
        validate_add_hooks(&config, &root)
    };

    for (action, want) in [
        ("{ set = { x-machine = \"alpha\" } }", None),
        ("{ append = { x-owners = [\"max\"] } }", None),
        (
            "{ derive = { typst = \"add.typ\", function = \"classify\", field = \"x-machine\" } }",
            None,
        ),
        ("{ dir = \"tasks/{x-machine}\" }", None),
        (
            "{ set = { x-goals = \"3\" } }",
            Some("on.add[0].before[0].set.x-goals: a record field is a hand edit"),
        ),
        (
            "{ append = { x-goals = [\"3\"] } }",
            Some("on.add[0].before[0].append.x-goals: a record field is a hand edit"),
        ),
        (
            "{ derive = { typst = \"add.typ\", function = \"classify\", field = \"x-goals\" } }",
            Some("on.add[0].before[0].derive.field: a record field is a hand edit"),
        ),
        (
            "{ append = { x-machine = [\"alpha\"] } }",
            Some("on.add[0].before[0].append.x-machine: += appends to a list field"),
        ),
        (
            "{ dir = \"tasks/{x-goals}\" }",
            Some("on.add[0].before[0].dir: unknown dir macro: {x-goals}"),
        ),
    ] {
        match (check(action), want) {
            (Ok(()), None) => {}
            (Err(err), Some(needle)) => assert!(err.contains(needle), "{action}: {err}"),
            (got, want) => panic!("{action}: expected {want:?}, got {got:?}"),
        }
    }
}

/// A removed core field an action sets points at the declared `x-` replacement
/// in the refusal.
#[test]
fn a_removed_hook_field_points_at_its_declared_replacement() {
    let dir = tempdir();
    let config = parse_config(
        "[tasks.fields.x-assignee]\ntype = \"string\"\n\
         [[on.add]]\nbefore = [{ set = { assignee = \"agent\" } }]\n",
    )
    .unwrap();
    let err = validate_add_hooks(&config, dir.path()).unwrap_err();
    assert!(err.contains("use x-assignee instead"), "{err}");
}

/// An add hook's `dir` is a `before` action: it chooses where the new file
/// lands. An `after` list runs once the file is there, and a `dir` there has
/// nothing to choose. Config load refuses it.
#[test]
fn a_dir_in_an_after_list_is_refused() {
    let dir = tempdir();
    let text = "[[on.add]]\nwhen = ''\nbefore = [{ set = { title = \"x\" } }]\n\
                after = [{ dir = \"tasks/.archive\" }]\n";
    let config = parse_config(text).unwrap();
    let err = validate_add_hooks(&config, dir.path()).unwrap_err();
    assert!(
        err.contains("on.add[0].after[0].dir: dir applies only to a flip's after list"),
        "{err}"
    );
}
