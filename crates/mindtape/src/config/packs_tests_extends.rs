//! `extends` resolution: a layer's `extends` list, resolved against an
//! injected pack registry so a test never needs a real embedded pack. The
//! tests here exercise `source:pack` names, path entries, and the keys a pack
//! may not declare. Split out of `config/packs_tests.rs`, which was near the
//! linecop cap. The shared `layer` fixture lives in the parent test module,
//! and `super::tests` provides it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

use super::tests::layer;
use super::tests_merge::merge_packs;
use super::{merge_layers_with_packs, merge_layers_with_packs_using};
use crate::config::layers::LayerSource;
use crate::config::pack_registry::{PackOrigin, RuleOrigin};
use crate::config::packs_toml::read_array;
use crate::test_support::{tempdir, tempdir_with_files, write_file};

/// A tempdir holding `files`, and its `project` directory.
fn project_with(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempdir_with_files(files);
    let project = tmp.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    (tmp, project)
}

/// The merge of one project layer at `project`, extending `./.mindtape/config.d`
/// and carrying `own` as its keys.
fn merge_config_dir(
    project: &Path,
    own: &str,
) -> Result<super::PackMerge, crate::config::ConfigError> {
    let source = LayerSource::Project(project.join(".mindtape").join("config.toml"));
    let text = format!("extends = [\"./.mindtape/config.d\"]\n\n{own}");
    merge_layers_with_packs(&[layer(source, &text)], project, None)
}

/// The error `extends`-ing one pack, `name` holding `text`, from the
/// embedded layer gives.
fn extends_error(name: &str, text: &str) -> crate::config::ConfigError {
    merge_packs(&[(name, text)]).unwrap_err()
}

#[test]
fn extends_source_colon_pack_resolves_to_an_embedded_pack() {
    let registry: &[(&str, &str)] = &[(
        "test",
        "[[tasks.rules]]\nname = \"from-pack\"\nassert = 'x-kind == \"bug\"'\n",
    )];
    let root = tempdir();
    let layers = [layer(
        LayerSource::Embedded,
        "extends = [\"mindtape:test\"]\n",
    )];

    let merged = merge_layers_with_packs_using(&layers, root.path(), registry).unwrap();
    let rules = read_array(&merged.table, &["tasks", "rules"]);
    assert_eq!(
        rules[0].get("name").and_then(toml::Value::as_str),
        Some("from-pack")
    );
    match &merged.rule_origins[0].origin {
        RuleOrigin::Pack(PackOrigin::Embedded(name)) => assert_eq!(name, "mindtape:test"),
        other => panic!("expected a pack origin, got {other:?}"),
    }
}

#[test]
fn extends_unknown_pack_lists_what_the_source_holds() {
    let registry: &[(&str, &str)] = &[("test", "")];
    let root = tempdir();
    let layers = [layer(
        LayerSource::Embedded,
        "extends = [\"mindtape:nope\"]\n",
    )];

    let err = merge_layers_with_packs_using(&layers, root.path(), registry).unwrap_err();
    let rendered = err.to_string();
    assert!(rendered.contains("mindtape:nope"), "{rendered}");
    assert_eq!(unknown(&err).names, ["mindtape:test"]);
}

/// The unknown name the first problem of `err` carries.
fn unknown(err: &crate::config::ConfigError) -> &crate::suggest::Unknown {
    let crate::config::ConfigError::Invalid { problems, .. } = err else {
        panic!("expected an invalid config, got {err:?}");
    };
    problems[0]
        .unknown
        .as_ref()
        .unwrap_or_else(|| panic!("expected an unknown name, got {err:?}"))
}

/// The real registry, not an injected one: `mindtape:tasks` is the pack the
/// binary embeds. `mt` refuses the old `mindtape-tasks` name and suggests the
/// new one.
fn real_registry_error(entry: &str) -> crate::config::ConfigError {
    let root = tempdir();
    let layers = [layer(
        LayerSource::Embedded,
        &format!("extends = [\"{entry}\"]\n"),
    )];
    merge_layers_with_packs(&layers, root.path(), None).unwrap_err()
}

#[test]
fn mindtape_tasks_resolves_from_the_real_registry() {
    let root = tempdir();
    let layers = [layer(
        LayerSource::Embedded,
        "extends = [\"mindtape:tasks\"]\n",
    )];

    let merged = merge_layers_with_packs(&layers, root.path(), None).unwrap();
    assert!(!merged.rule_origins.is_empty());
    match &merged.rule_origins[0].origin {
        RuleOrigin::Pack(PackOrigin::Embedded(name)) => assert_eq!(name, "mindtape:tasks"),
        other => panic!("expected a pack origin, got {other:?}"),
    }
}

