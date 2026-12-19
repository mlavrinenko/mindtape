//! Tests for the `dir` action: where the file lands, which edges follow it, and
//! what a destination off the board does to them.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use mindtape::test_support::{PRELUDE, git, git_init, write_file};

use super::{expand, file_name, mint, outbound_edits, repoint_outbound};
use crate::cmd::flip::tests::{flip_args, setup};
use crate::diag::plain;

/// A legend with `done` terminal, and a hook that archives a closed task into
/// `dir`.
fn archive_config(dir: &str) -> String {
    format!(
        "[[tasks.status]]\nvalue = \"proposed\"\n\
         [[tasks.status]]\nvalue = \"wip\"\n\
         [[tasks.status]]\nvalue = \"done\"\nterminal = true\n\
         [[on.flip]]\nwhen = 'into(\"done\")'\nafter = [{{ dir = {dir:?} }}]\n"
    )
}

/// Alpha links to beta, so the move has an outbound edge to repoint as well as
/// the inbound one beta holds.
const ALPHA: &str = mindtape::typst_task!(
    "(\n  title: \"Alpha\",\n  status: wip(2026, 6, 1),\n  links: edge(\"related\", \"beta.typ\")[why],\n)\n\n== Summary\n\nBody.\n"
);

const BETA: &str = mindtape::typst_task!(
    "(\n  title: \"Beta\",\n  status: proposed(2026, 6, 1),\n  links: edge(\"depends-on\", \"alpha.typ\"),\n)\n\n== Summary\n\nBody.\n"
);

/// Flip `alpha` to `done` under `config`, returning the tempdir and the
/// project's root.
fn flipped(config: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let (dir, project) = setup(&[("alpha.typ", ALPHA), ("beta.typ", BETA)], config);
    crate::cmd::flip::run_with(&project, &flip_args("done", &["alpha"])).unwrap();
    let root = dir.path().to_path_buf();
    (dir, root)
}

/// The body of `path`, read from `root`.
fn read(root: &Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path)).unwrap()
}

// the move

/// A `dir` under a task root moves the file there, keeping its name, and
/// creates the folder.
#[test]
fn a_dir_moves_the_file_into_the_folder() {
    let (_dir, root) = flipped(&archive_config("tasks/.archive"));
    assert!(!root.join("tasks/alpha.typ").exists());
    let moved = read(&root, "tasks/.archive/alpha.typ");
    assert!(moved.contains("status: done("), "{moved}");
}

