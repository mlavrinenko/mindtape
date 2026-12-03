//! A directory pack is an `extends` path naming a directory, which reads its
//! `pack.toml`, and the pack's `templates/` joins `templates.dirs` after the
//! merge. The shared `layer` fixture stays in the parent test module, and
//! `super::tests` reaches it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

use super::merge_layers_with_packs;
use super::tests::layer;
use crate::config::layers::{LayerSource, load_config_layered_from};
use crate::config::pack_registry::{PackOrigin, RuleOrigin};
use crate::config::packs_toml::read_array;
use crate::test_support::{tempdir_with_files, write_file};

const RULE: &str = "[[tasks.rules]]\nname = \"team-rule\"\nassert = 'x-kind == \"bug\"'\n";

/// A tempdir holding `files`, and its `project` folder, created.
fn tree(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempdir_with_files(files);
    let project = tmp.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    (tmp, project)
}

/// The merge of one project layer at `project` with `text` as its config.
fn merge_project(
    project: &Path,
    text: &str,
) -> Result<super::PackMerge, crate::config::ConfigError> {
    let source = LayerSource::Project(project.join(".mindtape").join("config.toml"));
    merge_layers_with_packs(&[layer(source, text)], project, None)
}

/// The merge of one project layer at `project`, extending `./.mindtape/config.d`
/// and carrying `own` as its keys.
fn merge_config_dir(
    project: &Path,
    own: &str,
) -> Result<super::PackMerge, crate::config::ConfigError> {
    merge_project(
        project,
        &format!("extends = [\"./.mindtape/config.d\"]\n\n{own}"),
    )
}

/// How many task rules `extends = [{entry}]` reads from `files` in a project.
fn rules_read(files: &[(&str, &str)], entry: &str) -> usize {
    let (_tmp, project) = tree(files);
    let merged = merge_project(&project, &format!("extends = [{entry}]\n")).unwrap();
    read_array(&merged.table, &["tasks", "rules"]).len()
}

#[test]
fn an_extends_path_naming_a_directory_reads_its_pack_toml() {
    let (_tmp, project) = tree(&[("project/team/pack.toml", RULE)]);

    let merged = merge_project(&project, "extends = [\"./team\"]\n").unwrap();

    assert_eq!(
        merged.rule_origins[0].origin,
        RuleOrigin::Pack(PackOrigin::Dir(project.join("team"))),
    );
}

#[test]
fn a_directory_pack_may_sit_outside_the_project() {
    let files = [("shared/team/pack.toml", RULE)];

    assert_eq!(rules_read(&files, "\"../shared/team/\""), 1);
}

#[test]
fn a_directory_with_no_pack_toml_and_no_chunk_is_refused_by_name() {
    let (_tmp, project) = tree(&[]);
    std::fs::create_dir_all(project.join("team")).unwrap();

    let err = merge_project(&project, "extends = [\"./team\"]\n").unwrap_err();

    assert_eq!(
        err.to_string(),
        format!(
            "invalid config: extends: pack directory holds no packs: '{}'",
            project.join("team").display()
        )
    );
}

#[test]
fn a_toml_file_beside_a_same_named_directory_is_ambiguous() {
    let (_tmp, project) = tree(&[
        ("project/team/pack.toml", RULE),
        ("project/team.toml", RULE),
    ]);

    let err = merge_project(&project, "extends = [\"./team\"]\n").unwrap_err();

    let rendered = err.to_string();
    assert!(rendered.contains("ambiguous"), "{rendered}");
    assert!(rendered.contains(&project.join("team").display().to_string()));
    assert!(rendered.contains(&project.join("team.toml").display().to_string()));
}

#[test]
fn a_chunk_folder_beside_a_same_named_toml_is_ambiguous() {
    let (_tmp, project) = tree(&[("project/team/a.toml", RULE), ("project/team.toml", RULE)]);

    let err = merge_project(&project, "extends = [\"./team\"]\n").unwrap_err();

    let rendered = err.to_string();
    assert!(rendered.contains("ambiguous"), "{rendered}");
    assert!(rendered.contains(&project.join("team").display().to_string()));
    assert!(rendered.contains(&project.join("team.toml").display().to_string()));
}