#[test]
fn the_old_mindtape_tasks_name_is_refused_with_the_new_one_suggested() {
    let err = real_registry_error("mindtape-tasks");

    assert!(err.to_string().contains("unknown pack"), "{err}");
    assert_eq!(unknown(&err).nearest.as_deref(), Some("mindtape:tasks"));
}

#[test]
fn an_unknown_pack_in_the_mindtape_source_lists_what_it_holds() {
    let err = real_registry_error("mindtape:nope");

    assert!(err.to_string().contains("mindtape:nope"), "{err}");
    assert!(unknown(&err).names.contains(&"mindtape:tasks".to_owned()));
}

#[test]
fn an_undeclared_source_is_refused_with_the_known_sources_listed() {
    let err = real_registry_error("acme:commits");

    assert!(err.to_string().contains("unknown pack source"), "{err}");
    assert!(err.to_string().contains("acme"), "{err}");
    assert_eq!(unknown(&err).names, ["mindtape"]);
}

#[test]
fn extends_a_path_with_no_file_there_is_a_config_error() {
    let root = tempdir();
    let layers = [layer(
        LayerSource::Embedded,
        "extends = [\"nested/missing-pack.toml\"]\n",
    )];

    let err = merge_layers_with_packs_using(&layers, root.path(), &[]).unwrap_err();
    assert!(err.to_string().contains("missing-pack.toml"), "{err}");
}

#[test]
fn a_filename_with_no_separator_is_an_unknown_pack_not_a_missing_file() {
    // No path separator and no `<source>:` part, so this is no path: it fails
    // as an unknown pack, never as a missing file, though it looks like one.
    let root = tempdir();
    let layers = [layer(LayerSource::Embedded, "extends = [\"tasks.toml\"]\n")];

    let err = merge_layers_with_packs_using(&layers, root.path(), &[]).unwrap_err();
    let rendered = err.to_string();
    assert!(rendered.contains("unknown pack"), "{rendered}");
    assert!(!rendered.contains("not found"), "{rendered}");
}

#[test]
fn a_path_entry_in_the_project_layer_resolves_against_the_project_root() {
    let tmp = tempdir();
    let project = tmp.path().join("project");
    std::fs::create_dir_all(project.join(".mindtape")).unwrap();
    let shared = tmp.path().join("shared");
    std::fs::create_dir_all(&shared).unwrap();
    write_file(
        &shared,
        "team-pack.toml",
        "[[tasks.rules]]\nname = \"team-rule\"\nassert = 'x-kind == \"bug\"'\n",
    );

    let layers = [layer(
        LayerSource::Project(project.join(".mindtape").join("config.toml")),
        "extends = [\"../shared/team-pack.toml\"]\n",
    )];
    let merged = merge_layers_with_packs(&layers, &project, None).unwrap();
    let rules = read_array(&merged.table, &["tasks", "rules"]);
    assert_eq!(
        rules[0].get("name").and_then(toml::Value::as_str),
        Some("team-rule")
    );
}

#[test]
fn a_pack_declaring_extends_is_a_config_error() {
    let err = extends_error("nested", "extends = [\"mindtape:test\"]\n");
    let rendered = err.to_string();
    assert!(rendered.contains("mindtape:nested"), "{rendered}");
    assert!(rendered.contains("extends"), "{rendered}");
}

/// Each key a pack may not declare, and a pack declaring it.
const DENIED: [(&str, &str); 6] = [
    ("extends", "extends = []\n"),
    ("project.code", "[project]\ncode = \"x\"\n"),
    ("disable", "disable = []\n"),
    ("tasks.roots", "[tasks]\nroots = [\"elsewhere\"]\n"),
    ("templates.dirs", "[templates]\ndirs = [\"elsewhere\"]\n"),
    ("typst", "[typst]\n"),
];

#[test]
fn a_pack_declaring_a_denied_key_names_the_pack_and_the_key() {
    for (key, text) in DENIED {
        let err = extends_error("bad", text);
        assert_eq!(
            err.to_string(),
            format!("invalid config: extends: pack 'mindtape:bad' may not declare: '{key}'"),
            "{text}"
        );
    }
}

#[test]
fn a_pack_may_declare_a_sibling_of_a_denied_key() {
    let merged = merge_packs(&[(
        "test",
        "[tasks.priority]\nmax = 5\n\n[commits]\ntrailer = \"Fixes\"\n",
    )])
    .unwrap();
    assert_eq!(
        merged.table["tasks"]["priority"]["max"].as_integer(),
        Some(5)
    );
    assert_eq!(merged.table["commits"]["trailer"].as_str(), Some("Fixes"));
}

