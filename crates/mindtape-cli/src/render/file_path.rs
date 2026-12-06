//! Working-directory-relative rendering of a task's source path.
//!
//! `Task.file` holds a root-relative path (`truth/tasks/x.typ`), but the table's
//! `file` column shows a path relative to the process's working directory. That
//! is the form an editor-integrated terminal (Zed, Visual Studio Code,
//! `JetBrains`) turns into a ctrl-click with no escape sequences involved
//! (`truth/tasks/2026-07/opt-in-file-column-for-mt-ls.typ`). [`relativize`] is
//! the pure core. The root comes from [`super::RenderCtx`], so one process can
//! render more than one project, and [`cwd`] reads the working directory once.
//!
//! Only the two surfaces a human reads from a shell come through here: the
//! table cell and `--format path`/`path0`. Both exist so a reader can paste
//! them back into a command from the cwd that produced them. The record
//! formats do not. `--format json` and `--format csv` both carry `task.file`
//! unchanged. A stored record then means the same thing whatever directory
//! produced it
//! (`truth/tasks/2026-09/csv-and-json-disagree-about-what-the-file-field-means.typ`).

use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use mindtape::Task;

use super::RenderCtx;
use super::file_uri;

/// Per-row hyperlink target URIs, shared by every column OSC 8 wraps (`slug#`
/// and `file`). See `render/link.rs`. The target is a property of the row (the
/// task's file), not of any one column. The render builds it once and attaches
/// the same list to both columns. It comes from `[ls] hyperlink-target`,
/// defaulting to [`DEFAULT_HYPERLINK_TARGET`]. `table.rs` decides whether to
/// apply it (`--hyperlinks`).
#[must_use]
pub fn row_hyperlink_targets(rows: &[(String, &Task)], ctx: RenderCtx<'_>) -> Vec<String> {
    let template = ctx
        .config
        .ls
        .hyperlink_target
        .as_deref()
        .unwrap_or(DEFAULT_HYPERLINK_TARGET);
    rows.iter()
        .map(|(_, task)| hyperlink_target(ctx.root, &task.file, template))
        .collect()
}

/// The process working directory, read once and [`resolved`]. `None` when
/// the OS will not say, which leaves paths root-relative rather than failing
/// a render over it.
///
/// The directory belongs to the process, not to a project, so it stays a cell
/// here while each project's root rides in [`super::RenderCtx`].
#[must_use]
pub fn cwd() -> Option<&'static Path> {
    static CWD: OnceLock<Option<PathBuf>> = OnceLock::new();
    CWD.get_or_init(|| std::env::current_dir().ok().map(resolved))
        .as_deref()
}

/// `dir` in canonical form, as a project root is, so a symlink or a Windows
/// short name such as `RUNNER~1` in one spelling doesn't send [`relativize`]
/// up to the drive. `dir` unchanged when it doesn't resolve.
fn resolved(dir: PathBuf) -> PathBuf {
    mindtape::canonical(&dir).unwrap_or(dir)
}

/// The `file` column's cell text for a task's root-relative source path
/// (`task.file`): relative to the working directory, given the project `root`
/// the path is relative to. An empty `root` (no project) or an unreadable
/// working directory leaves `file` unchanged.
#[must_use]
pub fn cell_text(root: &Path, file: &Path) -> String {
    match cwd() {
        Some(cwd) if !root.as_os_str().is_empty() => {
            mindtape::display_path(relativize(root, cwd, file))
        }
        _ => mindtape::display_path(file),
    }
}

/// Express `root.join(file)` relative to `cwd`.
///
/// `file` is already relative to `root`, so only locating `root` relative to
/// `cwd` requires walking a shared prefix. `file`'s own components ride along
/// unchanged. Concretely: drop the components `root` and `cwd` share, emit one
/// `..` per remaining `cwd` component, then descend through `root`'s
/// remaining components, then `file`. The result is always relative. It falls
/// back to the absolute path only when `root` and `cwd` have no common
/// ancestor at all (such as distinct Windows drive prefixes).
#[must_use]
pub fn relativize(root: &Path, cwd: &Path, file: &Path) -> PathBuf {
    match ascend(root, cwd) {
        Some(prefix) => prefix.join(file),
        None => root.join(file),
    }
}