#[test]
fn naming_the_toml_file_beside_a_directory_is_not_ambiguous() {
    let files = [("project/team/pack.toml", ""), ("project/team.toml", RULE)];

    assert_eq!(rules_read(&files, "\"./team.toml\""), 1);
}

#[test]
fn a_directory_packs_templates_follow_the_projects_own_dirs() {
    let (_tmp, project) = tree(&[
        ("project/team/pack.toml", ""),
        ("project/team/templates/feat.typ", ""),
    ]);

    let merged = merge_project(
        &project,
        "extends = [\"./team\"]\n\n[templates]\ndirs = [\"mine\"]\n",
    )
    .unwrap();

    let team = project.join("team").join("templates");
    assert_eq!(
        merged.table["templates"]["dirs"],
        toml::Value::Array(vec!["mine".into(), team.to_string_lossy().as_ref().into()])
    );
}

#[test]
fn only_a_directory_pack_with_a_templates_folder_adds_a_dir() {
    let (_tmp, project) = tree(&[
        ("project/bare/pack.toml", ""),
        ("project/team.toml", RULE),
        ("project/templates/feat.typ", ""),
    ]);

    let merged = merge_project(
        &project,
        "extends = [\"./bare\", \"./team.toml\", \"mindtape:tasks\"]\n",
    )
    .unwrap();

    assert!(
        merged.table.get("templates").is_none(),
        "{:?}",
        merged.table
    );
}

/// The template dirs a project under `home` loads to, `files` written under
/// `home` and `ancestor` and `own` the `extends` of `home`'s `defaults.toml`
/// and the project's `config.toml`.
fn load_dirs(files: &[(&str, &str)], ancestor: &str, own: &str) -> Vec<String> {
    let tmp = tempdir_with_files(files);
    let home = tmp.path().to_path_buf();
    let project = home.join("project");
    write_file(
        &home,
        ".mindtape/defaults.toml",
        format!("extends = [{ancestor}]\n"),
    );
    write_file(
        &project,
        ".mindtape/config.toml",
        format!("extends = [{own}]\n"),
    );
    let (config, _sources, _origins) =
        load_config_layered_from(&project, Some(&home), None).unwrap();
    config.templates.dirs
}

/// Two directory packs, `a` and `b`, each carrying `x.typ`, beside the project.
const AB: [(&str, &str); 4] = [
    ("a/pack.toml", ""),
    ("a/templates/x.typ", ""),
    ("b/pack.toml", ""),
    ("b/templates/x.typ", ""),
];

/// The folder that holds each of `dirs`, the project's own
/// `.mindtape/templates` showing as `.mindtape`.
fn names(dirs: &[String]) -> Vec<&str> {
    (dirs.iter())
        .map(|dir| {
            let folder = Path::new(dir.as_str()).parent();
            (folder.and_then(Path::file_name))
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or(dir)
        })
        .collect()
}

/// The template dirs of `AB` as folder names, for the layers' `extends`.
fn order(ancestor: &str, own: &str) -> Vec<String> {
    let dirs = load_dirs(&AB, ancestor, own);
    names(&dirs).into_iter().map(str::to_owned).collect()
}

#[test]
fn the_pack_listed_last_comes_first_and_the_later_layers_before_the_earlier() {
    assert_eq!(order("", "\"../a\", \"../b\""), [".mindtape", "b", "a"]);
    assert_eq!(order("\"./a\"", "\"../b\""), [".mindtape", "b", "a"]);
}

#[test]
fn a_directory_pack_two_layers_extend_adds_its_templates_once_at_its_latest_place() {
    assert_eq!(
        order("\"./a\", \"./b\"", "\"../a\""),
        [".mindtape", "a", "b"]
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
    let (_tmp, project) = tree(&files);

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
    let (_tmp, project) = tree(&files);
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
    let (_tmp, project) = tree(&files);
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
    let (_tmp, project) = tree(&files);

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
    let (_tmp, project) = tree(&files);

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
    let (_tmp, project) = tree(&[]);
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
    let (_tmp, project) = tree(&files);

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
    let (_tmp, project) = tree(&files);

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
    let (_tmp, project) = tree(&files);

    let merged = merge_config_dir(&project, "").unwrap();

    assert!(
        merged.table.get("templates").is_none(),
        "{:?}",
        merged.table
    );
}
