//! Shared fixture for the `[[on.add]]` end-to-end suites: the template, the
//! base config, the Typst helpers a derive imports, and the project builder.
#![allow(dead_code, clippy::unwrap_used, clippy::disallowed_methods)]

use std::path::Path;

use crate::support;

pub(super) const TEMPLATE: &str = mindtape::typst_task!(
    r#"(
  title: slot("title"),
  tags: slot("tags", kind: "list", default: ("base",)),
)
"#
);

pub(super) const BASE: &str = r#"
[tasks]
roots = ["tasks"]

[[tasks.status]]
value = "proposed"

[[tasks.status]]
value = "wip"

[[tasks.status]]
value = "done"
terminal = true

[templates]
dirs = [".mindtape/templates"]
default = "task"

[tasks.fields.x-kind]
type = "string"

[tasks.fields.x-assignee]
type = "string"

[tasks.fields.x-due]
type = "date"
"#;

/// The Typst helpers the derive tests call, written at the project root.
const HELPER: &str = r#"
#let classify-tags(draft) = ("derived", "from-title")

#let classify-kind(draft) = "bug"

#let classify-dir(draft) = "tasks/" + draft.extras.x-kind

#let bad-tags(draft) = 7
"#;

/// A project with `config` plus [`BASE`] and [`TEMPLATE`] as its default, and
/// [`HELPER`] at the root for a `derive` to import.
pub(super) fn project(extra: &str) -> tempfile::TempDir {
    let dir = support::scaffold_project(&format!("{BASE}{extra}"));
    std::fs::create_dir_all(dir.path().join(".mindtape/templates")).unwrap();
    std::fs::write(dir.path().join(".mindtape/templates/task.typ"), TEMPLATE).unwrap();
    std::fs::write(dir.path().join("add.typ"), HELPER).unwrap();
    dir
}

/// Run `mt add` in `dir` with `args`, returning stdout, stderr and success.
pub(super) fn add(dir: &Path, args: &[&str]) -> (String, String, bool) {
    run_add(dir, None, args)
}

/// [`add`] with `$MINDTAPE_NOW` pinned to `now`: the date every date macro and
/// dated write reads.
pub(super) fn add_pinned(dir: &Path, now: &str, args: &[&str]) -> (String, String, bool) {
    run_add(dir, Some(now), args)
}

/// The shared spawn behind [`add`] and [`add_pinned`].
fn run_add(dir: &Path, now: Option<&str>, args: &[&str]) -> (String, String, bool) {
    let mut command = support::mt(dir);
    if let Some(now) = now {
        command.env("MINDTAPE_NOW", now);
    }
    let output = command.args(args).output().unwrap();
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.success(),
    )
}

/// Run `mt add --describe=json` in `dir` and parse the payload.
pub(super) fn describe_json(dir: &Path) -> serde_json::Value {
    let (stdout, stderr, ok) = add(dir, &["add", "--describe=json"]);
    assert!(ok, "{stderr}");
    serde_json::from_str(&stdout).unwrap()
}

/// Assert a finished add failed and its stderr names `needle`, returning the
/// stderr for any further check.
pub(super) fn assert_refused(run: (String, String, bool), needle: &str) -> String {
    let (_, stderr, ok) = run;
    assert!(!ok, "{stderr}");
    assert!(stderr.contains(needle), "{stderr}");
    stderr
}

pub(super) fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap()
}

/// A hook that fills `x-kind`, `x-due` and the destination from `x-kind`.
pub(super) const FILL_AND_DIR: &str = r#"
[[on.add]]
name = "fixes"
when = 'template == "task"'
before = [{ set = { x-kind = "bug", x-due = "2026-12-01" }, dir = "tasks/{x-kind}" }]

[[on.add]]
name = "regression"
when = 'x-kind == "bug"'
before = [{ append = { tags = ["regression"] } }]
"#;

/// A hook whose only action derives both a field and the destination, with the
/// function names `HELPER` exports.
pub(super) const DERIVE_DIR: &str = r#"
[[on.add]]
name = "classify"
when = 'template == "task"'
before = [
  { set = { x-kind = "bug" } },
  { derive = { typst = "add.typ", function = "classify-tags", field = "tags" } },
  { dir = { derive = { typst = "add.typ", function = "classify-dir" } } },
]

[[on.add]]
name = "regression"
when = 'x-kind == "bug"'
before = [{ append = { tags = ["regression"] } }]
"#;