/// `[[commits.rules]]` merges by name like the task rule arrays. A layer's
/// same-named rule replaces a pack's rule in place, and `disable` drops
/// another.
#[test]
fn commit_rules_merge_by_name_across_packs() {
    let registry: &[(&str, &str)] = &[(
        "test",
        "[[commits.rules]]\nname = \"names-a-task\"\nassert = 'has(refs)'\n\n\
         [[commits.rules]]\nname = \"subject-set\"\nassert = 'has(subject)'\n",
    )];
    let root = tempdir();
    let layers = [layer(
        LayerSource::Embedded,
        "extends = [\"mindtape:test\"]\ndisable = [\"subject-set\"]\n\n\
         [[commits.rules]]\nname = \"names-a-task\"\nwhen = '!tasks_only'\nassert = 'has(refs)'\n",
    )];

    let merged = merge_layers_with_packs_using(&layers, root.path(), registry).unwrap();
    let rules = read_array(&merged.table, &["commits", "rules"]);
    assert_eq!(rules.len(), 1, "{rules:?}");
    assert_eq!(
        rules[0].get("when").and_then(toml::Value::as_str),
        Some("!tasks_only"),
        "the layer's same-named rule replaces the pack's"
    );
    let labels: Vec<&str> = merged
        .rule_origins
        .iter()
        .map(|entry| entry.label.as_str())
        .collect();
    assert_eq!(labels, ["commits.rules.names-a-task"]);
}

#[test]
fn a_syntax_error_in_an_embedded_pack_names_the_pack() {
    let err = extends_error("broken", "oops =\n");

    assert!(
        err.to_string()
            .starts_with("parse error in pack mindtape:broken: "),
        "{err}"
    );
}

#[test]
fn chunks_fold_in_bytewise_name_order_and_a_same_named_rule_resolves_there() {
    let files = [
        (
            "project/.mindtape/config.d/A.toml",
            "[[tasks.rules]]\nname = \"shared\"\nassert = 'status == \"wip\"'\nmessage = \"upper\"\n\n[[tasks.rules]]\nname = \"from-upper\"\nassert = 'status == \"wip\"'\n",
        ),
        (
            "project/.mindtape/config.d/a.toml",
            "[[tasks.rules]]\nname = \"shared\"\nassert = 'status == \"wip\"'\nmessage = \"lower\"\n",
        ),
        (
            "project/.mindtape/config.d/b.toml",
            "[[tasks.rules]]\nname = \"from-last\"\nassert = 'status == \"wip\"'\n",
        ),
    ];
    let (_tmp, project) = project_with(&files);

    let merged = merge_config_dir(&project, "").unwrap();

    let rules = read_array(&merged.table, &["tasks", "rules"]);
    let named: Vec<(&str, Option<&str>)> = rules
        .iter()
        .map(|rule| {
            (
                rule.get("name").and_then(toml::Value::as_str).unwrap(),
                rule.get("message").and_then(toml::Value::as_str),
            )
        })
        .collect();
    assert_eq!(
        named,
        [
            ("shared", Some("lower")),
            ("from-upper", None),
            ("from-last", None)
        ],
        "A.toml folds before a.toml, so its same-named rule loses"
    );
    assert_eq!(
        merged.rule_origins[0].origin,
        RuleOrigin::Pack(PackOrigin::Path(project.join(".mindtape/config.d/a.toml"))),
    );
}

#[test]
fn with_on_a_one_chunk_folder_is_refused_by_name() {
    let files = [(
        "project/.mindtape/config.d/only.toml",
        "[params]\nmax = 2\n",
    )];
    let (_tmp, project) = project_with(&files);
    let source = LayerSource::Project(project.join(".mindtape").join("config.toml"));
    let text = "extends = [{ pack = \"./.mindtape/config.d\", with = { max = 1 } }]\n";

    let err = merge_layers_with_packs(&[layer(source, text)], &project, None).unwrap_err();

    assert_eq!(
        err.to_string(),
        format!(
            "invalid config: extends: with needs a pack, and '{}' is a chunk directory",
            project.join(".mindtape/config.d").display()
        )
    );
}

#[test]
fn an_empty_with_table_on_a_chunk_folder_is_refused_by_name() {
    let files = [("project/.mindtape/config.d/only.toml", "")];
    let (_tmp, project) = project_with(&files);
    let source = LayerSource::Project(project.join(".mindtape").join("config.toml"));
    let text = "extends = [{ pack = \"./.mindtape/config.d\", with = {} }]\n";

    let err = merge_layers_with_packs(&[layer(source, text)], &project, None).unwrap_err();

    assert_eq!(
        err.to_string(),
        format!(
            "invalid config: extends: with needs a pack, and '{}' is a chunk directory",
            project.join(".mindtape/config.d").display()
        )
    );
}