/// Default `[ls] hyperlink-target` template: the `file://` scheme over the
/// absolute path, `file:///C:/proj/tasks/a.typ` on Windows. Anyone whose
/// editor registers its own URI scheme overrides this in config instead.
pub const DEFAULT_HYPERLINK_TARGET: &str = "file://{abs}";

/// Build the `file` column's hyperlink target URI for `file`, a task's
/// root-relative source path. It substitutes `{abs}` and `{rel}` into
/// `template`: what follows `file://` for `root.join(file)`
/// ([`file_uri::uri_tail`]), and the working-directory-relative path
/// [`cell_text`] renders, both `/`-separated and percent-encoded.
///
/// Falls back to `file` for both tokens when `root` is empty or the
/// working directory is unreadable, the same fallback [`cell_text`] uses.
#[must_use]
pub fn hyperlink_target(root: &Path, file: &Path, template: &str) -> String {
    match cwd() {
        Some(cwd) if !root.as_os_str().is_empty() => {
            build_hyperlink_target(root, cwd, file, template)
        }
        _ => template
            .replace("{abs}", &file_uri::uri_path(file))
            .replace("{rel}", &file_uri::uri_path(file)),
    }
}

/// Pure core of [`hyperlink_target`], with `root`/`cwd` passed explicitly so
/// the substitution is unit-testable without the process working directory.
/// It mirrors [`relativize`]'s split from [`cell_text`].
fn build_hyperlink_target(root: &Path, cwd: &Path, file: &Path, template: &str) -> String {
    let abs = root.join(file);
    let rel = relativize(root, cwd, file);
    template
        .replace("{abs}", &file_uri::uri_tail(&abs))
        .replace("{rel}", &file_uri::uri_path(&rel))
}

