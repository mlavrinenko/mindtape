#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::PathBuf;

use super::{LayerSource, build_config, discover_layers_with_xdg, merged_config_table};
use crate::config::field_literal::FieldLiteral;
use crate::config::parse_config;
use crate::test_support::home_and_project;
use crate::test_support::tempdir;
use crate::test_support::write_ancestor_defaults;
use crate::test_support::write_file;
use crate::test_support::write_project_config;

// The pure precedence-folding tests that used to live here now exercise
// `crate::config::packs::merge_layers_with_packs_using` instead — see
// `config/packs_tests.rs` — since that function (not this module) now owns
// the actual fold `load_config_layered` runs.

// --- discover_layers: filesystem walk-up + XDG + project, ordering ---

#[test]
fn discover_layers_orders_farthest_ancestor_first_and_respects_home_boundary() {
    let tmp = tempdir();
    let above_home = tmp.path().join("above-home");
    let home = tmp.path().join("home");
    let parent = home.join("parent");
    let project = parent.join("project");

    // Above $HOME: must NOT be read.
    std::fs::create_dir_all(above_home.join(".mindtape")).unwrap();
    std::fs::write(
        above_home.join(".mindtape").join("defaults.toml"),
        "[marker]\nwhich = \"above-home\"\n",
    )
    .unwrap();

    // At $HOME itself: inclusive boundary, must be read (farthest).
    write_ancestor_defaults(&home, "[marker]\nwhich = \"home\"\n");

    // An intermediate ancestor between $HOME and the project.
    std::fs::create_dir_all(parent.join(".mindtape")).unwrap();
    std::fs::write(
        parent.join(".mindtape").join("defaults.toml"),
        "[marker]\nwhich = \"parent\"\n",
    )
    .unwrap();

    // The project itself: both a defaults.toml (nearest Dir layer) and a
    // config.toml (the highest-precedence Project layer).
    std::fs::create_dir_all(project.join(".mindtape")).unwrap();
    std::fs::write(
        project.join(".mindtape").join("defaults.toml"),
        "[marker]\nwhich = \"project-defaults\"\n",
    )
    .unwrap();
    write_project_config(&project, "[marker]\nwhich = \"project-config\"\n");

    let layers = discover_layers_with_xdg(&project, Some(&home), None);

    // Embedded, then the three Dir layers farthest-to-nearest, then Project.
    // No Xdg layer (none injected) and nothing from above $HOME.
    assert_eq!(layers.len(), 5);
    assert_eq!(layers[0].source, LayerSource::Embedded);

    let which = |idx: usize| -> String {
        let doc: toml::Table = toml::from_str(&layers[idx].text).unwrap();
        doc["marker"]["which"].as_str().unwrap().to_owned()
    };
    assert_eq!(which(1), "home");
    assert_eq!(which(2), "parent");
    assert_eq!(which(3), "project-defaults");
    assert_eq!(which(4), "project-config");

    assert!(matches!(layers[1].source, LayerSource::Dir(_)));
    assert!(matches!(layers[2].source, LayerSource::Dir(_)));
    assert!(matches!(layers[3].source, LayerSource::Dir(_)));
    assert!(matches!(layers[4].source, LayerSource::Project(_)));

    // Sanity: the "above home" text never appears anywhere in the layer set.
    assert!(
        layers
            .iter()
            .all(|layer| !layer.text.contains("above-home"))
    );
}

#[test]
fn discover_layers_missing_xdg_and_missing_dir_defaults_are_skipped_silently() {
    let (tmp, home, project) = home_and_project();

    // No `.mindtape` anywhere, and an XDG dir that itself has no
    // `mindtape/defaults.toml` inside it.
    let xdg = tmp.path().join("xdg-config");
    std::fs::create_dir_all(&xdg).unwrap();

    let layers = discover_layers_with_xdg(&project, Some(&home), Some(&xdg));
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].source, LayerSource::Embedded);
}

#[test]
fn discover_layers_missing_xdg_dir_entirely_is_skipped_silently() {
    let (_tmp, home, project) = home_and_project();

    let layers = discover_layers_with_xdg(&project, Some(&home), None);
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].source, LayerSource::Embedded);
}