#[test]
fn a_one_chunk_folder_loads_without_with() {
    let files = [(
        "project/.mindtape/config.d/only.toml",
        "[[tasks.rules]]\nname = \"only\"\nassert = 'status == \"wip\"'\n",
    )];
    let (_tmp, project) = project_with(&files);

    let merged = merge_config_dir(&project, "").unwrap();

    assert_eq!(read_array(&merged.table, &["tasks", "rules"]).len(), 1);
    assert_eq!(
        merged.rule_origins[0].origin,
        RuleOrigin::Pack(PackOrigin::Path(
            project.join(".mindtape/config.d/only.toml")
        )),
    );
}

#[test]
fn a_pack_toml_takes_the_folder_over() {
    let files = [
        (
            "project/.mindtape/config.d/pack.toml",
            "[[tasks.rules]]\nname = \"from-pack\"\nassert = 'status == \"wip\"'\n",
        ),
        (
            "project/.mindtape/config.d/chunk.toml",
            "[[tasks.rules]]\nname = \"from-chunk\"\nassert = 'status == \"wip\"'\n",
        ),
    ];
    let (_tmp, project) = project_with(&files);

    let merged = merge_config_dir(&project, "").unwrap();

    let rules = read_array(&merged.table, &["tasks", "rules"]);
    assert_eq!(rules.len(), 1);
    assert_eq!(
        rules[0].get("name").and_then(toml::Value::as_str),
        Some("from-pack")
    );
    assert_eq!(
        merged.rule_origins[0].origin,
        RuleOrigin::Pack(PackOrigin::Dir(project.join(".mindtape/config.d"))),
    );
}

#[test]
fn an_empty_chunk_folder_is_refused_by_name() {
    let (_tmp, project) = project_with(&[]);
    std::fs::create_dir_all(project.join(".mindtape/config.d")).unwrap();

    let err = merge_config_dir(&project, "").unwrap_err();

    assert_eq!(
        err.to_string(),
        format!(
            "invalid config: extends: pack directory holds no packs: '{}'",
            project.join(".mindtape/config.d").display()
        )
    );
}

#[test]
fn a_chunk_declaring_a_denied_key_errors_by_file() {
    let files = [("project/.mindtape/config.d/bad.toml", "extends = []\n")];
    let (_tmp, project) = project_with(&files);

    let err = merge_config_dir(&project, "").unwrap_err();

    let rendered = err.to_string();
    let bad = project.join(".mindtape/config.d/bad.toml");
    assert!(rendered.contains(&bad.display().to_string()), "{rendered}");
    assert!(rendered.contains("may not declare"), "{rendered}");
}

#[test]
fn two_chunks_setting_one_key_differently_conflict_unless_the_layer_settles_it() {
    let files = [
        (
            "project/.mindtape/config.d/a.toml",
            "[tasks.priority]\nframework = \"ice\"\n",
        ),
        (
            "project/.mindtape/config.d/b.toml",
            "[tasks.priority]\nframework = \"rice\"\n",
        ),
    ];
    let (_tmp, project) = project_with(&files);

    let err = merge_config_dir(&project, "").unwrap_err();
    let rendered = err.to_string();
    assert!(rendered.contains("set different values"), "{rendered}");
    for chunk in ["a.toml", "b.toml"] {
        let path = project.join(".mindtape/config.d").join(chunk);
        assert!(rendered.contains(&path.display().to_string()), "{rendered}");
    }

    let merged = merge_config_dir(&project, "[tasks.priority]\nframework = \"rice\"\n").unwrap();
    assert_eq!(
        merged.table["tasks"]["priority"]["framework"].as_str(),
        Some("rice")
    );
}

#[test]
fn a_chunk_folders_templates_do_not_join_template_dirs() {
    let files = [
        ("project/.mindtape/config.d/a.toml", ""),
        ("project/.mindtape/config.d/templates/feat.typ", ""),
    ];
    let (_tmp, project) = project_with(&files);

    let merged = merge_config_dir(&project, "").unwrap();

    assert!(
        merged.table.get("templates").is_none(),
        "{:?}",
        merged.table
    );
}

#[test]
fn a_syntax_error_in_a_global_layer_names_its_file() {
    let root = tempdir();
    let path = root
        .path()
        .join("cfg")
        .join("mindtape")
        .join("defaults.toml");
    let layers = [layer(LayerSource::Xdg(path.clone()), "oops =\n")];

    let err = merge_layers_with_packs_using(&layers, root.path(), &[]).unwrap_err();

    assert!(
        err.to_string()
            .starts_with(&format!("parse error in {}: ", path.display())),
        "{err}"
    );
}