/// The relative path from `from` to `to` (both absolute): shared-prefix
/// components dropped, one `..` per leftover `from` component, then `to`'s
/// leftover components appended. `None` when `to` and `from` disagree on
/// their first component (such as distinct Windows drive letters), the one
/// case with no relative path between them at all.
fn ascend(to: &Path, from: &Path) -> Option<PathBuf> {
    let to_parts: Vec<Component<'_>> = to.components().collect();
    let from_parts: Vec<Component<'_>> = from.components().collect();
    if let (Some(first_to), Some(first_from)) = (to_parts.first(), from_parts.first())
        && first_to != first_from
    {
        return None;
    }
    let shared = to_parts
        .iter()
        .zip(from_parts.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let mut result = PathBuf::new();
    for _ in shared..from_parts.len() {
        result.push("..");
    }
    for part in to_parts.iter().skip(shared) {
        result.push(part.as_os_str());
    }
    Some(result)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn same_directory_is_the_root_relative_path_unchanged() {
        let root = Path::new("/home/user/proj");
        let cwd = Path::new("/home/user/proj");
        let file = Path::new("truth/tasks/x.typ");
        assert_eq!(
            relativize(root, cwd, file),
            PathBuf::from("truth/tasks/x.typ")
        );
    }

    #[test]
    fn cwd_is_root_itself_matches_same_directory() {
        // The "root itself" case the spec calls out is the same computation
        // as same-directory: cwd == root either way.
        let root = Path::new("/a/proj");
        let cwd = Path::new("/a/proj");
        let file = Path::new("x.typ");
        assert_eq!(relativize(root, cwd, file), PathBuf::from("x.typ"));
    }

    #[test]
    fn subdirectory_of_root_ascends_one_level() {
        let root = Path::new("/home/user/proj");
        let cwd = Path::new("/home/user/proj/sub");
        let file = Path::new("truth/tasks/x.typ");
        assert_eq!(
            relativize(root, cwd, file),
            PathBuf::from("../truth/tasks/x.typ")
        );
    }

    #[test]
    fn nested_subdirectory_ascends_multiple_levels() {
        let root = Path::new("/home/user/proj");
        let cwd = Path::new("/home/user/proj/a/b");
        let file = Path::new("x.typ");
        assert_eq!(relativize(root, cwd, file), PathBuf::from("../../x.typ"));
    }

    #[test]
    fn sibling_directory_ascends_then_descends() {
        let root = Path::new("/home/user/proj");
        let cwd = Path::new("/home/user/sibling");
        let file = Path::new("truth/tasks/x.typ");
        assert_eq!(
            relativize(root, cwd, file),
            PathBuf::from("../proj/truth/tasks/x.typ")
        );
    }

    /// A working directory spelled through a symlink, or on Windows a short
    /// `RUNNER~1` name, still sits under the canonical root it names.
    #[cfg(unix)]
    #[test]
    fn a_symlinked_working_directory_resolves_under_the_canonical_root() {
        let dir = mindtape::test_support::tempdir();
        std::fs::create_dir_all(dir.path().join("real/tasks")).unwrap();
        std::os::unix::fs::symlink(dir.path().join("real"), dir.path().join("link")).unwrap();
        let root = mindtape::canonical(&dir.path().join("real")).unwrap();
        let cwd = resolved(dir.path().join("link/tasks"));
        assert_eq!(
            relativize(&root, &cwd, Path::new("tasks/a.typ")),
            PathBuf::from("../tasks/a.typ")
        );
    }

    #[test]
    fn cell_text_without_a_root_is_the_root_relative_path() {
        let file = Path::new("truth/tasks/x.typ");
        assert_eq!(cell_text(Path::new(""), file), mindtape::display_path(file));
    }

    #[test]
    fn cell_text_reads_the_root_it_is_given() {
        let file = Path::new("x.typ");
        let cwd = cwd().unwrap();
        for root in ["/one/proj", "/two/proj"] {
            let expected = mindtape::display_path(relativize(Path::new(root), cwd, file));
            assert_eq!(cell_text(Path::new(root), file), expected);
        }
    }

    /// `(root, cwd, file, template, uri)`: `{abs}` from the root, `{rel}`
    /// from a subdirectory, and both at once, percent-encoded.
    const TARGETS: &[(&str, &str, &str, &str, &str)] = &[
        (
            "/home/user/proj",
            "/home/user/proj",
            "truth/tasks/x.typ",
            "file://{abs}",
            "file:///home/user/proj/truth/tasks/x.typ",
        ),
        (
            "/home/user/proj",
            "/home/user/proj/sub",
            "truth/tasks/x.typ",
            "editor://{rel}",
            "editor://../truth/tasks/x.typ",
        ),
        (
            "/my proj",
            "/my proj",
            "a b.typ",
            "{rel} -> {abs}",
            "a%20b.typ -> /my%20proj/a%20b.typ",
        ),
    ];

    #[test]
    fn build_hyperlink_target_substitutes_each_token() {
        for (root, cwd, file, template, uri) in TARGETS {
            let built =
                build_hyperlink_target(Path::new(root), Path::new(cwd), Path::new(file), template);
            assert_eq!(built, *uri, "{template}");
        }
    }

    #[test]
    fn hyperlink_target_joins_the_root_it_is_given() {
        let uri = hyperlink_target(Path::new("/one/proj"), Path::new("x.typ"), "{abs}");
        assert_eq!(uri, "/one/proj/x.typ");
    }

    #[test]
    fn hyperlink_target_without_a_root_is_the_file_unchanged() {
        let file = Path::new("truth/tasks/x.typ");
        assert_eq!(
            hyperlink_target(Path::new(""), file, "file://{abs}"),
            "file://truth/tasks/x.typ"
        );
    }
}
