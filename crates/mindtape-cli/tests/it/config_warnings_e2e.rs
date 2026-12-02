//! A config filter that references an undeclared `x-` field fails the load:
//! a filter reads only a field `[tasks.fields]` declares.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;

const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n\
     [[tasks.rules]]\nname = \"r\"\nassert = 'x-machnie == \"alpha\"'\nseverity = \"warn\"\n";

/// `mt ls` over a project with `config`, and `pack` as its `team.toml`: whether
/// it passed, and what it printed to stderr.
fn ls_stderr(config: &str, pack: &str) -> (bool, String) {
    let dir = support::project_with_template_and_config(
        config,
        mindtape::typst_task!("(title: slot(\"title\", example: \"T\"))\n"),
    );
    std::fs::write(dir.path().join("team.toml"), pack).unwrap();
    let out = support::run(dir.path(), &["ls"]);
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn a_command_refuses_an_undeclared_extra_in_a_rule() {
    let (ok, stderr) = ls_stderr(CONFIG, "");
    assert!(!ok, "an undeclared x-field must fail the config load");
    assert!(
        stderr.contains(
            "tasks.rules[0].assert: undeclared x-field: x-machnie; declare it in [tasks.fields.x-machnie]"
        ),
        "{stderr}"
    );
    assert!(stderr.contains("did you mean x-machine?"), "{stderr}");
}

#[test]
fn a_refusal_from_a_pack_points_into_the_pack() {
    let own = "extends = [\"./team.toml\"]\n[tasks]\nroots = [\"tasks\"]\n";
    let pack = CONFIG.trim_start_matches("[tasks]\nroots = [\"tasks\"]\n");
    let (ok, stderr) = ls_stderr(own, pack);
    assert!(!ok, "{stderr}");
    assert!(
        stderr.contains("team.toml")
            && stderr.contains("tasks.rules[0].assert: undeclared x-field: x-machnie"),
        "{stderr}"
    );
}