#[test]
fn discover_layers_reads_xdg_defaults_when_present() {
    let (tmp, home, project) = home_and_project();

    let xdg = tmp.path().join("xdg-config");
    std::fs::create_dir_all(xdg.join("mindtape")).unwrap();
    std::fs::write(xdg.join("mindtape").join("defaults.toml"), "[a]\nx = 9\n").unwrap();

    let layers = discover_layers_with_xdg(&project, Some(&home), Some(&xdg));
    assert_eq!(layers.len(), 2);
    assert!(matches!(layers[1].source, LayerSource::Xdg(_)));
}

#[cfg(unix)]
#[test]
fn dir_layers_dedupes_via_canonicalized_symlinked_home() {
    let tmp = tempdir();
    let home_real = tmp.path().join("home-real");
    let project = home_real.join("project");
    std::fs::create_dir_all(home_real.join(".mindtape")).unwrap();
    std::fs::write(
        home_real.join(".mindtape").join("defaults.toml"),
        "[a]\nx = 1\n",
    )
    .unwrap();
    std::fs::create_dir_all(&project).unwrap();

    let home_link = tmp.path().join("home-link");
    std::os::unix::fs::symlink(&home_real, &home_link).unwrap();

    let layers = discover_layers_with_xdg(&project, Some(&home_link), None);
    // Exactly one Dir layer (the home-real defaults.toml), not duplicated by
    // the symlink alias, and the walk stopped there rather than continuing.
    let dir_layers: Vec<_> = layers
        .iter()
        .filter(|layer| matches!(layer.source, LayerSource::Dir(_)))
        .collect();
    assert_eq!(dir_layers.len(), 1);
}

// --- full assembly: identical to parse_config("") with nothing on disk ---

/// Asserted through the injected seam, never through `load_config`. That entry
/// point reads the real `dirs::config_dir()`. The same assertion made against
/// it passes or fails on whether the developer happens to keep a
/// `~/.config/mindtape/defaults.toml`. That file is a supported layer, so the
/// failure would be the test's, not the loader's. A twin of this test did go
/// through `load_config` and started failing the moment one appeared.
#[test]
fn no_files_anywhere_matches_parse_config_empty() {
    let (_tmp, home, project) = home_and_project();

    let layers = discover_layers_with_xdg(&project, Some(&home), None);
    let (config, _rule_origins) = build_config(&layers, &project, None).unwrap();
    let expected = parse_config("").unwrap();
    assert_eq!(config, expected);
}

#[test]
fn merged_config_table_returns_content_from_project_layer() {
    let tmp = tempdir();
    let project = tmp.path().join("project");
    std::fs::create_dir_all(project.join(".mindtape")).unwrap();
    write_project_config(&project, "[mct_marker]\nfound = true\n");

    let table = merged_config_table(&project).unwrap();
    assert!(
        table
            .get("mct_marker")
            .and_then(|t| t.get("found"))
            .and_then(toml::Value::as_bool)
            == Some(true)
    );
}

/// A fresh home and project whose `.mindtape/config.toml` holds `config`.
pub(super) fn project_with_config(
    config: &str,
) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let (tmp, home, project) = home_and_project();
    std::fs::create_dir_all(project.join(".mindtape")).unwrap();
    std::fs::write(project.join(".mindtape").join("config.toml"), config).unwrap();
    (tmp, home, project)
}

/// The config a layered load builds from a project whose config file holds
/// `config`.
fn loaded(config: &str) -> crate::config::Config {
    let (_tmp, home, project) = project_with_config(config);
    let (config, _sources, _rule_origins) =
        super::load_config_layered_from(&project, Some(&home), None).unwrap();
    config
}

// --- `[dicts]`: the root-relative half, which only the layered load can see ---

