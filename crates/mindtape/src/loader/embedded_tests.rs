#![allow(clippy::unwrap_used)]

use std::path::Path;

use typst_harvest::{Harvest, HarvestError, HarvestWorld, harvest};

use super::{
    PRELUDE, PRELUDE_SNAPSHOTS, PRELUDE_SUPPORTED, PRELUDE_VERSION, prelude_snapshot,
    prelude_supports,
};
use crate::loader::first_task_marker;
use crate::loader::tests::first_task_title;
use crate::loader::unsupported_prelude_version;

/// The harvest of `main`, evaluated with `@local` packages read under
/// `package_root` and the embedded prelude behind them.
fn harvest_under(package_root: &Path, main: &str) -> Result<Harvest, HarvestError> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("t.typ"), main).unwrap();
    let world = HarvestWorld::with_root(&dir.path().join("t.typ"), dir.path()).unwrap();
    let world = crate::loader::pins::with_packages_at(world, &[], Some(package_root.to_path_buf()));
    harvest(&world.with_input("mindtape-declared", "[\"x-test\"]"))
}

/// The title of the one task `main` declares, under [`harvest_under`].
fn title_under(package_root: &Path, main: &str) -> Option<String> {
    let harvest = harvest_under(package_root, main).unwrap();
    first_task_title(&harvest.markers)
}

fn task_file(version: &str) -> String {
    format!(
        "#import \"@local/mindtape:{version}\": *\n\
         #show: task.with(title: \"Embedded\")\n"
    )
}

/// Every listed version must evaluate through the copy in the binary, with no
/// package directory to hold it. An old pin then stays loadable on a fresh
/// clone or a CI runner.
#[test]
fn every_supported_prelude_loads_where_no_package_directory_holds_it() {
    let empty = tempfile::tempdir().unwrap();
    for snapshot in PRELUDE_SNAPSHOTS {
        assert_eq!(
            title_under(empty.path(), &task_file(snapshot.version)),
            Some("Embedded".to_owned()),
            "version {} did not load",
            snapshot.version
        );
    }
}

#[test]
fn an_installed_prelude_wins_over_the_embedded_one() {
    let root = tempfile::tempdir().unwrap();
    let pkg = root.path().join("local/mindtape").join(PRELUDE_VERSION);
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(pkg.join("typst.toml"), super::prelude_manifest()).unwrap();
    let installed = PRELUDE.replacen("#let task(", "#let _installed = true\n#let task(", 1);
    assert_ne!(installed, PRELUDE, "the prelude no longer defines `task(`");
    std::fs::write(pkg.join("prelude.typ"), installed).unwrap();
    let main = format!(
        "#import \"@local/mindtape:{PRELUDE_VERSION}\": *\n\
         #show: task.with(title: if _installed {{ \"Installed\" }} else {{ \"\" }})\n"
    );
    assert_eq!(
        title_under(root.path(), &main),
        Some("Installed".to_owned())
    );
}

/// `PRELUDE_SUPPORTED` is the one list, the snapshots carry exactly those
/// versions, and the current version is the newest entry.
#[test]
fn the_supported_set_lists_every_snapshot_and_ends_at_the_current_version() {
    let snapshots: Vec<&str> = PRELUDE_SNAPSHOTS
        .iter()
        .map(|found| found.version)
        .collect();
    assert_eq!(snapshots, PRELUDE_SUPPORTED);
    assert_eq!(PRELUDE_SUPPORTED.last(), Some(&PRELUDE_VERSION));
    let highest = PRELUDE_SUPPORTED
        .iter()
        .map(|version| {
            version
                .parse::<typst::syntax::package::PackageVersion>()
                .unwrap()
        })
        .max()
        .unwrap();
    assert_eq!(highest.to_string(), PRELUDE_VERSION);
}

#[test]
fn the_supported_set_names_the_nine_versions_this_release_reads() {
    assert_eq!(
        PRELUDE_SUPPORTED,
        [
            "0.2.0", "0.3.0", "0.4.0", "0.5.0", "0.6.0", "0.7.0", "0.8.0", "0.9.0", "0.10.0"
        ]
    );
    assert!(prelude_supports("0.2.0"));
    assert!(prelude_supports("0.3.0"));
    assert!(prelude_supports("0.4.0"));
    assert!(prelude_supports("0.5.0"));
    assert!(prelude_supports("0.6.0"));
    assert!(prelude_supports("0.7.0"));
    assert!(prelude_supports("0.8.0"));
    assert!(prelude_supports("0.9.0"));
    assert!(!prelude_supports("0.1.0"));
    assert!(!prelude_supports("99.99.99"));
    assert!(!prelude_supports("0.4"));
}

