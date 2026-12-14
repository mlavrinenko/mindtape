//! End-to-end tests for `mt config`'s own dispatch: the bare (no-subcommand)
//! default, project discovery failing outside a project, and a malformed
//! `config.toml`. `cmd/config_tests.rs`'s unit tests call `render_effective`/
//! `render_origin` directly with an explicit root, bypassing `run()`'s own
//! `cwd`-driven `util::resolve_root` and its `ConfigAction` dispatch. These
//! need a real `cwd` and a real (or missing/broken) project on disk.
#![allow(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::indexing_slicing
)]

use mindtape::test_support::{tempdir, tempdir_with_config};

use crate::support;

#[test]
fn bare_config_defaults_to_show() {
    let dir = tempdir_with_config("[project]\ncode = \"demo\"\n");

    let bare = support::mt(dir.path())
        .arg("config")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let explicit = support::mt(dir.path())
        .args(["config", "show"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert_eq!(
        bare, explicit,
        "omitting the subcommand must behave exactly like `show`"
    );
    assert!(
        String::from_utf8_lossy(&bare).contains("code = \"demo\""),
        "{}",
        String::from_utf8_lossy(&bare)
    );
}

#[test]
fn config_show_json_wraps_the_merged_table() {
    let dir = tempdir_with_config("[project]\ncode = \"demo\"\n");

    let text = support::stdout(dir.path(), &["config", "show", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();

    assert!(
        value["$schema"]
            .as_str()
            .unwrap_or_default()
            .ends_with("/config-show/13.schema.json"),
        "{value}"
    );
    assert_eq!(value["config"]["project"]["code"], "demo");
}

#[test]
fn config_show_outside_a_project_fails_naming_the_reason() {
    let dir = tempdir();

    let stderr = support::failed(dir.path(), &["config"], "the run must fail");
    assert!(
        stderr.contains("no .mindtape/ directory here or above"),
        "{stderr}"
    );
}

#[test]
fn malformed_config_toml_fails_show_with_context() {
    let dir = tempdir_with_config("[project\nbroken toml");

    let stderr = support::failed(dir.path(), &["config", "show"], "the run must fail");
    assert!(stderr.contains("config.toml"), "{stderr}");
}

#[test]
fn malformed_config_toml_fails_origin_with_context() {
    let dir = tempdir_with_config("[project\nbroken toml");

    let stderr = support::failed(
        dir.path(),
        &["config", "show", "--origin"],
        "the run must fail",
    );
    assert!(stderr.contains("config.toml"), "{stderr}");
}

/// A rule that sets no `severity` still reports at a level, and the collected
/// view cannot say which: no layer set the key. `--resolved` prints the level
/// `mt` applies.
#[test]
fn config_show_resolved_prints_the_level_a_rule_reports_at() {
    let dir = tempdir_with_config(
        "[[tasks.rules]]\nname = \"no-full-stop\"\nassert = 'not title.contains(regex(\"\\\\.$\"))'\n",
    );

    let collected = support::stdout(dir.path(), &["config", "show"]);
    assert_eq!(collected.matches("\nseverity = ").count(), 0, "{collected}");

    let resolved = support::stdout(dir.path(), &["config", "show", "--resolved"]);
    assert_eq!(resolved.matches("\nseverity = ").count(), 1, "{resolved}");
}

/// `--resolved` checks the merged document against the config schema first.
/// An unknown key fails at its line, with the nearest known key. The collected
/// view keeps printing what the layers declare, an unknown key included.
#[test]
fn config_show_resolved_refuses_an_unknown_key() {
    let dir = tempdir_with_config("[taskz]\nroots = [\"tasks\"]\n");

    assert!(
        support::stdout(dir.path(), &["config", "show"]).contains("[taskz]"),
        "the collected view keeps printing the key"
    );

    let stderr = support::refusal(dir.path(), &["config", "show", "--resolved"]);
    assert_eq!(
        stderr,
        "error: .mindtape/config.toml:1: unknown key: `taskz`\nhint: did you mean tasks?\n"
    );
}

/// Two unknown keys at different lines each print their own place, even when
/// the merged table lists the later key first.
#[test]
fn config_show_resolved_locates_every_unknown_key() {
    let dir = tempdir_with_config(
        "[project]\ncode = \"demo\"\n\n[x]\nvalue = 1\n\n[taskz]\nroots = [\"tasks\"]\n",
    );

    let collected = support::stdout(dir.path(), &["config", "show"]);
    assert!(collected.contains("[taskz]"), "{collected}");

    let (_, stderr) = support::refusal_parts(dir.path(), &["config", "show", "--resolved"]);
    assert_eq!(
        stderr,
        "error: .mindtape/config.toml:7: unknown key: `taskz`\n\
         hint: did you mean tasks?\n\
         error: .mindtape/config.toml:4: unknown key: `x`\n\
         hint: the config schema has no `x`; declare a dictionary as `[dicts.x]`\n"
    );
}

#[test]
fn config_show_resolved_json_mirrors_the_toml() {
    let dir = tempdir_with_config(
        "[project]\ncode = \"demo\"\n\n\
         [tasks.fields.x-points]\ntype = { type = \"array\", items = \"number\" }\n",
    );

    let text = support::stdout(dir.path(), &["config", "show", "--resolved", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();

    support::assert_schema_at(&value, "config-show", 13);
    assert_eq!(value["config"]["project"]["code"], "demo");
    assert_eq!(value["config"]["format"]["enabled"], true);
    assert_eq!(
        value["config"]["tasks"]["estimate"]["units"],
        serde_json::json!([]),
        "a section no layer set still prints its defaults: {value}"
    );
    assert_eq!(
        value["config"]["tasks"]["fields"]["x-points"]["type"],
        serde_json::json!({"type": "array", "items": {"type": "number"}}),
        "a declared type prints the JSON Schema it stands for: {value}"
    );
}

/// A project built from the resolved output reproduces it byte for byte,
/// which is what "resolves to itself" means for this view.
#[test]
fn config_show_resolved_output_round_trips_as_a_config() {
    let dir = tempdir_with_config(
        "[project]\ncode = \"demo\"\n\n\
         [[tasks.rules]]\nname = \"no-full-stop\"\nassert = 'not title.contains(regex(\"\\\\.$\"))'\n\n\
         [ls]\nhyperlinks = \"never\"\n",
    );

    let first = support::stdout(dir.path(), &["config", "show", "--resolved"]);
    let rebuilt = tempdir_with_config(&first);
    let second = support::stdout(rebuilt.path(), &["config", "show", "--resolved"]);

    assert_eq!(first, second);
}

/// A field's `enum` sourced from a dictionary keeps the reference on `enum`
/// and prints the expanded values on `values`, in both views.
#[test]
fn config_show_resolved_prints_a_dictionary_reference_beside_its_values() {
    let dir = tempdir_with_config(
        "[dicts.actors]\nvalues = [\"agent\", \"max\"]\n\n\
         [tasks.fields.x-assignee]\ntype = { type = \"string\", enum = [\"@dicts.actors\"] }\n",
    );

    let text = support::stdout(dir.path(), &["config", "show", "--resolved"]);
    assert!(text.contains("enum = [\"@dicts.actors\"]"), "{text}");
    assert!(text.contains("values = [\"agent\", \"max\"]"), "{text}");

    let json = support::stdout(dir.path(), &["config", "show", "--resolved", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        value["config"]["tasks"]["fields"]["x-assignee"]["type"],
        serde_json::json!({
            "type": "string",
            "enum": ["@dicts.actors"],
            "values": ["agent", "max"],
        }),
        "{value}"
    );
}

/// A project built from the resolved output of a dictionary reference
/// reproduces it byte for byte.
#[test]
fn a_dictionary_reference_resolves_to_itself() {
    let dir = tempdir_with_config(
        "[dicts.actors]\nvalues = [\"agent\", \"max\"]\n\n\
         [tasks.fields.x-assignee]\ntype = { type = \"string\", enum = [\"@dicts.actors\"] }\n",
    );

    let first = support::stdout(dir.path(), &["config", "show", "--resolved"]);
    let rebuilt = tempdir_with_config(&first);
    let second = support::stdout(rebuilt.path(), &["config", "show", "--resolved"]);
    assert_eq!(first, second);
}

/// `values` is the resolved view's expanded list, not another spelling for
/// `enum` that silently wins over the list beside it.
#[test]
fn an_authored_values_key_is_refused() {
    let dir = tempdir_with_config(
        "[tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"bug\"], values = [\"feat\"] }\n",
    );

    let stderr = support::failed(
        dir.path(),
        &["config", "show", "--resolved"],
        "an authored values key must be refused",
    );
    assert!(stderr.contains("`values` is the expanded list"), "{stderr}");
}

/// `mt` refuses a bare `@<name>` entry with the canonical spelling as the next
/// step.
#[test]
fn a_bare_dictionary_reference_is_refused() {
    let dir = tempdir_with_config(
        "[dicts.actors]\nvalues = [\"agent\"]\n\n\
         [tasks.fields.x-assignee]\ntype = { type = \"string\", enum = [\"@actors\"] }\n",
    );

    let stderr = support::failed(
        dir.path(),
        &["config", "show", "--resolved"],
        "the bare spelling must be refused",
    );
    assert!(
        stderr.contains("'@actors' is not a dictionary reference"),
        "{stderr}"
    );
    assert!(stderr.contains("hint: write `@dicts.actors`"), "{stderr}");
}

#[test]
fn config_show_resolved_conflicts_with_origin_and_defaults() {
    let dir = tempdir_with_config("[project]\ncode = \"demo\"\n");

    for other in ["--origin", "--defaults"] {
        let stderr = support::failed(
            dir.path(),
            &["config", "show", "--resolved", other],
            "the run must fail",
        );
        assert!(stderr.contains("cannot be used with"), "{other}: {stderr}");
    }
}