/// A `[dicts.<name>] path` resolves against the project root. A real layered
/// load finds the file, and `parse_config` does not, having no root to resolve
/// against.
#[test]
fn a_dict_path_resolves_against_the_project_root() {
    let (_tmp, home, project) = project_with_config("[dicts.verbs]\npath = \"dicts/verbs.txt\"\n");
    std::fs::create_dir_all(project.join("dicts")).unwrap();
    std::fs::write(project.join("dicts").join("verbs.txt"), "# head\nadd\n").unwrap();

    let (config, _sources, _rule_origins) =
        super::load_config_layered_from(&project, Some(&home), None).unwrap();
    let dicts = crate::config::compile_dicts(&config.dicts, &project).unwrap();
    assert!(dicts.contains("verbs", "Add"));
}

/// An unreadable `path` fails the load itself, once, with a config error that
/// specifies the dict, rather than once per task that reads it.
#[test]
fn an_unreadable_dict_path_fails_the_load() {
    let (_tmp, home, project) =
        project_with_config("[dicts.verbs]\npath = \"dicts/missing.txt\"\n");

    let err = super::load_config_layered_from(&project, Some(&home), None).unwrap_err();
    let rendered = err.to_string();
    assert!(rendered.contains("dicts.verbs.path"), "{rendered}");
    assert!(rendered.contains("missing.txt"), "{rendered}");
}

// --- `@dicts.<name>` references in `[tasks.tags] allowed` / `[tasks.fields.<name>]
// values` ---

/// A `@dicts.<name>` entry expands to that dictionary's entries, in the dictionary's
/// own (alphabetical) order rather than declaration order, so a downstream
/// reader of `tasks.tags.allowed` never sees the sigil.
#[test]
fn a_dict_ref_in_tags_allowed_expands_to_the_dict_s_entries() {
    let config = loaded(
        "[dicts.areas]\nvalues = [\"frontend\", \"backend\"]\n\n\
         [tasks.tags]\nallowed = [\"@dicts.areas\", \"swept\"]\n",
    );
    assert_eq!(config.tasks.tags.allowed, ["backend", "frontend", "swept"]);
}

/// The same expansion applies to `[tasks.fields.<name>] type`'s `enum`.
#[test]
fn a_dict_ref_in_field_enum_expands_to_the_dict_s_entries() {
    let config = loaded(
        "[dicts.kinds]\nvalues = [\"chore\", \"bug\"]\n\n\
         [tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"@dicts.kinds\"] }\n",
    );
    assert_eq!(
        config.tasks.fields["x-kind"]
            .ty
            .ty()
            .constraints()
            .enum_literals(),
        [
            FieldLiteral::Str("bug".into()),
            FieldLiteral::Str("chore".into())
        ]
    );
}

/// A list may mix literal entries and `@dicts.<name>` references. The result is their
/// union in declaration order, deduplicated (first occurrence wins). The literal
/// `"backend"` here is already contributed by `@dicts.areas`.
#[test]
fn a_mixed_list_unions_literals_and_dict_refs_in_order_deduped() {
    let config = loaded(
        "[dicts.areas]\nvalues = [\"frontend\", \"backend\"]\n\n\
         [tasks.tags]\nallowed = [\"swept\", \"@dicts.areas\", \"backend\"]\n",
    );
    assert_eq!(config.tasks.tags.allowed, ["swept", "backend", "frontend"]);
}

/// An unknown `@dicts.<name>` reference fails the load, naming the offending list
/// and offering a nearest-match suggestion, the same treatment an unknown
/// `include` target gets.
#[test]
fn an_unknown_dict_ref_fails_the_load_with_a_suggestion() {
    let (_tmp, home, project) = project_with_config(
        "[dicts.areas]\nvalues = [\"backend\"]\n\n\
         [tasks.tags]\nallowed = [\"@dicts.ares\"]\n",
    );

    let err = super::load_config_layered_from(&project, Some(&home), None).unwrap_err();
    let rendered = err.to_string();
    assert!(rendered.contains("tasks.tags.allowed"), "{rendered}");
    assert!(rendered.contains("unknown dict: 'ares'"), "{rendered}");
    assert!(
        matches!(&err, crate::config::ConfigError::Invalid { problems, .. }
            if problems[0].unknown.as_ref().and_then(|unknown| unknown.nearest.as_deref())
                == Some("areas")),
        "{err:?}"
    );
}