/// An unsupported version is one stable, typed refusal the CLI can fold,
/// naming the version and the set, not Typst's own not-found wording.
#[test]
fn an_unsupported_prelude_names_the_version_and_the_supported_set() {
    let empty = tempfile::tempdir().unwrap();
    let error = harvest_under(empty.path(), &task_file("0.1.0")).unwrap_err();
    let message = error.to_string();
    assert_eq!(
        unsupported_prelude_version(&message),
        Some("0.1.0"),
        "{message}"
    );
    assert!(
        message.contains("0.2.0, 0.3.0, 0.4.0, 0.5.0, 0.6.0, 0.7.0, 0.8.0, 0.9.0"),
        "{message}"
    );
}

/// The gate runs before any package directory. A working `0.1.0` install
/// cannot make an unsupported version load.
#[test]
fn an_installed_unsupported_prelude_is_still_refused() {
    let root = tempfile::tempdir().unwrap();
    let pkg = root.path().join("local/mindtape/0.1.0");
    crate::test_support::write_package_version(&pkg, "0.1.0", PRELUDE);
    let error = harvest_under(root.path(), &task_file("0.1.0")).unwrap_err();
    assert_eq!(
        unsupported_prelude_version(&error.to_string()),
        Some("0.1.0"),
        "{error}"
    );
}

/// A published crate cannot reach `lib/`, so it carries a copy. Edit
/// `lib/prelude.typ`, then copy it to
/// `crates/mindtape/src/loader/preludes/<version>/prelude.typ` beside this
/// file.
#[test]
fn the_embedded_prelude_is_the_in_tree_prelude() {
    const IN_TREE: &str = include_str!("../../../../lib/prelude.typ");
    assert!(
        PRELUDE == IN_TREE,
        "crates/mindtape/src/loader/preludes/{PRELUDE_VERSION}/prelude.typ differs from \
         lib/prelude.typ; run `cp lib/prelude.typ \
         crates/mindtape/src/loader/preludes/{PRELUDE_VERSION}/prelude.typ`"
    );
}

/// Every snapshot must carry the core marker shape, not just a title: a
/// version that silently drops `status`, `estimate` or `links` would pass a
/// title-only fixture.
#[test]
fn every_supported_snapshot_carries_the_task_fields() {
    let empty = tempfile::tempdir().unwrap();
    for snapshot in PRELUDE_SNAPSHOTS {
        let source = format!(
            "#import \"@local/mindtape:{}\": *\n\
             #show: task.with(\n  title: \"Snapshot\",\n  status: wip(2026, 6, 14)[reproduced],\n  \
             estimate: (days: 2),\n  links: edge(\"depends-on\", \"other.typ\"),\n  \
             tags: (\"backend\",),\n  x-test: (ok: true),\n)\n",
            snapshot.version
        );
        let harvest = harvest_under(empty.path(), &source).unwrap();
        let marker = first_task_marker(&harvest.markers).unwrap();
        let task = crate::model::Task::from_marker(
            "snapshot".to_owned(),
            std::path::PathBuf::from("snapshot.typ"),
            marker,
        );
        assert_eq!(task.title, "Snapshot", "{}", snapshot.version);
        let status = task.status.as_ref().unwrap();
        assert_eq!(status.name, "wip", "{}", snapshot.version);
        assert_eq!(status.date.as_deref(), Some("2026-06-14"));
        assert_eq!(status.note.as_deref(), Some("reproduced"));
        assert_eq!(task.estimate.get("days").copied(), Some(2.0));
        let mut targets = task.link_targets("depends-on");
        assert_eq!(targets.next(), Some("other.typ"));
        assert_eq!(targets.next(), None);
        assert_eq!(task.tags.join(","), "backend");
        assert!(task.extras.contains_key("x-test"));
    }
}

/// The archived snapshot is immutable. A re-copy that changes a byte, even
/// with the same DSL, fails until support is deliberately dropped.
#[test]
fn the_archived_0_2_0_snapshot_is_immutable() {
    let snapshot = prelude_snapshot("0.2.0").unwrap();
    assert_eq!(snapshot_digest(snapshot.source), ARCHIVED_0_2_0_SHA256);
}

/// The checksum reads LF even where a checkout or an editor writes CRLF. The
/// same fixture then passes on Windows.
#[test]
fn the_archived_snapshot_checksum_normalizes_crlf() {
    let snapshot = prelude_snapshot("0.2.0").unwrap();
    let crlf = snapshot.source.replace('\n', "\r\n");
    assert_ne!(crlf, snapshot.source);
    assert_eq!(snapshot_digest(&crlf), ARCHIVED_0_2_0_SHA256);
}

const ARCHIVED_0_2_0_SHA256: &str =
    "e9bec1519fe6778cbfbdfb7d5897d616261661ecd529246faf4126b8050b7b10";

/// The current snapshot carries the helper a 0.6.0 task authors.
#[test]
fn the_current_snapshot_carries_the_ast_grep_helper() {
    assert!(
        PRELUDE.contains("#let ast_grep("),
        "0.9.0 must ship `ast_grep`"
    );
}

