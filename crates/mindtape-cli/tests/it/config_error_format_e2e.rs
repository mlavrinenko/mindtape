//! `mt` reports a config that fails to load in the error format. The project
//! file and the line of the key at fault lead, a value is single-quoted, and
//! a near match is a `hint:` line.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;

/// The stderr of `mt ls` over a project whose config is `config`.
fn ls_stderr(config: &str) -> String {
    ls_stderr_with_pack(config, None)
}

/// [`ls_stderr`] with `team.toml`, which `config` may extend, holding `pack`.
fn ls_stderr_with_pack(config: &str, pack: Option<&str>) -> String {
    let dir = support::scaffold_project(config);
    if let Some(pack) = pack {
        std::fs::write(dir.path().join("team.toml"), pack).unwrap();
    }
    let output = support::run(dir.path(), &["ls"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn a_bad_view_sort_is_reported_at_its_line() {
    let stderr =
        ls_stderr("[tasks]\nroots = [\"tasks\"]\n\n[views.broken]\nsort = [\"nofield\"]\n");

    assert_eq!(
        stderr,
        support::shown(
            "error: .mindtape/config.toml:5: views.broken.sort: unknown sort field: 'nofield'\n",
            &[".mindtape/config.toml"]
        )
    );
}

#[test]
fn an_unknown_pack_is_quoted_and_names_the_near_match() {
    let stderr = ls_stderr("extends = [\"mindtape:task\"]\n");

    assert!(
        stderr.starts_with(&support::shown(
            "error: .mindtape/config.toml:1: extends: unknown pack: 'mindtape:task'\n\
             hint: did you mean mindtape:tasks?\n\
             hint: use one of: ",
            &[".mindtape/config.toml"]
        )),
        "{stderr}"
    );
}

#[test]
fn a_hook_title_on_a_run_action_says_which_kind_takes_it() {
    let stderr = ls_stderr(
        "[tasks]\nroots = [\"tasks\"]\n\n[[on.flip]]\nwhen = \"\"\n\
         actions = [{ run = \"true\", title = \"x\" }]\n",
    );

    assert_eq!(
        stderr,
        support::shown(
            "error: .mindtape/config.toml:6: on.flip[0].actions[0]: 'title' applies only to list actions\n",
            &[".mindtape/config.toml"]
        )
    );
}

#[test]
fn an_unknown_key_in_a_pack_names_the_pack_and_its_line() {
    let stderr = ls_stderr_with_pack(
        "extends = [\"./team.toml\"]\n",
        Some("[ls]\n\n[projet]\nx = 1\n"),
    );

    assert!(
        stderr.starts_with("error: team.toml:3:2: can't parse config: unknown field `projet`"),
        "{stderr}"
    );
}

#[test]
fn a_bad_value_in_a_pack_is_reported_at_the_pack_line() {
    let stderr = ls_stderr_with_pack(
        "extends = [\"./team.toml\"]\n\n[views.mine]\nfilter = \"has(title)\"\n",
        Some("[views.board]\nfilter = \"((\"\n"),
    );

    assert!(
        stderr.starts_with("error: team.toml:2: views.board.filter: "),
        "{stderr}"
    );
}

/// A column name the config refuses carries the library's next step. A dotted
/// path whose root the config does not declare gets the table to declare
/// (`truth/tasks/2026-11/accept-an-x-field-as-a-column-name.typ`).
#[test]
fn a_refused_column_names_the_table_to_declare() {
    let stderr = ls_stderr(
        "[tasks]\nroots = [\"tasks\"]\n\n[views.mine]\ncolumns = [\"x-goals.product.effect\"]\n",
    );

    assert_eq!(
        stderr,
        support::shown(
            "error: .mindtape/config.toml:5: views.mine.columns: unknown column: \
             'x-goals.product.effect'\nhint: declare [tasks.fields.x-goals] first\n",
            &[".mindtape/config.toml"]
        )
    );
}

/// The config refuses a declared record root with a leaf to name instead.
/// `--columns x-goals` would print an empty column.
#[test]
fn a_refused_record_root_names_a_leaf() {
    let stderr = ls_stderr(
        "[tasks]\nroots = [\"tasks\"]\n\n[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = \"string\" } }\n\
         \n[views.mine]\ncolumns = [\"x-goals\"]\n",
    );

    assert!(
        stderr.contains("hint: name a leaf, such as x-goals.product\n"),
        "{stderr}"
    );
}