/// A literal entry that itself starts with `@` is never a plain string. The
/// sigil always means "dictionary reference", and an unresolvable one fails the
/// load exactly like a misspelled dict name. There is no escape.
#[test]
fn a_literal_at_prefixed_entry_with_no_matching_dict_fails_the_load() {
    let (_tmp, home, project) =
        project_with_config("[tasks.tags]\nallowed = [\"@dicts.urgent\"]\n");

    let err = super::load_config_layered_from(&project, Some(&home), None).unwrap_err();
    assert!(err.to_string().contains("unknown dict: 'urgent'"), "{err}");
}

// --- `[[tasks.rules]] check`: the root a rule resolves against ---

/// A `check` rule's Typst module comes from the project root the layered load
/// received, never from the process's current directory. `check.typ` exists
/// only inside the fixture project. A `RulesRoot` left unstamped when
/// `build_config` assembles the config turns the rule into a harvest error
/// instead of a pass. Pins the full-sweep survivor
/// `crates/mindtape/src/rules/mod.rs:103:9 replace RulesRoot::set with ()`.
#[test]
fn a_typst_check_rule_resolves_against_the_project_root() {
    let (_tmp, home, project) = home_and_project();
    write_file(&project, "check.typ", "#let ok(task) = ()\n");
    write_project_config(
        &project,
        "[tasks]\nroots = [\"tasks\"]\n\n\
         [[tasks.rules]]\ncheck = { typst = \"check.typ\", function = \"ok\" }\n",
    );

    let (config, _sources, _rule_origins) =
        super::load_config_layered_from(&project, Some(&home), None).unwrap();

    let task = crate::test_support::bare_task("task");
    let mut out = Vec::new();
    crate::rules::check_all(&[task], &config, &mut out);
    assert!(out.is_empty(), "{out:#?}");
}

// --- where a deserialization error points ---

/// Write `defaults` as `home`'s `.mindtape/defaults.toml` (when given) and
/// `project_config` as the project's config, then load and return the TOML
/// error the load failed with.
fn parse_failure(defaults: Option<&str>, project_config: &str) -> toml::de::Error {
    let (_tmp, home, project) = home_and_project();
    if let Some(defaults) = defaults {
        std::fs::create_dir_all(home.join(".mindtape")).unwrap();
        std::fs::write(home.join(".mindtape").join("defaults.toml"), defaults).unwrap();
    }
    std::fs::create_dir_all(project.join(".mindtape")).unwrap();
    write_project_config(&project, project_config);
    match super::load_config_layered_from(&project, Some(&home), None).unwrap_err() {
        crate::config::ConfigError::Parse(error)
        | crate::config::ConfigError::ParseIn { error, .. } => error,
        other => panic!("expected a parse error, got {other}"),
    }
}

/// An unknown table in the project's own config keeps its span. The error then
/// gives the line and column instead of only the field.
#[test]
fn an_unknown_table_in_the_project_config_keeps_its_span() {
    let error = parse_failure(None, "[tasks]\nroots = [\"tasks\"]\n[taks]\nx = 1\n");
    assert!(error.message().contains("unknown field `taks`"), "{error}");
    assert_eq!(error.span(), Some(27..31), "{error}");
}

/// An unknown table in an ancestor's `defaults.toml` keeps the span in that
/// file, and the error identifies the file (see `layers_tests_source.rs`).
#[test]
fn an_unknown_table_in_an_ancestor_defaults_keeps_its_span() {
    let error = parse_failure(Some("[taks]\nx = 1\n"), "[tasks]\nroots = [\"tasks\"]\n");
    assert!(error.message().contains("unknown field `taks`"), "{error}");
    assert_eq!(error.span(), Some(1..5), "{error}");
}