/// The shared prelude defines only `edge`. The six named link helpers are
/// project sugar, so a project that defines none does not get them.
#[test]
fn the_current_snapshot_ships_no_named_link_helpers() {
    for helper in [
        "#let depends-on(",
        "#let parent(",
        "#let recurred-from(",
        "#let supersedes(",
        "#let duplicates(",
        "#let related(",
    ] {
        assert!(!PRELUDE.contains(helper), "0.10.0 must not ship `{helper}`");
    }
    assert!(PRELUDE.contains("#let edge("), "0.10.0 must ship `edge`");
}

/// The current snapshot carries the mechanism, not this repository's goal
/// policy. A project owns its goal module.
#[test]
fn the_current_snapshot_stays_core_only() {
    for helper in [
        "#let Helps(",
        "#let Hinders(",
        "#let Neutral(",
        "#let goal(",
        "#let adopter",
        "#let maintainer",
        "#let check-goal-over(",
        "#let helps(",
        "#let hurts(",
        "#let neutral",
        "#let verdicts(",
    ] {
        assert!(!PRELUDE.contains(helper), "0.9.0 must not ship `{helper}`");
    }
}

/// The archived 0.3.0 snapshot predates `ast_grep(...)`, so a later edit that
/// back-fills the helper into it must fail even when the DSL otherwise agrees.
#[test]
fn the_archived_0_3_0_snapshot_stays_without_ast_grep() {
    let snapshot = prelude_snapshot("0.3.0").unwrap();
    assert!(
        !snapshot.source.contains("ast_grep"),
        "the 0.3.0 snapshot must stay as shipped"
    );
    assert_eq!(snapshot_digest(snapshot.source), ARCHIVED_0_3_0_SHA256);
}

const ARCHIVED_0_3_0_SHA256: &str =
    "ca44a906e39cdec0215bbb0564fa19995123ad6a54e2c9466d714006b33dd67f";

/// The 0.5.0 snapshot is the last prelude that names `kind` a core parameter.
/// An old task that pins it carries `kind` in `fields`, which the loader's
/// retirement rule still reads. A re-copy from a later `lib/` fails here.
#[test]
fn the_archived_0_5_0_snapshot_is_immutable_and_keeps_kind() {
    let snapshot = prelude_snapshot("0.5.0").unwrap();
    assert_eq!(snapshot_digest(snapshot.source), ARCHIVED_0_5_0_SHA256);
    assert!(
        snapshot.source.contains("  kind: none,"),
        "0.5.0 must keep the `kind` parameter"
    );
}

const ARCHIVED_0_5_0_SHA256: &str =
    "22dd2cd7a9d2f58604bf0bf3cb3daa98f2913e5d093ac7ac3919ee47af31eadb";

/// The 0.6.0 prelude doesn't know a core `kind`. A task writes `x-kind`, or a
/// project retires the name. A leftover one then reaches the loader in
/// `extras`.
#[test]
fn the_current_snapshot_drops_the_kind_core_parameter() {
    assert!(
        !PRELUDE.contains("  kind: none,"),
        "0.9.0 must not declare `kind`"
    );
    assert!(
        !PRELUDE.contains("    kind: kind,"),
        "0.9.0 must not emit a core `kind` field"
    );
}

/// The 0.8.0 prelude doesn't know a core `assignee` either. A project declares
/// `x-assignee`, and a leftover core argument reaches the loader in `extras`.
#[test]
fn the_current_snapshot_drops_the_assignee_core_parameter() {
    assert!(
        !PRELUDE.contains("  assignee: none,"),
        "0.9.0 must not declare `assignee`"
    );
    assert!(
        !PRELUDE.contains("    assignee: assignee,"),
        "0.9.0 must not emit a core `assignee` field"
    );
    assert!(
        !PRELUDE.contains("\"assignee\""),
        "0.9.0 must not render an `assignee` row"
    );
}

/// The 0.9.0 prelude drops the core `priority` argument and the two named
/// packagers that fed it. A project scores its own `x-priority` record with a
/// `[[tasks.collectors]]` entry instead.
#[test]
fn the_current_snapshot_drops_the_priority_core_parameter() {
    for gone in [
        "  priority: none,",
        "    priority: priority,",
        "#let ice(",
        "#let rice(",
        "\"priority\"",
    ] {
        assert!(!PRELUDE.contains(gone), "0.9.0 must not carry `{gone}`");
    }
}

/// The SHA-256 of a prelude snapshot with CRLF collapsed to LF.
fn snapshot_digest(source: &str) -> String {
    use sha2::Digest;
    let lf = source.replace("\r\n", "\n");
    crate::loader::cache::hex(&sha2::Sha256::digest(lf.as_bytes()))
}

/// `PRELUDE_VERSION` and `lib/typst.toml` name one version. A bump that
/// changes one and not the other fails here.
#[test]
fn the_current_version_mirrors_the_library_manifest() {
    const MANIFEST: &str = include_str!("../../../../lib/typst.toml");
    let manifest: typst::syntax::package::PackageManifest = toml::from_str(MANIFEST).unwrap();
    assert_eq!(manifest.package.version.to_string(), PRELUDE_VERSION);
}