/// Every inbound edge follows the file to its new relative path, spelled from
/// the referrer's own folder.
#[test]
fn an_inbound_edge_follows_the_file() {
    let (_dir, root) = flipped(&archive_config("tasks/.archive"));
    let beta = read(&root, "tasks/beta.typ");
    assert!(
        beta.contains(r#"edge("depends-on", ".archive/alpha.typ")"#),
        "{beta}"
    );
}

/// The moved task's own outbound edges are relative to the folder it left, and
/// the move repoints those too. Without it `mt check` reports a dangling edge
/// the move itself created.
#[test]
fn an_outbound_edge_follows_the_file() {
    let (_dir, root) = flipped(&archive_config("tasks/.archive"));
    let alpha = read(&root, "tasks/.archive/alpha.typ");
    assert!(
        alpha.contains(r#"edge("related", "../beta.typ")"#),
        "{alpha}"
    );
}

/// A task already in the destination is a no-op: the flip lands, and nothing
/// moves.
#[test]
fn a_task_already_in_the_destination_stays() {
    let (_dir, root) = flipped(&archive_config("tasks"));
    let alpha = read(&root, "tasks/alpha.typ");
    assert!(alpha.contains("status: done("), "{alpha}");
    assert!(alpha.contains(r#"edge("related", "beta.typ")"#), "{alpha}");
}

/// A batch that moves two tasks moves both. The second task's walk reads the
/// first at the path the move left it, not the path the pre-flip load named.
#[test]
fn a_two_task_batch_moves_both() {
    let config = format!(
        "{}\n[[tasks.rules]]\nname = 'archive-set'\nwhen = 'path == \"tasks/.archive/alpha.typ\"'\n\
         assert = 'tasks.len() == 2 and tasks.all(t => t.status.name == \"done\")'\nseverity = 'error'\n",
        archive_config("tasks/.archive")
    );
    let (dir, project) = setup(&[("alpha.typ", ALPHA), ("beta.typ", BETA)], &config);
    let mut args = flip_args("done", &["alpha", "beta"]);
    args.note = Some("finished together".to_owned());
    crate::cmd::flip::run_with(&project, &args).unwrap();
    for name in ["alpha", "beta"] {
        assert!(
            dir.path()
                .join(format!("tasks/.archive/{name}.typ"))
                .exists(),
            "{name} did not move"
        );
        assert!(!dir.path().join(format!("tasks/{name}.typ")).exists());
    }
    let reloaded = crate::test_util::reload_with_lib(dir.path(), &config);
    crate::cmd::check::run_with(&reloaded, &Default::default()).unwrap();
}

/// A link a task writes to itself follows the file too. The source spells it
/// relative to the folder the task leaves, so the move has to resolve it there
/// and then point it at the new path.
#[test]
fn a_self_link_follows_the_file() {
    let source = mindtape::typst_task!(
        "(\n  title: \"Alpha\",\n  status: wip(2026, 6, 1),\n  links: edge(\"related\", \"../tasks/alpha.typ\")[self],\n)\n\n== Summary\n\nBody.\n"
    );
    let (dir, project) = setup(
        &[("alpha.typ", source), ("beta.typ", BETA)],
        &archive_config("tasks/.archive"),
    );
    crate::cmd::flip::run_with(&project, &flip_args("done", &["alpha"])).unwrap();
    let moved = read(dir.path(), "tasks/.archive/alpha.typ");
    assert!(moved.contains(r#"edge("related", "alpha.typ")"#), "{moved}");
}

/// A destination file that already exists is a refusal, and the refusal leaves
/// the tree as it was.
#[test]
fn a_taken_destination_is_refused() {
    let (dir, project) = setup(
        &[("alpha.typ", ALPHA), ("beta.typ", BETA)],
        &archive_config("tasks/.archive"),
    );
    let archive = dir.path().join("tasks/.archive");
    std::fs::create_dir_all(&archive).unwrap();
    std::fs::write(archive.join("alpha.typ"), "taken").unwrap();
    let err = crate::cmd::flip::run_with(&project, &flip_args("done", &["alpha"])).unwrap_err();
    let text = plain(&err);
    assert!(text.contains("destination file already exists"), "{text}");
    assert!(dir.path().join("tasks/alpha.typ").exists());
    assert_eq!(
        std::fs::read_to_string(archive.join("alpha.typ")).unwrap(),
        "taken"
    );
}

/// A destination the run cannot create is a refusal that reports the folder.
#[test]
fn a_destination_that_cannot_be_created_is_refused() {
    let (dir, project) = setup(
        &[("alpha.typ", ALPHA), ("beta.typ", BETA)],
        &archive_config("tasks/.archive/sub"),
    );
    std::fs::write(dir.path().join("tasks/.archive"), "not a folder").unwrap();
    let err = crate::cmd::flip::run_with(&project, &flip_args("done", &["alpha"])).unwrap_err();
    let text = plain(&err);
    assert!(text.contains("can't create"), "{text}");
}

/// The first `dir` a task reaches wins. `mt` skips a second one, from another
/// matching hook, rather than moving the file again.
#[test]
fn the_first_dir_wins() {
    let config = "[[tasks.status]]\nvalue = \"proposed\"\n\
         [[tasks.status]]\nvalue = \"wip\"\n\
         [[tasks.status]]\nvalue = \"done\"\nterminal = true\n\
         [[on.flip]]\nwhen = 'into(\"done\")'\nafter = [{ dir = \"tasks/.archive\" }]\n\
         [[on.flip]]\nwhen = 'into(\"done\")'\nafter = [{ dir = \"tasks/.old\" }]\n";
    let (_dir, root) = flipped(config);
    assert!(root.join("tasks/.archive/alpha.typ").exists());
    assert!(!root.join("tasks/.old").exists());
}

// off the board

/// A destination outside every task root takes the task off the board. With no
/// git to recover the file, `mt` strips its inbound edge.
#[test]
fn an_off_board_move_strips_the_inbound_edge() {
    let (_dir, root) = flipped(&archive_config(".archive"));
    assert!(root.join(".archive/alpha.typ").exists());
    let beta = read(&root, "tasks/beta.typ");
    assert!(!beta.contains("alpha"), "{beta}");
}

/// With git able to recover the file, the inbound edge becomes the SWHID minted
/// before the move. The flip's own write leaves the file dirty against `HEAD`,
/// and the id is then a content one. It addresses the bytes that leave the
/// board, and the commit that lands the move puts them in the object database.
#[test]
fn an_off_board_move_tombstones_the_inbound_edge() {
    let (dir, project) = setup(
        &[("alpha.typ", ALPHA), ("beta.typ", BETA)],
        &archive_config(".archive"),
    );
    git_init(dir.path());
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-m", "fixture"]);
    crate::cmd::flip::run_with(&project, &flip_args("done", &["alpha"])).unwrap();
    let beta = read(dir.path(), "tasks/beta.typ");
    assert!(beta.contains("swh:1:cnt:"), "{beta}");
    assert!(!beta.contains("alpha.typ"), "{beta}");
}

/// A project holding `tasks/alpha.typ` inside a git repository, with the file
/// committed when `commit` says so.
fn git_project(commit: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("tasks")).unwrap();
    std::fs::write(dir.path().join("tasks/alpha.typ"), ALPHA).unwrap();
    git_init(dir.path());
    if commit {
        git(dir.path(), &["add", "."]);
        git(dir.path(), &["commit", "-m", "fixture"]);
    }
    dir
}

/// A committed file mints a revision id, which is what an off-board move
/// tombstones its inbound edges with.
#[test]
fn a_committed_file_mints_a_revision_id() {
    let dir = git_project(true);
    let id = mint(&dir.path().join("tasks/alpha.typ"), dir.path());
    assert!(id.is_some(), "a committed file mints");
}

/// The move strips the edge when git doesn't track the file.
#[test]
fn an_untracked_file_mints_nothing() {
    let dir = git_project(false);
    assert!(mint(&dir.path().join("tasks/alpha.typ"), dir.path()).is_none());
}

#[test]
fn a_second_off_board_move_checks_the_rule_on_an_untouched_survivor() {
    let config = format!(
        "{}\n[[tasks.rules]]\nname = 'keep-two'\nwhen = 'title == \"Gamma\"'\n\
         assert = 'tasks.any(t => t.title == \"Alpha\") or tasks.len() == 2'\nseverity = 'error'\n",
        archive_config(".archive")
    );
    let gamma = super::super::tests::ALPHA.replace("Alpha", "Gamma");
    let (dir, project) = setup(
        &[
            ("alpha.typ", ALPHA),
            ("beta.typ", BETA),
            ("gamma.typ", &gamma),
        ],
        &config,
    );
    let err =
        crate::cmd::flip::run_with(&project, &flip_args("done", &["alpha", "beta"])).unwrap_err();
    assert!(plain(&err).contains("keep-two"), "{err:?}");
    assert!(read(dir.path(), ".archive/alpha.typ").contains("status: done("));
    assert!(!dir.path().join("tasks/alpha.typ").exists());
    let beta = read(dir.path(), "tasks/beta.typ");
    assert!(
        beta.contains("status: done(") && !beta.contains("alpha.typ"),
        "{beta}"
    );
    assert!(!dir.path().join(".archive/beta.typ").exists());
    assert_eq!(read(dir.path(), "tasks/gamma.typ"), gamma);
    let reloaded = crate::test_util::reload_with_lib(dir.path(), &config);
    crate::cmd::check::run_with(&reloaded, &Default::default()).unwrap();
}

#[test]
fn even_an_off_board_destination_must_keep_the_title() {
    let config = archive_config(".archive");
    let dir = mindtape::test_support::tempdir();
    write_file(dir.path(), "tasks/title.txt", "Alpha");
    write_file(dir.path(), ".archive/title.txt", "Different title");
    let alpha = ALPHA.replace("\"Alpha\"", "read(\"title.txt\")");
    let project = crate::test_util::make_project_with_lib_in(
        dir.path(),
        PRELUDE,
        &[("alpha.typ", &alpha), ("beta.typ", BETA)],
        &config,
    );
    refused_edit(&project, "title", BETA);
    assert!(!dir.path().join(".archive/alpha.typ").exists());
}

#[test]
fn a_move_refuses_to_change_a_note_derived_from_the_target() {
    for (alpha, beta) in [
        (
            noted(ALPHA, r#"edge("related", "beta.typ")[why]"#, "beta.typ"),
            BETA.to_owned(),
        ),
        (
            ALPHA.to_owned(),
            noted(BETA, r#"edge("depends-on", "alpha.typ")"#, "alpha.typ"),
        ),
    ] {
        let (dir, project) = setup(
            &[("alpha.typ", &alpha), ("beta.typ", &beta)],
            &archive_config("tasks/.archive"),
        );
        refused_edit(&project, "links", &beta);
        assert!(!dir.path().join("tasks/.archive").exists());
    }
}

fn refused_edit(project: &crate::util::Project, field: &str, beta: &str) {
    let err = crate::cmd::flip::run_with(project, &flip_args("done", &["alpha"])).unwrap_err();
    assert!(
        plain(&err).contains(&format!("unexpected value for: '{field}'")),
        "{err:?}"
    );
    assert!(read(&project.root, "tasks/alpha.typ").contains("status: done("));
    assert_eq!(read(&project.root, "tasks/beta.typ"), beta);
}

fn noted(source: &str, edge: &str, target: &str) -> String {
    source.replace(edge, &format!("noted({target:?})")).replace(
        "#show:",
        "#let noted(target) = edge(\"related\", target)[#target]\n#show:",
    )
}

// the template

/// A date macro expands to today's date, so a project can archive by month.
#[test]
fn a_date_macro_expands() {
    let dir = expand("archive/{yy}/{mm}", "on.flip[0].after[0].dir").unwrap();
    let (year, month, _) = mindtape::today_ymd();
    assert_eq!(dir, format!("archive/{:02}/{:02}", year % 100, month));
}

/// A template the config load would have refused still fails loudly rather
/// than writing a literal folder.
#[test]
fn an_unclosed_macro_fails() {
    let err = expand("archive/{yy", "on.flip[0].after[0].dir").unwrap_err();
    assert!(plain(&err).contains("can't read the dir"), "{err:?}");
}

/// A macro the config load already refused still fails loudly rather than
/// writing a literal `{template}` folder.
#[test]
fn an_unknown_macro_fails() {
    let err = expand("archive/{template}", "on.flip[0].after[0].dir").unwrap_err();
    assert!(plain(&err).contains("no value for {template}"), "{err:?}");
}

/// A task with no outbound edge keeps its source byte for byte: the move has
/// nothing to repoint.
#[test]
fn a_task_with_no_outbound_edge_keeps_its_source() {
    let source = "#show: task.with(\n  title: \"Alpha\",\n)\n";
    let moved = repoint_outbound(
        source,
        Path::new("tasks/alpha.typ"),
        Path::new("tasks/.archive/alpha.typ"),
        &[],
    )
    .unwrap();
    assert_eq!(moved, source);
}

/// The file keeps its name, whatever folder it leaves.
#[test]
fn the_file_keeps_its_name() {
    assert_eq!(file_name(Path::new("tasks/sub/alpha.typ")), "alpha.typ");
}

// the outbound walk

/// The loaded world the outbound walk reads: `alpha` links to `beta`, and
/// `beta` is a loaded task.
fn outbound_world() -> Vec<mindtape::Task> {
    vec![
        mindtape::Task {
            id: "alpha".to_owned(),
            file: "tasks/alpha.typ".into(),
            links: vec![mindtape::link::Link {
                task: "beta.typ".to_owned(),
                kind: "related".to_owned(),
                note: None,
            }],
            ..mindtape::Task::default()
        },
        mindtape::Task {
            id: "beta".to_owned(),
            file: "tasks/beta.typ".into(),
            ..mindtape::Task::default()
        },
    ]
}

/// The outbound edits for `source` moved from `tasks/alpha.typ` into the
/// archive folder, over the loaded [`outbound_world`].
fn outbound(source: &str, tasks: &[mindtape::Task]) -> crate::diag::Result<Vec<typst_edit::Edit>> {
    outbound_edits(
        source,
        Path::new("tasks/alpha.typ"),
        Path::new("tasks/.archive/alpha.typ"),
        tasks,
    )
}

/// The plain refusal from moving a task whose `links:` is `links`, over the
/// loaded [`outbound_world`].
fn outbound_refusal(links: &str) -> String {
    let tasks = outbound_world();
    let source = format!("#show: task.with(\n  links: {links},\n)\n");
    plain(&outbound(&source, &tasks).unwrap_err())
}

/// An edge to a loaded task follows the file, and a `link()` to anything else
/// stays as the author wrote it.
#[test]
fn only_an_edge_to_a_loaded_task_is_repointed() {
    let tasks = outbound_world();
    let source = "#show: task.with(\n  links: edge(\"related\", \"beta.typ\")[why],\n)\n\n#link(\"https://example.com\")[site]\n";
    let edits = outbound(source, &tasks).unwrap();
    assert_eq!(edits.len(), 1, "one edge, and the URL is not one");
}

/// Evaluated edges authorize repointing a custom wrapper's literal. A
/// same-named call in body prose stays untouched.
#[test]
fn authority_repoints_a_custom_wrapper_and_ignores_body_calls() {
    let tasks = outbound_world();
    let source = "#show: task.with(\n  links: custom(\"beta.typ\")[why],\n)\n\n== Body\n#custom(\"beta.typ\")\n";
    let edits = outbound(source, &tasks).unwrap();
    let spliced = typst_edit::apply(source, edits).unwrap();
    assert!(
        spliced.contains(r#"links: custom("../beta.typ")[why]"#),
        "{spliced}"
    );
    assert!(spliced.contains(r#"#custom("beta.typ")"#), "{spliced}");
}

/// The move refuses an ambiguous outbound wrapper whose literal resolves to a
/// loaded task rather than guessing.
#[test]
fn outbound_refuses_an_ambiguous_target() {
    assert!(
        outbound_refusal("custom(\"beta.typ\", style: \"tag\")").contains("ambiguous link target")
    );
}

/// A computed outbound target to a loaded task has no literal to splice. The
/// move refuses rather than leaving it dangling.
#[test]
fn outbound_refuses_a_computed_target() {
    assert!(outbound_refusal("custom(target)").contains("computed link target"));
}

/// The fixture's prelude resolves, so a test that reads a moved file reads a
/// task the loader would accept.
#[test]
fn the_fixture_prelude_is_the_shipped_one() {
    assert!(PRELUDE.contains("task"));
}

// the action's two other readers

/// `present` hands a `dir` back to the flip runner rather than printing or
/// running anything, so the runner is the one place a move happens.
#[test]
fn present_hands_a_dir_back() {
    let (_dir, project) = setup(&[("alpha.typ", ALPHA)], &archive_config("tasks/.archive"));
    let readiness = mindtape::Readiness::empty();
    let presenter = crate::cmd::hooks::Presenter::new(&project, &readiness, true);
    let action: mindtape::config::hooks::FlipAction = toml::from_str("dir = \".archive\"").unwrap();
    let mut out: Vec<u8> = Vec::new();
    let run = crate::cmd::hooks::present(&action, "on.flip", &presenter, &mut out).unwrap();
    assert!(run.is_none(), "a dir runs nothing");
    assert!(out.is_empty(), "a dir prints nothing");
}

/// `mt add --describe` reports a `dir` action, and a hook list then reads
/// whole.
#[test]
fn a_dir_action_summarizes() {
    let action: mindtape::config::hooks::FlipAction = toml::from_str("dir = \".archive\"").unwrap();
    assert_eq!(crate::cmd::hooks::flip_summary(&action), "dir \".archive\"");
}