/// When the project config fails alone on a different message than the merged
/// document, its span would locate a different error. The loader then reports
/// the file that fails on the merged message.
#[test]
fn a_project_error_other_than_the_merged_one_is_not_borrowed() {
    let error = parse_failure(Some("[aaa]\nx = 1\n"), "\n\n[zzz]\nx = 1\n");
    assert!(error.message().contains("unknown field `aaa`"), "{error}");
    assert_eq!(error.span(), Some(1..4), "{error}");
}

// --- reserved roots and template dirs: working-tree loads only ---

/// The place an invalid-config error carries on its first problem.
fn place(err: crate::config::ConfigError) -> crate::config::ConfigPlace {
    let crate::config::ConfigError::Invalid { places, .. } = err else {
        panic!("expected an invalid config, got {err}");
    };
    places
        .into_iter()
        .next()
        .flatten()
        .unwrap_or_else(|| panic!("the error names no place"))
}

/// A reserved root in the project's own config fails the working-tree load,
/// naming the key and the layer that declared it.
#[test]
fn a_reserved_root_in_the_project_config_names_that_file() {
    let (_tmp, home, project) = project_with_config("[tasks]\nroots = [\".mindtape/templates\"]\n");

    let err = super::load_config_layered_from(&project, Some(&home), None).unwrap_err();
    let rendered = err.to_string();
    assert!(
        rendered.contains(
            "tasks.roots: `.mindtape/templates` is reserved for project metadata and templates"
        ),
        "{rendered}"
    );
    let config = crate::display_path(".mindtape/config.toml");
    assert!(
        rendered.contains(&format!("declared in {config}")),
        "{rendered}"
    );

    let place = place(err);
    assert_eq!(place.file, PathBuf::from(&config));
    assert_eq!(place.line, 2);
}

/// The loader charges a reserved root that an ancestor's `defaults.toml`
/// declares to that file, not to the project config beside it.
#[test]
fn a_reserved_root_in_an_ancestor_defaults_names_that_file() {
    let (_tmp, home, project) = home_and_project();
    write_ancestor_defaults(&home, "[tasks]\nroots = [\".mindtape/templates\"]\n");

    let err = super::load_config_layered_from(&project, Some(&home), None).unwrap_err();
    let rendered = err.to_string();
    assert!(rendered.contains("defaults.toml"), "{rendered}");
    assert!(
        rendered.contains("tasks.roots: `.mindtape/templates` is reserved"),
        "{rendered}"
    );

    let place = place(err);
    assert!(
        place.file.ends_with(".mindtape/defaults.toml"),
        "{:?}",
        place.file
    );
    assert_eq!(place.line, 2);
}

/// A template dir at the project root fails the load, naming the template key
/// and its declaring layer.
#[test]
fn a_reserved_template_dir_in_the_project_config_names_that_file() {
    let (_tmp, home, project) =
        project_with_config("[tasks]\nroots = [\"tasks\"]\n\n[templates]\ndirs = [\".\"]\n");

    let err = super::load_config_layered_from(&project, Some(&home), None).unwrap_err();
    let rendered = err.to_string();
    assert!(
        rendered.contains("templates.dirs: `.` is at or above the project root"),
        "{rendered}"
    );
    let config = crate::display_path(".mindtape/config.toml");
    assert!(
        rendered.contains(&format!("declared in {config}")),
        "{rendered}"
    );

    let place = place(err);
    assert_eq!(place.file, PathBuf::from(&config));
    assert_eq!(place.line, 5);
}

/// The loader assembles `mt config show`'s raw merged table before the typed
/// config, so a reserved root still appears in it as declared.
#[test]
fn the_raw_merged_table_keeps_a_reserved_root() {
    let (_tmp, home, project) = project_with_config("[tasks]\nroots = [\".mindtape/templates\"]\n");

    let layers = super::discover_layers_with_xdg(&project, Some(&home), None);
    let table = super::merge_doc(&layers, &project, None).unwrap().table;
    let roots = table
        .get("tasks")
        .and_then(|tasks| tasks.get("roots"))
        .and_then(toml::Value::as_array)
        .unwrap();
    assert_eq!(roots[0].as_str(), Some(".mindtape/templates"));
}
